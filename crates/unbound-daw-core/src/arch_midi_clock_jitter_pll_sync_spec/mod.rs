use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const PPQN_TICKS_PER_QUARTER: u32 = 24;
const TICKS_PER_SPP_SIXTEENTH: u64 = 6;
const MICROSECONDS_PER_MINUTE: f64 = 60_000_000.0;
const STATUS_TIMING_CLOCK: u8 = 0xF8;
const STATUS_START: u8 = 0xFA;
const STATUS_CONTINUE: u8 = 0xFB;
const STATUS_STOP: u8 = 0xFC;
const STATUS_SONG_POSITION_POINTER: u8 = 0xF2;

#[derive(Debug, Clone, PartialEq)]
pub enum SyncError {
    InvalidConfig(String),
    InvalidMidiByte(String),
    InvalidTimestamp(String),
    InvalidAudioWindow(String),
}

impl fmt::Display for SyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "同步配置无效：{}", msg),
            Self::InvalidMidiByte(msg) => write!(f, "MIDI 同步字节无效：{}", msg),
            Self::InvalidTimestamp(msg) => write!(f, "时间戳异常：{}", msg),
            Self::InvalidAudioWindow(msg) => write!(f, "音频块时间窗口无效：{}", msg),
        }
    }
}

impl std::error::Error for SyncError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MidiSyncMessage {
    TimingClock,
    Start,
    Continue,
    Stop,
    SongPositionPointer { lsb: u8, msb: u8 },
}

impl MidiSyncMessage {
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, SyncError> {
        let Some(&status) = bytes.first() else {
            return Err(SyncError::InvalidMidiByte("输入字节序列为空".to_string()));
        };
        match status {
            STATUS_TIMING_CLOCK => Ok(Self::TimingClock),
            STATUS_START => Ok(Self::Start),
            STATUS_CONTINUE => Ok(Self::Continue),
            STATUS_STOP => Ok(Self::Stop),
            STATUS_SONG_POSITION_POINTER => {
                if bytes.len() < 3 {
                    return Err(SyncError::InvalidMidiByte(
                        "歌曲位置指针消息长度不足三字节".to_string(),
                    ));
                }
                let lsb = bytes[1];
                let msb = bytes[2];
                if lsb > 0x7F || msb > 0x7F {
                    return Err(SyncError::InvalidMidiByte(
                        "歌曲位置指针数据字节超出七位有效范围".to_string(),
                    ));
                }
                Ok(Self::SongPositionPointer { lsb, msb })
            }
            _ => Err(SyncError::InvalidMidiByte(format!(
                "不支持的 MIDI 实时或系统公共状态字节：0x{:02X}",
                status
            ))),
        }
    }

    pub fn spp_sixteenths(lsb: u8, msb: u8) -> Result<u16, SyncError> {
        if lsb > 0x7F || msb > 0x7F {
            return Err(SyncError::InvalidMidiByte(
                "歌曲位置指针高低字节必须位于零至一百二十七之间".to_string(),
            ));
        }
        Ok(((msb as u16) << 7) | (lsb as u16))
    }

