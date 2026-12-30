use crate::BLOCK_FRAMES;
use crate::channel_vocoder_talkbox_dsp::{
    ChannelVocoderTalkboxDsp, DspCarrierSource, DspSibilanceMode, DspVocoderMode, DspVocoderParams,
    VocoderMeterSnapshot,
};
use crate::smoother::param_key_hash;

const HASH_ENGINE_MODE: u64 = param_key_hash("engine_mode");
const HASH_ACTIVE_BANDS: u64 = param_key_hash("active_bands");
const HASH_SCALE_MODE: u64 = param_key_hash("scale_mode");
const HASH_MIN_HZ: u64 = param_key_hash("min_hz");
const HASH_MAX_HZ: u64 = param_key_hash("max_hz");
const HASH_ENV_ATTACK_MS: u64 = param_key_hash("env_attack_ms");
const HASH_ENV_RELEASE_MS: u64 = param_key_hash("env_release_ms");
const HASH_FORMANT_SHIFT: u64 = param_key_hash("formant_shift_semitones");
const HASH_BANDWIDTH_SCALE: u64 = param_key_hash("bandwidth_scale");
const HASH_FREEZE_ENABLED: u64 = param_key_hash("freeze_enabled");
const HASH_LPC_ORDER: u64 = param_key_hash("lpc_order");
const HASH_SIBILANCE_MODE: u64 = param_key_hash("sibilance_mode");
const HASH_SIBILANCE_SENS: u64 = param_key_hash("sibilance_sensitivity");
const HASH_SIBILANCE_LEVEL: u64 = param_key_hash("sibilance_level_linear");
const HASH_CARRIER_SOURCE: u64 = param_key_hash("carrier_source");
const HASH_CARRIER_OCTAVE: u64 = param_key_hash("carrier_octave_shift");
const HASH_CARRIER_DETUNE: u64 = param_key_hash("carrier_detune_cents");
const HASH_CARRIER_PW: u64 = param_key_hash("carrier_pulse_width");
const HASH_CARRIER_SPREAD: u64 = param_key_hash("carrier_stereo_spread");
const HASH_CARRIER_HOLD: u64 = param_key_hash("carrier_chord_hold");
const HASH_CARRIER_LEVEL: u64 = param_key_hash("carrier_level_linear");
const HASH_DRY_WET: u64 = param_key_hash("dry_wet");
const HASH_OUTPUT_TRIM: u64 = param_key_hash("output_trim_linear");
const HASH_BYPASS: u64 = param_key_hash("bypass");

#[must_use]
pub const fn dsp_mode_from_u8(index: u8) -> DspVocoderMode {
    match index {
        0 => DspVocoderMode::AnalogFilterBank,
        1 => DspVocoderMode::ModernErbBank,
        2 => DspVocoderMode::LpcTalkbox,
        _ => DspVocoderMode::SpectralCrossSynth,
    }
}

#[must_use]
pub const fn dsp_carrier_from_u8(index: u8) -> DspCarrierSource {
    match index {
        0 => DspCarrierSource::PolySaw,
        1 => DspCarrierSource::PolyPulsePwm,
        2 => DspCarrierSource::SuperSaw,
        3 => DspCarrierSource::ChoirNoise,
        _ => DspCarrierSource::ExternalSidechain,
    }
}

#[must_use]
pub const fn dsp_sibilance_from_u8(index: u8) -> DspSibilanceMode {
    match index {
        0 => DspSibilanceMode::Off,
        1 => DspSibilanceMode::NoiseInjection,
        _ => DspSibilanceMode::HighPassDryBypass,
    }
}

#[derive(Debug, Clone)]
pub struct ChannelVocoderStudioNodeState {
    engine: ChannelVocoderTalkboxDsp,
    params: DspVocoderParams,
    bypass: bool,
    last_telemetry: VocoderMeterSnapshot,
}

