#![cfg_attr(not(test), no_std)]

use core::f32::consts::PI;
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 192_000.0;
const MIN_BPM: f32 = 20.0;
const MAX_BPM: f32 = 400.0;
const MIN_DELAY_MS: f32 = 1.0;
const MAX_DELAY_MS: f32 = 4_000.0;
const MAX_SAFE_FEEDBACK: f32 = 0.96;
const MIN_DAMPING_CUTOFF_HZ: f32 = 120.0;
const MAX_DAMPING_CUTOFF_HZ: f32 = 20_000.0;
const MIN_SOFT_CLIP_THRESHOLD: f32 = 0.25;
const MAX_SOFT_CLIP_THRESHOLD: f32 = 4.0;
const MAX_TAPS: usize = 4;
const DEFAULT_DELAY_SLEW_MS: f32 = 18.0;
const DENORMAL_FLOOR: f32 = 1.0e-20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PingPongDelayError {
    InvalidSampleRate,
    InvalidBpm,
    InvalidDelayTime,
    InvalidFeedback,
    InvalidDampingCutoff,
    InvalidMix,
    InvalidTapRatio,
    InvalidTapGain,
    InvalidTapCount,
    InvalidCrossFeed,
    InvalidStereoWidth,
    InvalidSoftClipThreshold,
    BufferTooSmall,
    InvalidFrameCount,
}

impl fmt::Display for PingPongDelayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且位于 8000 Hz 至 192000 Hz 之间",
            Self::InvalidBpm => "拍速 BPM 必须为有限正数且位于 20 至 400 之间",
            Self::InvalidDelayTime => "延迟时间必须为有限数值且位于 1 ms 至 4000 ms 之间",
            Self::InvalidFeedback => "反馈系数必须为有限数值",
            Self::InvalidDampingCutoff => {
                "阻尼低通截止频率必须为有限正数且位于 120 Hz 至 20000 Hz 之间"
            }
            Self::InvalidMix => "干湿比必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidTapRatio => "多抽头比例必须为有限数值且大于 0.0 且不超过 1.0",
            Self::InvalidTapGain => "多抽头增益必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidTapCount => "多抽头数量必须位于 1 至 4 之间",
            Self::InvalidCrossFeed => "交叉反馈比例必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidStereoWidth => "立体声宽度必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidSoftClipThreshold => "安全钳位阈值必须为有限正数且位于 0.25 至 4.0 之间",
            Self::BufferTooSmall => "延迟缓冲区容量不足，无法容纳当前延迟采样点数",
            Self::InvalidFrameCount => "输入缓冲长度必须大于零且与输出缓冲长度一致",
        };
        f.write_str(msg)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteDivision {
    Whole,
    Half,
    Quarter,
    DottedEighth,
    Eighth,
    TripletEighth,
    Sixteenth,
    TripletSixteenth,
}

impl NoteDivision {
    pub fn beat_factor(self) -> f32 {
        match self {
            Self::Whole => 4.0,
            Self::Half => 2.0,
            Self::Quarter => 1.0,
            Self::DottedEighth => 0.75,
            Self::Eighth => 0.5,
            Self::TripletEighth => 1.0 / 3.0,
            Self::Sixteenth => 0.25,
            Self::TripletSixteenth => 1.0 / 6.0,
        }
    }

