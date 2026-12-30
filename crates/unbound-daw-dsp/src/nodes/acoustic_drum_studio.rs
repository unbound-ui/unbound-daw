use std::fmt;
use std::ops::Range;

use unbound_daw_core::acoustic_drum_model::{
    ACDRUM_MIC_BUS_COUNT, ACDRUM_PIECE_COUNT, AcousticDrumEngineState, AcousticDrumStudioState,
    DrumPieceId,
};
use unbound_daw_core::acoustic_drum_studio_bridge::{
    gm_midi_note_to_drum_piece, is_cymbal_piece, room_profile_index, shell_material_index,
};

use crate::BLOCK_FRAMES;
use crate::acoustic_drum_kit_dsp::{
    AcousticDrumDspParams, AcousticDrumKitDsp, AcousticDrumMeterSnapshot, DrumHitEvent,
    MicBusDspParams, PieceDspParams,
};
use crate::numeric_stability::sanitize_and_flush_f32;

const MAX_PENDING_HITS: usize = 64;

const fn fnv1a_64_const(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut idx = 0usize;
    while idx < bytes.len() {
        hash ^= bytes[idx] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        idx += 1;
    }
    hash
}

const HASH_SHELL_MATERIAL: u64 = fnv1a_64_const(b"shell_material");
const HASH_ROOM_PROFILE: u64 = fnv1a_64_const(b"room_profile");
const HASH_KICK_TUNING_HZ: u64 = fnv1a_64_const(b"kick_tuning_hz");
const HASH_SNARE_TUNING_HZ: u64 = fnv1a_64_const(b"snare_tuning_hz");
const HASH_SNARE_DAMPING: u64 = fnv1a_64_const(b"snare_damping");
const HASH_SNARE_WIRE_TENSION: u64 = fnv1a_64_const(b"snare_wire_tension");
const HASH_SNARE_SYMPATHETIC_GAIN: u64 = fnv1a_64_const(b"snare_sympathetic_gain");
const HASH_HIHAT_OPENNESS: u64 = fnv1a_64_const(b"hihat_openness");
const HASH_OVERHEAD_HEIGHT_M: u64 = fnv1a_64_const(b"overhead_height_m");
const HASH_OVERHEAD_SPREAD_M: u64 = fnv1a_64_const(b"overhead_spread_m");
const HASH_ROOM_DISTANCE_M: u64 = fnv1a_64_const(b"room_distance_m");
const HASH_ROOM_WIDTH_M: u64 = fnv1a_64_const(b"room_width_m");
const HASH_ROOM_DECAY_S: u64 = fnv1a_64_const(b"room_decay_s");
const HASH_GLOBAL_BLEED_SCALE: u64 = fnv1a_64_const(b"global_bleed_scale");
const HASH_SNARE_BOTTOM_PHASE_INVERT: u64 = fnv1a_64_const(b"snare_bottom_phase_invert");
const HASH_MASTER_DRIVE: u64 = fnv1a_64_const(b"master_drive");
const HASH_MASTER_OUTPUT_DB: u64 = fnv1a_64_const(b"master_output_db");

#[inline]
fn db_to_linear(db: f32) -> f32 {
    if !db.is_finite() {
        return 1.0;
    }
    10.0_f32.powf(db.clamp(-60.0, 24.0) * 0.05)
}

#[inline]
fn clamp_finite(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback.clamp(min, max)
    }
}

