use core::fmt;

const PI_F64: f64 = core::f64::consts::PI;
const TAU_F64: f64 = core::f64::consts::TAU;
const HALF_PI_F64: f64 = core::f64::consts::FRAC_PI_2;
const QUARTER_PI_F64: f64 = core::f64::consts::FRAC_PI_4;

const HILBERT_COEFF_A: [f64; 4] = [
    0.479_400_865_588_84,
    0.876_218_493_539_310_1,
    0.976_597_589_508_199_3,
    0.997_499_255_935_549_1,
];

const HILBERT_COEFF_B: [f64; 4] = [
    0.161_758_498_367_701_1,
    0.733_028_932_341_490_5,
    0.945_349_700_329_113_3,
    0.990_599_156_684_529_2,
];

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ModMode {
    RingMod,
    FreqShiftUp,
    FreqShiftDown,
    FreqShiftStereoSpread,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CarrierWaveform {
    Sine,
    Triangle,
    Saw,
    SquareSoft,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum RingModError {
    InvalidSampleRate,
    InvalidFrequency,
    InvalidStereoOffset,
    InvalidLfoRate,
    InvalidLfoDepth,
    InvalidFeedback,
    InvalidMix,
    InvalidOutputGain,
    InvalidDcBlock,
    InvalidSmoothing,
    ChannelLengthMismatch,
}

impl RingModError {
    pub fn message(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须是 8000 Hz 到 384000 Hz 之间的有限数值",
            Self::InvalidFrequency => "调制频率必须是 0 Hz 到奈奎斯特安全上限之间的有限数值",
            Self::InvalidStereoOffset => "立体声频偏必须是 -2000 Hz 到 2000 Hz 之间的有限数值",
            Self::InvalidLfoRate => "低频振荡速率必须是 0 Hz 到 40 Hz 之间的有限数值",
            Self::InvalidLfoDepth => "低频振荡深度必须是 0 Hz 到 2000 Hz 之间的有限数值",
            Self::InvalidFeedback => "反馈系数必须是 -0.95 到 0.95 之间的有限数值",
            Self::InvalidMix => "干湿比必须是 0.0 到 1.0 之间的有限数值",
            Self::InvalidOutputGain => "输出增益必须是 0.0 到 4.0 之间的有限数值",
            Self::InvalidDcBlock => "直流阻断截止频率必须是 5 Hz 到 120 Hz 之间的有限数值",
            Self::InvalidSmoothing => "参数平滑时间必须是 0 毫秒到 200 毫秒之间的有限数值",
            Self::ChannelLengthMismatch => "左右声道缓冲区长度不一致",
        }
    }
}

impl fmt::Display for RingModError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct RingModConfig {
    pub sample_rate: f32,
    pub mode: ModMode,
    pub waveform: CarrierWaveform,
    pub frequency_hz: f32,
    pub stereo_offset_hz: f32,
    pub lfo_rate_hz: f32,
    pub lfo_depth_hz: f32,
    pub feedback: f32,
    pub mix: f32,
    pub output_gain_linear: f32,
    pub dc_block_hz: f32,
    pub smoothing_ms: f32,
}

impl Default for RingModConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            mode: ModMode::FreqShiftUp,
            waveform: CarrierWaveform::Sine,
            frequency_hz: 120.0,
            stereo_offset_hz: 0.0,
            lfo_rate_hz: 0.0,
            lfo_depth_hz: 0.0,
            feedback: 0.0,
            mix: 1.0,
            output_gain_linear: 1.0,
            dc_block_hz: 20.0,
            smoothing_ms: 5.0,
        }
    }
}

