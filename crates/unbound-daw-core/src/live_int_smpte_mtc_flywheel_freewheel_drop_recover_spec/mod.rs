use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_LOCK_ACQUIRE_FRAMES: u32 = 8;
const DEFAULT_LOCK_WINDOW_US: f64 = 2_500.0;
const DEFAULT_DRIFT_THRESHOLD_US: f64 = 8_000.0;
const DEFAULT_HARD_JAM_THRESHOLD_US: f64 = 250_000.0;
const DEFAULT_MAX_FREEWHEEL_FRAMES: u32 = 24;
const DEFAULT_RELOCK_SLEW_PPM: f64 = 500.0;
const MAX_ALLOWED_SLEW_PPM: f64 = 50_000.0;
const DEFAULT_RELOCK_SETTLE_FRAMES: u32 = 4;
const DEFAULT_MAX_AUDIT_EVENTS: usize = 256;
const MICROSECONDS_PER_SECOND: f64 = 1_000_000.0;
const ONE_MILLION: f64 = 1_000_000.0;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum SmpteFrameRate {
    Fps24,
    Fps25,
    Fps2997Drop,
    Fps2997NonDrop,
    Fps30,
}

impl SmpteFrameRate {
    pub fn nominal_fps(self) -> u32 {
        match self {
            Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997Drop | Self::Fps2997NonDrop | Self::Fps30 => 30,
        }
    }

    pub fn exact_fps(self) -> f64 {
        match self {
            Self::Fps24 => 24.0,
            Self::Fps25 => 25.0,
            Self::Fps2997Drop | Self::Fps2997NonDrop => 30_000.0 / 1_001.0,
            Self::Fps30 => 30.0,
        }
    }

    pub fn frame_duration_us(self) -> f64 {
        MICROSECONDS_PER_SECOND / self.exact_fps()
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps2997Drop)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Fps24 => "24 fps",
            Self::Fps25 => "25 fps",
            Self::Fps2997Drop => "29.97 fps (丢帧)",
            Self::Fps2997NonDrop => "29.97 fps (非丢帧)",
            Self::Fps30 => "30 fps",
        }
    }
}

impl fmt::Display for SmpteFrameRate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SmpteTimecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub frame_rate: SmpteFrameRate,
}

impl SmpteTimecode {
    pub fn new(
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
        frame_rate: SmpteFrameRate,
    ) -> Result<Self, FlywheelError> {
        if hours >= 24 {
            return Err(FlywheelError::InvalidTimecode {
                detail: format!("小时字段越界：{hours}，合法范围为 0..=23"),
            });
        }
        if minutes >= 60 {
            return Err(FlywheelError::InvalidTimecode {
                detail: format!("分钟字段越界：{minutes}，合法范围为 0..=59"),
            });
        }
        if seconds >= 60 {
            return Err(FlywheelError::InvalidTimecode {
                detail: format!("秒字段越界：{seconds}，合法范围为 0..=59"),
            });
        }
        let max_frames = frame_rate.nominal_fps() as u8;
        if frames >= max_frames {
            return Err(FlywheelError::InvalidTimecode {
                detail: format!(
                    "帧字段越界：{frames}，帧率 {} 合法范围为 0..={}",
                    frame_rate,
                    max_frames.saturating_sub(1)
                ),
            });
        }
        if frame_rate.is_drop_frame() && minutes % 10 != 0 && seconds == 0 && frames < 2 {
            return Err(FlywheelError::InvalidTimecode {
                detail: format!(
                    "29.97 丢帧时间码在非整十分钟的 00 秒跳过 0/1 帧：{hours:02}:{minutes:02}:{seconds:02};{frames:02}"
                ),
            });
        }
        Ok(Self {
            hours,
            minutes,
            seconds,
            frames,
            frame_rate,
        })
    }

    pub fn to_total_frames(self) -> u64 {
        let nominal = u64::from(self.frame_rate.nominal_fps());
        let h = u64::from(self.hours);
        let m = u64::from(self.minutes);
        let s = u64::from(self.seconds);
        let f = u64::from(self.frames);
        let raw = ((h * 60 + m) * 60 + s) * nominal + f;
        if self.frame_rate.is_drop_frame() {
            let total_minutes = h * 60 + m;
            let dropped = 2 * (total_minutes - total_minutes / 10);
            raw.saturating_sub(dropped)
        } else {
            raw
        }
    }

