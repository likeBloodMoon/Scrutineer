# Scrutineer

Fast, native, open-source launcher and mod manager for Assetto Corsa (with Assetto Corsa EVO `.kspkg` car mod support), written in Rust.

> **Status:** Active development (pre-beta). Windows and Linux CI green; Windows gameplay verified, Linux/Steam Deck Proton launch ready for on-hardware verification.

## Features

- **Fast Library Browser:** Auto-detects Assetto Corsa via Steam's `libraryfolders.vdf` (Windows and Linux) or a custom folder path. Parallel car, skin, track, and layout scanner (`rayon`) with SQLite fingerprint caching, lenient JSON parsing for hand-edited mod files, instant fuzzy search (`nucleo-matcher`) with facet filters and visual brand picker, virtualized `egui` grid/list, and a disk + 128 MB LRU thumbnail cache.
- **Quick Drive:** Opens on your last session so `Enter` drives it again. Practice, Hotlap, Race, Trackday, Drift, and Time Attack modes; Realism presets (`Gamer` / `Intermediate` / `Factory` / `Pro` + custom assists); ballast/restrictor and ghost car; track grip presets; draggable 24-hour sky bar and all 33 CSP WeatherFX / Pure weather types; writes `race.ini`, launches `acs.exe` (or Proton on Linux, honoring Steam's `config.vdf` compatibility tool mapping), and records personal best laps from `race_out.json`.
- **Online Server Browser:** Fetches the Kunos lobby with local cache fallback, direct `ip:http_port` `/INFO` probing, streamed TCP RTT pings, live `/JSON|` player & car-slot inspection, O(1) missing-content checks, favourites, and `[REMOTE]` server join (including CSP extended physics).
- **Mod Installer & Manager:** Global drag-and-drop `.zip` and `.7z` archive inspection for cars, tracks, apps, and skin packs with conflict previews and unpacked sizes, safe disable/re-enable (`cars_disabled` / `tracks_disabled` / `apps/python_disabled`) with `Ctrl+Z` Undo toast, two-step permanent deletion, debounced filesystem watcher, and replay/setup browsers.
- **Settings & CSP Explorer:** Lossless editors for `video.ini`, `audio.ini`, `controls.ini` (FFB), and `assists.ini`, plus a full 2-pane Custom Shaders Patch Settings Explorer parsing `extension/config` schemas.
- **Assetto Corsa EVO (`.kspkg` cars):** Detects EVO via Steam's `libraryfolders.vdf` and manages `.kspkg` car mods in `Saved Games/ACE/mods` with build-mismatch detection (intentionally refuses to patch `content.kspkg`).
- **Desktop & Handheld Ready:** Unified responsive UI (`1280×800` to `2560×1440`), Command Palette (`Ctrl+K`), native `gilrs` gamepad navigation, dark/light themes, and lightweight GitHub Releases update checking.
- **Standalone Scanner CLI (`scrutineer-scan`):** Quick library diagnostics and scan benchmarks.

## Run it

```bash
# Desktop app (release build recommended for real scan speed)
cargo run --release --bin scrutineer

# CLI scanner & benchmark
cargo run --release --bin scrutineer-scan
```

## Workspace layout

- `crates/scrutineer-paths` — Steam `libraryfolders.vdf`, `loginusers.vdf`, and `config.vdf` (`CompatToolMapping`) parsing for AC1 & EVO
- `crates/scrutineer-content` — Parallel library scanner, SQLite scan cache, lenient JSON parser, unified query/facets, and `scrutineer-scan` CLI
- `crates/scrutineer-launch` — Quick Drive & Online `race.ini` generation, CSP/Pure conditions, AC/CSP INI editors, Proton discovery & launch, and `race_out.json` parsing
- `crates/scrutineer-install` — `.zip`/`.7z` mod inspection & staged extraction, disable/re-enable with Undo, and replay/setup listing
- `crates/scrutineer-online` — Kunos lobby fetch + cache fallback, direct `/INFO` & `/JSON|` probing, parallel TCP ping, and missing-content checks
- `crates/scrutineer-evo` — Assetto Corsa EVO `.kspkg` car mod manager and build-mismatch checks
- `crates/scrutineer-ui` — Pure `egui` UI layer (zero disk or network I/O)
- `apps/desktop` — `eframe` host: background workers, thumbnail cache, SQLite PB store, file watcher, single-instance guard, and GitHub update check

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
