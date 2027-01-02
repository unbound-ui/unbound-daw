use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_SUBFRAMES_PER_FRAME: u32 = 80;
const MIN_SUBFRAMES_PER_FRAME: u32 = 1;
const MAX_SUBFRAMES_PER_FRAME: u32 = 1000;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const SECONDS_PER_MINUTE: u64 = 60;
const MINUTES_PER_HOUR: u64 = 60;
const HOURS_PER_DAY: u64 = 24;
const SECONDS_PER_HOUR: u64 = 3_600;
const NANOS_PER_SECOND: u128 = 1_000_000_000;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SmpteFrameRate {
    Fps23976,
    Fps24,
    Fps25,
    Fps2997Drop,
    Fps2997NonDrop,
    Fps30,
    Fps50,
    Fps5994,
    Fps5994Drop,
    Fps60,
}

impl SmpteFrameRate {
    pub fn all() -> [Self; 10] {
        [
            Self::Fps23976,
            Self::Fps24,
            Self::Fps25,
            Self::Fps2997Drop,
            Self::Fps2997NonDrop,
            Self::Fps30,
            Self::Fps50,
            Self::Fps5994,
            Self::Fps5994Drop,
            Self::Fps60,
        ]
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Fps23976 => "23.976",
            Self::Fps24 => "24",
            Self::Fps25 => "25",
            Self::Fps2997Drop => "29.97DF",
            Self::Fps2997NonDrop => "29.97NDF",
            Self::Fps30 => "30",
            Self::Fps50 => "50",
            Self::Fps5994 => "59.94NDF",
            Self::Fps5994Drop => "59.94DF",
            Self::Fps60 => "60",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Fps23976 => "23.976 帧/秒（电影 NTSC 下拉）",
            Self::Fps24 => "24 帧/秒（标准电影）",
            Self::Fps25 => "25 帧/秒（PAL/SECAM）",
            Self::Fps2997Drop => "29.97 帧/秒（NTSC 丢帧）",
            Self::Fps2997NonDrop => "29.97 帧/秒（NTSC 非丢帧）",
            Self::Fps30 => "30 帧/秒（整数高清）",
            Self::Fps50 => "50 帧/秒（PAL 高帧率）",
            Self::Fps5994 => "59.94 帧/秒（NTSC 高帧率非丢帧）",
            Self::Fps5994Drop => "59.94 帧/秒（NTSC 高帧率丢帧）",
            Self::Fps60 => "60 帧/秒（整数高帧率）",
        }
    }

    pub fn rational_fps(self) -> RationalU128 {
        match self {
            Self::Fps23976 => RationalU128::from_parts(24_000, 1_001),
            Self::Fps24 => RationalU128::from_parts(24, 1),
            Self::Fps25 => RationalU128::from_parts(25, 1),
            Self::Fps2997Drop | Self::Fps2997NonDrop => RationalU128::from_parts(30_000, 1_001),
            Self::Fps30 => RationalU128::from_parts(30, 1),
            Self::Fps50 => RationalU128::from_parts(50, 1),
            Self::Fps5994 | Self::Fps5994Drop => RationalU128::from_parts(60_000, 1_001),
            Self::Fps60 => RationalU128::from_parts(60, 1),
        }
    }

    pub fn nominal_fps(self) -> u32 {
        match self {
            Self::Fps23976 | Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997Drop | Self::Fps2997NonDrop | Self::Fps30 => 30,
            Self::Fps50 => 50,
            Self::Fps5994 | Self::Fps5994Drop | Self::Fps60 => 60,
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps2997Drop | Self::Fps5994Drop)
    }

    pub fn is_ntsc_fractional(self) -> bool {
        matches!(
            self,
            Self::Fps23976
                | Self::Fps2997Drop
                | Self::Fps2997NonDrop
                | Self::Fps5994
                | Self::Fps5994Drop
        )
    }

    pub fn dropped_frames_per_minute(self) -> u32 {
        match self {
            Self::Fps2997Drop => 2,
            Self::Fps5994Drop => 4,
            _ => 0,
        }
    }

    pub fn frames_per_minute_counted(self) -> u64 {
        let nominal = u64::from(self.nominal_fps()) * SECONDS_PER_MINUTE;
        nominal - u64::from(self.dropped_frames_per_minute())
    }

    pub fn frames_per_ten_minutes_counted(self) -> u64 {
        let nominal = u64::from(self.nominal_fps()) * SECONDS_PER_MINUTE * 10;
        let dropped = u64::from(self.dropped_frames_per_minute()) * 9;
        nominal - dropped
    }

    pub fn frames_per_hour_counted(self) -> u64 {
        self.frames_per_ten_minutes_counted() * 6
    }

    pub fn frames_per_24h(self) -> u64 {
        self.frames_per_hour_counted() * HOURS_PER_DAY
    }

    pub fn subframes_per_24h(self, subframes_per_frame: u32) -> u128 {
        u128::from(self.frames_per_24h()) * u128::from(subframes_per_frame)
    }

    pub fn default_separator(self) -> char {
        if self.is_drop_frame() { ';' } else { ':' }
    }

    pub fn exact_fps_f64(self) -> f64 {
        self.rational_fps().to_f64()
    }

    pub fn frame_duration_nanos(self) -> RationalU128 {
        let fps = self.rational_fps();
        RationalU128::from_parts(NANOS_PER_SECOND * fps.den, fps.num)
    }

    pub fn from_code(raw: &str) -> Result<Self, TimecodeError> {
        let normalized = raw.trim().to_ascii_uppercase();
        match normalized.as_str() {
            "23.976" | "23.98" | "23976" | "24000/1001" => Ok(Self::Fps23976),
            "24" | "24.0" | "24.00" => Ok(Self::Fps24),
            "25" | "25.0" | "25.00" => Ok(Self::Fps25),
            "29.97DF" | "29.97_DF" | "29.97 DROP" | "2997DF" => Ok(Self::Fps2997Drop),
            "29.97NDF" | "29.97_NDF" | "29.97" | "29.97 NONDROP" | "2997NDF" => {
                Ok(Self::Fps2997NonDrop)
            }
            "30" | "30.0" | "30.00" => Ok(Self::Fps30),
            "50" | "50.0" | "50.00" => Ok(Self::Fps50),
            "59.94" | "59.94NDF" | "59.94_NDF" | "5994NDF" => Ok(Self::Fps5994),
            "59.94DF" | "59.94_DF" | "5994DF" => Ok(Self::Fps5994Drop),
            "60" | "60.0" | "60.00" => Ok(Self::Fps60),
            _ => Err(TimecodeError::UnsupportedFrameRate(raw.trim().to_string())),
        }
    }

    pub fn mtc_rate_bits(self) -> u8 {
        match self {
            Self::Fps23976 | Self::Fps24 => 0,
            Self::Fps25 | Self::Fps50 => 1,
            Self::Fps2997Drop | Self::Fps5994Drop => 2,
            Self::Fps2997NonDrop | Self::Fps30 | Self::Fps5994 | Self::Fps60 => 3,
        }
    }

    pub fn real_wall_clock_drift_ms_per_hour(self) -> f64 {
        let counted_per_hour = self.frames_per_hour_counted() as f64;
        let actual_seconds = counted_per_hour / self.exact_fps_f64();
        (actual_seconds - SECONDS_PER_HOUR as f64) * 1000.0
    }
}

impl fmt::Display for SmpteFrameRate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.code())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PullMode {
    None,
    PullUp01,
    PullDown01,
    PullUp4,
    PullDown4,
    PullUp4Plus01,
    PullDown4Minus01,
}

