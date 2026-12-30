use crate::BLOCK_FRAMES;
use crate::RenderSeed;
use crate::smoother::param_key_hash;
use crate::vocal_formant_psola_dsp::{
    VocalFormantPsolaEngine, VocalFormantPsolaParams, VocalFormantTelemetry,
};
use crate::vocal_harmony_engine_dsp::{
    DEFAULT_LPC_ORDER, MAX_SAMPLE_RATE_HZ, MIN_SAMPLE_RATE_HZ, VocalHarmonyConfig,
    VocalHarmonyEngine, VocalHarmonyTelemetrySnapshot,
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
const HASH_CHOIR_BYPASS: u64 = param_key_hash("choir_bypass");
const HASH_CHOIR_DRY_MIX: u64 = param_key_hash("choir_dry_mix");
const HASH_CHOIR_WET_MIX: u64 = param_key_hash("choir_wet_mix");
const HASH_CHOIR_BREATH_PROTECT: u64 = param_key_hash("choir_breath_protect");
const HASH_BYPASS: u64 = param_key_hash("bypass");

#[derive(Debug, Clone)]
pub struct VocalPitchHarmonyNodeState {
    engine: VocalFormantPsolaEngine,
    params: VocalFormantPsolaParams,
    choir_engine: Option<VocalHarmonyEngine>,
    choir_config: VocalHarmonyConfig,
    choir_bypass: bool,
    bypass: bool,
    last_telemetry: VocalFormantTelemetry,
    last_choir_telemetry: VocalHarmonyTelemetrySnapshot,
}

impl VocalPitchHarmonyNodeState {
    #[must_use]
    pub fn new(
        sample_rate_hz: f64,
        seed: RenderSeed,
        params: VocalFormantPsolaParams,
        bypass: bool,
    ) -> Self {
        let mut choir_config = VocalHarmonyConfig::default();
        choir_config.humanize.seed = seed;
        Self::new_with_choir(sample_rate_hz, seed, params, choir_config, bypass, true)
    }

    #[must_use]
    pub fn new_with_choir(
        sample_rate_hz: f64,
        seed: RenderSeed,
        params: VocalFormantPsolaParams,
        mut choir_config: VocalHarmonyConfig,
        bypass: bool,
        choir_bypass: bool,
    ) -> Self {
        let safe_sr = if sample_rate_hz.is_finite() {
            sample_rate_hz.clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ)
        } else {
            48_000.0
        };
        let mut engine = VocalFormantPsolaEngine::new(safe_sr as f32, BLOCK_FRAMES, seed);
        engine.set_params(&params);
        let last_telemetry = engine.telemetry_snapshot();

        choir_config.sample_rate_hz = safe_sr;
        choir_config.max_block_frames = BLOCK_FRAMES;
        choir_config.lpc_order = DEFAULT_LPC_ORDER;
        let normalized_choir = choir_config.normalized();
        let choir_engine = VocalHarmonyEngine::new(normalized_choir.clone()).ok();
        let last_choir_telemetry = choir_engine
            .as_ref()
            .map(VocalHarmonyEngine::telemetry_snapshot)
            .unwrap_or_default();

        Self {
            engine,
            params,
            choir_engine,
            choir_config: normalized_choir,
            choir_bypass,
            bypass,
            last_telemetry,
            last_choir_telemetry,
        }
    }

    pub fn reset(&mut self, seed: RenderSeed) {
        self.engine.reset(seed);
        self.engine.set_params(&self.params);
        self.last_telemetry = self.engine.telemetry_snapshot();
        self.choir_config.humanize.seed = seed;
        if let Some(choir) = &mut self.choir_engine {
            choir.set_humanize(self.choir_config.humanize);
            choir.reset();
            self.last_choir_telemetry = choir.telemetry_snapshot();
        }
    }

    #[must_use]
    pub fn psola_latency_samples(&self) -> usize {
        self.engine.latency_frames()
    }

    #[must_use]
    pub fn choir_latency_samples(&self) -> usize {
        self.choir_engine
            .as_ref()
            .map_or(0, VocalHarmonyEngine::latency_samples)
    }

    #[must_use]
    pub fn latency_samples(&self) -> usize {
        let choir_latency = if self.choir_bypass {
            0
        } else {
            self.choir_latency_samples()
        };
        self.engine.latency_frames() + choir_latency
    }

    #[must_use]
    pub fn telemetry(&self) -> VocalFormantTelemetry {
        self.last_telemetry
    }

    #[must_use]
    pub fn choir_telemetry(&self) -> VocalHarmonyTelemetrySnapshot {
        self.last_choir_telemetry
    }

    #[must_use]
    pub fn params(&self) -> VocalFormantPsolaParams {
        self.params
    }

    #[must_use]
    pub fn choir_config(&self) -> &VocalHarmonyConfig {
        &self.choir_config
    }

    #[must_use]
    pub fn choir_bypass(&self) -> bool {
        self.choir_bypass
    }

    pub fn set_full_params(&mut self, params: &VocalFormantPsolaParams) {
        self.params = *params;
        self.engine.set_params(params);
    }

    pub fn set_choir_config(&mut self, config: &VocalHarmonyConfig) {
        let mut next = config.normalized();
        next.sample_rate_hz = self.choir_config.sample_rate_hz;
        next.max_block_frames = self.choir_config.max_block_frames;
        next.lpc_order = self.choir_config.lpc_order;
        self.choir_config = next;
        if let Some(choir) = &mut self.choir_engine {
            choir.set_dry_wet_mix(self.choir_config.dry_mix, self.choir_config.wet_mix);
            choir.set_breath_protection(self.choir_config.breath_protection);
            choir.set_humanize(self.choir_config.humanize);
            for (idx, &voice) in self.choir_config.voices.iter().enumerate() {
                let _ = choir.set_voice_params(idx, voice);
            }
        }
    }

    pub fn set_choir_bypass(&mut self, choir_bypass: bool) {
        self.choir_bypass = choir_bypass;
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
        self.last_telemetry = self.engine.telemetry_snapshot();

        if !self.choir_bypass
            && let Some(choir) = &mut self.choir_engine
        {
            let mut choir_in = [0.0_f32; BLOCK_FRAMES];
            let mut choir_l = [0.0_f32; BLOCK_FRAMES];
            let mut choir_r = [0.0_f32; BLOCK_FRAMES];
            for i in 0..frames {
                let l = if out_l[i].is_finite() { out_l[i] } else { 0.0 };
                let r = if out_r[i].is_finite() { out_r[i] } else { 0.0 };
                choir_in[i] = 0.5 * (l + r);
            }
            if let Ok(telem) = choir.process_block_f32(
                &choir_in[..frames],
                &mut choir_l[..frames],
                &mut choir_r[..frames],
            ) {
                self.last_choir_telemetry = telem;
                left[..frames].copy_from_slice(&choir_l[..frames]);
                right[..frames].copy_from_slice(&choir_r[..frames]);
                return;
            }
        }

        left[..frames].copy_from_slice(&out_l[..frames]);
        right[..frames].copy_from_slice(&out_r[..frames]);
    }

    pub fn process_offline_mono(
        &mut self,
        in_mono: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) {
        let total = in_mono.len().min(out_left.len()).min(out_right.len());
        if self.bypass {
            for i in 0..total {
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
        let mut offset = 0usize;
        while offset < total {
            let chunk = (total - offset).min(BLOCK_FRAMES);
            for i in 0..chunk {
                let s = if in_mono[offset + i].is_finite() {
                    in_mono[offset + i]
                } else {
                    0.0
                };
                out_left[offset + i] = s;
                out_right[offset + i] = s;
            }
            self.process_chunk_in_place(
                &mut out_left[offset..offset + chunk],
                &mut out_right[offset..offset + chunk],
            );
            offset += chunk;
        }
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
        HASH_CHOIR_BYPASS => {
            node.choir_bypass = value >= 0.5;
            true
        }
        HASH_CHOIR_DRY_MIX => {
            node.choir_config.dry_mix = value.clamp(0.0, 2.0);
            if let Some(choir) = &mut node.choir_engine {
                choir.set_dry_wet_mix(node.choir_config.dry_mix, node.choir_config.wet_mix);
            }
            true
        }
        HASH_CHOIR_WET_MIX => {
            node.choir_config.wet_mix = value.clamp(0.0, 2.0);
            if let Some(choir) = &mut node.choir_engine {
                choir.set_dry_wet_mix(node.choir_config.dry_mix, node.choir_config.wet_mix);
            }
            true
        }
        HASH_CHOIR_BREATH_PROTECT => {
            node.choir_config.breath_protection.enabled = value >= 0.5;
            if let Some(choir) = &mut node.choir_engine {
                choir.set_breath_protection(node.choir_config.breath_protection);
            }
            true
        }
        HASH_BYPASS => {
            node.bypass = value >= 0.5;
            true
        }
        _ => false,
    }
}
