use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIDI_STATUS_SPP: u8 = 0xF2;
const MIDI_STATUS_CLOCK: u8 = 0xF8;
const MIDI_STATUS_START: u8 = 0xFA;
const MIDI_STATUS_CONTINUE: u8 = 0xFB;
const MIDI_STATUS_STOP: u8 = 0xFC;
const MIDI_STATUS_ACTIVE_SENSING: u8 = 0xFE;
const SPP_MAX_VALUE: u16 = 0x3FFF;
const NS_PER_MINUTE: f64 = 60_000_000_000.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MidiClockError {
    InvalidSampleRate,
    InvalidBpmRange,
    InvalidSppDataByte {
        byte: u8,
    },
    InvalidStatusByte {
        byte: u8,
    },
    InvalidMessageLength {
        status: u8,
        expected: usize,
        actual: usize,
    },
    InvalidFilterAlpha,
    InvalidJitterThreshold,
    InvalidLockThreshold,
    InvalidTimeoutWindow,
    InvalidPulsesPerQuarter,
    InvalidClocksPerMidiBeat,
    InvalidClockTolerance,
    NonMonotonicTimestamp {
        previous_ns: u64,
        current_ns: u64,
    },
    SppOverflow,
    PortNameEmpty,
    PortNotRegistered {
        port_id: String,
    },
    PortDisabled {
        port_id: String,
    },
}

impl fmt::Display for MidiClockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => write!(f, "采样率必须大于 0 Hz"),
            Self::InvalidBpmRange => {
                write!(f, "BPM 范围无效，要求 min_bpm > 0 且 min_bpm <= max_bpm")
            }
            Self::InvalidSppDataByte { byte } => {
                write!(f, "SPP 数据字节无效 (0x{byte:02X})，最高位必须为 0")
            }
            Self::InvalidStatusByte { byte } => {
                write!(f, "不支持的 MIDI 时钟状态字节 (0x{byte:02X})")
            }
            Self::InvalidMessageLength {
                status,
                expected,
                actual,
            } => write!(
                f,
                "MIDI 消息 (0x{status:02X}) 长度无效，期望 {expected} 字节，实际 {actual} 字节"
            ),
            Self::InvalidFilterAlpha => write!(f, "EMA 滤波系数必须在 (0.0, 1.0] 范围内"),
            Self::InvalidJitterThreshold => write!(f, "最大允许抖动阈值必须大于 0 纳秒"),
            Self::InvalidLockThreshold => write!(f, "时钟锁定确认脉冲数与失锁异常上限必须大于 0"),
            Self::InvalidTimeoutWindow => write!(f, "时钟与主动感知超时窗口必须大于 0 纳秒"),
            Self::InvalidPulsesPerQuarter => write!(f, "每四分音符脉冲数必须大于 0"),
            Self::InvalidClocksPerMidiBeat => write!(f, "每个 MIDI 拍对应脉冲数必须大于 0"),
            Self::InvalidClockTolerance => write!(f, "异常脉冲剔除比例必须在 (0.0, 1.0) 范围内"),
            Self::NonMonotonicTimestamp {
                previous_ns,
                current_ns,
            } => write!(
                f,
                "事件时间戳非单调递增，前值 {previous_ns} ns，当前 {current_ns} ns"
            ),
            Self::SppOverflow => write!(f, "SPP 脉冲偏移或数值超出 14 位范围"),
            Self::PortNameEmpty => write!(f, "MIDI 端口名称不能为空"),
            Self::PortNotRegistered { port_id } => write!(f, "MIDI 端口未注册: {port_id}"),
            Self::PortDisabled { port_id } => write!(f, "MIDI 端口已被禁用: {port_id}"),
        }
    }
}

impl std::error::Error for MidiClockError {}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockSpecConfig {
    pub sample_rate_hz: u32,
    pub pulses_per_quarter: u32,
    pub clocks_per_midi_beat: u32,
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub ema_alpha: f64,
    pub jitter_reject_ratio: f64,
    pub start_stop_debounce_ns: u64,
    pub spp_debounce_ns: u64,
    pub lock_confirm_pulses: u32,
    pub unlock_outlier_limit: u32,
    pub clock_timeout_ns: u64,
    pub active_sensing_timeout_ns: u64,
    pub max_period_jitter_ns: u64,
}

