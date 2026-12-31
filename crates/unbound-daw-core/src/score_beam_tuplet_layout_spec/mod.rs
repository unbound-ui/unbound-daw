use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const DEFAULT_PPQ: u64 = 960;
const BEAM_SLOPE_MIN_SP: f64 = -0.25;
const BEAM_SLOPE_MAX_SP: f64 = 0.25;
const BEAM_THICKNESS_SP: f64 = 0.50;
const BEAM_SECONDARY_GAP_SP: f64 = 0.75;
const MIN_STEM_LENGTH_SP: f64 = 2.50;
const DEFAULT_STEM_LENGTH_SP: f64 = 3.50;
const MIDDLE_STAFF_LINE_POS: i32 = 0;
const MAX_STAFF_POS_ABS: i32 = 40;
const MAX_BEAM_COUNT: u8 = 6;
const MAX_TUPLET_NESTING_DEPTH: usize = 6;
const SLOPE_EPSILON: f64 = 1e-6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeamTupletLayoutError {
    UnsupportedTimeSignature,
    InvalidPpq,
    InvalidNoteDuration,
    InvalidBeamCount,
    EmptyBeamGroup,
    InvalidStaffPosition,
    NonFiniteCoordinate,
    NonIncreasingPositions,
    InvalidSlopeLimit,
    InvalidStemLength,
    InvalidTupletRatio,
    TupletNestingTooDeep,
    TupletDurationMismatch,
    EmptyTupletMembers,
    ArithmeticOverflow,
}

impl BeamTupletLayoutError {
    pub const fn message_zh(self) -> &'static str {
        match self {
            Self::UnsupportedTimeSignature => "不支持的拍号配置",
            Self::InvalidPpq => "每四分音符刻度数必须大于零",
            Self::InvalidNoteDuration => "音符时值刻度必须大于零",
            Self::InvalidBeamCount => "符杠层数超出有效范围",
            Self::EmptyBeamGroup => "符杠分组不能为空",
            Self::InvalidStaffPosition => "音符谱线位置超出合理范围",
            Self::NonFiniteCoordinate => "符杠坐标包含非有限数值",
            Self::NonIncreasingPositions => "符杠组内音符横坐标必须严格递增",
            Self::InvalidSlopeLimit => "符杠斜率钳位区间参数无效",
            Self::InvalidStemLength => "最小符杆长度参数无效",
            Self::InvalidTupletRatio => "连音符比例分子与分母必须大于零",
            Self::TupletNestingTooDeep => "连音符嵌套层级超出最大允许深度",
            Self::TupletDurationMismatch => "连音符实际时值与目标时值不守恒",
            Self::EmptyTupletMembers => "连音符内部成员不能为空",
            Self::ArithmeticOverflow => "时值或比例计算发生整数溢出",
        }
    }
}

impl fmt::Display for BeamTupletLayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for BeamTupletLayoutError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SevenEightGrouping {
    #[default]
    TwoTwoThree,
    ThreeTwoTwo,
    TwoThreeTwo,
}

