use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
const FULL_RATIO_BPS: u32 = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CacheEntryId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FingerprintHash(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TimeRange {
    pub start_sample: u64,
    pub end_sample: u64,
}

impl TimeRange {
    pub fn new(start_sample: u64, end_sample: u64) -> Result<Self, FreezeSpecError> {
        if start_sample >= end_sample {
            return Err(FreezeSpecError::InvalidTimeRange {
                start_sample,
                end_sample,
            });
        }
        Ok(Self {
            start_sample,
            end_sample,
        })
    }

    pub fn len_samples(&self) -> u64 {
        self.end_sample.saturating_sub(self.start_sample)
    }

    pub fn clamp_to(&self, limit_end: u64) -> Option<Self> {
        if self.start_sample >= limit_end {
            return None;
        }
        let end = self.end_sample.min(limit_end);
        if self.start_sample >= end {
            return None;
        }
        Some(Self {
            start_sample: self.start_sample,
            end_sample: end,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FreezeSpecError {
    InvalidTimeRange {
        start_sample: u64,
        end_sample: u64,
    },
    InvalidFreezePoint {
        requested: usize,
        slot_count: usize,
    },
    InvalidSampleRate(u32),
    InvalidWatermark {
        low_bps: u32,
        high_bps: u32,
    },
    EmptyTrackDuration,
    InsufficientEvictableSpace {
        required_reclaim_bytes: u64,
        reclaimable_bytes: u64,
    },
    CacheEntryNotFound(CacheEntryId),
}

impl fmt::Display for FreezeSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTimeRange {
                start_sample,
                end_sample,
            } => write!(
                f,
                "无效时间区间：起始采样点 {} 必须小于结束采样点 {}",
                start_sample, end_sample
            ),
            Self::InvalidFreezePoint {
                requested,
                slot_count,
            } => write!(
                f,
                "冻结截断点越界：请求槽位索引 {} 超出效果链总槽位数 {}",
                requested, slot_count
            ),
            Self::InvalidSampleRate(rate) => {
                write!(f, "无效采样率：{}，采样率必须大于 0", rate)
            }
            Self::InvalidWatermark { low_bps, high_bps } => write!(
                f,
                "缓存水位配置无效：低水位 {} bps 不能大于高水位 {} bps 或超过 10000 bps",
                low_bps, high_bps
            ),
            Self::EmptyTrackDuration => {
                write!(f, "音轨渲染总时长不能为 0 采样点")
            }
            Self::InsufficientEvictableSpace {
                required_reclaim_bytes,
                reclaimable_bytes,
            } => write!(
                f,
                "可淘汰缓存空间不足：需释放 {} 字节，但当前仅可安全释放 {} 字节",
                required_reclaim_bytes, reclaimable_bytes
            ),
            Self::CacheEntryNotFound(id) => {
                write!(f, "未找到编号为 {} 的冻结缓存条目", id.0)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginSlotSpec {
    pub slot_index: usize,
    pub plugin_uid: String,
    pub plugin_version: String,
    pub bypassed: bool,
    pub latency_samples: u64,
    pub tail_samples: u64,
    pub preroll_samples: u64,
    pub preset_hash: FingerprintHash,
    pub parameters: BTreeMap<String, i64>,
    pub sidechain_source: Option<TrackId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipDigest {
    pub clip_id: u64,
    pub range: TimeRange,
    pub content_hash: FingerprintHash,
    pub is_midi: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutomationLaneDigest {
    pub lane_id: u64,
    pub target_slot: usize,
    pub parameter_name: String,
    pub content_hash: FingerprintHash,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FreezePoint {
    AfterSlotCount(usize),
    PreFader,
}

impl FreezePoint {
    pub fn resolve_index(&self, slot_count: usize) -> Result<usize, FreezeSpecError> {
        match *self {
            Self::AfterSlotCount(idx) => {
                if idx > slot_count {
                    return Err(FreezeSpecError::InvalidFreezePoint {
                        requested: idx,
                        slot_count,
                    });
                }
                Ok(idx)
            }
            Self::PreFader => Ok(slot_count),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackRenderGraph {
    pub track_id: TrackId,
    pub sample_rate: u32,
    pub channel_count: u16,
    pub bit_depth: u16,
    pub tempo_map_hash: FingerprintHash,
    pub track_duration_samples: u64,
    pub clips: Vec<ClipDigest>,
    pub slots: Vec<PluginSlotSpec>,
    pub automation_lanes: Vec<AutomationLaneDigest>,
    pub sidechain_fingerprints: BTreeMap<TrackId, FingerprintHash>,
    pub post_fader_gain_millidb: i32,
    pub post_fader_pan_milli: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreezeFingerprintBundle {
    pub track_id: TrackId,
    pub freeze_index: usize,
    pub upstream_graph_hash: FingerprintHash,
    pub downstream_graph_hash: FingerprintHash,
    pub clips_hash: FingerprintHash,
    pub pre_freeze_slots_hash: FingerprintHash,
    pub pre_freeze_automation_hash: FingerprintHash,
    pub sidechain_hashes: BTreeMap<TrackId, FingerprintHash>,
    pub slot_hashes: BTreeMap<usize, FingerprintHash>,
}

struct CanonicalHasher {
    state: u64,
}

impl CanonicalHasher {
    fn new() -> Self {
        Self {
            state: FNV_OFFSET_BASIS,
        }
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.state ^= u64::from(byte);
            self.state = self.state.wrapping_mul(FNV_PRIME);
        }
    }

    fn write_u64(&mut self, val: u64) {
        self.write_bytes(&val.to_le_bytes());
    }

    fn write_i64(&mut self, val: i64) {
        self.write_bytes(&val.to_le_bytes());
    }

    fn write_u32(&mut self, val: u32) {
        self.write_bytes(&val.to_le_bytes());
    }

    fn write_i32(&mut self, val: i32) {
        self.write_bytes(&val.to_le_bytes());
    }

    fn write_u16(&mut self, val: u16) {
        self.write_bytes(&val.to_le_bytes());
    }

    fn write_bool(&mut self, val: bool) {
        self.write_bytes(&[u8::from(val)]);
    }

    fn write_str(&mut self, text: &str) {
        let bytes = text.as_bytes();
        self.write_u64(bytes.len() as u64);
        self.write_bytes(bytes);
    }

    fn finish(self) -> FingerprintHash {
        FingerprintHash(self.state)
    }
}

fn hash_plugin_slot(slot: &PluginSlotSpec) -> FingerprintHash {
    let mut h = CanonicalHasher::new();
    h.write_u64(slot.slot_index as u64);
    h.write_str(&slot.plugin_uid);
    h.write_str(&slot.plugin_version);
    h.write_bool(slot.bypassed);
    h.write_u64(slot.latency_samples);
    h.write_u64(slot.tail_samples);
    h.write_u64(slot.preroll_samples);
    h.write_u64(slot.preset_hash.0);
    h.write_u64(slot.parameters.len() as u64);
    for (k, v) in &slot.parameters {
        h.write_str(k);
        h.write_i64(*v);
    }
    match slot.sidechain_source {
        Some(tid) => {
            h.write_bool(true);
            h.write_u64(tid.0);
        }
        None => {
            h.write_bool(false);
        }
    }
    h.finish()
}

pub fn compute_freeze_fingerprints(
    graph: &TrackRenderGraph,
    freeze_point: FreezePoint,
) -> Result<FreezeFingerprintBundle, FreezeSpecError> {
    if graph.sample_rate == 0 {
        return Err(FreezeSpecError::InvalidSampleRate(graph.sample_rate));
    }
    if graph.track_duration_samples == 0 {
        return Err(FreezeSpecError::EmptyTrackDuration);
    }

    let freeze_index = freeze_point.resolve_index(graph.slots.len())?;

    let mut sorted_clips = graph.clips.clone();
    sorted_clips.sort_by_key(|c| (c.range.start_sample, c.range.end_sample, c.clip_id));

    let mut clips_h = CanonicalHasher::new();
    clips_h.write_u64(sorted_clips.len() as u64);
    for clip in &sorted_clips {
        clips_h.write_u64(clip.clip_id);
        clips_h.write_u64(clip.range.start_sample);
        clips_h.write_u64(clip.range.end_sample);
        clips_h.write_u64(clip.content_hash.0);
        clips_h.write_bool(clip.is_midi);
    }
    let clips_hash = clips_h.finish();

    let mut slot_hashes = BTreeMap::new();
    let mut pre_slots_h = CanonicalHasher::new();
    let mut post_slots_h = CanonicalHasher::new();
    let mut active_sidechain_tracks = BTreeSet::new();

    for (idx, slot) in graph.slots.iter().enumerate() {
        let sh = hash_plugin_slot(slot);
        slot_hashes.insert(idx, sh);
        if idx < freeze_index {
            pre_slots_h.write_u64(idx as u64);
            pre_slots_h.write_u64(sh.0);
            if !slot.bypassed {
                if let Some(sc_track) = slot.sidechain_source {
                    active_sidechain_tracks.insert(sc_track);
                }
            }
        } else {
            post_slots_h.write_u64(idx as u64);
            post_slots_h.write_u64(sh.0);
        }
    }
    let pre_freeze_slots_hash = pre_slots_h.finish();

    let mut pre_lanes: Vec<&AutomationLaneDigest> = Vec::new();
    let mut post_lanes: Vec<&AutomationLaneDigest> = Vec::new();
    for lane in &graph.automation_lanes {
        if lane.target_slot < freeze_index {
            pre_lanes.push(lane);
        } else {
            post_lanes.push(lane);
        }
    }
    pre_lanes.sort_by_key(|l| (l.target_slot, l.lane_id));
    post_lanes.sort_by_key(|l| (l.target_slot, l.lane_id));

    let mut pre_auto_h = CanonicalHasher::new();
    pre_auto_h.write_u64(pre_lanes.len() as u64);
    for lane in &pre_lanes {
        pre_auto_h.write_u64(lane.lane_id);
        pre_auto_h.write_u64(lane.target_slot as u64);
        pre_auto_h.write_str(&lane.parameter_name);
        pre_auto_h.write_u64(lane.content_hash.0);
    }
    let pre_freeze_automation_hash = pre_auto_h.finish();

    let mut sidechain_hashes = BTreeMap::new();
    let mut sc_h = CanonicalHasher::new();
    for sc_track in &active_sidechain_tracks {
        let fp = match graph.sidechain_fingerprints.get(sc_track) {
            Some(v) => *v,
            None => FingerprintHash(0),
        };
        sidechain_hashes.insert(*sc_track, fp);
        sc_h.write_u64(sc_track.0);
        sc_h.write_u64(fp.0);
    }
    let sc_combined = sc_h.finish();

    let mut upstream_h = CanonicalHasher::new();
    upstream_h.write_u64(graph.track_id.0);
    upstream_h.write_u32(graph.sample_rate);
    upstream_h.write_u16(graph.channel_count);
    upstream_h.write_u16(graph.bit_depth);
    upstream_h.write_u64(graph.tempo_map_hash.0);
    upstream_h.write_u64(graph.track_duration_samples);
    upstream_h.write_u64(freeze_index as u64);
    upstream_h.write_u64(clips_hash.0);
    upstream_h.write_u64(pre_freeze_slots_hash.0);
    upstream_h.write_u64(pre_freeze_automation_hash.0);
    upstream_h.write_u64(sc_combined.0);
    let upstream_graph_hash = upstream_h.finish();

    let mut downstream_h = CanonicalHasher::new();
    downstream_h.write_u64(post_slots_h.finish().0);
    downstream_h.write_u64(post_lanes.len() as u64);
    for lane in &post_lanes {
        downstream_h.write_u64(lane.lane_id);
        downstream_h.write_u64(lane.target_slot as u64);
        downstream_h.write_str(&lane.parameter_name);
        downstream_h.write_u64(lane.content_hash.0);
    }
    downstream_h.write_i32(graph.post_fader_gain_millidb);
    downstream_h.write_i32(graph.post_fader_pan_milli);
    let downstream_graph_hash = downstream_h.finish();

    Ok(FreezeFingerprintBundle {
        track_id: graph.track_id,
        freeze_index,
        upstream_graph_hash,
        downstream_graph_hash,
        clips_hash,
        pre_freeze_slots_hash,
        pre_freeze_automation_hash,
        sidechain_hashes,
        slot_hashes,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum InvalidationReason {
    FreezePointMoved,
    GlobalAudioFormatOrTempoChanged,
    PreFreezePluginChainChanged,
    MidiClipChanged,
    AudioClipChanged,
    PreFreezeAutomationChanged,
    PreFreezeSidechainChanged,
    MissingCachedFingerprint,
}

impl fmt::Display for InvalidationReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::FreezePointMoved => "冻结截断点位置已变更",
            Self::GlobalAudioFormatOrTempoChanged => "全局音频格式或速度映射已变更",
            Self::PreFreezePluginChainChanged => "冻结截断点前效果器链参数或顺序已变更",
            Self::MidiClipChanged => "音轨 MIDI 片段已发生局部变更",
            Self::AudioClipChanged => "音轨音频片段已发生局部变更",
            Self::PreFreezeAutomationChanged => "冻结截断点前自动化包络已发生局部变更",
            Self::PreFreezeSidechainChanged => "冻结截断点前侧链输入源已发生局部变更",
            Self::MissingCachedFingerprint => "缺少历史冻结指纹快照",
        };
        write!(f, "{}", label)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputChangeEvent {
    MidiClipModified {
        affected_range: TimeRange,
        note_release_tail_samples: u64,
    },
    AudioClipModified {
        affected_range: TimeRange,
    },
    AutomationLaneModified {
        target_slot: usize,
        affected_range: TimeRange,
    },
    SidechainInputModified {
        source_track: TrackId,
        target_slot: usize,
        affected_range: TimeRange,
    },
    PreFreezePluginModified {
        slot_index: usize,
    },
    PostFreezePluginModified {
        slot_index: usize,
    },
    GlobalFormatOrTempoModified,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InvalidationDecision {
    CacheValid {
        diagnostic_zh: String,
    },
    DownstreamOnlyChanged {
        diagnostic_zh: String,
    },
    PartialRerenderRequired {
        dirty_ranges: Vec<TimeRange>,
        reasons: BTreeSet<InvalidationReason>,
        diagnostic_zh: String,
    },
    FullRebuildRequired {
        reasons: BTreeSet<InvalidationReason>,
        diagnostic_zh: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DirtyRangePolicy {
    pub max_tail_cap_samples: u64,
    pub extra_safety_preroll_samples: u64,
}

fn compute_chain_tail_and_preroll(
    slots: &[PluginSlotSpec],
    from_slot: usize,
    freeze_index: usize,
) -> (u64, u64) {
    let mut total_tail: u64 = 0;
    let mut max_preroll: u64 = 0;
    let upper = freeze_index.min(slots.len());
    for slot in slots.iter().take(upper).skip(from_slot) {
        if !slot.bypassed {
            total_tail = total_tail.saturating_add(slot.tail_samples);
            if slot.preroll_samples > max_preroll {
                max_preroll = slot.preroll_samples;
            }
        }
    }
    (total_tail, max_preroll)
}

pub fn evaluate_invalidation(
    cached: Option<&FreezeFingerprintBundle>,
    current: &FreezeFingerprintBundle,
    graph: &TrackRenderGraph,
    events: &[InputChangeEvent],
    policy: DirtyRangePolicy,
) -> InvalidationDecision {
    let prev = match cached {
        Some(bundle) => bundle,
        None => {
            let mut reasons = BTreeSet::new();
            reasons.insert(InvalidationReason::MissingCachedFingerprint);
            return InvalidationDecision::FullRebuildRequired {
                reasons,
                diagnostic_zh: String::from("未检测到已有冻结指纹缓存，需要执行全量并轨渲染"),
            };
        }
    };

    if prev.upstream_graph_hash == current.upstream_graph_hash {
        if prev.downstream_graph_hash == current.downstream_graph_hash {
            return InvalidationDecision::CacheValid {
                diagnostic_zh: String::from("冻结截断点前后依赖指纹完全一致，直接复用磁盘缓存"),
            };
        }
        return InvalidationDecision::DownstreamOnlyChanged {
            diagnostic_zh: String::from(
                "仅冻结截断点后的实时效果链发生变更，冻结音频干声保持有效，无需重渲",
            ),
        };
    }

    let mut full_reasons = BTreeSet::new();
    if prev.freeze_index != current.freeze_index {
        full_reasons.insert(InvalidationReason::FreezePointMoved);
    }
    if prev.pre_freeze_slots_hash != current.pre_freeze_slots_hash {
        full_reasons.insert(InvalidationReason::PreFreezePluginChainChanged);
    }

    for ev in events {
        match ev {
            InputChangeEvent::GlobalFormatOrTempoModified => {
                full_reasons.insert(InvalidationReason::GlobalAudioFormatOrTempoChanged);
            }
            InputChangeEvent::PreFreezePluginModified { slot_index } => {
                if *slot_index < current.freeze_index {
                    full_reasons.insert(InvalidationReason::PreFreezePluginChainChanged);
                }
            }
            _ => {}
        }
    }

    if !full_reasons.is_empty() {
        let mut parts = Vec::new();
        for r in &full_reasons {
            parts.push(r.to_string());
        }
        return InvalidationDecision::FullRebuildRequired {
            reasons: full_reasons,
            diagnostic_zh: format!("触发全量重渲：{}", parts.join("；")),
        };
    }

    let max_end_limit = graph
        .track_duration_samples
        .saturating_add(policy.max_tail_cap_samples);

    let mut dirty_ranges = Vec::new();
    let mut partial_reasons = BTreeSet::new();

    for ev in events {
        match ev {
            InputChangeEvent::MidiClipModified {
                affected_range,
                note_release_tail_samples,
            } => {
                let (chain_tail, chain_preroll) =
                    compute_chain_tail_and_preroll(&graph.slots, 0, current.freeze_index);
                let total_tail = chain_tail
                    .saturating_add(*note_release_tail_samples)
                    .min(policy.max_tail_cap_samples);
                let preroll = chain_preroll.saturating_add(policy.extra_safety_preroll_samples);
                let start = affected_range.start_sample.saturating_sub(preroll);
                let end = affected_range
                    .end_sample
                    .saturating_add(total_tail)
                    .min(max_end_limit);
                if start < end {
                    dirty_ranges.push(TimeRange {
                        start_sample: start,
                        end_sample: end,
                    });
                    partial_reasons.insert(InvalidationReason::MidiClipChanged);
                }
            }
            InputChangeEvent::AudioClipModified { affected_range } => {
                let (chain_tail, chain_preroll) =
                    compute_chain_tail_and_preroll(&graph.slots, 0, current.freeze_index);
                let total_tail = chain_tail.min(policy.max_tail_cap_samples);
                let preroll = chain_preroll.saturating_add(policy.extra_safety_preroll_samples);
                let start = affected_range.start_sample.saturating_sub(preroll);
                let end = affected_range
                    .end_sample
                    .saturating_add(total_tail)
                    .min(max_end_limit);
                if start < end {
                    dirty_ranges.push(TimeRange {
                        start_sample: start,
                        end_sample: end,
                    });
                    partial_reasons.insert(InvalidationReason::AudioClipChanged);
                }
            }
            InputChangeEvent::AutomationLaneModified {
                target_slot,
                affected_range,
            } => {
                if *target_slot < current.freeze_index {
                    let (chain_tail, chain_preroll) = compute_chain_tail_and_preroll(
                        &graph.slots,
                        *target_slot,
                        current.freeze_index,
                    );
                    let total_tail = chain_tail.min(policy.max_tail_cap_samples);
                    let preroll = chain_preroll.saturating_add(policy.extra_safety_preroll_samples);
                    let start = affected_range.start_sample.saturating_sub(preroll);
                    let end = affected_range
                        .end_sample
                        .saturating_add(total_tail)
                        .min(max_end_limit);
                    if start < end {
                        dirty_ranges.push(TimeRange {
                            start_sample: start,
                            end_sample: end,
                        });
                        partial_reasons.insert(InvalidationReason::PreFreezeAutomationChanged);
                    }
                }
            }
            InputChangeEvent::SidechainInputModified {
                source_track,
                target_slot,
                affected_range,
            } => {
                let bound = match graph.slots.get(*target_slot) {
                    Some(slot) => {
                        !slot.bypassed
                            && *target_slot < current.freeze_index
                            && slot.sidechain_source == Some(*source_track)
                    }
                    None => false,
                };
                if bound {
                    let (chain_tail, chain_preroll) = compute_chain_tail_and_preroll(
                        &graph.slots,
                        *target_slot,
                        current.freeze_index,
                    );
                    let total_tail = chain_tail.min(policy.max_tail_cap_samples);
                    let preroll = chain_preroll.saturating_add(policy.extra_safety_preroll_samples);
                    let start = affected_range.start_sample.saturating_sub(preroll);
                    let end = affected_range
                        .end_sample
                        .saturating_add(total_tail)
                        .min(max_end_limit);
                    if start < end {
                        dirty_ranges.push(TimeRange {
                            start_sample: start,
                            end_sample: end,
                        });
                        partial_reasons.insert(InvalidationReason::PreFreezeSidechainChanged);
                    }
                }
            }
            InputChangeEvent::PostFreezePluginModified { .. }
            | InputChangeEvent::PreFreezePluginModified { .. }
            | InputChangeEvent::GlobalFormatOrTempoModified => {}
        }
    }

    if dirty_ranges.is_empty() {
        let mut reasons = BTreeSet::new();
        reasons.insert(InvalidationReason::GlobalAudioFormatOrTempoChanged);
        return InvalidationDecision::FullRebuildRequired {
            reasons,
            diagnostic_zh: String::from(
                "上游依赖指纹已变化但未匹配到局部变更区间，回退为全量并轨渲染",
            ),
        };
    }

    let mut parts = Vec::new();
    for r in &partial_reasons {
        parts.push(r.to_string());
    }
    InvalidationDecision::PartialRerenderRequired {
        dirty_ranges,
        reasons: partial_reasons,
        diagnostic_zh: format!("触发增量局部重渲：{}", parts.join("；")),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SliceMergeConfig {
    pub merge_gap_threshold_samples: u64,
    pub crossfade_samples: u64,
    pub preroll_lead_samples: u64,
    pub full_rebuild_threshold_bps: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderPlanMode {
    Skip,
    PartialSlices,
    FullBounce,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderSlice {
    pub slice_index: usize,
    pub preroll_start: u64,
    pub write_start: u64,
    pub write_end: u64,
    pub fade_in_samples: u64,
    pub fade_out_samples: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderSlicePlan {
    pub mode: RenderPlanMode,
    pub total_duration_samples: u64,
    pub slices: Vec<RenderSlice>,
    pub preserved_segments: Vec<TimeRange>,
    pub total_render_samples: u64,
    pub saved_samples: u64,
    pub dirty_ratio_bps: u32,
    pub summary_zh: String,
}

pub fn build_incremental_render_plan(
    total_duration_samples: u64,
    dirty_ranges: &[TimeRange],
    config: SliceMergeConfig,
) -> Result<RenderSlicePlan, FreezeSpecError> {
    if total_duration_samples == 0 {
        return Err(FreezeSpecError::EmptyTrackDuration);
    }

    let mut clamped: Vec<TimeRange> = Vec::new();
    for r in dirty_ranges {
        if let Some(c) = r.clamp_to(total_duration_samples) {
            clamped.push(c);
        }
    }

    if clamped.is_empty() {
        return Ok(RenderSlicePlan {
            mode: RenderPlanMode::Skip,
            total_duration_samples,
            slices: Vec::new(),
            preserved_segments: vec![TimeRange {
                start_sample: 0,
                end_sample: total_duration_samples,
            }],
            total_render_samples: 0,
            saved_samples: total_duration_samples,
            dirty_ratio_bps: 0,
            summary_zh: String::from("无有效脏区间，跳过局部重渲并保留全部既有缓存音频"),
        });
    }

    clamped.sort_by_key(|r| (r.start_sample, r.end_sample));

    let mut merged: Vec<TimeRange> = Vec::new();
    for range in clamped {
        if let Some(last) = merged.last_mut() {
            let bridge_end = last
                .end_sample
                .saturating_add(config.merge_gap_threshold_samples);
            if range.start_sample <= bridge_end {
                if range.end_sample > last.end_sample {
                    last.end_sample = range.end_sample;
                }
                continue;
            }
        }
        merged.push(range);
    }

    let mut dirty_total: u64 = 0;
    for seg in &merged {
        dirty_total = dirty_total.saturating_add(seg.len_samples());
    }

    let ratio_bps = ((u128::from(dirty_total) * u128::from(FULL_RATIO_BPS))
        / u128::from(total_duration_samples)) as u32;

    if ratio_bps >= config.full_rebuild_threshold_bps {
        let full_slice = RenderSlice {
            slice_index: 0,
            preroll_start: 0,
            write_start: 0,
            write_end: total_duration_samples,
            fade_in_samples: 0,
            fade_out_samples: 0,
        };
        return Ok(RenderSlicePlan {
            mode: RenderPlanMode::FullBounce,
            total_duration_samples,
            slices: vec![full_slice],
            preserved_segments: Vec::new(),
            total_render_samples: total_duration_samples,
            saved_samples: 0,
            dirty_ratio_bps: ratio_bps.min(FULL_RATIO_BPS),
            summary_zh: format!(
                "脏区间占比达到 {} bps（阈值 {} bps），自动升级为全量并轨渲染以降低拼接开销",
                ratio_bps, config.full_rebuild_threshold_bps
            ),
        });
    }

    let mut slices = Vec::with_capacity(merged.len());
    let mut preserved = Vec::new();
    let mut cursor: u64 = 0;

    for (idx, seg) in merged.iter().enumerate() {
        if cursor < seg.start_sample {
            preserved.push(TimeRange {
                start_sample: cursor,
                end_sample: seg.start_sample,
            });
        }
        let fade_in = if seg.start_sample == 0 {
            0
        } else {
            config.crossfade_samples.min(seg.len_samples() / 2)
        };
        let fade_out = if seg.end_sample == total_duration_samples {
            0
        } else {
            config.crossfade_samples.min(seg.len_samples() / 2)
        };
        slices.push(RenderSlice {
            slice_index: idx,
            preroll_start: seg.start_sample.saturating_sub(config.preroll_lead_samples),
            write_start: seg.start_sample,
            write_end: seg.end_sample,
            fade_in_samples: fade_in,
            fade_out_samples: fade_out,
        });
        cursor = seg.end_sample;
    }

    if cursor < total_duration_samples {
        preserved.push(TimeRange {
            start_sample: cursor,
            end_sample: total_duration_samples,
        });
    }

    let saved = total_duration_samples.saturating_sub(dirty_total);
    Ok(RenderSlicePlan {
        mode: RenderPlanMode::PartialSlices,
        total_duration_samples,
        slices,
        preserved_segments: preserved,
        total_render_samples: dirty_total,
        saved_samples: saved,
        dirty_ratio_bps: ratio_bps,
        summary_zh: format!(
            "已合并为 {} 个局部重渲切片，需渲染 {} 采样点，复用 {} 采样点",
            merged.len(),
            dirty_total,
            saved
        ),
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreezeSnapshotManifest {
    pub schema_version: u32,
    pub track_id: TrackId,
    pub freeze_index: usize,
    pub frozen_stem_checksum: FingerprintHash,
    pub original_clips_hash: FingerprintHash,
    pub original_pre_freeze_slots_hash: FingerprintHash,
    pub original_downstream_hash: FingerprintHash,
    pub stem_clip_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveFrozenTrackState {
    pub track_id: TrackId,
    pub freeze_index: usize,
    pub actual_stem_checksum: FingerprintHash,
    pub stored_clips_hash: FingerprintHash,
    pub stored_pre_freeze_slots_hash: FingerprintHash,
    pub current_downstream_hash: FingerprintHash,
    pub stem_destructively_edited: bool,
    pub stem_clip_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnfreezeConflict {
    TrackIdMismatch {
        manifest_track: TrackId,
        live_track: TrackId,
    },
    FreezeIndexMismatch {
        manifest_index: usize,
        live_index: usize,
    },
    StemChecksumCorrupted {
        recorded: FingerprintHash,
        actual: FingerprintHash,
    },
    OriginalClipsBackupCorrupted,
    OriginalPluginStateCorrupted,
    FrozenStemDestructivelyModified {
        manifest_clip_count: usize,
        live_clip_count: usize,
    },
}

impl fmt::Display for UnfreezeConflict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TrackIdMismatch {
                manifest_track,
                live_track,
            } => write!(
                f,
                "解冻音轨编号不匹配：快照为 {}，当前音轨为 {}",
                manifest_track.0, live_track.0
            ),
            Self::FreezeIndexMismatch {
                manifest_index,
                live_index,
            } => write!(
                f,
                "冻结截断点记录不一致：快照为槽位 {}，当前为槽位 {}",
                manifest_index, live_index
            ),
            Self::StemChecksumCorrupted { recorded, actual } => write!(
                f,
                "冻结干声音频校验失败：记录校验和 {:016x}，实际为 {:016x}",
                recorded.0, actual.0
            ),
            Self::OriginalClipsBackupCorrupted => {
                write!(f, "冻结前原始片段快照指纹校验失败，备份数据可能已损坏")
            }
            Self::OriginalPluginStateCorrupted => {
                write!(f, "冻结前原始效果器状态快照校验失败，无法安全回退")
            }
            Self::FrozenStemDestructivelyModified {
                manifest_clip_count,
                live_clip_count,
            } => write!(
                f,
                "冻结期间用户对干声片段执行了破坏性编辑（原 {} 段，现 {} 段），解冻需先确认丢弃或另存",
                manifest_clip_count, live_clip_count
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnfreezeVerificationResult {
    SafeDirectRestore {
        summary_zh: String,
    },
    SafeWithPostFreezePreservation {
        summary_zh: String,
    },
    ConflictRequiresResolution {
        conflicts: Vec<UnfreezeConflict>,
        summary_zh: String,
    },
}

pub fn verify_unfreeze_rollback(
    manifest: &FreezeSnapshotManifest,
    live: &LiveFrozenTrackState,
) -> UnfreezeVerificationResult {
    let mut conflicts = Vec::new();

    if manifest.track_id != live.track_id {
        conflicts.push(UnfreezeConflict::TrackIdMismatch {
            manifest_track: manifest.track_id,
            live_track: live.track_id,
        });
    }
    if manifest.freeze_index != live.freeze_index {
        conflicts.push(UnfreezeConflict::FreezeIndexMismatch {
            manifest_index: manifest.freeze_index,
            live_index: live.freeze_index,
        });
    }
    if manifest.frozen_stem_checksum != live.actual_stem_checksum {
        conflicts.push(UnfreezeConflict::StemChecksumCorrupted {
            recorded: manifest.frozen_stem_checksum,
            actual: live.actual_stem_checksum,
        });
    }
    if manifest.original_clips_hash != live.stored_clips_hash {
        conflicts.push(UnfreezeConflict::OriginalClipsBackupCorrupted);
    }
    if manifest.original_pre_freeze_slots_hash != live.stored_pre_freeze_slots_hash {
        conflicts.push(UnfreezeConflict::OriginalPluginStateCorrupted);
    }
    if live.stem_destructively_edited || manifest.stem_clip_count != live.stem_clip_count {
        conflicts.push(UnfreezeConflict::FrozenStemDestructivelyModified {
            manifest_clip_count: manifest.stem_clip_count,
            live_clip_count: live.stem_clip_count,
        });
    }

    if !conflicts.is_empty() {
        let mut msgs = Vec::with_capacity(conflicts.len());
        for c in &conflicts {
            msgs.push(c.to_string());
        }
        return UnfreezeVerificationResult::ConflictRequiresResolution {
            conflicts,
            summary_zh: format!("解冻回退校验发现冲突：{}", msgs.join("；")),
        };
    }

    if manifest.original_downstream_hash != live.current_downstream_hash {
        return UnfreezeVerificationResult::SafeWithPostFreezePreservation {
            summary_zh: String::from(
                "解冻校验通过：将无损恢复冻结前片段与效果链，并完整保留冻结期间的后级混音调整",
            ),
        };
    }

    UnfreezeVerificationResult::SafeDirectRestore {
        summary_zh: String::from("解冻完整性校验全部通过，可直接无损回退至冻结前状态"),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvictionStrategy {
    Lru,
    CostWeightedLru,
    LargestInactiveFirst,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CacheQuotaPolicy {
    pub max_bytes: u64,
    pub high_watermark_bps: u32,
    pub low_watermark_bps: u32,
    pub strategy: EvictionStrategy,
}

impl CacheQuotaPolicy {
    pub fn validate(&self) -> Result<(), FreezeSpecError> {
        if self.low_watermark_bps > self.high_watermark_bps
            || self.high_watermark_bps > FULL_RATIO_BPS
        {
            return Err(FreezeSpecError::InvalidWatermark {
                low_bps: self.low_watermark_bps,
                high_bps: self.high_watermark_bps,
            });
        }
        Ok(())
    }

    pub fn high_watermark_bytes(&self) -> u64 {
        ((u128::from(self.max_bytes) * u128::from(self.high_watermark_bps))
            / u128::from(FULL_RATIO_BPS)) as u64
    }

    pub fn low_watermark_bytes(&self) -> u64 {
        ((u128::from(self.max_bytes) * u128::from(self.low_watermark_bps))
            / u128::from(FULL_RATIO_BPS)) as u64
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreezeCacheEntry {
    pub entry_id: CacheEntryId,
    pub track_id: TrackId,
    pub fingerprint: FingerprintHash,
    pub size_bytes: u64,
    pub created_tick: u64,
    pub last_accessed_tick: u64,
    pub render_cost_ms: u64,
    pub active_in_project: bool,
    pub pinned: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvictionPlan {
    pub evict_ids: Vec<CacheEntryId>,
    pub reclaimed_bytes: u64,
    pub bytes_before: u64,
    pub bytes_after: u64,
    pub diagnostic_zh: String,
}

#[derive(Debug, Clone, Default)]
pub struct FreezeCacheLedger {
    entries: BTreeMap<CacheEntryId, FreezeCacheEntry>,
}

impl FreezeCacheLedger {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    pub fn register_entry(&mut self, entry: FreezeCacheEntry) {
        self.entries.insert(entry.entry_id, entry);
    }

    pub fn touch_entry(
        &mut self,
        entry_id: CacheEntryId,
        now_tick: u64,
    ) -> Result<(), FreezeSpecError> {
        match self.entries.get_mut(&entry_id) {
            Some(entry) => {
                entry.last_accessed_tick = now_tick;
                Ok(())
            }
            None => Err(FreezeSpecError::CacheEntryNotFound(entry_id)),
        }
    }

    pub fn set_entry_protection(
        &mut self,
        entry_id: CacheEntryId,
        active_in_project: bool,
        pinned: bool,
    ) -> Result<(), FreezeSpecError> {
        match self.entries.get_mut(&entry_id) {
            Some(entry) => {
                entry.active_in_project = active_in_project;
                entry.pinned = pinned;
                Ok(())
            }
            None => Err(FreezeSpecError::CacheEntryNotFound(entry_id)),
        }
    }

    pub fn total_bytes(&self) -> u64 {
        let mut sum: u64 = 0;
        for entry in self.entries.values() {
            sum = sum.saturating_add(entry.size_bytes);
        }
        sum
    }

    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }

    pub fn contains(&self, entry_id: CacheEntryId) -> bool {
        self.entries.contains_key(&entry_id)
    }

    pub fn plan_eviction(
        &self,
        policy: &CacheQuotaPolicy,
        incoming_bytes: u64,
        now_tick: u64,
    ) -> Result<EvictionPlan, FreezeSpecError> {
        policy.validate()?;

        let bytes_before = self.total_bytes();
        let projected = bytes_before.saturating_add(incoming_bytes);
        let high_limit = policy.high_watermark_bytes();

        if projected <= high_limit && projected <= policy.max_bytes {
            return Ok(EvictionPlan {
                evict_ids: Vec::new(),
                reclaimed_bytes: 0,
                bytes_before,
                bytes_after: bytes_before,
                diagnostic_zh: String::from("磁盘冻结缓存占用未超过高水位阈值，无需触发淘汰"),
            });
        }

        let target_limit = policy
            .low_watermark_bytes()
            .min(policy.max_bytes.saturating_sub(incoming_bytes));
        let target_reclaim = bytes_before.saturating_sub(target_limit);
        let hard_reclaim = projected.saturating_sub(policy.max_bytes);

        let mut candidates: Vec<&FreezeCacheEntry> = self
            .entries
            .values()
            .filter(|e| !e.active_in_project && !e.pinned)
            .collect();

        match policy.strategy {
            EvictionStrategy::Lru => {
                candidates.sort_by_key(|e| (e.last_accessed_tick, e.created_tick, e.entry_id));
            }
            EvictionStrategy::CostWeightedLru => {
                candidates.sort_by(|a, b| {
                    let age_a = now_tick.saturating_sub(a.last_accessed_tick).max(1);
                    let age_b = now_tick.saturating_sub(b.last_accessed_tick).max(1);
                    let score_a = u128::from(a.render_cost_ms.max(1)) * 1_000 / u128::from(age_a);
                    let score_b = u128::from(b.render_cost_ms.max(1)) * 1_000 / u128::from(age_b);
                    score_a
                        .cmp(&score_b)
                        .then_with(|| a.last_accessed_tick.cmp(&b.last_accessed_tick))
                        .then_with(|| a.entry_id.cmp(&b.entry_id))
                });
            }
            EvictionStrategy::LargestInactiveFirst => {
                candidates.sort_by(|a, b| {
                    b.size_bytes
                        .cmp(&a.size_bytes)
                        .then_with(|| a.last_accessed_tick.cmp(&b.last_accessed_tick))
                        .then_with(|| a.entry_id.cmp(&b.entry_id))
                });
            }
        }

        let mut evict_ids = Vec::new();
        let mut reclaimed: u64 = 0;

        for entry in &candidates {
            if reclaimed >= target_reclaim && reclaimed >= hard_reclaim {
                break;
            }
            evict_ids.push(entry.entry_id);
            reclaimed = reclaimed.saturating_add(entry.size_bytes);
        }

        if reclaimed < hard_reclaim {
            return Err(FreezeSpecError::InsufficientEvictableSpace {
                required_reclaim_bytes: hard_reclaim,
                reclaimable_bytes: reclaimed,
            });
        }

        let bytes_after = bytes_before.saturating_sub(reclaimed);
        Ok(EvictionPlan {
            diagnostic_zh: format!(
                "已规划淘汰 {} 个非活跃缓存条目，共释放 {} 字节，释放后占用 {} 字节",
                evict_ids.len(),
                reclaimed,
                bytes_after
            ),
            evict_ids,
            reclaimed_bytes: reclaimed,
            bytes_before,
            bytes_after,
        })
    }

    pub fn apply_eviction_plan(&mut self, plan: &EvictionPlan) -> u64 {
        let mut removed_bytes: u64 = 0;
        for id in &plan.evict_ids {
            if let Some(entry) = self.entries.remove(id) {
                removed_bytes = removed_bytes.saturating_add(entry.size_bytes);
            }
        }
        removed_bytes
    }
}

#[cfg(test)]
mod tests;
