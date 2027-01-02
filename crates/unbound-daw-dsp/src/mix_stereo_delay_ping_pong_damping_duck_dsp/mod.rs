#![cfg_attr(not(test), no_std)]

use core::fmt;

const MAX_DELAY_SAMPLES: usize = 20480;
const MAX_FEEDBACK: f32 = 0.99;
const MIN_SAMPLE_RATE: f32 = 8000.0;
const MAX_SAMPLE_RATE: f32 = 384000.0;
const MIN_BPM: f32 = 20.0;
const MAX_BPM: f32 = 400.0;
const MIN_DAMPING_HZ: f32 = 20.0;
const TWO_PI: f32 = 6.283_185_5;
const DENORMAL_EPS: f32 = 1.0e-20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DelayError {
    InvalidSampleRate,
    InvalidTempo,
    InvalidDelayTime,
    InvalidFeedback,
    InvalidDampingCutoff,
    InvalidMix,
    InvalidDuckThreshold,
    InvalidDuckDepth,
    InvalidDuckTime,
    InvalidInput,
    InvalidWidth,
    InvalidInputPan,
    LengthMismatch,
}

impl fmt::Display for DelayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且在 8000 到 384000 赫兹范围内",
            Self::InvalidTempo => "速度 BPM 必须为有限正数且在 20 到 400 范围内",
            Self::InvalidDelayTime => "延迟时间必须为有限非负数且不超过缓冲上限",
            Self::InvalidFeedback => "反馈增益必须为有限值且在 0.0 到 0.99 范围内",
            Self::InvalidDampingCutoff => "阻尼截止频率必须为有限正数且低于奈奎斯特频率",
            Self::InvalidMix => "干湿比必须为有限值且在 0.0 到 1.0 范围内",
            Self::InvalidDuckThreshold => "闪避阈值必须为有限值且在 0.0 到 1.0 范围内",
            Self::InvalidDuckDepth => "闪避深度必须为有限值且在 0.0 到 1.0 范围内",
            Self::InvalidDuckTime => "闪避起音或释放时间必须为有限正数",
            Self::InvalidInput => "输入音频采样包含非有限数值",
            Self::InvalidWidth => "立体声宽度必须为有限值且在 0.0 到 1.0 范围内",
            Self::InvalidInputPan => "输入声像必须为有限值且在 -1.0 到 1.0 范围内",
            Self::LengthMismatch => "输入声道或侧链缓冲区长度不一致",
        };
        f.write_str(msg)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncDivision {
    Whole,
    Half,
    HalfDotted,
    Quarter,
    QuarterDotted,
    QuarterTriplet,
    Eighth,
    EighthDotted,
    EighthTriplet,
    Sixteenth,
    SixteenthDotted,
    SixteenthTriplet,
}

impl SyncDivision {
    pub fn beats(self) -> f32 {
        match self {
            Self::Whole => 4.0,
            Self::Half => 2.0,
            Self::HalfDotted => 3.0,
            Self::Quarter => 1.0,
            Self::QuarterDotted => 1.5,
            Self::QuarterTriplet => 2.0 / 3.0,
            Self::Eighth => 0.5,
            Self::EighthDotted => 0.75,
            Self::EighthTriplet => 1.0 / 3.0,
            Self::Sixteenth => 0.25,
            Self::SixteenthDotted => 0.375,
            Self::SixteenthTriplet => 1.0 / 6.0,
        }
    }

