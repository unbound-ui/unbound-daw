use core::error::Error;
use core::f64::consts::PI;
use core::fmt;

pub const MAX_CHANNELS: usize = 8;
pub const MAX_SUBSONIC_STAGES: usize = 4;
pub const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
pub const MIN_DC_CUTOFF_HZ: f64 = 1.0;
pub const MAX_DC_CUTOFF_HZ: f64 = 40.0;
pub const MIN_SUBSONIC_CUTOFF_HZ: f64 = 10.0;
pub const MAX_SUBSONIC_CUTOFF_HZ: f64 = 120.0;
pub const MIN_SUBSONIC_Q_SCALE: f64 = 0.25;
pub const MAX_SUBSONIC_Q_SCALE: f64 = 2.0;
pub const MAX_SMOOTHING_MS: f64 = 500.0;
pub const DEFAULT_DC_CUTOFF_HZ: f64 = 5.0;
pub const DEFAULT_SUBSONIC_CUTOFF_HZ: f64 = 20.0;
pub const DEFAULT_SMOOTHING_MS: f64 = 10.0;
pub const DEFAULT_DC_ALERT_THRESHOLD: f64 = 0.02;
pub const DEFAULT_OUTPUT_CEILING: f64 = 16.0;
pub const DENORMAL_THRESHOLD_F64: f64 = 1.0e-30;
pub const DENORMAL_THRESHOLD_F32: f32 = 1.0e-20;
const DC_ESTIMATE_TAU_SEC: f64 = 0.5;
const NYQUIST_CUTOFF_RATIO: f64 = 0.45;
const SIMD_CHUNK_WIDTH: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcSubsonicError {
    InvalidSampleRate,
    InvalidChannelCount,
    InvalidDcCutoff,
    InvalidSubsonicCutoff,
    InvalidSubsonicQScale,
    InvalidSmoothingMs,
    InvalidDcAlertThreshold,
    InvalidOutputCeiling,
    InvalidChannelIndex,
    BufferLengthMismatch,
    BufferChannelCountMismatch,
}

impl DcSubsonicError {
    pub const fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效：必须为有限值且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidChannelCount => "声道数无效：必须位于 1 至 8 之间",
            Self::InvalidDcCutoff => "直流消除截止频率无效：必须为有限值且位于 1 Hz 至 40 Hz 之间",
            Self::InvalidSubsonicCutoff => {
                "次低音高通截止频率无效：必须为有限值、位于 10 Hz 至 120 Hz 之间且低于奈奎斯特频率的 0.45 倍"
            }
            Self::InvalidSubsonicQScale => {
                "次低音滤波器品质因数缩放无效：必须为有限值且位于 0.25 至 2.0 之间"
            }
            Self::InvalidSmoothingMs => "参数平滑时间无效：必须为有限值且位于 0 ms 至 500 ms 之间",
            Self::InvalidDcAlertThreshold => {
                "直流偏移告警阈值无效：必须为有限值且位于 0.0 至 1.0 之间"
            }
            Self::InvalidOutputCeiling => "输出安全限幅上限无效：必须为有限值且大于 0.0",
            Self::InvalidChannelIndex => "声道索引越界：超出当前配置的声道数",
            Self::BufferLengthMismatch => {
                "缓冲区长度不匹配：输入与输出长度不一致或不是声道数的整数倍"
            }
            Self::BufferChannelCountMismatch => "缓冲区声道数量与处理器配置的声道数不一致",
        }
    }
}

impl fmt::Display for DcSubsonicError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for DcSubsonicError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DcBlockerTopology {
    Bypass,
    #[default]
    OnePoleStandard,
    OnePoleMatched,
    BiquadHighPass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SubsonicSlope {
    Bypass,
    Db6PerOct,
    #[default]
    Db12PerOct,
    Db18PerOct,
    Db24PerOct,
    Db36PerOct,
    Db48PerOct,
}

impl SubsonicSlope {
    pub const fn stage_count(self) -> usize {
        match self {
            Self::Bypass => 0,
            Self::Db6PerOct | Self::Db12PerOct => 1,
            Self::Db18PerOct | Self::Db24PerOct => 2,
            Self::Db36PerOct => 3,
            Self::Db48PerOct => 4,
        }
    }