    pub fn from_total_frames(
        total_frames: u64,
        frame_rate: SmpteFrameRate,
    ) -> Result<Self, FlywheelError> {
        let max_day_frames = match frame_rate {
            SmpteFrameRate::Fps24 => 24_u64 * 3600 * 24,
            SmpteFrameRate::Fps25 => 25_u64 * 3600 * 24,
            SmpteFrameRate::Fps2997Drop => 30_u64 * 3600 * 24 - 2 * 144 * 9,
            SmpteFrameRate::Fps2997NonDrop | SmpteFrameRate::Fps30 => 30_u64 * 3600 * 24,
        };
        if total_frames >= max_day_frames {
            return Err(FlywheelError::InvalidTimecode {
                detail: format!("总帧数 {total_frames} 超出 24 小时上限 {max_day_frames}"),
            });
        }
        let adjusted = if frame_rate.is_drop_frame() {
            let d = total_frames / 17_982;
            let m = total_frames % 17_982;
            let extra = if m < 2 { 0 } else { 2 * ((m - 2) / 1_798) };
            total_frames + 18 * d + extra
        } else {
            total_frames
        };
        let nominal = u64::from(frame_rate.nominal_fps());
        let frames = (adjusted % nominal) as u8;
        let total_seconds = adjusted / nominal;
        let seconds = (total_seconds % 60) as u8;
        let total_minutes = total_seconds / 60;
        let minutes = (total_minutes % 60) as u8;
        let hours = (total_minutes / 60) as u8;
        Self::new(hours, minutes, seconds, frames, frame_rate)
    }

    pub fn to_position_us(self) -> f64 {
        self.to_total_frames() as f64 * self.frame_rate.frame_duration_us()
    }
}

