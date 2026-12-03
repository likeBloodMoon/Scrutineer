# Visual Design System — Scrutineer (`scrutineer-ui`)

Scrutineer's visual language is modelled on **motorsport timing screens and pit-wall software**: calm, high-contrast, precise, and legible at a glance from 1280×800 (Steam Deck) to 4K.

**Hard visual rules:**
- Neutral greys + **one** accent colour (Signal Blue), used exclusively for primary actions, active selection, and focus rings.
- Separate status colours (`success`, `warning`, `error`) used **only** for status — never for decoration. **Status is never shown by colour alone**; every status indicator pairs colour with an explicit text label and/or distinct icon.
- **No** carbon-fibre textures, **no** glow effects, **no** racing stripes, **no** Kunos/Assetto Corsa/car-manufacturer logos in UI chrome.
- Every text/background pair meets **WCAG 2.2 AA (≥ 4.50:1)** and interactive control outlines + focus rings meet **WCAG 2.2 AA non-text contrast (≥ 3.00:1)** in both themes, enforced automatically by unit tests in `crates/scrutineer-ui/src/theme.rs`.
- **On `accent_subtle` backgrounds, always use `text_primary` or `text_secondary` — never `text_muted`** (`text_muted` on dark `accent_subtle` is `4.28:1`, below AA).

---

## 1. Colour Tokens & Verified WCAG 2.2 AA Contrast Ratios

### Dark Theme (Default)

| Token | Hex | Role |
| --- | --- | --- |
| `bg_canvas` | `#111317` | Main application canvas |
| `bg_surface` | `#171A20` | Sidebar, cards, docked panels |
| `bg_elevated` | `#1F242D` | Inputs, hover surfaces, chips, popovers |
| `border_subtle` | `#282E3A` | Decorative dividers, inactive card outlines only |
| `border_strong` | `#3B4354` | Decorative section separators only |
| `border_control` | `#6B7689` | Interactive input, checkbox, and toggle outlines (≥ 3:1) |
| `text_primary` | `#F1F3F7` | Headings, primary labels, active data |
| `text_secondary` | `#A6B0C2` | Subtitles, specs, secondary copy (use on `accent_subtle`) |
| `text_muted` | `#828DA1` | Metadata captions, hints (never on `accent_subtle`) |
| `accent_fill` | `#2563EB` | Primary button fill |
| `accent_fill_hover` | `#1D4ED8` | Primary button hover fill |
| `accent_text` | `#60A5FA` | Links, selected label |
| `accent_subtle` | `#1B2A46` | Selected row / sidebar active tint |
| `focus_ring` | `#60A5FA` | 2 px keyboard/gamepad focus ring (`accent_text` in Dark) |
| `text_on_accent` | `#FFFFFF` | Text on `accent_fill` / `accent_fill_hover` |
| `status_success` | `#34D399` | Ready / valid / installed status |
| `status_warning` | `#FBBF24` | Partial metadata / build mismatch / conflict |
| `status_error` | `#F87171` | Hard error / destructive confirmation |

#### Dark Theme Contrast Matrix (computed per WCAG 2.2 relative luminance)

| Foreground / Background | Ratio | WCAG 2.2 AA (≥ 4.50:1) |
| --- | --- | --- |
| `text_primary` on `bg_canvas` / `bg_surface` / `bg_elevated` | `16.74:1` / `15.69:1` / `14.02:1` | Pass |
| `text_primary` on `accent_subtle` | `12.89:1` | Pass |
| `text_secondary` on `bg_canvas` / `bg_surface` / `bg_elevated` / `accent_subtle` | `8.51:1` / `7.98:1` / `7.13:1` / `6.55:1` | Pass |
| `text_muted` on `bg_canvas` / `bg_surface` / `bg_elevated` | `5.56:1` / `5.21:1` / `4.65:1` | Pass *(not used on `accent_subtle`, `4.28:1`)* |
| `text_on_accent` on `accent_fill` / `accent_fill_hover` | `5.17:1` / `6.70:1` | Pass |
| `accent_text` on `bg_canvas` / `bg_surface` / `bg_elevated` | `7.31:1` / `6.85:1` / `6.13:1` | Pass |
| `status_success` on `bg_surface` / `bg_elevated` | `9.06:1` / `8.10:1` | Pass |
| `status_warning` on `bg_surface` / `bg_elevated` | `10.44:1` / `9.33:1` | Pass |
| `status_error` on `bg_surface` / `bg_elevated` | `6.30:1` / `5.63:1` | Pass |
| `border_control` on `bg_canvas` / `bg_surface` / `bg_elevated` *(non-text ≥ 3:1)* | `4.05:1` / `3.80:1` / `3.39:1` | Pass |
| `focus_ring` on `bg_canvas` / `bg_surface` / `bg_elevated` *(non-text ≥ 3:1)* | `7.31:1` / `6.85:1` / `6.13:1` | Pass |

