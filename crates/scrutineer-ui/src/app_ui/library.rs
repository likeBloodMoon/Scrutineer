//! Library: car / track collections (grid and list), search results and cards.

use super::*;

impl ScrutineerUi {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn show_library<'a, F>(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        motion: Motion,
        search_id: Id,
        snap: &UiSnapshot<'a>,
        get_thumb: &mut F,
        actions: &mut Vec<UiAction>,
    ) where
        F: FnMut(&Path) -> Option<TextureHandle>,
    {
        // Sub-view tabs (Level 2) + View toggle
        let cars_lbl = format!("{} ({})", txt("lib-cars"), snap.cars.len());
        let tracks_lbl = format!("{} ({})", txt("lib-tracks"), snap.tracks.len());
        ui.horizontal(|ui| {
            if segmented_tabs(
                ui,
                p,
                &[
                    (LibraryTab::Cars, cars_lbl.as_str()),
                    (LibraryTab::Tracks, tracks_lbl.as_str()),
                ],
                &mut self.library_tab,
            ) {
                self.focused_pos = 0;
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                segmented_tabs(
                    ui,
                    p,
                    &[(ViewMode::Grid, "Grid"), (ViewMode::List, "List")],
                    &mut self.view_mode,
                );
            });
        });

        ui.add_space(Spacing::SM);

        // Search & primary controls row — split into two clean rows when narrow so nothing clips.
        let col_w = ui.available_width();
        let mut changed = false;
        let show_controls =
            |ui: &mut Ui, this: &mut Self, changed: &mut bool| match this.library_tab {
                LibraryTab::Cars => {
                    let brand_label = if this.parsed_query.brands.is_empty() {
                        "Brand".to_string()
                    } else {
                        format!("Brand ({})", this.parsed_query.brands.len())
                    };
                    let brand_resp = filter_chip(
                        ui,
                        p,
                        &brand_label,
                        this.brand_picker.open || !this.parsed_query.brands.is_empty(),
                    );
                    this.brand_picker_anchor = brand_resp.rect.left_bottom();
                    if brand_resp.clicked() {
                        this.brand_picker.open = !this.brand_picker.open;
                        if this.brand_picker.open {
                            this.brand_picker.just_opened = true;
                            this.brand_picker.search.clear();
                        }
                    }

                    if filter_chip(ui, p, "Filters", this.show_more_filters).clicked() {
                        this.show_more_filters = !this.show_more_filters;
                    }

                    let before = this.car_sort;
                    egui::ComboBox::from_id_salt("car_sort_ui")
                        .selected_text(this.car_sort.label())
                        .width(120.0)
                        .show_ui(ui, |ui| {
                            for opt in CarSort::ALL {
                                ui.selectable_value(&mut this.car_sort, opt, opt.label());
                            }
                        });
                    *changed |= this.car_sort != before;

                    if filter_chip(ui, p, "★ Favourites", this.favorites_only).clicked() {
                        this.favorites_only = !this.favorites_only;
                        *changed = true;
                    }
                }
                LibraryTab::Tracks => {
                    *changed |= combo_opt(
                        ui,
                        "country_f",
                        "Country",
                        &mut this.selected_country,
                        &this.countries,
                    );
                    let before = this.track_sort;
                    egui::ComboBox::from_id_salt("track_sort_ui")
                        .selected_text(this.track_sort.label())
                        .width(124.0)
                        .show_ui(ui, |ui| {
                            for opt in TrackSort::ALL {
                                ui.selectable_value(&mut this.track_sort, opt, opt.label());
                            }
                        });
                    *changed |= this.track_sort != before;
                    if filter_chip(ui, p, "★ Favourites", this.favorites_only).clicked() {
                        this.favorites_only = !this.favorites_only;
                        *changed = true;
                    }
                }
            };

        if col_w < 610.0 {
            if search_bar(
                ui,
                p,
                search_id,
                &mut self.query,
                txt("search-placeholder"),
                (col_w - 4.0).max(160.0),
            ) {
                self.parsed_query = ParsedQuery::parse(&self.query);
                changed = true;
            }
            ui.add_space(Spacing::XS);
            ui.horizontal_wrapped(|ui| {
                ui.set_max_width(col_w);
                show_controls(ui, self, &mut changed);
            });
        } else {
            let search_w = (col_w - 390.0).clamp(180.0, 260.0);
            ui.horizontal(|ui| {
                if search_bar(
                    ui,
                    p,
                    search_id,
                    &mut self.query,
                    txt("search-placeholder"),
                    search_w,
                ) {
                    self.parsed_query = ParsedQuery::parse(&self.query);
                    changed = true;
                }
                show_controls(ui, self, &mut changed);
            });
        }

        // Search autocomplete suggestions when focused on search bar
        if self.library_tab == LibraryTab::Cars && ui.memory(|m| m.has_focus(search_id)) {
            let suggestions = autocomplete_query(&self.query, &self.facets);
            if !suggestions.is_empty() {
                ui.add_space(Spacing::XS);
                ui.horizontal_wrapped(|ui| {
                    for s in suggestions {
                        if button(ui, p, ButtonVariant::Subtle, &s, true, false).clicked() {
                            let mut tokens: Vec<&str> = self.query.split_whitespace().collect();
                            if !tokens.is_empty() {
                                tokens.pop();
                            }
                            let mut next = tokens.join(" ");
                            if !next.is_empty() {
                                next.push(' ');
                            }
                            next.push_str(&s);
                            if !s.ends_with(':') && !s.ends_with('>') && !s.ends_with('<') {
                                next.push(' ');
                            }
                            self.set_query_string(next);
                        }
                    }
                });
            }
        }

        // Class chips row: pack into measured rows against `col_w` so chips never clip at the edge.
        if self.library_tab == LibraryTab::Cars && !self.facets.classes.is_empty() {
            let visible_classes: Vec<(String, String, bool, f32)> = self
                .facets
                .classes
                .iter()
                .filter_map(|opt| {
                    let active = self
                        .parsed_query
                        .classes
                        .iter()
                        .any(|c| c.eq_ignore_ascii_case(&opt.name));
                    if !active && (opt.count == 0 || crate::filters::is_junk_tag(&opt.name)) {
                        return None;
                    }
                    let display = crate::filters::format_tag_label(&opt.name);
                    let label = format!("{display} ({})", opt.count);
                    let text_w = ui
                        .painter()
                        .layout_no_wrap(label.clone(), TypeScale::body(), p.text_secondary)
                        .size()
                        .x;
                    Some((opt.name.clone(), label, active, text_w + 26.0))
                })
                .collect();
            if !visible_classes.is_empty() {
                ui.add_space(Spacing::XS);
                let mut rows: Vec<Vec<usize>> = Vec::new();
                let mut cur_row: Vec<usize> = Vec::new();
                let mut cur_w = 0.0_f32;
                let gap = ui.spacing().item_spacing.x;
                for (i, (_, _, _, chip_w)) in visible_classes.iter().enumerate() {
                    let needed = if cur_row.is_empty() {
                        *chip_w
                    } else {
                        cur_w + gap + *chip_w
                    };
                    if !cur_row.is_empty() && needed > col_w {
                        rows.push(std::mem::take(&mut cur_row));
                        cur_w = *chip_w;
                    } else {
                        cur_w = needed;
                    }
                    cur_row.push(i);
                }
                if !cur_row.is_empty() {
                    rows.push(cur_row);
                }
                for row in rows {
                    ui.horizontal(|ui| {
                        for i in row {
                            let (raw_name, label, active, _) = &visible_classes[i];
                            if facet_chip(ui, p, label, *active, false).clicked() {
                                self.parsed_query.toggle_class(raw_name);
                                self.query = self.parsed_query.to_query_string();
                                changed = true;
                            }
                        }
                    });
                }
            }
        }

        // Active removable filter chips directly under search/class row ("Clear all" only when active)
        if self.library_tab == LibraryTab::Cars {
            let mut clear_src = false;
            let (chips_changed, pin_req) = show_active_filter_chips(
                ui,
                p,
                &mut self.parsed_query,
                &mut self.favorites_only,
                self.source_filter != SourceFilter::All,
                &mut clear_src,
            );
            if clear_src {
                self.source_filter = SourceFilter::All;
            }
            if chips_changed {
                self.query = self.parsed_query.to_query_string();
                changed = true;
            }
            if pin_req {
                let q = self.parsed_query.to_query_string();
                if !q.is_empty() {
                    let name = truncate_chars(&q, 20);
                    actions.push(UiAction::PinSmartList { name, query: q });
                }
            }
        }

        // Extended filters drawer (Country flags, Year/Power/Weight sliders, Tag chips)
        if self.library_tab == LibraryTab::Cars && self.show_more_filters {
            ui.add_space(Spacing::XS);
            if show_extended_filters(ui, p, &mut self.parsed_query, &self.facets) {
                self.query = self.parsed_query.to_query_string();
                changed = true;
            }
        }

        if changed {
            self.filters_dirty = true;
        }

        // Calm partial-metadata banner scoped to the active Library tab (Cars vs Tracks)
        let tab_warnings = snap
            .warnings
            .iter()
            .filter(|w| match self.library_tab {
                LibraryTab::Cars => w.starts_with("car "),
                LibraryTab::Tracks => w.starts_with("track "),
            })
            .count();
        if tab_warnings > 0 {
            ui.add_space(Spacing::SM);
            let banner_text = if tab_warnings == 1 {
                txt("warn-broken-metadata-one").to_string()
            } else {
                txtf("warn-broken-metadata", &[("n", &tab_warnings.to_string())])
            };
            ui.horizontal(|ui| {
                status_badge(ui, p, StatusKind::Warning, &banner_text);
                if button(ui, p, ButtonVariant::Subtle, txt("btn-view"), true, false).clicked() {
                    self.show_warnings = true;
                }
            });
        }

        ui.add_space(Spacing::MD);

        // Error state if AC folder missing
        if snap.detected_ac_dir.is_none() {
            self.last_visible_items = 0;
            if error_state(
                ui,
                p,
                txt("err-ac-not-set-title"),
                txt("err-ac-not-set-body"),
                txt("btn-open-settings"),
            ) {
                self.section = Section::Settings;
            }
            return;
        }

        // Loading skeleton state on cold scan
        if snap.scanning && snap.cars.is_empty() && snap.tracks.is_empty() {
            self.last_visible_items = 0;
            ui.horizontal_wrapped(|ui| {
                for _ in 0..6 {
                    skeleton_card(ui, p, Vec2::new(236.0, 190.0), 132.0);
                }
            });
            return;
        }

        match self.library_tab {
            LibraryTab::Cars => self.show_car_collection(ui, p, motion, snap, get_thumb, actions),
            LibraryTab::Tracks => {
                self.show_track_collection(ui, p, motion, snap, get_thumb, actions)
            }
        }
    }

    /// Vertical collection scroll area that, after gamepad navigation, scrolls just enough
    /// to bring the focused row (`stride` px per row) into view.
    pub(super) fn focus_scroll_area(&mut self, stride: f32, focus_row: usize) -> ScrollArea {
        let mut area = ScrollArea::vertical().auto_shrink([false; 2]);
        if std::mem::take(&mut self.scroll_to_focus) {
            let top = focus_row as f32 * stride;
            let bottom = top + stride;
            if top < self.last_scroll_offset {
                area = area.vertical_scroll_offset(top);
            } else if self.last_view_height > 0.0
                && bottom > self.last_scroll_offset + self.last_view_height
            {
                area = area.vertical_scroll_offset(bottom - self.last_view_height);
            }
        }
        area
    }

    pub(super) fn record_scroll<R>(&mut self, out: &egui::scroll_area::ScrollAreaOutput<R>) {
        self.last_scroll_offset = out.state.offset.y;
        self.last_view_height = out.inner_rect.height();
    }

    pub(super) fn show_car_collection<'a, F>(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        motion: Motion,
        snap: &UiSnapshot<'a>,
        get_thumb: &mut F,
        _actions: &mut Vec<UiAction>,
    ) where
        F: FnMut(&Path) -> Option<TextureHandle>,
    {
        if self.filtered_cars.is_empty() {
            self.last_visible_items = 0;
            if empty_state(
                ui,
                p,
                txt("empty-cars-title"),
                txt("empty-cars-body"),
                Some(txt("btn-clear-filters")),
            ) {
                self.query.clear();
                self.parsed_query = ParsedQuery::default();
                self.source_filter = SourceFilter::All;
                self.favorites_only = false;
                self.filters_dirty = true;
            }
            return;
        }

        let ctrl_down = ui.input(|i| i.modifiers.command);
        let mut visible = 0usize;

        match self.view_mode {
            ViewMode::Grid => {
                let gap = Spacing::MD;
                let avail_w = (ui.available_width() - 12.0).max(230.0);
                let cols = ((avail_w + gap) / (236.0 + gap)).floor().max(1.0) as usize;
                self.last_cols = cols;
                let card_w = (avail_w - gap * (cols as f32 - 1.0)) / cols as f32;
                let img_h = (card_w * 9.0 / 16.0).round();
                let card_h = img_h + 58.0;
                let total_rows = self.filtered_cars.len().div_ceil(cols);

                let area = self.focus_scroll_area(
                    card_h + gap + ui.spacing().item_spacing.y,
                    self.focused_pos / cols,
                );
                let out = area.show_rows(ui, card_h + gap, total_rows, |ui, range| {
                    for row in range {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            for col in 0..cols {
                                let pos = row * cols + col;
                                let Some(&car_idx) = self.filtered_cars.get(pos) else {
                                    break;
                                };
                                visible += 1;
                                let car = &snap.cars[car_idx];
                                let subtitle = join_meta(&[&car.brand, &car.class, &car.specs.bhp]);
                                let tex = car.preview.as_deref().and_then(&mut *get_thumb);
                                let resp = draw_real_card(
                                    ui,
                                    p,
                                    motion,
                                    Id::new(("car_card", car_idx)),
                                    &car.name,
                                    &subtitle,
                                    tex.as_ref(),
                                    self.selected_car == Some(car_idx),
                                    self.multi_selected_cars.contains(&car_idx),
                                    self.focused_pos == pos,
                                    Vec2::new(card_w, card_h),
                                    img_h,
                                );
                                if resp.clicked() {
                                    self.focused_pos = pos;
                                    if ctrl_down {
                                        if !self.multi_selected_cars.remove(&car_idx) {
                                            self.multi_selected_cars.insert(car_idx);
                                        }
                                    } else {
                                        self.selected_car = Some(car_idx);
                                        self.selected_skin = 0;
                                        self.show_all_skins = false;
                                        self.expand_description = false;
                                    }
                                }
                            }
                        });
                        ui.add_space(gap - ui.spacing().item_spacing.y);
                    }
                });
                self.record_scroll(&out);
            }
            ViewMode::List => {
                self.last_cols = 1;
                let row_h = 60.0;
                let area =
                    self.focus_scroll_area(row_h + ui.spacing().item_spacing.y, self.focused_pos);
                let out = area.show_rows(ui, row_h, self.filtered_cars.len(), |ui, range| {
                    for pos in range {
                        let car_idx = self.filtered_cars[pos];
                        visible += 1;
                        let car = &snap.cars[car_idx];
                        let subtitle = join_meta(&[&car.brand, &car.class, &car.specs.bhp]);
                        let tex = car.preview.as_deref().and_then(&mut *get_thumb);
                        if draw_real_row(
                            ui,
                            p,
                            motion,
                            Id::new(("car_row", car_idx)),
                            &car.name,
                            &subtitle,
                            &format!("{} skins", car.skins.len()),
                            tex.as_ref(),
                            self.selected_car == Some(car_idx),
                            self.focused_pos == pos,
                            row_h - 6.0,
                        )
                        .clicked()
                        {
                            self.focused_pos = pos;
                            self.selected_car = Some(car_idx);
                            self.selected_skin = 0;
                            self.show_all_skins = false;
                            self.expand_description = false;
                        }
                    }
                });
                self.record_scroll(&out);
            }
        }
        self.last_visible_items = visible;
    }

    pub(super) fn show_track_collection<'a, F>(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        motion: Motion,
        snap: &UiSnapshot<'a>,
        get_thumb: &mut F,
        _actions: &mut Vec<UiAction>,
    ) where
        F: FnMut(&Path) -> Option<TextureHandle>,
    {
        if self.filtered_tracks.is_empty() {
            self.last_visible_items = 0;
            if empty_state(
                ui,
                p,
                txt("empty-tracks-title"),
                txt("empty-tracks-body"),
                Some(txt("btn-clear-filters")),
            ) {
                self.query.clear();
                self.selected_country = None;
                self.favorites_only = false;
                self.filters_dirty = true;
            }
            return;
        }

        let mut visible = 0usize;
        match self.view_mode {
            ViewMode::Grid => {
                let gap = Spacing::MD;
                let avail_w = (ui.available_width() - 12.0).max(230.0);
                let cols = ((avail_w + gap) / (236.0 + gap)).floor().max(1.0) as usize;
                self.last_cols = cols;
                let card_w = (avail_w - gap * (cols as f32 - 1.0)) / cols as f32;
                let img_h = (card_w * 9.0 / 16.0).round();
                let card_h = img_h + 58.0;
                let total_rows = self.filtered_tracks.len().div_ceil(cols);

                let area = self.focus_scroll_area(
                    card_h + gap + ui.spacing().item_spacing.y,
                    self.focused_pos / cols,
                );
                let out = area.show_rows(ui, card_h + gap, total_rows, |ui, range| {
                    for row in range {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            for col in 0..cols {
                                let pos = row * cols + col;
                                let Some(&track_idx) = self.filtered_tracks.get(pos) else {
                                    break;
                                };
                                visible += 1;
                                let track = &snap.tracks[track_idx];
                                let len = format_track_length(&track.length, track.length_m);
                                let subtitle = join_meta(&[&track.country, &track.city, &len]);
                                let tex = track.preview.as_deref().and_then(&mut *get_thumb);
                                let resp = draw_real_card(
                                    ui,
                                    p,
                                    motion,
                                    Id::new(("track_card", track_idx)),
                                    &track.name,
                                    &subtitle,
                                    tex.as_ref(),
                                    self.selected_track == Some(track_idx),
                                    false,
                                    self.focused_pos == pos,
                                    Vec2::new(card_w, card_h),
                                    img_h,
                                );
                                if resp.clicked() {
                                    self.focused_pos = pos;
                                    self.selected_track = Some(track_idx);
                                    self.selected_layout = 0;
                                }
                            }
                        });
                        ui.add_space(gap - ui.spacing().item_spacing.y);
                    }
                });
                self.record_scroll(&out);
            }
            ViewMode::List => {
                self.last_cols = 1;
                let row_h = 60.0;
                let area =
                    self.focus_scroll_area(row_h + ui.spacing().item_spacing.y, self.focused_pos);
                let out = area.show_rows(ui, row_h, self.filtered_tracks.len(), |ui, range| {
                    for pos in range {
                        let track_idx = self.filtered_tracks[pos];
                        visible += 1;
                        let track = &snap.tracks[track_idx];
                        let len = format_track_length(&track.length, track.length_m);
                        let subtitle = join_meta(&[&track.country, &track.city, &len]);
                        let tex = track.preview.as_deref().and_then(&mut *get_thumb);
                        let right = if track.layouts.len() > 1 {
                            format!("{} layouts", track.layouts.len())
                        } else {
                            String::new()
                        };
                        if draw_real_row(
                            ui,
                            p,
                            motion,
                            Id::new(("track_row", track_idx)),
                            &track.name,
                            &subtitle,
                            &right,
                            tex.as_ref(),
                            self.selected_track == Some(track_idx),
                            self.focused_pos == pos,
                            row_h - 6.0,
                        )
                        .clicked()
                        {
                            self.focused_pos = pos;
                            self.selected_track = Some(track_idx);
                            self.selected_layout = 0;
                        }
                    }
                });
                self.record_scroll(&out);
            }
        }
        self.last_visible_items = visible;
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_real_card(
    ui: &mut Ui,
    p: &Palette,
    motion: Motion,
    id: Id,
    title: &str,
    subtitle: &str,
    tex: Option<&TextureHandle>,
    selected: bool,
    multi_selected: bool,
    focused: bool,
    size: Vec2,
    img_h: f32,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    // Cards rise in on screen top-left first, and lift on hover.
    let t = crate::motion::appear(
        ui.ctx(),
        id.with("reveal"),
        crate::motion::STAGGER * crate::motion::grid_order(ui.clip_rect(), rect),
        crate::motion::APPEAR,
    );
    let mut card_ui = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    card_ui.multiply_opacity(t);
    let ui = &mut card_ui;
    let rect = crate::motion::lift(
        ui,
        id,
        resp.hovered(),
        rect.translate(crate::motion::rise(t, 14.0)),
        3.0,
        CornerRadius::same(Radius::LG),
    );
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

    let img_rect = Rect::from_min_size(rect.min, Vec2::new(size.x, img_h));
    paint_image_or_placeholder(
        ui,
        p,
        motion,
        id.with("img"),
        img_rect,
        CornerRadius {
            nw: Radius::LG,
            ne: Radius::LG,
            sw: 0,
            se: 0,
        },
        tex,
    );

    let tx = rect.left() + Spacing::MD;
    ui.painter().text(
        Pos2::new(tx, img_rect.bottom() + 10.0),
        Align2::LEFT_TOP,
        truncate_chars(title, 28),
        FontId::new(TypeScale::SUBHEAD, semibold_family()),
        p.text_primary,
    );
    ui.painter().text(
        Pos2::new(tx, img_rect.bottom() + 31.0),
        Align2::LEFT_TOP,
        truncate_chars(subtitle, 34),
        TypeScale::body(),
        p.text_secondary,
    );
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(Radius::LG),
        border,
        StrokeKind::Inside,
    );
    if focused || resp.has_focus() {
        paint_focus_ring(ui, p, rect, CornerRadius::same(Radius::LG));
    }
    resp
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_real_row(
    ui: &mut Ui,
    p: &Palette,
    motion: Motion,
    id: Id,
    title: &str,
    subtitle: &str,
    right_meta: &str,
    tex: Option<&TextureHandle>,
    selected: bool,
    focused: bool,
    height: f32,
) -> egui::Response {
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::click());
    let bg = if selected {
        p.accent_subtle
    } else if resp.hovered() {
        p.bg_elevated
    } else {
        p.bg_surface
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(Radius::MD),
        bg,
        Stroke::new(
            1.0,
            if selected {
                p.focus_ring
            } else {
                p.border_subtle
            },
        ),
        StrokeKind::Inside,
    );
    let thumb_rect = Rect::from_min_size(
        Pos2::new(rect.left() + 6.0, rect.top() + 5.0),
        Vec2::new(82.0, height - 10.0),
    );
    paint_image_or_placeholder(
        ui,
        p,
        motion,
        id.with("img"),
        thumb_rect,
        CornerRadius::same(Radius::SM),
        tex,
    );

    let tx = thumb_rect.right() + Spacing::MD;
    ui.painter().text(
        Pos2::new(tx, rect.top() + 10.0),
        Align2::LEFT_TOP,
        title,
        FontId::new(TypeScale::SUBHEAD, semibold_family()),
        p.text_primary,
    );
    ui.painter().text(
        Pos2::new(tx, rect.top() + 30.0),
        Align2::LEFT_TOP,
        subtitle,
        TypeScale::body(),
        p.text_secondary,
    );
    if !right_meta.is_empty() {
        ui.painter().text(
            Pos2::new(rect.right() - Spacing::MD, rect.center().y),
            Align2::RIGHT_CENTER,
            right_meta,
            TypeScale::caption(),
            p.text_secondary,
        );
    }
    if focused || resp.has_focus() {
        paint_focus_ring(ui, p, rect, CornerRadius::same(Radius::MD));
    }
    resp
}
