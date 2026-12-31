use std::error::Error;
use std::fmt;

const MAX_HOURS: u8 = 23;
const MAX_MINUTES: u8 = 59;
const MAX_SECONDS: u8 = 59;
const SAMPLE_RATE_MIN_HZ: u32 = 8_000;
const SAMPLE_RATE_MAX_HZ: u32 = 384_000;
const MAX_SLEW_PPM_LIMIT: f64 = 50_000.0;
const LTC_SYNC_WORD_FORWARD: u16 = 0xBFFC;
const LTC_SYNC_SHIFT: u32 = 64;
const MTC_PIECE_COUNT: usize = 8;
const MTC_DATA_BYTE_LIMIT: u8 = 0x80;
const DROP_FRAMES_PER_MINUTE: u64 = 2;
const TEN_MINUTES_IN_MINUTES: u64 = 10;
const DROP_FRAMES_PER_TEN_MINUTES: u64 = DROP_FRAMES_PER_MINUTE * 9;
const SECONDS_PER_MINUTE: u64 = 60;
const MINUTES_PER_HOUR: u64 = 60;
const HOURS_PER_DAY: u64 = 24;

const ALL_FRAME_RATES: [FrameRate; 6] = [
    FrameRate::Fps23976,
    FrameRate::Fps24,
    FrameRate::Fps25,
    FrameRate::Fps2997Ndf,
    FrameRate::Fps2997Df,
    FrameRate::Fps30,
];

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum FrameRate {
    Fps23976,
    Fps24,
    Fps25,
    Fps2997Ndf,
    Fps2997Df,
    Fps30,
}

