#![cfg_attr(not(test), no_std)]

use core::fmt;

#[cfg(test)]
mod tests;

const INV_SQRT2: f64 = 0.7071067811865476;
const SQRT2: f64 = 1.4142135623730951;
const PI: f64 = 3.141592653589793;
const HALF_PI: f64 = 1.5707963267948966;
const QUARTER_PI: f64 = 0.7853981633974483;
const TWO_PI: f64 = 6.283185307179586;
const LN_2: f64 = 0.6931471805599453;
const LN_10_DIV_20: f64 = 0.11512925464970229;
const DENORMAL_FLOOR: f64 = 1.0e-30;
const POWER_EPS: f64 = 1.0e-18;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_WIDTH_PERCENT: f64 = 0.0;
const MAX_WIDTH_PERCENT: f64 = 200.0;
const MIN_PAN_BALANCE: f64 = -1.0;
const MAX_PAN_BALANCE: f64 = 1.0;
const MIN_BASS_MONO_FREQ_HZ: f64 = 20.0;
const MAX_BASS_MONO_FREQ_HZ: f64 = 500.0;
const MIN_SMOOTHING_MS: f64 = 0.1;
const MAX_SMOOTHING_MS: f64 = 500.0;
const MIN_CORRELATION_WINDOW_MS: f64 = 5.0;
const MAX_CORRELATION_WINDOW_MS: f64 = 2_000.0;
const MIN_PROTECTION_THRESHOLD: f64 = -1.0;
const MAX_PROTECTION_THRESHOLD: f64 = 0.5;
const MIN_PROTECTION_FLOOR: f64 = 0.0;
const MAX_PROTECTION_FLOOR: f64 = 1.0;
const MIN_PROTECTION_TIME_MS: f64 = 1.0;
const MAX_PROTECTION_TIME_MS: f64 = 2_000.0;
const MIN_GAIN_DB: f64 = -24.0;
const MAX_GAIN_DB: f64 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MsWidthShaperError {
    InvalidSampleRate,
    InvalidWidthPercent,
    InvalidPanBalance,
    InvalidBassMonoFreq,
    InvalidSmoothingMs,
    InvalidCorrelationWindowMs,
    InvalidProtectionThreshold,
    InvalidProtectionFloor,
    InvalidProtectionTimeMs,
    InvalidGainDb,
    BufferLengthMismatch,
    NonFiniteSampleDetected,
}

impl MsWidthShaperError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限值且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidWidthPercent => "立体声宽度必须为有限值且位于 0.0% 至 200.0% 之间",
            Self::InvalidPanBalance => "声像平衡必须为有限值且位于 -1.0 至 1.0 之间",
            Self::InvalidBassMonoFreq => {
                "低频单声道分频点必须位于 20.0 Hz 至 500.0 Hz 之间且低于奈奎斯特频率的 45%"
            }
            Self::InvalidSmoothingMs => "参数平滑时间必须为有限值且位于 0.1 毫秒至 500.0 毫秒之间",
            Self::InvalidCorrelationWindowMs => {
                "相位相关性计量窗口必须为有限值且位于 5.0 毫秒至 2000.0 毫秒之间"
            }
            Self::InvalidProtectionThreshold => {
                "相位保护触发阈值必须为有限值且位于 -1.0 至 0.5 之间"
            }
            Self::InvalidProtectionFloor => {
                "相位保护最小宽度比例必须为有限值且位于 0.0 至 1.0 之间"
            }
            Self::InvalidProtectionTimeMs => {
                "相位保护起控与释放时间必须为有限值且位于 1.0 毫秒至 2000.0 毫秒之间"
            }
            Self::InvalidGainDb => "中侧与输出增益微调必须为有限值且位于 -24.0 dB 至 12.0 dB 之间",
            Self::BufferLengthMismatch => "左右声道输入缓冲区长度不一致",
            Self::NonFiniteSampleDetected => "检测到非有限音频采样值（NaN 或无穷大）",
        }
    }
}