#[must_use]
pub fn map_core_engine_to_dsp_params(engine: &AcousticDrumEngineState) -> AcousticDrumDspParams {
    let mut pieces = [PieceDspParams::default(); ACDRUM_PIECE_COUNT];
    for idx in 0..ACDRUM_PIECE_COUNT {
        let src = &engine.pieces[idx];
        let (min_hz, max_hz) = src.piece_id.tuning_range_hz();
        pieces[idx] = PieceDspParams {
            tuning_hz: clamp_finite(
                src.tuning_hz,
                min_hz,
                max_hz,
                src.piece_id.default_tuning_hz(),
            ),
            shell_material_index: shell_material_index(src.shell_material).min(4),
            damping: clamp_finite(src.damping, 0.0, 1.0, 0.35),
            strike_radius: clamp_finite(src.strike_radius, 0.0, 1.0, 0.25),
            snare_wire_tension: clamp_finite(src.snare_wire_tension, 0.0, 1.0, 0.0),
            snare_sympathetic_gain: clamp_finite(src.snare_sympathetic_gain, 0.0, 1.0, 0.0),
            hihat_openness: clamp_finite(src.hihat_openness, 0.0, 1.0, 0.15),
            gain_linear: db_to_linear(src.piece_gain_db).clamp(0.0, 4.0),
            pan: clamp_finite(src.piece_pan, -1.0, 1.0, 0.0),
            muted: src.muted,
        };
    }

    let mut mics = [MicBusDspParams::default(); ACDRUM_MIC_BUS_COUNT];
    for idx in 0..ACDRUM_MIC_BUS_COUNT {
        let src = &engine.mics[idx];
        mics[idx] = MicBusDspParams {
            gain_linear: db_to_linear(src.gain_db).clamp(0.0, 4.0),
            pan: clamp_finite(src.pan, -1.0, 1.0, 0.0),
            phase_invert: src.phase_invert,
            hpf_hz: clamp_finite(src.hpf_hz, 20.0, 1_000.0, 80.0),
            bleed_amount: clamp_finite(src.bleed_amount, 0.0, 1.0, 0.4),
            muted: src.muted,
            solo: src.solo,
        };
    }

    let drive_norm = clamp_finite(engine.master_drive, 0.0, 1.0, 0.15);
    AcousticDrumDspParams {
        pieces,
        mics,
        overhead_height_m: clamp_finite(engine.geometry.overhead_height_m, 1.0, 5.0, 2.1),
        overhead_spread_m: clamp_finite(engine.geometry.overhead_spread_m, 0.2, 3.5, 1.4),
        room_distance_m: clamp_finite(engine.geometry.room_distance_m, 1.0, 12.0, 4.0),
        room_width_m: clamp_finite(engine.geometry.room_width_m, 0.5, 8.0, 3.2),
        room_profile_index: room_profile_index(engine.geometry.room_profile).min(3),
        room_decay_s: clamp_finite(engine.geometry.room_decay_s, 0.15, 4.0, 0.85),
        global_bleed_scale: clamp_finite(engine.global_bleed_scale, 0.0, 1.5, 0.65),
        master_drive: 1.0 + drive_norm * 1.8,
        master_output_linear: db_to_linear(engine.master_output_db).clamp(0.0, 4.0),
    }
}

#[must_use]
pub fn map_core_studio_to_dsp_params(state: &AcousticDrumStudioState) -> AcousticDrumDspParams {
    map_core_engine_to_dsp_params(state.active_engine())
}

pub struct AcousticDrumStudioProcessor {
    sample_rate_hz: f32,
    engine: Box<AcousticDrumKitDsp>,
    params: AcousticDrumDspParams,
    hihat_cc4_openness: f32,
    pending_hits: [DrumHitEvent; MAX_PENDING_HITS],
    pending_hit_count: usize,
    scratch_l: [f32; BLOCK_FRAMES],
    scratch_r: [f32; BLOCK_FRAMES],
    last_telemetry: AcousticDrumMeterSnapshot,
}

impl fmt::Debug for AcousticDrumStudioProcessor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AcousticDrumStudioProcessor")
            .field("sample_rate_hz", &self.sample_rate_hz)
            .field("pending_hit_count", &self.pending_hit_count)
            .field("last_telemetry", &self.last_telemetry)
            .finish()
    }
}

impl Clone for AcousticDrumStudioProcessor {
    fn clone(&self) -> Self {
        let mut engine = Box::new(AcousticDrumKitDsp::new(self.sample_rate_hz));
        engine.update_params(&self.params);
        Self {
            sample_rate_hz: self.sample_rate_hz,
            engine,
            params: self.params.clone(),
            hihat_cc4_openness: self.hihat_cc4_openness,
            pending_hits: self.pending_hits,
            pending_hit_count: self.pending_hit_count,
            scratch_l: self.scratch_l,
            scratch_r: self.scratch_r,
            last_telemetry: self.last_telemetry,
        }
    }
}

