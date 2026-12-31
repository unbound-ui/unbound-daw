use core::fmt;

const MAX_LOOKAHEAD_SAMPLES: usize = 512;
const DEFAULT_LOOKAHEAD_SAMPLES: usize = 128;
const DENORMAL_THRESHOLD: f32 = 1.0e-20_f32;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0_f32;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0_f32;
const MIN_CEILING_DB: f32 = -24.0_f32;
const MAX_CEILING_DB: f32 = 0.0_f32;
const MIN_DRIVE_DB: f32 = -24.0_f32;
const MAX_DRIVE_DB: f32 = 24.0_f32;
const MIN_RELEASE_MS: f32 = 1.0_f32;
const MAX_RELEASE_MS: f32 = 2_000.0_f32;
const MIN_STEREO_LINK: f32 = 0.0_f32;
const MAX_STEREO_LINK: f32 = 1.0_f32;
const LN_10_OVER_20: f32 = 0.115_129_255_f32;
const TWENTY_OVER_LN_10: f32 = 8.685_889_638_f32;
const LOG2_E: f32 = 1.442_695_041_f32;
const LN_2: f32 = 0.693_147_181_f32;
const PEAK_FLOOR_LINEAR: f32 = 1.0e-12_f32;
const MIN_GAIN_FLOOR: f32 = 1.0e-6_f32;
const FIR_TAPS: usize = 8;

const FIR_PHASE_1: [f32; FIR_TAPS] = [
    -0.002_139_f32,
    0.015_625_f32,
    -0.088_388_f32,
    0.896_398_f32,
    0.228_724_f32,
    -0.061_397_f32,
    0.012_886_f32,
    -0.001_709_f32,
];

const FIR_PHASE_2: [f32; FIR_TAPS] = [
    -0.004_689_f32,
    0.029_789_f32,
    -0.113_977_f32,
    0.588_877_f32,
    0.588_877_f32,
    -0.113_977_f32,
    0.029_789_f32,
    -0.004_689_f32,
];

const FIR_PHASE_3: [f32; FIR_TAPS] = [
    -0.001_709_f32,
    0.012_886_f32,
    -0.061_397_f32,
    0.228_724_f32,
    0.896_398_f32,
    -0.088_388_f32,
    0.015_625_f32,
    -0.002_139_f32,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LimiterError {
    InvalidSampleRate,
    InvalidCeilingDb,
    InvalidDriveDb,
    InvalidReleaseMs,
    InvalidLookaheadSamples,
    InvalidStereoLink,
    BufferLengthMismatch,
}

impl LimiterError {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 至 384000 Hz 之间",
            Self::InvalidCeilingDb => "天花板电平无效，必须在 -24.0 至 0.0 dB 之间",
            Self::InvalidDriveDb => "输入增益无效，必须在 -24.0 至 24.0 dB 之间",
            Self::InvalidReleaseMs => "释放时间无效，必须在 1.0 至 2000.0 ms 之间",
            Self::InvalidLookaheadSamples => "前瞻采样数无效，必须在 1 至 512 之间",
            Self::InvalidStereoLink => "立体声联动系数无效，必须在 0.0 至 1.0 之间",
            Self::BufferLengthMismatch => "左右声道缓冲区长度不一致",
        }
    }
}

impl fmt::Display for LimiterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl core::error::Error for LimiterError {}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PeakDetectionMode {
    SamplePeak,
    TruePeak4xCubic,
    #[default]
    TruePeak4xFir,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LimiterConfig {
    pub sample_rate_hz: f32,
    pub ceiling_db: f32,
    pub drive_db: f32,
    pub release_ms: f32,
    pub lookahead_samples: usize,
    pub stereo_link: f32,
    pub detection_mode: PeakDetectionMode,
}

impl Default for LimiterConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0_f32,
            ceiling_db: -1.0_f32,
            drive_db: 0.0_f32,
            release_ms: 50.0_f32,
            lookahead_samples: DEFAULT_LOOKAHEAD_SAMPLES,
            stereo_link: 1.0_f32,
            detection_mode: PeakDetectionMode::TruePeak4xFir,
        }
    }
}

