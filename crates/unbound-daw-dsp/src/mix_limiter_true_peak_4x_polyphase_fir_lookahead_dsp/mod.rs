#![cfg_attr(not(test), no_std)]

use core::fmt;

const POLYPHASE_COUNT: usize = 4;
const TAPS_PER_PHASE: usize = 12;
const MAX_LOOKAHEAD_SAMPLES: usize = 512;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CEILING_DBTP: f64 = -60.0;
const MAX_CEILING_DBTP: f64 = 0.0;
const MIN_INPUT_GAIN_DB: f64 = -24.0;
const MAX_INPUT_GAIN_DB: f64 = 24.0;
const MIN_RELEASE_MS: f64 = 1.0;
const MAX_RELEASE_MS: f64 = 2_000.0;
const LN2: f64 = 0.693_147_180_559_945_3;
const LN10: f64 = 2.302_585_092_994_046;
const DB_FLOOR: f64 = -240.0;
const LIN_FLOOR: f64 = 1.0e-12;

const ITU_BS1770_4X_RAW: [[f64; TAPS_PER_PHASE]; POLYPHASE_COUNT] = [
    [
        0.001_708_984_375,
        0.010_986_328_125,
        -0.019_653_320_312_5,
        0.033_203_125,
        -0.059_448_242_187_5,
        0.137_329_101_562_5,
        0.972_167_968_75,
        -0.102_294_921_875,
        0.047_607_421_875,
        -0.026_611_328_125,
        0.014_892_578_125,
        -0.008_300_781_25,
    ],
    [
        -0.029_174_804_687_5,
        0.029_296_875,
        -0.051_757_812_5,
        0.089_111_328_125,
        -0.166_503_906_25,
        0.465_087_890_625,
        0.779_785_156_25,
        -0.200_317_382_812_5,
        0.101_562_5,
        -0.058_227_539_062_5,
        0.033_081_054_687_5,
        -0.018_920_898_437_5,
    ],
    [
        -0.018_920_898_437_5,
        0.033_081_054_687_5,
        -0.058_227_539_062_5,
        0.101_562_5,
        -0.200_317_382_812_5,
        0.779_785_156_25,
        0.465_087_890_625,
        -0.166_503_906_25,
        0.089_111_328_125,
        -0.051_757_812_5,
        0.029_296_875,
        -0.029_174_804_687_5,
    ],
    [
        -0.008_300_781_25,
        0.014_892_578_125,
        -0.026_611_328_125,
        0.047_607_421_875,
        -0.102_294_921_875,
        0.972_167_968_75,
        0.137_329_101_562_5,
        -0.059_448_242_187_5,
        0.033_203_125,
        -0.019_653_320_312_5,
        0.010_986_328_125,
        0.001_708_984_375,
    ],
];

const fn phase_sum(phase: usize) -> f64 {
    let mut sum = 0.0;
    let mut i = 0;
    while i < TAPS_PER_PHASE {
        sum += ITU_BS1770_4X_RAW[phase][i];
        i += 1;
    }
    sum
}

const fn build_normalized_kernel() -> [[f64; TAPS_PER_PHASE]; POLYPHASE_COUNT] {
    let mut out = [[0.0; TAPS_PER_PHASE]; POLYPHASE_COUNT];
    let mut p = 0;
    while p < POLYPHASE_COUNT {
        let s = phase_sum(p);
        let inv = if s > 0.0 { 1.0 / s } else { 1.0 };
        let mut i = 0;
        while i < TAPS_PER_PHASE {
            out[p][i] = ITU_BS1770_4X_RAW[p][i] * inv;
            i += 1;
        }
        p += 1;
    }
    out
}

const ITU_BS1770_4X_KERNEL: [[f64; TAPS_PER_PHASE]; POLYPHASE_COUNT] = build_normalized_kernel();

pub fn itu_bs1770_4x_kernel() -> &'static [[f64; TAPS_PER_PHASE]; POLYPHASE_COUNT] {
    &ITU_BS1770_4X_KERNEL
}

pub fn max_lookahead_samples() -> usize {
    MAX_LOOKAHEAD_SAMPLES
}

pub fn polyphase_count() -> usize {
    POLYPHASE_COUNT
}

pub fn taps_per_phase() -> usize {
    TAPS_PER_PHASE
}

