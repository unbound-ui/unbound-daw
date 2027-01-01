#[cfg(test)]
mod tests;

use core::error::Error;
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_THRESHOLD_DB: f64 = -60.0;
const MAX_THRESHOLD_DB: f64 = 0.0;
const MIN_RATIO: f64 = 1.0;
const MAX_RATIO: f64 = 20.0;
const MIN_KNEE_DB: f64 = 0.0;
const MAX_KNEE_DB: f64 = 24.0;
const MIN_ATTACK_MS: f64 = 0.1;
const MAX_ATTACK_MS: f64 = 200.0;
const MIN_RELEASE_MS: f64 = 10.0;
const MAX_RELEASE_MS: f64 = 4_000.0;
const MIN_DRIVE_DB: f64 = -12.0;
const MAX_DRIVE_DB: f64 = 24.0;
const MIN_MAKEUP_DB: f64 = -12.0;
const MAX_MAKEUP_DB: f64 = 24.0;
const MIN_SIDECHAIN_HPF_HZ: f64 = 20.0;
const MAX_SIDECHAIN_HPF_HZ: f64 = 500.0;
const SILENCE_LINEAR_FLOOR: f64 = 1.0e-12;
const SILENCE_DB_FLOOR: f64 = -120.0;
const DENORMAL_FLOOR: f64 = 1.0e-24;
const PARAM_SMOOTH_TAU_MS: f64 = 8.0;
const PEAK_HOLD_RELEASE_MS: f64 = 450.0;
const LN2: f64 = 0.693_147_180_559_945_3;
const INV_LN2: f64 = 1.442_695_040_888_963_4;
const TWO_PI: f64 = 6.283_185_307_179_586;
const DB_TO_LN: f64 = 0.115_129_254_649_702_29;
const LN_TO_DB: f64 = 8.685_889_638_065_035;
const SQRT_HALF: f64 = 0.707_106_781_186_547_6;
const EXP_CLAMP_LIMIT: f64 = 80.0;
const TANH_SAT_LIMIT: f64 = 18.0;
const DIODE_THERMAL_SCALE: f64 = 1.45;
const DIODE_ASYM_FACTOR: f64 = 0.065;
const MAX_SAFE_SAMPLE: f64 = 16.0;
const FEEDBACK_MAX_GR_DB: f64 = -36.0;
const MIN_BIAS_MA: f64 = 0.12;
const MAX_BIAS_MA: f64 = 12.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiodeBridgeError {
    InvalidSampleRate,
    InvalidThreshold,
    InvalidRatio,
    InvalidKnee,
    InvalidAttack,
    InvalidRelease,
    InvalidDrive,
    InvalidMakeup,
    InvalidMix,
    InvalidStereoLink,
    InvalidSidechainHpf,
    InvalidTransformerSat,
    BufferLengthMismatch,
    NonFiniteInput,
}

impl fmt::Display for DiodeBridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 至 384000 赫兹之间",
            Self::InvalidThreshold => "压缩阈值超出有效范围，必须在 -60 至 0 分贝之间",
            Self::InvalidRatio => "压缩比超出有效范围，必须在 1.0 至 20.0 之间",
            Self::InvalidKnee => "拐点宽度超出有效范围，必须在 0 至 24 分贝之间",
            Self::InvalidAttack => "启动时间超出有效范围，必须在 0.1 至 200 毫秒之间",
            Self::InvalidRelease => "释放时间超出有效范围，必须在 10 至 4000 毫秒之间",
            Self::InvalidDrive => "二极管桥激励超出有效范围，必须在 -12 至 24 分贝之间",
            Self::InvalidMakeup => "补偿增益超出有效范围，必须在 -12 至 24 分贝之间",
            Self::InvalidMix => "干湿混合比例超出有效范围，必须在 0.0 至 1.0 之间",
            Self::InvalidStereoLink => "立体声联动比例超出有效范围，必须在 0.0 至 1.0 之间",
            Self::InvalidSidechainHpf => "侧链高通频率超出有效范围，必须在 20 至 500 赫兹之间",
            Self::InvalidTransformerSat => "变压器饱和度超出有效范围，必须在 0.0 至 1.0 之间",
            Self::BufferLengthMismatch => "音频缓冲区长度不一致，无法完成立体声处理",
            Self::NonFiniteInput => "检测到非有限音频输入样本",
        };
        f.write_str(message)
    }
}

