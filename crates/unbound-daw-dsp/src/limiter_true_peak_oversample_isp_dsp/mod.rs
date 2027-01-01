#![no_std]

const POLYPHASE_PHASES: usize = 4;
const POLYPHASE_TAPS: usize = 12;
const MAX_LOOKAHEAD_SAMPLES: usize = 512;
const DEFAULT_LOOKAHEAD_SAMPLES: usize = 64;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_CEILING_DBTP: f32 = -24.0;
const MAX_CEILING_DBTP: f32 = 0.0;
const DEFAULT_CEILING_DBTP: f32 = -1.0;
const MIN_DRIVE_DB: f32 = -24.0;
const MAX_DRIVE_DB: f32 = 36.0;
const MIN_ATTACK_MS: f32 = 0.05;
const MAX_ATTACK_MS: f32 = 20.0;
const DEFAULT_ATTACK_MS: f32 = 0.5;
const MIN_RELEASE_MS: f32 = 1.0;
const MAX_RELEASE_MS: f32 = 2_000.0;
const DEFAULT_RELEASE_MS: f32 = 50.0;
const DENORMAL_THRESHOLD: f32 = 1.0e-30;
const MIN_GAIN: f32 = 1.0e-6;
const CEILING_SAFETY_FACTOR: f32 = 0.999_5;
const SILENCE_DBTP: f32 = -120.0;
const LOG2_E: f32 = 1.442_695_0;
const LOG10_2: f32 = 0.301_029_98;
const DB_TO_LOG2_SCALE: f32 = 0.166_096_4;

const POLYPHASE_FIR_4X: [[f32; POLYPHASE_TAPS]; POLYPHASE_PHASES] = [
    [
        0.000_409_868_1,
        0.001_809_995_1,
        -0.014_938_526_2,
        0.054_849_562_7,
        -0.158_919_387_8,
        0.616_788_488_0,
        0.616_788_488_0,
        -0.158_919_387_8,
        0.054_849_562_7,
        -0.014_938_526_2,
        0.001_809_995_1,
        0.000_409_868_1,
    ],
    [
        -0.000_808_686_3,
        0.006_429_486_5,
        -0.023_969_164_5,
        0.062_976_505_8,
        -0.139_409_072_1,
        0.346_493_463_6,
        0.822_563_485_0,
        -0.086_388_020_3,
        0.007_452_167_8,
        0.009_626_211_6,
        -0.008_064_174_3,
        0.003_097_797_3,
    ],
    [
        0.0,
        0.005_982_353_6,
        -0.019_166_707_6,
        0.041_382_231_9,
        -0.068_345_200_9,
        0.090_954_618_0,
        0.898_385_410_2,
        0.090_954_618_0,
        -0.068_345_200_9,
        0.041_382_231_9,
        -0.019_166_707_6,
        0.005_982_353_6,
    ],
    [
        0.0,
        0.003_095_294_2,
        -0.008_057_658_2,
        0.009_618_433_3,
        0.007_446_146_2,
        -0.086_318_215_9,
        0.821_898_826_7,
        0.346_213_485_4,
        -0.139_296_425_0,
        0.062_925_618_7,
        -0.023_949_796_7,
        0.006_424_291_2,
    ],
];

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TruePeakLimiterError {
    InvalidSampleRate,
    InvalidLookaheadSamples,
    InvalidCeilingDbtp,
    InvalidDriveDb,
    InvalidAttackMs,
    InvalidReleaseMs,
    InvalidStereoLink,
    BufferLengthMismatch,
}

impl TruePeakLimiterError {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 至 384000 Hz 之间且为有限值",
            Self::InvalidLookaheadSamples => "前瞻采样点数无效，必须在 1 至 512 之间",
            Self::InvalidCeilingDbtp => "真峰值天花板无效，必须在 -24.0 dBTP 至 0.0 dBTP 之间",
            Self::InvalidDriveDb => "输入驱动增益无效，必须在 -24.0 dB 至 36.0 dB 之间",
            Self::InvalidAttackMs => "起音平滑时间无效，必须在 0.05 ms 至 20.0 ms 之间",
            Self::InvalidReleaseMs => "释放时间无效，必须在 1.0 ms 至 2000.0 ms 之间",
            Self::InvalidStereoLink => "立体声链接系数无效，必须在 0.0 至 1.0 之间",
            Self::BufferLengthMismatch => "左右声道缓冲区长度不一致",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TruePeakLimiterConfig {
    pub sample_rate_hz: f32,
    pub ceiling_dbtp: f32,
    pub drive_db: f32,
    pub lookahead_samples: usize,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub stereo_link: f32,
}

impl Default for TruePeakLimiterConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            ceiling_dbtp: DEFAULT_CEILING_DBTP,
            drive_db: 0.0,
            lookahead_samples: DEFAULT_LOOKAHEAD_SAMPLES,
            attack_ms: DEFAULT_ATTACK_MS,
            release_ms: DEFAULT_RELEASE_MS,
            stereo_link: 1.0,
        }
    }
}

