//! User preferences (no secrets): ~/.config/jellyxr/settings.json.
//! The login (server, user id, token) stays in config.json.

use serde::{Deserialize, Serialize};
use std::os::unix::fs::PermissionsExt;

#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct Settings {
    /// Play videos inside the JellyXR window (else a separate mpv window).
    pub embed: bool,
    /// mpv --hwdec value ("no" or "auto-safe").
    pub hwdec: String,
    /// GTK renderer: "cairo" (software, lowest RAM), "gl" or "vulkan". Needs restart.
    pub renderer: String,
    /// mpv video output preset, see `vo_args`.
    pub video_output: String,
    /// Extra mpv options, space separated.
    pub mpv_extra: String,
    /// Default streaming bitrate in bit/s; 0 = original file (direct play).
    pub bitrate: u64,
    /// Interface scale in percent (25-200).
    pub ui_scale: u32,
    /// Player controls scale in percent (25-200).
    pub player_scale: u32,
    /// Show mpv's playback statistics overlay.
    pub show_stats: bool,
    /// Pointer: style ("dot", "ring", "arrow", "system"), colour id, size in px.
    pub cursor_style: String,
    pub cursor_color: String,
    pub cursor_size: i32,
    /// mpv read-ahead buffer in MiB (the back buffer is a third of it); 0 = Auto.
    pub video_buffer: u32,
    /// "low", "balanced" or "high": shifts the Auto buffer; Low also uses fewer decoder threads.
    pub memory_mode: String,
    /// Play the next episode automatically, with an Up Next card this many seconds before the end.
    pub autoplay: bool,
    pub upnext_secs: u32,
    /// Seconds the Up Next card counts down before the next episode starts.
    pub countdown_secs: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            embed: true,
            hwdec: "no".into(),
            renderer: "cairo".into(),
            video_output: "opengl-egl".into(),
            mpv_extra: String::new(),
            bitrate: 0,
            ui_scale: 100,
            player_scale: 100,
            show_stats: false,
            cursor_style: "dot".into(),
            cursor_color: "blue".into(),
            cursor_size: 28,
            video_buffer: 0,
            memory_mode: "balanced".into(),
            autoplay: true,
            upnext_secs: 30,
            countdown_secs: 30,
        }
    }
}

/// (id, label) of the mpv video output presets.
pub const VIDEO_OUTPUTS: &[(&str, &str)] = &[
    ("opengl-egl", "OpenGL (EGL) — default"),
    ("opengl-glx", "OpenGL (GLX)"),
    ("vulkan", "Vulkan (gpu-next)"),
    ("software", "Software (X11, high CPU)"),
];

pub const RENDERERS: &[(&str, &str)] = &[
    ("cairo", "Software — lowest memory (default)"),
    ("gl", "OpenGL"),
    ("vulkan", "Vulkan"),
];

/// (MiB, label) of the video buffer sizes; 0 = Auto.
pub const BUFFERS: &[(&str, &str)] = &[
    ("0", "Auto (default)"),
    ("32", "Small · 32 MB"),
    ("48", "Normal · 48 MB"),
    ("96", "Large · 96 MB"),
    ("192", "Huge · 192 MB"),
];

pub const UPNEXT_SECS: &[(&str, &str)] = &[("15", "15 s"), ("30", "30 s"), ("45", "45 s"), ("60", "60 s")];

pub const COUNTDOWN_SECS: &[(&str, &str)] =
    &[("5", "5 s"), ("10", "10 s"), ("15", "15 s"), ("20", "20 s"), ("25", "25 s"), ("30", "30 s")];

pub const MEMORY_MODES: &[(&str, &str)] =
    &[("low", "Low"), ("balanced", "Balanced (default)"), ("high", "High")];

pub const HWDEC: &[(&str, &str)] = &[("no", "Off — software decoding (default)"), ("auto-safe", "Auto (if available)")];

