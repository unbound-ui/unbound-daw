use core::error::Error;
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 192_000.0;
const DEFAULT_SAMPLE_RATE_HZ: f32 = 48_000.0;

const MIN_CUTOFF_HZ: f32 = 250.0;
const MAX_CUTOFF_HZ: f32 = 2_400.0;
const DEFAULT_CUTOFF_HZ: f32 = 700.0;

const MIN_FEED_DB: f32 = -24.0;
const MAX_FEED_DB: f32 = -0.5;
const DEFAULT_FEED_DB: f32 = -4.5;

const MIN_DELAY_US: f32 = 0.0;
const MAX_DELAY_US: f32 = 1_000.0;
const DEFAULT_DELAY_US: f32 = 260.0;

const MIN_OUTPUT_GAIN_DB: f32 = -18.0;
const MAX_OUTPUT_GAIN_DB: f32 = 12.0;
const DEFAULT_OUTPUT_GAIN_DB: f32 = 0.0;

const MIN_BYPASS_FADE_MS: f32 = 0.5;
const MAX_BYPASS_FADE_MS: f32 = 200.0;
const DEFAULT_BYPASS_FADE_MS: f32 = 10.0;

const BAUER_CUTOFF_HZ: f32 = 700.0;
const BAUER_FEED_DB: f32 = -4.5;
const BAUER_DELAY_US: f32 = 260.0;

const CHU_MOY_CUTOFF_HZ: f32 = 700.0;
const CHU_MOY_FEED_DB: f32 = -6.0;
const CHU_MOY_DELAY_US: f32 = 260.0;

const JAN_MEIER_CUTOFF_HZ: f32 = 650.0;
const JAN_MEIER_FEED_DB: f32 = -9.5;
const JAN_MEIER_DELAY_US: f32 = 280.0;

const STUDIO_NEAR_CUTOFF_HZ: f32 = 720.0;
const STUDIO_NEAR_FEED_DB: f32 = -6.5;
const STUDIO_NEAR_DELAY_US: f32 = 240.0;

const MAX_DELAY_BUFFER_LEN: usize = 256;
const DENORMAL_THRESHOLD: f32 = 1.0e-20;
const LN_10_OVER_20: f64 = 0.115_129_254_649_702_29;
const TWO_PI: f64 = 6.283_185_307_179_586;
const LN_2: f64 = 0.693_147_180_559_945_3;
const LN_10: f64 = 2.302_585_092_994_046;
const EXP_SERIES_TERMS: usize = 22;
const LN_SERIES_TERMS: usize = 24;
const COS_SIN_TERMS: usize = 10;
const MIN_POSITIVE_F64: f64 = 1.0e-30;
const MAX_EXP_ARG: f64 = 40.0;
const MIN_EXP_ARG: f64 = -40.0;
const HALF_PI: f64 = 1.570_796_326_794_896_6;
const PI: f64 = 3.141_592_653_589_793;
const US_PER_SEC: f64 = 1_000_000.0;
const MS_PER_SEC: f64 = 1_000.0;
const ALPHA_MIN: f64 = 1.0e-6;
const ALPHA_MAX: f64 = 0.999_999;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossfeedError {
    InvalidSampleRate,
    InvalidCutoffHz,
    InvalidFeedDb,
    InvalidDelayUs,
    InvalidOutputGainDb,
    InvalidBypassFadeMs,
    InvalidFrequencyHz,
    OddInterleavedBufferLength,
    PlanarBufferLengthMismatch,
}

impl fmt::Display for CrossfeedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidSampleRate => "采样率无效，必须为有限数值且位于 8000 Hz 至 192000 Hz 之间",
            Self::InvalidCutoffHz => {
                "低频交叉截止频率无效，必须为有限数值且位于 250 Hz 至 2400 Hz 之间"
            }
            Self::InvalidFeedDb => {
                "交叉衰减电平无效，必须为有限数值且位于 -24.0 dB 至 -0.5 dB 之间"
            }
            Self::InvalidDelayUs => "交叉延时无效，必须为有限数值且位于 0.0 微秒至 1000.0 微秒之间",
            Self::InvalidOutputGainDb => {
                "输出增益无效，必须为有限数值且位于 -18.0 dB 至 12.0 dB 之间"
            }
            Self::InvalidBypassFadeMs => {
                "旁通平滑淡化时长无效，必须为有限数值且位于 0.5 毫秒至 200.0 毫秒之间"
            }
            Self::InvalidFrequencyHz => {
                "查询频率无效，必须为有限数值且位于 0 Hz 至奈奎斯特频率之间"
            }
            Self::OddInterleavedBufferLength => "交错立体声缓冲区长度必须为偶数",
            Self::PlanarBufferLengthMismatch => "平面立体声缓冲区左右声道长度必须一致",
        };
        f.write_str(message)
    }
}

