use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_MIN_SLICE_TICKS: u64 = 1;
const DEFAULT_MAX_LAYERS_PER_TRACK: u32 = 256;
const DEFAULT_PPQ: u32 = 960;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CycleTakeLayerError {
    InvalidLoopRange {
        start_tick: u64,
        end_tick: u64,
    },
    InvalidSampleRate(u32),
    InvalidTempo(u32),
    InvalidPpq(u32),
    InvalidMaxLayers(u32),
    InvalidSegmentRange {
        start_tick: u64,
        end_tick: u64,
    },
    InvalidPunchRange {
        punch_in: u64,
        punch_out: u64,
    },
    SegmentOutsideCycleWindow {
        start_tick: u64,
        end_tick: u64,
        window_start: u64,
        window_end: u64,
    },
    EmptyEffectiveSegment,
    ArithmeticOverflow(&'static str),
    MaxLayersExceeded {
        track_id: u64,
        limit: u32,
    },
    LayerIdConflict {
        layer_id: u64,
    },
    LayerNotFound {
        layer_id: u64,
    },
    LayerPinnedCannotDelete {
        layer_id: u64,
    },
    LayerDeletedCannotPromote {
        layer_id: u64,
    },
    LayerAlreadyDeleted {
        layer_id: u64,
    },
    LayerNotDeleted {
        layer_id: u64,
    },
    SliceIdConflict {
        slice_id: u64,
    },
}

impl fmt::Display for CycleTakeLayerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLoopRange {
                start_tick,
                end_tick,
            } => write!(
                f,
                "循环区间无效：起始 tick ({start_tick}) 必须小于结束 tick ({end_tick})"
            ),
            Self::InvalidSampleRate(rate) => {
                write!(f, "采样率无效：{rate} Hz，必须大于 0")
            }
            Self::InvalidTempo(tempo) => {
                write!(f, "速度值无效：{tempo} (千分之 BPM)，必须大于 0")
            }
            Self::InvalidPpq(ppq) => {
                write!(f, "每四分音符 tick 数无效：{ppq}，必须大于 0")
            }
            Self::InvalidMaxLayers(limit) => {
                write!(f, "最大轨层数无效：{limit}，必须大于 0")
            }
            Self::InvalidSegmentRange {
                start_tick,
                end_tick,
            } => write!(
                f,
                "录音片段区间无效：起始 tick ({start_tick}) 必须小于结束 tick ({end_tick})"
            ),
            Self::InvalidPunchRange {
                punch_in,
                punch_out,
            } => write!(
                f,
                "打入打出区间无效：打入 tick ({punch_in}) 必须小于打出 tick ({punch_out})"
            ),
            Self::SegmentOutsideCycleWindow {
                start_tick,
                end_tick,
                window_start,
                window_end,
            } => write!(
                f,
                "录音片段 [{start_tick}, {end_tick}) 超出有效循环录音窗口 [{window_start}, {window_end})"
            ),
            Self::EmptyEffectiveSegment => {
                write!(f, "经过打入打出裁剪与最小长度过滤后，有效录音区间为空")
            }
            Self::ArithmeticOverflow(context) => {
                write!(f, "计算发生整数溢出：{context}")
            }
            Self::MaxLayersExceeded { track_id, limit } => {
                write!(f, "音轨 {track_id} 的活跃与预留轨层数已达到上限 {limit}")
            }
            Self::LayerIdConflict { layer_id } => {
                write!(f, "轨层编号冲突：{layer_id} 已被占用或处于保留墓碑集合中")
            }
            Self::LayerNotFound { layer_id } => {
                write!(f, "未找到指定的轨层编号：{layer_id}")
            }
            Self::LayerPinnedCannotDelete { layer_id } => {
                write!(f, "轨层 {layer_id} 已被锁定保护，不允许软删除")
            }
            Self::LayerDeletedCannotPromote { layer_id } => {
                write!(f, "轨层 {layer_id} 已处于软删除状态，无法提升为精选主轨")
            }
            Self::LayerAlreadyDeleted { layer_id } => {
                write!(f, "轨层 {layer_id} 已经处于软删除状态")
            }
            Self::LayerNotDeleted { layer_id } => {
                write!(f, "轨层 {layer_id} 未被软删除，无需恢复")
            }
            Self::SliceIdConflict { slice_id } => {
                write!(f, "切片编号冲突：{slice_id} 已存在")
            }
        }
    }
}

