use unbound_ui::math::Vec2;

use crate::views::drum_pad_slicer_ui::copy::{
    COPY_AUTO_SLICED_STATUS, COPY_MAPPED_TO_PADS_STATUS, COPY_MIDI_EXPORTED_STATUS, UI_COPY_CATALOG,
};
use crate::views::drum_pad_slicer_ui::layout::DrumPadSlicerLayout;
use crate::views::drum_pad_slicer_ui::render::{
    build_drum_pad_slicer_commands_with_stats, handle_pad_slicer_pointer_event,
};
use crate::views::drum_pad_slicer_ui::state::{
    BANK_COUNT, CHROME_MAX_PRIMITIVES, DRUM_PAD_SLICER_MAX_PRIMITIVES, DrumPadBankId,
    DrumPadSlicerAction, DrumPadSlicerDragTarget, DrumPadSlicerPointerPhase, DrumPadSlicerState,
    MAX_SLICE_MARKERS, PADS_MAX_PRIMITIVES, PADS_PER_BANK, PARAMS_MAX_PRIMITIVES, RoundRobinModeVm,
    SLICER_MAX_PRIMITIVES, TOTAL_PAD_COUNT, apply_pad_slicer_action,
};
use crate::views::drum_pad_slicer_ui::theme_bridge::{DrumPadSlicerColors, wcag_contrast_ratio};
use crate::views::studio_theme::ssot::DawThemeId;

fn center_of(rect: unbound_ui::math::Rect) -> Vec2 {
    Vec2::new(
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    )
}

#[test]
fn primitive_budget_stays_within_1150_across_max_populated_view() {
    let mut state = DrumPadSlicerState::sample_fixture(DawThemeId::Dark);
    state.transient_sensitivity = 0.9;
    apply_pad_slicer_action(&mut state, DrumPadSlicerAction::AutoSlice);
    assert_eq!(state.slice_markers.len(), MAX_SLICE_MARKERS);

    for viewport in [
        Vec2::new(1280.0, 720.0),
        Vec2::new(1920.0, 1080.0),
        Vec2::new(720.0, 500.0),
    ] {
        let (cmds, stats) =
            build_drum_pad_slicer_commands_with_stats(&state, viewport, DawThemeId::Dark);
        assert!(stats.chrome_primitives <= CHROME_MAX_PRIMITIVES);
        assert!(stats.pads_primitives <= PADS_MAX_PRIMITIVES);
        assert!(stats.slicer_primitives <= SLICER_MAX_PRIMITIVES);
        assert!(stats.params_primitives <= PARAMS_MAX_PRIMITIVES);
        assert!(stats.total_primitives <= DRUM_PAD_SLICER_MAX_PRIMITIVES);
        assert_eq!(cmds.len(), stats.total_primitives);
        assert!(stats.total_primitives > 100);
    }
}

#[test]
fn all_four_daw_themes_produce_valid_contrasting_palettes() {
    let mut backgrounds = Vec::new();
    for theme_id in DawThemeId::ALL {
        let colors = DrumPadSlicerColors::for_theme(theme_id);
        let state = DrumPadSlicerState::sample_fixture(theme_id);
        let (_, stats) =
            build_drum_pad_slicer_commands_with_stats(&state, Vec2::new(1280.0, 720.0), theme_id);
        assert!(stats.total_primitives <= DRUM_PAD_SLICER_MAX_PRIMITIVES);

        let ratio = wcag_contrast_ratio(colors.text_primary, colors.panel_bg);
        assert!(
            ratio >= 3.0,
            "theme {:?} primary text contrast too low: {ratio}",
            theme_id
        );
        backgrounds.push(colors.canvas_bg);
    }
    assert_eq!(backgrounds.len(), 4);
    assert_ne!(backgrounds[0], backgrounds[1]);
}