impl Default for ClockSpecConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            pulses_per_quarter: 24,
            clocks_per_midi_beat: 6,
            min_bpm: 20.0,
            max_bpm: 300.0,
            ema_alpha: 0.2,
            jitter_reject_ratio: 0.35,
            start_stop_debounce_ns: 5_000_000,
            spp_debounce_ns: 2_000_000,
            lock_confirm_pulses: 6,
            unlock_outlier_limit: 4,
            clock_timeout_ns: 500_000_000,
            active_sensing_timeout_ns: 350_000_000,
            max_period_jitter_ns: 8_000_000,
        }
    }
}

impl ClockSpecConfig {
    pub fn validate(&self) -> Result<(), MidiClockError> {
        if self.sample_rate_hz == 0 {
            return Err(MidiClockError::InvalidSampleRate);
        }
        if self.pulses_per_quarter == 0 {
            return Err(MidiClockError::InvalidPulsesPerQuarter);
        }
        if self.clocks_per_midi_beat == 0 {
            return Err(MidiClockError::InvalidClocksPerMidiBeat);
        }
        if !self.min_bpm.is_finite()
            || !self.max_bpm.is_finite()
            || self.min_bpm <= 0.0
            || self.min_bpm > self.max_bpm
        {
            return Err(MidiClockError::InvalidBpmRange);
        }
        if !self.ema_alpha.is_finite() || self.ema_alpha <= 0.0 || self.ema_alpha > 1.0 {
            return Err(MidiClockError::InvalidFilterAlpha);
        }
        if !self.jitter_reject_ratio.is_finite()
            || self.jitter_reject_ratio <= 0.0
            || self.jitter_reject_ratio >= 1.0
        {
            return Err(MidiClockError::InvalidClockTolerance);
        }
        if self.lock_confirm_pulses == 0 || self.unlock_outlier_limit == 0 {
            return Err(MidiClockError::InvalidLockThreshold);
        }
        if self.clock_timeout_ns == 0 || self.active_sensing_timeout_ns == 0 {
            return Err(MidiClockError::InvalidTimeoutWindow);
        }
        if self.max_period_jitter_ns == 0 {
            return Err(MidiClockError::InvalidJitterThreshold);
        }
        Ok(())
    }

    pub fn min_pulse_period_ns(&self) -> f64 {
        NS_PER_MINUTE / (self.max_bpm * f64::from(self.pulses_per_quarter))
    }

