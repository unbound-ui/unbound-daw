use crate::hearing_intelligibility_rt_dsp::processor::RtAdDuckingParam;
use crate::hearing_intelligibility_rt_dsp::sanitize::db_to_linear_clamped;

const MIN_TIME_MS: f32 = 1.0;
const MAX_DUCK_STEP_PER_SAMPLE: f32 = 0.04;
const MIN_DUCK_DEPTH_DB: f32 = -60.0;

pub(crate) fn step_duck_gain(
    current_gain: f32,
    sample_rate_hz: f32,
    param: &RtAdDuckingParam,
) -> f32 {
    let target_gain = if param.ad_active {
        let attenuation_db = (-param.duck_depth_db.abs()).clamp(MIN_DUCK_DEPTH_DB, 0.0);
        db_to_linear_clamped(attenuation_db)
    } else {
        1.0
    };
    let time_ms = if target_gain < current_gain {
        param.attack_ms
    } else {
        param.release_ms
    }
    .max(MIN_TIME_MS);
    let tau_samples = (0.001 * time_ms * sample_rate_hz).max(1.0);
    let coeff = (1.0 - (-1.0 / tau_samples).exp()).clamp(0.0, 1.0);
    let raw_delta = (target_gain - current_gain) * coeff;
    let clamped_delta = raw_delta.clamp(-MAX_DUCK_STEP_PER_SAMPLE, MAX_DUCK_STEP_PER_SAMPLE);
    (current_gain + clamped_delta).clamp(0.0, 1.0)
}