    pub fn delay_ms(self, bpm: f32) -> Result<f32, DelayError> {
        if !bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&bpm) {
            return Err(DelayError::InvalidTempo);
        }
        Ok(self.beats() * 60_000.0 / bpm)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DelaySyncMode {
    FreeMs {
        left_ms: f32,
        right_ms: f32,
    },
    TempoSync {
        bpm: f32,
        left: SyncDivision,
        right: SyncDivision,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PingPongDampingDuckConfig {
    pub sample_rate_hz: f32,
    pub sync_mode: DelaySyncMode,
    pub feedback: f32,
    pub damping_cutoff_hz: f32,
    pub mix: f32,
    pub stereo_width: f32,
    pub input_pan: f32,
    pub duck_enabled: bool,
    pub duck_threshold: f32,
    pub duck_depth: f32,
    pub duck_attack_ms: f32,
    pub duck_release_ms: f32,
}

impl Default for PingPongDampingDuckConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            sync_mode: DelaySyncMode::TempoSync {
                bpm: 120.0,
                left: SyncDivision::Eighth,
                right: SyncDivision::EighthDotted,
            },
            feedback: 0.45,
            damping_cutoff_hz: 4_500.0,
            mix: 0.35,
            stereo_width: 1.0,
            input_pan: -1.0,
            duck_enabled: true,
            duck_threshold: 0.12,
            duck_depth: 0.65,
            duck_attack_ms: 8.0,
            duck_release_ms: 140.0,
        }
    }
}

impl PingPongDampingDuckConfig {
    pub fn validate(&self) -> Result<(), DelayError> {
        if !self.sample_rate_hz.is_finite()
            || !(MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&self.sample_rate_hz)
        {
            return Err(DelayError::InvalidSampleRate);
        }
        let max_ms = (MAX_DELAY_SAMPLES - 2) as f32 * 1000.0 / self.sample_rate_hz;
        match self.sync_mode {
            DelaySyncMode::FreeMs { left_ms, right_ms } => {
                if !left_ms.is_finite()
                    || !right_ms.is_finite()
                    || left_ms < 0.0
                    || right_ms < 0.0
                    || left_ms > max_ms
                    || right_ms > max_ms
                {
                    return Err(DelayError::InvalidDelayTime);
                }
            }
            DelaySyncMode::TempoSync { bpm, left, right } => {
                let left_ms = left.delay_ms(bpm)?;
                let right_ms = right.delay_ms(bpm)?;
                if left_ms > max_ms || right_ms > max_ms {
                    return Err(DelayError::InvalidDelayTime);
                }
            }
        }
        if !self.feedback.is_finite() || !(0.0..=MAX_FEEDBACK).contains(&self.feedback) {
            return Err(DelayError::InvalidFeedback);
        }
        let nyquist = self.sample_rate_hz * 0.5;
        if !self.damping_cutoff_hz.is_finite()
            || self.damping_cutoff_hz < MIN_DAMPING_HZ
            || self.damping_cutoff_hz >= nyquist
        {
            return Err(DelayError::InvalidDampingCutoff);
        }
        if !self.mix.is_finite() || !(0.0..=1.0).contains(&self.mix) {
            return Err(DelayError::InvalidMix);
        }
        if !self.stereo_width.is_finite() || !(0.0..=1.0).contains(&self.stereo_width) {
            return Err(DelayError::InvalidWidth);
        }
        if !self.input_pan.is_finite() || !(-1.0..=1.0).contains(&self.input_pan) {
            return Err(DelayError::InvalidInputPan);
        }
        if !self.duck_threshold.is_finite() || !(0.0..=1.0).contains(&self.duck_threshold) {
            return Err(DelayError::InvalidDuckThreshold);
        }
        if !self.duck_depth.is_finite() || !(0.0..=1.0).contains(&self.duck_depth) {
            return Err(DelayError::InvalidDuckDepth);
        }
        if !self.duck_attack_ms.is_finite()
            || self.duck_attack_ms <= 0.0
            || !self.duck_release_ms.is_finite()
            || self.duck_release_ms <= 0.0
        {
            return Err(DelayError::InvalidDuckTime);
        }
        Ok(())
    }

