use unbound_daw_core::acoustic_drum_model::{
    ACDRUM_MIC_BUS_COUNT, ACDRUM_PIECE_COUNT, AbSlot, AcousticDrumStudioState, DrumPieceId,
    MicBusId, RoomProfileKind, ShellMaterialKind,
};
use unbound_daw_core::acoustic_drum_planner::commercial_acdrum_presets;
use unbound_daw_core::acoustic_drum_studio_bridge::{
    DEFAULT_PLANNER_SAMPLE_RATE_HZ, active_preset_index, apply_preset_by_index,
    evaluate_piece_modal_spectrum, is_cymbal_piece, plan_studio_propagation,
};
use unbound_daw_dsp::acoustic_drum_kit_dsp::{
    AcousticDrumDspParams, AcousticDrumMeterSnapshot, DrumHitEvent,
};
use unbound_daw_dsp::nodes::acoustic_drum_studio::map_core_studio_to_dsp_params;

use crate::views::acoustic_drum_bleed_console_ui::{
    ACDRUM_CONSOLE_PRESET_COUNT, AcousticDrumConsoleHit, AcousticDrumConsoleViewState,
    ConsoleAbSlot, DrumKnobId, DrumRoomProfile, DrumShellMaterial, MicChannelState,
    apply_acoustic_drum_console_hit,
};
use crate::views::acoustic_drum_kit_stage_ui::state::{
    AcousticDrumStageAction, AcousticDrumStageHit, AcousticDrumStageViewState, DRUM_PIECE_COUNT,
    DrumPieceKind, MODAL_SPECTRUM_POINTS, MicHandleKind, apply_stage_action,
};

#[must_use]
pub const fn core_piece_to_stage(piece: DrumPieceId) -> DrumPieceKind {
    match piece {
        DrumPieceId::Kick => DrumPieceKind::Kick,
        DrumPieceId::Snare => DrumPieceKind::Snare,
        DrumPieceId::HiHat => DrumPieceKind::HiHat,
        DrumPieceId::HighTom => DrumPieceKind::HighTom,
        DrumPieceId::MidTom => DrumPieceKind::MidTom,
        DrumPieceId::FloorTom => DrumPieceKind::FloorTom,
        DrumPieceId::Crash => DrumPieceKind::Crash,
        DrumPieceId::Ride => DrumPieceKind::Ride,
    }
}

#[must_use]
pub const fn stage_piece_to_core(piece: DrumPieceKind) -> DrumPieceId {
    match piece {
        DrumPieceKind::Kick => DrumPieceId::Kick,
        DrumPieceKind::Snare => DrumPieceId::Snare,
        DrumPieceKind::HiHat => DrumPieceId::HiHat,
        DrumPieceKind::HighTom => DrumPieceId::HighTom,
        DrumPieceKind::MidTom => DrumPieceId::MidTom,
        DrumPieceKind::FloorTom => DrumPieceId::FloorTom,
        DrumPieceKind::Crash => DrumPieceId::Crash,
        DrumPieceKind::Ride => DrumPieceId::Ride,
    }
}

#[must_use]
pub const fn core_material_to_console(material: ShellMaterialKind) -> DrumShellMaterial {
    match material {
        ShellMaterialKind::Maple => DrumShellMaterial::Maple,
        ShellMaterialKind::Birch => DrumShellMaterial::Birch,
        ShellMaterialKind::Mahogany => DrumShellMaterial::Mahogany,
        ShellMaterialKind::Brass => DrumShellMaterial::Brass,
        ShellMaterialKind::Steel => DrumShellMaterial::Steel,
    }
}

#[must_use]
pub const fn console_material_to_core(material: DrumShellMaterial) -> ShellMaterialKind {
    match material {
        DrumShellMaterial::Maple => ShellMaterialKind::Maple,
        DrumShellMaterial::Birch => ShellMaterialKind::Birch,
        DrumShellMaterial::Mahogany => ShellMaterialKind::Mahogany,
        DrumShellMaterial::Brass => ShellMaterialKind::Brass,
        DrumShellMaterial::Steel => ShellMaterialKind::Steel,
    }
}

