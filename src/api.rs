//! Minimal blocking Jellyfin API client. Call it from worker threads only.
//! The access token is sent in the Authorization header and never logged.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::fmt;
use std::sync::OnceLock;
use std::time::Duration;

pub const CLIENT: &str = "JellyXR";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug)]
pub enum ApiError {
    Unauthorized,
    Http(u16, String),
    Net(String),
    Parse(String),
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ApiError::Unauthorized => write!(f, "Not authorized"),
            ApiError::Http(c, m) if m.is_empty() => write!(f, "Server error {c}"),
            ApiError::Http(c, m) => write!(f, "Server error {c}: {m}"),
            ApiError::Net(m) => write!(f, "Network error: {m}"),
            ApiError::Parse(m) => write!(f, "Unexpected server reply: {m}"),
        }
    }
}

pub type Res<T> = Result<T, ApiError>;

fn net(e: ureq::Error) -> ApiError {
    ApiError::Net(e.to_string())
}

/// Random hex string from the kernel RNG.
pub fn rand_hex(bytes: usize) -> String {
    use std::io::Read;
    let mut buf = vec![0u8; bytes];
    if std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut buf))
        .is_err()
    {
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        for (i, b) in buf.iter_mut().enumerate() {
            *b = (t >> ((i % 16) * 8)) as u8 ^ (i as u8).wrapping_mul(31);
        }
    }
    buf.iter().map(|b| format!("{b:02x}")).collect()
}

/// Stable per-machine device id (derived from /etc/machine-id, not stored).
pub fn device_id() -> &'static str {
    static ID: OnceLock<String> = OnceLock::new();
    ID.get_or_init(|| {
        let seed = std::fs::read_to_string("/etc/machine-id").unwrap_or_else(|_| "jellyxr".into());
        // FNV-1a 64, twice with different salts -> 32 hex chars
        let h = |salt: &str| {
            let mut x: u64 = 0xcbf29ce484222325;
            for b in salt.bytes().chain(seed.trim().bytes()) {
                x ^= b as u64;
                x = x.wrapping_mul(0x100000001b3);
            }
            x
        };
        format!("{:016x}{:016x}", h("jellyxr-a"), h("jellyxr-b"))
    })
}

