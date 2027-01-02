#![cfg_attr(not(test), no_std)]

use core::fmt;

const HILBERT_STAGE_COUNT: usize = 6;

const HILBERT_COEFF_DELAY: [f64; HILBERT_STAGE_COUNT] = [
    0.279960416043,
    0.680479588818,
    0.887715077353,
    0.963674989139,
    0.989188048687,
    0.998442082879,
];

const HILBERT_COEFF_DIRECT: [f64; HILBERT_STAGE_COUNT] = [
    0.082539070710,
    0.499242791573,
    0.807370064965,
    0.935735096013,
    0.979827099078,
    0.994760065515,
];

const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const FRAC_PI_2: f64 = core::f64::consts::FRAC_PI_2;
const INV_TAU: f64 = 1.0 / TAU;
const MIN_SAMPLE_RATE_HZ: f64 = 1000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HilbertSsbError {
    InvalidSampleRate,
    InvalidShiftFrequency,
    InvalidMix,
    InvalidStereoSpread,
    BufferLengthMismatch,
}

impl HilbertSsbError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限数且在 1000Hz 到 384000Hz 之间",
            Self::InvalidShiftFrequency => "频移频率必须为有限数且在奈奎斯特范围内",
            Self::InvalidMix => "干湿混合比例必须为有限数且在 0.0 到 1.0 之间",
            Self::InvalidStereoSpread => "立体声反向频移宽化系数必须为有限数且在 -1.0 到 1.0 之间",
            Self::BufferLengthMismatch => "输入与输出缓冲区长度不一致",
        }
    }
}

impl fmt::Display for HilbertSsbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModulationMode {
    UpperSideband,
    LowerSideband,
    RingModulation,
}

#[derive(Debug, Clone, Copy)]
pub struct HilbertSsbConfig {
    pub sample_rate_hz: f64,
    pub shift_hz: f64,
    pub mix: f32,
    pub stereo_spread: f32,
    pub mode: ModulationMode,
}

impl HilbertSsbConfig {
    pub fn new(
        sample_rate_hz: f64,
        shift_hz: f64,
        mix: f32,
        stereo_spread: f32,
        mode: ModulationMode,
    ) -> Self {
        Self {
            sample_rate_hz,
            shift_hz,
            mix,
            stereo_spread,
            mode,
        }
    }

