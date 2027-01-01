use std::collections::BTreeMap;
use std::error::Error;
use std::f64::consts::FRAC_PI_2;
use std::fmt::{self, Display, Formatter};

#[cfg(test)]
mod tests;

const MAX_REVERB_ZONES: usize = 64;
const MAX_PORTALS: usize = 128;
const MAX_ACTIVE_BLEND_ZONES: usize = 8;
const MIN_ZONE_HALF_EXTENT_M: f64 = 0.25;
const MAX_ZONE_HALF_EXTENT_M: f64 = 250.0;
const MIN_BLEND_MARGIN_M: f64 = 0.05;
const MAX_BLEND_MARGIN_M: f64 = 50.0;
const MIN_RT60_SECONDS: f64 = 0.05;
const MAX_RT60_SECONDS: f64 = 20.0;
const MIN_PRE_DELAY_MS: f64 = 0.0;
const MAX_PRE_DELAY_MS: f64 = 250.0;
const MIN_WET_DB_TRIM: f64 = -60.0;
const MAX_WET_DB_TRIM: f64 = 12.0;
const DEFAULT_AIR_SPEED_M_PER_S: f64 = 343.0;
const DENORMAL_THRESHOLD: f64 = 1e-20;
const MIN_FILTER_CUTOFF_HZ: f64 = 120.0;
const MAX_FILTER_CUTOFF_HZ: f64 = 20_000.0;
const MAX_PORTAL_DIMENSION_M: f64 = 120.0;
const MIN_PORTAL_DIMENSION_M: f64 = 0.1;
const WEIGHT_EPSILON: f64 = 1e-9;

fn sanitize_f64(value: f64, field: &'static str) -> Result<f64, SpatialBlendError> {
    if !value.is_finite() {
        return Err(SpatialBlendError::NonFiniteInput { field });
    }
    if value.abs() < DENORMAL_THRESHOLD {
        Ok(0.0)
    } else {
        Ok(value)
    }
}

fn clamp_unit(value: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    value.clamp(0.0, 1.0)
}

fn flush_denormal(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 0.0;
    }
    flush_denormal(10.0_f64.powf(db / 20.0))
}

fn fnv1a_step(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpatialBlendError {
    NonFiniteInput { field: &'static str },
    DuplicateZoneId { zone_id: u32 },
    DuplicatePortalId { portal_id: u32 },
    ZoneBudgetExceeded { count: usize, limit: usize },
    PortalBudgetExceeded { count: usize, limit: usize },
    InvalidZoneExtent { zone_id: u32 },
    InvalidBlendMargin { zone_id: u32 },
    InvalidReverbProfile { zone_id: u32 },
    UnknownPortalEndpoint { portal_id: u32, zone_id: u32 },
    SelfLoopPortal { portal_id: u32 },
    InvalidPortalOpening { portal_id: u32 },
    InvalidOcclusionFactor { portal_id: u32 },
    InvalidDryWetRatio,
    InvalidCrossfadePosition,
    InvalidWetTrimDb,
    EmptyZoneRegistry,
    ZeroZoneWeights,
    UnknownPortalId { portal_id: u32 },
}

impl SpatialBlendError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::NonFiniteInput { .. } => "输入字段包含非法数值（非有限值或无穷大）",
            Self::DuplicateZoneId { .. } => "混响区域编号重复，禁止重复注册",
            Self::DuplicatePortalId { .. } => "声学传送门编号重复，禁止重复注册",
            Self::ZoneBudgetExceeded { .. } => "混响区域数量超出系统上限",
            Self::PortalBudgetExceeded { .. } => "声学传送门数量超出系统上限",
            Self::InvalidZoneExtent { .. } => "混响区域几何半尺寸超出允许范围",
            Self::InvalidBlendMargin { .. } => "混响区域交叉淡化过渡宽度超出允许范围",
            Self::InvalidReverbProfile { .. } => "混响声学参数配置超出合法范围",
            Self::UnknownPortalEndpoint { .. } => "声学传送门引用的混响区域不存在",
            Self::SelfLoopPortal { .. } => "声学传送门两端不能指向同一混响区域",
            Self::InvalidPortalOpening { .. } => "声学传送门尺寸或开度比例超出合法范围",
            Self::InvalidOcclusionFactor { .. } => "声学传送门遮挡或衍射系数必须在 0 到 1 之间",
            Self::InvalidDryWetRatio => "干湿比参数必须在 0 到 1 之间",
            Self::InvalidCrossfadePosition => "交叉淡化位置参数必须在 0 到 1 之间",
            Self::InvalidWetTrimDb => "湿声增益微调值超出允许分贝范围",
            Self::EmptyZoneRegistry => "混响区域注册表为空，无法执行混合求解",
            Self::ZeroZoneWeights => "当前监听位置未命中任何有效混响区域权重",
            Self::UnknownPortalId { .. } => "指定的声学传送门编号不存在",
        }
    }
}

