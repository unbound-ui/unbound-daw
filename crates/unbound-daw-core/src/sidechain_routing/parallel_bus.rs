use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::id::{BusId, TrackId};

use super::topology::SidechainRoutingGraph;
use super::types::{
    ParallelBusPresetKind, ParallelBusRoute, SidechainFilterMode, SidechainFilterSpec,
    SidechainRoutingError, SidechainTapPoint,
};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ParallelBusPresetSpec {
    pub kind: ParallelBusPresetKind,
    pub default_bus_name: &'static str,
    pub tap_point: SidechainTapPoint,
    pub default_dry_wet: f64,
    pub default_send_gain_db: f64,
    pub compressor_threshold_db: f64,
    pub compressor_ratio: f64,
    pub compressor_attack_ms: f64,
    pub compressor_release_ms: f64,
    pub default_filter: SidechainFilterSpec,
}

pub const fn parallel_bus_preset_spec(kind: ParallelBusPresetKind) -> ParallelBusPresetSpec {
    match kind {
        ParallelBusPresetKind::DrumParallelCompression => ParallelBusPresetSpec {
            kind,
            default_bus_name: "鼓组并行压缩总线",
            tap_point: SidechainTapPoint::PostFader,
            default_dry_wet: 0.35,
            default_send_gain_db: 0.0,
            compressor_threshold_db: -24.0,
            compressor_ratio: 8.0,
            compressor_attack_ms: 5.0,
            compressor_release_ms: 85.0,
            default_filter: SidechainFilterSpec {
                mode: SidechainFilterMode::HighPass,
                cutoff_hz: 90.0,
                q: 0.707,
            },
        },
        ParallelBusPresetKind::VocalParallelExcitement => ParallelBusPresetSpec {
            kind,
            default_bus_name: "人声并行激励总线",
            tap_point: SidechainTapPoint::PostFx,
            default_dry_wet: 0.25,
            default_send_gain_db: -1.5,
            compressor_threshold_db: -18.0,
            compressor_ratio: 4.5,
            compressor_attack_ms: 8.0,
            compressor_release_ms: 120.0,
            default_filter: SidechainFilterSpec {
                mode: SidechainFilterMode::HighPass,
                cutoff_hz: 180.0,
                q: 0.8,
            },
        },
        ParallelBusPresetKind::BassHighFreqDrive => ParallelBusPresetSpec {
            kind,
            default_bus_name: "贝斯高频失真总线",
            tap_point: SidechainTapPoint::PreFader,
            default_dry_wet: 0.30,
            default_send_gain_db: 0.0,
            compressor_threshold_db: -20.0,
            compressor_ratio: 6.0,
            compressor_attack_ms: 3.0,
            compressor_release_ms: 70.0,
            default_filter: SidechainFilterSpec {
                mode: SidechainFilterMode::HighPass,
                cutoff_hz: 260.0,
                q: 0.9,
            },
        },
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParallelAudibilitySnapshot {
    pub any_solo_active: bool,
    pub bus_audible: BTreeMap<BusId, bool>,
    pub active_source_tracks: BTreeMap<BusId, Vec<TrackId>>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ParallelBusWizard;

impl ParallelBusWizard {
    pub fn apply_preset(
        graph: &mut SidechainRoutingGraph,
        preset: ParallelBusPresetKind,
        source_tracks: Vec<TrackId>,
        custom_name: Option<String>,
    ) -> Result<ParallelBusRoute, SidechainRoutingError> {
        graph.create_parallel_bus(preset, source_tracks, custom_name)
    }

    pub const fn preset_spec(preset: ParallelBusPresetKind) -> ParallelBusPresetSpec {
        parallel_bus_preset_spec(preset)
    }
}
