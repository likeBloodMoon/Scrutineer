# Product & Interaction Specification — Scrutineer UI (`scrutineer-ui`)

This specification defines Scrutineer's information architecture, responsive layouts (1280×800 and 2560×1440), screen-by-screen states, interaction flows, copy (Fluent message IDs), keyboard/gamepad bindings, accessibility rules, and debug tooling.

All UI code lives in `scrutineer-ui` and receives state from `scrutineer-core` via message channels. **The UI thread never touches disk or network.** Implementation follows roadmap order: **First Run → Library → Drive → Mods → Online → EVO**.

---

## 1. Information Architecture

```
┌────────────────────────────────────────────────────────────────────────────┐
│ [Sidebar: 6 sections]  │  [Main Workspace (max 2 levels deep)]  │ [Detail] │
│  1. Drive (Home)       │   Top bar: sub-views + search/filters  │ (when    │
│  2. Library            │   Body: primary content / virtual grid │  open)   │
│  3. Online             │                                        │          │
│  4. Mods               │                                        │          │
│  5. EVO                │                                        │          │
│  6. Settings           │                                        │          │
├────────────────────────────────────────────────────────────────────────────┤
│ [Status Bar: Active job + progress | Game version | Platform / Proton]     │
└────────────────────────────────────────────────────────────────────────────┘
   Overlays: Command Palette (Ctrl+K) · Shortcut Help (?) · Debug (F12)
             Global Drag-and-Drop Banner · Bottom-Right Undo Toast Stack
```

### Navigation Depth Cap (max 2 levels)
| Level 1 (Sidebar) | Level 2 (Inline Sub-views) | Notes |
| --- | --- | --- |
| **Drive** | None | Single-screen home: Drive Again + Recent Setups + Quick Drive builder |
| **Library** | `Cars` · `Tracks` · `Skins` | Virtualized grid/list + right detail panel |
| **Online** | `All` · `Favourites` · `Recent` | Filterable server table + inline missing-content drawer |
| **Mods** | `Installed` · `Disabled` · `Queue` | Global drag-and-drop routes here |
| **EVO** | None | `.kspkg` car list + scope notice for EVO tracks |
| **Settings** | `Folders` · `Appearance` · `Controls` | App settings only; game graphics/FFB later |

### Responsive Breakpoints & German (+30%) Expansion Budget
| Region | 1280×800 (Steam Deck / Laptop) | 2560×1440 (Desktop / 1440p) | Scaling (75%–200%) |
| --- | --- | --- | --- |
| Left Sidebar | `184 px` fixed | `220 px` fixed | Scales proportionally; labels wrap or ellipsis only past 180% |
| Right Detail Panel | `340 px` (overlaps/collapses cleanly if main < `600 px`) | `420 px` docked | Never clips buttons; actions wrap into 2 rows if needed |
| Library Grid Columns | `3` cols (~`232 px` card w/ detail closed, `2`–`3` w/ detail open) | `6`–`7` cols (~`260 px` card) | Computed dynamically: `floor((avail_w + gap) / (236 + gap))` |
| Status Bar | `28 px` height, compact job text | `28 px` height, full job text + path | Tabular numbers prevent jitter |

**German text budget:** Every button, tab, and sidebar item reserves at least **+30% horizontal headroom** over English (e.g., `"Disabled"` → `"Deaktiviert"`, `"Drive again"` → `"Erneut fahren"`, `"Missing content"` → `"Fehlende Inhalte"`). No fixed-width buttons that clip text.

---

## 2. Global Surfaces

### 2.1 Status Bar (Bottom, persistent)
- **Left:** Active background job with inline determinate/indeterminate progress bar (e.g. `Scanning library… 412 / 1,240`, `Installing 2 mods…`, `Idle` when nothing is running). Clicking opens the relevant queue/warnings inline drawer.
- **Right:** Detected game version (e.g. `AC 1.16.4` · `EVO 0.9.1`) and platform (`Windows` or `Linux · Proton 9.0-4`).
- **Budget:** Never causes repaints when idle.

### 2.2 Command Palette (`Ctrl+K` or Gamepad `Y`)
- Centered floating panel (`560 px` wide at 1280×800, `640 px` at 2560×1440, max height `440 px`).
- **Default state (empty query):** Shows **Recent items** first (last 5 setups, cars, tracks, servers, actions).
- **Live fuzzy search (`nucleo`):** Searches across Cars, Tracks, Skins, Online Servers, Mods, Settings, and Actions (`Rescan library`, `Toggle theme`, `Open AC folder`, `Drive again`).
- **Keyboard/Gamepad:** Type immediately to filter; `↑`/`↓` or D-pad moves selection; `Enter`/`A` executes; `Esc`/`B` closes without side effects.
- **Copy (`cmd-palette-placeholder`):** `"Search cars, tracks, servers, mods, or actions…"`