impl Display for SpatialBlendError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteInput { field } => {
                write!(f, "{}：{}", self.message_zh(), field)
            }
            Self::DuplicateZoneId { zone_id } => {
                write!(f, "{}：区域 {}", self.message_zh(), zone_id)
            }
            Self::DuplicatePortalId { portal_id } => {
                write!(f, "{}：传送门 {}", self.message_zh(), portal_id)
            }
            Self::ZoneBudgetExceeded { count, limit } => {
                write!(f, "{}（当前 {}，上限 {}）", self.message_zh(), count, limit)
            }
            Self::PortalBudgetExceeded { count, limit } => {
                write!(f, "{}（当前 {}，上限 {}）", self.message_zh(), count, limit)
            }
            Self::InvalidZoneExtent { zone_id }
            | Self::InvalidBlendMargin { zone_id }
            | Self::InvalidReverbProfile { zone_id } => {
                write!(f, "{}：区域 {}", self.message_zh(), zone_id)
            }
            Self::UnknownPortalEndpoint { portal_id, zone_id } => {
                write!(
                    f,
                    "{}：传送门 {} -> 区域 {}",
                    self.message_zh(),
                    portal_id,
                    zone_id
                )
            }
            Self::SelfLoopPortal { portal_id }
            | Self::InvalidPortalOpening { portal_id }
            | Self::InvalidOcclusionFactor { portal_id }
            | Self::UnknownPortalId { portal_id } => {
                write!(f, "{}：传送门 {}", self.message_zh(), portal_id)
            }
            Self::InvalidDryWetRatio
            | Self::InvalidCrossfadePosition
            | Self::InvalidWetTrimDb
            | Self::EmptyZoneRegistry
            | Self::ZeroZoneWeights => f.write_str(self.message_zh()),
        }
    }
}

impl Error for SpatialBlendError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub fn new(x: f64, y: f64, z: f64) -> Result<Self, SpatialBlendError> {
        Ok(Self {
            x: sanitize_f64(x, "x")?,
            y: sanitize_f64(y, "y")?,
            z: sanitize_f64(z, "z")?,
        })
    }

    pub fn validate(&self) -> Result<Self, SpatialBlendError> {
        Self::new(self.x, self.y, self.z)
    }

    pub fn distance_to(&self, other: &Self) -> f64 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        let dz = self.z - other.z;
        flush_denormal((dx * dx + dy * dy + dz * dz).sqrt())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrossfadeCurve {
    Linear,
    EqualPower,
    SmoothStep,
    QuinticHermite,
}

impl CrossfadeCurve {
    pub fn shape_progress(&self, raw_t: f64) -> Result<f64, SpatialBlendError> {
        let t = sanitize_f64(raw_t, "crossfade_t")?;
        if !(0.0..=1.0).contains(&t) {
            return Err(SpatialBlendError::InvalidCrossfadePosition);
        }
        let shaped = match self {
            Self::Linear => t,
            Self::EqualPower => (t * FRAC_PI_2).sin().powi(2),
            Self::SmoothStep => t * t * (3.0 - 2.0 * t),
            Self::QuinticHermite => t * t * t * (t * (t * 6.0 - 15.0) + 10.0),
        };
        Ok(clamp_unit(shaped))
    }

