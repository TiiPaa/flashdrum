//! The Presets window of the Lane Editor's action row (Sound tab).
//!
//! An instrument preset belongs to one instrument, so the list is the lane's
//! own: the presets saved for its kind. Click one to load it (sound and the six
//! effects); the lane's own presets can be renamed or deleted; "Save current"
//! stores the lane's sound and effects under the typed name.

use crate::presets::{self, InstrumentPresetEntry, InstrumentPresetSource};
use crate::sound_settings::SoundSettingsState;
use crate::ui::editor_state::EditorUIState;
use crate::ui::theme::*;
use crate::DrumFlashParams;
use nih_plug::prelude::ParamSetter;
use nih_plug_egui::egui::{self, RichText, Vec2};
use std::path::PathBuf;

/// Window state (name being typed, rename / delete in progress, last error).
#[derive(Default)]
pub struct LanePresetsUi {
    pub name_input: String,
    pub renaming: Option<PathBuf>,
    pub rename_input: String,
    pub rename_focus: bool,
    pub confirm_delete: Option<PathBuf>,
    pub error: Option<String>,
}

const ROW_H: f32 = 20.0;

/// What the user did this frame; applied once the list is drawn.
#[derive(Default)]
struct Actions {
    load: Option<InstrumentPresetEntry>,
    rename: Option<(PathBuf, String)>,
    delete: Option<PathBuf>,
}

/// Draws the window's content for `slot`'s lane. Call inside the popup.
pub fn draw(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    params: &DrumFlashParams,
    sound_settings: &SoundSettingsState,
    state: &mut EditorUIState,
    slot: usize,
) {
    let Some(kind) = params.track_layout.state.kind_for_slot(slot) else {
        return;
    };
    // Same cache as the Track tab's loader: re-read only when stale.
    let key = (slot, kind.index());
    if state.track_preset_cache_key != Some(key) {
        state.track_preset_entries = presets::list_instrument_presets(kind.index());
        state.track_preset_cache_key = Some(key);
    }
    let entries = state.track_preset_entries.clone();

    ui.set_min_width(250.0);
    ui.label(
        RichText::new(format!("{} presets", kind.instrument_def().full_name))
            .font(f_sans_sb(10.0))
            .color(INK3()),
    );
    ui.add_space(4.0);

    let mut actions = Actions::default();
    if entries.is_empty() {
        ui.label(RichText::new("No presets yet").font(f_sans_med(10.5)).color(INK3()));
    }
    egui::ScrollArea::vertical()
        .max_height(ROW_H * 8.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            for (i, entry) in entries.iter().enumerate() {
                draw_row(ui, state, i, entry, &mut actions);
            }
        });

    // ---- Save row ----
    ui.add_space(4.0);
    ui.separator();
    ui.add_space(2.0);
    let mut save = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let edit = ui.add(
            egui::TextEdit::singleline(&mut state.lane_presets.name_input)
                .hint_text("Name")
                .desired_width(150.0)
                .font(f_sans_med(11.0)),
        );
        let can_save = !state.lane_presets.name_input.trim().is_empty();
        let pressed_enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if crate::ui::controls::keycap_button(
            ui,
            "Save current",
            78.0,
            crate::ui::widgets::KeycapState::Rest,
            can_save,
            f_sans_med(9.5),
        )
        .on_hover_text("Save this lane's sound and effects as a preset of this instrument.")
        .clicked()
            || (pressed_enter && can_save)
        {
            save = can_save;
        }
    });
    if let Some(err) = &state.lane_presets.error {
        ui.label(
            RichText::new(err.as_str())
                .font(f_sans_med(9.5))
                .color(egui::Color32::from_rgb(224, 122, 95)),
        );
    }

    // ---- Apply ----
    if save {
        let name = state.lane_presets.name_input.trim().to_string();
        match crate::ui::preset_browser::save_instrument_preset(params, sound_settings, slot, name) {
            Ok(_) => {
                state.lane_presets.name_input.clear();
                state.lane_presets.error = None;
                state.track_preset_cache_key = None;
            }
            Err(e) => state.lane_presets.error = Some(e),
        }
    }
    if let Some((path, new_name)) = actions.rename {
        match presets::rename_preset(&path, &new_name, presets::PresetKind::Instrument) {
            Ok(_) => state.lane_presets.error = None,
            Err(e) => state.lane_presets.error = Some(e),
        }
        state.lane_presets.renaming = None;
        state.track_preset_cache_key = None;
    }
    if let Some(path) = actions.delete {
        match presets::delete_file(&path) {
            Ok(()) => state.lane_presets.error = None,
            Err(e) => state.lane_presets.error = Some(e),
        }
        state.lane_presets.confirm_delete = None;
        state.track_preset_cache_key = None;
    }
    if let Some(entry) = actions.load {
        if let Some(preset) = presets::load_instrument_preset(&entry) {
            crate::ui::preset_browser::apply_instrument_preset_to_slot(
                setter,
                params,
                sound_settings,
                state,
                slot,
                &preset,
            );
            state.lane_presets.error = None;
        }
    }
}

