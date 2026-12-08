use egui::{
    Align, Align2, Color32, CornerRadius, FontId, Id, Layout, Margin, Pos2, Rect, Response,
    RichText, Sense, Stroke, StrokeKind, Ui, Vec2,
};

use crate::fonts::semibold_family;
use crate::icons::{NavIcon, paint_nav_icon};
use crate::motion::{self, SpringConfig};
use crate::theme::{Motion, Palette, Radius, Spacing, TypeScale};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ButtonVariant {
    Primary,
    Secondary,
    Subtle,
    Destructive,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum StatusKind {
    Success,
    Warning,
    Error,
    Info,
}

impl StatusKind {
    pub fn symbol(self) -> &'static str {
        match self {
            Self::Success => "✓",
            Self::Warning => "!",
            Self::Error => "×",
            Self::Info => "i",
        }
    }

    pub fn color(self, p: &Palette) -> Color32 {
        match self {
            Self::Success => p.status_success,
            Self::Warning => p.status_warning,
            Self::Error => p.status_error,
            Self::Info => p.accent_text,
        }
    }
}

/// Draw a 2 px WCAG non-text focus ring outside `rect`.
pub fn paint_focus_ring(ui: &Ui, p: &Palette, rect: Rect, rounding: CornerRadius) {
    ui.painter().rect_stroke(
        rect.expand(2.0),
        rounding,
        Stroke::new(2.0, p.focus_ring),
        StrokeKind::Outside,
    );
}

pub fn button(
    ui: &mut Ui,
    p: &Palette,
    variant: ButtonVariant,
    label: &str,
    enabled: bool,
    force_focus_ring: bool,
) -> Response {
    let (fill, text_color, stroke) = match variant {
        ButtonVariant::Primary => (p.accent_fill, p.text_on_accent, Stroke::NONE),
        ButtonVariant::Secondary => (
            p.bg_surface,
            p.text_primary,
            Stroke::new(1.0, p.border_control),
        ),
        ButtonVariant::Subtle => (Color32::TRANSPARENT, p.text_secondary, Stroke::NONE),
        ButtonVariant::Destructive => (
            p.bg_surface,
            p.status_error,
            Stroke::new(1.0, p.status_error),
        ),
    };

    let text = RichText::new(label)
        .font(FontId::new(TypeScale::BODY, semibold_family()))
        .color(if enabled { text_color } else { p.text_muted });

    let btn = egui::Button::new(text)
        .fill(if enabled { fill } else { p.bg_elevated })
        .stroke(if enabled {
            stroke
        } else {
            Stroke::new(1.0, p.border_subtle)
        })
        .corner_radius(CornerRadius::same(Radius::MD))
        .min_size(Vec2::new(0.0, 32.0));

    let resp = ui.add_enabled(enabled, btn);
    if force_focus_ring || resp.has_focus() {
        paint_focus_ring(ui, p, resp.rect, CornerRadius::same(Radius::MD));
    }
    resp
}

pub fn search_bar(
    ui: &mut Ui,
    p: &Palette,
    id: Id,
    query: &mut String,
    placeholder: &str,
    width: f32,
) -> bool {
    let mut changed = false;
    let resp = ui.add(
        egui::TextEdit::singleline(query)
            .id(id)
            .desired_width(width)
            .margin(Margin {
                left: 10,
                right: 28,
                top: 6,
                bottom: 6,
            })
            .font(TypeScale::body())
            .hint_text(RichText::new(placeholder).color(p.text_muted)),
    );
    if resp.has_focus() {
        paint_focus_ring(ui, p, resp.rect, CornerRadius::same(Radius::MD));
    }
    changed |= resp.changed();

    // Overlay the clear `×` button inside the reserved right padding so toggling it never shifts layout.
    if !query.is_empty() {
        let clear_rect = Rect::from_center_size(
            Pos2::new(resp.rect.right() - 14.0, resp.rect.center().y),
            Vec2::new(22.0, (resp.rect.height() - 4.0).max(18.0)),
        );
        let clear_resp = ui.interact(clear_rect, id.with("clear"), Sense::click());
        let color = if clear_resp.hovered() {
            p.text_primary
        } else {
            p.text_muted
        };
        if clear_resp.hovered() {
            ui.painter()
                .rect_filled(clear_rect, CornerRadius::same(Radius::SM), p.bg_elevated);
        }
        ui.painter().text(
            clear_rect.center(),
            Align2::CENTER_CENTER,
            "×",
            FontId::new(TypeScale::BODY, semibold_family()),
            color,
        );
        if clear_resp.clicked() {
            query.clear();
            changed = true;
        }
    }
    changed
}

