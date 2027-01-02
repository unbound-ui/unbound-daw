use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_PPQ: u32 = 960;
const MAX_SUPPORTED_PPQ: u32 = 9_600;
const MIN_SWING_PERCENT_BP: u32 = 5_000;
const MAX_SWING_PERCENT_BP: u32 = 7_500;
const TRIPLET_SWING_PERCENT_BP: u32 = 6_667;
const MAX_STRENGTH_BP: u32 = 10_000;
const MAX_TRIPLET_SNAP_TOLERANCE_TICKS: u64 = 480;
const MAX_BATCH_EVENTS: usize = 4_096;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SwingGridDivision {
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    EighthTriplet,
    SixteenthTriplet,
}

impl SwingGridDivision {
    pub fn is_triplet(self) -> bool {
        matches!(self, Self::EighthTriplet | Self::SixteenthTriplet)
    }

    pub fn canonical_label(self) -> &'static str {
        match self {
            Self::Quarter => "1/4",
            Self::Eighth => "1/8",
            Self::Sixteenth => "1/16",
            Self::ThirtySecond => "1/32",
            Self::EighthTriplet => "1/8T",
            Self::SixteenthTriplet => "1/16T",
        }
    }

    pub fn base_step_ticks(self, ppq: u32) -> Result<u64, SwingOffsetError> {
        validate_ppq(ppq)?;
        let step = match self {
            Self::Quarter => u64::from(ppq),
            Self::Eighth => {
                if ppq % 2 != 0 {
                    return Err(SwingOffsetError::UnsupportedPpqForDivision {
                        ppq,
                        division: self,
                    });
                }
                u64::from(ppq / 2)
            }
            Self::Sixteenth => {
                if ppq % 4 != 0 {
                    return Err(SwingOffsetError::UnsupportedPpqForDivision {
                        ppq,
                        division: self,
                    });
                }
                u64::from(ppq / 4)
            }
            Self::ThirtySecond => {
                if ppq % 8 != 0 {
                    return Err(SwingOffsetError::UnsupportedPpqForDivision {
                        ppq,
                        division: self,
                    });
                }
                u64::from(ppq / 8)
            }
            Self::EighthTriplet => {
                if ppq % 3 != 0 {
                    return Err(SwingOffsetError::UnsupportedPpqForDivision {
                        ppq,
                        division: self,
                    });
                }
                u64::from(ppq / 3)
            }
            Self::SixteenthTriplet => {
                if ppq % 6 != 0 {
                    return Err(SwingOffsetError::UnsupportedPpqForDivision {
                        ppq,
                        division: self,
                    });
                }
                u64::from(ppq / 6)
            }
        };
        if step == 0 {
            return Err(SwingOffsetError::ZeroStepDuration { division: self });
        }
        Ok(step)
    }

    pub fn pair_span_ticks(self, ppq: u32) -> Result<u64, SwingOffsetError> {
        let step = self.base_step_ticks(ppq)?;
        let fallback_offset = match i64::try_from(step) {
            Ok(v) => v,
            Err(_) => i64::MAX,
        };
        step.checked_mul(2).ok_or(SwingOffsetError::TickOverflow {
            base_tick: step,
            offset_ticks: fallback_offset,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TripletAlignmentMode {
    PreserveStraight,
    AlignToTripletGrid,
    HybridBlend,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwingOffsetError {
    InvalidPpq {
        actual: u32,
    },
    UnsupportedPpqForDivision {
        ppq: u32,
        division: SwingGridDivision,
    },
    SwingPercentOutOfRange {
        actual_bp: u32,
        min_bp: u32,
        max_bp: u32,
    },
    StrengthOutOfRange {
        actual_bp: u32,
        max_bp: u32,
    },
    ToleranceOutOfRange {
        actual_ticks: u64,
        max_ticks: u64,
    },
    InvalidSwingRatio {
        numerator: u64,
        denominator: u64,
    },
    TickOverflow {
        base_tick: u64,
        offset_ticks: i64,
    },
    TooManyEvents {
        count: usize,
        max_count: usize,
    },
    DuplicateEventId {
        event_id: u64,
    },
    TripletConflictWithStraightSwing {
        swing_bp: u32,
        division: SwingGridDivision,
    },
    ZeroStepDuration {
        division: SwingGridDivision,
    },
}

impl fmt::Display for SwingOffsetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq { actual } => {
                write!(
                    f,
                    "无效的 PPQ 分辨率：{}（允许范围 1..={}）",
                    actual, MAX_SUPPORTED_PPQ
                )
            }
            Self::UnsupportedPpqForDivision { ppq, division } => {
                write!(
                    f,
                    "PPQ={} 无法整除量化网格 {}",
                    ppq,
                    division.canonical_label()
                )
            }
            Self::SwingPercentOutOfRange {
                actual_bp,
                min_bp,
                max_bp,
            } => {
                write!(
                    f,
                    "摇摆比例超出允许范围：{} bp（允许 {}..={} bp，即 50.00%..=75.00%）",
                    actual_bp, min_bp, max_bp
                )
            }
            Self::StrengthOutOfRange { actual_bp, max_bp } => {
                write!(
                    f,
                    "量化强度超出允许范围：{} bp（允许 0..={} bp）",
                    actual_bp, max_bp
                )
            }
            Self::ToleranceOutOfRange {
                actual_ticks,
                max_ticks,
            } => {
                write!(
                    f,
                    "三连音对齐容差超出上限：{} ticks（上限 {} ticks）",
                    actual_ticks, max_ticks
                )
            }
            Self::InvalidSwingRatio {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "无效的摇摆比例分数：{}/{}（分母必须大于 0）",
                    numerator, denominator
                )
            }
            Self::TickOverflow {
                base_tick,
                offset_ticks,
            } => {
                write!(
                    f,
                    "Tick 计算发生溢出或下溢：基准 {} + 偏移 {}",
                    base_tick, offset_ticks
                )
            }
            Self::TooManyEvents { count, max_count } => {
                write!(f, "批处理事件数量超限：{}（上限 {}）", count, max_count)
            }
            Self::DuplicateEventId { event_id } => {
                write!(f, "批处理中存在重复事件编号：{}", event_id)
            }
            Self::TripletConflictWithStraightSwing { swing_bp, division } => {
                write!(
                    f,
                    "三连音网格 {} 在直拍保留模式下不能叠加非 50% 摇摆比例（当前 {} bp）",
                    division.canonical_label(),
                    swing_bp
                )
            }
            Self::ZeroStepDuration { division } => {
                write!(
                    f,
                    "量化网格 {} 的基础步长为 0 tick",
                    division.canonical_label()
                )
            }
        }
    }
}

