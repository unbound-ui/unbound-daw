use crate::smoother::flush_denormal;
use crate::tape_console_dsp::hysteresis_ja::sanitize_f64;

const STAGE1_ODD_LEN: usize = 24;
const STAGE1_RING_LEN: usize = 128;
const STAGE1_RING_MASK: usize = STAGE1_RING_LEN - 1;
const STAGE1_CENTER_OFFSET: usize = 47;

const STAGE1_ODD_COEFFS: [f64; STAGE1_ODD_LEN] = [
    3.176_126_930_394_611_6e-1,
    -1.040_281_865_257_019_2e-1,
    6.025_758_512_747_392e-2,
    -4.081_767_483_199_604e-2,
    2.956_657_339_154_447_3e-2,
    -2.211_628_252_111_710_5e-2,
    1.678_678_220_103e-2,
    -1.279_655_876_393_945_8e-2,
    9.730_454_951_767_121e-3,
    -7.343_913_730_443_895e-3,
    5.479_549_177_547_326e-3,
    -4.027_801_546_811_78e-3,
    2.907_055_218_501_569e-3,
    -2.053_136_059_172_608_3e-3,
    1.413_621_805_740_492e-3,
    -9.447_196_477_987_412e-4,
    6.095_296_181_352_659e-4,
    -3.770_402_167_479_850_5e-4,
    2.214_843_061_513_047_6e-4,
    -1.218_441_547_904_227_3e-4,
    6.139_176_662_919_033e-5,
    -2.721_163_093_358_304e-5,
    9.691_434_036_418_081e-6,
    -1.989_406_778_834_824_4e-6,
];

const STAGE2_ODD_LEN: usize = 12;
const STAGE2_RING_LEN: usize = 64;
const STAGE2_RING_MASK: usize = STAGE2_RING_LEN - 1;
const STAGE2_CENTER_OFFSET: usize = 23;

const STAGE2_ODD_COEFFS: [f64; STAGE2_ODD_LEN] = [
    3.153_180_760_710_643e-1,
    -9.742_809_557_719_767e-2,
    5.014_422_468_850_509e-2,
    -2.833_132_393_982_526e-2,
    1.597_856_349_939_095_7e-2,
    -8.612_385_015_596_358e-3,
    4.301_820_555_334_792e-3,
    -1.929_981_969_374_98e-3,
    7.456_002_320_077_448e-4,
    -2.307_011_532_763_637_5e-4,
    4.836_452_541_720_88e-5,
    -3.056_816_882_724_756e-6,
];

const ADAA_EPSILON: f64 = 1e-6;

#[inline]
pub fn tanh_antiderivative_1(x: f64) -> f64 {
    let ax = x.abs();
    ax + (-2.0 * ax).exp().ln_1p() - std::f64::consts::LN_2
}

#[inline]
pub fn soft_asym_shaper(x: f64, asymmetry: f64) -> f64 {
    let t = x.tanh();
    t + asymmetry * 0.35 * t * t
}

#[inline]
pub fn soft_asym_antiderivative_1(x: f64, asymmetry: f64) -> f64 {
    let f_sym = tanh_antiderivative_1(x);
    if asymmetry.abs() < 1e-9 {
        return f_sym;
    }
    f_sym + asymmetry * 0.35 * (x - x.tanh())
}

#[derive(Debug, Clone, Copy)]
pub struct AdaaSaturator {
    x_prev: f64,
    f1_prev: f64,
    d1_prev: f64,
    x_prev2: f64,
    asymmetry: f64,
    second_order: bool,
}

impl AdaaSaturator {
    pub const fn new(asymmetry: f64, second_order: bool) -> Self {
        Self {
            x_prev: 0.0,
            f1_prev: 0.0,
            d1_prev: 0.0,
            x_prev2: 0.0,
            asymmetry,
            second_order,
        }
    }

    pub fn set_asymmetry(&mut self, asymmetry: f64) {
        self.asymmetry = sanitize_f64(asymmetry).clamp(-0.6, 0.6);
    }

    #[inline]
    fn eval_direct(&self, x: f64) -> f64 {
        soft_asym_shaper(x, self.asymmetry)
    }

