#[cfg(test)]
mod tests;

use core::error::Error;
use core::f64::consts::{FRAC_PI_2, LN_2, LOG2_10, LOG2_E, PI, TAU};
use core::fmt;

const MAX_STAGE_COUNT: usize = 8;
const DENORMAL_FLOOR: f64 = 1e-24;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_RATE_HZ: f32 = 0.01;
const MAX_RATE_HZ: f32 = 20.0;
const MIN_FREQ_HZ: f32 = 20.0;
const MAX_MIN_FREQ_HZ: f32 = 16_000.0;
const MAX_FREQ_HZ: f32 = 20_000.0;
const MAX_FEEDBACK: f32 = 0.95;
const MIN_OUTPUT_TRIM_DB: f32 = -24.0;
const MAX_OUTPUT_TRIM_DB: f32 = 12.0;
const DC_BLOCK_POLE: f64 = 0.995;
const FEEDBACK_DRIVE_GAIN: f64 = 2.4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaserStageCount {
    Two,
    Four,
    Six,
    Eight,
}

impl PhaserStageCount {
    pub fn stage_count(self) -> usize {
        match self {
            Self::Two => 2,
            Self::Four => 4,
            Self::Six => 6,
            Self::Eight => 8,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Two => "二阶相位",
            Self::Four => "四阶相位",
            Self::Six => "六阶相位",
            Self::Eight => "八阶相位",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaserLfoWaveform {
    Sine,
    Triangle,
    RampUp,
    RampDown,
    LogSine,
}

impl PhaserLfoWaveform {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Sine => "正弦波",
            Self::Triangle => "三角波",
            Self::RampUp => "上升锯齿波",
            Self::RampDown => "下降锯齿波",
            Self::LogSine => "对数正弦波",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaserFeedbackMode {
    Positive,
    Negative,
}

impl PhaserFeedbackMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Positive => "正反馈",
            Self::Negative => "负反馈",
        }
    }

    fn sign(self) -> f64 {
        match self {
            Self::Positive => 1.0,
            Self::Negative => -1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaserError {
    InvalidSampleRate,
    InvalidRateHz,
    InvalidMinFreqHz,
    InvalidMaxFreqHz,
    InvalidFreqOrder,
    InvalidDepth,
    InvalidFeedback,
    InvalidStereoPhaseDeg,
    InvalidMix,
    InvalidDrive,
    InvalidOutputTrimDb,
    MismatchedChannelLen,
    NonFiniteInput,
    OddInterleavedLen,
}

impl PhaserError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须是有限数值且位于 8000 至 384000 赫兹之间",
            Self::InvalidRateHz => "调制速率必须是有限数值且位于 0.01 至 20 赫兹之间",
            Self::InvalidMinFreqHz => "扫描下限频率必须是有限数值且位于 20 至 16000 赫兹之间",
            Self::InvalidMaxFreqHz => "扫描上限频率必须是有限数值且位于 20 至 20000 赫兹之间",
            Self::InvalidFreqOrder => "扫描上限频率必须严格高于扫描下限频率",
            Self::InvalidDepth => "调制深度必须是有限数值且位于 0 至 1 之间",
            Self::InvalidFeedback => "反馈强度必须是有限数值且位于 0 至 0.95 之间",
            Self::InvalidStereoPhaseDeg => "立体声相位差必须是有限数值且位于 0 至 360 度之间",
            Self::InvalidMix => "干湿比必须是有限数值且位于 0 至 1 之间",
            Self::InvalidDrive => "模拟驱动必须是有限数值且位于 0 至 1 之间",
            Self::InvalidOutputTrimDb => "输出微调必须是有限数值且位于 -24 至 12 分贝之间",
            Self::MismatchedChannelLen => "左右声道缓冲长度不一致",
            Self::NonFiniteInput => "输入采样包含非有限数值",
            Self::OddInterleavedLen => "交错立体声缓冲长度必须为偶数",
        }
    }
}

impl fmt::Display for PhaserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for PhaserError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaserConfig {
    pub stage_count: PhaserStageCount,
    pub waveform: PhaserLfoWaveform,
    pub feedback_mode: PhaserFeedbackMode,
    pub rate_hz: f32,
    pub min_freq_hz: f32,
    pub max_freq_hz: f32,
    pub depth: f32,
    pub feedback: f32,
    pub stereo_phase_deg: f32,
    pub mix: f32,
    pub analog_drive: f32,
    pub output_trim_db: f32,
    pub bypassed: bool,
}

impl Default for PhaserConfig {
    fn default() -> Self {
        Self {
            stage_count: PhaserStageCount::Eight,
            waveform: PhaserLfoWaveform::Sine,
            feedback_mode: PhaserFeedbackMode::Positive,
            rate_hz: 0.35,
            min_freq_hz: 180.0,
            max_freq_hz: 4_200.0,
            depth: 0.85,
            feedback: 0.55,
            stereo_phase_deg: 90.0,
            mix: 0.5,
            analog_drive: 0.25,
            output_trim_db: 0.0,
            bypassed: false,
        }
    }
}

impl PhaserConfig {
    pub fn validate(&self) -> Result<(), PhaserError> {
        if !self.rate_hz.is_finite() || !(MIN_RATE_HZ..=MAX_RATE_HZ).contains(&self.rate_hz) {
            return Err(PhaserError::InvalidRateHz);
        }
        if !self.min_freq_hz.is_finite()
            || !(MIN_FREQ_HZ..=MAX_MIN_FREQ_HZ).contains(&self.min_freq_hz)
        {
            return Err(PhaserError::InvalidMinFreqHz);
        }
        if !self.max_freq_hz.is_finite() || !(MIN_FREQ_HZ..=MAX_FREQ_HZ).contains(&self.max_freq_hz)
        {
            return Err(PhaserError::InvalidMaxFreqHz);
        }
        if self.max_freq_hz <= self.min_freq_hz {
            return Err(PhaserError::InvalidFreqOrder);
        }
        if !self.depth.is_finite() || !(0.0..=1.0).contains(&self.depth) {
            return Err(PhaserError::InvalidDepth);
        }
        if !self.feedback.is_finite() || !(0.0..=MAX_FEEDBACK).contains(&self.feedback) {
            return Err(PhaserError::InvalidFeedback);
        }
        if !self.stereo_phase_deg.is_finite() || !(0.0..=360.0).contains(&self.stereo_phase_deg) {
            return Err(PhaserError::InvalidStereoPhaseDeg);
        }
        if !self.mix.is_finite() || !(0.0..=1.0).contains(&self.mix) {
            return Err(PhaserError::InvalidMix);
        }
        if !self.analog_drive.is_finite() || !(0.0..=1.0).contains(&self.analog_drive) {
            return Err(PhaserError::InvalidDrive);
        }
        if !self.output_trim_db.is_finite()
            || !(MIN_OUTPUT_TRIM_DB..=MAX_OUTPUT_TRIM_DB).contains(&self.output_trim_db)
        {
            return Err(PhaserError::InvalidOutputTrimDb);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaserTelemetry {
    pub lfo_left: f32,
    pub lfo_right: f32,
    pub cutoff_left_hz: f32,
    pub cutoff_right_hz: f32,
    pub feedback_peak: f32,
    pub output_peak_left: f32,
    pub output_peak_right: f32,
    pub stage_count: u8,
}

impl Default for PhaserTelemetry {
    fn default() -> Self {
        Self {
            lfo_left: 0.0,
            lfo_right: 0.0,
            cutoff_left_hz: 180.0,
            cutoff_right_hz: 180.0,
            feedback_peak: 0.0,
            output_peak_left: 0.0,
            output_peak_right: 0.0,
            stage_count: MAX_STAGE_COUNT as u8,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct AllPassStage {
    x1: f64,
    y1: f64,
}

impl AllPassStage {
    fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }

    fn process(&mut self, input: f64, coeff: f64) -> f64 {
        let out = flush_denormal(coeff * input + self.x1 - coeff * self.y1);
        self.x1 = flush_denormal(input);
        self.y1 = out;
        out
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct DcBlocker {
    x1: f64,
    y1: f64,
}

impl DcBlocker {
    fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let out = flush_denormal(input - self.x1 + DC_BLOCK_POLE * self.y1);
        self.x1 = flush_denormal(input);
        self.y1 = out;
        out
    }
}

#[derive(Debug, Clone)]
pub struct AnalogPhaser8StageDsp {
    sample_rate_hz: f64,
    config: PhaserConfig,
    lfo_phase: f64,
    stages_left: [AllPassStage; MAX_STAGE_COUNT],
    stages_right: [AllPassStage; MAX_STAGE_COUNT],
    feedback_left: f64,
    feedback_right: f64,
    dc_left: DcBlocker,
    dc_right: DcBlocker,
    output_gain: f64,
    telemetry: PhaserTelemetry,
}

impl AnalogPhaser8StageDsp {
    pub fn new(sample_rate_hz: f32, config: PhaserConfig) -> Result<Self, PhaserError> {
        let sr = validate_sample_rate(sample_rate_hz)?;
        config.validate()?;
        let output_gain = db_to_linear(f64::from(config.output_trim_db));
        let mut telemetry = PhaserTelemetry::default();
        telemetry.cutoff_left_hz = config.min_freq_hz;
        telemetry.cutoff_right_hz = config.min_freq_hz;
        telemetry.stage_count = config.stage_count.stage_count() as u8;
        Ok(Self {
            sample_rate_hz: sr,
            config,
            lfo_phase: 0.0,
            stages_left: [AllPassStage::default(); MAX_STAGE_COUNT],
            stages_right: [AllPassStage::default(); MAX_STAGE_COUNT],
            feedback_left: 0.0,
            feedback_right: 0.0,
            dc_left: DcBlocker::default(),
            dc_right: DcBlocker::default(),
            output_gain,
            telemetry,
        })
    }

    pub fn default_at(sample_rate_hz: f32) -> Result<Self, PhaserError> {
        Self::new(sample_rate_hz, PhaserConfig::default())
    }

    pub fn reset(&mut self) {
        self.lfo_phase = 0.0;
        for stage in &mut self.stages_left {
            stage.reset();
        }
        for stage in &mut self.stages_right {
            stage.reset();
        }
        self.feedback_left = 0.0;
        self.feedback_right = 0.0;
        self.dc_left.reset();
        self.dc_right.reset();
        self.telemetry.lfo_left = 0.0;
        self.telemetry.lfo_right = 0.0;
        self.telemetry.cutoff_left_hz = self.config.min_freq_hz;
        self.telemetry.cutoff_right_hz = self.config.min_freq_hz;
        self.telemetry.feedback_peak = 0.0;
        self.telemetry.output_peak_left = 0.0;
        self.telemetry.output_peak_right = 0.0;
        self.telemetry.stage_count = self.config.stage_count.stage_count() as u8;
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f32) -> Result<(), PhaserError> {
        let sr = validate_sample_rate(sample_rate_hz)?;
        self.sample_rate_hz = sr;
        self.reset();
        Ok(())
    }

    pub fn set_config(&mut self, config: PhaserConfig) -> Result<(), PhaserError> {
        config.validate()?;
        self.config = config;
        self.output_gain = db_to_linear(f64::from(config.output_trim_db));
        self.telemetry.stage_count = config.stage_count.stage_count() as u8;
        Ok(())
    }

    pub fn config(&self) -> PhaserConfig {
        self.config
    }

    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz as f32
    }

    pub fn telemetry(&self) -> PhaserTelemetry {
        self.telemetry
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let in_l = flush_denormal(f64::from(left));
        let in_r = flush_denormal(f64::from(right));
        if self.config.bypassed {
            self.telemetry.output_peak_left = in_l.abs() as f32;
            self.telemetry.output_peak_right = in_r.abs() as f32;
            return (in_l as f32, in_r as f32);
        }

        let phase_l = self.lfo_phase;
        let offset = f64::from(self.config.stereo_phase_deg) / 360.0;
        let phase_r = wrap_unit(phase_l + offset);

        let lfo_l = eval_lfo(self.config.waveform, phase_l);
        let lfo_r = eval_lfo(self.config.waveform, phase_r);

        let depth = f64::from(self.config.depth);
        let min_hz = f64::from(self.config.min_freq_hz);
        let max_hz = f64::from(self.config.max_freq_hz).min(self.sample_rate_hz * 0.45);
        let eff_max = if max_hz > min_hz { max_hz } else { min_hz };
        let ratio = eff_max / min_hz;
        let sweep_octaves = core_log2_pos(ratio);

        let norm_l = 0.5 + 0.5 * lfo_l;
        let norm_r = 0.5 + 0.5 * lfo_r;
        let min_bound = f64::from(MIN_FREQ_HZ);
        let max_bound = self.sample_rate_hz * 0.45;
        let cutoff_l =
            (min_hz * core_exp2(sweep_octaves * depth * norm_l)).clamp(min_bound, max_bound);
        let cutoff_r =
            (min_hz * core_exp2(sweep_octaves * depth * norm_r)).clamp(min_bound, max_bound);

        let coeff_l = allpass_coeff(cutoff_l, self.sample_rate_hz);
        let coeff_r = allpass_coeff(cutoff_r, self.sample_rate_hz);

        let fb_gain = f64::from(self.config.feedback) * self.config.feedback_mode.sign();
        let drive = f64::from(self.config.analog_drive);
        let fb_sig_l = apply_analog_drive(self.feedback_left * fb_gain, drive);
        let fb_sig_r = apply_analog_drive(self.feedback_right * fb_gain, drive);

        let mut wet_l = flush_denormal(in_l + fb_sig_l);
        let mut wet_r = flush_denormal(in_r + fb_sig_r);

        let active = self.config.stage_count.stage_count();
        let mut idx = 0;
        while idx < active {
            wet_l = self.stages_left[idx].process(wet_l, coeff_l);
            wet_r = self.stages_right[idx].process(wet_r, coeff_r);
            idx += 1;
        }

        if drive > 0.0 {
            wet_l = self.dc_left.process(wet_l);
            wet_r = self.dc_right.process(wet_r);
        }

        self.feedback_left = flush_denormal(wet_l);
        self.feedback_right = flush_denormal(wet_r);

        let mix = f64::from(self.config.mix);
        let dry = 1.0 - mix;
        let out_l = flush_denormal((in_l * dry + wet_l * mix) * self.output_gain);
        let out_r = flush_denormal((in_r * dry + wet_r * mix) * self.output_gain);

        let inc = f64::from(self.config.rate_hz) / self.sample_rate_hz;
        self.lfo_phase = wrap_unit(self.lfo_phase + inc);

        let fb_peak = max_f64(self.feedback_left.abs(), self.feedback_right.abs());
        self.telemetry = PhaserTelemetry {
            lfo_left: lfo_l as f32,
            lfo_right: lfo_r as f32,
            cutoff_left_hz: cutoff_l as f32,
            cutoff_right_hz: cutoff_r as f32,
            feedback_peak: fb_peak as f32,
            output_peak_left: out_l.abs() as f32,
            output_peak_right: out_r.abs() as f32,
            stage_count: active as u8,
        };

        (out_l as f32, out_r as f32)
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), PhaserError> {
        if left.len() != right.len() {
            return Err(PhaserError::MismatchedChannelLen);
        }
        let mut idx = 0;
        while idx < left.len() {
            if !left[idx].is_finite() || !right[idx].is_finite() {
                return Err(PhaserError::NonFiniteInput);
            }
            let (out_l, out_r) = self.process_frame(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_interleaved_in_place(
        &mut self,
        interleaved: &mut [f32],
    ) -> Result<(), PhaserError> {
        if interleaved.len() % 2 != 0 {
            return Err(PhaserError::OddInterleavedLen);
        }
        let mut idx = 0;
        while idx < interleaved.len() {
            let in_l = interleaved[idx];
            let in_r = interleaved[idx + 1];
            if !in_l.is_finite() || !in_r.is_finite() {
                return Err(PhaserError::NonFiniteInput);
            }
            let (out_l, out_r) = self.process_frame(in_l, in_r);
            interleaved[idx] = out_l;
            interleaved[idx + 1] = out_r;
            idx += 2;
        }
        Ok(())
    }
}

fn validate_sample_rate(sample_rate_hz: f32) -> Result<f64, PhaserError> {
    if !sample_rate_hz.is_finite()
        || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
    {
        return Err(PhaserError::InvalidSampleRate);
    }
    Ok(f64::from(sample_rate_hz))
}

fn flush_denormal(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

fn wrap_unit(phase: f64) -> f64 {
    if !phase.is_finite() {
        return 0.0;
    }
    let trunc = phase as i64;
    let mut wrapped = phase - (trunc as f64);
    if wrapped < 0.0 {
        wrapped += 1.0;
    }
    if wrapped >= 1.0 {
        wrapped -= 1.0;
    }
    wrapped
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a >= b { a } else { b }
}

fn eval_lfo(waveform: PhaserLfoWaveform, phase: f64) -> f64 {
    let p = wrap_unit(phase);
    match waveform {
        PhaserLfoWaveform::Sine => core_sin(p * TAU),
        PhaserLfoWaveform::Triangle => {
            if p < 0.25 {
                4.0 * p
            } else if p < 0.75 {
                2.0 - 4.0 * p
            } else {
                4.0 * p - 4.0
            }
        }
        PhaserLfoWaveform::RampUp => 2.0 * p - 1.0,
        PhaserLfoWaveform::RampDown => 1.0 - 2.0 * p,
        PhaserLfoWaveform::LogSine => {
            let s = 0.5 + 0.5 * core_sin(p * TAU);
            let warped = s * s;
            2.0 * warped - 1.0
        }
    }
}

fn allpass_coeff(cutoff_hz: f64, sample_rate_hz: f64) -> f64 {
    let angle = (PI * cutoff_hz / sample_rate_hz).clamp(1e-5, FRAC_PI_2 - 1e-4);
    let t = core_tan_pos(angle);
    ((t - 1.0) / (t + 1.0)).clamp(-0.999_999, 0.999_999)
}

fn apply_analog_drive(signal: f64, drive: f64) -> f64 {
    if drive <= 0.0 {
        return signal;
    }
    let scaled = signal * (1.0 + drive * FEEDBACK_DRIVE_GAIN);
    let sat = core_tanh(scaled);
    let norm = core_tanh(1.0 + drive * FEEDBACK_DRIVE_GAIN);
    let compensated = sat / norm;
    signal * (1.0 - drive) + compensated * drive
}

fn db_to_linear(db: f64) -> f64 {
    core_exp2(db * (LOG2_10 * 0.05))
}

fn core_sin(x: f64) -> f64 {
    let inv_two_pi = 1.0 / TAU;
    let cycles = (x * inv_two_pi) as i64;
    let mut r = x - (cycles as f64) * TAU;
    if r > PI {
        r -= TAU;
    } else if r < -PI {
        r += TAU;
    }
    let sign = if r < 0.0 {
        r = -r;
        -1.0
    } else {
        1.0
    };
    if r > FRAC_PI_2 {
        r = PI - r;
    }
    let r2 = r * r;
    let poly = 1.0
        + r2 * (-1.0 / 6.0
            + r2 * (1.0 / 120.0
                + r2 * (-1.0 / 5_040.0
                    + r2 * (1.0 / 362_880.0
                        + r2 * (-1.0 / 39_916_800.0
                            + r2 * (1.0 / 6_227_020_800.0
                                + r2 * (-1.0 / 1_307_674_368_000.0
                                    + r2 * (1.0 / 355_687_428_096_000.0))))))));
    sign * r * poly
}

fn core_cos(x: f64) -> f64 {
    core_sin(x + FRAC_PI_2)
}

fn core_tan_pos(x: f64) -> f64 {
    let c = core_cos(x);
    if c.abs() < 1e-6 { 1e6 } else { core_sin(x) / c }
}

fn core_exp2(x: f64) -> f64 {
    let clamped = x.clamp(-64.0, 64.0);
    let trunc = clamped as i64;
    let k = if (trunc as f64) > clamped {
        trunc - 1
    } else {
        trunc
    };
    let frac = clamped - (k as f64);
    let u = frac * LN_2;
    let e_frac = 1.0
        + u * (1.0
            + u * (1.0 / 2.0
                + u * (1.0 / 6.0
                    + u * (1.0 / 24.0
                        + u * (1.0 / 120.0
                            + u * (1.0 / 720.0
                                + u * (1.0 / 5_040.0
                                    + u * (1.0 / 40_320.0 + u * (1.0 / 362_880.0)))))))));
    let pow2_k = f64::from_bits(((k + 1_023) as u64) << 52);
    pow2_k * e_frac
}

fn core_log2_pos(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let bits = x.to_bits();
    let exp_bits = ((bits >> 52) & 0x7FF) as i64;
    let exp = exp_bits - 1_023;
    let mant_bits = (bits & 0x000F_FFFF_FFFF_FFFF) | (1_023_u64 << 52);
    let m = f64::from_bits(mant_bits);
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let ln_m = 2.0
        * y
        * (1.0
            + y2 * (1.0 / 3.0
                + y2 * (1.0 / 5.0
                    + y2 * (1.0 / 7.0
                        + y2 * (1.0 / 9.0 + y2 * (1.0 / 11.0 + y2 * (1.0 / 13.0)))))));
    (exp as f64) + ln_m * LOG2_E
}

fn core_tanh(x: f64) -> f64 {
    if x >= 10.0 {
        return 1.0;
    }
    if x <= -10.0 {
        return -1.0;
    }
    let e2 = core_exp2(2.0 * x * LOG2_E);
    (e2 - 1.0) / (e2 + 1.0)
}