pub fn filter_chip(ui: &mut Ui, p: &Palette, label: &str, active: bool) -> Response {
    let fill = if active {
        p.accent_subtle
    } else {
        p.bg_surface
    };
    let text_color = if active {
        p.text_primary
    } else {
        p.text_secondary
    };
    let stroke = if active {
        Stroke::new(1.0, p.focus_ring)
    } else {
        Stroke::new(1.0, p.border_control)
    };

    let resp = ui.add(
        egui::Button::new(
            RichText::new(label)
                .font(TypeScale::body())
                .color(text_color),
        )
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(Radius::SM))
        .min_size(Vec2::new(0.0, 28.0)),
    );
    if resp.has_focus() {
        paint_focus_ring(ui, p, resp.rect, CornerRadius::same(Radius::SM));
    }
    resp
}

pub fn sidebar_nav_item(
    ui: &mut Ui,
    p: &Palette,
    motion: Motion,
    label: &str,
    count: Option<usize>,
    active: bool,
) -> Response {
    sidebar_nav_item_with(ui, p, motion, label, None, count, active, true)
}

/// [`sidebar_nav_item`]; with `paint_indicator = false` the caller draws the active
/// background and bar itself (e.g. one indicator that glides between items).
#[allow(clippy::too_many_arguments)]
pub fn sidebar_nav_item_with(
    ui: &mut Ui,
    p: &Palette,
    motion: Motion,
    label: &str,
    icon: Option<NavIcon>,
    count: Option<usize>,
    active: bool,
    paint_indicator: bool,
) -> Response {
    let size = Vec2::new(ui.available_width(), 34.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());

    let hover_t = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("h"), resp.hovered(), motion.fast());
    let bg = if active && paint_indicator {
        p.accent_subtle
    } else if active {
        Color32::TRANSPARENT
    } else if hover_t > 0.01 {
        p.bg_elevated.gamma_multiply(hover_t)
    } else {
        Color32::TRANSPARENT
    };

    ui.painter()
        .rect_filled(rect, CornerRadius::same(Radius::MD), bg);

    if active && paint_indicator {
        let bar = Rect::from_min_size(
            Pos2::new(rect.left(), rect.top() + 6.0),
            Vec2::new(3.0, rect.height() - 12.0),
        );
        ui.painter()
            .rect_filled(bar, CornerRadius::same(2), p.focus_ring);
    }

    let label_color = if active {
        p.text_primary
    } else {
        p.text_secondary
    };
    let text_left = if let Some(ic) = icon {
        let icon_color = if active { p.accent_text } else { p.text_muted };
        paint_nav_icon(
            ui.painter(),
            ic,
            Pos2::new(rect.left() + Spacing::MD + 7.0, rect.center().y),
            icon_color,
        );
        rect.left() + Spacing::MD + 24.0
    } else {
        rect.left() + Spacing::MD
    };
    ui.painter().text(
        Pos2::new(text_left, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::new(TypeScale::BODY, semibold_family()),
        label_color,
    );

    if let Some(n) = count {
        // Rule: on accent_subtle backgrounds, use text_secondary instead of text_muted.
        let count_color = if active {
            p.text_secondary
        } else {
            p.text_muted
        };
        ui.painter().text(
            Pos2::new(rect.right() - Spacing::SM, rect.center().y),
            Align2::RIGHT_CENTER,
            n.to_string(),
            TypeScale::mono_caption(),
            count_color,
        );
    }

    if resp.has_focus() {
        paint_focus_ring(ui, p, rect, CornerRadius::same(Radius::MD));
    }
    resp
}

