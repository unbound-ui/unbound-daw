use std::f64::consts::FRAC_1_SQRT_2;

use serde::{Deserialize, Serialize};

use crate::fx_mastering_dynamics::common::{
    Biquad, DEFAULT_SMOOTHING_TAU_MS, db_to_linear, sanitize_sample_f64, validate_finite_range,
    validate_freq_below_nyquist, validate_sample_rate, validate_stereo_io, validate_stereo_slices,
};
use crate::fx_mastering_dynamics::error::MasteringDynamicsError;
use crate::smoother::{ParamSmoother, flush_denormal};

pub const MAX_MS_EQ_BANDS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MsEqBandKind {
    Bell,
    LowShelf,
    HighShelf,
    HighPass,
    LowPass,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MsEqBandConfig {
    pub kind: MsEqBandKind,
    pub freq_hz: f64,
    pub q: f64,
    pub gain_db: f64,
    pub enabled: bool,
}

impl Default for MsEqBandConfig {
    fn default() -> Self {
        Self {
            kind: MsEqBandKind::Bell,
            freq_hz: 1000.0,
            q: FRAC_1_SQRT_2,
            gain_db: 0.0,
            enabled: false,
        }
    }
}

impl MsEqBandConfig {
    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), MasteringDynamicsError> {
        validate_freq_below_nyquist("band.freq_hz", self.freq_hz, 20.0, sample_rate_hz)?;
        validate_finite_range("band.q", self.q, 0.1, 18.0)?;
        validate_finite_range("band.gain_db", self.gain_db, -24.0, 24.0)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MidSideEqConfig {
    pub mid_bands: [MsEqBandConfig; MAX_MS_EQ_BANDS],
    pub side_bands: [MsEqBandConfig; MAX_MS_EQ_BANDS],
    pub side_hpf_enabled: bool,
    pub side_hpf_hz: f64,
    pub mid_gain_db: f64,
    pub side_gain_db: f64,
    pub output_gain_db: f64,
    pub dry_wet: f64,
    pub smoothing_tau_ms: f64,
}

impl Default for MidSideEqConfig {
    fn default() -> Self {
        Self {
            mid_bands: [MsEqBandConfig::default(); MAX_MS_EQ_BANDS],
            side_bands: [MsEqBandConfig::default(); MAX_MS_EQ_BANDS],
            side_hpf_enabled: false,
            side_hpf_hz: 120.0,
            mid_gain_db: 0.0,
            side_gain_db: 0.0,
            output_gain_db: 0.0,
            dry_wet: 1.0,
            smoothing_tau_ms: DEFAULT_SMOOTHING_TAU_MS,
        }
    }
}

impl MidSideEqConfig {
    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), MasteringDynamicsError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_freq_below_nyquist("side_hpf_hz", self.side_hpf_hz, 20.0, sample_rate_hz)?;
        validate_finite_range("side_hpf_hz", self.side_hpf_hz, 20.0, 500.0)?;
        validate_finite_range("mid_gain_db", self.mid_gain_db, -24.0, 24.0)?;
        validate_finite_range("side_gain_db", self.side_gain_db, -24.0, 24.0)?;
        validate_finite_range("output_gain_db", self.output_gain_db, -24.0, 24.0)?;
        validate_finite_range("dry_wet", self.dry_wet, 0.0, 1.0)?;
        validate_finite_range("smoothing_tau_ms", self.smoothing_tau_ms, 0.5, 50.0)?;
        for band in &self.mid_bands {
            band.validate(sample_rate_hz)?;
        }
        for band in &self.side_bands {
            band.validate(sample_rate_hz)?;
        }
        Ok(())
    }
}

fn configure_band_biquad(bq: &mut Biquad, band: &MsEqBandConfig, sample_rate_hz: f64) {
    if !band.enabled {
        bq.set_bypass();
        return;
    }
    match band.kind {
        MsEqBandKind::Bell => bq.set_bell(sample_rate_hz, band.freq_hz, band.q, band.gain_db),
        MsEqBandKind::LowShelf => {
            bq.set_low_shelf(sample_rate_hz, band.freq_hz, band.q, band.gain_db)
        }
        MsEqBandKind::HighShelf => {
            bq.set_high_shelf(sample_rate_hz, band.freq_hz, band.q, band.gain_db)
        }
        MsEqBandKind::HighPass => bq.set_high_pass(sample_rate_hz, band.freq_hz, band.q),
        MsEqBandKind::LowPass => bq.set_low_pass(sample_rate_hz, band.freq_hz, band.q),
    }
}

#[derive(Debug, Clone)]
pub struct MidSideEq {
    sample_rate_hz: f64,
    config: MidSideEqConfig,
    mid_filters: [Biquad; MAX_MS_EQ_BANDS],
    side_filters: [Biquad; MAX_MS_EQ_BANDS],
    side_hpf_stage1: Biquad,
    side_hpf_stage2: Biquad,
    mid_gain_db: ParamSmoother,
    side_gain_db: ParamSmoother,
    output_gain_db: ParamSmoother,
    dry_wet: ParamSmoother,
}

