use crate::smoother::flush_denormal;

use super::config::TapeOversamplingMode;

const STAGE1_COEFFS_A: [f64; 5] = [
    0.007_987_548_962_961,
    0.072_071_671_786_076,
    0.201_580_829_551_205,
    0.401_901_899_621_168,
    0.691_952_094_692_368,
];

const STAGE1_COEFFS_B: [f64; 5] = [
    0.031_979_143_946_531,
    0.128_469_550_338_325,
    0.292_210_513_008_714,
    0.533_488_891_812_662,
    0.885_750_342_440_857,
];

const STAGE2_COEFFS_A: [f64; 3] = [
    0.015_386_025_603_554,
    0.148_658_588_609_303,
    0.483_987_841_333_830,
];

const STAGE2_COEFFS_B: [f64; 3] = [
    0.063_165_764_010_492,
    0.282_463_067_128_229,
    0.789_065_142_814_287,
];

const OVERSAMPLER_4X_LATENCY_SAMPLES: usize = 2;

#[derive(Debug, Clone, Copy, Default)]
struct AllpassSection {
    x_prev: f64,
    y_prev: f64,
}

impl AllpassSection {
    #[inline]
    fn process(&mut self, input: f64, coeff: f64) -> f64 {
        let out = flush_denormal(coeff * (input - self.y_prev) + self.x_prev);
        self.x_prev = input;
        self.y_prev = out;
        out
    }

    fn reset(&mut self) {
        self.x_prev = 0.0;
        self.y_prev = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
struct PolyphaseHalfBandStage<const N: usize> {
    coeffs_a: [f64; N],
    coeffs_b: [f64; N],
    path_a: [AllpassSection; N],
    path_b: [AllpassSection; N],
}

impl<const N: usize> PolyphaseHalfBandStage<N> {
    const fn new(coeffs_a: [f64; N], coeffs_b: [f64; N]) -> Self {
        Self {
            coeffs_a,
            coeffs_b,
            path_a: [AllpassSection {
                x_prev: 0.0,
                y_prev: 0.0,
            }; N],
            path_b: [AllpassSection {
                x_prev: 0.0,
                y_prev: 0.0,
            }; N],
        }
    }

    #[inline]
    fn process_path_a(&mut self, mut x: f64) -> f64 {
        for i in 0..N {
            x = self.path_a[i].process(x, self.coeffs_a[i]);
        }
        x
    }

    #[inline]
    fn process_path_b(&mut self, mut x: f64) -> f64 {
        for i in 0..N {
            x = self.path_b[i].process(x, self.coeffs_b[i]);
        }
        x
    }

    #[inline]
    fn upsample_sample(&mut self, input: f64) -> [f64; 2] {
        let even = self.process_path_a(input);
        let odd = self.process_path_b(input);
        [even, odd]
    }

    #[inline]
    fn downsample_pair(&mut self, s0: f64, s1: f64) -> f64 {
        let out_a = self.process_path_a(s1);
        let out_b = self.process_path_b(s0);
        0.5 * (out_a + out_b)
    }

    fn reset(&mut self) {
        for section in &mut self.path_a {
            section.reset();
        }
        for section in &mut self.path_b {
            section.reset();
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct HalfBandOversampler4x {
    mode: TapeOversamplingMode,
    up_stage1: PolyphaseHalfBandStage<5>,
    up_stage2: PolyphaseHalfBandStage<3>,
    down_stage2: PolyphaseHalfBandStage<3>,
    down_stage1: PolyphaseHalfBandStage<5>,
}

impl HalfBandOversampler4x {
    pub const fn new(mode: TapeOversamplingMode) -> Self {
        Self {
            mode,
            up_stage1: PolyphaseHalfBandStage::new(STAGE1_COEFFS_A, STAGE1_COEFFS_B),
            up_stage2: PolyphaseHalfBandStage::new(STAGE2_COEFFS_A, STAGE2_COEFFS_B),
            down_stage2: PolyphaseHalfBandStage::new(STAGE2_COEFFS_A, STAGE2_COEFFS_B),
            down_stage1: PolyphaseHalfBandStage::new(STAGE1_COEFFS_A, STAGE1_COEFFS_B),
        }
    }

    pub const fn mode(&self) -> TapeOversamplingMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: TapeOversamplingMode) {
        if self.mode != mode {
            self.mode = mode;
            self.reset();
        }
    }

    pub const fn latency_samples(&self) -> usize {
        match self.mode {
            TapeOversamplingMode::X1 => 0,
            TapeOversamplingMode::X4 => OVERSAMPLER_4X_LATENCY_SAMPLES,
        }
    }

    pub fn reset(&mut self) {
        self.up_stage1.reset();
        self.up_stage2.reset();
        self.down_stage2.reset();
        self.down_stage1.reset();
    }

    #[inline]
    pub fn upsample_4x(&mut self, input: f64) -> [f64; 4] {
        let [s0, s1] = self.up_stage1.upsample_sample(input);
        let [q0, q1] = self.up_stage2.upsample_sample(s0);
        let [q2, q3] = self.up_stage2.upsample_sample(s1);
        [q0, q1, q2, q3]
    }

    #[inline]
    pub fn downsample_4x(&mut self, samples: [f64; 4]) -> f64 {
        let d0 = self.down_stage2.downsample_pair(samples[0], samples[1]);
        let d1 = self.down_stage2.downsample_pair(samples[2], samples[3]);
        self.down_stage1.downsample_pair(d0, d1)
    }

    #[inline]
    pub fn process_sample<F>(&mut self, input: f64, mut kernel: F) -> f64
    where
        F: FnMut(f64) -> f64,
    {
        match self.mode {
            TapeOversamplingMode::X1 => kernel(input),
            TapeOversamplingMode::X4 => {
                let mut quad = self.upsample_4x(input);
                for sample in &mut quad {
                    *sample = kernel(*sample);
                }
                self.downsample_4x(quad)
            }
        }
    }
}
