use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::{self, Display, Formatter};

const PERMILLE_MAX: u16 = 1000;
const MAX_TUPLET_VALUE: u32 = 4096;
const MAX_PPQ: u32 = 96_000;
const MAX_MIDI_VELOCITY: u8 = 127;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PolyrhythmGridError {
    ZeroDenominator,
    ArithmeticOverflow,
    InvalidTupletRatio {
        actual_notes: u32,
        normal_notes: u32,
    },
    EmptyTupletChain,
    InvalidPpq(u32),
    InvalidVoiceId,
    DuplicateVoiceId(String),
    EmptyVoiceSet,
    InvalidPulseCount {
        voice_id: String,
        pulses: u32,
    },
    InvalidCycleSpan {
        voice_id: String,
    },
    EmptyAccentTemplate,
    InvalidAccentWeight(u16),
    InvalidQuantizeStrength(u16),
    InvalidGroovePreserve(u16),
    InvalidVelocityInfluence(u16),
    InvalidMagneticWindow(i64),
    EmptyGrid,
}

impl Display for PolyrhythmGridError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroDenominator => write!(f, "有理数分母不能为零"),
            Self::ArithmeticOverflow => write!(f, "有理数或节拍时间轴计算发生整数溢出"),
            Self::InvalidTupletRatio {
                actual_notes,
                normal_notes,
            } => write!(
                f,
                "非法连音符比例：实际音符数为 {}，常规音符数为 {}，均须位于 1 至 {} 之间",
                actual_notes, normal_notes, MAX_TUPLET_VALUE
            ),
            Self::EmptyTupletChain => write!(f, "嵌套连音符比例链不能为空"),
            Self::InvalidPpq(ppq) => {
                write!(
                    f,
                    "非法每四分音符脉冲数：{}，须位于 1 至 {} 之间",
                    ppq, MAX_PPQ
                )
            }
            Self::InvalidVoiceId => write!(f, "声部标识不能为空白字符串"),
            Self::DuplicateVoiceId(id) => write!(f, "复合节奏中存在重复声部标识：{}", id),
            Self::EmptyVoiceSet => write!(f, "复合节奏至少需要包含一个有效声部"),
            Self::InvalidPulseCount { voice_id, pulses } => {
                write!(
                    f,
                    "声部「{}」的脉冲数非法：{}，必须大于零",
                    voice_id, pulses
                )
            }
            Self::InvalidCycleSpan { voice_id } => {
                write!(f, "声部「{}」的周期跨度必须为正有理数", voice_id)
            }
            Self::EmptyAccentTemplate => write!(f, "重音模板权重列表不能为空"),
            Self::InvalidAccentWeight(weight) => {
                write!(
                    f,
                    "重音权重超出范围：{}，允许区间为 0 至 {}",
                    weight, PERMILLE_MAX
                )
            }
            Self::InvalidQuantizeStrength(strength) => {
                write!(
                    f,
                    "网格吸附强度超出范围：{}，允许区间为 0 至 {}",
                    strength, PERMILLE_MAX
                )
            }
            Self::InvalidGroovePreserve(preserve) => {
                write!(
                    f,
                    "微时偏移保留比例超出范围：{}，允许区间为 0 至 {}",
                    preserve, PERMILLE_MAX
                )
            }
            Self::InvalidVelocityInfluence(influence) => {
                write!(
                    f,
                    "重音力度影响比例超出范围：{}，允许区间为 0 至 {}",
                    influence, PERMILLE_MAX
                )
            }
            Self::InvalidMagneticWindow(window) => {
                write!(f, "磁吸捕捉窗口非法：{}，必须大于等于零", window)
            }
            Self::EmptyGrid => write!(f, "目标吸附相位网格不能为空"),
        }
    }
}

impl Error for PolyrhythmGridError {}

fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

fn checked_lcm_u128(a: u128, b: u128) -> Result<u128, PolyrhythmGridError> {
    if a == 0 || b == 0 {
        return Ok(0);
    }
    let g = gcd_u128(a, b);
    (a / g)
        .checked_mul(b)
        .ok_or(PolyrhythmGridError::ArithmeticOverflow)
}