pub fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn null_default<'de, D, T>(d: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct UserData {
    pub playback_position_ticks: Option<i64>,
    pub played: Option<bool>,
    pub played_percentage: Option<f64>,
    pub unplayed_item_count: Option<i64>,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct MediaSource {
    #[serde(deserialize_with = "null_default")]
    pub id: String,
    pub bitrate: Option<u64>,
    pub media_streams: Option<Vec<MediaStream>>,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct MediaStream {
    #[serde(rename = "Type", deserialize_with = "null_default")]
    pub kind: String,
    pub index: Option<i64>,
    pub language: Option<String>,
    pub display_title: Option<String>,
    pub is_text_subtitle_stream: Option<bool>,
    pub is_external: Option<bool>,
    pub codec: Option<String>,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct User {
    #[serde(deserialize_with = "null_default")]
    pub id: String,
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    pub primary_image_tag: Option<String>,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct ServerInfo {
    pub server_name: Option<String>,
    pub version: Option<String>,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct Item {
    #[serde(deserialize_with = "null_default")]
    pub id: String,
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(rename = "Type", deserialize_with = "null_default")]
    pub kind: String,
    pub collection_type: Option<String>,
    pub series_id: Option<String>,
    pub series_name: Option<String>,
    pub season_id: Option<String>,
    pub index_number: Option<i64>,
    pub parent_index_number: Option<i64>,
    pub production_year: Option<i64>,
    pub run_time_ticks: Option<i64>,
    pub overview: Option<String>,
    pub official_rating: Option<String>,
    pub community_rating: Option<f64>,
    pub is_folder: Option<bool>,
    pub image_tags: Option<HashMap<String, String>>,
    pub series_primary_image_tag: Option<String>,
    pub parent_thumb_item_id: Option<String>,
    pub parent_thumb_image_tag: Option<String>,
    pub parent_backdrop_item_id: Option<String>,
    pub parent_backdrop_image_tags: Option<Vec<String>>,
    pub backdrop_image_tags: Option<Vec<String>>,
    pub user_data: Option<UserData>,
    pub media_sources: Option<Vec<MediaSource>>,
}

/// Which image to fetch: (item id, image type, tag)
#[derive(Clone, Debug)]
pub struct ImgSpec {
    pub item_id: String,
    pub kind: &'static str,
    pub tag: String,
}

impl Item {
    fn tag(&self, t: &str) -> Option<String> {
        self.image_tags.as_ref()?.get(t).cloned()
    }
    fn spec(id: &str, kind: &'static str, tag: String) -> ImgSpec {
        ImgSpec { item_id: id.to_string(), kind, tag }
    }

    /// Portrait poster (2:3).
    pub fn poster(&self) -> Option<ImgSpec> {
        let series = || match (&self.series_id, &self.series_primary_image_tag) {
            (Some(id), Some(t)) => Some(Self::spec(id, "Primary", t.clone())),
            _ => None,
        };
        let own = || self.tag("Primary").map(|t| Self::spec(&self.id, "Primary", t));
        if self.kind == "Episode" { series().or_else(own) } else { own().or_else(series) }
    }

    /// Landscape image (16:9).
    pub fn wide(&self) -> Option<ImgSpec> {
        let landscape_primary = matches!(
            self.kind.as_str(),
            "Episode" | "CollectionFolder" | "UserView" | "Video" | "TvChannel"
        );
        if landscape_primary {
            if let Some(t) = self.tag("Primary") {
                return Some(Self::spec(&self.id, "Primary", t));
            }
        }
        if let Some(t) = self.tag("Thumb") {
            return Some(Self::spec(&self.id, "Thumb", t));
        }
        if let (Some(id), Some(t)) = (&self.parent_thumb_item_id, &self.parent_thumb_image_tag) {
            return Some(Self::spec(id, "Thumb", t.clone()));
        }
        if let Some(t) = self.backdrop_image_tags.as_ref().and_then(|v| v.first()) {
            return Some(Self::spec(&self.id, "Backdrop", t.clone()));
        }
        if let (Some(id), Some(t)) = (
            &self.parent_backdrop_item_id,
            self.parent_backdrop_image_tags.as_ref().and_then(|v| v.first()),
        ) {
            return Some(Self::spec(id, "Backdrop", t.clone()));
        }
        self.tag("Primary").map(|t| Self::spec(&self.id, "Primary", t))
    }

    pub fn resume_secs(&self) -> f64 {
        self.user_data
            .as_ref()
            .and_then(|u| u.playback_position_ticks)
            .unwrap_or(0) as f64
            / 1e7
    }
    pub fn played(&self) -> bool {
        self.user_data.as_ref().and_then(|u| u.played).unwrap_or(false)
    }
    pub fn runtime_secs(&self) -> f64 {
        self.run_time_ticks.unwrap_or(0) as f64 / 1e7
    }
    pub fn progress(&self) -> Option<f64> {
        let p = self.user_data.as_ref()?.played_percentage?;
        (p > 0.0 && p < 100.0).then_some(p / 100.0)
    }
    pub fn unplayed(&self) -> i64 {
        self.user_data.as_ref().and_then(|u| u.unplayed_item_count).unwrap_or(0)
    }
    pub fn ep_code(&self) -> Option<String> {
        if self.kind != "Episode" {
            return None;
        }
        Some(match (self.parent_index_number, self.index_number) {
            (Some(s), Some(e)) => format!("S{s} E{e}"),
            (None, Some(e)) => format!("E{e}"),
            _ => "Episode".into(),
        })
    }
    /// "Series S1 E2 – Name" for episodes, else the name.
    pub fn full_title(&self) -> String {
        match (&self.series_name, self.ep_code()) {
            (Some(s), Some(c)) => format!("{s} {c} – {}", self.name),
            _ => self.name.clone(),
        }
    }

    pub fn media_source(&self) -> Option<&MediaSource> {
        self.media_sources.as_ref().and_then(|v| v.first())
    }

}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ItemsResult {
    #[serde(default, deserialize_with = "null_default")]
    items: Vec<Item>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct AuthUser {
    id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct AuthResult {
    access_token: String,
    user: AuthUser,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "PascalCase")]
pub struct QuickConnect {
    pub secret: String,
    pub code: String,
    #[serde(default)]
    pub authenticated: bool,
}

/// Cloneable, Send client. Deliberately has no Debug impl (holds the token).
#[derive(Clone)]
pub struct Api {
    pub server: String,
    pub token: String,
    pub user_id: String,
    agent: ureq::Agent,
}

pub fn agent(timeout_secs: u64) -> ureq::Agent {
    let cfg = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(timeout_secs)))
        .http_status_as_error(false)
        .user_agent(format!("{CLIENT}/{VERSION}"))
        .build();
    ureq::Agent::new_with_config(cfg)
}

pub fn normalize_server(s: &str) -> String {
    let s = s.trim().trim_end_matches('/');
    if s.starts_with("http://") || s.starts_with("https://") {
        s.to_string()
    } else {
        format!("http://{s}")
    }
}

type Resp = ureq::http::Response<ureq::Body>;

impl Api {
    pub fn new(server: &str, token: &str, user_id: &str) -> Api {
        Api {
            server: normalize_server(server),
            token: token.into(),
            user_id: user_id.into(),
            agent: agent(30),
        }
    }

    fn auth_header(&self) -> String {
        let mut h = format!(
            "MediaBrowser Client=\"{CLIENT}\", Device=\"Steam Frame\", DeviceId=\"{}\", Version=\"{VERSION}\"",
            device_id()
        );
        if !self.token.is_empty() {
            h.push_str(&format!(", Token=\"{}\"", self.token));
        }
        h
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.server, path)
    }

    fn body(r: &mut Resp) -> Res<String> {
        let status = r.status().as_u16();
        let text = r
            .body_mut()
            .with_config()
            .limit(64 << 20)
            .read_to_string()
            .unwrap_or_default();
        match status {
            200..=299 => Ok(text),
            401 => Err(ApiError::Unauthorized),
            _ => Err(ApiError::Http(status, text.chars().take(160).collect())),
        }
    }

    fn parse<T: DeserializeOwned>(s: &str) -> Res<T> {
        serde_json::from_str(s).map_err(|e| ApiError::Parse(e.to_string()))
    }

    pub fn get_json<T: DeserializeOwned>(&self, path: &str) -> Res<T> {
        let mut r = self
            .agent
            .get(&self.url(path))
            .header("Authorization", &self.auth_header())
            .header("Accept", "application/json")
            .call()
            .map_err(net)?;
        Self::parse(&Self::body(&mut r)?)
    }

    pub fn post(&self, path: &str, body: Option<&Value>) -> Res<String> {
        let req = self
            .agent
            .post(&self.url(path))
            .header("Authorization", &self.auth_header())
            .header("Accept", "application/json");
        let mut r = match body {
            Some(b) => req
                .header("Content-Type", "application/json")
                .send(b.to_string().as_bytes())
                .map_err(net)?,
            None => req.send_empty().map_err(net)?,
        };
        Self::body(&mut r)
    }

    pub fn delete(&self, path: &str) -> Res<String> {
        let mut r = self
            .agent
            .delete(&self.url(path))
            .header("Authorization", &self.auth_header())
            .call()
            .map_err(net)?;
        Self::body(&mut r)
    }

    // ---- authentication ----

    pub fn authenticate(server: &str, username: &str, password: &str) -> Res<Api> {
        let mut api = Api::new(server, "", "");
        let s = api.post(
            "/Users/AuthenticateByName",
            Some(&json!({ "Username": username, "Pw": password })),
        )?;
        let a: AuthResult = Self::parse(&s)?;
        api.token = a.access_token;
        api.user_id = a.user.id;
        Ok(api)
    }

    pub fn quick_connect_start(server: &str) -> Res<(Api, QuickConnect)> {
        let api = Api::new(server, "", "");
        let s = api.post("/QuickConnect/Initiate", None)?;
        let qc = Self::parse(&s)?;
        Ok((api, qc))
    }

    pub fn quick_connect_poll(&self, secret: &str) -> Res<bool> {
        let qc: QuickConnect = self.get_json(&format!("/QuickConnect/Connect?secret={}", url_encode(secret)))?;
        Ok(qc.authenticated)
    }

    pub fn quick_connect_finish(&mut self, secret: &str) -> Res<()> {
        let s = self.post("/Users/AuthenticateWithQuickConnect", Some(&json!({ "Secret": secret })))?;
        let a: AuthResult = Self::parse(&s)?;
        self.token = a.access_token;
        self.user_id = a.user.id;
        Ok(())
    }

    pub fn logout(&self) -> Res<()> {
        self.post("/Sessions/Logout", None).map(|_| ())
    }

    // ---- browsing ----

    const IMG: &'static str = "enableImageTypes=Primary,Thumb,Backdrop&imageTypeLimit=1&enableUserData=true";

    fn items_at(&self, path: &str) -> Res<Vec<Item>> {
        Ok(self.get_json::<ItemsResult>(path)?.items)
    }

    pub fn resume(&self) -> Res<Vec<Item>> {
        self.items_at(&format!(
            "/UserItems/Resume?userId={}&limit=24&mediaTypes=Video&{}",
            self.user_id,
            Self::IMG
        ))
    }

    pub fn next_up(&self) -> Res<Vec<Item>> {
        self.items_at(&format!("/Shows/NextUp?userId={}&limit=24&{}", self.user_id, Self::IMG))
    }

    pub fn views(&self) -> Res<Vec<Item>> {
        self.items_at(&format!("/UserViews?userId={}", self.user_id))
    }

    pub fn children(&self, parent: &str, collection_type: Option<&str>) -> Res<Vec<Item>> {
        let (types, recursive) = match collection_type {
            Some("movies") => ("&includeItemTypes=Movie", true),
            Some("tvshows") => ("&includeItemTypes=Series", true),
            Some("boxsets") => ("&includeItemTypes=BoxSet", true),
            Some("homevideos") => ("", false),
            _ => ("", false),
        };
        self.items_at(&format!(
            "/Items?userId={}&parentId={}&recursive={recursive}{types}&sortBy=SortName&sortOrder=Ascending&{}",
            self.user_id,
            url_encode(parent),
            Self::IMG
        ))
    }

    pub fn seasons(&self, series: &str) -> Res<Vec<Item>> {
        self.items_at(&format!(
            "/Shows/{}/Seasons?userId={}&{}",
            url_encode(series),
            self.user_id,
            Self::IMG
        ))
    }

    pub fn episodes(&self, series: &str, season: &str) -> Res<Vec<Item>> {
        self.items_at(&format!(
            "/Shows/{}/Episodes?userId={}&seasonId={}&fields=Overview&{}",
            url_encode(series),
            self.user_id,
            url_encode(season),
            Self::IMG
        ))
    }

    pub fn item(&self, id: &str) -> Res<Item> {
        self.get_json(&format!("/Items/{}?userId={}", url_encode(id), self.user_id))
    }

    /// The episodes before and after `id` in the series (skipping missing ones).
    pub fn adjacent(&self, series: &str, id: &str) -> Res<(Option<Item>, Option<Item>)> {
        let list: ItemsResult = self.get_json(&format!(
            "/Shows/{}/Episodes?userId={}&adjacentTo={}&isMissing=false&{}",
            url_encode(series),
            self.user_id,
            url_encode(id),
            Self::IMG
        ))?;
        let v = list.items;
        let Some(i) = v.iter().position(|e| e.id == id) else { return Ok((None, None)) };
        Ok((if i > 0 { v.get(i - 1).cloned() } else { None }, v.get(i + 1).cloned()))
    }

    /// Start of the credits in seconds, if the server has media segments for the item.
    pub fn credits_start(&self, id: &str) -> Option<f64> {
        #[derive(Deserialize)]
        #[serde(rename_all = "PascalCase")]
        struct Seg {
            start_ticks: Option<i64>,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "PascalCase")]
        struct Segs {
            #[serde(default)]
            items: Vec<Seg>,
        }
        let s: Segs = self
            .get_json(&format!("/MediaSegments/{}?includeSegmentTypes=Outro", url_encode(id)))
            .ok()?;
        s.items.first()?.start_ticks.map(|t| t as f64 / 1e7)
    }

    pub fn me(&self) -> Res<User> {
        self.get_json("/Users/Me")
    }

    pub fn server_info(&self) -> Res<ServerInfo> {
        self.get_json("/System/Info/Public")
    }

    pub fn user_image_url(&self, tag: &str, size: i32) -> String {
        format!(
            "{}/Users/{}/Images/Primary?maxWidth={size}&maxHeight={size}&quality=90&format=Jpg&tag={}",
            self.server,
            self.user_id,
            url_encode(tag)
        )
    }

    /// HLS transcode at a maximum bitrate (Jellyfin converts on the fly).
    pub fn transcode_url(&self, id: &str, media_source: &str, session: &str, bitrate: u64, max_height: u32) -> String {
        let audio = 384_000u64.min(bitrate / 8);
        let video = bitrate.saturating_sub(audio).max(200_000);
        format!(
            "{}/Videos/{}/master.m3u8?DeviceId={}&MediaSourceId={}&PlaySessionId={}\
&VideoCodec=h264&AudioCodec=aac,ac3,eac3&TranscodingMaxAudioChannels=6&MaxAudioChannels=6\
&VideoBitrate={video}&AudioBitrate={audio}&MaxStreamingBitrate={bitrate}&MaxHeight={max_height}\
&SegmentContainer=ts&MinSegments=1&BreakOnNonKeyFrames=True&SubtitleMethod=External",
            self.server,
            url_encode(id),
            device_id(),
            url_encode(media_source),
            url_encode(session)
        )
    }

    /// External text subtitle as SRT (used with transcoded streams).
    pub fn subtitle_url(&self, id: &str, media_source: &str, index: i64) -> String {
        format!(
            "{}/Videos/{}/{}/Subtitles/{index}/0/Stream.srt",
            self.server,
            url_encode(id),
            url_encode(media_source)
        )
    }

    /// Ask the server to stop a running transcode.
    pub fn stop_transcode(&self, session: &str) {
        let _ = self.delete(&format!(
            "/Videos/ActiveEncodings?deviceId={}&playSessionId={}",
            device_id(),
            url_encode(session)
        ));
    }

    /// Forget the saved position, so the item leaves Continue Watching in every Jellyfin app.
    pub fn clear_resume(&self, id: &str) -> Res<()> {
        self.post(
            &format!("/UserItems/{}/UserData?userId={}", url_encode(id), self.user_id),
            Some(&serde_json::json!({ "PlaybackPositionTicks": 0 })),
        )
        .map(|_| ())
    }

    pub fn set_played(&self, id: &str, played: bool) -> Res<()> {
        let p = format!("/UserPlayedItems/{}?userId={}", url_encode(id), self.user_id);
        if played { self.post(&p, None) } else { self.delete(&p) }.map(|_| ())
    }

    pub fn image_url(&self, s: &ImgSpec, w: i32, h: i32) -> String {
        format!(
            "{}/Items/{}/Images/{}?maxWidth={w}&maxHeight={h}&quality=85&format=Jpg&tag={}",
            self.server,
            url_encode(&s.item_id),
            s.kind,
            url_encode(&s.tag)
        )
    }

    /// Direct stream URL. Contains no token: authenticate with `auth_only_header`.
    pub fn stream_url(&self, id: &str, media_source: &str) -> String {
        format!(
            "{}/Videos/{}/stream?static=true&MediaSourceId={}&DeviceId={}",
            self.server,
            url_encode(id),
            url_encode(media_source),
            device_id()
        )
    }

    /// Header for mpv. Single field so it contains no commas (mpv splits lists on ',').
    pub fn auth_only_header(&self) -> String {
        format!("Authorization: MediaBrowser Token=\"{}\"", self.token)
    }
}