impl AcousticDrumStudioProcessor {
    #[must_use]
    pub fn new(sample_rate_hz: f64) -> Self {
        let sr = if sample_rate_hz.is_finite() && sample_rate_hz >= 8_000.0 {
            sample_rate_hz as f32
        } else {
            48_000.0
        };
        let default_core = AcousticDrumStudioState::default_studio();
        let params = map_core_studio_to_dsp_params(&default_core);
        let hihat_cc4_openness = params.pieces[DrumPieceId::HiHat.index()].hihat_openness;
        let mut engine = Box::new(AcousticDrumKitDsp::new(sr));
        engine.update_params(&params);
        let last_telemetry = engine.meter_snapshot();
        Self {
            sample_rate_hz: sr,
            engine,
            params,
            hihat_cc4_openness,
            pending_hits: [DrumHitEvent::default(); MAX_PENDING_HITS],
            pending_hit_count: 0,
            scratch_l: [0.0; BLOCK_FRAMES],
            scratch_r: [0.0; BLOCK_FRAMES],
            last_telemetry,
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f64) {
        if sample_rate_hz.is_finite() && sample_rate_hz >= 8_000.0 {
            self.sample_rate_hz = sample_rate_hz as f32;
            self.engine.set_sample_rate(self.sample_rate_hz);
        }
    }

    pub fn reset(&mut self) {
        self.engine.reset();
        self.pending_hit_count = 0;
        self.last_telemetry = self.engine.meter_snapshot();
    }

    pub fn update_dsp_params(&mut self, params: &AcousticDrumDspParams) {
        self.params = params.clone();
        self.hihat_cc4_openness = clamp_finite(
            self.params.pieces[DrumPieceId::HiHat.index()].hihat_openness,
            0.0,
            1.0,
            self.hihat_cc4_openness,
        );
        self.engine.update_params(&self.params);
    }

    pub fn apply_core_studio_state(&mut self, state: &AcousticDrumStudioState) {
        let params = map_core_studio_to_dsp_params(state);
        self.update_dsp_params(&params);
    }

    #[must_use]
    pub const fn params(&self) -> &AcousticDrumDspParams {
        &self.params
    }

    pub fn trigger_hit(&mut self, event: DrumHitEvent) {
        if self.pending_hit_count < MAX_PENDING_HITS {
            self.pending_hits[self.pending_hit_count] = event;
            self.pending_hit_count += 1;
        }
    }

    pub fn trigger_hit_immediate(&mut self, event: DrumHitEvent) {
        self.engine.trigger_hit(event);
    }

    pub fn choke_hihat(&mut self, decay_ms: f32) {
        self.engine.choke_hihat(decay_ms);
    }

    pub fn note_on(&mut self, midi_note: u8, velocity_norm: f64) {
        let vel = clamp_finite(velocity_norm as f32, 0.0, 1.0, 0.0);
        if vel <= 0.0 {
            return;
        }
        let Some((piece_id, openness_override)) = gm_midi_note_to_drum_piece(midi_note) else {
            return;
        };
        let piece_idx = piece_id.index();
        let strike_radius = self.params.pieces[piece_idx].strike_radius;
        let openness = if piece_id == DrumPieceId::HiHat {
            let resolved = openness_override.unwrap_or(self.hihat_cc4_openness);
            if resolved <= 0.12 {
                self.engine.choke_hihat(12.0);
            }
            resolved
        } else {
            0.0
        };
        self.trigger_hit(DrumHitEvent {
            piece_index: piece_idx as u8,
            velocity: vel,
            strike_radius,
            hihat_openness: openness,
            sample_offset: 0,
        });
    }

    pub fn note_off(&mut self, _midi_note: u8) {}

    pub fn control_change(&mut self, controller: u8, value_u7: u8) {
        if controller == 4 {
            let openness = (f32::from(value_u7.min(127)) / 127.0).clamp(0.0, 1.0);
            self.hihat_cc4_openness = openness;
            self.params.pieces[DrumPieceId::HiHat.index()].hihat_openness = openness;
            self.engine.update_params(&self.params);
            if openness <= 0.10 {
                self.engine.choke_hihat(14.0);
            }
        }
    }

    pub fn all_notes_off(&mut self) {
        self.pending_hit_count = 0;
        self.engine.choke_hihat(10.0);
    }

    #[must_use]
    pub fn active_voice_count(&self) -> usize {
        usize::from(self.last_telemetry.active_voices)
    }

    #[must_use]
    pub const fn last_telemetry(&self) -> AcousticDrumMeterSnapshot {
        self.last_telemetry
    }

    pub fn set_enum_index_by_hash(&mut self, param_hash: u64, index: u16) -> bool {
        match param_hash {
            HASH_SHELL_MATERIAL => {
                let mat = (index.min(4)) as u8;
                for (idx, piece_params) in self
                    .params
                    .pieces
                    .iter_mut()
                    .enumerate()
                    .take(ACDRUM_PIECE_COUNT)
                {
                    if let Some(piece) = DrumPieceId::from_index(idx)
                        && !is_cymbal_piece(piece)
                    {
                        piece_params.shell_material_index = mat;
                    }
                }
                self.engine.update_params(&self.params);
                true
            }
            HASH_ROOM_PROFILE => {
                self.params.room_profile_index = (index.min(3)) as u8;
                self.engine.update_params(&self.params);
                true
            }
            _ => false,
        }
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        let val = value as f32;
        match param_hash {
            HASH_KICK_TUNING_HZ => {
                self.params.pieces[DrumPieceId::Kick.index()].tuning_hz = val.clamp(35.0, 110.0);
            }
            HASH_SNARE_TUNING_HZ => {
                self.params.pieces[DrumPieceId::Snare.index()].tuning_hz = val.clamp(110.0, 320.0);
            }
            HASH_SNARE_DAMPING => {
                self.params.pieces[DrumPieceId::Snare.index()].damping = val.clamp(0.0, 1.0);
            }
            HASH_SNARE_WIRE_TENSION => {
                self.params.pieces[DrumPieceId::Snare.index()].snare_wire_tension =
                    val.clamp(0.0, 1.0);
            }
            HASH_SNARE_SYMPATHETIC_GAIN => {
                self.params.pieces[DrumPieceId::Snare.index()].snare_sympathetic_gain =
                    val.clamp(0.0, 1.0);
            }
            HASH_HIHAT_OPENNESS => {
                let open = val.clamp(0.0, 1.0);
                self.hihat_cc4_openness = open;
                self.params.pieces[DrumPieceId::HiHat.index()].hihat_openness = open;
            }
            HASH_OVERHEAD_HEIGHT_M => {
                self.params.overhead_height_m = val.clamp(1.0, 5.0);
            }
            HASH_OVERHEAD_SPREAD_M => {
                self.params.overhead_spread_m = val.clamp(0.2, 3.5);
            }
            HASH_ROOM_DISTANCE_M => {
                self.params.room_distance_m = val.clamp(1.0, 12.0);
            }
            HASH_ROOM_WIDTH_M => {
                self.params.room_width_m = val.clamp(0.5, 8.0);
            }
            HASH_ROOM_DECAY_S => {
                self.params.room_decay_s = val.clamp(0.15, 4.0);
            }
            HASH_GLOBAL_BLEED_SCALE => {
                self.params.global_bleed_scale = val.clamp(0.0, 1.5);
            }
            HASH_SNARE_BOTTOM_PHASE_INVERT => {
                self.params.mics[2].phase_invert = val >= 0.5;
            }
            HASH_MASTER_DRIVE => {
                self.params.master_drive = 1.0 + val.clamp(0.0, 1.0) * 1.8;
            }
            HASH_MASTER_OUTPUT_DB => {
                self.params.master_output_linear = db_to_linear(val.clamp(-24.0, 12.0));
            }
            _ => return false,
        }
        self.engine.update_params(&self.params);
        true
    }

    pub fn process_block_stereo(
        &mut self,
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> AcousticDrumMeterSnapshot {
        let frames = out_l.len().min(out_r.len());
        if frames == 0 {
            return self.last_telemetry;
        }
        let hit_count = self.pending_hit_count;
        self.pending_hit_count = 0;
        self.engine.process_stereo(
            &self.pending_hits[..hit_count],
            &mut out_l[..frames],
            &mut out_r[..frames],
        );
        for idx in 0..frames {
            out_l[idx] = sanitize_and_flush_f32(out_l[idx]);
            out_r[idx] = sanitize_and_flush_f32(out_r[idx]);
        }
        self.last_telemetry = self.engine.meter_snapshot();
        self.last_telemetry
    }

    pub fn process_range_f64(&mut self, out_l: &mut [f64], out_r: &mut [f64], range: Range<usize>) {
        let mut cursor = range.start;
        while cursor < range.end {
            let chunk = (range.end - cursor).min(BLOCK_FRAMES);
            let hit_count = self.pending_hit_count;
            self.pending_hit_count = 0;
            self.engine.process_stereo(
                &self.pending_hits[..hit_count],
                &mut self.scratch_l[..chunk],
                &mut self.scratch_r[..chunk],
            );
            for i in 0..chunk {
                out_l[cursor + i] = f64::from(sanitize_and_flush_f32(self.scratch_l[i]));
                out_r[cursor + i] = f64::from(sanitize_and_flush_f32(self.scratch_r[i]));
            }
            cursor += chunk;
        }
        self.last_telemetry = self.engine.meter_snapshot();
    }

    #[must_use]
    pub fn render_offline_stereo(
        sample_rate_hz: f32,
        params: &AcousticDrumDspParams,
        events: &[DrumHitEvent],
        num_frames: usize,
    ) -> (Vec<f32>, Vec<f32>) {
        AcousticDrumKitDsp::render_offline_stereo(sample_rate_hz, params, events, num_frames)
    }
}