impl PullMode {
    pub fn all() -> [Self; 7] {
        [
            Self::None,
            Self::PullUp01,
            Self::PullDown01,
            Self::PullUp4,
            Self::PullDown4,
            Self::PullUp4Plus01,
            Self::PullDown4Minus01,
        ]
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::None => "NONE",
            Self::PullUp01 => "PU_0.1",
            Self::PullDown01 => "PD_0.1",
            Self::PullUp4 => "PU_4",
            Self::PullDown4 => "PD_4",
            Self::PullUp4Plus01 => "PU_4+0.1",
            Self::PullDown4Minus01 => "PD_4-0.1",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::None => "无上下拉（1:1 原生采样率）",
            Self::PullUp01 => "上拉 +0.1%（1001/1000）",
            Self::PullDown01 => "下拉 -0.1%（1000/1001）",
            Self::PullUp4 => "上拉 +4%（25/24，PAL 加速）",
            Self::PullDown4 => "下拉 -4%（24/25，PAL 减速）",
            Self::PullUp4Plus01 => "复合上拉 +4.27%（1001/960，23.976→25）",
            Self::PullDown4Minus01 => "复合下拉 -4.10%（960/1001，25→23.976）",
        }
    }

    pub fn ratio(self) -> RationalU128 {
        match self {
            Self::None => RationalU128::from_parts(1, 1),
            Self::PullUp01 => RationalU128::from_parts(1_001, 1_000),
            Self::PullDown01 => RationalU128::from_parts(1_000, 1_001),
            Self::PullUp4 => RationalU128::from_parts(25, 24),
            Self::PullDown4 => RationalU128::from_parts(24, 25),
            Self::PullUp4Plus01 => RationalU128::from_parts(1_001, 960),
            Self::PullDown4Minus01 => RationalU128::from_parts(960, 1_001),
        }
    }

    pub fn inverse(self) -> Self {
        match self {
            Self::None => Self::None,
            Self::PullUp01 => Self::PullDown01,
            Self::PullDown01 => Self::PullUp01,
            Self::PullUp4 => Self::PullDown4,
            Self::PullDown4 => Self::PullUp4,
            Self::PullUp4Plus01 => Self::PullDown4Minus01,
            Self::PullDown4Minus01 => Self::PullUp4Plus01,
        }
    }

    pub fn scale_sample_rate_rational(
        self,
        nominal_rate_hz: u32,
    ) -> Result<RationalU128, TimecodeError> {
        validate_sample_rate(nominal_rate_hz)?;
        let r = self.ratio();
        Ok(RationalU128::from_parts(
            u128::from(nominal_rate_hz) * r.num,
            r.den,
        ))
    }

    pub fn scale_sample_rate_f64(self, nominal_rate_hz: u32) -> Result<f64, TimecodeError> {
        Ok(self.scale_sample_rate_rational(nominal_rate_hz)?.to_f64())
    }

    pub fn scale_sample_rate_rounded(
        self,
        nominal_rate_hz: u32,
        rounding: RoundingMode,
    ) -> Result<u64, TimecodeError> {
        let rational = self.scale_sample_rate_rational(nominal_rate_hz)?;
        rational.round_u64(rounding)
    }

    pub fn pitch_shift_cents(self) -> f64 {
        1200.0 * self.ratio().to_f64().log2()
    }

    pub fn tempo_multiplier(self) -> f64 {
        self.ratio().to_f64()
    }

    pub fn drift_ppm(self) -> f64 {
        (self.ratio().to_f64() - 1.0) * 1_000_000.0
    }

    pub fn drift_ms_for_duration_seconds(self, duration_seconds: f64) -> f64 {
        (self.ratio().to_f64() - 1.0) * duration_seconds * 1_000.0
    }

    pub fn from_code(raw: &str) -> Result<Self, TimecodeError> {
        let normalized = raw.trim().to_ascii_uppercase();
        match normalized.as_str() {
            "NONE" | "1:1" | "0" => Ok(Self::None),
            "PU_0.1" | "PULLUP01" | "+0.1" | "+0.1%" => Ok(Self::PullUp01),
            "PD_0.1" | "PULLDOWN01" | "-0.1" | "-0.1%" => Ok(Self::PullDown01),
            "PU_4" | "PULLUP4" | "+4" | "+4%" => Ok(Self::PullUp4),
            "PD_4" | "PULLDOWN4" | "-4" | "-4%" => Ok(Self::PullDown4),
            "PU_4+0.1" | "PULLUP4PLUS01" | "1001/960" => Ok(Self::PullUp4Plus01),
            "PD_4-0.1" | "PULLDOWN4MINUS01" | "960/1001" => Ok(Self::PullDown4Minus01),
            _ => Err(TimecodeError::UnsupportedPullMode(raw.trim().to_string())),
        }
    }
}

impl fmt::Display for PullMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.code())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WrapPolicy {
    Wrap24Hour,
    ClampTo24Hour,
    RejectOverflow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RoundingMode {
    NearestEven,
    Floor,
    Ceil,
    Truncate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SeparatorPolicy {
    Strict,
    AutoNormalize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ConversionStrategy {
    PreserveWallClock,
    PreserveFrameCount,
    PullAdjustedBridge,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RationalU128 {
    pub num: u128,
    pub den: u128,
}

impl RationalU128 {
    pub fn from_parts(num: u128, den: u128) -> Self {
        if den == 0 {
            return Self { num: 0, den: 1 };
        }
        let g = gcd_u128(num, den);
        Self {
            num: num / g,
            den: den / g,
        }
    }

    pub fn try_new(num: u128, den: u128) -> Result<Self, TimecodeError> {
        if den == 0 {
            return Err(TimecodeError::DivisionByZero);
        }
        Ok(Self::from_parts(num, den))
    }

    pub fn mul(self, rhs: Self) -> Result<Self, TimecodeError> {
        let num = self
            .num
            .checked_mul(rhs.num)
            .ok_or(TimecodeError::ArithmeticOverflow)?;
        let den = self
            .den
            .checked_mul(rhs.den)
            .ok_or(TimecodeError::ArithmeticOverflow)?;
        Ok(Self::from_parts(num, den))
    }

    pub fn div(self, rhs: Self) -> Result<Self, TimecodeError> {
        if rhs.num == 0 {
            return Err(TimecodeError::DivisionByZero);
        }
        let num = self
            .num
            .checked_mul(rhs.den)
            .ok_or(TimecodeError::ArithmeticOverflow)?;
        let den = self
            .den
            .checked_mul(rhs.num)
            .ok_or(TimecodeError::ArithmeticOverflow)?;
        Ok(Self::from_parts(num, den))
    }

    pub fn to_f64(self) -> f64 {
        self.num as f64 / self.den as f64
    }

    pub fn round_u128(self, mode: RoundingMode) -> u128 {
        let q = self.num / self.den;
        let r = self.num % self.den;
        if r == 0 {
            return q;
        }
        match mode {
            RoundingMode::Floor | RoundingMode::Truncate => q,
            RoundingMode::Ceil => q.saturating_add(1),
            RoundingMode::NearestEven => {
                let half = self.den / 2;
                let odd_den = self.den % 2 == 1;
                if r > half || (odd_den && r == half) {
                    if odd_den { q } else { q.saturating_add(1) }
                } else if !odd_den && r == half {
                    if q % 2 == 1 { q.saturating_add(1) } else { q }
                } else {
                    q
                }
            }
        }
    }

    pub fn round_u64(self, mode: RoundingMode) -> Result<u64, TimecodeError> {
        let rounded = self.round_u128(mode);
        u64::try_from(rounded).map_err(|_| TimecodeError::ArithmeticOverflow)
    }
}

fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    if a == 0 { 1 } else { a }
}

fn validate_subframes_per_frame(subframes_per_frame: u32) -> Result<(), TimecodeError> {
    if !(MIN_SUBFRAMES_PER_FRAME..=MAX_SUBFRAMES_PER_FRAME).contains(&subframes_per_frame) {
        return Err(TimecodeError::InvalidSubframesPerFrame(subframes_per_frame));
    }
    Ok(())
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), TimecodeError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(TimecodeError::InvalidSampleRate(sample_rate_hz));
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TimecodeError {
    UnsupportedFrameRate(String),
    UnsupportedPullMode(String),
    InvalidComponent {
        field: &'static str,
        value: u32,
        limit: u32,
    },
    DroppedFrameNotAllowed {
        frame_rate: SmpteFrameRate,
        hour: u8,
        minute: u8,
        second: u8,
        frame: u8,
    },
    InvalidSubframesPerFrame(u32),
    InvalidSampleRate(u32),
    FrameRateMismatch {
        left: SmpteFrameRate,
        right: SmpteFrameRate,
    },
    SubframeResolutionMismatch {
        left: u32,
        right: u32,
    },
    TimecodeOverflow24h {
        total_frames: u64,
        limit_frames: u64,
    },
    NegativeTimecodeUnderflow,
    ParseError(String),
    SeparatorMismatch {
        expected: char,
        found: char,
    },
    ArithmeticOverflow,
    DivisionByZero,
    DuplicateCueId(String),
    CueNotFound(String),
    InvalidCueLabel(String),
    InvalidDriftThreshold(String),
}

impl fmt::Display for TimecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedFrameRate(v) => write!(f, "不支持的 SMPTE 帧率标识：{v}"),
            Self::UnsupportedPullMode(v) => write!(f, "不支持的上下拉同步模式：{v}"),
            Self::InvalidComponent {
                field,
                value,
                limit,
            } => write!(
                f,
                "时间码字段「{field}」取值 {value} 越界，允许范围 0..={limit}"
            ),
            Self::DroppedFrameNotAllowed {
                frame_rate,
                hour,
                minute,
                second,
                frame,
            } => write!(
                f,
                "帧率 {} 在 {:02}:{:02}:{:02};{:02} 处属于丢帧编号，不允许出现",
                frame_rate.code(),
                hour,
                minute,
                second,
                frame
            ),
            Self::InvalidSubframesPerFrame(v) => {
                write!(
                    f,
                    "每帧子帧数 {v} 无效，允许范围为 {MIN_SUBFRAMES_PER_FRAME}..={MAX_SUBFRAMES_PER_FRAME}"
                )
            }
            Self::InvalidSampleRate(v) => {
                write!(
                    f,
                    "采样率 {v} Hz 无效，允许范围为 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz"
                )
            }
            Self::FrameRateMismatch { left, right } => {
                write!(
                    f,
                    "帧率不一致：左侧为 {}，右侧为 {}",
                    left.code(),
                    right.code()
                )
            }
            Self::SubframeResolutionMismatch { left, right } => {
                write!(f, "子帧分辨率不一致：左侧为 {left}，右侧为 {right}")
            }
            Self::TimecodeOverflow24h {
                total_frames,
                limit_frames,
            } => write!(
                f,
                "时间码超出 24 小时上限：总帧数 {total_frames}，允许上限 {limit_frames}"
            ),
            Self::NegativeTimecodeUnderflow => write!(f, "时间码结果小于零且未启用 24 小时回绕"),
            Self::ParseError(msg) => write!(f, "时间码解析失败：{msg}"),
            Self::SeparatorMismatch { expected, found } => {
                write!(
                    f,
                    "时间码帧分隔符不匹配：期望「{expected}」，实际为「{found}」"
                )
            }
            Self::ArithmeticOverflow => write!(f, "时间码高精度整数运算发生溢出"),
            Self::DivisionByZero => write!(f, "有理数分母不能为零"),
            Self::DuplicateCueId(id) => write!(f, "存在重复的同步提示点编号：{id}"),
            Self::CueNotFound(id) => write!(f, "未找到同步提示点编号：{id}"),
            Self::InvalidCueLabel(label) => write!(f, "同步提示点标签无效：{label}"),
            Self::InvalidDriftThreshold(msg) => write!(f, "漂移审计阈值配置无效：{msg}"),
        }
    }
}

