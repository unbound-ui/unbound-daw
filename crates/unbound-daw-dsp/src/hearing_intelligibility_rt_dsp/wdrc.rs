use core::f32::consts::TAU;

use crate::hearing_intelligibility_rt_dsp::notch::BiquadCoeffs;
use crate::hearing_intelligibility_rt_dsp::processor::{
    HEARING_RT_BAND_COUNT, HearingRtMode, RtWdrcBandParam,
};
use crate::hearing_intelligibility_rt_dsp::sanitize::{
    db_to_linear_clamped, linear_to_db_floor, sanitize_rt_sample,
};

const BAND_Q_FACTOR: f32 = 1.414;
const MIN_RATIO: f32 = 1.0;
const MAX_RATIO: f32 = 8.0;
const MIN_TIME_MS: f32 = 1.0;
const MIN_BAND_GAIN_DB: f32 = -36.0;
const MAX_BAND_GAIN_DB: f32 = 36.0;
const CONSONANT_HPF_HZ: f32 = 2500.0;
const MAX_CONSONANT_BOOST_DB: f32 = 12.0;

pub(crate) fn update_band_envelope(
    current_env: f32,
    sample_abs: f32,
    sample_rate_hz: f32,
    band: &RtWdrcBandParam,
) -> f32 {
    let time_ms = if sample_abs > current_env {
        band.attack_ms
    } else {
        band.release_ms
    }
    .max(MIN_TIME_MS);
    let tau_samples = (0.001 * time_ms * sample_rate_hz).max(1.0);
    let coeff = (1.0 - (-1.0 / tau_samples).exp()).clamp(0.0, 1.0);
    let next = current_env + (sample_abs - current_env) * coeff;
    let (clean, _) = sanitize_rt_sample(next);
    clean
}

pub(crate) fn compute_band_gain_db(
    mode: HearingRtMode,
    band: &RtWdrcBandParam,
    env_linear: f32,
) -> f32 {
    match mode {
        HearingRtMode::Bypass => 0.0,
        HearingRtMode::HearingLossSimulation => (-band.target_gain_db.abs()).max(MIN_BAND_GAIN_DB),
        HearingRtMode::HearingAidCompensation => {
            let env_db = linear_to_db_floor(env_linear);
            let ratio = band.compression_ratio.clamp(MIN_RATIO, MAX_RATIO);
            let gain = if env_db > band.kneepoint_dbfs && ratio > 1.0 {
                let excess = env_db - band.kneepoint_dbfs;
                let reduced = excess - (excess / ratio);
                band.target_gain_db - reduced
            } else {
                band.target_gain_db
            };
            gain.clamp(MIN_BAND_GAIN_DB, MAX_BAND_GAIN_DB)
        }
    }
}

pub(crate) fn process_wdrc_chain(
    input: f32,
    sample_rate_hz: f32,
    mode: HearingRtMode,
    bands: &[RtWdrcBandParam; HEARING_RT_BAND_COUNT],
    env_state: &mut [f32; HEARING_RT_BAND_COUNT],
    z1_state: &mut [f32; HEARING_RT_BAND_COUNT],
    z2_state: &mut [f32; HEARING_RT_BAND_COUNT],
) -> f32 {
    let mut x = input;
    for idx in 0..HEARING_RT_BAND_COUNT {
        let band = &bands[idx];
        let env = update_band_envelope(env_state[idx], x.abs(), sample_rate_hz, band);
        env_state[idx] = env;
        let gain_db = compute_band_gain_db(mode, band, env);
        let coeffs = BiquadCoeffs::peaking(sample_rate_hz, band.center_hz, BAND_Q_FACTOR, gain_db);
        x = coeffs.process(x, &mut z1_state[idx], &mut z2_state[idx]);
    }
    x
}

pub(crate) fn process_consonant_boost(
    input: f32,
    sample_rate_hz: f32,
    mode: HearingRtMode,
    boost_db: f32,
    z1: &mut f32,
) -> f32 {
    if mode != HearingRtMode::HearingAidCompensation || boost_db <= 1.0e-3 {
        let (clean, _) = sanitize_rt_sample(input);
        *z1 = clean;
        return input;
    }
    let clamped_db = boost_db.clamp(0.0, MAX_CONSONANT_BOOST_DB);
    let boost_amount = db_to_linear_clamped(clamped_db) - 1.0;
    let coeff = (1.0 - (-TAU * CONSONANT_HPF_HZ / sample_rate_hz).exp()).clamp(0.0, 1.0);
    let lp = *z1 + (input - *z1) * coeff;
    let (clean_lp, _) = sanitize_rt_sample(lp);
    *z1 = clean_lp;
    let hp = input - clean_lp;
    input + boost_amount * hp
}