impl fmt::Display for SmpteTimecode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sep = if self.frame_rate.is_drop_frame() {
            ';'
        } else {
            ':'
        };
        write!(
            f,
            "{:02}:{:02}:{:02}{}{:02}",
            self.hours, self.minutes, self.seconds, sep, self.frames
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum TimecodeSourceKind {
    LtcAudio,
    MtcQuarterFrame,
    MtcFullFrame,
}

impl TimecodeSourceKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::LtcAudio => "LTC 音频时间码",
            Self::MtcQuarterFrame => "MTC 四分之一帧",
            Self::MtcFullFrame => "MTC 完整帧",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum FlywheelState {
    Unlocked,
    Acquiring,
    Locked,
    Freewheeling,
    DriftRelocking,
    Faulted,
}

impl FlywheelState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Unlocked => "未锁定",
            Self::Acquiring => "捕获中",
            Self::Locked => "已锁定",
            Self::Freewheeling => "惯性续跑",
            Self::DriftRelocking => "漂移重锁",
            Self::Faulted => "故障停机",
        }
    }

    pub fn is_playable(self) -> bool {
        matches!(
            self,
            Self::Locked | Self::Freewheeling | Self::DriftRelocking
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FlywheelEventKind {
    AcquireStarted,
    LockAcquired,
    FrameDropped,
    FreewheelEntered,
    FreewheelExpired,
    DriftDetected,
    RelockStarted,
    RelockSettled,
    HardJumpFault,
    SourceSwitched,
    ResetRequested,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FlywheelAuditEvent {
    pub seq: u64,
    pub local_time_us: f64,
    pub from_state: FlywheelState,
    pub to_state: FlywheelState,
    pub kind: FlywheelEventKind,
    pub phase_error_us: f64,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FlywheelConfig {
    pub frame_rate: SmpteFrameRate,
    pub lock_acquire_frames: u32,
    pub lock_window_us: f64,
    pub drift_threshold_us: f64,
    pub hard_jam_threshold_us: f64,
    pub max_freewheel_frames: u32,
    pub relock_slew_ppm: f64,
    pub relock_settle_frames: u32,
    pub max_audit_events: usize,
}

impl Default for FlywheelConfig {
    fn default() -> Self {
        Self {
            frame_rate: SmpteFrameRate::Fps25,
            lock_acquire_frames: DEFAULT_LOCK_ACQUIRE_FRAMES,
            lock_window_us: DEFAULT_LOCK_WINDOW_US,
            drift_threshold_us: DEFAULT_DRIFT_THRESHOLD_US,
            hard_jam_threshold_us: DEFAULT_HARD_JAM_THRESHOLD_US,
            max_freewheel_frames: DEFAULT_MAX_FREEWHEEL_FRAMES,
            relock_slew_ppm: DEFAULT_RELOCK_SLEW_PPM,
            relock_settle_frames: DEFAULT_RELOCK_SETTLE_FRAMES,
            max_audit_events: DEFAULT_MAX_AUDIT_EVENTS,
        }
    }
}

impl FlywheelConfig {
    pub fn validate(&self) -> Result<(), FlywheelError> {
        if self.lock_acquire_frames < 2 {
            return Err(FlywheelError::InvalidConfig {
                detail: "捕获锁定所需连续帧数不得小于 2".to_string(),
            });
        }
        if !self.lock_window_us.is_finite() || self.lock_window_us <= 0.0 {
            return Err(FlywheelError::InvalidConfig {
                detail: "锁定窗口半宽必须为正的有限数值（微秒）".to_string(),
            });
        }
        if !self.drift_threshold_us.is_finite() || self.drift_threshold_us <= self.lock_window_us {
            return Err(FlywheelError::InvalidConfig {
                detail: "漂移重锁阈值必须为有限数值且大于锁定窗口半宽".to_string(),
            });
        }
        if !self.hard_jam_threshold_us.is_finite()
            || self.hard_jam_threshold_us <= self.drift_threshold_us
        {
            return Err(FlywheelError::InvalidConfig {
                detail: "硬跳变故障阈值必须为有限数值且大于漂移重锁阈值".to_string(),
            });
        }
        if self.max_freewheel_frames < 1 {
            return Err(FlywheelError::InvalidConfig {
                detail: "最大惯性续跑帧数不得小于 1".to_string(),
            });
        }
        if !self.relock_slew_ppm.is_finite()
            || self.relock_slew_ppm <= 0.0
            || self.relock_slew_ppm > MAX_ALLOWED_SLEW_PPM
        {
            return Err(FlywheelError::InvalidConfig {
                detail: "重锁速率微调上限必须在 (0, 50000] ppm 范围内".to_string(),
            });
        }
        if self.relock_settle_frames < 2 {
            return Err(FlywheelError::InvalidConfig {
                detail: "重锁稳定确认帧数不得小于 2".to_string(),
            });
        }
        if self.max_audit_events < 1 {
            return Err(FlywheelError::InvalidConfig {
                detail: "审计日志容量上限不得小于 1".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum FlywheelError {
    InvalidConfig {
        detail: String,
    },
    InvalidTimecode {
        detail: String,
    },
    NonFiniteTimestamp {
        field: String,
    },
    NonMonotonicLocalClock {
        prev_us: f64,
        curr_us: f64,
    },
    FrameRateMismatch {
        expected: SmpteFrameRate,
        actual: SmpteFrameRate,
    },
    FaultRequiresReset {
        state: FlywheelState,
    },
}

impl fmt::Display for FlywheelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig { detail } => write!(f, "飞轮配置无效：{detail}"),
            Self::InvalidTimecode { detail } => write!(f, "时间码无效：{detail}"),
            Self::NonFiniteTimestamp { field } => write!(f, "时间戳字段非有限值：{field}"),
            Self::NonMonotonicLocalClock { prev_us, curr_us } => {
                write!(
                    f,
                    "本地时钟非单调递增：前值 {prev_us} us，当前 {curr_us} us"
                )
            }
            Self::FrameRateMismatch { expected, actual } => {
                write!(f, "帧率不匹配：期望 {expected}，实际 {actual}")
            }
            Self::FaultRequiresReset { state } => {
                write!(f, "当前状态为 {}，必须显式复位后才能继续", state.label())
            }
        }
    }
}

impl std::error::Error for FlywheelError {}

#[derive(Clone, Debug, PartialEq)]
pub struct FlywheelStepOutcome {
    pub previous_state: FlywheelState,
    pub state: FlywheelState,
    pub estimated_time_us: f64,
    pub phase_error_us: f64,
    pub drift_ppm: f64,
    pub slew_applied_ppm: f64,
    pub emitted_events: Vec<FlywheelEventKind>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FlywheelTelemetry {
    pub state: FlywheelState,
    pub active_source: TimecodeSourceKind,
    pub estimated_time_us: f64,
    pub last_external_time_us: f64,
    pub phase_error_us: f64,
    pub drift_ppm: f64,
    pub consecutive_valid_frames: u32,
    pub consecutive_dropped_frames: u32,
    pub freewheel_frames_elapsed: u32,
    pub relock_settle_count: u32,
    pub total_frames_received: u64,
    pub total_drops: u64,
    pub total_relocks: u64,
    pub source_counters: BTreeMap<TimecodeSourceKind, u64>,
    pub state_visit_counts: BTreeMap<FlywheelState, u64>,
}

pub struct FlywheelStateMachine {
    config: FlywheelConfig,
    state: FlywheelState,
    active_source: TimecodeSourceKind,
    last_local_time_us: Option<f64>,
    last_external_time_us: f64,
    estimated_time_us: f64,
    phase_error_us: f64,
    drift_ppm: f64,
    consecutive_valid_frames: u32,
    consecutive_dropped_frames: u32,
    freewheel_frames_elapsed: u32,
    relock_settle_count: u32,
    total_frames_received: u64,
    total_drops: u64,
    total_relocks: u64,
    next_audit_seq: u64,
    audit_log: Vec<FlywheelAuditEvent>,
    source_counters: BTreeMap<TimecodeSourceKind, u64>,
    state_visit_counts: BTreeMap<FlywheelState, u64>,
    seen_sources: BTreeSet<TimecodeSourceKind>,
}

impl FlywheelStateMachine {
    pub fn new(
        config: FlywheelConfig,
        initial_source: TimecodeSourceKind,
    ) -> Result<Self, FlywheelError> {
        config.validate()?;
        let mut state_visit_counts = BTreeMap::new();
        state_visit_counts.insert(FlywheelState::Unlocked, 1);
        let mut seen_sources = BTreeSet::new();
        seen_sources.insert(initial_source);
        Ok(Self {
            config,
            state: FlywheelState::Unlocked,
            active_source: initial_source,
            last_local_time_us: None,
            last_external_time_us: 0.0,
            estimated_time_us: 0.0,
            phase_error_us: 0.0,
            drift_ppm: 0.0,
            consecutive_valid_frames: 0,
            consecutive_dropped_frames: 0,
            freewheel_frames_elapsed: 0,
            relock_settle_count: 0,
            total_frames_received: 0,
            total_drops: 0,
            total_relocks: 0,
            next_audit_seq: 1,
            audit_log: Vec::new(),
            source_counters: BTreeMap::new(),
            state_visit_counts,
            seen_sources,
        })
    }

    pub fn config(&self) -> &FlywheelConfig {
        &self.config
    }

    pub fn active_state(&self) -> FlywheelState {
        self.state
    }

    pub fn seen_sources(&self) -> &BTreeSet<TimecodeSourceKind> {
        &self.seen_sources
    }

    pub fn audit_events(&self) -> &[FlywheelAuditEvent] {
        &self.audit_log
    }

    pub fn telemetry(&self) -> FlywheelTelemetry {
        FlywheelTelemetry {
            state: self.state,
            active_source: self.active_source,
            estimated_time_us: self.estimated_time_us,
            last_external_time_us: self.last_external_time_us,
            phase_error_us: self.phase_error_us,
            drift_ppm: self.drift_ppm,
            consecutive_valid_frames: self.consecutive_valid_frames,
            consecutive_dropped_frames: self.consecutive_dropped_frames,
            freewheel_frames_elapsed: self.freewheel_frames_elapsed,
            relock_settle_count: self.relock_settle_count,
            total_frames_received: self.total_frames_received,
            total_drops: self.total_drops,
            total_relocks: self.total_relocks,
            source_counters: self.source_counters.clone(),
            state_visit_counts: self.state_visit_counts.clone(),
        }
    }

    pub fn reset(&mut self, local_time_us: f64) -> Result<(), FlywheelError> {
        ensure_finite(local_time_us, "local_time_us")?;
        if let Some(prev) = self.last_local_time_us
            && local_time_us < prev
        {
            return Err(FlywheelError::NonMonotonicLocalClock {
                prev_us: prev,
                curr_us: local_time_us,
            });
        }
        let prev_state = self.state;
        self.state = FlywheelState::Unlocked;
        self.last_local_time_us = Some(local_time_us);
        self.phase_error_us = 0.0;
        self.drift_ppm = 0.0;
        self.consecutive_valid_frames = 0;
        self.consecutive_dropped_frames = 0;
        self.freewheel_frames_elapsed = 0;
        self.relock_settle_count = 0;
        self.record_state_visit(FlywheelState::Unlocked);
        self.push_audit(
            local_time_us,
            prev_state,
            FlywheelState::Unlocked,
            FlywheelEventKind::ResetRequested,
            0.0,
            "已执行显式复位，飞轮回到未锁定状态".to_string(),
        );
        Ok(())
    }

    pub fn ingest_frame(
        &mut self,
        local_time_us: f64,
        tc: SmpteTimecode,
        source: TimecodeSourceKind,
    ) -> Result<FlywheelStepOutcome, FlywheelError> {
        ensure_finite(local_time_us, "local_time_us")?;
        if tc.frame_rate != self.config.frame_rate {
            return Err(FlywheelError::FrameRateMismatch {
                expected: self.config.frame_rate,
                actual: tc.frame_rate,
            });
        }
        if self.state == FlywheelState::Faulted {
            return Err(FlywheelError::FaultRequiresReset { state: self.state });
        }
        let dt_us = self.advance_local_clock(local_time_us)?;
        let ext_us = tc.to_position_us();
        let prev_state = self.state;
        let mut emitted = Vec::new();
        let mut slew_applied_ppm = 0.0;

        self.seen_sources.insert(source);
        *self.source_counters.entry(source).or_insert(0) += 1;
        self.total_frames_received = self.total_frames_received.saturating_add(1);

        if source != self.active_source {
            self.active_source = source;
            emitted.push(FlywheelEventKind::SourceSwitched);
            self.push_audit(
                local_time_us,
                prev_state,
                prev_state,
                FlywheelEventKind::SourceSwitched,
                self.phase_error_us,
                format!("同步源切换为 {}", source.label()),
            );
        }

        let rate_scale = 1.0 + self.drift_ppm / ONE_MILLION;
        let predicted_us = match dt_us {
            Some(dt) => self.estimated_time_us + dt * rate_scale,
            None => ext_us,
        };
        let phase_err = ext_us - predicted_us;
        self.phase_error_us = phase_err;
        self.last_external_time_us = ext_us;
        self.consecutive_dropped_frames = 0;

        match prev_state {
            FlywheelState::Unlocked => {
                self.estimated_time_us = ext_us;
                self.drift_ppm = 0.0;
                self.consecutive_valid_frames = 1;
                self.freewheel_frames_elapsed = 0;
                self.relock_settle_count = 0;
                self.transition(
                    local_time_us,
                    FlywheelState::Acquiring,
                    FlywheelEventKind::AcquireStarted,
                    phase_err,
                    format!("收到首帧 {tc}，进入捕获窗口"),
                    &mut emitted,
                );
            }
            FlywheelState::Acquiring => {
                let abs_err = phase_err.abs();
                if abs_err > self.config.hard_jam_threshold_us {
                    self.estimated_time_us = ext_us;
                    self.consecutive_valid_frames = 1;
                    self.transition(
                        local_time_us,
                        FlywheelState::Unlocked,
                        FlywheelEventKind::HardJumpFault,
                        phase_err,
                        format!("捕获阶段检测到超限跳变 {abs_err:.1} us，退回未锁定"),
                        &mut emitted,
                    );
                } else {
                    self.estimated_time_us = ext_us;
                    self.consecutive_valid_frames = self.consecutive_valid_frames.saturating_add(1);
                    if self.consecutive_valid_frames >= self.config.lock_acquire_frames {
                        self.phase_error_us = 0.0;
                        self.transition(
                            local_time_us,
                            FlywheelState::Locked,
                            FlywheelEventKind::LockAcquired,
                            0.0,
                            format!(
                                "连续 {} 帧有效，已进入锁定状态",
                                self.consecutive_valid_frames
                            ),
                            &mut emitted,
                        );
                    }
                }
            }
            FlywheelState::Locked => {
                let abs_err = phase_err.abs();
                if abs_err > self.config.hard_jam_threshold_us {
                    self.transition(
                        local_time_us,
                        FlywheelState::Faulted,
                        FlywheelEventKind::HardJumpFault,
                        phase_err,
                        format!("锁定阶段发生硬跳变 {abs_err:.1} us，触发故障停机"),
                        &mut emitted,
                    );
                } else if abs_err > self.config.drift_threshold_us {
                    self.total_relocks = self.total_relocks.saturating_add(1);
                    self.relock_settle_count = 0;
                    slew_applied_ppm = self.compute_slew_ppm(phase_err);
                    self.estimated_time_us =
                        predicted_us + self.slew_step_us(dt_us, slew_applied_ppm, phase_err);
                    self.update_drift_estimate(dt_us, phase_err);
                    self.transition(
                        local_time_us,
                        FlywheelState::DriftRelocking,
                        FlywheelEventKind::DriftDetected,
                        phase_err,
                        format!("相位漂移 {abs_err:.1} us 超过重锁阈值，启动受控重锁"),
                        &mut emitted,
                    );
                } else {
                    let correction = phase_err * 0.25;
                    self.estimated_time_us = predicted_us + correction;
                    self.update_drift_estimate(dt_us, phase_err);
                    self.phase_error_us = ext_us - self.estimated_time_us;
                    self.consecutive_valid_frames = self.consecutive_valid_frames.saturating_add(1);
                }
            }
            FlywheelState::Freewheeling => {
                let abs_err = phase_err.abs();
                if abs_err > self.config.hard_jam_threshold_us {
                    self.transition(
                        local_time_us,
                        FlywheelState::Faulted,
                        FlywheelEventKind::HardJumpFault,
                        phase_err,
                        format!("惯性续跑恢复时发生硬跳变 {abs_err:.1} us，触发故障停机"),
                        &mut emitted,
                    );
                } else if abs_err <= self.config.lock_window_us {
                    self.freewheel_frames_elapsed = 0;
                    self.estimated_time_us = ext_us;
                    self.phase_error_us = 0.0;
                    self.transition(
                        local_time_us,
                        FlywheelState::Locked,
                        FlywheelEventKind::LockAcquired,
                        0.0,
                        format!("惯性续跑恢复且误差 {abs_err:.1} us 在锁定窗口内，直接重锁"),
                        &mut emitted,
                    );
                } else {
                    self.freewheel_frames_elapsed = 0;
                    self.total_relocks = self.total_relocks.saturating_add(1);
                    self.relock_settle_count = 0;
                    slew_applied_ppm = self.compute_slew_ppm(phase_err);
                    self.estimated_time_us =
                        predicted_us + self.slew_step_us(dt_us, slew_applied_ppm, phase_err);
                    self.transition(
                        local_time_us,
                        FlywheelState::DriftRelocking,
                        FlywheelEventKind::RelockStarted,
                        phase_err,
                        format!("惯性续跑恢复但存在相位差 {abs_err:.1} us，进入漂移重锁"),
                        &mut emitted,
                    );
                }
            }
            FlywheelState::DriftRelocking => {
                let abs_err = phase_err.abs();
                if abs_err > self.config.hard_jam_threshold_us {
                    self.transition(
                        local_time_us,
                        FlywheelState::Faulted,
                        FlywheelEventKind::HardJumpFault,
                        phase_err,
                        format!("漂移重锁期间发生硬跳变 {abs_err:.1} us，触发故障停机"),
                        &mut emitted,
                    );
                } else {
                    slew_applied_ppm = self.compute_slew_ppm(phase_err);
                    self.estimated_time_us =
                        predicted_us + self.slew_step_us(dt_us, slew_applied_ppm, phase_err);
                    let remaining_err = ext_us - self.estimated_time_us;
                    self.phase_error_us = remaining_err;
                    if remaining_err.abs() <= self.config.lock_window_us {
                        self.relock_settle_count = self.relock_settle_count.saturating_add(1);
                        if self.relock_settle_count >= self.config.relock_settle_frames {
                            self.estimated_time_us = ext_us;
                            self.phase_error_us = 0.0;
                            self.transition(
                                local_time_us,
                                FlywheelState::Locked,
                                FlywheelEventKind::RelockSettled,
                                0.0,
                                format!(
                                    "连续 {} 帧收敛至锁定窗口内，漂移重锁完成",
                                    self.relock_settle_count
                                ),
                                &mut emitted,
                            );
                        }
                    } else {
                        self.relock_settle_count = 0;
                    }
                }
            }
            FlywheelState::Faulted => {}
        }

        Ok(FlywheelStepOutcome {
            previous_state: prev_state,
            state: self.state,
            estimated_time_us: self.estimated_time_us,
            phase_error_us: self.phase_error_us,
            drift_ppm: self.drift_ppm,
            slew_applied_ppm,
            emitted_events: emitted,
        })
    }

    pub fn advance_drop(
        &mut self,
        local_time_us: f64,
    ) -> Result<FlywheelStepOutcome, FlywheelError> {
        ensure_finite(local_time_us, "local_time_us")?;
        if self.state == FlywheelState::Faulted {
            return Err(FlywheelError::FaultRequiresReset { state: self.state });
        }
        let dt_us = self.advance_local_clock(local_time_us)?;
        let prev_state = self.state;
        let mut emitted = Vec::new();

        self.consecutive_dropped_frames = self.consecutive_dropped_frames.saturating_add(1);
        self.total_drops = self.total_drops.saturating_add(1);
        emitted.push(FlywheelEventKind::FrameDropped);

        let step_us = dt_us.unwrap_or_else(|| self.config.frame_rate.frame_duration_us());
        let rate_scale = 1.0 + self.drift_ppm / ONE_MILLION;

        match prev_state {
            FlywheelState::Unlocked => {
                self.push_audit(
                    local_time_us,
                    prev_state,
                    FlywheelState::Unlocked,
                    FlywheelEventKind::FrameDropped,
                    self.phase_error_us,
                    "未锁定状态丢帧，保持等待".to_string(),
                );
            }
            FlywheelState::Acquiring => {
                self.consecutive_valid_frames = 0;
                self.transition(
                    local_time_us,
                    FlywheelState::Unlocked,
                    FlywheelEventKind::FrameDropped,
                    self.phase_error_us,
                    "捕获阶段丢帧，清零连续计数并退回未锁定".to_string(),
                    &mut emitted,
                );
            }
            FlywheelState::Locked | FlywheelState::DriftRelocking => {
                self.estimated_time_us += step_us * rate_scale;
                self.freewheel_frames_elapsed = 1;
                self.relock_settle_count = 0;
                self.transition(
                    local_time_us,
                    FlywheelState::Freewheeling,
                    FlywheelEventKind::FreewheelEntered,
                    self.phase_error_us,
                    format!(
                        "检测到丢帧，按当前速率漂移 {:.2} ppm 进入惯性续跑",
                        self.drift_ppm
                    ),
                    &mut emitted,
                );
            }
            FlywheelState::Freewheeling => {
                self.estimated_time_us += step_us * rate_scale;
                self.freewheel_frames_elapsed = self.freewheel_frames_elapsed.saturating_add(1);
                if self.freewheel_frames_elapsed > self.config.max_freewheel_frames {
                    self.transition(
                        local_time_us,
                        FlywheelState::Faulted,
                        FlywheelEventKind::FreewheelExpired,
                        self.phase_error_us,
                        format!(
                            "惯性续跑达到上限 {} 帧仍未恢复，进入故障停机",
                            self.config.max_freewheel_frames
                        ),
                        &mut emitted,
                    );
                } else {
                    self.push_audit(
                        local_time_us,
                        prev_state,
                        FlywheelState::Freewheeling,
                        FlywheelEventKind::FrameDropped,
                        self.phase_error_us,
                        format!(
                            "惯性续跑第 {} / {} 帧",
                            self.freewheel_frames_elapsed, self.config.max_freewheel_frames
                        ),
                    );
                }
            }
            FlywheelState::Faulted => {}
        }

        Ok(FlywheelStepOutcome {
            previous_state: prev_state,
            state: self.state,
            estimated_time_us: self.estimated_time_us,
            phase_error_us: self.phase_error_us,
            drift_ppm: self.drift_ppm,
            slew_applied_ppm: 0.0,
            emitted_events: emitted,
        })
    }

    fn advance_local_clock(&mut self, local_time_us: f64) -> Result<Option<f64>, FlywheelError> {
        let dt = match self.last_local_time_us {
            Some(prev) => {
                if local_time_us <= prev {
                    return Err(FlywheelError::NonMonotonicLocalClock {
                        prev_us: prev,
                        curr_us: local_time_us,
                    });
                }
                Some(local_time_us - prev)
            }
            None => None,
        };
        self.last_local_time_us = Some(local_time_us);
        Ok(dt)
    }

    fn update_drift_estimate(&mut self, dt_us: Option<f64>, phase_err_us: f64) {
        if let Some(dt) = dt_us
            && dt > 0.0
        {
            let instantaneous_ppm = (phase_err_us / dt) * ONE_MILLION;
            let clamped =
                instantaneous_ppm.clamp(-self.config.relock_slew_ppm, self.config.relock_slew_ppm);
            self.drift_ppm = self.drift_ppm * 0.8 + clamped * 0.2;
        }
    }

    fn compute_slew_ppm(&self, phase_err_us: f64) -> f64 {
        let sign = if phase_err_us >= 0.0 { 1.0 } else { -1.0 };
        sign * self.config.relock_slew_ppm
    }

    fn slew_step_us(&self, dt_us: Option<f64>, slew_ppm: f64, phase_err_us: f64) -> f64 {
        let dt = dt_us.unwrap_or_else(|| self.config.frame_rate.frame_duration_us());
        let max_step = dt * (slew_ppm.abs() / ONE_MILLION);
        phase_err_us.clamp(-max_step, max_step)
    }

    fn transition(
        &mut self,
        local_time_us: f64,
        to_state: FlywheelState,
        kind: FlywheelEventKind,
        phase_error_us: f64,
        detail: String,
        emitted: &mut Vec<FlywheelEventKind>,
    ) {
        let from_state = self.state;
        self.state = to_state;
        self.record_state_visit(to_state);
        emitted.push(kind);
        self.push_audit(
            local_time_us,
            from_state,
            to_state,
            kind,
            phase_error_us,
            detail,
        );
    }

    fn record_state_visit(&mut self, state: FlywheelState) {
        *self.state_visit_counts.entry(state).or_insert(0) += 1;
    }

    fn push_audit(
        &mut self,
        local_time_us: f64,
        from_state: FlywheelState,
        to_state: FlywheelState,
        kind: FlywheelEventKind,
        phase_error_us: f64,
        detail: String,
    ) {
        if self.audit_log.len() >= self.config.max_audit_events {
            let overflow = self.audit_log.len() + 1 - self.config.max_audit_events;
            self.audit_log.drain(0..overflow);
        }
        let seq = self.next_audit_seq;
        self.next_audit_seq = self.next_audit_seq.saturating_add(1);
        self.audit_log.push(FlywheelAuditEvent {
            seq,
            local_time_us,
            from_state,
            to_state,
            kind,
            phase_error_us,
            detail,
        });
    }
}

fn ensure_finite(value: f64, field: &str) -> Result<(), FlywheelError> {
    if !value.is_finite() {
        return Err(FlywheelError::NonFiniteTimestamp {
            field: field.to_string(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