#[must_use]
pub const fn core_room_to_console(profile: RoomProfileKind) -> DrumRoomProfile {
    match profile {
        RoomProfileKind::DryBooth => DrumRoomProfile::DryBooth,
        RoomProfileKind::WoodStudio => DrumRoomProfile::WoodStudio,
        RoomProfileKind::StoneLiveRoom => DrumRoomProfile::StoneLiveRoom,
        RoomProfileKind::ConcertHall => DrumRoomProfile::ConcertHall,
    }
}

#[must_use]
pub const fn console_room_to_core(profile: DrumRoomProfile) -> RoomProfileKind {
    match profile {
        DrumRoomProfile::DryBooth => RoomProfileKind::DryBooth,
        DrumRoomProfile::WoodStudio => RoomProfileKind::WoodStudio,
        DrumRoomProfile::StoneLiveRoom => RoomProfileKind::StoneLiveRoom,
        DrumRoomProfile::ConcertHall => RoomProfileKind::ConcertHall,
    }
}

#[must_use]
pub const fn core_slot_to_console(slot: AbSlot) -> ConsoleAbSlot {
    match slot {
        AbSlot::SlotA => ConsoleAbSlot::SlotA,
        AbSlot::SlotB => ConsoleAbSlot::SlotB,
    }
}

#[must_use]
pub const fn console_slot_to_core(slot: ConsoleAbSlot) -> AbSlot {
    match slot {
        ConsoleAbSlot::SlotA => AbSlot::SlotA,
        ConsoleAbSlot::SlotB => AbSlot::SlotB,
    }
}

#[inline]
fn clamp_finite(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback.clamp(min, max)
    }
}

#[inline]
fn gain_db_to_fader(gain_db: f32) -> f32 {
    clamp_finite((gain_db + 24.0) / 36.0, 0.0, 1.0, 0.67)
}

#[inline]
fn fader_to_gain_db(fader: f32) -> f32 {
    (clamp_finite(fader, 0.0, 1.0, 0.67) * 36.0 - 24.0).clamp(-24.0, 12.0)
}

#[must_use]
pub fn build_dsp_params_from_core_state(state: &AcousticDrumStudioState) -> AcousticDrumDspParams {
    map_core_studio_to_dsp_params(state)
}

