use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

const STATUS_SYSEX_START: u8 = 0xF0;
const STATUS_MTC_QUARTER_FRAME: u8 = 0xF1;
const STATUS_SPP: u8 = 0xF2;
const STATUS_SYSEX_END: u8 = 0xF7;
const STATUS_TIMING_CLOCK: u8 = 0xF8;
const STATUS_START: u8 = 0xFA;
const STATUS_CONTINUE: u8 = 0xFB;
const STATUS_STOP: u8 = 0xFC;

const SYSEX_UNIVERSAL_REALTIME: u8 = 0x7F;
const SYSEX_ALL_CALL_DEVICE_ID: u8 = 0x7F;
const SYSEX_SUB_ID_MTC: u8 = 0x01;
const SYSEX_SUB_ID_FULL_FRAME: u8 = 0x01;

const PPQN: u32 = 24;
const CLOCKS_PER_SIXTEENTH: u32 = 6;
const MAX_SPP_VALUE: u16 = 0x3FFF;
const MIN_BPM_MILLI: u32 = 20_000;
const MAX_BPM_MILLI: u32 = 300_000;
const MAX_PORT_OFFSET_US: i64 = 500_000;
const MIN_PORT_OFFSET_US: i64 = -500_000;
const NS_PER_MINUTE: u128 = 60_000_000_000;
const NS_PER_US: u128 = 1_000;
const PPM_SCALE: i128 = 1_000_000;

pub fn ppqn() -> u32 {
    PPQN
}

pub fn clocks_per_sixteenth() -> u32 {
    CLOCKS_PER_SIXTEENTH
}

pub fn max_spp_value() -> u16 {
    MAX_SPP_VALUE
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MidiSyncError {
    EmptyBytes,
    InvalidStatusByte {
        byte: u8,
    },
    InvalidMessageLength {
        required: usize,
        actual: usize,
    },
    DataByteOutOfRange {
        byte: u8,
    },
    InvalidSysExEnvelope,
    InvalidMtcFrameRateCode {
        code: u8,
    },
    MtcFieldOutOfRange {
        field: &'static str,
        value: u8,
        max: u8,
    },
    MtcDropFrameIllegalTimecode {
        minutes: u8,
        seconds: u8,
        frames: u8,
    },
    MtcQuarterFrameOutOfOrder {
        wanted_piece: u8,
        actual_piece: u8,
    },
    InvalidBpm {
        bpm_milli: u32,
    },
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidMusicalPosition {
        bar: u16,
        beat: u8,
        sixteenth: u8,
    },
    SppOutOfRange {
        value: u32,
    },
    InvalidJitterFilterConfig {
        reason: &'static str,
    },
    InvalidPortOffset {
        port_id: String,
        offset_us: i64,
    },
    EmptyPortId,
    PortNotFound {
        port_id: String,
    },
    ClockNotLocked,
    NonMonotonicTimestamp {
        previous_us: u64,
        current_us: u64,
    },
}

impl fmt::Display for MidiSyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyBytes => write!(f, "输入字节序列为空"),
            Self::InvalidStatusByte { byte } => {
                write!(f, "非法 MIDI 状态字节: 0x{byte:02X}")
            }
            Self::InvalidMessageLength { required, actual } => {
                write!(
                    f,
                    "消息长度不合法: 需要 {required} 字节，实际 {actual} 字节"
                )
            }
            Self::DataByteOutOfRange { byte } => {
                write!(f, "数据字节超出 7 位范围: 0x{byte:02X}")
            }
            Self::InvalidSysExEnvelope => {
                write!(f, "MTC 全帧 SysEx 包络或头部标识无效")
            }
            Self::InvalidMtcFrameRateCode { code } => {
                write!(f, "无效的 MTC 帧率编码: {code}")
            }
            Self::MtcFieldOutOfRange { field, value, max } => {
                write!(f, "MTC 字段「{field}」超出范围: {value}，最大允许 {max}")
            }
            Self::MtcDropFrameIllegalTimecode {
                minutes,
                seconds,
                frames,
            } => {
                write!(
                    f,
                    "29.97 丢帧制式下出现非法跳过帧 {minutes:02}:{seconds:02}:{frames:02}"
                )
            }
            Self::MtcQuarterFrameOutOfOrder {
                wanted_piece,
                actual_piece,
            } => {
                write!(
                    f,
                    "MTC 四分之一帧片序错乱: 需要片 {wanted_piece}，收到片 {actual_piece}"
                )
            }
            Self::InvalidBpm { bpm_milli } => {
                write!(f, "BPM 超出合法演出现场范围: {bpm_milli} 毫拍每分")
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(f, "拍号参数非法: {numerator}/{denominator}")
            }
            Self::InvalidMusicalPosition {
                bar,
                beat,
                sixteenth,
            } => {
                write!(
                    f,
                    "音乐位置参数非法: 小节 {bar} 拍 {beat} 十六分音符 {sixteenth}"
                )
            }
            Self::SppOutOfRange { value } => {
                write!(f, "SPP 十六分音符索引超出 14 位上限: {value}")
            }
            Self::InvalidJitterFilterConfig { reason } => {
                write!(f, "抖动滤波配置无效: {reason}")
            }
            Self::InvalidPortOffset { port_id, offset_us } => {
                write!(f, "端口「{port_id}」偏移补偿超出允许范围: {offset_us} 微秒")
            }
            Self::EmptyPortId => write!(f, "同步端口标识不能为空"),
            Self::PortNotFound { port_id } => {
                write!(f, "未找到指定同步端口: {port_id}")
            }
            Self::ClockNotLocked => write!(f, "从时钟尚未锁定，无法读取稳定速度"),
            Self::NonMonotonicTimestamp {
                previous_us,
                current_us,
            } => {
                write!(
                    f,
                    "时间戳未单调递增: 上次 {previous_us} 微秒，当前 {current_us} 微秒"
                )
            }
        }
    }
}

