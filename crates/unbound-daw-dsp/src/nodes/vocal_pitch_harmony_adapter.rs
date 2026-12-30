use crate::BLOCK_FRAMES;
use crate::RenderSeed;
use crate::smoother::param_key_hash;
use crate::vocal_formant_psola_dsp::{
    VocalFormantPsolaEngine, VocalFormantPsolaParams, VocalFormantTelemetry,
};

const HASH_LEAD_PITCH_CENTS: u64 = param_key_hash("lead_pitch_shift_cents");
const HASH_LEAD_FORMANT_CENTS: u64 = param_key_hash("lead_formant_shift_cents");
const HASH_FORMANT_PRESERVE: u64 = param_key_hash("formant_preserve_amount");
const HASH_UNVOICED_PASSTHROUGH: u64 = param_key_hash("unvoiced_passthrough_amount");
const HASH_SIBILANCE_ZCR: u64 = param_key_hash("sibilance_zcr_threshold");
const HASH_SIBILANCE_HFR: u64 = param_key_hash("sibilance_hfr_threshold");
const HASH_LEAD_GAIN: u64 = param_key_hash("lead_gain_linear");
const HASH_DRY_WET: u64 = param_key_hash("dry_wet");
const HASH_VOICE1_ENABLED: u64 = param_key_hash("voice1_enabled");
const HASH_VOICE1_PITCH: u64 = param_key_hash("voice1_pitch_cents");
const HASH_VOICE1_FORMANT: u64 = param_key_hash("voice1_formant_cents");
const HASH_VOICE1_GAIN: u64 = param_key_hash("voice1_gain_linear");
const HASH_VOICE1_PAN: u64 = param_key_hash("voice1_pan");
const HASH_VOICE2_ENABLED: u64 = param_key_hash("voice2_enabled");
const HASH_VOICE2_PITCH: u64 = param_key_hash("voice2_pitch_cents");
const HASH_VOICE3_ENABLED: u64 = param_key_hash("voice3_enabled");
const HASH_VOICE3_PITCH: u64 = param_key_hash("voice3_pitch_cents");
const HASH_VOICE4_ENABLED: u64 = param_key_hash("voice4_enabled");
const HASH_VOICE4_PITCH: u64 = param_key_hash("voice4_pitch_cents");
const HASH_BYPASS: u64 = param_key_hash("bypass");

#[derive(Debug, Clone)]
pub struct VocalPitchHarmonyNodeState {
    engine: VocalFormantPsolaEngine,
    params: VocalFormantPsolaParams,
    bypass: bool,
    last_telemetry: VocalFormantTelemetry,
}

impl VocalPitchHarmonyNodeState {
    #[must_use]
    pub fn new(
        sample_rate_hz: f64,
        seed: RenderSeed,
        params: VocalFormantPsolaParams,
        bypass: bool,
    ) -> Self {
        let mut engine = VocalFormantPsolaEngine::new(sample_rate_hz as f32, BLOCK_FRAMES, seed);
        engine.set_params(&params);
        let last_telemetry = engine.telemetry_snapshot();
        Self {
            engine,
            params,
            bypass,
            last_telemetry,
        }
    }

    pub fn reset(&mut self, seed: RenderSeed) {
        self.engine.reset(seed);
        self.engine.set_params(&self.params);
        self.last_telemetry = self.engine.telemetry_snapshot();
    }

    #[must_use]
    pub fn latency_samples(&self) -> usize {
        self.engine.latency_frames()
    }

    #[must_use]
    pub fn telemetry(&self) -> VocalFormantTelemetry {
        self.last_telemetry
    }

    #[must_use]
    pub fn params(&self) -> VocalFormantPsolaParams {
        self.params
    }

    pub fn set_full_params(&mut self, params: &VocalFormantPsolaParams) {
        self.params = *params;
        self.engine.set_params(params);
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.bypass = bypass;
    }

    pub fn process_chunk_in_place(&mut self, left: &mut [f32], right: &mut [f32]) {
        let frames = left.len().min(right.len()).min(BLOCK_FRAMES);
        if frames == 0 {
            return;
        }
        if self.bypass {
            return;
        }
        let mut mono_in = [0.0_f32; BLOCK_FRAMES];
        let mut out_l = [0.0_f32; BLOCK_FRAMES];
        let mut out_r = [0.0_f32; BLOCK_FRAMES];
        for i in 0..frames {
            let l = if left[i].is_finite() { left[i] } else { 0.0 };
            let r = if right[i].is_finite() { right[i] } else { 0.0 };
            mono_in[i] = 0.5 * (l + r);
        }
        self.engine.process_block(
            &mono_in[..frames],
            &mut out_l[..frames],
            &mut out_r[..frames],
        );
        left[..frames].copy_from_slice(&out_l[..frames]);
        right[..frames].copy_from_slice(&out_r[..frames]);
        self.last_telemetry = self.engine.telemetry_snapshot();
    }