---

### Light Theme

| Token | Hex | Role |
| --- | --- | --- |
| `bg_canvas` | `#F4F6F9` | Main application canvas |
| `bg_surface` | `#FFFFFF` | Sidebar, cards, docked panels |
| `bg_elevated` | `#E9EDF3` | Inputs, hover surfaces, chips, popovers |
| `border_subtle` | `#D8DEE8` | Decorative dividers, inactive card outlines only |
| `border_strong` | `#9AA5B8` | Decorative section separators only |
| `border_control` | `#738095` | Interactive input, checkbox, and toggle outlines (≥ 3:1) |
| `text_primary` | `#111827` | Headings, primary labels, active data |
| `text_secondary` | `#3E4859` | Subtitles, specs, secondary copy (use on `accent_subtle`) |
| `text_muted` | `#556075` | Metadata captions, hints (never on `accent_subtle` by rule) |
| `accent_fill` | `#1D4ED8` | Primary button fill |
| `accent_fill_hover` | `#1E40AF` | Primary button hover fill |
| `accent_text` | `#1D4ED8` | Links, selected label |
| `accent_subtle` | `#DBEAFE` | Selected row / sidebar active tint |
| `focus_ring` | `#1D4ED8` | 2 px keyboard/gamepad focus ring (`accent_fill` in Light) |
| `text_on_accent` | `#FFFFFF` | Text on `accent_fill` / `accent_fill_hover` |
| `status_success` | `#047857` | Ready / valid / installed status |
| `status_warning` | `#9A4D00` | Partial metadata / build mismatch / conflict |
| `status_error` | `#B91C1C` | Hard error / destructive confirmation |

#### Light Theme Contrast Matrix (computed per WCAG 2.2 relative luminance)

| Foreground / Background | Ratio | WCAG 2.2 AA (≥ 4.50:1) |
| --- | --- | --- |
| `text_primary` on `bg_canvas` / `bg_surface` / `bg_elevated` | `16.39:1` / `17.74:1` / `15.10:1` | Pass |
| `text_primary` on `accent_subtle` | `14.54:1` | Pass |
| `text_secondary` on `bg_canvas` / `bg_surface` / `bg_elevated` / `accent_subtle` | `8.52:1` / `9.23:1` / `7.85:1` / `7.56:1` | Pass |
| `text_muted` on `bg_canvas` / `bg_surface` / `bg_elevated` | `5.85:1` / `6.33:1` / `5.39:1` | Pass *(not used on `accent_subtle` by rule, `5.19:1`)* |
| `text_on_accent` on `accent_fill` / `accent_fill_hover` | `6.70:1` / `8.72:1` | Pass |
| `accent_text` on `bg_canvas` / `bg_surface` / `bg_elevated` | `6.19:1` / `6.70:1` / `5.70:1` | Pass |
| `status_success` on `bg_surface` / `bg_elevated` | `5.48:1` / `4.67:1` | Pass |
| `status_warning` on `bg_surface` / `bg_elevated` | `6.11:1` / `5.20:1` | Pass |
| `status_error` on `bg_surface` / `bg_elevated` | `6.47:1` / `5.51:1` | Pass |
| `border_control` on `bg_canvas` / `bg_surface` / `bg_elevated` *(non-text ≥ 3:1)* | `3.69:1` / `4.00:1` / `3.40:1` | Pass |
| `focus_ring` on `bg_canvas` / `bg_surface` / `bg_elevated` *(non-text ≥ 3:1)* | `6.19:1` / `6.70:1` / `5.70:1` | Pass |

