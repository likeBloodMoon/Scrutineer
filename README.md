# Scrutineer

Fast, native, open-source launcher and mod manager for Assetto Corsa, written in Rust.

> **Status:** Early development (v0.1).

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
- `crates/scrutineer-content` — Parallel library scanner, SQLite scan cache, lenient JSON parser, unified search query with facets, and `scrutineer-scan` CLI
- `crates/scrutineer-ui` — Pure `egui` UI layer (library, filters, theme, i18n, gamepad navigation); performs no I/O
- `apps/desktop` — `eframe` host: path detection, background scanning, thumbnail decoding, and persisted user state

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
