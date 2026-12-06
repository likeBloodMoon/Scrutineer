use egui::{Color32, CornerRadius, FontId, Stroke, Visuals};

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
}

impl ThemeMode {
    /// Stable code used when persisting the theme.
    pub fn code(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "dark" => Some(Self::Dark),
            "light" => Some(Self::Light),
            _ => None,
        }
    }
}

/// 4 px base spacing grid.
pub struct Spacing;
impl Spacing {
    pub const XS: f32 = 4.0;
    pub const SM: f32 = 8.0;
    pub const MD: f32 = 12.0;
    pub const LG: f32 = 16.0;
    pub const XL: f32 = 24.0;
    pub const XXL: f32 = 32.0;
}

/// Consistent corner radii across cards, inputs, and panels.
pub struct Radius;
impl Radius {
    pub const SM: u8 = 4;
    pub const MD: u8 = 6;
    pub const LG: u8 = 8;
}

/// Five-step typographic scale.
/// 11 px (`CAPTION`) is strictly for non-essential labels; body text is 13 px minimum.
pub struct TypeScale;
impl TypeScale {
    pub const CAPTION: f32 = 11.0;
    pub const BODY: f32 = 13.0;
    pub const SUBHEAD: f32 = 15.0;
    pub const TITLE: f32 = 18.0;
    pub const DISPLAY: f32 = 24.0;

    pub fn caption() -> FontId {
        FontId::proportional(Self::CAPTION)
    }

    pub fn body() -> FontId {
        FontId::proportional(Self::BODY)
    }

    pub fn subhead() -> FontId {
        FontId::proportional(Self::SUBHEAD)
    }

    pub fn title() -> FontId {
        FontId::proportional(Self::TITLE)
    }

    pub fn display() -> FontId {
        FontId::proportional(Self::DISPLAY)
    }

    pub fn mono_caption() -> FontId {
        FontId::monospace(Self::CAPTION)
    }

    pub fn mono_body() -> FontId {
        FontId::monospace(Self::BODY)
    }
}

/// Functional motion durations (100–200 ms), collapsing to 0 s when reduce-motion is enabled.
#[derive(Copy, Clone, Debug)]
pub struct Motion {
    pub reduce_motion: bool,
}

impl Motion {
    pub const fn new(reduce_motion: bool) -> Self {
        Self { reduce_motion }
    }

    /// Hover / focus transitions (120 ms).
    pub const fn fast(self) -> f32 {
        if self.reduce_motion { 0.0 } else { 0.12 }
    }

    /// Panel / thumbnail fade-in transitions (160 ms).
    pub const fn standard(self) -> f32 {
        if self.reduce_motion { 0.0 } else { 0.16 }
    }
}

/// Semantic colour tokens for Scrutineer. Neutral greys, one accent colour
/// (primary actions, selection, focus), and separate status colours (never decorative).
///
/// Rules:
/// - `border_control` is used for interactive control outlines (inputs, checkboxes, toggles).
/// - `border_subtle` and `border_strong` are for decorative dividers and card edges only.
/// - On `accent_subtle` backgrounds, use `text_primary` or `text_secondary` (never `text_muted`).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Palette {
    pub bg_canvas: Color32,
    pub bg_surface: Color32,
    pub bg_elevated: Color32,
    pub border_subtle: Color32,
    pub border_strong: Color32,
    pub border_control: Color32,

    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,

    pub accent_fill: Color32,
    pub accent_fill_hover: Color32,
    pub accent_text: Color32,
    pub accent_subtle: Color32,
    pub focus_ring: Color32,
    pub text_on_accent: Color32,

    pub status_success: Color32,
    pub status_warning: Color32,
    pub status_error: Color32,
}

impl Palette {
    pub const DARK: Self = Self {
        bg_canvas: Color32::from_rgb(0x11, 0x13, 0x17),
        bg_surface: Color32::from_rgb(0x17, 0x1A, 0x20),
        bg_elevated: Color32::from_rgb(0x1F, 0x24, 0x2D),
        border_subtle: Color32::from_rgb(0x28, 0x2E, 0x3A),
        border_strong: Color32::from_rgb(0x3B, 0x43, 0x54),
        border_control: Color32::from_rgb(0x6B, 0x76, 0x89),

        text_primary: Color32::from_rgb(0xF1, 0xF3, 0xF7),
        text_secondary: Color32::from_rgb(0xA6, 0xB0, 0xC2),
        text_muted: Color32::from_rgb(0x82, 0x8D, 0xA1),

        accent_fill: Color32::from_rgb(0x25, 0x63, 0xEB),
        accent_fill_hover: Color32::from_rgb(0x1D, 0x4E, 0xD8),
        accent_text: Color32::from_rgb(0x60, 0xA5, 0xFA),
        accent_subtle: Color32::from_rgb(0x1B, 0x2A, 0x46),
        focus_ring: Color32::from_rgb(0x60, 0xA5, 0xFA),
        text_on_accent: Color32::from_rgb(0xFF, 0xFF, 0xFF),

        status_success: Color32::from_rgb(0x34, 0xD3, 0x99),
        status_warning: Color32::from_rgb(0xFB, 0xBF, 0x24),
        status_error: Color32::from_rgb(0xF8, 0x71, 0x71),
    };