    #[inline]
    fn eval_f1(&self, x: f64) -> f64 {
        soft_asym_antiderivative_1(x, self.asymmetry)
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64) -> f64 {
        let x = sanitize_f64(input).clamp(-24.0, 24.0);
        let f1 = self.eval_f1(x);
        let dx = x - self.x_prev;
        let y1 = if dx.abs() < ADAA_EPSILON {
            self.eval_direct(0.5 * (x + self.x_prev))
        } else {
            (f1 - self.f1_prev) / dx
        };

        let out = if self.second_order {
            let dx2 = x - self.x_prev2;
            let blended = if dx2.abs() < ADAA_EPSILON {
                y1
            } else {
                0.5 * (y1 + self.d1_prev)
            };
            self.d1_prev = flush_denormal(y1);
            self.x_prev2 = self.x_prev;
            blended
        } else {
            y1
        };

        self.x_prev = x;
        self.f1_prev = flush_denormal(f1);
        flush_denormal(out)
    }

    pub fn flush_state(&mut self) {
        self.x_prev = flush_denormal(self.x_prev);
        self.f1_prev = flush_denormal(self.f1_prev);
        self.d1_prev = flush_denormal(self.d1_prev);
        self.x_prev2 = flush_denormal(self.x_prev2);
    }

    pub fn reset(&mut self) {
        self.x_prev = 0.0;
        self.f1_prev = 0.0;
        self.d1_prev = 0.0;
        self.x_prev2 = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
struct HalfBandStage1 {
    up_ring: [f64; STAGE1_RING_LEN],
    up_write: usize,
    down_ring: [f64; STAGE1_RING_LEN],
    down_write: usize,
}

impl HalfBandStage1 {
    const fn new() -> Self {
        Self {
            up_ring: [0.0; STAGE1_RING_LEN],
            up_write: 0,
            down_ring: [0.0; STAGE1_RING_LEN],
            down_write: 0,
        }
    }

    #[inline]
    fn upsample_2x(&mut self, input: f64) -> [f64; 2] {
        let x = sanitize_f64(input);
        self.up_ring[self.up_write] = x;
        let center_idx = self.up_write.wrapping_sub(STAGE1_ODD_LEN) & STAGE1_RING_MASK;
        let even_out = self.up_ring[center_idx];

        let mut odd_acc = 0.0;
        for (i, &c) in STAGE1_ODD_COEFFS.iter().enumerate() {
            let idx_a = self.up_write.wrapping_sub(STAGE1_ODD_LEN - 1 - i) & STAGE1_RING_MASK;
            let idx_b = self.up_write.wrapping_sub(STAGE1_ODD_LEN + i) & STAGE1_RING_MASK;
            odd_acc += c * (self.up_ring[idx_a] + self.up_ring[idx_b]);
        }

        self.up_write = (self.up_write + 1) & STAGE1_RING_MASK;
        [flush_denormal(even_out), flush_denormal(2.0 * odd_acc)]
    }

    #[inline]
    fn downsample_2x(&mut self, pair: [f64; 2]) -> f64 {
        self.down_ring[self.down_write] = sanitize_f64(pair[0]);
        self.down_write = (self.down_write + 1) & STAGE1_RING_MASK;
        self.down_ring[self.down_write] = sanitize_f64(pair[1]);

        let center_pos = self.down_write.wrapping_sub(STAGE1_CENTER_OFFSET) & STAGE1_RING_MASK;
        let mut acc = 0.5 * self.down_ring[center_pos];
        for (i, &c) in STAGE1_ODD_COEFFS.iter().enumerate() {
            let offset = 2 * i + 1;
            let idx_a = center_pos.wrapping_sub(offset) & STAGE1_RING_MASK;
            let idx_b = center_pos.wrapping_add(offset) & STAGE1_RING_MASK;
            acc += c * (self.down_ring[idx_a] + self.down_ring[idx_b]);
        }

        self.down_write = (self.down_write + 1) & STAGE1_RING_MASK;
        flush_denormal(acc)
    }

    fn flush_state(&mut self) {
        for v in &mut self.up_ring {
            *v = flush_denormal(*v);
        }
        for v in &mut self.down_ring {
            *v = flush_denormal(*v);
        }
    }

    fn reset(&mut self) {
        self.up_ring.fill(0.0);
        self.up_write = 0;
        self.down_ring.fill(0.0);
        self.down_write = 0;
    }
}

#[derive(Debug, Clone, Copy)]
struct HalfBandStage2 {
    up_ring: [f64; STAGE2_RING_LEN],
    up_write: usize,
    down_ring: [f64; STAGE2_RING_LEN],
    down_write: usize,
}

impl HalfBandStage2 {
    const fn new() -> Self {
        Self {
            up_ring: [0.0; STAGE2_RING_LEN],
            up_write: 0,
            down_ring: [0.0; STAGE2_RING_LEN],
            down_write: 0,
        }
    }

    #[inline]
    fn upsample_2x(&mut self, input: f64) -> [f64; 2] {
        let x = sanitize_f64(input);
        self.up_ring[self.up_write] = x;
        let center_idx = self.up_write.wrapping_sub(STAGE2_ODD_LEN) & STAGE2_RING_MASK;
        let even_out = self.up_ring[center_idx];

        let mut odd_acc = 0.0;
        for (i, &c) in STAGE2_ODD_COEFFS.iter().enumerate() {
            let idx_a = self.up_write.wrapping_sub(STAGE2_ODD_LEN - 1 - i) & STAGE2_RING_MASK;
            let idx_b = self.up_write.wrapping_sub(STAGE2_ODD_LEN + i) & STAGE2_RING_MASK;
            odd_acc += c * (self.up_ring[idx_a] + self.up_ring[idx_b]);
        }

        self.up_write = (self.up_write + 1) & STAGE2_RING_MASK;
        [flush_denormal(even_out), flush_denormal(2.0 * odd_acc)]
    }

    #[inline]
    fn downsample_2x(&mut self, pair: [f64; 2]) -> f64 {
        self.down_ring[self.down_write] = sanitize_f64(pair[0]);
        self.down_write = (self.down_write + 1) & STAGE2_RING_MASK;
        self.down_ring[self.down_write] = sanitize_f64(pair[1]);

        let center_pos = self.down_write.wrapping_sub(STAGE2_CENTER_OFFSET) & STAGE2_RING_MASK;
        let mut acc = 0.5 * self.down_ring[center_pos];
        for (i, &c) in STAGE2_ODD_COEFFS.iter().enumerate() {
            let offset = 2 * i + 1;
            let idx_a = center_pos.wrapping_sub(offset) & STAGE2_RING_MASK;
            let idx_b = center_pos.wrapping_add(offset) & STAGE2_RING_MASK;
            acc += c * (self.down_ring[idx_a] + self.down_ring[idx_b]);
        }

        self.down_write = (self.down_write + 1) & STAGE2_RING_MASK;
        flush_denormal(acc)
    }

    fn flush_state(&mut self) {
        for v in &mut self.up_ring {
            *v = flush_denormal(*v);
        }
        for v in &mut self.down_ring {
            *v = flush_denormal(*v);
        }
    }

    fn reset(&mut self) {
        self.up_ring.fill(0.0);
        self.up_write = 0;
        self.down_ring.fill(0.0);
        self.down_write = 0;
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PolyphaseOversampler4x {
    stage1: HalfBandStage1,
    stage2: HalfBandStage2,
}

impl PolyphaseOversampler4x {
    pub const fn new() -> Self {
        Self {
            stage1: HalfBandStage1::new(),
            stage2: HalfBandStage2::new(),
        }
    }

    pub const fn latency_samples(&self) -> usize {
        59
    }

    #[inline]
    pub fn upsample_4x(&mut self, input: f64) -> [f64; 4] {
        let s2 = self.stage1.upsample_2x(input);
        let a = self.stage2.upsample_2x(s2[0]);
        let b = self.stage2.upsample_2x(s2[1]);
        [a[0], a[1], b[0], b[1]]
    }

    #[inline]
    pub fn downsample_4x(&mut self, quad: [f64; 4]) -> f64 {
        let d0 = self.stage2.downsample_2x([quad[0], quad[1]]);
        let d1 = self.stage2.downsample_2x([quad[2], quad[3]]);
        self.stage1.downsample_2x([d0, d1])
    }

    #[inline]
    pub fn process_4x<F>(&mut self, input: f64, mut nonlinear_fn: F) -> f64
    where
        F: FnMut(f64) -> f64,
    {
        let mut quad = self.upsample_4x(input);
        for sample in &mut quad {
            *sample = sanitize_f64(nonlinear_fn(*sample));
        }
        self.downsample_4x(quad)
    }

    pub fn flush_state(&mut self) {
        self.stage1.flush_state();
        self.stage2.flush_state();
    }

    pub fn reset(&mut self) {
        self.stage1.reset();
        self.stage2.reset();
    }
}

impl Default for PolyphaseOversampler4x {
    fn default() -> Self {
        Self::new()
    }
}