    fn resolve_delay_samples(&self) -> Result<(f32, f32), DelayError> {
        let (left_ms, right_ms) = match self.sync_mode {
            DelaySyncMode::FreeMs { left_ms, right_ms } => (left_ms, right_ms),
            DelaySyncMode::TempoSync { bpm, left, right } => {
                (left.delay_ms(bpm)?, right.delay_ms(bpm)?)
            }
        };
        let max_samples = (MAX_DELAY_SAMPLES - 2) as f32;
        let left_samples = (left_ms * 0.001 * self.sample_rate_hz).clamp(0.0, max_samples);
        let right_samples = (right_ms * 0.001 * self.sample_rate_hz).clamp(0.0, max_samples);
        Ok((left_samples, right_samples))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PingPongDampingDuckFrame {
    pub left: f32,
    pub right: f32,
    pub wet_gain: f32,
    pub envelope: f32,
}

fn sanitize_sample(x: f32) -> f32 {
    if !x.is_finite() || x.abs() < DENORMAL_EPS {
        0.0
    } else {
        x
    }
}

fn exp_neg_approx(x: f32) -> f32 {
    if x <= 0.0 {
        return 1.0;
    }
    if x >= 24.0 {
        return 0.0;
    }
    let mut t = x;
    let mut squarings = 0u32;
    while t > 0.5 && squarings < 8 {
        t *= 0.5;
        squarings += 1;
    }
    let t2 = t * t;
    let t3 = t2 * t;
    let t4 = t2 * t2;
    let num = 1.0 - 0.5 * t + (1.0 / 9.0) * t2 - (1.0 / 72.0) * t3 + (1.0 / 1008.0) * t4;
    let den = 1.0 + 0.5 * t + (1.0 / 9.0) * t2 + (1.0 / 72.0) * t3 + (1.0 / 1008.0) * t4;
    let mut res = (num / den).clamp(0.0, 1.0);
    let mut i = 0u32;
    while i < squarings {
        res *= res;
        i += 1;
    }
    res.clamp(0.0, 1.0)
}

fn one_pole_alpha(cutoff_hz: f32, sample_rate_hz: f32) -> f32 {
    let omega = TWO_PI * cutoff_hz / sample_rate_hz;
    (1.0 - exp_neg_approx(omega)).clamp(0.0, 1.0)
}

fn time_ms_coeff(time_ms: f32, sample_rate_hz: f32) -> f32 {
    let samples = time_ms * 0.001 * sample_rate_hz;
    if samples <= 0.0 {
        return 0.0;
    }
    exp_neg_approx(1.0 / samples)
}

#[derive(Clone, Debug)]
struct DelayLine {
    buffer: [f32; MAX_DELAY_SAMPLES],
    write_idx: usize,
}

impl DelayLine {
    fn new() -> Self {
        Self {
            buffer: [0.0; MAX_DELAY_SAMPLES],
            write_idx: 0,
        }
    }

    fn clear(&mut self) {
        self.buffer.fill(0.0);
        self.write_idx = 0;
    }

    fn read_interpolated(&self, delay_samples: f32) -> f32 {
        let clamped = delay_samples.clamp(0.0, (MAX_DELAY_SAMPLES - 2) as f32);
        let base_delay = clamped as usize;
        let frac = clamped - base_delay as f32;
        let len = MAX_DELAY_SAMPLES;
        let idx0 = (self.write_idx + len - base_delay) % len;
        let idx1 = if idx0 == 0 { len - 1 } else { idx0 - 1 };
        let s0 = self.buffer[idx0];
        let s1 = self.buffer[idx1];
        s0 + (s1 - s0) * frac
    }

    fn write(&mut self, sample: f32) {
        self.buffer[self.write_idx] = sanitize_sample(sample);
        self.write_idx += 1;
        if self.write_idx >= MAX_DELAY_SAMPLES {
            self.write_idx = 0;
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct OnePoleLowpass {
    state: f32,
    alpha: f32,
}

impl OnePoleLowpass {
    fn new(cutoff_hz: f32, sample_rate_hz: f32) -> Self {
        Self {
            state: 0.0,
            alpha: one_pole_alpha(cutoff_hz, sample_rate_hz),
        }
    }

    fn set_cutoff(&mut self, cutoff_hz: f32, sample_rate_hz: f32) {
        self.alpha = one_pole_alpha(cutoff_hz, sample_rate_hz);
    }

    fn process(&mut self, input: f32) -> f32 {
        self.state = sanitize_sample(self.state + self.alpha * (input - self.state));
        self.state
    }

    fn reset(&mut self) {
        self.state = 0.0;
    }
}

#[derive(Clone, Copy, Debug)]
struct DuckingEnvelope {
    env: f32,
    gain: f32,
    attack_coeff: f32,
    release_coeff: f32,
}

impl DuckingEnvelope {
    fn new(attack_ms: f32, release_ms: f32, sample_rate_hz: f32) -> Self {
        Self {
            env: 0.0,
            gain: 1.0,
            attack_coeff: time_ms_coeff(attack_ms, sample_rate_hz),
            release_coeff: time_ms_coeff(release_ms, sample_rate_hz),
        }
    }

    fn set_times(&mut self, attack_ms: f32, release_ms: f32, sample_rate_hz: f32) {
        self.attack_coeff = time_ms_coeff(attack_ms, sample_rate_hz);
        self.release_coeff = time_ms_coeff(release_ms, sample_rate_hz);
    }

    fn process(
        &mut self,
        sidechain_left: f32,
        sidechain_right: f32,
        enabled: bool,
        threshold: f32,
        depth: f32,
    ) -> (f32, f32) {
        let detector = sidechain_left.abs().max(sidechain_right.abs());
        let env_coeff = if detector > self.env {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.env = sanitize_sample(env_coeff * self.env + (1.0 - env_coeff) * detector);

        let target_gain = if !enabled || depth <= 0.0 || self.env <= threshold {
            1.0
        } else {
            let excess = self.env - threshold;
            let headroom = (1.0 - threshold).max(1.0e-4);
            let ratio = (excess / headroom).clamp(0.0, 1.0);
            1.0 - depth * ratio
        };

        let gain_coeff = if target_gain < self.gain {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.gain = sanitize_sample(gain_coeff * self.gain + (1.0 - gain_coeff) * target_gain)
            .clamp(1.0 - depth, 1.0);
        (self.gain, self.env)
    }

    fn reset(&mut self) {
        self.env = 0.0;
        self.gain = 1.0;
    }
}

#[derive(Clone, Debug)]
pub struct PingPongDampingDuckDsp {
    config: PingPongDampingDuckConfig,
    delay_samples_l: f32,
    delay_samples_r: f32,
    line_l: DelayLine,
    line_r: DelayLine,
    damper_l: OnePoleLowpass,
    damper_r: OnePoleLowpass,
    duck: DuckingEnvelope,
}

impl PingPongDampingDuckDsp {
    pub fn new(config: PingPongDampingDuckConfig) -> Result<Self, DelayError> {
        config.validate()?;
        let (delay_samples_l, delay_samples_r) = config.resolve_delay_samples()?;
        Ok(Self {
            config,
            delay_samples_l,
            delay_samples_r,
            line_l: DelayLine::new(),
            line_r: DelayLine::new(),
            damper_l: OnePoleLowpass::new(config.damping_cutoff_hz, config.sample_rate_hz),
            damper_r: OnePoleLowpass::new(config.damping_cutoff_hz, config.sample_rate_hz),
            duck: DuckingEnvelope::new(
                config.duck_attack_ms,
                config.duck_release_ms,
                config.sample_rate_hz,
            ),
        })
    }

    pub fn config(&self) -> PingPongDampingDuckConfig {
        self.config
    }

    pub fn update_config(&mut self, config: PingPongDampingDuckConfig) -> Result<(), DelayError> {
        config.validate()?;
        let (delay_samples_l, delay_samples_r) = config.resolve_delay_samples()?;
        self.config = config;
        self.delay_samples_l = delay_samples_l;
        self.delay_samples_r = delay_samples_r;
        self.damper_l
            .set_cutoff(config.damping_cutoff_hz, config.sample_rate_hz);
        self.damper_r
            .set_cutoff(config.damping_cutoff_hz, config.sample_rate_hz);
        self.duck.set_times(
            config.duck_attack_ms,
            config.duck_release_ms,
            config.sample_rate_hz,
        );
        Ok(())
    }

    pub fn max_delay_ms(&self) -> f32 {
        (MAX_DELAY_SAMPLES - 2) as f32 * 1000.0 / self.config.sample_rate_hz
    }

    pub fn current_delay_samples(&self) -> (f32, f32) {
        (self.delay_samples_l, self.delay_samples_r)
    }

    pub fn reset(&mut self) {
        self.line_l.clear();
        self.line_r.clear();
        self.damper_l.reset();
        self.damper_r.reset();
        self.duck.reset();
    }

    pub fn process_sample(
        &mut self,
        input_left: f32,
        input_right: f32,
    ) -> Result<PingPongDampingDuckFrame, DelayError> {
        self.process_sample_sidechain(input_left, input_right, input_left, input_right)
    }

    pub fn process_sample_sidechain(
        &mut self,
        input_left: f32,
        input_right: f32,
        sidechain_left: f32,
        sidechain_right: f32,
    ) -> Result<PingPongDampingDuckFrame, DelayError> {
        if !input_left.is_finite()
            || !input_right.is_finite()
            || !sidechain_left.is_finite()
            || !sidechain_right.is_finite()
        {
            return Err(DelayError::InvalidInput);
        }

        let delayed_l = self.line_l.read_interpolated(self.delay_samples_l);
        let delayed_r = self.line_r.read_interpolated(self.delay_samples_r);
        let damp_l = self.damper_l.process(delayed_l);
        let damp_r = self.damper_r.process(delayed_r);

        let mono_in = 0.5 * (input_left + input_right);
        let pan_l = 0.5 * (1.0 - self.config.input_pan);
        let pan_r = 0.5 * (1.0 + self.config.input_pan);
        let inject_l = mono_in * pan_l;
        let inject_r = mono_in * pan_r;

        let fb = self.config.feedback;
        self.line_l.write(inject_l + damp_r * fb);
        self.line_r.write(inject_r + damp_l * fb);

        let mid = 0.5 * (delayed_l + delayed_r);
        let side = 0.5 * (delayed_l - delayed_r) * self.config.stereo_width;
        let wet_l = mid + side;
        let wet_r = mid - side;

        let (wet_gain, envelope) = self.duck.process(
            sidechain_left,
            sidechain_right,
            self.config.duck_enabled,
            self.config.duck_threshold,
            self.config.duck_depth,
        );

        let mix = self.config.mix;
        let dry = 1.0 - mix;
        let out_l = sanitize_sample(input_left * dry + wet_l * mix * wet_gain);
        let out_r = sanitize_sample(input_right * dry + wet_r * mix * wet_gain);

        Ok(PingPongDampingDuckFrame {
            left: out_l,
            right: out_r,
            wet_gain,
            envelope,
        })
    }

    pub fn process_block(&mut self, left: &mut [f32], right: &mut [f32]) -> Result<(), DelayError> {
        if left.len() != right.len() {
            return Err(DelayError::LengthMismatch);
        }
        let mut i = 0;
        while i < left.len() {
            let frame = self.process_sample(left[i], right[i])?;
            left[i] = frame.left;
            right[i] = frame.right;
            i += 1;
        }
        Ok(())
    }

    pub fn process_block_sidechain(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        sidechain_left: &[f32],
        sidechain_right: &[f32],
    ) -> Result<(), DelayError> {
        if left.len() != right.len()
            || left.len() != sidechain_left.len()
            || left.len() != sidechain_right.len()
        {
            return Err(DelayError::LengthMismatch);
        }
        let mut i = 0;
        while i < left.len() {
            let frame = self.process_sample_sidechain(
                left[i],
                right[i],
                sidechain_left[i],
                sidechain_right[i],
            )?;
            left[i] = frame.left;
            right[i] = frame.right;
            i += 1;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
