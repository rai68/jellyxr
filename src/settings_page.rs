//! Profile & Settings page: account, interface scale, playback, advanced
//! (renderer / video output / mpv options), debug info, sign out.

use crate::cursor;
use crate::settings::{self, Settings};
use crate::{RESTART, UI_SCALE, Ui, avatar, images, label, padded_vbox, px, scaled_css, scrolled};
use gtk::prelude::*;
use gtk::{gio, glib};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::Ordering;

fn section(v: &gtk::Box, title: &str) -> gtk::Box {
    v.append(&label(title, &["section"]));
    let card = gtk::Box::new(gtk::Orientation::Vertical, 0);
    card.add_css_class("card");
    v.append(&card);
    card
}

/// A row with a name and help text on the left and `control` on the right
/// (or below, when `below` is set, for wide controls).
fn row(card: &gtk::Box, name: &str, help: &str, control: &impl IsA<gtk::Widget>, below: bool) {
    let outer = gtk::Box::new(
        if below { gtk::Orientation::Vertical } else { gtk::Orientation::Horizontal },
        px(12),
    );
    outer.add_css_class("setting-row");
    outer.set_margin_top(px(8));
    outer.set_margin_bottom(px(8));
    let text = gtk::Box::new(gtk::Orientation::Vertical, px(2));
    text.set_valign(gtk::Align::Center);
    text.set_hexpand(true);
    text.append(&label(name, &["setting-name"]));
    if !help.is_empty() {
        let h = label(help, &["setting-help"]);
        h.set_wrap(true);
        text.append(&h);
    }
    outer.append(&text);
    let c = control.as_ref();
    if !below {
        c.set_valign(gtk::Align::Center);
    }
    outer.append(c);
    card.append(&outer);
}

/// Segmented choice (wrapping toggle buttons): no popovers, easy to hit with a laser.
fn choice(options: &[(String, String)], current: &str, on_pick: impl Fn(&str) + 'static) -> gtk::FlowBox {
    let fb = gtk::FlowBox::new();
    fb.add_css_class("seg");
    fb.set_selection_mode(gtk::SelectionMode::None);
    fb.set_max_children_per_line(8);
    fb.set_min_children_per_line(1);
    fb.set_column_spacing(px(4) as u32);
    fb.set_row_spacing(px(4) as u32);
    fb.set_hexpand(true);
    let on_pick = Rc::new(on_pick);
    let mut group: Option<gtk::ToggleButton> = None;
    for (id, text) in options {
        let b = gtk::ToggleButton::with_label(text);
        b.set_active(id == current);
        if let Some(g) = &group {
            b.set_group(Some(g));
        } else {
            group = Some(b.clone());
        }
        let (id, f) = (id.clone(), on_pick.clone());
        b.connect_toggled(move |b| {
            if b.is_active() {
                f(&id);
            }
        });
        fb.insert(&b, -1);
    }
    fb
}

fn opts(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
}

/// RSS and PSS of a process in MB, from /proc/<pid>/smaps_rollup.
fn memory(pid: &str) -> Option<(f64, f64)> {
    let t = std::fs::read_to_string(format!("/proc/{pid}/smaps_rollup")).ok()?;
    let kb = |key: &str| -> Option<f64> {
        t.lines().find(|l| l.starts_with(key))?.split_whitespace().nth(1)?.parse::<f64>().ok()
    };
    Some((kb("Rss:")? / 1024.0, kb("Pss:")? / 1024.0))
}

/// PIDs of running mpv processes started by JellyXR (their command line names our socket).
fn mpv_pids() -> Vec<String> {
    let mut v = Vec::new();
    let Ok(rd) = std::fs::read_dir("/proc") else { return v };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if !name.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        if let Ok(cmd) = std::fs::read(format!("/proc/{name}/cmdline")) {
            let cmd = String::from_utf8_lossy(&cmd);
            if cmd.starts_with("mpv\0") || cmd.contains("/mpv\0") {
                if cmd.contains("jellyxr-") {
                    v.push(name);
                }
            }
        }
    }
    v
}

fn dir_size(p: &std::path::Path) -> (u64, u64) {
    let (mut bytes, mut files) = (0, 0);
    if let Ok(rd) = std::fs::read_dir(p) {
        for e in rd.flatten() {
            if let Ok(m) = e.metadata() {
                if m.is_file() {
                    bytes += m.len();
                    files += 1;
                }
            }
        }
    }
    (bytes, files)
}

