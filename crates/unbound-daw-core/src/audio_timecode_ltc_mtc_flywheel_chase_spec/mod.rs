use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const LTC_SYNC_FORWARD: u16 = 0xBFFC;
const LTC_SYNC_REVERSE: u16 = 0x3FFD;
const LTC_FRAME_BITS: usize = 80;
const LTC_SHIFT_MASK: u128 = (1u128 << LTC_FRAME_BITS) - 1;
const DF_FRAMES_PER_10_MIN: u64 = 17982;
const DF_FRAMES_PER_MIN: u64 = 1798;
const DF_FRAMES_PER_DAY: u64 = 2_589_408;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SmpteFrameRate {
    Fps23_976,
    Fps24,
    Fps25,
    Fps29_97Nd,
    Fps29_97Df,
    Fps30,
}

impl SmpteFrameRate {
    pub fn nominal_fps(self) -> u8 {
        match self {
            Self::Fps23_976 | Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps29_97Nd | Self::Fps29_97Df | Self::Fps30 => 30,
        }
    }

    pub fn exact_rational(self) -> (u64, u64) {
        match self {
            Self::Fps23_976 => (24_000, 1_001),
            Self::Fps24 => (24, 1),
            Self::Fps25 => (25, 1),
            Self::Fps29_97Nd | Self::Fps29_97Df => (30_000, 1_001),
            Self::Fps30 => (30, 1),
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps29_97Df)
    }

    pub fn mtc_rate_bits(self) -> u8 {
        match self {
            Self::Fps23_976 | Self::Fps24 => 0,
            Self::Fps25 => 1,
            Self::Fps29_97Df => 2,
            Self::Fps29_97Nd | Self::Fps30 => 3,
        }
    }

    pub fn from_mtc_rate_bits(bits: u8) -> Result<Self, TimecodeError> {
        match bits & 0b11 {
            0 => Ok(Self::Fps24),
            1 => Ok(Self::Fps25),
            2 => Ok(Self::Fps29_97Df),
            3 => Ok(Self::Fps30),
            _ => Err(TimecodeError::InvalidMtcRateBits(bits)),
        }
    }

    pub fn frames_per_day(self) -> u64 {
        if self.is_drop_frame() {
            DF_FRAMES_PER_DAY
        } else {
            86_400 * u64::from(self.nominal_fps())
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Fps23_976 => "23.976",
            Self::Fps24 => "24",
            Self::Fps25 => "25",
            Self::Fps29_97Nd => "29.97ND",
            Self::Fps29_97Df => "29.97DF",
            Self::Fps30 => "30",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimecodeError {
    InvalidHours(u8),
    InvalidMinutes(u8),
    InvalidSeconds(u8),
    InvalidFrames {
        frames: u8,
        nominal_fps: u8,
    },
    DroppedFrameIllegal {
        hours: u8,
        minutes: u8,
        frames: u8,
    },
    InvalidSampleRate(u32),
    InvalidMtcPiece(u8),
    InvalidMtcNibble(u8),
    InvalidMtcRateBits(u8),
    RateMismatch {
        expected: SmpteFrameRate,
        actual: SmpteFrameRate,
    },
    ArithmeticOverflow,
    InvalidDecoderConfig(String),
    InvalidTransition(u32),
    InvalidChaseConfig(String),
}

impl fmt::Display for TimecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidHours(v) => write!(f, "小时字段越界：{v}，允许范围为 0..24"),
            Self::InvalidMinutes(v) => write!(f, "分钟字段越界：{v}，允许范围为 0..60"),
            Self::InvalidSeconds(v) => write!(f, "秒字段越界：{v}，允许范围为 0..60"),
            Self::InvalidFrames {
                frames,
                nominal_fps,
            } => write!(f, "帧字段越界：{frames}，标称帧率上限为 {nominal_fps}"),
            Self::DroppedFrameIllegal {
                hours,
                minutes,
                frames,
            } => write!(
                f,
                "29.97DF 丢帧率在非整十分钟禁止出现第 {frames:02} 帧（{hours:02}:{minutes:02}:00;{frames:02}）"
            ),
            Self::InvalidSampleRate(sr) => write!(f, "无效采样率：{sr} Hz"),
            Self::InvalidMtcPiece(p) => write!(f, "MTC 四分之一帧序号越界：{p}，允许范围为 0..=7"),
            Self::InvalidMtcNibble(n) => write!(f, "MTC 半字节数据越界：{n}，允许范围为 0..=15"),
            Self::InvalidMtcRateBits(b) => write!(f, "MTC 帧率编码无效：{b}"),
            Self::RateMismatch { expected, actual } => write!(
                f,
                "时间码帧率不匹配：期望 {}，实际 {}",
                expected.label(),
                actual.label()
            ),
            Self::ArithmeticOverflow => write!(f, "时间码与采样点换算发生数值溢出"),
            Self::InvalidDecoderConfig(msg) => write!(f, "LTC 解码器配置无效：{msg}"),
            Self::InvalidTransition(delta) => write!(f, "LTC 双相标记跳变间隔异常：{delta} 采样点"),
            Self::InvalidChaseConfig(msg) => write!(f, "追随锁定配置无效：{msg}"),
        }
    }
}

