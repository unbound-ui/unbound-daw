use core::error::Error;
use core::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransientShaperError {
    InvalidSampleRate,
    InvalidLowMidFreq,
    InvalidMidHighFreq,
    InvalidCrossoverOrder,
    InvalidBandIndex,
    InvalidAttackDb,
    InvalidSustainDb,
    InvalidSensitivity,
    InvalidEnvelopeTime,
    InvalidEnvelopeOrder,
    InvalidOutputMix,
    InvalidOutputGainDb,
    InvalidLimiterCeilingDb,
    InvalidLimiterKneeDb,
    BufferLengthMismatch,
}

impl TransientShaperError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限值且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidLowMidFreq => "低中分频频率必须为有限值且位于 40 Hz 至 4000 Hz 之间",
            Self::InvalidMidHighFreq => "中高分频频率必须为有限值且位于 400 Hz 至 16000 Hz 之间",
            Self::InvalidCrossoverOrder => {
                "低中分频频率必须低于中高分频频率，且二者均须低于奈奎斯特频率的 90%"
            }
            Self::InvalidBandIndex => "频段索引超出有效范围，必须为 0、1 或 2",
            Self::InvalidAttackDb => "起音塑形增益必须为有限值且位于 -24 dB 至 +24 dB 之间",
            Self::InvalidSustainDb => "延音塑形增益必须为有限值且位于 -24 dB 至 +24 dB 之间",
            Self::InvalidSensitivity => "瞬态检测灵敏度必须为有限值且位于 0.1 至 10.0 之间",
            Self::InvalidEnvelopeTime => "包络时间常数必须为有限值且位于 0.1 ms 至 2000 ms 之间",
            Self::InvalidEnvelopeOrder => "快包络时间常数必须小于对应的慢包络时间常数",
            Self::InvalidOutputMix => "干湿混合比例必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidOutputGainDb => "输出补偿增益必须为有限值且位于 -24 dB 至 +24 dB 之间",
            Self::InvalidLimiterCeilingDb => "软限幅天花板必须为有限值且位于 -12 dB 至 0 dB 之间",
            Self::InvalidLimiterKneeDb => "软限幅拐点宽度必须为有限值且位于 0.5 dB 至 12 dB 之间",
            Self::BufferLengthMismatch => "左右声道缓冲长度不一致",
        }
    }
}

impl fmt::Display for TransientShaperError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for TransientShaperError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BandId {
    Low = 0,
    Mid = 1,
    High = 2,
}

impl BandId {
    pub fn index(self) -> usize {
        self as usize
    }

