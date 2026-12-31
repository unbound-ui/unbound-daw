use core::error::Error;
use core::fmt;

pub const DEFAULT_SAMPLE_RATE_HZ: f32 = 48_000.0;
pub const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
pub const MIN_BPM: f32 = 20.0;
pub const MAX_BPM: f32 = 300.0;
pub const MAX_FEEDBACK: f32 = 0.98;
pub const MIN_CUTOFF_HZ: f32 = 20.0;
pub const MAX_CUTOFF_HZ: f32 = 20_000.0;
pub const MAX_STEREO_WIDTH: f32 = 2.0;
pub const MAX_SMOOTH_TIME_MS: f32 = 5_000.0;
pub const DEFAULT_SMOOTH_TIME_MS: f32 = 20.0;
pub const DEFAULT_MAX_DELAY_FRAMES: usize = 96_000;
pub const DENORMAL_FLUSH_THRESHOLD: f32 = 1.0e-20;
pub const SAMPLE_ABS_CLAMP: f32 = 16.0;
const TAU_F64: f64 = 6.283_185_307_179_586;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PingPongDelayError {
    InvalidSampleRate,
    InvalidBpm,
    InvalidDelayTime,
    InvalidFeedback,
    InvalidCrossFeed,
    InvalidMix,
    InvalidStereoWidth,
    InvalidLowPassCutoff,
    InvalidHighPassCutoff,
    InvalidDampingOrder,
    InvalidSmoothTime,
    InvalidBufferCapacity,
    DelayExceedsBuffer,
}

impl PingPongDelayError {
    pub const fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须为有限数值且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidBpm => "速度 BPM 无效，必须为有限数值且位于 20 至 300 之间",
            Self::InvalidDelayTime => "延迟时间无效，必须为非负有限数值",
            Self::InvalidFeedback => "反馈系数无效，必须为有限数值且位于 0.0 至 0.98 之间",
            Self::InvalidCrossFeed => "交叉反馈比例无效，必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidMix => "干湿比参数无效，必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidStereoWidth => "立体声宽度无效，必须为有限数值且位于 0.0 至 2.0 之间",
            Self::InvalidLowPassCutoff => "低通阻尼截止频率无效，必须为有限数值且低于奈奎斯特频率",
            Self::InvalidHighPassCutoff => "高通阻尼截止频率无效，必须为有限数值且低于奈奎斯特频率",
            Self::InvalidDampingOrder => "高通阻尼截止频率必须严格低于低通阻尼截止频率",
            Self::InvalidSmoothTime => {
                "参数平滑时间无效，必须为有限数值且位于 0 ms 至 5000 ms 之间"
            }
            Self::InvalidBufferCapacity => "延迟缓冲区容量无效，至少需要 2 个采样帧",
            Self::DelayExceedsBuffer => "目标延迟时间超出当前定长缓冲区容量上限",
        }
    }
}

impl fmt::Display for PingPongDelayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl Error for PingPongDelayError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteDivision {
    Whole,
    DottedHalf,
    Half,
    DottedQuarter,
    HalfTriplet,
    Quarter,
    DottedEighth,
    QuarterTriplet,
    Eighth,
    DottedSixteenth,
    EighthTriplet,
    Sixteenth,
    SixteenthTriplet,
    ThirtySecond,
}

