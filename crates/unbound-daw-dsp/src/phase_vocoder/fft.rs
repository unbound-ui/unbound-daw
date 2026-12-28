use std::f64::consts::TAU;

#[derive(Debug, Clone)]
pub(super) struct Radix2Fft {
    size: usize,
    bit_rev: Vec<usize>,
    twiddle_cos: Vec<f64>,
    twiddle_sin: Vec<f64>,
}

impl Radix2Fft {
    pub(super) fn new(size: usize) -> Self {
        debug_assert!(size.is_power_of_two() && size >= 2);
        let bits = size.trailing_zeros();
        let mut bit_rev = Vec::with_capacity(size);
        for i in 0..size {
            let mut rev = 0usize;
            let mut x = i;
            for _ in 0..bits {
                rev = (rev << 1) | (x & 1);
                x >>= 1;
            }
            bit_rev.push(rev);
        }

        let half = size / 2;
        let mut twiddle_cos = Vec::with_capacity(half);
        let mut twiddle_sin = Vec::with_capacity(half);
        let inv_n = TAU / (size as f64);
        for k in 0..half {
            let angle = inv_n * (k as f64);
            twiddle_cos.push(angle.cos());
            twiddle_sin.push(angle.sin());
        }

        Self {
            size,
            bit_rev,
            twiddle_cos,
            twiddle_sin,
        }
    }

    pub(super) fn forward(&self, re: &mut [f64], im: &mut [f64]) {
        self.transform(re, im, false);
    }

    pub(super) fn inverse(&self, re: &mut [f64], im: &mut [f64]) {
        self.transform(re, im, true);
        let scale = 1.0 / (self.size as f64);
        for k in 0..self.size {
            re[k] *= scale;
            im[k] *= scale;
        }
    }

    fn transform(&self, re: &mut [f64], im: &mut [f64], inverse: bool) {
        let n = self.size;
        for (i, &j) in self.bit_rev.iter().enumerate().take(n) {
            if i < j {
                re.swap(i, j);
                im.swap(i, j);
            }
        }

        let sign = if inverse { 1.0 } else { -1.0 };
        let mut len = 2usize;
        while len <= n {
            let half = len / 2;
            let step = n / len;
            let mut start = 0usize;
            while start < n {
                for j in 0..half {
                    let tw_idx = j * step;
                    let wr = self.twiddle_cos[tw_idx];
                    let wi = sign * self.twiddle_sin[tw_idx];
                    let a = start + j;
                    let b = a + half;
                    let ur = re[a];
                    let ui = im[a];
                    let vr = re[b];
                    let vi = im[b];
                    let tr = wr * vr - wi * vi;
                    let ti = wr * vi + wi * vr;
                    re[a] = ur + tr;
                    im[a] = ui + ti;
                    re[b] = ur - tr;
                    im[b] = ui - ti;
                }
                start += len;
            }
            len <<= 1;
        }
    }
}
