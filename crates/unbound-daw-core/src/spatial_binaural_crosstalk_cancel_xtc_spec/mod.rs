use core::f64::consts::PI;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Complex64 {
    pub re: f64,
    pub im: f64,
}

impl Complex64 {
    pub fn zero() -> Self {
        Self { re: 0.0, im: 0.0 }
    }

    pub fn one() -> Self {
        Self { re: 1.0, im: 0.0 }
    }

    pub fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    pub fn from_polar(magnitude: f64, phase_rad: f64) -> Self {
        Self {
            re: magnitude * phase_rad.cos(),
            im: magnitude * phase_rad.sin(),
        }
    }

    pub fn conj(self) -> Self {
        Self {
            re: self.re,
            im: -self.im,
        }
    }

    pub fn norm_sq(self) -> f64 {
        self.re * self.re + self.im * self.im
    }

    pub fn norm(self) -> f64 {
        self.norm_sq().sqrt()
    }

    pub fn arg_rad(self) -> f64 {
        self.im.atan2(self.re)
    }

    pub fn add(self, rhs: Self) -> Self {
        Self {
            re: self.re + rhs.re,
            im: self.im + rhs.im,
        }
    }

    pub fn sub(self, rhs: Self) -> Self {
        Self {
            re: self.re - rhs.re,
            im: self.im - rhs.im,
        }
    }

    pub fn mul(self, rhs: Self) -> Self {
        Self {
            re: self.re * rhs.re - self.im * rhs.im,
            im: self.re * rhs.im + self.im * rhs.re,
        }
    }

    pub fn scale(self, factor: f64) -> Self {
        Self {
            re: self.re * factor,
            im: self.im * factor,
        }
    }