impl TruePeakLimiterConfig {
    pub fn validate(self) -> Result<(), TruePeakLimiterError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(TruePeakLimiterError::InvalidSampleRate);
        }
        if self.lookahead_samples == 0 || self.lookahead_samples > MAX_LOOKAHEAD_SAMPLES {
            return Err(TruePeakLimiterError::InvalidLookaheadSamples);
        }
        if !self.ceiling_dbtp.is_finite()
            || self.ceiling_dbtp < MIN_CEILING_DBTP
            || self.ceiling_dbtp > MAX_CEILING_DBTP
        {
            return Err(TruePeakLimiterError::InvalidCeilingDbtp);
        }
        if !self.drive_db.is_finite()
            || self.drive_db < MIN_DRIVE_DB
            || self.drive_db > MAX_DRIVE_DB
        {
            return Err(TruePeakLimiterError::InvalidDriveDb);
        }
        if !self.attack_ms.is_finite()
            || self.attack_ms < MIN_ATTACK_MS
            || self.attack_ms > MAX_ATTACK_MS
        {
            return Err(TruePeakLimiterError::InvalidAttackMs);
        }
        if !self.release_ms.is_finite()
            || self.release_ms < MIN_RELEASE_MS
            || self.release_ms > MAX_RELEASE_MS
        {
            return Err(TruePeakLimiterError::InvalidReleaseMs);
        }
        if !self.stereo_link.is_finite() || self.stereo_link < 0.0 || self.stereo_link > 1.0 {
            return Err(TruePeakLimiterError::InvalidStereoLink);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TruePeakLimiterMetrics {
    pub input_true_peak_dbtp: f32,
    pub output_true_peak_dbtp: f32,
    pub max_gain_reduction_db: f32,
    pub last_gain_l: f32,
    pub last_gain_r: f32,
    pub clamp_events: u64,
}

impl Default for TruePeakLimiterMetrics {
    fn default() -> Self {
        Self {
            input_true_peak_dbtp: SILENCE_DBTP,
            output_true_peak_dbtp: SILENCE_DBTP,
            max_gain_reduction_db: 0.0,
            last_gain_l: 1.0,
            last_gain_r: 1.0,
            clamp_events: 0,
        }
    }
}

#[inline]
pub fn sanitize_sample(sample: f32) -> f32 {
    if !sample.is_finite() || sample.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        sample
    }
}

#[inline]
fn sanitize_gain(gain: f32) -> f32 {
    if !gain.is_finite() {
        1.0
    } else if gain < MIN_GAIN {
        MIN_GAIN
    } else if gain > 1.0 {
        1.0
    } else {
        gain
    }
}

#[inline]
fn clamp_f32(value: f32, lo: f32, hi: f32) -> f32 {
    if value < lo {
        lo
    } else if value > hi {
        hi
    } else {
        value
    }
}

#[inline]
fn min_f32(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}

