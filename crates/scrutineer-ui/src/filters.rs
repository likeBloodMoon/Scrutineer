use std::path::Path;

use egui::{
    Align, Align2, Color32, CornerRadius, FontId, Id, Key, Layout, Margin, Modifiers, Pos2, Rect,
    RichText, ScrollArea, Sense, Stroke, StrokeKind, TextureHandle, Ui, Vec2,
};
use scrutineer_content::{BrandFacet, FacetCounts, ParsedQuery, normalize_brand_key};

use crate::components::{ButtonVariant, button, filter_chip, paint_focus_ring};
use crate::fonts::semibold_family;
use crate::theme::{Palette, Radius, Spacing, TypeScale};

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum BrandSortMode {
    #[default]
    Alpha,
    MostCars,
}

#[derive(Default)]
pub struct BrandPickerState {
    pub open: bool,
    pub just_opened: bool,
    pub search: String,
    pub sort: BrandSortMode,
    pub focused_idx: usize,
    pub show_rename: bool,
    pub rename_from: String,
    pub rename_to: String,
}

pub enum BrandPickerEvent {
    QueryChanged,
    SetAlias { key: String, display_name: String },
}

/// Brand picker popover: grid of brand tiles with user-installed `ui/badge.png`
/// (first-letter placeholder if missing), live counts, search focused on open,
/// multi-select, A–Z letter headers or Most-cars sort, keyboard/gamepad support,
/// and non-destructive rename/merge stored in Scrutineer settings.
#[allow(clippy::too_many_arguments)]
pub fn show_brand_picker_popover<F>(
    ctx: &egui::Context,
    p: &Palette,
    anchor: Pos2,
    state: &mut BrandPickerState,
    query: &mut ParsedQuery,
    brands: &[BrandFacet],
    get_thumb: &mut F,
) -> Option<BrandPickerEvent>
where
    F: FnMut(&Path) -> Option<TextureHandle>,
{
    if !state.open {
        return None;
    }

    let mut event = None;
    let q = state.search.trim().to_ascii_lowercase();
    let mut visible: Vec<&BrandFacet> = brands
        .iter()
        .filter(|b| q.is_empty() || b.name.to_ascii_lowercase().contains(&q))
        .collect();

    match state.sort {
        BrandSortMode::Alpha => {
            visible.sort_by(|a, b| {
                a.name
                    .to_ascii_lowercase()
                    .cmp(&b.name.to_ascii_lowercase())
            });
        }
        BrandSortMode::MostCars => {
            visible.sort_by(|a, b| {
                b.count.cmp(&a.count).then_with(|| {
                    a.name
                        .to_ascii_lowercase()
                        .cmp(&b.name.to_ascii_lowercase())
                })
            });
        }
    }

    if !visible.is_empty() {
        state.focused_idx = state.focused_idx.min(visible.len() - 1);
    }

    // Keyboard navigation inside popover
    if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        state.open = false;
        return None;
    }
    if !visible.is_empty() {
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowRight)) {
            state.focused_idx = (state.focused_idx + 1).min(visible.len() - 1);
        } else if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowLeft)) {
            state.focused_idx = state.focused_idx.saturating_sub(1);
        } else if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown)) {
            state.focused_idx = (state.focused_idx + 3).min(visible.len() - 1);
        } else if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowUp)) {
            state.focused_idx = state.focused_idx.saturating_sub(3);
        } else if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter))
            && !state.show_rename
            && let Some(b) = visible.get(state.focused_idx)
        {
            query.toggle_brand(&b.name);
            event = Some(BrandPickerEvent::QueryChanged);
        }
    }

    let max_x = (ctx.screen_rect().right() - 550.0).max(16.0);
    let pos = Pos2::new(anchor.x.min(max_x), anchor.y + 4.0);

    egui::Window::new("brand_picker_popover")
        .id(Id::new("brand_picker_popover"))
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .fade_in(false)
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .frame(
            egui::Frame::NONE
                .fill(p.bg_surface)
                .stroke(Stroke::new(1.0, p.border_strong))
                .corner_radius(CornerRadius::same(Radius::LG))
                .inner_margin(Margin::same(Spacing::MD as i8)),
        )
        .show(ctx, |ui| {
            ui.set_width(520.0);

            // Top row: focused search box + sort toggle + close
            ui.horizontal(|ui| {
                let search_id = Id::new("brand_picker_search");
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut state.search)
                        .id(search_id)
                        .desired_width(220.0)
                        .margin(Margin::symmetric(8, 5))
                        .font(TypeScale::body())
                        .hint_text(RichText::new("Search brands…").color(p.text_muted)),
                );
                if state.just_opened {
                    ui.memory_mut(|m| m.request_focus(search_id));
                    state.just_opened = false;
                }
                if resp.has_focus() {
                    paint_focus_ring(ui, p, resp.rect, CornerRadius::same(Radius::MD));
                }

                if filter_chip(ui, p, "A–Z", state.sort == BrandSortMode::Alpha).clicked() {
                    state.sort = BrandSortMode::Alpha;
                }
                if filter_chip(ui, p, "Most cars", state.sort == BrandSortMode::MostCars).clicked()
                {
                    state.sort = BrandSortMode::MostCars;
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if button(ui, p, ButtonVariant::Subtle, "Done", true, false).clicked() {
                        state.open = false;
                    }
                });
            });

            ui.add_space(Spacing::SM);

            // Scrollable grid of brand tiles
            ScrollArea::vertical()
                .id_salt("brand_picker_scroll")
                .max_height(330.0)
                .show(ui, |ui| {
                    let cols = 3usize;
                    let gap = Spacing::SM;
                    let tile_w = ((ui.available_width() - gap * 2.0) / cols as f32).floor();
                    let tile_h = 52.0;

                    if state.sort == BrandSortMode::Alpha {
                        let mut current_letter = '\0';
                        let mut row_buf: Vec<(usize, &BrandFacet)> = Vec::new();
                        for (idx, brand) in visible.iter().enumerate() {
                            let first = brand
                                .name
                                .chars()
                                .next()
                                .unwrap_or('#')
                                .to_ascii_uppercase();
                            let letter = if first.is_ascii_alphabetic() {
                                first
                            } else {
                                '#'
                            };
                            if letter != current_letter {
                                if !row_buf.is_empty() {
                                    if draw_brand_rows(
                                        ui,
                                        p,
                                        &row_buf,
                                        cols,
                                        tile_w,
                                        tile_h,
                                        gap,
                                        state.focused_idx,
                                        query,
                                        get_thumb,
                                    ) {
                                        event = Some(BrandPickerEvent::QueryChanged);
                                    }
                                    row_buf.clear();
                                }
                                current_letter = letter;
                                ui.label(
                                    RichText::new(letter.to_string())
                                        .font(FontId::new(TypeScale::CAPTION, semibold_family()))
                                        .color(p.text_muted),
                                );
                            }
                            row_buf.push((idx, brand));
                        }
                        if !row_buf.is_empty()
                            && draw_brand_rows(
                                ui,
                                p,
                                &row_buf,
                                cols,
                                tile_w,
                                tile_h,
                                gap,
                                state.focused_idx,
                                query,
                                get_thumb,
                            )
                        {
                            event = Some(BrandPickerEvent::QueryChanged);
                        }
                    } else {
                        let all_rows: Vec<(usize, &BrandFacet)> =
                            visible.iter().copied().enumerate().collect();
                        if draw_brand_rows(
                            ui,
                            p,
                            &all_rows,
                            cols,
                            tile_w,
                            tile_h,
                            gap,
                            state.focused_idx,
                            query,
                            get_thumb,
                        ) {
                            event = Some(BrandPickerEvent::QueryChanged);
                        }
                    }
                });

            ui.add_space(Spacing::SM);
            ui.separator();
            ui.add_space(Spacing::XS);

            // Footer: non-destructive Rename / Merge brands
            ui.horizontal(|ui| {
                if button(
                    ui,
                    p,
                    ButtonVariant::Subtle,
                    if state.show_rename {
                        "Hide rename / merge"
                    } else {
                        "Rename / merge brand…"
                    },
                    true,
                    false,
                )
                .clicked()
                {
                    state.show_rename = !state.show_rename;
                }
                if !query.brands.is_empty() {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if button(ui, p, ButtonVariant::Subtle, "Clear brands", true, false)
                            .clicked()
                        {
                            query.brands.clear();
                            event = Some(BrandPickerEvent::QueryChanged);
                        }
                    });
                }
            });

            if state.show_rename {
                ui.add_space(Spacing::XS);
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut state.rename_from)
                            .desired_width(175.0)
                            .hint_text("Existing brand"),
                    );
                    ui.label(RichText::new("→").color(p.text_muted));
                    ui.add(
                        egui::TextEdit::singleline(&mut state.rename_to)
                            .desired_width(175.0)
                            .hint_text("Display / target brand"),
                    );
                    let can_save =
                        !state.rename_from.trim().is_empty() && !state.rename_to.trim().is_empty();
                    if button(ui, p, ButtonVariant::Primary, "Merge", can_save, false).clicked() {
                        let key = normalize_brand_key(&state.rename_from);
                        let display_name = state.rename_to.trim().to_string();
                        state.rename_from.clear();
                        state.rename_to.clear();
                        event = Some(BrandPickerEvent::SetAlias { key, display_name });
                    }
                });
                ui.label(
                    RichText::new("Saved in Scrutineer settings only — never edits mod files.")
                        .font(TypeScale::caption())
                        .color(p.text_muted),
                );
            }
        });

    event
}

