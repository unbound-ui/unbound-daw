use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::PI;
use std::fmt;

const EPSILON_NORM: f64 = 1e-12;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const MAX_RING_POINTS: usize = 64;
const MAX_SPREAD_DEG: f64 = 180.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VbapSpreadError {
    NonFiniteValue(&'static str),
    ZeroDirectionVector,
    InvalidSpreadRange,
    InvalidRingCount,
    InvalidWeightProfile,
    InvalidAngleThreshold,
    InvalidPoleProtectionConfig,
    InvalidSpeakerLayout,
    DuplicateSpeakerId(u16),
    DegenerateEnergyNorm,
}

impl VbapSpreadError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::NonFiniteValue(_) => "输入数值包含非法非有限值",
            Self::ZeroDirectionVector => "声源方向向量长度为零，无法归一化",
            Self::InvalidSpreadRange => "扩散系数或宽度参数超出有效范围",
            Self::InvalidRingCount => "虚拟声源环点数超出允许范围",
            Self::InvalidWeightProfile => "中心与环路能量权重配置非法",
            Self::InvalidAngleThreshold => "角度阈值参数超出合法范围",
            Self::InvalidPoleProtectionConfig => "极点退化保护配置参数非法",
            Self::InvalidSpeakerLayout => "扬声器布局通道数量不足以进行投射",
            Self::DuplicateSpeakerId(_) => "扬声器布局存在重复的通道标识",
            Self::DegenerateEnergyNorm => "归一化能量范数为零，无法分配增益",
        }
    }
}

impl fmt::Display for VbapSpreadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteValue(field) => write!(f, "{}：{}", self.message_zh(), field),
            Self::DuplicateSpeakerId(id) => write!(f, "{}：通道 {}", self.message_zh(), id),
            _ => f.write_str(self.message_zh()),
        }
    }
}

