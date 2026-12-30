use unbound_daw_core::electric_piano_model::{
    ElectricPianoEngineState, ElectricPianoModelKind, ElectricPianoStudioState, PickupSwitchMode,
    TremoloMode,
};
use unbound_daw_core::electric_piano_studio_bridge::default_commercial_studio_state;

use crate::electric_piano_dsp::{
    DspEpnoModel, DspPickupSwitch, DspTremoloMode, ElectricPianoDspEngine,
    ElectricPianoMeterSnapshot, ElectricPianoRtParams,
};
use crate::numeric_stability::sanitize_and_flush_f32;
use crate::{BLOCK_FRAMES, RenderSeed};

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

const HASH_MODEL: u64 = fnv1a_64_const(b"model");
const HASH_HORIZONTAL_OFFSET: u64 = fnv1a_64_const(b"horizontal_offset");
const HASH_VERTICAL_DISTANCE: u64 = fnv1a_64_const(b"vertical_distance");
const HASH_PICKUP_BIAS: u64 = fnv1a_64_const(b"pickup_bias");
const HASH_SWITCH_MODE: u64 = fnv1a_64_const(b"switch_mode");
const HASH_HAMMER_HARDNESS: u64 = fnv1a_64_const(b"hammer_hardness");
const HASH_BELL_MIX: u64 = fnv1a_64_const(b"bell_mix");
const HASH_DAMPER_NOISE_LEVEL: u64 = fnv1a_64_const(b"damper_noise_level");
const HASH_MECHANICAL_CLICK: u64 = fnv1a_64_const(b"mechanical_click");
const HASH_VELOCITY_CURVE: u64 = fnv1a_64_const(b"velocity_curve");
const HASH_KEY_RELEASE_DECAY_MS: u64 = fnv1a_64_const(b"key_release_decay_ms");
const HASH_DRIVE_DB: u64 = fnv1a_64_const(b"drive_db");
const HASH_BASS_DB: u64 = fnv1a_64_const(b"bass_db");
const HASH_TREBLE_DB: u64 = fnv1a_64_const(b"treble_db");
const HASH_TREMOLO_MODE: u64 = fnv1a_64_const(b"tremolo_mode");
const HASH_TREMOLO_RATE_HZ: u64 = fnv1a_64_const(b"tremolo_rate_hz");
const HASH_TREMOLO_DEPTH: u64 = fnv1a_64_const(b"tremolo_depth");
const HASH_STEREO_SPREAD: u64 = fnv1a_64_const(b"stereo_spread");
const HASH_DECAY_SCALE: u64 = fnv1a_64_const(b"decay_scale");
const HASH_STEREO_WIDTH: u64 = fnv1a_64_const(b"stereo_width");
const HASH_TUNING_CENTS: u64 = fnv1a_64_const(b"tuning_cents");
const HASH_OUTPUT_TRIM_DB: u64 = fnv1a_64_const(b"output_trim_db");

#[must_use]
pub const fn map_core_model(kind: ElectricPianoModelKind) -> DspEpnoModel {
    match kind {
        ElectricPianoModelKind::Stage1973Tine => DspEpnoModel::Stage1973Tine,
        ElectricPianoModelKind::MarkI1978Bark => DspEpnoModel::MarkI1978Bark,
        ElectricPianoModelKind::Reed200AClassic => DspEpnoModel::Reed200AClassic,
        ElectricPianoModelKind::ClavinetD6Funk => DspEpnoModel::ClavinetD6Funk,
    }
}

#[must_use]
pub const fn map_core_switch(mode: PickupSwitchMode) -> DspPickupSwitch {
    match mode {
        PickupSwitchMode::FullPass => DspPickupSwitch::FullPass,
        PickupSwitchMode::LowCut => DspPickupSwitch::LowCut,
        PickupSwitchMode::MidScoop => DspPickupSwitch::MidScoop,
        PickupSwitchMode::BrightBoost => DspPickupSwitch::BrightBoost,
    }
}