fn draw_row(
    ui: &mut egui::Ui,
    state: &mut EditorUIState,
    index: usize,
    entry: &InstrumentPresetEntry,
    actions: &mut Actions,
) {
    let (rect, row) = ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW_H), egui::Sense::click());
    let user_path = match &entry.source {
        InstrumentPresetSource::User(p) => Some(p.clone()),
        InstrumentPresetSource::Factory(_) => None,
    };

    // Rename in place.
    if let Some(path) = user_path.as_ref().filter(|p| state.lane_presets.renaming.as_ref() == Some(*p)) {
        let edit = ui.put(
            rect.shrink2(Vec2::new(2.0, 1.0)),
            egui::TextEdit::singleline(&mut state.lane_presets.rename_input)
                .desired_width(rect.width() - 4.0)
                .font(f_sans_med(10.5)),
        );
        if state.lane_presets.rename_focus {
            edit.request_focus();
            state.lane_presets.rename_focus = false;
        }
        let (enter, esc) = ui.input(|i| (i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape)));
        if esc {
            state.lane_presets.renaming = None;
        } else if enter || edit.lost_focus() {
            let name = state.lane_presets.rename_input.trim().to_string();
            if name.is_empty() || name == entry.name {
                state.lane_presets.renaming = None;
            } else {
                actions.rename = Some((path.clone(), name));
            }
        }
        return;
    }

    let confirming = user_path.is_some() && state.lane_presets.confirm_delete == user_path;
    let hovered = row.hovered() || confirming;
    if hovered {
        ui.painter().rect_filled(rect, RADIUS_CTL, P_HOVER());
    }
    ui.painter().text(
        rect.left_center() + egui::vec2(8.0, 0.0),
        egui::Align2::LEFT_CENTER,
        &entry.name,
        f_sans_med(10.5),
        if hovered { egui::Color32::WHITE } else { INK() },
    );

    let (mut over_rename, mut over_delete) = (false, false);
    if let (true, Some(path)) = (hovered, user_path.as_ref()) {
        let del_w = if confirming { 42.0 } else { 20.0 };
        let del_rect = egui::Rect::from_min_size(
            egui::pos2(rect.right() - del_w - 2.0, rect.top()),
            Vec2::new(del_w, ROW_H),
        );
        let ren_rect = egui::Rect::from_min_size(
            egui::pos2(del_rect.left() - 52.0, rect.top()),
            Vec2::new(50.0, ROW_H),
        );
        let del = ui.interact(del_rect, ui.id().with(("lane_preset_del", index)), egui::Sense::click());
        let ren = ui.interact(ren_rect, ui.id().with(("lane_preset_ren", index)), egui::Sense::click());
        over_delete = del.hovered();
        over_rename = ren.hovered();
        let tint = |h: bool, c: egui::Color32| if h { egui::Color32::WHITE } else { c };
        ui.painter().text(
            ren_rect.center(),
            egui::Align2::CENTER_CENTER,
            "Rename",
            f_sans_med(9.5),
            tint(ren.hovered(), INK2()),
        );
        ui.painter().text(
            del_rect.center(),
            egui::Align2::CENTER_CENTER,
            if confirming { "Sure?" } else { "x" },
            f_sans_med(if confirming { 9.5 } else { 10.5 }),
            tint(del.hovered(), egui::Color32::from_rgb(224, 122, 95)),
        );
        if ren.clicked() {
            state.lane_presets.renaming = Some(path.clone());
            state.lane_presets.rename_input = entry.name.clone();
            state.lane_presets.rename_focus = true;
            state.lane_presets.confirm_delete = None;
        } else if del.clicked() {
            if confirming {
                actions.delete = Some(path.clone());
            } else {
                state.lane_presets.confirm_delete = Some(path.clone());
            }
        }
    }
    if row.clicked() && !over_rename && !over_delete {
        state.lane_presets.confirm_delete = None;
        actions.load = Some(entry.clone());
    }
}
