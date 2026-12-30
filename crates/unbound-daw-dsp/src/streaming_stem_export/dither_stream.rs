use crate::RenderSeed;

use super::spec::{StreamDitherMode, StreamingBitDepth};

#[derive(Debug, Clone, Copy)]
struct DitherRng {
    state: u64,
}

impl DitherRng {
    const fn new(seed: u64) -> Self {
        let init = if seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            seed ^ 0xA076_1D64_78BD_642F
        };
        Self { state: init }
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn next_unit_f64(&mut self) -> f64 {
        let bits = self.next_u64() >> 11;
        (bits as f64) * (1.0 / ((1_u64 << 53) as f64))
    }

    fn next_tpdf_lsb(&mut self) -> f64 {
        self.next_unit_f64() - self.next_unit_f64()
    }
}

#[derive(Debug, Clone)]
pub struct StreamingDitherState {
    bit_depth: StreamingBitDepth,
    mode: StreamDitherMode,
    rng_l: DitherRng,
    rng_r: DitherRng,
    prev_err_l: f64,
    prev_err_r: f64,
}

impl StreamingDitherState {
    pub const fn new(
        bit_depth: StreamingBitDepth,
        mode: StreamDitherMode,
        seed: RenderSeed,
        stem_salt: u64,
    ) -> Self {
        let base = seed
            .get()
            .wrapping_add(stem_salt.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        Self {
            bit_depth,
            mode,
            rng_l: DitherRng::new(base),
            rng_r: DitherRng::new(base.wrapping_add(0xD1B5_4A32_D192_ED03)),
            prev_err_l: 0.0,
            prev_err_r: 0.0,
        }
    }

    pub const fn bit_depth(&self) -> StreamingBitDepth {
        self.bit_depth
    }

    pub const fn mode(&self) -> StreamDitherMode {
        self.mode
    }

    pub fn quantize_chunk_to_i32(
        &mut self,
        left: &[f32],
        right: &[f32],
        out_l: &mut Vec<i32>,
        out_r: &mut Vec<i32>,
    ) {
        let frames = left.len().min(right.len());
        out_l.clear();
        out_r.clear();
        if out_l.capacity() < frames {
            out_l.reserve(frames - out_l.capacity());
        }
        if out_r.capacity() < frames {
            out_r.reserve(frames - out_r.capacity());
        }
        let (scale, min_q, max_q) = bit_depth_bounds(self.bit_depth);
        for i in 0..frames {
            let ql = quantize_sample(
                left[i],
                scale,
                min_q,
                max_q,
                self.mode,
                &mut self.rng_l,
                &mut self.prev_err_l,
            );
            let qr = quantize_sample(
                right[i],
                scale,
                min_q,
                max_q,
                self.mode,
                &mut self.rng_r,
                &mut self.prev_err_r,
            );
            out_l.push(ql);
            out_r.push(qr);
        }
    }
}

const fn bit_depth_bounds(bit_depth: StreamingBitDepth) -> (f64, i32, i32) {
    match bit_depth {
        StreamingBitDepth::Pcm16 => (32_767.0, -32_768, 32_767),
        StreamingBitDepth::Pcm24 | StreamingBitDepth::Float32 => {
            (8_388_607.0, -8_388_608, 8_388_607)
        }
    }
}

fn quantize_sample(
    sample: f32,
    scale: f64,
    min_q: i32,
    max_q: i32,
    mode: StreamDitherMode,
    rng: &mut DitherRng,
    prev_err: &mut f64,
) -> i32 {
    let clamped = if sample.is_finite() {
        f64::from(sample).clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let scaled = clamped * scale;
    let q = match mode {
        StreamDitherMode::Off => scaled.round(),
        StreamDitherMode::Tpdf => (scaled + rng.next_tpdf_lsb()).round(),
        StreamDitherMode::TpdfNoiseShaped => {
            let shaped = scaled - 0.5 * *prev_err;
            let dithered = (shaped + rng.next_tpdf_lsb()).round();
            *prev_err = dithered - shaped;
            dithered
        }
    };
    (q as i64).clamp(i64::from(min_q), i64::from(max_q)) as i32
}