impl std::error::Error for TimecodeError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SmpteTimecode {
    pub frame_rate: SmpteFrameRate,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    pub frame: u8,
    pub subframe: u32,
    pub subframes_per_frame: u32,
}

impl SmpteTimecode {
    pub fn new(
        frame_rate: SmpteFrameRate,
        hour: u8,
        minute: u8,
        second: u8,
        frame: u8,
    ) -> Result<Self, TimecodeError> {
        Self::with_subframe(
            frame_rate,
            hour,
            minute,
            second,
            frame,
            0,
            DEFAULT_SUBFRAMES_PER_FRAME,
        )
    }

    pub fn with_subframe(
        frame_rate: SmpteFrameRate,
        hour: u8,
        minute: u8,
        second: u8,
        frame: u8,
        subframe: u32,
        subframes_per_frame: u32,
    ) -> Result<Self, TimecodeError> {
        validate_subframes_per_frame(subframes_per_frame)?;
        if u64::from(hour) >= HOURS_PER_DAY {
            return Err(TimecodeError::InvalidComponent {
                field: "小时",
                value: u32::from(hour),
                limit: (HOURS_PER_DAY - 1) as u32,
            });
        }
        if u64::from(minute) >= MINUTES_PER_HOUR {
            return Err(TimecodeError::InvalidComponent {
                field: "分钟",
                value: u32::from(minute),
                limit: (MINUTES_PER_HOUR - 1) as u32,
            });
        }
        if u64::from(second) >= SECONDS_PER_MINUTE {
            return Err(TimecodeError::InvalidComponent {
                field: "秒",
                value: u32::from(second),
                limit: (SECONDS_PER_MINUTE - 1) as u32,
            });
        }
        let max_frame = frame_rate.nominal_fps() - 1;
        if u32::from(frame) > max_frame {
            return Err(TimecodeError::InvalidComponent {
                field: "帧",
                value: u32::from(frame),
                limit: max_frame,
            });
        }
        if subframe >= subframes_per_frame {
            return Err(TimecodeError::InvalidComponent {
                field: "子帧",
                value: subframe,
                limit: subframes_per_frame - 1,
            });
        }
        let drop_count = frame_rate.dropped_frames_per_minute();
        if drop_count > 0 && second == 0 && minute % 10 != 0 && u32::from(frame) < drop_count {
            return Err(TimecodeError::DroppedFrameNotAllowed {
                frame_rate,
                hour,
                minute,
                second,
                frame,
            });
        }
        Ok(Self {
            frame_rate,
            hour,
            minute,
            second,
            frame,
            subframe,
            subframes_per_frame,
        })
    }

    pub fn zero(
        frame_rate: SmpteFrameRate,
        subframes_per_frame: u32,
    ) -> Result<Self, TimecodeError> {
        Self::with_subframe(frame_rate, 0, 0, 0, 0, 0, subframes_per_frame)
    }

    pub fn hour_one(
        frame_rate: SmpteFrameRate,
        subframes_per_frame: u32,
    ) -> Result<Self, TimecodeError> {
        Self::with_subframe(frame_rate, 1, 0, 0, 0, 0, subframes_per_frame)
    }

    pub fn to_frame_index(self) -> u64 {
        let nominal = u64::from(self.frame_rate.nominal_fps());
        let total_minutes = u64::from(self.hour) * MINUTES_PER_HOUR + u64::from(self.minute);
        let base_frames = total_minutes * SECONDS_PER_MINUTE * nominal
            + u64::from(self.second) * nominal
            + u64::from(self.frame);
        let drop_per_min = u64::from(self.frame_rate.dropped_frames_per_minute());
        if drop_per_min == 0 {
            base_frames
        } else {
            let dropped = drop_per_min * (total_minutes - total_minutes / 10);
            base_frames - dropped
        }
    }

    pub fn to_subframe_ticks(self) -> u128 {
        u128::from(self.to_frame_index()) * u128::from(self.subframes_per_frame)
            + u128::from(self.subframe)
    }

    pub fn from_frame_index(
        frame_rate: SmpteFrameRate,
        frame_index: u64,
        subframes_per_frame: u32,
        wrap_policy: WrapPolicy,
    ) -> Result<Self, TimecodeError> {
        Self::from_subframe_ticks(
            frame_rate,
            u128::from(frame_index) * u128::from(subframes_per_frame),
            subframes_per_frame,
            wrap_policy,
        )
    }

    pub fn from_subframe_ticks(
        frame_rate: SmpteFrameRate,
        subframe_ticks: u128,
        subframes_per_frame: u32,
        wrap_policy: WrapPolicy,
    ) -> Result<Self, TimecodeError> {
        validate_subframes_per_frame(subframes_per_frame)?;
        let day_frames = frame_rate.frames_per_24h();
        let day_ticks = u128::from(day_frames) * u128::from(subframes_per_frame);
        let resolved_ticks = match wrap_policy {
            WrapPolicy::Wrap24Hour => subframe_ticks % day_ticks,
            WrapPolicy::ClampTo24Hour => {
                if subframe_ticks >= day_ticks {
                    day_ticks - 1
                } else {
                    subframe_ticks
                }
            }
            WrapPolicy::RejectOverflow => {
                if subframe_ticks >= day_ticks {
                    let total_frames = (subframe_ticks / u128::from(subframes_per_frame)) as u64;
                    return Err(TimecodeError::TimecodeOverflow24h {
                        total_frames,
                        limit_frames: day_frames - 1,
                    });
                }
                subframe_ticks
            }
        };
        let frame_index = (resolved_ticks / u128::from(subframes_per_frame)) as u64;
        let subframe = (resolved_ticks % u128::from(subframes_per_frame)) as u32;
        let nominal = u64::from(frame_rate.nominal_fps());
        let drop_per_min = u64::from(frame_rate.dropped_frames_per_minute());
        let adjusted = if drop_per_min == 0 {
            frame_index
        } else {
            let ten_min_counted = frame_rate.frames_per_ten_minutes_counted();
            let one_min_counted = frame_rate.frames_per_minute_counted();
            let ten_min_blocks = frame_index / ten_min_counted;
            let rem = frame_index % ten_min_counted;
            let extra_dropped = if rem < drop_per_min {
                0
            } else {
                drop_per_min * ((rem - drop_per_min) / one_min_counted)
            };
            frame_index + drop_per_min * 9 * ten_min_blocks + extra_dropped
        };
        let frame = (adjusted % nominal) as u8;
        let rem_sec = adjusted / nominal;
        let second = (rem_sec % SECONDS_PER_MINUTE) as u8;
        let rem_min = rem_sec / SECONDS_PER_MINUTE;
        let minute = (rem_min % MINUTES_PER_HOUR) as u8;
        let hour = ((rem_min / MINUTES_PER_HOUR) % HOURS_PER_DAY) as u8;
        Self::with_subframe(
            frame_rate,
            hour,
            minute,
            second,
            frame,
            subframe,
            subframes_per_frame,
        )
    }

