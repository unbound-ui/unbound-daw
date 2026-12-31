#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::f64::consts::FRAC_PI_2;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TakeLaneId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CompSliceId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SeamKey(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SeamCurveKind {
    #[default]
    EqualPower,
    Linear,
    SCurve,
    Logarithmic,
}

impl SeamCurveKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EqualPower => "等功率",
            Self::Linear => "线性",
            Self::SCurve => "S 型曲线",
            Self::Logarithmic => "对数曲线",
        }
    }

    pub fn evaluate_gains(self, progress: f64) -> Result<(f64, f64), CompLaneSpecError> {
        if !progress.is_finite() || !(0.0..=1.0).contains(&progress) {
            return Err(CompLaneSpecError::ProgressOutOfRange);
        }
        let fade_in = match self {
            Self::EqualPower => (progress * FRAC_PI_2).sin(),
            Self::Linear => progress,
            Self::SCurve => {
                let sq = progress * progress;
                sq * (3.0 - 2.0 * progress)
            }
            Self::Logarithmic => (1.0 + 9.0 * progress).log10(),
        };
        let fade_out = match self {
            Self::EqualPower => (progress * FRAC_PI_2).cos(),
            Self::Linear => 1.0 - progress,
            Self::SCurve => {
                let inv = 1.0 - progress;
                inv * inv * (3.0 - 2.0 * inv)
            }
            Self::Logarithmic => (1.0 + 9.0 * (1.0 - progress)).log10(),
        };
        Ok((fade_out.clamp(0.0, 1.0), fade_in.clamp(0.0, 1.0)))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompLaneSpecError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidTickRate,
    InvalidRange {
        start_tick: u64,
        end_tick: u64,
    },
    SplitOutOfRange {
        split_tick: u64,
        start_tick: u64,
        end_tick: u64,
    },
    TrackProtected {
        track_id: u64,
    },
    TakeLaneNotFound {
        lane_id: u64,
    },
    SliceNotFound {
        slice_id: u64,
    },
    LaneLimitExceeded {
        max_lanes: usize,
    },
    SliceLimitExceeded {
        max_slices: usize,
    },
    DuplicateTakeLane {
        lane_id: u64,
    },
    DuplicateSliceId {
        slice_id: u64,
    },
    OverlappingSlices {
        left_slice_id: u64,
        right_slice_id: u64,
    },
    NonFiniteCrossfadeParameter,
    CrossfadeDurationOutOfRange,
    CrossfadeBiasOutOfRange,
    HandleExhausted {
        required_frames: u64,
        available_frames: u64,
    },
    SeamNotAdjacent {
        left_slice_id: u64,
        right_slice_id: u64,
    },
    InvalidBoundaryTick {
        boundary_tick: u64,
    },
    ProgressOutOfRange,
    TickOverflow,
}

