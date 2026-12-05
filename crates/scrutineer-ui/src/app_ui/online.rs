use std::collections::HashSet;

use egui::{Align, CornerRadius, FontId, Layout, Margin, RichText, ScrollArea, Stroke, Ui};
use scrutineer_online::{ServerInfo, check_missing_content};

use crate::components::{
    ButtonVariant, StatusKind, button, callout, empty_state, filter_chip, status_badge,
};
use crate::fonts::semibold_family;
use crate::theme::{Palette, Radius, Spacing, TypeScale};

use super::{ScrutineerUi, UiAction, UiSnapshot};

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum OnlineTab {
    #[default]
    All,
    Favourites,
}

#[derive(Default)]
pub struct OnlineUiState {
    pub tab: OnlineTab,
    pub query: String,
    pub hide_empty: bool,
    pub hide_full: bool,
    pub hide_password: bool,
    pub ready_only: bool,
    pub direct_addr: String,
    pub selected_key: Option<String>,
    pub selected_car_idx: usize,
    pub password_input: String,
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

        // Top bar: tabs + refresh + direct IP:port add
        ui.horizontal_wrapped(|ui| {
            if filter_chip(
                ui,
                p,
                &format!("All ({})", snap.online_servers.len()),
                self.online_ui.tab == OnlineTab::All,
            )
            .clicked()
            {
                self.online_ui.tab = OnlineTab::All;
            }
            if filter_chip(
                ui,
                p,
                &format!("★ Favourites ({})", snap.favorite_servers.len()),
                self.online_ui.tab == OnlineTab::Favourites,
            )
            .clicked()
            {
                self.online_ui.tab = OnlineTab::Favourites;
            }

            if button(
                ui,
                p,
                ButtonVariant::Secondary,
                if snap.online_loading {
                    "Refreshing…"
                } else {
                    "Refresh"
                },
                !snap.online_loading,
                false,
            )
            .clicked()
            {
                actions.push(UiAction::RefreshOnline);
            }

            ui.separator();
            ui.add(
                egui::TextEdit::singleline(&mut self.online_ui.direct_addr)
                    .desired_width(180.0)
                    .hint_text("ip:http_port (e.g. 1.2.3.4:8081)"),
            );
            if button(
                ui,
                p,
                ButtonVariant::Secondary,
                "Add server",
                !self.online_ui.direct_addr.trim().is_empty(),
                false,
            )
            .clicked()
            {
                actions.push(UiAction::ProbeDirectServer(
                    self.online_ui.direct_addr.trim().to_string(),
                ));
                self.online_ui.direct_addr.clear();
            }
        });

        ui.add_space(Spacing::SM);