fn sanitize(x: f64) -> f64 {
    if x.is_finite() { x } else { 0.0 }
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

fn min_f64(a: f64, b: f64) -> f64 {
    if a < b { a } else { b }
}

fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn round_to_i32(x: f64) -> i32 {
    if x >= 0.0 {
        (x + 0.5) as i32
    } else {
        (x - 0.5) as i32
    }
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let xc = clamp_f64(x, -700.0, 700.0);
    let k = round_to_i32(xc / LN2);
    let r = xc - (k as f64) * LN2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 16 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let biased = k + 1023;
    if biased <= 0 {
        return 0.0;
    }
    if biased >= 2047 {
        return f64::from_bits(0x7fe0_0000_0000_0000);
    }
    let pow2 = f64::from_bits((biased as u64) << 52);
    sum * pow2
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= LIN_FLOOR {
        return DB_FLOOR * LN10 / 20.0;
    }
    let bits = x.to_bits();
    let biased = ((bits >> 52) & 0x7ff) as i32;
    let e = biased - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | (1023_u64 << 52);
    let m = f64::from_bits(mant_bits);
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut pow = t;
    let mut sum = 0.0;
    let mut i = 0;
    while i < 16 {
        sum += pow / ((2 * i + 1) as f64);
        pow *= t2;
        i += 1;
    }
    (e as f64) * LN2 + 2.0 * sum
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() || db <= DB_FLOOR {
        return 0.0;
    }
    exp_f64(db * (LN10 / 20.0))
}

pub fn linear_to_db(linear: f64) -> f64 {
    let clean = abs_f64(sanitize(linear));
    if clean <= LIN_FLOOR {
        DB_FLOOR
    } else {
        20.0 * ln_f64(clean) / LN10
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LimiterError {
    InvalidSampleRate,
    InvalidCeilingDbtp,
    InvalidInputGainDb,
    InvalidLookaheadSamples,
    InvalidReleaseMs,
    BufferLengthMismatch,
}

impl LimiterError {
    pub fn as_str_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 至 384000 Hz 之间",
            Self::InvalidCeilingDbtp => "真峰值上限无效，必须在 -60.0 dBTP 至 0.0 dBTP 之间",
            Self::InvalidInputGainDb => "输入增益无效，必须在 -24.0 dB 至 24.0 dB 之间",
            Self::InvalidLookaheadSamples => "前瞻采样数无效，必须在 1 至 512 采样之间",
            Self::InvalidReleaseMs => "释放时间无效，必须在 1.0 ms 至 2000.0 ms 之间",
            Self::BufferLengthMismatch => "左右声道缓冲区长度不一致",
        }
    }
}

impl fmt::Display for LimiterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChannelLinkMode {
    StereoLinked,
    DualMono,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LimiterConfig {
    pub sample_rate_hz: f64,
    pub ceiling_dbtp: f64,
    pub input_gain_db: f64,
    pub lookahead_samples: usize,
    pub release_ms: f64,
    pub auto_makeup: bool,
    pub link_mode: ChannelLinkMode,
}

impl Default for LimiterConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            ceiling_dbtp: -1.0,
            input_gain_db: 0.0,
            lookahead_samples: 64,
            release_ms: 50.0,
            auto_makeup: false,
            link_mode: ChannelLinkMode::StereoLinked,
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
        if !self.ceiling_dbtp.is_finite()
            || self.ceiling_dbtp < MIN_CEILING_DBTP
            || self.ceiling_dbtp > MAX_CEILING_DBTP
        {
            return Err(LimiterError::InvalidCeilingDbtp);
        }
        if !self.input_gain_db.is_finite()
            || self.input_gain_db < MIN_INPUT_GAIN_DB
            || self.input_gain_db > MAX_INPUT_GAIN_DB
        {
            return Err(LimiterError::InvalidInputGainDb);
        }
        if self.lookahead_samples == 0 || self.lookahead_samples > MAX_LOOKAHEAD_SAMPLES {
            return Err(LimiterError::InvalidLookaheadSamples);
        }
        if !self.release_ms.is_finite()
            || self.release_ms < MIN_RELEASE_MS
            || self.release_ms > MAX_RELEASE_MS
        {
            return Err(LimiterError::InvalidReleaseMs);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LimiterTelemetry {
    pub input_peak_lin: f64,
    pub true_peak_lin: f64,
    pub output_peak_lin: f64,
    pub gain_reduction_lin: f64,
    pub gain_reduction_db: f64,
    pub max_reduction_db: f64,
    pub active_latency_samples: usize,
    pub overshoot_clamped_count: u64,
}

impl Default for LimiterTelemetry {
    fn default() -> Self {
        Self {
            input_peak_lin: 0.0,
            true_peak_lin: 0.0,
            output_peak_lin: 0.0,
            gain_reduction_lin: 1.0,
            gain_reduction_db: 0.0,
            max_reduction_db: 0.0,
            active_latency_samples: 0,
            overshoot_clamped_count: 0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct TruePeak4xDetector {
    history: [f64; TAPS_PER_PHASE],
    write_pos: usize,
}

impl Default for TruePeak4xDetector {
    fn default() -> Self {
        Self::new()
    }
}

impl TruePeak4xDetector {
    pub fn new() -> Self {
        Self {
            history: [0.0; TAPS_PER_PHASE],
            write_pos: 0,
        }
    }

    pub fn reset(&mut self) {
        self.history = [0.0; TAPS_PER_PHASE];
        self.write_pos = 0;
    }

    pub fn process_sample(&mut self, sample: f64) -> [f64; POLYPHASE_COUNT] {
        let clean = sanitize(sample);
        self.history[self.write_pos] = clean;
        let mut out = [0.0; POLYPHASE_COUNT];
        let mut p = 0;
        while p < POLYPHASE_COUNT {
            let mut acc = 0.0;
            let mut t = 0;
            while t < TAPS_PER_PHASE {
                let idx = (self.write_pos + TAPS_PER_PHASE - t) % TAPS_PER_PHASE;
                acc += self.history[idx] * ITU_BS1770_4X_KERNEL[p][t];
                t += 1;
            }
            out[p] = sanitize(acc);
            p += 1;
        }
        self.write_pos = (self.write_pos + 1) % TAPS_PER_PHASE;
        out
    }

    pub fn peak_abs(&mut self, sample: f64) -> f64 {
        let clean = sanitize(sample);
        let phases = self.process_sample(clean);
        let mut peak = abs_f64(clean);
        let mut p = 0;
        while p < POLYPHASE_COUNT {
            let a = abs_f64(phases[p]);
            if a > peak {
                peak = a;
            }
            p += 1;
        }
        peak
    }
}

#[derive(Clone, Debug)]
struct LookaheadChannel {
    detector: TruePeak4xDetector,
    audio_delay: [f64; MAX_LOOKAHEAD_SAMPLES],
    req_gain_delay: [f64; MAX_LOOKAHEAD_SAMPLES],
    delay_pos: usize,
    envelope_gain: f64,
}

impl LookaheadChannel {
    fn new() -> Self {
        Self {
            detector: TruePeak4xDetector::new(),
            audio_delay: [0.0; MAX_LOOKAHEAD_SAMPLES],
            req_gain_delay: [1.0; MAX_LOOKAHEAD_SAMPLES],
            delay_pos: 0,
            envelope_gain: 1.0,
        }
    }

    fn reset(&mut self) {
        self.detector.reset();
        self.audio_delay = [0.0; MAX_LOOKAHEAD_SAMPLES];
        self.req_gain_delay = [1.0; MAX_LOOKAHEAD_SAMPLES];
        self.delay_pos = 0;
        self.envelope_gain = 1.0;
    }

    fn window_min_gain(&self, lookahead: usize) -> f64 {
        let mut min_g = 1.0;
        let mut i = 0;
        while i < lookahead {
            let g = self.req_gain_delay[i];
            if g < min_g {
                min_g = g;
            }
            i += 1;
        }
        min_g
    }
}

#[derive(Clone, Debug)]
pub struct TruePeakLookaheadLimiter {
    config: LimiterConfig,
    ceiling_lin: f64,
    input_gain_lin: f64,
    release_coeff: f64,
    attack_coeff: f64,
    left: LookaheadChannel,
    right: LookaheadChannel,
    telemetry: LimiterTelemetry,
}

impl TruePeakLookaheadLimiter {
    pub fn new(config: LimiterConfig) -> Result<Self, LimiterError> {
        config.validate()?;
        let ceiling_lin = db_to_linear(config.ceiling_dbtp);
        let input_gain_lin = db_to_linear(config.input_gain_db);
        let release_coeff = compute_release_coeff(config.sample_rate_hz, config.release_ms);
        let attack_coeff = compute_attack_coeff(config.lookahead_samples);
        let mut telemetry = LimiterTelemetry::default();
        telemetry.active_latency_samples = config.lookahead_samples;
        Ok(Self {
            config,
            ceiling_lin,
            input_gain_lin,
            release_coeff,
            attack_coeff,
            left: LookaheadChannel::new(),
            right: LookaheadChannel::new(),
            telemetry,
        })
    }

    pub fn config(&self) -> LimiterConfig {
        self.config
    }

    pub fn ceiling_lin(&self) -> f64 {
        self.ceiling_lin
    }

    pub fn latency_samples(&self) -> usize {
        self.config.lookahead_samples
    }

    pub fn telemetry(&self) -> LimiterTelemetry {
        self.telemetry
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.telemetry = LimiterTelemetry::default();
        self.telemetry.active_latency_samples = self.config.lookahead_samples;
    }

    pub fn set_ceiling_dbtp(&mut self, ceiling_dbtp: f64) -> Result<(), LimiterError> {
        if !ceiling_dbtp.is_finite()
            || ceiling_dbtp < MIN_CEILING_DBTP
            || ceiling_dbtp > MAX_CEILING_DBTP
        {
            return Err(LimiterError::InvalidCeilingDbtp);
        }
        self.config.ceiling_dbtp = ceiling_dbtp;
        self.ceiling_lin = db_to_linear(ceiling_dbtp);
        Ok(())
    }

    pub fn set_input_gain_db(&mut self, input_gain_db: f64) -> Result<(), LimiterError> {
        if !input_gain_db.is_finite()
            || input_gain_db < MIN_INPUT_GAIN_DB
            || input_gain_db > MAX_INPUT_GAIN_DB
        {
            return Err(LimiterError::InvalidInputGainDb);
        }
        self.config.input_gain_db = input_gain_db;
        self.input_gain_lin = db_to_linear(input_gain_db);
        Ok(())
    }

    pub fn set_release_ms(&mut self, release_ms: f64) -> Result<(), LimiterError> {
        if !release_ms.is_finite() || release_ms < MIN_RELEASE_MS || release_ms > MAX_RELEASE_MS {
            return Err(LimiterError::InvalidReleaseMs);
        }
        self.config.release_ms = release_ms;
        self.release_coeff = compute_release_coeff(self.config.sample_rate_hz, release_ms);
        Ok(())
    }

    pub fn set_lookahead_samples(&mut self, lookahead_samples: usize) -> Result<(), LimiterError> {
        if lookahead_samples == 0 || lookahead_samples > MAX_LOOKAHEAD_SAMPLES {
            return Err(LimiterError::InvalidLookaheadSamples);
        }
        self.config.lookahead_samples = lookahead_samples;
        self.attack_coeff = compute_attack_coeff(lookahead_samples);
        self.reset();
        Ok(())
    }

    pub fn set_link_mode(&mut self, link_mode: ChannelLinkMode) {
        self.config.link_mode = link_mode;
    }

    fn update_envelope(
        env: f64,
        window_min_req: f64,
        delayed_req: f64,
        attack_coeff: f64,
        release_coeff: f64,
    ) -> f64 {
        let target = min_f64(window_min_req, delayed_req);
        let next = if target < env {
            attack_coeff * target + (1.0 - attack_coeff) * env
        } else {
            release_coeff * env + (1.0 - release_coeff) * target
        };
        clamp_f64(min_f64(next, delayed_req), 0.0, 1.0)
    }

    fn clamp_sample_to_ceiling(&mut self, sample: f64) -> f64 {
        let clean = sanitize(sample);
        if abs_f64(clean) > self.ceiling_lin {
            self.telemetry.overshoot_clamped_count =
                self.telemetry.overshoot_clamped_count.saturating_add(1);
            if clean > 0.0 {
                self.ceiling_lin
            } else {
                -self.ceiling_lin
            }
        } else {
            clean
        }
    }

    pub fn process_frame(&mut self, input_left: f64, input_right: f64) -> (f64, f64) {
        let lookahead = self.config.lookahead_samples;
        let drive = if self.config.auto_makeup {
            self.input_gain_lin / max_f64(self.ceiling_lin, LIN_FLOOR)
        } else {
            self.input_gain_lin
        };
        let in_l = sanitize(input_left) * drive;
        let in_r = sanitize(input_right) * drive;

        let tp_l = self.left.detector.peak_abs(in_l);
        let tp_r = self.right.detector.peak_abs(in_r);

        let (req_l, req_r) = match self.config.link_mode {
            ChannelLinkMode::StereoLinked => {
                let tp = max_f64(tp_l, tp_r);
                let req = if tp > self.ceiling_lin {
                    clamp_f64(self.ceiling_lin / tp, 0.0, 1.0)
                } else {
                    1.0
                };
                (req, req)
            }
            ChannelLinkMode::DualMono => {
                let rl = if tp_l > self.ceiling_lin {
                    clamp_f64(self.ceiling_lin / tp_l, 0.0, 1.0)
                } else {
                    1.0
                };
                let rr = if tp_r > self.ceiling_lin {
                    clamp_f64(self.ceiling_lin / tp_r, 0.0, 1.0)
                } else {
                    1.0
                };
                (rl, rr)
            }
        };

        let pos_l = self.left.delay_pos;
        let pos_r = self.right.delay_pos;

        let delayed_l = self.left.audio_delay[pos_l];
        let delayed_r = self.right.audio_delay[pos_r];
        let delayed_req_l = self.left.req_gain_delay[pos_l];
        let delayed_req_r = self.right.req_gain_delay[pos_r];

        self.left.audio_delay[pos_l] = in_l;
        self.right.audio_delay[pos_r] = in_r;
        self.left.req_gain_delay[pos_l] = req_l;
        self.right.req_gain_delay[pos_r] = req_r;

        self.left.delay_pos = (pos_l + 1) % lookahead;
        self.right.delay_pos = (pos_r + 1) % lookahead;

        let win_min_l = self.left.window_min_gain(lookahead);
        let win_min_r = self.right.window_min_gain(lookahead);

        let (eff_l, eff_r) = match self.config.link_mode {
            ChannelLinkMode::StereoLinked => {
                let shared_win = min_f64(win_min_l, win_min_r);
                let shared_delayed = min_f64(delayed_req_l, delayed_req_r);
                let g = Self::update_envelope(
                    self.left.envelope_gain,
                    shared_win,
                    shared_delayed,
                    self.attack_coeff,
                    self.release_coeff,
                );
                self.left.envelope_gain = g;
                self.right.envelope_gain = g;
                (g, g)
            }
            ChannelLinkMode::DualMono => {
                let gl = Self::update_envelope(
                    self.left.envelope_gain,
                    win_min_l,
                    delayed_req_l,
                    self.attack_coeff,
                    self.release_coeff,
                );
                let gr = Self::update_envelope(
                    self.right.envelope_gain,
                    win_min_r,
                    delayed_req_r,
                    self.attack_coeff,
                    self.release_coeff,
                );
                self.left.envelope_gain = gl;
                self.right.envelope_gain = gr;
                (gl, gr)
            }
        };

        let out_l = self.clamp_sample_to_ceiling(delayed_l * eff_l);
        let out_r = self.clamp_sample_to_ceiling(delayed_r * eff_r);

        let in_peak = max_f64(abs_f64(in_l), abs_f64(in_r));
        let tp_peak = max_f64(tp_l, tp_r);
        let out_peak = max_f64(abs_f64(out_l), abs_f64(out_r));
        let min_gain = min_f64(eff_l, eff_r);
        let gr_db = linear_to_db(min_gain);

        self.telemetry.input_peak_lin = in_peak;
        self.telemetry.true_peak_lin = tp_peak;
        self.telemetry.output_peak_lin = out_peak;
        self.telemetry.gain_reduction_lin = min_gain;
        self.telemetry.gain_reduction_db = gr_db;
        if gr_db < self.telemetry.max_reduction_db {
            self.telemetry.max_reduction_db = gr_db;
        }
        self.telemetry.active_latency_samples = lookahead;

        (out_l, out_r)
    }

    pub fn process_stereo(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), LimiterError> {
        if left.len() != right.len() {
            return Err(LimiterError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < left.len() {
            let (ol, or) = self.process_frame(left[i], right[i]);
            left[i] = ol;
            right[i] = or;
            i += 1;
        }
        Ok(())
    }

    pub fn process_mono(&mut self, samples: &mut [f64]) -> Result<(), LimiterError> {
        let mut i = 0;
        while i < samples.len() {
            let (ol, _) = self.process_frame(samples[i], samples[i]);
            samples[i] = ol;
            i += 1;
        }
        Ok(())
    }
}

fn compute_release_coeff(sample_rate_hz: f64, release_ms: f64) -> f64 {
    let tau_samples = sample_rate_hz * (release_ms * 0.001);
    if tau_samples <= 1.0 {
        0.0
    } else {
        clamp_f64(exp_f64(-1.0 / tau_samples), 0.0, 0.999_999)
    }
}

fn compute_attack_coeff(lookahead_samples: usize) -> f64 {
    if lookahead_samples <= 1 {
        1.0
    } else {
        clamp_f64(1.0 - exp_f64(-4.0 / (lookahead_samples as f64)), 0.05, 1.0)
    }
}

#[cfg(test)]
mod tests;