/// Status badge always pairing symbol + text label (never colour alone).
pub fn status_badge(ui: &mut Ui, p: &Palette, kind: StatusKind, label: &str) {
    let color = kind.color(p);
    egui::Frame::NONE
        .fill(p.bg_elevated)
        .stroke(Stroke::new(1.0, color))
        .corner_radius(CornerRadius::same(Radius::SM))
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(
                RichText::new(format!("{}  {label}", kind.symbol()))
                    .font(FontId::new(TypeScale::BODY, semibold_family()))
                    .color(color),
            );
        });
}

/// Calm inline callout for partial metadata warnings, scope notices, or errors.
pub fn callout(ui: &mut Ui, p: &Palette, kind: StatusKind, title: &str, body: &str) {
    let color = kind.color(p);
    egui::Frame::NONE
        .fill(p.bg_surface)
        .stroke(Stroke::new(1.0, p.border_subtle))
        .corner_radius(CornerRadius::same(Radius::LG))
        .inner_margin(Margin::same(Spacing::MD as i8))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(kind.symbol())
                        .font(FontId::new(TypeScale::SUBHEAD, semibold_family()))
                        .color(color),
                );
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(title)
                            .font(FontId::new(TypeScale::BODY, semibold_family()))
                            .color(color),
                    );
                    ui.label(
                        RichText::new(body)
                            .font(TypeScale::body())
                            .color(p.text_secondary),
                    );
                });
            });
        });
}

/// Non-blocking Undo toast card. Returns `true` if Undo was clicked.
pub fn toast_card(ui: &mut Ui, p: &Palette, message: &str, undo_label: &str) -> bool {
    let mut undone = false;
    egui::Frame::NONE
        .fill(p.bg_elevated)
        .stroke(Stroke::new(1.0, p.border_strong))
        .corner_radius(CornerRadius::same(Radius::LG))
        .inner_margin(Margin::symmetric(Spacing::MD as i8, Spacing::SM as i8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(message)
                        .font(TypeScale::body())
                        .color(p.text_primary),
                );
                ui.add_space(Spacing::SM);
                if button(ui, p, ButtonVariant::Primary, undo_label, true, false).clicked() {
                    undone = true;
                }
            });
        });
    undone
}

pub fn empty_state(
    ui: &mut Ui,
    p: &Palette,
    title: &str,
    body: &str,
    action_label: Option<&str>,
) -> bool {
    let mut clicked = false;
    egui::Frame::NONE
        .fill(p.bg_surface)
        .stroke(Stroke::new(1.0, p.border_subtle))
        .corner_radius(CornerRadius::same(Radius::LG))
        .inner_margin(Margin::same(Spacing::XL as i8))
        .show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new(title)
                        .font(FontId::new(TypeScale::SUBHEAD, semibold_family()))
                        .color(p.text_primary),
                );
                ui.add_space(Spacing::XS);
                ui.label(
                    RichText::new(body)
                        .font(TypeScale::body())
                        .color(p.text_secondary),
                );
                if let Some(cta) = action_label {
                    ui.add_space(Spacing::MD);
                    clicked = button(ui, p, ButtonVariant::Secondary, cta, true, false).clicked();
                }
            });
        });
    clicked
}

pub fn error_state(ui: &mut Ui, p: &Palette, title: &str, body: &str, retry_label: &str) -> bool {
    let mut clicked = false;
    egui::Frame::NONE
        .fill(p.bg_surface)
        .stroke(Stroke::new(1.0, p.status_error))
        .corner_radius(CornerRadius::same(Radius::LG))
        .inner_margin(Margin::same(Spacing::LG as i8))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(format!("×  {title}"))
                        .font(FontId::new(TypeScale::SUBHEAD, semibold_family()))
                        .color(p.status_error),
                );
                ui.add_space(Spacing::XS);
                ui.label(
                    RichText::new(body)
                        .font(TypeScale::body())
                        .color(p.text_secondary),
                );
                ui.add_space(Spacing::MD);
                clicked =
                    button(ui, p, ButtonVariant::Secondary, retry_label, true, false).clicked();
            });
        });
    clicked
}

