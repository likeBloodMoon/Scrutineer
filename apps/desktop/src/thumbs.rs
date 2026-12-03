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

struct DecodedThumb {
    path: PathBuf,
    image: Option<ColorImage>,
}

/// Decodes and downscales preview images off the UI thread, uploading textures lazily.
pub struct ThumbCache {
    req_tx: Sender<PathBuf>,
    res_rx: Receiver<DecodedThumb>,
    in_flight: HashSet<PathBuf>,
    // shortcut: in-memory texture cache has no LRU eviction, add a cap when libraries exceed ~2000 thumbnails.
    textures: HashMap<PathBuf, Option<TextureHandle>>,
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
                    if tx.send(DecodedThumb { path, image }).is_err() {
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
            textures: HashMap::new(),
        }
    }

    /// Upload any thumbnails decoded since the last frame.
    pub fn poll(&mut self, ctx: &Context) {
        while let Ok(decoded) = self.res_rx.try_recv() {
            self.in_flight.remove(&decoded.path);
            let handle = decoded.image.map(|img| {
                let name = decoded.path.to_string_lossy();
                ctx.load_texture(name, img, TextureOptions::LINEAR)
            });
            self.textures.insert(decoded.path, handle);
        }
    }

    /// Return a cached texture, or queue a background decode if not yet requested.
    pub fn get_or_request(&mut self, path: &Path) -> Option<&TextureHandle> {
        if let Some(entry) = self.textures.get(path) {
            return entry.as_ref();
        }
        if self.in_flight.insert(path.to_path_buf()) {
            let _ = self.req_tx.send(path.to_path_buf());
        }
        None
    }

    pub fn clear(&mut self) {
        self.in_flight.clear();
        self.textures.clear();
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