#[allow(clippy::too_many_arguments)]
fn draw_brand_rows<F>(
    ui: &mut Ui,
    p: &Palette,
    items: &[(usize, &BrandFacet)],
    cols: usize,
    tile_w: f32,
    tile_h: f32,
    gap: f32,
    focused_idx: usize,
    query: &mut ParsedQuery,
    get_thumb: &mut F,
) -> bool
where
    F: FnMut(&Path) -> Option<TextureHandle>,
{
    let mut changed = false;
    for chunk in items.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for &(idx, brand) in chunk {
                let selected = query
                    .brands
                    .iter()
                    .any(|b| normalize_brand_key(b) == brand.key);
                let zero = brand.count == 0 && !selected;
                let (rect, resp) =
                    ui.allocate_exact_size(Vec2::new(tile_w, tile_h), Sense::click());

                let bg = if selected {
                    p.accent_subtle
                } else if resp.hovered() && !zero {
                    p.bg_elevated
                } else {
                    p.bg_canvas
                };
                let stroke = if selected {
                    Stroke::new(1.5, p.focus_ring)
                } else {
                    Stroke::new(1.0, p.border_subtle)
                };
                ui.painter().rect(
                    rect,
                    CornerRadius::same(Radius::MD),
                    bg,
                    stroke,
                    StrokeKind::Inside,
                );

                // Badge icon (user's ui/badge.png if present; first-letter circle if missing)
                let icon_rect = Rect::from_min_size(
                    Pos2::new(rect.left() + 8.0, rect.center().y - 14.0),
                    Vec2::new(28.0, 28.0),
                );
                if let Some(badge_path) = brand.badge.as_deref()
                    && let Some(tex) = get_thumb(badge_path)
                {
                    egui::Image::new(&tex)
                        .fit_to_exact_size(icon_rect.size())
                        .paint_at(ui, icon_rect);
                } else {
                    ui.painter()
                        .circle_filled(icon_rect.center(), 13.0, p.bg_elevated);
                    let initial = brand
                        .name
                        .chars()
                        .next()
                        .unwrap_or('?')
                        .to_ascii_uppercase()
                        .to_string();
                    ui.painter().text(
                        icon_rect.center(),
                        Align2::CENTER_CENTER,
                        initial,
                        FontId::new(TypeScale::BODY, semibold_family()),
                        if zero { p.text_muted } else { p.text_secondary },
                    );
                }

                let name_color = if zero { p.text_muted } else { p.text_primary };
                let count_color = if selected {
                    p.text_secondary
                } else {
                    p.text_muted
                };
                let tx = icon_rect.right() + 8.0;
                ui.painter().text(
                    Pos2::new(tx, rect.top() + 10.0),
                    Align2::LEFT_TOP,
                    truncate_label(&brand.name, 14),
                    FontId::new(TypeScale::BODY, semibold_family()),
                    name_color,
                );
                ui.painter().text(
                    Pos2::new(tx, rect.top() + 28.0),
                    Align2::LEFT_TOP,
                    format!("{} cars", brand.count),
                    TypeScale::caption(),
                    count_color,
                );

                if focused_idx == idx || resp.has_focus() {
                    paint_focus_ring(ui, p, rect, CornerRadius::same(Radius::MD));
                }

                if resp.clicked() {
                    query.toggle_brand(&brand.name);
                    changed = true;
                }
            }
        });
        ui.add_space(gap);
    }
    changed
}

