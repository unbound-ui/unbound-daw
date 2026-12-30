use std::f64::consts::FRAC_1_SQRT_2;

use serde::{Deserialize, Serialize};

use crate::amp_sim::oversampler::{HiirOversampler, OversamplingRate};
use crate::amp_sim::tone_stack::{
    BiquadF64, LinkwitzRiley4Crossover, PresenceDepthEq, ToneStack, ToneStackParams,
    ToneStackTopology,
};
use crate::amp_sim::tube_stages::{
    PowerAmpStage, PowerSupplySagConfig, PowerTubeKind, SAG_MAX_ATTACK_MS, SAG_MAX_RELEASE_MS,
    SAG_MIN_ATTACK_MS, SAG_MIN_RELEASE_MS, TriodeStage12Ax7, TriodeStageConfig,
};
use crate::amp_sim::{
    AmpSimError, DEFAULT_SMOOTHING_TAU_MS, db_to_linear, linear_to_db, sanitize_f64,
    sanitize_sample, time_constant_coeff, validate_finite_range, validate_mono_io,
    validate_sample_rate, validate_stereo_io, validate_stereo_slices,
};
use crate::smoother::{ParamSmoother, flush_denormal};

pub const MIN_MASTER_VOLUME_DB: f64 = -36.0;
pub const MAX_MASTER_VOLUME_DB: f64 = 12.0;
pub const MIN_TIGHT_HPF_HZ: f64 = 60.0;
pub const MAX_TIGHT_HPF_HZ: f64 = 180.0;
pub const MIN_NOISE_GATE_THRESHOLD_DB: f64 = -90.0;
pub const MAX_NOISE_GATE_THRESHOLD_DB: f64 = -20.0;
pub const MIN_BASS_CROSSOVER_HZ: f64 = 80.0;
pub const MAX_BASS_CROSSOVER_HZ: f64 = 180.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AmpTopology {
    AmericanClean,
    BritishCrunch,
    ModernLead,
    ClassicBassDi,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AmpHeadConfig {
    pub topology: AmpTopology,
    pub oversampling: OversamplingRate,
    pub gain: f64,
    pub bass: f64,
    pub mid: f64,
    pub treble: f64,
    pub presence: f64,
    pub depth: f64,
    pub sag: f64,
    pub sag_attack_ms: f64,
    pub sag_release_ms: f64,
    pub master_volume_db: f64,
    pub bright_cap: bool,
    pub tight_hpf_hz: f64,
    pub noise_gate_threshold_db: f64,
    pub noise_gate_enabled: bool,
    pub bass_crossover_hz: f64,
}

impl AmpHeadConfig {
    pub const fn american_clean() -> Self {
        Self {
            topology: AmpTopology::AmericanClean,
            oversampling: OversamplingRate::X4,
            gain: 0.35,
            bass: 0.55,
            mid: 0.45,
            treble: 0.60,
            presence: 0.55,
            depth: 0.50,
            sag: 0.25,
            sag_attack_ms: 5.5,
            sag_release_ms: 110.0,
            master_volume_db: 0.0,
            bright_cap: true,
            tight_hpf_hz: 80.0,
            noise_gate_threshold_db: -70.0,
            noise_gate_enabled: false,
            bass_crossover_hz: 150.0,
        }
    }

    pub const fn british_crunch() -> Self {
        Self {
            topology: AmpTopology::BritishCrunch,
            oversampling: OversamplingRate::X4,
            gain: 0.65,
            bass: 0.50,
            mid: 0.65,
            treble: 0.62,
            presence: 0.65,
            depth: 0.50,
            sag: 0.45,
            sag_attack_ms: 5.0,
            sag_release_ms: 120.0,
            master_volume_db: 0.0,
            bright_cap: false,
            tight_hpf_hz: 90.0,
            noise_gate_threshold_db: -65.0,
            noise_gate_enabled: false,
            bass_crossover_hz: 150.0,
        }
    }

    pub const fn modern_lead() -> Self {
        Self {
            topology: AmpTopology::ModernLead,
            oversampling: OversamplingRate::X8,
            gain: 0.85,
            bass: 0.55,
            mid: 0.52,
            treble: 0.64,
            presence: 0.62,
            depth: 0.58,
            sag: 0.35,
            sag_attack_ms: 4.5,
            sag_release_ms: 100.0,
            master_volume_db: 0.0,
            bright_cap: false,
            tight_hpf_hz: 110.0,
            noise_gate_threshold_db: -58.0,
            noise_gate_enabled: true,
            bass_crossover_hz: 150.0,
        }
    }

    pub const fn classic_bass_di() -> Self {
        Self {
            topology: AmpTopology::ClassicBassDi,
            oversampling: OversamplingRate::X4,
            gain: 0.45,
            bass: 0.62,
            mid: 0.50,
            treble: 0.52,
            presence: 0.48,
            depth: 0.60,
            sag: 0.30,
            sag_attack_ms: 6.0,
            sag_release_ms: 140.0,
            master_volume_db: 0.0,
            bright_cap: false,
            tight_hpf_hz: 60.0,
            noise_gate_threshold_db: -75.0,
            noise_gate_enabled: false,
            bass_crossover_hz: 160.0,
        }
    }

    pub fn validate(&self) -> Result<(), AmpSimError> {
        validate_finite_range("gain", self.gain, 0.0, 1.0)?;
        validate_finite_range("bass", self.bass, 0.0, 1.0)?;
        validate_finite_range("mid", self.mid, 0.0, 1.0)?;
        validate_finite_range("treble", self.treble, 0.0, 1.0)?;
        validate_finite_range("presence", self.presence, 0.0, 1.0)?;
        validate_finite_range("depth", self.depth, 0.0, 1.0)?;
        validate_finite_range("sag", self.sag, 0.0, 1.0)?;
        validate_finite_range(
            "sag_attack_ms",
            self.sag_attack_ms,
            SAG_MIN_ATTACK_MS,
            SAG_MAX_ATTACK_MS,
        )?;
        validate_finite_range(
            "sag_release_ms",
            self.sag_release_ms,
            SAG_MIN_RELEASE_MS,
            SAG_MAX_RELEASE_MS,
        )?;
        validate_finite_range(
            "master_volume_db",
            self.master_volume_db,
            MIN_MASTER_VOLUME_DB,
            MAX_MASTER_VOLUME_DB,
        )?;
        validate_finite_range(
            "tight_hpf_hz",
            self.tight_hpf_hz,
            MIN_TIGHT_HPF_HZ,
            MAX_TIGHT_HPF_HZ,
        )?;
        validate_finite_range(
            "noise_gate_threshold_db",
            self.noise_gate_threshold_db,
            MIN_NOISE_GATE_THRESHOLD_DB,
            MAX_NOISE_GATE_THRESHOLD_DB,
        )?;
        validate_finite_range(
            "bass_crossover_hz",
            self.bass_crossover_hz,
            MIN_BASS_CROSSOVER_HZ,
            MAX_BASS_CROSSOVER_HZ,
        )?;
        Ok(())
    }

    fn tone_stack_topology(&self) -> ToneStackTopology {
        match self.topology {
            AmpTopology::AmericanClean => ToneStackTopology::AmericanScooped,
            AmpTopology::BritishCrunch => ToneStackTopology::BritishJames,
            AmpTopology::ModernLead => ToneStackTopology::ModernHighGain,
            AmpTopology::ClassicBassDi => ToneStackTopology::ClassicBassBaxandall,
        }
    }

    fn power_tube_kind(&self) -> PowerTubeKind {
        match self.topology {
            AmpTopology::AmericanClean | AmpTopology::ModernLead | AmpTopology::ClassicBassDi => {
                PowerTubeKind::Tube6L6
            }
            AmpTopology::BritishCrunch => PowerTubeKind::TubeEl34,
        }
    }

    fn sag_config(&self) -> PowerSupplySagConfig {
        PowerSupplySagConfig {
            sag_amount: self.sag,
            attack_ms: self.sag_attack_ms,
            release_ms: self.sag_release_ms,
        }
    }

    fn tone_stack_params(&self) -> ToneStackParams {
        ToneStackParams {
            bass: self.bass,
            mid: self.mid,
            treble: self.treble,
            bright_cap: self.bright_cap,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct SoftKneeNoiseGate {
    enabled: bool,
    threshold_db: f64,
    knee_db: f64,
    attack_coeff: f64,
    release_coeff: f64,
    envelope: f64,
    gain: f64,
}

impl SoftKneeNoiseGate {
    fn new(enabled: bool, threshold_db: f64, sample_rate_hz: f64) -> Self {
        Self {
            enabled,
            threshold_db,
            knee_db: 12.0,
            attack_coeff: time_constant_coeff(1.2, sample_rate_hz),
            release_coeff: time_constant_coeff(45.0, sample_rate_hz),
            envelope: 0.0,
            gain: 1.0,
        }
    }

    fn update(&mut self, enabled: bool, threshold_db: f64) {
        self.enabled = enabled;
        self.threshold_db = threshold_db;
    }

    fn reset(&mut self) {
        self.envelope = 0.0;
        self.gain = 1.0;
    }

    #[inline]
    fn process_sample(&mut self, input: f64) -> f64 {
        if !self.enabled {
            return input;
        }
        let level = input.abs();
        let env_coeff = if level > self.envelope {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.envelope = flush_denormal(env_coeff * self.envelope + (1.0 - env_coeff) * level);
        let level_db = linear_to_db(self.envelope);
        let half_knee = self.knee_db * 0.5;
        let target_gain = if level_db >= self.threshold_db + half_knee {
            1.0
        } else if level_db <= self.threshold_db - half_knee {
            0.0
        } else {
            let norm = (level_db - (self.threshold_db - half_knee)) / self.knee_db;
            norm * norm * (3.0 - 2.0 * norm)
        };
        let gain_coeff = if target_gain > self.gain {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.gain = flush_denormal(gain_coeff * self.gain + (1.0 - gain_coeff) * target_gain);
        input * self.gain
    }
}

#[derive(Debug, Clone, Copy)]
struct DcBlocker {
    hpf: BiquadF64,
}

impl DcBlocker {
    fn new(sample_rate_hz: f64) -> Self {
        let mut hpf = BiquadF64::identity();
        hpf.set_high_pass(18.0, FRAC_1_SQRT_2, sample_rate_hz);
        Self { hpf }
    }

    fn reset(&mut self) {
        self.hpf.reset();
    }

    #[inline]
    fn process_sample(&mut self, input: f64) -> f64 {
        self.hpf.process(input)
    }
}

fn topology_preamp_stage_configs(topology: AmpTopology) -> ([TriodeStageConfig; 4], usize, f64) {
    let unused = TriodeStageConfig {
        drive: 1.0,
        bias_offset: 0.0,
        grid_softness: 1.0,
        cold_clipper: false,
        interstage_lpf_hz: 12_000.0,
        coupling_hpf_hz: 20.0,
        output_scale: 1.0,
    };
    match topology {
        AmpTopology::AmericanClean => (
            [
                TriodeStageConfig {
                    drive: 1.8,
                    bias_offset: 0.06,
                    grid_softness: 1.2,
                    cold_clipper: false,
                    interstage_lpf_hz: 11_000.0,
                    coupling_hpf_hz: 20.0,
                    output_scale: 1.05,
                },
                TriodeStageConfig {
                    drive: 1.5,
                    bias_offset: -0.04,
                    grid_softness: 1.3,
                    cold_clipper: false,
                    interstage_lpf_hz: 10_500.0,
                    coupling_hpf_hz: 22.0,
                    output_scale: 1.0,
                },
                unused,
                unused,
            ],
            2,
            1.35,
        ),
        AmpTopology::BritishCrunch => (
            [
                TriodeStageConfig {
                    drive: 2.6,
                    bias_offset: 0.08,
                    grid_softness: 1.1,
                    cold_clipper: false,
                    interstage_lpf_hz: 7_200.0,
                    coupling_hpf_hz: 28.0,
                    output_scale: 1.15,
                },
                TriodeStageConfig {
                    drive: 2.4,
                    bias_offset: -0.06,
                    grid_softness: 1.0,
                    cold_clipper: true,
                    interstage_lpf_hz: 6_200.0,
                    coupling_hpf_hz: 32.0,
                    output_scale: 1.1,
                },
                TriodeStageConfig {
                    drive: 2.0,
                    bias_offset: 0.04,
                    grid_softness: 1.15,
                    cold_clipper: false,
                    interstage_lpf_hz: 6_800.0,
                    coupling_hpf_hz: 24.0,
                    output_scale: 1.0,
                },
                unused,
            ],
            3,
            1.85,
        ),
        AmpTopology::ModernLead => (
            [
                TriodeStageConfig {
                    drive: 2.1,
                    bias_offset: 0.05,
                    grid_softness: 1.2,
                    cold_clipper: false,
                    interstage_lpf_hz: 4_500.0,
                    coupling_hpf_hz: 36.0,
                    output_scale: 1.12,
                },
                TriodeStageConfig {
                    drive: 2.0,
                    bias_offset: -0.07,
                    grid_softness: 1.1,
                    cold_clipper: true,
                    interstage_lpf_hz: 4_600.0,
                    coupling_hpf_hz: 38.0,
                    output_scale: 1.08,
                },
                TriodeStageConfig {
                    drive: 1.85,
                    bias_offset: 0.04,
                    grid_softness: 1.2,
                    cold_clipper: false,
                    interstage_lpf_hz: 4_800.0,
                    coupling_hpf_hz: 30.0,
                    output_scale: 1.05,
                },
                TriodeStageConfig {
                    drive: 1.65,
                    bias_offset: -0.03,
                    grid_softness: 1.25,
                    cold_clipper: false,
                    interstage_lpf_hz: 5_000.0,
                    coupling_hpf_hz: 26.0,
                    output_scale: 1.0,
                },
            ],
            4,
            1.45,
        ),
        AmpTopology::ClassicBassDi => (
            [
                TriodeStageConfig {
                    drive: 2.1,
                    bias_offset: 0.05,
                    grid_softness: 1.35,
                    cold_clipper: false,
                    interstage_lpf_hz: 7_500.0,
                    coupling_hpf_hz: 18.0,
                    output_scale: 1.08,
                },
                TriodeStageConfig {
                    drive: 1.6,
                    bias_offset: -0.03,
                    grid_softness: 1.4,
                    cold_clipper: false,
                    interstage_lpf_hz: 7_200.0,
                    coupling_hpf_hz: 18.0,
                    output_scale: 1.0,
                },
                unused,
                unused,
            ],
            2,
            1.25,
        ),
    }
}

#[derive(Debug, Clone)]
struct AmpChannel {
    topology: AmpTopology,
    oversampler: HiirOversampler,
    noise_gate: SoftKneeNoiseGate,
    tight_hpf: BiquadF64,
    grid_stopper_lpf: BiquadF64,
    preamp_stages: [TriodeStage12Ax7; 4],
    active_preamp_stages: usize,
    tone_stack: ToneStack,
    power_amp: PowerAmpStage,
    presence_depth: PresenceDepthEq,
    bass_crossover: LinkwitzRiley4Crossover,
    gain_smoother: ParamSmoother,
    master_gain_smoother: ParamSmoother,
    dc_blocker: DcBlocker,
}

impl AmpChannel {
    fn new(config: AmpHeadConfig, sample_rate_hz: f64) -> Result<Self, AmpSimError> {
        let os_sample_rate = sample_rate_hz * config.oversampling.factor_f64();
        let (stage_cfgs, active_preamp_stages, power_drive) =
            topology_preamp_stage_configs(config.topology);
        let preamp_stages = [
            TriodeStage12Ax7::new(stage_cfgs[0], os_sample_rate)?,
            TriodeStage12Ax7::new(stage_cfgs[1], os_sample_rate)?,
            TriodeStage12Ax7::new(stage_cfgs[2], os_sample_rate)?,
            TriodeStage12Ax7::new(stage_cfgs[3], os_sample_rate)?,
        ];
        let mut tight_hpf = BiquadF64::identity();
        tight_hpf.set_high_pass(config.tight_hpf_hz, FRAC_1_SQRT_2, sample_rate_hz);
        let mut grid_stopper_lpf = BiquadF64::identity();
        grid_stopper_lpf.set_low_pass(6_800.0, FRAC_1_SQRT_2, sample_rate_hz);
        let tone_stack = ToneStack::new(
            config.tone_stack_topology(),
            config.tone_stack_params(),
            os_sample_rate,
        )?;
        let power_amp = PowerAmpStage::new(
            config.power_tube_kind(),
            power_drive,
            config.sag_config(),
            os_sample_rate,
        )?;
        let presence_depth = PresenceDepthEq::new(config.presence, config.depth, os_sample_rate)?;
        let bass_crossover =
            LinkwitzRiley4Crossover::new(config.bass_crossover_hz, os_sample_rate)?;
        let noise_gate = SoftKneeNoiseGate::new(
            config.noise_gate_enabled && config.topology == AmpTopology::ModernLead,
            config.noise_gate_threshold_db,
            sample_rate_hz,
        );
        let gain_smoother =
            ParamSmoother::new(config.gain, DEFAULT_SMOOTHING_TAU_MS, os_sample_rate);
        let master_gain_smoother = ParamSmoother::new(
            db_to_linear(config.master_volume_db),
            DEFAULT_SMOOTHING_TAU_MS,
            sample_rate_hz,
        );
        Ok(Self {
            topology: config.topology,
            oversampler: HiirOversampler::new(config.oversampling),
            noise_gate,
            tight_hpf,
            grid_stopper_lpf,
            preamp_stages,
            active_preamp_stages,
            tone_stack,
            power_amp,
            presence_depth,
            bass_crossover,
            gain_smoother,
            master_gain_smoother,
            dc_blocker: DcBlocker::new(sample_rate_hz),
        })
    }

    fn update_params(
        &mut self,
        config: AmpHeadConfig,
        sample_rate_hz: f64,
    ) -> Result<(), AmpSimError> {
        let os_sample_rate = sample_rate_hz * config.oversampling.factor_f64();
        self.noise_gate.update(
            config.noise_gate_enabled && config.topology == AmpTopology::ModernLead,
            config.noise_gate_threshold_db,
        );
        self.tight_hpf
            .set_high_pass(config.tight_hpf_hz, FRAC_1_SQRT_2, sample_rate_hz);
        self.tone_stack.set_params(config.tone_stack_params())?;
        let (_, _, power_drive) = topology_preamp_stage_configs(config.topology);
        self.power_amp.update(
            config.power_tube_kind(),
            power_drive,
            config.sag_config(),
            os_sample_rate,
        )?;
        self.presence_depth
            .set_params(config.presence, config.depth)?;
        self.bass_crossover
            .set_crossover_hz(config.bass_crossover_hz, os_sample_rate)?;
        self.gain_smoother.set_target(config.gain);
        self.master_gain_smoother
            .set_target(db_to_linear(config.master_volume_db));
        Ok(())
    }

    fn reset(&mut self) {
        self.oversampler.reset();
        self.noise_gate.reset();
        self.tight_hpf.reset();
        self.grid_stopper_lpf.reset();
        for stage in &mut self.preamp_stages {
            stage.reset();
        }
        self.tone_stack.reset();
        self.power_amp.reset();
        self.presence_depth.reset();
        self.bass_crossover.reset();
        let gain_target = self.gain_smoother.target();
        let master_target = self.master_gain_smoother.target();
        self.gain_smoother.reset(gain_target);
        self.master_gain_smoother.reset(master_target);
        self.dc_blocker.reset();
    }

    #[inline]
    fn process_oversampled_core(&mut self, sample: f64) -> f64 {
        let gain = self.gain_smoother.next();
        let preamp_gain_scale = 0.25 + gain * 1.95;
        let power_drive_scale = 0.55 + gain * 0.75;

        match self.topology {
            AmpTopology::ClassicBassDi => {
                let (clean_sub, mid_high) = self.bass_crossover.split(sample);
                let mut driven_mid_high = mid_high;
                for stage in self
                    .preamp_stages
                    .iter_mut()
                    .take(self.active_preamp_stages)
                {
                    driven_mid_high = stage.process_sample(driven_mid_high, preamp_gain_scale);
                }
                let recombined = clean_sub + driven_mid_high * 0.85;
                let toned = self.tone_stack.process_sample(recombined);
                let powered = self
                    .power_amp
                    .process_sample(toned, power_drive_scale * 0.85);
                self.presence_depth.process_sample(powered)
            }
            AmpTopology::AmericanClean | AmpTopology::BritishCrunch | AmpTopology::ModernLead => {
                let mut x = sample;
                for stage in self
                    .preamp_stages
                    .iter_mut()
                    .take(self.active_preamp_stages)
                {
                    x = stage.process_sample(x, preamp_gain_scale);
                }
                let toned = self.tone_stack.process_sample(x);
                let powered = self.power_amp.process_sample(toned, power_drive_scale);
                self.presence_depth.process_sample(powered)
            }
        }
    }

    #[inline]
    fn process_sample(&mut self, raw_input: f32) -> f32 {
        let mut x = sanitize_sample(raw_input);
        if self.topology == AmpTopology::ModernLead {
            x = self.noise_gate.process_sample(x);
            x = self.tight_hpf.process(x);
            x = self.grid_stopper_lpf.process(x);
        }
        let mut os_buf = [0.0_f64; 8];
        let count = self.oversampler.upsample_sample(x, &mut os_buf);
        for sample in os_buf.iter_mut().take(count) {
            *sample = self.process_oversampled_core(*sample);
        }
        let downsampled = self.oversampler.downsample_sample(&os_buf);
        let master = self.master_gain_smoother.next();
        let dc_free = self.dc_blocker.process_sample(downsampled * master);
        sanitize_f64(dc_free) as f32
    }

    const fn sag_rail_voltage(&self) -> f64 {
        self.power_amp.rail_voltage()
    }
}

#[derive(Debug, Clone)]
pub struct WhiteBoxAmpHead {
    sample_rate_hz: f64,
    config: AmpHeadConfig,
    left: AmpChannel,
    right: AmpChannel,
}

impl WhiteBoxAmpHead {
    pub fn new(config: AmpHeadConfig, sample_rate_hz: f64) -> Result<Self, AmpSimError> {
        validate_sample_rate(sample_rate_hz)?;
        config.validate()?;
        let left = AmpChannel::new(config, sample_rate_hz)?;
        let right = AmpChannel::new(config, sample_rate_hz)?;
        Ok(Self {
            sample_rate_hz,
            config,
            left,
            right,
        })
    }

    pub const fn config(&self) -> AmpHeadConfig {
        self.config
    }

    pub const fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub const fn sag_rail_voltage(&self) -> f64 {
        0.5 * (self.left.sag_rail_voltage() + self.right.sag_rail_voltage())
    }

    pub fn set_config(&mut self, config: AmpHeadConfig) -> Result<(), AmpSimError> {
        config.validate()?;
        let structural_change = self.config.topology != config.topology
            || self.config.oversampling != config.oversampling;
        if structural_change {
            self.left = AmpChannel::new(config, self.sample_rate_hz)?;
            self.right = AmpChannel::new(config, self.sample_rate_hz)?;
        } else {
            self.left.update_params(config, self.sample_rate_hz)?;
            self.right.update_params(config, self.sample_rate_hz)?;
        }
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn process_block(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<(), AmpSimError> {
        validate_stereo_io(in_l, in_r, out_l, out_r)?;
        for i in 0..in_l.len() {
            out_l[i] = self.left.process_sample(in_l[i]);
            out_r[i] = self.right.process_sample(in_r[i]);
        }
        Ok(())
    }

    pub fn process_mono_block(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), AmpSimError> {
        validate_mono_io(input, output)?;
        for i in 0..input.len() {
            output[i] = self.left.process_sample(input[i]);
        }
        Ok(())
    }

    pub fn process_offline(
        &self,
        in_l: &[f32],
        in_r: &[f32],
    ) -> Result<(Vec<f32>, Vec<f32>), AmpSimError> {
        validate_stereo_slices(in_l, in_r)?;
        let mut engine = Self::new(self.config, self.sample_rate_hz)?;
        let mut out_l = vec![0.0_f32; in_l.len()];
        let mut out_r = vec![0.0_f32; in_r.len()];
        engine.process_block(in_l, in_r, &mut out_l, &mut out_r)?;
        Ok((out_l, out_r))
    }

    pub fn process_mono_offline(&self, input: &[f32]) -> Result<Vec<f32>, AmpSimError> {
        let mut engine = Self::new(self.config, self.sample_rate_hz)?;
        let mut output = vec![0.0_f32; input.len()];
        engine.process_mono_block(input, &mut output)?;
        Ok(output)
    }
}
