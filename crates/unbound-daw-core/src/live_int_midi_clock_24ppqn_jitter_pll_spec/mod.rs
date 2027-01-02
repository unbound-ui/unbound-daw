use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIDI_CLOCK: u8 = 0xF8;
const MIDI_START: u8 = 0xFA;
const MIDI_CONTINUE: u8 = 0xFB;
const MIDI_STOP: u8 = 0xFC;
const MIDI_SPP: u8 = 0xF2;
const PPQN: u64 = 24;
const CLOCKS_PER_SIXTEENTH: u64 = 6;
const MICROS_PER_MINUTE: f64 = 60_000_000.0;
const DEFAULT_BPM: f64 = 120.0;
const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 300.0;
const LOCK_TOLERANCE_RATIO: f64 = 0.08;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MidiClockError {
    InvalidTimestamp { previous_us: u64, current_us: u64 },
    InvalidSppDataByte { byte: u8 },
    InvalidConfig { reason: &'static str },
    UnexpectedStatus { status: u8 },
}

impl fmt::Display for MidiClockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTimestamp {
                previous_us,
                current_us,
            } => write!(
                f,
                "时间戳倒退：上一时刻 {} 微秒，当前时刻 {} 微秒",
                previous_us, current_us
            ),
            Self::InvalidSppDataByte { byte } => {
                write!(f, "SPP 数据字节超出 7 位范围：0x{:02X}", byte)
            }
            Self::InvalidConfig { reason } => write!(f, "配置参数无效：{}", reason),
            Self::UnexpectedStatus { status } => {
                write!(f, "不支持的 MIDI 状态字节：0x{:02X}", status)
            }
        }
    }
}

