use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;
use unbound_daw_core::id::{BusId, TrackId};
use unbound_daw_core::timebase::SampleRate;

pub const DEFAULT_GROUP_BUS_SMOOTHING_TAU_MS: f64 = 8.0;
pub const DEFAULT_MAX_PDC_LATENCY_SAMPLES: usize = 192_000;
pub const MIN_GROUP_BUS_GAIN_DB: f64 = -96.0;
pub const MAX_GROUP_BUS_GAIN_DB: f64 = 12.0;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum GroupBusMixError {
    #[error("duplicate group bus id: {}", bus_id.get())]
    DuplicateBusId { bus_id: BusId },
    #[error("duplicate track id: {}", track_id.get())]
    DuplicateTrackId { track_id: TrackId },
    #[error("group bus {} cannot route to itself", bus_id.get())]
    SelfParentCycle { bus_id: BusId },
    #[error("group bus routing cycle detected involving {} buses", involved.len())]
    BusRoutingCycle { involved: Vec<BusId> },
    #[error(
        "group bus {} references missing parent bus {}",
        bus_id.get(),
        parent_bus_id.get()
    )]
    DanglingParentBus { bus_id: BusId, parent_bus_id: BusId },
    #[error(
        "track {} references missing target group bus {}",
        track_id.get(),
        target_bus_id.get()
    )]
    DanglingTrackTargetBus {
        track_id: TrackId,
        target_bus_id: BusId,
    },
    #[error("invalid gain_db value: {gain_db}")]
    InvalidGainDb { gain_db: f64 },
    #[error("invalid pan value: {pan} (expected finite value in [-1.0, 1.0])")]
    InvalidPan { pan: f64 },
    #[error("invalid sample rate: {sample_rate_hz} Hz")]
    InvalidSampleRate { sample_rate_hz: u32 },
    #[error("invalid smoothing tau_ms: {tau_ms}")]
    InvalidSmoothingTauMs { tau_ms: f64 },
    #[error(
        "required PDC latency {required_samples} exceeds maximum supported {max_supported_samples}"
    )]
    MaxLatencyExceeded {
        bus_id: Option<BusId>,
        required_samples: usize,
        max_supported_samples: usize,
    },
    #[error("invalid block frames: provided {provided}, expected {expected}")]
    InvalidBlockFrames { provided: usize, expected: usize },
    #[error("track input count mismatch: provided {provided}, expected {expected}")]
    TrackInputCountMismatch { provided: usize, expected: usize },
    #[error(
        "track {} slice length mismatch: left={left_len}, right={right_len}, expected={expected_frames}",
        track_id.get()
    )]
    TrackSliceLengthMismatch {
        track_id: TrackId,
        left_len: usize,
        right_len: usize,
        expected_frames: usize,
    },
    #[error("group bus {} not found in compiled plan", bus_id.get())]
    BusNotFound { bus_id: BusId },
    #[error("track {} not found in compiled plan", track_id.get())]
    TrackNotFound { track_id: TrackId },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GroupBusMixConfig {
    pub sample_rate: SampleRate,
    pub smoothing_tau_ms: f64,
    pub max_pdc_latency_samples: usize,
    pub dc_block_enabled: bool,
    pub safety_limiter_enabled: bool,
}