#[must_use]
pub const fn map_core_tremolo(mode: TremoloMode) -> DspTremoloMode {
    match mode {
        TremoloMode::Off => DspTremoloMode::Off,
        TremoloMode::MonoBiasTremolo => DspTremoloMode::MonoBiasTremolo,
        TremoloMode::StereoAutoPan => DspTremoloMode::StereoAutoPan,
        TremoloMode::HarmonicTremolo => DspTremoloMode::HarmonicTremolo,
    }
}

#[must_use]
pub fn core_engine_state_to_rt_params(engine: &ElectricPianoEngineState) -> ElectricPianoRtParams {
    ElectricPianoRtParams {
        model: map_core_model(engine.model),
        horizontal_offset: engine.pickup.horizontal_offset,
        vertical_distance: engine.pickup.vertical_distance,
        pickup_bias: engine.pickup.pickup_bias,
        switch_mode: map_core_switch(engine.pickup.switch_mode),
        hammer_hardness: engine.action.hammer_hardness,
        bell_mix: engine.action.bell_mix,
        damper_noise_level: engine.action.damper_noise_level,
        mechanical_click: engine.action.mechanical_click,
        velocity_curve: engine.action.velocity_curve,
        key_release_decay_ms: engine.action.key_release_decay_ms,
        drive_db: engine.preamp.drive_db,
        bass_db: engine.preamp.bass_db,
        treble_db: engine.preamp.treble_db,
        tremolo_mode: map_core_tremolo(engine.preamp.tremolo_mode),
        tremolo_rate_hz: engine.preamp.tremolo_rate_hz,
        tremolo_depth: engine.preamp.tremolo_depth,
        stereo_spread: engine.preamp.stereo_spread,
        decay_scale: engine.decay_scale,
        stereo_width: engine.stereo_width,
        tuning_cents: engine.tuning_cents,
        output_trim_db: engine.output_trim_db,
    }
}

#[must_use]
pub fn core_studio_state_to_rt_params(state: &ElectricPianoStudioState) -> ElectricPianoRtParams {
    core_engine_state_to_rt_params(state.active_engine())
}

pub struct ElectricPianoStudioProcessor {
    sample_rate_hz: f32,
    params: ElectricPianoRtParams,
    engine: Box<ElectricPianoDspEngine>,
    last_telemetry: ElectricPianoMeterSnapshot,
}

impl std::fmt::Debug for ElectricPianoStudioProcessor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ElectricPianoStudioProcessor")
            .field("sample_rate_hz", &self.sample_rate_hz)
            .field("params", &self.params)
            .field("last_telemetry", &self.last_telemetry)
            .finish()
    }
}

impl Clone for ElectricPianoStudioProcessor {
    fn clone(&self) -> Self {
        let mut engine = Box::new(ElectricPianoDspEngine::new(self.sample_rate_hz));
        engine.set_params(self.params);
        Self {
            sample_rate_hz: self.sample_rate_hz,
            params: self.params,
            engine,
            last_telemetry: self.last_telemetry,
        }
    }
}

impl ElectricPianoStudioProcessor {
    #[must_use]
    pub fn new(sample_rate_hz: f64, _seed: RenderSeed) -> Self {
        let sr = clamp_sample_rate(sample_rate_hz);
        let default_state = default_commercial_studio_state();
        let params = core_studio_state_to_rt_params(&default_state);
        let mut engine = Box::new(ElectricPianoDspEngine::new(sr));
        engine.set_params(params);
        Self {
            sample_rate_hz: sr,
            params,
            engine,
            last_telemetry: ElectricPianoMeterSnapshot::default(),
        }
    }

    #[must_use]
    pub fn from_studio_state(
        sample_rate_hz: f64,
        seed: RenderSeed,
        state: &ElectricPianoStudioState,
    ) -> Self {
        let mut proc = Self::new(sample_rate_hz, seed);
        proc.apply_studio_state(state);
        proc
    }