impl std::error::Error for TimecodeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SmpteTimecode {
    pub rate: SmpteFrameRate,
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
}

impl SmpteTimecode {
    pub fn new(
        rate: SmpteFrameRate,
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
    ) -> Result<Self, TimecodeError> {
        let tc = Self {
            rate,
            hours,
            minutes,
            seconds,
            frames,
        };
        tc.validate()?;
        Ok(tc)
    }

    pub fn validate(&self) -> Result<(), TimecodeError> {
        if self.hours >= 24 {
            return Err(TimecodeError::InvalidHours(self.hours));
        }
        if self.minutes >= 60 {
            return Err(TimecodeError::InvalidMinutes(self.minutes));
        }
        if self.seconds >= 60 {
            return Err(TimecodeError::InvalidSeconds(self.seconds));
        }
        let nominal = self.rate.nominal_fps();
        if self.frames >= nominal {
            return Err(TimecodeError::InvalidFrames {
                frames: self.frames,
                nominal_fps: nominal,
            });
        }
        if self.rate.is_drop_frame()
            && self.seconds == 0
            && self.minutes % 10 != 0
            && self.frames < 2
        {
            return Err(TimecodeError::DroppedFrameIllegal {
                hours: self.hours,
                minutes: self.minutes,
                frames: self.frames,
            });
        }
        Ok(())
    }

    pub fn to_frame_index(&self) -> Result<u64, TimecodeError> {
        self.validate()?;
        let h = u64::from(self.hours);
        let m = u64::from(self.minutes);
        let s = u64::from(self.seconds);
        let f = u64::from(self.frames);
        let nominal = u64::from(self.rate.nominal_fps());
        let total_minutes = h * 60 + m;
        let base_frames = total_minutes * 60 * nominal + s * nominal + f;
        if self.rate.is_drop_frame() {
            let dropped = 2 * (total_minutes - total_minutes / 10);
            Ok(base_frames - dropped)
        } else {
            Ok(base_frames)
        }
    }

    pub fn from_frame_index(rate: SmpteFrameRate, frame_index: u64) -> Result<Self, TimecodeError> {
        let wrapped = frame_index % rate.frames_per_day();
        if rate.is_drop_frame() {
            let d = wrapped / DF_FRAMES_PER_10_MIN;
            let rem = wrapped % DF_FRAMES_PER_10_MIN;
            let adjusted = if rem < 2 {
                wrapped + 18 * d
            } else {
                wrapped + 18 * d + 2 * ((rem - 2) / DF_FRAMES_PER_MIN)
            };
            let frames = (adjusted % 30) as u8;
            let seconds = ((adjusted / 30) % 60) as u8;
            let minutes = ((adjusted / 1_800) % 60) as u8;
            let hours = ((adjusted / 108_000) % 24) as u8;
            Self::new(rate, hours, minutes, seconds, frames)
        } else {
            let nominal = u64::from(rate.nominal_fps());
            let frames = (wrapped % nominal) as u8;
            let total_seconds = wrapped / nominal;
            let seconds = (total_seconds % 60) as u8;
            let minutes = ((total_seconds / 60) % 60) as u8;
            let hours = ((total_seconds / 3_600) % 24) as u8;
            Self::new(rate, hours, minutes, seconds, frames)
        }
    }

    pub fn to_sample_pos(&self, sample_rate_hz: u32) -> Result<u64, TimecodeError> {
        let frame_index = self.to_frame_index()?;
        frame_to_sample(self.rate, frame_index, sample_rate_hz)
    }

    pub fn from_sample_pos(
        rate: SmpteFrameRate,
        sample_pos: u64,
        sample_rate_hz: u32,
    ) -> Result<Self, TimecodeError> {
        let frame_index = sample_to_frame(rate, sample_pos, sample_rate_hz)?;
        Self::from_frame_index(rate, frame_index)
    }

