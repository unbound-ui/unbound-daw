use core::f64::consts::{FRAC_PI_2, FRAC_PI_4};
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;
const EPSILON_ZERO: f64 = 1.0e-15;
const MIN_FRONT_HALF_ANGLE_DEG: f64 = 15.0;
const MAX_FRONT_HALF_ANGLE_DEG: f64 = 60.0;
const MIN_TRIM_DB: f64 = -6.0;
const MAX_TRIM_DB: f64 = 6.0;
const MIN_SWEEP_STEPS: usize = 2;
const MAX_SWEEP_STEPS: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LcrChannelId {
    Left,
    Center,
    Right,
}

impl LcrChannelId {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Left => "左声道 (L)",
            Self::Center => "中置声道 (C)",
            Self::Right => "右声道 (R)",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Left => "L",
            Self::Center => "C",
            Self::Right => "R",
        }
    }

    pub fn ordered_all() -> [LcrChannelId; 3] {
        [Self::Left, Self::Center, Self::Right]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CenterBlendLaw {
    ConstantPower,
    LinearAmplitude,
    CompensatedPower,
}

impl CenterBlendLaw {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ConstantPower => "恒功率能量分配",
            Self::LinearAmplitude => "线性幅度过渡",
            Self::CompensatedPower => "补偿式恒功率分配",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::ConstantPower => "constant_power",
            Self::LinearAmplitude => "linear_amplitude",
            Self::CompensatedPower => "compensated_power",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SurroundCenterLayout {
    Lcr30,
    Surround51,
    Atmos712,
    Atmos714,
    Atmos916,
}

impl SurroundCenterLayout {
    pub fn has_discrete_center(self) -> bool {
        true
    }

    pub fn default_front_half_angle_deg(self) -> f64 {
        match self {
            Self::Lcr30 => 30.0,
            Self::Surround51 => 30.0,
            Self::Atmos712 => 30.0,
            Self::Atmos714 => 30.0,
            Self::Atmos916 => 30.0,
        }
    }

    pub fn channel_count(self) -> usize {
        match self {
            Self::Lcr30 => 3,
            Self::Surround51 => 6,
            Self::Atmos712 => 10,
            Self::Atmos714 => 12,
            Self::Atmos916 => 16,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Lcr30 => "3.0",
            Self::Surround51 => "5.1",
            Self::Atmos712 => "7.1.2",
            Self::Atmos714 => "7.1.4",
            Self::Atmos916 => "9.1.6",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Lcr30 => "3.0 前置三声道",
            Self::Surround51 => "5.1 环绕声",
            Self::Atmos712 => "7.1.2 全景声床",
            Self::Atmos714 => "7.1.4 全景声床",
            Self::Atmos916 => "9.1.6 全景声床",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum CenterDivergenceError {
    NonFiniteInput {
        field: &'static str,
    },
    OutOfRange {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    InvalidCenterAngle {
        angle_deg: f64,
    },
    InvalidTolerance {
        tolerance: f64,
    },
    InvalidStepCount {
        steps: usize,
    },
    EmptyProfileId,
    EmptyProfileLabel,
    DuplicateProfileId {
        profile_id: String,
    },
    ProfileNotFound {
        profile_id: String,
    },
}

impl CenterDivergenceError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::NonFiniteInput { field } => {
                format!("参数 {field} 包含非法数值（NaN 或无穷大）")
            }
            Self::OutOfRange {
                field,
                value,
                min,
                max,
            } => format!("参数 {field} 数值 {value} 超出允许范围 [{min}, {max}]"),
            Self::InvalidCenterAngle { angle_deg } => {
                format!("前置扬声器半夹角 {angle_deg}° 超出规范范围 [15.0°, 60.0°]")
            }
            Self::InvalidTolerance { tolerance } => {
                format!("能量容差 {tolerance} 非法，必须为大于 0 的有限浮点数")
            }
            Self::InvalidStepCount { steps } => {
                format!("过渡采样步数 {steps} 超出允许范围 [{MIN_SWEEP_STEPS}, {MAX_SWEEP_STEPS}]")
            }
            Self::EmptyProfileId => "发散度配置预设标识不能为空".to_string(),
            Self::EmptyProfileLabel => "发散度配置预设名称不能为空".to_string(),
            Self::DuplicateProfileId { profile_id } => {
                format!("发散度配置预设标识重复：{profile_id}")
            }
            Self::ProfileNotFound { profile_id } => {
                format!("未找到指定发散度配置预设：{profile_id}")
            }
        }
    }
}

impl fmt::Display for CenterDivergenceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message_zh())
    }
}

