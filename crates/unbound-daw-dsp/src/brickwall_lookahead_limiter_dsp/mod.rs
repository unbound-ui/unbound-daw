use core::error::Error;
use core::fmt;

const MAX_LOOKAHEAD_SAMPLES: usize = 512;
const RING_MASK: usize = MAX_LOOKAHEAD_SAMPLES - 1;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const DEFAULT_SAMPLE_RATE_HZ: f32 = 48_000.0;
const MIN_CEILING_DB: f32 = -24.0;
const MAX_CEILING_DB: f32 = 0.0;
const DEFAULT_CEILING_DB: f32 = -0.3;
const MIN_INPUT_GAIN_DB: f32 = -24.0;
const MAX_INPUT_GAIN_DB: f32 = 24.0;
const MIN_LOOKAHEAD_MS: f32 = 0.2;
const MAX_LOOKAHEAD_MS: f32 = 10.0;
const DEFAULT_LOOKAHEAD_MS: f32 = 3.0;
const MIN_RELEASE_MS: f32 = 5.0;
const MAX_RELEASE_MS: f32 = 2_000.0;
const DEFAULT_RELEASE_MS: f32 = 100.0;
const MIN_HOLD_MS: f32 = 0.0;
const MAX_HOLD_MS: f32 = 200.0;
const DEFAULT_HOLD_MS: f32 = 10.0;
const MIN_KNEE_DB: f32 = 0.0;
const MAX_KNEE_DB: f32 = 6.0;
const EPSILON: f32 = 1.0e-12;
const DENORMAL_THRESHOLD: f32 = 1.0e-20;
const SILENCE_DB: f32 = -120.0;
const LN_10_F64: f64 = 2.302_585_092_994_046;
const LN_2_F64: f64 = 0.693_147_180_559_945_3;
const INV_LN_2_F64: f64 = 1.442_695_040_888_963_4;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LimiterMode {
    Transparent,
    Punch,
    HardBrickwall,
    SoftClipHybrid,
}

impl LimiterMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Transparent => "透明母带",
            Self::Punch => "瞬态冲击",
            Self::HardBrickwall => "硬砖墙",
            Self::SoftClipHybrid => "软削波混合",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StereoLinkMode {
    Linked,
    DualMono,
    MidSideBlend,
}

impl StereoLinkMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Linked => "立体声联动",
            Self::DualMono => "双单声道独立",
            Self::MidSideBlend => "中侧混合联动",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReleaseCurve {
    Exponential,
    Linear,
    AutoAdaptive,
}

impl ReleaseCurve {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Exponential => "指数释放",
            Self::Linear => "线性释放",
            Self::AutoAdaptive => "自适应双时间常数",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LimiterError {
    InvalidSampleRate,
    InvalidCeilingDb,
    InvalidInputGainDb,
    InvalidLookaheadMs,
    InvalidReleaseMs,
    InvalidHoldMs,
    InvalidKneeDb,
    InvalidStereoLink,
    InvalidBufferLength,
}

impl fmt::Display for LimiterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidSampleRate => "采样率无效，必须位于 8000 Hz 至 384000 Hz 之间且为有限数值",
            Self::InvalidCeilingDb => {
                "输出上限电平无效，必须位于 -24.0 dB 至 0.0 dB 之间且为有限数值"
            }
            Self::InvalidInputGainDb => {
                "输入增益无效，必须位于 -24.0 dB 至 24.0 dB 之间且为有限数值"
            }
            Self::InvalidLookaheadMs => {
                "前馈预测时间无效，必须位于 0.2 ms 至 10.0 ms 之间且为有限数值"
            }
            Self::InvalidReleaseMs => "释放时间无效，必须位于 5.0 ms 至 2000.0 ms 之间且为有限数值",
            Self::InvalidHoldMs => "保持时间无效，必须位于 0.0 ms 至 200.0 ms 之间且为有限数值",
            Self::InvalidKneeDb => "软拐点宽度无效，必须位于 0.0 dB 至 6.0 dB 之间且为有限数值",
            Self::InvalidStereoLink => "立体声联动权重无效，必须位于 0.0 至 1.0 之间且为有限数值",
            Self::InvalidBufferLength => {
                "音频缓冲区长度无效，左右声道长度必须一致且交错缓冲区必须为偶数长度"
            }
        };
        f.write_str(message)
    }
}

