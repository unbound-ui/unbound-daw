use core::error::Error;
use core::fmt;

const INV_SQRT2: f32 = 0.70710677;
const TWO_PI: f32 = 6.2831855;
const LN10_OVER_20: f32 = 0.115129255;
const DENORMAL_FLOOR: f32 = 1.0e-20;
const EPS: f32 = 1.0e-9;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum WidenerError {
    InvalidSampleRate,
    InvalidCrossoverFreq,
    InvalidHarmonicCutoff,
    InvalidWidth,
    InvalidDrive,
    InvalidHarmonicMix,
    InvalidCorrelationThreshold,
    InvalidGuardStrength,
    InvalidTrimDb,
    InvalidOutputGainDb,
    InvalidSmoothingMs,
    InvalidMix,
    EmptyBuffer,
    BufferLengthMismatch,
}

impl WidenerError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限数值且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidCrossoverFreq => {
                "低频单声道分频频率必须为有限数值且位于 20 Hz 与奈奎斯特频率的 0.45 倍之间"
            }
            Self::InvalidHarmonicCutoff => {
                "谐波高切频率必须高于低频分频频率且低于奈奎斯特频率的 0.45 倍"
            }
            Self::InvalidWidth => "展宽比例必须为有限数值且位于 0.0 至 2.5 之间",
            Self::InvalidDrive => "偶次谐波激励度必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidHarmonicMix => "谐波混合比例必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidCorrelationThreshold => {
                "相位相关性保护阈值必须为有限数值且位于 -1.0 至 1.0 之间"
            }
            Self::InvalidGuardStrength => "单声道兼容保护强度必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidTrimDb => "中侧补偿增益必须为有限数值且位于 -12.0 分贝至 12.0 分贝之间",
            Self::InvalidOutputGainDb => "输出增益必须为有限数值且位于 -24.0 分贝至 12.0 分贝之间",
            Self::InvalidSmoothingMs => {
                "参数平滑时间常数必须为有限数值且位于 0.0 毫秒至 500.0 毫秒之间"
            }
            Self::InvalidMix => "干湿混合比例必须为有限数值且位于 0.0 至 1.0 之间",
            Self::EmptyBuffer => "输入或输出缓冲长度不能为零",
            Self::BufferLengthMismatch => "左右声道缓冲长度不一致",
        }
    }
}

impl fmt::Display for WidenerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for WidenerError {}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum HarmonicMode {
    EvenAsymmetric,
    FullWaveRectified,
    HybridWarmth,
}

impl HarmonicMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EvenAsymmetric => "非对称偶次谐波",
            Self::FullWaveRectified => "全波整流倍频",
            Self::HybridWarmth => "混合偶次暖色",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum MonoGuardMode {
    Off,
    SoftLimitWidth,
    HardFoldSafe,
}

impl MonoGuardMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "关闭保护",
            Self::SoftLimitWidth => "平滑收窄保护",
            Self::HardFoldSafe => "强相位折叠保护",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct WidenerConfig {
    pub sample_rate_hz: f32,
    pub bass_mono_freq_hz: f32,
    pub harmonic_high_cut_hz: f32,
    pub width: f32,
    pub even_drive: f32,
    pub harmonic_mix: f32,
    pub harmonic_mode: HarmonicMode,
    pub mono_guard_mode: MonoGuardMode,
    pub min_correlation: f32,
    pub guard_strength: f32,
    pub mid_trim_db: f32,
    pub side_trim_db: f32,
    pub output_gain_db: f32,
    pub smoothing_ms: f32,
    pub mix: f32,
    pub bypass: bool,
}

impl Default for WidenerConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            bass_mono_freq_hz: 120.0,
            harmonic_high_cut_hz: 12_000.0,
            width: 1.25,
            even_drive: 0.35,
            harmonic_mix: 0.30,
            harmonic_mode: HarmonicMode::EvenAsymmetric,
            mono_guard_mode: MonoGuardMode::SoftLimitWidth,
            min_correlation: 0.15,
            guard_strength: 0.85,
            mid_trim_db: 0.0,
            side_trim_db: 0.0,
            output_gain_db: 0.0,
            smoothing_ms: 15.0,
            mix: 1.0,
            bypass: false,
        }
    }
}

