use core::cmp::Ordering;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x00000100000001b3;
const MIN_CUSTOM_RATIO_NUM: u128 = 1;
const MIN_CUSTOM_RATIO_DEN: u128 = 2;
const MAX_CUSTOM_RATIO_NUM: u128 = 2;
const MAX_CUSTOM_RATIO_DEN: u128 = 1;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const MIN_BPM: f64 = 10.0;
const MAX_BPM: f64 = 999.0;
const MAX_HOURS: u8 = 23;
const MAX_MINUTES: u8 = 59;
const MAX_SECONDS: u8 = 59;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PulldownSpecError {
    ZeroDenominator,
    ZeroNumerator,
    ArithmeticOverflow {
        operation: String,
    },
    UnsupportedCustomRatio {
        numerator: u64,
        denominator: u64,
    },
    InvalidCustomFrameRate {
        numerator: u32,
        denominator: u32,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    DropFrameNotSupported {
        frame_rate_label: String,
    },
    InvalidTimecodeComponent {
        field: String,
        value: u32,
        limit: u32,
    },
    DroppedFrameNumberForbidden {
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
    },
    InvalidTempoBpm {
        point_id: String,
        bpm_millibpm: i64,
    },
    NonMonotonicTempoMap {
        previous_sample: u64,
        current_sample: u64,
    },
    DuplicateIdentifier {
        entity_kind: String,
        id: String,
    },
    EmptyProjectName,
    EmptyConformChain,
    ZeroDurationReel,
    InvalidToleranceThreshold {
        field: String,
    },
    ManifestIntegrityMismatch {
        expected: u64,
        actual: u64,
    },
}

impl fmt::Display for PulldownSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroDenominator => write!(f, "有理数速率分母不能为零"),
            Self::ZeroNumerator => write!(f, "有理数速率分子不能为零"),
            Self::ArithmeticOverflow { operation } => {
                write!(f, "有理数或采样点换算发生溢出：{}", operation)
            }
            Self::UnsupportedCustomRatio {
                numerator,
                denominator,
            } => write!(
                f,
                "自定义拉升/拉降比例 {}/{} 超出允许范围（0.5x 至 2.0x）",
                numerator, denominator
            ),
            Self::InvalidCustomFrameRate {
                numerator,
                denominator,
            } => write!(
                f,
                "自定义视频帧率 {}/{} 非法（需满足正数且不超过 240 fps）",
                numerator, denominator
            ),
            Self::InvalidSampleRate { sample_rate_hz } => write!(
                f,
                "音频采样率 {} Hz 超出支持范围（{} Hz 至 {} Hz）",
                sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
            ),
            Self::DropFrameNotSupported { frame_rate_label } => write!(
                f,
                "帧率 {} 不支持丢帧时间码（Drop-Frame 仅适用于 29.97 与 59.94 fps）",
                frame_rate_label
            ),
            Self::InvalidTimecodeComponent {
                field,
                value,
                limit,
            } => write!(
                f,
                "SMPTE 时间码字段「{}」数值 {} 超出上限 {}",
                field, value, limit
            ),
            Self::DroppedFrameNumberForbidden {
                hours,
                minutes,
                seconds,
                frames,
            } => write!(
                f,
                "丢帧时间码 {:02}:{:02}:{:02};{:02} 命中被跳过的非法帧号",
                hours, minutes, seconds, frames
            ),
            Self::InvalidTempoBpm {
                point_id,
                bpm_millibpm,
            } => write!(
                f,
                "速度点「{}」的 BPM 数值非法（千分位值 {}，合法区间 10.0 至 999.0 BPM）",
                point_id, bpm_millibpm
            ),
            Self::NonMonotonicTempoMap {
                previous_sample,
                current_sample,
            } => write!(
                f,
                "速度映射表采样位置非单调递增：前一点 {}，当前点 {}",
                previous_sample, current_sample
            ),
            Self::DuplicateIdentifier { entity_kind, id } => {
                write!(f, "检测到重复的{}标识：「{}」", entity_kind, id)
            }
            Self::EmptyProjectName => write!(f, "工程名称不能为空"),
            Self::EmptyConformChain => write!(f, "往返速率换算链不能为空"),
            Self::ZeroDurationReel => write!(f, "漂移审计时长必须大于零"),
            Self::InvalidToleranceThreshold { field } => {
                write!(f, "漂移容差参数「{}」必须为正有限数值", field)
            }
            Self::ManifestIntegrityMismatch { expected, actual } => write!(
                f,
                "换算清单完整性校验失败：期望指纹 0x{:016x}，实际指纹 0x{:016x}",
                expected, actual
            ),
        }
    }
}

impl std::error::Error for PulldownSpecError {}

fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

