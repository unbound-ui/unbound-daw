use std::error::Error;
use std::fmt;

const DEFAULT_PPQ: u64 = 960;
const MAX_TIME_SIG_NUMERATOR: u8 = 32;
const MAX_SNAP_STRENGTH_PCT: u8 = 100;
const MAX_GRID_LINES: usize = 16_384;
const MAX_TUPLET_RATIO: u32 = 16;
const STRAIGHT_DIVISIONS: [GridBaseDivision; 7] = [
    GridBaseDivision::Bar,
    GridBaseDivision::Half,
    GridBaseDivision::Quarter,
    GridBaseDivision::Eighth,
    GridBaseDivision::Sixteenth,
    GridBaseDivision::ThirtySecond,
    GridBaseDivision::SixtyFourth,
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SnapGridError {
    InvalidPpq(u64),
    InvalidTimeSignatureNumerator(u8),
    InvalidTimeSignatureDenominator(u8),
    InvalidSubdivision,
    InvalidCustomStepTicks,
    InvalidSnapStrength(u8),
    InvalidMagnetRadius,
    InvalidAdaptiveDensity,
    NonIntegerGridStep { numerator: u128, denominator: u128 },
    TickOverflow,
    TickUnderflow,
    EmptyGridRange { start_tick: u64, end_tick: u64 },
    TooManyGridLines { estimated: usize, limit: usize },
}

impl fmt::Display for SnapGridError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            SnapGridError::InvalidPpq(ppq) => {
                write!(f, "每四分音符刻度数必须大于零，当前值为 {ppq}")
            }
            SnapGridError::InvalidTimeSignatureNumerator(num) => {
                write!(
                    f,
                    "拍号分子必须在 1 至 {MAX_TIME_SIG_NUMERATOR} 之间，当前值为 {num}"
                )
            }
            SnapGridError::InvalidTimeSignatureDenominator(den) => {
                write!(f, "拍号分母必须为 1、2、4、8、16 或 32，当前值为 {den}")
            }
            SnapGridError::InvalidSubdivision => {
                write!(f, "网格细分比例无效，必须大于零且不超过 {MAX_TUPLET_RATIO}")
            }
            SnapGridError::InvalidCustomStepTicks => {
                write!(f, "自定义网格步长必须大于零")
            }
            SnapGridError::InvalidSnapStrength(pct) => {
                write!(
                    f,
                    "吸附强度百分比必须在 0 至 {MAX_SNAP_STRENGTH_PCT} 之间，当前值为 {pct}"
                )
            }
            SnapGridError::InvalidMagnetRadius => {
                write!(f, "磁吸模式下吸附半径必须大于零")
            }
            SnapGridError::InvalidAdaptiveDensity => {
                write!(f, "自适应网格密度参数必须为大于零的有限数值")
            }
            SnapGridError::NonIntegerGridStep {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "当前 PPQ 无法被所选细分整除（约分后比例为 {numerator}/{denominator}），请调整 PPQ 或切换细分"
                )
            }
            SnapGridError::TickOverflow => {
                write!(f, "时间刻度计算发生正向溢出")
            }
            SnapGridError::TickUnderflow => {
                write!(f, "时间刻度计算发生负向溢出")
            }
            SnapGridError::EmptyGridRange {
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "网格生成区间无效：结束位置 {end_tick} 必须大于起始位置 {start_tick}"
                )
            }
            SnapGridError::TooManyGridLines { estimated, limit } => {
                write!(f, "单次生成的网格线数量（{estimated}）超出上限（{limit}）")
            }
        }
    }
}

impl Error for SnapGridError {}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct TimeSignature {
    numerator: u8,
    denominator: u8,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, SnapGridError> {
        if numerator == 0 || numerator > MAX_TIME_SIG_NUMERATOR {
            return Err(SnapGridError::InvalidTimeSignatureNumerator(numerator));
        }
        if !matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32) {
            return Err(SnapGridError::InvalidTimeSignatureDenominator(denominator));
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn four_four() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }

    pub fn numerator(self) -> u8 {
        self.numerator
    }

    pub fn denominator(self) -> u8 {
        self.denominator
    }

    pub fn beat_ticks(self, ppq: u64) -> Result<u64, SnapGridError> {
        validate_ppq(ppq)?;
        let num = u128::from(ppq)
            .checked_mul(4)
            .ok_or(SnapGridError::TickOverflow)?;
        let den = u128::from(self.denominator);
        if !num.is_multiple_of(den) {
            return Err(SnapGridError::NonIntegerGridStep {
                numerator: num / gcd_u128(num, den),
                denominator: den / gcd_u128(num, den),
            });
        }
        u64::try_from(num / den).map_err(|_| SnapGridError::TickOverflow)
    }

    pub fn bar_ticks(self, ppq: u64) -> Result<u64, SnapGridError> {
        let beat = self.beat_ticks(ppq)?;
        beat.checked_mul(u64::from(self.numerator))
            .ok_or(SnapGridError::TickOverflow)
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum GridBaseDivision {
    Bar,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    SixtyFourth,
    CustomTicks(u64),
}

impl GridBaseDivision {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            GridBaseDivision::Bar => "小节",
            GridBaseDivision::Half => "二分音符",
            GridBaseDivision::Quarter => "四分音符",
            GridBaseDivision::Eighth => "八分音符",
            GridBaseDivision::Sixteenth => "十六分音符",
            GridBaseDivision::ThirtySecond => "三十二分音符",
            GridBaseDivision::SixtyFourth => "六十四分音符",
            GridBaseDivision::CustomTicks(_) => "自定义刻度",
        }
    }

    pub fn all_musical() -> &'static [GridBaseDivision] {
        &STRAIGHT_DIVISIONS
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum GridFeel {
    Straight,
    Triplet,
    Dotted,
    Quintuplet,
    Septuplet,
    Tuplet { notes: u32, in_time_of: u32 },
}

impl GridFeel {
    pub fn validate(self) -> Result<(), SnapGridError> {
        if let GridFeel::Tuplet { notes, in_time_of } = self
            && (notes == 0
                || in_time_of == 0
                || notes > MAX_TUPLET_RATIO
                || in_time_of > MAX_TUPLET_RATIO)
        {
            return Err(SnapGridError::InvalidSubdivision);
        }
        Ok(())
    }

    pub fn ratio(self) -> Result<(u128, u128), SnapGridError> {
        self.validate()?;
        let (num, den) = match self {
            GridFeel::Straight => (1_u128, 1_u128),
            GridFeel::Triplet => (2_u128, 3_u128),
            GridFeel::Dotted => (3_u128, 2_u128),
            GridFeel::Quintuplet => (4_u128, 5_u128),
            GridFeel::Septuplet => (4_u128, 7_u128),
            GridFeel::Tuplet { notes, in_time_of } => (u128::from(in_time_of), u128::from(notes)),
        };
        let factor = gcd_u128(num, den);
        Ok((num / factor, den / factor))
    }

    pub fn is_tuplet(self) -> bool {
        matches!(
            self,
            GridFeel::Triplet
                | GridFeel::Quintuplet
                | GridFeel::Septuplet
                | GridFeel::Tuplet { .. }
        )
    }

