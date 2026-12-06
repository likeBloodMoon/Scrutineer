use std::collections::VecDeque;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::UNIX_EPOCH;

use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};
use image::imageops::FilterType;

const THUMB_MAX_W: u32 = 480;
const THUMB_MAX_H: u32 = 270;
const WORKER_THREADS: usize = 2;
const MAX_CACHE_BYTES: usize = 64 * 1024 * 1024;
/// Pending decodes beyond this are dropped oldest-first: after fast scrolling they are
/// for cards that are long off-screen, and will be re-requested if they come back.
const MAX_PENDING: usize = 96;

/// Request stack shared with the decode workers. Workers take the NEWEST request first,
/// so whatever is on screen right now decodes before stale requests from earlier frames.
#[derive(Default)]
struct QueueState {
    pending: VecDeque<PathBuf>,
    closed: bool,
}

#[derive(Default)]
struct RequestQueue {
    state: Mutex<QueueState>,
    ready: Condvar,
}

struct DecodedThumb {
    path: PathBuf,
    image: Option<ColorImage>,
    bytes: usize,
}

struct CachedEntry {
    handle: Option<TextureHandle>,
    bytes: usize,
    last_used: u64,
}

/// Decodes and downscales preview images off the UI thread with a fixed 128 MB RAM LRU cap
/// plus an optional persistent disk cache of resized thumbnails.
pub struct ThumbCache {
    queue: Arc<RequestQueue>,
    res_rx: Receiver<DecodedThumb>,
    in_flight: HashSet<PathBuf>,
    entries: HashMap<PathBuf, CachedEntry>,
    total_bytes: usize,
    tick: u64,
    disk_dir: Option<PathBuf>,
}

impl ThumbCache {
    pub fn with_disk_cache(ctx: Context, disk_dir: Option<PathBuf>) -> Self {
        if let Some(dir) = &disk_dir {
            let _ = fs::create_dir_all(dir);
        }
        let queue = Arc::new(RequestQueue::default());
        let (res_tx, res_rx) = mpsc::channel::<DecodedThumb>();

        for _ in 0..WORKER_THREADS {
            let queue = Arc::clone(&queue);
            let tx = res_tx.clone();
            let ctx_clone = ctx.clone();
            let cache_dir = disk_dir.clone();
            thread::spawn(move || {
                while let Some(path) = queue.pop_newest() {
                    let image = decode_thumbnail_cached(&path, cache_dir.as_deref());
                    let bytes = image.as_ref().map(|i| i.pixels.len() * 4).unwrap_or(0);
                    if tx.send(DecodedThumb { path, image, bytes }).is_err() {
                        break;
                    }
                    ctx_clone.request_repaint();
                }
            });
        }

        Self {
            queue,
            res_rx,
            in_flight: HashSet::new(),
            entries: HashMap::new(),
            total_bytes: 0,
            tick: 0,
            disk_dir,
        }
    }

    /// Remove persisted resized thumbnails on disk and clear the in-memory cache.
    pub fn clear_disk_cache(&mut self) {
        self.clear();
        if let Some(dir) = &self.disk_dir {
            let _ = fs::remove_dir_all(dir);
            let _ = fs::create_dir_all(dir);
        }
    }

    /// Upload any thumbnails decoded since the last frame and enforce the 128 MB cap.
    pub fn poll(&mut self, ctx: &Context) {
        while let Ok(decoded) = self.res_rx.try_recv() {
            self.in_flight.remove(&decoded.path);
            let handle = decoded.image.map(|img| {
                let name = decoded.path.to_string_lossy();
                ctx.load_texture(name, img, TextureOptions::LINEAR)
            });
            self.tick = self.tick.wrapping_add(1);
            if let Some(old) = self.entries.insert(
                decoded.path,
                CachedEntry {
                    handle,
                    bytes: decoded.bytes,
                    last_used: self.tick,
                },
            ) {
                self.total_bytes = self.total_bytes.saturating_sub(old.bytes);
            }
            self.total_bytes += decoded.bytes;
        }
        self.evict_if_over_cap();
    }

