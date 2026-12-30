use serde::{Deserialize, Serialize};

use super::dynamic_eq::{MAX_Q, MIN_Q};
use super::error::{SpectralDynamicsModelError, validate_finite_in_range};
use super::types::{
    MAX_FREQ_HZ, MAX_RESONANCE_WEIGHT_NODES, MAX_UNIT_RATIO, MIN_FREQ_HZ, MIN_UNIT_RATIO,
    ResonanceCharacterMode,
};

pub const MIN_RESONANCE_DEPTH: f64 = 0.0;
pub const MAX_RESONANCE_DEPTH: f64 = 10.0;
pub const MIN_RESONANCE_SHARPNESS: f64 = 0.0;
pub const MAX_RESONANCE_SHARPNESS: f64 = 10.0;
pub const MIN_RESONANCE_SELECTIVITY: f64 = 0.0;
pub const MAX_RESONANCE_SELECTIVITY: f64 = 10.0;
pub const MIN_RESONANCE_ATTACK_MS: f64 = 0.1;
pub const MAX_RESONANCE_ATTACK_MS: f64 = 200.0;
pub const MIN_RESONANCE_RELEASE_MS: f64 = 5.0;
pub const MAX_RESONANCE_RELEASE_MS: f64 = 2000.0;
pub const MIN_WEIGHT_GAIN_DB: f64 = -24.0;
pub const MAX_WEIGHT_GAIN_DB: f64 = 24.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResonanceWeightNode {
    pub enabled: bool,
    pub freq_hz: f64,
    pub weight_gain_db: f64,
    pub q: f64,
}

impl Default for ResonanceWeightNode {
    fn default() -> Self {
        Self {
            enabled: false,
            freq_hz: 2500.0,
            weight_gain_db: 0.0,
            q: 1.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpectralResonanceConfig {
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
    pub weight_nodes: [ResonanceWeightNode; MAX_RESONANCE_WEIGHT_NODES],
    pub use_external_sidechain: bool,
    pub wet_mix: f64,
}

impl Default for SpectralResonanceConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            character: ResonanceCharacterMode::Soft,
            depth: 2.5,
            sharpness: 5.0,
            selectivity: 5.0,
            attack_ms: 8.0,
            release_ms: 80.0,
            stereo_link: 0.85,
            low_cut_hz: 120.0,
            high_cut_hz: 16_000.0,
            weight_nodes: [
                ResonanceWeightNode {
                    enabled: false,
                    freq_hz: 300.0,
                    weight_gain_db: 0.0,
                    q: 1.2,
                },
                ResonanceWeightNode {
                    enabled: false,
                    freq_hz: 1200.0,
                    weight_gain_db: 0.0,
                    q: 1.2,
                },
                ResonanceWeightNode {
                    enabled: false,
                    freq_hz: 3500.0,
                    weight_gain_db: 0.0,
                    q: 1.5,
                },
                ResonanceWeightNode {
                    enabled: false,
                    freq_hz: 7500.0,
                    weight_gain_db: 0.0,
                    q: 1.5,
                },
            ],
            use_external_sidechain: false,
            wet_mix: 1.0,
        }
    }
}

pub fn validate_resonance_weight_node(
    node: &ResonanceWeightNode,
) -> Result<(), SpectralDynamicsModelError> {
    validate_finite_in_range(
        "resonance.weight_node.freq_hz",
        node.freq_hz,
        MIN_FREQ_HZ,
        MAX_FREQ_HZ,
    )?;
    validate_finite_in_range(
        "resonance.weight_node.weight_gain_db",
        node.weight_gain_db,
        MIN_WEIGHT_GAIN_DB,
        MAX_WEIGHT_GAIN_DB,
    )?;
    validate_finite_in_range("resonance.weight_node.q", node.q, MIN_Q, MAX_Q)?;
    Ok(())
}

pub fn validate_resonance_config(
    config: &SpectralResonanceConfig,
) -> Result<(), SpectralDynamicsModelError> {
    validate_finite_in_range(
        "resonance.depth",
        config.depth,
        MIN_RESONANCE_DEPTH,
        MAX_RESONANCE_DEPTH,
    )?;
    validate_finite_in_range(
        "resonance.sharpness",
        config.sharpness,
        MIN_RESONANCE_SHARPNESS,
        MAX_RESONANCE_SHARPNESS,
    )?;
    validate_finite_in_range(
        "resonance.selectivity",
        config.selectivity,
        MIN_RESONANCE_SELECTIVITY,
        MAX_RESONANCE_SELECTIVITY,
    )?;
    validate_finite_in_range(
        "resonance.attack_ms",
        config.attack_ms,
        MIN_RESONANCE_ATTACK_MS,
        MAX_RESONANCE_ATTACK_MS,
    )?;
    validate_finite_in_range(
        "resonance.release_ms",
        config.release_ms,
        MIN_RESONANCE_RELEASE_MS,
        MAX_RESONANCE_RELEASE_MS,
    )?;
    validate_finite_in_range(
        "resonance.stereo_link",
        config.stereo_link,
        MIN_UNIT_RATIO,
        MAX_UNIT_RATIO,
    )?;
    validate_finite_in_range(
        "resonance.low_cut_hz",
        config.low_cut_hz,
        MIN_FREQ_HZ,
        MAX_FREQ_HZ,
    )?;
    validate_finite_in_range(
        "resonance.high_cut_hz",
        config.high_cut_hz,
        MIN_FREQ_HZ,
        MAX_FREQ_HZ,
    )?;
    if config.low_cut_hz >= config.high_cut_hz {
        return Err(SpectralDynamicsModelError::InvalidCutoffOrder {
            low_field: "resonance.low_cut_hz",
            low_hz: config.low_cut_hz,
            high_field: "resonance.high_cut_hz",
            high_hz: config.high_cut_hz,
        });
    }
    for node in &config.weight_nodes {
        validate_resonance_weight_node(node)?;
    }
    validate_finite_in_range(
        "resonance.wet_mix",
        config.wet_mix,
        MIN_UNIT_RATIO,
        MAX_UNIT_RATIO,
    )?;
    Ok(())
}
