# Scrutineer

Fast, native, open-source launcher and mod manager for Assetto Corsa, written in Rust.

> **Status:** v0.1 (read-only library browser). See [`Scrutineer — roadmap.md`](Scrutineer%20—%20roadmap.md) for the full plan.

## What works in v0.1

- Auto-detects Assetto Corsa via Steam's `libraryfolders.vdf` (Windows and Linux) or a custom folder path
- Parallel car, skin, track, and layout scanner (`rayon`) with lenient JSON parsing for hand-edited mod files
- Instant fuzzy search (`nucleo-matcher`) with brand, class, and country filters
- Virtualized `egui` desktop browser with background thumbnail decoding
- Standalone scanner CLI (`scrutineer-scan`) for quick library diagnostics and scan benchmarks

## Run it

```bash
# Desktop app (release build recommended for real scan speed)
cargo run --release --bin scrutineer

# CLI scanner & benchmark
cargo run --release --bin scrutineer-scan
```

## Workspace layout

- `crates/scrutineer-paths` — Steam `libraryfolders.vdf` parsing and AC path detection
- `crates/scrutineer-content` — Parallel library scanner, lenient JSON parser, fuzzy search, and `scrutineer-scan` CLI
- `apps/desktop` — `eframe`/`egui` desktop UI

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
