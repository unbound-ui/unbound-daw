use std::f64::consts::TAU;

use serde::{Deserialize, Serialize};

use crate::amp_sim::{
    AmpSimError, time_constant_coeff, validate_finite_range, validate_internal_sample_rate,
};
use crate::smoother::flush_denormal;

pub const SAG_MIN_ATTACK_MS: f64 = 3.0;
pub const SAG_MAX_ATTACK_MS: f64 = 8.0;
pub const SAG_MIN_RELEASE_MS: f64 = 60.0;
pub const SAG_MAX_RELEASE_MS: f64 = 180.0;
pub const SAG_MIN_RAIL_VOLTAGE: f64 = 0.45;
pub const SAG_MAX_RAIL_VOLTAGE: f64 = 1.0;

#[derive(Debug, Clone, Copy, Default)]
struct OnePoleLowPass {
    state: f64,
    coeff: f64,
}

impl OnePoleLowPass {
    fn new(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let mut filter = Self::default();
        filter.set_cutoff(cutoff_hz, sample_rate_hz);
        filter
    }

    fn set_cutoff(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        let clamped_hz = cutoff_hz.clamp(20.0, sample_rate_hz * 0.45);
        self.coeff = (-TAU * clamped_hz / sample_rate_hz.max(1.0)).exp();
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        self.state = flush_denormal((1.0 - self.coeff) * input + self.coeff * self.state);
        self.state
    }

