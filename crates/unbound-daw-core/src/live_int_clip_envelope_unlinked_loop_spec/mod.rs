use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EnvelopeId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ParameterId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnvelopeLinkMode {
    Linked,
    Unlinked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WrapMode {
    LoopWrap,
    OneShotHold,
    PingPong,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnvelopeCurve {
    Step,
    Linear,
    SmoothStep,
    Exponential { tension_per_mille: i32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RationalBeat {
    numerator: i128,
    denominator: i128,
}

#[derive(Clone, Debug, PartialEq)]
pub enum EnvelopeLoopError {
    ZeroDenominator,
    NegativeBeatValue { label: String },
    NonPositiveLoopLength { label: String },
    ArithmeticOverflow,
    InvalidTension { tension_per_mille: i32 },
    NonFiniteEnvelopeValue { value: f64 },
    EnvelopeValueOutOfRange { value: f64 },
    EmptyEnvelopePoints { envelope_id: u64 },
    DuplicatePointOffset { envelope_id: u64 },
    UnsortedPointOffset { envelope_id: u64 },
    PointOutOfLoopBounds { envelope_id: u64 },
    LinkedLoopMismatch { envelope_id: u64 },
    DuplicateEnvelopeId { envelope_id: u64 },
    DuplicateParameterBinding { parameter_id: u64 },
    EnvelopeNotFound { envelope_id: u64 },
    CannotUpdateLinkedLoop { envelope_id: u64 },
    InvariantViolation { detail: String },
}

impl fmt::Display for EnvelopeLoopError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroDenominator => write!(f, "有理拍值的分母不能为零"),
            Self::NegativeBeatValue { label } => write!(f, "拍值字段“{}”不能为负数", label),
            Self::NonPositiveLoopLength { label } => write!(f, "循环长度“{}”必须大于零", label),
            Self::ArithmeticOverflow => write!(f, "拍值或复节奏周期计算发生整数溢出"),
            Self::InvalidTension { tension_per_mille } => {
                write!(
                    f,
                    "指数曲线张力值 {} 超出允许范围 [-1000, 1000]",
                    tension_per_mille
                )
            }
            Self::NonFiniteEnvelopeValue { value } => {
                write!(f, "包络断点数值 {} 不是有限浮点数", value)
            }
            Self::EnvelopeValueOutOfRange { value } => {
                write!(f, "包络断点数值 {} 超出归一化范围 [0.0, 1.0]", value)
            }
            Self::EmptyEnvelopePoints { envelope_id } => {
                write!(f, "包络 {} 至少需要一个断点", envelope_id)
            }
            Self::DuplicatePointOffset { envelope_id } => {
                write!(f, "包络 {} 存在重复的断点时间偏移", envelope_id)
            }
            Self::UnsortedPointOffset { envelope_id } => {
                write!(f, "包络 {} 的断点必须按时间偏移严格递增", envelope_id)
            }
            Self::PointOutOfLoopBounds { envelope_id } => {
                write!(f, "包络 {} 存在超出循环长度范围的断点", envelope_id)
            }
            Self::LinkedLoopMismatch { envelope_id } => {
                write!(
                    f,
                    "联动包络 {} 的循环起点与长度必须与片段循环一致",
                    envelope_id
                )
            }
            Self::DuplicateEnvelopeId { envelope_id } => {
                write!(f, "包络编号 {} 已存在", envelope_id)
            }
            Self::DuplicateParameterBinding { parameter_id } => {
                write!(f, "参数 {} 已被其他包络绑定", parameter_id)
            }
            Self::EnvelopeNotFound { envelope_id } => {
                write!(f, "未找到包络编号 {}", envelope_id)
            }
            Self::CannotUpdateLinkedLoop { envelope_id } => {
                write!(f, "联动包络 {} 不允许独立修改循环参数", envelope_id)
            }
            Self::InvariantViolation { detail } => {
                write!(f, "注册表状态不变量校验失败：{}", detail)
            }
        }
    }
}

impl std::error::Error for EnvelopeLoopError {}

fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

fn lcm_u128(a: u128, b: u128) -> Result<u128, EnvelopeLoopError> {
    if a == 0 || b == 0 {
        return Ok(0);
    }
    let g = gcd_u128(a, b);
    (a / g)
        .checked_mul(b)
        .ok_or(EnvelopeLoopError::ArithmeticOverflow)
}

impl RationalBeat {
    pub fn new(numerator: i128, denominator: i128) -> Result<Self, EnvelopeLoopError> {
        if denominator == 0 {
            return Err(EnvelopeLoopError::ZeroDenominator);
        }
        if numerator == 0 {
            return Ok(Self {
                numerator: 0,
                denominator: 1,
            });
        }
        let sign = if (numerator < 0) ^ (denominator < 0) {
            -1i128
        } else {
            1i128
        };
        let abs_num = numerator.unsigned_abs();
        let abs_den = denominator.unsigned_abs();
        let g = gcd_u128(abs_num, abs_den);
        let red_num = abs_num / g;
        let red_den = abs_den / g;
        let num_i128 =
            i128::try_from(red_num).map_err(|_| EnvelopeLoopError::ArithmeticOverflow)?;
        let den_i128 =
            i128::try_from(red_den).map_err(|_| EnvelopeLoopError::ArithmeticOverflow)?;
        let signed_num = num_i128
            .checked_mul(sign)
            .ok_or(EnvelopeLoopError::ArithmeticOverflow)?;
        Ok(Self {
            numerator: signed_num,
            denominator: den_i128,
        })
    }

    pub fn zero() -> Self {
        Self {
            numerator: 0,
            denominator: 1,
        }
    }

    pub fn numerator(self) -> i128 {
        self.numerator
    }

    pub fn denominator(self) -> i128 {
        self.denominator
    }

    pub fn is_zero(self) -> bool {
        self.numerator == 0
    }

    pub fn is_negative(self) -> bool {
        self.numerator < 0
    }

    pub fn is_positive(self) -> bool {
        self.numerator > 0
    }

    pub fn checked_add(self, rhs: Self) -> Result<Self, EnvelopeLoopError> {
        let g = gcd_u128(
            self.denominator.unsigned_abs(),
            rhs.denominator.unsigned_abs(),
        );
        let g_i128 = i128::try_from(g).map_err(|_| EnvelopeLoopError::ArithmeticOverflow)?;
        let lhs_scale = rhs.denominator / g_i128;
        let rhs_scale = self.denominator / g_i128;
        let lhs_term = self
            .numerator
            .checked_mul(lhs_scale)
            .ok_or(EnvelopeLoopError::ArithmeticOverflow)?;
        let rhs_term = rhs
            .numerator
            .checked_mul(rhs_scale)
            .ok_or(EnvelopeLoopError::ArithmeticOverflow)?;
        let num = lhs_term
            .checked_add(rhs_term)
            .ok_or(EnvelopeLoopError::ArithmeticOverflow)?;
        let den = self
            .denominator
            .checked_mul(lhs_scale)
            .ok_or(EnvelopeLoopError::ArithmeticOverflow)?;
        Self::new(num, den)
    }

    pub fn checked_sub(self, rhs: Self) -> Result<Self, EnvelopeLoopError> {
        let neg_num = rhs
            .numerator
            .checked_neg()
            .ok_or(EnvelopeLoopError::ArithmeticOverflow)?;
        let neg = Self {
            numerator: neg_num,
            denominator: rhs.denominator,
        };
        self.checked_add(neg)
    }

    pub fn to_f64(self) -> f64 {
        (self.numerator as f64) / (self.denominator as f64)
    }

    fn checked_div_floor_and_rem(self, divisor: Self) -> Result<(i128, Self), EnvelopeLoopError> {
        if !divisor.is_positive() {
            return Err(EnvelopeLoopError::NonPositiveLoopLength {
                label: "除法周期".to_string(),
            });
        }
        let cross_num = self
            .numerator
            .checked_mul(divisor.denominator)
            .ok_or(EnvelopeLoopError::ArithmeticOverflow)?;
        let cross_den = self
            .denominator
            .checked_mul(divisor.numerator)
            .ok_or(EnvelopeLoopError::ArithmeticOverflow)?;
        let quotient = cross_num.div_euclid(cross_den);
        let rem_num = cross_num.rem_euclid(cross_den);
        let rem_den = self
            .denominator
            .checked_mul(divisor.denominator)
            .ok_or(EnvelopeLoopError::ArithmeticOverflow)?;
        let remainder = Self::new(rem_num, rem_den)?;
        Ok((quotient, remainder))
    }
}

impl PartialOrd for RationalBeat {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for RationalBeat {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        let lhs = self.numerator.saturating_mul(other.denominator);
        let rhs = other.numerator.saturating_mul(self.denominator);
        lhs.cmp(&rhs)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnvelopePoint {
    pub offset: RationalBeat,
    pub value: f64,
    pub curve_to_next: EnvelopeCurve,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EnvelopeLoopRegion {
    pub start: RationalBeat,
    pub length: RationalBeat,
    pub phase_offset: RationalBeat,
    pub wrap_mode: WrapMode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClipLoopSpec {
    pub clip_id: ClipId,
    pub clip_start: RationalBeat,
    pub clip_length: RationalBeat,
}

#[derive(Clone, Debug, PartialEq)]
pub struct UnlinkedEnvelopeSpec {
    pub id: EnvelopeId,
    pub parameter_id: ParameterId,
    pub link_mode: EnvelopeLinkMode,
    pub loop_region: EnvelopeLoopRegion,
    pub points: Vec<EnvelopePoint>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PhaseSampleResult {
    pub envelope_id: EnvelopeId,
    pub parameter_id: ParameterId,
    pub transport_beat: RationalBeat,
    pub raw_elapsed: RationalBeat,
    pub local_phase: RationalBeat,
    pub cycle_index: i128,
    pub is_reversed: bool,
    pub held_at_end: bool,
    pub value: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolyrhythmCycleSummary {
    pub clip_length: RationalBeat,
    pub envelope_length: RationalBeat,
    pub alignment_period: RationalBeat,
    pub clip_cycles_to_align: u128,
    pub envelope_cycles_to_align: u128,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WrappedPhase {
    pub local_phase: RationalBeat,
    pub cycle_index: i128,
    pub is_reversed: bool,
    pub held_at_end: bool,
}

pub fn validate_clip_loop(clip: &ClipLoopSpec) -> Result<(), EnvelopeLoopError> {
    if clip.clip_start.is_negative() {
        return Err(EnvelopeLoopError::NegativeBeatValue {
            label: "clip_start".to_string(),
        });
    }
    if !clip.clip_length.is_positive() {
        return Err(EnvelopeLoopError::NonPositiveLoopLength {
            label: "clip_length".to_string(),
        });
    }
    Ok(())
}

pub fn validate_loop_region(region: &EnvelopeLoopRegion) -> Result<(), EnvelopeLoopError> {
    if region.start.is_negative() {
        return Err(EnvelopeLoopError::NegativeBeatValue {
            label: "envelope_loop_start".to_string(),
        });
    }
    if !region.length.is_positive() {
        return Err(EnvelopeLoopError::NonPositiveLoopLength {
            label: "envelope_loop_length".to_string(),
        });
    }
    if region.phase_offset.is_negative() {
        return Err(EnvelopeLoopError::NegativeBeatValue {
            label: "envelope_phase_offset".to_string(),
        });
    }
    Ok(())
}

pub fn validate_envelope_spec(
    spec: &UnlinkedEnvelopeSpec,
    clip: &ClipLoopSpec,
) -> Result<(), EnvelopeLoopError> {
    validate_clip_loop(clip)?;
    validate_loop_region(&spec.loop_region)?;

    if spec.link_mode == EnvelopeLinkMode::Linked
        && (spec.loop_region.start != clip.clip_start
            || spec.loop_region.length != clip.clip_length)
    {
        return Err(EnvelopeLoopError::LinkedLoopMismatch {
            envelope_id: spec.id.0,
        });
    }

    if spec.points.is_empty() {
        return Err(EnvelopeLoopError::EmptyEnvelopePoints {
            envelope_id: spec.id.0,
        });
    }

    let mut prev_offset: Option<RationalBeat> = None;
    for pt in &spec.points {
        if pt.offset.is_negative() {
            return Err(EnvelopeLoopError::NegativeBeatValue {
                label: "point_offset".to_string(),
            });
        }
        if pt.offset > spec.loop_region.length {
            return Err(EnvelopeLoopError::PointOutOfLoopBounds {
                envelope_id: spec.id.0,
            });
        }
        if !pt.value.is_finite() {
            return Err(EnvelopeLoopError::NonFiniteEnvelopeValue { value: pt.value });
        }
        if pt.value < 0.0 || pt.value > 1.0 {
            return Err(EnvelopeLoopError::EnvelopeValueOutOfRange { value: pt.value });
        }
        if let EnvelopeCurve::Exponential { tension_per_mille } = pt.curve_to_next
            && !(-1000..=1000).contains(&tension_per_mille)
        {
            return Err(EnvelopeLoopError::InvalidTension { tension_per_mille });
        }
        if let Some(prev) = prev_offset {
            if pt.offset == prev {
                return Err(EnvelopeLoopError::DuplicatePointOffset {
                    envelope_id: spec.id.0,
                });
            }
            if pt.offset < prev {
                return Err(EnvelopeLoopError::UnsortedPointOffset {
                    envelope_id: spec.id.0,
                });
            }
        }
        prev_offset = Some(pt.offset);
    }

    Ok(())
}

pub fn wrap_phase(
    raw_elapsed: RationalBeat,
    region: &EnvelopeLoopRegion,
) -> Result<WrappedPhase, EnvelopeLoopError> {
    validate_loop_region(region)?;
    let shifted = raw_elapsed.checked_add(region.phase_offset)?;

    match region.wrap_mode {
        WrapMode::LoopWrap => {
            let (cycle_index, local_phase) = shifted.checked_div_floor_and_rem(region.length)?;
            Ok(WrappedPhase {
                local_phase,
                cycle_index,
                is_reversed: false,
                held_at_end: false,
            })
        }
        WrapMode::OneShotHold => {
            if shifted.is_negative() {
                Ok(WrappedPhase {
                    local_phase: RationalBeat::zero(),
                    cycle_index: 0,
                    is_reversed: false,
                    held_at_end: false,
                })
            } else if shifted >= region.length {
                Ok(WrappedPhase {
                    local_phase: region.length,
                    cycle_index: 0,
                    is_reversed: false,
                    held_at_end: true,
                })
            } else {
                Ok(WrappedPhase {
                    local_phase: shifted,
                    cycle_index: 0,
                    is_reversed: false,
                    held_at_end: false,
                })
            }
        }
        WrapMode::PingPong => {
            let (cycle_index, rem) = shifted.checked_div_floor_and_rem(region.length)?;
            let is_reversed = cycle_index.rem_euclid(2) != 0;
            let local_phase = if is_reversed {
                region.length.checked_sub(rem)?
            } else {
                rem
            };
            Ok(WrappedPhase {
                local_phase,
                cycle_index,
                is_reversed,
                held_at_end: false,
            })
        }
    }
}

fn interpolate_segment(v0: f64, v1: f64, t: f64, curve: EnvelopeCurve) -> f64 {
    let clamped_t = t.clamp(0.0, 1.0);
    let shaped = match curve {
        EnvelopeCurve::Step => 0.0,
        EnvelopeCurve::Linear => clamped_t,
        EnvelopeCurve::SmoothStep => clamped_t * clamped_t * (3.0 - 2.0 * clamped_t),
        EnvelopeCurve::Exponential { tension_per_mille } => {
            let norm = (tension_per_mille as f64) / 1000.0;
            let exponent = (norm * 2.0).exp();
            clamped_t.powf(exponent)
        }
    };
    (v0 + (v1 - v0) * shaped).clamp(0.0, 1.0)
}

pub fn evaluate_envelope_at_local_phase(
    spec: &UnlinkedEnvelopeSpec,
    local_phase: RationalBeat,
) -> Result<f64, EnvelopeLoopError> {
    if spec.points.is_empty() {
        return Err(EnvelopeLoopError::EmptyEnvelopePoints {
            envelope_id: spec.id.0,
        });
    }
    let first = match spec.points.first() {
        Some(p) => p,
        None => {
            return Err(EnvelopeLoopError::EmptyEnvelopePoints {
                envelope_id: spec.id.0,
            });
        }
    };
    if local_phase <= first.offset {
        return Ok(first.value);
    }
    let last = match spec.points.last() {
        Some(p) => p,
        None => {
            return Err(EnvelopeLoopError::EmptyEnvelopePoints {
                envelope_id: spec.id.0,
            });
        }
    };
    if local_phase >= last.offset {
        return Ok(last.value);
    }

    for pair in spec.points.windows(2) {
        let a = pair[0];
        let b = pair[1];
        if local_phase == a.offset {
            return Ok(a.value);
        }
        if local_phase == b.offset {
            return Ok(b.value);
        }
        if local_phase > a.offset && local_phase < b.offset {
            let span = b.offset.checked_sub(a.offset)?.to_f64();
            if span <= 0.0 {
                return Ok(a.value);
            }
            let delta = local_phase.checked_sub(a.offset)?.to_f64();
            let t = delta / span;
            return Ok(interpolate_segment(a.value, b.value, t, a.curve_to_next));
        }
    }

    Ok(last.value)
}

pub fn sample_envelope(
    spec: &UnlinkedEnvelopeSpec,
    clip: &ClipLoopSpec,
    transport_beat: RationalBeat,
) -> Result<PhaseSampleResult, EnvelopeLoopError> {
    validate_envelope_spec(spec, clip)?;
    let anchor = match spec.link_mode {
        EnvelopeLinkMode::Linked => clip.clip_start,
        EnvelopeLinkMode::Unlinked => spec.loop_region.start,
    };
    let raw_elapsed = transport_beat.checked_sub(anchor)?;
    let wrapped = wrap_phase(raw_elapsed, &spec.loop_region)?;
    let value = evaluate_envelope_at_local_phase(spec, wrapped.local_phase)?;
    Ok(PhaseSampleResult {
        envelope_id: spec.id,
        parameter_id: spec.parameter_id,
        transport_beat,
        raw_elapsed,
        local_phase: wrapped.local_phase,
        cycle_index: wrapped.cycle_index,
        is_reversed: wrapped.is_reversed,
        held_at_end: wrapped.held_at_end,
        value,
    })
}

pub fn compute_polyrhythm_alignment(
    clip_length: RationalBeat,
    envelope_length: RationalBeat,
) -> Result<PolyrhythmCycleSummary, EnvelopeLoopError> {
    if !clip_length.is_positive() {
        return Err(EnvelopeLoopError::NonPositiveLoopLength {
            label: "clip_length".to_string(),
        });
    }
    if !envelope_length.is_positive() {
        return Err(EnvelopeLoopError::NonPositiveLoopLength {
            label: "envelope_length".to_string(),
        });
    }

    let c_num = clip_length.numerator().unsigned_abs();
    let c_den = clip_length.denominator().unsigned_abs();
    let e_num = envelope_length.numerator().unsigned_abs();
    let e_den = envelope_length.denominator().unsigned_abs();

    let common_den = lcm_u128(c_den, e_den)?;
    let c_scaled = c_num
        .checked_mul(common_den / c_den)
        .ok_or(EnvelopeLoopError::ArithmeticOverflow)?;
    let e_scaled = e_num
        .checked_mul(common_den / e_den)
        .ok_or(EnvelopeLoopError::ArithmeticOverflow)?;
    let aligned_scaled = lcm_u128(c_scaled, e_scaled)?;

    let clip_cycles_to_align = aligned_scaled / c_scaled;
    let envelope_cycles_to_align = aligned_scaled / e_scaled;
    let aligned_num_i128 =
        i128::try_from(aligned_scaled).map_err(|_| EnvelopeLoopError::ArithmeticOverflow)?;
    let common_den_i128 =
        i128::try_from(common_den).map_err(|_| EnvelopeLoopError::ArithmeticOverflow)?;
    let alignment_period = RationalBeat::new(aligned_num_i128, common_den_i128)?;

    Ok(PolyrhythmCycleSummary {
        clip_length,
        envelope_length,
        alignment_period,
        clip_cycles_to_align,
        envelope_cycles_to_align,
    })
}

#[derive(Clone, Debug)]
pub struct ClipEnvelopeRegistry {
    clip: ClipLoopSpec,
    envelopes: BTreeMap<EnvelopeId, UnlinkedEnvelopeSpec>,
    parameter_index: BTreeMap<ParameterId, EnvelopeId>,
    unlinked_ids: BTreeSet<EnvelopeId>,
}

impl ClipEnvelopeRegistry {
    pub fn new(clip: ClipLoopSpec) -> Result<Self, EnvelopeLoopError> {
        validate_clip_loop(&clip)?;
        Ok(Self {
            clip,
            envelopes: BTreeMap::new(),
            parameter_index: BTreeMap::new(),
            unlinked_ids: BTreeSet::new(),
        })
    }

    pub fn clip(&self) -> ClipLoopSpec {
        self.clip
    }

    pub fn unlinked_ids(&self) -> &BTreeSet<EnvelopeId> {
        &self.unlinked_ids
    }

    pub fn register(&mut self, spec: UnlinkedEnvelopeSpec) -> Result<(), EnvelopeLoopError> {
        validate_envelope_spec(&spec, &self.clip)?;
        if self.envelopes.contains_key(&spec.id) {
            return Err(EnvelopeLoopError::DuplicateEnvelopeId {
                envelope_id: spec.id.0,
            });
        }
        if self.parameter_index.contains_key(&spec.parameter_id) {
            return Err(EnvelopeLoopError::DuplicateParameterBinding {
                parameter_id: spec.parameter_id.0,
            });
        }
        let id = spec.id;
        let param = spec.parameter_id;
        let is_unlinked = spec.link_mode == EnvelopeLinkMode::Unlinked;
        self.parameter_index.insert(param, id);
        if is_unlinked {
            self.unlinked_ids.insert(id);
        }
        self.envelopes.insert(id, spec);
        Ok(())
    }

    pub fn set_link_mode(
        &mut self,
        id: EnvelopeId,
        mode: EnvelopeLinkMode,
    ) -> Result<(), EnvelopeLoopError> {
        let clip_start = self.clip.clip_start;
        let clip_length = self.clip.clip_length;
        let spec = match self.envelopes.get_mut(&id) {
            Some(s) => s,
            None => {
                return Err(EnvelopeLoopError::EnvelopeNotFound { envelope_id: id.0 });
            }
        };
        if mode == EnvelopeLinkMode::Linked {
            for pt in &spec.points {
                if pt.offset > clip_length {
                    return Err(EnvelopeLoopError::PointOutOfLoopBounds { envelope_id: id.0 });
                }
            }
            spec.loop_region.start = clip_start;
            spec.loop_region.length = clip_length;
            spec.link_mode = EnvelopeLinkMode::Linked;
            self.unlinked_ids.remove(&id);
        } else {
            spec.link_mode = EnvelopeLinkMode::Unlinked;
            self.unlinked_ids.insert(id);
        }
        Ok(())
    }

    pub fn update_unlinked_loop(
        &mut self,
        id: EnvelopeId,
        region: EnvelopeLoopRegion,
    ) -> Result<(), EnvelopeLoopError> {
        validate_loop_region(&region)?;
        let spec = match self.envelopes.get_mut(&id) {
            Some(s) => s,
            None => {
                return Err(EnvelopeLoopError::EnvelopeNotFound { envelope_id: id.0 });
            }
        };
        if spec.link_mode != EnvelopeLinkMode::Unlinked {
            return Err(EnvelopeLoopError::CannotUpdateLinkedLoop { envelope_id: id.0 });
        }
        for pt in &spec.points {
            if pt.offset > region.length {
                return Err(EnvelopeLoopError::PointOutOfLoopBounds { envelope_id: id.0 });
            }
        }
        spec.loop_region = region;
        Ok(())
    }

    pub fn sample_all(
        &self,
        transport_beat: RationalBeat,
    ) -> Result<BTreeMap<ParameterId, PhaseSampleResult>, EnvelopeLoopError> {
        let mut results = BTreeMap::new();
        for spec in self.envelopes.values() {
            let sample = sample_envelope(spec, &self.clip, transport_beat)?;
            results.insert(spec.parameter_id, sample);
        }
        Ok(results)
    }

    pub fn alignment_report(
        &self,
    ) -> Result<BTreeMap<EnvelopeId, PolyrhythmCycleSummary>, EnvelopeLoopError> {
        let mut report = BTreeMap::new();
        for (id, spec) in &self.envelopes {
            let summary =
                compute_polyrhythm_alignment(self.clip.clip_length, spec.loop_region.length)?;
            report.insert(*id, summary);
        }
        Ok(report)
    }

    pub fn verify_invariants(&self) -> Result<(), EnvelopeLoopError> {
        validate_clip_loop(&self.clip)?;
        if self.envelopes.len() != self.parameter_index.len() {
            return Err(EnvelopeLoopError::InvariantViolation {
                detail: "包络表与参数索引数量不一致".to_string(),
            });
        }
        for (id, spec) in &self.envelopes {
            validate_envelope_spec(spec, &self.clip)?;
            match self.parameter_index.get(&spec.parameter_id) {
                Some(mapped) if mapped == id => {}
                _ => {
                    return Err(EnvelopeLoopError::InvariantViolation {
                        detail: "参数反向索引指向错误包络编号".to_string(),
                    });
                }
            }
            let tracked = self.unlinked_ids.contains(id);
            let is_unlinked = spec.link_mode == EnvelopeLinkMode::Unlinked;
            if tracked != is_unlinked {
                return Err(EnvelopeLoopError::InvariantViolation {
                    detail: "非联动集合状态与包络模式不一致".to_string(),
                });
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