impl FrameRate {
    pub fn all() -> &'static [FrameRate] {
        &ALL_FRAME_RATES
    }

    pub fn nominal_fps(self) -> u32 {
        match self {
            Self::Fps23976 | Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997Ndf | Self::Fps2997Df | Self::Fps30 => 30,
        }
    }

    pub fn exact_fps_ratio(self) -> (u64, u64) {
        match self {
            Self::Fps23976 => (24_000, 1_001),
            Self::Fps24 => (24, 1),
            Self::Fps25 => (25, 1),
            Self::Fps2997Ndf | Self::Fps2997Df => (30_000, 1_001),
            Self::Fps30 => (30, 1),
        }
    }

    pub fn exact_fps_f64(self) -> f64 {
        let (num, den) = self.exact_fps_ratio();
        num as f64 / den as f64
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps2997Df)
    }

    pub fn mtc_type_code(self) -> u8 {
        match self {
            Self::Fps23976 | Self::Fps24 => 0,
            Self::Fps25 => 1,
            Self::Fps2997Df => 2,
            Self::Fps2997Ndf | Self::Fps30 => 3,
        }
    }

    pub fn from_mtc_type_code(code: u8) -> Result<Self, TimecodeChaseError> {
        match code {
            0 => Ok(Self::Fps24),
            1 => Ok(Self::Fps25),
            2 => Ok(Self::Fps2997Df),
            3 => Ok(Self::Fps30),
            _ => Err(TimecodeChaseError::InvalidMtcRateCode { code }),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Fps23976 => "23.976fps",
            Self::Fps24 => "24fps",
            Self::Fps25 => "25fps",
            Self::Fps2997Ndf => "29.97fps NDF",
            Self::Fps2997Df => "29.97fps DF",
            Self::Fps30 => "30fps",
        }
    }

    pub fn max_total_frames(self) -> u64 {
        let fps = u64::from(self.nominal_fps());
        let non_drop_day = HOURS_PER_DAY * MINUTES_PER_HOUR * SECONDS_PER_MINUTE * fps;
        if self.is_drop_frame() {
            let ten_min_blocks = (HOURS_PER_DAY * MINUTES_PER_HOUR) / TEN_MINUTES_IN_MINUTES;
            non_drop_day - ten_min_blocks * DROP_FRAMES_PER_TEN_MINUTES
        } else {
            non_drop_day
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TimecodeChaseError {
    InvalidHour {
        hours: u8,
    },
    InvalidMinute {
        minutes: u8,
    },
    InvalidSecond {
        seconds: u8,
    },
    InvalidFrame {
        frames: u8,
        nominal_fps: u32,
    },
    DroppedFrameAddress {
        minutes: u8,
        frames: u8,
    },
    TotalFramesOutOfRange {
        total_frames: u64,
        limit: u64,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidMtcPieceIndex {
        piece_index: u8,
    },
    InvalidMtcNibble {
        nibble: u8,
    },
    InvalidMtcDataByte {
        byte: u8,
    },
    InvalidMtcRateCode {
        code: u8,
    },
    InvalidLtcSyncWord {
        actual: u16,
    },
    InvalidLtcBcdField {
        field: &'static str,
        value: u8,
    },
    InvalidConfig {
        reason: &'static str,
    },
    FrameRateMismatch {
        expected: FrameRate,
        actual: FrameRate,
    },
    InvalidBlockFrames,
    EmptyFleetSnapshots,
    InvalidSkewBudget,
    ArithmeticOverflow,
}

impl fmt::Display for TimecodeChaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidHour { hours } => {
                write!(f, "小时字段越界：{hours}，有效范围为 0..=23")
            }
            Self::InvalidMinute { minutes } => {
                write!(f, "分钟字段越界：{minutes}，有效范围为 0..=59")
            }
            Self::InvalidSecond { seconds } => {
                write!(f, "秒字段越界：{seconds}，有效范围为 0..=59")
            }
            Self::InvalidFrame {
                frames,
                nominal_fps,
            } => {
                write!(
                    f,
                    "帧号越界：{frames}，标称帧率 {nominal_fps}fps 的有效范围为 0..{}",
                    nominal_fps
                )
            }
            Self::DroppedFrameAddress { minutes, frames } => {
                write!(
                    f,
                    "丢帧时间码不允许使用已丢弃帧地址：第 {minutes} 分 00 秒第 {frames} 帧"
                )
            }
            Self::TotalFramesOutOfRange {
                total_frames,
                limit,
            } => {
                write!(f, "总帧数越界：{total_frames}，24 小时上限为 {limit}")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率超出支持范围：{sample_rate_hz} Hz，允许范围为 {SAMPLE_RATE_MIN_HZ}..={SAMPLE_RATE_MAX_HZ} Hz"
                )
            }
            Self::InvalidMtcPieceIndex { piece_index } => {
                write!(f, "MTC 四分之一帧分片序号非法：{piece_index}，应为 0..=7")
            }
            Self::InvalidMtcNibble { nibble } => {
                write!(f, "MTC 四分之一帧数据半字节非法：{nibble}，应为 0..=15")
            }
            Self::InvalidMtcDataByte { byte } => {
                write!(f, "MTC 数据字节最高位不得置位：0x{byte:02X}")
            }
            Self::InvalidMtcRateCode { code } => {
                write!(f, "MTC 帧率编码非法：{code}，应为 0..=3")
            }
            Self::InvalidLtcSyncWord { actual } => {
                write!(
                    f,
                    "LTC 同步字校验失败：实际为 0x{actual:04X}，期望为 0x{LTC_SYNC_WORD_FORWARD:04X}"
                )
            }
            Self::InvalidLtcBcdField { field, value } => {
                write!(f, "LTC BCD 字段「{field}」取值非法：{value}")
            }
            Self::InvalidConfig { reason } => {
                write!(f, "追锁配置参数非法：{reason}")
            }
            Self::FrameRateMismatch { expected, actual } => {
                write!(
                    f,
                    "输入时间码帧率不匹配：期望 {}，实际为 {}",
                    expected.label(),
                    actual.label()
                )
            }
            Self::InvalidBlockFrames => {
                write!(f, "音频块帧数必须大于 0")
            }
            Self::EmptyFleetSnapshots => {
                write!(f, "多机同步评估列表不能为空")
            }
            Self::InvalidSkewBudget => {
                write!(f, "最大允许机间偏差必须为有限正数")
            }
            Self::ArithmeticOverflow => {
                write!(f, "时间码与采样点换算发生整数溢出")
            }
        }
    }
}

impl Error for TimecodeChaseError {}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Timecode {
    hours: u8,
    minutes: u8,
    seconds: u8,
    frames: u8,
    rate: FrameRate,
}

