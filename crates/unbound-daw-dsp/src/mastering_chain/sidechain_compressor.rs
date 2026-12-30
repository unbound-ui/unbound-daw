use std::f64::consts::PI;

use serde::{Deserialize, Serialize};

use crate::mastering_chain::error::MasteringChainError;
use crate::simd_kernels::{BlockGainRamp, SIMD_LANE_WIDTH, mix_add_stereo_ramp};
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

const LN_10_OVER_20: f64 = std::f64::consts::LN_10 / 20.0;
const COMP_BLOCK_CHUNK: usize = 64;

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
    cached_attack_ms: f64,
    cached_attack_coef: f64,
    cached_release_ms: f64,
    cached_release_coef: f64,
    hpf_alpha: f64,
    hpf_scale: f64,
    hpf_prev_in: [f64; 2],
    hpf_prev_out: [f64; 2],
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
        let attack_ms = config.attack_ms.max(MIN_COMPRESSOR_ATTACK_MS);
        let release_ms = config.release_ms.max(MIN_COMPRESSOR_RELEASE_MS);
        let attack_coef = (-1.0 / (attack_ms * 0.001 * sample_rate_hz).max(1.0)).exp();
        let release_coef = (-1.0 / (release_ms * 0.001 * sample_rate_hz).max(1.0)).exp();
        Ok(Self {
            sample_rate_hz,
            enabled: config.enabled,
            sidechain_source: config.sidechain_source,
            threshold_db: ParamSmoother::new(config.threshold_db, tau, sample_rate_hz),
            ratio: ParamSmoother::new(config.ratio, tau, sample_rate_hz),
            attack_ms: ParamSmoother::new(attack_ms, tau, sample_rate_hz),
            release_ms: ParamSmoother::new(release_ms, tau, sample_rate_hz),
            knee_db: ParamSmoother::new(config.knee_db, tau, sample_rate_hz),
            makeup_gain_db: ParamSmoother::new(config.makeup_gain_db, tau, sample_rate_hz),
            dry_wet: ParamSmoother::new(config.dry_wet, tau, sample_rate_hz),
            cached_attack_ms: attack_ms,
            cached_attack_coef: attack_coef,
            cached_release_ms: release_ms,
            cached_release_coef: release_coef,
            hpf_alpha,
            hpf_scale: 0.5 * (1.0 + hpf_alpha),
            hpf_prev_in: [0.0; 2],
            hpf_prev_out: [0.0; 2],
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
    fn refresh_time_coefs(&mut self, attack_ms: f64, release_ms: f64) {
        if (attack_ms - self.cached_attack_ms).abs() > 1e-12 {
            self.cached_attack_ms = attack_ms;
            self.cached_attack_coef =
                (-1.0 / (attack_ms * 0.001 * self.sample_rate_hz).max(1.0)).exp();
        }
        if (release_ms - self.cached_release_ms).abs() > 1e-12 {
            self.cached_release_ms = release_ms;
            self.cached_release_coef =
                (-1.0 / (release_ms * 0.001 * self.sample_rate_hz).max(1.0)).exp();
        }
    }

    #[inline]
    fn all_params_settled(&self) -> bool {
        self.threshold_db.is_settled()
            && self.ratio.is_settled()
            && self.attack_ms.is_settled()
            && self.release_ms.is_settled()
            && self.knee_db.is_settled()
            && self.makeup_gain_db.is_settled()
            && self.dry_wet.is_settled()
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

        self.refresh_time_coefs(attack_ms, release_ms);

        let det = match self.sidechain_source {
            SidechainSource::Internal => [xl, xr],
            SidechainSource::External => [kl_raw, kr_raw],
        };

        let hpf = [
            flush_denormal(
                self.hpf_scale * (det[0] - self.hpf_prev_in[0])
                    + self.hpf_alpha * self.hpf_prev_out[0],
            ),
            flush_denormal(
                self.hpf_scale * (det[1] - self.hpf_prev_in[1])
                    + self.hpf_alpha * self.hpf_prev_out[1],
            ),
        ];
        self.hpf_prev_in = det;
        self.hpf_prev_out = hpf;

        let peak = hpf[0].abs().max(hpf[1].abs());
        let inst_sq = 0.5 * (hpf[0] * hpf[0] + hpf[1] * hpf[1]);
        self.rms_sq = flush_denormal(self.rms_coef * self.rms_sq + (1.0 - self.rms_coef) * inst_sq);
        let detector = 0.7 * peak + 0.3 * self.rms_sq.sqrt();
        let level_db = if detector > 1e-6 {
            20.0 * detector.log10()
        } else {
            -120.0
        };

        let coef = if level_db > self.env_db {
            self.cached_attack_coef
        } else {
            self.cached_release_coef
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
        let (key_l, key_r) =
            resolve_key_slices(self.sidechain_source, in_l, in_r, external_key, len)?;
        if len == 0 {
            return Ok(());
        }

        let settled = self.all_params_settled();

        if !self.enabled {
            if !settled {
                for i in 0..len {
                    let (ol, or) = self.process_frame(in_l[i], in_r[i], key_l[i], key_r[i]);
                    out_l[i] = ol;
                    out_r[i] = or;
                }
                return Ok(());
            }
            self.last_gain_reduction_db = 0.0;
            for i in 0..len {
                out_l[i] = sanitize(in_l[i]);
                out_r[i] = sanitize(in_r[i]);
            }
            return Ok(());
        }

        if !settled {
            for i in 0..len {
                let (ol, or) = self.process_frame(in_l[i], in_r[i], key_l[i], key_r[i]);
                out_l[i] = ol;
                out_r[i] = or;
            }
            return Ok(());
        }

        let threshold_db = self.threshold_db.target();
        let ratio = self.ratio.target().max(MIN_COMPRESSOR_RATIO);
        let slope = 1.0 - 1.0 / ratio;
        let attack_ms = self.attack_ms.target().max(MIN_COMPRESSOR_ATTACK_MS);
        let release_ms = self.release_ms.target().max(MIN_COMPRESSOR_RELEASE_MS);
        self.refresh_time_coefs(attack_ms, release_ms);

        let knee_db = self.knee_db.target().max(0.0);
        let half_knee = 0.5 * knee_db;
        let inv_two_knee = if knee_db > 1e-6 {
            1.0 / (2.0 * knee_db)
        } else {
            0.0
        };
        let makeup_db = self.makeup_gain_db.target();
        let makeup_linear = 10.0_f64.powf(makeup_db / 20.0);
        let dry_wet = self.dry_wet.target().clamp(0.0, 1.0);
        let dry = 1.0 - dry_wet;
        let makeup_total_gain = dry + makeup_linear * dry_wet;
        let attack_coef = self.cached_attack_coef;
        let release_coef = self.cached_release_coef;
        let rms_coef = self.rms_coef;
        let one_minus_rms = 1.0 - rms_coef;
        let hpf_scale = self.hpf_scale;
        let hpf_alpha = self.hpf_alpha;
        let use_ext = self.sidechain_source == SidechainSource::External;

        let mut san_l = [0.0_f64; COMP_BLOCK_CHUNK];
        let mut san_r = [0.0_f64; COMP_BLOCK_CHUNK];
        let mut gains = [0.0_f64; COMP_BLOCK_CHUNK];

        let mut offset = 0;
        while offset < len {
            let chunk_len = (len - offset).min(COMP_BLOCK_CHUNK);
            let mut all_makeup_only = true;

            for i in 0..chunk_len {
                let idx = offset + i;
                let xl = sanitize(in_l[idx]);
                let xr = sanitize(in_r[idx]);
                san_l[i] = xl;
                san_r[i] = xr;

                let det = if use_ext {
                    [sanitize(key_l[idx]), sanitize(key_r[idx])]
                } else {
                    [xl, xr]
                };

                let hpf = [
                    flush_denormal(
                        hpf_scale * (det[0] - self.hpf_prev_in[0])
                            + hpf_alpha * self.hpf_prev_out[0],
                    ),
                    flush_denormal(
                        hpf_scale * (det[1] - self.hpf_prev_in[1])
                            + hpf_alpha * self.hpf_prev_out[1],
                    ),
                ];
                self.hpf_prev_in = det;
                self.hpf_prev_out = hpf;

                let peak = hpf[0].abs().max(hpf[1].abs());
                let inst_sq = 0.5 * (hpf[0] * hpf[0] + hpf[1] * hpf[1]);
                self.rms_sq = flush_denormal(rms_coef * self.rms_sq + one_minus_rms * inst_sq);
                let detector = 0.7 * peak + 0.3 * self.rms_sq.sqrt();
                let level_db = if detector > 1e-6 {
                    20.0 * detector.log10()
                } else {
                    -120.0
                };

                let coef = if level_db > self.env_db {
                    attack_coef
                } else {
                    release_coef
                };
                self.env_db = coef * self.env_db + (1.0 - coef) * level_db;

                let over_db = self.env_db - threshold_db;
                let reduction_db = if knee_db <= 1e-6 {
                    if over_db > 0.0 { over_db * slope } else { 0.0 }
                } else if over_db <= -half_knee {
                    0.0
                } else if over_db >= half_knee {
                    over_db * slope
                } else {
                    let x = over_db + half_knee;
                    (x * x * inv_two_knee) * slope
                };

                self.last_gain_reduction_db = reduction_db;
                if reduction_db > self.peak_gain_reduction_db {
                    self.peak_gain_reduction_db = reduction_db;
                }

                if reduction_db == 0.0 {
                    gains[i] = makeup_total_gain;
                } else {
                    all_makeup_only = false;
                    let gain = makeup_linear * (-reduction_db * LN_10_OVER_20).exp();
                    gains[i] = dry + gain * dry_wet;
                }
            }

            let out_l_slice = &mut out_l[offset..offset + chunk_len];
            let out_r_slice = &mut out_r[offset..offset + chunk_len];

            if all_makeup_only {
                out_l_slice.fill(0.0);
                out_r_slice.fill(0.0);
                let ramp = BlockGainRamp::constant(makeup_total_gain);
                mix_add_stereo_ramp(
                    out_l_slice,
                    out_r_slice,
                    &san_l[..chunk_len],
                    &san_r[..chunk_len],
                    ramp,
                    ramp,
                );
                flush_denormal_slice(out_l_slice);
                flush_denormal_slice(out_r_slice);
            } else {
                apply_stereo_gains_chunked(
                    out_l_slice,
                    out_r_slice,
                    &san_l[..chunk_len],
                    &san_r[..chunk_len],
                    &gains[..chunk_len],
                );
            }

            offset += chunk_len;
        }

        Ok(())
    }
}

#[inline]
fn flush_denormal_slice(samples: &mut [f64]) {
    let (chunks, rem) = samples.as_chunks_mut::<SIMD_LANE_WIDTH>();
    for chunk in chunks {
        for slot in chunk.iter_mut() {
            *slot = flush_denormal(*slot);
        }
    }
    for slot in rem {
        *slot = flush_denormal(*slot);
    }
}

#[inline]
fn apply_stereo_gains_chunked(
    out_l: &mut [f64],
    out_r: &mut [f64],
    src_l: &[f64],
    src_r: &[f64],
    gains: &[f64],
) {
    let (ol_chunks, ol_rem) = out_l.as_chunks_mut::<SIMD_LANE_WIDTH>();
    let (or_chunks, or_rem) = out_r.as_chunks_mut::<SIMD_LANE_WIDTH>();
    let (sl_chunks, sl_rem) = src_l.as_chunks::<SIMD_LANE_WIDTH>();
    let (sr_chunks, sr_rem) = src_r.as_chunks::<SIMD_LANE_WIDTH>();
    let (g_chunks, g_rem) = gains.as_chunks::<SIMD_LANE_WIDTH>();

    for ((((olc, orc), slc), src), gc) in ol_chunks
        .iter_mut()
        .zip(or_chunks.iter_mut())
        .zip(sl_chunks.iter())
        .zip(sr_chunks.iter())
        .zip(g_chunks.iter())
    {
        for lane in 0..SIMD_LANE_WIDTH {
            let g = gc[lane];
            olc[lane] = flush_denormal(slc[lane] * g);
            orc[lane] = flush_denormal(src[lane] * g);
        }
    }

    for i in 0..g_rem.len() {
        let g = g_rem[i];
        ol_rem[i] = flush_denormal(sl_rem[i] * g);
        or_rem[i] = flush_denormal(sr_rem[i] * g);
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

#[cfg(test)]
mod tests {
    use assert_no_alloc::assert_no_alloc;

    use super::*;

    struct ScalarRefCompressor {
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

    impl ScalarRefCompressor {
        fn new(config: SidechainCompressorConfig, sample_rate_hz: f64) -> Self {
            let tau = config.smoothing_tau_ms;
            let hpf_alpha = (-2.0 * PI * config.sidechain_hpf_hz / sample_rate_hz).exp();
            let rms_coef = (-1.0 / (0.005 * sample_rate_hz).max(1.0)).exp();
            Self {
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
            }
        }

        fn process_frame(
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
            self.rms_sq =
                flush_denormal(self.rms_coef * self.rms_sq + (1.0 - self.rms_coef) * inst_sq);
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
    }

    fn sample_config(source: SidechainSource, knee_db: f64) -> SidechainCompressorConfig {
        SidechainCompressorConfig {
            enabled: true,
            sidechain_source: source,
            threshold_db: -18.0,
            ratio: 4.5,
            attack_ms: 6.0,
            release_ms: 80.0,
            knee_db,
            makeup_gain_db: 3.0,
            dry_wet: 0.85,
            sidechain_hpf_hz: 90.0,
            smoothing_tau_ms: 5.0,
        }
    }

    #[test]
    fn compressor_matches_scalar_reference_within_1e_5() {
        let sr = 48_000.0;
        for &(source, knee_db, amp) in &[
            (SidechainSource::Internal, 6.0, 0.8),
            (SidechainSource::Internal, 0.0, 0.02),
            (SidechainSource::External, 6.0, 0.7),
        ] {
            let cfg = sample_config(source, knee_db);
            let mut scalar = ScalarRefCompressor::new(cfg, sr);
            let mut comp = SidechainCompressor::new(cfg, sr).expect("valid config");

            let mut in_l = [0.0_f64; 96];
            let mut in_r = [0.0_f64; 96];
            let mut key_l = [0.0_f64; 96];
            let mut key_r = [0.0_f64; 96];
            let mut out_l = [0.0_f64; 96];
            let mut out_r = [0.0_f64; 96];
            let mut max_diff = 0.0_f64;

            for blk in 0..16 {
                for i in 0..96 {
                    let t = (blk * 96 + i) as f64 / sr;
                    in_l[i] = (2.0 * PI * 240.0 * t).sin() * amp;
                    in_r[i] = (2.0 * PI * 360.0 * t).cos() * (amp * 0.9);
                    key_l[i] = (2.0 * PI * 180.0 * t).sin() * 0.9;
                    key_r[i] = (2.0 * PI * 270.0 * t).cos() * 0.85;
                }

                let ext = match source {
                    SidechainSource::Internal => None,
                    SidechainSource::External => Some((&key_l[..], &key_r[..])),
                };

                assert_no_alloc(|| {
                    let _ = comp.process_block(&in_l, &in_r, ext, &mut out_l, &mut out_r);
                });

                for i in 0..96 {
                    let (kl, kr) = match source {
                        SidechainSource::Internal => (in_l[i], in_r[i]),
                        SidechainSource::External => (key_l[i], key_r[i]),
                    };
                    let (sl, sr_out) = scalar.process_frame(in_l[i], in_r[i], kl, kr);
                    max_diff = max_diff
                        .max((sl - out_l[i]).abs())
                        .max((sr_out - out_r[i]).abs());
                }
            }

            assert!(
                max_diff < 1e-5,
                "source={source:?} knee={knee_db} max_diff={max_diff}"
            );
            assert!((scalar.peak_gain_reduction_db - comp.peak_gain_reduction_db()).abs() < 1e-5);
            assert!((scalar.last_gain_reduction_db - comp.last_gain_reduction_db()).abs() < 1e-5);
        }
    }

    #[test]
    fn compressor_process_block_matches_process_frame_across_chunk_boundaries() {
        let sr = 48_000.0;
        let cfg = sample_config(SidechainSource::Internal, 4.0);
        let mut by_frame = SidechainCompressor::new(cfg, sr).expect("valid config");
        let mut by_block = SidechainCompressor::new(cfg, sr).expect("valid config");

        let lengths = [0usize, 1, 7, 8, 37, 64, 130];
        let mut max_diff = 0.0_f64;
        let mut sample_idx = 0usize;

        for &len in &lengths {
            let mut in_l = vec![0.0_f64; len];
            let mut in_r = vec![0.0_f64; len];
            for i in 0..len {
                let t = (sample_idx + i) as f64 / sr;
                in_l[i] = (2.0 * PI * 300.0 * t).sin() * 0.75;
                in_r[i] = (2.0 * PI * 450.0 * t).cos() * 0.7;
            }
            sample_idx += len;

            let mut fl = vec![0.0_f64; len];
            let mut fr = vec![0.0_f64; len];
            for i in 0..len {
                let (ol, or) = by_frame.process_frame(in_l[i], in_r[i], in_l[i], in_r[i]);
                fl[i] = ol;
                fr[i] = or;
            }

            let mut bl = vec![0.0_f64; len];
            let mut br = vec![0.0_f64; len];
            assert_no_alloc(|| {
                let _ = by_block.process_block(&in_l, &in_r, None, &mut bl, &mut br);
            });

            for i in 0..len {
                max_diff = max_diff
                    .max((fl[i] - bl[i]).abs())
                    .max((fr[i] - br[i]).abs());
            }
        }

        assert!(max_diff < 1e-12, "max_diff={max_diff}");
    }

    #[test]
    fn compressor_boundary_non_finite_bypass_and_validation_errors() {
        let sr = 48_000.0;
        let mut comp = SidechainCompressor::new(sample_config(SidechainSource::External, 6.0), sr)
            .expect("valid config");

        let missing_err =
            comp.process_block(&[0.5; 4], &[0.5; 4], None, &mut [0.0; 4], &mut [0.0; 4]);
        assert!(matches!(
            missing_err,
            Err(MasteringChainError::MissingExternalSidechainKey)
        ));

        let len_err = comp.process_block(
            &[0.5; 4],
            &[0.5; 4],
            Some((&[0.5; 2], &[0.5; 2])),
            &mut [0.0; 4],
            &mut [0.0; 4],
        );
        assert!(matches!(
            len_err,
            Err(MasteringChainError::SidechainLengthMismatch { .. })
        ));

        let in_l = [f64::NAN, f64::INFINITY, -0.4, f64::NEG_INFINITY];
        let in_r = [0.3, f64::NEG_INFINITY, f64::NAN, 0.2];
        let key_l = [f64::INFINITY, 0.8, f64::NAN, 0.5];
        let key_r = [0.6, f64::NAN, f64::NEG_INFINITY, 0.4];
        let mut out_l = [0.0_f64; 4];
        let mut out_r = [0.0_f64; 4];
        assert!(
            comp.process_block(&in_l, &in_r, Some((&key_l, &key_r)), &mut out_l, &mut out_r)
                .is_ok()
        );
        assert!(out_l.iter().all(|s| s.is_finite()));
        assert!(out_r.iter().all(|s| s.is_finite()));

        comp.set_enabled(false);
        comp.reset_metering();
        assert_eq!(comp.peak_gain_reduction_db(), 0.0);

        let bypass_in_l = [0.25, f64::NAN, -0.5, 0.1];
        let bypass_in_r = [-0.15, 0.4, f64::INFINITY, -0.3];
        assert!(
            comp.process_block(
                &bypass_in_l,
                &bypass_in_r,
                Some((&key_l, &key_r)),
                &mut out_l,
                &mut out_r
            )
            .is_ok()
        );
        assert_eq!(out_l, [0.25, 0.0, -0.5, 0.1]);
        assert_eq!(out_r, [-0.15, 0.4, 0.0, -0.3]);
        assert_eq!(comp.last_gain_reduction_db(), 0.0);
    }

    #[test]
    fn compressor_dynamic_smoothing_matches_frame_by_frame() {
        let sr = 48_000.0;
        let cfg = sample_config(SidechainSource::Internal, 6.0);
        let mut by_frame = SidechainCompressor::new(cfg, sr).expect("valid config");
        let mut by_block = SidechainCompressor::new(cfg, sr).expect("valid config");

        by_frame.set_threshold_db(-26.0).expect("valid threshold");
        by_block.set_threshold_db(-26.0).expect("valid threshold");
        by_frame.set_ratio(8.0).expect("valid ratio");
        by_block.set_ratio(8.0).expect("valid ratio");
        by_frame.set_attack_ms(2.0).expect("valid attack");
        by_block.set_attack_ms(2.0).expect("valid attack");
        by_frame.set_release_ms(140.0).expect("valid release");
        by_block.set_release_ms(140.0).expect("valid release");
        by_frame.set_makeup_gain_db(5.0).expect("valid makeup");
        by_block.set_makeup_gain_db(5.0).expect("valid makeup");
        by_frame.set_dry_wet(0.6).expect("valid dry_wet");
        by_block.set_dry_wet(0.6).expect("valid dry_wet");

        let mut in_l = [0.0_f64; 128];
        let mut in_r = [0.0_f64; 128];
        for i in 0..128 {
            let t = i as f64 / sr;
            in_l[i] = (2.0 * PI * 220.0 * t).sin() * 0.85;
            in_r[i] = (2.0 * PI * 330.0 * t).cos() * 0.8;
        }

        let mut fl = [0.0_f64; 128];
        let mut fr = [0.0_f64; 128];
        for i in 0..128 {
            let (ol, or) = by_frame.process_frame(in_l[i], in_r[i], in_l[i], in_r[i]);
            fl[i] = ol;
            fr[i] = or;
        }

        let mut bl = [0.0_f64; 128];
        let mut br = [0.0_f64; 128];
        by_block
            .process_block(&in_l, &in_r, None, &mut bl, &mut br)
            .expect("valid block");

        let max_diff = fl
            .iter()
            .zip(bl.iter())
            .chain(fr.iter().zip(br.iter()))
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f64, f64::max);
        assert!(max_diff < 1e-12, "max_diff={max_diff}");
    }
}
