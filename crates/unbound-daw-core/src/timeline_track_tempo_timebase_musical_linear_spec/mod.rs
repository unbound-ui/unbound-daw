use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MILLIS_PER_MINUTE: u128 = 60_000;
const MIN_BPM_MILLI: u32 = 20_000;
const MAX_BPM_MILLI: u32 = 400_000;
const DEFAULT_MAX_UNDO_DEPTH: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TempoNodeId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum TimebaseMode {
    #[default]
    Musical,
    Linear,
}

impl TimebaseMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Musical => "音乐时间基准",
            Self::Linear => "线性时间基准",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum ClipAnchorMode {
    #[default]
    InheritTrack,
    ForceMusical,
    ForceLinear,
}

impl ClipAnchorMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::InheritTrack => "跟随音轨基准",
            Self::ForceMusical => "强制音乐基准",
            Self::ForceLinear => "强制线性基准",
        }
    }

    pub fn resolve(self, track_mode: TimebaseMode) -> TimebaseMode {
        match self {
            Self::InheritTrack => track_mode,
            Self::ForceMusical => TimebaseMode::Musical,
            Self::ForceLinear => TimebaseMode::Linear,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum ClipStretchPolicy {
    #[default]
    PreserveSourceDuration,
    FollowTimebaseStretch,
}

impl ClipStretchPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PreserveSourceDuration => "保持源时长",
            Self::FollowTimebaseStretch => "随基准重锚定起止",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum TempoCurveKind {
    #[default]
    Step,
    LinearRamp,
}

impl TempoCurveKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Step => "阶跃变速",
            Self::LinearRamp => "线性渐变变速",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum RoundingStrategy {
    Floor,
    #[default]
    Nearest,
    Ceil,
}

impl RoundingStrategy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Floor => "向下取整",
            Self::Nearest => "四舍五入",
            Self::Ceil => "向上取整",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrackTimebaseError {
    InvalidSampleRate(u32),
    InvalidPpq(u64),
    InvalidBpmMilli(u32),
    EmptyTempoMap,
    TempoMapMissingZeroTick,
    CannotRemoveZeroTempoNode,
    TempoNodeNotFound(u64),
    TrackAlreadyExists(TrackId),
    TrackNotFound(TrackId),
    TrackLocked(TrackId),
    ClipAlreadyExists(ClipId),
    ClipNotFound(ClipId),
    InvalidClipTickRange { start: u64, end: u64 },
    InvalidClipSampleRange { start: u64, end: u64 },
    InvalidTempoRegion { start: u64, end: u64 },
    ArithmeticOverflow,
    NonFiniteCalculation,
    NothingToUndo,
    NothingToRedo,
    InvalidUndoDepth(usize),
}

impl fmt::Display for TrackTimebaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(rate) => {
                write!(f, "采样率必须大于零，当前值为 {rate}")
            }
            Self::InvalidPpq(ppq) => {
                write!(f, "每四分音符刻度数必须大于零，当前值为 {ppq}")
            }
            Self::InvalidBpmMilli(bpm) => {
                write!(
                    f,
                    "速度值 {bpm} 超出允许范围（{MIN_BPM_MILLI} 至 {MAX_BPM_MILLI} 毫拍每分）"
                )
            }
            Self::EmptyTempoMap => f.write_str("速度映射不能为空"),
            Self::TempoMapMissingZeroTick => f.write_str("速度映射必须包含零刻度起始节点"),
            Self::CannotRemoveZeroTempoNode => f.write_str("禁止删除零刻度起始速度节点"),
            Self::TempoNodeNotFound(tick) => write!(f, "找不到刻度 {tick} 处的速度节点"),
            Self::TrackAlreadyExists(id) => write!(f, "音轨编号 {} 已存在", id.0),
            Self::TrackNotFound(id) => write!(f, "找不到音轨编号 {}", id.0),
            Self::TrackLocked(id) => write!(f, "音轨编号 {} 已锁定，无法修改基准或重锚定", id.0),
            Self::ClipAlreadyExists(id) => write!(f, "片段编号 {} 已存在", id.0),
            Self::ClipNotFound(id) => write!(f, "找不到片段编号 {}", id.0),
            Self::InvalidClipTickRange { start, end } => {
                write!(f, "片段刻度区间无效：起点 {start} 必须小于终点 {end}")
            }
            Self::InvalidClipSampleRange { start, end } => {
                write!(f, "片段采样区间无效：起点 {start} 必须小于终点 {end}")
            }
            Self::InvalidTempoRegion { start, end } => {
                write!(f, "变速区间无效：起点 {start} 必须小于终点 {end}")
            }
            Self::ArithmeticOverflow => f.write_str("时间基准换算发生整数溢出"),
            Self::NonFiniteCalculation => f.write_str("变速积分换算产生非有限数值"),
            Self::NothingToUndo => f.write_str("没有可撤销的速度变更记录"),
            Self::NothingToRedo => f.write_str("没有可重做的速度变更记录"),
            Self::InvalidUndoDepth(depth) => write!(f, "撤销栈深度必须大于零，当前值为 {depth}"),
        }
    }
}