    pub fn from_signed_subframe_ticks(
        frame_rate: SmpteFrameRate,
        signed_ticks: i128,
        subframes_per_frame: u32,
        wrap_policy: WrapPolicy,
    ) -> Result<(Self, i64), TimecodeError> {
        validate_subframes_per_frame(subframes_per_frame)?;
        let day_ticks = frame_rate.subframes_per_24h(subframes_per_frame) as i128;
        match wrap_policy {
            WrapPolicy::Wrap24Hour => {
                let day_wraps = signed_ticks.div_euclid(day_ticks) as i64;
                let wrapped = signed_ticks.rem_euclid(day_ticks) as u128;
                let tc = Self::from_subframe_ticks(
                    frame_rate,
                    wrapped,
                    subframes_per_frame,
                    WrapPolicy::RejectOverflow,
                )?;
                Ok((tc, day_wraps))
            }
            WrapPolicy::ClampTo24Hour => {
                if signed_ticks < 0 {
                    Ok((Self::zero(frame_rate, subframes_per_frame)?, 0))
                } else {
                    let clamped = (signed_ticks as u128).min(day_ticks as u128 - 1);
                    let tc = Self::from_subframe_ticks(
                        frame_rate,
                        clamped,
                        subframes_per_frame,
                        WrapPolicy::ClampTo24Hour,
                    )?;
                    Ok((tc, 0))
                }
            }
            WrapPolicy::RejectOverflow => {
                if signed_ticks < 0 {
                    return Err(TimecodeError::NegativeTimecodeUnderflow);
                }
                let tc = Self::from_subframe_ticks(
                    frame_rate,
                    signed_ticks as u128,
                    subframes_per_frame,
                    WrapPolicy::RejectOverflow,
                )?;
                Ok((tc, 0))
            }
        }
    }

    pub fn add_frames(
        self,
        delta_frames: i64,
        wrap_policy: WrapPolicy,
    ) -> Result<(Self, i64), TimecodeError> {
        let delta_ticks = i128::from(delta_frames)
            .checked_mul(i128::from(self.subframes_per_frame))
            .ok_or(TimecodeError::ArithmeticOverflow)?;
        self.add_subframes(delta_ticks, wrap_policy)
    }

    pub fn add_subframes(
        self,
        delta_subframes: i128,
        wrap_policy: WrapPolicy,
    ) -> Result<(Self, i64), TimecodeError> {
        let current = self.to_subframe_ticks() as i128;
        let next = current
            .checked_add(delta_subframes)
            .ok_or(TimecodeError::ArithmeticOverflow)?;
        Self::from_signed_subframe_ticks(
            self.frame_rate,
            next,
            self.subframes_per_frame,
            wrap_policy,
        )
    }

    pub fn signed_distance_frames(self, other: Self) -> Result<i64, TimecodeError> {
        if self.frame_rate != other.frame_rate {
            return Err(TimecodeError::FrameRateMismatch {
                left: self.frame_rate,
                right: other.frame_rate,
            });
        }
        Ok(self.to_frame_index() as i64 - other.to_frame_index() as i64)
    }

    pub fn signed_distance_subframes(self, other: Self) -> Result<i128, TimecodeError> {
        if self.frame_rate != other.frame_rate {
            return Err(TimecodeError::FrameRateMismatch {
                left: self.frame_rate,
                right: other.frame_rate,
            });
        }
        if self.subframes_per_frame != other.subframes_per_frame {
            return Err(TimecodeError::SubframeResolutionMismatch {
                left: self.subframes_per_frame,
                right: other.subframes_per_frame,
            });
        }
        Ok(self.to_subframe_ticks() as i128 - other.to_subframe_ticks() as i128)
    }

    pub fn shortest_wrapped_distance_frames(self, other: Self) -> Result<i64, TimecodeError> {
        let diff = self.signed_distance_frames(other)?;
        let day = self.frame_rate.frames_per_24h() as i64;
        let half = day / 2;
        if diff > half {
            Ok(diff - day)
        } else if diff < -half {
            Ok(diff + day)
        } else {
            Ok(diff)
        }
    }

    pub fn to_seconds_rational(self) -> Result<RationalU128, TimecodeError> {
        let fps = self.frame_rate.rational_fps();
        let ticks = self.to_subframe_ticks();
        let num = ticks
            .checked_mul(fps.den)
            .ok_or(TimecodeError::ArithmeticOverflow)?;
        let den = fps
            .num
            .checked_mul(u128::from(self.subframes_per_frame))
            .ok_or(TimecodeError::ArithmeticOverflow)?;
        Ok(RationalU128::from_parts(num, den))
    }

    pub fn to_seconds_f64(self) -> f64 {
        let fps = self.frame_rate.exact_fps_f64();
        let frames =
            self.to_frame_index() as f64 + self.subframe as f64 / self.subframes_per_frame as f64;
        frames / fps
    }

    pub fn to_samples(
        self,
        nominal_sample_rate_hz: u32,
        pull_mode: PullMode,
        rounding: RoundingMode,
    ) -> Result<u64, TimecodeError> {
        let seconds = self.to_seconds_rational()?;
        let eff_sr = pull_mode.scale_sample_rate_rational(nominal_sample_rate_hz)?;
        seconds.mul(eff_sr)?.round_u64(rounding)
    }

    pub fn from_samples(
        frame_rate: SmpteFrameRate,
        sample_position: u64,
        nominal_sample_rate_hz: u32,
        pull_mode: PullMode,
        subframes_per_frame: u32,
        rounding: RoundingMode,
        wrap_policy: WrapPolicy,
    ) -> Result<Self, TimecodeError> {
        validate_subframes_per_frame(subframes_per_frame)?;
        let eff_sr = pull_mode.scale_sample_rate_rational(nominal_sample_rate_hz)?;
        let fps = frame_rate.rational_fps();
        let ticks_per_sec = RationalU128::from_parts(
            fps.num
                .checked_mul(u128::from(subframes_per_frame))
                .ok_or(TimecodeError::ArithmeticOverflow)?,
            fps.den,
        );
        let sample_rat = RationalU128::from_parts(u128::from(sample_position), 1);
        let ticks = sample_rat
            .mul(ticks_per_sec)?
            .div(eff_sr)?
            .round_u128(rounding);
        Self::from_subframe_ticks(frame_rate, ticks, subframes_per_frame, wrap_policy)
    }

    pub fn format_smpte(self, include_subframe: bool) -> String {
        let sep = self.frame_rate.default_separator();
        if include_subframe {
            let digits = if self.subframes_per_frame <= 100 {
                2
            } else {
                3
            };
            format!(
                "{:02}:{:02}:{:02}{}{:02}.{:0width$}",
                self.hour,
                self.minute,
                self.second,
                sep,
                self.frame,
                self.subframe,
                width = digits
            )
        } else {
            format!(
                "{:02}:{:02}:{:02}{}{:02}",
                self.hour, self.minute, self.second, sep, self.frame
            )
        }
    }

    pub fn parse_smpte(
        raw: &str,
        frame_rate: SmpteFrameRate,
        subframes_per_frame: u32,
        separator_policy: SeparatorPolicy,
    ) -> Result<Self, TimecodeError> {
        validate_subframes_per_frame(subframes_per_frame)?;
        let trimmed = raw.trim();
        let (main_part, sub_part) = if let Some((left, right)) = trimmed.split_once('.') {
            (left, Some(right))
        } else {
            (trimmed, None)
        };
        let bytes = main_part.as_bytes();
        if bytes.len() != 11 {
            return Err(TimecodeError::ParseError(format!(
                "期望格式为 HH:MM:SS:FF 或 HH:MM:SS;FF，实际输入为「{trimmed}」"
            )));
        }
        if bytes[2] != b':' || bytes[5] != b':' {
            return Err(TimecodeError::ParseError(format!(
                "小时与分钟分隔符必须为冒号「:」，实际输入为「{trimmed}」"
            )));
        }
        let frame_sep = bytes[8] as char;
        if frame_sep != ':' && frame_sep != ';' {
            return Err(TimecodeError::ParseError(format!(
                "帧分隔符必须为「:」或「;」，实际输入为「{trimmed}」"
            )));
        }
        let expected_sep = frame_rate.default_separator();
        if separator_policy == SeparatorPolicy::Strict && frame_sep != expected_sep {
            return Err(TimecodeError::SeparatorMismatch {
                expected: expected_sep,
                found: frame_sep,
            });
        }
        let hour = parse_two_digits(&main_part[0..2], "小时")?;
        let minute = parse_two_digits(&main_part[3..5], "分钟")?;
        let second = parse_two_digits(&main_part[6..8], "秒")?;
        let frame = parse_two_digits(&main_part[9..11], "帧")?;
        let subframe = match sub_part {
            Some(s) => {
                if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(TimecodeError::ParseError(format!(
                        "子帧部分必须是纯数字，实际为「{s}」"
                    )));
                }
                s.parse::<u32>().map_err(|_| {
                    TimecodeError::ParseError(format!("子帧数值无法解析为整数：「{s}」"))
                })?
            }
            None => 0,
        };
        Self::with_subframe(
            frame_rate,
            hour,
            minute,
            second,
            frame,
            subframe,
            subframes_per_frame,
        )
    }

    pub fn fingerprint_fnv1a(self) -> u64 {
        let mut h = FNV_OFFSET_BASIS;
        h = fnv_byte(h, self.frame_rate.mtc_rate_bits());
        h = fnv_byte(h, self.frame_rate.nominal_fps() as u8);
        h = fnv_byte(h, u8::from(self.frame_rate.is_drop_frame()));
        h = fnv_byte(h, self.hour);
        h = fnv_byte(h, self.minute);
        h = fnv_byte(h, self.second);
        h = fnv_byte(h, self.frame);
        h = fnv_u32(h, self.subframe);
        h = fnv_u32(h, self.subframes_per_frame);
        h
    }
}

