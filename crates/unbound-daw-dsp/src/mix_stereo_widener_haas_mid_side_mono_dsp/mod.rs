#![cfg_attr(not(test), no_std)]

use core::fmt;

const PI_F64: f64 = core::f64::consts::PI;
const TAU_F64: f64 = core::f64::consts::TAU;
const HALF_PI_F64: f64 = core::f64::consts::FRAC_PI_2;
const SQRT2_F64: f64 = core::f64::consts::SQRT_2;
const INV_SQRT2_F32: f32 = core::f32::consts::FRAC_1_SQRT_2;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_WIDTH: f32 = 0.0;
const MAX_WIDTH: f32 = 2.5;
const MIN_MONO_CUTOFF_HZ: f32 = 20.0;
const MAX_NYQUIST_RATIO: f32 = 0.45;
const MAX_HAAS_DELAY_MS: f32 = 35.0;
const MAX_HAAS_BUFFER_LEN: usize = 16_384;
const MIN_SMOOTHING_MS: f32 = 0.1;
const MAX_SMOOTHING_MS: f32 = 500.0;
const MIN_TRIM_DB: f32 = -24.0;
const MAX_TRIM_DB: f32 = 12.0;
const EPS_F64: f64 = 1.0e-18;
const EPS_F32: f32 = 1.0e-12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StereoWidenerError {
    InvalidSampleRate,
    InvalidWidth,
    InvalidMonoCutoff,
    InvalidHaasDelayMs,
    InvalidHaasMix,
    InvalidCorrelationThreshold,
    InvalidSmoothingMs,
    InvalidTrimDb,
    InvalidOutputLength,
    InvalidBufferSize,
    InvalidParameterValue,
}

impl StereoWidenerError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为正数且位于 8000 Hz 到 384000 Hz 之间",
            Self::InvalidWidth => "展宽系数必须位于 0.0 到 2.5 之间",
            Self::InvalidMonoCutoff => {
                "低频单声道保护截止频率必须位于 20 Hz 与奈奎斯特频率 0.45 倍之间"
            }
            Self::InvalidHaasDelayMs => "哈斯延迟时间必须位于 0.0 到 35.0 毫秒之间",
            Self::InvalidHaasMix => "哈斯混合比例必须位于 0.0 到 1.0 之间",
            Self::InvalidCorrelationThreshold => "相位相关性保护阈值必须位于 -1.0 到 1.0 之间",
            Self::InvalidSmoothingMs => "平滑或时间常数必须位于 0.1 到 500.0 毫秒之间",
            Self::InvalidTrimDb => "增益微调必须位于 -24.0 到 12.0 分贝之间",
            Self::InvalidOutputLength => "左右声道缓冲长度不一致",
            Self::InvalidBufferSize => "交错立体声缓冲长度必须为正偶数",
            Self::InvalidParameterValue => "参数值必须为有限实数",
        }
    }
}

impl fmt::Display for StereoWidenerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HaasDelayChannel {
    None,
    Left,
    Right,
}

impl HaasDelayChannel {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "禁用哈斯延迟",
            Self::Left => "延迟左声道",
            Self::Right => "延迟右声道",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoWidenerConfig {
    pub sample_rate_hz: f32,
    pub width: f32,
    pub mono_maker_enabled: bool,
    pub mono_maker_cutoff_hz: f32,
    pub haas_delay_ms: f32,
    pub haas_mix: f32,
    pub haas_channel: HaasDelayChannel,
    pub phase_guard_enabled: bool,
    pub correlation_threshold: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub correlation_window_ms: f32,
    pub param_smoothing_ms: f32,
    pub mid_gain_db: f32,
    pub side_trim_db: f32,
    pub output_trim_db: f32,
    pub bypass: bool,
}

impl Default for StereoWidenerConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            width: 1.0,
            mono_maker_enabled: true,
            mono_maker_cutoff_hz: 120.0,
            haas_delay_ms: 0.0,
            haas_mix: 0.0,
            haas_channel: HaasDelayChannel::Right,
            phase_guard_enabled: true,
            correlation_threshold: 0.0,
            attack_ms: 8.0,
            release_ms: 120.0,
            correlation_window_ms: 50.0,
            param_smoothing_ms: 10.0,
            mid_gain_db: 0.0,
            side_trim_db: 0.0,
            output_trim_db: 0.0,
            bypass: false,
        }
    }
}

