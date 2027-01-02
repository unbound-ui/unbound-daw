use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CompoundMeter {
    SixEight,
    NineEight,
    TwelveEight,
    SevenEight,
}

impl CompoundMeter {
    pub fn numerator(&self) -> u8 {
        match self {
            Self::SixEight => 6,
            Self::NineEight => 9,
            Self::TwelveEight => 12,
            Self::SevenEight => 7,
        }
    }

    pub fn denominator(&self) -> u8 {
        8
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::SixEight => "6/8",
            Self::NineEight => "9/8",
            Self::TwelveEight => "12/8",
            Self::SevenEight => "7/8",
        }
    }

    pub fn from_ratio(numerator: u8, denominator: u8) -> Result<Self, CompoundBeatGroupError> {
        if denominator != 8 {
            return Err(CompoundBeatGroupError::UnsupportedMeter {
                numerator,
                denominator,
            });
        }
        match numerator {
            6 => Ok(Self::SixEight),
            9 => Ok(Self::NineEight),
            12 => Ok(Self::TwelveEight),
            7 => Ok(Self::SevenEight),
            _ => Err(CompoundBeatGroupError::UnsupportedMeter {
                numerator,
                denominator,
            }),
        }
    }

    pub fn default_group_sizes(&self) -> Vec<u8> {
        match self {
            Self::SixEight => vec![3, 3],
            Self::NineEight => vec![3, 3, 3],
            Self::TwelveEight => vec![3, 3, 3, 3],
            Self::SevenEight => vec![2, 2, 3],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AccentLevel {
    Primary,
    Secondary,
    Tertiary,
    Subdivision,
}

impl AccentLevel {
    pub fn default_weight(&self) -> u16 {
        match self {
            Self::Primary => 1000,
            Self::Secondary => 750,
            Self::Tertiary => 500,
            Self::Subdivision => 250,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BeatGroupSpec {
    pub group_index: usize,
    pub start_eighth: u8,
    pub length_eighths: u8,
    pub start_tick_offset: u64,
    pub length_ticks: u64,
    pub accent: AccentLevel,
    pub weight: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompoundMeterSpec {
    pub meter: CompoundMeter,
    pub ppq: u32,
    pub group_sizes: Vec<u8>,
    pub group_weights: BTreeMap<usize, u16>,
    pub bar_start_tick: u64,
    pub expected_barline_tick: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarlineValidationReport {
    pub meter: CompoundMeter,
    pub bar_start_tick: u64,
    pub expected_bar_ticks: u64,
    pub actual_barline_tick: u64,
    pub tick_offset_delta: i128,
    pub aligned: bool,
    pub total_weight: u64,
    pub groups: Vec<BeatGroupSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompoundBeatGroupError {
    UnsupportedMeter {
        numerator: u8,
        denominator: u8,
    },
    InvalidPpq(u32),
    EmptyGroupSizes,
    InvalidGroupUnit {
        index: usize,
        value: u8,
    },
    GroupSumMismatch {
        expected: u8,
        actual: u8,
    },
    InvalidWeight {
        group_index: usize,
        weight: u16,
    },
    WeightGroupOutOfRange {
        group_index: usize,
        group_count: usize,
    },
    TickOverflow,
    BarlineTickBeforeStart {
        bar_start_tick: u64,
        barline_tick: u64,
    },
    BarlineOffsetMismatch {
        expected_tick: u64,
        actual_tick: u64,
        delta: i128,
    },
    DuplicateBarlineTick(u64),
    UnorderedBarlineTicks {
        prev_tick: u64,
        curr_tick: u64,
    },
    EmptyBarlineSequence,
    SpecCountMismatch {
        spec_count: usize,
        barline_count: usize,
    },
}

impl fmt::Display for CompoundBeatGroupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedMeter {
                numerator,
                denominator,
            } => write!(
                f,
                "不支持的复拍子拍号：{numerator}/{denominator}，仅支持 6/8、9/8、12/8、7/8"
            ),
            Self::InvalidPpq(ppq) => {
                write!(f, "无效的每四分音符 tick 数（PPQ）：{ppq}，必须为正偶数")
            }
            Self::EmptyGroupSizes => write!(f, "节拍分组列表不能为空"),
            Self::InvalidGroupUnit { index, value } => {
                write!(
                    f,
                    "第 {index} 个节拍分组长度无效：{value}，复拍子单组长度必须为 2 或 3"
                )
            }
            Self::GroupSumMismatch { expected, actual } => {
                write!(
                    f,
                    "节拍分组长度总和与拍号分子不匹配：期望 {expected}，实际 {actual}"
                )
            }
            Self::InvalidWeight {
                group_index,
                weight,
            } => write!(
                f,
                "第 {group_index} 组权重无效：{weight}，允许范围为 1..=1000"
            ),
            Self::WeightGroupOutOfRange {
                group_index,
                group_count,
            } => write!(
                f,
                "权重映射中的分组索引 {group_index} 越界，当前分组总数为 {group_count}"
            ),
            Self::TickOverflow => write!(f, "时间线 tick 计算发生整数溢出"),
            Self::BarlineTickBeforeStart {
                bar_start_tick,
                barline_tick,
            } => write!(
                f,
                "小节线 tick（{barline_tick}）早于小节起始 tick（{bar_start_tick}）"
            ),
            Self::BarlineOffsetMismatch {
                expected_tick,
                actual_tick,
                delta,
            } => write!(
                f,
                "小节线 tick 偏移不对齐：期望 {expected_tick}，实际 {actual_tick}，偏差 {delta}"
            ),
            Self::DuplicateBarlineTick(tick) => {
                write!(f, "小节线序列存在重复 tick：{tick}")
            }
            Self::UnorderedBarlineTicks {
                prev_tick,
                curr_tick,
            } => write!(
                f,
                "小节线序列未按严格递增排序：{prev_tick} 之后出现 {curr_tick}"
            ),
            Self::EmptyBarlineSequence => write!(f, "小节线校验序列不能为空"),
            Self::SpecCountMismatch {
                spec_count,
                barline_count,
            } => write!(
                f,
                "小节规范数量（{spec_count}）与小节线数量（{barline_count}）不一致"
            ),
        }
    }
}

impl std::error::Error for CompoundBeatGroupError {}

pub fn eighth_note_ticks(ppq: u32) -> Result<u64, CompoundBeatGroupError> {
    if ppq == 0 || !ppq.is_multiple_of(2) {
        return Err(CompoundBeatGroupError::InvalidPpq(ppq));
    }
    Ok(u64::from(ppq / 2))
}

pub fn bar_duration_ticks(meter: CompoundMeter, ppq: u32) -> Result<u64, CompoundBeatGroupError> {
    let eighth = eighth_note_ticks(ppq)?;
    eighth
        .checked_mul(u64::from(meter.numerator()))
        .ok_or(CompoundBeatGroupError::TickOverflow)
}

pub fn validate_group_sizes(
    meter: CompoundMeter,
    group_sizes: &[u8],
) -> Result<(), CompoundBeatGroupError> {
    if group_sizes.is_empty() {
        return Err(CompoundBeatGroupError::EmptyGroupSizes);
    }
    let mut sum: u8 = 0;
    for (index, &value) in group_sizes.iter().enumerate() {
        if value != 2 && value != 3 {
            return Err(CompoundBeatGroupError::InvalidGroupUnit { index, value });
        }
        sum = sum
            .checked_add(value)
            .ok_or(CompoundBeatGroupError::TickOverflow)?;
    }
    let expected = meter.numerator();
    if sum != expected {
        return Err(CompoundBeatGroupError::GroupSumMismatch {
            expected,
            actual: sum,
        });
    }
    Ok(())
}

pub fn accent_for_group(
    meter: CompoundMeter,
    group_index: usize,
    group_count: usize,
) -> AccentLevel {
    if group_index == 0 {
        return AccentLevel::Primary;
    }
    match meter {
        CompoundMeter::SixEight => AccentLevel::Secondary,
        CompoundMeter::NineEight => {
            if group_index == 1 {
                AccentLevel::Tertiary
            } else {
                AccentLevel::Secondary
            }
        }
        CompoundMeter::TwelveEight => {
            if group_index * 2 == group_count {
                AccentLevel::Secondary
            } else {
                AccentLevel::Tertiary
            }
        }
        CompoundMeter::SevenEight => {
            if group_index == group_count.saturating_sub(1) {
                AccentLevel::Secondary
            } else {
                AccentLevel::Tertiary
            }
        }
    }
}

pub fn default_group_weights(meter: CompoundMeter, group_sizes: &[u8]) -> BTreeMap<usize, u16> {
    let count = group_sizes.len();
    let mut weights = BTreeMap::new();
    for index in 0..count {
        let accent = accent_for_group(meter, index, count);
        weights.insert(index, accent.default_weight());
    }
    weights
}

pub fn build_spec(
    meter: CompoundMeter,
    ppq: u32,
    bar_start_tick: u64,
    custom_groups: Option<&[u8]>,
    custom_weights: Option<&BTreeMap<usize, u16>>,
) -> Result<CompoundMeterSpec, CompoundBeatGroupError> {
    let duration = bar_duration_ticks(meter, ppq)?;
    let group_sizes = match custom_groups {
        Some(groups) => {
            validate_group_sizes(meter, groups)?;
            groups.to_vec()
        }
        None => meter.default_group_sizes(),
    };
    let group_count = group_sizes.len();
    let mut group_weights = default_group_weights(meter, &group_sizes);
    if let Some(overrides) = custom_weights {
        for (&group_index, &weight) in overrides {
            if group_index >= group_count {
                return Err(CompoundBeatGroupError::WeightGroupOutOfRange {
                    group_index,
                    group_count,
                });
            }
            if weight == 0 || weight > 1000 {
                return Err(CompoundBeatGroupError::InvalidWeight {
                    group_index,
                    weight,
                });
            }
            group_weights.insert(group_index, weight);
        }
    }
    let expected_barline_tick = bar_start_tick
        .checked_add(duration)
        .ok_or(CompoundBeatGroupError::TickOverflow)?;
    Ok(CompoundMeterSpec {
        meter,
        ppq,
        group_sizes,
        group_weights,
        bar_start_tick,
        expected_barline_tick,
    })
}

pub fn expand_beat_groups(
    spec: &CompoundMeterSpec,
) -> Result<Vec<BeatGroupSpec>, CompoundBeatGroupError> {
    validate_group_sizes(spec.meter, &spec.group_sizes)?;
    let eighth = eighth_note_ticks(spec.ppq)?;
    let count = spec.group_sizes.len();
    let mut result = Vec::with_capacity(count);
    let mut cursor_eighth: u8 = 0;
    let mut cursor_tick: u64 = 0;
    for (index, &length_eighths) in spec.group_sizes.iter().enumerate() {
        let length_ticks = eighth
            .checked_mul(u64::from(length_eighths))
            .ok_or(CompoundBeatGroupError::TickOverflow)?;
        let accent = accent_for_group(spec.meter, index, count);
        let weight = spec
            .group_weights
            .get(&index)
            .copied()
            .unwrap_or_else(|| accent.default_weight());
        if weight == 0 || weight > 1000 {
            return Err(CompoundBeatGroupError::InvalidWeight {
                group_index: index,
                weight,
            });
        }
        result.push(BeatGroupSpec {
            group_index: index,
            start_eighth: cursor_eighth,
            length_eighths,
            start_tick_offset: cursor_tick,
            length_ticks,
            accent,
            weight,
        });
        cursor_eighth = cursor_eighth
            .checked_add(length_eighths)
            .ok_or(CompoundBeatGroupError::TickOverflow)?;
        cursor_tick = cursor_tick
            .checked_add(length_ticks)
            .ok_or(CompoundBeatGroupError::TickOverflow)?;
    }
    Ok(result)
}

pub fn validate_barline_offset(
    spec: &CompoundMeterSpec,
    actual_barline_tick: u64,
) -> Result<BarlineValidationReport, CompoundBeatGroupError> {
    if actual_barline_tick < spec.bar_start_tick {
        return Err(CompoundBeatGroupError::BarlineTickBeforeStart {
            bar_start_tick: spec.bar_start_tick,
            barline_tick: actual_barline_tick,
        });
    }
    let expected_bar_ticks = bar_duration_ticks(spec.meter, spec.ppq)?;
    let expected_barline_tick = spec
        .bar_start_tick
        .checked_add(expected_bar_ticks)
        .ok_or(CompoundBeatGroupError::TickOverflow)?;
    let delta = i128::from(actual_barline_tick) - i128::from(expected_barline_tick);
    if delta != 0 {
        return Err(CompoundBeatGroupError::BarlineOffsetMismatch {
            expected_tick: expected_barline_tick,
            actual_tick: actual_barline_tick,
            delta,
        });
    }
    let groups = expand_beat_groups(spec)?;
    let total_weight = groups
        .iter()
        .fold(0u64, |acc, group| acc + u64::from(group.weight));
    Ok(BarlineValidationReport {
        meter: spec.meter,
        bar_start_tick: spec.bar_start_tick,
        expected_bar_ticks,
        actual_barline_tick,
        tick_offset_delta: delta,
        aligned: true,
        total_weight,
        groups,
    })
}

pub fn validate_barline_sequence(
    specs: &[CompoundMeterSpec],
    barline_ticks: &[u64],
) -> Result<Vec<BarlineValidationReport>, CompoundBeatGroupError> {
    if barline_ticks.is_empty() {
        return Err(CompoundBeatGroupError::EmptyBarlineSequence);
    }
    if specs.len() != barline_ticks.len() {
        return Err(CompoundBeatGroupError::SpecCountMismatch {
            spec_count: specs.len(),
            barline_count: barline_ticks.len(),
        });
    }
    let mut seen = BTreeSet::new();
    let mut prev: Option<u64> = None;
    for &tick in barline_ticks {
        if !seen.insert(tick) {
            return Err(CompoundBeatGroupError::DuplicateBarlineTick(tick));
        }
        if let Some(prev_tick) = prev
            && tick < prev_tick
        {
            return Err(CompoundBeatGroupError::UnorderedBarlineTicks {
                prev_tick,
                curr_tick: tick,
            });
        }
        prev = Some(tick);
    }
    let mut reports = Vec::with_capacity(specs.len());
    for (spec, &actual_tick) in specs.iter().zip(barline_ticks.iter()) {
        reports.push(validate_barline_offset(spec, actual_tick)?);
    }
    Ok(reports)
}

pub fn beat_weight_at_tick(
    spec: &CompoundMeterSpec,
    tick: u64,
) -> Result<Option<(usize, u16, AccentLevel)>, CompoundBeatGroupError> {
    if tick < spec.bar_start_tick || tick >= spec.expected_barline_tick {
        return Ok(None);
    }
    let rel_tick = tick - spec.bar_start_tick;
    let groups = expand_beat_groups(spec)?;
    for group in groups {
        let end = group
            .start_tick_offset
            .checked_add(group.length_ticks)
            .ok_or(CompoundBeatGroupError::TickOverflow)?;
        if rel_tick >= group.start_tick_offset && rel_tick < end {
            return Ok(Some((group.group_index, group.weight, group.accent)));
        }
    }
    Ok(None)
}

pub fn collect_active_group_indices(
    spec: &CompoundMeterSpec,
    ticks: &[u64],
) -> Result<BTreeSet<usize>, CompoundBeatGroupError> {
    let mut active = BTreeSet::new();
    for &tick in ticks {
        if let Some((group_index, _, _)) = beat_weight_at_tick(spec, tick)? {
            active.insert(group_index);
        }
    }
    Ok(active)
}

#[cfg(test)]
mod tests;
