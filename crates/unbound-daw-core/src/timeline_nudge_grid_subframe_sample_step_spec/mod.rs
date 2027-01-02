use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NudgeGridError {
    InvalidSampleRate(u32),
    InvalidPpq(u32),
    InvalidTempo(u64),
    InvalidTimeSignature { num: u8, den: u8 },
    InvalidFrameRate { num: u32, den: u32 },
    InvalidSubframeConfig { per_frame: u32, sub_ticks: u32 },
    InvalidStepCount(u64),
    InvalidMultiplier { num: u32, den: u32 },
    InvalidDivision { num: u32, den: u32 },
    InvalidSubSampleFraction { num: u32, den: u32 },
    ArithmeticOverflow,
    InvalidRange { min: i64, max: i64 },
    InvalidItemLabel,
    DuplicateItemId(u64),
    ItemNotFound(u64),
    ItemLocked(u64),
    EmptySelection,
    EmptyPresetName,
    PresetNotFound(String),
    HistoryEmpty(&'static str),
    SnapshotChecksumMismatch { expected: u64, actual: u64 },
    BoundaryViolation { id: u64, target: i64 },
}

impl NudgeGridError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate(_) => "采样率超出允许范围（8000 至 768000 Hz）",
            Self::InvalidPpq(_) => "每四分音符分辨率超出允许范围（24 至 15360）",
            Self::InvalidTempo(_) => "速度值超出允许范围（10.000 至 999.000 BPM）",
            Self::InvalidTimeSignature { .. } => "拍号分子或分母非法（分母须为 1 至 32 的 2 的幂）",
            Self::InvalidFrameRate { .. } => "帧率分子或分母非法（须为正整数且满足范围约束）",
            Self::InvalidSubframeConfig { .. } => {
                "子帧配置非法（每帧子帧数与细分刻度均须在 1 至 1000 之间）"
            }
            Self::InvalidStepCount(_) => "微调步数须为大于零的正整数",
            Self::InvalidMultiplier { .. } => "微调倍率分子与分母均须为大于零的正整数",
            Self::InvalidDivision { .. } => "音符时值分割分子与分母均须为大于零的正整数",
            Self::InvalidSubSampleFraction { .. } => {
                "子采样分数非法（分母须大于零且分子须小于分母）"
            }
            Self::ArithmeticOverflow => "时间轴整数换算发生溢出",
            Self::InvalidRange { .. } => "时间轴边界区间非法（下界不得大于上界）",
            Self::InvalidItemLabel => "时间轴对象名称不得为空",
            Self::DuplicateItemId(_) => "时间轴对象标识已存在",
            Self::ItemNotFound(_) => "未找到指定的时间轴对象",
            Self::ItemLocked(_) => "目标时间轴对象已锁定，无法微调",
            Self::EmptySelection => "当前未选中任何时间轴对象",
            Self::EmptyPresetName => "微调预设名称不得为空",
            Self::PresetNotFound(_) => "未找到指定的微调预设",
            Self::HistoryEmpty("undo") => "没有可撤销的微调历史记录",
            Self::HistoryEmpty(_) => "没有可重做的微调历史记录",
            Self::SnapshotChecksumMismatch { .. } => "微调引擎快照校验和不匹配，数据可能已损坏",
            Self::BoundaryViolation { .. } => "微调目标位置超出对象允许的边界约束",
        }
    }
}

impl fmt::Display for NudgeGridError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message_zh())
    }
}

impl std::error::Error for NudgeGridError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TimecodeRate {
    Fps23976,
    Fps24,
    Fps25,
    Fps2997Ndf,
    Fps2997Df,
    Fps30,
    Fps48,
    Fps50,
    Fps5994Ndf,
    Fps5994Df,
    Fps60,
    Custom {
        fps_num: u32,
        fps_den: u32,
        drop_frame: bool,
    },
}

impl TimecodeRate {
    pub fn ratio(&self) -> Result<(u32, u32), NudgeGridError> {
        let (num, den) = match *self {
            Self::Fps23976 => (24_000, 1_001),
            Self::Fps24 => (24, 1),
            Self::Fps25 => (25, 1),
            Self::Fps2997Ndf | Self::Fps2997Df => (30_000, 1_001),
            Self::Fps30 => (30, 1),
            Self::Fps48 => (48, 1),
            Self::Fps50 => (50, 1),
            Self::Fps5994Ndf | Self::Fps5994Df => (60_000, 1_001),
            Self::Fps60 => (60, 1),
            Self::Custom {
                fps_num, fps_den, ..
            } => {
                if fps_num == 0 || fps_den == 0 || fps_num > 240_000 || fps_den > 10_000 {
                    return Err(NudgeGridError::InvalidFrameRate {
                        num: fps_num,
                        den: fps_den,
                    });
                }
                (fps_num, fps_den)
            }
        };
        Ok((num, den))
    }

    pub fn is_drop_frame(&self) -> bool {
        matches!(
            *self,
            Self::Fps2997Df
                | Self::Fps5994Df
                | Self::Custom {
                    drop_frame: true,
                    ..
                }
        )
    }

    pub fn nominal_fps(&self) -> Result<u32, NudgeGridError> {
        let (num, den) = self.ratio()?;
        Ok((num + den / 2) / den)
    }

