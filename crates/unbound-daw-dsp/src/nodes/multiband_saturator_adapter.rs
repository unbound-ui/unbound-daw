use std::fmt;

use unbound_daw_core::multiband_saturator_model::{
    AdaaOrder, CrossoverPhaseMode, SATURATOR_BAND_COUNT, SaturationTopology, SaturatorBandConfig,
    SaturatorEngineState, SaturatorStudioState,
};

use crate::multiband_adaa_saturator_dsp::{
    DspAdaaOrder, DspBandParams, DspCrossoverMode, DspSaturatorParams, DspTopology,
    MultibandAdaaSaturatorDsp, SaturatorMeterSnapshot,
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

const HASH_SPLIT_LOW_HZ: u64 = fnv1a_64_const(b"split_low_hz");
const HASH_SPLIT_MID_HZ: u64 = fnv1a_64_const(b"split_mid_hz");
const HASH_SPLIT_HIGH_HZ: u64 = fnv1a_64_const(b"split_high_hz");
const HASH_CROSSOVER_MODE: u64 = fnv1a_64_const(b"crossover_mode");
const HASH_SELECTED_BAND: u64 = fnv1a_64_const(b"selected_band");
const HASH_BAND_TOPOLOGY: u64 = fnv1a_64_const(b"band_topology");
const HASH_BAND_ADAA_ORDER: u64 = fnv1a_64_const(b"band_adaa_order");
const HASH_BAND_DRIVE_DB: u64 = fnv1a_64_const(b"band_drive_db");
const HASH_BAND_BIAS_DC: u64 = fnv1a_64_const(b"band_bias_dc");
const HASH_BAND_DYNAMICS_DEPTH: u64 = fnv1a_64_const(b"band_dynamics_depth");
const HASH_BAND_MS_RATIO: u64 = fnv1a_64_const(b"band_ms_ratio");
const HASH_BAND_MIX: u64 = fnv1a_64_const(b"band_mix");
const HASH_BAND_OUTPUT_TRIM_DB: u64 = fnv1a_64_const(b"band_output_trim_db");
const HASH_BAND_SOLO: u64 = fnv1a_64_const(b"band_solo");
const HASH_BAND_MUTE: u64 = fnv1a_64_const(b"band_mute");
const HASH_BAND_BYPASS: u64 = fnv1a_64_const(b"band_bypass");
const HASH_AUTO_LEVEL_COMP: u64 = fnv1a_64_const(b"auto_level_compensation");
const HASH_INPUT_TRIM_DB: u64 = fnv1a_64_const(b"input_trim_db");
const HASH_OUTPUT_TRIM_DB: u64 = fnv1a_64_const(b"output_trim_db");
const HASH_GLOBAL_MIX: u64 = fnv1a_64_const(b"global_mix");
const HASH_BYPASS: u64 = fnv1a_64_const(b"bypass");

#[must_use]
pub const fn dsp_topology_from_core(topology: SaturationTopology) -> DspTopology {
    match topology {
        SaturationTopology::Triode => DspTopology::Triode,
        SaturationTopology::Pentode => DspTopology::Pentode,
        SaturationTopology::Jfet => DspTopology::Jfet,
        SaturationTopology::Transformer => DspTopology::Transformer,
        SaturationTopology::Wavefolder => DspTopology::Wavefolder,
        SaturationTopology::Bitcrusher => DspTopology::Bitcrusher,
    }
}

#[must_use]
pub const fn dsp_crossover_from_core(mode: CrossoverPhaseMode) -> DspCrossoverMode {
    match mode {
        CrossoverPhaseMode::MinimumPhaseLr4 => DspCrossoverMode::MinimumPhaseLr4,
        CrossoverPhaseMode::LinearPhaseFirLr4 => DspCrossoverMode::LinearPhaseFirLr4,
    }
}

#[must_use]
pub const fn dsp_adaa_from_core(order: AdaaOrder) -> DspAdaaOrder {
    match order {
        AdaaOrder::Off => DspAdaaOrder::Off,
        AdaaOrder::FirstOrder => DspAdaaOrder::FirstOrder,
        AdaaOrder::SecondOrder => DspAdaaOrder::SecondOrder,
    }
}

#[must_use]
pub fn dsp_band_from_core(band: &SaturatorBandConfig) -> DspBandParams {
    DspBandParams {
        topology: dsp_topology_from_core(band.topology),
        adaa_order: dsp_adaa_from_core(band.adaa_order),
        drive_db: band.drive_db,
        bias_dc: band.bias_dc,
        dynamics_depth: band.dynamics_depth,
        env_attack_ms: band.env_attack_ms,
        env_release_ms: band.env_release_ms,
        ms_ratio: band.ms_ratio,
        band_mix: band.band_mix,
        output_trim_db: band.output_trim_db,
        solo: band.solo,
        mute: band.mute,
        bypass: band.bypass,
    }
}

#[must_use]
pub fn dsp_params_from_engine_state(
    engine: &SaturatorEngineState,
    selected_band: u8,
) -> DspSaturatorParams {
    let mut bands = [DspBandParams::default(); SATURATOR_BAND_COUNT];
    let mut idx = 0usize;
    while idx < SATURATOR_BAND_COUNT {
        bands[idx] = dsp_band_from_core(&engine.bands[idx]);
        idx += 1;
    }
    DspSaturatorParams {
        split_hz: engine.split_hz,
        crossover_mode: dsp_crossover_from_core(engine.crossover_mode),
        bands,
        auto_level_compensation: engine.auto_level_compensation,
        input_trim_db: engine.input_trim_db,
        output_trim_db: engine.output_trim_db,
        global_mix: engine.global_mix,
        selected_band: selected_band.min((SATURATOR_BAND_COUNT - 1) as u8),
    }
}

#[must_use]
pub fn dsp_params_from_core_state(state: &SaturatorStudioState) -> DspSaturatorParams {
    dsp_params_from_engine_state(state.active_engine(), state.selected_band)
}

pub struct MultibandSaturatorNodeState {
    sample_rate_hz: f32,
    processor: MultibandAdaaSaturatorDsp,
    params: DspSaturatorParams,
    bypass: bool,
    last_telemetry: SaturatorMeterSnapshot,
}

impl fmt::Debug for MultibandSaturatorNodeState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MultibandSaturatorNodeState")
            .field("sample_rate_hz", &self.sample_rate_hz)
            .field("params", &self.params)
            .field("bypass", &self.bypass)
            .field("last_telemetry", &self.last_telemetry)
            .finish()
    }
}