impl WidenerConfig {
    pub fn validate(&self) -> Result<(), WidenerError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < 8_000.0
            || self.sample_rate_hz > 384_000.0
        {
            return Err(WidenerError::InvalidSampleRate);
        }
        let max_freq = self.sample_rate_hz * 0.45;
        if !self.bass_mono_freq_hz.is_finite()
            || self.bass_mono_freq_hz < 20.0
            || self.bass_mono_freq_hz >= max_freq
        {
            return Err(WidenerError::InvalidCrossoverFreq);
        }
        if !self.harmonic_high_cut_hz.is_finite()
            || self.harmonic_high_cut_hz <= self.bass_mono_freq_hz
            || self.harmonic_high_cut_hz >= max_freq
        {
            return Err(WidenerError::InvalidHarmonicCutoff);
        }
        if !self.width.is_finite() || self.width < 0.0 || self.width > 2.5 {
            return Err(WidenerError::InvalidWidth);
        }
        if !self.even_drive.is_finite() || self.even_drive < 0.0 || self.even_drive > 1.0 {
            return Err(WidenerError::InvalidDrive);
        }
        if !self.harmonic_mix.is_finite() || self.harmonic_mix < 0.0 || self.harmonic_mix > 1.0 {
            return Err(WidenerError::InvalidHarmonicMix);
        }
        if !self.min_correlation.is_finite()
            || self.min_correlation < -1.0
            || self.min_correlation > 1.0
        {
            return Err(WidenerError::InvalidCorrelationThreshold);
        }
        if !self.guard_strength.is_finite()
            || self.guard_strength < 0.0
            || self.guard_strength > 1.0
        {
            return Err(WidenerError::InvalidGuardStrength);
        }
        if !self.mid_trim_db.is_finite() || self.mid_trim_db < -12.0 || self.mid_trim_db > 12.0 {
            return Err(WidenerError::InvalidTrimDb);
        }
        if !self.side_trim_db.is_finite() || self.side_trim_db < -12.0 || self.side_trim_db > 12.0 {
            return Err(WidenerError::InvalidTrimDb);
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < -24.0
            || self.output_gain_db > 12.0
        {
            return Err(WidenerError::InvalidOutputGainDb);
        }
        if !self.smoothing_ms.is_finite() || self.smoothing_ms < 0.0 || self.smoothing_ms > 500.0 {
            return Err(WidenerError::InvalidSmoothingMs);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(WidenerError::InvalidMix);
        }
        Ok(())
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct WidenerTelemetry {
    pub correlation: f32,
    pub effective_width: f32,
    pub guard_attenuation: f32,
    pub mid_rms: f32,
    pub side_rms: f32,
    pub harmonic_energy: f32,
    pub non_finite_sanitized: u64,
    pub processed_frames: u64,
}

#[inline]
pub fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

#[inline]
pub fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

#[inline]
pub fn flush_denormal(x: f32) -> f32 {
    if abs_f32(x) < DENORMAL_FLOOR { 0.0 } else { x }
}

#[inline]
pub fn sanitize_sample(x: f32, counter: &mut u64) -> f32 {
    if x.is_finite() {
        flush_denormal(x)
    } else {
        *counter = counter.saturating_add(1);
        0.0
    }
}

pub fn exp_approx_f32(x: f32) -> f32 {
    let clamped = clamp_f32(x, -20.0, 20.0);
    let log2e = 1.442695;
    let scaled = clamped * log2e;
    let floor_i = scaled as i32
        - if scaled < 0.0 && (scaled as i32 as f32) != scaled {
            1
        } else {
            0
        };
    let frac = scaled - floor_i as f32;
    let p = 1.0 + frac * (0.6931472 + frac * (0.2402265 + frac * (0.0555041 + frac * 0.0096181)));
    let bits = ((floor_i + 127).clamp(1, 254) as u32) << 23;
    let pow2 = f32::from_bits(bits);
    pow2 * p
}

pub fn sqrt_approx_f32(x: f32) -> f32 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let half = 0.5 * x;
    let mut y = f32::from_bits(0x5f3759df - (x.to_bits() >> 1));
    y = y * (1.5 - half * y * y);
    y = y * (1.5 - half * y * y);
    y = y * (1.5 - half * y * y);
    x * y
}

pub fn db_to_linear(db: f32) -> f32 {
    if !db.is_finite() {
        return 1.0;
    }
    exp_approx_f32(db * LN10_OVER_20)
}

#[inline]
pub fn soft_tanh(x: f32) -> f32 {
    let c = clamp_f32(x, -3.0, 3.0);
    let c2 = c * c;
    c * (27.0 + c2) / (27.0 + 9.0 * c2)
}

#[inline]
pub fn encode_ms(left: f32, right: f32) -> (f32, f32) {
    ((left + right) * INV_SQRT2, (left - right) * INV_SQRT2)
}

#[inline]
pub fn decode_ms(mid: f32, side: f32) -> (f32, f32) {
    ((mid + side) * INV_SQRT2, (mid - side) * INV_SQRT2)
}

pub fn even_harmonic_shape(x: f32, drive: f32, mode: HarmonicMode) -> f32 {
    let d = clamp_f32(drive, 0.0, 1.0);
    if d <= EPS {
        return 0.0;
    }
    let s = soft_tanh(x * (1.0 + 2.5 * d));
    match mode {
        HarmonicMode::EvenAsymmetric => {
            let asym = s + d * 0.65 * s * s;
            soft_tanh(asym) - s
        }
        HarmonicMode::FullWaveRectified => {
            let rect = abs_f32(s);
            let sq = s * s;
            d * (0.6 * rect + 0.4 * sq)
        }
        HarmonicMode::HybridWarmth => {
            let asym = s + d * 0.45 * s * s;
            let rect = abs_f32(s);
            0.6 * (soft_tanh(asym) - s) + 0.4 * d * rect
        }
    }
}

#[derive(Copy, Clone, Debug)]
struct OnePoleLowpass {
    alpha: f32,
    state: f32,
}

impl OnePoleLowpass {
    fn from_cutoff(cutoff_hz: f32, sample_rate_hz: f32) -> Self {
        let ratio = clamp_f32(cutoff_hz / sample_rate_hz, 0.0001, 0.45);
        let alpha = clamp_f32(1.0 - exp_approx_f32(-TWO_PI * ratio), 0.0001, 0.9999);
        Self { alpha, state: 0.0 }
    }

