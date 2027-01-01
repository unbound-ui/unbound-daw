const MAX_DELAY_CAPACITY: usize = 2048;
const MAX_DELAY_MASK: usize = MAX_DELAY_CAPACITY - 1;
const MIN_FRAC_DELAY: f64 = 1.0;
const MAX_FRAC_DELAY: f64 = (MAX_DELAY_CAPACITY - 4) as f64;
const MIN_SAMPLE_RATE: f64 = 8_000.0;
const MAX_SAMPLE_RATE: f64 = 384_000.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-20;
const ZERO_CROSS_EPSILON: f64 = 0.05;
const PI_F64: f64 = core::f64::consts::PI;
const TAU_F64: f64 = core::f64::consts::TAU;
const LN2_F64: f64 = core::f64::consts::LN_2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterpolationMode {
    Linear,
    CubicHermite,
    Lagrange4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LfoWaveform {
    Sine,
    Triangle,
    Cosine,
    TapeDrift,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolarityMode {
    Positive,
    Inverted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MixLaw {
    Linear,
    EqualPower,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThroughZeroPreset {
    ClassicTapeTz,
    DeepNegativeJet,
    WideStereoRibbon,
    SubtleAutoDouble,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThroughZeroFlangerError {
    InvalidSampleRate,
    InvalidCenterDelayMs,
    CenterDelayExceedsBuffer,
    InvalidDepthMs,
    InvalidManualOffsetMs,
    InvalidRateHz,
    InvalidStereoPhaseDeg,
    InvalidFeedback,
    InvalidCrossFeedback,
    InvalidDcBlockHz,
    InvalidDampingHz,
    InvalidSaturationDrive,
    InvalidSoftLimitCeiling,
    InvalidMix,
    InvalidBypassRampMs,
    DelayRangeExceedsBuffer,
    MismatchedBlockLengths,
}

impl ThroughZeroFlangerError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须是有限数值且位于 8000 至 384000 Hz 之间",
            Self::InvalidCenterDelayMs => "参考中心延迟必须是有限数值且位于 0.5 至 20.0 ms 之间",
            Self::CenterDelayExceedsBuffer => "参考中心延迟超出固定环形缓冲区安全容量",
            Self::InvalidDepthMs => "调制深度必须是有限数值且位于 0.0 至 15.0 ms 之间",
            Self::InvalidManualOffsetMs => "手动偏移必须是有限数值且位于 -15.0 至 15.0 ms 之间",
            Self::InvalidRateHz => "低频振荡器频率必须是有限数值且位于 0.01 至 20.0 Hz 之间",
            Self::InvalidStereoPhaseDeg => "立体声相位差必须是有限数值且位于 0.0 至 360.0 度之间",
            Self::InvalidFeedback => "反馈系数必须是有限数值且位于 -0.98 至 0.98 之间",
            Self::InvalidCrossFeedback => "交叉反馈系数必须是有限数值且位于 -0.98 至 0.98 之间",
            Self::InvalidDcBlockHz => "直流阻断截止频率必须是有限数值且位于 5.0 至 120.0 Hz 之间",
            Self::InvalidDampingHz => {
                "反馈高频阻尼截止频率必须是有限数值且位于 400.0 至 20000.0 Hz 之间"
            }
            Self::InvalidSaturationDrive => "磁带饱和驱动增益必须是有限数值且位于 0.25 至 6.0 之间",
            Self::InvalidSoftLimitCeiling => "软限幅上限必须是有限数值且位于 0.1 至 2.0 之间",
            Self::InvalidMix => "干湿混合比必须是有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidBypassRampMs => "旁通平滑时间必须是有限数值且位于 0.5 至 200.0 ms 之间",
            Self::DelayRangeExceedsBuffer => {
                "调制延迟最大范围超出缓冲区边界，请减小深度、偏移或中心延迟"
            }
            Self::MismatchedBlockLengths => "立体声处理切片长度不一致",
        }
    }
}

impl core::fmt::Display for ThroughZeroFlangerError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl core::error::Error for ThroughZeroFlangerError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThroughZeroFlangerConfig {
    pub sample_rate_hz: f64,
    pub center_delay_ms: f64,
    pub depth_ms: f64,
    pub manual_offset_ms: f64,
    pub rate_hz: f64,
    pub stereo_phase_deg: f64,
    pub waveform: LfoWaveform,
    pub interpolation: InterpolationMode,
    pub polarity: PolarityMode,
    pub mix_law: MixLaw,
    pub feedback: f64,
    pub cross_feedback: f64,
    pub dc_block_hz: f64,
    pub feedback_damping_hz: f64,
    pub saturation_drive: f64,
    pub soft_limit_ceiling: f64,
    pub mix: f64,
    pub bypass_ramp_ms: f64,
    pub bypass: bool,
}

impl ThroughZeroFlangerConfig {
    pub fn from_preset(sample_rate_hz: f64, preset: ThroughZeroPreset) -> Self {
        match preset {
            ThroughZeroPreset::ClassicTapeTz => Self {
                sample_rate_hz,
                center_delay_ms: 4.0,
                depth_ms: 3.0,
                manual_offset_ms: 0.0,
                rate_hz: 0.25,
                stereo_phase_deg: 90.0,
                waveform: LfoWaveform::Sine,
                interpolation: InterpolationMode::CubicHermite,
                polarity: PolarityMode::Positive,
                mix_law: MixLaw::EqualPower,
                feedback: 0.45,
                cross_feedback: 0.12,
                dc_block_hz: 20.0,
                feedback_damping_hz: 6_500.0,
                saturation_drive: 1.35,
                soft_limit_ceiling: 0.98,
                mix: 0.5,
                bypass_ramp_ms: 12.0,
                bypass: false,
            },
            ThroughZeroPreset::DeepNegativeJet => Self {
                sample_rate_hz,
                center_delay_ms: 5.0,
                depth_ms: 4.2,
                manual_offset_ms: 0.0,
                rate_hz: 0.18,
                stereo_phase_deg: 180.0,
                waveform: LfoWaveform::Triangle,
                interpolation: InterpolationMode::Lagrange4,
                polarity: PolarityMode::Inverted,
                mix_law: MixLaw::Linear,
                feedback: -0.78,
                cross_feedback: 0.22,
                dc_block_hz: 28.0,
                feedback_damping_hz: 5_200.0,
                saturation_drive: 1.8,
                soft_limit_ceiling: 0.92,
                mix: 0.5,
                bypass_ramp_ms: 15.0,
                bypass: false,
            },
            ThroughZeroPreset::WideStereoRibbon => Self {
                sample_rate_hz,
                center_delay_ms: 4.5,
                depth_ms: 2.8,
                manual_offset_ms: 0.25,
                rate_hz: 0.35,
                stereo_phase_deg: 120.0,
                waveform: LfoWaveform::TapeDrift,
                interpolation: InterpolationMode::Lagrange4,
                polarity: PolarityMode::Positive,
                mix_law: MixLaw::EqualPower,
                feedback: 0.52,
                cross_feedback: -0.3,
                dc_block_hz: 22.0,
                feedback_damping_hz: 7_500.0,
                saturation_drive: 1.4,
                soft_limit_ceiling: 0.96,
                mix: 0.62,
                bypass_ramp_ms: 12.0,
                bypass: false,
            },
            ThroughZeroPreset::SubtleAutoDouble => Self {
                sample_rate_hz,
                center_delay_ms: 3.5,
                depth_ms: 1.4,
                manual_offset_ms: 0.8,
                rate_hz: 0.42,
                stereo_phase_deg: 90.0,
                waveform: LfoWaveform::Cosine,
                interpolation: InterpolationMode::CubicHermite,
                polarity: PolarityMode::Positive,
                mix_law: MixLaw::EqualPower,
                feedback: 0.15,
                cross_feedback: 0.05,
                dc_block_hz: 18.0,
                feedback_damping_hz: 9_000.0,
                saturation_drive: 1.1,
                soft_limit_ceiling: 1.0,
                mix: 0.38,
                bypass_ramp_ms: 10.0,
                bypass: false,
            },
        }
    }

    pub fn validate(&self) -> Result<(), ThroughZeroFlangerError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE
            || self.sample_rate_hz > MAX_SAMPLE_RATE
        {
            return Err(ThroughZeroFlangerError::InvalidSampleRate);
        }
        if !self.center_delay_ms.is_finite()
            || self.center_delay_ms < 0.5
            || self.center_delay_ms > 20.0
        {
            return Err(ThroughZeroFlangerError::InvalidCenterDelayMs);
        }
        if !self.depth_ms.is_finite() || self.depth_ms < 0.0 || self.depth_ms > 15.0 {
            return Err(ThroughZeroFlangerError::InvalidDepthMs);
        }
        if !self.manual_offset_ms.is_finite()
            || self.manual_offset_ms < -15.0
            || self.manual_offset_ms > 15.0
        {
            return Err(ThroughZeroFlangerError::InvalidManualOffsetMs);
        }
        if !self.rate_hz.is_finite() || self.rate_hz < 0.01 || self.rate_hz > 20.0 {
            return Err(ThroughZeroFlangerError::InvalidRateHz);
        }
        if !self.stereo_phase_deg.is_finite()
            || self.stereo_phase_deg < 0.0
            || self.stereo_phase_deg > 360.0
        {
            return Err(ThroughZeroFlangerError::InvalidStereoPhaseDeg);
        }
        if !self.feedback.is_finite() || self.feedback < -0.98 || self.feedback > 0.98 {
            return Err(ThroughZeroFlangerError::InvalidFeedback);
        }
        if !self.cross_feedback.is_finite()
            || self.cross_feedback < -0.98
            || self.cross_feedback > 0.98
        {
            return Err(ThroughZeroFlangerError::InvalidCrossFeedback);
        }
        if !self.dc_block_hz.is_finite() || self.dc_block_hz < 5.0 || self.dc_block_hz > 120.0 {
            return Err(ThroughZeroFlangerError::InvalidDcBlockHz);
        }
        if !self.feedback_damping_hz.is_finite()
            || self.feedback_damping_hz < 400.0
            || self.feedback_damping_hz > 20_000.0
        {
            return Err(ThroughZeroFlangerError::InvalidDampingHz);
        }
        if !self.saturation_drive.is_finite()
            || self.saturation_drive < 0.25
            || self.saturation_drive > 6.0
        {
            return Err(ThroughZeroFlangerError::InvalidSaturationDrive);
        }
        if !self.soft_limit_ceiling.is_finite()
            || self.soft_limit_ceiling < 0.1
            || self.soft_limit_ceiling > 2.0
        {
            return Err(ThroughZeroFlangerError::InvalidSoftLimitCeiling);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(ThroughZeroFlangerError::InvalidMix);
        }
        if !self.bypass_ramp_ms.is_finite()
            || self.bypass_ramp_ms < 0.5
            || self.bypass_ramp_ms > 200.0
        {
            return Err(ThroughZeroFlangerError::InvalidBypassRampMs);
        }
        let center_samples = self.center_delay_ms * 0.001 * self.sample_rate_hz;
        if center_samples < MIN_FRAC_DELAY || center_samples > MAX_FRAC_DELAY {
            return Err(ThroughZeroFlangerError::CenterDelayExceedsBuffer);
        }
        let swing_samples =
            (self.depth_ms + abs_f64(self.manual_offset_ms)) * 0.001 * self.sample_rate_hz;
        if center_samples + swing_samples > MAX_FRAC_DELAY {
            return Err(ThroughZeroFlangerError::DelayRangeExceedsBuffer);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThroughZeroTelemetry {
    pub current_delay_offset_samples_l: f64,
    pub current_delay_offset_samples_r: f64,
    pub through_zero_crossings_l: u64,
    pub through_zero_crossings_r: u64,
    pub at_zero_point_l: bool,
    pub at_zero_point_r: bool,
    pub peak_output_abs: f64,
    pub peak_feedback_abs: f64,
    pub limiter_clamp_count: u64,
    pub non_finite_sanitized_count: u64,
    pub latency_samples: usize,
}

#[derive(Debug, Clone)]
struct FractionalDelayLine {
    buffer: [f64; MAX_DELAY_CAPACITY],
    write_pos: usize,
}

impl FractionalDelayLine {
    fn new() -> Self {
        Self {
            buffer: [0.0; MAX_DELAY_CAPACITY],
            write_pos: 0,
        }
    }

    fn reset(&mut self) {
        self.buffer = [0.0; MAX_DELAY_CAPACITY];
        self.write_pos = 0;
    }

    fn write_sample(&mut self, sample: f64) {
        self.buffer[self.write_pos] = flush_denormal(sample);
        self.write_pos = (self.write_pos + 1) & MAX_DELAY_MASK;
    }

    fn read_fractional(&self, delay_samples: f64, mode: InterpolationMode) -> f64 {
        let clamped = clamp_f64(delay_samples, MIN_FRAC_DELAY, MAX_FRAC_DELAY);
        let int_delay = floor_f64(clamped) as usize;
        let frac = clamped - (int_delay as f64);
        let base_idx = self.write_pos.wrapping_sub(1);

        let y1 = self.buffer[base_idx.wrapping_sub(int_delay) & MAX_DELAY_MASK];
        let y2 = self.buffer[base_idx.wrapping_sub(int_delay + 1) & MAX_DELAY_MASK];

        match mode {
            InterpolationMode::Linear => y1 + (y2 - y1) * frac,
            InterpolationMode::CubicHermite => {
                let y0 = self.buffer[base_idx.wrapping_sub(int_delay - 1) & MAX_DELAY_MASK];
                let y3 = self.buffer[base_idx.wrapping_sub(int_delay + 2) & MAX_DELAY_MASK];
                let c0 = y1;
                let c1 = 0.5 * (y2 - y0);
                let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
                let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
                ((c3 * frac + c2) * frac + c1) * frac + c0
            }
            InterpolationMode::Lagrange4 => {
                let y0 = self.buffer[base_idx.wrapping_sub(int_delay - 1) & MAX_DELAY_MASK];
                let y3 = self.buffer[base_idx.wrapping_sub(int_delay + 2) & MAX_DELAY_MASK];
                let w0 = -frac * (frac - 1.0) * (frac - 2.0) / 6.0;
                let w1 = (frac + 1.0) * (frac - 1.0) * (frac - 2.0) / 2.0;
                let w2 = -(frac + 1.0) * frac * (frac - 2.0) / 2.0;
                let w3 = (frac + 1.0) * frac * (frac - 1.0) / 6.0;
                w0 * y0 + w1 * y1 + w2 * y2 + w3 * y3
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleDcBlocker {
    prev_in: f64,
    prev_out: f64,
    r: f64,
}

impl OnePoleDcBlocker {
    fn new(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        Self {
            prev_in: 0.0,
            prev_out: 0.0,
            r: dc_blocker_r(cutoff_hz, sample_rate_hz),
        }
    }

    fn set_cutoff(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        self.r = dc_blocker_r(cutoff_hz, sample_rate_hz);
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    fn process(&mut self, x: f64) -> f64 {
        let y = x - self.prev_in + self.r * self.prev_out;
        self.prev_in = flush_denormal(x);
        self.prev_out = flush_denormal(y);
        self.prev_out
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleLowpass {
    state: f64,
    coeff: f64,
}

impl OnePoleLowpass {
    fn new(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        Self {
            state: 0.0,
            coeff: lowpass_coeff(cutoff_hz, sample_rate_hz),
        }
    }

    fn set_cutoff(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        self.coeff = lowpass_coeff(cutoff_hz, sample_rate_hz);
    }

    fn reset(&mut self) {
        self.state = 0.0;
    }

    fn process(&mut self, x: f64) -> f64 {
        let y = self.state + self.coeff * (x - self.state);
        self.state = flush_denormal(y);
        self.state
    }
}

#[derive(Debug, Clone)]
pub struct FlangerThroughZeroTapeDsp {
    config: ThroughZeroFlangerConfig,
    ref_line_l: FractionalDelayLine,
    ref_line_r: FractionalDelayLine,
    mod_line_l: FractionalDelayLine,
    mod_line_r: FractionalDelayLine,
    dc_l: OnePoleDcBlocker,
    dc_r: OnePoleDcBlocker,
    damp_l: OnePoleLowpass,
    damp_r: OnePoleLowpass,
    feedback_state_l: f64,
    feedback_state_r: f64,
    lfo_phase: f64,
    lfo_phase_inc: f64,
    bypass_gain: f64,
    bypass_alpha: f64,
    center_delay_samples: f64,
    depth_samples: f64,
    manual_offset_samples: f64,
    stereo_phase_offset: f64,
    prev_offset_sign_l: i8,
    prev_offset_sign_r: i8,
    telemetry: ThroughZeroTelemetry,
}

impl FlangerThroughZeroTapeDsp {
    pub fn new(config: ThroughZeroFlangerConfig) -> Result<Self, ThroughZeroFlangerError> {
        config.validate()?;
        let center_delay_samples = config.center_delay_ms * 0.001 * config.sample_rate_hz;
        let depth_samples = config.depth_ms * 0.001 * config.sample_rate_hz;
        let manual_offset_samples = config.manual_offset_ms * 0.001 * config.sample_rate_hz;
        let stereo_phase_offset = config.stereo_phase_deg / 360.0;
        let lfo_phase_inc = config.rate_hz / config.sample_rate_hz;
        let bypass_alpha = one_pole_alpha_from_ms(config.bypass_ramp_ms, config.sample_rate_hz);
        let initial_bypass = if config.bypass { 0.0 } else { 1.0 };
        let latency_samples = round_usize(center_delay_samples);

        Ok(Self {
            config,
            ref_line_l: FractionalDelayLine::new(),
            ref_line_r: FractionalDelayLine::new(),
            mod_line_l: FractionalDelayLine::new(),
            mod_line_r: FractionalDelayLine::new(),
            dc_l: OnePoleDcBlocker::new(config.dc_block_hz, config.sample_rate_hz),
            dc_r: OnePoleDcBlocker::new(config.dc_block_hz, config.sample_rate_hz),
            damp_l: OnePoleLowpass::new(config.feedback_damping_hz, config.sample_rate_hz),
            damp_r: OnePoleLowpass::new(config.feedback_damping_hz, config.sample_rate_hz),
            feedback_state_l: 0.0,
            feedback_state_r: 0.0,
            lfo_phase: 0.0,
            lfo_phase_inc,
            bypass_gain: initial_bypass,
            bypass_alpha,
            center_delay_samples,
            depth_samples,
            manual_offset_samples,
            stereo_phase_offset,
            prev_offset_sign_l: 0,
            prev_offset_sign_r: 0,
            telemetry: ThroughZeroTelemetry {
                current_delay_offset_samples_l: 0.0,
                current_delay_offset_samples_r: 0.0,
                through_zero_crossings_l: 0,
                through_zero_crossings_r: 0,
                at_zero_point_l: false,
                at_zero_point_r: false,
                peak_output_abs: 0.0,
                peak_feedback_abs: 0.0,
                limiter_clamp_count: 0,
                non_finite_sanitized_count: 0,
                latency_samples,
            },
        })
    }

    pub fn from_preset(
        sample_rate_hz: f64,
        preset: ThroughZeroPreset,
    ) -> Result<Self, ThroughZeroFlangerError> {
        Self::new(ThroughZeroFlangerConfig::from_preset(
            sample_rate_hz,
            preset,
        ))
    }

    pub fn config(&self) -> ThroughZeroFlangerConfig {
        self.config
    }

    pub fn latency_samples(&self) -> usize {
        self.telemetry.latency_samples
    }

    pub fn telemetry(&self) -> ThroughZeroTelemetry {
        self.telemetry
    }

    pub fn set_config(
        &mut self,
        config: ThroughZeroFlangerConfig,
    ) -> Result<(), ThroughZeroFlangerError> {
        config.validate()?;
        self.config = config;
        self.center_delay_samples = config.center_delay_ms * 0.001 * config.sample_rate_hz;
        self.depth_samples = config.depth_ms * 0.001 * config.sample_rate_hz;
        self.manual_offset_samples = config.manual_offset_ms * 0.001 * config.sample_rate_hz;
        self.stereo_phase_offset = config.stereo_phase_deg / 360.0;
        self.lfo_phase_inc = config.rate_hz / config.sample_rate_hz;
        self.bypass_alpha = one_pole_alpha_from_ms(config.bypass_ramp_ms, config.sample_rate_hz);
        self.dc_l
            .set_cutoff(config.dc_block_hz, config.sample_rate_hz);
        self.dc_r
            .set_cutoff(config.dc_block_hz, config.sample_rate_hz);
        self.damp_l
            .set_cutoff(config.feedback_damping_hz, config.sample_rate_hz);
        self.damp_r
            .set_cutoff(config.feedback_damping_hz, config.sample_rate_hz);
        self.telemetry.latency_samples = round_usize(self.center_delay_samples);
        Ok(())
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
    }

    pub fn reset(&mut self) {
        self.ref_line_l.reset();
        self.ref_line_r.reset();
        self.mod_line_l.reset();
        self.mod_line_r.reset();
        self.dc_l.reset();
        self.dc_r.reset();
        self.damp_l.reset();
        self.damp_r.reset();
        self.feedback_state_l = 0.0;
        self.feedback_state_r = 0.0;
        self.lfo_phase = 0.0;
        self.bypass_gain = if self.config.bypass { 0.0 } else { 1.0 };
        self.prev_offset_sign_l = 0;
        self.prev_offset_sign_r = 0;
        let latency_samples = self.telemetry.latency_samples;
        self.telemetry = ThroughZeroTelemetry {
            current_delay_offset_samples_l: 0.0,
            current_delay_offset_samples_r: 0.0,
            through_zero_crossings_l: 0,
            through_zero_crossings_r: 0,
            at_zero_point_l: false,
            at_zero_point_r: false,
            peak_output_abs: 0.0,
            peak_feedback_abs: 0.0,
            limiter_clamp_count: 0,
            non_finite_sanitized_count: 0,
            latency_samples,
        };
    }

    pub fn process_mono(&mut self, input: f64) -> f64 {
        let (out_l, _out_r) = self.process_stereo(input, input);
        out_l
    }

    pub fn process_stereo(&mut self, left: f64, right: f64) -> (f64, f64) {
        let (in_l, bad_l) = sanitize_sample(left);
        let (in_r, bad_r) = sanitize_sample(right);
        if bad_l {
            self.telemetry.non_finite_sanitized_count =
                self.telemetry.non_finite_sanitized_count.saturating_add(1);
        }
        if bad_r {
            self.telemetry.non_finite_sanitized_count =
                self.telemetry.non_finite_sanitized_count.saturating_add(1);
        }

        let phase_l = self.lfo_phase;
        let phase_r = wrap_phase_unit(self.lfo_phase + self.stereo_phase_offset);
        let lfo_l = eval_lfo(self.config.waveform, phase_l);
        let lfo_r = eval_lfo(self.config.waveform, phase_r);
        self.lfo_phase = wrap_phase_unit(self.lfo_phase + self.lfo_phase_inc);

        let raw_offset_l = self.manual_offset_samples + self.depth_samples * lfo_l;
        let raw_offset_r = self.manual_offset_samples + self.depth_samples * lfo_r;
        let mod_delay_l = clamp_f64(
            self.center_delay_samples + raw_offset_l,
            MIN_FRAC_DELAY,
            MAX_FRAC_DELAY,
        );
        let mod_delay_r = clamp_f64(
            self.center_delay_samples + raw_offset_r,
            MIN_FRAC_DELAY,
            MAX_FRAC_DELAY,
        );
        let eff_offset_l = mod_delay_l - self.center_delay_samples;
        let eff_offset_r = mod_delay_r - self.center_delay_samples;

        self.track_zero_crossing(eff_offset_l, eff_offset_r);

        let fb_in_l = self.config.feedback * self.feedback_state_l
            + self.config.cross_feedback * self.feedback_state_r;
        let fb_in_r = self.config.feedback * self.feedback_state_r
            + self.config.cross_feedback * self.feedback_state_l;

        let drive_l = in_l + fb_in_l;
        let drive_r = in_r + fb_in_r;

        self.ref_line_l.write_sample(in_l);
        self.ref_line_r.write_sample(in_r);
        self.mod_line_l.write_sample(drive_l);
        self.mod_line_r.write_sample(drive_r);

        let ref_out_l = self
            .ref_line_l
            .read_fractional(self.center_delay_samples, self.config.interpolation);
        let ref_out_r = self
            .ref_line_r
            .read_fractional(self.center_delay_samples, self.config.interpolation);
        let raw_mod_out_l = self
            .mod_line_l
            .read_fractional(mod_delay_l, self.config.interpolation);
        let raw_mod_out_r = self
            .mod_line_r
            .read_fractional(mod_delay_r, self.config.interpolation);

        let fb_cond_l = self.damp_l.process(self.dc_l.process(raw_mod_out_l));
        let fb_cond_r = self.damp_r.process(self.dc_r.process(raw_mod_out_r));

        let (limited_l, clamped_l) = self.apply_soft_limiter(fb_cond_l);
        let (limited_r, clamped_r) = self.apply_soft_limiter(fb_cond_r);
        if clamped_l {
            self.telemetry.limiter_clamp_count =
                self.telemetry.limiter_clamp_count.saturating_add(1);
        }
        if clamped_r {
            self.telemetry.limiter_clamp_count =
                self.telemetry.limiter_clamp_count.saturating_add(1);
        }

        self.feedback_state_l = flush_denormal(limited_l);
        self.feedback_state_r = flush_denormal(limited_r);

        let peak_fb = max_f64(
            abs_f64(self.feedback_state_l),
            abs_f64(self.feedback_state_r),
        );
        if peak_fb > self.telemetry.peak_feedback_abs {
            self.telemetry.peak_feedback_abs = peak_fb;
        }

        let pol = match self.config.polarity {
            PolarityMode::Positive => 1.0,
            PolarityMode::Inverted => -1.0,
        };
        let wet_l = pol * raw_mod_out_l;
        let wet_r = pol * raw_mod_out_r;

        let (dry_gain, wet_gain) = compute_mix_gains(self.config.mix, self.config.mix_law);
        let processed_l = dry_gain * ref_out_l + wet_gain * wet_l;
        let processed_r = dry_gain * ref_out_r + wet_gain * wet_r;

        let target_bypass = if self.config.bypass { 0.0 } else { 1.0 };
        self.bypass_gain += self.bypass_alpha * (target_bypass - self.bypass_gain);
        self.bypass_gain = clamp_f64(self.bypass_gain, 0.0, 1.0);

        let raw_out_l = ref_out_l + self.bypass_gain * (processed_l - ref_out_l);
        let raw_out_r = ref_out_r + self.bypass_gain * (processed_r - ref_out_r);

        let (out_l, out_bad_l) = sanitize_sample(raw_out_l);
        let (out_r, out_bad_r) = sanitize_sample(raw_out_r);
        if out_bad_l {
            self.telemetry.non_finite_sanitized_count =
                self.telemetry.non_finite_sanitized_count.saturating_add(1);
        }
        if out_bad_r {
            self.telemetry.non_finite_sanitized_count =
                self.telemetry.non_finite_sanitized_count.saturating_add(1);
        }

        let peak_out = max_f64(abs_f64(out_l), abs_f64(out_r));
        if peak_out > self.telemetry.peak_output_abs {
            self.telemetry.peak_output_abs = peak_out;
        }

        (out_l, out_r)
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), ThroughZeroFlangerError> {
        if left.len() != right.len() {
            return Err(ThroughZeroFlangerError::MismatchedBlockLengths);
        }
        let mut idx = 0;
        while idx < left.len() {
            let (out_l, out_r) = self.process_stereo(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(())
    }

    fn apply_soft_limiter(&self, sample: f64) -> (f64, bool) {
        let driven = sample * self.config.saturation_drive;
        let scaled = driven / self.config.soft_limit_ceiling;
        let clamped = abs_f64(scaled) >= 0.95;
        let limited = self.config.soft_limit_ceiling * soft_limit_tanh_rational(scaled);
        (limited, clamped)
    }

    fn track_zero_crossing(&mut self, offset_l: f64, offset_r: f64) {
        self.telemetry.current_delay_offset_samples_l = offset_l;
        self.telemetry.current_delay_offset_samples_r = offset_r;
        self.telemetry.at_zero_point_l = abs_f64(offset_l) <= ZERO_CROSS_EPSILON;
        self.telemetry.at_zero_point_r = abs_f64(offset_r) <= ZERO_CROSS_EPSILON;

        let sign_l = offset_sign(offset_l);
        if sign_l != 0 {
            if self.prev_offset_sign_l != 0 && sign_l != self.prev_offset_sign_l {
                self.telemetry.through_zero_crossings_l =
                    self.telemetry.through_zero_crossings_l.saturating_add(1);
            }
            self.prev_offset_sign_l = sign_l;
        }

        let sign_r = offset_sign(offset_r);
        if sign_r != 0 {
            if self.prev_offset_sign_r != 0 && sign_r != self.prev_offset_sign_r {
                self.telemetry.through_zero_crossings_r =
                    self.telemetry.through_zero_crossings_r.saturating_add(1);
            }
            self.prev_offset_sign_r = sign_r;
        }
    }
}

fn offset_sign(offset: f64) -> i8 {
    if offset > ZERO_CROSS_EPSILON {
        1
    } else if offset < -ZERO_CROSS_EPSILON {
        -1
    } else {
        0
    }
}

fn eval_lfo(waveform: LfoWaveform, phase: f64) -> f64 {
    let p = wrap_phase_unit(phase);
    match waveform {
        LfoWaveform::Sine => sin_unit(p),
        LfoWaveform::Cosine => sin_unit(wrap_phase_unit(p + 0.25)),
        LfoWaveform::Triangle => triangle_unit(p),
        LfoWaveform::TapeDrift => {
            0.72 * sin_unit(p) + 0.28 * sin_unit(wrap_phase_unit(p * 2.0 + 0.17))
        }
    }
}

fn compute_mix_gains(mix: f64, law: MixLaw) -> (f64, f64) {
    let m = clamp_f64(mix, 0.0, 1.0);
    match law {
        MixLaw::Linear => (1.0 - m, m),
        MixLaw::EqualPower => {
            let angle = m * 0.25;
            let dry = sin_unit(wrap_phase_unit(0.25 - angle));
            let wet = sin_unit(angle);
            (dry, wet)
        }
    }
}

fn dc_blocker_r(cutoff_hz: f64, sample_rate_hz: f64) -> f64 {
    let r = 1.0 - TAU_F64 * cutoff_hz / sample_rate_hz;
    clamp_f64(r, 0.5, 0.9999)
}

fn lowpass_coeff(cutoff_hz: f64, sample_rate_hz: f64) -> f64 {
    let norm = clamp_f64(TAU_F64 * cutoff_hz / sample_rate_hz, 0.0001, 20.0);
    let alpha = 1.0 - exp_approx_f64(-norm);
    clamp_f64(alpha, 0.0001, 1.0)
}

fn one_pole_alpha_from_ms(ramp_ms: f64, sample_rate_hz: f64) -> f64 {
    let samples = max_f64(ramp_ms * 0.001 * sample_rate_hz, 1.0);
    clamp_f64(1.0 - exp_approx_f64(-1.0 / samples), 0.0001, 1.0)
}

fn sanitize_sample(value: f64) -> (f64, bool) {
    if !value.is_finite() {
        (0.0, true)
    } else {
        (flush_denormal(value), false)
    }
}

fn flush_denormal(value: f64) -> f64 {
    if abs_f64(value) < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

fn clamp_f64(x: f64, low: f64, high: f64) -> f64 {
    if x < low {
        low
    } else if x > high {
        high
    } else {
        x
    }
}

fn floor_f64(x: f64) -> f64 {
    let truncated = x as i64;
    let as_f64 = truncated as f64;
    if as_f64 > x { as_f64 - 1.0 } else { as_f64 }
}

fn round_usize(x: f64) -> usize {
    if x <= 0.0 {
        0
    } else {
        floor_f64(x + 0.5) as usize
    }
}

fn wrap_phase_unit(phase: f64) -> f64 {
    let wrapped = phase - floor_f64(phase);
    if wrapped < 0.0 {
        wrapped + 1.0
    } else if wrapped >= 1.0 {
        wrapped - 1.0
    } else {
        wrapped
    }
}

fn triangle_unit(phase: f64) -> f64 {
    if phase < 0.25 {
        phase * 4.0
    } else if phase < 0.75 {
        2.0 - phase * 4.0
    } else {
        phase * 4.0 - 4.0
    }
}

fn sin_unit(phase: f64) -> f64 {
    let mut x = phase * TAU_F64;
    if x > PI_F64 {
        x -= TAU_F64;
    }
    let half_pi = 0.5 * PI_F64;
    if x > half_pi {
        x = PI_F64 - x;
    } else if x < -half_pi {
        x = -PI_F64 - x;
    }
    let x2 = x * x;
    let x3 = x2 * x;
    let x5 = x3 * x2;
    let x7 = x5 * x2;
    let x9 = x7 * x2;
    x - x3 / 6.0 + x5 / 120.0 - x7 / 5_040.0 + x9 / 362_880.0
}

fn exp_approx_f64(x: f64) -> f64 {
    let clamped = clamp_f64(x, -40.0, 40.0);
    let k = floor_f64(clamped / LN2_F64 + 0.5) as i32;
    let r = clamped - (k as f64) * LN2_F64;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r3 * r;
    let r5 = r4 * r;
    let r6 = r5 * r;
    let mut poly = 1.0 + r + r2 * 0.5 + r3 / 6.0 + r4 / 24.0 + r5 / 120.0 + r6 / 720.0;
    if k > 0 {
        let mut i = 0;
        while i < k {
            poly *= 2.0;
            i += 1;
        }
    } else if k < 0 {
        let mut i = 0;
        while i < -k {
            poly *= 0.5;
            i += 1;
        }
    }
    poly
}

fn soft_limit_tanh_rational(x: f64) -> f64 {
    if x >= 3.0 {
        1.0
    } else if x <= -3.0 {
        -1.0
    } else {
        let x2 = x * x;
        x * (27.0 + x2) / (27.0 + 9.0 * x2)
    }
}

#[cfg(test)]
mod tests;
