use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use unbound_daw_core::acoustic_drum_model::{
    ACDRUM_MIC_BUS_COUNT, ACDRUM_PIECE_COUNT, AbSlot, AcousticDrumStudioState, DrumPieceId,
    RoomProfileKind, ShellMaterialKind,
};
use unbound_daw_core::acoustic_drum_studio_bridge::{
    apply_commercial_preset_by_index_to_studio, evaluate_selected_piece_modal_spectrum,
    preset_index_by_id, solve_propagation_for_studio,
};
use unbound_daw_dsp::acoustic_drum_kit_dsp::{AcousticDrumMeterSnapshot, DrumHitEvent};

use crate::views::acoustic_drum_bleed_console_ui::{
    ACDRUM_CONSOLE_KNOB_COUNT, AcousticDrumConsoleHit, AcousticDrumConsoleViewState, ConsoleAbSlot,
    DrumKnobId, DrumRoomProfile, DrumShellMaterial, MicChannelState,
    apply_acoustic_drum_console_hit,
};
use crate::views::acoustic_drum_kit_stage_ui::state::{
    AcousticDrumStageAction, AcousticDrumStageViewState, DrumPieceKind, MicHandleKind,
    apply_stage_action,
};

#[inline]
fn f32_to_bits(v: f32) -> u32 {
    if v.is_finite() {
        v.to_bits()
    } else {
        0.0_f32.to_bits()
    }
}

#[inline]
fn bits_to_f32(bits: u32) -> f32 {
    let v = f32::from_bits(bits);
    if v.is_finite() { v } else { 0.0 }
}