    pub fn validate(&self) -> Result<(), HilbertSsbError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(HilbertSsbError::InvalidSampleRate);
        }
        let nyquist = self.sample_rate_hz * 0.5;
        if !self.shift_hz.is_finite() || self.shift_hz <= -nyquist || self.shift_hz >= nyquist {
            return Err(HilbertSsbError::InvalidShiftFrequency);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(HilbertSsbError::InvalidMix);
        }
        if !self.stereo_spread.is_finite() || self.stereo_spread < -1.0 || self.stereo_spread > 1.0
        {
            return Err(HilbertSsbError::InvalidStereoSpread);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
struct AllPassStage {
    coeff: f64,
    x1: f64,
    x2: f64,
    y1: f64,
    y2: f64,
}

impl AllPassStage {
    const fn new(coeff: f64) -> Self {
        Self {
            coeff,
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

    fn process(&mut self, input: f64) -> f64 {
        let output = self.coeff * (input + self.y2) - self.x2;
        let clean = if output.is_finite() { output } else { 0.0 };
        self.x2 = self.x1;
        self.x1 = input;
        self.y2 = self.y1;
        self.y1 = clean;
        clean
    }
}

#[derive(Debug, Clone, Copy)]
struct HilbertPair {
    delay_stages: [AllPassStage; HILBERT_STAGE_COUNT],
    direct_stages: [AllPassStage; HILBERT_STAGE_COUNT],
    delay_z1: f64,
}

impl HilbertPair {
    const fn new() -> Self {
        Self {
            delay_stages: [
                AllPassStage::new(HILBERT_COEFF_DELAY[0]),
                AllPassStage::new(HILBERT_COEFF_DELAY[1]),
                AllPassStage::new(HILBERT_COEFF_DELAY[2]),
                AllPassStage::new(HILBERT_COEFF_DELAY[3]),
                AllPassStage::new(HILBERT_COEFF_DELAY[4]),
                AllPassStage::new(HILBERT_COEFF_DELAY[5]),
            ],
            direct_stages: [
                AllPassStage::new(HILBERT_COEFF_DIRECT[0]),
                AllPassStage::new(HILBERT_COEFF_DIRECT[1]),
                AllPassStage::new(HILBERT_COEFF_DIRECT[2]),
                AllPassStage::new(HILBERT_COEFF_DIRECT[3]),
                AllPassStage::new(HILBERT_COEFF_DIRECT[4]),
                AllPassStage::new(HILBERT_COEFF_DIRECT[5]),
            ],
            delay_z1: 0.0,
        }
    }

    fn reset(&mut self) {
        for stage in &mut self.delay_stages {
            stage.reset();
        }
        for stage in &mut self.direct_stages {
            stage.reset();
        }
        self.delay_z1 = 0.0;
    }

    fn process(&mut self, input: f64) -> (f64, f64) {
        let mut branch_a = self.delay_z1;
        self.delay_z1 = input;
        for stage in &mut self.delay_stages {
            branch_a = stage.process(branch_a);
        }

        let mut branch_b = input;
        for stage in &mut self.direct_stages {
            branch_b = stage.process(branch_b);
        }

        (branch_a, branch_b)
    }
}

fn wrap_phase_tau(phase: f64) -> f64 {
    if !phase.is_finite() {
        return 0.0;
    }
    let turns = (phase * INV_TAU) as i64 as f64;
    let mut wrapped = phase - turns * TAU;
    if wrapped >= TAU {
        wrapped -= TAU;
    } else if wrapped < 0.0 {
        wrapped += TAU;
    }
    wrapped
}

fn poly_sin_cos_reduced(x: f64) -> (f64, f64) {
    let x2 = x * x;
    let sin_val = x
        * (1.0
            + x2 * (-1.0 / 6.0
                + x2 * (1.0 / 120.0
                    + x2 * (-1.0 / 5040.0
                        + x2 * (1.0 / 362_880.0
                            + x2 * (-1.0 / 39_916_800.0
                                + x2 * (1.0 / 6_227_020_800.0 - x2 / 1_307_674_368_000.0)))))));
    let cos_val = 1.0
        + x2 * (-0.5
            + x2 * (1.0 / 24.0
                + x2 * (-1.0 / 720.0
                    + x2 * (1.0 / 40_320.0
                        + x2 * (-1.0 / 3_628_800.0
                            + x2 * (1.0 / 479_001_600.0
                                + x2 * (-1.0 / 87_178_291_200.0 + x2 / 20_922_789_888_000.0)))))));
    (sin_val, cos_val)
}

pub fn sin_cos_core(angle_rad: f64) -> (f64, f64) {
    let wrapped = wrap_phase_tau(angle_rad);
    if wrapped <= FRAC_PI_2 {
        poly_sin_cos_reduced(wrapped)
    } else if wrapped <= PI {
        let (s, c) = poly_sin_cos_reduced(PI - wrapped);
        (s, -c)
    } else if wrapped <= PI + FRAC_PI_2 {
        let (s, c) = poly_sin_cos_reduced(wrapped - PI);
        (-s, -c)
    } else {
        let (s, c) = poly_sin_cos_reduced(TAU - wrapped);
        (-s, c)
    }
}

#[derive(Debug, Clone, Copy)]
struct QuadratureOscillator {
    phase: f64,
    phase_inc: f64,
}

impl QuadratureOscillator {
    const fn new(phase_inc: f64) -> Self {
        Self {
            phase: 0.0,
            phase_inc,
        }
    }

    fn set_frequency(&mut self, freq_hz: f64, sample_rate_hz: f64) {
        self.phase_inc = TAU * freq_hz / sample_rate_hz;
    }

    fn reset(&mut self) {
        self.phase = 0.0;
    }

    fn next_sin_cos(&mut self) -> (f64, f64) {
        let (s, c) = sin_cos_core(self.phase);
        self.phase += self.phase_inc;
        if self.phase >= TAU {
            self.phase -= TAU;
        } else if self.phase < 0.0 {
            self.phase += TAU;
        }
        (s, c)
    }
}

fn sanitize_f32(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

fn modulate_sample(in_phase: f64, quad: f64, sin_c: f64, cos_c: f64, mode: ModulationMode) -> f64 {
    let result = match mode {
        ModulationMode::UpperSideband => in_phase * cos_c + quad * sin_c,
        ModulationMode::LowerSideband => in_phase * cos_c - quad * sin_c,
        ModulationMode::RingModulation => in_phase * cos_c,
    };
    if result.is_finite() { result } else { 0.0 }
}

fn compute_stereo_frequencies(shift_hz: f64, stereo_spread: f32) -> (f64, f64) {
    let spread = stereo_spread as f64;
    let left_freq = if spread < 0.0 {
        shift_hz * (1.0 + 2.0 * spread)
    } else {
        shift_hz
    };
    let right_freq = if spread >= 0.0 {
        shift_hz * (1.0 - 2.0 * spread)
    } else {
        shift_hz
    };
    (left_freq, right_freq)
}

#[derive(Debug, Clone)]
pub struct HilbertSsbShifter {
    config: HilbertSsbConfig,
    hilbert_left: HilbertPair,
    hilbert_right: HilbertPair,
    osc_left: QuadratureOscillator,
    osc_right: QuadratureOscillator,
}

impl HilbertSsbShifter {
    pub fn new(config: HilbertSsbConfig) -> Result<Self, HilbertSsbError> {
        config.validate()?;
        let (left_freq, right_freq) =
            compute_stereo_frequencies(config.shift_hz, config.stereo_spread);
        Ok(Self {
            config,
            hilbert_left: HilbertPair::new(),
            hilbert_right: HilbertPair::new(),
            osc_left: QuadratureOscillator::new(TAU * left_freq / config.sample_rate_hz),
            osc_right: QuadratureOscillator::new(TAU * right_freq / config.sample_rate_hz),
        })
    }

    pub fn config(&self) -> HilbertSsbConfig {
        self.config
    }

    pub fn reset(&mut self) {
        self.hilbert_left.reset();
        self.hilbert_right.reset();
        self.osc_left.reset();
        self.osc_right.reset();
    }

    pub fn set_shift_hz(&mut self, shift_hz: f64) -> Result<(), HilbertSsbError> {
        let mut next = self.config;
        next.shift_hz = shift_hz;
        next.validate()?;
        self.config = next;
        self.sync_oscillators();
        Ok(())
    }

    pub fn set_mix(&mut self, mix: f32) -> Result<(), HilbertSsbError> {
        let mut next = self.config;
        next.mix = mix;
        next.validate()?;
        self.config = next;
        Ok(())
    }

    pub fn set_stereo_spread(&mut self, stereo_spread: f32) -> Result<(), HilbertSsbError> {
        let mut next = self.config;
        next.stereo_spread = stereo_spread;
        next.validate()?;
        self.config = next;
        self.sync_oscillators();
        Ok(())
    }

    pub fn set_mode(&mut self, mode: ModulationMode) {
        self.config.mode = mode;
    }

    pub fn set_config(&mut self, config: HilbertSsbConfig) -> Result<(), HilbertSsbError> {
        config.validate()?;
        self.config = config;
        self.sync_oscillators();
        Ok(())
    }

    fn sync_oscillators(&mut self) {
        let (left_freq, right_freq) =
            compute_stereo_frequencies(self.config.shift_hz, self.config.stereo_spread);
        self.osc_left
            .set_frequency(left_freq, self.config.sample_rate_hz);
        self.osc_right
            .set_frequency(right_freq, self.config.sample_rate_hz);
    }

    pub fn process_sample_mono(&mut self, input: f32) -> f32 {
        let dry = sanitize_f32(input);
        let (in_phase, quad) = self.hilbert_left.process(dry as f64);
        let (sin_c, cos_c) = self.osc_left.next_sin_cos();
        let wet = modulate_sample(in_phase, quad, sin_c, cos_c, self.config.mode) as f32;
        let mix = self.config.mix;
        sanitize_f32(dry * (1.0 - mix) + wet * mix)
    }

    pub fn process_sample_stereo(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_l = sanitize_f32(left);
        let dry_r = sanitize_f32(right);

        let (i_l, q_l) = self.hilbert_left.process(dry_l as f64);
        let (i_r, q_r) = self.hilbert_right.process(dry_r as f64);

        let (sin_l, cos_l) = self.osc_left.next_sin_cos();
        let (sin_r, cos_r) = self.osc_right.next_sin_cos();

        let wet_l = modulate_sample(i_l, q_l, sin_l, cos_l, self.config.mode) as f32;
        let wet_r = modulate_sample(i_r, q_r, sin_r, cos_r, self.config.mode) as f32;

        let mix = self.config.mix;
        let dry_gain = 1.0 - mix;
        let out_l = sanitize_f32(dry_l * dry_gain + wet_l * mix);
        let out_r = sanitize_f32(dry_r * dry_gain + wet_r * mix);
        (out_l, out_r)
    }

    pub fn process_block_mono(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), HilbertSsbError> {
        if input.len() != output.len() {
            return Err(HilbertSsbError::BufferLengthMismatch);
        }
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            *dst = self.process_sample_mono(*src);
        }
        Ok(())
    }

    pub fn process_block_stereo(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<(), HilbertSsbError> {
        if in_left.len() != in_right.len()
            || in_left.len() != out_left.len()
            || in_left.len() != out_right.len()
        {
            return Err(HilbertSsbError::BufferLengthMismatch);
        }
        for (((sl, sr), dl), dr) in in_left
            .iter()
            .zip(in_right.iter())
            .zip(out_left.iter_mut())
            .zip(out_right.iter_mut())
        {
            let (ol, or) = self.process_sample_stereo(*sl, *sr);
            *dl = ol;
            *dr = or;
        }
        Ok(())
    }

    pub fn process_block_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), HilbertSsbError> {
        if left.len() != right.len() {
            return Err(HilbertSsbError::BufferLengthMismatch);
        }
        for (sl, sr) in left.iter_mut().zip(right.iter_mut()) {
            let (ol, or) = self.process_sample_stereo(*sl, *sr);
            *sl = ol;
            *sr = or;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
