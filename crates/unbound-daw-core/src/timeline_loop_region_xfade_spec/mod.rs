use std::collections::BTreeMap;
use std::f64::consts::FRAC_PI_2;
use std::f64::consts::PI;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_CROSSFADE_FRAMES: u64 = 16;
const MAX_ZERO_CROSS_SEARCH_LIMIT: u64 = 2_048;
const MAX_REGISTRY_REGIONS: usize = 256;
const ENERGY_SEAM_TOLERANCE: f64 = 1e-5;
const LINEAR_SEAM_TOLERANCE: f64 = 1e-5;
const ENDPOINT_TOLERANCE: f64 = 1e-6;

pub fn min_sample_rate_hz() -> u32 {
    MIN_SAMPLE_RATE_HZ
}

pub fn max_sample_rate_hz() -> u32 {
    MAX_SAMPLE_RATE_HZ
}

pub fn min_crossfade_frames() -> u64 {
    MIN_CROSSFADE_FRAMES
}

pub fn max_zero_cross_search_limit() -> u64 {
    MAX_ZERO_CROSS_SEARCH_LIMIT
}

pub fn max_registry_regions() -> usize {
    MAX_REGISTRY_REGIONS
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct LoopRegionId(u64);

impl LoopRegionId {
    pub fn new(raw: u64) -> Self {
        Self(raw)
    }

    pub fn value(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LoopCrossfadeCurve {
    #[default]
    EqualPower,
    Linear,
    SCurve,
    EqualGainCosine,
}

impl LoopCrossfadeCurve {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EqualPower => "等功率淡化",
            Self::Linear => "线性淡化",
            Self::SCurve => "S型平滑淡化",
            Self::EqualGainCosine => "余弦等幅淡化",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LoopBoundaryMode {
    #[default]
    PreRollWrap,
    PostRollWrap,
    CenteredSymmetry,
}

impl LoopBoundaryMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PreRollWrap => "前置余量回卷",
            Self::PostRollWrap => "后置余量回卷",
            Self::CenteredSymmetry => "中心对称交叉",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LoopZeroCrossPolicy {
    Disabled,
    #[default]
    PreferNearest,
    StrictZeroCross,
}

impl LoopZeroCrossPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Disabled => "关闭零交叉吸附",
            Self::PreferNearest => "优先吸附零交叉",
            Self::StrictZeroCross => "强制零交叉对齐",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopBoundaryRegionSpec {
    pub region_id: LoopRegionId,
    pub sample_rate_hz: u32,
    pub source_start_frame: u64,
    pub source_end_frame: u64,
    pub loop_start_frame: u64,
    pub loop_end_frame: u64,
    pub crossfade_frames: u64,
    pub max_zero_cross_search_frames: u64,
    pub curve: LoopCrossfadeCurve,
    pub boundary_mode: LoopBoundaryMode,
    pub zero_cross_policy: LoopZeroCrossPolicy,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoopFadeGains {
    pub fade_out_gain: f64,
    pub fade_in_gain: f64,
}

impl LoopFadeGains {
    pub fn sum_linear(self) -> f64 {
        self.fade_out_gain + self.fade_in_gain
    }

    pub fn sum_energy(self) -> f64 {
        self.fade_out_gain * self.fade_out_gain + self.fade_in_gain * self.fade_in_gain
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopBoundaryPlan {
    pub region_id: LoopRegionId,
    pub loop_length_frames: u64,
    pub crossfade_frames: u64,
    pub clamped: bool,
    pub effective_out_start_frame: u64,
    pub effective_out_end_frame: u64,
    pub effective_in_start_frame: u64,
    pub effective_in_end_frame: u64,
    pub available_pre_handle_frames: u64,
    pub available_post_handle_frames: u64,
    pub required_pre_handle_frames: u64,
    pub required_post_handle_frames: u64,
    pub curve: LoopCrossfadeCurve,
    pub boundary_mode: LoopBoundaryMode,
    pub zero_cross_policy: LoopZeroCrossPolicy,
    pub snap_radius_frames: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoopBoundaryDiagnostic {
    pub is_seamless: bool,
    pub energy_deviation_max: f64,
    pub linear_deviation_max: f64,
    pub endpoint_fade_out_start: f64,
    pub endpoint_fade_in_end: f64,
    pub sample_points_checked: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoopBoundaryError {
    InvalidSampleRate(u32),
    InvalidSourceBounds { start: u64, end: u64 },
    InvalidLoopBounds { start: u64, end: u64 },
    LoopOutsideSource,
    LoopTooShort { length: u64, min_length: u64 },
    CrossfadeTooShort { frames: u64, min_frames: u64 },
    CrossfadeExceedsHalfLoop { frames: u64, max_frames: u64 },
    InsufficientPreHandle { required: u64, available: u64 },
    InsufficientPostHandle { required: u64, available: u64 },
    ZeroCrossSearchOverflow { radius: u64, limit: u64 },
    ZeroCrossNotFound { target_frame: u64, radius: u64 },
    InvalidProgress,
    InvalidDuration,
    EmptySampleWindow,
    NonFiniteSample,
    DuplicateRegionId(u64),
    RegionLimitExceeded { count: usize, limit: usize },
}

impl fmt::Display for LoopBoundaryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(rate) => {
                write!(formatter, "采样率超出允许范围：{rate} 赫兹")
            }
            Self::InvalidSourceBounds { start, end } => {
                write!(formatter, "素材可用边界无效：{start} 至 {end}")
            }
            Self::InvalidLoopBounds { start, end } => {
                write!(formatter, "循环选区边界无效：{start} 至 {end}")
            }
            Self::LoopOutsideSource => {
                write!(formatter, "循环选区超出可用素材范围")
            }
            Self::LoopTooShort { length, min_length } => {
                write!(
                    formatter,
                    "循环选区长度不足：当前 {length} 帧，至少需要 {min_length} 帧"
                )
            }
            Self::CrossfadeTooShort { frames, min_frames } => {
                write!(
                    formatter,
                    "交叉淡化窗口过短：当前 {frames} 帧，至少需要 {min_frames} 帧"
                )
            }
            Self::CrossfadeExceedsHalfLoop { frames, max_frames } => {
                write!(
                    formatter,
                    "交叉淡化窗口超过循环选区一半：当前 {frames} 帧，上限 {max_frames} 帧"
                )
            }
            Self::InsufficientPreHandle {
                required,
                available,
            } => {
                write!(
                    formatter,
                    "循环起点前置余量不足：需要 {required} 帧，可用 {available} 帧"
                )
            }
            Self::InsufficientPostHandle {
                required,
                available,
            } => {
                write!(
                    formatter,
                    "循环终点后置余量不足：需要 {required} 帧，可用 {available} 帧"
                )
            }
            Self::ZeroCrossSearchOverflow { radius, limit } => {
                write!(
                    formatter,
                    "零交叉搜索半径超出上限：当前 {radius} 帧，上限 {limit} 帧"
                )
            }
            Self::ZeroCrossNotFound {
                target_frame,
                radius,
            } => {
                write!(
                    formatter,
                    "目标帧 {target_frame} 的正负 {radius} 帧范围内未找到零交叉点"
                )
            }
            Self::InvalidProgress => {
                write!(formatter, "淡化进度必须为 0.0 至 1.0 之间的有限数值")
            }
            Self::InvalidDuration => {
                write!(formatter, "时长参数必须为非负有限数值")
            }
            Self::EmptySampleWindow => {
                write!(formatter, "零交叉检测采样窗口不能为空")
            }
            Self::NonFiniteSample => {
                write!(formatter, "采样数据包含非有限数值")
            }
            Self::DuplicateRegionId(raw_id) => {
                write!(formatter, "循环选区编号重复：{raw_id}")
            }
            Self::RegionLimitExceeded { count, limit } => {
                write!(
                    formatter,
                    "循环选区数量超出上限：当前 {count}，上限 {limit}"
                )
            }
        }
    }
}

impl std::error::Error for LoopBoundaryError {}

#[derive(Debug, Clone, Default)]
pub struct LoopBoundaryRegistry {
    plans: BTreeMap<LoopRegionId, LoopBoundaryPlan>,
}

impl LoopBoundaryRegistry {
    pub fn new() -> Self {
        Self {
            plans: BTreeMap::new(),
        }
    }

    pub fn register_plan(
        &mut self,
        spec: &LoopBoundaryRegionSpec,
    ) -> Result<LoopBoundaryPlan, LoopBoundaryError> {
        if self.plans.contains_key(&spec.region_id) {
            return Err(LoopBoundaryError::DuplicateRegionId(spec.region_id.value()));
        }
        if self.plans.len() >= MAX_REGISTRY_REGIONS {
            return Err(LoopBoundaryError::RegionLimitExceeded {
                count: self.plans.len() + 1,
                limit: MAX_REGISTRY_REGIONS,
            });
        }
        let plan = validate_and_plan(spec)?;
        self.plans.insert(spec.region_id, plan);
        Ok(plan)
    }

    pub fn get(&self, region_id: LoopRegionId) -> Option<&LoopBoundaryPlan> {
        self.plans.get(&region_id)
    }

    pub fn remove(&mut self, region_id: LoopRegionId) -> Option<LoopBoundaryPlan> {
        self.plans.remove(&region_id)
    }

    pub fn len(&self) -> usize {
        self.plans.len()
    }

    pub fn is_empty(&self) -> bool {
        self.plans.is_empty()
    }

    pub fn ordered_ids(&self) -> Vec<LoopRegionId> {
        self.plans.keys().copied().collect()
    }
}

fn validate_common_bounds(
    spec: &LoopBoundaryRegionSpec,
) -> Result<(u64, u64, u64), LoopBoundaryError> {
    if spec.sample_rate_hz < MIN_SAMPLE_RATE_HZ || spec.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
        return Err(LoopBoundaryError::InvalidSampleRate(spec.sample_rate_hz));
    }
    if spec.source_end_frame <= spec.source_start_frame {
        return Err(LoopBoundaryError::InvalidSourceBounds {
            start: spec.source_start_frame,
            end: spec.source_end_frame,
        });
    }
    if spec.loop_end_frame <= spec.loop_start_frame {
        return Err(LoopBoundaryError::InvalidLoopBounds {
            start: spec.loop_start_frame,
            end: spec.loop_end_frame,
        });
    }
    if spec.loop_start_frame < spec.source_start_frame
        || spec.loop_end_frame > spec.source_end_frame
    {
        return Err(LoopBoundaryError::LoopOutsideSource);
    }
    let min_loop_length = MIN_CROSSFADE_FRAMES.saturating_mul(2);
    let loop_length = spec.loop_end_frame - spec.loop_start_frame;
    if loop_length < min_loop_length {
        return Err(LoopBoundaryError::LoopTooShort {
            length: loop_length,
            min_length: min_loop_length,
        });
    }
    if spec.max_zero_cross_search_frames > MAX_ZERO_CROSS_SEARCH_LIMIT {
        return Err(LoopBoundaryError::ZeroCrossSearchOverflow {
            radius: spec.max_zero_cross_search_frames,
            limit: MAX_ZERO_CROSS_SEARCH_LIMIT,
        });
    }
    let pre_handle = spec.loop_start_frame - spec.source_start_frame;
    let post_handle = spec.source_end_frame - spec.loop_end_frame;
    Ok((loop_length, pre_handle, post_handle))
}

fn required_handles_for_mode(mode: LoopBoundaryMode, crossfade_frames: u64) -> (u64, u64) {
    match mode {
        LoopBoundaryMode::PreRollWrap => (crossfade_frames, 0),
        LoopBoundaryMode::PostRollWrap => (0, crossfade_frames),
        LoopBoundaryMode::CenteredSymmetry => {
            let left_half = crossfade_frames / 2;
            let right_half = crossfade_frames - left_half;
            (left_half, right_half)
        }
    }
}

fn max_allowed_crossfade_for_handles(
    mode: LoopBoundaryMode,
    half_loop: u64,
    pre_handle: u64,
    post_handle: u64,
) -> u64 {
    match mode {
        LoopBoundaryMode::PreRollWrap => half_loop.min(pre_handle),
        LoopBoundaryMode::PostRollWrap => half_loop.min(post_handle),
        LoopBoundaryMode::CenteredSymmetry => {
            let pre_cap = pre_handle.saturating_mul(2);
            let post_cap = post_handle.saturating_mul(2);
            half_loop.min(pre_cap).min(post_cap)
        }
    }
}

fn build_plan(
    spec: &LoopBoundaryRegionSpec,
    loop_length: u64,
    crossfade_frames: u64,
    clamped: bool,
    pre_handle: u64,
    post_handle: u64,
) -> Result<LoopBoundaryPlan, LoopBoundaryError> {
    let (required_pre, required_post) =
        required_handles_for_mode(spec.boundary_mode, crossfade_frames);
    if pre_handle < required_pre {
        return Err(LoopBoundaryError::InsufficientPreHandle {
            required: required_pre,
            available: pre_handle,
        });
    }
    if post_handle < required_post {
        return Err(LoopBoundaryError::InsufficientPostHandle {
            required: required_post,
            available: post_handle,
        });
    }
    let (out_start, out_end, in_start, in_end) = match spec.boundary_mode {
        LoopBoundaryMode::PreRollWrap => (
            spec.loop_end_frame - crossfade_frames,
            spec.loop_end_frame,
            spec.loop_start_frame - crossfade_frames,
            spec.loop_start_frame,
        ),
        LoopBoundaryMode::PostRollWrap => (
            spec.loop_end_frame,
            spec.loop_end_frame + crossfade_frames,
            spec.loop_start_frame,
            spec.loop_start_frame + crossfade_frames,
        ),
        LoopBoundaryMode::CenteredSymmetry => (
            spec.loop_end_frame - required_pre,
            spec.loop_end_frame + required_post,
            spec.loop_start_frame - required_pre,
            spec.loop_start_frame + required_post,
        ),
    };
    let snap_radius = match spec.zero_cross_policy {
        LoopZeroCrossPolicy::Disabled => 0,
        LoopZeroCrossPolicy::PreferNearest | LoopZeroCrossPolicy::StrictZeroCross => {
            spec.max_zero_cross_search_frames
        }
    };
    Ok(LoopBoundaryPlan {
        region_id: spec.region_id,
        loop_length_frames: loop_length,
        crossfade_frames,
        clamped,
        effective_out_start_frame: out_start,
        effective_out_end_frame: out_end,
        effective_in_start_frame: in_start,
        effective_in_end_frame: in_end,
        available_pre_handle_frames: pre_handle,
        available_post_handle_frames: post_handle,
        required_pre_handle_frames: required_pre,
        required_post_handle_frames: required_post,
        curve: spec.curve,
        boundary_mode: spec.boundary_mode,
        zero_cross_policy: spec.zero_cross_policy,
        snap_radius_frames: snap_radius,
    })
}

pub fn validate_and_plan(
    spec: &LoopBoundaryRegionSpec,
) -> Result<LoopBoundaryPlan, LoopBoundaryError> {
    let (loop_length, pre_handle, post_handle) = validate_common_bounds(spec)?;
    if spec.crossfade_frames < MIN_CROSSFADE_FRAMES {
        return Err(LoopBoundaryError::CrossfadeTooShort {
            frames: spec.crossfade_frames,
            min_frames: MIN_CROSSFADE_FRAMES,
        });
    }
    let half_loop = loop_length / 2;
    if spec.crossfade_frames > half_loop {
        return Err(LoopBoundaryError::CrossfadeExceedsHalfLoop {
            frames: spec.crossfade_frames,
            max_frames: half_loop,
        });
    }
    build_plan(
        spec,
        loop_length,
        spec.crossfade_frames,
        false,
        pre_handle,
        post_handle,
    )
}

pub fn plan_with_clamp(
    spec: &LoopBoundaryRegionSpec,
) -> Result<LoopBoundaryPlan, LoopBoundaryError> {
    let (loop_length, pre_handle, post_handle) = validate_common_bounds(spec)?;
    let half_loop = loop_length / 2;
    let max_allowed =
        max_allowed_crossfade_for_handles(spec.boundary_mode, half_loop, pre_handle, post_handle);
    if max_allowed < MIN_CROSSFADE_FRAMES {
        let (required_pre, required_post) =
            required_handles_for_mode(spec.boundary_mode, MIN_CROSSFADE_FRAMES);
        if pre_handle < required_pre {
            return Err(LoopBoundaryError::InsufficientPreHandle {
                required: required_pre,
                available: pre_handle,
            });
        }
        return Err(LoopBoundaryError::InsufficientPostHandle {
            required: required_post,
            available: post_handle,
        });
    }
    let clamped_frames = spec
        .crossfade_frames
        .clamp(MIN_CROSSFADE_FRAMES, max_allowed);
    let was_clamped = clamped_frames != spec.crossfade_frames;
    build_plan(
        spec,
        loop_length,
        clamped_frames,
        was_clamped,
        pre_handle,
        post_handle,
    )
}

pub fn evaluate_fade_gains(
    curve: LoopCrossfadeCurve,
    progress: f64,
) -> Result<LoopFadeGains, LoopBoundaryError> {
    if !progress.is_finite() || !(0.0..=1.0).contains(&progress) {
        return Err(LoopBoundaryError::InvalidProgress);
    }
    let gains = match curve {
        LoopCrossfadeCurve::EqualPower => {
            let theta = progress * FRAC_PI_2;
            LoopFadeGains {
                fade_out_gain: theta.cos(),
                fade_in_gain: theta.sin(),
            }
        }
        LoopCrossfadeCurve::Linear => LoopFadeGains {
            fade_out_gain: 1.0 - progress,
            fade_in_gain: progress,
        },
        LoopCrossfadeCurve::SCurve => {
            let smooth = progress * progress * (3.0 - 2.0 * progress);
            LoopFadeGains {
                fade_out_gain: 1.0 - smooth,
                fade_in_gain: smooth,
            }
        }
        LoopCrossfadeCurve::EqualGainCosine => {
            let half_cos = (progress * PI).cos();
            LoopFadeGains {
                fade_out_gain: 0.5 * (1.0 + half_cos),
                fade_in_gain: 0.5 * (1.0 - half_cos),
            }
        }
    };
    Ok(gains)
}

pub fn mix_loop_frame(
    outgoing: f64,
    incoming: f64,
    curve: LoopCrossfadeCurve,
    progress: f64,
) -> Result<f64, LoopBoundaryError> {
    if !outgoing.is_finite() || !incoming.is_finite() {
        return Err(LoopBoundaryError::NonFiniteSample);
    }
    let gains = evaluate_fade_gains(curve, progress)?;
    Ok(outgoing * gains.fade_out_gain + incoming * gains.fade_in_gain)
}

pub fn diagnose_curve(
    curve: LoopCrossfadeCurve,
    steps: usize,
) -> Result<LoopBoundaryDiagnostic, LoopBoundaryError> {
    let checked = steps.max(2);
    let mut energy_dev_max = 0.0_f64;
    let mut linear_dev_max = 0.0_f64;
    let denom = (checked - 1) as f64;
    for idx in 0..checked {
        let t = (idx as f64) / denom;
        let gains = evaluate_fade_gains(curve, t)?;
        let e_dev = (gains.sum_energy() - 1.0).abs();
        let l_dev = (gains.sum_linear() - 1.0).abs();
        if e_dev > energy_dev_max {
            energy_dev_max = e_dev;
        }
        if l_dev > linear_dev_max {
            linear_dev_max = l_dev;
        }
    }
    let start_gains = evaluate_fade_gains(curve, 0.0)?;
    let end_gains = evaluate_fade_gains(curve, 1.0)?;
    let endpoints_ok = (start_gains.fade_out_gain - 1.0).abs() <= ENDPOINT_TOLERANCE
        && start_gains.fade_in_gain.abs() <= ENDPOINT_TOLERANCE
        && end_gains.fade_out_gain.abs() <= ENDPOINT_TOLERANCE
        && (end_gains.fade_in_gain - 1.0).abs() <= ENDPOINT_TOLERANCE;
    let curve_ok = match curve {
        LoopCrossfadeCurve::EqualPower => energy_dev_max <= ENERGY_SEAM_TOLERANCE,
        LoopCrossfadeCurve::Linear
        | LoopCrossfadeCurve::SCurve
        | LoopCrossfadeCurve::EqualGainCosine => linear_dev_max <= LINEAR_SEAM_TOLERANCE,
    };
    Ok(LoopBoundaryDiagnostic {
        is_seamless: endpoints_ok && curve_ok,
        energy_deviation_max: energy_dev_max,
        linear_deviation_max: linear_dev_max,
        endpoint_fade_out_start: start_gains.fade_out_gain,
        endpoint_fade_in_end: end_gains.fade_in_gain,
        sample_points_checked: checked,
    })
}

pub fn find_nearest_zero_cross(
    samples: &[f64],
    target_index: usize,
    max_radius: usize,
    policy: LoopZeroCrossPolicy,
) -> Result<Option<usize>, LoopBoundaryError> {
    if samples.is_empty() {
        return Err(LoopBoundaryError::EmptySampleWindow);
    }
    if (max_radius as u64) > MAX_ZERO_CROSS_SEARCH_LIMIT {
        return Err(LoopBoundaryError::ZeroCrossSearchOverflow {
            radius: max_radius as u64,
            limit: MAX_ZERO_CROSS_SEARCH_LIMIT,
        });
    }
    for sample in samples {
        if !sample.is_finite() {
            return Err(LoopBoundaryError::NonFiniteSample);
        }
    }
    let clamped_target = target_index.min(samples.len() - 1);
    if matches!(policy, LoopZeroCrossPolicy::Disabled) {
        return Ok(Some(clamped_target));
    }
    let start = clamped_target.saturating_sub(max_radius);
    let end = clamped_target
        .saturating_add(max_radius)
        .min(samples.len() - 1);
    let mut best: Option<(usize, usize)> = None;
    if samples[clamped_target] == 0.0 {
        return Ok(Some(clamped_target));
    }
    for idx in start..end {
        let a = samples[idx];
        let b = samples[idx + 1];
        let crossed = a == 0.0 || b == 0.0 || (a < 0.0 && b > 0.0) || (a > 0.0 && b < 0.0);
        if crossed {
            let candidate = if a.abs() <= b.abs() { idx } else { idx + 1 };
            let distance = candidate.abs_diff(clamped_target);
            if distance <= max_radius {
                let replace = match best {
                    None => true,
                    Some((_, best_dist)) => distance < best_dist,
                };
                if replace {
                    best = Some((candidate, distance));
                }
            }
        }
    }
    match (best, policy) {
        (Some((idx, _)), _) => Ok(Some(idx)),
        (None, LoopZeroCrossPolicy::PreferNearest) => Ok(None),
        (None, LoopZeroCrossPolicy::StrictZeroCross) => Err(LoopBoundaryError::ZeroCrossNotFound {
            target_frame: clamped_target as u64,
            radius: max_radius as u64,
        }),
        (None, LoopZeroCrossPolicy::Disabled) => Ok(Some(clamped_target)),
    }
}

pub fn ms_to_frames(duration_ms: f64, sample_rate_hz: u32) -> Result<u64, LoopBoundaryError> {
    if sample_rate_hz < MIN_SAMPLE_RATE_HZ || sample_rate_hz > MAX_SAMPLE_RATE_HZ {
        return Err(LoopBoundaryError::InvalidSampleRate(sample_rate_hz));
    }
    if !duration_ms.is_finite() || duration_ms < 0.0 {
        return Err(LoopBoundaryError::InvalidDuration);
    }
    let frames = (duration_ms * (sample_rate_hz as f64) / 1_000.0).round();
    if !frames.is_finite() || frames < 0.0 || frames > (u64::MAX as f64) {
        return Err(LoopBoundaryError::InvalidDuration);
    }
    Ok(frames as u64)
}

pub fn frames_to_ms(frames: u64, sample_rate_hz: u32) -> Result<f64, LoopBoundaryError> {
    if sample_rate_hz < MIN_SAMPLE_RATE_HZ || sample_rate_hz > MAX_SAMPLE_RATE_HZ {
        return Err(LoopBoundaryError::InvalidSampleRate(sample_rate_hz));
    }
    Ok((frames as f64) * 1_000.0 / (sample_rate_hz as f64))
}

#[cfg(test)]
mod tests;