pub fn sync_views_from_core_state(
    core: &AcousticDrumStudioState,
    stage: &mut AcousticDrumStageViewState,
    console: &mut AcousticDrumConsoleViewState,
) {
    let engine = core.active_engine();
    let selected = core.selected_piece;

    stage.selected_piece = core_piece_to_stage(selected);
    for idx in 0..ACDRUM_PIECE_COUNT.min(DRUM_PIECE_COUNT) {
        stage.pieces[idx].fundamental_hz = engine.pieces[idx].tuning_hz;
    }

    let oh_half_spread_norm = ((engine.geometry.overhead_spread_m / 2.4) * 0.5).clamp(0.06, 0.42);
    stage.mics[MicHandleKind::OverheadLeft.index()].pos_norm[0] =
        (0.50 - oh_half_spread_norm).clamp(0.08, 0.48);
    stage.mics[MicHandleKind::OverheadRight.index()].pos_norm[0] =
        (0.50 + oh_half_spread_norm).clamp(0.52, 0.92);
    stage.mics[MicHandleKind::OverheadLeft.index()].height_m =
        engine.geometry.overhead_height_m.clamp(1.0, 4.0);
    stage.mics[MicHandleKind::OverheadRight.index()].height_m =
        engine.geometry.overhead_height_m.clamp(1.0, 4.0);

    let room_half_w_norm = ((engine.geometry.room_width_m / 8.0) * 0.45).clamp(0.10, 0.44);
    let room_y_norm =
        (0.72 + ((engine.geometry.room_distance_m - 1.0) / 11.0) * 0.20).clamp(0.72, 0.94);
    stage.mics[MicHandleKind::RoomLeft.index()].pos_norm =
        [(0.50 - room_half_w_norm).clamp(0.06, 0.46), room_y_norm];
    stage.mics[MicHandleKind::RoomRight.index()].pos_norm =
        [(0.50 + room_half_w_norm).clamp(0.54, 0.94), room_y_norm];

    let selected_piece = engine.piece(selected);
    stage.strike_radius = selected_piece.strike_radius.clamp(0.0, 1.0);
    stage.snare_sympathy = engine
        .piece(DrumPieceId::Snare)
        .snare_sympathetic_gain
        .clamp(0.0, 1.0);

    let modal_points = evaluate_piece_modal_spectrum(engine, selected);
    let mut peak_bin = 0usize;
    let mut peak_db = -96.0_f32;
    for idx in 0..MODAL_SPECTRUM_POINTS {
        let db = modal_points[idx].magnitude_db.clamp(-80.0, 0.0);
        stage.modal_spectrum_db[idx] = db;
        if db > peak_db {
            peak_db = db;
            peak_bin = idx;
        }
    }
    stage.modal_peak_bin = peak_bin;

    let prop_plan = plan_studio_propagation(engine, DEFAULT_PLANNER_SAMPLE_RATE_HZ);
    stage.bleed_matrix = prop_plan.normalized_bleed_matrix;

    let preset_idx = active_preset_index(core) % ACDRUM_CONSOLE_PRESET_COUNT;
    console.active_preset_id = preset_idx;
    console.active_category_index = (preset_idx / 4) as u8;
    console.active_slot = core_slot_to_console(core.active_slot);
    console.shell_material = core_material_to_console(selected_piece.shell_material);
    console.room_profile = core_room_to_console(engine.geometry.room_profile);

    for idx in 0..ACDRUM_MIC_BUS_COUNT {
        let m = &engine.mics[idx];
        console.mic_channels[idx] = MicChannelState {
            fader_level: gain_db_to_fader(m.gain_db),
            bleed_amount: m.bleed_amount.clamp(0.0, 1.0),
            phase_inverted: m.phase_invert,
            muted: m.muted,
            soloed: m.solo,
        };
    }

    let (min_hz, max_hz) = selected.tuning_range_hz();
    let tune_norm = if max_hz > min_hz {
        ((selected_piece.tuning_hz - min_hz) / (max_hz - min_hz)).clamp(0.0, 1.0)
    } else {
        0.5
    };
    console.set_knob_norm(DrumKnobId::PitchTuneHz, tune_norm);
    console.set_knob_norm(DrumKnobId::HeadDamping, selected_piece.damping);
    console.set_knob_norm(
        DrumKnobId::SnareTension,
        engine.piece(DrumPieceId::Snare).snare_wire_tension,
    );
    console.set_knob_norm(
        DrumKnobId::SnareSympathy,
        engine.piece(DrumPieceId::Snare).snare_sympathetic_gain,
    );
    console.set_knob_norm(
        DrumKnobId::GlobalBleed,
        (engine.global_bleed_scale / 1.5).clamp(0.0, 1.0),
    );
    console.set_knob_norm(DrumKnobId::BusDriveDb, engine.master_drive);
}

pub fn apply_telemetry_to_stage_view(
    snapshot: &AcousticDrumMeterSnapshot,
    stage: &mut AcousticDrumStageViewState,
) {
    for idx in 0..DRUM_PIECE_COUNT {
        let level = clamp_finite(snapshot.piece_levels[idx], 0.0, 1.0, 0.0);
        stage.pieces[idx].hit_level = level;
        if level > 0.02 {
            stage.pieces[idx].ripple_phase = (stage.pieces[idx].ripple_phase + 0.12) % 1.0;
        }
    }
    let oh_level = clamp_finite(
        snapshot.mic_peaks[MicBusId::OverheadStereo.index()],
        0.0,
        1.0,
        0.0,
    );
    let room_level = clamp_finite(
        snapshot.mic_peaks[MicBusId::RoomStereo.index()],
        0.0,
        1.0,
        0.0,
    );
    stage.mics[MicHandleKind::OverheadLeft.index()].level = oh_level;
    stage.mics[MicHandleKind::OverheadRight.index()].level = oh_level;
    stage.mics[MicHandleKind::RoomLeft.index()].level = room_level;
    stage.mics[MicHandleKind::RoomRight.index()].level = room_level;

    for r in 0..DRUM_PIECE_COUNT {
        for c in 0..DRUM_PIECE_COUNT {
            let live = clamp_finite(snapshot.bleed_energy_matrix[r][c], 0.0, 1.0, 0.0);
            if live > 0.001 {
                stage.bleed_matrix[r][c] = live;
            }
        }
    }

    stage.snare_sympathy = clamp_finite(snapshot.snare_sympathetic_level, 0.0, 1.0, 0.0);
    stage.master_peak_l = clamp_finite(snapshot.output_peak_l, 0.0, 1.0, 0.0);
    stage.master_peak_r = clamp_finite(snapshot.output_peak_r, 0.0, 1.0, 0.0);
}