impl ChannelVocoderStudioNodeState {
    #[must_use]
    pub fn new(sample_rate_hz: f64, params: DspVocoderParams, bypass: bool) -> Self {
        let sr = if sample_rate_hz.is_finite() && sample_rate_hz >= 8_000.0 {
            sample_rate_hz as f32
        } else {
            48_000.0
        };
        let mut engine = ChannelVocoderTalkboxDsp::new(sr);
        engine.update_params(&params);
        let last_telemetry = engine.meter_snapshot();
        Self {
            engine,
            params,
            bypass,
            last_telemetry,
        }
    }

    pub fn reset(&mut self) {
        self.engine.reset();
        self.engine.update_params(&self.params);
        self.last_telemetry = self.engine.meter_snapshot();
    }

    #[must_use]
    pub const fn latency_samples(&self) -> usize {
        0
    }

    #[must_use]
    pub fn telemetry(&self) -> VocoderMeterSnapshot {
        self.last_telemetry
    }

    #[must_use]
    pub fn params(&self) -> DspVocoderParams {
        self.params
    }

    pub fn set_full_params(&mut self, params: &DspVocoderParams) {
        self.params = *params;
        self.engine.update_params(params);
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.bypass = bypass;
    }

    pub fn note_on(&mut self, midi_note: u8, velocity: f32) {
        let vel = if velocity.is_finite() {
            velocity.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.engine.note_on(midi_note, vel);
    }

    pub fn note_off(&mut self, midi_note: u8) {
        self.engine.note_off(midi_note);
    }

    pub fn process_chunk_in_place(&mut self, left: &mut [f32], right: &mut [f32]) {
        let frames = left.len().min(right.len()).min(BLOCK_FRAMES);
        if frames == 0 {
            return;
        }
        if self.bypass {
            for i in 0..frames {
                if !left[i].is_finite() {
                    left[i] = 0.0;
                }
                if !right[i].is_finite() {
                    right[i] = 0.0;
                }
            }
            return;
        }
        let mut mod_l = [0.0_f32; BLOCK_FRAMES];
        let mut mod_r = [0.0_f32; BLOCK_FRAMES];
        let ext_zero = [0.0_f32; BLOCK_FRAMES];
        let mut out_l = [0.0_f32; BLOCK_FRAMES];
        let mut out_r = [0.0_f32; BLOCK_FRAMES];
        for i in 0..frames {
            mod_l[i] = if left[i].is_finite() { left[i] } else { 0.0 };
            mod_r[i] = if right[i].is_finite() { right[i] } else { 0.0 };
        }
        self.engine.process_block(
            &mod_l[..frames],
            &mod_r[..frames],
            &ext_zero[..frames],
            &ext_zero[..frames],
            &mut out_l[..frames],
            &mut out_r[..frames],
        );
        left[..frames].copy_from_slice(&out_l[..frames]);
        right[..frames].copy_from_slice(&out_r[..frames]);
        self.last_telemetry = self.engine.meter_snapshot();
    }

    pub fn process_dual_input_chunk(
        &mut self,
        mod_l: &[f32],
        mod_r: &[f32],
        ext_carrier_l: &[f32],
        ext_carrier_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        let frames = mod_l
            .len()
            .min(mod_r.len())
            .min(ext_carrier_l.len())
            .min(ext_carrier_r.len())
            .min(out_l.len())
            .min(out_r.len());
        if frames == 0 {
            return;
        }
        if self.bypass {
            for i in 0..frames {
                out_l[i] = if mod_l[i].is_finite() { mod_l[i] } else { 0.0 };
                out_r[i] = if mod_r[i].is_finite() { mod_r[i] } else { 0.0 };
            }
            return;
        }
        let mut offset = 0usize;
        while offset < frames {
            let chunk = (frames - offset).min(BLOCK_FRAMES);
            self.engine.process_block(
                &mod_l[offset..offset + chunk],
                &mod_r[offset..offset + chunk],
                &ext_carrier_l[offset..offset + chunk],
                &ext_carrier_r[offset..offset + chunk],
                &mut out_l[offset..offset + chunk],
                &mut out_r[offset..offset + chunk],
            );
            offset += chunk;
        }
        self.last_telemetry = self.engine.meter_snapshot();
    }

    fn commit_params(&mut self) -> bool {
        self.engine.update_params(&self.params);
        true
    }
}

pub(crate) fn channel_vocoder_studio_set_float(
    node: &mut ChannelVocoderStudioNodeState,
    param_hash: u64,
    value: f64,
) -> bool {
    if !value.is_finite() {
        return false;
    }
    match param_hash {
        HASH_ENGINE_MODE => {
            node.params.mode = dsp_mode_from_u8(value.round().clamp(0.0, 3.0) as u8);
            node.commit_params()
        }
        HASH_ACTIVE_BANDS => {
            node.params.active_bands = value.round().clamp(8.0, 32.0) as usize;
            node.commit_params()
        }
        HASH_SCALE_MODE => {
            node.params.scale_mode = value.round().clamp(0.0, 2.0) as u8;
            node.commit_params()
        }
        HASH_MIN_HZ => {
            node.params.min_hz = value.clamp(40.0, 500.0) as f32;
            node.commit_params()
        }
        HASH_MAX_HZ => {
            node.params.max_hz = value.clamp(2000.0, 16000.0) as f32;
            node.commit_params()
        }
        HASH_ENV_ATTACK_MS => {
            node.params.env_attack_ms = value.clamp(0.5, 80.0) as f32;
            node.commit_params()
        }
        HASH_ENV_RELEASE_MS => {
            node.params.env_release_ms = value.clamp(5.0, 400.0) as f32;
            node.commit_params()
        }
        HASH_FORMANT_SHIFT => {
            node.params.formant_shift_semitones = value.clamp(-12.0, 12.0) as f32;
            node.commit_params()
        }
        HASH_BANDWIDTH_SCALE => {
            node.params.bandwidth_scale = value.clamp(0.25, 2.0) as f32;
            node.commit_params()
        }
        HASH_FREEZE_ENABLED => {
            node.params.freeze_enabled = value >= 0.5;
            node.commit_params()
        }
        HASH_LPC_ORDER => {
            node.params.lpc_order = value.round().clamp(8.0, 16.0) as usize;
            node.commit_params()
        }
        HASH_SIBILANCE_MODE => {
            node.params.sibilance_mode = dsp_sibilance_from_u8(value.round().clamp(0.0, 2.0) as u8);
            node.commit_params()
        }
        HASH_SIBILANCE_SENS => {
            node.params.sibilance_sensitivity = value.clamp(0.0, 1.0) as f32;
            node.commit_params()
        }
        HASH_SIBILANCE_LEVEL => {
            node.params.sibilance_level_linear = value.clamp(0.0, 2.0) as f32;
            node.commit_params()
        }
        HASH_CARRIER_SOURCE => {
            node.params.carrier_source = dsp_carrier_from_u8(value.round().clamp(0.0, 4.0) as u8);
            node.commit_params()
        }
        HASH_CARRIER_OCTAVE => {
            node.params.carrier_octave_shift = value.round().clamp(-2.0, 2.0) as i8;
            node.commit_params()
        }
        HASH_CARRIER_DETUNE => {
            node.params.carrier_detune_cents = value.clamp(0.0, 50.0) as f32;
            node.commit_params()
        }
        HASH_CARRIER_PW => {
            node.params.carrier_pulse_width = value.clamp(0.05, 0.95) as f32;
            node.commit_params()
        }
        HASH_CARRIER_SPREAD => {
            node.params.carrier_stereo_spread = value.clamp(0.0, 1.0) as f32;
            node.commit_params()
        }
        HASH_CARRIER_HOLD => {
            node.params.carrier_chord_hold = value >= 0.5;
            node.commit_params()
        }
        HASH_CARRIER_LEVEL => {
            node.params.carrier_level_linear = value.clamp(0.0, 2.0) as f32;
            node.commit_params()
        }
        HASH_DRY_WET => {
            node.params.dry_wet_mix = value.clamp(0.0, 1.0) as f32;
            node.commit_params()
        }
        HASH_OUTPUT_TRIM => {
            node.params.output_trim_linear = value.clamp(0.0, 2.0) as f32;
            node.commit_params()
        }
        HASH_BYPASS => {
            node.bypass = value >= 0.5;
            true
        }
        _ => false,
    }
}
