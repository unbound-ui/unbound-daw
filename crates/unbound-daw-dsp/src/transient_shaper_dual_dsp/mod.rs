use core::error::Error;
use core::fmt;

const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CROSSOVER_HZ: f64 = 80.0;
const MAX_CROSSOVER_HZ: f64 = 8_000.0;
const MIN_TIME_FAST_ATTACK_MS: f64 = 0.05;
const MAX_TIME_FAST_ATTACK_MS: f64 = 20.0;
const MIN_TIME_FAST_RELEASE_MS: f64 = 5.0;
const MAX_TIME_FAST_RELEASE_MS: f64 = 200.0;
const MIN_TIME_SLOW_ATTACK_MS: f64 = 10.0;
const MAX_TIME_SLOW_ATTACK_MS: f64 = 300.0;
const MIN_TIME_SLOW_RELEASE_MS: f64 = 50.0;
const MAX_TIME_SLOW_RELEASE_MS: f64 = 1_500.0;
const MIN_OUTPUT_GAIN_DB: f64 = -24.0;
const MAX_OUTPUT_GAIN_DB: f64 = 24.0;
const MIN_SMOOTHING_MS: f64 = 0.5;
const MAX_SMOOTHING_MS: f64 = 50.0;
const MAX_SHAPING_DB: f64 = 18.0;
const SOFT_CLIP_KNEE_START: f64 = 0.85;
const SOFT_CLIP_CEILING: f64 = 0.966;
const DENORMAL_FLOOR: f64 = 1.0e-30;
const DB_LINEAR_FLOOR: f64 = 1.0e-12;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const LN_10_OVER_20: f64 = LN_10 / 20.0;
const TWENTY_OVER_LN_10: f64 = 20.0 / LN_10;
const PI: f64 = core::f64::consts::PI;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DualBandMode {
    FullBand,
    DualBand,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StereoLinkMode {
    Linked,
    Independent,
    MidSide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransientShaperError {
    InvalidSampleRate,
    InvalidBandAmount,
    InvalidAttackTime,
    InvalidReleaseTime,
    InvalidCrossoverFrequency,
    InvalidOutputGain,
    InvalidDryWet,
    InvalidSmoothingTime,
    MismatchedChannelLength,
    OddInterleavedLength,
}

impl fmt::Display for TransientShaperError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::InvalidSampleRate => "采样率必须是介于 8000 至 384000 Hz 之间的有限数值",
            Self::InvalidBandAmount => "起音或延音塑形量必须是介于 -1.0 至 1.0 之间的有限数值",
            Self::InvalidAttackTime => "起音时间常数超出合法范围或慢速起音小于快速起音",
            Self::InvalidReleaseTime => "释放时间常数超出合法范围或慢速释放小于快速释放",
            Self::InvalidCrossoverFrequency => {
                "分频点频率必须是介于 80 至 8000 Hz 且低于奈奎斯特频率 45% 的有限数值"
            }
            Self::InvalidOutputGain => "输出增益必须是介于 -24.0 至 24.0 dB 之间的有限数值",
            Self::InvalidDryWet => "干湿比必须是介于 0.0 至 1.0 之间的有限数值",
            Self::InvalidSmoothingTime => "参数平滑时间必须是介于 0.5 至 50.0 ms 之间的有限数值",
            Self::MismatchedChannelLength => "左右声道缓冲区长度不一致",
            Self::OddInterleavedLength => "交错立体声缓冲区长度必须为偶数",
        };
        f.write_str(msg)
    }
}

impl Error for TransientShaperError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandShapeParams {
    pub attack_amount: f64,
    pub sustain_amount: f64,
    pub fast_attack_ms: f64,
    pub fast_release_ms: f64,
    pub slow_attack_ms: f64,
    pub slow_release_ms: f64,
}

impl Default for BandShapeParams {
    fn default() -> Self {
        Self {
            attack_amount: 0.0,
            sustain_amount: 0.0,
            fast_attack_ms: 1.0,
            fast_release_ms: 35.0,
            slow_attack_ms: 40.0,
            slow_release_ms: 260.0,
        }
    }
}