impl fmt::Display for CompLaneSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率无效：{sample_rate_hz} 赫兹，须介于 1 至 384000 赫兹之间"
                )
            }
            Self::InvalidTickRate => write!(f, "每拍刻度数与曲速参数无效"),
            Self::InvalidRange {
                start_tick,
                end_tick,
            } => write!(
                f,
                "时间区间无效：起点 {start_tick} 必须严格小于终点 {end_tick}"
            ),
            Self::SplitOutOfRange {
                split_tick,
                start_tick,
                end_tick,
            } => write!(
                f,
                "切分点 {split_tick} 不在切片有效区间 ({start_tick}, {end_tick}) 内部"
            ),
            Self::TrackProtected { track_id } => {
                write!(f, "轨道 {track_id} 已锁定或已冻结，无法执行划选拼接")
            }
            Self::TakeLaneNotFound { lane_id } => {
                write!(f, "找不到编号为 {lane_id} 的录音泳道")
            }
            Self::SliceNotFound { slice_id } => {
                write!(f, "找不到编号为 {slice_id} 的拼接切片")
            }
            Self::LaneLimitExceeded { max_lanes } => {
                write!(f, "录音泳道数量超出单轨上限（{max_lanes}）")
            }
            Self::SliceLimitExceeded { max_slices } => {
                write!(f, "拼接切片数量超出上限（{max_slices}）")
            }
            Self::DuplicateTakeLane { lane_id } => {
                write!(f, "录音泳道编号重复：{lane_id}")
            }
            Self::DuplicateSliceId { slice_id } => {
                write!(f, "拼接切片编号重复：{slice_id}")
            }
            Self::OverlappingSlices {
                left_slice_id,
                right_slice_id,
            } => write!(
                f,
                "拼接切片 {left_slice_id} 与 {right_slice_id} 存在非法区间重叠"
            ),
            Self::NonFiniteCrossfadeParameter => write!(f, "交叉淡化参数包含非有限数值"),
            Self::CrossfadeDurationOutOfRange => {
                write!(f, "交叉淡化时长超出允许范围（2 至 50 毫秒）")
            }
            Self::CrossfadeBiasOutOfRange => {
                write!(f, "交叉淡化中心偏移超出允许范围（-1.0 至 1.0）")
            }
            Self::HandleExhausted {
                required_frames,
                available_frames,
            } => write!(
                f,
                "源音频句柄余量不足：需要 {required_frames} 帧，可用 {available_frames} 帧"
            ),
            Self::SeamNotAdjacent {
                left_slice_id,
                right_slice_id,
            } => write!(
                f,
                "切片 {left_slice_id} 与 {right_slice_id} 未首尾相接，无法滑移接缝"
            ),
            Self::InvalidBoundaryTick { boundary_tick } => {
                write!(f, "接缝边界位置 {boundary_tick} 无效，无法保留最小切片长度")
            }
            Self::ProgressOutOfRange => write!(f, "淡化归一化进度超出 0.0 至 1.0 范围"),
            Self::TickOverflow => write!(f, "时间位置发生正向溢出"),
        }
    }
}

impl std::error::Error for CompLaneSpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompBoundaryPolicy {
    pub sample_rate_hz: u32,
    pub ticks_per_quarter: u32,
    pub tempo_bpm: f64,
    pub default_crossfade_ms: f64,
    pub min_crossfade_ms: f64,
    pub max_crossfade_ms: f64,
    pub zero_cross_radius_ms: f64,
    pub max_lanes_per_track: usize,
    pub max_slices_per_comp: usize,
}

impl Default for CompBoundaryPolicy {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            ticks_per_quarter: 960,
            tempo_bpm: 120.0,
            default_crossfade_ms: 10.0,
            min_crossfade_ms: 2.0,
            max_crossfade_ms: 50.0,
            zero_cross_radius_ms: 5.0,
            max_lanes_per_track: 64,
            max_slices_per_comp: 2_048,
        }
    }
}