    pub fn format_smpte(&self) -> String {
        let sep = if self.rate.is_drop_frame() { ';' } else { ':' };
        format!(
            "{:02}:{:02}:{:02}{}{:02}",
            self.hours, self.minutes, self.seconds, sep, self.frames
        )
    }
}

pub fn frame_to_sample(
    rate: SmpteFrameRate,
    frame_index: u64,
    sample_rate_hz: u32,
) -> Result<u64, TimecodeError> {
    if sample_rate_hz == 0 {
        return Err(TimecodeError::InvalidSampleRate(sample_rate_hz));
    }
    let (num, den) = rate.exact_rational();
    let numerator = u128::from(frame_index)
        .checked_mul(u128::from(sample_rate_hz))
        .and_then(|v| v.checked_mul(u128::from(den)))
        .ok_or(TimecodeError::ArithmeticOverflow)?;
    let num128 = u128::from(num);
    let rounded = numerator
        .checked_add(num128 - 1)
        .ok_or(TimecodeError::ArithmeticOverflow)?
        / num128;
    u64::try_from(rounded).map_err(|_| TimecodeError::ArithmeticOverflow)
}

pub fn sample_to_frame(
    rate: SmpteFrameRate,
    sample_pos: u64,
    sample_rate_hz: u32,
) -> Result<u64, TimecodeError> {
    if sample_rate_hz == 0 {
        return Err(TimecodeError::InvalidSampleRate(sample_rate_hz));
    }
    let (num, den) = rate.exact_rational();
    let numerator = u128::from(sample_pos)
        .checked_mul(u128::from(num))
        .ok_or(TimecodeError::ArithmeticOverflow)?;
    let denominator = u128::from(sample_rate_hz)
        .checked_mul(u128::from(den))
        .ok_or(TimecodeError::ArithmeticOverflow)?;
    u64::try_from(numerator / denominator).map_err(|_| TimecodeError::ArithmeticOverflow)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MtcQuarterFrame {
    pub piece: u8,
    pub nibble: u8,
}

impl MtcQuarterFrame {
    pub fn new(piece: u8, nibble: u8) -> Result<Self, TimecodeError> {
        if piece > 7 {
            return Err(TimecodeError::InvalidMtcPiece(piece));
        }
        if nibble > 0x0F {
            return Err(TimecodeError::InvalidMtcNibble(nibble));
        }
        Ok(Self { piece, nibble })
    }

    pub fn from_data_byte(data: u8) -> Self {
        Self {
            piece: (data >> 4) & 0x07,
            nibble: data & 0x0F,
        }
    }

    pub fn to_data_byte(self) -> u8 {
        ((self.piece & 0x07) << 4) | (self.nibble & 0x0F)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MtcAssemblyResult {
    Incomplete {
        received_mask: u8,
    },
    Completed(SmpteTimecode),
    SequenceReset {
        expected_piece: u8,
        actual_piece: u8,
        reason: String,
    },
}

#[derive(Debug, Clone)]
pub struct MtcAssembler {
    nibbles: [u8; 8],
    received_mask: u8,
    last_piece: Option<u8>,
    reverse: bool,
    compensate_two_frame_offset: bool,
    completed_count: u64,
    reset_count: u64,
}

impl MtcAssembler {
    pub fn new(compensate_two_frame_offset: bool) -> Self {
        Self {
            nibbles: [0; 8],
            received_mask: 0,
            last_piece: None,
            reverse: false,
            compensate_two_frame_offset,
            completed_count: 0,
            reset_count: 0,
        }
    }

    pub fn reset(&mut self) {
        self.nibbles = [0; 8];
        self.received_mask = 0;
        self.last_piece = None;
        self.reverse = false;
    }

    pub fn completed_count(&self) -> u64 {
        self.completed_count
    }

    pub fn reset_count(&self) -> u64 {
        self.reset_count
    }

    pub fn push_quarter_frame(
        &mut self,
        qf: MtcQuarterFrame,
    ) -> Result<MtcAssemblyResult, TimecodeError> {
        let piece = qf.piece;
        if piece > 7 {
            return Err(TimecodeError::InvalidMtcPiece(piece));
        }
        if qf.nibble > 0x0F {
            return Err(TimecodeError::InvalidMtcNibble(qf.nibble));
        }

        if let Some(prev) = self.last_piece {
            let expected_fwd = (prev + 1) & 0x07;
            let expected_rev = (prev + 7) & 0x07;
            if piece == expected_fwd {
                if self.reverse {
                    self.received_mask = 0;
                    self.reverse = false;
                }
            } else if piece == expected_rev {
                if !self.reverse && self.received_mask.count_ones() > 1 {
                    self.received_mask = 0;
                }
                self.reverse = true;
            } else {
                self.reset_count += 1;
                self.reset();
                self.nibbles[usize::from(piece)] = qf.nibble;
                self.received_mask = 1u8 << piece;
                self.last_piece = Some(piece);
                return Ok(MtcAssemblyResult::SequenceReset {
                    expected_piece: expected_fwd,
                    actual_piece: piece,
                    reason: format!(
                        "MTC 四分之一帧跳序：期望分片 {expected_fwd}，收到分片 {piece}"
                    ),
                });
            }
        }

        self.nibbles[usize::from(piece)] = qf.nibble;
        self.received_mask |= 1u8 << piece;
        self.last_piece = Some(piece);

        let complete_trigger = if self.reverse { 0 } else { 7 };
        if self.received_mask == 0xFF && piece == complete_trigger {
            let frames = (self.nibbles[0] & 0x0F) | ((self.nibbles[1] & 0x01) << 4);
            let seconds = (self.nibbles[2] & 0x0F) | ((self.nibbles[3] & 0x03) << 4);
            let minutes = (self.nibbles[4] & 0x0F) | ((self.nibbles[5] & 0x03) << 4);
            let hours = (self.nibbles[6] & 0x0F) | ((self.nibbles[7] & 0x01) << 4);
            let rate = SmpteFrameRate::from_mtc_rate_bits((self.nibbles[7] >> 1) & 0x03)?;
            let raw_tc = SmpteTimecode::new(rate, hours, minutes, seconds, frames)?;
            let final_tc = if self.compensate_two_frame_offset && !self.reverse {
                let idx = raw_tc.to_frame_index()?;
                SmpteTimecode::from_frame_index(rate, idx + 2)?
            } else {
                raw_tc
            };
            self.received_mask = 0;
            self.completed_count += 1;
            Ok(MtcAssemblyResult::Completed(final_tc))
        } else {
            Ok(MtcAssemblyResult::Incomplete {
                received_mask: self.received_mask,
            })
        }
    }
}

pub fn encode_mtc_quarter_frames(tc: SmpteTimecode) -> Result<[MtcQuarterFrame; 8], TimecodeError> {
    tc.validate()?;
    let rate_bits = tc.rate.mtc_rate_bits();
    Ok([
        MtcQuarterFrame::new(0, tc.frames & 0x0F)?,
        MtcQuarterFrame::new(1, (tc.frames >> 4) & 0x01)?,
        MtcQuarterFrame::new(2, tc.seconds & 0x0F)?,
        MtcQuarterFrame::new(3, (tc.seconds >> 4) & 0x03)?,
        MtcQuarterFrame::new(4, tc.minutes & 0x0F)?,
        MtcQuarterFrame::new(5, (tc.minutes >> 4) & 0x03)?,
        MtcQuarterFrame::new(6, tc.hours & 0x0F)?,
        MtcQuarterFrame::new(7, ((tc.hours >> 4) & 0x01) | ((rate_bits & 0x03) << 1))?,
    ])
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LtcDecoderConfig {
    pub sample_rate_hz: u32,
    pub rate: SmpteFrameRate,
    pub tolerance_ratio: f64,
}

impl LtcDecoderConfig {
    pub fn validate(&self) -> Result<(), TimecodeError> {
        if self.sample_rate_hz < 8_000 {
            return Err(TimecodeError::InvalidDecoderConfig(
                "采样率低于 8000 Hz，无法可靠解码 LTC".to_string(),
            ));
        }
        if !(0.05..=0.45).contains(&self.tolerance_ratio) {
            return Err(TimecodeError::InvalidDecoderConfig(
                "半位周期容差比例必须位于 0.05..=0.45 区间".to_string(),
            ));
        }
        Ok(())
    }

    pub fn nominal_bit_period_samples(&self) -> f64 {
        let (num, den) = self.rate.exact_rational();
        let bits_per_sec = (num as f64 / den as f64) * (LTC_FRAME_BITS as f64);
        self.sample_rate_hz as f64 / bits_per_sec
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LtcFrameData {
    pub timecode: SmpteTimecode,
    pub user_bits: [u8; 8],
    pub drop_frame_flag: bool,
    pub color_frame_flag: bool,
    pub reverse: bool,
}

#[derive(Debug, Clone)]
pub struct LtcBiphaseDecoder {
    config: LtcDecoderConfig,
    shift_reg: u128,
    bits_seen: u64,
    half_pending: bool,
    decoded_frames: u64,
    invalid_transitions: u64,
    sync_errors: u64,
}

impl LtcBiphaseDecoder {
    pub fn new(config: LtcDecoderConfig) -> Result<Self, TimecodeError> {
        config.validate()?;
        Ok(Self {
            config,
            shift_reg: 0,
            bits_seen: 0,
            half_pending: false,
            decoded_frames: 0,
            invalid_transitions: 0,
            sync_errors: 0,
        })
    }

    pub fn decoded_frames(&self) -> u64 {
        self.decoded_frames
    }

    pub fn invalid_transitions(&self) -> u64 {
        self.invalid_transitions
    }

    pub fn sync_errors(&self) -> u64 {
        self.sync_errors
    }

    pub fn push_transition(
        &mut self,
        delta_samples: u32,
    ) -> Result<Option<LtcFrameData>, TimecodeError> {
        let bit_period = self.config.nominal_bit_period_samples();
        let tol = self.config.tolerance_ratio;
        let short_min = bit_period * (0.5 - tol);
        let short_max = bit_period * 0.75;
        let long_max = bit_period * (1.0 + tol);
        let delta = f64::from(delta_samples);

        if delta < short_min || delta > long_max {
            self.half_pending = false;
            self.invalid_transitions += 1;
            return Err(TimecodeError::InvalidTransition(delta_samples));
        }

        if delta <= short_max {
            if self.half_pending {
                self.half_pending = false;
                self.push_bit(true)
            } else {
                self.half_pending = true;
                Ok(None)
            }
        } else if self.half_pending {
            self.half_pending = false;
            self.invalid_transitions += 1;
            self.sync_errors += 1;
            Err(TimecodeError::InvalidTransition(delta_samples))
        } else {
            self.push_bit(false)
        }
    }

    pub fn push_bit(&mut self, bit: bool) -> Result<Option<LtcFrameData>, TimecodeError> {
        let incoming = if bit {
            1u128 << (LTC_FRAME_BITS - 1)
        } else {
            0
        };
        self.shift_reg = ((self.shift_reg >> 1) | incoming) & LTC_SHIFT_MASK;
        self.bits_seen += 1;
        if self.bits_seen < LTC_FRAME_BITS as u64 {
            return Ok(None);
        }

        let fwd_sync = ((self.shift_reg >> 64) & 0xFFFF) as u16;
        if fwd_sync == LTC_SYNC_FORWARD {
            let decoded = self.decode_shift_register(false)?;
            self.decoded_frames += 1;
            self.bits_seen = 0;
            return Ok(Some(decoded));
        }

        let rev_sync = (self.shift_reg & 0xFFFF) as u16;
        if rev_sync == LTC_SYNC_REVERSE {
            let reversed = reverse_80_bits(self.shift_reg);
            let decoded = decode_ltc_word(self.config.rate, reversed, true)?;
            self.decoded_frames += 1;
            self.bits_seen = 0;
            return Ok(Some(decoded));
        }

        Ok(None)
    }

    fn decode_shift_register(&self, reverse: bool) -> Result<LtcFrameData, TimecodeError> {
        decode_ltc_word(self.config.rate, self.shift_reg, reverse)
    }
}

pub fn encode_ltc_frame_bits(frame: &LtcFrameData) -> Result<u128, TimecodeError> {
    frame.timecode.validate()?;
    let mut word = 0u128;
    let f_units = frame.timecode.frames % 10;
    let f_tens = frame.timecode.frames / 10;
    let s_units = frame.timecode.seconds % 10;
    let s_tens = frame.timecode.seconds / 10;
    let m_units = frame.timecode.minutes % 10;
    let m_tens = frame.timecode.minutes / 10;
    let h_units = frame.timecode.hours % 10;
    let h_tens = frame.timecode.hours / 10;

    word |= u128::from(f_units & 0x0F);
    word |= u128::from(frame.user_bits[0] & 0x0F) << 4;
    word |= u128::from(f_tens & 0x03) << 8;
    if frame.drop_frame_flag || frame.timecode.rate.is_drop_frame() {
        word |= 1u128 << 10;
    }
    if frame.color_frame_flag {
        word |= 1u128 << 11;
    }
    word |= u128::from(frame.user_bits[1] & 0x0F) << 12;
    word |= u128::from(s_units & 0x0F) << 16;
    word |= u128::from(frame.user_bits[2] & 0x0F) << 20;
    word |= u128::from(s_tens & 0x07) << 24;
    word |= u128::from(frame.user_bits[3] & 0x0F) << 28;
    word |= u128::from(m_units & 0x0F) << 32;
    word |= u128::from(frame.user_bits[4] & 0x0F) << 36;
    word |= u128::from(m_tens & 0x07) << 40;
    word |= u128::from(frame.user_bits[5] & 0x0F) << 44;
    word |= u128::from(h_units & 0x0F) << 48;
    word |= u128::from(frame.user_bits[6] & 0x0F) << 52;
    word |= u128::from(h_tens & 0x03) << 56;
    word |= u128::from(frame.user_bits[7] & 0x0F) << 60;
    word |= u128::from(LTC_SYNC_FORWARD) << 64;

    if frame.reverse {
        Ok(reverse_80_bits(word))
    } else {
        Ok(word)
    }
}

fn reverse_80_bits(word: u128) -> u128 {
    let mut out = 0u128;
    for i in 0..LTC_FRAME_BITS {
        if ((word >> i) & 1) != 0 {
            out |= 1u128 << (LTC_FRAME_BITS - 1 - i);
        }
    }
    out
}

fn decode_ltc_word(
    base_rate: SmpteFrameRate,
    word: u128,
    reverse: bool,
) -> Result<LtcFrameData, TimecodeError> {
    let f_units = (word & 0x0F) as u8;
    let f_tens = ((word >> 8) & 0x03) as u8;
    let drop_frame_flag = ((word >> 10) & 1) != 0;
    let color_frame_flag = ((word >> 11) & 1) != 0;
    let s_units = ((word >> 16) & 0x0F) as u8;
    let s_tens = ((word >> 24) & 0x07) as u8;
    let m_units = ((word >> 32) & 0x0F) as u8;
    let m_tens = ((word >> 40) & 0x07) as u8;
    let h_units = ((word >> 48) & 0x0F) as u8;
    let h_tens = ((word >> 56) & 0x03) as u8;

    let user_bits = [
        ((word >> 4) & 0x0F) as u8,
        ((word >> 12) & 0x0F) as u8,
        ((word >> 20) & 0x0F) as u8,
        ((word >> 28) & 0x0F) as u8,
        ((word >> 36) & 0x0F) as u8,
        ((word >> 44) & 0x0F) as u8,
        ((word >> 52) & 0x0F) as u8,
        ((word >> 60) & 0x0F) as u8,
    ];

    let effective_rate = if drop_frame_flag && base_rate.nominal_fps() == 30 {
        SmpteFrameRate::Fps29_97Df
    } else {
        base_rate
    };
    let tc = SmpteTimecode::new(
        effective_rate,
        h_tens * 10 + h_units,
        m_tens * 10 + m_units,
        s_tens * 10 + s_units,
        f_tens * 10 + f_units,
    )?;

    Ok(LtcFrameData {
        timecode: tc,
        user_bits,
        drop_frame_flag,
        color_frame_flag,
        reverse,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChaseSourceKind {
    Ltc,
    Mtc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChaseLockState {
    Idle,
    Acquiring,
    Locked,
    Flywheel,
    Relocking,
    Unlocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChaseSyncConfig {
    pub rate: SmpteFrameRate,
    pub sample_rate_hz: u32,
    pub flywheel_frames: u32,
    pub relock_tolerance_frames: u32,
    pub lock_confirm_frames: u32,
}

impl ChaseSyncConfig {
    pub fn validate(&self) -> Result<(), TimecodeError> {
        if self.sample_rate_hz == 0 {
            return Err(TimecodeError::InvalidSampleRate(self.sample_rate_hz));
        }
        if self.lock_confirm_frames == 0 {
            return Err(TimecodeError::InvalidChaseConfig(
                "锁定确认帧数必须大于 0".to_string(),
            ));
        }
        if self.relock_tolerance_frames == 0 {
            return Err(TimecodeError::InvalidChaseConfig(
                "重锁容差帧数必须大于 0".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChaseAction {
    HoldIdle,
    WaitLock {
        consecutive_frames: u32,
    },
    TrackNominal {
        frame_index: u64,
        sample_pos: u64,
    },
    SlewTrim {
        target_frame: u64,
        error_frames: i64,
    },
    FlywheelAdvance {
        extrapolated_frame: u64,
        missing_frames: u32,
        remaining_frames: u32,
    },
    LocateAndRelock {
        target_frame: u64,
        target_sample: u64,
        error_frames: i64,
    },
    DropUnlock {
        missing_frames: u32,
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChaseDiagnostics {
    pub state: ChaseLockState,
    pub current_frame: Option<u64>,
    pub consecutive_valid_frames: u32,
    pub missing_frames: u32,
    pub observed_sources: BTreeSet<ChaseSourceKind>,
    pub state_transitions: BTreeMap<ChaseLockState, u64>,
    pub total_relocks: u64,
    pub total_unlocks: u64,
    pub last_message: String,
}

#[derive(Debug, Clone)]
pub struct ChaseSyncEngine {
    config: ChaseSyncConfig,
    state: ChaseLockState,
    current_frame: Option<u64>,
    consecutive_valid_frames: u32,
    missing_frames: u32,
    observed_sources: BTreeSet<ChaseSourceKind>,
    state_transitions: BTreeMap<ChaseLockState, u64>,
    total_relocks: u64,
    total_unlocks: u64,
    last_message: String,
}

impl ChaseSyncEngine {
    pub fn new(config: ChaseSyncConfig) -> Result<Self, TimecodeError> {
        config.validate()?;
        let mut transitions = BTreeMap::new();
        transitions.insert(ChaseLockState::Idle, 1);
        Ok(Self {
            config,
            state: ChaseLockState::Idle,
            current_frame: None,
            consecutive_valid_frames: 0,
            missing_frames: 0,
            observed_sources: BTreeSet::new(),
            state_transitions: transitions,
            total_relocks: 0,
            total_unlocks: 0,
            last_message: "追随同步引擎已初始化，等待外部时间码".to_string(),
        })
    }

    pub fn reset(&mut self) {
        self.state = ChaseLockState::Idle;
        self.current_frame = None;
        self.consecutive_valid_frames = 0;
        self.missing_frames = 0;
        self.observed_sources.clear();
        self.state_transitions.clear();
        self.state_transitions.insert(ChaseLockState::Idle, 1);
        self.total_relocks = 0;
        self.total_unlocks = 0;
        self.last_message = "追随同步引擎已复位".to_string();
    }

    pub fn snapshot(&self) -> ChaseDiagnostics {
        ChaseDiagnostics {
            state: self.state,
            current_frame: self.current_frame,
            consecutive_valid_frames: self.consecutive_valid_frames,
            missing_frames: self.missing_frames,
            observed_sources: self.observed_sources.clone(),
            state_transitions: self.state_transitions.clone(),
            total_relocks: self.total_relocks,
            total_unlocks: self.total_unlocks,
            last_message: self.last_message.clone(),
        }
    }

    pub fn on_external_timecode(
        &mut self,
        source: ChaseSourceKind,
        tc: SmpteTimecode,
    ) -> Result<ChaseAction, TimecodeError> {
        if tc.rate != self.config.rate {
            return Err(TimecodeError::RateMismatch {
                expected: self.config.rate,
                actual: tc.rate,
            });
        }
        let target_frame = tc.to_frame_index()?;
        let target_sample =
            frame_to_sample(self.config.rate, target_frame, self.config.sample_rate_hz)?;
        self.observed_sources.insert(source);
        self.missing_frames = 0;

        match self.state {
            ChaseLockState::Idle | ChaseLockState::Unlocked => {
                self.current_frame = Some(target_frame);
                self.consecutive_valid_frames = 1;
                if self.consecutive_valid_frames >= self.config.lock_confirm_frames {
                    self.transition_to(
                        ChaseLockState::Locked,
                        "收到首帧外部时间码并直接完成锁定".to_string(),
                    );
                    Ok(ChaseAction::TrackNominal {
                        frame_index: target_frame,
                        sample_pos: target_sample,
                    })
                } else {
                    self.transition_to(
                        ChaseLockState::Acquiring,
                        "收到外部时间码，进入锁定确认阶段".to_string(),
                    );
                    Ok(ChaseAction::WaitLock {
                        consecutive_frames: self.consecutive_valid_frames,
                    })
                }
            }
            ChaseLockState::Acquiring | ChaseLockState::Relocking => {
                let expected = self
                    .current_frame
                    .map(|f| (f + 1) % self.config.rate.frames_per_day())
                    .unwrap_or(target_frame);
                if target_frame == expected {
                    self.consecutive_valid_frames += 1;
                } else {
                    self.consecutive_valid_frames = 1;
                }
                self.current_frame = Some(target_frame);
                if self.consecutive_valid_frames >= self.config.lock_confirm_frames {
                    self.transition_to(
                        ChaseLockState::Locked,
                        "连续时间码校验通过，已锁定外部时钟".to_string(),
                    );
                    Ok(ChaseAction::TrackNominal {
                        frame_index: target_frame,
                        sample_pos: target_sample,
                    })
                } else {
                    Ok(ChaseAction::WaitLock {
                        consecutive_frames: self.consecutive_valid_frames,
                    })
                }
            }
            ChaseLockState::Locked | ChaseLockState::Flywheel => {
                let expected = self
                    .current_frame
                    .map(|f| (f + 1) % self.config.rate.frames_per_day())
                    .unwrap_or(target_frame);
                let error_frames = target_frame as i64 - expected as i64;
                let abs_error = error_frames.unsigned_abs();
                self.current_frame = Some(target_frame);

                if abs_error == 0 {
                    if self.state != ChaseLockState::Locked {
                        self.transition_to(
                            ChaseLockState::Locked,
                            "外部时间码恢复且相位一致，重新回到锁定态".to_string(),
                        );
                    }
                    self.consecutive_valid_frames += 1;
                    Ok(ChaseAction::TrackNominal {
                        frame_index: target_frame,
                        sample_pos: target_sample,
                    })
                } else if abs_error <= u64::from(self.config.relock_tolerance_frames) {
                    if self.state != ChaseLockState::Locked {
                        self.transition_to(
                            ChaseLockState::Locked,
                            "外部时间码恢复且误差在容差内，平滑微调追随".to_string(),
                        );
                    }
                    self.consecutive_valid_frames += 1;
                    Ok(ChaseAction::SlewTrim {
                        target_frame,
                        error_frames,
                    })
                } else {
                    self.total_relocks += 1;
                    self.consecutive_valid_frames = 1;
                    self.transition_to(
                        ChaseLockState::Relocking,
                        format!("时间码跳变误差 {error_frames} 帧超出阈值，触发重锁定位"),
                    );
                    Ok(ChaseAction::LocateAndRelock {
                        target_frame,
                        target_sample,
                        error_frames,
                    })
                }
            }
        }
    }

    pub fn on_dropout_frame(&mut self) -> Result<ChaseAction, TimecodeError> {
        match self.state {
            ChaseLockState::Idle => Ok(ChaseAction::HoldIdle),
            ChaseLockState::Unlocked => Ok(ChaseAction::DropUnlock {
                missing_frames: self.missing_frames,
                reason: "当前处于失锁状态，等待外部时间码重新到达".to_string(),
            }),
            ChaseLockState::Acquiring | ChaseLockState::Relocking => {
                self.consecutive_valid_frames = 0;
                self.missing_frames += 1;
                self.total_unlocks += 1;
                self.transition_to(
                    ChaseLockState::Unlocked,
                    "锁定确认阶段发生掉帧，退回失锁状态".to_string(),
                );
                Ok(ChaseAction::DropUnlock {
                    missing_frames: self.missing_frames,
                    reason: "锁定确认期间丢失时间码".to_string(),
                })
            }
            ChaseLockState::Locked | ChaseLockState::Flywheel => {
                self.missing_frames += 1;
                let base_frame = self.current_frame.unwrap_or(0);
                let extrapolated = (base_frame + 1) % self.config.rate.frames_per_day();
                self.current_frame = Some(extrapolated);

                if self.missing_frames <= self.config.flywheel_frames {
                    if self.state != ChaseLockState::Flywheel {
                        self.transition_to(
                            ChaseLockState::Flywheel,
                            "外部时间码掉帧，进入飞轮惯性保持".to_string(),
                        );
                    }
                    let remaining = self.config.flywheel_frames - self.missing_frames;
                    Ok(ChaseAction::FlywheelAdvance {
                        extrapolated_frame: extrapolated,
                        missing_frames: self.missing_frames,
                        remaining_frames: remaining,
                    })
                } else {
                    self.total_unlocks += 1;
                    self.consecutive_valid_frames = 0;
                    self.transition_to(
                        ChaseLockState::Unlocked,
                        "飞轮保持帧数耗尽，解除锁定等待重锁".to_string(),
                    );
                    Ok(ChaseAction::DropUnlock {
                        missing_frames: self.missing_frames,
                        reason: format!(
                            "连续掉帧达到 {} 帧，超过飞轮上限 {} 帧",
                            self.missing_frames, self.config.flywheel_frames
                        ),
                    })
                }
            }
        }
    }

    fn transition_to(&mut self, next: ChaseLockState, message: String) {
        self.state = next;
        *self.state_transitions.entry(next).or_insert(0) += 1;
        self.last_message = message;
    }
}

#[cfg(test)]
mod tests;
