use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::{FRAC_PI_2, PI};
use std::fmt;

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const MIN_SAMPLE_RATE: u32 = 8_000;
const MAX_SAMPLE_RATE: u32 = 384_000;
const MAX_CHANNELS: usize = 64;
const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 400.0;
const MIN_GAIN_DB: f64 = -24.0;
const MAX_GAIN_DB: f64 = 24.0;
const MIN_POWER_EXPONENT: f64 = 0.25;
const MAX_POWER_EXPONENT: f64 = 4.0;
const DENORMAL_GUARD: f64 = 1.0e-20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoopXfadeWrapError {
    InvalidSampleRate(u32),
    InvalidTempoBpm,
    InvalidChannelCount(usize),
    InvalidLoopRange {
        start_sample: u64,
        end_sample: u64,
    },
    LoopTooShort {
        loop_len: u64,
        required_min: u64,
    },
    ZeroCrossfadeLength,
    CrossfadeExceedsHalfLoop {
        xfade_len: u64,
        max_allowed: u64,
    },
    InsufficientPreRoll {
        available: u64,
        required: u64,
    },
    InsufficientPostRoll {
        available: u64,
        required: u64,
    },
    SourceTooShort {
        source_len: u64,
        required_end: u64,
    },
    InvalidCustomRatio,
    InvalidCurveExponent,
    InvalidGainCompensationDb,
    InvalidAlignmentGrid(u64),
    InvalidZeroCrossWindow(usize),
    ZeroCrossNotFound {
        target_sample: u64,
        search_radius: usize,
    },
    BufferLengthMismatch {
        expected: usize,
        actual: usize,
    },
    EmptyChannelBuffer,
    NonFiniteSampleValue,
    UnsupportedLoopCount(u64),
    InvalidPhaseValue,
    InvalidLutPointCount(usize),
    InvalidDurationValue,
    DuplicatePlanId(u64),
    DuplicatePlanLabel,
    EmptyPlanLabel,
}

impl LoopXfadeWrapError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate(_) => "采样率超出允许范围（8000 至 384000 Hz）",
            Self::InvalidTempoBpm => "速度 BPM 非法或超出允许范围（20.0 至 400.0）",
            Self::InvalidChannelCount(_) => "声道数超出允许范围（1 至 64）",
            Self::InvalidLoopRange { .. } => "循环选区起始采样必须严格小于结束采样",
            Self::LoopTooShort { .. } => "循环选区长度不足以容纳交叉淡化窗口",
            Self::ZeroCrossfadeLength => "交叉淡化采样长度必须大于零",
            Self::CrossfadeExceedsHalfLoop { .. } => "交叉淡化长度超出循环选区长度一半上限",
            Self::InsufficientPreRoll { .. } => "循环起点前置可用采样不足",
            Self::InsufficientPostRoll { .. } => "循环终点后置可用采样不足",
            Self::SourceTooShort { .. } => "源音频总长度不足以覆盖循环回绕窗口",
            Self::InvalidCustomRatio => "自定义前置重叠比例非法（必须在 0.0 至 1.0 之间）",
            Self::InvalidCurveExponent => "自定义淡化曲线幂指数非法（必须在 0.25 至 4.0 之间）",
            Self::InvalidGainCompensationDb => "增益补偿分贝值非法（必须在 -24.0 至 24.0 dB 之间）",
            Self::InvalidAlignmentGrid(_) => "采样对齐网格步长必须大于零",
            Self::InvalidZeroCrossWindow(_) => "零交叉搜索窗口半径非法",
            Self::ZeroCrossNotFound { .. } => "指定搜索窗口内未检测到满足条件的零交叉点",
            Self::BufferLengthMismatch { .. } => "音频缓冲区长度与声道数不匹配",
            Self::EmptyChannelBuffer => "音频缓冲区不能为空",
            Self::NonFiniteSampleValue => "音频采样包含非有限数值（NaN 或无穷大）",
            Self::UnsupportedLoopCount(_) => "循环渲染次数必须大于零",
            Self::InvalidPhaseValue => "交叉淡化归一化相位非法（必须在 0.0 至 1.0 之间）",
            Self::InvalidLutPointCount(_) => "查找表采样点数必须至少为 2",
            Self::InvalidDurationValue => "时长参数非法（必须为非负有限数值）",
            Self::DuplicatePlanId(_) => "回绕计划标识已存在，禁止重复注册",
            Self::DuplicatePlanLabel => "回绕计划名称已存在，禁止重复注册",
            Self::EmptyPlanLabel => "回绕计划名称不能为空",
        }
    }
}

impl fmt::Display for LoopXfadeWrapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(rate) => write!(f, "{}：{}", self.message_zh(), rate),
            Self::InvalidChannelCount(ch) => write!(f, "{}：{}", self.message_zh(), ch),
            Self::InvalidLoopRange {
                start_sample,
                end_sample,
            } => write!(
                f,
                "{}（起 {}，止 {}）",
                self.message_zh(),
                start_sample,
                end_sample
            ),
            Self::LoopTooShort {
                loop_len,
                required_min,
            } => write!(
                f,
                "{}（当前 {}，最小需要 {}）",
                self.message_zh(),
                loop_len,
                required_min
            ),
            Self::CrossfadeExceedsHalfLoop {
                xfade_len,
                max_allowed,
            } => write!(
                f,
                "{}（当前 {}，上限 {}）",
                self.message_zh(),
                xfade_len,
                max_allowed
            ),
            Self::InsufficientPreRoll {
                available,
                required,
            } => write!(
                f,
                "{}（可用 {}，需要 {}）",
                self.message_zh(),
                available,
                required
            ),
            Self::InsufficientPostRoll {
                available,
                required,
            } => write!(
                f,
                "{}（可用 {}，需要 {}）",
                self.message_zh(),
                available,
                required
            ),
            Self::SourceTooShort {
                source_len,
                required_end,
            } => write!(
                f,
                "{}（总长 {}，需要至 {}）",
                self.message_zh(),
                source_len,
                required_end
            ),
            Self::InvalidAlignmentGrid(step) => write!(f, "{}：{}", self.message_zh(), step),
            Self::InvalidZeroCrossWindow(radius) => write!(f, "{}：{}", self.message_zh(), radius),
            Self::ZeroCrossNotFound {
                target_sample,
                search_radius,
            } => write!(
                f,
                "{}（目标 {}，半径 {}）",
                self.message_zh(),
                target_sample,
                search_radius
            ),
            Self::BufferLengthMismatch { expected, actual } => {
                write!(
                    f,
                    "{}（期望 {}，实际 {}）",
                    self.message_zh(),
                    expected,
                    actual
                )
            }
            Self::UnsupportedLoopCount(count) => write!(f, "{}：{}", self.message_zh(), count),
            Self::InvalidLutPointCount(count) => write!(f, "{}：{}", self.message_zh(), count),
            Self::DuplicatePlanId(id) => write!(f, "{}：{}", self.message_zh(), id),
            _ => f.write_str(self.message_zh()),
        }
    }
}