impl Error for CrossfeedError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossfeedPreset {
    BauerDefault,
    ChuMoy,
    JanMeier,
    StudioNearfield,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfeedConfig {
    pub sample_rate_hz: f32,
    pub cutoff_hz: f32,
    pub feed_db: f32,
    pub delay_us: f32,
    pub output_gain_db: f32,
    pub auto_level_comp: bool,
    pub bypass_fade_ms: f32,
}

impl Default for CrossfeedConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            cutoff_hz: DEFAULT_CUTOFF_HZ,
            feed_db: DEFAULT_FEED_DB,
            delay_us: DEFAULT_DELAY_US,
            output_gain_db: DEFAULT_OUTPUT_GAIN_DB,
            auto_level_comp: true,
            bypass_fade_ms: DEFAULT_BYPASS_FADE_MS,
        }
    }
}

impl CrossfeedConfig {
    pub fn from_preset(
        preset: CrossfeedPreset,
        sample_rate_hz: f32,
    ) -> Result<Self, CrossfeedError> {
        let (cutoff_hz, feed_db, delay_us) = match preset {
            CrossfeedPreset::BauerDefault => (BAUER_CUTOFF_HZ, BAUER_FEED_DB, BAUER_DELAY_US),
            CrossfeedPreset::ChuMoy => (CHU_MOY_CUTOFF_HZ, CHU_MOY_FEED_DB, CHU_MOY_DELAY_US),
            CrossfeedPreset::JanMeier => {
                (JAN_MEIER_CUTOFF_HZ, JAN_MEIER_FEED_DB, JAN_MEIER_DELAY_US)
            }
            CrossfeedPreset::StudioNearfield => (
                STUDIO_NEAR_CUTOFF_HZ,
                STUDIO_NEAR_FEED_DB,
                STUDIO_NEAR_DELAY_US,
            ),
        };
        let cfg = Self {
            sample_rate_hz,
            cutoff_hz,
            feed_db,
            delay_us,
            output_gain_db: DEFAULT_OUTPUT_GAIN_DB,
            auto_level_comp: true,
            bypass_fade_ms: DEFAULT_BYPASS_FADE_MS,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), CrossfeedError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(CrossfeedError::InvalidSampleRate);
        }
        let nyquist = self.sample_rate_hz * 0.5;
        if !self.cutoff_hz.is_finite()
            || self.cutoff_hz < MIN_CUTOFF_HZ
            || self.cutoff_hz > MAX_CUTOFF_HZ
            || self.cutoff_hz >= nyquist
        {
            return Err(CrossfeedError::InvalidCutoffHz);
        }
        if !self.feed_db.is_finite() || self.feed_db < MIN_FEED_DB || self.feed_db > MAX_FEED_DB {
            return Err(CrossfeedError::InvalidFeedDb);
        }
        if !self.delay_us.is_finite()
            || self.delay_us < MIN_DELAY_US
            || self.delay_us > MAX_DELAY_US
        {
            return Err(CrossfeedError::InvalidDelayUs);
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < MIN_OUTPUT_GAIN_DB
            || self.output_gain_db > MAX_OUTPUT_GAIN_DB
        {
            return Err(CrossfeedError::InvalidOutputGainDb);
        }
        if !self.bypass_fade_ms.is_finite()
            || self.bypass_fade_ms < MIN_BYPASS_FADE_MS
            || self.bypass_fade_ms > MAX_BYPASS_FADE_MS
        {
            return Err(CrossfeedError::InvalidBypassFadeMs);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
struct CrossfeedCoeffs {
    lp_alpha: f32,
    feed_lin: f32,
    dir_hf_gain: f32,
    level_comp_lin: f32,
    output_gain_lin: f32,
    delay_samples: f32,
    bypass_step: f32,
}

#[derive(Debug, Clone)]
pub struct HeadphoneCrossfeedDsp {
    config: CrossfeedConfig,
    coeffs: CrossfeedCoeffs,
    delay_l: [f32; MAX_DELAY_BUFFER_LEN],
    delay_r: [f32; MAX_DELAY_BUFFER_LEN],
    write_idx: usize,
    cross_lp_l: f32,
    cross_lp_r: f32,
    direct_lp_l: f32,
    direct_lp_r: f32,
    bypassed: bool,
    bypass_mix: f32,
    sanitized_count: u64,
}

impl HeadphoneCrossfeedDsp {
    pub fn new(config: CrossfeedConfig) -> Result<Self, CrossfeedError> {
        config.validate()?;
        let coeffs = compute_coeffs(&config);
        Ok(Self {
            config,
            coeffs,
            delay_l: [0.0; MAX_DELAY_BUFFER_LEN],
            delay_r: [0.0; MAX_DELAY_BUFFER_LEN],
            write_idx: 0,
            cross_lp_l: 0.0,
            cross_lp_r: 0.0,
            direct_lp_l: 0.0,
            direct_lp_r: 0.0,
            bypassed: false,
            bypass_mix: 0.0,
            sanitized_count: 0,
        })
    }

    pub fn from_preset(
        preset: CrossfeedPreset,
        sample_rate_hz: f32,
    ) -> Result<Self, CrossfeedError> {
        let config = CrossfeedConfig::from_preset(preset, sample_rate_hz)?;
        Self::new(config)
    }

    pub fn config(&self) -> &CrossfeedConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: CrossfeedConfig) -> Result<(), CrossfeedError> {
        config.validate()?;
        self.coeffs = compute_coeffs(&config);
        self.config = config;
        Ok(())
    }

    pub fn set_bypassed(&mut self, bypassed: bool) {
        self.bypassed = bypassed;
    }

    pub fn is_bypassed(&self) -> bool {
        self.bypassed
    }

    pub fn bypass_mix(&self) -> f32 {
        self.bypass_mix
    }

    pub fn sanitized_sample_count(&self) -> u64 {
        self.sanitized_count
    }

    pub fn reset_sanitized_sample_count(&mut self) {
        self.sanitized_count = 0;
    }

    pub fn reset(&mut self) {
        self.delay_l = [0.0; MAX_DELAY_BUFFER_LEN];
        self.delay_r = [0.0; MAX_DELAY_BUFFER_LEN];
        self.write_idx = 0;
        self.cross_lp_l = 0.0;
        self.cross_lp_r = 0.0;
        self.direct_lp_l = 0.0;
        self.direct_lp_r = 0.0;
        self.bypass_mix = if self.bypassed { 1.0 } else { 0.0 };
    }

    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let in_l = self.sanitize(left);
        let in_r = self.sanitize(right);

        self.delay_l[self.write_idx] = in_l;
        self.delay_r[self.write_idx] = in_r;

        let delayed_l = self.read_delayed(&self.delay_l);
        let delayed_r = self.read_delayed(&self.delay_r);

        self.write_idx = (self.write_idx + 1) % MAX_DELAY_BUFFER_LEN;

        let alpha = self.coeffs.lp_alpha;
        self.cross_lp_l = self.sanitize(self.cross_lp_l + alpha * (delayed_r - self.cross_lp_l));
        self.cross_lp_r = self.sanitize(self.cross_lp_r + alpha * (delayed_l - self.cross_lp_r));

        self.direct_lp_l = self.sanitize(self.direct_lp_l + alpha * (in_l - self.direct_lp_l));
        self.direct_lp_r = self.sanitize(self.direct_lp_r + alpha * (in_r - self.direct_lp_r));

        let direct_hf_l = in_l - self.direct_lp_l;
        let direct_hf_r = in_r - self.direct_lp_r;

        let raw_wet_l = self.direct_lp_l
            + self.coeffs.dir_hf_gain * direct_hf_l
            + self.coeffs.feed_lin * self.cross_lp_l;
        let raw_wet_r = self.direct_lp_r
            + self.coeffs.dir_hf_gain * direct_hf_r
            + self.coeffs.feed_lin * self.cross_lp_r;

        let wet_scale = self.coeffs.level_comp_lin * self.coeffs.output_gain_lin;
        let wet_l = self.sanitize(raw_wet_l * wet_scale);
        let wet_r = self.sanitize(raw_wet_r * wet_scale);

        let target_mix = if self.bypassed { 1.0 } else { 0.0 };
        let delta = target_mix - self.bypass_mix;
        let step = self.coeffs.bypass_step;
        if delta.abs() <= step {
            self.bypass_mix = target_mix;
        } else if delta > 0.0 {
            self.bypass_mix += step;
        } else {
            self.bypass_mix -= step;
        }

        let dry_w = self.bypass_mix;
        let wet_w = 1.0 - dry_w;
        let out_l = self.sanitize(in_l * dry_w + wet_l * wet_w);
        let out_r = self.sanitize(in_r * dry_w + wet_r * wet_w);
        (out_l, out_r)
    }

    pub fn process_interleaved(&mut self, buffer: &mut [f32]) -> Result<usize, CrossfeedError> {
        if !buffer.len().is_multiple_of(2) {
            return Err(CrossfeedError::OddInterleavedBufferLength);
        }
        let frames = buffer.len() / 2;
        for frame in 0..frames {
            let base = frame * 2;
            let (out_l, out_r) = self.process_sample(buffer[base], buffer[base + 1]);
            buffer[base] = out_l;
            buffer[base + 1] = out_r;
        }
        Ok(frames)
    }

    pub fn process_planar(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<usize, CrossfeedError> {
        if left.len() != right.len() {
            return Err(CrossfeedError::PlanarBufferLengthMismatch);
        }
        let frames = left.len();
        for idx in 0..frames {
            let (out_l, out_r) = self.process_sample(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
        }
        Ok(frames)
    }

    pub fn level_compensation_linear(&self) -> f32 {
        self.coeffs.level_comp_lin
    }

    pub fn crossfeed_delay_samples(&self) -> f32 {
        self.coeffs.delay_samples
    }

    pub fn crossfeed_magnitude_db_at(&self, freq_hz: f32) -> Result<f32, CrossfeedError> {
        let nyquist = self.config.sample_rate_hz * 0.5;
        if !freq_hz.is_finite() || freq_hz < 0.0 || freq_hz > nyquist {
            return Err(CrossfeedError::InvalidFrequencyHz);
        }
        let alpha = self.coeffs.lp_alpha as f64;
        let one_minus_alpha = 1.0 - alpha;
        let omega = TWO_PI * (freq_hz as f64) / (self.config.sample_rate_hz as f64);
        let (cos_w, sin_w) = cos_sin_f64(omega);
        let denom_re = 1.0 - one_minus_alpha * cos_w;
        let denom_im = one_minus_alpha * sin_w;
        let denom_mag = sqrt_f64(denom_re * denom_re + denom_im * denom_im);
        let lp_mag = if denom_mag > MIN_POSITIVE_F64 {
            alpha / denom_mag
        } else {
            1.0
        };
        let total_mag =
            lp_mag * (self.coeffs.feed_lin as f64) * (self.coeffs.level_comp_lin as f64);
        Ok(linear_to_db_f32(total_mag))
    }

    fn read_delayed(&self, buf: &[f32; MAX_DELAY_BUFFER_LEN]) -> f32 {
        let delay = self.coeffs.delay_samples;
        let whole = delay as usize;
        let frac = delay - (whole as f32);
        let idx0 = (self.write_idx + MAX_DELAY_BUFFER_LEN - whole) % MAX_DELAY_BUFFER_LEN;
        let idx1 = (idx0 + MAX_DELAY_BUFFER_LEN - 1) % MAX_DELAY_BUFFER_LEN;
        let s0 = buf[idx0];
        let s1 = buf[idx1];
        s0 + frac * (s1 - s0)
    }

    fn sanitize(&mut self, value: f32) -> f32 {
        if !value.is_finite() {
            self.sanitized_count = self.sanitized_count.saturating_add(1);
            return 0.0;
        }
        if value != 0.0 && value.abs() < DENORMAL_THRESHOLD {
            self.sanitized_count = self.sanitized_count.saturating_add(1);
            return 0.0;
        }
        value
    }
}

fn compute_coeffs(config: &CrossfeedConfig) -> CrossfeedCoeffs {
    let fs = config.sample_rate_hz as f64;
    let fc = config.cutoff_hz as f64;
    let lp_alpha = (1.0 - exp_f64(-TWO_PI * fc / fs)).clamp(ALPHA_MIN, ALPHA_MAX);
    let feed_lin = db_to_linear_f64(config.feed_db as f64);
    let (dir_hf_gain, level_comp_lin) = if config.auto_level_comp {
        (1.0 + feed_lin, 1.0 / (1.0 + feed_lin))
    } else {
        (1.0, 1.0)
    };
    let output_gain_lin = db_to_linear_f64(config.output_gain_db as f64);
    let max_delay = (MAX_DELAY_BUFFER_LEN - 2) as f64;
    let delay_samples = ((config.delay_us as f64) * fs / US_PER_SEC).clamp(0.0, max_delay);
    let fade_samples = ((config.bypass_fade_ms as f64) * fs / MS_PER_SEC).max(1.0);
    let bypass_step = (1.0 / fade_samples).clamp(ALPHA_MIN, 1.0);

    CrossfeedCoeffs {
        lp_alpha: lp_alpha as f32,
        feed_lin: feed_lin as f32,
        dir_hf_gain: dir_hf_gain as f32,
        level_comp_lin: level_comp_lin as f32,
        output_gain_lin: output_gain_lin as f32,
        delay_samples: delay_samples as f32,
        bypass_step: bypass_step as f32,
    }
}

fn db_to_linear_f64(db: f64) -> f64 {
    exp_f64(db * LN_10_OVER_20)
}

fn linear_to_db_f32(linear: f64) -> f32 {
    let clamped = if linear > MIN_POSITIVE_F64 {
        linear
    } else {
        MIN_POSITIVE_F64
    };
    (20.0 * ln_f64(clamped) / LN_10) as f32
}

fn exp_f64(x: f64) -> f64 {
    let clamped = x.clamp(MIN_EXP_ARG, MAX_EXP_ARG);
    let k = floor_f64(clamped / LN_2 + 0.5);
    let r = clamped - k * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    for n in 1..=EXP_SERIES_TERMS {
        term *= r / (n as f64);
        sum += term;
    }
    scale_pow2_f64(sum, k as i32)
}

fn ln_f64(x: f64) -> f64 {
    if x <= MIN_POSITIVE_F64 {
        return MIN_EXP_ARG * LN_2;
    }
    let mut v = x;
    let mut k: i32 = 0;
    while v >= 2.0 {
        v *= 0.5;
        k += 1;
    }
    while v < 1.0 {
        v *= 2.0;
        k -= 1;
    }
    let y = (v - 1.0) / (v + 1.0);
    let y2 = y * y;
    let mut power = y;
    let mut sum = 0.0;
    for n in 0..LN_SERIES_TERMS {
        sum += power / ((2 * n + 1) as f64);
        power *= y2;
    }
    2.0 * sum + (k as f64) * LN_2
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut guess = if x > 1.0 { x * 0.5 } else { 1.0 };
    for _ in 0..16 {
        guess = 0.5 * (guess + x / guess);
    }
    guess
}

fn cos_sin_f64(theta: f64) -> (f64, f64) {
    let mut x = theta;
    while x > PI {
        x -= TWO_PI;
    }
    while x < -PI {
        x += TWO_PI;
    }
    let mut sign_cos = 1.0;
    let mut sign_sin = 1.0;
    if x > HALF_PI {
        x = PI - x;
        sign_cos = -1.0;
    } else if x < -HALF_PI {
        x = -PI - x;
        sign_cos = -1.0;
    }
    if x < 0.0 {
        x = -x;
        sign_sin = -1.0;
    }
    let x2 = x * x;
    let mut cos_term = 1.0;
    let mut cos_sum = 1.0;
    let mut sin_term = x;
    let mut sin_sum = x;
    for n in 1..=COS_SIN_TERMS {
        let k = (2 * n) as f64;
        cos_term *= -x2 / ((k - 1.0) * k);
        cos_sum += cos_term;
        sin_term *= -x2 / (k * (k + 1.0));
        sin_sum += sin_term;
    }
    (cos_sum * sign_cos, sin_sum * sign_sin)
}

fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    if (i as f64) > x {
        (i - 1) as f64
    } else {
        i as f64
    }
}

fn scale_pow2_f64(val: f64, exp: i32) -> f64 {
    let mut out = val;
    if exp >= 0 {
        for _ in 0..exp {
            out *= 2.0;
        }
    } else {
        for _ in 0..(-exp) {
            out *= 0.5;
        }
    }
    out
}

#[cfg(test)]
mod tests;
