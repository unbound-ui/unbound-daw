use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const EPSILON: f64 = 1e-12;
const MAX_SPHERICAL_RADIUS: f64 = 1.732_050_807_568_877_2;
const MIN_AZIMUTH_DEG: f64 = -180.0;
const MAX_AZIMUTH_DEG: f64 = 180.0;
const MIN_ELEVATION_DEG: f64 = 0.0;
const MAX_ELEVATION_DEG: f64 = 90.0;
const MAX_SPEAKER_CHANNELS: usize = 16;

fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn require_finite(field: &'static str, value: f64) -> Result<f64, SpatialPanClampError> {
    if !value.is_finite() {
        return Err(SpatialPanClampError::NonFiniteValue { field });
    }
    Ok(normalize_zero(value))
}

fn require_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
    min_label: &'static str,
    max_label: &'static str,
) -> Result<f64, SpatialPanClampError> {
    let finite = require_finite(field, value)?;
    if finite < min || finite > max {
        return Err(SpatialPanClampError::CoordinateOutOfRange {
            field,
            min_label,
            max_label,
        });
    }
    Ok(finite)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpatialPanClampError {
    NonFiniteValue {
        field: &'static str,
    },
    CoordinateOutOfRange {
        field: &'static str,
        min_label: &'static str,
        max_label: &'static str,
    },
    InvalidChannelCount {
        channel_count: usize,
    },
    InvalidPolicyParameter {
        field: &'static str,
    },
    EmptyBatch,
}

impl SpatialPanClampError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::NonFiniteValue { .. } => "空间声像参数包含非法数值（NaN 或无穷大）",
            Self::CoordinateOutOfRange { .. } => "空间坐标或声像参数超出允许范围",
            Self::InvalidChannelCount { .. } => "扬声器通道数量无效（须介于 1 与 16 之间）",
            Self::InvalidPolicyParameter { .. } => "仰角穹顶钳位策略参数无效",
            Self::EmptyBatch => "批处理空间对象映射集合不能为空",
        }
    }
}

impl fmt::Display for SpatialPanClampError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteValue { field } => {
                write!(f, "{}（字段：{}）", self.message_zh(), field)
            }
            Self::CoordinateOutOfRange {
                field,
                min_label,
                max_label,
            } => {
                write!(
                    f,
                    "{}（字段：{}，范围：[{}, {}]）",
                    self.message_zh(),
                    field,
                    min_label,
                    max_label
                )
            }
            Self::InvalidChannelCount { channel_count } => {
                write!(f, "{}（当前值：{}）", self.message_zh(), channel_count)
            }
            Self::InvalidPolicyParameter { field } => {
                write!(f, "{}（字段：{}）", self.message_zh(), field)
            }
            Self::EmptyBatch => write!(f, "{}", self.message_zh()),
        }
    }
}

impl std::error::Error for SpatialPanClampError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CartesianBoxCoord {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl CartesianBoxCoord {
    pub fn new(x: f64, y: f64, z: f64) -> Result<Self, SpatialPanClampError> {
        let nx = require_range("x", x, -1.0, 1.0, "-1.0", "1.0")?;
        let ny = require_range("y", y, -1.0, 1.0, "-1.0", "1.0")?;
        let nz = require_range("z", z, 0.0, 1.0, "0.0", "1.0")?;
        Ok(Self {
            x: nx,
            y: ny,
            z: nz,
        })
    }

    pub fn from_clamped(x: f64, y: f64, z: f64) -> Result<Self, SpatialPanClampError> {
        let nx = require_finite("x", x)?.clamp(-1.0, 1.0);
        let ny = require_finite("y", y)?.clamp(-1.0, 1.0);
        let nz = require_finite("z", z)?.clamp(0.0, 1.0);
        Ok(Self {
            x: normalize_zero(nx),
            y: normalize_zero(ny),
            z: normalize_zero(nz),
        })
    }