#[test]
fn bank_switching_covers_all_64_pads() {
    let mut state = DrumPadSlicerState::sample_fixture(DawThemeId::Dark);
    assert_eq!(state.pads.len(), TOTAL_PAD_COUNT);
    assert_eq!(TOTAL_PAD_COUNT, BANK_COUNT * PADS_PER_BANK);

    let mut seen_globals = Vec::new();
    for bank in DrumPadBankId::ALL {
        apply_pad_slicer_action(&mut state, DrumPadSlicerAction::SelectBank(bank));
        assert_eq!(state.active_bank, bank);
        for local in 0..PADS_PER_BANK {
            let global = state.global_index(local);
            assert!(state.pad_in_active_bank(local).is_some());
            seen_globals.push(global);
        }
    }
    seen_globals.sort_unstable();
    seen_globals.dedup();
    assert_eq!(seen_globals.len(), TOTAL_PAD_COUNT);
}

#[test]
fn trigger_pad_enforces_choke_group_silencing() {
    let mut state = DrumPadSlicerState::sample_fixture(DawThemeId::WarmAnalog);
    apply_pad_slicer_action(
        &mut state,
        DrumPadSlicerAction::TriggerPad {
            local_index: 5,
            velocity: 112,
        },
    );
    apply_pad_slicer_action(
        &mut state,
        DrumPadSlicerAction::TriggerPad {
            local_index: 6,
            velocity: 120,
        },
    );
    let pad5_peak = state.pad_in_active_bank(5).map_or(-1.0, |p| p.peak_level);
    let pad6_peak = state.pad_in_active_bank(6).map_or(-1.0, |p| p.peak_level);
    assert_eq!(pad5_peak, 0.0);
    assert!(pad6_peak > 0.8);
}

#[test]
fn mute_solo_and_round_robin_actions_update_selected_pad() {
    let mut state = DrumPadSlicerState::sample_fixture(DawThemeId::Light);
    apply_pad_slicer_action(&mut state, DrumPadSlicerAction::SelectPad(2));
    apply_pad_slicer_action(&mut state, DrumPadSlicerAction::ToggleMuteSelected);
    assert!(
        state
            .selected_pad()
            .is_some_and(|p| p.muted && p.peak_level == 0.0)
    );

    apply_pad_slicer_action(&mut state, DrumPadSlicerAction::ToggleSoloSelected);
    assert!(state.selected_pad().is_some_and(|p| p.soloed));

    let initial_rr = state
        .selected_pad()
        .map_or(RoundRobinModeVm::Off, |p| p.round_robin);
    apply_pad_slicer_action(&mut state, DrumPadSlicerAction::CycleRoundRobinSelected);
    let next_rr = state
        .selected_pad()
        .map_or(RoundRobinModeVm::Off, |p| p.round_robin);
    assert_ne!(initial_rr, next_rr);
}

#[test]
fn pitch_decay_and_transient_adjustments_are_clamped() {
    let mut state = DrumPadSlicerState::sample_fixture(DawThemeId::HighContrast);
    apply_pad_slicer_action(&mut state, DrumPadSlicerAction::AdjustPitchSelected(99.0));
    apply_pad_slicer_action(
        &mut state,
        DrumPadSlicerAction::AdjustDecaySelected(-5000.0),
    );
    apply_pad_slicer_action(
        &mut state,
        DrumPadSlicerAction::AdjustTransientSelected(5.0),
    );

    let Some(pad) = state.selected_pad() else {
        return;
    };
    assert_eq!(pad.pitch_semitones, 24.0);
    assert_eq!(pad.decay_ms, 20.0);
    assert_eq!(pad.transient_punch, 1.0);
}

