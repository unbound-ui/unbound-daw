use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AutomationMode {
    Read,
    Touch,
    Latch,
    Write,
    Trim,
    Preview,
}

impl AutomationMode {
    pub fn is_write_capable(self) -> bool {
        matches!(
            self,
            Self::Touch | Self::Latch | Self::Write | Self::Trim | Self::Preview
        )
    }

    pub fn is_relative_mode(self) -> bool {
        matches!(self, Self::Trim)
    }

    pub fn is_buffered_mode(self) -> bool {
        matches!(self, Self::Preview)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Read => "读取",
            Self::Touch => "触碰",
            Self::Latch => "锁存",
            Self::Write => "写入",
            Self::Trim => "微调",
            Self::Preview => "预览",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportState {
    Stopped,
    Playing,
    Recording,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WritePhase {
    Idle,
    Armed,
    WritingAbsolute,
    WritingRelative,
    ReleasingReturn,
    LatchedHold,
    PreviewBuffer,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AutomationFsmError {
    InvalidTransition {
        from: AutomationMode,
        to: AutomationMode,
    },
    InvalidReleaseDurationMs(u32),
    InvalidLaneValue(f64),
    InvalidTrimDelta(f64),
    InvalidStepDeltaMs(u32),
    PreviewBufferEmpty(u64),
    LaneAlreadyExists(u64),
    LaneNotFound(u64),
}

impl fmt::Display for AutomationFsmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTransition { from, to } => {
                write!(
                    f,
                    "不支持从{}模式直接切换至{}模式",
                    from.label_zh(),
                    to.label_zh()
                )
            }
            Self::InvalidReleaseDurationMs(ms) => {
                write!(f, "松手回弹平滑时长超出允许范围（10至5000毫秒）：{}", ms)
            }
            Self::InvalidLaneValue(v) => {
                write!(f, "自动化通道数值无效（须为0.0至1.0之间的有限数）：{}", v)
            }
            Self::InvalidTrimDelta(d) => {
                write!(f, "相对微调增量无效（须为-1.0至1.0之间的有限数）：{}", d)
            }
            Self::InvalidStepDeltaMs(ms) => {
                write!(f, "时间步进时长必须大于0毫秒：{}", ms)
            }
            Self::PreviewBufferEmpty(lane_id) => {
                write!(f, "通道{}当前没有可提交或丢弃的预览缓冲数据", lane_id)
            }
            Self::LaneAlreadyExists(lane_id) => {
                write!(f, "自动化通道{}已存在，请勿重复注册", lane_id)
            }
            Self::LaneNotFound(lane_id) => {
                write!(f, "未找到自动化通道{}", lane_id)
            }
        }
    }
}

impl std::error::Error for AutomationFsmError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleaseReturnCurve {
    Linear,
    Exponential,
    SCurve,
}

impl ReleaseReturnCurve {
    pub fn evaluate(self, progress: f64) -> f64 {
        let t = if progress.is_finite() {
            progress.clamp(0.0, 1.0)
        } else {
            1.0
        };
        match self {
            Self::Linear => t,
            Self::Exponential => 1.0 - (1.0 - t) * (1.0 - t) * (1.0 - t),
            Self::SCurve => t * t * (3.0 - 2.0 * t),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReleaseReturnConfig {
    pub duration_ms: u32,
    pub curve: ReleaseReturnCurve,
    pub auto_return_to_read_on_stop: bool,
}

impl ReleaseReturnConfig {
    pub fn new(
        duration_ms: u32,
        curve: ReleaseReturnCurve,
        auto_return_to_read_on_stop: bool,
    ) -> Result<Self, AutomationFsmError> {
        if !(10..=5000).contains(&duration_ms) {
            return Err(AutomationFsmError::InvalidReleaseDurationMs(duration_ms));
        }
        Ok(Self {
            duration_ms,
            curve,
            auto_return_to_read_on_stop,
        })
    }

    pub fn default_touch() -> Self {
        Self {
            duration_ms: 350,
            curve: ReleaseReturnCurve::SCurve,
            auto_return_to_read_on_stop: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LaneSnapshot {
    pub lane_id: u64,
    pub mode: AutomationMode,
    pub phase: WritePhase,
    pub base_value: f64,
    pub current_value: f64,
    pub touched: bool,
    pub latched: bool,
    pub trim_offset: f64,
    pub preview_value: Option<f64>,
    pub release_elapsed_ms: u32,
    pub release_start_value: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransitionRecord {
    pub sequence: u64,
    pub lane_id: u64,
    pub from_mode: AutomationMode,
    pub to_mode: AutomationMode,
    pub from_phase: WritePhase,
    pub to_phase: WritePhase,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FsmOutput {
    pub lane_id: u64,
    pub mode: AutomationMode,
    pub phase: WritePhase,
    pub effective_value: f64,
    pub should_commit_point: bool,
    pub returned_to_read: bool,
}

#[derive(Debug, Clone)]
pub struct AutomationModeFsm {
    transport: TransportState,
    config: ReleaseReturnConfig,
    lanes: BTreeMap<u64, LaneSnapshot>,
    active_lane_ids: BTreeSet<u64>,
    history: Vec<TransitionRecord>,
    next_sequence: u64,
}

fn validate_lane_value(value: f64) -> Result<f64, AutomationFsmError> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(AutomationFsmError::InvalidLaneValue(value));
    }
    Ok(value)
}

fn validate_trim_delta(delta: f64) -> Result<f64, AutomationFsmError> {
    if !delta.is_finite() || !(-1.0..=1.0).contains(&delta) {
        return Err(AutomationFsmError::InvalidTrimDelta(delta));
    }
    Ok(delta)
}

impl AutomationModeFsm {
    pub fn new(config: ReleaseReturnConfig) -> Result<Self, AutomationFsmError> {
        if !(10..=5000).contains(&config.duration_ms) {
            return Err(AutomationFsmError::InvalidReleaseDurationMs(
                config.duration_ms,
            ));
        }
        Ok(Self {
            transport: TransportState::Stopped,
            config,
            lanes: BTreeMap::new(),
            active_lane_ids: BTreeSet::new(),
            history: Vec::new(),
            next_sequence: 1,
        })
    }

    pub fn transport(&self) -> TransportState {
        self.transport
    }

    pub fn config(&self) -> ReleaseReturnConfig {
        self.config
    }

    pub fn can_transition(from: AutomationMode, to: AutomationMode) -> bool {
        if from == to {
            return true;
        }
        !matches!((from, to), (AutomationMode::Preview, AutomationMode::Write))
    }

    pub fn effective_value(base_value: f64, trim_offset: f64) -> f64 {
        let b = if base_value.is_finite() {
            base_value.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let t = if trim_offset.is_finite() {
            trim_offset.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        (b + t).clamp(0.0, 1.0)
    }

    pub fn register_lane(
        &mut self,
        lane_id: u64,
        initial_value: f64,
        mode: AutomationMode,
    ) -> Result<(), AutomationFsmError> {
        if self.lanes.contains_key(&lane_id) {
            return Err(AutomationFsmError::LaneAlreadyExists(lane_id));
        }
        let val = validate_lane_value(initial_value)?;
        let phase = match mode {
            AutomationMode::Read => WritePhase::Idle,
            AutomationMode::Preview => WritePhase::PreviewBuffer,
            _ => match self.transport {
                TransportState::Stopped => WritePhase::Idle,
                TransportState::Playing | TransportState::Recording => WritePhase::Armed,
            },
        };
        self.lanes.insert(
            lane_id,
            LaneSnapshot {
                lane_id,
                mode,
                phase,
                base_value: val,
                current_value: val,
                touched: false,
                latched: false,
                trim_offset: 0.0,
                preview_value: None,
                release_elapsed_ms: 0,
                release_start_value: val,
            },
        );
        self.active_lane_ids.insert(lane_id);
        Ok(())
    }

    pub fn lane_snapshot(&self, lane_id: u64) -> Option<&LaneSnapshot> {
        self.lanes.get(&lane_id)
    }

    pub fn active_lane_ids(&self) -> &BTreeSet<u64> {
        &self.active_lane_ids
    }

    pub fn history(&self) -> &[TransitionRecord] {
        &self.history
    }

    fn record_transition(
        &mut self,
        lane_id: u64,
        from_mode: AutomationMode,
        to_mode: AutomationMode,
        from_phase: WritePhase,
        to_phase: WritePhase,
        reason_zh: &str,
    ) {
        let seq = self.next_sequence;
        self.next_sequence = self.next_sequence.saturating_add(1);
        self.history.push(TransitionRecord {
            sequence: seq,
            lane_id,
            from_mode,
            to_mode,
            from_phase,
            to_phase,
            reason_zh: reason_zh.to_string(),
        });
    }

    pub fn set_lane_mode(
        &mut self,
        lane_id: u64,
        target: AutomationMode,
    ) -> Result<FsmOutput, AutomationFsmError> {
        let (from_mode, from_phase, to_phase, effective, returned_to_read) = {
            let lane = self
                .lanes
                .get_mut(&lane_id)
                .ok_or(AutomationFsmError::LaneNotFound(lane_id))?;
            let prev_mode = lane.mode;
            let prev_phase = lane.phase;
            if !Self::can_transition(prev_mode, target) {
                return Err(AutomationFsmError::InvalidTransition {
                    from: prev_mode,
                    to: target,
                });
            }
            lane.mode = target;
            lane.touched = false;
            lane.latched = false;
            lane.release_elapsed_ms = 0;
            if target != AutomationMode::Trim {
                lane.trim_offset = 0.0;
            }
            if target != AutomationMode::Preview {
                lane.preview_value = None;
            }
            lane.phase = match target {
                AutomationMode::Read => {
                    lane.current_value = lane.base_value;
                    WritePhase::Idle
                }
                AutomationMode::Preview => WritePhase::PreviewBuffer,
                AutomationMode::Write => match self.transport {
                    TransportState::Stopped => WritePhase::Armed,
                    TransportState::Playing | TransportState::Recording => {
                        WritePhase::WritingAbsolute
                    }
                },
                AutomationMode::Touch | AutomationMode::Latch | AutomationMode::Trim => {
                    match self.transport {
                        TransportState::Stopped => WritePhase::Idle,
                        TransportState::Playing | TransportState::Recording => WritePhase::Armed,
                    }
                }
            };
            let eff = match lane.mode {
                AutomationMode::Trim => Self::effective_value(lane.base_value, lane.trim_offset),
                AutomationMode::Preview => lane.preview_value.unwrap_or(lane.current_value),
                _ => lane.current_value,
            };
            (
                prev_mode,
                prev_phase,
                lane.phase,
                eff,
                prev_mode != AutomationMode::Read && target == AutomationMode::Read,
            )
        };
        self.record_transition(
            lane_id,
            from_mode,
            target,
            from_phase,
            to_phase,
            "手动切换自动化模式",
        );
        Ok(FsmOutput {
            lane_id,
            mode: target,
            phase: to_phase,
            effective_value: effective,
            should_commit_point: false,
            returned_to_read,
        })
    }

    pub fn set_transport(&mut self, next: TransportState) -> Vec<FsmOutput> {
        let prev = self.transport;
        self.transport = next;
        let lane_ids: Vec<u64> = self.lanes.keys().copied().collect();
        let mut outputs = Vec::with_capacity(lane_ids.len());
        let mut pending_logs = Vec::new();
        for lane_id in lane_ids {
            if let Some(lane) = self.lanes.get_mut(&lane_id) {
                let from_mode = lane.mode;
                let from_phase = lane.phase;
                let mut returned_to_read = false;
                let mut reason = "传输状态变更";
                match next {
                    TransportState::Stopped => {
                        if prev != TransportState::Stopped {
                            lane.touched = false;
                            lane.latched = false;
                            lane.release_elapsed_ms = 0;
                            if lane.mode == AutomationMode::Write
                                || (self.config.auto_return_to_read_on_stop
                                    && matches!(
                                        lane.mode,
                                        AutomationMode::Touch | AutomationMode::Latch
                                    ))
                            {
                                lane.mode = AutomationMode::Read;
                                lane.phase = WritePhase::Idle;
                                lane.current_value = lane.base_value;
                                returned_to_read = true;
                                reason = "停止播放自动切回读取模式";
                            } else if lane.mode == AutomationMode::Trim {
                                lane.phase = WritePhase::Idle;
                                reason = "停止播放退出相对微调写入";
                            } else if lane.mode == AutomationMode::Preview {
                                lane.phase = WritePhase::PreviewBuffer;
                                reason = "停止播放保留预览缓冲";
                            } else {
                                lane.phase = WritePhase::Idle;
                            }
                        }
                    }
                    TransportState::Playing | TransportState::Recording => {
                        lane.phase = match lane.mode {
                            AutomationMode::Read => WritePhase::Idle,
                            AutomationMode::Write => {
                                reason = "开始播放进入全量写入";
                                WritePhase::WritingAbsolute
                            }
                            AutomationMode::Preview => WritePhase::PreviewBuffer,
                            AutomationMode::Touch | AutomationMode::Latch => {
                                if lane.latched {
                                    WritePhase::LatchedHold
                                } else {
                                    WritePhase::Armed
                                }
                            }
                            AutomationMode::Trim => WritePhase::Armed,
                        };
                    }
                }
                let eff = match lane.mode {
                    AutomationMode::Trim => {
                        Self::effective_value(lane.base_value, lane.trim_offset)
                    }
                    AutomationMode::Preview => lane.preview_value.unwrap_or(lane.current_value),
                    _ => lane.current_value,
                };
                if from_mode != lane.mode || from_phase != lane.phase {
                    pending_logs.push((
                        lane_id, from_mode, lane.mode, from_phase, lane.phase, reason,
                    ));
                }
                outputs.push(FsmOutput {
                    lane_id,
                    mode: lane.mode,
                    phase: lane.phase,
                    effective_value: eff,
                    should_commit_point: lane.phase == WritePhase::WritingAbsolute,
                    returned_to_read,
                });
            }
        }
        for (lane_id, fm, tm, fp, tp, reason) in pending_logs {
            self.record_transition(lane_id, fm, tm, fp, tp, reason);
        }
        outputs
    }

    pub fn touch_down(
        &mut self,
        lane_id: u64,
        value: f64,
    ) -> Result<FsmOutput, AutomationFsmError> {
        let val = validate_lane_value(value)?;
        let (from_mode, to_mode, from_phase, to_phase, effective, should_commit) = {
            let lane = self
                .lanes
                .get_mut(&lane_id)
                .ok_or(AutomationFsmError::LaneNotFound(lane_id))?;
            let fm = lane.mode;
            let fp = lane.phase;
            lane.touched = true;
            lane.release_elapsed_ms = 0;
            let mut commit = false;
            match lane.mode {
                AutomationMode::Read => {
                    lane.phase = WritePhase::Idle;
                }
                AutomationMode::Touch => {
                    lane.current_value = val;
                    lane.phase = WritePhase::WritingAbsolute;
                    commit = true;
                }
                AutomationMode::Latch => {
                    lane.latched = true;
                    lane.current_value = val;
                    lane.phase = WritePhase::WritingAbsolute;
                    commit = true;
                }
                AutomationMode::Write => {
                    lane.current_value = val;
                    lane.phase = WritePhase::WritingAbsolute;
                    commit = true;
                }
                AutomationMode::Trim => {
                    let delta = (val - lane.base_value).clamp(-1.0, 1.0);
                    lane.trim_offset = delta;
                    lane.current_value = Self::effective_value(lane.base_value, lane.trim_offset);
                    lane.phase = WritePhase::WritingRelative;
                    commit = true;
                }
                AutomationMode::Preview => {
                    lane.preview_value = Some(val);
                    lane.phase = WritePhase::PreviewBuffer;
                }
            }
            let eff = match lane.mode {
                AutomationMode::Trim => Self::effective_value(lane.base_value, lane.trim_offset),
                AutomationMode::Preview => lane.preview_value.unwrap_or(lane.current_value),
                _ => lane.current_value,
            };
            (fm, lane.mode, fp, lane.phase, eff, commit)
        };
        if from_phase != to_phase {
            self.record_transition(
                lane_id,
                from_mode,
                to_mode,
                from_phase,
                to_phase,
                "按下推子",
            );
        }
        Ok(FsmOutput {
            lane_id,
            mode: to_mode,
            phase: to_phase,
            effective_value: effective,
            should_commit_point: should_commit,
            returned_to_read: false,
        })
    }

    pub fn touch_move(
        &mut self,
        lane_id: u64,
        value: f64,
    ) -> Result<FsmOutput, AutomationFsmError> {
        let val = validate_lane_value(value)?;
        let lane = self
            .lanes
            .get_mut(&lane_id)
            .ok_or(AutomationFsmError::LaneNotFound(lane_id))?;
        let mut commit = false;
        match lane.mode {
            AutomationMode::Read => {}
            AutomationMode::Touch | AutomationMode::Latch | AutomationMode::Write => {
                if lane.touched || lane.latched || lane.mode == AutomationMode::Write {
                    lane.current_value = val;
                    commit = true;
                }
            }
            AutomationMode::Trim => {
                if lane.touched {
                    lane.trim_offset = (val - lane.base_value).clamp(-1.0, 1.0);
                    lane.current_value = Self::effective_value(lane.base_value, lane.trim_offset);
                    commit = true;
                }
            }
            AutomationMode::Preview => {
                lane.preview_value = Some(val);
                lane.phase = WritePhase::PreviewBuffer;
            }
        }
        let eff = match lane.mode {
            AutomationMode::Trim => Self::effective_value(lane.base_value, lane.trim_offset),
            AutomationMode::Preview => lane.preview_value.unwrap_or(lane.current_value),
            _ => lane.current_value,
        };
        Ok(FsmOutput {
            lane_id,
            mode: lane.mode,
            phase: lane.phase,
            effective_value: eff,
            should_commit_point: commit,
            returned_to_read: false,
        })
    }

    pub fn touch_release(&mut self, lane_id: u64) -> Result<FsmOutput, AutomationFsmError> {
        let (from_mode, to_mode, from_phase, to_phase, effective) = {
            let lane = self
                .lanes
                .get_mut(&lane_id)
                .ok_or(AutomationFsmError::LaneNotFound(lane_id))?;
            let fm = lane.mode;
            let fp = lane.phase;
            lane.touched = false;
            match lane.mode {
                AutomationMode::Touch => {
                    lane.release_start_value = lane.current_value;
                    lane.release_elapsed_ms = 0;
                    lane.phase = WritePhase::ReleasingReturn;
                }
                AutomationMode::Latch => {
                    lane.latched = true;
                    lane.phase = WritePhase::LatchedHold;
                }
                AutomationMode::Write => {
                    lane.phase = WritePhase::WritingAbsolute;
                }
                AutomationMode::Trim => {
                    lane.phase = WritePhase::Armed;
                }
                AutomationMode::Preview => {
                    lane.phase = WritePhase::PreviewBuffer;
                }
                AutomationMode::Read => {
                    lane.phase = WritePhase::Idle;
                }
            }
            let eff = match lane.mode {
                AutomationMode::Trim => Self::effective_value(lane.base_value, lane.trim_offset),
                AutomationMode::Preview => lane.preview_value.unwrap_or(lane.current_value),
                _ => lane.current_value,
            };
            (fm, lane.mode, fp, lane.phase, eff)
        };
        if from_phase != to_phase {
            self.record_transition(
                lane_id,
                from_mode,
                to_mode,
                from_phase,
                to_phase,
                "松开推子",
            );
        }
        Ok(FsmOutput {
            lane_id,
            mode: to_mode,
            phase: to_phase,
            effective_value: effective,
            should_commit_point: false,
            returned_to_read: false,
        })
    }

    pub fn apply_trim_delta(
        &mut self,
        lane_id: u64,
        delta: f64,
    ) -> Result<FsmOutput, AutomationFsmError> {
        let valid_delta = validate_trim_delta(delta)?;
        let lane = self
            .lanes
            .get_mut(&lane_id)
            .ok_or(AutomationFsmError::LaneNotFound(lane_id))?;
        if lane.mode != AutomationMode::Trim {
            return Err(AutomationFsmError::InvalidTransition {
                from: lane.mode,
                to: AutomationMode::Trim,
            });
        }
        lane.trim_offset = (lane.trim_offset + valid_delta).clamp(-1.0, 1.0);
        let eff = Self::effective_value(lane.base_value, lane.trim_offset);
        lane.current_value = eff;
        lane.phase = WritePhase::WritingRelative;
        Ok(FsmOutput {
            lane_id,
            mode: lane.mode,
            phase: lane.phase,
            effective_value: eff,
            should_commit_point: true,
            returned_to_read: false,
        })
    }

    pub fn commit_preview(&mut self, lane_id: u64) -> Result<FsmOutput, AutomationFsmError> {
        let (from_phase, effective) = {
            let lane = self
                .lanes
                .get_mut(&lane_id)
                .ok_or(AutomationFsmError::LaneNotFound(lane_id))?;
            if lane.mode != AutomationMode::Preview {
                return Err(AutomationFsmError::InvalidTransition {
                    from: lane.mode,
                    to: AutomationMode::Read,
                });
            }
            let preview_val = lane
                .preview_value
                .take()
                .ok_or(AutomationFsmError::PreviewBufferEmpty(lane_id))?;
            let fp = lane.phase;
            lane.base_value = preview_val;
            lane.current_value = preview_val;
            lane.mode = AutomationMode::Read;
            lane.phase = WritePhase::Idle;
            (fp, preview_val)
        };
        self.record_transition(
            lane_id,
            AutomationMode::Preview,
            AutomationMode::Read,
            from_phase,
            WritePhase::Idle,
            "提交预览缓冲并切回读取模式",
        );
        Ok(FsmOutput {
            lane_id,
            mode: AutomationMode::Read,
            phase: WritePhase::Idle,
            effective_value: effective,
            should_commit_point: true,
            returned_to_read: true,
        })
    }

    pub fn discard_preview(&mut self, lane_id: u64) -> Result<FsmOutput, AutomationFsmError> {
        let (from_phase, effective) = {
            let lane = self
                .lanes
                .get_mut(&lane_id)
                .ok_or(AutomationFsmError::LaneNotFound(lane_id))?;
            if lane.mode != AutomationMode::Preview {
                return Err(AutomationFsmError::InvalidTransition {
                    from: lane.mode,
                    to: AutomationMode::Read,
                });
            }
            if lane.preview_value.is_none() {
                return Err(AutomationFsmError::PreviewBufferEmpty(lane_id));
            }
            let fp = lane.phase;
            lane.preview_value = None;
            lane.current_value = lane.base_value;
            lane.mode = AutomationMode::Read;
            lane.phase = WritePhase::Idle;
            (fp, lane.base_value)
        };
        self.record_transition(
            lane_id,
            AutomationMode::Preview,
            AutomationMode::Read,
            from_phase,
            WritePhase::Idle,
            "丢弃预览缓冲并切回读取模式",
        );
        Ok(FsmOutput {
            lane_id,
            mode: AutomationMode::Read,
            phase: WritePhase::Idle,
            effective_value: effective,
            should_commit_point: false,
            returned_to_read: true,
        })
    }

    pub fn advance_time(
        &mut self,
        delta_ms: u32,
        incoming_base_values: &BTreeMap<u64, f64>,
    ) -> Result<Vec<FsmOutput>, AutomationFsmError> {
        if delta_ms == 0 {
            return Err(AutomationFsmError::InvalidStepDeltaMs(delta_ms));
        }
        let lane_ids: Vec<u64> = self.lanes.keys().copied().collect();
        let mut outputs = Vec::with_capacity(lane_ids.len());
        let mut pending_logs = Vec::new();
        for lane_id in lane_ids {
            if let Some(&new_base) = incoming_base_values.get(&lane_id) {
                let valid_base = validate_lane_value(new_base)?;
                if let Some(lane) = self.lanes.get_mut(&lane_id) {
                    lane.base_value = valid_base;
                }
            }
            if let Some(lane) = self.lanes.get_mut(&lane_id) {
                let mut commit = false;
                match lane.phase {
                    WritePhase::ReleasingReturn => {
                        lane.release_elapsed_ms = lane.release_elapsed_ms.saturating_add(delta_ms);
                        let raw_progress =
                            f64::from(lane.release_elapsed_ms) / f64::from(self.config.duration_ms);
                        let ratio = self.config.curve.evaluate(raw_progress);
                        let interpolated = lane.release_start_value
                            + (lane.base_value - lane.release_start_value) * ratio;
                        lane.current_value = interpolated.clamp(0.0, 1.0);
                        commit = true;
                        if lane.release_elapsed_ms >= self.config.duration_ms {
                            lane.current_value = lane.base_value;
                            lane.release_elapsed_ms = self.config.duration_ms;
                            let next_phase = match self.transport {
                                TransportState::Stopped => WritePhase::Idle,
                                TransportState::Playing | TransportState::Recording => {
                                    WritePhase::Armed
                                }
                            };
                            pending_logs.push((
                                lane_id,
                                lane.mode,
                                lane.mode,
                                WritePhase::ReleasingReturn,
                                next_phase,
                                "松手回弹平滑完成",
                            ));
                            lane.phase = next_phase;
                        }
                    }
                    WritePhase::LatchedHold => {
                        commit = self.transport != TransportState::Stopped;
                    }
                    WritePhase::WritingAbsolute => {
                        commit = true;
                    }
                    WritePhase::WritingRelative => {
                        lane.current_value =
                            Self::effective_value(lane.base_value, lane.trim_offset);
                        commit = true;
                    }
                    WritePhase::Idle => {
                        lane.current_value = lane.base_value;
                    }
                    WritePhase::Armed => {
                        if lane.mode == AutomationMode::Trim {
                            lane.current_value =
                                Self::effective_value(lane.base_value, lane.trim_offset);
                        } else {
                            lane.current_value = lane.base_value;
                        }
                    }
                    WritePhase::PreviewBuffer => {}
                }
                let eff = match lane.mode {
                    AutomationMode::Trim => {
                        Self::effective_value(lane.base_value, lane.trim_offset)
                    }
                    AutomationMode::Preview => lane.preview_value.unwrap_or(lane.current_value),
                    _ => lane.current_value,
                };
                outputs.push(FsmOutput {
                    lane_id,
                    mode: lane.mode,
                    phase: lane.phase,
                    effective_value: eff,
                    should_commit_point: commit,
                    returned_to_read: false,
                });
            }
        }
        for (lane_id, fm, tm, fp, tp, reason) in pending_logs {
            self.record_transition(lane_id, fm, tm, fp, tp, reason);
        }
        Ok(outputs)
    }
}

#[cfg(test)]
mod tests;