#[must_use]
pub fn apply_stage_hit_to_core_and_views(
    hit: AcousticDrumStageHit,
    core: &mut AcousticDrumStudioState,
    stage: &mut AcousticDrumStageViewState,
    console: &mut AcousticDrumConsoleViewState,
) -> Option<DrumHitEvent> {
    let mut audition_event = None;
    match hit {
        AcousticDrumStageHit::DrumPiece(piece_kind) => {
            let core_piece = stage_piece_to_core(piece_kind);
            core.selected_piece = core_piece;
            apply_stage_action(stage, AcousticDrumStageAction::SelectPiece(piece_kind));
            let piece_cfg = core.active_engine().piece(core_piece);
            audition_event = Some(DrumHitEvent {
                piece_index: core_piece.index() as u8,
                velocity: 0.88,
                strike_radius: piece_cfg.strike_radius,
                hihat_openness: piece_cfg.hihat_openness,
                sample_offset: 0,
            });
        }
        AcousticDrumStageHit::MicHandle(mic_kind) => {
            stage.active_mic = Some(mic_kind);
        }
        AcousticDrumStageHit::StrikeTarget {
            strike_radius,
            strike_angle_rad,
        } => {
            let radius = clamp_finite(strike_radius, 0.0, 1.0, 0.25);
            let selected = core.selected_piece;
            core.active_engine_mut().piece_mut(selected).strike_radius = radius;
            apply_stage_action(
                stage,
                AcousticDrumStageAction::SetStrikeTarget {
                    strike_radius: radius,
                    strike_angle_rad,
                },
            );
        }
        AcousticDrumStageHit::BleedCell {
            source_piece,
            target_bus,
        } => {
            let piece_kind = DrumPieceKind::from_index(source_piece);
            core.selected_piece = stage_piece_to_core(piece_kind);
            apply_stage_action(
                stage,
                AcousticDrumStageAction::SelectBleedCell {
                    source_piece,
                    target_bus,
                },
            );
        }
    }
    sync_views_from_core_state(core, stage, console);
    audition_event
}

pub fn apply_stage_mic_drag_to_core_and_views(
    mic: MicHandleKind,
    pos_norm: [f32; 2],
    core: &mut AcousticDrumStudioState,
    stage: &mut AcousticDrumStageViewState,
    console: &mut AcousticDrumConsoleViewState,
) {
    apply_stage_action(stage, AcousticDrumStageAction::MoveMic { mic, pos_norm });
    let x = clamp_finite(pos_norm[0], 0.05, 0.95, 0.5);
    let y = clamp_finite(pos_norm[1], 0.06, 0.94, 0.5);
    let geom = &mut core.active_engine_mut().geometry;
    if mic.is_overhead() {
        let half_spread = (x - 0.5).abs().clamp(0.06, 0.42);
        geom.overhead_spread_m = (half_spread * 2.0 * 2.4).clamp(0.2, 3.5);
        geom.overhead_height_m = (1.0 + (1.0 - y) * 3.0).clamp(1.0, 5.0);
    } else {
        let half_w = (x - 0.5).abs().clamp(0.10, 0.44);
        geom.room_width_m = ((half_w / 0.45) * 8.0).clamp(0.5, 8.0);
        geom.room_distance_m = (1.0 + ((y - 0.72).max(0.0) / 0.20) * 11.0).clamp(1.0, 12.0);
    }
    sync_views_from_core_state(core, stage, console);
}