impl fmt::Display for MsWidthShaperError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BassMonoSlope {
    Order12DbPerOct,
    Order24DbPerOct,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhaseGuardStatus {
    Normal,
    Caution,
    ActiveNarrowing,
    MonoCollapsed,
}

impl PhaseGuardStatus {
    pub fn description(self) -> &'static str {
        match self {
            Self::Normal => "相位健康",
            Self::Caution => "相位相关性偏低",
            Self::ActiveNarrowing => "负相关自动收窄保护已触发",
            Self::MonoCollapsed => "严重反相已强制单声道收束",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StereoMsWidthConfig {
    pub sample_rate_hz: f64,
    pub width_percent: f64,
    pub pan_balance: f64,
    pub bass_mono_enabled: bool,
    pub bass_mono_freq_hz: f64,
    pub bass_mono_slope: BassMonoSlope,
    pub smoothing_ms: f64,
    pub correlation_window_ms: f64,
    pub phase_protection_enabled: bool,
    pub phase_protection_threshold: f64,
    pub phase_protection_min_width_ratio: f64,
    pub phase_protection_attack_ms: f64,
    pub phase_protection_release_ms: f64,
    pub mid_gain_db: f64,
    pub side_gain_db: f64,
    pub output_trim_db: f64,
    pub bypass: bool,
}

impl Default for StereoMsWidthConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            width_percent: 100.0,
            pan_balance: 0.0,
            bass_mono_enabled: true,
            bass_mono_freq_hz: 120.0,
            bass_mono_slope: BassMonoSlope::Order24DbPerOct,
            smoothing_ms: 15.0,
            correlation_window_ms: 100.0,
            phase_protection_enabled: true,
            phase_protection_threshold: 0.0,
            phase_protection_min_width_ratio: 0.0,
            phase_protection_attack_ms: 10.0,
            phase_protection_release_ms: 150.0,
            mid_gain_db: 0.0,
            side_gain_db: 0.0,
            output_trim_db: 0.0,
            bypass: false,
        }
    }
}

