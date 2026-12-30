use std::f64::consts::FRAC_1_SQRT_2;

use serde::{Deserialize, Serialize};

use crate::fx_mastering_dynamics::common::{
    Biquad, DEFAULT_SMOOTHING_TAU_MS, Lr4Pair, db_to_linear, linear_to_db, sanitize_sample_f64,
    time_constant_coeff, validate_finite_range, validate_freq_below_nyquist, validate_sample_rate,
    validate_stereo_io, validate_stereo_slices,
};
use crate::fx_mastering_dynamics::error::MasteringDynamicsError;
use crate::smoother::{ParamSmoother, flush_denormal};

pub const MULTIBAND_COUNT: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MultibandMode {
    Standard,
    Ott,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MultibandBandConfig {
    pub threshold_db: f64,
    pub ratio: f64,
    pub upward_threshold_db: f64,
    pub upward_ratio: f64,
    pub max_upward_gain_db: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub knee_db: f64,
    pub makeup_gain_db: f64,
    pub bypass: bool,
}

impl Default for MultibandBandConfig {
    fn default() -> Self {
        Self {
            threshold_db: -18.0,
            ratio: 3.0,
            upward_threshold_db: -36.0,
            upward_ratio: 3.0,
            max_upward_gain_db: 12.0,
            attack_ms: 10.0,
            release_ms: 100.0,
            knee_db: 6.0,
            makeup_gain_db: 0.0,
            bypass: false,
        }
    }
}

impl MultibandBandConfig {
    pub fn validate(&self) -> Result<(), MasteringDynamicsError> {
        validate_finite_range("threshold_db", self.threshold_db, -60.0, 0.0)?;
        validate_finite_range("ratio", self.ratio, 1.0, 20.0)?;
        validate_finite_range("upward_threshold_db", self.upward_threshold_db, -80.0, -6.0)?;
        validate_finite_range("upward_ratio", self.upward_ratio, 1.0, 10.0)?;
        validate_finite_range("max_upward_gain_db", self.max_upward_gain_db, 0.0, 24.0)?;
        validate_finite_range("attack_ms", self.attack_ms, 0.1, 200.0)?;
        validate_finite_range("release_ms", self.release_ms, 5.0, 1000.0)?;
        validate_finite_range("knee_db", self.knee_db, 0.0, 24.0)?;
        validate_finite_range("makeup_gain_db", self.makeup_gain_db, -24.0, 24.0)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MultibandCompressorConfig {
    pub low_mid_hz: f64,
    pub mid_high_hz: f64,
    pub mode: MultibandMode,
    pub ott_depth: f64,
    pub bands: [MultibandBandConfig; MULTIBAND_COUNT],
    pub output_gain_db: f64,
    pub dry_wet: f64,
    pub smoothing_tau_ms: f64,
}

impl Default for MultibandCompressorConfig {
    fn default() -> Self {
        Self {
            low_mid_hz: 200.0,
            mid_high_hz: 2500.0,
            mode: MultibandMode::Standard,
            ott_depth: 0.5,
            bands: [MultibandBandConfig::default(); MULTIBAND_COUNT],
            output_gain_db: 0.0,
            dry_wet: 1.0,
            smoothing_tau_ms: DEFAULT_SMOOTHING_TAU_MS,
        }
    }
}

impl MultibandCompressorConfig {
    pub fn ott_preset() -> Self {
        let mut cfg = Self {
            mode: MultibandMode::Ott,
            ott_depth: 0.8,
            ..Self::default()
        };
        cfg.bands[0] = MultibandBandConfig {
            threshold_db: -24.0,
            ratio: 4.0,
            upward_threshold_db: -38.0,
            upward_ratio: 4.0,
            max_upward_gain_db: 14.0,
            attack_ms: 15.0,
            release_ms: 120.0,
            knee_db: 4.0,
            makeup_gain_db: 0.0,
            bypass: false,
        };
        cfg.bands[1] = MultibandBandConfig {
            threshold_db: -22.0,
            ratio: 4.5,
            upward_threshold_db: -36.0,
            upward_ratio: 4.0,
            max_upward_gain_db: 14.0,
            attack_ms: 10.0,
            release_ms: 100.0,
            knee_db: 4.0,
            makeup_gain_db: 0.0,
            bypass: false,
        };
        cfg.bands[2] = MultibandBandConfig {
            threshold_db: -20.0,
            ratio: 5.0,
            upward_threshold_db: -34.0,
            upward_ratio: 4.5,
            max_upward_gain_db: 16.0,
            attack_ms: 6.0,
            release_ms: 80.0,
            knee_db: 4.0,
            makeup_gain_db: 0.0,
            bypass: false,
        };
        cfg
    }

    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), MasteringDynamicsError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_freq_below_nyquist("low_mid_hz", self.low_mid_hz, 40.0, sample_rate_hz)?;
        validate_freq_below_nyquist("mid_high_hz", self.mid_high_hz, 200.0, sample_rate_hz)?;
        if self.low_mid_hz * 1.2 >= self.mid_high_hz {
            return Err(MasteringDynamicsError::InvalidCrossoverOrder {
                low_mid_hz: self.low_mid_hz,
                mid_high_hz: self.mid_high_hz,
            });
        }
        validate_finite_range("ott_depth", self.ott_depth, 0.0, 1.0)?;
        validate_finite_range("output_gain_db", self.output_gain_db, -24.0, 24.0)?;
        validate_finite_range("dry_wet", self.dry_wet, 0.0, 1.0)?;
        validate_finite_range("smoothing_tau_ms", self.smoothing_tau_ms, 0.5, 50.0)?;
        for band in &self.bands {
            band.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
struct BandDynamicsState {
    env: f64,
    attack_coeff: f64,
    release_coeff: f64,
    threshold_db: ParamSmoother,
    ratio: ParamSmoother,
    upward_threshold_db: ParamSmoother,
    upward_ratio: ParamSmoother,
    max_upward_gain_db: ParamSmoother,
    knee_db: ParamSmoother,
    makeup_gain_db: ParamSmoother,
    bypass: bool,
    last_gr_db: f64,
    peak_gr_db: f64,
}

impl BandDynamicsState {
    fn new(cfg: &MultibandBandConfig, tau_ms: f64, sample_rate_hz: f64) -> Self {
        Self {
            env: 0.0,
            attack_coeff: time_constant_coeff(cfg.attack_ms, sample_rate_hz),
            release_coeff: time_constant_coeff(cfg.release_ms, sample_rate_hz),
            threshold_db: ParamSmoother::new(cfg.threshold_db, tau_ms, sample_rate_hz),
            ratio: ParamSmoother::new(cfg.ratio, tau_ms, sample_rate_hz),
            upward_threshold_db: ParamSmoother::new(
                cfg.upward_threshold_db,
                tau_ms,
                sample_rate_hz,
            ),
            upward_ratio: ParamSmoother::new(cfg.upward_ratio, tau_ms, sample_rate_hz),
            max_upward_gain_db: ParamSmoother::new(cfg.max_upward_gain_db, tau_ms, sample_rate_hz),
            knee_db: ParamSmoother::new(cfg.knee_db, tau_ms, sample_rate_hz),
            makeup_gain_db: ParamSmoother::new(cfg.makeup_gain_db, tau_ms, sample_rate_hz),
            bypass: cfg.bypass,
            last_gr_db: 0.0,
            peak_gr_db: 0.0,
        }
    }

    fn update_targets(&mut self, cfg: &MultibandBandConfig, sample_rate_hz: f64) {
        self.attack_coeff = time_constant_coeff(cfg.attack_ms, sample_rate_hz);
        self.release_coeff = time_constant_coeff(cfg.release_ms, sample_rate_hz);
        self.threshold_db.set_target(cfg.threshold_db);
        self.ratio.set_target(cfg.ratio);
        self.upward_threshold_db.set_target(cfg.upward_threshold_db);
        self.upward_ratio.set_target(cfg.upward_ratio);
        self.max_upward_gain_db.set_target(cfg.max_upward_gain_db);
        self.knee_db.set_target(cfg.knee_db);
        self.makeup_gain_db.set_target(cfg.makeup_gain_db);
        self.bypass = cfg.bypass;
    }

    fn reset(&mut self) {
        self.env = 0.0;
        self.last_gr_db = 0.0;
        self.peak_gr_db = 0.0;
    }

    #[inline]
    fn process_stereo(
        &mut self,
        left: f64,
        right: f64,
        mode: MultibandMode,
        ott_depth: f64,
    ) -> (f64, f64) {
        let thresh = self.threshold_db.next();
        let ratio = self.ratio.next().max(1.0);
        let up_thresh = self.upward_threshold_db.next();
        let up_ratio = self.upward_ratio.next().max(1.0);
        let max_up = self.max_upward_gain_db.next().max(0.0);
        let knee = self.knee_db.next().max(0.0);
        let makeup = self.makeup_gain_db.next();

        if self.bypass {
            self.last_gr_db = 0.0;
            return (left, right);
        }

        let det = left.abs().max(right.abs());
        let coeff = if det > self.env {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.env = flush_denormal(det + coeff * (self.env - det));
        let env_db = linear_to_db(self.env);

        let over = env_db - thresh;
        let down_gr_db = soft_knee_downward_db(over, ratio, knee);

        let up_gain_db = match mode {
            MultibandMode::Standard => 0.0,
            MultibandMode::Ott => {
                if env_db > -78.0 {
                    let under = up_thresh - env_db;
                    let raw_up = soft_knee_upward_db(under, up_ratio, knee);
                    raw_up.min(max_up)
                } else {
                    0.0
                }
            }
        };

        let depth_scale = match mode {
            MultibandMode::Standard => 1.0,
            MultibandMode::Ott => ott_depth,
        };
        let dynamic_db = (down_gr_db + up_gain_db) * depth_scale;
        self.last_gr_db = dynamic_db;
        if -dynamic_db > self.peak_gr_db {
            self.peak_gr_db = -dynamic_db;
        }

        let total_gain = db_to_linear(dynamic_db + makeup);
        (
            flush_denormal(left * total_gain),
            flush_denormal(right * total_gain),
        )
    }
}

#[inline]
fn soft_knee_downward_db(over: f64, ratio: f64, knee: f64) -> f64 {
    let slope = 1.0 - 1.0 / ratio;
    if knee <= 1e-6 {
        if over > 0.0 { -over * slope } else { 0.0 }
    } else {
        let half_knee = knee * 0.5;
        if over <= -half_knee {
            0.0
        } else if over >= half_knee {
            -over * slope
        } else {
            let t = over + half_knee;
            -slope * (t * t) / (2.0 * knee)
        }
    }
}

#[inline]
fn soft_knee_upward_db(under: f64, upward_ratio: f64, knee: f64) -> f64 {
    let slope = 1.0 - 1.0 / upward_ratio;
    if knee <= 1e-6 {
        if under > 0.0 { under * slope } else { 0.0 }
    } else {
        let half_knee = knee * 0.5;
        if under <= -half_knee {
            0.0
        } else if under >= half_knee {
            under * slope
        } else {
            let t = under + half_knee;
            slope * (t * t) / (2.0 * knee)
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct ThreeBandLr4Channel {
    low_mid: Lr4Pair,
    mid_high: Lr4Pair,
    low_phase_align: Biquad,
}

impl ThreeBandLr4Channel {
    fn new(sample_rate_hz: f64, low_mid_hz: f64, mid_high_hz: f64) -> Self {
        Self {
            low_mid: Lr4Pair::new(sample_rate_hz, low_mid_hz),
            mid_high: Lr4Pair::new(sample_rate_hz, mid_high_hz),
            low_phase_align: Biquad::all_pass_butterworth(sample_rate_hz, mid_high_hz),
        }
    }

    fn set_crossovers(&mut self, sample_rate_hz: f64, low_mid_hz: f64, mid_high_hz: f64) {
        self.low_mid.set_frequency(sample_rate_hz, low_mid_hz);
        self.mid_high.set_frequency(sample_rate_hz, mid_high_hz);
        self.low_phase_align
            .set_all_pass_2nd(sample_rate_hz, mid_high_hz, FRAC_1_SQRT_2);
    }

    fn reset(&mut self) {
        self.low_mid.reset();
        self.mid_high.reset();
        self.low_phase_align.reset();
    }

    #[inline]
    fn split(&mut self, x: f64) -> [f64; MULTIBAND_COUNT] {
        let (low_raw, mid_high) = self.low_mid.split(x);
        let low = self.low_phase_align.process(low_raw);
        let (mid, high) = self.mid_high.split(mid_high);
        [low, mid, high]
    }
}

#[derive(Debug, Clone)]
pub struct MultibandCompressor {
    sample_rate_hz: f64,
    config: MultibandCompressorConfig,
    xover_l: ThreeBandLr4Channel,
    xover_r: ThreeBandLr4Channel,
    bands: [BandDynamicsState; MULTIBAND_COUNT],
    ott_depth: ParamSmoother,
    output_gain_db: ParamSmoother,
    dry_wet: ParamSmoother,
}

impl MultibandCompressor {
    pub fn new(
        config: MultibandCompressorConfig,
        sample_rate_hz: f64,
    ) -> Result<Self, MasteringDynamicsError> {
        config.validate(sample_rate_hz)?;
        let tau = config.smoothing_tau_ms;
        let bands = [
            BandDynamicsState::new(&config.bands[0], tau, sample_rate_hz),
            BandDynamicsState::new(&config.bands[1], tau, sample_rate_hz),
            BandDynamicsState::new(&config.bands[2], tau, sample_rate_hz),
        ];
        Ok(Self {
            sample_rate_hz,
            xover_l: ThreeBandLr4Channel::new(
                sample_rate_hz,
                config.low_mid_hz,
                config.mid_high_hz,
            ),
            xover_r: ThreeBandLr4Channel::new(
                sample_rate_hz,
                config.low_mid_hz,
                config.mid_high_hz,
            ),
            bands,
            ott_depth: ParamSmoother::new(config.ott_depth, tau, sample_rate_hz),
            output_gain_db: ParamSmoother::new(config.output_gain_db, tau, sample_rate_hz),
            dry_wet: ParamSmoother::new(config.dry_wet, tau, sample_rate_hz),
            config,
        })
    }

    pub fn config(&self) -> &MultibandCompressorConfig {
        &self.config
    }

    pub fn set_mode(&mut self, mode: MultibandMode) {
        self.config.mode = mode;
    }

    pub fn set_ott_depth(&mut self, depth: f64) -> Result<(), MasteringDynamicsError> {
        validate_finite_range("ott_depth", depth, 0.0, 1.0)?;
        self.config.ott_depth = depth;
        self.ott_depth.set_target(depth);
        Ok(())
    }

    pub fn set_output_gain_db(&mut self, gain_db: f64) -> Result<(), MasteringDynamicsError> {
        validate_finite_range("output_gain_db", gain_db, -24.0, 24.0)?;
        self.config.output_gain_db = gain_db;
        self.output_gain_db.set_target(gain_db);
        Ok(())
    }

    pub fn set_dry_wet(&mut self, dry_wet: f64) -> Result<(), MasteringDynamicsError> {
        validate_finite_range("dry_wet", dry_wet, 0.0, 1.0)?;
        self.config.dry_wet = dry_wet;
        self.dry_wet.set_target(dry_wet);
        Ok(())
    }

    pub fn set_crossovers(
        &mut self,
        low_mid_hz: f64,
        mid_high_hz: f64,
    ) -> Result<(), MasteringDynamicsError> {
        validate_freq_below_nyquist("low_mid_hz", low_mid_hz, 40.0, self.sample_rate_hz)?;
        validate_freq_below_nyquist("mid_high_hz", mid_high_hz, 200.0, self.sample_rate_hz)?;
        if low_mid_hz * 1.2 >= mid_high_hz {
            return Err(MasteringDynamicsError::InvalidCrossoverOrder {
                low_mid_hz,
                mid_high_hz,
            });
        }
        self.config.low_mid_hz = low_mid_hz;
        self.config.mid_high_hz = mid_high_hz;
        self.xover_l
            .set_crossovers(self.sample_rate_hz, low_mid_hz, mid_high_hz);
        self.xover_r
            .set_crossovers(self.sample_rate_hz, low_mid_hz, mid_high_hz);
        Ok(())
    }

    pub fn set_band_config(
        &mut self,
        band_index: usize,
        band_config: MultibandBandConfig,
    ) -> Result<(), MasteringDynamicsError> {
        if band_index >= MULTIBAND_COUNT {
            return Err(MasteringDynamicsError::InvalidBandIndex {
                index: band_index,
                max_bands: MULTIBAND_COUNT,
            });
        }
        band_config.validate()?;
        self.config.bands[band_index] = band_config;
        self.bands[band_index].update_targets(&band_config, self.sample_rate_hz);
        Ok(())
    }

    pub fn band_gain_reduction_db(&self) -> [f64; MULTIBAND_COUNT] {
        [
            self.bands[0].last_gr_db,
            self.bands[1].last_gr_db,
            self.bands[2].last_gr_db,
        ]
    }

    pub fn peak_band_gain_reduction_db(&self) -> [f64; MULTIBAND_COUNT] {
        [
            self.bands[0].peak_gr_db,
            self.bands[1].peak_gr_db,
            self.bands[2].peak_gr_db,
        ]
    }

    pub fn reset_peak_meters(&mut self) {
        for band in &mut self.bands {
            band.peak_gr_db = 0.0;
        }
    }

    pub fn reset(&mut self) {
        self.xover_l.reset();
        self.xover_r.reset();
        for band in &mut self.bands {
            band.reset();
        }
    }

    #[inline]
    pub fn process_frame_f64(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        let dry_l = sanitize_sample_f64(in_l);
        let dry_r = sanitize_sample_f64(in_r);

        let depth = self.ott_depth.next();
        let out_gain = db_to_linear(self.output_gain_db.next());
        let mix = self.dry_wet.next();

        let split_l = self.xover_l.split(dry_l);
        let split_r = self.xover_r.split(dry_r);

        let mut wet_l = 0.0;
        let mut wet_r = 0.0;
        let mode = self.config.mode;
        for ((band, &sl), &sr) in self
            .bands
            .iter_mut()
            .zip(split_l.iter())
            .zip(split_r.iter())
        {
            let (bl, br) = band.process_stereo(sl, sr, mode, depth);
            wet_l += bl;
            wet_r += br;
        }

        let out_l = flush_denormal((dry_l * (1.0 - mix) + wet_l * mix) * out_gain);
        let out_r = flush_denormal((dry_r * (1.0 - mix) + wet_r * mix) * out_gain);
        (out_l, out_r)
    }

    #[inline]
    pub fn process_frame(&mut self, in_l: f32, in_r: f32) -> (f32, f32) {
        let (out_l, out_r) = self.process_frame_f64(f64::from(in_l), f64::from(in_r));
        (out_l as f32, out_r as f32)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), MasteringDynamicsError> {
        validate_stereo_slices(left, right)?;
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (ol, or) = self.process_frame(*l, *r);
            *l = ol;
            *r = or;
        }
        Ok(())
    }

    pub fn process_offline(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<(), MasteringDynamicsError> {
        validate_stereo_io(in_l, in_r, out_l, out_r)?;
        for (((&il, &ir), ol), or) in in_l
            .iter()
            .zip(in_r.iter())
            .zip(out_l.iter_mut())
            .zip(out_r.iter_mut())
        {
            let (yl, yr) = self.process_frame(il, ir);
            *ol = yl;
            *or = yr;
        }
        Ok(())
    }
}