/// Virtualized 16:9 library card with neutral placeholder (zero layout shift) and optional fade-in.
#[allow(clippy::too_many_arguments)]
pub fn library_card(
    ui: &mut Ui,
    p: &Palette,
    motion: Motion,
    card_id: Id,
    title: &str,
    subtitle: &str,
    placeholder_tint: Option<Color32>,
    selected: bool,
    multi_selected: bool,
    force_focus_ring: bool,
    size: Vec2,
    img_h: f32,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let bg = if selected || multi_selected {
        p.accent_subtle
    } else if resp.hovered() {
        p.bg_elevated
    } else {
        p.bg_surface
    };
    let border = if selected || multi_selected {
        Stroke::new(1.5, p.focus_ring)
    } else {
        Stroke::new(1.0, p.border_subtle)
    };

    ui.painter()
        .rect_filled(rect, CornerRadius::same(Radius::LG), bg);

    // Fixed 16:9 placeholder area (zero layout shift).
    let img_rect = Rect::from_min_size(rect.min, Vec2::new(size.x, img_h));
    let img_rounding = CornerRadius {
        nw: Radius::LG,
        ne: Radius::LG,
        sw: 0,
        se: 0,
    };
    ui.painter()
        .rect_filled(img_rect, img_rounding, p.bg_elevated);

    if let Some(tint) = placeholder_tint {
        let alpha = ui
            .ctx()
            .animate_bool_with_time(card_id.with("fade"), true, motion.standard());
        let faded =
            Color32::from_rgba_unmultiplied(tint.r(), tint.g(), tint.b(), (alpha * 255.0) as u8);
        ui.painter().rect_filled(img_rect, img_rounding, faded);
    }

    if multi_selected {
        let badge = Rect::from_min_size(
            Pos2::new(img_rect.right() - 28.0, img_rect.top() + 8.0),
            Vec2::new(20.0, 20.0),
        );
        ui.painter()
            .rect_filled(badge, CornerRadius::same(Radius::SM), p.accent_fill);
        ui.painter().text(
            badge.center(),
            Align2::CENTER_CENTER,
            "✓",
            TypeScale::caption(),
            p.text_on_accent,
        );
    }

    // Rule: always use text_secondary (never text_muted) so accent_subtle stays >= 4.5:1.
    let sub_color = p.text_secondary;
    let text_x = rect.left() + Spacing::MD;
    ui.painter().text(
        Pos2::new(text_x, img_rect.bottom() + 10.0),
        Align2::LEFT_TOP,
        truncate_chars(title, 28),
        FontId::new(TypeScale::SUBHEAD, semibold_family()),
        p.text_primary,
    );
    ui.painter().text(
        Pos2::new(text_x, img_rect.bottom() + 31.0),
        Align2::LEFT_TOP,
        truncate_chars(subtitle, 34),
        TypeScale::body(),
        sub_color,
    );

    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(Radius::LG),
        border,
        StrokeKind::Inside,
    );
    if force_focus_ring || resp.has_focus() {
        paint_focus_ring(ui, p, rect, CornerRadius::same(Radius::LG));
    }
    resp
}

pub fn skeleton_card(ui: &mut Ui, p: &Palette, size: Vec2, img_h: f32) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect(
        rect,
        CornerRadius::same(Radius::LG),
        p.bg_surface,
        Stroke::new(1.0, p.border_subtle),
        StrokeKind::Inside,
    );
    let img_rect = Rect::from_min_size(rect.min, Vec2::new(size.x, img_h));
    ui.painter().rect_filled(
        img_rect,
        CornerRadius {
            nw: Radius::LG,
            ne: Radius::LG,
            sw: 0,
            se: 0,
        },
        p.bg_elevated,
    );
    let bar1 = Rect::from_min_size(
        Pos2::new(rect.left() + Spacing::MD, img_rect.bottom() + 12.0),
        Vec2::new((size.x - 24.0) * 0.68, 12.0),
    );
    let bar2 = Rect::from_min_size(
        Pos2::new(rect.left() + Spacing::MD, img_rect.bottom() + 32.0),
        Vec2::new((size.x - 24.0) * 0.45, 10.0),
    );
    ui.painter()
        .rect_filled(bar1, CornerRadius::same(Radius::SM), p.bg_elevated);
    ui.painter()
        .rect_filled(bar2, CornerRadius::same(Radius::SM), p.bg_elevated);
}

pub fn status_bar(
    ui: &mut Ui,
    p: &Palette,
    job_text: &str,
    progress: Option<f32>,
    game_version: &str,
    platform: &str,
) {
    let _ = status_bar_with_update(ui, p, job_text, progress, game_version, platform, None);
}

