use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LaunchMode {
    Trigger,
    Gate,
    Toggle,
    Repeat,
    Legato,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum QuantizeGrid {
    None,
    Bar,
    Beat,
    HalfBeat,
    QuarterBeat,
    CustomTicks(u64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopRegion {
    pub start_tick: u64,
    pub length_tick: u64,
    pub enabled: bool,
}

impl LoopRegion {
    pub fn disabled() -> Self {
        Self {
            start_tick: 0,
            length_tick: 0,
            enabled: false,
        }
    }

    pub fn new(start_tick: u64, length_tick: u64) -> Self {
        Self {
            start_tick,
            length_tick,
            enabled: true,
        }
    }

    pub fn end_tick(&self) -> Result<u64, LegatoSyncError> {
        self.start_tick
            .checked_add(self.length_tick)
            .ok_or(LegatoSyncError::TickOverflow)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipTimingSpec {
    pub clip_id: u64,
    pub track_id: u32,
    pub total_length_tick: u64,
    pub loop_region: LoopRegion,
    pub start_offset_tick: u64,
    pub warp_enabled: bool,
    pub launch_mode: LaunchMode,
    pub quantize_grid: QuantizeGrid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActivePlaybackState {
    pub clip_id: u64,
    pub track_id: u32,
    pub playhead_tick: u64,
    pub elapsed_since_launch_tick: u64,
    pub loop_wrap_count: u64,
    pub is_playing: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LegatoOffsetRequest {
    pub source: ActivePlaybackState,
    pub target: ClipTimingSpec,
    pub launch_tick: u64,
    pub tempo_bpm_milli: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LegatoAlignmentKind {
    DirectRestart,
    InheritedPhase,
    LoopWrappedPhase,
    QuantizedCarryOver,
    ClampedToOneShotEnd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LegatoOffsetPlan {
    pub source_clip_id: u64,
    pub target_clip_id: u64,
    pub track_id: u32,
    pub resolved_start_tick: u64,
    pub phase_delta_tick: u64,
    pub loop_wrap_count: u64,
    pub alignment_kind: LegatoAlignmentKind,
    pub quantized_launch_tick: u64,
    pub remaining_until_loop_end_tick: u64,
    pub seamless_phase_locked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LegatoSyncError {
    InvalidPpq,
    InvalidTempo,
    InvalidClipLength {
        clip_id: u64,
    },
    InvalidLoopLength {
        clip_id: u64,
    },
    LoopOutOfBounds {
        clip_id: u64,
        loop_end: u64,
        total_length: u64,
    },
    StartOffsetOutOfBounds {
        clip_id: u64,
        start_offset: u64,
        total_length: u64,
    },
    InvalidCustomQuantizeTicks,
    TrackMismatch {
        source_track_id: u32,
        target_track_id: u32,
    },
    SourceNotPlaying {
        source_clip_id: u64,
    },
    TickOverflow,
    TrackNotActive {
        track_id: u32,
    },
}

impl fmt::Display for LegatoSyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq => write!(f, "每四分音符脉冲数必须大于零"),
            Self::InvalidTempo => write!(f, "速度值必须大于零"),
            Self::InvalidClipLength { clip_id } => {
                write!(f, "片段 {} 的总长度必须大于零", clip_id)
            }
            Self::InvalidLoopLength { clip_id } => {
                write!(f, "片段 {} 的循环区间长度必须大于零", clip_id)
            }
            Self::LoopOutOfBounds {
                clip_id,
                loop_end,
                total_length,
            } => write!(
                f,
                "片段 {} 的循环终点 {} 超出总长度 {}",
                clip_id, loop_end, total_length
            ),
            Self::StartOffsetOutOfBounds {
                clip_id,
                start_offset,
                total_length,
            } => write!(
                f,
                "片段 {} 的起始偏移 {} 超出总长度 {}",
                clip_id, start_offset, total_length
            ),
            Self::InvalidCustomQuantizeTicks => write!(f, "自定义量化网格步长必须大于零"),
            Self::TrackMismatch {
                source_track_id,
                target_track_id,
            } => write!(
                f,
                "连奏切换源音轨 {} 与目标音轨 {} 不一致",
                source_track_id, target_track_id
            ),
            Self::SourceNotPlaying { source_clip_id } => {
                write!(f, "源片段 {} 当前未处于播放状态", source_clip_id)
            }
            Self::TickOverflow => write!(f, "时间脉冲计算发生整型溢出"),
            Self::TrackNotActive { track_id } => {
                write!(f, "音轨 {} 当前没有活动中的播放状态", track_id)
            }
        }
    }
}

impl std::error::Error for LegatoSyncError {}

pub fn default_ppq() -> u64 {
    960
}

pub fn beats_per_bar() -> u64 {
    4
}

pub fn validate_loop_region(
    clip_id: u64,
    region: &LoopRegion,
    total_length_tick: u64,
) -> Result<(), LegatoSyncError> {
    if !region.enabled {
        return Ok(());
    }
    if region.length_tick == 0 {
        return Err(LegatoSyncError::InvalidLoopLength { clip_id });
    }
    let loop_end = region.end_tick()?;
    if loop_end > total_length_tick {
        return Err(LegatoSyncError::LoopOutOfBounds {
            clip_id,
            loop_end,
            total_length: total_length_tick,
        });
    }
    Ok(())
}

pub fn validate_clip_spec(spec: &ClipTimingSpec) -> Result<(), LegatoSyncError> {
    if spec.total_length_tick == 0 {
        return Err(LegatoSyncError::InvalidClipLength {
            clip_id: spec.clip_id,
        });
    }
    if spec.start_offset_tick >= spec.total_length_tick {
        return Err(LegatoSyncError::StartOffsetOutOfBounds {
            clip_id: spec.clip_id,
            start_offset: spec.start_offset_tick,
            total_length: spec.total_length_tick,
        });
    }
    validate_loop_region(spec.clip_id, &spec.loop_region, spec.total_length_tick)?;
    if let QuantizeGrid::CustomTicks(0) = spec.quantize_grid {
        return Err(LegatoSyncError::InvalidCustomQuantizeTicks);
    }
    Ok(())
}

pub fn grid_step_ticks(ppq: u64, grid: QuantizeGrid) -> Result<u64, LegatoSyncError> {
    if ppq == 0 {
        return Err(LegatoSyncError::InvalidPpq);
    }
    match grid {
        QuantizeGrid::None => Ok(1),
        QuantizeGrid::Bar => ppq
            .checked_mul(beats_per_bar())
            .ok_or(LegatoSyncError::TickOverflow),
        QuantizeGrid::Beat => Ok(ppq),
        QuantizeGrid::HalfBeat => Ok((ppq / 2).max(1)),
        QuantizeGrid::QuarterBeat => Ok((ppq / 4).max(1)),
        QuantizeGrid::CustomTicks(step) => {
            if step == 0 {
                Err(LegatoSyncError::InvalidCustomQuantizeTicks)
            } else {
                Ok(step)
            }
        }
    }
}

pub fn compute_quantized_launch_tick(
    current_tick: u64,
    ppq: u64,
    grid: QuantizeGrid,
) -> Result<u64, LegatoSyncError> {
    let step = grid_step_ticks(ppq, grid)?;
    if matches!(grid, QuantizeGrid::None) {
        return Ok(current_tick);
    }
    let remainder = current_tick % step;
    if remainder == 0 {
        Ok(current_tick)
    } else {
        current_tick
            .checked_add(step - remainder)
            .ok_or(LegatoSyncError::TickOverflow)
    }
}

pub fn wrap_tick_into_loop(
    clip_id: u64,
    raw_tick: u64,
    region: &LoopRegion,
) -> Result<(u64, u64), LegatoSyncError> {
    if !region.enabled {
        return Ok((raw_tick, 0));
    }
    if region.length_tick == 0 {
        return Err(LegatoSyncError::InvalidLoopLength { clip_id });
    }
    if raw_tick < region.start_tick {
        return Ok((raw_tick, 0));
    }
    let offset_from_loop_start = raw_tick - region.start_tick;
    let wrap_count = offset_from_loop_start / region.length_tick;
    let wrapped_offset = offset_from_loop_start % region.length_tick;
    let wrapped_tick = region
        .start_tick
        .checked_add(wrapped_offset)
        .ok_or(LegatoSyncError::TickOverflow)?;
    Ok((wrapped_tick, wrap_count))
}

pub fn compute_legato_offset_plan(
    request: &LegatoOffsetRequest,
    ppq: u64,
) -> Result<LegatoOffsetPlan, LegatoSyncError> {
    if ppq == 0 {
        return Err(LegatoSyncError::InvalidPpq);
    }
    if request.tempo_bpm_milli == 0 {
        return Err(LegatoSyncError::InvalidTempo);
    }
    validate_clip_spec(&request.target)?;
    if request.source.track_id != request.target.track_id {
        return Err(LegatoSyncError::TrackMismatch {
            source_track_id: request.source.track_id,
            target_track_id: request.target.track_id,
        });
    }
    if !request.source.is_playing {
        return Err(LegatoSyncError::SourceNotPlaying {
            source_clip_id: request.source.clip_id,
        });
    }

    let quantized_launch_tick =
        compute_quantized_launch_tick(request.launch_tick, ppq, request.target.quantize_grid)?;
    let carry_over_tick = quantized_launch_tick - request.launch_tick;

    if request.target.launch_mode != LaunchMode::Legato {
        let remaining = if request.target.loop_region.enabled {
            let loop_end = request.target.loop_region.end_tick()?;
            loop_end.saturating_sub(request.target.start_offset_tick)
        } else {
            request
                .target
                .total_length_tick
                .saturating_sub(request.target.start_offset_tick)
        };
        return Ok(LegatoOffsetPlan {
            source_clip_id: request.source.clip_id,
            target_clip_id: request.target.clip_id,
            track_id: request.target.track_id,
            resolved_start_tick: request.target.start_offset_tick,
            phase_delta_tick: 0,
            loop_wrap_count: 0,
            alignment_kind: LegatoAlignmentKind::DirectRestart,
            quantized_launch_tick,
            remaining_until_loop_end_tick: remaining,
            seamless_phase_locked: false,
        });
    }

    let inherited_phase = request
        .source
        .playhead_tick
        .checked_add(carry_over_tick)
        .ok_or(LegatoSyncError::TickOverflow)?;

    let raw_target_tick = request
        .target
        .start_offset_tick
        .checked_add(inherited_phase)
        .ok_or(LegatoSyncError::TickOverflow)?;

    if request.target.loop_region.enabled {
        let (wrapped_tick, wrap_count) = wrap_tick_into_loop(
            request.target.clip_id,
            raw_target_tick,
            &request.target.loop_region,
        )?;
        let loop_end = request.target.loop_region.end_tick()?;
        let remaining = loop_end.saturating_sub(wrapped_tick);
        let alignment_kind = if wrap_count > 0 {
            LegatoAlignmentKind::LoopWrappedPhase
        } else if carry_over_tick > 0 {
            LegatoAlignmentKind::QuantizedCarryOver
        } else {
            LegatoAlignmentKind::InheritedPhase
        };
        Ok(LegatoOffsetPlan {
            source_clip_id: request.source.clip_id,
            target_clip_id: request.target.clip_id,
            track_id: request.target.track_id,
            resolved_start_tick: wrapped_tick,
            phase_delta_tick: inherited_phase,
            loop_wrap_count: wrap_count,
            alignment_kind,
            quantized_launch_tick,
            remaining_until_loop_end_tick: remaining,
            seamless_phase_locked: true,
        })
    } else if raw_target_tick >= request.target.total_length_tick {
        Ok(LegatoOffsetPlan {
            source_clip_id: request.source.clip_id,
            target_clip_id: request.target.clip_id,
            track_id: request.target.track_id,
            resolved_start_tick: request.target.total_length_tick,
            phase_delta_tick: inherited_phase,
            loop_wrap_count: 0,
            alignment_kind: LegatoAlignmentKind::ClampedToOneShotEnd,
            quantized_launch_tick,
            remaining_until_loop_end_tick: 0,
            seamless_phase_locked: false,
        })
    } else {
        let alignment_kind = if carry_over_tick > 0 {
            LegatoAlignmentKind::QuantizedCarryOver
        } else {
            LegatoAlignmentKind::InheritedPhase
        };
        Ok(LegatoOffsetPlan {
            source_clip_id: request.source.clip_id,
            target_clip_id: request.target.clip_id,
            track_id: request.target.track_id,
            resolved_start_tick: raw_target_tick,
            phase_delta_tick: inherited_phase,
            loop_wrap_count: 0,
            alignment_kind,
            quantized_launch_tick,
            remaining_until_loop_end_tick: request.target.total_length_tick - raw_target_tick,
            seamless_phase_locked: true,
        })
    }
}

#[derive(Debug, Clone, Default)]
pub struct TrackLegatoLedger {
    active_by_track: BTreeMap<u32, ActivePlaybackState>,
    wrapped_clip_ids: BTreeSet<u64>,
    audit_history: Vec<LegatoOffsetPlan>,
}

impl TrackLegatoLedger {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_active(&mut self, state: ActivePlaybackState) {
        self.active_by_track.insert(state.track_id, state);
    }

    pub fn active_state(&self, track_id: u32) -> Option<&ActivePlaybackState> {
        self.active_by_track.get(&track_id)
    }

    pub fn active_count(&self) -> usize {
        self.active_by_track.len()
    }

    pub fn wrapped_clip_ids(&self) -> &BTreeSet<u64> {
        &self.wrapped_clip_ids
    }

    pub fn audit_history(&self) -> &[LegatoOffsetPlan] {
        &self.audit_history
    }

    pub fn launch_clip(
        &mut self,
        target: ClipTimingSpec,
        launch_tick: u64,
        tempo_bpm_milli: u32,
        ppq: u64,
    ) -> Result<LegatoOffsetPlan, LegatoSyncError> {
        let source =
            *self
                .active_by_track
                .get(&target.track_id)
                .ok_or(LegatoSyncError::TrackNotActive {
                    track_id: target.track_id,
                })?;
        let request = LegatoOffsetRequest {
            source,
            target,
            launch_tick,
            tempo_bpm_milli,
        };
        let plan = compute_legato_offset_plan(&request, ppq)?;
        if plan.loop_wrap_count > 0 {
            self.wrapped_clip_ids.insert(plan.target_clip_id);
        }
        let next_state = ActivePlaybackState {
            clip_id: target.clip_id,
            track_id: target.track_id,
            playhead_tick: plan.resolved_start_tick,
            elapsed_since_launch_tick: 0,
            loop_wrap_count: plan.loop_wrap_count,
            is_playing: plan.alignment_kind != LegatoAlignmentKind::ClampedToOneShotEnd,
        };
        self.active_by_track.insert(target.track_id, next_state);
        self.audit_history.push(plan);
        Ok(plan)
    }

    pub fn advance_track(
        &mut self,
        track_id: u32,
        delta_ticks: u64,
        region: &LoopRegion,
    ) -> Result<ActivePlaybackState, LegatoSyncError> {
        let state = self
            .active_by_track
            .get_mut(&track_id)
            .ok_or(LegatoSyncError::TrackNotActive { track_id })?;
        if !state.is_playing {
            return Ok(*state);
        }
        let next_raw = state
            .playhead_tick
            .checked_add(delta_ticks)
            .ok_or(LegatoSyncError::TickOverflow)?;
        let (wrapped_tick, extra_wraps) = wrap_tick_into_loop(state.clip_id, next_raw, region)?;
        state.playhead_tick = wrapped_tick;
        state.elapsed_since_launch_tick = state
            .elapsed_since_launch_tick
            .checked_add(delta_ticks)
            .ok_or(LegatoSyncError::TickOverflow)?;
        state.loop_wrap_count = state
            .loop_wrap_count
            .checked_add(extra_wraps)
            .ok_or(LegatoSyncError::TickOverflow)?;
        if extra_wraps > 0 {
            self.wrapped_clip_ids.insert(state.clip_id);
        }
        Ok(*state)
    }
}

#[cfg(test)]
mod tests;