impl std::error::Error for TrackTimebaseError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TempoNode {
    pub id: TempoNodeId,
    pub tick: u64,
    pub bpm_milli: u32,
    pub curve: TempoCurveKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TempoMap {
    nodes: BTreeMap<u64, TempoNode>,
    next_node_id: u64,
}

impl TempoMap {
    pub fn constant(bpm_milli: u32) -> Result<Self, TrackTimebaseError> {
        validate_bpm_milli(bpm_milli)?;
        let mut nodes = BTreeMap::new();
        nodes.insert(
            0,
            TempoNode {
                id: TempoNodeId(1),
                tick: 0,
                bpm_milli,
                curve: TempoCurveKind::Step,
            },
        );
        Ok(Self {
            nodes,
            next_node_id: 2,
        })
    }

    pub fn from_nodes(
        raw_nodes: Vec<(u64, u32, TempoCurveKind)>,
    ) -> Result<Self, TrackTimebaseError> {
        if raw_nodes.is_empty() {
            return Err(TrackTimebaseError::EmptyTempoMap);
        }
        let mut nodes = BTreeMap::new();
        let mut next_id: u64 = 1;
        for (tick, bpm_milli, curve) in raw_nodes {
            validate_bpm_milli(bpm_milli)?;
            nodes.insert(
                tick,
                TempoNode {
                    id: TempoNodeId(next_id),
                    tick,
                    bpm_milli,
                    curve,
                },
            );
            next_id = next_id
                .checked_add(1)
                .ok_or(TrackTimebaseError::ArithmeticOverflow)?;
        }
        let map = Self {
            nodes,
            next_node_id: next_id,
        };
        map.validate()?;
        Ok(map)
    }