/// Bottom status bar with an optional clickable `"Update vX.Y.Z ↗"` action. Returns `true` if clicked.
pub fn status_bar_with_update(
    ui: &mut Ui,
    p: &Palette,
    job_text: &str,
    progress: Option<f32>,
    game_version: &str,
    platform: &str,
    update_version: Option<&str>,
) -> bool {
    let mut update_clicked = false;
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(job_text)
                .font(TypeScale::mono_caption())
                .color(p.text_secondary),
        );
        if let Some(frac) = progress {
            ui.add(
                egui::ProgressBar::new(frac.clamp(0.0, 1.0))
                    .desired_width(110.0)
                    .desired_height(6.0),
            );
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(platform)
                    .font(TypeScale::mono_caption())
                    .color(p.text_muted),
            );
            ui.label(RichText::new("·").color(p.text_muted));
            ui.label(
                RichText::new(game_version)
                    .font(TypeScale::mono_caption())
                    .color(p.text_secondary),
            );
            if let Some(ver) = update_version {
                ui.label(RichText::new("·").color(p.text_muted));
                let link = ui.add(
                    egui::Button::new(
                        RichText::new(format!("Update v{ver} ↗"))
                            .font(TypeScale::mono_caption())
                            .color(p.accent_text),
                    )
                    .frame(false),
                );
                if link.clicked() {
                    update_clicked = true;
                }
            }
        });
    });
    update_clicked
}

pub fn debug_hud(
    ctx: &egui::Context,
    p: &Palette,
    frame_ms: f32,
    visible_items: usize,
    total_items: usize,
    job_queue: usize,
    thumb_mb: f32,
) {
    egui::Area::new(Id::new("debug_hud_f12"))
        .anchor(Align2::RIGHT_TOP, Vec2::new(-12.0, 12.0))
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(p.bg_elevated)
                .stroke(Stroke::new(1.0, p.border_strong))
                .corner_radius(CornerRadius::same(Radius::MD))
                .inner_margin(Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    let fps = if frame_ms > 0.01 {
                        1000.0 / frame_ms
                    } else {
                        0.0
                    };
                    ui.label(
                        RichText::new(format!(
                            "F12 DEBUG · {frame_ms:.2} ms ({fps:.0} fps) · visible {visible_items}/{total_items} · jobs {job_queue} · thumbs {thumb_mb:.1} MB · UI I/O 0"
                        ))
                        .font(TypeScale::mono_caption())
                        .color(p.text_primary),
                    );
                });
        });
}