impl Error for CycleTakeLayerError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CycleSessionId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TakeLayerId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TakeSliceId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CyclePassIndex(pub u32);

impl TakeLayerId {
    pub fn format_code(
        track_id: TrackId,
        session_id: CycleSessionId,
        pass: CyclePassIndex,
        layer_number: u32,
    ) -> String {
        format!(
            "T{:04}-S{:04}-P{:03}-L{:04}",
            track_id.0, session_id.0, pass.0, layer_number
        )
    }

    pub fn format_short_label(layer_number: u32) -> String {
        format!("Take {:03}", layer_number)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundarySlicePolicy {
    SplitAtLoopBoundary,
    KeepWithHandles,
    DiscardBelowMinTicks,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CycleLoopSpec {
    pub loop_start_tick: u64,
    pub loop_end_tick: u64,
    pub pre_roll_ticks: u64,
    pub post_roll_ticks: u64,
    pub sample_rate_hz: u32,
    pub tempo_bpm_milli: u32,
    pub ppq: u32,
    pub max_layers: u32,
    pub min_slice_ticks: u64,
    pub boundary_snap_ticks: u64,
    pub default_handle_ticks: u64,
    pub policy: BoundarySlicePolicy,
    pub protect_pinned_layers: bool,
}

impl Default for CycleLoopSpec {
    fn default() -> Self {
        Self {
            loop_start_tick: 0,
            loop_end_tick: u64::from(DEFAULT_PPQ) * 4 * 4,
            pre_roll_ticks: 0,
            post_roll_ticks: 0,
            sample_rate_hz: 48_000,
            tempo_bpm_milli: 120_000,
            ppq: DEFAULT_PPQ,
            max_layers: DEFAULT_MAX_LAYERS_PER_TRACK,
            min_slice_ticks: DEFAULT_MIN_SLICE_TICKS,
            boundary_snap_ticks: 0,
            default_handle_ticks: 0,
            policy: BoundarySlicePolicy::SplitAtLoopBoundary,
            protect_pinned_layers: true,
        }
    }
}

impl CycleLoopSpec {
    pub fn validate(&self) -> Result<(), CycleTakeLayerError> {
        if self.loop_start_tick >= self.loop_end_tick {
            return Err(CycleTakeLayerError::InvalidLoopRange {
                start_tick: self.loop_start_tick,
                end_tick: self.loop_end_tick,
            });
        }
        if self.sample_rate_hz == 0 {
            return Err(CycleTakeLayerError::InvalidSampleRate(self.sample_rate_hz));
        }
        if self.tempo_bpm_milli == 0 {
            return Err(CycleTakeLayerError::InvalidTempo(self.tempo_bpm_milli));
        }
        if self.ppq == 0 {
            return Err(CycleTakeLayerError::InvalidPpq(self.ppq));
        }
        if self.max_layers == 0 {
            return Err(CycleTakeLayerError::InvalidMaxLayers(self.max_layers));
        }
        Ok(())
    }

    pub fn loop_len_ticks(&self) -> Result<u64, CycleTakeLayerError> {
        self.validate()?;
        self.loop_end_tick
            .checked_sub(self.loop_start_tick)
            .ok_or(CycleTakeLayerError::ArithmeticOverflow("计算循环长度"))
    }

    pub fn window_bounds(&self) -> Result<(u64, u64), CycleTakeLayerError> {
        self.validate()?;
        let start = self.loop_start_tick.saturating_sub(self.pre_roll_ticks);
        let end = self
            .loop_end_tick
            .checked_add(self.post_roll_ticks)
            .ok_or(CycleTakeLayerError::ArithmeticOverflow("计算录音窗口终点"))?;
        Ok((start, end))
    }

    pub fn ticks_to_frames(&self, ticks: u64) -> Result<u64, CycleTakeLayerError> {
        self.validate()?;
        let num = u128::from(ticks)
            .checked_mul(u128::from(self.sample_rate_hz))
            .and_then(|v| v.checked_mul(60_000))
            .ok_or(CycleTakeLayerError::ArithmeticOverflow("tick 转采样帧分子"))?;
        let den = u128::from(self.tempo_bpm_milli)
            .checked_mul(u128::from(self.ppq))
            .ok_or(CycleTakeLayerError::ArithmeticOverflow("tick 转采样帧分母"))?;
        let frames = num
            .checked_div(den)
            .ok_or(CycleTakeLayerError::ArithmeticOverflow("tick 转采样帧除法"))?;
        u64::try_from(frames)
            .map_err(|_| CycleTakeLayerError::ArithmeticOverflow("采样帧超出 u64 范围"))
    }

    pub fn snap_tick_to_boundary(&self, tick: u64) -> (u64, bool) {
        if self.boundary_snap_ticks == 0 {
            return (tick, false);
        }
        let dist_start = tick.abs_diff(self.loop_start_tick);
        if dist_start <= self.boundary_snap_ticks && dist_start > 0 {
            return (self.loop_start_tick, true);
        }
        let dist_end = tick.abs_diff(self.loop_end_tick);
        if dist_end <= self.boundary_snap_ticks && dist_end > 0 {
            return (self.loop_end_tick, true);
        }
        (tick, false)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawRecordSegment {
    pub track_id: TrackId,
    pub session_id: CycleSessionId,
    pub abs_start_tick: u64,
    pub abs_end_tick: u64,
    pub source_asset_id: u64,
    pub base_source_offset_frames: u64,
    pub punch_in_tick: Option<u64>,
    pub punch_out_tick: Option<u64>,
    pub initial_pass_hint: Option<CyclePassIndex>,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TakeLayerSlice {
    pub slice_id: TakeSliceId,
    pub layer_id: TakeLayerId,
    pub track_id: TrackId,
    pub session_id: CycleSessionId,
    pub cycle_pass: CyclePassIndex,
    pub start_tick: u64,
    pub end_tick: u64,
    pub source_asset_id: u64,
    pub source_offset_frames: u64,
    pub pre_handle_frames: u64,
    pub post_handle_frames: u64,
    pub is_partial_head: bool,
    pub is_partial_tail: bool,
    pub is_wrapped_seam: bool,
    pub is_pinned: bool,
    pub is_soft_deleted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TakeLayerRecord {
    pub layer_id: TakeLayerId,
    pub track_id: TrackId,
    pub session_id: CycleSessionId,
    pub cycle_pass: CyclePassIndex,
    pub layer_number: u32,
    pub code: String,
    pub label: String,
    pub is_pinned: bool,
    pub is_soft_deleted: bool,
    pub slice_ids: Vec<TakeSliceId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlicePlanReport {
    pub created_layers: Vec<TakeLayerId>,
    pub created_slices: Vec<TakeSliceId>,
    pub discarded_short_segments: u32,
    pub wrapped_boundary_count: u32,
    pub snapped_boundary_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompingPromotionSummary {
    pub layer_id: TakeLayerId,
    pub track_id: TrackId,
    pub code: String,
    pub active_slice_count: usize,
    pub covered_ticks: u64,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct CycleTakeLayerRegistry {
    next_layer_id: u64,
    next_slice_id: u64,
    next_layer_number_by_track: BTreeMap<TrackId, u32>,
    layers: BTreeMap<TakeLayerId, TakeLayerRecord>,
    slices: BTreeMap<TakeSliceId, TakeLayerSlice>,
    track_layers: BTreeMap<TrackId, Vec<TakeLayerId>>,
    reserved_layer_ids: BTreeSet<TakeLayerId>,
}

impl CycleTakeLayerRegistry {
    pub fn new() -> Self {
        Self {
            next_layer_id: 1,
            next_slice_id: 1,
            next_layer_number_by_track: BTreeMap::new(),
            layers: BTreeMap::new(),
            slices: BTreeMap::new(),
            track_layers: BTreeMap::new(),
            reserved_layer_ids: BTreeSet::new(),
        }
    }

    pub fn layer(&self, layer_id: TakeLayerId) -> Option<&TakeLayerRecord> {
        self.layers.get(&layer_id)
    }

    pub fn slice(&self, slice_id: TakeSliceId) -> Option<&TakeLayerSlice> {
        self.slices.get(&slice_id)
    }

    pub fn total_layers(&self) -> usize {
        self.layers.len()
    }

    pub fn total_slices(&self) -> usize {
        self.slices.len()
    }

    pub fn reserved_layer_count(&self) -> usize {
        self.reserved_layer_ids.len()
    }

    fn allocate_layer_id(&mut self) -> Result<TakeLayerId, CycleTakeLayerError> {
        let id = TakeLayerId(self.next_layer_id);
        if self.reserved_layer_ids.contains(&id) || self.layers.contains_key(&id) {
            return Err(CycleTakeLayerError::LayerIdConflict { layer_id: id.0 });
        }
        self.next_layer_id = self
            .next_layer_id
            .checked_add(1)
            .ok_or(CycleTakeLayerError::ArithmeticOverflow("分配轨层编号"))?;
        Ok(id)
    }

    fn allocate_slice_id(&mut self) -> Result<TakeSliceId, CycleTakeLayerError> {
        let id = TakeSliceId(self.next_slice_id);
        if self.slices.contains_key(&id) {
            return Err(CycleTakeLayerError::SliceIdConflict { slice_id: id.0 });
        }
        self.next_slice_id = self
            .next_slice_id
            .checked_add(1)
            .ok_or(CycleTakeLayerError::ArithmeticOverflow("分配切片编号"))?;
        Ok(id)
    }

    fn next_layer_number(&mut self, track_id: TrackId) -> Result<u32, CycleTakeLayerError> {
        let entry = self.next_layer_number_by_track.entry(track_id).or_insert(1);
        let current = *entry;
        *entry = current
            .checked_add(1)
            .ok_or(CycleTakeLayerError::ArithmeticOverflow("音轨轨层序号递增"))?;
        Ok(current)
    }

    pub fn ingest_recording_segment(
        &mut self,
        spec: &CycleLoopSpec,
        seg: &RawRecordSegment,
    ) -> Result<SlicePlanReport, CycleTakeLayerError> {
        let loop_len = spec.loop_len_ticks()?;
        if seg.abs_start_tick >= seg.abs_end_tick {
            return Err(CycleTakeLayerError::InvalidSegmentRange {
                start_tick: seg.abs_start_tick,
                end_tick: seg.abs_end_tick,
            });
        }

        let mut eff_start = seg.abs_start_tick;
        let mut eff_end = seg.abs_end_tick;
        if let (Some(pin), Some(pout)) = (seg.punch_in_tick, seg.punch_out_tick) {
            if pin >= pout {
                return Err(CycleTakeLayerError::InvalidPunchRange {
                    punch_in: pin,
                    punch_out: pout,
                });
            }
            eff_start = eff_start.max(pin);
            eff_end = eff_end.min(pout);
        } else if let Some(pin) = seg.punch_in_tick {
            eff_start = eff_start.max(pin);
        } else if let Some(pout) = seg.punch_out_tick {
            eff_end = eff_end.min(pout);
        }

        if eff_start >= eff_end {
            return Err(CycleTakeLayerError::EmptyEffectiveSegment);
        }

        let (window_start, window_end) = spec.window_bounds()?;
        if eff_start < window_start {
            return Err(CycleTakeLayerError::SegmentOutsideCycleWindow {
                start_tick: eff_start,
                end_tick: eff_end,
                window_start,
                window_end,
            });
        }

        let mut snapped_count = 0u32;
        let mut rel_cursor = eff_start
            .checked_sub(spec.loop_start_tick.min(eff_start))
            .ok_or(CycleTakeLayerError::ArithmeticOverflow("计算相对起始位置"))?;
        let total_span = eff_end
            .checked_sub(eff_start)
            .ok_or(CycleTakeLayerError::ArithmeticOverflow("计算总录音跨度"))?;

        if eff_start < spec.loop_start_tick && eff_end > window_end {
            rel_cursor = 0;
        }

        let handle_frames = spec.ticks_to_frames(spec.default_handle_ticks)?;
        let initial_pass = seg.initial_pass_hint.map_or(1, |p| p.0.max(1));

        let mut created_layers = Vec::new();
        let mut created_slices = Vec::new();
        let mut discarded_short_segments = 0u32;
        let mut wrapped_boundary_count = 0u32;

        let mut remaining = total_span;
        let mut consumed_ticks = 0u64;
        let mut pass_offset = 0u32;

        let current_track_count = self.track_layers.get(&seg.track_id).map_or(0, Vec::len);

        let mut position_in_loop = if eff_start < spec.loop_start_tick {
            0
        } else {
            let offset_from_loop = eff_start
                .checked_sub(spec.loop_start_tick)
                .ok_or(CycleTakeLayerError::ArithmeticOverflow("计算循环内偏移"))?;
            offset_from_loop % loop_len
        };

        let _ = rel_cursor;

        while remaining > 0 {
            let space_to_end = loop_len.checked_sub(position_in_loop).ok_or(
                CycleTakeLayerError::ArithmeticOverflow("计算到循环终点距离"),
            )?;
            let chunk_ticks = remaining.min(space_to_end);

            let raw_slice_start = spec
                .loop_start_tick
                .checked_add(position_in_loop)
                .ok_or(CycleTakeLayerError::ArithmeticOverflow("计算切片起点"))?;
            let raw_slice_end = raw_slice_start
                .checked_add(chunk_ticks)
                .ok_or(CycleTakeLayerError::ArithmeticOverflow("计算切片终点"))?;

            let (slice_start, snapped_s) = spec.snap_tick_to_boundary(raw_slice_start);
            let (slice_end, snapped_e) = spec.snap_tick_to_boundary(raw_slice_end);
            if snapped_s {
                snapped_count = snapped_count.saturating_add(1);
            }
            if snapped_e {
                snapped_count = snapped_count.saturating_add(1);
            }

            let effective_chunk_len = slice_end.saturating_sub(slice_start);
            let should_discard = matches!(spec.policy, BoundarySlicePolicy::DiscardBelowMinTicks)
                && effective_chunk_len < spec.min_slice_ticks;

            let is_wrapped = remaining > space_to_end;
            if is_wrapped {
                wrapped_boundary_count = wrapped_boundary_count.saturating_add(1);
            }

            if should_discard || effective_chunk_len == 0 {
                discarded_short_segments = discarded_short_segments.saturating_add(1);
            } else {
                let total_after = current_track_count
                    .checked_add(created_layers.len())
                    .and_then(|v| v.checked_add(1))
                    .ok_or(CycleTakeLayerError::ArithmeticOverflow("统计轨层数量"))?;
                if total_after > spec.max_layers as usize {
                    return Err(CycleTakeLayerError::MaxLayersExceeded {
                        track_id: seg.track_id.0,
                        limit: spec.max_layers,
                    });
                }

                let pass_num = initial_pass
                    .checked_add(pass_offset)
                    .ok_or(CycleTakeLayerError::ArithmeticOverflow("循环轮次递增"))?;
                let pass = CyclePassIndex(pass_num);
                let layer_id = self.allocate_layer_id()?;
                let slice_id = self.allocate_slice_id()?;
                let layer_number = self.next_layer_number(seg.track_id)?;

                let delta_frames = spec.ticks_to_frames(consumed_ticks)?;
                let source_offset_frames = seg
                    .base_source_offset_frames
                    .checked_add(delta_frames)
                    .ok_or(CycleTakeLayerError::ArithmeticOverflow("计算源文件偏移帧"))?;

                let pre_handle = match spec.policy {
                    BoundarySlicePolicy::KeepWithHandles => handle_frames,
                    BoundarySlicePolicy::SplitAtLoopBoundary
                    | BoundarySlicePolicy::DiscardBelowMinTicks => {
                        if consumed_ticks > 0 {
                            handle_frames
                        } else {
                            0
                        }
                    }
                };
                let post_handle = match spec.policy {
                    BoundarySlicePolicy::KeepWithHandles => handle_frames,
                    BoundarySlicePolicy::SplitAtLoopBoundary
                    | BoundarySlicePolicy::DiscardBelowMinTicks => {
                        if is_wrapped {
                            handle_frames
                        } else {
                            0
                        }
                    }
                };

                let code =
                    TakeLayerId::format_code(seg.track_id, seg.session_id, pass, layer_number);
                let layer_label = if seg.label.is_empty() {
                    TakeLayerId::format_short_label(layer_number)
                } else {
                    format!("{} #{}", seg.label, layer_number)
                };

                let slice_record = TakeLayerSlice {
                    slice_id,
                    layer_id,
                    track_id: seg.track_id,
                    session_id: seg.session_id,
                    cycle_pass: pass,
                    start_tick: slice_start,
                    end_tick: slice_end,
                    source_asset_id: seg.source_asset_id,
                    source_offset_frames,
                    pre_handle_frames: pre_handle,
                    post_handle_frames: post_handle,
                    is_partial_head: position_in_loop > 0,
                    is_partial_tail: slice_end < spec.loop_end_tick,
                    is_wrapped_seam: is_wrapped,
                    is_pinned: false,
                    is_soft_deleted: false,
                };

                let layer_record = TakeLayerRecord {
                    layer_id,
                    track_id: seg.track_id,
                    session_id: seg.session_id,
                    cycle_pass: pass,
                    layer_number,
                    code,
                    label: layer_label,
                    is_pinned: false,
                    is_soft_deleted: false,
                    slice_ids: vec![slice_id],
                };

                self.slices.insert(slice_id, slice_record);
                self.layers.insert(layer_id, layer_record);
                self.reserved_layer_ids.insert(layer_id);
                self.track_layers
                    .entry(seg.track_id)
                    .or_default()
                    .push(layer_id);

                created_layers.push(layer_id);
                created_slices.push(slice_id);
            }

            consumed_ticks = consumed_ticks
                .checked_add(chunk_ticks)
                .ok_or(CycleTakeLayerError::ArithmeticOverflow("累加已消费 tick"))?;
            remaining = remaining
                .checked_sub(chunk_ticks)
                .ok_or(CycleTakeLayerError::ArithmeticOverflow("扣减剩余 tick"))?;
            position_in_loop = 0;
            pass_offset = pass_offset
                .checked_add(1)
                .ok_or(CycleTakeLayerError::ArithmeticOverflow("累加轮次偏移"))?;
        }

        if created_slices.is_empty() {
            return Err(CycleTakeLayerError::EmptyEffectiveSegment);
        }

        Ok(SlicePlanReport {
            created_layers,
            created_slices,
            discarded_short_segments,
            wrapped_boundary_count,
            snapped_boundary_count: snapped_count,
        })
    }

    pub fn pin_layer(&mut self, layer_id: TakeLayerId) -> Result<(), CycleTakeLayerError> {
        let layer = self
            .layers
            .get_mut(&layer_id)
            .ok_or(CycleTakeLayerError::LayerNotFound {
                layer_id: layer_id.0,
            })?;
        layer.is_pinned = true;
        for slice_id in &layer.slice_ids {
            if let Some(slice) = self.slices.get_mut(slice_id) {
                slice.is_pinned = true;
            }
        }
        Ok(())
    }

    pub fn unpin_layer(&mut self, layer_id: TakeLayerId) -> Result<(), CycleTakeLayerError> {
        let layer = self
            .layers
            .get_mut(&layer_id)
            .ok_or(CycleTakeLayerError::LayerNotFound {
                layer_id: layer_id.0,
            })?;
        layer.is_pinned = false;
        for slice_id in &layer.slice_ids {
            if let Some(slice) = self.slices.get_mut(slice_id) {
                slice.is_pinned = false;
            }
        }
        Ok(())
    }

    pub fn soft_delete_layer(
        &mut self,
        layer_id: TakeLayerId,
        protect_pinned: bool,
    ) -> Result<(), CycleTakeLayerError> {
        let layer = self
            .layers
            .get_mut(&layer_id)
            .ok_or(CycleTakeLayerError::LayerNotFound {
                layer_id: layer_id.0,
            })?;
        if layer.is_soft_deleted {
            return Err(CycleTakeLayerError::LayerAlreadyDeleted {
                layer_id: layer_id.0,
            });
        }
        if protect_pinned && layer.is_pinned {
            return Err(CycleTakeLayerError::LayerPinnedCannotDelete {
                layer_id: layer_id.0,
            });
        }
        layer.is_soft_deleted = true;
        for slice_id in &layer.slice_ids {
            if let Some(slice) = self.slices.get_mut(slice_id) {
                slice.is_soft_deleted = true;
            }
        }
        Ok(())
    }

    pub fn restore_layer(&mut self, layer_id: TakeLayerId) -> Result<(), CycleTakeLayerError> {
        let layer = self
            .layers
            .get_mut(&layer_id)
            .ok_or(CycleTakeLayerError::LayerNotFound {
                layer_id: layer_id.0,
            })?;
        if !layer.is_soft_deleted {
            return Err(CycleTakeLayerError::LayerNotDeleted {
                layer_id: layer_id.0,
            });
        }
        layer.is_soft_deleted = false;
        for slice_id in &layer.slice_ids {
            if let Some(slice) = self.slices.get_mut(slice_id) {
                slice.is_soft_deleted = false;
            }
        }
        Ok(())
    }

    pub fn active_layers_for_track(&self, track_id: TrackId) -> Vec<&TakeLayerRecord> {
        self.track_layers
            .get(&track_id)
            .into_iter()
            .flat_map(|ids| ids.iter())
            .filter_map(|id| self.layers.get(id))
            .filter(|layer| !layer.is_soft_deleted)
            .collect()
    }

    pub fn active_slices_at_tick(&self, track_id: TrackId, tick: u64) -> Vec<&TakeLayerSlice> {
        self.slices
            .values()
            .filter(|slice| {
                slice.track_id == track_id
                    && !slice.is_soft_deleted
                    && slice.start_tick <= tick
                    && tick < slice.end_tick
            })
            .collect()
    }

    pub fn promote_layer_for_comping(
        &self,
        layer_id: TakeLayerId,
    ) -> Result<CompingPromotionSummary, CycleTakeLayerError> {
        let layer = self
            .layers
            .get(&layer_id)
            .ok_or(CycleTakeLayerError::LayerNotFound {
                layer_id: layer_id.0,
            })?;
        if layer.is_soft_deleted {
            return Err(CycleTakeLayerError::LayerDeletedCannotPromote {
                layer_id: layer_id.0,
            });
        }
        let mut active_slice_count = 0usize;
        let mut covered_ticks = 0u64;
        for slice_id in &layer.slice_ids {
            if let Some(slice) = self.slices.get(slice_id)
                && !slice.is_soft_deleted
            {
                active_slice_count = active_slice_count.saturating_add(1);
                covered_ticks =
                    covered_ticks.saturating_add(slice.end_tick.saturating_sub(slice.start_tick));
            }
        }
        Ok(CompingPromotionSummary {
            layer_id: layer.layer_id,
            track_id: layer.track_id,
            code: layer.code.clone(),
            active_slice_count,
            covered_ticks,
        })
    }

    pub fn fnv1a_fingerprint(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        let feed_u64 = |h: &mut u64, val: u64| {
            for b in val.to_le_bytes() {
                *h ^= u64::from(b);
                *h = h.wrapping_mul(FNV1A_PRIME);
            }
        };
        let feed_str = |h: &mut u64, text: &str| {
            for b in text.as_bytes() {
                *h ^= u64::from(*b);
                *h = h.wrapping_mul(FNV1A_PRIME);
            }
        };

        feed_u64(&mut hash, self.next_layer_id);
        feed_u64(&mut hash, self.next_slice_id);
        for layer in self.layers.values() {
            feed_u64(&mut hash, layer.layer_id.0);
            feed_u64(&mut hash, layer.track_id.0);
            feed_u64(&mut hash, layer.session_id.0);
            feed_u64(&mut hash, u64::from(layer.cycle_pass.0));
            feed_u64(&mut hash, u64::from(layer.layer_number));
            feed_str(&mut hash, &layer.code);
            feed_u64(&mut hash, u64::from(layer.is_pinned));
            feed_u64(&mut hash, u64::from(layer.is_soft_deleted));
        }
        for slice in self.slices.values() {
            feed_u64(&mut hash, slice.slice_id.0);
            feed_u64(&mut hash, slice.layer_id.0);
            feed_u64(&mut hash, slice.start_tick);
            feed_u64(&mut hash, slice.end_tick);
            feed_u64(&mut hash, slice.source_offset_frames);
            feed_u64(&mut hash, slice.pre_handle_frames);
            feed_u64(&mut hash, slice.post_handle_frames);
            feed_u64(&mut hash, u64::from(slice.is_wrapped_seam));
            feed_u64(&mut hash, u64::from(slice.is_soft_deleted));
        }
        for reserved in &self.reserved_layer_ids {
            feed_u64(&mut hash, reserved.0);
        }
        hash
    }
}

#[cfg(test)]
mod tests;
