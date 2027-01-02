use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FNV_OFFSET_HI: u64 = 0xcbf29ce484222325;
const FNV_OFFSET_LO: u64 = 0xaf63dc4c8601ec8c;
const FNV_PRIME_HI: u64 = 0x00000100000001b3;
const FNV_PRIME_LO: u64 = 0x9e3779b185ebca87;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FreezeCacheError {
    EmptyIdentifier {
        field: &'static str,
    },
    InvalidTickSpan {
        start_tick: u64,
        end_tick: u64,
    },
    InvalidSegmentLength {
        track_id: String,
        segment_len_ticks: u64,
    },
    InvalidTrackDuration {
        track_id: String,
        total_ticks: u64,
    },
    DuplicateTrack {
        track_id: String,
    },
    TrackNotFound {
        track_id: String,
    },
    DuplicatePluginSlot {
        track_id: String,
        slot_index: usize,
    },
    InvalidFreezeBoundary {
        track_id: String,
        freeze_up_to_slot: usize,
        slot_count: usize,
    },
    UnknownSidechainSource {
        target_track_id: String,
        source_track_id: String,
    },
    CyclicSidechainDependency {
        cycle_path: Vec<String>,
    },
    InvalidTempoBpm {
        tick: u64,
        bpm_milli: u32,
    },
    InvalidTempoMapConfig {
        sample_rate_hz: u32,
        ppq: u16,
    },
    SegmentOutOfRange {
        track_id: String,
        segment_index: u32,
        segment_count: u32,
    },
    InvalidStateTransition {
        track_id: String,
        from_state: &'static str,
        action: &'static str,
    },
    SegmentNotPending {
        track_id: String,
        segment_index: u32,
    },
    EmptyRerenderSet {
        track_id: String,
    },
}

impl fmt::Display for FreezeCacheError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => write!(f, "标识符字段「{}」不能为空", field),
            Self::InvalidTickSpan {
                start_tick,
                end_tick,
            } => write!(
                f,
                "无效的时间区间：起始位置 {} 必须小于结束位置 {}",
                start_tick, end_tick
            ),
            Self::InvalidSegmentLength {
                track_id,
                segment_len_ticks,
            } => write!(
                f,
                "音轨「{}」的冻结切片长度必须大于零，当前为 {}",
                track_id, segment_len_ticks
            ),
            Self::InvalidTrackDuration {
                track_id,
                total_ticks,
            } => write!(
                f,
                "音轨「{}」的总时长必须大于零，当前为 {}",
                track_id, total_ticks
            ),
            Self::DuplicateTrack { track_id } => {
                write!(f, "音轨「{}」已存在于依赖图中，禁止重复注册", track_id)
            }
            Self::TrackNotFound { track_id } => {
                write!(f, "依赖图中未找到指定音轨：「{}」", track_id)
            }
            Self::DuplicatePluginSlot {
                track_id,
                slot_index,
            } => write!(
                f,
                "音轨「{}」存在重复的插件槽位索引 {}",
                track_id, slot_index
            ),
            Self::InvalidFreezeBoundary {
                track_id,
                freeze_up_to_slot,
                slot_count,
            } => write!(
                f,
                "音轨「{}」的冻结截止槽位 {} 超出插件链长度 {}",
                track_id, freeze_up_to_slot, slot_count
            ),
            Self::UnknownSidechainSource {
                target_track_id,
                source_track_id,
            } => write!(
                f,
                "音轨「{}」引用了不存在的侧链源音轨「{}」",
                target_track_id, source_track_id
            ),
            Self::CyclicSidechainDependency { cycle_path } => {
                write!(f, "检测到侧链循环依赖路径：{}", cycle_path.join(" -> "))
            }
            Self::InvalidTempoBpm { tick, bpm_milli } => write!(
                f,
                "速度图在时间点 {} 处的速度值必须大于零，当前为 {}",
                tick, bpm_milli
            ),
            Self::InvalidTempoMapConfig {
                sample_rate_hz,
                ppq,
            } => write!(
                f,
                "速度图基础配置无效：采样率 {} 与每拍分辨率 {} 均须大于零",
                sample_rate_hz, ppq
            ),
            Self::SegmentOutOfRange {
                track_id,
                segment_index,
                segment_count,
            } => write!(
                f,
                "音轨「{}」的切片索引 {} 超出有效范围（总切片数 {}）",
                track_id, segment_index, segment_count
            ),
            Self::InvalidStateTransition {
                track_id,
                from_state,
                action,
            } => write!(
                f,
                "音轨「{}」状态转换非法：当前处于「{}」，无法执行「{}」",
                track_id, from_state, action
            ),
            Self::SegmentNotPending {
                track_id,
                segment_index,
            } => write!(
                f,
                "音轨「{}」的切片 {} 不在当前待渲染队列中",
                track_id, segment_index
            ),
            Self::EmptyRerenderSet { track_id } => {
                write!(f, "音轨「{}」当前没有待重算的失效切片", track_id)
            }
        }
    }
}

impl Error for FreezeCacheError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TickSpan {
    pub start_tick: u64,
    pub end_tick: u64,
}

impl TickSpan {
    pub fn new(start_tick: u64, end_tick: u64) -> Result<Self, FreezeCacheError> {
        if start_tick >= end_tick {
            return Err(FreezeCacheError::InvalidTickSpan {
                start_tick,
                end_tick,
            });
        }
        Ok(Self {
            start_tick,
            end_tick,
        })
    }

    pub fn len_ticks(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }

    pub fn intersects(&self, other: Self) -> bool {
        self.start_tick < other.end_tick && other.start_tick < self.end_tick
    }

    pub fn expand_with_margin(&self, preroll_ticks: u64, tail_ticks: u64, max_ticks: u64) -> Self {
        let start = self.start_tick.saturating_sub(preroll_ticks);
        let end = self.end_tick.saturating_add(tail_ticks).min(max_ticks);
        let safe_end = if end <= start {
            start.saturating_add(1).min(max_ticks)
        } else {
            end
        };
        Self {
            start_tick: start,
            end_tick: safe_end,
        }
    }