/// Segmented tab bar: a recessed pill track with a spring-gliding elevated active segment
/// and a subtle 1px top specular highlight for crisp Apple/Linear-grade surface depth.
pub fn segmented_tabs<T: Copy + PartialEq>(
    ui: &mut Ui,
    p: &Palette,
    options: &[(T, &str)],
    active: &mut T,
) -> bool {
    let mut changed = false;
    let tab_id = ui
        .id()
        .with("seg_tabs")
        .with(options.len())
        .with(options.first().map(|(_, l)| *l).unwrap_or(""));
    egui::Frame::NONE
        .fill(p.bg_canvas)
        .stroke(Stroke::new(1.0, p.border_subtle))
        .corner_radius(CornerRadius::same(Radius::MD))
        .inner_margin(Margin::same(3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let origin = ui.cursor().min;
                let pill_fill = ui.painter().add(egui::Shape::Noop);
                let pill_stroke = ui.painter().add(egui::Shape::Noop);
                let pill_rim = ui.painter().add(egui::Shape::Noop);
                let mut active_rect = None;

                let avail_w = ui.available_width();
                let mut galleys = Vec::with_capacity(options.len());
                let mut text_total = 0.0_f32;
                for &(val, label) in options {
                    let is_active = *active == val;
                    let font = if is_active {
                        FontId::new(TypeScale::BODY, semibold_family())
                    } else {
                        TypeScale::body()
                    };
                    let galley = ui.painter().layout_no_wrap(
                        label.to_string(),
                        font,
                        if is_active {
                            p.text_primary
                        } else {
                            p.text_secondary
                        },
                    );
                    text_total += galley.size().x;
                    galleys.push((val, is_active, galley));
                }
                let gaps = 2.0 * options.len().saturating_sub(1) as f32;
                let natural_w = text_total + gaps + (options.len() as f32) * 24.0;
                let pad_x = if natural_w > avail_w && !options.is_empty() {
                    ((avail_w - text_total - gaps) / (options.len() as f32 * 2.0)).clamp(5.0, 12.0)
                } else {
                    12.0
                };

                for (val, is_active, galley) in galleys {
                    let size = Vec2::new(galley.size().x + pad_x * 2.0, 26.0);
                    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
                    if is_active {
                        active_rect = Some(rect);
                    } else if resp.hovered() {
                        ui.painter().rect_filled(
                            rect,
                            CornerRadius::same(Radius::SM),
                            p.bg_surface,
                        );
                    }
                    let text_pos = Pos2::new(
                        rect.center().x - galley.size().x * 0.5,
                        rect.center().y - galley.size().y * 0.5,
                    );
                    ui.painter().galley(text_pos, galley, p.text_primary);
                    if resp.has_focus() {
                        paint_focus_ring(ui, p, rect, CornerRadius::same(Radius::SM));
                    }
                    if resp.clicked() && !is_active {
                        *active = val;
                        changed = true;
                    }
                }

                if let Some(target) = active_rect {
                    let r = motion::spring_rect_in(
                        ui.ctx(),
                        tab_id,
                        target,
                        origin,
                        SpringConfig::SNAPPY,
                    );
                    ui.painter().set(
                        pill_fill,
                        egui::Shape::rect_filled(r, CornerRadius::same(Radius::SM), p.bg_elevated),
                    );
                    ui.painter().set(
                        pill_stroke,
                        egui::Shape::rect_stroke(
                            r,
                            CornerRadius::same(Radius::SM),
                            Stroke::new(1.0, p.border_strong),
                            StrokeKind::Inside,
                        ),
                    );
                    // Subtle top-edge inner specular highlight
                    ui.painter().set(
                        pill_rim,
                        egui::Shape::line_segment(
                            [
                                Pos2::new(r.left() + 4.0, r.top() + 1.0),
                                Pos2::new(r.right() - 4.0, r.top() + 1.0),
                            ],
                            Stroke::new(1.0, Color32::from_white_alpha(18)),
                        ),
                    );
                }
            });
        });
    changed
}

/// Modern spring-animated pill toggle switch (replaces raw checkboxes for settings & CSP toggles).
pub fn toggle_switch(ui: &mut Ui, p: &Palette, on: &mut bool) -> Response {
    let desired_size = Vec2::new(38.0, 20.0);
    let (rect, mut resp) = ui.allocate_exact_size(desired_size, Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    if ui.is_rect_visible(rect) {
        let t = motion::spring(
            ui.ctx(),
            resp.id.with("sw"),
            if *on { 1.0 } else { 0.0 },
            SpringConfig::SNAPPY,
        )
        .clamp(0.0, 1.0);
        let radius = rect.height() * 0.5;
        let off_bg = p.bg_elevated;
        let on_bg = p.accent_fill;
        let lerp_u8 = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
        let track_color = Color32::from_rgb(
            lerp_u8(off_bg.r(), on_bg.r()),
            lerp_u8(off_bg.g(), on_bg.g()),
            lerp_u8(off_bg.b(), on_bg.b()),
        );
        let border_color = if resp.hovered() {
            p.focus_ring
        } else if *on {
            p.accent_fill
        } else {
            p.border_control
        };
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(radius as u8), track_color);
        painter.rect_stroke(
            rect,
            CornerRadius::same(radius as u8),
            Stroke::new(1.0, border_color),
            StrokeKind::Inside,
        );
        let knob_r = radius - 3.0;
        let x_min = rect.left() + radius;
        let x_max = rect.right() - radius;
        let knob_center = Pos2::new(x_min + (x_max - x_min) * t, rect.center().y);
        let knob_color = if *on {
            p.text_on_accent
        } else {
            p.text_secondary
        };
        painter.circle_filled(knob_center, knob_r, knob_color);
        if resp.has_focus() {
            paint_focus_ring(ui, p, rect, CornerRadius::same(radius as u8));
        }
    }
    resp
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}
