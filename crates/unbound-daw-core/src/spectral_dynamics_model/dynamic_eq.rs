use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::error::{SpectralDynamicsModelError, validate_finite_in_range};
use super::types::{
    ChannelProcessingMode, EqFilterShape, MAX_DYNAMIC_EQ_NODES, MAX_FREQ_HZ, MIN_FREQ_HZ,
};

pub const MIN_STATIC_GAIN_DB: f64 = -30.0;
pub const MAX_STATIC_GAIN_DB: f64 = 30.0;
pub const MIN_Q: f64 = 0.1;
pub const MAX_Q: f64 = 30.0;
pub const MIN_DYNAMIC_RANGE_DB: f64 = -24.0;
pub const MAX_DYNAMIC_RANGE_DB: f64 = 24.0;
pub const MIN_THRESHOLD_DB: f64 = -60.0;
pub const MAX_THRESHOLD_DB: f64 = 0.0;
pub const MIN_KNEE_DB: f64 = 0.0;
pub const MAX_KNEE_DB: f64 = 12.0;
pub const MIN_EQ_ATTACK_MS: f64 = 0.1;
pub const MAX_EQ_ATTACK_MS: f64 = 250.0;
pub const MIN_EQ_RELEASE_MS: f64 = 5.0;
pub const MAX_EQ_RELEASE_MS: f64 = 2000.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DynamicEqNodeSpec {
    pub node_id: u8,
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

impl Default for DynamicEqNodeSpec {
    fn default() -> Self {
        Self {
            node_id: 1,
            enabled: true,
            solo: false,
            shape: EqFilterShape::Bell,
            channel_mode: ChannelProcessingMode::Stereo,
            freq_hz: 1000.0,
            static_gain_db: 0.0,
            q: 1.0,
            dynamic_enabled: false,
            dynamic_range_db: 0.0,
            threshold_db: -18.0,
            auto_threshold: true,
            knee_db: 3.0,
            attack_ms: 10.0,
            release_ms: 120.0,
            use_external_sidechain: false,
        }
    }
}

pub fn validate_dynamic_eq_node(
    node: &DynamicEqNodeSpec,
) -> Result<(), SpectralDynamicsModelError> {
    validate_finite_in_range("eq_node.freq_hz", node.freq_hz, MIN_FREQ_HZ, MAX_FREQ_HZ)?;
    validate_finite_in_range(
        "eq_node.static_gain_db",
        node.static_gain_db,
        MIN_STATIC_GAIN_DB,
        MAX_STATIC_GAIN_DB,
    )?;
    validate_finite_in_range("eq_node.q", node.q, MIN_Q, MAX_Q)?;
    validate_finite_in_range(
        "eq_node.dynamic_range_db",
        node.dynamic_range_db,
        MIN_DYNAMIC_RANGE_DB,
        MAX_DYNAMIC_RANGE_DB,
    )?;
    validate_finite_in_range(
        "eq_node.threshold_db",
        node.threshold_db,
        MIN_THRESHOLD_DB,
        MAX_THRESHOLD_DB,
    )?;
    validate_finite_in_range("eq_node.knee_db", node.knee_db, MIN_KNEE_DB, MAX_KNEE_DB)?;
    validate_finite_in_range(
        "eq_node.attack_ms",
        node.attack_ms,
        MIN_EQ_ATTACK_MS,
        MAX_EQ_ATTACK_MS,
    )?;
    validate_finite_in_range(
        "eq_node.release_ms",
        node.release_ms,
        MIN_EQ_RELEASE_MS,
        MAX_EQ_RELEASE_MS,
    )?;
    Ok(())
}

pub fn validate_dynamic_eq_nodes(
    nodes: &[DynamicEqNodeSpec],
) -> Result<(), SpectralDynamicsModelError> {
    if nodes.len() > MAX_DYNAMIC_EQ_NODES {
        return Err(SpectralDynamicsModelError::TooManyEqNodes {
            count: nodes.len(),
            max: MAX_DYNAMIC_EQ_NODES,
        });
    }
    let mut seen_ids = BTreeSet::new();
    for node in nodes {
        if !seen_ids.insert(node.node_id) {
            return Err(SpectralDynamicsModelError::DuplicateEqNodeId {
                node_id: node.node_id,
            });
        }
        validate_dynamic_eq_node(node)?;
    }
    Ok(())
}