    fn reset(&mut self) {
        self.state = 0.0;
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct OnePoleHighPass {
    x_prev: f64,
    y_prev: f64,
    coeff: f64,
}

impl OnePoleHighPass {
    fn new(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let mut filter = Self::default();
        filter.set_cutoff(cutoff_hz, sample_rate_hz);
        filter
    }

    fn set_cutoff(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        let clamped_hz = cutoff_hz.clamp(5.0, sample_rate_hz * 0.45);
        self.coeff = (-TAU * clamped_hz / sample_rate_hz.max(1.0)).exp();
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        let out = flush_denormal(
            0.5 * (1.0 + self.coeff) * (input - self.x_prev) + self.coeff * self.y_prev,
        );
        self.x_prev = input;
        self.y_prev = out;
        out
    }

    fn reset(&mut self) {
        self.x_prev = 0.0;
        self.y_prev = 0.0;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TriodeStageConfig {
    pub drive: f64,
    pub bias_offset: f64,
    pub grid_softness: f64,
    pub cold_clipper: bool,
    pub interstage_lpf_hz: f64,
    pub coupling_hpf_hz: f64,
    pub output_scale: f64,
}

impl TriodeStageConfig {
    pub fn validate(&self) -> Result<(), AmpSimError> {
        validate_finite_range("triode.drive", self.drive, 0.1, 32.0)?;
        validate_finite_range("triode.bias_offset", self.bias_offset, -0.8, 0.8)?;
        validate_finite_range("triode.grid_softness", self.grid_softness, 0.2, 4.0)?;
        validate_finite_range(
            "triode.interstage_lpf_hz",
            self.interstage_lpf_hz,
            1_000.0,
            24_000.0,
        )?;
        validate_finite_range("triode.coupling_hpf_hz", self.coupling_hpf_hz, 5.0, 400.0)?;
        validate_finite_range("triode.output_scale", self.output_scale, 0.1, 4.0)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TriodeStage12Ax7 {
    config: TriodeStageConfig,
    dc_bias_ref: f64,
    interstage_lpf: OnePoleLowPass,
    coupling_hpf: OnePoleHighPass,
}

impl TriodeStage12Ax7 {
    pub fn new(config: TriodeStageConfig, sample_rate_hz: f64) -> Result<Self, AmpSimError> {
        validate_internal_sample_rate(sample_rate_hz)?;
        config.validate()?;
        let dc_bias_ref = Self::evaluate_transfer(0.0, &config);
        Ok(Self {
            interstage_lpf: OnePoleLowPass::new(config.interstage_lpf_hz, sample_rate_hz),
            coupling_hpf: OnePoleHighPass::new(config.coupling_hpf_hz, sample_rate_hz),
            dc_bias_ref,
            config,
        })
    }

    pub fn update_config(
        &mut self,
        config: TriodeStageConfig,
        sample_rate_hz: f64,
    ) -> Result<(), AmpSimError> {
        validate_internal_sample_rate(sample_rate_hz)?;
        config.validate()?;
        self.config = config;
        self.dc_bias_ref = Self::evaluate_transfer(0.0, &config);
        self.interstage_lpf
            .set_cutoff(config.interstage_lpf_hz, sample_rate_hz);
        self.coupling_hpf
            .set_cutoff(config.coupling_hpf_hz, sample_rate_hz);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.interstage_lpf.reset();
        self.coupling_hpf.reset();
    }

    #[inline]
    fn evaluate_transfer(x: f64, cfg: &TriodeStageConfig) -> f64 {
        let cold_shift = if cfg.cold_clipper { -0.24 } else { 0.0 };
        let v_grid = x * cfg.drive + cfg.bias_offset + cold_shift;
        let softness = cfg.grid_softness;
        let smooth_sign = (v_grid * 1.6).tanh();
        let pos_weight = 0.5 + 0.5 * smooth_sign;
        let smooth_mag = (v_grid * v_grid + 0.16).sqrt();
        let k = 1.0 + 0.35 * softness;
        let pos_branch = v_grid / (1.0 + smooth_mag * k * 0.24);
        let asym = if cfg.cold_clipper { 1.32 } else { 1.08 };
        let neg_branch = v_grid * asym;
        let grid_compressed = neg_branch + (pos_branch - neg_branch) * pos_weight;
        let plate_pos = (grid_compressed * 0.82).tanh();
        let plate_neg = (grid_compressed * 0.62).tanh();
        let blend = 0.5 + 0.5 * (grid_compressed * 1.3).tanh();
        plate_neg + (plate_pos - plate_neg) * blend
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64, gain_scale: f64) -> f64 {
        let shaped = Self::evaluate_transfer(input * gain_scale, &self.config) - self.dc_bias_ref;
        let damped = self
            .interstage_lpf
            .process(shaped * self.config.output_scale);
        self.coupling_hpf.process(damped)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PowerSupplySagConfig {
    pub sag_amount: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
}

impl PowerSupplySagConfig {
    pub fn validate(&self) -> Result<(), AmpSimError> {
        validate_finite_range("sag.sag_amount", self.sag_amount, 0.0, 1.0)?;
        validate_finite_range(
            "sag.attack_ms",
            self.attack_ms,
            SAG_MIN_ATTACK_MS,
            SAG_MAX_ATTACK_MS,
        )?;
        validate_finite_range(
            "sag.release_ms",
            self.release_ms,
            SAG_MIN_RELEASE_MS,
            SAG_MAX_RELEASE_MS,
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PowerSupplySag {
    config: PowerSupplySagConfig,
    attack_coeff: f64,
    release_coeff: f64,
    envelope: f64,
    rail_voltage: f64,
}

impl PowerSupplySag {
    pub fn new(config: PowerSupplySagConfig, sample_rate_hz: f64) -> Result<Self, AmpSimError> {
        validate_internal_sample_rate(sample_rate_hz)?;
        config.validate()?;
        Ok(Self {
            attack_coeff: time_constant_coeff(config.attack_ms, sample_rate_hz),
            release_coeff: time_constant_coeff(config.release_ms, sample_rate_hz),
            envelope: 0.0,
            rail_voltage: SAG_MAX_RAIL_VOLTAGE,
            config,
        })
    }

    pub fn update_config(
        &mut self,
        config: PowerSupplySagConfig,
        sample_rate_hz: f64,
    ) -> Result<(), AmpSimError> {
        validate_internal_sample_rate(sample_rate_hz)?;
        config.validate()?;
        self.config = config;
        self.attack_coeff = time_constant_coeff(config.attack_ms, sample_rate_hz);
        self.release_coeff = time_constant_coeff(config.release_ms, sample_rate_hz);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.envelope = 0.0;
        self.rail_voltage = SAG_MAX_RAIL_VOLTAGE;
    }

    pub const fn rail_voltage(&self) -> f64 {
        self.rail_voltage
    }

    pub const fn envelope(&self) -> f64 {
        self.envelope
    }

    #[inline]
    pub fn step(&mut self, power_demand: f64) -> f64 {
        let demand = power_demand.abs().min(4.0);
        let coeff = if demand > self.envelope {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.envelope = flush_denormal(coeff * self.envelope + (1.0 - coeff) * demand);
        let sag_depth = self.config.sag_amount * 0.55;
        self.rail_voltage =
            (1.0 - sag_depth * self.envelope).clamp(SAG_MIN_RAIL_VOLTAGE, SAG_MAX_RAIL_VOLTAGE);
        self.rail_voltage
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PowerTubeKind {
    Tube6L6,
    TubeEl34,
}

#[derive(Debug, Clone, Copy)]
pub struct PowerAmpStage {
    tube_kind: PowerTubeKind,
    drive: f64,
    sag: PowerSupplySag,
    output_lpf: OnePoleLowPass,
    coupling_hpf: OnePoleHighPass,
}

impl PowerAmpStage {
    pub fn new(
        tube_kind: PowerTubeKind,
        drive: f64,
        sag_config: PowerSupplySagConfig,
        sample_rate_hz: f64,
    ) -> Result<Self, AmpSimError> {
        validate_internal_sample_rate(sample_rate_hz)?;
        validate_finite_range("power_amp.drive", drive, 0.1, 12.0)?;
        let lpf_hz = match tube_kind {
            PowerTubeKind::Tube6L6 => 11_500.0,
            PowerTubeKind::TubeEl34 => 9_800.0,
        };
        Ok(Self {
            tube_kind,
            drive,
            sag: PowerSupplySag::new(sag_config, sample_rate_hz)?,
            output_lpf: OnePoleLowPass::new(lpf_hz, sample_rate_hz),
            coupling_hpf: OnePoleHighPass::new(16.0, sample_rate_hz),
        })
    }

    pub fn update(
        &mut self,
        tube_kind: PowerTubeKind,
        drive: f64,
        sag_config: PowerSupplySagConfig,
        sample_rate_hz: f64,
    ) -> Result<(), AmpSimError> {
        validate_internal_sample_rate(sample_rate_hz)?;
        validate_finite_range("power_amp.drive", drive, 0.1, 12.0)?;
        self.tube_kind = tube_kind;
        self.drive = drive;
        self.sag.update_config(sag_config, sample_rate_hz)?;
        let lpf_hz = match tube_kind {
            PowerTubeKind::Tube6L6 => 11_500.0,
            PowerTubeKind::TubeEl34 => 9_800.0,
        };
        self.output_lpf.set_cutoff(lpf_hz, sample_rate_hz);
        self.coupling_hpf.set_cutoff(16.0, sample_rate_hz);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.sag.reset();
        self.output_lpf.reset();
        self.coupling_hpf.reset();
    }

    pub const fn rail_voltage(&self) -> f64 {
        self.sag.rail_voltage()
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64, master_drive_scale: f64) -> f64 {
        let driven = input * self.drive * master_drive_scale;
        let rail = self.sag.step(driven * driven);
        let normalized = driven / rail;
        let saturated = match self.tube_kind {
            PowerTubeKind::Tube6L6 => {
                let soft = (normalized * 0.88).tanh();
                let harmonic = (normalized * 0.42).tanh();
                rail * (0.78 * soft + 0.22 * harmonic)
            }
            PowerTubeKind::TubeEl34 => {
                let smooth_mag = (normalized * normalized + 0.04).sqrt();
                let crossover_soft = normalized / (1.0 + 0.22 * smooth_mag);
                let push = (crossover_soft * 1.05 + 0.04 * crossover_soft * crossover_soft).tanh();
                rail * push
            }
        };
        let filtered = self.output_lpf.process(saturated);
        self.coupling_hpf.process(filtered)
    }
}
