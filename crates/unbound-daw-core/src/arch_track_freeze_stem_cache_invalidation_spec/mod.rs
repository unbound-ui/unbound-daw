use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

const FNV_OFFSET_BASIS_64: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME_64: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StemCacheKey(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CacheVersion(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SampleRange {
    pub start_sample: u64,
    pub end_sample: u64,
}

impl SampleRange {
    pub fn new(start_sample: u64, end_sample: u64) -> Result<Self, SpecError> {
        if start_sample >= end_sample {
            return Err(SpecError::InvalidSampleRange {
                start_sample,
                end_sample,
            });
        }
        Ok(Self {
            start_sample,
            end_sample,
        })
    }

    pub fn length(&self) -> u64 {
        self.end_sample.saturating_sub(self.start_sample)
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        self.start_sample < other.end_sample && other.start_sample < self.end_sample
    }

    pub fn extend_tail(&self, tail_samples: u64) -> Self {
        Self {
            start_sample: self.start_sample,
            end_sample: self.end_sample.saturating_add(tail_samples),
        }
    }

    pub fn union(&self, other: &Self) -> Self {
        Self {
            start_sample: self.start_sample.min(other.start_sample),
            end_sample: self.end_sample.max(other.end_sample),
        }
    }
}

pub fn coalesce_ranges(ranges: &[SampleRange], merge_gap_samples: u64) -> Vec<SampleRange> {
    if ranges.is_empty() {
        return Vec::new();
    }
    let mut sorted = ranges.to_vec();
    sorted.sort();
    let mut merged: Vec<SampleRange> = Vec::with_capacity(sorted.len());
    for range in sorted {
        match merged.last_mut() {
            Some(last)
                if range.start_sample <= last.end_sample.saturating_add(merge_gap_samples) =>
            {
                if range.end_sample > last.end_sample {
                    last.end_sample = range.end_sample;
                }
            }
            _ => merged.push(range),
        }
    }
    merged
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpecError {
    InvalidSampleRange {
        start_sample: u64,
        end_sample: u64,
    },
    TrackNotFound {
        track_id: TrackId,
    },
    DuplicateTrack {
        track_id: TrackId,
    },
    PluginSlotOutOfBounds {
        track_id: TrackId,
        slot_index: usize,
        slot_count: usize,
    },
    SidechainCycleDetected {
        involved_tracks: Vec<TrackId>,
    },
    SelfSidechainNotAllowed {
        track_id: TrackId,
    },
    InvalidQuotaConfig {
        max_bytes: u64,
        high_watermark_bytes: u64,
        target_bytes: u64,
        max_versions_per_track: usize,
    },
    CacheEntryNotFound {
        key: StemCacheKey,
    },
    RefCountUnderflow {
        key: StemCacheKey,
    },
    QuotaExhaustedByPinnedEntries {
        requested_bytes: u64,
        pinned_bytes: u64,
        max_bytes: u64,
    },
    InvalidFreezeStateTransition {
        track_id: TrackId,
        current_state: &'static str,
        action: &'static str,
    },
    CacheTrackMismatch {
        key: StemCacheKey,
        target_track: TrackId,
        actual_track: TrackId,
    },
}

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRange {
                start_sample,
                end_sample,
            } => write!(
                f,
                "采样区间无效：起始位置 {} 必须严格小于结束位置 {}",
                start_sample, end_sample
            ),
            Self::TrackNotFound { track_id } => {
                write!(f, "未找到指定音轨：编号 {}", track_id.0)
            }
            Self::DuplicateTrack { track_id } => {
                write!(f, "音轨编号重复注册：编号 {}", track_id.0)
            }
            Self::PluginSlotOutOfBounds {
                track_id,
                slot_index,
                slot_count,
            } => write!(
                f,
                "音轨 {} 的插件槽索引 {} 超出当前插槽总数 {}",
                track_id.0, slot_index, slot_count
            ),
            Self::SidechainCycleDetected { involved_tracks } => {
                let ids: Vec<String> = involved_tracks.iter().map(|id| id.0.to_string()).collect();
                write!(f, "检测到侧链依赖环路，涉及音轨：[{}]", ids.join("、"))
            }
            Self::SelfSidechainNotAllowed { track_id } => {
                write!(f, "音轨 {} 不允许将自身作为侧链输入源", track_id.0)
            }
            Self::InvalidQuotaConfig {
                max_bytes,
                high_watermark_bytes,
                target_bytes,
                max_versions_per_track,
            } => write!(
                f,
                "磁盘配额配置非法：最大容量 {}、高水位 {}、回收目标 {}、单轨版本上限 {}",
                max_bytes, high_watermark_bytes, target_bytes, max_versions_per_track
            ),
            Self::CacheEntryNotFound { key } => {
                write!(f, "未找到指定的分轨缓存项：键值 {}", key.0)
            }
            Self::RefCountUnderflow { key } => {
                write!(f, "分轨缓存项 {} 的引用计数已为零，无法继续释放", key.0)
            }
            Self::QuotaExhaustedByPinnedEntries {
                requested_bytes,
                pinned_bytes,
                max_bytes,
            } => write!(
                f,
                "磁盘缓存配额不足：请求写入 {} 字节，但受引用保护的常驻缓存已占用 {} 字节，超出上限 {} 字节",
                requested_bytes, pinned_bytes, max_bytes
            ),
            Self::InvalidFreezeStateTransition {
                track_id,
                current_state,
                action,
            } => write!(
                f,
                "音轨 {} 冻结状态迁移非法：当前状态为「{}」，无法执行「{}」",
                track_id.0, current_state, action
            ),
            Self::CacheTrackMismatch {
                key,
                target_track,
                actual_track,
            } => write!(
                f,
                "分轨缓存项 {} 归属音轨不匹配：期望音轨 {}，实际归属音轨 {}",
                key.0, target_track.0, actual_track.0
            ),
        }
    }
}

impl std::error::Error for SpecError {}

#[derive(Debug, Clone, Copy)]
pub struct DeterministicHasher64 {
    state: u64,
}

impl DeterministicHasher64 {
    pub fn new(domain_tag: u64) -> Self {
        let mut hasher = Self {
            state: FNV_OFFSET_BASIS_64,
        };
        hasher.write_u64(domain_tag);
        hasher
    }

    pub fn write_bytes(&mut self, bytes: &[u8]) {
        self.write_u64(bytes.len() as u64);
        for &byte in bytes {
            self.state ^= u64::from(byte);
            self.state = self.state.wrapping_mul(FNV_PRIME_64);
        }
    }

    pub fn write_u64(&mut self, value: u64) {
        for byte in value.to_le_bytes() {
            self.state ^= u64::from(byte);
            self.state = self.state.wrapping_mul(FNV_PRIME_64);
        }
    }

