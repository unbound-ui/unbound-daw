use std::f64::consts::PI;

pub const MATCH_FFT_SIZE: usize = 4096;
pub const MATCH_FFT_HOP: usize = 2048;

#[derive(Debug, Clone)]
pub struct MatchRadix2Fft {
    size: usize,
    bit_rev: Vec<usize>,
    hann: Vec<f64>,
}

impl MatchRadix2Fft {
    pub fn new(size: usize) -> Option<Self> {
        if size < 2 || !size.is_power_of_two() {
            return None;
        }
        let bits = size.trailing_zeros();
        let mut bit_rev = vec![0_usize; size];
        for (i, slot) in bit_rev.iter_mut().enumerate() {
            let mut x = i;
            let mut r = 0_usize;
            for _ in 0..bits {
                r = (r << 1) | (x & 1);
                x >>= 1;
            }
            *slot = r;
        }
        let mut hann = vec![0.0_f64; size];
        let inv_n = 1.0 / (size as f64);
        for (i, slot) in hann.iter_mut().enumerate() {
            *slot = 0.5 * (1.0 - (2.0 * PI * (i as f64) * inv_n).cos());
        }
        Some(Self {
            size,
            bit_rev,
            hann,
        })
    }

    pub const fn size(&self) -> usize {
        self.size
    }

    pub fn hann_window(&self) -> &[f64] {
        &self.hann
    }

    pub fn forward(&self, re: &mut [f64], im: &mut [f64]) {
        let n = self.size;
        if re.len() < n || im.len() < n {
            return;
        }
        for (i, &j) in self.bit_rev.iter().enumerate().take(n) {
            if i < j {
                re.swap(i, j);
                im.swap(i, j);
            }
        }
        let mut len = 2_usize;
        while len <= n {
            let half = len / 2;
            let angle_step = -2.0 * PI / (len as f64);
            let w_len_re = angle_step.cos();
            let w_len_im = angle_step.sin();
            let mut start = 0_usize;
            while start < n {
                let mut w_re = 1.0_f64;
                let mut w_im = 0.0_f64;
                for k in 0..half {
                    let i0 = start + k;
                    let i1 = i0 + half;
                    let u_re = re[i0];
                    let u_im = im[i0];
                    let v_re = re[i1] * w_re - im[i1] * w_im;
                    let v_im = re[i1] * w_im + im[i1] * w_re;
                    re[i0] = u_re + v_re;
                    im[i0] = u_im + v_im;
                    re[i1] = u_re - v_re;
                    im[i1] = u_im - v_im;
                    let next_w_re = w_re * w_len_re - w_im * w_len_im;
                    let next_w_im = w_re * w_len_im + w_im * w_len_re;
                    w_re = next_w_re;
                    w_im = next_w_im;
                }
                start += len;
            }
            len <<= 1;
        }
    }
}
