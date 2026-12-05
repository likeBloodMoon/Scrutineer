use std::path::Path;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui;
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};

const DEBOUNCE: Duration = Duration::from_millis(450);

/// Watches `content/cars` and `content/tracks` off the UI thread and emits a single
/// debounced signal when mods are added, removed, or edited externally.
pub struct LibraryWatcher {
    _watcher: RecommendedWatcher,
    rx: Receiver<()>,
}

impl LibraryWatcher {
    pub fn start(ac_install_dir: &Path, ctx: egui::Context) -> Option<Self> {
        let (raw_tx, raw_rx) = mpsc::channel::<notify::Result<Event>>();
        let (out_tx, out_rx) = mpsc::channel::<()>();

        let mut watcher = notify::recommended_watcher(move |res| {
            let _ = raw_tx.send(res);
        })
        .ok()?;

        let cars = ac_install_dir.join("content").join("cars");
        let tracks = ac_install_dir.join("content").join("tracks");
        if cars.is_dir() {
            let _ = watcher.watch(&cars, RecursiveMode::NonRecursive);
        }
        if tracks.is_dir() {
            let _ = watcher.watch(&tracks, RecursiveMode::NonRecursive);
        }

        thread::spawn(move || {
            let mut pending: Option<Instant> = None;
            loop {
                match raw_rx.recv_timeout(Duration::from_millis(150)) {
                    Ok(Ok(_)) => {
                        pending = Some(Instant::now());
                    }
                    Ok(Err(_)) => {}
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        if let Some(at) = pending
                            && at.elapsed() >= DEBOUNCE
                        {
                            pending = None;
                            if out_tx.send(()).is_err() {
                                break;
                            }
                            ctx.request_repaint();
                        }
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
            }
        });

        Some(Self {
            _watcher: watcher,
            rx: out_rx,
        })
    }

    pub fn poll_changed(&self) -> bool {
        let mut changed = false;
        while self.rx.try_recv().is_ok() {
            changed = true;
        }
        changed
    }
}
