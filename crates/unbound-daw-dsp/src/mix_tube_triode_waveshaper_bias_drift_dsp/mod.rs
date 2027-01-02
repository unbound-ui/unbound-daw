#![cfg_attr(not(test), no_std)]

use core::fmt;

const MIN_SAMPLE_RATE: f64 = 8_000.0;
const MAX_SAMPLE_RATE: f64 = 384_000.0;
const MIN_DRIVE_DB: f64 = -24.0;
const MAX_DRIVE_DB: f64 = 36.0;
const MIN_TRIM_DB: f64 = -36.0;
const MAX_TRIM_DB: f64 = 24.0;
const MIN_GRID_BIAS: f64 = -1.5;
const MAX_GRID_BIAS: f64 = 1.5;
const MIN_CATHODE_ATTACK_MS: f64 = 0.2;
const MAX_CATHODE_ATTACK_MS: f64 = 250.0;
const MIN_CATHODE_RELEASE_MS: f64 = 5.0;
const MAX_CATHODE_RELEASE_MS: f64 = 2_500.0;
const MIN_THERMAL_RATE_HZ: f64 = 0.01;
const MAX_THERMAL_RATE_HZ: f64 = 12.0;
const MIN_MILLER_CUTOFF_HZ: f64 = 1_500.0;
const MAX_MILLER_CUTOFF_HZ: f64 = 120_000.0;
const MIN_DC_BLOCK_HZ: f64 = 2.0;
const MAX_DC_BLOCK_HZ: f64 = 120.0;
const DENORMAL_FLOOR: f64 = 1.0e-18;
const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const LN_2: f64 = core::f64::consts::LN_2;
const INV_LN_2: f64 = core::f64::consts::LOG2_E;
const LN_10_OVER_20: f64 = 0.115_129_254_649_702_29;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriodeModel {
    Triode12Ax7,
    Triode12Au7,
    Triode6Sn7,
    TriodeEf86,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BiasDriftMode {
    Static,
    CathodeSelfBias,
    ThermalDrift,
    Hybrid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OversamplingRatio {
    X1,
    X2,
    X4,
    X8,
}

impl OversamplingRatio {
    pub fn factor(self) -> usize {
        match self {
            Self::X1 => 1,
            Self::X2 => 2,
            Self::X4 => 4,
            Self::X8 => 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriodeDspError {
    InvalidSampleRate,
    InvalidDriveDb,
    InvalidOutputTrimDb,
    InvalidGridBias,
    InvalidAsymmetry,
    InvalidBiasDriftDepth,
    InvalidCathodeAttackMs,
    InvalidCathodeReleaseMs,
    InvalidThermalRateHz,
    InvalidThermalDepth,
    InvalidSagAmount,
    InvalidMillerCutoffHz,
    InvalidDcBlockHz,
    InvalidMix,
    InvalidStereoLink,
    BufferLengthMismatch,
    OddInterleavedLength,
    NonFiniteParameter,
}

impl TriodeDspError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率超出支持范围（8000 Hz 至 384000 Hz）",
            Self::InvalidDriveDb => "输入驱动增益超出支持范围（-24 dB 至 36 dB）",
            Self::InvalidOutputTrimDb => "输出微调增益超出支持范围（-36 dB 至 24 dB）",
            Self::InvalidGridBias => "栅极偏置超出支持范围（-1.5 至 1.5）",
            Self::InvalidAsymmetry => "非对称系数超出支持范围（-1.0 至 1.0）",
            Self::InvalidBiasDriftDepth => "偏置漂移深度超出支持范围（0.0 至 1.0）",
            Self::InvalidCathodeAttackMs => "阴极自偏置启动时间超出支持范围（0.2 ms 至 250 ms）",
            Self::InvalidCathodeReleaseMs => "阴极自偏置释放时间超出支持范围（5 ms 至 2500 ms）",
            Self::InvalidThermalRateHz => "热漂移频率超出支持范围（0.01 Hz 至 12 Hz）",
            Self::InvalidThermalDepth => "热漂移深度超出支持范围（0.0 至 1.0）",
            Self::InvalidSagAmount => "电源下陷强度超出支持范围（0.0 至 1.0）",
            Self::InvalidMillerCutoffHz => "米勒低通截止频率超出支持范围（1500 Hz 至 120000 Hz）",
            Self::InvalidDcBlockHz => "直流阻断截止频率超出支持范围（2 Hz 至 120 Hz）",
            Self::InvalidMix => "干湿混合比超出支持范围（0.0 至 1.0）",
            Self::InvalidStereoLink => "立体声联动比超出支持范围（0.0 至 1.0）",
            Self::BufferLengthMismatch => "输入与输出缓冲区长度不一致",
            Self::OddInterleavedLength => "交错立体声缓冲区长度必须为偶数",
            Self::NonFiniteParameter => "配置参数包含非有限浮点数",
        }
    }
}

impl fmt::Display for TriodeDspError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct ModelProfile {
    gain_scale: f64,
    pos_ceil: f64,
    neg_ceil: f64,
    grid_knee: f64,
    asymmetry_base: f64,
    degeneration: f64,
    miller_scale: f64,
}

impl TriodeModel {
    fn profile(self) -> ModelProfile {
        match self {
            Self::Triode12Ax7 => ModelProfile {
                gain_scale: 1.45,
                pos_ceil: 0.92,
                neg_ceil: 1.18,
                grid_knee: 0.35,
                asymmetry_base: 0.24,
                degeneration: 0.28,
                miller_scale: 0.85,
            },
            Self::Triode12Au7 => ModelProfile {
                gain_scale: 1.05,
                pos_ceil: 1.15,
                neg_ceil: 1.25,
                grid_knee: 0.55,
                asymmetry_base: 0.14,
                degeneration: 0.18,
                miller_scale: 1.10,
            },
            Self::Triode6Sn7 => ModelProfile {
                gain_scale: 1.22,
                pos_ceil: 1.04,
                neg_ceil: 1.32,
                grid_knee: 0.44,
                asymmetry_base: 0.20,
                degeneration: 0.22,
                miller_scale: 0.96,
            },
            Self::TriodeEf86 => ModelProfile {
                gain_scale: 1.68,
                pos_ceil: 0.86,
                neg_ceil: 0.98,
                grid_knee: 0.28,
                asymmetry_base: 0.12,
                degeneration: 0.34,
                miller_scale: 0.78,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TriodeWaveshaperConfig {
    pub sample_rate: f64,
    pub model: TriodeModel,
    pub drift_mode: BiasDriftMode,
    pub oversampling: OversamplingRatio,
    pub drive_db: f64,
    pub output_trim_db: f64,
    pub grid_bias: f64,
    pub asymmetry: f64,
    pub bias_drift_depth: f64,
    pub cathode_attack_ms: f64,
    pub cathode_release_ms: f64,
    pub thermal_rate_hz: f64,
    pub thermal_depth: f64,
    pub sag_amount: f64,
    pub miller_cutoff_hz: f64,
    pub dc_block_hz: f64,
    pub mix: f64,
    pub stereo_link: f64,
    pub auto_gain: bool,
    pub soft_bypass: bool,
}

impl Default for TriodeWaveshaperConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            model: TriodeModel::Triode12Ax7,
            drift_mode: BiasDriftMode::Hybrid,
            oversampling: OversamplingRatio::X4,
            drive_db: 6.0,
            output_trim_db: 0.0,
            grid_bias: -0.10,
            asymmetry: 0.18,
            bias_drift_depth: 0.35,
            cathode_attack_ms: 4.5,
            cathode_release_ms: 140.0,
            thermal_rate_hz: 0.35,
            thermal_depth: 0.20,
            sag_amount: 0.25,
            miller_cutoff_hz: 24_000.0,
            dc_block_hz: 15.0,
            mix: 1.0,
            stereo_link: 0.75,
            auto_gain: true,
            soft_bypass: false,
        }
    }
}

impl TriodeWaveshaperConfig {
    pub fn warm_mastering(sample_rate: f64) -> Self {
        Self {
            sample_rate,
            model: TriodeModel::Triode6Sn7,
            drift_mode: BiasDriftMode::CathodeSelfBias,
            oversampling: OversamplingRatio::X4,
            drive_db: 3.0,
            output_trim_db: 0.0,
            grid_bias: -0.06,
            asymmetry: 0.12,
            bias_drift_depth: 0.20,
            cathode_attack_ms: 8.0,
            cathode_release_ms: 220.0,
            thermal_rate_hz: 0.20,
            thermal_depth: 0.10,
            sag_amount: 0.12,
            miller_cutoff_hz: 32_000.0,
            dc_block_hz: 10.0,
            mix: 0.65,
            stereo_link: 1.0,
            auto_gain: true,
            soft_bypass: false,
        }
    }

    pub fn vocal_presence(sample_rate: f64) -> Self {
        Self {
            sample_rate,
            model: TriodeModel::Triode12Ax7,
            drift_mode: BiasDriftMode::Hybrid,
            oversampling: OversamplingRatio::X4,
            drive_db: 9.0,
            output_trim_db: -1.5,
            grid_bias: -0.14,
            asymmetry: 0.26,
            bias_drift_depth: 0.42,
            cathode_attack_ms: 3.0,
            cathode_release_ms: 110.0,
            thermal_rate_hz: 0.45,
            thermal_depth: 0.18,
            sag_amount: 0.28,
            miller_cutoff_hz: 20_000.0,
            dc_block_hz: 22.0,
            mix: 0.85,
            stereo_link: 0.5,
            auto_gain: true,
            soft_bypass: false,
        }
    }

    pub fn aggressive_drive(sample_rate: f64) -> Self {
        Self {
            sample_rate,
            model: TriodeModel::TriodeEf86,
            drift_mode: BiasDriftMode::Hybrid,
            oversampling: OversamplingRatio::X8,
            drive_db: 18.0,
            output_trim_db: -4.0,
            grid_bias: -0.22,
            asymmetry: 0.38,
            bias_drift_depth: 0.65,
            cathode_attack_ms: 1.5,
            cathode_release_ms: 85.0,
            thermal_rate_hz: 0.80,
            thermal_depth: 0.35,
            sag_amount: 0.55,
            miller_cutoff_hz: 16_000.0,
            dc_block_hz: 28.0,
            mix: 1.0,
            stereo_link: 0.8,
            auto_gain: true,
            soft_bypass: false,
        }
    }

    pub fn validate(&self) -> Result<(), TriodeDspError> {
        let fields = [
            self.sample_rate,
            self.drive_db,
            self.output_trim_db,
            self.grid_bias,
            self.asymmetry,
            self.bias_drift_depth,
            self.cathode_attack_ms,
            self.cathode_release_ms,
            self.thermal_rate_hz,
            self.thermal_depth,
            self.sag_amount,
            self.miller_cutoff_hz,
            self.dc_block_hz,
            self.mix,
            self.stereo_link,
        ];
        for v in fields {
            if !v.is_finite() {
                return Err(TriodeDspError::NonFiniteParameter);
            }
        }
        if self.sample_rate < MIN_SAMPLE_RATE || self.sample_rate > MAX_SAMPLE_RATE {
            return Err(TriodeDspError::InvalidSampleRate);
        }
        if self.drive_db < MIN_DRIVE_DB || self.drive_db > MAX_DRIVE_DB {
            return Err(TriodeDspError::InvalidDriveDb);
        }
        if self.output_trim_db < MIN_TRIM_DB || self.output_trim_db > MAX_TRIM_DB {
            return Err(TriodeDspError::InvalidOutputTrimDb);
        }
        if self.grid_bias < MIN_GRID_BIAS || self.grid_bias > MAX_GRID_BIAS {
            return Err(TriodeDspError::InvalidGridBias);
        }
        if self.asymmetry < -1.0 || self.asymmetry > 1.0 {
            return Err(TriodeDspError::InvalidAsymmetry);
        }
        if self.bias_drift_depth < 0.0 || self.bias_drift_depth > 1.0 {
            return Err(TriodeDspError::InvalidBiasDriftDepth);
        }
        if self.cathode_attack_ms < MIN_CATHODE_ATTACK_MS
            || self.cathode_attack_ms > MAX_CATHODE_ATTACK_MS
        {
            return Err(TriodeDspError::InvalidCathodeAttackMs);
        }
        if self.cathode_release_ms < MIN_CATHODE_RELEASE_MS
            || self.cathode_release_ms > MAX_CATHODE_RELEASE_MS
        {
            return Err(TriodeDspError::InvalidCathodeReleaseMs);
        }
        if self.thermal_rate_hz < MIN_THERMAL_RATE_HZ || self.thermal_rate_hz > MAX_THERMAL_RATE_HZ
        {
            return Err(TriodeDspError::InvalidThermalRateHz);
        }
        if self.thermal_depth < 0.0 || self.thermal_depth > 1.0 {
            return Err(TriodeDspError::InvalidThermalDepth);
        }
        if self.sag_amount < 0.0 || self.sag_amount > 1.0 {
            return Err(TriodeDspError::InvalidSagAmount);
        }
        if self.miller_cutoff_hz < MIN_MILLER_CUTOFF_HZ
            || self.miller_cutoff_hz > MAX_MILLER_CUTOFF_HZ
        {
            return Err(TriodeDspError::InvalidMillerCutoffHz);
        }
        if self.dc_block_hz < MIN_DC_BLOCK_HZ || self.dc_block_hz > MAX_DC_BLOCK_HZ {
            return Err(TriodeDspError::InvalidDcBlockHz);
        }
        if self.mix < 0.0 || self.mix > 1.0 {
            return Err(TriodeDspError::InvalidMix);
        }
        if self.stereo_link < 0.0 || self.stereo_link > 1.0 {
            return Err(TriodeDspError::InvalidStereoLink);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TriodeTelemetry {
    pub peak_in: f64,
    pub peak_out: f64,
    pub bias_shift_last: f64,
    pub bias_shift_avg: f64,
    pub sag_voltage_drop: f64,
    pub dc_offset_est: f64,
    pub processed_frames: u64,
    pub saturated_samples: u64,
    pub active_model: TriodeModel,
}

#[derive(Debug, Clone, Copy)]
struct ChannelState {
    cathode_env: f64,
    thermal_phase: f64,
    thermal_state: f64,
    sag_env: f64,
    miller_state: f64,
    dc_prev_in: f64,
    dc_prev_out: f64,
    upsample_hist: [f64; 4],
    downsample_lpf: f64,
    downsample_lpf_2: f64,
}

impl ChannelState {
    fn new(initial_phase: f64) -> Self {
        Self {
            cathode_env: 0.0,
            thermal_phase: initial_phase,
            thermal_state: 0.0,
            sag_env: 0.0,
            miller_state: 0.0,
            dc_prev_in: 0.0,
            dc_prev_out: 0.0,
            upsample_hist: [0.0; 4],
            downsample_lpf: 0.0,
            downsample_lpf_2: 0.0,
        }
    }

    fn reset(&mut self, initial_phase: f64) {
        *self = Self::new(initial_phase);
    }
}

#[derive(Debug, Clone)]
pub struct TriodeWaveshaperBiasDriftProcessor {
    config: TriodeWaveshaperConfig,
    profile: ModelProfile,
    drive_lin: f64,
    trim_lin: f64,
    auto_gain_comp: f64,
    cathode_atk_coeff: f64,
    cathode_rel_coeff: f64,
    thermal_phase_inc: f64,
    sag_atk_coeff: f64,
    sag_rel_coeff: f64,
    miller_alpha: f64,
    dc_r: f64,
    down_alpha: f64,
    left: ChannelState,
    right: ChannelState,
    peak_in: f64,
    peak_out: f64,
    bias_shift_last: f64,
    bias_shift_accum: f64,
    sag_drop_last: f64,
    dc_offset_est: f64,
    processed_frames: u64,
    saturated_samples: u64,
    bypass_blend: f64,
}

impl TriodeWaveshaperBiasDriftProcessor {
    pub fn new(config: TriodeWaveshaperConfig) -> Result<Self, TriodeDspError> {
        config.validate()?;
        let mut proc = Self {
            config,
            profile: config.model.profile(),
            drive_lin: 1.0,
            trim_lin: 1.0,
            auto_gain_comp: 1.0,
            cathode_atk_coeff: 0.0,
            cathode_rel_coeff: 0.0,
            thermal_phase_inc: 0.0,
            sag_atk_coeff: 0.0,
            sag_rel_coeff: 0.0,
            miller_alpha: 1.0,
            dc_r: 0.995,
            down_alpha: 0.5,
            left: ChannelState::new(0.0),
            right: ChannelState::new(0.41),
            peak_in: 0.0,
            peak_out: 0.0,
            bias_shift_last: 0.0,
            bias_shift_accum: 0.0,
            sag_drop_last: 0.0,
            dc_offset_est: 0.0,
            processed_frames: 0,
            saturated_samples: 0,
            bypass_blend: if config.soft_bypass { 0.0 } else { 1.0 },
        };
        proc.recompute_coefficients();
        Ok(proc)
    }

    pub fn config(&self) -> &TriodeWaveshaperConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: TriodeWaveshaperConfig) -> Result<(), TriodeDspError> {
        config.validate()?;
        self.config = config;
        self.recompute_coefficients();
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left.reset(0.0);
        self.right.reset(0.41);
        self.bypass_blend = if self.config.soft_bypass { 0.0 } else { 1.0 };
        self.reset_telemetry();
    }

    pub fn reset_telemetry(&mut self) {
        self.peak_in = 0.0;
        self.peak_out = 0.0;
        self.bias_shift_last = 0.0;
        self.bias_shift_accum = 0.0;
        self.sag_drop_last = 0.0;
        self.dc_offset_est = 0.0;
        self.processed_frames = 0;
        self.saturated_samples = 0;
    }

    pub fn telemetry(&self) -> TriodeTelemetry {
        let bias_shift_avg = if self.processed_frames > 0 {
            self.bias_shift_accum / (self.processed_frames as f64)
        } else {
            0.0
        };
        TriodeTelemetry {
            peak_in: self.peak_in,
            peak_out: self.peak_out,
            bias_shift_last: self.bias_shift_last,
            bias_shift_avg,
            sag_voltage_drop: self.sag_drop_last,
            dc_offset_est: self.dc_offset_est,
            processed_frames: self.processed_frames,
            saturated_samples: self.saturated_samples,
            active_model: self.config.model,
        }
    }

    pub fn static_transfer(&self, input: f64, effective_bias: f64, sag_scale: f64) -> f64 {
        let x = sanitize(input);
        let p = self.profile;
        let sag = clamp_f64(sag_scale, 0.35, 1.0);
        let asym = clamp_f64(p.asymmetry_base + self.config.asymmetry, -0.95, 0.95);
        let driven = x * self.drive_lin * p.gain_scale;
        let shifted = driven + effective_bias;
        let conduction_excess = shifted - p.grid_knee;
        let grid_compressed = if conduction_excess > 0.0 {
            shifted - 0.38 * conduction_excess * (1.0 - exp_f64(-conduction_excess * 1.35))
        } else {
            shifted
        };
        let pos_c = p.pos_ceil * sag;
        let neg_c = p.neg_ceil * sag;
        let curve = if grid_compressed >= 0.0 {
            let k = (1.0 + 0.35 * max_f64(asym, 0.0)) / max_f64(pos_c, 0.1);
            let raw = pos_c * tanh_f64(grid_compressed * k);
            raw / (1.0 + p.degeneration * abs_f64(raw))
        } else {
            let k = (1.0 + 0.35 * max_f64(-asym, 0.0)) / max_f64(neg_c, 0.1);
            let soft_asym = 1.0 + 0.22 * asym;
            let raw = -neg_c * tanh_f64(-grid_compressed * k * soft_asym);
            raw / (1.0 + 0.65 * p.degeneration * abs_f64(raw))
        };
        let zero_ref = self.zero_bias_offset(effective_bias, sag);
        sanitize((curve - zero_ref) * self.auto_gain_comp)
    }

    pub fn harmonic_asymmetry_probe(&self, amplitude: f64) -> (f64, f64) {
        let a = clamp_f64(abs_f64(sanitize(amplitude)), 0.01, 2.0);
        let pos = self.static_transfer(a, self.config.grid_bias, 1.0);
        let neg = self.static_transfer(-a, self.config.grid_bias, 1.0);
        let even_proxy = abs_f64(pos + neg) * 0.5;
        let odd_proxy = abs_f64(pos - neg) * 0.5;
        (even_proxy, odd_proxy)
    }

    pub fn process_sample_mono(&mut self, input: f64) -> f64 {
        let clean = sanitize(input);
        let abs_in = abs_f64(clean);
        if abs_in > self.peak_in {
            self.peak_in = abs_in;
        }
        let target_blend = if self.config.soft_bypass { 0.0 } else { 1.0 };
        self.bypass_blend = self.bypass_blend + (target_blend - self.bypass_blend) * 0.01;
        let env_in = abs_in * self.drive_lin;
        let (bias_shift, sag_scale) = Self::update_drift_state(
            &self.config,
            self.cathode_atk_coeff,
            self.cathode_rel_coeff,
            self.thermal_phase_inc,
            self.sag_atk_coeff,
            self.sag_rel_coeff,
            &mut self.left,
            env_in,
        );
        let wet = self.process_channel_sample(clean, bias_shift, sag_scale, true);
        let blended = clean * (1.0 - self.config.mix) + wet * self.config.mix;
        let out = sanitize(
            (clean * (1.0 - self.bypass_blend) + blended * self.bypass_blend) * self.trim_lin,
        );
        self.record_telemetry(out, bias_shift, 1.0 - sag_scale, self.left.dc_prev_out, 1);
        out
    }

    pub fn process_sample_stereo(&mut self, left: f64, right: f64) -> (f64, f64) {
        let clean_l = sanitize(left);
        let clean_r = sanitize(right);
        let peak_in_pair = max_f64(abs_f64(clean_l), abs_f64(clean_r));
        if peak_in_pair > self.peak_in {
            self.peak_in = peak_in_pair;
        }
        let target_blend = if self.config.soft_bypass { 0.0 } else { 1.0 };
        self.bypass_blend = self.bypass_blend + (target_blend - self.bypass_blend) * 0.01;
        let raw_l = abs_f64(clean_l) * self.drive_lin;
        let raw_r = abs_f64(clean_r) * self.drive_lin;
        let linked = max_f64(raw_l, raw_r);
        let link = self.config.stereo_link;
        let env_l = raw_l * (1.0 - link) + linked * link;
        let env_r = raw_r * (1.0 - link) + linked * link;
        let (bias_l, sag_l) = Self::update_drift_state(
            &self.config,
            self.cathode_atk_coeff,
            self.cathode_rel_coeff,
            self.thermal_phase_inc,
            self.sag_atk_coeff,
            self.sag_rel_coeff,
            &mut self.left,
            env_l,
        );
        let (bias_r, sag_r) = Self::update_drift_state(
            &self.config,
            self.cathode_atk_coeff,
            self.cathode_rel_coeff,
            self.thermal_phase_inc,
            self.sag_atk_coeff,
            self.sag_rel_coeff,
            &mut self.right,
            env_r,
        );
        let wet_l = self.process_channel_sample(clean_l, bias_l, sag_l, true);
        let wet_r = self.process_channel_sample(clean_r, bias_r, sag_r, false);
        let mix = self.config.mix;
        let blend = self.bypass_blend;
        let trim = self.trim_lin;
        let out_l = sanitize(
            (clean_l * (1.0 - blend) + (clean_l * (1.0 - mix) + wet_l * mix) * blend) * trim,
        );
        let out_r = sanitize(
            (clean_r * (1.0 - blend) + (clean_r * (1.0 - mix) + wet_r * mix) * blend) * trim,
        );
        let peak_out_pair = max_f64(abs_f64(out_l), abs_f64(out_r));
        let avg_bias = (bias_l + bias_r) * 0.5;
        let avg_sag_drop = ((1.0 - sag_l) + (1.0 - sag_r)) * 0.5;
        let avg_dc = (self.left.dc_prev_out + self.right.dc_prev_out) * 0.5;
        self.record_telemetry(peak_out_pair, avg_bias, avg_sag_drop, avg_dc, 1);
        (out_l, out_r)
    }

    pub fn process_buffer_mono(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<usize, TriodeDspError> {
        if input.len() != output.len() {
            return Err(TriodeDspError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < input.len() {
            output[i] = self.process_sample_mono(input[i]);
            i += 1;
        }
        Ok(input.len())
    }

    pub fn process_buffer_stereo(
        &mut self,
        left_in: &[f64],
        right_in: &[f64],
        left_out: &mut [f64],
        right_out: &mut [f64],
    ) -> Result<usize, TriodeDspError> {
        let n = left_in.len();
        if right_in.len() != n || left_out.len() != n || right_out.len() != n {
            return Err(TriodeDspError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < n {
            let (ol, or) = self.process_sample_stereo(left_in[i], right_in[i]);
            left_out[i] = ol;
            right_out[i] = or;
            i += 1;
        }
        Ok(n)
    }

    pub fn process_buffer_f32_stereo(
        &mut self,
        left_in: &[f32],
        right_in: &[f32],
        left_out: &mut [f32],
        right_out: &mut [f32],
    ) -> Result<usize, TriodeDspError> {
        let n = left_in.len();
        if right_in.len() != n || left_out.len() != n || right_out.len() != n {
            return Err(TriodeDspError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < n {
            let (ol, or) = self.process_sample_stereo(left_in[i] as f64, right_in[i] as f64);
            left_out[i] = ol as f32;
            right_out[i] = or as f32;
            i += 1;
        }
        Ok(n)
    }

    pub fn process_interleaved_stereo(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<usize, TriodeDspError> {
        if input.len() != output.len() {
            return Err(TriodeDspError::BufferLengthMismatch);
        }
        if !input.len().is_multiple_of(2) {
            return Err(TriodeDspError::OddInterleavedLength);
        }
        let mut i = 0;
        while i < input.len() {
            let (ol, or) = self.process_sample_stereo(input[i], input[i + 1]);
            output[i] = ol;
            output[i + 1] = or;
            i += 2;
        }
        Ok(input.len() / 2)
    }

    fn recompute_coefficients(&mut self) {
        self.profile = self.config.model.profile();
        self.drive_lin = db_to_lin(self.config.drive_db);
        self.trim_lin = db_to_lin(self.config.output_trim_db);
        if self.config.auto_gain {
            let raw_gain = max_f64(self.drive_lin * self.profile.gain_scale, 0.25);
            self.auto_gain_comp = clamp_f64(1.0 / sqrt_f64(raw_gain), 0.12, 2.5);
        } else {
            self.auto_gain_comp = 1.0;
        }
        let sr = self.config.sample_rate;
        self.cathode_atk_coeff = time_coeff(self.config.cathode_attack_ms * 0.001, sr);
        self.cathode_rel_coeff = time_coeff(self.config.cathode_release_ms * 0.001, sr);
        self.thermal_phase_inc = TAU * self.config.thermal_rate_hz / sr;
        self.sag_atk_coeff = time_coeff(0.012, sr);
        self.sag_rel_coeff = time_coeff(0.280, sr);
        let os_sr = sr * (self.config.oversampling.factor() as f64);
        let miller_fc = clamp_f64(
            self.config.miller_cutoff_hz * self.profile.miller_scale,
            500.0,
            os_sr * 0.45,
        );
        self.miller_alpha = clamp_f64(1.0 - exp_f64(-TAU * miller_fc / os_sr), 0.02, 1.0);
        let dc_fc = clamp_f64(self.config.dc_block_hz, MIN_DC_BLOCK_HZ, sr * 0.1);
        self.dc_r = clamp_f64(exp_f64(-TAU * dc_fc / sr), 0.90, 0.9999);
        self.down_alpha = clamp_f64(1.0 - exp_f64(-TAU * (sr * 0.42) / os_sr), 0.05, 1.0);
    }

    fn zero_bias_offset(&self, effective_bias: f64, sag: f64) -> f64 {
        let p = self.profile;
        let asym = clamp_f64(p.asymmetry_base + self.config.asymmetry, -0.95, 0.95);
        let conduction_excess = effective_bias - p.grid_knee;
        let grid_compressed = if conduction_excess > 0.0 {
            effective_bias - 0.38 * conduction_excess * (1.0 - exp_f64(-conduction_excess * 1.35))
        } else {
            effective_bias
        };
        let pos_c = p.pos_ceil * sag;
        let neg_c = p.neg_ceil * sag;
        if grid_compressed >= 0.0 {
            let k = (1.0 + 0.35 * max_f64(asym, 0.0)) / max_f64(pos_c, 0.1);
            let raw = pos_c * tanh_f64(grid_compressed * k);
            raw / (1.0 + p.degeneration * abs_f64(raw))
        } else {
            let k = (1.0 + 0.35 * max_f64(-asym, 0.0)) / max_f64(neg_c, 0.1);
            let soft_asym = 1.0 + 0.22 * asym;
            let raw = -neg_c * tanh_f64(-grid_compressed * k * soft_asym);
            raw / (1.0 + 0.65 * p.degeneration * abs_f64(raw))
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn update_drift_state(
        config: &TriodeWaveshaperConfig,
        atk_coeff: f64,
        rel_coeff: f64,
        thermal_inc: f64,
        sag_atk: f64,
        sag_rel: f64,
        ch: &mut ChannelState,
        env_in: f64,
    ) -> (f64, f64) {
        let c_coeff = if env_in > ch.cathode_env {
            atk_coeff
        } else {
            rel_coeff
        };
        ch.cathode_env = flush_denormal(ch.cathode_env * c_coeff + env_in * (1.0 - c_coeff));

        ch.thermal_phase += thermal_inc;
        if ch.thermal_phase >= TAU {
            ch.thermal_phase -= TAU;
        }
        let lfo = 0.65 * sin_f64(ch.thermal_phase) + 0.35 * cos_f64(ch.thermal_phase * 2.13 + 0.7);
        ch.thermal_state = flush_denormal(ch.thermal_state * 0.992 + lfo * 0.008);

        let s_coeff = if env_in > ch.sag_env {
            sag_atk
        } else {
            sag_rel
        };
        ch.sag_env = flush_denormal(ch.sag_env * s_coeff + env_in * (1.0 - s_coeff));
        let sag_drop = clamp_f64(ch.sag_env * config.sag_amount * 0.22, 0.0, 0.45);
        let sag_scale = 1.0 - sag_drop;

        let cathode_shift = -ch.cathode_env * config.bias_drift_depth * 0.24;
        let thermal_shift = ch.thermal_state * config.thermal_depth * 0.16;
        let dynamic_shift = match config.drift_mode {
            BiasDriftMode::Static => 0.0,
            BiasDriftMode::CathodeSelfBias => cathode_shift,
            BiasDriftMode::ThermalDrift => thermal_shift,
            BiasDriftMode::Hybrid => cathode_shift + thermal_shift,
        };
        let effective_bias = clamp_f64(config.grid_bias + dynamic_shift, -1.5, 1.5);
        (effective_bias, sag_scale)
    }

    fn process_channel_sample(
        &mut self,
        input: f64,
        effective_bias: f64,
        sag_scale: f64,
        is_left: bool,
    ) -> f64 {
        let os_factor = self.config.oversampling.factor();
        let miller_alpha = self.miller_alpha;
        let down_alpha = self.down_alpha;
        let dc_r = self.dc_r;

        let (h0, h1, h2, h3) = if is_left {
            let h = &mut self.left.upsample_hist;
            h[0] = h[1];
            h[1] = h[2];
            h[2] = h[3];
            h[3] = input;
            (h[0], h[1], h[2], h[3])
        } else {
            let h = &mut self.right.upsample_hist;
            h[0] = h[1];
            h[1] = h[2];
            h[2] = h[3];
            h[3] = input;
            (h[0], h[1], h[2], h[3])
        };

        let mut miller_state = if is_left {
            self.left.miller_state
        } else {
            self.right.miller_state
        };
        let mut lpf1 = if is_left {
            self.left.downsample_lpf
        } else {
            self.right.downsample_lpf
        };
        let mut lpf2 = if is_left {
            self.left.downsample_lpf_2
        } else {
            self.right.downsample_lpf_2
        };

        let mut last = 0.0;
        let mut step = 0;
        while step < os_factor {
            let t = ((step + 1) as f64) / (os_factor as f64);
            let up_sample = if os_factor == 1 {
                input
            } else {
                hermite4(h0, h1, h2, h3, t)
            };
            let shaped = self.static_transfer(up_sample, effective_bias, sag_scale);
            miller_state = flush_denormal(miller_state + miller_alpha * (shaped - miller_state));
            lpf1 = flush_denormal(lpf1 + down_alpha * (miller_state - lpf1));
            lpf2 = flush_denormal(lpf2 + down_alpha * (lpf1 - lpf2));
            last = if os_factor == 1 { miller_state } else { lpf2 };
            step += 1;
        }

        let ch = if is_left {
            &mut self.left
        } else {
            &mut self.right
        };
        ch.miller_state = miller_state;
        ch.downsample_lpf = lpf1;
        ch.downsample_lpf_2 = lpf2;

        let dc_out = flush_denormal(last - ch.dc_prev_in + dc_r * ch.dc_prev_out);
        ch.dc_prev_in = last;
        ch.dc_prev_out = dc_out;
        sanitize(dc_out)
    }

    fn record_telemetry(
        &mut self,
        out_abs: f64,
        bias_shift: f64,
        sag_drop: f64,
        dc_est: f64,
        frames: u64,
    ) {
        let a = abs_f64(out_abs);
        if a > self.peak_out {
            self.peak_out = a;
        }
        if a >= 0.85 {
            self.saturated_samples += 1;
        }
        self.bias_shift_last = bias_shift;
        self.bias_shift_accum += bias_shift;
        self.sag_drop_last = sag_drop;
        self.dc_offset_est = self.dc_offset_est * 0.995 + dc_est * 0.005;
        self.processed_frames += frames;
    }
}

fn sanitize(x: f64) -> f64 {
    if x.is_finite() {
        flush_denormal(x)
    } else {
        0.0
    }
}

fn flush_denormal(x: f64) -> f64 {
    if abs_f64(x) < DENORMAL_FLOOR { 0.0 } else { x }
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
    min_f64(max_f64(x, lo), hi)
}

fn floor_f64(x: f64) -> f64 {
    let t = x as i64;
    let tf = t as f64;
    if tf > x { tf - 1.0 } else { tf }
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut g = if x > 1.0 { x * 0.5 } else { 1.0 };
    let mut i = 0;
    while i < 12 {
        let next = 0.5 * (g + x / g);
        if abs_f64(next - g) <= 1.0e-12 * max_f64(1.0, next) {
            return next;
        }
        g = next;
        i += 1;
    }
    g
}

fn exp_f64(x: f64) -> f64 {
    if x < -40.0 {
        return 0.0;
    }
    if x > 40.0 {
        return 2.353_852_668_370_2e17;
    }
    let k_float = floor_f64(x * INV_LN_2);
    let k = k_float as i32;
    let r = x - k_float * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 12 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let pow2 = if k >= 0 {
        let mut p = 1.0;
        let mut i = 0;
        while i < k {
            p *= 2.0;
            i += 1;
        }
        p
    } else {
        let mut p = 1.0;
        let mut i = 0;
        while i < -k {
            p *= 0.5;
            i += 1;
        }
        p
    };
    sum * pow2
}

fn tanh_f64(x: f64) -> f64 {
    if x > 18.0 {
        return 1.0;
    }
    if x < -18.0 {
        return -1.0;
    }
    let e2x = exp_f64(2.0 * x);
    (e2x - 1.0) / (e2x + 1.0)
}

fn sin_f64(x: f64) -> f64 {
    let mut a = x;
    let turns = floor_f64(a / TAU);
    a -= turns * TAU;
    if a > PI {
        a -= TAU;
    }
    let a2 = a * a;
    let mut term = a;
    let mut sum = a;
    let mut n = 1;
    while n <= 7 {
        let d = (2 * n) as f64;
        term *= -a2 / (d * (d + 1.0));
        sum += term;
        n += 1;
    }
    sum
}

fn cos_f64(x: f64) -> f64 {
    sin_f64(x + PI * 0.5)
}

fn db_to_lin(db: f64) -> f64 {
    exp_f64(db * LN_10_OVER_20)
}

fn time_coeff(seconds: f64, sample_rate: f64) -> f64 {
    if seconds <= 0.0 || sample_rate <= 0.0 {
        return 0.0;
    }
    exp_f64(-1.0 / (seconds * sample_rate))
}

fn hermite4(y0: f64, y1: f64, y2: f64, y3: f64, t: f64) -> f64 {
    let c0 = y1;
    let c1 = 0.5 * (y2 - y0);
    let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
    let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
    ((c3 * t + c2) * t + c1) * t + c0
}

#[cfg(test)]
mod tests;
