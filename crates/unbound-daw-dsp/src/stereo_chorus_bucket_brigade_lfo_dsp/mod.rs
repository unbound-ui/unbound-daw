#![cfg_attr(not(test), no_std)]

use core::fmt;

const DELAY_BUFFER_LEN: usize = 8192;
const DELAY_BUFFER_MASK: usize = DELAY_BUFFER_LEN - 1;
const MIN_DELAY_SAMPLES: f64 = 4.0;
const MAX_DELAY_GUARD_SAMPLES: f64 = 8.0;
const MIN_SAMPLE_RATE_HZ: f64 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384000.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-24;
const BUTTERWORTH_Q_STAGE1: f64 = 0.541196100146197;
const BUTTERWORTH_Q_STAGE2: f64 = 1.3065629648763766;
const SMOOTHER_TIME_MS: f64 = 12.0;
const COMPANDER_ATTACK_MS: f64 = 8.0;
const COMPANDER_RELEASE_MS: f64 = 90.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BbdChorusError {
    InvalidSampleRate,
    InvalidBaseDelayMs,
    InvalidModDepthMs,
    InvalidDelaySpan,
    InvalidLfoRateHz,
    InvalidFeedback,
    InvalidCutoffHz,
    InvalidPreEmphasisDb,
    InvalidDrive,
    InvalidStereoWidth,
    InvalidWetMix,
    InvalidOutputTrimDb,
    InvalidBbdClockRatio,
    InvalidCompanderAmount,
    BufferLengthMismatch,
    EmptyBuffer,
    NonFiniteInput,
}

impl BbdChorusError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效：必须位于 8000 至 384000 赫兹之间",
            Self::InvalidBaseDelayMs => "基础延迟时间无效：必须位于 0.5 至 30.0 毫秒之间",
            Self::InvalidModDepthMs => "调制深度无效：必须位于 0.0 至 15.0 毫秒之间",
            Self::InvalidDelaySpan => "延迟总跨度超限：基础延迟与调制深度超出栈缓冲有效范围",
            Self::InvalidLfoRateHz => "低频振荡器频率无效：必须位于 0.02 至 20.0 赫兹之间",
            Self::InvalidFeedback => "反馈系数无效：单路与交叉反馈绝对值之和不得超过 0.95",
            Self::InvalidCutoffHz => "滤波截止频率无效：必须为正数且低于奈奎斯特频率的 0.48 倍",
            Self::InvalidPreEmphasisDb => "预加重增益无效：必须位于 -6.0 至 12.0 分贝之间",
            Self::InvalidDrive => "软饱和驱动量无效：必须位于 0.1 至 6.0 之间",
            Self::InvalidStereoWidth => "立体声宽度无效：必须位于 0.0 至 2.0 之间",
            Self::InvalidWetMix => "干湿混合比无效：必须位于 0.0 至 1.0 之间",
            Self::InvalidOutputTrimDb => "输出微调增益无效：必须位于 -24.0 至 12.0 分贝之间",
            Self::InvalidBbdClockRatio => "斗链时钟过采样比无效：必须位于 0.25 至 1.0 之间",
            Self::InvalidCompanderAmount => "压扩器强度无效：必须位于 0.0 至 1.0 之间",
            Self::BufferLengthMismatch => "输入或输出声道缓冲区长度不一致",
            Self::EmptyBuffer => "音频处理缓冲区不能为空",
            Self::NonFiniteInput => "输入音频包含非有限浮点数值",
        }
    }
}