impl Error for LoopXfadeWrapError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WrapCrossfadeCurve {
    Linear,
    EqualPowerSineCosine,
    EqualPowerSqrt,
    EqualPowerSmoothStep,
    EqualGainCosine,
    CustomPowerLaw,
}

impl WrapCrossfadeCurve {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Linear => "线性等增益",
            Self::EqualPowerSineCosine => "等功率正弦余弦",
            Self::EqualPowerSqrt => "等功率平方根",
            Self::EqualPowerSmoothStep => "等功率平滑阶跃",
            Self::EqualGainCosine => "等增益余弦过渡",
            Self::CustomPowerLaw => "自定义幂律曲线",
        }
    }

    pub fn is_equal_power(&self) -> bool {
        matches!(
            self,
            Self::EqualPowerSineCosine | Self::EqualPowerSqrt | Self::EqualPowerSmoothStep
        )
    }
}

impl fmt::Display for WrapCrossfadeCurve {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WrapPlacementMode {
    PreRoll,
    PostRoll,
    Centered,
    CustomRatio,
}

impl WrapPlacementMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::PreRoll => "前置重叠",
            Self::PostRoll => "后置重叠",
            Self::Centered => "居中对称重叠",
            Self::CustomRatio => "自定义前后比例",
        }
    }
}

impl fmt::Display for WrapPlacementMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ZeroCrossSlope {
    Any,
    Rising,
    Falling,
}

impl ZeroCrossSlope {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Any => "任意斜率",
            Self::Rising => "上升沿过零",
            Self::Falling => "下降沿过零",
        }
    }
}

impl fmt::Display for ZeroCrossSlope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ZeroCrossPolicy {
    Disabled,
    SnapNearest,
    StrictRequire,
}

impl ZeroCrossPolicy {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Disabled => "关闭零交叉吸附",
            Self::SnapNearest => "吸附最近零交叉点",
            Self::StrictRequire => "严格要求零交叉点",
        }
    }
}

impl fmt::Display for ZeroCrossPolicy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LoopBoundaryAlignment {
    SampleExact,
    BlockAligned,
    GridStep,
}

impl LoopBoundaryAlignment {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::SampleExact => "采样点精确对齐",
            Self::BlockAligned => "音频块边界对齐",
            Self::GridStep => "自定义网格步长对齐",
        }
    }
}

impl fmt::Display for LoopBoundaryAlignment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OverflowHandlePolicy {
    StrictError,
    ClampToAvailable,
}

impl OverflowHandlePolicy {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::StrictError => "越界严格报错",
            Self::ClampToAvailable => "自动钳位至可用范围",
        }
    }
}

impl fmt::Display for OverflowHandlePolicy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LoopWrapPreset {
    SeamlessPad,
    TightDrumLoop,
    VocalPhrase,
    AmbientBed,
    SampleExactLinear,
}