impl Error for LimiterError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BrickwallLimiterParams {
    pub sample_rate_hz: f32,
    pub ceiling_db: f32,
    pub input_gain_db: f32,
    pub lookahead_ms: f32,
    pub release_ms: f32,
    pub hold_ms: f32,
    pub knee_db: f32,
    pub stereo_link: f32,
    pub mode: LimiterMode,
    pub link_mode: StereoLinkMode,
    pub release_curve: ReleaseCurve,
    pub auto_makeup: bool,
    pub bypass: bool,
}

impl Default for BrickwallLimiterParams {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            ceiling_db: DEFAULT_CEILING_DB,
            input_gain_db: 0.0,
            lookahead_ms: DEFAULT_LOOKAHEAD_MS,
            release_ms: DEFAULT_RELEASE_MS,
            hold_ms: DEFAULT_HOLD_MS,
            knee_db: 1.5,
            stereo_link: 1.0,
            mode: LimiterMode::Transparent,
            link_mode: StereoLinkMode::Linked,
            release_curve: ReleaseCurve::AutoAdaptive,
            auto_makeup: false,
            bypass: false,
        }
    }
}

impl BrickwallLimiterParams {
    pub fn mastering_loud(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            ceiling_db: -0.1,
            input_gain_db: 4.5,
            lookahead_ms: 2.0,
            release_ms: 65.0,
            hold_ms: 4.0,
            knee_db: 0.5,
            stereo_link: 0.9,
            mode: LimiterMode::SoftClipHybrid,
            link_mode: StereoLinkMode::Linked,
            release_curve: ReleaseCurve::AutoAdaptive,
            auto_makeup: false,
            bypass: false,
        }
    }

    pub fn drum_bus_punch(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            ceiling_db: -0.5,
            input_gain_db: 3.0,
            lookahead_ms: 1.0,
            release_ms: 45.0,
            hold_ms: 2.0,
            knee_db: 1.0,
            stereo_link: 0.65,
            mode: LimiterMode::Punch,
            link_mode: StereoLinkMode::MidSideBlend,
            release_curve: ReleaseCurve::Exponential,
            auto_makeup: false,
            bypass: false,
        }
    }

    pub fn broadcast_safety(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            ceiling_db: -1.0,
            input_gain_db: 0.0,
            lookahead_ms: 4.0,
            release_ms: 180.0,
            hold_ms: 15.0,
            knee_db: 0.0,
            stereo_link: 1.0,
            mode: LimiterMode::HardBrickwall,
            link_mode: StereoLinkMode::Linked,
            release_curve: ReleaseCurve::AutoAdaptive,
            auto_makeup: false,
            bypass: false,
        }
    }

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
        if !self.input_gain_db.is_finite()
            || self.input_gain_db < MIN_INPUT_GAIN_DB
            || self.input_gain_db > MAX_INPUT_GAIN_DB
        {
            return Err(LimiterError::InvalidInputGainDb);
        }
        if !self.lookahead_ms.is_finite()
            || self.lookahead_ms < MIN_LOOKAHEAD_MS
            || self.lookahead_ms > MAX_LOOKAHEAD_MS
        {
            return Err(LimiterError::InvalidLookaheadMs);
        }
        if !self.release_ms.is_finite()
            || self.release_ms < MIN_RELEASE_MS
            || self.release_ms > MAX_RELEASE_MS
        {
            return Err(LimiterError::InvalidReleaseMs);
        }
        if !self.hold_ms.is_finite() || self.hold_ms < MIN_HOLD_MS || self.hold_ms > MAX_HOLD_MS {
            return Err(LimiterError::InvalidHoldMs);
        }
        if !self.knee_db.is_finite() || self.knee_db < MIN_KNEE_DB || self.knee_db > MAX_KNEE_DB {
            return Err(LimiterError::InvalidKneeDb);
        }
        if !self.stereo_link.is_finite() || self.stereo_link < 0.0 || self.stereo_link > 1.0 {
            return Err(LimiterError::InvalidStereoLink);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LimiterTelemetry {
    pub input_peak_linear: f32,
    pub output_peak_linear: f32,
    pub gain_reduction_db: f32,
    pub max_gain_reduction_db: f32,
    pub active_ceiling_linear: f32,
    pub latency_samples: usize,
    pub overshoot_clipped_count: u64,
}

impl Default for LimiterTelemetry {
    fn default() -> Self {
        Self {
            input_peak_linear: 0.0,
            output_peak_linear: 0.0,
            gain_reduction_db: 0.0,
            max_gain_reduction_db: 0.0,
            active_ceiling_linear: db_to_linear(DEFAULT_CEILING_DB),
            latency_samples: 0,
            overshoot_clipped_count: 0,
        }
    }
}

#[derive(Clone, Copy)]
struct PeakEntry {
    index: u64,
    value: f32,
}

impl Default for PeakEntry {
    fn default() -> Self {
        Self {
            index: 0,
            value: 0.0,
        }
    }
}

#[derive(Clone, Copy)]
struct MonotonicPeakQueue {
    entries: [PeakEntry; MAX_LOOKAHEAD_SAMPLES],
    head: usize,
    tail: usize,
    len: usize,
}

impl Default for MonotonicPeakQueue {
    fn default() -> Self {
        Self {
            entries: [PeakEntry::default(); MAX_LOOKAHEAD_SAMPLES],
            head: 0,
            tail: 0,
            len: 0,
        }
    }
}

impl MonotonicPeakQueue {
    fn reset(&mut self) {
        self.head = 0;
        self.tail = 0;
        self.len = 0;
    }

    fn push_and_max(&mut self, index: u64, value: f32, window_len: usize) -> f32 {
        let clamped_window = window_len.clamp(1, MAX_LOOKAHEAD_SAMPLES);
        while self.len > 0 {
            let back_idx = (self.tail + MAX_LOOKAHEAD_SAMPLES - 1) & RING_MASK;
            if self.entries[back_idx].value <= value {
                self.tail = back_idx;
                self.len -= 1;
            } else {
                break;
            }
        }
        if self.len == MAX_LOOKAHEAD_SAMPLES {
            self.head = (self.head + 1) & RING_MASK;
            self.len -= 1;
        }
        self.entries[self.tail] = PeakEntry { index, value };
        self.tail = (self.tail + 1) & RING_MASK;
        self.len += 1;

        let min_valid_index = index.saturating_sub((clamped_window - 1) as u64);
        while self.len > 0 && self.entries[self.head].index < min_valid_index {
            self.head = (self.head + 1) & RING_MASK;
            self.len -= 1;
        }
        if self.len > 0 {
            self.entries[self.head].value
        } else {
            value
        }
    }
}

#[derive(Clone, Copy)]
struct EnvelopeState {
    peak_queue: MonotonicPeakQueue,
    gain_fast: f32,
    gain_slow: f32,
    current_gain: f32,
    hold_counter: usize,
}

impl Default for EnvelopeState {
    fn default() -> Self {
        Self {
            peak_queue: MonotonicPeakQueue::default(),
            gain_fast: 1.0,
            gain_slow: 1.0,
            current_gain: 1.0,
            hold_counter: 0,
        }
    }
}

impl EnvelopeState {
    fn reset(&mut self) {
        self.peak_queue.reset();
        self.gain_fast = 1.0;
        self.gain_slow = 1.0;
        self.current_gain = 1.0;
        self.hold_counter = 0;
    }
}

#[derive(Clone, Copy)]
struct DerivedCoeffs {
    ceiling_linear: f32,
    input_gain_linear: f32,
    makeup_gain_linear: f32,
    lookahead_samples: usize,
    hold_samples: usize,
    attack_coeff: f32,
    release_coeff_fast: f32,
    release_coeff_slow: f32,
    release_linear_step: f32,
    knee_half_db: f32,
}

impl Default for DerivedCoeffs {
    fn default() -> Self {
        Self {
            ceiling_linear: db_to_linear(DEFAULT_CEILING_DB),
            input_gain_linear: 1.0,
            makeup_gain_linear: 1.0,
            lookahead_samples: 144,
            hold_samples: 480,
            attack_coeff: 0.96,
            release_coeff_fast: 0.999,
            release_coeff_slow: 0.9997,
            release_linear_step: 1.0e-4,
            knee_half_db: 0.75,
        }
    }
}

pub struct BrickwallLookaheadLimiter {
    params: BrickwallLimiterParams,
    coeffs: DerivedCoeffs,
    delay_l: [f32; MAX_LOOKAHEAD_SAMPLES],
    delay_r: [f32; MAX_LOOKAHEAD_SAMPLES],
    write_pos: usize,
    sample_index: u64,
    env_l: EnvelopeState,
    env_r: EnvelopeState,
    telemetry: LimiterTelemetry,
}

impl BrickwallLookaheadLimiter {
    pub fn new(params: BrickwallLimiterParams) -> Result<Self, LimiterError> {
        params.validate()?;
        let coeffs = compute_coeffs(&params);
        let mut limiter = Self {
            params,
            coeffs,
            delay_l: [0.0; MAX_LOOKAHEAD_SAMPLES],
            delay_r: [0.0; MAX_LOOKAHEAD_SAMPLES],
            write_pos: 0,
            sample_index: 0,
            env_l: EnvelopeState::default(),
            env_r: EnvelopeState::default(),
            telemetry: LimiterTelemetry::default(),
        };
        limiter.telemetry.active_ceiling_linear = coeffs.ceiling_linear;
        limiter.telemetry.latency_samples = coeffs.lookahead_samples;
        Ok(limiter)
    }

    pub fn with_defaults() -> Self {
        let params = BrickwallLimiterParams::default();
        let coeffs = compute_coeffs(&params);
        Self {
            params,
            coeffs,
            delay_l: [0.0; MAX_LOOKAHEAD_SAMPLES],
            delay_r: [0.0; MAX_LOOKAHEAD_SAMPLES],
            write_pos: 0,
            sample_index: 0,
            env_l: EnvelopeState::default(),
            env_r: EnvelopeState::default(),
            telemetry: LimiterTelemetry {
                active_ceiling_linear: coeffs.ceiling_linear,
                latency_samples: coeffs.lookahead_samples,
                ..LimiterTelemetry::default()
            },
        }
    }

    pub fn set_params(&mut self, params: BrickwallLimiterParams) -> Result<(), LimiterError> {
        params.validate()?;
        let prev_lookahead = self.coeffs.lookahead_samples;
        self.params = params;
        self.coeffs = compute_coeffs(&self.params);
        if self.coeffs.lookahead_samples != prev_lookahead {
            self.env_l.peak_queue.reset();
            self.env_r.peak_queue.reset();
        }
        self.telemetry.active_ceiling_linear = self.coeffs.ceiling_linear;
        self.telemetry.latency_samples = self.coeffs.lookahead_samples;
        Ok(())
    }

    pub fn params(&self) -> BrickwallLimiterParams {
        self.params
    }

    pub fn latency_samples(&self) -> usize {
        self.coeffs.lookahead_samples
    }

    pub fn telemetry(&self) -> LimiterTelemetry {
        self.telemetry
    }

    pub fn reset(&mut self) {
        self.delay_l = [0.0; MAX_LOOKAHEAD_SAMPLES];
        self.delay_r = [0.0; MAX_LOOKAHEAD_SAMPLES];
        self.write_pos = 0;
        self.sample_index = 0;
        self.env_l.reset();
        self.env_r.reset();
        self.reset_telemetry();
    }

    pub fn reset_telemetry(&mut self) {
        self.telemetry = LimiterTelemetry {
            input_peak_linear: 0.0,
            output_peak_linear: 0.0,
            gain_reduction_db: 0.0,
            max_gain_reduction_db: 0.0,
            active_ceiling_linear: self.coeffs.ceiling_linear,
            latency_samples: self.coeffs.lookahead_samples,
            overshoot_clipped_count: 0,
        };
    }

    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let in_l = sanitize_sample(left);
        let in_r = sanitize_sample(right);
        let raw_peak = max_f32(abs_f32(in_l), abs_f32(in_r));
        self.telemetry.input_peak_linear = raw_peak;

        if self.params.bypass {
            self.telemetry.output_peak_linear = raw_peak;
            self.telemetry.gain_reduction_db = 0.0;
            return (in_l, in_r);
        }

        let gain_in = self.coeffs.input_gain_linear * self.coeffs.makeup_gain_linear;
        let driven_l = sanitize_sample(in_l * gain_in);
        let driven_r = sanitize_sample(in_r * gain_in);

        let lookahead = self.coeffs.lookahead_samples;
        let read_pos = (self.write_pos + MAX_LOOKAHEAD_SAMPLES - lookahead) & RING_MASK;
        let delayed_l = self.delay_l[read_pos];
        let delayed_r = self.delay_r[read_pos];
        self.delay_l[self.write_pos] = driven_l;
        self.delay_r[self.write_pos] = driven_r;
        self.write_pos = (self.write_pos + 1) & RING_MASK;

        let abs_l = abs_f32(driven_l);
        let abs_r = abs_f32(driven_r);
        let max_lr = max_f32(abs_l, abs_r);
        let (det_l, det_r) = match self.params.link_mode {
            StereoLinkMode::Linked => (max_lr, max_lr),
            StereoLinkMode::DualMono => (abs_l, abs_r),
            StereoLinkMode::MidSideBlend => {
                let w = self.params.stereo_link;
                (lerp_f32(abs_l, max_lr, w), lerp_f32(abs_r, max_lr, w))
            }
        };

        let idx = self.sample_index;
        self.sample_index = self.sample_index.wrapping_add(1);
        let window_len = lookahead + 1;

        let gain_l = update_envelope(
            &mut self.env_l,
            det_l,
            idx,
            window_len,
            &self.coeffs,
            self.params.mode,
            self.params.release_curve,
        );
        let gain_r = match self.params.link_mode {
            StereoLinkMode::Linked => gain_l,
            StereoLinkMode::DualMono | StereoLinkMode::MidSideBlend => update_envelope(
                &mut self.env_r,
                det_r,
                idx,
                window_len,
                &self.coeffs,
                self.params.mode,
                self.params.release_curve,
            ),
        };

        let mut out_l = sanitize_sample(delayed_l * gain_l);
        let mut out_r = sanitize_sample(delayed_r * gain_r);

        let ceiling = self.coeffs.ceiling_linear;
        if self.params.mode == LimiterMode::SoftClipHybrid && ceiling > EPSILON {
            out_l = soft_clip_within_ceiling(out_l, ceiling);
            out_r = soft_clip_within_ceiling(out_r, ceiling);
        }

        if abs_f32(out_l) > ceiling {
            out_l = clamp_f32(out_l, -ceiling, ceiling);
            self.telemetry.overshoot_clipped_count =
                self.telemetry.overshoot_clipped_count.saturating_add(1);
        }
        if abs_f32(out_r) > ceiling {
            out_r = clamp_f32(out_r, -ceiling, ceiling);
            self.telemetry.overshoot_clipped_count =
                self.telemetry.overshoot_clipped_count.saturating_add(1);
        }

        let min_gain = min_f32(gain_l, gain_r);
        let gr_db = if min_gain < 1.0 - EPSILON {
            linear_to_db(min_gain)
        } else {
            0.0
        };
        self.telemetry.gain_reduction_db = gr_db;
        if gr_db < self.telemetry.max_gain_reduction_db {
            self.telemetry.max_gain_reduction_db = gr_db;
        }
        self.telemetry.output_peak_linear = max_f32(abs_f32(out_l), abs_f32(out_r));

        (out_l, out_r)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), LimiterError> {
        if left.len() != right.len() {
            return Err(LimiterError::InvalidBufferLength);
        }
        for i in 0..left.len() {
            let (ol, or) = self.process_sample(left[i], right[i]);
            left[i] = ol;
            right[i] = or;
        }
        Ok(())
    }

    pub fn process_interleaved(&mut self, buffer: &mut [f32]) -> Result<(), LimiterError> {
        if !buffer.len().is_multiple_of(2) {
            return Err(LimiterError::InvalidBufferLength);
        }
        let mut i = 0;
        while i < buffer.len() {
            let (ol, or) = self.process_sample(buffer[i], buffer[i + 1]);
            buffer[i] = ol;
            buffer[i + 1] = or;
            i += 2;
        }
        Ok(())
    }
}

