# Performance Measurements — Scrutineer UI

Measured against the budgets in Section 8 of the UI/UX brief.

## 1. Real Assetto Corsa Library Scan — Cold vs. Warm SQLite Cache

Command: `cargo run --release --bin scrutineer-scan`  
Install: `C:\Steam\steamapps\common\assettocorsa` (**286 cars / 3,076 skins, 56 tracks / 190 layouts**, 3 missing-JSON warnings).  
Environment: Windows x86_64, Rust 1.92.0 (`--release`, thin LTO), SQLite (`rusqlite` bundled, WAL mode).  
Cache key (schema v3): fingerprint of name + mtime + size of every metadata/preview file the scanner reads (`ui/`, each `skins/*/`, each track layout), gathered with one directory enumeration per folder. Representative of 3 runs (2026-12-03).

| Mode | Measured Time | Cache Hits | Budget |
| --- | --- | --- | --- |
| Sequential scan (no cache) | `501.2 ms` | `0` | — |
| Parallel scan (`rayon`, no cache) | `131.1 ms` | `0` | `< 5,000 ms` (first full scan) |
| SQLite cache — **cold launch** (scan + DB write) | `215.8 ms` | `0 / 342` | `< 5,000 ms` |
| SQLite cache — **warm launch** (fingerprint + DB read) | `76.1 ms` | `342 / 342` | `< 1,000 ms` (1,000-car target) |

The v1 cache (`32 ms` warm) only checked folder mtimes and missed in-place edits to layout `ui_track.json` and skin `ui_skin.json`. Probing each candidate file path individually (v2) cost `~240 ms` warm (slower than an uncached parallel scan), mostly from failed lookups of absent `preview.png`/`preview.jpg` variants; v3 enumerates each folder once instead.

## 2. Headless 5,000-Car Grid & Search (layout only, no GPU)

Command: `cargo test --release -p scrutineer-ui --test headless_perf -- --nocapture`  
Environment: Windows x86_64, Rust 1.92.0 (`--release`, thin LTO), 5,000 synthetic fixture cars, 100 simulated scroll frames after 3 warmup frames, 60 fuzzy-search keystrokes (`nucleo-matcher`).

| Workload (layout only, no GPU) | Mean | p99 | Visible drawn | Budget |
| --- | --- | --- | --- | --- |
| 5,000-car virtualized grid at `1280×800` | `0.124 ms` | `1.466 ms` | `25 / 5,000` | `< 16 ms` (60 fps) |
| 5,000-car virtualized grid at `2560×1440` | `0.251 ms` | `1.831 ms` | `90 / 5,000` | `< 16 ms` (60 fps) |
| Fuzzy search per keystroke (5,000 cars, `nucleo-matcher`) | `0.715 ms` | `3.800 ms` | — | Same frame (`< 16 ms`) |

*Note: Section 2 measurements cover egui CPU layout, tessellation, and `nucleo-matcher` filtering without GPU upload or swap-chain present.*

## 3. Pending Full-App Budgets (Step 7)

| Metric | Budget | Status |
| --- | --- | --- |
| Window visible after launch | `< 500 ms` | **`120 ms`** (release, Windows, until the main window handle exists) |
| Windowed GPU scroll (5,000 cars, desktop & Steam Deck) | `< 16 ms` (60 fps) | Pending Step 7 |
| Thumbnail memory cap | Fixed `128 MB` LRU cap (implemented in `apps/desktop/src/thumbs.rs`) | Measured under load in Step 7 |
| Idle CPU | Close to `0%` | **`0.3%` of one core** over 10 s idle, no controller attached (with a controller the UI polls at ~30 Hz) |
| Process memory after warm launch | — | `100 MB` working set / `239 MB` private (includes GPU driver allocations); release binary **`7.38 MB`** (`opt-level = "s"`, LTO, stripped, `ureq`) |
