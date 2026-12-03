# Competitive Research — Scrutineer UI & UX

This document benchmarks the six reference tools and ecosystems that define expectations for Assetto Corsa launchers, Assetto Corsa EVO mod tools, native `egui` desktop apps, and controller-friendly game libraries. Every claim is tied to a specific page (guide, gist, repo section, wiki/manual page, or resource listing); claims without a verified page-level source are marked **(unverified)** and **must never be used as evidence in `docs/design/comparison.md`**. All Scrutineer performance figures below are **design targets**, not measured results.

---

## 1. Content Manager (x4fab)

**Sources:**
- [Content Manager Guide — Lite vs Full, features, CSP setup (space-node.net)](https://space-node.net/blog/assetto-corsa-content-manager-guide-2026)
- [Content Manager source repository (gro-ove/actools, MS-PL)](https://github.com/gro-ove/actools)
- [Linux/Proton CM setup guide (niraami gist)](https://gist.github.com/niraami/bb81efbb1427e472f3f9cc024d1b59be), adapted from [ANBAL534 gist comment](https://gist.github.com/ANBAL534/4f1693536f17b75ebcc8016e0d4cc071#gistcomment-3872704)
- [ProtonDB user report on Proton version switching](https://www.protondb.com/users/1926079315)

### What works
- **Fast replacement for Kunos's stock launcher** with deep AC1 integration: Quick Drive, online server browser, mod installation and management (cars, tracks, skins, showrooms), and the ability to install and configure Custom Shaders Patch (CSP), which is a separate project ([space-node.net guide](https://space-node.net/blog/assetto-corsa-content-manager-guide-2026)).
- **Generous free Lite tier:** The free Lite build already includes core everyday features — Quick Drive, online server browser, and car/track/skin mod management — and **Lite can install CSP, which is a separate project**. The Full build (unlocked via a donation of any amount, minimum $2 on itch.io) adds work-in-progress features such as advanced server management/presets tabs and early access to pre-release builds ([space-node.net guide](https://space-node.net/blog/assetto-corsa-content-manager-guide-2026)).
- **Power-user search, filtering, and drag-and-drop installs** across large car/track libraries, plus missing-content checks when joining online servers *(unverified — specific doc/thread permalink not yet verified for all filter fields)*.

### What doesn't work & user friction points
1. **Windows-only .NET / WPF stack requires fragile workarounds on Linux & Steam Deck.**
   - According to [niraami's Linux setup gist](https://gist.github.com/niraami/bb81efbb1427e472f3f9cc024d1b59be) (adapted from [ANBAL534's gist comment](https://gist.github.com/ANBAL534/4f1693536f17b75ebcc8016e0d4cc071#gistcomment-3872704)), setup involves: forcing Proton 5.0-10 to trigger the .NET 4.5.2 prompt (which crashes afterward), running `winecfg` against the prefix, installing `.NET 4.7.2` via `protontricks 244210 -q dotnet472` on Proton 5.0 (noted as inconsistent from scratch), copying `Content Manager.exe` as `Content Manager Safe.exe`, symlinking host `loginusers.vdf` into the prefix's `Steam/config` directory, switching to Proton 6.3-8, and overriding Steam launch options with `proton waitforexitandrun ... 'Content Manager Safe.exe'; echo %command%`.
   - Switching Proton versions after initial setup can break the installation ([ProtonDB user report](https://www.protondb.com/users/1926079315)).
   - Newer community GE-Proton guides also report needing `vcrun2019`, `dotnet48`, `d3dcompiler_43`, `d3dx11_43`, removing Wine Mono, symlinking `Content Manager.exe` over `AssettoCorsa.exe`, and setting `WINEDLLOVERRIDES="uiautomationcore=b"` to avoid post-race crashes *(unverified — surfaced in aggregated ProtonDB/Reddit results; specific thread permalinks not yet verified)*.
2. **Visual clutter and nested settings maze:** Users report that CM's dense desktop-tool layout and deeply nested CSP/settings tabs feel overwhelming to newcomers and often require external video guides to navigate *(unverified — specific Reddit thread permalink not yet verified)*.
3. **High-DPI scaling and font rendering quirks:** Users on 4K/multi-monitor setups report blurry/pixelated fonts or text truncation without manual Windows DPI compatibility overrides *(unverified — specific issue/thread permalink not yet verified)*.
4. **Mouse-only ergonomics:** CM lacks native gamepad / 10-foot navigation for Steam Deck or sim rigs without a mouse *(unverified — no official gamepad support documented)*.
5. **No Assetto Corsa EVO support** (and none planned, because EVO runs on a new Kunos engine: [simracingcockpit.gg EVO mods guide](https://simracingcockpit.gg/assetto-corsa-evo-mods/)).
6. **Donation-locked WIP/server-management tabs and pre-release builds** in the Full tier ([space-node.net guide](https://space-node.net/blog/assetto-corsa-content-manager-guide-2026)).

### How Scrutineer's design addresses this
- **Native Rust binary on Windows and Linux** — no .NET/Wine setup for the launcher itself; auto-detects Steam libraries and the Proton prefix on first run.
- **Calm density, max 2 navigation levels** — 6 top-level sidebar sections, one accent colour, and a global `Ctrl+K` command palette.
- **Bundled DPI-aware font (Inter)** with full Latin Extended support (HU/SR/DE), targeting clean rendering across 75%–200% scale.
- **Unified mouse, keyboard, and gamepad (`gilrs`) navigation**, targeting full usability at 1280×800 (Steam Deck) up to 4K.
- **100% free and open source** (MIT / Apache-2.0), with dedicated EVO `.kspkg` car mod management.

---

## 2. Ronin (Assetto Corsa EVO Launcher)

**Sources:**
- [Assetto Corsa EVO Mods in 2026 (simracingcockpit.gg)](https://simracingcockpit.gg/assetto-corsa-evo-mods/)

### What works
- **Fills the EVO launcher gap** where Kunos has not shipped a built-in server-mod launcher ([simracingcockpit.gg EVO mods guide](https://simracingcockpit.gg/assetto-corsa-evo-mods/)).
- **Server-join mod installation:** Provides a live server browser that automatically installs required server mods and liveries when joining a server ([simracingcockpit.gg EVO mods guide](https://simracingcockpit.gg/assetto-corsa-evo-mods/)).

### What doesn't work & user friction points
1. **Windows-only and EVO-only:** Players running both AC1 and AC EVO need separate launchers ([simracingcockpit.gg EVO mods guide](https://simracingcockpit.gg/assetto-corsa-evo-mods/)).
2. **Early Access churn:** EVO updates frequently break community `.kspkg` mods during Early Access ([simracingcockpit.gg EVO mods guide](https://simracingcockpit.gg/assetto-corsa-evo-mods/)).

### How Scrutineer's design addresses this
- **One app for AC1 and EVO `.kspkg` car mods** (isolated in its own sidebar section and crate).
- **Explicit build-mismatch warnings** on EVO `.kspkg` entries when a mod may not match the current EVO build, plus safe enable/disable toggles with Undo.

---

## 3. EvoForge

**Sources:**
- [Assetto Corsa EVO Mods in 2026 (simracingcockpit.gg)](https://simracingcockpit.gg/assetto-corsa-evo-mods/)
- [EvoForge Patreon (Jésus Triste)](https://www.patreon.com/EvoForge) *(update posts hosted on Patreon; specific post permalink could not be fetched directly)*

### What works
- **Dedicated EVO track/mod installation and AC1-to-EVO conversion tooling** ([simracingcockpit.gg EVO mods guide](https://simracingcockpit.gg/assetto-corsa-evo-mods/)).
- **Restore-original option:** EvoForge's Patreon update notes describe an option to restore the original `content.kspkg` archive after patching ([EvoForge Patreon](https://www.patreon.com/EvoForge)).

### What doesn't work & user friction points
1. **Core-archive patching for EVO tracks:** Installing EVO track mods requires patching `content.kspkg` ([EvoForge Patreon](https://www.patreon.com/EvoForge)), which — even with a restore-original option — modifies a core game archive that Early Access updates can overwrite or break.
2. **Windows-only specialist utility** rather than a unified AC1 + EVO library manager ([simracingcockpit.gg EVO mods guide](https://simracingcockpit.gg/assetto-corsa-evo-mods/)).

### How Scrutineer's design addresses this
- **Honest scope boundary in the UI:** Scrutineer manages EVO `.kspkg` car mods only and **explicitly states in the EVO view** that track mods are out of scope because they require patching `content.kspkg`.

---

## 4. Assertion

**Sources:**
- [Assertion resource page on OverTake.gg](https://www.overtake.gg/downloads/dev-assertion-new-launcher-of-assetto-corsa-compatible-csp.61606/)

### What works
- **Modern alternative AC1 launcher direction** targeting CSP compatibility and a fresher visual presentation than CM ([Assertion on OverTake.gg](https://www.overtake.gg/downloads/dev-assertion-new-launcher-of-assetto-corsa-compatible-csp.61606/)).

### What doesn't work & user friction points
1. **Early development status and Python/JavaScript stack:** Still in development with unclear Linux/Steam Deck support and higher runtime overhead than a compiled native binary ([Assertion on OverTake.gg](https://www.overtake.gg/downloads/dev-assertion-new-launcher-of-assetto-corsa-compatible-csp.61606/)).

### How Scrutineer's design addresses this
- **Compiled Rust + native GPU rendering (`egui`/`eframe`)**, targeting window visible in < 500 ms, 60 fps scrolling across 5,000 cars, near-0% idle CPU, and native Windows + Linux/Steam Deck builds.

---

## 5. Serein

**Sources:**
- [Serein README — Measured Performance vs. Official Discord](https://github.com/ViceVerse-cz/Serein#measured-performance-vs-official-discord)
- [Serein Architecture & Monorepo Design](https://github.com/ViceVerse-cz/Serein/blob/main/docs/architecture.md)
- [Serein Design Tokens & UI Styling](https://github.com/ViceVerse-cz/Serein/blob/main/docs/design.md)
- [Serein Extensions Catalog](https://github.com/ViceVerse-cz/Serein-extensions)

### What works
- **Proves `egui`/`wgpu` can power a full daily-driver desktop app:** In Serein's published Discord client benchmark, Serein used **129.7 MB RAM** in a single process versus **1,178.4 MB** across 7 helper processes for the official Electron Discord client (~9× less memory, -89%) ([Serein benchmark](https://github.com/ViceVerse-cz/Serein#measured-performance-vs-official-discord)). Note: that figure compares a native Rust/egui Discord client against Electron Discord and is not an Assetto Corsa benchmark.
- **Clean architecture and design discipline:** Explicit design token documentation ([docs/design.md](https://github.com/ViceVerse-cz/Serein/blob/main/docs/design.md)), strict separation of UI and background work ([docs/architecture.md](https://github.com/ViceVerse-cz/Serein/blob/main/docs/architecture.md)), bundled Inter fonts, and a documented keyboard-shortcut sheet.

### What doesn't work / cautions to learn from
1. **Default `egui` widgets look utilitarian without a deliberate design system:** Achieving a calm, polished interface requires custom tokens, bundled typography, and explicit contrast checks ([Serein design docs](https://github.com/ViceVerse-cz/Serein/blob/main/docs/design.md)).
2. **Large scope takes time:** Building a mature desktop app in `egui` requires disciplined phasing so the core ships cleanly first *(unverified — general engineering observation)*.

### How Scrutineer's design applies these lessons
- **Strict UI/core boundary:** `scrutineer-ui` never touches disk or network; all I/O runs in `scrutineer-core` background jobs sending messages to the UI.
- **Design system + component gallery first:** Verify dark/light themes, WCAG 2.2 AA contrast, and 75%–200% scaling with 5,000 fake cars before building full screens.

---

## 6. Steam Big Picture, Heroic Games Launcher, and Playnite (Controller & Deck Patterns)

**Sources:**
- [Heroic Games Launcher Wiki — Gamepad Navigation](https://github.com/Heroic-Games-Launcher/HeroicGamesLauncher/wiki/Gamepad-Navigation)
- [Playnite Manual — Fullscreen Mode: Controller Support](https://api.playnite.link/docs/manual/gettingStarted/playniteFullscreenMode.html#controller-support)

### What works
- **Predictable gamepad action mapping:** Heroic maps D-pad (`padUp`/`padDown`/`padLeft`/`padRight`, 500 ms repeat) and left stick (250 ms repeat) to directional focus, right stick to scrolling main content (50 px per 50 ms), `mainAction` (A/Cross) to click/launch/open its `simple-keyboard` virtual keyboard on search, `back` (B/Circle) to navigate back or dismiss the virtual keyboard, and `altAction` (Y/Triangle) to open the game screen or delete characters in the virtual keyboard ([Heroic Gamepad Navigation Wiki](https://github.com/Heroic-Games-Launcher/HeroicGamesLauncher/wiki/Gamepad-Navigation)).
- **Broad SDL controller support in Playnite:** Playnite uses SDL with a community-sourced gamepad layout database supporting both XInput and DirectInput joysticks and controllers ([Playnite Controller Support Manual](https://api.playnite.link/docs/manual/gettingStarted/playniteFullscreenMode.html#controller-support)).

### What doesn't work & user friction points
1. **Controller support gated behind a separate Fullscreen mode:** Playnite states that controller support is available *exclusively* in Fullscreen mode rather than across a single unified desktop/handheld UI ([Playnite Controller Support Manual](https://api.playnite.link/docs/manual/gettingStarted/playniteFullscreenMode.html#controller-support)).
2. **Manual controller mapping & limited binding customization:** Heroic relies on Chromium's Gamepad API and requires per-controller layout mappings hardcoded in `src/helper/gamepad.ts` ([Heroic Gamepad Navigation Wiki](https://github.com/Heroic-Games-Launcher/HeroicGamesLauncher/wiki/Gamepad-Navigation)); Playnite notes that full button binding customization is not yet available (planned for Playnite 11) and unrecognized controllers require manual `gamecontrollerdb.txt` entries ([Playnite Controller Support Manual](https://api.playnite.link/docs/manual/gettingStarted/playniteFullscreenMode.html#controller-support)).
3. **Double-input conflicts** when Steam Input or desktop wrappers translate controller input into mouse/keyboard events simultaneously with native gamepad handling *(unverified — specific issue permalink not yet verified)*.
4. **Slow linear D-pad browsing** in huge libraries without shoulder-button section jumping or instant search triggers *(unverified — general UX observation across Steam Big Picture / Playnite)*.

### How Scrutineer's design addresses this
- **One unified responsive UI** from 1280×800 (Steam Deck) to 4K — no separate "Fullscreen mode" with missing settings.
- **Direct cross-platform `gilrs` controller support** with D-pad/stick focus, `A` select, `B` back, `LB`/`RB` section switching, visible focus rings, and AccessKit labels.
- **Targets zero layout shift** on uniform 16:9 preview cards with neutral placeholders and viewport-bounded thumbnail caching.

---

## Summary: Pain Points → Scrutineer Design Targets

| Pain point observed | Source | Scrutineer design target |
| --- | --- | --- |
| CM requires multi-step Proton/Protontricks + symlink setup on Linux; Proton switches can break it | [niraami gist](https://gist.github.com/niraami/bb81efbb1427e472f3f9cc024d1b59be), [ProtonDB report](https://www.protondb.com/users/1926079315) | Native Linux Rust binary; auto-detect Steam libraries and Proton prefix on first run (< 30 s to library) |
| CM's dense nested settings feel overwhelming | *(unverified)* | 6 flat sidebar sections, max 2 levels deep, global `Ctrl+K` command palette |
| High-DPI blurry fonts & text clipping in CM | *(unverified)* | Bundled Inter font (full Latin Extended for HU/SR/DE), clean at 75%–200% scale |
| Separate Fullscreen mode for controllers and manual mapping/layout overhead | [Playnite Controller Support Manual](https://api.playnite.link/docs/manual/gettingStarted/playniteFullscreenMode.html#controller-support), [Heroic Wiki](https://github.com/Heroic-Games-Launcher/HeroicGamesLauncher/wiki/Gamepad-Navigation) | One unified mouse + keyboard + `gilrs` gamepad UI tested at 1280×800 |
| Separate Windows-only tools for AC1 and EVO; `content.kspkg` patching for EVO tracks | [simracingcockpit.gg EVO guide](https://simracingcockpit.gg/assetto-corsa-evo-mods/), [EvoForge Patreon](https://www.patreon.com/EvoForge) | Single app for AC1 + EVO `.kspkg` cars; explicit UI note that EVO tracks are out of scope |
| Heavier non-native launcher stacks | [Assertion on OverTake](https://www.overtake.gg/downloads/dev-assertion-new-launcher-of-assetto-corsa-compatible-csp.61606/), [Serein Discord benchmark](https://github.com/ViceVerse-cz/Serein#measured-performance-vs-official-discord) | Native `egui`/`eframe` targeting < 500 ms window visible, 60 fps scrolling over 5,000 cars, near-0% idle CPU |