pub fn apply_console_hit_to_core_and_views(
    hit: AcousticDrumConsoleHit,
    core: &mut AcousticDrumStudioState,
    stage: &mut AcousticDrumStageViewState,
    console: &mut AcousticDrumConsoleViewState,
) {
    apply_acoustic_drum_console_hit(console, hit);
    match hit {
        AcousticDrumConsoleHit::SelectCategory(_)
        | AcousticDrumConsoleHit::PrevPreset
        | AcousticDrumConsoleHit::NextPreset => {
            let _ = apply_preset_by_index(core, console.active_preset_id);
        }
        AcousticDrumConsoleHit::SwitchAbSlot(slot) => {
            core.switch_slot(console_slot_to_core(slot));
        }
        AcousticDrumConsoleHit::CopyActiveSlotToOther => {
            core.copy_active_to_other_slot();
        }
        AcousticDrumConsoleHit::SelectShellMaterial(material) => {
            let core_mat = console_material_to_core(material);
            let engine = core.active_engine_mut();
            for idx in 0..ACDRUM_PIECE_COUNT {
                if let Some(piece) = DrumPieceId::from_index(idx)
                    && !is_cymbal_piece(piece)
                {
                    engine.piece_mut(piece).shell_material = core_mat;
                }
            }
        }
        AcousticDrumConsoleHit::SelectRoomProfile(profile) => {
            let core_room = console_room_to_core(profile);
            core.active_engine_mut().geometry.room_profile = core_room;
        }
        AcousticDrumConsoleHit::AdjustMicFader { mic_index, ratio } => {
            if mic_index < ACDRUM_MIC_BUS_COUNT {
                core.active_engine_mut().mics[mic_index].gain_db = fader_to_gain_db(ratio);
            }
        }
        AcousticDrumConsoleHit::ToggleMicPhase(mic_index) => {
            if mic_index < ACDRUM_MIC_BUS_COUNT {
                let cur = core.active_engine().mics[mic_index].phase_invert;
                core.active_engine_mut().mics[mic_index].phase_invert = !cur;
            }
        }
        AcousticDrumConsoleHit::ToggleMicMute(mic_index) => {
            if mic_index < ACDRUM_MIC_BUS_COUNT {
                let cur = core.active_engine().mics[mic_index].muted;
                core.active_engine_mut().mics[mic_index].muted = !cur;
            }
        }
        AcousticDrumConsoleHit::ToggleMicSolo(mic_index) => {
            if mic_index < ACDRUM_MIC_BUS_COUNT {
                let cur = core.active_engine().mics[mic_index].solo;
                core.active_engine_mut().mics[mic_index].solo = !cur;
            }
        }
        AcousticDrumConsoleHit::SelectKnob(_) => {}
    }
    sync_views_from_core_state(core, stage, console);
}

pub fn apply_console_knob_to_core_and_views(
    knob: DrumKnobId,
    normalized: f32,
    core: &mut AcousticDrumStudioState,
    stage: &mut AcousticDrumStageViewState,
    console: &mut AcousticDrumConsoleViewState,
) {
    let n = knob.sanitize_normalized(normalized);
    console.set_knob_norm(knob, n);
    let selected = core.selected_piece;
    let engine = core.active_engine_mut();
    match knob {
        DrumKnobId::PitchTuneHz => {
            let (min_hz, max_hz) = selected.tuning_range_hz();
            engine.piece_mut(selected).tuning_hz = min_hz + n * (max_hz - min_hz);
        }
        DrumKnobId::HeadDamping => {
            engine.piece_mut(selected).damping = n;
        }
        DrumKnobId::SnareTension => {
            engine.piece_mut(DrumPieceId::Snare).snare_wire_tension = n;
        }
        DrumKnobId::SnareSympathy => {
            engine.piece_mut(DrumPieceId::Snare).snare_sympathetic_gain = n;
        }
        DrumKnobId::GlobalBleed => {
            engine.global_bleed_scale = n * 1.5;
        }
        DrumKnobId::BusDriveDb => {
            engine.master_drive = n;
        }
    }
    sync_views_from_core_state(core, stage, console);
}

#[must_use]
pub fn active_preset_display_name_zh(core: &AcousticDrumStudioState) -> &'static str {
    let idx = active_preset_index(core);
    let presets = commercial_acdrum_presets();
    presets
        .get(idx)
        .map_or("枫木竞技场大鼓组", |preset| preset.name_zh)
}
