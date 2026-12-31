use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_RATE_HZ: f32 = 0.05;
const MAX_RATE_HZ: f32 = 40.0;
const MIN_DEPTH: f32 = 0.0;
const MAX_DEPTH: f32 = 1.0;
const MIN_PHASE_DEG: f32 = 0.0;
const MAX_PHASE_DEG: f32 = 360.0;
const MIN_SHAPE: f32 = -1.0;
const MAX_SHAPE: f32 = 1.0;
const MIN_SMOOTH_MS: f32 = 0.1;
const MAX_SMOOTH_MS: f32 = 200.0;
const MIN_MIX: f32 = 0.0;
const MAX_MIX: f32 = 1.0;
const MIN_CROSSOVER_HZ: f32 = 80.0;
const MAX_CROSSOVER_HZ: f32 = 8_000.0;
const MIN_BPM: f32 = 20.0;
const MAX_BPM: f32 = 400.0;

const PI_F64: f64 = core::f64::consts::PI;
const TAU_F64: f64 = core::f64::consts::TAU;
const HALF_PI_F64: f64 = core::f64::consts::FRAC_PI_2;
const LN2_F64: f64 = core::f64::consts::LN_2;
const INV_LN2_F64: f64 = core::f64::consts::LOG2_E;
const SQRT1_2_F32: f32 = core::f32::consts::FRAC_1_SQRT_2;

const DEFAULT_RNG_SEED: u32 = 0x6D2B_79F5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutopanTremoloError {
    InvalidSampleRate,
    InvalidRateHz,
    InvalidDepth,
    InvalidPhaseOffsetDeg,
    InvalidShape,
    InvalidSmoothMs,
    InvalidMix,
    InvalidCrossoverHz,
    InvalidTempoBpm,
    InvalidBlockLength,
    NonFiniteSample,
}

impl AutopanTremoloError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 至 384000 Hz 之间且为有限数值",
            Self::InvalidRateHz => "调制速率无效，必须在 0.05 至 40.0 Hz 之间且为有限数值",
            Self::InvalidDepth => "调制深度无效，必须在 0.0 至 1.0 之间且为有限数值",
            Self::InvalidPhaseOffsetDeg => "相位偏移无效，必须在 0.0 至 360.0 度之间且为有限数值",
            Self::InvalidShape => "波形整形参数无效，必须在 -1.0 至 1.0 之间且为有限数值",
            Self::InvalidSmoothMs => "平滑时间常数无效，必须在 0.1 至 200.0 毫秒之间且为有限数值",
            Self::InvalidMix => "干湿比无效，必须在 0.0 至 1.0 之间且为有限数值",
            Self::InvalidCrossoverHz => {
                "谐波颤音分频点无效，必须在 80.0 至 8000.0 Hz 之间且小于奈奎斯特频率"
            }
            Self::InvalidTempoBpm => "速度无效，必须在 20.0 至 400.0 BPM 之间且为有限数值",
            Self::InvalidBlockLength => "音频块长度不一致，左右声道缓冲长度必须相同",
            Self::NonFiniteSample => "检测到非有限浮点输入采样值",
        }
    }
}

impl fmt::Display for AutopanTremoloError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl core::error::Error for AutopanTremoloError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LfoWaveform {
    Sine,
    Triangle,
    Square,
    SawUp,
    SawDown,
    SampleAndHold,
}

impl LfoWaveform {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Sine => "正弦波",
            Self::Triangle => "三角波",
            Self::Square => "方波",
            Self::SawUp => "上升锯齿波",
            Self::SawDown => "下降锯齿波",
            Self::SampleAndHold => "采样保持",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModulationMode {
    Tremolo,
    AutoPan,
    HarmonicTremolo,
}

impl ModulationMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Tremolo => "振幅颤音",
            Self::AutoPan => "自动声像",
            Self::HarmonicTremolo => "谐波颤音",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanLaw {
    EqualPower,
    Linear,
    Minus3dB,
}

impl PanLaw {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::EqualPower => "等功率声像律",
            Self::Linear => "线性声像律",
            Self::Minus3dB => "负 3 dB 折中声像律",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TempoDivision {
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    DottedEighth,
    TripletQuarter,
    TripletEighth,
}

impl TempoDivision {
    pub fn beats_per_cycle(&self) -> f32 {
        match self {
            Self::Whole => 4.0,
            Self::Half => 2.0,
            Self::Quarter => 1.0,
            Self::Eighth => 0.5,
            Self::Sixteenth => 0.25,
            Self::DottedEighth => 0.75,
            Self::TripletQuarter => 2.0 / 3.0,
            Self::TripletEighth => 1.0 / 3.0,
        }
    }