    pub fn max_pulse_period_ns(&self) -> f64 {
        NS_PER_MINUTE / (self.min_bpm * f64::from(self.pulses_per_quarter))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SongPositionPointer {
    pub midi_beats: u16,
}

impl SongPositionPointer {
    pub fn from_bytes(lsb: u8, msb: u8) -> Result<Self, MidiClockError> {
        if lsb & 0x80 != 0 {
            return Err(MidiClockError::InvalidSppDataByte { byte: lsb });
        }
        if msb & 0x80 != 0 {
            return Err(MidiClockError::InvalidSppDataByte { byte: msb });
        }
        let value = u16::from(lsb) | (u16::from(msb) << 7);
        Ok(Self { midi_beats: value })
    }

    pub fn from_midi_beats(midi_beats: u16) -> Result<Self, MidiClockError> {
        if midi_beats > SPP_MAX_VALUE {
            return Err(MidiClockError::SppOverflow);
        }
        Ok(Self { midi_beats })
    }

    pub fn to_bytes(self) -> (u8, u8) {
        let lsb = (self.midi_beats & 0x7F) as u8;
        let msb = ((self.midi_beats >> 7) & 0x7F) as u8;
        (lsb, msb)
    }

    pub fn to_pulses(self, clocks_per_midi_beat: u32) -> Result<u64, MidiClockError> {
        if clocks_per_midi_beat == 0 {
            return Err(MidiClockError::InvalidClocksPerMidiBeat);
        }
        u64::from(self.midi_beats)
            .checked_mul(u64::from(clocks_per_midi_beat))
            .ok_or(MidiClockError::SppOverflow)
    }

    pub fn from_pulses(pulses: u64, clocks_per_midi_beat: u32) -> Result<Self, MidiClockError> {
        if clocks_per_midi_beat == 0 {
            return Err(MidiClockError::InvalidClocksPerMidiBeat);
        }
        let beats = pulses / u64::from(clocks_per_midi_beat);
        if beats > u64::from(SPP_MAX_VALUE) {
            return Err(MidiClockError::SppOverflow);
        }
        Ok(Self {
            midi_beats: beats as u16,
        })
    }

    pub fn to_quarter_notes(self) -> f64 {
        f64::from(self.midi_beats) / 4.0
    }

    pub fn to_bar_beat_sixteenth(self, beats_per_bar: u8) -> (u32, u8, u8) {
        let safe_bpb = u32::from(beats_per_bar.max(1));
        let total_sixteenths = u32::from(self.midi_beats);
        let total_beats = total_sixteenths / 4;
        let sixteenth = (total_sixteenths % 4) as u8 + 1;
        let bar = (total_beats / safe_bpb) + 1;
        let beat = (total_beats % safe_bpb) as u8 + 1;
        (bar, beat, sixteenth)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiClockMessage {
    TimingClock,
    Start,
    Continue,
    Stop,
    SongPosition(SongPositionPointer),
    ActiveSensing,
}

impl MidiClockMessage {
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, MidiClockError> {
        let first = match bytes.first() {
            Some(b) => *b,
            None => {
                return Err(MidiClockError::InvalidMessageLength {
                    status: 0,
                    expected: 1,
                    actual: 0,
                });
            }
        };

        match first {
            MIDI_STATUS_CLOCK => {
                if bytes.len() != 1 {
                    return Err(MidiClockError::InvalidMessageLength {
                        status: first,
                        expected: 1,
                        actual: bytes.len(),
                    });
                }
                Ok(Self::TimingClock)
            }
            MIDI_STATUS_START => {
                if bytes.len() != 1 {
                    return Err(MidiClockError::InvalidMessageLength {
                        status: first,
                        expected: 1,
                        actual: bytes.len(),
                    });
                }
                Ok(Self::Start)
            }
            MIDI_STATUS_CONTINUE => {
                if bytes.len() != 1 {
                    return Err(MidiClockError::InvalidMessageLength {
                        status: first,
                        expected: 1,
                        actual: bytes.len(),
                    });
                }
                Ok(Self::Continue)
            }
            MIDI_STATUS_STOP => {
                if bytes.len() != 1 {
                    return Err(MidiClockError::InvalidMessageLength {
                        status: first,
                        expected: 1,
                        actual: bytes.len(),
                    });
                }
                Ok(Self::Stop)
            }
            MIDI_STATUS_ACTIVE_SENSING => {
                if bytes.len() != 1 {
                    return Err(MidiClockError::InvalidMessageLength {
                        status: first,
                        expected: 1,
                        actual: bytes.len(),
                    });
                }
                Ok(Self::ActiveSensing)
            }
            MIDI_STATUS_SPP => {
                if bytes.len() != 3 {
                    return Err(MidiClockError::InvalidMessageLength {
                        status: first,
                        expected: 3,
                        actual: bytes.len(),
                    });
                }
                let spp = SongPositionPointer::from_bytes(bytes[1], bytes[2])?;
                Ok(Self::SongPosition(spp))
            }
            other => Err(MidiClockError::InvalidStatusByte { byte: other }),
        }
    }

    pub fn status_byte(self) -> u8 {
        match self {
            Self::TimingClock => MIDI_STATUS_CLOCK,
            Self::Start => MIDI_STATUS_START,
            Self::Continue => MIDI_STATUS_CONTINUE,
            Self::Stop => MIDI_STATUS_STOP,
            Self::SongPosition(_) => MIDI_STATUS_SPP,
            Self::ActiveSensing => MIDI_STATUS_ACTIVE_SENSING,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportState {
    Stopped,
    ArmedStart,
    Playing,
    Paused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockLockState {
    Unlocked,
    Acquiring,
    Locked,
    Lost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterOutcome {
    Accepted,
    Debounced,
    OutlierRejected,
    IgnoredDuplicate,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockEventRecord {
    pub timestamp_ns: u64,
    pub port_id: String,
    pub message: MidiClockMessage,
    pub outcome: FilterOutcome,
    pub filtered_bpm: Option<f64>,
    pub raw_jitter_ns: i64,
    pub transport_state: TransportState,
    pub lock_state: ClockLockState,
    pub pulse_index: u64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PortClockMetrics {
    pub received_clocks: u64,
    pub accepted_clocks: u64,
    pub rejected_outliers: u64,
    pub debounced_transport_events: u64,
    pub debounced_spp_events: u64,
    pub accepted_starts: u64,
    pub accepted_continues: u64,
    pub accepted_stops: u64,
    pub accepted_spp_updates: u64,
    pub active_sensing_count: u64,
    pub timeout_count: u64,
    pub max_abs_jitter_ns: u64,
    pub last_period_ns: Option<u64>,
    pub ema_period_ns: Option<f64>,
}

#[derive(Debug, Clone)]
struct PortClockState {
    enabled: bool,
    transport_state: TransportState,
    lock_state: ClockLockState,
    pulse_position: u64,
    last_event_ns: Option<u64>,
    last_clock_ns: Option<u64>,
    last_transport_ns: Option<u64>,
    last_transport_kind: Option<u8>,
    last_spp_ns: Option<u64>,
    last_spp_value: Option<SongPositionPointer>,
    last_active_sensing_ns: Option<u64>,
    consecutive_good_pulses: u32,
    consecutive_outliers: u32,
    metrics: PortClockMetrics,
}

impl Default for PortClockState {
    fn default() -> Self {
        Self {
            enabled: true,
            transport_state: TransportState::Stopped,
            lock_state: ClockLockState::Unlocked,
            pulse_position: 0,
            last_event_ns: None,
            last_clock_ns: None,
            last_transport_ns: None,
            last_transport_kind: None,
            last_spp_ns: None,
            last_spp_value: None,
            last_active_sensing_ns: None,
            consecutive_good_pulses: 0,
            consecutive_outliers: 0,
            metrics: PortClockMetrics::default(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct MidiClockFilterEngine {
    config: ClockSpecConfig,
    ports: BTreeMap<String, PortClockState>,
}

impl MidiClockFilterEngine {
    pub fn new(config: ClockSpecConfig) -> Result<Self, MidiClockError> {
        config.validate()?;
        Ok(Self {
            config,
            ports: BTreeMap::new(),
        })
    }

    pub fn config(&self) -> &ClockSpecConfig {
        &self.config
    }

    pub fn register_port(&mut self, port_id: impl Into<String>) -> Result<(), MidiClockError> {
        let name = port_id.into();
        if name.trim().is_empty() {
            return Err(MidiClockError::PortNameEmpty);
        }
        self.ports.entry(name).or_default();
        Ok(())
    }

    pub fn set_port_enabled(&mut self, port_id: &str, enabled: bool) -> Result<(), MidiClockError> {
        let state =
            self.ports
                .get_mut(port_id)
                .ok_or_else(|| MidiClockError::PortNotRegistered {
                    port_id: port_id.to_owned(),
                })?;
        state.enabled = enabled;
        Ok(())
    }

    pub fn enabled_ports(&self) -> BTreeSet<String> {
        self.ports
            .iter()
            .filter(|(_, state)| state.enabled)
            .map(|(name, _)| name.clone())
            .collect()
    }

    pub fn reset_port(&mut self, port_id: &str) -> Result<(), MidiClockError> {
        let state =
            self.ports
                .get_mut(port_id)
                .ok_or_else(|| MidiClockError::PortNotRegistered {
                    port_id: port_id.to_owned(),
                })?;
        let keep_enabled = state.enabled;
        *state = PortClockState::default();
        state.enabled = keep_enabled;
        Ok(())
    }

    pub fn process_bytes(
        &mut self,
        port_id: &str,
        timestamp_ns: u64,
        bytes: &[u8],
    ) -> Result<ClockEventRecord, MidiClockError> {
        let message = MidiClockMessage::from_bytes(bytes)?;
        self.process_message(port_id, timestamp_ns, message)
    }

    pub fn process_message(
        &mut self,
        port_id: &str,
        timestamp_ns: u64,
        message: MidiClockMessage,
    ) -> Result<ClockEventRecord, MidiClockError> {
        let config = &self.config;
        let state =
            self.ports
                .get_mut(port_id)
                .ok_or_else(|| MidiClockError::PortNotRegistered {
                    port_id: port_id.to_owned(),
                })?;
        if !state.enabled {
            return Err(MidiClockError::PortDisabled {
                port_id: port_id.to_owned(),
            });
        }
        if let Some(prev) = state.last_event_ns
            && timestamp_ns < prev
        {
            return Err(MidiClockError::NonMonotonicTimestamp {
                previous_ns: prev,
                current_ns: timestamp_ns,
            });
        }
        state.last_event_ns = Some(timestamp_ns);

        let mut raw_jitter_ns: i64 = 0;
        let outcome = match message {
            MidiClockMessage::TimingClock => {
                Self::handle_timing_clock(config, state, timestamp_ns, &mut raw_jitter_ns)
            }
            MidiClockMessage::Start => Self::handle_start(config, state, timestamp_ns),
            MidiClockMessage::Continue => Self::handle_continue(config, state, timestamp_ns),
            MidiClockMessage::Stop => Self::handle_stop(config, state, timestamp_ns),
            MidiClockMessage::SongPosition(spp) => {
                Self::handle_spp(config, state, timestamp_ns, spp)?
            }
            MidiClockMessage::ActiveSensing => {
                state.last_active_sensing_ns = Some(timestamp_ns);
                state.metrics.active_sensing_count += 1;
                FilterOutcome::Accepted
            }
        };

        let filtered_bpm = state
            .metrics
            .ema_period_ns
            .map(|period| NS_PER_MINUTE / (period * f64::from(config.pulses_per_quarter)));

        Ok(ClockEventRecord {
            timestamp_ns,
            port_id: port_id.to_owned(),
            message,
            outcome,
            filtered_bpm,
            raw_jitter_ns,
            transport_state: state.transport_state,
            lock_state: state.lock_state,
            pulse_index: state.pulse_position,
        })
    }

    fn handle_timing_clock(
        config: &ClockSpecConfig,
        state: &mut PortClockState,
        timestamp_ns: u64,
        raw_jitter_ns: &mut i64,
    ) -> FilterOutcome {
        state.metrics.received_clocks += 1;

        let prev_clock = match state.last_clock_ns {
            Some(prev) => prev,
            None => {
                state.last_clock_ns = Some(timestamp_ns);
                state.lock_state = ClockLockState::Acquiring;
                state.consecutive_good_pulses = 1;
                state.consecutive_outliers = 0;
                state.metrics.accepted_clocks += 1;
                if state.transport_state == TransportState::ArmedStart {
                    state.transport_state = TransportState::Playing;
                    state.pulse_position = 0;
                } else if state.transport_state == TransportState::Playing {
                    state.pulse_position = state.pulse_position.saturating_add(1);
                }
                return FilterOutcome::Accepted;
            }
        };

        let delta_ns = timestamp_ns.saturating_sub(prev_clock);
        if delta_ns == 0 {
            return FilterOutcome::IgnoredDuplicate;
        }

        state.metrics.last_period_ns = Some(delta_ns);
        let min_period = config.min_pulse_period_ns();
        let max_period = config.max_pulse_period_ns();
        let delta_f64 = delta_ns as f64;

        let mut is_outlier = delta_f64 < min_period || delta_f64 > max_period;

        if let Some(ema) = state.metrics.ema_period_ns {
            let signed_diff = delta_f64 - ema;
            *raw_jitter_ns = signed_diff.round() as i64;
            let abs_diff = signed_diff.abs();
            let abs_u64 = abs_diff.round() as u64;
            if abs_u64 > state.metrics.max_abs_jitter_ns {
                state.metrics.max_abs_jitter_ns = abs_u64;
            }
            let ratio = abs_diff / ema;
            if ratio > config.jitter_reject_ratio || abs_u64 > config.max_period_jitter_ns {
                is_outlier = true;
            }
        }

        state.last_clock_ns = Some(timestamp_ns);

        if is_outlier {
            state.metrics.rejected_outliers += 1;
            state.consecutive_outliers = state.consecutive_outliers.saturating_add(1);
            state.consecutive_good_pulses = 0;
            if state.consecutive_outliers >= config.unlock_outlier_limit {
                state.lock_state = ClockLockState::Lost;
            }
            return FilterOutcome::OutlierRejected;
        }

        state.consecutive_outliers = 0;
        state.consecutive_good_pulses = state.consecutive_good_pulses.saturating_add(1);

        let next_ema = match state.metrics.ema_period_ns {
            Some(prev_ema) => prev_ema * (1.0 - config.ema_alpha) + delta_f64 * config.ema_alpha,
            None => delta_f64,
        };
        state.metrics.ema_period_ns = Some(next_ema);
        state.metrics.accepted_clocks += 1;

        if state.consecutive_good_pulses >= config.lock_confirm_pulses {
            state.lock_state = ClockLockState::Locked;
        } else {
            state.lock_state = ClockLockState::Acquiring;
        }

        if state.transport_state == TransportState::ArmedStart {
            state.transport_state = TransportState::Playing;
            state.pulse_position = 0;
        } else if state.transport_state == TransportState::Playing {
            state.pulse_position = state.pulse_position.saturating_add(1);
        }

        FilterOutcome::Accepted
    }

    fn handle_start(
        config: &ClockSpecConfig,
        state: &mut PortClockState,
        timestamp_ns: u64,
    ) -> FilterOutcome {
        if let Some(prev_ns) = state.last_transport_ns
            && timestamp_ns.saturating_sub(prev_ns) < config.start_stop_debounce_ns
        {
            if state.last_transport_kind == Some(MIDI_STATUS_START) {
                state.metrics.debounced_transport_events += 1;
                return FilterOutcome::Debounced;
            }
            if state.last_transport_kind == Some(MIDI_STATUS_STOP) {
                state.metrics.debounced_transport_events += 1;
                return FilterOutcome::Debounced;
            }
        }
        state.last_transport_ns = Some(timestamp_ns);
        state.last_transport_kind = Some(MIDI_STATUS_START);
        state.pulse_position = 0;
        state.last_spp_value = Some(SongPositionPointer { midi_beats: 0 });
        state.transport_state = TransportState::ArmedStart;
        state.metrics.accepted_starts += 1;
        FilterOutcome::Accepted
    }

    fn handle_continue(
        config: &ClockSpecConfig,
        state: &mut PortClockState,
        timestamp_ns: u64,
    ) -> FilterOutcome {
        if let Some(prev_ns) = state.last_transport_ns
            && timestamp_ns.saturating_sub(prev_ns) < config.start_stop_debounce_ns
            && state.last_transport_kind == Some(MIDI_STATUS_CONTINUE)
        {
            state.metrics.debounced_transport_events += 1;
            return FilterOutcome::Debounced;
        }
        if state.transport_state == TransportState::Playing {
            return FilterOutcome::IgnoredDuplicate;
        }
        state.last_transport_ns = Some(timestamp_ns);
        state.last_transport_kind = Some(MIDI_STATUS_CONTINUE);
        state.transport_state = TransportState::Playing;
        state.metrics.accepted_continues += 1;
        FilterOutcome::Accepted
    }

    fn handle_stop(
        config: &ClockSpecConfig,
        state: &mut PortClockState,
        timestamp_ns: u64,
    ) -> FilterOutcome {
        if let Some(prev_ns) = state.last_transport_ns
            && timestamp_ns.saturating_sub(prev_ns) < config.start_stop_debounce_ns
            && state.last_transport_kind == Some(MIDI_STATUS_STOP)
        {
            state.metrics.debounced_transport_events += 1;
            return FilterOutcome::Debounced;
        }
        state.last_transport_ns = Some(timestamp_ns);
        state.last_transport_kind = Some(MIDI_STATUS_STOP);
        state.transport_state = TransportState::Paused;
        state.metrics.accepted_stops += 1;
        FilterOutcome::Accepted
    }

    fn handle_spp(
        config: &ClockSpecConfig,
        state: &mut PortClockState,
        timestamp_ns: u64,
        spp: SongPositionPointer,
    ) -> Result<FilterOutcome, MidiClockError> {
        if let Some(prev_ns) = state.last_spp_ns
            && timestamp_ns.saturating_sub(prev_ns) < config.spp_debounce_ns
            && state.last_spp_value == Some(spp)
        {
            state.metrics.debounced_spp_events += 1;
            return Ok(FilterOutcome::Debounced);
        }
        let target_pulses = spp.to_pulses(config.clocks_per_midi_beat)?;
        state.last_spp_ns = Some(timestamp_ns);
        state.last_spp_value = Some(spp);
        state.pulse_position = target_pulses;
        state.metrics.accepted_spp_updates += 1;
        Ok(FilterOutcome::Accepted)
    }

    pub fn check_timeouts(&mut self, now_ns: u64) -> Result<Vec<String>, MidiClockError> {
        let mut timed_out = Vec::new();
        for (port_id, state) in &mut self.ports {
            if !state.enabled {
                continue;
            }
            if let Some(prev) = state.last_event_ns
                && now_ns < prev
            {
                return Err(MidiClockError::NonMonotonicTimestamp {
                    previous_ns: prev,
                    current_ns: now_ns,
                });
            }
            let clock_expired = state
                .last_clock_ns
                .is_some_and(|last| now_ns.saturating_sub(last) > self.config.clock_timeout_ns);
            let sensing_expired = state.last_active_sensing_ns.is_some_and(|last| {
                now_ns.saturating_sub(last) > self.config.active_sensing_timeout_ns
            });
            if (clock_expired || sensing_expired) && state.lock_state != ClockLockState::Lost {
                state.lock_state = ClockLockState::Lost;
                state.consecutive_good_pulses = 0;
                state.metrics.timeout_count += 1;
                if state.transport_state == TransportState::Playing {
                    state.transport_state = TransportState::Paused;
                }
                timed_out.push(port_id.clone());
            }
        }
        Ok(timed_out)
    }

    pub fn estimated_bpm(&self, port_id: &str) -> Option<f64> {
        let state = self.ports.get(port_id)?;
        state
            .metrics
            .ema_period_ns
            .map(|period| NS_PER_MINUTE / (period * f64::from(self.config.pulses_per_quarter)))
    }

    pub fn transport_state(&self, port_id: &str) -> Option<TransportState> {
        self.ports.get(port_id).map(|s| s.transport_state)
    }

    pub fn lock_state(&self, port_id: &str) -> Option<ClockLockState> {
        self.ports.get(port_id).map(|s| s.lock_state)
    }

    pub fn current_spp(&self, port_id: &str) -> Option<SongPositionPointer> {
        let state = self.ports.get(port_id)?;
        SongPositionPointer::from_pulses(state.pulse_position, self.config.clocks_per_midi_beat)
            .ok()
    }

    pub fn pulse_position(&self, port_id: &str) -> Option<u64> {
        self.ports.get(port_id).map(|s| s.pulse_position)
    }

    pub fn sample_position(&self, port_id: &str) -> Option<u64> {
        let state = self.ports.get(port_id)?;
        let period_ns = state.metrics.ema_period_ns?;
        let pulse_sec = period_ns / 1_000_000_000.0;
        let samples_per_pulse = pulse_sec * f64::from(self.config.sample_rate_hz);
        Some((state.pulse_position as f64 * samples_per_pulse).round() as u64)
    }

    pub fn metrics(&self, port_id: &str) -> Option<&PortClockMetrics> {
        self.ports.get(port_id).map(|s| &s.metrics)
    }
}

#[cfg(test)]
mod tests;
