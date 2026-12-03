# Performance Measurements — Scrutineer UI

Measured against the budgets in Section 8 of the UI/UX brief.

## Headless 5,000-Car Grid & Search (layout only, no GPU)

Command: `cargo test --release -p scrutineer-ui --test headless_perf -- --nocapture`  
Environment: Windows x86_64, Rust 1.92.0 (`--release`, thin LTO), 5,000 synthetic fixture cars, 100 simulated scroll frames after 3 warmup frames, 60 fuzzy-search keystrokes (`nucleo-matcher`).

| Workload (layout only, no GPU) | Mean | p99 | Visible drawn | Budget |
| --- | --- | --- | --- | --- |
| 5,000-car virtualized grid at `1280×800` | `0.124 ms` | `1.466 ms` | `25 / 5,000` | `< 16 ms` (60 fps) |
| 5,000-car virtualized grid at `2560×1440` | `0.251 ms` | `1.831 ms` | `90 / 5,000` | `< 16 ms` (60 fps) |
| Fuzzy search per keystroke (5,000 cars, `nucleo-matcher`) | `0.715 ms` | `3.800 ms` | — | Same frame (`< 16 ms`) |

*Note: These measurements cover egui CPU layout, tessellation, and `nucleo-matcher` filtering without GPU upload or swap-chain present. Full windowed GPU frame times, cold startup time (< 500 ms), cached 1,000-car load (< 1 s), thumbnail RAM cap, and idle CPU will be measured in Step 7.*

## Pending Full-App Budgets (Step 7)

| Metric | Budget | Status |
| --- | --- | --- |
| Window visible after launch | `< 500 ms` | Pending Step 7 |
| Library visible from cache (1,000 cars) | `< 1 s` | Pending Step 7 |
| Windowed GPU scroll (5,000 cars, desktop & Steam Deck) | `< 16 ms` (60 fps) | Pending Step 7 |
| Thumbnail memory cap | Fixed viewport-bounded cap | Pending Step 5/7 |
| Idle CPU | Close to `0%` | Pending Step 7 |