impl StereoMsWidthConfig {
    pub fn validate(&self) -> Result<(), MsWidthShaperError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(MsWidthShaperError::InvalidSampleRate);
        }
        if !self.width_percent.is_finite()
            || self.width_percent < MIN_WIDTH_PERCENT
            || self.width_percent > MAX_WIDTH_PERCENT
        {
            return Err(MsWidthShaperError::InvalidWidthPercent);
        }
        if !self.pan_balance.is_finite()
            || self.pan_balance < MIN_PAN_BALANCE
            || self.pan_balance > MAX_PAN_BALANCE
        {
            return Err(MsWidthShaperError::InvalidPanBalance);
        }
        let max_allowed_freq = (self.sample_rate_hz * 0.225).min(MAX_BASS_MONO_FREQ_HZ);
        if !self.bass_mono_freq_hz.is_finite()
            || self.bass_mono_freq_hz < MIN_BASS_MONO_FREQ_HZ
            || self.bass_mono_freq_hz > max_allowed_freq
        {
            return Err(MsWidthShaperError::InvalidBassMonoFreq);
        }
        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < MIN_SMOOTHING_MS
            || self.smoothing_ms > MAX_SMOOTHING_MS
        {
            return Err(MsWidthShaperError::InvalidSmoothingMs);
        }
        if !self.correlation_window_ms.is_finite()
            || self.correlation_window_ms < MIN_CORRELATION_WINDOW_MS
            || self.correlation_window_ms > MAX_CORRELATION_WINDOW_MS
        {
            return Err(MsWidthShaperError::InvalidCorrelationWindowMs);
        }
        if !self.phase_protection_threshold.is_finite()
            || self.phase_protection_threshold < MIN_PROTECTION_THRESHOLD
            || self.phase_protection_threshold > MAX_PROTECTION_THRESHOLD
        {
            return Err(MsWidthShaperError::InvalidProtectionThreshold);
        }
        if !self.phase_protection_min_width_ratio.is_finite()
            || self.phase_protection_min_width_ratio < MIN_PROTECTION_FLOOR
            || self.phase_protection_min_width_ratio > MAX_PROTECTION_FLOOR
        {
            return Err(MsWidthShaperError::InvalidProtectionFloor);
        }
        if !self.phase_protection_attack_ms.is_finite()
            || self.phase_protection_attack_ms < MIN_PROTECTION_TIME_MS
            || self.phase_protection_attack_ms > MAX_PROTECTION_TIME_MS
            || !self.phase_protection_release_ms.is_finite()
            || self.phase_protection_release_ms < MIN_PROTECTION_TIME_MS
            || self.phase_protection_release_ms > MAX_PROTECTION_TIME_MS
        {
            return Err(MsWidthShaperError::InvalidProtectionTimeMs);
        }
        if !self.mid_gain_db.is_finite()
            || self.mid_gain_db < MIN_GAIN_DB
            || self.mid_gain_db > MAX_GAIN_DB
            || !self.side_gain_db.is_finite()
            || self.side_gain_db < MIN_GAIN_DB
            || self.side_gain_db > MAX_GAIN_DB
            || !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_GAIN_DB
            || self.output_trim_db > MAX_GAIN_DB
        {
            return Err(MsWidthShaperError::InvalidGainDb);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StereoMsTelemetry {
    pub input_correlation: f64,
    pub output_correlation: f64,
    pub effective_width_percent: f64,
    pub protection_gain_scale: f64,
    pub mid_rms: f64,
    pub side_rms: f64,
    pub bass_mono_side_rms: f64,
    pub guard_status: PhaseGuardStatus,
    pub processed_frames: u64,
    pub protection_active_frames: u64,
}

impl Default for StereoMsTelemetry {
    fn default() -> Self {
        Self {
            input_correlation: 1.0,
            output_correlation: 1.0,
            effective_width_percent: 100.0,
            protection_gain_scale: 1.0,
            mid_rms: 0.0,
            side_rms: 0.0,
            bass_mono_side_rms: 0.0,
            guard_status: PhaseGuardStatus::Normal,
            processed_frames: 0,
            protection_active_frames: 0,
        }
    }
}

pub fn encode_ms_equal_power(left: f64, right: f64) -> (f64, f64) {
    let mid = (left + right) * INV_SQRT2;
    let side = (left - right) * INV_SQRT2;
    (mid, side)
}

pub fn decode_ms_equal_power(mid: f64, side: f64) -> (f64, f64) {
    let left = (mid + side) * INV_SQRT2;
    let right = (mid - side) * INV_SQRT2;
    (left, right)
}

pub fn equal_power_pan_gains(pan_balance: f64) -> (f64, f64) {
    let clamped = pan_balance.clamp(MIN_PAN_BALANCE, MAX_PAN_BALANCE);
    let angle = (clamped + 1.0) * QUARTER_PI;
    let (sin_a, cos_a) = sin_cos_f64(angle);
    (cos_a * SQRT2, sin_a * SQRT2)
}

#[derive(Clone, Copy, Debug)]
struct BiquadHighPass {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl BiquadHighPass {
    fn new(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let mut filter = Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        };
        filter.update_coefficients(cutoff_hz, sample_rate_hz);
        filter
    }

    fn update_coefficients(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        let omega = TWO_PI * cutoff_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * INV_SQRT2);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let one_plus_cos = 1.0 + cos_w;
        self.b0 = (one_plus_cos * 0.5) * inv_a0;
        self.b1 = -one_plus_cos * inv_a0;
        self.b2 = (one_plus_cos * 0.5) * inv_a0;
        self.a1 = (-2.0 * cos_w) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let y = self.b0 * input + self.z1;
        let next_z1 = self.b1 * input - self.a1 * y + self.z2;
        let next_z2 = self.b2 * input - self.a2 * y;
        self.z1 = flush_denormal(next_z1);
        self.z2 = flush_denormal(next_z2);
        flush_denormal(y)
    }
}

