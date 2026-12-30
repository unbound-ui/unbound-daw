use thiserror::Error;

pub const SPECDYN_FFT_SIZE: usize = 2048;
pub const SPECDYN_HOP_SIZE: usize = 512;
pub const SPECDYN_TELEMETRY_BINS: usize = 64;
pub const SPECDYN_MAX_EQ_NODES: usize = 12;
pub const SPECDYN_MAX_RESONANCE_WEIGHT_NODES: usize = 4;
pub const SPECDYN_TRANSIENT_BANDS: usize = 4;

#[derive(Debug, Error, Clone, PartialEq)]
pub enum SpectralDynamicsDspError {
    #[error("invalid sample rate: {0}")]
    InvalidSampleRate(f64),
    #[error("stereo buffer length mismatch: left={left}, right={right}")]
    BufferLengthMismatch { left: usize, right: usize },
    #[error("sidechain buffer length mismatch: expected={expected}, actual={actual}")]
    SidechainLengthMismatch { expected: usize, actual: usize },
    #[error("invalid parameter '{field}': {value}")]
    InvalidParam { field: &'static str, value: f64 },
    #[error("non-monotonic crossover frequencies: {0:?}")]
    NonMonotonicCrossovers([f64; SPECDYN_TRANSIENT_BANDS - 1]),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EqFilterShape {
    Bell,
    LowShelf,
    HighShelf,
    LowCut,
    HighCut,
    TiltShelf,
    Notch,
    BandPass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelProcessingMode {
    Stereo,
    Mid,
    Side,
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResonanceCharacterMode {
    Soft,
    Hard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditionListenMode {
    Program,
    ResonanceDelta,
    TransientDelta,
    SustainDelta,
    ExternalSidechain,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicEqNodeParams {
    pub enabled: bool,
    pub solo: bool,
    pub shape: EqFilterShape,
    pub channel_mode: ChannelProcessingMode,
    pub freq_hz: f64,
    pub static_gain_db: f64,
    pub q: f64,
    pub dynamic_enabled: bool,
    pub dynamic_range_db: f64,
    pub threshold_db: f64,
    pub auto_threshold: bool,
    pub knee_db: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub use_external_sidechain: bool,
}

impl Default for DynamicEqNodeParams {
    fn default() -> Self {
        Self {
            enabled: false,
            solo: false,
            shape: EqFilterShape::Bell,
            channel_mode: ChannelProcessingMode::Stereo,
            freq_hz: 1000.0,
            static_gain_db: 0.0,
            q: 1.0,
            dynamic_enabled: false,
            dynamic_range_db: 0.0,
            threshold_db: -24.0,
            auto_threshold: false,
            knee_db: 6.0,
            attack_ms: 10.0,
            release_ms: 100.0,
            use_external_sidechain: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResonanceWeightNodeParams {
    pub enabled: bool,
    pub freq_hz: f64,
    pub weight_gain_db: f64,
    pub q: f64,
}

impl Default for ResonanceWeightNodeParams {
    fn default() -> Self {
        Self {
            enabled: false,
            freq_hz: 2500.0,
            weight_gain_db: 0.0,
            q: 1.2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpectralResonanceParams {
    pub enabled: bool,
    pub character: ResonanceCharacterMode,
    pub depth: f64,
    pub sharpness: f64,
    pub selectivity: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub stereo_link: f64,
    pub low_cut_hz: f64,
    pub high_cut_hz: f64,
    pub weight_nodes: [ResonanceWeightNodeParams; SPECDYN_MAX_RESONANCE_WEIGHT_NODES],
    pub use_external_sidechain: bool,
    pub wet_mix: f64,
}

impl Default for SpectralResonanceParams {
    fn default() -> Self {
        Self {
            enabled: false,
            character: ResonanceCharacterMode::Soft,
            depth: 3.0,
            sharpness: 5.0,
            selectivity: 3.0,
            attack_ms: 10.0,
            release_ms: 80.0,
            stereo_link: 0.75,
            low_cut_hz: 80.0,
            high_cut_hz: 16_000.0,
            weight_nodes: [ResonanceWeightNodeParams::default();
                SPECDYN_MAX_RESONANCE_WEIGHT_NODES],
            use_external_sidechain: false,
            wet_mix: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransientBandParams {
    pub enabled: bool,
    pub solo: bool,
    pub mute: bool,
    pub transient_gain_db: f64,
    pub sustain_gain_db: f64,
    pub sensitivity: f64,
    pub fast_attack_ms: f64,
    pub slow_release_ms: f64,
}

impl Default for TransientBandParams {
    fn default() -> Self {
        Self {
            enabled: true,
            solo: false,
            mute: false,
            transient_gain_db: 0.0,
            sustain_gain_db: 0.0,
            sensitivity: 2.0,
            fast_attack_ms: 2.0,
            slow_release_ms: 120.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MultibandTransientParams {
    pub enabled: bool,
    pub crossover_hz: [f64; SPECDYN_TRANSIENT_BANDS - 1],
    pub bands: [TransientBandParams; SPECDYN_TRANSIENT_BANDS],
    pub wet_mix: f64,
}

impl Default for MultibandTransientParams {
    fn default() -> Self {
        Self {
            enabled: false,
            crossover_hz: [180.0, 1200.0, 5500.0],
            bands: [TransientBandParams::default(); SPECDYN_TRANSIENT_BANDS],
            wet_mix: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpectralDynamicsSlotParams {
    pub eq_nodes: [DynamicEqNodeParams; SPECDYN_MAX_EQ_NODES],
    pub resonance: SpectralResonanceParams,
    pub transient: MultibandTransientParams,
    pub sidechain_hpf_hz: f64,
    pub sidechain_lpf_hz: f64,
    pub output_trim_db: f64,
}

impl Default for SpectralDynamicsSlotParams {
    fn default() -> Self {
        Self {
            eq_nodes: [DynamicEqNodeParams::default(); SPECDYN_MAX_EQ_NODES],
            resonance: SpectralResonanceParams::default(),
            transient: MultibandTransientParams::default(),
            sidechain_hpf_hz: 20.0,
            sidechain_lpf_hz: 20_000.0,
            output_trim_db: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpectralDynamicsDspParams {
    pub slot_a: SpectralDynamicsSlotParams,
    pub slot_b: SpectralDynamicsSlotParams,
    pub use_slot_b: bool,
    pub auto_gain_match: bool,
    pub bypass: bool,
    pub listen_mode: AuditionListenMode,
}

impl Default for SpectralDynamicsDspParams {
    fn default() -> Self {
        Self {
            slot_a: SpectralDynamicsSlotParams::default(),
            slot_b: SpectralDynamicsSlotParams::default(),
            use_slot_b: false,
            auto_gain_match: false,
            bypass: false,
            listen_mode: AuditionListenMode::Program,
        }
    }
}

fn check_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), SpectralDynamicsDspError> {
    if !value.is_finite() || value < min || value > max {
        return Err(SpectralDynamicsDspError::InvalidParam { field, value });
    }
    Ok(())
}

pub fn validate_slot_params(
    slot: &SpectralDynamicsSlotParams,
) -> Result<(), SpectralDynamicsDspError> {
    for node in &slot.eq_nodes {
        check_range("eq.freq_hz", node.freq_hz, 20.0, 20_000.0)?;
        check_range("eq.static_gain_db", node.static_gain_db, -24.0, 24.0)?;
        check_range("eq.q", node.q, 0.1, 24.0)?;
        check_range("eq.dynamic_range_db", node.dynamic_range_db, -24.0, 24.0)?;
        check_range("eq.threshold_db", node.threshold_db, -80.0, 12.0)?;
        check_range("eq.knee_db", node.knee_db, 0.0, 12.0)?;
        check_range("eq.attack_ms", node.attack_ms, 0.1, 250.0)?;
        check_range("eq.release_ms", node.release_ms, 5.0, 2000.0)?;
    }

    let r = &slot.resonance;
    check_range("resonance.depth", r.depth, 0.0, 10.0)?;
    check_range("resonance.sharpness", r.sharpness, 0.0, 10.0)?;
    check_range("resonance.selectivity", r.selectivity, 0.0, 10.0)?;
    check_range("resonance.attack_ms", r.attack_ms, 0.5, 200.0)?;
    check_range("resonance.release_ms", r.release_ms, 5.0, 1000.0)?;
    check_range("resonance.stereo_link", r.stereo_link, 0.0, 1.0)?;
    check_range("resonance.low_cut_hz", r.low_cut_hz, 20.0, 20_000.0)?;
    check_range("resonance.high_cut_hz", r.high_cut_hz, 20.0, 20_000.0)?;
    if r.low_cut_hz > r.high_cut_hz {
        return Err(SpectralDynamicsDspError::InvalidParam {
            field: "resonance.low_cut_hz",
            value: r.low_cut_hz,
        });
    }
    check_range("resonance.wet_mix", r.wet_mix, 0.0, 1.0)?;
    for w in &r.weight_nodes {
        check_range("resonance.weight.freq_hz", w.freq_hz, 20.0, 20_000.0)?;
        check_range(
            "resonance.weight.weight_gain_db",
            w.weight_gain_db,
            -24.0,
            24.0,
        )?;
        check_range("resonance.weight.q", w.q, 0.2, 12.0)?;
    }

    let t = &slot.transient;
    check_range("transient.crossover_hz[0]", t.crossover_hz[0], 60.0, 400.0)?;
    check_range(
        "transient.crossover_hz[1]",
        t.crossover_hz[1],
        400.0,
        3000.0,
    )?;
    check_range(
        "transient.crossover_hz[2]",
        t.crossover_hz[2],
        3000.0,
        12_000.0,
    )?;
    if t.crossover_hz[0] >= t.crossover_hz[1] || t.crossover_hz[1] >= t.crossover_hz[2] {
        return Err(SpectralDynamicsDspError::NonMonotonicCrossovers(
            t.crossover_hz,
        ));
    }
    check_range("transient.wet_mix", t.wet_mix, 0.0, 1.0)?;
    for b in &t.bands {
        check_range(
            "transient.transient_gain_db",
            b.transient_gain_db,
            -18.0,
            18.0,
        )?;
        check_range("transient.sustain_gain_db", b.sustain_gain_db, -18.0, 18.0)?;
        check_range("transient.sensitivity", b.sensitivity, 0.1, 10.0)?;
        check_range("transient.fast_attack_ms", b.fast_attack_ms, 0.5, 6.0)?;
        check_range("transient.slow_release_ms", b.slow_release_ms, 25.0, 300.0)?;
    }

    check_range("sidechain_hpf_hz", slot.sidechain_hpf_hz, 20.0, 20_000.0)?;
    check_range("sidechain_lpf_hz", slot.sidechain_lpf_hz, 20.0, 20_000.0)?;
    if slot.sidechain_hpf_hz > slot.sidechain_lpf_hz {
        return Err(SpectralDynamicsDspError::InvalidParam {
            field: "sidechain_hpf_hz",
            value: slot.sidechain_hpf_hz,
        });
    }
    check_range("output_trim_db", slot.output_trim_db, -24.0, 24.0)?;
    Ok(())
}

pub fn validate_dsp_params(
    params: &SpectralDynamicsDspParams,
) -> Result<(), SpectralDynamicsDspError> {
    validate_slot_params(&params.slot_a)?;
    validate_slot_params(&params.slot_b)?;
    Ok(())
}
