use serde::{Deserialize, Serialize};

use crate::timebase::Tick;

use super::adm_meta::{AdmObjectMeta, SpatialStudioProjectState};
use super::error::SpatialBedError;
use super::topology::{
    CartesianPosition, MAX_DISTANCE_M, MAX_ELEVATION_DEG, MAX_GAIN_LINEAR, MAX_SPREAD,
    MIN_DISTANCE_M, MIN_ELEVATION_DEG, MIN_GAIN_LINEAR, MIN_SPREAD, SphericalPosition,
    normalize_azimuth_deg, normalize_zero, shortest_azimuth_delta_deg, spherical_to_cartesian,
    validate_finite_in_range,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum TrajectoryInterpolation {
    Step,
    Linear,
    CatmullRom,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TrajectoryKeyframe {
    pub tick: Tick,
    pub position: SphericalPosition,
    pub spread: f64,
    pub gain: f64,
    pub interpolation: TrajectoryInterpolation,
}

impl TrajectoryKeyframe {
    pub fn validate(&self, field_prefix: &str) -> Result<(), SpatialBedError> {
        self.position
            .validate(&format!("{field_prefix}.position"))?;
        validate_finite_in_range(
            &format!("{field_prefix}.spread"),
            self.spread,
            MIN_SPREAD,
            MAX_SPREAD,
        )?;
        validate_finite_in_range(
            &format!("{field_prefix}.gain"),
            self.gain,
            MIN_GAIN_LINEAR,
            MAX_GAIN_LINEAR,
        )?;
        Ok(())
    }

    pub fn canonicalized(&self) -> Self {
        Self {
            tick: self.tick,
            position: self.position.canonicalized(),
            spread: normalize_zero(self.spread),
            gain: normalize_zero(self.gain),
            interpolation: self.interpolation,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EvaluatedSpatialPose {
    pub tick: Tick,
    pub position: SphericalPosition,
    pub cartesian: CartesianPosition,
    pub spread: f64,
    pub gain: f64,
}

pub fn evaluate_node_pose_at_tick(
    state: &SpatialStudioProjectState,
    object_id: &str,
    tick: Tick,
) -> Result<EvaluatedSpatialPose, SpatialBedError> {
    let Some(object) = state.objects.get(object_id) else {
        return Err(SpatialBedError::ObjectNotFound {
            object_id: object_id.to_string(),
        });
    };
    evaluate_object_pose_at_tick(object, tick)
}

pub fn evaluate_object_pose_at_tick(
    object: &AdmObjectMeta,
    tick: Tick,
) -> Result<EvaluatedSpatialPose, SpatialBedError> {
    evaluate_keyframes_at_tick(
        &object.keyframes,
        object.default_position,
        object.default_spread,
        object.default_gain,
        tick,
    )
}

pub fn evaluate_keyframes_at_tick(
    keyframes: &[TrajectoryKeyframe],
    fallback_position: SphericalPosition,
    fallback_spread: f64,
    fallback_gain: f64,
    tick: Tick,
) -> Result<EvaluatedSpatialPose, SpatialBedError> {
    let Some(first) = keyframes.first() else {
        return build_pose(tick, fallback_position, fallback_spread, fallback_gain);
    };
    if tick <= first.tick {
        return build_pose(tick, first.position, first.spread, first.gain);
    }
    let Some(last) = keyframes.last() else {
        return build_pose(tick, fallback_position, fallback_spread, fallback_gain);
    };
    if tick >= last.tick {
        return build_pose(tick, last.position, last.spread, last.gain);
    }

    let next_idx = keyframes.partition_point(|kf| kf.tick < tick);
    if let Some(exact) = keyframes.get(next_idx)
        && exact.tick == tick
    {
        return build_pose(tick, exact.position, exact.spread, exact.gain);
    }
    let prev_idx = next_idx.saturating_sub(1);
    let Some(k1) = keyframes.get(prev_idx) else {
        return build_pose(tick, fallback_position, fallback_spread, fallback_gain);
    };
    let Some(k2) = keyframes.get(next_idx) else {
        return build_pose(tick, k1.position, k1.spread, k1.gain);
    };

    let span = k2.tick.get().saturating_sub(k1.tick.get());
    if span == 0 {
        return build_pose(tick, k1.position, k1.spread, k1.gain);
    }
    let t = (tick.get().saturating_sub(k1.tick.get())) as f64 / span as f64;

    match k1.interpolation {
        TrajectoryInterpolation::Step => build_pose(tick, k1.position, k1.spread, k1.gain),
        TrajectoryInterpolation::Linear => {
            let az_delta =
                shortest_azimuth_delta_deg(k1.position.azimuth_deg, k2.position.azimuth_deg);
            let azimuth_deg = normalize_azimuth_deg(k1.position.azimuth_deg + az_delta * t);
            let elevation_deg = lerp(k1.position.elevation_deg, k2.position.elevation_deg, t)
                .clamp(MIN_ELEVATION_DEG, MAX_ELEVATION_DEG);
            let distance_m = lerp(k1.position.distance_m, k2.position.distance_m, t)
                .clamp(MIN_DISTANCE_M, MAX_DISTANCE_M);
            let spread = lerp(k1.spread, k2.spread, t).clamp(MIN_SPREAD, MAX_SPREAD);
            let gain = lerp(k1.gain, k2.gain, t).clamp(MIN_GAIN_LINEAR, MAX_GAIN_LINEAR);
            build_pose(
                tick,
                SphericalPosition::new_unchecked(azimuth_deg, elevation_deg, distance_m),
                spread,
                gain,
            )
        }
        TrajectoryInterpolation::CatmullRom => {
            let k0 = keyframes.get(prev_idx.saturating_sub(1)).unwrap_or(k1);
            let k3 = keyframes
                .get((next_idx + 1).min(keyframes.len().saturating_sub(1)))
                .unwrap_or(k2);

            let a1 = k1.position.azimuth_deg;
            let a0 = a1 - shortest_azimuth_delta_deg(k0.position.azimuth_deg, a1);
            let a2 = a1 + shortest_azimuth_delta_deg(a1, k2.position.azimuth_deg);
            let a3 =
                a2 + shortest_azimuth_delta_deg(k2.position.azimuth_deg, k3.position.azimuth_deg);

            let azimuth_deg = normalize_azimuth_deg(catmull_rom(a0, a1, a2, a3, t));
            let elevation_deg = catmull_rom(
                k0.position.elevation_deg,
                k1.position.elevation_deg,
                k2.position.elevation_deg,
                k3.position.elevation_deg,
                t,
            )
            .clamp(MIN_ELEVATION_DEG, MAX_ELEVATION_DEG);
            let distance_m = catmull_rom(
                k0.position.distance_m,
                k1.position.distance_m,
                k2.position.distance_m,
                k3.position.distance_m,
                t,
            )
            .clamp(MIN_DISTANCE_M, MAX_DISTANCE_M);
            let spread = catmull_rom(k0.spread, k1.spread, k2.spread, k3.spread, t)
                .clamp(MIN_SPREAD, MAX_SPREAD);
            let gain = catmull_rom(k0.gain, k1.gain, k2.gain, k3.gain, t)
                .clamp(MIN_GAIN_LINEAR, MAX_GAIN_LINEAR);

            build_pose(
                tick,
                SphericalPosition::new_unchecked(azimuth_deg, elevation_deg, distance_m),
                spread,
                gain,
            )
        }
    }
}

fn build_pose(
    tick: Tick,
    position: SphericalPosition,
    spread: f64,
    gain: f64,
) -> Result<EvaluatedSpatialPose, SpatialBedError> {
    let pos = position.canonicalized();
    pos.validate("pose.position")?;
    validate_finite_in_range("pose.spread", spread, MIN_SPREAD, MAX_SPREAD)?;
    validate_finite_in_range("pose.gain", gain, MIN_GAIN_LINEAR, MAX_GAIN_LINEAR)?;
    let cartesian = spherical_to_cartesian(pos)?;
    Ok(EvaluatedSpatialPose {
        tick,
        position: pos,
        cartesian,
        spread: normalize_zero(spread),
        gain: normalize_zero(gain),
    })
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn catmull_rom(p0: f64, p1: f64, p2: f64, p3: f64, t: f64) -> f64 {
    let t2 = t * t;
    let t3 = t2 * t;
    0.5 * ((2.0 * p1)
        + (-p0 + p2) * t
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
        + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3)
}