impl CompBoundaryPolicy {
    pub fn validate(&self) -> Result<(), CompLaneSpecError> {
        if self.sample_rate_hz == 0 || self.sample_rate_hz > 384_000 {
            return Err(CompLaneSpecError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.ticks_per_quarter == 0 || !self.tempo_bpm.is_finite() || self.tempo_bpm <= 0.0 {
            return Err(CompLaneSpecError::InvalidTickRate);
        }
        if !self.default_crossfade_ms.is_finite()
            || !self.min_crossfade_ms.is_finite()
            || !self.max_crossfade_ms.is_finite()
            || !self.zero_cross_radius_ms.is_finite()
        {
            return Err(CompLaneSpecError::NonFiniteCrossfadeParameter);
        }
        if self.min_crossfade_ms < 2.0
            || self.max_crossfade_ms > 50.0
            || self.min_crossfade_ms > self.max_crossfade_ms
            || self.default_crossfade_ms < self.min_crossfade_ms
            || self.default_crossfade_ms > self.max_crossfade_ms
            || self.zero_cross_radius_ms < 0.0
            || self.zero_cross_radius_ms > 50.0
        {
            return Err(CompLaneSpecError::CrossfadeDurationOutOfRange);
        }
        Ok(())
    }

    pub fn ms_to_frames(&self, ms: f64) -> Result<u64, CompLaneSpecError> {
        if !ms.is_finite() || ms < 0.0 {
            return Err(CompLaneSpecError::NonFiniteCrossfadeParameter);
        }
        let frames = (ms * f64::from(self.sample_rate_hz) / 1000.0).round();
        if !frames.is_finite() || frames < 0.0 {
            return Err(CompLaneSpecError::NonFiniteCrossfadeParameter);
        }
        Ok(frames as u64)
    }

    pub fn ticks_to_frames(&self, ticks: u64) -> Result<u64, CompLaneSpecError> {
        self.validate()?;
        let seconds_per_tick = 60.0 / (self.tempo_bpm * f64::from(self.ticks_per_quarter));
        let frames = (ticks as f64) * seconds_per_tick * f64::from(self.sample_rate_hz);
        if !frames.is_finite() || frames < 0.0 || frames > u64::MAX as f64 {
            return Err(CompLaneSpecError::TickOverflow);
        }
        Ok(frames.round() as u64)
    }

    pub fn clamp_crossfade_frames(
        &self,
        requested_frames: u64,
        left_frames: u64,
        right_frames: u64,
    ) -> Result<(u64, bool), CompLaneSpecError> {
        self.validate()?;
        let min_frames = self.ms_to_frames(self.min_crossfade_ms)?;
        let max_frames = self.ms_to_frames(self.max_crossfade_ms)?;
        let range_clamped = requested_frames.clamp(min_frames, max_frames);
        let neighbor_cap = left_frames.min(right_frames) / 2;
        if range_clamped > neighbor_cap {
            Ok((neighbor_cap, true))
        } else {
            Ok((range_clamped, range_clamped != requested_frames))
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TakeLaneRecord {
    pub lane_id: TakeLaneId,
    pub pass_index: u32,
    pub label_zh: String,
    pub start_tick: u64,
    pub end_tick: u64,
    pub pre_handle_frames: u64,
    pub post_handle_frames: u64,
    pub muted: bool,
}

impl TakeLaneRecord {
    pub fn validate(&self) -> Result<(), CompLaneSpecError> {
        if self.start_tick >= self.end_tick {
            return Err(CompLaneSpecError::InvalidRange {
                start_tick: self.start_tick,
                end_tick: self.end_tick,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompSliceRecord {
    pub slice_id: CompSliceId,
    pub take_lane_id: TakeLaneId,
    pub start_tick: u64,
    pub end_tick: u64,
    pub source_offset_frames: u64,
    pub fade_in_frames: u32,
    pub fade_out_frames: u32,
}

impl CompSliceRecord {
    pub fn duration_ticks(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }

    pub fn validate(&self) -> Result<(), CompLaneSpecError> {
        if self.start_tick >= self.end_tick {
            return Err(CompLaneSpecError::InvalidRange {
                start_tick: self.start_tick,
                end_tick: self.end_tick,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeamCrossfadeSpec {
    pub duration_ms: f64,
    pub center_bias: f64,
    pub curve: SeamCurveKind,
    pub zero_cross_snap: bool,
}

impl Default for SeamCrossfadeSpec {
    fn default() -> Self {
        Self {
            duration_ms: 10.0,
            center_bias: 0.0,
            curve: SeamCurveKind::EqualPower,
            zero_cross_snap: true,
        }
    }
}

impl SeamCrossfadeSpec {
    pub fn validate(&self, policy: &CompBoundaryPolicy) -> Result<(), CompLaneSpecError> {
        if !self.duration_ms.is_finite() || !self.center_bias.is_finite() {
            return Err(CompLaneSpecError::NonFiniteCrossfadeParameter);
        }
        if self.duration_ms < policy.min_crossfade_ms || self.duration_ms > policy.max_crossfade_ms
        {
            return Err(CompLaneSpecError::CrossfadeDurationOutOfRange);
        }
        if !(-1.0..=1.0).contains(&self.center_bias) {
            return Err(CompLaneSpecError::CrossfadeBiasOutOfRange);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedSeamWindow {
    pub seam_key: SeamKey,
    pub left_slice_id: CompSliceId,
    pub right_slice_id: CompSliceId,
    pub boundary_tick: u64,
    pub fade_frames: u64,
    pub left_fade_out_frames: u64,
    pub right_fade_in_frames: u64,
    pub curve: SeamCurveKind,
    pub zero_cross_radius_frames: u64,
    pub clamped_by_neighbor: bool,
}

pub fn make_seam_key(left_slice_id: CompSliceId, right_slice_id: CompSliceId) -> SeamKey {
    let mut hash = 0xcbf29ce484222325_u64;
    for byte in left_slice_id.0.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    for byte in right_slice_id.0.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    SeamKey(hash)
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompLanePlan {
    track_id: TrackId,
    track_protected: bool,
    policy: CompBoundaryPolicy,
    lanes: BTreeMap<TakeLaneId, TakeLaneRecord>,
    slices: Vec<CompSliceRecord>,
    seam_overrides: BTreeMap<SeamKey, SeamCrossfadeSpec>,
}

impl CompLanePlan {
    pub fn new(track_id: TrackId, policy: CompBoundaryPolicy) -> Result<Self, CompLaneSpecError> {
        policy.validate()?;
        Ok(Self {
            track_id,
            track_protected: false,
            policy,
            lanes: BTreeMap::new(),
            slices: Vec::new(),
            seam_overrides: BTreeMap::new(),
        })
    }

    pub fn track_id(&self) -> TrackId {
        self.track_id
    }

    pub fn is_protected(&self) -> bool {
        self.track_protected
    }

    pub fn set_protected(&mut self, protected: bool) {
        self.track_protected = protected;
    }

    pub fn policy(&self) -> &CompBoundaryPolicy {
        &self.policy
    }

    pub fn lanes(&self) -> &BTreeMap<TakeLaneId, TakeLaneRecord> {
        &self.lanes
    }

    pub fn slices(&self) -> &[CompSliceRecord] {
        &self.slices
    }

    pub fn seam_overrides(&self) -> &BTreeMap<SeamKey, SeamCrossfadeSpec> {
        &self.seam_overrides
    }

    fn ensure_mutable(&self) -> Result<(), CompLaneSpecError> {
        if self.track_protected {
            return Err(CompLaneSpecError::TrackProtected {
                track_id: self.track_id.0,
            });
        }
        Ok(())
    }

    pub fn register_take_lane(&mut self, lane: TakeLaneRecord) -> Result<(), CompLaneSpecError> {
        self.ensure_mutable()?;
        lane.validate()?;
        if self.lanes.contains_key(&lane.lane_id) {
            return Err(CompLaneSpecError::DuplicateTakeLane {
                lane_id: lane.lane_id.0,
            });
        }
        if self.lanes.len() >= self.policy.max_lanes_per_track {
            return Err(CompLaneSpecError::LaneLimitExceeded {
                max_lanes: self.policy.max_lanes_per_track,
            });
        }
        self.lanes.insert(lane.lane_id, lane);
        Ok(())
    }

    pub fn quick_swipe_assign<F>(
        &mut self,
        lane_id: TakeLaneId,
        start_tick: u64,
        end_tick: u64,
        mut alloc_slice_id: F,
    ) -> Result<Vec<CompSliceRecord>, CompLaneSpecError>
    where
        F: FnMut() -> CompSliceId,
    {
        self.ensure_mutable()?;
        if start_tick >= end_tick {
            return Err(CompLaneSpecError::InvalidRange {
                start_tick,
                end_tick,
            });
        }
        let lane = self
            .lanes
            .get(&lane_id)
            .ok_or(CompLaneSpecError::TakeLaneNotFound { lane_id: lane_id.0 })?;
        if start_tick < lane.start_tick || end_tick > lane.end_tick {
            return Err(CompLaneSpecError::InvalidRange {
                start_tick,
                end_tick,
            });
        }
        let new_offset = self
            .policy
            .ticks_to_frames(start_tick.saturating_sub(lane.start_tick))?;
        let new_slice = CompSliceRecord {
            slice_id: alloc_slice_id(),
            take_lane_id: lane_id,
            start_tick,
            end_tick,
            source_offset_frames: new_offset,
            fade_in_frames: 0,
            fade_out_frames: 0,
        };

        let mut next_slices = Vec::with_capacity(self.slices.len().saturating_add(2));
        for existing in &self.slices {
            if existing.end_tick <= start_tick || existing.start_tick >= end_tick {
                next_slices.push(existing.clone());
                continue;
            }
            if existing.start_tick < start_tick {
                let mut left = existing.clone();
                left.end_tick = start_tick;
                next_slices.push(left);
            }
            if existing.end_tick > end_tick {
                let mut right = existing.clone();
                let delta_ticks = end_tick.saturating_sub(existing.start_tick);
                let delta_frames = self.policy.ticks_to_frames(delta_ticks)?;
                right.slice_id = alloc_slice_id();
                right.start_tick = end_tick;
                right.source_offset_frames = right
                    .source_offset_frames
                    .checked_add(delta_frames)
                    .ok_or(CompLaneSpecError::TickOverflow)?;
                next_slices.push(right);
            }
        }
        next_slices.push(new_slice);
        next_slices.sort_by_key(|slice| (slice.start_tick, slice.end_tick, slice.slice_id));

        if next_slices.len() > self.policy.max_slices_per_comp {
            return Err(CompLaneSpecError::SliceLimitExceeded {
                max_slices: self.policy.max_slices_per_comp,
            });
        }

        let mut prev_id = None;
        for slice in &next_slices {
            if let Some(last) = prev_id
                && last == slice.slice_id
            {
                return Err(CompLaneSpecError::DuplicateSliceId {
                    slice_id: slice.slice_id.0,
                });
            }
            prev_id = Some(slice.slice_id);
        }

        self.slices = next_slices;
        self.validate_invariants()?;
        Ok(self.slices.clone())
    }

    pub fn split_slice_at(
        &mut self,
        slice_id: CompSliceId,
        right_slice_id: CompSliceId,
        split_tick: u64,
    ) -> Result<(CompSliceRecord, CompSliceRecord), CompLaneSpecError> {
        self.ensure_mutable()?;
        if self.slices.iter().any(|s| s.slice_id == right_slice_id) {
            return Err(CompLaneSpecError::DuplicateSliceId {
                slice_id: right_slice_id.0,
            });
        }
        if self.slices.len() >= self.policy.max_slices_per_comp {
            return Err(CompLaneSpecError::SliceLimitExceeded {
                max_slices: self.policy.max_slices_per_comp,
            });
        }
        let pos = self
            .slices
            .iter()
            .position(|s| s.slice_id == slice_id)
            .ok_or(CompLaneSpecError::SliceNotFound {
                slice_id: slice_id.0,
            })?;
        let target = &self.slices[pos];
        if split_tick <= target.start_tick || split_tick >= target.end_tick {
            return Err(CompLaneSpecError::SplitOutOfRange {
                split_tick,
                start_tick: target.start_tick,
                end_tick: target.end_tick,
            });
        }
        let delta_frames = self
            .policy
            .ticks_to_frames(split_tick.saturating_sub(target.start_tick))?;
        let right_offset = target
            .source_offset_frames
            .checked_add(delta_frames)
            .ok_or(CompLaneSpecError::TickOverflow)?;
        let left = CompSliceRecord {
            slice_id: target.slice_id,
            take_lane_id: target.take_lane_id,
            start_tick: target.start_tick,
            end_tick: split_tick,
            source_offset_frames: target.source_offset_frames,
            fade_in_frames: target.fade_in_frames,
            fade_out_frames: 0,
        };
        let right = CompSliceRecord {
            slice_id: right_slice_id,
            take_lane_id: target.take_lane_id,
            start_tick: split_tick,
            end_tick: target.end_tick,
            source_offset_frames: right_offset,
            fade_in_frames: 0,
            fade_out_frames: target.fade_out_frames,
        };
        self.slices[pos] = left.clone();
        self.slices.insert(pos + 1, right.clone());
        self.validate_invariants()?;
        Ok((left, right))
    }

    pub fn slide_seam(
        &mut self,
        left_slice_id: CompSliceId,
        right_slice_id: CompSliceId,
        new_boundary_tick: u64,
    ) -> Result<(CompSliceRecord, CompSliceRecord), CompLaneSpecError> {
        self.ensure_mutable()?;
        let left_pos = self
            .slices
            .iter()
            .position(|s| s.slice_id == left_slice_id)
            .ok_or(CompLaneSpecError::SliceNotFound {
                slice_id: left_slice_id.0,
            })?;
        let right_pos = self
            .slices
            .iter()
            .position(|s| s.slice_id == right_slice_id)
            .ok_or(CompLaneSpecError::SliceNotFound {
                slice_id: right_slice_id.0,
            })?;
        if right_pos != left_pos + 1 {
            return Err(CompLaneSpecError::SeamNotAdjacent {
                left_slice_id: left_slice_id.0,
                right_slice_id: right_slice_id.0,
            });
        }
        let left_old = self.slices[left_pos].clone();
        let right_old = self.slices[right_pos].clone();
        if left_old.end_tick != right_old.start_tick {
            return Err(CompLaneSpecError::SeamNotAdjacent {
                left_slice_id: left_slice_id.0,
                right_slice_id: right_slice_id.0,
            });
        }
        if new_boundary_tick <= left_old.start_tick || new_boundary_tick >= right_old.end_tick {
            return Err(CompLaneSpecError::InvalidBoundaryTick {
                boundary_tick: new_boundary_tick,
            });
        }
        let left_lane =
            self.lanes
                .get(&left_old.take_lane_id)
                .ok_or(CompLaneSpecError::TakeLaneNotFound {
                    lane_id: left_old.take_lane_id.0,
                })?;
        let right_lane =
            self.lanes
                .get(&right_old.take_lane_id)
                .ok_or(CompLaneSpecError::TakeLaneNotFound {
                    lane_id: right_old.take_lane_id.0,
                })?;

        let old_boundary = left_old.end_tick;
        let new_right_offset = if new_boundary_tick > old_boundary {
            let extend_frames = self
                .policy
                .ticks_to_frames(new_boundary_tick.saturating_sub(old_boundary))?;
            if extend_frames > left_lane.post_handle_frames {
                return Err(CompLaneSpecError::HandleExhausted {
                    required_frames: extend_frames,
                    available_frames: left_lane.post_handle_frames,
                });
            }
            right_old
                .source_offset_frames
                .checked_add(extend_frames)
                .ok_or(CompLaneSpecError::TickOverflow)?
        } else {
            let retreat_frames = self
                .policy
                .ticks_to_frames(old_boundary.saturating_sub(new_boundary_tick))?;
            if retreat_frames > right_lane.pre_handle_frames {
                return Err(CompLaneSpecError::HandleExhausted {
                    required_frames: retreat_frames,
                    available_frames: right_lane.pre_handle_frames,
                });
            }
            if retreat_frames > right_old.source_offset_frames {
                return Err(CompLaneSpecError::HandleExhausted {
                    required_frames: retreat_frames,
                    available_frames: right_old.source_offset_frames,
                });
            }
            right_old
                .source_offset_frames
                .saturating_sub(retreat_frames)
        };

        let left_new = CompSliceRecord {
            end_tick: new_boundary_tick,
            ..left_old
        };
        let right_new = CompSliceRecord {
            start_tick: new_boundary_tick,
            source_offset_frames: new_right_offset,
            ..right_old
        };
        self.slices[left_pos] = left_new.clone();
        self.slices[right_pos] = right_new.clone();
        self.validate_invariants()?;
        Ok((left_new, right_new))
    }

    pub fn set_seam_crossfade(
        &mut self,
        seam_key: SeamKey,
        spec: SeamCrossfadeSpec,
    ) -> Result<(), CompLaneSpecError> {
        self.ensure_mutable()?;
        spec.validate(&self.policy)?;
        self.seam_overrides.insert(seam_key, spec);
        Ok(())
    }

    pub fn resolve_seams(&self) -> Result<Vec<ResolvedSeamWindow>, CompLaneSpecError> {
        self.validate_invariants()?;
        let zero_cross_radius_frames =
            self.policy.ms_to_frames(self.policy.zero_cross_radius_ms)?;
        let mut resolved = Vec::new();
        for pair in self.slices.windows(2) {
            let left = &pair[0];
            let right = &pair[1];
            if left.end_tick != right.start_tick || left.take_lane_id == right.take_lane_id {
                continue;
            }
            let seam_key = make_seam_key(left.slice_id, right.slice_id);
            let spec = self
                .seam_overrides
                .get(&seam_key)
                .copied()
                .unwrap_or(SeamCrossfadeSpec {
                    duration_ms: self.policy.default_crossfade_ms,
                    center_bias: 0.0,
                    curve: SeamCurveKind::EqualPower,
                    zero_cross_snap: true,
                });
            spec.validate(&self.policy)?;
            let left_frames = self.policy.ticks_to_frames(left.duration_ticks())?;
            let right_frames = self.policy.ticks_to_frames(right.duration_ticks())?;
            let requested_frames = self.policy.ms_to_frames(spec.duration_ms)?;
            let (fade_frames, clamped_by_neighbor) =
                self.policy
                    .clamp_crossfade_frames(requested_frames, left_frames, right_frames)?;
            let left_ratio = (1.0 - spec.center_bias) * 0.5;
            let left_fade_out_frames = ((fade_frames as f64) * left_ratio)
                .round()
                .clamp(0.0, fade_frames as f64) as u64;
            let right_fade_in_frames = fade_frames.saturating_sub(left_fade_out_frames);
            resolved.push(ResolvedSeamWindow {
                seam_key,
                left_slice_id: left.slice_id,
                right_slice_id: right.slice_id,
                boundary_tick: left.end_tick,
                fade_frames,
                left_fade_out_frames,
                right_fade_in_frames,
                curve: spec.curve,
                zero_cross_radius_frames: if spec.zero_cross_snap {
                    zero_cross_radius_frames
                } else {
                    0
                },
                clamped_by_neighbor,
            });
        }
        Ok(resolved)
    }

    pub fn validate_invariants(&self) -> Result<(), CompLaneSpecError> {
        self.policy.validate()?;
        if self.lanes.len() > self.policy.max_lanes_per_track {
            return Err(CompLaneSpecError::LaneLimitExceeded {
                max_lanes: self.policy.max_lanes_per_track,
            });
        }
        if self.slices.len() > self.policy.max_slices_per_comp {
            return Err(CompLaneSpecError::SliceLimitExceeded {
                max_slices: self.policy.max_slices_per_comp,
            });
        }
        for lane in self.lanes.values() {
            lane.validate()?;
        }
        for slice in &self.slices {
            slice.validate()?;
            if !self.lanes.contains_key(&slice.take_lane_id) {
                return Err(CompLaneSpecError::TakeLaneNotFound {
                    lane_id: slice.take_lane_id.0,
                });
            }
        }
        for pair in self.slices.windows(2) {
            if pair[0].end_tick > pair[1].start_tick {
                return Err(CompLaneSpecError::OverlappingSlices {
                    left_slice_id: pair[0].slice_id.0,
                    right_slice_id: pair[1].slice_id.0,
                });
            }
        }
        Ok(())
    }
}