    pub fn to_hz(&self, bpm: f32) -> Result<f32, AutopanTremoloError> {
        if !bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&bpm) {
            return Err(AutopanTremoloError::InvalidTempoBpm);
        }
        let hz = (bpm / 60.0) / self.beats_per_cycle();
        if !hz.is_finite() || !(MIN_RATE_HZ..=MAX_RATE_HZ).contains(&hz) {
            return Err(AutopanTremoloError::InvalidRateHz);
        }
        Ok(hz)
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Whole => "全音符",
            Self::Half => "二分音符",
            Self::Quarter => "四分音符",
            Self::Eighth => "八分音符",
            Self::Sixteenth => "十六分音符",
            Self::DottedEighth => "附点八分音符",
            Self::TripletQuarter => "四分三连音",
            Self::TripletEighth => "八分三连音",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutopanTremoloConfig {
    pub sample_rate_hz: f32,
    pub mode: ModulationMode,
    pub waveform: LfoWaveform,
    pub pan_law: PanLaw,
    pub rate_hz: f32,
    pub depth: f32,
    pub stereo_phase_deg: f32,
    pub shape: f32,
    pub smooth_ms: f32,
    pub mix: f32,
    pub crossover_hz: f32,
    pub bypass: bool,
}

impl Default for AutopanTremoloConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            mode: ModulationMode::AutoPan,
            waveform: LfoWaveform::Sine,
            pan_law: PanLaw::EqualPower,
            rate_hz: 1.0,
            depth: 0.75,
            stereo_phase_deg: 180.0,
            shape: 0.0,
            smooth_ms: 5.0,
            mix: 1.0,
            crossover_hz: 650.0,
            bypass: false,
        }
    }
}