    pub fn spp_to_ticks(lsb: u8, msb: u8) -> Result<u64, SyncError> {
        let sixteenths = Self::spp_sixteenths(lsb, msb)?;
        Ok((sixteenths as u64) * TICKS_PER_SPP_SIXTEENTH)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TransportState {
    Stopped,
    ArmedStart,
    ArmedContinue,
    Running,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SyncLockState {
    Unlocked,
    Acquiring,
    Locked,
    Flywheel,
    Lost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LockLossPolicy {
    HoldFreewheel,
    GracefulFadeStop,
    ImmediateStop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OutlierReason {
    NonMonotonicTimestamp,
    UsbBurstTooClose,
    DelayedSpike,
    TempoOutOfBounds,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum JitterGrade {
    StudioTight,
    Acceptable,
    Elevated,
    Severe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CatchUpMode {
    Aligned,
    SmoothSlew,
    CrossfadeJump,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlertSeverity {
    Info,
    Warning,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlertKind {
    LockAcquired,
    OutlierRejected,
    TempoStepReacquire,
    CatchUpStarted,
    CatchUpCompleted,
    FlywheelEntered,
    FlywheelRecovered,
    SyncLost,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SyncAlert {
    pub sequence: u64,
    pub timestamp_us: u64,
    pub severity: AlertSeverity,
    pub kind: AlertKind,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PllSyncConfig {
    pub initial_bpm: f64,
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub loop_bandwidth_hz: f64,
    pub damping_ratio: f64,
    pub lock_acquire_pulses: u32,
    pub outlier_min_ratio: f64,
    pub outlier_max_ratio: f64,
    pub outlier_sigma_limit: f64,
    pub reacquire_outlier_threshold: u32,
    pub jitter_window_size: usize,
    pub max_slew_rate_pct: f64,
    pub slew_max_ticks: f64,
    pub crossfade_jump_ms: f64,
    pub flywheel_enter_multiplier: f64,
    pub flywheel_max_duration_us: u64,
    pub lock_loss_policy: LockLossPolicy,
    pub max_alert_history: usize,
}

impl Default for PllSyncConfig {
    fn default() -> Self {
        Self {
            initial_bpm: 120.0,
            min_bpm: 30.0,
            max_bpm: 300.0,
            loop_bandwidth_hz: 1.8,
            damping_ratio: 0.707_106_78,
            lock_acquire_pulses: 12,
            outlier_min_ratio: 0.55,
            outlier_max_ratio: 1.65,
            outlier_sigma_limit: 4.0,
            reacquire_outlier_threshold: 4,
            jitter_window_size: 24,
            max_slew_rate_pct: 5.0,
            slew_max_ticks: 24.0,
            crossfade_jump_ms: 12.0,
            flywheel_enter_multiplier: 2.5,
            flywheel_max_duration_us: 2_000_000,
            lock_loss_policy: LockLossPolicy::GracefulFadeStop,
            max_alert_history: 64,
        }
    }
}

impl PllSyncConfig {
    pub fn validate(&self) -> Result<(), SyncError> {
        if !self.min_bpm.is_finite() || !self.max_bpm.is_finite() || !self.initial_bpm.is_finite() {
            return Err(SyncError::InvalidConfig(
                "速度范围与初始速度必须为有限数值".to_string(),
            ));
        }
        if self.min_bpm < 10.0 || self.max_bpm > 600.0 || self.min_bpm >= self.max_bpm {
            return Err(SyncError::InvalidConfig(
                "最小速度与最大速度范围不合法".to_string(),
            ));
        }
        if self.initial_bpm < self.min_bpm || self.initial_bpm > self.max_bpm {
            return Err(SyncError::InvalidConfig(
                "初始速度必须位于允许的速度区间内".to_string(),
            ));
        }
        if !self.loop_bandwidth_hz.is_finite()
            || self.loop_bandwidth_hz <= 0.05
            || self.loop_bandwidth_hz > 20.0
        {
            return Err(SyncError::InvalidConfig(
                "锁相环带宽必须处于零点零五至二十赫兹之间".to_string(),
            ));
        }
        if !self.damping_ratio.is_finite() || self.damping_ratio < 0.3 || self.damping_ratio > 2.0 {
            return Err(SyncError::InvalidConfig(
                "锁相环阻尼比必须处于零点三至二点零之间".to_string(),
            ));
        }
        if self.lock_acquire_pulses < 3 {
            return Err(SyncError::InvalidConfig(
                "锁定所需脉冲数不得少于三个".to_string(),
            ));
        }
        if !self.outlier_min_ratio.is_finite()
            || !self.outlier_max_ratio.is_finite()
            || self.outlier_min_ratio <= 0.05
            || self.outlier_min_ratio >= 0.95
            || self.outlier_max_ratio <= 1.05
        {
            return Err(SyncError::InvalidConfig(
                "离群脉冲比例阈值设置不合法".to_string(),
            ));
        }
        if !self.outlier_sigma_limit.is_finite() || self.outlier_sigma_limit < 1.5 {
            return Err(SyncError::InvalidConfig(
                "离群标准差倍频门限不得低于一点五".to_string(),
            ));
        }
        if self.reacquire_outlier_threshold < 2 {
            return Err(SyncError::InvalidConfig(
                "连续离群重锁定计数不得少于两次".to_string(),
            ));
        }
        if self.jitter_window_size < 4 {
            return Err(SyncError::InvalidConfig(
                "抖动统计滑窗长度不得小于四".to_string(),
            ));
        }
        if !self.max_slew_rate_pct.is_finite()
            || self.max_slew_rate_pct <= 0.1
            || self.max_slew_rate_pct > 25.0
        {
            return Err(SyncError::InvalidConfig(
                "无跳音追赶最大变速比例必须处于零点一至二十五之间".to_string(),
            ));
        }
        if !self.slew_max_ticks.is_finite() || self.slew_max_ticks < 1.0 {
            return Err(SyncError::InvalidConfig(
                "平滑追赶最大刻度差不得小于一".to_string(),
            ));
        }
        if !self.crossfade_jump_ms.is_finite() || self.crossfade_jump_ms <= 0.0 {
            return Err(SyncError::InvalidConfig(
                "交叉淡化跳转时长必须大于零".to_string(),
            ));
        }
        if !self.flywheel_enter_multiplier.is_finite() || self.flywheel_enter_multiplier < 1.5 {
            return Err(SyncError::InvalidConfig(
                "惯性飞轮进入倍数不得低于一点五".to_string(),
            ));
        }
        if self.flywheel_max_duration_us < 100_000 {
            return Err(SyncError::InvalidConfig(
                "惯性飞轮最长维持时间不得低于一百毫秒".to_string(),
            ));
        }
        if self.max_alert_history == 0 {
            return Err(SyncError::InvalidConfig(
                "告警历史容量必须大于零".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct JitterMetrics {
    pub rms_jitter_us: f64,
    pub peak_jitter_us: f64,
    pub last_phase_error_us: f64,
    pub accepted_pulses: u64,
    pub rejected_outliers: u64,
    pub consecutive_outliers: u32,
    pub outlier_breakdown: BTreeMap<OutlierReason, u64>,
    pub grade: JitterGrade,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CatchUpState {
    pub mode: CatchUpMode,
    pub remaining_ticks: f64,
    pub active_rate_ratio: f64,
    pub crossfade_ms: f64,
    pub target_tick: f64,
    pub completed_catch_ups: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioBlockSyncPlan {
    pub start_us: u64,
    pub end_us: u64,
    pub start_tick: f64,
    pub end_tick: f64,
    pub start_beat: f64,
    pub end_beat: f64,
    pub effective_bpm: f64,
    pub tempo_ratio: f64,
    pub lock_state: SyncLockState,
    pub transport_state: TransportState,
    pub catch_up_mode: CatchUpMode,
    pub crossfade_active: bool,
    pub fade_out_recommended: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockPulseOutcome {
    pub accepted: bool,
    pub outlier_reason: Option<OutlierReason>,
    pub filtered_bpm: f64,
    pub filtered_period_us: f64,
    pub phase_error_us: f64,
    pub lock_state: SyncLockState,
    pub transport_state: TransportState,
    pub song_position_ticks: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SyncDiagnosticsSnapshot {
    pub lock_state: SyncLockState,
    pub transport_state: TransportState,
    pub filtered_bpm: f64,
    pub filtered_period_us: f64,
    pub song_position_ticks: f64,
    pub song_position_beats: f64,
    pub flywheel_elapsed_us: u64,
    pub jitter: JitterMetrics,
    pub catch_up: CatchUpState,
    pub active_alert_kinds: BTreeSet<AlertKind>,
    pub recent_alerts: Vec<SyncAlert>,
    pub summary: String,
}

pub struct MidiClockPllSynchronizer {
    config: PllSyncConfig,
    transport_state: TransportState,
    lock_state: SyncLockState,
    filtered_period_us: f64,
    predicted_next_us: Option<f64>,
    last_raw_timestamp_us: Option<u64>,
    last_valid_pulse_us: Option<u64>,
    last_audio_clock_us: Option<u64>,
    song_position_ticks: f64,
    staged_spp_ticks: Option<u64>,
    consecutive_valid_pulses: u32,
    consecutive_outliers: u32,
    pending_step_intervals: Vec<f64>,
    accepted_pulses: u64,
    rejected_outliers: u64,
    outlier_breakdown: BTreeMap<OutlierReason, u64>,
    phase_error_window: Vec<f64>,
    last_phase_error_us: f64,
    peak_jitter_us: f64,
    flywheel_started_us: Option<u64>,
    flywheel_elapsed_us: u64,
    catch_up_mode: CatchUpMode,
    catch_up_remaining_ticks: f64,
    catch_up_target_tick: f64,
    catch_up_rate_ratio: f64,
    catch_up_crossfade_remaining_ms: f64,
    completed_catch_ups: u64,
    alert_sequence: u64,
    alerts: BTreeMap<u64, SyncAlert>,
    active_alert_kinds: BTreeSet<AlertKind>,
}

impl MidiClockPllSynchronizer {
    pub fn new(config: PllSyncConfig) -> Result<Self, SyncError> {
        config.validate()?;
        let initial_period_us = bpm_to_period_us(config.initial_bpm);
        Ok(Self {
            config,
            transport_state: TransportState::Stopped,
            lock_state: SyncLockState::Unlocked,
            filtered_period_us: initial_period_us,
            predicted_next_us: None,
            last_raw_timestamp_us: None,
            last_valid_pulse_us: None,
            last_audio_clock_us: None,
            song_position_ticks: 0.0,
            staged_spp_ticks: None,
            consecutive_valid_pulses: 0,
            consecutive_outliers: 0,
            pending_step_intervals: Vec::new(),
            accepted_pulses: 0,
            rejected_outliers: 0,
            outlier_breakdown: BTreeMap::new(),
            phase_error_window: Vec::new(),
            last_phase_error_us: 0.0,
            peak_jitter_us: 0.0,
            flywheel_started_us: None,
            flywheel_elapsed_us: 0,
            catch_up_mode: CatchUpMode::Aligned,
            catch_up_remaining_ticks: 0.0,
            catch_up_target_tick: 0.0,
            catch_up_rate_ratio: 1.0,
            catch_up_crossfade_remaining_ms: 0.0,
            completed_catch_ups: 0,
            alert_sequence: 0,
            alerts: BTreeMap::new(),
            active_alert_kinds: BTreeSet::new(),
        })
    }

    pub fn config(&self) -> &PllSyncConfig {
        &self.config
    }

    pub fn transport_state(&self) -> TransportState {
        self.transport_state
    }

    pub fn lock_state(&self) -> SyncLockState {
        self.lock_state
    }

    pub fn filtered_bpm(&self) -> f64 {
        period_us_to_bpm(self.filtered_period_us)
    }

    pub fn filtered_period_us(&self) -> f64 {
        self.filtered_period_us
    }

    pub fn song_position_ticks(&self) -> f64 {
        self.song_position_ticks
    }

    pub fn song_position_beats(&self) -> f64 {
        self.song_position_ticks / (PPQN_TICKS_PER_QUARTER as f64)
    }

    pub fn handle_raw_bytes(
        &mut self,
        bytes: &[u8],
        timestamp_us: u64,
    ) -> Result<Option<ClockPulseOutcome>, SyncError> {
        let message = MidiSyncMessage::from_bytes(bytes)?;
        self.handle_message(message, timestamp_us)
    }

    pub fn handle_message(
        &mut self,
        message: MidiSyncMessage,
        timestamp_us: u64,
    ) -> Result<Option<ClockPulseOutcome>, SyncError> {
        match message {
            MidiSyncMessage::TimingClock => {
                let outcome = self.process_timing_clock(timestamp_us)?;
                Ok(Some(outcome))
            }
            MidiSyncMessage::Start => {
                self.song_position_ticks = 0.0;
                self.staged_spp_ticks = None;
                self.clear_catch_up();
                self.transport_state = TransportState::ArmedStart;
                Ok(None)
            }
            MidiSyncMessage::Continue => {
                if let Some(staged) = self.staged_spp_ticks.take() {
                    self.song_position_ticks = staged as f64;
                }
                self.transport_state = TransportState::ArmedContinue;
                Ok(None)
            }
            MidiSyncMessage::Stop => {
                self.transport_state = TransportState::Stopped;
                self.clear_catch_up();
                self.flywheel_started_us = None;
                self.flywheel_elapsed_us = 0;
                self.active_alert_kinds.remove(&AlertKind::FlywheelEntered);
                Ok(None)
            }
            MidiSyncMessage::SongPositionPointer { lsb, msb } => {
                let target_ticks = MidiSyncMessage::spp_to_ticks(lsb, msb)?;
                self.apply_song_position_pointer(target_ticks, timestamp_us);
                Ok(None)
            }
        }
    }

    fn apply_song_position_pointer(&mut self, target_ticks: u64, timestamp_us: u64) {
        let target_f64 = target_ticks as f64;
        if self.transport_state != TransportState::Running {
            self.song_position_ticks = target_f64;
            self.staged_spp_ticks = Some(target_ticks);
            self.clear_catch_up();
            return;
        }
        let delta = target_f64 - self.song_position_ticks;
        if delta.abs() <= 0.01 {
            self.clear_catch_up();
            return;
        }
        self.catch_up_target_tick = target_f64;
        self.catch_up_remaining_ticks = delta;
        if delta.abs() <= self.config.slew_max_ticks {
            let max_delta_ratio = self.config.max_slew_rate_pct / 100.0;
            let direction = if delta >= 0.0 { 1.0 } else { -1.0 };
            self.catch_up_mode = CatchUpMode::SmoothSlew;
            self.catch_up_rate_ratio = 1.0 + direction * max_delta_ratio;
            self.catch_up_crossfade_remaining_ms = 0.0;
            self.push_alert(
                timestamp_us,
                AlertSeverity::Info,
                AlertKind::CatchUpStarted,
                format!(
                    "收到运行态歌曲位置指针，启动平滑变速追赶（目标偏差 {:.2} 刻度）",
                    delta
                ),
            );
        } else {
            self.catch_up_mode = CatchUpMode::CrossfadeJump;
            self.catch_up_rate_ratio = 1.0;
            self.catch_up_crossfade_remaining_ms = self.config.crossfade_jump_ms;
            self.song_position_ticks = target_f64;
            self.catch_up_remaining_ticks = 0.0;
            self.completed_catch_ups += 1;
            self.push_alert(
                timestamp_us,
                AlertSeverity::Warning,
                AlertKind::CatchUpStarted,
                format!(
                    "歌曲位置指针跨度过大（{:.2} 刻度），执行 {:.1} 毫秒交叉淡化无跳音跳转",
                    delta, self.config.crossfade_jump_ms
                ),
            );
        }
    }

    fn process_timing_clock(&mut self, timestamp_us: u64) -> Result<ClockPulseOutcome, SyncError> {
        let prev_raw_opt = self.last_raw_timestamp_us;
        if let Some(prev_raw) = prev_raw_opt
            && timestamp_us < prev_raw
        {
            self.record_outlier(OutlierReason::NonMonotonicTimestamp, timestamp_us);
            return Err(SyncError::InvalidTimestamp(format!(
                "脉冲时间戳倒退：当前 {} 微秒小于前序 {} 微秒",
                timestamp_us, prev_raw
            )));
        }
        self.last_raw_timestamp_us = Some(timestamp_us);

        let was_flywheel = self.lock_state == SyncLockState::Flywheel;
        if was_flywheel || self.lock_state == SyncLockState::Lost {
            self.flywheel_started_us = None;
            self.flywheel_elapsed_us = 0;
            self.active_alert_kinds.remove(&AlertKind::FlywheelEntered);
            self.active_alert_kinds.remove(&AlertKind::SyncLost);
            if was_flywheel {
                self.push_alert(
                    timestamp_us,
                    AlertSeverity::Info,
                    AlertKind::FlywheelRecovered,
                    "外部 MIDI 时钟脉冲已恢复，退出惯性飞轮并重新锁相".to_string(),
                );
            }
            self.lock_state = SyncLockState::Acquiring;
            self.consecutive_valid_pulses = 1;
            self.predicted_next_us = Some((timestamp_us as f64) + self.filtered_period_us);
            self.last_valid_pulse_us = Some(timestamp_us);
            self.advance_transport_on_clock();
            return Ok(ClockPulseOutcome {
                accepted: true,
                outlier_reason: None,
                filtered_bpm: self.filtered_bpm(),
                filtered_period_us: self.filtered_period_us,
                phase_error_us: 0.0,
                lock_state: self.lock_state,
                transport_state: self.transport_state,
                song_position_ticks: self.song_position_ticks,
            });
        }

        let Some(prev_valid) = self.last_valid_pulse_us else {
            self.last_valid_pulse_us = Some(timestamp_us);
            self.predicted_next_us = Some((timestamp_us as f64) + self.filtered_period_us);
            self.lock_state = SyncLockState::Acquiring;
            self.consecutive_valid_pulses = 1;
            self.accepted_pulses += 1;
            self.advance_transport_on_clock();
            return Ok(ClockPulseOutcome {
                accepted: true,
                outlier_reason: None,
                filtered_bpm: self.filtered_bpm(),
                filtered_period_us: self.filtered_period_us,
                phase_error_us: 0.0,
                lock_state: self.lock_state,
                transport_state: self.transport_state,
                song_position_ticks: self.song_position_ticks,
            });
        };

        let dt_from_valid = (timestamp_us - prev_valid) as f64;
        let step_dt = match prev_raw_opt {
            Some(prev_raw) => (timestamp_us - prev_raw) as f64,
            None => dt_from_valid,
        };
        let effective_dt =
            if self.consecutive_outliers > 0 && self.classify_outlier(dt_from_valid).is_some() {
                step_dt
            } else {
                dt_from_valid
            };

        if let Some(reason) = self.classify_outlier(effective_dt) {
            self.record_outlier(reason, timestamp_us);
            self.pending_step_intervals.push(step_dt);
            if self.consecutive_outliers >= self.config.reacquire_outlier_threshold {
                let candidate_period = median_f64(&self.pending_step_intervals);
                let candidate_bpm = period_us_to_bpm(candidate_period);
                if candidate_bpm >= self.config.min_bpm && candidate_bpm <= self.config.max_bpm {
                    self.filtered_period_us = candidate_period;
                    self.predicted_next_us = Some((timestamp_us as f64) + self.filtered_period_us);
                    self.last_valid_pulse_us = Some(timestamp_us);
                    self.consecutive_outliers = 0;
                    self.pending_step_intervals.clear();
                    self.consecutive_valid_pulses = 1;
                    self.lock_state = SyncLockState::Acquiring;
                    self.push_alert(
                        timestamp_us,
                        AlertSeverity::Warning,
                        AlertKind::TempoStepReacquire,
                        format!(
                            "检测到持续速度跳变，已重设锁相基准至 {:.2} BPM 并重新锁定",
                            candidate_bpm
                        ),
                    );
                }
            }
            return Ok(ClockPulseOutcome {
                accepted: false,
                outlier_reason: Some(reason),
                filtered_bpm: self.filtered_bpm(),
                filtered_period_us: self.filtered_period_us,
                phase_error_us: self.last_phase_error_us,
                lock_state: self.lock_state,
                transport_state: self.transport_state,
                song_position_ticks: self.song_position_ticks,
            });
        }

        self.consecutive_outliers = 0;
        self.pending_step_intervals.clear();
        self.accepted_pulses += 1;
        self.consecutive_valid_pulses = self.consecutive_valid_pulses.saturating_add(1);

        let t_now = timestamp_us as f64;
        let predicted = match self.predicted_next_us {
            Some(ts) => ts,
            None => t_now,
        };
        let phase_error_us = t_now - predicted;

        let period_sec = self.filtered_period_us / 1_000_000.0;
        let omega = 2.0 * std::f64::consts::PI * self.config.loop_bandwidth_hz * period_sec;
        let b_gain = (2.0 * self.config.damping_ratio * omega).clamp(0.01, 0.9);
        let c_gain = (omega * omega).clamp(0.0001, 0.25);

        let min_period_us = bpm_to_period_us(self.config.max_bpm);
        let max_period_us = bpm_to_period_us(self.config.min_bpm);

        let updated_period =
            (self.filtered_period_us + c_gain * phase_error_us).clamp(min_period_us, max_period_us);
        self.filtered_period_us = updated_period;
        self.predicted_next_us = Some(predicted + b_gain * phase_error_us + updated_period);
        self.last_valid_pulse_us = Some(timestamp_us);
        self.last_phase_error_us = phase_error_us;
        self.record_phase_error(phase_error_us);

        if self.lock_state != SyncLockState::Locked
            && self.consecutive_valid_pulses >= self.config.lock_acquire_pulses
        {
            self.lock_state = SyncLockState::Locked;
            self.push_alert(
                timestamp_us,
                AlertSeverity::Info,
                AlertKind::LockAcquired,
                format!(
                    "锁相环已稳定锁定外部时钟，当前平滑速度 {:.2} BPM",
                    self.filtered_bpm()
                ),
            );
        }

        self.advance_transport_on_clock();

        Ok(ClockPulseOutcome {
            accepted: true,
            outlier_reason: None,
            filtered_bpm: self.filtered_bpm(),
            filtered_period_us: self.filtered_period_us,
            phase_error_us,
            lock_state: self.lock_state,
            transport_state: self.transport_state,
            song_position_ticks: self.song_position_ticks,
        })
    }

    pub fn advance_audio_block(
        &mut self,
        block_start_us: u64,
        block_end_us: u64,
    ) -> Result<AudioBlockSyncPlan, SyncError> {
        if block_end_us <= block_start_us {
            return Err(SyncError::InvalidAudioWindow(
                "音频块结束时间必须严格大于开始时间".to_string(),
            ));
        }
        if let Some(prev_end) = self.last_audio_clock_us
            && block_start_us < prev_end
        {
            return Err(SyncError::InvalidAudioWindow(
                "音频块起始时间不得早于上一块结束时间".to_string(),
            ));
        }
        self.last_audio_clock_us = Some(block_end_us);

        self.evaluate_flywheel_timeout(block_end_us);

        let start_tick = self.song_position_ticks;
        let block_duration_us = (block_end_us - block_start_us) as f64;
        let mut tempo_ratio = 1.0;
        let mut crossfade_active = false;
        let mut fade_out_recommended = false;

        if self.catch_up_crossfade_remaining_ms > 0.0 {
            crossfade_active = true;
            let block_ms = block_duration_us / 1_000.0;
            self.catch_up_crossfade_remaining_ms =
                (self.catch_up_crossfade_remaining_ms - block_ms).max(0.0);
            if self.catch_up_crossfade_remaining_ms == 0.0
                && self.catch_up_mode == CatchUpMode::CrossfadeJump
            {
                self.catch_up_mode = CatchUpMode::Aligned;
                self.push_alert(
                    block_end_us,
                    AlertSeverity::Info,
                    AlertKind::CatchUpCompleted,
                    "交叉淡化无跳音跳转已完成，播放头与目标位置对齐".to_string(),
                );
            }
        }

        if self.transport_state == TransportState::Running {
            let nominal_ticks = block_duration_us / self.filtered_period_us;
            if self.catch_up_mode == CatchUpMode::SmoothSlew {
                let extra_rate = self.catch_up_rate_ratio - 1.0;
                let max_correction = nominal_ticks * extra_rate;
                let applied_correction = if self.catch_up_remaining_ticks >= 0.0 {
                    max_correction.min(self.catch_up_remaining_ticks)
                } else {
                    max_correction.max(self.catch_up_remaining_ticks)
                };
                self.song_position_ticks += nominal_ticks + applied_correction;
                self.catch_up_remaining_ticks -= applied_correction;
                tempo_ratio = if nominal_ticks > 0.0 {
                    (nominal_ticks + applied_correction) / nominal_ticks
                } else {
                    1.0
                };
                if self.catch_up_remaining_ticks.abs() <= 0.001 {
                    self.catch_up_remaining_ticks = 0.0;
                    self.catch_up_mode = CatchUpMode::Aligned;
                    self.catch_up_rate_ratio = 1.0;
                    self.completed_catch_ups += 1;
                    self.push_alert(
                        block_end_us,
                        AlertSeverity::Info,
                        AlertKind::CatchUpCompleted,
                        "平滑变速追赶已完成，节拍相位完全对齐".to_string(),
                    );
                }
            } else {
                self.song_position_ticks += nominal_ticks;
            }

            if self.lock_state == SyncLockState::Lost {
                match self.config.lock_loss_policy {
                    LockLossPolicy::HoldFreewheel => {}
                    LockLossPolicy::GracefulFadeStop => {
                        fade_out_recommended = true;
                        self.transport_state = TransportState::Stopped;
                    }
                    LockLossPolicy::ImmediateStop => {
                        self.transport_state = TransportState::Stopped;
                    }
                }
            }
        }

        let end_tick = self.song_position_ticks;
        let effective_bpm = self.filtered_bpm() * tempo_ratio;

        Ok(AudioBlockSyncPlan {
            start_us: block_start_us,
            end_us: block_end_us,
            start_tick,
            end_tick,
            start_beat: start_tick / (PPQN_TICKS_PER_QUARTER as f64),
            end_beat: end_tick / (PPQN_TICKS_PER_QUARTER as f64),
            effective_bpm,
            tempo_ratio,
            lock_state: self.lock_state,
            transport_state: self.transport_state,
            catch_up_mode: self.catch_up_mode,
            crossfade_active,
            fade_out_recommended,
        })
    }

    pub fn diagnostics_snapshot(&self) -> SyncDiagnosticsSnapshot {
        let rms_jitter_us = self.compute_rms_jitter_us();
        let grade = classify_jitter_grade(rms_jitter_us);
        let jitter = JitterMetrics {
            rms_jitter_us,
            peak_jitter_us: self.peak_jitter_us,
            last_phase_error_us: self.last_phase_error_us,
            accepted_pulses: self.accepted_pulses,
            rejected_outliers: self.rejected_outliers,
            consecutive_outliers: self.consecutive_outliers,
            outlier_breakdown: self.outlier_breakdown.clone(),
            grade,
        };
        let catch_up = CatchUpState {
            mode: self.catch_up_mode,
            remaining_ticks: self.catch_up_remaining_ticks,
            active_rate_ratio: self.catch_up_rate_ratio,
            crossfade_ms: self.catch_up_crossfade_remaining_ms,
            target_tick: self.catch_up_target_tick,
            completed_catch_ups: self.completed_catch_ups,
        };
        let recent_alerts: Vec<SyncAlert> = self.alerts.values().cloned().collect();
        let summary = format!(
            "锁定状态：{:?}，传输状态：{:?}，平滑速度：{:.2} BPM，有效抖动：{:.1} 微秒，离群拦截：{} 次",
            self.lock_state,
            self.transport_state,
            self.filtered_bpm(),
            rms_jitter_us,
            self.rejected_outliers
        );
        SyncDiagnosticsSnapshot {
            lock_state: self.lock_state,
            transport_state: self.transport_state,
            filtered_bpm: self.filtered_bpm(),
            filtered_period_us: self.filtered_period_us,
            song_position_ticks: self.song_position_ticks,
            song_position_beats: self.song_position_beats(),
            flywheel_elapsed_us: self.flywheel_elapsed_us,
            jitter,
            catch_up,
            active_alert_kinds: self.active_alert_kinds.clone(),
            recent_alerts,
            summary,
        }
    }

    fn advance_transport_on_clock(&mut self) {
        match self.transport_state {
            TransportState::ArmedStart | TransportState::ArmedContinue => {
                self.transport_state = TransportState::Running;
            }
            TransportState::Running | TransportState::Stopped => {}
        }
    }

    fn evaluate_flywheel_timeout(&mut self, now_us: u64) {
        let Some(last_pulse_us) = self.last_valid_pulse_us else {
            return;
        };
        if now_us <= last_pulse_us {
            return;
        }
        let silent_us = now_us - last_pulse_us;
        let enter_threshold_us =
            (self.filtered_period_us * self.config.flywheel_enter_multiplier) as u64;
        if silent_us < enter_threshold_us {
            return;
        }

        if self.lock_state == SyncLockState::Locked || self.lock_state == SyncLockState::Acquiring {
            self.lock_state = SyncLockState::Flywheel;
            self.flywheel_started_us = Some(last_pulse_us.saturating_add(enter_threshold_us));
            self.flywheel_elapsed_us = silent_us.saturating_sub(enter_threshold_us);
            self.push_alert(
                now_us,
                AlertSeverity::Warning,
                AlertKind::FlywheelEntered,
                format!(
                    "外部时钟静默超过 {} 微秒，已切入惯性飞轮以 {:.2} BPM 维持节拍",
                    silent_us,
                    self.filtered_bpm()
                ),
            );
        } else if self.lock_state == SyncLockState::Flywheel {
            let started = match self.flywheel_started_us {
                Some(ts) => ts,
                None => last_pulse_us,
            };
            self.flywheel_elapsed_us = now_us.saturating_sub(started);
            if self.flywheel_elapsed_us >= self.config.flywheel_max_duration_us {
                self.lock_state = SyncLockState::Lost;
                self.push_alert(
                    now_us,
                    AlertSeverity::Critical,
                    AlertKind::SyncLost,
                    format!(
                        "惯性飞轮维持已达上限 {} 微秒仍未恢复脉冲，判定外部同步失锁",
                        self.config.flywheel_max_duration_us
                    ),
                );
            }
        }
    }

    fn classify_outlier(&self, dt_us: f64) -> Option<OutlierReason> {
        if dt_us <= 0.0 {
            return Some(OutlierReason::UsbBurstTooClose);
        }
        let min_period_us = bpm_to_period_us(self.config.max_bpm);
        let max_period_us = bpm_to_period_us(self.config.min_bpm);
        if dt_us < self.filtered_period_us * self.config.outlier_min_ratio {
            return Some(OutlierReason::UsbBurstTooClose);
        }
        if dt_us > self.filtered_period_us * self.config.outlier_max_ratio {
            return Some(OutlierReason::DelayedSpike);
        }
        if dt_us < min_period_us || dt_us > max_period_us {
            return Some(OutlierReason::TempoOutOfBounds);
        }
        if self.lock_state == SyncLockState::Locked && self.phase_error_window.len() >= 8 {
            let rms = self.compute_rms_jitter_us().max(350.0);
            let deviation = (dt_us - self.filtered_period_us).abs();
            if deviation > rms * self.config.outlier_sigma_limit {
                return Some(if dt_us < self.filtered_period_us {
                    OutlierReason::UsbBurstTooClose
                } else {
                    OutlierReason::DelayedSpike
                });
            }
        }
        None
    }

    fn record_outlier(&mut self, reason: OutlierReason, timestamp_us: u64) {
        self.rejected_outliers += 1;
        self.consecutive_outliers = self.consecutive_outliers.saturating_add(1);
        let counter = self.outlier_breakdown.entry(reason).or_insert(0);
        *counter += 1;
        let reason_label = match reason {
            OutlierReason::NonMonotonicTimestamp => "时间戳倒退",
            OutlierReason::UsbBurstTooClose => "USB 突发粘连脉冲间隔过短",
            OutlierReason::DelayedSpike => "延迟尖峰脉冲间隔过长",
            OutlierReason::TempoOutOfBounds => "推导速度超出允许范围",
        };
        self.push_alert(
            timestamp_us,
            AlertSeverity::Warning,
            AlertKind::OutlierRejected,
            format!("已滤除离群时钟脉冲（原因：{}）", reason_label),
        );
    }

    fn record_phase_error(&mut self, phase_error_us: f64) {
        let abs_err = phase_error_us.abs();
        if abs_err > self.peak_jitter_us {
            self.peak_jitter_us = abs_err;
        }
        self.phase_error_window.push(phase_error_us);
        if self.phase_error_window.len() > self.config.jitter_window_size {
            self.phase_error_window.remove(0);
        }
    }

    fn compute_rms_jitter_us(&self) -> f64 {
        if self.phase_error_window.is_empty() {
            return 0.0;
        }
        let sum_sq: f64 = self.phase_error_window.iter().map(|v| v * v).sum();
        (sum_sq / (self.phase_error_window.len() as f64)).sqrt()
    }

    fn clear_catch_up(&mut self) {
        self.catch_up_mode = CatchUpMode::Aligned;
        self.catch_up_remaining_ticks = 0.0;
        self.catch_up_rate_ratio = 1.0;
        self.catch_up_crossfade_remaining_ms = 0.0;
    }

    fn push_alert(
        &mut self,
        timestamp_us: u64,
        severity: AlertSeverity,
        kind: AlertKind,
        message: String,
    ) {
        self.alert_sequence += 1;
        let seq = self.alert_sequence;
        self.alerts.insert(
            seq,
            SyncAlert {
                sequence: seq,
                timestamp_us,
                severity,
                kind,
                message,
            },
        );
        self.active_alert_kinds.insert(kind);
        while self.alerts.len() > self.config.max_alert_history {
            if let Some(&oldest_key) = self.alerts.keys().next() {
                self.alerts.remove(&oldest_key);
            } else {
                break;
            }
        }
    }
}

pub fn bpm_to_period_us(bpm: f64) -> f64 {
    MICROSECONDS_PER_MINUTE / ((PPQN_TICKS_PER_QUARTER as f64) * bpm)
}

pub fn period_us_to_bpm(period_us: f64) -> f64 {
    MICROSECONDS_PER_MINUTE / ((PPQN_TICKS_PER_QUARTER as f64) * period_us)
}

fn classify_jitter_grade(rms_jitter_us: f64) -> JitterGrade {
    if rms_jitter_us <= 500.0 {
        JitterGrade::StudioTight
    } else if rms_jitter_us <= 1_500.0 {
        JitterGrade::Acceptable
    } else if rms_jitter_us <= 3_500.0 {
        JitterGrade::Elevated
    } else {
        JitterGrade::Severe
    }
}

fn median_f64(values: &[f64]) -> f64 {
    if values.is_empty() {
        return bpm_to_period_us(120.0);
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let mid = sorted.len() / 2;
    if sorted.len() % 2 == 1 {
        sorted[mid]
    } else {
        (sorted[mid - 1] + sorted[mid]) * 0.5
    }
}

#[cfg(test)]
mod tests;