impl std::error::Error for CenterDivergenceError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DivergenceConfig {
    pub divergence: f64,
    pub pan: f64,
    pub blend_law: CenterBlendLaw,
    pub center_trim_db: f64,
    pub front_half_angle_deg: f64,
    pub layout: SurroundCenterLayout,
    pub normalize_energy: bool,
}

impl DivergenceConfig {
    pub fn new(divergence: f64, pan: f64) -> Self {
        Self {
            divergence,
            pan,
            blend_law: CenterBlendLaw::ConstantPower,
            center_trim_db: 0.0,
            front_half_angle_deg: 30.0,
            layout: SurroundCenterLayout::Surround51,
            normalize_energy: true,
        }
    }

    pub fn validate(&self) -> Result<(), CenterDivergenceError> {
        ensure_finite_range("divergence", self.divergence, 0.0, 1.0)?;
        ensure_finite_range("pan", self.pan, -1.0, 1.0)?;
        ensure_finite_range(
            "center_trim_db",
            self.center_trim_db,
            MIN_TRIM_DB,
            MAX_TRIM_DB,
        )?;
        if !self.front_half_angle_deg.is_finite() {
            return Err(CenterDivergenceError::NonFiniteInput {
                field: "front_half_angle_deg",
            });
        }
        if self.front_half_angle_deg < MIN_FRONT_HALF_ANGLE_DEG
            || self.front_half_angle_deg > MAX_FRONT_HALF_ANGLE_DEG
        {
            return Err(CenterDivergenceError::InvalidCenterAngle {
                angle_deg: self.front_half_angle_deg,
            });
        }
        Ok(())
    }

    pub fn with_blend_law(mut self, blend_law: CenterBlendLaw) -> Self {
        self.blend_law = blend_law;
        self
    }

    pub fn with_center_trim_db(mut self, center_trim_db: f64) -> Self {
        self.center_trim_db = center_trim_db;
        self
    }

    pub fn with_front_half_angle_deg(mut self, angle_deg: f64) -> Self {
        self.front_half_angle_deg = angle_deg;
        self
    }

    pub fn with_layout(mut self, layout: SurroundCenterLayout) -> Self {
        self.layout = layout;
        self
    }