impl Error for VbapSpreadError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub fn new(x: f64, y: f64, z: f64) -> Result<Self, VbapSpreadError> {
        Ok(Self {
            x: sanitize_finite(x, "x")?,
            y: sanitize_finite(y, "y")?,
            z: sanitize_finite(z, "z")?,
        })
    }

    pub fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    pub fn cross(self, other: Self) -> Self {
        Self {
            x: clear_neg_zero(self.y * other.z - self.z * other.y),
            y: clear_neg_zero(self.z * other.x - self.x * other.z),
            z: clear_neg_zero(self.x * other.y - self.y * other.x),
        }
    }

    pub fn norm(self) -> f64 {
        self.dot(self).sqrt()
    }

    pub fn normalize(self) -> Result<Self, VbapSpreadError> {
        let len = self.norm();
        if !len.is_finite() || len <= EPSILON_NORM {
            return Err(VbapSpreadError::ZeroDirectionVector);
        }
        Ok(Self {
            x: clear_neg_zero(self.x / len),
            y: clear_neg_zero(self.y / len),
            z: clear_neg_zero(self.z / len),
        })
    }

    pub fn scale(self, factor: f64) -> Self {
        Self {
            x: clear_neg_zero(self.x * factor),
            y: clear_neg_zero(self.y * factor),
            z: clear_neg_zero(self.z * factor),
        }
    }

    pub fn add(self, other: Self) -> Self {
        Self {
            x: clear_neg_zero(self.x + other.x),
            y: clear_neg_zero(self.y + other.y),
            z: clear_neg_zero(self.z + other.z),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SphericalDirection {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
}

impl SphericalDirection {
    pub fn new(azimuth_deg: f64, elevation_deg: f64) -> Result<Self, VbapSpreadError> {
        let az = sanitize_finite(azimuth_deg, "azimuth_deg")?;
        let el = sanitize_finite(elevation_deg, "elevation_deg")?;
        if !(-90.0..=90.0).contains(&el) {
            return Err(VbapSpreadError::InvalidAngleThreshold);
        }
        Ok(Self {
            azimuth_deg: normalize_azimuth_deg(az),
            elevation_deg: clear_neg_zero(el),
        })
    }

    pub fn to_unit_vec3(self) -> Result<Vec3, VbapSpreadError> {
        let az = self.azimuth_deg.to_radians();
        let el = self.elevation_deg.to_radians();
        let cos_el = el.cos();
        let raw = Vec3::new(cos_el * az.sin(), cos_el * az.cos(), el.sin())?;
        raw.normalize()
    }

    pub fn from_unit_vec3(dir: Vec3) -> Result<Self, VbapSpreadError> {
        let unit = dir.normalize()?;
        let clamped_z = unit.z.clamp(-1.0, 1.0);
        let elevation_deg = clear_neg_zero(clamped_z.asin().to_degrees());
        let horiz = (unit.x * unit.x + unit.y * unit.y).sqrt();
        let azimuth_deg = if horiz <= EPSILON_NORM {
            0.0
        } else {
            normalize_azimuth_deg(unit.x.atan2(unit.y).to_degrees())
        };
        Ok(Self {
            azimuth_deg,
            elevation_deg,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AswCurve {
    Linear,
    Quadratic,
    Smoothstep,
    PerceptualLog,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RingDistributionMode {
    SingleCenterPlusRing,
    DualConcentricRings,
    EquatorialHorizontalOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EnergyNormPolicy {
    ConstantPowerL2,
    ConstantAmplitudeL1,
    HybridWeighted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PoleProtectionMode {
    CollapseToCenter,
    BlendFixedReferenceBasis,
    CapSpreadToPolarLimit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PoleHemisphere {
    Equatorial,
    NorthZenith,
    SouthNadir,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PoleProtectionConfig {
    pub mode: PoleProtectionMode,
    pub start_elevation_deg: f64,
    pub full_elevation_deg: f64,
    pub polar_spread_cap_deg: f64,
}

impl Default for PoleProtectionConfig {
    fn default() -> Self {
        Self {
            mode: PoleProtectionMode::BlendFixedReferenceBasis,
            start_elevation_deg: 72.0,
            full_elevation_deg: 88.0,
            polar_spread_cap_deg: 24.0,
        }
    }
}

impl PoleProtectionConfig {
    pub fn validate(&self) -> Result<(), VbapSpreadError> {
        let start = sanitize_finite(self.start_elevation_deg, "start_elevation_deg")?;
        let full = sanitize_finite(self.full_elevation_deg, "full_elevation_deg")?;
        let cap = sanitize_finite(self.polar_spread_cap_deg, "polar_spread_cap_deg")?;
        if !(0.0..90.0).contains(&start) || !(start..=90.0).contains(&full) || full <= start {
            return Err(VbapSpreadError::InvalidPoleProtectionConfig);
        }
        if !(0.0..=MAX_SPREAD_DEG).contains(&cap) {
            return Err(VbapSpreadError::InvalidPoleProtectionConfig);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpreadConfig {
    pub ring_points: usize,
    pub max_spread_deg: f64,
    pub center_weight_ratio: f64,
    pub inner_ring_radius_ratio: f64,
    pub hybrid_correlation: f64,
    pub curve: AswCurve,
    pub mode: RingDistributionMode,
    pub norm_policy: EnergyNormPolicy,
    pub pole_protection: PoleProtectionConfig,
}

impl Default for SpreadConfig {
    fn default() -> Self {
        Self {
            ring_points: 8,
            max_spread_deg: 90.0,
            center_weight_ratio: 0.35,
            inner_ring_radius_ratio: 0.5,
            hybrid_correlation: 0.5,
            curve: AswCurve::Smoothstep,
            mode: RingDistributionMode::SingleCenterPlusRing,
            norm_policy: EnergyNormPolicy::ConstantPowerL2,
            pole_protection: PoleProtectionConfig::default(),
        }
    }
}

impl SpreadConfig {
    pub fn validate(&self) -> Result<(), VbapSpreadError> {
        if self.ring_points == 0 || self.ring_points > MAX_RING_POINTS {
            return Err(VbapSpreadError::InvalidRingCount);
        }
        let max_deg = sanitize_finite(self.max_spread_deg, "max_spread_deg")?;
        if !(0.0..=MAX_SPREAD_DEG).contains(&max_deg) {
            return Err(VbapSpreadError::InvalidAngleThreshold);
        }
        let center_ratio = sanitize_finite(self.center_weight_ratio, "center_weight_ratio")?;
        if !(0.0..=1.0).contains(&center_ratio) {
            return Err(VbapSpreadError::InvalidWeightProfile);
        }
        let inner_ratio = sanitize_finite(self.inner_ring_radius_ratio, "inner_ring_radius_ratio")?;
        if !(0.1..=0.95).contains(&inner_ratio) {
            return Err(VbapSpreadError::InvalidWeightProfile);
        }
        let corr = sanitize_finite(self.hybrid_correlation, "hybrid_correlation")?;
        if !(0.0..=1.0).contains(&corr) {
            return Err(VbapSpreadError::InvalidWeightProfile);
        }
        self.pole_protection.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PoleProtectionReport {
    pub active: bool,
    pub pole_distance_deg: f64,
    pub blend_factor: f64,
    pub hemisphere: PoleHemisphere,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VirtualSourcePoint {
    pub direction: Vec3,
    pub spherical: SphericalDirection,
    pub weight: f64,
    pub ring_index: u8,
    pub slot_index: u16,
    pub is_center: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VirtualSourceRingPlan {
    pub primary_direction: Vec3,
    pub requested_spread: f64,
    pub effective_asw_deg: f64,
    pub l1_weight_sum: f64,
    pub l2_energy_sum: f64,
    pub pole_report: PoleProtectionReport,
    pub points: Vec<VirtualSourcePoint>,
}

impl VirtualSourceRingPlan {
    pub fn fnv1a_64_digest(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv_mix_f64(hash, self.primary_direction.x);
        hash = fnv_mix_f64(hash, self.primary_direction.y);
        hash = fnv_mix_f64(hash, self.primary_direction.z);
        hash = fnv_mix_f64(hash, self.requested_spread);
        hash = fnv_mix_f64(hash, self.effective_asw_deg);
        hash = fnv_mix_f64(hash, self.l1_weight_sum);
        hash = fnv_mix_f64(hash, self.l2_energy_sum);
        hash = fnv_mix_u64(hash, u64::from(self.pole_report.active));
        hash = fnv_mix_f64(hash, self.pole_report.blend_factor);
        hash = fnv_mix_u64(hash, self.points.len() as u64);
        for point in &self.points {
            hash = fnv_mix_f64(hash, point.direction.x);
            hash = fnv_mix_f64(hash, point.direction.y);
            hash = fnv_mix_f64(hash, point.direction.z);
            hash = fnv_mix_f64(hash, point.weight);
            hash = fnv_mix_u64(hash, u64::from(point.ring_index));
            hash = fnv_mix_u64(hash, u64::from(point.slot_index));
        }
        hash
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeakerSlot {
    pub channel_id: u16,
    pub direction: Vec3,
    pub label: &'static str,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerProjectionResult {
    pub speaker_gains: BTreeMap<u16, f64>,
    pub speaker_energies: BTreeMap<u16, f64>,
    pub total_speaker_energy: f64,
    pub active_speaker_count: usize,
    pub energy_conservation_error: f64,
    pub digest: u64,
}

#[derive(Debug, Clone)]
pub struct VbapSpreadRingEngine {
    config: SpreadConfig,
    speakers: BTreeMap<u16, SpeakerSlot>,
}

impl VbapSpreadRingEngine {
    pub fn new(config: SpreadConfig) -> Result<Self, VbapSpreadError> {
        config.validate()?;
        Ok(Self {
            config,
            speakers: BTreeMap::new(),
        })
    }

    pub fn with_speakers(
        config: SpreadConfig,
        slots: &[SpeakerSlot],
    ) -> Result<Self, VbapSpreadError> {
        let mut engine = Self::new(config)?;
        engine.set_speakers(slots)?;
        Ok(engine)
    }

    pub fn config(&self) -> SpreadConfig {
        self.config
    }

    pub fn set_speakers(&mut self, slots: &[SpeakerSlot]) -> Result<(), VbapSpreadError> {
        if slots.len() < 2 {
            return Err(VbapSpreadError::InvalidSpeakerLayout);
        }
        let mut seen = BTreeSet::new();
        let mut map = BTreeMap::new();
        for slot in slots {
            if !seen.insert(slot.channel_id) {
                return Err(VbapSpreadError::DuplicateSpeakerId(slot.channel_id));
            }
            let unit = slot.direction.normalize()?;
            map.insert(
                slot.channel_id,
                SpeakerSlot {
                    channel_id: slot.channel_id,
                    direction: unit,
                    label: slot.label,
                },
            );
        }
        self.speakers = map;
        Ok(())
    }

    pub fn build_ring(
        &self,
        primary: Vec3,
        spread: f64,
    ) -> Result<VirtualSourceRingPlan, VbapSpreadError> {
        build_virtual_source_ring(primary, spread, self.config)
    }

    pub fn project_ring(
        &self,
        primary: Vec3,
        spread: f64,
    ) -> Result<SpeakerProjectionResult, VbapSpreadError> {
        if self.speakers.len() < 2 {
            return Err(VbapSpreadError::InvalidSpeakerLayout);
        }
        let plan = self.build_ring(primary, spread)?;
        project_virtual_ring_to_speakers(&plan, &self.speakers)
    }
}

pub fn evaluate_asw_curve(spread: f64, curve: AswCurve) -> Result<f64, VbapSpreadError> {
    let s = sanitize_finite(spread, "spread")?;
    if !(0.0..=1.0).contains(&s) {
        return Err(VbapSpreadError::InvalidSpreadRange);
    }
    let shaped = match curve {
        AswCurve::Linear => s,
        AswCurve::Quadratic => s * s,
        AswCurve::Smoothstep => s * s * (3.0 - 2.0 * s),
        AswCurve::PerceptualLog => (1.0 + 9.0 * s).ln() / 10.0_f64.ln(),
    };
    Ok(clear_neg_zero(shaped.clamp(0.0, 1.0)))
}

pub fn build_virtual_source_ring(
    primary: Vec3,
    spread: f64,
    config: SpreadConfig,
) -> Result<VirtualSourceRingPlan, VbapSpreadError> {
    config.validate()?;
    let unit = primary.normalize()?;
    let s = sanitize_finite(spread, "spread")?;
    if !(0.0..=1.0).contains(&s) {
        return Err(VbapSpreadError::InvalidSpreadRange);
    }

    let curved = evaluate_asw_curve(s, config.curve)?;
    let raw_radius_deg = curved * config.max_spread_deg;
    let pole_report = evaluate_pole_protection(unit, config.pole_protection);

    let effective_radius_deg = match config.pole_protection.mode {
        PoleProtectionMode::CollapseToCenter => {
            clear_neg_zero(raw_radius_deg * (1.0 - pole_report.blend_factor))
        }
        PoleProtectionMode::BlendFixedReferenceBasis => raw_radius_deg,
        PoleProtectionMode::CapSpreadToPolarLimit => {
            let blended_cap = raw_radius_deg * (1.0 - pole_report.blend_factor)
                + config
                    .pole_protection
                    .polar_spread_cap_deg
                    .min(raw_radius_deg)
                    * pole_report.blend_factor;
            clear_neg_zero(blended_cap)
        }
    };

    if effective_radius_deg <= 1e-9 || s <= 1e-9 {
        let spherical = SphericalDirection::from_unit_vec3(unit)?;
        let point = VirtualSourcePoint {
            direction: unit,
            spherical,
            weight: 1.0,
            ring_index: 0,
            slot_index: 0,
            is_center: true,
        };
        return Ok(VirtualSourceRingPlan {
            primary_direction: unit,
            requested_spread: s,
            effective_asw_deg: 0.0,
            l1_weight_sum: 1.0,
            l2_energy_sum: 1.0,
            pole_report,
            points: vec![point],
        });
    }

    let mut raw_points: Vec<(Vec3, f64, u8, u16, bool)> = Vec::new();
    let radius_rad = effective_radius_deg.to_radians();
    let ring_weight_total = (1.0 - config.center_weight_ratio).max(0.0);

    match config.mode {
        RingDistributionMode::SingleCenterPlusRing => {
            if config.center_weight_ratio > 0.0 {
                raw_points.push((unit, config.center_weight_ratio, 0, 0, true));
            }
            let (tangent_u, tangent_v) = build_tangent_basis(unit, pole_report)?;
            let per_pt = ring_weight_total / (config.ring_points as f64);
            let sin_r = radius_rad.sin();
            let cos_r = radius_rad.cos();
            for idx in 0..config.ring_points {
                let phi = 2.0 * PI * (idx as f64) / (config.ring_points as f64);
                let dir = unit
                    .scale(cos_r)
                    .add(tangent_u.scale(sin_r * phi.cos()))
                    .add(tangent_v.scale(sin_r * phi.sin()))
                    .normalize()?;
                raw_points.push((dir, per_pt, 1, idx as u16, false));
            }
        }
        RingDistributionMode::DualConcentricRings => {
            if config.center_weight_ratio > 0.0 {
                raw_points.push((unit, config.center_weight_ratio, 0, 0, true));
            }
            let (tangent_u, tangent_v) = build_tangent_basis(unit, pole_report)?;
            let inner_count = config.ring_points.div_ceil(2);
            let outer_count = config.ring_points;
            let inner_r = radius_rad * config.inner_ring_radius_ratio;
            let inner_total = ring_weight_total * 0.4;
            let outer_total = ring_weight_total * 0.6;
            let inner_w = inner_total / (inner_count as f64);
            let outer_w = outer_total / (outer_count as f64);

            for idx in 0..inner_count {
                let phi = 2.0 * PI * (idx as f64) / (inner_count as f64);
                let dir = unit
                    .scale(inner_r.cos())
                    .add(tangent_u.scale(inner_r.sin() * phi.cos()))
                    .add(tangent_v.scale(inner_r.sin() * phi.sin()))
                    .normalize()?;
                raw_points.push((dir, inner_w, 1, idx as u16, false));
            }
            let phase_offset = PI / (outer_count as f64);
            for idx in 0..outer_count {
                let phi = phase_offset + 2.0 * PI * (idx as f64) / (outer_count as f64);
                let dir = unit
                    .scale(radius_rad.cos())
                    .add(tangent_u.scale(radius_rad.sin() * phi.cos()))
                    .add(tangent_v.scale(radius_rad.sin() * phi.sin()))
                    .normalize()?;
                raw_points.push((dir, outer_w, 2, idx as u16, false));
            }
        }
        RingDistributionMode::EquatorialHorizontalOnly => {
            let base_sph = SphericalDirection::from_unit_vec3(unit)?;
            let base_az = base_sph.azimuth_deg;
            let base_el = base_sph.elevation_deg;
            let center_dir = SphericalDirection::new(base_az, base_el)?.to_unit_vec3()?;
            if config.center_weight_ratio > 0.0 {
                raw_points.push((center_dir, config.center_weight_ratio, 0, 0, true));
            }
            let per_pt = ring_weight_total / (config.ring_points as f64);
            for idx in 0..config.ring_points {
                let offset_frac = if config.ring_points == 1 {
                    0.0
                } else {
                    (idx as f64) / ((config.ring_points - 1) as f64) * 2.0 - 1.0
                };
                let az = normalize_azimuth_deg(base_az + offset_frac * effective_radius_deg);
                let dir = SphericalDirection::new(az, base_el)?.to_unit_vec3()?;
                raw_points.push((dir, per_pt, 1, idx as u16, false));
            }
        }
    }

    let weights: Vec<f64> = raw_points.iter().map(|p| p.1).collect();
    let normalized = normalize_weights(&weights, config.norm_policy, config.hybrid_correlation)?;

    let mut points = Vec::with_capacity(raw_points.len());
    let mut l1_sum = 0.0;
    let mut l2_sum = 0.0;
    for (entry, weight) in raw_points.into_iter().zip(normalized.into_iter()) {
        let spherical = SphericalDirection::from_unit_vec3(entry.0)?;
        l1_sum += weight;
        l2_sum += weight * weight;
        points.push(VirtualSourcePoint {
            direction: entry.0,
            spherical,
            weight,
            ring_index: entry.2,
            slot_index: entry.3,
            is_center: entry.4,
        });
    }

    Ok(VirtualSourceRingPlan {
        primary_direction: unit,
        requested_spread: s,
        effective_asw_deg: clear_neg_zero(effective_radius_deg),
        l1_weight_sum: clear_neg_zero(l1_sum),
        l2_energy_sum: clear_neg_zero(l2_sum),
        pole_report,
        points,
    })
}

pub fn evaluate_pole_protection(unit: Vec3, config: PoleProtectionConfig) -> PoleProtectionReport {
    let clamped_z = unit.z.clamp(-1.0, 1.0);
    let elev_abs = clamped_z.asin().to_degrees().abs();
    let pole_distance_deg = clear_neg_zero((90.0 - elev_abs).max(0.0));
    let hemisphere = if elev_abs < config.start_elevation_deg {
        PoleHemisphere::Equatorial
    } else if clamped_z >= 0.0 {
        PoleHemisphere::NorthZenith
    } else {
        PoleHemisphere::SouthNadir
    };

    if elev_abs <= config.start_elevation_deg {
        return PoleProtectionReport {
            active: false,
            pole_distance_deg,
            blend_factor: 0.0,
            hemisphere: PoleHemisphere::Equatorial,
        };
    }

    let span = (config.full_elevation_deg - config.start_elevation_deg).max(EPSILON_NORM);
    let t = ((elev_abs - config.start_elevation_deg) / span).clamp(0.0, 1.0);
    let smooth = t * t * (3.0 - 2.0 * t);

    PoleProtectionReport {
        active: true,
        pole_distance_deg,
        blend_factor: clear_neg_zero(smooth),
        hemisphere,
    }
}

pub fn normalize_weights(
    raw: &[f64],
    policy: EnergyNormPolicy,
    hybrid_correlation: f64,
) -> Result<Vec<f64>, VbapSpreadError> {
    if raw.is_empty() {
        return Err(VbapSpreadError::DegenerateEnergyNorm);
    }
    let mut sum_l1 = 0.0;
    let mut sum_l2_sq = 0.0;
    for &w in raw {
        let v = sanitize_finite(w, "weight")?;
        if v < 0.0 {
            return Err(VbapSpreadError::InvalidWeightProfile);
        }
        sum_l1 += v;
        sum_l2_sq += v * v;
    }
    let norm_l2 = sum_l2_sq.sqrt();
    if sum_l1 <= EPSILON_NORM || norm_l2 <= EPSILON_NORM {
        return Err(VbapSpreadError::DegenerateEnergyNorm);
    }

    let scale = match policy {
        EnergyNormPolicy::ConstantPowerL2 => 1.0 / norm_l2,
        EnergyNormPolicy::ConstantAmplitudeL1 => 1.0 / sum_l1,
        EnergyNormPolicy::HybridWeighted => {
            let c = sanitize_finite(hybrid_correlation, "hybrid_correlation")?.clamp(0.0, 1.0);
            let denom = (1.0 - c) * norm_l2 + c * sum_l1;
            if denom <= EPSILON_NORM {
                return Err(VbapSpreadError::DegenerateEnergyNorm);
            }
            1.0 / denom
        }
    };

    Ok(raw.iter().map(|&w| clear_neg_zero(w * scale)).collect())
}

pub fn project_virtual_ring_to_speakers(
    plan: &VirtualSourceRingPlan,
    speakers: &BTreeMap<u16, SpeakerSlot>,
) -> Result<SpeakerProjectionResult, VbapSpreadError> {
    if speakers.len() < 2 {
        return Err(VbapSpreadError::InvalidSpeakerLayout);
    }

    let mut speaker_energies: BTreeMap<u16, f64> = BTreeMap::new();
    for &id in speakers.keys() {
        speaker_energies.insert(id, 0.0);
    }

    for point in &plan.points {
        let point_gains = project_single_direction(point.direction, speakers)?;
        let energy_scale = point.weight * point.weight;
        for (id, g) in point_gains {
            if let Some(slot) = speaker_energies.get_mut(&id) {
                *slot += g * g * energy_scale;
            }
        }
    }

    let mut total_energy = 0.0;
    let mut speaker_gains = BTreeMap::new();
    let mut active_count = 0usize;
    let mut hash = FNV_OFFSET_BASIS;

    for (&id, &energy) in &speaker_energies {
        let clean_e = clear_neg_zero(energy.max(0.0));
        let gain = clear_neg_zero(clean_e.sqrt());
        total_energy += clean_e;
        if gain > 1e-6 {
            active_count += 1;
        }
        speaker_gains.insert(id, gain);
        hash = fnv_mix_u64(hash, u64::from(id));
        hash = fnv_mix_f64(hash, gain);
    }

    let conservation_error = clear_neg_zero((total_energy - plan.l2_energy_sum).abs());

    Ok(SpeakerProjectionResult {
        speaker_gains,
        speaker_energies,
        total_speaker_energy: clear_neg_zero(total_energy),
        active_speaker_count: active_count,
        energy_conservation_error: conservation_error,
        digest: hash,
    })
}

fn project_single_direction(
    direction: Vec3,
    speakers: &BTreeMap<u16, SpeakerSlot>,
) -> Result<BTreeMap<u16, f64>, VbapSpreadError> {
    let mut raw: Vec<(u16, f64)> = Vec::with_capacity(speakers.len());
    let mut sq_sum = 0.0;
    for (&id, slot) in speakers {
        let d = direction.dot(slot.direction).max(0.0);
        let shaped = d * d * d;
        if shaped > EPSILON_NORM {
            raw.push((id, shaped));
            sq_sum += shaped * shaped;
        }
    }

    let mut result = BTreeMap::new();
    if sq_sum <= EPSILON_NORM {
        let uniform = 1.0 / (speakers.len() as f64).sqrt();
        for &id in speakers.keys() {
            result.insert(id, uniform);
        }
        return Ok(result);
    }

    let inv_norm = 1.0 / sq_sum.sqrt();
    for (id, val) in raw {
        result.insert(id, clear_neg_zero(val * inv_norm));
    }
    Ok(result)
}

fn build_tangent_basis(
    unit: Vec3,
    pole_report: PoleProtectionReport,
) -> Result<(Vec3, Vec3), VbapSpreadError> {
    let world_up = Vec3 {
        x: 0.0,
        y: 0.0,
        z: 1.0,
    };
    let fixed_ref = Vec3 {
        x: 0.0,
        y: 1.0,
        z: 0.0,
    };

    let nominal = world_up.cross(unit);
    let nominal_len = nominal.norm();
    let base_ref = if nominal_len <= EPSILON_NORM {
        fixed_ref
    } else {
        nominal.scale(1.0 / nominal_len)
    };

    let blended_ref = if pole_report.active {
        let t = pole_report.blend_factor;
        let cand = base_ref.scale(1.0 - t).add(fixed_ref.scale(t));
        if cand.norm() <= EPSILON_NORM {
            fixed_ref
        } else {
            cand
        }
    } else {
        base_ref
    };

    let u_raw = blended_ref.cross(unit);
    let u = if u_raw.norm() <= EPSILON_NORM {
        let alt = Vec3 {
            x: 1.0,
            y: 0.0,
            z: 0.0,
        };
        alt.cross(unit).normalize()?
    } else {
        u_raw.normalize()?
    };
    let v = unit.cross(u).normalize()?;
    Ok((u, v))
}

fn normalize_azimuth_deg(az: f64) -> f64 {
    let mut wrapped = ((az + 180.0) % 360.0 + 360.0) % 360.0 - 180.0;
    if wrapped <= -180.0 {
        wrapped = 180.0;
    }
    clear_neg_zero(wrapped)
}

fn sanitize_finite(value: f64, field: &'static str) -> Result<f64, VbapSpreadError> {
    if !value.is_finite() {
        return Err(VbapSpreadError::NonFiniteValue(field));
    }
    Ok(clear_neg_zero(value))
}

fn clear_neg_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn fnv_mix_u64(mut hash: u64, val: u64) -> u64 {
    for b in val.to_le_bytes() {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv_mix_f64(hash: u64, val: f64) -> u64 {
    let clean = clear_neg_zero(val);
    fnv_mix_u64(hash, clean.to_bits())
}

#[cfg(test)]
mod tests;