    pub const LIGHT: Self = Self {
        bg_canvas: Color32::from_rgb(0xF4, 0xF6, 0xF9),
        bg_surface: Color32::from_rgb(0xFF, 0xFF, 0xFF),
        bg_elevated: Color32::from_rgb(0xE9, 0xED, 0xF3),
        border_subtle: Color32::from_rgb(0xD8, 0xDE, 0xE8),
        border_strong: Color32::from_rgb(0x9A, 0xA5, 0xB8),
        border_control: Color32::from_rgb(0x73, 0x80, 0x95),

        text_primary: Color32::from_rgb(0x11, 0x18, 0x27),
        text_secondary: Color32::from_rgb(0x3E, 0x48, 0x59),
        text_muted: Color32::from_rgb(0x55, 0x60, 0x75),

        accent_fill: Color32::from_rgb(0x1D, 0x4E, 0xD8),
        accent_fill_hover: Color32::from_rgb(0x1E, 0x40, 0xAF),
        accent_text: Color32::from_rgb(0x1D, 0x4E, 0xD8),
        accent_subtle: Color32::from_rgb(0xDB, 0xEA, 0xFE),
        focus_ring: Color32::from_rgb(0x1D, 0x4E, 0xD8),
        text_on_accent: Color32::from_rgb(0xFF, 0xFF, 0xFF),

        status_success: Color32::from_rgb(0x04, 0x78, 0x57),
        status_warning: Color32::from_rgb(0x9A, 0x4D, 0x00),
        status_error: Color32::from_rgb(0xB9, 0x1C, 0x1C),
    };

    pub const fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Dark => Self::DARK,
            ThemeMode::Light => Self::LIGHT,
        }
    }
}

pub fn apply_theme(ctx: &egui::Context, mode: ThemeMode) {
    let p = Palette::for_mode(mode);
    let mut visuals = match mode {
        ThemeMode::Dark => Visuals::dark(),
        ThemeMode::Light => Visuals::light(),
    };

    visuals.override_text_color = Some(p.text_primary);
    visuals.panel_fill = p.bg_canvas;
    visuals.window_fill = p.bg_surface;
    visuals.extreme_bg_color = p.bg_canvas;
    visuals.faint_bg_color = p.bg_elevated;
    visuals.window_stroke = Stroke::new(1.0, p.border_subtle);
    visuals.window_corner_radius = CornerRadius::same(Radius::LG);

    visuals.selection.bg_fill = p.accent_subtle;
    visuals.selection.stroke = Stroke::new(2.0, p.focus_ring);
    visuals.hyperlink_color = p.accent_text;

    visuals.widgets.noninteractive.bg_fill = p.bg_surface;
    visuals.widgets.noninteractive.weak_bg_fill = p.bg_surface;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border_subtle);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text_primary);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(Radius::MD);

    // Interactive controls (inputs, checkboxes, toggles, slider tracks) use bg_elevated so
    // they stand out crisply inside bg_surface cards.
    visuals.widgets.inactive.bg_fill = p.bg_elevated;
    visuals.widgets.inactive.weak_bg_fill = p.bg_elevated;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, p.border_control);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text_primary);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(Radius::MD);
    visuals.slider_trailing_fill = true;

    visuals.widgets.hovered.bg_fill = p.bg_elevated;
    visuals.widgets.hovered.weak_bg_fill = p.bg_elevated;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.5, p.focus_ring);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, p.text_primary);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(Radius::MD);

    visuals.widgets.active.bg_fill = p.accent_fill;
    visuals.widgets.active.weak_bg_fill = p.accent_fill;
    visuals.widgets.active.bg_stroke = Stroke::new(1.5, p.focus_ring);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, p.text_on_accent);
    visuals.widgets.active.corner_radius = CornerRadius::same(Radius::MD);

    ctx.set_visuals(visuals);

    ctx.style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(Spacing::SM, Spacing::SM);
        s.spacing.button_padding = egui::vec2(Spacing::MD, 6.0);
        s.spacing.interact_size.y = 28.0;
        s.spacing.slider_width = 200.0;
        s.spacing.slider_rail_height = 6.0;
    });
}

