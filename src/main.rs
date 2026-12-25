//! JellyXR: a lightweight Jellyfin client for VR desktops (plain GTK4, no web engine).

mod api;
mod config;
mod cursor;
mod images;
mod net;
mod player;
mod settings;
mod settings_page;
mod videohost;

use api::{Api, ApiError, Item};
use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use settings::Settings;

pub const APP_ID: &str = "io.github.jellyxr";

/// Sizes in px are multiplied by the interface scale (see `scaled_css`).
const CSS: &str = r#"
window, .page { background-color: #101010; color: #ececec; font-size: 20px; }
headerbar { background: #101010; min-height: 72px; padding: 4px 18px; box-shadow: none; border: none; }
headerbar button { min-height: 54px; min-width: 54px; padding: 0 20px; font-size: 20px; font-weight: 600;
                   background: transparent; border-radius: 999px; }
headerbar button:hover { background: rgba(255,255,255,0.10); }
headerbar button image { -gtk-icon-size: 24px; }
.hb-title { font-size: 22px; font-weight: 700; }
button { min-height: 58px; padding: 0 28px; border-radius: 12px; font-size: 20px; font-weight: 600;
         background: rgba(255,255,255,0.08); color: #ececec; border: none; box-shadow: none; }
button:hover { background: rgba(255,255,255,0.16); }
button.primary, button:checked { background: #00a4dc; color: #ffffff; }
button.primary:hover, button:checked:hover { background: #24b6ea; }
button.danger { background: rgba(255,90,80,0.14); color: #ff8a80; }
button.danger:hover { background: rgba(255,90,80,0.26); }
button.avatar-btn { padding: 0; min-width: 52px; min-height: 52px; border-radius: 999px; }
button:focus-visible, row:focus-visible { outline: 3px solid #00a4dc; outline-offset: 2px; }
flowboxchild:focus-visible .tile-img, gridview > child:focus-visible .tile-img { outline: 4px solid #00a4dc; outline-offset: 0; }
entry, passwordentry { min-height: 60px; font-size: 21px; padding: 0 18px; border-radius: 12px;
         background: rgba(255,255,255,0.07); color: #fff; border: 2px solid transparent; }
entry:focus-within, passwordentry:focus-within { border-color: #00a4dc; }
.h1 { font-size: 44px; font-weight: 800; }
.h2 { font-size: 26px; font-weight: 700; margin-top: 20px; }
.dim { color: #a0a0a0; }
.err { color: #ff8a80; }
.overview { font-size: 20px; color: #d0d0d0; }
.tile-img { border-radius: 10px; background: #1e1e1e; }
.tile-title { font-weight: 600; font-size: 18px; }
.tile-sub { font-size: 16px; color: #a0a0a0; }
.noimg { font-size: 18px; color: #6b6b6b; }
flowbox, gridview, list { background: transparent; }
flowboxchild, gridview > child { padding: 10px; border-radius: 14px; background: transparent; }
flowboxchild:hover .tile-img, gridview > child:hover .tile-img { box-shadow: 0 0 0 4px #00a4dc; }
row { padding: 12px; border-radius: 14px; margin: 4px 0; background: transparent; }
row:hover { background: rgba(255,255,255,0.06); }
progressbar.tile-progress trough { min-height: 6px; background: rgba(0,0,0,0.6); border-radius: 0; }
progressbar.tile-progress progress { min-height: 6px; background: #00a4dc; border-radius: 0; }
.badge { background: #00a4dc; color: #ffffff; border-radius: 999px; min-width: 34px; min-height: 34px;
         margin: 8px; font-weight: 800; font-size: 18px; }
scrollbar { background: transparent; }
scrollbar slider { min-width: 12px; min-height: 12px; border-radius: 6px; background: rgba(255,255,255,0.25); }
.toast { background: #262626; padding: 18px 30px; border-radius: 16px; margin: 28px; font-size: 20px; }
.nowplaying { background: #171717; border-top: 3px solid #00a4dc; padding: 12px 24px 16px 24px; }
.np-title { font-size: 22px; font-weight: 700; }
.np-time { font-size: 20px; color: #c9c9c9; font-feature-settings: "tnum"; }
scale trough { min-height: 8px; border-radius: 4px; background: rgba(255,255,255,0.18); }
scale highlight { background: #00a4dc; border-radius: 4px; }
scale slider { min-width: 30px; min-height: 30px; border-radius: 999px; background: #ffffff; margin: -11px; }
button.stop { background: #b3261e; color: #ffffff; }
.video-page { background: #000000; }
.qc-code { font-size: 80px; font-weight: 800; letter-spacing: 10px; color: #00a4dc; }
.textcard { background-image: linear-gradient(135deg, #1f2a33 0%, #161a1f 100%); }
.tc-series { font-size: 16px; font-weight: 700; color: #00a4dc; letter-spacing: 1px; }
.tc-title { font-size: 24px; font-weight: 800; color: #ffffff; }
.tc-code { font-size: 17px; font-weight: 600; color: #b8b8b8; }
.avatar { border-radius: 999px; background: #00a4dc; color: #ffffff; font-weight: 800; font-size: 22px; }
.avatar-big { font-size: 52px; }
.backdrop-fade { background-image: linear-gradient(to bottom, rgba(16,16,16,0.25) 0%, rgba(16,16,16,0.55) 50%, #101010 100%); }
.card { background: rgba(255,255,255,0.05); border-radius: 16px; padding: 10px 26px; }
.section { font-size: 15px; font-weight: 800; color: #00a4dc; letter-spacing: 2px; margin-top: 26px; margin-bottom: 4px; }
.setting-row { min-height: 76px; }
.setting-name { font-size: 20px; font-weight: 600; }
.setting-help { font-size: 16px; color: #a0a0a0; }
.mono { font-family: monospace; font-size: 17px; color: #c9c9c9; }
switch { min-width: 72px; min-height: 38px; border-radius: 999px; background: rgba(255,255,255,0.18); border: none; }
switch:checked { background: #00a4dc; }
switch slider { min-width: 34px; min-height: 34px; border-radius: 999px; background: #ffffff; margin: 2px; }
.seg button { min-height: 50px; padding: 0 20px; font-size: 18px; }
.seg button.swatch { min-width: 50px; min-height: 50px; padding: 0; border-radius: 999px; border: 3px solid transparent; }
.seg button.swatch:checked { border-color: #ffffff; }
.sw-blue { background: #00A4DC; } .sw-white { background: #FFFFFF; } .sw-pink { background: #FF4FA3; }
.sw-purple { background: #A970FF; } .sw-green { background: #3DDC84; } .sw-yellow { background: #FFD23F; }
.sw-orange { background: #FF8A3D; } .sw-red { background: #FF5252; }
.sw-blue:hover, .sw-blue:checked { background: #00A4DC; } .sw-white:hover, .sw-white:checked { background: #FFFFFF; }
.sw-pink:hover, .sw-pink:checked { background: #FF4FA3; } .sw-purple:hover, .sw-purple:checked { background: #A970FF; }
.sw-green:hover, .sw-green:checked { background: #3DDC84; } .sw-yellow:hover, .sw-yellow:checked { background: #FFD23F; }
.sw-orange:hover, .sw-orange:checked { background: #FF8A3D; } .sw-red:hover, .sw-red:checked { background: #FF5252; }
button.tile-x { min-width: 48px; min-height: 48px; padding: 0; margin: 8px; border-radius: 999px;
                background: rgba(0,0,0,0.6); color: #ffffff; opacity: 0; }
button.tile-x image { -gtk-icon-size: 22px; }
button.tile-x:hover { background: #d23a30; }
flowboxchild:hover button.tile-x { opacity: 1; }
"#;

/// Interface scale in percent (Settings → Interface).
static UI_SCALE: AtomicU32 = AtomicU32::new(100);

/// Scale a size in px by the interface scale.
fn px(n: i32) -> i32 {
    ((n as f64) * UI_SCALE.load(Ordering::Relaxed) as f64 / 100.0).round() as i32
}

/// The stylesheet with every `<number>px` multiplied by the interface scale.
fn scaled_css() -> String {
    let f = UI_SCALE.load(Ordering::Relaxed) as f64 / 100.0;
    let mut out = String::with_capacity(CSS.len());
    let b = CSS.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        let starts_num = c.is_ascii_digit() && (i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'#'));
        if starts_num {
            let mut j = i;
            while j < b.len() && (b[j].is_ascii_digit() || b[j] == b'.') {
                j += 1;
            }
            if CSS[j..].starts_with("px") {
                let v: f64 = CSS[i..j].parse().unwrap_or(0.0);
                let scaled = if v == 0.0 { 0.0 } else { (v * f).round().max(1.0) };
                out.push_str(&format!("{scaled}px"));
                i = j + 2;
                continue;
            }
            out.push_str(&CSS[i..j]);
            i = j;
            continue;
        }
        out.push(c as char);
        i += 1;
    }
    out
}

/// Give freed heap memory back to the system. glibc keeps it reserved
/// otherwise, so the app would stay at its peak after closing a big page.
fn trim_memory() {
    unsafe extern "C" {
        fn malloc_trim(pad: usize) -> i32;
    }
    // SAFETY: glibc call, no arguments to get wrong; safe from any thread.
    unsafe { malloc_trim(0) };
}

/// Trim shortly after a page closes, once its widgets and images are freed.
fn trim_memory_soon() {
    glib::timeout_add_local_once(std::time::Duration::from_millis(1500), trim_memory);
}

/// Set when the user asks for a restart (e.g. after changing the renderer).
static RESTART: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy)]
enum Shape {
    Poster,
    Wide,
    Row,
    BigPoster,
    BigWide,
}

impl Shape {
    fn size(self) -> (i32, i32) {
        match self {
            Shape::Poster => (px(200), px(300)),
            Shape::Wide => (px(336), px(189)),
            Shape::Row => (px(288), px(162)),
            Shape::BigPoster => (px(300), px(450)),
            Shape::BigWide => (px(520), px(293)),
        }
    }
    fn wide(self) -> bool {
        !matches!(self, Shape::Poster | Shape::BigPoster)
    }
}

fn hms(s: f64) -> String {
    let s = s.max(0.0) as u64;
    let (h, m, sec) = (s / 3600, s / 60 % 60, s % 60);
    if h > 0 { format!("{h}:{m:02}:{sec:02}") } else { format!("{m}:{sec:02}") }
}

fn runtime(s: f64) -> Option<String> {
    let m = (s / 60.0).round() as u64;
    match m {
        0 => None,
        m if m >= 60 => Some(format!("{}h {:02}m", m / 60, m % 60)),
        m => Some(format!("{m} min")),
    }
}

fn label(text: &str, classes: &[&str]) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    l.set_xalign(0.0);
    for c in classes {
        l.add_css_class(c);
    }
    l
}

fn clear(b: &gtk::Box) {
    while let Some(c) = b.first_child() {
        b.remove(&c);
    }
}

fn scrolled(child: &impl IsA<gtk::Widget>) -> gtk::ScrolledWindow {
    let sw = gtk::ScrolledWindow::new();
    sw.set_hscrollbar_policy(gtk::PolicyType::Never);
    sw.set_overlay_scrolling(false); // real, grabbable scrollbars for laser pointers
    sw.set_vexpand(true);
    sw.set_child(Some(child));
    sw
}

fn padded_vbox(spacing: i32) -> gtk::Box {
    let v = gtk::Box::new(gtk::Orientation::Vertical, spacing);
    v.set_margin_top(px(24));
    v.set_margin_bottom(px(32));
    v.set_margin_start(px(40));
    v.set_margin_end(px(40));
    v
}

fn icon_button(icon: &str, text: &str) -> gtk::Button {
    let b = gtk::Button::new();
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    row.append(&gtk::Image::from_icon_name(icon));
    if !text.is_empty() {
        row.append(&gtk::Label::new(Some(text)));
    }
    b.set_child(Some(&row));
    b
}

/// Round avatar: the user's picture, or their initial on the accent colour.
fn avatar(size: i32, big: bool) -> (gtk::Overlay, gtk::Label, gtk::Picture) {
    let ov = gtk::Overlay::new();
    ov.add_css_class("avatar");
    ov.set_overflow(gtk::Overflow::Hidden);
    ov.set_size_request(size, size);
    ov.set_halign(gtk::Align::Center);
    ov.set_valign(gtk::Align::Center);
    let l = gtk::Label::new(Some(""));
    if big {
        l.add_css_class("avatar-big");
    }
    ov.set_child(Some(&l));
    let pic = gtk::Picture::new();
    pic.set_content_fit(gtk::ContentFit::Cover);
    pic.set_can_shrink(true);
    pic.set_size_request(size, size);
    ov.add_overlay(&pic);
    (ov, l, pic)
}

fn item_subtitle(it: &Item) -> String {
    let mut parts: Vec<String> = Vec::new();
    match it.kind.as_str() {
        "Episode" => {
            if let Some(c) = it.ep_code() {
                parts.push(c);
            }
        }
        "Series" => {
            if let Some(y) = it.production_year {
                parts.push(y.to_string());
            }
            if it.unplayed() > 0 {
                parts.push(format!("{} unwatched", it.unplayed()));
            }
        }
        _ => {
            if let Some(y) = it.production_year {
                parts.push(y.to_string());
            }
        }
    }
    if let Some(p) = it.progress() {
        if let Some(r) = runtime(it.runtime_secs() * (1.0 - p)) {
            parts.push(format!("{r} left"));
        }
    }
    parts.join(" · ")
}

struct Entry {
    name: String,
    title: String,
    reload: Option<Rc<dyn Fn()>>,
    focus: RefCell<Option<glib::WeakRef<gtk::Widget>>>,
    /// Previous / next episode (id, name) for the header buttons on an episode page.
    nav: RefCell<(Option<(String, String)>, Option<(String, String)>)>,
}

struct Ui {
    window: gtk::ApplicationWindow,
    stack: gtk::Stack,
    history: RefCell<Vec<Entry>>,
    title: gtk::Label,
    header: gtk::HeaderBar,
    /// Window size before playback resized it to the video's shape.
    saved_size: Cell<Option<(i32, i32)>>,
    back_btn: gtk::Button,
    home_btn: gtk::Button,
    profile_btn: gtk::Button,
    prev_btn: gtk::Button,
    next_btn: gtk::Button,
    profile_initial: gtk::Label,
    profile_pic: gtk::Picture,
    me: RefCell<Option<api::User>>,
    avatar_tex: RefCell<Option<gdk::Texture>>,
    css: gtk::CssProvider,
    settings: RefCell<Settings>,
    toast_label: gtk::Label,
    toast_rev: gtk::Revealer,
    toast_src: RefCell<Option<glib::SourceId>>,
    api: RefCell<Option<Api>>,
    counter: Cell<u32>,
    playing: Cell<bool>,
    /// Stack name of the embedded player page while a video plays.
    player_page: RefCell<Option<String>>,
    status: player::Shared,
    np_rev: gtk::Revealer,
    np_title: gtk::Label,
    np_time: gtk::Label,
    np_scale: gtk::Scale,
    np_pause: gtk::Button,
    np_last_seek: Cell<std::time::Instant>,
}

impl Ui {
    fn build(app: &gtk::Application) {
        let settings = Settings::load();
        UI_SCALE.store(settings.ui_scale, Ordering::Relaxed);
        let provider = gtk::CssProvider::new();
        provider.load_from_string(&scaled_css());
        if let Some(display) = gdk::Display::default() {
            gtk::style_context_add_provider_for_display(&display, &provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
        }
        if let Some(s) = gtk::Settings::default() {
            s.set_gtk_application_prefer_dark_theme(true);
        }
        gtk::Window::set_default_icon_name(APP_ID);

        let window = gtk::ApplicationWindow::builder()
            .application(app)
            .title("JellyXR")
            .icon_name(APP_ID)
            .default_width(1280)
            .default_height(820)
            .build();

        let header = gtk::HeaderBar::new();
        // Steam's window bar already has minimise / maximise / close.
        header.set_show_title_buttons(false);
        let back_btn = icon_button("go-previous-symbolic", "Back");
        let home_btn = icon_button("go-home-symbolic", "Home");
        let profile_btn = gtk::Button::new();
        profile_btn.add_css_class("avatar-btn");
        profile_btn.set_tooltip_text(Some("Profile and settings"));
        let (av, profile_initial, profile_pic) = avatar(46, false);
        profile_btn.set_child(Some(&av));
        let title = gtk::Label::new(Some("JellyXR"));
        title.add_css_class("hb-title");
        title.set_ellipsize(gtk::pango::EllipsizeMode::End);
        // previous / next episode, shown on episode pages
        let prev_btn = icon_button("media-skip-backward-symbolic", "Previous");
        prev_btn.set_tooltip_text(Some("Previous episode"));
        let next_btn = gtk::Button::new();
        {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
            row.append(&gtk::Label::new(Some("Next")));
            row.append(&gtk::Image::from_icon_name("media-skip-forward-symbolic"));
            next_btn.set_child(Some(&row));
        }
        next_btn.set_tooltip_text(Some("Next episode"));
        for b in [&prev_btn, &next_btn] {
            b.add_css_class("hb-nav");
            b.set_visible(false);
        }
        header.pack_start(&back_btn);
        header.pack_start(&home_btn);
        header.pack_start(&prev_btn);
        header.set_title_widget(Some(&title));
        header.pack_end(&profile_btn);
        header.pack_end(&next_btn);
        window.set_titlebar(Some(&header));

        let stack = gtk::Stack::new();
        stack.set_transition_type(gtk::StackTransitionType::Crossfade);
        stack.set_transition_duration(120);
        let overlay = gtk::Overlay::new();
        overlay.set_child(Some(&stack));
        let toast_label = gtk::Label::new(None);
        toast_label.add_css_class("toast");
        toast_label.set_wrap(true);
        let toast_rev = gtk::Revealer::new();
        toast_rev.set_child(Some(&toast_label));
        toast_rev.set_halign(gtk::Align::Center);
        toast_rev.set_valign(gtk::Align::End);
        toast_rev.set_transition_type(gtk::RevealerTransitionType::SlideUp);
        toast_rev.set_can_target(false);
        overlay.add_overlay(&toast_rev);
        overlay.set_vexpand(true);

        // ---- Now Playing bar: on-screen controls for mpv (no keyboard in VR) ----
        let np = gtk::Box::new(gtk::Orientation::Vertical, 8);
        np.add_css_class("nowplaying");
        let np_top = gtk::Box::new(gtk::Orientation::Horizontal, 16);
        let np_title = label("", &["np-title"]);
        np_title.set_ellipsize(gtk::pango::EllipsizeMode::End);
        np_title.set_hexpand(true);
        let np_time = label("", &["np-time"]);
        np_top.append(&label("Now playing", &["dim"]));
        np_top.append(&np_title);
        np_top.append(&np_time);
        np.append(&np_top);
        let np_scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 1.0, 1.0);
        np_scale.set_draw_value(false);
        np_scale.add_css_class("seek");
        np_scale.set_margin_top(6);
        np_scale.set_margin_bottom(6);
        np.append(&np_scale);
        let np_buttons = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        np_buttons.set_halign(gtk::Align::Center);
        let np_pause = gtk::Button::with_label("⏸  Pause");
        np_pause.add_css_class("primary");
        np_pause.set_size_request(200, -1);
        let mk = |text: &str, cmd: serde_json::Value| {
            let b = gtk::Button::with_label(text);
            b.connect_clicked(move |_| {
                player::command(cmd.clone());
            });
            b
        };
        np_buttons.append(&mk("⏪  10 s", serde_json::json!(["seek", -10, "relative"])));
        np_buttons.append(&np_pause);
        np_buttons.append(&mk("30 s  ⏩", serde_json::json!(["seek", 30, "relative"])));
        np_buttons.append(&mk("Subtitles", serde_json::json!(["cycle", "sub"])));
        np_buttons.append(&mk("Audio", serde_json::json!(["cycle", "audio"])));
        np_buttons.append(&mk("⛶  Fullscreen", serde_json::json!(["cycle", "fullscreen"])));
        let stop = mk("■  Stop", serde_json::json!(["quit"]));
        stop.add_css_class("stop");
        np_buttons.append(&stop);
        np.append(&np_buttons);
        np_pause.connect_clicked(|_| {
            player::command(serde_json::json!(["cycle", "pause"]));
        });
        let np_rev = gtk::Revealer::new();
        np_rev.set_child(Some(&np));
        np_rev.set_transition_type(gtk::RevealerTransitionType::SlideUp);
        np_rev.set_reveal_child(false);

        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.append(&overlay);
        root.append(&np_rev);
        window.set_child(Some(&root));

        let ui = Rc::new(Ui {
            window,
            stack,
            history: RefCell::new(Vec::new()),
            title,
            header,
            saved_size: Cell::new(None),
            back_btn,
            home_btn,
            profile_btn,
            prev_btn,
            next_btn,
            profile_initial,
            profile_pic,
            me: RefCell::new(None),
            avatar_tex: RefCell::new(None),
            css: provider,
            settings: RefCell::new(settings),
            toast_label,
            toast_rev,
            toast_src: RefCell::new(None),
            api: RefCell::new(None),
            counter: Cell::new(0),
            playing: Cell::new(false),
            player_page: RefCell::new(None),
            status: Default::default(),
            np_rev,
            np_title,
            np_time,
            np_scale,
            np_pause,
            np_last_seek: Cell::new(std::time::Instant::now()),
        });

        let w = Rc::downgrade(&ui);
        ui.np_scale.connect_change_value(move |_, _, v| {
            if let Some(u) = w.upgrade() {
                u.np_last_seek.set(std::time::Instant::now());
                player::command(serde_json::json!(["seek", v, "absolute+keyframes"]));
            }
            glib::Propagation::Proceed
        });

        let w = Rc::downgrade(&ui);
        ui.back_btn.connect_clicked(move |_| {
            if let Some(u) = w.upgrade() {
                u.back();
            }
        });
        let w = Rc::downgrade(&ui);
        ui.home_btn.connect_clicked(move |_| {
            if let Some(u) = w.upgrade() {
                u.go_home();
            }
        });
        let w = Rc::downgrade(&ui);
        for (b, is_next) in [(ui.prev_btn.clone(), false), (ui.next_btn.clone(), true)] {
            let weak = Rc::downgrade(&ui);
            b.connect_clicked(move |_| {
                let Some(u) = weak.upgrade() else { return };
                let target = u.history.borrow().last().and_then(|e| {
                    let n = e.nav.borrow();
                    if is_next { n.1.clone() } else { n.0.clone() }
                });
                if let Some((id, name)) = target {
                    u.swap_details(id, name);
                }
            });
        }
        ui.profile_btn.connect_clicked(move |_| {
            if let Some(u) = w.upgrade() {
                u.open_settings();
            }
        });

        // Back: Escape, Alt+Left, BackSpace (outside text fields), mouse back button.
        let keys = gtk::EventControllerKey::new();
        let w = Rc::downgrade(&ui);
        keys.connect_key_pressed(move |_, key, _, state| {
            let Some(u) = w.upgrade() else { return glib::Propagation::Proceed };
            let in_text = GtkWindowExt::focus(&u.window).map(|f| f.is::<gtk::Text>()).unwrap_or(false);
            let alt = state.contains(gdk::ModifierType::ALT_MASK);
            let is_back = key == gdk::Key::Escape
                || key == gdk::Key::Back
                || (alt && key == gdk::Key::Left)
                || (key == gdk::Key::BackSpace && !in_text);
            if is_back && u.history.borrow().len() > 1 {
                u.back();
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        ui.window.add_controller(keys);
        let mouse_back = gtk::GestureClick::new();
        mouse_back.set_button(8);
        let w = Rc::downgrade(&ui);
        mouse_back.connect_pressed(move |_, _, _, _| {
            if let Some(u) = w.upgrade() {
                u.back();
            }
        });
        ui.window.add_controller(mouse_back);

        ui.apply_cursor();
        let cfg = config::Config::load();
        if cfg.logged_in() {
            *ui.api.borrow_mut() = Some(Api::new(&cfg.server, &cfg.token, &cfg.user_id));
            ui.show_home();
            ui.load_profile();
        } else {
            ui.show_login(&cfg.server);
        }
        ui.window.present();

        // Keep the Ui alive for as long as the window exists.
        let keep = RefCell::new(Some(ui.clone()));
        ui.window.connect_close_request(move |_| {
            keep.borrow_mut().take();
            glib::Propagation::Proceed
        });
    }

    /// Set JellyXR's pointer on the window (child widgets and the video inherit it).
    fn apply_cursor(&self) {
        let s = self.settings.borrow();
        let c = cursor::make(&s.cursor_style, &s.cursor_color, s.cursor_size);
        self.window.set_cursor(c.as_ref());
    }

    fn api(&self) -> Api {
        self.api.borrow().clone().unwrap_or_else(|| Api::new("", "", ""))
    }

    // ---------- navigation ----------

    fn update_header(&self) {
        let h = self.history.borrow();
        let logged_in = self.api.borrow().is_some();
        self.back_btn.set_visible(h.len() > 1);
        self.home_btn.set_visible(logged_in && h.len() > 1);
        let in_settings = h.last().map(|e| e.title == "Settings").unwrap_or(false);
        self.profile_btn.set_visible(logged_in && !in_settings);
        let (prev, next) = h.last().map(|e| e.nav.borrow().clone()).unwrap_or((None, None));
        self.prev_btn.set_visible(prev.is_some());
        self.next_btn.set_visible(next.is_some());
        if let Some((_, n)) = &prev {
            self.prev_btn.set_tooltip_text(Some(&format!("Previous episode: {n}")));
        }
        if let Some((_, n)) = &next {
            self.next_btn.set_tooltip_text(Some(&format!("Next episode: {n}")));
        }
        let t = h.last().map(|e| e.title.clone()).unwrap_or_default();
        self.title.set_text(if t.is_empty() { "JellyXR" } else { &t });
        let wt = if t.is_empty() { "JellyXR".to_string() } else { format!("{t} — JellyXR") };
        self.window.set_title(Some(&wt));
    }

    fn push(&self, page: &impl IsA<gtk::Widget>, title: &str, reload: Option<Rc<dyn Fn()>>) {
        if let Some(top) = self.history.borrow().last() {
            *top.focus.borrow_mut() = GtkWindowExt::focus(&self.window).map(|f| f.downgrade());
        }
        let n = self.counter.get() + 1;
        self.counter.set(n);
        let name = format!("p{n}");
        page.add_css_class("page");
        self.stack.add_named(page, Some(&name));
        self.stack.set_visible_child_name(&name);
        self.history.borrow_mut().push(Entry {
            name,
            title: title.to_string(),
            reload,
            focus: RefCell::new(None),
            nav: RefCell::new((None, None)),
        });
        self.update_header();
    }

    /// Leaving the player page stops playback; the page closes once mpv has exited.
    fn stop_if_playing(&self) -> bool {
        if self.playing.get() && self.player_page.borrow().is_some() {
            player::command(serde_json::json!(["quit"]));
            return true;
        }
        false
    }

    fn back(&self) {
        let on_player = {
            let h = self.history.borrow();
            h.last().map(|e| Some(&e.name) == self.player_page.borrow().as_ref()).unwrap_or(false)
        };
        if on_player && self.stop_if_playing() {
            return;
        }
        let (old, prev, focus) = {
            let mut h = self.history.borrow_mut();
            if h.len() <= 1 {
                return;
            }
            let old = h.pop().unwrap();
            let top = h.last().unwrap();
            (old.name, top.name.clone(), top.focus.borrow().as_ref().and_then(|w| w.upgrade()))
        };
        self.stack.set_visible_child_name(&prev);
        if let Some(c) = self.stack.child_by_name(&old) {
            self.stack.remove(&c);
        }
        trim_memory_soon();
        self.update_header();
        match focus {
            Some(f) if f.root().is_some() => {
                f.grab_focus();
            }
            _ => self.focus_first(),
        }
    }

    fn reset(&self) {
        let names: Vec<String> = self.history.borrow_mut().drain(..).map(|e| e.name).collect();
        for n in names {
            if let Some(c) = self.stack.child_by_name(&n) {
                self.stack.remove(&c);
            }
        }
        trim_memory_soon();
    }

    fn go_home(&self) {
        if self.stop_if_playing() {
            return;
        }
        while self.history.borrow().len() > 1 {
            self.back();
        }
        self.reload_top();
    }

    fn reload_top(&self) {
        let r = self.history.borrow().last().and_then(|e| e.reload.clone());
        if let Some(r) = r {
            r();
        }
    }

    fn reload_all(&self) {
        let rs: Vec<Rc<dyn Fn()>> = self.history.borrow().iter().filter_map(|e| e.reload.clone()).collect();
        for r in rs {
            r();
        }
    }

    fn is_top(&self, page: &gtk::Box) -> bool {
        self.stack.visible_child().as_ref() == Some(page.upcast_ref())
    }

    fn focus_first(&self) {
        if let Some(c) = self.stack.visible_child() {
            c.child_focus(gtk::DirectionType::TabForward);
        }
    }

    /// Create a page whose content is (re)built by `loader`.
    fn new_page(self: &Rc<Self>, title: &str, loader: impl Fn(&Rc<Ui>, &gtk::Box) + 'static) {
        let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
        page.set_vexpand(true);
        page.set_hexpand(true);
        let weak = Rc::downgrade(self);
        let p = page.clone();
        let reload: Rc<dyn Fn()> = Rc::new(move || {
            if let Some(ui) = weak.upgrade() {
                clear(&p);
                trim_memory_soon();
                let l = label("Loading…", &["dim", "h2"]);
                l.set_halign(gtk::Align::Center);
                l.set_valign(gtk::Align::Center);
                l.set_vexpand(true);
                p.append(&l);
                loader(&ui, &p);
            }
        });
        self.push(&page, title, Some(reload.clone()));
        reload();
    }

    /// Run blocking `work` on a worker thread, then `done` on the GTK thread.
    fn run<T: Send + 'static>(
        self: &Rc<Self>,
        work: impl FnOnce() -> api::Res<T> + Send + 'static,
        done: impl FnOnce(&Rc<Ui>, T) + 'static,
    ) {
        let weak = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let r = gio::spawn_blocking(work).await;
            let Some(ui) = weak.upgrade() else { return };
            match r {
                Ok(Ok(v)) => done(&ui, v),
                Ok(Err(ApiError::Unauthorized)) => {
                    ui.toast("Your session has expired. Please sign in again.");
                    ui.forget_login();
                }
                Ok(Err(e)) => ui.toast(&e.to_string()),
                Err(_) => ui.toast("Internal error"),
            }
        });
    }

    fn toast(self: &Rc<Self>, msg: &str) {
        eprintln!("jellyxr: {msg}");
        self.toast_label.set_text(msg);
        self.toast_rev.set_reveal_child(true);
        if let Some(id) = self.toast_src.borrow_mut().take() {
            id.remove();
        }
        let weak = Rc::downgrade(self);
        let id = glib::timeout_add_seconds_local_once(5, move || {
            if let Some(u) = weak.upgrade() {
                u.toast_src.borrow_mut().take();
                u.toast_rev.set_reveal_child(false);
            }
        });
        *self.toast_src.borrow_mut() = Some(id);
    }

    // ---------- login ----------

    fn forget_login(self: &Rc<Self>) {
        let mut cfg = config::Config::load();
        if cfg.server.is_empty() {
            cfg.server = self.api().server;
        }
        cfg.token.clear();
        cfg.user_id.clear();
        if let Err(e) = cfg.save() {
            self.toast(&format!("Could not save settings: {e}"));
        }
        *self.api.borrow_mut() = None;
        self.me.borrow_mut().take();
        self.avatar_tex.borrow_mut().take();
        self.profile_pic.set_paintable(None::<&gdk::Paintable>);
        self.profile_initial.set_text("");
        self.show_login(&cfg.server);
    }

    fn logout(self: &Rc<Self>) {
        player::command(serde_json::json!(["quit"]));
        let api = self.api();
        std::thread::spawn(move || {
            let _ = api.logout();
        });
        self.forget_login();
    }

    fn login_ok(self: &Rc<Self>, api: Api) {
        let cfg = config::Config {
            server: api.server.clone(),
            user_id: api.user_id.clone(),
            token: api.token.clone(),
        };
        if let Err(e) = cfg.save() {
            self.toast(&format!("Signed in, but could not save settings: {e}"));
        }
        *self.api.borrow_mut() = Some(api);
        self.show_home();
        self.load_profile();
    }

    /// Fetch the user's name and picture for the header avatar.
    fn load_profile(self: &Rc<Self>) {
        let api = self.api();
        self.run(
            move || api.me(),
            |ui, me| {
                let initial = me.name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
                ui.profile_initial.set_text(&initial);
                if let Some(tag) = me.primary_image_tag.clone() {
                    let url = ui.api().user_image_url(&tag, 160);
                    let key = format!("user_{}_{}", me.id, tag);
                    let weak = Rc::downgrade(ui);
                    glib::spawn_future_local(async move {
                        if let Some(tex) = images::load_urls(&key, vec![url]).await {
                            if let Some(u) = weak.upgrade() {
                                u.profile_pic.set_paintable(Some(&tex));
                                *u.avatar_tex.borrow_mut() = Some(tex);
                            }
                        }
                    });
                }
                *ui.me.borrow_mut() = Some(me);
            },
        );
    }

    fn show_login(self: &Rc<Self>, server: &str) {
        self.reset();
        let outer = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let form = gtk::Box::new(gtk::Orientation::Vertical, 14);
        form.set_halign(gtk::Align::Center);
        form.set_valign(gtk::Align::Center);
        form.set_vexpand(true);
        form.set_size_request(680, -1);
        form.set_margin_top(24);
        form.set_margin_bottom(24);

        form.append(&label("JellyXR", &["h1"]));
        form.append(&label("Sign in to your Jellyfin server", &["dim"]));

        let server_e = gtk::Entry::new();
        server_e.set_placeholder_text(Some("e.g. http://192.168.1.10:8096"));
        server_e.set_text(server);
        let user_e = gtk::Entry::new();
        user_e.set_placeholder_text(Some("Username"));
        let pass_e = gtk::PasswordEntry::new();
        pass_e.set_show_peek_icon(true);
        pass_e.set_property("placeholder-text", "Password");
        form.append(&label("Server", &["dim"]));
        form.append(&server_e);
        form.append(&label("Username", &["dim"]));
        form.append(&user_e);
        form.append(&label("Password", &["dim"]));
        form.append(&pass_e);

        let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 16);
        buttons.set_homogeneous(true);
        buttons.set_margin_top(12);
        let sign_in = gtk::Button::with_label("Sign in");
        sign_in.add_css_class("primary");
        let qc = gtk::Button::with_label("Quick Connect");
        buttons.append(&sign_in);
        buttons.append(&qc);
        form.append(&buttons);

        let status = label("", &["dim"]);
        status.set_wrap(true);
        form.append(&status);
        let code = label("", &["qc-code"]);
        code.set_halign(gtk::Align::Center);
        code.set_visible(false);
        form.append(&code);
        let cancel_qc = gtk::Button::with_label("Cancel Quick Connect");
        cancel_qc.set_visible(false);
        form.append(&cancel_qc);

        outer.append(&scrolled(&form));

        // ---- password sign in ----
        let do_sign_in = {
            let weak = Rc::downgrade(self);
            let (server_e, user_e, pass_e, status, sign_in) =
                (server_e.clone(), user_e.clone(), pass_e.clone(), status.clone(), sign_in.clone());
            move || {
                let server = server_e.text().to_string();
                let user = user_e.text().trim().to_string();
                if server.trim().is_empty() || user.is_empty() {
                    status.add_css_class("err");
                    status.set_text("Please enter the server address and your username.");
                    return;
                }
                let pass = pass_e.text().to_string();
                status.remove_css_class("err");
                status.set_text("Signing in…");
                sign_in.set_sensitive(false);
                let (status, sign_in, pass_e, weak) = (status.clone(), sign_in.clone(), pass_e.clone(), weak.clone());
                glib::spawn_future_local(async move {
                    // `pass` moves into the worker and is dropped there; never stored or logged.
                    let r = gio::spawn_blocking(move || Api::authenticate(&server, &user, &pass)).await;
                    sign_in.set_sensitive(true);
                    pass_e.set_text("");
                    let Some(ui) = weak.upgrade() else { return };
                    match r {
                        Ok(Ok(api)) => ui.login_ok(api),
                        Ok(Err(ApiError::Unauthorized)) => {
                            status.add_css_class("err");
                            status.set_text("Wrong username or password.");
                        }
                        Ok(Err(e)) => {
                            status.add_css_class("err");
                            status.set_text(&e.to_string());
                        }
                        Err(_) => status.set_text("Internal error"),
                    }
                });
            }
        };
        let f = Rc::new(do_sign_in);
        let f2 = f.clone();
        sign_in.connect_clicked(move |_| f2());
        let f2 = f.clone();
        pass_e.connect_activate(move |_| f2());
        let pe = pass_e.clone();
        user_e.connect_activate(move |_| {
            pe.grab_focus();
        });
        let ue = user_e.clone();
        server_e.connect_activate(move |_| {
            ue.grab_focus();
        });

        // ---- Quick Connect ----
        let cancel_flag: Rc<RefCell<Option<Arc<AtomicBool>>>> = Rc::new(RefCell::new(None));
        {
            let cf = cancel_flag.clone();
            let (code, cq, status, buttons) = (code.clone(), cancel_qc.clone(), status.clone(), buttons.clone());
            cancel_qc.connect_clicked(move |_| {
                if let Some(f) = cf.borrow_mut().take() {
                    f.store(true, Ordering::SeqCst);
                }
                code.set_visible(false);
                cq.set_visible(false);
                buttons.set_sensitive(true);
                status.set_text("Quick Connect cancelled.");
            });
        }
        {
            let weak = Rc::downgrade(self);
            let (server_e, code, cancel_qc, status, buttons) =
                (server_e.clone(), code.clone(), cancel_qc.clone(), status.clone(), buttons.clone());
            qc.connect_clicked(move |_| {
                let server = server_e.text().to_string();
                if server.trim().is_empty() {
                    status.add_css_class("err");
                    status.set_text("Please enter the server address first.");
                    return;
                }
                let flag = Arc::new(AtomicBool::new(false));
                *cancel_flag.borrow_mut() = Some(flag.clone());
                status.remove_css_class("err");
                status.set_text("Requesting a Quick Connect code…");
                buttons.set_sensitive(false);
                let (code, cancel_qc, status, buttons, weak) =
                    (code.clone(), cancel_qc.clone(), status.clone(), buttons.clone(), weak.clone());
                glib::spawn_future_local(async move {
                    let fail = |msg: String| {
                        status.add_css_class("err");
                        status.set_text(&msg);
                        code.set_visible(false);
                        cancel_qc.set_visible(false);
                        buttons.set_sensitive(true);
                    };
                    let (api, qcs) = match gio::spawn_blocking(move || Api::quick_connect_start(&server)).await {
                        Ok(Ok(v)) => v,
                        Ok(Err(ApiError::Unauthorized)) => {
                            return fail("Quick Connect is disabled on this server (Dashboard → General).".into());
                        }
                        Ok(Err(e)) => return fail(e.to_string()),
                        Err(_) => return fail("Internal error".into()),
                    };
                    code.set_text(&qcs.code);
                    code.set_visible(true);
                    cancel_qc.set_visible(true);
                    status.set_text("On your phone or PC, open Jellyfin → your profile → Quick Connect, and enter this code:");
                    let secret = qcs.secret.clone();
                    let f = flag.clone();
                    let r = gio::spawn_blocking(move || -> api::Res<Option<Api>> {
                        let mut api = api;
                        let start = std::time::Instant::now();
                        while start.elapsed().as_secs() < 300 {
                            for _ in 0..30 {
                                if f.load(Ordering::SeqCst) {
                                    return Ok(None);
                                }
                                std::thread::sleep(std::time::Duration::from_millis(100));
                            }
                            if api.quick_connect_poll(&secret)? {
                                api.quick_connect_finish(&secret)?;
                                return Ok(Some(api));
                            }
                        }
                        Err(ApiError::Net("the Quick Connect code expired".into()))
                    })
                    .await;
                    if flag.load(Ordering::SeqCst) {
                        return;
                    }
                    match r {
                        Ok(Ok(Some(api))) => {
                            if let Some(ui) = weak.upgrade() {
                                ui.login_ok(api);
                            }
                        }
                        Ok(Ok(None)) => {}
                        Ok(Err(e)) => fail(e.to_string()),
                        Err(_) => fail("Internal error".into()),
                    }
                });
            });
        }

        self.push(&outer, "Sign in", None);
        if server.is_empty() {
            server_e.grab_focus();
        } else {
            user_e.grab_focus();
        }
    }

    // ---------- tiles ----------

    fn load_image(self: &Rc<Self>, pic: &gtk::Picture, spec: Option<api::ImgSpec>, w: i32, h: i32) {
        let Some(spec) = spec else { return };
        let api = self.api();
        let weak = pic.downgrade();
        glib::spawn_future_local(async move {
            if let Some(tex) = images::load(&api, &spec, w, h).await {
                if let Some(p) = weak.upgrade() {
                    p.set_paintable(Some(&tex));
                }
            }
        });
    }

    /// Low memory mode: tiles show text instead of pictures.
    fn text_only(&self) -> bool {
        self.settings.borrow().memory_mode == "low"
    }

    /// Picture-free tile face: series name, a bigger title, and the episode number or year.
    fn text_card(it: &Item) -> gtk::Box {
        let b = gtk::Box::new(gtk::Orientation::Vertical, px(6));
        b.set_valign(gtk::Align::Center);
        b.set_margin_start(px(18));
        b.set_margin_end(px(18));
        let line = |text: &str, class: &str, lines: i32| {
            let l = label(text, &[class]);
            l.set_xalign(0.5);
            l.set_justify(gtk::Justification::Center);
            l.set_wrap(true);
            l.set_wrap_mode(gtk::pango::WrapMode::WordChar);
            l.set_lines(lines);
            l.set_ellipsize(gtk::pango::EllipsizeMode::End);
            l
        };
        let (top, title, bottom) = match it.kind.as_str() {
            "Episode" => (it.series_name.clone(), it.name.clone(), it.ep_code()),
            "Season" => (it.series_name.clone(), it.name.clone(), None),
            _ => (None, it.name.clone(), it.production_year.map(|y| y.to_string())),
        };
        if let Some(t) = top {
            b.append(&line(&t.to_uppercase(), "tc-series", 1));
        }
        b.append(&line(&title, "tc-title", 3));
        if let Some(t) = bottom {
            b.append(&line(&t, "tc-code", 1));
        }
        b
    }

    fn image_box(self: &Rc<Self>, it: &Item, shape: Shape, fallback_text: &str) -> gtk::Overlay {
        let (w, h) = shape.size();
        let ov = gtk::Overlay::new();
        ov.add_css_class("tile-img");
        ov.set_overflow(gtk::Overflow::Hidden);
        ov.set_size_request(w, h);
        ov.set_halign(gtk::Align::Start);
        ov.set_valign(gtk::Align::Start);
        let pic = gtk::Picture::new();
        pic.set_content_fit(gtk::ContentFit::Cover);
        pic.set_can_shrink(true);
        pic.set_size_request(w, h);
        ov.set_child(Some(&pic));
        let spec = if shape.wide() { it.wide().or_else(|| it.poster()) } else { it.poster() };
        if self.text_only() {
            ov.add_css_class("textcard");
            ov.add_overlay(&Self::text_card(it));
        } else if spec.is_none() {
            let l = gtk::Label::new(Some(fallback_text));
            l.add_css_class("noimg");
            l.set_wrap(true);
            l.set_justify(gtk::Justification::Center);
            l.set_margin_start(12);
            l.set_margin_end(12);
            ov.add_overlay(&l);
        }
        if !self.text_only() {
            self.load_image(&pic, spec, w, h);
        }
        if let Some(p) = it.progress() {
            let pb = gtk::ProgressBar::new();
            pb.add_css_class("tile-progress");
            pb.set_fraction(p);
            pb.set_valign(gtk::Align::End);
            ov.add_overlay(&pb);
        }
        if it.played() {
            let b = gtk::Label::new(Some("✓"));
            b.add_css_class("badge");
            b.set_halign(gtk::Align::End);
            b.set_valign(gtk::Align::Start);
            ov.add_overlay(&b);
        }
        ov
    }

    fn tile(self: &Rc<Self>, it: &Item, shape: Shape) -> gtk::Box {
        let (w, _) = shape.size();
        let b = gtk::Box::new(gtk::Orientation::Vertical, 6);
        b.set_size_request(w, -1);
        let (title, sub) = if shape.wide() && it.kind == "Episode" {
            let t = it.series_name.clone().unwrap_or_else(|| it.name.clone());
            let s = [it.ep_code(), Some(it.name.clone())].into_iter().flatten().collect::<Vec<_>>().join(" · ");
            (t, s)
        } else {
            (it.name.clone(), item_subtitle(it))
        };
        b.append(&self.image_box(it, shape, &title));
        if self.text_only() {
            // the card already shows the title, number and series
            return b;
        }
        let t = label(&title, &["tile-title"]);
        t.set_xalign(0.5);
        t.set_ellipsize(gtk::pango::EllipsizeMode::End);
        t.set_max_width_chars(1);
        t.set_hexpand(true);
        b.append(&t);
        if !sub.is_empty() {
            let s = label(&sub, &["tile-sub"]);
            s.set_xalign(0.5);
            s.set_ellipsize(gtk::pango::EllipsizeMode::End);
            s.set_max_width_chars(1);
            b.append(&s);
        }
        b
    }

    /// A wrapping block of tiles (small lists: home sections, seasons).
    fn flow(self: &Rc<Self>, items: Vec<Item>, shape: Shape) -> gtk::FlowBox {
        self.flow_with(items, shape, false)
    }

    /// Ask the server to forget the position (removes it from Continue Watching everywhere).
    /// `done` runs on success (it updates the page in place, without reloading).
    fn remove_from_resume(self: &Rc<Self>, it: &Item, done: impl FnOnce(&Rc<Ui>) + 'static) {
        let api = self.api();
        let (id, name) = (it.id.clone(), it.series_name.clone().unwrap_or_else(|| it.name.clone()));
        self.run(
            move || api.clear_resume(&id),
            move |ui, _| {
                ui.toast(&format!("Removed “{name}” from Continue Watching"));
                done(ui);
            },
        );
    }

    /// Reload every page except the visible one (it was already updated in place).
    fn reload_below(&self) {
        let rs: Vec<Rc<dyn Fn()>> = {
            let h = self.history.borrow();
            h.iter().take(h.len().saturating_sub(1)).filter_map(|e| e.reload.clone()).collect()
        };
        for r in rs {
            r();
        }
    }

    /// `removable`: each tile gets an × (shown on hover) that removes it from Continue Watching.
    fn flow_with(self: &Rc<Self>, items: Vec<Item>, shape: Shape, removable: bool) -> gtk::FlowBox {
        let fb = gtk::FlowBox::new();
        fb.set_selection_mode(gtk::SelectionMode::None);
        fb.set_activate_on_single_click(true);
        fb.set_homogeneous(true);
        fb.set_max_children_per_line(30);
        fb.set_row_spacing(6);
        fb.set_column_spacing(6);
        fb.set_valign(gtk::Align::Start);
        let items = Rc::new(RefCell::new(items));
        for it in items.borrow().iter() {
            let tile = self.tile(it, shape);
            if removable {
                let ov = gtk::Overlay::new();
                ov.set_child(Some(&tile));
                let x = gtk::Button::from_icon_name("window-close-symbolic");
                x.add_css_class("tile-x");
                x.set_tooltip_text(Some("Remove from Continue Watching"));
                x.set_halign(gtk::Align::Start);
                x.set_valign(gtk::Align::Start);
                let (weak, it2, fbw, ovw, list) =
                    (Rc::downgrade(self), it.clone(), fb.downgrade(), ov.downgrade(), items.clone());
                x.connect_clicked(move |x| {
                    let Some(u) = weak.upgrade() else { return };
                    x.set_sensitive(false);
                    let (fbw, ovw, list, id) = (fbw.clone(), ovw.clone(), list.clone(), it2.id.clone());
                    u.remove_from_resume(&it2, move |ui| {
                        ui.reload_below();
                        let (Some(fb), Some(ov)) = (fbw.upgrade(), ovw.upgrade()) else { return };
                        let Some(child) = ov.parent() else { return };
                        // fade the tile out, then drop it; the rest reflow into its place
                        let step = Rc::new(Cell::new(0));
                        glib::timeout_add_local(std::time::Duration::from_millis(16), move || {
                            let n = step.get() + 1;
                            step.set(n);
                            child.set_opacity(1.0 - n as f64 / 12.0);
                            if n < 12 {
                                return glib::ControlFlow::Continue;
                            }
                            fb.remove(&child);
                            list.borrow_mut().retain(|i| i.id != id);
                            if list.borrow().is_empty() {
                                // last one: hide the section and its heading
                                if let Some(h) = fb.prev_sibling() {
                                    h.set_visible(false);
                                }
                                fb.set_visible(false);
                            }
                            glib::ControlFlow::Break
                        });
                    });
                });
                ov.add_overlay(&x);
                fb.insert(&ov, -1);
            } else {
                fb.insert(&tile, -1);
            }
        }
        let weak = Rc::downgrade(self);
        fb.connect_child_activated(move |_, child| {
            let it = items.borrow().get(child.index() as usize).cloned();
            if let (Some(ui), Some(it)) = (weak.upgrade(), it) {
                ui.open_item(&it);
            }
        });
        fb
    }

    /// A virtualised grid for large libraries: only visible tiles exist.
    fn grid(self: &Rc<Self>, items: Vec<Item>) -> gtk::Widget {
        let store = gio::ListStore::new::<glib::BoxedAnyObject>();
        for it in items {
            store.append(&glib::BoxedAnyObject::new(it));
        }
        let factory = gtk::SignalListItemFactory::new();
        let weak: Weak<Ui> = Rc::downgrade(self);
        factory.connect_bind(move |_, obj| {
            let Some(li) = obj.downcast_ref::<gtk::ListItem>() else { return };
            let Some(ui) = weak.upgrade() else { return };
            if let Some(b) = li.item().and_downcast::<glib::BoxedAnyObject>() {
                let it = b.borrow::<Item>();
                li.set_child(Some(&ui.tile(&it, Shape::Poster)));
            }
        });
        factory.connect_unbind(|_, obj| {
            if let Some(li) = obj.downcast_ref::<gtk::ListItem>() {
                li.set_child(None::<&gtk::Widget>);
            }
        });
        let sel = gtk::NoSelection::new(Some(store.clone()));
        let gv = gtk::GridView::new(Some(sel), Some(factory));
        gv.set_single_click_activate(true);
        gv.set_max_columns(16);
        gv.set_min_columns(1);
        gv.set_margin_start(20);
        gv.set_margin_end(20);
        let weak = Rc::downgrade(self);
        gv.connect_activate(move |_, pos| {
            let Some(ui) = weak.upgrade() else { return };
            if let Some(b) = store.item(pos).and_downcast::<glib::BoxedAnyObject>() {
                let it = b.borrow::<Item>().clone();
                ui.open_item(&it);
            }
        });
        scrolled(&gv).upcast()
    }

    // ---------- pages ----------

    fn open_item(self: &Rc<Self>, it: &Item) {
        match it.kind.as_str() {
            "Series" => self.open_series(it.id.clone(), it.name.clone()),
            "Season" => self.open_season(
                it.series_id.clone().unwrap_or_default(),
                it.id.clone(),
                format!("{} — {}", it.series_name.clone().unwrap_or_default(), it.name),
            ),
            "Movie" | "Episode" | "Video" | "MusicVideo" | "Trailer" => {
                self.open_details(it.id.clone(), it.name.clone())
            }
            _ if it.is_folder.unwrap_or(false)
                || matches!(it.kind.as_str(), "CollectionFolder" | "UserView" | "Folder" | "BoxSet" | "Playlist") =>
            {
                self.open_library(it.id.clone(), it.name.clone(), it.collection_type.clone())
            }
            _ => self.open_details(it.id.clone(), it.name.clone()),
        }
    }

    fn show_home(self: &Rc<Self>) {
        self.reset();
        self.new_page("Home", |ui, page| {
            let api = ui.api();
            let page = page.clone();
            ui.run(
                move || Ok((api.resume()?, api.next_up()?, api.views()?)),
                move |ui, (resume, next, views)| {
                    clear(&page);
                    let v = padded_vbox(8);
                    let mut any = false;
                    for (title, items) in [("Continue Watching", resume), ("Next Up", next), ("Libraries", views)] {
                        if items.is_empty() {
                            continue;
                        }
                        any = true;
                        v.append(&label(title, &["h2"]));
                        v.append(&ui.flow_with(items, Shape::Wide, title == "Continue Watching"));
                    }
                    if !any {
                        v.append(&label("Nothing here yet — the server returned no libraries.", &["dim"]));
                    }
                    page.append(&scrolled(&v));
                    if ui.is_top(&page) {
                        ui.focus_first();
                    }
                },
            );
        });
    }

    fn open_library(self: &Rc<Self>, id: String, name: String, ct: Option<String>) {
        self.new_page(&name, move |ui, page| {
            let api = ui.api();
            let (id, ct, page) = (id.clone(), ct.clone(), page.clone());
            ui.run(
                move || api.children(&id, ct.as_deref()),
                move |ui, items| {
                    clear(&page);
                    if items.is_empty() {
                        let l = label("This library is empty.", &["dim", "h2"]);
                        l.set_margin_start(32);
                        page.append(&l);
                        return;
                    }
                    let count = label(&format!("{} items", items.len()), &["dim"]);
                    count.set_margin_start(32);
                    count.set_margin_top(12);
                    page.append(&count);
                    page.append(&ui.grid(items));
                    if ui.is_top(&page) {
                        ui.focus_first();
                    }
                },
            );
        });
    }

    fn header_block(self: &Rc<Self>, it: &Item, shape: Shape, meta: &str) -> (gtk::Box, gtk::Box) {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 32);
        row.append(&self.image_box(it, shape, &it.name));
        let info = gtk::Box::new(gtk::Orientation::Vertical, 12);
        info.set_hexpand(true);
        let t = label(&it.name, &["h1"]);
        t.set_wrap(true);
        info.append(&t);
        if !meta.is_empty() {
            let m = label(meta, &["dim"]);
            m.set_wrap(true);
            info.append(&m);
        }
        if let Some(o) = it.overview.as_deref().filter(|s| !s.is_empty()) {
            let l = label(o, &["overview"]);
            l.set_wrap(true);
            l.set_wrap_mode(gtk::pango::WrapMode::WordChar);
            l.set_max_width_chars(70);
            info.append(&l);
        }
        row.append(&info);
        (row, info)
    }

    /// The item's backdrop across the top of the page, fading into the background,
    /// with `content` drawn over it.
    fn with_backdrop(self: &Rc<Self>, it: &Item, content: &gtk::Box) -> gtk::Widget {
        let spec = it
            .backdrop_image_tags
            .as_ref()
            .and_then(|v| v.first())
            .map(|t| api::ImgSpec { item_id: it.id.clone(), kind: "Backdrop", tag: t.clone() })
            .or_else(|| {
                match (&it.parent_backdrop_item_id, it.parent_backdrop_image_tags.as_ref().and_then(|v| v.first())) {
                    (Some(id), Some(t)) => Some(api::ImgSpec { item_id: id.clone(), kind: "Backdrop", tag: t.clone() }),
                    _ => None,
                }
            });
        let Some(spec) = spec.filter(|_| !self.text_only()) else { return content.clone().upcast() };
        let h = px(560);
        // fixed-height frame: the picture and the fade are overlays, so they never grow it
        let frame = gtk::Overlay::new();
        let base = gtk::Box::new(gtk::Orientation::Vertical, 0);
        base.set_size_request(-1, h);
        frame.set_child(Some(&base));
        frame.set_valign(gtk::Align::Start);
        frame.set_overflow(gtk::Overflow::Hidden);
        let pic = gtk::Picture::new();
        pic.set_content_fit(gtk::ContentFit::Cover);
        pic.set_can_shrink(true);
        pic.set_opacity(0.55);
        frame.add_overlay(&pic);
        let fade = gtk::Box::new(gtk::Orientation::Vertical, 0);
        fade.add_css_class("backdrop-fade");
        frame.add_overlay(&fade);
        self.load_image(&pic, Some(spec), 1280, 720);
        let outer = gtk::Overlay::new();
        outer.set_child(Some(&frame));
        content.set_valign(gtk::Align::Start);
        content.set_margin_top(px(140));
        outer.add_overlay(content);
        outer.set_measure_overlay(content, true);
        outer.upcast()
    }

    fn meta_line(it: &Item) -> String {
        let mut parts: Vec<String> = Vec::new();
        if let (Some(s), Some(c)) = (&it.series_name, it.ep_code()) {
            parts.push(format!("{s} · {c}"));
        }
        if let Some(y) = it.production_year {
            parts.push(y.to_string());
        }
        if let Some(r) = runtime(it.runtime_secs()) {
            parts.push(r);
        }
        if let Some(r) = &it.official_rating {
            parts.push(r.clone());
        }
        if let Some(c) = it.community_rating {
            parts.push(format!("★ {c:.1}"));
        }
        if it.played() {
            parts.push("Watched".into());
        }
        parts.join("   ·   ")
    }

    fn open_series(self: &Rc<Self>, id: String, name: String) {
        self.new_page(&name, move |ui, page| {
            let api = ui.api();
            let (id, page) = (id.clone(), page.clone());
            ui.run(
                move || Ok((api.item(&id)?, api.seasons(&id)?)),
                move |ui, (series, mut seasons)| {
                    clear(&page);
                    let v = padded_vbox(16);
                    let mut meta = Self::meta_line(&series);
                    if series.unplayed() > 0 {
                        meta.push_str(&format!("   ·   {} unwatched", series.unplayed()));
                    }
                    let (head, _) = ui.header_block(&series, Shape::BigPoster, &meta);
                    v.append(&head);
                    v.append(&label("Seasons", &["h2"]));
                    if seasons.is_empty() {
                        v.append(&label("No seasons found.", &["dim"]));
                    }
                    for s in seasons.iter_mut() {
                        s.series_id.get_or_insert_with(|| series.id.clone());
                        s.series_name.get_or_insert_with(|| series.name.clone());
                    }
                    v.append(&ui.flow(seasons, Shape::Poster));
                    page.append(&scrolled(&ui.with_backdrop(&series, &v)));
                    if ui.is_top(&page) {
                        ui.focus_first();
                    }
                },
            );
        });
    }

    fn open_season(self: &Rc<Self>, series: String, season: String, title: String) {
        self.new_page(&title, move |ui, page| {
            let api = ui.api();
            let (series, season, page) = (series.clone(), season.clone(), page.clone());
            ui.run(
                move || api.episodes(&series, &season),
                move |ui, eps| {
                    clear(&page);
                    let list = gtk::ListBox::new();
                    list.set_selection_mode(gtk::SelectionMode::None);
                    list.set_activate_on_single_click(true);
                    list.set_margin_start(24);
                    list.set_margin_end(24);
                    list.set_margin_top(12);
                    for e in &eps {
                        let row = gtk::Box::new(gtk::Orientation::Horizontal, 24);
                        row.append(&ui.image_box(e, Shape::Row, &e.name));
                        let info = gtk::Box::new(gtk::Orientation::Vertical, 6);
                        info.set_valign(gtk::Align::Center);
                        info.set_hexpand(true);
                        let num = e.index_number.map(|n| format!("{n}. ")).unwrap_or_default();
                        let t = label(&format!("{num}{}", e.name), &["tile-title"]);
                        t.set_wrap(true);
                        info.append(&t);
                        let mut meta: Vec<String> = Vec::new();
                        if let Some(r) = runtime(e.runtime_secs()) {
                            meta.push(r);
                        }
                        if e.played() {
                            meta.push("Watched".into());
                        } else if e.resume_secs() > 0.0 {
                            meta.push(format!("Resume at {}", hms(e.resume_secs())));
                        }
                        info.append(&label(&meta.join(" · "), &["tile-sub"]));
                        if let Some(o) = e.overview.as_deref().filter(|s| !s.is_empty()) {
                            let l = label(o, &["tile-sub"]);
                            l.set_wrap(true);
                            l.set_lines(2);
                            l.set_ellipsize(gtk::pango::EllipsizeMode::End);
                            l.set_max_width_chars(80);
                            info.append(&l);
                        }
                        row.append(&info);
                        list.append(&row);
                    }
                    if eps.is_empty() {
                        page.append(&label("No episodes found.", &["dim"]));
                    }
                    let weak = Rc::downgrade(ui);
                    let eps = Rc::new(eps);
                    list.connect_row_activated(move |_, row| {
                        if let (Some(ui), Some(e)) = (weak.upgrade(), eps.get(row.index() as usize)) {
                            ui.open_details(e.id.clone(), e.name.clone());
                        }
                    });
                    page.append(&scrolled(&list));
                    if ui.is_top(&page) {
                        ui.focus_first();
                    }
                },
            );
        });
    }

    /// Open another episode's page in place of the current one (Back still goes
    /// to where you came from, not through every episode).
    fn swap_details(self: &Rc<Self>, id: String, name: String) {
        self.open_details(id, name);
        let below = {
            let mut h = self.history.borrow_mut();
            let n = h.len();
            if n >= 2 { Some(h.remove(n - 2).name) } else { None }
        };
        if let Some(c) = below.and_then(|n| self.stack.child_by_name(&n)) {
            self.stack.remove(&c);
        }
        self.update_header();
    }

    fn open_details(self: &Rc<Self>, id: String, name: String) {
        self.new_page(&name, move |ui, page| {
            let api = ui.api();
            let (id, page) = (id.clone(), page.clone());
            ui.run(
                move || {
                    let it = api.item(&id)?;
                    let adj = match (&it.series_id, it.kind.as_str()) {
                        (Some(sid), "Episode") => api.adjacent(sid, &id).unwrap_or((None, None)),
                        _ => (None, None),
                    };
                    Ok((it, adj))
                },
                move |ui, (it, (prev, next))| {
                    clear(&page);
                    let v = padded_vbox(16);
                    let shape = if it.kind == "Episode" || it.poster().is_none() { Shape::BigWide } else { Shape::BigPoster };
                    let (head, info) = ui.header_block(&it, shape, &Self::meta_line(&it));
                    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 14);
                    buttons.set_margin_top(16);
                    let buttons2 = gtk::Box::new(gtk::Orientation::Horizontal, 14);
                    let it = Rc::new(it);
                    let resume = it.resume_secs();
                    let w = Rc::downgrade(ui);
                    let mk = |row: &gtk::Box, text: &str, primary: bool, f: Box<dyn Fn()>| -> gtk::Button {
                        let b = gtk::Button::with_label(text);
                        if primary {
                            b.add_css_class("primary");
                        }
                        b.connect_clicked(move |_| f());
                        row.append(&b);
                        b
                    };
                    let mut first: Option<gtk::Button> = None;
                    if resume > 1.0 {
                        let (w2, it2) = (w.clone(), it.clone());
                        first = Some(mk(
                            &buttons,
                            &format!("▶  Resume from {}", hms(resume)),
                            true,
                            Box::new(move || {
                                if let Some(u) = w2.upgrade() {
                                    u.play(&it2, resume);
                                }
                            }),
                        ));
                    }
                    {
                        let (w2, it2) = (w.clone(), it.clone());
                        let b = mk(
                            &buttons,
                            if resume > 1.0 { "↺  Play from start" } else { "▶  Play" },
                            resume <= 1.0,
                            Box::new(move || {
                                if let Some(u) = w2.upgrade() {
                                    u.play(&it2, 0.0);
                                }
                            }),
                        );
                        first.get_or_insert(b);
                    }
                    {
                        let (w2, it2) = (w.clone(), it.clone());
                        let played = it.played();
                        mk(
                            &buttons2,
                            if played { "Mark unwatched" } else { "✓  Mark watched" },
                            false,
                            Box::new(move || {
                                let Some(u) = w2.upgrade() else { return };
                                let api = u.api();
                                let id = it2.id.clone();
                                u.run(move || api.set_played(&id, !played), |u, _| u.reload_all());
                            }),
                        );
                    }
                    if resume > 1.0 {
                        let (w2, it2) = (w.clone(), it.clone());
                        mk(
                            &buttons2,
                            "Remove from Continue Watching",
                            false,
                            Box::new(move || {
                                if let Some(u) = w2.upgrade() {
                                    // the resume button no longer applies: refresh this page too
                                    u.remove_from_resume(&it2, |u| u.reload_all());
                                }
                            }),
                        );
                    }
                    // previous / next episode go in the header bar
                    if let Some(e) = ui
                        .history
                        .borrow()
                        .iter()
                        .find(|e| ui.stack.child_by_name(&e.name).as_ref() == Some(page.upcast_ref()))
                    {
                        *e.nav.borrow_mut() = (prev.map(|p| (p.id, p.name)), next.map(|n| (n.id, n.name)));
                    }
                    ui.update_header();
                    if let (Some(sid), Some(sname)) = (it.series_id.clone(), it.series_name.clone()) {
                        let w2 = w.clone();
                        mk(
                            &buttons2,
                            "Go to series",
                            false,
                            Box::new(move || {
                                if let Some(u) = w2.upgrade() {
                                    u.open_series(sid.clone(), sname.clone());
                                }
                            }),
                        );
                    }
                    info.append(&buttons);
                    info.append(&buttons2);
                    v.append(&head);
                    page.append(&scrolled(&ui.with_backdrop(&it, &v)));
                    if ui.is_top(&page) {
                        if let Some(b) = first {
                            b.grab_focus();
                        }
                    }
                },
            );
        });
    }

    // ---------- playback ----------

    /// Keep the window width, set the height so the video fills it exactly.
    fn fit_window_to_video(&self, vw: i64, vh: i64) {
        let (w, h) = (self.window.width(), self.window.height());
        if w < 100 || h < 100 {
            return;
        }
        let new_h = ((w as f64) * (vh as f64) / (vw as f64)).round() as i32;
        if (new_h - h).abs() > 2 {
            if self.saved_size.get().is_none() {
                self.saved_size.set(Some((w, h)));
            }
            self.window.set_default_size(w, new_h);
        }
    }

    fn update_now_playing(&self) {
        let s = self.status.lock().unwrap().clone();
        if !s.loaded {
            return;
        }
        self.np_time.set_text(&format!("{} / {}", hms(s.pos), hms(s.dur)));
        self.np_pause.set_label(if s.paused { "▶  Play" } else { "⏸  Pause" });
        if s.dur > 0.0 && (self.np_scale.adjustment().upper() - s.dur).abs() > 0.5 {
            self.np_scale.set_range(0.0, s.dur);
        }
        if self.np_last_seek.get().elapsed().as_millis() > 1500 {
            self.np_scale.set_value(s.pos);
        }
    }

    fn play(self: &Rc<Self>, it: &Item, start: f64) {
        if self.playing.get() {
            self.toast("A video is already playing. Press Back in the video first.");
            return;
        }
        self.playing.set(true);
        let title = match (&it.series_name, it.ep_code()) {
            (Some(s), Some(c)) => format!("{s} {c} – {}", it.name),
            _ => it.name.clone(),
        };
        let mut req = player::PlayRequest {
            api: self.api(),
            item_id: it.id.clone(),
            title,
            start,
            status: self.status.clone(),
            embed: None,
            settings: self.settings.borrow().clone(),
        };
        let embed = req.settings.embed_enabled();
        if embed {
            // Player page: the video is drawn into an X11 child window over it.
            let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
            page.add_css_class("video-page");
            page.set_vexpand(true);
            page.set_hexpand(true);
            let l = label("Loading video…", &["dim", "h2"]);
            l.set_halign(gtk::Align::Center);
            l.set_valign(gtk::Align::Center);
            l.set_vexpand(true);
            page.append(&l);
            self.push(&page, &req.title, None);
            *self.player_page.borrow_mut() = self.history.borrow().last().map(|e| e.name.clone());
            let weak = Rc::downgrade(self);
            glib::spawn_future_local(async move {
                // wait until the page has its final size
                let mut host = None;
                for _ in 0..40 {
                    glib::timeout_future(std::time::Duration::from_millis(50)).await;
                    if page.width() > 2 && page.is_mapped() {
                        host = videohost::VideoHost::new(page.upcast_ref());
                        break;
                    }
                }
                let Some(ui) = weak.upgrade() else { return };
                match host {
                    Some(h) => {
                        req.embed = Some(h.xid);
                        ui.start_player(req, Some((h, page)));
                    }
                    None => {
                        // not on X11 (or no X display): fall back to a separate mpv window
                        let name = ui.player_page.borrow_mut().take();
                        if name.is_some() {
                            ui.back();
                        }
                        ui.start_player(req, None);
                    }
                }
            });
        } else {
            self.start_player(req, None);
        }
    }

    fn start_player(self: &Rc<Self>, req: player::PlayRequest, host: Option<(videohost::VideoHost, gtk::Box)>) {
        let embedded = host.is_some();
        if let Some((mut h, page)) = host {
            // Full-window video: JellyXR's header is hidden; mpv draws a Back/title bar.
            self.header.set_visible(false);
            let mut fitted = false;
            // keep the child window over the page, and fit the window to the video's shape
            let weak = Rc::downgrade(self);
            glib::timeout_add_local(std::time::Duration::from_millis(250), move || match weak.upgrade() {
                Some(u) if u.playing.get() => {
                    if !fitted {
                        let (vw, vh) = {
                            let s = u.status.lock().unwrap();
                            (s.vw, s.vh)
                        };
                        if vw > 0 && vh > 0 {
                            fitted = true;
                            u.fit_window_to_video(vw, vh);
                        }
                    }
                    h.sync(page.upcast_ref());
                    glib::ControlFlow::Continue
                }
                _ => glib::ControlFlow::Break, // drops the VideoHost: child window destroyed
            });
        } else {
            self.toast("Starting the player… the video opens in a new window. Controls are in the bar below.");
        }
        self.np_title.set_text(&req.title);
        self.np_time.set_text("Loading…");
        self.np_scale.set_range(0.0, 1.0);
        self.np_scale.set_value(0.0);
        self.np_rev.set_reveal_child(!embedded);
        let weak = Rc::downgrade(self);
        glib::timeout_add_local(std::time::Duration::from_millis(500), move || match weak.upgrade() {
            Some(u) if u.playing.get() => {
                u.update_now_playing();
                glib::ControlFlow::Continue
            }
            _ => glib::ControlFlow::Break,
        });
        let weak = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let r = gio::spawn_blocking(move || player::run(req)).await;
            let Some(ui) = weak.upgrade() else { return };
            ui.playing.set(false);
            ui.np_rev.set_reveal_child(false);
            ui.header.set_visible(true);
            if let Some((w, h)) = ui.saved_size.take() {
                ui.window.set_default_size(w, h);
            }
            let page = ui.player_page.borrow_mut().take();
            if let Some(name) = page {
                let on_top = ui.history.borrow().last().map(|e| e.name == name).unwrap_or(false);
                if on_top {
                    ui.back();
                }
            }
            match r {
                Ok(Ok(())) => {}
                Ok(Err(e)) => ui.toast(&e),
                Err(_) => ui.toast("Playback thread crashed"),
            }
            ui.reload_all();
            trim_memory_soon();
        });
    }
}

fn main() -> glib::ExitCode {
    // The software renderer uses ~40 MB less RAM than GL/Vulkan on the Adreno
    // (driver mappings), and this UI is mostly static. Override with GSK_RENDERER=gl.
    // With the software renderer GTK still loads the Vulkan/GL drivers unless told
    // not to (~60 MB on this GPU). Fewer malloc arenas for the worker threads too.
    if std::env::var_os("GSK_RENDERER").is_none() {
        let renderer = Settings::load().renderer;
        // SAFETY: called before GTK or any other thread starts.
        unsafe {
            match renderer.as_str() {
                "gl" => std::env::set_var("GSK_RENDERER", "gl"),
                "vulkan" => std::env::set_var("GSK_RENDERER", "vulkan"),
                _ => {
                    std::env::set_var("GSK_RENDERER", "cairo");
                    if std::env::var_os("GDK_DISABLE").is_none() {
                        std::env::set_var("GDK_DISABLE", "gl,vulkan");
                    }
                }
            }
        }
    }
    unsafe extern "C" {
        fn mallopt(param: i32, value: i32) -> i32;
    }
    const M_ARENA_MAX: i32 = -8;
    // SAFETY: glibc mallopt, called before other threads exist.
    unsafe { mallopt(M_ARENA_MAX, 2) };
    glib::set_prgname(Some(APP_ID));
    glib::set_application_name("JellyXR");
    let app = gtk::Application::builder().application_id(APP_ID).build();
    app.connect_activate(|app| {
        if let Some(w) = app.active_window() {
            w.present();
            return;
        }
        Ui::build(app);
    });
    let code = app.run();
    if RESTART.load(Ordering::SeqCst) {
        if let Ok(exe) = std::env::current_exe() {
            // drop our own renderer choice so the new process reads the setting again
            let _ = std::process::Command::new(exe).env_remove("GSK_RENDERER").env_remove("GDK_DISABLE").spawn();
        }
    }
    code
}
