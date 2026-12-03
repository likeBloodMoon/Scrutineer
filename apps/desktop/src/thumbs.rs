use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};
use image::imageops::FilterType;

const THUMB_MAX_W: u32 = 480;
const THUMB_MAX_H: u32 = 270;
const WORKER_THREADS: usize = 2;
const MAX_CACHE_BYTES: usize = 128 * 1024 * 1024;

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

/// Decodes and downscales preview images off the UI thread with a fixed 128 MB LRU cap.
pub struct ThumbCache {
    req_tx: Sender<PathBuf>,
    res_rx: Receiver<DecodedThumb>,
    in_flight: HashSet<PathBuf>,
    entries: HashMap<PathBuf, CachedEntry>,
    total_bytes: usize,
    tick: u64,
}

impl ThumbCache {
    pub fn new(ctx: Context) -> Self {
        let (req_tx, req_rx) = mpsc::channel::<PathBuf>();
        let (res_tx, res_rx) = mpsc::channel::<DecodedThumb>();
        let shared_rx = Arc::new(Mutex::new(req_rx));

        for _ in 0..WORKER_THREADS {
            let rx = Arc::clone(&shared_rx);
            let tx = res_tx.clone();
            let ctx_clone = ctx.clone();
            thread::spawn(move || {
                loop {
                    let next = rx.lock().ok().and_then(|guard| guard.recv().ok());
                    let Some(path) = next else {
                        break;
                    };
                    let image = decode_thumbnail(&path);
                    let bytes = image.as_ref().map(|i| i.pixels.len() * 4).unwrap_or(0);
                    if tx.send(DecodedThumb { path, image, bytes }).is_err() {
                        break;
                    }
                    ctx_clone.request_repaint();
                }
            });
        }

        Self {
            req_tx,
            res_rx,
            in_flight: HashSet::new(),
            entries: HashMap::new(),
            total_bytes: 0,
            tick: 0,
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
            let _ = self.req_tx.send(path.to_path_buf());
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

fn decode_thumbnail(path: &Path) -> Option<ColorImage> {
    let img = image::open(path).ok()?;
    let resized = if img.width() > THUMB_MAX_W || img.height() > THUMB_MAX_H {
        img.resize(THUMB_MAX_W, THUMB_MAX_H, FilterType::Triangle)
    } else {
        img
    };
    let rgba = resized.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Some(ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()))
}
