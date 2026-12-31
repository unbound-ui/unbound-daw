use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const DEFAULT_MAX_KEYFRAMES: usize = 65_536;
const DEFAULT_TIME_EPSILON_S: f64 = 1e-9;
const DEFAULT_MAX_CURVATURE: f64 = 12.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterpolationMode {
    Linear,
    Exponential,
    Step,
    SCurve,
}

impl InterpolationMode {
    pub const fn as_label(self) -> &'static str {
        match self {
            Self::Linear => "线性",
            Self::Exponential => "指数",
            Self::Step => "阶跃",
            Self::SCurve => "S曲线",
        }
    }

    const fn discriminant(self) -> u8 {
        match self {
            Self::Linear => 1,
            Self::Exponential => 2,
            Self::Step => 3,
            Self::SCurve => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DuplicatePolicy {
    KeepFirst,
    KeepLast,
    Average,
}

impl DuplicatePolicy {
    const fn discriminant(self) -> u8 {
        match self {
            Self::KeepFirst => 1,
            Self::KeepLast => 2,
            Self::Average => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Keyframe {
    pub time_s: f64,
    pub value: f64,
    pub curve_tension: f64,
    pub mode: InterpolationMode,
}

impl Keyframe {
    pub const fn new(time_s: f64, value: f64, curve_tension: f64, mode: InterpolationMode) -> Self {
        Self {
            time_s,
            value,
            curve_tension,
            mode,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlannerConfig {
    pub min_value: f64,
    pub max_value: f64,
    pub max_curvature: f64,
    pub time_epsilon_s: f64,
    pub max_keyframes: usize,
    pub duplicate_policy: DuplicatePolicy,
}

impl PlannerConfig {
    pub const fn new(
        min_value: f64,
        max_value: f64,
        max_curvature: f64,
        time_epsilon_s: f64,
        max_keyframes: usize,
        duplicate_policy: DuplicatePolicy,
    ) -> Self {
        Self {
            min_value,
            max_value,
            max_curvature,
            time_epsilon_s,
            max_keyframes,
            duplicate_policy,
        }
    }

    pub const fn normalized_default() -> Self {
        Self {
            min_value: 0.0,
            max_value: 1.0,
            max_curvature: DEFAULT_MAX_CURVATURE,
            time_epsilon_s: DEFAULT_TIME_EPSILON_S,
            max_keyframes: DEFAULT_MAX_KEYFRAMES,
            duplicate_policy: DuplicatePolicy::KeepLast,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurveSegment {
    pub start: Keyframe,
    pub end: Keyframe,
    pub clamped_tension: f64,
    pub tension_was_clamped: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurveSample {
    pub time_s: f64,
    pub value: f64,
    pub mode: InterpolationMode,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurveDigest {
    pub checksum: u64,
    pub keyframe_count: usize,
    pub deduplicated_count: usize,
    pub clamped_count: usize,
    pub start_time_s: f64,
    pub end_time_s: f64,
    pub min_value: f64,
    pub max_value: f64,
}

impl CurveDigest {
    pub fn hex_checksum(&self) -> String {
        format!("{:016x}", self.checksum)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AutomationCurveError {
    EmptyKeyframes,
    TooManyKeyframes { count: usize, max: usize },
    NonFiniteKeyframeField { field: &'static str, index: usize },
    NegativeKeyframeTime { index: usize },
    NonFiniteConfigField { field: &'static str },
    InvalidValueRange,
    InvalidCurvatureLimit,
    InvalidTimeEpsilon,
    InvalidMaxKeyframes,
    InvalidSampleCount,
    InvalidQueryTime,
    NonFiniteOutput,
}

impl fmt::Display for AutomationCurveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyKeyframes => write!(f, "关键帧列表不能为空"),
            Self::TooManyKeyframes { count, max } => {
                write!(f, "关键帧数量 {count} 超过允许上限 {max}")
            }
            Self::NonFiniteKeyframeField { field, index } => {
                write!(f, "第 {index} 个关键帧的{field}必须为有限数值")
            }
            Self::NegativeKeyframeTime { index } => {
                write!(f, "第 {index} 个关键帧的时间不能为负数")
            }
            Self::NonFiniteConfigField { field } => {
                write!(f, "配置参数{field}必须为有限数值")
            }
            Self::InvalidValueRange => write!(f, "值域下限不能大于值域上限"),
            Self::InvalidCurvatureLimit => write!(f, "曲率上限必须为非负有限数值"),
            Self::InvalidTimeEpsilon => write!(f, "去重时间容差必须为非负有限数值"),
            Self::InvalidMaxKeyframes => write!(f, "最大关键帧数量上限必须大于零"),
            Self::InvalidSampleCount => write!(f, "采样点数量必须至少为 2"),
            Self::InvalidQueryTime => write!(f, "查询时间必须为非负有限数值"),
            Self::NonFiniteOutput => write!(f, "插值输出出现非有限数值"),
        }
    }
}

impl Error for AutomationCurveError {}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationCurvePlan {
    config: PlannerConfig,
    keyframes: Vec<Keyframe>,
    segments: Vec<CurveSegment>,
    digest: CurveDigest,
}

impl AutomationCurvePlan {
    pub fn build(
        raw_keyframes: &[Keyframe],
        config: PlannerConfig,
    ) -> Result<Self, AutomationCurveError> {
        validate_config(&config)?;

        if raw_keyframes.is_empty() {
            return Err(AutomationCurveError::EmptyKeyframes);
        }
        if raw_keyframes.len() > config.max_keyframes {
            return Err(AutomationCurveError::TooManyKeyframes {
                count: raw_keyframes.len(),
                max: config.max_keyframes,
            });
        }

        let mut indexed = Vec::with_capacity(raw_keyframes.len());
        for (index, kf) in raw_keyframes.iter().copied().enumerate() {
            validate_keyframe(&kf, index)?;
            let normalized = Keyframe::new(
                canonicalize_zero(kf.time_s),
                canonicalize_zero(kf.value),
                canonicalize_zero(kf.curve_tension),
                kf.mode,
            );
            indexed.push((index, normalized));
        }

        indexed.sort_by(|(idx_a, a), (idx_b, b)| {
            a.time_s.total_cmp(&b.time_s).then_with(|| idx_a.cmp(idx_b))
        });

        let mut merged: Vec<Keyframe> = Vec::with_capacity(indexed.len());
        let mut group_start = 0usize;
        while group_start < indexed.len() {
            let anchor_time = indexed[group_start].1.time_s;
            let mut group_end = group_start + 1;
            while group_end < indexed.len()
                && (indexed[group_end].1.time_s - anchor_time).abs() <= config.time_epsilon_s
            {
                group_end += 1;
            }
            let group = &indexed[group_start..group_end];
            let resolved = resolve_duplicate_group(group, config.duplicate_policy)?;
            merged.push(resolved);
            group_start = group_end;
        }

        let deduplicated_count = raw_keyframes.len().saturating_sub(merged.len());
        let mut clamped_count = 0usize;
        let mut final_keyframes = Vec::with_capacity(merged.len());
        let mut tension_clamped_flags = Vec::with_capacity(merged.len());
        let mut min_observed = f64::INFINITY;
        let mut max_observed = f64::NEG_INFINITY;

        for kf in merged {
            let clamped_val = kf.value.clamp(config.min_value, config.max_value);
            if (clamped_val - kf.value).abs() > 0.0 {
                clamped_count += 1;
            }
            let clamped_tension = kf
                .curve_tension
                .clamp(-config.max_curvature, config.max_curvature);
            let tension_was_clamped = (clamped_tension - kf.curve_tension).abs() > 0.0;
            if tension_was_clamped {
                clamped_count += 1;
            }
            let clean_val = canonicalize_zero(clamped_val);
            let clean_tension = canonicalize_zero(clamped_tension);
            if clean_val < min_observed {
                min_observed = clean_val;
            }
            if clean_val > max_observed {
                max_observed = clean_val;
            }
            final_keyframes.push(Keyframe::new(kf.time_s, clean_val, clean_tension, kf.mode));
            tension_clamped_flags.push(tension_was_clamped);
        }

        let mut segments = Vec::with_capacity(final_keyframes.len().saturating_sub(1));
        for index in 0..final_keyframes.len().saturating_sub(1) {
            let start = final_keyframes[index];
            let end = final_keyframes[index + 1];
            segments.push(CurveSegment {
                start,
                end,
                clamped_tension: start.curve_tension,
                tension_was_clamped: tension_clamped_flags[index],
            });
        }

        let first = final_keyframes[0];
        let last = final_keyframes[final_keyframes.len() - 1];
        let checksum =
            compute_checksum(&config, &final_keyframes, deduplicated_count, clamped_count);
        let digest = CurveDigest {
            checksum,
            keyframe_count: final_keyframes.len(),
            deduplicated_count,
            clamped_count,
            start_time_s: first.time_s,
            end_time_s: last.time_s,
            min_value: canonicalize_zero(min_observed),
            max_value: canonicalize_zero(max_observed),
        };

        Ok(Self {
            config,
            keyframes: final_keyframes,
            segments,
            digest,
        })
    }

    pub fn config(&self) -> &PlannerConfig {
        &self.config
    }

    pub fn keyframes(&self) -> &[Keyframe] {
        &self.keyframes
    }

    pub fn segments(&self) -> &[CurveSegment] {
        &self.segments
    }

    pub fn digest(&self) -> &CurveDigest {
        &self.digest
    }

    pub fn evaluate(&self, time_s: f64) -> Result<f64, AutomationCurveError> {
        if !time_s.is_finite() || time_s < 0.0 {
            return Err(AutomationCurveError::InvalidQueryTime);
        }
        let query_time = canonicalize_zero(time_s);
        let first = self.keyframes[0];
        if query_time <= first.time_s {
            return Ok(first.value);
        }
        let last = self.keyframes[self.keyframes.len() - 1];
        if query_time >= last.time_s {
            return Ok(last.value);
        }

        let seg_index = self
            .segments
            .partition_point(|seg| seg.end.time_s < query_time);
        let seg = self.segments[seg_index];
        let value = evaluate_segment(&seg, query_time, &self.config)?;
        Ok(value)
    }

    pub fn evaluate_batch(&self, times: &[f64]) -> Result<Vec<f64>, AutomationCurveError> {
        let mut results = Vec::with_capacity(times.len());
        for time_s in times.iter().copied() {
            results.push(self.evaluate(time_s)?);
        }
        Ok(results)
    }

    pub fn sample_uniform(
        &self,
        sample_count: usize,
    ) -> Result<Vec<CurveSample>, AutomationCurveError> {
        if sample_count < 2 {
            return Err(AutomationCurveError::InvalidSampleCount);
        }
        let start = self.digest.start_time_s;
        let end = self.digest.end_time_s;
        let span = end - start;
        let denom = (sample_count - 1) as f64;
        let mut samples = Vec::with_capacity(sample_count);

        for i in 0..sample_count {
            let ratio = (i as f64) / denom;
            let time_s = if i + 1 == sample_count {
                end
            } else {
                canonicalize_zero(start + span * ratio)
            };
            let value = self.evaluate(time_s)?;
            let mode = self.mode_at(time_s);
            samples.push(CurveSample {
                time_s,
                value,
                mode,
            });
        }
        Ok(samples)
    }

    fn mode_at(&self, time_s: f64) -> InterpolationMode {
        if self.segments.is_empty() {
            return self.keyframes[0].mode;
        }
        if time_s >= self.digest.end_time_s {
            return self.keyframes[self.keyframes.len() - 1].mode;
        }
        let seg_index = self
            .segments
            .partition_point(|seg| seg.end.time_s <= time_s);
        let clamped_index = seg_index.min(self.segments.len() - 1);
        self.segments[clamped_index].start.mode
    }
}

fn validate_config(config: &PlannerConfig) -> Result<(), AutomationCurveError> {
    if !config.min_value.is_finite() {
        return Err(AutomationCurveError::NonFiniteConfigField {
            field: "值域下限"
        });
    }
    if !config.max_value.is_finite() {
        return Err(AutomationCurveError::NonFiniteConfigField {
            field: "值域上限"
        });
    }
    if config.min_value > config.max_value {
        return Err(AutomationCurveError::InvalidValueRange);
    }
    if !config.max_curvature.is_finite() || config.max_curvature < 0.0 {
        return Err(AutomationCurveError::InvalidCurvatureLimit);
    }
    if !config.time_epsilon_s.is_finite() || config.time_epsilon_s < 0.0 {
        return Err(AutomationCurveError::InvalidTimeEpsilon);
    }
    if config.max_keyframes == 0 {
        return Err(AutomationCurveError::InvalidMaxKeyframes);
    }
    Ok(())
}

fn validate_keyframe(kf: &Keyframe, index: usize) -> Result<(), AutomationCurveError> {
    if !kf.time_s.is_finite() {
        return Err(AutomationCurveError::NonFiniteKeyframeField {
            field: "时间",
            index,
        });
    }
    if kf.time_s < 0.0 {
        return Err(AutomationCurveError::NegativeKeyframeTime { index });
    }
    if !kf.value.is_finite() {
        return Err(AutomationCurveError::NonFiniteKeyframeField {
            field: "数值",
            index,
        });
    }
    if !kf.curve_tension.is_finite() {
        return Err(AutomationCurveError::NonFiniteKeyframeField {
            field: "曲率",
            index,
        });
    }
    Ok(())
}

fn resolve_duplicate_group(
    group: &[(usize, Keyframe)],
    policy: DuplicatePolicy,
) -> Result<Keyframe, AutomationCurveError> {
    if group.len() == 1 {
        return Ok(group[0].1);
    }
    match policy {
        DuplicatePolicy::KeepFirst => Ok(group[0].1),
        DuplicatePolicy::KeepLast => Ok(group[group.len() - 1].1),
        DuplicatePolicy::Average => {
            let count = group.len() as f64;
            let mut sum_value = 0.0;
            let mut sum_tension = 0.0;
            for (_, kf) in group {
                sum_value += kf.value;
                sum_tension += kf.curve_tension;
            }
            let avg_value = sum_value / count;
            let avg_tension = sum_tension / count;
            if !avg_value.is_finite() || !avg_tension.is_finite() {
                return Err(AutomationCurveError::NonFiniteOutput);
            }
            let anchor_time = group[0].1.time_s;
            let mode = group[group.len() - 1].1.mode;
            Ok(Keyframe::new(
                canonicalize_zero(anchor_time),
                canonicalize_zero(avg_value),
                canonicalize_zero(avg_tension),
                mode,
            ))
        }
    }
}

fn evaluate_segment(
    seg: &CurveSegment,
    time_s: f64,
    config: &PlannerConfig,
) -> Result<f64, AutomationCurveError> {
    let dt = seg.end.time_s - seg.start.time_s;
    if !dt.is_finite() || dt <= 0.0 {
        return Ok(seg.end.value);
    }
    let u = ((time_s - seg.start.time_s) / dt).clamp(0.0, 1.0);
    let shaped = match seg.start.mode {
        InterpolationMode::Linear => u,
        InterpolationMode::Step => {
            if u < 1.0 {
                0.0
            } else {
                1.0
            }
        }
        InterpolationMode::Exponential => shape_exponential(u, seg.clamped_tension),
        InterpolationMode::SCurve => shape_scurve(u, seg.clamped_tension),
    };
    let output = seg.start.value + (seg.end.value - seg.start.value) * shaped;
    if !output.is_finite() {
        return Err(AutomationCurveError::NonFiniteOutput);
    }
    Ok(canonicalize_zero(
        output.clamp(config.min_value, config.max_value),
    ))
}

fn shape_exponential(u: f64, tension: f64) -> f64 {
    if u <= 0.0 {
        return 0.0;
    }
    if u >= 1.0 {
        return 1.0;
    }
    if tension.abs() <= 1e-6 {
        return u;
    }
    if tension.abs() <= 20.0 {
        let num = (tension * u).exp_m1();
        let den = tension.exp_m1();
        if den.abs() <= f64::EPSILON || !num.is_finite() || !den.is_finite() {
            return u;
        }
        return (num / den).clamp(0.0, 1.0);
    }
    if tension > 0.0 {
        let num = (tension * (u - 1.0)).exp() - (-tension).exp();
        let den = 1.0 - (-tension).exp();
        if den.abs() <= f64::EPSILON || !num.is_finite() || !den.is_finite() {
            return u;
        }
        (num / den).clamp(0.0, 1.0)
    } else {
        let p = -tension;
        let num = 1.0 - (-p * u).exp();
        let den = 1.0 - (-p).exp();
        if den.abs() <= f64::EPSILON || !num.is_finite() || !den.is_finite() {
            return u;
        }
        (num / den).clamp(0.0, 1.0)
    }
}

fn shape_scurve(u: f64, tension: f64) -> f64 {
    if u <= 0.0 {
        return 0.0;
    }
    if u >= 1.0 {
        return 1.0;
    }
    let smooth3 = u * u * (3.0 - 2.0 * u);
    let smooth5 = u * u * u * (u * (u * 6.0 - 15.0) + 10.0);
    let alpha = (tension / 10.0).clamp(-1.0, 1.0);
    let result = if alpha >= 0.0 {
        smooth3 + (smooth5 - smooth3) * alpha
    } else {
        smooth3 + (u - smooth3) * (-alpha)
    };
    result.clamp(0.0, 1.0)
}

fn canonicalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn fnv1a_f64(hash: &mut u64, value: f64) {
    fnv1a_update(hash, &canonicalize_zero(value).to_bits().to_le_bytes());
}

fn compute_checksum(
    config: &PlannerConfig,
    keyframes: &[Keyframe],
    deduplicated_count: usize,
    clamped_count: usize,
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    fnv1a_f64(&mut hash, config.min_value);
    fnv1a_f64(&mut hash, config.max_value);
    fnv1a_f64(&mut hash, config.max_curvature);
    fnv1a_f64(&mut hash, config.time_epsilon_s);
    fnv1a_update(&mut hash, &(config.max_keyframes as u64).to_le_bytes());
    fnv1a_update(&mut hash, &[config.duplicate_policy.discriminant()]);
    fnv1a_update(&mut hash, &(deduplicated_count as u64).to_le_bytes());
    fnv1a_update(&mut hash, &(clamped_count as u64).to_le_bytes());
    fnv1a_update(&mut hash, &(keyframes.len() as u64).to_le_bytes());
    for kf in keyframes {
        fnv1a_f64(&mut hash, kf.time_s);
        fnv1a_f64(&mut hash, kf.value);
        fnv1a_f64(&mut hash, kf.curve_tension);
        fnv1a_update(&mut hash, &[kf.mode.discriminant()]);
    }
    hash
}
