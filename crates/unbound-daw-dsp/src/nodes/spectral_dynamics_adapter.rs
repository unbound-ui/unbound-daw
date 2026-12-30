use crate::spectral_dynamics_dsp::{
    AuditionListenMode, ResonanceCharacterMode, SpectralDynamicsDspError,
    SpectralDynamicsDspParams, SpectralDynamicsSlotParams, SpectralDynamicsStudioDsp,
    SpectralDynamicsTelemetrySnapshot,
};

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

const HASH_RESONANCE_ENABLED: u64 = fnv1a_64_const(b"resonance_enabled");
const HASH_RESONANCE_CHARACTER: u64 = fnv1a_64_const(b"resonance_character");
const HASH_RESONANCE_DEPTH: u64 = fnv1a_64_const(b"resonance_depth");
const HASH_RESONANCE_SHARPNESS: u64 = fnv1a_64_const(b"resonance_sharpness");
const HASH_RESONANCE_SELECTIVITY: u64 = fnv1a_64_const(b"resonance_selectivity");
const HASH_RESONANCE_WET_MIX: u64 = fnv1a_64_const(b"resonance_wet_mix");
const HASH_TRANSIENT_ENABLED: u64 = fnv1a_64_const(b"transient_enabled");
const HASH_TRANSIENT_WET_MIX: u64 = fnv1a_64_const(b"transient_wet_mix");
const HASH_LOW_TRANSIENT_DB: u64 = fnv1a_64_const(b"low_transient_db");
const HASH_LOW_SUSTAIN_DB: u64 = fnv1a_64_const(b"low_sustain_db");
const HASH_MID_TRANSIENT_DB: u64 = fnv1a_64_const(b"mid_transient_db");
const HASH_HIGH_TRANSIENT_DB: u64 = fnv1a_64_const(b"high_transient_db");
const HASH_AUTO_GAIN_MATCH: u64 = fnv1a_64_const(b"auto_gain_match");
const HASH_USE_SLOT_B: u64 = fnv1a_64_const(b"use_slot_b");
const HASH_LISTEN_MODE: u64 = fnv1a_64_const(b"listen_mode");
const HASH_OUTPUT_TRIM_DB: u64 = fnv1a_64_const(b"output_trim_db");
const HASH_BYPASS: u64 = fnv1a_64_const(b"bypass");

#[derive(Debug, Clone)]
pub struct SpectralDynamicsNodeState {
    processor: SpectralDynamicsStudioDsp,
    params: SpectralDynamicsDspParams,
    last_telemetry: SpectralDynamicsTelemetrySnapshot,
}

impl SpectralDynamicsNodeState {
    pub fn new(
        sample_rate_hz: f64,
        params: SpectralDynamicsDspParams,
    ) -> Result<Self, SpectralDynamicsDspError> {
        let mut processor = SpectralDynamicsStudioDsp::new(sample_rate_hz)?;
        processor.set_params(&params)?;
        Ok(Self {
            processor,
            params,
            last_telemetry: SpectralDynamicsTelemetrySnapshot::default(),
        })
    }

    #[must_use]
    pub fn latency_samples(&self) -> usize {
        self.processor.latency_samples()
    }

    #[must_use]
    pub fn telemetry(&self) -> SpectralDynamicsTelemetrySnapshot {
        self.last_telemetry
    }

    pub fn set_full_params(
        &mut self,
        params: &SpectralDynamicsDspParams,
    ) -> Result<(), SpectralDynamicsDspError> {
        self.processor.set_params(params)?;
        self.params = *params;
        Ok(())
    }

    pub fn process_chunk_in_place(&mut self, left: &mut [f32], right: &mut [f32]) {
        if let Ok(snapshot) = self.processor.process_block(left, right, None, None) {
            self.last_telemetry = snapshot;
        }
    }

    fn active_slot_mut(&mut self) -> &mut SpectralDynamicsSlotParams {
        if self.params.use_slot_b {
            &mut self.params.slot_b
        } else {
            &mut self.params.slot_a
        }
    }

    fn commit_params(&mut self) -> bool {
        self.processor.set_params(&self.params).is_ok()
    }
}