    fn set_cutoff(&mut self, cutoff_hz: f32, sample_rate_hz: f32) {
        let ratio = clamp_f32(cutoff_hz / sample_rate_hz, 0.0001, 0.45);
        self.alpha = clamp_f32(1.0 - exp_approx_f32(-TWO_PI * ratio), 0.0001, 0.9999);
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        self.state = flush_denormal(self.state + self.alpha * (x - self.state));
        self.state
    }

    fn reset(&mut self) {
        self.state = 0.0;
    }
}

#[derive(Copy, Clone, Debug)]
struct DcBlocker {
    r: f32,
    prev_in: f32,
    prev_out: f32,
}

impl DcBlocker {
    fn new(sample_rate_hz: f32) -> Self {
        let r = clamp_f32(exp_approx_f32(-TWO_PI * 20.0 / sample_rate_hz), 0.9, 0.9998);
        Self {
            r,
            prev_in: 0.0,
            prev_out: 0.0,
        }
    }

    fn set_sample_rate(&mut self, sample_rate_hz: f32) {
        self.r = clamp_f32(exp_approx_f32(-TWO_PI * 20.0 / sample_rate_hz), 0.9, 0.9998);
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let y = flush_denormal(x - self.prev_in + self.r * self.prev_out);
        self.prev_in = x;
        self.prev_out = y;
        y
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }
}

#[derive(Copy, Clone, Debug)]
struct ParamSmoother {
    coeff: f32,
    current: f32,
    target: f32,
}

impl ParamSmoother {
    fn new(initial: f32, smoothing_ms: f32, sample_rate_hz: f32) -> Self {
        let coeff = Self::compute_coeff(smoothing_ms, sample_rate_hz);
        Self {
            coeff,
            current: initial,
            target: initial,
        }
    }

    fn compute_coeff(smoothing_ms: f32, sample_rate_hz: f32) -> f32 {
        if smoothing_ms <= 0.0 {
            return 1.0;
        }
        let samples = (smoothing_ms * 0.001) * sample_rate_hz;
        clamp_f32(1.0 - exp_approx_f32(-1.0 / samples.max(1.0)), 0.0001, 1.0)
    }