#[test]
fn slice_drag_and_release_clamp_position() {
    let mut state = DrumPadSlicerState::sample_fixture(DawThemeId::Dark);
    let viewport = Vec2::new(1280.0, 720.0);
    let layout = DrumPadSlicerLayout::compute(viewport);
    let target_pos = state.slice_markers[2].position_norm;
    let handle = layout.slice_handle_rect(target_pos);

    let down_action = handle_pad_slicer_pointer_event(
        &state,
        viewport,
        center_of(handle),
        DrumPadSlicerPointerPhase::Down,
    );
    assert_eq!(down_action, Some(DrumPadSlicerAction::BeginSliceDrag(2)));
    if let Some(act) = down_action {
        apply_pad_slicer_action(&mut state, act);
    }
    assert_eq!(state.active_drag, DrumPadSlicerDragTarget::SliceMarker(2));

    let move_action = handle_pad_slicer_pointer_event(
        &state,
        viewport,
        Vec2::new(
            layout.waveform_plot_rect.origin.x + 5000.0,
            handle.origin.y + 4.0,
        ),
        DrumPadSlicerPointerPhase::Move,
    );
    if let Some(act) = move_action {
        apply_pad_slicer_action(&mut state, act);
    }
    assert_eq!(state.slice_markers[2].position_norm, 0.98);

    let up_action = handle_pad_slicer_pointer_event(
        &state,
        viewport,
        center_of(handle),
        DrumPadSlicerPointerPhase::Up,
    );
    assert_eq!(up_action, Some(DrumPadSlicerAction::EndDrag));
    if let Some(act) = up_action {
        apply_pad_slicer_action(&mut state, act);
    }
    assert_eq!(state.active_drag, DrumPadSlicerDragTarget::None);
}

#[test]
fn auto_slice_map_to_pads_and_export_midi_flow() {
    let mut state = DrumPadSlicerState::sample_fixture(DawThemeId::Dark);
    state.transient_sensitivity = 0.85;
    apply_pad_slicer_action(&mut state, DrumPadSlicerAction::AutoSlice);
    assert_eq!(state.slice_markers.len(), 16);
    assert_eq!(state.status_message, COPY_AUTO_SLICED_STATUS);

    apply_pad_slicer_action(
        &mut state,
        DrumPadSlicerAction::SelectBank(DrumPadBankId::C),
    );
    apply_pad_slicer_action(&mut state, DrumPadSlicerAction::MapSlicesToCurrentBank);
    assert_eq!(state.status_message, COPY_MAPPED_TO_PADS_STATUS);
    assert_eq!(
        state
            .pad_in_active_bank(15)
            .and_then(|p| p.mapped_slice_index),
        Some(15)
    );

    apply_pad_slicer_action(&mut state, DrumPadSlicerAction::ExportMidiGroove);
    assert_eq!(state.midi_export_count, 1);
    assert_eq!(state.status_message, COPY_MIDI_EXPORTED_STATUS);
}

#[test]
fn pointer_hit_tests_route_banks_pads_and_toolbar_buttons() {
    let state = DrumPadSlicerState::sample_fixture(DawThemeId::Dark);
    let viewport = Vec2::new(1280.0, 720.0);
    let layout = DrumPadSlicerLayout::compute(viewport);

    assert_eq!(
        handle_pad_slicer_pointer_event(
            &state,
            viewport,
            center_of(layout.bank_rects[3]),
            DrumPadSlicerPointerPhase::Down
        ),
        Some(DrumPadSlicerAction::SelectBank(DrumPadBankId::D))
    );

    assert_eq!(
        handle_pad_slicer_pointer_event(
            &state,
            viewport,
            center_of(layout.auto_slice_btn_rect),
            DrumPadSlicerPointerPhase::Down
        ),
        Some(DrumPadSlicerAction::AutoSlice)
    );

    assert_eq!(
        handle_pad_slicer_pointer_event(
            &state,
            viewport,
            center_of(layout.map_pads_btn_rect),
            DrumPadSlicerPointerPhase::Down
        ),
        Some(DrumPadSlicerAction::MapSlicesToCurrentBank)
    );

    assert_eq!(
        handle_pad_slicer_pointer_event(
            &state,
            viewport,
            center_of(layout.export_midi_btn_rect),
            DrumPadSlicerPointerPhase::Down
        ),
        Some(DrumPadSlicerAction::ExportMidiGroove)
    );

    assert_eq!(
        handle_pad_slicer_pointer_event(
            &state,
            viewport,
            center_of(layout.mute_btn_rect),
            DrumPadSlicerPointerPhase::Down
        ),
        Some(DrumPadSlicerAction::ToggleMuteSelected)
    );
}

#[test]
fn copy_catalog_contains_non_empty_simplified_chinese_strings() {
    assert!(UI_COPY_CATALOG.len() >= 30);
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(!entry.contains("TODO"));
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
}