    pub fn from_index(index: usize) -> Result<Self, TransientShaperError> {
        match index {
            0 => Ok(Self::Low),
            1 => Ok(Self::Mid),
            2 => Ok(Self::High),
            _ => Err(TransientShaperError::InvalidBandIndex),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectorMode {
    Peak,
    Rms,
    Hybrid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimiterMode {
    Off,
    SoftTanh,
    SoftKnee,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandShaperConfig {
    pub enabled: bool,
    pub attack_db: f32,
    pub sustain_db: f32,
    pub sensitivity: f32,
    pub fast_attack_ms: f32,
    pub fast_release_ms: f32,
    pub slow_attack_ms: f32,
    pub slow_release_ms: f32,
    pub solo: bool,
    pub mute: bool,
    pub output_gain_db: f32,
}

impl Default for BandShaperConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            attack_db: 0.0,
            sustain_db: 0.0,
            sensitivity: 2.0,
            fast_attack_ms: 1.0,
            fast_release_ms: 25.0,
            slow_attack_ms: 25.0,
            slow_release_ms: 180.0,
            solo: false,
            mute: false,
            output_gain_db: 0.0,
        }
    }
}

impl BandShaperConfig {
    pub fn validate(&self) -> Result<(), TransientShaperError> {
        if !in_range(self.attack_db, -24.0, 24.0) {
            return Err(TransientShaperError::InvalidAttackDb);
        }
        if !in_range(self.sustain_db, -24.0, 24.0) {
            return Err(TransientShaperError::InvalidSustainDb);
        }
        if !in_range(self.sensitivity, 0.1, 10.0) {
            return Err(TransientShaperError::InvalidSensitivity);
        }
        if !in_range(self.fast_attack_ms, 0.1, 2000.0)
            || !in_range(self.fast_release_ms, 0.1, 2000.0)
            || !in_range(self.slow_attack_ms, 0.1, 2000.0)
            || !in_range(self.slow_release_ms, 0.1, 2000.0)
        {
            return Err(TransientShaperError::InvalidEnvelopeTime);
        }
        if self.fast_attack_ms >= self.slow_attack_ms
            || self.fast_release_ms >= self.slow_release_ms
        {
            return Err(TransientShaperError::InvalidEnvelopeOrder);
        }
        if !in_range(self.output_gain_db, -24.0, 24.0) {
            return Err(TransientShaperError::InvalidOutputGainDb);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MultibandTransientConfig {
    pub sample_rate_hz: f32,
    pub low_mid_freq_hz: f32,
    pub mid_high_freq_hz: f32,
    pub detector_mode: DetectorMode,
    pub stereo_link: bool,
    pub limiter_mode: LimiterMode,
    pub limiter_ceiling_db: f32,
    pub limiter_knee_db: f32,
    pub mix: f32,
    pub output_gain_db: f32,
    pub bypassed: bool,
    pub bands: [BandShaperConfig; 3],
}

impl Default for MultibandTransientConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            low_mid_freq_hz: 250.0,
            mid_high_freq_hz: 3_200.0,
            detector_mode: DetectorMode::Hybrid,
            stereo_link: true,
            limiter_mode: LimiterMode::SoftKnee,
            limiter_ceiling_db: -0.5,
            limiter_knee_db: 3.0,
            mix: 1.0,
            output_gain_db: 0.0,
            bypassed: false,
            bands: [
                BandShaperConfig {
                    fast_attack_ms: 2.0,
                    fast_release_ms: 40.0,
                    slow_attack_ms: 40.0,
                    slow_release_ms: 260.0,
                    ..BandShaperConfig::default()
                },
                BandShaperConfig::default(),
                BandShaperConfig {
                    fast_attack_ms: 0.6,
                    fast_release_ms: 16.0,
                    slow_attack_ms: 15.0,
                    slow_release_ms: 120.0,
                    ..BandShaperConfig::default()
                },
            ],
        }
    }
}

impl MultibandTransientConfig {
    pub fn validate(&self) -> Result<(), TransientShaperError> {
        if !in_range(self.sample_rate_hz, 8_000.0, 384_000.0) {
            return Err(TransientShaperError::InvalidSampleRate);
        }
        if !in_range(self.low_mid_freq_hz, 40.0, 4_000.0) {
            return Err(TransientShaperError::InvalidLowMidFreq);
        }
        if !in_range(self.mid_high_freq_hz, 400.0, 16_000.0) {
            return Err(TransientShaperError::InvalidMidHighFreq);
        }
        let max_freq = self.sample_rate_hz * 0.45;
        if self.low_mid_freq_hz >= self.mid_high_freq_hz
            || self.low_mid_freq_hz >= max_freq
            || self.mid_high_freq_hz >= max_freq
        {
            return Err(TransientShaperError::InvalidCrossoverOrder);
        }
        if !in_range(self.limiter_ceiling_db, -12.0, 0.0) {
            return Err(TransientShaperError::InvalidLimiterCeilingDb);
        }
        if !in_range(self.limiter_knee_db, 0.5, 12.0) {
            return Err(TransientShaperError::InvalidLimiterKneeDb);
        }
        if !in_range(self.mix, 0.0, 1.0) {
            return Err(TransientShaperError::InvalidOutputMix);
        }
        if !in_range(self.output_gain_db, -24.0, 24.0) {
            return Err(TransientShaperError::InvalidOutputGainDb);
        }
        for band in &self.bands {
            band.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct BandTelemetry {
    pub fast_env: f32,
    pub slow_env: f32,
    pub diff_env: f32,
    pub applied_gain_db: f32,
    pub peak_out: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ShaperTelemetry {
    pub bands: [BandTelemetry; 3],
    pub limiter_reduction_db: f32,
    pub max_limiter_reduction_db: f32,
    pub input_peak: f32,
    pub output_peak: f32,
    pub non_finite_sanitized: u64,
    pub processed_frames: u64,
}

#[derive(Debug, Clone, Copy, Default)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    fn butterworth_lp(freq_hz: f64, sample_rate_hz: f64) -> Self {
        let omega = 2.0 * core::f64::consts::PI * freq_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / core::f64::consts::SQRT_2;
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let one_minus_cos = 1.0 - cos_w;
        Self {
            b0: (one_minus_cos * 0.5) * inv_a0,
            b1: one_minus_cos * inv_a0,
            b2: (one_minus_cos * 0.5) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn butterworth_hp(freq_hz: f64, sample_rate_hz: f64) -> Self {
        let omega = 2.0 * core::f64::consts::PI * freq_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / core::f64::consts::SQRT_2;
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let one_plus_cos = 1.0 + cos_w;
        Self {
            b0: (one_plus_cos * 0.5) * inv_a0,
            b1: -one_plus_cos * inv_a0,
            b2: (one_plus_cos * 0.5) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn allpass_lr4_comp(freq_hz: f64, sample_rate_hz: f64) -> Self {
        let omega = 2.0 * core::f64::consts::PI * freq_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / core::f64::consts::SQRT_2;
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: (1.0 - alpha) * inv_a0,
            b1: (-2.0 * cos_w) * inv_a0,
            b2: 1.0,
            a1: (-2.0 * cos_w) * inv_a0,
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

    fn process(&mut self, coeffs: BiquadCoeffs, input: f64) -> f64 {
        let out = coeffs.b0 * input + self.z1;
        let mut z1 = coeffs.b1 * input - coeffs.a1 * out + self.z2;
        let mut z2 = coeffs.b2 * input - coeffs.a2 * out;
        if abs_f64(z1) < 1.0e-24 {
            z1 = 0.0;
        }
        if abs_f64(z2) < 1.0e-24 {
            z2 = 0.0;
        }
        self.z1 = z1;
        self.z2 = z2;
        out
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct CrossoverChannel {
    lp1_a: BiquadState,
    lp1_b: BiquadState,
    hp1_a: BiquadState,
    hp1_b: BiquadState,
    lp2_a: BiquadState,
    lp2_b: BiquadState,
    hp2_a: BiquadState,
    hp2_b: BiquadState,
    ap_low: BiquadState,
}

impl CrossoverChannel {
    fn reset(&mut self) {
        self.lp1_a.reset();
        self.lp1_b.reset();
        self.hp1_a.reset();
        self.hp1_b.reset();
        self.lp2_a.reset();
        self.lp2_b.reset();
        self.hp2_a.reset();
        self.hp2_b.reset();
        self.ap_low.reset();
    }

    fn split(&mut self, coeffs: &CrossoverCoeffs, input: f32) -> [f32; 3] {
        let x = input as f64;
        let low_raw = self
            .lp1_b
            .process(coeffs.lp1, self.lp1_a.process(coeffs.lp1, x));
        let high_mid = self
            .hp1_b
            .process(coeffs.hp1, self.hp1_a.process(coeffs.hp1, x));
        let low = self.ap_low.process(coeffs.ap2, low_raw);
        let mid = self
            .lp2_b
            .process(coeffs.lp2, self.lp2_a.process(coeffs.lp2, high_mid));
        let high = self
            .hp2_b
            .process(coeffs.hp2, self.hp2_a.process(coeffs.hp2, high_mid));
        [low as f32, mid as f32, high as f32]
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct CrossoverCoeffs {
    lp1: BiquadCoeffs,
    hp1: BiquadCoeffs,
    lp2: BiquadCoeffs,
    hp2: BiquadCoeffs,
    ap2: BiquadCoeffs,
}

impl CrossoverCoeffs {
    fn compute(low_mid_hz: f32, mid_high_hz: f32, sample_rate_hz: f32) -> Self {
        let sr = sample_rate_hz as f64;
        let f1 = low_mid_hz as f64;
        let f2 = mid_high_hz as f64;
        Self {
            lp1: BiquadCoeffs::butterworth_lp(f1, sr),
            hp1: BiquadCoeffs::butterworth_hp(f1, sr),
            lp2: BiquadCoeffs::butterworth_lp(f2, sr),
            hp2: BiquadCoeffs::butterworth_hp(f2, sr),
            ap2: BiquadCoeffs::allpass_lr4_comp(f2, sr),
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct EnvelopeDetectorCoeffs {
    fast_att: f32,
    fast_rel: f32,
    slow_att: f32,
    slow_rel: f32,
    rms_alpha: f32,
}

impl EnvelopeDetectorCoeffs {
    fn compute(cfg: &BandShaperConfig, sample_rate_hz: f32) -> Self {
        Self {
            fast_att: one_pole_coeff(cfg.fast_attack_ms, sample_rate_hz),
            fast_rel: one_pole_coeff(cfg.fast_release_ms, sample_rate_hz),
            slow_att: one_pole_coeff(cfg.slow_attack_ms, sample_rate_hz),
            slow_rel: one_pole_coeff(cfg.slow_release_ms, sample_rate_hz),
            rms_alpha: one_pole_coeff(5.0, sample_rate_hz),
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct BandChannelState {
    fast_env: f32,
    slow_env: f32,
    rms_sq: f32,
    smoothed_gain: f32,
}

impl BandChannelState {
    fn fresh() -> Self {
        Self {
            fast_env: 0.0,
            slow_env: 0.0,
            rms_sq: 0.0,
            smoothed_gain: 1.0,
        }
    }

    fn reset(&mut self) {
        self.fast_env = 0.0;
        self.slow_env = 0.0;
        self.rms_sq = 0.0;
        self.smoothed_gain = 1.0;
    }

    fn update_detector(
        &mut self,
        sample_level: f32,
        coeffs: &EnvelopeDetectorCoeffs,
        mode: DetectorMode,
    ) -> (f32, f32, f32) {
        let peak = max_f32(0.0, sample_level);
        self.rms_sq = coeffs.rms_alpha * self.rms_sq + (1.0 - coeffs.rms_alpha) * peak * peak;
        if self.rms_sq < 1.0e-20 {
            self.rms_sq = 0.0;
        }
        let rms = sqrt_f64(self.rms_sq as f64) as f32;
        let det = match mode {
            DetectorMode::Peak => peak,
            DetectorMode::Rms => rms,
            DetectorMode::Hybrid => 0.65 * peak + 0.35 * rms,
        };
        let fast_c = if det > self.fast_env {
            coeffs.fast_att
        } else {
            coeffs.fast_rel
        };
        let slow_c = if det > self.slow_env {
            coeffs.slow_att
        } else {
            coeffs.slow_rel
        };
        self.fast_env = flush_denormal(fast_c * self.fast_env + (1.0 - fast_c) * det);
        self.slow_env = flush_denormal(slow_c * self.slow_env + (1.0 - slow_c) * det);
        let diff = (self.fast_env - self.slow_env) / (self.slow_env + 1.0e-5);
        (self.fast_env, self.slow_env, diff)
    }

    fn smooth_gain(&mut self, target_gain: f32, gain_coeff: f32) -> f32 {
        self.smoothed_gain =
            flush_denormal(gain_coeff * self.smoothed_gain + (1.0 - gain_coeff) * target_gain);
        self.smoothed_gain
    }
}

pub struct MultibandTransientShaper {
    config: MultibandTransientConfig,
    crossover_coeffs: CrossoverCoeffs,
    crossover_l: CrossoverChannel,
    crossover_r: CrossoverChannel,
    detector_coeffs: [EnvelopeDetectorCoeffs; 3],
    band_l: [BandChannelState; 3],
    band_r: [BandChannelState; 3],
    gain_smooth_coeff: f32,
    bypass_smooth_coeff: f32,
    bypass_wet: f32,
    telemetry: ShaperTelemetry,
}

impl MultibandTransientShaper {
    pub fn new(config: MultibandTransientConfig) -> Result<Self, TransientShaperError> {
        config.validate()?;
        let crossover_coeffs = CrossoverCoeffs::compute(
            config.low_mid_freq_hz,
            config.mid_high_freq_hz,
            config.sample_rate_hz,
        );
        let detector_coeffs = [
            EnvelopeDetectorCoeffs::compute(&config.bands[0], config.sample_rate_hz),
            EnvelopeDetectorCoeffs::compute(&config.bands[1], config.sample_rate_hz),
            EnvelopeDetectorCoeffs::compute(&config.bands[2], config.sample_rate_hz),
        ];
        let bypass_wet = if config.bypassed { 0.0 } else { 1.0 };
        Ok(Self {
            crossover_coeffs,
            crossover_l: CrossoverChannel::default(),
            crossover_r: CrossoverChannel::default(),
            detector_coeffs,
            band_l: [
                BandChannelState::fresh(),
                BandChannelState::fresh(),
                BandChannelState::fresh(),
            ],
            band_r: [
                BandChannelState::fresh(),
                BandChannelState::fresh(),
                BandChannelState::fresh(),
            ],
            gain_smooth_coeff: one_pole_coeff(2.0, config.sample_rate_hz),
            bypass_smooth_coeff: one_pole_coeff(5.0, config.sample_rate_hz),
            bypass_wet,
            telemetry: ShaperTelemetry::default(),
            config,
        })
    }

    pub fn config(&self) -> &MultibandTransientConfig {
        &self.config
    }

    pub fn set_config(
        &mut self,
        config: MultibandTransientConfig,
    ) -> Result<(), TransientShaperError> {
        config.validate()?;
        self.config = config;
        self.recompute_coeffs();
        Ok(())
    }

    pub fn set_band_config(
        &mut self,
        band: BandId,
        config: BandShaperConfig,
    ) -> Result<(), TransientShaperError> {
        config.validate()?;
        let idx = band.index();
        self.config.bands[idx] = config;
        self.detector_coeffs[idx] =
            EnvelopeDetectorCoeffs::compute(&self.config.bands[idx], self.config.sample_rate_hz);
        Ok(())
    }

    pub fn set_bypassed(&mut self, bypassed: bool) {
        self.config.bypassed = bypassed;
    }

    pub fn set_mix(&mut self, mix: f32) -> Result<(), TransientShaperError> {
        if !in_range(mix, 0.0, 1.0) {
            return Err(TransientShaperError::InvalidOutputMix);
        }
        self.config.mix = mix;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.crossover_l.reset();
        self.crossover_r.reset();
        for idx in 0..3 {
            self.band_l[idx].reset();
            self.band_r[idx].reset();
        }
        self.bypass_wet = if self.config.bypassed { 0.0 } else { 1.0 };
        self.telemetry = ShaperTelemetry::default();
    }

    pub fn telemetry(&self) -> ShaperTelemetry {
        self.telemetry
    }

    pub fn process_sample_mono(&mut self, input: f32) -> f32 {
        let (out_l, _) = self.process_sample_stereo(input, input);
        out_l
    }

    pub fn process_sample_stereo(&mut self, left: f32, right: f32) -> (f32, f32) {
        let (dry_l, bad_l) = sanitize_f32(left);
        let (dry_r, bad_r) = sanitize_f32(right);
        if bad_l {
            self.telemetry.non_finite_sanitized =
                self.telemetry.non_finite_sanitized.saturating_add(1);
        }
        if bad_r {
            self.telemetry.non_finite_sanitized =
                self.telemetry.non_finite_sanitized.saturating_add(1);
        }

        let in_peak = max_f32(abs_f32(dry_l), abs_f32(dry_r));
        if in_peak > self.telemetry.input_peak {
            self.telemetry.input_peak = in_peak;
        }

        let bands_l = self.crossover_l.split(&self.crossover_coeffs, dry_l);
        let bands_r = self.crossover_r.split(&self.crossover_coeffs, dry_r);

        let any_solo = self.config.bands.iter().any(|b| b.solo);
        let mut sum_l = 0.0_f32;
        let mut sum_r = 0.0_f32;

        for idx in 0..3 {
            let bcfg = &self.config.bands[idx];
            let coeffs = &self.detector_coeffs[idx];
            let active = !bcfg.mute && (!any_solo || bcfg.solo);

            let (sl, sr) = if !active {
                self.telemetry.bands[idx].peak_out = 0.0;
                self.telemetry.bands[idx].applied_gain_db = -96.0;
                (0.0, 0.0)
            } else if !bcfg.enabled {
                let g = db_to_linear(bcfg.output_gain_db);
                let out_l = bands_l[idx] * g;
                let out_r = bands_r[idx] * g;
                self.telemetry.bands[idx].applied_gain_db = bcfg.output_gain_db;
                self.telemetry.bands[idx].peak_out = max_f32(abs_f32(out_l), abs_f32(out_r));
                (out_l, out_r)
            } else if self.config.stereo_link {
                let linked_level = max_f32(abs_f32(bands_l[idx]), abs_f32(bands_r[idx]));
                let (fast, slow, diff) = self.band_l[idx].update_detector(
                    linked_level,
                    coeffs,
                    self.config.detector_mode,
                );
                let target_db = compute_shaper_gain_db(diff, bcfg);
                let target_lin = db_to_linear(target_db);
                let gain = self.band_l[idx].smooth_gain(target_lin, self.gain_smooth_coeff);
                self.band_r[idx].fast_env = fast;
                self.band_r[idx].slow_env = slow;
                self.band_r[idx].smoothed_gain = gain;
                let out_l = bands_l[idx] * gain;
                let out_r = bands_r[idx] * gain;
                self.telemetry.bands[idx] = BandTelemetry {
                    fast_env: fast,
                    slow_env: slow,
                    diff_env: diff,
                    applied_gain_db: linear_to_db(max_f32(gain, 1.0e-5)),
                    peak_out: max_f32(abs_f32(out_l), abs_f32(out_r)),
                };
                (out_l, out_r)
            } else {
                let (fast_l, slow_l, diff_l) = self.band_l[idx].update_detector(
                    abs_f32(bands_l[idx]),
                    coeffs,
                    self.config.detector_mode,
                );
                let (fast_r, slow_r, diff_r) = self.band_r[idx].update_detector(
                    abs_f32(bands_r[idx]),
                    coeffs,
                    self.config.detector_mode,
                );
                let gain_l = self.band_l[idx].smooth_gain(
                    db_to_linear(compute_shaper_gain_db(diff_l, bcfg)),
                    self.gain_smooth_coeff,
                );
                let gain_r = self.band_r[idx].smooth_gain(
                    db_to_linear(compute_shaper_gain_db(diff_r, bcfg)),
                    self.gain_smooth_coeff,
                );
                let out_l = bands_l[idx] * gain_l;
                let out_r = bands_r[idx] * gain_r;
                self.telemetry.bands[idx] = BandTelemetry {
                    fast_env: max_f32(fast_l, fast_r),
                    slow_env: max_f32(slow_l, slow_r),
                    diff_env: 0.5 * (diff_l + diff_r),
                    applied_gain_db: linear_to_db(max_f32(0.5 * (gain_l + gain_r), 1.0e-5)),
                    peak_out: max_f32(abs_f32(out_l), abs_f32(out_r)),
                };
                (out_l, out_r)
            };

            sum_l += sl;
            sum_r += sr;
        }

        let master_gain = db_to_linear(self.config.output_gain_db);
        let pre_lim_l = sum_l * master_gain;
        let pre_lim_r = sum_r * master_gain;

        let (lim_l, lim_r, reduction_db) = self.apply_limiter(pre_lim_l, pre_lim_r);
        self.telemetry.limiter_reduction_db = reduction_db;
        if reduction_db > self.telemetry.max_limiter_reduction_db {
            self.telemetry.max_limiter_reduction_db = reduction_db;
        }

        let mix = self.config.mix;
        let wet_l = dry_l * (1.0 - mix) + lim_l * mix;
        let wet_r = dry_r * (1.0 - mix) + lim_r * mix;

        let bypass_target = if self.config.bypassed { 0.0 } else { 1.0 };
        self.bypass_wet = self.bypass_smooth_coeff * self.bypass_wet
            + (1.0 - self.bypass_smooth_coeff) * bypass_target;
        let out_l_raw = dry_l * (1.0 - self.bypass_wet) + wet_l * self.bypass_wet;
        let out_r_raw = dry_r * (1.0 - self.bypass_wet) + wet_r * self.bypass_wet;

        let (out_l, bad_out_l) = sanitize_f32(out_l_raw);
        let (out_r, bad_out_r) = sanitize_f32(out_r_raw);
        if bad_out_l {
            self.telemetry.non_finite_sanitized =
                self.telemetry.non_finite_sanitized.saturating_add(1);
        }
        if bad_out_r {
            self.telemetry.non_finite_sanitized =
                self.telemetry.non_finite_sanitized.saturating_add(1);
        }

        let out_peak = max_f32(abs_f32(out_l), abs_f32(out_r));
        if out_peak > self.telemetry.output_peak {
            self.telemetry.output_peak = out_peak;
        }
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);
        (out_l, out_r)
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), TransientShaperError> {
        if left.len() != right.len() {
            return Err(TransientShaperError::BufferLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_sample_stereo(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    fn recompute_coeffs(&mut self) {
        self.crossover_coeffs = CrossoverCoeffs::compute(
            self.config.low_mid_freq_hz,
            self.config.mid_high_freq_hz,
            self.config.sample_rate_hz,
        );
        for idx in 0..3 {
            self.detector_coeffs[idx] = EnvelopeDetectorCoeffs::compute(
                &self.config.bands[idx],
                self.config.sample_rate_hz,
            );
        }
        self.gain_smooth_coeff = one_pole_coeff(2.0, self.config.sample_rate_hz);
        self.bypass_smooth_coeff = one_pole_coeff(5.0, self.config.sample_rate_hz);
    }

    fn apply_limiter(&self, left: f32, right: f32) -> (f32, f32, f32) {
        match self.config.limiter_mode {
            LimiterMode::Off => (left, right, 0.0),
            LimiterMode::SoftTanh => {
                let ceiling = max_f32(db_to_linear(self.config.limiter_ceiling_db), 1.0e-4);
                let pre_peak = max_f32(abs_f32(left), abs_f32(right));
                let out_l = ceiling * tanh_f32(left / ceiling);
                let out_r = ceiling * tanh_f32(right / ceiling);
                let post_peak = max_f32(abs_f32(out_l), abs_f32(out_r));
                let gr_db = if pre_peak > 1.0e-5 && post_peak < pre_peak {
                    linear_to_db(pre_peak / max_f32(post_peak, 1.0e-5))
                } else {
                    0.0
                };
                (out_l, out_r, gr_db)
            }
            LimiterMode::SoftKnee => {
                let ceiling = max_f32(db_to_linear(self.config.limiter_ceiling_db), 1.0e-4);
                let knee_start_db = self.config.limiter_ceiling_db - self.config.limiter_knee_db;
                let knee_start = max_f32(db_to_linear(knee_start_db), 1.0e-5);
                let pre_peak = max_f32(abs_f32(left), abs_f32(right));
                if pre_peak <= knee_start {
                    return (left, right, 0.0);
                }
                let span = max_f32(ceiling - knee_start, 1.0e-5);
                let over = pre_peak - knee_start;
                let compressed = knee_start + span * tanh_f32(over / span);
                let scale = compressed / pre_peak;
                let gr_db = linear_to_db(pre_peak / max_f32(compressed, 1.0e-5));
                (left * scale, right * scale, max_f32(gr_db, 0.0))
            }
        }
    }
}

fn compute_shaper_gain_db(diff: f32, cfg: &BandShaperConfig) -> f32 {
    let attack_act = clamp_f32(diff * cfg.sensitivity, 0.0, 1.0);
    let sustain_act = clamp_f32(-diff * cfg.sensitivity, 0.0, 1.0);
    attack_act * cfg.attack_db + sustain_act * cfg.sustain_db + cfg.output_gain_db
}

fn in_range(value: f32, lo: f32, hi: f32) -> bool {
    value.is_finite() && value >= lo && value <= hi
}

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn min_f32(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}

fn max_f32(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    min_f32(max_f32(x, lo), hi)
}

fn flush_denormal(x: f32) -> f32 {
    if abs_f32(x) < 1.0e-20 { 0.0 } else { x }
}

fn sanitize_f32(x: f32) -> (f32, bool) {
    if !x.is_finite() {
        return (0.0, true);
    }
    (flush_denormal(x), false)
}

fn one_pole_coeff(time_ms: f32, sample_rate_hz: f32) -> f32 {
    let tau_samples = max_f32(time_ms * 0.001 * sample_rate_hz, 0.05);
    clamp_f32(exp_f32(-1.0 / tau_samples), 0.0, 0.99999)
}

fn db_to_linear(db: f32) -> f32 {
    exp_f32(db * (core::f32::consts::LN_10 / 20.0))
}

fn linear_to_db(linear: f32) -> f32 {
    let x = max_f32(linear, 1.0e-12) as f64;
    let ln_x = ln_f64(x);
    (ln_x * (20.0 / core::f64::consts::LN_10)) as f32
}

fn tanh_f32(x: f32) -> f32 {
    if x >= 6.0 {
        return 1.0;
    }
    if x <= -6.0 {
        return -1.0;
    }
    let e2x = exp_f64((x as f64) * 2.0);
    ((e2x - 1.0) / (e2x + 1.0)) as f32
}

fn exp_f32(x: f32) -> f32 {
    exp_f64(x as f64) as f32
}

fn exp_f64(x: f64) -> f64 {
    if x <= -700.0 {
        return 0.0;
    }
    if x >= 700.0 {
        return f64::MAX;
    }
    let ln2 = core::f64::consts::LN_2;
    let inv_ln2 = core::f64::consts::LOG2_E;
    let k_float = (x * inv_ln2) + if x >= 0.0 { 0.5 } else { -0.5 };
    let k = k_float as i32;
    let r = x - (k as f64) * ln2;
    let mut term = 1.0_f64;
    let mut sum = 1.0_f64;
    let mut n = 1;
    while n <= 16 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    scale_pow2(sum, k)
}

fn scale_pow2(value: f64, exp2: i32) -> f64 {
    let mut v = value;
    let mut e = exp2;
    while e >= 30 {
        v *= 1_073_741_824.0;
        e -= 30;
    }
    while e <= -30 {
        v /= 1_073_741_824.0;
        e += 30;
    }
    if e > 0 {
        v * ((1_u64 << (e as u32)) as f64)
    } else if e < 0 {
        v / ((1_u64 << ((-e) as u32)) as f64)
    } else {
        v
    }
}

fn ln_f64(x: f64) -> f64 {
    let mut m = x;
    let mut k = 0_i32;
    while m >= 2.0 {
        m *= 0.5;
        k += 1;
    }
    while m < 1.0 {
        m *= 2.0;
        k -= 1;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut term = y;
    let mut sum = 0.0_f64;
    let mut n = 1_u32;
    while n <= 23 {
        sum += term / (n as f64);
        term *= y2;
        n += 2;
    }
    2.0 * sum + (k as f64) * core::f64::consts::LN_2
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut g = if x > 1.0 { x } else { 1.0 };
    let mut iter = 0;
    while iter < 16 {
        g = 0.5 * (g + x / g);
        iter += 1;
    }
    g
}

fn sin_cos_f64(angle: f64) -> (f64, f64) {
    let two_pi = core::f64::consts::TAU;
    let pi = core::f64::consts::PI;
    let mut x = angle;
    if x >= two_pi || x <= -two_pi {
        let turns = (x / two_pi) as i64;
        x -= (turns as f64) * two_pi;
    }
    if x > pi {
        x -= two_pi;
    } else if x < -pi {
        x += two_pi;
    }
    let x2 = x * x;
    let mut sin_term = x;
    let mut sin_sum = x;
    let mut cos_term = 1.0_f64;
    let mut cos_sum = 1.0_f64;
    let mut k = 1_u32;
    while k <= 12 {
        sin_term *= -x2 / ((2 * k) * (2 * k + 1)) as f64;
        sin_sum += sin_term;
        cos_term *= -x2 / ((2 * k - 1) * (2 * k)) as f64;
        cos_sum += cos_term;
        k += 1;
    }
    (sin_sum, cos_sum)
}

#[cfg(test)]
mod tests;