    fn update_rate(&mut self, smoothing_ms: f32, sample_rate_hz: f32) {
        self.coeff = Self::compute_coeff(smoothing_ms, sample_rate_hz);
    }

    fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    fn snap(&mut self, value: f32) {
        self.current = value;
        self.target = value;
    }

    #[inline]
    fn next(&mut self) -> f32 {
        if self.coeff >= 0.9999 {
            self.current = self.target;
        } else {
            self.current = flush_denormal(self.current + self.coeff * (self.target - self.current));
        }
        self.current
    }
}

#[derive(Copy, Clone, Debug)]
pub struct StereoHarmonicWidener {
    config: WidenerConfig,
    side_low_lp: OnePoleLowpass,
    mid_low_lp: OnePoleLowpass,
    harmonic_high_cut: OnePoleLowpass,
    harmonic_dc_blocker: DcBlocker,
    width_smoother: ParamSmoother,
    drive_smoother: ParamSmoother,
    harmonic_mix_smoother: ParamSmoother,
    mid_trim_smoother: ParamSmoother,
    side_trim_smoother: ParamSmoother,
    output_gain_smoother: ParamSmoother,
    mix_smoother: ParamSmoother,
    bypass_smoother: ParamSmoother,
    var_l: f32,
    var_r: f32,
    cov_lr: f32,
    mid_power: f32,
    side_power: f32,
    harmonic_power: f32,
    corr_alpha: f32,
    guard_attenuation: f32,
    guard_attack: f32,
    guard_release: f32,
    non_finite_sanitized: u64,
    processed_frames: u64,
    last_correlation: f32,
    last_effective_width: f32,
}

impl StereoHarmonicWidener {
    pub fn new(config: WidenerConfig) -> Result<Self, WidenerError> {
        config.validate()?;
        let sr = config.sample_rate_hz;
        let sm = config.smoothing_ms;
        let mid_lin = db_to_linear(config.mid_trim_db);
        let side_lin = db_to_linear(config.side_trim_db);
        let out_lin = db_to_linear(config.output_gain_db);
        let corr_alpha = clamp_f32(1.0 - exp_approx_f32(-1.0 / (0.05 * sr)), 0.0001, 0.2);
        let guard_attack = clamp_f32(1.0 - exp_approx_f32(-1.0 / (0.008 * sr)), 0.0005, 0.5);
        let guard_release = clamp_f32(1.0 - exp_approx_f32(-1.0 / (0.08 * sr)), 0.0001, 0.2);
        let bypass_val = if config.bypass { 1.0 } else { 0.0 };
        Ok(Self {
            config,
            side_low_lp: OnePoleLowpass::from_cutoff(config.bass_mono_freq_hz, sr),
            mid_low_lp: OnePoleLowpass::from_cutoff(config.bass_mono_freq_hz, sr),
            harmonic_high_cut: OnePoleLowpass::from_cutoff(config.harmonic_high_cut_hz, sr),
            harmonic_dc_blocker: DcBlocker::new(sr),
            width_smoother: ParamSmoother::new(config.width, sm, sr),
            drive_smoother: ParamSmoother::new(config.even_drive, sm, sr),
            harmonic_mix_smoother: ParamSmoother::new(config.harmonic_mix, sm, sr),
            mid_trim_smoother: ParamSmoother::new(mid_lin, sm, sr),
            side_trim_smoother: ParamSmoother::new(side_lin, sm, sr),
            output_gain_smoother: ParamSmoother::new(out_lin, sm, sr),
            mix_smoother: ParamSmoother::new(config.mix, sm, sr),
            bypass_smoother: ParamSmoother::new(bypass_val, sm, sr),
            var_l: 0.0,
            var_r: 0.0,
            cov_lr: 0.0,
            mid_power: 0.0,
            side_power: 0.0,
            harmonic_power: 0.0,
            corr_alpha,
            guard_attenuation: 0.0,
            guard_attack,
            guard_release,
            non_finite_sanitized: 0,
            processed_frames: 0,
            last_correlation: 1.0,
            last_effective_width: config.width,
        })
    }