impl StereoWidenerConfig {
    pub fn validate(&self) -> Result<(), StereoWidenerError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(StereoWidenerError::InvalidSampleRate);
        }
        if !self.width.is_finite() || self.width < MIN_WIDTH || self.width > MAX_WIDTH {
            return Err(StereoWidenerError::InvalidWidth);
        }
        let max_cutoff = self.sample_rate_hz * 0.5 * MAX_NYQUIST_RATIO * 2.0;
        if !self.mono_maker_cutoff_hz.is_finite()
            || self.mono_maker_cutoff_hz < MIN_MONO_CUTOFF_HZ
            || self.mono_maker_cutoff_hz > max_cutoff
        {
            return Err(StereoWidenerError::InvalidMonoCutoff);
        }
        if !self.haas_delay_ms.is_finite()
            || self.haas_delay_ms < 0.0
            || self.haas_delay_ms > MAX_HAAS_DELAY_MS
        {
            return Err(StereoWidenerError::InvalidHaasDelayMs);
        }
        if !self.haas_mix.is_finite() || self.haas_mix < 0.0 || self.haas_mix > 1.0 {
            return Err(StereoWidenerError::InvalidHaasMix);
        }
        if !self.correlation_threshold.is_finite()
            || self.correlation_threshold < -1.0
            || self.correlation_threshold > 1.0
        {
            return Err(StereoWidenerError::InvalidCorrelationThreshold);
        }
        validate_ms(self.attack_ms)?;
        validate_ms(self.release_ms)?;
        validate_ms(self.correlation_window_ms)?;
        validate_ms(self.param_smoothing_ms)?;
        validate_db(self.mid_gain_db)?;
        validate_db(self.side_trim_db)?;
        validate_db(self.output_trim_db)?;
        Ok(())
    }
}

fn validate_ms(value: f32) -> Result<(), StereoWidenerError> {
    if !value.is_finite() || value < MIN_SMOOTHING_MS || value > MAX_SMOOTHING_MS {
        return Err(StereoWidenerError::InvalidSmoothingMs);
    }
    Ok(())
}