fn validate_ppq(ppq: u32) -> Result<i128, PolyrhythmGridError> {
    if ppq == 0 || ppq > MAX_PPQ {
        return Err(PolyrhythmGridError::InvalidPpq(ppq));
    }
    Ok(i128::from(ppq))
}

fn rounded_div_i128(num: i128, den: i128) -> Result<i128, PolyrhythmGridError> {
    if den <= 0 {
        return Err(PolyrhythmGridError::ZeroDenominator);
    }
    let q = num / den;
    let r = num % den;
    let abs_r_twice = r
        .unsigned_abs()
        .checked_mul(2)
        .ok_or(PolyrhythmGridError::ArithmeticOverflow)?;
    if abs_r_twice >= den.unsigned_abs() {
        if num >= 0 {
            q.checked_add(1)
                .ok_or(PolyrhythmGridError::ArithmeticOverflow)
        } else {
            q.checked_sub(1)
                .ok_or(PolyrhythmGridError::ArithmeticOverflow)
        }
    } else {
        Ok(q)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RationalBeat {
    num: i128,
    den: i128,
}

impl RationalBeat {
    pub fn new(num: i128, den: i128) -> Result<Self, PolyrhythmGridError> {
        if den == 0 {
            return Err(PolyrhythmGridError::ZeroDenominator);
        }
        if num == 0 {
            return Ok(Self { num: 0, den: 1 });
        }
        let (signed_num, positive_den) = if den < 0 {
            (
                num.checked_neg()
                    .ok_or(PolyrhythmGridError::ArithmeticOverflow)?,
                den.checked_neg()
                    .ok_or(PolyrhythmGridError::ArithmeticOverflow)?,
            )
        } else {
            (num, den)
        };
        let g = gcd_u128(signed_num.unsigned_abs(), positive_den.unsigned_abs());
        let g_i128 = i128::try_from(g).map_err(|_| PolyrhythmGridError::ArithmeticOverflow)?;
        Ok(Self {
            num: signed_num / g_i128,
            den: positive_den / g_i128,
        })
    }

    pub fn from_integer(beats: i64) -> Self {
        Self {
            num: i128::from(beats),
            den: 1,
        }
    }

    pub fn zero() -> Self {
        Self { num: 0, den: 1 }
    }

    pub fn one() -> Self {
        Self { num: 1, den: 1 }
    }

    pub fn num(self) -> i128 {
        self.num
    }

    pub fn den(self) -> i128 {
        self.den
    }

    pub fn is_zero(self) -> bool {
        self.num == 0
    }

    pub fn is_positive(self) -> bool {
        self.num > 0
    }

    pub fn is_negative(self) -> bool {
        self.num < 0
    }

    pub fn checked_add(self, rhs: Self) -> Result<Self, PolyrhythmGridError> {
        let g = gcd_u128(self.den.unsigned_abs(), rhs.den.unsigned_abs());
        let g_i128 = i128::try_from(g).map_err(|_| PolyrhythmGridError::ArithmeticOverflow)?;
        let lhs_scale = rhs.den / g_i128;
        let rhs_scale = self.den / g_i128;
        let left = self
            .num
            .checked_mul(lhs_scale)
            .ok_or(PolyrhythmGridError::ArithmeticOverflow)?;
        let right = rhs
            .num
            .checked_mul(rhs_scale)
            .ok_or(PolyrhythmGridError::ArithmeticOverflow)?;
        let num = left
            .checked_add(right)
            .ok_or(PolyrhythmGridError::ArithmeticOverflow)?;
        let den = self
            .den
            .checked_mul(lhs_scale)
            .ok_or(PolyrhythmGridError::ArithmeticOverflow)?;
        Self::new(num, den)
    }

    pub fn checked_sub(self, rhs: Self) -> Result<Self, PolyrhythmGridError> {
        let neg_num = rhs
            .num
            .checked_neg()
            .ok_or(PolyrhythmGridError::ArithmeticOverflow)?;
        self.checked_add(Self {
            num: neg_num,
            den: rhs.den,
        })
    }

    pub fn checked_mul(self, rhs: Self) -> Result<Self, PolyrhythmGridError> {
        let g1 = gcd_u128(self.num.unsigned_abs(), rhs.den.unsigned_abs());
        let g2 = gcd_u128(rhs.num.unsigned_abs(), self.den.unsigned_abs());
        let g1_i128 = i128::try_from(g1).map_err(|_| PolyrhythmGridError::ArithmeticOverflow)?;
        let g2_i128 = i128::try_from(g2).map_err(|_| PolyrhythmGridError::ArithmeticOverflow)?;
        let num = (self.num / g1_i128)
            .checked_mul(rhs.num / g2_i128)
            .ok_or(PolyrhythmGridError::ArithmeticOverflow)?;
        let den = (self.den / g2_i128)
            .checked_mul(rhs.den / g1_i128)
            .ok_or(PolyrhythmGridError::ArithmeticOverflow)?;
        Self::new(num, den)
    }

    pub fn checked_div(self, rhs: Self) -> Result<Self, PolyrhythmGridError> {
        if rhs.num == 0 {
            return Err(PolyrhythmGridError::ZeroDenominator);
        }
        let inv = Self::new(rhs.den, rhs.num)?;
        self.checked_mul(inv)
    }

    pub fn checked_rem_euclid(self, modulus: Self) -> Result<Self, PolyrhythmGridError> {
        if !modulus.is_positive() {
            return Err(PolyrhythmGridError::ZeroDenominator);
        }
        let quotient = self.checked_div(modulus)?;
        let floor_q = quotient.num.div_euclid(quotient.den);
        let floor_beat = Self::new(floor_q, 1)?;
        let multiple = modulus.checked_mul(floor_beat)?;
        self.checked_sub(multiple)
    }

    pub fn lcm_positive(self, other: Self) -> Result<Self, PolyrhythmGridError> {
        if !self.is_positive() || !other.is_positive() {
            return Err(PolyrhythmGridError::ZeroDenominator);
        }
        let num_lcm = checked_lcm_u128(self.num.unsigned_abs(), other.num.unsigned_abs())?;
        let den_gcd = gcd_u128(self.den.unsigned_abs(), other.den.unsigned_abs());
        let num_i128 =
            i128::try_from(num_lcm).map_err(|_| PolyrhythmGridError::ArithmeticOverflow)?;
        let den_i128 =
            i128::try_from(den_gcd).map_err(|_| PolyrhythmGridError::ArithmeticOverflow)?;
        Self::new(num_i128, den_i128)
    }

    pub fn to_ticks_with_remainder(self, ppq: u32) -> Result<(i64, Self), PolyrhythmGridError> {
        let ppq_i128 = validate_ppq(ppq)?;
        let exact_num = self
            .num
            .checked_mul(ppq_i128)
            .ok_or(PolyrhythmGridError::ArithmeticOverflow)?;
        let rounded = rounded_div_i128(exact_num, self.den)?;
        let rounded_i64 =
            i64::try_from(rounded).map_err(|_| PolyrhythmGridError::ArithmeticOverflow)?;
        let rounded_scaled = rounded
            .checked_mul(self.den)
            .ok_or(PolyrhythmGridError::ArithmeticOverflow)?;
        let rem_num = exact_num
            .checked_sub(rounded_scaled)
            .ok_or(PolyrhythmGridError::ArithmeticOverflow)?;
        let rem_tick = Self::new(rem_num, self.den)?;
        Ok((rounded_i64, rem_tick))
    }

    pub fn to_ticks_rounded(self, ppq: u32) -> Result<i64, PolyrhythmGridError> {
        let (ticks, _) = self.to_ticks_with_remainder(ppq)?;
        Ok(ticks)
    }

    pub fn from_ticks(ticks: i64, ppq: u32) -> Result<Self, PolyrhythmGridError> {
        let ppq_i128 = validate_ppq(ppq)?;
        Self::new(i128::from(ticks), ppq_i128)
    }
}

impl Ord for RationalBeat {
    fn cmp(&self, other: &Self) -> Ordering {
        let lhs_q = self.num.div_euclid(self.den);
        let rhs_q = other.num.div_euclid(other.den);
        match lhs_q.cmp(&rhs_q) {
            Ordering::Equal => {
                let lhs_r = self.num.rem_euclid(self.den);
                let rhs_r = other.num.rem_euclid(other.den);
                let left = lhs_r.checked_mul(other.den);
                let right = rhs_r.checked_mul(self.den);
                match (left, right) {
                    (Some(l), Some(r)) => l.cmp(&r),
                    _ => {
                        let lf = (lhs_r as f64) / (self.den as f64);
                        let rf = (rhs_r as f64) / (other.den as f64);
                        lf.total_cmp(&rf)
                    }
                }
            }
            ord => ord,
        }
    }
}

impl PartialOrd for RationalBeat {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TupletRatio {
    actual_notes: u32,
    normal_notes: u32,
}

impl TupletRatio {
    pub fn new(actual_notes: u32, normal_notes: u32) -> Result<Self, PolyrhythmGridError> {
        if actual_notes == 0
            || normal_notes == 0
            || actual_notes > MAX_TUPLET_VALUE
            || normal_notes > MAX_TUPLET_VALUE
        {
            return Err(PolyrhythmGridError::InvalidTupletRatio {
                actual_notes,
                normal_notes,
            });
        }
        Ok(Self {
            actual_notes,
            normal_notes,
        })
    }

    pub fn actual_notes(self) -> u32 {
        self.actual_notes
    }

    pub fn normal_notes(self) -> u32 {
        self.normal_notes
    }

    pub fn note_scale(self) -> Result<RationalBeat, PolyrhythmGridError> {
        RationalBeat::new(i128::from(self.normal_notes), i128::from(self.actual_notes))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TupletGridPoint {
    pub index: u64,
    pub exact_beat: RationalBeat,
    pub quantized_tick: i64,
    pub sub_tick_error: RationalBeat,
    pub step_tick_delta: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NestedTupletSpec {
    base_unit: RationalBeat,
    layers: Vec<TupletRatio>,
}

impl NestedTupletSpec {
    pub fn new(
        base_unit: RationalBeat,
        layers: Vec<TupletRatio>,
    ) -> Result<Self, PolyrhythmGridError> {
        if !base_unit.is_positive() {
            return Err(PolyrhythmGridError::ZeroDenominator);
        }
        if layers.is_empty() {
            return Err(PolyrhythmGridError::EmptyTupletChain);
        }
        Ok(Self { base_unit, layers })
    }

    pub fn total_subdivisions(&self) -> Result<u64, PolyrhythmGridError> {
        let mut total: u64 = 1;
        for layer in &self.layers {
            total = total
                .checked_mul(u64::from(layer.actual_notes()))
                .ok_or(PolyrhythmGridError::ArithmeticOverflow)?;
        }
        Ok(total)
    }

    pub fn effective_step(&self) -> Result<RationalBeat, PolyrhythmGridError> {
        let mut step = self.base_unit;
        for layer in &self.layers {
            step = step.checked_mul(layer.note_scale()?)?;
        }
        Ok(step)
    }

    pub fn total_span(&self) -> Result<RationalBeat, PolyrhythmGridError> {
        let count = self.total_subdivisions()?;
        let count_beat = RationalBeat::new(i128::from(count), 1)?;
        self.effective_step()?.checked_mul(count_beat)
    }

    pub fn expand_points(
        &self,
        start_beat: RationalBeat,
        ppq: u32,
    ) -> Result<Vec<TupletGridPoint>, PolyrhythmGridError> {
        let _ = validate_ppq(ppq)?;
        let count = self.total_subdivisions()?;
        let step = self.effective_step()?;
        let cap = match usize::try_from(count) {
            Ok(n) => n,
            Err(_) => 0,
        };
        let mut points = Vec::with_capacity(cap);
        let mut prev_tick: Option<i64> = None;

        for idx in 0..count {
            let offset = step.checked_mul(RationalBeat::new(i128::from(idx), 1)?)?;
            let exact_beat = start_beat.checked_add(offset)?;
            let (quantized_tick, sub_tick_error) = exact_beat.to_ticks_with_remainder(ppq)?;
            let step_tick_delta = match prev_tick {
                Some(prev) => quantized_tick
                    .checked_sub(prev)
                    .ok_or(PolyrhythmGridError::ArithmeticOverflow)?,
                None => 0,
            };
            prev_tick = Some(quantized_tick);
            points.push(TupletGridPoint {
                index: idx,
                exact_beat,
                quantized_tick,
                sub_tick_error,
                step_tick_delta,
            });
        }

        Ok(points)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccentTemplate {
    weights_permille: Vec<u16>,
}

impl AccentTemplate {
    pub fn new(weights_permille: Vec<u16>) -> Result<Self, PolyrhythmGridError> {
        if weights_permille.is_empty() {
            return Err(PolyrhythmGridError::EmptyAccentTemplate);
        }
        for &w in &weights_permille {
            if w > PERMILLE_MAX {
                return Err(PolyrhythmGridError::InvalidAccentWeight(w));
            }
        }
        Ok(Self { weights_permille })
    }

    pub fn uniform(weight_permille: u16) -> Result<Self, PolyrhythmGridError> {
        Self::new(vec![weight_permille])
    }

    pub fn weight_at(&self, step_index: u64) -> u16 {
        let len = self.weights_permille.len() as u64;
        let idx = (step_index % len) as usize;
        self.weights_permille[idx]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolyrhythmVoiceSpec {
    voice_id: String,
    pulses: u32,
    cycle_span: RationalBeat,
    phase_rotation: RationalBeat,
    accent_template: AccentTemplate,
}

impl PolyrhythmVoiceSpec {
    pub fn new(
        voice_id: impl Into<String>,
        pulses: u32,
        cycle_span: RationalBeat,
        phase_rotation: RationalBeat,
        accent_template: AccentTemplate,
    ) -> Result<Self, PolyrhythmGridError> {
        let id = voice_id.into();
        if id.trim().is_empty() {
            return Err(PolyrhythmGridError::InvalidVoiceId);
        }
        if pulses == 0 {
            return Err(PolyrhythmGridError::InvalidPulseCount {
                voice_id: id,
                pulses,
            });
        }
        if !cycle_span.is_positive() {
            return Err(PolyrhythmGridError::InvalidCycleSpan { voice_id: id });
        }
        let normalized_phase = phase_rotation.checked_rem_euclid(cycle_span)?;
        Ok(Self {
            voice_id: id,
            pulses,
            cycle_span,
            phase_rotation: normalized_phase,
            accent_template,
        })
    }

    pub fn voice_id(&self) -> &str {
        &self.voice_id
    }

    pub fn pulses(&self) -> u32 {
        self.pulses
    }

    pub fn cycle_span(&self) -> RationalBeat {
        self.cycle_span
    }

    pub fn phase_rotation(&self) -> RationalBeat {
        self.phase_rotation
    }

    pub fn pulse_interval(&self) -> Result<RationalBeat, PolyrhythmGridError> {
        self.cycle_span
            .checked_div(RationalBeat::new(i128::from(self.pulses), 1)?)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolyrhythmGridSlot {
    pub exact_beat: RationalBeat,
    pub quantized_tick: i64,
    pub sub_tick_error: RationalBeat,
    pub voice_accents: BTreeMap<String, u16>,
    pub combined_accent_permille: u16,
    pub peak_accent_permille: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossAccentPoint {
    pub exact_beat: RationalBeat,
    pub quantized_tick: i64,
    pub voices: BTreeSet<String>,
    pub peak_accent_permille: u16,
    pub mean_accent_permille: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolyrhythmCycleAnalysis {
    pub convergence_span: RationalBeat,
    pub voice_cycles_per_convergence: BTreeMap<String, u64>,
    pub grid_slots: Vec<PolyrhythmGridSlot>,
    pub cross_accents: Vec<CrossAccentPoint>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolyrhythmGridSpec {
    voices: BTreeMap<String, PolyrhythmVoiceSpec>,
}

impl PolyrhythmGridSpec {
    pub fn new(voices: Vec<PolyrhythmVoiceSpec>) -> Result<Self, PolyrhythmGridError> {
        if voices.is_empty() {
            return Err(PolyrhythmGridError::EmptyVoiceSet);
        }
        let mut map = BTreeMap::new();
        for voice in voices {
            let id = voice.voice_id.clone();
            if map.contains_key(&id) {
                return Err(PolyrhythmGridError::DuplicateVoiceId(id));
            }
            map.insert(id, voice);
        }
        Ok(Self { voices: map })
    }

    pub fn convergence_span(&self) -> Result<RationalBeat, PolyrhythmGridError> {
        let mut iter = self.voices.values();
        let Some(first) = iter.next() else {
            return Err(PolyrhythmGridError::EmptyVoiceSet);
        };
        let mut span = first.cycle_span();
        for voice in iter {
            span = span.lcm_positive(voice.cycle_span())?;
        }
        Ok(span)
    }

    pub fn build_cycle_analysis(
        &self,
        start_beat: RationalBeat,
        ppq: u32,
    ) -> Result<PolyrhythmCycleAnalysis, PolyrhythmGridError> {
        let _ = validate_ppq(ppq)?;
        let convergence = self.convergence_span()?;
        let mut voice_cycles = BTreeMap::new();
        let mut slot_map: BTreeMap<RationalBeat, BTreeMap<String, u16>> = BTreeMap::new();

        for (id, voice) in &self.voices {
            let ratio = convergence.checked_div(voice.cycle_span())?;
            if ratio.den() != 1 || ratio.num() <= 0 {
                return Err(PolyrhythmGridError::ArithmeticOverflow);
            }
            let cycles =
                u64::try_from(ratio.num()).map_err(|_| PolyrhythmGridError::ArithmeticOverflow)?;
            voice_cycles.insert(id.clone(), cycles);

            let interval = voice.pulse_interval()?;
            let total_pulses = cycles
                .checked_mul(u64::from(voice.pulses()))
                .ok_or(PolyrhythmGridError::ArithmeticOverflow)?;

            for pulse_idx in 0..total_pulses {
                let raw_pos = interval
                    .checked_mul(RationalBeat::new(i128::from(pulse_idx), 1)?)?
                    .checked_add(voice.phase_rotation())?;
                let wrapped_pos = raw_pos.checked_rem_euclid(convergence)?;
                let exact_beat = start_beat.checked_add(wrapped_pos)?;
                let accent = voice.accent_template.weight_at(pulse_idx);
                let entry = slot_map.entry(exact_beat).or_default();
                let current = entry.entry(id.clone()).or_insert(0);
                if accent > *current {
                    *current = accent;
                }
            }
        }

        let mut grid_slots = Vec::with_capacity(slot_map.len());
        let mut cross_accents = Vec::new();

        for (exact_beat, voice_accents) in slot_map {
            let (quantized_tick, sub_tick_error) = exact_beat.to_ticks_with_remainder(ppq)?;
            let mut sum: u64 = 0;
            let mut peak: u16 = 0;
            for &weight in voice_accents.values() {
                sum = sum
                    .checked_add(u64::from(weight))
                    .ok_or(PolyrhythmGridError::ArithmeticOverflow)?;
                if weight > peak {
                    peak = weight;
                }
            }
            let count = voice_accents.len() as u64;
            let mean = match u16::try_from(sum / count) {
                Ok(v) => v,
                Err(_) => PERMILLE_MAX,
            };
            let capped_sum = sum.min(u64::from(PERMILLE_MAX));
            let combined = match u16::try_from(capped_sum) {
                Ok(v) => v,
                Err(_) => PERMILLE_MAX,
            };

            if voice_accents.len() >= 2 {
                let voices: BTreeSet<String> = voice_accents.keys().cloned().collect();
                cross_accents.push(CrossAccentPoint {
                    exact_beat,
                    quantized_tick,
                    voices,
                    peak_accent_permille: peak,
                    mean_accent_permille: mean,
                });
            }

            grid_slots.push(PolyrhythmGridSlot {
                exact_beat,
                quantized_tick,
                sub_tick_error,
                voice_accents,
                combined_accent_permille: combined,
                peak_accent_permille: peak,
            });
        }

        Ok(PolyrhythmCycleAnalysis {
            convergence_span: convergence,
            voice_cycles_per_convergence: voice_cycles,
            grid_slots,
            cross_accents,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiNoteEvent {
    pub event_id: u64,
    pub note: u8,
    pub velocity: u8,
    pub onset_tick: i64,
    pub duration_ticks: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GrooveQuantizeConfig {
    quantize_strength_permille: u16,
    groove_preserve_permille: u16,
    accent_velocity_influence_permille: u16,
    magnetic_window_ticks: Option<i64>,
    preserve_duration: bool,
}

impl GrooveQuantizeConfig {
    pub fn new(
        quantize_strength_permille: u16,
        groove_preserve_permille: u16,
        accent_velocity_influence_permille: u16,
        magnetic_window_ticks: Option<i64>,
        preserve_duration: bool,
    ) -> Result<Self, PolyrhythmGridError> {
        if quantize_strength_permille > PERMILLE_MAX {
            return Err(PolyrhythmGridError::InvalidQuantizeStrength(
                quantize_strength_permille,
            ));
        }
        if groove_preserve_permille > PERMILLE_MAX {
            return Err(PolyrhythmGridError::InvalidGroovePreserve(
                groove_preserve_permille,
            ));
        }
        if accent_velocity_influence_permille > PERMILLE_MAX {
            return Err(PolyrhythmGridError::InvalidVelocityInfluence(
                accent_velocity_influence_permille,
            ));
        }
        if let Some(window) = magnetic_window_ticks {
            if window < 0 {
                return Err(PolyrhythmGridError::InvalidMagneticWindow(window));
            }
        }
        Ok(Self {
            quantize_strength_permille,
            groove_preserve_permille,
            accent_velocity_influence_permille,
            magnetic_window_ticks,
            preserve_duration,
        })
    }

    pub fn quantize_strength_permille(self) -> u16 {
        self.quantize_strength_permille
    }

    pub fn groove_preserve_permille(self) -> u16 {
        self.groove_preserve_permille
    }

    pub fn preserve_duration(self) -> bool {
        self.preserve_duration
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuantizedMidiEvent {
    pub event_id: u64,
    pub note: u8,
    pub original_onset_tick: i64,
    pub target_grid_tick: i64,
    pub applied_onset_tick: i64,
    pub applied_duration_ticks: u32,
    pub raw_offset_ticks: i64,
    pub preserved_micro_offset_ticks: i64,
    pub adjusted_velocity: u8,
    pub matched_voices: BTreeSet<String>,
    pub matched_accent_permille: u16,
    pub captured_by_magnet: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuantizeBatchReport {
    pub events: Vec<QuantizedMidiEvent>,
    pub captured_count: usize,
    pub mean_abs_shift_ticks_x100: u64,
    pub max_abs_preserved_offset_ticks: i64,
}

fn find_nearest_slot(
    slots: &[PolyrhythmGridSlot],
    onset_tick: i64,
) -> Result<&PolyrhythmGridSlot, PolyrhythmGridError> {
    let Some(first) = slots.first() else {
        return Err(PolyrhythmGridError::EmptyGrid);
    };
    let mut best = first;
    let mut best_dist = i128::from(onset_tick)
        .checked_sub(i128::from(first.quantized_tick))
        .ok_or(PolyrhythmGridError::ArithmeticOverflow)?
        .unsigned_abs();

    for slot in &slots[1..] {
        let dist = i128::from(onset_tick)
            .checked_sub(i128::from(slot.quantized_tick))
            .ok_or(PolyrhythmGridError::ArithmeticOverflow)?
            .unsigned_abs();
        if dist < best_dist
            || (dist == best_dist && slot.peak_accent_permille > best.peak_accent_permille)
        {
            best = slot;
            best_dist = dist;
        }
    }
    Ok(best)
}

fn adjust_velocity(base_velocity: u8, accent_permille: u16, influence_permille: u16) -> u8 {
    let clamped_base = base_velocity.min(MAX_MIDI_VELOCITY);
    if influence_permille == 0 || clamped_base == 0 {
        return clamped_base;
    }
    let target_velocity =
        (i32::from(accent_permille) * i32::from(MAX_MIDI_VELOCITY) + 500) / i32::from(PERMILLE_MAX);
    let delta = target_velocity - i32::from(clamped_base);
    let shift = (delta * i32::from(influence_permille)) / i32::from(PERMILLE_MAX);
    let adjusted = (i32::from(clamped_base) + shift).clamp(1, i32::from(MAX_MIDI_VELOCITY));
    adjusted as u8
}

pub fn quantize_midi_events_to_grid(
    events: &[MidiNoteEvent],
    grid_slots: &[PolyrhythmGridSlot],
    config: GrooveQuantizeConfig,
) -> Result<QuantizeBatchReport, PolyrhythmGridError> {
    if grid_slots.is_empty() {
        return Err(PolyrhythmGridError::EmptyGrid);
    }

    let mut out = Vec::with_capacity(events.len());
    let mut captured_count: usize = 0;
    let mut total_abs_shift: u128 = 0;
    let mut max_abs_preserved: i64 = 0;

    for ev in events {
        let nearest = find_nearest_slot(grid_slots, ev.onset_tick)?;
        let raw_offset_i128 = i128::from(ev.onset_tick)
            .checked_sub(i128::from(nearest.quantized_tick))
            .ok_or(PolyrhythmGridError::ArithmeticOverflow)?;
        let raw_offset =
            i64::try_from(raw_offset_i128).map_err(|_| PolyrhythmGridError::ArithmeticOverflow)?;

        let within_window = match config.magnetic_window_ticks {
            Some(window) => raw_offset_i128.unsigned_abs() <= window.unsigned_abs() as u128,
            None => true,
        };

        let (applied_onset, applied_duration, adjusted_vel, captured) = if within_window {
            let base_pull = rounded_div_i128(
                raw_offset_i128 * i128::from(config.quantize_strength_permille),
                i128::from(PERMILLE_MAX),
            )?;
            let groove_keep = rounded_div_i128(
                base_pull * i128::from(config.groove_preserve_permille),
                i128::from(PERMILLE_MAX),
            )?;
            let effective_pull = base_pull
                .checked_sub(groove_keep)
                .ok_or(PolyrhythmGridError::ArithmeticOverflow)?;
            let onset_i128 = i128::from(ev.onset_tick)
                .checked_sub(effective_pull)
                .ok_or(PolyrhythmGridError::ArithmeticOverflow)?;
            let onset_i64 =
                i64::try_from(onset_i128).map_err(|_| PolyrhythmGridError::ArithmeticOverflow)?;

            let duration = if config.preserve_duration {
                ev.duration_ticks
            } else {
                let end_tick = i128::from(ev.onset_tick) + i128::from(ev.duration_ticks);
                let new_dur = (end_tick - onset_i128).max(1);
                match u32::try_from(new_dur) {
                    Ok(v) => v,
                    Err(_) => u32::MAX,
                }
            };

            let vel = adjust_velocity(
                ev.velocity,
                nearest.peak_accent_permille,
                config.accent_velocity_influence_permille,
            );
            captured_count += 1;
            total_abs_shift = total_abs_shift
                .checked_add(effective_pull.unsigned_abs())
                .ok_or(PolyrhythmGridError::ArithmeticOverflow)?;
            (onset_i64, duration, vel, true)
        } else {
            (
                ev.onset_tick,
                ev.duration_ticks,
                ev.velocity.min(MAX_MIDI_VELOCITY),
                false,
            )
        };

        let preserved_offset = applied_onset
            .checked_sub(nearest.quantized_tick)
            .ok_or(PolyrhythmGridError::ArithmeticOverflow)?;
        let abs_preserved = preserved_offset.saturating_abs();
        if abs_preserved > max_abs_preserved {
            max_abs_preserved = abs_preserved;
        }

        out.push(QuantizedMidiEvent {
            event_id: ev.event_id,
            note: ev.note,
            original_onset_tick: ev.onset_tick,
            target_grid_tick: nearest.quantized_tick,
            applied_onset_tick: applied_onset,
            applied_duration_ticks: applied_duration,
            raw_offset_ticks: raw_offset,
            preserved_micro_offset_ticks: preserved_offset,
            adjusted_velocity: adjusted_vel,
            matched_voices: nearest.voice_accents.keys().cloned().collect(),
            matched_accent_permille: nearest.peak_accent_permille,
            captured_by_magnet: captured,
        });
    }

    let mean_abs_shift_ticks_x100 = if events.is_empty() {
        0
    } else {
        let scaled = total_abs_shift
            .checked_mul(100)
            .ok_or(PolyrhythmGridError::ArithmeticOverflow)?;
        u64::try_from(scaled / (events.len() as u128))
            .map_err(|_| PolyrhythmGridError::ArithmeticOverflow)?
    };

    Ok(QuantizeBatchReport {
        events: out,
        captured_count,
        mean_abs_shift_ticks_x100,
        max_abs_preserved_offset_ticks: max_abs_preserved,
    })
}

#[cfg(test)]
mod tests;
