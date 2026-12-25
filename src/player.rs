//! Playback through the Flatpak mpv (io.mpv.Mpv), controlled over JSON IPC.
//!
//! mpv starts idle; the auth header, start position and URL are sent over the
//! IPC socket, so the access token never appears on a command line (`ps`).
//! Progress is reported to Jellyfin every 10 s and on pause/unpause/stop.
//! The UI reads `Status` and sends commands with `command()` (no keyboard
//! needed in VR).

use crate::api::{self, Api, MediaStream};
use crate::settings::{self, Settings};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const MPV_APP: &str = "io.mpv.Mpv";
/// WM_CLASS instance name of the video window (matches jellyxr-player.desktop).
pub const PLAYER_WM_NAME: &str = "io.github.jellyxr.player";

const ICON_PNG: &[u8] = include_bytes!("../data/io.github.jellyxr-64.png");

#[derive(Default, Clone)]
pub struct Status {
    pub active: bool,
    pub loaded: bool,
    pub pos: f64,
    pub dur: f64,
    pub paused: bool,
    /// Display size of the video (after aspect correction), 0 until known.
    pub vw: i64,
    pub vh: i64,
}

pub type Shared = Arc<Mutex<Status>>;

static CONTROL: Mutex<Option<UnixStream>> = Mutex::new(None);

/// Send an mpv IPC command, e.g. `json!(["cycle", "pause"])`. Returns false if nothing is playing.
pub fn command(cmd: Value) -> bool {
    match CONTROL.lock().unwrap().as_mut() {
        Some(s) => send(s, json!({ "command": cmd })).is_ok(),
        None => false,
    }
}

pub struct PlayRequest {
    pub api: Api,
    pub item_id: String,
    pub title: String,
    pub start: f64,
    pub status: Shared,
    /// X11 window to draw into (embedded in JellyXR); None = separate mpv window.
    pub embed: Option<u64>,
    pub settings: Settings,
}

/// JellyXR's own control bar, drawn by mpv over the video when embedded.
const BAR_LUA: &str = include_str!("../data/jellyxr-bar.lua");

/// Large, JellyXR-coloured on-screen controller with window buttons (incl. close),
/// since the window has no frame and there is no keyboard in VR.
const OSC_OPTS: &str = "osc-layout=bottombar,osc-scalewindowed=2.0,osc-scalefullscreen=2.0,\
osc-windowcontrols=yes,osc-seekbarstyle=bar,osc-hidetimeout=3000,osc-fadeduration=150,\
osc-deadzonesize=0.3,osc-timecode_color=#00A4DC,osc-background_color=#0F1216,\
osc-held_element_color=#33BDF0";

fn send(w: &mut UnixStream, v: Value) -> std::io::Result<()> {
    let mut s = v.to_string();
    s.push('\n');
    w.write_all(s.as_bytes())
}

fn ticks(secs: f64) -> i64 {
    (secs.max(0.0) * 1e7) as i64
}

struct Reporter<'a> {
    api: &'a Api,
    item: String,
    source: String,
    session: String,
    transcoding: bool,
}

impl Reporter<'_> {
    fn body(&self, pos: f64, paused: bool, event: Option<&str>) -> Value {
        let mut b = json!({
            "ItemId": self.item,
            "MediaSourceId": self.source,
            "PlaySessionId": self.session,
            "PositionTicks": ticks(pos),
            "IsPaused": paused,
            "CanSeek": true,
            "PlayMethod": if self.transcoding { "Transcode" } else { "DirectPlay" },
        });
        if let Some(e) = event {
            b["EventName"] = json!(e);
        }
        b
    }
    fn report(&self, path: &str, body: Value) {
        if let Err(e) = self.api.post(path, Some(&body)) {
            eprintln!("jellyxr: report {path} failed: {e}");
        }
    }
    fn start(&self, pos: f64) {
        self.report("/Sessions/Playing", self.body(pos, false, None));
    }
    fn progress(&self, pos: f64, paused: bool, event: &str) {
        self.report("/Sessions/Playing/Progress", self.body(pos, paused, Some(event)));
    }
    fn stopped(&self, pos: f64) {
        self.report("/Sessions/Playing/Stopped", self.body(pos, false, None));
    }
}

