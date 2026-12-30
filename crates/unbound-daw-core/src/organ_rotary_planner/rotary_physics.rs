use std::f32::consts::PI;

use super::{
    PLANNER_KINEMATICS_STEPS, PlannerRotarySpeed, RotaryKinematicsPlan, RotaryKinematicsPoint,
};

const HORN_RADIUS_M: f32 = 0.17;
const DRUM_RADIUS_M: f32 = 0.21;
const SPEED_OF_SOUND_MPS: f32 = 343.0;
const MIN_RPM: f32 = 0.0;
const MAX_RPM: f32 = 1200.0;
const MIN_TAU_SEC: f32 = 0.05;
const MAX_TAU_SEC: f32 = 30.0;
const MIN_HORIZON_SEC: f32 = 0.1;
const MAX_HORIZON_SEC: f32 = 30.0;

fn sanitize_clamped(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback.clamp(min, max)
    }
}

fn peak_doppler_cents(rpm: f32, radius_m: f32) -> f32 {
    let omega = rpm * (2.0 * PI / 60.0);
    let velocity = omega * radius_m;
    let ratio = 1.0 + (velocity / SPEED_OF_SOUND_MPS).clamp(0.0, 0.5);
    let cents = 1200.0 * ratio.log2();
    if cents.is_finite() {
        cents.max(0.0)
    } else {
        0.0
    }
}

#[expect(clippy::too_many_arguments)]
pub fn predict_rotary_kinematics(
    initial_horn_rpm: f32,
    initial_drum_rpm: f32,
    target_speed: PlannerRotarySpeed,
    horn_slow_rpm: f32,
    horn_fast_rpm: f32,
    drum_slow_rpm: f32,
    drum_fast_rpm: f32,
    horn_tau_sec: f32,
    drum_tau_sec: f32,
    horizon_sec: f32,
) -> RotaryKinematicsPlan {
    let init_horn = sanitize_clamped(initial_horn_rpm, MIN_RPM, MAX_RPM, 0.0);
    let init_drum = sanitize_clamped(initial_drum_rpm, MIN_RPM, MAX_RPM, 0.0);
    let horn_slow = sanitize_clamped(horn_slow_rpm, MIN_RPM, MAX_RPM, 0.0);
    let horn_fast = sanitize_clamped(horn_fast_rpm, MIN_RPM, MAX_RPM, 0.0);
    let drum_slow = sanitize_clamped(drum_slow_rpm, MIN_RPM, MAX_RPM, 0.0);
    let drum_fast = sanitize_clamped(drum_fast_rpm, MIN_RPM, MAX_RPM, 0.0);
    let tau_horn = sanitize_clamped(horn_tau_sec, MIN_TAU_SEC, MAX_TAU_SEC, 1.0);
    let tau_drum = sanitize_clamped(drum_tau_sec, MIN_TAU_SEC, MAX_TAU_SEC, 1.0);
    let horizon = sanitize_clamped(horizon_sec, MIN_HORIZON_SEC, MAX_HORIZON_SEC, 6.0);

    let (target_horn, target_drum) = match target_speed {
        PlannerRotarySpeed::BrakeStop => (0.0, 0.0),
        PlannerRotarySpeed::ChoraleSlow => (horn_slow, drum_slow),
        PlannerRotarySpeed::TremoloFast => (horn_fast, drum_fast),
    };

    let denom = (PLANNER_KINEMATICS_STEPS - 1) as f32;
    let mut horn_max_doppler_cents = 0.0_f32;
    let mut drum_max_doppler_cents = 0.0_f32;

    let points = std::array::from_fn(|i| {
        let time_sec = horizon * (i as f32) / denom;
        let horn_rpm = (target_horn + (init_horn - target_horn) * (-time_sec / tau_horn).exp())
            .clamp(MIN_RPM, MAX_RPM);
        let drum_rpm = (target_drum + (init_drum - target_drum) * (-time_sec / tau_drum).exp())
            .clamp(MIN_RPM, MAX_RPM);

        let horn_doppler_cents_peak = peak_doppler_cents(horn_rpm, HORN_RADIUS_M);
        let drum_doppler_cents_peak = peak_doppler_cents(drum_rpm, DRUM_RADIUS_M);

        horn_max_doppler_cents = horn_max_doppler_cents.max(horn_doppler_cents_peak);
        drum_max_doppler_cents = drum_max_doppler_cents.max(drum_doppler_cents_peak);

        RotaryKinematicsPoint {
            time_sec,
            horn_rpm,
            drum_rpm,
            horn_doppler_cents_peak,
            drum_doppler_cents_peak,
        }
    });

    RotaryKinematicsPlan {
        target_speed,
        horn_max_doppler_cents,
        drum_max_doppler_cents,
        points,
    }
}