    pub fn write_i64(&mut self, value: i64) {
        self.write_u64(value as u64);
    }

    pub fn write_bool(&mut self, value: bool) {
        self.write_u64(if value { 1 } else { 0 });
    }

    pub fn finish(&self) -> u64 {
        let mut z = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SidechainTapPoint {
    PreFreeze,
    PostFader,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AutomationCurveKind {
    Step,
    Linear,
    Smooth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct AutomationPoint {
    pub sample_pos: u64,
    pub quantized_value_ppm: i64,
    pub curve: AutomationCurveKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutomationLaneSnapshot {
    pub target_slot: Option<usize>,
    pub parameter_id: u64,
    pub points: Vec<AutomationPoint>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipEditSnapshot {
    pub clip_id: u64,
    pub range: SampleRange,
    pub source_media_hash: u64,
    pub gain_millidb: i64,
    pub pitch_cents: i64,
    pub stretch_ratio_ppm: u64,
    pub muted: bool,
    pub reversed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginSlotSnapshot {
    pub slot_index: usize,
    pub plugin_type_hash: u64,
    pub state_blob_hash: u64,
    pub bypassed: bool,
    pub latency_samples: u64,
    pub wet_mix_ppm: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SidechainBinding {
    pub source_track: TrackId,
    pub target_track: TrackId,
    pub target_slot: usize,
    pub tap_point: SidechainTapPoint,
    pub additional_tail_samples: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrackFreezeBoundary {
    pub freeze_through_slot: Option<usize>,
    pub tail_samples: u64,
}

impl TrackFreezeBoundary {
    pub fn includes_slot(&self, slot_index: usize) -> bool {
        match self.freeze_through_slot {
            Some(limit) => slot_index <= limit,
            None => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackNodeSpec {
    pub track_id: TrackId,
    pub clips: Vec<ClipEditSnapshot>,
    pub plugins: Vec<PluginSlotSnapshot>,
    pub automation_lanes: Vec<AutomationLaneSnapshot>,
    pub boundary: TrackFreezeBoundary,
}

impl TrackNodeSpec {
    pub fn active_render_span(&self) -> Option<SampleRange> {
        let mut min_start: Option<u64> = None;
        let mut max_end: Option<u64> = None;
        for clip in &self.clips {
            if clip.muted {
                continue;
            }
            min_start = Some(match min_start {
                Some(current) => current.min(clip.range.start_sample),
                None => clip.range.start_sample,
            });
            max_end = Some(match max_end {
                Some(current) => current.max(clip.range.end_sample),
                None => clip.range.end_sample,
            });
        }
        match (min_start, max_end) {
            (Some(start), Some(end)) if start < end => Some(SampleRange {
                start_sample: start,
                end_sample: end.saturating_add(self.boundary.tail_samples),
            }),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrackFingerprintReport {
    pub track_id: TrackId,
    pub clip_fingerprint: u64,
    pub frozen_plugin_fingerprint: u64,
    pub live_plugin_fingerprint: u64,
    pub frozen_automation_fingerprint: u64,
    pub live_automation_fingerprint: u64,
    pub sidechain_input_fingerprint: u64,
    pub combined_stem_fingerprint: u64,
    pub post_fader_output_fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrackChangeEvent {
    ClipEdited {
        track_id: TrackId,
        affected_range: SampleRange,
    },
    PluginParamChanged {
        track_id: TrackId,
        slot_index: usize,
    },
    AutomationChanged {
        track_id: TrackId,
        target_slot: Option<usize>,
        affected_range: SampleRange,
    },
    FreezeBoundaryChanged {
        track_id: TrackId,
        new_boundary: TrackFreezeBoundary,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackInvalidation {
    pub track_id: TrackId,
    pub stem_invalidated: bool,
    pub requires_full_rebake: bool,
    pub dirty_ranges: Vec<SampleRange>,
    pub propagation_depth: usize,
    pub trigger_sources: BTreeSet<TrackId>,
    pub new_stem_fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidationPlan {
    pub affected_tracks: BTreeMap<TrackId, TrackInvalidation>,
    pub topological_order: Vec<TrackId>,
}

#[derive(Debug, Clone)]
pub struct StemDependencyDag {
    tracks: BTreeMap<TrackId, TrackNodeSpec>,
    incoming_sidechains: BTreeMap<TrackId, Vec<SidechainBinding>>,
    outgoing_sidechains: BTreeMap<TrackId, Vec<SidechainBinding>>,
    topo_order: Vec<TrackId>,
    fingerprints: BTreeMap<TrackId, TrackFingerprintReport>,
}

impl StemDependencyDag {
    pub fn build(
        track_list: Vec<TrackNodeSpec>,
        sidechains: Vec<SidechainBinding>,
    ) -> Result<Self, SpecError> {
        let mut tracks: BTreeMap<TrackId, TrackNodeSpec> = BTreeMap::new();
        for mut track in track_list {
            if tracks.contains_key(&track.track_id) {
                return Err(SpecError::DuplicateTrack {
                    track_id: track.track_id,
                });
            }
            if let Some(limit) = track.boundary.freeze_through_slot
                && limit >= track.plugins.len()
            {
                return Err(SpecError::PluginSlotOutOfBounds {
                    track_id: track.track_id,
                    slot_index: limit,
                    slot_count: track.plugins.len(),
                });
            }
            for clip in &track.clips {
                let _ = SampleRange::new(clip.range.start_sample, clip.range.end_sample)?;
            }
            for lane in &mut track.automation_lanes {
                if let Some(slot) = lane.target_slot
                    && slot >= track.plugins.len()
                {
                    return Err(SpecError::PluginSlotOutOfBounds {
                        track_id: track.track_id,
                        slot_index: slot,
                        slot_count: track.plugins.len(),
                    });
                }
                lane.points.sort();
            }
            track
                .clips
                .sort_by_key(|c| (c.range.start_sample, c.clip_id));
            track.plugins.sort_by_key(|p| p.slot_index);
            tracks.insert(track.track_id, track);
        }

        let mut incoming_sidechains: BTreeMap<TrackId, Vec<SidechainBinding>> = BTreeMap::new();
        let mut outgoing_sidechains: BTreeMap<TrackId, Vec<SidechainBinding>> = BTreeMap::new();
        for &track_id in tracks.keys() {
            incoming_sidechains.insert(track_id, Vec::new());
            outgoing_sidechains.insert(track_id, Vec::new());
        }

        for edge in sidechains {
            if edge.source_track == edge.target_track {
                return Err(SpecError::SelfSidechainNotAllowed {
                    track_id: edge.source_track,
                });
            }
            if !tracks.contains_key(&edge.source_track) {
                return Err(SpecError::TrackNotFound {
                    track_id: edge.source_track,
                });
            }
            let Some(target) = tracks.get(&edge.target_track) else {
                return Err(SpecError::TrackNotFound {
                    track_id: edge.target_track,
                });
            };
            if edge.target_slot >= target.plugins.len() {
                return Err(SpecError::PluginSlotOutOfBounds {
                    track_id: edge.target_track,
                    slot_index: edge.target_slot,
                    slot_count: target.plugins.len(),
                });
            }
            if let Some(list) = incoming_sidechains.get_mut(&edge.target_track) {
                list.push(edge);
            }
            if let Some(list) = outgoing_sidechains.get_mut(&edge.source_track) {
                list.push(edge);
            }
        }

        for list in incoming_sidechains.values_mut() {
            list.sort();
        }
        for list in outgoing_sidechains.values_mut() {
            list.sort();
        }

        let topo_order = compute_topological_order(&tracks, &outgoing_sidechains)?;
        let mut dag = Self {
            tracks,
            incoming_sidechains,
            outgoing_sidechains,
            topo_order,
            fingerprints: BTreeMap::new(),
        };
        dag.recompute_all_fingerprints();
        Ok(dag)
    }

    pub fn topological_order(&self) -> &[TrackId] {
        &self.topo_order
    }

    pub fn track(&self, track_id: TrackId) -> Option<&TrackNodeSpec> {
        self.tracks.get(&track_id)
    }

    pub fn track_mut(&mut self, track_id: TrackId) -> Option<&mut TrackNodeSpec> {
        self.tracks.get_mut(&track_id)
    }

    pub fn fingerprint(&self, track_id: TrackId) -> Option<TrackFingerprintReport> {
        self.fingerprints.get(&track_id).copied()
    }

    pub fn outgoing_edges(&self, track_id: TrackId) -> &[SidechainBinding] {
        match self.outgoing_sidechains.get(&track_id) {
            Some(edges) => edges.as_slice(),
            None => &[],
        }
    }

    pub fn incoming_edges(&self, track_id: TrackId) -> &[SidechainBinding] {
        match self.incoming_sidechains.get(&track_id) {
            Some(edges) => edges.as_slice(),
            None => &[],
        }
    }

    pub fn recompute_all_fingerprints(&mut self) {
        let mut computed: BTreeMap<TrackId, TrackFingerprintReport> = BTreeMap::new();
        for &track_id in &self.topo_order {
            if let Some(track) = self.tracks.get(&track_id) {
                let incoming = match self.incoming_sidechains.get(&track_id) {
                    Some(v) => v.as_slice(),
                    None => &[],
                };
                let report = compute_track_fingerprint(track, incoming, &computed);
                computed.insert(track_id, report);
            }
        }
        self.fingerprints = computed;
    }

    pub fn plan_invalidation(
        &mut self,
        events: &[TrackChangeEvent],
        merge_gap_samples: u64,
    ) -> Result<InvalidationPlan, SpecError> {
        for event in events {
            if let TrackChangeEvent::FreezeBoundaryChanged {
                track_id,
                new_boundary,
            } = event
            {
                let Some(track) = self.tracks.get_mut(track_id) else {
                    return Err(SpecError::TrackNotFound {
                        track_id: *track_id,
                    });
                };
                if let Some(limit) = new_boundary.freeze_through_slot
                    && limit >= track.plugins.len()
                {
                    return Err(SpecError::PluginSlotOutOfBounds {
                        track_id: *track_id,
                        slot_index: limit,
                        slot_count: track.plugins.len(),
                    });
                }
                track.boundary = *new_boundary;
            }
        }

        self.recompute_all_fingerprints();

        let mut pending_ranges: BTreeMap<TrackId, Vec<SampleRange>> = BTreeMap::new();
        let mut full_rebake: BTreeMap<TrackId, bool> = BTreeMap::new();
        let mut stem_dirty: BTreeMap<TrackId, bool> = BTreeMap::new();
        let mut post_fader_dirty: BTreeMap<TrackId, Vec<SampleRange>> = BTreeMap::new();
        let mut depths: BTreeMap<TrackId, usize> = BTreeMap::new();
        let mut sources: BTreeMap<TrackId, BTreeSet<TrackId>> = BTreeMap::new();

        for event in events {
            match *event {
                TrackChangeEvent::ClipEdited {
                    track_id,
                    affected_range,
                } => {
                    let valid_range =
                        SampleRange::new(affected_range.start_sample, affected_range.end_sample)?;
                    let Some(track) = self.tracks.get(&track_id) else {
                        return Err(SpecError::TrackNotFound { track_id });
                    };
                    let extended = valid_range.extend_tail(track.boundary.tail_samples);
                    pending_ranges.entry(track_id).or_default().push(extended);
                    post_fader_dirty.entry(track_id).or_default().push(extended);
                    stem_dirty.insert(track_id, true);
                    depths.entry(track_id).or_insert(0);
                    sources.entry(track_id).or_default().insert(track_id);
                }
                TrackChangeEvent::PluginParamChanged {
                    track_id,
                    slot_index,
                } => {
                    let Some(track) = self.tracks.get(&track_id) else {
                        return Err(SpecError::TrackNotFound { track_id });
                    };
                    if slot_index >= track.plugins.len() {
                        return Err(SpecError::PluginSlotOutOfBounds {
                            track_id,
                            slot_index,
                            slot_count: track.plugins.len(),
                        });
                    }
                    let span = match track.active_render_span() {
                        Some(r) => r,
                        None => SampleRange {
                            start_sample: 0,
                            end_sample: track.boundary.tail_samples.max(1),
                        },
                    };
                    if track.boundary.includes_slot(slot_index) {
                        pending_ranges.entry(track_id).or_default().push(span);
                        full_rebake.insert(track_id, true);
                        stem_dirty.insert(track_id, true);
                    } else {
                        stem_dirty.entry(track_id).or_insert(false);
                    }
                    post_fader_dirty.entry(track_id).or_default().push(span);
                    depths.entry(track_id).or_insert(0);
                    sources.entry(track_id).or_default().insert(track_id);
                }
                TrackChangeEvent::AutomationChanged {
                    track_id,
                    target_slot,
                    affected_range,
                } => {
                    let valid_range =
                        SampleRange::new(affected_range.start_sample, affected_range.end_sample)?;
                    let Some(track) = self.tracks.get(&track_id) else {
                        return Err(SpecError::TrackNotFound { track_id });
                    };
                    if let Some(slot) = target_slot
                        && slot >= track.plugins.len()
                    {
                        return Err(SpecError::PluginSlotOutOfBounds {
                            track_id,
                            slot_index: slot,
                            slot_count: track.plugins.len(),
                        });
                    }
                    let affects_frozen = match target_slot {
                        None => true,
                        Some(slot) => track.boundary.includes_slot(slot),
                    };
                    let extended = valid_range.extend_tail(track.boundary.tail_samples);
                    if affects_frozen {
                        pending_ranges.entry(track_id).or_default().push(extended);
                        stem_dirty.insert(track_id, true);
                    } else {
                        stem_dirty.entry(track_id).or_insert(false);
                    }
                    post_fader_dirty.entry(track_id).or_default().push(extended);
                    depths.entry(track_id).or_insert(0);
                    sources.entry(track_id).or_default().insert(track_id);
                }
                TrackChangeEvent::FreezeBoundaryChanged { track_id, .. } => {
                    let Some(track) = self.tracks.get(&track_id) else {
                        return Err(SpecError::TrackNotFound { track_id });
                    };
                    let span = match track.active_render_span() {
                        Some(r) => r,
                        None => SampleRange {
                            start_sample: 0,
                            end_sample: track.boundary.tail_samples.max(1),
                        },
                    };
                    pending_ranges.entry(track_id).or_default().push(span);
                    post_fader_dirty.entry(track_id).or_default().push(span);
                    full_rebake.insert(track_id, true);
                    stem_dirty.insert(track_id, true);
                    depths.entry(track_id).or_insert(0);
                    sources.entry(track_id).or_default().insert(track_id);
                }
            }
        }

        for &src_id in &self.topo_order {
            let src_stem_dirty = match stem_dirty.get(&src_id) {
                Some(&v) => v,
                None => false,
            };
            let src_stem_ranges = match pending_ranges.get(&src_id) {
                Some(v) => v.clone(),
                None => Vec::new(),
            };
            let src_post_ranges = match post_fader_dirty.get(&src_id) {
                Some(v) => v.clone(),
                None => Vec::new(),
            };
            if !src_stem_dirty && src_post_ranges.is_empty() {
                continue;
            }
            let src_depth = match depths.get(&src_id) {
                Some(&v) => v,
                None => 0,
            };
            let src_origins = match sources.get(&src_id) {
                Some(v) => v.clone(),
                None => BTreeSet::new(),
            };
            let edges = match self.outgoing_sidechains.get(&src_id) {
                Some(v) => v.clone(),
                None => Vec::new(),
            };

            for edge in edges {
                let propagated_ranges = match edge.tap_point {
                    SidechainTapPoint::PreFreeze => {
                        if !src_stem_dirty {
                            continue;
                        }
                        &src_stem_ranges
                    }
                    SidechainTapPoint::PostFader => {
                        if src_post_ranges.is_empty() {
                            continue;
                        }
                        &src_post_ranges
                    }
                };

                let Some(target_track) = self.tracks.get(&edge.target_track) else {
                    continue;
                };
                let target_tail = target_track
                    .boundary
                    .tail_samples
                    .saturating_add(edge.additional_tail_samples);
                let extended_ranges: Vec<SampleRange> = propagated_ranges
                    .iter()
                    .map(|r| r.extend_tail(target_tail))
                    .collect();

                let target_slot_frozen = target_track.boundary.includes_slot(edge.target_slot);
                if target_slot_frozen {
                    pending_ranges
                        .entry(edge.target_track)
                        .or_default()
                        .extend(extended_ranges.iter().copied());
                    stem_dirty.insert(edge.target_track, true);
                } else {
                    stem_dirty.entry(edge.target_track).or_insert(false);
                }
                post_fader_dirty
                    .entry(edge.target_track)
                    .or_default()
                    .extend(extended_ranges);

                let next_depth = src_depth.saturating_add(1);
                let entry_depth = depths.entry(edge.target_track).or_insert(next_depth);
                if next_depth < *entry_depth {
                    *entry_depth = next_depth;
                }
                let target_sources = sources.entry(edge.target_track).or_default();
                for &origin in &src_origins {
                    target_sources.insert(origin);
                }
                target_sources.insert(src_id);
            }
        }

        let mut affected_tracks: BTreeMap<TrackId, TrackInvalidation> = BTreeMap::new();
        for &track_id in &self.topo_order {
            if !stem_dirty.contains_key(&track_id) {
                continue;
            }
            let is_stem_dirty = match stem_dirty.get(&track_id) {
                Some(&v) => v,
                None => false,
            };
            let ranges = match pending_ranges.get(&track_id) {
                Some(r) => coalesce_ranges(r, merge_gap_samples),
                None => Vec::new(),
            };
            let new_stem_fingerprint = match self.fingerprints.get(&track_id) {
                Some(fp) => fp.combined_stem_fingerprint,
                None => 0,
            };
            let requires_full = match full_rebake.get(&track_id) {
                Some(&v) => v,
                None => false,
            };
            let depth_val = match depths.get(&track_id) {
                Some(&v) => v,
                None => 0,
            };
            let trigger_set = match sources.get(&track_id) {
                Some(v) => v.clone(),
                None => BTreeSet::new(),
            };
            affected_tracks.insert(
                track_id,
                TrackInvalidation {
                    track_id,
                    stem_invalidated: is_stem_dirty,
                    requires_full_rebake: requires_full,
                    dirty_ranges: ranges,
                    propagation_depth: depth_val,
                    trigger_sources: trigger_set,
                    new_stem_fingerprint,
                },
            );
        }

        Ok(InvalidationPlan {
            affected_tracks,
            topological_order: self.topo_order.clone(),
        })
    }
}

fn compute_topological_order(
    tracks: &BTreeMap<TrackId, TrackNodeSpec>,
    outgoing: &BTreeMap<TrackId, Vec<SidechainBinding>>,
) -> Result<Vec<TrackId>, SpecError> {
    let mut indegree: BTreeMap<TrackId, usize> = BTreeMap::new();
    for &track_id in tracks.keys() {
        indegree.insert(track_id, 0);
    }
    for edges in outgoing.values() {
        for edge in edges {
            if let Some(count) = indegree.get_mut(&edge.target_track) {
                *count = count.saturating_add(1);
            }
        }
    }

    let mut queue: VecDeque<TrackId> = VecDeque::new();
    for (&track_id, &deg) in &indegree {
        if deg == 0 {
            queue.push_back(track_id);
        }
    }

    let mut order: Vec<TrackId> = Vec::with_capacity(tracks.len());
    while let Some(node) = queue.pop_front() {
        order.push(node);
        if let Some(edges) = outgoing.get(&node) {
            for edge in edges {
                if let Some(deg) = indegree.get_mut(&edge.target_track) {
                    *deg = deg.saturating_sub(1);
                    if *deg == 0 {
                        queue.push_back(edge.target_track);
                    }
                }
            }
        }
    }

    if order.len() != tracks.len() {
        let involved_tracks: Vec<TrackId> = indegree
            .into_iter()
            .filter_map(|(id, deg)| if deg > 0 { Some(id) } else { None })
            .collect();
        return Err(SpecError::SidechainCycleDetected { involved_tracks });
    }
    Ok(order)
}

fn compute_track_fingerprint(
    track: &TrackNodeSpec,
    incoming_edges: &[SidechainBinding],
    upstream_fingerprints: &BTreeMap<TrackId, TrackFingerprintReport>,
) -> TrackFingerprintReport {
    let mut clip_hasher = DeterministicHasher64::new(0x434c_4950_0000_0001);
    clip_hasher.write_u64(track.track_id.0);
    clip_hasher.write_u64(track.clips.len() as u64);
    for clip in &track.clips {
        clip_hasher.write_u64(clip.clip_id);
        clip_hasher.write_u64(clip.range.start_sample);
        clip_hasher.write_u64(clip.range.end_sample);
        clip_hasher.write_u64(clip.source_media_hash);
        clip_hasher.write_i64(clip.gain_millidb);
        clip_hasher.write_i64(clip.pitch_cents);
        clip_hasher.write_u64(clip.stretch_ratio_ppm);
        clip_hasher.write_bool(clip.muted);
        clip_hasher.write_bool(clip.reversed);
    }
    let clip_fingerprint = clip_hasher.finish();

    let mut frozen_plugin_hasher = DeterministicHasher64::new(0x504c_5547_0000_0002);
    let mut live_plugin_hasher = DeterministicHasher64::new(0x504c_5547_0000_0003);
    for plugin in &track.plugins {
        let target_hasher = if track.boundary.includes_slot(plugin.slot_index) {
            &mut frozen_plugin_hasher
        } else {
            &mut live_plugin_hasher
        };
        target_hasher.write_u64(plugin.slot_index as u64);
        target_hasher.write_u64(plugin.plugin_type_hash);
        target_hasher.write_u64(plugin.state_blob_hash);
        target_hasher.write_bool(plugin.bypassed);
        target_hasher.write_u64(plugin.latency_samples);
        target_hasher.write_u64(plugin.wet_mix_ppm);
    }
    let frozen_plugin_fingerprint = frozen_plugin_hasher.finish();
    let live_plugin_fingerprint = live_plugin_hasher.finish();

    let mut frozen_auto_hasher = DeterministicHasher64::new(0x4155_544f_0000_0004);
    let mut live_auto_hasher = DeterministicHasher64::new(0x4155_544f_0000_0005);
    for lane in &track.automation_lanes {
        let is_frozen = match lane.target_slot {
            None => true,
            Some(slot) => track.boundary.includes_slot(slot),
        };
        let target_hasher = if is_frozen {
            &mut frozen_auto_hasher
        } else {
            &mut live_auto_hasher
        };
        match lane.target_slot {
            Some(slot) => {
                target_hasher.write_bool(true);
                target_hasher.write_u64(slot as u64);
            }
            None => {
                target_hasher.write_bool(false);
                target_hasher.write_u64(0);
            }
        }
        target_hasher.write_u64(lane.parameter_id);
        target_hasher.write_u64(lane.points.len() as u64);
        for point in &lane.points {
            target_hasher.write_u64(point.sample_pos);
            target_hasher.write_i64(point.quantized_value_ppm);
            let curve_code = match point.curve {
                AutomationCurveKind::Step => 0,
                AutomationCurveKind::Linear => 1,
                AutomationCurveKind::Smooth => 2,
            };
            target_hasher.write_u64(curve_code);
        }
    }
    let frozen_automation_fingerprint = frozen_auto_hasher.finish();
    let live_automation_fingerprint = live_auto_hasher.finish();

    let mut frozen_sc_hasher = DeterministicHasher64::new(0x5343_484e_0000_0006);
    let mut live_sc_hasher = DeterministicHasher64::new(0x5343_484e_0000_0007);
    for edge in incoming_edges {
        let upstream_fp = match upstream_fingerprints.get(&edge.source_track) {
            Some(report) => match edge.tap_point {
                SidechainTapPoint::PreFreeze => report.combined_stem_fingerprint,
                SidechainTapPoint::PostFader => report.post_fader_output_fingerprint,
            },
            None => 0,
        };
        let target_hasher = if track.boundary.includes_slot(edge.target_slot) {
            &mut frozen_sc_hasher
        } else {
            &mut live_sc_hasher
        };
        target_hasher.write_u64(edge.source_track.0);
        target_hasher.write_u64(edge.target_slot as u64);
        target_hasher.write_u64(match edge.tap_point {
            SidechainTapPoint::PreFreeze => 0,
            SidechainTapPoint::PostFader => 1,
        });
        target_hasher.write_u64(edge.additional_tail_samples);
        target_hasher.write_u64(upstream_fp);
    }
    let sidechain_input_fingerprint = frozen_sc_hasher.finish();
    let live_sidechain_fingerprint = live_sc_hasher.finish();

    let mut stem_hasher = DeterministicHasher64::new(0x5354_454d_0000_0008);
    stem_hasher.write_u64(track.track_id.0);
    match track.boundary.freeze_through_slot {
        Some(limit) => {
            stem_hasher.write_bool(true);
            stem_hasher.write_u64(limit as u64);
        }
        None => {
            stem_hasher.write_bool(false);
            stem_hasher.write_u64(0);
        }
    }
    stem_hasher.write_u64(track.boundary.tail_samples);
    stem_hasher.write_u64(clip_fingerprint);
    stem_hasher.write_u64(frozen_plugin_fingerprint);
    stem_hasher.write_u64(frozen_automation_fingerprint);
    stem_hasher.write_u64(sidechain_input_fingerprint);
    let combined_stem_fingerprint = stem_hasher.finish();

    let mut post_fader_hasher = DeterministicHasher64::new(0x504f_5354_0000_0009);
    post_fader_hasher.write_u64(combined_stem_fingerprint);
    post_fader_hasher.write_u64(live_plugin_fingerprint);
    post_fader_hasher.write_u64(live_automation_fingerprint);
    post_fader_hasher.write_u64(live_sidechain_fingerprint);
    let post_fader_output_fingerprint = post_fader_hasher.finish();

    TrackFingerprintReport {
        track_id: track.track_id,
        clip_fingerprint,
        frozen_plugin_fingerprint,
        live_plugin_fingerprint,
        frozen_automation_fingerprint,
        live_automation_fingerprint,
        sidechain_input_fingerprint,
        combined_stem_fingerprint,
        post_fader_output_fingerprint,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CachePriority {
    SpeculativePrewarm = 0,
    UndoHistory = 1,
    ActiveFrozen = 2,
    PlaybackPinned = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StemCacheQuotaConfig {
    pub max_bytes: u64,
    pub high_watermark_bytes: u64,
    pub target_bytes: u64,
    pub max_versions_per_track: usize,
}

impl StemCacheQuotaConfig {
    pub fn validate(&self) -> Result<(), SpecError> {
        if self.max_bytes == 0
            || self.target_bytes == 0
            || self.target_bytes > self.high_watermark_bytes
            || self.high_watermark_bytes > self.max_bytes
            || self.max_versions_per_track == 0
        {
            return Err(SpecError::InvalidQuotaConfig {
                max_bytes: self.max_bytes,
                high_watermark_bytes: self.high_watermark_bytes,
                target_bytes: self.target_bytes,
                max_versions_per_track: self.max_versions_per_track,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StemCacheEntry {
    pub key: StemCacheKey,
    pub track_id: TrackId,
    pub version: CacheVersion,
    pub fingerprint: u64,
    pub covered_range: SampleRange,
    pub size_bytes: u64,
    pub ref_count: u32,
    pub last_access_tick: u64,
    pub priority: CachePriority,
    pub stale: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvictionReport {
    pub evicted_keys: Vec<StemCacheKey>,
    pub reclaimed_bytes: u64,
    pub remaining_bytes: u64,
    pub pinned_bytes: u64,
    pub budget_satisfied: bool,
}

#[derive(Debug, Clone)]
pub struct StemCacheManager {
    config: StemCacheQuotaConfig,
    logical_clock: u64,
    next_version_by_track: BTreeMap<TrackId, u64>,
    entries: BTreeMap<StemCacheKey, StemCacheEntry>,
    track_index: BTreeMap<TrackId, BTreeSet<StemCacheKey>>,
    used_bytes: u64,
}

impl StemCacheManager {
    pub fn new(config: StemCacheQuotaConfig) -> Result<Self, SpecError> {
        config.validate()?;
        Ok(Self {
            config,
            logical_clock: 0,
            next_version_by_track: BTreeMap::new(),
            entries: BTreeMap::new(),
            track_index: BTreeMap::new(),
            used_bytes: 0,
        })
    }

    pub fn config(&self) -> StemCacheQuotaConfig {
        self.config
    }

    pub fn used_bytes(&self) -> u64 {
        self.used_bytes
    }

    pub fn logical_clock(&self) -> u64 {
        self.logical_clock
    }

    pub fn entry(&self, key: StemCacheKey) -> Option<&StemCacheEntry> {
        self.entries.get(&key)
    }

    pub fn entries_for_track(&self, track_id: TrackId) -> Vec<&StemCacheEntry> {
        let Some(keys) = self.track_index.get(&track_id) else {
            return Vec::new();
        };
        keys.iter()
            .filter_map(|key| self.entries.get(key))
            .collect()
    }

    pub fn pinned_bytes(&self) -> u64 {
        self.entries
            .values()
            .filter(|e| e.ref_count > 0)
            .map(|e| e.size_bytes)
            .fold(0u64, u64::saturating_add)
    }

    pub fn insert_entry(
        &mut self,
        key: StemCacheKey,
        track_id: TrackId,
        fingerprint: u64,
        covered_range: SampleRange,
        size_bytes: u64,
        priority: CachePriority,
        initial_pin: bool,
    ) -> Result<EvictionReport, SpecError> {
        let valid_range = SampleRange::new(covered_range.start_sample, covered_range.end_sample)?;
        self.logical_clock = self.logical_clock.saturating_add(1);
        let tick = self.logical_clock;

        if let Some(existing) = self.entries.get_mut(&key) {
            if existing.track_id != track_id {
                return Err(SpecError::CacheTrackMismatch {
                    key,
                    target_track: track_id,
                    actual_track: existing.track_id,
                });
            }
            self.used_bytes = self
                .used_bytes
                .saturating_sub(existing.size_bytes)
                .saturating_add(size_bytes);
            existing.fingerprint = fingerprint;
            existing.covered_range = valid_range;
            existing.size_bytes = size_bytes;
            existing.priority = priority;
            existing.last_access_tick = tick;
            existing.stale = false;
            if initial_pin {
                existing.ref_count = existing.ref_count.saturating_add(1);
            }
        } else {
            let projected_pinned =
                self.pinned_bytes()
                    .saturating_add(if initial_pin { size_bytes } else { 0 });
            if projected_pinned > self.config.max_bytes {
                return Err(SpecError::QuotaExhaustedByPinnedEntries {
                    requested_bytes: size_bytes,
                    pinned_bytes: self.pinned_bytes(),
                    max_bytes: self.config.max_bytes,
                });
            }
            if size_bytes > self.config.max_bytes {
                return Err(SpecError::QuotaExhaustedByPinnedEntries {
                    requested_bytes: size_bytes,
                    pinned_bytes: self.pinned_bytes(),
                    max_bytes: self.config.max_bytes,
                });
            }

            let next_ver = self.next_version_by_track.entry(track_id).or_insert(0);
            *next_ver = next_ver.saturating_add(1);
            let version = CacheVersion(*next_ver);

            let entry = StemCacheEntry {
                key,
                track_id,
                version,
                fingerprint,
                covered_range: valid_range,
                size_bytes,
                ref_count: if initial_pin { 1 } else { 0 },
                last_access_tick: tick,
                priority,
                stale: false,
            };
            self.entries.insert(key, entry);
            self.track_index.entry(track_id).or_default().insert(key);
            self.used_bytes = self.used_bytes.saturating_add(size_bytes);
        }

        self.mark_excess_track_versions_stale(track_id);

        if self.used_bytes > self.config.high_watermark_bytes {
            let report = self.evict_to_budget(self.config.target_bytes);
            if self.used_bytes > self.config.max_bytes {
                return Err(SpecError::QuotaExhaustedByPinnedEntries {
                    requested_bytes: size_bytes,
                    pinned_bytes: self.pinned_bytes(),
                    max_bytes: self.config.max_bytes,
                });
            }
            Ok(report)
        } else {
            Ok(EvictionReport {
                evicted_keys: Vec::new(),
                reclaimed_bytes: 0,
                remaining_bytes: self.used_bytes,
                pinned_bytes: self.pinned_bytes(),
                budget_satisfied: true,
            })
        }
    }

    pub fn touch(&mut self, key: StemCacheKey) -> Result<(), SpecError> {
        self.logical_clock = self.logical_clock.saturating_add(1);
        let tick = self.logical_clock;
        let Some(entry) = self.entries.get_mut(&key) else {
            return Err(SpecError::CacheEntryNotFound { key });
        };
        entry.last_access_tick = tick;
        Ok(())
    }

    pub fn acquire_ref(&mut self, key: StemCacheKey) -> Result<u32, SpecError> {
        self.logical_clock = self.logical_clock.saturating_add(1);
        let tick = self.logical_clock;
        let Some(entry) = self.entries.get_mut(&key) else {
            return Err(SpecError::CacheEntryNotFound { key });
        };
        entry.ref_count = entry.ref_count.saturating_add(1);
        entry.last_access_tick = tick;
        Ok(entry.ref_count)
    }

    pub fn release_ref(&mut self, key: StemCacheKey) -> Result<u32, SpecError> {
        let Some(entry) = self.entries.get_mut(&key) else {
            return Err(SpecError::CacheEntryNotFound { key });
        };
        if entry.ref_count == 0 {
            return Err(SpecError::RefCountUnderflow { key });
        }
        entry.ref_count -= 1;
        Ok(entry.ref_count)
    }

    pub fn mark_stale_for_invalidation(&mut self, plan: &InvalidationPlan) -> Vec<StemCacheKey> {
        let mut marked: Vec<StemCacheKey> = Vec::new();
        for (&track_id, inv) in &plan.affected_tracks {
            if !inv.stem_invalidated {
                continue;
            }
            let Some(keys) = self.track_index.get(&track_id) else {
                continue;
            };
            for &key in keys {
                if let Some(entry) = self.entries.get_mut(&key) {
                    let overlaps_dirty = inv.requires_full_rebake
                        || inv
                            .dirty_ranges
                            .iter()
                            .any(|dirty| entry.covered_range.overlaps(dirty));
                    if overlaps_dirty && entry.fingerprint != inv.new_stem_fingerprint {
                        entry.stale = true;
                        marked.push(key);
                    }
                }
            }
        }
        marked.sort();
        marked
    }

    pub fn evict_to_budget(&mut self, target_bytes: u64) -> EvictionReport {
        let mut candidates: Vec<(u8, CachePriority, u64, StemCacheKey)> = self
            .entries
            .values()
            .filter(|e| e.ref_count == 0)
            .map(|e| {
                let stale_rank = if e.stale { 0 } else { 1 };
                (stale_rank, e.priority, e.last_access_tick, e.key)
            })
            .collect();
        candidates.sort();

        let mut evicted_keys: Vec<StemCacheKey> = Vec::new();
        let mut reclaimed_bytes: u64 = 0;

        for (_, _, _, key) in candidates {
            if self.used_bytes <= target_bytes {
                break;
            }
            if let Some(removed) = self.entries.remove(&key) {
                self.used_bytes = self.used_bytes.saturating_sub(removed.size_bytes);
                reclaimed_bytes = reclaimed_bytes.saturating_add(removed.size_bytes);
                if let Some(set) = self.track_index.get_mut(&removed.track_id) {
                    set.remove(&key);
                }
                evicted_keys.push(key);
            }
        }

        EvictionReport {
            evicted_keys,
            reclaimed_bytes,
            remaining_bytes: self.used_bytes,
            pinned_bytes: self.pinned_bytes(),
            budget_satisfied: self.used_bytes <= target_bytes,
        }
    }

    fn mark_excess_track_versions_stale(&mut self, track_id: TrackId) {
        let Some(keys) = self.track_index.get(&track_id) else {
            return;
        };
        let mut versions: Vec<(CacheVersion, StemCacheKey)> = keys
            .iter()
            .filter_map(|key| self.entries.get(key).map(|e| (e.version, *key)))
            .collect();
        versions.sort();
        let keep = self.config.max_versions_per_track;
        if versions.len() <= keep {
            return;
        }
        let excess_count = versions.len() - keep;
        for (_, key) in versions.into_iter().take(excess_count) {
            if let Some(entry) = self.entries.get_mut(&key) {
                entry.stale = true;
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackFreezeState {
    Unfrozen,
    Freezing {
        target_fingerprint: u64,
        started_tick: u64,
    },
    Frozen {
        active_cache_key: StemCacheKey,
        active_fingerprint: u64,
        boundary: TrackFreezeBoundary,
    },
    Unfreezing {
        previous_cache_key: StemCacheKey,
        started_tick: u64,
    },
}

impl TrackFreezeState {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Unfrozen => "未冻结",
            Self::Freezing { .. } => "冻结渲染中",
            Self::Frozen { .. } => "已冻结",
            Self::Unfreezing { .. } => "解冻恢复中",
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct FreezeStateLedger {
    states: BTreeMap<TrackId, TrackFreezeState>,
}

impl FreezeStateLedger {
    pub fn new() -> Self {
        Self {
            states: BTreeMap::new(),
        }
    }

    pub fn state_of(&self, track_id: TrackId) -> TrackFreezeState {
        match self.states.get(&track_id) {
            Some(&s) => s,
            None => TrackFreezeState::Unfrozen,
        }
    }

    pub fn set_state_for_audit(&mut self, track_id: TrackId, state: TrackFreezeState) {
        self.states.insert(track_id, state);
    }

    pub fn begin_freeze(
        &mut self,
        track_id: TrackId,
        dag: &StemDependencyDag,
        current_tick: u64,
    ) -> Result<(), SpecError> {
        let Some(fp) = dag.fingerprint(track_id) else {
            return Err(SpecError::TrackNotFound { track_id });
        };
        let current = self.state_of(track_id);
        match current {
            TrackFreezeState::Unfrozen | TrackFreezeState::Frozen { .. } => {
                self.states.insert(
                    track_id,
                    TrackFreezeState::Freezing {
                        target_fingerprint: fp.combined_stem_fingerprint,
                        started_tick: current_tick,
                    },
                );
                Ok(())
            }
            _ => Err(SpecError::InvalidFreezeStateTransition {
                track_id,
                current_state: current.label(),
                action: "开始冻结",
            }),
        }
    }

    pub fn commit_freeze(
        &mut self,
        track_id: TrackId,
        cache_key: StemCacheKey,
        dag: &StemDependencyDag,
        cache: &mut StemCacheManager,
    ) -> Result<(), SpecError> {
        let current = self.state_of(track_id);
        let TrackFreezeState::Freezing {
            target_fingerprint, ..
        } = current
        else {
            return Err(SpecError::InvalidFreezeStateTransition {
                track_id,
                current_state: current.label(),
                action: "提交冻结结果",
            });
        };
        let Some(track) = dag.track(track_id) else {
            return Err(SpecError::TrackNotFound { track_id });
        };
        let Some(entry) = cache.entry(cache_key) else {
            return Err(SpecError::CacheEntryNotFound { key: cache_key });
        };
        if entry.track_id != track_id {
            return Err(SpecError::CacheTrackMismatch {
                key: cache_key,
                target_track: track_id,
                actual_track: entry.track_id,
            });
        }
        if entry.ref_count == 0 {
            cache.acquire_ref(cache_key)?;
        }
        self.states.insert(
            track_id,
            TrackFreezeState::Frozen {
                active_cache_key: cache_key,
                active_fingerprint: target_fingerprint,
                boundary: track.boundary,
            },
        );
        Ok(())
    }

    pub fn unfreeze_track(
        &mut self,
        track_id: TrackId,
        cache: &mut StemCacheManager,
    ) -> Result<StemCacheKey, SpecError> {
        let current = self.state_of(track_id);
        let TrackFreezeState::Frozen {
            active_cache_key, ..
        } = current
        else {
            return Err(SpecError::InvalidFreezeStateTransition {
                track_id,
                current_state: current.label(),
                action: "解冻音轨",
            });
        };
        let _ = cache.release_ref(active_cache_key)?;
        self.states.insert(track_id, TrackFreezeState::Unfrozen);
        Ok(active_cache_key)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditSeverity {
    Warning,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditFindingKind {
    MissingCacheEntry,
    FingerprintMismatch,
    ZeroRefCountOnActiveFrozen,
    StaleCacheStillActive,
    SidechainUpstreamOutOfSync,
    OrphanedInFlightState,
    DiskQuotaExceeded,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditFinding {
    pub track_id: Option<TrackId>,
    pub severity: AuditSeverity,
    pub kind: AuditFindingKind,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreezeAuditReport {
    pub findings: Vec<AuditFinding>,
}

impl FreezeAuditReport {
    pub fn is_consistent(&self) -> bool {
        !self
            .findings
            .iter()
            .any(|f| f.severity == AuditSeverity::Error)
    }

    pub fn has_finding(&self, kind: AuditFindingKind) -> bool {
        self.findings.iter().any(|f| f.kind == kind)
    }
}

pub fn audit_freeze_consistency(
    dag: &StemDependencyDag,
    cache: &StemCacheManager,
    ledger: &FreezeStateLedger,
    current_tick: u64,
    in_flight_timeout_ticks: u64,
) -> FreezeAuditReport {
    let mut findings: Vec<AuditFinding> = Vec::new();

    if cache.used_bytes() > cache.config().max_bytes {
        findings.push(AuditFinding {
            track_id: None,
            severity: AuditSeverity::Error,
            kind: AuditFindingKind::DiskQuotaExceeded,
            message: format!(
                "分轨缓存总占用 {} 字节已超过磁盘配额上限 {} 字节",
                cache.used_bytes(),
                cache.config().max_bytes
            ),
        });
    }

    for &track_id in dag.topological_order() {
        let state = ledger.state_of(track_id);
        let current_fp = match dag.fingerprint(track_id) {
            Some(r) => r.combined_stem_fingerprint,
            None => 0,
        };

        match state {
            TrackFreezeState::Unfrozen => {}
            TrackFreezeState::Freezing { started_tick, .. }
            | TrackFreezeState::Unfreezing { started_tick, .. } => {
                if current_tick.saturating_sub(started_tick) > in_flight_timeout_ticks {
                    findings.push(AuditFinding {
                        track_id: Some(track_id),
                        severity: AuditSeverity::Error,
                        kind: AuditFindingKind::OrphanedInFlightState,
                        message: format!(
                            "音轨 {} 处于「{}」过渡状态已超时（起始时钟 {}，当前时钟 {}）",
                            track_id.0,
                            state.label(),
                            started_tick,
                            current_tick
                        ),
                    });
                }
            }
            TrackFreezeState::Frozen {
                active_cache_key,
                active_fingerprint,
                ..
            } => {
                if active_fingerprint != current_fp {
                    findings.push(AuditFinding {
                        track_id: Some(track_id),
                        severity: AuditSeverity::Error,
                        kind: AuditFindingKind::FingerprintMismatch,
                        message: format!(
                            "音轨 {} 已冻结指纹 {} 与当前依赖图指纹 {} 不一致",
                            track_id.0, active_fingerprint, current_fp
                        ),
                    });
                }

                match cache.entry(active_cache_key) {
                    None => {
                        findings.push(AuditFinding {
                            track_id: Some(track_id),
                            severity: AuditSeverity::Error,
                            kind: AuditFindingKind::MissingCacheEntry,
                            message: format!(
                                "音轨 {} 引用的活跃分轨缓存项 {} 在缓存管理器中缺失",
                                track_id.0, active_cache_key.0
                            ),
                        });
                    }
                    Some(entry) => {
                        if entry.ref_count == 0 {
                            findings.push(AuditFinding {
                                track_id: Some(track_id),
                                severity: AuditSeverity::Error,
                                kind: AuditFindingKind::ZeroRefCountOnActiveFrozen,
                                message: format!(
                                    "音轨 {} 活跃分轨缓存项 {} 的引用计数为零，存在被误回收风险",
                                    track_id.0, active_cache_key.0
                                ),
                            });
                        }
                        if entry.stale {
                            findings.push(AuditFinding {
                                track_id: Some(track_id),
                                severity: AuditSeverity::Warning,
                                kind: AuditFindingKind::StaleCacheStillActive,
                                message: format!(
                                    "音轨 {} 仍在播放已标记失效的分轨缓存项 {}",
                                    track_id.0, active_cache_key.0
                                ),
                            });
                        }
                        if entry.fingerprint != current_fp {
                            let has_frozen_sidechain =
                                dag.incoming_edges(track_id).iter().any(|edge| {
                                    match dag.track(track_id) {
                                        Some(t) => t.boundary.includes_slot(edge.target_slot),
                                        None => false,
                                    }
                                });
                            if has_frozen_sidechain {
                                findings.push(AuditFinding {
                                    track_id: Some(track_id),
                                    severity: AuditSeverity::Error,
                                    kind: AuditFindingKind::SidechainUpstreamOutOfSync,
                                    message: format!(
                                        "音轨 {} 存在上游侧链输入变更，当前分轨缓存项 {} 未同步重烘培",
                                        track_id.0, active_cache_key.0
                                    ),
                                });
                            }
                        }
                    }
                }
            }
        }
    }

    FreezeAuditReport { findings }
}

#[cfg(test)]
mod tests;