#[must_use]
pub const fn piece_id_to_stage_kind(id: DrumPieceId) -> DrumPieceKind {
    match id {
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
pub const fn stage_kind_to_piece_id(kind: DrumPieceKind) -> DrumPieceId {
    match kind {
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
pub const fn material_core_to_console(material: ShellMaterialKind) -> DrumShellMaterial {
    match material {
        ShellMaterialKind::Maple => DrumShellMaterial::Maple,
        ShellMaterialKind::Birch => DrumShellMaterial::Birch,
        ShellMaterialKind::Mahogany => DrumShellMaterial::Mahogany,
        ShellMaterialKind::Brass => DrumShellMaterial::Brass,
        ShellMaterialKind::Steel => DrumShellMaterial::Steel,
    }
}

#[must_use]
pub const fn material_console_to_core(material: DrumShellMaterial) -> ShellMaterialKind {
    match material {
        DrumShellMaterial::Maple => ShellMaterialKind::Maple,
        DrumShellMaterial::Birch => ShellMaterialKind::Birch,
        DrumShellMaterial::Mahogany => ShellMaterialKind::Mahogany,
        DrumShellMaterial::Brass => ShellMaterialKind::Brass,
        DrumShellMaterial::Steel => ShellMaterialKind::Steel,
    }
}

#[must_use]
pub const fn room_core_to_console(profile: RoomProfileKind) -> DrumRoomProfile {
    match profile {
        RoomProfileKind::DryBooth => DrumRoomProfile::DryBooth,
        RoomProfileKind::WoodStudio => DrumRoomProfile::WoodStudio,
        RoomProfileKind::StoneLiveRoom => DrumRoomProfile::StoneLiveRoom,
        RoomProfileKind::ConcertHall => DrumRoomProfile::ConcertHall,
    }
}

#[must_use]
pub const fn room_console_to_core(profile: DrumRoomProfile) -> RoomProfileKind {
    match profile {
        DrumRoomProfile::DryBooth => RoomProfileKind::DryBooth,
        DrumRoomProfile::WoodStudio => RoomProfileKind::WoodStudio,
        DrumRoomProfile::StoneLiveRoom => RoomProfileKind::StoneLiveRoom,
        DrumRoomProfile::ConcertHall => RoomProfileKind::ConcertHall,
    }
}

#[must_use]
pub const fn slot_core_to_console(slot: AbSlot) -> ConsoleAbSlot {
    match slot {
        AbSlot::SlotA => ConsoleAbSlot::SlotA,
        AbSlot::SlotB => ConsoleAbSlot::SlotB,
    }
}

#[must_use]
pub const fn slot_console_to_core(slot: ConsoleAbSlot) -> AbSlot {
    match slot {
        ConsoleAbSlot::SlotA => AbSlot::SlotA,
        ConsoleAbSlot::SlotB => AbSlot::SlotB,
    }
}

fn db_to_fader(db: f32) -> f32 {
    if !db.is_finite() {
        return 0.75;
    }
    ((db.clamp(-36.0, 12.0) + 36.0) / 48.0).clamp(0.0, 1.0)
}

fn fader_to_db(fader: f32) -> f32 {
    if !fader.is_finite() {
        return 0.0;
    }
    (fader.clamp(0.0, 1.0) * 48.0 - 36.0).clamp(-36.0, 12.0)
}

pub struct AcousticDrumLockFreeBridge {
    piece_levels: [AtomicU32; ACDRUM_PIECE_COUNT],
    mic_peaks: [AtomicU32; ACDRUM_MIC_BUS_COUNT],
    bleed_energy_flat: [AtomicU32; ACDRUM_PIECE_COUNT * ACDRUM_MIC_BUS_COUNT],
    snare_sympathetic_level: AtomicU32,
    output_peak_l: AtomicU32,
    output_peak_r: AtomicU32,
    active_voices: AtomicU32,
    telemetry_seq: AtomicU64,
    pending_hit_piece: AtomicU32,
    pending_hit_velocity: AtomicU32,
    pending_hit_radius: AtomicU32,
    pending_hit_flag: AtomicU32,
}

impl Default for AcousticDrumLockFreeBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl AcousticDrumLockFreeBridge {
    #[must_use]
    pub fn new() -> Self {
        Self {
            piece_levels: std::array::from_fn(|_| AtomicU32::new(0)),
            mic_peaks: std::array::from_fn(|_| AtomicU32::new(0)),
            bleed_energy_flat: std::array::from_fn(|_| AtomicU32::new(0)),
            snare_sympathetic_level: AtomicU32::new(0),
            output_peak_l: AtomicU32::new(0),
            output_peak_r: AtomicU32::new(0),
            active_voices: AtomicU32::new(0),
            telemetry_seq: AtomicU64::new(0),
            pending_hit_piece: AtomicU32::new(0),
            pending_hit_velocity: AtomicU32::new(f32_to_bits(0.85)),
            pending_hit_radius: AtomicU32::new(f32_to_bits(0.2)),
            pending_hit_flag: AtomicU32::new(0),
        }
    }

    pub fn publish_telemetry(&self, snap: &AcousticDrumMeterSnapshot) {
        for (idx, slot) in self.piece_levels.iter().enumerate() {
            slot.store(f32_to_bits(snap.piece_levels[idx]), Ordering::Relaxed);
        }
        for (idx, slot) in self.mic_peaks.iter().enumerate() {
            slot.store(f32_to_bits(snap.mic_peaks[idx]), Ordering::Relaxed);
        }
        for (piece_idx, row) in snap.bleed_energy_matrix.iter().enumerate() {
            for (bus_idx, &energy) in row.iter().enumerate() {
                let flat = piece_idx * ACDRUM_MIC_BUS_COUNT + bus_idx;
                self.bleed_energy_flat[flat].store(f32_to_bits(energy), Ordering::Relaxed);
            }
        }
        self.snare_sympathetic_level
            .store(f32_to_bits(snap.snare_sympathetic_level), Ordering::Relaxed);
        self.output_peak_l
            .store(f32_to_bits(snap.output_peak_l), Ordering::Relaxed);
        self.output_peak_r
            .store(f32_to_bits(snap.output_peak_r), Ordering::Relaxed);
        self.active_voices
            .store(u32::from(snap.active_voices), Ordering::Relaxed);
        self.telemetry_seq.fetch_add(1, Ordering::Release);
    }

    #[must_use]
    pub fn read_telemetry(&self) -> AcousticDrumMeterSnapshot {
        let _seq = self.telemetry_seq.load(Ordering::Acquire);
        let mut snap = AcousticDrumMeterSnapshot::default();
        for (idx, slot) in self.piece_levels.iter().enumerate() {
            snap.piece_levels[idx] = bits_to_f32(slot.load(Ordering::Relaxed));
        }
        for (idx, slot) in self.mic_peaks.iter().enumerate() {
            snap.mic_peaks[idx] = bits_to_f32(slot.load(Ordering::Relaxed));
        }
        for (piece_idx, row) in snap.bleed_energy_matrix.iter_mut().enumerate() {
            for (bus_idx, cell) in row.iter_mut().enumerate() {
                let flat = piece_idx * ACDRUM_MIC_BUS_COUNT + bus_idx;
                *cell = bits_to_f32(self.bleed_energy_flat[flat].load(Ordering::Relaxed));
            }
        }
        snap.snare_sympathetic_level =
            bits_to_f32(self.snare_sympathetic_level.load(Ordering::Relaxed));
        snap.output_peak_l = bits_to_f32(self.output_peak_l.load(Ordering::Relaxed));
        snap.output_peak_r = bits_to_f32(self.output_peak_r.load(Ordering::Relaxed));
        snap.active_voices = self.active_voices.load(Ordering::Relaxed).min(255) as u8;
        snap
    }

    #[must_use]
    pub fn telemetry_sequence(&self) -> u64 {
        self.telemetry_seq.load(Ordering::Acquire)
    }

    pub fn push_stage_hit(&self, piece_index: u8, velocity: f32, strike_radius: f32) {
        self.pending_hit_piece
            .store(u32::from(piece_index.min(7)), Ordering::Relaxed);
        self.pending_hit_velocity
            .store(f32_to_bits(velocity.clamp(0.05, 1.0)), Ordering::Relaxed);
        self.pending_hit_radius.store(
            f32_to_bits(strike_radius.clamp(0.0, 1.0)),
            Ordering::Relaxed,
        );
        self.pending_hit_flag.store(1, Ordering::Release);
    }

    pub fn pop_stage_hit(&self) -> Option<DrumHitEvent> {
        if self.pending_hit_flag.swap(0, Ordering::AcqRel) == 0 {
            return None;
        }
        let piece_index = self.pending_hit_piece.load(Ordering::Relaxed).min(7) as u8;
        let velocity =
            bits_to_f32(self.pending_hit_velocity.load(Ordering::Relaxed)).clamp(0.05, 1.0);
        let strike_radius =
            bits_to_f32(self.pending_hit_radius.load(Ordering::Relaxed)).clamp(0.0, 1.0);
        Some(DrumHitEvent {
            piece_index,
            velocity,
            strike_radius,
            hihat_openness: 0.2,
            sample_offset: 0,
        })
    }
}

pub fn sync_views_from_studio_state(
    studio: &AcousticDrumStudioState,
    stage: &mut AcousticDrumStageViewState,
    console: &mut AcousticDrumConsoleViewState,
    sample_rate_hz: f32,
) {
    let clean = studio.sanitized();
    let engine = clean.active_engine();
    let selected = clean.selected_piece;

    stage.selected_piece = piece_id_to_stage_kind(selected);
    let sel_piece = engine.piece(selected);
    stage.strike_radius = sel_piece.strike_radius.clamp(0.0, 1.0);

    for (idx, piece_view) in stage.pieces.iter_mut().enumerate() {
        piece_view.fundamental_hz = engine.pieces[idx].tuning_hz;
    }

    let oh_half_spread = ((engine.geometry.overhead_spread_m - 0.2) / 2.8).clamp(0.0, 1.0) * 0.22;
    let oh_y = (0.34 - ((engine.geometry.overhead_height_m - 1.2) / 2.3).clamp(0.0, 1.0) * 0.14)
        .clamp(0.12, 0.40);
    stage.mics[0].pos_norm = [(0.5 - oh_half_spread).clamp(0.16, 0.46), oh_y];
    stage.mics[0].height_m = engine.geometry.overhead_height_m;
    stage.mics[1].pos_norm = [(0.5 + oh_half_spread).clamp(0.54, 0.84), oh_y];
    stage.mics[1].height_m = engine.geometry.overhead_height_m;

    let room_half_w = ((engine.geometry.room_width_m - 0.5) / 9.5).clamp(0.0, 1.0) * 0.32;
    let room_y = (0.76 + ((engine.geometry.room_distance_m - 1.5) / 10.5).clamp(0.0, 1.0) * 0.16)
        .clamp(0.70, 0.94);
    stage.mics[2].pos_norm = [(0.5 - room_half_w).clamp(0.08, 0.42), room_y];
    stage.mics[3].pos_norm = [(0.5 + room_half_w).clamp(0.58, 0.92), room_y];

    let spectrum = evaluate_selected_piece_modal_spectrum(&clean);
    let mut peak_bin = 0_usize;
    let mut peak_db = f32::NEG_INFINITY;
    for (idx, pt) in spectrum.iter().enumerate() {
        stage.modal_spectrum_db[idx] = pt.magnitude_db;
        if pt.magnitude_db > peak_db {
            peak_db = pt.magnitude_db;
            peak_bin = idx;
        }
    }
    stage.modal_peak_bin = peak_bin;

    let prop = solve_propagation_for_studio(&clean, sample_rate_hz);
    stage.bleed_matrix = prop.normalized_bleed_matrix;

    let preset_idx = preset_index_by_id(&clean.active_preset_id);
    console.active_preset_id = preset_idx;
    console.active_category_index = (preset_idx / 4) as u8;
    console.active_slot = slot_core_to_console(clean.active_slot);
    console.shell_material = material_core_to_console(sel_piece.shell_material);
    console.room_profile = room_core_to_console(engine.geometry.room_profile);
    for (idx, dst) in console.mic_channels.iter_mut().enumerate() {
        let src = &engine.mics[idx];
        *dst = MicChannelState {
            fader_level: db_to_fader(src.gain_db),
            bleed_amount: src.bleed_amount.clamp(0.0, 1.0),
            phase_inverted: src.phase_invert,
            muted: src.muted,
            soloed: src.solo,
        };
    }

    let (min_hz, max_hz) = selected.tuning_range_hz();
    let pitch_norm = if (max_hz - min_hz).abs() > 1e-3 {
        ((sel_piece.tuning_hz - min_hz) / (max_hz - min_hz)).clamp(0.0, 1.0)
    } else {
        0.5
    };
    let snare = engine.piece(DrumPieceId::Snare);
    console.knob_normalized = [
        pitch_norm,
        sel_piece.damping.clamp(0.0, 1.0),
        snare.snare_wire_tension.clamp(0.0, 1.0),
        snare.snare_sympathetic_gain.clamp(0.0, 1.0),
        (engine.global_bleed_scale / 1.5).clamp(0.0, 1.0),
        (engine.master_drive / 2.0).clamp(0.0, 1.0),
    ];
}

pub fn feed_telemetry_to_stage(
    snap: &AcousticDrumMeterSnapshot,
    stage: &mut AcousticDrumStageViewState,
) {
    for (idx, piece) in stage.pieces.iter_mut().enumerate() {
        let lvl = snap.piece_levels[idx].clamp(0.0, 1.0);
        piece.hit_level = lvl;
        if lvl > 0.05 {
            piece.ripple_phase = (piece.ripple_phase + 0.12).fract();
        }
    }
    stage.mics[0].level = snap.mic_peaks[6].clamp(0.0, 1.0);
    stage.mics[1].level = snap.mic_peaks[6].clamp(0.0, 1.0);
    stage.mics[2].level = snap.mic_peaks[7].clamp(0.0, 1.0);
    stage.mics[3].level = snap.mic_peaks[7].clamp(0.0, 1.0);
    for p in 0..ACDRUM_PIECE_COUNT {
        for b in 0..ACDRUM_MIC_BUS_COUNT {
            let energy = snap.bleed_energy_matrix[p][b];
            if energy.is_finite() && energy > 0.0 {
                stage.bleed_matrix[p][b] = energy.clamp(0.0, 1.0);
            }
        }
    }
    stage.snare_sympathy = snap.snare_sympathetic_level.clamp(0.0, 1.0);
    stage.master_peak_l = snap.output_peak_l.clamp(0.0, 1.0);
    stage.master_peak_r = snap.output_peak_r.clamp(0.0, 1.0);
}

pub fn dispatch_stage_action_bridged(
    studio: &mut AcousticDrumStudioState,
    stage: &mut AcousticDrumStageViewState,
    console: &mut AcousticDrumConsoleViewState,
    action: AcousticDrumStageAction,
    bridge: &AcousticDrumLockFreeBridge,
) {
    apply_stage_action(stage, action);
    match action {
        AcousticDrumStageAction::SelectPiece(kind) => {
            let piece_id = stage_kind_to_piece_id(kind);
            studio.selected_piece = piece_id;
            let strike_radius = studio.active_engine().piece(piece_id).strike_radius;
            bridge.push_stage_hit(piece_id.index() as u8, 0.88, strike_radius);
        }
        AcousticDrumStageAction::MoveMic { mic, pos_norm } => {
            let g = &mut studio.active_engine_mut().geometry;
            match mic {
                MicHandleKind::OverheadLeft | MicHandleKind::OverheadRight => {
                    let spread_norm = ((pos_norm[0] - 0.5).abs() / 0.22).clamp(0.0, 1.0);
                    g.overhead_spread_m = (0.2 + spread_norm * 2.8).clamp(0.2, 3.0);
                    let height_norm = ((0.34 - pos_norm[1]) / 0.14).clamp(0.0, 1.0);
                    g.overhead_height_m = (1.2 + height_norm * 2.3).clamp(1.2, 3.5);
                }
                MicHandleKind::RoomLeft | MicHandleKind::RoomRight => {
                    let width_norm = ((pos_norm[0] - 0.5).abs() / 0.32).clamp(0.0, 1.0);
                    g.room_width_m = (0.5 + width_norm * 9.5).clamp(0.5, 10.0);
                    let dist_norm = ((pos_norm[1] - 0.76) / 0.16).clamp(0.0, 1.0);
                    g.room_distance_m = (1.5 + dist_norm * 10.5).clamp(1.5, 12.0);
                }
            }
        }
        AcousticDrumStageAction::SetStrikeTarget { strike_radius, .. } => {
            let sel = studio.selected_piece;
            studio.active_engine_mut().piece_mut(sel).strike_radius = strike_radius.clamp(0.0, 1.0);
        }
        AcousticDrumStageAction::SelectBleedCell { source_piece, .. } => {
            if let Some(piece_id) = DrumPieceId::from_index(source_piece) {
                studio.selected_piece = piece_id;
            }
        }
    }
    *studio = studio.sanitized();
    sync_views_from_studio_state(studio, stage, console, 48_000.0);
}

pub fn dispatch_console_hit_bridged(
    studio: &mut AcousticDrumStudioState,
    stage: &mut AcousticDrumStageViewState,
    console: &mut AcousticDrumConsoleViewState,
    hit: AcousticDrumConsoleHit,
) {
    apply_acoustic_drum_console_hit(console, hit);
    match hit {
        AcousticDrumConsoleHit::SelectCategory(_)
        | AcousticDrumConsoleHit::PrevPreset
        | AcousticDrumConsoleHit::NextPreset => {
            let _ = apply_commercial_preset_by_index_to_studio(studio, console.active_preset_id);
        }
        AcousticDrumConsoleHit::SwitchAbSlot(slot) => {
            studio.switch_slot(slot_console_to_core(slot));
        }
        AcousticDrumConsoleHit::CopyActiveSlotToOther => {
            studio.copy_active_to_other_slot();
        }
        AcousticDrumConsoleHit::SelectShellMaterial(material) => {
            let sel = studio.selected_piece;
            studio.active_engine_mut().piece_mut(sel).shell_material =
                material_console_to_core(material);
        }
        AcousticDrumConsoleHit::SelectRoomProfile(profile) => {
            studio.active_engine_mut().geometry.room_profile = room_console_to_core(profile);
        }
        AcousticDrumConsoleHit::AdjustMicFader { mic_index, ratio } => {
            if mic_index < ACDRUM_MIC_BUS_COUNT {
                studio.active_engine_mut().mics[mic_index].gain_db = fader_to_db(ratio);
            }
        }
        AcousticDrumConsoleHit::ToggleMicPhase(mic_index) => {
            if mic_index < ACDRUM_MIC_BUS_COUNT {
                let m = &mut studio.active_engine_mut().mics[mic_index];
                m.phase_invert = !m.phase_invert;
            }
        }
        AcousticDrumConsoleHit::ToggleMicMute(mic_index) => {
            if mic_index < ACDRUM_MIC_BUS_COUNT {
                let m = &mut studio.active_engine_mut().mics[mic_index];
                m.muted = !m.muted;
            }
        }
        AcousticDrumConsoleHit::ToggleMicSolo(mic_index) => {
            if mic_index < ACDRUM_MIC_BUS_COUNT {
                let m = &mut studio.active_engine_mut().mics[mic_index];
                m.solo = !m.solo;
            }
        }
        AcousticDrumConsoleHit::SelectKnob(_) => {}
    }
    *studio = studio.sanitized();
    sync_views_from_studio_state(studio, stage, console, 48_000.0);
}

pub fn dispatch_console_knob_bridged(
    studio: &mut AcousticDrumStudioState,
    stage: &mut AcousticDrumStageViewState,
    console: &mut AcousticDrumConsoleViewState,
    knob: DrumKnobId,
    normalized: f32,
) {
    let n = knob.sanitize_normalized(normalized);
    console.set_knob_norm(knob, n);
    let sel = studio.selected_piece;
    let engine = studio.active_engine_mut();
    match knob {
        DrumKnobId::PitchTuneHz => {
            let (min_hz, max_hz) = sel.tuning_range_hz();
            engine.piece_mut(sel).tuning_hz = min_hz + (max_hz - min_hz) * n;
        }
        DrumKnobId::HeadDamping => {
            engine.piece_mut(sel).damping = n;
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
            engine.master_drive = n * 2.0;
        }
    }
    *studio = studio.sanitized();
    sync_views_from_studio_state(studio, stage, console, 48_000.0);
    let _ = ACDRUM_CONSOLE_KNOB_COUNT;
}