impl Error for MidiSyncError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SongPositionPointer {
    sixteenth_notes: u16,
}

impl SongPositionPointer {
    pub fn new(sixteenth_notes: u16) -> Result<Self, MidiSyncError> {
        if sixteenth_notes > MAX_SPP_VALUE {
            return Err(MidiSyncError::SppOutOfRange {
                value: u32::from(sixteenth_notes),
            });
        }
        Ok(Self { sixteenth_notes })
    }

    pub fn from_lsb_msb(lsb: u8, msb: u8) -> Result<Self, MidiSyncError> {
        if lsb > 0x7F {
            return Err(MidiSyncError::DataByteOutOfRange { byte: lsb });
        }
        if msb > 0x7F {
            return Err(MidiSyncError::DataByteOutOfRange { byte: msb });
        }
        let value = u16::from(lsb) | (u16::from(msb) << 7);
        Ok(Self {
            sixteenth_notes: value,
        })
    }

    pub fn sixteenth_notes(self) -> u16 {
        self.sixteenth_notes
    }

    pub fn to_lsb_msb(self) -> (u8, u8) {
        let lsb = (self.sixteenth_notes & 0x7F) as u8;
        let msb = ((self.sixteenth_notes >> 7) & 0x7F) as u8;
        (lsb, msb)
    }

