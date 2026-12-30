pub const HEARING_RT_DENORMAL_FLOOR: f32 = 1.0e-20;
pub const HEARING_RT_SAFETY_CEILING: f32 = 0.9885531;

const MIN_DB_CLAMP: f32 = -120.0;
const MAX_DB_CLAMP: f32 = 24.0;
const LINEAR_DB_FLOOR: f32 = 1.0e-6;

pub fn sanitize_rt_sample(sample: f32) -> (f32, bool) {
    if !sample.is_finite() {
        return (0.0, true);
    }
    let abs_val = sample.abs();
    if abs_val > 0.0 && abs_val < HEARING_RT_DENORMAL_FLOOR {
        return (0.0, true);
    }
    (sample, false)
}

pub fn db_to_linear_clamped(db: f32) -> f32 {
    if db.is_nan() {
        return 1.0;
    }
    if db <= MIN_DB_CLAMP {
        return 0.0;
    }
    let clamped = db.clamp(MIN_DB_CLAMP, MAX_DB_CLAMP);
    10.0_f32.powf(clamped * 0.05)
}

pub fn linear_to_db_floor(linear: f32) -> f32 {
    let mag = if linear.is_finite() {
        linear.abs().max(LINEAR_DB_FLOOR)
    } else {
        LINEAR_DB_FLOOR
    };
    20.0 * mag.log10()
}