fn compute_coeffs(params: &BrickwallLimiterParams) -> DerivedCoeffs {
    let sr = params.sample_rate_hz;
    let ceiling_linear = db_to_linear(params.ceiling_db);
    let input_gain_linear = db_to_linear(params.input_gain_db);
    let makeup_gain_linear = if params.auto_makeup {
        db_to_linear(-params.ceiling_db)
    } else {
        1.0
    };

    let raw_lookahead = (params.lookahead_ms * 0.001 * sr + 0.5) as usize;
    let lookahead_samples = raw_lookahead.clamp(1, MAX_LOOKAHEAD_SAMPLES - 1);
    let hold_samples = (params.hold_ms * 0.001 * sr + 0.5) as usize;

    let attack_samples = max_f32(1.0, lookahead_samples as f32 * 0.5);
    let attack_coeff = core_exp_f64(-2.2 / attack_samples as f64) as f32;

    let release_sec = (params.release_ms * 0.001) as f64;
    let sr_f64 = sr as f64;
    let (fast_scale, slow_scale) = match params.mode {
        LimiterMode::Punch => (0.28, 1.0),
        LimiterMode::HardBrickwall => (0.15, 0.85),
        LimiterMode::Transparent | LimiterMode::SoftClipHybrid => (0.35, 1.35),
    };
    let release_coeff_fast =
        core_exp_f64(-1.0 / (max_f64(0.001, release_sec * fast_scale) * sr_f64)) as f32;
    let release_coeff_slow =
        core_exp_f64(-1.0 / (max_f64(0.005, release_sec * slow_scale) * sr_f64)) as f32;
    let release_linear_step = 1.0 / max_f32(1.0, (release_sec * sr_f64) as f32);

    DerivedCoeffs {
        ceiling_linear,
        input_gain_linear,
        makeup_gain_linear,
        lookahead_samples,
        hold_samples,
        attack_coeff,
        release_coeff_fast,
        release_coeff_slow,
        release_linear_step,
        knee_half_db: params.knee_db * 0.5,
    }
}

