//! Poster loading: 4 background worker threads download images into a disk
//! cache (~/.cache/jellyxr/images) and decode them into GDK textures.

use crate::api::{self, Api, ImgSpec};
use gtk::gdk;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, mpsc};

struct Job {
    /// Candidate URLs, tried in order.
    urls: Vec<String>,
    path: PathBuf,
    tx: async_channel::Sender<Option<gdk::Texture>>,
}

fn safe(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect()
}

fn pool() -> &'static Mutex<mpsc::Sender<Job>> {
    static POOL: OnceLock<Mutex<mpsc::Sender<Job>>> = OnceLock::new();
    POOL.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<Job>();
        let rx = Arc::new(Mutex::new(rx));
        let _ = std::fs::create_dir_all(dir());
        for _ in 0..4 {
            let rx = rx.clone();
            std::thread::spawn(move || {
                let agent = api::agent(20);
                loop {
                    let job = match rx.lock().unwrap().recv() {
                        Ok(j) => j,
                        Err(_) => break,
                    };
                    let tex = fetch(&agent, &job);
                    let _ = job.tx.send_blocking(tex);
                }
            });
        }
        Mutex::new(tx)
    })
}

pub fn dir() -> PathBuf {
    crate::config::cache_dir().join("images")
}

fn download(agent: &ureq::Agent, url: &str) -> Option<(Vec<u8>, gdk::Texture)> {
    let mut r = agent.get(url).header("Accept", "image/jpeg,image/png").call().ok()?;
    if r.status().as_u16() != 200 {
        return None;
    }
    let bytes = r.body_mut().with_config().limit(16 << 20).read_to_vec().ok()?;
    if bytes.is_empty() {
        return None;
    }
    let tex = gdk::Texture::from_bytes(&gtk::glib::Bytes::from(&bytes[..])).ok()?;
    Some((bytes, tex))
}

fn fetch(agent: &ureq::Agent, job: &Job) -> Option<gdk::Texture> {
    if let Ok(t) = gdk::Texture::from_filename(&job.path) {
        return Some(t);
    }
    // Some servers occasionally cache an empty 200 reply for a resized image;
    // a slightly different size is a different server cache entry.
    for url in &job.urls {
        if let Some((bytes, tex)) = download(agent, url) {
            let tmp = job.path.with_extension(format!("tmp{}", std::process::id()));
            if std::fs::write(&tmp, &bytes).is_ok() {
                let _ = std::fs::rename(&tmp, &job.path);
            }
            return Some(tex);
        }
    }
    None
}

pub async fn load(api: &Api, spec: &ImgSpec, w: i32, h: i32) -> Option<gdk::Texture> {
    let key = format!("{}_{}_{w}x{h}_{}", safe(&spec.item_id), spec.kind, safe(&spec.tag));
    let urls = (0..3).map(|d| api.image_url(spec, w + d, h + d)).collect();
    load_urls(&key, urls).await
}

/// Load any image URL through the worker pool and disk cache (`key` names the cache file).
pub async fn load_urls(key: &str, urls: Vec<String>) -> Option<gdk::Texture> {
    let path = dir().join(format!("{}.jpg", safe(key)));
    let (tx, rx) = async_channel::bounded(1);
    pool().lock().unwrap().send(Job { urls, path, tx }).ok()?;
    rx.recv().await.ok().flatten()
}