    pub fn set_config(&mut self, config: WidenerConfig) -> Result<(), WidenerError> {
        config.validate()?;
        let sr = config.sample_rate_hz;
        let sm = config.smoothing_ms;
        self.side_low_lp.set_cutoff(config.bass_mono_freq_hz, sr);
        self.mid_low_lp.set_cutoff(config.bass_mono_freq_hz, sr);
        self.harmonic_high_cut
            .set_cutoff(config.harmonic_high_cut_hz, sr);
        self.harmonic_dc_blocker.set_sample_rate(sr);
        self.width_smoother.update_rate(sm, sr);
        self.drive_smoother.update_rate(sm, sr);
        self.harmonic_mix_smoother.update_rate(sm, sr);
        self.mid_trim_smoother.update_rate(sm, sr);
        self.side_trim_smoother.update_rate(sm, sr);
        self.output_gain_smoother.update_rate(sm, sr);
        self.mix_smoother.update_rate(sm, sr);
        self.bypass_smoother.update_rate(sm, sr);
        self.width_smoother.set_target(config.width);
        self.drive_smoother.set_target(config.even_drive);
        self.harmonic_mix_smoother.set_target(config.harmonic_mix);
        self.mid_trim_smoother
            .set_target(db_to_linear(config.mid_trim_db));
        self.side_trim_smoother
            .set_target(db_to_linear(config.side_trim_db));
        self.output_gain_smoother
            .set_target(db_to_linear(config.output_gain_db));
        self.mix_smoother.set_target(config.mix);
        self.bypass_smoother
            .set_target(if config.bypass { 1.0 } else { 0.0 });
        self.corr_alpha = clamp_f32(1.0 - exp_approx_f32(-1.0 / (0.05 * sr)), 0.0001, 0.2);
        self.guard_attack = clamp_f32(1.0 - exp_approx_f32(-1.0 / (0.008 * sr)), 0.0005, 0.5);
        self.guard_release = clamp_f32(1.0 - exp_approx_f32(-1.0 / (0.08 * sr)), 0.0001, 0.2);
        self.config = config;
        Ok(())
    }

    pub fn config(&self) -> WidenerConfig {
        self.config
    }