impl Error for DiodeBridgeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleaseMode {
    Fixed,
    DualStage,
    AutoProgram,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BridgePreset {
    MasterGlue,
    DrumBusPunch,
    VocalSmooth,
    LimiterTight,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DiodeBridgeConfig {
    pub sample_rate_hz: f64,
    pub threshold_db: f64,
    pub ratio: f64,
    pub knee_db: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub drive_db: f64,
    pub makeup_db: f64,
    pub mix: f64,
    pub stereo_link: f64,
    pub sidechain_hpf_hz: f64,
    pub transformer_sat: f64,
    pub release_mode: ReleaseMode,
    pub feedback_mode: bool,
    pub bypass: bool,
}

impl DiodeBridgeConfig {
    pub fn default_with_sample_rate(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            threshold_db: -18.0,
            ratio: 4.0,
            knee_db: 6.0,
            attack_ms: 10.0,
            release_ms: 220.0,
            drive_db: 0.0,
            makeup_db: 0.0,
            mix: 1.0,
            stereo_link: 1.0,
            sidechain_hpf_hz: 90.0,
            transformer_sat: 0.25,
            release_mode: ReleaseMode::AutoProgram,
            feedback_mode: false,
            bypass: false,
        }
    }

    pub fn from_preset(preset: BridgePreset, sample_rate_hz: f64) -> Self {
        match preset {
            BridgePreset::MasterGlue => Self {
                sample_rate_hz,
                threshold_db: -14.0,
                ratio: 2.0,
                knee_db: 6.0,
                attack_ms: 18.0,
                release_ms: 260.0,
                drive_db: 1.5,
                makeup_db: 1.5,
                mix: 1.0,
                stereo_link: 1.0,
                sidechain_hpf_hz: 90.0,
                transformer_sat: 0.22,
                release_mode: ReleaseMode::AutoProgram,
                feedback_mode: true,
                bypass: false,
            },
            BridgePreset::DrumBusPunch => Self {
                sample_rate_hz,
                threshold_db: -20.0,
                ratio: 4.0,
                knee_db: 4.0,
                attack_ms: 15.0,
                release_ms: 160.0,
                drive_db: 3.5,
                makeup_db: 3.0,
                mix: 0.78,
                stereo_link: 0.85,
                sidechain_hpf_hz: 110.0,
                transformer_sat: 0.42,
                release_mode: ReleaseMode::DualStage,
                feedback_mode: false,
                bypass: false,
            },
            BridgePreset::VocalSmooth => Self {
                sample_rate_hz,
                threshold_db: -22.0,
                ratio: 3.0,
                knee_db: 9.0,
                attack_ms: 6.0,
                release_ms: 320.0,
                drive_db: 1.0,
                makeup_db: 2.5,
                mix: 1.0,
                stereo_link: 0.9,
                sidechain_hpf_hz: 120.0,
                transformer_sat: 0.18,
                release_mode: ReleaseMode::AutoProgram,
                feedback_mode: true,
                bypass: false,
            },
            BridgePreset::LimiterTight => Self {
                sample_rate_hz,
                threshold_db: -10.0,
                ratio: 10.0,
                knee_db: 2.0,
                attack_ms: 1.2,
                release_ms: 120.0,
                drive_db: 0.0,
                makeup_db: 1.0,
                mix: 1.0,
                stereo_link: 1.0,
                sidechain_hpf_hz: 70.0,
                transformer_sat: 0.3,
                release_mode: ReleaseMode::DualStage,
                feedback_mode: false,
                bypass: false,
            },
        }
    }

    pub fn validate(&self) -> Result<(), DiodeBridgeError> {
        if !in_range(self.sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ) {
            return Err(DiodeBridgeError::InvalidSampleRate);
        }
        if !in_range(self.threshold_db, MIN_THRESHOLD_DB, MAX_THRESHOLD_DB) {
            return Err(DiodeBridgeError::InvalidThreshold);
        }
        if !in_range(self.ratio, MIN_RATIO, MAX_RATIO) {
            return Err(DiodeBridgeError::InvalidRatio);
        }
        if !in_range(self.knee_db, MIN_KNEE_DB, MAX_KNEE_DB) {
            return Err(DiodeBridgeError::InvalidKnee);
        }
        if !in_range(self.attack_ms, MIN_ATTACK_MS, MAX_ATTACK_MS) {
            return Err(DiodeBridgeError::InvalidAttack);
        }
        if !in_range(self.release_ms, MIN_RELEASE_MS, MAX_RELEASE_MS) {
            return Err(DiodeBridgeError::InvalidRelease);
        }
        if !in_range(self.drive_db, MIN_DRIVE_DB, MAX_DRIVE_DB) {
            return Err(DiodeBridgeError::InvalidDrive);
        }
        if !in_range(self.makeup_db, MIN_MAKEUP_DB, MAX_MAKEUP_DB) {
            return Err(DiodeBridgeError::InvalidMakeup);
        }
        if !in_range(self.mix, 0.0, 1.0) {
            return Err(DiodeBridgeError::InvalidMix);
        }
        if !in_range(self.stereo_link, 0.0, 1.0) {
            return Err(DiodeBridgeError::InvalidStereoLink);
        }
        if !in_range(
            self.sidechain_hpf_hz,
            MIN_SIDECHAIN_HPF_HZ,
            MAX_SIDECHAIN_HPF_HZ,
        ) {
            return Err(DiodeBridgeError::InvalidSidechainHpf);
        }
        if !in_range(self.transformer_sat, 0.0, 1.0) {
            return Err(DiodeBridgeError::InvalidTransformerSat);
        }
        Ok(())
    }

    pub fn auto_makeup_db(&self) -> f64 {
        let slope = 1.0 - (1.0 / self.ratio);
        let nominal_gr = (-self.threshold_db) * 0.35 * slope;
        clamp_f64(nominal_gr, 0.0, MAX_MAKEUP_DB)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DiodeBridgeTelemetry {
    pub gain_reduction_db: f64,
    pub peak_gain_reduction_db: f64,
    pub input_peak_db: f64,
    pub output_peak_db: f64,
    pub effective_release_ms: f64,
    pub fast_env_db: f64,
    pub slow_env_db: f64,
    pub program_charge: f64,
    pub diode_bias_ma: f64,
    pub thd_estimate_pct: f64,
    pub processed_frames: u64,
}

impl DiodeBridgeTelemetry {
    fn silent() -> Self {
        Self {
            gain_reduction_db: 0.0,
            peak_gain_reduction_db: 0.0,
            input_peak_db: SILENCE_DB_FLOOR,
            output_peak_db: SILENCE_DB_FLOOR,
            effective_release_ms: 220.0,
            fast_env_db: 0.0,
            slow_env_db: 0.0,
            program_charge: 0.0,
            diode_bias_ma: MIN_BIAS_MA,
            thd_estimate_pct: 0.0,
            processed_frames: 0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleHpf {
    coeff: f64,
    prev_in: f64,
    prev_out: f64,
}

impl OnePoleHpf {
    fn new(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let coeff = exp_f64(-TWO_PI * cutoff_hz / sample_rate_hz);
        Self {
            coeff,
            prev_in: 0.0,
            prev_out: 0.0,
        }
    }

    fn set_cutoff(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        self.coeff = exp_f64(-TWO_PI * cutoff_hz / sample_rate_hz);
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let out = self.coeff * (self.prev_out + input - self.prev_in);
        let clean = flush_denormal_f64(out);
        self.prev_in = input;
        self.prev_out = clean;
        clean
    }
}

#[derive(Debug, Clone, Copy)]
struct ParamSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl ParamSmoother {
    fn new(initial: f64, tau_ms: f64, sample_rate_hz: f64) -> Self {
        Self {
            current: initial,
            target: initial,
            coeff: time_constant_coeff(tau_ms, sample_rate_hz),
        }
    }

    fn set_target(&mut self, target: f64) {
        self.target = target;
    }

    fn set_sample_rate(&mut self, tau_ms: f64, sample_rate_hz: f64) {
        self.coeff = time_constant_coeff(tau_ms, sample_rate_hz);
    }

    fn next(&mut self) -> f64 {
        let value = self.target + self.coeff * (self.current - self.target);
        self.current = flush_denormal_f64(value);
        self.current
    }

    fn snap(&mut self, value: f64) {
        self.current = value;
        self.target = value;
    }
}

#[derive(Debug, Clone, Copy)]
struct ReleaseNetwork {
    fast_env_db: f64,
    slow_env_db: f64,
    program_charge: f64,
    effective_release_ms: f64,
}

impl ReleaseNetwork {
    fn new(initial_release_ms: f64) -> Self {
        Self {
            fast_env_db: 0.0,
            slow_env_db: 0.0,
            program_charge: 0.0,
            effective_release_ms: initial_release_ms,
        }
    }

    fn reset(&mut self, initial_release_ms: f64) {
        self.fast_env_db = 0.0;
        self.slow_env_db = 0.0;
        self.program_charge = 0.0;
        self.effective_release_ms = initial_release_ms;
    }

    fn step(
        &mut self,
        target_gr_db: f64,
        attack_ms: f64,
        release_ms: f64,
        mode: ReleaseMode,
        sample_rate_hz: f64,
    ) -> f64 {
        let clamped_target = clamp_f64(target_gr_db, -60.0, 0.0);
        let mag_target = -clamped_target;

        let attack_coeff = time_constant_coeff(attack_ms, sample_rate_hz);
        let fast_rel_ms = clamp_f64(release_ms * 0.32, MIN_RELEASE_MS, MAX_RELEASE_MS);
        let slow_rel_ms = clamp_f64(release_ms * 2.15, MIN_RELEASE_MS, MAX_RELEASE_MS);
        let fast_rel_coeff = time_constant_coeff(fast_rel_ms, sample_rate_hz);
        let slow_rel_coeff = time_constant_coeff(slow_rel_ms, sample_rate_hz);

        let charge_drive = clamp_f64(mag_target / 18.0, 0.0, 1.0);
        let charge_tau_ms = if charge_drive > self.program_charge {
            140.0
        } else {
            680.0
        };
        let charge_coeff = time_constant_coeff(charge_tau_ms, sample_rate_hz);
        self.program_charge = flush_denormal_f64(clamp_f64(
            charge_drive + charge_coeff * (self.program_charge - charge_drive),
            0.0,
            1.0,
        ));

        if matches!(mode, ReleaseMode::Fixed) {
            let rel_coeff = time_constant_coeff(release_ms, sample_rate_hz);
            let c = if mag_target > self.fast_env_db {
                attack_coeff
            } else {
                rel_coeff
            };
            let next_env = flush_denormal_f64(mag_target + c * (self.fast_env_db - mag_target));
            self.fast_env_db = next_env;
            self.slow_env_db = next_env;
            self.effective_release_ms = release_ms;
            return -clamp_f64(next_env, 0.0, 60.0);
        }

        let fast_coeff = if mag_target > self.fast_env_db {
            attack_coeff
        } else {
            fast_rel_coeff
        };
        let slow_coeff = if mag_target > self.slow_env_db {
            time_constant_coeff(clamp_f64(attack_ms * 2.8, 0.25, 450.0), sample_rate_hz)
        } else {
            slow_rel_coeff
        };

        self.fast_env_db =
            flush_denormal_f64(mag_target + fast_coeff * (self.fast_env_db - mag_target));
        self.slow_env_db =
            flush_denormal_f64(mag_target + slow_coeff * (self.slow_env_db - mag_target));

        let output_mag = match mode {
            ReleaseMode::Fixed => self.fast_env_db,
            ReleaseMode::DualStage => {
                let slow_weight = 0.42;
                let fast_weight = 1.0 - slow_weight;
                self.effective_release_ms = fast_rel_ms * fast_weight + slow_rel_ms * slow_weight;
                self.fast_env_db * fast_weight + self.slow_env_db * slow_weight
            }
            ReleaseMode::AutoProgram => {
                let sustain_ratio = clamp_f64(
                    (self.slow_env_db - self.fast_env_db * 0.28) / 14.0,
                    0.0,
                    1.0,
                );
                let slow_weight = clamp_f64(
                    0.18 + 0.52 * self.program_charge + 0.20 * sustain_ratio,
                    0.15,
                    0.82,
                );
                let fast_weight = 1.0 - slow_weight;
                self.effective_release_ms = fast_rel_ms * fast_weight + slow_rel_ms * slow_weight;
                self.fast_env_db * fast_weight + self.slow_env_db * slow_weight
            }
        };

        -clamp_f64(output_mag, 0.0, 60.0)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct DiodeBridgeCompressorDsp {
    config: DiodeBridgeConfig,
    sc_hpf_l: OnePoleHpf,
    sc_hpf_r: OnePoleHpf,
    env_l: ReleaseNetwork,
    env_r: ReleaseNetwork,
    drive_smooth: ParamSmoother,
    makeup_smooth: ParamSmoother,
    mix_smooth: ParamSmoother,
    bypass_smooth: ParamSmoother,
    flux_state_l: f64,
    flux_state_r: f64,
    feedback_l: f64,
    feedback_r: f64,
    last_gr_db: f64,
    peak_gr_db: f64,
    input_peak_lin: f64,
    output_peak_lin: f64,
    peak_decay_coeff: f64,
    processed_frames: u64,
}

impl DiodeBridgeCompressorDsp {
    pub fn new(config: DiodeBridgeConfig) -> Result<Self, DiodeBridgeError> {
        config.validate()?;
        let sr = config.sample_rate_hz;
        Ok(Self {
            config,
            sc_hpf_l: OnePoleHpf::new(config.sidechain_hpf_hz, sr),
            sc_hpf_r: OnePoleHpf::new(config.sidechain_hpf_hz, sr),
            env_l: ReleaseNetwork::new(config.release_ms),
            env_r: ReleaseNetwork::new(config.release_ms),
            drive_smooth: ParamSmoother::new(
                db_to_linear(config.drive_db),
                PARAM_SMOOTH_TAU_MS,
                sr,
            ),
            makeup_smooth: ParamSmoother::new(
                db_to_linear(config.makeup_db),
                PARAM_SMOOTH_TAU_MS,
                sr,
            ),
            mix_smooth: ParamSmoother::new(config.mix, PARAM_SMOOTH_TAU_MS, sr),
            bypass_smooth: ParamSmoother::new(
                if config.bypass { 1.0 } else { 0.0 },
                PARAM_SMOOTH_TAU_MS,
                sr,
            ),
            flux_state_l: 0.0,
            flux_state_r: 0.0,
            feedback_l: 0.0,
            feedback_r: 0.0,
            last_gr_db: 0.0,
            peak_gr_db: 0.0,
            input_peak_lin: 0.0,
            output_peak_lin: 0.0,
            peak_decay_coeff: time_constant_coeff(PEAK_HOLD_RELEASE_MS, sr),
            processed_frames: 0,
        })
    }

    pub fn default_with_sample_rate(sample_rate_hz: f64) -> Result<Self, DiodeBridgeError> {
        Self::new(DiodeBridgeConfig::default_with_sample_rate(sample_rate_hz))
    }

    pub fn config(&self) -> &DiodeBridgeConfig {
        &self.config
    }

    pub fn update_config(&mut self, config: DiodeBridgeConfig) -> Result<(), DiodeBridgeError> {
        config.validate()?;
        let sr = config.sample_rate_hz;
        self.sc_hpf_l.set_cutoff(config.sidechain_hpf_hz, sr);
        self.sc_hpf_r.set_cutoff(config.sidechain_hpf_hz, sr);
        self.drive_smooth.set_sample_rate(PARAM_SMOOTH_TAU_MS, sr);
        self.makeup_smooth.set_sample_rate(PARAM_SMOOTH_TAU_MS, sr);
        self.mix_smooth.set_sample_rate(PARAM_SMOOTH_TAU_MS, sr);
        self.bypass_smooth.set_sample_rate(PARAM_SMOOTH_TAU_MS, sr);
        self.drive_smooth.set_target(db_to_linear(config.drive_db));
        self.makeup_smooth
            .set_target(db_to_linear(config.makeup_db));
        self.mix_smooth.set_target(config.mix);
        self.bypass_smooth
            .set_target(if config.bypass { 1.0 } else { 0.0 });
        self.peak_decay_coeff = time_constant_coeff(PEAK_HOLD_RELEASE_MS, sr);
        self.config = config;
        Ok(())
    }

    pub fn apply_preset(&mut self, preset: BridgePreset) -> Result<(), DiodeBridgeError> {
        let next = DiodeBridgeConfig::from_preset(preset, self.config.sample_rate_hz);
        self.update_config(next)
    }

    pub fn reset(&mut self) {
        self.sc_hpf_l.reset();
        self.sc_hpf_r.reset();
        self.env_l.reset(self.config.release_ms);
        self.env_r.reset(self.config.release_ms);
        self.drive_smooth.snap(db_to_linear(self.config.drive_db));
        self.makeup_smooth.snap(db_to_linear(self.config.makeup_db));
        self.mix_smooth.snap(self.config.mix);
        self.bypass_smooth
            .snap(if self.config.bypass { 1.0 } else { 0.0 });
        self.flux_state_l = 0.0;
        self.flux_state_r = 0.0;
        self.feedback_l = 0.0;
        self.feedback_r = 0.0;
        self.reset_peaks();
        self.processed_frames = 0;
    }

    pub fn reset_peaks(&mut self) {
        self.last_gr_db = 0.0;
        self.peak_gr_db = 0.0;
        self.input_peak_lin = 0.0;
        self.output_peak_lin = 0.0;
    }

    pub fn process_sample_stereo(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        let dry_l = clamp_f64(flush_denormal_f64(in_l), -MAX_SAFE_SAMPLE, MAX_SAFE_SAMPLE);
        let dry_r = clamp_f64(flush_denormal_f64(in_r), -MAX_SAFE_SAMPLE, MAX_SAFE_SAMPLE);

        let drive_lin = self.drive_smooth.next();
        let makeup_lin = self.makeup_smooth.next();
        let mix = clamp_f64(self.mix_smooth.next(), 0.0, 1.0);
        let bypass_amt = clamp_f64(self.bypass_smooth.next(), 0.0, 1.0);

        let driven_l = dry_l * drive_lin;
        let driven_r = dry_r * drive_lin;

        let det_in_l = if self.config.feedback_mode {
            self.feedback_l
        } else {
            driven_l
        };
        let det_in_r = if self.config.feedback_mode {
            self.feedback_r
        } else {
            driven_r
        };

        let sc_l = abs_f64(self.sc_hpf_l.process(det_in_l));
        let sc_r = abs_f64(self.sc_hpf_r.process(det_in_r));
        let linked_max = max_f64(sc_l, sc_r);
        let link = self.config.stereo_link;
        let env_in_l = sc_l + (linked_max - sc_l) * link;
        let env_in_r = sc_r + (linked_max - sc_r) * link;

        let level_db_l = linear_to_db(env_in_l);
        let level_db_r = linear_to_db(env_in_r);

        let mut target_gr_l = compute_gain_reduction_db(
            level_db_l,
            self.config.threshold_db,
            self.config.ratio,
            self.config.knee_db,
        );
        let mut target_gr_r = compute_gain_reduction_db(
            level_db_r,
            self.config.threshold_db,
            self.config.ratio,
            self.config.knee_db,
        );

        if self.config.feedback_mode {
            target_gr_l = clamp_f64(target_gr_l, FEEDBACK_MAX_GR_DB, 0.0);
            target_gr_r = clamp_f64(target_gr_r, FEEDBACK_MAX_GR_DB, 0.0);
        }

        let gr_db_l = self.env_l.step(
            target_gr_l,
            self.config.attack_ms,
            self.config.release_ms,
            self.config.release_mode,
            self.config.sample_rate_hz,
        );
        let gr_db_r = self.env_r.step(
            target_gr_r,
            self.config.attack_ms,
            self.config.release_ms,
            self.config.release_mode,
            self.config.sample_rate_hz,
        );

        let gr_lin_l = db_to_linear(gr_db_l);
        let gr_lin_r = db_to_linear(gr_db_r);

        let bridge_l = diode_bridge_transfer(driven_l, gr_db_l, self.config.drive_db);
        let bridge_r = diode_bridge_transfer(driven_r, gr_db_r, self.config.drive_db);

        let comp_l = bridge_l * gr_lin_l;
        let comp_r = bridge_r * gr_lin_r;

        self.feedback_l = clamp_f64(
            flush_denormal_f64(comp_l),
            -MAX_SAFE_SAMPLE,
            MAX_SAFE_SAMPLE,
        );
        self.feedback_r = clamp_f64(
            flush_denormal_f64(comp_r),
            -MAX_SAFE_SAMPLE,
            MAX_SAFE_SAMPLE,
        );

        let (sat_l, next_flux_l) =
            transformer_saturate(comp_l, self.flux_state_l, self.config.transformer_sat);
        let (sat_r, next_flux_r) =
            transformer_saturate(comp_r, self.flux_state_r, self.config.transformer_sat);
        self.flux_state_l = next_flux_l;
        self.flux_state_r = next_flux_r;

        let wet_l = sat_l * makeup_lin;
        let wet_r = sat_r * makeup_lin;

        let mixed_l = dry_l + (wet_l - dry_l) * mix;
        let mixed_r = dry_r + (wet_r - dry_r) * mix;

        let out_l = clamp_f64(
            flush_denormal_f64(mixed_l + (dry_l - mixed_l) * bypass_amt),
            -MAX_SAFE_SAMPLE,
            MAX_SAFE_SAMPLE,
        );
        let out_r = clamp_f64(
            flush_denormal_f64(mixed_r + (dry_r - mixed_r) * bypass_amt),
            -MAX_SAFE_SAMPLE,
            MAX_SAFE_SAMPLE,
        );

        let gr_min = min_f64(gr_db_l, gr_db_r);
        self.last_gr_db = gr_min;
        if gr_min < self.peak_gr_db {
            self.peak_gr_db = gr_min;
        } else {
            self.peak_gr_db =
                flush_denormal_f64(gr_min + self.peak_decay_coeff * (self.peak_gr_db - gr_min));
        }

        let in_abs = max_f64(abs_f64(dry_l), abs_f64(dry_r));
        let out_abs = max_f64(abs_f64(out_l), abs_f64(out_r));
        if in_abs > self.input_peak_lin {
            self.input_peak_lin = in_abs;
        } else {
            self.input_peak_lin *= self.peak_decay_coeff;
        }
        if out_abs > self.output_peak_lin {
            self.output_peak_lin = out_abs;
        } else {
            self.output_peak_lin *= self.peak_decay_coeff;
        }

        self.processed_frames = self.processed_frames.saturating_add(1);
        (out_l, out_r)
    }

    pub fn process_block_stereo(
        &mut self,
        in_l: &[f64],
        in_r: &[f64],
        out_l: &mut [f64],
        out_r: &mut [f64],
    ) -> Result<DiodeBridgeTelemetry, DiodeBridgeError> {
        let len = in_l.len();
        if in_r.len() != len || out_l.len() != len || out_r.len() != len {
            return Err(DiodeBridgeError::BufferLengthMismatch);
        }
        for i in 0..len {
            let l = in_l[i];
            let r = in_r[i];
            if !l.is_finite() || !r.is_finite() {
                return Err(DiodeBridgeError::NonFiniteInput);
            }
            let (yl, yr) = self.process_sample_stereo(l, r);
            out_l[i] = yl;
            out_r[i] = yr;
        }
        Ok(self.telemetry())
    }

    pub fn process_block_stereo_f32(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<DiodeBridgeTelemetry, DiodeBridgeError> {
        let len = in_l.len();
        if in_r.len() != len || out_l.len() != len || out_r.len() != len {
            return Err(DiodeBridgeError::BufferLengthMismatch);
        }
        for i in 0..len {
            let l = f64::from(in_l[i]);
            let r = f64::from(in_r[i]);
            if !l.is_finite() || !r.is_finite() {
                return Err(DiodeBridgeError::NonFiniteInput);
            }
            let (yl, yr) = self.process_sample_stereo(l, r);
            out_l[i] = yl as f32;
            out_r[i] = yr as f32;
        }
        Ok(self.telemetry())
    }

    pub fn telemetry(&self) -> DiodeBridgeTelemetry {
        if self.processed_frames == 0 {
            let mut base = DiodeBridgeTelemetry::silent();
            base.effective_release_ms = self.config.release_ms;
            return base;
        }
        let fast_env_db = max_f64(self.env_l.fast_env_db, self.env_r.fast_env_db);
        let slow_env_db = max_f64(self.env_l.slow_env_db, self.env_r.slow_env_db);
        let program_charge = max_f64(self.env_l.program_charge, self.env_r.program_charge);
        let effective_release_ms = max_f64(
            self.env_l.effective_release_ms,
            self.env_r.effective_release_ms,
        );
        let diode_bias_ma = clamp_f64(
            MIN_BIAS_MA + (-self.last_gr_db / 24.0) * (MAX_BIAS_MA - MIN_BIAS_MA),
            MIN_BIAS_MA,
            MAX_BIAS_MA,
        );
        let drive_factor = clamp_f64((self.config.drive_db + 12.0) / 36.0, 0.0, 1.0);
        let gr_factor = clamp_f64(-self.last_gr_db / 24.0, 0.0, 1.0);
        let thd_estimate_pct = clamp_f64(
            0.08 + drive_factor * 0.65 + self.config.transformer_sat * 1.15 + gr_factor * 0.92,
            0.0,
            6.5,
        );
        DiodeBridgeTelemetry {
            gain_reduction_db: self.last_gr_db,
            peak_gain_reduction_db: self.peak_gr_db,
            input_peak_db: linear_to_db(self.input_peak_lin),
            output_peak_db: linear_to_db(self.output_peak_lin),
            effective_release_ms,
            fast_env_db,
            slow_env_db,
            program_charge,
            diode_bias_ma,
            thd_estimate_pct,
            processed_frames: self.processed_frames,
        }
    }
}

pub fn compute_gain_reduction_db(
    level_db: f64,
    threshold_db: f64,
    ratio: f64,
    knee_db: f64,
) -> f64 {
    if !level_db.is_finite()
        || !threshold_db.is_finite()
        || !ratio.is_finite()
        || !knee_db.is_finite()
    {
        return 0.0;
    }
    let safe_ratio = max_f64(ratio, 1.0);
    if safe_ratio <= 1.000_001 {
        return 0.0;
    }
    let half_knee = max_f64(knee_db, 0.0) * 0.5;
    let delta = level_db - threshold_db;
    let slope = (1.0 / safe_ratio) - 1.0;

    if half_knee <= 1.0e-6 {
        if delta <= 0.0 { 0.0 } else { slope * delta }
    } else if delta < -half_knee {
        0.0
    } else if delta <= half_knee {
        let u = delta + half_knee;
        slope * (u * u) / (2.0 * knee_db)
    } else {
        slope * delta
    }
}

pub fn diode_bridge_transfer(sample: f64, gr_db: f64, drive_db: f64) -> f64 {
    let x = clamp_f64(
        flush_denormal_f64(sample),
        -MAX_SAFE_SAMPLE,
        MAX_SAFE_SAMPLE,
    );
    let drive_norm = clamp_f64((drive_db + 12.0) / 36.0, 0.0, 1.0);
    let bias_norm = clamp_f64(-gr_db / 24.0, 0.0, 1.0);
    let color_depth = 0.08 + drive_norm * 0.28 + bias_norm * 0.14;
    let pre = x * (DIODE_THERMAL_SCALE * (0.68 + 0.32 * drive_norm));
    let sym = tanh_f64(pre) / tanh_f64(DIODE_THERMAL_SCALE * (0.68 + 0.32 * drive_norm));
    let asym_bias = DIODE_ASYM_FACTOR * (0.35 + drive_norm * 0.65) * bias_norm;
    let diode_shaped = sym + asym_bias * (sym * sym) * (1.0 - 0.5 * abs_f64(sym));
    let blended = x + (diode_shaped - x) * color_depth;
    flush_denormal_f64(clamp_f64(blended, -MAX_SAFE_SAMPLE, MAX_SAFE_SAMPLE))
}

fn transformer_saturate(sample: f64, flux_state: f64, amount: f64) -> (f64, f64) {
    let amt = clamp_f64(amount, 0.0, 1.0);
    if amt <= 1.0e-6 {
        return (sample, flush_denormal_f64(flux_state * 0.5));
    }
    let next_flux = flush_denormal_f64(flux_state * 0.86 + sample * 0.14);
    let drive = 1.0 + amt * 1.45;
    let shaped = tanh_f64((sample + next_flux * (0.12 * amt)) * drive) / tanh_f64(drive);
    let out = sample + (shaped - sample) * amt;
    (flush_denormal_f64(out), next_flux)
}

fn time_constant_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    let safe_ms = max_f64(time_ms, 0.05);
    let safe_sr = max_f64(sample_rate_hz, MIN_SAMPLE_RATE_HZ);
    let samples = safe_ms * 0.001 * safe_sr;
    exp_f64(-1.0 / samples)
}

fn in_range(value: f64, min_v: f64, max_v: f64) -> bool {
    value.is_finite() && value >= min_v && value <= max_v
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn min_f64(a: f64, b: f64) -> f64 {
    if a < b { a } else { b }
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn flush_denormal_f64(x: f64) -> f64 {
    if !x.is_finite() || abs_f64(x) < DENORMAL_FLOOR {
        0.0
    } else {
        x
    }
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { 1.0e34 } else { 0.0 };
    }
    if x > EXP_CLAMP_LIMIT {
        return exp_f64_unchecked(EXP_CLAMP_LIMIT);
    }
    if x < -EXP_CLAMP_LIMIT {
        return 0.0;
    }
    exp_f64_unchecked(x)
}

fn exp_f64_unchecked(x: f64) -> f64 {
    let kf = (x * INV_LN2 + if x >= 0.0 { 0.5 } else { -0.5 }) as i64;
    let r = x - (kf as f64) * LN2;
    let r2 = r * r;
    let p = 1.0
        + r
        + r2 * (0.5
            + r * (1.0 / 6.0
                + r * (1.0 / 24.0 + r * (1.0 / 120.0 + r * (1.0 / 720.0 + r * (1.0 / 5_040.0))))));
    let pow2 = if kf >= -1022 && kf <= 1023 {
        f64::from_bits(((kf + 1023) as u64) << 52)
    } else if kf < -1022 {
        0.0
    } else {
        f64::from_bits((2046_u64) << 52)
    };
    p * pow2
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return SILENCE_DB_FLOOR * DB_TO_LN;
    }
    let bits = x.to_bits();
    let exp_bits = ((bits >> 52) & 0x7ff) as i64;
    let mant_bits = bits & 0x000f_ffff_ffff_ffff;
    let mut k = exp_bits - 1023;
    let mut m = f64::from_bits((1023_u64 << 52) | mant_bits);
    if m < SQRT_HALF {
        m *= 2.0;
        k -= 1;
    }
    let u = (m - 1.0) / (m + 1.0);
    let u2 = u * u;
    let series = u
        * (1.0
            + u2 * (1.0 / 3.0
                + u2 * (1.0 / 5.0 + u2 * (1.0 / 7.0 + u2 * (1.0 / 9.0 + u2 * (1.0 / 11.0))))));
    2.0 * series + (k as f64) * LN2
}

fn tanh_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { 1.0 } else { -1.0 };
    }
    if x > TANH_SAT_LIMIT {
        return 1.0;
    }
    if x < -TANH_SAT_LIMIT {
        return -1.0;
    }
    let e2x = exp_f64(2.0 * x);
    (e2x - 1.0) / (e2x + 1.0)
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 0.0;
    }
    exp_f64(db * DB_TO_LN)
}

pub fn linear_to_db(linear: f64) -> f64 {
    let clamped = max_f64(abs_f64(flush_denormal_f64(linear)), SILENCE_LINEAR_FLOOR);
    max_f64(LN_TO_DB * ln_f64(clamped), SILENCE_DB_FLOOR)
}