impl std::error::Error for MidiClockError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TransportState {
    Stopped,
    Running,
    Paused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PllLockState {
    Unlocked,
    Acquiring,
    Locked,
    Hold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiInputEvent {
    Clock { timestamp_us: u64 },
    Start { timestamp_us: u64 },
    Continue { timestamp_us: u64 },
    Stop { timestamp_us: u64 },
    SongPositionPointer { lsb: u8, msb: u8, timestamp_us: u64 },
    RawStatus { status: u8, timestamp_us: u64 },
}

#[derive(Debug, Clone, PartialEq)]
pub struct PllConfig {
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub default_bpm: f64,
    pub kp: f64,
    pub ki: f64,
    pub unlock_timeout_us: u64,
    pub lock_confirm_ticks: u32,
    pub jump_ratio_high: f64,
    pub jump_ratio_low: f64,
    pub jump_confirm_ticks: u32,
}

impl Default for PllConfig {
    fn default() -> Self {
        Self {
            min_bpm: MIN_BPM,
            max_bpm: MAX_BPM,
            default_bpm: DEFAULT_BPM,
            kp: 0.12,
            ki: 0.02,
            unlock_timeout_us: 500_000,
            lock_confirm_ticks: 6,
            jump_ratio_high: 1.75,
            jump_ratio_low: 0.58,
            jump_confirm_ticks: 4,
        }
    }
}

impl PllConfig {
    pub fn validate(&self) -> Result<(), MidiClockError> {
        if !self.min_bpm.is_finite() || self.min_bpm <= 0.0 {
            return Err(MidiClockError::InvalidConfig {
                reason: "最小 BPM 必须为正有限数",
            });
        }
        if !self.max_bpm.is_finite() || self.max_bpm <= self.min_bpm {
            return Err(MidiClockError::InvalidConfig {
                reason: "最大 BPM 必须大于最小 BPM",
            });
        }
        if !self.default_bpm.is_finite()
            || self.default_bpm < self.min_bpm
            || self.default_bpm > self.max_bpm
        {
            return Err(MidiClockError::InvalidConfig {
                reason: "默认 BPM 必须位于最小与最大 BPM 之间",
            });
        }
        if !self.kp.is_finite() || self.kp <= 0.0 || self.kp >= 1.0 {
            return Err(MidiClockError::InvalidConfig {
                reason: "比例增益 kp 必须位于 (0, 1) 区间",
            });
        }
        if !self.ki.is_finite() || self.ki <= 0.0 || self.ki >= 1.0 {
            return Err(MidiClockError::InvalidConfig {
                reason: "积分增益 ki 必须位于 (0, 1) 区间",
            });
        }
        if self.unlock_timeout_us == 0 {
            return Err(MidiClockError::InvalidConfig {
                reason: "失锁超时时间必须大于 0",
            });
        }
        if self.lock_confirm_ticks == 0 {
            return Err(MidiClockError::InvalidConfig {
                reason: "锁定确认节拍数必须大于 0",
            });
        }
        if !self.jump_ratio_high.is_finite() || self.jump_ratio_high <= 1.0 {
            return Err(MidiClockError::InvalidConfig {
                reason: "半速跳变保护上限阈值必须大于 1.0",
            });
        }
        if !self.jump_ratio_low.is_finite()
            || self.jump_ratio_low <= 0.0
            || self.jump_ratio_low >= 1.0
        {
            return Err(MidiClockError::InvalidConfig {
                reason: "倍速跳变保护下限阈值必须位于 (0, 1) 区间",
            });
        }
        if self.jump_confirm_ticks == 0 {
            return Err(MidiClockError::InvalidConfig {
                reason: "跳变确认连续节拍数必须大于 0",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PllOutput {
    pub transport: TransportState,
    pub lock_state: PllLockState,
    pub smoothed_bpm: f64,
    pub phase_error_us: f64,
    pub predicted_period_us: f64,
    pub clock_ticks: u64,
    pub spp_sixteenths: u16,
    pub beat_position: f64,
    pub rejected_jumps: u64,
    pub timeout_holds: u64,
    pub last_timestamp_us: Option<u64>,
    pub status_counters: BTreeMap<u8, u64>,
}

#[derive(Debug, Clone)]
pub struct MidiClockJitterPll {
    config: PllConfig,
    transport: TransportState,
    lock_state: PllLockState,
    base_period_us: f64,
    estimated_period_us: f64,
    phase_error_us: f64,
    clock_ticks: u64,
    spp_sixteenths: u16,
    rejected_jumps: u64,
    timeout_holds: u64,
    last_clock_us: Option<u64>,
    last_event_us: Option<u64>,
    consecutive_in_lock_ticks: u32,
    pending_jump_direction: i8,
    pending_jump_ticks: u32,
    pending_jump_sum_us: f64,
    status_counters: BTreeMap<u8, u64>,
    seen_statuses: BTreeSet<u8>,
}

impl MidiClockJitterPll {
    pub fn new(config: PllConfig) -> Result<Self, MidiClockError> {
        config.validate()?;
        let init_period = Self::bpm_to_tick_period_us(config.default_bpm);
        Ok(Self {
            config,
            transport: TransportState::Stopped,
            lock_state: PllLockState::Unlocked,
            base_period_us: init_period,
            estimated_period_us: init_period,
            phase_error_us: 0.0,
            clock_ticks: 0,
            spp_sixteenths: 0,
            rejected_jumps: 0,
            timeout_holds: 0,
            last_clock_us: None,
            last_event_us: None,
            consecutive_in_lock_ticks: 0,
            pending_jump_direction: 0,
            pending_jump_ticks: 0,
            pending_jump_sum_us: 0.0,
            status_counters: BTreeMap::new(),
            seen_statuses: BTreeSet::new(),
        })
    }

    pub fn with_default_config() -> Self {
        let config = PllConfig::default();
        let init_period = Self::bpm_to_tick_period_us(config.default_bpm);
        Self {
            config,
            transport: TransportState::Stopped,
            lock_state: PllLockState::Unlocked,
            base_period_us: init_period,
            estimated_period_us: init_period,
            phase_error_us: 0.0,
            clock_ticks: 0,
            spp_sixteenths: 0,
            rejected_jumps: 0,
            timeout_holds: 0,
            last_clock_us: None,
            last_event_us: None,
            consecutive_in_lock_ticks: 0,
            pending_jump_direction: 0,
            pending_jump_ticks: 0,
            pending_jump_sum_us: 0.0,
            status_counters: BTreeMap::new(),
            seen_statuses: BTreeSet::new(),
        }
    }

    pub fn config(&self) -> &PllConfig {
        &self.config
    }

    pub fn seen_status_bytes(&self) -> &BTreeSet<u8> {
        &self.seen_statuses
    }

    pub fn decode_spp_sixteenths(lsb: u8, msb: u8) -> Result<u16, MidiClockError> {
        if lsb > 0x7F {
            return Err(MidiClockError::InvalidSppDataByte { byte: lsb });
        }
        if msb > 0x7F {
            return Err(MidiClockError::InvalidSppDataByte { byte: msb });
        }
        Ok(u16::from(lsb) | (u16::from(msb) << 7))
    }

    pub fn bpm_to_tick_period_us(bpm: f64) -> f64 {
        MICROS_PER_MINUTE / (bpm * PPQN as f64)
    }

    pub fn tick_period_us_to_bpm(period_us: f64) -> f64 {
        MICROS_PER_MINUTE / (period_us * PPQN as f64)
    }

    fn min_period_us(&self) -> f64 {
        Self::bpm_to_tick_period_us(self.config.max_bpm)
    }

    fn max_period_us(&self) -> f64 {
        Self::bpm_to_tick_period_us(self.config.min_bpm)
    }

    fn record_status(&mut self, status: u8) {
        self.seen_statuses.insert(status);
        let entry = self.status_counters.entry(status).or_insert(0);
        *entry = entry.saturating_add(1);
    }

    fn validate_timestamp(&self, timestamp_us: u64) -> Result<(), MidiClockError> {
        if let Some(previous_us) = self.last_event_us
            && timestamp_us < previous_us
        {
            return Err(MidiClockError::InvalidTimestamp {
                previous_us,
                current_us: timestamp_us,
            });
        }
        Ok(())
    }

    fn clear_pending_jump(&mut self) {
        self.pending_jump_direction = 0;
        self.pending_jump_ticks = 0;
        self.pending_jump_sum_us = 0.0;
    }

    fn handle_clock_tick(&mut self, timestamp_us: u64) {
        self.record_status(MIDI_CLOCK);
        if let Some(previous_clock_us) = self.last_clock_us {
            let delta_us = timestamp_us.saturating_sub(previous_clock_us);
            if delta_us > self.config.unlock_timeout_us {
                self.lock_state = PllLockState::Hold;
                self.timeout_holds = self.timeout_holds.saturating_add(1);
                self.consecutive_in_lock_ticks = 0;
                self.clear_pending_jump();
                self.last_clock_us = Some(timestamp_us);
                self.last_event_us = Some(timestamp_us);
                if self.transport == TransportState::Running {
                    self.clock_ticks = self.clock_ticks.saturating_add(1);
                    self.spp_sixteenths = (self.clock_ticks / CLOCKS_PER_SIXTEENTH) as u16;
                }
                return;
            }
            if delta_us > 0 {
                let dt = delta_us as f64;
                let ratio = dt / self.base_period_us;
                let jump_direction = if ratio <= self.config.jump_ratio_low {
                    1
                } else if ratio >= self.config.jump_ratio_high {
                    -1
                } else {
                    0
                };
                if jump_direction != 0 && self.lock_state != PllLockState::Unlocked {
                    if self.pending_jump_direction == jump_direction {
                        self.pending_jump_ticks = self.pending_jump_ticks.saturating_add(1);
                        self.pending_jump_sum_us += dt;
                    } else {
                        self.pending_jump_direction = jump_direction;
                        self.pending_jump_ticks = 1;
                        self.pending_jump_sum_us = dt;
                    }
                    if self.pending_jump_ticks < self.config.jump_confirm_ticks {
                        self.rejected_jumps = self.rejected_jumps.saturating_add(1);
                        self.phase_error_us = dt - self.base_period_us;
                    } else {
                        let mean_period = self.pending_jump_sum_us / self.pending_jump_ticks as f64;
                        let clamped = mean_period.clamp(self.min_period_us(), self.max_period_us());
                        self.base_period_us = clamped;
                        self.estimated_period_us = clamped;
                        self.phase_error_us = 0.0;
                        self.consecutive_in_lock_ticks = 1;
                        self.lock_state = PllLockState::Acquiring;
                        self.clear_pending_jump();
                    }
                } else {
                    self.clear_pending_jump();
                    let min_p = self.min_period_us();
                    let max_p = self.max_period_us();
                    let error_us = dt - self.base_period_us;
                    self.phase_error_us = error_us;
                    self.base_period_us =
                        (self.base_period_us + self.config.ki * error_us).clamp(min_p, max_p);
                    self.estimated_period_us =
                        (self.base_period_us + self.config.kp * error_us).clamp(min_p, max_p);
                    if error_us.abs() <= self.base_period_us * LOCK_TOLERANCE_RATIO {
                        self.consecutive_in_lock_ticks =
                            self.consecutive_in_lock_ticks.saturating_add(1);
                        if self.consecutive_in_lock_ticks >= self.config.lock_confirm_ticks {
                            self.lock_state = PllLockState::Locked;
                        } else {
                            self.lock_state = PllLockState::Acquiring;
                        }
                    } else {
                        self.consecutive_in_lock_ticks = 0;
                        self.lock_state = PllLockState::Acquiring;
                    }
                }
            }
        } else {
            self.lock_state = PllLockState::Acquiring;
        }
        self.last_clock_us = Some(timestamp_us);
        self.last_event_us = Some(timestamp_us);
        if self.transport == TransportState::Running {
            self.clock_ticks = self.clock_ticks.saturating_add(1);
            self.spp_sixteenths = (self.clock_ticks / CLOCKS_PER_SIXTEENTH) as u16;
        }
    }

    pub fn process_event(&mut self, event: MidiInputEvent) -> Result<PllOutput, MidiClockError> {
        match event {
            MidiInputEvent::Clock { timestamp_us } => {
                self.validate_timestamp(timestamp_us)?;
                self.handle_clock_tick(timestamp_us);
            }
            MidiInputEvent::Start { timestamp_us } => {
                self.validate_timestamp(timestamp_us)?;
                self.record_status(MIDI_START);
                self.transport = TransportState::Running;
                self.clock_ticks = 0;
                self.spp_sixteenths = 0;
                self.last_event_us = Some(timestamp_us);
            }
            MidiInputEvent::Continue { timestamp_us } => {
                self.validate_timestamp(timestamp_us)?;
                self.record_status(MIDI_CONTINUE);
                self.transport = TransportState::Running;
                self.last_event_us = Some(timestamp_us);
            }
            MidiInputEvent::Stop { timestamp_us } => {
                self.validate_timestamp(timestamp_us)?;
                self.record_status(MIDI_STOP);
                self.transport = TransportState::Stopped;
                if matches!(
                    self.lock_state,
                    PllLockState::Locked | PllLockState::Acquiring
                ) {
                    self.lock_state = PllLockState::Hold;
                }
                self.consecutive_in_lock_ticks = 0;
                self.clear_pending_jump();
                self.last_event_us = Some(timestamp_us);
            }
            MidiInputEvent::SongPositionPointer {
                lsb,
                msb,
                timestamp_us,
            } => {
                self.validate_timestamp(timestamp_us)?;
                let sixteenths = Self::decode_spp_sixteenths(lsb, msb)?;
                self.record_status(MIDI_SPP);
                self.spp_sixteenths = sixteenths;
                self.clock_ticks = u64::from(sixteenths) * CLOCKS_PER_SIXTEENTH;
                if self.transport == TransportState::Running {
                    self.transport = TransportState::Paused;
                }
                self.last_event_us = Some(timestamp_us);
            }
            MidiInputEvent::RawStatus {
                status,
                timestamp_us,
            } => {
                self.validate_timestamp(timestamp_us)?;
                return Err(MidiClockError::UnexpectedStatus { status });
            }
        }
        Ok(self.snapshot())
    }

    pub fn process_raw_bytes(
        &mut self,
        status: u8,
        data1: Option<u8>,
        data2: Option<u8>,
        timestamp_us: u64,
    ) -> Result<PllOutput, MidiClockError> {
        let event = match status {
            MIDI_CLOCK => MidiInputEvent::Clock { timestamp_us },
            MIDI_START => MidiInputEvent::Start { timestamp_us },
            MIDI_CONTINUE => MidiInputEvent::Continue { timestamp_us },
            MIDI_STOP => MidiInputEvent::Stop { timestamp_us },
            MIDI_SPP => match (data1, data2) {
                (Some(lsb), Some(msb)) => MidiInputEvent::SongPositionPointer {
                    lsb,
                    msb,
                    timestamp_us,
                },
                _ => {
                    return Err(MidiClockError::UnexpectedStatus { status });
                }
            },
            other => {
                return Err(MidiClockError::UnexpectedStatus { status: other });
            }
        };
        self.process_event(event)
    }

    pub fn poll_timeout(&mut self, now_us: u64) -> Result<PllOutput, MidiClockError> {
        self.validate_timestamp(now_us)?;
        if let Some(last_clock_us) = self.last_clock_us {
            let elapsed_us = now_us.saturating_sub(last_clock_us);
            if elapsed_us > self.config.unlock_timeout_us
                && matches!(
                    self.lock_state,
                    PllLockState::Locked | PllLockState::Acquiring
                )
            {
                self.lock_state = PllLockState::Hold;
                self.timeout_holds = self.timeout_holds.saturating_add(1);
                self.consecutive_in_lock_ticks = 0;
                self.clear_pending_jump();
            }
        }
        self.last_event_us = Some(now_us);
        Ok(self.snapshot())
    }

    pub fn snapshot(&self) -> PllOutput {
        PllOutput {
            transport: self.transport,
            lock_state: self.lock_state,
            smoothed_bpm: Self::tick_period_us_to_bpm(self.estimated_period_us),
            phase_error_us: self.phase_error_us,
            predicted_period_us: self.estimated_period_us,
            clock_ticks: self.clock_ticks,
            spp_sixteenths: self.spp_sixteenths,
            beat_position: self.clock_ticks as f64 / PPQN as f64,
            rejected_jumps: self.rejected_jumps,
            timeout_holds: self.timeout_holds,
            last_timestamp_us: self.last_event_us,
            status_counters: self.status_counters.clone(),
        }
    }

    pub fn reset(&mut self) {
        let init_period = Self::bpm_to_tick_period_us(self.config.default_bpm);
        self.transport = TransportState::Stopped;
        self.lock_state = PllLockState::Unlocked;
        self.base_period_us = init_period;
        self.estimated_period_us = init_period;
        self.phase_error_us = 0.0;
        self.clock_ticks = 0;
        self.spp_sixteenths = 0;
        self.rejected_jumps = 0;
        self.timeout_holds = 0;
        self.last_clock_us = None;
        self.last_event_us = None;
        self.consecutive_in_lock_ticks = 0;
        self.clear_pending_jump();
        self.status_counters.clear();
        self.seen_statuses.clear();
    }
}

#[cfg(test)]
mod tests;