/// Active removable filter chips row directly under the search bar.
/// Shows "Clear all" and "Pin smart list" ONLY when filters are active.
pub fn show_active_filter_chips(
    ui: &mut Ui,
    p: &Palette,
    query: &mut ParsedQuery,
    favorites_only: &mut bool,
    has_source_filter: bool,
    clear_source: &mut bool,
) -> (bool, bool) {
    let any_active = query.has_structured_filters() || *favorites_only || has_source_filter;
    if !any_active {
        return (false, false);
    }

    let mut changed = false;
    let mut pin_requested = false;

    ui.horizontal_wrapped(|ui| {
        let mut remove_brand = None;
        for (i, b) in query.brands.iter().enumerate() {
            if removable_chip(ui, p, &format!("Brand: {b}")).clicked() {
                remove_brand = Some(i);
            }
        }
        if let Some(i) = remove_brand {
            query.brands.remove(i);
            changed = true;
        }

        let mut remove_class = None;
        for (i, c) in query.classes.iter().enumerate() {
            if removable_chip(ui, p, &format!("Class: {c}")).clicked() {
                remove_class = Some(i);
            }
        }
        if let Some(i) = remove_class {
            query.classes.remove(i);
            changed = true;
        }

        let mut remove_country = None;
        for (i, c) in query.countries.iter().enumerate() {
            if removable_chip(ui, p, &format!("Country: {c}")).clicked() {
                remove_country = Some(i);
            }
        }
        if let Some(i) = remove_country {
            query.countries.remove(i);
            changed = true;
        }

        let mut remove_tag = None;
        for (i, t) in query.tags.iter().enumerate() {
            if removable_chip(ui, p, &format!("Tag: {t}")).clicked() {
                remove_tag = Some(i);
            }
        }
        if let Some(i) = remove_tag {
            query.tags.remove(i);
            changed = true;
        }

        if let Some(min) = query.power_min
            && removable_chip(ui, p, &format!("Power ≥ {:.0} bhp", min)).clicked()
        {
            query.power_min = None;
            changed = true;
        }
        if let Some(max) = query.power_max
            && removable_chip(ui, p, &format!("Power ≤ {:.0} bhp", max)).clicked()
        {
            query.power_max = None;
            changed = true;
        }
        if let Some(min) = query.weight_min
            && removable_chip(ui, p, &format!("Weight ≥ {:.0} kg", min)).clicked()
        {
            query.weight_min = None;
            changed = true;
        }
        if let Some(max) = query.weight_max
            && removable_chip(ui, p, &format!("Weight ≤ {:.0} kg", max)).clicked()
        {
            query.weight_max = None;
            changed = true;
        }
        if let Some(min) = query.year_min
            && removable_chip(ui, p, &format!("Year ≥ {min}")).clicked()
        {
            query.year_min = None;
            changed = true;
        }
        if let Some(max) = query.year_max
            && removable_chip(ui, p, &format!("Year ≤ {max}")).clicked()
        {
            query.year_max = None;
            changed = true;
        }
        if *favorites_only && removable_chip(ui, p, "★ Favourites").clicked() {
            *favorites_only = false;
            changed = true;
        }

        if button(ui, p, ButtonVariant::Subtle, "Clear all", true, false).clicked() {
            *query = ParsedQuery::default();
            *favorites_only = false;
            *clear_source = true;
            changed = true;
        }
        if button(ui, p, ButtonVariant::Subtle, "Pin smart list", true, false).clicked() {
            pin_requested = true;
        }
    });

    (changed, pin_requested)
}