fn update_envelope(
    env: &mut EnvelopeState,
    detector: f32,
    sample_index: u64,
    window_len: usize,
    coeffs: &DerivedCoeffs,
    mode: LimiterMode,
    curve: ReleaseCurve,
) -> f32 {
    let lookahead_peak = env
        .peak_queue
        .push_and_max(sample_index, detector, window_len);
    let target_gain = compute_target_gain(lookahead_peak, coeffs, mode);

    if target_gain < env.current_gain {
        let next_gain = if mode == LimiterMode::HardBrickwall {
            target_gain
        } else {
            let smoothed =
                coeffs.attack_coeff * env.current_gain + (1.0 - coeffs.attack_coeff) * target_gain;
            min_f32(smoothed, env.current_gain)
        };
        env.current_gain = clamp_f32(next_gain, 0.0, 1.0);
        env.gain_fast = min_f32(env.gain_fast, env.current_gain);
        env.gain_slow = min_f32(env.gain_slow, env.current_gain);
        env.hold_counter = coeffs.hold_samples;
        return env.current_gain;
    }

    if env.hold_counter > 0 {
        env.hold_counter -= 1;
        return env.current_gain;
    }

    let released = match curve {
        ReleaseCurve::Exponential => {
            coeffs.release_coeff_fast * env.current_gain
                + (1.0 - coeffs.release_coeff_fast) * target_gain
        }
        ReleaseCurve::Linear => {
            let stepped = env.current_gain + coeffs.release_linear_step;
            min_f32(stepped, target_gain)
        }
        ReleaseCurve::AutoAdaptive => {
            env.gain_fast = coeffs.release_coeff_fast * env.gain_fast
                + (1.0 - coeffs.release_coeff_fast) * target_gain;
            env.gain_slow = coeffs.release_coeff_slow * env.gain_slow
                + (1.0 - coeffs.release_coeff_slow) * target_gain;
            let depth = clamp_f32(1.0 - env.current_gain, 0.0, 1.0);
            lerp_f32(env.gain_fast, env.gain_slow, depth)
        }
    };
    env.current_gain = clamp_f32(released, 0.0, 1.0);
    if env.current_gain > 1.0 - EPSILON {
        env.current_gain = 1.0;
        env.gain_fast = 1.0;
        env.gain_slow = 1.0;
    }
    env.current_gain
}