fn mul_u128_wide(a: u128, b: u128) -> (u128, u128) {
    let a_lo = a as u64 as u128;
    let a_hi = a >> 64;
    let b_lo = b as u64 as u128;
    let b_hi = b >> 64;

    let lo_lo = a_lo * b_lo;
    let lo_hi = a_lo * b_hi;
    let hi_lo = a_hi * b_lo;
    let hi_hi = a_hi * b_hi;

    let mid_sum = (lo_lo >> 64) + (lo_hi & u64::MAX as u128) + (hi_lo & u64::MAX as u128);
    let low = (lo_lo & u64::MAX as u128) | ((mid_sum & u64::MAX as u128) << 64);
    let high = hi_hi + (lo_hi >> 64) + (hi_lo >> 64) + (mid_sum >> 64);
    (high, low)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RationalRate {
    numerator: u128,
    denominator: u128,
}

impl RationalRate {
    pub fn new(numerator: u128, denominator: u128) -> Result<Self, PulldownSpecError> {
        if denominator == 0 {
            return Err(PulldownSpecError::ZeroDenominator);
        }
        if numerator == 0 {
            return Err(PulldownSpecError::ZeroNumerator);
        }
        let g = gcd_u128(numerator, denominator);
        Ok(Self {
            numerator: numerator / g,
            denominator: denominator / g,
        })
    }

    pub fn from_integer(value: u128) -> Result<Self, PulldownSpecError> {
        Self::new(value, 1)
    }

    pub fn unity() -> Self {
        Self {
            numerator: 1,
            denominator: 1,
        }
    }

    pub fn numerator(&self) -> u128 {
        self.numerator
    }

    pub fn denominator(&self) -> u128 {
        self.denominator
    }

    pub fn is_unity(&self) -> bool {
        self.numerator == 1 && self.denominator == 1
    }

    pub fn reciprocal(&self) -> Self {
        Self {
            numerator: self.denominator,
            denominator: self.numerator,
        }
    }

    pub fn checked_mul(&self, rhs: Self) -> Result<Self, PulldownSpecError> {
        let g1 = gcd_u128(self.numerator, rhs.denominator);
        let g2 = gcd_u128(rhs.numerator, self.denominator);
        let num_a = self.numerator / g1;
        let den_b = rhs.denominator / g1;
        let num_b = rhs.numerator / g2;
        let den_a = self.denominator / g2;
        let numerator =
            num_a
                .checked_mul(num_b)
                .ok_or_else(|| PulldownSpecError::ArithmeticOverflow {
                    operation: String::from("有理数乘法分子溢出"),
                })?;
        let denominator =
            den_a
                .checked_mul(den_b)
                .ok_or_else(|| PulldownSpecError::ArithmeticOverflow {
                    operation: String::from("有理数乘法分母溢出"),
                })?;
        Self::new(numerator, denominator)
    }

    pub fn checked_div(&self, rhs: Self) -> Result<Self, PulldownSpecError> {
        self.checked_mul(rhs.reciprocal())
    }

    pub fn as_f64(&self) -> f64 {
        (self.numerator as f64) / (self.denominator as f64)
    }

    pub fn scale_u128_nearest(&self, value: u128) -> Result<u128, PulldownSpecError> {
        if value == 0 {
            return Ok(0);
        }
        let g = gcd_u128(value, self.denominator);
        let v = value / g;
        let d = self.denominator / g;
        let prod =
            v.checked_mul(self.numerator)
                .ok_or_else(|| PulldownSpecError::ArithmeticOverflow {
                    operation: String::from("采样点四舍五入缩放溢出"),
                })?;
        let half = d / 2;
        let rounded =
            prod.checked_add(half)
                .ok_or_else(|| PulldownSpecError::ArithmeticOverflow {
                    operation: String::from("采样点四舍五入进位溢出"),
                })?;
        Ok(rounded / d)
    }

    pub fn scale_u128_floor(&self, value: u128) -> Result<u128, PulldownSpecError> {
        if value == 0 {
            return Ok(0);
        }
        let g = gcd_u128(value, self.denominator);
        let v = value / g;
        let d = self.denominator / g;
        let prod =
            v.checked_mul(self.numerator)
                .ok_or_else(|| PulldownSpecError::ArithmeticOverflow {
                    operation: String::from("采样点向下取整缩放溢出"),
                })?;
        Ok(prod / d)
    }

    pub fn scale_u128_ceil(&self, value: u128) -> Result<u128, PulldownSpecError> {
        if value == 0 {
            return Ok(0);
        }
        let g = gcd_u128(value, self.denominator);
        let v = value / g;
        let d = self.denominator / g;
        let prod =
            v.checked_mul(self.numerator)
                .ok_or_else(|| PulldownSpecError::ArithmeticOverflow {
                    operation: String::from("采样点向上取整缩放溢出"),
                })?;
        let adjusted =
            prod.checked_add(d - 1)
                .ok_or_else(|| PulldownSpecError::ArithmeticOverflow {
                    operation: String::from("采样点向上取整进位溢出"),
                })?;
        Ok(adjusted / d)
    }

    pub fn scale_i128_nearest(&self, value: i128) -> Result<i128, PulldownSpecError> {
        let abs_val = value.unsigned_abs();
        let scaled = self.scale_u128_nearest(abs_val)?;
        let signed = i128::try_from(scaled).map_err(|_| PulldownSpecError::ArithmeticOverflow {
            operation: String::from("有符号采样点缩放超出 i128 范围"),
        })?;
        if value < 0 {
            signed
                .checked_neg()
                .ok_or_else(|| PulldownSpecError::ArithmeticOverflow {
                    operation: String::from("有符号采样点取反溢出"),
                })
        } else {
            Ok(signed)
        }
    }

    pub fn ppm_deviation_from_unity(&self) -> f64 {
        (self.as_f64() - 1.0) * 1_000_000.0
    }

    pub fn percent_change_from_unity(&self) -> f64 {
        (self.as_f64() - 1.0) * 100.0
    }

    pub fn pitch_shift_cents(&self) -> f64 {
        1200.0 * self.as_f64().log2()
    }

    pub fn pitch_shift_semitones(&self) -> f64 {
        12.0 * self.as_f64().log2()
    }

    pub fn format_ratio(&self) -> String {
        format!("{}/{}", self.numerator, self.denominator)
    }
}

impl Ord for RationalRate {
    fn cmp(&self, other: &Self) -> Ordering {
        let lhs = mul_u128_wide(self.numerator, other.denominator);
        let rhs = mul_u128_wide(other.numerator, self.denominator);
        lhs.cmp(&rhs)
    }
}

impl PartialOrd for RationalRate {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for RationalRate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.numerator, self.denominator)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TimecodeMode {
    NonDropFrame,
    DropFrame,
}

impl TimecodeMode {
    pub fn label(&self) -> &'static str {
        match self {
            Self::NonDropFrame => "NDF 非丢帧",
            Self::DropFrame => "DF 丢帧",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VideoFrameRate {
    Fps23976,
    Fps24,
    Fps25,
    Fps2997,
    Fps30,
    Fps48,
    Fps50,
    Fps5994,
    Fps60,
    Custom { numerator: u32, denominator: u32 },
}

impl VideoFrameRate {
    pub fn exact_fps(&self) -> Result<RationalRate, PulldownSpecError> {
        match *self {
            Self::Fps23976 => RationalRate::new(24_000, 1_001),
            Self::Fps24 => RationalRate::new(24, 1),
            Self::Fps25 => RationalRate::new(25, 1),
            Self::Fps2997 => RationalRate::new(30_000, 1_001),
            Self::Fps30 => RationalRate::new(30, 1),
            Self::Fps48 => RationalRate::new(48, 1),
            Self::Fps50 => RationalRate::new(50, 1),
            Self::Fps5994 => RationalRate::new(60_000, 1_001),
            Self::Fps60 => RationalRate::new(60, 1),
            Self::Custom {
                numerator,
                denominator,
            } => {
                if numerator == 0 || denominator == 0 {
                    return Err(PulldownSpecError::InvalidCustomFrameRate {
                        numerator,
                        denominator,
                    });
                }
                let rate = RationalRate::new(numerator as u128, denominator as u128)?;
                let max_fps = RationalRate::new(240, 1)?;
                if rate > max_fps {
                    return Err(PulldownSpecError::InvalidCustomFrameRate {
                        numerator,
                        denominator,
                    });
                }
                Ok(rate)
            }
        }
    }

    pub fn nominal_integer_fps(&self) -> Result<u32, PulldownSpecError> {
        match *self {
            Self::Fps23976 | Self::Fps24 => Ok(24),
            Self::Fps25 => Ok(25),
            Self::Fps2997 | Self::Fps30 => Ok(30),
            Self::Fps48 => Ok(48),
            Self::Fps50 => Ok(50),
            Self::Fps5994 | Self::Fps60 => Ok(60),
            Self::Custom { .. } => {
                let exact = self.exact_fps()?;
                let rounded = exact.scale_u128_nearest(1)?;
                u32::try_from(rounded.max(1)).map_err(|_| PulldownSpecError::ArithmeticOverflow {
                    operation: String::from("名义整数帧率转换溢出"),
                })
            }
        }
    }

    pub fn is_ntsc_fractional(&self) -> bool {
        matches!(self, Self::Fps23976 | Self::Fps2997 | Self::Fps5994)
    }

    pub fn supports_drop_frame(&self) -> bool {
        matches!(self, Self::Fps2997 | Self::Fps5994)
    }

    pub fn drop_frames_per_minute(&self) -> u32 {
        match self {
            Self::Fps2997 => 2,
            Self::Fps5994 => 4,
            _ => 0,
        }
    }

    pub fn default_timecode_mode(&self) -> TimecodeMode {
        if self.supports_drop_frame() {
            TimecodeMode::DropFrame
        } else {
            TimecodeMode::NonDropFrame
        }
    }

    pub fn label(&self) -> String {
        match *self {
            Self::Fps23976 => String::from("23.976 fps (24000/1001)"),
            Self::Fps24 => String::from("24 fps (True Film)"),
            Self::Fps25 => String::from("25 fps (PAL/EBU)"),
            Self::Fps2997 => String::from("29.97 fps (30000/1001)"),
            Self::Fps30 => String::from("30 fps"),
            Self::Fps48 => String::from("48 fps (HFR Film)"),
            Self::Fps50 => String::from("50 fps (PAL HFR)"),
            Self::Fps5994 => String::from("59.94 fps (60000/1001)"),
            Self::Fps60 => String::from("60 fps"),
            Self::Custom {
                numerator,
                denominator,
            } => format!("自定义帧率 ({}/{} fps)", numerator, denominator),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PullMode {
    None,
    NtscPullUp01,
    NtscPullDown01,
    PalFilmPullUp4,
    PalFilmPullDown4,
    PalNtscPullUp409,
    PalNtscPullDown409,
    Custom { numerator: u64, denominator: u64 },
}

impl PullMode {
    pub fn speed_ratio(&self) -> Result<RationalRate, PulldownSpecError> {
        match *self {
            Self::None => Ok(RationalRate::unity()),
            Self::NtscPullUp01 => RationalRate::new(1_001, 1_000),
            Self::NtscPullDown01 => RationalRate::new(1_000, 1_001),
            Self::PalFilmPullUp4 => RationalRate::new(25, 24),
            Self::PalFilmPullDown4 => RationalRate::new(24, 25),
            Self::PalNtscPullUp409 => RationalRate::new(1_001, 960),
            Self::PalNtscPullDown409 => RationalRate::new(960, 1_001),
            Self::Custom {
                numerator,
                denominator,
            } => {
                if numerator == 0 || denominator == 0 {
                    return Err(PulldownSpecError::UnsupportedCustomRatio {
                        numerator,
                        denominator,
                    });
                }
                let ratio = RationalRate::new(numerator as u128, denominator as u128)?;
                let min_ratio = RationalRate::new(MIN_CUSTOM_RATIO_NUM, MIN_CUSTOM_RATIO_DEN)?;
                let max_ratio = RationalRate::new(MAX_CUSTOM_RATIO_NUM, MAX_CUSTOM_RATIO_DEN)?;
                if ratio < min_ratio || ratio > max_ratio {
                    return Err(PulldownSpecError::UnsupportedCustomRatio {
                        numerator,
                        denominator,
                    });
                }
                Ok(ratio)
            }
        }
    }

    pub fn duration_ratio(&self) -> Result<RationalRate, PulldownSpecError> {
        Ok(self.speed_ratio()?.reciprocal())
    }

    pub fn from_exact_speed_ratio(ratio: RationalRate) -> Result<Self, PulldownSpecError> {
        let num = ratio.numerator();
        let den = ratio.denominator();
        let mode = match (num, den) {
            (1, 1) => Self::None,
            (1_001, 1_000) => Self::NtscPullUp01,
            (1_000, 1_001) => Self::NtscPullDown01,
            (25, 24) => Self::PalFilmPullUp4,
            (24, 25) => Self::PalFilmPullDown4,
            (1_001, 960) => Self::PalNtscPullUp409,
            (960, 1_001) => Self::PalNtscPullDown409,
            _ => {
                let n64 =
                    u64::try_from(num).map_err(|_| PulldownSpecError::ArithmeticOverflow {
                        operation: String::from("自定义拉升分子超出 u64 范围"),
                    })?;
                let d64 =
                    u64::try_from(den).map_err(|_| PulldownSpecError::ArithmeticOverflow {
                        operation: String::from("自定义拉升分母超出 u64 范围"),
                    })?;
                Self::Custom {
                    numerator: n64,
                    denominator: d64,
                }
            }
        };
        let _ = mode.speed_ratio()?;
        Ok(mode)
    }

    pub fn infer_from_frame_rates(
        source: VideoFrameRate,
        target: VideoFrameRate,
    ) -> Result<Self, PulldownSpecError> {
        let src_fps = source.exact_fps()?;
        let dst_fps = target.exact_fps()?;
        let speed = dst_fps.checked_div(src_fps)?;
        Self::from_exact_speed_ratio(speed)
    }

    pub fn inverse(&self) -> Result<Self, PulldownSpecError> {
        let inv = self.speed_ratio()?.reciprocal();
        Self::from_exact_speed_ratio(inv)
    }

    pub fn compose(&self, next: Self) -> Result<Self, PulldownSpecError> {
        let combined = self.speed_ratio()?.checked_mul(next.speed_ratio()?)?;
        Self::from_exact_speed_ratio(combined)
    }

    pub fn is_standard_ntsc_pull(&self) -> bool {
        matches!(self, Self::NtscPullUp01 | Self::NtscPullDown01)
    }

    pub fn is_pal_speed_change(&self) -> bool {
        matches!(
            self,
            Self::PalFilmPullUp4
                | Self::PalFilmPullDown4
                | Self::PalNtscPullUp409
                | Self::PalNtscPullDown409
        )
    }

    pub fn description(&self) -> String {
        match *self {
            Self::None => String::from("无拉升/拉降（1:1 原速同步）"),
            Self::NtscPullUp01 => {
                String::from("NTSC +0.1% 拉升（1001/1000，23.976→24 或 29.97→30）")
            }
            Self::NtscPullDown01 => {
                String::from("NTSC -0.1% 拉降（1000/1001，24→23.976 或 30→29.97）")
            }
            Self::PalFilmPullUp4 => String::from("PAL +4.1667% 胶片加速（25/24，24→25）"),
            Self::PalFilmPullDown4 => String::from("PAL -4.0% 胶片减速（24/25，25→24）"),
            Self::PalNtscPullUp409 => {
                String::from("PAL/NTSC 复合 +4.2708% 拉升（1001/960，23.976→25）")
            }
            Self::PalNtscPullDown409 => {
                String::from("PAL/NTSC 复合 -4.0959% 拉降（960/1001，25→23.976）")
            }
            Self::Custom {
                numerator,
                denominator,
            } => format!("自定义有理数速率变换（{}/{}）", numerator, denominator),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AudioConformStrategy {
    VarispeedClockPull,
    PitchPreservedTimeStretch,
    SampleRateReinterpret,
    TimecodeLockNoStretch,
}

impl AudioConformStrategy {
    pub fn label(&self) -> &'static str {
        match self {
            Self::VarispeedClockPull => "变速变调时钟拉升/拉降（Varispeed SRC）",
            Self::PitchPreservedTimeStretch => "保调时间伸缩（Pitch-Preserved Time-Stretch）",
            Self::SampleRateReinterpret => "采样率头重解释（无重采样零插值失真）",
            Self::TimecodeLockNoStretch => "时间码锚定重排（不伸缩音频本体）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClockSyncSource {
    InternalCrystal,
    WordClock48k,
    WordClock44k1,
    TriLevelSyncHd,
    BlackBurstNtsc,
    BlackBurstPal,
    PtpV2Smpte2059,
}

impl ClockSyncSource {
    pub fn label(&self) -> &'static str {
        match self {
            Self::InternalCrystal => "内部晶振主时钟",
            Self::WordClock48k => "外部 48 kHz Word Clock",
            Self::WordClock44k1 => "外部 44.1 kHz Word Clock",
            Self::TriLevelSyncHd => "HD 三电平视频同步（Tri-Level Sync）",
            Self::BlackBurstNtsc => "NTSC 黑场同步（Black Burst）",
            Self::BlackBurstPal => "PAL 黑场同步（Black Burst）",
            Self::PtpV2Smpte2059 => "SMPTE ST 2059 PTPv2 网络精密时钟",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PulledSampleRateReport {
    pub base_sample_rate_hz: u32,
    pub pull_mode: PullMode,
    pub effective_rate_exact: RationalRate,
    pub effective_rate_hz_f64: f64,
    pub nearest_integer_hz: u32,
    pub fractional_residual_hz: f64,
    pub src_conversion_ratio: RationalRate,
    pub ppm_deviation: f64,
    pub percent_change: f64,
    pub varispeed_pitch_shift_cents: f64,
    pub varispeed_pitch_shift_semitones: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HardwareLockStatus {
    NativeHardwareLock,
    RequiresSoftwareSrc,
    ReferenceMismatch,
}

impl HardwareLockStatus {
    pub fn label(&self) -> &'static str {
        match self {
            Self::NativeHardwareLock => "原生硬件时钟直锁",
            Self::RequiresSoftwareSrc => "需启用异步重采样或软件变速",
            Self::ReferenceMismatch => "视频/音频参考时钟制式不匹配",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HardwareSyncCompatibility {
    pub status: HardwareLockStatus,
    pub sync_source: ClockSyncSource,
    pub requires_async_src: bool,
    pub recommendation: String,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SmpteTimecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub drop_frame: bool,
}

impl SmpteTimecode {
    pub fn new(
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
        drop_frame: bool,
        fps: VideoFrameRate,
    ) -> Result<Self, PulldownSpecError> {
        let nominal = fps.nominal_integer_fps()?;
        if hours > MAX_HOURS {
            return Err(PulldownSpecError::InvalidTimecodeComponent {
                field: String::from("小时"),
                value: hours as u32,
                limit: MAX_HOURS as u32,
            });
        }
        if minutes > MAX_MINUTES {
            return Err(PulldownSpecError::InvalidTimecodeComponent {
                field: String::from("分钟"),
                value: minutes as u32,
                limit: MAX_MINUTES as u32,
            });
        }
        if seconds > MAX_SECONDS {
            return Err(PulldownSpecError::InvalidTimecodeComponent {
                field: String::from("秒"),
                value: seconds as u32,
                limit: MAX_SECONDS as u32,
            });
        }
        if (frames as u32) >= nominal {
            return Err(PulldownSpecError::InvalidTimecodeComponent {
                field: String::from("帧"),
                value: frames as u32,
                limit: nominal.saturating_sub(1),
            });
        }
        if drop_frame {
            if !fps.supports_drop_frame() {
                return Err(PulldownSpecError::DropFrameNotSupported {
                    frame_rate_label: fps.label(),
                });
            }
            let dropped = fps.drop_frames_per_minute();
            if seconds == 0 && minutes % 10 != 0 && (frames as u32) < dropped {
                return Err(PulldownSpecError::DroppedFrameNumberForbidden {
                    hours,
                    minutes,
                    seconds,
                    frames,
                });
            }
        }
        Ok(Self {
            hours,
            minutes,
            seconds,
            frames,
            drop_frame,
        })
    }

    pub fn to_frame_index(&self, fps: VideoFrameRate) -> Result<u64, PulldownSpecError> {
        let _ = Self::new(
            self.hours,
            self.minutes,
            self.seconds,
            self.frames,
            self.drop_frame,
            fps,
        )?;
        let nominal = fps.nominal_integer_fps()? as u64;
        let total_minutes = (self.hours as u64) * 60 + (self.minutes as u64);
        let raw_frames =
            ((total_minutes * 60) + (self.seconds as u64)) * nominal + (self.frames as u64);
        if self.drop_frame {
            let drop_per_min = fps.drop_frames_per_minute() as u64;
            let dropped_minutes = total_minutes - (total_minutes / 10);
            Ok(raw_frames - dropped_minutes * drop_per_min)
        } else {
            Ok(raw_frames)
        }
    }

    pub fn from_frame_index(
        frame_index: u64,
        fps: VideoFrameRate,
        mode: TimecodeMode,
    ) -> Result<Self, PulldownSpecError> {
        let nominal = fps.nominal_integer_fps()? as u64;
        match mode {
            TimecodeMode::NonDropFrame => {
                let total_seconds = frame_index / nominal;
                let frames = (frame_index % nominal) as u8;
                let seconds = (total_seconds % 60) as u8;
                let total_minutes = total_seconds / 60;
                let minutes = (total_minutes % 60) as u8;
                let hours = (total_minutes / 60) as u8;
                Self::new(hours, minutes, seconds, frames, false, fps)
            }
            TimecodeMode::DropFrame => {
                if !fps.supports_drop_frame() {
                    return Err(PulldownSpecError::DropFrameNotSupported {
                        frame_rate_label: fps.label(),
                    });
                }
                let drop = fps.drop_frames_per_minute() as u64;
                let frames_per_minute = nominal * 60 - drop;
                let frames_per_10_minutes = nominal * 600 - drop * 9;
                let ten_min_blocks = frame_index / frames_per_10_minutes;
                let rem = frame_index % frames_per_10_minutes;
                let adjusted = if rem < drop {
                    frame_index + drop * 9 * ten_min_blocks
                } else {
                    let extra_minutes = (rem - drop) / frames_per_minute;
                    frame_index + drop * (9 * ten_min_blocks + extra_minutes)
                };
                let total_seconds = adjusted / nominal;
                let frames = (adjusted % nominal) as u8;
                let seconds = (total_seconds % 60) as u8;
                let total_minutes = total_seconds / 60;
                let minutes = (total_minutes % 60) as u8;
                let hours = (total_minutes / 60) as u8;
                Self::new(hours, minutes, seconds, frames, true, fps)
            }
        }
    }

    pub fn format_smpte(&self) -> String {
        let sep = if self.drop_frame { ';' } else { ':' };
        format!(
            "{:02}:{:02}:{:02}{}{:02}",
            self.hours, self.minutes, self.seconds, sep, self.frames
        )
    }
}

impl fmt::Display for SmpteTimecode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.format_smpte())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DriftSeverity {
    WithinTolerance,
    WarningSubFrame,
    CriticalLipSyncFailure,
}

impl DriftSeverity {
    pub fn label(&self) -> &'static str {
        match self {
            Self::WithinTolerance => "在同步容差范围内",
            Self::WarningSubFrame => "亚帧级轻微漂移警告",
            Self::CriticalLipSyncFailure => "超出声画口型同步红线",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DriftAuditConfig {
    pub source_fps: VideoFrameRate,
    pub target_fps: VideoFrameRate,
    pub applied_pull: PullMode,
    pub sample_rate_hz: u32,
    pub reel_duration_seconds: u64,
    pub max_allowed_drift_ms: f64,
    pub max_allowed_drift_samples: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DriftAuditReport {
    pub source_samples: u64,
    pub expected_target_samples: u64,
    pub applied_target_samples: u64,
    pub residual_drift_samples: i64,
    pub residual_drift_ms: f64,
    pub residual_drift_frames: f64,
    pub uncompensated_drift_samples: i64,
    pub uncompensated_drift_ms: f64,
    pub severity: DriftSeverity,
    pub summary: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrackTimebase {
    MusicalBeatBased,
    LinearTimecodeLocked,
}

impl TrackTimebase {
    pub fn label(&self) -> &'static str {
        match self {
            Self::MusicalBeatBased => "音乐节拍时基（Beat-Based）",
            Self::LinearTimecodeLocked => "线性时间码锁定（Timecode-Locked）",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoMapPoint {
    pub point_id: String,
    pub sample_position: u64,
    pub bpm: f64,
    pub time_signature_num: u8,
    pub time_signature_den: u8,
    pub follow_video_pull: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConformClip {
    pub clip_id: String,
    pub track_name: String,
    pub timebase: TrackTimebase,
    pub start_sample: u64,
    pub duration_samples: u64,
    pub source_sample_rate_hz: u32,
    pub strategy: AudioConformStrategy,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConformCuePoint {
    pub cue_id: String,
    pub title: String,
    pub source_sample: u64,
    pub locked_to_picture: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConformProjectInput {
    pub project_name: String,
    pub source_fps: VideoFrameRate,
    pub target_fps: VideoFrameRate,
    pub pull_override: Option<PullMode>,
    pub project_sample_rate_hz: u32,
    pub target_timecode_mode: TimecodeMode,
    pub sync_source: ClockSyncSource,
    pub reel_duration_seconds: u64,
    pub max_allowed_drift_ms: f64,
    pub max_allowed_drift_samples: u64,
    pub tempo_map: Vec<TempoMapPoint>,
    pub clips: Vec<ConformClip>,
    pub cues: Vec<ConformCuePoint>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConformedTempoPoint {
    pub point_id: String,
    pub source_sample: u64,
    pub target_sample: u64,
    pub source_bpm: f64,
    pub target_bpm: f64,
    pub time_signature_num: u8,
    pub time_signature_den: u8,
    pub follow_video_pull: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConformedClip {
    pub clip_id: String,
    pub track_name: String,
    pub timebase: TrackTimebase,
    pub strategy: AudioConformStrategy,
    pub source_start_sample: u64,
    pub target_start_sample: u64,
    pub source_duration_samples: u64,
    pub target_duration_samples: u64,
    pub playback_speed_ratio: RationalRate,
    pub time_stretch_ratio: RationalRate,
    pub effective_pitch_shift_cents: f64,
    pub src_required: bool,
    pub target_start_timecode: SmpteTimecode,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConformedCuePoint {
    pub cue_id: String,
    pub title: String,
    pub source_sample: u64,
    pub target_sample: u64,
    pub source_timecode: SmpteTimecode,
    pub target_timecode: SmpteTimecode,
    pub locked_to_picture: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConformPlan {
    pub project_name: String,
    pub source_fps: VideoFrameRate,
    pub target_fps: VideoFrameRate,
    pub effective_pull: PullMode,
    pub speed_ratio: RationalRate,
    pub duration_ratio: RationalRate,
    pub project_sample_rate_hz: u32,
    pub target_timecode_mode: TimecodeMode,
    pub sample_rate_report: PulledSampleRateReport,
    pub hardware_compatibility: HardwareSyncCompatibility,
    pub drift_audit: DriftAuditReport,
    pub tempo_map: Vec<ConformedTempoPoint>,
    pub conformed_clips_by_id: BTreeMap<String, ConformedClip>,
    pub conformed_cues_by_id: BTreeMap<String, ConformedCuePoint>,
    pub strategy_counts: BTreeMap<AudioConformStrategy, usize>,
    pub warnings: BTreeMap<String, String>,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConformChainStep {
    pub stage_label: String,
    pub source_fps: VideoFrameRate,
    pub target_fps: VideoFrameRate,
    pub pull_mode: PullMode,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoundTripVerification {
    pub stage_count: usize,
    pub net_speed_ratio: RationalRate,
    pub net_duration_ratio: RationalRate,
    pub is_exact_lossless_cancel: bool,
    pub cumulative_pitch_shift_cents: f64,
    pub reference_reel_seconds: u64,
    pub reference_sample_rate_hz: u32,
    pub net_sample_delta: i64,
    pub stage_summaries: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PulldownConformManifest {
    pub spec_code: String,
    pub project_name: String,
    pub source_fps_label: String,
    pub target_fps_label: String,
    pub pull_description: String,
    pub speed_ratio_text: String,
    pub duration_ratio_text: String,
    pub clip_count: usize,
    pub cue_count: usize,
    pub tempo_point_count: usize,
    pub warning_count: usize,
    pub hardware_status: HardwareLockStatus,
    pub drift_severity: DriftSeverity,
    pub fingerprint: u64,
}

impl PulldownConformManifest {
    pub fn compute_fingerprint(&self) -> u64 {
        let mut h = Fnv1a64::new();
        h.update_str(&self.spec_code);
        h.update_str(&self.project_name);
        h.update_str(&self.source_fps_label);
        h.update_str(&self.target_fps_label);
        h.update_str(&self.pull_description);
        h.update_str(&self.speed_ratio_text);
        h.update_str(&self.duration_ratio_text);
        h.update_u64(self.clip_count as u64);
        h.update_u64(self.cue_count as u64);
        h.update_u64(self.tempo_point_count as u64);
        h.update_u64(self.warning_count as u64);
        h.update_str(self.hardware_status.label());
        h.update_str(self.drift_severity.label());
        h.finish()
    }

    pub fn verify_integrity(&self) -> Result<(), PulldownSpecError> {
        let actual = self.compute_fingerprint();
        if actual != self.fingerprint {
            return Err(PulldownSpecError::ManifestIntegrityMismatch {
                expected: self.fingerprint,
                actual,
            });
        }
        Ok(())
    }
}

struct Fnv1a64 {
    state: u64,
}

impl Fnv1a64 {
    fn new() -> Self {
        Self {
            state: FNV_OFFSET_BASIS,
        }
    }

    fn update_bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.state ^= b as u64;
            self.state = self.state.wrapping_mul(FNV_PRIME);
        }
    }

    fn update_str(&mut self, s: &str) {
        self.update_u64(s.len() as u64);
        self.update_bytes(s.as_bytes());
    }

    fn update_u64(&mut self, v: u64) {
        self.update_bytes(&v.to_le_bytes());
    }

    fn update_u128(&mut self, v: u128) {
        self.update_bytes(&v.to_le_bytes());
    }

    fn finish(&self) -> u64 {
        self.state
    }
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), PulldownSpecError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(PulldownSpecError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

pub struct PulldownSpecEngine;

impl PulldownSpecEngine {
    pub fn compute_pulled_sample_rate(
        base_sample_rate_hz: u32,
        pull_mode: PullMode,
    ) -> Result<PulledSampleRateReport, PulldownSpecError> {
        validate_sample_rate(base_sample_rate_hz)?;
        let speed = pull_mode.speed_ratio()?;
        let base_rational = RationalRate::from_integer(base_sample_rate_hz as u128)?;
        let effective_rate_exact = base_rational.checked_mul(speed)?;
        let effective_rate_hz_f64 = effective_rate_exact.as_f64();
        let nearest_u128 = effective_rate_exact.scale_u128_nearest(1)?;
        let nearest_integer_hz =
            u32::try_from(nearest_u128).map_err(|_| PulldownSpecError::ArithmeticOverflow {
                operation: String::from("拉升后采样率超出 u32 范围"),
            })?;
        let fractional_residual_hz = effective_rate_hz_f64 - (nearest_integer_hz as f64);
        let src_conversion_ratio = speed.reciprocal();

        Ok(PulledSampleRateReport {
            base_sample_rate_hz,
            pull_mode,
            effective_rate_exact,
            effective_rate_hz_f64,
            nearest_integer_hz,
            fractional_residual_hz,
            src_conversion_ratio,
            ppm_deviation: speed.ppm_deviation_from_unity(),
            percent_change: speed.percent_change_from_unity(),
            varispeed_pitch_shift_cents: speed.pitch_shift_cents(),
            varispeed_pitch_shift_semitones: speed.pitch_shift_semitones(),
        })
    }

    pub fn evaluate_hardware_sync(
        source_fps: VideoFrameRate,
        target_fps: VideoFrameRate,
        pull_mode: PullMode,
        base_sample_rate_hz: u32,
        sync_source: ClockSyncSource,
    ) -> Result<HardwareSyncCompatibility, PulldownSpecError> {
        validate_sample_rate(base_sample_rate_hz)?;
        let _ = source_fps.exact_fps()?;
        let _ = target_fps.exact_fps()?;
        let speed = pull_mode.speed_ratio()?;
        let ppm_abs = speed.ppm_deviation_from_unity().abs();
        let mut diagnostics = Vec::new();

        if matches!(sync_source, ClockSyncSource::BlackBurstPal) && target_fps.is_ntsc_fractional()
        {
            diagnostics.push(String::from(
                "目标帧率为 NTSC 分数帧率，无法由 PAL 黑场信号直接锁相",
            ));
            return Ok(HardwareSyncCompatibility {
                status: HardwareLockStatus::ReferenceMismatch,
                sync_source,
                requires_async_src: true,
                recommendation: String::from("请切换为 NTSC 黑场、三电平同步或启用软件 SRC 换算"),
                diagnostics,
            });
        }

        if matches!(sync_source, ClockSyncSource::BlackBurstNtsc)
            && matches!(target_fps, VideoFrameRate::Fps25 | VideoFrameRate::Fps50)
        {
            diagnostics.push(String::from(
                "目标帧率为 PAL 25/50 fps，与 NTSC 黑场同步基准冲突",
            ));
            return Ok(HardwareSyncCompatibility {
                status: HardwareLockStatus::ReferenceMismatch,
                sync_source,
                requires_async_src: true,
                recommendation: String::from("请切换为 PAL 黑场、三电平同步或 PTPv2 时钟源"),
                diagnostics,
            });
        }

        if matches!(sync_source, ClockSyncSource::WordClock44k1)
            && base_sample_rate_hz % 44_100 != 0
        {
            diagnostics.push(format!(
                "工程采样率 {} Hz 与 44.1 kHz 外部字时钟倍频族不匹配",
                base_sample_rate_hz
            ));
            return Ok(HardwareSyncCompatibility {
                status: HardwareLockStatus::ReferenceMismatch,
                sync_source,
                requires_async_src: true,
                recommendation: String::from("请切换至 48 kHz 字时钟或将工程重采样至 44.1 kHz 族"),
                diagnostics,
            });
        }

        if matches!(sync_source, ClockSyncSource::WordClock48k) && base_sample_rate_hz % 48_000 != 0
        {
            diagnostics.push(format!(
                "工程采样率 {} Hz 与 48 kHz 外部字时钟倍频族不匹配",
                base_sample_rate_hz
            ));
            return Ok(HardwareSyncCompatibility {
                status: HardwareLockStatus::ReferenceMismatch,
                sync_source,
                requires_async_src: true,
                recommendation: String::from("请切换至 44.1 kHz 字时钟或将工程重采样至 48 kHz 族"),
                diagnostics,
            });
        }

        if pull_mode.is_pal_speed_change() || ppm_abs > 1_500.0 {
            diagnostics.push(format!(
                "当前速率偏移 {:.2} ppm 超出常规硬件锁相环 ±1000 ppm 牵引范围",
                speed.ppm_deviation_from_unity()
            ));
            return Ok(HardwareSyncCompatibility {
                status: HardwareLockStatus::RequiresSoftwareSrc,
                sync_source,
                requires_async_src: true,
                recommendation: String::from(
                    "建议采用离线高质量 SRC 或保调时间伸缩，避免外部硬件时钟失锁",
                ),
                diagnostics,
            });
        }

        if pull_mode == PullMode::None {
            diagnostics.push(String::from("源帧率与目标帧率一致，无速率拉升偏移"));
            return Ok(HardwareSyncCompatibility {
                status: HardwareLockStatus::NativeHardwareLock,
                sync_source,
                requires_async_src: false,
                recommendation: String::from("可直接以当前时钟源 1:1 硬件锁定运行"),
                diagnostics,
            });
        }

        match sync_source {
            ClockSyncSource::TriLevelSyncHd
            | ClockSyncSource::PtpV2Smpte2059
            | ClockSyncSource::WordClock48k
            | ClockSyncSource::WordClock44k1
            | ClockSyncSource::BlackBurstNtsc
            | ClockSyncSource::BlackBurstPal => {
                diagnostics.push(format!(
                    "标准 ±0.1% NTSC 牵引（{:.2} ppm）处于专业广电主时钟支持区间",
                    speed.ppm_deviation_from_unity()
                ));
                Ok(HardwareSyncCompatibility {
                    status: HardwareLockStatus::NativeHardwareLock,
                    sync_source,
                    requires_async_src: false,
                    recommendation: String::from(
                        "可在同步发生器上开启 ±0.1% Pull-up/Pull-down 直接硬锁，或按需启用离线 SRC",
                    ),
                    diagnostics,
                })
            }
            ClockSyncSource::InternalCrystal => {
                diagnostics.push(String::from(
                    "内部晶振不支持外部视频帧锁相，±0.1% 牵引需经由软件重采样补偿",
                ));
                Ok(HardwareSyncCompatibility {
                    status: HardwareLockStatus::RequiresSoftwareSrc,
                    sync_source,
                    requires_async_src: true,
                    recommendation: String::from("建议开启离线重采样或在实时播放链路启用软件变速"),
                    diagnostics,
                })
            }
        }
    }

    pub fn frame_index_to_samples(
        frame_index: u64,
        fps: VideoFrameRate,
        sample_rate_hz: u32,
    ) -> Result<u64, PulldownSpecError> {
        validate_sample_rate(sample_rate_hz)?;
        let exact_fps = fps.exact_fps()?;
        let samples_per_frame =
            RationalRate::from_integer(sample_rate_hz as u128)?.checked_div(exact_fps)?;
        let scaled = samples_per_frame.scale_u128_nearest(frame_index as u128)?;
        u64::try_from(scaled).map_err(|_| PulldownSpecError::ArithmeticOverflow {
            operation: String::from("帧序号转采样点超出 u64 范围"),
        })
    }

    pub fn samples_to_frame_index(
        sample_position: u64,
        fps: VideoFrameRate,
        sample_rate_hz: u32,
    ) -> Result<u64, PulldownSpecError> {
        validate_sample_rate(sample_rate_hz)?;
        let exact_fps = fps.exact_fps()?;
        let frames_per_sample =
            exact_fps.checked_div(RationalRate::from_integer(sample_rate_hz as u128)?)?;
        let scaled = frames_per_sample.scale_u128_floor(sample_position as u128)?;
        u64::try_from(scaled).map_err(|_| PulldownSpecError::ArithmeticOverflow {
            operation: String::from("采样点转帧序号超出 u64 范围"),
        })
    }

    pub fn samples_to_timecode(
        sample_position: u64,
        fps: VideoFrameRate,
        sample_rate_hz: u32,
        mode: TimecodeMode,
    ) -> Result<SmpteTimecode, PulldownSpecError> {
        let frame_idx = Self::samples_to_frame_index(sample_position, fps, sample_rate_hz)?;
        SmpteTimecode::from_frame_index(frame_idx, fps, mode)
    }

    pub fn timecode_to_samples(
        timecode: SmpteTimecode,
        fps: VideoFrameRate,
        sample_rate_hz: u32,
    ) -> Result<u64, PulldownSpecError> {
        let frame_idx = timecode.to_frame_index(fps)?;
        Self::frame_index_to_samples(frame_idx, fps, sample_rate_hz)
    }

    pub fn audit_long_form_drift(
        config: &DriftAuditConfig,
    ) -> Result<DriftAuditReport, PulldownSpecError> {
        validate_sample_rate(config.sample_rate_hz)?;
        if config.reel_duration_seconds == 0 {
            return Err(PulldownSpecError::ZeroDurationReel);
        }
        if !config.max_allowed_drift_ms.is_finite() || config.max_allowed_drift_ms <= 0.0 {
            return Err(PulldownSpecError::InvalidToleranceThreshold {
                field: String::from("最大允许毫秒漂移"),
            });
        }
        if config.max_allowed_drift_samples == 0 {
            return Err(PulldownSpecError::InvalidToleranceThreshold {
                field: String::from("最大允许采样点漂移"),
            });
        }

        let source_samples = config
            .reel_duration_seconds
            .checked_mul(config.sample_rate_hz as u64)
            .ok_or_else(|| PulldownSpecError::ArithmeticOverflow {
                operation: String::from("长卷源采样总数计算溢出"),
            })?;

        let ideal_pull = PullMode::infer_from_frame_rates(config.source_fps, config.target_fps)?;
        let expected_duration_ratio = ideal_pull.duration_ratio()?;
        let applied_duration_ratio = config.applied_pull.duration_ratio()?;

        let expected_target_u128 =
            expected_duration_ratio.scale_u128_nearest(source_samples as u128)?;
        let applied_target_u128 =
            applied_duration_ratio.scale_u128_nearest(source_samples as u128)?;

        let expected_target_samples = u64::try_from(expected_target_u128).map_err(|_| {
            PulldownSpecError::ArithmeticOverflow {
                operation: String::from("期望目标采样点超出 u64 范围"),
            }
        })?;
        let applied_target_samples = u64::try_from(applied_target_u128).map_err(|_| {
            PulldownSpecError::ArithmeticOverflow {
                operation: String::from("实际目标采样点超出 u64 范围"),
            }
        })?;

        let residual_drift_samples =
            (applied_target_samples as i128) - (expected_target_samples as i128);
        let residual_drift_samples_i64 = i64::try_from(residual_drift_samples).map_err(|_| {
            PulldownSpecError::ArithmeticOverflow {
                operation: String::from("残余采样漂移超出 i64 范围"),
            }
        })?;

        let uncompensated_drift_i128 = (source_samples as i128) - (expected_target_samples as i128);
        let uncompensated_drift_samples =
            i64::try_from(uncompensated_drift_i128).map_err(|_| {
                PulldownSpecError::ArithmeticOverflow {
                    operation: String::from("未补偿采样漂移超出 i64 范围"),
                }
            })?;

        let sr_f64 = config.sample_rate_hz as f64;
        let residual_drift_ms = (residual_drift_samples_i64 as f64) * 1_000.0 / sr_f64;
        let uncompensated_drift_ms = (uncompensated_drift_samples as f64) * 1_000.0 / sr_f64;
        let target_fps_f64 = config.target_fps.exact_fps()?.as_f64();
        let residual_drift_frames = (residual_drift_ms / 1_000.0) * target_fps_f64;

        let abs_samples = residual_drift_samples_i64.unsigned_abs();
        let abs_ms = residual_drift_ms.abs();
        let severity = if abs_samples <= config.max_allowed_drift_samples
            && abs_ms <= config.max_allowed_drift_ms
        {
            DriftSeverity::WithinTolerance
        } else if residual_drift_frames.abs() < 0.5 {
            DriftSeverity::WarningSubFrame
        } else {
            DriftSeverity::CriticalLipSyncFailure
        };

        let summary = format!(
            "时长 {} 秒（{} Hz）：未补偿漂移 {:.3} ms（{} 采样），应用「{}」后残余漂移 {:.4} ms（{} 采样 / {:.4} 帧），评估结论：{}",
            config.reel_duration_seconds,
            config.sample_rate_hz,
            uncompensated_drift_ms,
            uncompensated_drift_samples,
            config.applied_pull.description(),
            residual_drift_ms,
            residual_drift_samples_i64,
            residual_drift_frames,
            severity.label()
        );

        Ok(DriftAuditReport {
            source_samples,
            expected_target_samples,
            applied_target_samples,
            residual_drift_samples: residual_drift_samples_i64,
            residual_drift_ms,
            residual_drift_frames,
            uncompensated_drift_samples,
            uncompensated_drift_ms,
            severity,
            summary,
        })
    }

    pub fn build_conform_plan(
        input: &ConformProjectInput,
    ) -> Result<ConformPlan, PulldownSpecError> {
        if input.project_name.trim().is_empty() {
            return Err(PulldownSpecError::EmptyProjectName);
        }
        validate_sample_rate(input.project_sample_rate_hz)?;
        if input.target_timecode_mode == TimecodeMode::DropFrame
            && !input.target_fps.supports_drop_frame()
        {
            return Err(PulldownSpecError::DropFrameNotSupported {
                frame_rate_label: input.target_fps.label(),
            });
        }

        let inferred_pull = PullMode::infer_from_frame_rates(input.source_fps, input.target_fps)?;
        let effective_pull = input.pull_override.unwrap_or(inferred_pull);
        let speed_ratio = effective_pull.speed_ratio()?;
        let duration_ratio = effective_pull.duration_ratio()?;

        let sample_rate_report =
            Self::compute_pulled_sample_rate(input.project_sample_rate_hz, effective_pull)?;
        let hardware_compatibility = Self::evaluate_hardware_sync(
            input.source_fps,
            input.target_fps,
            effective_pull,
            input.project_sample_rate_hz,
            input.sync_source,
        )?;
        let drift_audit = Self::audit_long_form_drift(&DriftAuditConfig {
            source_fps: input.source_fps,
            target_fps: input.target_fps,
            applied_pull: effective_pull,
            sample_rate_hz: input.project_sample_rate_hz,
            reel_duration_seconds: input.reel_duration_seconds,
            max_allowed_drift_ms: input.max_allowed_drift_ms,
            max_allowed_drift_samples: input.max_allowed_drift_samples,
        })?;

        let mut warnings = BTreeMap::new();
        if effective_pull != inferred_pull {
            warnings.insert(
                String::from("W_PULL_OVERRIDE"),
                format!(
                    "手动覆盖拉升模式为「{}」，与帧率推导默认模式「{}」不一致，请确认是否存在刻意速度偏差",
                    effective_pull.description(),
                    inferred_pull.description()
                ),
            );
        }
        if hardware_compatibility.status != HardwareLockStatus::NativeHardwareLock {
            warnings.insert(
                String::from("W_HARDWARE_SYNC"),
                format!(
                    "硬件时钟状态为「{}」：{}",
                    hardware_compatibility.status.label(),
                    hardware_compatibility.recommendation
                ),
            );
        }
        if drift_audit.severity != DriftSeverity::WithinTolerance {
            warnings.insert(
                String::from("W_LONG_FORM_DRIFT"),
                drift_audit.summary.clone(),
            );
        }

        let mut seen_tempo_ids = BTreeSet::new();
        let mut tempo_map = Vec::with_capacity(input.tempo_map.len());
        let mut prev_sample: Option<u64> = None;
        for pt in &input.tempo_map {
            if !seen_tempo_ids.insert(pt.point_id.clone()) {
                return Err(PulldownSpecError::DuplicateIdentifier {
                    entity_kind: String::from("速度点"),
                    id: pt.point_id.clone(),
                });
            }
            if !pt.bpm.is_finite() || pt.bpm < MIN_BPM || pt.bpm > MAX_BPM {
                let millibpm = if pt.bpm.is_finite() {
                    (pt.bpm * 1_000.0) as i64
                } else {
                    -1
                };
                return Err(PulldownSpecError::InvalidTempoBpm {
                    point_id: pt.point_id.clone(),
                    bpm_millibpm: millibpm,
                });
            }
            if let Some(prev) = prev_sample
                && pt.sample_position < prev
            {
                return Err(PulldownSpecError::NonMonotonicTempoMap {
                    previous_sample: prev,
                    current_sample: pt.sample_position,
                });
            }
            prev_sample = Some(pt.sample_position);

            let target_sample_u128 =
                duration_ratio.scale_u128_nearest(pt.sample_position as u128)?;
            let target_sample = u64::try_from(target_sample_u128).map_err(|_| {
                PulldownSpecError::ArithmeticOverflow {
                    operation: String::from("速度点目标采样位置溢出"),
                }
            })?;
            let target_bpm = if pt.follow_video_pull {
                pt.bpm * speed_ratio.as_f64()
            } else {
                pt.bpm
            };

            tempo_map.push(ConformedTempoPoint {
                point_id: pt.point_id.clone(),
                source_sample: pt.sample_position,
                target_sample,
                source_bpm: pt.bpm,
                target_bpm,
                time_signature_num: pt.time_signature_num,
                time_signature_den: pt.time_signature_den,
                follow_video_pull: pt.follow_video_pull,
            });
        }

        let mut conformed_clips_by_id = BTreeMap::new();
        let mut strategy_counts = BTreeMap::new();
        for clip in &input.clips {
            if conformed_clips_by_id.contains_key(&clip.clip_id) {
                return Err(PulldownSpecError::DuplicateIdentifier {
                    entity_kind: String::from("音频片段"),
                    id: clip.clip_id.clone(),
                });
            }
            validate_sample_rate(clip.source_sample_rate_hz)?;

            let target_start_u128 = duration_ratio.scale_u128_nearest(clip.start_sample as u128)?;
            let target_start_sample = u64::try_from(target_start_u128).map_err(|_| {
                PulldownSpecError::ArithmeticOverflow {
                    operation: String::from("片段起始采样点换算溢出"),
                }
            })?;

            let (
                target_duration_samples,
                playback_speed_ratio,
                time_stretch_ratio,
                pitch_cents,
                src_required,
            ) = match clip.strategy {
                AudioConformStrategy::VarispeedClockPull => {
                    let dur = duration_ratio.scale_u128_nearest(clip.duration_samples as u128)?;
                    let dur_u64 =
                        u64::try_from(dur).map_err(|_| PulldownSpecError::ArithmeticOverflow {
                            operation: String::from("变速片段时长换算溢出"),
                        })?;
                    (
                        dur_u64,
                        speed_ratio,
                        duration_ratio,
                        speed_ratio.pitch_shift_cents(),
                        !speed_ratio.is_unity()
                            || clip.source_sample_rate_hz != input.project_sample_rate_hz,
                    )
                }
                AudioConformStrategy::PitchPreservedTimeStretch => {
                    let dur = duration_ratio.scale_u128_nearest(clip.duration_samples as u128)?;
                    let dur_u64 =
                        u64::try_from(dur).map_err(|_| PulldownSpecError::ArithmeticOverflow {
                            operation: String::from("保调伸缩片段时长换算溢出"),
                        })?;
                    (
                        dur_u64,
                        speed_ratio,
                        duration_ratio,
                        0.0,
                        clip.source_sample_rate_hz != input.project_sample_rate_hz,
                    )
                }
                AudioConformStrategy::SampleRateReinterpret => {
                    let dur = duration_ratio.scale_u128_nearest(clip.duration_samples as u128)?;
                    let dur_u64 =
                        u64::try_from(dur).map_err(|_| PulldownSpecError::ArithmeticOverflow {
                            operation: String::from("重解释片段时长换算溢出"),
                        })?;
                    (
                        dur_u64,
                        speed_ratio,
                        duration_ratio,
                        speed_ratio.pitch_shift_cents(),
                        false,
                    )
                }
                AudioConformStrategy::TimecodeLockNoStretch => (
                    clip.duration_samples,
                    RationalRate::unity(),
                    RationalRate::unity(),
                    0.0,
                    clip.source_sample_rate_hz != input.project_sample_rate_hz,
                ),
            };

            let target_start_timecode = Self::samples_to_timecode(
                target_start_sample,
                input.target_fps,
                input.project_sample_rate_hz,
                input.target_timecode_mode,
            )?;

            if clip.timebase == TrackTimebase::MusicalBeatBased
                && clip.strategy == AudioConformStrategy::VarispeedClockPull
                && speed_ratio.pitch_shift_cents().abs() >= 25.0
            {
                warnings.insert(
                    format!("W_MUSICAL_PITCH_{}", clip.clip_id),
                    format!(
                        "音乐轨片段「{}」使用变速变调策略导致 {:.2} 音分移调，建议改用保调时间伸缩以保持乐器定音",
                        clip.clip_id,
                        speed_ratio.pitch_shift_cents()
                    ),
                );
            }

            *strategy_counts.entry(clip.strategy).or_insert(0) += 1;
            conformed_clips_by_id.insert(
                clip.clip_id.clone(),
                ConformedClip {
                    clip_id: clip.clip_id.clone(),
                    track_name: clip.track_name.clone(),
                    timebase: clip.timebase,
                    strategy: clip.strategy,
                    source_start_sample: clip.start_sample,
                    target_start_sample,
                    source_duration_samples: clip.duration_samples,
                    target_duration_samples,
                    playback_speed_ratio,
                    time_stretch_ratio,
                    effective_pitch_shift_cents: pitch_cents,
                    src_required,
                    target_start_timecode,
                },
            );
        }

        let source_tc_mode = input.source_fps.default_timecode_mode();
        let mut conformed_cues_by_id = BTreeMap::new();
        for cue in &input.cues {
            if conformed_cues_by_id.contains_key(&cue.cue_id) {
                return Err(PulldownSpecError::DuplicateIdentifier {
                    entity_kind: String::from("标记点"),
                    id: cue.cue_id.clone(),
                });
            }
            let target_sample = if cue.locked_to_picture {
                let s = duration_ratio.scale_u128_nearest(cue.source_sample as u128)?;
                u64::try_from(s).map_err(|_| PulldownSpecError::ArithmeticOverflow {
                    operation: String::from("画面锚定标记点采样位置溢出"),
                })?
            } else {
                cue.source_sample
            };
            let source_timecode = Self::samples_to_timecode(
                cue.source_sample,
                input.source_fps,
                input.project_sample_rate_hz,
                source_tc_mode,
            )?;
            let target_timecode = Self::samples_to_timecode(
                target_sample,
                input.target_fps,
                input.project_sample_rate_hz,
                input.target_timecode_mode,
            )?;

            conformed_cues_by_id.insert(
                cue.cue_id.clone(),
                ConformedCuePoint {
                    cue_id: cue.cue_id.clone(),
                    title: cue.title.clone(),
                    source_sample: cue.source_sample,
                    target_sample,
                    source_timecode,
                    target_timecode,
                    locked_to_picture: cue.locked_to_picture,
                },
            );
        }

        let mut plan = ConformPlan {
            project_name: input.project_name.clone(),
            source_fps: input.source_fps,
            target_fps: input.target_fps,
            effective_pull,
            speed_ratio,
            duration_ratio,
            project_sample_rate_hz: input.project_sample_rate_hz,
            target_timecode_mode: input.target_timecode_mode,
            sample_rate_report,
            hardware_compatibility,
            drift_audit,
            tempo_map,
            conformed_clips_by_id,
            conformed_cues_by_id,
            strategy_counts,
            warnings,
            fingerprint: 0,
        };
        plan.fingerprint = Self::compute_plan_fingerprint(&plan);
        Ok(plan)
    }

    pub fn compute_plan_fingerprint(plan: &ConformPlan) -> u64 {
        let mut h = Fnv1a64::new();
        h.update_str("ARCH-W320");
        h.update_str(&plan.project_name);
        h.update_str(&plan.source_fps.label());
        h.update_str(&plan.target_fps.label());
        h.update_u128(plan.speed_ratio.numerator());
        h.update_u128(plan.speed_ratio.denominator());
        h.update_u64(plan.project_sample_rate_hz as u64);
        h.update_str(plan.target_timecode_mode.label());
        h.update_str(plan.hardware_compatibility.status.label());
        h.update_str(plan.drift_audit.severity.label());
        h.update_u64(plan.drift_audit.expected_target_samples);
        h.update_u64(plan.drift_audit.applied_target_samples);

        h.update_u64(plan.tempo_map.len() as u64);
        for pt in &plan.tempo_map {
            h.update_str(&pt.point_id);
            h.update_u64(pt.source_sample);
            h.update_u64(pt.target_sample);
            h.update_u64((pt.target_bpm * 10_000.0).round() as u64);
        }

        h.update_u64(plan.conformed_clips_by_id.len() as u64);
        for (id, clip) in &plan.conformed_clips_by_id {
            h.update_str(id);
            h.update_u64(clip.target_start_sample);
            h.update_u64(clip.target_duration_samples);
            h.update_u128(clip.playback_speed_ratio.numerator());
            h.update_u128(clip.playback_speed_ratio.denominator());
            h.update_str(&clip.target_start_timecode.format_smpte());
        }

        h.update_u64(plan.conformed_cues_by_id.len() as u64);
        for (id, cue) in &plan.conformed_cues_by_id {
            h.update_str(id);
            h.update_u64(cue.target_sample);
            h.update_str(&cue.target_timecode.format_smpte());
        }

        h.update_u64(plan.warnings.len() as u64);
        for (code, msg) in &plan.warnings {
            h.update_str(code);
            h.update_str(msg);
        }
        h.finish()
    }

    pub fn export_manifest(plan: &ConformPlan) -> PulldownConformManifest {
        let mut manifest = PulldownConformManifest {
            spec_code: String::from("ARCH-W320"),
            project_name: plan.project_name.clone(),
            source_fps_label: plan.source_fps.label(),
            target_fps_label: plan.target_fps.label(),
            pull_description: plan.effective_pull.description(),
            speed_ratio_text: plan.speed_ratio.format_ratio(),
            duration_ratio_text: plan.duration_ratio.format_ratio(),
            clip_count: plan.conformed_clips_by_id.len(),
            cue_count: plan.conformed_cues_by_id.len(),
            tempo_point_count: plan.tempo_map.len(),
            warning_count: plan.warnings.len(),
            hardware_status: plan.hardware_compatibility.status,
            drift_severity: plan.drift_audit.severity,
            fingerprint: 0,
        };
        manifest.fingerprint = manifest.compute_fingerprint();
        manifest
    }

    pub fn verify_round_trip_chain(
        steps: &[ConformChainStep],
        reference_reel_seconds: u64,
        reference_sample_rate_hz: u32,
    ) -> Result<RoundTripVerification, PulldownSpecError> {
        if steps.is_empty() {
            return Err(PulldownSpecError::EmptyConformChain);
        }
        if reference_reel_seconds == 0 {
            return Err(PulldownSpecError::ZeroDurationReel);
        }
        validate_sample_rate(reference_sample_rate_hz)?;

        let mut net_speed = RationalRate::unity();
        let mut stage_summaries = Vec::with_capacity(steps.len());

        for step in steps {
            let _ = step.source_fps.exact_fps()?;
            let _ = step.target_fps.exact_fps()?;
            let step_speed = step.pull_mode.speed_ratio()?;
            net_speed = net_speed.checked_mul(step_speed)?;
            stage_summaries.push(format!(
                "阶段「{}」：{} → {}，拉升比例 {}（{:+.4}% / {:+.2} 音分）",
                step.stage_label,
                step.source_fps.label(),
                step.target_fps.label(),
                step_speed.format_ratio(),
                step_speed.percent_change_from_unity(),
                step_speed.pitch_shift_cents()
            ));
        }

        let net_duration = net_speed.reciprocal();
        let ref_samples = reference_reel_seconds
            .checked_mul(reference_sample_rate_hz as u64)
            .ok_or_else(|| PulldownSpecError::ArithmeticOverflow {
                operation: String::from("往返参考采样数溢出"),
            })?;
        let final_samples_u128 = net_duration.scale_u128_nearest(ref_samples as u128)?;
        let delta_i128 = (final_samples_u128 as i128) - (ref_samples as i128);
        let net_sample_delta =
            i64::try_from(delta_i128).map_err(|_| PulldownSpecError::ArithmeticOverflow {
                operation: String::from("往返采样差值超出 i64 范围"),
            })?;

        Ok(RoundTripVerification {
            stage_count: steps.len(),
            net_speed_ratio: net_speed,
            net_duration_ratio: net_duration,
            is_exact_lossless_cancel: net_speed.is_unity(),
            cumulative_pitch_shift_cents: net_speed.pitch_shift_cents(),
            reference_reel_seconds,
            reference_sample_rate_hz,
            net_sample_delta,
            stage_summaries,
        })
    }

    pub fn render_chinese_summary(plan: &ConformPlan) -> String {
        format!(
            "[ARCH-W320] 工程「{}」速率换算方案：{} → {}，模式「{}」，速度比 {}，时长比 {}，等效采样率 {:.3} Hz（{:+.2} ppm / {:+.2} 音分），硬件时钟：{}，片段 {} 条，标记 {} 条，速度点 {} 个，告警 {} 项，指纹 0x{:016x}",
            plan.project_name,
            plan.source_fps.label(),
            plan.target_fps.label(),
            plan.effective_pull.description(),
            plan.speed_ratio.format_ratio(),
            plan.duration_ratio.format_ratio(),
            plan.sample_rate_report.effective_rate_hz_f64,
            plan.sample_rate_report.ppm_deviation,
            plan.sample_rate_report.varispeed_pitch_shift_cents,
            plan.hardware_compatibility.status.label(),
            plan.conformed_clips_by_id.len(),
            plan.conformed_cues_by_id.len(),
            plan.tempo_map.len(),
            plan.warnings.len(),
            plan.fingerprint
        )
    }
}

#[cfg(test)]
mod tests;