impl LoopWrapPreset {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::SeamlessPad => "无缝铺底合成",
            Self::TightDrumLoop => "紧凑鼓组循环",
            Self::VocalPhrase => "人声乐句平滑",
            Self::AmbientBed => "环境氛围长淡化",
            Self::SampleExactLinear => "线性采样精确对齐",
        }
    }

    pub fn config(&self) -> LoopXfadeWrapConfig {
        match self {
            Self::SeamlessPad => LoopXfadeWrapConfig {
                sample_rate: 48_000,
                channel_count: 2,
                xfade_samples: 2_400,
                curve: WrapCrossfadeCurve::EqualPowerSineCosine,
                custom_power_exponent: 1.0,
                gain_compensation_db: 0.0,
                placement: WrapPlacementMode::Centered,
                custom_pre_ratio: 0.5,
                alignment: LoopBoundaryAlignment::SampleExact,
                alignment_step_samples: 1,
                zero_cross_policy: ZeroCrossPolicy::Disabled,
                zero_cross_slope: ZeroCrossSlope::Any,
                zero_cross_search_radius: 128,
                overflow_policy: OverflowHandlePolicy::ClampToAvailable,
                dc_guard_epsilon: DENORMAL_GUARD,
            },
            Self::TightDrumLoop => LoopXfadeWrapConfig {
                sample_rate: 48_000,
                channel_count: 2,
                xfade_samples: 256,
                curve: WrapCrossfadeCurve::EqualPowerSqrt,
                custom_power_exponent: 1.0,
                gain_compensation_db: 0.0,
                placement: WrapPlacementMode::PreRoll,
                custom_pre_ratio: 1.0,
                alignment: LoopBoundaryAlignment::SampleExact,
                alignment_step_samples: 1,
                zero_cross_policy: ZeroCrossPolicy::SnapNearest,
                zero_cross_slope: ZeroCrossSlope::Rising,
                zero_cross_search_radius: 64,
                overflow_policy: OverflowHandlePolicy::ClampToAvailable,
                dc_guard_epsilon: DENORMAL_GUARD,
            },
            Self::VocalPhrase => LoopXfadeWrapConfig {
                sample_rate: 48_000,
                channel_count: 1,
                xfade_samples: 1_024,
                curve: WrapCrossfadeCurve::EqualPowerSmoothStep,
                custom_power_exponent: 1.0,
                gain_compensation_db: 0.0,
                placement: WrapPlacementMode::Centered,
                custom_pre_ratio: 0.5,
                alignment: LoopBoundaryAlignment::BlockAligned,
                alignment_step_samples: 64,
                zero_cross_policy: ZeroCrossPolicy::SnapNearest,
                zero_cross_slope: ZeroCrossSlope::Any,
                zero_cross_search_radius: 256,
                overflow_policy: OverflowHandlePolicy::ClampToAvailable,
                dc_guard_epsilon: DENORMAL_GUARD,
            },
            Self::AmbientBed => LoopXfadeWrapConfig {
                sample_rate: 48_000,
                channel_count: 2,
                xfade_samples: 8_192,
                curve: WrapCrossfadeCurve::EqualPowerSineCosine,
                custom_power_exponent: 1.0,
                gain_compensation_db: 0.0,
                placement: WrapPlacementMode::PostRoll,
                custom_pre_ratio: 0.0,
                alignment: LoopBoundaryAlignment::GridStep,
                alignment_step_samples: 256,
                zero_cross_policy: ZeroCrossPolicy::Disabled,
                zero_cross_slope: ZeroCrossSlope::Any,
                zero_cross_search_radius: 256,
                overflow_policy: OverflowHandlePolicy::ClampToAvailable,
                dc_guard_epsilon: DENORMAL_GUARD,
            },
            Self::SampleExactLinear => LoopXfadeWrapConfig {
                sample_rate: 44_100,
                channel_count: 2,
                xfade_samples: 512,
                curve: WrapCrossfadeCurve::Linear,
                custom_power_exponent: 1.0,
                gain_compensation_db: 0.0,
                placement: WrapPlacementMode::Centered,
                custom_pre_ratio: 0.5,
                alignment: LoopBoundaryAlignment::SampleExact,
                alignment_step_samples: 1,
                zero_cross_policy: ZeroCrossPolicy::Disabled,
                zero_cross_slope: ZeroCrossSlope::Any,
                zero_cross_search_radius: 64,
                overflow_policy: OverflowHandlePolicy::StrictError,
                dc_guard_epsilon: DENORMAL_GUARD,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopRegionSamples {
    pub start_sample: u64,
    pub end_sample: u64,
    pub source_total_samples: u64,
}

impl LoopRegionSamples {
    pub fn len(&self) -> u64 {
        self.end_sample.saturating_sub(self.start_sample)
    }

    pub fn is_empty(&self) -> bool {
        self.end_sample <= self.start_sample
    }

    pub fn pre_roll_available(&self) -> u64 {
        self.start_sample
    }

    pub fn post_roll_available(&self) -> u64 {
        self.source_total_samples.saturating_sub(self.end_sample)
    }

    pub fn validate(&self) -> Result<(), LoopXfadeWrapError> {
        if self.start_sample >= self.end_sample {
            return Err(LoopXfadeWrapError::InvalidLoopRange {
                start_sample: self.start_sample,
                end_sample: self.end_sample,
            });
        }
        if self.end_sample > self.source_total_samples {
            return Err(LoopXfadeWrapError::SourceTooShort {
                source_len: self.source_total_samples,
                required_end: self.end_sample,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoopXfadeWrapConfig {
    pub sample_rate: u32,
    pub channel_count: usize,
    pub xfade_samples: u64,
    pub curve: WrapCrossfadeCurve,
    pub custom_power_exponent: f64,
    pub gain_compensation_db: f64,
    pub placement: WrapPlacementMode,
    pub custom_pre_ratio: f64,
    pub alignment: LoopBoundaryAlignment,
    pub alignment_step_samples: u64,
    pub zero_cross_policy: ZeroCrossPolicy,
    pub zero_cross_slope: ZeroCrossSlope,
    pub zero_cross_search_radius: usize,
    pub overflow_policy: OverflowHandlePolicy,
    pub dc_guard_epsilon: f64,
}

impl LoopXfadeWrapConfig {
    pub fn default_music_loop() -> Self {
        LoopWrapPreset::SeamlessPad.config()
    }

    pub fn validate(&self) -> Result<(), LoopXfadeWrapError> {
        if self.sample_rate < MIN_SAMPLE_RATE || self.sample_rate > MAX_SAMPLE_RATE {
            return Err(LoopXfadeWrapError::InvalidSampleRate(self.sample_rate));
        }
        if self.channel_count == 0 || self.channel_count > MAX_CHANNELS {
            return Err(LoopXfadeWrapError::InvalidChannelCount(self.channel_count));
        }
        if self.xfade_samples == 0 {
            return Err(LoopXfadeWrapError::ZeroCrossfadeLength);
        }
        if !self.custom_power_exponent.is_finite()
            || self.custom_power_exponent < MIN_POWER_EXPONENT
            || self.custom_power_exponent > MAX_POWER_EXPONENT
        {
            return Err(LoopXfadeWrapError::InvalidCurveExponent);
        }
        if !self.gain_compensation_db.is_finite()
            || self.gain_compensation_db < MIN_GAIN_DB
            || self.gain_compensation_db > MAX_GAIN_DB
        {
            return Err(LoopXfadeWrapError::InvalidGainCompensationDb);
        }
        if !self.custom_pre_ratio.is_finite()
            || self.custom_pre_ratio < 0.0
            || self.custom_pre_ratio > 1.0
        {
            return Err(LoopXfadeWrapError::InvalidCustomRatio);
        }
        if self.alignment != LoopBoundaryAlignment::SampleExact && self.alignment_step_samples == 0
        {
            return Err(LoopXfadeWrapError::InvalidAlignmentGrid(
                self.alignment_step_samples,
            ));
        }
        if self.zero_cross_policy != ZeroCrossPolicy::Disabled && self.zero_cross_search_radius == 0
        {
            return Err(LoopXfadeWrapError::InvalidZeroCrossWindow(
                self.zero_cross_search_radius,
            ));
        }
        if !self.dc_guard_epsilon.is_finite() || self.dc_guard_epsilon < 0.0 {
            return Err(LoopXfadeWrapError::InvalidDurationValue);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WrapWeightPair {
    pub fade_out: f64,
    pub fade_in: f64,
    pub power_sum: f64,
    pub linear_sum: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedWrapWindow {
    pub aligned_start: u64,
    pub aligned_end: u64,
    pub loop_len: u64,
    pub xfade_len: u64,
    pub pre_len: u64,
    pub post_len: u64,
    pub tail_source_start: u64,
    pub tail_source_end: u64,
    pub head_source_start: u64,
    pub head_source_end: u64,
    pub clamped: bool,
    pub start_zero_cross_delta: i64,
    pub end_zero_cross_delta: i64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZeroCrossCandidate {
    pub sample_index: u64,
    pub delta_from_target: i64,
    pub slope: ZeroCrossSlope,
    pub energy_metric: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WrapEnergyAudit {
    pub point_count: usize,
    pub max_power_error_db: f64,
    pub min_power_sum: f64,
    pub max_power_sum: f64,
    pub min_linear_sum: f64,
    pub max_linear_sum: f64,
    pub monotonic_ok: bool,
    pub digest_fnv1a64: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WrapRenderStats {
    pub loop_count: u64,
    pub total_frames: usize,
    pub channel_count: usize,
    pub peak_abs: f64,
    pub rms: f64,
    pub seam_max_step: f64,
    pub xfade_frames_applied: usize,
    pub digest_fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrapPlanSummary {
    pub region_id: u64,
    pub label: String,
    pub window: ResolvedWrapWindow,
    pub curve: WrapCrossfadeCurve,
    pub placement: WrapPlacementMode,
    pub digest_fnv1a64: u64,
}

#[derive(Debug, Default, Clone)]
pub struct LoopRegionWrapPlanner {
    plans: BTreeMap<u64, WrapPlanSummary>,
    labels: BTreeSet<String>,
}

impl LoopRegionWrapPlanner {
    pub fn new() -> Self {
        Self {
            plans: BTreeMap::new(),
            labels: BTreeSet::new(),
        }
    }

    pub fn register_plan(
        &mut self,
        region_id: u64,
        label: String,
        region: LoopRegionSamples,
        config: &LoopXfadeWrapConfig,
        guide_mono: Option<&[f64]>,
    ) -> Result<WrapPlanSummary, LoopXfadeWrapError> {
        if label.trim().is_empty() {
            return Err(LoopXfadeWrapError::EmptyPlanLabel);
        }
        if self.plans.contains_key(&region_id) {
            return Err(LoopXfadeWrapError::DuplicatePlanId(region_id));
        }
        if self.labels.contains(&label) {
            return Err(LoopXfadeWrapError::DuplicatePlanLabel);
        }
        let window = resolve_wrap_window(region, config, guide_mono)?;
        let digest =
            compute_plan_digest(region_id, &label, &window, config.curve, config.placement);
        let summary = WrapPlanSummary {
            region_id,
            label: label.clone(),
            window,
            curve: config.curve,
            placement: config.placement,
            digest_fnv1a64: digest,
        };
        self.labels.insert(label);
        self.plans.insert(region_id, summary.clone());
        Ok(summary)
    }

    pub fn remove_plan(&mut self, region_id: u64) -> Option<WrapPlanSummary> {
        let removed = self.plans.remove(&region_id)?;
        self.labels.remove(&removed.label);
        Some(removed)
    }

    pub fn get_plan(&self, region_id: u64) -> Option<&WrapPlanSummary> {
        self.plans.get(&region_id)
    }

    pub fn all_plans(&self) -> Vec<&WrapPlanSummary> {
        self.plans.values().collect()
    }

    pub fn count(&self) -> usize {
        self.plans.len()
    }

    pub fn total_xfade_samples(&self) -> u64 {
        self.plans
            .values()
            .fold(0_u64, |acc, p| acc.saturating_add(p.window.xfade_len))
    }

    pub fn audit_counts_by_curve(&self) -> BTreeMap<&'static str, usize> {
        let mut counts = BTreeMap::new();
        for plan in self.plans.values() {
            let entry = counts.entry(plan.curve.label_zh()).or_insert(0_usize);
            *entry = entry.saturating_add(1);
        }
        counts
    }

    pub fn planner_digest(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        for plan in self.plans.values() {
            hash = fnv1a_update_u64(hash, plan.digest_fnv1a64);
        }
        hash
    }
}

fn sanitize_f64(value: f64, epsilon: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    if value.abs() < epsilon || value == 0.0 {
        0.0
    } else {
        value
    }
}

fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

fn fnv1a_update_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv1a_update_u64(hash: u64, value: u64) -> u64 {
    fnv1a_update_bytes(hash, &value.to_le_bytes())
}

fn fnv1a_update_f64(hash: u64, value: f64) -> u64 {
    let cleaned = if value == 0.0 { 0.0 } else { value };
    fnv1a_update_bytes(hash, &cleaned.to_bits().to_le_bytes())
}

fn compute_plan_digest(
    region_id: u64,
    label: &str,
    window: &ResolvedWrapWindow,
    curve: WrapCrossfadeCurve,
    placement: WrapPlacementMode,
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    hash = fnv1a_update_u64(hash, region_id);
    hash = fnv1a_update_bytes(hash, label.as_bytes());
    hash = fnv1a_update_u64(hash, window.aligned_start);
    hash = fnv1a_update_u64(hash, window.aligned_end);
    hash = fnv1a_update_u64(hash, window.xfade_len);
    hash = fnv1a_update_u64(hash, window.pre_len);
    hash = fnv1a_update_u64(hash, window.post_len);
    hash = fnv1a_update_bytes(hash, curve.label_zh().as_bytes());
    hash = fnv1a_update_bytes(hash, placement.label_zh().as_bytes());
    hash
}

pub fn align_sample_to_grid(
    sample: u64,
    step: u64,
    max_sample: u64,
) -> Result<u64, LoopXfadeWrapError> {
    if step == 0 {
        return Err(LoopXfadeWrapError::InvalidAlignmentGrid(step));
    }
    let rem = sample % step;
    let rounded = if rem.saturating_mul(2) >= step {
        sample.saturating_add(step - rem)
    } else {
        sample.saturating_sub(rem)
    };
    Ok(rounded.min(max_sample))
}

pub fn align_loop_region(
    region: LoopRegionSamples,
    alignment: LoopBoundaryAlignment,
    step: u64,
) -> Result<LoopRegionSamples, LoopXfadeWrapError> {
    region.validate()?;
    match alignment {
        LoopBoundaryAlignment::SampleExact => Ok(region),
        LoopBoundaryAlignment::BlockAligned | LoopBoundaryAlignment::GridStep => {
            if step == 0 {
                return Err(LoopXfadeWrapError::InvalidAlignmentGrid(step));
            }
            let aligned_start =
                align_sample_to_grid(region.start_sample, step, region.source_total_samples)?;
            let mut aligned_end =
                align_sample_to_grid(region.end_sample, step, region.source_total_samples)?;
            if aligned_end <= aligned_start {
                let candidate = aligned_start.saturating_add(step);
                if candidate <= region.source_total_samples {
                    aligned_end = candidate;
                } else {
                    aligned_end = region.end_sample;
                }
            }
            let aligned = LoopRegionSamples {
                start_sample: aligned_start,
                end_sample: aligned_end,
                source_total_samples: region.source_total_samples,
            };
            aligned.validate()?;
            Ok(aligned)
        }
    }
}

pub fn evaluate_wrap_weights(
    curve: WrapCrossfadeCurve,
    phase: f64,
    custom_power_exponent: f64,
    gain_compensation_db: f64,
) -> Result<WrapWeightPair, LoopXfadeWrapError> {
    if !phase.is_finite() || phase < 0.0 || phase > 1.0 {
        return Err(LoopXfadeWrapError::InvalidPhaseValue);
    }
    if !custom_power_exponent.is_finite()
        || custom_power_exponent < MIN_POWER_EXPONENT
        || custom_power_exponent > MAX_POWER_EXPONENT
    {
        return Err(LoopXfadeWrapError::InvalidCurveExponent);
    }
    if !gain_compensation_db.is_finite()
        || gain_compensation_db < MIN_GAIN_DB
        || gain_compensation_db > MAX_GAIN_DB
    {
        return Err(LoopXfadeWrapError::InvalidGainCompensationDb);
    }
    let t = phase.clamp(0.0, 1.0);
    let (raw_out, raw_in) = match curve {
        WrapCrossfadeCurve::Linear => (1.0 - t, t),
        WrapCrossfadeCurve::EqualPowerSineCosine => {
            let angle = t * FRAC_PI_2;
            (angle.cos(), angle.sin())
        }
        WrapCrossfadeCurve::EqualPowerSqrt => ((1.0 - t).sqrt(), t.sqrt()),
        WrapCrossfadeCurve::EqualPowerSmoothStep => {
            let s = t * t * (3.0 - 2.0 * t);
            ((1.0 - s).sqrt(), s.sqrt())
        }
        WrapCrossfadeCurve::EqualGainCosine => {
            let fade_in = 0.5 * (1.0 - (t * PI).cos());
            (1.0 - fade_in, fade_in)
        }
        WrapCrossfadeCurve::CustomPowerLaw => (
            (1.0 - t).powf(custom_power_exponent),
            t.powf(custom_power_exponent),
        ),
    };
    let comp = db_to_linear(gain_compensation_db);
    let fade_out = sanitize_f64(raw_out * comp, DENORMAL_GUARD);
    let fade_in = sanitize_f64(raw_in * comp, DENORMAL_GUARD);
    let power_sum = fade_out * fade_out + fade_in * fade_in;
    let linear_sum = fade_out + fade_in;
    Ok(WrapWeightPair {
        fade_out,
        fade_in,
        power_sum,
        linear_sum,
    })
}

pub fn sample_wrap_weight_lut(
    curve: WrapCrossfadeCurve,
    point_count: usize,
    custom_power_exponent: f64,
    gain_compensation_db: f64,
) -> Result<Vec<WrapWeightPair>, LoopXfadeWrapError> {
    if point_count < 2 {
        return Err(LoopXfadeWrapError::InvalidLutPointCount(point_count));
    }
    let denom = (point_count - 1) as f64;
    let mut lut = Vec::with_capacity(point_count);
    for idx in 0..point_count {
        let phase = idx as f64 / denom;
        lut.push(evaluate_wrap_weights(
            curve,
            phase,
            custom_power_exponent,
            gain_compensation_db,
        )?);
    }
    Ok(lut)
}

pub fn audit_wrap_curve_energy(
    curve: WrapCrossfadeCurve,
    point_count: usize,
    custom_power_exponent: f64,
    gain_compensation_db: f64,
) -> Result<WrapEnergyAudit, LoopXfadeWrapError> {
    let lut = sample_wrap_weight_lut(
        curve,
        point_count,
        custom_power_exponent,
        gain_compensation_db,
    )?;
    let mut min_power_sum = f64::INFINITY;
    let mut max_power_sum = f64::NEG_INFINITY;
    let mut min_linear_sum = f64::INFINITY;
    let mut max_linear_sum = f64::NEG_INFINITY;
    let mut max_power_error_db = 0.0_f64;
    let mut monotonic_ok = true;
    let mut prev_out = f64::INFINITY;
    let mut prev_in = f64::NEG_INFINITY;
    let mut hash = FNV_OFFSET_BASIS;

    for pair in &lut {
        if pair.power_sum < min_power_sum {
            min_power_sum = pair.power_sum;
        }
        if pair.power_sum > max_power_sum {
            max_power_sum = pair.power_sum;
        }
        if pair.linear_sum < min_linear_sum {
            min_linear_sum = pair.linear_sum;
        }
        if pair.linear_sum > max_linear_sum {
            max_linear_sum = pair.linear_sum;
        }
        let safe_power = pair.power_sum.max(1.0e-12);
        let err_db = (10.0 * safe_power.log10()).abs();
        if err_db > max_power_error_db {
            max_power_error_db = err_db;
        }
        if pair.fade_out > prev_out + 1.0e-12 || pair.fade_in < prev_in - 1.0e-12 {
            monotonic_ok = false;
        }
        prev_out = pair.fade_out;
        prev_in = pair.fade_in;
        hash = fnv1a_update_f64(hash, pair.fade_out);
        hash = fnv1a_update_f64(hash, pair.fade_in);
    }

    Ok(WrapEnergyAudit {
        point_count,
        max_power_error_db,
        min_power_sum,
        max_power_sum,
        min_linear_sum,
        max_linear_sum,
        monotonic_ok,
        digest_fnv1a64: hash,
    })
}

fn matches_slope(prev: f64, curr: f64, required: ZeroCrossSlope) -> bool {
    match required {
        ZeroCrossSlope::Any => (prev <= 0.0 && curr >= 0.0) || (prev >= 0.0 && curr <= 0.0),
        ZeroCrossSlope::Rising => prev <= 0.0 && curr >= 0.0 && curr > prev,
        ZeroCrossSlope::Falling => prev >= 0.0 && curr <= 0.0 && curr < prev,
    }
}

fn classify_slope(prev: f64, curr: f64) -> ZeroCrossSlope {
    if curr > prev {
        ZeroCrossSlope::Rising
    } else if curr < prev {
        ZeroCrossSlope::Falling
    } else {
        ZeroCrossSlope::Any
    }
}

pub fn find_nearest_zero_cross(
    mono_samples: &[f64],
    target_index: u64,
    search_radius: usize,
    slope: ZeroCrossSlope,
) -> Result<Option<ZeroCrossCandidate>, LoopXfadeWrapError> {
    if mono_samples.is_empty() {
        return Err(LoopXfadeWrapError::EmptyChannelBuffer);
    }
    if search_radius == 0 {
        return Err(LoopXfadeWrapError::InvalidZeroCrossWindow(search_radius));
    }
    if mono_samples.len() < 2 {
        return Ok(None);
    }
    let clamped_target = (target_index as usize).min(mono_samples.len() - 1);
    let low = clamped_target.saturating_sub(search_radius).max(1);
    let high = clamped_target
        .saturating_add(search_radius)
        .min(mono_samples.len() - 1);

    let mut best: Option<ZeroCrossCandidate> = None;
    for idx in low..=high {
        let prev = mono_samples[idx - 1];
        let curr = mono_samples[idx];
        if !prev.is_finite() || !curr.is_finite() {
            return Err(LoopXfadeWrapError::NonFiniteSampleValue);
        }
        if !matches_slope(prev, curr, slope) {
            continue;
        }
        let chosen_idx = if prev.abs() <= curr.abs() {
            idx - 1
        } else {
            idx
        };
        let energy_metric = prev.abs().min(curr.abs());
        let delta = (chosen_idx as i64) - (target_index as i64);
        let candidate = ZeroCrossCandidate {
            sample_index: chosen_idx as u64,
            delta_from_target: delta,
            slope: classify_slope(prev, curr),
            energy_metric,
        };
        let replace = match best {
            None => true,
            Some(existing) => {
                let d_new = candidate.delta_from_target.unsigned_abs();
                let d_old = existing.delta_from_target.unsigned_abs();
                d_new < d_old
                    || (d_new == d_old && candidate.energy_metric < existing.energy_metric)
            }
        };
        if replace {
            best = Some(candidate);
        }
    }
    Ok(best)
}

fn split_pre_post(
    xfade_len: u64,
    placement: WrapPlacementMode,
    custom_pre_ratio: f64,
) -> (u64, u64) {
    match placement {
        WrapPlacementMode::PreRoll => (xfade_len, 0),
        WrapPlacementMode::PostRoll => (0, xfade_len),
        WrapPlacementMode::Centered => {
            let pre = xfade_len / 2;
            (pre, xfade_len - pre)
        }
        WrapPlacementMode::CustomRatio => {
            let pre = ((xfade_len as f64) * custom_pre_ratio).round() as u64;
            let bounded_pre = pre.min(xfade_len);
            (bounded_pre, xfade_len - bounded_pre)
        }
    }
}

pub fn resolve_wrap_window(
    region: LoopRegionSamples,
    config: &LoopXfadeWrapConfig,
    guide_mono: Option<&[f64]>,
) -> Result<ResolvedWrapWindow, LoopXfadeWrapError> {
    config.validate()?;
    let mut aligned = align_loop_region(region, config.alignment, config.alignment_step_samples)?;
    let mut start_delta = 0_i64;
    let mut end_delta = 0_i64;

    if config.zero_cross_policy != ZeroCrossPolicy::Disabled {
        if let Some(mono) = guide_mono {
            let start_cand = find_nearest_zero_cross(
                mono,
                aligned.start_sample,
                config.zero_cross_search_radius,
                config.zero_cross_slope,
            )?;
            let end_cand = find_nearest_zero_cross(
                mono,
                aligned.end_sample,
                config.zero_cross_search_radius,
                config.zero_cross_slope,
            )?;

            match start_cand {
                Some(cand) => {
                    start_delta = cand.delta_from_target;
                    aligned.start_sample = cand.sample_index.min(aligned.source_total_samples);
                }
                None if config.zero_cross_policy == ZeroCrossPolicy::StrictRequire => {
                    return Err(LoopXfadeWrapError::ZeroCrossNotFound {
                        target_sample: aligned.start_sample,
                        search_radius: config.zero_cross_search_radius,
                    });
                }
                None => {}
            }
            match end_cand {
                Some(cand) => {
                    end_delta = cand.delta_from_target;
                    aligned.end_sample = cand.sample_index.min(aligned.source_total_samples);
                }
                None if config.zero_cross_policy == ZeroCrossPolicy::StrictRequire => {
                    return Err(LoopXfadeWrapError::ZeroCrossNotFound {
                        target_sample: aligned.end_sample,
                        search_radius: config.zero_cross_search_radius,
                    });
                }
                None => {}
            }
            aligned.validate()?;
        }
    }

    let loop_len = aligned.len();
    let max_xfade = loop_len / 2;
    if max_xfade == 0 {
        return Err(LoopXfadeWrapError::LoopTooShort {
            loop_len,
            required_min: 2,
        });
    }

    let mut clamped = false;
    let mut xfade_len = config.xfade_samples;
    if xfade_len > max_xfade {
        match config.overflow_policy {
            OverflowHandlePolicy::StrictError => {
                return Err(LoopXfadeWrapError::CrossfadeExceedsHalfLoop {
                    xfade_len,
                    max_allowed: max_xfade,
                });
            }
            OverflowHandlePolicy::ClampToAvailable => {
                xfade_len = max_xfade;
                clamped = true;
            }
        }
    }

    let (mut pre_len, mut post_len) =
        split_pre_post(xfade_len, config.placement, config.custom_pre_ratio);
    let pre_avail = aligned.pre_roll_available();
    let post_avail = aligned.post_roll_available();

    if pre_len > pre_avail {
        match config.overflow_policy {
            OverflowHandlePolicy::StrictError => {
                return Err(LoopXfadeWrapError::InsufficientPreRoll {
                    available: pre_avail,
                    required: pre_len,
                });
            }
            OverflowHandlePolicy::ClampToAvailable => {
                let deficit = pre_len - pre_avail;
                pre_len = pre_avail;
                post_len = post_len.saturating_add(deficit).min(post_avail);
                xfade_len = pre_len.saturating_add(post_len).min(max_xfade);
                clamped = true;
            }
        }
    }

    if post_len > post_avail {
        match config.overflow_policy {
            OverflowHandlePolicy::StrictError => {
                return Err(LoopXfadeWrapError::InsufficientPostRoll {
                    available: post_avail,
                    required: post_len,
                });
            }
            OverflowHandlePolicy::ClampToAvailable => {
                let deficit = post_len - post_avail;
                post_len = post_avail;
                pre_len = pre_len.saturating_add(deficit).min(pre_avail);
                xfade_len = pre_len.saturating_add(post_len).min(max_xfade);
                clamped = true;
            }
        }
    }

    if xfade_len == 0 {
        return Err(LoopXfadeWrapError::ZeroCrossfadeLength);
    }
    if pre_len.saturating_add(post_len) > xfade_len {
        let excess = pre_len.saturating_add(post_len) - xfade_len;
        if post_len >= excess {
            post_len -= excess;
        } else {
            let rem = excess - post_len;
            post_len = 0;
            pre_len = pre_len.saturating_sub(rem);
        }
        clamped = true;
    }

    let tail_source_start = aligned.end_sample.saturating_sub(pre_len);
    let tail_source_end = aligned.end_sample.saturating_add(post_len);
    let head_source_start = aligned.start_sample.saturating_sub(pre_len);
    let head_source_end = aligned.start_sample.saturating_add(post_len);

    Ok(ResolvedWrapWindow {
        aligned_start: aligned.start_sample,
        aligned_end: aligned.end_sample,
        loop_len,
        xfade_len,
        pre_len,
        post_len,
        tail_source_start,
        tail_source_end,
        head_source_start,
        head_source_end,
        clamped,
        start_zero_cross_delta: start_delta,
        end_zero_cross_delta: end_delta,
    })
}

pub fn render_looped_interleaved(
    source_interleaved: &[f64],
    window: &ResolvedWrapWindow,
    config: &LoopXfadeWrapConfig,
    loop_count: u64,
) -> Result<(Vec<f64>, WrapRenderStats), LoopXfadeWrapError> {
    config.validate()?;
    if loop_count == 0 {
        return Err(LoopXfadeWrapError::UnsupportedLoopCount(loop_count));
    }
    let ch = config.channel_count;
    if source_interleaved.is_empty() {
        return Err(LoopXfadeWrapError::EmptyChannelBuffer);
    }
    if source_interleaved.len() % ch != 0 {
        return Err(LoopXfadeWrapError::BufferLengthMismatch {
            expected: (source_interleaved.len() / ch) * ch,
            actual: source_interleaved.len(),
        });
    }
    let source_frames = source_interleaved.len() / ch;
    let max_needed_frame = window
        .aligned_end
        .max(window.tail_source_end)
        .max(window.head_source_end) as usize;
    if max_needed_frame > source_frames {
        return Err(LoopXfadeWrapError::SourceTooShort {
            source_len: source_frames as u64,
            required_end: max_needed_frame as u64,
        });
    }
    for &sample in source_interleaved {
        if !sample.is_finite() {
            return Err(LoopXfadeWrapError::NonFiniteSampleValue);
        }
    }

    let loop_len = window.loop_len as usize;
    let xfade_len = window.xfade_len as usize;
    let start_frame = window.aligned_start as usize;
    let pre_len = window.pre_len as usize;
    let post_len = window.post_len as usize;
    let total_frames = loop_len.saturating_mul(loop_count as usize);
    let mut output = vec![0.0_f64; total_frames.saturating_mul(ch)];

    let mut lut = Vec::with_capacity(xfade_len);
    if xfade_len == 1 {
        lut.push(evaluate_wrap_weights(
            config.curve,
            0.5,
            config.custom_power_exponent,
            config.gain_compensation_db,
        )?);
    } else {
        lut = sample_wrap_weight_lut(
            config.curve,
            xfade_len,
            config.custom_power_exponent,
            config.gain_compensation_db,
        )?;
    }

    let mut xfade_frames_applied = 0_usize;
    for pass in 0..(loop_count as usize) {
        let base_out = pass * loop_len;
        for frame in 0..loop_len {
            let src_frame = start_frame + frame;
            let dst_off = (base_out + frame) * ch;
            let src_off = src_frame * ch;
            output[dst_off..dst_off + ch]
                .copy_from_slice(&source_interleaved[src_off..src_off + ch]);
        }

        if pass > 0 && xfade_len > 0 {
            for k in 0..xfade_len {
                let weight = lut[k];
                let out_frame = if k < pre_len {
                    base_out.saturating_sub(pre_len) + k
                } else {
                    base_out + (k - pre_len)
                };
                if out_frame >= total_frames {
                    continue;
                }
                let tail_src_frame = (window.tail_source_start as usize) + k;
                let head_src_frame = (window.head_source_start as usize) + k;
                if tail_src_frame >= source_frames || head_src_frame >= source_frames {
                    continue;
                }
                for c in 0..ch {
                    let s_tail = source_interleaved[tail_src_frame * ch + c];
                    let s_head = source_interleaved[head_src_frame * ch + c];
                    let mixed = s_tail * weight.fade_out + s_head * weight.fade_in;
                    output[out_frame * ch + c] = sanitize_f64(mixed, config.dc_guard_epsilon);
                }
                xfade_frames_applied = xfade_frames_applied.saturating_add(1);
            }
        }
    }

    let mut peak_abs = 0.0_f64;
    let mut sum_sq = 0.0_f64;
    let mut hash = FNV_OFFSET_BASIS;
    for &sample in &output {
        let cleaned = sanitize_f64(sample, config.dc_guard_epsilon);
        let abs_v = cleaned.abs();
        if abs_v > peak_abs {
            peak_abs = abs_v;
        }
        sum_sq += cleaned * cleaned;
        hash = fnv1a_update_f64(hash, cleaned);
    }
    let rms = if output.is_empty() {
        0.0
    } else {
        (sum_sq / (output.len() as f64)).sqrt()
    };
    let seam_max_step = compute_seam_step_interleaved(&output, loop_len, ch, loop_count)?;

    let _ = post_len;
    Ok((
        output,
        WrapRenderStats {
            loop_count,
            total_frames,
            channel_count: ch,
            peak_abs,
            rms,
            seam_max_step,
            xfade_frames_applied,
            digest_fnv1a64: hash,
        },
    ))
}

pub fn compute_seam_step_interleaved(
    rendered_interleaved: &[f64],
    loop_len: usize,
    channel_count: usize,
    loop_count: u64,
) -> Result<f64, LoopXfadeWrapError> {
    if channel_count == 0 || channel_count > MAX_CHANNELS {
        return Err(LoopXfadeWrapError::InvalidChannelCount(channel_count));
    }
    if loop_count == 0 {
        return Err(LoopXfadeWrapError::UnsupportedLoopCount(loop_count));
    }
    if rendered_interleaved.is_empty() {
        return Err(LoopXfadeWrapError::EmptyChannelBuffer);
    }
    let expected = loop_len
        .saturating_mul(loop_count as usize)
        .saturating_mul(channel_count);
    if rendered_interleaved.len() != expected {
        return Err(LoopXfadeWrapError::BufferLengthMismatch {
            expected,
            actual: rendered_interleaved.len(),
        });
    }
    if loop_count < 2 || loop_len == 0 {
        return Ok(0.0);
    }
    let mut max_step = 0.0_f64;
    for pass in 1..(loop_count as usize) {
        let seam_frame = pass * loop_len;
        let prev_frame = seam_frame - 1;
        for c in 0..channel_count {
            let a = rendered_interleaved[prev_frame * channel_count + c];
            let b = rendered_interleaved[seam_frame * channel_count + c];
            let diff = (b - a).abs();
            if diff > max_step {
                max_step = diff;
            }
        }
    }
    Ok(max_step)
}

pub fn compute_bar_loop_samples(
    sample_rate: u32,
    bpm: f64,
    beats_per_bar: u32,
    bar_count: u32,
) -> Result<u64, LoopXfadeWrapError> {
    if sample_rate < MIN_SAMPLE_RATE || sample_rate > MAX_SAMPLE_RATE {
        return Err(LoopXfadeWrapError::InvalidSampleRate(sample_rate));
    }
    if !bpm.is_finite() || bpm < MIN_BPM || bpm > MAX_BPM {
        return Err(LoopXfadeWrapError::InvalidTempoBpm);
    }
    if beats_per_bar == 0 || bar_count == 0 {
        return Err(LoopXfadeWrapError::InvalidDurationValue);
    }
    let total_beats = (beats_per_bar as f64) * (bar_count as f64);
    let seconds = total_beats * (60.0 / bpm);
    let samples = (seconds * (sample_rate as f64)).round();
    if !samples.is_finite() || samples < 1.0 {
        return Err(LoopXfadeWrapError::InvalidDurationValue);
    }
    Ok(samples as u64)
}

pub fn ms_to_samples(sample_rate: u32, ms: f64) -> Result<u64, LoopXfadeWrapError> {
    if sample_rate < MIN_SAMPLE_RATE || sample_rate > MAX_SAMPLE_RATE {
        return Err(LoopXfadeWrapError::InvalidSampleRate(sample_rate));
    }
    if !ms.is_finite() || ms < 0.0 {
        return Err(LoopXfadeWrapError::InvalidDurationValue);
    }
    Ok(((sample_rate as f64) * (ms / 1000.0)).round() as u64)
}

pub fn samples_to_ms(sample_rate: u32, samples: u64) -> Result<f64, LoopXfadeWrapError> {
    if sample_rate < MIN_SAMPLE_RATE || sample_rate > MAX_SAMPLE_RATE {
        return Err(LoopXfadeWrapError::InvalidSampleRate(sample_rate));
    }
    Ok((samples as f64) * 1000.0 / (sample_rate as f64))
}

#[cfg(test)]
mod tests;