fn compute_target_gain(peak: f32, coeffs: &DerivedCoeffs, mode: LimiterMode) -> f32 {
    let ceiling = coeffs.ceiling_linear;
    if ceiling <= EPSILON {
        return 0.0;
    }
    if peak <= EPSILON {
        return 1.0;
    }
    let ratio = peak / ceiling;
    if mode == LimiterMode::HardBrickwall || coeffs.knee_half_db <= EPSILON {
        return if ratio > 1.0 { 1.0 / ratio } else { 1.0 };
    }
    let over_db = linear_to_db(ratio);
    let knee_half = coeffs.knee_half_db;
    if over_db <= -knee_half {
        1.0
    } else if over_db >= knee_half {
        db_to_linear(-over_db)
    } else {
        let x = over_db + knee_half;
        let gr_db = -(x * x) / (4.0 * knee_half);
        db_to_linear(gr_db)
    }
}

fn soft_clip_within_ceiling(x: f32, ceiling: f32) -> f32 {
    let norm = x / ceiling;
    let abs_norm = abs_f32(norm);
    if abs_norm <= 0.75 {
        return x;
    }
    let excess = abs_norm - 0.75;
    let compressed = 0.75 + 0.25 * fast_tanh_f32(excess * 4.0);
    let signed = if norm < 0.0 { -compressed } else { compressed };
    signed * ceiling
}