impl NoteDivision {
    pub const fn beats(self) -> f64 {
        match self {
            Self::Whole => 4.0,
            Self::DottedHalf => 3.0,
            Self::Half => 2.0,
            Self::DottedQuarter => 1.5,
            Self::HalfTriplet => 4.0 / 3.0,
            Self::Quarter => 1.0,
            Self::DottedEighth => 0.75,
            Self::QuarterTriplet => 2.0 / 3.0,
            Self::Eighth => 0.5,
            Self::DottedSixteenth => 0.375,
            Self::EighthTriplet => 1.0 / 3.0,
            Self::Sixteenth => 0.25,
            Self::SixteenthTriplet => 1.0 / 6.0,
            Self::ThirtySecond => 0.125,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Whole => "全音符 1/1",
            Self::DottedHalf => "附点二分音符 1/2D",
            Self::Half => "二分音符 1/2",
            Self::DottedQuarter => "附点四分音符 1/4D",
            Self::HalfTriplet => "二分三连音 1/2T",
            Self::Quarter => "四分音符 1/4",
            Self::DottedEighth => "附点八分音符 1/8D",
            Self::QuarterTriplet => "四分三连音 1/4T",
            Self::Eighth => "八分音符 1/8",
            Self::DottedSixteenth => "附点十六分音符 1/16D",
            Self::EighthTriplet => "八分三连音 1/8T",
            Self::Sixteenth => "十六分音符 1/16",
            Self::SixteenthTriplet => "十六分三连音 1/16T",
            Self::ThirtySecond => "三十二分音符 1/32",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputRoutingMode {
    MonoToLeft,
    MonoToRight,
    Stereo,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PingPongDelayConfig {
    pub sample_rate_hz: f32,
    pub delay_left_ms: f32,
    pub delay_right_ms: f32,
    pub feedback: f32,
    pub cross_feed: f32,
    pub low_pass_hz: f32,
    pub high_pass_hz: f32,
    pub dry: f32,
    pub wet: f32,
    pub stereo_width: f32,
    pub smooth_time_ms: f32,
    pub input_mode: InputRoutingMode,
}

impl Default for PingPongDelayConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            delay_left_ms: 250.0,
            delay_right_ms: 250.0,
            feedback: 0.45,
            cross_feed: 1.0,
            low_pass_hz: 6_500.0,
            high_pass_hz: 120.0,
            dry: 0.85,
            wet: 0.35,
            stereo_width: 1.0,
            smooth_time_ms: DEFAULT_SMOOTH_TIME_MS,
            input_mode: InputRoutingMode::MonoToLeft,
        }
    }
}

impl PingPongDelayConfig {
    pub fn validate(&self, max_frames: usize) -> Result<(), PingPongDelayError> {
        if max_frames < 2 {
            return Err(PingPongDelayError::InvalidBufferCapacity);
        }
        validate_sample_rate(self.sample_rate_hz)?;
        validate_delay_ms(self.delay_left_ms, self.sample_rate_hz, max_frames)?;
        validate_delay_ms(self.delay_right_ms, self.sample_rate_hz, max_frames)?;
        validate_feedback(self.feedback)?;
        validate_unit(self.cross_feed, PingPongDelayError::InvalidCrossFeed)?;
        validate_unit(self.dry, PingPongDelayError::InvalidMix)?;
        validate_unit(self.wet, PingPongDelayError::InvalidMix)?;
        if !self.stereo_width.is_finite()
            || self.stereo_width < 0.0
            || self.stereo_width > MAX_STEREO_WIDTH
        {
            return Err(PingPongDelayError::InvalidStereoWidth);
        }
        validate_damping_cutoffs(self.high_pass_hz, self.low_pass_hz, self.sample_rate_hz)?;
        if !self.smooth_time_ms.is_finite()
            || self.smooth_time_ms < 0.0
            || self.smooth_time_ms > MAX_SMOOTH_TIME_MS
        {
            return Err(PingPongDelayError::InvalidSmoothTime);
        }
        Ok(())
    }
}

#[inline]
pub fn sanitize_sample(x: f32) -> f32 {
    if !x.is_finite() || x.abs() < DENORMAL_FLUSH_THRESHOLD || x.is_subnormal() {
        return 0.0;
    }
    x.clamp(-SAMPLE_ABS_CLAMP, SAMPLE_ABS_CLAMP)
}

#[inline]
pub fn flush_denormal(x: f32) -> f32 {
    if !x.is_finite() || x.abs() < DENORMAL_FLUSH_THRESHOLD || x.is_subnormal() {
        0.0
    } else {
        x
    }
}

fn exp_neg_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x <= 0.0 {
        return 1.0;
    }
    if x >= 40.0 {
        return 0.0;
    }
    let mut shifts = 0_u32;
    let mut scaled = x;
    while scaled > 0.5 && shifts < 16 {
        scaled *= 0.5;
        shifts += 1;
    }
    let mut term = 1.0_f64;
    let mut sum = 1.0_f64;
    let mut n = 1_u32;
    while n <= 12 {
        term *= -scaled / (n as f64);
        sum += term;
        n += 1;
    }
    let mut val = if sum < 0.0 { 0.0 } else { sum };
    let mut i = 0_u32;
    while i < shifts {
        val *= val;
        i += 1;
    }
    if val < 0.0 {
        0.0
    } else if val > 1.0 {
        1.0
    } else {
        val
    }
}

fn validate_sample_rate(sample_rate_hz: f32) -> Result<(), PingPongDelayError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(PingPongDelayError::InvalidSampleRate);
    }
    Ok(())
}

