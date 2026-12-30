use unbound_daw_core::guitar_fretboard_model::StringTuningProfile;
use unbound_daw_core::guitar_tab_studio_bridge::open_string_frequencies_hz;

use crate::guitar_strum_articulation_dsp::{
    ArticulationModulatorParams, BendCurve, GuitarDspTelemetry, GuitarStrumArticulationEngine,
    MAX_STRUM_STRINGS, PickDirection, ScheduledStringTrigger, SlideMode, StrumHumanizeParams,
};
use crate::smoother::flush_denormal;
use crate::{BLOCK_FRAMES, RenderSeed};

const fn param_hash(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

const HASH_PICK_DIRECTION: u64 = param_hash("pick_direction");
const HASH_STRUM_SPREAD_MS: u64 = param_hash("strum_spread_ms");
const HASH_ACCELERATION_CURVE: u64 = param_hash("acceleration_curve");
const HASH_TIMING_JITTER_MS: u64 = param_hash("timing_jitter_ms");
const HASH_VELOCITY_JITTER: u64 = param_hash("velocity_jitter");
const HASH_PICK_ANGLE_BRIGHTNESS: u64 = param_hash("pick_angle_brightness");
const HASH_SYMPATHETIC_RESONANCE_MIX: u64 = param_hash("sympathetic_resonance_mix");
const HASH_SYMPATHETIC_DECAY_SECONDS: u64 = param_hash("sympathetic_decay_seconds");
const HASH_PALM_MUTE_DEPTH: u64 = param_hash("palm_mute_depth");
const HASH_BEND_SEMITONES: u64 = param_hash("bend_semitones");
const HASH_VIBRATO_DEPTH_CENTS: u64 = param_hash("vibrato_depth_cents");
const HASH_VIBRATO_RATE_HZ: u64 = param_hash("vibrato_rate_hz");
const HASH_SLIDE_GLIDE_MS: u64 = param_hash("slide_glide_ms");
const HASH_BYPASS: u64 = param_hash("bypass");

const DEFAULT_GUITAR_SEED: RenderSeed = RenderSeed(0x6775_6974_6172_0672);

#[must_use]
pub const fn pick_direction_from_index(index: u16) -> PickDirection {
    match index {
        0 => PickDirection::Downstroke,
        1 => PickDirection::Upstroke,
        2 => PickDirection::Alternate,
        _ => PickDirection::Fingerstyle,
    }
}

#[must_use]
pub const fn pick_direction_to_index(direction: PickDirection) -> u16 {
    match direction {
        PickDirection::Downstroke => 0,
        PickDirection::Upstroke => 1,
        PickDirection::Alternate => 2,
        PickDirection::Fingerstyle => 3,
    }
}

#[derive(Debug, Clone)]
pub struct GuitarTabStudioNode {
    engine: GuitarStrumArticulationEngine,
    strum_params: StrumHumanizeParams,
    articulation_params: ArticulationModulatorParams,
    bypass: bool,
    last_telemetry: GuitarDspTelemetry,
    scratch_in_l: [f32; BLOCK_FRAMES],
    scratch_in_r: [f32; BLOCK_FRAMES],
    scratch_out_l: [f32; BLOCK_FRAMES],
    scratch_out_r: [f32; BLOCK_FRAMES],
}

impl GuitarTabStudioNode {
    #[must_use]
    pub fn new(
        sample_rate_hz: f64,
        strum_params: StrumHumanizeParams,
        articulation_params: ArticulationModulatorParams,
        bypass: bool,
    ) -> Self {
        Self::with_seed(
            sample_rate_hz,
            DEFAULT_GUITAR_SEED,
            strum_params,
            articulation_params,
            bypass,
        )
    }

    #[must_use]
    pub fn with_seed(
        sample_rate_hz: f64,
        seed: RenderSeed,
        strum_params: StrumHumanizeParams,
        articulation_params: ArticulationModulatorParams,
        bypass: bool,
    ) -> Self {
        let safe_sr = if sample_rate_hz.is_finite() && sample_rate_hz >= 8_000.0 {
            sample_rate_hz.min(384_000.0) as f32
        } else {
            48_000.0
        };
        let mut engine = GuitarStrumArticulationEngine::new(safe_sr, seed);
        engine.set_strum_params(strum_params);
        engine.set_articulation_params(articulation_params);
        Self {
            engine,
            strum_params,
            articulation_params,
            bypass,
            last_telemetry: GuitarDspTelemetry {
                active_string_mask: 0,
                current_bend_semitones: 0.0,
                sympathetic_energy: 0.0,
                palm_mute_attenuation_db: 0.0,
                peak_level: 0.0,
            },
            scratch_in_l: [0.0; BLOCK_FRAMES],
            scratch_in_r: [0.0; BLOCK_FRAMES],
            scratch_out_l: [0.0; BLOCK_FRAMES],
            scratch_out_r: [0.0; BLOCK_FRAMES],
        }
    }

    pub fn reset(&mut self) {
        self.engine.reset();
        self.last_telemetry = GuitarDspTelemetry {
            active_string_mask: 0,
            current_bend_semitones: 0.0,
            sympathetic_energy: 0.0,
            palm_mute_attenuation_db: 0.0,
            peak_level: 0.0,
        };
    }

    pub fn apply_tuning_profile(&mut self, profile: &StringTuningProfile) {
        let (count, freqs) = open_string_frequencies_hz(profile);
        self.engine.set_open_string_frequencies(count, freqs);
    }

    pub fn set_open_string_frequencies(
        &mut self,
        string_count: u8,
        freqs_hz: [f32; MAX_STRUM_STRINGS],
    ) {
        self.engine
            .set_open_string_frequencies(string_count, freqs_hz);
    }

    pub fn set_strum_params(&mut self, params: StrumHumanizeParams) {
        self.strum_params = params;
        self.engine.set_strum_params(params);
    }

    pub fn set_articulation_params(&mut self, params: ArticulationModulatorParams) {
        self.articulation_params = params;
        self.engine.set_articulation_params(params);
    }

    pub fn trigger_chord_strum(
        &mut self,
        frets: [Option<u8>; MAX_STRUM_STRINGS],
        string_count: u8,
        base_velocity: f32,
        direction: PickDirection,
    ) -> usize {
        self.engine
            .trigger_chord_strum(frets, string_count, base_velocity, direction)
    }

    pub fn pop_block_triggers(
        &mut self,
        block_frames: usize,
        out: &mut [ScheduledStringTrigger],
    ) -> usize {
        self.engine.pop_block_triggers(block_frames, out)
    }

    pub fn trigger_bend_curve(&mut self, curve: BendCurve, duration_ms: f32) {
        self.engine.trigger_bend_curve(curve, duration_ms);
    }

    pub fn trigger_slide(&mut self, from_semitones: f32, to_semitones: f32, mode: SlideMode) {
        self.engine
            .trigger_slide(from_semitones, to_semitones, mode);
    }

    #[must_use]
    pub const fn last_telemetry(&self) -> GuitarDspTelemetry {
        self.last_telemetry
    }

    #[must_use]
    pub const fn strum_params(&self) -> StrumHumanizeParams {
        self.strum_params
    }

    #[must_use]
    pub const fn articulation_params(&self) -> ArticulationModulatorParams {
        self.articulation_params
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        let v = value as f32;
        match param_hash {
            HASH_STRUM_SPREAD_MS => {
                self.strum_params.strum_spread_ms = v.clamp(0.0, 120.0);
                self.engine.set_strum_params(self.strum_params);
                true
            }
            HASH_ACCELERATION_CURVE => {
                self.strum_params.acceleration_curve = v.clamp(0.5, 2.5);
                self.engine.set_strum_params(self.strum_params);
                true
            }
            HASH_TIMING_JITTER_MS => {
                self.strum_params.timing_jitter_ms = v.clamp(0.0, 10.0);
                self.engine.set_strum_params(self.strum_params);
                true
            }
            HASH_VELOCITY_JITTER => {
                self.strum_params.velocity_jitter = v.clamp(0.0, 0.5);
                self.engine.set_strum_params(self.strum_params);
                true
            }
            HASH_PICK_ANGLE_BRIGHTNESS => {
                self.strum_params.pick_angle_brightness = v.clamp(0.0, 1.0);
                self.engine.set_strum_params(self.strum_params);
                true
            }
            HASH_SYMPATHETIC_RESONANCE_MIX => {
                self.articulation_params.sympathetic_resonance_mix = v.clamp(0.0, 1.0);
                self.engine
                    .set_articulation_params(self.articulation_params);
                true
            }
            HASH_SYMPATHETIC_DECAY_SECONDS => {
                self.articulation_params.sympathetic_decay_seconds = v.clamp(0.2, 6.0);
                self.engine
                    .set_articulation_params(self.articulation_params);
                true
            }
            HASH_PALM_MUTE_DEPTH => {
                self.articulation_params.palm_mute_depth = v.clamp(0.0, 1.0);
                self.engine
                    .set_articulation_params(self.articulation_params);
                true
            }
            HASH_BEND_SEMITONES => {
                self.articulation_params.bend_semitones = v.clamp(-4.0, 4.0);
                self.engine
                    .set_articulation_params(self.articulation_params);
                true
            }
            HASH_VIBRATO_DEPTH_CENTS => {
                self.articulation_params.vibrato_depth_cents = v.clamp(0.0, 100.0);
                self.engine
                    .set_articulation_params(self.articulation_params);
                true
            }
            HASH_VIBRATO_RATE_HZ => {
                self.articulation_params.vibrato_rate_hz = v.clamp(0.5, 12.0);
                self.engine
                    .set_articulation_params(self.articulation_params);
                true
            }
            HASH_SLIDE_GLIDE_MS => {
                self.articulation_params.slide_glide_ms = v.clamp(5.0, 500.0);
                self.engine
                    .set_articulation_params(self.articulation_params);
                true
            }
            HASH_BYPASS => {
                self.bypass = value >= 0.5;
                true
            }
            _ => false,
        }
    }

    pub fn set_enum_index_by_hash(&mut self, param_hash: u64, index: u16) -> bool {
        if param_hash == HASH_PICK_DIRECTION {
            self.strum_params.pick_direction = pick_direction_from_index(index);
            self.engine.set_strum_params(self.strum_params);
            return true;
        }
        false
    }

    pub fn process_range(
        &mut self,
        in_l: &[f64],
        in_r: &[f64],
        out_l: &mut [f64],
        out_r: &mut [f64],
        start: usize,
        end: usize,
    ) {
        let limit = end
            .min(in_l.len())
            .min(in_r.len())
            .min(out_l.len())
            .min(out_r.len());
        if start >= limit {
            return;
        }
        if self.bypass {
            for i in start..limit {
                out_l[i] = sanitize_f64(in_l[i]);
                out_r[i] = sanitize_f64(in_r[i]);
            }
            return;
        }

        let mut offset = start;
        while offset < limit {
            let chunk = (limit - offset).min(BLOCK_FRAMES);
            for i in 0..chunk {
                self.scratch_in_l[i] = sanitize_f64(in_l[offset + i]) as f32;
                self.scratch_in_r[i] = sanitize_f64(in_r[offset + i]) as f32;
            }
            self.last_telemetry = self.engine.process_block(
                &self.scratch_in_l[..chunk],
                &self.scratch_in_r[..chunk],
                &mut self.scratch_out_l[..chunk],
                &mut self.scratch_out_r[..chunk],
            );
            for i in 0..chunk {
                out_l[offset + i] = sanitize_f64(f64::from(self.scratch_out_l[i]));
                out_r[offset + i] = sanitize_f64(f64::from(self.scratch_out_r[i]));
            }
            offset += chunk;
        }
    }

    pub fn process_range_f32(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
        start: usize,
        end: usize,
    ) {
        let limit = end
            .min(in_l.len())
            .min(in_r.len())
            .min(out_l.len())
            .min(out_r.len());
        if start >= limit {
            return;
        }
        if self.bypass {
            for i in start..limit {
                out_l[i] = if in_l[i].is_finite() { in_l[i] } else { 0.0 };
                out_r[i] = if in_r[i].is_finite() { in_r[i] } else { 0.0 };
            }
            return;
        }

        let mut offset = start;
        while offset < limit {
            let chunk = (limit - offset).min(BLOCK_FRAMES);
            self.last_telemetry = self.engine.process_block(
                &in_l[offset..offset + chunk],
                &in_r[offset..offset + chunk],
                &mut out_l[offset..offset + chunk],
                &mut out_r[offset..offset + chunk],
            );
            offset += chunk;
        }
    }
}

#[inline]
fn sanitize_f64(sample: f64) -> f64 {
    if sample.is_finite() {
        flush_denormal(sample.clamp(-16.0, 16.0))
    } else {
        0.0
    }
}