        // Search & filter chips
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.online_ui.query)
                    .desired_width(240.0)
                    .hint_text("Search servers, tracks, cars…"),
            );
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

        let installed_cars: HashSet<&str> = snap.cars.iter().map(|c| c.id.as_str()).collect();
        let installed_tracks: HashSet<&str> = snap.tracks.iter().map(|t| t.id.as_str()).collect();
        let q = self.online_ui.query.trim().to_ascii_lowercase();

        let filtered: Vec<(&ServerInfo, scrutineer_online::ContentCheck)> = snap
            .online_servers
            .iter()
            .filter(|s| {
                if self.online_ui.tab == OnlineTab::Favourites
                    && !snap.favorite_servers.contains(&s.key())
                {
                    return false;
                }
                if self.online_ui.hide_empty && s.clients == 0 {
                    return false;
                }
                if self.online_ui.hide_full && s.max_clients > 0 && s.clients >= s.max_clients {
                    return false;
                }
                if self.online_ui.hide_password && s.password {
                    return false;
                }
                if !q.is_empty()
                    && !s.name.to_ascii_lowercase().contains(&q)
                    && !s.track_raw.to_ascii_lowercase().contains(&q)
                    && !s.cars.iter().any(|c| c.to_ascii_lowercase().contains(&q))
                {
                    return false;
                }
                true
            })
            .map(|s| {
                let check = check_missing_content(s, &installed_cars, &installed_tracks);
                (s, check)
            })
            .filter(|(_, check)| !self.online_ui.ready_only || check.ready)
            .collect();

        if filtered.is_empty() {
            let msg = if snap.online_loading {
                "Fetching server list…"
            } else if snap.online_servers.is_empty() {
                "Click Refresh to load the server list, or add a server by IP:HTTP_PORT."
            } else {
                "No servers match your current filters."
            };
            if empty_state(ui, p, "No servers shown", msg, Some("Refresh")) {
                actions.push(UiAction::RefreshOnline);
            }
            return;
        }

        // Virtualized server table
        let row_h = 44.0;
        let selected_key = self.online_ui.selected_key.clone();
        let table_h = (ui.available_height() - 190.0).max(200.0);

        ScrollArea::vertical()
            .max_height(table_h)
            .auto_shrink([false; 2])
            .show_rows(ui, row_h, filtered.len(), |ui, range| {
                for i in range {
                    let (srv, check) = &filtered[i];
                    let key = srv.key();
                    let is_sel = selected_key.as_deref() == Some(key.as_str());
                    let is_fav = snap.favorite_servers.contains(&key);

                    let fill = if is_sel {
                        p.accent_subtle
                    } else {
                        p.bg_surface
                    };
                    let stroke = if is_sel {
                        Stroke::new(1.2, p.focus_ring)
                    } else {
                        Stroke::new(1.0, p.border_subtle)
                    };

                    let resp = egui::Frame::NONE
                        .fill(fill)
                        .stroke(stroke)
                        .corner_radius(CornerRadius::same(Radius::MD))
                        .inner_margin(Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.horizontal(|ui| {
                                let ping_txt = srv
                                    .ping_ms
                                    .map(|ms| format!("{ms:>3} ms"))
                                    .unwrap_or_else(|| "  —   ".into());
                                ui.label(
                                    RichText::new(ping_txt)
                                        .font(TypeScale::mono_caption())
                                        .color(p.text_secondary),
                                );
                                ui.label(
                                    RichText::new(&srv.name)
                                        .font(FontId::new(TypeScale::BODY, semibold_family()))
                                        .color(p.text_primary),
                                );
                                ui.label(
                                    RichText::new(&srv.track_raw)
                                        .font(TypeScale::caption())
                                        .color(p.text_secondary),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if button(
                                        ui,
                                        p,
                                        ButtonVariant::Subtle,
                                        if is_fav { "★" } else { "☆" },
                                        true,
                                        false,
                                    )
                                    .clicked()
                                    {
                                        actions.push(UiAction::ToggleFavoriteServer(key.clone()));
                                    }
                                    if check.ready {
                                        status_badge(ui, p, StatusKind::Success, "Ready");
                                    } else {
                                        let missing = check.missing_cars.len()
                                            + usize::from(check.missing_track.is_some());
                                        status_badge(
                                            ui,
                                            p,
                                            StatusKind::Warning,
                                            &format!("Missing {missing}"),
                                        );
                                    }
                                    ui.label(
                                        RichText::new(format!(
                                            "{}/{}",
                                            srv.clients, srv.max_clients
                                        ))
                                        .font(TypeScale::mono_caption())
                                        .color(p.text_primary),
                                    );
                                    if srv.password {
                                        ui.label(
                                            RichText::new("PW")
                                                .font(TypeScale::mono_caption())
                                                .color(p.text_muted),
                                        );
                                    }
                                });
                            });
                        })
                        .response
                        .interact(egui::Sense::click());

                    if resp.clicked() {
                        self.online_ui.selected_key = Some(key);
                        self.online_ui.selected_car_idx = 0;
                    }
                    ui.add_space(Spacing::XS);
                }
            });

        // Inline detail / missing content drawer for selected server
        if let Some((srv, check)) = self
            .online_ui
            .selected_key
            .as_deref()
            .and_then(|k| filtered.iter().find(|(s, _)| s.key() == k))
        {
            ui.add_space(Spacing::MD);
            egui::Frame::NONE
                .fill(p.bg_surface)
                .stroke(Stroke::new(1.0, p.border_subtle))
                .corner_radius(CornerRadius::same(Radius::LG))
                .inner_margin(Margin::same(Spacing::MD as i8))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(&srv.name)
                                .font(FontId::new(TypeScale::SUBHEAD, semibold_family()))
                                .color(p.text_primary),
                        );
                        ui.label(
                            RichText::new(format!("{}:{}", srv.ip, srv.port))
                                .font(TypeScale::mono_caption())
                                .color(p.text_muted),
                        );
                    });

                    if !check.ready {
                        ui.add_space(Spacing::XS);
                        let mut parts = Vec::new();
                        if let Some(tr) = &check.missing_track {
                            parts.push(format!("Track: {tr}"));
                        }
                        if !check.missing_cars.is_empty() {
                            parts.push(format!("Cars: {}", check.missing_cars.join(", ")));
                        }
                        callout(
                            ui,
                            p,
                            StatusKind::Warning,
                            "Missing content",
                            &parts.join(" · "),
                        );
                    } else {
                        ui.add_space(Spacing::SM);
                        let available_cars: Vec<&String> = srv
                            .cars
                            .iter()
                            .filter(|c| installed_cars.contains(c.as_str()))
                            .collect();
                        if self.online_ui.selected_car_idx >= available_cars.len() {
                            self.online_ui.selected_car_idx = 0;
                        }
                        ui.horizontal_wrapped(|ui| {
                            if !available_cars.is_empty() {
                                let cur = available_cars[self.online_ui.selected_car_idx].as_str();
                                egui::ComboBox::from_id_salt("online_car_pick")
                                    .selected_text(cur)
                                    .show_ui(ui, |ui| {
                                        for (i, cid) in available_cars.iter().enumerate() {
                                            ui.selectable_value(
                                                &mut self.online_ui.selected_car_idx,
                                                i,
                                                cid.as_str(),
                                            );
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
                            if button(
                                ui,
                                p,
                                ButtonVariant::Primary,
                                "Join server",
                                !available_cars.is_empty(),
                                false,
                            )
                            .clicked()
                            {
                                let car_id =
                                    available_cars[self.online_ui.selected_car_idx].clone();
                                actions.push(UiAction::JoinServer {
                                    server: Box::new((*srv).clone()),
                                    car_id,
                                    password: self.online_ui.password_input.clone(),
                                });
                            }
                        });
                    }
                });
        }
    }
}