    pub fn div(self, rhs: Self) -> Option<Self> {
        let denom = rhs.norm_sq();
        if !denom.is_finite() || denom <= 1.0e-30 {
            return None;
        }
        Some(Self {
            re: (self.re * rhs.re + self.im * rhs.im) / denom,
            im: (self.im * rhs.re - self.re * rhs.im) / denom,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ComplexMat2 {
    pub m00: Complex64,
    pub m01: Complex64,
    pub m10: Complex64,
    pub m11: Complex64,
}

impl ComplexMat2 {
    pub fn zero() -> Self {
        Self::new(
            Complex64::zero(),
            Complex64::zero(),
            Complex64::zero(),
            Complex64::zero(),
        )
    }

    pub fn identity() -> Self {
        Self::new(
            Complex64::one(),
            Complex64::zero(),
            Complex64::zero(),
            Complex64::one(),
        )
    }

    pub fn new(m00: Complex64, m01: Complex64, m10: Complex64, m11: Complex64) -> Self {
        Self { m00, m01, m10, m11 }
    }

    pub fn add(self, rhs: Self) -> Self {
        Self::new(
            self.m00.add(rhs.m00),
            self.m01.add(rhs.m01),
            self.m10.add(rhs.m10),
            self.m11.add(rhs.m11),
        )
    }

    pub fn scale(self, factor: f64) -> Self {
        Self::new(
            self.m00.scale(factor),
            self.m01.scale(factor),
            self.m10.scale(factor),
            self.m11.scale(factor),
        )
    }

    pub fn mul(self, rhs: Self) -> Self {
        Self::new(
            self.m00.mul(rhs.m00).add(self.m01.mul(rhs.m10)),
            self.m00.mul(rhs.m01).add(self.m01.mul(rhs.m11)),
            self.m10.mul(rhs.m00).add(self.m11.mul(rhs.m10)),
            self.m10.mul(rhs.m01).add(self.m11.mul(rhs.m11)),
        )
    }

    pub fn conjugate_transpose(self) -> Self {
        Self::new(
            self.m00.conj(),
            self.m10.conj(),
            self.m01.conj(),
            self.m11.conj(),
        )
    }

    pub fn det(self) -> Complex64 {
        self.m00.mul(self.m11).sub(self.m01.mul(self.m10))
    }

    pub fn frobenius_norm_sq(self) -> f64 {
        self.m00.norm_sq() + self.m01.norm_sq() + self.m10.norm_sq() + self.m11.norm_sq()
    }

    pub fn frobenius_norm(self) -> f64 {
        self.frobenius_norm_sq().sqrt()
    }

    pub fn invert_2x2(self) -> Option<Self> {
        let determinant = self.det();
        Some(Self::new(
            self.m11.div(determinant)?,
            self.m01.scale(-1.0).div(determinant)?,
            self.m10.scale(-1.0).div(determinant)?,
            self.m00.div(determinant)?,
        ))
    }

    pub fn singular_values(self) -> (f64, f64) {
        let trace_gram = self.frobenius_norm_sq();
        let det_sq = self.det().norm_sq();
        let disc = (trace_gram * trace_gram - 4.0 * det_sq).max(0.0).sqrt();
        let lambda_max = 0.5 * (trace_gram + disc);
        let lambda_min = (0.5 * (trace_gram - disc)).max(0.0);
        (lambda_max.sqrt(), lambda_min.sqrt())
    }

    pub fn spectral_norm(self) -> f64 {
        self.singular_values().0
    }

    pub fn condition_number(self) -> f64 {
        let (sigma_max, sigma_min) = self.singular_values();
        if sigma_min <= 1.0e-12 {
            if sigma_max <= 1.0e-12 { 1.0 } else { 1.0e12 }
        } else {
            (sigma_max / sigma_min).min(1.0e12)
        }
    }

    pub fn max_entry_norm(self) -> f64 {
        self.m00
            .norm()
            .max(self.m01.norm())
            .max(self.m10.norm())
            .max(self.m11.norm())
    }

    pub fn blend_towards_identity(self, alpha: f64) -> Self {
        let clamped = alpha.clamp(0.0, 1.0);
        self.scale(1.0 - clamped)
            .add(Self::identity().scale(clamped))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum XtcSpecError {
    InvalidGeometry(String),
    InvalidAcousticModel(String),
    InvalidRegularization(String),
    InvalidGainClamp(String),
    InvalidHeadTracking(String),
    InvalidBypassConfig(String),
    InvalidFrequencyGrid(String),
    NumericalSingularity(String),
}

impl fmt::Display for XtcSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidGeometry(msg) => write!(f, "扬声器与听音几何参数无效：{}", msg),
            Self::InvalidAcousticModel(msg) => write!(f, "声学传递模型参数无效：{}", msg),
            Self::InvalidRegularization(msg) => write!(f, "Tikhonov 正则化参数无效：{}", msg),
            Self::InvalidGainClamp(msg) => write!(f, "动态增益上限与条件数阈值无效：{}", msg),
            Self::InvalidHeadTracking(msg) => write!(f, "头动偏心补偿参数无效：{}", msg),
            Self::InvalidBypassConfig(msg) => write!(f, "高低频平滑旁路配置无效：{}", msg),
            Self::InvalidFrequencyGrid(msg) => write!(f, "频域评估网格配置无效：{}", msg),
            Self::NumericalSingularity(msg) => write!(f, "逆滤波矩阵求解出现数值奇异：{}", msg),
        }
    }
}

impl std::error::Error for XtcSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpeakerLayoutPreset {
    StereoDipole10Deg,
    NearfieldDesktop30Deg,
    StandardTriangle60Deg,
    WideStage90Deg,
    Custom,
}

impl SpeakerLayoutPreset {
    pub fn default_span_deg(self) -> f64 {
        match self {
            Self::StereoDipole10Deg => 10.0,
            Self::NearfieldDesktop30Deg => 30.0,
            Self::StandardTriangle60Deg => 60.0,
            Self::WideStage90Deg => 90.0,
            Self::Custom => 45.0,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::StereoDipole10Deg => "立体声偶极子（10度窄张角）",
            Self::NearfieldDesktop30Deg => "近场桌面监听（30度）",
            Self::StandardTriangle60Deg => "标准等边三角（60度）",
            Self::WideStage90Deg => "宽声场监听（90度）",
            Self::Custom => "自定义扬声器张角",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HeadModelKind {
    FreeFieldPointEars,
    SphericalWoodworthShadow,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerGeometrySpec {
    pub preset: SpeakerLayoutPreset,
    pub total_span_deg: f64,
    pub listening_distance_m: f64,
    pub head_radius_m: f64,
    pub speed_of_sound_mps: f64,
    pub sample_rate_hz: u32,
    pub head_model: HeadModelKind,
    pub head_shadow_strength: f64,
    pub speaker_asymmetry_gain_db: f64,
}

impl SpeakerGeometrySpec {
    pub fn from_preset(preset: SpeakerLayoutPreset, listening_distance_m: f64) -> Self {
        Self {
            preset,
            total_span_deg: preset.default_span_deg(),
            listening_distance_m,
            head_radius_m: 0.0875,
            speed_of_sound_mps: 343.2,
            sample_rate_hz: 48_000,
            head_model: HeadModelKind::SphericalWoodworthShadow,
            head_shadow_strength: 0.65,
            speaker_asymmetry_gain_db: 0.0,
        }
    }

    pub fn validate(&self) -> Result<(), XtcSpecError> {
        check_range(
            self.total_span_deg,
            4.0,
            140.0,
            XtcSpecError::InvalidGeometry,
            "双扬声器总张角必须位于 4.0 至 140.0 度之间",
        )?;
        check_range(
            self.listening_distance_m,
            0.35,
            8.0,
            XtcSpecError::InvalidGeometry,
            "听音距离必须位于 0.35 至 8.0 米之间",
        )?;
        check_range(
            self.head_radius_m,
            0.06,
            0.12,
            XtcSpecError::InvalidGeometry,
            "头模半径必须位于 0.06 至 0.12 米之间",
        )?;
        ensure_cond(
            self.listening_distance_m > self.head_radius_m * 3.0,
            XtcSpecError::InvalidGeometry,
            "听音距离过近，必须大于三倍头模半径以避免近场奇异",
        )?;
        check_range(
            self.speed_of_sound_mps,
            300.0,
            380.0,
            XtcSpecError::InvalidAcousticModel,
            "声速必须位于 300.0 至 380.0 米每秒之间",
        )?;
        ensure_cond(
            matches!(
                self.sample_rate_hz,
                44_100 | 48_000 | 88_200 | 96_000 | 176_400 | 192_000
            ),
            XtcSpecError::InvalidAcousticModel,
            "采样率仅支持标准音频采样率 44100/48000/88200/96000/176400/192000 Hz",
        )?;
        check_range(
            self.head_shadow_strength,
            0.0,
            1.0,
            XtcSpecError::InvalidAcousticModel,
            "头部声影衰减强度系数必须位于 0.0 至 1.0 之间",
        )?;
        check_range(
            self.speaker_asymmetry_gain_db,
            -6.0,
            6.0,
            XtcSpecError::InvalidAcousticModel,
            "左右扬声器不对称增益偏差绝对值不得超过 6.0 dB",
        )
    }

    pub fn speaker_positions_xy(&self) -> ((f64, f64), (f64, f64)) {
        let half_rad = (self.total_span_deg * 0.5).to_radians();
        let x = self.listening_distance_m * half_rad.sin();
        let y = self.listening_distance_m * half_rad.cos();
        ((-x, y), (x, y))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EarSpeakerPaths {
    pub left_speaker_to_left_ear_m: f64,
    pub left_speaker_to_right_ear_m: f64,
    pub right_speaker_to_left_ear_m: f64,
    pub right_speaker_to_right_ear_m: f64,
    pub ipsilateral_delay_ms: f64,
    pub contralateral_delay_ms: f64,
    pub delta_path_left_m: f64,
    pub delta_path_right_m: f64,
    pub first_ringing_freq_hz: f64,
    pub sweet_spot_width_cm: f64,
    pub speaker_baseline_m: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OffAxisFallbackMode {
    HoldCompensated,
    SmoothBlendToStereo,
    BypassBeyondLimit,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeadPoseOffset {
    pub lateral_offset_m: f64,
    pub axial_offset_m: f64,
    pub yaw_deg: f64,
}

impl HeadPoseOffset {
    pub fn centered() -> Self {
        Self {
            lateral_offset_m: 0.0,
            axial_offset_m: 0.0,
            yaw_deg: 0.0,
        }
    }

    pub fn validate(&self) -> Result<(), XtcSpecError> {
        check_range(
            self.lateral_offset_m,
            -2.5,
            2.5,
            XtcSpecError::InvalidHeadTracking,
            "头部横向偏移量绝对值超出 2.5 米物理合理范围",
        )?;
        check_range(
            self.axial_offset_m,
            -2.5,
            2.5,
            XtcSpecError::InvalidHeadTracking,
            "头部前后轴向偏移量绝对值超出 2.5 米物理合理范围",
        )?;
        check_range(
            self.yaw_deg,
            -85.0,
            85.0,
            XtcSpecError::InvalidHeadTracking,
            "头部水平偏航角绝对值不得超过 85.0 度",
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HeadTrackingCompensationSpec {
    pub enabled: bool,
    pub max_lateral_offset_m: f64,
    pub max_axial_offset_m: f64,
    pub max_yaw_deg: f64,
    pub max_delay_slew_ms_per_sec: f64,
    pub fallback_mode: OffAxisFallbackMode,
    pub warning_offset_ratio: f64,
    pub bypass_blend_margin_m: f64,
}

impl HeadTrackingCompensationSpec {
    pub fn default_desktop() -> Self {
        Self {
            enabled: true,
            max_lateral_offset_m: 0.35,
            max_axial_offset_m: 0.45,
            max_yaw_deg: 35.0,
            max_delay_slew_ms_per_sec: 1.5,
            fallback_mode: OffAxisFallbackMode::SmoothBlendToStereo,
            warning_offset_ratio: 0.65,
            bypass_blend_margin_m: 0.15,
        }
    }

    pub fn validate(&self) -> Result<(), XtcSpecError> {
        check_range(
            self.max_lateral_offset_m,
            0.02,
            1.5,
            XtcSpecError::InvalidHeadTracking,
            "允许最大横向甜点偏移量必须位于 0.02 至 1.5 米之间",
        )?;
        check_range(
            self.max_axial_offset_m,
            0.05,
            2.0,
            XtcSpecError::InvalidHeadTracking,
            "允许最大轴向偏移量必须位于 0.05 至 2.0 米之间",
        )?;
        check_range(
            self.max_yaw_deg,
            5.0,
            75.0,
            XtcSpecError::InvalidHeadTracking,
            "允许最大头部偏航角必须位于 5.0 至 75.0 度之间",
        )?;
        check_range(
            self.max_delay_slew_ms_per_sec,
            0.05,
            20.0,
            XtcSpecError::InvalidHeadTracking,
            "延迟修正斜率上限必须位于 0.05 至 20.0 毫秒每秒之间",
        )?;
        ensure_cond(
            self.warning_offset_ratio.is_finite()
                && self.warning_offset_ratio > 0.1
                && self.warning_offset_ratio < 1.0,
            XtcSpecError::InvalidHeadTracking,
            "偏心告警比例阈值必须严格位于 0.1 至 1.0 之间",
        )?;
        check_range(
            self.bypass_blend_margin_m,
            0.02,
            1.0,
            XtcSpecError::InvalidHeadTracking,
            "越界平滑旁路过渡余量必须位于 0.02 至 1.0 米之间",
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OffsetCompensationStatus {
    NominalSweetSpot,
    ActiveCompensated,
    OffAxisDegraded,
    FallbackBypassed,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HeadDelayCompensation {
    pub status: OffsetCompensationStatus,
    pub left_speaker_trim_delay_ms: f64,
    pub right_speaker_trim_delay_ms: f64,
    pub left_speaker_trim_samples: f64,
    pub right_speaker_trim_samples: f64,
    pub left_speaker_trim_gain_db: f64,
    pub right_speaker_trim_gain_db: f64,
    pub effective_offset_ratio: f64,
    pub off_axis_bypass_mix: f64,
    pub requires_slew_limiting: bool,
    pub estimated_convergence_ms: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HeadMotionStepReport {
    pub delta_delay_left_ms: f64,
    pub delta_delay_right_ms: f64,
    pub applied_step_left_ms: f64,
    pub applied_step_right_ms: f64,
    pub slew_clamped: bool,
    pub remaining_delay_error_ms: f64,
    pub doppler_pitch_shift_cents: f64,
    pub target_status: OffsetCompensationStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RegularizationProfileKind {
    UniformBeta,
    BandWeightedBeta,
    AdaptiveConditionCoupled,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TikhonovRegularizationSpec {
    pub profile: RegularizationProfileKind,
    pub base_beta: f64,
    pub min_beta: f64,
    pub max_beta: f64,
    pub low_band_edge_hz: f64,
    pub high_band_edge_hz: f64,
    pub out_of_band_boost_factor: f64,
    pub target_condition_number: f64,
    pub adaptive_coupling_slope: f64,
}

impl TikhonovRegularizationSpec {
    pub fn default_balanced() -> Self {
        Self {
            profile: RegularizationProfileKind::AdaptiveConditionCoupled,
            base_beta: 0.025,
            min_beta: 0.002,
            max_beta: 0.85,
            low_band_edge_hz: 220.0,
            high_band_edge_hz: 5_500.0,
            out_of_band_boost_factor: 6.0,
            target_condition_number: 6.0,
            adaptive_coupling_slope: 0.015,
        }
    }

    pub fn validate(&self) -> Result<(), XtcSpecError> {
        check_range(
            self.min_beta,
            1.0e-6,
            1.0,
            XtcSpecError::InvalidRegularization,
            "正则化下界 min_beta 必须位于 1e-6 至 1.0 之间",
        )?;
        check_range(
            self.max_beta,
            self.min_beta,
            10.0,
            XtcSpecError::InvalidRegularization,
            "正则化上界 max_beta 必须不小于 min_beta 且不超过 10.0",
        )?;
        check_range(
            self.base_beta,
            self.min_beta,
            self.max_beta,
            XtcSpecError::InvalidRegularization,
            "基准正则化系数 base_beta 必须落在 [min_beta, max_beta] 区间内",
        )?;
        ensure_cond(
            self.low_band_edge_hz.is_finite()
                && self.high_band_edge_hz.is_finite()
                && self.low_band_edge_hz >= 40.0
                && self.high_band_edge_hz > self.low_band_edge_hz
                && self.high_band_edge_hz <= 16_000.0,
            XtcSpecError::InvalidRegularization,
            "正则化核心频段边界必须满足 40 Hz <= low_band_edge_hz < high_band_edge_hz <= 16000 Hz",
        )?;
        check_range(
            self.out_of_band_boost_factor,
            1.0,
            100.0,
            XtcSpecError::InvalidRegularization,
            "带外正则化增强倍率必须位于 1.0 至 100.0 之间",
        )?;
        check_range(
            self.target_condition_number,
            1.5,
            100.0,
            XtcSpecError::InvalidRegularization,
            "自适应目标条件数必须位于 1.5 至 100.0 之间",
        )?;
        check_range(
            self.adaptive_coupling_slope,
            0.0,
            2.0,
            XtcSpecError::InvalidRegularization,
            "自适应条件数耦合斜率必须位于 0.0 至 2.0 之间",
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConditionSeverity {
    Optimal,
    Elevated,
    Warning,
    Critical,
}

impl ConditionSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Optimal => "优良",
            Self::Elevated => "偏高",
            Self::Warning => "告警",
            Self::Critical => "严重奇异",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GainClampSpec {
    pub max_filter_gain_db: f64,
    pub soft_knee_db: f64,
    pub condition_warn_threshold: f64,
    pub condition_critical_threshold: f64,
    pub min_headroom_margin_db: f64,
    pub preserve_interaural_balance: bool,
}

impl GainClampSpec {
    pub fn default_studio() -> Self {
        Self {
            max_filter_gain_db: 12.0,
            soft_knee_db: 2.0,
            condition_warn_threshold: 8.0,
            condition_critical_threshold: 20.0,
            min_headroom_margin_db: 3.0,
            preserve_interaural_balance: true,
        }
    }

    pub fn validate(&self) -> Result<(), XtcSpecError> {
        check_range(
            self.max_filter_gain_db,
            1.0,
            24.0,
            XtcSpecError::InvalidGainClamp,
            "逆滤波器动态增益上限必须位于 1.0 至 24.0 dB 之间",
        )?;
        check_range(
            self.soft_knee_db,
            0.0,
            self.max_filter_gain_db * 0.5,
            XtcSpecError::InvalidGainClamp,
            "软拐点宽度必须非负且不超过增益上限的一半",
        )?;
        check_range(
            self.condition_warn_threshold,
            2.0,
            100.0,
            XtcSpecError::InvalidGainClamp,
            "条件数告警阈值必须位于 2.0 至 100.0 之间",
        )?;
        ensure_cond(
            self.condition_critical_threshold.is_finite()
                && self.condition_critical_threshold > self.condition_warn_threshold
                && self.condition_critical_threshold <= 500.0,
            XtcSpecError::InvalidGainClamp,
            "条件数严重阈值必须严格大于告警阈值且不超过 500.0",
        )?;
        check_range(
            self.min_headroom_margin_db,
            0.0,
            18.0,
            XtcSpecError::InvalidGainClamp,
            "输入余量安全边界必须位于 0.0 至 18.0 dB 之间",
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BypassTransitionCurve {
    CosineTaper,
    LinkwitzRileySquared,
    SmoothStepCubic,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FrequencyBypassSpec {
    pub low_bypass_stop_hz: f64,
    pub low_bypass_pass_hz: f64,
    pub high_bypass_pass_hz: f64,
    pub high_bypass_stop_hz: f64,
    pub curve: BypassTransitionCurve,
    pub preserve_unity_energy_in_transition: bool,
    pub max_bypass_phase_jump_deg: f64,
}

impl FrequencyBypassSpec {
    pub fn default_smooth() -> Self {
        Self {
            low_bypass_stop_hz: 70.0,
            low_bypass_pass_hz: 180.0,
            high_bypass_pass_hz: 5_500.0,
            high_bypass_stop_hz: 11_000.0,
            curve: BypassTransitionCurve::CosineTaper,
            preserve_unity_energy_in_transition: true,
            max_bypass_phase_jump_deg: 25.0,
        }
    }

    pub fn validate(&self, sample_rate_hz: u32) -> Result<(), XtcSpecError> {
        let nyquist = (sample_rate_hz as f64) * 0.5;
        ensure_cond(
            self.low_bypass_stop_hz.is_finite()
                && self.low_bypass_pass_hz.is_finite()
                && self.high_bypass_pass_hz.is_finite()
                && self.high_bypass_stop_hz.is_finite(),
            XtcSpecError::InvalidBypassConfig,
            "高低频旁路过渡频点必须为有限正数",
        )?;
        ensure_cond(
            self.low_bypass_stop_hz >= 20.0,
            XtcSpecError::InvalidBypassConfig,
            "低频完全旁路截止频率不得低于 20.0 Hz",
        )?;
        ensure_cond(
            self.low_bypass_pass_hz > self.low_bypass_stop_hz,
            XtcSpecError::InvalidBypassConfig,
            "低频消除启效频率必须严格高于低频完全旁路截止频率",
        )?;
        ensure_cond(
            self.high_bypass_pass_hz > self.low_bypass_pass_hz * 1.5,
            XtcSpecError::InvalidBypassConfig,
            "高频旁路起坡频率必须显著高于低频启效频率以保留核心串扰消除带宽",
        )?;
        ensure_cond(
            self.high_bypass_stop_hz > self.high_bypass_pass_hz,
            XtcSpecError::InvalidBypassConfig,
            "高频完全旁路频率必须严格高于高频起坡频率",
        )?;
        ensure_cond(
            self.high_bypass_stop_hz < nyquist * 0.95,
            XtcSpecError::InvalidBypassConfig,
            "高频完全旁路频率必须低于奈奎斯特频率的 95%",
        )?;
        check_range(
            self.max_bypass_phase_jump_deg,
            1.0,
            90.0,
            XtcSpecError::InvalidBypassConfig,
            "过渡带允许最大相位跳变必须位于 1.0 至 90.0 度之间",
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct XtcSpecConfig {
    pub geometry: SpeakerGeometrySpec,
    pub regularization: TikhonovRegularizationSpec,
    pub gain_clamp: GainClampSpec,
    pub head_tracking: HeadTrackingCompensationSpec,
    pub bypass: FrequencyBypassSpec,
    pub freq_grid_hz: Vec<f64>,
}

impl XtcSpecConfig {
    pub fn desktop_nearfield_default() -> Result<Self, XtcSpecError> {
        Ok(Self {
            geometry: SpeakerGeometrySpec::from_preset(
                SpeakerLayoutPreset::NearfieldDesktop30Deg,
                1.1,
            ),
            regularization: TikhonovRegularizationSpec::default_balanced(),
            gain_clamp: GainClampSpec::default_studio(),
            head_tracking: HeadTrackingCompensationSpec::default_desktop(),
            bypass: FrequencyBypassSpec::default_smooth(),
            freq_grid_hz: build_log_frequency_grid(40.0, 16_000.0, 32)?,
        })
    }

    pub fn stereo_dipole_default() -> Result<Self, XtcSpecError> {
        Ok(Self {
            geometry: SpeakerGeometrySpec::from_preset(SpeakerLayoutPreset::StereoDipole10Deg, 1.5),
            regularization: TikhonovRegularizationSpec {
                profile: RegularizationProfileKind::AdaptiveConditionCoupled,
                base_beta: 0.018,
                min_beta: 0.001,
                max_beta: 0.9,
                low_band_edge_hz: 200.0,
                high_band_edge_hz: 7_500.0,
                out_of_band_boost_factor: 8.0,
                target_condition_number: 6.5,
                adaptive_coupling_slope: 0.02,
            },
            gain_clamp: GainClampSpec::default_studio(),
            head_tracking: HeadTrackingCompensationSpec::default_desktop(),
            bypass: FrequencyBypassSpec {
                low_bypass_stop_hz: 80.0,
                low_bypass_pass_hz: 200.0,
                high_bypass_pass_hz: 7_000.0,
                high_bypass_stop_hz: 13_500.0,
                curve: BypassTransitionCurve::LinkwitzRileySquared,
                preserve_unity_energy_in_transition: true,
                max_bypass_phase_jump_deg: 25.0,
            },
            freq_grid_hz: build_log_frequency_grid(40.0, 16_000.0, 32)?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Critical,
}

#[derive(Debug, Clone, PartialEq)]
pub struct XtcDiagnostic {
    pub code: String,
    pub severity: DiagnosticSeverity,
    pub freq_hz: Option<f64>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FrequencyBinEvaluation {
    pub freq_hz: f64,
    pub transfer_matrix: ComplexMat2,
    pub inverse_matrix_raw: ComplexMat2,
    pub inverse_matrix_effective: ComplexMat2,
    pub effective_beta: f64,
    pub sigma_max: f64,
    pub sigma_min: f64,
    pub condition_number: f64,
    pub condition_severity: ConditionSeverity,
    pub raw_peak_gain_db: f64,
    pub clamped_peak_gain_db: f64,
    pub gain_clamp_reduction_db: f64,
    pub low_bypass_alpha: f64,
    pub high_bypass_alpha: f64,
    pub total_bypass_alpha: f64,
    pub channel_separation_db: f64,
    pub ipsilateral_response_db: f64,
    pub residual_crosstalk_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct XtcBandSummary {
    pub band_name: String,
    pub bin_count: usize,
    pub mean_separation_db: f64,
    pub max_condition_number: f64,
    pub max_effective_gain_db: f64,
    pub mean_bypass_alpha: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct XtcEvaluationReport {
    pub paths: EarSpeakerPaths,
    pub head_compensation: HeadDelayCompensation,
    pub bins: Vec<FrequencyBinEvaluation>,
    pub band_summaries: BTreeMap<String, XtcBandSummary>,
    pub severity_counts: BTreeMap<String, usize>,
    pub warning_frequencies_hz: BTreeSet<u32>,
    pub max_condition_number: f64,
    pub peak_raw_gain_db: f64,
    pub peak_clamped_gain_db: f64,
    pub mean_midband_separation_db: f64,
    pub recommended_input_trim_db: f64,
    pub diagnostics: Vec<XtcDiagnostic>,
    pub audit_digest_fnv1a: u64,
}

pub fn build_log_frequency_grid(
    min_hz: f64,
    max_hz: f64,
    points: usize,
) -> Result<Vec<f64>, XtcSpecError> {
    ensure_cond(
        min_hz.is_finite() && max_hz.is_finite() && min_hz >= 10.0 && max_hz > min_hz,
        XtcSpecError::InvalidFrequencyGrid,
        "对数频点网格必须满足 10.0 Hz <= min_hz < max_hz",
    )?;
    ensure_cond(
        (4..=256).contains(&points),
        XtcSpecError::InvalidFrequencyGrid,
        "频点数量必须位于 4 至 256 之间",
    )?;
    let log_min = min_hz.ln();
    let log_max = max_hz.ln();
    let denom = (points - 1) as f64;
    let mut grid = Vec::with_capacity(points);
    for idx in 0..points {
        grid.push((log_min + ((idx as f64) / denom) * (log_max - log_min)).exp());
    }
    Ok(grid)
}

pub fn validate_xtc_config(config: &XtcSpecConfig) -> Result<(), XtcSpecError> {
    config.geometry.validate()?;
    config.regularization.validate()?;
    config.gain_clamp.validate()?;
    config.head_tracking.validate()?;
    config.bypass.validate(config.geometry.sample_rate_hz)?;

    ensure_cond(
        (4..=256).contains(&config.freq_grid_hz.len()),
        XtcSpecError::InvalidFrequencyGrid,
        "频域评估网格点数必须位于 4 至 256 之间",
    )?;
    let nyquist = (config.geometry.sample_rate_hz as f64) * 0.5;
    let mut prev = 0.0;
    for &freq in &config.freq_grid_hz {
        ensure_cond(
            freq.is_finite() && freq >= 10.0 && freq < nyquist,
            XtcSpecError::InvalidFrequencyGrid,
            "评估频点必须为有限正数且严格低于奈奎斯特频率",
        )?;
        ensure_cond(
            freq > prev,
            XtcSpecError::InvalidFrequencyGrid,
            "评估频点网格必须严格单调递增",
        )?;
        prev = freq;
    }
    Ok(())
}

pub fn compute_ear_speaker_paths(
    geometry: &SpeakerGeometrySpec,
    pose: &HeadPoseOffset,
) -> Result<EarSpeakerPaths, XtcSpecError> {
    geometry.validate()?;
    pose.validate()?;

    let ((lx, ly), (rx, ry)) = geometry.speaker_positions_xy();
    let yaw_rad = pose.yaw_deg.to_radians();
    let ear_dx = geometry.head_radius_m * yaw_rad.cos();
    let ear_dy = geometry.head_radius_m * yaw_rad.sin();

    let left_ear = (pose.lateral_offset_m - ear_dx, pose.axial_offset_m + ear_dy);
    let right_ear = (pose.lateral_offset_m + ear_dx, pose.axial_offset_m - ear_dy);

    let dist_ll_raw = hypot2(lx - left_ear.0, ly - left_ear.1);
    let dist_lr_raw = hypot2(lx - right_ear.0, ly - right_ear.1);
    let dist_rl_raw = hypot2(rx - left_ear.0, ry - left_ear.1);
    let dist_rr_raw = hypot2(rx - right_ear.0, ry - right_ear.1);

    let min_allowed = geometry.head_radius_m * 1.25;
    ensure_cond(
        dist_ll_raw > min_allowed
            && dist_lr_raw > min_allowed
            && dist_rl_raw > min_allowed
            && dist_rr_raw > min_allowed,
        XtcSpecError::InvalidGeometry,
        "头部偏移后与扬声器距离过近，超出声学几何有效范围",
    )?;

    let (dist_ll, dist_lr, dist_rl, dist_rr) = match geometry.head_model {
        HeadModelKind::FreeFieldPointEars => (dist_ll_raw, dist_lr_raw, dist_rl_raw, dist_rr_raw),
        HeadModelKind::SphericalWoodworthShadow => {
            let head_center = (pose.lateral_offset_m, pose.axial_offset_m);
            let left_inc = relative_azimuth_rad((lx - head_center.0, ly - head_center.1), yaw_rad);
            let right_inc = relative_azimuth_rad((rx - head_center.0, ry - head_center.1), yaw_rad);
            let w_left = woodworth_extra_path_m(geometry.head_radius_m, left_inc);
            let w_right = woodworth_extra_path_m(geometry.head_radius_m, right_inc);
            let lr = dist_ll_raw + w_left.max(dist_lr_raw - dist_ll_raw);
            let rl = dist_rr_raw + w_right.max(dist_rl_raw - dist_rr_raw);
            (dist_ll_raw, lr, rl, dist_rr_raw)
        }
    };

    let delta_path_left_m = (dist_lr - dist_ll).abs();
    let delta_path_right_m = (dist_rl - dist_rr).abs();
    let mean_delta_path = 0.5 * (delta_path_left_m + delta_path_right_m);
    let first_ringing_freq_hz = if mean_delta_path > 1.0e-5 {
        geometry.speed_of_sound_mps / (2.0 * mean_delta_path)
    } else {
        geometry.sample_rate_hz as f64 * 0.5
    };

    let ipsilateral_delay_ms = (0.5 * (dist_ll + dist_rr) / geometry.speed_of_sound_mps) * 1000.0;
    let contralateral_delay_ms = (0.5 * (dist_lr + dist_rl) / geometry.speed_of_sound_mps) * 1000.0;
    let half_span_sin = (geometry.total_span_deg * 0.5).to_radians().sin().max(0.05);
    let sweet_spot_width_cm =
        ((geometry.speed_of_sound_mps / 4000.0) / (2.0 * half_span_sin)) * 100.0;

    Ok(EarSpeakerPaths {
        left_speaker_to_left_ear_m: dist_ll,
        left_speaker_to_right_ear_m: dist_lr,
        right_speaker_to_left_ear_m: dist_rl,
        right_speaker_to_right_ear_m: dist_rr,
        ipsilateral_delay_ms,
        contralateral_delay_ms,
        delta_path_left_m,
        delta_path_right_m,
        first_ringing_freq_hz,
        sweet_spot_width_cm,
        speaker_baseline_m: rx - lx,
    })
}

pub fn compute_head_delay_compensation(
    geometry: &SpeakerGeometrySpec,
    tracking: &HeadTrackingCompensationSpec,
    pose: &HeadPoseOffset,
    paths: &EarSpeakerPaths,
) -> Result<HeadDelayCompensation, XtcSpecError> {
    geometry.validate()?;
    tracking.validate()?;
    pose.validate()?;

    let effective_offset_ratio = (pose.lateral_offset_m.abs() / tracking.max_lateral_offset_m)
        .max(pose.axial_offset_m.abs() / tracking.max_axial_offset_m)
        .max(pose.yaw_deg.abs() / tracking.max_yaw_deg);

    let max_ipsi = paths
        .left_speaker_to_left_ear_m
        .max(paths.right_speaker_to_right_ear_m);
    let (left_delay_ms, right_delay_ms, left_gain_db, right_gain_db) = if tracking.enabled {
        let l_ms = ((max_ipsi - paths.left_speaker_to_left_ear_m).max(0.0)
            / geometry.speed_of_sound_mps)
            * 1000.0;
        let r_ms = ((max_ipsi - paths.right_speaker_to_right_ear_m).max(0.0)
            / geometry.speed_of_sound_mps)
            * 1000.0;
        let ref_dist = paths
            .left_speaker_to_left_ear_m
            .min(paths.right_speaker_to_right_ear_m);
        let l_gain = 20.0 * (paths.left_speaker_to_left_ear_m / ref_dist).log10();
        let r_gain = 20.0 * (paths.right_speaker_to_right_ear_m / ref_dist).log10();
        (l_ms, r_ms, l_gain.clamp(-6.0, 6.0), r_gain.clamp(-6.0, 6.0))
    } else {
        (0.0, 0.0, 0.0, 0.0)
    };

    let (status, off_axis_bypass_mix) = if effective_offset_ratio <= 0.05 {
        (OffsetCompensationStatus::NominalSweetSpot, 0.0)
    } else if effective_offset_ratio <= tracking.warning_offset_ratio {
        if tracking.enabled {
            (OffsetCompensationStatus::ActiveCompensated, 0.0)
        } else {
            (
                OffsetCompensationStatus::OffAxisDegraded,
                (effective_offset_ratio * 0.5).clamp(0.0, 0.5),
            )
        }
    } else if effective_offset_ratio <= 1.0 {
        let span = (1.0 - tracking.warning_offset_ratio).max(0.05);
        let t = ((effective_offset_ratio - tracking.warning_offset_ratio) / span).clamp(0.0, 1.0);
        let mix = match tracking.fallback_mode {
            OffAxisFallbackMode::SmoothBlendToStereo => smooth_step_cubic(t) * 0.65,
            OffAxisFallbackMode::HoldCompensated | OffAxisFallbackMode::BypassBeyondLimit => 0.0,
        };
        (OffsetCompensationStatus::OffAxisDegraded, mix)
    } else {
        let excess_m = (pose.lateral_offset_m.abs() - tracking.max_lateral_offset_m)
            .max(pose.axial_offset_m.abs() - tracking.max_axial_offset_m)
            .max(0.0);
        let mix = match tracking.fallback_mode {
            OffAxisFallbackMode::HoldCompensated => 0.25,
            OffAxisFallbackMode::SmoothBlendToStereo => {
                let ramp = (excess_m / tracking.bypass_blend_margin_m).clamp(0.0, 1.0);
                (0.65 + 0.35 * smooth_step_cubic(ramp)).clamp(0.65, 1.0)
            }
            OffAxisFallbackMode::BypassBeyondLimit => 1.0,
        };
        (OffsetCompensationStatus::FallbackBypassed, mix)
    };

    let sample_rate = geometry.sample_rate_hz as f64;
    let max_trim_ms = left_delay_ms.max(right_delay_ms);
    let estimated_convergence_ms = if tracking.max_delay_slew_ms_per_sec > 0.0 {
        (max_trim_ms / tracking.max_delay_slew_ms_per_sec) * 1000.0
    } else {
        0.0
    };

    Ok(HeadDelayCompensation {
        status,
        left_speaker_trim_delay_ms: left_delay_ms,
        right_speaker_trim_delay_ms: right_delay_ms,
        left_speaker_trim_samples: left_delay_ms * 0.001 * sample_rate,
        right_speaker_trim_samples: right_delay_ms * 0.001 * sample_rate,
        left_speaker_trim_gain_db: left_gain_db,
        right_speaker_trim_gain_db: right_gain_db,
        effective_offset_ratio,
        off_axis_bypass_mix,
        requires_slew_limiting: max_trim_ms > (tracking.max_delay_slew_ms_per_sec * 0.02),
        estimated_convergence_ms,
    })
}

pub fn evaluate_head_motion_transition(
    config: &XtcSpecConfig,
    from_pose: &HeadPoseOffset,
    to_pose: &HeadPoseOffset,
    dt_ms: f64,
) -> Result<HeadMotionStepReport, XtcSpecError> {
    validate_xtc_config(config)?;
    ensure_cond(
        dt_ms.is_finite() && dt_ms > 0.0 && dt_ms <= 5_000.0,
        XtcSpecError::InvalidHeadTracking,
        "头动步进时间间隔 dt_ms 必须位于 0.0 至 5000.0 毫秒之间",
    )?;
    let from_paths = compute_ear_speaker_paths(&config.geometry, from_pose)?;
    let to_paths = compute_ear_speaker_paths(&config.geometry, to_pose)?;
    let from_comp = compute_head_delay_compensation(
        &config.geometry,
        &config.head_tracking,
        from_pose,
        &from_paths,
    )?;
    let to_comp = compute_head_delay_compensation(
        &config.geometry,
        &config.head_tracking,
        to_pose,
        &to_paths,
    )?;

    let delta_left = to_comp.left_speaker_trim_delay_ms - from_comp.left_speaker_trim_delay_ms;
    let delta_right = to_comp.right_speaker_trim_delay_ms - from_comp.right_speaker_trim_delay_ms;
    let max_step_ms = config.head_tracking.max_delay_slew_ms_per_sec * (dt_ms * 0.001);

    let applied_left = delta_left.clamp(-max_step_ms, max_step_ms);
    let applied_right = delta_right.clamp(-max_step_ms, max_step_ms);
    let slew_clamped =
        (delta_left.abs() > max_step_ms + 1.0e-9) || (delta_right.abs() > max_step_ms + 1.0e-9);
    let remaining_delay_error_ms = (delta_left - applied_left)
        .abs()
        .max((delta_right - applied_right).abs());
    let applied_rate = applied_left.abs().max(applied_right.abs()) / dt_ms;

    Ok(HeadMotionStepReport {
        delta_delay_left_ms: delta_left,
        delta_delay_right_ms: delta_right,
        applied_step_left_ms: applied_left,
        applied_step_right_ms: applied_right,
        slew_clamped,
        remaining_delay_error_ms,
        doppler_pitch_shift_cents: 1200.0 * (1.0 + applied_rate).log2(),
        target_status: to_comp.status,
    })
}

pub fn build_transfer_matrix_at_freq(
    geometry: &SpeakerGeometrySpec,
    paths: &EarSpeakerPaths,
    freq_hz: f64,
) -> ComplexMat2 {
    let k = (2.0 * PI * freq_hz) / geometry.speed_of_sound_mps;
    let ref_dist = paths
        .left_speaker_to_left_ear_m
        .min(paths.right_speaker_to_right_ear_m)
        .max(0.1);
    let asym_linear = db_to_linear(geometry.speaker_asymmetry_gain_db * 0.5);
    let left_spk_gain = 1.0 / asym_linear;
    let right_spk_gain = asym_linear;
    let shadow_contra = head_shadow_factor(geometry, freq_hz);

    let amp_ll = left_spk_gain * (ref_dist / paths.left_speaker_to_left_ear_m);
    let amp_lr = left_spk_gain * (ref_dist / paths.left_speaker_to_right_ear_m) * shadow_contra;
    let amp_rl = right_spk_gain * (ref_dist / paths.right_speaker_to_left_ear_m) * shadow_contra;
    let amp_rr = right_spk_gain * (ref_dist / paths.right_speaker_to_right_ear_m);

    ComplexMat2::new(
        Complex64::from_polar(amp_ll, -k * (paths.left_speaker_to_left_ear_m - ref_dist)),
        Complex64::from_polar(amp_rl, -k * (paths.right_speaker_to_left_ear_m - ref_dist)),
        Complex64::from_polar(amp_lr, -k * (paths.left_speaker_to_right_ear_m - ref_dist)),
        Complex64::from_polar(amp_rr, -k * (paths.right_speaker_to_right_ear_m - ref_dist)),
    )
}

pub fn compute_effective_beta(
    freq_hz: f64,
    raw_condition_number: f64,
    spec: &TikhonovRegularizationSpec,
) -> f64 {
    let band_beta = match spec.profile {
        RegularizationProfileKind::UniformBeta => spec.base_beta,
        RegularizationProfileKind::BandWeightedBeta
        | RegularizationProfileKind::AdaptiveConditionCoupled => {
            if freq_hz < spec.low_band_edge_hz {
                let ramp = ((spec.low_band_edge_hz / freq_hz.max(1.0)).log2().max(0.0) / 2.0)
                    .clamp(0.0, 1.0);
                spec.base_beta * (1.0 + (spec.out_of_band_boost_factor - 1.0) * ramp)
            } else if freq_hz > spec.high_band_edge_hz {
                let ramp =
                    ((freq_hz / spec.high_band_edge_hz).log2().max(0.0) / 1.5).clamp(0.0, 1.0);
                spec.base_beta * (1.0 + (spec.out_of_band_boost_factor - 1.0) * ramp)
            } else {
                spec.base_beta
            }
        }
    };

    let adaptive_beta = match spec.profile {
        RegularizationProfileKind::AdaptiveConditionCoupled => {
            let excess = (raw_condition_number - spec.target_condition_number).max(0.0);
            band_beta + spec.adaptive_coupling_slope * excess * spec.base_beta
        }
        RegularizationProfileKind::UniformBeta | RegularizationProfileKind::BandWeightedBeta => {
            band_beta
        }
    };

    adaptive_beta.clamp(spec.min_beta, spec.max_beta)
}

pub fn solve_tikhonov_inverse(
    h_matrix: ComplexMat2,
    beta: f64,
) -> Result<ComplexMat2, XtcSpecError> {
    ensure_cond(
        beta.is_finite() && beta >= 0.0,
        XtcSpecError::InvalidRegularization,
        "求解 Tikhonov 逆矩阵时正则化系数 beta 必须为非负有限值",
    )?;
    let h_herm = h_matrix.conjugate_transpose();
    let reg_gram = h_herm
        .mul(h_matrix)
        .add(ComplexMat2::identity().scale(beta));
    let inv_gram = reg_gram.invert_2x2().ok_or_else(|| {
        XtcSpecError::NumericalSingularity(
            "正则化 Gram 矩阵 (H^H H + beta I) 不可逆，请调高正则化下界".to_string(),
        )
    })?;
    Ok(inv_gram.mul(h_herm))
}

pub fn classify_condition_severity(
    condition_number: f64,
    clamp_spec: &GainClampSpec,
) -> ConditionSeverity {
    if condition_number >= clamp_spec.condition_critical_threshold {
        ConditionSeverity::Critical
    } else if condition_number >= clamp_spec.condition_warn_threshold {
        ConditionSeverity::Warning
    } else if condition_number >= clamp_spec.condition_warn_threshold * 0.65 {
        ConditionSeverity::Elevated
    } else {
        ConditionSeverity::Optimal
    }
}

pub fn apply_dynamic_gain_clamp(
    w_matrix: ComplexMat2,
    clamp_spec: &GainClampSpec,
) -> (ComplexMat2, f64, f64, f64) {
    let raw_peak_gain_db = linear_to_db(w_matrix.spectral_norm().max(w_matrix.max_entry_norm()));
    let ceiling_db = clamp_spec.max_filter_gain_db;
    let knee_db = clamp_spec.soft_knee_db;

    let clamped_db = if knee_db <= 1.0e-9 {
        raw_peak_gain_db.min(ceiling_db)
    } else {
        let knee_start = ceiling_db - knee_db;
        if raw_peak_gain_db <= knee_start {
            raw_peak_gain_db
        } else {
            let excess = raw_peak_gain_db - knee_start;
            (knee_start + knee_db * (excess / knee_db).tanh()).min(ceiling_db)
        }
    };

    let reduction_db = (raw_peak_gain_db - clamped_db).max(0.0);
    let scale = if reduction_db > 1.0e-9 {
        db_to_linear(-reduction_db)
    } else {
        1.0
    };

    let clamped_mat = if clamp_spec.preserve_interaural_balance {
        w_matrix.scale(scale)
    } else {
        let cap_linear = db_to_linear(clamped_db);
        ComplexMat2::new(
            clamp_complex_mag(w_matrix.m00, cap_linear),
            clamp_complex_mag(w_matrix.m01, cap_linear),
            clamp_complex_mag(w_matrix.m10, cap_linear),
            clamp_complex_mag(w_matrix.m11, cap_linear),
        )
    };

    (clamped_mat, raw_peak_gain_db, clamped_db, reduction_db)
}

pub fn compute_bypass_alpha(freq_hz: f64, spec: &FrequencyBypassSpec) -> (f64, f64, f64) {
    let low_alpha = if freq_hz <= spec.low_bypass_stop_hz {
        1.0
    } else if freq_hz >= spec.low_bypass_pass_hz {
        0.0
    } else {
        let t = ((freq_hz.ln() - spec.low_bypass_stop_hz.ln())
            / (spec.low_bypass_pass_hz.ln() - spec.low_bypass_stop_hz.ln()))
        .clamp(0.0, 1.0);
        1.0 - evaluate_transition_curve(t, spec.curve)
    };

    let high_alpha = if freq_hz <= spec.high_bypass_pass_hz {
        0.0
    } else if freq_hz >= spec.high_bypass_stop_hz {
        1.0
    } else {
        let t = ((freq_hz.ln() - spec.high_bypass_pass_hz.ln())
            / (spec.high_bypass_stop_hz.ln() - spec.high_bypass_pass_hz.ln()))
        .clamp(0.0, 1.0);
        evaluate_transition_curve(t, spec.curve)
    };

    (
        low_alpha,
        high_alpha,
        low_alpha.max(high_alpha).clamp(0.0, 1.0),
    )
}

pub fn evaluate_xtc_spec(
    config: &XtcSpecConfig,
    pose: &HeadPoseOffset,
) -> Result<XtcEvaluationReport, XtcSpecError> {
    validate_xtc_config(config)?;
    pose.validate()?;

    let paths = compute_ear_speaker_paths(&config.geometry, pose)?;
    let head_compensation =
        compute_head_delay_compensation(&config.geometry, &config.head_tracking, pose, &paths)?;

    let mut bins = Vec::with_capacity(config.freq_grid_hz.len());
    let mut diagnostics = Vec::new();
    let mut warning_frequencies_hz = BTreeSet::new();
    let mut severity_counts: BTreeMap<String, usize> = BTreeMap::from([
        ("优良".to_string(), 0),
        ("偏高".to_string(), 0),
        ("告警".to_string(), 0),
        ("严重奇异".to_string(), 0),
    ]);

    match head_compensation.status {
        OffsetCompensationStatus::OffAxisDegraded => diagnostics.push(XtcDiagnostic {
            code: "XTC-OFFAXIS-WARN".to_string(),
            severity: DiagnosticSeverity::Warning,
            freq_hz: None,
            message: format!(
                "听音位已接近甜点区边界（偏心比例 {:.2}），已启用延迟修正与部分旁路混入",
                head_compensation.effective_offset_ratio
            ),
        }),
        OffsetCompensationStatus::FallbackBypassed => diagnostics.push(XtcDiagnostic {
            code: "XTC-OFFAXIS-BYPASS".to_string(),
            severity: DiagnosticSeverity::Critical,
            freq_hz: None,
            message: format!(
                "听音位超出最大可补偿范围（偏心比例 {:.2}），已触发防失真回退旁路（混入比例 {:.0}%）",
                head_compensation.effective_offset_ratio,
                head_compensation.off_axis_bypass_mix * 100.0
            ),
        }),
        OffsetCompensationStatus::NominalSweetSpot
        | OffsetCompensationStatus::ActiveCompensated => {}
    }

    let mut max_condition_number = 0.0_f64;
    let mut peak_raw_gain_db = f64::NEG_INFINITY;
    let mut peak_clamped_gain_db = f64::NEG_INFINITY;
    let mut prev_diag_phase_deg: Option<f64> = None;

    for &freq_hz in &config.freq_grid_hz {
        let h_mat = build_transfer_matrix_at_freq(&config.geometry, &paths, freq_hz);
        let (sigma_max, sigma_min) = h_mat.singular_values();
        let cond_num = h_mat.condition_number();
        let cond_sev = classify_condition_severity(cond_num, &config.gain_clamp);

        if let Some(count) = severity_counts.get_mut(cond_sev.label_zh()) {
            *count += 1;
        }
        max_condition_number = max_condition_number.max(cond_num);

        let effective_beta = compute_effective_beta(freq_hz, cond_num, &config.regularization);
        let w_raw = solve_tikhonov_inverse(h_mat, effective_beta)?;
        let (w_clamped, raw_gain_db, clamped_gain_db, reduction_db) =
            apply_dynamic_gain_clamp(w_raw, &config.gain_clamp);

        let (low_alpha, high_alpha, freq_bypass_alpha) =
            compute_bypass_alpha(freq_hz, &config.bypass);
        let total_bypass_alpha = freq_bypass_alpha
            .max(head_compensation.off_axis_bypass_mix)
            .clamp(0.0, 1.0);

        let mut w_eff = w_clamped.blend_towards_identity(total_bypass_alpha);
        if config.bypass.preserve_unity_energy_in_transition
            && total_bypass_alpha > 0.0
            && total_bypass_alpha < 1.0
        {
            let target_norm = (1.0 - total_bypass_alpha) * w_clamped.frobenius_norm()
                + total_bypass_alpha * ComplexMat2::identity().frobenius_norm();
            let current_norm = w_eff.frobenius_norm();
            if current_norm > 1.0e-9 && target_norm > 1.0e-9 {
                w_eff = w_eff.scale((target_norm / current_norm).clamp(0.5, 1.5));
            }
        }

        let effective_peak_db = linear_to_db(w_eff.spectral_norm().max(w_eff.max_entry_norm()));
        peak_raw_gain_db = peak_raw_gain_db.max(raw_gain_db);
        peak_clamped_gain_db = peak_clamped_gain_db.max(effective_peak_db);

        let cascade = h_mat.mul(w_eff);
        let ipsi_avg = 0.5 * (cascade.m00.norm() + cascade.m11.norm());
        let contra_avg = 0.5 * (cascade.m01.norm() + cascade.m10.norm());
        let channel_separation_db = linear_to_db(ipsi_avg / contra_avg.max(1.0e-6));

        let diag_phase_deg = cascade.m00.arg_rad().to_degrees();
        if total_bypass_alpha > 0.05 && total_bypass_alpha < 0.95 {
            if let Some(prev_deg) = prev_diag_phase_deg {
                let jump = wrapped_angle_diff_deg(diag_phase_deg, prev_deg).abs();
                if jump > config.bypass.max_bypass_phase_jump_deg {
                    diagnostics.push(XtcDiagnostic {
                        code: "XTC-BYPASS-PHASE-JUMP".to_string(),
                        severity: DiagnosticSeverity::Warning,
                        freq_hz: Some(freq_hz),
                        message: format!(
                            "频点 {:.1} Hz 处旁路过渡相位跳变 {:.1} 度，超过上限 {:.1} 度",
                            freq_hz, jump, config.bypass.max_bypass_phase_jump_deg
                        ),
                    });
                }
            }
        }
        prev_diag_phase_deg = Some(diag_phase_deg);

        if matches!(
            cond_sev,
            ConditionSeverity::Warning | ConditionSeverity::Critical
        ) {
            warning_frequencies_hz.insert(freq_hz.round() as u32);
            diagnostics.push(XtcDiagnostic {
                code: "XTC-COND-HIGH".to_string(),
                severity: if cond_sev == ConditionSeverity::Critical {
                    DiagnosticSeverity::Critical
                } else {
                    DiagnosticSeverity::Warning
                },
                freq_hz: Some(freq_hz),
                message: format!(
                    "频点 {:.1} Hz 声学传递矩阵条件数达到 {:.2}（{}），有效正则化 beta={:.4}",
                    freq_hz,
                    cond_num,
                    cond_sev.label_zh(),
                    effective_beta
                ),
            });
        }

        if reduction_db > 0.5 {
            diagnostics.push(XtcDiagnostic {
                code: "XTC-GAIN-CLAMPED".to_string(),
                severity: DiagnosticSeverity::Info,
                freq_hz: Some(freq_hz),
                message: format!(
                    "频点 {:.1} Hz 触发动态增益上限钳位：原始 {:.2} dB 压限至 {:.2} dB",
                    freq_hz, raw_gain_db, clamped_gain_db
                ),
            });
        }

        bins.push(FrequencyBinEvaluation {
            freq_hz,
            transfer_matrix: h_mat,
            inverse_matrix_raw: w_raw,
            inverse_matrix_effective: w_eff,
            effective_beta,
            sigma_max,
            sigma_min,
            condition_number: cond_num,
            condition_severity: cond_sev,
            raw_peak_gain_db: raw_gain_db,
            clamped_peak_gain_db: clamped_gain_db,
            gain_clamp_reduction_db: reduction_db,
            low_bypass_alpha: low_alpha,
            high_bypass_alpha: high_alpha,
            total_bypass_alpha,
            channel_separation_db,
            ipsilateral_response_db: linear_to_db(ipsi_avg),
            residual_crosstalk_db: linear_to_db(contra_avg),
        });
    }

    let band_summaries = summarize_bands(&bins, &config.bypass);
    let mean_midband_separation_db = band_summaries
        .get("有效消除核心区")
        .map(|s| s.mean_separation_db)
        .unwrap_or(0.0);
    let recommended_input_trim_db =
        -(peak_clamped_gain_db.max(0.0) + config.gain_clamp.min_headroom_margin_db);
    let audit_digest_fnv1a = compute_report_digest(
        &paths,
        &head_compensation,
        &bins,
        max_condition_number,
        peak_clamped_gain_db,
    );

    Ok(XtcEvaluationReport {
        paths,
        head_compensation,
        bins,
        band_summaries,
        severity_counts,
        warning_frequencies_hz,
        max_condition_number,
        peak_raw_gain_db,
        peak_clamped_gain_db,
        mean_midband_separation_db,
        recommended_input_trim_db,
        diagnostics,
        audit_digest_fnv1a,
    })
}

pub fn summarize_report_zh(report: &XtcEvaluationReport) -> String {
    format!(
        "双扬声器 XTC 评估完成：核心频段平均通道分离度 {:.2} dB，最大条件数 {:.2}，钳位后峰值增益 {:.2} dB，建议前置输入衰减 {:.2} dB，告警频点数 {}，审计摘要 0x{:016x}",
        report.mean_midband_separation_db,
        report.max_condition_number,
        report.peak_clamped_gain_db,
        report.recommended_input_trim_db,
        report.warning_frequencies_hz.len(),
        report.audit_digest_fnv1a
    )
}

fn summarize_bands(
    bins: &[FrequencyBinEvaluation],
    bypass: &FrequencyBypassSpec,
) -> BTreeMap<String, XtcBandSummary> {
    let mut grouped: BTreeMap<String, Vec<&FrequencyBinEvaluation>> = BTreeMap::from([
        ("低频旁路区".to_string(), Vec::new()),
        ("有效消除核心区".to_string(), Vec::new()),
        ("高频平滑过渡与旁路区".to_string(), Vec::new()),
    ]);

    for bin in bins {
        let key = if bin.freq_hz < bypass.low_bypass_pass_hz {
            "低频旁路区"
        } else if bin.freq_hz <= bypass.high_bypass_pass_hz {
            "有效消除核心区"
        } else {
            "高频平滑过渡与旁路区"
        };
        if let Some(bucket) = grouped.get_mut(key) {
            bucket.push(bin);
        }
    }

    let mut summaries = BTreeMap::new();
    for (name, items) in grouped {
        if items.is_empty() {
            summaries.insert(
                name.clone(),
                XtcBandSummary {
                    band_name: name,
                    bin_count: 0,
                    mean_separation_db: 0.0,
                    max_condition_number: 0.0,
                    max_effective_gain_db: 0.0,
                    mean_bypass_alpha: 0.0,
                },
            );
            continue;
        }
        let count = items.len() as f64;
        let sep_sum: f64 = items.iter().map(|b| b.channel_separation_db).sum();
        let alpha_sum: f64 = items.iter().map(|b| b.total_bypass_alpha).sum();
        let max_cond = items
            .iter()
            .map(|b| b.condition_number)
            .fold(0.0_f64, f64::max);
        let max_gain = items
            .iter()
            .map(|b| b.clamped_peak_gain_db)
            .fold(f64::NEG_INFINITY, f64::max);

        summaries.insert(
            name.clone(),
            XtcBandSummary {
                band_name: name,
                bin_count: items.len(),
                mean_separation_db: sep_sum / count,
                max_condition_number: max_cond,
                max_effective_gain_db: max_gain,
                mean_bypass_alpha: alpha_sum / count,
            },
        );
    }
    summaries
}

fn check_range(
    value: f64,
    min: f64,
    max: f64,
    make_err: fn(String) -> XtcSpecError,
    message: &str,
) -> Result<(), XtcSpecError> {
    if !value.is_finite() || value < min || value > max {
        Err(make_err(message.to_string()))
    } else {
        Ok(())
    }
}

fn ensure_cond(
    cond: bool,
    make_err: fn(String) -> XtcSpecError,
    message: &str,
) -> Result<(), XtcSpecError> {
    if cond {
        Ok(())
    } else {
        Err(make_err(message.to_string()))
    }
}

fn head_shadow_factor(geometry: &SpeakerGeometrySpec, freq_hz: f64) -> f64 {
    match geometry.head_model {
        HeadModelKind::FreeFieldPointEars => 1.0,
        HeadModelKind::SphericalWoodworthShadow => {
            let ka = (2.0 * PI * freq_hz * geometry.head_radius_m) / geometry.speed_of_sound_mps;
            let hf_atten = 1.0 / (1.0 + 0.35 * ka * ka).sqrt();
            1.0 - geometry.head_shadow_strength * (1.0 - hf_atten)
        }
    }
}

fn relative_azimuth_rad(vec_xy: (f64, f64), head_yaw_rad: f64) -> f64 {
    (vec_xy.0.atan2(vec_xy.1) - head_yaw_rad).abs().min(PI)
}

fn woodworth_extra_path_m(head_radius_m: f64, azimuth_rad: f64) -> f64 {
    let clamped = azimuth_rad.clamp(0.0, PI * 0.5);
    head_radius_m * (clamped + clamped.sin())
}

fn evaluate_transition_curve(t: f64, curve: BypassTransitionCurve) -> f64 {
    let x = t.clamp(0.0, 1.0);
    match curve {
        BypassTransitionCurve::CosineTaper => 0.5 * (1.0 - (PI * x).cos()),
        BypassTransitionCurve::LinkwitzRileySquared => {
            let c = (0.5 * PI * x).sin();
            let c4 = c * c * c * c;
            let s2 = 1.0 - c * c;
            c4 / (c4 + s2 * s2).max(1.0e-12)
        }
        BypassTransitionCurve::SmoothStepCubic => smooth_step_cubic(x),
    }
}

fn smooth_step_cubic(t: f64) -> f64 {
    let x = t.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn clamp_complex_mag(value: Complex64, max_mag: f64) -> Complex64 {
    let mag = value.norm();
    if mag <= max_mag || mag <= 1.0e-12 {
        value
    } else {
        value.scale(max_mag / mag)
    }
}

fn hypot2(dx: f64, dy: f64) -> f64 {
    (dx * dx + dy * dy).sqrt()
}

fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

fn linear_to_db(linear: f64) -> f64 {
    20.0 * linear.max(1.0e-9).log10()
}

fn wrapped_angle_diff_deg(a_deg: f64, b_deg: f64) -> f64 {
    let mut diff = (a_deg - b_deg) % 360.0;
    if diff > 180.0 {
        diff -= 360.0;
    } else if diff < -180.0 {
        diff += 360.0;
    }
    diff
}

fn fnv1a_update(hash: u64, bytes: &[u8]) -> u64 {
    let mut acc = hash;
    for &b in bytes {
        acc ^= b as u64;
        acc = acc.wrapping_mul(0x0000_0100_0000_01b3);
    }
    acc
}

fn fnv1a_update_f64_quantized(hash: u64, value: f64, scale: f64) -> u64 {
    let quantized = (value * scale).round() as i64;
    fnv1a_update(hash, &quantized.to_le_bytes())
}

fn compute_report_digest(
    paths: &EarSpeakerPaths,
    comp: &HeadDelayCompensation,
    bins: &[FrequencyBinEvaluation],
    max_condition_number: f64,
    peak_clamped_gain_db: f64,
) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    hash = fnv1a_update_f64_quantized(hash, paths.left_speaker_to_left_ear_m, 10_000.0);
    hash = fnv1a_update_f64_quantized(hash, paths.left_speaker_to_right_ear_m, 10_000.0);
    hash = fnv1a_update_f64_quantized(hash, paths.right_speaker_to_left_ear_m, 10_000.0);
    hash = fnv1a_update_f64_quantized(hash, paths.right_speaker_to_right_ear_m, 10_000.0);
    hash = fnv1a_update_f64_quantized(hash, comp.left_speaker_trim_delay_ms, 10_000.0);
    hash = fnv1a_update_f64_quantized(hash, comp.right_speaker_trim_delay_ms, 10_000.0);
    hash = fnv1a_update_f64_quantized(hash, comp.off_axis_bypass_mix, 10_000.0);
    hash = fnv1a_update_f64_quantized(hash, max_condition_number, 1_000.0);
    hash = fnv1a_update_f64_quantized(hash, peak_clamped_gain_db, 1_000.0);
    for bin in bins {
        hash = fnv1a_update_f64_quantized(hash, bin.freq_hz, 100.0);
        hash = fnv1a_update_f64_quantized(hash, bin.effective_beta, 100_000.0);
        hash = fnv1a_update_f64_quantized(hash, bin.condition_number, 1_000.0);
        hash = fnv1a_update_f64_quantized(hash, bin.total_bypass_alpha, 10_000.0);
        hash = fnv1a_update_f64_quantized(hash, bin.channel_separation_db, 1_000.0);
    }
    hash
}

#[cfg(test)]
mod tests;