    pub const fn order(self) -> usize {
        match self {
            Self::Bypass => 0,
            Self::Db6PerOct => 1,
            Self::Db12PerOct => 2,
            Self::Db18PerOct => 3,
            Self::Db24PerOct => 4,
            Self::Db36PerOct => 6,
            Self::Db48PerOct => 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DcSubsonicConfig {
    pub sample_rate_hz: f64,
    pub channels: usize,
    pub dc_topology: DcBlockerTopology,
    pub dc_cutoff_hz: f64,
    pub subsonic_slope: SubsonicSlope,
    pub subsonic_cutoff_hz: f64,
    pub subsonic_q_scale: f64,
    pub smoothing_ms: f64,
    pub bypass: bool,
    pub wet_mix: f64,
    pub dc_alert_threshold: f64,
    pub output_ceiling: f64,
}

impl DcSubsonicConfig {
    pub fn default_for_sample_rate(
        sample_rate_hz: f64,
        channels: usize,
    ) -> Result<Self, DcSubsonicError> {
        let cfg = Self {
            sample_rate_hz,
            channels,
            dc_topology: DcBlockerTopology::OnePoleMatched,
            dc_cutoff_hz: DEFAULT_DC_CUTOFF_HZ,
            subsonic_slope: SubsonicSlope::Db12PerOct,
            subsonic_cutoff_hz: DEFAULT_SUBSONIC_CUTOFF_HZ,
            subsonic_q_scale: 1.0,
            smoothing_ms: DEFAULT_SMOOTHING_MS,
            bypass: false,
            wet_mix: 1.0,
            dc_alert_threshold: DEFAULT_DC_ALERT_THRESHOLD,
            output_ceiling: DEFAULT_OUTPUT_CEILING,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn input_console_default(
        sample_rate_hz: f64,
        channels: usize,
    ) -> Result<Self, DcSubsonicError> {
        Self::default_for_sample_rate(sample_rate_hz, channels)
    }

    pub fn vinyl_rumble_guard(
        sample_rate_hz: f64,
        channels: usize,
    ) -> Result<Self, DcSubsonicError> {
        let cfg = Self {
            sample_rate_hz,
            channels,
            dc_topology: DcBlockerTopology::OnePoleMatched,
            dc_cutoff_hz: 6.0,
            subsonic_slope: SubsonicSlope::Db24PerOct,
            subsonic_cutoff_hz: 28.0,
            subsonic_q_scale: 1.0,
            smoothing_ms: DEFAULT_SMOOTHING_MS,
            bypass: false,
            wet_mix: 1.0,
            dc_alert_threshold: 0.015,
            output_ceiling: DEFAULT_OUTPUT_CEILING,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn subwoofer_protection(
        sample_rate_hz: f64,
        channels: usize,
    ) -> Result<Self, DcSubsonicError> {
        let cfg = Self {
            sample_rate_hz,
            channels,
            dc_topology: DcBlockerTopology::BiquadHighPass,
            dc_cutoff_hz: 8.0,
            subsonic_slope: SubsonicSlope::Db36PerOct,
            subsonic_cutoff_hz: 30.0,
            subsonic_q_scale: 1.0,
            smoothing_ms: 15.0,
            bypass: false,
            wet_mix: 1.0,
            dc_alert_threshold: 0.01,
            output_ceiling: DEFAULT_OUTPUT_CEILING,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn mastering_transparent(
        sample_rate_hz: f64,
        channels: usize,
    ) -> Result<Self, DcSubsonicError> {
        let cfg = Self {
            sample_rate_hz,
            channels,
            dc_topology: DcBlockerTopology::OnePoleMatched,
            dc_cutoff_hz: 2.5,
            subsonic_slope: SubsonicSlope::Db12PerOct,
            subsonic_cutoff_hz: 15.0,
            subsonic_q_scale: 1.0,
            smoothing_ms: 20.0,
            bypass: false,
            wet_mix: 1.0,
            dc_alert_threshold: 0.01,
            output_ceiling: DEFAULT_OUTPUT_CEILING,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), DcSubsonicError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(DcSubsonicError::InvalidSampleRate);
        }
        if self.channels == 0 || self.channels > MAX_CHANNELS {
            return Err(DcSubsonicError::InvalidChannelCount);
        }
        if !self.dc_cutoff_hz.is_finite()
            || self.dc_cutoff_hz < MIN_DC_CUTOFF_HZ
            || self.dc_cutoff_hz > MAX_DC_CUTOFF_HZ
        {
            return Err(DcSubsonicError::InvalidDcCutoff);
        }
        let max_allowed_subsonic =
            (self.sample_rate_hz * 0.5 * NYQUIST_CUTOFF_RATIO).min(MAX_SUBSONIC_CUTOFF_HZ);
        if !self.subsonic_cutoff_hz.is_finite()
            || self.subsonic_cutoff_hz < MIN_SUBSONIC_CUTOFF_HZ
            || self.subsonic_cutoff_hz > max_allowed_subsonic
        {
            return Err(DcSubsonicError::InvalidSubsonicCutoff);
        }
        if !self.subsonic_q_scale.is_finite()
            || self.subsonic_q_scale < MIN_SUBSONIC_Q_SCALE
            || self.subsonic_q_scale > MAX_SUBSONIC_Q_SCALE
        {
            return Err(DcSubsonicError::InvalidSubsonicQScale);
        }
        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < 0.0
            || self.smoothing_ms > MAX_SMOOTHING_MS
        {
            return Err(DcSubsonicError::InvalidSmoothingMs);
        }
        if !self.dc_alert_threshold.is_finite()
            || self.dc_alert_threshold < 0.0
            || self.dc_alert_threshold > 1.0
        {
            return Err(DcSubsonicError::InvalidDcAlertThreshold);
        }
        if !self.output_ceiling.is_finite() || self.output_ceiling <= 0.0 {
            return Err(DcSubsonicError::InvalidOutputCeiling);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ChannelTelemetry {
    pub input_dc_estimate: f64,
    pub output_dc_estimate: f64,
    pub peak_input_abs: f64,
    pub peak_output_abs: f64,
    pub dc_alert: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DcSubsonicTelemetry {
    pub frames_processed: u64,
    pub non_finite_sanitized: u64,
    pub denormal_flushed: u64,
    pub ceiling_clamped: u64,
    pub any_dc_alert: bool,
    pub max_input_dc_abs: f64,
    pub max_output_dc_abs: f64,
    pub channel_count: usize,
    pub channels: [ChannelTelemetry; MAX_CHANNELS],
}

impl Default for DcSubsonicTelemetry {
    fn default() -> Self {
        Self {
            frames_processed: 0,
            non_finite_sanitized: 0,
            denormal_flushed: 0,
            ceiling_clamped: 0,
            any_dc_alert: false,
            max_input_dc_abs: 0.0,
            max_output_dc_abs: 0.0,
            channel_count: 0,
            channels: [ChannelTelemetry::default(); MAX_CHANNELS],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    const fn bypass() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    fn first_order_highpass(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let w = (PI * cutoff_hz / sample_rate_hz).tan();
        let norm = 1.0 / (1.0 + w);
        Self {
            b0: norm,
            b1: -norm,
            b2: 0.0,
            a1: (w - 1.0) * norm,
            a2: 0.0,
        }
    }

    fn second_order_highpass(cutoff_hz: f64, sample_rate_hz: f64, q: f64) -> Self {
        let w0 = 2.0 * PI * cutoff_hz / sample_rate_hz;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q.max(MIN_SUBSONIC_Q_SCALE));
        let inv_a0 = 1.0 / (1.0 + alpha);
        let b1 = -(1.0 + cos_w0) * inv_a0;
        let b0 = -0.5 * b1;
        Self {
            b0,
            b1,
            b2: b0,
            a1: (-2.0 * cos_w0) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn magnitude_sq(self, omega: f64) -> f64 {
        let c1 = omega.cos();
        let s1 = omega.sin();
        let c2 = (2.0 * omega).cos();
        let s2 = (2.0 * omega).sin();
        let num_re = self.b0 + self.b1 * c1 + self.b2 * c2;
        let num_im = -(self.b1 * s1 + self.b2 * s2);
        let den_re = 1.0 + self.a1 * c1 + self.a2 * c2;
        let den_im = -(self.a1 * s1 + self.a2 * s2);
        let num = num_re * num_re + num_im * num_im;
        let den = den_re * den_re + den_im * den_im;
        if den <= 1.0e-30 { 0.0 } else { num / den }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn step(&mut self, x: f64, c: BiquadCoeffs) -> (f64, bool) {
        let mut flushed = false;
        let out = c.b0 * x + self.z1;
        let next_z1 = c.b1 * x - c.a1 * out + self.z2;
        let next_z2 = c.b2 * x - c.a2 * out;
        if !out.is_finite() || !next_z1.is_finite() || !next_z2.is_finite() {
            self.z1 = 0.0;
            self.z2 = 0.0;
            return (0.0, false);
        }
        if next_z1.abs() < DENORMAL_THRESHOLD_F64 {
            self.z1 = 0.0;
            if next_z1 != 0.0 {
                flushed = true;
            }
        } else {
            self.z1 = next_z1;
        }
        if next_z2.abs() < DENORMAL_THRESHOLD_F64 {
            self.z2 = 0.0;
            if next_z2 != 0.0 {
                flushed = true;
            }
        } else {
            self.z2 = next_z2;
        }
        (out, flushed)
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct DcBlockerState {
    x1: f64,
    y1: f64,
    biquad: BiquadState,
}

impl DcBlockerState {
    fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
        self.biquad.reset();
    }

    fn step(
        &mut self,
        x: f64,
        topology: DcBlockerTopology,
        pole: f64,
        matched_gain: f64,
        biquad_coeffs: BiquadCoeffs,
    ) -> (f64, bool) {
        match topology {
            DcBlockerTopology::Bypass => (x, false),
            DcBlockerTopology::OnePoleStandard => {
                let mut y = x - self.x1 + pole * self.y1;
                let mut flushed = false;
                if !y.is_finite() {
                    self.x1 = 0.0;
                    self.y1 = 0.0;
                    return (0.0, false);
                }
                if y.abs() < DENORMAL_THRESHOLD_F64 {
                    if y != 0.0 {
                        flushed = true;
                    }
                    y = 0.0;
                }
                self.x1 = x;
                self.y1 = y;
                (y, flushed)
            }
            DcBlockerTopology::OnePoleMatched => {
                let mut y = matched_gain * (x - self.x1) + pole * self.y1;
                let mut flushed = false;
                if !y.is_finite() {
                    self.x1 = 0.0;
                    self.y1 = 0.0;
                    return (0.0, false);
                }
                if y.abs() < DENORMAL_THRESHOLD_F64 {
                    if y != 0.0 {
                        flushed = true;
                    }
                    y = 0.0;
                }
                self.x1 = x;
                self.y1 = y;
                (y, flushed)
            }
            DcBlockerTopology::BiquadHighPass => self.biquad.step(x, biquad_coeffs),
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct ChannelFilterBank {
    dc: DcBlockerState,
    subsonic: [BiquadState; MAX_SUBSONIC_STAGES],
}

impl ChannelFilterBank {
    fn reset(&mut self) {
        self.dc.reset();
        let mut i = 0;
        while i < MAX_SUBSONIC_STAGES {
            self.subsonic[i].reset();
            i += 1;
        }
    }
}

fn sanitize_f64(value: f64, ceiling: f64) -> (f64, bool, bool, bool) {
    if !value.is_finite() {
        return (0.0, true, false, false);
    }
    if value == 0.0 {
        return (0.0, false, false, false);
    }
    if value.abs() < DENORMAL_THRESHOLD_F64 {
        return (0.0, false, true, false);
    }
    if value > ceiling {
        return (ceiling, false, false, true);
    }
    if value < -ceiling {
        return (-ceiling, false, false, true);
    }
    (value, false, false, false)
}

fn sanitize_f32(value: f32, ceiling: f32) -> (f32, bool, bool, bool) {
    if !value.is_finite() {
        return (0.0, true, false, false);
    }
    if value == 0.0 {
        return (0.0, false, false, false);
    }
    if value.abs() < DENORMAL_THRESHOLD_F32 {
        return (0.0, false, true, false);
    }
    if value > ceiling {
        return (ceiling, false, false, true);
    }
    if value < -ceiling {
        return (-ceiling, false, false, true);
    }
    (value, false, false, false)
}

fn butterworth_q(order: usize, section: usize) -> f64 {
    let angle = ((2 * section + 1) as f64) * PI / ((2 * order) as f64);
    1.0 / (2.0 * angle.cos())
}

fn build_subsonic_stages(
    slope: SubsonicSlope,
    cutoff_hz: f64,
    sample_rate_hz: f64,
    q_scale: f64,
) -> ([BiquadCoeffs; MAX_SUBSONIC_STAGES], usize) {
    let mut stages = [BiquadCoeffs::bypass(); MAX_SUBSONIC_STAGES];
    let count = slope.stage_count();
    match slope {
        SubsonicSlope::Bypass => {}
        SubsonicSlope::Db6PerOct => {
            stages[0] = BiquadCoeffs::first_order_highpass(cutoff_hz, sample_rate_hz);
        }
        SubsonicSlope::Db12PerOct => {
            let q = butterworth_q(2, 0) * q_scale;
            stages[0] = BiquadCoeffs::second_order_highpass(cutoff_hz, sample_rate_hz, q);
        }
        SubsonicSlope::Db18PerOct => {
            stages[0] = BiquadCoeffs::first_order_highpass(cutoff_hz, sample_rate_hz);
            let q = 1.0 * q_scale;
            stages[1] = BiquadCoeffs::second_order_highpass(cutoff_hz, sample_rate_hz, q);
        }
        SubsonicSlope::Db24PerOct => {
            let mut k = 0;
            while k < 2 {
                let q = butterworth_q(4, k) * q_scale;
                stages[k] = BiquadCoeffs::second_order_highpass(cutoff_hz, sample_rate_hz, q);
                k += 1;
            }
        }
        SubsonicSlope::Db36PerOct => {
            let mut k = 0;
            while k < 3 {
                let q = butterworth_q(6, k) * q_scale;
                stages[k] = BiquadCoeffs::second_order_highpass(cutoff_hz, sample_rate_hz, q);
                k += 1;
            }
        }
        SubsonicSlope::Db48PerOct => {
            let mut k = 0;
            while k < 4 {
                let q = butterworth_q(8, k) * q_scale;
                stages[k] = BiquadCoeffs::second_order_highpass(cutoff_hz, sample_rate_hz, q);
                k += 1;
            }
        }
    }
    (stages, count)
}

#[derive(Debug, Clone)]
pub struct DcBlockerSubsonicProcessor {
    config: DcSubsonicConfig,
    dc_pole: f64,
    dc_matched_gain: f64,
    dc_biquad: BiquadCoeffs,
    subsonic_coeffs: [BiquadCoeffs; MAX_SUBSONIC_STAGES],
    subsonic_stage_count: usize,
    dc_track_alpha: f64,
    banks: [ChannelFilterBank; MAX_CHANNELS],
    current_mix: f64,
    target_mix: f64,
    mix_step: f64,
    smooth_remaining: usize,
    telemetry: DcSubsonicTelemetry,
}

impl DcBlockerSubsonicProcessor {
    pub fn new(config: DcSubsonicConfig) -> Result<Self, DcSubsonicError> {
        config.validate()?;
        let clamped_mix = config.wet_mix.clamp(0.0, 1.0);
        let initial_mix = if config.bypass { 0.0 } else { clamped_mix };
        let mut telemetry = DcSubsonicTelemetry::default();
        telemetry.channel_count = config.channels;
        let mut processor = Self {
            config,
            dc_pole: 0.0,
            dc_matched_gain: 1.0,
            dc_biquad: BiquadCoeffs::bypass(),
            subsonic_coeffs: [BiquadCoeffs::bypass(); MAX_SUBSONIC_STAGES],
            subsonic_stage_count: 0,
            dc_track_alpha: 0.001,
            banks: [ChannelFilterBank::default(); MAX_CHANNELS],
            current_mix: initial_mix,
            target_mix: initial_mix,
            mix_step: 0.0,
            smooth_remaining: 0,
            telemetry,
        };
        processor.recompute_coefficients();
        Ok(processor)
    }

    pub fn default_stereo(sample_rate_hz: f64) -> Result<Self, DcSubsonicError> {
        let cfg = DcSubsonicConfig::default_for_sample_rate(sample_rate_hz, 2)?;
        Self::new(cfg)
    }

    pub fn reconfigure(&mut self, config: DcSubsonicConfig) -> Result<(), DcSubsonicError> {
        config.validate()?;
        let channel_changed = config.channels != self.config.channels;
        self.config = config;
        self.telemetry.channel_count = config.channels;
        self.recompute_coefficients();
        if channel_changed {
            self.reset();
        } else {
            let target = if self.config.bypass {
                0.0
            } else {
                self.config.wet_mix.clamp(0.0, 1.0)
            };
            self.schedule_mix_target(target);
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        let mut ch = 0;
        while ch < MAX_CHANNELS {
            self.banks[ch].reset();
            ch += 1;
        }
        self.reset_telemetry();
        let target = if self.config.bypass {
            0.0
        } else {
            self.config.wet_mix.clamp(0.0, 1.0)
        };
        self.current_mix = target;
        self.target_mix = target;
        self.mix_step = 0.0;
        self.smooth_remaining = 0;
    }

    pub fn reset_telemetry(&mut self) {
        let count = self.config.channels;
        self.telemetry = DcSubsonicTelemetry::default();
        self.telemetry.channel_count = count;
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
        let target = if bypass {
            0.0
        } else {
            self.config.wet_mix.clamp(0.0, 1.0)
        };
        self.schedule_mix_target(target);
    }

    pub fn set_wet_mix(&mut self, mix: f64) {
        if !mix.is_finite() {
            return;
        }
        let clamped = mix.clamp(0.0, 1.0);
        self.config.wet_mix = clamped;
        if !self.config.bypass {
            self.schedule_mix_target(clamped);
        }
    }

    pub fn set_dc_cutoff_hz(&mut self, hz: f64) -> Result<(), DcSubsonicError> {
        let mut next = self.config;
        next.dc_cutoff_hz = hz;
        next.validate()?;
        self.config.dc_cutoff_hz = hz;
        self.recompute_coefficients();
        Ok(())
    }

    pub fn set_subsonic_cutoff_hz(&mut self, hz: f64) -> Result<(), DcSubsonicError> {
        let mut next = self.config;
        next.subsonic_cutoff_hz = hz;
        next.validate()?;
        self.config.subsonic_cutoff_hz = hz;
        self.recompute_coefficients();
        Ok(())
    }

    pub fn set_subsonic_slope(&mut self, slope: SubsonicSlope) -> Result<(), DcSubsonicError> {
        self.config.subsonic_slope = slope;
        self.recompute_coefficients();
        Ok(())
    }

    pub fn config(&self) -> &DcSubsonicConfig {
        &self.config
    }

    pub fn telemetry(&self) -> &DcSubsonicTelemetry {
        &self.telemetry
    }

    pub fn channel_telemetry(&self, ch: usize) -> Result<ChannelTelemetry, DcSubsonicError> {
        if ch >= self.config.channels {
            return Err(DcSubsonicError::InvalidChannelIndex);
        }
        Ok(self.telemetry.channels[ch])
    }

    pub fn is_settled(&self) -> bool {
        self.smooth_remaining == 0 && (self.current_mix - self.target_mix).abs() <= 1.0e-12
    }

    pub fn active_stage_count(&self) -> usize {
        self.subsonic_stage_count
    }

    pub fn dc_pole_coefficient(&self) -> f64 {
        self.dc_pole
    }

    pub fn magnitude_response_db(&self, freq_hz: f64) -> f64 {
        if !freq_hz.is_finite() || freq_hz <= 0.0 {
            return -200.0;
        }
        let sr = self.config.sample_rate_hz;
        let omega = 2.0 * PI * freq_hz.min(sr * 0.5) / sr;
        let mut mag_sq = 1.0;
        match self.config.dc_topology {
            DcBlockerTopology::Bypass => {}
            DcBlockerTopology::OnePoleStandard => {
                let c = omega.cos();
                let s = omega.sin();
                let num = (1.0 - c) * (1.0 - c) + s * s;
                let den = (1.0 - self.dc_pole * c) * (1.0 - self.dc_pole * c)
                    + (self.dc_pole * s) * (self.dc_pole * s);
                mag_sq *= if den <= 1.0e-30 { 0.0 } else { num / den };
            }
            DcBlockerTopology::OnePoleMatched => {
                let c = omega.cos();
                let s = omega.sin();
                let g2 = self.dc_matched_gain * self.dc_matched_gain;
                let num = g2 * ((1.0 - c) * (1.0 - c) + s * s);
                let den = (1.0 - self.dc_pole * c) * (1.0 - self.dc_pole * c)
                    + (self.dc_pole * s) * (self.dc_pole * s);
                mag_sq *= if den <= 1.0e-30 { 0.0 } else { num / den };
            }
            DcBlockerTopology::BiquadHighPass => {
                mag_sq *= self.dc_biquad.magnitude_sq(omega);
            }
        }
        let mut i = 0;
        while i < self.subsonic_stage_count {
            mag_sq *= self.subsonic_coeffs[i].magnitude_sq(omega);
            i += 1;
        }
        if mag_sq <= 1.0e-20 {
            -200.0
        } else {
            10.0 * mag_sq.log10()
        }
    }

    pub fn process_sample(&mut self, ch: usize, sample: f64) -> Result<f64, DcSubsonicError> {
        if ch >= self.config.channels {
            return Err(DcSubsonicError::InvalidChannelIndex);
        }
        let mix = self.current_mix;
        let out = self.process_channel_sample(ch, sample, mix);
        self.advance_mix_ramp();
        self.telemetry.frames_processed = self.telemetry.frames_processed.saturating_add(1);
        self.refresh_global_dc_summary();
        Ok(out)
    }

    pub fn process_frame_in_place(&mut self, frame: &mut [f64]) -> Result<(), DcSubsonicError> {
        if frame.len() != self.config.channels {
            return Err(DcSubsonicError::BufferChannelCountMismatch);
        }
        let mix = self.current_mix;
        let mut ch = 0;
        while ch < self.config.channels {
            frame[ch] = self.process_channel_sample(ch, frame[ch], mix);
            ch += 1;
        }
        self.advance_mix_ramp();
        self.telemetry.frames_processed = self.telemetry.frames_processed.saturating_add(1);
        self.refresh_global_dc_summary();
        Ok(())
    }

    pub fn process_interleaved_in_place(&mut self, buf: &mut [f64]) -> Result<(), DcSubsonicError> {
        let ch_count = self.config.channels;
        if !buf.len().is_multiple_of(ch_count) {
            return Err(DcSubsonicError::BufferLengthMismatch);
        }
        let frames = buf.len() / ch_count;
        if frames == 0 {
            return Ok(());
        }
        let mut frame_idx = 0;
        while frame_idx < frames {
            let mix = self.current_mix;
            let base = frame_idx * ch_count;
            let mut ch = 0;
            while ch < ch_count {
                buf[base + ch] = self.process_channel_sample(ch, buf[base + ch], mix);
                ch += 1;
            }
            self.advance_mix_ramp();
            frame_idx += 1;
        }
        self.telemetry.frames_processed = self
            .telemetry
            .frames_processed
            .saturating_add(frames as u64);
        self.refresh_global_dc_summary();
        Ok(())
    }

    pub fn process_interleaved(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<(), DcSubsonicError> {
        let ch_count = self.config.channels;
        if input.len() != output.len() || !input.len().is_multiple_of(ch_count) {
            return Err(DcSubsonicError::BufferLengthMismatch);
        }
        let frames = input.len() / ch_count;
        if frames == 0 {
            return Ok(());
        }
        let mut frame_idx = 0;
        while frame_idx < frames {
            let mix = self.current_mix;
            let base = frame_idx * ch_count;
            let mut ch = 0;
            while ch < ch_count {
                output[base + ch] = self.process_channel_sample(ch, input[base + ch], mix);
                ch += 1;
            }
            self.advance_mix_ramp();
            frame_idx += 1;
        }
        self.telemetry.frames_processed = self
            .telemetry
            .frames_processed
            .saturating_add(frames as u64);
        self.refresh_global_dc_summary();
        Ok(())
    }

    pub fn process_interleaved_f32_in_place(
        &mut self,
        buf: &mut [f32],
    ) -> Result<(), DcSubsonicError> {
        let ch_count = self.config.channels;
        if !buf.len().is_multiple_of(ch_count) {
            return Err(DcSubsonicError::BufferLengthMismatch);
        }
        let frames = buf.len() / ch_count;
        if frames == 0 {
            return Ok(());
        }
        let ceiling_f32 = self.config.output_ceiling as f32;
        let mut frame_idx = 0;
        while frame_idx < frames {
            let mix = self.current_mix;
            let base = frame_idx * ch_count;
            let mut ch = 0;
            while ch < ch_count {
                let (raw, non_finite, denormal, clamped) =
                    sanitize_f32(buf[base + ch], ceiling_f32);
                if non_finite {
                    self.telemetry.non_finite_sanitized =
                        self.telemetry.non_finite_sanitized.saturating_add(1);
                }
                if denormal {
                    self.telemetry.denormal_flushed =
                        self.telemetry.denormal_flushed.saturating_add(1);
                }
                if clamped {
                    self.telemetry.ceiling_clamped =
                        self.telemetry.ceiling_clamped.saturating_add(1);
                }
                let out = self.process_channel_sample(ch, raw as f64, mix);
                buf[base + ch] = out as f32;
                ch += 1;
            }
            self.advance_mix_ramp();
            frame_idx += 1;
        }
        self.telemetry.frames_processed = self
            .telemetry
            .frames_processed
            .saturating_add(frames as u64);
        self.refresh_global_dc_summary();
        Ok(())
    }

    pub fn process_planar_in_place(
        &mut self,
        channels: &mut [&mut [f64]],
    ) -> Result<(), DcSubsonicError> {
        let ch_count = self.config.channels;
        if channels.len() != ch_count {
            return Err(DcSubsonicError::BufferChannelCountMismatch);
        }
        let frames = channels[0].len();
        let mut c = 1;
        while c < ch_count {
            if channels[c].len() != frames {
                return Err(DcSubsonicError::BufferLengthMismatch);
            }
            c += 1;
        }
        if frames == 0 {
            return Ok(());
        }
        if self.is_settled() {
            let mix = self.current_mix;
            let mut ch = 0;
            while ch < ch_count {
                let (chunks, remainder) = channels[ch].as_chunks_mut::<SIMD_CHUNK_WIDTH>();
                for chunk in chunks {
                    let mut lane = 0;
                    while lane < SIMD_CHUNK_WIDTH {
                        chunk[lane] = self.process_channel_sample(ch, chunk[lane], mix);
                        lane += 1;
                    }
                }
                for sample in remainder {
                    *sample = self.process_channel_sample(ch, *sample, mix);
                }
                ch += 1;
            }
        } else {
            let mut frame_idx = 0;
            while frame_idx < frames {
                let mix = self.current_mix;
                let mut ch = 0;
                while ch < ch_count {
                    let s = channels[ch][frame_idx];
                    channels[ch][frame_idx] = self.process_channel_sample(ch, s, mix);
                    ch += 1;
                }
                self.advance_mix_ramp();
                frame_idx += 1;
            }
        }
        self.telemetry.frames_processed = self
            .telemetry
            .frames_processed
            .saturating_add(frames as u64);
        self.refresh_global_dc_summary();
        Ok(())
    }

    pub fn process_planar_f32_in_place(
        &mut self,
        channels: &mut [&mut [f32]],
    ) -> Result<(), DcSubsonicError> {
        let ch_count = self.config.channels;
        if channels.len() != ch_count {
            return Err(DcSubsonicError::BufferChannelCountMismatch);
        }
        let frames = channels[0].len();
        let mut c = 1;
        while c < ch_count {
            if channels[c].len() != frames {
                return Err(DcSubsonicError::BufferLengthMismatch);
            }
            c += 1;
        }
        if frames == 0 {
            return Ok(());
        }
        let ceiling_f32 = self.config.output_ceiling as f32;
        if self.is_settled() {
            let mix = self.current_mix;
            let mut ch = 0;
            while ch < ch_count {
                let (chunks, remainder) = channels[ch].as_chunks_mut::<SIMD_CHUNK_WIDTH>();
                for chunk in chunks {
                    let mut lane = 0;
                    while lane < SIMD_CHUNK_WIDTH {
                        let (raw, non_finite, denormal, clamped) =
                            sanitize_f32(chunk[lane], ceiling_f32);
                        if non_finite {
                            self.telemetry.non_finite_sanitized =
                                self.telemetry.non_finite_sanitized.saturating_add(1);
                        }
                        if denormal {
                            self.telemetry.denormal_flushed =
                                self.telemetry.denormal_flushed.saturating_add(1);
                        }
                        if clamped {
                            self.telemetry.ceiling_clamped =
                                self.telemetry.ceiling_clamped.saturating_add(1);
                        }
                        chunk[lane] = self.process_channel_sample(ch, raw as f64, mix) as f32;
                        lane += 1;
                    }
                }
                for sample in remainder {
                    let (raw, non_finite, denormal, clamped) = sanitize_f32(*sample, ceiling_f32);
                    if non_finite {
                        self.telemetry.non_finite_sanitized =
                            self.telemetry.non_finite_sanitized.saturating_add(1);
                    }
                    if denormal {
                        self.telemetry.denormal_flushed =
                            self.telemetry.denormal_flushed.saturating_add(1);
                    }
                    if clamped {
                        self.telemetry.ceiling_clamped =
                            self.telemetry.ceiling_clamped.saturating_add(1);
                    }
                    *sample = self.process_channel_sample(ch, raw as f64, mix) as f32;
                }
                ch += 1;
            }
        } else {
            let mut frame_idx = 0;
            while frame_idx < frames {
                let mix = self.current_mix;
                let mut ch = 0;
                while ch < ch_count {
                    let (raw, non_finite, denormal, clamped) =
                        sanitize_f32(channels[ch][frame_idx], ceiling_f32);
                    if non_finite {
                        self.telemetry.non_finite_sanitized =
                            self.telemetry.non_finite_sanitized.saturating_add(1);
                    }
                    if denormal {
                        self.telemetry.denormal_flushed =
                            self.telemetry.denormal_flushed.saturating_add(1);
                    }
                    if clamped {
                        self.telemetry.ceiling_clamped =
                            self.telemetry.ceiling_clamped.saturating_add(1);
                    }
                    channels[ch][frame_idx] =
                        self.process_channel_sample(ch, raw as f64, mix) as f32;
                    ch += 1;
                }
                self.advance_mix_ramp();
                frame_idx += 1;
            }
        }
        self.telemetry.frames_processed = self
            .telemetry
            .frames_processed
            .saturating_add(frames as u64);
        self.refresh_global_dc_summary();
        Ok(())
    }

    fn process_channel_sample(&mut self, ch: usize, raw_input: f64, mix: f64) -> f64 {
        let ceiling = self.config.output_ceiling;
        let (dry, non_finite, denormal, clamped) = sanitize_f64(raw_input, ceiling);
        if non_finite {
            self.telemetry.non_finite_sanitized =
                self.telemetry.non_finite_sanitized.saturating_add(1);
        }
        if denormal {
            self.telemetry.denormal_flushed = self.telemetry.denormal_flushed.saturating_add(1);
        }
        if clamped {
            self.telemetry.ceiling_clamped = self.telemetry.ceiling_clamped.saturating_add(1);
        }
        let (mut wet, dc_flushed) = self.banks[ch].dc.step(
            dry,
            self.config.dc_topology,
            self.dc_pole,
            self.dc_matched_gain,
            self.dc_biquad,
        );
        if dc_flushed {
            self.telemetry.denormal_flushed = self.telemetry.denormal_flushed.saturating_add(1);
        }
        let mut stage = 0;
        while stage < self.subsonic_stage_count {
            let (next_val, stage_flushed) =
                self.banks[ch].subsonic[stage].step(wet, self.subsonic_coeffs[stage]);
            if stage_flushed {
                self.telemetry.denormal_flushed = self.telemetry.denormal_flushed.saturating_add(1);
            }
            wet = next_val;
            stage += 1;
        }
        let blended = dry + mix * (wet - dry);
        let (clean_out, out_nf, out_den, out_clamp) = sanitize_f64(blended, ceiling);
        if out_nf {
            self.telemetry.non_finite_sanitized =
                self.telemetry.non_finite_sanitized.saturating_add(1);
        }
        if out_den {
            self.telemetry.denormal_flushed = self.telemetry.denormal_flushed.saturating_add(1);
        }
        if out_clamp {
            self.telemetry.ceiling_clamped = self.telemetry.ceiling_clamped.saturating_add(1);
        }
        let alpha = self.dc_track_alpha;
        let t = &mut self.telemetry.channels[ch];
        t.input_dc_estimate += alpha * (dry - t.input_dc_estimate);
        t.output_dc_estimate += alpha * (clean_out - t.output_dc_estimate);
        if t.input_dc_estimate.abs() < DENORMAL_THRESHOLD_F64 {
            t.input_dc_estimate = 0.0;
        }
        if t.output_dc_estimate.abs() < DENORMAL_THRESHOLD_F64 {
            t.output_dc_estimate = 0.0;
        }
        let in_abs = dry.abs();
        let out_abs = clean_out.abs();
        if in_abs > t.peak_input_abs {
            t.peak_input_abs = in_abs;
        }
        if out_abs > t.peak_output_abs {
            t.peak_output_abs = out_abs;
        }
        t.dc_alert = t.input_dc_estimate.abs() >= self.config.dc_alert_threshold;
        clean_out
    }

    fn refresh_global_dc_summary(&mut self) {
        let mut any_alert = false;
        let mut max_in = 0.0_f64;
        let mut max_out = 0.0_f64;
        let mut ch = 0;
        while ch < self.config.channels {
            let t = self.telemetry.channels[ch];
            if t.dc_alert {
                any_alert = true;
            }
            let in_dc = t.input_dc_estimate.abs();
            let out_dc = t.output_dc_estimate.abs();
            if in_dc > max_in {
                max_in = in_dc;
            }
            if out_dc > max_out {
                max_out = out_dc;
            }
            ch += 1;
        }
        self.telemetry.any_dc_alert = any_alert;
        self.telemetry.max_input_dc_abs = max_in;
        self.telemetry.max_output_dc_abs = max_out;
    }

    fn schedule_mix_target(&mut self, target: f64) {
        self.target_mix = target;
        let smooth_frames =
            ((self.config.smoothing_ms * 0.001) * self.config.sample_rate_hz).round() as usize;
        if smooth_frames == 0 || (self.current_mix - target).abs() <= 1.0e-12 {
            self.current_mix = target;
            self.mix_step = 0.0;
            self.smooth_remaining = 0;
        } else {
            self.mix_step = (target - self.current_mix) / (smooth_frames as f64);
            self.smooth_remaining = smooth_frames;
        }
    }

    fn advance_mix_ramp(&mut self) {
        if self.smooth_remaining == 0 {
            return;
        }
        self.smooth_remaining -= 1;
        if self.smooth_remaining == 0 {
            self.current_mix = self.target_mix;
            self.mix_step = 0.0;
        } else {
            self.current_mix += self.mix_step;
        }
    }

    fn recompute_coefficients(&mut self) {
        let sr = self.config.sample_rate_hz;
        let dc_fc = self.config.dc_cutoff_hz;
        let pole = (-2.0 * PI * dc_fc / sr).exp();
        self.dc_pole = pole.clamp(0.5, 0.99999);
        self.dc_matched_gain = 0.5 * (1.0 + self.dc_pole);
        self.dc_biquad =
            BiquadCoeffs::second_order_highpass(dc_fc, sr, core::f64::consts::FRAC_1_SQRT_2);
        let (stages, count) = build_subsonic_stages(
            self.config.subsonic_slope,
            self.config.subsonic_cutoff_hz,
            sr,
            self.config.subsonic_q_scale,
        );
        self.subsonic_coeffs = stages;
        self.subsonic_stage_count = count;
        let track_alpha = 1.0 - (-1.0 / (DC_ESTIMATE_TAU_SEC * sr)).exp();
        self.dc_track_alpha = track_alpha.clamp(1.0e-5, 0.5);
    }
}

#[cfg(test)]
mod tests;