impl Ui {
    fn change(self: &Rc<Self>, f: impl FnOnce(&mut Settings)) {
        let mut s = self.settings.borrow_mut();
        f(&mut s);
        if let Err(e) = s.save() {
            drop(s);
            self.toast(&format!("Could not save settings: {e}"));
        }
    }

    fn apply_ui_scale(self: &Rc<Self>, pct: u32) {
        UI_SCALE.store(pct, Ordering::Relaxed);
        self.css.load_from_string(&scaled_css());
        // rebuild the pages below so tile sizes follow
        let rs: Vec<Rc<dyn Fn()>> = {
            let h = self.history.borrow();
            h.iter().take(h.len().saturating_sub(1)).filter_map(|e| e.reload.clone()).collect()
        };
        for r in rs {
            r();
        }
    }

    /// Slider 25–200 % with − / + buttons; `apply` runs 0.4 s after the last change.
    fn scale_control(self: &Rc<Self>, value: u32, apply: impl Fn(&Rc<Ui>, u32) + 'static) -> gtk::Box {
        let b = gtk::Box::new(gtk::Orientation::Horizontal, px(10));
        let minus = gtk::Button::with_label("−");
        let plus = gtk::Button::with_label("+");
        let sc = gtk::Scale::with_range(gtk::Orientation::Horizontal, 25.0, 200.0, 5.0);
        sc.set_draw_value(false);
        sc.set_value(value as f64);
        sc.set_hexpand(true);
        sc.set_size_request(px(320), -1);
        sc.add_mark(100.0, gtk::PositionType::Bottom, None);
        // A scroll over the slider scrolls the page instead of changing the value
        // (thumbstick scrolling in VR would otherwise resize everything).
        let wheel = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
        wheel.set_propagation_phase(gtk::PropagationPhase::Capture);
        wheel.connect_scroll(|c, _, dy| {
            if let Some(sw) = c.widget().and_then(|w| w.ancestor(gtk::ScrolledWindow::static_type())) {
                if let Ok(sw) = sw.downcast::<gtk::ScrolledWindow>() {
                    let adj = sw.vadjustment();
                    adj.set_value(adj.value() + dy * adj.page_size() / 8.0);
                }
            }
            glib::Propagation::Stop
        });
        sc.add_controller(wheel);
        let val = label(&format!("{value} %"), &["setting-name"]);
        val.set_width_chars(6);
        val.set_xalign(1.0);
        b.append(&val);
        b.append(&minus);
        b.append(&sc);
        b.append(&plus);
        let pending: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
        let weak = Rc::downgrade(self);
        let apply = Rc::new(apply);
        sc.connect_value_changed(move |sc| {
            let v = ((sc.value() / 5.0).round() * 5.0) as u32;
            val.set_text(&format!("{v} %"));
            if let Some(id) = pending.borrow_mut().take() {
                id.remove();
            }
            let (weak, apply, p2) = (weak.clone(), apply.clone(), pending.clone());
            let id = glib::timeout_add_local_once(std::time::Duration::from_millis(400), move || {
                p2.borrow_mut().take();
                if let Some(u) = weak.upgrade() {
                    apply(&u, v);
                }
            });
            *pending.borrow_mut() = Some(id);
        });
        let s2 = sc.clone();
        minus.connect_clicked(move |_| s2.set_value(s2.value() - 5.0));
        let s2 = sc.clone();
        plus.connect_clicked(move |_| s2.set_value(s2.value() + 5.0));
        b
    }