---

## 2. Typography

- **Font family:** **Inter** (SIL Open Font License 1.1), bundled directly in `scrutineer-ui` so rendering is identical across Windows, Linux, and Steam Deck, with full **Latin Extended** coverage for:
  - Hungarian: `ő`, `ű`, `Ő`, `Ű`
  - Serbian (Latin): `č`, `ć`, `đ`, `š`, `ž`
  - German: `ä`, `ö`, `ü`, `ß`
- **Tabular numerals:** Monospace / tabular figures (`TypeScale::mono_caption()` and tabular metrics) for pings (`ms`), frame times, lap counts, BHP, weight, and player slots (`12/24`) so numbers align vertically and never jitter when updating.
- **Type scale (5 sizes max):** `11 px` is strictly for non-essential labels (captions, hints, debug HUD); **body text is `13 px` minimum**.

| Token | Size | Usage |
| --- | --- | --- |
| `TypeScale::CAPTION` | `11 px` | Non-essential labels only (hints, shortcut caps, debug HUD) |
| `TypeScale::BODY` | `13 px` | Minimum body text size: UI labels, buttons, inputs, list subtitles, descriptions |
| `TypeScale::SUBHEAD` | `15 px` | Card titles, section headers, sidebar items |
| `TypeScale::TITLE` | `18 px` | Detail panel title, screen sub-headers |
| `TypeScale::DISPLAY` | `24 px` | First-run heading, Drive Again hero title |

---

## 3. Spacing, Shape & Elevation

- **4 px base grid (`Spacing`):** `XS = 4`, `SM = 8`, `MD = 12`, `LG = 16`, `XL = 24`, `XXL = 32`.
- **Consistent padding:** Cards use `12 px` inner padding; panels and sidebars use `16 px` inner padding.
- **Corner radii (`Radius`):** `SM = 4 px` (badges, chips), `MD = 6 px` (buttons, inputs, sidebar items), `LG = 8 px` (cards, panels, overlays).
- **Depth without glow:** Hierarchy is communicated strictly through surface luminance (`bg_canvas` → `bg_surface` → `bg_elevated`) and 1 px hairline borders (`border_subtle` / `border_strong`). Focus uses a crisp 2 px `accent_text` ring.

---

## 4. Motion

- **Short and functional only (`Motion`):**
  - `fast = 120 ms` — hover states, focus rings, toggle switches.
  - `standard = 160 ms` — thumbnail fade-in over neutral placeholders, panel reveal, toast entry.
- **Reduce Motion:** `Motion::new(true)` collapses all durations to `0 ms`. Follows OS preference by default, overridable in Settings.
- **Zero input delay:** Clicking or pressing a key acts on frame 0; motion is purely visual interpolation.

---

## 5. Icons

- **Icon set:** **Lucide** (ISC license) — consistent 1.5 px stroke weight at `16 px` (buttons/inline) and `20 px` (sidebar/empty states).
- **No brand logos:** Car and track previews come strictly from the user's installed AC files; zero manufacturer, Kunos, or Assetto Corsa logos in UI chrome.

---

## 6. Component Inventory (for `scrutineer-ui` & Gallery)

Every component below will be implemented in `scrutineer-ui` and demonstrated in **Dark & Light**, **75%–200% scale**, **Empty / Loading / Error / Partial** states, and **German +30% length** in `cargo run -p scrutineer-ui --example gallery`:

1. `Button` (Primary accent, Secondary, Subtle, Destructive — default, hover, focused, disabled)
2. `TextInput` / `SearchBar` (with clear button and shortcut hint)
3. `FilterChip` & `Dropdown` (brand/class/country/sort)
4. `SidebarNavItem` (6 sections with tabular count badge and 2 px accent indicator)
5. `LibraryCard` (16:9 neutral placeholder + fade-in, zero layout shift, multi-select state, focus ring)
6. `StatusBadge` & `Callout` (Success, Warning, Error, Info — calm inline messages)
7. `Toast` (bottom-right non-blocking notification with `Undo` button)
8. `EmptyState` / `ErrorState` / `SkeletonCard` (honest states for every screen)
9. `StatusBar` & `DebugHud` (`F12` frame time, visible count, job queue, thumbnail memory)
