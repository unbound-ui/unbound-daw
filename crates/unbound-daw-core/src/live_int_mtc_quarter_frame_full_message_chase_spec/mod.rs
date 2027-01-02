use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SmpteFrameRate {
    Fps24,
    Fps25,
    Fps30Drop,
    Fps30NonDrop,
}

impl SmpteFrameRate {
    pub fn from_code(code: u8) -> Result<Self, MtcChaseError> {
        match code {
            0 => Ok(Self::Fps24),
            1 => Ok(Self::Fps25),
            2 => Ok(Self::Fps30Drop),
            3 => Ok(Self::Fps30NonDrop),
            other => Err(MtcChaseError::InvalidFrameRateCode { code: other }),
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Fps24 => 0,
            Self::Fps25 => 1,
            Self::Fps30Drop => 2,
            Self::Fps30NonDrop => 3,
        }
    }

    pub fn nominal_fps(self) -> u8 {
        match self {
            Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps30Drop | Self::Fps30NonDrop => 30,
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps30Drop)
    }

    pub fn total_frames_per_day(self) -> u64 {
        match self {
            Self::Fps24 => 24_u64 * 3600 * 24,
            Self::Fps25 => 24_u64 * 3600 * 25,
            Self::Fps30NonDrop => 24_u64 * 3600 * 30,
            Self::Fps30Drop => 24_u64 * 107_892,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SmpteTimecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub rate: SmpteFrameRate,
}

impl SmpteTimecode {
    pub fn new(
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
        rate: SmpteFrameRate,
    ) -> Result<Self, MtcChaseError> {
        let tc = Self {
            hours,
            minutes,
            seconds,
            frames,
            rate,
        };
        tc.validate()?;
        Ok(tc)
    }

    pub fn validate(&self) -> Result<(), MtcChaseError> {
        if self.hours >= 24 {
            return Err(MtcChaseError::TimecodeFieldOutOfRange {
                field: "小时",
                value: self.hours,
                limit: 23,
            });
        }
        if self.minutes >= 60 {
            return Err(MtcChaseError::TimecodeFieldOutOfRange {
                field: "分钟",
                value: self.minutes,
                limit: 59,
            });
        }
        if self.seconds >= 60 {
            return Err(MtcChaseError::TimecodeFieldOutOfRange {
                field: "秒",
                value: self.seconds,
                limit: 59,
            });
        }
        let max_frame = self.rate.nominal_fps().saturating_sub(1);
        if self.frames > max_frame {
            return Err(MtcChaseError::TimecodeFieldOutOfRange {
                field: "帧",
                value: self.frames,
                limit: max_frame,
            });
        }
        if self.rate.is_drop_frame()
            && self.minutes % 10 != 0
            && self.seconds == 0
            && self.frames < 2
        {
            return Err(MtcChaseError::InvalidDropFramePosition {
                minutes: self.minutes,
                seconds: self.seconds,
                frames: self.frames,
            });
        }
        Ok(())
    }

    pub fn to_frame_index(&self) -> Result<u64, MtcChaseError> {
        self.validate()?;
        let fps = u64::from(self.rate.nominal_fps());
        let h = u64::from(self.hours);
        let m = u64::from(self.minutes);
        let s = u64::from(self.seconds);
        let f = u64::from(self.frames);
        if !self.rate.is_drop_frame() {
            return Ok((((h * 60 + m) * 60) + s) * fps + f);
        }
        let total_minutes = h * 60 + m;
        let dropped = 2 * (total_minutes - total_minutes / 10);
        let raw = (((h * 60 + m) * 60) + s) * 30 + f;
        Ok(raw - dropped)
    }

    pub fn from_frame_index(index: u64, rate: SmpteFrameRate) -> Self {
        let day = rate.total_frames_per_day();
        let wrapped = index % day;
        if !rate.is_drop_frame() {
            let fps = u64::from(rate.nominal_fps());
            let frames = (wrapped % fps) as u8;
            let total_seconds = wrapped / fps;
            let seconds = (total_seconds % 60) as u8;
            let total_minutes = total_seconds / 60;
            let minutes = (total_minutes % 60) as u8;
            let hours = (total_minutes / 60) as u8;
            return Self {
                hours,
                minutes,
                seconds,
                frames,
                rate,
            };
        }
        let d = wrapped / 17_982;
        let m = wrapped % 17_982;
        let adjusted = if m < 2 {
            wrapped + 18 * d
        } else {
            wrapped + 18 * d + 2 * ((m - 2) / 1_798)
        };
        let frames = (adjusted % 30) as u8;
        let total_seconds = adjusted / 30;
        let seconds = (total_seconds % 60) as u8;
        let total_minutes = total_seconds / 60;
        let minutes = (total_minutes % 60) as u8;
        let hours = ((total_minutes / 60) % 24) as u8;
        Self {
            hours,
            minutes,
            seconds,
            frames,
            rate,
        }
    }

    pub fn offset_frames(&self, delta: i64) -> Result<Self, MtcChaseError> {
        let current = self.to_frame_index()? as i128;
        let day = self.rate.total_frames_per_day() as i128;
        let shifted = (current + i128::from(delta)).rem_euclid(day) as u64;
        Ok(Self::from_frame_index(shifted, self.rate))
    }

    pub fn format_label(&self) -> String {
        let sep = if self.rate.is_drop_frame() { ";" } else { ":" };
        format!(
            "{:02}:{:02}:{:02}{}{:02}",
            self.hours, self.minutes, self.seconds, sep, self.frames
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MtcDirection {
    Unknown,
    Forward,
    Reverse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MtcChaseState {
    Unlocked,
    Acquiring,
    Located,
    Locked,
    Flywheeling,
    LossOfLockFallback,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MtcChaseEvent {
    QuarterFrameAccepted {
        piece: u8,
        value: u8,
        direction: MtcDirection,
    },
    QuarterFrameAssembled {
        raw_timecode: SmpteTimecode,
        compensated_timecode: SmpteTimecode,
        direction: MtcDirection,
        state: MtcChaseState,
    },
    FullMessageLocated {
        timecode: SmpteTimecode,
        silent_locate: bool,
    },
    FlywheelEntered {
        predicted_timecode: SmpteTimecode,
        missed_frames: u32,
    },
    FlywheelAdvanced {
        predicted_timecode: SmpteTimecode,
        missed_frames: u32,
    },
    LossOfLock {
        last_timecode: Option<SmpteTimecode>,
        missed_frames: u32,
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MtcChaseConfig {
    pub accepted_device_id: Option<u8>,
    pub compensation_frames: i64,
    pub flywheel_timeout_frames: u32,
    pub lock_confirm_cycles: u32,
}

impl Default for MtcChaseConfig {
    fn default() -> Self {
        Self {
            accepted_device_id: None,
            compensation_frames: 2,
            flywheel_timeout_frames: 8,
            lock_confirm_cycles: 1,
        }
    }
}

impl MtcChaseConfig {
    pub fn validate(&self) -> Result<(), MtcChaseError> {
        if let Some(device_id) = self.accepted_device_id
            && device_id > 0x7F
        {
            return Err(MtcChaseError::InvalidDeviceId { device_id });
        }
        if self.flywheel_timeout_frames == 0 {
            return Err(MtcChaseError::InvalidConfig {
                message: "飞轮超时帧数必须大于零".to_string(),
            });
        }
        if self.lock_confirm_cycles == 0 {
            return Err(MtcChaseError::InvalidConfig {
                message: "锁定确认周期数必须大于零".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MtcChaseError {
    InvalidStatusByte {
        status: u8,
    },
    InvalidDataByte {
        byte: u8,
    },
    InvalidReservedBits {
        piece: u8,
        value: u8,
    },
    InvalidFrameRateCode {
        code: u8,
    },
    InvalidDeviceId {
        device_id: u8,
    },
    DeviceIdMismatch {
        configured: u8,
        actual: u8,
    },
    InvalidFullMessageLength {
        actual: usize,
    },
    InvalidFullMessageHeader,
    TimecodeFieldOutOfRange {
        field: &'static str,
        value: u8,
        limit: u8,
    },
    InvalidDropFramePosition {
        minutes: u8,
        seconds: u8,
        frames: u8,
    },
    InvalidConfig {
        message: String,
    },
    IncompleteQuarterFrameCycle {
        missing_pieces: Vec<u8>,
    },
}

impl fmt::Display for MtcChaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidStatusByte { status } => {
                write!(f, "无效的 MTC 四分之一帧状态字节: 0x{status:02X}")
            }
            Self::InvalidDataByte { byte } => {
                write!(f, "无效的 MIDI 数据字节（最高位必须为 0）: 0x{byte:02X}")
            }
            Self::InvalidReservedBits { piece, value } => {
                write!(
                    f,
                    "MTC 分片 {piece} 包含非法保留位或超范围数值: 0x{value:02X}"
                )
            }
            Self::InvalidFrameRateCode { code } => {
                write!(f, "无效的 SMPTE 帧率编码: {code}")
            }
            Self::InvalidDeviceId { device_id } => {
                write!(f, "无效的 SysEx 设备编号: 0x{device_id:02X}")
            }
            Self::DeviceIdMismatch { configured, actual } => {
                write!(
                    f,
                    "SysEx 设备编号不匹配: 配置为 0x{configured:02X}，实际收到 0x{actual:02X}"
                )
            }
            Self::InvalidFullMessageLength { actual } => {
                write!(
                    f,
                    "MTC 全帧 SysEx 长度非法: 必须为 10 字节，实际为 {actual} 字节"
                )
            }
            Self::InvalidFullMessageHeader => {
                write!(f, "MTC 全帧 SysEx 报文头或结尾标记不符合规范")
            }
            Self::TimecodeFieldOutOfRange {
                field,
                value,
                limit,
            } => {
                write!(f, "SMPTE {field}字段超出范围: 实际 {value}，上限 {limit}")
            }
            Self::InvalidDropFramePosition {
                minutes,
                seconds,
                frames,
            } => {
                write!(
                    f,
                    "30DF 丢帧时间码命中非法位置: {:02}:{:02};{:02}",
                    minutes, seconds, frames
                )
            }
            Self::InvalidConfig { message } => {
                write!(f, "MTC 追赶配置非法: {message}")
            }
            Self::IncompleteQuarterFrameCycle { missing_pieces } => {
                write!(
                    f,
                    "MTC 四分之一帧周期不完整，缺失分片: {:?}",
                    missing_pieces
                )
            }
        }
    }
}

impl std::error::Error for MtcChaseError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MtcChaseSnapshot {
    pub state: MtcChaseState,
    pub direction: MtcDirection,
    pub current_timecode: Option<SmpteTimecode>,
    pub last_raw_timecode: Option<SmpteTimecode>,
    pub received_pieces: BTreeSet<u8>,
    pub piece_histogram: BTreeMap<u8, u64>,
    pub consecutive_missed_frames: u32,
    pub completed_cycles: u32,
    pub full_message_count: u64,
    pub quarter_frame_count: u64,
    pub out_of_order_count: u64,
    pub loss_of_lock_count: u64,
}

#[derive(Debug, Clone)]
pub struct MtcChaseDecoder {
    config: MtcChaseConfig,
    state: MtcChaseState,
    direction: MtcDirection,
    current_timecode: Option<SmpteTimecode>,
    last_raw_timecode: Option<SmpteTimecode>,
    last_piece: Option<u8>,
    pending_nibbles: [u8; 8],
    received_pieces: BTreeSet<u8>,
    piece_histogram: BTreeMap<u8, u64>,
    consecutive_missed_frames: u32,
    completed_cycles: u32,
    full_message_count: u64,
    quarter_frame_count: u64,
    out_of_order_count: u64,
    loss_of_lock_count: u64,
}

impl MtcChaseDecoder {
    pub fn new(config: MtcChaseConfig) -> Result<Self, MtcChaseError> {
        config.validate()?;
        Ok(Self {
            config,
            state: MtcChaseState::Unlocked,
            direction: MtcDirection::Unknown,
            current_timecode: None,
            last_raw_timecode: None,
            last_piece: None,
            pending_nibbles: [0; 8],
            received_pieces: BTreeSet::new(),
            piece_histogram: BTreeMap::new(),
            consecutive_missed_frames: 0,
            completed_cycles: 0,
            full_message_count: 0,
            quarter_frame_count: 0,
            out_of_order_count: 0,
            loss_of_lock_count: 0,
        })
    }

    pub fn config(&self) -> &MtcChaseConfig {
        &self.config
    }

    pub fn state(&self) -> MtcChaseState {
        self.state
    }

    pub fn direction(&self) -> MtcDirection {
        self.direction
    }

    pub fn current_timecode(&self) -> Option<SmpteTimecode> {
        self.current_timecode
    }

    pub fn snapshot(&self) -> MtcChaseSnapshot {
        MtcChaseSnapshot {
            state: self.state,
            direction: self.direction,
            current_timecode: self.current_timecode,
            last_raw_timecode: self.last_raw_timecode,
            received_pieces: self.received_pieces.clone(),
            piece_histogram: self.piece_histogram.clone(),
            consecutive_missed_frames: self.consecutive_missed_frames,
            completed_cycles: self.completed_cycles,
            full_message_count: self.full_message_count,
            quarter_frame_count: self.quarter_frame_count,
            out_of_order_count: self.out_of_order_count,
            loss_of_lock_count: self.loss_of_lock_count,
        }
    }

    pub fn reset(&mut self) {
        self.state = MtcChaseState::Unlocked;
        self.direction = MtcDirection::Unknown;
        self.current_timecode = None;
        self.last_raw_timecode = None;
        self.last_piece = None;
        self.pending_nibbles = [0; 8];
        self.received_pieces.clear();
        self.piece_histogram.clear();
        self.consecutive_missed_frames = 0;
        self.completed_cycles = 0;
        self.full_message_count = 0;
        self.quarter_frame_count = 0;
        self.out_of_order_count = 0;
        self.loss_of_lock_count = 0;
    }

    pub fn ingest_quarter_frame(
        &mut self,
        status: u8,
        data: u8,
    ) -> Result<MtcChaseEvent, MtcChaseError> {
        if status != 0xF1 {
            return Err(MtcChaseError::InvalidStatusByte { status });
        }
        if data >= 0x80 {
            return Err(MtcChaseError::InvalidDataByte { byte: data });
        }
        let piece = (data >> 4) & 0x07;
        let value = data & 0x0F;
        self.validate_piece_value(piece, value)?;

        let detected_direction = self.update_sequence_tracking(piece);
        self.pending_nibbles[usize::from(piece)] = value;
        self.received_pieces.insert(piece);
        *self.piece_histogram.entry(piece).or_insert(0) += 1;
        self.quarter_frame_count += 1;
        self.consecutive_missed_frames = 0;

        if self.state == MtcChaseState::Unlocked
            || self.state == MtcChaseState::Located
            || self.state == MtcChaseState::LossOfLockFallback
        {
            self.state = MtcChaseState::Acquiring;
        }

        let cycle_complete = self.received_pieces.len() == 8
            && ((detected_direction == MtcDirection::Forward && piece == 7)
                || (detected_direction == MtcDirection::Reverse && piece == 0));

        if !cycle_complete {
            return Ok(MtcChaseEvent::QuarterFrameAccepted {
                piece,
                value,
                direction: detected_direction,
            });
        }

        let raw_timecode = self.assemble_timecode()?;
        let compensation = match detected_direction {
            MtcDirection::Forward => self.config.compensation_frames,
            MtcDirection::Reverse => -self.config.compensation_frames,
            MtcDirection::Unknown => 0,
        };
        let compensated_timecode = raw_timecode.offset_frames(compensation)?;

        self.last_raw_timecode = Some(raw_timecode);
        self.current_timecode = Some(compensated_timecode);
        self.received_pieces.clear();
        self.completed_cycles = self.completed_cycles.saturating_add(1);
        if self.completed_cycles >= self.config.lock_confirm_cycles {
            self.state = MtcChaseState::Locked;
        } else {
            self.state = MtcChaseState::Acquiring;
        }

        Ok(MtcChaseEvent::QuarterFrameAssembled {
            raw_timecode,
            compensated_timecode,
            direction: detected_direction,
            state: self.state,
        })
    }

    pub fn ingest_full_message(&mut self, sysex: &[u8]) -> Result<MtcChaseEvent, MtcChaseError> {
        if sysex.len() != 10 {
            return Err(MtcChaseError::InvalidFullMessageLength {
                actual: sysex.len(),
            });
        }
        if sysex[0] != 0xF0
            || sysex[1] != 0x7F
            || sysex[3] != 0x01
            || sysex[4] != 0x01
            || sysex[9] != 0xF7
        {
            return Err(MtcChaseError::InvalidFullMessageHeader);
        }
        let device_id = sysex[2];
        if device_id > 0x7F {
            return Err(MtcChaseError::InvalidDataByte { byte: device_id });
        }
        if let Some(configured) = self.config.accepted_device_id
            && device_id != 0x7F
            && device_id != configured
        {
            return Err(MtcChaseError::DeviceIdMismatch {
                configured,
                actual: device_id,
            });
        }

        let hr = sysex[5];
        let mn = sysex[6];
        let sc = sysex[7];
        let fr = sysex[8];
        if hr >= 0x80 {
            return Err(MtcChaseError::InvalidDataByte { byte: hr });
        }
        if mn >= 0x80 {
            return Err(MtcChaseError::InvalidDataByte { byte: mn });
        }
        if sc >= 0x80 {
            return Err(MtcChaseError::InvalidDataByte { byte: sc });
        }
        if fr >= 0x80 {
            return Err(MtcChaseError::InvalidDataByte { byte: fr });
        }

        let rate = SmpteFrameRate::from_code((hr >> 5) & 0x03)?;
        let hours = hr & 0x1F;
        let timecode = SmpteTimecode::new(hours, mn, sc, fr, rate)?;

        self.pending_nibbles = [0; 8];
        self.received_pieces.clear();
        self.last_piece = None;
        self.consecutive_missed_frames = 0;
        self.completed_cycles = 0;
        self.last_raw_timecode = Some(timecode);
        self.current_timecode = Some(timecode);
        self.state = MtcChaseState::Located;
        self.full_message_count += 1;

        Ok(MtcChaseEvent::FullMessageLocated {
            timecode,
            silent_locate: true,
        })
    }

    pub fn advance_missing_frame(&mut self) -> Result<Option<MtcChaseEvent>, MtcChaseError> {
        match self.state {
            MtcChaseState::Locked | MtcChaseState::Flywheeling => {
                self.consecutive_missed_frames = self.consecutive_missed_frames.saturating_add(1);
                let step = match self.direction {
                    MtcDirection::Reverse => -1,
                    MtcDirection::Forward | MtcDirection::Unknown => 1,
                };
                if let Some(current) = self.current_timecode {
                    self.current_timecode = Some(current.offset_frames(step)?);
                }
                if self.consecutive_missed_frames > self.config.flywheel_timeout_frames {
                    self.state = MtcChaseState::LossOfLockFallback;
                    self.completed_cycles = 0;
                    self.received_pieces.clear();
                    self.last_piece = None;
                    self.loss_of_lock_count += 1;
                    return Ok(Some(MtcChaseEvent::LossOfLock {
                        last_timecode: self.current_timecode,
                        missed_frames: self.consecutive_missed_frames,
                        reason: format!(
                            "连续缺失 {} 帧，超过飞轮超时阈值 {} 帧，已回退至失锁自由运行状态",
                            self.consecutive_missed_frames, self.config.flywheel_timeout_frames
                        ),
                    }));
                }
                if self.state == MtcChaseState::Locked {
                    self.state = MtcChaseState::Flywheeling;
                    let predicted = self.current_timecode.ok_or(MtcChaseError::InvalidConfig {
                        message: "锁定状态缺少当前时间码基准".to_string(),
                    })?;
                    return Ok(Some(MtcChaseEvent::FlywheelEntered {
                        predicted_timecode: predicted,
                        missed_frames: self.consecutive_missed_frames,
                    }));
                }
                let predicted = self.current_timecode.ok_or(MtcChaseError::InvalidConfig {
                    message: "飞轮状态缺少当前时间码基准".to_string(),
                })?;
                Ok(Some(MtcChaseEvent::FlywheelAdvanced {
                    predicted_timecode: predicted,
                    missed_frames: self.consecutive_missed_frames,
                }))
            }
            _ => Ok(None),
        }
    }

    pub fn assemble_timecode(&self) -> Result<SmpteTimecode, MtcChaseError> {
        if self.received_pieces.len() < 8 {
            let mut missing_pieces = Vec::new();
            for p in 0..8_u8 {
                if !self.received_pieces.contains(&p) {
                    missing_pieces.push(p);
                }
            }
            return Err(MtcChaseError::IncompleteQuarterFrameCycle { missing_pieces });
        }
        let frames = self.pending_nibbles[0] | ((self.pending_nibbles[1] & 0x01) << 4);
        let seconds = self.pending_nibbles[2] | ((self.pending_nibbles[3] & 0x03) << 4);
        let minutes = self.pending_nibbles[4] | ((self.pending_nibbles[5] & 0x03) << 4);
        let hours = self.pending_nibbles[6] | ((self.pending_nibbles[7] & 0x01) << 4);
        let rate_code = (self.pending_nibbles[7] >> 1) & 0x03;
        let rate = SmpteFrameRate::from_code(rate_code)?;
        SmpteTimecode::new(hours, minutes, seconds, frames, rate)
    }

    fn validate_piece_value(&self, piece: u8, value: u8) -> Result<(), MtcChaseError> {
        let valid = match piece {
            0 | 2 | 4 | 6 => value <= 0x0F,
            1 => value <= 0x01,
            3 | 5 => value <= 0x03,
            7 => (value & 0x08) == 0,
            _ => false,
        };
        if !valid {
            return Err(MtcChaseError::InvalidReservedBits { piece, value });
        }
        Ok(())
    }

    fn update_sequence_tracking(&mut self, piece: u8) -> MtcDirection {
        if let Some(prev) = self.last_piece {
            if prev.wrapping_add(1) % 8 == piece {
                if self.direction == MtcDirection::Reverse {
                    self.received_pieces.clear();
                    self.completed_cycles = 0;
                }
                self.direction = MtcDirection::Forward;
            } else if prev.wrapping_add(7) % 8 == piece {
                if self.direction == MtcDirection::Forward {
                    self.received_pieces.clear();
                    self.completed_cycles = 0;
                }
                self.direction = MtcDirection::Reverse;
            } else {
                self.out_of_order_count += 1;
                self.received_pieces.clear();
                self.completed_cycles = 0;
                self.direction = MtcDirection::Unknown;
            }
        }
        self.last_piece = Some(piece);
        self.direction
    }
}

pub fn encode_quarter_frames(timecode: SmpteTimecode) -> Result<[u8; 8], MtcChaseError> {
    timecode.validate()?;
    let p0 = timecode.frames & 0x0F;
    let p1 = (timecode.frames >> 4) & 0x01;
    let p2 = timecode.seconds & 0x0F;
    let p3 = (timecode.seconds >> 4) & 0x03;
    let p4 = timecode.minutes & 0x0F;
    let p5 = (timecode.minutes >> 4) & 0x03;
    let p6 = timecode.hours & 0x0F;
    let p7 = ((timecode.hours >> 4) & 0x01) | ((timecode.rate.code() & 0x03) << 1);
    Ok([
        p0,
        (1 << 4) | p1,
        (2 << 4) | p2,
        (3 << 4) | p3,
        (4 << 4) | p4,
        (5 << 4) | p5,
        (6 << 4) | p6,
        (7 << 4) | p7,
    ])
}

pub fn encode_full_message(
    timecode: SmpteTimecode,
    device_id: u8,
) -> Result<[u8; 10], MtcChaseError> {
    timecode.validate()?;
    if device_id > 0x7F {
        return Err(MtcChaseError::InvalidDeviceId { device_id });
    }
    let hr = ((timecode.rate.code() & 0x03) << 5) | (timecode.hours & 0x1F);
    Ok([
        0xF0,
        0x7F,
        device_id,
        0x01,
        0x01,
        hr,
        timecode.minutes,
        timecode.seconds,
        timecode.frames,
        0xF7,
    ])
}

#[cfg(test)]
mod tests;