    pub fn apply_studio_state(&mut self, state: &ElectricPianoStudioState) {
        self.apply_rt_params(core_studio_state_to_rt_params(state));
    }

    pub fn apply_rt_params(&mut self, params: ElectricPianoRtParams) {
        self.params = params;
        self.engine.set_params(params);
    }

    #[must_use]
    pub const fn current_params(&self) -> ElectricPianoRtParams {
        self.params
    }

    pub fn reset(&mut self) {
        self.engine.reset();
        self.last_telemetry = ElectricPianoMeterSnapshot::default();
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f64) {
        let sr = clamp_sample_rate(sample_rate_hz);
        self.sample_rate_hz = sr;
        *self.engine = ElectricPianoDspEngine::new(sr);
        self.engine.set_params(self.params);
        self.last_telemetry = ElectricPianoMeterSnapshot::default();
    }

    #[must_use]
    pub fn active_voice_count(&self) -> usize {
        usize::from(self.last_telemetry.active_voices)
    }

    #[must_use]
    pub const fn last_telemetry(&self) -> ElectricPianoMeterSnapshot {
        self.last_telemetry
    }

    pub fn note_on(&mut self, pitch: u8, velocity: u8) {
        let vel = (f32::from(velocity) / 127.0).clamp(0.01, 1.0);
        self.engine.note_on(pitch, vel);
    }

    pub fn note_off(&mut self, pitch: u8) {
        self.engine.note_off(pitch);
    }

    pub fn set_sustain_pedal(&mut self, down: bool) {
        self.engine.set_sustain_pedal(down);
    }

    pub fn all_notes_off(&mut self) {
        self.engine.set_sustain_pedal(false);
        for pitch in 0..=127_u8 {
            self.engine.note_off(pitch);
        }
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        let v = value as f32;
        let updated = match param_hash {
            HASH_MODEL => {
                self.params.model = match value.round().clamp(0.0, 3.0) as u16 {
                    0 => DspEpnoModel::Stage1973Tine,
                    1 => DspEpnoModel::MarkI1978Bark,
                    2 => DspEpnoModel::Reed200AClassic,
                    _ => DspEpnoModel::ClavinetD6Funk,
                };
                true
            }
            HASH_HORIZONTAL_OFFSET => {
                self.params.horizontal_offset = v.clamp(-1.0, 1.0);
                true
            }
            HASH_VERTICAL_DISTANCE => {
                self.params.vertical_distance = v.clamp(0.1, 1.0);
                true
            }
            HASH_PICKUP_BIAS => {
                self.params.pickup_bias = v.clamp(-0.5, 0.5);
                true
            }
            HASH_SWITCH_MODE => {
                self.params.switch_mode = match value.round().clamp(0.0, 3.0) as u16 {
                    0 => DspPickupSwitch::FullPass,
                    1 => DspPickupSwitch::LowCut,
                    2 => DspPickupSwitch::MidScoop,
                    _ => DspPickupSwitch::BrightBoost,
                };
                true
            }
            HASH_HAMMER_HARDNESS => {
                self.params.hammer_hardness = v.clamp(0.0, 1.0);
                true
            }
            HASH_BELL_MIX => {
                self.params.bell_mix = v.clamp(0.0, 1.0);
                true
            }
            HASH_DAMPER_NOISE_LEVEL => {
                self.params.damper_noise_level = v.clamp(0.0, 1.0);
                true
            }
            HASH_MECHANICAL_CLICK => {
                self.params.mechanical_click = v.clamp(0.0, 1.0);
                true
            }
            HASH_VELOCITY_CURVE => {
                self.params.velocity_curve = v.clamp(-1.0, 1.0);
                true
            }
            HASH_KEY_RELEASE_DECAY_MS => {
                self.params.key_release_decay_ms = v.clamp(20.0, 450.0);
                true
            }
            HASH_DRIVE_DB => {
                self.params.drive_db = v.clamp(0.0, 24.0);
                true
            }
            HASH_BASS_DB => {
                self.params.bass_db = v.clamp(-12.0, 12.0);
                true
            }
            HASH_TREBLE_DB => {
                self.params.treble_db = v.clamp(-12.0, 12.0);
                true
            }
            HASH_TREMOLO_MODE => {
                self.params.tremolo_mode = match value.round().clamp(0.0, 3.0) as u16 {
                    0 => DspTremoloMode::Off,
                    1 => DspTremoloMode::MonoBiasTremolo,
                    2 => DspTremoloMode::StereoAutoPan,
                    _ => DspTremoloMode::HarmonicTremolo,
                };
                true
            }
            HASH_TREMOLO_RATE_HZ => {
                self.params.tremolo_rate_hz = v.clamp(0.5, 14.0);
                true
            }
            HASH_TREMOLO_DEPTH => {
                self.params.tremolo_depth = v.clamp(0.0, 1.0);
                true
            }
            HASH_STEREO_SPREAD => {
                self.params.stereo_spread = v.clamp(0.0, 1.0);
                true
            }
            HASH_DECAY_SCALE => {
                self.params.decay_scale = v.clamp(0.3, 2.5);
                true
            }
            HASH_STEREO_WIDTH => {
                self.params.stereo_width = v.clamp(0.0, 1.0);
                true
            }
            HASH_TUNING_CENTS => {
                self.params.tuning_cents = v.clamp(-50.0, 50.0);
                true
            }
            HASH_OUTPUT_TRIM_DB => {
                self.params.output_trim_db = v.clamp(-24.0, 12.0);
                true
            }
            _ => false,
        };
        if updated {
            self.engine.set_params(self.params);
        }
        updated
    }