### 2.3 Undo Toast Stack (Bottom-right)
- Non-blocking notification cards (max 3 visible, auto-dismiss after 6 s, paused on hover/focus).
- Every reversible destructive action (disable mod, remove mod to disabled folder, install mod) shows an inline **Undo** button (`Ctrl+Z` triggers the most recent toast's Undo).
- Permanent deletion is **never** a silent toast; it requires a clearly labelled secondary action with explicit confirmation.

### 2.4 Shortcut Help Overlay (`?`)
- Single-page reference grouped by **Navigation**, **Library**, **Drive**, and **Gamepad** with raised keycap labels. Dismissed with `Esc`, `?`, or `B`.

### 2.5 Performance Debug Overlay (`F12`)
- Lightweight top-right HUD (tabular monospace):
  - `Frame`: current / 99th-percentile frame time (`ms`) & FPS
  - `Visible`: drawn virtualized items / total items
  - `Jobs`: queued & active `scrutineer-core` background jobs
  - `Thumbs`: cached thumbnails count & RAM (`MB` / cap `MB`)
  - `UI I/O`: counter asserting `0` disk/network calls on UI thread

---

## 3. Screen-by-Screen Specification

### 3.1 First Run (Onboarding)
**Goal:** Library visible in **under 30 seconds** with zero manual path hunting.

- **Layout (1280×800 & 2560×1440):** Centered single-column card (`560 px` max width) on the canvas. No sidebar until confirmed.
- **Flow:**
  1. On launch, `scrutineer-core` auto-scans Steam `libraryfolders.vdf` (and Proton prefix on Linux).
  2. Shows detected paths in a clean checklist:
     - Assetto Corsa folder (`steamapps/common/assettocorsa`)
     - Documents / `cfg` folder (or Linux Proton `compatdata/244210/pfx/…` + detected Proton version)
     - Optional AC EVO mods folder (`Saved Games/ACE/mods`) if found
  3. Primary CTA: **`Looks right`** (`first-run-confirm`, focused by default — 1 click / `Enter` / `A` starts the scan and opens **Library**).
  4. Secondary CTA: **`Choose folder…`** (`first-run-pick-folder`) opens a folder picker or inline path editor.
- **States:**
  - *Loading:* Inline progress `"Looking for Steam libraries and Assetto Corsa…"` (< 500 ms).
  - *Empty / Not found:* Calm notice `"Couldn't find Assetto Corsa automatically."` + `"Point Scrutineer to the folder that contains content/."` + `Choose folder…` button.
  - *Partial:* AC found, Documents/Proton prefix not found yet → shows warning `"AC found, but Documents/cfg wasn't detected. You can browse your library now and set it later in Settings."` + `Looks right`.
  - *Error:* Selected folder lacks `content/` → inline error `"This folder doesn't contain a content/ directory. Pick the main assettocorsa folder."`
- **Input:** `Enter`/`A` confirms; `Tab`/D-pad moves to `Choose folder…`.

---

### 3.2 Drive (Home & Quick Drive Builder) — *Draft*
**Principle:** **1 click** to Drive Again; **≤ 3 clicks** for a new Quick Drive.

- **Layout at 1280×800:**
  - Top: **Drive Again** hero card (full width, `132 px` tall) — car + track thumbnails, summary line, and one primary accent **`Drive again`** button.
  - Middle: **Recent Setups** horizontal strip (3–4 compact clickable cards).
  - Bottom: **Quick Drive Builder** — 2-column grid (Left: Car + Skin picker, Track + Layout picker; Right: Session type, Laps/Duration, Time of day, Weather, Track surface) + pinned footer bar with summary sentence and **`Drive`** button.
- **Layout at 2560×1440:**
  - Max content width `1440 px` centered so lines don't stretch across 2560 px.
  - Top row splits 60/40: **Drive Again** card on left, **Saved Presets** list on right.
  - Quick Drive Builder expands to 3 clean columns (Car & Skin · Track & Layout · Session & Conditions).
- **Summary Sentence (live):**
  - Example (`drive-summary`): `"Practice · 20 min · Spa GP · Ferrari 458 GT2 · Rosso Corsa"`
- **Click-count verification:**
  - *Drive again:* Open app (lands on Drive) → click `Drive again` (**1 click**).
  - *New Quick Drive:* Click Car/Track selector (or pick a Recent/Preset) → pick item → click `Drive` (**≤ 3 clicks**).
- **States:**
  - *Empty (first launch before any session):* "Drive Again" card replaced by a calm starter card `"Pick a car and track below to start your first session."`
  - *Loading (library still scanning):* Skeleton placeholders for Car/Track pickers; `Drive` disabled with inline text `"Waiting for library scan…"`.
  - *In Session:* `Drive` button switches to `"Running Assetto Corsa…"` (non-blocking; user can still browse Library/Mods).
  - *Error (launch failed / missing `acs.exe` or Proton failure):* Inline error banner above footer explaining what failed and offering `"Open Settings"` or `"Retry via Steam"`.
  - *Partial (last car or track was disabled/removed):* `"Last setup unavailable: 'ferrari_488_gt3' is disabled."` + inline `"Re-enable"` or `"Pick another car"` button.
- **Input:** `Enter`/`A` on `Drive again` or `Drive` launches; `Ctrl+Enter` launches from anywhere on Drive; `LB`/`RB` switches sidebar sections.

---

### 3.3 Library (Cars, Tracks, Skins)
**Budget:** 5,000 cars scroll at **60 fps (< 16 ms/frame)**; search updates **same frame**; **zero layout shift**.

- **Sub-views:** `Cars` · `Tracks` · `Skins` (top tab strip inside main workspace).
- **Toolbar:**
  - Instant search input (typing anywhere in Library focuses & filters immediately).
  - Filter dropdowns/chips: `Brand`, `Class`, `Country`, `Tags`, `Source (All / Kunos / Mod)`, `Recently added`, `★ Favourites`.
  - Sort selector (`Name`, `Power`, `Weight`, `Year`, `Recently added`, `Skins` for cars; `Name`, `Length`, `Pitboxes`, `Layouts` for tracks).
  - View toggle (`Grid` / `List`) + Multi-select toggle (or `Ctrl+Click` / `Shift+Click`) showing a calm inline bulk-action bar (`N selected · Disable · Clear`).
- **Virtualized Grid & List:**
  - Drawn strictly via `ScrollArea::show_rows` over visible rows only.
  - **Card anatomy:** 16:9 neutral placeholder box (exact fixed aspect ratio → zero layout shift) → thumbnail fades in (`150 ms`, skipped when Reduce Motion is on) → Title (1 line, ellipsis), Brand + Class subtitle. No brand logos.
  - **Viewport-bounded thumbnail cache:** Only requests/retains thumbnails within viewport + small overscan window, bounded by a fixed memory cap (e.g. `128 MB`).
- **Layout:**
  - *1280×800:* 3-column grid (2–3 when detail panel is open); filters wrap cleanly onto a second compact row if needed.
  - *2560×1440:* 6–7 columns with detail panel docked at `420 px`.
- **States:**
  - *Empty (no content in folder):* `"No cars found in content/cars."` + `"Check AC folder in Settings"` button.
  - *Empty (filter returns 0):* `"No cars match 'xyz'."` + `"Clear filters"` button.
  - *Loading:* Shows cached items immediately if available; on cold scan shows neutral skeleton cards + inline scan progress in status bar.
  - *Partial (some `ui_car.json` broken):* Library loads normally; subtle inline banner `"3 items had broken metadata"` with `"View"` toggle (never blocks browsing).
  - *Error (AC folder unreadable):* Plain-language error with path and `"Choose folder…"` action.
- **Input:** Typing filters; `↑`/`↓`/`←`/`→` or D-pad navigates cards; `Enter`/`A` opens/focuses Detail panel; `Space` toggles multi-select; `Esc`/`B` closes detail or clears search.

---

### 3.4 Car / Track Detail Panel
- **Layout:** Docked right panel (`340 px` at 1280×800, `420 px` at 2560×1440).
- **Car Detail contents:**
  - Hero 16:9 preview (updates immediately when picking a skin).
  - Title, Brand · Class · Country · Year, primary accent **`Drive this`** button (sets car+skin in Quick Drive and switches to Drive).
  - Secondary actions: **`Open folder`**, **`Disable`** (moves to `cars_disabled` + Undo toast), **`Remove…`** (explicit confirmation inline bar: `"Permanently delete 'id'? [Cancel] [Delete]"`).
  - **Skins strip:** Horizontal scrollable thumbnails with keyboard `←`/`→` support and skin name readout.
  - **Specs grid:** Power, Torque, Weight, Top speed, 0–100, P/W ratio (tabular numbers) from `ui_car.json`.
  - **Metadata & Path:** Folder path (click to copy), tags, description.
- **Track Detail contents:**
  - Hero 16:9 preview + track outline image (from user's `outline.png` if present).
  - **`Drive this`**, `Open folder`, `Disable`, `Remove…`.
  - **Layouts selector** (updates preview, length, pitboxes), Circuit specs, folder path, tags, description.
- **Partial / Broken JSON State:**
  - Calm warning callout (warning colour token, never alarming red) showing exact file path:
    `"Metadata couldn't be parsed: content/cars/example_gt3/ui/ui_car.json — showing folder name only."` + `"Open file"` button.

---

### 3.5 Online Server Browser — *Draft*
- **Layout:**
  - Top bar: Sub-views (`All` · `Favourites` · `Recent`), live search, filter chips (`Hide empty`, `Hide full`, `Hide password`, `Have all content`).
  - Main table (virtualized rows, tabular numbers): `Ping (ms)` · `Server Name` · `Track` · `Classes` · `Players (12/24)` · `Lock` · `Content Status` (`Ready` green / `Missing 2` warning).
  - At 1280×800: `Classes` column folds into a compact subtitle under Server Name so nothing clips or scrolls horizontally.
  - Right / bottom inline drawer on row selection: Full car/track list, ping, player list, and **`Join`** button.
- **Missing Content Flow:**
  - Selecting or clicking `Join` on a server with missing content opens an inline breakdown (not a modal):
    - Lists exact missing car IDs and track/layout IDs.
    - For each item where the server provides a download URL, shows a **`Download`** / **`Open link`** button; otherwise notes `"No download link provided by server"`.
- **States:**
  - *Loading:* Inline progress `"Fetching server list…"` while showing cached servers if present.
  - *Empty:* `"No servers match your filters."` + `"Reset filters"`.
  - *Error (Kunos lobby unreachable):* `"Couldn't reach the lobby server. Showing last cached list from 12 min ago."` + `"Retry"` button.
  - *Partial:* Servers loaded, some ping probes timed out → displays `—` in Ping column.

---

### 3.6 Mods & Drag-and-Drop Install
- **Sub-views:** `Installed` · `Disabled` · `Queue`.
- **Global Drag-and-Drop Flow:**
  1. Dragging a `.zip` or `.7z` over any screen displays a calm full-window drop frame (`"Drop archive to inspect and install"`).
  2. Dropping opens the **Install Preview** panel inside **Mods → Queue** (never a blocking modal):
     - Lists every detected item grouped by type (`Cars`, `Tracks`, `Apps`), total unpacked size, and any **Conflict** badges (`"Already installed — will overwrite"` with per-item checkbox).
     - Single primary **`Install`** button + **`Cancel`**.
  3. On completion: Non-blocking toast `"Installed 2 cars (148 MB)"` with **`Undo`** (moves newly installed items to disabled/staging).
- **Unknown Archive State:**
  - Calm inline message: `"Couldn't recognise this archive as an Assetto Corsa mod."` + **`Show contents`** toggle (displays archive file tree) + **`Dismiss`**.
- **Disabled Mods Sub-view:**
  - Lists items in `cars_disabled` / `tracks_disabled` with one-click **`Enable`** (Undo toast) and explicit **`Delete permanently…`** (inline two-step confirmation).

---

### 3.7 EVO Mods (`.kspkg` Cars Only)
- **Scope Notice (persistent calm banner at top):**
  - Copy (`evo-track-scope-notice`): `"Scrutineer manages EVO .kspkg car mods only. EVO track mods require patching content.kspkg and are not supported to keep your game files safe."`
- **Main List:**
  - Virtualized table of `.kspkg` files in `Saved Games/ACE/mods` (and disabled folder): `Name` · `Size` · `Date Added` · `Status` · `Enabled` toggle (triggers Undo toast).
- **Build-Mismatch Warning:**
  - When a `.kspkg` file's modified date predates the detected EVO build date (or metadata version mismatches), shows an inline warning badge: `"May not match current EVO build"` with tooltip explaining why.
- **States:**
  - *Empty:* `"No .kspkg car mods installed yet. Drop a .kspkg file here to add one."`
  - *Not detected:* `"Assetto Corsa EVO folder wasn't found. Set it in Settings → Folders."`
  - *Error:* Plain-language read/write error with path and retry.

---

### 3.8 Settings
- **Sub-views:** `Folders` · `Appearance` · `Controls` (max 2 levels deep; game graphics/FFB settings explicitly deferred).
- **Folders:** AC1 install path, AC1 Documents/cfg path, Linux Proton prefix & version selector (with auto-detected default), EVO mods path.
- **Appearance:** Theme (`Dark` / `Light` / `System`), UI Scale (`75%`–`200%`, `Follow OS` default), Reduce Motion (`Follow OS` / `On` / `Off`), Language (`English`, `Magyar`, `Srpski (latinica)`, `Deutsch`).
- **Controls:** Gamepad device status (`gilrs`), enable/disable gamepad input, link to Shortcut Help (`?`).
- **Deferred Scope Note:** Inline muted note `"In-game graphics, audio, and FFB settings are planned for after v1.0."`

---

## 4. Input, Accessibility & Localization

### 4.1 Keyboard Shortcuts
| Key | Action | Context |
| --- | --- | --- |
| `Ctrl+K` | Open / close Command Palette | Global |
| `?` | Open / close Shortcut Help | Global (when not typing) |
| `F12` | Toggle Performance Debug Overlay | Global |
| `1` – `6` | Switch Sidebar section (Drive → Settings) | Global (when not typing) |
| `Ctrl+Z` | Undo last toast action | Global |
| `Ctrl+Enter` | Launch Quick Drive session | Drive screen |
| `/` or any letter | Focus search and filter | Library / Online / Mods |
| `Arrows` / `Tab` | Move focus across cards, rows, and controls | Global |
| `Enter` / `Space` | Activate focused control / toggle selection | Global |
| `Esc` | Close overlay / detail panel / clear search | Global |

### 4.2 Gamepad Mapping (`gilrs`)
| Input | Action | Notes |
| --- | --- | --- |
| `D-Pad` / `Left Stick` | Spatial focus navigation | Auto-repeat 250 ms; visible focus ring required |
| `Right Stick` | Smooth scroll active list/panel | 60 fps scroll |
| `A` (South) | Activate / Select / Drive | Primary action |
| `B` (East) | Back / Close panel / Dismiss overlay | Never destructive |
| `X` (West) | Contextual action (e.g. Toggle Favourite / Filters) | Labelled in footer hint |
| `Y` (North) | Open Command Palette (`Ctrl+K`) | Instant search from anywhere |
| `LB` / `RB` | Previous / Next sidebar section | Wraps or clamps cleanly |
| `LT` / `RT` | Previous / Next sub-view tab | e.g. Cars / Tracks / Skins |
| `Start` / `Menu` | Shortcut Help (`?`) | Shows gamepad legend |

**Double-input prevention:** When a `gilrs` gamepad is active, Scrutineer tracks input source cleanly and exposes a Settings toggle to disable native gamepad polling if the user prefers Steam Input's desktop emulation.

### 4.3 Accessibility & Scaling
- **AccessKit:** Enabled via `eframe`'s `accesskit` feature; every interactive widget (cards, icon buttons, filter chips, switches, progress bars) receives an explicit localized `accessible_name` and role.
- **Focus rings:** High-contrast 2 px accent focus ring with 2 px offset on every focusable element when navigating by keyboard or gamepad.
- **Scaling (75%–200%):** Follows OS DPI scale by default, with user multiplier in Settings. Zero overlapping or clipped text at 75%, 100%, 150%, and 200% across both 1280×800 and 2560×1440.

### 4.4 Localization (`fluent`)
- Every user-visible string is fetched via Fluent message IDs (zero hardcoded English UI strings in `scrutineer-ui`).
- Initial locale: **English (`en-US`)**. Planned locales supported by the bundled Latin Extended font: **Hungarian (`hu-HU`: `ő`, `ű`)**, **Serbian Latin (`sr-Latn`: `č`, `ć`, `đ`)**, and **German (`de-DE`: `ä`, `ö`, `ü`, `ß`)**.
- All component layouts are tested against German pseudo-expansion (+30% string length) in the component gallery.

---

## 5. Assumptions to Verify

Screens marked **Draft** above depend on technical details that have not been verified against the game or upstream source yet:

1. **Kunos lobby list fields (Online Server Browser — Section 3.5):** The columns and missing-content check assume the Kunos lobby endpoint returns per-server car IDs, track/layout IDs, player/slot counts, and password flags. Exact endpoint URLs, field names, and download-link availability must be confirmed from Content Manager's source (`gro-ove/actools`) before Phase 4 implementation.
2. **Race launch mechanism (Drive Again & Quick Drive — Section 3.2):** The 1-click Drive Again and ≤ 3-click Quick Drive flows assume Scrutineer writes race configuration files (`Documents/Assetto Corsa/cfg/*.ini`) and spawns the game binary directly on Windows and via Proton/Steam on Linux. Exact INI files, launch arguments, and Proton invocation behaviour must be confirmed in Phase 2 before locking the Drive UI.