fn validate_db(value: f32) -> Result<(), StereoWidenerError> {
    if !value.is_finite() || value < MIN_TRIM_DB || value > MAX_TRIM_DB {
        return Err(StereoWidenerError::InvalidTrimDb);
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct StereoWidenerTelemetry {
    pub input_correlation: f32,
    pub output_correlation: f32,
    pub applied_side_gain: f32,
    pub phase_guard_reduction: f32,
    pub phase_guard_active: bool,
    pub input_mid_rms: f32,
    pub input_side_rms: f32,
    pub output_mid_rms: f32,
    pub output_side_rms: f32,
    pub stereo_width_ratio: f32,
    pub low_band_side_energy: f32,
    pub mono_sum_loss_db: f32,
    pub peak_output: f32,
    pub processed_frames: u64,
    pub non_finite_sanitized_count: u64,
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
    fn unity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    fn butterworth_lowpass(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        let clamped = clamp_f64(cutoff_hz, 20.0, sample_rate_hz * 0.45);
        let w0 = TAU_F64 * clamped / sample_rate_hz;
        let cos_w0 = cos_f64(w0);
        let sin_w0 = sin_f64(w0);
        let alpha = sin_w0 / SQRT2_F64;
        let inv_a0 = 1.0 / (1.0 + alpha);
        let b1 = (1.0 - cos_w0) * inv_a0;
        let b0 = b1 * 0.5;
        Self {
            b0,
            b1,
            b2: b0,
            a1: (-2.0 * cos_w0) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn butterworth_highpass(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        let clamped = clamp_f64(cutoff_hz, 20.0, sample_rate_hz * 0.45);
        let w0 = TAU_F64 * clamped / sample_rate_hz;
        let cos_w0 = cos_f64(w0);
        let sin_w0 = sin_f64(w0);
        let alpha = sin_w0 / SQRT2_F64;
        let inv_a0 = 1.0 / (1.0 + alpha);
        let b0 = (1.0 + cos_w0) * 0.5 * inv_a0;
        let b1 = -(1.0 + cos_w0) * inv_a0;
        Self {
            b0,
            b1,
            b2: b0,
            a1: (-2.0 * cos_w0) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, input: f64, coeffs: BiquadCoeffs) -> f64 {
        let output = coeffs.b0 * input + self.z1;
        self.z1 = coeffs.b1 * input - coeffs.a1 * output + self.z2;
        self.z2 = coeffs.b2 * input - coeffs.a2 * output;
        output
    }
}

#[derive(Debug, Clone, Copy)]
struct LinkwitzRiley4 {
    lp_coeffs: BiquadCoeffs,
    hp_coeffs: BiquadCoeffs,
    lp1: BiquadState,
    lp2: BiquadState,
    hp1: BiquadState,
    hp2: BiquadState,
}

impl LinkwitzRiley4 {
    fn new(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        Self {
            lp_coeffs: BiquadCoeffs::butterworth_lowpass(sample_rate_hz, cutoff_hz),
            hp_coeffs: BiquadCoeffs::butterworth_highpass(sample_rate_hz, cutoff_hz),
            lp1: BiquadState::default(),
            lp2: BiquadState::default(),
            hp1: BiquadState::default(),
            hp2: BiquadState::default(),
        }
    }

    fn update(&mut self, sample_rate_hz: f64, cutoff_hz: f64) {
        self.lp_coeffs = BiquadCoeffs::butterworth_lowpass(sample_rate_hz, cutoff_hz);
        self.hp_coeffs = BiquadCoeffs::butterworth_highpass(sample_rate_hz, cutoff_hz);
    }

    fn reset(&mut self) {
        self.lp1.reset();
        self.lp2.reset();
        self.hp1.reset();
        self.hp2.reset();
    }

    fn split(&mut self, input: f64) -> (f64, f64) {
        let lp = self
            .lp2
            .process(self.lp1.process(input, self.lp_coeffs), self.lp_coeffs);
        let hp = self
            .hp2
            .process(self.hp1.process(input, self.hp_coeffs), self.hp_coeffs);
        (lp, hp)
    }
}

pub struct StereoWidenerDsp {
    config: StereoWidenerConfig,
    haas_buffer: [f32; MAX_HAAS_BUFFER_LEN],
    haas_write_idx: usize,
    mid_crossover: LinkwitzRiley4,
    side_crossover: LinkwitzRiley4,
    corr_coeff: f64,
    attack_coeff: f64,
    release_coeff: f64,
    smooth_coeff: f64,
    smoothed_width: f64,
    smoothed_haas_mix: f64,
    smoothed_haas_samples: f64,
    smoothed_mid_gain: f64,
    smoothed_side_trim: f64,
    smoothed_output_trim: f64,
    target_mid_gain: f64,
    target_side_trim: f64,
    target_output_trim: f64,
    phase_guard_scale: f64,
    in_ll: f64,
    in_rr: f64,
    in_lr: f64,
    in_mm: f64,
    in_ss: f64,
    in_ms: f64,
    out_ll: f64,
    out_rr: f64,
    out_lr: f64,
    out_mm: f64,
    out_ss: f64,
    low_side_energy: f64,
    peak_output: f32,
    processed_frames: u64,
    non_finite_sanitized_count: u64,
    last_applied_side_gain: f32,
    last_input_corr: f32,
    last_output_corr: f32,
}

impl StereoWidenerDsp {
    pub fn new(config: StereoWidenerConfig) -> Result<Self, StereoWidenerError> {
        config.validate()?;
        let sr = config.sample_rate_hz as f64;
        let cutoff = config.mono_maker_cutoff_hz as f64;
        let mid_gain = db_to_linear_f64(config.mid_gain_db as f64);
        let side_trim = db_to_linear_f64(config.side_trim_db as f64);
        let output_trim = db_to_linear_f64(config.output_trim_db as f64);
        let haas_samples = (config.haas_delay_ms as f64) * 0.001 * sr;
        let mut dsp = Self {
            config,
            haas_buffer: [0.0; MAX_HAAS_BUFFER_LEN],
            haas_write_idx: 0,
            mid_crossover: LinkwitzRiley4::new(sr, cutoff),
            side_crossover: LinkwitzRiley4::new(sr, cutoff),
            corr_coeff: one_pole_coeff(sr, config.correlation_window_ms as f64),
            attack_coeff: one_pole_coeff(sr, config.attack_ms as f64),
            release_coeff: one_pole_coeff(sr, config.release_ms as f64),
            smooth_coeff: one_pole_coeff(sr, config.param_smoothing_ms as f64),
            smoothed_width: config.width as f64,
            smoothed_haas_mix: config.haas_mix as f64,
            smoothed_haas_samples: haas_samples,
            smoothed_mid_gain: mid_gain,
            smoothed_side_trim: side_trim,
            smoothed_output_trim: output_trim,
            target_mid_gain: mid_gain,
            target_side_trim: side_trim,
            target_output_trim: output_trim,
            phase_guard_scale: 1.0,
            in_ll: 0.0,
            in_rr: 0.0,
            in_lr: 0.0,
            in_mm: 0.0,
            in_ss: 0.0,
            in_ms: 0.0,
            out_ll: 0.0,
            out_rr: 0.0,
            out_lr: 0.0,
            out_mm: 0.0,
            out_ss: 0.0,
            low_side_energy: 0.0,
            peak_output: 0.0,
            processed_frames: 0,
            non_finite_sanitized_count: 0,
            last_applied_side_gain: (config.width as f64 * side_trim) as f32,
            last_input_corr: 1.0,
            last_output_corr: 1.0,
        };
        dsp.mid_crossover.lp_coeffs = BiquadCoeffs::butterworth_lowpass(sr, cutoff);
        dsp.mid_crossover.hp_coeffs = BiquadCoeffs::butterworth_highpass(sr, cutoff);
        let _ = BiquadCoeffs::unity();
        Ok(dsp)
    }

    pub fn config(&self) -> &StereoWidenerConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: StereoWidenerConfig) -> Result<(), StereoWidenerError> {
        config.validate()?;
        let sr = config.sample_rate_hz as f64;
        let cutoff = config.mono_maker_cutoff_hz as f64;
        let sample_rate_changed = abs_f32(config.sample_rate_hz - self.config.sample_rate_hz) > 0.5;
        self.config = config;
        self.mid_crossover.update(sr, cutoff);
        self.side_crossover.update(sr, cutoff);
        self.corr_coeff = one_pole_coeff(sr, config.correlation_window_ms as f64);
        self.attack_coeff = one_pole_coeff(sr, config.attack_ms as f64);
        self.release_coeff = one_pole_coeff(sr, config.release_ms as f64);
        self.smooth_coeff = one_pole_coeff(sr, config.param_smoothing_ms as f64);
        self.target_mid_gain = db_to_linear_f64(config.mid_gain_db as f64);
        self.target_side_trim = db_to_linear_f64(config.side_trim_db as f64);
        self.target_output_trim = db_to_linear_f64(config.output_trim_db as f64);
        if sample_rate_changed {
            self.reset();
        }
        Ok(())
    }

    pub fn set_width(&mut self, width: f32) -> Result<(), StereoWidenerError> {
        if !width.is_finite() || width < MIN_WIDTH || width > MAX_WIDTH {
            return Err(StereoWidenerError::InvalidWidth);
        }
        self.config.width = width;
        Ok(())
    }

    pub fn set_mono_maker(
        &mut self,
        enabled: bool,
        cutoff_hz: f32,
    ) -> Result<(), StereoWidenerError> {
        let mut next = self.config;
        next.mono_maker_enabled = enabled;
        next.mono_maker_cutoff_hz = cutoff_hz;
        next.validate()?;
        self.config.mono_maker_enabled = enabled;
        self.config.mono_maker_cutoff_hz = cutoff_hz;
        let sr = self.config.sample_rate_hz as f64;
        self.mid_crossover.update(sr, cutoff_hz as f64);
        self.side_crossover.update(sr, cutoff_hz as f64);
        Ok(())
    }

    pub fn set_haas(
        &mut self,
        delay_ms: f32,
        mix: f32,
        channel: HaasDelayChannel,
    ) -> Result<(), StereoWidenerError> {
        let mut next = self.config;
        next.haas_delay_ms = delay_ms;
        next.haas_mix = mix;
        next.haas_channel = channel;
        next.validate()?;
        self.config.haas_delay_ms = delay_ms;
        self.config.haas_mix = mix;
        self.config.haas_channel = channel;
        Ok(())
    }

    pub fn set_phase_guard(
        &mut self,
        enabled: bool,
        threshold: f32,
    ) -> Result<(), StereoWidenerError> {
        if !threshold.is_finite() || threshold < -1.0 || threshold > 1.0 {
            return Err(StereoWidenerError::InvalidCorrelationThreshold);
        }
        self.config.phase_guard_enabled = enabled;
        self.config.correlation_threshold = threshold;
        Ok(())
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
    }

    pub fn reset(&mut self) {
        for slot in &mut self.haas_buffer {
            *slot = 0.0;
        }
        self.haas_write_idx = 0;
        self.mid_crossover.reset();
        self.side_crossover.reset();
        self.smoothed_width = self.config.width as f64;
        self.smoothed_haas_mix = self.config.haas_mix as f64;
        self.smoothed_haas_samples =
            (self.config.haas_delay_ms as f64) * 0.001 * (self.config.sample_rate_hz as f64);
        self.smoothed_mid_gain = self.target_mid_gain;
        self.smoothed_side_trim = self.target_side_trim;
        self.smoothed_output_trim = self.target_output_trim;
        self.phase_guard_scale = 1.0;
        self.in_ll = 0.0;
        self.in_rr = 0.0;
        self.in_lr = 0.0;
        self.in_mm = 0.0;
        self.in_ss = 0.0;
        self.in_ms = 0.0;
        self.out_ll = 0.0;
        self.out_rr = 0.0;
        self.out_lr = 0.0;
        self.out_mm = 0.0;
        self.out_ss = 0.0;
        self.low_side_energy = 0.0;
        self.peak_output = 0.0;
        self.processed_frames = 0;
        self.non_finite_sanitized_count = 0;
        self.last_applied_side_gain = (self.smoothed_width * self.smoothed_side_trim) as f32;
        self.last_input_corr = 1.0;
        self.last_output_corr = 1.0;
    }

    pub fn telemetry(&self) -> StereoWidenerTelemetry {
        let in_mid_rms = sqrt_f64(max_f64(self.in_mm, 0.0)) as f32;
        let in_side_rms = sqrt_f64(max_f64(self.in_ss, 0.0)) as f32;
        let out_mid_rms = sqrt_f64(max_f64(self.out_mm, 0.0)) as f32;
        let out_side_rms = sqrt_f64(max_f64(self.out_ss, 0.0)) as f32;
        let denom = out_mid_rms + out_side_rms + EPS_F32;
        let stereo_width_ratio = clamp_f32(out_side_rms / denom, 0.0, 1.0);
        let stereo_power = max_f64(0.5 * (self.out_ll + self.out_rr), 0.0);
        let mono_power = max_f64(self.out_mm * 0.5, 0.0);
        let mono_sum_loss_db = if stereo_power <= EPS_F64 {
            0.0
        } else {
            let ratio = max_f64(mono_power / stereo_power, 1.0e-12);
            (10.0 * ln_f64(ratio) / core::f64::consts::LN_10) as f32
        };
        let reduction = clamp_f32((1.0 - self.phase_guard_scale) as f32, 0.0, 1.0);
        StereoWidenerTelemetry {
            input_correlation: self.last_input_corr,
            output_correlation: self.last_output_corr,
            applied_side_gain: self.last_applied_side_gain,
            phase_guard_reduction: reduction,
            phase_guard_active: reduction > 1.0e-3,
            input_mid_rms: in_mid_rms,
            input_side_rms: in_side_rms,
            output_mid_rms: out_mid_rms,
            output_side_rms: out_side_rms,
            stereo_width_ratio,
            low_band_side_energy: sqrt_f64(max_f64(self.low_side_energy, 0.0)) as f32,
            mono_sum_loss_db,
            peak_output: self.peak_output,
            processed_frames: self.processed_frames,
            non_finite_sanitized_count: self.non_finite_sanitized_count,
        }
    }

    pub fn process_sample(&mut self, left_in: f32, right_in: f32) -> (f32, f32) {
        let mut l = left_in;
        let mut r = right_in;
        if !l.is_finite() {
            l = 0.0;
            self.non_finite_sanitized_count += 1;
        }
        if !r.is_finite() {
            r = 0.0;
            self.non_finite_sanitized_count += 1;
        }

        let sc = self.smooth_coeff;
        self.smoothed_width += (self.config.width as f64 - self.smoothed_width) * sc;
        self.smoothed_haas_mix += (self.config.haas_mix as f64 - self.smoothed_haas_mix) * sc;
        let target_haas_samples =
            (self.config.haas_delay_ms as f64) * 0.001 * (self.config.sample_rate_hz as f64);
        self.smoothed_haas_samples += (target_haas_samples - self.smoothed_haas_samples) * sc;
        self.smoothed_mid_gain += (self.target_mid_gain - self.smoothed_mid_gain) * sc;
        self.smoothed_side_trim += (self.target_side_trim - self.smoothed_side_trim) * sc;
        self.smoothed_output_trim += (self.target_output_trim - self.smoothed_output_trim) * sc;

        let l64 = l as f64;
        let r64 = r as f64;
        let mid_in = (l64 + r64) * (INV_SQRT2_F32 as f64);
        let side_in = (l64 - r64) * (INV_SQRT2_F32 as f64);
        let cc = self.corr_coeff;
        self.in_ll += (l64 * l64 - self.in_ll) * cc;
        self.in_rr += (r64 * r64 - self.in_rr) * cc;
        self.in_lr += (l64 * r64 - self.in_lr) * cc;
        self.in_mm += (mid_in * mid_in - self.in_mm) * cc;
        self.in_ss += (side_in * side_in - self.in_ss) * cc;
        self.in_ms += (mid_in * side_in - self.in_ms) * cc;
        self.last_input_corr = compute_correlation(self.in_ll, self.in_rr, self.in_lr) as f32;

        if self.config.bypass {
            self.out_ll += (l64 * l64 - self.out_ll) * cc;
            self.out_rr += (r64 * r64 - self.out_rr) * cc;
            self.out_lr += (l64 * r64 - self.out_lr) * cc;
            self.out_mm += (mid_in * mid_in - self.out_mm) * cc;
            self.out_ss += (side_in * side_in - self.out_ss) * cc;
            self.last_output_corr = self.last_input_corr;
            self.last_applied_side_gain = 1.0;
            let peak = max_f32(abs_f32(l), abs_f32(r));
            if peak > self.peak_output {
                self.peak_output = peak;
            }
            self.processed_frames += 1;
            return (l, r);
        }

        let (haas_l, haas_r) = self.apply_haas(l64, r64);

        let mid_pre = (haas_l + haas_r) * (INV_SQRT2_F32 as f64);
        let side_pre = (haas_l - haas_r) * (INV_SQRT2_F32 as f64);

        let (mid_low, mid_high) = self.mid_crossover.split(mid_pre);
        let (side_low, side_high) = self.side_crossover.split(side_pre);
        let mid_band_sum = mid_low + mid_high;
        let side_band_low = if self.config.mono_maker_enabled {
            0.0
        } else {
            side_low
        };
        let side_band_sum = side_band_low + side_high;
        self.low_side_energy += (side_band_low * side_band_low - self.low_side_energy) * cc;

        let desired_side_gain = self.smoothed_width * self.smoothed_side_trim;
        let target_guard = if self.config.phase_guard_enabled {
            let threshold = self.config.correlation_threshold as f64;
            compute_phase_guard_scale(
                self.in_mm,
                self.in_ss,
                self.in_ms,
                self.smoothed_mid_gain,
                desired_side_gain,
                threshold,
            )
        } else {
            1.0
        };

        let guard_coeff = if target_guard < self.phase_guard_scale {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.phase_guard_scale += (target_guard - self.phase_guard_scale) * guard_coeff;
        self.phase_guard_scale = clamp_f64(self.phase_guard_scale, 0.0, 1.0);

        let effective_side_gain = desired_side_gain * self.phase_guard_scale;
        let mid_out = mid_band_sum * self.smoothed_mid_gain;
        let side_out = side_band_sum * effective_side_gain;

        let out_l64 = (mid_out + side_out) * (INV_SQRT2_F32 as f64) * self.smoothed_output_trim;
        let out_r64 = (mid_out - side_out) * (INV_SQRT2_F32 as f64) * self.smoothed_output_trim;

        let out_l = if out_l64.is_finite() {
            out_l64 as f32
        } else {
            self.non_finite_sanitized_count += 1;
            0.0
        };
        let out_r = if out_r64.is_finite() {
            out_r64 as f32
        } else {
            self.non_finite_sanitized_count += 1;
            0.0
        };

        let ol = out_l as f64;
        let or = out_r as f64;
        let om = (ol + or) * (INV_SQRT2_F32 as f64);
        let os = (ol - or) * (INV_SQRT2_F32 as f64);
        self.out_ll += (ol * ol - self.out_ll) * cc;
        self.out_rr += (or * or - self.out_rr) * cc;
        self.out_lr += (ol * or - self.out_lr) * cc;
        self.out_mm += (om * om - self.out_mm) * cc;
        self.out_ss += (os * os - self.out_ss) * cc;
        self.last_output_corr = compute_correlation(self.out_ll, self.out_rr, self.out_lr) as f32;
        self.last_applied_side_gain = effective_side_gain as f32;

        let peak = max_f32(abs_f32(out_l), abs_f32(out_r));
        if peak > self.peak_output {
            self.peak_output = peak;
        }
        self.processed_frames += 1;
        (out_l, out_r)
    }

    pub fn process_stereo(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<StereoWidenerTelemetry, StereoWidenerError> {
        if left.len() != right.len() {
            return Err(StereoWidenerError::InvalidOutputLength);
        }
        for idx in 0..left.len() {
            let (out_l, out_r) = self.process_sample(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
        }
        Ok(self.telemetry())
    }

    pub fn process_interleaved(
        &mut self,
        buffer: &mut [f32],
    ) -> Result<StereoWidenerTelemetry, StereoWidenerError> {
        if buffer.is_empty() || !buffer.len().is_multiple_of(2) {
            return Err(StereoWidenerError::InvalidBufferSize);
        }
        let frames = buffer.len() / 2;
        for frame in 0..frames {
            let idx = frame * 2;
            let (out_l, out_r) = self.process_sample(buffer[idx], buffer[idx + 1]);
            buffer[idx] = out_l;
            buffer[idx + 1] = out_r;
        }
        Ok(self.telemetry())
    }

    fn apply_haas(&mut self, left: f64, right: f64) -> (f64, f64) {
        let dry_source = match self.config.haas_channel {
            HaasDelayChannel::None => {
                self.haas_buffer[self.haas_write_idx] = 0.0;
                self.haas_write_idx = (self.haas_write_idx + 1) % MAX_HAAS_BUFFER_LEN;
                return (left, right);
            }
            HaasDelayChannel::Left => left,
            HaasDelayChannel::Right => right,
        };

        self.haas_buffer[self.haas_write_idx] = dry_source as f32;
        let max_delay = (MAX_HAAS_BUFFER_LEN - 2) as f64;
        let delay_samples = clamp_f64(self.smoothed_haas_samples, 0.0, max_delay);
        let wet = if delay_samples <= 1.0e-6 {
            dry_source
        } else {
            let whole = delay_samples as usize;
            let frac = delay_samples - (whole as f64);
            let idx0 = (self.haas_write_idx + MAX_HAAS_BUFFER_LEN - whole) % MAX_HAAS_BUFFER_LEN;
            let idx1 = (idx0 + MAX_HAAS_BUFFER_LEN - 1) % MAX_HAAS_BUFFER_LEN;
            let s0 = self.haas_buffer[idx0] as f64;
            let s1 = self.haas_buffer[idx1] as f64;
            s0 + (s1 - s0) * frac
        };
        self.haas_write_idx = (self.haas_write_idx + 1) % MAX_HAAS_BUFFER_LEN;

        let mix = clamp_f64(self.smoothed_haas_mix, 0.0, 1.0);
        let blended = dry_source * (1.0 - mix) + wet * mix;
        match self.config.haas_channel {
            HaasDelayChannel::None => (left, right),
            HaasDelayChannel::Left => (blended, right),
            HaasDelayChannel::Right => (left, blended),
        }
    }
}

fn compute_correlation(ll: f64, rr: f64, lr: f64) -> f64 {
    let denom = sqrt_f64(max_f64(ll, 0.0) * max_f64(rr, 0.0));
    if denom <= EPS_F64 {
        return 1.0;
    }
    clamp_f64(lr / denom, -1.0, 1.0)
}

fn compute_phase_guard_scale(
    mm: f64,
    ss: f64,
    ms: f64,
    mid_gain: f64,
    desired_side_gain: f64,
    threshold: f64,
) -> f64 {
    let m_pow = max_f64(mm, 0.0) * mid_gain * mid_gain;
    let s_pow = max_f64(ss, 0.0) * desired_side_gain * desired_side_gain;
    if s_pow <= EPS_F64 {
        return 1.0;
    }
    if m_pow <= EPS_F64 {
        return 0.0;
    }
    let ms_scaled = ms * mid_gain * desired_side_gain;
    let corr_at_one = predicted_corr(m_pow, s_pow, ms_scaled, 1.0);
    if corr_at_one >= threshold {
        return 1.0;
    }
    if threshold >= 1.0 - 1.0e-6 {
        return 0.0;
    }
    let mut lo = 0.0;
    let mut hi = 1.0;
    for _ in 0..14 {
        let mid = 0.5 * (lo + hi);
        if predicted_corr(m_pow, s_pow, ms_scaled, mid) >= threshold {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    clamp_f64(lo, 0.0, 1.0)
}

fn predicted_corr(m_pow: f64, s_pow: f64, ms_scaled: f64, scale: f64) -> f64 {
    let g2 = scale * scale;
    let ll = m_pow + 2.0 * scale * ms_scaled + g2 * s_pow;
    let rr = m_pow - 2.0 * scale * ms_scaled + g2 * s_pow;
    let lr = m_pow - g2 * s_pow;
    compute_correlation(ll, rr, lr)
}

fn one_pole_coeff(sample_rate_hz: f64, time_ms: f64) -> f64 {
    let samples = max_f64(sample_rate_hz * time_ms * 0.001, 1.0);
    clamp_f64(1.0 - exp_f64(-1.0 / samples), 0.0, 1.0)
}

fn db_to_linear_f64(db: f64) -> f64 {
    exp_f64(db * core::f64::consts::LN_10 / 20.0)
}

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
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

fn max_f32(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    min_f64(max_f64(x, lo), hi)
}

fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut guess = if x >= 1.0 { x * 0.5 } else { 1.0 };
    for _ in 0..24 {
        let next = 0.5 * (guess + x / guess);
        if abs_f64(next - guess) <= 1.0e-15 * max_f64(1.0, next) {
            return next;
        }
        guess = next;
    }
    guess
}

fn reduce_angle(x: f64) -> f64 {
    let k = (x / TAU_F64) as i64;
    let mut r = x - (k as f64) * TAU_F64;
    while r > PI_F64 {
        r -= TAU_F64;
    }
    while r < -PI_F64 {
        r += TAU_F64;
    }
    r
}

fn sin_f64(x: f64) -> f64 {
    let mut r = reduce_angle(x);
    if r > HALF_PI_F64 {
        r = PI_F64 - r;
    } else if r < -HALF_PI_F64 {
        r = -PI_F64 - r;
    }
    let x2 = r * r;
    let mut term = r;
    let mut sum = r;
    let mut idx = 1usize;
    while idx <= 10 {
        let d1 = (2 * idx) as f64;
        let d2 = (2 * idx + 1) as f64;
        term *= -x2 / (d1 * d2);
        sum += term;
        idx += 1;
    }
    sum
}

fn cos_f64(x: f64) -> f64 {
    sin_f64(x + HALF_PI_F64)
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let clamped = clamp_f64(x, -80.0, 80.0);
    let mut n = 0usize;
    let mut y = clamped;
    while abs_f64(y) > 0.25 && n < 12 {
        y *= 0.5;
        n += 1;
    }
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut idx = 1usize;
    while idx <= 16 {
        term *= y / (idx as f64);
        sum += term;
        idx += 1;
    }
    let mut result = sum;
    for _ in 0..n {
        result *= result;
    }
    result
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return -80.0;
    }
    let mut v = x;
    let mut exp_two = 0i32;
    while v >= 2.0 {
        v *= 0.5;
        exp_two += 1;
    }
    while v < 0.5 {
        v *= 2.0;
        exp_two -= 1;
    }
    let z = (v - 1.0) / (v + 1.0);
    let z2 = z * z;
    let mut term = z;
    let mut sum = z;
    let mut idx = 1usize;
    while idx <= 20 {
        term *= z2;
        sum += term / ((2 * idx + 1) as f64);
        idx += 1;
    }
    2.0 * sum + (exp_two as f64) * core::f64::consts::LN_2
}

#[cfg(test)]
mod tests;
