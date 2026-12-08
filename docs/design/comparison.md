# Competitor Comparison — Scrutineer

This document maps each **verified** friction point from [research.md](research.md) against what Scrutineer actually ships today, backed by measured numbers from [perf.md](perf.md) and captured screenshots in [screenshots/](screenshots/). Unverified claims from `research.md` are intentionally excluded.

---

## 1. Pain-Point Matrix (Verified Sources Only)

| Verified pain point | Reference & source | How Scrutineer addresses it | Evidence |
| --- | --- | --- | --- |
| **Multi-step .NET / Wine / Protontricks setup on Linux; Proton switches break install** | **Content Manager** ([niraami gist](https://gist.github.com/niraami/bb81efbb1427e472f3f9cc024d1b59be), [ANBAL534 comment](https://gist.github.com/ANBAL534/4f1693536f17b75ebcc8016e0d4cc071#gistcomment-3872704), [ProtonDB report](https://www.protondb.com/users/1926079315)) | Native compiled Rust binary (`egui`/`eframe`) built in CI for both `windows-latest` and `ubuntu-latest` (including Linux AppImage). No .NET/Wine runtime needed for the launcher itself; Steam library, Proton prefix, and `config.vdf` `CompatToolMapping` detection live in `scrutineer-paths` / `scrutineer-launch`. | CI builds & tests pass on Windows and Ubuntu; release binary is **`7.38 MB`**, window visible in **`120 ms`**, idle CPU **`0.3%`** ([perf.md](perf.md)). |
| **Donation-locked Full features / pre-release access** | **Content Manager** ([space-node.net guide](https://space-node.net/blog/assetto-corsa-content-manager-guide-2026)) | 100% free and open source (`MIT OR Apache-2.0`), zero paywalled tabs, zero telemetry, zero ads. | Workspace `Cargo.toml` license; full source in this repo. |
| **No Assetto Corsa EVO support; separate Windows-only tools (`Ronin`, `EvoForge`)** | **Content Manager / Ronin / EvoForge** ([simracingcockpit.gg EVO guide](https://simracingcockpit.gg/assetto-corsa-evo-mods/)) | Single app architecture with AC1 and a dedicated EVO `.kspkg` car mod manager (`scrutineer-evo` + `Section::Evo`) isolated cleanly from AC1 logic, resolving EVO via Steam's `libraryfolders.vdf`. | `crates/scrutineer-evo` unit tests + [spec.md §3.7](spec.md#37-evo-mods-kspkg-cars-only). |
| **Core-archive `content.kspkg` patching for EVO track mods** | **EvoForge** ([EvoForge Patreon post](https://www.patreon.com/posts/165830102)) | Scrutineer explicitly refuses to patch `content.kspkg` and displays a persistent notice in the EVO view explaining that only `.kspkg` car mods are in scope so game files stay untouched. | `evo-track-scope-notice` callout in `Section::Evo`. |
| **Heavier non-native launcher stacks (Python/JS / Electron)** | **Assertion** ([OverTake.gg](https://www.overtake.gg/downloads/dev-assertion-new-launcher-of-assetto-corsa-compatible-csp.61606/)), **Serein** ([Discord benchmark](https://github.com/ViceVerse-cz/Serein#measured-performance-vs-official-discord)) | Native Rust + `egui` with virtualized `ScrollArea::show_rows`, SQLite v3 fingerprint cache, `rayon` parallel scanning, and a fixed `128 MB` LRU thumbnail cap. | Warm scan of **286 cars / 3,076 skins, 56 tracks / 190 layouts** in **`76.1 ms`**; 5,000-car layout at `1280×800` in **`0.124 ms`** mean; fuzzy search per keystroke in **`0.715 ms`** mean ([perf.md](perf.md)). |
| **Controller support gated behind a separate Fullscreen mode or hardcoded per-gamepad browser mappings** | **Playnite** ([Controller Support Manual](https://api.playnite.link/docs/manual/gettingStarted/playniteFullscreenMode.html#controller-support)), **Heroic** ([Gamepad Navigation Wiki](https://github.com/Heroic-Games-Launcher/HeroicGamesLauncher/wiki/Gamepad-Navigation)) | One unified responsive desktop/handheld UI from `1280×800` to `2560×1440` with direct cross-platform `gilrs` controller navigation (D-pad/stick focus, `A` select, `B` back, `LB`/`RB` section switching, visible focus rings). | Unified layout verified at `1280×800` and `1920×1080` in [screenshots/](screenshots/). |

---

## 2. Visual & Feature Evidence

All screenshots below are real captures of Scrutineer's UI (not mockups):

- **Library & 12-skin Detail Panel** — Hero preview swaps on skin select (`←`/`→`), normalized specs in Inter tabular figures, resizable detail panel, and non-blocking broken-metadata banner:
  - [detail_12skins_1280x800.png](screenshots/detail_12skins_1280x800.png) · [detail_12skins_1920x1080.png](screenshots/detail_12skins_1920x1080.png)
- **Visual Brand Picker & Unified Query Bar** — Multi-select brand grid using only the user's own `ui/badge.png` (zero bundled logos), live cross-filtered counts, removable filter chips (`brand:`, `class:`, `power>`, `weight<`, `year>`, `tag:`), and pinned Smart Lists:
  - [brand_picker_1280x800.png](screenshots/brand_picker_1280x800.png) · [active_filters_1920x1080.png](screenshots/active_filters_1920x1080.png)
- **5,000-Car Virtualized Grid (Dark & Light, WCAG 2.2 AA)** — Tested at `1280×800` and `2560×1440`, with unit tests enforcing contrast ≥ 4.5:1 for text and ≥ 3.0:1 for borders/focus rings:
  - [grid5000_1280x800_dark.png](screenshots/grid5000_1280x800_dark.png) · [grid5000_2560x1440_light.png](screenshots/grid5000_2560x1440_light.png)
- **Quick Drive, Mod Installer & Online Server Browser:**
  - **Quick Drive (`scrutineer-launch`):** Practice / Hotlap / Race modes, CSP 24h lighting & Pure weather controller support, dynamic track grip presets, golden `race.ini` tests, and post-session lap readout from `out/race_out.json`.
  - **Mod Installer & Manager (`scrutineer-install` + `notify` watcher):** Global drag-and-drop `.zip`/`.7z` inspection before extraction with conflict detection and unpacked sizes, unknown-archive file tree, safe disable/re-enable (`cars_disabled`/`tracks_disabled`/`apps/python_disabled`) with `Ctrl+Z` Undo toast, explicit two-step permanent delete, and debounced filesystem auto-rescan.
  - **Online Server Browser (`scrutineer-online`):** Kunos lobby fetch with local JSON cache fallback, direct `ip:http_port` server probing (`/INFO`), parallel TCP RTT ping probing, O(1) missing-content checks against the local library, favourites, and `[REMOTE]` server join.

---

## 3. Where Scrutineer Is Still Behind (Honest Gaps)

Scrutineer intentionally ships a fast, reliable core first and does **not** yet match Content Manager or specialist tools in these areas:

1. **Deep keybinding / wheel-axis assignment & CSP install/version switching:** Scrutineer now includes lossless editors for AC video/audio/FFB/assists and a 2-pane CSP Settings Explorer (`extension/config` schemas), but full steering-wheel input binding and automated CSP version downloading are not yet built.
2. **3D Custom Showroom & skin painting:** Explicitly out of scope for Scrutineer (2D previews only).
3. **`.rar` mod archives:** `.zip` and `.7z` archives (including skin packs) are supported; `.rar` extraction is not yet implemented.
4. **Linux / Steam Deck on-hardware verification:** Scrutineer compiles and passes all tests on `ubuntu-latest` in CI and ships an AppImage in the release workflow, with Proton discovery honoring Steam's `config.vdf`, but live `acs.exe` launch through Proton and `gilrs` on physical Steam Deck hardware remain to be verified on-device.
5. **Encrypted `data.acd` / `.kn5` unpacking or server-side automatic mod installs:** Explicitly out of scope (`data.acd`/`.kn5` decryption is never performed; server download links open in the browser).
