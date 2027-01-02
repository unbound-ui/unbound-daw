use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const PPQ: u64 = 960;
const MIN_STRING_COUNT: usize = 4;
const MAX_STRING_COUNT: usize = 12;
const MAX_SPREAD_TICKS: i64 = 480;
const MIN_VELOCITY: u8 = 1;
const MAX_VELOCITY: u8 = 127;
const MIN_CURVE_EXPONENT: f64 = 0.25;
const MAX_CURVE_EXPONENT: f64 = 4.0;
const MAX_TIMING_JITTER_TICKS: i64 = 24;
const MAX_VELOCITY_JITTER: i16 = 20;
const MAX_MIDI_NOTE: u8 = 127;

pub fn ppq() -> u64 {
    PPQ
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StrumDirection {
    Down,
    Up,
    MutedDown,
    MutedUp,
    Alternate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TimingCurveShape {
    Linear,
    Accelerating,
    Decelerating,
    SCurve,
    Exponential,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VelocityContour {
    Flat,
    Crescendo,
    Decrescendo,
    PeakCenter,
    AccentRoot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StringOrderingRule {
    LowToHigh,
    HighToLow,
    BassFirstThenHigh,
    CustomOrder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GuitarTuningPreset {
    StandardSix,
    DropD,
    OpenG,
    Dadgad,
    SevenStringStandard,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StrumSpecError {
    EmptyChordVoicing,
    StringCountOutOfRange {
        count: usize,
    },
    DuplicateStringIndex {
        string_index: u8,
    },
    InvalidStringIndex {
        string_index: u8,
        string_count: u8,
    },
    InvalidSpreadTicks {
        spread_ticks: i64,
    },
    InvalidBaseVelocity {
        velocity: u8,
    },
    InvalidVelocityRange {
        min_velocity: u8,
        max_velocity: u8,
    },
    InvalidCurveExponent {
        exponent: f64,
    },
    InvalidMidiNote {
        note: u8,
    },
    CustomOrderMismatch {
        expected: usize,
        actual: usize,
    },
    InvalidJitterBounds {
        timing_jitter_ticks: i64,
        velocity_jitter: i16,
    },
    InvalidMuteVelocityFactor {
        factor: f64,
    },
    NonFiniteParameter {
        field: String,
    },
    InvalidAnchorTick {
        anchor_tick: i64,
    },
    InvalidDurationTicks {
        duration_ticks: u64,
    },
    InvalidCurveSteps {
        steps: usize,
    },
}

impl fmt::Display for StrumSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyChordVoicing => write!(f, "和弦声部配置不能为空"),
            Self::StringCountOutOfRange { count } => {
                write!(
                    f,
                    "琴弦数量超出允许范围（{MIN_STRING_COUNT}..={MAX_STRING_COUNT}），当前为 {count}"
                )
            }
            Self::DuplicateStringIndex { string_index } => {
                write!(f, "琴弦索引重复：{string_index}")
            }
            Self::InvalidStringIndex {
                string_index,
                string_count,
            } => write!(
                f,
                "琴弦索引 {string_index} 超出当前琴弦数量 {string_count} 范围"
            ),
            Self::InvalidSpreadTicks { spread_ticks } => {
                write!(
                    f,
                    "扫弦总时差 {spread_ticks} 超出有效范围（0..={MAX_SPREAD_TICKS} ticks）"
                )
            }
            Self::InvalidBaseVelocity { velocity } => {
                write!(
                    f,
                    "基础力度 {velocity} 超出有效范围（{MIN_VELOCITY}..={MAX_VELOCITY}）"
                )
            }
            Self::InvalidVelocityRange {
                min_velocity,
                max_velocity,
            } => write!(
                f,
                "力度区间无效：最小值 {min_velocity} 与最大值 {max_velocity} 须满足 {MIN_VELOCITY} <= 最小 <= 最大 <= {MAX_VELOCITY}"
            ),
            Self::InvalidCurveExponent { exponent } => write!(
                f,
                "时差曲线指数 {exponent} 超出有效范围（{MIN_CURVE_EXPONENT}..={MAX_CURVE_EXPONENT}）"
            ),
            Self::InvalidMidiNote { note } => {
                write!(f, "MIDI 音高 {note} 超出有效范围（0..={MAX_MIDI_NOTE}）")
            }
            Self::CustomOrderMismatch { expected, actual } => {
                write!(
                    f,
                    "自定义发声顺序长度不匹配：期望 {expected}，实际 {actual}"
                )
            }
            Self::InvalidJitterBounds {
                timing_jitter_ticks,
                velocity_jitter,
            } => write!(
                f,
                "人性化抖动参数超出范围：时差抖动 {timing_jitter_ticks}（上限 {MAX_TIMING_JITTER_TICKS}），力度抖动 {velocity_jitter}（上限 {MAX_VELOCITY_JITTER}）"
            ),
            Self::InvalidMuteVelocityFactor { factor } => {
                write!(f, "制音扫弦力度系数 {factor} 须处于 0.0..=1.0 范围内")
            }
            Self::NonFiniteParameter { field } => {
                write!(f, "参数 {field} 必须为有限实数")
            }
            Self::InvalidAnchorTick { anchor_tick } => {
                write!(f, "起始锚点 tick {anchor_tick} 不能为负数")
            }
            Self::InvalidDurationTicks { duration_ticks } => {
                write!(f, "基础音符时值 {duration_ticks} 必须大于 0")
            }
            Self::InvalidCurveSteps { steps } => {
                write!(f, "曲线采样点数 {steps} 必须大于等于 2")
            }
        }
    }
}

impl Error for StrumSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuitarStringNote {
    pub string_index: u8,
    pub midi_note: u8,
    pub muted: bool,
    pub harmonic: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordVoicing {
    pub name: String,
    pub tuning: GuitarTuningPreset,
    pub string_count: u8,
    pub strings: Vec<GuitarStringNote>,
    pub muted_strings: BTreeSet<u8>,
    pub velocity_bias_by_string: BTreeMap<u8, i16>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StrumSpreadConfig {
    pub direction: StrumDirection,
    pub spread_ticks: i64,
    pub timing_curve: TimingCurveShape,
    pub timing_exponent: f64,
    pub velocity_contour: VelocityContour,
    pub min_velocity: u8,
    pub max_velocity: u8,
    pub base_velocity: u8,
    pub muted_velocity_factor: f64,
    pub ordering_rule: StringOrderingRule,
    pub custom_order: Vec<u8>,
    pub timing_jitter_ticks: i64,
    pub velocity_jitter: i16,
    pub seed: u64,
    pub preserve_chord_end: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StrumNoteEvent {
    pub string_index: u8,
    pub midi_note: u8,
    pub order_position: usize,
    pub offset_ticks: i64,
    pub start_tick: i64,
    pub duration_ticks: u64,
    pub velocity: u8,
    pub muted: bool,
    pub harmonic: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StrumSpreadPlan {
    pub direction: StrumDirection,
    pub anchor_tick: i64,
    pub total_spread_ticks: i64,
    pub events: Vec<StrumNoteEvent>,
    pub average_velocity: f64,
    pub peak_velocity: u8,
    pub min_event_velocity: u8,
    pub effective_order: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StrumCurveSample {
    pub position_norm: f64,
    pub timing_norm: f64,
    pub velocity_weight: f64,
}

impl Default for StrumSpreadConfig {
    fn default() -> Self {
        Self {
            direction: StrumDirection::Down,
            spread_ticks: 60,
            timing_curve: TimingCurveShape::Accelerating,
            timing_exponent: 1.5,
            velocity_contour: VelocityContour::Crescendo,
            min_velocity: 48,
            max_velocity: 118,
            base_velocity: 92,
            muted_velocity_factor: 0.55,
            ordering_rule: StringOrderingRule::LowToHigh,
            custom_order: Vec::new(),
            timing_jitter_ticks: 0,
            velocity_jitter: 0,
            seed: 193,
            preserve_chord_end: true,
        }
    }
}

pub fn default_tuning_pitches(preset: GuitarTuningPreset) -> Vec<u8> {
    match preset {
        GuitarTuningPreset::StandardSix => vec![40, 45, 50, 55, 59, 64],
        GuitarTuningPreset::DropD => vec![38, 45, 50, 55, 59, 64],
        GuitarTuningPreset::OpenG => vec![38, 43, 50, 55, 59, 62],
        GuitarTuningPreset::Dadgad => vec![38, 45, 50, 55, 57, 62],
        GuitarTuningPreset::SevenStringStandard => vec![35, 40, 45, 50, 55, 59, 64],
    }
}

pub fn validate_voicing(voicing: &ChordVoicing) -> Result<(), StrumSpecError> {
    let string_count = usize::from(voicing.string_count);
    if !(MIN_STRING_COUNT..=MAX_STRING_COUNT).contains(&string_count) {
        return Err(StrumSpecError::StringCountOutOfRange {
            count: string_count,
        });
    }
    if voicing.strings.is_empty() {
        return Err(StrumSpecError::EmptyChordVoicing);
    }

    let mut seen = BTreeSet::new();
    for item in &voicing.strings {
        if item.string_index >= voicing.string_count {
            return Err(StrumSpecError::InvalidStringIndex {
                string_index: item.string_index,
                string_count: voicing.string_count,
            });
        }
        if !seen.insert(item.string_index) {
            return Err(StrumSpecError::DuplicateStringIndex {
                string_index: item.string_index,
            });
        }
        if item.midi_note > MAX_MIDI_NOTE {
            return Err(StrumSpecError::InvalidMidiNote {
                note: item.midi_note,
            });
        }
    }

    for &muted_idx in &voicing.muted_strings {
        if muted_idx >= voicing.string_count {
            return Err(StrumSpecError::InvalidStringIndex {
                string_index: muted_idx,
                string_count: voicing.string_count,
            });
        }
    }

    for &bias_idx in voicing.velocity_bias_by_string.keys() {
        if bias_idx >= voicing.string_count {
            return Err(StrumSpecError::InvalidStringIndex {
                string_index: bias_idx,
                string_count: voicing.string_count,
            });
        }
    }

    Ok(())
}

pub fn validate_config(config: &StrumSpreadConfig, string_count: u8) -> Result<(), StrumSpecError> {
    if config.spread_ticks < 0 || config.spread_ticks > MAX_SPREAD_TICKS {
        return Err(StrumSpecError::InvalidSpreadTicks {
            spread_ticks: config.spread_ticks,
        });
    }
    if config.base_velocity < MIN_VELOCITY || config.base_velocity > MAX_VELOCITY {
        return Err(StrumSpecError::InvalidBaseVelocity {
            velocity: config.base_velocity,
        });
    }
    if config.min_velocity < MIN_VELOCITY
        || config.max_velocity > MAX_VELOCITY
        || config.min_velocity > config.max_velocity
    {
        return Err(StrumSpecError::InvalidVelocityRange {
            min_velocity: config.min_velocity,
            max_velocity: config.max_velocity,
        });
    }
    if !config.timing_exponent.is_finite() {
        return Err(StrumSpecError::NonFiniteParameter {
            field: String::from("timing_exponent"),
        });
    }
    if config.timing_exponent < MIN_CURVE_EXPONENT || config.timing_exponent > MAX_CURVE_EXPONENT {
        return Err(StrumSpecError::InvalidCurveExponent {
            exponent: config.timing_exponent,
        });
    }
    if !config.muted_velocity_factor.is_finite() {
        return Err(StrumSpecError::NonFiniteParameter {
            field: String::from("muted_velocity_factor"),
        });
    }
    if config.muted_velocity_factor < 0.0 || config.muted_velocity_factor > 1.0 {
        return Err(StrumSpecError::InvalidMuteVelocityFactor {
            factor: config.muted_velocity_factor,
        });
    }
    if config.timing_jitter_ticks < 0
        || config.timing_jitter_ticks > MAX_TIMING_JITTER_TICKS
        || config.velocity_jitter < 0
        || config.velocity_jitter > MAX_VELOCITY_JITTER
    {
        return Err(StrumSpecError::InvalidJitterBounds {
            timing_jitter_ticks: config.timing_jitter_ticks,
            velocity_jitter: config.velocity_jitter,
        });
    }

    if config.ordering_rule == StringOrderingRule::CustomOrder {
        let mut seen = BTreeSet::new();
        for &idx in &config.custom_order {
            if idx >= string_count {
                return Err(StrumSpecError::InvalidStringIndex {
                    string_index: idx,
                    string_count,
                });
            }
            if !seen.insert(idx) {
                return Err(StrumSpecError::DuplicateStringIndex { string_index: idx });
            }
        }
    }

    Ok(())
}

pub fn evaluate_timing_curve(position_norm: f64, shape: TimingCurveShape, exponent: f64) -> f64 {
    let t = position_norm.clamp(0.0, 1.0);
    let exp_clamped = exponent.clamp(MIN_CURVE_EXPONENT, MAX_CURVE_EXPONENT);
    match shape {
        TimingCurveShape::Linear => t,
        TimingCurveShape::Accelerating => t.powf(exp_clamped),
        TimingCurveShape::Decelerating => 1.0 - (1.0 - t).powf(exp_clamped),
        TimingCurveShape::SCurve => {
            let smooth = t * t * (3.0 - 2.0 * t);
            smooth.clamp(0.0, 1.0)
        }
        TimingCurveShape::Exponential => {
            let base = (exp_clamped * 2.0).max(0.5);
            let denom = base.exp() - 1.0;
            if denom.abs() <= f64::EPSILON {
                t
            } else {
                ((base * t).exp() - 1.0) / denom
            }
        }
    }
}

pub fn evaluate_velocity_contour(position_norm: f64, contour: VelocityContour) -> f64 {
    let t = position_norm.clamp(0.0, 1.0);
    match contour {
        VelocityContour::Flat => 1.0,
        VelocityContour::Crescendo => 0.72 + 0.28 * t,
        VelocityContour::Decrescendo => 1.0 - 0.28 * t,
        VelocityContour::PeakCenter => {
            let dist = (t - 0.5).abs() * 2.0;
            1.0 - 0.26 * dist * dist
        }
        VelocityContour::AccentRoot => {
            if t <= f64::EPSILON {
                1.0
            } else {
                0.74 + 0.16 * (1.0 - t)
            }
        }
    }
}

pub fn compute_splitmix64(seed: u64, stroke_index: u64, string_index: u8, tag: u64) -> u64 {
    let mixed = seed
        .wrapping_add(stroke_index.wrapping_mul(0x9E37_79B9_7F4A_7C15))
        .wrapping_add(u64::from(string_index).wrapping_mul(0xBF58_476D_1CE4_E5B9))
        .wrapping_add(tag.wrapping_mul(0x94D0_49BB_1331_11EB));
    let mut z = mixed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn signed_jitter_from_hash(hash: u64, bound: i64) -> i64 {
    if bound <= 0 {
        return 0;
    }
    let span = (bound as u64) * 2 + 1;
    let bucket = (hash % span) as i64;
    bucket - bound
}

fn effective_direction(direction: StrumDirection, stroke_index: u64) -> StrumDirection {
    match direction {
        StrumDirection::Alternate => {
            if stroke_index % 2 == 0 {
                StrumDirection::Down
            } else {
                StrumDirection::Up
            }
        }
        other => other,
    }
}

fn is_upstroke(direction: StrumDirection) -> bool {
    matches!(direction, StrumDirection::Up | StrumDirection::MutedUp)
}

fn is_muted_stroke(direction: StrumDirection) -> bool {
    matches!(
        direction,
        StrumDirection::MutedDown | StrumDirection::MutedUp
    )
}

pub fn resolve_string_order(
    voicing: &ChordVoicing,
    config: &StrumSpreadConfig,
    stroke_index: u64,
) -> Result<Vec<u8>, StrumSpecError> {
    validate_voicing(voicing)?;
    validate_config(config, voicing.string_count)?;

    let mut present_indices: Vec<u8> = voicing.strings.iter().map(|s| s.string_index).collect();
    present_indices.sort_unstable();

    let dir = effective_direction(config.direction, stroke_index);
    let ordered = match config.ordering_rule {
        StringOrderingRule::LowToHigh => {
            if is_upstroke(dir) {
                present_indices.reverse();
            }
            present_indices
        }
        StringOrderingRule::HighToLow => {
            present_indices.reverse();
            if is_upstroke(dir) {
                present_indices.reverse();
            }
            present_indices
        }
        StringOrderingRule::BassFirstThenHigh => {
            let mut result = Vec::with_capacity(present_indices.len());
            if let Some(&bass) = present_indices.first() {
                result.push(bass);
                let mut rest = present_indices[1..].to_vec();
                if is_upstroke(dir) {
                    rest.reverse();
                } else {
                    rest.reverse();
                    let shift = rest.len().saturating_sub(1);
                    rest.rotate_right(shift);
                }
                result.extend(rest);
            }
            result
        }
        StringOrderingRule::CustomOrder => {
            if config.custom_order.len() != present_indices.len() {
                return Err(StrumSpecError::CustomOrderMismatch {
                    expected: present_indices.len(),
                    actual: config.custom_order.len(),
                });
            }
            let present_set: BTreeSet<u8> = present_indices.iter().copied().collect();
            for &idx in &config.custom_order {
                if !present_set.contains(&idx) {
                    return Err(StrumSpecError::InvalidStringIndex {
                        string_index: idx,
                        string_count: voicing.string_count,
                    });
                }
            }
            let mut custom = config.custom_order.clone();
            if is_upstroke(dir) {
                custom.reverse();
            }
            custom
        }
    };

    Ok(ordered)
}

pub fn sample_curve_profile(
    config: &StrumSpreadConfig,
    steps: usize,
) -> Result<Vec<StrumCurveSample>, StrumSpecError> {
    if steps < 2 {
        return Err(StrumSpecError::InvalidCurveSteps { steps });
    }
    if !config.timing_exponent.is_finite() {
        return Err(StrumSpecError::NonFiniteParameter {
            field: String::from("timing_exponent"),
        });
    }
    if config.timing_exponent < MIN_CURVE_EXPONENT || config.timing_exponent > MAX_CURVE_EXPONENT {
        return Err(StrumSpecError::InvalidCurveExponent {
            exponent: config.timing_exponent,
        });
    }

    let denom = (steps - 1) as f64;
    let mut samples = Vec::with_capacity(steps);
    for idx in 0..steps {
        let pos = (idx as f64) / denom;
        let timing_norm = evaluate_timing_curve(pos, config.timing_curve, config.timing_exponent);
        let velocity_weight = evaluate_velocity_contour(pos, config.velocity_contour);
        samples.push(StrumCurveSample {
            position_norm: pos,
            timing_norm,
            velocity_weight,
        });
    }
    Ok(samples)
}

pub fn plan_strum_spread(
    voicing: &ChordVoicing,
    config: &StrumSpreadConfig,
    anchor_tick: i64,
    base_duration_ticks: u64,
    stroke_index: u64,
) -> Result<StrumSpreadPlan, StrumSpecError> {
    if anchor_tick < 0 {
        return Err(StrumSpecError::InvalidAnchorTick { anchor_tick });
    }
    if base_duration_ticks == 0 {
        return Err(StrumSpecError::InvalidDurationTicks {
            duration_ticks: base_duration_ticks,
        });
    }

    let resolved_dir = effective_direction(config.direction, stroke_index);
    let order = resolve_string_order(voicing, config, stroke_index)?;

    let mut note_by_string: BTreeMap<u8, &GuitarStringNote> = BTreeMap::new();
    for item in &voicing.strings {
        note_by_string.insert(item.string_index, item);
    }

    let count = order.len();
    let denom = if count > 1 { (count - 1) as f64 } else { 1.0 };
    let stroke_muted = is_muted_stroke(resolved_dir);
    let mut events = Vec::with_capacity(count);
    let mut velocity_sum: u64 = 0;
    let mut peak_velocity: u8 = MIN_VELOCITY;
    let mut min_event_velocity: u8 = MAX_VELOCITY;
    let mut max_offset: i64 = 0;

    for (pos_idx, &string_index) in order.iter().enumerate() {
        let Some(note_spec) = note_by_string.get(&string_index) else {
            return Err(StrumSpecError::InvalidStringIndex {
                string_index,
                string_count: voicing.string_count,
            });
        };

        let pos_norm = if count > 1 {
            (pos_idx as f64) / denom
        } else {
            0.0
        };
        let curve_t = evaluate_timing_curve(pos_norm, config.timing_curve, config.timing_exponent);
        let raw_offset = (curve_t * (config.spread_ticks as f64)).round() as i64;
        let time_hash = compute_splitmix64(config.seed, stroke_index, string_index, 1);
        let time_jitter = signed_jitter_from_hash(time_hash, config.timing_jitter_ticks);
        let offset_ticks = (raw_offset + time_jitter).clamp(0, MAX_SPREAD_TICKS);

        let weight = evaluate_velocity_contour(pos_norm, config.velocity_contour);
        let muted =
            stroke_muted || note_spec.muted || voicing.muted_strings.contains(&string_index);
        let bias = voicing
            .velocity_bias_by_string
            .get(&string_index)
            .copied()
            .unwrap_or(0);
        let vel_hash = compute_splitmix64(config.seed, stroke_index, string_index, 2);
        let vel_jitter =
            signed_jitter_from_hash(vel_hash, i64::from(config.velocity_jitter)) as i16;

        let mut raw_vel = (f64::from(config.base_velocity) * weight).round() as i16;
        if muted {
            raw_vel = (f64::from(raw_vel) * config.muted_velocity_factor).round() as i16;
        }
        let adjusted_vel = raw_vel + bias + vel_jitter;
        let velocity = adjusted_vel.clamp(
            i16::from(config.min_velocity),
            i16::from(config.max_velocity),
        ) as u8;

        let start_tick = anchor_tick + offset_ticks;
        let duration_ticks = if config.preserve_chord_end {
            base_duration_ticks
                .saturating_sub(offset_ticks as u64)
                .max(1)
        } else {
            base_duration_ticks
        };

        if offset_ticks > max_offset {
            max_offset = offset_ticks;
        }
        if velocity > peak_velocity {
            peak_velocity = velocity;
        }
        if velocity < min_event_velocity {
            min_event_velocity = velocity;
        }
        velocity_sum += u64::from(velocity);

        events.push(StrumNoteEvent {
            string_index,
            midi_note: note_spec.midi_note,
            order_position: pos_idx,
            offset_ticks,
            start_tick,
            duration_ticks,
            velocity,
            muted,
            harmonic: note_spec.harmonic,
        });
    }

    let average_velocity = if count > 0 {
        (velocity_sum as f64) / (count as f64)
    } else {
        0.0
    };

    Ok(StrumSpreadPlan {
        direction: resolved_dir,
        anchor_tick,
        total_spread_ticks: max_offset,
        events,
        average_velocity,
        peak_velocity,
        min_event_velocity,
        effective_order: order,
    })
}

pub fn plan_alternate_pattern(
    voicing: &ChordVoicing,
    config: &StrumSpreadConfig,
    anchor_ticks: &[i64],
    base_duration_ticks: u64,
) -> Result<Vec<StrumSpreadPlan>, StrumSpecError> {
    let mut plans = Vec::with_capacity(anchor_ticks.len());
    for (stroke_idx, &anchor_tick) in anchor_ticks.iter().enumerate() {
        let plan = plan_strum_spread(
            voicing,
            config,
            anchor_tick,
            base_duration_ticks,
            stroke_idx as u64,
        )?;
        plans.push(plan);
    }
    Ok(plans)
}

pub fn summarize_plan_zh(plan: &StrumSpreadPlan) -> String {
    let dir_label = match plan.direction {
        StrumDirection::Down => "下扫",
        StrumDirection::Up => "上扫",
        StrumDirection::MutedDown => "制音下扫",
        StrumDirection::MutedUp => "制音上扫",
        StrumDirection::Alternate => "交替扫弦",
    };
    format!(
        "{dir_label} | 锚点 {} ticks | 总时差 {} ticks | 音符数 {} | 力度范围 {}..={}（均值 {:.1}）",
        plan.anchor_tick,
        plan.total_spread_ticks,
        plan.events.len(),
        plan.min_event_velocity,
        plan.peak_velocity,
        plan.average_velocity
    )
}

#[cfg(test)]
mod tests;
