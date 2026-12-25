//! Poster loading: 4 background worker threads download images into a disk
//! cache (~/.cache/jellyxr/images) and decode them into GDK textures.

use crate::api::{self, Api, ImgSpec};
use gtk::gdk;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, mpsc};

struct Job {
    url: String,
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

fn dir() -> PathBuf {
    crate::config::cache_dir().join("images")
}

fn fetch(agent: &ureq::Agent, job: &Job) -> Option<gdk::Texture> {
    if !job.path.exists() {
        let mut r = agent
            .get(&job.url)
            .header("Accept", "image/jpeg,image/png")
            .call()
            .ok()?;
        if r.status().as_u16() != 200 {
            return None;
        }
        let bytes = r.body_mut().with_config().limit(16 << 20).read_to_vec().ok()?;
        let tmp = job.path.with_extension(format!("tmp{}", std::process::id()));
        std::fs::write(&tmp, &bytes).ok()?;
        std::fs::rename(&tmp, &job.path).ok()?;
    }
    match gdk::Texture::from_filename(&job.path) {
        Ok(t) => Some(t),
        Err(_) => {
            let _ = std::fs::remove_file(&job.path);
            None
        }
    }
}

pub async fn load(api: &Api, spec: &ImgSpec, w: i32, h: i32) -> Option<gdk::Texture> {
    let path = dir().join(format!(
        "{}_{}_{w}x{h}_{}.jpg",
        safe(&spec.item_id),
        spec.kind,
        safe(&spec.tag)
    ));
    let (tx, rx) = async_channel::bounded(1);
    pool()
        .lock()
        .unwrap()
        .send(Job { url: api.image_url(spec, w, h), path, tx })
        .ok()?;
    rx.recv().await.ok().flatten()
}