impl AutopanTremoloConfig {
    pub fn validate(&self) -> Result<(), AutopanTremoloError> {
        if !self.sample_rate_hz.is_finite()
            || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz)
        {
            return Err(AutopanTremoloError::InvalidSampleRate);
        }
        if !self.rate_hz.is_finite() || !(MIN_RATE_HZ..=MAX_RATE_HZ).contains(&self.rate_hz) {
            return Err(AutopanTremoloError::InvalidRateHz);
        }
        if !self.depth.is_finite() || !(MIN_DEPTH..=MAX_DEPTH).contains(&self.depth) {
            return Err(AutopanTremoloError::InvalidDepth);
        }
        if !self.stereo_phase_deg.is_finite()
            || !(MIN_PHASE_DEG..=MAX_PHASE_DEG).contains(&self.stereo_phase_deg)
        {
            return Err(AutopanTremoloError::InvalidPhaseOffsetDeg);
        }
        if !self.shape.is_finite() || !(MIN_SHAPE..=MAX_SHAPE).contains(&self.shape) {
            return Err(AutopanTremoloError::InvalidShape);
        }
        if !self.smooth_ms.is_finite() || !(MIN_SMOOTH_MS..=MAX_SMOOTH_MS).contains(&self.smooth_ms)
        {
            return Err(AutopanTremoloError::InvalidSmoothMs);
        }
        if !self.mix.is_finite() || !(MIN_MIX..=MAX_MIX).contains(&self.mix) {
            return Err(AutopanTremoloError::InvalidMix);
        }
        let nyquist_limit = self.sample_rate_hz * 0.45;
        if !self.crossover_hz.is_finite()
            || !(MIN_CROSSOVER_HZ..=MAX_CROSSOVER_HZ).contains(&self.crossover_hz)
            || self.crossover_hz >= nyquist_limit
        {
            return Err(AutopanTremoloError::InvalidCrossoverHz);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutopanTremoloTelemetry {
    pub lfo_phase_left: f32,
    pub lfo_phase_right: f32,
    pub gain_left: f32,
    pub gain_right: f32,
    pub pan_position: f32,
    pub processed_frames: u64,
}

#[derive(Debug, Clone, Copy)]
pub struct StereoAutopanTremoloDsp {
    config: AutopanTremoloConfig,
    phase: f64,
    phase_inc: f64,
    stereo_offset: f64,
    smooth_coeff: f32,
    lp_coeff: f32,
    smooth_gain_l: f32,
    smooth_gain_r: f32,
    smooth_low_gain: f32,
    smooth_high_gain: f32,
    smooth_mix: f32,
    lp_state_l: f32,
    lp_state_r: f32,
    rng_state: u32,
    hold_value_l: f32,
    hold_value_r: f32,
    prev_phase_l: f64,
    prev_phase_r: f64,
    last_pan: f32,
    processed_frames: u64,
}

impl StereoAutopanTremoloDsp {
    pub fn new(config: AutopanTremoloConfig) -> Result<Self, AutopanTremoloError> {
        config.validate()?;
        let (phase_inc, stereo_offset, smooth_coeff, lp_coeff) = derive_coefficients(&config);
        let initial_mix = if config.bypass { 0.0 } else { config.mix };
        Ok(Self {
            config,
            phase: 0.0,
            phase_inc,
            stereo_offset,
            smooth_coeff,
            lp_coeff,
            smooth_gain_l: 1.0,
            smooth_gain_r: 1.0,
            smooth_low_gain: 1.0,
            smooth_high_gain: 1.0,
            smooth_mix: initial_mix,
            lp_state_l: 0.0,
            lp_state_r: 0.0,
            rng_state: DEFAULT_RNG_SEED,
            hold_value_l: 0.0,
            hold_value_r: 0.0,
            prev_phase_l: 0.0,
            prev_phase_r: stereo_offset,
            last_pan: 0.0,
            processed_frames: 0,
        })
    }

    pub fn update_config(
        &mut self,
        config: AutopanTremoloConfig,
    ) -> Result<(), AutopanTremoloError> {
        config.validate()?;
        let (phase_inc, stereo_offset, smooth_coeff, lp_coeff) = derive_coefficients(&config);
        self.config = config;
        self.phase_inc = phase_inc;
        self.stereo_offset = stereo_offset;
        self.smooth_coeff = smooth_coeff;
        self.lp_coeff = lp_coeff;
        Ok(())
    }

    pub fn sync_rate_to_tempo(
        &mut self,
        bpm: f32,
        division: TempoDivision,
    ) -> Result<f32, AutopanTremoloError> {
        let hz = division.to_hz(bpm)?;
        self.config.rate_hz = hz;
        self.phase_inc = f64::from(hz) / f64::from(self.config.sample_rate_hz);
        Ok(hz)
    }

    pub fn reset(&mut self) {
        self.phase = 0.0;
        self.smooth_gain_l = 1.0;
        self.smooth_gain_r = 1.0;
        self.smooth_low_gain = 1.0;
        self.smooth_high_gain = 1.0;
        self.smooth_mix = if self.config.bypass {
            0.0
        } else {
            self.config.mix
        };
        self.lp_state_l = 0.0;
        self.lp_state_r = 0.0;
        self.rng_state = DEFAULT_RNG_SEED;
        self.hold_value_l = 0.0;
        self.hold_value_r = 0.0;
        self.prev_phase_l = 0.0;
        self.prev_phase_r = self.stereo_offset;
        self.last_pan = 0.0;
        self.processed_frames = 0;
    }

    pub fn config(&self) -> AutopanTremoloConfig {
        self.config
    }

    pub fn telemetry(&self) -> AutopanTremoloTelemetry {
        AutopanTremoloTelemetry {
            lfo_phase_left: self.phase as f32,
            lfo_phase_right: wrap_unit_f64(self.phase + self.stereo_offset) as f32,
            gain_left: self.smooth_gain_l,
            gain_right: self.smooth_gain_r,
            pan_position: self.last_pan,
            processed_frames: self.processed_frames,
        }
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let in_l = sanitize_sample(left);
        let in_r = sanitize_sample(right);

        let phase_l = self.phase;
        let phase_r = wrap_unit_f64(self.phase + self.stereo_offset);

        if matches!(self.config.waveform, LfoWaveform::SampleAndHold) {
            if phase_l < self.prev_phase_l {
                self.hold_value_l = next_bipolar_sample(&mut self.rng_state);
            }
            if phase_r < self.prev_phase_r {
                self.hold_value_r = next_bipolar_sample(&mut self.rng_state);
            }
        }
        self.prev_phase_l = phase_l;
        self.prev_phase_r = phase_r;

        let raw_l = evaluate_lfo(self.config.waveform, phase_l, self.hold_value_l);
        let raw_r = evaluate_lfo(self.config.waveform, phase_r, self.hold_value_r);
        let lfo_l = shape_bipolar(raw_l, self.config.shape);
        let lfo_r = shape_bipolar(raw_r, self.config.shape);

        let target_mix = if self.config.bypass {
            0.0
        } else {
            self.config.mix
        };
        let coeff = self.smooth_coeff;
        self.smooth_mix += coeff * (target_mix - self.smooth_mix);

        let (wet_l, wet_r) = match self.config.mode {
            ModulationMode::Tremolo => {
                let uni_l = 0.5 * (lfo_l + 1.0);
                let uni_r = 0.5 * (lfo_r + 1.0);
                let target_gl = 1.0 - self.config.depth * (1.0 - uni_l);
                let target_gr = 1.0 - self.config.depth * (1.0 - uni_r);
                self.smooth_gain_l += coeff * (target_gl - self.smooth_gain_l);
                self.smooth_gain_r += coeff * (target_gr - self.smooth_gain_r);
                self.last_pan = (self.smooth_gain_r - self.smooth_gain_l).clamp(-1.0, 1.0);
                (in_l * self.smooth_gain_l, in_r * self.smooth_gain_r)
            }
            ModulationMode::AutoPan => {
                let pan = (lfo_l * self.config.depth).clamp(-1.0, 1.0);
                let (target_gl, target_gr) = compute_pan_gains(pan, self.config.pan_law);
                self.smooth_gain_l += coeff * (target_gl - self.smooth_gain_l);
                self.smooth_gain_r += coeff * (target_gr - self.smooth_gain_r);
                self.last_pan = pan;
                (in_l * self.smooth_gain_l, in_r * self.smooth_gain_r)
            }
            ModulationMode::HarmonicTremolo => {
                let uni_low = 0.5 * (lfo_l + 1.0);
                let uni_high = 0.5 * (-lfo_l + 1.0);
                let target_low = 1.0 - self.config.depth * (1.0 - uni_low);
                let target_high = 1.0 - self.config.depth * (1.0 - uni_high);
                self.smooth_low_gain += coeff * (target_low - self.smooth_low_gain);
                self.smooth_high_gain += coeff * (target_high - self.smooth_high_gain);

                let a = self.lp_coeff;
                self.lp_state_l += a * (in_l - self.lp_state_l);
                self.lp_state_r += a * (in_r - self.lp_state_r);

                let low_l = self.lp_state_l;
                let high_l = in_l - low_l;
                let low_r = self.lp_state_r;
                let high_r = in_r - low_r;

                self.smooth_gain_l = 0.5 * (self.smooth_low_gain + self.smooth_high_gain);
                self.smooth_gain_r = self.smooth_gain_l;
                self.last_pan = 0.0;

                (
                    low_l * self.smooth_low_gain + high_l * self.smooth_high_gain,
                    low_r * self.smooth_low_gain + high_r * self.smooth_high_gain,
                )
            }
        };

        self.phase = wrap_unit_f64(self.phase + self.phase_inc);
        self.processed_frames = self.processed_frames.saturating_add(1);

        let mix = self.smooth_mix;
        let out_l = sanitize_sample(in_l * (1.0 - mix) + wet_l * mix);
        let out_r = sanitize_sample(in_r * (1.0 - mix) + wet_r * mix);
        (out_l, out_r)
    }

    pub fn process_block_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), AutopanTremoloError> {
        if left.len() != right.len() {
            return Err(AutopanTremoloError::InvalidBlockLength);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_frame(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn process_block_checked(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), AutopanTremoloError> {
        if left.len() != right.len() {
            return Err(AutopanTremoloError::InvalidBlockLength);
        }
        for (l, r) in left.iter().zip(right.iter()) {
            if !l.is_finite() || !r.is_finite() {
                return Err(AutopanTremoloError::NonFiniteSample);
            }
        }
        self.process_block_in_place(left, right)
    }
}

fn derive_coefficients(config: &AutopanTremoloConfig) -> (f64, f64, f32, f32) {
    let sr = f64::from(config.sample_rate_hz);
    let phase_inc = f64::from(config.rate_hz) / sr;
    let stereo_offset = wrap_unit_f64(f64::from(config.stereo_phase_deg) / 360.0);
    let tau_s = (f64::from(config.smooth_ms) * 0.001).max(1.0e-5);
    let smooth_coeff = (1.0 - exp_f64(-1.0 / (tau_s * sr))).clamp(0.0, 1.0) as f32;
    let lp_coeff =
        (1.0 - exp_f64(-TAU_F64 * f64::from(config.crossover_hz) / sr)).clamp(0.0, 1.0) as f32;
    (phase_inc, stereo_offset, smooth_coeff, lp_coeff)
}

fn evaluate_lfo(waveform: LfoWaveform, phase: f64, hold_value: f32) -> f32 {
    let p = wrap_unit_f64(phase);
    let out = match waveform {
        LfoWaveform::Sine => sin_f64(TAU_F64 * p) as f32,
        LfoWaveform::Triangle => {
            if p < 0.25 {
                (4.0 * p) as f32
            } else if p < 0.75 {
                (2.0 - 4.0 * p) as f32
            } else {
                (4.0 * p - 4.0) as f32
            }
        }
        LfoWaveform::Square => {
            if p < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        LfoWaveform::SawUp => (2.0 * p - 1.0) as f32,
        LfoWaveform::SawDown => (1.0 - 2.0 * p) as f32,
        LfoWaveform::SampleAndHold => hold_value,
    };
    out.clamp(-1.0, 1.0)
}

fn shape_bipolar(sample: f32, shape: f32) -> f32 {
    let x = sample.clamp(-1.0, 1.0);
    if shape == 0.0 {
        return x;
    }
    let abs_x = x.abs();
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    if shape > 0.0 {
        let s = shape;
        let curved = abs_x * (1.0 + s * (1.0 - abs_x));
        let blended = abs_x + s * (sqrt_f64(f64::from(abs_x)) as f32 - abs_x);
        (sign * (0.5 * (curved + blended))).clamp(-1.0, 1.0)
    } else {
        let s = -shape;
        let sq = abs_x * abs_x;
        let blended = abs_x + s * (sq - abs_x);
        (sign * blended).clamp(-1.0, 1.0)
    }
}

fn compute_pan_gains(pan: f32, pan_law: PanLaw) -> (f32, f32) {
    let norm = ((pan.clamp(-1.0, 1.0) + 1.0) * 0.5) as f64;
    match pan_law {
        PanLaw::EqualPower => {
            let angle = norm * HALF_PI_F64;
            (cos_f64(angle) as f32, sin_f64(angle) as f32)
        }
        PanLaw::Linear => ((1.0 - norm) as f32, norm as f32),
        PanLaw::Minus3dB => {
            let angle = norm * HALF_PI_F64;
            let ep_l = cos_f64(angle) as f32;
            let ep_r = sin_f64(angle) as f32;
            let lin_l = (1.0 - norm) as f32;
            let lin_r = norm as f32;
            let w = SQRT1_2_F32;
            let gl = ep_l * w + lin_l * (1.0 - w);
            let gr = ep_r * w + lin_r * (1.0 - w);
            (gl, gr)
        }
    }
}

fn next_bipolar_sample(state: &mut u32) -> f32 {
    let mut x = *state;
    if x == 0 {
        x = DEFAULT_RNG_SEED;
    }
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *state = x;
    let unit = (x as f64) / (u32::MAX as f64);
    (unit * 2.0 - 1.0) as f32
}

fn wrap_unit_f64(value: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    let frac = value - floor_f64(value);
    if frac >= 1.0 || frac < 0.0 { 0.0 } else { frac }
}

fn floor_f64(x: f64) -> f64 {
    let t = x as i64;
    let tf = t as f64;
    if x < tf { tf - 1.0 } else { tf }
}

fn sin_f64(x: f64) -> f64 {
    let k = floor_f64((x + PI_F64) / TAU_F64);
    let r = x - k * TAU_F64;
    let x2 = r * r;
    let mut term = r;
    let mut sum = r;
    let mut n = 1_u32;
    while n <= 8 {
        let denom = ((2 * n) * (2 * n + 1)) as f64;
        term = -term * x2 / denom;
        sum += term;
        n += 1;
    }
    sum
}

fn cos_f64(x: f64) -> f64 {
    sin_f64(x + HALF_PI_F64)
}

fn exp_f64(x: f64) -> f64 {
    if x > 700.0 {
        return f64::INFINITY;
    }
    if x < -700.0 {
        return 0.0;
    }
    let k_f = floor_f64(x * INV_LN2_F64 + 0.5);
    let k = k_f as i32;
    let r = x - k_f * LN2_F64;
    let mut term = 1.0_f64;
    let mut sum = 1.0_f64;
    let mut n = 1_u32;
    while n <= 12 {
        term = term * r / (n as f64);
        sum += term;
        n += 1;
    }
    let mut scale = 1.0_f64;
    if k >= 0 {
        let mut i = 0;
        while i < k {
            scale *= 2.0;
            i += 1;
        }
        sum * scale
    } else {
        let mut i = 0;
        let abs_k = -k;
        while i < abs_k {
            scale *= 0.5;
            i += 1;
        }
        sum * scale
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut guess = f64::from_bits((x.to_bits() >> 1) + 0x1ff8_0000_0000_0000);
    let mut i = 0_u32;
    while i < 6 {
        guess = 0.5 * (guess + x / guess);
        i += 1;
    }
    guess
}

fn sanitize_sample(x: f32) -> f32 {
    if x.is_finite() { x } else { 0.0 }
}

#[cfg(test)]
mod tests;
