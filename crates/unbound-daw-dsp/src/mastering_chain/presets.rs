use serde::{Deserialize, Serialize};
use unbound_daw_core::acoustic::{AcousticGatePolicy, CLEAN_MIX_MAX_TRUE_PEAK_DBTP};
use unbound_daw_core::arrangement::MAX_MASTERING_TRUE_PEAK_CEILING_DBTP;
use unbound_daw_core::timebase::SampleRate;

use crate::mastering_chain::chain::MasteringChainConfig;
use crate::mastering_chain::dynamic_eq::{DynamicEqBandConfig, DynamicEqBandKind, DynamicEqConfig};
use crate::mastering_chain::error::MasteringChainError;
use crate::mastering_chain::limiter::MasteringLimiterConfig;
use crate::mastering_chain::macros::{
    MacroCurveKind, MacroMapping, MacroSlot, MacroSlotSpec, MasteringParamId,
};
use crate::mastering_chain::sidechain_compressor::{SidechainCompressorConfig, SidechainSource};

pub const STREAMING_BALANCED_CEILING_DBTP: f64 = -1.0;
pub const WARM_TAPE_CEILING_DBTP: f64 = -1.0;
pub const HIGH_DYNAMIC_ACOUSTIC_CEILING_DBTP: f64 = -1.5;

