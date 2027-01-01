use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const MAX_TIME_SIG_NUMERATOR: u16 = 64;
const MAX_RATIO_VALUE: u32 = 64;
const MAX_TUPLET_VALUE: u16 = 64;
const MIN_PPQ: u32 = 24;
const MAX_PPQ: u32 = 15_360;
const MAX_MIDI_NOTE: u8 = 127;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MIDI_VELOCITY: u8 = 127;
const MIN_GATE_PERMILLE: u16 = 10;
const MAX_PERMILLE: u16 = 1_000;
const MAX_ACCENT_CYCLE_LEN: usize = 128;
const MAX_LAYERS: usize = 32;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

fn saturating_u64_to_i64(value: u64) -> i64 {
    match i64::try_from(value) {
        Ok(v) => v,
        Err(_) => i64::MAX,
    }
}

fn saturating_u64_to_u32(value: u64) -> u32 {
    match u32::try_from(value) {
        Ok(v) => v,
        Err(_) => u32::MAX,
    }
}

fn saturating_u64_to_u16(value: u64, fallback: u16) -> u16 {
    match u16::try_from(value) {
        Ok(v) => v,
        Err(_) => fallback,
    }
}

fn saturating_usize_to_u64(value: usize, fallback: u64) -> u64 {
    match u64::try_from(value) {
        Ok(v) => v,
        Err(_) => fallback,
    }
}

fn saturating_usize_to_i64(value: usize, fallback: i64) -> i64 {
    match i64::try_from(value) {
        Ok(v) => v,
        Err(_) => fallback,
    }
}

fn saturating_u64_to_usize(value: u64) -> usize {
    match usize::try_from(value) {
        Ok(v) => v,
        Err(_) => 0,
    }
}

fn saturating_i64_to_usize(value: i64) -> usize {
    match usize::try_from(value) {
        Ok(v) => v,
        Err(_) => 0,
    }
}

fn saturating_i64_to_u64(value: i64) -> u64 {
    match u64::try_from(value) {
        Ok(v) => v,
        Err(_) => 0,
    }
}

fn saturating_u128_to_u64(value: u128, fallback: u64) -> u64 {
    match u64::try_from(value) {
        Ok(v) => v,
        Err(_) => fallback,
    }
}

fn saturating_u32_to_i32(value: u32, fallback: i32) -> i32 {
    match i32::try_from(value) {
        Ok(v) => v,
        Err(_) => fallback,
    }
}

fn saturating_i32_to_u32(value: i32, fallback: u32) -> u32 {
    match u32::try_from(value) {
        Ok(v) => v,
        Err(_) => fallback,
    }
}

fn saturating_u32_to_u8(value: u32, fallback: u8) -> u8 {
    match u8::try_from(value) {
        Ok(v) => v,
        Err(_) => fallback,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PolyrhythmSpecError {
    InvalidPpq {
        ppq: u32,
    },
    InvalidTimeSignature {
        numerator: u16,
        denominator: u16,
    },
    InvalidPolyrhythmRatio {
        pulse_count: u32,
        reference_count: u32,
    },
    InvalidTuplet {
        actual_notes: u16,
        normal_notes: u16,
        reason: String,
    },
    InvalidAccentTemplate {
        template_id: String,
        reason: String,
    },
    InvalidLayer {
        layer_id: String,
        reason: String,
    },
    DuplicateLayerId {
        layer_id: String,
    },
    EmptyLayerSet,
    TooManyLayers {
        count: usize,
        max: usize,
    },
    ArithmeticOverflow {
        context: String,
    },
    DivisionByZero {
        context: String,
    },
    InvalidMeasureRange {
        measure_count: u32,
    },
    SerializationFormat {
        line: usize,
        reason: String,
    },
}

impl fmt::Display for PolyrhythmSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq { ppq } => write!(
                f,
                "每四分音符刻度数无效：{ppq}，合法范围为 {MIN_PPQ} 至 {MAX_PPQ}"
            ),
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => write!(
                f,
                "拍号无效：{numerator}/{denominator}，分子须在 1 至 {MAX_TIME_SIG_NUMERATOR} 之间且分母须为 1、2、4、8、16 或 32"
            ),
            Self::InvalidPolyrhythmRatio {
                pulse_count,
                reference_count,
            } => write!(
                f,
                "复节奏周期比无效：{pulse_count}:{reference_count}，双方均须在 1 至 {MAX_RATIO_VALUE} 之间"
            ),
            Self::InvalidTuplet {
                actual_notes,
                normal_notes,
                reason,
            } => write!(f, "连音配置无效（{actual_notes}:{normal_notes}）：{reason}"),
            Self::InvalidAccentTemplate {
                template_id,
                reason,
            } => write!(f, "重音周期模板「{template_id}」无效：{reason}"),
            Self::InvalidLayer { layer_id, reason } => {
                write!(f, "声部层「{layer_id}」无效：{reason}")
            }
            Self::DuplicateLayerId { layer_id } => {
                write!(f, "声部层标识重复：「{layer_id}」")
            }
            Self::EmptyLayerSet => write!(f, "复节奏规范至少需要包含一个声部层"),
            Self::TooManyLayers { count, max } => {
                write!(f, "声部层数量超限：当前 {count}，上限 {max}")
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "算术运算溢出：{context}")
            }
            Self::DivisionByZero { context } => {
                write!(f, "发生除零错误：{context}")
            }
            Self::InvalidMeasureRange { measure_count } => {
                write!(f, "展开小节数无效：{measure_count}，须大于 0")
            }
            Self::SerializationFormat { line, reason } => {
                write!(f, "规范文本第 {line} 行解析失败：{reason}")
            }
        }
    }
}

impl Error for PolyrhythmSpecError {}

pub fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let rem = a % b;
        a = b;
        b = rem;
    }
    a
}