fn validate_bpm(bpm: f32) -> Result<(), PingPongDelayError> {
    if !bpm.is_finite() || bpm < MIN_BPM || bpm > MAX_BPM {
        return Err(PingPongDelayError::InvalidBpm);
    }
    Ok(())
}

fn validate_feedback(feedback: f32) -> Result<(), PingPongDelayError> {
    if !feedback.is_finite() || feedback < 0.0 || feedback > MAX_FEEDBACK {
        return Err(PingPongDelayError::InvalidFeedback);
    }
    Ok(())
}

fn validate_unit(value: f32, err: PingPongDelayError) -> Result<(), PingPongDelayError> {
    if !value.is_finite() || value < 0.0 || value > 1.0 {
        return Err(err);
    }
    Ok(())
}

fn validate_damping_cutoffs(
    high_pass_hz: f32,
    low_pass_hz: f32,
    sample_rate_hz: f32,
) -> Result<(), PingPongDelayError> {
    let nyquist = sample_rate_hz * 0.5;
    let max_allowed = if MAX_CUTOFF_HZ < nyquist {
        MAX_CUTOFF_HZ
    } else {
        nyquist - 1.0
    };
    if !high_pass_hz.is_finite() || high_pass_hz < MIN_CUTOFF_HZ || high_pass_hz > max_allowed {
        return Err(PingPongDelayError::InvalidHighPassCutoff);
    }
    if !low_pass_hz.is_finite() || low_pass_hz < MIN_CUTOFF_HZ || low_pass_hz > max_allowed {
        return Err(PingPongDelayError::InvalidLowPassCutoff);
    }
    if high_pass_hz >= low_pass_hz {
        return Err(PingPongDelayError::InvalidDampingOrder);
    }
    Ok(())
}

fn validate_delay_ms(
    delay_ms: f32,
    sample_rate_hz: f32,
    max_frames: usize,
) -> Result<f32, PingPongDelayError> {
    if !delay_ms.is_finite() || delay_ms < 0.0 {
        return Err(PingPongDelayError::InvalidDelayTime);
    }
    let samples = (delay_ms as f64) * (sample_rate_hz as f64) * 0.001;
    let max_delay_samples = (max_frames.saturating_sub(1)) as f64;
    if !samples.is_finite() || samples > max_delay_samples {
        return Err(PingPongDelayError::DelayExceedsBuffer);
    }
    Ok(samples as f32)
}

pub fn bpm_to_delay_ms(bpm: f32, division: NoteDivision) -> Result<f32, PingPongDelayError> {
    validate_bpm(bpm)?;
    let ms = (60_000.0_f64 / (bpm as f64)) * division.beats();
    if !ms.is_finite() || ms < 0.0 {
        return Err(PingPongDelayError::InvalidDelayTime);
    }
    Ok(ms as f32)
}

pub fn bpm_to_delay_samples(
    bpm: f32,
    sample_rate_hz: f32,
    division: NoteDivision,
) -> Result<f32, PingPongDelayError> {
    validate_sample_rate(sample_rate_hz)?;
    let ms = bpm_to_delay_ms(bpm, division)?;
    let samples = (ms as f64) * (sample_rate_hz as f64) * 0.001;
    if !samples.is_finite() || samples < 0.0 {
        return Err(PingPongDelayError::InvalidDelayTime);
    }
    Ok(samples as f32)
}

fn one_pole_coeff(cutoff_hz: f32, sample_rate_hz: f32) -> f32 {
    let ratio = (cutoff_hz as f64) / (sample_rate_hz as f64);
    let omega = TAU_F64 * ratio;
    let coeff = 1.0 - exp_neg_f64(omega);
    (coeff as f32).clamp(0.0, 1.0)
}