    pub fn delay_ms(self, bpm: f32) -> Result<f32, PingPongDelayError> {
        if !bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&bpm) {
            return Err(PingPongDelayError::InvalidBpm);
        }
        let quarter_ms = 60_000.0 / bpm;
        let ms = quarter_ms * self.beat_factor();
        Ok(ms.clamp(MIN_DELAY_MS, MAX_DELAY_MS))
    }

    pub fn step_longer(self) -> Self {
        match self {
            Self::TripletSixteenth => Self::Sixteenth,
            Self::Sixteenth => Self::TripletEighth,
            Self::TripletEighth => Self::Eighth,
            Self::Eighth => Self::DottedEighth,
            Self::DottedEighth => Self::Quarter,
            Self::Quarter => Self::Half,
            Self::Half | Self::Whole => Self::Whole,
        }
    }

    pub fn step_shorter(self) -> Self {
        match self {
            Self::Whole => Self::Half,
            Self::Half => Self::Quarter,
            Self::Quarter => Self::DottedEighth,
            Self::DottedEighth => Self::Eighth,
            Self::Eighth => Self::TripletEighth,
            Self::TripletEighth => Self::Sixteenth,
            Self::Sixteenth | Self::TripletSixteenth => Self::TripletSixteenth,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DelaySyncMode {
    FreeMs {
        left_ms: f32,
        right_ms: f32,
    },
    TempoSync {
        bpm: f32,
        left: NoteDivision,
        right: NoteDivision,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PingPongChannelMode {
    LeftFirst,
    RightFirst,
    DualStereo,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TapSpec {
    pub ratio: f32,
    pub gain: f32,
    pub pan: f32,
}

impl TapSpec {
    pub fn primary() -> Self {
        Self {
            ratio: 1.0,
            gain: 1.0,
            pan: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PingPongDelayConfig {
    pub sample_rate_hz: f32,
    pub sync_mode: DelaySyncMode,
    pub channel_mode: PingPongChannelMode,
    pub feedback: f32,
    pub cross_feed: f32,
    pub damping_cutoff_hz: f32,
    pub wet_mix: f32,
    pub dry_mix: f32,
    pub stereo_width: f32,
    pub soft_clip_threshold: f32,
    pub taps: [TapSpec; MAX_TAPS],
    pub tap_count: usize,
}

impl PingPongDelayConfig {
    pub fn default_with_sample_rate(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            sync_mode: DelaySyncMode::TempoSync {
                bpm: 120.0,
                left: NoteDivision::Eighth,
                right: NoteDivision::DottedEighth,
            },
            channel_mode: PingPongChannelMode::LeftFirst,
            feedback: 0.45,
            cross_feed: 1.0,
            damping_cutoff_hz: 4_500.0,
            wet_mix: 0.35,
            dry_mix: 1.0,
            stereo_width: 1.0,
            soft_clip_threshold: 1.2,
            taps: [
                TapSpec::primary(),
                TapSpec {
                    ratio: 0.5,
                    gain: 0.0,
                    pan: -0.5,
                },
                TapSpec {
                    ratio: 0.75,
                    gain: 0.0,
                    pan: 0.5,
                },
                TapSpec {
                    ratio: 0.25,
                    gain: 0.0,
                    pan: 0.0,
                },
            ],
            tap_count: 1,
        }
    }

    pub fn validate(&self) -> Result<(), PingPongDelayError> {
        if !self.sample_rate_hz.is_finite()
            || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz)
        {
            return Err(PingPongDelayError::InvalidSampleRate);
        }
        match self.sync_mode {
            DelaySyncMode::FreeMs { left_ms, right_ms } => {
                if !left_ms.is_finite()
                    || !right_ms.is_finite()
                    || !(MIN_DELAY_MS..=MAX_DELAY_MS).contains(&left_ms)
                    || !(MIN_DELAY_MS..=MAX_DELAY_MS).contains(&right_ms)
                {
                    return Err(PingPongDelayError::InvalidDelayTime);
                }
            }
            DelaySyncMode::TempoSync { bpm, left, right } => {
                let _ = left.delay_ms(bpm)?;
                let _ = right.delay_ms(bpm)?;
            }
        }
        if !self.feedback.is_finite() {
            return Err(PingPongDelayError::InvalidFeedback);
        }
        if !self.cross_feed.is_finite() || !(0.0..=1.0).contains(&self.cross_feed) {
            return Err(PingPongDelayError::InvalidCrossFeed);
        }
        if !self.damping_cutoff_hz.is_finite()
            || !(MIN_DAMPING_CUTOFF_HZ..=MAX_DAMPING_CUTOFF_HZ).contains(&self.damping_cutoff_hz)
        {
            return Err(PingPongDelayError::InvalidDampingCutoff);
        }
        if !self.wet_mix.is_finite() || !(0.0..=1.0).contains(&self.wet_mix) {
            return Err(PingPongDelayError::InvalidMix);
        }
        if !self.dry_mix.is_finite() || !(0.0..=1.0).contains(&self.dry_mix) {
            return Err(PingPongDelayError::InvalidMix);
        }
        if !self.stereo_width.is_finite() || !(0.0..=1.0).contains(&self.stereo_width) {
            return Err(PingPongDelayError::InvalidStereoWidth);
        }
        if !self.soft_clip_threshold.is_finite()
            || !(MIN_SOFT_CLIP_THRESHOLD..=MAX_SOFT_CLIP_THRESHOLD)
                .contains(&self.soft_clip_threshold)
        {
            return Err(PingPongDelayError::InvalidSoftClipThreshold);
        }
        if self.tap_count == 0 || self.tap_count > MAX_TAPS {
            return Err(PingPongDelayError::InvalidTapCount);
        }
        let mut idx = 0usize;
        while idx < self.tap_count {
            let tap = self.taps[idx];
            if !tap.ratio.is_finite() || tap.ratio <= 0.0 || tap.ratio > 1.0 {
                return Err(PingPongDelayError::InvalidTapRatio);
            }
            if !tap.gain.is_finite() || !(0.0..=1.0).contains(&tap.gain) {
                return Err(PingPongDelayError::InvalidTapGain);
            }
            if !tap.pan.is_finite() || !(-1.0..=1.0).contains(&tap.pan) {
                return Err(PingPongDelayError::InvalidStereoWidth);
            }
            idx += 1;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DelayTelemetry {
    pub peak_in: f32,
    pub peak_out: f32,
    pub peak_feedback: f32,
    pub clamp_events: u64,
    pub feedback_clamped_flag: bool,
    pub current_left_delay_samples: f32,
    pub current_right_delay_samples: f32,
    pub damping_alpha: f32,
}

#[derive(Debug, Clone, Copy)]
struct OnePoleLowPass {
    state: f32,
    alpha: f32,
}

impl OnePoleLowPass {
    fn new(sample_rate_hz: f32, cutoff_hz: f32) -> Self {
        Self {
            state: 0.0,
            alpha: compute_one_pole_alpha(sample_rate_hz, cutoff_hz),
        }
    }

    fn set_cutoff(&mut self, sample_rate_hz: f32, cutoff_hz: f32) {
        self.alpha = compute_one_pole_alpha(sample_rate_hz, cutoff_hz);
    }

    fn process(&mut self, input: f32) -> f32 {
        let safe_in = if input.is_finite() { input } else { 0.0 };
        let mut next = self.state + self.alpha * (safe_in - self.state);
        if next.abs() < DENORMAL_FLOOR {
            next = 0.0;
        }
        self.state = next;
        next
    }

    fn reset(&mut self) {
        self.state = 0.0;
    }
}

pub fn clamp_feedback_safe(feedback: f32) -> Result<(f32, bool), PingPongDelayError> {
    if !feedback.is_finite() {
        return Err(PingPongDelayError::InvalidFeedback);
    }
    let clamped = feedback.clamp(-MAX_SAFE_FEEDBACK, MAX_SAFE_FEEDBACK);
    let was_clamped = (clamped - feedback).abs() > f32::EPSILON;
    Ok((clamped, was_clamped))
}

pub fn soft_clamp_sample(x: f32, threshold: f32) -> (f32, bool) {
    if !x.is_finite() {
        return (0.0, true);
    }
    let safe_threshold = if threshold.is_finite() && threshold > 0.0 {
        threshold
    } else {
        1.0
    };
    let knee = safe_threshold * 0.75;
    let abs_x = x.abs();
    if abs_x <= knee {
        return (x, false);
    }
    let headroom = safe_threshold - knee;
    let excess = abs_x - knee;
    let compressed = knee + headroom * (excess / (excess + headroom));
    let out = if x < 0.0 { -compressed } else { compressed };
    (out, true)
}

pub fn compute_tempo_delay_samples(
    bpm: f32,
    division: NoteDivision,
    sample_rate_hz: f32,
) -> Result<f32, PingPongDelayError> {
    if !sample_rate_hz.is_finite()
        || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
    {
        return Err(PingPongDelayError::InvalidSampleRate);
    }
    let ms = division.delay_ms(bpm)?;
    Ok(ms * sample_rate_hz * 0.001)
}

fn exp_neg_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return 1.0;
    }
    if x >= 20.0 {
        return 0.0;
    }
    let mut reduced = x;
    let mut halvings = 0u32;
    while reduced > 0.5 && halvings < 12 {
        reduced *= 0.5;
        halvings += 1;
    }
    let t = -reduced;
    let t2 = t * t;
    let t3 = t2 * t;
    let t4 = t2 * t2;
    let t5 = t4 * t;
    let t6 = t3 * t3;
    let mut acc = 1.0 + t + t2 * 0.5 + t3 / 6.0 + t4 / 24.0 + t5 / 120.0 + t6 / 720.0;
    if acc < 0.0 {
        acc = 0.0;
    }
    let mut step = 0u32;
    while step < halvings {
        acc *= acc;
        step += 1;
    }
    acc.clamp(0.0, 1.0)
}

fn compute_one_pole_alpha(sample_rate_hz: f32, cutoff_hz: f32) -> f32 {
    let clamped_sr = sample_rate_hz.clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
    let nyquist_cap = clamped_sr * 0.45;
    let clamped_fc = cutoff_hz.clamp(
        MIN_DAMPING_CUTOFF_HZ,
        nyquist_cap.max(MIN_DAMPING_CUTOFF_HZ),
    );
    let omega = 2.0 * PI * clamped_fc / clamped_sr;
    (1.0 - exp_neg_f32(omega)).clamp(0.0001, 1.0)
}

fn compute_slew_alpha(sample_rate_hz: f32, tau_ms: f32) -> f32 {
    let tau_samples = (sample_rate_hz * tau_ms * 0.001).max(1.0);
    (1.0 - exp_neg_f32(1.0 / tau_samples)).clamp(0.0001, 1.0)
}

fn resolve_target_delays(
    config: &PingPongDelayConfig,
    capacity: usize,
) -> Result<(f32, f32), PingPongDelayError> {
    if capacity < 4 {
        return Err(PingPongDelayError::BufferTooSmall);
    }
    let (ms_l, ms_r) = match config.sync_mode {
        DelaySyncMode::FreeMs { left_ms, right_ms } => (left_ms, right_ms),
        DelaySyncMode::TempoSync { bpm, left, right } => {
            (left.delay_ms(bpm)?, right.delay_ms(bpm)?)
        }
    };
    let samples_l = (ms_l * config.sample_rate_hz * 0.001).max(1.0);
    let samples_r = (ms_r * config.sample_rate_hz * 0.001).max(1.0);
    let max_delay = (capacity - 2) as f32;
    if samples_l > max_delay || samples_r > max_delay {
        return Err(PingPongDelayError::BufferTooSmall);
    }
    Ok((samples_l, samples_r))
}

fn read_linear_at<const N: usize>(buf: &[f32; N], write_pos: usize, delay_samples: f32) -> f32 {
    let clamped = delay_samples.clamp(1.0, (N - 2) as f32);
    let base_idx = clamped as usize;
    let frac = clamped - base_idx as f32;
    let pos_a = (write_pos + N - base_idx) % N;
    let pos_b = (write_pos + N - base_idx - 1) % N;
    let s_a = buf[pos_a];
    let s_b = buf[pos_b];
    s_a + frac * (s_b - s_a)
}

pub struct MultitapPingPongDelay<const N: usize> {
    buf_l: [f32; N],
    buf_r: [f32; N],
    write_pos: usize,
    damp_l: OnePoleLowPass,
    damp_r: OnePoleLowPass,
    config: PingPongDelayConfig,
    target_delay_l: f32,
    target_delay_r: f32,
    current_delay_l: f32,
    current_delay_r: f32,
    delay_slew_alpha: f32,
    effective_feedback: f32,
    feedback_clamped: bool,
    telemetry: DelayTelemetry,
}

impl<const N: usize> MultitapPingPongDelay<N> {
    pub fn new(config: PingPongDelayConfig) -> Result<Self, PingPongDelayError> {
        config.validate()?;
        let (target_delay_l, target_delay_r) = resolve_target_delays(&config, N)?;
        let (effective_feedback, feedback_clamped) = clamp_feedback_safe(config.feedback)?;
        let damp_l = OnePoleLowPass::new(config.sample_rate_hz, config.damping_cutoff_hz);
        let damp_r = OnePoleLowPass::new(config.sample_rate_hz, config.damping_cutoff_hz);
        let delay_slew_alpha = compute_slew_alpha(config.sample_rate_hz, DEFAULT_DELAY_SLEW_MS);
        let telemetry = DelayTelemetry {
            feedback_clamped_flag: feedback_clamped,
            current_left_delay_samples: target_delay_l,
            current_right_delay_samples: target_delay_r,
            damping_alpha: damp_l.alpha,
            ..DelayTelemetry::default()
        };
        Ok(Self {
            buf_l: [0.0; N],
            buf_r: [0.0; N],
            write_pos: 0,
            damp_l,
            damp_r,
            config,
            target_delay_l,
            target_delay_r,
            current_delay_l: target_delay_l,
            current_delay_r: target_delay_r,
            delay_slew_alpha,
            effective_feedback,
            feedback_clamped,
            telemetry,
        })
    }

    pub fn reset(&mut self) {
        self.buf_l = [0.0; N];
        self.buf_r = [0.0; N];
        self.write_pos = 0;
        self.damp_l.reset();
        self.damp_r.reset();
        self.current_delay_l = self.target_delay_l;
        self.current_delay_r = self.target_delay_r;
        self.telemetry = DelayTelemetry {
            feedback_clamped_flag: self.feedback_clamped,
            current_left_delay_samples: self.current_delay_l,
            current_right_delay_samples: self.current_delay_r,
            damping_alpha: self.damp_l.alpha,
            ..DelayTelemetry::default()
        };
    }

    pub fn config(&self) -> &PingPongDelayConfig {
        &self.config
    }

    pub fn telemetry(&self) -> DelayTelemetry {
        self.telemetry
    }

    pub fn effective_feedback(&self) -> f32 {
        self.effective_feedback
    }

    pub fn target_delays_samples(&self) -> (f32, f32) {
        (self.target_delay_l, self.target_delay_r)
    }

    pub fn set_config(&mut self, config: PingPongDelayConfig) -> Result<(), PingPongDelayError> {
        config.validate()?;
        let (target_l, target_r) = resolve_target_delays(&config, N)?;
        let (eff_fb, clamped) = clamp_feedback_safe(config.feedback)?;
        self.config = config;
        self.target_delay_l = target_l;
        self.target_delay_r = target_r;
        self.effective_feedback = eff_fb;
        self.feedback_clamped = clamped;
        self.damp_l
            .set_cutoff(config.sample_rate_hz, config.damping_cutoff_hz);
        self.damp_r
            .set_cutoff(config.sample_rate_hz, config.damping_cutoff_hz);
        self.delay_slew_alpha = compute_slew_alpha(config.sample_rate_hz, DEFAULT_DELAY_SLEW_MS);
        self.telemetry.feedback_clamped_flag = clamped;
        self.telemetry.damping_alpha = self.damp_l.alpha;
        Ok(())
    }

    pub fn set_feedback(&mut self, feedback: f32) -> Result<f32, PingPongDelayError> {
        let (eff_fb, clamped) = clamp_feedback_safe(feedback)?;
        self.config.feedback = feedback;
        self.effective_feedback = eff_fb;
        self.feedback_clamped = clamped;
        self.telemetry.feedback_clamped_flag = clamped;
        Ok(eff_fb)
    }

    pub fn set_damping_cutoff_hz(&mut self, cutoff_hz: f32) -> Result<(), PingPongDelayError> {
        if !cutoff_hz.is_finite()
            || !(MIN_DAMPING_CUTOFF_HZ..=MAX_DAMPING_CUTOFF_HZ).contains(&cutoff_hz)
        {
            return Err(PingPongDelayError::InvalidDampingCutoff);
        }
        self.config.damping_cutoff_hz = cutoff_hz;
        self.damp_l
            .set_cutoff(self.config.sample_rate_hz, cutoff_hz);
        self.damp_r
            .set_cutoff(self.config.sample_rate_hz, cutoff_hz);
        self.telemetry.damping_alpha = self.damp_l.alpha;
        Ok(())
    }

    pub fn set_bpm_and_divisions(
        &mut self,
        bpm: f32,
        left: NoteDivision,
        right: NoteDivision,
    ) -> Result<(f32, f32), PingPongDelayError> {
        let mut next = self.config;
        next.sync_mode = DelaySyncMode::TempoSync { bpm, left, right };
        let (target_l, target_r) = resolve_target_delays(&next, N)?;
        self.config.sync_mode = next.sync_mode;
        self.target_delay_l = target_l;
        self.target_delay_r = target_r;
        Ok((target_l, target_r))
    }

    pub fn step_division_longer(
        &mut self,
    ) -> Result<(NoteDivision, NoteDivision), PingPongDelayError> {
        match self.config.sync_mode {
            DelaySyncMode::TempoSync { bpm, left, right } => {
                let next_l = left.step_longer();
                let next_r = right.step_longer();
                let _ = self.set_bpm_and_divisions(bpm, next_l, next_r)?;
                Ok((next_l, next_r))
            }
            DelaySyncMode::FreeMs { left_ms, right_ms } => {
                let next_l = (left_ms * 1.5).clamp(MIN_DELAY_MS, MAX_DELAY_MS);
                let next_r = (right_ms * 1.5).clamp(MIN_DELAY_MS, MAX_DELAY_MS);
                let mut next = self.config;
                next.sync_mode = DelaySyncMode::FreeMs {
                    left_ms: next_l,
                    right_ms: next_r,
                };
                let (tl, tr) = resolve_target_delays(&next, N)?;
                self.config.sync_mode = next.sync_mode;
                self.target_delay_l = tl;
                self.target_delay_r = tr;
                Ok((NoteDivision::Quarter, NoteDivision::Quarter))
            }
        }
    }

    pub fn step_division_shorter(
        &mut self,
    ) -> Result<(NoteDivision, NoteDivision), PingPongDelayError> {
        match self.config.sync_mode {
            DelaySyncMode::TempoSync { bpm, left, right } => {
                let next_l = left.step_shorter();
                let next_r = right.step_shorter();
                let _ = self.set_bpm_and_divisions(bpm, next_l, next_r)?;
                Ok((next_l, next_r))
            }
            DelaySyncMode::FreeMs { left_ms, right_ms } => {
                let next_l = (left_ms * 0.5).clamp(MIN_DELAY_MS, MAX_DELAY_MS);
                let next_r = (right_ms * 0.5).clamp(MIN_DELAY_MS, MAX_DELAY_MS);
                let mut next = self.config;
                next.sync_mode = DelaySyncMode::FreeMs {
                    left_ms: next_l,
                    right_ms: next_r,
                };
                let (tl, tr) = resolve_target_delays(&next, N)?;
                self.config.sync_mode = next.sync_mode;
                self.target_delay_l = tl;
                self.target_delay_r = tr;
                Ok((NoteDivision::Eighth, NoteDivision::Eighth))
            }
        }
    }

    pub fn snap_delay_to_target(&mut self) {
        self.current_delay_l = self.target_delay_l;
        self.current_delay_r = self.target_delay_r;
        self.telemetry.current_left_delay_samples = self.current_delay_l;
        self.telemetry.current_right_delay_samples = self.current_delay_r;
    }

    pub fn process_frame(&mut self, in_l: f32, in_r: f32) -> (f32, f32) {
        let safe_l = if in_l.is_finite() { in_l } else { 0.0 };
        let safe_r = if in_r.is_finite() { in_r } else { 0.0 };
        let in_peak = safe_l.abs().max(safe_r.abs());
        if in_peak > self.telemetry.peak_in {
            self.telemetry.peak_in = in_peak;
        }

        self.current_delay_l +=
            self.delay_slew_alpha * (self.target_delay_l - self.current_delay_l);
        self.current_delay_r +=
            self.delay_slew_alpha * (self.target_delay_r - self.current_delay_r);

        let fb_tap_l = read_linear_at(&self.buf_l, self.write_pos, self.current_delay_l);
        let fb_tap_r = read_linear_at(&self.buf_r, self.write_pos, self.current_delay_r);

        let damped_l = self.damp_l.process(fb_tap_l);
        let damped_r = self.damp_r.process(fb_tap_r);

        let cross = self.config.cross_feed;
        let straight = 1.0 - cross;
        let fb_gain = self.effective_feedback;

        let (inj_l, inj_r) = match self.config.channel_mode {
            PingPongChannelMode::LeftFirst => ((safe_l + safe_r) * 0.5, 0.0),
            PingPongChannelMode::RightFirst => (0.0, (safe_l + safe_r) * 0.5),
            PingPongChannelMode::DualStereo => (safe_l, safe_r),
        };

        let raw_write_l = inj_l + fb_gain * (straight * damped_l + cross * damped_r);
        let raw_write_r = inj_r + fb_gain * (straight * damped_r + cross * damped_l);

        let (clamped_l, did_clamp_l) =
            soft_clamp_sample(raw_write_l, self.config.soft_clip_threshold);
        let (clamped_r, did_clamp_r) =
            soft_clamp_sample(raw_write_r, self.config.soft_clip_threshold);

        if did_clamp_l {
            self.telemetry.clamp_events = self.telemetry.clamp_events.saturating_add(1);
        }
        if did_clamp_r {
            self.telemetry.clamp_events = self.telemetry.clamp_events.saturating_add(1);
        }
        let fb_peak = clamped_l.abs().max(clamped_r.abs());
        if fb_peak > self.telemetry.peak_feedback {
            self.telemetry.peak_feedback = fb_peak;
        }

        self.buf_l[self.write_pos] = clamped_l;
        self.buf_r[self.write_pos] = clamped_r;
        self.write_pos = (self.write_pos + 1) % N;

        let mut wet_l = 0.0f32;
        let mut wet_r = 0.0f32;
        let mut tap_idx = 0usize;
        while tap_idx < self.config.tap_count {
            let tap = self.config.taps[tap_idx];
            if tap.gain > 0.0 {
                let d_l = (self.current_delay_l * tap.ratio).max(1.0);
                let d_r = (self.current_delay_r * tap.ratio).max(1.0);
                let s_l = read_linear_at(&self.buf_l, self.write_pos, d_l);
                let s_r = read_linear_at(&self.buf_r, self.write_pos, d_r);
                let pan = tap.pan.clamp(-1.0, 1.0);
                let pan_r = (pan + 1.0) * 0.5;
                let pan_l = 1.0 - pan_r;
                let mid = (s_l + s_r) * 0.5;
                wet_l += tap.gain * (s_l * pan_l + mid * pan_r * 0.5);
                wet_r += tap.gain * (s_r * pan_r + mid * pan_l * 0.5);
            }
            tap_idx += 1;
        }

        let mid_w = (wet_l + wet_r) * 0.5;
        let side_w = (wet_l - wet_r) * 0.5 * self.config.stereo_width;
        let wide_l = mid_w + side_w;
        let wide_r = mid_w - side_w;

        let out_l = self.config.dry_mix * safe_l + self.config.wet_mix * wide_l;
        let out_r = self.config.dry_mix * safe_r + self.config.wet_mix * wide_r;

        let out_peak = out_l.abs().max(out_r.abs());
        if out_peak > self.telemetry.peak_out {
            self.telemetry.peak_out = out_peak;
        }
        self.telemetry.current_left_delay_samples = self.current_delay_l;
        self.telemetry.current_right_delay_samples = self.current_delay_r;
        (out_l, out_r)
    }

    pub fn process_block(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<(), PingPongDelayError> {
        let len = in_l.len();
        if len == 0 || in_r.len() != len || out_l.len() != len || out_r.len() != len {
            return Err(PingPongDelayError::InvalidFrameCount);
        }
        let mut idx = 0usize;
        while idx < len {
            let (ol, or) = self.process_frame(in_l[idx], in_r[idx]);
            out_l[idx] = ol;
            out_r[idx] = or;
            idx += 1;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