impl fmt::Display for SmpteTimecode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.format_smpte(self.subframe > 0))
    }
}

fn parse_two_digits(slice: &str, field_name: &'static str) -> Result<u8, TimecodeError> {
    if slice.len() != 2 || !slice.bytes().all(|b| b.is_ascii_digit()) {
        return Err(TimecodeError::ParseError(format!(
            "字段「{field_name}」必须是两位十进制数字，实际为「{slice}」"
        )));
    }
    slice.parse::<u8>().map_err(|_| {
        TimecodeError::ParseError(format!("字段「{field_name}」数值解析失败：「{slice}」"))
    })
}

fn fnv_byte(mut hash: u64, byte: u8) -> u64 {
    hash ^= u64::from(byte);
    hash.wrapping_mul(FNV_PRIME)
}

fn fnv_u32(mut hash: u64, value: u32) -> u64 {
    for b in value.to_le_bytes() {
        hash = fnv_byte(hash, b);
    }
    hash
}

fn fnv_u64(mut hash: u64, value: u64) -> u64 {
    for b in value.to_le_bytes() {
        hash = fnv_byte(hash, b);
    }
    hash
}

fn fnv_str(mut hash: u64, value: &str) -> u64 {
    hash = fnv_u64(hash, value.len() as u64);
    for b in value.as_bytes() {
        hash = fnv_byte(hash, *b);
    }
    hash
}

#[derive(Clone, Debug, PartialEq)]
pub struct SampleRatePullSpec {
    pub nominal_sample_rate_hz: u32,
    pub pull_mode: PullMode,
    pub effective_rate_rational: RationalU128,
    pub effective_rate_hz: f64,
    pub rounded_rate_hz: u64,
    pub pitch_shift_cents: f64,
    pub tempo_multiplier: f64,
    pub drift_ppm: f64,
    pub one_hour_drift_ms: f64,
}

impl SampleRatePullSpec {
    pub fn build(nominal_sample_rate_hz: u32, pull_mode: PullMode) -> Result<Self, TimecodeError> {
        let effective_rate_rational =
            pull_mode.scale_sample_rate_rational(nominal_sample_rate_hz)?;
        let effective_rate_hz = effective_rate_rational.to_f64();
        let rounded_rate_hz = pull_mode
            .scale_sample_rate_rounded(nominal_sample_rate_hz, RoundingMode::NearestEven)?;
        Ok(Self {
            nominal_sample_rate_hz,
            pull_mode,
            effective_rate_rational,
            effective_rate_hz,
            rounded_rate_hz,
            pitch_shift_cents: pull_mode.pitch_shift_cents(),
            tempo_multiplier: pull_mode.tempo_multiplier(),
            drift_ppm: pull_mode.drift_ppm(),
            one_hour_drift_ms: pull_mode.drift_ms_for_duration_seconds(SECONDS_PER_HOUR as f64),
        })
    }

    pub fn samples_for_seconds(
        &self,
        duration_seconds: RationalU128,
        rounding: RoundingMode,
    ) -> Result<u64, TimecodeError> {
        duration_seconds
            .mul(self.effective_rate_rational)?
            .round_u64(rounding)
    }

