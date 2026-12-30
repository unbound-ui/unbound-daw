use serde::{Deserialize, Serialize};

use crate::smoother::flush_denormal;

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

const STAGE3_COEFFS_A: [f64; 2] = [0.031_237_063_144_809, 0.334_165_072_008_550];

const STAGE3_COEFFS_B: [f64; 2] = [0.132_980_913_765_771, 0.704_697_991_378_063];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum OversamplingRate {
    X1,
    X4,
    X8,
}

impl OversamplingRate {
    pub const fn factor(self) -> usize {
        match self {
            Self::X1 => 1,
            Self::X4 => 4,
            Self::X8 => 8,
        }
    }

    pub const fn factor_f64(self) -> f64 {
        match self {
            Self::X1 => 1.0,
            Self::X4 => 4.0,
            Self::X8 => 8.0,
        }
    }
}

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
struct HalfBandStage<const N: usize> {
    coeffs_a: [f64; N],
    coeffs_b: [f64; N],
    path_a: [AllpassSection; N],
    path_b: [AllpassSection; N],
}

impl<const N: usize> HalfBandStage<N> {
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

#[derive(Debug, Clone)]
pub struct HiirOversampler {
    rate: OversamplingRate,
    up_stage1: HalfBandStage<5>,
    up_stage2: HalfBandStage<3>,
    up_stage3: HalfBandStage<2>,
    down_stage3: HalfBandStage<2>,
    down_stage2: HalfBandStage<3>,
    down_stage1: HalfBandStage<5>,
}

impl HiirOversampler {
    pub const fn new(rate: OversamplingRate) -> Self {
        Self {
            rate,
            up_stage1: HalfBandStage::new(STAGE1_COEFFS_A, STAGE1_COEFFS_B),
            up_stage2: HalfBandStage::new(STAGE2_COEFFS_A, STAGE2_COEFFS_B),
            up_stage3: HalfBandStage::new(STAGE3_COEFFS_A, STAGE3_COEFFS_B),
            down_stage3: HalfBandStage::new(STAGE3_COEFFS_A, STAGE3_COEFFS_B),
            down_stage2: HalfBandStage::new(STAGE2_COEFFS_A, STAGE2_COEFFS_B),
            down_stage1: HalfBandStage::new(STAGE1_COEFFS_A, STAGE1_COEFFS_B),
        }
    }

    pub const fn rate(&self) -> OversamplingRate {
        self.rate
    }

    pub fn set_rate(&mut self, rate: OversamplingRate) {
        if self.rate != rate {
            self.rate = rate;
            self.reset();
        }
    }

    pub fn reset(&mut self) {
        self.up_stage1.reset();
        self.up_stage2.reset();
        self.up_stage3.reset();
        self.down_stage3.reset();
        self.down_stage2.reset();
        self.down_stage1.reset();
    }

    #[inline]
    pub fn upsample_sample(&mut self, input: f64, out: &mut [f64; 8]) -> usize {
        match self.rate {
            OversamplingRate::X1 => {
                out[0] = input;
                1
            }
            OversamplingRate::X4 => {
                let s2 = self.up_stage1.upsample_sample(input);
                let s4_0 = self.up_stage2.upsample_sample(s2[0]);
                let s4_1 = self.up_stage2.upsample_sample(s2[1]);
                out[0] = s4_0[0];
                out[1] = s4_0[1];
                out[2] = s4_1[0];
                out[3] = s4_1[1];
                4
            }
            OversamplingRate::X8 => {
                let s2 = self.up_stage1.upsample_sample(input);
                let s4_0 = self.up_stage2.upsample_sample(s2[0]);
                let s4_1 = self.up_stage2.upsample_sample(s2[1]);
                let s8_0 = self.up_stage3.upsample_sample(s4_0[0]);
                let s8_1 = self.up_stage3.upsample_sample(s4_0[1]);
                let s8_2 = self.up_stage3.upsample_sample(s4_1[0]);
                let s8_3 = self.up_stage3.upsample_sample(s4_1[1]);
                out[0] = s8_0[0];
                out[1] = s8_0[1];
                out[2] = s8_1[0];
                out[3] = s8_1[1];
                out[4] = s8_2[0];
                out[5] = s8_2[1];
                out[6] = s8_3[0];
                out[7] = s8_3[1];
                8
            }
        }
    }

    #[inline]
    pub fn downsample_sample(&mut self, samples: &[f64; 8]) -> f64 {
        match self.rate {
            OversamplingRate::X1 => samples[0],
            OversamplingRate::X4 => {
                let d2_0 = self.down_stage2.downsample_pair(samples[0], samples[1]);
                let d2_1 = self.down_stage2.downsample_pair(samples[2], samples[3]);
                self.down_stage1.downsample_pair(d2_0, d2_1)
            }
            OversamplingRate::X8 => {
                let d4_0 = self.down_stage3.downsample_pair(samples[0], samples[1]);
                let d4_1 = self.down_stage3.downsample_pair(samples[2], samples[3]);
                let d4_2 = self.down_stage3.downsample_pair(samples[4], samples[5]);
                let d4_3 = self.down_stage3.downsample_pair(samples[6], samples[7]);
                let d2_0 = self.down_stage2.downsample_pair(d4_0, d4_1);
                let d2_1 = self.down_stage2.downsample_pair(d4_2, d4_3);
                self.down_stage1.downsample_pair(d2_0, d2_1)
            }
        }
    }

    #[inline]
    pub fn process_sample_with<F>(&mut self, input: f64, mut f: F) -> f64
    where
        F: FnMut(f64) -> f64,
    {
        let mut buf = [0.0_f64; 8];
        let count = self.upsample_sample(input, &mut buf);
        for sample in buf.iter_mut().take(count) {
            *sample = f(*sample);
        }
        self.downsample_sample(&buf)
    }
}