impl Error for SwingOffsetError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SwingQuantizeParams {
    pub ppq: u32,
    pub division: SwingGridDivision,
    pub swing_bp: u32,
    pub strength_bp: u32,
    pub triplet_mode: TripletAlignmentMode,
    pub triplet_tolerance_ticks: u64,
}

impl SwingQuantizeParams {
    pub fn default_sixteenth() -> Self {
        Self {
            ppq: DEFAULT_PPQ,
            division: SwingGridDivision::Sixteenth,
            swing_bp: MIN_SWING_PERCENT_BP,
            strength_bp: MAX_STRENGTH_BP,
            triplet_mode: TripletAlignmentMode::PreserveStraight,
            triplet_tolerance_ticks: 0,
        }
    }

    pub fn classic_triplet_eighth() -> Self {
        Self {
            ppq: DEFAULT_PPQ,
            division: SwingGridDivision::Eighth,
            swing_bp: TRIPLET_SWING_PERCENT_BP,
            strength_bp: MAX_STRENGTH_BP,
            triplet_mode: TripletAlignmentMode::AlignToTripletGrid,
            triplet_tolerance_ticks: 8,
        }
    }

    pub fn validate(&self) -> Result<(), SwingOffsetError> {
        validate_ppq(self.ppq)?;
        let _ = self.division.base_step_ticks(self.ppq)?;
        if self.swing_bp < MIN_SWING_PERCENT_BP || self.swing_bp > MAX_SWING_PERCENT_BP {
            return Err(SwingOffsetError::SwingPercentOutOfRange {
                actual_bp: self.swing_bp,
                min_bp: MIN_SWING_PERCENT_BP,
                max_bp: MAX_SWING_PERCENT_BP,
            });
        }
        if self.strength_bp > MAX_STRENGTH_BP {
            return Err(SwingOffsetError::StrengthOutOfRange {
                actual_bp: self.strength_bp,
                max_bp: MAX_STRENGTH_BP,
            });
        }
        if self.triplet_tolerance_ticks > MAX_TRIPLET_SNAP_TOLERANCE_TICKS {
            return Err(SwingOffsetError::ToleranceOutOfRange {
                actual_ticks: self.triplet_tolerance_ticks,
                max_ticks: MAX_TRIPLET_SNAP_TOLERANCE_TICKS,
            });
        }
        if self.division.is_triplet()
            && self.swing_bp != MIN_SWING_PERCENT_BP
            && self.triplet_mode == TripletAlignmentMode::PreserveStraight
        {
            return Err(SwingOffsetError::TripletConflictWithStraightSwing {
                swing_bp: self.swing_bp,
                division: self.division,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SwingOffsetEvent {
    pub event_id: u64,
    pub raw_tick: u64,
    pub velocity: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SwingOffsetResult {
    pub event_id: u64,
    pub raw_tick: u64,
    pub nearest_grid_tick: u64,
    pub subbeat_index: u64,
    pub is_offbeat_even_slot: bool,
    pub raw_swing_offset_ticks: i64,
    pub applied_delta_ticks: i64,
    pub quantized_tick: u64,
    pub triplet_aligned: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwingQuantizeReport {
    pub results: Vec<SwingOffsetResult>,
    pub offbeat_count: usize,
    pub triplet_aligned_count: usize,
    pub max_abs_delta_ticks: u64,
    pub by_subbeat_histogram: BTreeMap<u64, usize>,
    pub aligned_event_ids: BTreeSet<u64>,
}

fn validate_ppq(ppq: u32) -> Result<(), SwingOffsetError> {
    if ppq == 0 || ppq > MAX_SUPPORTED_PPQ {
        return Err(SwingOffsetError::InvalidPpq { actual: ppq });
    }
    Ok(())
}

fn div_round_half_up_u128(numerator: u128, denominator: u128) -> u128 {
    (numerator + denominator / 2) / denominator
}

fn div_round_half_away_i128(numerator: i128, denominator: i128) -> i128 {
    let half = denominator / 2;
    if numerator >= 0 {
        (numerator + half) / denominator
    } else {
        (numerator - half) / denominator
    }
}

pub fn normalize_swing_percent_from_ratio(
    numerator: u64,
    denominator: u64,
) -> Result<u32, SwingOffsetError> {
    if denominator == 0 {
        return Err(SwingOffsetError::InvalidSwingRatio {
            numerator,
            denominator,
        });
    }
    let bp_u128 = div_round_half_up_u128(
        u128::from(numerator) * u128::from(MAX_STRENGTH_BP),
        u128::from(denominator),
    );
    let bp = u32::try_from(bp_u128).map_err(|_| SwingOffsetError::SwingPercentOutOfRange {
        actual_bp: u32::MAX,
        min_bp: MIN_SWING_PERCENT_BP,
        max_bp: MAX_SWING_PERCENT_BP,
    })?;
    if bp < MIN_SWING_PERCENT_BP || bp > MAX_SWING_PERCENT_BP {
        return Err(SwingOffsetError::SwingPercentOutOfRange {
            actual_bp: bp,
            min_bp: MIN_SWING_PERCENT_BP,
            max_bp: MAX_SWING_PERCENT_BP,
        });
    }
    Ok(bp)
}

pub fn compute_even_subbeat_offset_ticks(
    params: &SwingQuantizeParams,
) -> Result<(i64, bool), SwingOffsetError> {
    params.validate()?;
    let pair_span = params.division.pair_span_ticks(params.ppq)?;
    if params.division.is_triplet() {
        if params.triplet_mode == TripletAlignmentMode::AlignToTripletGrid {
            return Ok((0, true));
        }
        if params.triplet_mode == TripletAlignmentMode::HybridBlend {
            let delta_bp = u128::from(params.swing_bp - MIN_SWING_PERCENT_BP);
            let offset_u128 = div_round_half_up_u128(
                u128::from(pair_span) * delta_bp,
                u128::from(MAX_STRENGTH_BP),
            );
            let offset_i64 =
                i64::try_from(offset_u128).map_err(|_| SwingOffsetError::TickOverflow {
                    base_tick: pair_span,
                    offset_ticks: i64::MAX,
                })?;
            return Ok((offset_i64, offset_i64 == 0));
        }
        return Ok((0, false));
    }

    let delta_bp = u128::from(params.swing_bp - MIN_SWING_PERCENT_BP);
    let straight_swing_offset = div_round_half_up_u128(
        u128::from(pair_span) * delta_bp,
        u128::from(MAX_STRENGTH_BP),
    );
    let exact_triplet_offset = div_round_half_up_u128(u128::from(pair_span), 6_u128);

    match params.triplet_mode {
        TripletAlignmentMode::PreserveStraight => {
            let offset_i64 = i64::try_from(straight_swing_offset).map_err(|_| {
                SwingOffsetError::TickOverflow {
                    base_tick: pair_span,
                    offset_ticks: i64::MAX,
                }
            })?;
            Ok((offset_i64, false))
        }
        TripletAlignmentMode::AlignToTripletGrid => {
            let offset_i64 = i64::try_from(exact_triplet_offset).map_err(|_| {
                SwingOffsetError::TickOverflow {
                    base_tick: pair_span,
                    offset_ticks: i64::MAX,
                }
            })?;
            Ok((offset_i64, true))
        }
        TripletAlignmentMode::HybridBlend => {
            let diff = straight_swing_offset.abs_diff(exact_triplet_offset);
            let chosen = if diff <= u128::from(params.triplet_tolerance_ticks) {
                (exact_triplet_offset, true)
            } else {
                (straight_swing_offset, false)
            };
            let offset_i64 =
                i64::try_from(chosen.0).map_err(|_| SwingOffsetError::TickOverflow {
                    base_tick: pair_span,
                    offset_ticks: i64::MAX,
                })?;
            Ok((offset_i64, chosen.1))
        }
    }
}

pub fn nearest_grid_position(raw_tick: u64, step_ticks: u64) -> (u64, u64) {
    let subbeat_index = div_round_half_up_u128(u128::from(raw_tick), u128::from(step_ticks));
    let idx = match u64::try_from(subbeat_index) {
        Ok(v) => v,
        Err(_) => u64::MAX,
    };
    let grid_tick = idx.saturating_mul(step_ticks);
    (grid_tick, idx)
}

pub fn canonical_triplet_target_tick(
    beat_start_tick: u64,
    division: SwingGridDivision,
    ppq: u32,
) -> Result<u64, SwingOffsetError> {
    let pair_span = division.pair_span_ticks(ppq)?;
    let offset_u128 = if division.is_triplet() {
        u128::from(division.base_step_ticks(ppq)?)
    } else {
        div_round_half_up_u128(u128::from(pair_span) * 2_u128, 3_u128)
    };
    let offset = u64::try_from(offset_u128).map_err(|_| SwingOffsetError::TickOverflow {
        base_tick: beat_start_tick,
        offset_ticks: i64::MAX,
    })?;
    let fallback_offset = match i64::try_from(offset) {
        Ok(v) => v,
        Err(_) => i64::MAX,
    };
    beat_start_tick
        .checked_add(offset)
        .ok_or(SwingOffsetError::TickOverflow {
            base_tick: beat_start_tick,
            offset_ticks: fallback_offset,
        })
}

pub fn apply_strength_blend(
    raw_tick: u64,
    target_tick: u64,
    strength_bp: u32,
) -> Result<(u64, i64), SwingOffsetError> {
    if strength_bp > MAX_STRENGTH_BP {
        return Err(SwingOffsetError::StrengthOutOfRange {
            actual_bp: strength_bp,
            max_bp: MAX_STRENGTH_BP,
        });
    }
    let full_delta = i128::from(target_tick) - i128::from(raw_tick);
    let blended_delta_i128 = div_round_half_away_i128(
        full_delta * i128::from(strength_bp),
        i128::from(MAX_STRENGTH_BP),
    );
    let quantized_i128 = i128::from(raw_tick) + blended_delta_i128;
    let delta_i64 =
        i64::try_from(blended_delta_i128).map_err(|_| SwingOffsetError::TickOverflow {
            base_tick: raw_tick,
            offset_ticks: if blended_delta_i128 < 0 {
                i64::MIN
            } else {
                i64::MAX
            },
        })?;
    let quantized_u64 =
        u64::try_from(quantized_i128).map_err(|_| SwingOffsetError::TickOverflow {
            base_tick: raw_tick,
            offset_ticks: delta_i64,
        })?;
    Ok((quantized_u64, delta_i64))
}

pub fn quantize_single_event(
    event: SwingOffsetEvent,
    params: &SwingQuantizeParams,
) -> Result<SwingOffsetResult, SwingOffsetError> {
    params.validate()?;
    let step_ticks = params.division.base_step_ticks(params.ppq)?;
    let (nearest_grid_tick, subbeat_index) = nearest_grid_position(event.raw_tick, step_ticks);
    let is_offbeat_even_slot = subbeat_index % 2 == 1;
    let (even_offset_ticks, triplet_aligned_flag) = compute_even_subbeat_offset_ticks(params)?;
    let raw_swing_offset_ticks = if is_offbeat_even_slot {
        even_offset_ticks
    } else {
        0
    };
    let target_i128 = i128::from(nearest_grid_tick) + i128::from(raw_swing_offset_ticks);
    let target_tick = u64::try_from(target_i128).map_err(|_| SwingOffsetError::TickOverflow {
        base_tick: nearest_grid_tick,
        offset_ticks: raw_swing_offset_ticks,
    })?;
    let (quantized_tick, applied_delta_ticks) =
        apply_strength_blend(event.raw_tick, target_tick, params.strength_bp)?;
    Ok(SwingOffsetResult {
        event_id: event.event_id,
        raw_tick: event.raw_tick,
        nearest_grid_tick,
        subbeat_index,
        is_offbeat_even_slot,
        raw_swing_offset_ticks,
        applied_delta_ticks,
        quantized_tick,
        triplet_aligned: is_offbeat_even_slot && triplet_aligned_flag,
    })
}

pub fn quantize_batch(
    events: &[SwingOffsetEvent],
    params: &SwingQuantizeParams,
) -> Result<SwingQuantizeReport, SwingOffsetError> {
    params.validate()?;
    if events.len() > MAX_BATCH_EVENTS {
        return Err(SwingOffsetError::TooManyEvents {
            count: events.len(),
            max_count: MAX_BATCH_EVENTS,
        });
    }
    let mut seen_ids = BTreeSet::new();
    let mut by_subbeat_histogram = BTreeMap::new();
    let mut aligned_event_ids = BTreeSet::new();
    let mut results = Vec::with_capacity(events.len());
    let mut offbeat_count = 0_usize;
    let mut triplet_aligned_count = 0_usize;
    let mut max_abs_delta_ticks = 0_u64;

    for event in events {
        if !seen_ids.insert(event.event_id) {
            return Err(SwingOffsetError::DuplicateEventId {
                event_id: event.event_id,
            });
        }
        let item = quantize_single_event(*event, params)?;
        if item.is_offbeat_even_slot {
            offbeat_count += 1;
        }
        if item.triplet_aligned {
            triplet_aligned_count += 1;
            aligned_event_ids.insert(item.event_id);
        }
        let abs_delta = item.applied_delta_ticks.unsigned_abs();
        if abs_delta > max_abs_delta_ticks {
            max_abs_delta_ticks = abs_delta;
        }
        let count_entry = by_subbeat_histogram.entry(item.subbeat_index).or_insert(0);
        *count_entry += 1;
        results.push(item);
    }

    Ok(SwingQuantizeReport {
        results,
        offbeat_count,
        triplet_aligned_count,
        max_abs_delta_ticks,
        by_subbeat_histogram,
        aligned_event_ids,
    })
}

#[cfg(test)]
mod tests;