/// WCAG 2.2 relative luminance for an sRGB `Color32`.
pub fn relative_luminance(c: Color32) -> f64 {
    fn channel(v: u8) -> f64 {
        let s = f64::from(v) / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
}

/// WCAG 2.2 contrast ratio between two opaque colours (range 1.0..=21.0).
pub fn contrast_ratio(fg: Color32, bg: Color32) -> f64 {
    let l1 = relative_luminance(fg);
    let l2 = relative_luminance(bg);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_aa_palette(name: &str, p: Palette) {
        // Text contrast >= 4.5:1 (WCAG 2.2 AA)
        let text_pairs: [(&str, Color32, Color32); 22] = [
            ("text_primary / bg_canvas", p.text_primary, p.bg_canvas),
            ("text_primary / bg_surface", p.text_primary, p.bg_surface),
            ("text_primary / bg_elevated", p.text_primary, p.bg_elevated),
            (
                "text_primary / accent_subtle",
                p.text_primary,
                p.accent_subtle,
            ),
            ("text_secondary / bg_canvas", p.text_secondary, p.bg_canvas),
            (
                "text_secondary / bg_surface",
                p.text_secondary,
                p.bg_surface,
            ),
            (
                "text_secondary / bg_elevated",
                p.text_secondary,
                p.bg_elevated,
            ),
            (
                "text_secondary / accent_subtle",
                p.text_secondary,
                p.accent_subtle,
            ),
            ("text_muted / bg_canvas", p.text_muted, p.bg_canvas),
            ("text_muted / bg_surface", p.text_muted, p.bg_surface),
            ("text_muted / bg_elevated", p.text_muted, p.bg_elevated),
            (
                "text_on_accent / accent_fill",
                p.text_on_accent,
                p.accent_fill,
            ),
            (
                "text_on_accent / accent_fill_hover",
                p.text_on_accent,
                p.accent_fill_hover,
            ),
            ("accent_text / bg_canvas", p.accent_text, p.bg_canvas),
            ("accent_text / bg_surface", p.accent_text, p.bg_surface),
            ("accent_text / bg_elevated", p.accent_text, p.bg_elevated),
            (
                "status_success / bg_surface",
                p.status_success,
                p.bg_surface,
            ),
            (
                "status_success / bg_elevated",
                p.status_success,
                p.bg_elevated,
            ),
            (
                "status_warning / bg_surface",
                p.status_warning,
                p.bg_surface,
            ),
            (
                "status_warning / bg_elevated",
                p.status_warning,
                p.bg_elevated,
            ),
            ("status_error / bg_surface", p.status_error, p.bg_surface),
            ("status_error / bg_elevated", p.status_error, p.bg_elevated),
        ];

        for (label, fg, bg) in text_pairs {
            let ratio = contrast_ratio(fg, bg);
            assert!(
                ratio >= 4.5,
                "{name} failed WCAG 2.2 AA text ({label}): {ratio:.2}:1 < 4.50:1"
            );
        }

        // Documented rule: text_muted on accent_subtle is below 4.5:1 in dark mode,
        // which is why text_secondary must be used on accent_subtle instead.
        let muted_on_accent_subtle = contrast_ratio(p.text_muted, p.accent_subtle);
        assert!(
            muted_on_accent_subtle < 4.5 || name == "Light",
            "{name} unexpected text_muted/accent_subtle ratio: {muted_on_accent_subtle:.2}:1"
        );

        // Non-text UI component contrast >= 3.0:1 (WCAG 2.2 AA 1.4.11)
        let non_text_pairs: [(&str, Color32, Color32); 6] = [
            ("border_control / bg_canvas", p.border_control, p.bg_canvas),
            (
                "border_control / bg_surface",
                p.border_control,
                p.bg_surface,
            ),
            (
                "border_control / bg_elevated",
                p.border_control,
                p.bg_elevated,
            ),
            ("focus_ring / bg_canvas", p.focus_ring, p.bg_canvas),
            ("focus_ring / bg_surface", p.focus_ring, p.bg_surface),
            ("focus_ring / bg_elevated", p.focus_ring, p.bg_elevated),
        ];

        for (label, fg, bg) in non_text_pairs {
            let ratio = contrast_ratio(fg, bg);
            assert!(
                ratio >= 3.0,
                "{name} failed WCAG 2.2 AA non-text ({label}): {ratio:.2}:1 < 3.00:1"
            );
        }
    }

    #[test]
    fn dark_and_light_palettes_meet_wcag_aa() {
        assert_aa_palette("Dark", Palette::DARK);
        assert_aa_palette("Light", Palette::LIGHT);
    }
}