impl SevenEightGrouping {
    pub const fn eighth_counts(self) -> [u64; 3] {
        match self {
            Self::TwoTwoThree => [2, 2, 3],
            Self::ThreeTwoTwo => [3, 2, 2],
            Self::TwoThreeTwo => [2, 3, 2],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeamTimeSignature {
    TwoFour,
    ThreeFour,
    FourFour,
    SixEight,
    NineEight,
    TwelveEight,
    SevenEight(SevenEightGrouping),
}

impl BeamTimeSignature {
    pub const fn from_ratio(numerator: u8, denominator: u8) -> Result<Self, BeamTupletLayoutError> {
        match (numerator, denominator) {
            (2, 4) => Ok(Self::TwoFour),
            (3, 4) => Ok(Self::ThreeFour),
            (4, 4) => Ok(Self::FourFour),
            (6, 8) => Ok(Self::SixEight),
            (9, 8) => Ok(Self::NineEight),
            (12, 8) => Ok(Self::TwelveEight),
            (7, 8) => Ok(Self::SevenEight(SevenEightGrouping::TwoTwoThree)),
            _ => Err(BeamTupletLayoutError::UnsupportedTimeSignature),
        }
    }

    pub const fn ratio(self) -> (u8, u8) {
        match self {
            Self::TwoFour => (2, 4),
            Self::ThreeFour => (3, 4),
            Self::FourFour => (4, 4),
            Self::SixEight => (6, 8),
            Self::NineEight => (9, 8),
            Self::TwelveEight => (12, 8),
            Self::SevenEight(_) => (7, 8),
        }
    }

    pub fn ticks_per_bar(self, ppq: u64) -> Result<u64, BeamTupletLayoutError> {
        if ppq == 0 {
            return Err(BeamTupletLayoutError::InvalidPpq);
        }
        let eighth = eighth_ticks(ppq)?;
        let total_eighths: u64 = match self {
            Self::TwoFour => 4,
            Self::ThreeFour => 6,
            Self::FourFour => 8,
            Self::SixEight => 6,
            Self::NineEight => 9,
            Self::TwelveEight => 12,
            Self::SevenEight(_) => 7,
        };
        eighth
            .checked_mul(total_eighths)
            .ok_or(BeamTupletLayoutError::ArithmeticOverflow)
    }

    pub fn primary_group_lengths_ticks(self, ppq: u64) -> Result<Vec<u64>, BeamTupletLayoutError> {
        if ppq == 0 {
            return Err(BeamTupletLayoutError::InvalidPpq);
        }
        let eighth = eighth_ticks(ppq)?;
        let counts: &[u64] = match self {
            Self::TwoFour => &[2, 2],
            Self::ThreeFour => &[2, 2, 2],
            Self::FourFour => &[4, 4],
            Self::SixEight => &[3, 3],
            Self::NineEight => &[3, 3, 3],
            Self::TwelveEight => &[3, 3, 3, 3],
            Self::SevenEight(grouping) => match grouping {
                SevenEightGrouping::TwoTwoThree => &[2, 2, 3],
                SevenEightGrouping::ThreeTwoTwo => &[3, 2, 2],
                SevenEightGrouping::TwoThreeTwo => &[2, 3, 2],
            },
        };
        let mut lengths = Vec::with_capacity(counts.len());
        for &count in counts {
            lengths.push(
                eighth
                    .checked_mul(count)
                    .ok_or(BeamTupletLayoutError::ArithmeticOverflow)?,
            );
        }
        Ok(lengths)
    }

    pub fn secondary_break_offsets_ticks(
        self,
        ppq: u64,
    ) -> Result<Vec<u64>, BeamTupletLayoutError> {
        if ppq == 0 {
            return Err(BeamTupletLayoutError::InvalidPpq);
        }
        let eighth = eighth_ticks(ppq)?;
        let mut offsets = Vec::new();
        let step_eighths: u64 = match self {
            Self::TwoFour | Self::ThreeFour | Self::FourFour => 2,
            Self::SixEight | Self::NineEight | Self::TwelveEight => 3,
            Self::SevenEight(grouping) => {
                let mut acc = 0u64;
                for count in grouping.eighth_counts() {
                    acc = acc
                        .checked_add(
                            eighth
                                .checked_mul(count)
                                .ok_or(BeamTupletLayoutError::ArithmeticOverflow)?,
                        )
                        .ok_or(BeamTupletLayoutError::ArithmeticOverflow)?;
                    offsets.push(acc);
                }
                return Ok(offsets);
            }
        };
        let total_ticks = self.ticks_per_bar(ppq)?;
        let step_ticks = eighth
            .checked_mul(step_eighths)
            .ok_or(BeamTupletLayoutError::ArithmeticOverflow)?;
        let mut cursor = step_ticks;
        while cursor <= total_ticks {
            offsets.push(cursor);
            cursor = cursor
                .checked_add(step_ticks)
                .ok_or(BeamTupletLayoutError::ArithmeticOverflow)?;
        }
        Ok(offsets)
    }

    pub fn beam_group_boundaries(self, ppq: u64) -> Result<Vec<(u64, u64)>, BeamTupletLayoutError> {
        let lengths = self.primary_group_lengths_ticks(ppq)?;
        let mut ranges = Vec::with_capacity(lengths.len());
        let mut cursor = 0u64;
        for len in lengths {
            let end = cursor
                .checked_add(len)
                .ok_or(BeamTupletLayoutError::ArithmeticOverflow)?;
            ranges.push((cursor, end));
            cursor = end;
        }
        Ok(ranges)
    }
}

pub const fn default_ppq() -> u64 {
    DEFAULT_PPQ
}

fn eighth_ticks(ppq: u64) -> Result<u64, BeamTupletLayoutError> {
    if ppq == 0 || !ppq.is_multiple_of(2) {
        return Err(BeamTupletLayoutError::InvalidPpq);
    }
    Ok(ppq / 2)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StemDirection {
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeamableNote {
    pub id: u64,
    pub onset_tick: u64,
    pub duration_tick: u64,
    pub beam_count: u8,
    pub is_rest: bool,
    pub staff_pos_half_spaces: i32,
    pub x_sp: f64,
    pub voice_index: u8,
    pub has_multiple_voices: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BeamGroup {
    pub bar_index: u64,
    pub group_index: usize,
    pub boundary_start_tick: u64,
    pub boundary_end_tick: u64,
    pub voice_index: u8,
    pub note_ids: Vec<u64>,
    pub primary_beam_count: u8,
    pub secondary_breaks: Vec<usize>,
}

pub fn group_notes_into_beams(
    notes: &[BeamableNote],
    time_sig: BeamTimeSignature,
    ppq: u64,
) -> Result<Vec<BeamGroup>, BeamTupletLayoutError> {
    let ticks_per_bar = time_sig.ticks_per_bar(ppq)?;
    let boundaries = time_sig.beam_group_boundaries(ppq)?;
    let secondary_breaks = time_sig.secondary_break_offsets_ticks(ppq)?;

    let mut buckets: BTreeMap<(u8, u64, usize), Vec<BeamableNote>> = BTreeMap::new();
    for note in notes {
        if note.duration_tick == 0 {
            return Err(BeamTupletLayoutError::InvalidNoteDuration);
        }
        if note.beam_count > MAX_BEAM_COUNT {
            return Err(BeamTupletLayoutError::InvalidBeamCount);
        }
        if note.staff_pos_half_spaces.unsigned_abs() > MAX_STAFF_POS_ABS as u32 {
            return Err(BeamTupletLayoutError::InvalidStaffPosition);
        }
        if !note.x_sp.is_finite() {
            return Err(BeamTupletLayoutError::NonFiniteCoordinate);
        }
        let bar_index = note.onset_tick / ticks_per_bar;
        let tick_in_bar = note.onset_tick % ticks_per_bar;
        let mut group_index = 0usize;
        for (idx, &(start, end)) in boundaries.iter().enumerate() {
            if tick_in_bar >= start && tick_in_bar < end {
                group_index = idx;
                break;
            }
        }
        buckets
            .entry((note.voice_index, bar_index, group_index))
            .or_default()
            .push(*note);
    }

    let mut result = Vec::new();
    for ((voice_index, bar_index, group_index), mut bucket) in buckets {
        bucket.sort_by_key(|item| (item.onset_tick, item.id));
        let (rel_start, rel_end) = boundaries[group_index];
        let bar_origin = bar_index
            .checked_mul(ticks_per_bar)
            .ok_or(BeamTupletLayoutError::ArithmeticOverflow)?;
        let boundary_start_tick = bar_origin
            .checked_add(rel_start)
            .ok_or(BeamTupletLayoutError::ArithmeticOverflow)?;
        let boundary_end_tick = bar_origin
            .checked_add(rel_end)
            .ok_or(BeamTupletLayoutError::ArithmeticOverflow)?;

        let mut run: Vec<BeamableNote> = Vec::new();
        for note in bucket {
            if note.is_rest || note.beam_count == 0 {
                flush_beam_run(
                    &mut run,
                    bar_index,
                    group_index,
                    boundary_start_tick,
                    boundary_end_tick,
                    voice_index,
                    ticks_per_bar,
                    &secondary_breaks,
                    &mut result,
                );
            } else {
                run.push(note);
            }
        }
        flush_beam_run(
            &mut run,
            bar_index,
            group_index,
            boundary_start_tick,
            boundary_end_tick,
            voice_index,
            ticks_per_bar,
            &secondary_breaks,
            &mut result,
        );
    }
    Ok(result)
}

#[allow(clippy::too_many_arguments)]
fn flush_beam_run(
    run: &mut Vec<BeamableNote>,
    bar_index: u64,
    group_index: usize,
    boundary_start_tick: u64,
    boundary_end_tick: u64,
    voice_index: u8,
    ticks_per_bar: u64,
    secondary_offsets: &[u64],
    out: &mut Vec<BeamGroup>,
) {
    if run.len() >= 2 {
        let mut min_beam = MAX_BEAM_COUNT;
        let mut note_ids = Vec::with_capacity(run.len());
        let mut sec_breaks = Vec::new();
        for (idx, note) in run.iter().enumerate() {
            if note.beam_count < min_beam {
                min_beam = note.beam_count;
            }
            note_ids.push(note.id);
            if idx > 0 {
                let prev_in_bar = run[idx - 1].onset_tick % ticks_per_bar;
                let curr_in_bar = note.onset_tick % ticks_per_bar;
                let crosses = secondary_offsets
                    .iter()
                    .any(|&offset| prev_in_bar < offset && curr_in_bar >= offset);
                if crosses {
                    sec_breaks.push(idx);
                }
            }
        }
        out.push(BeamGroup {
            bar_index,
            group_index,
            boundary_start_tick,
            boundary_end_tick,
            voice_index,
            note_ids,
            primary_beam_count: min_beam.max(1),
            secondary_breaks: sec_breaks,
        });
    }
    run.clear();
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeamSlopeConfig {
    pub min_slope: f64,
    pub max_slope: f64,
    pub min_stem_length_sp: f64,
    pub default_stem_length_sp: f64,
    pub beam_thickness_sp: f64,
    pub secondary_gap_sp: f64,
}

impl Default for BeamSlopeConfig {
    fn default() -> Self {
        Self {
            min_slope: BEAM_SLOPE_MIN_SP,
            max_slope: BEAM_SLOPE_MAX_SP,
            min_stem_length_sp: MIN_STEM_LENGTH_SP,
            default_stem_length_sp: DEFAULT_STEM_LENGTH_SP,
            beam_thickness_sp: BEAM_THICKNESS_SP,
            secondary_gap_sp: BEAM_SECONDARY_GAP_SP,
        }
    }
}

impl BeamSlopeConfig {
    pub fn validate(&self) -> Result<(), BeamTupletLayoutError> {
        if !self.min_slope.is_finite()
            || !self.max_slope.is_finite()
            || self.min_slope > self.max_slope
        {
            return Err(BeamTupletLayoutError::InvalidSlopeLimit);
        }
        if !self.min_stem_length_sp.is_finite()
            || !self.default_stem_length_sp.is_finite()
            || !self.beam_thickness_sp.is_finite()
            || !self.secondary_gap_sp.is_finite()
            || self.min_stem_length_sp <= 0.0
            || self.default_stem_length_sp < self.min_stem_length_sp
            || self.beam_thickness_sp <= 0.0
            || self.secondary_gap_sp <= 0.0
        {
            return Err(BeamTupletLayoutError::InvalidStemLength);
        }
        Ok(())
    }
}

pub fn determine_stem_direction(
    staff_positions: &[i32],
    voice_index: u8,
    has_multiple_voices: bool,
) -> Result<StemDirection, BeamTupletLayoutError> {
    if staff_positions.is_empty() {
        return Err(BeamTupletLayoutError::EmptyBeamGroup);
    }
    for &pos in staff_positions {
        if pos.unsigned_abs() > MAX_STAFF_POS_ABS as u32 {
            return Err(BeamTupletLayoutError::InvalidStaffPosition);
        }
    }
    if has_multiple_voices {
        return if voice_index.is_multiple_of(2) {
            Ok(StemDirection::Up)
        } else {
            Ok(StemDirection::Down)
        };
    }

    let mut max_above = -1i32;
    let mut max_below = -1i32;
    for &pos in staff_positions {
        let delta = pos - MIDDLE_STAFF_LINE_POS;
        if delta >= 0 {
            if delta > max_above {
                max_above = delta;
            }
        } else {
            let below = -delta;
            if below > max_below {
                max_below = below;
            }
        }
    }

    if max_above >= max_below {
        Ok(StemDirection::Down)
    } else {
        Ok(StemDirection::Up)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeamGeometry {
    pub direction: StemDirection,
    pub raw_slope: f64,
    pub clamped_slope: f64,
    pub is_horizontal_forced: bool,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub start_tip_y_sp: f64,
    pub end_tip_y_sp: f64,
    pub beam_count: u8,
    pub beam_stack_height_sp: f64,
    pub min_actual_stem_len_sp: f64,
}

pub fn compute_beam_geometry(
    notes: &[BeamableNote],
    config: &BeamSlopeConfig,
) -> Result<BeamGeometry, BeamTupletLayoutError> {
    config.validate()?;
    if notes.is_empty() {
        return Err(BeamTupletLayoutError::EmptyBeamGroup);
    }
    let mut positions = Vec::with_capacity(notes.len());
    let mut max_beam_count = 0u8;
    for (idx, note) in notes.iter().enumerate() {
        if note.beam_count == 0 || note.beam_count > MAX_BEAM_COUNT {
            return Err(BeamTupletLayoutError::InvalidBeamCount);
        }
        if !note.x_sp.is_finite() {
            return Err(BeamTupletLayoutError::NonFiniteCoordinate);
        }
        if idx > 0 && note.x_sp <= notes[idx - 1].x_sp {
            return Err(BeamTupletLayoutError::NonIncreasingPositions);
        }
        if note.staff_pos_half_spaces.unsigned_abs() > MAX_STAFF_POS_ABS as u32 {
            return Err(BeamTupletLayoutError::InvalidStaffPosition);
        }
        positions.push(note.staff_pos_half_spaces);
        if note.beam_count > max_beam_count {
            max_beam_count = note.beam_count;
        }
    }

    let first = notes[0];
    let last = notes[notes.len() - 1];
    let direction =
        determine_stem_direction(&positions, first.voice_index, first.has_multiple_voices)?;

    let ys: Vec<f64> = notes
        .iter()
        .map(|n| f64::from(n.staff_pos_half_spaces) * 0.5)
        .collect();

    let all_equal = ys.iter().all(|&y| (y - ys[0]).abs() <= SLOPE_EPSILON);
    let ends_equal = (ys[0] - ys[ys.len() - 1]).abs() <= SLOPE_EPSILON;
    let is_horizontal_forced = all_equal || ends_equal || notes.len() == 1;

    let raw_slope = if notes.len() == 1 {
        0.0
    } else {
        ordinary_least_squares_slope(notes, &ys)
    };
    let clamped_slope = if is_horizontal_forced {
        0.0
    } else {
        raw_slope.clamp(config.min_slope, config.max_slope)
    };

    let beam_stack_height_sp =
        config.beam_thickness_sp + f64::from(max_beam_count - 1) * config.secondary_gap_sp;
    let required_stem_len = config.min_stem_length_sp
        + if max_beam_count > 1 {
            f64::from(max_beam_count - 1) * config.secondary_gap_sp
        } else {
            0.0
        };
    let target_stem_len = config.default_stem_length_sp.max(required_stem_len);

    let mean_x = notes.iter().map(|n| n.x_sp).sum::<f64>() / notes.len() as f64;
    let mean_y = ys.iter().sum::<f64>() / ys.len() as f64;

    let mut intercept = match direction {
        StemDirection::Up => mean_y + target_stem_len - clamped_slope * mean_x,
        StemDirection::Down => mean_y - target_stem_len - clamped_slope * mean_x,
    };

    for (note, &y) in notes.iter().zip(ys.iter()) {
        let beam_y = clamped_slope * note.x_sp + intercept;
        match direction {
            StemDirection::Up => {
                let actual = beam_y - y;
                if actual < required_stem_len {
                    intercept += required_stem_len - actual;
                }
            }
            StemDirection::Down => {
                let actual = y - beam_y;
                if actual < required_stem_len {
                    intercept -= required_stem_len - actual;
                }
            }
        }
    }

    let mut min_actual_stem_len_sp = f64::INFINITY;
    for (note, &y) in notes.iter().zip(ys.iter()) {
        let beam_y = clamped_slope * note.x_sp + intercept;
        let actual = match direction {
            StemDirection::Up => beam_y - y,
            StemDirection::Down => y - beam_y,
        };
        if actual < min_actual_stem_len_sp {
            min_actual_stem_len_sp = actual;
        }
    }

    Ok(BeamGeometry {
        direction,
        raw_slope,
        clamped_slope,
        is_horizontal_forced,
        start_x_sp: first.x_sp,
        end_x_sp: last.x_sp,
        start_tip_y_sp: clamped_slope * first.x_sp + intercept,
        end_tip_y_sp: clamped_slope * last.x_sp + intercept,
        beam_count: max_beam_count,
        beam_stack_height_sp,
        min_actual_stem_len_sp,
    })
}

fn ordinary_least_squares_slope(notes: &[BeamableNote], ys: &[f64]) -> f64 {
    let count = notes.len() as f64;
    let mean_x = notes.iter().map(|n| n.x_sp).sum::<f64>() / count;
    let mean_y = ys.iter().sum::<f64>() / count;
    let mut num = 0.0;
    let mut den = 0.0;
    for (note, &y) in notes.iter().zip(ys.iter()) {
        let dx = note.x_sp - mean_x;
        let dy = y - mean_y;
        num += dx * dy;
        den += dx * dx;
    }
    if den.abs() <= SLOPE_EPSILON {
        0.0
    } else {
        num / den
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TupletRatio {
    pub actual_notes: u64,
    pub normal_notes: u64,
}

impl TupletRatio {
    pub const fn new(actual_notes: u64, normal_notes: u64) -> Result<Self, BeamTupletLayoutError> {
        if actual_notes == 0 || normal_notes == 0 {
            return Err(BeamTupletLayoutError::InvalidTupletRatio);
        }
        Ok(Self {
            actual_notes,
            normal_notes,
        })
    }

    pub const fn simplified(self) -> Result<Self, BeamTupletLayoutError> {
        if self.actual_notes == 0 || self.normal_notes == 0 {
            return Err(BeamTupletLayoutError::InvalidTupletRatio);
        }
        let divisor = gcd_u64(self.actual_notes, self.normal_notes);
        Ok(Self {
            actual_notes: self.actual_notes / divisor,
            normal_notes: self.normal_notes / divisor,
        })
    }

    pub const fn compose(self, inner: Self) -> Result<Self, BeamTupletLayoutError> {
        if self.actual_notes == 0
            || self.normal_notes == 0
            || inner.actual_notes == 0
            || inner.normal_notes == 0
        {
            return Err(BeamTupletLayoutError::InvalidTupletRatio);
        }
        let Some(actual) = self.actual_notes.checked_mul(inner.actual_notes) else {
            return Err(BeamTupletLayoutError::ArithmeticOverflow);
        };
        let Some(normal) = self.normal_notes.checked_mul(inner.normal_notes) else {
            return Err(BeamTupletLayoutError::ArithmeticOverflow);
        };
        Self {
            actual_notes: actual,
            normal_notes: normal,
        }
        .simplified()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RationalDuration {
    pub numerator: u128,
    pub denominator: u128,
}

impl RationalDuration {
    pub const fn from_ticks(ticks: u64) -> Self {
        Self {
            numerator: ticks as u128,
            denominator: 1,
        }
    }

    pub const fn new(numerator: u128, denominator: u128) -> Result<Self, BeamTupletLayoutError> {
        if denominator == 0 {
            return Err(BeamTupletLayoutError::InvalidTupletRatio);
        }
        if numerator == 0 {
            return Ok(Self {
                numerator: 0,
                denominator: 1,
            });
        }
        let divisor = gcd_u128(numerator, denominator);
        Ok(Self {
            numerator: numerator / divisor,
            denominator: denominator / divisor,
        })
    }

    pub const fn checked_add(self, other: Self) -> Result<Self, BeamTupletLayoutError> {
        let Some(left) = self.numerator.checked_mul(other.denominator) else {
            return Err(BeamTupletLayoutError::ArithmeticOverflow);
        };
        let Some(right) = other.numerator.checked_mul(self.denominator) else {
            return Err(BeamTupletLayoutError::ArithmeticOverflow);
        };
        let Some(num) = left.checked_add(right) else {
            return Err(BeamTupletLayoutError::ArithmeticOverflow);
        };
        let Some(den) = self.denominator.checked_mul(other.denominator) else {
            return Err(BeamTupletLayoutError::ArithmeticOverflow);
        };
        Self::new(num, den)
    }

    pub const fn checked_mul_ratio(
        self,
        ratio: TupletRatio,
    ) -> Result<Self, BeamTupletLayoutError> {
        if ratio.actual_notes == 0 || ratio.normal_notes == 0 {
            return Err(BeamTupletLayoutError::InvalidTupletRatio);
        }
        let Some(num) = self.numerator.checked_mul(ratio.normal_notes as u128) else {
            return Err(BeamTupletLayoutError::ArithmeticOverflow);
        };
        let Some(den) = self.denominator.checked_mul(ratio.actual_notes as u128) else {
            return Err(BeamTupletLayoutError::ArithmeticOverflow);
        };
        Self::new(num, den)
    }

    pub const fn is_equal(self, other: Self) -> bool {
        self.numerator == other.numerator && self.denominator == other.denominator
    }

    pub fn to_exact_ticks(self) -> Result<u64, BeamTupletLayoutError> {
        if self.denominator == 0 || !self.numerator.is_multiple_of(self.denominator) {
            return Err(BeamTupletLayoutError::TupletDurationMismatch);
        }
        u64::try_from(self.numerator / self.denominator)
            .map_err(|_| BeamTupletLayoutError::ArithmeticOverflow)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TupletMember {
    Note {
        id: u64,
        written_duration_ticks: u64,
    },
    Rest {
        written_duration_ticks: u64,
    },
    Nested(TupletNode),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TupletNode {
    pub ratio: TupletRatio,
    pub target_duration_ticks: u64,
    pub members: Vec<TupletMember>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TupletValidationSummary {
    pub max_depth: usize,
    pub total_nodes: usize,
    pub total_leaf_events: usize,
    pub root_simplified_ratio: TupletRatio,
    pub max_composed_ratio: TupletRatio,
    pub written_total: RationalDuration,
    pub effective_total: RationalDuration,
    pub is_conserved: bool,
}

pub fn validate_tuplet_tree(
    root: &TupletNode,
) -> Result<TupletValidationSummary, BeamTupletLayoutError> {
    let parent_ratio = TupletRatio::new(1, 1)?;
    let (
        max_depth,
        total_nodes,
        total_leaf_events,
        max_composed_ratio,
        written_total,
        effective_total,
    ) = validate_tuplet_node(root, 1, parent_ratio)?;
    let root_simplified_ratio = root.ratio.simplified()?;
    let target = RationalDuration::from_ticks(root.target_duration_ticks);
    Ok(TupletValidationSummary {
        max_depth,
        total_nodes,
        total_leaf_events,
        root_simplified_ratio,
        max_composed_ratio,
        written_total,
        effective_total,
        is_conserved: effective_total.is_equal(target),
    })
}

#[allow(clippy::type_complexity)]
fn validate_tuplet_node(
    node: &TupletNode,
    depth: usize,
    accumulated_ratio: TupletRatio,
) -> Result<
    (
        usize,
        usize,
        usize,
        TupletRatio,
        RationalDuration,
        RationalDuration,
    ),
    BeamTupletLayoutError,
> {
    if depth > MAX_TUPLET_NESTING_DEPTH {
        return Err(BeamTupletLayoutError::TupletNestingTooDeep);
    }
    if node.target_duration_ticks == 0 {
        return Err(BeamTupletLayoutError::InvalidNoteDuration);
    }
    if node.members.is_empty() {
        return Err(BeamTupletLayoutError::EmptyTupletMembers);
    }
    let simplified = node.ratio.simplified()?;
    let composed = accumulated_ratio.compose(simplified)?;

    let mut max_depth = depth;
    let mut total_nodes = 1usize;
    let mut total_leaf_events = 0usize;
    let mut max_composed = composed;
    let mut written_sum = RationalDuration::from_ticks(0);

    for member in &node.members {
        match member {
            TupletMember::Note {
                written_duration_ticks,
                ..
            }
            | TupletMember::Rest {
                written_duration_ticks,
            } => {
                if *written_duration_ticks == 0 {
                    return Err(BeamTupletLayoutError::InvalidNoteDuration);
                }
                written_sum = written_sum
                    .checked_add(RationalDuration::from_ticks(*written_duration_ticks))?;
                total_leaf_events += 1;
            }
            TupletMember::Nested(child) => {
                let (child_depth, child_nodes, child_leaves, child_composed, _, _) =
                    validate_tuplet_node(child, depth + 1, composed)?;
                if child_depth > max_depth {
                    max_depth = child_depth;
                    max_composed = child_composed;
                }
                total_nodes += child_nodes;
                total_leaf_events += child_leaves;
                written_sum = written_sum
                    .checked_add(RationalDuration::from_ticks(child.target_duration_ticks))?;
            }
        }
    }

    let effective_sum = written_sum.checked_mul_ratio(simplified)?;
    let target = RationalDuration::from_ticks(node.target_duration_ticks);
    if !effective_sum.is_equal(target) {
        return Err(BeamTupletLayoutError::TupletDurationMismatch);
    }

    Ok((
        max_depth,
        total_nodes,
        total_leaf_events,
        max_composed,
        written_sum,
        effective_sum,
    ))
}

const fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

const fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

#[cfg(test)]
mod tests;
