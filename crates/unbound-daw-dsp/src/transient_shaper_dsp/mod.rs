use core::fmt;

const DEFAULT_SAMPLE_RATE_HZ: f32 = 48_000.0;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;

const MIN_GAIN_DB: f32 = -24.0;
const MAX_GAIN_DB: f32 = 24.0;

const DEFAULT_FAST_ATTACK_MS: f32 = 0.5;
const MIN_FAST_ATTACK_MS: f32 = 0.05;
const MAX_FAST_ATTACK_MS: f32 = 20.0;

const DEFAULT_FAST_RELEASE_MS: f32 = 12.0;
const MIN_FAST_RELEASE_MS: f32 = 1.0;
const MAX_FAST_RELEASE_MS: f32 = 250.0;

const DEFAULT_SLOW_ATTACK_MS: f32 = 15.0;
const MIN_SLOW_ATTACK_MS: f32 = 1.0;
const MAX_SLOW_ATTACK_MS: f32 = 200.0;

const DEFAULT_SLOW_RELEASE_MS: f32 = 120.0;
const MIN_SLOW_RELEASE_MS: f32 = 10.0;
const MAX_SLOW_RELEASE_MS: f32 = 1_500.0;

const DEFAULT_SENSITIVITY: f32 = 1.0;
const MIN_SENSITIVITY: f32 = 0.1;
const MAX_SENSITIVITY: f32 = 4.0;

const DEFAULT_STEREO_LINK: f32 = 1.0;
const DEFAULT_MIX: f32 = 1.0;
const DEFAULT_SOFT_LIMIT_CEILING: f32 = 0.98;
const MIN_SOFT_LIMIT_CEILING: f32 = 0.25;
const MAX_SOFT_LIMIT_CEILING: f32 = 1.0;
const SOFT_LIMIT_KNEE: f32 = 0.75;

const GAIN_SMOOTH_MS: f32 = 1.5;
const DENORMAL_THRESHOLD: f32 = 1.0e-20;
const DETECTOR_FLOOR: f32 = 1.0e-4;
const LN_2: f32 = core::f32::consts::LN_2;
const INV_LN_2: f32 = core::f32::consts::LOG2_E;
const LN_10_OVER_20: f32 = 0.115_129_255;
const TWENTY_OVER_LN_10: f32 = 8.685_889;
const MIN_LN_INPUT: f32 = 1.0e-30;
const MIN_LN_VALUE: f32 = -69.077_55;
const MAX_EXP_INPUT: f32 = 20.0;
const MIN_EXP_INPUT: f32 = -20.0;
const SQRT_2: f32 = core::f32::consts::SQRT_2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransientShaperError {
    InvalidSampleRate,
    InvalidAttackGain,
    InvalidSustainGain,
    InvalidFastAttackMs,
    InvalidFastReleaseMs,
    InvalidSlowAttackMs,
    InvalidSlowReleaseMs,
    InvalidEnvelopeOrdering,
    InvalidSensitivity,
    InvalidStereoLink,
    InvalidMix,
    InvalidOutputTrim,
    InvalidSoftLimitCeiling,
    BufferLengthMismatch,
}

impl TransientShaperError {
    pub const fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且处于支持范围内",
            Self::InvalidAttackGain => "瞬态起音增益超出允许范围",
            Self::InvalidSustainGain => "延音增益超出允许范围",
            Self::InvalidFastAttackMs => "快包络起音时间超出允许范围",
            Self::InvalidFastReleaseMs => "快包络释放时间超出允许范围",
            Self::InvalidSlowAttackMs => "慢包络起音时间超出允许范围",
            Self::InvalidSlowReleaseMs => "慢包络释放时间超出允许范围",
            Self::InvalidEnvelopeOrdering => "慢包络时间常数必须大于快包络时间常数",
            Self::InvalidSensitivity => "瞬态检测灵敏度超出允许范围",
            Self::InvalidStereoLink => "立体声联动比例超出允许范围",
            Self::InvalidMix => "干湿混合比例超出允许范围",
            Self::InvalidOutputTrim => "输出补偿增益超出允许范围",
            Self::InvalidSoftLimitCeiling => "软限幅上限必须为正数且处于允许范围内",
            Self::BufferLengthMismatch => "左右声道缓冲区长度不一致",
        }
    }
}