    pub fn code_tag(&self) -> u8 {
        match *self {
            Self::Fps23976 => 1,
            Self::Fps24 => 2,
            Self::Fps25 => 3,
            Self::Fps2997Ndf => 4,
            Self::Fps2997Df => 5,
            Self::Fps30 => 6,
            Self::Fps48 => 7,
            Self::Fps50 => 8,
            Self::Fps5994Ndf => 9,
            Self::Fps5994Df => 10,
            Self::Fps60 => 11,
            Self::Custom { .. } => 12,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SubframeConfig {
    pub subframes_per_frame: u32,
    pub sub_ticks_per_subframe: u32,
}

impl SubframeConfig {
    pub fn new(
        subframes_per_frame: u32,
        sub_ticks_per_subframe: u32,
    ) -> Result<Self, NudgeGridError> {
        if subframes_per_frame == 0
            || subframes_per_frame > 1_000
            || sub_ticks_per_subframe == 0
            || sub_ticks_per_subframe > 1_000
        {
            return Err(NudgeGridError::InvalidSubframeConfig {
                per_frame: subframes_per_frame,
                sub_ticks: sub_ticks_per_subframe,
            });
        }
        Ok(Self {
            subframes_per_frame,
            sub_ticks_per_subframe,
        })
    }

    pub fn standard_smpte() -> Self {
        Self {
            subframes_per_frame: 80,
            sub_ticks_per_subframe: 1,
        }
    }

    pub fn centiframe() -> Self {
        Self {
            subframes_per_frame: 100,
            sub_ticks_per_subframe: 1,
        }
    }

    pub fn total_ticks_per_frame(&self) -> Result<u64, NudgeGridError> {
        (self.subframes_per_frame as u64)
            .checked_mul(self.sub_ticks_per_subframe as u64)
            .ok_or(NudgeGridError::ArithmeticOverflow)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimebaseConfig {
    pub sample_rate_hz: u32,
    pub ppq: u32,
    pub tempo_mbpm: u64,
    pub time_sig_num: u8,
    pub time_sig_den: u8,
    pub frame_rate: TimecodeRate,
    pub subframe: SubframeConfig,
}

impl TimebaseConfig {
    pub fn new(
        sample_rate_hz: u32,
        ppq: u32,
        tempo_mbpm: u64,
        time_sig_num: u8,
        time_sig_den: u8,
        frame_rate: TimecodeRate,
        subframe: SubframeConfig,
    ) -> Result<Self, NudgeGridError> {
        if !(8_000..=768_000).contains(&sample_rate_hz) {
            return Err(NudgeGridError::InvalidSampleRate(sample_rate_hz));
        }
        if !(24..=15_360).contains(&ppq) {
            return Err(NudgeGridError::InvalidPpq(ppq));
        }
        if !(10_000..=999_000).contains(&tempo_mbpm) {
            return Err(NudgeGridError::InvalidTempo(tempo_mbpm));
        }
        if time_sig_num == 0
            || time_sig_num > 64
            || time_sig_den == 0
            || time_sig_den > 32
            || !time_sig_den.is_power_of_two()
        {
            return Err(NudgeGridError::InvalidTimeSignature {
                num: time_sig_num,
                den: time_sig_den,
            });
        }
        let _ = frame_rate.ratio()?;
        let _ = SubframeConfig::new(
            subframe.subframes_per_frame,
            subframe.sub_ticks_per_subframe,
        )?;
        Ok(Self {
            sample_rate_hz,
            ppq,
            tempo_mbpm,
            time_sig_num,
            time_sig_den,
            frame_rate,
            subframe,
        })
    }

    pub fn studio_48k_default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            ppq: 960,
            tempo_mbpm: 120_000,
            time_sig_num: 4,
            time_sig_den: 4,
            frame_rate: TimecodeRate::Fps2997Df,
            subframe: SubframeConfig::standard_smpte(),
        }
    }

    pub fn validate(&self) -> Result<(), NudgeGridError> {
        let _ = Self::new(
            self.sample_rate_hz,
            self.ppq,
            self.tempo_mbpm,
            self.time_sig_num,
            self.time_sig_den,
            self.frame_rate,
            self.subframe,
        )?;
        Ok(())
    }

    pub fn samples_per_frame_ratio(&self) -> Result<(u128, u128), NudgeGridError> {
        let (fps_num, fps_den) = self.frame_rate.ratio()?;
        let num = (self.sample_rate_hz as u128)
            .checked_mul(fps_den as u128)
            .ok_or(NudgeGridError::ArithmeticOverflow)?;
        Ok((num, fps_num as u128))
    }

    pub fn samples_per_subframe_ratio(&self) -> Result<(u128, u128), NudgeGridError> {
        let (num, den) = self.samples_per_frame_ratio()?;
        let full_den = den
            .checked_mul(self.subframe.subframes_per_frame as u128)
            .ok_or(NudgeGridError::ArithmeticOverflow)?;
        Ok((num, full_den))
    }

    pub fn samples_per_tick_ratio(&self) -> Result<(u128, u128), NudgeGridError> {
        let num = (self.sample_rate_hz as u128)
            .checked_mul(60_000)
            .ok_or(NudgeGridError::ArithmeticOverflow)?;
        let den = (self.tempo_mbpm as u128)
            .checked_mul(self.ppq as u128)
            .ok_or(NudgeGridError::ArithmeticOverflow)?;
        Ok((num, den))
    }

    pub fn ticks_per_bar(&self) -> Result<u64, NudgeGridError> {
        let quarter_ticks = (self.ppq as u64)
            .checked_mul(4)
            .ok_or(NudgeGridError::ArithmeticOverflow)?;
        let scaled = quarter_ticks
            .checked_mul(self.time_sig_num as u64)
            .ok_or(NudgeGridError::ArithmeticOverflow)?;
        Ok(scaled / (self.time_sig_den as u64))
    }

    pub fn ticks_per_beat(&self) -> Result<u64, NudgeGridError> {
        let quarter_ticks = (self.ppq as u64)
            .checked_mul(4)
            .ok_or(NudgeGridError::ArithmeticOverflow)?;
        Ok(quarter_ticks / (self.time_sig_den as u64))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NudgeUnit {
    Sample,
    SubSample { denom: u32 },
    Microsecond,
    Millisecond,
    Subframe,
    Frame,
    Tick,
    MusicalDivision { numerator: u32, denominator: u32 },
}

impl NudgeUnit {
    pub fn validate(&self) -> Result<(), NudgeGridError> {
        match *self {
            Self::SubSample { denom } => {
                if denom == 0 || denom > 65_536 {
                    return Err(NudgeGridError::InvalidSubSampleFraction { num: 0, den: denom });
                }
            }
            Self::MusicalDivision {
                numerator,
                denominator,
            } => {
                if numerator == 0 || denominator == 0 || numerator > 1_024 || denominator > 1_024 {
                    return Err(NudgeGridError::InvalidDivision {
                        num: numerator,
                        den: denominator,
                    });
                }
            }
            _ => {}
        }
        Ok(())
    }

    pub fn label_zh(&self) -> &'static str {
        match *self {
            Self::Sample => "采样点",
            Self::SubSample { .. } => "子采样",
            Self::Microsecond => "微秒",
            Self::Millisecond => "毫秒",
            Self::Subframe => "子帧",
            Self::Frame => "帧",
            Self::Tick => "MIDI刻度",
            Self::MusicalDivision { .. } => "音符时值",
        }
    }

    pub fn code_tag(&self) -> u8 {
        match *self {
            Self::Sample => 1,
            Self::SubSample { .. } => 2,
            Self::Microsecond => 3,
            Self::Millisecond => 4,
            Self::Subframe => 5,
            Self::Frame => 6,
            Self::Tick => 7,
            Self::MusicalDivision { .. } => 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NudgeMultiplier {
    Normal,
    Fine,
    Coarse,
    Custom { num: u32, den: u32 },
}

impl NudgeMultiplier {
    pub fn ratio(&self) -> Result<(u128, u128), NudgeGridError> {
        match *self {
            Self::Normal => Ok((1, 1)),
            Self::Fine => Ok((1, 10)),
            Self::Coarse => Ok((10, 1)),
            Self::Custom { num, den } => {
                if num == 0 || den == 0 || num > 100_000 || den > 100_000 {
                    return Err(NudgeGridError::InvalidMultiplier { num, den });
                }
                Ok((num as u128, den as u128))
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NudgeDirection {
    Backward,
    Forward,
}

impl NudgeDirection {
    pub fn sign(&self) -> i128 {
        match *self {
            Self::Backward => -1,
            Self::Forward => 1,
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match *self {
            Self::Backward => "向左",
            Self::Forward => "向右",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NudgeRoundingMode {
    Nearest,
    Floor,
    Ceil,
    TruncateTowardZero,
    HalfEven,
}

impl NudgeRoundingMode {
    pub fn code_tag(&self) -> u8 {
        match *self {
            Self::Nearest => 1,
            Self::Floor => 2,
            Self::Ceil => 3,
            Self::TruncateTowardZero => 4,
            Self::HalfEven => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GridSnapMode {
    Relative,
    Absolute,
    SmartHybrid,
}

impl GridSnapMode {
    pub fn code_tag(&self) -> u8 {
        match *self {
            Self::Relative => 1,
            Self::Absolute => 2,
            Self::SmartHybrid => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NudgeStepSpec {
    pub unit: NudgeUnit,
    pub step_count: u64,
    pub multiplier: NudgeMultiplier,
    pub rounding: NudgeRoundingMode,
    pub snap_mode: GridSnapMode,
    pub clamp_to_zero: bool,
    pub preserve_sub_sample: bool,
}

impl NudgeStepSpec {
    pub fn new(
        unit: NudgeUnit,
        step_count: u64,
        multiplier: NudgeMultiplier,
        rounding: NudgeRoundingMode,
        snap_mode: GridSnapMode,
        clamp_to_zero: bool,
        preserve_sub_sample: bool,
    ) -> Result<Self, NudgeGridError> {
        unit.validate()?;
        if step_count == 0 {
            return Err(NudgeGridError::InvalidStepCount(step_count));
        }
        let _ = multiplier.ratio()?;
        Ok(Self {
            unit,
            step_count,
            multiplier,
            rounding,
            snap_mode,
            clamp_to_zero,
            preserve_sub_sample,
        })
    }

    pub fn one_sample() -> Self {
        Self {
            unit: NudgeUnit::Sample,
            step_count: 1,
            multiplier: NudgeMultiplier::Normal,
            rounding: NudgeRoundingMode::Nearest,
            snap_mode: GridSnapMode::Relative,
            clamp_to_zero: true,
            preserve_sub_sample: false,
        }
    }

    pub fn one_subframe() -> Self {
        Self {
            unit: NudgeUnit::Subframe,
            step_count: 1,
            multiplier: NudgeMultiplier::Normal,
            rounding: NudgeRoundingMode::Nearest,
            snap_mode: GridSnapMode::Relative,
            clamp_to_zero: true,
            preserve_sub_sample: true,
        }
    }

    pub fn validate(&self) -> Result<(), NudgeGridError> {
        let _ = Self::new(
            self.unit,
            self.step_count,
            self.multiplier,
            self.rounding,
            self.snap_mode,
            self.clamp_to_zero,
            self.preserve_sub_sample,
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RationalDelta {
    pub num: i128,
    pub den: u128,
}

impl RationalDelta {
    pub fn new(num: i128, den: u128) -> Result<Self, NudgeGridError> {
        if den == 0 {
            return Err(NudgeGridError::ArithmeticOverflow);
        }
        let g = gcd_u128(num.unsigned_abs(), den);
        Ok(Self {
            num: num / (g as i128),
            den: den / g,
        })
    }

    pub fn round_to_i64(&self, mode: NudgeRoundingMode) -> Result<i64, NudgeGridError> {
        let rounded = div_round_i128(self.num, self.den as i128, mode)?;
        i64::try_from(rounded).map_err(|_| NudgeGridError::ArithmeticOverflow)
    }

    pub fn quantization_error_ppm(&self, rounded_samples: i64) -> i64 {
        let diff_num = self
            .num
            .saturating_sub((rounded_samples as i128).saturating_mul(self.den as i128));
        if self.den == 0 {
            return 0;
        }
        let ppm = diff_num.saturating_mul(1_000_000) / (self.den as i128);
        i64::try_from(ppm).unwrap_or(if ppm < 0 { i64::MIN } else { i64::MAX })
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

fn div_round_i128(num: i128, den: i128, mode: NudgeRoundingMode) -> Result<i128, NudgeGridError> {
    if den <= 0 {
        return Err(NudgeGridError::ArithmeticOverflow);
    }
    let q = num
        .checked_div(den)
        .ok_or(NudgeGridError::ArithmeticOverflow)?;
    let r = num
        .checked_rem(den)
        .ok_or(NudgeGridError::ArithmeticOverflow)?;
    if r == 0 {
        return Ok(q);
    }
    let abs_r = r.unsigned_abs();
    let abs_den = den.unsigned_abs();
    let double_r = abs_r
        .checked_mul(2)
        .ok_or(NudgeGridError::ArithmeticOverflow)?;
    let positive = num > 0;
    let adjust = match mode {
        NudgeRoundingMode::TruncateTowardZero => 0,
        NudgeRoundingMode::Floor => {
            if positive {
                0
            } else {
                -1
            }
        }
        NudgeRoundingMode::Ceil => {
            if positive {
                1
            } else {
                0
            }
        }
        NudgeRoundingMode::Nearest => {
            if double_r >= abs_den {
                if positive { 1 } else { -1 }
            } else {
                0
            }
        }
        NudgeRoundingMode::HalfEven => {
            if double_r > abs_den || (double_r == abs_den && (q & 1) != 0) {
                if positive { 1 } else { -1 }
            } else {
                0
            }
        }
    };
    q.checked_add(adjust)
        .ok_or(NudgeGridError::ArithmeticOverflow)
}

pub fn step_to_rational_samples(
    timebase: &TimebaseConfig,
    spec: &NudgeStepSpec,
    direction: NudgeDirection,
) -> Result<RationalDelta, NudgeGridError> {
    timebase.validate()?;
    spec.validate()?;
    let (base_num, base_den): (u128, u128) = match spec.unit {
        NudgeUnit::Sample => (1, 1),
        NudgeUnit::SubSample { denom } => (1, denom as u128),
        NudgeUnit::Microsecond => (timebase.sample_rate_hz as u128, 1_000_000),
        NudgeUnit::Millisecond => (timebase.sample_rate_hz as u128, 1_000),
        NudgeUnit::Subframe => timebase.samples_per_subframe_ratio()?,
        NudgeUnit::Frame => timebase.samples_per_frame_ratio()?,
        NudgeUnit::Tick => timebase.samples_per_tick_ratio()?,
        NudgeUnit::MusicalDivision {
            numerator,
            denominator,
        } => {
            let num = (timebase.sample_rate_hz as u128)
                .checked_mul(240_000)
                .and_then(|v| v.checked_mul(numerator as u128))
                .ok_or(NudgeGridError::ArithmeticOverflow)?;
            let den = (timebase.tempo_mbpm as u128)
                .checked_mul(denominator as u128)
                .ok_or(NudgeGridError::ArithmeticOverflow)?;
            (num, den)
        }
    };
    let (mul_num, mul_den) = spec.multiplier.ratio()?;
    let raw_num = base_num
        .checked_mul(spec.step_count as u128)
        .and_then(|v| v.checked_mul(mul_num))
        .ok_or(NudgeGridError::ArithmeticOverflow)?;
    let raw_den = base_den
        .checked_mul(mul_den)
        .ok_or(NudgeGridError::ArithmeticOverflow)?;
    let g = gcd_u128(raw_num, raw_den);
    let reduced_num = raw_num / g;
    let reduced_den = raw_den / g;
    let signed_num = i128::try_from(reduced_num)
        .map_err(|_| NudgeGridError::ArithmeticOverflow)?
        .checked_mul(direction.sign())
        .ok_or(NudgeGridError::ArithmeticOverflow)?;
    Ok(RationalDelta {
        num: signed_num,
        den: reduced_den,
    })
}

pub fn step_to_samples(
    timebase: &TimebaseConfig,
    spec: &NudgeStepSpec,
    direction: NudgeDirection,
) -> Result<i64, NudgeGridError> {
    let rational = step_to_rational_samples(timebase, spec, direction)?;
    rational.round_to_i64(spec.rounding)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimecodeDisplay {
    pub negative: bool,
    pub hours: u32,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u32,
    pub subframes: u32,
    pub drop_frame: bool,
}

impl TimecodeDisplay {
    pub fn format_smpte(&self) -> String {
        let sign = if self.negative { "-" } else { "" };
        let sep = if self.drop_frame { ';' } else { ':' };
        format!(
            "{}{:02}:{:02}:{:02}{}{:02}.{:02}",
            sign, self.hours, self.minutes, self.seconds, sep, self.frames, self.subframes
        )
    }
}

pub fn format_timecode(
    timebase: &TimebaseConfig,
    sample_pos: i64,
) -> Result<TimecodeDisplay, NudgeGridError> {
    timebase.validate()?;
    let negative = sample_pos < 0;
    let abs_samples = (sample_pos as i128).unsigned_abs();
    let (fps_num, fps_den) = timebase.frame_rate.ratio()?;
    let spf_num = (timebase.sample_rate_hz as u128)
        .checked_mul(fps_den as u128)
        .ok_or(NudgeGridError::ArithmeticOverflow)?;
    let total_subframes_num = abs_samples
        .checked_mul(fps_num as u128)
        .and_then(|v| v.checked_mul(timebase.subframe.subframes_per_frame as u128))
        .ok_or(NudgeGridError::ArithmeticOverflow)?;
    let total_subframes = total_subframes_num / spf_num;
    let per_frame = timebase.subframe.subframes_per_frame as u128;
    let total_frames = total_subframes / per_frame;
    let subframes = (total_subframes % per_frame) as u32;
    let nominal_fps = timebase.frame_rate.nominal_fps()? as u128;
    let drop_frame = timebase.frame_rate.is_drop_frame();
    let display_frames = if drop_frame && (nominal_fps == 30 || nominal_fps == 60) {
        let drop_frames = if nominal_fps == 30 { 2u128 } else { 4u128 };
        let frames_per_min = nominal_fps * 60 - drop_frames;
        let frames_per_10_min = frames_per_min * 10 + drop_frames;
        let d = total_frames / frames_per_10_min;
        let m = total_frames % frames_per_10_min;
        if m >= drop_frames {
            total_frames + drop_frames * 9 * d + drop_frames * ((m - drop_frames) / frames_per_min)
        } else {
            total_frames + drop_frames * 9 * d
        }
    } else {
        total_frames
    };
    let frames = (display_frames % nominal_fps) as u32;
    let total_seconds = display_frames / nominal_fps;
    let seconds = (total_seconds % 60) as u8;
    let total_minutes = total_seconds / 60;
    let minutes = (total_minutes % 60) as u8;
    let hours =
        u32::try_from(total_minutes / 60).map_err(|_| NudgeGridError::ArithmeticOverflow)?;
    Ok(TimecodeDisplay {
        negative,
        hours,
        minutes,
        seconds,
        frames,
        subframes,
        drop_frame,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MusicalPosDisplay {
    pub negative: bool,
    pub bar: u64,
    pub beat: u32,
    pub tick: u32,
}

impl MusicalPosDisplay {
    pub fn format_bbt(&self) -> String {
        let sign = if self.negative { "-" } else { "" };
        format!("{}{}.{}.{:03}", sign, self.bar, self.beat, self.tick)
    }
}

pub fn format_musical_pos(
    timebase: &TimebaseConfig,
    sample_pos: i64,
) -> Result<MusicalPosDisplay, NudgeGridError> {
    timebase.validate()?;
    let negative = sample_pos < 0;
    let abs_samples = (sample_pos as i128).unsigned_abs();
    let (spt_num, spt_den) = timebase.samples_per_tick_ratio()?;
    let total_ticks = abs_samples
        .checked_mul(spt_den)
        .ok_or(NudgeGridError::ArithmeticOverflow)?
        / spt_num;
    let bar_ticks = timebase.ticks_per_bar()? as u128;
    let beat_ticks = timebase.ticks_per_beat()? as u128;
    let bar_idx = total_ticks / bar_ticks;
    let rem_bar = total_ticks % bar_ticks;
    let beat_idx = rem_bar / beat_ticks;
    let tick = (rem_bar % beat_ticks) as u32;
    let bar = u64::try_from(bar_idx)
        .ok()
        .and_then(|v| v.checked_add(1))
        .ok_or(NudgeGridError::ArithmeticOverflow)?;
    let beat = u32::try_from(beat_idx)
        .ok()
        .and_then(|v| v.checked_add(1))
        .ok_or(NudgeGridError::ArithmeticOverflow)?;
    Ok(MusicalPosDisplay {
        negative,
        bar,
        beat,
        tick,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SubframeAccumulator {
    pub sample_pos: i64,
    pub rem_num: i128,
    pub rem_den: u128,
    pub total_steps: u64,
}

impl SubframeAccumulator {
    pub fn new(initial_sample: i64) -> Self {
        Self {
            sample_pos: initial_sample,
            rem_num: 0,
            rem_den: 1,
            total_steps: 0,
        }
    }

    pub fn advance(&mut self, delta: RationalDelta) -> Result<i64, NudgeGridError> {
        let common_gcd = gcd_u128(self.rem_den, delta.den);
        let lcm_den = (self.rem_den / common_gcd)
            .checked_mul(delta.den)
            .ok_or(NudgeGridError::ArithmeticOverflow)?;
        let lhs = self
            .rem_num
            .checked_mul((lcm_den / self.rem_den) as i128)
            .ok_or(NudgeGridError::ArithmeticOverflow)?;
        let rhs = delta
            .num
            .checked_mul((lcm_den / delta.den) as i128)
            .ok_or(NudgeGridError::ArithmeticOverflow)?;
        let sum = lhs
            .checked_add(rhs)
            .ok_or(NudgeGridError::ArithmeticOverflow)?;
        let whole = sum / (lcm_den as i128);
        let rem = sum % (lcm_den as i128);
        let new_sample = (self.sample_pos as i128)
            .checked_add(whole)
            .ok_or(NudgeGridError::ArithmeticOverflow)?;
        self.sample_pos =
            i64::try_from(new_sample).map_err(|_| NudgeGridError::ArithmeticOverflow)?;
        let rg = gcd_u128(rem.unsigned_abs(), lcm_den);
        self.rem_num = rem / (rg as i128);
        self.rem_den = lcm_den / rg;
        self.total_steps = self.total_steps.saturating_add(1);
        Ok(self.sample_pos)
    }

    pub fn rounded_sample(&self, mode: NudgeRoundingMode) -> Result<i64, NudgeGridError> {
        let extra = div_round_i128(self.rem_num, self.rem_den as i128, mode)?;
        let combined = (self.sample_pos as i128)
            .checked_add(extra)
            .ok_or(NudgeGridError::ArithmeticOverflow)?;
        i64::try_from(combined).map_err(|_| NudgeGridError::ArithmeticOverflow)
    }
}

pub fn snap_sample_to_grid(
    sample: i64,
    grid_step_samples: u64,
    mode: NudgeRoundingMode,
) -> Result<i64, NudgeGridError> {
    if grid_step_samples == 0 {
        return Err(NudgeGridError::InvalidStepCount(0));
    }
    let idx = div_round_i128(sample as i128, grid_step_samples as i128, mode)?;
    let snapped = idx
        .checked_mul(grid_step_samples as i128)
        .ok_or(NudgeGridError::ArithmeticOverflow)?;
    i64::try_from(snapped).map_err(|_| NudgeGridError::ArithmeticOverflow)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NudgeOutcome {
    pub previous_sample: i64,
    pub next_sample: i64,
    pub applied_delta: i64,
    pub clamped: bool,
    pub snapped_to_grid: bool,
    pub error_ppm: i64,
}

pub fn compute_nudged_position(
    current_sample: i64,
    delta: RationalDelta,
    rounding: NudgeRoundingMode,
    snap_mode: GridSnapMode,
    grid_step_samples: Option<u64>,
    min_sample: i64,
    max_sample: Option<i64>,
) -> Result<NudgeOutcome, NudgeGridError> {
    if let Some(max) = max_sample
        && min_sample > max
    {
        return Err(NudgeGridError::InvalidRange {
            min: min_sample,
            max,
        });
    }
    let step_i64 = delta.round_to_i64(rounding)?;
    let error_ppm = delta.quantization_error_ppm(step_i64);
    let raw_next = current_sample
        .checked_add(step_i64)
        .ok_or(NudgeGridError::ArithmeticOverflow)?;
    let (candidate, snapped_to_grid) = match (snap_mode, grid_step_samples) {
        (GridSnapMode::Absolute, Some(grid)) if grid > 0 => {
            let s = snap_sample_to_grid(raw_next, grid, rounding)?;
            (s, s != raw_next)
        }
        (GridSnapMode::SmartHybrid, Some(grid)) if grid > 0 => {
            let rem = (raw_next as i128).rem_euclid(grid as i128) as u64;
            let dist = rem.min(grid - rem);
            if dist <= grid / 8 {
                let s = snap_sample_to_grid(raw_next, grid, NudgeRoundingMode::Nearest)?;
                (s, s != raw_next)
            } else {
                (raw_next, false)
            }
        }
        _ => (raw_next, false),
    };
    let mut final_next = candidate;
    let mut clamped = false;
    if final_next < min_sample {
        final_next = min_sample;
        clamped = true;
    }
    if let Some(max) = max_sample
        && final_next > max
    {
        final_next = max;
        clamped = true;
    }
    Ok(NudgeOutcome {
        previous_sample: current_sample,
        next_sample: final_next,
        applied_delta: final_next - current_sample,
        clamped,
        snapped_to_grid,
        error_ppm,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NudgeItemKind {
    AudioClip,
    MidiNote,
    AutomationPoint,
    Marker,
    LoopRegion,
    TransientSlice,
}

impl NudgeItemKind {
    pub fn label_zh(&self) -> &'static str {
        match *self {
            Self::AudioClip => "音频片段",
            Self::MidiNote => "MIDI音符",
            Self::AutomationPoint => "自动化关键帧",
            Self::Marker => "时间轴标记",
            Self::LoopRegion => "循环选区",
            Self::TransientSlice => "瞬态切片",
        }
    }

    pub fn code_tag(&self) -> u8 {
        match *self {
            Self::AudioClip => 1,
            Self::MidiNote => 2,
            Self::AutomationPoint => 3,
            Self::Marker => 4,
            Self::LoopRegion => 5,
            Self::TransientSlice => 6,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NudgeItem {
    pub id: u64,
    pub label: String,
    pub kind: NudgeItemKind,
    pub start_sample: i64,
    pub length_samples: u64,
    pub sub_sample_num: u32,
    pub sub_sample_den: u32,
    pub locked: bool,
    pub min_start_sample: i64,
    pub max_end_sample: Option<i64>,
    pub group_id: Option<u64>,
}

impl NudgeItem {
    pub fn new(
        id: u64,
        label: String,
        kind: NudgeItemKind,
        start_sample: i64,
        length_samples: u64,
    ) -> Result<Self, NudgeGridError> {
        if label.trim().is_empty() {
            return Err(NudgeGridError::InvalidItemLabel);
        }
        Ok(Self {
            id,
            label,
            kind,
            start_sample,
            length_samples,
            sub_sample_num: 0,
            sub_sample_den: 1,
            locked: false,
            min_start_sample: 0,
            max_end_sample: None,
            group_id: None,
        })
    }

    pub fn validate(&self) -> Result<(), NudgeGridError> {
        if self.label.trim().is_empty() {
            return Err(NudgeGridError::InvalidItemLabel);
        }
        if self.sub_sample_den == 0 || self.sub_sample_num >= self.sub_sample_den {
            return Err(NudgeGridError::InvalidSubSampleFraction {
                num: self.sub_sample_num,
                den: self.sub_sample_den,
            });
        }
        if let Some(max_end) = self.max_end_sample {
            let max_start = max_end.saturating_sub(self.length_samples as i64);
            if self.min_start_sample > max_start {
                return Err(NudgeGridError::InvalidRange {
                    min: self.min_start_sample,
                    max: max_start,
                });
            }
        }
        Ok(())
    }

    pub fn end_sample(&self) -> Result<i64, NudgeGridError> {
        let len_i64 =
            i64::try_from(self.length_samples).map_err(|_| NudgeGridError::ArithmeticOverflow)?;
        self.start_sample
            .checked_add(len_i64)
            .ok_or(NudgeGridError::ArithmeticOverflow)
    }

    pub fn max_start_sample(&self) -> Option<i64> {
        self.max_end_sample
            .map(|end| end.saturating_sub(self.length_samples as i64))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NudgeGroupPolicy {
    Independent,
    PreserveRelativeOffsets,
    AnchorToEarliest,
    AnchorToLatest,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchNudgeReport {
    pub moved_ids: BTreeSet<u64>,
    pub skipped_locked_ids: BTreeSet<u64>,
    pub clamped_ids: BTreeSet<u64>,
    pub snapped_ids: BTreeSet<u64>,
    pub requested_delta: i64,
    pub effective_common_delta: Option<i64>,
    pub error_ppm: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineSnapshot {
    pub revision: u64,
    pub items: BTreeMap<u64, NudgeItem>,
    pub selection: BTreeSet<u64>,
    pub checksum: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotDiff {
    pub added_ids: BTreeSet<u64>,
    pub removed_ids: BTreeSet<u64>,
    pub moved_deltas: BTreeMap<u64, i64>,
    pub lock_changed_ids: BTreeSet<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditReport {
    pub total_items: usize,
    pub selected_items: usize,
    pub locked_items: usize,
    pub negative_start_items: usize,
    pub boundary_violations: usize,
    pub invalid_fraction_items: usize,
    pub checksum: u64,
    pub healthy: bool,
}

fn fnv1a_byte(hash: &mut u64, byte: u8) {
    *hash ^= byte as u64;
    *hash = hash.wrapping_mul(1_099_511_628_211);
}

fn fnv1a_u64(hash: &mut u64, value: u64) {
    for b in value.to_le_bytes() {
        fnv1a_byte(hash, b);
    }
}

fn fnv1a_i64(hash: &mut u64, value: i64) {
    for b in value.to_le_bytes() {
        fnv1a_byte(hash, b);
    }
}

fn fnv1a_str(hash: &mut u64, value: &str) {
    fnv1a_u64(hash, value.len() as u64);
    for b in value.as_bytes() {
        fnv1a_byte(hash, *b);
    }
}

pub fn compute_items_checksum(items: &BTreeMap<u64, NudgeItem>, selection: &BTreeSet<u64>) -> u64 {
    let mut hash: u64 = 14_695_981_039_346_656_037;
    for (id, item) in items {
        fnv1a_u64(&mut hash, *id);
        fnv1a_str(&mut hash, &item.label);
        fnv1a_byte(&mut hash, item.kind.code_tag());
        fnv1a_i64(&mut hash, item.start_sample);
        fnv1a_u64(&mut hash, item.length_samples);
        fnv1a_u64(&mut hash, item.sub_sample_num as u64);
        fnv1a_u64(&mut hash, item.sub_sample_den as u64);
        fnv1a_byte(&mut hash, if item.locked { 1 } else { 0 });
        fnv1a_i64(&mut hash, item.min_start_sample);
        match item.max_end_sample {
            Some(end) => {
                fnv1a_byte(&mut hash, 1);
                fnv1a_i64(&mut hash, end);
            }
            None => fnv1a_byte(&mut hash, 0),
        }
        match item.group_id {
            Some(gid) => {
                fnv1a_byte(&mut hash, 1);
                fnv1a_u64(&mut hash, gid);
            }
            None => fnv1a_byte(&mut hash, 0),
        }
    }
    fnv1a_u64(&mut hash, selection.len() as u64);
    for id in selection {
        fnv1a_u64(&mut hash, *id);
    }
    hash
}

pub fn diff_snapshots(before: &EngineSnapshot, after: &EngineSnapshot) -> SnapshotDiff {
    let mut added_ids = BTreeSet::new();
    let mut removed_ids = BTreeSet::new();
    let mut moved_deltas = BTreeMap::new();
    let mut lock_changed_ids = BTreeSet::new();
    for id in before.items.keys() {
        if !after.items.contains_key(id) {
            removed_ids.insert(*id);
        }
    }
    for (id, after_item) in &after.items {
        if let Some(before_item) = before.items.get(id) {
            if before_item.start_sample != after_item.start_sample {
                moved_deltas.insert(*id, after_item.start_sample - before_item.start_sample);
            }
            if before_item.locked != after_item.locked {
                lock_changed_ids.insert(*id);
            }
        } else {
            added_ids.insert(*id);
        }
    }
    SnapshotDiff {
        added_ids,
        removed_ids,
        moved_deltas,
        lock_changed_ids,
    }
}

#[derive(Debug, Clone)]
pub struct NudgeEngine {
    timebase: TimebaseConfig,
    active_step: NudgeStepSpec,
    group_policy: NudgeGroupPolicy,
    items: BTreeMap<u64, NudgeItem>,
    selection: BTreeSet<u64>,
    presets: BTreeMap<String, NudgeStepSpec>,
    undo_stack: Vec<EngineSnapshot>,
    redo_stack: Vec<EngineSnapshot>,
    max_history: usize,
    revision: u64,
}

impl NudgeEngine {
    pub fn new(
        timebase: TimebaseConfig,
        active_step: NudgeStepSpec,
    ) -> Result<Self, NudgeGridError> {
        timebase.validate()?;
        active_step.validate()?;
        Ok(Self {
            timebase,
            active_step,
            group_policy: NudgeGroupPolicy::PreserveRelativeOffsets,
            items: BTreeMap::new(),
            selection: BTreeSet::new(),
            presets: BTreeMap::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_history: 64,
            revision: 0,
        })
    }

    pub fn timebase(&self) -> &TimebaseConfig {
        &self.timebase
    }

    pub fn active_step(&self) -> &NudgeStepSpec {
        &self.active_step
    }

    pub fn group_policy(&self) -> NudgeGroupPolicy {
        self.group_policy
    }

    pub fn set_group_policy(&mut self, policy: NudgeGroupPolicy) {
        self.group_policy = policy;
    }

    pub fn set_timebase(&mut self, timebase: TimebaseConfig) -> Result<(), NudgeGridError> {
        timebase.validate()?;
        self.timebase = timebase;
        Ok(())
    }

    pub fn set_active_step(&mut self, spec: NudgeStepSpec) -> Result<(), NudgeGridError> {
        spec.validate()?;
        self.active_step = spec;
        Ok(())
    }

    pub fn register_item(&mut self, item: NudgeItem) -> Result<(), NudgeGridError> {
        item.validate()?;
        if self.items.contains_key(&item.id) {
            return Err(NudgeGridError::DuplicateItemId(item.id));
        }
        self.push_undo_snapshot();
        self.items.insert(item.id, item);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn get_item(&self, id: u64) -> Option<&NudgeItem> {
        self.items.get(&id)
    }

    pub fn remove_item(&mut self, id: u64) -> Result<NudgeItem, NudgeGridError> {
        let Some(existing) = self.items.get(&id) else {
            return Err(NudgeGridError::ItemNotFound(id));
        };
        if existing.locked {
            return Err(NudgeGridError::ItemLocked(id));
        }
        self.push_undo_snapshot();
        self.selection.remove(&id);
        let removed = self
            .items
            .remove(&id)
            .ok_or(NudgeGridError::ItemNotFound(id))?;
        self.revision = self.revision.saturating_add(1);
        Ok(removed)
    }

    pub fn set_locked(&mut self, id: u64, locked: bool) -> Result<(), NudgeGridError> {
        if !self.items.contains_key(&id) {
            return Err(NudgeGridError::ItemNotFound(id));
        }
        self.push_undo_snapshot();
        if let Some(item) = self.items.get_mut(&id) {
            item.locked = locked;
        }
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn select(&mut self, id: u64) -> Result<(), NudgeGridError> {
        if !self.items.contains_key(&id) {
            return Err(NudgeGridError::ItemNotFound(id));
        }
        self.selection.insert(id);
        Ok(())
    }

    pub fn deselect(&mut self, id: u64) {
        self.selection.remove(&id);
    }

    pub fn clear_selection(&mut self) {
        self.selection.clear();
    }

    pub fn save_preset(&mut self, name: String, spec: NudgeStepSpec) -> Result<(), NudgeGridError> {
        if name.trim().is_empty() {
            return Err(NudgeGridError::EmptyPresetName);
        }
        spec.validate()?;
        self.presets.insert(name, spec);
        Ok(())
    }

    pub fn load_preset(&mut self, name: &str) -> Result<NudgeStepSpec, NudgeGridError> {
        let Some(spec) = self.presets.get(name).copied() else {
            return Err(NudgeGridError::PresetNotFound(name.to_string()));
        };
        self.active_step = spec;
        Ok(spec)
    }

    pub fn nudge_single(
        &mut self,
        id: u64,
        spec: &NudgeStepSpec,
        direction: NudgeDirection,
    ) -> Result<NudgeOutcome, NudgeGridError> {
        let Some(item) = self.items.get(&id) else {
            return Err(NudgeGridError::ItemNotFound(id));
        };
        if item.locked {
            return Err(NudgeGridError::ItemLocked(id));
        }
        let delta = step_to_rational_samples(&self.timebase, spec, direction)?;
        let grid_step = if spec.snap_mode == GridSnapMode::Relative {
            None
        } else {
            let abs_step = step_to_samples(&self.timebase, spec, NudgeDirection::Forward)?;
            if abs_step > 0 {
                Some(abs_step as u64)
            } else {
                None
            }
        };
        let min_sample = if spec.clamp_to_zero {
            item.min_start_sample.max(0)
        } else {
            item.min_start_sample
        };
        let outcome = compute_nudged_position(
            item.start_sample,
            delta,
            spec.rounding,
            spec.snap_mode,
            grid_step,
            min_sample,
            item.max_start_sample(),
        )?;
        if outcome.applied_delta != 0 || spec.preserve_sub_sample {
            self.push_undo_snapshot();
            if let Some(target) = self.items.get_mut(&id) {
                target.start_sample = outcome.next_sample;
                if spec.preserve_sub_sample {
                    let mut acc = SubframeAccumulator {
                        sample_pos: target.start_sample,
                        rem_num: target.sub_sample_num as i128,
                        rem_den: target.sub_sample_den as u128,
                        total_steps: 0,
                    };
                    let _ = acc.advance(delta)?;
                    if acc.rem_num < 0 {
                        let den = acc.rem_den as i128;
                        let wrapped = (acc.rem_num % den + den) % den;
                        acc.rem_num = wrapped;
                    }
                    let num_u32 = u32::try_from(acc.rem_num.unsigned_abs()).unwrap_or(0);
                    let den_u32 = u32::try_from(acc.rem_den).unwrap_or(1).max(1);
                    if num_u32 < den_u32 {
                        target.sub_sample_num = num_u32;
                        target.sub_sample_den = den_u32;
                    }
                }
            }
            self.revision = self.revision.saturating_add(1);
        }
        Ok(outcome)
    }

    pub fn nudge_selection(
        &mut self,
        direction: NudgeDirection,
    ) -> Result<BatchNudgeReport, NudgeGridError> {
        let spec = self.active_step;
        self.nudge_selection_with_spec(&spec, direction)
    }

    pub fn nudge_selection_with_spec(
        &mut self,
        spec: &NudgeStepSpec,
        direction: NudgeDirection,
    ) -> Result<BatchNudgeReport, NudgeGridError> {
        if self.selection.is_empty() {
            return Err(NudgeGridError::EmptySelection);
        }
        let delta = step_to_rational_samples(&self.timebase, spec, direction)?;
        let requested_delta = delta.round_to_i64(spec.rounding)?;
        let error_ppm = delta.quantization_error_ppm(requested_delta);
        let grid_step = if spec.snap_mode == GridSnapMode::Relative {
            None
        } else {
            let abs_step = step_to_samples(&self.timebase, spec, NudgeDirection::Forward)?;
            if abs_step > 0 {
                Some(abs_step as u64)
            } else {
                None
            }
        };
        let mut skipped_locked_ids = BTreeSet::new();
        let mut eligible_ids = Vec::new();
        for id in &self.selection {
            if let Some(item) = self.items.get(id) {
                if item.locked {
                    skipped_locked_ids.insert(*id);
                } else {
                    eligible_ids.push(*id);
                }
            }
        }
        let mut moved_ids = BTreeSet::new();
        let mut clamped_ids = BTreeSet::new();
        let mut snapped_ids = BTreeSet::new();
        if eligible_ids.is_empty() {
            return Ok(BatchNudgeReport {
                moved_ids,
                skipped_locked_ids,
                clamped_ids,
                snapped_ids,
                requested_delta,
                effective_common_delta: None,
                error_ppm,
            });
        }
        self.push_undo_snapshot();
        let effective_common_delta = match self.group_policy {
            NudgeGroupPolicy::PreserveRelativeOffsets => {
                let mut common_delta = requested_delta;
                for id in &eligible_ids {
                    if let Some(item) = self.items.get(id) {
                        let min_s = if spec.clamp_to_zero {
                            item.min_start_sample.max(0)
                        } else {
                            item.min_start_sample
                        };
                        let min_allowed_delta = min_s.saturating_sub(item.start_sample);
                        if common_delta < min_allowed_delta {
                            common_delta = min_allowed_delta;
                            clamped_ids.insert(*id);
                        }
                        if let Some(max_s) = item.max_start_sample() {
                            let max_allowed_delta = max_s.saturating_sub(item.start_sample);
                            if common_delta > max_allowed_delta {
                                common_delta = max_allowed_delta;
                                clamped_ids.insert(*id);
                            }
                        }
                    }
                }
                for id in &eligible_ids {
                    if let Some(item) = self.items.get_mut(id) {
                        item.start_sample = item.start_sample.saturating_add(common_delta);
                        if common_delta != 0 {
                            moved_ids.insert(*id);
                        }
                    }
                }
                Some(common_delta)
            }
            NudgeGroupPolicy::AnchorToEarliest | NudgeGroupPolicy::AnchorToLatest => {
                let anchor_id =
                    if self.group_policy == NudgeGroupPolicy::AnchorToEarliest {
                        eligible_ids.iter().copied().min_by_key(|id| {
                            self.items.get(id).map_or(i64::MAX, |i| i.start_sample)
                        })
                    } else {
                        eligible_ids.iter().copied().max_by_key(|id| {
                            self.items.get(id).map_or(i64::MIN, |i| i.start_sample)
                        })
                    };
                if let Some(aid) = anchor_id
                    && let Some(anchor) = self.items.get(&aid)
                {
                    let min_s = if spec.clamp_to_zero {
                        anchor.min_start_sample.max(0)
                    } else {
                        anchor.min_start_sample
                    };
                    let outcome = compute_nudged_position(
                        anchor.start_sample,
                        delta,
                        spec.rounding,
                        spec.snap_mode,
                        grid_step,
                        min_s,
                        anchor.max_start_sample(),
                    )?;
                    if outcome.clamped {
                        clamped_ids.insert(aid);
                    }
                    if outcome.snapped_to_grid {
                        snapped_ids.insert(aid);
                    }
                    let common = outcome.applied_delta;
                    for id in &eligible_ids {
                        if let Some(item) = self.items.get_mut(id) {
                            let target = item.start_sample.saturating_add(common);
                            let min_i = if spec.clamp_to_zero {
                                item.min_start_sample.max(0)
                            } else {
                                item.min_start_sample
                            };
                            let bounded = match item.max_start_sample() {
                                Some(max_i) => target.clamp(min_i, max_i),
                                None => target.max(min_i),
                            };
                            if bounded != target {
                                clamped_ids.insert(*id);
                            }
                            if bounded != item.start_sample {
                                item.start_sample = bounded;
                                moved_ids.insert(*id);
                            }
                        }
                    }
                    Some(common)
                } else {
                    None
                }
            }
            NudgeGroupPolicy::Independent => {
                for id in &eligible_ids {
                    if let Some(item) = self.items.get(id) {
                        let min_s = if spec.clamp_to_zero {
                            item.min_start_sample.max(0)
                        } else {
                            item.min_start_sample
                        };
                        let outcome = compute_nudged_position(
                            item.start_sample,
                            delta,
                            spec.rounding,
                            spec.snap_mode,
                            grid_step,
                            min_s,
                            item.max_start_sample(),
                        )?;
                        if outcome.clamped {
                            clamped_ids.insert(*id);
                        }
                        if outcome.snapped_to_grid {
                            snapped_ids.insert(*id);
                        }
                        if let Some(target) = self.items.get_mut(id)
                            && outcome.applied_delta != 0
                        {
                            target.start_sample = outcome.next_sample;
                            moved_ids.insert(*id);
                        }
                    }
                }
                None
            }
        };
        self.revision = self.revision.saturating_add(1);
        Ok(BatchNudgeReport {
            moved_ids,
            skipped_locked_ids,
            clamped_ids,
            snapped_ids,
            requested_delta,
            effective_common_delta,
            error_ppm,
        })
    }

    pub fn align_selection_to_grid(
        &mut self,
        grid_step_samples: u64,
    ) -> Result<usize, NudgeGridError> {
        if self.selection.is_empty() {
            return Err(NudgeGridError::EmptySelection);
        }
        if grid_step_samples == 0 {
            return Err(NudgeGridError::InvalidStepCount(0));
        }
        self.push_undo_snapshot();
        let mut aligned = 0usize;
        for id in &self.selection {
            if let Some(item) = self.items.get_mut(id)
                && !item.locked
            {
                let snapped = snap_sample_to_grid(
                    item.start_sample,
                    grid_step_samples,
                    self.active_step.rounding,
                )?;
                let min_s = if self.active_step.clamp_to_zero {
                    item.min_start_sample.max(0)
                } else {
                    item.min_start_sample
                };
                let bounded = match item.max_start_sample() {
                    Some(max_s) => snapped.clamp(min_s, max_s),
                    None => snapped.max(min_s),
                };
                if bounded != item.start_sample {
                    item.start_sample = bounded;
                    aligned += 1;
                }
            }
        }
        if aligned > 0 {
            self.revision = self.revision.saturating_add(1);
        }
        Ok(aligned)
    }

    pub fn snapshot(&self) -> EngineSnapshot {
        EngineSnapshot {
            revision: self.revision,
            items: self.items.clone(),
            selection: self.selection.clone(),
            checksum: compute_items_checksum(&self.items, &self.selection),
        }
    }

    pub fn restore_snapshot(&mut self, snapshot: EngineSnapshot) -> Result<(), NudgeGridError> {
        let actual = compute_items_checksum(&snapshot.items, &snapshot.selection);
        if actual != snapshot.checksum {
            return Err(NudgeGridError::SnapshotChecksumMismatch {
                expected: snapshot.checksum,
                actual,
            });
        }
        self.items = snapshot.items;
        self.selection = snapshot.selection;
        self.revision = snapshot.revision;
        Ok(())
    }

    pub fn undo(&mut self) -> Result<u64, NudgeGridError> {
        let Some(prev) = self.undo_stack.pop() else {
            return Err(NudgeGridError::HistoryEmpty("undo"));
        };
        let current = self.snapshot();
        self.redo_stack.push(current);
        let rev = prev.revision;
        self.restore_snapshot(prev)?;
        Ok(rev)
    }

    pub fn redo(&mut self) -> Result<u64, NudgeGridError> {
        let Some(next) = self.redo_stack.pop() else {
            return Err(NudgeGridError::HistoryEmpty("redo"));
        };
        let current = self.snapshot();
        self.undo_stack.push(current);
        let rev = next.revision;
        self.restore_snapshot(next)?;
        Ok(rev)
    }

    pub fn audit(&self) -> AuditReport {
        let mut locked_items = 0usize;
        let mut negative_start_items = 0usize;
        let mut boundary_violations = 0usize;
        let mut invalid_fraction_items = 0usize;
        for item in self.items.values() {
            if item.locked {
                locked_items += 1;
            }
            if item.start_sample < 0 {
                negative_start_items += 1;
            }
            if item.start_sample < item.min_start_sample {
                boundary_violations += 1;
            }
            if let Some(max_s) = item.max_start_sample()
                && item.start_sample > max_s
            {
                boundary_violations += 1;
            }
            if item.sub_sample_den == 0 || item.sub_sample_num >= item.sub_sample_den {
                invalid_fraction_items += 1;
            }
        }
        AuditReport {
            total_items: self.items.len(),
            selected_items: self.selection.len(),
            locked_items,
            negative_start_items,
            boundary_violations,
            invalid_fraction_items,
            checksum: compute_items_checksum(&self.items, &self.selection),
            healthy: boundary_violations == 0 && invalid_fraction_items == 0,
        }
    }

    pub fn summary_zh(&self) -> String {
        let report = self.audit();
        format!(
            "修订号={}，对象总数={}，已选中={}，已锁定={}，采样率={}Hz，步进单位={}×{}，状态={}",
            self.revision,
            report.total_items,
            report.selected_items,
            report.locked_items,
            self.timebase.sample_rate_hz,
            self.active_step.unit.label_zh(),
            self.active_step.step_count,
            if report.healthy {
                "正常"
            } else {
                "存在异常"
            }
        )
    }

    fn push_undo_snapshot(&mut self) {
        if self.undo_stack.len() >= self.max_history {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(self.snapshot());
        self.redo_stack.clear();
    }
}

#[cfg(test)]
mod tests;