pub fn lcm_u64(a: u64, b: u64) -> Result<u64, PolyrhythmSpecError> {
    if a == 0 || b == 0 {
        return Ok(0);
    }
    let g = gcd_u64(a, b);
    let reduced = a / g;
    reduced
        .checked_mul(b)
        .ok_or_else(|| PolyrhythmSpecError::ArithmeticOverflow {
            context: "计算最小公倍数时超出范围".to_string(),
        })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RationalTick {
    pub numerator: u64,
    pub denominator: u64,
}

impl RationalTick {
    pub fn new(numerator: u64, denominator: u64) -> Result<Self, PolyrhythmSpecError> {
        if denominator == 0 {
            return Err(PolyrhythmSpecError::DivisionByZero {
                context: "构造有理数刻度时分母为零".to_string(),
            });
        }
        if numerator == 0 {
            return Ok(Self {
                numerator: 0,
                denominator: 1,
            });
        }
        let g = gcd_u64(numerator, denominator);
        Ok(Self {
            numerator: numerator / g,
            denominator: denominator / g,
        })
    }

    pub fn from_integer(value: u64) -> Self {
        Self {
            numerator: value,
            denominator: 1,
        }
    }

    pub fn is_integer(&self) -> bool {
        self.denominator == 1
    }

    pub fn checked_add(self, rhs: Self) -> Result<Self, PolyrhythmSpecError> {
        let left = u128::from(self.numerator)
            .checked_mul(u128::from(rhs.denominator))
            .ok_or_else(|| PolyrhythmSpecError::ArithmeticOverflow {
                context: "有理数刻度加法分子溢出".to_string(),
            })?;
        let right = u128::from(rhs.numerator)
            .checked_mul(u128::from(self.denominator))
            .ok_or_else(|| PolyrhythmSpecError::ArithmeticOverflow {
                context: "有理数刻度加法分子溢出".to_string(),
            })?;
        let num =
            left.checked_add(right)
                .ok_or_else(|| PolyrhythmSpecError::ArithmeticOverflow {
                    context: "有理数刻度加法求和溢出".to_string(),
                })?;
        let den = u128::from(self.denominator)
            .checked_mul(u128::from(rhs.denominator))
            .ok_or_else(|| PolyrhythmSpecError::ArithmeticOverflow {
                context: "有理数刻度加法分母溢出".to_string(),
            })?;
        reduce_u128_rational(num, den, "有理数刻度加法结果溢出")
    }

    pub fn checked_mul(self, rhs: Self) -> Result<Self, PolyrhythmSpecError> {
        let num = u128::from(self.numerator)
            .checked_mul(u128::from(rhs.numerator))
            .ok_or_else(|| PolyrhythmSpecError::ArithmeticOverflow {
                context: "有理数刻度乘法分子溢出".to_string(),
            })?;
        let den = u128::from(self.denominator)
            .checked_mul(u128::from(rhs.denominator))
            .ok_or_else(|| PolyrhythmSpecError::ArithmeticOverflow {
                context: "有理数刻度乘法分母溢出".to_string(),
            })?;
        reduce_u128_rational(num, den, "有理数刻度乘法结果溢出")
    }

    pub fn checked_div(self, rhs: Self) -> Result<Self, PolyrhythmSpecError> {
        if rhs.numerator == 0 {
            return Err(PolyrhythmSpecError::DivisionByZero {
                context: "有理数刻度除法除数为零".to_string(),
            });
        }
        let reciprocal = Self {
            numerator: rhs.denominator,
            denominator: rhs.numerator,
        };
        self.checked_mul(reciprocal)
    }

    pub fn floor_tick(self) -> u64 {
        self.numerator / self.denominator
    }

    pub fn rounded_tick(self) -> u64 {
        let q = self.numerator / self.denominator;
        let rem = self.numerator % self.denominator;
        if u128::from(rem) * 2 >= u128::from(self.denominator) {
            q.saturating_add(1)
        } else {
            q
        }
    }

    pub fn abs_diff(self, rhs: Self) -> Result<Self, PolyrhythmSpecError> {
        let left = u128::from(self.numerator) * u128::from(rhs.denominator);
        let right = u128::from(rhs.numerator) * u128::from(self.denominator);
        let diff = left.abs_diff(right);
        let den = u128::from(self.denominator) * u128::from(rhs.denominator);
        reduce_u128_rational(diff, den, "计算有理数刻度绝对差值时溢出")
    }
}

impl Ord for RationalTick {
    fn cmp(&self, other: &Self) -> Ordering {
        let lhs = u128::from(self.numerator) * u128::from(other.denominator);
        let rhs = u128::from(other.numerator) * u128::from(self.denominator);
        lhs.cmp(&rhs)
    }
}

impl PartialOrd for RationalTick {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let rem = a % b;
        a = b;
        b = rem;
    }
    a
}