impl GroupBusMixConfig {
    pub fn new(sample_rate: SampleRate) -> Result<Self, GroupBusMixError> {
        let cfg = Self {
            sample_rate,
            smoothing_tau_ms: DEFAULT_GROUP_BUS_SMOOTHING_TAU_MS,
            max_pdc_latency_samples: DEFAULT_MAX_PDC_LATENCY_SAMPLES,
            dc_block_enabled: true,
            safety_limiter_enabled: true,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), GroupBusMixError> {
        let sr = self.sample_rate.get();
        if sr == 0 {
            return Err(GroupBusMixError::InvalidSampleRate { sample_rate_hz: sr });
        }
        if !self.smoothing_tau_ms.is_finite() || self.smoothing_tau_ms <= 0.0 {
            return Err(GroupBusMixError::InvalidSmoothingTauMs {
                tau_ms: self.smoothing_tau_ms,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GroupBusNodeSpec {
    pub bus_id: BusId,
    pub parent_bus_id: Option<BusId>,
    pub topo_level: u32,
    pub gain_db: f64,
    pub pan: f64,
    pub mute: bool,
    pub solo: bool,
    pub declared_latency_samples: usize,
}

impl GroupBusNodeSpec {
    pub const fn new(
        bus_id: BusId,
        parent_bus_id: Option<BusId>,
        gain_db: f64,
        pan: f64,
        mute: bool,
        solo: bool,
        declared_latency_samples: usize,
    ) -> Self {
        Self {
            bus_id,
            parent_bus_id,
            topo_level: 0,
            gain_db,
            pan,
            mute,
            solo,
            declared_latency_samples,
        }
    }

    pub const fn with_topo_level(mut self, topo_level: u32) -> Self {
        self.topo_level = topo_level;
        self
    }

    pub fn validate_params(&self) -> Result<(), GroupBusMixError> {
        if !self.gain_db.is_finite() {
            return Err(GroupBusMixError::InvalidGainDb {
                gain_db: self.gain_db,
            });
        }
        if !self.pan.is_finite() || !(-1.0..=1.0).contains(&self.pan) {
            return Err(GroupBusMixError::InvalidPan { pan: self.pan });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GroupBusTrackSpec {
    pub track_id: TrackId,
    pub target_bus_id: Option<BusId>,
    pub gain_db: f64,
    pub pan: f64,
    pub mute: bool,
    pub solo: bool,
    pub declared_latency_samples: usize,
}

impl GroupBusTrackSpec {
    pub const fn new(
        track_id: TrackId,
        target_bus_id: Option<BusId>,
        gain_db: f64,
        pan: f64,
        mute: bool,
        solo: bool,
        declared_latency_samples: usize,
    ) -> Self {
        Self {
            track_id,
            target_bus_id,
            gain_db,
            pan,
            mute,
            solo,
            declared_latency_samples,
        }
    }

    pub fn validate_params(&self) -> Result<(), GroupBusMixError> {
        if !self.gain_db.is_finite() {
            return Err(GroupBusMixError::InvalidGainDb {
                gain_db: self.gain_db,
            });
        }
        if !self.pan.is_finite() || !(-1.0..=1.0).contains(&self.pan) {
            return Err(GroupBusMixError::InvalidPan { pan: self.pan });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompiledGroupBusNode {
    pub spec: GroupBusNodeSpec,
    pub parent_bus_idx: Option<usize>,
    pub topo_level: u32,
    pub input_aligned_latency_samples: usize,
    pub cumulative_latency_samples: usize,
    pub compensation_delay_samples: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompiledGroupBusTrack {
    pub spec: GroupBusTrackSpec,
    pub target_bus_idx: Option<usize>,
    pub compensation_delay_samples: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompiledGroupBusPlan {
    config: GroupBusMixConfig,
    tracks: Vec<CompiledGroupBusTrack>,
    buses: Vec<CompiledGroupBusNode>,
    track_index_by_id: BTreeMap<TrackId, usize>,
    bus_index_by_id: BTreeMap<BusId, usize>,
    total_master_latency_samples: usize,
    max_topo_level: u32,
}

impl CompiledGroupBusPlan {
    pub fn compile(
        track_specs: &[GroupBusTrackSpec],
        bus_specs: &[GroupBusNodeSpec],
        config: GroupBusMixConfig,
    ) -> Result<Self, GroupBusMixError> {
        config.validate()?;

        let mut bus_map: BTreeMap<BusId, GroupBusNodeSpec> = BTreeMap::new();
        for &spec in bus_specs {
            spec.validate_params()?;
            if bus_map.insert(spec.bus_id, spec).is_some() {
                return Err(GroupBusMixError::DuplicateBusId {
                    bus_id: spec.bus_id,
                });
            }
        }

        for (&bus_id, spec) in &bus_map {
            if let Some(parent_id) = spec.parent_bus_id {
                if parent_id == bus_id {
                    return Err(GroupBusMixError::SelfParentCycle { bus_id });
                }
                if !bus_map.contains_key(&parent_id) {
                    return Err(GroupBusMixError::DanglingParentBus {
                        bus_id,
                        parent_bus_id: parent_id,
                    });
                }
            }
        }

        let mut seen_tracks: BTreeSet<TrackId> = BTreeSet::new();
        for &track in track_specs {
            track.validate_params()?;
            if !seen_tracks.insert(track.track_id) {
                return Err(GroupBusMixError::DuplicateTrackId {
                    track_id: track.track_id,
                });
            }
            if let Some(target_bus_id) = track.target_bus_id
                && !bus_map.contains_key(&target_bus_id)
            {
                return Err(GroupBusMixError::DanglingTrackTargetBus {
                    track_id: track.track_id,
                    target_bus_id,
                });
            }
        }

        let (topo_ids, topo_levels) = topo_sort_group_buses(&bus_map)?;
        let mut bus_index_by_id: BTreeMap<BusId, usize> = BTreeMap::new();
        for (idx, &bus_id) in topo_ids.iter().enumerate() {
            bus_index_by_id.insert(bus_id, idx);
        }

        let mut track_index_by_id: BTreeMap<TrackId, usize> = BTreeMap::new();
        let mut sorted_tracks = track_specs.to_vec();
        sorted_tracks.sort_by_key(|t| t.track_id);
        for (idx, track) in sorted_tracks.iter().enumerate() {
            track_index_by_id.insert(track.track_id, idx);
        }

        let bus_count = topo_ids.len();
        let mut input_aligned_latencies = vec![0usize; bus_count];
        let mut cumulative_latencies = vec![0usize; bus_count];
        let mut bus_comp_delays = vec![0usize; bus_count];
        let mut track_comp_delays = vec![0usize; sorted_tracks.len()];

        for (bus_idx, &bus_id) in topo_ids.iter().enumerate() {
            let spec = bus_map[&bus_id];
            let mut max_in_latency = 0usize;

            for track in &sorted_tracks {
                if track.target_bus_id == Some(bus_id) {
                    max_in_latency = max_in_latency.max(track.declared_latency_samples);
                }
            }

            for (child_idx, &child_id) in topo_ids.iter().enumerate() {
                if bus_map[&child_id].parent_bus_id == Some(bus_id) {
                    max_in_latency = max_in_latency.max(cumulative_latencies[child_idx]);
                }
            }

            let out_latency = max_in_latency
                .checked_add(spec.declared_latency_samples)
                .ok_or(GroupBusMixError::MaxLatencyExceeded {
                    bus_id: Some(bus_id),
                    required_samples: usize::MAX,
                    max_supported_samples: config.max_pdc_latency_samples,
                })?;

            if out_latency > config.max_pdc_latency_samples {
                return Err(GroupBusMixError::MaxLatencyExceeded {
                    bus_id: Some(bus_id),
                    required_samples: out_latency,
                    max_supported_samples: config.max_pdc_latency_samples,
                });
            }

            input_aligned_latencies[bus_idx] = max_in_latency;
            cumulative_latencies[bus_idx] = out_latency;

            for (track_idx, track) in sorted_tracks.iter().enumerate() {
                if track.target_bus_id == Some(bus_id) {
                    track_comp_delays[track_idx] =
                        max_in_latency.saturating_sub(track.declared_latency_samples);
                }
            }

            for (child_idx, &child_id) in topo_ids.iter().enumerate() {
                if bus_map[&child_id].parent_bus_id == Some(bus_id) {
                    bus_comp_delays[child_idx] =
                        max_in_latency.saturating_sub(cumulative_latencies[child_idx]);
                }
            }
        }

        let mut total_master_latency_samples = 0usize;
        for track in &sorted_tracks {
            if track.target_bus_id.is_none() {
                total_master_latency_samples =
                    total_master_latency_samples.max(track.declared_latency_samples);
            }
        }
        for (bus_idx, &bus_id) in topo_ids.iter().enumerate() {
            if bus_map[&bus_id].parent_bus_id.is_none() {
                total_master_latency_samples =
                    total_master_latency_samples.max(cumulative_latencies[bus_idx]);
            }
        }

        if total_master_latency_samples > config.max_pdc_latency_samples {
            return Err(GroupBusMixError::MaxLatencyExceeded {
                bus_id: None,
                required_samples: total_master_latency_samples,
                max_supported_samples: config.max_pdc_latency_samples,
            });
        }

        for (track_idx, track) in sorted_tracks.iter().enumerate() {
            if track.target_bus_id.is_none() {
                track_comp_delays[track_idx] =
                    total_master_latency_samples.saturating_sub(track.declared_latency_samples);
            }
        }
        for (bus_idx, &bus_id) in topo_ids.iter().enumerate() {
            if bus_map[&bus_id].parent_bus_id.is_none() {
                bus_comp_delays[bus_idx] =
                    total_master_latency_samples.saturating_sub(cumulative_latencies[bus_idx]);
            }
        }

        let mut buses = Vec::with_capacity(bus_count);
        let mut max_topo_level = 0u32;
        for (bus_idx, &bus_id) in topo_ids.iter().enumerate() {
            let mut spec = bus_map[&bus_id];
            let topo_level = topo_levels[&bus_id];
            spec.topo_level = topo_level;
            max_topo_level = max_topo_level.max(topo_level);
            let parent_bus_idx = spec
                .parent_bus_id
                .and_then(|parent_id| bus_index_by_id.get(&parent_id).copied());
            buses.push(CompiledGroupBusNode {
                spec,
                parent_bus_idx,
                topo_level,
                input_aligned_latency_samples: input_aligned_latencies[bus_idx],
                cumulative_latency_samples: cumulative_latencies[bus_idx],
                compensation_delay_samples: bus_comp_delays[bus_idx],
            });
        }

        let mut tracks = Vec::with_capacity(sorted_tracks.len());
        for (track_idx, spec) in sorted_tracks.into_iter().enumerate() {
            let target_bus_idx = spec
                .target_bus_id
                .and_then(|bus_id| bus_index_by_id.get(&bus_id).copied());
            tracks.push(CompiledGroupBusTrack {
                spec,
                target_bus_idx,
                compensation_delay_samples: track_comp_delays[track_idx],
            });
        }

        Ok(Self {
            config,
            tracks,
            buses,
            track_index_by_id,
            bus_index_by_id,
            total_master_latency_samples,
            max_topo_level,
        })
    }

    pub const fn config(&self) -> GroupBusMixConfig {
        self.config
    }

    pub fn tracks(&self) -> &[CompiledGroupBusTrack] {
        &self.tracks
    }

    pub fn buses(&self) -> &[CompiledGroupBusNode] {
        &self.buses
    }

    pub fn bus_count(&self) -> usize {
        self.buses.len()
    }

    pub fn track_count(&self) -> usize {
        self.tracks.len()
    }

    pub fn bus_index(&self, bus_id: BusId) -> Option<usize> {
        self.bus_index_by_id.get(&bus_id).copied()
    }

    pub fn track_index(&self, track_id: TrackId) -> Option<usize> {
        self.track_index_by_id.get(&track_id).copied()
    }

    pub fn bus_node(&self, bus_id: BusId) -> Option<&CompiledGroupBusNode> {
        self.bus_index(bus_id).map(|idx| &self.buses[idx])
    }

    pub fn track_node(&self, track_id: TrackId) -> Option<&CompiledGroupBusTrack> {
        self.track_index(track_id).map(|idx| &self.tracks[idx])
    }

    pub const fn total_master_latency_samples(&self) -> usize {
        self.total_master_latency_samples
    }

    pub const fn max_topo_level(&self) -> u32 {
        self.max_topo_level
    }

    pub fn topo_order_bus_ids(&self) -> Vec<BusId> {
        self.buses.iter().map(|b| b.spec.bus_id).collect()
    }
}

fn topo_sort_group_buses(
    bus_map: &BTreeMap<BusId, GroupBusNodeSpec>,
) -> Result<(Vec<BusId>, BTreeMap<BusId, u32>), GroupBusMixError> {
    if bus_map.is_empty() {
        return Ok((Vec::new(), BTreeMap::new()));
    }

    let mut indegree: BTreeMap<BusId, usize> = bus_map.keys().map(|&id| (id, 0)).collect();
    let mut level: BTreeMap<BusId, u32> = bus_map.keys().map(|&id| (id, 0)).collect();

    for spec in bus_map.values() {
        if let Some(parent_id) = spec.parent_bus_id
            && let Some(deg) = indegree.get_mut(&parent_id)
        {
            *deg += 1;
        }
    }

    let mut ready: BTreeSet<(u32, BusId)> = indegree
        .iter()
        .filter_map(|(&id, &deg)| if deg == 0 { Some((0u32, id)) } else { None })
        .collect();
    let mut order = Vec::with_capacity(bus_map.len());

    while let Some((cur_level, bus_id)) = ready.pop_first() {
        order.push(bus_id);
        if let Some(parent_id) = bus_map[&bus_id].parent_bus_id {
            if let Some(parent_level) = level.get_mut(&parent_id) {
                *parent_level = (*parent_level).max(cur_level.saturating_add(1));
            }
            if let Some(deg) = indegree.get_mut(&parent_id) {
                *deg -= 1;
                if *deg == 0 {
                    let next_level = level[&parent_id];
                    ready.insert((next_level, parent_id));
                }
            }
        }
    }

    if order.len() != bus_map.len() {
        let involved: Vec<BusId> = indegree
            .into_iter()
            .filter_map(|(id, deg)| if deg > 0 { Some(id) } else { None })
            .collect();
        return Err(GroupBusMixError::BusRoutingCycle { involved });
    }

    Ok((order, level))
}
