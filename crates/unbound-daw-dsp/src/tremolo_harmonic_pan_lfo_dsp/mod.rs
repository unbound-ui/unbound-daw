const TWO_PI: f32 = core::f32::consts::TAU;
const DENORMAL_FLOOR: f32 = 1.0e-20;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_RATE_HZ: f32 = 0.05;
const MAX_RATE_HZ: f32 = 40.0;
const MIN_CROSSOVER_HZ: f32 = 100.0;
const MAX_CROSSOVER_HZ: f32 = 8_000.0;
const MAX_STEREO_PHASE_DEG: f32 = 360.0;
const MAX_SHAPE_SKEW: f32 = 0.95;
const MAX_SQUARE_RAMP_MS: f32 = 50.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TremoloError {
    InvalidSampleRate,
    InvalidRateHz,
    InvalidDepth,
    InvalidCrossoverHz,
    InvalidStereoPhaseDeg,
    InvalidMix,
    InvalidShapeSkew,
    InvalidSmoothingMs,
}

impl TremoloError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须为有限值且位于 8000.0 至 384000.0 Hz 之间",
            Self::InvalidRateHz => "调制速率无效，必须为有限值且位于 0.05 至 40.0 Hz 之间",
            Self::InvalidDepth => "调制深度无效，必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidCrossoverHz => {
                "谐波分频频率无效，必须为有限值且位于 100.0 至 8000.0 Hz 之间"
            }
            Self::InvalidStereoPhaseDeg => {
                "立体声相位偏移无效，必须为有限值且位于 0.0 至 360.0 度之间"
            }
            Self::InvalidMix => "干湿混合比例无效，必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidShapeSkew => "波形偏置无效，必须为有限值且位于 -0.95 至 0.95 之间",
            Self::InvalidSmoothingMs => {
                "方波斜坡平滑时间无效，必须为有限值且位于 0.0 至 50.0 毫秒之间"
            }
        }
    }
}

impl core::fmt::Display for TremoloError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TremoloMode {
    Harmonic,
    Amplitude,
    AutoPan,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LfoWaveform {
    Sine,
    Triangle,
    SquareRamp,
    SkewedSine,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TremoloConfig {
    pub sample_rate_hz: f32,
    pub mode: TremoloMode,
    pub waveform: LfoWaveform,
    pub rate_hz: f32,
    pub depth: f32,
    pub crossover_hz: f32,
    pub stereo_phase_deg: f32,
    pub mix: f32,
    pub shape_skew: f32,
    pub square_ramp_ms: f32,
}

impl Default for TremoloConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            mode: TremoloMode::Harmonic,
            waveform: LfoWaveform::Sine,
            rate_hz: 4.0,
            depth: 0.75,
            crossover_hz: 900.0,
            stereo_phase_deg: 90.0,
            mix: 1.0,
            shape_skew: 0.0,
            square_ramp_ms: 6.0,
        }
    }
}

