use std::ops::Range;

use unbound_daw_core::acoustic_drum_model::{
    ACDRUM_MIC_BUS_COUNT, ACDRUM_PIECE_COUNT, AcousticDrumStudioState,
};
use unbound_daw_core::acoustic_drum_studio_bridge::{
    gm_midi_note_to_drum_piece, room_profile_to_index, shell_material_to_index,
};

use crate::acoustic_drum_kit_dsp::{
    AcousticDrumDspParams, AcousticDrumKitDsp, AcousticDrumMeterSnapshot, DrumHitEvent,
    MicBusDspParams, PieceDspParams,
};
use crate::smoother::param_key_hash;

const HASH_SHELL_MATERIAL: u64 = param_key_hash("shell_material");
const HASH_ROOM_PROFILE: u64 = param_key_hash("room_profile");
const HASH_SELECTED_PIECE: u64 = param_key_hash("selected_piece");
const HASH_TUNING_HZ: u64 = param_key_hash("tuning_hz");
const HASH_DAMPING: u64 = param_key_hash("damping");
const HASH_STRIKE_RADIUS: u64 = param_key_hash("strike_radius");
const HASH_SNARE_WIRE_TENSION: u64 = param_key_hash("snare_wire_tension");
const HASH_SNARE_SYMPATHETIC_GAIN: u64 = param_key_hash("snare_sympathetic_gain");
const HASH_HIHAT_OPENNESS: u64 = param_key_hash("hihat_openness");
const HASH_OVERHEAD_HEIGHT_M: u64 = param_key_hash("overhead_height_m");
const HASH_OVERHEAD_SPREAD_M: u64 = param_key_hash("overhead_spread_m");
const HASH_ROOM_DISTANCE_M: u64 = param_key_hash("room_distance_m");
const HASH_ROOM_WIDTH_M: u64 = param_key_hash("room_width_m");
const HASH_ROOM_DECAY_S: u64 = param_key_hash("room_decay_s");
const HASH_GLOBAL_BLEED_SCALE: u64 = param_key_hash("global_bleed_scale");
const HASH_MASTER_DRIVE: u64 = param_key_hash("master_drive");
const HASH_MASTER_OUTPUT_DB: u64 = param_key_hash("master_output_db");
const HASH_SNARE_BOTTOM_PHASE_INVERT: u64 = param_key_hash("snare_bottom_phase_invert");
const HASH_BYPASS: u64 = param_key_hash("bypass");

#[inline]
fn db_to_linear(db: f32) -> f32 {
    if !db.is_finite() {
        return 1.0;
    }
    10.0_f32.powf(db.clamp(-60.0, 24.0) / 20.0)
}

#[inline]
fn flush_and_sanitize(sample: f32) -> f32 {
    if !sample.is_finite() || sample.abs() < 1.0e-20_f32 {
        0.0
    } else {
        sample.clamp(-4.0, 4.0)
    }
}

#[must_use]
pub fn dsp_params_from_core_state(state: &AcousticDrumStudioState) -> AcousticDrumDspParams {
    let clean = state.sanitized();
    let engine = clean.active_engine();
    let mut pieces = [PieceDspParams::default(); ACDRUM_PIECE_COUNT];
    for (idx, dst) in pieces.iter_mut().enumerate() {
        let src = &engine.pieces[idx];
        *dst = PieceDspParams {
            tuning_hz: src.tuning_hz,
            shell_material_index: shell_material_to_index(src.shell_material),
            damping: src.damping,
            strike_radius: src.strike_radius,
            snare_wire_tension: src.snare_wire_tension,
            snare_sympathetic_gain: src.snare_sympathetic_gain,
            hihat_openness: src.hihat_openness,
            gain_linear: db_to_linear(src.piece_gain_db),
            pan: src.piece_pan,
            muted: src.muted,
        };
    }

    let mut mics = [MicBusDspParams::default(); ACDRUM_MIC_BUS_COUNT];
    for (idx, dst) in mics.iter_mut().enumerate() {
        let src = &engine.mics[idx];
        *dst = MicBusDspParams {
            gain_linear: db_to_linear(src.gain_db),
            pan: src.pan,
            phase_invert: src.phase_invert,
            hpf_hz: src.hpf_hz,
            bleed_amount: src.bleed_amount,
            muted: src.muted,
            solo: src.solo,
        };
    }

    AcousticDrumDspParams {
        pieces,
        mics,
        overhead_height_m: engine.geometry.overhead_height_m,
        overhead_spread_m: engine.geometry.overhead_spread_m,
        room_distance_m: engine.geometry.room_distance_m,
        room_width_m: engine.geometry.room_width_m,
        room_profile_index: room_profile_to_index(engine.geometry.room_profile),
        room_decay_s: engine.geometry.room_decay_s,
        global_bleed_scale: engine.global_bleed_scale,
        master_drive: 1.0 + engine.master_drive.clamp(0.0, 2.0),
        master_output_linear: db_to_linear(engine.master_output_db),
    }
}

