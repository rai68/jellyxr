//! Playback through the Flatpak mpv (io.mpv.Mpv), controlled over JSON IPC.
//!
//! mpv starts idle; the auth header, start position and URL are sent over the
//! IPC socket, so the access token never appears on a command line (`ps`).
//! Progress is reported to Jellyfin every 10 s and on pause/unpause/stop.

use crate::api::{self, Api};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub const MPV_APP: &str = "io.mpv.Mpv";

pub struct PlayRequest {
    pub api: Api,
    pub item_id: String,
    pub media_source_id: String,
    pub title: String,
    pub start: f64,
}

/// Video output options. Override with JELLYXR_MPV_ARGS="--opt1 --opt2".
fn mpv_args() -> Vec<String> {
    if let Ok(s) = std::env::var("JELLYXR_MPV_ARGS") {
        if !s.trim().is_empty() {
            return s.split_whitespace().map(String::from).collect();
        }
    }
    [
        "--hwdec=no",
        "--vo=gpu",
        "--gpu-api=opengl",
        "--gpu-context=x11egl",
        "--demuxer-max-bytes=96MiB",
        "--demuxer-max-back-bytes=32MiB",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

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
    item: &'a str,
    source: &'a str,
    session: String,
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
            "PlayMethod": "DirectPlay",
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

pub fn socket_dir() -> PathBuf {
    let rt = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
    PathBuf::from(rt).join("app").join(MPV_APP)
}

/// Runs one playback session; blocks until mpv exits.
pub fn run(r: PlayRequest) -> Result<(), String> {
    let dir = socket_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    let sock = dir.join(format!("jellyxr-{}.sock", std::process::id()));
    let _ = std::fs::remove_file(&sock);

    let mut child = Command::new("flatpak")
        .args(["run", MPV_APP])
        .args(mpv_args())
        .arg(format!("--input-ipc-server={}", sock.display()))
        .arg("--idle=once")
        .arg("--force-window=yes")
        .arg("--keep-open=no")
        .arg(format!("--title={} — JellyXR", r.title.replace('\n', " ")))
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
    let mut rd = BufReader::new(stream);

    let url = r.api.stream_url(&r.item_id, &r.media_source_id);
    let setup = [
        json!({"command": ["set_property", "http-header-fields", [r.api.auth_only_header()]]}),
        json!({"command": ["set_property", "start", if r.start > 1.0 { format!("{:.3}", r.start) } else { "none".to_string() }]}),
        json!({"command": ["observe_property", 1, "pause"]}),
        json!({"command": ["loadfile", url]}),
    ];
    for c in setup {
        send(&mut w, c).map_err(|e| format!("mpv IPC: {e}"))?;
    }

    let rep = Reporter {
        api: &r.api,
        item: &r.item_id,
        source: &r.media_source_id,
        session: api::rand_hex(16),
    };

    let mut pos = r.start;
    let mut dur = 0.0f64;
    let mut paused = false;
    let mut loaded = false;
    let mut eof = false;
    let mut load_error: Option<String> = None;
    let mut last_poll = Instant::now() - Duration::from_secs(5);
    let mut last_report = Instant::now();
    let mut buf: Vec<u8> = Vec::new();

    loop {
        if last_poll.elapsed() >= Duration::from_secs(1) {
            let _ = send(&mut w, json!({"command": ["get_property", "time-pos"], "request_id": 10}));
            let _ = send(&mut w, json!({"command": ["get_property", "duration"], "request_id": 11}));
            last_poll = Instant::now();
        }
        if loaded && last_report.elapsed() >= Duration::from_secs(10) {
            rep.progress(pos, paused, "TimeUpdate");
            last_report = Instant::now();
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
                    _ => {}
                }
                match msg.get("event").and_then(Value::as_str) {
                    Some("file-loaded") => {
                        loaded = true;
                        rep.start(pos);
                        last_report = Instant::now();
                    }
                    Some("property-change") if msg["name"] == "pause" => {
                        let p = msg["data"].as_bool().unwrap_or(false);
                        if loaded && p != paused {
                            paused = p;
                            rep.progress(pos, paused, if p { "Pause" } else { "Unpause" });
                            last_report = Instant::now();
                        }
                    }
                    Some("end-file") => match msg["reason"].as_str() {
                        Some("eof") => eof = true,
                        Some("error") => {
                            load_error = Some(msg["file_error"].as_str().unwrap_or("unknown error").to_string())
                        }
                        _ => {}
                    },
                    _ => {}
                }
            }
            Ok(_) => {} // partial line, keep reading
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) => {}
            Err(_) => break,
        }
    }

    if loaded {
        let final_pos = if eof && dur > 0.0 { dur } else { pos };
        rep.stopped(final_pos);
        let finished = eof || (dur > 0.0 && final_pos / dur >= 0.92);
        if finished {
            if let Err(e) = r.api.set_played(&r.item_id, true) {
                eprintln!("jellyxr: mark played failed: {e}");
            }
        }
    }
    let _ = child.wait();
    let _ = std::fs::remove_file(&sock);
    match (loaded, load_error) {
        (false, Some(e)) => Err(format!("mpv could not open the video: {e}")),
        _ => Ok(()),
    }
}