fn removable_chip(ui: &mut Ui, p: &Palette, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(
            RichText::new(format!("{label}  ×"))
                .font(TypeScale::body())
                .color(p.text_primary),
        )
        .fill(p.accent_subtle)
        .stroke(Stroke::new(1.0, p.focus_ring))
        .corner_radius(CornerRadius::same(Radius::SM))
        .min_size(Vec2::new(0.0, 26.0)),
    )
}

/// Collapsible Country (with procedural vector flags), Year/Power/Weight sliders, and Tag chips.
pub fn show_extended_filters(
    ui: &mut Ui,
    p: &Palette,
    query: &mut ParsedQuery,
    facets: &FacetCounts,
) -> bool {
    let mut changed = false;

    egui::Frame::NONE
        .fill(p.bg_surface)
        .stroke(Stroke::new(1.0, p.border_subtle))
        .corner_radius(CornerRadius::same(Radius::LG))
        .inner_margin(Margin::same(Spacing::MD as i8))
        .show(ui, |ui| {
            // Country chips with vector flag icons + live counts
            if !facets.countries.is_empty() {
                ui.label(
                    RichText::new("Country")
                        .font(FontId::new(TypeScale::CAPTION, semibold_family()))
                        .color(p.text_muted),
                );
                ui.horizontal_wrapped(|ui| {
                    for opt in facets.countries.iter().take(16) {
                        let active = query
                            .countries
                            .iter()
                            .any(|c| c.eq_ignore_ascii_case(&opt.name));
                        if opt.count == 0 && !active {
                            continue;
                        }
                        if country_chip(ui, p, &opt.name, opt.count, active, false).clicked() {
                            query.toggle_country(&opt.name);
                            changed = true;
                        }
                    }
                });
                ui.add_space(Spacing::SM);
            }

            // Range sliders for Power, Weight, Year
            ui.horizontal_wrapped(|ui| {
                let (p_lo, p_hi) = facets.power_bounds;
                if p_hi > p_lo {
                    let mut p_min = query.power_min.unwrap_or(p_lo);
                    ui.label(
                        RichText::new("Power ≥")
                            .font(TypeScale::body())
                            .color(p.text_secondary),
                    );
                    if ui
                        .add(
                            egui::Slider::new(&mut p_min, p_lo..=p_hi)
                                .suffix(" bhp")
                                .max_decimals(0),
                        )
                        .changed()
                    {
                        query.power_min = if (p_min - p_lo).abs() < 1.0 {
                            None
                        } else {
                            Some(p_min)
                        };
                        changed = true;
                    }
                }

                let (w_lo, w_hi) = facets.weight_bounds;
                if w_hi > w_lo {
                    let mut w_max = query.weight_max.unwrap_or(w_hi);
                    ui.label(
                        RichText::new("Weight ≤")
                            .font(TypeScale::body())
                            .color(p.text_secondary),
                    );
                    if ui
                        .add(
                            egui::Slider::new(&mut w_max, w_lo..=w_hi)
                                .suffix(" kg")
                                .max_decimals(0),
                        )
                        .changed()
                    {
                        query.weight_max = if (w_hi - w_max).abs() < 1.0 {
                            None
                        } else {
                            Some(w_max)
                        };
                        changed = true;
                    }
                }

                let (y_lo, y_hi) = facets.year_bounds;
                if y_hi > y_lo {
                    let mut y_min = query.year_min.unwrap_or(y_lo);
                    ui.label(
                        RichText::new("Year ≥")
                            .font(TypeScale::body())
                            .color(p.text_secondary),
                    );
                    if ui.add(egui::Slider::new(&mut y_min, y_lo..=y_hi)).changed() {
                        query.year_min = if y_min <= y_lo { None } else { Some(y_min) };
                        changed = true;
                    }
                }
            });

            // Tag chips (hide zero-count & junk tags, normalize display casing)
            let visible_tags: Vec<_> = facets
                .tags
                .iter()
                .filter(|opt| {
                    let active = query.tags.iter().any(|t| t.eq_ignore_ascii_case(&opt.name));
                    active || (opt.count > 0 && !is_junk_tag(&opt.name))
                })
                .take(16)
                .collect();
            if !visible_tags.is_empty() {
                ui.add_space(Spacing::SM);
                ui.label(
                    RichText::new("Tags")
                        .font(FontId::new(TypeScale::CAPTION, semibold_family()))
                        .color(p.text_muted),
                );
                ui.horizontal_wrapped(|ui| {
                    for opt in visible_tags {
                        let active = query.tags.iter().any(|t| t.eq_ignore_ascii_case(&opt.name));
                        let display = format_tag_label(&opt.name);
                        let label = format!("{display} ({})", opt.count);
                        let resp = facet_chip(ui, p, &label, active, false);
                        if resp.clicked() {
                            query.toggle_tag(&opt.name);
                            changed = true;
                        }
                    }
                });
            }
        });

    changed
}