impl LimiterConfig {
    pub fn validate(&self) -> Result<(), LimiterError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(LimiterError::InvalidSampleRate);
        }
        if !self.ceiling_db.is_finite()
            || self.ceiling_db < MIN_CEILING_DB
            || self.ceiling_db > MAX_CEILING_DB
        {
            return Err(LimiterError::InvalidCeilingDb);
        }
        if !self.drive_db.is_finite()
            || self.drive_db < MIN_DRIVE_DB
            || self.drive_db > MAX_DRIVE_DB
        {
            return Err(LimiterError::InvalidDriveDb);
        }
        if !self.release_ms.is_finite()
            || self.release_ms < MIN_RELEASE_MS
            || self.release_ms > MAX_RELEASE_MS
        {
            return Err(LimiterError::InvalidReleaseMs);
        }
        if self.lookahead_samples == 0 || self.lookahead_samples > MAX_LOOKAHEAD_SAMPLES {
            return Err(LimiterError::InvalidLookaheadSamples);
        }
        if !self.stereo_link.is_finite()
            || self.stereo_link < MIN_STEREO_LINK
            || self.stereo_link > MAX_STEREO_LINK
        {
            return Err(LimiterError::InvalidStereoLink);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LimiterMeter {
    pub input_peak_linear: f32,
    pub detected_true_peak_linear: f32,
    pub output_peak_linear: f32,
    pub current_gain_linear: f32,
    pub max_gain_reduction_db: f32,
    pub headroom_db: f32,
    pub limited_samples: u64,
    pub sanitized_non_finite_samples: u64,
}

impl Default for LimiterMeter {
    fn default() -> Self {
        Self {
            input_peak_linear: 0.0_f32,
            detected_true_peak_linear: 0.0_f32,
            output_peak_linear: 0.0_f32,
            current_gain_linear: 1.0_f32,
            max_gain_reduction_db: 0.0_f32,
            headroom_db: 120.0_f32,
            limited_samples: 0,
            sanitized_non_finite_samples: 0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct MinDeque {
    indices: [u64; MAX_LOOKAHEAD_SAMPLES],
    values: [f32; MAX_LOOKAHEAD_SAMPLES],
    head: usize,
    tail: usize,
    len: usize,
}

impl MinDeque {
    const fn new() -> Self {
        Self {
            indices: [0; MAX_LOOKAHEAD_SAMPLES],
            values: [1.0_f32; MAX_LOOKAHEAD_SAMPLES],
            head: 0,
            tail: 0,
            len: 0,
        }
    }

    fn reset(&mut self) {
        self.head = 0;
        self.tail = 0;
        self.len = 0;
    }

    fn push_and_min(&mut self, index: u64, value: f32, window: usize) -> f32 {
        let clamped_value = sanitize_gain(value);
        let cutoff = index.saturating_sub(window as u64);
        while self.len > 0 && self.indices[self.head] <= cutoff {
            self.head = (self.head + 1) % MAX_LOOKAHEAD_SAMPLES;
            self.len -= 1;
        }
        while self.len > 0 {
            let back = (self.tail + MAX_LOOKAHEAD_SAMPLES - 1) % MAX_LOOKAHEAD_SAMPLES;
            if self.values[back] >= clamped_value {
                self.tail = back;
                self.len -= 1;
            } else {
                break;
            }
        }
        self.indices[self.tail] = index;
        self.values[self.tail] = clamped_value;
        self.tail = (self.tail + 1) % MAX_LOOKAHEAD_SAMPLES;
        self.len += 1;
        self.values[self.head]
    }
}

#[derive(Clone, Copy, Debug)]
struct PeakDetector {
    history: [f32; FIR_TAPS],
    pos: usize,
}

impl PeakDetector {
    const fn new() -> Self {
        Self {
            history: [0.0_f32; FIR_TAPS],
            pos: 0,
        }
    }

    fn reset(&mut self) {
        self.history = [0.0_f32; FIR_TAPS];
        self.pos = 0;
    }

    fn push_and_estimate(&mut self, sample: f32, mode: PeakDetectionMode) -> f32 {
        self.history[self.pos] = sample;
        self.pos = (self.pos + 1) % FIR_TAPS;
        match mode {
            PeakDetectionMode::SamplePeak => sample.abs(),
            PeakDetectionMode::TruePeak4xCubic => {
                let y0 = self.get_recent(3);
                let y1 = self.get_recent(2);
                let y2 = self.get_recent(1);
                let y3 = self.get_recent(0);
                let mut peak = y1.abs().max(y2.abs()).max(y3.abs());
                let p1 = cubic_hermite(y0, y1, y2, y3, 0.25_f32).abs();
                let p2 = cubic_hermite(y0, y1, y2, y3, 0.50_f32).abs();
                let p3 = cubic_hermite(y0, y1, y2, y3, 0.75_f32).abs();
                peak = peak.max(p1).max(p2).max(p3);
                sanitize_non_negative(peak)
            }
            PeakDetectionMode::TruePeak4xFir => {
                let mut p1 = 0.0_f32;
                let mut p2 = 0.0_f32;
                let mut p3 = 0.0_f32;
                let mut tap = 0;
                while tap < FIR_TAPS {
                    let s = self.get_recent(FIR_TAPS - 1 - tap);
                    p1 += s * FIR_PHASE_1[tap];
                    p2 += s * FIR_PHASE_2[tap];
                    p3 += s * FIR_PHASE_3[tap];
                    tap += 1;
                }
                let center = self.get_recent(FIR_TAPS / 2).abs();
                let peak = sample
                    .abs()
                    .max(center)
                    .max(p1.abs())
                    .max(p2.abs())
                    .max(p3.abs());
                sanitize_non_negative(peak)
            }
        }
    }

    fn get_recent(&self, back: usize) -> f32 {
        let idx = (self.pos + FIR_TAPS - 1 - (back % FIR_TAPS)) % FIR_TAPS;
        self.history[idx]
    }
}

#[derive(Clone, Debug)]
pub struct LookaheadLimiter {
    config: LimiterConfig,
    ceiling_linear: f32,
    drive_linear: f32,
    attack_step: f32,
    release_coeff: f32,
    delay_left: [f32; MAX_LOOKAHEAD_SAMPLES],
    delay_right: [f32; MAX_LOOKAHEAD_SAMPLES],
    write_pos: usize,
    deque_left: MinDeque,
    deque_right: MinDeque,
    detector_left: PeakDetector,
    detector_right: PeakDetector,
    env_gain_left: f32,
    env_gain_right: f32,
    sample_counter: u64,
    meter: LimiterMeter,
}

impl LookaheadLimiter {
    pub fn new(config: LimiterConfig) -> Result<Self, LimiterError> {
        config.validate()?;
        let ceiling_linear = db_to_linear(config.ceiling_db).clamp(MIN_GAIN_FLOOR, 1.0_f32);
        let drive_linear = db_to_linear(config.drive_db);
        let attack_step = 1.0_f32 / (config.lookahead_samples as f32);
        let release_samples = (config.release_ms * 0.001_f32) * config.sample_rate_hz;
        let release_coeff =
            exp_approx(-1.0_f32 / release_samples.max(1.0_f32)).clamp(0.0_f32, 1.0_f32);

        Ok(Self {
            config,
            ceiling_linear,
            drive_linear,
            attack_step,
            release_coeff,
            delay_left: [0.0_f32; MAX_LOOKAHEAD_SAMPLES],
            delay_right: [0.0_f32; MAX_LOOKAHEAD_SAMPLES],
            write_pos: 0,
            deque_left: MinDeque::new(),
            deque_right: MinDeque::new(),
            detector_left: PeakDetector::new(),
            detector_right: PeakDetector::new(),
            env_gain_left: 1.0_f32,
            env_gain_right: 1.0_f32,
            sample_counter: 0,
            meter: LimiterMeter::default(),
        })
    }

    pub fn config(&self) -> LimiterConfig {
        self.config
    }

    pub fn latency_samples(&self) -> usize {
        self.config.lookahead_samples
    }

    pub fn meter(&self) -> LimiterMeter {
        self.meter
    }

    pub fn reset_meter(&mut self) {
        self.meter = LimiterMeter {
            current_gain_linear: self.env_gain_left.min(self.env_gain_right),
            ..LimiterMeter::default()
        };
    }

    pub fn update_config(&mut self, config: LimiterConfig) -> Result<(), LimiterError> {
        config.validate()?;
        let lookahead_changed = config.lookahead_samples != self.config.lookahead_samples;
        self.config = config;
        self.ceiling_linear = db_to_linear(config.ceiling_db).clamp(MIN_GAIN_FLOOR, 1.0_f32);
        self.drive_linear = db_to_linear(config.drive_db);
        self.attack_step = 1.0_f32 / (config.lookahead_samples as f32);
        let release_samples = (config.release_ms * 0.001_f32) * config.sample_rate_hz;
        self.release_coeff =
            exp_approx(-1.0_f32 / release_samples.max(1.0_f32)).clamp(0.0_f32, 1.0_f32);
        if lookahead_changed {
            self.reset();
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        self.delay_left = [0.0_f32; MAX_LOOKAHEAD_SAMPLES];
        self.delay_right = [0.0_f32; MAX_LOOKAHEAD_SAMPLES];
        self.write_pos = 0;
        self.deque_left.reset();
        self.deque_right.reset();
        self.detector_left.reset();
        self.detector_right.reset();
        self.env_gain_left = 1.0_f32;
        self.env_gain_right = 1.0_f32;
        self.sample_counter = 0;
        self.meter = LimiterMeter::default();
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let (clean_l, bad_l) = sanitize_sample(left);
        let (clean_r, bad_r) = sanitize_sample(right);
        if bad_l {
            self.meter.sanitized_non_finite_samples += 1;
        }
        if bad_r {
            self.meter.sanitized_non_finite_samples += 1;
        }

        let (driven_l, bad_dl) = sanitize_sample(clean_l * self.drive_linear);
        let (driven_r, bad_dr) = sanitize_sample(clean_r * self.drive_linear);
        if bad_dl {
            self.meter.sanitized_non_finite_samples += 1;
        }
        if bad_dr {
            self.meter.sanitized_non_finite_samples += 1;
        }

        let in_peak = driven_l.abs().max(driven_r.abs());
        if in_peak > self.meter.input_peak_linear {
            self.meter.input_peak_linear = in_peak;
        }

        let peak_l = self
            .detector_left
            .push_and_estimate(driven_l, self.config.detection_mode);
        let peak_r = self
            .detector_right
            .push_and_estimate(driven_r, self.config.detection_mode);
        let frame_true_peak = peak_l.max(peak_r);
        if frame_true_peak > self.meter.detected_true_peak_linear {
            self.meter.detected_true_peak_linear = frame_true_peak;
        }
        self.meter.headroom_db = estimate_headroom_db(frame_true_peak, self.ceiling_linear);

        let raw_req_l = if peak_l > self.ceiling_linear {
            (self.ceiling_linear / peak_l).clamp(MIN_GAIN_FLOOR, 1.0_f32)
        } else {
            1.0_f32
        };
        let raw_req_r = if peak_r > self.ceiling_linear {
            (self.ceiling_linear / peak_r).clamp(MIN_GAIN_FLOOR, 1.0_f32)
        } else {
            1.0_f32
        };

        let linked_min = raw_req_l.min(raw_req_r);
        let link = self.config.stereo_link;
        let req_l = raw_req_l + link * (linked_min - raw_req_l);
        let req_r = raw_req_r + link * (linked_min - raw_req_r);

        let idx = self.sample_counter;
        self.sample_counter = self.sample_counter.wrapping_add(1);
        let lookahead = self.config.lookahead_samples;

        let target_l = self.deque_left.push_and_min(idx, req_l, lookahead);
        let target_r = self.deque_right.push_and_min(idx, req_r, lookahead);

        self.env_gain_left = update_envelope(
            self.env_gain_left,
            target_l,
            self.attack_step,
            self.release_coeff,
        );
        self.env_gain_right = update_envelope(
            self.env_gain_right,
            target_r,
            self.attack_step,
            self.release_coeff,
        );

        let delayed_l = self.delay_left[self.write_pos];
        let delayed_r = self.delay_right[self.write_pos];
        self.delay_left[self.write_pos] = driven_l;
        self.delay_right[self.write_pos] = driven_r;
        self.write_pos = (self.write_pos + 1) % lookahead;

        let applied_l = self.env_gain_left;
        let applied_r = self.env_gain_right;
        let applied_min = applied_l.min(applied_r);
        self.meter.current_gain_linear = applied_min;

        let gr_db = -linear_to_db(applied_min);
        if gr_db > self.meter.max_gain_reduction_db {
            self.meter.max_gain_reduction_db = gr_db;
        }
        if applied_min < 0.999_9_f32 {
            self.meter.limited_samples += 1;
        }

        let mut out_l = flush_denormal(delayed_l * applied_l);
        let mut out_r = flush_denormal(delayed_r * applied_r);

        let (san_l, out_bad_l) = sanitize_sample(out_l);
        let (san_r, out_bad_r) = sanitize_sample(out_r);
        if out_bad_l {
            self.meter.sanitized_non_finite_samples += 1;
        }
        if out_bad_r {
            self.meter.sanitized_non_finite_samples += 1;
        }

        out_l = san_l.clamp(-self.ceiling_linear, self.ceiling_linear);
        out_r = san_r.clamp(-self.ceiling_linear, self.ceiling_linear);

        let out_peak = out_l.abs().max(out_r.abs());
        if out_peak > self.meter.output_peak_linear {
            self.meter.output_peak_linear = out_peak;
        }

        (out_l, out_r)
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), LimiterError> {
        if left.len() != right.len() {
            return Err(LimiterError::BufferLengthMismatch);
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
}

pub fn estimate_true_peak_4x_cubic(s0: f32, s1: f32, s2: f32, s3: f32) -> f32 {
    let (y0, _) = sanitize_sample(s0);
    let (y1, _) = sanitize_sample(s1);
    let (y2, _) = sanitize_sample(s2);
    let (y3, _) = sanitize_sample(s3);
    let mut peak = y0.abs().max(y1.abs()).max(y2.abs()).max(y3.abs());
    peak = peak.max(cubic_hermite(y0, y1, y2, y3, 0.25_f32).abs());
    peak = peak.max(cubic_hermite(y0, y1, y2, y3, 0.50_f32).abs());
    peak = peak.max(cubic_hermite(y0, y1, y2, y3, 0.75_f32).abs());
    sanitize_non_negative(peak)
}

pub fn estimate_headroom_db(peak_linear: f32, ceiling_linear: f32) -> f32 {
    let p = sanitize_non_negative(peak_linear).max(PEAK_FLOOR_LINEAR);
    let c = sanitize_non_negative(ceiling_linear).max(PEAK_FLOOR_LINEAR);
    linear_to_db(c) - linear_to_db(p)
}

pub fn db_to_linear(db: f32) -> f32 {
    if !db.is_finite() {
        return 0.0_f32;
    }
    let clamped = db.clamp(-120.0_f32, 60.0_f32);
    flush_denormal(exp_approx(clamped * LN_10_OVER_20))
}

pub fn linear_to_db(linear: f32) -> f32 {
    let safe = sanitize_non_negative(linear).max(PEAK_FLOOR_LINEAR);
    ln_approx(safe) * TWENTY_OVER_LN_10
}

fn update_envelope(current: f32, target: f32, attack_step: f32, release_coeff: f32) -> f32 {
    let next = if target < current {
        let stepped = current - attack_step;
        if stepped > target { stepped } else { target }
    } else {
        target + (current - target) * release_coeff
    };
    flush_denormal(sanitize_gain(next))
}

fn cubic_hermite(y0: f32, y1: f32, y2: f32, y3: f32, t: f32) -> f32 {
    let c0 = y1;
    let c1 = 0.5_f32 * (y2 - y0);
    let c2 = y0 - 2.5_f32 * y1 + 2.0_f32 * y2 - 0.5_f32 * y3;
    let c3 = 0.5_f32 * (y3 - y0) + 1.5_f32 * (y1 - y2);
    ((c3 * t + c2) * t + c1) * t + c0
}

fn sanitize_sample(x: f32) -> (f32, bool) {
    if !x.is_finite() {
        return (0.0_f32, true);
    }
    (flush_denormal(x), false)
}

fn sanitize_non_negative(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0_f32 {
        return 0.0_f32;
    }
    flush_denormal(x)
}

fn sanitize_gain(x: f32) -> f32 {
    if !x.is_finite() {
        return 1.0_f32;
    }
    x.clamp(MIN_GAIN_FLOOR, 1.0_f32)
}

fn flush_denormal(x: f32) -> f32 {
    if x.abs() < DENORMAL_THRESHOLD || x.is_subnormal() {
        0.0_f32
    } else {
        x
    }
}

fn exp_approx(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0_f32;
    }
    let clamped = x.clamp(-80.0_f32, 80.0_f32);
    let scaled = clamped * LOG2_E;
    let k = floor_f32(scaled) as i32;
    let frac = scaled - (k as f32);
    let r = frac * LN_2;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r3 * r;
    let r5 = r4 * r;
    let poly = 1.0_f32
        + r
        + r2 * 0.5_f32
        + r3 * (1.0_f32 / 6.0_f32)
        + r4 * (1.0_f32 / 24.0_f32)
        + r5 * (1.0_f32 / 120.0_f32);
    ldexp_f32(poly, k)
}

fn ln_approx(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0_f32 {
        return -120.0_f32;
    }
    let bits = x.to_bits();
    let exp_unbiased = ((bits >> 23) & 0xff) as i32 - 127;
    let mant_bits = (bits & 0x007f_ffff) | 0x3f80_0000;
    let m = f32::from_bits(mant_bits);
    let y = (m - 1.0_f32) / (m + 1.0_f32);
    let y2 = y * y;
    let series = y
        * (1.0_f32
            + y2 * ((1.0_f32 / 3.0_f32)
                + y2 * ((1.0_f32 / 5.0_f32)
                    + y2 * ((1.0_f32 / 7.0_f32) + y2 * (1.0_f32 / 9.0_f32)))));
    (exp_unbiased as f32) * LN_2 + 2.0_f32 * series
}

fn floor_f32(x: f32) -> f32 {
    let truncated = x as i32 as f32;
    if x < truncated {
        truncated - 1.0_f32
    } else {
        truncated
    }
}

fn ldexp_f32(x: f32, exp: i32) -> f32 {
    let mut e = exp;
    if e < -126 {
        return 0.0_f32;
    }
    if e > 127 {
        e = 127;
    }
    let scale_bits = ((e + 127) as u32) << 23;
    let scale = f32::from_bits(scale_bits);
    x * scale
}

#[cfg(test)]
mod tests;
