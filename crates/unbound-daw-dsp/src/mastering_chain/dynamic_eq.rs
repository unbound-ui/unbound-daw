use std::f64::consts::{PI, SQRT_2};

use serde::{Deserialize, Serialize};

use crate::mastering_chain::error::MasteringChainError;
use crate::mastering_chain::sidechain_compressor::{
    MAX_SMOOTHING_TAU_MS, MIN_SMOOTHING_TAU_MS, sanitize, validate_finite, validate_range,
    validate_sample_rate, validate_stereo_io,
};
use crate::smoother::{ParamSmoother, flush_denormal};

pub const MAX_DYNAMIC_EQ_BANDS: usize = 6;
pub const MIN_DYNAMIC_EQ_FREQ_HZ: f64 = 20.0;
pub const MIN_DYNAMIC_EQ_Q: f64 = 0.25;
pub const MAX_DYNAMIC_EQ_Q: f64 = 16.0;
pub const MIN_DYNAMIC_EQ_STATIC_GAIN_DB: f64 = -18.0;
pub const MAX_DYNAMIC_EQ_STATIC_GAIN_DB: f64 = 18.0;
pub const MIN_DYNAMIC_EQ_THRESHOLD_DB: f64 = -60.0;
pub const MAX_DYNAMIC_EQ_THRESHOLD_DB: f64 = 0.0;
pub const MIN_DYNAMIC_EQ_MAX_DELTA_DB: f64 = -18.0;
pub const MAX_DYNAMIC_EQ_MAX_DELTA_DB: f64 = 18.0;
pub const MIN_DYNAMIC_EQ_ATTACK_MS: f64 = 0.5;
pub const MAX_DYNAMIC_EQ_ATTACK_MS: f64 = 250.0;
pub const MIN_DYNAMIC_EQ_RELEASE_MS: f64 = 10.0;
pub const MAX_DYNAMIC_EQ_RELEASE_MS: f64 = 2_000.0;
pub const MIN_DYNAMIC_EQ_OUTPUT_GAIN_DB: f64 = -18.0;
pub const MAX_DYNAMIC_EQ_OUTPUT_GAIN_DB: f64 = 18.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DynamicEqBandKind {
    LowShelf,
    Bell,
    HighShelf,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DynamicEqBandConfig {
    pub enabled: bool,
    pub kind: DynamicEqBandKind,
    pub freq_hz: f64,
    pub q: f64,
    pub static_gain_db: f64,
    pub dynamic_threshold_db: f64,
    pub max_dynamic_gain_db: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
}

impl DynamicEqBandConfig {
    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), MasteringChainError> {
        let nyquist_hz = sample_rate_hz * 0.5;
        validate_finite("dynamic_eq.band.freq_hz", self.freq_hz)?;
        if self.freq_hz >= nyquist_hz {
            return Err(MasteringChainError::FrequencyExceedsNyquist {
                field: "dynamic_eq.band.freq_hz",
                freq_hz: self.freq_hz,
                nyquist_hz,
            });
        }
        validate_range(
            "dynamic_eq.band.freq_hz",
            self.freq_hz,
            MIN_DYNAMIC_EQ_FREQ_HZ,
            nyquist_hz * 0.95,
        )?;
        validate_range(
            "dynamic_eq.band.q",
            self.q,
            MIN_DYNAMIC_EQ_Q,
            MAX_DYNAMIC_EQ_Q,
        )?;
        validate_range(
            "dynamic_eq.band.static_gain_db",
            self.static_gain_db,
            MIN_DYNAMIC_EQ_STATIC_GAIN_DB,
            MAX_DYNAMIC_EQ_STATIC_GAIN_DB,
        )?;
        validate_range(
            "dynamic_eq.band.dynamic_threshold_db",
            self.dynamic_threshold_db,
            MIN_DYNAMIC_EQ_THRESHOLD_DB,
            MAX_DYNAMIC_EQ_THRESHOLD_DB,
        )?;
        validate_range(
            "dynamic_eq.band.max_dynamic_gain_db",
            self.max_dynamic_gain_db,
            MIN_DYNAMIC_EQ_MAX_DELTA_DB,
            MAX_DYNAMIC_EQ_MAX_DELTA_DB,
        )?;
        validate_range(
            "dynamic_eq.band.attack_ms",
            self.attack_ms,
            MIN_DYNAMIC_EQ_ATTACK_MS,
            MAX_DYNAMIC_EQ_ATTACK_MS,
        )?;
        validate_range(
            "dynamic_eq.band.release_ms",
            self.release_ms,
            MIN_DYNAMIC_EQ_RELEASE_MS,
            MAX_DYNAMIC_EQ_RELEASE_MS,
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DynamicEqConfig {
    pub enabled: bool,
    pub bands: Vec<DynamicEqBandConfig>,
    pub output_gain_db: f64,
    pub dry_wet: f64,
    pub smoothing_tau_ms: f64,
}

impl DynamicEqConfig {
    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), MasteringChainError> {
        if self.bands.len() > MAX_DYNAMIC_EQ_BANDS {
            return Err(MasteringChainError::TooManyDynamicBands {
                count: self.bands.len(),
                max_bands: MAX_DYNAMIC_EQ_BANDS,
            });
        }
        for band in &self.bands {
            band.validate(sample_rate_hz)?;
        }
        validate_range(
            "dynamic_eq.output_gain_db",
            self.output_gain_db,
            MIN_DYNAMIC_EQ_OUTPUT_GAIN_DB,
            MAX_DYNAMIC_EQ_OUTPUT_GAIN_DB,
        )?;
        validate_range("dynamic_eq.dry_wet", self.dry_wet, 0.0, 1.0)?;
        validate_range(
            "dynamic_eq.smoothing_tau_ms",
            self.smoothing_tau_ms,
            MIN_SMOOTHING_TAU_MS,
            MAX_SMOOTHING_TAU_MS,
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    #[inline]
    fn normalized(b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> Self {
        let inv = 1.0 / a0;
        Self {
            b0: b0 * inv,
            b1: b1 * inv,
            b2: b2 * inv,
            a1: a1 * inv,
            a2: a2 * inv,
        }
    }

    #[inline]
    fn bandpass(freq_hz: f64, q: f64, sr: f64) -> Self {
        let f = freq_hz.clamp(MIN_DYNAMIC_EQ_FREQ_HZ, sr * 0.45);
        let w0 = 2.0 * PI * f / sr;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q.clamp(MIN_DYNAMIC_EQ_Q, MAX_DYNAMIC_EQ_Q));
        Self::normalized(alpha, 0.0, -alpha, 1.0 + alpha, -2.0 * cos_w0, 1.0 - alpha)
    }

    #[inline]
    fn eq_filter(kind: DynamicEqBandKind, freq_hz: f64, q: f64, gain_db: f64, sr: f64) -> Self {
        let f = freq_hz.clamp(MIN_DYNAMIC_EQ_FREQ_HZ, sr * 0.45);
        let a = 10.0_f64.powf(gain_db.clamp(-24.0, 24.0) / 40.0);
        let w0 = 2.0 * PI * f / sr;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        match kind {
            DynamicEqBandKind::Bell => {
                let alpha = sin_w0 / (2.0 * q.clamp(MIN_DYNAMIC_EQ_Q, MAX_DYNAMIC_EQ_Q));
                Self::normalized(
                    1.0 + alpha * a,
                    -2.0 * cos_w0,
                    1.0 - alpha * a,
                    1.0 + alpha / a,
                    -2.0 * cos_w0,
                    1.0 - alpha / a,
                )
            }
            DynamicEqBandKind::LowShelf => {
                let alpha = sin_w0 / SQRT_2;
                let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
                let b0 = a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
                let b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0);
                let b2 = a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
                let a0 = (a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
                let a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0);
                let a2 = (a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha;
                Self::normalized(b0, b1, b2, a0, a1, a2)
            }
            DynamicEqBandKind::HighShelf => {
                let alpha = sin_w0 / SQRT_2;
                let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
                let b0 = a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
                let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0);
                let b2 = a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
                let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
                let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w0);
                let a2 = (a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha;
                Self::normalized(b0, b1, b2, a0, a1, a2)
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    const fn new() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    #[inline]
    fn process(&mut self, input: f64, c: BiquadCoeffs) -> f64 {
        let out = c.b0 * input + self.z1;
        self.z1 = flush_denormal(c.b1 * input - c.a1 * out + self.z2);
        self.z2 = flush_denormal(c.b2 * input - c.a2 * out);
        out
    }
}

#[derive(Debug, Clone)]
struct DynamicEqBandRuntime {
    enabled: bool,
    kind: DynamicEqBandKind,
    freq_hz: ParamSmoother,
    q: ParamSmoother,
    static_gain_db: ParamSmoother,
    dynamic_threshold_db: ParamSmoother,
    max_dynamic_gain_db: ParamSmoother,
    attack_coef: f64,
    release_coef: f64,
    det_l: BiquadState,
    det_r: BiquadState,
    eq_l: BiquadState,
    eq_r: BiquadState,
    env_db: f64,
    last_dynamic_delta_db: f64,
    peak_dynamic_delta_db: f64,
}

impl DynamicEqBandRuntime {
    fn from_config(config: DynamicEqBandConfig, tau_ms: f64, sample_rate_hz: f64) -> Self {
        let attack_coef = (-1.0 / (config.attack_ms * 0.001 * sample_rate_hz).max(1.0)).exp();
        let release_coef = (-1.0 / (config.release_ms * 0.001 * sample_rate_hz).max(1.0)).exp();
        Self {
            enabled: config.enabled,
            kind: config.kind,
            freq_hz: ParamSmoother::new(config.freq_hz, tau_ms, sample_rate_hz),
            q: ParamSmoother::new(config.q, tau_ms, sample_rate_hz),
            static_gain_db: ParamSmoother::new(config.static_gain_db, tau_ms, sample_rate_hz),
            dynamic_threshold_db: ParamSmoother::new(
                config.dynamic_threshold_db,
                tau_ms,
                sample_rate_hz,
            ),
            max_dynamic_gain_db: ParamSmoother::new(
                config.max_dynamic_gain_db,
                tau_ms,
                sample_rate_hz,
            ),
            attack_coef,
            release_coef,
            det_l: BiquadState::new(),
            det_r: BiquadState::new(),
            eq_l: BiquadState::new(),
            eq_r: BiquadState::new(),
            env_db: -120.0,
            last_dynamic_delta_db: 0.0,
            peak_dynamic_delta_db: 0.0,
        }
    }

    fn inactive(sample_rate_hz: f64) -> Self {
        Self::from_config(
            DynamicEqBandConfig {
                enabled: false,
                kind: DynamicEqBandKind::Bell,
                freq_hz: 1_000.0,
                q: 1.0,
                static_gain_db: 0.0,
                dynamic_threshold_db: -24.0,
                max_dynamic_gain_db: 0.0,
                attack_ms: 10.0,
                release_ms: 100.0,
            },
            10.0,
            sample_rate_hz,
        )
    }

    #[inline]
    fn process_frame(
        &mut self,
        in_l: f64,
        in_r: f64,
        key_l: f64,
        key_r: f64,
        sr: f64,
    ) -> (f64, f64) {
        let freq_hz = self.freq_hz.next();
        let q = self.q.next();
        let static_gain_db = self.static_gain_db.next();
        let threshold_db = self.dynamic_threshold_db.next();
        let max_dynamic_db = self.max_dynamic_gain_db.next();

        if !self.enabled {
            self.last_dynamic_delta_db = 0.0;
            return (in_l, in_r);
        }

        let bpf = BiquadCoeffs::bandpass(freq_hz, q, sr);
        let dl = self.det_l.process(key_l, bpf);
        let dr = self.det_r.process(key_r, bpf);
        let det_level = dl.abs().max(dr.abs());
        let det_db = if det_level > 1e-6 {
            20.0 * det_level.log10()
        } else {
            -120.0
        };

        let coef = if det_db > self.env_db {
            self.attack_coef
        } else {
            self.release_coef
        };
        self.env_db = coef * self.env_db + (1.0 - coef) * det_db;

        let over_db = (self.env_db - threshold_db).max(0.0);
        let engagement = if over_db <= 0.0 {
            0.0
        } else {
            1.0 - (-over_db / 12.0).exp()
        };
        let dynamic_delta_db = max_dynamic_db * engagement;
        self.last_dynamic_delta_db = dynamic_delta_db;
        if dynamic_delta_db.abs() > self.peak_dynamic_delta_db.abs() {
            self.peak_dynamic_delta_db = dynamic_delta_db;
        }

        let total_gain_db = (static_gain_db + dynamic_delta_db).clamp(-24.0, 24.0);
        let eq = BiquadCoeffs::eq_filter(self.kind, freq_hz, q, total_gain_db, sr);
        let out_l = self.eq_l.process(in_l, eq);
        let out_r = self.eq_r.process(in_r, eq);
        (out_l, out_r)
    }
}

#[derive(Debug, Clone)]
pub struct DynamicEq {
    sample_rate_hz: f64,
    enabled: bool,
    band_count: usize,
    bands: [DynamicEqBandRuntime; MAX_DYNAMIC_EQ_BANDS],
    output_gain_db: ParamSmoother,
    dry_wet: ParamSmoother,
}

impl DynamicEq {
    pub fn new(config: &DynamicEqConfig, sample_rate_hz: f64) -> Result<Self, MasteringChainError> {
        validate_sample_rate(sample_rate_hz)?;
        config.validate(sample_rate_hz)?;

        let mut bands = std::array::from_fn(|_| DynamicEqBandRuntime::inactive(sample_rate_hz));
        for (idx, band_cfg) in config.bands.iter().enumerate() {
            bands[idx] = DynamicEqBandRuntime::from_config(
                *band_cfg,
                config.smoothing_tau_ms,
                sample_rate_hz,
            );
        }

        Ok(Self {
            sample_rate_hz,
            enabled: config.enabled,
            band_count: config.bands.len(),
            bands,
            output_gain_db: ParamSmoother::new(
                config.output_gain_db,
                config.smoothing_tau_ms,
                sample_rate_hz,
            ),
            dry_wet: ParamSmoother::new(config.dry_wet, config.smoothing_tau_ms, sample_rate_hz),
        })
    }

    pub const fn band_count(&self) -> usize {
        self.band_count
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn set_band_freq_hz(
        &mut self,
        band_index: usize,
        value: f64,
    ) -> Result<(), MasteringChainError> {
        self.check_band_index(band_index)?;
        let nyquist_hz = self.sample_rate_hz * 0.5;
        validate_finite("dynamic_eq.band.freq_hz", value)?;
        if value >= nyquist_hz {
            return Err(MasteringChainError::FrequencyExceedsNyquist {
                field: "dynamic_eq.band.freq_hz",
                freq_hz: value,
                nyquist_hz,
            });
        }
        validate_range(
            "dynamic_eq.band.freq_hz",
            value,
            MIN_DYNAMIC_EQ_FREQ_HZ,
            nyquist_hz * 0.95,
        )?;
        self.bands[band_index].freq_hz.set_target(value);
        Ok(())
    }

    pub fn set_band_q(&mut self, band_index: usize, value: f64) -> Result<(), MasteringChainError> {
        self.check_band_index(band_index)?;
        validate_range(
            "dynamic_eq.band.q",
            value,
            MIN_DYNAMIC_EQ_Q,
            MAX_DYNAMIC_EQ_Q,
        )?;
        self.bands[band_index].q.set_target(value);
        Ok(())
    }

    pub fn set_band_static_gain_db(
        &mut self,
        band_index: usize,
        value: f64,
    ) -> Result<(), MasteringChainError> {
        self.check_band_index(band_index)?;
        validate_range(
            "dynamic_eq.band.static_gain_db",
            value,
            MIN_DYNAMIC_EQ_STATIC_GAIN_DB,
            MAX_DYNAMIC_EQ_STATIC_GAIN_DB,
        )?;
        self.bands[band_index].static_gain_db.set_target(value);
        Ok(())
    }

    pub fn set_band_dynamic_threshold_db(
        &mut self,
        band_index: usize,
        value: f64,
    ) -> Result<(), MasteringChainError> {
        self.check_band_index(band_index)?;
        validate_range(
            "dynamic_eq.band.dynamic_threshold_db",
            value,
            MIN_DYNAMIC_EQ_THRESHOLD_DB,
            MAX_DYNAMIC_EQ_THRESHOLD_DB,
        )?;
        self.bands[band_index]
            .dynamic_threshold_db
            .set_target(value);
        Ok(())
    }

    pub fn set_band_max_dynamic_gain_db(
        &mut self,
        band_index: usize,
        value: f64,
    ) -> Result<(), MasteringChainError> {
        self.check_band_index(band_index)?;
        validate_range(
            "dynamic_eq.band.max_dynamic_gain_db",
            value,
            MIN_DYNAMIC_EQ_MAX_DELTA_DB,
            MAX_DYNAMIC_EQ_MAX_DELTA_DB,
        )?;
        self.bands[band_index].max_dynamic_gain_db.set_target(value);
        Ok(())
    }

    pub fn set_output_gain_db(&mut self, value: f64) -> Result<(), MasteringChainError> {
        validate_range(
            "dynamic_eq.output_gain_db",
            value,
            MIN_DYNAMIC_EQ_OUTPUT_GAIN_DB,
            MAX_DYNAMIC_EQ_OUTPUT_GAIN_DB,
        )?;
        self.output_gain_db.set_target(value);
        Ok(())
    }

    pub fn set_dry_wet(&mut self, value: f64) -> Result<(), MasteringChainError> {
        validate_range("dynamic_eq.dry_wet", value, 0.0, 1.0)?;
        self.dry_wet.set_target(value);
        Ok(())
    }

    pub fn peak_dynamic_deltas_db(&self) -> [f64; MAX_DYNAMIC_EQ_BANDS] {
        let mut out = [0.0; MAX_DYNAMIC_EQ_BANDS];
        for (idx, slot) in out.iter_mut().enumerate().take(self.band_count) {
            *slot = self.bands[idx].peak_dynamic_delta_db;
        }
        out
    }

    pub fn reset_metering(&mut self) {
        for band in &mut self.bands[..self.band_count] {
            band.peak_dynamic_delta_db = 0.0;
        }
    }

    #[inline]
    pub fn process_frame(&mut self, in_l: f64, in_r: f64, key_l: f64, key_r: f64) -> (f64, f64) {
        let xl = sanitize(in_l);
        let xr = sanitize(in_r);
        let kl = sanitize(key_l);
        let kr = sanitize(key_r);

        let output_gain_db = self.output_gain_db.next();
        let dry_wet = self.dry_wet.next().clamp(0.0, 1.0);

        if !self.enabled || self.band_count == 0 {
            return (xl, xr);
        }

        let mut wl = xl;
        let mut wr = xr;
        let sr = self.sample_rate_hz;
        for band in &mut self.bands[..self.band_count] {
            (wl, wr) = band.process_frame(wl, wr, kl, kr, sr);
        }

        let out_gain = 10.0_f64.powf(output_gain_db / 20.0);
        let dry = 1.0 - dry_wet;
        let out_l = xl * dry + (wl * out_gain) * dry_wet;
        let out_r = xr * dry + (wr * out_gain) * dry_wet;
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
        let (kl_slice, kr_slice) = if let Some((kl, kr)) = external_key {
            if kl.len() != kr.len() {
                return Err(MasteringChainError::BufferLengthMismatch {
                    left_len: kl.len(),
                    right_len: kr.len(),
                });
            }
            if kl.len() != len {
                return Err(MasteringChainError::SidechainLengthMismatch {
                    expected: len,
                    actual: kl.len(),
                });
            }
            (kl, kr)
        } else {
            (in_l, in_r)
        };

        for i in 0..len {
            let (ol, or) = self.process_frame(in_l[i], in_r[i], kl_slice[i], kr_slice[i]);
            out_l[i] = ol;
            out_r[i] = or;
        }
        Ok(())
    }

    fn check_band_index(&self, band_index: usize) -> Result<(), MasteringChainError> {
        if band_index >= self.band_count {
            return Err(MasteringChainError::InvalidDynamicBandIndex {
                band_index,
                band_count: self.band_count,
            });
        }
        Ok(())
    }
}
