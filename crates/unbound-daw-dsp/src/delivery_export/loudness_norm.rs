use unbound_daw_core::timebase::SampleRate;

use crate::telemetry::{SILENCE_DBFS, analyze_stereo_slices_detailed};

use super::spec::LoudnessNormalizationTarget;

const MAX_BOOST_DB: f64 = 24.0;
const MAX_ATTEN_DB: f64 = -48.0;
const SILENCE_GATE_MARGIN_DB: f64 = 0.5;
const TRUE_PEAK_TRIM_MARGIN_DB: f64 = 0.05;
const MAX_TRUE_PEAK_TRIM_PASSES: usize = 6;

#[derive(Debug, Clone)]
pub struct NormalizedAudioResult {
    pub left: Vec<f32>,
    pub right: Vec<f32>,
    pub pre_lufs: f64,
    pub post_lufs: f64,
    pub pre_true_peak_dbtp: f64,
    pub post_true_peak_dbtp: f64,
    pub applied_gain_db: f64,
    pub limiter_engaged: bool,
    pub clip_sample_count: u64,
    pub nan_inf_count: u64,
    pub dc_offset_l: f64,
    pub dc_offset_r: f64,
}

fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

fn sanitize_and_remove_dc(left: &[f32], right: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let len = left.len().min(right.len());
    let mut out_l = Vec::with_capacity(len);
    let mut out_r = Vec::with_capacity(len);
    let mut sum_l = 0.0_f64;
    let mut sum_r = 0.0_f64;

    for i in 0..len {
        let l = if left[i].is_finite() {
            f64::from(left[i])
        } else {
            0.0
        };
        let r = if right[i].is_finite() {
            f64::from(right[i])
        } else {
            0.0
        };
        sum_l += l;
        sum_r += r;
        out_l.push(l as f32);
        out_r.push(r as f32);
    }

    if len > 0 {
        let mean_l = (sum_l / (len as f64)) as f32;
        let mean_r = (sum_r / (len as f64)) as f32;
        for s in &mut out_l {
            *s -= mean_l;
        }
        for s in &mut out_r {
            *s -= mean_r;
        }
    }

    (out_l, out_r)
}

fn apply_gain_in_place(left: &mut [f32], right: &mut [f32], gain_linear: f64) {
    let g = gain_linear as f32;
    for s in left.iter_mut() {
        *s *= g;
    }
    for s in right.iter_mut() {
        *s *= g;
    }
}

fn apply_true_peak_limiter_in_place(
    left: &mut [f32],
    right: &mut [f32],
    sample_rate: SampleRate,
    ceiling_dbtp: f64,
) -> bool {
    let ceiling_linear = db_to_linear(ceiling_dbtp - TRUE_PEAK_TRIM_MARGIN_DB);
    let mut engaged = false;
    let release_coeff = (-1.0 / (0.05 * f64::from(sample_rate.get()).max(1.0))).exp();

    let mut env = 1.0_f64;
    for (l, r) in left.iter_mut().zip(right.iter_mut()) {
        let peak = f64::from(l.abs().max(r.abs()));
        let desired_gain = if peak > ceiling_linear && peak > 0.0 {
            engaged = true;
            ceiling_linear / peak
        } else {
            1.0
        };
        if desired_gain < env {
            env = desired_gain;
        } else {
            env = desired_gain + (env - desired_gain) * release_coeff;
        }
        *l = (f64::from(*l) * env) as f32;
        *r = (f64::from(*r) * env) as f32;
    }

    for _ in 0..MAX_TRUE_PEAK_TRIM_PASSES {
        let metrics = analyze_stereo_slices_detailed(left, right, sample_rate);
        if metrics.true_peak_dbtp <= ceiling_dbtp {
            break;
        }
        engaged = true;
        let overshoot_db = metrics.true_peak_dbtp - ceiling_dbtp + TRUE_PEAK_TRIM_MARGIN_DB;
        let trim = db_to_linear(-overshoot_db);
        apply_gain_in_place(left, right, trim);
    }

    engaged
}

pub fn normalize_stereo_loudness(
    left: &[f32],
    right: &[f32],
    sample_rate: SampleRate,
    target: LoudnessNormalizationTarget,
    true_peak_ceiling_dbtp: f64,
) -> NormalizedAudioResult {
    let (mut norm_l, mut norm_r) = sanitize_and_remove_dc(left, right);
    let pre = analyze_stereo_slices_detailed(&norm_l, &norm_r, sample_rate);

    let mut applied_gain_db = 0.0_f64;
    let mut limiter_engaged = false;

    if let Some(target_lufs) = target.target_lufs()
        && pre.integrated_lufs > SILENCE_DBFS + SILENCE_GATE_MARGIN_DB
        && pre.integrated_lufs.is_finite()
    {
        applied_gain_db = (target_lufs - pre.integrated_lufs).clamp(MAX_ATTEN_DB, MAX_BOOST_DB);
        let gain_linear = db_to_linear(applied_gain_db);
        apply_gain_in_place(&mut norm_l, &mut norm_r, gain_linear);
    }

    if target.target_lufs().is_some() || pre.true_peak_dbtp > true_peak_ceiling_dbtp {
        limiter_engaged = apply_true_peak_limiter_in_place(
            &mut norm_l,
            &mut norm_r,
            sample_rate,
            true_peak_ceiling_dbtp,
        );
    }

    let post = analyze_stereo_slices_detailed(&norm_l, &norm_r, sample_rate);

    NormalizedAudioResult {
        left: norm_l,
        right: norm_r,
        pre_lufs: pre.integrated_lufs,
        post_lufs: post.integrated_lufs,
        pre_true_peak_dbtp: pre.true_peak_dbtp,
        post_true_peak_dbtp: post.true_peak_dbtp,
        applied_gain_db,
        limiter_engaged,
        clip_sample_count: post.core.clip_sample_count,
        nan_inf_count: post.core.nan_inf_count,
        dc_offset_l: post.core.dc_offset_l,
        dc_offset_r: post.core.dc_offset_r,
    }
}