    pub fn encode(self) -> [u8; 3] {
        let (lsb, msb) = self.to_lsb_msb();
        [STATUS_SPP, lsb, msb]
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, MidiSyncError> {
        if bytes.is_empty() {
            return Err(MidiSyncError::EmptyBytes);
        }
        if bytes[0] != STATUS_SPP {
            return Err(MidiSyncError::InvalidStatusByte { byte: bytes[0] });
        }
        if bytes.len() != 3 {
            return Err(MidiSyncError::InvalidMessageLength {
                required: 3,
                actual: bytes.len(),
            });
        }
        Self::from_lsb_msb(bytes[1], bytes[2])
    }

    pub fn to_clock_pulses(self) -> u32 {
        u32::from(self.sixteenth_notes) * CLOCKS_PER_SIXTEENTH
    }

    pub fn from_clock_pulses(pulses: u32) -> Result<Self, MidiSyncError> {
        let sixteenths = pulses / CLOCKS_PER_SIXTEENTH;
        if sixteenths > u32::from(MAX_SPP_VALUE) {
            return Err(MidiSyncError::SppOutOfRange { value: sixteenths });
        }
        Ok(Self {
            sixteenth_notes: sixteenths as u16,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MtcQuarterFrame {
    piece_type: u8,
    nibble: u8,
}

impl MtcQuarterFrame {
    pub fn new(piece_type: u8, nibble: u8) -> Result<Self, MidiSyncError> {
        if piece_type > 7 {
            return Err(MidiSyncError::MtcFieldOutOfRange {
                field: "四分之一帧片索引",
                value: piece_type,
                max: 7,
            });
        }
        if nibble > 0x0F {
            return Err(MidiSyncError::MtcFieldOutOfRange {
                field: "四分之一帧半字节",
                value: nibble,
                max: 0x0F,
            });
        }
        Ok(Self { piece_type, nibble })
    }

    pub fn from_data_byte(data: u8) -> Result<Self, MidiSyncError> {
        if data > 0x7F {
            return Err(MidiSyncError::DataByteOutOfRange { byte: data });
        }
        Ok(Self {
            piece_type: (data >> 4) & 0x07,
            nibble: data & 0x0F,
        })
    }

    pub fn piece_type(self) -> u8 {
        self.piece_type
    }

    pub fn nibble(self) -> u8 {
        self.nibble
    }

    pub fn to_data_byte(self) -> u8 {
        (self.piece_type << 4) | (self.nibble & 0x0F)
    }

    pub fn encode(self) -> [u8; 2] {
        [STATUS_MTC_QUARTER_FRAME, self.to_data_byte()]
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, MidiSyncError> {
        if bytes.is_empty() {
            return Err(MidiSyncError::EmptyBytes);
        }
        if bytes[0] != STATUS_MTC_QUARTER_FRAME {
            return Err(MidiSyncError::InvalidStatusByte { byte: bytes[0] });
        }
        if bytes.len() != 2 {
            return Err(MidiSyncError::InvalidMessageLength {
                required: 2,
                actual: bytes.len(),
            });
        }
        Self::from_data_byte(bytes[1])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiRealtimeMessage {
    TimingClock,
    Start,
    Continue,
    Stop,
    SongPositionPointer(SongPositionPointer),
    MtcQuarterFrame(MtcQuarterFrame),
}

impl MidiRealtimeMessage {
    pub fn encode(self) -> Vec<u8> {
        match self {
            Self::TimingClock => vec![STATUS_TIMING_CLOCK],
            Self::Start => vec![STATUS_START],
            Self::Continue => vec![STATUS_CONTINUE],
            Self::Stop => vec![STATUS_STOP],
            Self::SongPositionPointer(spp) => spp.encode().to_vec(),
            Self::MtcQuarterFrame(qf) => qf.encode().to_vec(),
        }
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, MidiSyncError> {
        if bytes.is_empty() {
            return Err(MidiSyncError::EmptyBytes);
        }
        match bytes[0] {
            STATUS_TIMING_CLOCK => {
                if bytes.len() != 1 {
                    return Err(MidiSyncError::InvalidMessageLength {
                        required: 1,
                        actual: bytes.len(),
                    });
                }
                Ok(Self::TimingClock)
            }
            STATUS_START => {
                if bytes.len() != 1 {
                    return Err(MidiSyncError::InvalidMessageLength {
                        required: 1,
                        actual: bytes.len(),
                    });
                }
                Ok(Self::Start)
            }
            STATUS_CONTINUE => {
                if bytes.len() != 1 {
                    return Err(MidiSyncError::InvalidMessageLength {
                        required: 1,
                        actual: bytes.len(),
                    });
                }
                Ok(Self::Continue)
            }
            STATUS_STOP => {
                if bytes.len() != 1 {
                    return Err(MidiSyncError::InvalidMessageLength {
                        required: 1,
                        actual: bytes.len(),
                    });
                }
                Ok(Self::Stop)
            }
            STATUS_SPP => Ok(Self::SongPositionPointer(SongPositionPointer::decode(
                bytes,
            )?)),
            STATUS_MTC_QUARTER_FRAME => Ok(Self::MtcQuarterFrame(MtcQuarterFrame::decode(bytes)?)),
            other => Err(MidiSyncError::InvalidStatusByte { byte: other }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportState {
    Stopped,
    Running,
    Paused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransportTransition {
    pub previous: TransportState,
    pub current: TransportState,
    pub clock_pulses: u64,
    pub spp_sixteenths: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiTransportStateMachine {
    state: TransportState,
    clock_pulses: u64,
    pending_spp: Option<SongPositionPointer>,
    start_count: u64,
    continue_count: u64,
    stop_count: u64,
}

impl Default for MidiTransportStateMachine {
    fn default() -> Self {
        Self::new()
    }
}

impl MidiTransportStateMachine {
    pub fn new() -> Self {
        Self {
            state: TransportState::Stopped,
            clock_pulses: 0,
            pending_spp: None,
            start_count: 0,
            continue_count: 0,
            stop_count: 0,
        }
    }

    pub fn state(&self) -> TransportState {
        self.state
    }

    pub fn clock_pulses(&self) -> u64 {
        self.clock_pulses
    }

    pub fn pending_spp(&self) -> Option<SongPositionPointer> {
        self.pending_spp
    }

    pub fn current_spp_sixteenths(&self) -> u16 {
        let sixteenths = self.clock_pulses / u64::from(CLOCKS_PER_SIXTEENTH);
        if sixteenths > u64::from(MAX_SPP_VALUE) {
            MAX_SPP_VALUE
        } else {
            sixteenths as u16
        }
    }

    pub fn start_count(&self) -> u64 {
        self.start_count
    }

    pub fn continue_count(&self) -> u64 {
        self.continue_count
    }

    pub fn stop_count(&self) -> u64 {
        self.stop_count
    }

    pub fn apply(&mut self, msg: MidiRealtimeMessage) -> TransportTransition {
        let previous = self.state;
        match msg {
            MidiRealtimeMessage::Start => {
                self.clock_pulses = 0;
                self.pending_spp = None;
                self.state = TransportState::Running;
                self.start_count = self.start_count.saturating_add(1);
            }
            MidiRealtimeMessage::Continue => {
                if let Some(spp) = self.pending_spp.take() {
                    self.clock_pulses = u64::from(spp.to_clock_pulses());
                }
                self.state = TransportState::Running;
                self.continue_count = self.continue_count.saturating_add(1);
            }
            MidiRealtimeMessage::Stop => {
                if self.state == TransportState::Running {
                    self.state = TransportState::Paused;
                }
                self.stop_count = self.stop_count.saturating_add(1);
            }
            MidiRealtimeMessage::SongPositionPointer(spp) => {
                if self.state == TransportState::Running {
                    self.pending_spp = Some(spp);
                } else {
                    self.clock_pulses = u64::from(spp.to_clock_pulses());
                    self.pending_spp = Some(spp);
                }
            }
            MidiRealtimeMessage::TimingClock => {
                if self.state == TransportState::Running {
                    self.clock_pulses = self.clock_pulses.saturating_add(1);
                }
            }
            MidiRealtimeMessage::MtcQuarterFrame(_) => {}
        }
        TransportTransition {
            previous,
            current: self.state,
            clock_pulses: self.clock_pulses,
            spp_sixteenths: self.current_spp_sixteenths(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MasterClockGenerator {
    bpm_milli: u32,
    accumulator_ns: u128,
    emitted_pulses: u64,
    running: bool,
}

impl MasterClockGenerator {
    pub fn new(bpm_milli: u32) -> Result<Self, MidiSyncError> {
        validate_bpm_milli(bpm_milli)?;
        Ok(Self {
            bpm_milli,
            accumulator_ns: 0,
            emitted_pulses: 0,
            running: false,
        })
    }

    pub fn bpm_milli(&self) -> u32 {
        self.bpm_milli
    }

    pub fn is_running(&self) -> bool {
        self.running
    }

    pub fn emitted_pulses(&self) -> u64 {
        self.emitted_pulses
    }

    pub fn set_bpm_milli(&mut self, bpm_milli: u32) -> Result<(), MidiSyncError> {
        validate_bpm_milli(bpm_milli)?;
        self.bpm_milli = bpm_milli;
        Ok(())
    }

    pub fn start(&mut self) -> MidiRealtimeMessage {
        self.running = true;
        self.accumulator_ns = 0;
        self.emitted_pulses = 0;
        MidiRealtimeMessage::Start
    }

    pub fn resume(&mut self) -> MidiRealtimeMessage {
        self.running = true;
        MidiRealtimeMessage::Continue
    }

    pub fn stop(&mut self) -> MidiRealtimeMessage {
        self.running = false;
        MidiRealtimeMessage::Stop
    }

    pub fn pulse_interval_ns(&self) -> u128 {
        (NS_PER_MINUTE * 1_000) / (u128::from(self.bpm_milli) * u128::from(PPQN))
    }

    pub fn advance_us(&mut self, delta_us: u64) -> Vec<u64> {
        if !self.running || delta_us == 0 {
            return Vec::new();
        }
        let interval_ns = self.pulse_interval_ns();
        let total_delta_ns = u128::from(delta_us) * NS_PER_US;
        let mut remaining_ns = total_delta_ns;
        let mut elapsed_ns: u128 = 0;
        let mut offsets_us = Vec::new();

        while self.accumulator_ns + remaining_ns >= interval_ns {
            let needed_ns = interval_ns - self.accumulator_ns;
            elapsed_ns += needed_ns;
            remaining_ns -= needed_ns;
            self.accumulator_ns = 0;
            self.emitted_pulses = self.emitted_pulses.saturating_add(1);
            offsets_us.push((elapsed_ns / NS_PER_US) as u64);
        }
        self.accumulator_ns += remaining_ns;
        offsets_us
    }
}

fn validate_bpm_milli(bpm_milli: u32) -> Result<(), MidiSyncError> {
    if !(MIN_BPM_MILLI..=MAX_BPM_MILLI).contains(&bpm_milli) {
        return Err(MidiSyncError::InvalidBpm { bpm_milli });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockLockState {
    Unlocked,
    Acquiring,
    Locked,
    Lost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JitterFilterConfig {
    pub median_window_size: usize,
    pub ema_alpha_ppm: u32,
    pub pll_kp_ppm: u32,
    pub pll_ki_ppm: u32,
    pub lock_required_pulses: u32,
    pub lock_jitter_threshold_us: u64,
    pub unlock_timeout_us: u64,
    pub relock_required_pulses: u32,
}

impl Default for JitterFilterConfig {
    fn default() -> Self {
        Self {
            median_window_size: 7,
            ema_alpha_ppm: 250_000,
            pll_kp_ppm: 150_000,
            pll_ki_ppm: 20_000,
            lock_required_pulses: 12,
            lock_jitter_threshold_us: 2_500,
            unlock_timeout_us: 250_000,
            relock_required_pulses: 6,
        }
    }
}

impl JitterFilterConfig {
    pub fn validate(&self) -> Result<(), MidiSyncError> {
        if self.median_window_size < 3
            || self.median_window_size > 31
            || self.median_window_size % 2 == 0
        {
            return Err(MidiSyncError::InvalidJitterFilterConfig {
                reason: "中值滤波窗口大小必须为 3 至 31 之间的奇数",
            });
        }
        if self.ema_alpha_ppm == 0 || self.ema_alpha_ppm > 1_000_000 {
            return Err(MidiSyncError::InvalidJitterFilterConfig {
                reason: "EMA 平滑系数必须在 1 至 1000000 百万分比之间",
            });
        }
        if self.pll_kp_ppm == 0 || self.pll_kp_ppm > 500_000 {
            return Err(MidiSyncError::InvalidJitterFilterConfig {
                reason: "PLL 比例增益必须在 1 至 500000 百万分比之间",
            });
        }
        if self.pll_ki_ppm > 100_000 {
            return Err(MidiSyncError::InvalidJitterFilterConfig {
                reason: "PLL 积分增益不能超过 100000 百万分比",
            });
        }
        if self.lock_required_pulses == 0 || self.relock_required_pulses == 0 {
            return Err(MidiSyncError::InvalidJitterFilterConfig {
                reason: "锁定与重锁所需稳定脉冲数必须大于零",
            });
        }
        if self.unlock_timeout_us < 20_000 {
            return Err(MidiSyncError::InvalidJitterFilterConfig {
                reason: "失锁超时阈值不能低于 20000 微秒",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FollowerClockReading {
    pub lock_state: ClockLockState,
    pub raw_interval_us: u64,
    pub median_interval_us: u64,
    pub filtered_interval_us: u64,
    pub estimated_bpm_milli: u32,
    pub phase_error_us: i64,
    pub drift_compensation_us: i64,
    pub jitter_us: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FollowerClockPll {
    config: JitterFilterConfig,
    lock_state: ClockLockState,
    last_pulse_us: Option<u64>,
    window: VecDeque<u64>,
    ema_interval_us: Option<u64>,
    pll_period_us: Option<u64>,
    integral_error_us: i64,
    stable_pulses: u32,
    total_pulses: u64,
    relock_count: u64,
}

impl FollowerClockPll {
    pub fn new(config: JitterFilterConfig) -> Result<Self, MidiSyncError> {
        config.validate()?;
        Ok(Self {
            config,
            lock_state: ClockLockState::Unlocked,
            last_pulse_us: None,
            window: VecDeque::with_capacity(config.median_window_size),
            ema_interval_us: None,
            pll_period_us: None,
            integral_error_us: 0,
            stable_pulses: 0,
            total_pulses: 0,
            relock_count: 0,
        })
    }

    pub fn lock_state(&self) -> ClockLockState {
        self.lock_state
    }

    pub fn relock_count(&self) -> u64 {
        self.relock_count
    }

    pub fn total_pulses(&self) -> u64 {
        self.total_pulses
    }

    pub fn estimated_bpm_milli(&self) -> Result<u32, MidiSyncError> {
        if self.lock_state != ClockLockState::Locked {
            return Err(MidiSyncError::ClockNotLocked);
        }
        match self.pll_period_us {
            Some(period_us) if period_us > 0 => Ok(interval_us_to_bpm_milli(period_us)),
            _ => Err(MidiSyncError::ClockNotLocked),
        }
    }

    pub fn check_timeout(&mut self, now_us: u64) -> Result<ClockLockState, MidiSyncError> {
        if let Some(prev_us) = self.last_pulse_us {
            if now_us < prev_us {
                return Err(MidiSyncError::NonMonotonicTimestamp {
                    previous_us: prev_us,
                    current_us: now_us,
                });
            }
            if (self.lock_state == ClockLockState::Locked
                || self.lock_state == ClockLockState::Acquiring)
                && now_us - prev_us > self.config.unlock_timeout_us
            {
                self.lock_state = ClockLockState::Lost;
                self.stable_pulses = 0;
                self.integral_error_us = 0;
            }
        }
        Ok(self.lock_state)
    }

    pub fn on_clock_pulse(
        &mut self,
        timestamp_us: u64,
    ) -> Result<Option<FollowerClockReading>, MidiSyncError> {
        self.total_pulses = self.total_pulses.saturating_add(1);
        let prev_us = match self.last_pulse_us {
            Some(prev) => prev,
            None => {
                self.last_pulse_us = Some(timestamp_us);
                self.lock_state = ClockLockState::Acquiring;
                return Ok(None);
            }
        };
        if timestamp_us <= prev_us {
            return Err(MidiSyncError::NonMonotonicTimestamp {
                previous_us: prev_us,
                current_us: timestamp_us,
            });
        }
        let raw_interval_us = timestamp_us - prev_us;
        self.last_pulse_us = Some(timestamp_us);

        if raw_interval_us > self.config.unlock_timeout_us {
            self.lock_state = ClockLockState::Lost;
            self.window.clear();
            self.ema_interval_us = None;
            self.pll_period_us = None;
            self.integral_error_us = 0;
            self.stable_pulses = 0;
            return Ok(None);
        }

        if self.window.len() == self.config.median_window_size {
            self.window.pop_front();
        }
        self.window.push_back(raw_interval_us);

        let median_interval_us = compute_median(&self.window);
        let ema_interval_us = match self.ema_interval_us {
            None => median_interval_us,
            Some(prev_ema) => {
                let alpha = i128::from(self.config.ema_alpha_ppm);
                let delta = i128::from(median_interval_us) - i128::from(prev_ema);
                let updated = i128::from(prev_ema) + (alpha * delta) / PPM_SCALE;
                if updated < 1 { 1 } else { updated as u64 }
            }
        };
        self.ema_interval_us = Some(ema_interval_us);

        let current_pll = match self.pll_period_us {
            Some(p) => p,
            None => {
                self.pll_period_us = Some(ema_interval_us);
                ema_interval_us
            }
        };
        let ema_i64 = match i64::try_from(ema_interval_us) {
            Ok(v) => v,
            Err(_) => i64::MAX,
        };
        let pll_i64 = match i64::try_from(current_pll) {
            Ok(v) => v,
            Err(_) => i64::MAX,
        };
        let phase_error_us = ema_i64 - pll_i64;
        let clamped_integral = self
            .integral_error_us
            .saturating_add(phase_error_us)
            .clamp(-200_000, 200_000);
        self.integral_error_us = clamped_integral;

        let p_term = (i128::from(self.config.pll_kp_ppm) * i128::from(phase_error_us)) / PPM_SCALE;
        let i_term =
            (i128::from(self.config.pll_ki_ppm) * i128::from(self.integral_error_us)) / PPM_SCALE;
        let drift_compensation_us = (p_term + i_term) as i64;
        let next_pll_signed = i128::from(current_pll) + i128::from(drift_compensation_us);
        let next_pll = if next_pll_signed < 1 {
            1
        } else {
            next_pll_signed as u64
        };
        self.pll_period_us = Some(next_pll);

        let jitter_us = median_interval_us.abs_diff(next_pll);
        if jitter_us <= self.config.lock_jitter_threshold_us {
            self.stable_pulses = self.stable_pulses.saturating_add(1);
        } else {
            self.stable_pulses = 0;
        }

        match self.lock_state {
            ClockLockState::Unlocked => {
                self.lock_state = ClockLockState::Acquiring;
            }
            ClockLockState::Acquiring => {
                if self.stable_pulses >= self.config.lock_required_pulses {
                    self.lock_state = ClockLockState::Locked;
                }
            }
            ClockLockState::Lost => {
                if self.stable_pulses >= self.config.relock_required_pulses {
                    self.lock_state = ClockLockState::Locked;
                    self.relock_count = self.relock_count.saturating_add(1);
                }
            }
            ClockLockState::Locked => {}
        }

        Ok(Some(FollowerClockReading {
            lock_state: self.lock_state,
            raw_interval_us,
            median_interval_us,
            filtered_interval_us: next_pll,
            estimated_bpm_milli: interval_us_to_bpm_milli(next_pll),
            phase_error_us,
            drift_compensation_us,
            jitter_us,
        }))
    }
}

fn compute_median(values: &VecDeque<u64>) -> u64 {
    let mut sorted: Vec<u64> = values.iter().copied().collect();
    sorted.sort_unstable();
    let mid = sorted.len() / 2;
    sorted[mid]
}

pub fn interval_us_to_bpm_milli(interval_us: u64) -> u32 {
    if interval_us == 0 {
        return MAX_BPM_MILLI;
    }
    let numerator: u128 = 60_000_000_000;
    let denominator: u128 = u128::from(interval_us) * u128::from(PPQN);
    let bpm_milli = (numerator + denominator / 2) / denominator;
    if bpm_milli > u128::from(u32::MAX) {
        u32::MAX
    } else {
        bpm_milli as u32
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MtcFrameRate {
    Fps24,
    Fps25,
    Fps2997DropFrame,
    Fps30,
}

impl MtcFrameRate {
    pub fn from_rate_code(code: u8) -> Result<Self, MidiSyncError> {
        match code {
            0 => Ok(Self::Fps24),
            1 => Ok(Self::Fps25),
            2 => Ok(Self::Fps2997DropFrame),
            3 => Ok(Self::Fps30),
            other => Err(MidiSyncError::InvalidMtcFrameRateCode { code: other }),
        }
    }

    pub fn to_rate_code(self) -> u8 {
        match self {
            Self::Fps24 => 0,
            Self::Fps25 => 1,
            Self::Fps2997DropFrame => 2,
            Self::Fps30 => 3,
        }
    }

    pub fn max_frame(self) -> u8 {
        match self {
            Self::Fps24 => 23,
            Self::Fps25 => 24,
            Self::Fps2997DropFrame | Self::Fps30 => 29,
        }
    }

    pub fn nominal_fps(self) -> u32 {
        match self {
            Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997DropFrame | Self::Fps30 => 30,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MtcTimecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub frame_rate: MtcFrameRate,
}

impl MtcTimecode {
    pub fn new(
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
        frame_rate: MtcFrameRate,
    ) -> Result<Self, MidiSyncError> {
        if hours > 23 {
            return Err(MidiSyncError::MtcFieldOutOfRange {
                field: "小时",
                value: hours,
                max: 23,
            });
        }
        if minutes > 59 {
            return Err(MidiSyncError::MtcFieldOutOfRange {
                field: "分钟",
                value: minutes,
                max: 59,
            });
        }
        if seconds > 59 {
            return Err(MidiSyncError::MtcFieldOutOfRange {
                field: "秒",
                value: seconds,
                max: 59,
            });
        }
        let max_frame = frame_rate.max_frame();
        if frames > max_frame {
            return Err(MidiSyncError::MtcFieldOutOfRange {
                field: "帧",
                value: frames,
                max: max_frame,
            });
        }
        if frame_rate == MtcFrameRate::Fps2997DropFrame
            && minutes % 10 != 0
            && seconds == 0
            && frames < 2
        {
            return Err(MidiSyncError::MtcDropFrameIllegalTimecode {
                minutes,
                seconds,
                frames,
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

    pub fn encode_full_frame_sysex(self) -> [u8; 10] {
        let hr_byte = (self.frame_rate.to_rate_code() << 5) | (self.hours & 0x1F);
        [
            STATUS_SYSEX_START,
            SYSEX_UNIVERSAL_REALTIME,
            SYSEX_ALL_CALL_DEVICE_ID,
            SYSEX_SUB_ID_MTC,
            SYSEX_SUB_ID_FULL_FRAME,
            hr_byte,
            self.minutes,
            self.seconds,
            self.frames,
            STATUS_SYSEX_END,
        ]
    }

    pub fn decode_full_frame_sysex(bytes: &[u8]) -> Result<Self, MidiSyncError> {
        if bytes.is_empty() {
            return Err(MidiSyncError::EmptyBytes);
        }
        if bytes.len() != 10 {
            return Err(MidiSyncError::InvalidMessageLength {
                required: 10,
                actual: bytes.len(),
            });
        }
        if bytes[0] != STATUS_SYSEX_START
            || bytes[1] != SYSEX_UNIVERSAL_REALTIME
            || bytes[2] != SYSEX_ALL_CALL_DEVICE_ID
            || bytes[3] != SYSEX_SUB_ID_MTC
            || bytes[4] != SYSEX_SUB_ID_FULL_FRAME
            || bytes[9] != STATUS_SYSEX_END
        {
            return Err(MidiSyncError::InvalidSysExEnvelope);
        }
        for &b in &bytes[5..9] {
            if b > 0x7F {
                return Err(MidiSyncError::DataByteOutOfRange { byte: b });
            }
        }
        let rate_code = (bytes[5] >> 5) & 0x03;
        let hours = bytes[5] & 0x1F;
        let minutes = bytes[6];
        let seconds = bytes[7];
        let frames = bytes[8];
        let frame_rate = MtcFrameRate::from_rate_code(rate_code)?;
        Self::new(hours, minutes, seconds, frames, frame_rate)
    }

    pub fn to_quarter_frames(self) -> [MtcQuarterFrame; 8] {
        let rate_code = self.frame_rate.to_rate_code();
        [
            MtcQuarterFrame {
                piece_type: 0,
                nibble: self.frames & 0x0F,
            },
            MtcQuarterFrame {
                piece_type: 1,
                nibble: (self.frames >> 4) & 0x01,
            },
            MtcQuarterFrame {
                piece_type: 2,
                nibble: self.seconds & 0x0F,
            },
            MtcQuarterFrame {
                piece_type: 3,
                nibble: (self.seconds >> 4) & 0x03,
            },
            MtcQuarterFrame {
                piece_type: 4,
                nibble: self.minutes & 0x0F,
            },
            MtcQuarterFrame {
                piece_type: 5,
                nibble: (self.minutes >> 4) & 0x03,
            },
            MtcQuarterFrame {
                piece_type: 6,
                nibble: self.hours & 0x0F,
            },
            MtcQuarterFrame {
                piece_type: 7,
                nibble: ((rate_code & 0x03) << 1) | ((self.hours >> 4) & 0x01),
            },
        ]
    }

    pub fn to_total_frames(self) -> u64 {
        let fps = u64::from(self.frame_rate.nominal_fps());
        let total_minutes = u64::from(self.hours) * 60 + u64::from(self.minutes);
        let nominal_frames =
            (total_minutes * 60 + u64::from(self.seconds)) * fps + u64::from(self.frames);
        if self.frame_rate == MtcFrameRate::Fps2997DropFrame {
            let dropped = 2 * (total_minutes - total_minutes / 10);
            nominal_frames - dropped
        } else {
            nominal_frames
        }
    }

    pub fn advance_frames(self, delta: u32) -> Self {
        let mut h = self.hours;
        let mut m = self.minutes;
        let mut s = self.seconds;
        let mut f = self.frames;
        let max_f = self.frame_rate.max_frame();

        for _ in 0..delta {
            if f < max_f {
                f += 1;
            } else {
                f = 0;
                if s < 59 {
                    s += 1;
                } else {
                    s = 0;
                    if m < 59 {
                        m += 1;
                    } else {
                        m = 0;
                        h = (h + 1) % 24;
                    }
                    if self.frame_rate == MtcFrameRate::Fps2997DropFrame && m % 10 != 0 {
                        f = 2;
                    }
                }
            }
        }
        Self {
            hours: h,
            minutes: m,
            seconds: s,
            frames: f,
            frame_rate: self.frame_rate,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MtcDirection {
    Forward,
    Reverse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MtcAssembledFrame {
    pub raw: MtcTimecode,
    pub compensated: MtcTimecode,
    pub direction: MtcDirection,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MtcQuarterFrameAssembler {
    nibbles: [u8; 8],
    received_mask: u8,
    direction: Option<MtcDirection>,
    next_piece: Option<u8>,
}

impl Default for MtcQuarterFrameAssembler {
    fn default() -> Self {
        Self::new()
    }
}

impl MtcQuarterFrameAssembler {
    pub fn new() -> Self {
        Self {
            nibbles: [0; 8],
            received_mask: 0,
            direction: None,
            next_piece: None,
        }
    }

    pub fn reset(&mut self) {
        self.nibbles = [0; 8];
        self.received_mask = 0;
        self.direction = None;
        self.next_piece = None;
    }

    pub fn received_count(&self) -> u32 {
        self.received_mask.count_ones()
    }

    pub fn push(
        &mut self,
        qf: MtcQuarterFrame,
    ) -> Result<Option<MtcAssembledFrame>, MidiSyncError> {
        let piece = qf.piece_type();
        match self.next_piece {
            None => {
                if piece == 0 {
                    self.direction = Some(MtcDirection::Forward);
                    self.nibbles[0] = qf.nibble();
                    self.received_mask = 1;
                    self.next_piece = Some(1);
                    return Ok(None);
                }
                if piece == 7 {
                    self.direction = Some(MtcDirection::Reverse);
                    self.nibbles[7] = qf.nibble();
                    self.received_mask = 1 << 7;
                    self.next_piece = Some(6);
                    return Ok(None);
                }
                return Err(MidiSyncError::MtcQuarterFrameOutOfOrder {
                    wanted_piece: 0,
                    actual_piece: piece,
                });
            }
            Some(wanted) => {
                if piece != wanted {
                    self.reset();
                    return Err(MidiSyncError::MtcQuarterFrameOutOfOrder {
                        wanted_piece: wanted,
                        actual_piece: piece,
                    });
                }
                self.nibbles[usize::from(piece)] = qf.nibble();
                self.received_mask |= 1 << piece;
            }
        }

        let dir = match self.direction {
            Some(d) => d,
            None => MtcDirection::Forward,
        };

        if self.received_mask == 0xFF {
            let frames = (self.nibbles[0] & 0x0F) | ((self.nibbles[1] & 0x01) << 4);
            let seconds = (self.nibbles[2] & 0x0F) | ((self.nibbles[3] & 0x03) << 4);
            let minutes = (self.nibbles[4] & 0x0F) | ((self.nibbles[5] & 0x03) << 4);
            let hours = (self.nibbles[6] & 0x0F) | ((self.nibbles[7] & 0x01) << 4);
            let rate_code = (self.nibbles[7] >> 1) & 0x03;
            self.reset();

            let frame_rate = MtcFrameRate::from_rate_code(rate_code)?;
            let raw = MtcTimecode::new(hours, minutes, seconds, frames, frame_rate)?;
            let compensated = match dir {
                MtcDirection::Forward => raw.advance_frames(2),
                MtcDirection::Reverse => raw,
            };
            return Ok(Some(MtcAssembledFrame {
                raw,
                compensated,
                direction: dir,
            }));
        }

        self.next_piece = match dir {
            MtcDirection::Forward => Some(piece + 1),
            MtcDirection::Reverse => piece.checked_sub(1),
        };
        Ok(None)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, MidiSyncError> {
        let valid_denom = matches!(denominator, 1 | 2 | 4 | 8 | 16);
        if numerator == 0 || numerator > 32 || !valid_denom {
            return Err(MidiSyncError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn sixteenths_per_beat(self) -> u16 {
        16 / u16::from(self.denominator)
    }

    pub fn sixteenths_per_bar(self) -> u16 {
        u16::from(self.numerator) * self.sixteenths_per_beat()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MusicalPosition {
    pub bar: u16,
    pub beat: u8,
    pub sixteenth: u8,
    pub total_sixteenths: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SppAlignmentBoundary {
    Sixteenth,
    Beat,
    Bar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SppAlignmentMode {
    Floor,
    Nearest,
    Ceil,
}

pub fn spp_to_musical_position(spp: SongPositionPointer, sig: TimeSignature) -> MusicalPosition {
    let total = spp.sixteenth_notes();
    let per_bar = sig.sixteenths_per_bar();
    let per_beat = sig.sixteenths_per_beat();
    let bar = (total / per_bar) + 1;
    let rem_bar = total % per_bar;
    let beat = ((rem_bar / per_beat) + 1) as u8;
    let sixteenth = ((rem_bar % per_beat) + 1) as u8;
    MusicalPosition {
        bar,
        beat,
        sixteenth,
        total_sixteenths: total,
    }
}

pub fn musical_position_to_spp(
    bar: u16,
    beat: u8,
    sixteenth: u8,
    sig: TimeSignature,
) -> Result<SongPositionPointer, MidiSyncError> {
    let per_beat = sig.sixteenths_per_beat() as u8;
    if bar == 0 || beat == 0 || beat > sig.numerator || sixteenth == 0 || sixteenth > per_beat {
        return Err(MidiSyncError::InvalidMusicalPosition {
            bar,
            beat,
            sixteenth,
        });
    }
    let total = u32::from(bar - 1) * u32::from(sig.sixteenths_per_bar())
        + u32::from(beat - 1) * u32::from(sig.sixteenths_per_beat())
        + u32::from(sixteenth - 1);
    if total > u32::from(MAX_SPP_VALUE) {
        return Err(MidiSyncError::SppOutOfRange { value: total });
    }
    SongPositionPointer::new(total as u16)
}

pub fn align_spp(
    spp: SongPositionPointer,
    sig: TimeSignature,
    boundary: SppAlignmentBoundary,
    mode: SppAlignmentMode,
) -> Result<SongPositionPointer, MidiSyncError> {
    let step = match boundary {
        SppAlignmentBoundary::Sixteenth => 1u32,
        SppAlignmentBoundary::Beat => u32::from(sig.sixteenths_per_beat()),
        SppAlignmentBoundary::Bar => u32::from(sig.sixteenths_per_bar()),
    };
    let val = u32::from(spp.sixteenth_notes());
    let rem = val % step;
    let aligned = match mode {
        SppAlignmentMode::Floor => val - rem,
        SppAlignmentMode::Ceil => {
            if rem == 0 {
                val
            } else {
                val + (step - rem)
            }
        }
        SppAlignmentMode::Nearest => {
            if rem * 2 >= step {
                val + (step - rem)
            } else {
                val - rem
            }
        }
    };
    if aligned > u32::from(MAX_SPP_VALUE) {
        return Err(MidiSyncError::SppOutOfRange { value: aligned });
    }
    SongPositionPointer::new(aligned as u16)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortSyncRole {
    ClockOut,
    MtcOut,
    ClockAndMtcOut,
    ClockIn,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiSyncPortConfig {
    pub port_id: String,
    pub role: PortSyncRole,
    pub offset_us: i64,
    pub send_spp_on_locate: bool,
    pub enabled: bool,
}

impl MidiSyncPortConfig {
    pub fn validate(&self) -> Result<(), MidiSyncError> {
        if self.port_id.trim().is_empty() {
            return Err(MidiSyncError::EmptyPortId);
        }
        if !(MIN_PORT_OFFSET_US..=MAX_PORT_OFFSET_US).contains(&self.offset_us) {
            return Err(MidiSyncError::InvalidPortOffset {
                port_id: self.port_id.clone(),
                offset_us: self.offset_us,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompensatedSchedule {
    pub preroll_us: u64,
    pub dispatch_timestamps_us: BTreeMap<String, u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MultiPortOffsetTable {
    ports: BTreeMap<String, MidiSyncPortConfig>,
}

impl MultiPortOffsetTable {
    pub fn new() -> Self {
        Self {
            ports: BTreeMap::new(),
        }
    }

    pub fn upsert_port(&mut self, config: MidiSyncPortConfig) -> Result<(), MidiSyncError> {
        config.validate()?;
        self.ports.insert(config.port_id.clone(), config);
        Ok(())
    }

    pub fn remove_port(&mut self, port_id: &str) -> Result<MidiSyncPortConfig, MidiSyncError> {
        match self.ports.remove(port_id) {
            Some(removed) => Ok(removed),
            None => Err(MidiSyncError::PortNotFound {
                port_id: port_id.to_string(),
            }),
        }
    }

    pub fn get_port(&self, port_id: &str) -> Option<&MidiSyncPortConfig> {
        self.ports.get(port_id)
    }

    pub fn enabled_ports(&self) -> BTreeSet<String> {
        let mut set = BTreeSet::new();
        for (id, cfg) in &self.ports {
            if cfg.enabled {
                set.insert(id.clone());
            }
        }
        set
    }

    pub fn compute_compensated_schedule(&self, nominal_event_us: u64) -> CompensatedSchedule {
        let mut min_offset: i64 = 0;
        for cfg in self.ports.values() {
            if cfg.enabled && cfg.offset_us < min_offset {
                min_offset = cfg.offset_us;
            }
        }
        let needed_preroll = if min_offset < 0 {
            let neg_abs = min_offset.unsigned_abs();
            neg_abs.saturating_sub(nominal_event_us)
        } else {
            0
        };
        let shifted_nominal = i128::from(nominal_event_us) + i128::from(needed_preroll);
        let mut dispatch_timestamps_us = BTreeMap::new();
        for (id, cfg) in &self.ports {
            if cfg.enabled {
                let ts = shifted_nominal + i128::from(cfg.offset_us);
                let ts_u64 = if ts < 0 { 0 } else { ts as u64 };
                dispatch_timestamps_us.insert(id.clone(), ts_u64);
            }
        }
        CompensatedSchedule {
            preroll_us: needed_preroll,
            dispatch_timestamps_us,
        }
    }
}

#[cfg(test)]
mod tests;