impl fmt::Display for BbdChorusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LfoWaveform {
    Sine,
    Triangle,
    BlendedSineTriangle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuadraturePhaseMode {
    Quadrature90,
    Inverted180,
    DualTapQuad,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BbdStageModel {
    Mn3007Stages1024,
    Mn3207Stages1024,
    Mn3005Stages4096,
}

impl BbdStageModel {
    fn analog_profile(self) -> (f64, f64, f64) {
        match self {
            Self::Mn3007Stages1024 => (0.035, 1.0, 1.0),
            Self::Mn3207Stages1024 => (0.055, 1.22, 0.92),
            Self::Mn3005Stages4096 => (0.025, 0.88, 0.84),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoFrame {
    pub left: f64,
    pub right: f64,
}

impl StereoFrame {
    pub fn new(left: f64, right: f64) -> Self {
        Self { left, right }
    }

    pub fn silence() -> Self {
        Self::new(0.0, 0.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BbdChorusConfig {
    pub sample_rate_hz: f64,
    pub base_delay_ms: f64,
    pub mod_depth_ms: f64,
    pub lfo_rate_hz: f64,
    pub waveform: LfoWaveform,
    pub phase_mode: QuadraturePhaseMode,
    pub stage_model: BbdStageModel,
    pub feedback: f64,
    pub cross_feedback: f64,
    pub pre_emphasis_hz: f64,
    pub pre_emphasis_db: f64,
    pub anti_alias_cutoff_hz: f64,
    pub reconstruct_cutoff_hz: f64,
    pub saturation_drive: f64,
    pub stereo_width: f64,
    pub wet_mix: f64,
    pub output_trim_db: f64,
    pub bbd_clock_ratio: f64,
    pub compander_amount: f64,
}

impl BbdChorusConfig {
    pub fn vintage_juno_60(sample_rate_hz: f64) -> Self {
        let cap = (sample_rate_hz * 0.42).clamp(2000.0, 12500.0);
        Self {
            sample_rate_hz,
            base_delay_ms: 4.6,
            mod_depth_ms: 2.1,
            lfo_rate_hz: 0.52,
            waveform: LfoWaveform::Triangle,
            phase_mode: QuadraturePhaseMode::Inverted180,
            stage_model: BbdStageModel::Mn3007Stages1024,
            feedback: 0.14,
            cross_feedback: 0.04,
            pre_emphasis_hz: 2400.0,
            pre_emphasis_db: 4.5,
            anti_alias_cutoff_hz: cap.min(10500.0),
            reconstruct_cutoff_hz: cap.min(9200.0),
            saturation_drive: 1.35,
            stereo_width: 1.25,
            wet_mix: 0.5,
            output_trim_db: 0.0,
            bbd_clock_ratio: 0.85,
            compander_amount: 0.35,
        }
    }

    pub fn dimension_quadrature(sample_rate_hz: f64) -> Self {
        let cap = (sample_rate_hz * 0.42).clamp(2000.0, 13000.0);
        Self {
            base_delay_ms: 6.2,
            mod_depth_ms: 2.6,
            lfo_rate_hz: 0.38,
            waveform: LfoWaveform::Sine,
            phase_mode: QuadraturePhaseMode::Quadrature90,
            feedback: 0.18,
            cross_feedback: -0.08,
            pre_emphasis_hz: 2800.0,
            pre_emphasis_db: 3.5,
            anti_alias_cutoff_hz: cap.min(11000.0),
            reconstruct_cutoff_hz: cap.min(9800.0),
            saturation_drive: 1.2,
            stereo_width: 1.4,
            wet_mix: 0.48,
            bbd_clock_ratio: 0.9,
            compander_amount: 0.4,
            ..Self::vintage_juno_60(sample_rate_hz)
        }
    }

    pub fn deep_mn3005_ensemble(sample_rate_hz: f64) -> Self {
        let cap = (sample_rate_hz * 0.40).clamp(1800.0, 10500.0);
        Self {
            base_delay_ms: 11.5,
            mod_depth_ms: 4.8,
            lfo_rate_hz: 0.78,
            waveform: LfoWaveform::BlendedSineTriangle,
            phase_mode: QuadraturePhaseMode::DualTapQuad,
            stage_model: BbdStageModel::Mn3005Stages4096,
            feedback: 0.32,
            cross_feedback: 0.12,
            pre_emphasis_hz: 2100.0,
            pre_emphasis_db: 5.5,
            anti_alias_cutoff_hz: cap.min(8600.0),
            reconstruct_cutoff_hz: cap.min(7600.0),
            saturation_drive: 1.65,
            stereo_width: 1.5,
            wet_mix: 0.55,
            output_trim_db: -0.5,
            bbd_clock_ratio: 0.72,
            compander_amount: 0.5,
            ..Self::vintage_juno_60(sample_rate_hz)
        }
    }

    pub fn validate(&self) -> Result<(), BbdChorusError> {
        use BbdChorusError as E;
        let max_delay_ms = max_delay_ms_for_sample_rate(self.sample_rate_hz)?;
        let min_delay_ms = (MIN_DELAY_SAMPLES * 1000.0) / self.sample_rate_hz;
        let max_fc = self.sample_rate_hz * 0.48;
        let checks = [
            (self.base_delay_ms, 0.5, 30.0, E::InvalidBaseDelayMs),
            (self.mod_depth_ms, 0.0, 15.0, E::InvalidModDepthMs),
            (self.lfo_rate_hz, 0.02, 20.0, E::InvalidLfoRateHz),
            (self.pre_emphasis_hz, 20.0, max_fc, E::InvalidCutoffHz),
            (self.anti_alias_cutoff_hz, 20.0, max_fc, E::InvalidCutoffHz),
            (self.reconstruct_cutoff_hz, 20.0, max_fc, E::InvalidCutoffHz),
            (self.pre_emphasis_db, -6.0, 12.0, E::InvalidPreEmphasisDb),
            (self.saturation_drive, 0.1, 6.0, E::InvalidDrive),
            (self.stereo_width, 0.0, 2.0, E::InvalidStereoWidth),
            (self.wet_mix, 0.0, 1.0, E::InvalidWetMix),
            (self.output_trim_db, -24.0, 12.0, E::InvalidOutputTrimDb),
            (self.bbd_clock_ratio, 0.25, 1.0, E::InvalidBbdClockRatio),
            (self.compander_amount, 0.0, 1.0, E::InvalidCompanderAmount),
        ];
        for (v, lo, hi, err) in checks {
            if !v.is_finite() || v < lo || v > hi {
                return Err(err);
            }
        }
        if self.base_delay_ms + self.mod_depth_ms > max_delay_ms
            || self.base_delay_ms - self.mod_depth_ms < min_delay_ms
        {
            return Err(E::InvalidDelaySpan);
        }
        if !self.feedback.is_finite()
            || !self.cross_feedback.is_finite()
            || abs_f64(self.feedback) + abs_f64(self.cross_feedback) > 0.95
        {
            return Err(E::InvalidFeedback);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BbdChorusSnapshot {
    pub lfo_phase: f64,
    pub left_delay_ms: f64,
    pub right_delay_ms: f64,
    pub left_mod_value: f64,
    pub right_mod_value: f64,
    pub wet_peak_left: f64,
    pub wet_peak_right: f64,
    pub processed_frames: u64,
    pub stage_model: BbdStageModel,
}

impl BbdChorusSnapshot {
    fn initial(c: &BbdChorusConfig) -> Self {
        Self {
            lfo_phase: 0.0,
            left_delay_ms: c.base_delay_ms,
            right_delay_ms: c.base_delay_ms,
            left_mod_value: 0.0,
            right_mod_value: 0.0,
            wet_peak_left: 0.0,
            wet_peak_right: 0.0,
            processed_frames: 0,
            stage_model: c.stage_model,
        }
    }
}

pub fn max_delay_ms_for_sample_rate(sample_rate_hz: f64) -> Result<f64, BbdChorusError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(BbdChorusError::InvalidSampleRate);
    }
    Ok((((DELAY_BUFFER_LEN as f64) - MAX_DELAY_GUARD_SAMPLES) * 1000.0) / sample_rate_hz)
}

pub fn evaluate_cubic_hermite(y_m1: f64, y0: f64, y1: f64, y2: f64, frac: f64) -> f64 {
    let t = frac.clamp(0.0, 1.0);
    let c1 = 0.5 * (y1 - y_m1);
    let c2 = y_m1 - 2.5 * y0 + 2.0 * y1 - 0.5 * y2;
    let c3 = 0.5 * (y2 - y_m1) + 1.5 * (y0 - y1);
    ((c3 * t + c2) * t + c1) * t + y0
}

pub fn evaluate_lfo_sample(phase: f64, waveform: LfoWaveform) -> f64 {
    let p = wrap_phase(phase);
    let s = approx_sin(p * core::f64::consts::TAU);
    let t = if p < 0.25 {
        4.0 * p
    } else if p < 0.75 {
        2.0 - 4.0 * p
    } else {
        4.0 * p - 4.0
    };
    match waveform {
        LfoWaveform::Sine => s,
        LfoWaveform::Triangle => t,
        LfoWaveform::BlendedSineTriangle => 0.35 * s + 0.65 * t,
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadFilter {
    c: [f64; 5],
    z1: f64,
    z2: f64,
}

impl BiquadFilter {
    fn bypass() -> Self {
        Self {
            c: [1.0, 0.0, 0.0, 0.0, 0.0],
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn set_norm(&mut self, b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) {
        let inv = 1.0 / a0;
        self.c = [b0 * inv, b1 * inv, b2 * inv, a1 * inv, a2 * inv];
    }

    fn set_lowpass(&mut self, sr: f64, cutoff_hz: f64, q: f64) {
        let w = core::f64::consts::TAU * cutoff_hz.clamp(20.0, sr * 0.48) / sr;
        let (sw, cw) = (approx_sin(w), approx_sin(w + core::f64::consts::FRAC_PI_2));
        let alpha = sw / (2.0 * q.max(0.1));
        let omc = 1.0 - cw;
        self.set_norm(
            omc * 0.5,
            omc,
            omc * 0.5,
            1.0 + alpha,
            -2.0 * cw,
            1.0 - alpha,
        );
    }

    fn set_high_shelf(&mut self, sr: f64, shelf_hz: f64, gain_db: f64) {
        if abs_f64(gain_db) < 1.0e-6 {
            self.c = [1.0, 0.0, 0.0, 0.0, 0.0];
            return;
        }
        let amp = approx_exp(gain_db * core::f64::consts::LN_10 / 40.0);
        let w = core::f64::consts::TAU * shelf_hz.clamp(40.0, sr * 0.45) / sr;
        let (sw, cw) = (approx_sin(w), approx_sin(w + core::f64::consts::FRAC_PI_2));
        let tsa = approx_sqrt(amp) * sw * approx_sqrt(2.0);
        let (ap1, am1) = (amp + 1.0, amp - 1.0);
        self.set_norm(
            amp * (ap1 + am1 * cw + tsa),
            -2.0 * amp * (am1 + ap1 * cw),
            amp * (ap1 + am1 * cw - tsa),
            ap1 - am1 * cw + tsa,
            2.0 * (am1 - ap1 * cw),
            ap1 - am1 * cw - tsa,
        );
    }

    fn set_highpass_dc_blocker(&mut self, sr: f64, cutoff_hz: f64) {
        let w = core::f64::consts::TAU * cutoff_hz.clamp(4.0, sr * 0.1) / sr;
        let (sw, cw) = (approx_sin(w), approx_sin(w + core::f64::consts::FRAC_PI_2));
        let alpha = sw / approx_sqrt(2.0);
        let opc = 1.0 + cw;
        self.set_norm(
            opc * 0.5,
            -opc,
            opc * 0.5,
            1.0 + alpha,
            -2.0 * cw,
            1.0 - alpha,
        );
    }

    fn process(&mut self, x: f64) -> f64 {
        let y = self.c[0] * x + self.z1;
        self.z1 = flush_denormal(self.c[1] * x - self.c[3] * y + self.z2);
        self.z2 = flush_denormal(self.c[2] * x - self.c[4] * y);
        flush_denormal(y)
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
struct FixedStackDelayLine {
    buffer: [f64; DELAY_BUFFER_LEN],
    write_index: usize,
}

impl FixedStackDelayLine {
    fn new() -> Self {
        Self {
            buffer: [0.0; DELAY_BUFFER_LEN],
            write_index: 0,
        }
    }

    fn write(&mut self, sample: f64) {
        self.buffer[self.write_index] = flush_denormal(sample);
        self.write_index = (self.write_index + 1) & DELAY_BUFFER_MASK;
    }

    fn read_cubic_hermite(&self, delay_samples: f64) -> f64 {
        let max_d = (DELAY_BUFFER_LEN as f64) - MAX_DELAY_GUARD_SAMPLES;
        let clamped = delay_samples.clamp(MIN_DELAY_SAMPLES, max_d);
        let int_d = floor_non_negative(clamped);
        let frac = clamped - (int_d as f64);
        let idx0 = (self.write_index.wrapping_sub(1 + int_d)) & DELAY_BUFFER_MASK;
        evaluate_cubic_hermite(
            self.buffer[idx0.wrapping_add(1) & DELAY_BUFFER_MASK],
            self.buffer[idx0],
            self.buffer[idx0.wrapping_sub(1) & DELAY_BUFFER_MASK],
            self.buffer[idx0.wrapping_sub(2) & DELAY_BUFFER_MASK],
            frac,
        )
    }

    fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_index = 0;
    }
}

#[derive(Debug, Clone, Copy)]
struct QuadratureLfo {
    phase: f64,
    phase_inc: f64,
    waveform: LfoWaveform,
    phase_mode: QuadraturePhaseMode,
}

impl QuadratureLfo {
    fn new(sr: f64, rate: f64, waveform: LfoWaveform, phase_mode: QuadraturePhaseMode) -> Self {
        Self {
            phase: 0.0,
            phase_inc: rate / sr,
            waveform,
            phase_mode,
        }
    }

    fn update(&mut self, sr: f64, rate: f64, waveform: LfoWaveform, mode: QuadraturePhaseMode) {
        self.phase_inc = rate / sr;
        self.waveform = waveform;
        self.phase_mode = mode;
    }

    fn advance(&mut self) -> (f64, f64) {
        let (p, w) = (self.phase, self.waveform);
        let pair = match self.phase_mode {
            QuadraturePhaseMode::Quadrature90 => {
                (evaluate_lfo_sample(p, w), evaluate_lfo_sample(p + 0.25, w))
            }
            QuadraturePhaseMode::Inverted180 => {
                (evaluate_lfo_sample(p, w), evaluate_lfo_sample(p + 0.5, w))
            }
            QuadraturePhaseMode::DualTapQuad => (
                0.75 * evaluate_lfo_sample(p, w) - 0.25 * evaluate_lfo_sample(p + 0.5, w),
                0.75 * evaluate_lfo_sample(p + 0.25, w) - 0.25 * evaluate_lfo_sample(p + 0.75, w),
            ),
        };
        self.phase = wrap_phase(p + self.phase_inc);
        pair
    }
}

fn pack_targets(c: &BbdChorusConfig) -> [f64; 7] {
    [
        c.base_delay_ms,
        c.mod_depth_ms,
        c.feedback,
        c.cross_feedback,
        c.stereo_width,
        c.wet_mix,
        approx_exp(c.output_trim_db * core::f64::consts::LN_10 / 20.0),
    ]
}

#[derive(Debug, Clone, Copy)]
struct BbdChannelStrip {
    pre_emphasis: BiquadFilter,
    anti_alias: [BiquadFilter; 2],
    delay_line: FixedStackDelayLine,
    reconstruct: [BiquadFilter; 2],
    de_emphasis: BiquadFilter,
    feedback_dc_blocker: BiquadFilter,
    env: f64,
    env_attack: f64,
    env_release: f64,
    bbd_hold_phase: f64,
    bbd_held_sample: f64,
    last_wet_sample: f64,
}

impl BbdChannelStrip {
    fn new(c: &BbdChorusConfig) -> Self {
        let mut strip = Self {
            pre_emphasis: BiquadFilter::bypass(),
            anti_alias: [BiquadFilter::bypass(); 2],
            delay_line: FixedStackDelayLine::new(),
            reconstruct: [BiquadFilter::bypass(); 2],
            de_emphasis: BiquadFilter::bypass(),
            feedback_dc_blocker: BiquadFilter::bypass(),
            env: 0.0,
            env_attack: 0.0,
            env_release: 0.0,
            bbd_hold_phase: 0.0,
            bbd_held_sample: 0.0,
            last_wet_sample: 0.0,
        };
        strip.update_filters(c);
        strip
    }

    fn update_filters(&mut self, c: &BbdChorusConfig) {
        let sr = c.sample_rate_hz;
        let (_, _, bw) = c.stage_model.analog_profile();
        let max_fc = sr * 0.48;
        let aa_fc = (c.anti_alias_cutoff_hz * bw).clamp(200.0, max_fc);
        let rc_fc = (c.reconstruct_cutoff_hz * bw).clamp(200.0, max_fc);
        self.pre_emphasis
            .set_high_shelf(sr, c.pre_emphasis_hz, c.pre_emphasis_db);
        self.de_emphasis
            .set_high_shelf(sr, c.pre_emphasis_hz, -c.pre_emphasis_db);
        self.feedback_dc_blocker.set_highpass_dc_blocker(sr, 16.0);
        self.anti_alias[0].set_lowpass(sr, aa_fc, BUTTERWORTH_Q_STAGE1);
        self.anti_alias[1].set_lowpass(sr, aa_fc, BUTTERWORTH_Q_STAGE2);
        self.reconstruct[0].set_lowpass(sr, rc_fc, BUTTERWORTH_Q_STAGE1);
        self.reconstruct[1].set_lowpass(sr, rc_fc, BUTTERWORTH_Q_STAGE2);
        self.env_attack = smoothing_coeff(sr, COMPANDER_ATTACK_MS);
        self.env_release = smoothing_coeff(sr, COMPANDER_RELEASE_MS);
    }

    fn reset(&mut self) {
        self.pre_emphasis.reset();
        self.anti_alias[0].reset();
        self.anti_alias[1].reset();
        self.delay_line.reset();
        self.reconstruct[0].reset();
        self.reconstruct[1].reset();
        self.de_emphasis.reset();
        self.feedback_dc_blocker.reset();
        self.env = 0.0;
        self.bbd_hold_phase = 0.0;
        self.bbd_held_sample = 0.0;
        self.last_wet_sample = 0.0;
    }

    fn process_sample(
        &mut self,
        dry_input: f64,
        feedback_signal: f64,
        delay_samples: f64,
        c: &BbdChorusConfig,
    ) -> f64 {
        let lvl = abs_f64(dry_input);
        let ec = if lvl > self.env {
            self.env_attack
        } else {
            self.env_release
        };
        self.env = flush_denormal(self.env + ec * (lvl - self.env));
        let (comp_g, exp_g) = if c.compander_amount > 1.0e-6 {
            let root = approx_sqrt(1.0 + 3.0 * self.env);
            (
                1.0 + c.compander_amount * (1.0 / root - 1.0),
                1.0 + c.compander_amount * (root - 1.0),
            )
        } else {
            (1.0, 1.0)
        };

        let (bias, headroom, _) = c.stage_model.analog_profile();
        let eff_drive = c.saturation_drive * headroom;
        let pre = self.pre_emphasis.process(dry_input * comp_g);
        let fb = self.feedback_dc_blocker.process(feedback_signal);
        let norm = approx_tanh(eff_drive).max(1.0e-6);
        let sat =
            flush_denormal((approx_tanh((pre + fb) * eff_drive + bias) - approx_tanh(bias)) / norm);

        let aa1 = self.anti_alias[0].process(sat);
        self.delay_line.write(self.anti_alias[1].process(aa1));
        let delayed = self.delay_line.read_cubic_hermite(delay_samples);
        let clocked = if c.bbd_clock_ratio < 0.999 {
            self.bbd_hold_phase += c.bbd_clock_ratio;
            if self.bbd_hold_phase >= 1.0 {
                self.bbd_hold_phase -= floor_non_negative(self.bbd_hold_phase) as f64;
                self.bbd_held_sample = delayed;
            }
            0.35 * delayed + 0.65 * self.bbd_held_sample
        } else {
            self.bbd_held_sample = delayed;
            delayed
        };

        let rec1 = self.reconstruct[0].process(clocked);
        let rec2 = self.reconstruct[1].process(rec1);
        let wet = flush_denormal(self.de_emphasis.process(rec2) * exp_g);
        self.last_wet_sample = wet;
        wet
    }
}

#[derive(Debug, Clone)]
pub struct StereoBbdChorusProcessor {
    config: BbdChorusConfig,
    left_strip: BbdChannelStrip,
    right_strip: BbdChannelStrip,
    lfo: QuadratureLfo,
    smooth_curr: [f64; 7],
    smooth_targ: [f64; 7],
    smooth_coeff: f64,
    state: BbdChorusSnapshot,
}

impl StereoBbdChorusProcessor {
    pub fn new(config: BbdChorusConfig) -> Result<Self, BbdChorusError> {
        config.validate()?;
        let vals = pack_targets(&config);
        Ok(Self {
            left_strip: BbdChannelStrip::new(&config),
            right_strip: BbdChannelStrip::new(&config),
            lfo: QuadratureLfo::new(
                config.sample_rate_hz,
                config.lfo_rate_hz,
                config.waveform,
                config.phase_mode,
            ),
            smooth_curr: vals,
            smooth_targ: vals,
            smooth_coeff: smoothing_coeff(config.sample_rate_hz, SMOOTHER_TIME_MS),
            state: BbdChorusSnapshot::initial(&config),
            config,
        })
    }

    pub fn config(&self) -> &BbdChorusConfig {
        &self.config
    }

    pub fn reconfigure(&mut self, config: BbdChorusConfig) -> Result<(), BbdChorusError> {
        config.validate()?;
        let sr_changed = abs_f64(self.config.sample_rate_hz - config.sample_rate_hz) > 1.0e-6;
        self.config = config;
        self.state.stage_model = config.stage_model;
        self.left_strip.update_filters(&config);
        self.right_strip.update_filters(&config);
        self.lfo.update(
            config.sample_rate_hz,
            config.lfo_rate_hz,
            config.waveform,
            config.phase_mode,
        );
        if sr_changed {
            self.left_strip.reset();
            self.right_strip.reset();
            self.smooth_coeff = smoothing_coeff(config.sample_rate_hz, SMOOTHER_TIME_MS);
        }
        self.smooth_targ = pack_targets(&config);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left_strip.reset();
        self.right_strip.reset();
        self.lfo.phase = 0.0;
        let vals = pack_targets(&self.config);
        self.smooth_curr = vals;
        self.smooth_targ = vals;
        self.state = BbdChorusSnapshot::initial(&self.config);
    }

    pub fn process_frame(&mut self, left: f64, right: f64) -> Result<StereoFrame, BbdChorusError> {
        if !left.is_finite() || !right.is_finite() {
            return Err(BbdChorusError::NonFiniteInput);
        }
        for i in 0..7 {
            self.smooth_curr[i] += self.smooth_coeff * (self.smooth_targ[i] - self.smooth_curr[i]);
        }
        let [base_ms, depth_ms, fb, xfb, width, wet_mix, out_trim] = self.smooth_curr;
        let (mod_l, mod_r) = self.lfo.advance();
        let (delay_l_ms, delay_r_ms) = (base_ms + depth_ms * mod_l, base_ms + depth_ms * mod_r);
        let scale = self.config.sample_rate_hz * 0.001;

        let (prev_l, prev_r) = (
            self.left_strip.last_wet_sample,
            self.right_strip.last_wet_sample,
        );
        let raw_l = self.left_strip.process_sample(
            left,
            fb * prev_l + xfb * prev_r,
            delay_l_ms * scale,
            &self.config,
        );
        let raw_r = self.right_strip.process_sample(
            right,
            fb * prev_r + xfb * prev_l,
            delay_r_ms * scale,
            &self.config,
        );

        let mid = 0.5 * (raw_l + raw_r);
        let side = 0.5 * (raw_l - raw_r) * width;
        let (wide_l, wide_r) = (mid + side, mid - side);
        let dry_g = 1.0 - wet_mix;

        self.state.lfo_phase = self.lfo.phase;
        self.state.left_delay_ms = delay_l_ms;
        self.state.right_delay_ms = delay_r_ms;
        self.state.left_mod_value = mod_l;
        self.state.right_mod_value = mod_r;
        self.state.wet_peak_left = self.state.wet_peak_left.max(abs_f64(wide_l));
        self.state.wet_peak_right = self.state.wet_peak_right.max(abs_f64(wide_r));
        self.state.processed_frames = self.state.processed_frames.saturating_add(1);

        Ok(StereoFrame::new(
            flush_denormal((dry_g * left + wet_mix * wide_l) * out_trim),
            flush_denormal((dry_g * right + wet_mix * wide_r) * out_trim),
        ))
    }

    pub fn process_block(
        &mut self,
        in_left: &[f64],
        in_right: &[f64],
        out_left: &mut [f64],
        out_right: &mut [f64],
    ) -> Result<(), BbdChorusError> {
        let len = in_left.len();
        if len == 0 {
            return Err(BbdChorusError::EmptyBuffer);
        }
        if in_right.len() != len || out_left.len() != len || out_right.len() != len {
            return Err(BbdChorusError::BufferLengthMismatch);
        }
        for i in 0..len {
            let f = self.process_frame(in_left[i], in_right[i])?;
            out_left[i] = f.left;
            out_right[i] = f.right;
        }
        Ok(())
    }

    pub fn process_in_place(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), BbdChorusError> {
        let len = left.len();
        if len == 0 {
            return Err(BbdChorusError::EmptyBuffer);
        }
        if right.len() != len {
            return Err(BbdChorusError::BufferLengthMismatch);
        }
        for i in 0..len {
            let f = self.process_frame(left[i], right[i])?;
            left[i] = f.left;
            right[i] = f.right;
        }
        Ok(())
    }

    pub fn snapshot(&self) -> BbdChorusSnapshot {
        self.state
    }
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn flush_denormal(x: f64) -> f64 {
    if abs_f64(x) < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

fn floor_non_negative(x: f64) -> usize {
    if x <= 0.0 { 0 } else { x as usize }
}

fn floor_signed(x: f64) -> i64 {
    let i = x as i64;
    if x < (i as f64) { i - 1 } else { i }
}

fn wrap_phase(phase: f64) -> f64 {
    let mut p = phase;
    if p >= 1.0 || p < 0.0 {
        p -= (p as i64) as f64;
        if p < 0.0 {
            p += 1.0;
        }
        if p >= 1.0 {
            p -= 1.0;
        }
    }
    p
}

fn smoothing_coeff(sample_rate_hz: f64, time_ms: f64) -> f64 {
    1.0 - approx_exp(-1.0 / (time_ms * 0.001 * sample_rate_hz).max(1.0))
}

fn approx_sin(x: f64) -> f64 {
    let k = floor_signed(x / core::f64::consts::TAU + 0.5) as f64;
    let mut r = x - k * core::f64::consts::TAU;
    if r > core::f64::consts::FRAC_PI_2 {
        r = core::f64::consts::PI - r;
    } else if r < -core::f64::consts::FRAC_PI_2 {
        r = -core::f64::consts::PI - r;
    }
    let r2 = r * r;
    let mut acc = 0.0;
    for t in [
        1.0 / 1307674368000.0,
        1.0 / 6227020800.0,
        1.0 / 39916800.0,
        1.0 / 362880.0,
        1.0 / 5040.0,
        1.0 / 120.0,
        1.0 / 6.0,
    ] {
        acc = t - r2 * acc;
    }
    r * (1.0 - r2 * acc)
}

fn approx_exp(x: f64) -> f64 {
    if x < -700.0 {
        return 0.0;
    }
    if x > 700.0 {
        return f64::from_bits(0x7fe0_0000_0000_0000);
    }
    let k = floor_signed(x / core::f64::consts::LN_2 + 0.5);
    let r = x - (k as f64) * core::f64::consts::LN_2;
    let mut poly = 0.0;
    for c in [
        1.0 / 3628800.0,
        1.0 / 362880.0,
        1.0 / 40320.0,
        1.0 / 5040.0,
        1.0 / 720.0,
        1.0 / 120.0,
        1.0 / 24.0,
        1.0 / 6.0,
        0.5,
        1.0,
        1.0,
    ] {
        poly = poly * r + c;
    }
    poly * f64::from_bits(((k + 1023) as u64) << 52)
}

fn approx_tanh(x: f64) -> f64 {
    if x >= 12.0 {
        return 1.0;
    }
    if x <= -12.0 {
        return -1.0;
    }
    let e2x = approx_exp(2.0 * x);
    (e2x - 1.0) / (e2x + 1.0)
}

fn approx_sqrt(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut g = f64::from_bits((x.to_bits() >> 1) + (0x3ff0_0000_0000_0000 >> 1));
    for _ in 0..6 {
        g = 0.5 * (g + x / g);
    }
    g
}

#[cfg(test)]
mod tests;
