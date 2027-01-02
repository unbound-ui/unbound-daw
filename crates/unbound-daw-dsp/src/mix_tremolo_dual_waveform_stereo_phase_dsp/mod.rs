#![cfg_attr(not(test), no_std)]

use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_RATE_HZ: f32 = 0.05;
const MAX_RATE_HZ: f32 = 40.0;
const MIN_DUTY_CYCLE: f32 = 0.05;
const MAX_DUTY_CYCLE: f32 = 0.95;
const MIN_EDGE_SMOOTHING: f32 = 0.001;
const MAX_EDGE_SMOOTHING: f32 = 0.45;
const MAX_ENVELOPE_SMOOTH_MS: f32 = 250.0;
const MIN_TRIM_DB: f32 = -24.0;
const MAX_TRIM_DB: f32 = 24.0;
const PARAM_SMOOTH_MS: f32 = 8.0;
const RMS_DECAY_COEFF: f32 = 0.995;
const PI_F32: f32 = core::f32::consts::PI;
const TAU_F32: f32 = core::f32::consts::TAU;
const LN2_F32: f32 = core::f32::consts::LN_2;
const LOG2_10_OVER_20: f32 = 0.166_096_4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TremoloError {
    InvalidSampleRate(&'static str),
    InvalidRateHz(&'static str),
    InvalidDepth(&'static str),
    InvalidWaveformMorph(&'static str),
    InvalidDutyCycle(&'static str),
    InvalidEdgeSmoothing(&'static str),
    InvalidStereoPhaseOffset(&'static str),
    InvalidEnvelopeSmoothMs(&'static str),
    InvalidOutputTrimDb(&'static str),
    BufferLengthMismatch(&'static str),
    OddInterleavedLength(&'static str),
}

impl TremoloError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate(msg)
            | Self::InvalidRateHz(msg)
            | Self::InvalidDepth(msg)
            | Self::InvalidWaveformMorph(msg)
            | Self::InvalidDutyCycle(msg)
            | Self::InvalidEdgeSmoothing(msg)
            | Self::InvalidStereoPhaseOffset(msg)
            | Self::InvalidEnvelopeSmoothMs(msg)
            | Self::InvalidOutputTrimDb(msg)
            | Self::BufferLengthMismatch(msg)
            | Self::OddInterleavedLength(msg) => msg,
        }
    }
}

impl fmt::Display for TremoloError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TremoloWaveformMode {
    Sine,
    Morph,
    Square,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TremoloConfig {
    pub sample_rate_hz: f32,
    pub rate_hz: f32,
    pub depth: f32,
    pub waveform_morph: f32,
    pub duty_cycle: f32,
    pub edge_smoothing: f32,
    pub stereo_phase_offset_deg: f32,
    pub envelope_smooth_ms: f32,
    pub output_trim_db: f32,
    pub bypass: bool,
}

impl Default for TremoloConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            rate_hz: 4.0,
            depth: 0.75,
            waveform_morph: 0.35,
            duty_cycle: 0.5,
            edge_smoothing: 0.06,
            stereo_phase_offset_deg: 180.0,
            envelope_smooth_ms: 5.0,
            output_trim_db: 0.0,
            bypass: false,
        }
    }
}

impl TremoloConfig {
    pub fn validate(&self) -> Result<(), TremoloError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(TremoloError::InvalidSampleRate(
                "采样率必须为有限数且处于 8000 至 384000 Hz 范围内",
            ));
        }
        if !self.rate_hz.is_finite() || self.rate_hz < MIN_RATE_HZ || self.rate_hz > MAX_RATE_HZ {
            return Err(TremoloError::InvalidRateHz(
                "调制频率必须为有限数且处于 0.05 至 40.0 Hz 范围内",
            ));
        }
        if !self.depth.is_finite() || self.depth < 0.0 || self.depth > 1.0 {
            return Err(TremoloError::InvalidDepth(
                "调制深度必须为有限数且处于 0.0 至 1.0 范围内",
            ));
        }
        if !self.waveform_morph.is_finite()
            || self.waveform_morph < 0.0
            || self.waveform_morph > 1.0
        {
            return Err(TremoloError::InvalidWaveformMorph(
                "波形变形系数必须为有限数且处于 0.0 至 1.0 范围内",
            ));
        }
        if !self.duty_cycle.is_finite()
            || self.duty_cycle < MIN_DUTY_CYCLE
            || self.duty_cycle > MAX_DUTY_CYCLE
        {
            return Err(TremoloError::InvalidDutyCycle(
                "占空比必须为有限数且处于 0.05 至 0.95 范围内",
            ));
        }
        if !self.edge_smoothing.is_finite()
            || self.edge_smoothing < MIN_EDGE_SMOOTHING
            || self.edge_smoothing > MAX_EDGE_SMOOTHING
        {
            return Err(TremoloError::InvalidEdgeSmoothing(
                "边沿平滑宽度必须为有限数且处于 0.001 至 0.45 范围内",
            ));
        }
        if !self.stereo_phase_offset_deg.is_finite()
            || self.stereo_phase_offset_deg < 0.0
            || self.stereo_phase_offset_deg > 360.0
        {
            return Err(TremoloError::InvalidStereoPhaseOffset(
                "立体声相位偏移必须为有限数且处于 0.0 至 360.0 度范围内",
            ));
        }
        if !self.envelope_smooth_ms.is_finite()
            || self.envelope_smooth_ms < 0.0
            || self.envelope_smooth_ms > MAX_ENVELOPE_SMOOTH_MS
        {
            return Err(TremoloError::InvalidEnvelopeSmoothMs(
                "包络平滑时间必须为有限数且处于 0.0 至 250.0 毫秒范围内",
            ));
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_TRIM_DB
            || self.output_trim_db > MAX_TRIM_DB
        {
            return Err(TremoloError::InvalidOutputTrimDb(
                "输出补偿增益必须为有限数且处于 -24.0 至 24.0 dB 范围内",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TremoloTelemetry {
    pub phase_left: f32,
    pub phase_right: f32,
    pub lfo_left: f32,
    pub lfo_right: f32,
    pub gain_left: f32,
    pub gain_right: f32,
    pub rms_left: f32,
    pub rms_right: f32,
    pub peak_left: f32,
    pub peak_right: f32,
    pub stereo_spread: f32,
    pub processed_frames: u64,
}

#[derive(Debug, Clone, Copy)]
pub struct StereoTremoloProcessor {
    config: TremoloConfig,
    phase_left: f32,
    smooth_gain_left: f32,
    smooth_gain_right: f32,
    smooth_depth: f32,
    smooth_morph: f32,
    smooth_duty: f32,
    smooth_trim: f32,
    env_coeff: f32,
    param_coeff: f32,
    rms_sq_left: f32,
    rms_sq_right: f32,
    peak_left: f32,
    peak_right: f32,
    last_lfo_left: f32,
    last_lfo_right: f32,
    last_gain_left: f32,
    last_gain_right: f32,
    processed_frames: u64,
}

impl Default for StereoTremoloProcessor {
    fn default() -> Self {
        Self::from_validated(TremoloConfig::default())
    }
}

impl StereoTremoloProcessor {
    pub fn new(config: TremoloConfig) -> Result<Self, TremoloError> {
        config.validate()?;
        Ok(Self::from_validated(config))
    }

    fn from_validated(config: TremoloConfig) -> Self {
        let trim_lin = db_to_linear_f32(config.output_trim_db);
        let env_coeff = smoothing_coeff(config.envelope_smooth_ms, config.sample_rate_hz);
        let param_coeff = smoothing_coeff(PARAM_SMOOTH_MS, config.sample_rate_hz);
        let phase_right = wrap_unit_phase(config.stereo_phase_offset_deg / 360.0);
        let lfo_left = eval_dual_waveform(
            0.0,
            config.waveform_morph,
            config.duty_cycle,
            config.edge_smoothing,
        );
        let lfo_right = eval_dual_waveform(
            phase_right,
            config.waveform_morph,
            config.duty_cycle,
            config.edge_smoothing,
        );
        let init_gain_left = 1.0 - config.depth * (1.0 - lfo_left);
        let init_gain_right = 1.0 - config.depth * (1.0 - lfo_right);
        Self {
            config,
            phase_left: 0.0,
            smooth_gain_left: init_gain_left,
            smooth_gain_right: init_gain_right,
            smooth_depth: config.depth,
            smooth_morph: config.waveform_morph,
            smooth_duty: config.duty_cycle,
            smooth_trim: trim_lin,
            env_coeff,
            param_coeff,
            rms_sq_left: 0.0,
            rms_sq_right: 0.0,
            peak_left: 0.0,
            peak_right: 0.0,
            last_lfo_left: lfo_left,
            last_lfo_right: lfo_right,
            last_gain_left: init_gain_left * trim_lin,
            last_gain_right: init_gain_right * trim_lin,
            processed_frames: 0,
        }
    }

    pub fn config(&self) -> &TremoloConfig {
        &self.config
    }

    pub fn update_config(&mut self, config: TremoloConfig) -> Result<(), TremoloError> {
        config.validate()?;
        self.env_coeff = smoothing_coeff(config.envelope_smooth_ms, config.sample_rate_hz);
        self.param_coeff = smoothing_coeff(PARAM_SMOOTH_MS, config.sample_rate_hz);
        self.config = config;
        Ok(())
    }

    pub fn set_waveform_mode(&mut self, mode: TremoloWaveformMode) {
        self.config.waveform_morph = match mode {
            TremoloWaveformMode::Sine => 0.0,
            TremoloWaveformMode::Morph => 0.5,
            TremoloWaveformMode::Square => 1.0,
        };
    }

    pub fn set_duty_cycle(&mut self, duty_cycle: f32) -> Result<(), TremoloError> {
        if !duty_cycle.is_finite() || duty_cycle < MIN_DUTY_CYCLE || duty_cycle > MAX_DUTY_CYCLE {
            return Err(TremoloError::InvalidDutyCycle(
                "占空比必须为有限数且处于 0.05 至 0.95 范围内",
            ));
        }
        self.config.duty_cycle = duty_cycle;
        Ok(())
    }

    pub fn set_stereo_phase_offset_deg(&mut self, offset_deg: f32) -> Result<(), TremoloError> {
        if !offset_deg.is_finite() || offset_deg < 0.0 || offset_deg > 360.0 {
            return Err(TremoloError::InvalidStereoPhaseOffset(
                "立体声相位偏移必须为有限数且处于 0.0 至 360.0 度范围内",
            ));
        }
        self.config.stereo_phase_offset_deg = offset_deg;
        Ok(())
    }

    pub fn sync_phase_deg(&mut self, phase_deg: f32) -> Result<(), TremoloError> {
        if !phase_deg.is_finite() {
            return Err(TremoloError::InvalidStereoPhaseOffset(
                "同步相位角必须为有限浮点数",
            ));
        }
        self.phase_left = wrap_unit_phase(phase_deg / 360.0);
        Ok(())
    }

    pub fn reset(&mut self) {
        *self = Self::from_validated(self.config);
    }

    pub fn reset_telemetry(&mut self) {
        self.rms_sq_left = 0.0;
        self.rms_sq_right = 0.0;
        self.peak_left = 0.0;
        self.peak_right = 0.0;
        self.processed_frames = 0;
    }

    pub fn eval_waveform(phase: f32, morph: f32, duty: f32, edge_smoothing: f32) -> f32 {
        eval_dual_waveform(
            wrap_unit_phase(phase),
            clamp_f32(morph, 0.0, 1.0),
            clamp_f32(duty, MIN_DUTY_CYCLE, MAX_DUTY_CYCLE),
            clamp_f32(edge_smoothing, MIN_EDGE_SMOOTHING, MAX_EDGE_SMOOTHING),
        )
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let in_l = sanitize_sample(left);
        let in_r = sanitize_sample(right);
        if self.config.bypass {
            self.record_metrics(in_l, in_r, 1.0, 1.0);
            self.advance_phase();
            return (in_l, in_r);
        }

        let target_trim = db_to_linear_f32(self.config.output_trim_db);
        self.smooth_depth = smooth_toward(self.smooth_depth, self.config.depth, self.param_coeff);
        self.smooth_morph = smooth_toward(
            self.smooth_morph,
            self.config.waveform_morph,
            self.param_coeff,
        );
        self.smooth_duty =
            smooth_toward(self.smooth_duty, self.config.duty_cycle, self.param_coeff);
        self.smooth_trim = smooth_toward(self.smooth_trim, target_trim, self.param_coeff);

        let phase_l = self.phase_left;
        let phase_r = wrap_unit_phase(phase_l + self.config.stereo_phase_offset_deg / 360.0);
        let lfo_l = eval_dual_waveform(
            phase_l,
            self.smooth_morph,
            self.smooth_duty,
            self.config.edge_smoothing,
        );
        let lfo_r = eval_dual_waveform(
            phase_r,
            self.smooth_morph,
            self.smooth_duty,
            self.config.edge_smoothing,
        );

        let target_gain_l = 1.0 - self.smooth_depth * (1.0 - lfo_l);
        let target_gain_r = 1.0 - self.smooth_depth * (1.0 - lfo_r);

        self.smooth_gain_left = smooth_toward(self.smooth_gain_left, target_gain_l, self.env_coeff);
        self.smooth_gain_right =
            smooth_toward(self.smooth_gain_right, target_gain_r, self.env_coeff);

        let gain_l = self.smooth_gain_left * self.smooth_trim;
        let gain_r = self.smooth_gain_right * self.smooth_trim;
        let out_l = in_l * gain_l;
        let out_r = in_r * gain_r;

        self.last_lfo_left = lfo_l;
        self.last_lfo_right = lfo_r;
        self.record_metrics(out_l, out_r, gain_l, gain_r);
        self.advance_phase();
        (out_l, out_r)
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), TremoloError> {
        if left.len() != right.len() {
            return Err(TremoloError::BufferLengthMismatch(
                "左右声道缓冲区长度不一致，无法执行立体声就地处理",
            ));
        }
        let mut idx = 0;
        while idx < left.len() {
            let (out_l, out_r) = self.process_frame(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_interleaved_in_place(&mut self, buffer: &mut [f32]) -> Result<(), TremoloError> {
        if buffer.len() % 2 != 0 {
            return Err(TremoloError::OddInterleavedLength(
                "交错立体声缓冲区长度必须为偶数",
            ));
        }
        let mut idx = 0;
        while idx < buffer.len() {
            let (out_l, out_r) = self.process_frame(buffer[idx], buffer[idx + 1]);
            buffer[idx] = out_l;
            buffer[idx + 1] = out_r;
            idx += 2;
        }
        Ok(())
    }

    pub fn estimate_modulation_profile(
        &self,
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<(), TremoloError> {
        if out_left.len() != out_right.len() {
            return Err(TremoloError::BufferLengthMismatch(
                "调制曲线采样缓冲区左右长度不一致",
            ));
        }
        let len = out_left.len();
        if len == 0 {
            return Ok(());
        }
        let offset = self.config.stereo_phase_offset_deg / 360.0;
        let inv_len = 1.0 / (len as f32);
        let mut idx = 0;
        while idx < len {
            let p_l = wrap_unit_phase(self.phase_left + (idx as f32) * inv_len);
            let p_r = wrap_unit_phase(p_l + offset);
            let lfo_l = eval_dual_waveform(
                p_l,
                self.config.waveform_morph,
                self.config.duty_cycle,
                self.config.edge_smoothing,
            );
            let lfo_r = eval_dual_waveform(
                p_r,
                self.config.waveform_morph,
                self.config.duty_cycle,
                self.config.edge_smoothing,
            );
            out_left[idx] = 1.0 - self.config.depth * (1.0 - lfo_l);
            out_right[idx] = 1.0 - self.config.depth * (1.0 - lfo_r);
            idx += 1;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> TremoloTelemetry {
        let phase_right =
            wrap_unit_phase(self.phase_left + self.config.stereo_phase_offset_deg / 360.0);
        TremoloTelemetry {
            phase_left: self.phase_left,
            phase_right,
            lfo_left: self.last_lfo_left,
            lfo_right: self.last_lfo_right,
            gain_left: self.last_gain_left,
            gain_right: self.last_gain_right,
            rms_left: sqrt_f32(self.rms_sq_left),
            rms_right: sqrt_f32(self.rms_sq_right),
            peak_left: self.peak_left,
            peak_right: self.peak_right,
            stereo_spread: abs_f32(self.last_gain_left - self.last_gain_right),
            processed_frames: self.processed_frames,
        }
    }

    fn advance_phase(&mut self) {
        let inc = self.config.rate_hz / self.config.sample_rate_hz;
        self.phase_left = wrap_unit_phase(self.phase_left + inc);
    }

    fn record_metrics(&mut self, out_l: f32, out_r: f32, gain_l: f32, gain_r: f32) {
        let abs_l = abs_f32(out_l);
        let abs_r = abs_f32(out_r);
        self.rms_sq_left =
            RMS_DECAY_COEFF * self.rms_sq_left + (1.0 - RMS_DECAY_COEFF) * out_l * out_l;
        self.rms_sq_right =
            RMS_DECAY_COEFF * self.rms_sq_right + (1.0 - RMS_DECAY_COEFF) * out_r * out_r;
        if abs_l > self.peak_left {
            self.peak_left = abs_l;
        }
        if abs_r > self.peak_right {
            self.peak_right = abs_r;
        }
        self.last_gain_left = gain_l;
        self.last_gain_right = gain_r;
        self.processed_frames = self.processed_frames.saturating_add(1);
    }
}

fn eval_dual_waveform(phase: f32, morph: f32, duty: f32, edge_smoothing: f32) -> f32 {
    let sine_val = 0.5 * (1.0 + sin_turn_f32(phase));
    let max_edge_a = duty * 0.48;
    let max_edge_b = (1.0 - duty) * 0.48;
    let edge = clamp_f32(
        edge_smoothing,
        MIN_EDGE_SMOOTHING,
        min_f32(max_edge_a, max_edge_b),
    );
    let sq_val = eval_soft_square(phase, duty, edge);
    clamp_f32(sine_val * (1.0 - morph) + sq_val * morph, 0.0, 1.0)
}

fn eval_soft_square(phase: f32, duty: f32, edge: f32) -> f32 {
    if phase < edge {
        smoothstep_f32(0.0, edge, phase)
    } else if phase < duty - edge {
        1.0
    } else if phase < duty + edge {
        1.0 - smoothstep_f32(duty - edge, duty + edge, phase)
    } else if phase < 1.0 - edge {
        0.0
    } else {
        smoothstep_f32(1.0 - edge, 1.0, phase)
    }
}

fn smoothstep_f32(edge0: f32, edge1: f32, x: f32) -> f32 {
    let denom = edge1 - edge0;
    if denom <= 1.0e-7 {
        return if x >= edge1 { 1.0 } else { 0.0 };
    }
    let t = clamp_f32((x - edge0) / denom, 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn sanitize_sample(x: f32) -> f32 {
    if x.is_finite() { x } else { 0.0 }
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

fn min_f32(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

fn wrap_unit_phase(p: f32) -> f32 {
    if !p.is_finite() {
        return 0.0;
    }
    let whole = trunc_i64_floor(p);
    let frac = p - (whole as f32);
    if frac >= 1.0 {
        frac - 1.0
    } else if frac < 0.0 {
        frac + 1.0
    } else {
        frac
    }
}

fn trunc_i64_floor(x: f32) -> i64 {
    let t = x as i64;
    if (t as f32) > x { t - 1 } else { t }
}

fn smooth_toward(current: f32, target: f32, coeff: f32) -> f32 {
    target + (current - target) * coeff
}

fn smoothing_coeff(time_ms: f32, sample_rate_hz: f32) -> f32 {
    if time_ms <= 0.000_1 {
        return 0.0;
    }
    let tau_samples = time_ms * 0.001 * sample_rate_hz;
    if tau_samples <= 0.000_1 {
        return 0.0;
    }
    exp_neg_f32(1.0 / tau_samples)
}

fn sin_turn_f32(turn: f32) -> f32 {
    let t = wrap_unit_phase(turn);
    let x = t * TAU_F32;
    let reduced = if x <= PI_F32 * 0.5 {
        x
    } else if x <= PI_F32 * 1.5 {
        PI_F32 - x
    } else {
        x - TAU_F32
    };
    let x2 = reduced * reduced;
    let c3 = -1.666_666_7e-1;
    let c5 = 8.333_333_7e-3;
    let c7 = -1.984_127e-4;
    let c9 = 2.755_731_9e-6;
    let poly = c3 + x2 * (c5 + x2 * (c7 + x2 * c9));
    clamp_f32(reduced * (1.0 + x2 * poly), -1.0, 1.0)
}

fn exp_neg_f32(x: f32) -> f32 {
    if x <= 0.0 {
        return 1.0;
    }
    if x > 40.0 {
        return 0.0;
    }
    let scaled = x / LN2_F32;
    let k = trunc_i64_floor(scaled);
    let r = (scaled - (k as f32)) * LN2_F32;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r2 * r2;
    let r5 = r4 * r;
    let r6 = r3 * r3;
    let e_neg_r = 1.0 - r + r2 * 0.5 - r3 * (1.0 / 6.0) + r4 * (1.0 / 24.0) - r5 * (1.0 / 120.0)
        + r6 * (1.0 / 720.0);
    let shift = if k > 120 { 120 } else { k as u32 };
    let pow2 = if shift >= 31 {
        let hi = shift - 31;
        let p_lo = 1.0 / ((1_u32 << 31) as f32);
        let p_hi = if hi >= 31 {
            0.0
        } else {
            1.0 / ((1_u32 << hi) as f32)
        };
        p_lo * p_hi
    } else {
        1.0 / ((1_u32 << shift) as f32)
    };
    clamp_f32(e_neg_r * pow2, 0.0, 1.0)
}

fn db_to_linear_f32(db: f32) -> f32 {
    let clamped = clamp_f32(db, MIN_TRIM_DB, MAX_TRIM_DB);
    let exp2 = clamped * LOG2_10_OVER_20;
    let k = trunc_i64_floor(exp2);
    let f = exp2 - (k as f32);
    let r = f * LN2_F32;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r2 * r2;
    let r5 = r4 * r;
    let frac = 1.0 + r + r2 * 0.5 + r3 * (1.0 / 6.0) + r4 * (1.0 / 24.0) + r5 * (1.0 / 120.0);
    let bits = (((k + 127) as u32) & 0xff) << 23;
    let scale = f32::from_bits(bits);
    scale * frac
}

fn sqrt_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let half_bits = ((x.to_bits() >> 1) + 0x1fc0_0000) & 0x7fff_ffff;
    let mut y = f32::from_bits(half_bits);
    let mut iter = 0;
    while iter < 4 {
        y = 0.5 * (y + x / y);
        iter += 1;
    }
    y
}

#[cfg(test)]
mod tests;