    pub fn to_spherical_dome(self) -> Result<SphericalDomeCoord, SpatialPanClampError> {
        cartesian_box_to_spherical_dome(self)
    }

    pub fn euclidean_radius(self) -> f64 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SphericalDomeCoord {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub radius: f64,
}

impl SphericalDomeCoord {
    pub fn new(
        azimuth_deg: f64,
        elevation_deg: f64,
        radius: f64,
    ) -> Result<Self, SpatialPanClampError> {
        let az = require_range(
            "azimuth_deg",
            azimuth_deg,
            MIN_AZIMUTH_DEG,
            MAX_AZIMUTH_DEG,
            "-180.0",
            "180.0",
        )?;
        let el = require_range(
            "elevation_deg",
            elevation_deg,
            MIN_ELEVATION_DEG,
            MAX_ELEVATION_DEG,
            "0.0",
            "90.0",
        )?;
        let r = require_range("radius", radius, 0.0, MAX_SPHERICAL_RADIUS, "0.0", "1.7321")?;
        Ok(Self {
            azimuth_deg: az,
            elevation_deg: el,
            radius: r,
        })
    }

    pub fn new_unit_dome(
        azimuth_deg: f64,
        elevation_deg: f64,
        radius: f64,
    ) -> Result<Self, SpatialPanClampError> {
        let az = require_range(
            "azimuth_deg",
            azimuth_deg,
            MIN_AZIMUTH_DEG,
            MAX_AZIMUTH_DEG,
            "-180.0",
            "180.0",
        )?;
        let el = require_range(
            "elevation_deg",
            elevation_deg,
            MIN_ELEVATION_DEG,
            MAX_ELEVATION_DEG,
            "0.0",
            "90.0",
        )?;
        let r = require_range("radius", radius, 0.0, 1.0, "0.0", "1.0")?;
        Ok(Self {
            azimuth_deg: az,
            elevation_deg: el,
            radius: r,
        })
    }