impl fmt::Display for TransientShaperError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl core::error::Error for TransientShaperError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransientShaperConfig {
    pub sample_rate_hz: f32,
    pub attack_gain_db: f32,
    pub sustain_gain_db: f32,
    pub fast_attack_ms: f32,
    pub fast_release_ms: f32,
    pub slow_attack_ms: f32,
    pub slow_release_ms: f32,
    pub sensitivity: f32,
    pub stereo_link: f32,
    pub mix: f32,
    pub output_trim_db: f32,
    pub soft_limit_enabled: bool,
    pub soft_limit_ceiling: f32,
}

impl Default for TransientShaperConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            attack_gain_db: 0.0,
            sustain_gain_db: 0.0,
            fast_attack_ms: DEFAULT_FAST_ATTACK_MS,
            fast_release_ms: DEFAULT_FAST_RELEASE_MS,
            slow_attack_ms: DEFAULT_SLOW_ATTACK_MS,
            slow_release_ms: DEFAULT_SLOW_RELEASE_MS,
            sensitivity: DEFAULT_SENSITIVITY,
            stereo_link: DEFAULT_STEREO_LINK,
            mix: DEFAULT_MIX,
            output_trim_db: 0.0,
            soft_limit_enabled: true,
            soft_limit_ceiling: DEFAULT_SOFT_LIMIT_CEILING,
        }
    }
}