impl TremoloConfig {
    pub fn validate(&self) -> Result<(), TremoloError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(TremoloError::InvalidSampleRate);
        }
        if !self.rate_hz.is_finite() || self.rate_hz < MIN_RATE_HZ || self.rate_hz > MAX_RATE_HZ {
            return Err(TremoloError::InvalidRateHz);
        }
        if !self.depth.is_finite() || !(0.0..=1.0).contains(&self.depth) {
            return Err(TremoloError::InvalidDepth);
        }
        if !self.crossover_hz.is_finite()
            || self.crossover_hz < MIN_CROSSOVER_HZ
            || self.crossover_hz > MAX_CROSSOVER_HZ
        {
            return Err(TremoloError::InvalidCrossoverHz);
        }
        if !self.stereo_phase_deg.is_finite()
            || !(0.0..=MAX_STEREO_PHASE_DEG).contains(&self.stereo_phase_deg)
        {
            return Err(TremoloError::InvalidStereoPhaseDeg);
        }
        if !self.mix.is_finite() || !(0.0..=1.0).contains(&self.mix) {
            return Err(TremoloError::InvalidMix);
        }
        if !self.shape_skew.is_finite()
            || self.shape_skew < -MAX_SHAPE_SKEW
            || self.shape_skew > MAX_SHAPE_SKEW
        {
            return Err(TremoloError::InvalidShapeSkew);
        }
        if !self.square_ramp_ms.is_finite()
            || !(0.0..=MAX_SQUARE_RAMP_MS).contains(&self.square_ramp_ms)
        {
            return Err(TremoloError::InvalidSmoothingMs);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct OnePoleCrossover {
    low_state: f32,
}

impl OnePoleCrossover {
    fn reset(&mut self) {
        self.low_state = 0.0;
    }

    fn split(&mut self, input: f32, coeff: f32) -> (f32, f32) {
        let x = sanitize_sample(input);
        let next = self.low_state + coeff * (x - self.low_state);
        self.low_state = sanitize_sample(next);
        let low = self.low_state;
        let high = sanitize_sample(x - low);
        (low, high)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TremoloHarmonicPanProcessor {
    config: TremoloConfig,
    phase: f32,
    phase_inc: f32,
    crossover_coeff: f32,
    ramp_coeff: f32,
    xo_left: OnePoleCrossover,
    xo_right: OnePoleCrossover,
    smooth_lfo_l: f32,
    smooth_lfo_r: f32,
    last_lfo_l: f32,
    last_lfo_r: f32,
}

impl TremoloHarmonicPanProcessor {
    pub fn new(config: TremoloConfig) -> Result<Self, TremoloError> {
        config.validate()?;
        let mut proc = Self {
            config,
            phase: 0.0,
            phase_inc: 0.0,
            crossover_coeff: 0.0,
            ramp_coeff: 1.0,
            xo_left: OnePoleCrossover::default(),
            xo_right: OnePoleCrossover::default(),
            smooth_lfo_l: 0.0,
            smooth_lfo_r: 0.0,
            last_lfo_l: 0.0,
            last_lfo_r: 0.0,
        };
        proc.recompute_coefficients();
        Ok(proc)
    }

    pub fn default_for_sample_rate(sample_rate_hz: f32) -> Result<Self, TremoloError> {
        let config = TremoloConfig {
            sample_rate_hz,
            ..TremoloConfig::default()
        };
        Self::new(config)
    }

    pub fn config(&self) -> TremoloConfig {
        self.config
    }

    pub fn current_phase(&self) -> f32 {
        self.phase
    }

    pub fn last_lfo_pair(&self) -> (f32, f32) {
        (self.last_lfo_l, self.last_lfo_r)
    }

    pub fn set_config(&mut self, config: TremoloConfig) -> Result<(), TremoloError> {
        config.validate()?;
        self.config = config;
        self.recompute_coefficients();
        Ok(())
    }

    pub fn set_mode(&mut self, mode: TremoloMode) {
        self.config.mode = mode;
    }

    pub fn set_waveform(&mut self, waveform: LfoWaveform) {
        self.config.waveform = waveform;
    }

    pub fn set_rate_hz(&mut self, rate_hz: f32) -> Result<(), TremoloError> {
        if !rate_hz.is_finite() || rate_hz < MIN_RATE_HZ || rate_hz > MAX_RATE_HZ {
            return Err(TremoloError::InvalidRateHz);
        }
        self.config.rate_hz = rate_hz;
        self.phase_inc = rate_hz / self.config.sample_rate_hz;
        Ok(())
    }

    pub fn set_depth(&mut self, depth: f32) -> Result<(), TremoloError> {
        if !depth.is_finite() || !(0.0..=1.0).contains(&depth) {
            return Err(TremoloError::InvalidDepth);
        }
        self.config.depth = depth;
        Ok(())
    }

    pub fn set_crossover_hz(&mut self, crossover_hz: f32) -> Result<(), TremoloError> {
        if !crossover_hz.is_finite()
            || crossover_hz < MIN_CROSSOVER_HZ
            || crossover_hz > MAX_CROSSOVER_HZ
        {
            return Err(TremoloError::InvalidCrossoverHz);
        }
        self.config.crossover_hz = crossover_hz;
        self.crossover_coeff = compute_one_pole_coeff(crossover_hz, self.config.sample_rate_hz);
        Ok(())
    }

    pub fn set_stereo_phase_deg(&mut self, stereo_phase_deg: f32) -> Result<(), TremoloError> {
        if !stereo_phase_deg.is_finite()
            || !(0.0..=MAX_STEREO_PHASE_DEG).contains(&stereo_phase_deg)
        {
            return Err(TremoloError::InvalidStereoPhaseDeg);
        }
        self.config.stereo_phase_deg = stereo_phase_deg;
        Ok(())
    }

    pub fn set_mix(&mut self, mix: f32) -> Result<(), TremoloError> {
        if !mix.is_finite() || !(0.0..=1.0).contains(&mix) {
            return Err(TremoloError::InvalidMix);
        }
        self.config.mix = mix;
        Ok(())
    }

    pub fn set_shape_skew(&mut self, shape_skew: f32) -> Result<(), TremoloError> {
        if !shape_skew.is_finite() || shape_skew < -MAX_SHAPE_SKEW || shape_skew > MAX_SHAPE_SKEW {
            return Err(TremoloError::InvalidShapeSkew);
        }
        self.config.shape_skew = shape_skew;
        Ok(())
    }

    pub fn set_square_ramp_ms(&mut self, square_ramp_ms: f32) -> Result<(), TremoloError> {
        if !square_ramp_ms.is_finite() || !(0.0..=MAX_SQUARE_RAMP_MS).contains(&square_ramp_ms) {
            return Err(TremoloError::InvalidSmoothingMs);
        }
        self.config.square_ramp_ms = square_ramp_ms;
        self.ramp_coeff = compute_ramp_coeff(square_ramp_ms, self.config.sample_rate_hz);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.phase = 0.0;
        self.xo_left.reset();
        self.xo_right.reset();
        self.smooth_lfo_l = 0.0;
        self.smooth_lfo_r = 0.0;
        self.last_lfo_l = 0.0;
        self.last_lfo_r = 0.0;
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_l = sanitize_sample(left);
        let dry_r = sanitize_sample(right);
        let phase_l = wrap_phase_01(self.phase);
        let phase_r = wrap_phase_01(phase_l + self.config.stereo_phase_deg / 360.0);

        let raw_l = sample_lfo(self.config.waveform, phase_l, self.config.shape_skew);
        let raw_r = sample_lfo(self.config.waveform, phase_r, self.config.shape_skew);

        let (lfo_l, lfo_r) = match self.config.waveform {
            LfoWaveform::SquareRamp => {
                self.smooth_lfo_l = sanitize_sample(
                    self.smooth_lfo_l + self.ramp_coeff * (raw_l - self.smooth_lfo_l),
                );
                self.smooth_lfo_r = sanitize_sample(
                    self.smooth_lfo_r + self.ramp_coeff * (raw_r - self.smooth_lfo_r),
                );
                (
                    clamp_f32(self.smooth_lfo_l, -1.0, 1.0),
                    clamp_f32(self.smooth_lfo_r, -1.0, 1.0),
                )
            }
            _ => {
                self.smooth_lfo_l = raw_l;
                self.smooth_lfo_r = raw_r;
                (raw_l, raw_r)
            }
        };

        self.last_lfo_l = lfo_l;
        self.last_lfo_r = lfo_r;
        self.phase = wrap_phase_01(phase_l + self.phase_inc);

        let depth = self.config.depth;
        let (wet_l, wet_r) = match self.config.mode {
            TremoloMode::Harmonic => {
                let (low_l, high_l) = self.xo_left.split(dry_l, self.crossover_coeff);
                let (low_r, high_r) = self.xo_right.split(dry_r, self.crossover_coeff);
                let low_gain_l = 1.0 - depth * 0.5 * (1.0 - lfo_l);
                let high_gain_l = 1.0 - depth * 0.5 * (1.0 + lfo_l);
                let low_gain_r = 1.0 - depth * 0.5 * (1.0 - lfo_r);
                let high_gain_r = 1.0 - depth * 0.5 * (1.0 + lfo_r);
                (
                    low_l * low_gain_l + high_l * high_gain_l,
                    low_r * low_gain_r + high_r * high_gain_r,
                )
            }
            TremoloMode::Amplitude => {
                let gain_l = 1.0 - depth * 0.5 * (1.0 - lfo_l);
                let gain_r = 1.0 - depth * 0.5 * (1.0 - lfo_r);
                (dry_l * gain_l, dry_r * gain_r)
            }
            TremoloMode::AutoPan => {
                let pan = clamp_f32(lfo_l * depth, -1.0, 1.0);
                let angle_turns = (pan + 1.0) * 0.125;
                let gain_l = cos_turns(angle_turns);
                let gain_r = sin_turns(angle_turns);
                let mono = 0.5 * (dry_l + dry_r);
                (mono * gain_l, mono * gain_r)
            }
        };

        let mix = self.config.mix;
        let out_l = sanitize_sample(dry_l + mix * (wet_l - dry_l));
        let out_r = sanitize_sample(dry_r + mix * (wet_r - dry_r));
        (out_l, out_r)
    }

    pub fn process_stereo_slices(&mut self, left: &mut [f32], right: &mut [f32]) {
        let len = left.len().min(right.len());
        let mut idx = 0;
        while idx < len {
            let (out_l, out_r) = self.process_frame(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
    }

    fn recompute_coefficients(&mut self) {
        self.phase_inc = self.config.rate_hz / self.config.sample_rate_hz;
        self.crossover_coeff =
            compute_one_pole_coeff(self.config.crossover_hz, self.config.sample_rate_hz);
        self.ramp_coeff =
            compute_ramp_coeff(self.config.square_ramp_ms, self.config.sample_rate_hz);
    }
}

fn sanitize_sample(value: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    if value > -DENORMAL_FLOOR && value < DENORMAL_FLOOR {
        return 0.0;
    }
    value
}

fn clamp_f32(value: f32, lo: f32, hi: f32) -> f32 {
    if value < lo {
        lo
    } else if value > hi {
        hi
    } else {
        value
    }
}

fn wrap_phase_01(phase: f32) -> f32 {
    if !phase.is_finite() {
        return 0.0;
    }
    let wrapped = phase - floor_f32(phase);
    if wrapped >= 1.0 || wrapped < 0.0 {
        0.0
    } else {
        wrapped
    }
}

fn floor_f32(value: f32) -> f32 {
    let truncated = value as i32;
    let t = truncated as f32;
    if value < t { t - 1.0 } else { t }
}

fn sin_turns(turns: f32) -> f32 {
    let t = wrap_phase_01(turns);
    let q = if t < 0.25 {
        t
    } else if t < 0.75 {
        0.5 - t
    } else {
        t - 1.0
    };
    let x = q * TWO_PI;
    let x2 = x * x;
    let p = (((((1.0 / 362_880.0) * x2 - (1.0 / 5_040.0)) * x2 + (1.0 / 120.0)) * x2)
        - (1.0 / 6.0))
        * x2
        + 1.0;
    clamp_f32(x * p, -1.0, 1.0)
}

fn cos_turns(turns: f32) -> f32 {
    sin_turns(turns + 0.25)
}

fn exp_neg_f32(x: f32) -> f32 {
    if !x.is_finite() || x >= 40.0 {
        return 0.0;
    }
    if x <= 0.0 {
        return 1.0;
    }
    let mut reduced = x;
    let mut halvings = 0u32;
    while reduced > 0.25 && halvings < 12 {
        reduced *= 0.5;
        halvings += 1;
    }
    let y = -reduced;
    let mut val =
        (((((y / 5.0) + 1.0) * (y / 4.0) + 1.0) * (y / 3.0) + 1.0) * (y / 2.0) + 1.0) * y + 1.0;
    let mut i = 0u32;
    while i < halvings {
        val *= val;
        i += 1;
    }
    clamp_f32(val, 0.0, 1.0)
}

fn compute_one_pole_coeff(cutoff_hz: f32, sample_rate_hz: f32) -> f32 {
    let nyquist_cap = sample_rate_hz * 0.45;
    let fc = clamp_f32(cutoff_hz, MIN_CROSSOVER_HZ, nyquist_cap);
    let pole = exp_neg_f32(TWO_PI * fc / sample_rate_hz);
    clamp_f32(1.0 - pole, 0.0, 1.0)
}

fn compute_ramp_coeff(ramp_ms: f32, sample_rate_hz: f32) -> f32 {
    if ramp_ms <= 0.0 {
        return 1.0;
    }
    let samples = (ramp_ms * 0.001) * sample_rate_hz;
    if samples <= 1.0 {
        return 1.0;
    }
    let pole = exp_neg_f32(4.0 / samples);
    clamp_f32(1.0 - pole, 0.0, 1.0)
}

fn sample_lfo(waveform: LfoWaveform, phase: f32, shape_skew: f32) -> f32 {
    let p = wrap_phase_01(phase);
    match waveform {
        LfoWaveform::Sine => sin_turns(p),
        LfoWaveform::Triangle => {
            if p < 0.25 {
                p * 4.0
            } else if p < 0.75 {
                2.0 - p * 4.0
            } else {
                p * 4.0 - 4.0
            }
        }
        LfoWaveform::SquareRamp => {
            let duty = clamp_f32(0.5 + shape_skew * 0.45, 0.05, 0.95);
            if p < duty { 1.0 } else { -1.0 }
        }
        LfoWaveform::SkewedSine => {
            let pivot = clamp_f32(0.5 + shape_skew * 0.45, 0.05, 0.95);
            let warped = if p < pivot {
                0.5 * (p / pivot)
            } else {
                0.5 + 0.5 * ((p - pivot) / (1.0 - pivot))
            };
            sin_turns(warped)
        }
    }
}

#[cfg(test)]
mod tests;
