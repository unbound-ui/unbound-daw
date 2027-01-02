use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const CANONICAL_PPQ: u64 = 960;
const MIN_PPQ: u64 = 24;
const MAX_PPQ: u64 = 96_000;
const MAX_TUPLET_ACTUAL: u32 = 64;
const MAX_TUPLET_NORMAL: u32 = 64;
const MAX_BASE_SUBDIVISION: u32 = 64;
const MAX_CYCLE_BEATS: u32 = 64;
const MAX_LAYERS_PER_SPEC: usize = 16;
const DEFAULT_MAX_LCM_DIVISIONS: u64 = 1_000_000;

pub fn canonical_ppq() -> u64 {
    CANONICAL_PPQ
}

pub fn max_layers_per_spec() -> usize {
    MAX_LAYERS_PER_SPEC
}

pub fn default_max_lcm_divisions() -> u64 {
    DEFAULT_MAX_LCM_DIVISIONS
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TickRoundingPolicy {
    StrictExact,
    NearestTick,
    FloorTick,
    CeilTick,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TupletRatio {
    pub actual_notes: u32,
    pub normal_notes: u32,
    pub base_subdivision: u32,
}

impl TupletRatio {
    pub fn new(actual_notes: u32, normal_notes: u32, base_subdivision: u32) -> Self {
        Self {
            actual_notes,
            normal_notes,
            base_subdivision,
        }
    }

    pub fn triplet(base_subdivision: u32) -> Self {
        Self {
            actual_notes: 3,
            normal_notes: 2,
            base_subdivision,
        }
    }

    pub fn quintuplet(base_subdivision: u32) -> Self {
        Self {
            actual_notes: 5,
            normal_notes: 4,
            base_subdivision,
        }
    }

    pub fn septuplet(base_subdivision: u32) -> Self {
        Self {
            actual_notes: 7,
            normal_notes: 4,
            base_subdivision,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolyrhythmLayerSpec {
    pub layer_id: String,
    pub tuplet: TupletRatio,
    pub cycle_beats: u32,
    pub phase_offset_ticks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolyrhythmGridConfig {
    pub ppq: u64,
    pub max_lcm_divisions: u64,
    pub max_rounding_error_milliticks: u64,
    pub rounding_policy: TickRoundingPolicy,
    pub require_closed_cycle: bool,
}

impl Default for PolyrhythmGridConfig {
    fn default() -> Self {
        Self {
            ppq: CANONICAL_PPQ,
            max_lcm_divisions: DEFAULT_MAX_LCM_DIVISIONS,
            max_rounding_error_milliticks: 500,
            rounding_policy: TickRoundingPolicy::NearestTick,
            require_closed_cycle: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayerResolutionReport {
    pub layer_id: String,
    pub reduced_actual: u32,
    pub reduced_normal: u32,
    pub base_subdivision: u32,
    pub phase_offset_ticks: u64,
    pub steps_per_global_cycle: u64,
    pub exact_step_ticks_num: u64,
    pub exact_step_ticks_den: u64,
    pub is_exact_tick_grid: bool,
    pub max_rounding_error_milliticks: u64,
    pub lcm_subgrid_stride: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolyrhythmLcmPlan {
    pub ppq: u64,
    pub global_cycle_beats: u32,
    pub global_cycle_ticks: u64,
    pub lcm_grid_steps_per_cycle: u64,
    pub recommended_min_ppq: u64,
    pub ppq_divides_lcm_exactly: bool,
    pub lcm_unit_ticks_exact: Option<u64>,
    pub layers: BTreeMap<String, LayerResolutionReport>,
    pub coincident_grid_indices: BTreeSet<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TickAlignmentCheck {
    pub layer_id: String,
    pub input_tick: u64,
    pub nearest_step_index: u64,
    pub snapped_tick: u64,
    pub signed_offset_ticks: i64,
    pub abs_error_ticks: u64,
    pub within_tolerance: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolyrhythmAlignmentAudit {
    pub total_events: usize,
    pub aligned_events: usize,
    pub misaligned_events: usize,
    pub max_abs_error_ticks: u64,
    pub per_layer_aligned: BTreeMap<String, usize>,
    pub per_layer_misaligned: BTreeMap<String, usize>,
    pub checks: Vec<TickAlignmentCheck>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PolyrhythmLcmError {
    InvalidPpq {
        ppq: u64,
        min: u64,
        max: u64,
    },
    EmptyLayers,
    TooManyLayers {
        count: usize,
        max: usize,
    },
    EmptyLayerId,
    DuplicateLayerId {
        layer_id: String,
    },
    InvalidTupletRatio {
        layer_id: String,
        actual: u32,
        normal: u32,
    },
    InvalidBaseSubdivision {
        layer_id: String,
        subdivision: u32,
    },
    InvalidCycleBeats {
        layer_id: String,
        beats: u32,
        max: u32,
    },
    CycleNotClosed {
        layer_id: String,
        cycle_beats: u32,
        actual: u32,
        normal: u32,
        subdivision: u32,
    },
    LcmOverflow {
        left: u64,
        right: u64,
    },
    LcmResolutionExceeded {
        actual: u64,
        limit: u64,
    },
    NonExactTickGrid {
        layer_id: String,
        ppq: u64,
        cycle_ticks: u64,
        steps: u64,
    },
    RoundingErrorExceeded {
        layer_id: String,
        max_milliticks: u64,
        limit_milliticks: u64,
    },
    PhaseOffsetOutOfRange {
        layer_id: String,
        offset_ticks: u64,
        cycle_ticks: u64,
    },
    UnknownLayerId {
        layer_id: String,
    },
    InvalidZeroDenominator,
    ArithmeticOverflow {
        context: String,
    },
}

impl fmt::Display for PolyrhythmLcmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq { ppq, min, max } => {
                write!(f, "无效的每拍滴答数 {ppq}，允许范围为 {min}..={max}")
            }
            Self::EmptyLayers => write!(f, "复节奏声部列表不能为空"),
            Self::TooManyLayers { count, max } => {
                write!(f, "复节奏声部数量 {count} 超出上限 {max}")
            }
            Self::EmptyLayerId => write!(f, "复节奏声部标识不能为空"),
            Self::DuplicateLayerId { layer_id } => {
                write!(f, "检测到重复的复节奏声部标识：{layer_id}")
            }
            Self::InvalidTupletRatio {
                layer_id,
                actual,
                normal,
            } => write!(
                f,
                "声部 {layer_id} 的连音比 {actual}:{normal} 超出合法范围 1..={MAX_TUPLET_ACTUAL}"
            ),
            Self::InvalidBaseSubdivision {
                layer_id,
                subdivision,
            } => write!(
                f,
                "声部 {layer_id} 的基础分拍数 {subdivision} 无效，允许范围为 1..={MAX_BASE_SUBDIVISION}"
            ),
            Self::InvalidCycleBeats {
                layer_id,
                beats,
                max,
            } => write!(
                f,
                "声部 {layer_id} 的周期拍数 {beats} 无效，允许范围为 1..={max}"
            ),
            Self::CycleNotClosed {
                layer_id,
                cycle_beats,
                actual,
                normal,
                subdivision,
            } => write!(
                f,
                "声部 {layer_id} 在 {cycle_beats} 拍周期内无法闭合为整数步（连音比 {actual}:{normal}，基础分拍 {subdivision}）"
            ),
            Self::LcmOverflow { left, right } => {
                write!(f, "计算最小公倍数时发生整数溢出：{left} 与 {right}")
            }
            Self::LcmResolutionExceeded { actual, limit } => {
                write!(f, "最小公倍数网格分辨率 {actual} 超出允许上限 {limit}")
            }
            Self::NonExactTickGrid {
                layer_id,
                ppq,
                cycle_ticks,
                steps,
            } => write!(
                f,
                "声部 {layer_id} 在每拍 {ppq} 滴答下无法严格整除网格（周期总滴答 {cycle_ticks}，总步数 {steps}）"
            ),
            Self::RoundingErrorExceeded {
                layer_id,
                max_milliticks,
                limit_milliticks,
            } => write!(
                f,
                "声部 {layer_id} 的最大舍入误差 {max_milliticks} 毫滴答超过容差上限 {limit_milliticks} 毫滴答"
            ),
            Self::PhaseOffsetOutOfRange {
                layer_id,
                offset_ticks,
                cycle_ticks,
            } => write!(
                f,
                "声部 {layer_id} 的相位偏移 {offset_ticks} 滴答超出周期总长度 {cycle_ticks} 滴答"
            ),
            Self::UnknownLayerId { layer_id } => {
                write!(f, "未找到指定的复节奏声部标识：{layer_id}")
            }
            Self::InvalidZeroDenominator => write!(f, "有理数分母不能为零"),
            Self::ArithmeticOverflow { context } => {
                write!(f, "数值计算发生溢出：{context}")
            }
        }
    }
}

impl Error for PolyrhythmLcmError {}

pub fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

pub fn lcm_u64_checked(a: u64, b: u64) -> Result<u64, PolyrhythmLcmError> {
    if a == 0 || b == 0 {
        return Ok(0);
    }
    let g = gcd_u64(a, b);
    let scaled = u128::from(a / g) * u128::from(b);
    u64::try_from(scaled).map_err(|_| PolyrhythmLcmError::LcmOverflow { left: a, right: b })
}

pub fn lcm_slice_checked(values: &[u64], limit: u64) -> Result<u64, PolyrhythmLcmError> {
    if values.is_empty() {
        return Err(PolyrhythmLcmError::EmptyLayers);
    }
    let mut acc = 1_u64;
    for &value in values {
        if value == 0 {
            return Err(PolyrhythmLcmError::InvalidZeroDenominator);
        }
        acc = lcm_u64_checked(acc, value)?;
        if limit > 0 && acc > limit {
            return Err(PolyrhythmLcmError::LcmResolutionExceeded { actual: acc, limit });
        }
    }
    Ok(acc)
}

pub fn reduce_ratio(numerator: u64, denominator: u64) -> Result<(u64, u64), PolyrhythmLcmError> {
    if denominator == 0 {
        return Err(PolyrhythmLcmError::InvalidZeroDenominator);
    }
    if numerator == 0 {
        return Ok((0, 1));
    }
    let g = gcd_u64(numerator, denominator);
    Ok((numerator / g, denominator / g))
}

fn round_div_u128(
    numerator: u128,
    denominator: u128,
    policy: TickRoundingPolicy,
) -> Result<u64, PolyrhythmLcmError> {
    if denominator == 0 {
        return Err(PolyrhythmLcmError::InvalidZeroDenominator);
    }
    let q = numerator / denominator;
    let r = numerator % denominator;
    let result = match policy {
        TickRoundingPolicy::StrictExact => {
            if r != 0 {
                return Err(PolyrhythmLcmError::ArithmeticOverflow {
                    context: String::from("严格整除策略下存在非零余数"),
                });
            }
            q
        }
        TickRoundingPolicy::FloorTick => q,
        TickRoundingPolicy::CeilTick => {
            if r == 0 {
                q
            } else {
                q + 1
            }
        }
        TickRoundingPolicy::NearestTick => {
            if r.saturating_mul(2) >= denominator {
                q + 1
            } else {
                q
            }
        }
    };
    u64::try_from(result).map_err(|_| PolyrhythmLcmError::ArithmeticOverflow {
        context: String::from("舍入后滴答索引超出范围"),
    })
}

fn compute_max_rounding_error_milliticks(
    cycle_ticks: u64,
    steps: u64,
    policy: TickRoundingPolicy,
) -> u64 {
    if steps == 0 || cycle_ticks % steps == 0 {
        return 0;
    }
    let (_, den) = match reduce_ratio(cycle_ticks, steps) {
        Ok(pair) => pair,
        Err(_) => return 0,
    };
    if den <= 1 {
        return 0;
    }
    let max_rem = match policy {
        TickRoundingPolicy::StrictExact => den - 1,
        TickRoundingPolicy::FloorTick | TickRoundingPolicy::CeilTick => den - 1,
        TickRoundingPolicy::NearestTick => den / 2,
    };
    let scaled = u128::from(max_rem) * 1000_u128;
    let den_u128 = u128::from(den);
    let rounded = (scaled + den_u128 - 1) / den_u128;
    u64::try_from(rounded).unwrap_or(u64::MAX)
}

fn validate_layer_inputs(
    layers: &[PolyrhythmLayerSpec],
) -> Result<(u32, Vec<(String, u32, u32, u32, u32, u64)>), PolyrhythmLcmError> {
    if layers.is_empty() {
        return Err(PolyrhythmLcmError::EmptyLayers);
    }
    if layers.len() > MAX_LAYERS_PER_SPEC {
        return Err(PolyrhythmLcmError::TooManyLayers {
            count: layers.len(),
            max: MAX_LAYERS_PER_SPEC,
        });
    }
    let mut seen_ids = BTreeSet::new();
    let mut global_cycle_beats = 1_u64;
    let mut normalized = Vec::with_capacity(layers.len());
    for layer in layers {
        if layer.layer_id.trim().is_empty() {
            return Err(PolyrhythmLcmError::EmptyLayerId);
        }
        if !seen_ids.insert(layer.layer_id.clone()) {
            return Err(PolyrhythmLcmError::DuplicateLayerId {
                layer_id: layer.layer_id.clone(),
            });
        }
        let actual = layer.tuplet.actual_notes;
        let normal = layer.tuplet.normal_notes;
        if actual == 0 || normal == 0 || actual > MAX_TUPLET_ACTUAL || normal > MAX_TUPLET_NORMAL {
            return Err(PolyrhythmLcmError::InvalidTupletRatio {
                layer_id: layer.layer_id.clone(),
                actual,
                normal,
            });
        }
        let sub = layer.tuplet.base_subdivision;
        if sub == 0 || sub > MAX_BASE_SUBDIVISION {
            return Err(PolyrhythmLcmError::InvalidBaseSubdivision {
                layer_id: layer.layer_id.clone(),
                subdivision: sub,
            });
        }
        if layer.cycle_beats == 0 || layer.cycle_beats > MAX_CYCLE_BEATS {
            return Err(PolyrhythmLcmError::InvalidCycleBeats {
                layer_id: layer.layer_id.clone(),
                beats: layer.cycle_beats,
                max: MAX_CYCLE_BEATS,
            });
        }
        let g = gcd_u64(u64::from(actual), u64::from(normal));
        let red_actual = actual / (g as u32);
        let red_normal = normal / (g as u32);
        global_cycle_beats = lcm_u64_checked(global_cycle_beats, u64::from(layer.cycle_beats))?;
        if global_cycle_beats > u64::from(MAX_CYCLE_BEATS) {
            return Err(PolyrhythmLcmError::InvalidCycleBeats {
                layer_id: layer.layer_id.clone(),
                beats: layer.cycle_beats,
                max: MAX_CYCLE_BEATS,
            });
        }
        normalized.push((
            layer.layer_id.clone(),
            red_actual,
            red_normal,
            sub,
            layer.cycle_beats,
            layer.phase_offset_ticks,
        ));
    }
    Ok((global_cycle_beats as u32, normalized))
}

pub fn validate_and_plan_polyrhythm(
    config: &PolyrhythmGridConfig,
    layers: &[PolyrhythmLayerSpec],
) -> Result<PolyrhythmLcmPlan, PolyrhythmLcmError> {
    if config.ppq < MIN_PPQ || config.ppq > MAX_PPQ {
        return Err(PolyrhythmLcmError::InvalidPpq {
            ppq: config.ppq,
            min: MIN_PPQ,
            max: MAX_PPQ,
        });
    }
    if config.max_lcm_divisions == 0 {
        return Err(PolyrhythmLcmError::LcmResolutionExceeded {
            actual: 1,
            limit: 0,
        });
    }

    let (global_cycle_beats, normalized_layers) = validate_layer_inputs(layers)?;
    let global_cycle_ticks = u64::from(global_cycle_beats)
        .checked_mul(config.ppq)
        .ok_or_else(|| PolyrhythmLcmError::ArithmeticOverflow {
            context: String::from("计算全局周期总滴答数"),
        })?;

    let mut per_layer_steps: Vec<(String, u32, u32, u32, u64, u64)> =
        Vec::with_capacity(normalized_layers.len());
    let mut all_steps: Vec<u64> = Vec::with_capacity(normalized_layers.len());

    for (layer_id, red_actual, red_normal, sub, _, phase_offset_ticks) in normalized_layers {
        if phase_offset_ticks >= global_cycle_ticks {
            return Err(PolyrhythmLcmError::PhaseOffsetOutOfRange {
                layer_id,
                offset_ticks: phase_offset_ticks,
                cycle_ticks: global_cycle_ticks,
            });
        }
        let num = u128::from(global_cycle_beats) * u128::from(red_actual) * u128::from(sub);
        let den = u128::from(red_normal);
        if config.require_closed_cycle && num % den != 0 {
            return Err(PolyrhythmLcmError::CycleNotClosed {
                layer_id,
                cycle_beats: global_cycle_beats,
                actual: red_actual,
                normal: red_normal,
                subdivision: sub,
            });
        }
        let steps_u128 = num / den;
        if steps_u128 == 0 {
            return Err(PolyrhythmLcmError::CycleNotClosed {
                layer_id,
                cycle_beats: global_cycle_beats,
                actual: red_actual,
                normal: red_normal,
                subdivision: sub,
            });
        }
        let steps =
            u64::try_from(steps_u128).map_err(|_| PolyrhythmLcmError::ArithmeticOverflow {
                context: String::from("计算单声部周期总步数"),
            })?;
        all_steps.push(steps);
        per_layer_steps.push((
            layer_id,
            red_actual,
            red_normal,
            sub,
            phase_offset_ticks,
            steps,
        ));
    }

    let lcm_grid_steps_per_cycle = lcm_slice_checked(&all_steps, config.max_lcm_divisions)?;
    let beats_u64 = u64::from(global_cycle_beats);
    let beats_gcd = gcd_u64(lcm_grid_steps_per_cycle, beats_u64);
    let recommended_min_ppq = lcm_grid_steps_per_cycle / beats_gcd;

    let ppq_divides_lcm_exactly = global_cycle_ticks % lcm_grid_steps_per_cycle == 0;
    let lcm_unit_ticks_exact = if ppq_divides_lcm_exactly {
        Some(global_cycle_ticks / lcm_grid_steps_per_cycle)
    } else {
        None
    };

    let mut layer_reports = BTreeMap::new();
    let mut all_strides = Vec::with_capacity(per_layer_steps.len());

    for (layer_id, red_actual, red_normal, sub, phase_offset_ticks, steps) in per_layer_steps {
        let (step_num, step_den) = reduce_ratio(global_cycle_ticks, steps)?;
        let is_exact = step_den == 1;
        if config.rounding_policy == TickRoundingPolicy::StrictExact && !is_exact {
            return Err(PolyrhythmLcmError::NonExactTickGrid {
                layer_id,
                ppq: config.ppq,
                cycle_ticks: global_cycle_ticks,
                steps,
            });
        }
        let max_err_milli = compute_max_rounding_error_milliticks(
            global_cycle_ticks,
            steps,
            config.rounding_policy,
        );
        if max_err_milli > config.max_rounding_error_milliticks {
            return Err(PolyrhythmLcmError::RoundingErrorExceeded {
                layer_id,
                max_milliticks: max_err_milli,
                limit_milliticks: config.max_rounding_error_milliticks,
            });
        }
        let stride = lcm_grid_steps_per_cycle / steps;
        all_strides.push((stride, phase_offset_ticks));
        layer_reports.insert(
            layer_id.clone(),
            LayerResolutionReport {
                layer_id,
                reduced_actual: red_actual,
                reduced_normal: red_normal,
                base_subdivision: sub,
                phase_offset_ticks,
                steps_per_global_cycle: steps,
                exact_step_ticks_num: step_num,
                exact_step_ticks_den: step_den,
                is_exact_tick_grid: is_exact,
                max_rounding_error_milliticks: max_err_milli,
                lcm_subgrid_stride: stride,
            },
        );
    }

    let mut coincident_grid_indices = BTreeSet::new();
    let zero_phase_only = all_strides.iter().all(|&(_, phase)| phase == 0);
    if zero_phase_only {
        let mut stride_lcm = 1_u64;
        for &(stride, _) in &all_strides {
            stride_lcm = lcm_u64_checked(stride_lcm, stride)?;
        }
        if stride_lcm > 0 {
            let mut idx = 0_u64;
            while idx < lcm_grid_steps_per_cycle {
                coincident_grid_indices.insert(idx);
                match idx.checked_add(stride_lcm) {
                    Some(next) => idx = next,
                    None => break,
                }
            }
        }
    }

    Ok(PolyrhythmLcmPlan {
        ppq: config.ppq,
        global_cycle_beats,
        global_cycle_ticks,
        lcm_grid_steps_per_cycle,
        recommended_min_ppq,
        ppq_divides_lcm_exactly,
        lcm_unit_ticks_exact,
        layers: layer_reports,
        coincident_grid_indices,
    })
}

pub fn recommend_ppq_for_polyrhythm(
    layers: &[PolyrhythmLayerSpec],
    base_ppq: u64,
    max_ppq: u64,
) -> Result<u64, PolyrhythmLcmError> {
    if base_ppq < MIN_PPQ || base_ppq > MAX_PPQ {
        return Err(PolyrhythmLcmError::InvalidPpq {
            ppq: base_ppq,
            min: MIN_PPQ,
            max: MAX_PPQ,
        });
    }
    let config = PolyrhythmGridConfig {
        ppq: base_ppq,
        max_lcm_divisions: DEFAULT_MAX_LCM_DIVISIONS,
        max_rounding_error_milliticks: 1000,
        rounding_policy: TickRoundingPolicy::NearestTick,
        require_closed_cycle: true,
    };
    let plan = validate_and_plan_polyrhythm(&config, layers)?;
    let candidate = lcm_u64_checked(base_ppq, plan.recommended_min_ppq)?;
    if candidate > max_ppq {
        return Err(PolyrhythmLcmError::LcmResolutionExceeded {
            actual: candidate,
            limit: max_ppq,
        });
    }
    Ok(candidate)
}

pub fn compute_layer_step_ticks(
    plan: &PolyrhythmLcmPlan,
    layer_id: &str,
    step_index: u64,
    policy: TickRoundingPolicy,
) -> Result<u64, PolyrhythmLcmError> {
    let report = plan
        .layers
        .get(layer_id)
        .ok_or_else(|| PolyrhythmLcmError::UnknownLayerId {
            layer_id: layer_id.to_string(),
        })?;
    let num = u128::from(step_index) * u128::from(report.exact_step_ticks_num);
    let den = u128::from(report.exact_step_ticks_den);
    let base_tick =
        round_div_u128(num, den, policy).map_err(|_| PolyrhythmLcmError::NonExactTickGrid {
            layer_id: layer_id.to_string(),
            ppq: plan.ppq,
            cycle_ticks: plan.global_cycle_ticks,
            steps: report.steps_per_global_cycle,
        })?;
    base_tick
        .checked_add(report.phase_offset_ticks)
        .ok_or_else(|| PolyrhythmLcmError::ArithmeticOverflow {
            context: String::from("叠加声部相位偏移滴答数"),
        })
}

pub fn collect_layer_cycle_ticks(
    plan: &PolyrhythmLcmPlan,
    layer_id: &str,
    policy: TickRoundingPolicy,
) -> Result<Vec<u64>, PolyrhythmLcmError> {
    let report = plan
        .layers
        .get(layer_id)
        .ok_or_else(|| PolyrhythmLcmError::UnknownLayerId {
            layer_id: layer_id.to_string(),
        })?;
    let count = usize::try_from(report.steps_per_global_cycle).map_err(|_| {
        PolyrhythmLcmError::ArithmeticOverflow {
            context: String::from("声部周期步数超出内存索引上限"),
        }
    })?;
    let mut ticks = Vec::with_capacity(count);
    for step in 0..report.steps_per_global_cycle {
        let tick = compute_layer_step_ticks(plan, layer_id, step, policy)?;
        ticks.push(tick);
    }
    Ok(ticks)
}

pub fn check_event_tick_alignment(
    plan: &PolyrhythmLcmPlan,
    layer_id: &str,
    tick: u64,
    tolerance_ticks: u64,
    policy: TickRoundingPolicy,
) -> Result<TickAlignmentCheck, PolyrhythmLcmError> {
    let report = plan
        .layers
        .get(layer_id)
        .ok_or_else(|| PolyrhythmLcmError::UnknownLayerId {
            layer_id: layer_id.to_string(),
        })?;
    let relative_tick = tick.saturating_sub(report.phase_offset_ticks);
    let est_num = u128::from(relative_tick) * u128::from(report.exact_step_ticks_den);
    let est_den = u128::from(report.exact_step_ticks_num);
    let base_step =
        u64::try_from(est_num / est_den).map_err(|_| PolyrhythmLcmError::ArithmeticOverflow {
            context: String::from("估算最近连音步进索引"),
        })?;

    let mut best_step = base_step;
    let mut best_tick = compute_layer_step_ticks(plan, layer_id, base_step, policy)?;
    let mut best_err = tick.abs_diff(best_tick);

    for delta in [1_u64] {
        if let Some(prev_step) = base_step.checked_sub(delta) {
            let candidate_tick = compute_layer_step_ticks(plan, layer_id, prev_step, policy)?;
            let err = tick.abs_diff(candidate_tick);
            if err < best_err {
                best_err = err;
                best_step = prev_step;
                best_tick = candidate_tick;
            }
        }
        if let Some(next_step) = base_step.checked_add(delta) {
            let candidate_tick = compute_layer_step_ticks(plan, layer_id, next_step, policy)?;
            let err = tick.abs_diff(candidate_tick);
            if err < best_err {
                best_err = err;
                best_step = next_step;
                best_tick = candidate_tick;
            }
        }
    }

    let signed_i128 = i128::from(tick) - i128::from(best_tick);
    let signed_offset_ticks =
        i64::try_from(signed_i128).map_err(|_| PolyrhythmLcmError::ArithmeticOverflow {
            context: String::from("计算有符号滴答偏差"),
        })?;

    Ok(TickAlignmentCheck {
        layer_id: layer_id.to_string(),
        input_tick: tick,
        nearest_step_index: best_step,
        snapped_tick: best_tick,
        signed_offset_ticks,
        abs_error_ticks: best_err,
        within_tolerance: best_err <= tolerance_ticks,
    })
}

pub fn audit_midi_tick_stream(
    plan: &PolyrhythmLcmPlan,
    events: &[(&str, u64)],
    tolerance_ticks: u64,
    policy: TickRoundingPolicy,
) -> Result<PolyrhythmAlignmentAudit, PolyrhythmLcmError> {
    let mut checks = Vec::with_capacity(events.len());
    let mut aligned_events = 0_usize;
    let mut misaligned_events = 0_usize;
    let mut max_abs_error_ticks = 0_u64;
    let mut per_layer_aligned: BTreeMap<String, usize> = BTreeMap::new();
    let mut per_layer_misaligned: BTreeMap<String, usize> = BTreeMap::new();

    for &(layer_id, tick) in events {
        let check = check_event_tick_alignment(plan, layer_id, tick, tolerance_ticks, policy)?;
        if check.abs_error_ticks > max_abs_error_ticks {
            max_abs_error_ticks = check.abs_error_ticks;
        }
        if check.within_tolerance {
            aligned_events += 1;
            *per_layer_aligned.entry(layer_id.to_string()).or_insert(0) += 1;
        } else {
            misaligned_events += 1;
            *per_layer_misaligned
                .entry(layer_id.to_string())
                .or_insert(0) += 1;
        }
        checks.push(check);
    }

    Ok(PolyrhythmAlignmentAudit {
        total_events: events.len(),
        aligned_events,
        misaligned_events,
        max_abs_error_ticks,
        per_layer_aligned,
        per_layer_misaligned,
        checks,
    })
}

#[cfg(test)]
mod tests;
