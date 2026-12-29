use std::f64::consts::TAU;

#[derive(Debug, Clone)]
pub(crate) struct Radix2Fft {
    size: usize,
    bit_rev: Vec<usize>,
    cos_tab: Vec<f64>,
    sin_tab: Vec<f64>,
}

impl Radix2Fft {
    pub(crate) fn new(size: usize) -> Self {
        let n = size.max(2).next_power_of_two();
        let bits = n.trailing_zeros();
        let mut bit_rev = vec![0usize; n];
        for (i, slot) in bit_rev.iter_mut().enumerate() {
            let mut x = i;
            let mut r = 0usize;
            for _ in 0..bits {
                r = (r << 1) | (x & 1);
                x >>= 1;
            }
            *slot = r;
        }
        let half = n / 2;
        let mut cos_tab = Vec::with_capacity(half);
        let mut sin_tab = Vec::with_capacity(half);
        let inv_n = TAU / (n as f64);
        for k in 0..half {
            let angle = inv_n * (k as f64);
            cos_tab.push(angle.cos());
            sin_tab.push(angle.sin());
        }
        Self {
            size: n,
            bit_rev,
            cos_tab,
            sin_tab,
        }
    }

    pub(crate) fn size(&self) -> usize {
        self.size
    }

    pub(crate) fn forward(&self, re: &mut [f64], im: &mut [f64]) {
        self.transform(re, im, false);
    }

    pub(crate) fn inverse(&self, re: &mut [f64], im: &mut [f64]) {
        self.transform(re, im, true);
        let n = self.size;
        if re.len() < n || im.len() < n {
            return;
        }
        let inv_n = 1.0 / (n as f64);
        for i in 0..n {
            re[i] *= inv_n;
            im[i] *= inv_n;
        }
    }

    fn transform(&self, re: &mut [f64], im: &mut [f64], inverse: bool) {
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
        let sign = if inverse { 1.0 } else { -1.0 };
        let mut len = 2usize;
        while len <= n {
            let half = len / 2;
            let step = n / len;
            let mut start = 0usize;
            while start < n {
                for j in 0..half {
                    let tw = j * step;
                    let wr = self.cos_tab[tw];
                    let wi = sign * self.sin_tab[tw];
                    let u = start + j;
                    let v = u + half;
                    let vr = re[v];
                    let vi = im[v];
                    let tr = vr * wr - vi * wi;
                    let ti = vr * wi + vi * wr;
                    let ur = re[u];
                    let ui = im[u];
                    re[u] = ur + tr;
                    im[u] = ui + ti;
                    re[v] = ur - tr;
                    im[v] = ui - ti;
                }
                start += len;
            }
            len <<= 1;
        }
    }
}