impl Timecode {
    pub fn new(
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
        rate: FrameRate,
    ) -> Result<Self, TimecodeChaseError> {
        if hours > MAX_HOURS {
            return Err(TimecodeChaseError::InvalidHour { hours });
        }
        if minutes > MAX_MINUTES {
            return Err(TimecodeChaseError::InvalidMinute { minutes });
        }
        if seconds > MAX_SECONDS {
            return Err(TimecodeChaseError::InvalidSecond { seconds });
        }
        let nominal_fps = rate.nominal_fps();
        if u32::from(frames) >= nominal_fps {
            return Err(TimecodeChaseError::InvalidFrame {
                frames,
                nominal_fps,
            });
        }
        if rate.is_drop_frame() && seconds == 0 && !minutes.is_multiple_of(10) && frames < 2 {
            return Err(TimecodeChaseError::DroppedFrameAddress { minutes, frames });
        }
        Ok(Self {
            hours,
            minutes,
            seconds,
            frames,
            rate,
        })
    }

    pub fn hours(self) -> u8 {
        self.hours
    }

    pub fn minutes(self) -> u8 {
        self.minutes
    }

    pub fn seconds(self) -> u8 {
        self.seconds
    }

    pub fn frames(self) -> u8 {
        self.frames
    }

    pub fn rate(self) -> FrameRate {
        self.rate
    }

    pub fn to_total_frames(self) -> Result<u64, TimecodeChaseError> {
        let fps = u64::from(self.rate.nominal_fps());
        let h = u64::from(self.hours);
        let m = u64::from(self.minutes);
        let s = u64::from(self.seconds);
        let fr = u64::from(self.frames);

        let total_minutes = h * MINUTES_PER_HOUR + m;
        let non_drop_total = (total_minutes * SECONDS_PER_MINUTE + s) * fps + fr;

        let total = if self.rate.is_drop_frame() {
            let dropped = DROP_FRAMES_PER_MINUTE * (total_minutes - total_minutes / 10);
            non_drop_total
                .checked_sub(dropped)
                .ok_or(TimecodeChaseError::ArithmeticOverflow)?
        } else {
            non_drop_total
        };

        let limit = self.rate.max_total_frames();
        if total >= limit {
            return Err(TimecodeChaseError::TotalFramesOutOfRange {
                total_frames: total,
                limit,
            });
        }
        Ok(total)
    }

    pub fn from_total_frames(
        total_frames: u64,
        rate: FrameRate,
    ) -> Result<Self, TimecodeChaseError> {
        let limit = rate.max_total_frames();
        if total_frames >= limit {
            return Err(TimecodeChaseError::TotalFramesOutOfRange {
                total_frames,
                limit,
            });
        }

        let fps = u64::from(rate.nominal_fps());
        let adjusted = if rate.is_drop_frame() {
            let frames_per_ten_min =
                TEN_MINUTES_IN_MINUTES * SECONDS_PER_MINUTE * fps - DROP_FRAMES_PER_TEN_MINUTES;
            let frames_per_min = SECONDS_PER_MINUTE * fps - DROP_FRAMES_PER_MINUTE;
            let d = total_frames / frames_per_ten_min;
            let r = total_frames % frames_per_ten_min;
            let extra = if r >= DROP_FRAMES_PER_MINUTE {
                DROP_FRAMES_PER_TEN_MINUTES * d
                    + DROP_FRAMES_PER_MINUTE * ((r - DROP_FRAMES_PER_MINUTE) / frames_per_min)
            } else {
                DROP_FRAMES_PER_TEN_MINUTES * d
            };
            total_frames
                .checked_add(extra)
                .ok_or(TimecodeChaseError::ArithmeticOverflow)?
        } else {
            total_frames
        };

        let frames = (adjusted % fps) as u8;
        let rem_secs = adjusted / fps;
        let seconds = (rem_secs % SECONDS_PER_MINUTE) as u8;
        let rem_mins = rem_secs / SECONDS_PER_MINUTE;
        let minutes = (rem_mins % MINUTES_PER_HOUR) as u8;
        let hours = ((rem_mins / MINUTES_PER_HOUR) % HOURS_PER_DAY) as u8;
        Self::new(hours, minutes, seconds, frames, rate)
    }

    pub fn to_sample_position(self, sample_rate_hz: u32) -> Result<i64, TimecodeChaseError> {
        validate_sample_rate(sample_rate_hz)?;
        let total_frames = self.to_total_frames()?;
        let (num, den) = self.rate.exact_fps_ratio();
        let numerator = u128::from(total_frames)
            .checked_mul(u128::from(sample_rate_hz))
            .and_then(|v| v.checked_mul(u128::from(den)))
            .and_then(|v| v.checked_add(u128::from(num) / 2))
            .ok_or(TimecodeChaseError::ArithmeticOverflow)?;
        let samples = numerator / u128::from(num);
        i64::try_from(samples).map_err(|_| TimecodeChaseError::ArithmeticOverflow)
    }