    pub fn coalesce_spans(spans: &[Self]) -> Vec<Self> {
        if spans.is_empty() {
            return Vec::new();
        }
        let mut sorted = spans.to_vec();
        sorted.sort();
        let mut merged: Vec<Self> = Vec::with_capacity(sorted.len());
        for span in sorted {
            if let Some(last) = merged.last_mut() {
                if span.start_tick <= last.end_tick {
                    if span.end_tick > last.end_tick {
                        last.end_tick = span.end_tick;
                    }
                    continue;
                }
            }
            merged.push(span);
        }
        merged
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct DependencyFingerprint {
    pub hi: u64,
    pub lo: u64,
}

impl DependencyFingerprint {
    pub fn to_hex(&self) -> String {
        format!("{:016x}{:016x}", self.hi, self.lo)
    }
}

struct FingerprintHasher {
    hi: u64,
    lo: u64,
}

impl FingerprintHasher {
    fn new(domain_tag: &str) -> Self {
        let mut hasher = Self {
            hi: FNV_OFFSET_HI,
            lo: FNV_OFFSET_LO,
        };
        hasher.write_str(domain_tag);
        hasher
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.hi ^= u64::from(b);
            self.hi = self.hi.wrapping_mul(FNV_PRIME_HI);
            self.lo ^= u64::from(b).wrapping_add(0x5a);
            self.lo = self.lo.wrapping_mul(FNV_PRIME_LO);
            self.lo = self.lo.rotate_left(7);
        }
    }

    fn write_u8(&mut self, v: u8) {
        self.write_bytes(&[v]);
    }

    fn write_i8(&mut self, v: i8) {
        self.write_bytes(&v.to_le_bytes());
    }

    fn write_u16(&mut self, v: u16) {
        self.write_bytes(&v.to_le_bytes());
    }

    fn write_u32(&mut self, v: u32) {
        self.write_bytes(&v.to_le_bytes());
    }

    fn write_i32(&mut self, v: i32) {
        self.write_bytes(&v.to_le_bytes());
    }

    fn write_u64(&mut self, v: u64) {
        self.write_bytes(&v.to_le_bytes());
    }

    fn write_i64(&mut self, v: i64) {
        self.write_bytes(&v.to_le_bytes());
    }

    fn write_bool(&mut self, v: bool) {
        self.write_u8(u8::from(v));
    }

    fn write_str(&mut self, s: &str) {
        self.write_u64(s.len() as u64);
        self.write_bytes(s.as_bytes());
    }

    fn finish(self) -> DependencyFingerprint {
        DependencyFingerprint {
            hi: self.hi,
            lo: self.lo,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AutomationCurveKind {
    Step,
    Linear,
    Exponential,
    Smooth,
}

impl AutomationCurveKind {
    fn tag(self) -> u8 {
        match self {
            Self::Step => 1,
            Self::Linear => 2,
            Self::Exponential => 3,
            Self::Smooth => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AutomationPoint {
    pub tick: u64,
    pub value_micros: i64,
    pub curve: AutomationCurveKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutomationLaneDep {
    pub lane_id: String,
    pub target_slot: usize,
    pub param_id: String,
    pub points: Vec<AutomationPoint>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiClipDep {
    pub clip_id: String,
    pub span: TickSpan,
    pub content_hash: u64,
    pub transpose_semitones: i8,
    pub velocity_scale_bps: u16,
    pub muted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioClipDep {
    pub clip_id: String,
    pub span: TickSpan,
    pub source_asset_hash: u64,
    pub source_offset_samples: u64,
    pub gain_millidb: i32,
    pub tempo_synced: bool,
    pub warp_signature: u64,
    pub muted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginSlotDep {
    pub slot_index: usize,
    pub plugin_id: String,
    pub preset_hash: u64,
    pub bypassed: bool,
    pub tempo_synced: bool,
    pub latency_samples: u32,
    pub tail_ticks: u64,
    pub params: BTreeMap<String, i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SidechainSourceDep {
    pub source_track_id: String,
    pub target_slot: usize,
    pub send_level_millidb: i32,
    pub pre_fader: bool,
    pub preroll_ticks: u64,
    pub tail_ticks: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TempoPoint {
    pub tick: u64,
    pub bpm_milli: u32,
    pub ramp_to_next: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TempoMapDep {
    pub sample_rate_hz: u32,
    pub ppq: u16,
    pub points: Vec<TempoPoint>,
}

impl TempoMapDep {
    pub fn validate(&self) -> Result<(), FreezeCacheError> {
        if self.sample_rate_hz == 0 || self.ppq == 0 {
            return Err(FreezeCacheError::InvalidTempoMapConfig {
                sample_rate_hz: self.sample_rate_hz,
                ppq: self.ppq,
            });
        }
        for point in &self.points {
            if point.bpm_milli == 0 {
                return Err(FreezeCacheError::InvalidTempoBpm {
                    tick: point.tick,
                    bpm_milli: point.bpm_milli,
                });
            }
        }
        Ok(())
    }

    fn sorted_points(&self) -> Vec<TempoPoint> {
        let mut pts = self.points.clone();
        pts.sort_by_key(|p| p.tick);
        pts
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackFreezeSpec {
    pub track_id: String,
    pub total_ticks: u64,
    pub segment_len_ticks: u64,
    pub freeze_up_to_slot: Option<usize>,
    pub preroll_ticks: u64,
    pub base_tail_ticks: u64,
    pub midi_clips: Vec<MidiClipDep>,
    pub audio_clips: Vec<AudioClipDep>,
    pub plugin_chain: Vec<PluginSlotDep>,
    pub automation_lanes: Vec<AutomationLaneDep>,
    pub sidechain_sources: Vec<SidechainSourceDep>,
}

impl TrackFreezeSpec {
    pub fn validate(&self) -> Result<(), FreezeCacheError> {
        if self.track_id.trim().is_empty() {
            return Err(FreezeCacheError::EmptyIdentifier { field: "track_id" });
        }
        if self.total_ticks == 0 {
            return Err(FreezeCacheError::InvalidTrackDuration {
                track_id: self.track_id.clone(),
                total_ticks: self.total_ticks,
            });
        }
        if self.segment_len_ticks == 0 {
            return Err(FreezeCacheError::InvalidSegmentLength {
                track_id: self.track_id.clone(),
                segment_len_ticks: self.segment_len_ticks,
            });
        }
        let mut seen_slots = BTreeSet::new();
        for slot in &self.plugin_chain {
            if slot.plugin_id.trim().is_empty() {
                return Err(FreezeCacheError::EmptyIdentifier { field: "plugin_id" });
            }
            if !seen_slots.insert(slot.slot_index) {
                return Err(FreezeCacheError::DuplicatePluginSlot {
                    track_id: self.track_id.clone(),
                    slot_index: slot.slot_index,
                });
            }
        }
        if let Some(boundary) = self.freeze_up_to_slot {
            if !self.plugin_chain.is_empty() && boundary >= self.plugin_chain.len() {
                return Err(FreezeCacheError::InvalidFreezeBoundary {
                    track_id: self.track_id.clone(),
                    freeze_up_to_slot: boundary,
                    slot_count: self.plugin_chain.len(),
                });
            }
        }
        for clip in &self.midi_clips {
            if clip.clip_id.trim().is_empty() {
                return Err(FreezeCacheError::EmptyIdentifier { field: "clip_id" });
            }
        }
        for clip in &self.audio_clips {
            if clip.clip_id.trim().is_empty() {
                return Err(FreezeCacheError::EmptyIdentifier { field: "clip_id" });
            }
        }
        for lane in &self.automation_lanes {
            if lane.lane_id.trim().is_empty() {
                return Err(FreezeCacheError::EmptyIdentifier { field: "lane_id" });
            }
            if lane.param_id.trim().is_empty() {
                return Err(FreezeCacheError::EmptyIdentifier { field: "param_id" });
            }
        }
        for sc in &self.sidechain_sources {
            if sc.source_track_id.trim().is_empty() {
                return Err(FreezeCacheError::EmptyIdentifier {
                    field: "source_track_id",
                });
            }
        }
        Ok(())
    }

    pub fn segment_count(&self) -> u32 {
        let count = self.total_ticks.div_ceil(self.segment_len_ticks);
        match u32::try_from(count) {
            Ok(v) => v,
            Err(_) => u32::MAX,
        }
    }

    pub fn segment_span(&self, segment_index: u32) -> Result<TickSpan, FreezeCacheError> {
        let count = self.segment_count();
        if segment_index >= count {
            return Err(FreezeCacheError::SegmentOutOfRange {
                track_id: self.track_id.clone(),
                segment_index,
                segment_count: count,
            });
        }
        let start = u64::from(segment_index).saturating_mul(self.segment_len_ticks);
        let end = start
            .saturating_add(self.segment_len_ticks)
            .min(self.total_ticks);
        TickSpan::new(start, end)
    }

    pub fn is_slot_frozen(&self, slot_index: usize) -> bool {
        match self.freeze_up_to_slot {
            Some(boundary) => slot_index <= boundary,
            None => true,
        }
    }

    pub fn effective_tail_ticks(&self) -> u64 {
        let mut tail = self.base_tail_ticks;
        for slot in &self.plugin_chain {
            if !slot.bypassed && self.is_slot_frozen(slot.slot_index) {
                tail = tail.saturating_add(slot.tail_ticks);
            }
        }
        tail
    }

    pub fn is_tempo_sensitive(&self) -> bool {
        if self.midi_clips.iter().any(|c| !c.muted) {
            return true;
        }
        if self.audio_clips.iter().any(|c| !c.muted && c.tempo_synced) {
            return true;
        }
        self.plugin_chain
            .iter()
            .any(|p| !p.bypassed && self.is_slot_frozen(p.slot_index) && p.tempo_synced)
    }

    pub fn overlapping_segments(&self, span: TickSpan) -> BTreeSet<u32> {
        let mut result = BTreeSet::new();
        let count = self.segment_count();
        if count == 0 || span.start_tick >= self.total_ticks {
            return result;
        }
        let clamped_end = span.end_tick.min(self.total_ticks);
        if clamped_end <= span.start_tick {
            return result;
        }
        let start_seg = span.start_tick / self.segment_len_ticks;
        let end_seg = (clamped_end - 1) / self.segment_len_ticks;
        let max_seg = u64::from(count - 1);
        let mut idx = start_seg.min(max_seg);
        let last = end_seg.min(max_seg);
        while idx <= last {
            if let Ok(seg_u32) = u32::try_from(idx) {
                result.insert(seg_u32);
            }
            if idx == u64::MAX {
                break;
            }
            idx += 1;
        }
        result
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InvalidationChange {
    MidiClipChanged {
        track_id: String,
        span: TickSpan,
    },
    AudioClipChanged {
        track_id: String,
        span: TickSpan,
    },
    AutomationChanged {
        track_id: String,
        slot_index: usize,
        span: TickSpan,
    },
    PluginParamChanged {
        track_id: String,
        slot_index: usize,
        affected_span: Option<TickSpan>,
    },
    PluginChainChanged {
        track_id: String,
    },
    SidechainRoutingChanged {
        target_track_id: String,
        source_track_id: String,
    },
    TempoMapChanged {
        span: TickSpan,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackInvalidationSummary {
    pub track_id: String,
    pub dirty_spans: Vec<TickSpan>,
    pub affected_segments: BTreeSet<u32>,
    pub propagated_from_upstream: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SegmentRenderTask {
    pub track_id: String,
    pub segment_index: u32,
    pub span: TickSpan,
    pub target_fingerprint: DependencyFingerprint,
    pub reason_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RerenderPlan {
    pub ordered_tasks: Vec<SegmentRenderTask>,
    pub track_summaries: BTreeMap<String, TrackInvalidationSummary>,
    pub total_candidate_segments: usize,
    pub skipped_unchanged_segments: usize,
    pub estimated_render_ticks: u64,
    pub cache_hit_ratio_bps: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreezeDependencyGraph {
    tempo_map: TempoMapDep,
    tracks: BTreeMap<String, TrackFreezeSpec>,
}

impl FreezeDependencyGraph {
    pub fn new(tempo_map: TempoMapDep) -> Result<Self, FreezeCacheError> {
        tempo_map.validate()?;
        Ok(Self {
            tempo_map,
            tracks: BTreeMap::new(),
        })
    }

    pub fn set_tempo_map(&mut self, tempo_map: TempoMapDep) -> Result<(), FreezeCacheError> {
        tempo_map.validate()?;
        self.tempo_map = tempo_map;
        Ok(())
    }

    pub fn register_track(&mut self, spec: TrackFreezeSpec) -> Result<(), FreezeCacheError> {
        spec.validate()?;
        if self.tracks.contains_key(&spec.track_id) {
            return Err(FreezeCacheError::DuplicateTrack {
                track_id: spec.track_id,
            });
        }
        self.tracks.insert(spec.track_id.clone(), spec);
        Ok(())
    }

    pub fn update_track(&mut self, spec: TrackFreezeSpec) -> Result<(), FreezeCacheError> {
        spec.validate()?;
        if !self.tracks.contains_key(&spec.track_id) {
            return Err(FreezeCacheError::TrackNotFound {
                track_id: spec.track_id,
            });
        }
        self.tracks.insert(spec.track_id.clone(), spec);
        Ok(())
    }

    pub fn track(&self, track_id: &str) -> Result<&TrackFreezeSpec, FreezeCacheError> {
        self.tracks
            .get(track_id)
            .ok_or_else(|| FreezeCacheError::TrackNotFound {
                track_id: track_id.to_string(),
            })
    }

    pub fn topological_order(&self) -> Result<Vec<String>, FreezeCacheError> {
        let mut adjacency: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut indegree: BTreeMap<String, usize> = BTreeMap::new();
        for track_id in self.tracks.keys() {
            adjacency.insert(track_id.clone(), BTreeSet::new());
            indegree.insert(track_id.clone(), 0);
        }

        for (target_id, spec) in &self.tracks {
            let mut active_sources = BTreeSet::new();
            for sc in &spec.sidechain_sources {
                if !spec.is_slot_frozen(sc.target_slot) {
                    continue;
                }
                if !self.tracks.contains_key(&sc.source_track_id) {
                    return Err(FreezeCacheError::UnknownSidechainSource {
                        target_track_id: target_id.clone(),
                        source_track_id: sc.source_track_id.clone(),
                    });
                }
                active_sources.insert(sc.source_track_id.clone());
            }
            for src_id in active_sources {
                if let Some(neighbors) = adjacency.get_mut(&src_id) {
                    if neighbors.insert(target_id.clone()) {
                        if let Some(deg) = indegree.get_mut(target_id) {
                            *deg += 1;
                        }
                    }
                }
            }
        }

        let mut ready: BTreeSet<String> = BTreeSet::new();
        for (track_id, deg) in &indegree {
            if *deg == 0 {
                ready.insert(track_id.clone());
            }
        }

        let mut order = Vec::with_capacity(self.tracks.len());
        while let Some(current) = ready.pop_first() {
            order.push(current.clone());
            if let Some(neighbors) = adjacency.get(&current) {
                for next in neighbors {
                    if let Some(deg) = indegree.get_mut(next) {
                        *deg -= 1;
                        if *deg == 0 {
                            ready.insert(next.clone());
                        }
                    }
                }
            }
        }

        if order.len() != self.tracks.len() {
            let cycle_path = self.find_cycle_path(&adjacency);
            return Err(FreezeCacheError::CyclicSidechainDependency { cycle_path });
        }

        Ok(order)
    }

    fn find_cycle_path(&self, adjacency: &BTreeMap<String, BTreeSet<String>>) -> Vec<String> {
        let mut color: BTreeMap<String, u8> = BTreeMap::new();
        let mut stack: Vec<String> = Vec::new();
        for node in adjacency.keys() {
            let node_color = match color.get(node) {
                Some(&c) => c,
                None => 0,
            };
            if node_color == 0 {
                if let Some(cycle) = Self::dfs_cycle(node, adjacency, &mut color, &mut stack) {
                    return cycle;
                }
            }
        }
        Vec::new()
    }

    fn dfs_cycle(
        node: &str,
        adjacency: &BTreeMap<String, BTreeSet<String>>,
        color: &mut BTreeMap<String, u8>,
        stack: &mut Vec<String>,
    ) -> Option<Vec<String>> {
        color.insert(node.to_string(), 1);
        stack.push(node.to_string());
        if let Some(neighbors) = adjacency.get(node) {
            for next in neighbors {
                let state = match color.get(next) {
                    Some(&c) => c,
                    None => 0,
                };
                if state == 1 {
                    if let Some(pos) = stack.iter().position(|n| n == next) {
                        let mut cycle = stack[pos..].to_vec();
                        cycle.push(next.clone());
                        return Some(cycle);
                    }
                } else if state == 0 {
                    if let Some(cycle) = Self::dfs_cycle(next, adjacency, color, stack) {
                        return Some(cycle);
                    }
                }
            }
        }
        stack.pop();
        color.insert(node.to_string(), 2);
        None
    }

    pub fn downstream_dependents(
        &self,
        source_track_id: &str,
    ) -> Result<BTreeMap<String, Vec<SidechainSourceDep>>, FreezeCacheError> {
        let _ = self.track(source_track_id)?;
        let mut result: BTreeMap<String, Vec<SidechainSourceDep>> = BTreeMap::new();
        for (target_id, spec) in &self.tracks {
            for sc in &spec.sidechain_sources {
                if sc.source_track_id == source_track_id && spec.is_slot_frozen(sc.target_slot) {
                    result
                        .entry(target_id.clone())
                        .or_default()
                        .push(sc.clone());
                }
            }
        }
        Ok(result)
    }

    pub fn compute_segment_fingerprint(
        &self,
        track_id: &str,
        segment_index: u32,
        upstream_fingerprints: &BTreeMap<(String, u32), DependencyFingerprint>,
    ) -> Result<DependencyFingerprint, FreezeCacheError> {
        let spec = self.track(track_id)?;
        let seg_span = spec.segment_span(segment_index)?;
        let effective_tail = spec.effective_tail_ticks();
        let read_window = TickSpan {
            start_tick: seg_span
                .start_tick
                .saturating_sub(spec.preroll_ticks.saturating_add(effective_tail)),
            end_tick: seg_span.end_tick,
        };

        let mut hasher = FingerprintHasher::new("unbound_daw_freeze_segment_v1");
        hasher.write_str(&spec.track_id);
        hasher.write_u32(segment_index);
        hasher.write_u64(seg_span.start_tick);
        hasher.write_u64(seg_span.end_tick);
        hasher.write_u64(spec.preroll_ticks);
        hasher.write_u64(effective_tail);
        match spec.freeze_up_to_slot {
            Some(boundary) => {
                hasher.write_bool(true);
                hasher.write_u64(boundary as u64);
            }
            None => hasher.write_bool(false),
        }

        let mut midi_refs: Vec<&MidiClipDep> = spec
            .midi_clips
            .iter()
            .filter(|c| !c.muted && c.span.intersects(read_window))
            .collect();
        midi_refs.sort_by(|a, b| a.span.cmp(&b.span).then_with(|| a.clip_id.cmp(&b.clip_id)));
        hasher.write_str("midi_clips");
        hasher.write_u64(midi_refs.len() as u64);
        for clip in midi_refs {
            hasher.write_str(&clip.clip_id);
            hasher.write_u64(clip.span.start_tick);
            hasher.write_u64(clip.span.end_tick);
            hasher.write_u64(clip.content_hash);
            hasher.write_i8(clip.transpose_semitones);
            hasher.write_u16(clip.velocity_scale_bps);
        }

        let mut audio_refs: Vec<&AudioClipDep> = spec
            .audio_clips
            .iter()
            .filter(|c| !c.muted && c.span.intersects(read_window))
            .collect();
        audio_refs.sort_by(|a, b| a.span.cmp(&b.span).then_with(|| a.clip_id.cmp(&b.clip_id)));
        hasher.write_str("audio_clips");
        hasher.write_u64(audio_refs.len() as u64);
        for clip in audio_refs {
            hasher.write_str(&clip.clip_id);
            hasher.write_u64(clip.span.start_tick);
            hasher.write_u64(clip.span.end_tick);
            hasher.write_u64(clip.source_asset_hash);
            hasher.write_u64(clip.source_offset_samples);
            hasher.write_i32(clip.gain_millidb);
            hasher.write_bool(clip.tempo_synced);
            hasher.write_u64(clip.warp_signature);
        }

        let mut slots: Vec<&PluginSlotDep> = spec
            .plugin_chain
            .iter()
            .filter(|p| spec.is_slot_frozen(p.slot_index))
            .collect();
        slots.sort_by_key(|p| p.slot_index);
        hasher.write_str("plugin_chain");
        hasher.write_u64(slots.len() as u64);
        for slot in slots {
            hasher.write_u64(slot.slot_index as u64);
            hasher.write_str(&slot.plugin_id);
            hasher.write_u64(slot.preset_hash);
            hasher.write_bool(slot.bypassed);
            hasher.write_bool(slot.tempo_synced);
            hasher.write_u32(slot.latency_samples);
            hasher.write_u64(slot.tail_ticks);
            hasher.write_u64(slot.params.len() as u64);
            for (param_key, param_val) in &slot.params {
                hasher.write_str(param_key);
                hasher.write_i64(*param_val);
            }
        }

        let mut lanes: Vec<&AutomationLaneDep> = spec
            .automation_lanes
            .iter()
            .filter(|l| spec.is_slot_frozen(l.target_slot))
            .collect();
        lanes.sort_by(|a, b| {
            a.target_slot
                .cmp(&b.target_slot)
                .then_with(|| a.param_id.cmp(&b.param_id))
                .then_with(|| a.lane_id.cmp(&b.lane_id))
        });
        hasher.write_str("automation_lanes");
        hasher.write_u64(lanes.len() as u64);
        for lane in lanes {
            let mut pts = lane.points.clone();
            pts.sort_by_key(|p| p.tick);
            let mut prev_before: Option<AutomationPoint> = None;
            let mut in_window: Vec<AutomationPoint> = Vec::new();
            let mut next_after: Option<AutomationPoint> = None;
            for pt in pts {
                if pt.tick < read_window.start_tick {
                    prev_before = Some(pt);
                } else if pt.tick < read_window.end_tick {
                    in_window.push(pt);
                } else if next_after.is_none() {
                    next_after = Some(pt);
                }
            }
            if prev_before.is_none() && in_window.is_empty() {
                continue;
            }
            hasher.write_str(&lane.lane_id);
            hasher.write_u64(lane.target_slot as u64);
            hasher.write_str(&lane.param_id);
            if let Some(pt) = prev_before {
                hasher.write_u8(1);
                hasher.write_u64(pt.tick);
                hasher.write_i64(pt.value_micros);
                hasher.write_u8(pt.curve.tag());
            } else {
                hasher.write_u8(0);
            }
            hasher.write_u64(in_window.len() as u64);
            for pt in in_window {
                hasher.write_u64(pt.tick);
                hasher.write_i64(pt.value_micros);
                hasher.write_u8(pt.curve.tag());
            }
            if let Some(pt) = next_after {
                hasher.write_u8(1);
                hasher.write_u64(pt.tick);
                hasher.write_i64(pt.value_micros);
                hasher.write_u8(pt.curve.tag());
            } else {
                hasher.write_u8(0);
            }
        }

        let mut sidechains: Vec<&SidechainSourceDep> = spec
            .sidechain_sources
            .iter()
            .filter(|sc| spec.is_slot_frozen(sc.target_slot))
            .collect();
        sidechains.sort_by(|a, b| {
            a.target_slot
                .cmp(&b.target_slot)
                .then_with(|| a.source_track_id.cmp(&b.source_track_id))
        });
        hasher.write_str("sidechain_sources");
        hasher.write_u64(sidechains.len() as u64);
        for sc in sidechains {
            let src_spec = self.track(&sc.source_track_id)?;
            hasher.write_str(&sc.source_track_id);
            hasher.write_u64(sc.target_slot as u64);
            hasher.write_i32(sc.send_level_millidb);
            hasher.write_bool(sc.pre_fader);
            hasher.write_u64(sc.preroll_ticks);
            hasher.write_u64(sc.tail_ticks);
            let sc_window = TickSpan {
                start_tick: read_window.start_tick.saturating_sub(sc.preroll_ticks),
                end_tick: read_window.end_tick.min(src_spec.total_ticks),
            };
            let src_segments = src_spec.overlapping_segments(sc_window);
            hasher.write_u64(src_segments.len() as u64);
            for src_seg in src_segments {
                hasher.write_u32(src_seg);
                let key = (sc.source_track_id.clone(), src_seg);
                if let Some(fp) = upstream_fingerprints.get(&key) {
                    hasher.write_u64(fp.hi);
                    hasher.write_u64(fp.lo);
                } else {
                    hasher.write_u64(0);
                    hasher.write_u64(0);
                }
            }
        }

        hasher.write_str("tempo_map");
        hasher.write_u32(self.tempo_map.sample_rate_hz);
        hasher.write_u16(self.tempo_map.ppq);
        if spec.is_tempo_sensitive() {
            hasher.write_bool(true);
            let pts = self.tempo_map.sorted_points();
            let relevant: Vec<TempoPoint> = pts
                .into_iter()
                .filter(|p| p.tick < read_window.end_tick)
                .collect();
            hasher.write_u64(relevant.len() as u64);
            for pt in relevant {
                hasher.write_u64(pt.tick);
                hasher.write_u32(pt.bpm_milli);
                hasher.write_bool(pt.ramp_to_next);
            }
        } else {
            hasher.write_bool(false);
        }

        Ok(hasher.finish())
    }

    pub fn compute_all_fingerprints(
        &self,
    ) -> Result<BTreeMap<(String, u32), DependencyFingerprint>, FreezeCacheError> {
        let order = self.topological_order()?;
        let mut results: BTreeMap<(String, u32), DependencyFingerprint> = BTreeMap::new();
        for track_id in order {
            let seg_count = self.track(&track_id)?.segment_count();
            for seg_idx in 0..seg_count {
                let fp = self.compute_segment_fingerprint(&track_id, seg_idx, &results)?;
                results.insert((track_id.clone(), seg_idx), fp);
            }
        }
        Ok(results)
    }

    pub fn propagate_dirty_spans(
        &self,
        changes: &[InvalidationChange],
    ) -> Result<BTreeMap<String, TrackInvalidationSummary>, FreezeCacheError> {
        let order = self.topological_order()?;
        let mut raw_dirty: BTreeMap<String, Vec<TickSpan>> = BTreeMap::new();
        let mut propagated_flags: BTreeMap<String, bool> = BTreeMap::new();

        for change in changes {
            match change {
                InvalidationChange::MidiClipChanged { track_id, span }
                | InvalidationChange::AudioClipChanged { track_id, span } => {
                    let spec = self.track(track_id)?;
                    let expanded = span.expand_with_margin(
                        spec.preroll_ticks,
                        spec.effective_tail_ticks(),
                        spec.total_ticks,
                    );
                    raw_dirty
                        .entry(track_id.clone())
                        .or_default()
                        .push(expanded);
                }
                InvalidationChange::AutomationChanged {
                    track_id,
                    slot_index,
                    span,
                } => {
                    let spec = self.track(track_id)?;
                    if !spec.is_slot_frozen(*slot_index) {
                        continue;
                    }
                    let expanded = span.expand_with_margin(
                        spec.preroll_ticks,
                        spec.effective_tail_ticks(),
                        spec.total_ticks,
                    );
                    raw_dirty
                        .entry(track_id.clone())
                        .or_default()
                        .push(expanded);
                }
                InvalidationChange::PluginParamChanged {
                    track_id,
                    slot_index,
                    affected_span,
                } => {
                    let spec = self.track(track_id)?;
                    if !spec.is_slot_frozen(*slot_index) {
                        continue;
                    }
                    let base_span = match affected_span {
                        Some(s) => *s,
                        None => TickSpan::new(0, spec.total_ticks)?,
                    };
                    let expanded = base_span.expand_with_margin(
                        spec.preroll_ticks,
                        spec.effective_tail_ticks(),
                        spec.total_ticks,
                    );
                    raw_dirty
                        .entry(track_id.clone())
                        .or_default()
                        .push(expanded);
                }
                InvalidationChange::PluginChainChanged { track_id } => {
                    let spec = self.track(track_id)?;
                    let full = TickSpan::new(0, spec.total_ticks)?;
                    raw_dirty.entry(track_id.clone()).or_default().push(full);
                }
                InvalidationChange::SidechainRoutingChanged {
                    target_track_id,
                    source_track_id,
                } => {
                    let _ = self.track(source_track_id)?;
                    let target_spec = self.track(target_track_id)?;
                    let full = TickSpan::new(0, target_spec.total_ticks)?;
                    raw_dirty
                        .entry(target_track_id.clone())
                        .or_default()
                        .push(full);
                }
                InvalidationChange::TempoMapChanged { span } => {
                    for (track_id, spec) in &self.tracks {
                        if !spec.is_tempo_sensitive() {
                            continue;
                        }
                        if span.start_tick >= spec.total_ticks {
                            continue;
                        }
                        let from_change_to_end = TickSpan::new(span.start_tick, spec.total_ticks)?;
                        raw_dirty
                            .entry(track_id.clone())
                            .or_default()
                            .push(from_change_to_end);
                    }
                }
            }
        }

        for track_id in &order {
            let Some(current_spans) = raw_dirty.get(track_id).cloned() else {
                continue;
            };
            let merged_current = TickSpan::coalesce_spans(&current_spans);
            raw_dirty.insert(track_id.clone(), merged_current.clone());
            let dependents = self.downstream_dependents(track_id)?;
            for (target_id, sc_links) in dependents {
                let target_spec = self.track(&target_id)?;
                let mut extra_preroll = target_spec.preroll_ticks;
                let mut extra_tail = target_spec.effective_tail_ticks();
                for sc in sc_links {
                    extra_preroll = extra_preroll.saturating_add(sc.preroll_ticks);
                    extra_tail = extra_tail.saturating_add(sc.tail_ticks);
                }
                for span in &merged_current {
                    if span.start_tick >= target_spec.total_ticks {
                        continue;
                    }
                    let clamped_end = span.end_tick.min(target_spec.total_ticks);
                    if clamped_end <= span.start_tick {
                        continue;
                    }
                    let clamped = TickSpan::new(span.start_tick, clamped_end)?;
                    let propagated = clamped.expand_with_margin(
                        extra_preroll,
                        extra_tail,
                        target_spec.total_ticks,
                    );
                    raw_dirty
                        .entry(target_id.clone())
                        .or_default()
                        .push(propagated);
                    propagated_flags.insert(target_id.clone(), true);
                }
            }
        }

        let mut summaries = BTreeMap::new();
        for (track_id, spans) in raw_dirty {
            let spec = self.track(&track_id)?;
            let coalesced = TickSpan::coalesce_spans(&spans);
            let mut affected_segments = BTreeSet::new();
            for span in &coalesced {
                for seg in spec.overlapping_segments(*span) {
                    affected_segments.insert(seg);
                }
            }
            if !affected_segments.is_empty() {
                summaries.insert(
                    track_id.clone(),
                    TrackInvalidationSummary {
                        track_id: track_id.clone(),
                        dirty_spans: coalesced,
                        affected_segments,
                        propagated_from_upstream: matches!(
                            propagated_flags.get(&track_id),
                            Some(true)
                        ),
                    },
                );
            }
        }

        Ok(summaries)
    }

    pub fn plan_incremental_rerender(
        &self,
        changes: &[InvalidationChange],
        cached_fingerprints: &BTreeMap<(String, u32), DependencyFingerprint>,
    ) -> Result<RerenderPlan, FreezeCacheError> {
        let order = self.topological_order()?;
        let summaries = self.propagate_dirty_spans(changes)?;
        let fresh_fingerprints = self.compute_all_fingerprints()?;

        let mut ordered_tasks = Vec::new();
        let mut total_candidate_segments = 0usize;
        let mut skipped_unchanged_segments = 0usize;
        let mut estimated_render_ticks = 0u64;

        for track_id in order {
            let Some(summary) = summaries.get(&track_id) else {
                continue;
            };
            let spec = self.track(&track_id)?;
            for &seg_idx in &summary.affected_segments {
                total_candidate_segments += 1;
                let key = (track_id.clone(), seg_idx);
                let target_fp = match fresh_fingerprints.get(&key) {
                    Some(fp) => *fp,
                    None => {
                        return Err(FreezeCacheError::SegmentOutOfRange {
                            track_id: track_id.clone(),
                            segment_index: seg_idx,
                            segment_count: spec.segment_count(),
                        });
                    }
                };
                if cached_fingerprints.get(&key).copied() == Some(target_fp) {
                    skipped_unchanged_segments += 1;
                    continue;
                }
                let span = spec.segment_span(seg_idx)?;
                let reason_count = summary
                    .dirty_spans
                    .iter()
                    .filter(|dirty| dirty.intersects(span))
                    .count()
                    .max(1);
                estimated_render_ticks = estimated_render_ticks.saturating_add(span.len_ticks());
                ordered_tasks.push(SegmentRenderTask {
                    track_id: track_id.clone(),
                    segment_index: seg_idx,
                    span,
                    target_fingerprint: target_fp,
                    reason_count,
                });
            }
        }

        let total_segments: usize = self
            .tracks
            .values()
            .map(|spec| spec.segment_count() as usize)
            .sum();
        let rendered_count = ordered_tasks.len();
        let cache_hit_ratio_bps = if total_segments == 0 {
            10_000
        } else {
            let reused = total_segments.saturating_sub(rendered_count);
            let ratio = match (reused as u64)
                .saturating_mul(10_000)
                .checked_div(total_segments as u64)
            {
                Some(v) => v,
                None => 10_000,
            };
            match u16::try_from(ratio) {
                Ok(v) => v,
                Err(_) => 10_000,
            }
        };

        Ok(RerenderPlan {
            ordered_tasks,
            track_summaries: summaries,
            total_candidate_segments,
            skipped_unchanged_segments,
            estimated_render_ticks,
            cache_hit_ratio_bps,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CachedSegmentEntry {
    pub segment_index: u32,
    pub span: TickSpan,
    pub fingerprint: DependencyFingerprint,
    pub rendered_generation: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackResolution {
    CacheHit {
        segment_index: u32,
        rendered_generation: u64,
    },
    CacheStaleNeedsRerender {
        segment_index: u32,
    },
    RealtimeRequired,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrackFreezeState {
    Unfrozen,
    Freezing {
        target_generation: u64,
        pending_segments: BTreeSet<u32>,
        completed_segments: BTreeMap<u32, CachedSegmentEntry>,
    },
    Frozen {
        generation: u64,
        cached_segments: BTreeMap<u32, CachedSegmentEntry>,
    },
    PartiallyStale {
        generation: u64,
        cached_segments: BTreeMap<u32, CachedSegmentEntry>,
        stale_segments: BTreeSet<u32>,
        dirty_spans: Vec<TickSpan>,
    },
    Rerendering {
        base_generation: u64,
        target_generation: u64,
        cached_segments: BTreeMap<u32, CachedSegmentEntry>,
        pending_segments: BTreeSet<u32>,
        completed_segments: BTreeMap<u32, CachedSegmentEntry>,
    },
    Unfreezing {
        previous_generation: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackFreezeStateMachine {
    track_id: String,
    segment_count: u32,
    next_generation: u64,
    state: TrackFreezeState,
}

impl TrackFreezeStateMachine {
    pub fn new(track_id: impl Into<String>, segment_count: u32) -> Result<Self, FreezeCacheError> {
        let track_id = track_id.into();
        if track_id.trim().is_empty() {
            return Err(FreezeCacheError::EmptyIdentifier { field: "track_id" });
        }
        if segment_count == 0 {
            return Err(FreezeCacheError::InvalidTrackDuration {
                track_id,
                total_ticks: 0,
            });
        }
        Ok(Self {
            track_id,
            segment_count,
            next_generation: 1,
            state: TrackFreezeState::Unfrozen,
        })
    }

    pub fn track_id(&self) -> &str {
        &self.track_id
    }

    pub fn state(&self) -> &TrackFreezeState {
        &self.state
    }

    pub fn state_label(&self) -> &'static str {
        match &self.state {
            TrackFreezeState::Unfrozen => "未冻结",
            TrackFreezeState::Freezing { .. } => "冻结渲染中",
            TrackFreezeState::Frozen { .. } => "已冻结",
            TrackFreezeState::PartiallyStale { .. } => "局部失效",
            TrackFreezeState::Rerendering { .. } => "增量重渲染中",
            TrackFreezeState::Unfreezing { .. } => "解冻释放中",
        }
    }

    pub fn cached_fingerprints(&self) -> BTreeMap<(String, u32), DependencyFingerprint> {
        let mut map = BTreeMap::new();
        let entries = match &self.state {
            TrackFreezeState::Frozen {
                cached_segments, ..
            }
            | TrackFreezeState::PartiallyStale {
                cached_segments, ..
            }
            | TrackFreezeState::Rerendering {
                cached_segments, ..
            } => Some(cached_segments),
            TrackFreezeState::Freezing {
                completed_segments, ..
            } => Some(completed_segments),
            TrackFreezeState::Unfrozen | TrackFreezeState::Unfreezing { .. } => None,
        };
        if let Some(cached) = entries {
            for (&seg_idx, entry) in cached {
                map.insert((self.track_id.clone(), seg_idx), entry.fingerprint);
            }
        }
        map
    }

    pub fn begin_freeze(&mut self) -> Result<u64, FreezeCacheError> {
        if !matches!(self.state, TrackFreezeState::Unfrozen) {
            return Err(FreezeCacheError::InvalidStateTransition {
                track_id: self.track_id.clone(),
                from_state: self.state_label(),
                action: "开始全量冻结",
            });
        }
        let target_generation = self.next_generation;
        self.next_generation = self.next_generation.saturating_add(1);
        let pending_segments: BTreeSet<u32> = (0..self.segment_count).collect();
        self.state = TrackFreezeState::Freezing {
            target_generation,
            pending_segments,
            completed_segments: BTreeMap::new(),
        };
        Ok(target_generation)
    }

    pub fn complete_segment(
        &mut self,
        entry: CachedSegmentEntry,
    ) -> Result<bool, FreezeCacheError> {
        if entry.segment_index >= self.segment_count {
            return Err(FreezeCacheError::SegmentOutOfRange {
                track_id: self.track_id.clone(),
                segment_index: entry.segment_index,
                segment_count: self.segment_count,
            });
        }
        match &mut self.state {
            TrackFreezeState::Freezing {
                target_generation,
                pending_segments,
                completed_segments,
            } => {
                if !pending_segments.remove(&entry.segment_index) {
                    return Err(FreezeCacheError::SegmentNotPending {
                        track_id: self.track_id.clone(),
                        segment_index: entry.segment_index,
                    });
                }
                let mut updated_entry = entry;
                updated_entry.rendered_generation = *target_generation;
                completed_segments.insert(entry.segment_index, updated_entry);
                if pending_segments.is_empty() {
                    let generation = *target_generation;
                    let cached_segments = std::mem::take(completed_segments);
                    self.state = TrackFreezeState::Frozen {
                        generation,
                        cached_segments,
                    };
                    return Ok(true);
                }
                Ok(false)
            }
            TrackFreezeState::Rerendering {
                target_generation,
                cached_segments,
                pending_segments,
                completed_segments,
                ..
            } => {
                if !pending_segments.remove(&entry.segment_index) {
                    return Err(FreezeCacheError::SegmentNotPending {
                        track_id: self.track_id.clone(),
                        segment_index: entry.segment_index,
                    });
                }
                let mut updated_entry = entry;
                updated_entry.rendered_generation = *target_generation;
                completed_segments.insert(entry.segment_index, updated_entry);
                if pending_segments.is_empty() {
                    let generation = *target_generation;
                    let mut merged = std::mem::take(cached_segments);
                    let newly_done = std::mem::take(completed_segments);
                    for (idx, item) in newly_done {
                        merged.insert(idx, item);
                    }
                    self.state = TrackFreezeState::Frozen {
                        generation,
                        cached_segments: merged,
                    };
                    return Ok(true);
                }
                Ok(false)
            }
            _ => Err(FreezeCacheError::InvalidStateTransition {
                track_id: self.track_id.clone(),
                from_state: self.state_label(),
                action: "提交切片渲染结果",
            }),
        }
    }

    pub fn cancel_freeze(&mut self) -> Result<(), FreezeCacheError> {
        if !matches!(self.state, TrackFreezeState::Freezing { .. }) {
            return Err(FreezeCacheError::InvalidStateTransition {
                track_id: self.track_id.clone(),
                from_state: self.state_label(),
                action: "取消冻结",
            });
        }
        self.state = TrackFreezeState::Unfrozen;
        Ok(())
    }

    pub fn apply_invalidation(
        &mut self,
        dirty_spans: Vec<TickSpan>,
        stale_segments: BTreeSet<u32>,
    ) -> Result<(), FreezeCacheError> {
        for &seg in &stale_segments {
            if seg >= self.segment_count {
                return Err(FreezeCacheError::SegmentOutOfRange {
                    track_id: self.track_id.clone(),
                    segment_index: seg,
                    segment_count: self.segment_count,
                });
            }
        }
        if stale_segments.is_empty() {
            return Ok(());
        }
        let coalesced_spans = TickSpan::coalesce_spans(&dirty_spans);
        let prev_state = std::mem::replace(&mut self.state, TrackFreezeState::Unfrozen);
        match prev_state {
            TrackFreezeState::Frozen {
                generation,
                cached_segments,
            } => {
                self.state = TrackFreezeState::PartiallyStale {
                    generation,
                    cached_segments,
                    stale_segments,
                    dirty_spans: coalesced_spans,
                };
                Ok(())
            }
            TrackFreezeState::PartiallyStale {
                generation,
                cached_segments,
                stale_segments: mut existing_stale,
                dirty_spans: mut existing_spans,
            } => {
                existing_stale.extend(stale_segments);
                existing_spans.extend(coalesced_spans);
                self.state = TrackFreezeState::PartiallyStale {
                    generation,
                    cached_segments,
                    stale_segments: existing_stale,
                    dirty_spans: TickSpan::coalesce_spans(&existing_spans),
                };
                Ok(())
            }
            other => {
                self.state = other;
                Err(FreezeCacheError::InvalidStateTransition {
                    track_id: self.track_id.clone(),
                    from_state: self.state_label(),
                    action: "标记局部失效",
                })
            }
        }
    }

    pub fn begin_incremental_rerender(&mut self) -> Result<u64, FreezeCacheError> {
        let prev_state = std::mem::replace(&mut self.state, TrackFreezeState::Unfrozen);
        match prev_state {
            TrackFreezeState::PartiallyStale {
                generation,
                cached_segments,
                stale_segments,
                dirty_spans,
            } => {
                if stale_segments.is_empty() {
                    self.state = TrackFreezeState::PartiallyStale {
                        generation,
                        cached_segments,
                        stale_segments,
                        dirty_spans,
                    };
                    return Err(FreezeCacheError::EmptyRerenderSet {
                        track_id: self.track_id.clone(),
                    });
                }
                let target_generation = self.next_generation;
                self.next_generation = self.next_generation.saturating_add(1);
                self.state = TrackFreezeState::Rerendering {
                    base_generation: generation,
                    target_generation,
                    cached_segments,
                    pending_segments: stale_segments,
                    completed_segments: BTreeMap::new(),
                };
                Ok(target_generation)
            }
            other => {
                self.state = other;
                Err(FreezeCacheError::InvalidStateTransition {
                    track_id: self.track_id.clone(),
                    from_state: self.state_label(),
                    action: "启动增量重渲染",
                })
            }
        }
    }

    pub fn cancel_rerender(&mut self) -> Result<(), FreezeCacheError> {
        let prev_state = std::mem::replace(&mut self.state, TrackFreezeState::Unfrozen);
        match prev_state {
            TrackFreezeState::Rerendering {
                base_generation,
                cached_segments,
                mut pending_segments,
                completed_segments,
                ..
            } => {
                for seg_idx in completed_segments.keys() {
                    pending_segments.insert(*seg_idx);
                }
                self.state = TrackFreezeState::PartiallyStale {
                    generation: base_generation,
                    cached_segments,
                    stale_segments: pending_segments,
                    dirty_spans: Vec::new(),
                };
                Ok(())
            }
            other => {
                self.state = other;
                Err(FreezeCacheError::InvalidStateTransition {
                    track_id: self.track_id.clone(),
                    from_state: self.state_label(),
                    action: "取消增量重渲染",
                })
            }
        }
    }

    pub fn begin_unfreeze(&mut self) -> Result<(), FreezeCacheError> {
        let previous_generation = match &self.state {
            TrackFreezeState::Frozen { generation, .. }
            | TrackFreezeState::PartiallyStale { generation, .. } => *generation,
            TrackFreezeState::Rerendering {
                base_generation, ..
            } => *base_generation,
            _ => {
                return Err(FreezeCacheError::InvalidStateTransition {
                    track_id: self.track_id.clone(),
                    from_state: self.state_label(),
                    action: "开始解冻",
                });
            }
        };
        self.state = TrackFreezeState::Unfreezing {
            previous_generation,
        };
        Ok(())
    }

    pub fn finish_unfreeze(&mut self) -> Result<(), FreezeCacheError> {
        if !matches!(self.state, TrackFreezeState::Unfreezing { .. }) {
            return Err(FreezeCacheError::InvalidStateTransition {
                track_id: self.track_id.clone(),
                from_state: self.state_label(),
                action: "完成解冻",
            });
        }
        self.state = TrackFreezeState::Unfrozen;
        Ok(())
    }

    pub fn resolve_playback(
        &self,
        segment_index: u32,
        target_fingerprint: DependencyFingerprint,
    ) -> Result<PlaybackResolution, FreezeCacheError> {
        if segment_index >= self.segment_count {
            return Err(FreezeCacheError::SegmentOutOfRange {
                track_id: self.track_id.clone(),
                segment_index,
                segment_count: self.segment_count,
            });
        }
        match &self.state {
            TrackFreezeState::Unfrozen
            | TrackFreezeState::Freezing { .. }
            | TrackFreezeState::Unfreezing { .. } => Ok(PlaybackResolution::RealtimeRequired),
            TrackFreezeState::Frozen {
                cached_segments, ..
            } => match cached_segments.get(&segment_index) {
                Some(entry) if entry.fingerprint == target_fingerprint => {
                    Ok(PlaybackResolution::CacheHit {
                        segment_index,
                        rendered_generation: entry.rendered_generation,
                    })
                }
                _ => Ok(PlaybackResolution::CacheStaleNeedsRerender { segment_index }),
            },
            TrackFreezeState::PartiallyStale {
                cached_segments,
                stale_segments,
                ..
            } => {
                if stale_segments.contains(&segment_index) {
                    return Ok(PlaybackResolution::CacheStaleNeedsRerender { segment_index });
                }
                match cached_segments.get(&segment_index) {
                    Some(entry) if entry.fingerprint == target_fingerprint => {
                        Ok(PlaybackResolution::CacheHit {
                            segment_index,
                            rendered_generation: entry.rendered_generation,
                        })
                    }
                    _ => Ok(PlaybackResolution::CacheStaleNeedsRerender { segment_index }),
                }
            }
            TrackFreezeState::Rerendering {
                cached_segments,
                pending_segments,
                completed_segments,
                ..
            } => {
                if pending_segments.contains(&segment_index) {
                    return Ok(PlaybackResolution::CacheStaleNeedsRerender { segment_index });
                }
                if let Some(entry) = completed_segments.get(&segment_index) {
                    if entry.fingerprint == target_fingerprint {
                        return Ok(PlaybackResolution::CacheHit {
                            segment_index,
                            rendered_generation: entry.rendered_generation,
                        });
                    }
                }
                match cached_segments.get(&segment_index) {
                    Some(entry) if entry.fingerprint == target_fingerprint => {
                        Ok(PlaybackResolution::CacheHit {
                            segment_index,
                            rendered_generation: entry.rendered_generation,
                        })
                    }
                    _ => Ok(PlaybackResolution::CacheStaleNeedsRerender { segment_index }),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