    pub fn nominal_samples_drift_over_frames(
        &self,
        frame_rate: SmpteFrameRate,
        frame_count: u64,
    ) -> Result<i64, TimecodeError> {
        let fps = frame_rate.rational_fps();
        let duration = RationalU128::from_parts(
            u128::from(frame_count)
                .checked_mul(fps.den)
                .ok_or(TimecodeError::ArithmeticOverflow)?,
            fps.num,
        );
        let nominal_rat = RationalU128::from_parts(u128::from(self.nominal_sample_rate_hz), 1);
        let nominal_samples = duration
            .mul(nominal_rat)?
            .round_u64(RoundingMode::NearestEven)?;
        let effective_samples = self.samples_for_seconds(duration, RoundingMode::NearestEven)?;
        Ok(effective_samples as i64 - nominal_samples as i64)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FrameRateConversionResult {
    pub source: SmpteTimecode,
    pub target: SmpteTimecode,
    pub strategy: ConversionStrategy,
    pub pull_mode: PullMode,
    pub sample_rate_hz: u32,
    pub quantization_error_ms: f64,
    pub quantization_error_samples: i64,
    pub wrapped_days: i64,
}

pub fn convert_timecode_rate(
    source: SmpteTimecode,
    target_rate: SmpteFrameRate,
    strategy: ConversionStrategy,
    nominal_sample_rate_hz: u32,
    pull_mode: PullMode,
    rounding: RoundingMode,
    wrap_policy: WrapPolicy,
) -> Result<FrameRateConversionResult, TimecodeError> {
    validate_sample_rate(nominal_sample_rate_hz)?;
    let (target, wrapped_days) = match strategy {
        ConversionStrategy::PreserveFrameCount => {
            let signed_ticks = source.to_subframe_ticks() as i128;
            SmpteTimecode::from_signed_subframe_ticks(
                target_rate,
                signed_ticks,
                source.subframes_per_frame,
                wrap_policy,
            )?
        }
        ConversionStrategy::PreserveWallClock => {
            let seconds = source.to_seconds_rational()?;
            let target_fps = target_rate.rational_fps();
            let ticks_rat = seconds.mul(RationalU128::from_parts(
                target_fps
                    .num
                    .checked_mul(u128::from(source.subframes_per_frame))
                    .ok_or(TimecodeError::ArithmeticOverflow)?,
                target_fps.den,
            ))?;
            let target_ticks = ticks_rat.round_u128(rounding) as i128;
            SmpteTimecode::from_signed_subframe_ticks(
                target_rate,
                target_ticks,
                source.subframes_per_frame,
                wrap_policy,
            )?
        }
        ConversionStrategy::PullAdjustedBridge => {
            let seconds = source.to_seconds_rational()?;
            let scaled_seconds = seconds.mul(pull_mode.ratio())?;
            let target_fps = target_rate.rational_fps();
            let ticks_rat = scaled_seconds.mul(RationalU128::from_parts(
                target_fps
                    .num
                    .checked_mul(u128::from(source.subframes_per_frame))
                    .ok_or(TimecodeError::ArithmeticOverflow)?,
                target_fps.den,
            ))?;
            let target_ticks = ticks_rat.round_u128(rounding) as i128;
            SmpteTimecode::from_signed_subframe_ticks(
                target_rate,
                target_ticks,
                source.subframes_per_frame,
                wrap_policy,
            )?
        }
    };
    let expected_seconds = match strategy {
        ConversionStrategy::PullAdjustedBridge => {
            source.to_seconds_f64() * pull_mode.ratio().to_f64()
        }
        ConversionStrategy::PreserveWallClock | ConversionStrategy::PreserveFrameCount => {
            source.to_seconds_f64()
        }
    };
    let actual_seconds = target.to_seconds_f64();
    let quantization_error_ms = (actual_seconds - expected_seconds) * 1_000.0;
    let quantization_error_samples =
        ((actual_seconds - expected_seconds) * nominal_sample_rate_hz as f64).round() as i64;
    Ok(FrameRateConversionResult {
        source,
        target,
        strategy,
        pull_mode,
        sample_rate_hz: nominal_sample_rate_hz,
        quantization_error_ms,
        quantization_error_samples,
        wrapped_days,
    })
}

pub fn recommend_pull_bridge(source_rate: SmpteFrameRate, target_rate: SmpteFrameRate) -> PullMode {
    match (source_rate, target_rate) {
        (SmpteFrameRate::Fps23976, SmpteFrameRate::Fps24)
        | (SmpteFrameRate::Fps2997Drop, SmpteFrameRate::Fps30)
        | (SmpteFrameRate::Fps2997NonDrop, SmpteFrameRate::Fps30)
        | (SmpteFrameRate::Fps5994, SmpteFrameRate::Fps60)
        | (SmpteFrameRate::Fps5994Drop, SmpteFrameRate::Fps60) => PullMode::PullUp01,
        (SmpteFrameRate::Fps24, SmpteFrameRate::Fps23976)
        | (SmpteFrameRate::Fps30, SmpteFrameRate::Fps2997Drop)
        | (SmpteFrameRate::Fps30, SmpteFrameRate::Fps2997NonDrop)
        | (SmpteFrameRate::Fps60, SmpteFrameRate::Fps5994)
        | (SmpteFrameRate::Fps60, SmpteFrameRate::Fps5994Drop) => PullMode::PullDown01,
        (SmpteFrameRate::Fps24, SmpteFrameRate::Fps25) => PullMode::PullUp4,
        (SmpteFrameRate::Fps25, SmpteFrameRate::Fps24) => PullMode::PullDown4,
        (SmpteFrameRate::Fps23976, SmpteFrameRate::Fps25) => PullMode::PullUp4Plus01,
        (SmpteFrameRate::Fps25, SmpteFrameRate::Fps23976) => PullMode::PullDown4Minus01,
        _ => PullMode::None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SyncAnchorKind {
    PictureStart,
    TwoPop,
    FirstFrameOfAction,
    LastFrameOfAction,
    ReelChange,
    MusicCue,
    DialogueHit,
    FoleyHit,
}

impl SyncAnchorKind {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::PictureStart => "画面起始点",
            Self::TwoPop => "两秒测试帧（2-Pop）",
            Self::FirstFrameOfAction => "正片首帧（FFOA）",
            Self::LastFrameOfAction => "正片尾帧（LFOA）",
            Self::ReelChange => "卷切换点",
            Self::MusicCue => "配乐提示点",
            Self::DialogueHit => "对白对齐点",
            Self::FoleyHit => "拟音撞击点",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncCuePoint {
    pub id: String,
    pub reel_index: u16,
    pub label: String,
    pub kind: SyncAnchorKind,
    pub timecode: SmpteTimecode,
}

impl SyncCuePoint {
    pub fn new(
        id: &str,
        reel_index: u16,
        label: &str,
        kind: SyncAnchorKind,
        timecode: SmpteTimecode,
    ) -> Result<Self, TimecodeError> {
        let id_trimmed = id.trim();
        let label_trimmed = label.trim();
        if id_trimmed.is_empty() {
            return Err(TimecodeError::InvalidCueLabel(
                "提示点编号不能为空".to_string(),
            ));
        }
        if label_trimmed.is_empty() {
            return Err(TimecodeError::InvalidCueLabel(
                "提示点标签不能为空".to_string(),
            ));
        }
        Ok(Self {
            id: id_trimmed.to_string(),
            reel_index,
            label: label_trimmed.to_string(),
            kind,
            timecode,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DriftAuditThreshold {
    pub max_drift_ms: f64,
    pub max_drift_samples: u64,
    pub warn_near_24h_wrap_seconds: f64,
}

impl DriftAuditThreshold {
    pub fn new(
        max_drift_ms: f64,
        max_drift_samples: u64,
        warn_near_24h_wrap_seconds: f64,
    ) -> Result<Self, TimecodeError> {
        if !max_drift_ms.is_finite() || max_drift_ms < 0.0 {
            return Err(TimecodeError::InvalidDriftThreshold(
                "最大毫秒漂移阈值必须为非负有限数".to_string(),
            ));
        }
        if !warn_near_24h_wrap_seconds.is_finite() || warn_near_24h_wrap_seconds < 0.0 {
            return Err(TimecodeError::InvalidDriftThreshold(
                "24 小时回绕预警窗口必须为非负有限数".to_string(),
            ));
        }
        Ok(Self {
            max_drift_ms,
            max_drift_samples,
            warn_near_24h_wrap_seconds,
        })
    }

    pub fn broadcast_default() -> Self {
        Self {
            max_drift_ms: 2.0,
            max_drift_samples: 96,
            warn_near_24h_wrap_seconds: 60.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CueAuditEntry {
    pub cue_id: String,
    pub reel_index: u16,
    pub timecode_text: String,
    pub timeline_sample: u64,
    pub offset_from_start_samples: i64,
    pub pull_drift_samples: i64,
    pub pull_drift_ms: f64,
    pub is_before_session_start: bool,
    pub is_near_24h_wrap: bool,
    pub exceeds_drift_budget: bool,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BatchSyncAuditReport {
    pub frame_rate: SmpteFrameRate,
    pub pull_mode: PullMode,
    pub nominal_sample_rate_hz: u32,
    pub effective_sample_rate_hz: f64,
    pub cue_count: usize,
    pub warning_count: usize,
    pub overlap_pairs: Vec<(String, String)>,
    pub entries: Vec<CueAuditEntry>,
    pub spec_fingerprint: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DropFrameDiagnosticRow {
    pub minute_mark: u32,
    pub counted_frames_in_minute: u64,
    pub dropped_frames_in_minute: u32,
    pub expected_timecode_start: String,
    pub frame_index_start: u64,
    pub real_elapsed_seconds: f64,
    pub timecode_elapsed_seconds: f64,
    pub cumulative_drift_ms: f64,
}

pub fn build_drop_frame_minute_table(
    frame_rate: SmpteFrameRate,
    minutes: u32,
) -> Result<Vec<DropFrameDiagnosticRow>, TimecodeError> {
    if minutes == 0 || minutes > 1440 {
        return Err(TimecodeError::InvalidComponent {
            field: "诊断分钟数",
            value: minutes,
            limit: 1440,
        });
    }
    let mut rows = Vec::with_capacity(minutes as usize);
    let drop_per_min = frame_rate.dropped_frames_per_minute();
    let nominal_per_min = u64::from(frame_rate.nominal_fps()) * SECONDS_PER_MINUTE;
    let mut frame_cursor = 0u64;
    let exact_fps = frame_rate.exact_fps_f64();
    for m in 0..minutes {
        let is_tenth = m % 10 == 0;
        let dropped_this_min = if drop_per_min > 0 && !is_tenth {
            drop_per_min
        } else {
            0
        };
        let tc = SmpteTimecode::from_frame_index(
            frame_rate,
            frame_cursor,
            DEFAULT_SUBFRAMES_PER_FRAME,
            WrapPolicy::Wrap24Hour,
        )?;
        let real_elapsed = frame_cursor as f64 / exact_fps;
        let tc_elapsed = (u64::from(tc.hour) * SECONDS_PER_HOUR
            + u64::from(tc.minute) * SECONDS_PER_MINUTE
            + u64::from(tc.second)) as f64
            + f64::from(tc.frame) / f64::from(frame_rate.nominal_fps());
        rows.push(DropFrameDiagnosticRow {
            minute_mark: m,
            counted_frames_in_minute: nominal_per_min - u64::from(dropped_this_min),
            dropped_frames_in_minute: dropped_this_min,
            expected_timecode_start: tc.format_smpte(false),
            frame_index_start: frame_cursor,
            real_elapsed_seconds: real_elapsed,
            timecode_elapsed_seconds: tc_elapsed,
            cumulative_drift_ms: (real_elapsed - tc_elapsed) * 1_000.0,
        });
        frame_cursor += nominal_per_min - u64::from(dropped_this_min);
    }
    Ok(rows)
}

#[derive(Clone, Debug, PartialEq)]
pub struct TimelineVideoSyncSpecEngine {
    frame_rate: SmpteFrameRate,
    pull_mode: PullMode,
    nominal_sample_rate_hz: u32,
    subframes_per_frame: u32,
    session_start: SmpteTimecode,
    wrap_policy: WrapPolicy,
    cues: BTreeMap<String, SyncCuePoint>,
    reel_index_map: BTreeMap<u16, BTreeSet<String>>,
}

impl TimelineVideoSyncSpecEngine {
    pub fn new(
        frame_rate: SmpteFrameRate,
        pull_mode: PullMode,
        nominal_sample_rate_hz: u32,
        subframes_per_frame: u32,
        wrap_policy: WrapPolicy,
    ) -> Result<Self, TimecodeError> {
        validate_sample_rate(nominal_sample_rate_hz)?;
        validate_subframes_per_frame(subframes_per_frame)?;
        let session_start = SmpteTimecode::hour_one(frame_rate, subframes_per_frame)?;
        Ok(Self {
            frame_rate,
            pull_mode,
            nominal_sample_rate_hz,
            subframes_per_frame,
            session_start,
            wrap_policy,
            cues: BTreeMap::new(),
            reel_index_map: BTreeMap::new(),
        })
    }

    pub fn with_session_start(mut self, start: SmpteTimecode) -> Result<Self, TimecodeError> {
        if start.frame_rate != self.frame_rate {
            return Err(TimecodeError::FrameRateMismatch {
                left: self.frame_rate,
                right: start.frame_rate,
            });
        }
        if start.subframes_per_frame != self.subframes_per_frame {
            return Err(TimecodeError::SubframeResolutionMismatch {
                left: self.subframes_per_frame,
                right: start.subframes_per_frame,
            });
        }
        self.session_start = start;
        Ok(self)
    }

    pub fn frame_rate(&self) -> SmpteFrameRate {
        self.frame_rate
    }

    pub fn pull_mode(&self) -> PullMode {
        self.pull_mode
    }

    pub fn nominal_sample_rate_hz(&self) -> u32 {
        self.nominal_sample_rate_hz
    }

    pub fn subframes_per_frame(&self) -> u32 {
        self.subframes_per_frame
    }

    pub fn session_start(&self) -> SmpteTimecode {
        self.session_start
    }

    pub fn wrap_policy(&self) -> WrapPolicy {
        self.wrap_policy
    }

    pub fn pull_spec(&self) -> Result<SampleRatePullSpec, TimecodeError> {
        SampleRatePullSpec::build(self.nominal_sample_rate_hz, self.pull_mode)
    }

    pub fn register_cue(&mut self, cue: SyncCuePoint) -> Result<(), TimecodeError> {
        if cue.timecode.frame_rate != self.frame_rate {
            return Err(TimecodeError::FrameRateMismatch {
                left: self.frame_rate,
                right: cue.timecode.frame_rate,
            });
        }
        if cue.timecode.subframes_per_frame != self.subframes_per_frame {
            return Err(TimecodeError::SubframeResolutionMismatch {
                left: self.subframes_per_frame,
                right: cue.timecode.subframes_per_frame,
            });
        }
        if self.cues.contains_key(&cue.id) {
            return Err(TimecodeError::DuplicateCueId(cue.id));
        }
        self.reel_index_map
            .entry(cue.reel_index)
            .or_default()
            .insert(cue.id.clone());
        self.cues.insert(cue.id.clone(), cue);
        Ok(())
    }

    pub fn remove_cue(&mut self, cue_id: &str) -> Result<SyncCuePoint, TimecodeError> {
        let removed = self
            .cues
            .remove(cue_id)
            .ok_or_else(|| TimecodeError::CueNotFound(cue_id.to_string()))?;
        if let Some(set) = self.reel_index_map.get_mut(&removed.reel_index) {
            set.remove(cue_id);
            if set.is_empty() {
                self.reel_index_map.remove(&removed.reel_index);
            }
        }
        Ok(removed)
    }

    pub fn get_cue(&self, cue_id: &str) -> Option<&SyncCuePoint> {
        self.cues.get(cue_id)
    }

    pub fn cues_in_reel(&self, reel_index: u16) -> Vec<&SyncCuePoint> {
        let Some(ids) = self.reel_index_map.get(&reel_index) else {
            return Vec::new();
        };
        ids.iter().filter_map(|id| self.cues.get(id)).collect()
    }

    pub fn cue_count(&self) -> usize {
        self.cues.len()
    }

    pub fn timecode_to_session_sample(
        &self,
        tc: SmpteTimecode,
        rounding: RoundingMode,
    ) -> Result<i64, TimecodeError> {
        if tc.frame_rate != self.frame_rate {
            return Err(TimecodeError::FrameRateMismatch {
                left: self.frame_rate,
                right: tc.frame_rate,
            });
        }
        let target_abs = tc.to_samples(self.nominal_sample_rate_hz, self.pull_mode, rounding)?;
        let start_abs =
            self.session_start
                .to_samples(self.nominal_sample_rate_hz, self.pull_mode, rounding)?;
        Ok(target_abs as i64 - start_abs as i64)
    }

    pub fn session_sample_to_timecode(
        &self,
        session_sample: i64,
        rounding: RoundingMode,
    ) -> Result<(SmpteTimecode, i64), TimecodeError> {
        let start_abs =
            self.session_start
                .to_samples(self.nominal_sample_rate_hz, self.pull_mode, rounding)?;
        let abs_signed = i128::from(start_abs) + i128::from(session_sample);
        let eff_sr = self
            .pull_mode
            .scale_sample_rate_rational(self.nominal_sample_rate_hz)?;
        let fps = self.frame_rate.rational_fps();
        let ticks_per_sec = RationalU128::from_parts(
            fps.num
                .checked_mul(u128::from(self.subframes_per_frame))
                .ok_or(TimecodeError::ArithmeticOverflow)?,
            fps.den,
        );
        let is_negative = abs_signed < 0;
        let magnitude = abs_signed.unsigned_abs();
        let ticks_mag = RationalU128::from_parts(magnitude, 1)
            .mul(ticks_per_sec)?
            .div(eff_sr)?
            .round_u128(rounding);
        let signed_ticks = if is_negative {
            -(ticks_mag as i128)
        } else {
            ticks_mag as i128
        };
        SmpteTimecode::from_signed_subframe_ticks(
            self.frame_rate,
            signed_ticks,
            self.subframes_per_frame,
            self.wrap_policy,
        )
    }

    pub fn shift_cue_by_frames(
        &mut self,
        cue_id: &str,
        delta_frames: i64,
    ) -> Result<(SmpteTimecode, i64), TimecodeError> {
        let cue = self
            .cues
            .get_mut(cue_id)
            .ok_or_else(|| TimecodeError::CueNotFound(cue_id.to_string()))?;
        let (next, wraps) = cue.timecode.add_frames(delta_frames, self.wrap_policy)?;
        cue.timecode = next;
        Ok((next, wraps))
    }

    pub fn migrate_to_frame_rate(
        &self,
        target_rate: SmpteFrameRate,
        target_pull_mode: PullMode,
        strategy: ConversionStrategy,
        rounding: RoundingMode,
    ) -> Result<(Self, Vec<FrameRateConversionResult>), TimecodeError> {
        let mut next_engine = Self::new(
            target_rate,
            target_pull_mode,
            self.nominal_sample_rate_hz,
            self.subframes_per_frame,
            self.wrap_policy,
        )?;
        let start_conv = convert_timecode_rate(
            self.session_start,
            target_rate,
            strategy,
            self.nominal_sample_rate_hz,
            target_pull_mode,
            rounding,
            self.wrap_policy,
        )?;
        next_engine.session_start = start_conv.target;
        let mut conversions = Vec::with_capacity(self.cues.len());
        for cue in self.cues.values() {
            let conv = convert_timecode_rate(
                cue.timecode,
                target_rate,
                strategy,
                self.nominal_sample_rate_hz,
                target_pull_mode,
                rounding,
                self.wrap_policy,
            )?;
            let next_cue = SyncCuePoint {
                id: cue.id.clone(),
                reel_index: cue.reel_index,
                label: cue.label.clone(),
                kind: cue.kind,
                timecode: conv.target,
            };
            next_engine.register_cue(next_cue)?;
            conversions.push(conv);
        }
        Ok((next_engine, conversions))
    }

    pub fn audit_sync(
        &self,
        threshold: &DriftAuditThreshold,
    ) -> Result<BatchSyncAuditReport, TimecodeError> {
        let pull_spec = self.pull_spec()?;
        let start_abs = self.session_start.to_samples(
            self.nominal_sample_rate_hz,
            self.pull_mode,
            RoundingMode::NearestEven,
        )?;
        let day_frames = self.frame_rate.frames_per_24h();
        let warn_frames =
            (threshold.warn_near_24h_wrap_seconds * self.frame_rate.exact_fps_f64()).ceil() as u64;
        let mut entries = Vec::with_capacity(self.cues.len());
        let mut warning_count = 0usize;
        let mut seen_ticks: BTreeMap<u128, String> = BTreeMap::new();
        let mut overlap_pairs = Vec::new();
        for cue in self.cues.values() {
            let ticks = cue.timecode.to_subframe_ticks();
            if let Some(prev_id) = seen_ticks.get(&ticks) {
                overlap_pairs.push((prev_id.clone(), cue.id.clone()));
            } else {
                seen_ticks.insert(ticks, cue.id.clone());
            }
            let abs_sample = cue.timecode.to_samples(
                self.nominal_sample_rate_hz,
                self.pull_mode,
                RoundingMode::NearestEven,
            )?;
            let offset_from_start_samples = abs_sample as i64 - start_abs as i64;
            let frame_idx = cue.timecode.to_frame_index();
            let pull_drift_samples =
                pull_spec.nominal_samples_drift_over_frames(self.frame_rate, frame_idx)?;
            let pull_drift_ms =
                (pull_drift_samples as f64 / f64::from(self.nominal_sample_rate_hz)) * 1_000.0;
            let is_before_session_start = offset_from_start_samples < 0;
            let is_near_24h_wrap = frame_idx >= day_frames.saturating_sub(warn_frames);
            let exceeds_drift_budget = pull_drift_ms.abs() > threshold.max_drift_ms
                || pull_drift_samples.unsigned_abs() > threshold.max_drift_samples;
            let mut warnings = Vec::new();
            if is_before_session_start {
                warnings.push("提示点位于工程起始时间码之前（预卷区）".to_string());
            }
            if is_near_24h_wrap {
                warnings.push("提示点接近 24 小时回绕边界".to_string());
            }
            if exceeds_drift_budget {
                warnings.push(format!(
                    "上下拉累计漂移（{pull_drift_ms:.3} ms / {pull_drift_samples} 样本）超过设定预算"
                ));
            }
            warning_count += warnings.len();
            entries.push(CueAuditEntry {
                cue_id: cue.id.clone(),
                reel_index: cue.reel_index,
                timecode_text: cue.timecode.format_smpte(cue.timecode.subframe > 0),
                timeline_sample: abs_sample,
                offset_from_start_samples,
                pull_drift_samples,
                pull_drift_ms,
                is_before_session_start,
                is_near_24h_wrap,
                exceeds_drift_budget,
                warnings,
            });
        }
        warning_count += overlap_pairs.len();
        Ok(BatchSyncAuditReport {
            frame_rate: self.frame_rate,
            pull_mode: self.pull_mode,
            nominal_sample_rate_hz: self.nominal_sample_rate_hz,
            effective_sample_rate_hz: pull_spec.effective_rate_hz,
            cue_count: self.cues.len(),
            warning_count,
            overlap_pairs,
            entries,
            spec_fingerprint: self.spec_fingerprint(),
        })
    }

    pub fn spec_fingerprint(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS;
        h = fnv_byte(h, self.frame_rate.mtc_rate_bits());
        h = fnv_byte(h, self.frame_rate.nominal_fps() as u8);
        h = fnv_byte(h, u8::from(self.frame_rate.is_drop_frame()));
        h = fnv_str(h, self.pull_mode.code());
        h = fnv_u32(h, self.nominal_sample_rate_hz);
        h = fnv_u32(h, self.subframes_per_frame);
        h = fnv_u64(h, self.session_start.fingerprint_fnv1a());
        for cue in self.cues.values() {
            h = fnv_str(h, &cue.id);
            h = fnv_u32(h, u32::from(cue.reel_index));
            h = fnv_str(h, &cue.label);
            h = fnv_u64(h, cue.timecode.fingerprint_fnv1a());
        }
        h
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimecodeSpan {
    pub start: SmpteTimecode,
    pub end: SmpteTimecode,
    pub wraps_midnight: bool,
}

impl TimecodeSpan {
    pub fn new(start: SmpteTimecode, end: SmpteTimecode) -> Result<Self, TimecodeError> {
        if start.frame_rate != end.frame_rate {
            return Err(TimecodeError::FrameRateMismatch {
                left: start.frame_rate,
                right: end.frame_rate,
            });
        }
        if start.subframes_per_frame != end.subframes_per_frame {
            return Err(TimecodeError::SubframeResolutionMismatch {
                left: start.subframes_per_frame,
                right: end.subframes_per_frame,
            });
        }
        let wraps_midnight = end.to_subframe_ticks() < start.to_subframe_ticks();
        Ok(Self {
            start,
            end,
            wraps_midnight,
        })
    }

    pub fn duration_subframes(&self) -> u128 {
        let day = self
            .start
            .frame_rate
            .subframes_per_24h(self.start.subframes_per_frame);
        let s = self.start.to_subframe_ticks();
        let e = self.end.to_subframe_ticks();
        if self.wraps_midnight {
            (day - s) + e
        } else {
            e - s
        }
    }

    pub fn duration_frames(&self) -> u64 {
        (self.duration_subframes() / u128::from(self.start.subframes_per_frame)) as u64
    }

    pub fn duration_samples(
        &self,
        nominal_sample_rate_hz: u32,
        pull_mode: PullMode,
        rounding: RoundingMode,
    ) -> Result<u64, TimecodeError> {
        let eff_sr = pull_mode.scale_sample_rate_rational(nominal_sample_rate_hz)?;
        let fps = self.start.frame_rate.rational_fps();
        let ticks = self.duration_subframes();
        let num = ticks
            .checked_mul(fps.den)
            .ok_or(TimecodeError::ArithmeticOverflow)?;
        let den = fps
            .num
            .checked_mul(u128::from(self.start.subframes_per_frame))
            .ok_or(TimecodeError::ArithmeticOverflow)?;
        let seconds = RationalU128::from_parts(num, den);
        seconds.mul(eff_sr)?.round_u64(rounding)
    }

    pub fn contains(&self, candidate: SmpteTimecode) -> Result<bool, TimecodeError> {
        if candidate.frame_rate != self.start.frame_rate {
            return Err(TimecodeError::FrameRateMismatch {
                left: self.start.frame_rate,
                right: candidate.frame_rate,
            });
        }
        if candidate.subframes_per_frame != self.start.subframes_per_frame {
            return Err(TimecodeError::SubframeResolutionMismatch {
                left: self.start.subframes_per_frame,
                right: candidate.subframes_per_frame,
            });
        }
        let s = self.start.to_subframe_ticks();
        let e = self.end.to_subframe_ticks();
        let c = candidate.to_subframe_ticks();
        if self.wraps_midnight {
            Ok(c >= s || c < e)
        } else {
            Ok(c >= s && c < e)
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MtcQuarterFramePacket {
    pub piece_index: u8,
    pub value_nibble: u8,
}

pub fn encode_mtc_quarter_frames(tc: SmpteTimecode) -> [MtcQuarterFramePacket; 8] {
    let rate_bits = tc.frame_rate.mtc_rate_bits() & 0x03;
    let h = tc.hour & 0x1F;
    let m = tc.minute & 0x3F;
    let s = tc.second & 0x3F;
    let f = tc.frame.min(29) & 0x1F;
    [
        MtcQuarterFramePacket {
            piece_index: 0,
            value_nibble: f & 0x0F,
        },
        MtcQuarterFramePacket {
            piece_index: 1,
            value_nibble: (f >> 4) & 0x01,
        },
        MtcQuarterFramePacket {
            piece_index: 2,
            value_nibble: s & 0x0F,
        },
        MtcQuarterFramePacket {
            piece_index: 3,
            value_nibble: (s >> 4) & 0x03,
        },
        MtcQuarterFramePacket {
            piece_index: 4,
            value_nibble: m & 0x0F,
        },
        MtcQuarterFramePacket {
            piece_index: 5,
            value_nibble: (m >> 4) & 0x03,
        },
        MtcQuarterFramePacket {
            piece_index: 6,
            value_nibble: h & 0x0F,
        },
        MtcQuarterFramePacket {
            piece_index: 7,
            value_nibble: ((h >> 4) & 0x01) | (rate_bits << 1),
        },
    ]
}

pub fn decode_mtc_quarter_frames(
    packets: &[MtcQuarterFramePacket; 8],
    frame_rate: SmpteFrameRate,
    subframes_per_frame: u32,
) -> Result<SmpteTimecode, TimecodeError> {
    let mut nibbles = [0u8; 8];
    let mut seen = BTreeSet::new();
    for pkt in packets {
        if pkt.piece_index >= 8 || !seen.insert(pkt.piece_index) {
            return Err(TimecodeError::ParseError(
                "MTC 四分之一帧分片索引非法或重复".to_string(),
            ));
        }
        nibbles[usize::from(pkt.piece_index)] = pkt.value_nibble & 0x0F;
    }
    let frame = nibbles[0] | ((nibbles[1] & 0x01) << 4);
    let second = nibbles[2] | ((nibbles[3] & 0x03) << 4);
    let minute = nibbles[4] | ((nibbles[5] & 0x03) << 4);
    let hour = nibbles[6] | ((nibbles[7] & 0x01) << 4);
    SmpteTimecode::with_subframe(
        frame_rate,
        hour,
        minute,
        second,
        frame,
        0,
        subframes_per_frame,
    )
}

#[derive(Clone, Debug, PartialEq)]
pub struct FrameRateSpecCard {
    pub frame_rate: SmpteFrameRate,
    pub nominal_fps: u32,
    pub exact_fps: f64,
    pub is_drop_frame: bool,
    pub frames_per_24h: u64,
    pub drift_ms_per_hour: f64,
    pub samples_per_frame_48k: f64,
    pub samples_per_frame_44k1: f64,
}

pub fn build_frame_rate_catalog() -> Vec<FrameRateSpecCard> {
    SmpteFrameRate::all()
        .into_iter()
        .map(|fr| FrameRateSpecCard {
            frame_rate: fr,
            nominal_fps: fr.nominal_fps(),
            exact_fps: fr.exact_fps_f64(),
            is_drop_frame: fr.is_drop_frame(),
            frames_per_24h: fr.frames_per_24h(),
            drift_ms_per_hour: fr.real_wall_clock_drift_ms_per_hour(),
            samples_per_frame_48k: 48_000.0 / fr.exact_fps_f64(),
            samples_per_frame_44k1: 44_100.0 / fr.exact_fps_f64(),
        })
        .collect()
}

pub fn build_pull_matrix(
    nominal_sample_rate_hz: u32,
) -> Result<Vec<SampleRatePullSpec>, TimecodeError> {
    let mut out = Vec::with_capacity(PullMode::all().len());
    for mode in PullMode::all() {
        out.push(SampleRatePullSpec::build(nominal_sample_rate_hz, mode)?);
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