#[derive(Clone, Copy, Debug)]
struct OnePoleSmoother {
    current: f64,
    target: f64,
    alpha: f64,
}

impl OnePoleSmoother {
    fn new(initial: f64, alpha: f64) -> Self {
        Self {
            current: initial,
            target: initial,
            alpha,
        }
    }

    fn set_target(&mut self, target: f64) {
        self.target = target;
    }

    fn set_alpha(&mut self, alpha: f64) {
        self.alpha = alpha;
    }

    fn snap(&mut self, value: f64) {
        self.current = value;
        self.target = value;
    }

    fn next(&mut self) -> f64 {
        self.current += self.alpha * (self.target - self.current);
        if abs_f64(self.target - self.current) < 1.0e-12 {
            self.current = self.target;
        }
        self.current
    }
}

#[derive(Clone, Copy, Debug)]
struct PearsonCorrelationMeter {
    alpha: f64,
    cov_lr: f64,
    pow_l: f64,
    pow_r: f64,
}

impl PearsonCorrelationMeter {
    fn new(alpha: f64) -> Self {
        Self {
            alpha,
            cov_lr: 0.0,
            pow_l: 0.0,
            pow_r: 0.0,
        }
    }

    fn set_alpha(&mut self, alpha: f64) {
        self.alpha = alpha;
    }

    fn reset(&mut self) {
        self.cov_lr = 0.0;
        self.pow_l = 0.0;
        self.pow_r = 0.0;
    }

    fn update(&mut self, left: f64, right: f64) -> f64 {
        let a = self.alpha;
        let one_minus_a = 1.0 - a;
        self.cov_lr = flush_denormal(one_minus_a * self.cov_lr + a * (left * right));
        self.pow_l = flush_denormal(one_minus_a * self.pow_l + a * (left * left));
        self.pow_r = flush_denormal(one_minus_a * self.pow_r + a * (right * right));
        self.current()
    }