impl RingModConfig {
    pub fn validate(&self) -> Result<(), RingModError> {
        if !self.sample_rate.is_finite()
            || self.sample_rate < 8_000.0
            || self.sample_rate > 384_000.0
        {
            return Err(RingModError::InvalidSampleRate);
        }
        let max_freq = self.sample_rate * 0.45;
        if !self.frequency_hz.is_finite() || self.frequency_hz < 0.0 || self.frequency_hz > max_freq
        {
            return Err(RingModError::InvalidFrequency);
        }
        if !self.stereo_offset_hz.is_finite()
            || self.stereo_offset_hz < -2_000.0
            || self.stereo_offset_hz > 2_000.0
        {
            return Err(RingModError::InvalidStereoOffset);
        }
        if !self.lfo_rate_hz.is_finite() || self.lfo_rate_hz < 0.0 || self.lfo_rate_hz > 40.0 {
            return Err(RingModError::InvalidLfoRate);
        }
        if !self.lfo_depth_hz.is_finite() || self.lfo_depth_hz < 0.0 || self.lfo_depth_hz > 2_000.0
        {
            return Err(RingModError::InvalidLfoDepth);
        }
        if !self.feedback.is_finite() || self.feedback < -0.95 || self.feedback > 0.95 {
            return Err(RingModError::InvalidFeedback);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(RingModError::InvalidMix);
        }
        if !self.output_gain_linear.is_finite()
            || self.output_gain_linear < 0.0
            || self.output_gain_linear > 4.0
        {
            return Err(RingModError::InvalidOutputGain);
        }
        if !self.dc_block_hz.is_finite() || self.dc_block_hz < 5.0 || self.dc_block_hz > 120.0 {
            return Err(RingModError::InvalidDcBlock);
        }
        if !self.smoothing_ms.is_finite() || self.smoothing_ms < 0.0 || self.smoothing_ms > 200.0 {
            return Err(RingModError::InvalidSmoothing);
        }
        Ok(())
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct RingModTelemetry {
    pub left_phase_rad: f32,
    pub right_phase_rad: f32,
    pub active_left_freq_hz: f32,
    pub active_right_freq_hz: f32,
    pub peak_left: f32,
    pub peak_right: f32,
    pub dc_estimate_left: f32,
    pub dc_estimate_right: f32,
    pub processed_frames: u64,
}

#[derive(Copy, Clone, Debug)]
struct AllpassZ2 {
    x1: f64,
    x2: f64,
    y1: f64,
    y2: f64,
}

impl AllpassZ2 {
    fn new() -> Self {
        Self {
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.x2 = 0.0;
        self.y1 = 0.0;
        self.y2 = 0.0;
    }

    fn process(&mut self, input: f64, coeff: f64) -> f64 {
        let out = coeff * (input + self.y2) - self.x2;
        self.x2 = self.x1;
        self.x1 = input;
        self.y2 = self.y1;
        self.y1 = out;
        out
    }
}

#[derive(Copy, Clone, Debug)]
struct HilbertTransformer {
    path_a: [AllpassZ2; 4],
    path_b: [AllpassZ2; 4],
    delay_a: f64,
}

impl HilbertTransformer {
    fn new() -> Self {
        Self {
            path_a: [AllpassZ2::new(); 4],
            path_b: [AllpassZ2::new(); 4],
            delay_a: 0.0,
        }
    }

    fn reset(&mut self) {
        let mut idx = 0usize;
        while idx < 4 {
            self.path_a[idx].reset();
            self.path_b[idx].reset();
            idx += 1;
        }
        self.delay_a = 0.0;
    }

    fn process(&mut self, input: f64) -> (f64, f64) {
        let mut a = input;
        let mut b = input;
        let mut idx = 0usize;
        while idx < 4 {
            a = self.path_a[idx].process(a, HILBERT_COEFF_A[idx]);
            b = self.path_b[idx].process(b, HILBERT_COEFF_B[idx]);
            idx += 1;
        }
        let delayed_a = self.delay_a;
        self.delay_a = a;
        (b, delayed_a)
    }
}

#[derive(Copy, Clone, Debug)]
struct DcBlocker {
    coeff: f64,
    prev_x: f64,
    prev_y: f64,
}

impl DcBlocker {
    fn new(cutoff_hz: f64, sample_rate: f64) -> Self {
        Self {
            coeff: compute_dc_coeff(cutoff_hz, sample_rate),
            prev_x: 0.0,
            prev_y: 0.0,
        }
    }

    fn set_params(&mut self, cutoff_hz: f64, sample_rate: f64) {
        self.coeff = compute_dc_coeff(cutoff_hz, sample_rate);
    }

    fn reset(&mut self) {
        self.prev_x = 0.0;
        self.prev_y = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let y = input - self.prev_x + self.coeff * self.prev_y;
        self.prev_x = input;
        self.prev_y = flush_denormal(y);
        self.prev_y
    }
}

#[derive(Copy, Clone, Debug)]
struct OnePoleSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl OnePoleSmoother {
    fn new(initial: f64, time_ms: f64, sample_rate: f64) -> Self {
        Self {
            current: initial,
            target: initial,
            coeff: compute_smooth_coeff(time_ms, sample_rate),
        }
    }

    fn set_time(&mut self, time_ms: f64, sample_rate: f64) {
        self.coeff = compute_smooth_coeff(time_ms, sample_rate);
    }

    fn set_target(&mut self, target: f64) {
        self.target = target;
    }

    fn snap(&mut self, value: f64) {
        self.current = value;
        self.target = value;
    }

    fn next(&mut self) -> f64 {
        if self.coeff <= 0.0 {
            self.current = self.target;
        } else {
            self.current += self.coeff * (self.target - self.current);
        }
        self.current
    }
}

#[derive(Copy, Clone, Debug)]
pub struct RingModFreqShifter {
    config: RingModConfig,
    inv_sample_rate: f64,
    phase_left: f64,
    phase_right: f64,
    lfo_phase: f64,
    hilbert_left: HilbertTransformer,
    hilbert_right: HilbertTransformer,
    dc_left: DcBlocker,
    dc_right: DcBlocker,
    fb_left: f64,
    fb_right: f64,
    smooth_freq: OnePoleSmoother,
    smooth_offset: OnePoleSmoother,
    smooth_feedback: OnePoleSmoother,
    smooth_mix: OnePoleSmoother,
    smooth_gain: OnePoleSmoother,
    peak_left: f64,
    peak_right: f64,
    dc_est_left: f64,
    dc_est_right: f64,
    active_left_freq: f64,
    active_right_freq: f64,
    processed_frames: u64,
}

impl RingModFreqShifter {
    pub fn new(config: RingModConfig) -> Result<Self, RingModError> {
        config.validate()?;
        let sr = config.sample_rate as f64;
        let smooth_ms = config.smoothing_ms as f64;
        Ok(Self {
            config,
            inv_sample_rate: 1.0 / sr,
            phase_left: 0.0,
            phase_right: 0.0,
            lfo_phase: 0.0,
            hilbert_left: HilbertTransformer::new(),
            hilbert_right: HilbertTransformer::new(),
            dc_left: DcBlocker::new(config.dc_block_hz as f64, sr),
            dc_right: DcBlocker::new(config.dc_block_hz as f64, sr),
            fb_left: 0.0,
            fb_right: 0.0,
            smooth_freq: OnePoleSmoother::new(config.frequency_hz as f64, smooth_ms, sr),
            smooth_offset: OnePoleSmoother::new(config.stereo_offset_hz as f64, smooth_ms, sr),
            smooth_feedback: OnePoleSmoother::new(config.feedback as f64, smooth_ms, sr),
            smooth_mix: OnePoleSmoother::new(config.mix as f64, smooth_ms, sr),
            smooth_gain: OnePoleSmoother::new(config.output_gain_linear as f64, smooth_ms, sr),
            peak_left: 0.0,
            peak_right: 0.0,
            dc_est_left: 0.0,
            dc_est_right: 0.0,
            active_left_freq: config.frequency_hz as f64,
            active_right_freq: config.frequency_hz as f64 + config.stereo_offset_hz as f64,
            processed_frames: 0,
        })
    }

    pub fn config(&self) -> &RingModConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: RingModConfig) -> Result<(), RingModError> {
        config.validate()?;
        let sr = config.sample_rate as f64;
        let smooth_ms = config.smoothing_ms as f64;
        self.inv_sample_rate = 1.0 / sr;
        self.dc_left.set_params(config.dc_block_hz as f64, sr);
        self.dc_right.set_params(config.dc_block_hz as f64, sr);
        self.smooth_freq.set_time(smooth_ms, sr);
        self.smooth_offset.set_time(smooth_ms, sr);
        self.smooth_feedback.set_time(smooth_ms, sr);
        self.smooth_mix.set_time(smooth_ms, sr);
        self.smooth_gain.set_time(smooth_ms, sr);
        self.smooth_freq.set_target(config.frequency_hz as f64);
        self.smooth_offset
            .set_target(config.stereo_offset_hz as f64);
        self.smooth_feedback.set_target(config.feedback as f64);
        self.smooth_mix.set_target(config.mix as f64);
        self.smooth_gain
            .set_target(config.output_gain_linear as f64);
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.phase_left = 0.0;
        self.phase_right = 0.0;
        self.lfo_phase = 0.0;
        self.hilbert_left.reset();
        self.hilbert_right.reset();
        self.dc_left.reset();
        self.dc_right.reset();
        self.fb_left = 0.0;
        self.fb_right = 0.0;
        self.smooth_freq.snap(self.config.frequency_hz as f64);
        self.smooth_offset.snap(self.config.stereo_offset_hz as f64);
        self.smooth_feedback.snap(self.config.feedback as f64);
        self.smooth_mix.snap(self.config.mix as f64);
        self.smooth_gain.snap(self.config.output_gain_linear as f64);
        self.peak_left = 0.0;
        self.peak_right = 0.0;
        self.dc_est_left = 0.0;
        self.dc_est_right = 0.0;
        self.active_left_freq = self.config.frequency_hz as f64;
        self.active_right_freq =
            self.config.frequency_hz as f64 + self.config.stereo_offset_hz as f64;
        self.processed_frames = 0;
    }

    pub fn latency_samples(&self) -> usize {
        match self.config.mode {
            ModMode::RingMod => 0,
            ModMode::FreqShiftUp | ModMode::FreqShiftDown | ModMode::FreqShiftStereoSpread => 1,
        }
    }

    pub fn telemetry(&self) -> RingModTelemetry {
        RingModTelemetry {
            left_phase_rad: self.phase_left as f32,
            right_phase_rad: self.phase_right as f32,
            active_left_freq_hz: self.active_left_freq as f32,
            active_right_freq_hz: self.active_right_freq as f32,
            peak_left: self.peak_left as f32,
            peak_right: self.peak_right as f32,
            dc_estimate_left: self.dc_est_left as f32,
            dc_estimate_right: self.dc_est_right as f32,
            processed_frames: self.processed_frames,
        }
    }

    pub fn process_sample_mono(&mut self, input: f32) -> f32 {
        let (left, _) = self.process_sample_stereo(input, input);
        left
    }

    pub fn process_sample_stereo(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_l = sanitize_f32(left) as f64;
        let dry_r = sanitize_f32(right) as f64;

        let base_freq = self.smooth_freq.next();
        let offset = self.smooth_offset.next();
        let fb = clamp_f64(self.smooth_feedback.next(), -0.95, 0.95);
        let mix = clamp_f64(self.smooth_mix.next(), 0.0, 1.0);
        let gain = clamp_f64(self.smooth_gain.next(), 0.0, 4.0);

        let lfo_mod = if self.config.lfo_rate_hz > 0.0 && self.config.lfo_depth_hz > 0.0 {
            let (s, _) = sin_cos_approx(self.lfo_phase);
            self.lfo_phase = wrap_tau(
                self.lfo_phase + TAU_F64 * (self.config.lfo_rate_hz as f64) * self.inv_sample_rate,
            );
            s * (self.config.lfo_depth_hz as f64)
        } else {
            0.0
        };

        let nyq_limit = (self.config.sample_rate as f64) * 0.48;
        let freq_l = clamp_f64(base_freq + lfo_mod, -nyq_limit, nyq_limit);
        let freq_r = clamp_f64(base_freq + offset + lfo_mod, -nyq_limit, nyq_limit);
        self.active_left_freq = freq_l;
        self.active_right_freq = freq_r;

        let (cos_l, sin_l) = carrier_quadrature(self.phase_left, self.config.waveform);
        let (cos_r, sin_r) = carrier_quadrature(self.phase_right, self.config.waveform);

        self.phase_left = wrap_tau(self.phase_left + TAU_F64 * freq_l * self.inv_sample_rate);
        self.phase_right = wrap_tau(self.phase_right + TAU_F64 * freq_r * self.inv_sample_rate);

        let in_l = dry_l + soft_clip(self.fb_left * fb);
        let in_r = dry_r + soft_clip(self.fb_right * fb);

        let (raw_l, raw_r) = match self.config.mode {
            ModMode::RingMod => (in_l * cos_l, in_r * cos_r),
            ModMode::FreqShiftUp => {
                let (il, ql) = self.hilbert_left.process(in_l);
                let (ir, qr) = self.hilbert_right.process(in_r);
                (il * cos_l - ql * sin_l, ir * cos_r - qr * sin_r)
            }
            ModMode::FreqShiftDown => {
                let (il, ql) = self.hilbert_left.process(in_l);
                let (ir, qr) = self.hilbert_right.process(in_r);
                (il * cos_l + ql * sin_l, ir * cos_r + qr * sin_r)
            }
            ModMode::FreqShiftStereoSpread => {
                let (il, ql) = self.hilbert_left.process(in_l);
                let (ir, qr) = self.hilbert_right.process(in_r);
                (il * cos_l - ql * sin_l, ir * cos_r + qr * sin_r)
            }
        };

        let wet_l = self.dc_left.process(raw_l);
        let wet_r = self.dc_right.process(raw_r);

        self.fb_left = soft_clip(wet_l);
        self.fb_right = soft_clip(wet_r);

        let out_l = (dry_l * (1.0 - mix) + wet_l * mix) * gain;
        let out_r = (dry_r * (1.0 - mix) + wet_r * mix) * gain;

        let out_l_clean = flush_denormal(out_l);
        let out_r_clean = flush_denormal(out_r);

        let abs_l = out_l_clean.abs();
        let abs_r = out_r_clean.abs();
        if abs_l > self.peak_left {
            self.peak_left = abs_l;
        }
        if abs_r > self.peak_right {
            self.peak_right = abs_r;
        }
        self.dc_est_left += 0.001 * (out_l_clean - self.dc_est_left);
        self.dc_est_right += 0.001 * (out_r_clean - self.dc_est_right);
        self.processed_frames = self.processed_frames.saturating_add(1);

        (out_l_clean as f32, out_r_clean as f32)
    }

    pub fn process_block_mono(&mut self, buffer: &mut [f32]) {
        let mut idx = 0usize;
        while idx < buffer.len() {
            buffer[idx] = self.process_sample_mono(buffer[idx]);
            idx += 1;
        }
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), RingModError> {
        if left.len() != right.len() {
            return Err(RingModError::ChannelLengthMismatch);
        }
        let mut idx = 0usize;
        while idx < left.len() {
            let (ol, or) = self.process_sample_stereo(left[idx], right[idx]);
            left[idx] = ol;
            right[idx] = or;
            idx += 1;
        }
        Ok(())
    }
}

fn sanitize_f32(x: f32) -> f32 {
    if x.is_finite() { x } else { 0.0 }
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

fn flush_denormal(x: f64) -> f64 {
    if !x.is_finite() || x.abs() < 1.0e-30 {
        0.0
    } else {
        x
    }
}

fn soft_clip(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x > 3.0 {
        1.0
    } else if x < -3.0 {
        -1.0
    } else {
        let x2 = x * x;
        x * (27.0 + x2) / (27.0 + 9.0 * x2)
    }
}

fn exp_neg_approx(x: f64) -> f64 {
    let clamped = clamp_f64(x, 0.0, 20.0);
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1usize;
    let scaled = clamped / 8.0;
    while n <= 10 {
        term *= -scaled / (n as f64);
        sum += term;
        n += 1;
    }
    let s2 = sum * sum;
    let s4 = s2 * s2;
    clamp_f64(s4 * s4, 0.0, 1.0)
}

fn compute_dc_coeff(cutoff_hz: f64, sample_rate: f64) -> f64 {
    let omega = TAU_F64 * cutoff_hz / sample_rate;
    clamp_f64(exp_neg_approx(omega), 0.9, 0.999_9)
}

fn compute_smooth_coeff(time_ms: f64, sample_rate: f64) -> f64 {
    if time_ms <= 0.0 {
        return 0.0;
    }
    let tau_s = time_ms * 0.001;
    let x = 1.0 / (tau_s * sample_rate);
    clamp_f64(1.0 - exp_neg_approx(x), 0.0, 1.0)
}

fn wrap_tau(phase: f64) -> f64 {
    let mut p = phase % TAU_F64;
    if p < 0.0 {
        p += TAU_F64;
    }
    p
}

fn wrap_pi(phase: f64) -> f64 {
    let mut p = phase % TAU_F64;
    if p > PI_F64 {
        p -= TAU_F64;
    } else if p < -PI_F64 {
        p += TAU_F64;
    }
    p
}

fn sin_cos_approx(phase: f64) -> (f64, f64) {
    let mut x = wrap_pi(phase);
    let mut neg_sin = false;
    let mut neg_cos = false;

    if x > HALF_PI_F64 {
        x = PI_F64 - x;
        neg_cos = true;
    } else if x < -HALF_PI_F64 {
        x = -PI_F64 - x;
        neg_cos = true;
    }

    let swap = if x.abs() > QUARTER_PI_F64 {
        if x > 0.0 {
            x = HALF_PI_F64 - x;
        } else {
            x = -HALF_PI_F64 - x;
            neg_sin = true;
            neg_cos = !neg_cos;
        }
        true
    } else {
        false
    };

    let x2 = x * x;
    let s =
        x * (1.0 - x2 * (1.0 / 6.0 - x2 * (1.0 / 120.0 - x2 * (1.0 / 5_040.0 - x2 / 362_880.0))));
    let c = 1.0 - x2 * (0.5 - x2 * (1.0 / 24.0 - x2 * (1.0 / 720.0 - x2 * (1.0 / 40_320.0))));

    let (mut sin_v, mut cos_v) = if swap { (c, s) } else { (s, c) };
    if neg_sin {
        sin_v = -sin_v;
    }
    if neg_cos {
        cos_v = -cos_v;
    }
    (sin_v, cos_v)
}

fn carrier_quadrature(phase: f64, waveform: CarrierWaveform) -> (f64, f64) {
    match waveform {
        CarrierWaveform::Sine => {
            let (s, c) = sin_cos_approx(phase);
            (c, s)
        }
        CarrierWaveform::Triangle => (triangle_wave(phase + HALF_PI_F64), triangle_wave(phase)),
        CarrierWaveform::Saw => (saw_wave(phase + HALF_PI_F64), saw_wave(phase)),
        CarrierWaveform::SquareSoft => (
            soft_square_wave(phase + HALF_PI_F64),
            soft_square_wave(phase),
        ),
    }
}

fn triangle_wave(phase: f64) -> f64 {
    let u = wrap_tau(phase) / TAU_F64;
    if u < 0.25 {
        4.0 * u
    } else if u < 0.75 {
        2.0 - 4.0 * u
    } else {
        4.0 * u - 4.0
    }
}

fn saw_wave(phase: f64) -> f64 {
    let u = wrap_tau(phase) / TAU_F64;
    2.0 * u - 1.0
}

fn soft_square_wave(phase: f64) -> f64 {
    let (s, _) = sin_cos_approx(phase);
    soft_clip(s * 3.0)
}