pub struct AcousticDrumStudioNode {
    engine: AcousticDrumKitDsp,
    sample_rate_hz: f32,
    params: AcousticDrumDspParams,
    selected_piece: usize,
    bypass: bool,
    hihat_cc4_openness: f32,
    last_telemetry: AcousticDrumMeterSnapshot,
}

impl std::fmt::Debug for AcousticDrumStudioNode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AcousticDrumStudioNode")
            .field("sample_rate_hz", &self.sample_rate_hz)
            .field("selected_piece", &self.selected_piece)
            .field("bypass", &self.bypass)
            .field("hihat_cc4_openness", &self.hihat_cc4_openness)
            .finish()
    }
}

impl Clone for AcousticDrumStudioNode {
    fn clone(&self) -> Self {
        let mut engine = AcousticDrumKitDsp::new(self.sample_rate_hz);
        engine.update_params(&self.params);
        Self {
            engine,
            sample_rate_hz: self.sample_rate_hz,
            params: self.params.clone(),
            selected_piece: self.selected_piece,
            bypass: self.bypass,
            hihat_cc4_openness: self.hihat_cc4_openness,
            last_telemetry: self.last_telemetry,
        }
    }
}

impl AcousticDrumStudioNode {
    #[must_use]
    pub fn new(sample_rate_hz: f64, params: AcousticDrumDspParams, bypass: bool) -> Self {
        let sr = if sample_rate_hz.is_finite() {
            (sample_rate_hz as f32).clamp(8_000.0, 384_000.0)
        } else {
            48_000.0
        };
        let mut engine = AcousticDrumKitDsp::new(sr);
        engine.update_params(&params);
        let hihat_cc4_openness = params.pieces[2].hihat_openness.clamp(0.0, 1.0);
        Self {
            engine,
            sample_rate_hz: sr,
            params,
            selected_piece: 1,
            bypass,
            hihat_cc4_openness,
            last_telemetry: AcousticDrumMeterSnapshot::default(),
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f64) {
        if sample_rate_hz.is_finite() {
            let sr = (sample_rate_hz as f32).clamp(8_000.0, 384_000.0);
            self.sample_rate_hz = sr;
            self.engine.set_sample_rate(sr);
        }
    }

    pub fn apply_core_state(&mut self, state: &AcousticDrumStudioState) {
        self.params = dsp_params_from_core_state(state);
        self.selected_piece = state.selected_piece.index();
        self.hihat_cc4_openness = self.params.pieces[2].hihat_openness.clamp(0.0, 1.0);
        self.engine.update_params(&self.params);
    }

    pub fn apply_dsp_params(&mut self, params: AcousticDrumDspParams) {
        self.params = params;
        self.hihat_cc4_openness = self.params.pieces[2].hihat_openness.clamp(0.0, 1.0);
        self.engine.update_params(&self.params);
    }

    #[must_use]
    pub const fn params(&self) -> &AcousticDrumDspParams {
        &self.params
    }

    #[must_use]
    pub const fn last_telemetry(&self) -> AcousticDrumMeterSnapshot {
        self.last_telemetry
    }

    #[must_use]
    pub fn active_voice_count(&self) -> usize {
        usize::from(self.last_telemetry.active_voices)
    }

    pub fn trigger_hit(&mut self, event: DrumHitEvent) {
        self.engine.trigger_hit(event);
    }

    pub fn choke_hihat(&mut self, decay_ms: f32) {
        self.engine.choke_hihat(decay_ms);
    }

    pub fn set_hihat_cc4(&mut self, cc_value: u8) {
        let openness = (f32::from(cc_value) / 127.0).clamp(0.0, 1.0);
        self.hihat_cc4_openness = openness;
        self.params.pieces[2].hihat_openness = openness;
        self.engine.update_params(&self.params);
        if openness < 0.12 {
            self.engine.choke_hihat(18.0);
        }
    }

    pub fn note_on(&mut self, pitch: u8, velocity: u8) {
        let Some(mapping) = gm_midi_note_to_drum_piece(pitch) else {
            return;
        };
        let vel = (f32::from(velocity) / 127.0).clamp(0.01, 1.0);
        let piece_idx = mapping.piece.index();
        let openness = mapping
            .hihat_openness_override
            .unwrap_or(self.hihat_cc4_openness);
        if mapping.choke_hihat {
            self.engine.choke_hihat(16.0);
        }
        self.engine.trigger_hit(DrumHitEvent {
            piece_index: piece_idx as u8,
            velocity: vel,
            strike_radius: self.params.pieces[piece_idx].strike_radius,
            hihat_openness: openness,
            sample_offset: 0,
        });
    }

    pub fn note_off(&mut self, _pitch: u8) {}

    pub fn all_notes_off(&mut self) {
        self.engine.reset();
        self.last_telemetry = self.engine.meter_snapshot();
    }

    pub fn reset(&mut self) {
        self.engine.reset();
        self.last_telemetry = AcousticDrumMeterSnapshot::default();
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        let v = value as f32;
        let idx = self.selected_piece.min(ACDRUM_PIECE_COUNT - 1);
        let matched = if param_hash == HASH_SELECTED_PIECE {
            self.selected_piece = (v.round().clamp(0.0, 7.0)) as usize;
            true
        } else if param_hash == HASH_TUNING_HZ {
            self.params.pieces[idx].tuning_hz = v.clamp(35.0, 1800.0);
            true
        } else if param_hash == HASH_DAMPING {
            self.params.pieces[idx].damping = v.clamp(0.0, 1.0);
            true
        } else if param_hash == HASH_STRIKE_RADIUS {
            self.params.pieces[idx].strike_radius = v.clamp(0.0, 1.0);
            true
        } else if param_hash == HASH_SNARE_WIRE_TENSION {
            self.params.pieces[1].snare_wire_tension = v.clamp(0.0, 1.0);
            true
        } else if param_hash == HASH_SNARE_SYMPATHETIC_GAIN {
            self.params.pieces[1].snare_sympathetic_gain = v.clamp(0.0, 1.0);
            true
        } else if param_hash == HASH_HIHAT_OPENNESS {
            let open = v.clamp(0.0, 1.0);
            self.hihat_cc4_openness = open;
            self.params.pieces[2].hihat_openness = open;
            true
        } else if param_hash == HASH_OVERHEAD_HEIGHT_M {
            self.params.overhead_height_m = v.clamp(1.2, 3.5);
            true
        } else if param_hash == HASH_OVERHEAD_SPREAD_M {
            self.params.overhead_spread_m = v.clamp(0.2, 3.0);
            true
        } else if param_hash == HASH_ROOM_DISTANCE_M {
            self.params.room_distance_m = v.clamp(1.5, 12.0);
            true
        } else if param_hash == HASH_ROOM_WIDTH_M {
            self.params.room_width_m = v.clamp(0.5, 10.0);
            true
        } else if param_hash == HASH_ROOM_DECAY_S {
            self.params.room_decay_s = v.clamp(0.1, 4.5);
            true
        } else if param_hash == HASH_GLOBAL_BLEED_SCALE {
            self.params.global_bleed_scale = v.clamp(0.0, 1.5);
            true
        } else if param_hash == HASH_MASTER_DRIVE {
            self.params.master_drive = 1.0 + v.clamp(0.0, 2.0);
            true
        } else if param_hash == HASH_MASTER_OUTPUT_DB {
            self.params.master_output_linear = db_to_linear(v.clamp(-36.0, 12.0));
            true
        } else if param_hash == HASH_SNARE_BOTTOM_PHASE_INVERT {
            self.params.mics[2].phase_invert = v >= 0.5;
            true
        } else if param_hash == HASH_BYPASS {
            self.bypass = v >= 0.5;
            true
        } else {
            false
        };
        if matched {
            self.engine.update_params(&self.params);
        }
        matched
    }

    pub fn set_enum_index_by_hash(&mut self, param_hash: u64, index: u16) -> bool {
        let idx_u8 = (index as u8).min(4);
        let matched = if param_hash == HASH_SHELL_MATERIAL {
            let piece_idx = self.selected_piece.min(ACDRUM_PIECE_COUNT - 1);
            self.params.pieces[piece_idx].shell_material_index = idx_u8;
            true
        } else if param_hash == HASH_ROOM_PROFILE {
            self.params.room_profile_index = (index as u8).min(3);
            true
        } else {
            false
        };
        if matched {
            self.engine.update_params(&self.params);
        }
        matched
    }

    pub fn process_block_f32(
        &mut self,
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> AcousticDrumMeterSnapshot {
        let frames = out_l.len().min(out_r.len());
        if self.bypass {
            for i in 0..frames {
                out_l[i] = 0.0;
                out_r[i] = 0.0;
            }
            self.last_telemetry = AcousticDrumMeterSnapshot::default();
            return self.last_telemetry;
        }
        self.engine
            .process_stereo(&[], &mut out_l[..frames], &mut out_r[..frames]);
        for i in 0..frames {
            out_l[i] = flush_and_sanitize(out_l[i]);
            out_r[i] = flush_and_sanitize(out_r[i]);
        }
        self.last_telemetry = self.engine.meter_snapshot();
        self.last_telemetry
    }

    pub fn render_offline_f32(
        &mut self,
        events: &[DrumHitEvent],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> AcousticDrumMeterSnapshot {
        let frames = out_l.len().min(out_r.len());
        if self.bypass {
            for i in 0..frames {
                out_l[i] = 0.0;
                out_r[i] = 0.0;
            }
            self.last_telemetry = AcousticDrumMeterSnapshot::default();
            return self.last_telemetry;
        }
        let (l, r) = AcousticDrumKitDsp::render_offline_stereo(
            self.sample_rate_hz,
            &self.params,
            events,
            frames,
        );
        for i in 0..frames {
            out_l[i] = flush_and_sanitize(l[i]);
            out_r[i] = flush_and_sanitize(r[i]);
        }
        self.last_telemetry = self.engine.meter_snapshot();
        self.last_telemetry
    }

    pub fn process_range(&mut self, out_l: &mut [f64], out_r: &mut [f64], range: Range<usize>) {
        let end = range.end.min(out_l.len()).min(out_r.len());
        let mut offset = range.start;
        let mut buf_l = [0.0_f32; crate::BLOCK_FRAMES];
        let mut buf_r = [0.0_f32; crate::BLOCK_FRAMES];
        while offset < end {
            let chunk = (end - offset).min(crate::BLOCK_FRAMES);
            self.process_block_f32(&mut buf_l[..chunk], &mut buf_r[..chunk]);
            for i in 0..chunk {
                out_l[offset + i] = f64::from(buf_l[i]);
                out_r[offset + i] = f64::from(buf_r[i]);
            }
            offset += chunk;
        }
    }
}
