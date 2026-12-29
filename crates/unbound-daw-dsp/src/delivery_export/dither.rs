use super::presets::DitherMode;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QuantizationErrorStats {
    pub rms_error: f64,
    pub mean_error: f64,
    pub high_freq_error_ratio: f64,
    pub signal_error_correlation: f64,
}

struct XorShift64 {
    state: u64,
}

impl XorShift64 {
    fn new(seed: u64) -> Self {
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

fn bit_depth_bounds(bit_depth: u16) -> (f64, i32, i32) {
    match bit_depth {
        24 => (8_388_607.0, -8_388_608, 8_388_607),
        _ => (32_767.0, -32_768, 32_767),
    }
}

fn quantize_channel(
    samples: &[f32],
    bit_depth: u16,
    mode: DitherMode,
    seed: u64,
) -> Vec<i32> {
    let (scale, min_q, max_q) = bit_depth_bounds(bit_depth);
    let mut rng = XorShift64::new(seed);
    let mut out = Vec::with_capacity(samples.len());
    let mut prev_err = 0.0_f64;

    for &sample in samples {
        let clamped = if sample.is_finite() {
            f64::from(sample).clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let scaled = clamped * scale;
        let q = match mode {
            DitherMode::Off => scaled.round(),
            DitherMode::Tpdf => (scaled + rng.next_tpdf_lsb()).round(),
            DitherMode::TpdfNoiseShaped => {
                let shaped = scaled - 0.5 * prev_err;
                let dithered = (shaped + rng.next_tpdf_lsb()).round();
                prev_err = dithered - shaped;
                dithered
            }
        };
        let clamped_i32 = (q as i64).clamp(i64::from(min_q), i64::from(max_q)) as i32;
        out.push(clamped_i32);
    }

    out
}

pub fn quantize_stereo_with_dither(
    left: &[f32],
    right: &[f32],
    bit_depth: u16,
    mode: DitherMode,
    seed: u64,
) -> (Vec<i32>, Vec<i32>) {
    let frames = left.len().min(right.len());
    let l_pcm = quantize_channel(&left[..frames], bit_depth, mode, seed);
    let r_pcm = quantize_channel(
        &right[..frames],
        bit_depth,
        mode,
        seed.wrapping_add(0xD1B5_4A32_D192_ED03),
    );
    (l_pcm, r_pcm)
}

pub fn dequantize_pcm_to_f32(pcm: &[i32], bit_depth: u16) -> Vec<f32> {
    let (scale, _, _) = bit_depth_bounds(bit_depth);
    pcm.iter().map(|&v| (f64::from(v) / scale) as f32).collect()
}

pub fn analyze_quantization_error(original: &[f32], quantized: &[f32]) -> QuantizationErrorStats {
    let n = original.len().min(quantized.len());
    if n == 0 {
        return QuantizationErrorStats {
            rms_error: 0.0,
            mean_error: 0.0,
            high_freq_error_ratio: 0.0,
            signal_error_correlation: 0.0,
        };
    }

    let mut errors = Vec::with_capacity(n);
    let mut sum_err = 0.0_f64;
    let mut sum_sq_err = 0.0_f64;
    let mut sum_sig = 0.0_f64;
    for i in 0..n {
        let s = f64::from(original[i]);
        let e = f64::from(quantized[i]) - s;
        errors.push(e);
        sum_err += e;
        sum_sq_err += e * e;
        sum_sig += s;
    }

    let n_f = n as f64;
    let mean_error = sum_err / n_f;
    let rms_error = (sum_sq_err / n_f).sqrt();
    let mean_sig = sum_sig / n_f;

    let mut cov = 0.0_f64;
    let mut var_sig = 0.0_f64;
    let mut var_err = 0.0_f64;
    for i in 0..n {
        let ds = f64::from(original[i]) - mean_sig;
        let de = errors[i] - mean_error;
        cov += ds * de;
        var_sig += ds * ds;
        var_err += de * de;
    }
    let denom = (var_sig * var_err).sqrt();
    let signal_error_correlation = if denom > 1e-18 {
        (cov / denom).clamp(-1.0, 1.0)
    } else {
        0.0
    };

    let mut diff_energy = 0.0_f64;
    let mut sum_energy = 0.0_f64;
    for i in 1..n {
        let d = errors[i] - errors[i - 1];
        let a = errors[i] + errors[i - 1];
        diff_energy += d * d;
        sum_energy += a * a;
    }
    let total = diff_energy + sum_energy;
    let high_freq_error_ratio = if total > 1e-24 {
        (diff_energy / total).clamp(0.0, 1.0)
    } else {
        0.5
    };

    QuantizationErrorStats {
        rms_error,
        mean_error,
        high_freq_error_ratio,
        signal_error_correlation,
    }
}