fn reduce_u128_rational(
    numerator: u128,
    denominator: u128,
    overflow_msg: &str,
) -> Result<RationalTick, PolyrhythmSpecError> {
    if denominator == 0 {
        return Err(PolyrhythmSpecError::DivisionByZero {
            context: "化简有理数刻度时分母为零".to_string(),
        });
    }
    if numerator == 0 {
        return Ok(RationalTick::from_integer(0));
    }
    let g = gcd_u128(numerator, denominator);
    let num =
        u64::try_from(numerator / g).map_err(|_| PolyrhythmSpecError::ArithmeticOverflow {
            context: overflow_msg.to_string(),
        })?;
    let den =
        u64::try_from(denominator / g).map_err(|_| PolyrhythmSpecError::ArithmeticOverflow {
            context: overflow_msg.to_string(),
        })?;
    Ok(RationalTick {
        numerator: num,
        denominator: den,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u16,
    pub denominator: u16,
}

impl TimeSignature {
    pub fn new(numerator: u16, denominator: u16) -> Result<Self, PolyrhythmSpecError> {
        let valid_den = matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if numerator == 0 || numerator > MAX_TIME_SIG_NUMERATOR || !valid_den {
            return Err(PolyrhythmSpecError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn measure_ticks(self, ppq: u32) -> Result<u64, PolyrhythmSpecError> {
        validate_ppq(ppq)?;
        let whole_note_ticks = u64::from(ppq).checked_mul(4).ok_or_else(|| {
            PolyrhythmSpecError::ArithmeticOverflow {
                context: "计算全音符刻度数时溢出".to_string(),
            }
        })?;
        let den = u64::from(self.denominator);
        if whole_note_ticks % den != 0 {
            return Err(PolyrhythmSpecError::InvalidPpq { ppq });
        }
        let beat_ticks = whole_note_ticks / den;
        beat_ticks
            .checked_mul(u64::from(self.numerator))
            .ok_or_else(|| PolyrhythmSpecError::ArithmeticOverflow {
                context: "计算单小节刻度数时溢出".to_string(),
            })
    }
}

pub fn validate_ppq(ppq: u32) -> Result<(), PolyrhythmSpecError> {
    if !(MIN_PPQ..=MAX_PPQ).contains(&ppq) {
        return Err(PolyrhythmSpecError::InvalidPpq { ppq });
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolyrhythmRatio {
    pub pulse_count: u32,
    pub reference_count: u32,
    pub label: String,
}

impl PolyrhythmRatio {
    pub fn new(
        pulse_count: u32,
        reference_count: u32,
        label: impl Into<String>,
    ) -> Result<Self, PolyrhythmSpecError> {
        if pulse_count == 0
            || reference_count == 0
            || pulse_count > MAX_RATIO_VALUE
            || reference_count > MAX_RATIO_VALUE
        {
            return Err(PolyrhythmSpecError::InvalidPolyrhythmRatio {
                pulse_count,
                reference_count,
            });
        }
        Ok(Self {
            pulse_count,
            reference_count,
            label: label.into(),
        })
    }

    pub fn reduced(&self) -> (u32, u32) {
        let g = gcd_u64(u64::from(self.pulse_count), u64::from(self.reference_count)) as u32;
        (self.pulse_count / g, self.reference_count / g)
    }

    pub fn is_coprime(&self) -> bool {
        gcd_u64(u64::from(self.pulse_count), u64::from(self.reference_count)) == 1
    }

    pub fn cycle_lcm(&self) -> Result<u64, PolyrhythmSpecError> {
        lcm_u64(u64::from(self.pulse_count), u64::from(self.reference_count))
    }

    pub fn step_interval_ticks(
        &self,
        measure_ticks: u64,
    ) -> Result<RationalTick, PolyrhythmSpecError> {
        let span = measure_ticks
            .checked_mul(u64::from(self.reference_count))
            .ok_or_else(|| PolyrhythmSpecError::ArithmeticOverflow {
                context: "计算复节奏参考跨度刻度时溢出".to_string(),
            })?;
        RationalTick::new(span, u64::from(self.pulse_count))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TupletSpec {
    pub actual_notes: u16,
    pub normal_notes: u16,
    pub base_unit_ticks: u64,
    pub nested_ratio: Option<(u16, u16)>,
}

impl TupletSpec {
    pub fn new(
        actual_notes: u16,
        normal_notes: u16,
        base_unit_ticks: u64,
        nested_ratio: Option<(u16, u16)>,
    ) -> Result<Self, PolyrhythmSpecError> {
        if actual_notes == 0
            || normal_notes == 0
            || actual_notes > MAX_TUPLET_VALUE
            || normal_notes > MAX_TUPLET_VALUE
        {
            return Err(PolyrhythmSpecError::InvalidTuplet {
                actual_notes,
                normal_notes,
                reason: format!("连音比例须在 1 至 {MAX_TUPLET_VALUE} 之间"),
            });
        }
        if base_unit_ticks == 0 {
            return Err(PolyrhythmSpecError::InvalidTuplet {
                actual_notes,
                normal_notes,
                reason: "基础音符刻度数不能为零".to_string(),
            });
        }
        if let Some((na, nb)) = nested_ratio {
            if na == 0 || nb == 0 || na > MAX_TUPLET_VALUE || nb > MAX_TUPLET_VALUE {
                return Err(PolyrhythmSpecError::InvalidTuplet {
                    actual_notes,
                    normal_notes,
                    reason: format!("嵌套连音比例 {na}:{nb} 超出合法范围"),
                });
            }
        }
        Ok(Self {
            actual_notes,
            normal_notes,
            base_unit_ticks,
            nested_ratio,
        })
    }

    pub fn effective_ratio(&self) -> Result<(u64, u64), PolyrhythmSpecError> {
        let mut actual = u64::from(self.actual_notes);
        let mut normal = u64::from(self.normal_notes);
        if let Some((na, nb)) = self.nested_ratio {
            actual = actual.checked_mul(u64::from(na)).ok_or_else(|| {
                PolyrhythmSpecError::ArithmeticOverflow {
                    context: "计算嵌套连音分子时溢出".to_string(),
                }
            })?;
            normal = normal.checked_mul(u64::from(nb)).ok_or_else(|| {
                PolyrhythmSpecError::ArithmeticOverflow {
                    context: "计算嵌套连音分母时溢出".to_string(),
                }
            })?;
        }
        Ok((actual, normal))
    }

    pub fn span_ticks(&self) -> Result<u64, PolyrhythmSpecError> {
        self.base_unit_ticks
            .checked_mul(u64::from(self.normal_notes))
            .ok_or_else(|| PolyrhythmSpecError::ArithmeticOverflow {
                context: "计算连音总跨度刻度时溢出".to_string(),
            })
    }

    pub fn exact_note_duration(&self) -> Result<RationalTick, PolyrhythmSpecError> {
        let (actual, normal) = self.effective_ratio()?;
        let numerator = self.base_unit_ticks.checked_mul(normal).ok_or_else(|| {
            PolyrhythmSpecError::ArithmeticOverflow {
                context: "计算连音单音精确时值时溢出".to_string(),
            }
        })?;
        RationalTick::new(numerator, actual)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TupletNoteSlot {
    pub index: u16,
    pub exact_start: RationalTick,
    pub quantized_start_tick: u64,
    pub exact_duration: RationalTick,
    pub quantized_duration_ticks: u64,
    pub abs_drift: RationalTick,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriftCheckReport {
    pub total_span_ticks: u64,
    pub quantized_total_ticks: u64,
    pub max_abs_drift: RationalTick,
    pub cumulative_end_drift_ticks: i64,
    pub is_lossless_span: bool,
    pub is_exact_integer_grid: bool,
    pub within_tolerance: bool,
    pub recommended_ppq_multiplier: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TupletSpanMapping {
    pub slots: Vec<TupletNoteSlot>,
    pub drift_report: DriftCheckReport,
}

pub fn map_tuplet_span(
    tuplet: &TupletSpec,
    max_allowed_drift: RationalTick,
) -> Result<TupletSpanMapping, PolyrhythmSpecError> {
    let total_span = tuplet.span_ticks()?;
    let note_count = tuplet.actual_notes;
    let exact_dur = RationalTick::new(total_span, u64::from(note_count))?;
    let mut slots = Vec::with_capacity(usize::from(note_count));
    let mut max_abs_drift = RationalTick::from_integer(0);
    let mut is_exact_grid = exact_dur.is_integer();
    let mut quantized_sum: u64 = 0;

    for i in 0..note_count {
        let exact_start = RationalTick::new(
            total_span.checked_mul(u64::from(i)).ok_or_else(|| {
                PolyrhythmSpecError::ArithmeticOverflow {
                    context: "计算连音起始时刻时溢出".to_string(),
                }
            })?,
            u64::from(note_count),
        )?;
        let exact_end = RationalTick::new(
            total_span.checked_mul(u64::from(i + 1)).ok_or_else(|| {
                PolyrhythmSpecError::ArithmeticOverflow {
                    context: "计算连音结束时刻时溢出".to_string(),
                }
            })?,
            u64::from(note_count),
        )?;
        let q_start = exact_start.rounded_tick();
        let q_end = if i + 1 == note_count {
            total_span
        } else {
            exact_end.rounded_tick()
        };
        let q_dur = q_end.saturating_sub(q_start);
        quantized_sum = quantized_sum.saturating_add(q_dur);

        let drift = exact_start.abs_diff(RationalTick::from_integer(q_start))?;
        if drift > max_abs_drift {
            max_abs_drift = drift;
        }
        if !exact_start.is_integer() {
            is_exact_grid = false;
        }

        slots.push(TupletNoteSlot {
            index: i,
            exact_start,
            quantized_start_tick: q_start,
            exact_duration: exact_dur,
            quantized_duration_ticks: q_dur,
            abs_drift: drift,
        });
    }

    let end_drift =
        saturating_u64_to_i64(quantized_sum).saturating_sub(saturating_u64_to_i64(total_span));
    let is_lossless_span = quantized_sum == total_span;
    let within_tolerance = max_abs_drift <= max_allowed_drift && is_lossless_span;
    let recommended_ppq_multiplier = exact_dur.denominator;

    Ok(TupletSpanMapping {
        slots,
        drift_report: DriftCheckReport {
            total_span_ticks: total_span,
            quantized_total_ticks: quantized_sum,
            max_abs_drift,
            cumulative_end_drift_ticks: end_drift,
            is_lossless_span,
            is_exact_integer_grid: is_exact_grid,
            within_tolerance,
            recommended_ppq_multiplier,
        },
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccentTier {
    Muted,
    Ghost,
    Normal,
    Accent,
    StrongAccent,
}

impl AccentTier {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::Muted => "M",
            Self::Ghost => "G",
            Self::Normal => "N",
            Self::Accent => "A",
            Self::StrongAccent => "S",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "M" => Some(Self::Muted),
            "G" => Some(Self::Ghost),
            "N" => Some(Self::Normal),
            "A" => Some(Self::Accent),
            "S" => Some(Self::StrongAccent),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccentStep {
    pub tier: AccentTier,
    pub weight_permille: u16,
    pub velocity_offset: i16,
    pub gate_ratio_permille: u16,
}

impl AccentStep {
    pub fn new(
        tier: AccentTier,
        weight_permille: u16,
        velocity_offset: i16,
        gate_ratio_permille: u16,
    ) -> Result<Self, PolyrhythmSpecError> {
        if weight_permille > MAX_PERMILLE {
            return Err(PolyrhythmSpecError::InvalidAccentTemplate {
                template_id: String::new(),
                reason: format!("重音权重千分比无效：{weight_permille}，上限为 {MAX_PERMILLE}"),
            });
        }
        if !(MIN_GATE_PERMILLE..=MAX_PERMILLE).contains(&gate_ratio_permille) {
            return Err(PolyrhythmSpecError::InvalidAccentTemplate {
                template_id: String::new(),
                reason: format!(
                    "门限时长千分比无效：{gate_ratio_permille}，须在 {MIN_GATE_PERMILLE} 至 {MAX_PERMILLE} 之间"
                ),
            });
        }
        Ok(Self {
            tier,
            weight_permille,
            velocity_offset,
            gate_ratio_permille,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicDecayMode {
    None,
    LinearPerCycle {
        decay_permille: u16,
        floor_permille: u16,
    },
    ExponentialPerCycle {
        retention_permille: u16,
        floor_permille: u16,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccentCycleTemplate {
    pub id: String,
    pub steps: Vec<AccentStep>,
    pub rotation: i32,
    pub ghost_velocity: u8,
    pub normal_velocity: u8,
    pub accent_velocity: u8,
    pub strong_accent_velocity: u8,
    pub decay: DynamicDecayMode,
}

impl AccentCycleTemplate {
    pub fn validate(&self) -> Result<(), PolyrhythmSpecError> {
        if self.id.trim().is_empty() {
            return Err(PolyrhythmSpecError::InvalidAccentTemplate {
                template_id: self.id.clone(),
                reason: "模板标识不能为空".to_string(),
            });
        }
        if self.steps.is_empty() || self.steps.len() > MAX_ACCENT_CYCLE_LEN {
            return Err(PolyrhythmSpecError::InvalidAccentTemplate {
                template_id: self.id.clone(),
                reason: format!(
                    "重音周期步数无效：当前 {}，须在 1 至 {MAX_ACCENT_CYCLE_LEN} 之间",
                    self.steps.len()
                ),
            });
        }
        let velocities = [
            self.ghost_velocity,
            self.normal_velocity,
            self.accent_velocity,
            self.strong_accent_velocity,
        ];
        for v in velocities {
            if v == 0 || v > MAX_MIDI_VELOCITY {
                return Err(PolyrhythmSpecError::InvalidAccentTemplate {
                    template_id: self.id.clone(),
                    reason: format!("力度分层值无效：{v}，须在 1 至 {MAX_MIDI_VELOCITY} 之间"),
                });
            }
        }
        if !(self.ghost_velocity <= self.normal_velocity
            && self.normal_velocity <= self.accent_velocity
            && self.accent_velocity <= self.strong_accent_velocity)
        {
            return Err(PolyrhythmSpecError::InvalidAccentTemplate {
                template_id: self.id.clone(),
                reason: "力度分层须满足 幽灵音 <= 常规音 <= 重音 <= 强重音".to_string(),
            });
        }
        for step in &self.steps {
            if step.weight_permille > MAX_PERMILLE {
                return Err(PolyrhythmSpecError::InvalidAccentTemplate {
                    template_id: self.id.clone(),
                    reason: format!("步进权重超出上限：{}", step.weight_permille),
                });
            }
            if !(MIN_GATE_PERMILLE..=MAX_PERMILLE).contains(&step.gate_ratio_permille) {
                return Err(PolyrhythmSpecError::InvalidAccentTemplate {
                    template_id: self.id.clone(),
                    reason: format!("步进门限比例超出合法范围：{}", step.gate_ratio_permille),
                });
            }
        }
        match self.decay {
            DynamicDecayMode::None => {}
            DynamicDecayMode::LinearPerCycle {
                decay_permille,
                floor_permille,
            } => {
                if decay_permille > MAX_PERMILLE || floor_permille > MAX_PERMILLE {
                    return Err(PolyrhythmSpecError::InvalidAccentTemplate {
                        template_id: self.id.clone(),
                        reason: "线性衰减参数超出千分比范围".to_string(),
                    });
                }
            }
            DynamicDecayMode::ExponentialPerCycle {
                retention_permille,
                floor_permille,
            } => {
                if retention_permille == 0
                    || retention_permille > MAX_PERMILLE
                    || floor_permille > MAX_PERMILLE
                {
                    return Err(PolyrhythmSpecError::InvalidAccentTemplate {
                        template_id: self.id.clone(),
                        reason: "指数衰减保留率须在 1 至 1000 之间且下限不超过 1000".to_string(),
                    });
                }
            }
        }
        Ok(())
    }

    pub fn effective_index(&self, raw_step: usize) -> usize {
        let len = self.steps.len();
        if len == 0 {
            return 0;
        }
        let len_i64 = saturating_usize_to_i64(len, 1);
        let shifted = (saturating_usize_to_i64(raw_step % len, 0) - i64::from(self.rotation))
            .rem_euclid(len_i64);
        saturating_i64_to_usize(shifted)
    }

    pub fn step_at(&self, raw_step: usize) -> Option<AccentStep> {
        if self.steps.is_empty() {
            return None;
        }
        let idx = self.effective_index(raw_step);
        self.steps.get(idx).copied()
    }

    pub fn decay_factor_permille(&self, cycle_index: u32) -> u16 {
        match self.decay {
            DynamicDecayMode::None => MAX_PERMILLE,
            DynamicDecayMode::LinearPerCycle {
                decay_permille,
                floor_permille,
            } => {
                let total_drop = u64::from(decay_permille).saturating_mul(u64::from(cycle_index));
                let remain = u64::from(MAX_PERMILLE).saturating_sub(total_drop);
                let clamped = remain.max(u64::from(floor_permille));
                saturating_u64_to_u16(clamped, floor_permille)
            }
            DynamicDecayMode::ExponentialPerCycle {
                retention_permille,
                floor_permille,
            } => {
                let mut current = u64::from(MAX_PERMILLE);
                for _ in 0..cycle_index {
                    current = (current * u64::from(retention_permille) + 500) / 1_000;
                    if current <= u64::from(floor_permille) {
                        return floor_permille;
                    }
                }
                saturating_u64_to_u16(current.max(u64::from(floor_permille)), floor_permille)
            }
        }
    }

    pub fn resolve_velocity(&self, raw_step: usize, cycle_index: u32) -> u8 {
        let Some(step) = self.step_at(raw_step) else {
            return 0;
        };
        if step.tier == AccentTier::Muted {
            return 0;
        }
        let base = match step.tier {
            AccentTier::Muted => 0,
            AccentTier::Ghost => self.ghost_velocity,
            AccentTier::Normal => self.normal_velocity,
            AccentTier::Accent => self.accent_velocity,
            AccentTier::StrongAccent => self.strong_accent_velocity,
        };
        let weighted = (u32::from(base) * u32::from(step.weight_permille) + 500) / 1_000;
        let shifted = saturating_u32_to_i32(weighted, i32::from(MAX_MIDI_VELOCITY))
            .saturating_add(i32::from(step.velocity_offset))
            .max(1);
        let decay = u32::from(self.decay_factor_permille(cycle_index));
        let decayed = (saturating_i32_to_u32(shifted, 1) * decay + 500) / 1_000;
        saturating_u32_to_u8(
            decayed.clamp(1, u32::from(MAX_MIDI_VELOCITY)),
            MAX_MIDI_VELOCITY,
        )
    }

    pub fn resolve_gate_ticks(&self, duration_ticks: u64, raw_step: usize) -> u64 {
        let Some(step) = self.step_at(raw_step) else {
            return duration_ticks;
        };
        if duration_ticks == 0 || step.tier == AccentTier::Muted {
            return 0;
        }
        let scaled =
            (u128::from(duration_ticks) * u128::from(step.gate_ratio_permille) + 500) / 1_000;
        saturating_u128_to_u64(scaled, duration_ticks)
            .max(1)
            .min(duration_ticks)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrooveLayerSpec {
    pub layer_id: String,
    pub midi_note: u8,
    pub midi_channel: u8,
    pub polyrhythm: PolyrhythmRatio,
    pub tuplet: Option<TupletSpec>,
    pub accent_cycle: AccentCycleTemplate,
    pub phase_offset_steps: u64,
    pub micro_shift_ticks: i64,
}

impl GrooveLayerSpec {
    pub fn validate(&self) -> Result<(), PolyrhythmSpecError> {
        if self.layer_id.trim().is_empty() {
            return Err(PolyrhythmSpecError::InvalidLayer {
                layer_id: self.layer_id.clone(),
                reason: "声部层标识不能为空".to_string(),
            });
        }
        if self.midi_note > MAX_MIDI_NOTE {
            return Err(PolyrhythmSpecError::InvalidLayer {
                layer_id: self.layer_id.clone(),
                reason: format!(
                    "音符号无效：{}，须在 0 至 {MAX_MIDI_NOTE} 之间",
                    self.midi_note
                ),
            });
        }
        if self.midi_channel > MAX_MIDI_CHANNEL {
            return Err(PolyrhythmSpecError::InvalidLayer {
                layer_id: self.layer_id.clone(),
                reason: format!(
                    "通道号无效：{}，须在 0 至 {MAX_MIDI_CHANNEL} 之间",
                    self.midi_channel
                ),
            });
        }
        let _ = PolyrhythmRatio::new(
            self.polyrhythm.pulse_count,
            self.polyrhythm.reference_count,
            self.polyrhythm.label.clone(),
        )?;
        if let Some(tuplet) = &self.tuplet {
            let _ = TupletSpec::new(
                tuplet.actual_notes,
                tuplet.normal_notes,
                tuplet.base_unit_ticks,
                tuplet.nested_ratio,
            )?;
        }
        self.accent_cycle.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolyrhythmAccentSpec {
    pub spec_id: String,
    pub ppq: u32,
    pub time_signature: TimeSignature,
    pub max_allowed_drift: RationalTick,
    pub layers: Vec<GrooveLayerSpec>,
}

impl PolyrhythmAccentSpec {
    pub fn validate(&self) -> Result<(), PolyrhythmSpecError> {
        validate_ppq(self.ppq)?;
        let _ = TimeSignature::new(
            self.time_signature.numerator,
            self.time_signature.denominator,
        )?;
        let _ = self.time_signature.measure_ticks(self.ppq)?;
        if self.layers.is_empty() {
            return Err(PolyrhythmSpecError::EmptyLayerSet);
        }
        if self.layers.len() > MAX_LAYERS {
            return Err(PolyrhythmSpecError::TooManyLayers {
                count: self.layers.len(),
                max: MAX_LAYERS,
            });
        }
        let mut seen = BTreeSet::new();
        for layer in &self.layers {
            if !seen.insert(layer.layer_id.clone()) {
                return Err(PolyrhythmSpecError::DuplicateLayerId {
                    layer_id: layer.layer_id.clone(),
                });
            }
            layer.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolyrhythmAlignment {
    pub measure_ticks: u64,
    pub lcm_pulse_subdivisions: u64,
    pub alignment_cycle_measures: u64,
    pub alignment_total_ticks: u64,
    pub layer_step_intervals: BTreeMap<String, RationalTick>,
    pub layer_realign_measures: BTreeMap<String, u64>,
}

pub fn compute_polyrhythm_alignment(
    spec: &PolyrhythmAccentSpec,
) -> Result<PolyrhythmAlignment, PolyrhythmSpecError> {
    spec.validate()?;
    let measure_ticks = spec.time_signature.measure_ticks(spec.ppq)?;
    let mut lcm_pulses: u64 = 1;
    let mut overall_measures: u64 = 1;
    let mut layer_step_intervals = BTreeMap::new();
    let mut layer_realign_measures = BTreeMap::new();

    for layer in &spec.layers {
        let interval = layer.polyrhythm.step_interval_ticks(measure_ticks)?;
        layer_step_intervals.insert(layer.layer_id.clone(), interval);

        let pulse = u64::from(layer.polyrhythm.pulse_count);
        let reference = u64::from(layer.polyrhythm.reference_count);
        lcm_pulses = lcm_u64(lcm_pulses, pulse)?;

        let accent_len = saturating_usize_to_u64(layer.accent_cycle.steps.len(), 1);
        let g = gcd_u64(pulse, accent_len);
        let accent_repeat_blocks = accent_len / g;
        let layer_measures = reference.checked_mul(accent_repeat_blocks).ok_or_else(|| {
            PolyrhythmSpecError::ArithmeticOverflow {
                context: "计算声部层跨小节对齐周期时溢出".to_string(),
            }
        })?;
        layer_realign_measures.insert(layer.layer_id.clone(), layer_measures);
        overall_measures = lcm_u64(overall_measures, layer_measures)?;
    }

    let alignment_total_ticks = measure_ticks.checked_mul(overall_measures).ok_or_else(|| {
        PolyrhythmSpecError::ArithmeticOverflow {
            context: "计算总对齐刻度数时溢出".to_string(),
        }
    })?;

    Ok(PolyrhythmAlignment {
        measure_ticks,
        lcm_pulse_subdivisions: lcm_pulses,
        alignment_cycle_measures: overall_measures,
        alignment_total_ticks,
        layer_step_intervals,
        layer_realign_measures,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhaseState {
    pub layer_id: String,
    pub next_measure_index: u32,
    pub global_step_cursor: u64,
    pub accent_step_cursor: usize,
    pub accent_cycle_count: u32,
    pub is_aligned_on_downbeat: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrooveStepEvent {
    pub layer_id: String,
    pub measure_index: u32,
    pub step_in_measure: u32,
    pub global_step_index: u64,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub gate_ticks: u64,
    pub exact_start: RationalTick,
    pub midi_note: u8,
    pub midi_channel: u8,
    pub velocity: u8,
    pub accent_tier: AccentTier,
    pub accent_cycle_index: u32,
    pub accent_step_index: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictKind {
    SameNoteOverlap,
    SameTickSameChannelNoteCollision,
    MicroShiftOutOfBounds,
    DriftExceedsTolerance,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventConflict {
    pub kind: ConflictKind,
    pub tick: u64,
    pub primary_layer_id: String,
    pub secondary_layer_id: String,
    pub midi_note: u8,
    pub midi_channel: u8,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpansionResult {
    pub events: Vec<GrooveStepEvent>,
    pub conflicts: Vec<EventConflict>,
    pub ending_phases: BTreeMap<String, PhaseState>,
    pub alignment: PolyrhythmAlignment,
    pub drift_reports: BTreeMap<String, DriftCheckReport>,
}

pub fn expand_groove_range(
    spec: &PolyrhythmAccentSpec,
    start_measure: u32,
    measure_count: u32,
    initial_phases: Option<&BTreeMap<String, PhaseState>>,
) -> Result<ExpansionResult, PolyrhythmSpecError> {
    if measure_count == 0 {
        return Err(PolyrhythmSpecError::InvalidMeasureRange { measure_count });
    }
    let alignment = compute_polyrhythm_alignment(spec)?;
    let measure_ticks = alignment.measure_ticks;
    let range_start_tick = u64::from(start_measure)
        .checked_mul(measure_ticks)
        .ok_or_else(|| PolyrhythmSpecError::ArithmeticOverflow {
            context: "计算展开区间起始刻度时溢出".to_string(),
        })?;
    let end_measure = start_measure.checked_add(measure_count).ok_or_else(|| {
        PolyrhythmSpecError::ArithmeticOverflow {
            context: "计算展开区间结束小节号时溢出".to_string(),
        }
    })?;
    let range_end_tick = u64::from(end_measure)
        .checked_mul(measure_ticks)
        .ok_or_else(|| PolyrhythmSpecError::ArithmeticOverflow {
            context: "计算展开区间结束刻度时溢出".to_string(),
        })?;

    let mut events = Vec::new();
    let mut conflicts = Vec::new();
    let mut ending_phases = BTreeMap::new();
    let mut drift_reports = BTreeMap::new();

    for layer in &spec.layers {
        let interval = layer.polyrhythm.step_interval_ticks(measure_ticks)?;
        if let Some(tuplet) = &layer.tuplet {
            let mapped = map_tuplet_span(tuplet, spec.max_allowed_drift)?;
            if !mapped.drift_report.within_tolerance {
                conflicts.push(EventConflict {
                    kind: ConflictKind::DriftExceedsTolerance,
                    tick: range_start_tick,
                    primary_layer_id: layer.layer_id.clone(),
                    secondary_layer_id: layer.layer_id.clone(),
                    midi_note: layer.midi_note,
                    midi_channel: layer.midi_channel,
                    message: format!(
                        "声部层「{}」的连音量化漂移超出容差上限，建议刻度倍数为 {}",
                        layer.layer_id, mapped.drift_report.recommended_ppq_multiplier
                    ),
                });
            }
            drift_reports.insert(layer.layer_id.clone(), mapped.drift_report);
        }

        let accent_len = layer.accent_cycle.steps.len();
        let mut step_cursor =
            if let Some(prev) = initial_phases.and_then(|map| map.get(&layer.layer_id)) {
                prev.global_step_cursor
            } else {
                let start_rat = RationalTick::from_integer(range_start_tick);
                let steps_before = start_rat.checked_div(interval)?;
                if steps_before.is_integer() {
                    steps_before.floor_tick()
                } else {
                    steps_before.floor_tick().saturating_add(1)
                }
            };

        let mut step_in_measure_counters: BTreeMap<u32, u32> = BTreeMap::new();

        loop {
            let exact_start = interval.checked_mul(RationalTick::from_integer(step_cursor))?;
            if exact_start >= RationalTick::from_integer(range_end_tick) {
                break;
            }
            let exact_end = interval.checked_mul(RationalTick::from_integer(step_cursor + 1))?;
            let base_q_start = exact_start.rounded_tick();
            let base_q_end = exact_end.rounded_tick();
            let duration_ticks = base_q_end.saturating_sub(base_q_start).max(1);

            let shifted_i64 =
                saturating_u64_to_i64(base_q_start).saturating_add(layer.micro_shift_ticks);
            let start_tick = if shifted_i64 < 0 {
                conflicts.push(EventConflict {
                    kind: ConflictKind::MicroShiftOutOfBounds,
                    tick: 0,
                    primary_layer_id: layer.layer_id.clone(),
                    secondary_layer_id: layer.layer_id.clone(),
                    midi_note: layer.midi_note,
                    midi_channel: layer.midi_channel,
                    message: format!(
                        "声部层「{}」在第 {} 步的微偏移导致起始刻度为负，已钳制至 0",
                        layer.layer_id, step_cursor
                    ),
                });
                0
            } else {
                saturating_i64_to_u64(shifted_i64)
            };

            let phase_step = step_cursor.saturating_add(layer.phase_offset_steps);
            let accent_len_u64 = saturating_usize_to_u64(accent_len, 1);
            let raw_accent_idx = saturating_u64_to_usize(phase_step % accent_len_u64);
            let accent_cycle_index = saturating_u64_to_u32(phase_step / accent_len_u64);
            let eff_accent_idx = layer.accent_cycle.effective_index(raw_accent_idx);
            let accent_tier = match layer.accent_cycle.step_at(raw_accent_idx) {
                Some(s) => s.tier,
                None => AccentTier::Normal,
            };
            let velocity = layer
                .accent_cycle
                .resolve_velocity(raw_accent_idx, accent_cycle_index);
            let gate_ticks = layer
                .accent_cycle
                .resolve_gate_ticks(duration_ticks, raw_accent_idx);

            let measure_idx = saturating_u64_to_u32(base_q_start / measure_ticks);
            let counter = step_in_measure_counters.entry(measure_idx).or_insert(0);
            let step_in_measure = *counter;
            *counter = counter.saturating_add(1);

            if velocity > 0 && accent_tier != AccentTier::Muted {
                events.push(GrooveStepEvent {
                    layer_id: layer.layer_id.clone(),
                    measure_index: measure_idx,
                    step_in_measure,
                    global_step_index: step_cursor,
                    start_tick,
                    duration_ticks,
                    gate_ticks,
                    exact_start,
                    midi_note: layer.midi_note,
                    midi_channel: layer.midi_channel,
                    velocity,
                    accent_tier,
                    accent_cycle_index,
                    accent_step_index: eff_accent_idx,
                });
            }

            step_cursor = step_cursor.saturating_add(1);
        }

        let end_phase_step = step_cursor.saturating_add(layer.phase_offset_steps);
        let accent_len_u64 = saturating_usize_to_u64(accent_len, 1);
        let next_accent_cursor = saturating_u64_to_usize(end_phase_step % accent_len_u64);
        let next_accent_cycle = saturating_u64_to_u32(end_phase_step / accent_len_u64);
        let next_exact = interval.checked_mul(RationalTick::from_integer(step_cursor))?;
        let is_aligned_on_downbeat =
            next_exact == RationalTick::from_integer(range_end_tick) && next_accent_cursor == 0;

        ending_phases.insert(
            layer.layer_id.clone(),
            PhaseState {
                layer_id: layer.layer_id.clone(),
                next_measure_index: end_measure,
                global_step_cursor: step_cursor,
                accent_step_cursor: next_accent_cursor,
                accent_cycle_count: next_accent_cycle,
                is_aligned_on_downbeat,
            },
        );
    }

    events.sort_by(|a, b| {
        a.start_tick
            .cmp(&b.start_tick)
            .then_with(|| a.layer_id.cmp(&b.layer_id))
            .then_with(|| a.midi_note.cmp(&b.midi_note))
            .then_with(|| a.global_step_index.cmp(&b.global_step_index))
    });

    detect_event_conflicts(&events, &mut conflicts);

    Ok(ExpansionResult {
        events,
        conflicts,
        ending_phases,
        alignment,
        drift_reports,
    })
}

fn detect_event_conflicts(events: &[GrooveStepEvent], conflicts: &mut Vec<EventConflict>) {
    let mut active_by_channel_note: BTreeMap<(u8, u8), (u64, u64, String)> = BTreeMap::new();

    for ev in events {
        let key = (ev.midi_channel, ev.midi_note);
        let ev_end = ev.start_tick.saturating_add(ev.gate_ticks);
        if let Some((prev_start, prev_end, prev_layer)) = active_by_channel_note.get(&key) {
            if ev.start_tick == *prev_start {
                conflicts.push(EventConflict {
                    kind: ConflictKind::SameTickSameChannelNoteCollision,
                    tick: ev.start_tick,
                    primary_layer_id: prev_layer.clone(),
                    secondary_layer_id: ev.layer_id.clone(),
                    midi_note: ev.midi_note,
                    midi_channel: ev.midi_channel,
                    message: format!(
                        "在刻度 {} 发生同通道同音符碰撞：声部层「{}」与「{}」均触发通道 {} 音符 {}",
                        ev.start_tick, prev_layer, ev.layer_id, ev.midi_channel, ev.midi_note
                    ),
                });
            } else if ev.start_tick < *prev_end {
                conflicts.push(EventConflict {
                    kind: ConflictKind::SameNoteOverlap,
                    tick: ev.start_tick,
                    primary_layer_id: prev_layer.clone(),
                    secondary_layer_id: ev.layer_id.clone(),
                    midi_note: ev.midi_note,
                    midi_channel: ev.midi_channel,
                    message: format!(
                        "在刻度 {} 发生同音符重叠：声部层「{}」的前序门限延续至 {}，与「{}」重叠",
                        ev.start_tick, prev_layer, prev_end, ev.layer_id
                    ),
                });
            }
        }
        let should_update = match active_by_channel_note.get(&key) {
            Some((_, prev_end, _)) => ev_end >= *prev_end,
            None => true,
        };
        if should_update {
            active_by_channel_note.insert(key, (ev.start_tick, ev_end, ev.layer_id.clone()));
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValidationSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationFinding {
    pub code: String,
    pub severity: ValidationSeverity,
    pub layer_id: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationReport {
    pub is_valid: bool,
    pub findings: Vec<ValidationFinding>,
    pub lcm_alignment_measures: u64,
    pub recommended_ppq: u32,
    pub deterministic_fingerprint: u64,
}

pub fn build_validation_report(
    spec: &PolyrhythmAccentSpec,
) -> Result<ValidationReport, PolyrhythmSpecError> {
    let alignment = compute_polyrhythm_alignment(spec)?;
    let mut findings = Vec::new();
    let mut ppq_mult: u64 = 1;
    let mut has_error = false;

    for layer in &spec.layers {
        let interval = layer
            .polyrhythm
            .step_interval_ticks(alignment.measure_ticks)?;
        if !interval.is_integer() {
            ppq_mult = lcm_u64(ppq_mult, interval.denominator)?;
            findings.push(ValidationFinding {
                code: "POLYRHYTHM_FRACTIONAL_GRID".to_string(),
                severity: ValidationSeverity::Warning,
                layer_id: Some(layer.layer_id.clone()),
                message: format!(
                    "声部层「{}」的复节奏步进间隔为 {}/{} 刻度，存在非整数网格舍入",
                    layer.layer_id, interval.numerator, interval.denominator
                ),
            });
        }
        if let Some(tuplet) = &layer.tuplet {
            let mapped = map_tuplet_span(tuplet, spec.max_allowed_drift)?;
            ppq_mult = lcm_u64(ppq_mult, mapped.drift_report.recommended_ppq_multiplier)?;
            if !mapped.drift_report.within_tolerance {
                has_error = true;
                findings.push(ValidationFinding {
                    code: "TUPLET_DRIFT_EXCEEDED".to_string(),
                    severity: ValidationSeverity::Error,
                    layer_id: Some(layer.layer_id.clone()),
                    message: format!(
                        "声部层「{}」连音最大漂移 {}/{} 超过容差 {}/{}",
                        layer.layer_id,
                        mapped.drift_report.max_abs_drift.numerator,
                        mapped.drift_report.max_abs_drift.denominator,
                        spec.max_allowed_drift.numerator,
                        spec.max_allowed_drift.denominator
                    ),
                });
            }
        }
    }

    findings.push(ValidationFinding {
        code: "ALIGNMENT_SUMMARY".to_string(),
        severity: ValidationSeverity::Info,
        layer_id: None,
        message: format!(
            "全部声部层将在 {} 个小节（共 {} 刻度）后重新在强拍对齐",
            alignment.alignment_cycle_measures, alignment.alignment_total_ticks
        ),
    });

    let candidate_ppq = u64::from(spec.ppq).saturating_mul(ppq_mult);
    let recommended_ppq = match u32::try_from(candidate_ppq.min(u64::from(MAX_PPQ))) {
        Ok(v) => v,
        Err(_) => MAX_PPQ,
    };
    let encoded = encode_spec_text(spec);
    let deterministic_fingerprint = fnv1a_64(encoded.as_bytes());

    Ok(ValidationReport {
        is_valid: !has_error,
        findings,
        lcm_alignment_measures: alignment.alignment_cycle_measures,
        recommended_ppq,
        deterministic_fingerprint,
    })
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for b in bytes {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

pub fn encode_spec_text(spec: &PolyrhythmAccentSpec) -> String {
    let mut lines = Vec::new();
    lines.push(format!(
        "SPEC|{}|{}|{}/{}|{}/{}",
        spec.spec_id,
        spec.ppq,
        spec.time_signature.numerator,
        spec.time_signature.denominator,
        spec.max_allowed_drift.numerator,
        spec.max_allowed_drift.denominator
    ));
    for layer in &spec.layers {
        let tuplet_field = match layer.tuplet {
            None => "NONE".to_string(),
            Some(t) => match t.nested_ratio {
                None => format!(
                    "{}:{}:{}:NONE",
                    t.actual_notes, t.normal_notes, t.base_unit_ticks
                ),
                Some((na, nb)) => format!(
                    "{}:{}:{}:{}:{}",
                    t.actual_notes, t.normal_notes, t.base_unit_ticks, na, nb
                ),
            },
        };
        let decay_field = match layer.accent_cycle.decay {
            DynamicDecayMode::None => "NONE".to_string(),
            DynamicDecayMode::LinearPerCycle {
                decay_permille,
                floor_permille,
            } => format!("LIN:{decay_permille}:{floor_permille}"),
            DynamicDecayMode::ExponentialPerCycle {
                retention_permille,
                floor_permille,
            } => format!("EXP:{retention_permille}:{floor_permille}"),
        };
        let step_tokens: Vec<String> = layer
            .accent_cycle
            .steps
            .iter()
            .map(|s| {
                format!(
                    "{}:{}:{}:{}",
                    s.tier.as_code(),
                    s.weight_permille,
                    s.velocity_offset,
                    s.gate_ratio_permille
                )
            })
            .collect();
        lines.push(format!(
            "LAYER|{}|{}|{}|{}:{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            layer.layer_id,
            layer.midi_note,
            layer.midi_channel,
            layer.polyrhythm.pulse_count,
            layer.polyrhythm.reference_count,
            layer.polyrhythm.label,
            tuplet_field,
            layer.accent_cycle.id,
            layer.accent_cycle.rotation,
            layer.accent_cycle.ghost_velocity,
            layer.accent_cycle.normal_velocity,
            layer.accent_cycle.accent_velocity,
            layer.accent_cycle.strong_accent_velocity,
            decay_field,
            layer.phase_offset_steps,
            layer.micro_shift_ticks,
            step_tokens.join(",")
        ));
    }
    lines.join("\n")
}

pub fn decode_spec_text(input: &str) -> Result<PolyrhythmAccentSpec, PolyrhythmSpecError> {
    let mut header: Option<(String, u32, TimeSignature, RationalTick)> = None;
    let mut layers = Vec::new();

    for (idx, raw_line) in input.lines().enumerate() {
        let line_no = idx + 1;
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split('|').collect();
        let tag = match parts.first() {
            Some(v) => *v,
            None => "",
        };
        match tag {
            "SPEC" => {
                if parts.len() != 5 {
                    return Err(PolyrhythmSpecError::SerializationFormat {
                        line: line_no,
                        reason: "主规范头字段数量不等于 5".to_string(),
                    });
                }
                let spec_id = parts[1].to_string();
                let ppq = parse_u32(parts[2], line_no, "每四分音符刻度数")?;
                let (ts_num, ts_den) = parse_pair_u16(parts[3], '/', line_no, "拍号")?;
                let time_signature = TimeSignature::new(ts_num, ts_den)?;
                let (dr_num, dr_den) = parse_pair_u64(parts[4], '/', line_no, "最大允许漂移")?;
                let max_allowed_drift = RationalTick::new(dr_num, dr_den)?;
                header = Some((spec_id, ppq, time_signature, max_allowed_drift));
            }
            "LAYER" => {
                if parts.len() != 17 {
                    return Err(PolyrhythmSpecError::SerializationFormat {
                        line: line_no,
                        reason: "声部层记录字段数量不等于 17".to_string(),
                    });
                }
                let layer_id = parts[1].to_string();
                let midi_note = parse_u8(parts[2], line_no, "音符号")?;
                let midi_channel = parse_u8(parts[3], line_no, "通道号")?;
                let (pulse, reference) = parse_pair_u32(parts[4], ':', line_no, "复节奏比例")?;
                let polyrhythm = PolyrhythmRatio::new(pulse, reference, parts[5])?;
                let tuplet = parse_tuplet_field(parts[6], line_no)?;
                let accent_id = parts[7].to_string();
                let rotation = parse_i32(parts[8], line_no, "重音旋转量")?;
                let ghost_velocity = parse_u8(parts[9], line_no, "幽灵音力度")?;
                let normal_velocity = parse_u8(parts[10], line_no, "常规音力度")?;
                let accent_velocity = parse_u8(parts[11], line_no, "重音力度")?;
                let strong_accent_velocity = parse_u8(parts[12], line_no, "强重音力度")?;
                let decay = parse_decay_field(parts[13], line_no)?;
                let phase_offset_steps = parse_u64(parts[14], line_no, "相位偏移步数")?;
                let micro_shift_ticks = parse_i64(parts[15], line_no, "微偏移刻度")?;
                let steps = parse_accent_steps(parts[16], line_no)?;
                let accent_cycle = AccentCycleTemplate {
                    id: accent_id,
                    steps,
                    rotation,
                    ghost_velocity,
                    normal_velocity,
                    accent_velocity,
                    strong_accent_velocity,
                    decay,
                };
                layers.push(GrooveLayerSpec {
                    layer_id,
                    midi_note,
                    midi_channel,
                    polyrhythm,
                    tuplet,
                    accent_cycle,
                    phase_offset_steps,
                    micro_shift_ticks,
                });
            }
            _ => {
                return Err(PolyrhythmSpecError::SerializationFormat {
                    line: line_no,
                    reason: format!("未知记录类型标记：{tag}"),
                });
            }
        }
    }

    let Some((spec_id, ppq, time_signature, max_allowed_drift)) = header else {
        return Err(PolyrhythmSpecError::SerializationFormat {
            line: 1,
            reason: "缺少主规范头记录".to_string(),
        });
    };

    let spec = PolyrhythmAccentSpec {
        spec_id,
        ppq,
        time_signature,
        max_allowed_drift,
        layers,
    };
    spec.validate()?;
    Ok(spec)
}

fn parse_u8(raw: &str, line: usize, field: &str) -> Result<u8, PolyrhythmSpecError> {
    raw.parse::<u8>()
        .map_err(|_| PolyrhythmSpecError::SerializationFormat {
            line,
            reason: format!("{field}数值格式无效：{raw}"),
        })
}

fn parse_u16(raw: &str, line: usize, field: &str) -> Result<u16, PolyrhythmSpecError> {
    raw.parse::<u16>()
        .map_err(|_| PolyrhythmSpecError::SerializationFormat {
            line,
            reason: format!("{field}数值格式无效：{raw}"),
        })
}

fn parse_i16(raw: &str, line: usize, field: &str) -> Result<i16, PolyrhythmSpecError> {
    raw.parse::<i16>()
        .map_err(|_| PolyrhythmSpecError::SerializationFormat {
            line,
            reason: format!("{field}数值格式无效：{raw}"),
        })
}

fn parse_u32(raw: &str, line: usize, field: &str) -> Result<u32, PolyrhythmSpecError> {
    raw.parse::<u32>()
        .map_err(|_| PolyrhythmSpecError::SerializationFormat {
            line,
            reason: format!("{field}数值格式无效：{raw}"),
        })
}

fn parse_i32(raw: &str, line: usize, field: &str) -> Result<i32, PolyrhythmSpecError> {
    raw.parse::<i32>()
        .map_err(|_| PolyrhythmSpecError::SerializationFormat {
            line,
            reason: format!("{field}数值格式无效：{raw}"),
        })
}

fn parse_u64(raw: &str, line: usize, field: &str) -> Result<u64, PolyrhythmSpecError> {
    raw.parse::<u64>()
        .map_err(|_| PolyrhythmSpecError::SerializationFormat {
            line,
            reason: format!("{field}数值格式无效：{raw}"),
        })
}

fn parse_i64(raw: &str, line: usize, field: &str) -> Result<i64, PolyrhythmSpecError> {
    raw.parse::<i64>()
        .map_err(|_| PolyrhythmSpecError::SerializationFormat {
            line,
            reason: format!("{field}数值格式无效：{raw}"),
        })
}

fn parse_pair_u16(
    raw: &str,
    sep: char,
    line: usize,
    field: &str,
) -> Result<(u16, u16), PolyrhythmSpecError> {
    let Some((a, b)) = raw.split_once(sep) else {
        return Err(PolyrhythmSpecError::SerializationFormat {
            line,
            reason: format!("{field}缺少分隔符：{raw}"),
        });
    };
    Ok((parse_u16(a, line, field)?, parse_u16(b, line, field)?))
}

fn parse_pair_u32(
    raw: &str,
    sep: char,
    line: usize,
    field: &str,
) -> Result<(u32, u32), PolyrhythmSpecError> {
    let Some((a, b)) = raw.split_once(sep) else {
        return Err(PolyrhythmSpecError::SerializationFormat {
            line,
            reason: format!("{field}缺少分隔符：{raw}"),
        });
    };
    Ok((parse_u32(a, line, field)?, parse_u32(b, line, field)?))
}

fn parse_pair_u64(
    raw: &str,
    sep: char,
    line: usize,
    field: &str,
) -> Result<(u64, u64), PolyrhythmSpecError> {
    let Some((a, b)) = raw.split_once(sep) else {
        return Err(PolyrhythmSpecError::SerializationFormat {
            line,
            reason: format!("{field}缺少分隔符：{raw}"),
        });
    };
    Ok((parse_u64(a, line, field)?, parse_u64(b, line, field)?))
}

fn parse_tuplet_field(raw: &str, line: usize) -> Result<Option<TupletSpec>, PolyrhythmSpecError> {
    if raw == "NONE" {
        return Ok(None);
    }
    let cols: Vec<&str> = raw.split(':').collect();
    if cols.len() == 4 && cols[3] == "NONE" {
        let actual = parse_u16(cols[0], line, "连音实际音符数")?;
        let normal = parse_u16(cols[1], line, "连音常规音符数")?;
        let base_ticks = parse_u64(cols[2], line, "连音基础刻度数")?;
        return Ok(Some(TupletSpec::new(actual, normal, base_ticks, None)?));
    }
    if cols.len() == 5 {
        let actual = parse_u16(cols[0], line, "连音实际音符数")?;
        let normal = parse_u16(cols[1], line, "连音常规音符数")?;
        let base_ticks = parse_u64(cols[2], line, "连音基础刻度数")?;
        let na = parse_u16(cols[3], line, "嵌套连音分子")?;
        let nb = parse_u16(cols[4], line, "嵌套连音分母")?;
        return Ok(Some(TupletSpec::new(
            actual,
            normal,
            base_ticks,
            Some((na, nb)),
        )?));
    }
    Err(PolyrhythmSpecError::SerializationFormat {
        line,
        reason: format!("连音字段格式无效：{raw}"),
    })
}

fn parse_decay_field(raw: &str, line: usize) -> Result<DynamicDecayMode, PolyrhythmSpecError> {
    if raw == "NONE" {
        return Ok(DynamicDecayMode::None);
    }
    let cols: Vec<&str> = raw.split(':').collect();
    if cols.len() != 3 {
        return Err(PolyrhythmSpecError::SerializationFormat {
            line,
            reason: format!("衰减模式字段格式无效：{raw}"),
        });
    }
    let first = parse_u16(cols[1], line, "衰减参数")?;
    let second = parse_u16(cols[2], line, "衰减下限")?;
    match cols[0] {
        "LIN" => Ok(DynamicDecayMode::LinearPerCycle {
            decay_permille: first,
            floor_permille: second,
        }),
        "EXP" => Ok(DynamicDecayMode::ExponentialPerCycle {
            retention_permille: first,
            floor_permille: second,
        }),
        _ => Err(PolyrhythmSpecError::SerializationFormat {
            line,
            reason: format!("未知衰减模式类型：{}", cols[0]),
        }),
    }
}

fn parse_accent_steps(raw: &str, line: usize) -> Result<Vec<AccentStep>, PolyrhythmSpecError> {
    if raw.is_empty() {
        return Err(PolyrhythmSpecError::SerializationFormat {
            line,
            reason: "重音步进列表不能为空".to_string(),
        });
    }
    let mut steps = Vec::new();
    for token in raw.split(',') {
        let cols: Vec<&str> = token.split(':').collect();
        if cols.len() != 4 {
            return Err(PolyrhythmSpecError::SerializationFormat {
                line,
                reason: format!("重音步进格式无效：{token}"),
            });
        }
        let Some(tier) = AccentTier::from_code(cols[0]) else {
            return Err(PolyrhythmSpecError::SerializationFormat {
                line,
                reason: format!("未知重音层级编码：{}", cols[0]),
            });
        };
        let weight = parse_u16(cols[1], line, "重音权重")?;
        let offset = parse_i16(cols[2], line, "力度偏移")?;
        let gate = parse_u16(cols[3], line, "门限比例")?;
        steps.push(AccentStep::new(tier, weight, offset, gate)?);
    }
    Ok(steps)
}
