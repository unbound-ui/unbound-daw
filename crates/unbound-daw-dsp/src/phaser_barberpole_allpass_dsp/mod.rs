use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_RATE_HZ: f64 = 0.01;
const MAX_RATE_HZ: f64 = 20.0;
const MAX_FEEDBACK_ABS: f64 = 0.95;
const MIN_DRIVE: f64 = 0.5;
const MAX_DRIVE: f64 = 6.0;
const MAX_STAGES: usize = 12;
const VOICE_COUNT: usize = 4;
const CHANNEL_COUNT: usize = 2;
const DENORMAL_THRESHOLD: f64 = 1.0e-30;
const DC_BLOCK_CUTOFF_HZ: f64 = 18.0;
const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const LN_2: f64 = core::f64::consts::LN_2;
const INV_LN_2: f64 = 1.4426950408889634;

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum PhaserBarberpoleError {
    InvalidSampleRate,
    InvalidSweepRange,
    InvalidRateHz,
    InvalidDepth,
    InvalidFeedback,
    InvalidFeedbackDampingHz,
    InvalidStereoPhaseOffset,
    InvalidMix,
    InvalidDrive,
    InvalidChannelLayout,
    NonFiniteOutput,
}

impl PhaserBarberpoleError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidSweepRange => {
                "扫频频率范围无效：最低频率须大于 0，最高频率须大于最低频率且小于奈奎斯特频率"
            }
            Self::InvalidRateHz => "扫频速率必须为有限值且位于 0.01 Hz 至 20.0 Hz 之间",
            Self::InvalidDepth => "调制深度必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidFeedback => "反馈系数必须为有限值且位于 -0.95 至 0.95 之间",
            Self::InvalidFeedbackDampingHz => "反馈阻尼截止频率必须为有限正数且小于奈奎斯特频率",
            Self::InvalidStereoPhaseOffset => {
                "立体声正交相位偏移必须为有限值且位于 0.0 至 1.0 之间"
            }
            Self::InvalidMix => "干湿比必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidDrive => "饱和驱动系数必须为有限值且位于 0.5 至 6.0 之间",
            Self::InvalidChannelLayout => "立体声处理缓冲区的左右声道长度必须一致",
            Self::NonFiniteOutput => "输出缓冲区检测到非有限数值",
        }
    }
}

impl fmt::Display for PhaserBarberpoleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl core::error::Error for PhaserBarberpoleError {}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum AllpassStageCount {
    Four,
    Six,
    Eight,
    Twelve,
}

impl AllpassStageCount {
    pub fn stages(self) -> usize {
        match self {
            Self::Four => 4,
            Self::Six => 6,
            Self::Eight => 8,
            Self::Twelve => 12,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Four => "4 级全通",
            Self::Six => "6 级全通",
            Self::Eight => "8 级全通",
            Self::Twelve => "12 级全通",
        }
    }
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum SweepDirection {
    Ascending,
    Descending,
    BipolarTriangle,
}

impl SweepDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Ascending => "上行循环扫频",
            Self::Descending => "下行循环扫频",
            Self::BipolarTriangle => "双向往复扫频",
        }
    }
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum FeedbackPolarity {
    Positive,
    Negative,
}