    pub fn reset(&mut self) {
        self.side_low_lp.reset();
        self.mid_low_lp.reset();
        self.harmonic_high_cut.reset();
        self.harmonic_dc_blocker.reset();
        self.width_smoother.snap(self.config.width);
        self.drive_smoother.snap(self.config.even_drive);
        self.harmonic_mix_smoother.snap(self.config.harmonic_mix);
        self.mid_trim_smoother
            .snap(db_to_linear(self.config.mid_trim_db));
        self.side_trim_smoother
            .snap(db_to_linear(self.config.side_trim_db));
        self.output_gain_smoother
            .snap(db_to_linear(self.config.output_gain_db));
        self.mix_smoother.snap(self.config.mix);
        self.bypass_smoother
            .snap(if self.config.bypass { 1.0 } else { 0.0 });
        self.var_l = 0.0;
        self.var_r = 0.0;
        self.cov_lr = 0.0;
        self.mid_power = 0.0;
        self.side_power = 0.0;
        self.harmonic_power = 0.0;
        self.guard_attenuation = 0.0;
        self.non_finite_sanitized = 0;
        self.processed_frames = 0;
        self.last_correlation = 1.0;
        self.last_effective_width = self.config.width;
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_l = sanitize_sample(left, &mut self.non_finite_sanitized);
        let dry_r = sanitize_sample(right, &mut self.non_finite_sanitized);

        let target_width = self.width_smoother.next();
        let drive = self.drive_smoother.next();
        let harm_mix = self.harmonic_mix_smoother.next();
        let mid_trim = self.mid_trim_smoother.next();
        let side_trim = self.side_trim_smoother.next();
        let out_gain = self.output_gain_smoother.next();
        let mix = self.mix_smoother.next();
        let bypass_amt = self.bypass_smoother.next();

        let (mid, side) = encode_ms(dry_l, dry_r);

        let side_low = self.side_low_lp.process(side);
        let side_high = side - side_low;

        let mid_low = self.mid_low_lp.process(mid);
        let mid_high = mid - mid_low;

        let raw_harm = even_harmonic_shape(mid_high, drive, self.config.harmonic_mode);
        let dc_free_harm = self.harmonic_dc_blocker.process(raw_harm);
        let band_harm = self.harmonic_high_cut.process(dc_free_harm);

        let enriched_side = side_high + band_harm * harm_mix;

        let cand_mid = mid * mid_trim;
        let cand_side = enriched_side * side_trim * target_width;
        let (cand_l, cand_r) = decode_ms(cand_mid, cand_side);

        let a = self.corr_alpha;
        self.var_l = flush_denormal(self.var_l + a * (cand_l * cand_l - self.var_l));
        self.var_r = flush_denormal(self.var_r + a * (cand_r * cand_r - self.var_r));
        self.cov_lr = flush_denormal(self.cov_lr + a * (cand_l * cand_r - self.cov_lr));

        let denom = sqrt_approx_f32(self.var_l * self.var_r);
        let corr = if denom > EPS {
            clamp_f32(self.cov_lr / denom, -1.0, 1.0)
        } else {
            1.0
        };
        self.last_correlation = corr;

        let desired_atten = match self.config.mono_guard_mode {
            MonoGuardMode::Off => 0.0,
            MonoGuardMode::SoftLimitWidth => {
                if corr < self.config.min_correlation {
                    let span = (self.config.min_correlation + 1.0).max(0.05);
                    let deficit = clamp_f32((self.config.min_correlation - corr) / span, 0.0, 1.0);
                    clamp_f32(deficit * self.config.guard_strength, 0.0, 1.0)
                } else {
                    0.0
                }
            }
            MonoGuardMode::HardFoldSafe => {
                if corr < self.config.min_correlation {
                    clamp_f32(self.config.guard_strength, 0.0, 1.0)
                } else {
                    0.0
                }
            }
        };

        let g_coeff = if desired_atten > self.guard_attenuation {
            self.guard_attack
        } else {
            self.guard_release
        };
        self.guard_attenuation = flush_denormal(
            self.guard_attenuation + g_coeff * (desired_atten - self.guard_attenuation),
        );

        let effective_width = match self.config.mono_guard_mode {
            MonoGuardMode::Off => target_width,
            MonoGuardMode::SoftLimitWidth => {
                let floor_w = if target_width > 1.0 { 1.0 } else { 0.0 };
                let safe_floor = if corr < -0.2 { 0.0 } else { floor_w };
                target_width + (safe_floor - target_width) * self.guard_attenuation
            }
            MonoGuardMode::HardFoldSafe => target_width * (1.0 - self.guard_attenuation),
        };
        self.last_effective_width = effective_width;

        let side_out = enriched_side * side_trim * effective_width;
        let (wet_raw_l, wet_raw_r) = decode_ms(cand_mid, side_out);
        let wet_l = soft_tanh(wet_raw_l * out_gain);
        let wet_r = soft_tanh(wet_raw_r * out_gain);

        let mixed_l = dry_l + mix * (wet_l - dry_l);
        let mixed_r = dry_r + mix * (wet_r - dry_r);

        let out_l = flush_denormal(mixed_l + bypass_amt * (dry_l - mixed_l));
        let out_r = flush_denormal(mixed_r + bypass_amt * (dry_r - mixed_r));

        self.mid_power =
            flush_denormal(self.mid_power + a * (cand_mid * cand_mid - self.mid_power));
        self.side_power =
            flush_denormal(self.side_power + a * (side_out * side_out - self.side_power));
        self.harmonic_power =
            flush_denormal(self.harmonic_power + a * (band_harm * band_harm - self.harmonic_power));
        self.processed_frames = self.processed_frames.saturating_add(1);

        (out_l, out_r)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<WidenerTelemetry, WidenerError> {
        if left.is_empty() || right.is_empty() {
            return Err(WidenerError::EmptyBuffer);
        }
        if left.len() != right.len() {
            return Err(WidenerError::BufferLengthMismatch);
        }
        for i in 0..left.len() {
            let (ol, or) = self.process_frame(left[i], right[i]);
            left[i] = ol;
            right[i] = or;
        }
        Ok(self.telemetry())
    }

    pub fn telemetry(&self) -> WidenerTelemetry {
        WidenerTelemetry {
            correlation: self.last_correlation,
            effective_width: self.last_effective_width,
            guard_attenuation: self.guard_attenuation,
            mid_rms: sqrt_approx_f32(self.mid_power),
            side_rms: sqrt_approx_f32(self.side_power),
            harmonic_energy: sqrt_approx_f32(self.harmonic_power),
            non_finite_sanitized: self.non_finite_sanitized,
            processed_frames: self.processed_frames,
        }
    }
}
