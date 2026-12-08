use std::collections::{HashMap, HashSet};
use std::path::Path;

use egui::{
    Align, Color32, CornerRadius, FontId, Id, Layout, Margin, RichText, ScrollArea, Sense, Stroke,
    TextureHandle, Ui, Vec2,
};
use scrutineer_online::check_missing_content;

use crate::components::{
    ButtonVariant, StatusKind, button, callout, empty_state, filter_chip, segmented_tabs,
    status_badge,
};
use crate::fonts::semibold_family;
use crate::theme::{Motion, Palette, Radius, Spacing, TypeScale};

use super::{
    DriveStatus, ScrutineerUi, UiAction, UiSnapshot, join_meta, paint_image_or_placeholder,
};

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum OnlineTab {
    #[default]
    All,
    Favourites,
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum OnlineSort {
    #[default]
    Players,
    Ping,
    Name,
}

#[derive(PartialEq, Eq)]
struct OnlineCacheKey {
    online_generation: u64,
    data_generation: u64,
    state_generation: u64,
    tab: OnlineTab,
    sort: OnlineSort,
    query: String,
    hide_empty: bool,
    hide_full: bool,
    hide_password: bool,
    ready_only: bool,
}

#[derive(Default)]
pub struct OnlineUiState {
    pub tab: OnlineTab,
    pub sort: OnlineSort,
    pub query: String,
    pub hide_empty: bool,
    pub hide_full: bool,
    pub hide_password: bool,
    pub ready_only: bool,
    pub direct_addr: String,
    pub show_direct_add: bool,
    pub selected_key: Option<String>,
    pub last_inspected_key: Option<String>,
    pub selected_car_id: Option<String>,
    pub selected_skin_id: Option<String>,
    pub password_input: String,
    pub show_all_cars: bool,
    pub show_all_players: bool,
    /// Cached installed car/track ID sets & index maps rebuilt only when `data_generation` changes (zero per-frame allocs).
    installed_gen: Option<u64>,
    installed_cars: HashSet<String>,
    installed_tracks: HashSet<String>,
    car_idx_by_id: HashMap<String, usize>,
    track_idx_by_id: HashMap<String, usize>,
    /// Cached index of `selected_key` into `snap.online_servers` (avoids scanning 9,000 servers every frame).
    selected_idx_cache: Option<(u64, String, usize)>,
    /// Cached `(server_index, missing_count)` rebuilt only when inputs change (zero per-frame scan over 9,000 servers).
    cache_key: Option<OnlineCacheKey>,
    filtered_rows: Vec<(usize, usize)>,
}

impl OnlineUiState {
    fn sync_installed(&mut self, snap: &UiSnapshot<'_>) {
        if self.installed_gen != Some(snap.data_generation) {
            self.installed_cars.clear();
            self.car_idx_by_id.clear();
            for (i, c) in snap.cars.iter().enumerate() {
                self.installed_cars.insert(c.id.clone());
                self.car_idx_by_id.insert(c.id.clone(), i);
            }
            self.installed_tracks.clear();
            self.track_idx_by_id.clear();
            for (i, t) in snap.tracks.iter().enumerate() {
                self.installed_tracks.insert(t.id.clone());
                self.track_idx_by_id.insert(t.id.clone(), i);
            }
            self.installed_gen = Some(snap.data_generation);
        }
    }

    fn resolve_selected_index(&mut self, snap: &UiSnapshot<'_>) -> Option<usize> {
        let Some(sel) = self.selected_key.as_deref() else {
            return (!snap.online_servers.is_empty()).then_some(0);
        };
        if let Some((cached_gen, cached_key, idx)) = &self.selected_idx_cache
            && *cached_gen == snap.online_generation
            && cached_key == sel
            && *idx < snap.online_servers.len()
        {
            return Some(*idx);
        }
        let found = snap
            .online_servers
            .iter()
            .position(|s| s.key() == sel)
            .or_else(|| (!snap.online_servers.is_empty()).then_some(0));
        if let Some(idx) = found {
            self.selected_idx_cache = Some((snap.online_generation, sel.to_string(), idx));
        }
        found
    }
}

impl ScrutineerUi {
    pub(super) fn show_online(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        snap: &UiSnapshot<'_>,
        actions: &mut Vec<UiAction>,
    ) {
        self.last_visible_items = 0;

        // Row 1: Segmented All / Favourites + Refresh + collapsible Direct IP
        let all_lbl = format!("All ({})", snap.online_servers.len());
        let fav_lbl = format!("★ Favourites ({})", snap.favorite_servers.len());
        ui.horizontal_wrapped(|ui| {
            segmented_tabs(
                ui,
                p,
                &[
                    (OnlineTab::All, all_lbl.as_str()),
                    (OnlineTab::Favourites, fav_lbl.as_str()),
                ],
                &mut self.online_ui.tab,
            );

            if button(
                ui,
                p,
                ButtonVariant::Secondary,
                if snap.online_loading {
                    "Refreshing…"
                } else {
                    "↻ Refresh"
                },
                !snap.online_loading,
                false,
            )
            .clicked()
            {
                actions.push(UiAction::RefreshOnline);
            }

            if filter_chip(ui, p, "+ Direct IP", self.online_ui.show_direct_add).clicked() {
                self.online_ui.show_direct_add = !self.online_ui.show_direct_add;
            }
        });

        if self.online_ui.show_direct_add {
            ui.add_space(Spacing::XS);
            ui.horizontal(|ui| {
                let enter = ui
                    .add(
                        egui::TextEdit::singleline(&mut self.online_ui.direct_addr)
                            .desired_width(220.0)
                            .hint_text("ip:http_port (e.g. 1.2.3.4:8081)"),
                    )
                    .lost_focus()
                    && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if (enter
                    || button(
                        ui,
                        p,
                        ButtonVariant::Primary,
                        "Add server",
                        !self.online_ui.direct_addr.trim().is_empty(),
                        false,
                    )
                    .clicked())
                    && !self.online_ui.direct_addr.trim().is_empty()
                {
                    actions.push(UiAction::ProbeDirectServer(
                        self.online_ui.direct_addr.trim().to_string(),
                    ));
                    self.online_ui.direct_addr.clear();
                    self.online_ui.show_direct_add = false;
                }
            });
        }

        ui.add_space(Spacing::SM);

        // Row 2: Search + Sort dropdown
        ui.horizontal(|ui| {
            let search_w = (ui.available_width() - 144.0).clamp(160.0, 340.0);
            ui.add(
                egui::TextEdit::singleline(&mut self.online_ui.query)
                    .desired_width(search_w)
                    .hint_text("Search servers, tracks, cars…"),
            );
            let sort_lbl = match self.online_ui.sort {
                OnlineSort::Players => "Sort: Players",
                OnlineSort::Ping => "Sort: Lowest ping",
                OnlineSort::Name => "Sort: Name",
            };
            egui::ComboBox::from_id_salt("online_sort_combo")
                .width(132.0)
                .selected_text(sort_lbl)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.online_ui.sort, OnlineSort::Players, "Players");
                    ui.selectable_value(&mut self.online_ui.sort, OnlineSort::Ping, "Lowest ping");
                    ui.selectable_value(&mut self.online_ui.sort, OnlineSort::Name, "Name");
                });
        });

        ui.add_space(Spacing::XS);

        // Row 3: Compact filter pills
        ui.horizontal_wrapped(|ui| {
            if filter_chip(ui, p, "Hide empty", self.online_ui.hide_empty).clicked() {
                self.online_ui.hide_empty = !self.online_ui.hide_empty;
            }
            if filter_chip(ui, p, "Hide full", self.online_ui.hide_full).clicked() {
                self.online_ui.hide_full = !self.online_ui.hide_full;
            }
            if filter_chip(ui, p, "No password", self.online_ui.hide_password).clicked() {
                self.online_ui.hide_password = !self.online_ui.hide_password;
            }
            if filter_chip(ui, p, "Have all content", self.online_ui.ready_only).clicked() {
                self.online_ui.ready_only = !self.online_ui.ready_only;
            }
        });

        if let Some(notice) = snap.online_notice {
            ui.add_space(Spacing::SM);
            callout(ui, p, StatusKind::Warning, "Online lobby notice", notice);
        }

        ui.add_space(Spacing::MD);

        if snap.online_servers.is_empty() {
            let cta = if snap.online_loading {
                None
            } else {
                Some("Refresh")
            };
            if empty_state(
                ui,
                p,
                if snap.online_loading {
                    "Fetching server list…"
                } else {
                    "No servers shown"
                },
                "Click Refresh to load the server list, or add a server by IP:HTTP_PORT.",
                cta,
            ) {
                actions.push(UiAction::RefreshOnline);
            }
            return;
        }

        // Rebuild filtered server indices + missing counts ONLY when servers, library, or filters change.
        let desired_key = OnlineCacheKey {
            online_generation: snap.online_generation,
            data_generation: snap.data_generation,
            state_generation: snap.state_generation,
            tab: self.online_ui.tab,
            sort: self.online_ui.sort,
            query: self.online_ui.query.clone(),
            hide_empty: self.online_ui.hide_empty,
            hide_full: self.online_ui.hide_full,
            hide_password: self.online_ui.hide_password,
            ready_only: self.online_ui.ready_only,
        };
        self.online_ui.sync_installed(snap);
        if self.online_ui.cache_key.as_ref() != Some(&desired_key) {
            let installed_cars = &self.online_ui.installed_cars;
            let installed_tracks = &self.online_ui.installed_tracks;
            let q = desired_key.query.trim().to_ascii_lowercase();

            self.online_ui.filtered_rows.clear();
            for (idx, s) in snap.online_servers.iter().enumerate() {
                if desired_key.tab == OnlineTab::Favourites
                    && !snap.favorite_servers.contains(&s.key())
                {
                    continue;
                }
                if desired_key.hide_empty && s.clients == 0 {
                    continue;
                }
                if desired_key.hide_full && s.max_clients > 0 && s.clients >= s.max_clients {
                    continue;
                }
                if desired_key.hide_password && s.password {
                    continue;
                }
                if !q.is_empty() && !s.search_haystack.contains(&q) {
                    continue;
                }
                let missing_cars = s
                    .cars
                    .iter()
                    .filter(|c| !installed_cars.contains(c.as_str()))
                    .count();
                let missing_track = usize::from(
                    !s.track_id.is_empty()
                        && !installed_tracks.contains(s.track_id.as_str())
                        && !installed_tracks.contains(s.track_raw.as_str()),
                );
                let missing_n = missing_cars + missing_track;
                if desired_key.ready_only && missing_n > 0 {
                    continue;
                }
                self.online_ui.filtered_rows.push((idx, missing_n));
            }
            match desired_key.sort {
                OnlineSort::Players => {
                    self.online_ui.filtered_rows.sort_unstable_by(|a, b| {
                        let sa = &snap.online_servers[a.0];
                        let sb = &snap.online_servers[b.0];
                        sb.clients
                            .cmp(&sa.clients)
                            .then_with(|| sa.name.cmp(&sb.name))
                    });
                }
                OnlineSort::Ping => {
                    self.online_ui.filtered_rows.sort_unstable_by(|a, b| {
                        let sa = &snap.online_servers[a.0];
                        let sb = &snap.online_servers[b.0];
                        sa.ping_ms
                            .unwrap_or(u32::MAX)
                            .cmp(&sb.ping_ms.unwrap_or(u32::MAX))
                            .then_with(|| sb.clients.cmp(&sa.clients))
                    });
                }
                OnlineSort::Name => {
                    self.online_ui.filtered_rows.sort_unstable_by(|a, b| {
                        let sa = &snap.online_servers[a.0];
                        let sb = &snap.online_servers[b.0];
                        sa.name
                            .to_ascii_lowercase()
                            .cmp(&sb.name.to_ascii_lowercase())
                    });
                }
            }
            self.online_ui.cache_key = Some(desired_key);
        }

        if self.online_ui.filtered_rows.is_empty() {
            if empty_state(
                ui,
                p,
                "No servers match your filters",
                "Try clearing search or filter toggles.",
                Some("Reset filters"),
            ) {
                self.online_ui.query.clear();
                self.online_ui.hide_empty = false;
                self.online_ui.hide_full = false;
                self.online_ui.hide_password = false;
                self.online_ui.ready_only = false;
            }
            return;
        }

        // Auto-select first filtered server if none selected or not visible
        let sel_visible = self.online_ui.selected_key.as_deref().is_some_and(|sel| {
            self.online_ui
                .filtered_rows
                .iter()
                .any(|&(idx, _)| snap.online_servers[idx].key() == sel)
        });
        if !sel_visible {
            let first_idx = self.online_ui.filtered_rows[0].0;
            self.online_ui.selected_key = Some(snap.online_servers[first_idx].key());
            self.online_ui.selected_car_id = None;
            self.online_ui.show_all_cars = false;
            self.online_ui.show_all_players = false;
        }

        let row_h = 62.0;
        let ping_col_w = 50.0;
        let right_col_w = 248.0;
        let col_gap = Spacing::SM;

        // Subtle column header
        ui.horizontal(|ui| {
            ui.add_space(Spacing::MD);
            ui.allocate_ui_with_layout(
                Vec2::new(ping_col_w, 16.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.label(
                        RichText::new("PING")
                            .font(FontId::new(TypeScale::CAPTION, semibold_family()))
                            .color(p.text_muted),
                    );
                },
            );
            ui.add_space(col_gap);
            ui.label(
                RichText::new("SERVER · TRACK")
                    .font(FontId::new(TypeScale::CAPTION, semibold_family()))
                    .color(p.text_muted),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(Spacing::MD);
                ui.label(
                    RichText::new("PLAYERS · STATUS")
                        .font(FontId::new(TypeScale::CAPTION, semibold_family()))
                        .color(p.text_muted),
                );
            });
        });
        ui.add_space(Spacing::XS);

        ScrollArea::vertical().auto_shrink([false; 2]).show_rows(
            ui,
            row_h,
            self.online_ui.filtered_rows.len(),
            |ui, range| {
                self.last_visible_items = range.len();
                for row_i in range {
                    let (srv_idx, missing_n) = self.online_ui.filtered_rows[row_i];
                    let srv = &snap.online_servers[srv_idx];
                    let key = srv.key();
                    let is_selected = self.online_ui.selected_key.as_deref() == Some(key.as_str());
                    let is_fav = snap.favorite_servers.contains(&key);

                    let card_h = row_h - Spacing::SM;
                    let avail_w = ui.available_width();
                    let (card_rect, card_resp) =
                        ui.allocate_exact_size(Vec2::new(avail_w, card_h), Sense::click());

                    let bg = if is_selected {
                        p.accent_subtle
                    } else if card_resp.hovered() {
                        p.bg_elevated
                    } else {
                        p.bg_surface
                    };
                    let stroke = if is_selected {
                        Stroke::new(1.5, p.focus_ring)
                    } else {
                        Stroke::new(1.0, p.border_subtle)
                    };
                    let meta_color = if is_selected {
                        p.text_secondary
                    } else {
                        p.text_muted
                    };

                    ui.painter()
                        .rect_filled(card_rect, CornerRadius::same(Radius::MD), bg);
                    ui.painter().rect_stroke(
                        card_rect,
                        CornerRadius::same(Radius::MD),
                        stroke,
                        egui::StrokeKind::Inside,
                    );

                    let inner = card_rect.shrink2(Vec2::new(Spacing::MD, Spacing::SM));
                    let mid_w =
                        (inner.width() - ping_col_w - right_col_w - col_gap * 2.0).max(80.0);

                    // Left: Ping column (fixed width)
                    let ping_rect =
                        egui::Rect::from_min_size(inner.min, Vec2::new(ping_col_w, inner.height()));
                    let mut ping_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(ping_rect)
                            .layout(Layout::left_to_right(Align::Center)),
                    );
                    let ping_str = srv
                        .ping_ms
                        .map(|ms| format!("{ms} ms"))
                        .unwrap_or_else(|| "—".into());
                    ping_ui.label(
                        RichText::new(ping_str)
                            .font(TypeScale::mono_caption())
                            .color(meta_color),
                    );

                    // Middle: Server name + Track/CSP subtitle (strictly bounded & truncated)
                    let mid_rect = egui::Rect::from_min_size(
                        egui::Pos2::new(ping_rect.right() + col_gap, inner.top()),
                        Vec2::new(mid_w, inner.height()),
                    );
                    let mut mid_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(mid_rect)
                            .layout(Layout::top_down(Align::LEFT)),
                    );
                    mid_ui.set_clip_rect(mid_rect.intersect(ui.clip_rect()));
                    mid_ui.add(
                        egui::Label::new(
                            RichText::new(&srv.name)
                                .font(FontId::new(TypeScale::BODY, semibold_family()))
                                .color(p.text_primary),
                        )
                        .truncate(),
                    );
                    mid_ui.add_space(2.0);
                    let track_label = self
                        .online_ui
                        .track_idx_by_id
                        .get(&srv.track_id)
                        .map(|&i| {
                            let t = &snap.tracks[i];
                            if !srv.layout_id.is_empty() {
                                if let Some(l) = t.layouts.iter().find(|l| l.id == srv.layout_id) {
                                    if l.name.eq_ignore_ascii_case(&t.name) {
                                        t.name.clone()
                                    } else {
                                        format!("{} · {}", t.name, l.name)
                                    }
                                } else {
                                    format!("{} · {}", t.name, srv.layout_id)
                                }
                            } else {
                                t.name.clone()
                            }
                        })
                        .unwrap_or_else(|| {
                            if srv.layout_id.is_empty() {
                                srv.track_id.clone()
                            } else {
                                format!("{} · {}", srv.track_id, srv.layout_id)
                            }
                        });
                    let csp_str = srv.min_csp.map(|v| format!("CSP {v}+")).unwrap_or_default();
                    mid_ui.add(
                        egui::Label::new(
                            RichText::new(join_meta(&[&track_label, &csp_str]))
                                .font(TypeScale::caption())
                                .color(meta_color),
                        )
                        .truncate(),
                    );

                    // Right: PW + Players + Status badge + Per-server Refresh + Favourite
                    let right_rect = egui::Rect::from_min_size(
                        egui::Pos2::new(inner.right() - right_col_w, inner.top()),
                        Vec2::new(right_col_w, inner.height()),
                    );
                    let mut right_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(right_rect)
                            .layout(Layout::right_to_left(Align::Center)),
                    );
                    right_ui.set_clip_rect(right_rect.intersect(ui.clip_rect()));
                    right_ui.spacing_mut().item_spacing.x = 5.0;
                    let mut row_btn_clicked = false;
                    if button(
                        &mut right_ui,
                        p,
                        ButtonVariant::Subtle,
                        if is_fav { "★" } else { "☆" },
                        true,
                        false,
                    )
                    .on_hover_text("Toggle favourite")
                    .clicked()
                    {
                        row_btn_clicked = true;
                        actions.push(UiAction::ToggleFavoriteServer(key.clone()));
                    }

                    if button(&mut right_ui, p, ButtonVariant::Subtle, "↻", true, false)
                        .on_hover_text("Refresh this server")
                        .clicked()
                    {
                        row_btn_clicked = true;
                        self.online_ui.selected_key = Some(key.clone());
                        self.online_ui.last_inspected_key = Some(key.clone());
                        actions.push(UiAction::InspectServer {
                            ip: srv.ip.clone(),
                            cport: srv.cport,
                        });
                    }

                    if missing_n == 0 {
                        status_badge(&mut right_ui, p, StatusKind::Success, "Ready");
                    } else {
                        status_badge(
                            &mut right_ui,
                            p,
                            StatusKind::Warning,
                            &format!("Missing {missing_n}"),
                        );
                    }

                    right_ui.label(
                        RichText::new(format!("{}/{}", srv.clients, srv.max_clients))
                            .font(TypeScale::mono_caption())
                            .color(p.text_secondary),
                    );

                    if srv.password {
                        let (lrect, lresp) =
                            right_ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                        crate::icons::paint_lock(right_ui.painter(), lrect.center(), meta_color);
                        lresp.on_hover_text("Password required");
                    }

                    if card_resp.clicked() && !row_btn_clicked {
                        self.online_ui.selected_key = Some(key);
                        self.online_ui.selected_car_id = None;
                        self.online_ui.show_all_cars = false;
                        self.online_ui.show_all_players = false;
                    }
                    ui.add_space(Spacing::SM);
                }
            },
        );
    }

    pub(super) fn show_online_detail<'a, F>(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        motion: Motion,
        snap: &UiSnapshot<'a>,
        get_thumb: &mut F,
        actions: &mut Vec<UiAction>,
    ) where
        F: FnMut(&Path) -> Option<TextureHandle>,
    {
        self.online_ui.sync_installed(snap);
        let Some(sel_idx) = self.online_ui.resolve_selected_index(snap) else {
            let _ = empty_state(
                ui,
                p,
                "No server selected",
                "Click a server from the list to inspect its track, cars, and live players.",
                None,
            );
            return;
        };
        let srv = &snap.online_servers[sel_idx];

        let key = srv.key();
        // Trigger on-demand live `/JSON|` fetch whenever a new server is selected.
        if self.online_ui.last_inspected_key.as_deref() != Some(key.as_str()) {
            self.online_ui.last_inspected_key = Some(key.clone());
            actions.push(UiAction::InspectServer {
                ip: srv.ip.clone(),
                cport: srv.cport,
            });
        }

        let live = snap.server_details.filter(|d| d.server_key == key);
        let check = check_missing_content(
            srv,
            &self.online_ui.installed_cars,
            &self.online_ui.installed_tracks,
        );
        let track_obj = self
            .online_ui
            .track_idx_by_id
            .get(&srv.track_id)
            .map(|&i| &snap.tracks[i]);

        // 1. Track Hero 16:9 Preview with broadcast scrim, track outline overlay, and track/weather caption
        let track_preview = track_obj.and_then(|t| {
            if !srv.layout_id.is_empty() {
                t.layouts
                    .iter()
                    .find(|l| l.id == srv.layout_id)
                    .and_then(|l| l.preview.as_deref())
                    .or(t.preview.as_deref())
            } else {
                t.preview.as_deref()
            }
        });
        let track_outline = track_obj.and_then(|t| {
            if !srv.layout_id.is_empty() {
                t.layouts
                    .iter()
                    .find(|l| l.id == srv.layout_id)
                    .and_then(|l| l.outline.as_deref())
                    .or(t.outline.as_deref())
            } else {
                t.outline.as_deref()
            }
        });
        let track_display = track_obj
            .map(|t| t.name.as_str())
            .unwrap_or(srv.track_id.as_str());
        let w = ui.available_width();
        let h = (w * 9.0 / 16.0).round();
        let (hero_rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
        let hero_tex = track_preview.and_then(&mut *get_thumb);
        paint_image_or_placeholder(
            ui,
            p,
            motion,
            Id::new(("online_hero", &key)),
            hero_rect,
            CornerRadius::same(Radius::LG),
            hero_tex.as_ref(),
        );

        // Smooth bottom dark gradient scrim (only over an actual track photo so placeholders stay clean).
        let painter = ui.painter();
        if hero_tex.is_some() {
            let scrim_steps = 24;
            let scrim_top = hero_rect.top() + hero_rect.height() * 0.45;
            let step_h = (hero_rect.bottom() - scrim_top) / scrim_steps as f32;
            for i in 0..scrim_steps {
                let t = (i + 1) as f32 / scrim_steps as f32;
                let alpha = (t * t * 210.0) as u8;
                let y0 = scrim_top + i as f32 * step_h;
                let y1 = if i + 1 == scrim_steps {
                    hero_rect.bottom()
                } else {
                    y0 + step_h + 0.5
                };
                let band = egui::Rect::from_min_max(
                    egui::Pos2::new(hero_rect.left(), y0),
                    egui::Pos2::new(hero_rect.right(), y1),
                );
                let cr = if i + 1 == scrim_steps {
                    CornerRadius {
                        nw: 0,
                        ne: 0,
                        sw: Radius::LG,
                        se: Radius::LG,
                    }
                } else {
                    CornerRadius::ZERO
                };
                painter.rect_filled(band, cr, Color32::from_black_alpha(alpha));
            }
        }

        // Circuit outline silhouette in top-right corner of the hero.
        if let Some(outline_tex) = track_outline.and_then(&mut *get_thumb) {
            let max_box = (hero_rect.height() * 0.42).clamp(48.0, 92.0);
            let tsize = outline_tex.size_vec2();
            let aspect = if tsize.y > 0.0 {
                tsize.x / tsize.y
            } else {
                1.0
            };
            let (ow, oh) = if aspect >= 1.0 {
                (max_box, (max_box / aspect).max(20.0))
            } else {
                ((max_box * aspect).max(20.0), max_box)
            };
            let pad = 10.0;
            let orect = egui::Rect::from_min_size(
                egui::Pos2::new(hero_rect.right() - ow - pad, hero_rect.top() + pad),
                Vec2::new(ow, oh),
            );
            painter.rect_filled(
                orect.expand(5.0),
                CornerRadius::same(Radius::MD),
                Color32::from_black_alpha(115),
            );
            painter.image(
                outline_tex.id(),
                orect,
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
                Color32::from_rgba_unmultiplied(245, 248, 255, 220),
            );
        }

        // Bottom-left track & weather overlay inside hero (resolve installed layout name).
        let layout_display = track_obj.and_then(|t| {
            t.layouts
                .iter()
                .find(|l| l.id == srv.layout_id)
                .map(|l| l.name.as_str())
        });
        let hero_caption = if srv.layout_id.is_empty() {
            track_display.to_string()
        } else if let Some(lname) = layout_display {
            if lname.eq_ignore_ascii_case(track_display) {
                track_display.to_string()
            } else {
                format!("{track_display} · {lname}")
            }
        } else {
            format!("{track_display} · {}", srv.layout_id)
        };
        let weather_line = live
            .and_then(|d| d.weather_summary.as_deref())
            .unwrap_or("");
        let text_x = hero_rect.left() + 14.0;
        let bottom_y = hero_rect.bottom() - 12.0;
        if !weather_line.is_empty() {
            painter.text(
                egui::Pos2::new(text_x, bottom_y - 16.0),
                egui::Align2::LEFT_BOTTOM,
                &hero_caption,
                FontId::new(TypeScale::SUBHEAD, semibold_family()),
                Color32::from_rgb(245, 248, 255),
            );
            painter.text(
                egui::Pos2::new(text_x, bottom_y),
                egui::Align2::LEFT_BOTTOM,
                weather_line,
                TypeScale::caption(),
                Color32::from_rgba_unmultiplied(215, 224, 240, 230),
            );
        } else {
            painter.text(
                egui::Pos2::new(text_x, bottom_y),
                egui::Align2::LEFT_BOTTOM,
                &hero_caption,
                FontId::new(TypeScale::SUBHEAD, semibold_family()),
                Color32::from_rgb(245, 248, 255),
            );
        }
        painter.rect_stroke(
            hero_rect,
            CornerRadius::same(Radius::LG),
            Stroke::new(1.0, p.border_subtle),
            egui::StrokeKind::Inside,
        );

        // 2. Title + CSP / Extended Physics / Readiness badges
        ui.add_space(Spacing::MD);
        ui.label(
            RichText::new(&srv.name)
                .font(FontId::new(TypeScale::TITLE, semibold_family()))
                .color(p.text_primary),
        );
        ui.add_space(Spacing::XS);
        let missing_total = check.missing_cars.len() + usize::from(check.missing_track.is_some());
        ui.horizontal_wrapped(|ui| {
            if check.ready {
                status_badge(ui, p, StatusKind::Success, "Ready to join");
            } else {
                status_badge(
                    ui,
                    p,
                    StatusKind::Warning,
                    &format!("Missing {missing_total}"),
                );
            }
            if let Some(min_csp) = srv.min_csp {
                status_badge(ui, p, StatusKind::Info, &format!("CSP {min_csp}+"));
            }
            if live.is_some_and(|d| d.extended_physics) {
                status_badge(ui, p, StatusKind::Info, "Extended Physics");
            }
        });

        // Aggregate live slot counts per model if `/JSON|` loaded (needed for pinned Join bar)
        let mut slot_counts: HashMap<&str, (usize, usize)> = HashMap::new();
        if let Some(details) = live {
            for slot in &details.slots {
                let entry = slot_counts.entry(slot.model.as_str()).or_insert((0, 0));
                entry.1 += 1;
                if !slot.connected {
                    entry.0 += 1;
                }
            }
        }

        let available_cars: Vec<&String> = srv
            .cars
            .iter()
            .filter(|c| self.online_ui.installed_cars.contains(c.as_str()))
            .collect();
        let has_free = |cid: &str| {
            slot_counts
                .get(cid)
                .map(|(free, _)| *free > 0)
                .unwrap_or(true)
        };
        // Auto-select an installed car that actually has a free slot when live data is present.
        if self.online_ui.selected_car_id.as_deref().is_none_or(|cid| {
            !available_cars.iter().any(|c| c.as_str() == cid)
                || (!has_free(cid) && available_cars.iter().any(|c| has_free(c.as_str())))
        }) {
            self.online_ui.selected_car_id = available_cars
                .iter()
                .find(|c| has_free(c.as_str()))
                .or_else(|| available_cars.first())
                .map(|s| (*s).clone());
        }

        // 3. Pinned Primary Join Bar (always visible right at the top of the detail panel)
        ui.add_space(Spacing::MD);
        let game_running = matches!(snap.drive_status, DriveStatus::Running);
        if !check.ready {
            let reason = if missing_total == 1 {
                "Missing 1 required item".to_string()
            } else {
                format!("Missing {missing_total} required items")
            };
            ui.horizontal_wrapped(|ui| {
                let resp = button(ui, p, ButtonVariant::Primary, "Join server", false, false);
                resp.on_disabled_hover_text(&reason);
                ui.label(
                    RichText::new(&reason)
                        .font(TypeScale::caption())
                        .color(p.status_warning),
                );
            });
            ui.add_space(Spacing::SM);
            let mut parts = Vec::new();
            if let Some(t) = &check.missing_track {
                parts.push(format!("Track: {t}"));
            }
            if !check.missing_cars.is_empty() {
                let preview_list = if check.missing_cars.len() > 6 {
                    format!(
                        "{} (+{} more)",
                        check.missing_cars[..6].join(", "),
                        check.missing_cars.len() - 6
                    )
                } else {
                    check.missing_cars.join(", ")
                };
                parts.push(format!("Cars: {preview_list}"));
            }
            callout(
                ui,
                p,
                StatusKind::Warning,
                "Missing required content",
                &parts.join("\n"),
            );
            if let Some(links) = live.map(|d| &d.download_links).filter(|l| !l.is_empty()) {
                ui.add_space(Spacing::SM);
                ui.horizontal_wrapped(|ui| {
                    for (label, url) in links.iter().take(6) {
                        if button(
                            ui,
                            p,
                            ButtonVariant::Secondary,
                            &format!("Download {label} ↗"),
                            true,
                            false,
                        )
                        .clicked()
                        {
                            actions.push(UiAction::OpenUrl(url.clone()));
                        }
                    }
                });
            }
        } else if let Some(car_id) = self.online_ui.selected_car_id.clone() {
            let selected_has_slot = has_free(&car_id);
            let skins = self
                .online_ui
                .car_idx_by_id
                .get(&car_id)
                .map(|&i| snap.cars[i].skins.as_slice())
                .unwrap_or(&[]);
            if self
                .online_ui
                .selected_skin_id
                .as_deref()
                .is_none_or(|sid| !skins.iter().any(|s| s.id == sid))
            {
                self.online_ui.selected_skin_id = skins.first().map(|s| s.id.clone());
            }
            ui.horizontal_wrapped(|ui| {
                let join_label = if game_running {
                    "Game running…"
                } else if selected_has_slot {
                    "Join server"
                } else {
                    "No free slots for car"
                };
                if button(
                    ui,
                    p,
                    ButtonVariant::Primary,
                    join_label,
                    selected_has_slot && !game_running,
                    false,
                )
                .clicked()
                {
                    actions.push(UiAction::JoinServer {
                        server: Box::new(srv.clone()),
                        car_id,
                        skin_id: self.online_ui.selected_skin_id.clone().unwrap_or_default(),
                        password: self.online_ui.password_input.clone(),
                        extended_physics: live.is_some_and(|d| d.extended_physics),
                        csp_features: live.and_then(|d| d.csp_features.clone()),
                    });
                }
                if !skins.is_empty() {
                    let cur_skin_name = self
                        .online_ui
                        .selected_skin_id
                        .as_deref()
                        .and_then(|sid| skins.iter().find(|s| s.id == sid))
                        .map(|s| s.name.as_str())
                        .unwrap_or("Default skin");
                    egui::ComboBox::from_id_salt("online_skin_pick")
                        .width(156.0)
                        .selected_text(cur_skin_name)
                        .show_ui(ui, |ui| {
                            for sk in skins {
                                let selected = self.online_ui.selected_skin_id.as_deref()
                                    == Some(sk.id.as_str());
                                if ui.selectable_label(selected, &sk.name).clicked() {
                                    self.online_ui.selected_skin_id = Some(sk.id.clone());
                                }
                            }
                        });
                }
                if srv.password {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.online_ui.password_input)
                            .password(true)
                            .desired_width(140.0)
                            .hint_text("Server password"),
                    );
                }
            });
        }

        // Secondary action buttons row
        ui.add_space(Spacing::SM);
        let is_fav = snap.favorite_servers.contains(&key);
        ui.horizontal_wrapped(|ui| {
            if button(
                ui,
                p,
                ButtonVariant::Secondary,
                if is_fav {
                    "★ Favourited"
                } else {
                    "☆ Favourite"
                },
                true,
                false,
            )
            .clicked()
            {
                actions.push(UiAction::ToggleFavoriteServer(key.clone()));
            }
            if button(ui, p, ButtonVariant::Secondary, "Copy IP", true, false).clicked() {
                actions.push(UiAction::CopyText(key.clone()));
            }
            if button(
                ui,
                p,
                ButtonVariant::Subtle,
                if snap.server_details_loading {
                    "Loading live info…"
                } else {
                    "Refresh info"
                },
                !snap.server_details_loading,
                false,
            )
            .clicked()
            {
                actions.push(UiAction::InspectServer {
                    ip: srv.ip.clone(),
                    cport: srv.cport,
                });
            }
        });

        if let Some(desc) = live
            .and_then(|d| d.description.as_deref())
            .filter(|s| !s.is_empty())
        {
            ui.add_space(Spacing::SM);
            egui::Frame::NONE
                .fill(p.bg_canvas)
                .stroke(Stroke::new(1.0, p.border_subtle))
                .corner_radius(CornerRadius::same(Radius::MD))
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let shown = if desc.chars().count() > 260 {
                        let cut: String = desc.chars().take(260).collect();
                        format!("{cut}…")
                    } else {
                        desc.to_string()
                    };
                    ui.label(
                        RichText::new(shown)
                            .font(TypeScale::caption())
                            .color(p.text_secondary),
                    );
                });
        }

        // 4. Server Info 2-column stats grid
        ui.add_space(Spacing::MD);
        let ping_val = live
            .and_then(|d| d.ping_ms)
            .or(srv.ping_ms)
            .map(|ms| format!("{ms} ms"))
            .unwrap_or_else(|| "—".into());
        let time_val = format_time_left(srv.time_left_secs);
        let stats: Vec<(&str, String)> = [
            ("Players", format!("{} / {}", srv.clients, srv.max_clients)),
            ("Ping", ping_val),
            (
                "Password",
                if srv.password {
                    "Required".into()
                } else {
                    "Open".into()
                },
            ),
            ("Time left", time_val),
            ("Region", srv.country.clone()),
            ("Address", format!("{}:{}", srv.ip, srv.port)),
        ]
        .into_iter()
        .filter(|(_, v)| !v.is_empty())
        .collect();

        let gap = Spacing::SM;
        let col_w = ((ui.available_width() - gap) / 2.0).max(140.0);
        for pair in stats.chunks(2) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (label, val) in pair {
                    egui::Frame::NONE
                        .fill(p.bg_canvas)
                        .stroke(Stroke::new(1.0, p.border_subtle))
                        .corner_radius(CornerRadius::same(Radius::MD))
                        .inner_margin(Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.set_width(col_w - 24.0);
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(*label)
                                        .font(TypeScale::caption())
                                        .color(p.text_muted),
                                );
                                ui.add_space(2.0);
                                ui.label(
                                    RichText::new(val)
                                        .font(FontId::new(TypeScale::BODY, semibold_family()))
                                        .color(p.text_primary),
                                );
                            });
                        });
                }
            });
            ui.add_space(gap);
        }

        // 5. Cars on Server (installed cars with free slots on top, sorted by most free slots)
        if !srv.cars.is_empty() {
            ui.add_space(Spacing::LG);
            let avail_count = srv
                .cars
                .iter()
                .filter(|cid| {
                    self.online_ui.installed_cars.contains(cid.as_str()) && has_free(cid.as_str())
                })
                .count();
            let header = if live.is_some() {
                format!("Cars ({} · {avail_count} available)", srv.cars.len())
            } else {
                format!("Cars ({})", srv.cars.len())
            };
            ui.label(
                RichText::new(header)
                    .font(FontId::new(TypeScale::SUBHEAD, semibold_family()))
                    .color(p.text_primary),
            );
            ui.add_space(Spacing::SM);

            // Show installed cars with free slots first (most free slots first), then full, then missing.
            let mut sorted_cars: Vec<&String> = srv.cars.iter().collect();
            sorted_cars.sort_by_key(|cid| {
                let installed = self.online_ui.installed_cars.contains(cid.as_str());
                let free_count = slot_counts
                    .get(cid.as_str())
                    .map(|(free, _)| *free)
                    .unwrap_or(1);
                let tier = match (installed, free_count > 0) {
                    (true, true) => 0u8,
                    (true, false) => 1u8,
                    (false, _) => 2u8,
                };
                (tier, std::cmp::Reverse(free_count))
            });

            let visible_cars = if self.online_ui.show_all_cars {
                sorted_cars.len()
            } else {
                sorted_cars.len().min(8)
            };

            for cid in &sorted_cars[..visible_cars] {
                let car_obj = self
                    .online_ui
                    .car_idx_by_id
                    .get(cid.as_str())
                    .map(|&i| &snap.cars[i]);
                let is_installed = car_obj.is_some();
                let is_free = has_free(cid.as_str());
                let is_picked = self.online_ui.selected_car_id.as_deref() == Some(cid.as_str());

                let card_bg = if is_picked {
                    p.accent_subtle
                } else {
                    p.bg_canvas
                };
                let card_stroke = if is_picked {
                    Stroke::new(1.5, p.focus_ring)
                } else {
                    Stroke::new(1.0, p.border_subtle)
                };

                let card_w = ui.available_width();
                let (crect, cresp) = ui.allocate_exact_size(
                    Vec2::new(card_w, 50.0),
                    if is_installed && is_free {
                        Sense::click()
                    } else {
                        Sense::hover()
                    },
                );
                let cbg = if is_picked {
                    p.accent_subtle
                } else if is_installed && is_free && cresp.hovered() {
                    p.bg_elevated
                } else {
                    card_bg
                };
                ui.painter()
                    .rect_filled(crect, CornerRadius::same(Radius::MD), cbg);
                ui.painter().rect_stroke(
                    crect,
                    CornerRadius::same(Radius::MD),
                    card_stroke,
                    egui::StrokeKind::Inside,
                );

                let cinner = crect.shrink2(Vec2::new(8.0, 7.0));
                let thumb_w = 64.0;
                let badge_w = 96.0;
                let gap = Spacing::SM;
                let text_w = (cinner.width() - thumb_w - badge_w - gap * 2.0).max(60.0);

                let trect =
                    egui::Rect::from_min_size(cinner.min, Vec2::new(thumb_w, cinner.height()));
                let ctex = car_obj
                    .and_then(|c| c.preview.as_deref())
                    .and_then(&mut *get_thumb);
                paint_image_or_placeholder(
                    ui,
                    p,
                    motion,
                    Id::new(("online_car", &key, cid)),
                    trect,
                    CornerRadius::same(Radius::SM),
                    ctex.as_ref(),
                );

                let text_rect = egui::Rect::from_min_size(
                    egui::Pos2::new(trect.right() + gap, cinner.top()),
                    Vec2::new(text_w, cinner.height()),
                );
                let mut text_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(text_rect)
                        .layout(Layout::top_down(Align::LEFT)),
                );
                text_ui.set_clip_rect(text_rect.intersect(ui.clip_rect()));
                text_ui.add(
                    egui::Label::new(
                        RichText::new(car_obj.map(|c| c.name.as_str()).unwrap_or(cid))
                            .font(FontId::new(TypeScale::BODY, semibold_family()))
                            .color(p.text_primary),
                    )
                    .truncate(),
                );
                let slots_txt = slot_counts
                    .get(cid.as_str())
                    .map(|(free, total)| format!("{free}/{total} free"))
                    .unwrap_or_default();
                let sub = if is_installed {
                    join_meta(&[cid, &slots_txt])
                } else {
                    join_meta(&["Not installed", &slots_txt])
                };
                text_ui.add(
                    egui::Label::new(RichText::new(sub).font(TypeScale::caption()).color(
                        if is_picked {
                            p.text_secondary
                        } else {
                            p.text_muted
                        },
                    ))
                    .truncate(),
                );

                let badge_rect = egui::Rect::from_min_size(
                    egui::Pos2::new(cinner.right() - badge_w, cinner.top()),
                    Vec2::new(badge_w, cinner.height()),
                );
                let mut badge_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(badge_rect)
                        .layout(Layout::right_to_left(Align::Center)),
                );
                if !is_installed {
                    status_badge(&mut badge_ui, p, StatusKind::Warning, "Missing");
                } else if !is_free {
                    status_badge(&mut badge_ui, p, StatusKind::Warning, "Full");
                } else {
                    status_badge(
                        &mut badge_ui,
                        p,
                        StatusKind::Success,
                        if is_picked { "Selected" } else { "Available" },
                    );
                }

                if is_installed && is_free && cresp.clicked() {
                    self.online_ui.selected_car_id = Some((*cid).clone());
                }
                ui.add_space(Spacing::XS);
            }

            if srv.cars.len() > 8 {
                let lbl = if self.online_ui.show_all_cars {
                    "Show fewer cars".into()
                } else {
                    format!("Show all {} cars", srv.cars.len())
                };
                if button(ui, p, ButtonVariant::Subtle, &lbl, true, false).clicked() {
                    self.online_ui.show_all_cars = !self.online_ui.show_all_cars;
                }
            }
        }

        // 7. Live Connected Players (from `/JSON|`)
        ui.add_space(Spacing::LG);
        if let Some(details) = live {
            if let Some(err) = &details.error {
                ui.label(
                    RichText::new(err)
                        .font(TypeScale::caption())
                        .color(p.text_muted),
                );
            } else {
                let connected: Vec<_> = details.slots.iter().filter(|s| s.connected).collect();
                ui.label(
                    RichText::new(format!("Connected players ({})", connected.len()))
                        .font(FontId::new(TypeScale::SUBHEAD, semibold_family()))
                        .color(p.text_primary),
                );
                ui.add_space(Spacing::XS);
                if connected.is_empty() {
                    ui.label(
                        RichText::new("No drivers currently on track.")
                            .font(TypeScale::caption())
                            .color(p.text_muted),
                    );
                } else {
                    let visible = if self.online_ui.show_all_players {
                        connected.len()
                    } else {
                        connected.len().min(12)
                    };
                    for pl in &connected[..visible] {
                        let car_name = snap
                            .cars
                            .iter()
                            .find(|c| c.id == pl.model)
                            .map(|c| c.name.as_str())
                            .unwrap_or(pl.model.as_str());
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(if pl.driver_name.is_empty() {
                                    "Driver"
                                } else {
                                    pl.driver_name.as_str()
                                })
                                .font(FontId::new(TypeScale::BODY, semibold_family()))
                                .color(p.text_primary),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(
                                    RichText::new(car_name)
                                        .font(TypeScale::caption())
                                        .color(p.text_secondary),
                                );
                            });
                        });
                    }
                    if connected.len() > 12 {
                        let lbl = if self.online_ui.show_all_players {
                            "Show fewer players".into()
                        } else {
                            format!("Show all {} players", connected.len())
                        };
                        if button(ui, p, ButtonVariant::Subtle, &lbl, true, false).clicked() {
                            self.online_ui.show_all_players = !self.online_ui.show_all_players;
                        }
                    }
                }
            }
        } else if snap.server_details_loading {
            ui.label(
                RichText::new("Loading live players & slot availability…")
                    .font(TypeScale::caption())
                    .color(p.text_muted),
            );
        }
    }
}

fn format_time_left(secs: u64) -> String {
    if secs == 0 {
        return String::new();
    }
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if h > 0 {
        format!("{h}h {m:02}m")
    } else {
        format!("{m}:{s:02}")
    }
}