    pub fn with_normalize_energy(mut self, normalize_energy: bool) -> Self {
        self.normalize_energy = normalize_energy;
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LcrGainFrame {
    pub left: f64,
    pub center: f64,
    pub right: f64,
    pub left_energy: f64,
    pub center_energy: f64,
    pub right_energy: f64,
    pub total_energy: f64,
    pub total_amplitude: f64,
    pub phantom_ratio: f64,
    pub discrete_center_ratio: f64,
}

impl LcrGainFrame {
    pub fn gain_for(&self, channel: LcrChannelId) -> f64 {
        match channel {
            LcrChannelId::Left => self.left,
            LcrChannelId::Center => self.center,
            LcrChannelId::Right => self.right,
        }
    }

    pub fn energy_for(&self, channel: LcrChannelId) -> f64 {
        match channel {
            LcrChannelId::Left => self.left_energy,
            LcrChannelId::Center => self.center_energy,
            LcrChannelId::Right => self.right_energy,
        }
    }

    pub fn as_channel_map(&self) -> BTreeMap<LcrChannelId, f64> {
        let mut map = BTreeMap::new();
        map.insert(LcrChannelId::Left, self.left);
        map.insert(LcrChannelId::Center, self.center);
        map.insert(LcrChannelId::Right, self.right);
        map
    }

    pub fn as_energy_map(&self) -> BTreeMap<LcrChannelId, f64> {
        let mut map = BTreeMap::new();
        map.insert(LcrChannelId::Left, self.left_energy);
        map.insert(LcrChannelId::Center, self.center_energy);
        map.insert(LcrChannelId::Right, self.right_energy);
        map
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CenterPhantomTransitionMetrics {
    pub steps: usize,
    pub max_energy_deviation: f64,
    pub min_total_energy: f64,
    pub max_total_energy: f64,
    pub is_center_monotonic_decreasing: bool,
    pub is_phantom_monotonic_increasing: bool,
    pub endpoint_discrete_center_error: f64,
    pub endpoint_phantom_center_error: f64,
    pub symmetry_error: f64,
    pub energy_within_tolerance: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CenterDivergenceProfile {
    pub profile_id: String,
    pub label_zh: String,
    pub config: DivergenceConfig,
}

impl CenterDivergenceProfile {
    pub fn new(
        profile_id: impl Into<String>,
        label_zh: impl Into<String>,
        config: DivergenceConfig,
    ) -> Result<Self, CenterDivergenceError> {
        let profile_id = profile_id.into();
        let label_zh = label_zh.into();
        if profile_id.trim().is_empty() {
            return Err(CenterDivergenceError::EmptyProfileId);
        }
        if label_zh.trim().is_empty() {
            return Err(CenterDivergenceError::EmptyProfileLabel);
        }
        config.validate()?;
        Ok(Self {
            profile_id,
            label_zh,
            config,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CenterDivergenceRegistry {
    pub profiles: BTreeMap<String, CenterDivergenceProfile>,
    pub active_channels: BTreeSet<LcrChannelId>,
}

impl CenterDivergenceRegistry {
    pub fn with_defaults() -> Result<Self, CenterDivergenceError> {
        let mut active_channels = BTreeSet::new();
        for ch in LcrChannelId::ordered_all() {
            active_channels.insert(ch);
        }
        let mut registry = Self {
            profiles: BTreeMap::new(),
            active_channels,
        };
        registry.register(CenterDivergenceProfile::new(
            "dialogue_discrete",
            "对白硬中置",
            DivergenceConfig::new(0.0, 0.0).with_layout(SurroundCenterLayout::Surround51),
        )?)?;
        registry.register(CenterDivergenceProfile::new(
            "music_balanced",
            "音乐均衡发散",
            DivergenceConfig::new(0.35, 0.0).with_layout(SurroundCenterLayout::Atmos714),
        )?)?;
        registry.register(CenterDivergenceProfile::new(
            "cinema_wide",
            "影院宽声像过渡",
            DivergenceConfig::new(0.55, 0.0)
                .with_blend_law(CenterBlendLaw::CompensatedPower)
                .with_center_trim_db(-1.5)
                .with_layout(SurroundCenterLayout::Atmos916),
        )?)?;
        registry.register(CenterDivergenceProfile::new(
            "phantom_stereo",
            "纯幻象中置",
            DivergenceConfig::new(1.0, 0.0).with_layout(SurroundCenterLayout::Lcr30),
        )?)?;
        Ok(registry)
    }

    pub fn register(
        &mut self,
        profile: CenterDivergenceProfile,
    ) -> Result<(), CenterDivergenceError> {
        profile.config.validate()?;
        if self.profiles.contains_key(&profile.profile_id) {
            return Err(CenterDivergenceError::DuplicateProfileId {
                profile_id: profile.profile_id,
            });
        }
        self.profiles.insert(profile.profile_id.clone(), profile);
        Ok(())
    }

    pub fn get(&self, profile_id: &str) -> Result<&CenterDivergenceProfile, CenterDivergenceError> {
        self.profiles
            .get(profile_id)
            .ok_or_else(|| CenterDivergenceError::ProfileNotFound {
                profile_id: profile_id.to_string(),
            })
    }

    pub fn checksum_fnv1a64(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        for ch in &self.active_channels {
            hash = fnv1a_update(hash, ch.code().as_bytes());
        }
        for (key, profile) in &self.profiles {
            hash = fnv1a_update(hash, key.as_bytes());
            hash = fnv1a_update(hash, profile.label_zh.as_bytes());
            hash = fnv1a_update(hash, &profile.config.divergence.to_le_bytes());
            hash = fnv1a_update(hash, &profile.config.pan.to_le_bytes());
            hash = fnv1a_update(hash, profile.config.blend_law.code().as_bytes());
            hash = fnv1a_update(hash, &profile.config.center_trim_db.to_le_bytes());
            hash = fnv1a_update(hash, &profile.config.front_half_angle_deg.to_le_bytes());
            hash = fnv1a_update(hash, profile.config.layout.code().as_bytes());
            let norm_byte = u8::from(profile.config.normalize_energy);
            hash = fnv1a_update(hash, &[norm_byte]);
        }
        hash
    }
}

pub fn compute_lcr_gains(config: &DivergenceConfig) -> Result<LcrGainFrame, CenterDivergenceError> {
    config.validate()?;
    let d = sanitize_zero(config.divergence);
    let p = sanitize_zero(config.pan);

    let theta = (p + 1.0) * FRAC_PI_4;
    let cos_t = theta.cos();
    let sin_t = theta.sin();
    let left_weight = cos_t * cos_t;
    let right_weight = sin_t * sin_t;

    let center_pan_cos = (p * FRAC_PI_2).cos();
    let center_pan_weight = center_pan_cos * center_pan_cos;
    let discrete_weight = (1.0 - d) * center_pan_weight;
    let phantom_weight = 1.0 - discrete_weight;

    let (mut left, mut center, mut right) = match config.blend_law {
        CenterBlendLaw::ConstantPower => {
            let e_l = phantom_weight * left_weight;
            let e_c = discrete_weight;
            let e_r = phantom_weight * right_weight;
            (e_l.sqrt(), e_c.sqrt(), e_r.sqrt())
        }
        CenterBlendLaw::LinearAmplitude => {
            let lin_l = 0.5 * (1.0 - p);
            let lin_r = 0.5 * (1.0 + p);
            (
                phantom_weight * lin_l,
                discrete_weight,
                phantom_weight * lin_r,
            )
        }
        CenterBlendLaw::CompensatedPower => {
            let trim_linear = db_to_linear(config.center_trim_db);
            let e_l = phantom_weight * left_weight;
            let e_c = discrete_weight;
            let e_r = phantom_weight * right_weight;
            let mut g_l = e_l.sqrt();
            let mut g_c = e_c.sqrt() * trim_linear;
            let mut g_r = e_r.sqrt();
            if config.normalize_energy {
                let norm = (g_l * g_l + g_c * g_c + g_r * g_r).sqrt();
                if norm > EPSILON_ZERO {
                    g_l /= norm;
                    g_c /= norm;
                    g_r /= norm;
                }
            }
            (g_l, g_c, g_r)
        }
    };

    left = sanitize_small_zero(left);
    center = sanitize_small_zero(center);
    right = sanitize_small_zero(right);

    let left_energy = sanitize_small_zero(left * left);
    let center_energy = sanitize_small_zero(center * center);
    let right_energy = sanitize_small_zero(right * right);
    let total_energy = sanitize_zero(left_energy + center_energy + right_energy);
    let total_amplitude = sanitize_zero(left + center + right);

    let (phantom_ratio, discrete_center_ratio) = if total_energy > EPSILON_ZERO {
        (
            sanitize_small_zero((left_energy + right_energy) / total_energy),
            sanitize_small_zero(center_energy / total_energy),
        )
    } else {
        (0.0, 0.0)
    };

    Ok(LcrGainFrame {
        left,
        center,
        right,
        left_energy,
        center_energy,
        right_energy,
        total_energy,
        total_amplitude,
        phantom_ratio,
        discrete_center_ratio,
    })
}

pub fn compute_phantom_energy_split(
    front_half_angle_deg: f64,
    pan: f64,
) -> Result<(f64, f64), CenterDivergenceError> {
    if !front_half_angle_deg.is_finite() {
        return Err(CenterDivergenceError::NonFiniteInput {
            field: "front_half_angle_deg",
        });
    }
    if !(MIN_FRONT_HALF_ANGLE_DEG..=MAX_FRONT_HALF_ANGLE_DEG).contains(&front_half_angle_deg) {
        return Err(CenterDivergenceError::InvalidCenterAngle {
            angle_deg: front_half_angle_deg,
        });
    }
    ensure_finite_range("pan", pan, -1.0, 1.0)?;

    let half_rad = front_half_angle_deg.to_radians();
    let source_rad = pan * half_rad;
    let cos_angle = half_rad.cos();
    let sin_angle = half_rad.sin();
    let source_x = source_rad.sin();
    let source_y = source_rad.cos();

    let det = 2.0 * sin_angle * cos_angle;
    if det.abs() <= EPSILON_ZERO {
        return Ok((0.5, 0.5));
    }

    let raw_l = (source_y * sin_angle - source_x * cos_angle) / det;
    let raw_r = (source_y * sin_angle + source_x * cos_angle) / det;
    let clamped_l = raw_l.max(0.0);
    let clamped_r = raw_r.max(0.0);
    let norm = (clamped_l * clamped_l + clamped_r * clamped_r).sqrt();
    if norm <= EPSILON_ZERO {
        return Ok((0.5, 0.5));
    }
    let g_l = sanitize_small_zero(clamped_l / norm);
    let g_r = sanitize_small_zero(clamped_r / norm);
    Ok((g_l * g_l, g_r * g_r))
}

pub fn evaluate_center_phantom_transition(
    base_config: &DivergenceConfig,
    steps: usize,
    tolerance: f64,
) -> Result<CenterPhantomTransitionMetrics, CenterDivergenceError> {
    base_config.validate()?;
    if !(MIN_SWEEP_STEPS..=MAX_SWEEP_STEPS).contains(&steps) {
        return Err(CenterDivergenceError::InvalidStepCount { steps });
    }
    if !tolerance.is_finite() || tolerance <= 0.0 {
        return Err(CenterDivergenceError::InvalidTolerance { tolerance });
    }

    let mut max_energy_deviation = 0.0_f64;
    let mut min_total_energy = f64::INFINITY;
    let mut max_total_energy = f64::NEG_INFINITY;
    let mut prev_center = f64::INFINITY;
    let mut prev_phantom = f64::NEG_INFINITY;
    let mut is_center_monotonic_decreasing = true;
    let mut is_phantom_monotonic_increasing = true;
    let mut endpoint_discrete_center_error = 0.0_f64;
    let mut endpoint_phantom_center_error = 0.0_f64;
    let mut symmetry_error = 0.0_f64;

    let last = (steps - 1) as f64;
    for idx in 0..steps {
        let div = (idx as f64) / last;
        let cfg = DivergenceConfig {
            divergence: div,
            pan: 0.0,
            ..*base_config
        };
        let frame = compute_lcr_gains(&cfg)?;

        let deviation = (frame.total_energy - 1.0).abs();
        if deviation > max_energy_deviation {
            max_energy_deviation = deviation;
        }
        if frame.total_energy < min_total_energy {
            min_total_energy = frame.total_energy;
        }
        if frame.total_energy > max_total_energy {
            max_total_energy = frame.total_energy;
        }

        if frame.center > prev_center + 1.0e-12 {
            is_center_monotonic_decreasing = false;
        }
        let phantom_side = 0.5 * (frame.left + frame.right);
        if phantom_side + 1.0e-12 < prev_phantom {
            is_phantom_monotonic_increasing = false;
        }
        prev_center = frame.center;
        prev_phantom = phantom_side;

        let sym = (frame.left - frame.right).abs();
        if sym > symmetry_error {
            symmetry_error = sym;
        }

        if idx == 0 {
            endpoint_discrete_center_error = (frame.center - 1.0)
                .abs()
                .max(frame.left.abs())
                .max(frame.right.abs());
        }
        if idx + 1 == steps {
            let expected_side = match base_config.blend_law {
                CenterBlendLaw::LinearAmplitude => 0.5,
                CenterBlendLaw::ConstantPower | CenterBlendLaw::CompensatedPower => {
                    core::f64::consts::FRAC_1_SQRT_2
                }
            };
            endpoint_phantom_center_error = frame
                .center
                .abs()
                .max((frame.left - expected_side).abs())
                .max((frame.right - expected_side).abs());
        }
    }

    Ok(CenterPhantomTransitionMetrics {
        steps,
        max_energy_deviation: sanitize_zero(max_energy_deviation),
        min_total_energy: sanitize_zero(min_total_energy),
        max_total_energy: sanitize_zero(max_total_energy),
        is_center_monotonic_decreasing,
        is_phantom_monotonic_increasing,
        endpoint_discrete_center_error: sanitize_zero(endpoint_discrete_center_error),
        endpoint_phantom_center_error: sanitize_zero(endpoint_phantom_center_error),
        symmetry_error: sanitize_zero(symmetry_error),
        energy_within_tolerance: max_energy_deviation <= tolerance,
    })
}

pub fn db_to_linear(db: f64) -> f64 {
    sanitize_zero(10.0_f64.powf(db / 20.0))
}

pub fn linear_to_db(linear: f64) -> Result<f64, CenterDivergenceError> {
    if !linear.is_finite() {
        return Err(CenterDivergenceError::NonFiniteInput { field: "linear" });
    }
    if linear <= 0.0 {
        return Err(CenterDivergenceError::OutOfRange {
            field: "linear",
            value: linear,
            min: EPSILON_ZERO,
            max: f64::MAX,
        });
    }
    Ok(sanitize_zero(20.0 * linear.log10()))
}

fn ensure_finite_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), CenterDivergenceError> {
    if !value.is_finite() {
        return Err(CenterDivergenceError::NonFiniteInput { field });
    }
    if value < min || value > max {
        return Err(CenterDivergenceError::OutOfRange {
            field,
            value,
            min,
            max,
        });
    }
    Ok(())
}

fn sanitize_zero(v: f64) -> f64 {
    if v == 0.0 { 0.0 } else { v }
}

fn sanitize_small_zero(v: f64) -> f64 {
    if v.abs() < EPSILON_ZERO { 0.0 } else { v }
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests;
