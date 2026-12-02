use crate::config::Config;
use crate::library::tags::{file_mtime_and_size, find_cover_source, CoverSource};
use image::imageops::FilterType;
use image::ImageReader;
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

#[derive(Debug, Clone)]
pub struct DecodedImage {
    pub width: u32,
    pub height: u32,
    /// Premultiplied BGRA8 bytes ready for direct upload into ID2D1Bitmap!
    pub bgra: Vec<u8>,
}

struct LruMap<K, V> {
    cap: usize,
    order: VecDeque<K>,
    map: HashMap<K, V>,
}

impl<K: Eq + std::hash::Hash + Clone, V> LruMap<K, V> {
    fn new(cap: usize) -> Self {
        Self {
            cap: cap.max(1),
            order: VecDeque::new(),
            map: HashMap::new(),
        }
    }

    fn get(&mut self, k: &K) -> Option<&V> {
        if self.map.contains_key(k) {
            self.order.retain(|x| x != k);
            self.order.push_back(k.clone());
            self.map.get(k)
        } else {
            None
        }
    }

    fn insert(&mut self, k: K, v: V) {
        if self.map.contains_key(&k) {
            self.order.retain(|x| x != &k);
        } else if self.map.len() >= self.cap {
            if let Some(old) = self.order.pop_front() {
                self.map.remove(&old);
            }
        }
        self.order.push_back(k.clone());
        self.map.insert(k, v);
    }

    fn clear(&mut self) {
        self.order.clear();
        self.map.clear();
    }
}

struct Inner {
    /// Bounded thumbnail cache (max 100 entries @ 96x96 = ~3.6 MB max)
    thumbs: LruMap<String, Option<Arc<DecodedImage>>>,
    /// Bounded hero cover cache (max 2 entries @ 480x480 = ~1.8 MB max)
    heroes: LruMap<String, Option<Arc<DecodedImage>>>,
    pending: HashSet<String>,
}

#[derive(Clone)]
struct Job {
    track_path: String,
    want_hero: bool,
}

#[allow(dead_code)]
pub struct ArtCache {
    cache_dir: PathBuf,
    inner: Arc<Mutex<Inner>>,
    tx: Sender<Job>,
}

impl ArtCache {
    pub fn new<F>(on_ready: F) -> Self
    where
        F: Fn(String, bool) + Send + Sync + 'static,
    {
        let cache_dir = Config::cache_dir().join("art_cache");
        let _ = fs::create_dir_all(&cache_dir);

        let inner = Arc::new(Mutex::new(Inner {
            thumbs: LruMap::new(96),
            heroes: LruMap::new(2),
            pending: HashSet::new(),
        }));

        let (tx, rx) = mpsc::channel::<Job>();
        let rx = Arc::new(Mutex::new(rx));
        let on_ready = Arc::new(on_ready);

        for _ in 0..2 {
            let rx = Arc::clone(&rx);
            let inner = Arc::clone(&inner);
            let cache_dir = cache_dir.clone();
            let on_ready = Arc::clone(&on_ready);

            thread::Builder::new()
                .name("nava-art".into())
                .spawn(move || loop {
                    let job = {
                        let guard = rx.lock().unwrap();
                        guard.recv()
                    };
                    let Ok(job) = job else { break };

                    let loaded = load_and_resize(&cache_dir, &job.track_path, job.want_hero);
                    {
                        let mut g = inner.lock().unwrap();
                        let job_key = format!("{}|{}", job.track_path, job.want_hero);
                        g.pending.remove(&job_key);
                        if job.want_hero {
                            g.heroes.insert(job.track_path.clone(), loaded.map(Arc::new));
                        } else {
                            g.thumbs.insert(job.track_path.clone(), loaded.map(Arc::new));
                        }
                    }
                    on_ready(job.track_path, job.want_hero);
                })
                .ok();
        }

        Self {
            cache_dir,
            inner,
            tx,
        }
    }

    pub fn get_thumb(&self, track_path: &str) -> Option<Arc<DecodedImage>> {
        let mut g = self.inner.lock().unwrap();
        if let Some(hit) = g.thumbs.get(&track_path.to_string()) {
            return hit.clone();
        }
        let job_key = format!("{track_path}|false");
        if g.pending.insert(job_key) {
            let _ = self.tx.send(Job {
                track_path: track_path.to_string(),
                want_hero: false,
            });
        }
        None
    }

    pub fn get_hero(&self, track_path: &str) -> Option<Arc<DecodedImage>> {
        let mut g = self.inner.lock().unwrap();
        if let Some(hit) = g.heroes.get(&track_path.to_string()) {
            return hit.clone();
        }
        let job_key = format!("{track_path}|true");
        if g.pending.insert(job_key) {
            let _ = self.tx.send(Job {
                track_path: track_path.to_string(),
                want_hero: true,
            });
        }
        None
    }