/// What is being played: the item, its streams, and the episode that follows it.
struct Media {
    item_id: String,
    source_id: String,
    title: String,
    source_bitrate: u64,
    streams: Vec<MediaStream>,
    /// Next episode (for Up Next / autoplay) and its title.
    next: Option<(String, String, String)>,
    /// Where the credits start, if the server knows (media segments).
    credits: Option<f64>,
}

impl Media {
    fn load(api: &Api, item_id: &str, title: &str) -> Media {
        let it = api.item(item_id).ok();
        let ms = it.as_ref().and_then(|i| i.media_source());
        let mut m = Media {
            item_id: item_id.to_string(),
            source_id: ms.map(|m| m.id.clone()).filter(|s| !s.is_empty()).unwrap_or_else(|| item_id.to_string()),
            title: title.to_string(),
            source_bitrate: ms.and_then(|m| m.bitrate).unwrap_or(0),
            streams: ms.and_then(|m| m.media_streams.clone()).unwrap_or_default(),
            next: None,
            credits: api.credits_start(item_id),
        };
        if let Some(it) = it.filter(|i| i.kind == "Episode") {
            if let Some(sid) = &it.series_id {
                if let Ok((_, Some(n))) = api.adjacent(sid, item_id) {
                    let short = [n.ep_code(), Some(n.name.clone())].into_iter().flatten().collect::<Vec<_>>().join(" · ");
                    m.next = Some((n.id.clone(), n.full_title(), short));
                }
            }
        }
        m
    }
}

pub fn socket_dir() -> PathBuf {
    let rt = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
    PathBuf::from(rt).join("app").join(MPV_APP)
}