fn smooth_coeff(smooth_time_ms: f32, sample_rate_hz: f32) -> f32 {
    if smooth_time_ms <= 0.0 {
        return 1.0;
    }
    let tau_samples = (smooth_time_ms as f64) * (sample_rate_hz as f64) * 0.001;
    if tau_samples <= 1.0e-6 {
        return 1.0;
    }
    let coeff = 1.0 - exp_neg_f64(1.0 / tau_samples);
    (coeff as f32).clamp(0.0, 1.0)
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct LinearSmoother {
    current: f32,
    target: f32,
    coeff: f32,
}

impl LinearSmoother {
    const fn new(value: f32, coeff: f32) -> Self {
        Self {
            current: value,
            target: value,
            coeff,
        }
    }

    fn set_target(&mut self, value: f32) {
        self.target = value;
    }

    fn snap(&mut self, value: f32) {
        self.current = value;
        self.target = value;
    }

    fn set_coeff(&mut self, coeff: f32) {
        self.coeff = coeff.clamp(0.0, 1.0);
    }

    #[inline]
    fn next(&mut self) -> f32 {
        let diff = self.target - self.current;
        if diff.abs() < 1.0e-7 {
            self.current = self.target;
        } else {
            self.current = flush_denormal(self.current + diff * self.coeff);
        }
        self.current
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct DampingFilterPair {
    lp_coeff: f32,
    hp_coeff: f32,
    lp_state: f32,
    hp_state: f32,
}

impl DampingFilterPair {
    const fn new(lp_coeff: f32, hp_coeff: f32) -> Self {
        Self {
            lp_coeff,
            hp_coeff,
            lp_state: 0.0,
            hp_state: 0.0,
        }
    }

    fn set_coeffs(&mut self, lp_coeff: f32, hp_coeff: f32) {
        self.lp_coeff = lp_coeff.clamp(0.0, 1.0);
        self.hp_coeff = hp_coeff.clamp(0.0, 1.0);
    }

    fn reset(&mut self) {
        self.lp_state = 0.0;
        self.hp_state = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let x = sanitize_sample(input);
        self.lp_state = flush_denormal(self.lp_state + self.lp_coeff * (x - self.lp_state));
        let lp_out = self.lp_state;
        self.hp_state = flush_denormal(self.hp_state + self.hp_coeff * (lp_out - self.hp_state));
        sanitize_sample(lp_out - self.hp_state)
    }
}

#[derive(Debug, Clone)]
pub struct PingPongDelay<const MAX_FRAMES: usize> {
    buffer_l: [f32; MAX_FRAMES],
    buffer_r: [f32; MAX_FRAMES],
    write_pos: usize,
    sample_rate_hz: f32,
    delay_l: LinearSmoother,
    delay_r: LinearSmoother,
    feedback: LinearSmoother,
    cross_feed: LinearSmoother,
    dry: LinearSmoother,
    wet: LinearSmoother,
    stereo_width: LinearSmoother,
    damp_l: DampingFilterPair,
    damp_r: DampingFilterPair,
    input_mode: InputRoutingMode,
    low_pass_hz: f32,
    high_pass_hz: f32,
    smooth_time_ms: f32,
}

impl<const MAX_FRAMES: usize> PingPongDelay<MAX_FRAMES> {
    pub fn new(config: PingPongDelayConfig) -> Result<Self, PingPongDelayError> {
        config.validate(MAX_FRAMES)?;
        let samples_l = validate_delay_ms(config.delay_left_ms, config.sample_rate_hz, MAX_FRAMES)?;
        let samples_r =
            validate_delay_ms(config.delay_right_ms, config.sample_rate_hz, MAX_FRAMES)?;
        let sc = smooth_coeff(config.smooth_time_ms, config.sample_rate_hz);
        let lp_c = one_pole_coeff(config.low_pass_hz, config.sample_rate_hz);
        let hp_c = one_pole_coeff(config.high_pass_hz, config.sample_rate_hz);
        Ok(Self {
            buffer_l: [0.0; MAX_FRAMES],
            buffer_r: [0.0; MAX_FRAMES],
            write_pos: 0,
            sample_rate_hz: config.sample_rate_hz,
            delay_l: LinearSmoother::new(samples_l, sc),
            delay_r: LinearSmoother::new(samples_r, sc),
            feedback: LinearSmoother::new(config.feedback, sc),
            cross_feed: LinearSmoother::new(config.cross_feed, sc),
            dry: LinearSmoother::new(config.dry, sc),
            wet: LinearSmoother::new(config.wet, sc),
            stereo_width: LinearSmoother::new(config.stereo_width, sc),
            damp_l: DampingFilterPair::new(lp_c, hp_c),
            damp_r: DampingFilterPair::new(lp_c, hp_c),
            input_mode: config.input_mode,
            low_pass_hz: config.low_pass_hz,
            high_pass_hz: config.high_pass_hz,
            smooth_time_ms: config.smooth_time_ms,
        })
    }

    pub const fn max_frames(&self) -> usize {
        MAX_FRAMES
    }

    pub fn max_delay_ms(&self) -> f32 {
        (((MAX_FRAMES.saturating_sub(1)) as f64) * 1_000.0 / (self.sample_rate_hz as f64)) as f32
    }

    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    pub fn current_delay_left_samples(&self) -> f32 {
        self.delay_l.current
    }

    pub fn current_delay_right_samples(&self) -> f32 {
        self.delay_r.current
    }

    pub fn target_delay_left_samples(&self) -> f32 {
        self.delay_l.target
    }

    pub fn target_delay_right_samples(&self) -> f32 {
        self.delay_r.target
    }

    pub fn reset(&mut self) {
        self.buffer_l.fill(0.0);
        self.buffer_r.fill(0.0);
        self.write_pos = 0;
        self.damp_l.reset();
        self.damp_r.reset();
    }

    pub fn snap_parameters(&mut self) {
        self.delay_l.snap(self.delay_l.target);
        self.delay_r.snap(self.delay_r.target);
        self.feedback.snap(self.feedback.target);
        self.cross_feed.snap(self.cross_feed.target);
        self.dry.snap(self.dry.target);
        self.wet.snap(self.wet.target);
        self.stereo_width.snap(self.stereo_width.target);
    }

    pub fn set_delay_ms(&mut self, left_ms: f32, right_ms: f32) -> Result<(), PingPongDelayError> {
        let samples_l = validate_delay_ms(left_ms, self.sample_rate_hz, MAX_FRAMES)?;
        let samples_r = validate_delay_ms(right_ms, self.sample_rate_hz, MAX_FRAMES)?;
        self.delay_l.set_target(samples_l);
        self.delay_r.set_target(samples_r);
        Ok(())
    }

    pub fn set_tempo_sync(
        &mut self,
        bpm: f32,
        left_division: NoteDivision,
        right_division: NoteDivision,
    ) -> Result<(), PingPongDelayError> {
        let left_ms = bpm_to_delay_ms(bpm, left_division)?;
        let right_ms = bpm_to_delay_ms(bpm, right_division)?;
        self.set_delay_ms(left_ms, right_ms)
    }

    pub fn set_feedback(&mut self, feedback: f32) -> Result<(), PingPongDelayError> {
        validate_feedback(feedback)?;
        self.feedback.set_target(feedback);
        Ok(())
    }

    pub fn set_cross_feed(&mut self, cross_feed: f32) -> Result<(), PingPongDelayError> {
        validate_unit(cross_feed, PingPongDelayError::InvalidCrossFeed)?;
        self.cross_feed.set_target(cross_feed);
        Ok(())
    }

    pub fn set_mix(&mut self, dry: f32, wet: f32) -> Result<(), PingPongDelayError> {
        validate_unit(dry, PingPongDelayError::InvalidMix)?;
        validate_unit(wet, PingPongDelayError::InvalidMix)?;
        self.dry.set_target(dry);
        self.wet.set_target(wet);
        Ok(())
    }

    pub fn set_stereo_width(&mut self, width: f32) -> Result<(), PingPongDelayError> {
        if !width.is_finite() || width < 0.0 || width > MAX_STEREO_WIDTH {
            return Err(PingPongDelayError::InvalidStereoWidth);
        }
        self.stereo_width.set_target(width);
        Ok(())
    }

    pub fn set_damping_cutoffs(
        &mut self,
        high_pass_hz: f32,
        low_pass_hz: f32,
    ) -> Result<(), PingPongDelayError> {
        validate_damping_cutoffs(high_pass_hz, low_pass_hz, self.sample_rate_hz)?;
        let lp_c = one_pole_coeff(low_pass_hz, self.sample_rate_hz);
        let hp_c = one_pole_coeff(high_pass_hz, self.sample_rate_hz);
        self.high_pass_hz = high_pass_hz;
        self.low_pass_hz = low_pass_hz;
        self.damp_l.set_coeffs(lp_c, hp_c);
        self.damp_r.set_coeffs(lp_c, hp_c);
        Ok(())
    }

    pub fn set_smooth_time_ms(&mut self, smooth_time_ms: f32) -> Result<(), PingPongDelayError> {
        if !smooth_time_ms.is_finite()
            || smooth_time_ms < 0.0
            || smooth_time_ms > MAX_SMOOTH_TIME_MS
        {
            return Err(PingPongDelayError::InvalidSmoothTime);
        }
        self.smooth_time_ms = smooth_time_ms;
        let sc = smooth_coeff(smooth_time_ms, self.sample_rate_hz);
        self.delay_l.set_coeff(sc);
        self.delay_r.set_coeff(sc);
        self.feedback.set_coeff(sc);
        self.cross_feed.set_coeff(sc);
        self.dry.set_coeff(sc);
        self.wet.set_coeff(sc);
        self.stereo_width.set_coeff(sc);
        Ok(())
    }

    pub fn set_input_mode(&mut self, mode: InputRoutingMode) {
        self.input_mode = mode;
    }

    pub fn damping_cutoffs(&self) -> (f32, f32) {
        (self.high_pass_hz, self.low_pass_hz)
    }

    pub fn smooth_time_ms(&self) -> f32 {
        self.smooth_time_ms
    }

    #[inline]
    fn read_interpolated(buffer: &[f32; MAX_FRAMES], write_pos: usize, delay_samples: f32) -> f32 {
        let max_d = (MAX_FRAMES.saturating_sub(1)) as f32;
        let d = delay_samples.clamp(0.0, max_d);
        let d_floor = d as usize;
        let frac = d - (d_floor as f32);
        let idx0 = (write_pos + MAX_FRAMES - (d_floor % MAX_FRAMES)) % MAX_FRAMES;
        let idx1 = if idx0 == 0 { MAX_FRAMES - 1 } else { idx0 - 1 };
        let s0 = buffer[idx0];
        let s1 = buffer[idx1];
        sanitize_sample(s0 + (s1 - s0) * frac)
    }

    #[inline]
    pub fn process_frame(&mut self, in_l: f32, in_r: f32) -> (f32, f32) {
        let dry_l = sanitize_sample(in_l);
        let dry_r = sanitize_sample(in_r);

        let d_l = self.delay_l.next();
        let d_r = self.delay_r.next();
        let fb = self.feedback.next().clamp(0.0, MAX_FEEDBACK);
        let cross = self.cross_feed.next().clamp(0.0, 1.0);
        let dry_gain = self.dry.next().clamp(0.0, 1.0);
        let wet_gain = self.wet.next().clamp(0.0, 1.0);
        let width = self.stereo_width.next().clamp(0.0, MAX_STEREO_WIDTH);

        let delayed_l = if d_l < 0.5 {
            let (feed_l, _) = self.route_input(dry_l, dry_r);
            feed_l
        } else {
            Self::read_interpolated(&self.buffer_l, self.write_pos, d_l)
        };
        let delayed_r = if d_r < 0.5 {
            let (_, feed_r) = self.route_input(dry_l, dry_r);
            feed_r
        } else {
            Self::read_interpolated(&self.buffer_r, self.write_pos, d_r)
        };

        let damp_l = self.damp_l.process(delayed_l);
        let damp_r = self.damp_r.process(delayed_r);

        let (feed_l, feed_r) = self.route_input(dry_l, dry_r);
        let straight = 1.0 - cross;
        let next_l = sanitize_sample(feed_l + fb * (straight * damp_l + cross * damp_r));
        let next_r = sanitize_sample(feed_r + fb * (straight * damp_r + cross * damp_l));

        self.buffer_l[self.write_pos] = next_l;
        self.buffer_r[self.write_pos] = next_r;
        self.write_pos += 1;
        if self.write_pos >= MAX_FRAMES {
            self.write_pos = 0;
        }

        let mid = 0.5 * (delayed_l + delayed_r);
        let side = 0.5 * (delayed_l - delayed_r) * width;
        let wet_l = mid + side;
        let wet_r = mid - side;

        let out_l = sanitize_sample(dry_l * dry_gain + wet_l * wet_gain);
        let out_r = sanitize_sample(dry_r * dry_gain + wet_r * wet_gain);
        (out_l, out_r)
    }

    #[inline]
    fn route_input(&self, in_l: f32, in_r: f32) -> (f32, f32) {
        match self.input_mode {
            InputRoutingMode::MonoToLeft => (0.5 * (in_l + in_r), 0.0),
            InputRoutingMode::MonoToRight => (0.0, 0.5 * (in_l + in_r)),
            InputRoutingMode::Stereo => (in_l, in_r),
        }
    }

    pub fn process_block(&mut self, left: &mut [f32], right: &mut [f32]) {
        let len = if left.len() < right.len() {
            left.len()
        } else {
            right.len()
        };
        let mut i = 0;
        while i < len {
            let (out_l, out_r) = self.process_frame(left[i], right[i]);
            left[i] = out_l;
            right[i] = out_r;
            i += 1;
        }
    }
}

pub type DefaultPingPongDelay = PingPongDelay<DEFAULT_MAX_DELAY_FRAMES>;

#[cfg(test)]
mod tests;
