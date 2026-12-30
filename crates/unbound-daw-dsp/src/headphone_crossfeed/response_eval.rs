use std::f64::consts::PI;
use std::ops::{Add, Div, Mul, Sub};

use serde::{Deserialize, Serialize};

use super::crossfeed::{CrossfeedConfig, shadow_one_pole_alpha, thiran_delay_params};
use super::processor::HeadphoneSuiteConfig;
use super::speaker_sim::{
    BiquadCoeffs, EarlyReflectionTap, MonitorSimMode, SpeakerSimConfig, monitor_mode_biquad_coeffs,
    monitor_mode_early_reflections,
};
use super::{HeadphoneCrossfeedError, linear_to_db_f64, validate_sample_rate};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Complex64 {
    pub re: f64,
    pub im: f64,
}

impl Complex64 {
    pub const ZERO: Self = Self { re: 0.0, im: 0.0 };
    pub const ONE: Self = Self { re: 1.0, im: 0.0 };

    #[inline]
    pub const fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    #[inline]
    pub fn exp_i(angle_rad: f64) -> Self {
        Self {
            re: angle_rad.cos(),
            im: angle_rad.sin(),
        }
    }

    #[inline]
    pub fn scale(self, factor: f64) -> Self {
        Self {
            re: self.re * factor,
            im: self.im * factor,
        }
    }

    #[inline]
    pub fn magnitude(self) -> f64 {
        self.re.hypot(self.im)
    }

    #[inline]
    pub fn magnitude_db(self) -> f64 {
        linear_to_db_f64(self.magnitude())
    }

    #[inline]
    pub fn phase_rad(self) -> f64 {
        self.im.atan2(self.re)
    }
}

impl Add for Complex64 {
    type Output = Self;

    #[inline]
    fn add(self, rhs: Self) -> Self::Output {
        Self {
            re: self.re + rhs.re,
            im: self.im + rhs.im,
        }
    }
}

impl Sub for Complex64 {
    type Output = Self;

    #[inline]
    fn sub(self, rhs: Self) -> Self::Output {
        Self {
            re: self.re - rhs.re,
            im: self.im - rhs.im,
        }
    }
}

impl Mul for Complex64 {
    type Output = Self;

    #[inline]
    fn mul(self, rhs: Self) -> Self::Output {
        Self {
            re: self.re * rhs.re - self.im * rhs.im,
            im: self.re * rhs.im + self.im * rhs.re,
        }
    }
}

impl Div for Complex64 {
    type Output = Self;