impl TransientShaperConfig {
    pub fn validate(&self) -> Result<(), TransientShaperError> {
        if !in_range(self.sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ) {
            return Err(TransientShaperError::InvalidSampleRate);
        }
        if !in_range(self.attack_gain_db, MIN_GAIN_DB, MAX_GAIN_DB) {
            return Err(TransientShaperError::InvalidAttackGain);
        }
        if !in_range(self.sustain_gain_db, MIN_GAIN_DB, MAX_GAIN_DB) {
            return Err(TransientShaperError::InvalidSustainGain);
        }
        if !in_range(self.fast_attack_ms, MIN_FAST_ATTACK_MS, MAX_FAST_ATTACK_MS) {
            return Err(TransientShaperError::InvalidFastAttackMs);
        }
        if !in_range(
            self.fast_release_ms,
            MIN_FAST_RELEASE_MS,
            MAX_FAST_RELEASE_MS,
        ) {
            return Err(TransientShaperError::InvalidFastReleaseMs);
        }
        if !in_range(self.slow_attack_ms, MIN_SLOW_ATTACK_MS, MAX_SLOW_ATTACK_MS) {
            return Err(TransientShaperError::InvalidSlowAttackMs);
        }
        if !in_range(
            self.slow_release_ms,
            MIN_SLOW_RELEASE_MS,
            MAX_SLOW_RELEASE_MS,
        ) {
            return Err(TransientShaperError::InvalidSlowReleaseMs);
        }
        if self.slow_attack_ms <= self.fast_attack_ms
            || self.slow_release_ms <= self.fast_release_ms
        {
            return Err(TransientShaperError::InvalidEnvelopeOrdering);
        }
        if !in_range(self.sensitivity, MIN_SENSITIVITY, MAX_SENSITIVITY) {
            return Err(TransientShaperError::InvalidSensitivity);
        }
        if !in_range(self.stereo_link, 0.0, 1.0) {
            return Err(TransientShaperError::InvalidStereoLink);
        }
        if !in_range(self.mix, 0.0, 1.0) {
            return Err(TransientShaperError::InvalidMix);
        }
        if !in_range(self.output_trim_db, MIN_GAIN_DB, MAX_GAIN_DB) {
            return Err(TransientShaperError::InvalidOutputTrim);
        }
        if !in_range(
            self.soft_limit_ceiling,
            MIN_SOFT_LIMIT_CEILING,
            MAX_SOFT_LIMIT_CEILING,
        ) {
            return Err(TransientShaperError::InvalidSoftLimitCeiling);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransientShaperTelemetry {
    pub last_transient_diff: f32,
    pub last_gain_db: f32,
    pub peak_output_linear: f32,
    pub clipped_guard_hits: u64,
    pub non_finite_sanitized: u64,
}

impl Default for TransientShaperTelemetry {
    fn default() -> Self {
        Self {
            last_transient_diff: 0.0,
            last_gain_db: 0.0,
            peak_output_linear: 0.0,
            clipped_guard_hits: 0,
            non_finite_sanitized: 0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct EnvelopeCoeffs {
    fast_attack: f32,
    fast_release: f32,
    slow_attack: f32,
    slow_release: f32,
    gain_smooth: f32,
    output_trim_linear: f32,
}

impl EnvelopeCoeffs {
    fn from_config(config: &TransientShaperConfig) -> Self {
        let sr = config.sample_rate_hz;
        Self {
            fast_attack: ms_to_coeff(config.fast_attack_ms, sr),
            fast_release: ms_to_coeff(config.fast_release_ms, sr),
            slow_attack: ms_to_coeff(config.slow_attack_ms, sr),
            slow_release: ms_to_coeff(config.slow_release_ms, sr),
            gain_smooth: ms_to_coeff(GAIN_SMOOTH_MS, sr),
            output_trim_linear: db_to_linear(config.output_trim_db),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TransientShaper {
    config: TransientShaperConfig,
    coeffs: EnvelopeCoeffs,
    fast_env_l: f32,
    fast_env_r: f32,
    slow_env_l: f32,
    slow_env_r: f32,
    gain_l: f32,
    gain_r: f32,
    telemetry: TransientShaperTelemetry,
}

impl TransientShaper {
    pub fn new(config: TransientShaperConfig) -> Result<Self, TransientShaperError> {
        config.validate()?;
        let coeffs = EnvelopeCoeffs::from_config(&config);
        Ok(Self {
            config,
            coeffs,
            fast_env_l: 0.0,
            fast_env_r: 0.0,
            slow_env_l: 0.0,
            slow_env_r: 0.0,
            gain_l: 1.0,
            gain_r: 1.0,
            telemetry: TransientShaperTelemetry::default(),
        })
    }

    pub fn config(&self) -> TransientShaperConfig {
        self.config
    }

    pub fn telemetry(&self) -> TransientShaperTelemetry {
        self.telemetry
    }

    pub fn set_config(
        &mut self,
        config: TransientShaperConfig,
    ) -> Result<(), TransientShaperError> {
        config.validate()?;
        self.coeffs = EnvelopeCoeffs::from_config(&config);
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.fast_env_l = 0.0;
        self.fast_env_r = 0.0;
        self.slow_env_l = 0.0;
        self.slow_env_r = 0.0;
        self.gain_l = 1.0;
        self.gain_r = 1.0;
        self.telemetry = TransientShaperTelemetry::default();
    }

    pub fn process_mono_sample(&mut self, sample: f32) -> f32 {
        let (out_l, _) = self.process_stereo_frame(sample, sample);
        out_l
    }

    pub fn process_mono_in_place(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_mono_sample(*sample);
        }
    }

    pub fn process_stereo_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let in_l = sanitize_sample(left, &mut self.telemetry.non_finite_sanitized);
        let in_r = sanitize_sample(right, &mut self.telemetry.non_finite_sanitized);

        let abs_l = in_l.abs();
        let abs_r = in_r.abs();

        self.fast_env_l = update_envelope(
            self.fast_env_l,
            abs_l,
            self.coeffs.fast_attack,
            self.coeffs.fast_release,
        );
        self.fast_env_r = update_envelope(
            self.fast_env_r,
            abs_r,
            self.coeffs.fast_attack,
            self.coeffs.fast_release,
        );
        self.slow_env_l = update_envelope(
            self.slow_env_l,
            abs_l,
            self.coeffs.slow_attack,
            self.coeffs.slow_release,
        );
        self.slow_env_r = update_envelope(
            self.slow_env_r,
            abs_r,
            self.coeffs.slow_attack,
            self.coeffs.slow_release,
        );

        let diff_l =
            compute_transient_diff(self.fast_env_l, self.slow_env_l, self.config.sensitivity);
        let diff_r =
            compute_transient_diff(self.fast_env_r, self.slow_env_r, self.config.sensitivity);

        let linked_fast = if self.fast_env_l >= self.fast_env_r {
            self.fast_env_l
        } else {
            self.fast_env_r
        };
        let linked_slow = if self.slow_env_l >= self.slow_env_r {
            self.slow_env_l
        } else {
            self.slow_env_r
        };
        let diff_linked = compute_transient_diff(linked_fast, linked_slow, self.config.sensitivity);

        let link = self.config.stereo_link;
        let eff_diff_l = lerp(diff_l, diff_linked, link);
        let eff_diff_r = lerp(diff_r, diff_linked, link);

        let target_db_l = compute_gain_db(
            eff_diff_l,
            self.config.attack_gain_db,
            self.config.sustain_gain_db,
        );
        let target_db_r = compute_gain_db(
            eff_diff_r,
            self.config.attack_gain_db,
            self.config.sustain_gain_db,
        );

        let target_lin_l = db_to_linear(target_db_l);
        let target_lin_r = db_to_linear(target_db_r);

        let smooth = self.coeffs.gain_smooth;
        self.gain_l = flush_denormal(self.gain_l + smooth * (target_lin_l - self.gain_l));
        self.gain_r = flush_denormal(self.gain_r + smooth * (target_lin_r - self.gain_r));

        let wet_l = in_l * self.gain_l * self.coeffs.output_trim_linear;
        let wet_r = in_r * self.gain_r * self.coeffs.output_trim_linear;

        let mix = self.config.mix;
        let mixed_l = lerp(in_l, wet_l, mix);
        let mixed_r = lerp(in_r, wet_r, mix);

        let (out_l, guard_l) = if self.config.soft_limit_enabled {
            soft_limit_sample(mixed_l, self.config.soft_limit_ceiling)
        } else {
            (mixed_l, false)
        };
        let (out_r, guard_r) = if self.config.soft_limit_enabled {
            soft_limit_sample(mixed_r, self.config.soft_limit_ceiling)
        } else {
            (mixed_r, false)
        };

        if guard_l || guard_r {
            self.telemetry.clipped_guard_hits = self.telemetry.clipped_guard_hits.saturating_add(1);
        }

        let safe_l = sanitize_sample(out_l, &mut self.telemetry.non_finite_sanitized);
        let safe_r = sanitize_sample(out_r, &mut self.telemetry.non_finite_sanitized);

        let peak = if safe_l.abs() >= safe_r.abs() {
            safe_l.abs()
        } else {
            safe_r.abs()
        };
        if peak > self.telemetry.peak_output_linear {
            self.telemetry.peak_output_linear = peak;
        }

        self.telemetry.last_transient_diff = 0.5 * (eff_diff_l + eff_diff_r);
        self.telemetry.last_gain_db = linear_to_db(0.5 * (self.gain_l + self.gain_r));

        (safe_l, safe_r)
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), TransientShaperError> {
        if left.len() != right.len() {
            return Err(TransientShaperError::BufferLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_stereo_frame(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn process_interleaved_stereo(
        &mut self,
        interleaved: &mut [f32],
    ) -> Result<(), TransientShaperError> {
        if !interleaved.len().is_multiple_of(2) {
            return Err(TransientShaperError::BufferLengthMismatch);
        }
        for frame in interleaved.chunks_exact_mut(2) {
            let (out_l, out_r) = self.process_stereo_frame(frame[0], frame[1]);
            frame[0] = out_l;
            frame[1] = out_r;
        }
        Ok(())
    }
}

fn in_range(value: f32, min: f32, max: f32) -> bool {
    value.is_finite() && value >= min && value <= max
}

fn flush_denormal(x: f32) -> f32 {
    if x.abs() < DENORMAL_THRESHOLD { 0.0 } else { x }
}

fn sanitize_sample(x: f32, sanitized_count: &mut u64) -> f32 {
    if !x.is_finite() {
        *sanitized_count = sanitized_count.saturating_add(1);
        return 0.0;
    }
    flush_denormal(x)
}

fn update_envelope(current: f32, input_abs: f32, attack_coeff: f32, release_coeff: f32) -> f32 {
    let coeff = if input_abs > current {
        attack_coeff
    } else {
        release_coeff
    };
    flush_denormal(current + coeff * (input_abs - current))
}

fn compute_transient_diff(fast_env: f32, slow_env: f32, sensitivity: f32) -> f32 {
    let denom = slow_env + DETECTOR_FLOOR;
    let normalized = ((fast_env - slow_env) / denom) * sensitivity;
    normalized.clamp(-1.0, 1.0)
}

fn compute_gain_db(diff: f32, attack_gain_db: f32, sustain_gain_db: f32) -> f32 {
    let raw = if diff >= 0.0 {
        diff * attack_gain_db
    } else {
        (-diff) * sustain_gain_db
    };
    raw.clamp(MIN_GAIN_DB, MAX_GAIN_DB)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + t * (b - a)
}

fn ms_to_coeff(time_ms: f32, sample_rate_hz: f32) -> f32 {
    let samples = time_ms * 0.001 * sample_rate_hz;
    if samples <= 1.0 {
        return 1.0;
    }
    (1.0 - approx_exp(-1.0 / samples)).clamp(0.0, 1.0)
}

fn db_to_linear(db: f32) -> f32 {
    approx_exp(db * LN_10_OVER_20)
}

fn linear_to_db(linear: f32) -> f32 {
    let clamped = if linear < MIN_LN_INPUT {
        MIN_LN_INPUT
    } else {
        linear
    };
    let db = approx_ln(clamped) * TWENTY_OVER_LN_10;
    db.clamp(-120.0, 60.0)
}

fn round_i32(x: f32) -> i32 {
    if x >= 0.0 {
        (x + 0.5) as i32
    } else {
        (x - 0.5) as i32
    }
}

fn approx_exp(x: f32) -> f32 {
    let clamped = x.clamp(MIN_EXP_INPUT, MAX_EXP_INPUT);
    let k = round_i32(clamped * INV_LN_2);
    let r = clamped - (k as f32) * LN_2;
    let exp_r = 1.0
        + r * (1.0
            + r * (0.5
                + r * (1.0 / 6.0 + r * (1.0 / 24.0 + r * (1.0 / 120.0 + r * (1.0 / 720.0))))));
    let exp_bits = ((k + 127) as u32) << 23;
    let pow2 = f32::from_bits(exp_bits);
    flush_denormal(exp_r * pow2)
}

fn approx_ln(x: f32) -> f32 {
    if !x.is_finite() || x <= MIN_LN_INPUT {
        return MIN_LN_VALUE;
    }
    let bits = x.to_bits();
    let mut exp = ((bits >> 23) & 0xFF) as i32 - 127;
    let mant_bits = (bits & 0x007F_FFFF) | 0x3F80_0000;
    let mut m = f32::from_bits(mant_bits);
    if m > SQRT_2 {
        m *= 0.5;
        exp += 1;
    }
    let u = (m - 1.0) / (m + 1.0);
    let u2 = u * u;
    let poly =
        u * (2.0 + u2 * (2.0 / 3.0 + u2 * (2.0 / 5.0 + u2 * (2.0 / 7.0 + u2 * (2.0 / 9.0)))));
    poly + (exp as f32) * LN_2
}

fn soft_limit_sample(x: f32, ceiling: f32) -> (f32, bool) {
    let ax = x.abs();
    let knee_level = ceiling * SOFT_LIMIT_KNEE;
    if ax <= knee_level {
        return (x, false);
    }
    let excess = (ax - knee_level) / ceiling;
    let headroom = 1.0 - SOFT_LIMIT_KNEE;
    let compressed = SOFT_LIMIT_KNEE + headroom * (excess / (headroom + excess));
    let limited = compressed * ceiling;
    let out = if x < 0.0 { -limited } else { limited };
    (out, true)
}

#[cfg(test)]
mod tests;