/// Give the mpv window the JellyXR icon (mpv always sets its own _NET_WM_ICON).
/// Uses the host's `xprop`; silently does nothing if it is missing.
fn set_window_icon(window_id: u64) {
    use gtk::gdk;
    use gtk::prelude::*;
    let Ok(tex) = gdk::Texture::from_bytes(&gtk::glib::Bytes::from_static(ICON_PNG)) else { return };
    let (w, h) = (tex.width() as usize, tex.height() as usize);
    let mut dl = gdk::TextureDownloader::new(&tex);
    dl.set_format(gdk::MemoryFormat::R8g8b8a8);
    let (bytes, stride) = dl.download_bytes();
    let mut data = format!("{w},{h}");
    for y in 0..h {
        for x in 0..w {
            let p = &bytes[y * stride + x * 4..y * stride + x * 4 + 4];
            let argb = (p[3] as u32) << 24 | (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32;
            data.push_str(&format!(",{argb}"));
        }
    }
    let _ = Command::new("xprop")
        .args(["-id", &format!("{window_id:#x}"), "-format", "_NET_WM_ICON", "32c", "-set", "_NET_WM_ICON", &data])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// Runs one playback session; blocks until mpv exits.
pub fn run(r: PlayRequest) -> Result<(), String> {
    let set_status = |f: &dyn Fn(&mut Status)| f(&mut r.status.lock().unwrap());
    set_status(&|s| {
        *s = Status { active: true, pos: r.start, ..Default::default() };
    });
    let result = run_inner(&r);
    *CONTROL.lock().unwrap() = None;
    set_status(&|s| s.active = false);
    result
}

fn run_inner(r: &PlayRequest) -> Result<(), String> {
    let dir = socket_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    let sock = dir.join(format!("jellyxr-{}.sock", std::process::id()));
    let _ = std::fs::remove_file(&sock);

    let mut cmd = Command::new("flatpak");
    cmd.arg("run");
    if r.embed.is_some() {
        // gamescope's Vulkan WSI layer would send the frames past X11, so a
        // child window inside JellyXR would stay empty.
        cmd.arg("--env=DISABLE_GAMESCOPE_WSI=1");
    }
    cmd.arg(MPV_APP)
        .args(r.settings.mpv_args(&r.api.server))
        .arg(format!("--input-ipc-server={}", sock.display()))
        .arg("--idle=once")
        .arg("--force-window=yes")
        // stay open at the end, so JellyXR can load the next episode into the same window
        .arg("--keep-open=yes");
    if let Some(wid) = r.embed {
        let script = dir.join("jellyxr-bar.lua");
        std::fs::write(&script, BAR_LUA).map_err(|e| format!("cannot write {}: {e}", script.display()))?;
        cmd.arg(format!("--wid={wid}"))
            .arg("--osc=no")
            .arg("--osd-bar=no")
            .arg("--osd-font-size=40")
            .arg("--cursor-autohide=3000")
            .arg(format!("--script={}", script.display()))
            .arg(format!(
                "--script-opts=jellyxr-scale={:.2},jellyxr-bitrate={}",
                r.settings.player_scale as f64 / 100.0,
                r.settings.bitrate
            ));
    } else {
        cmd.arg("--border=no")
            .arg(format!("--x11-name={PLAYER_WM_NAME}"))
            .arg(format!("--script-opts={OSC_OPTS}"))
            .arg("--osd-font-size=44")
            .arg(format!("--title={} — JellyXR", r.title.replace('\n', " ")));
    }
    let mut child = cmd
        .stdin(Stdio::null())
        .spawn()
        .map_err(|e| format!("cannot start mpv (flatpak run {MPV_APP}): {e}"))?;

    // Wait for the IPC socket (Flatpak cold start can take a few seconds).
    let deadline = Instant::now() + Duration::from_secs(30);
    let stream = loop {
        if let Ok(s) = UnixStream::connect(&sock) {
            break s;
        }
        if let Ok(Some(st)) = child.try_wait() {
            return Err(format!("mpv exited early ({st}); is {MPV_APP} installed?"));
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            return Err("mpv did not open its IPC socket".into());
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    stream
        .set_read_timeout(Some(Duration::from_millis(250)))
        .map_err(|e| e.to_string())?;
    let mut w = stream.try_clone().map_err(|e| e.to_string())?;
    let mut rd = BufReader::new(stream.try_clone().map_err(|e| e.to_string())?);

    let mut media = Media::load(&r.api, &r.item_id, &r.title);
    let mut q = Quality {
        bitrate: r.settings.bitrate,
        audio: media.streams.iter().find(|s| s.kind == "Audio").and_then(|s| s.index),
        session: api::rand_hex(16),
    };
    // Original quality is pointless above the file's own bitrate.
    if media.source_bitrate > 0 && q.bitrate >= media.source_bitrate {
        q.bitrate = 0;
    }
    let url = q.url(&r.api, &media);
    let start = if r.start > 1.0 { format!("{:.3}", r.start) } else { "none".to_string() };
    let setup = [
        json!({"command": ["set_property", "http-header-fields", [r.api.auth_only_header()]]}),
        json!({"command": ["set_property", "start", start]}),
        json!({"command": ["set_property", "force-media-title", media.title]}),
        json!({"command": ["observe_property", 1, "pause"]}),
        json!({"command": ["observe_property", 2, "eof-reached"]}),
        json!({"command": ["loadfile", url]}),
    ];
    for c in setup {
        send(&mut w, c).map_err(|e| format!("mpv IPC: {e}"))?;
    }
    *CONTROL.lock().unwrap() = Some(stream);

    let mut rep = Reporter {
        api: &r.api,
        item: media.item_id.clone(),
        source: media.source_id.clone(),
        session: q.session.clone(),
        transcoding: q.bitrate > 0,
    };
    let info = |w: &mut UnixStream, media: &Media, q: &Quality| {
        let _ = send(w, json!({"command": ["script-message", "jellyxr-info", media.source_bitrate.to_string(),
            q.bitrate.to_string(), audio_list(&media.streams, q.audio).to_string()]}));
    };
    info(&mut w, &media, &q);
    let mut first_load = true;

    let mut pos = r.start;
    let mut dur = 0.0f64;
    let mut paused = false;
    let mut loaded = false;
    let mut eof = false;
    // Up Next: card shown / dismissed by the user / "play now" pressed
    let (mut upnext_shown, mut upnext_cancelled, mut go_next) = (false, false, false);
    // video position at which the countdown ends
    let mut upnext_deadline = f64::MAX;
    let mut icon_done = r.embed.is_some();
    let (mut vw, mut vh) = (0i64, 0i64);
    let mut load_error: Option<String> = None;
    let mut last_poll = Instant::now() - Duration::from_secs(5);
    let mut last_report = Instant::now();
    let mut buf: Vec<u8> = Vec::new();

    loop {
        if last_poll.elapsed() >= Duration::from_millis(500) {
            let _ = send(&mut w, json!({"command": ["get_property", "time-pos"], "request_id": 10}));
            let _ = send(&mut w, json!({"command": ["get_property", "duration"], "request_id": 11}));
            if vw == 0 {
                let _ = send(&mut w, json!({"command": ["get_property", "video-params"], "request_id": 13}));
            }
            if !icon_done {
                let _ = send(&mut w, json!({"command": ["get_property", "window-id"], "request_id": 12}));
            }
            last_poll = Instant::now();
        }
        if loaded && last_report.elapsed() >= Duration::from_secs(10) {
            rep.progress(pos, paused, "TimeUpdate");
            last_report = Instant::now();
        }
        // Up Next card near the end (from the credits, or N seconds before the end)
        if loaded && dur > 60.0 && r.settings.autoplay && !upnext_cancelled {
            if let Some((_, _, short)) = &media.next {
                let lead = r.settings.upnext_secs.clamp(5, 120) as f64;
                let at = media.credits.filter(|c| *c > dur * 0.6 && *c < dur - 5.0).unwrap_or(dur - lead);
                if !upnext_shown && pos >= at && pos < dur - 0.5 {
                    upnext_shown = true;
                    let count = r.settings.countdown_secs.clamp(1, 120) as f64;
                    upnext_deadline = (pos + count).min(dur);
                    let _ = send(&mut w, json!({"command": ["script-message", "jellyxr-upnext", short,
                        format!("{upnext_deadline:.2}")]}));
                } else if upnext_shown && !go_next && pos >= upnext_deadline - 0.2 && upnext_deadline < dur - 0.5 {
                    // countdown over before the end of the episode
                    go_next = true;
                } else if upnext_shown && pos < at - 3.0 {
                    // seeked back before the end: hide it again
                    upnext_shown = false;
                    let _ = send(&mut w, json!({"command": ["script-message", "jellyxr-upnext-hide"]}));
                }
            }
        }
        // Move on to the next episode, or close at the end.
        let at_end = eof && loaded;
        if go_next || at_end {
            let next = media.next.clone().filter(|_| go_next || (r.settings.autoplay && !upnext_cancelled));
            match next {
                Some((id, title, _)) => {
                    // finish the current episode
                    rep.stopped(if at_end && dur > 0.0 { dur } else { pos });
                    if let Err(e) = r.api.set_played(&media.item_id, true) {
                        eprintln!("jellyxr: mark played failed: {e}");
                    }
                    if rep.transcoding {
                        let (api, old) = (r.api.clone(), rep.session.clone());
                        std::thread::spawn(move || api.stop_transcode(&old));
                    }
                    media = Media::load(&r.api, &id, &title);
                    q.session = api::rand_hex(16);
                    q.audio = media.streams.iter().find(|s| s.kind == "Audio").and_then(|s| s.index);
                    // keep the chosen quality; original if the new file is smaller than it
                    if media.source_bitrate > 0 && q.bitrate >= media.source_bitrate {
                        q.bitrate = 0;
                    }
                    rep.item = media.item_id.clone();
                    rep.source = media.source_id.clone();
                    rep.session = q.session.clone();
                    rep.transcoding = q.bitrate > 0;
                    (loaded, eof, go_next, upnext_shown, upnext_cancelled) = (false, false, false, false, false);
                    (pos, dur) = (0.0, 0.0);
                    let _ = send(&mut w, json!({"command": ["script-message", "jellyxr-upnext-hide"]}));
                    let _ = send(&mut w, json!({"command": ["set_property", "start", "none"]}));
                    let _ = send(&mut w, json!({"command": ["set_property", "force-media-title", media.title]}));
                    let _ = send(&mut w, json!({"command": ["loadfile", q.url(&r.api, &media), "replace"]}));
                    let _ = send(&mut w, json!({"command": ["set_property", "pause", false]}));
                    info(&mut w, &media, &q);
                }
                None => {
                    go_next = false;
                    if at_end {
                        let _ = send(&mut w, json!({"command": ["quit"]}));
                        // the loop ends when mpv closes the socket
                        eof = false;
                        loaded = false;
                        rep.stopped(dur);
                        if let Err(e) = r.api.set_played(&media.item_id, true) {
                            eprintln!("jellyxr: mark played failed: {e}");
                        }
                    }
                }
            }
        }
        match rd.read_until(b'\n', &mut buf) {
            Ok(0) => break, // mpv closed the socket: it exited
            Ok(_) if buf.ends_with(b"\n") => {
                let msg: Value = serde_json::from_slice(&buf).unwrap_or(Value::Null);
                buf.clear();
                match msg.get("request_id").and_then(Value::as_i64) {
                    Some(10) => {
                        if let Some(p) = msg["data"].as_f64() {
                            pos = p;
                        }
                    }
                    Some(11) => {
                        if let Some(d) = msg["data"].as_f64() {
                            dur = d;
                        }
                    }
                    Some(13) => {
                        let d = &msg["data"];
                        if let (Some(a), Some(b)) = (d["dw"].as_i64(), d["dh"].as_i64()) {
                            (vw, vh) = (a, b);
                        }
                    }
                    Some(12) => {
                        if let Some(id) = msg["data"].as_u64().filter(|&id| id != 0) {
                            icon_done = true;
                            std::thread::spawn(move || set_window_icon(id));
                        }
                    }
                    _ => {}
                }
                match msg.get("event").and_then(Value::as_str) {
                    Some("file-loaded") => {
                        loaded = true;
                        load_error = None;
                        rep.start(pos);
                        last_report = Instant::now();
                        if q.bitrate > 0 {
                            // a transcode carries one audio track and no subtitles: add text subtitles
                            for st in media.streams.iter().filter(|s| s.kind == "Subtitle" && s.is_text_subtitle_stream == Some(true)) {
                                if let Some(i) = st.index {
                                    let title = st.display_title.clone().unwrap_or_default();
                                    let lang = st.language.clone().unwrap_or_default();
                                    let url = r.api.subtitle_url(&media.item_id, &media.source_id, i);
                                    let _ = send(&mut w, json!({"command": ["sub-add", url, "auto", title, lang]}));
                                }
                            }
                        }
                        if first_load && r.settings.show_stats {
                            let _ = send(&mut w, json!({"command": ["script-binding", "stats/display-stats-toggle"]}));
                        }
                        first_load = false;
                    }
                    Some("client-message") => {
                        let args: Vec<String> = msg["args"]
                            .as_array()
                            .map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect())
                            .unwrap_or_default();
                        let mut changed = false;
                        match args.first().map(String::as_str) {
                            Some("jellyxr-quality") => {
                                if let Some(b) = args.get(1).and_then(|v| v.parse::<u64>().ok()) {
                                    let b = if media.source_bitrate > 0 && b >= media.source_bitrate { 0 } else { b };
                                    changed = b != q.bitrate;
                                    q.bitrate = b;
                                }
                            }
                            Some("jellyxr-audio") => {
                                if let Some(i) = args.get(1).and_then(|v| v.parse::<i64>().ok()) {
                                    changed = Some(i) != q.audio && q.bitrate > 0;
                                    q.audio = Some(i);
                                }
                            }
                            Some("jellyxr-next") => go_next = media.next.is_some(),
                            Some("jellyxr-upnext-cancel") => upnext_cancelled = true,
                            _ => {}
                        }
                        if changed && loaded {
                            // reopen at the current position with the new stream
                            rep.stopped(pos);
                            if rep.transcoding {
                                let (api, old) = (r.api.clone(), rep.session.clone());
                                std::thread::spawn(move || api.stop_transcode(&old));
                            }
                            q.session = api::rand_hex(16);
                            rep.session = q.session.clone();
                            rep.transcoding = q.bitrate > 0;
                            loaded = false;
                            let _ = send(&mut w, json!({"command": ["set_property", "start", format!("{pos:.3}")]}));
                            let _ = send(&mut w, json!({"command": ["loadfile", q.url(&r.api, &media), "replace"]}));
                            info(&mut w, &media, &q);
                        }
                    }
                    Some("property-change") if msg["name"] == "pause" => {
                        let p = msg["data"].as_bool().unwrap_or(false);
                        if loaded && p != paused {
                            paused = p;
                            rep.progress(pos, paused, if p { "Pause" } else { "Unpause" });
                            last_report = Instant::now();
                        }
                    }
                    // with keep-open, mpv pauses on the last frame instead of quitting
                    Some("property-change") if msg["name"] == "eof-reached" => {
                        if msg["data"].as_bool() == Some(true) && loaded {
                            eof = true;
                        }
                    }
                    Some("end-file") => {
                        if msg["reason"].as_str() == Some("error") {
                            load_error = Some(msg["file_error"].as_str().unwrap_or("unknown error").to_string());
                            // nothing more will play: close mpv
                            let _ = send(&mut w, json!({"command": ["quit"]}));
                        }
                    }
                    _ => {}
                }
                let mut s = r.status.lock().unwrap();
                s.pos = pos;
                s.dur = dur;
                s.paused = paused;
                s.loaded = loaded;
                s.vw = vw;
                s.vh = vh;
            }
            Ok(_) => {} // partial line, keep reading
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) => {}
            Err(_) => break,
        }
    }
    *CONTROL.lock().unwrap() = None;
    if rep.transcoding {
        r.api.stop_transcode(&rep.session);
    }

    if loaded {
        rep.stopped(pos);
        if dur > 0.0 && pos / dur >= 0.92 {
            if let Err(e) = r.api.set_played(&media.item_id, true) {
                eprintln!("jellyxr: mark played failed: {e}");
            }
        }
    }
    let _ = child.wait();
    let _ = std::fs::remove_file(&sock);
    match (first_load, load_error) {
        (true, Some(e)) => Err(format!("mpv could not open the video: {e}")),
        (false, Some(e)) => Err(format!("The video stopped: {e}")),
        _ => Ok(()),
    }
}

/// The stream being played: original file, or a server transcode.
struct Quality {
    /// 0 = original file (direct play), else the maximum bitrate.
    bitrate: u64,
    /// Jellyfin index of the audio stream to transcode.
    audio: Option<i64>,
    session: String,
}

impl Quality {
    fn url(&self, api: &Api, m: &Media) -> String {
        if self.bitrate == 0 {
            return api.stream_url(&m.item_id, &m.source_id);
        }
        let mut u = api.transcode_url(
            &m.item_id,
            &m.source_id,
            &self.session,
            self.bitrate,
            settings::max_height_for(self.bitrate),
        );
        if let Some(a) = self.audio {
            u.push_str(&format!("&AudioStreamIndex={a}"));
        }
        u
    }
}

/// Server-side audio streams for the overlay's list while transcoding.
fn audio_list(streams: &[MediaStream], current: Option<i64>) -> Value {
    let list: Vec<Value> = streams
        .iter()
        .filter(|s| s.kind == "Audio")
        .filter_map(|s| {
            let i = s.index?;
            let label = s.display_title.clone().unwrap_or_else(|| format!("Track {i}"));
            Some(json!({"index": i, "label": label, "selected": Some(i) == current}))
        })
        .collect();
    json!(list)
}
