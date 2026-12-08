use std::path::Path;

use egui::{
    Align, CornerRadius, FontId, Id, Layout, Margin, RichText, ScrollArea, Sense, Stroke,
    TextureHandle, Ui, Vec2,
};
use scrutineer_content::{is_official_car, is_official_track};
use scrutineer_install::{ArchivePreview, ModKind, format_bytes};

use crate::components::{
    ButtonVariant, StatusKind, button, callout, empty_state, filter_chip, segmented_tabs,
    status_badge,
};
use crate::fonts::semibold_family;
use crate::theme::{Motion, Palette, Radius, Spacing, TypeScale};

use super::{ScrutineerUi, UiAction, UiSnapshot, join_meta, paint_image_or_placeholder};

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum ModsTab {
    #[default]
    Installed,
    Disabled,
    Queue,
    ReplaysSetups,
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum ModSort {
    #[default]
    Name,
    Largest,
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum ModTypeFilter {
    #[default]
    All,
    Cars,
    Tracks,
}

#[derive(PartialEq, Eq)]
struct ModsCacheKey {
    data_generation: u64,
    sizes_len: usize,
    type_filter: ModTypeFilter,
    sort: ModSort,
    show_official: bool,
    filter: String,
}

#[derive(Default)]
pub struct ModsUiState {
    pub tab: ModsTab,
    pub type_filter: ModTypeFilter,
    pub sort: ModSort,
    pub show_official: bool,
    pub show_unknown_tree: bool,
    pub confirm_delete: Option<(ModKind, String)>,
    pub confirm_delete_replay: Option<std::path::PathBuf>,
    pub filter: String,
    /// Currently inspected mod in the right-hand detail panel.
    pub selected: Option<(ModKind, String)>,
    cache_key: Option<ModsCacheKey>,
    cached_rows: Vec<(ModKind, usize)>,
}

struct InstalledModRow<'a> {
    kind: ModKind,
    index: usize,
    id: &'a str,
    name: &'a str,
    subtitle: String,
    preview: Option<&'a Path>,
    official: bool,
}

impl ScrutineerUi {
    /// Resolve `mods_ui.selected` to a live `(ModKind, index)` in `snap.cars` / `snap.tracks`,
    /// falling back to the first installed community mod if none is selected yet.
    pub(super) fn resolve_selected_mod(
        &mut self,
        snap: &UiSnapshot<'_>,
    ) -> Option<(ModKind, usize)> {
        if let Some((kind, id)) = &self.mods_ui.selected {
            let found = match kind {
                ModKind::Car => snap
                    .cars
                    .iter()
                    .position(|c| &c.id == id)
                    .map(|i| (ModKind::Car, i)),
                ModKind::Track => snap
                    .tracks
                    .iter()
                    .position(|t| &t.id == id)
                    .map(|i| (ModKind::Track, i)),
                ModKind::App | ModKind::Skin => None,
            };
            if found.is_some() {
                return found;
            }
        }
        // Fallback: pick first community car mod, else first community track mod.
        if let Some((i, c)) = snap
            .cars
            .iter()
            .enumerate()
            .find(|(_, c)| self.mods_ui.show_official || !is_official_car(&c.id))
        {
            self.mods_ui.selected = Some((ModKind::Car, c.id.clone()));
            return Some((ModKind::Car, i));
        }
        if let Some((i, t)) = snap
            .tracks
            .iter()
            .enumerate()
            .find(|(_, t)| self.mods_ui.show_official || !is_official_track(&t.id))
        {
            self.mods_ui.selected = Some((ModKind::Track, t.id.clone()));
            return Some((ModKind::Track, i));
        }
        self.mods_ui.selected = None;
        None
    }
    pub(super) fn show_mods<'a, F>(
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
        self.last_visible_items = 0;

        let mod_cars_count = snap.cars.iter().filter(|c| !is_official_car(&c.id)).count();
        let mod_tracks_count = snap
            .tracks
            .iter()
            .filter(|t| !is_official_track(&t.id))
            .count();
        let installed_mods_count = mod_cars_count + mod_tracks_count;
        let disabled_count = snap.disabled_mods.len();
        let queue_count = usize::from(snap.pending_archive.is_some());

        let replays_setups_count = snap.replays.len() + snap.setups.len();
        let total_mod_bytes: u64 = snap
            .cars
            .iter()
            .filter(|c| !is_official_car(&c.id))
            .filter_map(|c| snap.mod_sizes.get(&format!("car:{}", c.id)))
            .copied()
            .sum::<u64>()
            + snap
                .tracks
                .iter()
                .filter(|t| !is_official_track(&t.id))
                .filter_map(|t| snap.mod_sizes.get(&format!("track:{}", t.id)))
                .copied()
                .sum::<u64>();

        // Header & Sub-view tabs (Level 2) — wrap disk usage cleanly below tabs on narrow windows
        let inst_lbl = format!("Installed ({installed_mods_count})");
        let dis_lbl = format!("Disabled ({disabled_count})");
        let q_lbl = format!("Queue ({queue_count})");
        let rep_lbl = format!("Replays ({replays_setups_count})");
        ui.horizontal_wrapped(|ui| {
            segmented_tabs(
                ui,
                p,
                &[
                    (ModsTab::Installed, inst_lbl.as_str()),
                    (ModsTab::Disabled, dis_lbl.as_str()),
                    (ModsTab::Queue, q_lbl.as_str()),
                    (ModsTab::ReplaysSetups, rep_lbl.as_str()),
                ],
                &mut self.mods_ui.tab,
            );
            if total_mod_bytes > 0 {
                mod_kind_pill(
                    ui,
                    p,
                    &format!("{} on disk", format_bytes(total_mod_bytes)),
                    false,
                );
            }
        });

        ui.add_space(Spacing::MD);

        if let Some(err) = snap.install_error {
            callout(ui, p, StatusKind::Error, "Mod operation failed", err);
            ui.add_space(Spacing::MD);
        }

        match self.mods_ui.tab {
            ModsTab::Queue => self.show_mods_queue(ui, p, snap, actions),
            ModsTab::Disabled => self.show_mods_disabled(ui, p, snap, actions),
            ModsTab::ReplaysSetups => self.show_replays_setups(ui, p, snap, actions),
            ModsTab::Installed => {
                self.show_mods_installed(ui, p, motion, snap, get_thumb, actions);
            }
        }
    }

    fn show_drop_banner(&self, ui: &mut Ui, p: &Palette) {
        egui::Frame::NONE
            .fill(p.bg_surface)
            .stroke(Stroke::new(1.0, p.border_control))
            .corner_radius(CornerRadius::same(Radius::LG))
            .inner_margin(Margin::symmetric(Spacing::LG as i8, Spacing::MD as i8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("Drop a .zip or .7z mod archive anywhere in this window")
                                .font(FontId::new(TypeScale::BODY, semibold_family()))
                                .color(p.text_primary),
                        );
                        ui.label(
                            RichText::new(
                                "Cars, tracks, and Python apps are inspected for conflicts before extracting.",
                            )
                            .font(TypeScale::caption())
                            .color(p.text_secondary),
                        );
                    });
                });
            });
    }

    fn show_mods_queue(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        snap: &UiSnapshot<'_>,
        actions: &mut Vec<UiAction>,
    ) {
        if snap.installing {
            callout(
                ui,
                p,
                StatusKind::Info,
                "Working on archive…",
                "Inspecting or extracting files in the background.",
            );
            return;
        }

        let Some(preview) = snap.pending_archive else {
            let _ = empty_state(
                ui,
                p,
                "Drop a .zip or .7z archive anywhere",
                "Scrutineer inspects cars, tracks, and apps before extracting and flags any conflicts.",
                None,
            );
            return;
        };

        self.render_archive_preview(ui, p, preview, actions);
    }

    fn render_archive_preview(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        preview: &ArchivePreview,
        actions: &mut Vec<UiAction>,
    ) {
        egui::Frame::NONE
            .fill(p.bg_surface)
            .stroke(Stroke::new(1.0, p.border_subtle))
            .corner_radius(CornerRadius::same(Radius::LG))
            .inner_margin(Margin::same(Spacing::LG as i8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(&preview.file_name)
                            .font(FontId::new(TypeScale::TITLE, semibold_family()))
                            .color(p.text_primary),
                    );
                    if preview.total_bytes > 0 {
                        ui.label(
                            RichText::new(format_bytes(preview.total_bytes))
                                .font(TypeScale::caption())
                                .color(p.text_muted),
                        );
                    }
                });
                ui.add_space(Spacing::SM);

                if preview.items.is_empty() {
                    callout(
                        ui,
                        p,
                        StatusKind::Warning,
                        "Couldn't recognise this archive as an Assetto Corsa mod",
                        "No ui_car.json, ui_track.json, or apps/python folder was found inside.",
                    );
                    ui.add_space(Spacing::SM);
                    ui.horizontal(|ui| {
                        let lbl = if self.mods_ui.show_unknown_tree {
                            "Hide contents"
                        } else {
                            "Show contents"
                        };
                        if button(ui, p, ButtonVariant::Secondary, lbl, true, false).clicked() {
                            self.mods_ui.show_unknown_tree = !self.mods_ui.show_unknown_tree;
                        }
                        if button(ui, p, ButtonVariant::Subtle, "Dismiss", true, false).clicked() {
                            actions.push(UiAction::DismissArchivePreview);
                            self.mods_ui.show_unknown_tree = false;
                        }
                    });

                    if self.mods_ui.show_unknown_tree {
                        ui.add_space(Spacing::SM);
                        ScrollArea::vertical()
                            .max_height(260.0)
                            .auto_shrink([false; 2])
                            .show(ui, |ui| {
                                for entry in &preview.file_tree {
                                    ui.label(
                                        RichText::new(entry)
                                            .font(TypeScale::mono_caption())
                                            .color(p.text_secondary),
                                    );
                                }
                            });
                    }
                    return;
                }

                let selected_count = preview.items.iter().filter(|i| i.selected).count();
                let conflict_count = preview
                    .items
                    .iter()
                    .filter(|i| i.selected && i.already_installed)
                    .count();

                if conflict_count > 0 {
                    callout(
                        ui,
                        p,
                        StatusKind::Warning,
                        &format!("{conflict_count} selected item(s) already installed"),
                        "Checked conflicts will overwrite existing folders. Uncheck any item to skip it.",
                    );
                    ui.add_space(Spacing::SM);
                }

                ScrollArea::vertical()
                    .max_height(320.0)
                    .auto_shrink([false; 2])
                    .show(ui, |ui| {
                        for (idx, item) in preview.items.iter().enumerate() {
                            ui.horizontal(|ui| {
                                let mut checked = item.selected;
                                if ui.checkbox(&mut checked, "").changed() {
                                    actions.push(UiAction::ToggleArchiveItem(idx));
                                }
                                ui.label(
                                    RichText::new(item.kind.label())
                                        .font(TypeScale::mono_caption())
                                        .color(p.text_muted),
                                );
                                let display_id = match &item.parent_car {
                                    Some(car_id) => format!("{car_id} / {}", item.id),
                                    None => item.id.clone(),
                                };
                                ui.label(
                                    RichText::new(display_id)
                                        .font(FontId::new(TypeScale::BODY, semibold_family()))
                                        .color(p.text_primary),
                                );
                                ui.label(
                                    RichText::new(format_bytes(item.unpacked_bytes))
                                        .font(TypeScale::caption())
                                        .color(p.text_muted),
                                );
                                if item.already_installed {
                                    status_badge(
                                        ui,
                                        p,
                                        StatusKind::Warning,
                                        "Already installed — will overwrite",
                                    );
                                } else {
                                    status_badge(ui, p, StatusKind::Success, "New");
                                }
                            });
                            ui.add_space(Spacing::XS);
                        }
                    });

                ui.add_space(Spacing::MD);
                ui.horizontal(|ui| {
                    let install_lbl = format!("Install ({selected_count})");
                    if button(
                        ui,
                        p,
                        ButtonVariant::Primary,
                        &install_lbl,
                        selected_count > 0,
                        false,
                    )
                    .clicked()
                    {
                        actions.push(UiAction::InstallPendingArchive);
                    }
                    if button(ui, p, ButtonVariant::Secondary, "Cancel", true, false).clicked() {
                        actions.push(UiAction::DismissArchivePreview);
                    }
                });
            });
    }

    fn show_mods_disabled(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        snap: &UiSnapshot<'_>,
        actions: &mut Vec<UiAction>,
    ) {
        if snap.disabled_mods.is_empty() {
            let _ = empty_state(
                ui,
                p,
                "No disabled mods",
                "Disabling a car or track moves it safely to cars_disabled or tracks_disabled without deleting files.",
                None,
            );
            return;
        }

        ScrollArea::vertical()
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                for m in snap.disabled_mods {
                    egui::Frame::NONE
                        .fill(p.bg_surface)
                        .stroke(Stroke::new(1.0, p.border_subtle))
                        .corner_radius(CornerRadius::same(Radius::LG))
                        .inner_margin(Margin::symmetric(Spacing::MD as i8, Spacing::SM as i8))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                mod_kind_pill(ui, p, m.kind.label(), false);
                                ui.add_space(Spacing::XS);
                                ui.label(
                                    RichText::new(&m.id)
                                        .font(FontId::new(TypeScale::BODY, semibold_family()))
                                        .color(p.text_primary),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let is_confirming = self
                                        .mods_ui
                                        .confirm_delete
                                        .as_ref()
                                        .is_some_and(|(k, id)| *k == m.kind && id == &m.id);
                                    if is_confirming {
                                        if button(
                                            ui,
                                            p,
                                            ButtonVariant::Destructive,
                                            "Confirm delete",
                                            true,
                                            false,
                                        )
                                        .clicked()
                                        {
                                            actions.push(UiAction::DeleteDisabledMod {
                                                kind: m.kind,
                                                id: m.id.clone(),
                                            });
                                            self.mods_ui.confirm_delete = None;
                                        }
                                        if button(
                                            ui,
                                            p,
                                            ButtonVariant::Subtle,
                                            "Cancel",
                                            true,
                                            false,
                                        )
                                        .clicked()
                                        {
                                            self.mods_ui.confirm_delete = None;
                                        }
                                    } else {
                                        if button(
                                            ui,
                                            p,
                                            ButtonVariant::Destructive,
                                            "Delete permanently…",
                                            true,
                                            false,
                                        )
                                        .clicked()
                                        {
                                            self.mods_ui.confirm_delete =
                                                Some((m.kind, m.id.clone()));
                                        }
                                        if button(
                                            ui,
                                            p,
                                            ButtonVariant::Secondary,
                                            "Enable",
                                            true,
                                            false,
                                        )
                                        .clicked()
                                        {
                                            actions.push(UiAction::SetModEnabled {
                                                kind: m.kind,
                                                id: m.id.clone(),
                                                enabled: true,
                                            });
                                        }
                                    }
                                });
                            });
                        });
                    ui.add_space(Spacing::XS);
                }
            });
    }

    fn show_mods_installed<'a, F>(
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
        self.show_drop_banner(ui, p);
        ui.add_space(Spacing::MD);

        // Search & filter bar
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.mods_ui.filter)
                    .desired_width(260.0)
                    .hint_text("Search mod cars, tracks, authors…"),
            );

            for (tf, lbl) in [
                (ModTypeFilter::All, "All"),
                (ModTypeFilter::Cars, "Cars"),
                (ModTypeFilter::Tracks, "Tracks"),
            ] {
                if filter_chip(ui, p, lbl, self.mods_ui.type_filter == tf).clicked() {
                    self.mods_ui.type_filter = tf;
                }
            }

            ui.separator();
            for (s, lbl) in [(ModSort::Name, "A–Z"), (ModSort::Largest, "Largest")] {
                if filter_chip(ui, p, lbl, self.mods_ui.sort == s).clicked() {
                    self.mods_ui.sort = s;
                }
            }
            ui.separator();
            if filter_chip(ui, p, "Include Kunos base", self.mods_ui.show_official).clicked() {
                self.mods_ui.show_official = !self.mods_ui.show_official;
            }
        });
        ui.add_space(Spacing::MD);

        let desired_key = ModsCacheKey {
            data_generation: snap.data_generation,
            sizes_len: snap.mod_sizes.len(),
            type_filter: self.mods_ui.type_filter,
            sort: self.mods_ui.sort,
            show_official: self.mods_ui.show_official,
            filter: self.mods_ui.filter.clone(),
        };
        if self.mods_ui.cache_key.as_ref() != Some(&desired_key) {
            let q = desired_key.filter.trim().to_ascii_lowercase();
            let show_cars = matches!(
                desired_key.type_filter,
                ModTypeFilter::All | ModTypeFilter::Cars
            );
            let show_tracks = matches!(
                desired_key.type_filter,
                ModTypeFilter::All | ModTypeFilter::Tracks
            );
            self.mods_ui.cached_rows.clear();
            if show_cars {
                for (index, c) in snap.cars.iter().enumerate() {
                    if is_official_car(&c.id) && !desired_key.show_official {
                        continue;
                    }
                    if !q.is_empty()
                        && !c.name.to_ascii_lowercase().contains(&q)
                        && !c.id.to_ascii_lowercase().contains(&q)
                        && !c.brand.to_ascii_lowercase().contains(&q)
                        && !c.author.to_ascii_lowercase().contains(&q)
                    {
                        continue;
                    }
                    self.mods_ui.cached_rows.push((ModKind::Car, index));
                }
            }
            if show_tracks {
                for (index, t) in snap.tracks.iter().enumerate() {
                    if is_official_track(&t.id) && !desired_key.show_official {
                        continue;
                    }
                    if !q.is_empty()
                        && !t.name.to_ascii_lowercase().contains(&q)
                        && !t.id.to_ascii_lowercase().contains(&q)
                        && !t.country.to_ascii_lowercase().contains(&q)
                    {
                        continue;
                    }
                    self.mods_ui.cached_rows.push((ModKind::Track, index));
                }
            }
            if desired_key.sort == ModSort::Largest {
                self.mods_ui.cached_rows.sort_unstable_by(|a, b| {
                    let key_a = match a.0 {
                        ModKind::Car => format!("car:{}", snap.cars[a.1].id),
                        ModKind::Track => format!("track:{}", snap.tracks[a.1].id),
                        _ => String::new(),
                    };
                    let key_b = match b.0 {
                        ModKind::Car => format!("car:{}", snap.cars[b.1].id),
                        ModKind::Track => format!("track:{}", snap.tracks[b.1].id),
                        _ => String::new(),
                    };
                    let sa = snap.mod_sizes.get(&key_a).copied().unwrap_or(0);
                    let sb = snap.mod_sizes.get(&key_b).copied().unwrap_or(0);
                    sb.cmp(&sa)
                });
            }
            self.mods_ui.cache_key = Some(desired_key);
        }

        if self.mods_ui.cached_rows.is_empty() {
            if !self.mods_ui.filter.trim().is_empty() {
                if empty_state(
                    ui,
                    p,
                    "No matching mods",
                    "Try a different search term or clear your filter.",
                    Some("Clear search"),
                ) {
                    self.mods_ui.filter.clear();
                }
            } else {
                let _ = empty_state(
                    ui,
                    p,
                    "No community mods installed yet",
                    "Drop any .zip or .7z car, track, or skin archive onto this window to install it.",
                    None,
                );
            }
            return;
        }

        let row_h = 80.0;
        let total_rows = self.mods_ui.cached_rows.len();
        ScrollArea::vertical().auto_shrink([false; 2]).show_rows(
            ui,
            row_h,
            total_rows,
            |ui, range| {
                self.last_visible_items = range.len();
                for i in range {
                    let (kind, index) = self.mods_ui.cached_rows[i];
                    let row = match kind {
                        ModKind::Car => {
                            let c = &snap.cars[index];
                            let skins_str = if c.skins.len() == 1 {
                                "1 skin".to_string()
                            } else if !c.skins.is_empty() {
                                format!("{} skins", c.skins.len())
                            } else {
                                String::new()
                            };
                            InstalledModRow {
                                kind: ModKind::Car,
                                index,
                                id: &c.id,
                                name: &c.name,
                                subtitle: join_meta(&[&c.brand, &c.class, &skins_str]),
                                preview: c.preview.as_deref(),
                                official: is_official_car(&c.id),
                            }
                        }
                        ModKind::Track => {
                            let t = &snap.tracks[index];
                            let layouts_str = if t.layouts.len() > 1 {
                                format!("{} layouts", t.layouts.len())
                            } else if t.layouts.len() == 1 {
                                "1 layout".to_string()
                            } else {
                                String::new()
                            };
                            InstalledModRow {
                                kind: ModKind::Track,
                                index,
                                id: &t.id,
                                name: &t.name,
                                subtitle: join_meta(&[&t.country, &layouts_str]),
                                preview: t.preview.as_deref(),
                                official: is_official_track(&t.id),
                            }
                        }
                        ModKind::App | ModKind::Skin => continue,
                    };
                    let card_h = row_h - Spacing::SM;
                    let avail_w = ui.available_width();
                    let is_selected = self
                        .mods_ui
                        .selected
                        .as_ref()
                        .is_some_and(|(k, id)| *k == row.kind && id == row.id);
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
                    ui.painter()
                        .rect_filled(card_rect, CornerRadius::same(Radius::LG), bg);
                    ui.painter().rect_stroke(
                        card_rect,
                        CornerRadius::same(Radius::LG),
                        stroke,
                        egui::StrokeKind::Inside,
                    );

                    let mut action_clicked = false;
                    let inner = card_rect.shrink2(Vec2::new(Spacing::MD, Spacing::SM));
                    let thumb_h = inner.height().min(56.0);
                    let thumb_w = (thumb_h * 16.0 / 9.0).round();
                    let actions_w = 88.0;
                    let gap = Spacing::MD;
                    let mid_w = (inner.width() - thumb_w - actions_w - gap * 2.0).max(80.0);

                    // 16:9 thumbnail (fixed left rect)
                    let thumb_rect = egui::Rect::from_min_size(
                        egui::Pos2::new(inner.left(), inner.center().y - thumb_h * 0.5),
                        Vec2::new(thumb_w, thumb_h),
                    );
                    let tex = row.preview.and_then(&mut *get_thumb);
                    paint_image_or_placeholder(
                        ui,
                        p,
                        motion,
                        Id::new(("mod_thumb", row.kind as u8, row.id)),
                        thumb_rect,
                        CornerRadius::same(Radius::MD),
                        tex.as_ref(),
                    );

                    // Title + pills + metadata (strictly bounded & truncated)
                    let meta_color = if is_selected {
                        p.text_secondary
                    } else {
                        p.text_muted
                    };
                    let mid_rect = egui::Rect::from_min_size(
                        egui::Pos2::new(thumb_rect.right() + gap, inner.top()),
                        Vec2::new(mid_w, inner.height()),
                    );
                    let mut mid_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(mid_rect)
                            .layout(Layout::top_down(Align::LEFT)),
                    );
                    mid_ui.set_clip_rect(mid_rect.intersect(ui.clip_rect()));
                    mid_ui.add_space(4.0);
                    let size_key = match row.kind {
                        ModKind::Car => format!("car:{}", row.id),
                        ModKind::Track => format!("track:{}", row.id),
                        _ => row.id.to_string(),
                    };
                    // Line 1: Full truncated mod title so long names never push size badges off-screen.
                    mid_ui.add(
                        egui::Label::new(
                            RichText::new(row.name)
                                .font(FontId::new(TypeScale::BODY, semibold_family()))
                                .color(p.text_primary),
                        )
                        .truncate(),
                    );
                    mid_ui.add_space(4.0);
                    // Line 2: Fixed pills (type + disk size) first so size is never clipped, then metadata.
                    mid_ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        mod_kind_pill(ui, p, row.kind.label(), false);
                        if let Some(&sz) = snap.mod_sizes.get(&size_key)
                            && sz > 0
                        {
                            mod_kind_pill(ui, p, &format_bytes(sz), true);
                        }
                        if row.official {
                            mod_kind_pill(ui, p, "Kunos", true);
                        }
                        if row.preview.is_none() {
                            mod_kind_pill(ui, p, "No preview", true);
                        }
                        let sub_line = if row.subtitle.is_empty() {
                            row.id.to_string()
                        } else {
                            row.subtitle.clone()
                        };
                        ui.add(
                            egui::Label::new(
                                RichText::new(sub_line)
                                    .font(TypeScale::caption())
                                    .color(meta_color),
                            )
                            .truncate(),
                        );
                    });

                    // Right-aligned actions (fixed right rect, never overlapped)
                    let actions_rect = egui::Rect::from_min_size(
                        egui::Pos2::new(inner.right() - actions_w, inner.top()),
                        Vec2::new(actions_w, inner.height()),
                    );
                    let mut act_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(actions_rect)
                            .layout(Layout::right_to_left(Align::Center)),
                    );
                    act_ui.set_clip_rect(actions_rect.intersect(ui.clip_rect()));
                    if button(
                        &mut act_ui,
                        p,
                        ButtonVariant::Secondary,
                        "Disable",
                        true,
                        false,
                    )
                    .clicked()
                    {
                        action_clicked = true;
                        actions.push(UiAction::SetModEnabled {
                            kind: row.kind,
                            id: row.id.to_string(),
                            enabled: false,
                        });
                    }

                    if card_resp.clicked() && !action_clicked {
                        self.mods_ui.selected = Some((row.kind, row.id.to_string()));
                        match row.kind {
                            ModKind::Car => {
                                self.selected_car = Some(row.index);
                                self.selected_skin = 0;
                                self.show_all_skins = false;
                                self.expand_description = false;
                            }
                            ModKind::Track => {
                                self.selected_track = Some(row.index);
                                self.selected_layout = 0;
                                self.expand_description = false;
                            }
                            ModKind::App | ModKind::Skin => {}
                        }
                    }
                }
            },
        );
    }

    fn show_replays_setups(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        snap: &UiSnapshot<'_>,
        actions: &mut Vec<UiAction>,
    ) {
        ScrollArea::vertical()
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("Saved Replays ({})", snap.replays.len()))
                            .font(FontId::new(TypeScale::SUBHEAD, semibold_family()))
                            .color(p.text_primary),
                    );
                    if let Some(docs) = snap.detected_docs_dir {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if button(
                                ui,
                                p,
                                ButtonVariant::Subtle,
                                "Open replay folder",
                                true,
                                false,
                            )
                            .clicked()
                            {
                                actions.push(UiAction::OpenFolder(docs.join("replay")));
                            }
                        });
                    }
                });
                ui.add_space(Spacing::XS);
                if snap.replays.is_empty() {
                    ui.label(
                        RichText::new("No saved replays found in Documents/Assetto Corsa/replay.")
                            .font(TypeScale::caption())
                            .color(p.text_muted),
                    );
                } else {
                    for r in snap.replays {
                        egui::Frame::NONE
                            .fill(p.bg_surface)
                            .stroke(Stroke::new(1.0, p.border_subtle))
                            .corner_radius(CornerRadius::same(Radius::MD))
                            .inner_margin(Margin::symmetric(Spacing::MD as i8, Spacing::SM as i8))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(&r.name)
                                            .font(FontId::new(TypeScale::BODY, semibold_family()))
                                            .color(p.text_primary),
                                    );
                                    mod_kind_pill(ui, p, &format_bytes(r.size_bytes), true);
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        let confirming =
                                            self.mods_ui.confirm_delete_replay.as_deref()
                                                == Some(r.path.as_path());
                                        if confirming {
                                            if button(
                                                ui,
                                                p,
                                                ButtonVariant::Destructive,
                                                "Confirm delete",
                                                true,
                                                false,
                                            )
                                            .clicked()
                                            {
                                                actions
                                                    .push(UiAction::DeleteReplay(r.path.clone()));
                                                self.mods_ui.confirm_delete_replay = None;
                                            }
                                            if button(
                                                ui,
                                                p,
                                                ButtonVariant::Subtle,
                                                "Cancel",
                                                true,
                                                false,
                                            )
                                            .clicked()
                                            {
                                                self.mods_ui.confirm_delete_replay = None;
                                            }
                                        } else if button(
                                            ui,
                                            p,
                                            ButtonVariant::Destructive,
                                            "Delete…",
                                            true,
                                            false,
                                        )
                                        .clicked()
                                        {
                                            self.mods_ui.confirm_delete_replay =
                                                Some(r.path.clone());
                                        }
                                    });
                                });
                            });
                        ui.add_space(Spacing::XS);
                    }
                }

                ui.add_space(Spacing::LG);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("Saved Car Setups ({})", snap.setups.len()))
                            .font(FontId::new(TypeScale::SUBHEAD, semibold_family()))
                            .color(p.text_primary),
                    );
                    if let Some(docs) = snap.detected_docs_dir {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if button(
                                ui,
                                p,
                                ButtonVariant::Subtle,
                                "Open setups folder",
                                true,
                                false,
                            )
                            .clicked()
                            {
                                actions.push(UiAction::OpenFolder(docs.join("setups")));
                            }
                        });
                    }
                });
                ui.add_space(Spacing::XS);
                if snap.setups.is_empty() {
                    ui.label(
                        RichText::new("No saved setups found in Documents/Assetto Corsa/setups.")
                            .font(TypeScale::caption())
                            .color(p.text_muted),
                    );
                } else {
                    for s in snap.setups.iter().take(60) {
                        egui::Frame::NONE
                            .fill(p.bg_surface)
                            .stroke(Stroke::new(1.0, p.border_subtle))
                            .corner_radius(CornerRadius::same(Radius::MD))
                            .inner_margin(Margin::symmetric(Spacing::MD as i8, Spacing::SM as i8))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(&s.name)
                                            .font(FontId::new(TypeScale::BODY, semibold_family()))
                                            .color(p.text_primary),
                                    );
                                    mod_kind_pill(ui, p, &s.car_id, true);
                                    mod_kind_pill(ui, p, &s.track_id, true);
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if let Some(parent) = s.path.parent()
                                            && button(
                                                ui,
                                                p,
                                                ButtonVariant::Subtle,
                                                "Open folder",
                                                true,
                                                false,
                                            )
                                            .clicked()
                                        {
                                            actions
                                                .push(UiAction::OpenFolder(parent.to_path_buf()));
                                        }
                                    });
                                });
                            });
                        ui.add_space(Spacing::XS);
                    }
                }
            });
    }
}

fn mod_kind_pill(ui: &mut Ui, p: &Palette, label: &str, muted: bool) {
    let bg = if muted { p.bg_canvas } else { p.bg_elevated };
    let fg = if muted {
        p.text_muted
    } else {
        p.text_secondary
    };
    egui::Frame::NONE
        .fill(bg)
        .stroke(Stroke::new(1.0, p.border_subtle))
        .corner_radius(CornerRadius::same(Radius::SM))
        .inner_margin(Margin::symmetric(6, 1))
        .show(ui, |ui| {
            ui.label(RichText::new(label).font(TypeScale::caption()).color(fg));
        });
}