    pub fn set_enum_index_by_hash(&mut self, param_hash: u64, index: u16) -> bool {
        self.set_float_param_by_hash(param_hash, f64::from(index))
    }

    pub fn process_block_f32(
        &mut self,
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> ElectricPianoMeterSnapshot {
        let snap = self.engine.process_block(out_l, out_r);
        for s in out_l.iter_mut() {
            *s = sanitize_and_flush_f32(*s);
        }
        for s in out_r.iter_mut() {
            *s = sanitize_and_flush_f32(*s);
        }
        self.last_telemetry = snap;
        snap
    }

    pub fn render_offline_f32(
        &mut self,
        frames: usize,
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> ElectricPianoMeterSnapshot {
        let snap = self.engine.render_offline(frames, out_l, out_r);
        let len = frames.min(out_l.len()).min(out_r.len());
        for s in &mut out_l[..len] {
            *s = sanitize_and_flush_f32(*s);
        }
        for s in &mut out_r[..len] {
            *s = sanitize_and_flush_f32(*s);
        }
        self.last_telemetry = snap;
        snap
    }

    pub fn process_range(
        &mut self,
        out_l: &mut [f64; BLOCK_FRAMES],
        out_r: &mut [f64; BLOCK_FRAMES],
        range: std::ops::Range<usize>,
    ) {
        let start = range.start.min(BLOCK_FRAMES);
        let end = range.end.min(BLOCK_FRAMES);
        if start >= end {
            return;
        }
        let mut buf_l = [0.0_f32; BLOCK_FRAMES];
        let mut buf_r = [0.0_f32; BLOCK_FRAMES];
        let len = end - start;
        let _ = self.process_block_f32(&mut buf_l[..len], &mut buf_r[..len]);
        for i in 0..len {
            out_l[start + i] = f64::from(buf_l[i]);
            out_r[start + i] = f64::from(buf_r[i]);
        }
    }
}

fn clamp_sample_rate(sample_rate_hz: f64) -> f32 {
    if sample_rate_hz.is_finite() {
        sample_rate_hz.clamp(8_000.0, 384_000.0) as f32
    } else {
        48_000.0
    }
}