const DEFAULT_SMOOTHING_TAU_MS: f64 = 10.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MasteringPresetKind {
    StreamingBalanced,
    WarmTape,
    HighDynamicAcoustic,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MasteringChainPreset {
    pub kind: MasteringPresetKind,
    pub name: String,
    pub description: String,
    pub config: MasteringChainConfig,
    pub macro_specs: Vec<MacroSlotSpec>,
    pub acoustic_policy: AcousticGatePolicy,
}

pub fn default_mastering_acoustic_policy() -> AcousticGatePolicy {
    let mut policy = AcousticGatePolicy::clean_mix();
    policy.max_true_peak_dbtp =
        Some(CLEAN_MIX_MAX_TRUE_PEAK_DBTP.min(MAX_MASTERING_TRUE_PEAK_CEILING_DBTP));
    policy
}

pub fn build_mastering_preset(
    kind: MasteringPresetKind,
    sample_rate: SampleRate,
) -> Result<MasteringChainPreset, MasteringChainError> {
    let sample_rate_hz = f64::from(sample_rate.get());
    let (name, description, config, macro_specs) = match kind {
        MasteringPresetKind::StreamingBalanced => (
            "StreamingBalanced".to_string(),
            "Balanced streaming master with glue compression, 4-band dynamic EQ, and -1.0 dBTP limiter"
                .to_string(),
            streaming_balanced_config(sample_rate_hz),
            streaming_balanced_macros()?,
        ),
        MasteringPresetKind::WarmTape => (
            "WarmTape".to_string(),
            "Warm analog-style master with soft tape saturation, midrange dynamic control, and -1.0 dBTP ceiling"
                .to_string(),
            warm_tape_config(sample_rate_hz),
            warm_tape_macros()?,
        ),
        MasteringPresetKind::HighDynamicAcoustic => (
            "HighDynamicAcoustic".to_string(),
            "Transparent acoustic master preserving crest factor with -1.5 dBTP true-peak headroom"
                .to_string(),
            high_dynamic_acoustic_config(sample_rate_hz),
            high_dynamic_acoustic_macros()?,
        ),
    };

    config.validate()?;
    for spec in &macro_specs {
        spec.validate(sample_rate_hz, config.dynamic_eq.bands.len())?;
    }

    let mut acoustic_policy = default_mastering_acoustic_policy();
    acoustic_policy.max_true_peak_dbtp = Some(
        config
            .limiter
            .ceiling_dbtp
            .min(CLEAN_MIX_MAX_TRUE_PEAK_DBTP)
            .min(MAX_MASTERING_TRUE_PEAK_CEILING_DBTP),
    );
    acoustic_policy.validate()?;

    Ok(MasteringChainPreset {
        kind,
        name,
        description,
        config,
        macro_specs,
        acoustic_policy,
    })
}

pub fn all_mastering_presets(
    sample_rate: SampleRate,
) -> Result<[MasteringChainPreset; 3], MasteringChainError> {
    Ok([
        build_mastering_preset(MasteringPresetKind::StreamingBalanced, sample_rate)?,
        build_mastering_preset(MasteringPresetKind::WarmTape, sample_rate)?,
        build_mastering_preset(MasteringPresetKind::HighDynamicAcoustic, sample_rate)?,
    ])
}

fn streaming_balanced_config(sample_rate_hz: f64) -> MasteringChainConfig {
    MasteringChainConfig {
        sample_rate_hz,
        compressor: SidechainCompressorConfig {
            enabled: true,
            sidechain_source: SidechainSource::Internal,
            threshold_db: -16.0,
            ratio: 2.5,
            attack_ms: 12.0,
            release_ms: 110.0,
            knee_db: 6.0,
            makeup_gain_db: 1.5,
            dry_wet: 1.0,
            sidechain_hpf_hz: 80.0,
            smoothing_tau_ms: DEFAULT_SMOOTHING_TAU_MS,
        },
        dynamic_eq: DynamicEqConfig {
            enabled: true,
            bands: vec![
                DynamicEqBandConfig {
                    enabled: true,
                    kind: DynamicEqBandKind::LowShelf,
                    freq_hz: 80.0,
                    q: 0.707,
                    static_gain_db: 0.6,
                    dynamic_threshold_db: -18.0,
                    max_dynamic_gain_db: -1.5,
                    attack_ms: 15.0,
                    release_ms: 120.0,
                },
                DynamicEqBandConfig {
                    enabled: true,
                    kind: DynamicEqBandKind::Bell,
                    freq_hz: 280.0,
                    q: 1.4,
                    static_gain_db: -0.4,
                    dynamic_threshold_db: -20.0,
                    max_dynamic_gain_db: -2.5,
                    attack_ms: 12.0,
                    release_ms: 110.0,
                },
                DynamicEqBandConfig {
                    enabled: true,
                    kind: DynamicEqBandKind::Bell,
                    freq_hz: 2_800.0,
                    q: 1.6,
                    static_gain_db: 0.5,
                    dynamic_threshold_db: -22.0,
                    max_dynamic_gain_db: -2.0,
                    attack_ms: 8.0,
                    release_ms: 90.0,
                },
                DynamicEqBandConfig {
                    enabled: true,
                    kind: DynamicEqBandKind::HighShelf,
                    freq_hz: 10_000.0,
                    q: 0.707,
                    static_gain_db: 0.8,
                    dynamic_threshold_db: -20.0,
                    max_dynamic_gain_db: -1.0,
                    attack_ms: 10.0,
                    release_ms: 100.0,
                },
            ],
            output_gain_db: 0.0,
            dry_wet: 1.0,
            smoothing_tau_ms: DEFAULT_SMOOTHING_TAU_MS,
        },
        limiter: MasteringLimiterConfig {
            enabled: true,
            drive_db: 2.0,
            ceiling_dbtp: STREAMING_BALANCED_CEILING_DBTP,
            release_ms: 80.0,
            tape_warmth: 0.05,
            dc_block_enabled: true,
            smoothing_tau_ms: DEFAULT_SMOOTHING_TAU_MS,
        },
    }
}

fn warm_tape_config(sample_rate_hz: f64) -> MasteringChainConfig {
    MasteringChainConfig {
        sample_rate_hz,
        compressor: SidechainCompressorConfig {
            enabled: true,
            sidechain_source: SidechainSource::Internal,
            threshold_db: -14.0,
            ratio: 3.0,
            attack_ms: 18.0,
            release_ms: 140.0,
            knee_db: 8.0,
            makeup_gain_db: 1.0,
            dry_wet: 0.85,
            sidechain_hpf_hz: 90.0,
            smoothing_tau_ms: DEFAULT_SMOOTHING_TAU_MS,
        },
        dynamic_eq: DynamicEqConfig {
            enabled: true,
            bands: vec![
                DynamicEqBandConfig {
                    enabled: true,
                    kind: DynamicEqBandKind::LowShelf,
                    freq_hz: 90.0,
                    q: 0.707,
                    static_gain_db: 1.2,
                    dynamic_threshold_db: -16.0,
                    max_dynamic_gain_db: -1.8,
                    attack_ms: 18.0,
                    release_ms: 140.0,
                },
                DynamicEqBandConfig {
                    enabled: true,
                    kind: DynamicEqBandKind::Bell,
                    freq_hz: 320.0,
                    q: 1.2,
                    static_gain_db: 0.4,
                    dynamic_threshold_db: -18.0,
                    max_dynamic_gain_db: -2.5,
                    attack_ms: 14.0,
                    release_ms: 120.0,
                },
                DynamicEqBandConfig {
                    enabled: true,
                    kind: DynamicEqBandKind::Bell,
                    freq_hz: 3_500.0,
                    q: 1.8,
                    static_gain_db: -0.3,
                    dynamic_threshold_db: -22.0,
                    max_dynamic_gain_db: -2.2,
                    attack_ms: 8.0,
                    release_ms: 95.0,
                },
                DynamicEqBandConfig {
                    enabled: true,
                    kind: DynamicEqBandKind::HighShelf,
                    freq_hz: 11_500.0,
                    q: 0.707,
                    static_gain_db: -0.5,
                    dynamic_threshold_db: -20.0,
                    max_dynamic_gain_db: -1.2,
                    attack_ms: 10.0,
                    release_ms: 110.0,
                },
            ],
            output_gain_db: 0.0,
            dry_wet: 1.0,
            smoothing_tau_ms: DEFAULT_SMOOTHING_TAU_MS,
        },
        limiter: MasteringLimiterConfig {
            enabled: true,
            drive_db: 1.5,
            ceiling_dbtp: WARM_TAPE_CEILING_DBTP,
            release_ms: 100.0,
            tape_warmth: 0.45,
            dc_block_enabled: true,
            smoothing_tau_ms: DEFAULT_SMOOTHING_TAU_MS,
        },
    }
}

fn high_dynamic_acoustic_config(sample_rate_hz: f64) -> MasteringChainConfig {
    MasteringChainConfig {
        sample_rate_hz,
        compressor: SidechainCompressorConfig {
            enabled: true,
            sidechain_source: SidechainSource::Internal,
            threshold_db: -20.0,
            ratio: 1.6,
            attack_ms: 25.0,
            release_ms: 180.0,
            knee_db: 10.0,
            makeup_gain_db: 0.5,
            dry_wet: 0.65,
            sidechain_hpf_hz: 70.0,
            smoothing_tau_ms: DEFAULT_SMOOTHING_TAU_MS,
        },
        dynamic_eq: DynamicEqConfig {
            enabled: true,
            bands: vec![
                DynamicEqBandConfig {
                    enabled: true,
                    kind: DynamicEqBandKind::LowShelf,
                    freq_hz: 70.0,
                    q: 0.707,
                    static_gain_db: 0.0,
                    dynamic_threshold_db: -20.0,
                    max_dynamic_gain_db: -1.2,
                    attack_ms: 20.0,
                    release_ms: 160.0,
                },
                DynamicEqBandConfig {
                    enabled: true,
                    kind: DynamicEqBandKind::Bell,
                    freq_hz: 1_200.0,
                    q: 1.1,
                    static_gain_db: 0.2,
                    dynamic_threshold_db: -22.0,
                    max_dynamic_gain_db: -1.5,
                    attack_ms: 15.0,
                    release_ms: 130.0,
                },
                DynamicEqBandConfig {
                    enabled: true,
                    kind: DynamicEqBandKind::HighShelf,
                    freq_hz: 11_000.0,
                    q: 0.707,
                    static_gain_db: 0.8,
                    dynamic_threshold_db: -24.0,
                    max_dynamic_gain_db: -0.8,
                    attack_ms: 12.0,
                    release_ms: 120.0,
                },
            ],
            output_gain_db: 0.0,
            dry_wet: 1.0,
            smoothing_tau_ms: DEFAULT_SMOOTHING_TAU_MS,
        },
        limiter: MasteringLimiterConfig {
            enabled: true,
            drive_db: 0.5,
            ceiling_dbtp: HIGH_DYNAMIC_ACOUSTIC_CEILING_DBTP,
            release_ms: 140.0,
            tape_warmth: 0.0,
            dc_block_enabled: true,
            smoothing_tau_ms: DEFAULT_SMOOTHING_TAU_MS,
        },
    }
}

fn streaming_balanced_macros() -> Result<Vec<MacroSlotSpec>, MasteringChainError> {
    Ok(vec![
        MacroSlotSpec {
            slot: MacroSlot::new(0)?,
            label: "Glue".to_string(),
            default_value: 0.4,
            mappings: vec![
                MacroMapping {
                    target: MasteringParamId::CompressorRatio,
                    min: 1.5,
                    max: 5.0,
                    curve: MacroCurveKind::Logarithmic,
                },
                MacroMapping {
                    target: MasteringParamId::CompressorMakeupGainDb,
                    min: 0.0,
                    max: 3.5,
                    curve: MacroCurveKind::Linear,
                },
            ],
        },
        MacroSlotSpec {
            slot: MacroSlot::new(1)?,
            label: "ToneTilt".to_string(),
            default_value: 0.5,
            mappings: vec![
                MacroMapping {
                    target: MasteringParamId::DynamicEqBandStaticGainDb(0),
                    min: -2.0,
                    max: 2.0,
                    curve: MacroCurveKind::Bipolar,
                },
                MacroMapping {
                    target: MasteringParamId::DynamicEqBandStaticGainDb(3),
                    min: -2.0,
                    max: 2.5,
                    curve: MacroCurveKind::Bipolar,
                },
            ],
        },
        MacroSlotSpec {
            slot: MacroSlot::new(2)?,
            label: "LoudnessDrive".to_string(),
            default_value: 0.25,
            mappings: vec![
                MacroMapping {
                    target: MasteringParamId::LimiterDriveDb,
                    min: 0.0,
                    max: 6.0,
                    curve: MacroCurveKind::Linear,
                },
                MacroMapping {
                    target: MasteringParamId::LimiterReleaseMs,
                    min: 60.0,
                    max: 180.0,
                    curve: MacroCurveKind::Logarithmic,
                },
            ],
        },
    ])
}

fn warm_tape_macros() -> Result<Vec<MacroSlotSpec>, MasteringChainError> {
    Ok(vec![
        MacroSlotSpec {
            slot: MacroSlot::new(0)?,
            label: "TapeWarmth".to_string(),
            default_value: 0.45,
            mappings: vec![
                MacroMapping {
                    target: MasteringParamId::LimiterTapeWarmth,
                    min: 0.1,
                    max: 0.9,
                    curve: MacroCurveKind::Linear,
                },
                MacroMapping {
                    target: MasteringParamId::DynamicEqBandStaticGainDb(0),
                    min: 0.0,
                    max: 2.5,
                    curve: MacroCurveKind::Linear,
                },
            ],
        },
        MacroSlotSpec {
            slot: MacroSlot::new(1)?,
            label: "DeHarsh".to_string(),
            default_value: 0.5,
            mappings: vec![
                MacroMapping {
                    target: MasteringParamId::DynamicEqBandFreqHz(2),
                    min: 2_200.0,
                    max: 5_500.0,
                    curve: MacroCurveKind::Logarithmic,
                },
                MacroMapping {
                    target: MasteringParamId::DynamicEqBandMaxDynamicGainDb(2),
                    min: -5.0,
                    max: 0.0,
                    curve: MacroCurveKind::Linear,
                },
            ],
        },
    ])
}

fn high_dynamic_acoustic_macros() -> Result<Vec<MacroSlotSpec>, MasteringChainError> {
    Ok(vec![
        MacroSlotSpec {
            slot: MacroSlot::new(0)?,
            label: "Air".to_string(),
            default_value: 0.5,
            mappings: vec![
                MacroMapping {
                    target: MasteringParamId::DynamicEqBandStaticGainDb(2),
                    min: -1.5,
                    max: 2.5,
                    curve: MacroCurveKind::Bipolar,
                },
                MacroMapping {
                    target: MasteringParamId::DynamicEqBandFreqHz(2),
                    min: 8_000.0,
                    max: 14_000.0,
                    curve: MacroCurveKind::Logarithmic,
                },
            ],
        },
        MacroSlotSpec {
            slot: MacroSlot::new(1)?,
            label: "GentleGlue".to_string(),
            default_value: 0.35,
            mappings: vec![
                MacroMapping {
                    target: MasteringParamId::CompressorDryWet,
                    min: 0.2,
                    max: 0.9,
                    curve: MacroCurveKind::Linear,
                },
                MacroMapping {
                    target: MasteringParamId::LimiterDriveDb,
                    min: 0.0,
                    max: 2.5,
                    curve: MacroCurveKind::Linear,
                },
            ],
        },
    ])
}
