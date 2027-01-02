use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AutomationWriteMode {
    Read,
    Write,
    Touch,
    Latch,
    Trim,
    Preview,
}

impl AutomationWriteMode {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Read => "读取",
            Self::Write => "写入",
            Self::Touch => "触碰",
            Self::Latch => "锁存",
            Self::Trim => "微调",
            Self::Preview => "预览",
        }
    }

    pub fn is_writable(self) -> bool {
        !matches!(self, Self::Read)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WriteDowngradeTarget {
    Touch,
    Latch,
}

impl WriteDowngradeTarget {
    pub fn into_mode(self) -> AutomationWriteMode {
        match self {
            Self::Touch => AutomationWriteMode::Touch,
            Self::Latch => AutomationWriteMode::Latch,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RampCurve {
    Linear,
    EqualPower,
    SCurve,
}

impl RampCurve {
    pub fn shape(self, t: f64) -> f64 {
        let clamped = t.clamp(0.0, 1.0);
        match self {
            Self::Linear => clamped,
            Self::EqualPower => (clamped * core::f64::consts::FRAC_PI_2).sin(),
            Self::SCurve => clamped * clamped * (3.0 - 2.0 * clamped),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictResolution {
    RejectConflict,
    LatestWriterWins,
    HigherPriorityWins,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LaneError {
    InvalidTimeRange {
        start_ms: f64,
        end_ms: f64,
    },
    InvalidNormalizedValue {
        value: f64,
    },
    InvalidRampDurationMs {
        ramp_ms: f64,
    },
    InvalidTimestamp {
        time_ms: f64,
    },
    InvalidDeltaOffset {
        delta: f64,
    },
    LaneNotFound {
        lane_id: u64,
    },
    DuplicateLaneId {
        lane_id: u64,
    },
    WriterNotActive {
        lane_id: u64,
        writer_id: u64,
    },
    ReadOnlyMode {
        lane_id: u64,
    },
    PreviewBufferEmpty {
        lane_id: u64,
    },
    ConcurrentWriteConflict {
        lane_id: u64,
        existing_writer_id: u64,
        incoming_writer_id: u64,
    },
    UnsupportedModeOperation {
        lane_id: u64,
        mode: AutomationWriteMode,
        operation: &'static str,
    },
    PlaybackNotActive {
        lane_id: u64,
    },
    InvalidTimelineEnd {
        timeline_end_ms: f64,
    },
}

impl fmt::Display for LaneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTimeRange { start_ms, end_ms } => {
                write!(f, "时间范围非法：起点 {start_ms} 毫秒，终点 {end_ms} 毫秒")
            }
            Self::InvalidNormalizedValue { value } => {
                write!(f, "归一化参数值非法：{value}，必须位于 0.0 到 1.0 之间")
            }
            Self::InvalidRampDurationMs { ramp_ms } => {
                write!(f, "自动回落斜坡时长非法：{ramp_ms} 毫秒，必须为有限非负值")
            }
            Self::InvalidTimestamp { time_ms } => {
                write!(f, "时间戳非法：{time_ms} 毫秒，必须为有限非负值")
            }
            Self::InvalidDeltaOffset { delta } => {
                write!(f, "相对微调偏移量非法：{delta}，必须位于 -1.0 到 1.0 之间")
            }
            Self::LaneNotFound { lane_id } => {
                write!(f, "未找到编号为 {lane_id} 的自动化轨道")
            }
            Self::DuplicateLaneId { lane_id } => {
                write!(f, "自动化轨道编号 {lane_id} 重复注册")
            }
            Self::WriterNotActive { lane_id, writer_id } => {
                write!(f, "轨道 {lane_id} 上写入者 {writer_id} 当前未激活")
            }
            Self::ReadOnlyMode { lane_id } => {
                write!(f, "轨道 {lane_id} 处于读取模式，禁止写入")
            }
            Self::PreviewBufferEmpty { lane_id } => {
                write!(f, "轨道 {lane_id} 的预览沙盒暂存区为空，无法执行一键写入")
            }
            Self::ConcurrentWriteConflict {
                lane_id,
                existing_writer_id,
                incoming_writer_id,
            } => {
                write!(
                    f,
                    "轨道 {lane_id} 发生并发覆写冲突：当前写入者 {existing_writer_id}，新写入者 {incoming_writer_id}"
                )
            }
            Self::UnsupportedModeOperation {
                lane_id,
                mode,
                operation,
            } => {
                write!(
                    f,
                    "轨道 {lane_id} 当前处于{}模式，不支持操作「{operation}」",
                    mode.display_name()
                )
            }
            Self::PlaybackNotActive { lane_id } => {
                write!(f, "轨道 {lane_id} 需要播放处于运行状态才能执行该操作")
            }
            Self::InvalidTimelineEnd { timeline_end_ms } => {
                write!(f, "时间轴终点非法：{timeline_end_ms} 毫秒，必须为正有限值")
            }
        }
    }
}

impl Error for LaneError {}

fn validate_unit_value(value: f64) -> Result<f64, LaneError> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(LaneError::InvalidNormalizedValue { value });
    }
    Ok(value)
}

fn validate_timestamp(time_ms: f64) -> Result<f64, LaneError> {
    if !time_ms.is_finite() || time_ms < 0.0 {
        return Err(LaneError::InvalidTimestamp { time_ms });
    }
    Ok(time_ms)
}

fn validate_delta(delta: f64) -> Result<f64, LaneError> {
    if !delta.is_finite() || !(-1.0..=1.0).contains(&delta) {
        return Err(LaneError::InvalidDeltaOffset { delta });
    }
    Ok(delta)
}

fn validate_time_range(start_ms: f64, end_ms: f64) -> Result<(f64, f64), LaneError> {
    if !start_ms.is_finite() || !end_ms.is_finite() || start_ms < 0.0 || end_ms < start_ms {
        return Err(LaneError::InvalidTimeRange { start_ms, end_ms });
    }
    Ok((start_ms, end_ms))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnvelopePoint {
    pub time_ms: f64,
    pub value: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationEnvelope {
    points: Vec<EnvelopePoint>,
    default_value: f64,
}

impl AutomationEnvelope {
    pub fn new(default_value: f64) -> Result<Self, LaneError> {
        let value = validate_unit_value(default_value)?;
        Ok(Self {
            points: Vec::new(),
            default_value: value,
        })
    }

    pub fn points(&self) -> &[EnvelopePoint] {
        &self.points
    }

    pub fn default_value(&self) -> f64 {
        self.default_value
    }

    pub fn set_point(&mut self, time_ms: f64, value: f64) -> Result<(), LaneError> {
        let t = validate_timestamp(time_ms)?;
        let v = validate_unit_value(value)?;
        let eps = 1e-6;
        if let Some(pos) = self
            .points
            .iter()
            .position(|p| (p.time_ms - t).abs() <= eps)
        {
            self.points[pos] = EnvelopePoint {
                time_ms: t,
                value: v,
            };
        } else {
            self.points.push(EnvelopePoint {
                time_ms: t,
                value: v,
            });
            self.points.sort_by(|a, b| a.time_ms.total_cmp(&b.time_ms));
        }
        Ok(())
    }

    pub fn sample_at(&self, time_ms: f64) -> f64 {
        let t = if time_ms.is_finite() && time_ms >= 0.0 {
            time_ms
        } else {
            0.0
        };
        if self.points.is_empty() {
            return self.default_value;
        }
        if t <= self.points[0].time_ms {
            return self.points[0].value;
        }
        if let Some(last) = self.points.last()
            && t >= last.time_ms
        {
            return last.value;
        }
        for window in self.points.windows(2) {
            let left = window[0];
            let right = window[1];
            if t >= left.time_ms && t <= right.time_ms {
                let span = right.time_ms - left.time_ms;
                if span <= 1e-9 {
                    return right.value;
                }
                let ratio = ((t - left.time_ms) / span).clamp(0.0, 1.0);
                return left.value + (right.value - left.value) * ratio;
            }
        }
        self.default_value
    }

    pub fn overwrite_segment(
        &mut self,
        start_ms: f64,
        end_ms: f64,
        value: f64,
    ) -> Result<usize, LaneError> {
        let (s, e) = validate_time_range(start_ms, end_ms)?;
        let v = validate_unit_value(value)?;
        let eps = 1e-6;
        let before = self.points.len();
        self.points
            .retain(|p| p.time_ms < s - eps || p.time_ms > e + eps);
        let removed = before.saturating_sub(self.points.len());
        self.set_point(s, v)?;
        if (e - s).abs() > eps {
            self.set_point(e, v)?;
        }
        Ok(removed)
    }

    pub fn apply_delta_segment(
        &mut self,
        start_ms: f64,
        end_ms: f64,
        delta: f64,
    ) -> Result<(), LaneError> {
        let (s, e) = validate_time_range(start_ms, end_ms)?;
        let d = validate_delta(delta)?;
        let base_start = self.sample_at(s);
        let base_end = self.sample_at(e);
        let eps = 1e-6;
        for point in &mut self.points {
            if point.time_ms >= s - eps && point.time_ms <= e + eps {
                point.value = (point.value + d).clamp(0.0, 1.0);
            }
        }
        self.set_point(s, (base_start + d).clamp(0.0, 1.0))?;
        if (e - s).abs() > eps {
            self.set_point(e, (base_end + d).clamp(0.0, 1.0))?;
        }
        Ok(())
    }

    pub fn clear(&mut self) {
        self.points.clear();
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutoReturnConfig {
    pub ramp_ms: f64,
    pub curve: RampCurve,
}

impl AutoReturnConfig {
    pub fn new(ramp_ms: f64, curve: RampCurve) -> Result<Self, LaneError> {
        if !ramp_ms.is_finite() || ramp_ms < 0.0 {
            return Err(LaneError::InvalidRampDurationMs { ramp_ms });
        }
        Ok(Self { ramp_ms, curve })
    }
}

impl Default for AutoReturnConfig {
    fn default() -> Self {
        Self {
            ramp_ms: 250.0,
            curve: RampCurve::Linear,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TouchReturnState {
    pub lane_id: u64,
    pub release_time_ms: f64,
    pub end_time_ms: f64,
    pub start_value: f64,
    pub target_value: f64,
    pub ramp_ms: f64,
    pub curve: RampCurve,
}

impl TouchReturnState {
    pub fn sample_at(&self, time_ms: f64) -> f64 {
        if self.ramp_ms <= 0.0 || time_ms >= self.end_time_ms {
            return self.target_value;
        }
        if time_ms <= self.release_time_ms {
            return self.start_value;
        }
        let progress = ((time_ms - self.release_time_ms) / self.ramp_ms).clamp(0.0, 1.0);
        let shaped = self.curve.shape(progress);
        self.start_value + (self.target_value - self.start_value) * shaped
    }

    pub fn is_finished(&self, time_ms: f64) -> bool {
        time_ms >= self.end_time_ms
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LatchState {
    pub lane_id: u64,
    pub start_time_ms: f64,
    pub held_value: f64,
    pub active: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreviewDeltaSpan {
    pub start_ms: f64,
    pub end_ms: f64,
    pub delta: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PreviewSandbox {
    staged_points: BTreeMap<u64, Vec<EnvelopePoint>>,
    staged_deltas: BTreeMap<u64, Vec<PreviewDeltaSpan>>,
}

impl PreviewSandbox {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn stage_point(&mut self, lane_id: u64, time_ms: f64, value: f64) -> Result<(), LaneError> {
        let t = validate_timestamp(time_ms)?;
        let v = validate_unit_value(value)?;
        let entry = self.staged_points.entry(lane_id).or_default();
        entry.push(EnvelopePoint {
            time_ms: t,
            value: v,
        });
        entry.sort_by(|a, b| a.time_ms.total_cmp(&b.time_ms));
        Ok(())
    }

    pub fn stage_delta(
        &mut self,
        lane_id: u64,
        start_ms: f64,
        end_ms: f64,
        delta: f64,
    ) -> Result<(), LaneError> {
        let (s, e) = validate_time_range(start_ms, end_ms)?;
        let d = validate_delta(delta)?;
        let entry = self.staged_deltas.entry(lane_id).or_default();
        entry.push(PreviewDeltaSpan {
            start_ms: s,
            end_ms: e,
            delta: d,
        });
        Ok(())
    }

    pub fn has_staged_data(&self, lane_id: u64) -> bool {
        let has_points = self
            .staged_points
            .get(&lane_id)
            .is_some_and(|v| !v.is_empty());
        let has_deltas = self
            .staged_deltas
            .get(&lane_id)
            .is_some_and(|v| !v.is_empty());
        has_points || has_deltas
    }

    pub fn staged_point_count(&self, lane_id: u64) -> usize {
        self.staged_points.get(&lane_id).map_or(0, Vec::len)
    }

    pub fn staged_delta_count(&self, lane_id: u64) -> usize {
        self.staged_deltas.get(&lane_id).map_or(0, Vec::len)
    }

    pub fn discard_lane(&mut self, lane_id: u64) -> bool {
        let p = self.staged_points.remove(&lane_id).is_some();
        let d = self.staged_deltas.remove(&lane_id).is_some();
        p || d
    }

    pub fn take_lane(&mut self, lane_id: u64) -> (Vec<EnvelopePoint>, Vec<PreviewDeltaSpan>) {
        let points = self.staged_points.remove(&lane_id).unwrap_or_default();
        let deltas = self.staged_deltas.remove(&lane_id).unwrap_or_default();
        (points, deltas)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActiveWriter {
    pub writer_id: u64,
    pub priority: u32,
    pub mode: AutomationWriteMode,
    pub started_at_ms: f64,
    pub last_value: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OverwriteEvent {
    pub lane_id: u64,
    pub writer_id: u64,
    pub time_ms: f64,
    pub value: f64,
    pub mode: AutomationWriteMode,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WriteConflictRecord {
    pub lane_id: u64,
    pub existing_writer_id: u64,
    pub incoming_writer_id: u64,
    pub time_ms: f64,
    pub resolution: ConflictResolution,
    pub incoming_accepted: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LaneRuntime {
    pub lane_id: u64,
    pub mode: AutomationWriteMode,
    pub downgrade_target: WriteDowngradeTarget,
    pub auto_return: AutoReturnConfig,
    pub envelope: AutomationEnvelope,
    pub touch_return: Option<TouchReturnState>,
    pre_touch_envelope: Option<AutomationEnvelope>,
    pub latch_state: Option<LatchState>,
    pub trim_offset: f64,
    pub active_writer: Option<ActiveWriter>,
    pub last_written_value: f64,
}

#[derive(Debug, Clone)]
pub struct AutomationWriteEngine {
    lanes: BTreeMap<u64, LaneRuntime>,
    playing: bool,
    playhead_ms: f64,
    timeline_end_ms: f64,
    conflict_policy: ConflictResolution,
    preview_sandbox: PreviewSandbox,
    audit_log: Vec<OverwriteEvent>,
    conflicts: Vec<WriteConflictRecord>,
    armed_lanes: BTreeSet<u64>,
}

impl AutomationWriteEngine {
    pub fn new(
        timeline_end_ms: f64,
        conflict_policy: ConflictResolution,
    ) -> Result<Self, LaneError> {
        if !timeline_end_ms.is_finite() || timeline_end_ms <= 0.0 {
            return Err(LaneError::InvalidTimelineEnd { timeline_end_ms });
        }
        Ok(Self {
            lanes: BTreeMap::new(),
            playing: false,
            playhead_ms: 0.0,
            timeline_end_ms,
            conflict_policy,
            preview_sandbox: PreviewSandbox::new(),
            audit_log: Vec::new(),
            conflicts: Vec::new(),
            armed_lanes: BTreeSet::new(),
        })
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    pub fn playhead_ms(&self) -> f64 {
        self.playhead_ms
    }

    pub fn timeline_end_ms(&self) -> f64 {
        self.timeline_end_ms
    }

    pub fn conflict_policy(&self) -> ConflictResolution {
        self.conflict_policy
    }

    pub fn armed_lane_ids(&self) -> &BTreeSet<u64> {
        &self.armed_lanes
    }

    pub fn audit_log(&self) -> &[OverwriteEvent] {
        &self.audit_log
    }

    pub fn conflict_records(&self) -> &[WriteConflictRecord] {
        &self.conflicts
    }

    pub fn preview_sandbox(&self) -> &PreviewSandbox {
        &self.preview_sandbox
    }

    pub fn register_lane(
        &mut self,
        lane_id: u64,
        default_value: f64,
        mode: AutomationWriteMode,
    ) -> Result<(), LaneError> {
        if self.lanes.contains_key(&lane_id) {
            return Err(LaneError::DuplicateLaneId { lane_id });
        }
        let envelope = AutomationEnvelope::new(default_value)?;
        if mode.is_writable() {
            self.armed_lanes.insert(lane_id);
        }
        self.lanes.insert(
            lane_id,
            LaneRuntime {
                lane_id,
                mode,
                downgrade_target: WriteDowngradeTarget::Touch,
                auto_return: AutoReturnConfig::default(),
                envelope,
                touch_return: None,
                pre_touch_envelope: None,
                latch_state: None,
                trim_offset: 0.0,
                active_writer: None,
                last_written_value: default_value,
            },
        );
        Ok(())
    }

    pub fn lane(&self, lane_id: u64) -> Result<&LaneRuntime, LaneError> {
        self.lanes
            .get(&lane_id)
            .ok_or(LaneError::LaneNotFound { lane_id })
    }

    fn lane_mut(&mut self, lane_id: u64) -> Result<&mut LaneRuntime, LaneError> {
        self.lanes
            .get_mut(&lane_id)
            .ok_or(LaneError::LaneNotFound { lane_id })
    }

    pub fn set_mode(&mut self, lane_id: u64, mode: AutomationWriteMode) -> Result<(), LaneError> {
        let lane = self
            .lanes
            .get_mut(&lane_id)
            .ok_or(LaneError::LaneNotFound { lane_id })?;
        lane.mode = mode;
        if mode.is_writable() {
            self.armed_lanes.insert(lane_id);
        } else {
            self.armed_lanes.remove(&lane_id);
            lane.pre_touch_envelope = None;
            lane.active_writer = None;
            lane.latch_state = None;
            lane.touch_return = None;
            lane.pre_touch_envelope = None;
        }
        Ok(())
    }

    pub fn set_auto_return(
        &mut self,
        lane_id: u64,
        config: AutoReturnConfig,
    ) -> Result<(), LaneError> {
        let lane = self.lane_mut(lane_id)?;
        lane.auto_return = config;
        Ok(())
    }

    pub fn set_write_downgrade_target(
        &mut self,
        lane_id: u64,
        target: WriteDowngradeTarget,
    ) -> Result<(), LaneError> {
        let lane = self.lane_mut(lane_id)?;
        lane.downgrade_target = target;
        Ok(())
    }

    pub fn set_trim_offset(&mut self, lane_id: u64, delta: f64) -> Result<(), LaneError> {
        let d = validate_delta(delta)?;
        let lane = self.lane_mut(lane_id)?;
        lane.trim_offset = d;
        Ok(())
    }

    pub fn seed_envelope_point(
        &mut self,
        lane_id: u64,
        time_ms: f64,
        value: f64,
    ) -> Result<(), LaneError> {
        let lane = self.lane_mut(lane_id)?;
        lane.envelope.set_point(time_ms, value)
    }

    pub fn start_playback(&mut self, at_ms: f64) -> Result<(), LaneError> {
        let t = validate_timestamp(at_ms)?;
        self.playing = true;
        self.playhead_ms = t.min(self.timeline_end_ms);
        Ok(())
    }

    pub fn advance_playhead(&mut self, to_ms: f64) -> Result<(), LaneError> {
        let t = validate_timestamp(to_ms)?;
        self.playhead_ms = t.min(self.timeline_end_ms);
        let current_ms = self.playhead_ms;
        for lane in self.lanes.values_mut() {
            if let Some(ramp) = lane.touch_return {
                let sampled = ramp.sample_at(current_ms);
                let _ = lane.envelope.set_point(current_ms, sampled);
                if ramp.is_finished(current_ms) {
                    let _ = lane.envelope.set_point(ramp.end_time_ms, ramp.target_value);
                    lane.touch_return = None;
                }
            }
            if lane.mode == AutomationWriteMode::Latch
                && let Some(latch) = lane.latch_state
                && latch.active
                && lane.active_writer.is_none()
            {
                let _ = lane.envelope.set_point(current_ms, latch.held_value);
                lane.last_written_value = latch.held_value;
            }
        }
        Ok(())
    }

    pub fn stop_playback(&mut self) -> Vec<(u64, AutomationWriteMode)> {
        self.playing = false;
        let current_ms = self.playhead_ms;
        let mut downgraded = Vec::new();
        for lane in self.lanes.values_mut() {
            if let Some(ramp) = lane.touch_return.take() {
                let end_t = ramp.end_time_ms.max(current_ms);
                let _ = lane.envelope.set_point(end_t, ramp.target_value);
            }
            if let Some(latch) = lane.latch_state.take()
                && latch.active
            {
                let _ = lane.envelope.set_point(current_ms, latch.held_value);
            }
            lane.active_writer = None;
            if lane.mode == AutomationWriteMode::Write {
                let target_mode = lane.downgrade_target.into_mode();
                lane.mode = target_mode;
                downgraded.push((lane.lane_id, target_mode));
            }
        }
        downgraded
    }

    pub fn begin_write(
        &mut self,
        lane_id: u64,
        writer_id: u64,
        priority: u32,
        value: f64,
    ) -> Result<(), LaneError> {
        let v = validate_unit_value(value)?;
        let time_ms = self.playhead_ms;
        let policy = self.conflict_policy;
        let playing = self.playing;

        let mode = self.lane(lane_id)?.mode;
        if mode == AutomationWriteMode::Read {
            return Err(LaneError::ReadOnlyMode { lane_id });
        }
        if !playing && mode != AutomationWriteMode::Preview {
            return Err(LaneError::PlaybackNotActive { lane_id });
        }

        let existing = self.lane(lane_id)?.active_writer;
        if let Some(curr) = existing
            && curr.writer_id != writer_id
        {
            let accept = match policy {
                ConflictResolution::RejectConflict => false,
                ConflictResolution::LatestWriterWins => true,
                ConflictResolution::HigherPriorityWins => priority > curr.priority,
            };
            self.conflicts.push(WriteConflictRecord {
                lane_id,
                existing_writer_id: curr.writer_id,
                incoming_writer_id: writer_id,
                time_ms,
                resolution: policy,
                incoming_accepted: accept,
            });
            if !accept {
                return Err(LaneError::ConcurrentWriteConflict {
                    lane_id,
                    existing_writer_id: curr.writer_id,
                    incoming_writer_id: writer_id,
                });
            }
        }

        if mode == AutomationWriteMode::Preview {
            self.preview_sandbox.stage_point(lane_id, time_ms, v)?;
            let lane = self.lane_mut(lane_id)?;
            lane.active_writer = Some(ActiveWriter {
                writer_id,
                priority,
                mode,
                started_at_ms: time_ms,
                last_value: v,
            });
            lane.last_written_value = v;
            return Ok(());
        }

        let lane = self.lane_mut(lane_id)?;
        lane.touch_return = None;
        if mode == AutomationWriteMode::Touch && lane.pre_touch_envelope.is_none() {
            lane.pre_touch_envelope = Some(lane.envelope.clone());
        }
        let effective = match mode {
            AutomationWriteMode::Trim => {
                let base = lane.envelope.sample_at(time_ms);
                let delta = v - 0.5;
                lane.trim_offset = delta;
                (base + delta).clamp(0.0, 1.0)
            }
            _ => v,
        };
        lane.envelope.set_point(time_ms, effective)?;
        lane.active_writer = Some(ActiveWriter {
            writer_id,
            priority,
            mode,
            started_at_ms: time_ms,
            last_value: effective,
        });
        lane.last_written_value = effective;
        if mode == AutomationWriteMode::Latch {
            lane.latch_state = Some(LatchState {
                lane_id,
                start_time_ms: time_ms,
                held_value: effective,
                active: true,
            });
        }
        self.audit_log.push(OverwriteEvent {
            lane_id,
            writer_id,
            time_ms,
            value: effective,
            mode,
        });
        Ok(())
    }

    pub fn update_write(
        &mut self,
        lane_id: u64,
        writer_id: u64,
        value: f64,
    ) -> Result<(), LaneError> {
        let v = validate_unit_value(value)?;
        let time_ms = self.playhead_ms;
        let mode = {
            let lane = self.lane(lane_id)?;
            match lane.active_writer {
                Some(w) if w.writer_id == writer_id => lane.mode,
                _ => {
                    return Err(LaneError::WriterNotActive { lane_id, writer_id });
                }
            }
        };

        if mode == AutomationWriteMode::Preview {
            self.preview_sandbox.stage_point(lane_id, time_ms, v)?;
            let lane = self.lane_mut(lane_id)?;
            if let Some(writer) = lane.active_writer.as_mut() {
                writer.last_value = v;
            }
            lane.last_written_value = v;
            return Ok(());
        }

        let lane = self.lane_mut(lane_id)?;
        let effective = match mode {
            AutomationWriteMode::Trim => {
                let base = lane.envelope.sample_at(time_ms);
                let delta = v - 0.5;
                lane.trim_offset = delta;
                (base + delta).clamp(0.0, 1.0)
            }
            _ => v,
        };
        lane.envelope.set_point(time_ms, effective)?;
        if let Some(writer) = lane.active_writer.as_mut() {
            writer.last_value = effective;
        }
        lane.last_written_value = effective;
        if mode == AutomationWriteMode::Latch
            && let Some(latch) = lane.latch_state.as_mut()
        {
            latch.held_value = effective;
            latch.active = true;
        }
        self.audit_log.push(OverwriteEvent {
            lane_id,
            writer_id,
            time_ms,
            value: effective,
            mode,
        });
        Ok(())
    }

    pub fn release_fader(
        &mut self,
        lane_id: u64,
        writer_id: u64,
    ) -> Result<Option<TouchReturnState>, LaneError> {
        let time_ms = self.playhead_ms;
        let timeline_end = self.timeline_end_ms;
        let lane = self.lane_mut(lane_id)?;
        let writer = match lane.active_writer {
            Some(w) if w.writer_id == writer_id => w,
            _ => {
                return Err(LaneError::WriterNotActive { lane_id, writer_id });
            }
        };
        lane.active_writer = None;

        match lane.mode {
            AutomationWriteMode::Touch => {
                let ramp_ms = lane.auto_return.ramp_ms;
                let end_time_ms = (time_ms + ramp_ms).min(timeline_end);
                let target_value = match &lane.pre_touch_envelope {
                    Some(base) => base.sample_at(end_time_ms),
                    None => lane.envelope.sample_at(end_time_ms),
                };
                lane.pre_touch_envelope = None;
                let state = TouchReturnState {
                    lane_id,
                    release_time_ms: time_ms,
                    end_time_ms,
                    start_value: writer.last_value,
                    target_value,
                    ramp_ms,
                    curve: lane.auto_return.curve,
                };
                lane.touch_return = Some(state);
                Ok(Some(state))
            }
            AutomationWriteMode::Latch => {
                lane.latch_state = Some(LatchState {
                    lane_id,
                    start_time_ms: time_ms,
                    held_value: writer.last_value,
                    active: true,
                });
                Ok(None)
            }
            _ => Ok(None),
        }
    }

    pub fn punch_to_end(&mut self, lane_id: u64) -> Result<usize, LaneError> {
        let current_ms = self.playhead_ms;
        let timeline_end = self.timeline_end_ms;
        let lane = self.lane_mut(lane_id)?;
        if lane.mode != AutomationWriteMode::Latch {
            return Err(LaneError::UnsupportedModeOperation {
                lane_id,
                mode: lane.mode,
                operation: "穿刺写入至结尾",
            });
        }
        let held_value = match lane.latch_state {
            Some(l) if l.active => l.held_value,
            _ => lane.last_written_value,
        };
        let removed = lane
            .envelope
            .overwrite_segment(current_ms, timeline_end, held_value)?;
        lane.latch_state = Some(LatchState {
            lane_id,
            start_time_ms: current_ms,
            held_value,
            active: false,
        });
        Ok(removed)
    }

    pub fn apply_trim_delta(
        &mut self,
        lane_id: u64,
        start_ms: f64,
        end_ms: f64,
        delta: f64,
    ) -> Result<(), LaneError> {
        let lane = self.lane_mut(lane_id)?;
        if lane.mode != AutomationWriteMode::Trim {
            return Err(LaneError::UnsupportedModeOperation {
                lane_id,
                mode: lane.mode,
                operation: "相对微调偏移叠加",
            });
        }
        lane.envelope.apply_delta_segment(start_ms, end_ms, delta)?;
        lane.trim_offset = delta;
        Ok(())
    }

    pub fn stage_preview_point(
        &mut self,
        lane_id: u64,
        time_ms: f64,
        value: f64,
    ) -> Result<(), LaneError> {
        let lane = self.lane(lane_id)?;
        if lane.mode != AutomationWriteMode::Preview {
            return Err(LaneError::UnsupportedModeOperation {
                lane_id,
                mode: lane.mode,
                operation: "暂存预览点",
            });
        }
        self.preview_sandbox.stage_point(lane_id, time_ms, value)
    }

    pub fn stage_preview_delta(
        &mut self,
        lane_id: u64,
        start_ms: f64,
        end_ms: f64,
        delta: f64,
    ) -> Result<(), LaneError> {
        let lane = self.lane(lane_id)?;
        if lane.mode != AutomationWriteMode::Preview {
            return Err(LaneError::UnsupportedModeOperation {
                lane_id,
                mode: lane.mode,
                operation: "暂存预览微调",
            });
        }
        self.preview_sandbox
            .stage_delta(lane_id, start_ms, end_ms, delta)
    }

    pub fn punch_preview(&mut self, lane_id: u64) -> Result<usize, LaneError> {
        if !self.lanes.contains_key(&lane_id) {
            return Err(LaneError::LaneNotFound { lane_id });
        }
        if !self.preview_sandbox.has_staged_data(lane_id) {
            return Err(LaneError::PreviewBufferEmpty { lane_id });
        }
        let (points, deltas) = self.preview_sandbox.take_lane(lane_id);
        let mut applied = 0usize;
        let lane = self
            .lanes
            .get_mut(&lane_id)
            .ok_or(LaneError::LaneNotFound { lane_id })?;
        for span in deltas {
            lane.envelope
                .apply_delta_segment(span.start_ms, span.end_ms, span.delta)?;
            applied += 1;
        }
        for point in points {
            lane.envelope.set_point(point.time_ms, point.value)?;
            self.audit_log.push(OverwriteEvent {
                lane_id,
                writer_id: 0,
                time_ms: point.time_ms,
                value: point.value,
                mode: AutomationWriteMode::Preview,
            });
            applied += 1;
        }
        Ok(applied)
    }

    pub fn discard_preview(&mut self, lane_id: u64) -> Result<bool, LaneError> {
        if !self.lanes.contains_key(&lane_id) {
            return Err(LaneError::LaneNotFound { lane_id });
        }
        Ok(self.preview_sandbox.discard_lane(lane_id))
    }

    pub fn evaluate_lane(&self, lane_id: u64, time_ms: f64) -> Result<f64, LaneError> {
        let lane = self.lane(lane_id)?;
        if let Some(ramp) = lane.touch_return
            && time_ms >= ramp.release_time_ms
            && time_ms <= ramp.end_time_ms
        {
            return Ok(ramp.sample_at(time_ms));
        }
        if lane.mode == AutomationWriteMode::Latch
            && let Some(latch) = lane.latch_state
            && latch.active
            && time_ms >= latch.start_time_ms
        {
            return Ok(latch.held_value);
        }
        Ok(lane.envelope.sample_at(time_ms))
    }
}

#[cfg(test)]
mod tests;