impl MidSideEq {
    pub fn new(
        config: MidSideEqConfig,
        sample_rate_hz: f64,
    ) -> Result<Self, MasteringDynamicsError> {
        config.validate(sample_rate_hz)?;
        let tau = config.smoothing_tau_ms;
        let mut mid_filters = [Biquad::bypass(); MAX_MS_EQ_BANDS];
        let mut side_filters = [Biquad::bypass(); MAX_MS_EQ_BANDS];
        for (flt, cfg) in mid_filters.iter_mut().zip(config.mid_bands.iter()) {
            configure_band_biquad(flt, cfg, sample_rate_hz);
        }
        for (flt, cfg) in side_filters.iter_mut().zip(config.side_bands.iter()) {
            configure_band_biquad(flt, cfg, sample_rate_hz);
        }
        let mut side_hpf_stage1 = Biquad::bypass();
        let mut side_hpf_stage2 = Biquad::bypass();
        if config.side_hpf_enabled {
            side_hpf_stage1.set_high_pass(sample_rate_hz, config.side_hpf_hz, FRAC_1_SQRT_2);
            side_hpf_stage2.set_high_pass(sample_rate_hz, config.side_hpf_hz, FRAC_1_SQRT_2);
        }
        Ok(Self {
            sample_rate_hz,
            mid_filters,
            side_filters,
            side_hpf_stage1,
            side_hpf_stage2,
            mid_gain_db: ParamSmoother::new(config.mid_gain_db, tau, sample_rate_hz),
            side_gain_db: ParamSmoother::new(config.side_gain_db, tau, sample_rate_hz),
            output_gain_db: ParamSmoother::new(config.output_gain_db, tau, sample_rate_hz),
            dry_wet: ParamSmoother::new(config.dry_wet, tau, sample_rate_hz),
            config,
        })
    }

    pub fn config(&self) -> &MidSideEqConfig {
        &self.config
    }

    pub fn set_mid_band(
        &mut self,
        index: usize,
        band: MsEqBandConfig,
    ) -> Result<(), MasteringDynamicsError> {
        if index >= MAX_MS_EQ_BANDS {
            return Err(MasteringDynamicsError::InvalidBandIndex {
                index,
                max_bands: MAX_MS_EQ_BANDS,
            });
        }
        band.validate(self.sample_rate_hz)?;
        self.config.mid_bands[index] = band;
        configure_band_biquad(&mut self.mid_filters[index], &band, self.sample_rate_hz);
        Ok(())
    }

    pub fn set_side_band(
        &mut self,
        index: usize,
        band: MsEqBandConfig,
    ) -> Result<(), MasteringDynamicsError> {
        if index >= MAX_MS_EQ_BANDS {
            return Err(MasteringDynamicsError::InvalidBandIndex {
                index,
                max_bands: MAX_MS_EQ_BANDS,
            });
        }
        band.validate(self.sample_rate_hz)?;
        self.config.side_bands[index] = band;
        configure_band_biquad(&mut self.side_filters[index], &band, self.sample_rate_hz);
        Ok(())
    }

    pub fn set_side_hpf(
        &mut self,
        enabled: bool,
        freq_hz: f64,
    ) -> Result<(), MasteringDynamicsError> {
        validate_freq_below_nyquist("side_hpf_hz", freq_hz, 20.0, self.sample_rate_hz)?;
        validate_finite_range("side_hpf_hz", freq_hz, 20.0, 500.0)?;
        self.config.side_hpf_enabled = enabled;
        self.config.side_hpf_hz = freq_hz;
        if enabled {
            self.side_hpf_stage1
                .set_high_pass(self.sample_rate_hz, freq_hz, FRAC_1_SQRT_2);
            self.side_hpf_stage2
                .set_high_pass(self.sample_rate_hz, freq_hz, FRAC_1_SQRT_2);
        } else {
            self.side_hpf_stage1.set_bypass();
            self.side_hpf_stage2.set_bypass();
        }
        Ok(())
    }

    pub fn set_mid_gain_db(&mut self, gain_db: f64) -> Result<(), MasteringDynamicsError> {
        validate_finite_range("mid_gain_db", gain_db, -24.0, 24.0)?;
        self.config.mid_gain_db = gain_db;
        self.mid_gain_db.set_target(gain_db);
        Ok(())
    }

    pub fn set_side_gain_db(&mut self, gain_db: f64) -> Result<(), MasteringDynamicsError> {
        validate_finite_range("side_gain_db", gain_db, -24.0, 24.0)?;
        self.config.side_gain_db = gain_db;
        self.side_gain_db.set_target(gain_db);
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

    pub fn reset(&mut self) {
        for f in &mut self.mid_filters {
            f.reset();
        }
        for f in &mut self.side_filters {
            f.reset();
        }
        self.side_hpf_stage1.reset();
        self.side_hpf_stage2.reset();
    }

    #[inline]
    pub fn process_frame_f64(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        let dry_l = sanitize_sample_f64(in_l);
        let dry_r = sanitize_sample_f64(in_r);

        let mid_gain = db_to_linear(self.mid_gain_db.next());
        let side_gain = db_to_linear(self.side_gain_db.next());
        let out_gain = db_to_linear(self.output_gain_db.next());
        let mix = self.dry_wet.next();

        let mut mid = 0.5 * (dry_l + dry_r);
        let mut side = 0.5 * (dry_l - dry_r);

        for (cfg, flt) in self
            .config
            .mid_bands
            .iter()
            .zip(self.mid_filters.iter_mut())
        {
            if cfg.enabled {
                mid = flt.process(mid);
            }
        }
        mid *= mid_gain;

        if self.config.side_hpf_enabled {
            side = self
                .side_hpf_stage2
                .process(self.side_hpf_stage1.process(side));
        }
        for (cfg, flt) in self
            .config
            .side_bands
            .iter()
            .zip(self.side_filters.iter_mut())
        {
            if cfg.enabled {
                side = flt.process(side);
            }
        }
        side *= side_gain;

        let wet_l = mid + side;
        let wet_r = mid - side;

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