fn resonance_character_from_index(index: u16) -> ResonanceCharacterMode {
    match index {
        0 => ResonanceCharacterMode::Soft,
        _ => ResonanceCharacterMode::Hard,
    }
}

fn listen_mode_from_index(index: u16) -> AuditionListenMode {
    match index {
        0 => AuditionListenMode::Program,
        1 => AuditionListenMode::ResonanceDelta,
        2 => AuditionListenMode::TransientDelta,
        3 => AuditionListenMode::SustainDelta,
        _ => AuditionListenMode::ExternalSidechain,
    }
}

pub(crate) fn spectral_dynamics_set_float(
    node: &mut SpectralDynamicsNodeState,
    param_hash: u64,
    value: f64,
) -> bool {
    if !value.is_finite() {
        return false;
    }
    match param_hash {
        HASH_RESONANCE_ENABLED => {
            node.active_slot_mut().resonance.enabled = value >= 0.5;
            node.commit_params()
        }
        HASH_RESONANCE_CHARACTER => {
            node.active_slot_mut().resonance.character =
                resonance_character_from_index(value.round().clamp(0.0, 1.0) as u16);
            node.commit_params()
        }
        HASH_RESONANCE_DEPTH => {
            node.active_slot_mut().resonance.depth = value.clamp(0.0, 10.0);
            node.commit_params()
        }
        HASH_RESONANCE_SHARPNESS => {
            node.active_slot_mut().resonance.sharpness = value.clamp(0.0, 10.0);
            node.commit_params()
        }
        HASH_RESONANCE_SELECTIVITY => {
            node.active_slot_mut().resonance.selectivity = value.clamp(0.0, 10.0);
            node.commit_params()
        }
        HASH_RESONANCE_WET_MIX => {
            node.active_slot_mut().resonance.wet_mix = value.clamp(0.0, 1.0);
            node.commit_params()
        }
        HASH_TRANSIENT_ENABLED => {
            node.active_slot_mut().transient.enabled = value >= 0.5;
            node.commit_params()
        }
        HASH_TRANSIENT_WET_MIX => {
            node.active_slot_mut().transient.wet_mix = value.clamp(0.0, 1.0);
            node.commit_params()
        }
        HASH_LOW_TRANSIENT_DB => {
            node.active_slot_mut().transient.bands[0].transient_gain_db = value.clamp(-18.0, 18.0);
            node.commit_params()
        }
        HASH_LOW_SUSTAIN_DB => {
            node.active_slot_mut().transient.bands[0].sustain_gain_db = value.clamp(-18.0, 18.0);
            node.commit_params()
        }
        HASH_MID_TRANSIENT_DB => {
            node.active_slot_mut().transient.bands[1].transient_gain_db = value.clamp(-18.0, 18.0);
            node.commit_params()
        }
        HASH_HIGH_TRANSIENT_DB => {
            node.active_slot_mut().transient.bands[3].transient_gain_db = value.clamp(-18.0, 18.0);
            node.commit_params()
        }
        HASH_AUTO_GAIN_MATCH => {
            node.params.auto_gain_match = value >= 0.5;
            node.commit_params()
        }
        HASH_USE_SLOT_B => {
            let use_b = value >= 0.5;
            node.params.use_slot_b = use_b;
            node.processor.switch_ab_slot(use_b);
            true
        }
        HASH_LISTEN_MODE => {
            node.params.listen_mode = listen_mode_from_index(value.round().clamp(0.0, 4.0) as u16);
            node.commit_params()
        }
        HASH_OUTPUT_TRIM_DB => {
            node.active_slot_mut().output_trim_db = value.clamp(-24.0, 24.0);
            node.commit_params()
        }
        HASH_BYPASS => {
            node.params.bypass = value >= 0.5;
            node.commit_params()
        }
        _ => false,
    }
}

pub(crate) fn spectral_dynamics_set_enum(
    node: &mut SpectralDynamicsNodeState,
    param_hash: u64,
    index: u16,
) -> bool {
    match param_hash {
        HASH_RESONANCE_CHARACTER => {
            node.active_slot_mut().resonance.character = resonance_character_from_index(index);
            node.commit_params()
        }
        HASH_LISTEN_MODE => {
            node.params.listen_mode = listen_mode_from_index(index);
            node.commit_params()
        }
        _ => false,
    }
}