    #[inline]
    fn div(self, rhs: Self) -> Self::Output {
        let denom = rhs.re * rhs.re + rhs.im * rhs.im;
        if denom <= 1e-30 || !denom.is_finite() {
            Self::ZERO
        } else {
            Self {
                re: (self.re * rhs.re + self.im * rhs.im) / denom,
                im: (self.im * rhs.re - self.re * rhs.im) / denom,
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FreqResponsePoint {
    pub freq_hz: f64,
    pub magnitude_db: f64,
    pub phase_rad: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ResponseCurveTarget {
    CrossfeedIpsilateral(CrossfeedConfig),
    CrossfeedContralateral(CrossfeedConfig),
    CrossfeedMonoSum(CrossfeedConfig),
    SpeakerSim(SpeakerSimConfig),
    FullSuiteMono(HeadphoneSuiteConfig),
}

#[inline]
pub fn evaluate_biquad(coeffs: BiquadCoeffs, freq_hz: f64, sample_rate_hz: f64) -> Complex64 {
    let omega = 2.0 * PI * freq_hz / sample_rate_hz;
    let z_inv1 = Complex64::exp_i(-omega);
    let z_inv2 = Complex64::exp_i(-2.0 * omega);

    let num = Complex64::new(coeffs.b0, 0.0)
        .add(z_inv1.scale(coeffs.b1))
        .add(z_inv2.scale(coeffs.b2));
    let den = Complex64::ONE
        .add(z_inv1.scale(coeffs.a1))
        .add(z_inv2.scale(coeffs.a2));
    num.div(den)
}

pub fn evaluate_biquad_cascade(
    sections: &[BiquadCoeffs],
    freq_hz: f64,
    sample_rate_hz: f64,
) -> Complex64 {
    let mut acc = Complex64::ONE;
    for coeffs in sections {
        acc = acc.mul(evaluate_biquad(*coeffs, freq_hz, sample_rate_hz));
    }
    acc
}

pub fn evaluate_early_reflections(
    taps: &[EarlyReflectionTap],
    reflection_mix: f64,
    freq_hz: f64,
    sample_rate_hz: f64,
) -> Complex64 {
    let mix = reflection_mix.clamp(0.0, 1.0);
    if mix <= 1e-12 {
        return Complex64::ONE;
    }
    let omega = 2.0 * PI * freq_hz / sample_rate_hz;
    let mut sum = Complex64::ONE;
    for tap in taps {
        let d = tap.delay_samples(sample_rate_hz);
        if d == 0 {
            continue;
        }
        let gain = mix * (tap.gain_ipsi + tap.gain_contra);
        sum = sum.add(Complex64::exp_i(-omega * (d as f64)).scale(gain));
    }
    sum
}

pub fn evaluate_speaker_sim_response(
    config: SpeakerSimConfig,
    freq_hz: f64,
    sample_rate_hz: f64,
) -> Complex64 {
    let cfg = config.sanitized();
    if cfg.mode == MonitorSimMode::Bypass {
        return Complex64::ONE;
    }
    let coeffs = monitor_mode_biquad_coeffs(cfg.mode, sample_rate_hz);
    let h_eq = evaluate_biquad_cascade(&coeffs, freq_hz, sample_rate_hz);
    let taps = monitor_mode_early_reflections(cfg.mode);
    let h_er = evaluate_early_reflections(
        &taps,
        f64::from(cfg.room_reflection_mix),
        freq_hz,
        sample_rate_hz,
    );
    h_eq.mul(h_er)
}

#[inline]
fn evaluate_shadow_one_pole_lp(alpha: f64, omega: f64) -> Complex64 {
    let z_inv1 = Complex64::exp_i(-omega);
    let num = Complex64::new(alpha, 0.0);
    let den = Complex64::ONE.sub(z_inv1.scale(1.0 - alpha));
    num.div(den)
}

pub fn evaluate_crossfeed_ipsilateral(
    config: CrossfeedConfig,
    freq_hz: f64,
    sample_rate_hz: f64,
) -> Complex64 {
    let cfg = config.sanitized();
    let g = cfg.effective_feed_ratio();
    if g <= 1e-12 {
        return Complex64::ONE;
    }
    let omega = 2.0 * PI * freq_hz / sample_rate_hz;
    let alpha = shadow_one_pole_alpha(f64::from(cfg.shadow_hz), sample_rate_hz);
    let h_lp = evaluate_shadow_one_pole_lp(alpha, omega);
    let h_hp = Complex64::ONE.sub(h_lp);

    let norm = 1.0 / (1.0 + g);
    let h_direct = Complex64::ONE.add(h_hp.scale(g)).scale(norm);
    let ap_coeffs = cfg.allpass_comp.design_coeffs(sample_rate_hz);
    let h_ap = evaluate_biquad(ap_coeffs, freq_hz, sample_rate_hz);

    let blend = (g / 0.15).clamp(0.0, 1.0);
    let h_aligned = h_direct.mul(h_ap);
    h_direct.add(h_aligned.sub(h_direct).scale(blend))
}

pub fn evaluate_crossfeed_contralateral(
    config: CrossfeedConfig,
    freq_hz: f64,
    sample_rate_hz: f64,
) -> Complex64 {
    let cfg = config.sanitized();
    let g = cfg.effective_feed_ratio();
    if g <= 1e-12 {
        return Complex64::ZERO;
    }
    let omega = 2.0 * PI * freq_hz / sample_rate_hz;
    let (int_delay, eta) = thiran_delay_params(f64::from(cfg.itd_us), sample_rate_hz);
    let z_inv1 = Complex64::exp_i(-omega);
    let h_int = Complex64::exp_i(-omega * (int_delay as f64));
    let h_thiran = Complex64::new(eta, 0.0)
        .add(z_inv1)
        .div(Complex64::ONE.add(z_inv1.scale(eta)));
    let alpha = shadow_one_pole_alpha(f64::from(cfg.shadow_hz), sample_rate_hz);
    let h_lp = evaluate_shadow_one_pole_lp(alpha, omega);
    let norm = 1.0 / (1.0 + g);
    h_int.mul(h_thiran).mul(h_lp).scale(g * norm)
}

pub fn evaluate_crossfeed_mono_sum(
    config: CrossfeedConfig,
    freq_hz: f64,
    sample_rate_hz: f64,
) -> Complex64 {
    evaluate_crossfeed_ipsilateral(config, freq_hz, sample_rate_hz).add(
        evaluate_crossfeed_contralateral(config, freq_hz, sample_rate_hz),
    )
}

pub fn evaluate_suite_mono_response(
    config: HeadphoneSuiteConfig,
    freq_hz: f64,
    sample_rate_hz: f64,
) -> Complex64 {
    evaluate_crossfeed_mono_sum(config.crossfeed, freq_hz, sample_rate_hz).mul(
        evaluate_speaker_sim_response(config.speaker_sim, freq_hz, sample_rate_hz),
    )
}

pub fn evaluate_target_at(
    target: ResponseCurveTarget,
    freq_hz: f64,
    sample_rate_hz: f64,
) -> Complex64 {
    match target {
        ResponseCurveTarget::CrossfeedIpsilateral(cfg) => {
            evaluate_crossfeed_ipsilateral(cfg, freq_hz, sample_rate_hz)
        }
        ResponseCurveTarget::CrossfeedContralateral(cfg) => {
            evaluate_crossfeed_contralateral(cfg, freq_hz, sample_rate_hz)
        }
        ResponseCurveTarget::CrossfeedMonoSum(cfg) => {
            evaluate_crossfeed_mono_sum(cfg, freq_hz, sample_rate_hz)
        }
        ResponseCurveTarget::SpeakerSim(cfg) => {
            evaluate_speaker_sim_response(cfg, freq_hz, sample_rate_hz)
        }
        ResponseCurveTarget::FullSuiteMono(cfg) => {
            evaluate_suite_mono_response(cfg, freq_hz, sample_rate_hz)
        }
    }
}

pub fn generate_log_frequencies_into(
    min_hz: f64,
    max_hz: f64,
    out_freqs: &mut [f64],
) -> Result<(), HeadphoneCrossfeedError> {
    if !min_hz.is_finite() || !max_hz.is_finite() || min_hz <= 0.0 || max_hz <= min_hz {
        return Err(HeadphoneCrossfeedError::InvalidFrequencyRange { min_hz, max_hz });
    }
    let count = out_freqs.len();
    if count == 0 {
        return Ok(());
    }
    if count == 1 {
        out_freqs[0] = min_hz;
        return Ok(());
    }
    let ratio = max_hz / min_hz;
    let denom = (count - 1) as f64;
    for (idx, slot) in out_freqs.iter_mut().enumerate() {
        *slot = min_hz * ratio.powf((idx as f64) / denom);
    }
    Ok(())
}

pub fn evaluate_log_grid_into(
    target: ResponseCurveTarget,
    sample_rate_hz: f64,
    min_hz: f64,
    max_hz: f64,
    out_points: &mut [FreqResponsePoint],
) -> Result<(), HeadphoneCrossfeedError> {
    let sr = validate_sample_rate(sample_rate_hz)?;
    if !min_hz.is_finite() || !max_hz.is_finite() || min_hz <= 0.0 || max_hz <= min_hz {
        return Err(HeadphoneCrossfeedError::InvalidFrequencyRange { min_hz, max_hz });
    }
    let count = out_points.len();
    if count == 0 {
        return Ok(());
    }
    let ratio = max_hz / min_hz;
    let denom = if count > 1 { (count - 1) as f64 } else { 1.0 };
    for (idx, slot) in out_points.iter_mut().enumerate() {
        let freq_hz = if count == 1 {
            min_hz
        } else {
            min_hz * ratio.powf((idx as f64) / denom)
        };
        let h = evaluate_target_at(target, freq_hz, sr);
        *slot = FreqResponsePoint {
            freq_hz,
            magnitude_db: h.magnitude_db(),
            phase_rad: h.phase_rad(),
        };
    }
    Ok(())
}

pub fn evaluate_log_grid(
    target: ResponseCurveTarget,
    sample_rate_hz: f64,
    min_hz: f64,
    max_hz: f64,
    num_points: usize,
) -> Result<Vec<FreqResponsePoint>, HeadphoneCrossfeedError> {
    let mut points = vec![
        FreqResponsePoint {
            freq_hz: 0.0,
            magnitude_db: 0.0,
            phase_rad: 0.0,
        };
        num_points
    ];
    evaluate_log_grid_into(target, sample_rate_hz, min_hz, max_hz, &mut points)?;
    Ok(points)
}