    pub(crate) fn open_settings(self: &Rc<Self>) {
        if self.history.borrow().last().map(|e| e.title == "Settings").unwrap_or(false) {
            return;
        }
        let v = padded_vbox(px(6));
        v.set_halign(gtk::Align::Center);
        v.set_size_request(px(980).min(self.window.width() - px(40)).max(px(400)), -1);
        let cur = self.settings.borrow().clone();

        // ---- profile ----
        let head = gtk::Box::new(gtk::Orientation::Horizontal, px(28));
        head.set_margin_top(px(12));
        let (av, initial, pic) = avatar(px(120), true);
        initial.set_text(&self.profile_initial.text());
        if let Some(t) = self.avatar_tex.borrow().as_ref() {
            pic.set_paintable(Some(t));
        }
        head.append(&av);
        let who = gtk::Box::new(gtk::Orientation::Vertical, px(4));
        who.set_valign(gtk::Align::Center);
        let name = self.me.borrow().as_ref().map(|m| m.name.clone()).unwrap_or_else(|| "Signed in".into());
        who.append(&label(&name, &["h1"]));
        let server_l = label(&self.api().server, &["dim"]);
        who.append(&server_l);
        head.append(&who);
        v.append(&head);

        // ---- interface ----
        let card = section(&v, "INTERFACE");
        row(
            &card,
            "Interface size",
            "Size of text, buttons and posters in JellyXR.",
            &self.scale_control(cur.ui_scale, |u, pct| {
                u.change(|s| s.ui_scale = pct);
                u.apply_ui_scale(pct);
            }),
            true,
        );
        row(
            &card,
            "Player controls size",
            "Size of the controls over the video. Applies to the next video.",
            &self.scale_control(cur.player_scale, |u, pct| u.change(|s| s.player_scale = pct)),
            true,
        );

        // ---- cursor ----
        let card = section(&v, "POINTER");
        let style_row = gtk::FlowBox::new();
        style_row.add_css_class("seg");
        style_row.set_selection_mode(gtk::SelectionMode::None);
        style_row.set_max_children_per_line(8);
        style_row.set_hexpand(true);
        let mut group: Option<gtk::ToggleButton> = None;
        for (id, name) in cursor::STYLES {
            // each option shows the pointer it gives
            let b = gtk::ToggleButton::new();
            let inner = gtk::Box::new(gtk::Orientation::Horizontal, px(10));
            if *id != "system" {
                let (tex, _, _) = cursor::texture(id, &cur.cursor_color, 24);
                inner.append(&gtk::Picture::for_paintable(&tex));
            }
            inner.append(&gtk::Label::new(Some(name)));
            b.set_child(Some(&inner));
            b.set_active(*id == cur.cursor_style);
            match &group {
                Some(g) => b.set_group(Some(g)),
                None => group = Some(b.clone()),
            }
            let weak = Rc::downgrade(self);
            b.connect_toggled(move |b| {
                if let (true, Some(u)) = (b.is_active(), weak.upgrade()) {
                    u.change(|s| s.cursor_style = id.to_string());
                    u.apply_cursor();
                }
            });
            style_row.insert(&b, -1);
        }
        row(&card, "Style", "System uses the display's own pointer (an X in SteamOS).", &style_row, true);
        let colors = gtk::FlowBox::new();
        colors.add_css_class("seg");
        colors.set_selection_mode(gtk::SelectionMode::None);
        colors.set_max_children_per_line(10);
        colors.set_homogeneous(false);
        colors.set_halign(gtk::Align::Start);
        colors.set_hexpand(false);
        let mut group: Option<gtk::ToggleButton> = None;
        for (id, name, _) in cursor::COLORS {
            let b = gtk::ToggleButton::new();
            b.add_css_class("swatch");
            b.set_halign(gtk::Align::Start);
            b.set_size_request(px(50), px(50));
            b.add_css_class(&format!("sw-{id}"));
            b.set_tooltip_text(Some(name));
            b.set_active(*id == cur.cursor_color);
            match &group {
                Some(g) => b.set_group(Some(g)),
                None => group = Some(b.clone()),
            }
            let weak = Rc::downgrade(self);
            b.connect_toggled(move |b| {
                if let (true, Some(u)) = (b.is_active(), weak.upgrade()) {
                    u.change(|s| s.cursor_color = id.to_string());
                    u.apply_cursor();
                }
            });
            colors.insert(&b, -1);
        }
        row(&card, "Colour", "", &colors, true);
        let weak = Rc::downgrade(self);
        row(
            &card,
            "Size",
            "",
            &choice(&opts(cursor::SIZES), &cur.cursor_size.to_string(), move |id| {
                if let Some(u) = weak.upgrade() {
                    u.change(|s| s.cursor_size = id.parse().unwrap_or(28));
                    u.apply_cursor();
                }
            }),
            true,
        );

        // ---- playback ----
        let card = section(&v, "PLAYBACK");
        let q: Vec<(String, String)> = settings::QUALITIES
            .iter()
            .map(|(b, l, _)| (b.to_string(), if *b == 0 { "Original".to_string() } else { l.to_string() }))
            .collect();
        let weak = Rc::downgrade(self);
        row(
            &card,
            "Default quality",
            "Original plays the file as it is. Lower settings make the server convert the video \
             (uses server CPU; good for slow Wi-Fi). You can also change it in the player with the ⚙ icon.",
            &choice(&q, &cur.bitrate.to_string(), move |id| {
                if let Some(u) = weak.upgrade() {
                    u.change(|s| s.bitrate = id.parse().unwrap_or(0));
                }
            }),
            true,
        );
        let sw = gtk::Switch::new();
        sw.set_active(cur.autoplay);
        let weak = Rc::downgrade(self);
        sw.connect_active_notify(move |sw| {
            if let Some(u) = weak.upgrade() {
                u.change(|s| s.autoplay = sw.is_active());
            }
        });
        row(
            &card,
            "Autoplay next episode",
            "Near the end of an episode an Up Next card counts down, then the next episode plays. \
             Cancel on the card stops it for that episode.",
            &sw,
            false,
        );
        let weak = Rc::downgrade(self);
        row(
            &card,
            "Show Up Next",
            "How long before the end the card appears (or when the credits start, if your server marks them).",
            &choice(&opts(settings::UPNEXT_SECS), &cur.upnext_secs.to_string(), move |id| {
                if let Some(u) = weak.upgrade() {
                    u.change(|s| s.upnext_secs = id.parse().unwrap_or(30));
                }
            }),
            true,
        );
        let weak = Rc::downgrade(self);
        row(
            &card,
            "Countdown",
            "Once the card shows, how long until the next episode starts. Pausing pauses the countdown; \
             if the episode ends first, the next one starts then.",
            &choice(&opts(settings::COUNTDOWN_SECS), &cur.countdown_secs.to_string(), move |id| {
                if let Some(u) = weak.upgrade() {
                    u.change(|s| s.countdown_secs = id.parse().unwrap_or(30));
                }
            }),
            true,
        );
        let sw = gtk::Switch::new();
        sw.set_active(cur.embed);
        let weak = Rc::downgrade(self);
        sw.connect_active_notify(move |sw| {
            if let Some(u) = weak.upgrade() {
                u.change(|s| s.embed = sw.is_active());
            }
        });
        row(&card, "Play inside JellyXR", "Off: videos open in their own mpv window.", &sw, false);
        let weak = Rc::downgrade(self);
        row(
            &card,
            "Hardware decoding",
            "Auto may save CPU if the GPU decoder works with this mpv; Off is the tested default.",
            &choice(&opts(settings::HWDEC), &cur.hwdec, move |id| {
                if let Some(u) = weak.upgrade() {
                    u.change(|s| s.hwdec = id.to_string());
                }
            }),
            true,
        );

        // ---- advanced ----
        let card = section(&v, "ADVANCED");
        let active = std::env::var("GSK_RENDERER").unwrap_or_default();
        let weak = Rc::downgrade(self);
        let restart = gtk::Button::with_label("Restart JellyXR now");
        restart.set_halign(gtk::Align::Start);
        restart.set_visible(false);
        let r2 = restart.clone();
        let active2 = active.clone();
        row(
            &card,
            "Interface renderer",
            &format!("How GTK draws this window. Takes effect after a restart. Running now: {}.",
                if active.is_empty() { "default" } else { &active }),
            &choice(&opts(settings::RENDERERS), &cur.renderer, move |id| {
                if let Some(u) = weak.upgrade() {
                    u.change(|s| s.renderer = id.to_string());
                    r2.set_visible(id != active2.as_str());
                }
            }),
            true,
        );
        let weak = Rc::downgrade(self);
        restart.connect_clicked(move |_| {
            if let Some(u) = weak.upgrade() {
                if u.playing.get() {
                    u.toast("Stop the video first.");
                    return;
                }
                RESTART.store(true, Ordering::SeqCst);
                u.window.close();
            }
        });
        card.append(&restart);
        let weak = Rc::downgrade(self);
        row(
            &card,
            "Video output",
            "How mpv draws the video. Applies to the next video. If the picture stays black, go back to the default.",
            &choice(&opts(settings::VIDEO_OUTPUTS), &cur.video_output, move |id| {
                if let Some(u) = weak.upgrade() {
                    u.change(|s| s.video_output = id.to_string());
                }
            }),
            true,
        );
        // what Auto would pick right now (DNS may block: work it out off the UI thread)
        let auto_now = label("", &["setting-help"]);
        auto_now.set_wrap(true);
        let refresh_auto: Rc<dyn Fn()> = {
            let (weak, auto_now) = (Rc::downgrade(self), auto_now.clone());
            Rc::new(move || {
                let Some(u) = weak.upgrade() else { return };
                let (s, server, l) = (u.settings.borrow().clone(), u.api().server, auto_now.clone());
                glib::spawn_future_local(async move {
                    if let Ok((mib, why)) = gio::spawn_blocking(move || s.buffer_plan(&server)).await {
                        l.set_text(&format!("Next video: {mib} MB ahead + {} MB behind ({why}).", mib / 3));
                    }
                });
            })
        };
        let weak = Rc::downgrade(self);
        let r2 = refresh_auto.clone();
        row(
            &card,
            "Video buffer",
            "How much video mpv downloads ahead (plus a third of that behind, for quick rewinds). \
             Auto uses a small buffer when the server is on your home network, and a bigger one \
             over a VPN or the internet.",
            &choice(&opts(settings::BUFFERS), &cur.video_buffer.to_string(), move |id| {
                if let Some(u) = weak.upgrade() {
                    u.change(|s| s.video_buffer = id.parse().unwrap_or(0));
                    r2();
                }
            }),
            true,
        );
        let weak = Rc::downgrade(self);
        let r2 = refresh_auto.clone();
        row(
            &card,
            "Memory use",
            "Low hides all poster, episode and backdrop pictures (tiles show the title, \
             episode number and series instead), and uses a smaller Auto buffer and fewer \
             decoder threads. High uses a bigger Auto buffer. A fixed buffer size above is not changed.",
            &choice(&opts(settings::MEMORY_MODES), &cur.memory_mode, move |id| {
                if let Some(u) = weak.upgrade() {
                    let was_low = u.text_only();
                    u.change(|s| s.memory_mode = id.to_string());
                    if was_low != u.text_only() {
                        u.apply_ui_scale(UI_SCALE.load(Ordering::Relaxed)); // rebuilds the pages below
                    }
                    r2();
                }
            }),
            true,
        );
        card.append(&auto_now);
        refresh_auto();
        let extra = gtk::Entry::new();
        extra.set_text(&cur.mpv_extra);
        extra.set_placeholder_text(Some("e.g. --deband=yes --video-sync=display-resample"));
        extra.set_hexpand(true);
        let weak = Rc::downgrade(self);
        extra.connect_changed(move |e| {
            if let Some(u) = weak.upgrade() {
                u.change(|s| s.mpv_extra = e.text().to_string());
            }
        });
        row(&card, "Extra mpv options", "Added to mpv's command line for the next video.", &extra, true);
        let (bytes, files) = dir_size(&images::dir());
        let clear = gtk::Button::with_label(&format!("Clear ({files} images, {:.1} MB)", bytes as f64 / 1e6));
        let weak = Rc::downgrade(self);
        clear.connect_clicked(move |b| {
            let dir = images::dir();
            if let Ok(rd) = std::fs::read_dir(&dir) {
                for e in rd.flatten() {
                    if e.path().extension().map(|x| x == "jpg").unwrap_or(false) {
                        let _ = std::fs::remove_file(e.path());
                    }
                }
            }
            b.set_label("Cleared");
            b.set_sensitive(false);
            if let Some(u) = weak.upgrade() {
                u.toast("Poster cache cleared. Posters download again when shown.");
            }
        });
        row(&card, "Poster cache", "Posters are kept on disk so pages open quickly.", &clear, false);
        let reset = gtk::Button::with_label("Reset all settings");
        let weak = Rc::downgrade(self);
        reset.connect_clicked(move |_| {
            let Some(u) = weak.upgrade() else { return };
            u.change(|s| *s = Settings::default());
            u.apply_ui_scale(100);
            u.back();
            u.open_settings();
            u.toast("Settings reset. A renderer change needs a restart.");
        });
        row(&card, "Defaults", "Put every setting back to how JellyXR ships.", &reset, false);

        // ---- debug ----
        let card = section(&v, "DEBUG");
        let sw = gtk::Switch::new();
        sw.set_active(cur.show_stats);
        let weak = Rc::downgrade(self);
        sw.connect_active_notify(move |sw| {
            if let Some(u) = weak.upgrade() {
                u.change(|s| s.show_stats = sw.is_active());
            }
        });
        row(&card, "Playback statistics", "Show mpv's frame, cache and decoder stats over the video.", &sw, false);
        let info = label("", &["mono"]);
        info.set_selectable(true);
        info.set_wrap(true);
        info.set_margin_top(px(12));
        info.set_margin_bottom(px(12));
        card.append(&info);

        // ---- sign out ----
        let out = gtk::Button::with_label("Sign out");
        out.add_css_class("danger");
        out.set_halign(gtk::Align::Start);
        out.set_margin_top(px(30));
        let weak = Rc::downgrade(self);
        out.connect_clicked(move |_| {
            if let Some(u) = weak.upgrade() {
                u.logout();
            }
        });
        v.append(&out);

        let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
        page.append(&scrolled(&v));
        self.push(&page, "Settings", None);

        // static facts, fetched once
        let static_info: Rc<RefCell<String>> = Rc::new(RefCell::new(String::new()));
        let api = self.api();
        let si = static_info.clone();
        glib::spawn_future_local(async move {
            let r = gio::spawn_blocking(move || {
                let server = api.server_info().ok();
                let mpv = std::process::Command::new("flatpak")
                    .args(["info", crate::player::MPV_APP])
                    .output()
                    .ok()
                    .and_then(|o| {
                        String::from_utf8_lossy(&o.stdout)
                            .lines()
                            .find(|l| l.trim_start().starts_with("Version:"))
                            .map(|l| l.trim().trim_start_matches("Version:").trim().to_string())
                    });
                (server, mpv)
            })
            .await;
            if let Ok((server, mpv)) = r {
                let server = server
                    .map(|s| format!("{} {}", s.server_name.unwrap_or_default(), s.version.unwrap_or_default()))
                    .unwrap_or_else(|| "unreachable".into());
                *si.borrow_mut() = format!(
                    "Jellyfin server  {server}\nmpv              {}",
                    mpv.unwrap_or_else(|| "not installed (flatpak io.mpv.Mpv)".into())
                );
            }
        });
        // live info while the page is shown
        let display = gtk::gdk::Display::default()
            .map(|d| d.type_().name().trim_start_matches("Gdk").trim_end_matches("Display").to_string())
            .unwrap_or_default();
        let render = move |info: &gtk::Label, extra: &str| {
            let me = memory("self").map(|(r, p)| format!("{r:.0} MB RSS, {p:.0} MB PSS")).unwrap_or_default();
            let mpv: Vec<String> = mpv_pids()
                .iter()
                .filter_map(|p| memory(p))
                .map(|(r, p)| format!("{r:.0} MB RSS, {p:.0} MB PSS"))
                .collect();
            info.set_text(&format!(
                "JellyXR          {}  (GTK {}.{}.{}, {display}, renderer {})\n\
                 Memory           {me}\n\
                 mpv memory       {}\n\
                 {extra}\n\
                 Settings         {}\n\
                 Poster cache     {}",
                env!("CARGO_PKG_VERSION"),
                gtk::major_version(),
                gtk::minor_version(),
                gtk::micro_version(),
                std::env::var("GSK_RENDERER").unwrap_or_else(|_| "default".into()),
                if mpv.is_empty() { "not running".to_string() } else { mpv.join(" + ") },
                crate::config::config_dir().join("settings.json").display(),
                images::dir().display(),
            ));
        };
        render(&info, "");
        let pw = page.downgrade();
        glib::timeout_add_local(std::time::Duration::from_secs(2), move || {
            let Some(p) = pw.upgrade() else { return glib::ControlFlow::Break };
            if p.parent().is_none() {
                return glib::ControlFlow::Break;
            }
            if p.is_mapped() {
                render(&info, &static_info.borrow());
            }
            glib::ControlFlow::Continue
        });
        let _ = server_l;
    }
}