impl FeedbackPolarity {
    pub fn sign(self) -> f64 {
        match self {
            Self::Positive => 1.0,
            Self::Negative => -1.0,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Positive => "正相位反馈",
            Self::Negative => "反相位反馈",
        }
    }
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum ChannelSide {
    Left,
    Right,
}

impl ChannelSide {
    fn index(self) -> usize {
        match self {
            Self::Left => 0,
            Self::Right => 1,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct BarberpolePhaserConfig {
    pub sample_rate_hz: f64,
    pub stage_count: AllpassStageCount,
    pub min_freq_hz: f64,
    pub max_freq_hz: f64,
    pub rate_hz: f64,
    pub depth: f64,
    pub direction: SweepDirection,
    pub feedback: f64,
    pub feedback_polarity: FeedbackPolarity,
    pub feedback_damping_hz: f64,
    pub stereo_quadrature_offset: f64,
    pub drive: f64,
    pub mix: f64,
    pub bypass: bool,
}

impl Default for BarberpolePhaserConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            stage_count: AllpassStageCount::Eight,
            min_freq_hz: 180.0,
            max_freq_hz: 3_600.0,
            rate_hz: 0.35,
            depth: 0.90,
            direction: SweepDirection::Ascending,
            feedback: 0.62,
            feedback_polarity: FeedbackPolarity::Positive,
            feedback_damping_hz: 4_200.0,
            stereo_quadrature_offset: 0.25,
            drive: 1.15,
            mix: 0.55,
            bypass: false,
        }
    }
}

impl BarberpolePhaserConfig {
    pub fn validate(&self) -> Result<(), PhaserBarberpoleError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(PhaserBarberpoleError::InvalidSampleRate);
        }
        let nyquist = 0.5 * self.sample_rate_hz;
        if !self.min_freq_hz.is_finite()
            || !self.max_freq_hz.is_finite()
            || self.min_freq_hz <= 0.0
            || self.max_freq_hz <= self.min_freq_hz
            || self.max_freq_hz >= nyquist * 0.95
        {
            return Err(PhaserBarberpoleError::InvalidSweepRange);
        }
        if !self.rate_hz.is_finite() || self.rate_hz < MIN_RATE_HZ || self.rate_hz > MAX_RATE_HZ {
            return Err(PhaserBarberpoleError::InvalidRateHz);
        }
        if !self.depth.is_finite() || self.depth < 0.0 || self.depth > 1.0 {
            return Err(PhaserBarberpoleError::InvalidDepth);
        }
        if !self.feedback.is_finite() || self.feedback.abs() > MAX_FEEDBACK_ABS {
            return Err(PhaserBarberpoleError::InvalidFeedback);
        }
        if !self.feedback_damping_hz.is_finite()
            || self.feedback_damping_hz <= 0.0
            || self.feedback_damping_hz >= nyquist * 0.98
        {
            return Err(PhaserBarberpoleError::InvalidFeedbackDampingHz);
        }
        if !self.stereo_quadrature_offset.is_finite()
            || self.stereo_quadrature_offset < 0.0
            || self.stereo_quadrature_offset > 1.0
        {
            return Err(PhaserBarberpoleError::InvalidStereoPhaseOffset);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(PhaserBarberpoleError::InvalidMix);
        }
        if !self.drive.is_finite() || self.drive < MIN_DRIVE || self.drive > MAX_DRIVE {
            return Err(PhaserBarberpoleError::InvalidDrive);
        }
        Ok(())
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct BarberpoleVoiceTelemetry {
    pub master_phase: f64,
    pub left_voice_freqs_hz: [f64; VOICE_COUNT],
    pub right_voice_freqs_hz: [f64; VOICE_COUNT],
    pub left_voice_weights: [f64; VOICE_COUNT],
    pub right_voice_weights: [f64; VOICE_COUNT],
    pub last_feedback_abs: f64,
    pub last_peak_abs: f64,
    pub clamped_events: u64,
    pub processed_frames: u64,
}

#[derive(Copy, Clone, Debug, PartialEq)]
struct FirstOrderAllpass {
    x1: f64,
    y1: f64,
}

impl FirstOrderAllpass {
    fn new() -> Self {
        Self { x1: 0.0, y1: 0.0 }
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }

    fn process_sample(&mut self, x: f64, coeff: f64) -> f64 {
        let y = coeff * x + self.x1 - coeff * self.y1;
        let clean_x = flush_denormal(x);
        let clean_y = flush_denormal(sanitize_sample(y));
        self.x1 = clean_x;
        self.y1 = clean_y;
        clean_y
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
struct AllpassCascadeBank {
    stages: [FirstOrderAllpass; MAX_STAGES],
}

impl AllpassCascadeBank {
    fn new() -> Self {
        Self {
            stages: [FirstOrderAllpass::new(); MAX_STAGES],
        }
    }

    fn reset(&mut self) {
        for stage in &mut self.stages {
            stage.reset();
        }
    }

    fn process_sample(&mut self, input: f64, active_stages: usize, coeff: f64) -> f64 {
        let count = active_stages.min(MAX_STAGES);
        let mut sig = input;
        for stage in &mut self.stages[..count] {
            sig = stage.process_sample(sig, coeff);
        }
        sig
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
struct OnePoleDampingFilter {
    coeff: f64,
    z1: f64,
}

impl OnePoleDampingFilter {
    fn new(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let mut filter = Self {
            coeff: 0.0,
            z1: 0.0,
        };
        filter.update(cutoff_hz, sample_rate_hz);
        filter
    }

    fn update(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        let ratio = clamp_f64(cutoff_hz / sample_rate_hz, 1.0e-5, 0.49);
        let omega = TAU * ratio;
        self.coeff = clamp_f64(exp_approx(-omega), 0.0, 0.9999);
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
    }

    fn process_sample(&mut self, x: f64) -> f64 {
        let y = (1.0 - self.coeff) * x + self.coeff * self.z1;
        let clean = flush_denormal(sanitize_sample(y));
        self.z1 = clean;
        clean
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
struct DcBlocker {
    pole: f64,
    x1: f64,
    y1: f64,
}

impl DcBlocker {
    fn new(sample_rate_hz: f64) -> Self {
        let mut blocker = Self {
            pole: 0.995,
            x1: 0.0,
            y1: 0.0,
        };
        blocker.update(sample_rate_hz);
        blocker
    }

    fn update(&mut self, sample_rate_hz: f64) {
        let omega = TAU * clamp_f64(DC_BLOCK_CUTOFF_HZ / sample_rate_hz, 1.0e-5, 0.1);
        self.pole = clamp_f64(1.0 - omega, 0.9, 0.9998);
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }

    fn process_sample(&mut self, x: f64) -> f64 {
        let y = x - self.x1 + self.pole * self.y1;
        self.x1 = flush_denormal(x);
        self.y1 = flush_denormal(sanitize_sample(y));
        self.y1
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PhaserBarberpoleAllpassDsp {
    config: BarberpolePhaserConfig,
    master_phase: f64,
    banks: [[AllpassCascadeBank; VOICE_COUNT]; CHANNEL_COUNT],
    feedback_state: [f64; CHANNEL_COUNT],
    damping_filters: [OnePoleDampingFilter; CHANNEL_COUNT],
    dc_blockers: [DcBlocker; CHANNEL_COUNT],
    last_voice_freqs_hz: [[f64; VOICE_COUNT]; CHANNEL_COUNT],
    last_voice_weights: [[f64; VOICE_COUNT]; CHANNEL_COUNT],
    last_feedback_abs: f64,
    last_peak_abs: f64,
    clamped_events: u64,
    processed_frames: u64,
}

impl PhaserBarberpoleAllpassDsp {
    pub fn new(config: BarberpolePhaserConfig) -> Result<Self, PhaserBarberpoleError> {
        config.validate()?;
        let damping_left =
            OnePoleDampingFilter::new(config.feedback_damping_hz, config.sample_rate_hz);
        let damping_right = damping_left;
        let dc_left = DcBlocker::new(config.sample_rate_hz);
        let dc_right = dc_left;
        let mut instance = Self {
            config,
            master_phase: 0.0,
            banks: [[AllpassCascadeBank::new(); VOICE_COUNT]; CHANNEL_COUNT],
            feedback_state: [0.0; CHANNEL_COUNT],
            damping_filters: [damping_left, damping_right],
            dc_blockers: [dc_left, dc_right],
            last_voice_freqs_hz: [[config.min_freq_hz; VOICE_COUNT]; CHANNEL_COUNT],
            last_voice_weights: [[0.25; VOICE_COUNT]; CHANNEL_COUNT],
            last_feedback_abs: 0.0,
            last_peak_abs: 0.0,
            clamped_events: 0,
            processed_frames: 0,
        };
        instance.refresh_voice_telemetry();
        Ok(instance)
    }

    pub fn config(&self) -> &BarberpolePhaserConfig {
        &self.config
    }

    pub fn set_config(
        &mut self,
        config: BarberpolePhaserConfig,
    ) -> Result<(), PhaserBarberpoleError> {
        config.validate()?;
        self.config = config;
        for filter in &mut self.damping_filters {
            filter.update(config.feedback_damping_hz, config.sample_rate_hz);
        }
        for blocker in &mut self.dc_blockers {
            blocker.update(config.sample_rate_hz);
        }
        self.refresh_voice_telemetry();
        Ok(())
    }

    pub fn reset(&mut self) {
        self.master_phase = 0.0;
        for channel_banks in &mut self.banks {
            for bank in channel_banks {
                bank.reset();
            }
        }
        self.feedback_state = [0.0; CHANNEL_COUNT];
        for filter in &mut self.damping_filters {
            filter.reset();
        }
        for blocker in &mut self.dc_blockers {
            blocker.reset();
        }
        self.last_feedback_abs = 0.0;
        self.last_peak_abs = 0.0;
        self.clamped_events = 0;
        self.processed_frames = 0;
        self.refresh_voice_telemetry();
    }

    pub fn process_frame(&mut self, left: f64, right: f64) -> (f64, f64) {
        let dry_l = sanitize_sample(left);
        let dry_r = sanitize_sample(right);
        if dry_l != left || dry_r != right {
            self.clamped_events = self.clamped_events.saturating_add(1);
        }
        if self.config.bypass {
            self.processed_frames = self.processed_frames.saturating_add(1);
            let peak = dry_l.abs().max(dry_r.abs());
            self.last_peak_abs = peak;
            return (dry_l, dry_r);
        }

        let phase_l = self.master_phase;
        let phase_r = self.right_base_phase();

        let out_l = self.process_channel(0, dry_l, phase_l);
        let out_r = self.process_channel(1, dry_r, phase_r);

        let phase_inc = self.config.rate_hz / self.config.sample_rate_hz;
        self.master_phase = wrap_unit_phase(self.master_phase + phase_inc);

        self.last_peak_abs = out_l.abs().max(out_r.abs());
        self.last_feedback_abs = self.feedback_state[0]
            .abs()
            .max(self.feedback_state[1].abs());
        self.processed_frames = self.processed_frames.saturating_add(1);

        (out_l, out_r)
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), PhaserBarberpoleError> {
        if left.len() != right.len() {
            return Err(PhaserBarberpoleError::InvalidChannelLayout);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_frame(*l, *r);
            if !out_l.is_finite() || !out_r.is_finite() {
                return Err(PhaserBarberpoleError::NonFiniteOutput);
            }
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn process_mono_block(&mut self, samples: &mut [f64]) {
        for s in samples.iter_mut() {
            let (out_l, _) = self.process_frame(*s, *s);
            *s = out_l;
        }
    }

    pub fn telemetry(&self) -> BarberpoleVoiceTelemetry {
        BarberpoleVoiceTelemetry {
            master_phase: self.master_phase,
            left_voice_freqs_hz: self.last_voice_freqs_hz[0],
            right_voice_freqs_hz: self.last_voice_freqs_hz[1],
            left_voice_weights: self.last_voice_weights[0],
            right_voice_weights: self.last_voice_weights[1],
            last_feedback_abs: self.last_feedback_abs,
            last_peak_abs: self.last_peak_abs,
            clamped_events: self.clamped_events,
            processed_frames: self.processed_frames,
        }
    }

    pub fn channel_voice_states(
        &self,
        side: ChannelSide,
    ) -> ([f64; VOICE_COUNT], [f64; VOICE_COUNT]) {
        let idx = side.index();
        (self.last_voice_freqs_hz[idx], self.last_voice_weights[idx])
    }

    fn right_base_phase(&self) -> f64 {
        let offset = self.config.stereo_quadrature_offset / (VOICE_COUNT as f64);
        wrap_unit_phase(self.master_phase + offset)
    }

    fn process_channel(&mut self, ch: usize, dry: f64, base_phase: f64) -> f64 {
        let fb_sign = self.config.feedback_polarity.sign();
        let fb_in = self.feedback_state[ch] * self.config.feedback * fb_sign;
        let damped_fb = self.damping_filters[ch].process_sample(fb_in);
        let blocked_fb = self.dc_blockers[ch].process_sample(damped_fb);
        let driven_in = soft_clip_tanh((dry + blocked_fb) * self.config.drive) / self.config.drive;

        let active_stages = self.config.stage_count.stages();
        let mut wet_sum = 0.0;
        let mut weight_sum = 0.0;

        for v in 0..VOICE_COUNT {
            let stagger = (v as f64) / (VOICE_COUNT as f64);
            let raw_phase = wrap_unit_phase(base_phase + stagger);
            let sweep_pos = map_sweep_position(raw_phase, self.config.direction, self.config.depth);
            let freq_hz =
                log_sweep_freq(self.config.min_freq_hz, self.config.max_freq_hz, sweep_pos);
            let weight = raised_cosine_window(raw_phase);
            let coeff = allpass_coeff(freq_hz, self.config.sample_rate_hz);
            let voice_out = self.banks[ch][v].process_sample(driven_in, active_stages, coeff);

            self.last_voice_freqs_hz[ch][v] = freq_hz;
            self.last_voice_weights[ch][v] = weight;

            wet_sum += voice_out * weight;
            weight_sum += weight;
        }

        let norm_wet = if weight_sum > 1.0e-12 {
            wet_sum / weight_sum
        } else {
            0.0
        };

        let bounded_fb = soft_clip_tanh(norm_wet);
        if (norm_wet - bounded_fb).abs() > 1.0e-2 {
            self.clamped_events = self.clamped_events.saturating_add(1);
        }
        self.feedback_state[ch] = flush_denormal(sanitize_sample(bounded_fb));

        let mixed = dry * (1.0 - self.config.mix) + norm_wet * self.config.mix;
        let clean = sanitize_sample(mixed);
        if clean != mixed {
            self.clamped_events = self.clamped_events.saturating_add(1);
        }
        flush_denormal(clean)
    }

    fn refresh_voice_telemetry(&mut self) {
        let phases = [self.master_phase, self.right_base_phase()];
        for (ch, base_phase) in phases.iter().enumerate() {
            for v in 0..VOICE_COUNT {
                let stagger = (v as f64) / (VOICE_COUNT as f64);
                let raw_phase = wrap_unit_phase(*base_phase + stagger);
                let sweep_pos =
                    map_sweep_position(raw_phase, self.config.direction, self.config.depth);
                let freq_hz =
                    log_sweep_freq(self.config.min_freq_hz, self.config.max_freq_hz, sweep_pos);
                let weight = raised_cosine_window(raw_phase);
                self.last_voice_freqs_hz[ch][v] = freq_hz;
                self.last_voice_weights[ch][v] = weight;
            }
        }
    }
}

fn map_sweep_position(raw_phase: f64, direction: SweepDirection, depth: f64) -> f64 {
    let base = match direction {
        SweepDirection::Ascending => raw_phase,
        SweepDirection::Descending => 1.0 - raw_phase,
        SweepDirection::BipolarTriangle => {
            if raw_phase < 0.5 {
                raw_phase * 2.0
            } else {
                (1.0 - raw_phase) * 2.0
            }
        }
    };
    let centered = 0.5 + (base - 0.5) * depth;
    clamp_f64(centered, 0.0, 1.0)
}

fn log_sweep_freq(min_hz: f64, max_hz: f64, pos: f64) -> f64 {
    let log_min = ln_pos(min_hz);
    let log_max = ln_pos(max_hz);
    let span = log_max - log_min;
    exp_approx(log_min + span * clamp_f64(pos, 0.0, 1.0))
}

fn raised_cosine_window(phase: f64) -> f64 {
    0.5 * (1.0 - cos_two_pi(phase))
}

fn allpass_coeff(freq_hz: f64, sample_rate_hz: f64) -> f64 {
    let ratio = clamp_f64(freq_hz / sample_rate_hz, 1.0e-5, 0.48);
    let rad = PI * ratio;
    let t_val = tan_approx(rad);
    clamp_f64((1.0 - t_val) / (1.0 + t_val), -0.9999, 0.9999)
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
    if x.abs() < DENORMAL_THRESHOLD { 0.0 } else { x }
}

fn sanitize_sample(x: f64) -> f64 {
    if x.is_finite() {
        flush_denormal(clamp_f64(x, -8.0, 8.0))
    } else {
        0.0
    }
}

fn wrap_unit_phase(p: f64) -> f64 {
    if !p.is_finite() {
        return 0.0;
    }
    let frac = p - floor_f64(p);
    if frac >= 1.0 || frac < 0.0 { 0.0 } else { frac }
}

fn floor_f64(x: f64) -> f64 {
    let trunc = x as i64 as f64;
    if x < trunc { trunc - 1.0 } else { trunc }
}

fn sin_two_pi(phase: f64) -> f64 {
    let p = wrap_unit_phase(phase);
    let (sign, q) = if p < 0.25 {
        (1.0, p)
    } else if p < 0.5 {
        (1.0, 0.5 - p)
    } else if p < 0.75 {
        (-1.0, p - 0.5)
    } else {
        (-1.0, 1.0 - p)
    };
    let x = q * TAU;
    let x2 = x * x;
    let poly = x * (1.0 - x2 * (1.0 / 6.0 - x2 * (1.0 / 120.0 - x2 * (1.0 / 5040.0))));
    sign * poly
}

fn cos_two_pi(phase: f64) -> f64 {
    sin_two_pi(phase + 0.25)
}

fn tan_approx(rad: f64) -> f64 {
    let clamped = clamp_f64(rad, -PI * 0.485, PI * 0.485);
    let phase = clamped / TAU;
    let s = sin_two_pi(phase);
    let c = cos_two_pi(phase);
    if c.abs() < 1.0e-6 {
        if s >= 0.0 { 1.0e6 } else { -1.0e6 }
    } else {
        s / c
    }
}

fn ln_pos(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -30.0;
    }
    let bits = x.to_bits();
    let exp_bits = ((bits >> 52) & 0x7ff) as i32;
    let mant_bits = bits & 0x000f_ffff_ffff_ffff;
    let exp_unbiased = exp_bits - 1023;
    let norm_bits = (1023u64 << 52) | mant_bits;
    let m = f64::from_bits(norm_bits);
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let series =
        y * (1.0 + y2 * (1.0 / 3.0 + y2 * (1.0 / 5.0 + y2 * (1.0 / 7.0 + y2 * (1.0 / 9.0)))));
    (exp_unbiased as f64) * LN_2 + 2.0 * series
}

fn exp_approx(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let clamped = clamp_f64(x, -60.0, 60.0);
    let k_f = floor_f64(clamped * INV_LN_2 + 0.5);
    let k = k_f as i32;
    let r = clamped - k_f * LN_2;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r3 * r;
    let r5 = r4 * r;
    let poly = 1.0 + r + 0.5 * r2 + r3 / 6.0 + r4 / 24.0 + r5 / 120.0;
    let exp_bits = ((k + 1023) as u64) << 52;
    let scale = f64::from_bits(exp_bits);
    poly * scale
}

fn soft_clip_tanh(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x > 10.0 {
        return 1.0;
    }
    if x < -10.0 {
        return -1.0;
    }
    let e2 = exp_approx(2.0 * x);
    (e2 - 1.0) / (e2 + 1.0)
}

#[cfg(test)]
mod tests;