impl Clone for MultibandSaturatorNodeState {
    fn clone(&self) -> Self {
        let mut processor = MultibandAdaaSaturatorDsp::new(self.sample_rate_hz);
        processor.update_params(&self.params);
        Self {
            sample_rate_hz: self.sample_rate_hz,
            processor,
            params: self.params,
            bypass: self.bypass,
            last_telemetry: self.last_telemetry,
        }
    }
}

impl MultibandSaturatorNodeState {
    #[must_use]
    pub fn new(sample_rate_hz: f64, params: DspSaturatorParams, bypass: bool) -> Self {
        let sr = if sample_rate_hz.is_finite() && sample_rate_hz >= 8_000.0 {
            sample_rate_hz as f32
        } else {
            48_000.0
        };
        let mut processor = MultibandAdaaSaturatorDsp::new(sr);
        let sanitized = params.sanitized(f64::from(sr));
        processor.update_params(&sanitized);
        Self {
            sample_rate_hz: sr,
            processor,
            params: sanitized,
            bypass,
            last_telemetry: SaturatorMeterSnapshot::default(),
        }
    }

    #[must_use]
    pub fn latency_samples(&self) -> usize {
        if self.bypass {
            0
        } else {
            self.processor.latency_samples()
        }
    }

    #[must_use]
    pub fn telemetry(&self) -> SaturatorMeterSnapshot {
        self.last_telemetry
    }

    #[must_use]
    pub fn params(&self) -> DspSaturatorParams {
        self.params
    }

    pub fn set_full_params(&mut self, params: &DspSaturatorParams) {
        let sanitized = params.sanitized(f64::from(self.sample_rate_hz));
        self.params = sanitized;
        self.processor.update_params(&sanitized);
    }

    pub fn process_chunk_in_place(&mut self, left: &mut [f32], right: &mut [f32]) {
        if self.bypass {
            return;
        }
        self.processor.process_block(left, right);
        self.last_telemetry = self.processor.meter_snapshot();
    }

    fn selected_band_mut(&mut self) -> &mut DspBandParams {
        let idx = usize::from(self.params.selected_band).min(SATURATOR_BAND_COUNT - 1);
        &mut self.params.bands[idx]
    }

    fn commit_params(&mut self) -> bool {
        let sanitized = self.params.sanitized(f64::from(self.sample_rate_hz));
        self.params = sanitized;
        self.processor.update_params(&sanitized);
        true
    }
}

fn crossover_from_index(index: u16) -> DspCrossoverMode {
    match index {
        0 => DspCrossoverMode::MinimumPhaseLr4,
        _ => DspCrossoverMode::LinearPhaseFirLr4,
    }
}

fn topology_from_index(index: u16) -> DspTopology {
    match index {
        0 => DspTopology::Triode,
        1 => DspTopology::Pentode,
        2 => DspTopology::Jfet,
        3 => DspTopology::Transformer,
        4 => DspTopology::Wavefolder,
        _ => DspTopology::Bitcrusher,
    }
}