    /// Return a cached texture, or queue a background decode if not yet requested.
    pub fn get_or_request(&mut self, path: &Path) -> Option<TextureHandle> {
        if let Some(entry) = self.entries.get_mut(path) {
            self.tick = self.tick.wrapping_add(1);
            entry.last_used = self.tick;
            return entry.handle.clone();
        }
        if self.in_flight.insert(path.to_path_buf()) {
            for dropped in self.queue.push(path.to_path_buf()) {
                self.in_flight.remove(&dropped);
            }
        }
        None
    }

    pub fn approx_memory_mb(&self) -> f32 {
        self.total_bytes as f32 / (1024.0 * 1024.0)
    }

    pub fn in_flight_len(&self) -> usize {
        self.in_flight.len()
    }

    pub fn clear(&mut self) {
        if let Ok(mut st) = self.queue.state.lock() {
            st.pending.clear();
        }
        self.in_flight.clear();
        self.entries.clear();
        self.total_bytes = 0;
    }

    fn evict_if_over_cap(&mut self) {
        while self.total_bytes > MAX_CACHE_BYTES {
            let oldest = self
                .entries
                .iter()
                .filter(|(_, e)| e.bytes > 0)
                .min_by_key(|(_, e)| e.last_used)
                .map(|(k, _)| k.clone());
            let Some(key) = oldest else {
                break;
            };
            if let Some(removed) = self.entries.remove(&key) {
                self.total_bytes = self.total_bytes.saturating_sub(removed.bytes);
            }
        }
    }
}

impl Drop for ThumbCache {
    fn drop(&mut self) {
        if let Ok(mut st) = self.queue.state.lock() {
            st.closed = true;
            st.pending.clear();
        }
        self.queue.ready.notify_all();
    }
}

impl RequestQueue {
    /// Queue a request; returns requests dropped to stay within `MAX_PENDING`.
    fn push(&self, path: PathBuf) -> Vec<PathBuf> {
        let Ok(mut st) = self.state.lock() else {
            return Vec::new();
        };
        if st.closed {
            return Vec::new();
        }
        st.pending.push_back(path);
        let excess = st.pending.len().saturating_sub(MAX_PENDING);
        let dropped = st.pending.drain(..excess).collect();
        drop(st);
        self.ready.notify_one();
        dropped
    }

    /// Block until a request is available and return the newest one, or `None` when closed.
    fn pop_newest(&self) -> Option<PathBuf> {
        let mut st = self.state.lock().ok()?;
        loop {
            if st.closed {
                return None;
            }
            if let Some(path) = st.pending.pop_back() {
                return Some(path);
            }
            st = self.ready.wait(st).ok()?;
        }
    }
}

fn thumb_cache_key(path: &Path) -> Option<String> {
    let meta = fs::metadata(path).ok()?;
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let mut h: u64 = 0xcbf29ce484222325;
    for b in path.to_string_lossy().as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x100000001b3);
    }
    for b in mtime
        .to_le_bytes()
        .into_iter()
        .chain(meta.len().to_le_bytes())
    {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    Some(format!("{h:016x}.jpg"))
}

fn decode_thumbnail_cached(path: &Path, disk_dir: Option<&Path>) -> Option<ColorImage> {
    let is_png = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("png"));
    let cached_path = if is_png {
        None
    } else {
        disk_dir.and_then(|dir| thumb_cache_key(path).map(|k| dir.join(k)))
    };
    if let Some(cp) = &cached_path
        && cp.is_file()
        && let Ok(img) = image::open(cp)
    {
        let rgba = img.to_rgba8();
        let size = [rgba.width() as usize, rgba.height() as usize];
        return Some(ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()));
    }

    let img = image::open(path).ok()?;
    let resized = if img.width() > THUMB_MAX_W || img.height() > THUMB_MAX_H {
        img.resize(THUMB_MAX_W, THUMB_MAX_H, FilterType::Triangle)
    } else {
        img
    };

    if let Some(cp) = &cached_path {
        let tmp = cp.with_extension("jpg.tmp");
        if resized
            .to_rgb8()
            .save_with_format(&tmp, image::ImageFormat::Jpeg)
            .is_ok()
        {
            let _ = fs::rename(&tmp, cp);
        }
    }

    let rgba = resized.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Some(ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()))
}