impl BandShapeParams {
    pub fn validate(&self) -> Result<(), TransientShaperError> {
        if !in_range_finite(self.attack_amount, -1.0, 1.0)
            || !in_range_finite(self.sustain_amount, -1.0, 1.0)
        {
            return Err(TransientShaperError::InvalidBandAmount);
        }
        if !in_range_finite(
            self.fast_attack_ms,
            MIN_TIME_FAST_ATTACK_MS,
            MAX_TIME_FAST_ATTACK_MS,
        ) || !in_range_finite(
            self.slow_attack_ms,
            MIN_TIME_SLOW_ATTACK_MS,
            MAX_TIME_SLOW_ATTACK_MS,
        ) || self.slow_attack_ms <= self.fast_attack_ms
        {
            return Err(TransientShaperError::InvalidAttackTime);
        }
        if !in_range_finite(
            self.fast_release_ms,
            MIN_TIME_FAST_RELEASE_MS,
            MAX_TIME_FAST_RELEASE_MS,
        ) || !in_range_finite(
            self.slow_release_ms,
            MIN_TIME_SLOW_RELEASE_MS,
            MAX_TIME_SLOW_RELEASE_MS,
        ) || self.slow_release_ms <= self.fast_release_ms
        {
            return Err(TransientShaperError::InvalidReleaseTime);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransientShaperConfig {
    pub mode: DualBandMode,
    pub link_mode: StereoLinkMode,
    pub crossover_hz: f64,
    pub low_band: BandShapeParams,
    pub high_band: BandShapeParams,
    pub output_gain_db: f64,
    pub dry_wet: f64,
    pub smoothing_ms: f64,
    pub soft_clip_protect: bool,
}

impl Default for TransientShaperConfig {
    fn default() -> Self {
        Self {
            mode: DualBandMode::DualBand,
            link_mode: StereoLinkMode::Linked,
            crossover_hz: 1_200.0,
            low_band: BandShapeParams {
                attack_amount: 0.0,
                sustain_amount: 0.0,
                fast_attack_ms: 2.0,
                fast_release_ms: 50.0,
                slow_attack_ms: 60.0,
                slow_release_ms: 350.0,
            },
            high_band: BandShapeParams::default(),
            output_gain_db: 0.0,
            dry_wet: 1.0,
            smoothing_ms: 5.0,
            soft_clip_protect: true,
        }
    }
}

impl TransientShaperConfig {
    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), TransientShaperError> {
        if !in_range_finite(sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ) {
            return Err(TransientShaperError::InvalidSampleRate);
        }
        let max_allowed_crossover = min_f64(MAX_CROSSOVER_HZ, sample_rate_hz * 0.45);
        if !in_range_finite(self.crossover_hz, MIN_CROSSOVER_HZ, max_allowed_crossover) {
            return Err(TransientShaperError::InvalidCrossoverFrequency);
        }
        self.low_band.validate()?;
        self.high_band.validate()?;
        if !in_range_finite(self.output_gain_db, MIN_OUTPUT_GAIN_DB, MAX_OUTPUT_GAIN_DB) {
            return Err(TransientShaperError::InvalidOutputGain);
        }
        if !in_range_finite(self.dry_wet, 0.0, 1.0) {
            return Err(TransientShaperError::InvalidDryWet);
        }
        if !in_range_finite(self.smoothing_ms, MIN_SMOOTHING_MS, MAX_SMOOTHING_MS) {
            return Err(TransientShaperError::InvalidSmoothingTime);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransientShaperTelemetry {
    pub peak_attack_gain_db: f64,
    pub peak_sustain_gain_db: f64,
    pub max_output_abs: f64,
    pub clipped_samples: u64,
    pub low_band_peak: f64,
    pub high_band_peak: f64,
    pub processed_frames: u64,
}

impl Default for TransientShaperTelemetry {
    fn default() -> Self {
        Self {
            peak_attack_gain_db: 0.0,
            peak_sustain_gain_db: 0.0,
            max_output_abs: 0.0,
            clipped_samples: 0,
            low_band_peak: 0.0,
            high_band_peak: 0.0,
            processed_frames: 0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleSmoother {
    value: f64,
    target: f64,
    coeff: f64,
}

impl OnePoleSmoother {
    fn new(initial: f64, tau_ms: f64, sample_rate_hz: f64) -> Self {
        Self {
            value: initial,
            target: initial,
            coeff: time_coeff(tau_ms, sample_rate_hz),
        }
    }

    fn set_target(&mut self, target: f64, tau_ms: f64, sample_rate_hz: f64) {
        self.target = target;
        self.coeff = time_coeff(tau_ms, sample_rate_hz);
    }

    fn snap(&mut self, value: f64) {
        self.value = value;
        self.target = value;
    }

    fn next(&mut self) -> f64 {
        let delta = self.target - self.value;
        self.value = flush_denormal(self.value + delta * self.coeff);
        self.value
    }
}

#[derive(Debug, Clone, Copy)]
struct CrossoverFilter {
    state: f64,
    coeff: f64,
}

impl CrossoverFilter {
    fn new(crossover_hz: f64, sample_rate_hz: f64) -> Self {
        Self {
            state: 0.0,
            coeff: crossover_coeff(crossover_hz, sample_rate_hz),
        }
    }

    fn set_freq(&mut self, crossover_hz: f64, sample_rate_hz: f64) {
        self.coeff = crossover_coeff(crossover_hz, sample_rate_hz);
    }

    fn reset(&mut self) {
        self.state = 0.0;
    }

    fn split(&mut self, input: f64) -> (f64, f64) {
        let x = sanitize_f64(input);
        let lp = flush_denormal(self.state + (x - self.state) * self.coeff);
        self.state = lp;
        let hp = x - lp;
        (lp, hp)
    }
}

#[derive(Debug, Clone, Copy)]
struct EnvelopeTracker {
    fast_env: f64,
    slow_attack_env: f64,
    fast_sustain_env: f64,
    slow_release_env: f64,
    smoothed_gain_db: f64,
}

impl EnvelopeTracker {
    fn zero() -> Self {
        Self {
            fast_env: 0.0,
            slow_attack_env: 0.0,
            fast_sustain_env: 0.0,
            slow_release_env: 0.0,
            smoothed_gain_db: 0.0,
        }
    }

    fn reset(&mut self) {
        *self = Self::zero();
    }

    fn step(
        &mut self,
        level: f64,
        coeffs: BandCoeffs,
        attack_amount: f64,
        sustain_amount: f64,
        slew_coeff: f64,
    ) -> (f64, f64, f64) {
        let abs_level = max_f64(sanitize_f64(level), 0.0);

        let fast_c = if abs_level > self.fast_env {
            coeffs.fast_attack
        } else {
            coeffs.fast_release
        };
        self.fast_env = flush_denormal(self.fast_env + (abs_level - self.fast_env) * fast_c);

        let slow_atk_c = if abs_level > self.slow_attack_env {
            coeffs.slow_attack
        } else {
            coeffs.fast_release
        };
        self.slow_attack_env =
            flush_denormal(self.slow_attack_env + (abs_level - self.slow_attack_env) * slow_atk_c);

        let fast_sus_c = if abs_level > self.fast_sustain_env {
            coeffs.fast_attack
        } else {
            coeffs.fast_release
        };
        self.fast_sustain_env = flush_denormal(
            self.fast_sustain_env + (abs_level - self.fast_sustain_env) * fast_sus_c,
        );

        let slow_rel_c = if abs_level > self.slow_release_env {
            coeffs.fast_attack
        } else {
            coeffs.slow_release
        };
        self.slow_release_env = flush_denormal(
            self.slow_release_env + (abs_level - self.slow_release_env) * slow_rel_c,
        );

        let attack_diff = max_f64(self.fast_env - self.slow_attack_env, 0.0);
        let attack_norm = attack_diff / (self.slow_attack_env + 1.0e-4);
        let attack_ratio = clamp_f64(attack_norm, 0.0, 1.0);

        let sustain_diff = max_f64(self.slow_release_env - self.fast_sustain_env, 0.0);
        let sustain_norm = sustain_diff / (self.slow_release_env + 1.0e-4);
        let sustain_ratio = clamp_f64(sustain_norm, 0.0, 1.0);

        let attack_db = attack_amount * attack_ratio * MAX_SHAPING_DB;
        let sustain_db = sustain_amount * sustain_ratio * MAX_SHAPING_DB;
        let target_db = clamp_f64(attack_db + sustain_db, -MAX_SHAPING_DB, MAX_SHAPING_DB);

        self.smoothed_gain_db = flush_denormal(
            self.smoothed_gain_db + (target_db - self.smoothed_gain_db) * slew_coeff,
        );
        let gain_linear = db_to_linear(self.smoothed_gain_db);
        (gain_linear, attack_db, sustain_db)
    }
}

#[derive(Debug, Clone, Copy)]
struct BandCoeffs {
    fast_attack: f64,
    fast_release: f64,
    slow_attack: f64,
    slow_release: f64,
}

impl BandCoeffs {
    fn from_params(params: BandShapeParams, sample_rate_hz: f64) -> Self {
        Self {
            fast_attack: time_coeff(params.fast_attack_ms, sample_rate_hz),
            fast_release: time_coeff(params.fast_release_ms, sample_rate_hz),
            slow_attack: time_coeff(params.slow_attack_ms, sample_rate_hz),
            slow_release: time_coeff(params.slow_release_ms, sample_rate_hz),
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct BandProcessor {
    coeffs: BandCoeffs,
    tracker_a: EnvelopeTracker,
    tracker_b: EnvelopeTracker,
    attack_smoother: OnePoleSmoother,
    sustain_smoother: OnePoleSmoother,
}

impl BandProcessor {
    fn new(params: BandShapeParams, smoothing_ms: f64, sample_rate_hz: f64) -> Self {
        Self {
            coeffs: BandCoeffs::from_params(params, sample_rate_hz),
            tracker_a: EnvelopeTracker::zero(),
            tracker_b: EnvelopeTracker::zero(),
            attack_smoother: OnePoleSmoother::new(
                params.attack_amount,
                smoothing_ms,
                sample_rate_hz,
            ),
            sustain_smoother: OnePoleSmoother::new(
                params.sustain_amount,
                smoothing_ms,
                sample_rate_hz,
            ),
        }
    }

    fn update_params(&mut self, params: BandShapeParams, smoothing_ms: f64, sample_rate_hz: f64) {
        self.coeffs = BandCoeffs::from_params(params, sample_rate_hz);
        self.attack_smoother
            .set_target(params.attack_amount, smoothing_ms, sample_rate_hz);
        self.sustain_smoother
            .set_target(params.sustain_amount, smoothing_ms, sample_rate_hz);
    }

    fn reset(&mut self) {
        self.tracker_a.reset();
        self.tracker_b.reset();
    }

    fn process_stereo(
        &mut self,
        left: f64,
        right: f64,
        link_mode: StereoLinkMode,
        slew_coeff: f64,
    ) -> (f64, f64, f64, f64) {
        let atk = self.attack_smoother.next();
        let sus = self.sustain_smoother.next();

        if abs_f64(atk) <= 1.0e-9
            && abs_f64(sus) <= 1.0e-9
            && abs_f64(self.tracker_a.smoothed_gain_db) <= 1.0e-6
            && abs_f64(self.tracker_b.smoothed_gain_db) <= 1.0e-6
        {
            return (left, right, 0.0, 0.0);
        }

        match link_mode {
            StereoLinkMode::Linked => {
                let det = max_f64(abs_f64(left), abs_f64(right));
                let (gain, atk_db, sus_db) =
                    self.tracker_a.step(det, self.coeffs, atk, sus, slew_coeff);
                (left * gain, right * gain, atk_db, sus_db)
            }
            StereoLinkMode::Independent => {
                let (gain_l, atk_l, sus_l) =
                    self.tracker_a
                        .step(abs_f64(left), self.coeffs, atk, sus, slew_coeff);
                let (gain_r, atk_r, sus_r) =
                    self.tracker_b
                        .step(abs_f64(right), self.coeffs, atk, sus, slew_coeff);
                let atk_db = if abs_f64(atk_l) >= abs_f64(atk_r) {
                    atk_l
                } else {
                    atk_r
                };
                let sus_db = if abs_f64(sus_l) >= abs_f64(sus_r) {
                    sus_l
                } else {
                    sus_r
                };
                (left * gain_l, right * gain_r, atk_db, sus_db)
            }
            StereoLinkMode::MidSide => {
                let mid = 0.5 * (left + right);
                let side = 0.5 * (left - right);
                let (gain_m, atk_m, sus_m) =
                    self.tracker_a
                        .step(abs_f64(mid), self.coeffs, atk, sus, slew_coeff);
                let (gain_s, atk_s, sus_s) =
                    self.tracker_b
                        .step(abs_f64(side), self.coeffs, atk, sus, slew_coeff);
                let out_m = mid * gain_m;
                let out_s = side * gain_s;
                let atk_db = if abs_f64(atk_m) >= abs_f64(atk_s) {
                    atk_m
                } else {
                    atk_s
                };
                let sus_db = if abs_f64(sus_m) >= abs_f64(sus_s) {
                    sus_m
                } else {
                    sus_s
                };
                (out_m + out_s, out_m - out_s, atk_db, sus_db)
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct DualTransientShaper {
    sample_rate_hz: f64,
    config: TransientShaperConfig,
    crossover_l: CrossoverFilter,
    crossover_r: CrossoverFilter,
    low_band: BandProcessor,
    high_band: BandProcessor,
    output_gain_smoother: OnePoleSmoother,
    dry_wet_smoother: OnePoleSmoother,
    gain_slew_coeff: f64,
    telemetry: TransientShaperTelemetry,
}

impl DualTransientShaper {
    pub fn new(
        config: TransientShaperConfig,
        sample_rate_hz: f64,
    ) -> Result<Self, TransientShaperError> {
        config.validate(sample_rate_hz)?;
        Ok(Self {
            sample_rate_hz,
            crossover_l: CrossoverFilter::new(config.crossover_hz, sample_rate_hz),
            crossover_r: CrossoverFilter::new(config.crossover_hz, sample_rate_hz),
            low_band: BandProcessor::new(config.low_band, config.smoothing_ms, sample_rate_hz),
            high_band: BandProcessor::new(config.high_band, config.smoothing_ms, sample_rate_hz),
            output_gain_smoother: OnePoleSmoother::new(
                db_to_linear(config.output_gain_db),
                config.smoothing_ms,
                sample_rate_hz,
            ),
            dry_wet_smoother: OnePoleSmoother::new(
                config.dry_wet,
                config.smoothing_ms,
                sample_rate_hz,
            ),
            gain_slew_coeff: time_coeff(0.5, sample_rate_hz),
            telemetry: TransientShaperTelemetry::default(),
            config,
        })
    }

    pub fn with_default_sample_rate() -> Result<Self, TransientShaperError> {
        Self::new(TransientShaperConfig::default(), DEFAULT_SAMPLE_RATE_HZ)
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn config(&self) -> TransientShaperConfig {
        self.config
    }

    pub fn telemetry(&self) -> TransientShaperTelemetry {
        self.telemetry
    }

    pub fn reset_telemetry(&mut self) {
        self.telemetry = TransientShaperTelemetry::default();
    }

    pub fn latency_samples(&self) -> usize {
        0
    }

    pub fn update_config(
        &mut self,
        config: TransientShaperConfig,
    ) -> Result<(), TransientShaperError> {
        config.validate(self.sample_rate_hz)?;
        self.crossover_l
            .set_freq(config.crossover_hz, self.sample_rate_hz);
        self.crossover_r
            .set_freq(config.crossover_hz, self.sample_rate_hz);
        self.low_band
            .update_params(config.low_band, config.smoothing_ms, self.sample_rate_hz);
        self.high_band
            .update_params(config.high_band, config.smoothing_ms, self.sample_rate_hz);
        self.output_gain_smoother.set_target(
            db_to_linear(config.output_gain_db),
            config.smoothing_ms,
            self.sample_rate_hz,
        );
        self.dry_wet_smoother
            .set_target(config.dry_wet, config.smoothing_ms, self.sample_rate_hz);
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.crossover_l.reset();
        self.crossover_r.reset();
        self.low_band.reset();
        self.high_band.reset();
        self.low_band
            .attack_smoother
            .snap(self.config.low_band.attack_amount);
        self.low_band
            .sustain_smoother
            .snap(self.config.low_band.sustain_amount);
        self.high_band
            .attack_smoother
            .snap(self.config.high_band.attack_amount);
        self.high_band
            .sustain_smoother
            .snap(self.config.high_band.sustain_amount);
        self.output_gain_smoother
            .snap(db_to_linear(self.config.output_gain_db));
        self.dry_wet_smoother.snap(self.config.dry_wet);
        self.telemetry = TransientShaperTelemetry::default();
    }

    pub fn process_sample_f64(&mut self, left: f64, right: f64) -> (f64, f64) {
        let dry_l = sanitize_f64(left);
        let dry_r = sanitize_f64(right);

        let (wet_l, wet_r, atk_db, sus_db, low_peak, high_peak) = match self.config.mode {
            DualBandMode::FullBand => {
                let (out_l, out_r, atk, sus) = self.high_band.process_stereo(
                    dry_l,
                    dry_r,
                    self.config.link_mode,
                    self.gain_slew_coeff,
                );
                let peak = max_f64(abs_f64(out_l), abs_f64(out_r));
                (out_l, out_r, atk, sus, 0.0, peak)
            }
            DualBandMode::DualBand => {
                let (low_l, high_l) = self.crossover_l.split(dry_l);
                let (low_r, high_r) = self.crossover_r.split(dry_r);

                let (out_low_l, out_low_r, low_atk, low_sus) = self.low_band.process_stereo(
                    low_l,
                    low_r,
                    self.config.link_mode,
                    self.gain_slew_coeff,
                );
                let (out_high_l, out_high_r, high_atk, high_sus) = self.high_band.process_stereo(
                    high_l,
                    high_r,
                    self.config.link_mode,
                    self.gain_slew_coeff,
                );

                let atk = if abs_f64(low_atk) >= abs_f64(high_atk) {
                    low_atk
                } else {
                    high_atk
                };
                let sus = if abs_f64(low_sus) >= abs_f64(high_sus) {
                    low_sus
                } else {
                    high_sus
                };
                let low_peak = max_f64(abs_f64(out_low_l), abs_f64(out_low_r));
                let high_peak = max_f64(abs_f64(out_high_l), abs_f64(out_high_r));
                (
                    out_low_l + out_high_l,
                    out_low_r + out_high_r,
                    atk,
                    sus,
                    low_peak,
                    high_peak,
                )
            }
        };

        let out_gain = self.output_gain_smoother.next();
        let mix = clamp_f64(self.dry_wet_smoother.next(), 0.0, 1.0);
        let dry_mix = 1.0 - mix;

        let mut out_l = (dry_l * dry_mix + wet_l * mix) * out_gain;
        let mut out_r = (dry_r * dry_mix + wet_r * mix) * out_gain;

        let mut clipped = false;
        if self.config.soft_clip_protect {
            let (sl, cl) = soft_clip_protect(out_l);
            let (sr, cr) = soft_clip_protect(out_r);
            out_l = sl;
            out_r = sr;
            clipped = cl || cr;
        }

        out_l = sanitize_f64(out_l);
        out_r = sanitize_f64(out_r);

        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);
        if abs_f64(atk_db) > abs_f64(self.telemetry.peak_attack_gain_db) {
            self.telemetry.peak_attack_gain_db = atk_db;
        }
        if abs_f64(sus_db) > abs_f64(self.telemetry.peak_sustain_gain_db) {
            self.telemetry.peak_sustain_gain_db = sus_db;
        }
        let out_peak = max_f64(abs_f64(out_l), abs_f64(out_r));
        if out_peak > self.telemetry.max_output_abs {
            self.telemetry.max_output_abs = out_peak;
        }
        if low_peak > self.telemetry.low_band_peak {
            self.telemetry.low_band_peak = low_peak;
        }
        if high_peak > self.telemetry.high_band_peak {
            self.telemetry.high_band_peak = high_peak;
        }
        if clipped {
            self.telemetry.clipped_samples = self.telemetry.clipped_samples.saturating_add(1);
        }

        (out_l, out_r)
    }

    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let (out_l, out_r) = self.process_sample_f64(f64::from(left), f64::from(right));
        (out_l as f32, out_r as f32)
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), TransientShaperError> {
        if left.len() != right.len() {
            return Err(TransientShaperError::MismatchedChannelLength);
        }
        for idx in 0..left.len() {
            let (out_l, out_r) = self.process_sample(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
        }
        Ok(())
    }

    pub fn process_interleaved_stereo(
        &mut self,
        buffer: &mut [f32],
    ) -> Result<(), TransientShaperError> {
        if !buffer.len().is_multiple_of(2) {
            return Err(TransientShaperError::OddInterleavedLength);
        }
        let frames = buffer.len() / 2;
        for frame in 0..frames {
            let idx = frame * 2;
            let (out_l, out_r) = self.process_sample(buffer[idx], buffer[idx + 1]);
            buffer[idx] = out_l;
            buffer[idx + 1] = out_r;
        }
        Ok(())
    }
}

#[inline]
pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 0.0;
    }
    let clamped = clamp_f64(db, -240.0, 60.0);
    exp_approx(clamped * LN_10_OVER_20)
}

#[inline]
pub fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= DB_LINEAR_FLOOR {
        return -240.0;
    }
    ln_approx(linear) * TWENTY_OVER_LN_10
}

#[inline]
fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

#[inline]
fn min_f64(a: f64, b: f64) -> f64 {
    if a < b { a } else { b }
}

#[inline]
fn max_f64(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

#[inline]
fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    max_f64(lo, min_f64(x, hi))
}

#[inline]
fn in_range_finite(x: f64, lo: f64, hi: f64) -> bool {
    x.is_finite() && x >= lo && x <= hi
}

#[inline]
fn flush_denormal(x: f64) -> f64 {
    if abs_f64(x) < DENORMAL_FLOOR { 0.0 } else { x }
}

#[inline]
fn sanitize_f64(x: f64) -> f64 {
    if !x.is_finite() {
        0.0
    } else {
        flush_denormal(x)
    }
}

#[inline]
fn soft_clip_protect(x: f64) -> (f64, bool) {
    let abs_x = abs_f64(x);
    if abs_x <= SOFT_CLIP_KNEE_START {
        return (x, false);
    }
    let headroom = SOFT_CLIP_CEILING - SOFT_CLIP_KNEE_START;
    let excess = (abs_x - SOFT_CLIP_KNEE_START) / headroom;
    let shaped = SOFT_CLIP_KNEE_START + headroom * tanh_approx(excess);
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    (sign * min_f64(shaped, SOFT_CLIP_CEILING), true)
}

#[inline]
fn exp_approx(x: f64) -> f64 {
    if x < -50.0 {
        return 0.0;
    }
    if x > 50.0 {
        return exp_approx(50.0);
    }
    if x < 0.0 {
        return 1.0 / exp_pos_approx(-x);
    }
    exp_pos_approx(x)
}

#[inline]
fn exp_pos_approx(x: f64) -> f64 {
    let mut reduced = x;
    let mut halvings = 0_u32;
    while reduced > 0.25 && halvings < 12 {
        reduced *= 0.5;
        halvings += 1;
    }
    let r = reduced;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r2 * r2;
    let r5 = r4 * r;
    let r6 = r4 * r2;
    let mut acc = 1.0 + r + r2 * 0.5 + r3 / 6.0 + r4 / 24.0 + r5 / 120.0 + r6 / 720.0;
    let mut idx = 0_u32;
    while idx < halvings {
        acc *= acc;
        idx += 1;
    }
    acc
}

#[inline]
fn exp_neg_approx(x: f64) -> f64 {
    if x <= 0.0 {
        return 1.0;
    }
    if x >= 50.0 {
        return 0.0;
    }
    1.0 / exp_pos_approx(x)
}

#[inline]
fn ln_approx(x: f64) -> f64 {
    let bits = x.to_bits();
    let raw_exp = ((bits >> 52) & 0x7ff) as i32;
    let exp2 = raw_exp - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let mut m = f64::from_bits(mant_bits);
    let mut k = exp2;
    if m > core::f64::consts::SQRT_2 {
        m *= 0.5;
        k += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut term = t;
    let mut sum = term;
    let mut n = 3_u32;
    while n <= 13 {
        term *= t2;
        sum += term / f64::from(n);
        n += 2;
    }
    f64::from(k) * LN_2 + 2.0 * sum
}

#[inline]
fn tanh_approx(x: f64) -> f64 {
    if x > 10.0 {
        return 1.0;
    }
    if x < -10.0 {
        return -1.0;
    }
    let e2 = exp_approx(-2.0 * abs_f64(x));
    let mag = (1.0 - e2) / (1.0 + e2);
    if x < 0.0 { -mag } else { mag }
}

#[inline]
fn time_coeff(tau_ms: f64, sample_rate_hz: f64) -> f64 {
    let exponent = 1_000.0 / (max_f64(tau_ms, 0.01) * max_f64(sample_rate_hz, 1.0));
    1.0 - exp_neg_approx(exponent)
}

#[inline]
fn crossover_coeff(freq_hz: f64, sample_rate_hz: f64) -> f64 {
    let omega = (2.0 * PI * freq_hz) / sample_rate_hz;
    1.0 - exp_neg_approx(omega)
}

#[cfg(test)]
mod tests;