    pub fn display_name_zh(self) -> &'static str {
        match self {
            GridFeel::Straight => "常规",
            GridFeel::Triplet => "三连音",
            GridFeel::Dotted => "附点",
            GridFeel::Quintuplet => "五连音",
            GridFeel::Septuplet => "七连音",
            GridFeel::Tuplet { .. } => "自定义连音",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum SnapMode {
    Absolute,
    Relative,
    Magnetic,
}

impl SnapMode {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            SnapMode::Absolute => "绝对网格",
            SnapMode::Relative => "相对网格",
            SnapMode::Magnetic => "磁吸网格",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum SnapRounding {
    NearestPreferDown,
    NearestPreferUp,
    Floor,
    Ceil,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SnapConfig {
    pub ppq: u64,
    pub time_signature: TimeSignature,
    pub division: GridBaseDivision,
    pub feel: GridFeel,
    pub mode: SnapMode,
    pub rounding: SnapRounding,
    pub strength_pct: u8,
    pub magnet_radius_ticks: u64,
    pub origin_ticks: u64,
}

impl SnapConfig {
    pub fn default_sixteenth() -> Self {
        Self {
            ppq: DEFAULT_PPQ,
            time_signature: TimeSignature::four_four(),
            division: GridBaseDivision::Sixteenth,
            feel: GridFeel::Straight,
            mode: SnapMode::Absolute,
            rounding: SnapRounding::NearestPreferDown,
            strength_pct: MAX_SNAP_STRENGTH_PCT,
            magnet_radius_ticks: 0,
            origin_ticks: 0,
        }
    }

    pub fn validate(&self) -> Result<(), SnapGridError> {
        validate_ppq(self.ppq)?;
        TimeSignature::new(
            self.time_signature.numerator,
            self.time_signature.denominator,
        )?;
        self.feel.validate()?;
        if let GridBaseDivision::CustomTicks(step) = self.division
            && step == 0
        {
            return Err(SnapGridError::InvalidCustomStepTicks);
        }
        if self.strength_pct > MAX_SNAP_STRENGTH_PCT {
            return Err(SnapGridError::InvalidSnapStrength(self.strength_pct));
        }
        if self.mode == SnapMode::Magnetic && self.magnet_radius_ticks == 0 {
            return Err(SnapGridError::InvalidMagnetRadius);
        }
        Ok(())
    }

    pub fn step_ticks_rational(&self) -> Result<(u128, u128), SnapGridError> {
        self.validate()?;
        if let GridBaseDivision::CustomTicks(step) = self.division {
            return Ok((u128::from(step), 1));
        }
        let (base_num, base_den) = match self.division {
            GridBaseDivision::Bar => (u128::from(self.time_signature.bar_ticks(self.ppq)?), 1_u128),
            GridBaseDivision::Half => (
                u128::from(self.ppq)
                    .checked_mul(2)
                    .ok_or(SnapGridError::TickOverflow)?,
                1_u128,
            ),
            GridBaseDivision::Quarter => (u128::from(self.ppq), 1_u128),
            GridBaseDivision::Eighth => (u128::from(self.ppq), 2_u128),
            GridBaseDivision::Sixteenth => (u128::from(self.ppq), 4_u128),
            GridBaseDivision::ThirtySecond => (u128::from(self.ppq), 8_u128),
            GridBaseDivision::SixtyFourth => (u128::from(self.ppq), 16_u128),
            GridBaseDivision::CustomTicks(_) => return Err(SnapGridError::InvalidCustomStepTicks),
        };
        let (feel_num, feel_den) = self.feel.ratio()?;
        let num = base_num
            .checked_mul(feel_num)
            .ok_or(SnapGridError::TickOverflow)?;
        let den = base_den
            .checked_mul(feel_den)
            .ok_or(SnapGridError::TickOverflow)?;
        let factor = gcd_u128(num, den);
        Ok((num / factor, den / factor))
    }

    pub fn step_ticks_exact(&self) -> Result<u64, SnapGridError> {
        let (num, den) = self.step_ticks_rational()?;
        if den != 1 {
            return Err(SnapGridError::NonIntegerGridStep {
                numerator: num,
                denominator: den,
            });
        }
        if num == 0 {
            return Err(SnapGridError::InvalidSubdivision);
        }
        u64::try_from(num).map_err(|_| SnapGridError::TickOverflow)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AdaptiveGridRule {
    pub pixels_per_bar: f64,
    pub min_line_spacing_px: f64,
}

impl AdaptiveGridRule {
    pub fn new(pixels_per_bar: f64, min_line_spacing_px: f64) -> Result<Self, SnapGridError> {
        if !pixels_per_bar.is_finite()
            || pixels_per_bar <= 0.0
            || !min_line_spacing_px.is_finite()
            || min_line_spacing_px <= 0.0
        {
            return Err(SnapGridError::InvalidAdaptiveDensity);
        }
        Ok(Self {
            pixels_per_bar,
            min_line_spacing_px,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum GridLineKind {
    Bar,
    Beat,
    Subdivision,
    TupletSubdivision,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GridLine {
    pub tick: u64,
    pub kind: GridLineKind,
    pub bar_index: u64,
    pub beat_index: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SnapResult {
    pub original_tick: u64,
    pub snapped_tick: u64,
    pub delta_ticks: i128,
    pub was_snapped: bool,
}

fn validate_ppq(ppq: u64) -> Result<(), SnapGridError> {
    if ppq == 0 {
        return Err(SnapGridError::InvalidPpq(ppq));
    }
    Ok(())
}

fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let rem = a % b;
        a = b;
        b = rem;
    }
    if a == 0 { 1 } else { a }
}

fn round_signed_to_step(
    offset: i128,
    step: i128,
    rounding: SnapRounding,
) -> Result<i128, SnapGridError> {
    let floor_q = offset.div_euclid(step);
    let rem = offset.rem_euclid(step);
    if rem == 0 {
        return floor_q.checked_mul(step).ok_or(SnapGridError::TickOverflow);
    }
    let target_q = match rounding {
        SnapRounding::Floor => floor_q,
        SnapRounding::Ceil => floor_q.checked_add(1).ok_or(SnapGridError::TickOverflow)?,
        SnapRounding::NearestPreferDown => {
            if rem.checked_mul(2).ok_or(SnapGridError::TickOverflow)? > step {
                floor_q.checked_add(1).ok_or(SnapGridError::TickOverflow)?
            } else {
                floor_q
            }
        }
        SnapRounding::NearestPreferUp => {
            if rem.checked_mul(2).ok_or(SnapGridError::TickOverflow)? >= step {
                floor_q.checked_add(1).ok_or(SnapGridError::TickOverflow)?
            } else {
                floor_q
            }
        }
    };
    target_q
        .checked_mul(step)
        .ok_or(SnapGridError::TickOverflow)
}

fn apply_strength(original: i128, target: i128, strength_pct: u8) -> i128 {
    if strength_pct == MAX_SNAP_STRENGTH_PCT {
        return target;
    }
    if strength_pct == 0 || original == target {
        return original;
    }
    let diff = target - original;
    let scaled = diff * i128::from(strength_pct);
    let adjustment = if scaled >= 0 {
        (scaled + 50) / 100
    } else {
        (scaled - 50) / 100
    };
    original + adjustment
}

pub fn snap_tick(
    tick: u64,
    config: &SnapConfig,
    anchor_offset_ticks: u64,
) -> Result<SnapResult, SnapGridError> {
    let step = config.step_ticks_exact()?;
    let step_i = i128::from(step);
    let phase = match config.mode {
        SnapMode::Relative => i128::from(anchor_offset_ticks % step),
        SnapMode::Absolute | SnapMode::Magnetic => 0,
    };
    let origin = i128::from(config.origin_ticks) + phase;
    let offset = i128::from(tick) - origin;
    let snapped_offset = round_signed_to_step(offset, step_i, config.rounding)?;
    let raw_target = origin
        .checked_add(snapped_offset)
        .ok_or(SnapGridError::TickOverflow)?;
    if raw_target < 0 {
        return Err(SnapGridError::TickUnderflow);
    }
    if config.mode == SnapMode::Magnetic {
        let distance = (raw_target - i128::from(tick)).unsigned_abs();
        if distance > u128::from(config.magnet_radius_ticks) {
            return Ok(SnapResult {
                original_tick: tick,
                snapped_tick: tick,
                delta_ticks: 0,
                was_snapped: false,
            });
        }
    }
    let blended = apply_strength(i128::from(tick), raw_target, config.strength_pct);
    if blended < 0 {
        return Err(SnapGridError::TickUnderflow);
    }
    let snapped_tick = u64::try_from(blended).map_err(|_| SnapGridError::TickOverflow)?;
    let delta_ticks = i128::from(snapped_tick) - i128::from(tick);
    Ok(SnapResult {
        original_tick: tick,
        snapped_tick,
        delta_ticks,
        was_snapped: snapped_tick != tick,
    })
}

pub fn snap_delta_signed(
    base_tick: u64,
    delta_ticks: i128,
    config: &SnapConfig,
) -> Result<SnapResult, SnapGridError> {
    let candidate = i128::from(base_tick)
        .checked_add(delta_ticks)
        .ok_or(SnapGridError::TickOverflow)?;
    if candidate < 0 {
        return Err(SnapGridError::TickUnderflow);
    }
    let candidate_u64 = u64::try_from(candidate).map_err(|_| SnapGridError::TickOverflow)?;
    let anchor = base_tick.saturating_sub(config.origin_ticks);
    snap_tick(candidate_u64, config, anchor)
}

pub fn snap_range_preserving_length(
    start_tick: u64,
    end_tick: u64,
    config: &SnapConfig,
) -> Result<(u64, u64), SnapGridError> {
    if end_tick <= start_tick {
        return Err(SnapGridError::EmptyGridRange {
            start_tick,
            end_tick,
        });
    }
    let length = end_tick - start_tick;
    let snapped = snap_tick(start_tick, config, 0)?;
    let new_end = snapped
        .snapped_tick
        .checked_add(length)
        .ok_or(SnapGridError::TickOverflow)?;
    Ok((snapped.snapped_tick, new_end))
}

pub fn is_aligned_to_grid(tick: u64, config: &SnapConfig) -> Result<bool, SnapGridError> {
    let step = config.step_ticks_exact()?;
    let delta = (i128::from(tick) - i128::from(config.origin_ticks)).rem_euclid(i128::from(step));
    Ok(delta == 0)
}

pub fn next_grid_line(tick: u64, config: &SnapConfig) -> Result<u64, SnapGridError> {
    let step = config.step_ticks_exact()?;
    let step_i = i128::from(step);
    let origin = i128::from(config.origin_ticks);
    let offset = i128::from(tick) - origin;
    let next_q = offset.div_euclid(step_i) + 1;
    let target = origin
        .checked_add(
            next_q
                .checked_mul(step_i)
                .ok_or(SnapGridError::TickOverflow)?,
        )
        .ok_or(SnapGridError::TickOverflow)?;
    if target < 0 {
        return Err(SnapGridError::TickUnderflow);
    }
    u64::try_from(target).map_err(|_| SnapGridError::TickOverflow)
}

pub fn prev_grid_line(tick: u64, config: &SnapConfig) -> Result<u64, SnapGridError> {
    let step = config.step_ticks_exact()?;
    let step_i = i128::from(step);
    let origin = i128::from(config.origin_ticks);
    let offset = i128::from(tick) - origin;
    let rem = offset.rem_euclid(step_i);
    let prev_q = if rem == 0 {
        offset.div_euclid(step_i) - 1
    } else {
        offset.div_euclid(step_i)
    };
    let target = origin
        .checked_add(
            prev_q
                .checked_mul(step_i)
                .ok_or(SnapGridError::TickOverflow)?,
        )
        .ok_or(SnapGridError::TickOverflow)?;
    if target < 0 {
        return Err(SnapGridError::TickUnderflow);
    }
    u64::try_from(target).map_err(|_| SnapGridError::TickOverflow)
}

pub fn select_adaptive_division(
    time_signature: TimeSignature,
    feel: GridFeel,
    rule: AdaptiveGridRule,
) -> Result<GridBaseDivision, SnapGridError> {
    TimeSignature::new(time_signature.numerator, time_signature.denominator)?;
    let (feel_num, feel_den) = feel.ratio()?;
    if !rule.pixels_per_bar.is_finite()
        || rule.pixels_per_bar <= 0.0
        || !rule.min_line_spacing_px.is_finite()
        || rule.min_line_spacing_px <= 0.0
    {
        return Err(SnapGridError::InvalidAdaptiveDensity);
    }
    let feel_scale = (feel_num as f64) / (feel_den as f64);
    let mut selected = GridBaseDivision::Bar;
    for &division in &STRAIGHT_DIVISIONS {
        let divisions_per_bar = match division {
            GridBaseDivision::Bar => 1.0,
            GridBaseDivision::Half => {
                (f64::from(time_signature.numerator) * 2.0) / f64::from(time_signature.denominator)
            }
            GridBaseDivision::Quarter => {
                (f64::from(time_signature.numerator) * 4.0) / f64::from(time_signature.denominator)
            }
            GridBaseDivision::Eighth => {
                (f64::from(time_signature.numerator) * 8.0) / f64::from(time_signature.denominator)
            }
            GridBaseDivision::Sixteenth => {
                (f64::from(time_signature.numerator) * 16.0) / f64::from(time_signature.denominator)
            }
            GridBaseDivision::ThirtySecond => {
                (f64::from(time_signature.numerator) * 32.0) / f64::from(time_signature.denominator)
            }
            GridBaseDivision::SixtyFourth => {
                (f64::from(time_signature.numerator) * 64.0) / f64::from(time_signature.denominator)
            }
            GridBaseDivision::CustomTicks(_) => continue,
        };
        let effective_per_bar = if division == GridBaseDivision::Bar {
            1.0
        } else {
            divisions_per_bar / feel_scale
        };
        if effective_per_bar <= 0.0 {
            continue;
        }
        let spacing_px = rule.pixels_per_bar / effective_per_bar;
        if spacing_px >= rule.min_line_spacing_px {
            selected = division;
        }
    }
    Ok(selected)
}

pub fn enumerate_grid_lines(
    range_start: u64,
    range_end: u64,
    config: &SnapConfig,
) -> Result<Vec<GridLine>, SnapGridError> {
    if range_end <= range_start {
        return Err(SnapGridError::EmptyGridRange {
            start_tick: range_start,
            end_tick: range_end,
        });
    }
    let step = config.step_ticks_exact()?;
    let bar_ticks = config.time_signature.bar_ticks(config.ppq)?;
    let beat_ticks = config.time_signature.beat_ticks(config.ppq)?;
    let step_i = i128::from(step);
    let origin = i128::from(config.origin_ticks);

    let first_offset = i128::from(range_start) - origin;
    let first_rem = first_offset.rem_euclid(step_i);
    let first_tick_i = if first_rem == 0 {
        i128::from(range_start)
    } else {
        i128::from(range_start) + (step_i - first_rem)
    };
    if first_tick_i >= i128::from(range_end) {
        return Ok(Vec::new());
    }
    let span = i128::from(range_end) - first_tick_i;
    let estimated_i = ((span - 1) / step_i) + 1;
    let estimated = usize::try_from(estimated_i).unwrap_or(usize::MAX);
    if estimated > MAX_GRID_LINES {
        return Err(SnapGridError::TooManyGridLines {
            estimated,
            limit: MAX_GRID_LINES,
        });
    }

    let mut lines = Vec::with_capacity(estimated);
    let mut current = first_tick_i;
    while current < i128::from(range_end) {
        let tick = u64::try_from(current).map_err(|_| SnapGridError::TickOverflow)?;
        let rel = tick.saturating_sub(config.origin_ticks);
        let bar_index = rel / bar_ticks;
        let in_bar = rel % bar_ticks;
        let beat_index = in_bar / beat_ticks;
        let kind = if in_bar == 0 {
            GridLineKind::Bar
        } else if in_bar.is_multiple_of(beat_ticks) {
            GridLineKind::Beat
        } else if config.feel.is_tuplet() {
            GridLineKind::TupletSubdivision
        } else {
            GridLineKind::Subdivision
        };
        lines.push(GridLine {
            tick,
            kind,
            bar_index,
            beat_index,
        });
        current = current
            .checked_add(step_i)
            .ok_or(SnapGridError::TickOverflow)?;
    }
    Ok(lines)
}

#[cfg(test)]
mod tests;