    pub fn get_hero_bytes_for_smtc(&self, track_path: &str) -> Option<Vec<u8>> {
        match find_cover_source(Path::new(track_path))? {
            CoverSource::Embedded(b) => Some(b),
            CoverSource::Sidecar(p) => fs::read(p).ok(),
        }
    }

    pub fn trim_memory(&self) {
        let mut g = self.inner.lock().unwrap();
        g.thumbs.clear();
        g.heroes.clear();
    }

    pub fn invalidate(&self, track_path: &str) {
        let mut g = self.inner.lock().unwrap();
        g.thumbs.map.remove(track_path);
        g.heroes.map.remove(track_path);
    }

    #[allow(dead_code)]
    pub fn cache_dir(&self) -> &Path {
        &self.cache_dir
    }
}

fn fnv1a_hash(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn load_and_resize(cache_dir: &Path, track_path: &str, hero: bool) -> Option<DecodedImage> {
    let path = Path::new(track_path);
    let target_size = if hero { 480 } else { 96 };

    // Fast path: if folder sidecar cover exists and track has no embedded cover, share cache by sidecar hash!
    let src = find_cover_source(path)?;
    let (raw_bytes, cache_key) = match src {
        CoverSource::Embedded(bytes) => {
            let mut sample = Vec::with_capacity(256);
            sample.extend_from_slice(&bytes.len().to_le_bytes());
            let head = bytes.len().min(128);
            sample.extend_from_slice(&bytes[..head]);
            if bytes.len() > 256 {
                let mid = bytes.len() / 2;
                sample.extend_from_slice(&bytes[mid..mid + 64]);
                sample.extend_from_slice(&bytes[bytes.len() - 64..]);
            }
            let h = fnv1a_hash(&sample);
            (Some(bytes), format!("{h:016x}_{target_size}.jpg"))
        }
        CoverSource::Sidecar(p) => {
            let (mt, sz) = file_mtime_and_size(&p);
            let key_str = format!("{}|{}|{}", p.to_string_lossy().to_ascii_lowercase(), mt, sz);
            let h = fnv1a_hash(key_str.as_bytes());
            let disk_path = cache_dir.join(format!("{h:016x}_{target_size}.jpg"));
            if disk_path.is_file() {
                if let Ok(cached_bytes) = fs::read(&disk_path) {
                    if let Some(decoded) = decode_to_bgra(&cached_bytes, target_size) {
                        return Some(decoded);
                    }
                }
            }
            let bytes = fs::read(&p).ok()?;
            (Some(bytes), format!("{h:016x}_{target_size}.jpg"))
        }
    };

    let disk_path = cache_dir.join(&cache_key);
    if disk_path.is_file() {
        if let Ok(cached_bytes) = fs::read(&disk_path) {
            if let Some(decoded) = decode_to_bgra(&cached_bytes, target_size) {
                return Some(decoded);
            }
        }
    }

    let raw = raw_bytes?;
    let reader = ImageReader::new(Cursor::new(&raw)).with_guessed_format().ok()?;
    let img = reader.decode().ok()?;

    // Center-crop square then resize smoothly once, and save tiny JPEG on disk for instant future loads
    let (w, h) = (img.width(), img.height());
    let side = w.min(h);
    let x = (w - side) / 2;
    let y = (h - side) / 2;
    let cropped = img.crop_imm(x, y, side, side);
    let resized = cropped.resize_exact(target_size, target_size, FilterType::Triangle);
    let rgb = resized.to_rgb8();
    let _ = rgb.save(&disk_path);

    let rgba = resized.to_rgba8();
    Some(rgba_to_premultiplied_bgra(
        rgba.width(),
        rgba.height(),
        rgba.as_raw(),
    ))
}

fn decode_to_bgra(bytes: &[u8], expected_size: u32) -> Option<DecodedImage> {
    let reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let img = reader.decode().ok()?;
    let img = if img.width() != expected_size || img.height() != expected_size {
        img.resize_exact(expected_size, expected_size, FilterType::Triangle)
    } else {
        img
    };
    let rgba = img.to_rgba8();
    Some(rgba_to_premultiplied_bgra(
        rgba.width(),
        rgba.height(),
        rgba.as_raw(),
    ))
}

fn rgba_to_premultiplied_bgra(width: u32, height: u32, rgba: &[u8]) -> DecodedImage {
    let mut bgra = Vec::with_capacity(rgba.len());
    for px in rgba.chunks_exact(4) {
        let a = px[3] as u32;
        let r = (px[0] as u32 * a + 127) / 255;
        let g = (px[1] as u32 * a + 127) / 255;
        let b = (px[2] as u32 * a + 127) / 255;
        bgra.push(b as u8);
        bgra.push(g as u8);
        bgra.push(r as u8);
        bgra.push(px[3]);
    }
    DecodedImage {
        width,
        height,
        bgra,
    }
}