    pub fn process_offline_mono(
        &mut self,
        in_mono: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) {
        if self.bypass {
            let frames = in_mono.len().min(out_left.len()).min(out_right.len());
            for i in 0..frames {
                let s = if in_mono[i].is_finite() {
                    in_mono[i]
                } else {
                    0.0
                };
                out_left[i] = s;
                out_right[i] = s;
            }
            return;
        }
        self.engine.process_offline(in_mono, out_left, out_right);
        self.last_telemetry = self.engine.telemetry_snapshot();
    }

    fn commit_params(&mut self) -> bool {
        self.engine.set_params(&self.params);
        true
    }
}

pub(crate) fn vocal_pitch_harmony_set_float(
    node: &mut VocalPitchHarmonyNodeState,
    param_hash: u64,
    value: f64,
) -> bool {
    if !value.is_finite() {
        return false;
    }
    match param_hash {
        HASH_LEAD_PITCH_CENTS => {
            node.params.lead_pitch_shift_cents = value.clamp(-2400.0, 2400.0) as f32;
            node.commit_params()
        }
        HASH_LEAD_FORMANT_CENTS => {
            node.params.lead_formant_shift_cents = value.clamp(-1200.0, 1200.0) as f32;
            node.commit_params()
        }
        HASH_FORMANT_PRESERVE => {
            node.params.formant_preserve_amount = value.clamp(0.0, 1.0) as f32;
            node.commit_params()
        }
        HASH_UNVOICED_PASSTHROUGH => {
            node.params.unvoiced_passthrough_amount = value.clamp(0.0, 1.0) as f32;
            node.commit_params()
        }
        HASH_SIBILANCE_ZCR => {
            node.params.sibilance_zcr_threshold = value.clamp(0.05, 0.5) as f32;
            node.commit_params()
        }
        HASH_SIBILANCE_HFR => {
            node.params.sibilance_hfr_threshold = value.clamp(0.1, 0.8) as f32;
            node.commit_params()
        }
        HASH_LEAD_GAIN => {
            node.params.lead_gain_linear = value.clamp(0.0, 2.0) as f32;
            node.commit_params()
        }
        HASH_DRY_WET => {
            node.params.dry_wet = value.clamp(0.0, 1.0) as f32;
            node.commit_params()
        }
        HASH_VOICE1_ENABLED => {
            node.params.voices[0].enabled = value >= 0.5;
            node.commit_params()
        }
        HASH_VOICE1_PITCH => {
            node.params.voices[0].pitch_shift_cents = value.clamp(-2400.0, 2400.0) as f32;
            node.commit_params()
        }
        HASH_VOICE1_FORMANT => {
            node.params.voices[0].formant_shift_cents = value.clamp(-1200.0, 1200.0) as f32;
            node.commit_params()
        }
        HASH_VOICE1_GAIN => {
            node.params.voices[0].gain_linear = value.clamp(0.0, 2.0) as f32;
            node.commit_params()
        }
        HASH_VOICE1_PAN => {
            node.params.voices[0].pan = value.clamp(-1.0, 1.0) as f32;
            node.commit_params()
        }
        HASH_VOICE2_ENABLED => {
            node.params.voices[1].enabled = value >= 0.5;
            node.commit_params()
        }
        HASH_VOICE2_PITCH => {
            node.params.voices[1].pitch_shift_cents = value.clamp(-2400.0, 2400.0) as f32;
            node.commit_params()
        }
        HASH_VOICE3_ENABLED => {
            node.params.voices[2].enabled = value >= 0.5;
            node.commit_params()
        }
        HASH_VOICE3_PITCH => {
            node.params.voices[2].pitch_shift_cents = value.clamp(-2400.0, 2400.0) as f32;
            node.commit_params()
        }
        HASH_VOICE4_ENABLED => {
            node.params.voices[3].enabled = value >= 0.5;
            node.commit_params()
        }
        HASH_VOICE4_PITCH => {
            node.params.voices[3].pitch_shift_cents = value.clamp(-2400.0, 2400.0) as f32;
            node.commit_params()
        }
        HASH_BYPASS => {
            node.bypass = value >= 0.5;
            true
        }
        _ => false,
    }
}
