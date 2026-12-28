use std::f64::consts::PI;

use serde::{Deserialize, Serialize};

use crate::mastering_chain::error::MasteringChainError;
use crate::smoother::{ParamSmoother, flush_denormal};

pub const MIN_COMPRESSOR_THRESHOLD_DB: f64 = -60.0;
pub const MAX_COMPRESSOR_THRESHOLD_DB: f64 = 0.0;
pub const MIN_COMPRESSOR_RATIO: f64 = 1.0;
pub const MAX_COMPRESSOR_RATIO: f64 = 20.0;
pub const MIN_COMPRESSOR_ATTACK_MS: f64 = 0.1;
pub const MAX_COMPRESSOR_ATTACK_MS: f64 = 250.0;
pub const MIN_COMPRESSOR_RELEASE_MS: f64 = 5.0;
pub const MAX_COMPRESSOR_RELEASE_MS: f64 = 2_000.0;
pub const MIN_COMPRESSOR_KNEE_DB: f64 = 0.0;
pub const MAX_COMPRESSOR_KNEE_DB: f64 = 24.0;
pub const MIN_COMPRESSOR_MAKEUP_GAIN_DB: f64 = -12.0;
pub const MAX_COMPRESSOR_MAKEUP_GAIN_DB: f64 = 24.0;
pub const MIN_COMPRESSOR_SIDECHAIN_HPF_HZ: f64 = 20.0;
pub const MAX_COMPRESSOR_SIDECHAIN_HPF_HZ: f64 = 500.0;
pub const MIN_SMOOTHING_TAU_MS: f64 = 0.5;
pub const MAX_SMOOTHING_TAU_MS: f64 = 100.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SidechainSource {
    Internal,
    External,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SidechainCompressorConfig {
    pub enabled: bool,
    pub sidechain_source: SidechainSource,
    pub threshold_db: f64,
    pub ratio: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub knee_db: f64,
    pub makeup_gain_db: f64,
    pub dry_wet: f64,
    pub sidechain_hpf_hz: f64,
    pub smoothing_tau_ms: f64,
}

impl SidechainCompressorConfig {
    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), MasteringChainError> {
        let nyquist_hz = sample_rate_hz * 0.5;
        validate_range(
            "compressor.threshold_db",
            self.threshold_db,
            MIN_COMPRESSOR_THRESHOLD_DB,
            MAX_COMPRESSOR_THRESHOLD_DB,
        )?;
        validate_range(
            "compressor.ratio",
            self.ratio,
            MIN_COMPRESSOR_RATIO,
            MAX_COMPRESSOR_RATIO,
        )?;
        validate_range(
            "compressor.attack_ms",
            self.attack_ms,
            MIN_COMPRESSOR_ATTACK_MS,
            MAX_COMPRESSOR_ATTACK_MS,
        )?;
        validate_range(
            "compressor.release_ms",
            self.release_ms,
            MIN_COMPRESSOR_RELEASE_MS,
            MAX_COMPRESSOR_RELEASE_MS,
        )?;
        validate_range(
            "compressor.knee_db",
            self.knee_db,
            MIN_COMPRESSOR_KNEE_DB,
            MAX_COMPRESSOR_KNEE_DB,
        )?;
        validate_range(
            "compressor.makeup_gain_db",
            self.makeup_gain_db,
            MIN_COMPRESSOR_MAKEUP_GAIN_DB,
            MAX_COMPRESSOR_MAKEUP_GAIN_DB,
        )?;
        validate_range("compressor.dry_wet", self.dry_wet, 0.0, 1.0)?;
        validate_finite("compressor.sidechain_hpf_hz", self.sidechain_hpf_hz)?;
        if self.sidechain_hpf_hz >= nyquist_hz {
            return Err(MasteringChainError::FrequencyExceedsNyquist {
                field: "compressor.sidechain_hpf_hz",
                freq_hz: self.sidechain_hpf_hz,
                nyquist_hz,
            });
        }
        validate_range(
            "compressor.sidechain_hpf_hz",
            self.sidechain_hpf_hz,
            MIN_COMPRESSOR_SIDECHAIN_HPF_HZ,
            MAX_COMPRESSOR_SIDECHAIN_HPF_HZ.min(nyquist_hz * 0.95),
        )?;
        validate_range(
            "compressor.smoothing_tau_ms",
            self.smoothing_tau_ms,
            MIN_SMOOTHING_TAU_MS,
            MAX_SMOOTHING_TAU_MS,
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct SidechainCompressor {
    sample_rate_hz: f64,
    enabled: bool,
    sidechain_source: SidechainSource,
    threshold_db: ParamSmoother,
    ratio: ParamSmoother,
    attack_ms: ParamSmoother,
    release_ms: ParamSmoother,
    knee_db: ParamSmoother,
    makeup_gain_db: ParamSmoother,
    dry_wet: ParamSmoother,
    hpf_alpha: f64,
    hpf_prev_in_l: f64,
    hpf_prev_out_l: f64,
    hpf_prev_in_r: f64,
    hpf_prev_out_r: f64,
    env_db: f64,
    rms_sq: f64,
    rms_coef: f64,
    last_gain_reduction_db: f64,
    peak_gain_reduction_db: f64,
}

impl SidechainCompressor {
    pub fn new(
        config: SidechainCompressorConfig,
        sample_rate_hz: f64,
    ) -> Result<Self, MasteringChainError> {
        validate_sample_rate(sample_rate_hz)?;
        config.validate(sample_rate_hz)?;
        let tau = config.smoothing_tau_ms;
        let hpf_alpha = (-2.0 * PI * config.sidechain_hpf_hz / sample_rate_hz).exp();
        let rms_coef = (-1.0 / (0.005 * sample_rate_hz).max(1.0)).exp();
        Ok(Self {
            sample_rate_hz,
            enabled: config.enabled,
            sidechain_source: config.sidechain_source,
            threshold_db: ParamSmoother::new(config.threshold_db, tau, sample_rate_hz),
            ratio: ParamSmoother::new(config.ratio, tau, sample_rate_hz),
            attack_ms: ParamSmoother::new(config.attack_ms, tau, sample_rate_hz),
            release_ms: ParamSmoother::new(config.release_ms, tau, sample_rate_hz),
            knee_db: ParamSmoother::new(config.knee_db, tau, sample_rate_hz),
            makeup_gain_db: ParamSmoother::new(config.makeup_gain_db, tau, sample_rate_hz),
            dry_wet: ParamSmoother::new(config.dry_wet, tau, sample_rate_hz),
            hpf_alpha,
            hpf_prev_in_l: 0.0,
            hpf_prev_out_l: 0.0,
            hpf_prev_in_r: 0.0,
            hpf_prev_out_r: 0.0,
            env_db: -120.0,
            rms_sq: 0.0,
            rms_coef,
            last_gain_reduction_db: 0.0,
            peak_gain_reduction_db: 0.0,
        })
    }

    pub const fn sidechain_source(&self) -> SidechainSource {
        self.sidechain_source
    }

    pub fn set_sidechain_source(&mut self, source: SidechainSource) {
        self.sidechain_source = source;
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn set_threshold_db(&mut self, value: f64) -> Result<(), MasteringChainError> {
        validate_range(
            "compressor.threshold_db",
            value,
            MIN_COMPRESSOR_THRESHOLD_DB,
            MAX_COMPRESSOR_THRESHOLD_DB,
        )?;
        self.threshold_db.set_target(value);
        Ok(())
    }

    pub fn set_ratio(&mut self, value: f64) -> Result<(), MasteringChainError> {
        validate_range(
            "compressor.ratio",
            value,
            MIN_COMPRESSOR_RATIO,
            MAX_COMPRESSOR_RATIO,
        )?;
        self.ratio.set_target(value);
        Ok(())
    }

    pub fn set_attack_ms(&mut self, value: f64) -> Result<(), MasteringChainError> {
        validate_range(
            "compressor.attack_ms",
            value,
            MIN_COMPRESSOR_ATTACK_MS,
            MAX_COMPRESSOR_ATTACK_MS,
        )?;
        self.attack_ms.set_target(value);
        Ok(())
    }

    pub fn set_release_ms(&mut self, value: f64) -> Result<(), MasteringChainError> {
        validate_range(
            "compressor.release_ms",
            value,
            MIN_COMPRESSOR_RELEASE_MS,
            MAX_COMPRESSOR_RELEASE_MS,
        )?;
        self.release_ms.set_target(value);
        Ok(())
    }

    pub fn set_knee_db(&mut self, value: f64) -> Result<(), MasteringChainError> {
        validate_range(
            "compressor.knee_db",
            value,
            MIN_COMPRESSOR_KNEE_DB,
            MAX_COMPRESSOR_KNEE_DB,
        )?;
        self.knee_db.set_target(value);
        Ok(())
    }

    pub fn set_makeup_gain_db(&mut self, value: f64) -> Result<(), MasteringChainError> {
        validate_range(
            "compressor.makeup_gain_db",
            value,
            MIN_COMPRESSOR_MAKEUP_GAIN_DB,
            MAX_COMPRESSOR_MAKEUP_GAIN_DB,
        )?;
        self.makeup_gain_db.set_target(value);
        Ok(())
    }

    pub fn set_dry_wet(&mut self, value: f64) -> Result<(), MasteringChainError> {
        validate_range("compressor.dry_wet", value, 0.0, 1.0)?;
        self.dry_wet.set_target(value);
        Ok(())
    }

    pub const fn last_gain_reduction_db(&self) -> f64 {
        self.last_gain_reduction_db
    }

    pub const fn peak_gain_reduction_db(&self) -> f64 {
        self.peak_gain_reduction_db
    }

    pub fn reset_metering(&mut self) {
        self.peak_gain_reduction_db = 0.0;
    }

    #[inline]
    pub fn process_frame(
        &mut self,
        main_l: f64,
        main_r: f64,
        key_l: f64,
        key_r: f64,
    ) -> (f64, f64) {
        let xl = sanitize(main_l);
        let xr = sanitize(main_r);
        let kl_raw = sanitize(key_l);
        let kr_raw = sanitize(key_r);

        let threshold_db = self.threshold_db.next();
        let ratio = self.ratio.next().max(MIN_COMPRESSOR_RATIO);
        let attack_ms = self.attack_ms.next().max(MIN_COMPRESSOR_ATTACK_MS);
        let release_ms = self.release_ms.next().max(MIN_COMPRESSOR_RELEASE_MS);
        let knee_db = self.knee_db.next().max(0.0);
        let makeup_db = self.makeup_gain_db.next();
        let dry_wet = self.dry_wet.next().clamp(0.0, 1.0);

        if !self.enabled {
            self.last_gain_reduction_db = 0.0;
            return (xl, xr);
        }

        let (det_l, det_r) = match self.sidechain_source {
            SidechainSource::Internal => (xl, xr),
            SidechainSource::External => (kl_raw, kr_raw),
        };

        let hpf_l = flush_denormal(
            0.5 * (1.0 + self.hpf_alpha) * (det_l - self.hpf_prev_in_l)
                + self.hpf_alpha * self.hpf_prev_out_l,
        );
        self.hpf_prev_in_l = det_l;
        self.hpf_prev_out_l = hpf_l;

        let hpf_r = flush_denormal(
            0.5 * (1.0 + self.hpf_alpha) * (det_r - self.hpf_prev_in_r)
                + self.hpf_alpha * self.hpf_prev_out_r,
        );
        self.hpf_prev_in_r = det_r;
        self.hpf_prev_out_r = hpf_r;

        let peak = hpf_l.abs().max(hpf_r.abs());
        let inst_sq = 0.5 * (hpf_l * hpf_l + hpf_r * hpf_r);
        self.rms_sq = flush_denormal(self.rms_coef * self.rms_sq + (1.0 - self.rms_coef) * inst_sq);
        let detector = 0.7 * peak + 0.3 * self.rms_sq.sqrt();
        let level_db = if detector > 1e-6 {
            20.0 * detector.log10()
        } else {
            -120.0
        };

        let attack_coef = (-1.0 / (attack_ms * 0.001 * self.sample_rate_hz).max(1.0)).exp();
        let release_coef = (-1.0 / (release_ms * 0.001 * self.sample_rate_hz).max(1.0)).exp();
        let coef = if level_db > self.env_db {
            attack_coef
        } else {
            release_coef
        };
        self.env_db = coef * self.env_db + (1.0 - coef) * level_db;

        let over_db = self.env_db - threshold_db;
        let reduction_db = compute_gain_reduction_db(over_db, ratio, knee_db);
        self.last_gain_reduction_db = reduction_db;
        if reduction_db > self.peak_gain_reduction_db {
            self.peak_gain_reduction_db = reduction_db;
        }

        let gain = 10.0_f64.powf((makeup_db - reduction_db) / 20.0);
        let dry = 1.0 - dry_wet;
        let out_l = xl * dry + (xl * gain) * dry_wet;
        let out_r = xr * dry + (xr * gain) * dry_wet;
        (flush_denormal(out_l), flush_denormal(out_r))
    }

    pub fn process_block(
        &mut self,
        in_l: &[f64],
        in_r: &[f64],
        external_key: Option<(&[f64], &[f64])>,
        out_l: &mut [f64],
        out_r: &mut [f64],
    ) -> Result<(), MasteringChainError> {
        let len = validate_stereo_io(in_l, in_r, out_l, out_r)?;
        let key_slices = resolve_key_slices(self.sidechain_source, in_l, in_r, external_key, len)?;
        for i in 0..len {
            let (ol, or) = self.process_frame(in_l[i], in_r[i], key_slices.0[i], key_slices.1[i]);
            out_l[i] = ol;
            out_r[i] = or;
        }
        Ok(())
    }
}

pub(crate) fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), MasteringChainError> {
    if !sample_rate_hz.is_finite() || !(8_000.0..=384_000.0).contains(&sample_rate_hz) {
        return Err(MasteringChainError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

pub(crate) fn validate_finite(field: &'static str, value: f64) -> Result<(), MasteringChainError> {
    if !value.is_finite() {
        return Err(MasteringChainError::NonFiniteParam { field, value });
    }
    Ok(())
}

pub(crate) fn validate_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), MasteringChainError> {
    validate_finite(field, value)?;
    if value < min || value > max {
        return Err(MasteringChainError::OutOfRangeParam {
            field,
            value,
            min,
            max,
        });
    }
    Ok(())
}

pub(crate) fn validate_stereo_io<T>(
    in_l: &[T],
    in_r: &[T],
    out_l: &[T],
    out_r: &[T],
) -> Result<usize, MasteringChainError> {
    if in_l.len() != in_r.len() {
        return Err(MasteringChainError::BufferLengthMismatch {
            left_len: in_l.len(),
            right_len: in_r.len(),
        });
    }
    if out_l.len() != out_r.len() {
        return Err(MasteringChainError::BufferLengthMismatch {
            left_len: out_l.len(),
            right_len: out_r.len(),
        });
    }
    if out_l.len() != in_l.len() {
        return Err(MasteringChainError::OutputLengthMismatch {
            input_len: in_l.len(),
            output_len: out_l.len(),
        });
    }
    Ok(in_l.len())
}

pub(crate) fn resolve_key_slices<'a, T>(
    source: SidechainSource,
    in_l: &'a [T],
    in_r: &'a [T],
    external_key: Option<(&'a [T], &'a [T])>,
    expected_len: usize,
) -> Result<(&'a [T], &'a [T]), MasteringChainError> {
    match source {
        SidechainSource::Internal => {
            if let Some((kl, kr)) = external_key {
                if kl.len() != kr.len() {
                    return Err(MasteringChainError::BufferLengthMismatch {
                        left_len: kl.len(),
                        right_len: kr.len(),
                    });
                }
                if kl.len() != expected_len {
                    return Err(MasteringChainError::SidechainLengthMismatch {
                        expected: expected_len,
                        actual: kl.len(),
                    });
                }
            }
            Ok((in_l, in_r))
        }
        SidechainSource::External => {
            let Some((kl, kr)) = external_key else {
                return Err(MasteringChainError::MissingExternalSidechainKey);
            };
            if kl.len() != kr.len() {
                return Err(MasteringChainError::BufferLengthMismatch {
                    left_len: kl.len(),
                    right_len: kr.len(),
                });
            }
            if kl.len() != expected_len {
                return Err(MasteringChainError::SidechainLengthMismatch {
                    expected: expected_len,
                    actual: kl.len(),
                });
            }
            Ok((kl, kr))
        }
    }
}

#[inline]
pub(crate) fn sanitize(sample: f64) -> f64 {
    if sample.is_finite() { sample } else { 0.0 }
}

#[inline]
fn compute_gain_reduction_db(over_db: f64, ratio: f64, knee_db: f64) -> f64 {
    let slope = 1.0 - 1.0 / ratio.max(1.0);
    if knee_db <= 1e-6 {
        if over_db > 0.0 { over_db * slope } else { 0.0 }
    } else {
        let half_knee = 0.5 * knee_db;
        if over_db <= -half_knee {
            0.0
        } else if over_db >= half_knee {
            over_db * slope
        } else {
            let x = over_db + half_knee;
            (x * x / (2.0 * knee_db)) * slope
        }
    }
}