    pub fn evaluate_pair(&self, raw_t: f64) -> Result<(f64, f64), SpatialBlendError> {
        let t = sanitize_f64(raw_t, "crossfade_t")?;
        if !(0.0..=1.0).contains(&t) {
            return Err(SpatialBlendError::InvalidCrossfadePosition);
        }
        match self {
            Self::Linear => Ok((flush_denormal(1.0 - t), flush_denormal(t))),
            Self::EqualPower => {
                let angle = t * FRAC_PI_2;
                Ok((flush_denormal(angle.cos()), flush_denormal(angle.sin())))
            }
            Self::SmoothStep => {
                let s = t * t * (3.0 - 2.0 * t);
                Ok((flush_denormal(1.0 - s), flush_denormal(s)))
            }
            Self::QuinticHermite => {
                let s = t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
                Ok((flush_denormal(1.0 - s), flush_denormal(s)))
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ReverbZoneShape {
    Sphere { radius_m: f64 },
    AxisAlignedBox { half_extents_m: Vec3 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReverbZoneAcousticProfile {
    pub rt60_seconds: f64,
    pub pre_delay_ms: f64,
    pub early_reflection_gain: f64,
    pub late_tail_gain: f64,
    pub hf_damping_hz: f64,
    pub wet_trim_db: f64,
}

impl ReverbZoneAcousticProfile {
    pub fn validate(&self, zone_id: u32) -> Result<(), SpatialBlendError> {
        let rt60 = sanitize_f64(self.rt60_seconds, "rt60_seconds")?;
        let pre_delay = sanitize_f64(self.pre_delay_ms, "pre_delay_ms")?;
        let early = sanitize_f64(self.early_reflection_gain, "early_reflection_gain")?;
        let late = sanitize_f64(self.late_tail_gain, "late_tail_gain")?;
        let damping = sanitize_f64(self.hf_damping_hz, "hf_damping_hz")?;
        let trim = sanitize_f64(self.wet_trim_db, "wet_trim_db")?;

        if !(MIN_RT60_SECONDS..=MAX_RT60_SECONDS).contains(&rt60)
            || !(MIN_PRE_DELAY_MS..=MAX_PRE_DELAY_MS).contains(&pre_delay)
            || !(0.0..=1.0).contains(&early)
            || !(0.0..=1.0).contains(&late)
            || !(MIN_FILTER_CUTOFF_HZ..=MAX_FILTER_CUTOFF_HZ).contains(&damping)
            || !(MIN_WET_DB_TRIM..=MAX_WET_DB_TRIM).contains(&trim)
        {
            return Err(SpatialBlendError::InvalidReverbProfile { zone_id });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReverbZoneSpec {
    pub zone_id: u32,
    pub label_zh: String,
    pub center_m: Vec3,
    pub shape: ReverbZoneShape,
    pub blend_margin_m: f64,
    pub priority: i32,
    pub is_fallback: bool,
    pub profile: ReverbZoneAcousticProfile,
}

impl ReverbZoneSpec {
    pub fn validate(&self) -> Result<(), SpatialBlendError> {
        self.center_m.validate()?;
        let margin = sanitize_f64(self.blend_margin_m, "blend_margin_m")?;
        if !(MIN_BLEND_MARGIN_M..=MAX_BLEND_MARGIN_M).contains(&margin) {
            return Err(SpatialBlendError::InvalidBlendMargin {
                zone_id: self.zone_id,
            });
        }

        match self.shape {
            ReverbZoneShape::Sphere { radius_m } => {
                let r = sanitize_f64(radius_m, "radius_m")?;
                if !(MIN_ZONE_HALF_EXTENT_M..=MAX_ZONE_HALF_EXTENT_M).contains(&r) {
                    return Err(SpatialBlendError::InvalidZoneExtent {
                        zone_id: self.zone_id,
                    });
                }
            }
            ReverbZoneShape::AxisAlignedBox { half_extents_m } => {
                let h = half_extents_m.validate()?;
                let valid_x = (MIN_ZONE_HALF_EXTENT_M..=MAX_ZONE_HALF_EXTENT_M).contains(&h.x);
                let valid_y = (MIN_ZONE_HALF_EXTENT_M..=MAX_ZONE_HALF_EXTENT_M).contains(&h.y);
                let valid_z = (MIN_ZONE_HALF_EXTENT_M..=MAX_ZONE_HALF_EXTENT_M).contains(&h.z);
                if !valid_x || !valid_y || !valid_z {
                    return Err(SpatialBlendError::InvalidZoneExtent {
                        zone_id: self.zone_id,
                    });
                }
            }
        }

        self.profile.validate(self.zone_id)
    }

    pub fn signed_distance_m(&self, point_m: Vec3) -> f64 {
        match self.shape {
            ReverbZoneShape::Sphere { radius_m } => self.center_m.distance_to(&point_m) - radius_m,
            ReverbZoneShape::AxisAlignedBox { half_extents_m } => {
                let dx = (point_m.x - self.center_m.x).abs() - half_extents_m.x;
                let dy = (point_m.y - self.center_m.y).abs() - half_extents_m.y;
                let dz = (point_m.z - self.center_m.z).abs() - half_extents_m.z;
                let ox = dx.max(0.0);
                let oy = dy.max(0.0);
                let oz = dz.max(0.0);
                let outside = (ox * ox + oy * oy + oz * oz).sqrt();
                let inside = dx.max(dy).max(dz).min(0.0);
                flush_denormal(outside + inside)
            }
        }
    }

    pub fn influence_weight(&self, point_m: Vec3, curve: CrossfadeCurve) -> f64 {
        let sdf = self.signed_distance_m(point_m);
        if sdf <= 0.0 {
            return 1.0;
        }
        if sdf >= self.blend_margin_m {
            return 0.0;
        }
        let normalized = 1.0 - (sdf / self.blend_margin_m);
        curve.shape_progress(normalized).unwrap_or(0.0)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AcousticPortalSpec {
    pub portal_id: u32,
    pub zone_a: u32,
    pub zone_b: u32,
    pub center_m: Vec3,
    pub width_m: f64,
    pub height_m: f64,
    pub opening_ratio: f64,
    pub wall_occlusion: f64,
    pub diffraction_factor: f64,
}

impl AcousticPortalSpec {
    pub fn validate(&self, zones: &BTreeMap<u32, ReverbZoneSpec>) -> Result<(), SpatialBlendError> {
        self.center_m.validate()?;
        if self.zone_a == self.zone_b {
            return Err(SpatialBlendError::SelfLoopPortal {
                portal_id: self.portal_id,
            });
        }
        if !zones.contains_key(&self.zone_a) {
            return Err(SpatialBlendError::UnknownPortalEndpoint {
                portal_id: self.portal_id,
                zone_id: self.zone_a,
            });
        }
        if !zones.contains_key(&self.zone_b) {
            return Err(SpatialBlendError::UnknownPortalEndpoint {
                portal_id: self.portal_id,
                zone_id: self.zone_b,
            });
        }
        let w = sanitize_f64(self.width_m, "width_m")?;
        let h = sanitize_f64(self.height_m, "height_m")?;
        let open = sanitize_f64(self.opening_ratio, "opening_ratio")?;
        if !(MIN_PORTAL_DIMENSION_M..=MAX_PORTAL_DIMENSION_M).contains(&w)
            || !(MIN_PORTAL_DIMENSION_M..=MAX_PORTAL_DIMENSION_M).contains(&h)
            || !(0.0..=1.0).contains(&open)
        {
            return Err(SpatialBlendError::InvalidPortalOpening {
                portal_id: self.portal_id,
            });
        }
        let occ = sanitize_f64(self.wall_occlusion, "wall_occlusion")?;
        let diff = sanitize_f64(self.diffraction_factor, "diffraction_factor")?;
        if !(0.0..=1.0).contains(&occ) || !(0.0..=1.0).contains(&diff) {
            return Err(SpatialBlendError::InvalidOcclusionFactor {
                portal_id: self.portal_id,
            });
        }
        Ok(())
    }

    pub fn effective_area_m2(&self) -> f64 {
        flush_denormal(self.width_m * self.height_m * clamp_unit(self.opening_ratio))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PortalAcousticTransmission {
    pub portal_id: u32,
    pub zone_a: u32,
    pub zone_b: u32,
    pub direct_transmission: f64,
    pub diffraction_transmission: f64,
    pub combined_transmission: f64,
    pub effective_occlusion: f64,
    pub lowpass_cutoff_hz: f64,
    pub propagation_delay_ms: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DryWetMixPolicy {
    EqualPower,
    Linear,
    ConstantGainSum,
}

impl DryWetMixPolicy {
    pub fn compute_gains(
        &self,
        raw_dry_wet_ratio: f64,
        raw_wet_trim_db: f64,
    ) -> Result<DryWetMixGains, SpatialBlendError> {
        let ratio = sanitize_f64(raw_dry_wet_ratio, "dry_wet_ratio")?;
        if !(0.0..=1.0).contains(&ratio) {
            return Err(SpatialBlendError::InvalidDryWetRatio);
        }
        let trim_db = sanitize_f64(raw_wet_trim_db, "wet_trim_db")?;
        if !(MIN_WET_DB_TRIM..=MAX_WET_DB_TRIM).contains(&trim_db) {
            return Err(SpatialBlendError::InvalidWetTrimDb);
        }

        let wet_trim_linear = db_to_linear(trim_db);
        let (dry_base, wet_base) = match self {
            Self::EqualPower => {
                let angle = ratio * FRAC_PI_2;
                (angle.cos(), angle.sin())
            }
            Self::Linear => (1.0 - ratio, ratio),
            Self::ConstantGainSum => {
                let d = (1.0 - ratio).sqrt();
                let w = ratio.sqrt();
                let norm = (d + w).max(WEIGHT_EPSILON);
                (d / norm, w / norm)
            }
        };

        let dry_gain = flush_denormal(dry_base);
        let wet_gain = flush_denormal(wet_base * wet_trim_linear);
        let energy_sum = flush_denormal(dry_base * dry_base + wet_base * wet_base);

        Ok(DryWetMixGains {
            dry_gain,
            wet_gain,
            energy_sum,
            wet_trim_linear,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DryWetMixGains {
    pub dry_gain: f64,
    pub wet_gain: f64,
    pub energy_sum: f64,
    pub wet_trim_linear: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZoneBlendContribution {
    pub zone_id: u32,
    pub priority: i32,
    pub raw_weight: f64,
    pub normalized_weight: f64,
    pub portal_bleed_weight: f64,
    pub is_portal_fed: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BlendedReverbState {
    pub contributions: Vec<ZoneBlendContribution>,
    pub active_zone_count: usize,
    pub dominant_zone_id: u32,
    pub blended_rt60_seconds: f64,
    pub blended_pre_delay_ms: f64,
    pub blended_early_reflection_gain: f64,
    pub blended_late_tail_gain: f64,
    pub blended_hf_damping_hz: f64,
    pub effective_wet_trim_db: f64,
    pub effective_lowpass_cutoff_hz: f64,
    pub dry_wet_gains: DryWetMixGains,
    pub total_weight_sum: f64,
    pub portal_transmissions: Vec<PortalAcousticTransmission>,
    pub fingerprint_fnv1a64: u64,
}

#[derive(Clone, Debug, Default)]
pub struct SpatialReverbZoneBlendSolver {
    zones: BTreeMap<u32, ReverbZoneSpec>,
    portals: BTreeMap<u32, AcousticPortalSpec>,
}

impl SpatialReverbZoneBlendSolver {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn zone_count(&self) -> usize {
        self.zones.len()
    }

    pub fn portal_count(&self) -> usize {
        self.portals.len()
    }

    pub fn register_zone(&mut self, zone: ReverbZoneSpec) -> Result<(), SpatialBlendError> {
        if self.zones.contains_key(&zone.zone_id) {
            return Err(SpatialBlendError::DuplicateZoneId {
                zone_id: zone.zone_id,
            });
        }
        if self.zones.len() >= MAX_REVERB_ZONES {
            return Err(SpatialBlendError::ZoneBudgetExceeded {
                count: self.zones.len() + 1,
                limit: MAX_REVERB_ZONES,
            });
        }
        zone.validate()?;
        self.zones.insert(zone.zone_id, zone);
        Ok(())
    }

    pub fn register_portal(&mut self, portal: AcousticPortalSpec) -> Result<(), SpatialBlendError> {
        if self.portals.contains_key(&portal.portal_id) {
            return Err(SpatialBlendError::DuplicatePortalId {
                portal_id: portal.portal_id,
            });
        }
        if self.portals.len() >= MAX_PORTALS {
            return Err(SpatialBlendError::PortalBudgetExceeded {
                count: self.portals.len() + 1,
                limit: MAX_PORTALS,
            });
        }
        portal.validate(&self.zones)?;
        self.portals.insert(portal.portal_id, portal);
        Ok(())
    }

    pub fn evaluate_portal(
        &self,
        portal_id: u32,
        listener_pos: Vec3,
        source_pos: Vec3,
    ) -> Result<PortalAcousticTransmission, SpatialBlendError> {
        listener_pos.validate()?;
        source_pos.validate()?;
        let portal = self
            .portals
            .get(&portal_id)
            .ok_or(SpatialBlendError::UnknownPortalId { portal_id })?;

        let dist_source_portal = source_pos.distance_to(&portal.center_m);
        let dist_portal_listener = portal.center_m.distance_to(&listener_pos);
        let total_path_m = dist_source_portal + dist_portal_listener;
        let propagation_delay_ms =
            flush_denormal((total_path_m / DEFAULT_AIR_SPEED_M_PER_S) * 1000.0);

        let area_factor = (portal.effective_area_m2() / 4.0).clamp(0.0, 1.0);
        let direct_transmission = clamp_unit(
            portal.opening_ratio
                * (1.0 - portal.wall_occlusion * 0.85)
                * (0.35 + 0.65 * area_factor),
        );
        let closed_residual = 1.0 - portal.opening_ratio;
        let diffraction_transmission =
            clamp_unit(closed_residual * portal.diffraction_factor * (1.0 - portal.wall_occlusion));
        let combined_transmission = clamp_unit(
            direct_transmission + diffraction_transmission * (1.0 - direct_transmission),
        );
        let effective_occlusion = clamp_unit(1.0 - combined_transmission);
        let cutoff_span = MAX_FILTER_CUTOFF_HZ - MIN_FILTER_CUTOFF_HZ;
        let lowpass_cutoff_hz =
            flush_denormal(MIN_FILTER_CUTOFF_HZ + cutoff_span * combined_transmission.powf(1.35));

        Ok(PortalAcousticTransmission {
            portal_id: portal.portal_id,
            zone_a: portal.zone_a,
            zone_b: portal.zone_b,
            direct_transmission,
            diffraction_transmission,
            combined_transmission,
            effective_occlusion,
            lowpass_cutoff_hz,
            propagation_delay_ms,
        })
    }

    pub fn solve(
        &self,
        listener_pos: Vec3,
        source_pos: Vec3,
        base_dry_wet_ratio: f64,
        curve: CrossfadeCurve,
        mix_policy: DryWetMixPolicy,
    ) -> Result<BlendedReverbState, SpatialBlendError> {
        listener_pos.validate()?;
        source_pos.validate()?;
        if self.zones.is_empty() {
            return Err(SpatialBlendError::EmptyZoneRegistry);
        }

        let mut direct_weights: BTreeMap<u32, f64> = BTreeMap::new();
        for (&zone_id, zone) in &self.zones {
            let w = zone.influence_weight(listener_pos, curve);
            if w > WEIGHT_EPSILON {
                direct_weights.insert(zone_id, w);
            }
        }

        if direct_weights.is_empty() {
            if let Some((&fallback_id, _)) = self.zones.iter().find(|(_, z)| z.is_fallback) {
                direct_weights.insert(fallback_id, 1.0);
            } else {
                return Err(SpatialBlendError::ZeroZoneWeights);
            }
        }

        let mut portal_transmissions = Vec::with_capacity(self.portals.len());
        let mut portal_bleed: BTreeMap<u32, f64> = BTreeMap::new();
        let mut max_portal_cutoff_hz = MIN_FILTER_CUTOFF_HZ;

        for &portal_id in self.portals.keys() {
            let tx = self.evaluate_portal(portal_id, listener_pos, source_pos)?;
            let a_active = direct_weights.get(&tx.zone_a).copied().unwrap_or(0.0);
            let b_active = direct_weights.get(&tx.zone_b).copied().unwrap_or(0.0);

            if a_active > WEIGHT_EPSILON && tx.combined_transmission > WEIGHT_EPSILON {
                let bleed = a_active * tx.combined_transmission * 0.5;
                let entry = portal_bleed.entry(tx.zone_b).or_insert(0.0);
                *entry = (*entry).max(bleed);
                max_portal_cutoff_hz = max_portal_cutoff_hz.max(tx.lowpass_cutoff_hz);
            }
            if b_active > WEIGHT_EPSILON && tx.combined_transmission > WEIGHT_EPSILON {
                let bleed = b_active * tx.combined_transmission * 0.5;
                let entry = portal_bleed.entry(tx.zone_a).or_insert(0.0);
                *entry = (*entry).max(bleed);
                max_portal_cutoff_hz = max_portal_cutoff_hz.max(tx.lowpass_cutoff_hz);
            }
            portal_transmissions.push(tx);
        }

        let mut candidates: Vec<ZoneBlendContribution> = Vec::new();
        for (&zone_id, zone) in &self.zones {
            let raw_w = direct_weights.get(&zone_id).copied().unwrap_or(0.0);
            let bleed_w = portal_bleed.get(&zone_id).copied().unwrap_or(0.0);
            let combined = raw_w + bleed_w;
            if combined > WEIGHT_EPSILON {
                candidates.push(ZoneBlendContribution {
                    zone_id,
                    priority: zone.priority,
                    raw_weight: raw_w,
                    normalized_weight: combined,
                    portal_bleed_weight: bleed_w,
                    is_portal_fed: raw_w <= WEIGHT_EPSILON && bleed_w > WEIGHT_EPSILON,
                });
            }
        }

        candidates.sort_by(|a, b| {
            b.priority
                .cmp(&a.priority)
                .then_with(|| {
                    b.normalized_weight
                        .partial_cmp(&a.normalized_weight)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .then_with(|| a.zone_id.cmp(&b.zone_id))
        });

        if candidates.len() > MAX_ACTIVE_BLEND_ZONES {
            candidates.truncate(MAX_ACTIVE_BLEND_ZONES);
        }

        let raw_sum: f64 = candidates.iter().map(|c| c.normalized_weight).sum();
        if raw_sum <= WEIGHT_EPSILON {
            return Err(SpatialBlendError::ZeroZoneWeights);
        }

        let mut blended_rt60 = 0.0;
        let mut blended_pre_delay = 0.0;
        let mut blended_early = 0.0;
        let mut blended_late = 0.0;
        let mut blended_damping = 0.0;
        let mut blended_wet_trim = 0.0;
        let mut total_weight_sum = 0.0;

        for item in &mut candidates {
            let norm_w = flush_denormal(item.normalized_weight / raw_sum);
            item.normalized_weight = norm_w;
            total_weight_sum += norm_w;

            if let Some(zone) = self.zones.get(&item.zone_id) {
                let p = zone.profile;
                blended_rt60 += norm_w * p.rt60_seconds;
                blended_pre_delay += norm_w * p.pre_delay_ms;
                blended_early += norm_w * p.early_reflection_gain;
                blended_late += norm_w * p.late_tail_gain;
                blended_damping += norm_w * p.hf_damping_hz;
                blended_wet_trim += norm_w * p.wet_trim_db;
            }
        }

        let dominant_zone_id = candidates.first().map(|c| c.zone_id).unwrap_or(0);
        let has_portal_fed = candidates.iter().any(|c| c.is_portal_fed);
        let effective_lowpass_cutoff_hz = if has_portal_fed {
            blended_damping.min(max_portal_cutoff_hz)
        } else {
            blended_damping
        }
        .clamp(MIN_FILTER_CUTOFF_HZ, MAX_FILTER_CUTOFF_HZ);

        let clamped_trim = blended_wet_trim.clamp(MIN_WET_DB_TRIM, MAX_WET_DB_TRIM);
        let dry_wet_gains = mix_policy.compute_gains(base_dry_wet_ratio, clamped_trim)?;
        let active_zone_count = candidates.len();

        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        fnv1a_step(&mut hash, &dominant_zone_id.to_le_bytes());
        fnv1a_step(&mut hash, &(active_zone_count as u64).to_le_bytes());
        for c in &candidates {
            fnv1a_step(&mut hash, &c.zone_id.to_le_bytes());
            fnv1a_step(&mut hash, &c.normalized_weight.to_bits().to_le_bytes());
        }
        fnv1a_step(&mut hash, &blended_rt60.to_bits().to_le_bytes());
        fnv1a_step(
            &mut hash,
            &effective_lowpass_cutoff_hz.to_bits().to_le_bytes(),
        );
        fnv1a_step(&mut hash, &dry_wet_gains.dry_gain.to_bits().to_le_bytes());
        fnv1a_step(&mut hash, &dry_wet_gains.wet_gain.to_bits().to_le_bytes());

        Ok(BlendedReverbState {
            contributions: candidates,
            active_zone_count,
            dominant_zone_id,
            blended_rt60_seconds: flush_denormal(blended_rt60),
            blended_pre_delay_ms: flush_denormal(blended_pre_delay),
            blended_early_reflection_gain: clamp_unit(blended_early),
            blended_late_tail_gain: clamp_unit(blended_late),
            blended_hf_damping_hz: flush_denormal(blended_damping),
            effective_wet_trim_db: flush_denormal(clamped_trim),
            effective_lowpass_cutoff_hz: flush_denormal(effective_lowpass_cutoff_hz),
            dry_wet_gains,
            total_weight_sum: flush_denormal(total_weight_sum),
            portal_transmissions,
            fingerprint_fnv1a64: hash,
        })
    }
}

pub fn crossfade_dry_wet_pair(
    dry_sample: f64,
    wet_a: f64,
    wet_b: f64,
    crossfade_t: f64,
    dry_wet_ratio: f64,
    curve: CrossfadeCurve,
    mix_policy: DryWetMixPolicy,
) -> Result<f64, SpatialBlendError> {
    let d = sanitize_f64(dry_sample, "dry_sample")?;
    let wa = sanitize_f64(wet_a, "wet_a")?;
    let wb = sanitize_f64(wet_b, "wet_b")?;
    let (gain_a, gain_b) = curve.evaluate_pair(crossfade_t)?;
    let wet_mix = flush_denormal(wa * gain_a + wb * gain_b);
    let gains = mix_policy.compute_gains(dry_wet_ratio, 0.0)?;
    Ok(flush_denormal(
        d * gains.dry_gain + wet_mix * gains.wet_gain,
    ))
}