    fn current(&self) -> f64 {
        let denom_sq = self.pow_l * self.pow_r;
        if denom_sq <= POWER_EPS {
            return 1.0;
        }
        let denom = sqrt_f64(denom_sq);
        if denom <= POWER_EPS {
            return 1.0;
        }
        (self.cov_lr / denom).clamp(-1.0, 1.0)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct StereoMsWidthShaperDsp {
    config: StereoMsWidthConfig,
    side_hpf_stage1: BiquadHighPass,
    side_hpf_stage2: BiquadHighPass,
    width_smoother: OnePoleSmoother,
    pan_smoother: OnePoleSmoother,
    mid_gain_smoother: OnePoleSmoother,
    side_gain_smoother: OnePoleSmoother,
    output_trim_smoother: OnePoleSmoother,
    input_corr_meter: PearsonCorrelationMeter,
    candidate_corr_meter: PearsonCorrelationMeter,
    output_corr_meter: PearsonCorrelationMeter,
    protection_attack_alpha: f64,
    protection_release_alpha: f64,
    protection_gain_scale: f64,
    rms_alpha: f64,
    mid_pow_ewma: f64,
    side_pow_ewma: f64,
    bass_mono_side_pow_ewma: f64,
    telemetry: StereoMsTelemetry,
}

impl StereoMsWidthShaperDsp {
    pub fn new(config: StereoMsWidthConfig) -> Result<Self, MsWidthShaperError> {
        config.validate()?;
        let smooth_alpha = time_constant_alpha(config.smoothing_ms, config.sample_rate_hz);
        let corr_alpha = time_constant_alpha(config.correlation_window_ms, config.sample_rate_hz);
        let attack_alpha =
            time_constant_alpha(config.phase_protection_attack_ms, config.sample_rate_hz);
        let release_alpha =
            time_constant_alpha(config.phase_protection_release_ms, config.sample_rate_hz);
        let width_ratio = config.width_percent * 0.01;
        let mid_gain = db_to_linear(config.mid_gain_db);
        let side_gain = db_to_linear(config.side_gain_db);
        let trim_gain = db_to_linear(config.output_trim_db);
        let mut telemetry = StereoMsTelemetry::default();
        telemetry.effective_width_percent = config.width_percent;

        Ok(Self {
            config,
            side_hpf_stage1: BiquadHighPass::new(config.bass_mono_freq_hz, config.sample_rate_hz),
            side_hpf_stage2: BiquadHighPass::new(config.bass_mono_freq_hz, config.sample_rate_hz),
            width_smoother: OnePoleSmoother::new(width_ratio, smooth_alpha),
            pan_smoother: OnePoleSmoother::new(config.pan_balance, smooth_alpha),
            mid_gain_smoother: OnePoleSmoother::new(mid_gain, smooth_alpha),
            side_gain_smoother: OnePoleSmoother::new(side_gain, smooth_alpha),
            output_trim_smoother: OnePoleSmoother::new(trim_gain, smooth_alpha),
            input_corr_meter: PearsonCorrelationMeter::new(corr_alpha),
            candidate_corr_meter: PearsonCorrelationMeter::new(corr_alpha),
            output_corr_meter: PearsonCorrelationMeter::new(corr_alpha),
            protection_attack_alpha: attack_alpha,
            protection_release_alpha: release_alpha,
            protection_gain_scale: 1.0,
            rms_alpha: corr_alpha,
            mid_pow_ewma: 0.0,
            side_pow_ewma: 0.0,
            bass_mono_side_pow_ewma: 0.0,
            telemetry,
        })
    }

    pub fn config(&self) -> StereoMsWidthConfig {
        self.config
    }

    pub fn telemetry(&self) -> StereoMsTelemetry {
        self.telemetry
    }

    pub fn update_config(&mut self, config: StereoMsWidthConfig) -> Result<(), MsWidthShaperError> {
        config.validate()?;
        let smooth_alpha = time_constant_alpha(config.smoothing_ms, config.sample_rate_hz);
        let corr_alpha = time_constant_alpha(config.correlation_window_ms, config.sample_rate_hz);
        self.protection_attack_alpha =
            time_constant_alpha(config.phase_protection_attack_ms, config.sample_rate_hz);
        self.protection_release_alpha =
            time_constant_alpha(config.phase_protection_release_ms, config.sample_rate_hz);

        self.side_hpf_stage1
            .update_coefficients(config.bass_mono_freq_hz, config.sample_rate_hz);
        self.side_hpf_stage2
            .update_coefficients(config.bass_mono_freq_hz, config.sample_rate_hz);

        self.width_smoother.set_alpha(smooth_alpha);
        self.width_smoother.set_target(config.width_percent * 0.01);
        self.pan_smoother.set_alpha(smooth_alpha);
        self.pan_smoother.set_target(config.pan_balance);
        self.mid_gain_smoother.set_alpha(smooth_alpha);
        self.mid_gain_smoother
            .set_target(db_to_linear(config.mid_gain_db));
        self.side_gain_smoother.set_alpha(smooth_alpha);
        self.side_gain_smoother
            .set_target(db_to_linear(config.side_gain_db));
        self.output_trim_smoother.set_alpha(smooth_alpha);
        self.output_trim_smoother
            .set_target(db_to_linear(config.output_trim_db));

        self.input_corr_meter.set_alpha(corr_alpha);
        self.candidate_corr_meter.set_alpha(corr_alpha);
        self.output_corr_meter.set_alpha(corr_alpha);
        self.rms_alpha = corr_alpha;
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.side_hpf_stage1.reset();
        self.side_hpf_stage2.reset();
        self.width_smoother.snap(self.config.width_percent * 0.01);
        self.pan_smoother.snap(self.config.pan_balance);
        self.mid_gain_smoother
            .snap(db_to_linear(self.config.mid_gain_db));
        self.side_gain_smoother
            .snap(db_to_linear(self.config.side_gain_db));
        self.output_trim_smoother
            .snap(db_to_linear(self.config.output_trim_db));
        self.input_corr_meter.reset();
        self.candidate_corr_meter.reset();
        self.output_corr_meter.reset();
        self.protection_gain_scale = 1.0;
        self.mid_pow_ewma = 0.0;
        self.side_pow_ewma = 0.0;
        self.bass_mono_side_pow_ewma = 0.0;
        let mut telemetry = StereoMsTelemetry::default();
        telemetry.effective_width_percent = self.config.width_percent;
        self.telemetry = telemetry;
    }

    pub fn process_frame(&mut self, left: f64, right: f64) -> (f64, f64) {
        let in_l = sanitize_sample(left);
        let in_r = sanitize_sample(right);
        let input_corr = self.input_corr_meter.update(in_l, in_r);

        let width_ratio = self.width_smoother.next();
        let pan_balance = self.pan_smoother.next();
        let mid_gain = self.mid_gain_smoother.next();
        let side_gain = self.side_gain_smoother.next();
        let trim_gain = self.output_trim_smoother.next();

        if self.config.bypass {
            let output_corr = self.output_corr_meter.update(in_l, in_r);
            let (m_raw, s_raw) = encode_ms_equal_power(in_l, in_r);
            self.update_rms(m_raw, s_raw, 0.0);
            self.telemetry.input_correlation = input_corr;
            self.telemetry.output_correlation = output_corr;
            self.telemetry.effective_width_percent = 100.0;
            self.telemetry.protection_gain_scale = 1.0;
            self.telemetry.guard_status = PhaseGuardStatus::Normal;
            self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);
            return (in_l, in_r);
        }

        let (mid_raw, side_raw) = encode_ms_equal_power(in_l, in_r);
        let side_after_bass_mono = if self.config.bass_mono_enabled {
            let stage1 = self.side_hpf_stage1.process(side_raw);
            match self.config.bass_mono_slope {
                BassMonoSlope::Order12DbPerOct => stage1,
                BassMonoSlope::Order24DbPerOct => self.side_hpf_stage2.process(stage1),
            }
        } else {
            side_raw
        };
        let removed_low_side = side_raw - side_after_bass_mono;

        let mid_shaped = mid_raw * mid_gain;
        let side_candidate = side_after_bass_mono * side_gain * width_ratio;

        let (cand_l, cand_r) = decode_ms_equal_power(mid_shaped, side_candidate);
        let candidate_corr = self.candidate_corr_meter.update(cand_l, cand_r);

        let target_guard_scale = self.compute_protection_target(candidate_corr);
        let guard_alpha = if target_guard_scale < self.protection_gain_scale {
            self.protection_attack_alpha
        } else {
            self.protection_release_alpha
        };
        self.protection_gain_scale +=
            guard_alpha * (target_guard_scale - self.protection_gain_scale);
        self.protection_gain_scale = self
            .protection_gain_scale
            .clamp(self.config.phase_protection_min_width_ratio, 1.0);
        if abs_f64(target_guard_scale - self.protection_gain_scale) < 1.0e-9 {
            self.protection_gain_scale = target_guard_scale;
        }

        let side_final = side_candidate * self.protection_gain_scale;
        let (decoded_l, decoded_r) = decode_ms_equal_power(mid_shaped, side_final);
        let (pan_l, pan_r) = equal_power_pan_gains(pan_balance);

        let out_l = flush_denormal(decoded_l * pan_l * trim_gain);
        let out_r = flush_denormal(decoded_r * pan_r * trim_gain);
        let output_corr = self.output_corr_meter.update(out_l, out_r);

        self.update_rms(mid_shaped, side_final, removed_low_side);
        let guard_status = self.classify_guard_status(output_corr);
        if matches!(
            guard_status,
            PhaseGuardStatus::ActiveNarrowing | PhaseGuardStatus::MonoCollapsed
        ) {
            self.telemetry.protection_active_frames =
                self.telemetry.protection_active_frames.saturating_add(1);
        }

        self.telemetry.input_correlation = input_corr;
        self.telemetry.output_correlation = output_corr;
        self.telemetry.effective_width_percent = width_ratio * self.protection_gain_scale * 100.0;
        self.telemetry.protection_gain_scale = self.protection_gain_scale;
        self.telemetry.guard_status = guard_status;
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);

        (out_l, out_r)
    }