fn adaa_from_index(index: u16) -> DspAdaaOrder {
    match index {
        0 => DspAdaaOrder::Off,
        1 => DspAdaaOrder::FirstOrder,
        _ => DspAdaaOrder::SecondOrder,
    }
}

pub(crate) fn multiband_saturator_set_float(
    node: &mut MultibandSaturatorNodeState,
    param_hash: u64,
    value: f64,
) -> bool {
    if !value.is_finite() {
        return false;
    }
    match param_hash {
        HASH_SPLIT_LOW_HZ => {
            node.params.split_hz[0] = value.clamp(40.0, 18_000.0) as f32;
            node.commit_params()
        }
        HASH_SPLIT_MID_HZ => {
            node.params.split_hz[1] = value.clamp(40.0, 18_000.0) as f32;
            node.commit_params()
        }
        HASH_SPLIT_HIGH_HZ => {
            node.params.split_hz[2] = value.clamp(40.0, 18_000.0) as f32;
            node.commit_params()
        }
        HASH_CROSSOVER_MODE => {
            node.params.crossover_mode = crossover_from_index(value.round().clamp(0.0, 1.0) as u16);
            node.commit_params()
        }
        HASH_SELECTED_BAND => {
            node.params.selected_band = value.round().clamp(0.0, 3.0) as u8;
            node.commit_params()
        }
        HASH_BAND_TOPOLOGY => {
            node.selected_band_mut().topology =
                topology_from_index(value.round().clamp(0.0, 5.0) as u16);
            node.commit_params()
        }
        HASH_BAND_ADAA_ORDER => {
            node.selected_band_mut().adaa_order =
                adaa_from_index(value.round().clamp(0.0, 2.0) as u16);
            node.commit_params()
        }
        HASH_BAND_DRIVE_DB => {
            node.selected_band_mut().drive_db = value.clamp(0.0, 36.0) as f32;
            node.commit_params()
        }
        HASH_BAND_BIAS_DC => {
            node.selected_band_mut().bias_dc = value.clamp(-1.0, 1.0) as f32;
            node.commit_params()
        }
        HASH_BAND_DYNAMICS_DEPTH => {
            node.selected_band_mut().dynamics_depth = value.clamp(-1.0, 1.0) as f32;
            node.commit_params()
        }
        HASH_BAND_MS_RATIO => {
            node.selected_band_mut().ms_ratio = value.clamp(-1.0, 1.0) as f32;
            node.commit_params()
        }
        HASH_BAND_MIX => {
            node.selected_band_mut().band_mix = value.clamp(0.0, 1.0) as f32;
            node.commit_params()
        }
        HASH_BAND_OUTPUT_TRIM_DB => {
            node.selected_band_mut().output_trim_db = value.clamp(-24.0, 24.0) as f32;
            node.commit_params()
        }
        HASH_BAND_SOLO => {
            node.selected_band_mut().solo = value >= 0.5;
            node.commit_params()
        }
        HASH_BAND_MUTE => {
            node.selected_band_mut().mute = value >= 0.5;
            node.commit_params()
        }
        HASH_BAND_BYPASS => {
            node.selected_band_mut().bypass = value >= 0.5;
            node.commit_params()
        }
        HASH_AUTO_LEVEL_COMP => {
            node.params.auto_level_compensation = value >= 0.5;
            node.commit_params()
        }
        HASH_INPUT_TRIM_DB => {
            node.params.input_trim_db = value.clamp(-24.0, 24.0) as f32;
            node.commit_params()
        }
        HASH_OUTPUT_TRIM_DB => {
            node.params.output_trim_db = value.clamp(-24.0, 24.0) as f32;
            node.commit_params()
        }
        HASH_GLOBAL_MIX => {
            node.params.global_mix = value.clamp(0.0, 1.0) as f32;
            node.commit_params()
        }
        HASH_BYPASS => {
            node.bypass = value >= 0.5;
            true
        }
        _ => false,
    }
}

pub(crate) fn multiband_saturator_set_enum(
    node: &mut MultibandSaturatorNodeState,
    param_hash: u64,
    index: u16,
) -> bool {
    match param_hash {
        HASH_CROSSOVER_MODE => {
            node.params.crossover_mode = crossover_from_index(index);
            node.commit_params()
        }
        HASH_BAND_TOPOLOGY => {
            node.selected_band_mut().topology = topology_from_index(index);
            node.commit_params()
        }
        HASH_BAND_ADAA_ORDER => {
            node.selected_band_mut().adaa_order = adaa_from_index(index);
            node.commit_params()
        }
        _ => false,
    }
}