    pub fn format_smpte(self) -> String {
        let sep = if self.rate.is_drop_frame() { ';' } else { ':' };
        format!(
            "{:02}:{:02}:{:02}{sep}{:02}",
            self.hours, self.minutes, self.seconds, self.frames
        )
    }
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), TimecodeChaseError> {
    if !(SAMPLE_RATE_MIN_HZ..=SAMPLE_RATE_MAX_HZ).contains(&sample_rate_hz) {
        return Err(TimecodeChaseError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct MtcQuarterFrame {
    piece_index: u8,
    nibble: u8,
}

impl MtcQuarterFrame {
    pub fn new(piece_index: u8, nibble: u8) -> Result<Self, TimecodeChaseError> {
        if piece_index as usize >= MTC_PIECE_COUNT {
            return Err(TimecodeChaseError::InvalidMtcPieceIndex { piece_index });
        }
        if nibble > 0x0F {
            return Err(TimecodeChaseError::InvalidMtcNibble { nibble });
        }
        Ok(Self {
            piece_index,
            nibble,
        })
    }

    pub fn piece_index(self) -> u8 {
        self.piece_index
    }

    pub fn nibble(self) -> u8 {
        self.nibble
    }

    pub fn to_data_byte(self) -> u8 {
        (self.piece_index << 4) | self.nibble
    }

    pub fn from_data_byte(byte: u8) -> Result<Self, TimecodeChaseError> {
        if byte >= MTC_DATA_BYTE_LIMIT {
            return Err(TimecodeChaseError::InvalidMtcDataByte { byte });
        }
        Self::new((byte >> 4) & 0x07, byte & 0x0F)
    }

    pub fn encode_timecode(tc: Timecode) -> Result<[Self; MTC_PIECE_COUNT], TimecodeChaseError> {
        let rate_bits = tc.rate.mtc_type_code();
        Ok([
            Self::new(0, tc.frames & 0x0F)?,
            Self::new(1, (tc.frames >> 4) & 0x01)?,
            Self::new(2, tc.seconds & 0x0F)?,
            Self::new(3, (tc.seconds >> 4) & 0x03)?,
            Self::new(4, tc.minutes & 0x0F)?,
            Self::new(5, (tc.minutes >> 4) & 0x03)?,
            Self::new(6, tc.hours & 0x0F)?,
            Self::new(7, ((rate_bits & 0x03) << 1) | ((tc.hours >> 4) & 0x01))?,
        ])
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct MtcQuarterFrameDecoder {
    nibbles: [u8; MTC_PIECE_COUNT],
    next_expected: u8,
}

impl MtcQuarterFrameDecoder {
    pub fn new() -> Self {
        Self {
            nibbles: [0; MTC_PIECE_COUNT],
            next_expected: 0,
        }
    }

    pub fn reset(&mut self) {
        self.nibbles = [0; MTC_PIECE_COUNT];
        self.next_expected = 0;
    }

    pub fn push(&mut self, qf: MtcQuarterFrame) -> Result<Option<Timecode>, TimecodeChaseError> {
        let idx = qf.piece_index();
        if idx == 0 {
            self.nibbles = [0; MTC_PIECE_COUNT];
            self.nibbles[0] = qf.nibble();
            self.next_expected = 1;
            return Ok(None);
        }
        if idx != self.next_expected {
            self.next_expected = 0;
            return Ok(None);
        }
        self.nibbles[usize::from(idx)] = qf.nibble();
        if idx == 7 {
            self.next_expected = 0;
            let frames = (self.nibbles[0] & 0x0F) | ((self.nibbles[1] & 0x01) << 4);
            let seconds = (self.nibbles[2] & 0x0F) | ((self.nibbles[3] & 0x03) << 4);
            let minutes = (self.nibbles[4] & 0x0F) | ((self.nibbles[5] & 0x03) << 4);
            let hours = (self.nibbles[6] & 0x0F) | ((self.nibbles[7] & 0x01) << 4);
            let rate_code = (self.nibbles[7] >> 1) & 0x03;
            let rate = FrameRate::from_mtc_type_code(rate_code)?;
            let tc = Timecode::new(hours, minutes, seconds, frames, rate)?;
            return Ok(Some(tc));
        }
        self.next_expected = idx + 1;
        Ok(None)
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct LtcFrameBits {
    bits: u128,
}

fn write_bits(target: &mut u128, offset: u32, width: u32, value: u8) {
    let mask = ((1_u128 << width) - 1) << offset;
    *target = (*target & !mask) | ((u128::from(value) << offset) & mask);
}

fn read_bits(source: u128, offset: u32, width: u32) -> u8 {
    let mask = (1_u128 << width) - 1;
    ((source >> offset) & mask) as u8
}

fn decode_bcd_pair(units: u8, tens: u8, field: &'static str) -> Result<u8, TimecodeChaseError> {
    if units > 9 {
        return Err(TimecodeChaseError::InvalidLtcBcdField {
            field,
            value: units,
        });
    }
    if tens > 5 {
        return Err(TimecodeChaseError::InvalidLtcBcdField { field, value: tens });
    }
    Ok(tens * 10 + units)
}

impl LtcFrameBits {
    pub fn encode(tc: Timecode, color_frame: bool) -> Result<Self, TimecodeChaseError> {
        let mut bits = 0_u128;
        write_bits(&mut bits, 0, 4, tc.frames % 10);
        write_bits(&mut bits, 8, 2, tc.frames / 10);
        if tc.rate.is_drop_frame() {
            bits |= 1_u128 << 10;
        }
        if color_frame {
            bits |= 1_u128 << 11;
        }
        write_bits(&mut bits, 16, 4, tc.seconds % 10);
        write_bits(&mut bits, 24, 3, tc.seconds / 10);
        write_bits(&mut bits, 32, 4, tc.minutes % 10);
        write_bits(&mut bits, 40, 3, tc.minutes / 10);
        write_bits(&mut bits, 48, 4, tc.hours % 10);
        write_bits(&mut bits, 56, 2, tc.hours / 10);
        bits |= u128::from(LTC_SYNC_WORD_FORWARD) << LTC_SYNC_SHIFT;
        Ok(Self { bits })
    }

    pub fn raw_bits(self) -> u128 {
        self.bits
    }

    pub fn decode(bits: u128, rate: FrameRate) -> Result<(Timecode, bool), TimecodeChaseError> {
        let sync = ((bits >> LTC_SYNC_SHIFT) & 0xFFFF) as u16;
        if sync != LTC_SYNC_WORD_FORWARD {
            return Err(TimecodeChaseError::InvalidLtcSyncWord { actual: sync });
        }
        let frames = decode_bcd_pair(read_bits(bits, 0, 4), read_bits(bits, 8, 2), "帧")?;
        let seconds = decode_bcd_pair(read_bits(bits, 16, 4), read_bits(bits, 24, 3), "秒")?;
        let minutes = decode_bcd_pair(read_bits(bits, 32, 4), read_bits(bits, 40, 3), "分")?;
        let hours = decode_bcd_pair(read_bits(bits, 48, 4), read_bits(bits, 56, 2), "时")?;
        let drop_flag = (bits & (1_u128 << 10)) != 0;
        let color_flag = (bits & (1_u128 << 11)) != 0;
        let effective_rate = if drop_flag && rate == FrameRate::Fps2997Ndf {
            FrameRate::Fps2997Df
        } else {
            rate
        };
        let tc = Timecode::new(hours, minutes, seconds, frames, effective_rate)?;
        Ok((tc, color_flag))
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum SyncSource {
    Ltc,
    Mtc,
    InternalClock,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ChaseLockState {
    Unlocked,
    Acquiring,
    Slewing,
    Locked,
    Flywheeling,
    Fault,
}

impl ChaseLockState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Unlocked => "未锁定",
            Self::Acquiring => "捕获中",
            Self::Slewing => "牵引校准",
            Self::Locked => "已锁定",
            Self::Flywheeling => "飞轮保持",
            Self::Fault => "故障",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChaseLockConfig {
    pub sample_rate_hz: u32,
    pub expected_rate: FrameRate,
    pub sync_source: SyncSource,
    pub lock_window_frames: f64,
    pub unlock_window_frames: f64,
    pub hard_jam_threshold_frames: f64,
    pub lock_confirm_frames: u32,
    pub max_flywheel_frames: u32,
    pub max_slew_ppm: f64,
    pub kp_gain: f64,
    pub ki_gain: f64,
    pub offset_samples: i64,
}

impl ChaseLockConfig {
    pub fn validate(&self) -> Result<(), TimecodeChaseError> {
        validate_sample_rate(self.sample_rate_hz)?;
        if !self.lock_window_frames.is_finite() || self.lock_window_frames <= 0.0 {
            return Err(TimecodeChaseError::InvalidConfig {
                reason: "锁定窗口帧数必须为有限正数",
            });
        }
        if !self.unlock_window_frames.is_finite()
            || self.unlock_window_frames <= self.lock_window_frames
        {
            return Err(TimecodeChaseError::InvalidConfig {
                reason: "失锁迟滞窗口必须大于锁定窗口",
            });
        }
        if !self.hard_jam_threshold_frames.is_finite()
            || self.hard_jam_threshold_frames < self.unlock_window_frames
        {
            return Err(TimecodeChaseError::InvalidConfig {
                reason: "硬跳同步阈值不得小于失锁窗口",
            });
        }
        if self.lock_confirm_frames == 0 {
            return Err(TimecodeChaseError::InvalidConfig {
                reason: "锁定确认连续帧数必须大于 0",
            });
        }
        if self.max_flywheel_frames == 0 {
            return Err(TimecodeChaseError::InvalidConfig {
                reason: "最大飞轮保持块数必须大于 0",
            });
        }
        if !self.max_slew_ppm.is_finite()
            || self.max_slew_ppm <= 0.0
            || self.max_slew_ppm > MAX_SLEW_PPM_LIMIT
        {
            return Err(TimecodeChaseError::InvalidConfig {
                reason: "最大变速牵引量必须位于 (0, 50000] ppm 之间",
            });
        }
        if !self.kp_gain.is_finite() || self.kp_gain <= 0.0 {
            return Err(TimecodeChaseError::InvalidConfig {
                reason: "比例增益必须为有限正数",
            });
        }
        if !self.ki_gain.is_finite() || self.ki_gain < 0.0 {
            return Err(TimecodeChaseError::InvalidConfig {
                reason: "积分增益必须为有限非负数",
            });
        }
        Ok(())
    }

    pub fn studio_default(
        sample_rate_hz: u32,
        expected_rate: FrameRate,
        sync_source: SyncSource,
    ) -> Result<Self, TimecodeChaseError> {
        let cfg = Self {
            sample_rate_hz,
            expected_rate,
            sync_source,
            lock_window_frames: 0.25,
            unlock_window_frames: 0.75,
            hard_jam_threshold_frames: 8.0,
            lock_confirm_frames: 4,
            max_flywheel_frames: 16,
            max_slew_ppm: 5_000.0,
            kp_gain: 1_200.0,
            ki_gain: 120.0,
            offset_samples: 0,
        };
        cfg.validate()?;
        Ok(cfg)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChaseStepOutput {
    pub state: ChaseLockState,
    pub phase_error_samples: i64,
    pub phase_error_frames: f64,
    pub varispeed_ppm: f64,
    pub hard_jammed: bool,
    pub next_sample_pos: i64,
    pub recommended_playback_ratio: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChaseLockEngine {
    config: ChaseLockConfig,
    state: ChaseLockState,
    local_sample_pos: i64,
    last_varispeed_ppm: f64,
    integrator: f64,
    in_window_streak: u32,
    dropout_streak: u32,
    total_hard_jams: u64,
    total_lock_acquisitions: u64,
}

impl ChaseLockEngine {
    pub fn new(
        config: ChaseLockConfig,
        initial_sample_pos: i64,
    ) -> Result<Self, TimecodeChaseError> {
        config.validate()?;
        Ok(Self {
            config,
            state: ChaseLockState::Unlocked,
            local_sample_pos: initial_sample_pos,
            last_varispeed_ppm: 0.0,
            integrator: 0.0,
            in_window_streak: 0,
            dropout_streak: 0,
            total_hard_jams: 0,
            total_lock_acquisitions: 0,
        })
    }

    pub fn config(&self) -> &ChaseLockConfig {
        &self.config
    }

    pub fn state(&self) -> ChaseLockState {
        self.state
    }

    pub fn local_sample_pos(&self) -> i64 {
        self.local_sample_pos
    }

    pub fn total_hard_jams(&self) -> u64 {
        self.total_hard_jams
    }

    pub fn total_lock_acquisitions(&self) -> u64 {
        self.total_lock_acquisitions
    }

    pub fn reset(&mut self, sample_pos: i64) {
        self.state = ChaseLockState::Unlocked;
        self.local_sample_pos = sample_pos;
        self.last_varispeed_ppm = 0.0;
        self.integrator = 0.0;
        self.in_window_streak = 0;
        self.dropout_streak = 0;
    }

    pub fn step_incoming(
        &mut self,
        incoming_tc: Timecode,
        block_frames: u32,
    ) -> Result<ChaseStepOutput, TimecodeChaseError> {
        if block_frames == 0 {
            return Err(TimecodeChaseError::InvalidBlockFrames);
        }
        if incoming_tc.rate() != self.config.expected_rate {
            self.state = ChaseLockState::Fault;
            self.last_varispeed_ppm = 0.0;
            self.in_window_streak = 0;
            return Err(TimecodeChaseError::FrameRateMismatch {
                expected: self.config.expected_rate,
                actual: incoming_tc.rate(),
            });
        }

        let target_samples = incoming_tc
            .to_sample_position(self.config.sample_rate_hz)?
            .checked_add(self.config.offset_samples)
            .ok_or(TimecodeChaseError::ArithmeticOverflow)?;
        let phase_error_samples = target_samples
            .checked_sub(self.local_sample_pos)
            .ok_or(TimecodeChaseError::ArithmeticOverflow)?;

        let samples_per_frame =
            f64::from(self.config.sample_rate_hz) / self.config.expected_rate.exact_fps_f64();
        let phase_error_frames = phase_error_samples as f64 / samples_per_frame;
        let abs_error = phase_error_frames.abs();

        self.dropout_streak = 0;

        let mut hard_jammed = false;
        let varispeed_ppm;

        if abs_error >= self.config.hard_jam_threshold_frames {
            self.local_sample_pos = target_samples;
            self.integrator = 0.0;
            self.last_varispeed_ppm = 0.0;
            self.in_window_streak = 0;
            self.total_hard_jams = self.total_hard_jams.saturating_add(1);
            self.state = ChaseLockState::Slewing;
            hard_jammed = true;
            varispeed_ppm = 0.0;
        } else {
            let max_ppm = self.config.max_slew_ppm;
            let proposed_integrator = (self.integrator + phase_error_frames).clamp(-10.0, 10.0);
            let raw_ppm = self.config.kp_gain * phase_error_frames
                + self.config.ki_gain * proposed_integrator;
            varispeed_ppm = raw_ppm.clamp(-max_ppm, max_ppm);
            if (raw_ppm - varispeed_ppm).abs() < f64::EPSILON {
                self.integrator = proposed_integrator;
            }
            self.last_varispeed_ppm = varispeed_ppm;

            match self.state {
                ChaseLockState::Unlocked | ChaseLockState::Fault => {
                    self.in_window_streak = u32::from(abs_error <= self.config.lock_window_frames);
                    self.state = if abs_error <= self.config.lock_window_frames {
                        if self.in_window_streak >= self.config.lock_confirm_frames {
                            self.total_lock_acquisitions =
                                self.total_lock_acquisitions.saturating_add(1);
                            ChaseLockState::Locked
                        } else {
                            ChaseLockState::Acquiring
                        }
                    } else {
                        ChaseLockState::Acquiring
                    };
                }
                ChaseLockState::Acquiring | ChaseLockState::Slewing => {
                    if abs_error <= self.config.lock_window_frames {
                        self.in_window_streak = self.in_window_streak.saturating_add(1);
                        if self.in_window_streak >= self.config.lock_confirm_frames {
                            self.total_lock_acquisitions =
                                self.total_lock_acquisitions.saturating_add(1);
                            self.state = ChaseLockState::Locked;
                        } else {
                            self.state = ChaseLockState::Acquiring;
                        }
                    } else {
                        self.in_window_streak = 0;
                        self.state = ChaseLockState::Slewing;
                    }
                }
                ChaseLockState::Locked | ChaseLockState::Flywheeling => {
                    if abs_error > self.config.unlock_window_frames {
                        self.in_window_streak = 0;
                        self.state = ChaseLockState::Slewing;
                    } else {
                        self.state = ChaseLockState::Locked;
                    }
                }
            }
        }

        let ratio = 1.0 + varispeed_ppm * 1e-6;
        let advance_samples = (f64::from(block_frames) * ratio).round() as i64;
        self.local_sample_pos = self
            .local_sample_pos
            .checked_add(advance_samples)
            .ok_or(TimecodeChaseError::ArithmeticOverflow)?;

        Ok(ChaseStepOutput {
            state: self.state,
            phase_error_samples,
            phase_error_frames,
            varispeed_ppm,
            hard_jammed,
            next_sample_pos: self.local_sample_pos,
            recommended_playback_ratio: ratio,
        })
    }

    pub fn step_dropout(
        &mut self,
        block_frames: u32,
    ) -> Result<ChaseStepOutput, TimecodeChaseError> {
        if block_frames == 0 {
            return Err(TimecodeChaseError::InvalidBlockFrames);
        }
        self.dropout_streak = self.dropout_streak.saturating_add(1);
        let can_flywheel = matches!(
            self.state,
            ChaseLockState::Locked | ChaseLockState::Flywheeling
        ) && self.dropout_streak <= self.config.max_flywheel_frames;

        let varispeed_ppm = if can_flywheel {
            self.state = ChaseLockState::Flywheeling;
            self.last_varispeed_ppm
        } else {
            self.state = ChaseLockState::Unlocked;
            self.last_varispeed_ppm = 0.0;
            self.integrator = 0.0;
            self.in_window_streak = 0;
            0.0
        };

        let ratio = 1.0 + varispeed_ppm * 1e-6;
        let advance_samples = (f64::from(block_frames) * ratio).round() as i64;
        self.local_sample_pos = self
            .local_sample_pos
            .checked_add(advance_samples)
            .ok_or(TimecodeChaseError::ArithmeticOverflow)?;

        Ok(ChaseStepOutput {
            state: self.state,
            phase_error_samples: 0,
            phase_error_frames: 0.0,
            varispeed_ppm,
            hard_jammed: false,
            next_sample_pos: self.local_sample_pos,
            recommended_playback_ratio: ratio,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MultiMachineSnapshot {
    pub machine_id: u16,
    pub state: ChaseLockState,
    pub phase_error_frames: f64,
    pub varispeed_ppm: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MultiMachineChaseReport {
    pub machine_count: usize,
    pub locked_count: usize,
    pub flywheeling_count: usize,
    pub unlocked_count: usize,
    pub fault_count: usize,
    pub max_abs_error_frames: f64,
    pub peak_to_peak_skew_frames: f64,
    pub all_locked: bool,
    pub within_skew_budget: bool,
}

pub fn evaluate_fleet_lock(
    snapshots: &[MultiMachineSnapshot],
    max_skew_frames: f64,
) -> Result<MultiMachineChaseReport, TimecodeChaseError> {
    if snapshots.is_empty() {
        return Err(TimecodeChaseError::EmptyFleetSnapshots);
    }
    if !max_skew_frames.is_finite() || max_skew_frames <= 0.0 {
        return Err(TimecodeChaseError::InvalidSkewBudget);
    }

    let mut locked_count = 0_usize;
    let mut flywheeling_count = 0_usize;
    let mut unlocked_count = 0_usize;
    let mut fault_count = 0_usize;
    let mut min_err = f64::INFINITY;
    let mut max_err = f64::NEG_INFINITY;
    let mut max_abs = 0.0_f64;

    for snap in snapshots {
        if !snap.phase_error_frames.is_finite() || !snap.varispeed_ppm.is_finite() {
            return Err(TimecodeChaseError::InvalidConfig {
                reason: "多机快照误差或变速参数必须为有限浮点数",
            });
        }
        match snap.state {
            ChaseLockState::Locked => locked_count += 1,
            ChaseLockState::Flywheeling => flywheeling_count += 1,
            ChaseLockState::Fault => fault_count += 1,
            ChaseLockState::Unlocked | ChaseLockState::Acquiring | ChaseLockState::Slewing => {
                unlocked_count += 1
            }
        }
        min_err = min_err.min(snap.phase_error_frames);
        max_err = max_err.max(snap.phase_error_frames);
        max_abs = max_abs.max(snap.phase_error_frames.abs());
    }

    let skew = max_err - min_err;
    let machine_count = snapshots.len();
    Ok(MultiMachineChaseReport {
        machine_count,
        locked_count,
        flywheeling_count,
        unlocked_count,
        fault_count,
        max_abs_error_frames: max_abs,
        peak_to_peak_skew_frames: skew,
        all_locked: locked_count == machine_count,
        within_skew_budget: skew <= max_skew_frames && fault_count == 0,
    })
}

#[cfg(test)]
mod tests;