#[inline]
fn max_f32(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

#[inline]
fn floor_f32(x: f32) -> f32 {
    let truncated = x as i32;
    let t_f32 = truncated as f32;
    if x < t_f32 {
        (truncated - 1) as f32
    } else {
        t_f32
    }
}

#[inline]
pub fn exp2_approx(x: f32) -> f32 {
    if !x.is_finite() {
        return 1.0;
    }
    let clamped = clamp_f32(x, -126.0, 126.0);
    let k_f32 = floor_f32(clamped + 0.5);
    let f = clamped - k_f32;
    let k = k_f32 as i32;
    let p = 1.0
        + f * (0.693_147_2
            + f * (0.240_226_5 + f * (0.055_504_11 + f * (0.009_618_13 + f * 0.001_333_36))));
    let exp_bits = ((k + 127) as u32) << 23;
    let scale = f32::from_bits(exp_bits);
    scale * p
}

#[inline]
pub fn exp_approx(x: f32) -> f32 {
    exp2_approx(x * LOG2_E)
}

#[inline]
pub fn log2_approx(x: f32) -> f32 {
    if !x.is_finite() || x <= DENORMAL_THRESHOLD {
        return -100.0;
    }
    let bits = x.to_bits();
    let exp = (((bits >> 23) & 0xff) as i32) - 127;
    let mant_bits = (bits & 0x007f_ffff) | 0x3f80_0000;
    let m = f32::from_bits(mant_bits);
    let z = (m - 1.0) / (m + 1.0);
    let z2 = z * z;
    let ln_m = 2.0 * z * (1.0 + z2 * (0.333_333_34 + z2 * (0.2 + z2 * 0.142_857_15)));
    (exp as f32) + ln_m * LOG2_E
}

#[inline]
pub fn db_to_linear(db: f32) -> f32 {
    if !db.is_finite() {
        return 1.0;
    }
    exp2_approx(db * DB_TO_LOG2_SCALE)
}

#[inline]
pub fn linear_to_db(linear: f32) -> f32 {
    let abs_lin = sanitize_sample(linear).abs();
    if abs_lin <= 1.0e-6 {
        SILENCE_DBTP
    } else {
        20.0 * log2_approx(abs_lin) * LOG10_2
    }
}

#[inline]
fn time_ms_to_coeff(time_ms: f32, sample_rate_hz: f32) -> f32 {
    let samples = max_f32(time_ms * 0.001 * sample_rate_hz, 1.0);
    clamp_f32(exp_approx(-1.0 / samples), 0.0, 0.999_99)
}

#[derive(Debug, Clone, Copy)]
pub struct PolyphaseFirDetector4x {
    history: [f32; POLYPHASE_TAPS],
    write_pos: usize,
}

impl Default for PolyphaseFirDetector4x {
    fn default() -> Self {
        Self::new()
    }
}

impl PolyphaseFirDetector4x {
    pub fn new() -> Self {
        Self {
            history: [0.0; POLYPHASE_TAPS],
            write_pos: 0,
        }
    }

    pub fn reset(&mut self) {
        self.history = [0.0; POLYPHASE_TAPS];
        self.write_pos = 0;
    }

    pub fn detect_subsamples(&mut self, sample: f32) -> [f32; POLYPHASE_PHASES] {
        let clean = sanitize_sample(sample);
        self.history[self.write_pos] = clean;

        let mut out = [0.0; POLYPHASE_PHASES];
        let mut phase = 0;
        while phase < POLYPHASE_PHASES {
            let coeffs = &POLYPHASE_FIR_4X[phase];
            let mut acc = 0.0;
            let mut idx = self.write_pos;
            let mut tap = 0;
            while tap < POLYPHASE_TAPS {
                acc += self.history[idx] * coeffs[tap];
                if idx == 0 {
                    idx = POLYPHASE_TAPS - 1;
                } else {
                    idx -= 1;
                }
                tap += 1;
            }
            out[phase] = sanitize_sample(acc);
            phase += 1;
        }

        self.write_pos = (self.write_pos + 1) % POLYPHASE_TAPS;
        out
    }

    pub fn push_and_detect(&mut self, sample: f32) -> f32 {
        let clean = sanitize_sample(sample);
        let subsamples = self.detect_subsamples(clean);
        let mut peak = clean.abs();
        let mut phase = 0;
        while phase < POLYPHASE_PHASES {
            peak = max_f32(peak, subsamples[phase].abs());
            phase += 1;
        }
        sanitize_sample(peak)
    }
}

#[derive(Debug, Clone)]
pub struct TruePeakOversampleLimiter {
    config: TruePeakLimiterConfig,
    ceiling_linear: f32,
    ceiling_target: f32,
    drive_linear: f32,
    attack_coeff: f32,
    release_coeff: f32,
    detector_l: PolyphaseFirDetector4x,
    detector_r: PolyphaseFirDetector4x,
    delay_l: [f32; MAX_LOOKAHEAD_SAMPLES],
    delay_r: [f32; MAX_LOOKAHEAD_SAMPLES],
    req_gain_l: [f32; MAX_LOOKAHEAD_SAMPLES],
    req_gain_r: [f32; MAX_LOOKAHEAD_SAMPLES],
    delay_pos: usize,
    env_gain_l: f32,
    env_gain_r: f32,
    metrics: TruePeakLimiterMetrics,
}

impl TruePeakOversampleLimiter {
    pub fn new(config: TruePeakLimiterConfig) -> Result<Self, TruePeakLimiterError> {
        config.validate()?;
        let ceiling_linear = db_to_linear(config.ceiling_dbtp);
        let ceiling_target = ceiling_linear * CEILING_SAFETY_FACTOR;
        let drive_linear = db_to_linear(config.drive_db);
        let attack_coeff = time_ms_to_coeff(config.attack_ms, config.sample_rate_hz);
        let release_coeff = time_ms_to_coeff(config.release_ms, config.sample_rate_hz);

        Ok(Self {
            config,
            ceiling_linear,
            ceiling_target,
            drive_linear,
            attack_coeff,
            release_coeff,
            detector_l: PolyphaseFirDetector4x::new(),
            detector_r: PolyphaseFirDetector4x::new(),
            delay_l: [0.0; MAX_LOOKAHEAD_SAMPLES],
            delay_r: [0.0; MAX_LOOKAHEAD_SAMPLES],
            req_gain_l: [1.0; MAX_LOOKAHEAD_SAMPLES],
            req_gain_r: [1.0; MAX_LOOKAHEAD_SAMPLES],
            delay_pos: 0,
            env_gain_l: 1.0,
            env_gain_r: 1.0,
            metrics: TruePeakLimiterMetrics::default(),
        })
    }

    pub fn set_config(
        &mut self,
        config: TruePeakLimiterConfig,
    ) -> Result<(), TruePeakLimiterError> {
        config.validate()?;
        let lookahead_changed = config.lookahead_samples != self.config.lookahead_samples;
        self.config = config;
        self.ceiling_linear = db_to_linear(config.ceiling_dbtp);
        self.ceiling_target = self.ceiling_linear * CEILING_SAFETY_FACTOR;
        self.drive_linear = db_to_linear(config.drive_db);
        self.attack_coeff = time_ms_to_coeff(config.attack_ms, config.sample_rate_hz);
        self.release_coeff = time_ms_to_coeff(config.release_ms, config.sample_rate_hz);
        if lookahead_changed {
            self.delay_pos = 0;
            self.delay_l = [0.0; MAX_LOOKAHEAD_SAMPLES];
            self.delay_r = [0.0; MAX_LOOKAHEAD_SAMPLES];
            self.req_gain_l = [1.0; MAX_LOOKAHEAD_SAMPLES];
            self.req_gain_r = [1.0; MAX_LOOKAHEAD_SAMPLES];
        }
        Ok(())
    }

    pub fn config(&self) -> TruePeakLimiterConfig {
        self.config
    }

    pub fn latency_samples(&self) -> usize {
        self.config.lookahead_samples
    }

    pub fn metrics(&self) -> TruePeakLimiterMetrics {
        self.metrics
    }

    pub fn reset_metrics(&mut self) {
        self.metrics = TruePeakLimiterMetrics::default();
    }

    pub fn reset(&mut self) {
        self.detector_l.reset();
        self.detector_r.reset();
        self.delay_l = [0.0; MAX_LOOKAHEAD_SAMPLES];
        self.delay_r = [0.0; MAX_LOOKAHEAD_SAMPLES];
        self.req_gain_l = [1.0; MAX_LOOKAHEAD_SAMPLES];
        self.req_gain_r = [1.0; MAX_LOOKAHEAD_SAMPLES];
        self.delay_pos = 0;
        self.env_gain_l = 1.0;
        self.env_gain_r = 1.0;
        self.metrics = TruePeakLimiterMetrics::default();
    }

    pub fn is_valid_finite_state(&self) -> bool {
        if !self.env_gain_l.is_finite() || !self.env_gain_r.is_finite() {
            return false;
        }
        let mut i = 0;
        while i < self.config.lookahead_samples {
            if !self.delay_l[i].is_finite()
                || !self.delay_r[i].is_finite()
                || !self.req_gain_l[i].is_finite()
                || !self.req_gain_r[i].is_finite()
            {
                return false;
            }
            i += 1;
        }
        true
    }

    fn window_min_gains(&self) -> (f32, f32) {
        let len = self.config.lookahead_samples;
        let mut min_l = 1.0;
        let mut min_r = 1.0;
        let mut i = 0;
        while i < len {
            min_l = min_f32(min_l, self.req_gain_l[i]);
            min_r = min_f32(min_r, self.req_gain_r[i]);
            i += 1;
        }
        (sanitize_gain(min_l), sanitize_gain(min_r))
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let in_l = sanitize_sample(sanitize_sample(left) * self.drive_linear);
        let in_r = sanitize_sample(sanitize_sample(right) * self.drive_linear);

        let isp_l = self.detector_l.push_and_detect(in_l);
        let isp_r = self.detector_r.push_and_detect(in_r);
        let max_in_isp = max_f32(isp_l, isp_r);
        let in_dbtp = linear_to_db(max_in_isp);
        if in_dbtp > self.metrics.input_true_peak_dbtp {
            self.metrics.input_true_peak_dbtp = in_dbtp;
        }

        let target_l = if isp_l > self.ceiling_target && isp_l > DENORMAL_THRESHOLD {
            sanitize_gain(self.ceiling_target / isp_l)
        } else {
            1.0
        };
        let target_r = if isp_r > self.ceiling_target && isp_r > DENORMAL_THRESHOLD {
            sanitize_gain(self.ceiling_target / isp_r)
        } else {
            1.0
        };

        let link = self.config.stereo_link;
        let linked = min_f32(target_l, target_r);
        let req_l = sanitize_gain(linked * link + target_l * (1.0 - link));
        let req_r = sanitize_gain(linked * link + target_r * (1.0 - link));

        let pos = self.delay_pos;
        let delayed_l = self.delay_l[pos];
        let delayed_r = self.delay_r[pos];
        let req_at_out_l = sanitize_gain(self.req_gain_l[pos]);
        let req_at_out_r = sanitize_gain(self.req_gain_r[pos]);

        self.delay_l[pos] = in_l;
        self.delay_r[pos] = in_r;
        self.req_gain_l[pos] = req_l;
        self.req_gain_r[pos] = req_r;
        self.delay_pos = (pos + 1) % self.config.lookahead_samples;

        let (win_min_l, win_min_r) = self.window_min_gains();

        let next_env_l = if win_min_l < self.env_gain_l {
            let smoothed =
                self.attack_coeff * self.env_gain_l + (1.0 - self.attack_coeff) * win_min_l;
            min_f32(smoothed, req_at_out_l)
        } else {
            self.release_coeff * self.env_gain_l + (1.0 - self.release_coeff) * win_min_l
        };

        let next_env_r = if win_min_r < self.env_gain_r {
            let smoothed =
                self.attack_coeff * self.env_gain_r + (1.0 - self.attack_coeff) * win_min_r;
            min_f32(smoothed, req_at_out_r)
        } else {
            self.release_coeff * self.env_gain_r + (1.0 - self.release_coeff) * win_min_r
        };

        self.env_gain_l = sanitize_gain(min_f32(next_env_l, req_at_out_l));
        self.env_gain_r = sanitize_gain(min_f32(next_env_r, req_at_out_r));

        let mut out_l = sanitize_sample(delayed_l * self.env_gain_l);
        let mut out_r = sanitize_sample(delayed_r * self.env_gain_r);

        if out_l > self.ceiling_linear {
            out_l = self.ceiling_linear;
            self.metrics.clamp_events = self.metrics.clamp_events.saturating_add(1);
        } else if out_l < -self.ceiling_linear {
            out_l = -self.ceiling_linear;
            self.metrics.clamp_events = self.metrics.clamp_events.saturating_add(1);
        }

        if out_r > self.ceiling_linear {
            out_r = self.ceiling_linear;
            self.metrics.clamp_events = self.metrics.clamp_events.saturating_add(1);
        } else if out_r < -self.ceiling_linear {
            out_r = -self.ceiling_linear;
            self.metrics.clamp_events = self.metrics.clamp_events.saturating_add(1);
        }

        let out_peak = max_f32(out_l.abs(), out_r.abs());
        let out_dbtp = linear_to_db(out_peak);
        if out_dbtp > self.metrics.output_true_peak_dbtp {
            self.metrics.output_true_peak_dbtp = out_dbtp;
        }

        let gr_db = -linear_to_db(min_f32(self.env_gain_l, self.env_gain_r));
        if gr_db.is_finite() && gr_db > self.metrics.max_gain_reduction_db {
            self.metrics.max_gain_reduction_db = gr_db;
        }

        self.metrics.last_gain_l = self.env_gain_l;
        self.metrics.last_gain_r = self.env_gain_r;

        (out_l, out_r)
    }

    pub fn process_stereo_buffer(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), TruePeakLimiterError> {
        if left.len() != right.len() {
            return Err(TruePeakLimiterError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < left.len() {
            let (out_l, out_r) = self.process_frame(left[i], right[i]);
            left[i] = out_l;
            right[i] = out_r;
            i += 1;
        }
        Ok(())
    }

    pub fn process_interleaved_stereo(
        &mut self,
        samples: &mut [f32],
    ) -> Result<(), TruePeakLimiterError> {
        if !samples.len().is_multiple_of(2) {
            return Err(TruePeakLimiterError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < samples.len() {
            let (out_l, out_r) = self.process_frame(samples[i], samples[i + 1]);
            samples[i] = out_l;
            samples[i + 1] = out_r;
            i += 2;
        }
        Ok(())
    }
}