    pub fn process_frame_f32(&mut self, left: f32, right: f32) -> (f32, f32) {
        let (out_l, out_r) = self.process_frame(left as f64, right as f64);
        (out_l as f32, out_r as f32)
    }

    pub fn process_block_in_place(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<StereoMsTelemetry, MsWidthShaperError> {
        if left.len() != right.len() {
            return Err(MsWidthShaperError::BufferLengthMismatch);
        }
        for (&l, &r) in left.iter().zip(right.iter()) {
            if !l.is_finite() || !r.is_finite() {
                return Err(MsWidthShaperError::NonFiniteSampleDetected);
            }
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_frame(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(self.telemetry)
    }

    pub fn process_block_f32_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<StereoMsTelemetry, MsWidthShaperError> {
        if left.len() != right.len() {
            return Err(MsWidthShaperError::BufferLengthMismatch);
        }
        for (&l, &r) in left.iter().zip(right.iter()) {
            if !l.is_finite() || !r.is_finite() {
                return Err(MsWidthShaperError::NonFiniteSampleDetected);
            }
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_frame(*l as f64, *r as f64);
            *l = out_l as f32;
            *r = out_r as f32;
        }
        Ok(self.telemetry)
    }

    fn compute_protection_target(&self, candidate_corr: f64) -> f64 {
        if !self.config.phase_protection_enabled {
            return 1.0;
        }
        let threshold = self.config.phase_protection_threshold;
        if candidate_corr >= threshold {
            return 1.0;
        }
        let num = (1.0 + candidate_corr).max(0.0);
        let den = (1.0 - candidate_corr).max(1.0e-9);
        let thresh_num = (1.0 - threshold).max(0.0);
        let thresh_den = (1.0 + threshold).max(1.0e-9);
        let ratio_sq = (num / den) * (thresh_num / thresh_den);
        let scale = sqrt_f64(ratio_sq);
        scale.clamp(self.config.phase_protection_min_width_ratio, 1.0)
    }

    fn classify_guard_status(&self, output_corr: f64) -> PhaseGuardStatus {
        if self.config.phase_protection_enabled && self.protection_gain_scale < 0.995 {
            if self.protection_gain_scale <= self.config.phase_protection_min_width_ratio + 0.02
                && self.config.phase_protection_min_width_ratio <= 0.05
            {
                return PhaseGuardStatus::MonoCollapsed;
            }
            return PhaseGuardStatus::ActiveNarrowing;
        }
        if output_corr < self.config.phase_protection_threshold + 0.15 {
            return PhaseGuardStatus::Caution;
        }
        PhaseGuardStatus::Normal
    }

    fn update_rms(&mut self, mid: f64, side: f64, bass_mono_side: f64) {
        let a = self.rms_alpha;
        let one_minus_a = 1.0 - a;
        self.mid_pow_ewma = flush_denormal(one_minus_a * self.mid_pow_ewma + a * (mid * mid));
        self.side_pow_ewma = flush_denormal(one_minus_a * self.side_pow_ewma + a * (side * side));
        self.bass_mono_side_pow_ewma = flush_denormal(
            one_minus_a * self.bass_mono_side_pow_ewma + a * (bass_mono_side * bass_mono_side),
        );
        self.telemetry.mid_rms = sqrt_f64(self.mid_pow_ewma);
        self.telemetry.side_rms = sqrt_f64(self.side_pow_ewma);
        self.telemetry.bass_mono_side_rms = sqrt_f64(self.bass_mono_side_pow_ewma);
    }
}

fn sanitize_sample(sample: f64) -> f64 {
    if sample.is_finite() {
        flush_denormal(sample)
    } else {
        0.0
    }
}

fn flush_denormal(value: f64) -> f64 {
    if abs_f64(value) < DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

fn time_constant_alpha(time_ms: f64, sample_rate_hz: f64) -> f64 {
    let tau_samples = (time_ms * 0.001) * sample_rate_hz;
    if tau_samples <= 1.0e-6 {
        return 1.0;
    }
    (1.0 - exp_f64(-1.0 / tau_samples)).clamp(0.0, 1.0)
}

fn abs_f64(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & 0x7fff_ffff_ffff_ffff)
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let guess_bits = (bits >> 1) + (0x3ff0_0000_0000_0000 >> 1);
    let mut y = f64::from_bits(guess_bits);
    let mut i = 0;
    while i < 6 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    y
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let xc = x.clamp(-700.0, 700.0);
    let scaled = xc / LN_2;
    let k = if scaled >= 0.0 {
        (scaled + 0.5) as i32
    } else {
        (scaled - 0.5) as i32
    };
    let r = xc - (k as f64) * LN_2;

    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 12 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }

    let exp_bits = ((k + 1023) as u64) << 52;
    sum * f64::from_bits(exp_bits)
}

fn db_to_linear(db: f64) -> f64 {
    exp_f64(db * LN_10_DIV_20)
}

fn sin_cos_f64(x: f64) -> (f64, f64) {
    if !x.is_finite() {
        return (0.0, 1.0);
    }
    let turns = x / TWO_PI;
    let k = if turns >= 0.0 {
        (turns + 0.5) as i64
    } else {
        (turns - 0.5) as i64
    };
    let mut r = x - (k as f64) * TWO_PI;
    if r > PI {
        r -= TWO_PI;
    } else if r < -PI {
        r += TWO_PI;
    }

    let sign_sin = if r < 0.0 { -1.0 } else { 1.0 };
    let mut a = abs_f64(r);
    let sign_cos = if a > HALF_PI {
        a = PI - a;
        -1.0
    } else {
        1.0
    };

    let (s_raw, c_raw) = if a > QUARTER_PI {
        let u = HALF_PI - a;
        let (su, cu) = poly_sin_cos(u);
        (cu, su)
    } else {
        poly_sin_cos(a)
    };

    (sign_sin * s_raw, sign_cos * c_raw)
}

fn poly_sin_cos(u: f64) -> (f64, f64) {
    let u2 = u * u;
    let sin_val = u
        * (1.0
            - u2 * (1.0 / 6.0
                - u2 * (1.0 / 120.0
                    - u2 * (1.0 / 5_040.0
                        - u2 * (1.0 / 362_880.0
                            - u2 * (1.0 / 39_916_800.0
                                - u2 * (1.0 / 6_227_020_800.0 - u2 / 1_307_674_368_000.0)))))));
    let cos_val = 1.0
        - u2 * (0.5
            - u2 * (1.0 / 24.0
                - u2 * (1.0 / 720.0
                    - u2 * (1.0 / 40_320.0
                        - u2 * (1.0 / 3_628_800.0
                            - u2 * (1.0 / 479_001_600.0 - u2 / 87_178_291_200.0))))));
    (sin_val, cos_val)
}