    pub fn to_cartesian_box(self) -> Result<CartesianBoxCoord, SpatialPanClampError> {
        spherical_dome_to_cartesian_box(self)
    }
}

pub fn cartesian_box_to_spherical_dome(
    coord: CartesianBoxCoord,
) -> Result<SphericalDomeCoord, SpatialPanClampError> {
    let checked = CartesianBoxCoord::new(coord.x, coord.y, coord.z)?;
    let horiz = (checked.x * checked.x + checked.y * checked.y).sqrt();
    let radius = (checked.x * checked.x + checked.y * checked.y + checked.z * checked.z)
        .sqrt()
        .min(MAX_SPHERICAL_RADIUS);
    if radius <= EPSILON {
        return Ok(SphericalDomeCoord {
            azimuth_deg: 0.0,
            elevation_deg: 0.0,
            radius: 0.0,
        });
    }
    let elevation_deg = checked
        .z
        .atan2(horiz)
        .to_degrees()
        .clamp(MIN_ELEVATION_DEG, MAX_ELEVATION_DEG);
    let azimuth_deg = if horiz <= EPSILON {
        0.0
    } else {
        checked
            .x
            .atan2(checked.y)
            .to_degrees()
            .clamp(MIN_AZIMUTH_DEG, MAX_AZIMUTH_DEG)
    };
    Ok(SphericalDomeCoord {
        azimuth_deg: normalize_zero(azimuth_deg),
        elevation_deg: normalize_zero(elevation_deg),
        radius: normalize_zero(radius),
    })
}

pub fn spherical_dome_to_cartesian_box(
    coord: SphericalDomeCoord,
) -> Result<CartesianBoxCoord, SpatialPanClampError> {
    let checked = SphericalDomeCoord::new(coord.azimuth_deg, coord.elevation_deg, coord.radius)?;
    let az_rad = checked.azimuth_deg.to_radians();
    let el_rad = checked.elevation_deg.to_radians();
    let horiz = checked.radius * el_rad.cos();
    let x = (horiz * az_rad.sin()).clamp(-1.0, 1.0);
    let y = (horiz * az_rad.cos()).clamp(-1.0, 1.0);
    let z = (checked.radius * el_rad.sin()).clamp(0.0, 1.0);
    Ok(CartesianBoxCoord {
        x: normalize_zero(x),
        y: normalize_zero(y),
        z: normalize_zero(z),
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpeakerLayoutProfile {
    Stereo20,
    Surround51,
    Surround71,
    Atmos712,
    Atmos714,
    Atmos914,
    Atmos916,
}

impl SpeakerLayoutProfile {
    pub fn has_overhead_speakers(self) -> bool {
        matches!(
            self,
            Self::Atmos712 | Self::Atmos714 | Self::Atmos914 | Self::Atmos916
        )
    }

    pub fn channel_count(self) -> usize {
        match self {
            Self::Stereo20 => 2,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
            Self::Atmos712 => 10,
            Self::Atmos714 => 12,
            Self::Atmos914 => 14,
            Self::Atmos916 => 16,
        }
    }

    pub fn max_native_elevation_deg(self) -> f64 {
        match self {
            Self::Stereo20 | Self::Surround51 | Self::Surround71 => 0.0,
            Self::Atmos712 => 60.0,
            Self::Atmos714 | Self::Atmos914 => 75.0,
            Self::Atmos916 => 90.0,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Stereo20 => "立体声 2.0",
            Self::Surround51 => "环绕声 5.1",
            Self::Surround71 => "环绕声 7.1",
            Self::Atmos712 => "全景声 7.1.2",
            Self::Atmos714 => "全景声 7.1.4",
            Self::Atmos914 => "全景声 9.1.4",
            Self::Atmos916 => "全景声 9.1.6",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ElevationCollapseMode {
    HardFloor,
    SoftShoulder,
    AttenuateAndFlatten,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClampReason {
    WithinDome,
    NoOverheadHardFloor,
    NoOverheadSoftCollapse,
    NoOverheadAttenuated,
    OverheadCapApplied,
}

impl ClampReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::WithinDome => "处于目标穹顶仰角范围内",
            Self::NoOverheadHardFloor => "无顶置音箱，已硬钳位至水平面",
            Self::NoOverheadSoftCollapse => "无顶置音箱，已软塌缩至水平面",
            Self::NoOverheadAttenuated => "无顶置音箱，已压平并按仰角衰减能量",
            Self::OverheadCapApplied => "已按顶置穹顶上限角度钳位",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElevationClampPolicy {
    pub target_layout: SpeakerLayoutProfile,
    pub collapse_mode: ElevationCollapseMode,
    pub overhead_cap_deg: f64,
    pub damping_factor: f64,
    pub min_attenuation_gain: f64,
}

impl ElevationClampPolicy {
    pub fn new(
        target_layout: SpeakerLayoutProfile,
        collapse_mode: ElevationCollapseMode,
        overhead_cap_deg: f64,
        damping_factor: f64,
        min_attenuation_gain: f64,
    ) -> Result<Self, SpatialPanClampError> {
        let cap = require_finite("overhead_cap_deg", overhead_cap_deg)?;
        if !(0.0..=MAX_ELEVATION_DEG).contains(&cap) {
            return Err(SpatialPanClampError::InvalidPolicyParameter {
                field: "overhead_cap_deg",
            });
        }
        let damp = require_finite("damping_factor", damping_factor)?;
        if !(0.0..=1.0).contains(&damp) {
            return Err(SpatialPanClampError::InvalidPolicyParameter {
                field: "damping_factor",
            });
        }
        let min_gain = require_finite("min_attenuation_gain", min_attenuation_gain)?;
        if !(min_gain > 0.0 && min_gain <= 1.0) {
            return Err(SpatialPanClampError::InvalidPolicyParameter {
                field: "min_attenuation_gain",
            });
        }
        Ok(Self {
            target_layout,
            collapse_mode,
            overhead_cap_deg: cap,
            damping_factor: damp,
            min_attenuation_gain: min_gain,
        })
    }

    pub fn default_for_layout(target_layout: SpeakerLayoutProfile) -> Self {
        let collapse_mode = if target_layout.has_overhead_speakers() {
            ElevationCollapseMode::HardFloor
        } else {
            ElevationCollapseMode::AttenuateAndFlatten
        };
        Self {
            target_layout,
            collapse_mode,
            overhead_cap_deg: target_layout.max_native_elevation_deg(),
            damping_factor: 0.75,
            min_attenuation_gain: 0.5,
        }
    }

    pub fn validate(self) -> Result<Self, SpatialPanClampError> {
        Self::new(
            self.target_layout,
            self.collapse_mode,
            self.overhead_cap_deg,
            self.damping_factor,
            self.min_attenuation_gain,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElevationClampResult {
    pub original_elevation_deg: f64,
    pub clamped_elevation_deg: f64,
    pub was_clamped: bool,
    pub energy_gain_scale: f64,
    pub reason: ClampReason,
}

pub fn clamp_elevation_for_dome(
    elevation_deg: f64,
    policy: ElevationClampPolicy,
) -> Result<ElevationClampResult, SpatialPanClampError> {
    let checked_policy = policy.validate()?;
    let el = require_range(
        "elevation_deg",
        elevation_deg,
        MIN_ELEVATION_DEG,
        MAX_ELEVATION_DEG,
        "0.0",
        "90.0",
    )?;
    if !checked_policy.target_layout.has_overhead_speakers() {
        if el <= EPSILON {
            return Ok(ElevationClampResult {
                original_elevation_deg: 0.0,
                clamped_elevation_deg: 0.0,
                was_clamped: false,
                energy_gain_scale: 1.0,
                reason: ClampReason::WithinDome,
            });
        }
        return match checked_policy.collapse_mode {
            ElevationCollapseMode::HardFloor => Ok(ElevationClampResult {
                original_elevation_deg: el,
                clamped_elevation_deg: 0.0,
                was_clamped: true,
                energy_gain_scale: 1.0,
                reason: ClampReason::NoOverheadHardFloor,
            }),
            ElevationCollapseMode::SoftShoulder => {
                let norm = el / MAX_ELEVATION_DEG;
                let curve = (norm * core::f64::consts::FRAC_PI_2).cos();
                let gain = (checked_policy.min_attenuation_gain
                    + (1.0 - checked_policy.min_attenuation_gain)
                        * (1.0 - checked_policy.damping_factor * (1.0 - curve)))
                    .clamp(checked_policy.min_attenuation_gain, 1.0);
                Ok(ElevationClampResult {
                    original_elevation_deg: el,
                    clamped_elevation_deg: 0.0,
                    was_clamped: true,
                    energy_gain_scale: normalize_zero(gain),
                    reason: ClampReason::NoOverheadSoftCollapse,
                })
            }
            ElevationCollapseMode::AttenuateAndFlatten => {
                let attenuated = (el.to_radians() * checked_policy.damping_factor)
                    .cos()
                    .max(checked_policy.min_attenuation_gain)
                    .min(1.0);
                Ok(ElevationClampResult {
                    original_elevation_deg: el,
                    clamped_elevation_deg: 0.0,
                    was_clamped: true,
                    energy_gain_scale: normalize_zero(attenuated),
                    reason: ClampReason::NoOverheadAttenuated,
                })
            }
        };
    }

    let effective_cap = checked_policy
        .overhead_cap_deg
        .min(checked_policy.target_layout.max_native_elevation_deg());
    if el > effective_cap + EPSILON {
        return Ok(ElevationClampResult {
            original_elevation_deg: el,
            clamped_elevation_deg: normalize_zero(effective_cap),
            was_clamped: true,
            energy_gain_scale: 1.0,
            reason: ClampReason::OverheadCapApplied,
        });
    }
    Ok(ElevationClampResult {
        original_elevation_deg: el,
        clamped_elevation_deg: el,
        was_clamped: false,
        energy_gain_scale: 1.0,
        reason: ClampReason::WithinDome,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ObjectDivergenceSpec {
    pub size_x: f64,
    pub size_y: f64,
    pub size_z: f64,
    pub divergence: f64,
    pub channel_count: usize,
}

impl ObjectDivergenceSpec {
    pub fn new(
        size_x: f64,
        size_y: f64,
        size_z: f64,
        divergence: f64,
        channel_count: usize,
    ) -> Result<Self, SpatialPanClampError> {
        let sx = require_range("size_x", size_x, 0.0, 1.0, "0.0", "1.0")?;
        let sy = require_range("size_y", size_y, 0.0, 1.0, "0.0", "1.0")?;
        let sz = require_range("size_z", size_z, 0.0, 1.0, "0.0", "1.0")?;
        let div = require_range("divergence", divergence, 0.0, 1.0, "0.0", "1.0")?;
        if channel_count == 0 || channel_count > MAX_SPEAKER_CHANNELS {
            return Err(SpatialPanClampError::InvalidChannelCount { channel_count });
        }
        Ok(Self {
            size_x: sx,
            size_y: sy,
            size_z: sz,
            divergence: div,
            channel_count,
        })
    }

    pub fn focused(channel_count: usize) -> Result<Self, SpatialPanClampError> {
        Self::new(0.0, 0.0, 0.0, 0.0, channel_count)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NormalizedDivergenceEnergy {
    pub direct_energy_weight: f64,
    pub diffuse_energy_weight: f64,
    pub total_energy: f64,
    pub per_axis_weights: [f64; 3],
    pub per_channel_gains: BTreeMap<u16, f64>,
    pub energy_deviation_db: f64,
}

pub fn normalize_divergence_energy(
    spec: ObjectDivergenceSpec,
    has_overhead_speakers: bool,
) -> Result<NormalizedDivergenceEnergy, SpatialPanClampError> {
    let checked = ObjectDivergenceSpec::new(
        spec.size_x,
        spec.size_y,
        spec.size_z,
        spec.divergence,
        spec.channel_count,
    )?;
    let effective_z = if has_overhead_speakers {
        checked.size_z
    } else {
        0.0
    };
    let size_rms = ((checked.size_x * checked.size_x
        + checked.size_y * checked.size_y
        + effective_z * effective_z)
        / 3.0)
        .sqrt();
    let effective_spread = checked.divergence.max(size_rms).clamp(0.0, 1.0);
    let angle = effective_spread * core::f64::consts::FRAC_PI_2;
    let direct_weight = normalize_zero(angle.cos().clamp(0.0, 1.0));
    let diffuse_weight = normalize_zero(angle.sin().clamp(0.0, 1.0));

    let axis_norm = (checked.size_x * checked.size_x
        + checked.size_y * checked.size_y
        + effective_z * effective_z)
        .sqrt();
    let per_axis_weights = if axis_norm <= EPSILON {
        [0.0, 0.0, 0.0]
    } else {
        [
            normalize_zero(checked.size_x / axis_norm),
            normalize_zero(checked.size_y / axis_norm),
            normalize_zero(effective_z / axis_norm),
        ]
    };

    let ch_count = checked.channel_count;
    let direct_sq = direct_weight * direct_weight;
    let diffuse_sq_each = if ch_count > 0 {
        (diffuse_weight * diffuse_weight) / (ch_count as f64)
    } else {
        0.0
    };
    let mut raw_gains = BTreeMap::new();
    let mut sq_sum = 0.0;
    for idx in 0..ch_count {
        let power = if idx == 0 {
            direct_sq + diffuse_sq_each
        } else {
            diffuse_sq_each
        };
        let gain = power.sqrt();
        raw_gains.insert(idx as u16, gain);
        sq_sum += gain * gain;
    }

    let inv_norm = if sq_sum <= EPSILON {
        0.0
    } else {
        1.0 / sq_sum.sqrt()
    };
    let mut per_channel_gains = BTreeMap::new();
    let mut total_energy = 0.0;
    for (ch, g) in raw_gains {
        let normalized_g = normalize_zero(g * inv_norm);
        per_channel_gains.insert(ch, normalized_g);
        total_energy += normalized_g * normalized_g;
    }
    let energy_deviation_db = if total_energy <= EPSILON {
        0.0
    } else {
        normalize_zero(10.0 * total_energy.log10())
    };
    Ok(NormalizedDivergenceEnergy {
        direct_energy_weight: direct_weight,
        diffuse_energy_weight: diffuse_weight,
        total_energy: normalize_zero(total_energy),
        per_axis_weights,
        per_channel_gains,
        energy_deviation_db,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ObjectPanInput {
    pub position: CartesianBoxCoord,
    pub divergence: ObjectDivergenceSpec,
    pub gain_linear: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ObjectPanEvaluation {
    pub spherical_original: SphericalDomeCoord,
    pub spherical_clamped: SphericalDomeCoord,
    pub cartesian_clamped: CartesianBoxCoord,
    pub clamp_result: ElevationClampResult,
    pub normalized_energy: NormalizedDivergenceEnergy,
    pub effective_gain_linear: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchPanEvaluationReport {
    pub results: BTreeMap<u32, ObjectPanEvaluation>,
    pub clamped_object_ids: BTreeSet<u32>,
    pub reason_counts: BTreeMap<ClampReason, usize>,
}

pub fn evaluate_object_pan_spec(
    input: ObjectPanInput,
    policy: ElevationClampPolicy,
) -> Result<ObjectPanEvaluation, SpatialPanClampError> {
    let gain = require_range("gain_linear", input.gain_linear, 0.0, 4.0, "0.0", "4.0")?;
    let spherical_original = cartesian_box_to_spherical_dome(input.position)?;
    let clamp_result = clamp_elevation_for_dome(spherical_original.elevation_deg, policy)?;
    let spherical_clamped = SphericalDomeCoord::new(
        spherical_original.azimuth_deg,
        clamp_result.clamped_elevation_deg,
        spherical_original.radius,
    )?;
    let cartesian_clamped = spherical_dome_to_cartesian_box(spherical_clamped)?;
    let normalized_energy = normalize_divergence_energy(
        input.divergence,
        policy.target_layout.has_overhead_speakers(),
    )?;
    let effective_gain_linear = normalize_zero(gain * clamp_result.energy_gain_scale);
    Ok(ObjectPanEvaluation {
        spherical_original,
        spherical_clamped,
        cartesian_clamped,
        clamp_result,
        normalized_energy,
        effective_gain_linear,
    })
}

pub fn evaluate_batch_pan_specs(
    inputs: &BTreeMap<u32, ObjectPanInput>,
    policy: ElevationClampPolicy,
) -> Result<BatchPanEvaluationReport, SpatialPanClampError> {
    if inputs.is_empty() {
        return Err(SpatialPanClampError::EmptyBatch);
    }
    let checked_policy = policy.validate()?;
    let mut results = BTreeMap::new();
    let mut clamped_object_ids = BTreeSet::new();
    let mut reason_counts = BTreeMap::new();
    for (&object_id, &item) in inputs {
        let eval = evaluate_object_pan_spec(item, checked_policy)?;
        if eval.clamp_result.was_clamped {
            clamped_object_ids.insert(object_id);
        }
        *reason_counts.entry(eval.clamp_result.reason).or_insert(0) += 1;
        results.insert(object_id, eval);
    }
    Ok(BatchPanEvaluationReport {
        results,
        clamped_object_ids,
        reason_counts,
    })
}

#[cfg(test)]
mod tests;