pub fn facet_chip(
    ui: &mut Ui,
    p: &Palette,
    label: &str,
    active: bool,
    zero: bool,
) -> egui::Response {
    let fill = if active {
        p.accent_subtle
    } else {
        p.bg_surface
    };
    let text_color = if active {
        p.text_primary
    } else if zero {
        p.text_muted
    } else {
        p.text_secondary
    };
    let stroke = if active {
        Stroke::new(1.0, p.focus_ring)
    } else if zero {
        Stroke::new(1.0, p.border_subtle)
    } else {
        Stroke::new(1.0, p.border_control)
    };
    ui.add(
        egui::Button::new(
            RichText::new(label)
                .font(TypeScale::body())
                .color(text_color),
        )
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(Radius::SM))
        .min_size(Vec2::new(0.0, 28.0)),
    )
}

fn country_chip(
    ui: &mut Ui,
    p: &Palette,
    country: &str,
    count: usize,
    active: bool,
    zero: bool,
) -> egui::Response {
    let label = format!("{country} ({count})");
    let galley = ui.painter().layout_no_wrap(
        label,
        TypeScale::body(),
        if active {
            p.text_primary
        } else if zero {
            p.text_muted
        } else {
            p.text_secondary
        },
    );
    let size = Vec2::new(18.0 + 6.0 + galley.size().x + 16.0, 28.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let fill = if active {
        p.accent_subtle
    } else if resp.hovered() {
        p.bg_elevated
    } else {
        p.bg_surface
    };
    let stroke = if active {
        Stroke::new(1.0, p.focus_ring)
    } else if zero {
        Stroke::new(1.0, p.border_subtle)
    } else {
        Stroke::new(1.0, p.border_control)
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(Radius::SM),
        fill,
        stroke,
        StrokeKind::Inside,
    );

    let flag_rect = Rect::from_min_size(
        Pos2::new(rect.left() + 8.0, rect.center().y - 6.0),
        Vec2::new(18.0, 12.0),
    );
    paint_vector_flag(ui, flag_rect, country);
    ui.painter().galley(
        Pos2::new(
            flag_rect.right() + 6.0,
            rect.center().y - galley.size().y * 0.5,
        ),
        galley,
        p.text_primary,
    );
    resp
}

/// Open-licensed procedural vector flags for common motorsport countries.
fn paint_vector_flag(ui: &Ui, rect: Rect, country: &str) {
    let painter = ui.painter();
    let c = country.trim().to_ascii_lowercase();
    let h3 = rect.height() / 3.0;
    let w3 = rect.width() / 3.0;

    let h_stripes = |c1: Color32, c2: Color32, c3: Color32| {
        painter.rect_filled(
            Rect::from_min_size(rect.min, Vec2::new(rect.width(), h3)),
            0.0,
            c1,
        );
        painter.rect_filled(
            Rect::from_min_size(
                Pos2::new(rect.left(), rect.top() + h3),
                Vec2::new(rect.width(), h3),
            ),
            0.0,
            c2,
        );
        painter.rect_filled(
            Rect::from_min_size(
                Pos2::new(rect.left(), rect.top() + 2.0 * h3),
                Vec2::new(rect.width(), h3),
            ),
            0.0,
            c3,
        );
    };
    let v_stripes = |c1: Color32, c2: Color32, c3: Color32| {
        painter.rect_filled(
            Rect::from_min_size(rect.min, Vec2::new(w3, rect.height())),
            0.0,
            c1,
        );
        painter.rect_filled(
            Rect::from_min_size(
                Pos2::new(rect.left() + w3, rect.top()),
                Vec2::new(w3, rect.height()),
            ),
            0.0,
            c2,
        );
        painter.rect_filled(
            Rect::from_min_size(
                Pos2::new(rect.left() + 2.0 * w3, rect.top()),
                Vec2::new(w3, rect.height()),
            ),
            0.0,
            c3,
        );
    };

    match c.as_str() {
        "germany" | "de" => h_stripes(
            Color32::from_rgb(20, 20, 20),
            Color32::from_rgb(210, 38, 48),
            Color32::from_rgb(245, 198, 40),
        ),
        "italy" | "it" => v_stripes(
            Color32::from_rgb(0, 146, 70),
            Color32::WHITE,
            Color32::from_rgb(206, 43, 55),
        ),
        "france" | "fr" => v_stripes(
            Color32::from_rgb(0, 85, 164),
            Color32::WHITE,
            Color32::from_rgb(239, 65, 53),
        ),
        "belgium" | "be" => v_stripes(
            Color32::from_rgb(20, 20, 20),
            Color32::from_rgb(250, 224, 66),
            Color32::from_rgb(237, 41, 57),
        ),
        "austria" | "at" => h_stripes(
            Color32::from_rgb(237, 41, 57),
            Color32::WHITE,
            Color32::from_rgb(237, 41, 57),
        ),
        "netherlands" | "nl" => h_stripes(
            Color32::from_rgb(174, 28, 40),
            Color32::WHITE,
            Color32::from_rgb(33, 70, 139),
        ),
        "hungary" | "hu" => h_stripes(
            Color32::from_rgb(205, 42, 62),
            Color32::WHITE,
            Color32::from_rgb(67, 111, 77),
        ),
        "serbia" | "rs" => h_stripes(
            Color32::from_rgb(198, 54, 60),
            Color32::from_rgb(12, 64, 118),
            Color32::WHITE,
        ),
        "spain" | "es" => h_stripes(
            Color32::from_rgb(198, 11, 30),
            Color32::from_rgb(255, 196, 0),
            Color32::from_rgb(198, 11, 30),
        ),
        "japan" | "jp" => {
            painter.rect_filled(rect, 0.0, Color32::WHITE);
            painter.circle_filled(rect.center(), 3.6, Color32::from_rgb(188, 0, 45));
        }
        "usa" | "united states" | "us" => {
            h_stripes(
                Color32::from_rgb(178, 34, 52),
                Color32::WHITE,
                Color32::from_rgb(178, 34, 52),
            );
            painter.rect_filled(
                Rect::from_min_size(
                    rect.min,
                    Vec2::new(rect.width() * 0.45, rect.height() * 0.55),
                ),
                0.0,
                Color32::from_rgb(60, 59, 110),
            );
        }
        "uk" | "great britain" | "united kingdom" | "gb" => {
            painter.rect_filled(rect, 0.0, Color32::from_rgb(1, 33, 105));
            painter.rect_filled(
                Rect::from_center_size(rect.center(), Vec2::new(rect.width(), 3.0)),
                0.0,
                Color32::from_rgb(200, 16, 46),
            );
            painter.rect_filled(
                Rect::from_center_size(rect.center(), Vec2::new(3.0, rect.height())),
                0.0,
                Color32::from_rgb(200, 16, 46),
            );
        }
        "sweden" | "se" => {
            painter.rect_filled(rect, 0.0, Color32::from_rgb(0, 106, 167));
            painter.rect_filled(
                Rect::from_center_size(rect.center(), Vec2::new(rect.width(), 2.5)),
                0.0,
                Color32::from_rgb(254, 204, 0),
            );
            painter.rect_filled(
                Rect::from_min_size(
                    Pos2::new(rect.left() + 5.0, rect.top()),
                    Vec2::new(2.5, rect.height()),
                ),
                0.0,
                Color32::from_rgb(254, 204, 0),
            );
        }
        _ => {
            painter.rect_filled(rect, 1.0, Color32::from_rgb(90, 100, 120));
        }
    }
}

/// Filter out low-signal / junk mod tags (single characters, short bare numbers, meme tags).
pub fn is_junk_tag(raw: &str) -> bool {
    let t = raw.trim().trim_start_matches('#').trim();
    if t.chars().count() <= 1 {
        return true;
    }
    if t.len() <= 2 && t.chars().all(|c| c.is_ascii_digit()) {
        return true;
    }
    if !t.chars().any(|c| c.is_alphanumeric()) {
        return true;
    }
    matches!(
        t.to_ascii_lowercase().as_str(),
        "memes" | "meme" | "test" | "none" | "n/a" | "wip" | "todo" | "misc" | "other"
    )
}

/// Normalize tag/class display spelling and casing (`"gt3"` → `"GT3"`, `"race"` → `"Race"`,
/// `"street drift"` → `"Street Drift"`).
pub fn format_tag_label(raw: &str) -> String {
    let cleaned = raw.trim().trim_start_matches('#').trim();
    if cleaned.is_empty() {
        return String::new();
    }
    cleaned
        .split_whitespace()
        .map(|word| {
            let lower = word.to_ascii_lowercase();
            if matches!(
                lower.as_str(),
                "gt" | "gt1"
                    | "gt2"
                    | "gt3"
                    | "gt4"
                    | "gte"
                    | "gtlm"
                    | "f1"
                    | "f2"
                    | "f3"
                    | "f4"
                    | "lmp"
                    | "lmp1"
                    | "lmp2"
                    | "lmh"
                    | "lmdh"
                    | "dtm"
                    | "wtcc"
                    | "btcc"
                    | "tcr"
                    | "wrc"
                    | "nascar"
                    | "jdm"
                    | "awd"
                    | "rwd"
                    | "fwd"
                    | "ev"
                    | "suv"
                    | "amg"
                    | "bmw"
                    | "v8"
                    | "v10"
                    | "v12"
                    | "drs"
                    | "kers"
                    | "csp"
                    | "ac"
                    | "gp"
                    | "usa"
                    | "uk"
            ) {
                lower.to_ascii_uppercase()
            } else {
                let mut chars = lower.chars();
                match chars.next() {
                    Some(first) => {
                        let mut s = first.to_uppercase().to_string();
                        s.push_str(chars.as_str());
                        s
                    }
                    None => String::new(),
                }
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn truncate_label(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_tag_labels_and_filters_junk() {
        assert!(is_junk_tag("5"));
        assert!(is_junk_tag("memes"));
        assert!(is_junk_tag("#"));
        assert!(!is_junk_tag("gt3"));
        assert!(!is_junk_tag("street drift"));

        assert_eq!(format_tag_label("#gt3"), "GT3");
        assert_eq!(format_tag_label("race"), "Race");
        assert_eq!(format_tag_label("street drift"), "Street Drift");
        assert_eq!(format_tag_label("awd"), "AWD");
    }
}