/// (bit/s, label, max height) of the streaming qualities; 0 = original.
pub const QUALITIES: &[(u64, &str, u32)] = &[
    (0, "Original", 0),
    (20_000_000, "20 Mbps · 1080p", 1080),
    (10_000_000, "10 Mbps · 1080p", 1080),
    (6_000_000, "6 Mbps · 1080p", 1080),
    (4_000_000, "4 Mbps · 720p", 720),
    (2_000_000, "2 Mbps · 720p", 720),
    (1_000_000, "1 Mbps · 480p", 480),
];

pub fn max_height_for(bitrate: u64) -> u32 {
    QUALITIES.iter().find(|q| q.0 == bitrate).map(|q| q.2).unwrap_or(1080)
}

fn path() -> std::path::PathBuf {
    crate::config::config_dir().join("settings.json")
}

impl Settings {
    pub fn load() -> Settings {
        let mut s: Settings = std::fs::read_to_string(path())
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        s.ui_scale = s.ui_scale.clamp(25, 200);
        s.player_scale = s.player_scale.clamp(25, 200);
        // earlier Small / Large sizes
        s.cursor_size = match s.cursor_size {
            20 => 14,
            40 => 48,
            n => n,
        };
        s
    }

    pub fn save(&self) -> std::io::Result<()> {
        let dir = crate::config::config_dir();
        std::fs::create_dir_all(&dir)?;
        let p = path();
        std::fs::write(&p, serde_json::to_string_pretty(self).map_err(std::io::Error::other)?)?;
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600))
    }

    /// Read-ahead buffer in MiB and why: a fixed choice, or Auto from where the
    /// server is and the memory preference. May block briefly (DNS) for Auto.
    pub fn buffer_plan(&self, server: &str) -> (u32, String) {
        if self.video_buffer > 0 {
            return (self.video_buffer.clamp(16, 256), "fixed".into());
        }
        let reach = crate::net::classify(server);
        let near = reach == crate::net::Reach::Local;
        let mib = match (self.memory_mode.as_str(), near) {
            ("low", true) => 32,
            ("low", false) => 64,
            ("high", true) => 96,
            ("high", false) => 192,
            (_, true) => 48,
            (_, false) => 96,
        };
        (mib, format!("Auto: {}, {} memory", reach.describe(), self.memory_mode))
    }

    /// mpv options for decoding and video output.
    pub fn mpv_args(&self, server: &str) -> Vec<String> {
        if let Ok(s) = std::env::var("JELLYXR_MPV_ARGS") {
            if !s.trim().is_empty() {
                return s.split_whitespace().map(String::from).collect();
            }
        }
        let vo: &[&str] = match self.video_output.as_str() {
            "opengl-glx" => &["--vo=gpu", "--gpu-api=opengl", "--gpu-context=x11"],
            "vulkan" => &["--vo=gpu-next", "--gpu-api=vulkan"],
            "software" => &["--vo=x11"],
            _ => &["--vo=gpu", "--gpu-api=opengl", "--gpu-context=x11egl"],
        };
        let mut a: Vec<String> = vo.iter().map(|s| s.to_string()).collect();
        a.push(format!("--hwdec={}", if self.hwdec.is_empty() { "no" } else { &self.hwdec }));
        let (buf, why) = self.buffer_plan(server);
        eprintln!("jellyxr: video buffer {buf} MiB ({why})");
        a.push(format!("--demuxer-max-bytes={buf}MiB"));
        a.push(format!("--demuxer-max-back-bytes={}MiB", buf / 3));
        if self.memory_mode == "low" {
            a.push("--vd-lavc-threads=4".into());
        }
        a.extend(self.mpv_extra.split_whitespace().map(String::from));
        a
    }

    pub fn embed_enabled(&self) -> bool {
        self.embed && std::env::var("JELLYXR_EMBED").map(|v| v != "0").unwrap_or(true)
    }
}