fn fast_tanh_f32(x: f32) -> f32 {
    if x >= 4.0 {
        return 1.0;
    }
    if x <= -4.0 {
        return -1.0;
    }
    let x2 = x * x;
    let num = x * (27.0 + x2);
    let den = 27.0 + 9.0 * x2;
    num / den
}

pub fn sanitize_sample(value: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    if abs_f32(value) < DENORMAL_THRESHOLD {
        return 0.0;
    }
    value
}

pub fn db_to_linear(db: f32) -> f32 {
    if !db.is_finite() || db <= SILENCE_DB {
        return 0.0;
    }
    core_exp_f64((db as f64) * 0.05 * LN_10_F64) as f32
}

pub fn linear_to_db(linear: f32) -> f32 {
    if !linear.is_finite() || linear <= EPSILON {
        return SILENCE_DB;
    }
    let db = (20.0 * core_ln_f64(linear as f64) / LN_10_F64) as f32;
    max_f32(db, SILENCE_DB)
}

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

fn min_f32(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}

fn max_f32(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn lerp_f32(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn core_exp_f64(x: f64) -> f64 {
    if x <= -700.0 {
        return 0.0;
    }
    if x >= 700.0 {
        return f64::MAX;
    }
    let scaled = x * INV_LN_2_F64;
    let k = if scaled >= 0.0 {
        (scaled + 0.5) as i64
    } else {
        (scaled - 0.5) as i64
    };
    let r = x - (k as f64) * LN_2_F64;
    let mut term = 1.0_f64;
    let mut sum = 1.0_f64;
    let mut i = 1.0_f64;
    while i <= 14.0 {
        term *= r / i;
        sum += term;
        i += 1.0;
    }
    let pow2_bits = ((k + 1023) as u64) << 52;
    let pow2 = f64::from_bits(pow2_bits);
    sum * pow2
}

fn core_ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return -120.0;
    }
    let bits = x.to_bits();
    let exp = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | (1023_u64 << 52);
    let mut m = f64::from_bits(mant_bits);
    let mut e = exp;
    if m > 1.414_213_562_373_095_1 {
        m *= 0.5;
        e += 1;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut power = y;
    let mut acc = 0.0_f64;
    let mut k = 1_u32;
    while k <= 19 {
        acc += power / (k as f64);
        power *= y2;
        k += 2;
    }
    2.0 * acc + (e as f64) * LN_2_F64
}