    pub fn validate(&self) -> Result<(), TrackTimebaseError> {
        if self.nodes.is_empty() {
            return Err(TrackTimebaseError::EmptyTempoMap);
        }
        if !self.nodes.contains_key(&0) {
            return Err(TrackTimebaseError::TempoMapMissingZeroTick);
        }
        for node in self.nodes.values() {
            validate_bpm_milli(node.bpm_milli)?;
        }
        Ok(())
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn nodes(&self) -> &BTreeMap<u64, TempoNode> {
        &self.nodes
    }

    pub fn set_node(
        &mut self,
        tick: u64,
        bpm_milli: u32,
        curve: TempoCurveKind,
    ) -> Result<TempoNode, TrackTimebaseError> {
        validate_bpm_milli(bpm_milli)?;
        let id = if let Some(existing) = self.nodes.get(&tick) {
            existing.id
        } else {
            let assigned = TempoNodeId(self.next_node_id);
            self.next_node_id = self
                .next_node_id
                .checked_add(1)
                .ok_or(TrackTimebaseError::ArithmeticOverflow)?;
            assigned
        };
        let node = TempoNode {
            id,
            tick,
            bpm_milli,
            curve,
        };
        self.nodes.insert(tick, node.clone());
        Ok(node)
    }

    pub fn remove_node(&mut self, tick: u64) -> Result<TempoNode, TrackTimebaseError> {
        if tick == 0 {
            return Err(TrackTimebaseError::CannotRemoveZeroTempoNode);
        }
        self.nodes
            .remove(&tick)
            .ok_or(TrackTimebaseError::TempoNodeNotFound(tick))
    }

    pub fn scale_region_bpm(
        &mut self,
        start_tick: u64,
        end_tick: u64,
        ratio_num: u64,
        ratio_den: u64,
    ) -> Result<usize, TrackTimebaseError> {
        if start_tick >= end_tick || ratio_num == 0 || ratio_den == 0 {
            return Err(TrackTimebaseError::InvalidTempoRegion {
                start: start_tick,
                end: end_tick,
            });
        }
        let target_ticks: Vec<u64> = self
            .nodes
            .range(start_tick..end_tick)
            .map(|(tick, _)| *tick)
            .collect();
        let mut updated = 0usize;
        for tick in target_ticks {
            if let Some(node) = self.nodes.get_mut(&tick) {
                let scaled = u128::from(node.bpm_milli)
                    .checked_mul(u128::from(ratio_num))
                    .ok_or(TrackTimebaseError::ArithmeticOverflow)?
                    / u128::from(ratio_den);
                let clamped = scaled.clamp(u128::from(MIN_BPM_MILLI), u128::from(MAX_BPM_MILLI));
                let bpm_u32 =
                    u32::try_from(clamped).map_err(|_| TrackTimebaseError::ArithmeticOverflow)?;
                node.bpm_milli = bpm_u32;
                updated += 1;
            }
        }
        Ok(updated)
    }

    pub fn bpm_milli_at_tick(&self, tick: u64) -> Result<u32, TrackTimebaseError> {
        self.validate()?;
        let Some((&seg_start, start_node)) = self.nodes.range(..=tick).next_back() else {
            return Err(TrackTimebaseError::TempoMapMissingZeroTick);
        };
        if seg_start == tick {
            return Ok(start_node.bpm_milli);
        }
        match start_node.curve {
            TempoCurveKind::Step => Ok(start_node.bpm_milli),
            TempoCurveKind::LinearRamp => {
                if let Some((&seg_end, end_node)) = self.nodes.range((seg_start + 1)..).next() {
                    let span = seg_end.saturating_sub(seg_start);
                    if span == 0 {
                        return Ok(start_node.bpm_milli);
                    }
                    let offset = tick.saturating_sub(seg_start).min(span);
                    let b0 = f64::from(start_node.bpm_milli);
                    let b1 = f64::from(end_node.bpm_milli);
                    let t = (offset as f64) / (span as f64);
                    let val = b0 + (b1 - b0) * t;
                    if !val.is_finite() {
                        return Err(TrackTimebaseError::NonFiniteCalculation);
                    }
                    let rounded = val
                        .round()
                        .clamp(f64::from(MIN_BPM_MILLI), f64::from(MAX_BPM_MILLI));
                    Ok(rounded as u32)
                } else {
                    Ok(start_node.bpm_milli)
                }
            }
        }
    }

    pub fn tick_to_sample(
        &self,
        tick: u64,
        sample_rate: u32,
        ppq: u64,
        rounding: RoundingStrategy,
    ) -> Result<u64, TrackTimebaseError> {
        validate_sample_rate(sample_rate)?;
        validate_ppq(ppq)?;
        self.validate()?;
        if tick == 0 {
            return Ok(0);
        }

        let ordered: Vec<&TempoNode> = self.nodes.values().collect();
        let mut total_samples_f64 = 0.0f64;
        let mut all_step = true;
        let mut exact_num_sum = 0u128;

        for idx in 0..ordered.len() {
            let curr = ordered[idx];
            if curr.tick >= tick {
                break;
            }
            let next_node = ordered.get(idx + 1).copied();
            let seg_end = next_node.map_or(tick, |n| n.tick.min(tick));
            let delta_ticks = seg_end.saturating_sub(curr.tick);
            if delta_ticks == 0 {
                continue;
            }

            if curr.curve == TempoCurveKind::LinearRamp
                && let Some(end_node) = next_node
                && end_node.bpm_milli != curr.bpm_milli
            {
                all_step = false;
                let seg_span = end_node.tick.saturating_sub(curr.tick);
                let b0 = f64::from(curr.bpm_milli) / 1000.0;
                let b1 = f64::from(end_node.bpm_milli) / 1000.0;
                let frac = (delta_ticks as f64) / (seg_span as f64);
                let b_sub_end = b0 + (b1 - b0) * frac;
                let beats = (delta_ticks as f64) / (ppq as f64);
                let seconds = 60.0 * beats * (b_sub_end / b0).ln() / (b_sub_end - b0);
                if !seconds.is_finite() || seconds < 0.0 {
                    return Err(TrackTimebaseError::NonFiniteCalculation);
                }
                total_samples_f64 += seconds * f64::from(sample_rate);
            } else {
                let seg_samples =
                    ticks_to_samples_f64(delta_ticks, curr.bpm_milli, sample_rate, ppq)?;
                total_samples_f64 += seg_samples;
                if all_step && ordered.len() == 1 {
                    let num = u128::from(delta_ticks)
                        .checked_mul(MILLIS_PER_MINUTE)
                        .and_then(|v| v.checked_mul(u128::from(sample_rate)))
                        .ok_or(TrackTimebaseError::ArithmeticOverflow)?;
                    exact_num_sum = num;
                }
            }
        }

        if all_step && ordered.len() == 1 {
            let den = u128::from(ppq)
                .checked_mul(u128::from(ordered[0].bpm_milli))
                .ok_or(TrackTimebaseError::ArithmeticOverflow)?;
            return div_rounded_u64(exact_num_sum, den, rounding);
        }

        round_f64_to_u64(total_samples_f64, rounding)
    }

    pub fn sample_to_tick(
        &self,
        sample: u64,
        sample_rate: u32,
        ppq: u64,
        rounding: RoundingStrategy,
    ) -> Result<u64, TrackTimebaseError> {
        validate_sample_rate(sample_rate)?;
        validate_ppq(ppq)?;
        self.validate()?;
        if sample == 0 {
            return Ok(0);
        }

        let ordered: Vec<&TempoNode> = self.nodes.values().collect();
        if ordered.len() == 1 {
            let num = u128::from(sample)
                .checked_mul(u128::from(ppq))
                .and_then(|v| v.checked_mul(u128::from(ordered[0].bpm_milli)))
                .ok_or(TrackTimebaseError::ArithmeticOverflow)?;
            let den = MILLIS_PER_MINUTE
                .checked_mul(u128::from(sample_rate))
                .ok_or(TrackTimebaseError::ArithmeticOverflow)?;
            return div_rounded_u64(num, den, rounding);
        }

        let mut remaining_samples = sample as f64;
        for idx in 0..ordered.len() {
            let curr = ordered[idx];
            let next_node = ordered.get(idx + 1).copied();
            match next_node {
                Some(end_node) => {
                    let seg_ticks = end_node.tick.saturating_sub(curr.tick);
                    if seg_ticks == 0 {
                        continue;
                    }
                    let is_ramp = curr.curve == TempoCurveKind::LinearRamp
                        && end_node.bpm_milli != curr.bpm_milli;
                    let seg_samples = if is_ramp {
                        let b0 = f64::from(curr.bpm_milli) / 1000.0;
                        let b1 = f64::from(end_node.bpm_milli) / 1000.0;
                        let beats = (seg_ticks as f64) / (ppq as f64);
                        let seconds = 60.0 * beats * (b1 / b0).ln() / (b1 - b0);
                        if !seconds.is_finite() || seconds < 0.0 {
                            return Err(TrackTimebaseError::NonFiniteCalculation);
                        }
                        seconds * f64::from(sample_rate)
                    } else {
                        ticks_to_samples_f64(seg_ticks, curr.bpm_milli, sample_rate, ppq)?
                    };

                    if remaining_samples <= seg_samples {
                        let elapsed_seconds = remaining_samples / f64::from(sample_rate);
                        let sub_ticks = if is_ramp {
                            let b0 = f64::from(curr.bpm_milli) / 1000.0;
                            let b1 = f64::from(end_node.bpm_milli) / 1000.0;
                            let beats = (seg_ticks as f64) / (ppq as f64);
                            let k = (b1 - b0) / beats;
                            let b_at = b0 * (elapsed_seconds * k / 60.0).exp();
                            ((b_at - b0) / k) * (ppq as f64)
                        } else {
                            let bpm = f64::from(curr.bpm_milli) / 1000.0;
                            elapsed_seconds * bpm / 60.0 * (ppq as f64)
                        };
                        let total = (curr.tick as f64) + sub_ticks.clamp(0.0, seg_ticks as f64);
                        return round_f64_to_u64(total, rounding);
                    }
                    remaining_samples -= seg_samples;
                }
                None => {
                    let elapsed_seconds = remaining_samples / f64::from(sample_rate);
                    let bpm = f64::from(curr.bpm_milli) / 1000.0;
                    let sub_ticks = elapsed_seconds * bpm / 60.0 * (ppq as f64);
                    let total = (curr.tick as f64) + sub_ticks;
                    return round_f64_to_u64(total, rounding);
                }
            }
        }

        Err(TrackTimebaseError::EmptyTempoMap)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipTimebaseState {
    pub clip_id: ClipId,
    pub track_id: TrackId,
    pub label_zh: String,
    pub anchor_override: ClipAnchorMode,
    pub stretch_policy: ClipStretchPolicy,
    pub tick_start: u64,
    pub tick_end: u64,
    pub sample_start: u64,
    pub sample_end: u64,
    pub pinned: bool,
}

impl ClipTimebaseState {
    pub fn effective_mode(&self, track_mode: TimebaseMode) -> TimebaseMode {
        self.anchor_override.resolve(track_mode)
    }

    pub fn tick_duration(&self) -> u64 {
        self.tick_end.saturating_sub(self.tick_start)
    }

    pub fn sample_duration(&self) -> u64 {
        self.sample_end.saturating_sub(self.sample_start)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackTimebaseState {
    pub track_id: TrackId,
    pub label_zh: String,
    pub timebase_mode: TimebaseMode,
    pub locked: bool,
    pub clips: BTreeMap<ClipId, ClipTimebaseState>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReanchorRecord {
    pub track_id: TrackId,
    pub clip_id: ClipId,
    pub effective_mode: TimebaseMode,
    pub before_tick_start: u64,
    pub before_tick_end: u64,
    pub after_tick_start: u64,
    pub after_tick_end: u64,
    pub before_sample_start: u64,
    pub before_sample_end: u64,
    pub after_sample_start: u64,
    pub after_sample_end: u64,
    pub skipped_locked: bool,
}

impl ReanchorRecord {
    pub fn tick_drift(&self) -> u64 {
        self.after_tick_start
            .abs_diff(self.before_tick_start)
            .max(self.after_tick_end.abs_diff(self.before_tick_end))
    }

    pub fn sample_drift(&self) -> u64 {
        self.after_sample_start
            .abs_diff(self.before_sample_start)
            .max(self.after_sample_end.abs_diff(self.before_sample_end))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ReanchorReport {
    pub records: Vec<ReanchorRecord>,
    pub affected_tracks: BTreeSet<TrackId>,
    pub skipped_locked_tracks: BTreeSet<TrackId>,
    pub moved_clip_count: usize,
    pub reanchored_musical_count: usize,
    pub reanchored_linear_count: usize,
    pub skipped_locked_clip_count: usize,
    pub max_tick_drift: u64,
    pub max_sample_drift: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TempoSnapshotFrame {
    pub label_zh: String,
    pub tempo_map: TempoMap,
    pub tracks: BTreeMap<TrackId, TrackTimebaseState>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackTimebaseEngine {
    sample_rate: u32,
    ppq: u64,
    rounding: RoundingStrategy,
    tempo_map: TempoMap,
    tracks: BTreeMap<TrackId, TrackTimebaseState>,
    undo_stack: Vec<TempoSnapshotFrame>,
    redo_stack: Vec<TempoSnapshotFrame>,
    max_undo_depth: usize,
}

impl TrackTimebaseEngine {
    pub fn new(
        sample_rate: u32,
        ppq: u64,
        initial_bpm_milli: u32,
        rounding: RoundingStrategy,
    ) -> Result<Self, TrackTimebaseError> {
        validate_sample_rate(sample_rate)?;
        validate_ppq(ppq)?;
        let tempo_map = TempoMap::constant(initial_bpm_milli)?;
        Ok(Self {
            sample_rate,
            ppq,
            rounding,
            tempo_map,
            tracks: BTreeMap::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_undo_depth: DEFAULT_MAX_UNDO_DEPTH,
        })
    }

    pub fn set_max_undo_depth(&mut self, depth: usize) -> Result<(), TrackTimebaseError> {
        if depth == 0 {
            return Err(TrackTimebaseError::InvalidUndoDepth(depth));
        }
        self.max_undo_depth = depth;
        while self.undo_stack.len() > depth {
            self.undo_stack.remove(0);
        }
        Ok(())
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn ppq(&self) -> u64 {
        self.ppq
    }

    pub fn rounding(&self) -> RoundingStrategy {
        self.rounding
    }

    pub fn tempo_map(&self) -> &TempoMap {
        &self.tempo_map
    }

    pub fn tracks(&self) -> &BTreeMap<TrackId, TrackTimebaseState> {
        &self.tracks
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn add_track(
        &mut self,
        track_id: TrackId,
        label_zh: String,
        timebase_mode: TimebaseMode,
    ) -> Result<(), TrackTimebaseError> {
        if self.tracks.contains_key(&track_id) {
            return Err(TrackTimebaseError::TrackAlreadyExists(track_id));
        }
        self.tracks.insert(
            track_id,
            TrackTimebaseState {
                track_id,
                label_zh,
                timebase_mode,
                locked: false,
                clips: BTreeMap::new(),
            },
        );
        Ok(())
    }

    pub fn set_track_locked(
        &mut self,
        track_id: TrackId,
        locked: bool,
    ) -> Result<(), TrackTimebaseError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(TrackTimebaseError::TrackNotFound(track_id))?;
        track.locked = locked;
        Ok(())
    }

    pub fn add_clip_from_ticks(
        &mut self,
        track_id: TrackId,
        clip_id: ClipId,
        label_zh: String,
        tick_start: u64,
        tick_end: u64,
        anchor_override: ClipAnchorMode,
        stretch_policy: ClipStretchPolicy,
    ) -> Result<ClipTimebaseState, TrackTimebaseError> {
        if tick_start >= tick_end {
            return Err(TrackTimebaseError::InvalidClipTickRange {
                start: tick_start,
                end: tick_end,
            });
        }
        let sample_start =
            self.tempo_map
                .tick_to_sample(tick_start, self.sample_rate, self.ppq, self.rounding)?;
        let sample_end =
            self.tempo_map
                .tick_to_sample(tick_end, self.sample_rate, self.ppq, self.rounding)?;
        let sample_end = ensure_strict_end(sample_start, sample_end)?;
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(TrackTimebaseError::TrackNotFound(track_id))?;
        if track.locked {
            return Err(TrackTimebaseError::TrackLocked(track_id));
        }
        if track.clips.contains_key(&clip_id) {
            return Err(TrackTimebaseError::ClipAlreadyExists(clip_id));
        }
        let clip = ClipTimebaseState {
            clip_id,
            track_id,
            label_zh,
            anchor_override,
            stretch_policy,
            tick_start,
            tick_end,
            sample_start,
            sample_end,
            pinned: false,
        };
        track.clips.insert(clip_id, clip.clone());
        Ok(clip)
    }

    pub fn add_clip_from_samples(
        &mut self,
        track_id: TrackId,
        clip_id: ClipId,
        label_zh: String,
        sample_start: u64,
        sample_end: u64,
        anchor_override: ClipAnchorMode,
        stretch_policy: ClipStretchPolicy,
    ) -> Result<ClipTimebaseState, TrackTimebaseError> {
        if sample_start >= sample_end {
            return Err(TrackTimebaseError::InvalidClipSampleRange {
                start: sample_start,
                end: sample_end,
            });
        }
        let tick_start = self.tempo_map.sample_to_tick(
            sample_start,
            self.sample_rate,
            self.ppq,
            self.rounding,
        )?;
        let tick_end =
            self.tempo_map
                .sample_to_tick(sample_end, self.sample_rate, self.ppq, self.rounding)?;
        let tick_end = ensure_strict_end(tick_start, tick_end)?;
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(TrackTimebaseError::TrackNotFound(track_id))?;
        if track.locked {
            return Err(TrackTimebaseError::TrackLocked(track_id));
        }
        if track.clips.contains_key(&clip_id) {
            return Err(TrackTimebaseError::ClipAlreadyExists(clip_id));
        }
        let clip = ClipTimebaseState {
            clip_id,
            track_id,
            label_zh,
            anchor_override,
            stretch_policy,
            tick_start,
            tick_end,
            sample_start,
            sample_end,
            pinned: false,
        };
        track.clips.insert(clip_id, clip.clone());
        Ok(clip)
    }

    pub fn set_clip_anchor_override(
        &mut self,
        track_id: TrackId,
        clip_id: ClipId,
        anchor_override: ClipAnchorMode,
    ) -> Result<(), TrackTimebaseError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(TrackTimebaseError::TrackNotFound(track_id))?;
        if track.locked {
            return Err(TrackTimebaseError::TrackLocked(track_id));
        }
        let clip = track
            .clips
            .get_mut(&clip_id)
            .ok_or(TrackTimebaseError::ClipNotFound(clip_id))?;
        clip.anchor_override = anchor_override;
        Ok(())
    }

    pub fn set_clip_stretch_policy(
        &mut self,
        track_id: TrackId,
        clip_id: ClipId,
        stretch_policy: ClipStretchPolicy,
    ) -> Result<(), TrackTimebaseError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(TrackTimebaseError::TrackNotFound(track_id))?;
        if track.locked {
            return Err(TrackTimebaseError::TrackLocked(track_id));
        }
        let clip = track
            .clips
            .get_mut(&clip_id)
            .ok_or(TrackTimebaseError::ClipNotFound(clip_id))?;
        clip.stretch_policy = stretch_policy;
        Ok(())
    }

    pub fn set_clip_pinned(
        &mut self,
        track_id: TrackId,
        clip_id: ClipId,
        pinned: bool,
    ) -> Result<(), TrackTimebaseError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(TrackTimebaseError::TrackNotFound(track_id))?;
        let clip = track
            .clips
            .get_mut(&clip_id)
            .ok_or(TrackTimebaseError::ClipNotFound(clip_id))?;
        clip.pinned = pinned;
        Ok(())
    }

    pub fn switch_track_timebase(
        &mut self,
        track_id: TrackId,
        target_mode: TimebaseMode,
    ) -> Result<ReanchorReport, TrackTimebaseError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(TrackTimebaseError::TrackNotFound(track_id))?;
        if track.locked {
            return Err(TrackTimebaseError::TrackLocked(track_id));
        }
        if track.timebase_mode == target_mode {
            return Ok(ReanchorReport::default());
        }

        let mut report = ReanchorReport::default();
        track.timebase_mode = target_mode;
        report.affected_tracks.insert(track_id);

        for clip in track.clips.values_mut() {
            let effective = clip.effective_mode(target_mode);
            let before_tick_start = clip.tick_start;
            let before_tick_end = clip.tick_end;
            let before_sample_start = clip.sample_start;
            let before_sample_end = clip.sample_end;

            match effective {
                TimebaseMode::Musical => {
                    let anchored_tick_start = self.tempo_map.sample_to_tick(
                        clip.sample_start,
                        self.sample_rate,
                        self.ppq,
                        self.rounding,
                    )?;
                    let anchored_tick_end = self.tempo_map.sample_to_tick(
                        clip.sample_end,
                        self.sample_rate,
                        self.ppq,
                        self.rounding,
                    )?;
                    clip.tick_start = anchored_tick_start;
                    clip.tick_end = ensure_strict_end(anchored_tick_start, anchored_tick_end)?;
                    report.reanchored_musical_count += 1;
                }
                TimebaseMode::Linear => {
                    let anchored_sample_start = self.tempo_map.tick_to_sample(
                        clip.tick_start,
                        self.sample_rate,
                        self.ppq,
                        self.rounding,
                    )?;
                    let anchored_sample_end = self.tempo_map.tick_to_sample(
                        clip.tick_end,
                        self.sample_rate,
                        self.ppq,
                        self.rounding,
                    )?;
                    clip.sample_start = anchored_sample_start;
                    clip.sample_end =
                        ensure_strict_end(anchored_sample_start, anchored_sample_end)?;
                    report.reanchored_linear_count += 1;
                }
            }

            let record = ReanchorRecord {
                track_id,
                clip_id: clip.clip_id,
                effective_mode: effective,
                before_tick_start,
                before_tick_end,
                after_tick_start: clip.tick_start,
                after_tick_end: clip.tick_end,
                before_sample_start,
                before_sample_end,
                after_sample_start: clip.sample_start,
                after_sample_end: clip.sample_end,
                skipped_locked: false,
            };
            let t_drift = record.tick_drift();
            let s_drift = record.sample_drift();
            if t_drift > 0 || s_drift > 0 {
                report.moved_clip_count += 1;
            }
            report.max_tick_drift = report.max_tick_drift.max(t_drift);
            report.max_sample_drift = report.max_sample_drift.max(s_drift);
            report.records.push(record);
        }

        Ok(report)
    }

    pub fn preview_tempo_map_change(
        &self,
        new_tempo_map: &TempoMap,
    ) -> Result<ReanchorReport, TrackTimebaseError> {
        new_tempo_map.validate()?;
        let mut cloned_tracks = self.tracks.clone();
        reanchor_tracks_for_tempo(
            &mut cloned_tracks,
            new_tempo_map,
            self.sample_rate,
            self.ppq,
            self.rounding,
        )
    }

    pub fn apply_tempo_map_change(
        &mut self,
        label_zh: String,
        new_tempo_map: TempoMap,
    ) -> Result<ReanchorReport, TrackTimebaseError> {
        new_tempo_map.validate()?;
        let mut staged_tracks = self.tracks.clone();
        let report = reanchor_tracks_for_tempo(
            &mut staged_tracks,
            &new_tempo_map,
            self.sample_rate,
            self.ppq,
            self.rounding,
        )?;

        let snapshot = TempoSnapshotFrame {
            label_zh,
            tempo_map: self.tempo_map.clone(),
            tracks: self.tracks.clone(),
        };
        if self.undo_stack.len() >= self.max_undo_depth {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(snapshot);
        self.redo_stack.clear();

        self.tempo_map = new_tempo_map;
        self.tracks = staged_tracks;
        Ok(report)
    }

    pub fn undo_last_tempo_change(&mut self) -> Result<String, TrackTimebaseError> {
        let prev = self
            .undo_stack
            .pop()
            .ok_or(TrackTimebaseError::NothingToUndo)?;
        let label = prev.label_zh.clone();
        let current = TempoSnapshotFrame {
            label_zh: prev.label_zh,
            tempo_map: self.tempo_map.clone(),
            tracks: self.tracks.clone(),
        };
        self.redo_stack.push(current);
        self.tempo_map = prev.tempo_map;
        self.tracks = prev.tracks;
        Ok(label)
    }

    pub fn redo_last_tempo_change(&mut self) -> Result<String, TrackTimebaseError> {
        let next = self
            .redo_stack
            .pop()
            .ok_or(TrackTimebaseError::NothingToRedo)?;
        let label = next.label_zh.clone();
        let current = TempoSnapshotFrame {
            label_zh: next.label_zh,
            tempo_map: self.tempo_map.clone(),
            tracks: self.tracks.clone(),
        };
        self.undo_stack.push(current);
        self.tempo_map = next.tempo_map;
        self.tracks = next.tracks;
        Ok(label)
    }

    pub fn verify_invariants(&self) -> Result<(), TrackTimebaseError> {
        validate_sample_rate(self.sample_rate)?;
        validate_ppq(self.ppq)?;
        self.tempo_map.validate()?;
        for track in self.tracks.values() {
            for clip in track.clips.values() {
                if clip.tick_start >= clip.tick_end {
                    return Err(TrackTimebaseError::InvalidClipTickRange {
                        start: clip.tick_start,
                        end: clip.tick_end,
                    });
                }
                if clip.sample_start >= clip.sample_end {
                    return Err(TrackTimebaseError::InvalidClipSampleRange {
                        start: clip.sample_start,
                        end: clip.sample_end,
                    });
                }
            }
        }
        Ok(())
    }
}

fn reanchor_tracks_for_tempo(
    tracks: &mut BTreeMap<TrackId, TrackTimebaseState>,
    new_tempo_map: &TempoMap,
    sample_rate: u32,
    ppq: u64,
    rounding: RoundingStrategy,
) -> Result<ReanchorReport, TrackTimebaseError> {
    let mut report = ReanchorReport::default();

    for track in tracks.values_mut() {
        if track.locked {
            report.skipped_locked_tracks.insert(track.track_id);
            for clip in track.clips.values() {
                report.skipped_locked_clip_count += 1;
                report.records.push(ReanchorRecord {
                    track_id: track.track_id,
                    clip_id: clip.clip_id,
                    effective_mode: clip.effective_mode(track.timebase_mode),
                    before_tick_start: clip.tick_start,
                    before_tick_end: clip.tick_end,
                    after_tick_start: clip.tick_start,
                    after_tick_end: clip.tick_end,
                    before_sample_start: clip.sample_start,
                    before_sample_end: clip.sample_end,
                    after_sample_start: clip.sample_start,
                    after_sample_end: clip.sample_end,
                    skipped_locked: true,
                });
            }
            continue;
        }

        report.affected_tracks.insert(track.track_id);
        for clip in track.clips.values_mut() {
            let effective = clip.effective_mode(track.timebase_mode);
            let before_tick_start = clip.tick_start;
            let before_tick_end = clip.tick_end;
            let before_sample_start = clip.sample_start;
            let before_sample_end = clip.sample_end;

            if clip.pinned {
                report.skipped_locked_clip_count += 1;
                report.records.push(ReanchorRecord {
                    track_id: track.track_id,
                    clip_id: clip.clip_id,
                    effective_mode: effective,
                    before_tick_start,
                    before_tick_end,
                    after_tick_start: before_tick_start,
                    after_tick_end: before_tick_end,
                    before_sample_start,
                    before_sample_end,
                    after_sample_start: before_sample_start,
                    after_sample_end: before_sample_end,
                    skipped_locked: true,
                });
                continue;
            }

            match effective {
                TimebaseMode::Musical => {
                    let new_sample_start = new_tempo_map.tick_to_sample(
                        clip.tick_start,
                        sample_rate,
                        ppq,
                        rounding,
                    )?;
                    let (new_sample_end, new_tick_end) = match clip.stretch_policy {
                        ClipStretchPolicy::FollowTimebaseStretch => {
                            let end_s = new_tempo_map.tick_to_sample(
                                clip.tick_end,
                                sample_rate,
                                ppq,
                                rounding,
                            )?;
                            (ensure_strict_end(new_sample_start, end_s)?, clip.tick_end)
                        }
                        ClipStretchPolicy::PreserveSourceDuration => {
                            let dur_s = before_sample_end.saturating_sub(before_sample_start);
                            let end_s = new_sample_start
                                .checked_add(dur_s)
                                .ok_or(TrackTimebaseError::ArithmeticOverflow)?;
                            let end_s = ensure_strict_end(new_sample_start, end_s)?;
                            let end_t =
                                new_tempo_map.sample_to_tick(end_s, sample_rate, ppq, rounding)?;
                            (end_s, ensure_strict_end(clip.tick_start, end_t)?)
                        }
                    };
                    clip.sample_start = new_sample_start;
                    clip.sample_end = new_sample_end;
                    clip.tick_end = new_tick_end;
                    report.reanchored_musical_count += 1;
                }
                TimebaseMode::Linear => {
                    let new_tick_start = new_tempo_map.sample_to_tick(
                        clip.sample_start,
                        sample_rate,
                        ppq,
                        rounding,
                    )?;
                    let (new_tick_end, new_sample_end) = match clip.stretch_policy {
                        ClipStretchPolicy::FollowTimebaseStretch => {
                            let end_t = new_tempo_map.sample_to_tick(
                                clip.sample_end,
                                sample_rate,
                                ppq,
                                rounding,
                            )?;
                            (ensure_strict_end(new_tick_start, end_t)?, clip.sample_end)
                        }
                        ClipStretchPolicy::PreserveSourceDuration => {
                            let dur_t = before_tick_end.saturating_sub(before_tick_start);
                            let end_t = new_tick_start
                                .checked_add(dur_t)
                                .ok_or(TrackTimebaseError::ArithmeticOverflow)?;
                            let end_t = ensure_strict_end(new_tick_start, end_t)?;
                            let end_s =
                                new_tempo_map.tick_to_sample(end_t, sample_rate, ppq, rounding)?;
                            (end_t, ensure_strict_end(clip.sample_start, end_s)?)
                        }
                    };
                    clip.tick_start = new_tick_start;
                    clip.tick_end = new_tick_end;
                    clip.sample_end = new_sample_end;
                    report.reanchored_linear_count += 1;
                }
            }

            let record = ReanchorRecord {
                track_id: track.track_id,
                clip_id: clip.clip_id,
                effective_mode: effective,
                before_tick_start,
                before_tick_end,
                after_tick_start: clip.tick_start,
                after_tick_end: clip.tick_end,
                before_sample_start,
                before_sample_end,
                after_sample_start: clip.sample_start,
                after_sample_end: clip.sample_end,
                skipped_locked: false,
            };
            let t_drift = record.tick_drift();
            let s_drift = record.sample_drift();
            if t_drift > 0 || s_drift > 0 {
                report.moved_clip_count += 1;
            }
            report.max_tick_drift = report.max_tick_drift.max(t_drift);
            report.max_sample_drift = report.max_sample_drift.max(s_drift);
            report.records.push(record);
        }
    }

    Ok(report)
}

fn validate_sample_rate(sample_rate: u32) -> Result<(), TrackTimebaseError> {
    if sample_rate == 0 {
        return Err(TrackTimebaseError::InvalidSampleRate(sample_rate));
    }
    Ok(())
}

fn validate_ppq(ppq: u64) -> Result<(), TrackTimebaseError> {
    if ppq == 0 {
        return Err(TrackTimebaseError::InvalidPpq(ppq));
    }
    Ok(())
}

fn validate_bpm_milli(bpm_milli: u32) -> Result<(), TrackTimebaseError> {
    if !(MIN_BPM_MILLI..=MAX_BPM_MILLI).contains(&bpm_milli) {
        return Err(TrackTimebaseError::InvalidBpmMilli(bpm_milli));
    }
    Ok(())
}

fn ensure_strict_end(start: u64, candidate_end: u64) -> Result<u64, TrackTimebaseError> {
    if candidate_end > start {
        Ok(candidate_end)
    } else {
        start
            .checked_add(1)
            .ok_or(TrackTimebaseError::ArithmeticOverflow)
    }
}

fn ticks_to_samples_f64(
    delta_ticks: u64,
    bpm_milli: u32,
    sample_rate: u32,
    ppq: u64,
) -> Result<f64, TrackTimebaseError> {
    let beats = (delta_ticks as f64) / (ppq as f64);
    let bpm = f64::from(bpm_milli) / 1000.0;
    let seconds = beats * 60.0 / bpm;
    let samples = seconds * f64::from(sample_rate);
    if !samples.is_finite() || samples < 0.0 {
        return Err(TrackTimebaseError::NonFiniteCalculation);
    }
    Ok(samples)
}

fn round_f64_to_u64(value: f64, rounding: RoundingStrategy) -> Result<u64, TrackTimebaseError> {
    if !value.is_finite() || value < 0.0 {
        return Err(TrackTimebaseError::NonFiniteCalculation);
    }
    let rounded = match rounding {
        RoundingStrategy::Floor => value.floor(),
        RoundingStrategy::Nearest => value.round(),
        RoundingStrategy::Ceil => value.ceil(),
    };
    if rounded > (u64::MAX as f64) {
        return Err(TrackTimebaseError::ArithmeticOverflow);
    }
    Ok(rounded as u64)
}

fn div_rounded_u64(
    numerator: u128,
    denominator: u128,
    rounding: RoundingStrategy,
) -> Result<u64, TrackTimebaseError> {
    if denominator == 0 {
        return Err(TrackTimebaseError::ArithmeticOverflow);
    }
    let quotient = numerator / denominator;
    let remainder = numerator % denominator;
    let rounded = match rounding {
        RoundingStrategy::Floor => quotient,
        RoundingStrategy::Ceil => {
            if remainder == 0 {
                quotient
            } else {
                quotient
                    .checked_add(1)
                    .ok_or(TrackTimebaseError::ArithmeticOverflow)?
            }
        }
        RoundingStrategy::Nearest => {
            if remainder >= denominator - remainder {
                quotient
                    .checked_add(1)
                    .ok_or(TrackTimebaseError::ArithmeticOverflow)?
            } else {
                quotient
            }
        }
    };
    u64::try_from(rounded).map_err(|_| TrackTimebaseError::ArithmeticOverflow)
}

#[cfg(test)]
mod tests;
