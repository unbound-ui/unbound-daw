use std::f64::consts::PI;

use crate::smoother::flush_denormal;

use super::params::{
    ResonanceCharacterMode, SPECDYN_FFT_SIZE, SPECDYN_HOP_SIZE, SPECDYN_TELEMETRY_BINS,
    SpectralResonanceParams,
};
use super::telemetry::{LogBinMapper, TELEMETRY_FLOOR_DB};

const HALF_BINS: usize = SPECDYN_FFT_SIZE / 2 + 1;
const MAX_ATTEN_DB: f64 = 24.0;

#[derive(Debug, Clone)]
struct Radix2Fft2048 {
    bit_rev: Box<[usize; SPECDYN_FFT_SIZE]>,
    twiddle_cos: Box<[f64; SPECDYN_FFT_SIZE / 2]>,
    twiddle_sin: Box<[f64; SPECDYN_FFT_SIZE / 2]>,
}

impl Radix2Fft2048 {
    fn new() -> Self {
        let mut bit_rev = Box::new([0_usize; SPECDYN_FFT_SIZE]);
        let bits = SPECDYN_FFT_SIZE.trailing_zeros();
        for (i, slot) in bit_rev.iter_mut().enumerate() {
            *slot = i.reverse_bits() >> (usize::BITS - bits);
        }

        let mut twiddle_cos = Box::new([0.0_f64; SPECDYN_FFT_SIZE / 2]);
        let mut twiddle_sin = Box::new([0.0_f64; SPECDYN_FFT_SIZE / 2]);
        for k in 0..(SPECDYN_FFT_SIZE / 2) {
            let angle = -2.0 * PI * (k as f64) / (SPECDYN_FFT_SIZE as f64);
            twiddle_cos[k] = angle.cos();
            twiddle_sin[k] = angle.sin();
        }

        Self {
            bit_rev,
            twiddle_cos,
            twiddle_sin,
        }
    }

    fn transform(
        &self,
        re: &mut [f64; SPECDYN_FFT_SIZE],
        im: &mut [f64; SPECDYN_FFT_SIZE],
        inverse: bool,
    ) {
        for i in 0..SPECDYN_FFT_SIZE {
            let j = self.bit_rev[i];
            if i < j {
                re.swap(i, j);
                im.swap(i, j);
            }
        }

        let mut len = 2_usize;
        while len <= SPECDYN_FFT_SIZE {
            let half = len / 2;
            let step = SPECDYN_FFT_SIZE / len;
            let mut start = 0_usize;
            while start < SPECDYN_FFT_SIZE {
                for j in 0..half {
                    let tw_idx = j * step;
                    let wr = self.twiddle_cos[tw_idx];
                    let wi = if inverse {
                        -self.twiddle_sin[tw_idx]
                    } else {
                        self.twiddle_sin[tw_idx]
                    };
                    let u_idx = start + j;
                    let v_idx = u_idx + half;
                    let vr = re[v_idx];
                    let vi = im[v_idx];
                    let tr = wr * vr - wi * vi;
                    let ti = wr * vi + wi * vr;
                    let ur = re[u_idx];
                    let ui = im[u_idx];
                    re[u_idx] = ur + tr;
                    im[u_idx] = ui + ti;
                    re[v_idx] = ur - tr;
                    im[v_idx] = ui - ti;
                }
                start += len;
            }
            len <<= 1;
        }

        if inverse {
            let inv_n = 1.0 / (SPECDYN_FFT_SIZE as f64);
            for i in 0..SPECDYN_FFT_SIZE {
                re[i] *= inv_n;
                im[i] *= inv_n;
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct SpectralResonanceOlaDsp {
    sample_rate_hz: f64,
    fft: Radix2Fft2048,
    window: Box<[f64; SPECDYN_FFT_SIZE]>,
    in_ring_l: Box<[f64; SPECDYN_FFT_SIZE]>,
    in_ring_r: Box<[f64; SPECDYN_FFT_SIZE]>,
    sc_ring_l: Box<[f64; SPECDYN_FFT_SIZE]>,
    sc_ring_r: Box<[f64; SPECDYN_FFT_SIZE]>,
    out_ring_l: Box<[f64; SPECDYN_FFT_SIZE]>,
    out_ring_r: Box<[f64; SPECDYN_FFT_SIZE]>,
    write_pos: usize,
    read_pos: usize,
    hop_count: usize,
    re_l: Box<[f64; SPECDYN_FFT_SIZE]>,
    im_l: Box<[f64; SPECDYN_FFT_SIZE]>,
    re_r: Box<[f64; SPECDYN_FFT_SIZE]>,
    im_r: Box<[f64; SPECDYN_FFT_SIZE]>,
    sc_re: Box<[f64; SPECDYN_FFT_SIZE]>,
    sc_im: Box<[f64; SPECDYN_FFT_SIZE]>,
    power_l: Box<[f64; HALF_BINS]>,
    power_r: Box<[f64; HALF_BINS]>,
    power_sc: Box<[f64; HALF_BINS]>,
    smooth_power_l: Box<[f64; HALF_BINS]>,
    smooth_power_r: Box<[f64; HALF_BINS]>,
    log_p_l: Box<[f64; HALF_BINS]>,
    log_p_r: Box<[f64; HALF_BINS]>,
    prefix_l: Box<[f64; HALF_BINS + 1]>,
    prefix_r: Box<[f64; HALF_BINS + 1]>,
    atten_time_l: Box<[f64; HALF_BINS]>,
    atten_time_r: Box<[f64; HALF_BINS]>,
    atten_smooth_l: Box<[f64; HALF_BINS]>,
    atten_smooth_r: Box<[f64; HALF_BINS]>,
    atten_telemetry: Box<[f64; HALF_BINS]>,
    bin_mapper: LogBinMapper,
    main_spectrum_db: [f32; SPECDYN_TELEMETRY_BINS],
    sidechain_spectrum_db: [f32; SPECDYN_TELEMETRY_BINS],
    resonance_reduction_db: [f32; SPECDYN_TELEMETRY_BINS],
}

impl SpectralResonanceOlaDsp {
    pub fn new(sample_rate_hz: f64) -> Self {
        let mut window = Box::new([0.0_f64; SPECDYN_FFT_SIZE]);
        for (n, slot) in window.iter_mut().enumerate() {
            let hann = 0.5 * (1.0 - (2.0 * PI * (n as f64) / (SPECDYN_FFT_SIZE as f64)).cos());
            *slot = hann.max(0.0).sqrt();
        }

        Self {
            sample_rate_hz,
            fft: Radix2Fft2048::new(),
            window,
            in_ring_l: Box::new([0.0; SPECDYN_FFT_SIZE]),
            in_ring_r: Box::new([0.0; SPECDYN_FFT_SIZE]),
            sc_ring_l: Box::new([0.0; SPECDYN_FFT_SIZE]),
            sc_ring_r: Box::new([0.0; SPECDYN_FFT_SIZE]),
            out_ring_l: Box::new([0.0; SPECDYN_FFT_SIZE]),
            out_ring_r: Box::new([0.0; SPECDYN_FFT_SIZE]),
            write_pos: 0,
            read_pos: 0,
            hop_count: 0,
            re_l: Box::new([0.0; SPECDYN_FFT_SIZE]),
            im_l: Box::new([0.0; SPECDYN_FFT_SIZE]),
            re_r: Box::new([0.0; SPECDYN_FFT_SIZE]),
            im_r: Box::new([0.0; SPECDYN_FFT_SIZE]),
            sc_re: Box::new([0.0; SPECDYN_FFT_SIZE]),
            sc_im: Box::new([0.0; SPECDYN_FFT_SIZE]),
            power_l: Box::new([0.0; HALF_BINS]),
            power_r: Box::new([0.0; HALF_BINS]),
            power_sc: Box::new([0.0; HALF_BINS]),
            smooth_power_l: Box::new([0.0; HALF_BINS]),
            smooth_power_r: Box::new([0.0; HALF_BINS]),
            log_p_l: Box::new([0.0; HALF_BINS]),
            log_p_r: Box::new([0.0; HALF_BINS]),
            prefix_l: Box::new([0.0; HALF_BINS + 1]),
            prefix_r: Box::new([0.0; HALF_BINS + 1]),
            atten_time_l: Box::new([0.0; HALF_BINS]),
            atten_time_r: Box::new([0.0; HALF_BINS]),
            atten_smooth_l: Box::new([0.0; HALF_BINS]),
            atten_smooth_r: Box::new([0.0; HALF_BINS]),
            atten_telemetry: Box::new([0.0; HALF_BINS]),
            bin_mapper: LogBinMapper::new(sample_rate_hz),
            main_spectrum_db: [TELEMETRY_FLOOR_DB; SPECDYN_TELEMETRY_BINS],
            sidechain_spectrum_db: [TELEMETRY_FLOOR_DB; SPECDYN_TELEMETRY_BINS],
            resonance_reduction_db: [0.0; SPECDYN_TELEMETRY_BINS],
        }
    }

    pub fn reset(&mut self) {
        self.in_ring_l.fill(0.0);
        self.in_ring_r.fill(0.0);
        self.sc_ring_l.fill(0.0);
        self.sc_ring_r.fill(0.0);
        self.out_ring_l.fill(0.0);
        self.out_ring_r.fill(0.0);
        self.write_pos = 0;
        self.read_pos = 0;
        self.hop_count = 0;
        self.atten_time_l.fill(0.0);
        self.atten_time_r.fill(0.0);
        self.atten_smooth_l.fill(0.0);
        self.atten_smooth_r.fill(0.0);
        self.atten_telemetry.fill(0.0);
        self.smooth_power_l.fill(0.0);
        self.smooth_power_r.fill(0.0);
        self.main_spectrum_db = [TELEMETRY_FLOOR_DB; SPECDYN_TELEMETRY_BINS];
        self.sidechain_spectrum_db = [TELEMETRY_FLOOR_DB; SPECDYN_TELEMETRY_BINS];
        self.resonance_reduction_db = [0.0; SPECDYN_TELEMETRY_BINS];
    }

    pub fn main_spectrum_db(&self) -> [f32; SPECDYN_TELEMETRY_BINS] {
        self.main_spectrum_db
    }

    pub fn sidechain_spectrum_db(&self) -> [f32; SPECDYN_TELEMETRY_BINS] {
        self.sidechain_spectrum_db
    }

    pub fn resonance_reduction_db(&self) -> [f32; SPECDYN_TELEMETRY_BINS] {
        self.resonance_reduction_db
    }

    fn compute_weight(&self, freq_hz: f64, params: &SpectralResonanceParams) -> f64 {
        let mut w = 1.0_f64;
        if freq_hz < params.low_cut_hz {
            let r = (freq_hz / params.low_cut_hz.max(20.0)).clamp(0.0, 1.0);
            w *= r * r;
        }
        if freq_hz > params.high_cut_hz {
            let r = (params.high_cut_hz / freq_hz.max(20.0)).clamp(0.0, 1.0);
            w *= r * r;
        }
        let log_f = freq_hz.max(20.0).log2();
        for node in &params.weight_nodes {
            if !node.enabled || node.weight_gain_db.abs() < 1e-6 {
                continue;
            }
            let log_c = node.freq_hz.max(20.0).log2();
            let bw = (1.0 / node.q.clamp(0.2, 12.0)).max(0.08);
            let dist = (log_f - log_c) / bw;
            let bell_db = node.weight_gain_db * (-0.5 * dist * dist).exp();
            w *= 10.0_f64.powf(bell_db / 20.0);
        }
        w.clamp(0.0, 2.0)
    }

    fn process_hop(
        &mut self,
        params: &SpectralResonanceParams,
        has_external_sc: bool,
        delta_listen: bool,
    ) {
        let start = self.write_pos;
        for i in 0..SPECDYN_FFT_SIZE {
            let idx = (start + i) & (SPECDYN_FFT_SIZE - 1);
            let win = self.window[i];
            self.re_l[i] = self.in_ring_l[idx] * win;
            self.im_l[i] = 0.0;
            self.re_r[i] = self.in_ring_r[idx] * win;
            self.im_r[i] = 0.0;
        }

        self.fft.transform(&mut self.re_l, &mut self.im_l, false);
        self.fft.transform(&mut self.re_r, &mut self.im_r, false);

        let inv_scale = 1.0 / ((SPECDYN_FFT_SIZE as f64) * (SPECDYN_FFT_SIZE as f64) * 0.25);
        for k in 0..HALF_BINS {
            let pl = (self.re_l[k] * self.re_l[k] + self.im_l[k] * self.im_l[k]) * inv_scale;
            let pr = (self.re_r[k] * self.re_r[k] + self.im_r[k] * self.im_r[k]) * inv_scale;
            self.power_l[k] = pl;
            self.power_r[k] = pr;
        }

        let mut main_avg_power = [0.0_f64; HALF_BINS];
        for k in 0..HALF_BINS {
            main_avg_power[k] = 0.5 * (self.power_l[k] + self.power_r[k]);
        }
        self.bin_mapper
            .project_power_to_db(&main_avg_power, &mut self.main_spectrum_db);

        if has_external_sc {
            for i in 0..SPECDYN_FFT_SIZE {
                let idx = (start + i) & (SPECDYN_FFT_SIZE - 1);
                let win = self.window[i];
                self.sc_re[i] = 0.5 * (self.sc_ring_l[idx] + self.sc_ring_r[idx]) * win;
                self.sc_im[i] = 0.0;
            }
            self.fft.transform(&mut self.sc_re, &mut self.sc_im, false);
            for k in 0..HALF_BINS {
                let ps =
                    (self.sc_re[k] * self.sc_re[k] + self.sc_im[k] * self.sc_im[k]) * inv_scale;
                self.power_sc[k] = ps;
            }
            self.bin_mapper
                .project_power_to_db(&self.power_sc, &mut self.sidechain_spectrum_db);
        } else {
            self.sidechain_spectrum_db = [TELEMETRY_FLOOR_DB; SPECDYN_TELEMETRY_BINS];
        }

        let active =
            params.enabled && params.depth > 1e-6 && (params.wet_mix > 1e-6 || delta_listen);
        if active {
            let use_sc = params.use_external_sidechain && has_external_sc;
            let spec_alpha = 0.20_f64;
            for k in 0..HALF_BINS {
                let pl = if use_sc {
                    self.power_sc[k]
                } else {
                    self.power_l[k]
                };
                let pr = if use_sc {
                    self.power_sc[k]
                } else {
                    self.power_r[k]
                };
                self.smooth_power_l[k] = flush_denormal(
                    self.smooth_power_l[k] + spec_alpha * (pl - self.smooth_power_l[k]),
                );
                self.smooth_power_r[k] = flush_denormal(
                    self.smooth_power_r[k] + spec_alpha * (pr - self.smooth_power_r[k]),
                );
                self.log_p_l[k] = 10.0 * (self.smooth_power_l[k] + 1e-16).log10();
                self.log_p_r[k] = 10.0 * (self.smooth_power_r[k] + 1e-16).log10();
            }

            self.prefix_l[0] = 0.0;
            self.prefix_r[0] = 0.0;
            for k in 0..HALF_BINS {
                self.prefix_l[k + 1] = self.prefix_l[k] + self.log_p_l[k];
                self.prefix_r[k + 1] = self.prefix_r[k] + self.log_p_r[k];
            }

            let bin_hz = self.sample_rate_hz / (SPECDYN_FFT_SIZE as f64);
            let hop_dt_ms = (SPECDYN_HOP_SIZE as f64) / self.sample_rate_hz * 1000.0;
            let alpha_att = (1.0 - (-hop_dt_ms / params.attack_ms.max(0.5)).exp()).clamp(0.01, 1.0);
            let alpha_rel =
                (1.0 - (-hop_dt_ms / params.release_ms.max(5.0)).exp()).clamp(0.005, 1.0);
            let t_sel = 2.5 + params.selectivity * 1.2;

            for k in 0..HALF_BINS {
                if k == 0 || k == HALF_BINS - 1 {
                    self.atten_time_l[k] = 0.0;
                    self.atten_time_r[k] = 0.0;
                    continue;
                }
                let freq_hz = (k as f64) * bin_hz;
                let erb_hz = 24.7 * (4.37 * freq_hz / 1000.0 + 1.0);
                let sharp_scale = (2.2 - 0.14 * params.sharpness).clamp(0.7, 2.2);
                let half_w = ((erb_hz / bin_hz) * sharp_scale).round().clamp(5.0, 48.0) as usize;
                let lo = k.saturating_sub(half_w).max(1);
                let hi = (k + half_w).min(HALF_BINS - 2);
                let ex_lo = k.saturating_sub(1).max(lo);
                let ex_hi = (k + 1).min(hi);

                let total_cnt = hi - lo + 1;
                let ex_cnt = ex_hi - ex_lo + 1;
                let base_cnt = total_cnt.saturating_sub(ex_cnt);

                let (base_l, base_r) = if base_cnt > 0 {
                    let sum_l = (self.prefix_l[hi + 1] - self.prefix_l[lo])
                        - (self.prefix_l[ex_hi + 1] - self.prefix_l[ex_lo]);
                    let sum_r = (self.prefix_r[hi + 1] - self.prefix_r[lo])
                        - (self.prefix_r[ex_hi + 1] - self.prefix_r[ex_lo]);
                    (sum_l / (base_cnt as f64), sum_r / (base_cnt as f64))
                } else {
                    (self.log_p_l[k], self.log_p_r[k])
                };

                let w_eq = self.compute_weight(freq_hz, params);

                let target_l = if self.log_p_l[k] > -90.0 {
                    let prom = (w_eq * (self.log_p_l[k] - base_l) - t_sel).max(0.0);
                    match params.character {
                        ResonanceCharacterMode::Soft => {
                            -(params.depth * 1.8 * (1.0 + prom).ln()).min(MAX_ATTEN_DB)
                        }
                        ResonanceCharacterMode::Hard => {
                            -(params.depth * 0.55 * prom).min(MAX_ATTEN_DB)
                        }
                    }
                } else {
                    0.0
                };

                let target_r = if self.log_p_r[k] > -90.0 {
                    let prom = (w_eq * (self.log_p_r[k] - base_r) - t_sel).max(0.0);
                    match params.character {
                        ResonanceCharacterMode::Soft => {
                            -(params.depth * 1.8 * (1.0 + prom).ln()).min(MAX_ATTEN_DB)
                        }
                        ResonanceCharacterMode::Hard => {
                            -(params.depth * 0.55 * prom).min(MAX_ATTEN_DB)
                        }
                    }
                } else {
                    0.0
                };

                let coeff_l = if target_l < self.atten_time_l[k] {
                    alpha_att
                } else {
                    alpha_rel
                };
                let coeff_r = if target_r < self.atten_time_r[k] {
                    alpha_att
                } else {
                    alpha_rel
                };
                self.atten_time_l[k] = flush_denormal(
                    self.atten_time_l[k] + coeff_l * (target_l - self.atten_time_l[k]),
                );
                self.atten_time_r[k] = flush_denormal(
                    self.atten_time_r[k] + coeff_r * (target_r - self.atten_time_r[k]),
                );
            }

            for k in 0..HALF_BINS {
                let prev = k.saturating_sub(1);
                let next = (k + 1).min(HALF_BINS - 1);
                self.atten_smooth_l[k] = 0.12 * self.atten_time_l[prev]
                    + 0.76 * self.atten_time_l[k]
                    + 0.12 * self.atten_time_l[next];
                self.atten_smooth_r[k] = 0.12 * self.atten_time_r[prev]
                    + 0.76 * self.atten_time_r[k]
                    + 0.12 * self.atten_time_r[next];
            }

            let link = params.stereo_link.clamp(0.0, 1.0);
            let wet = params.wet_mix.clamp(0.0, 1.0);

            for k in 0..HALF_BINS {
                let common = 0.5 * (self.atten_smooth_l[k] + self.atten_smooth_r[k]);
                let al = self.atten_smooth_l[k] * (1.0 - link) + common * link;
                let ar = self.atten_smooth_r[k] * (1.0 - link) + common * link;
                self.atten_telemetry[k] = 0.5 * (al + ar);

                let gl_raw = 10.0_f64.powf(al / 20.0);
                let gr_raw = 10.0_f64.powf(ar / 20.0);

                let (gl, gr) = if delta_listen {
                    ((1.0 - gl_raw) * wet, (1.0 - gr_raw) * wet)
                } else {
                    ((1.0 - wet) + wet * gl_raw, (1.0 - wet) + wet * gr_raw)
                };

                self.re_l[k] *= gl;
                self.im_l[k] *= gl;
                self.re_r[k] *= gr;
                self.im_r[k] *= gr;

                if k > 0 && k < HALF_BINS - 1 {
                    let mirror = SPECDYN_FFT_SIZE - k;
                    self.re_l[mirror] *= gl;
                    self.im_l[mirror] *= gl;
                    self.re_r[mirror] *= gr;
                    self.im_r[mirror] *= gr;
                }
            }

            self.bin_mapper
                .project_min_db(&self.atten_telemetry, &mut self.resonance_reduction_db);
        } else {
            self.atten_time_l.fill(0.0);
            self.atten_time_r.fill(0.0);
            self.atten_telemetry.fill(0.0);
            self.resonance_reduction_db = [0.0; SPECDYN_TELEMETRY_BINS];
            if delta_listen {
                self.re_l.fill(0.0);
                self.im_l.fill(0.0);
                self.re_r.fill(0.0);
                self.im_r.fill(0.0);
            }
        }

        self.fft.transform(&mut self.re_l, &mut self.im_l, true);
        self.fft.transform(&mut self.re_r, &mut self.im_r, true);

        let out_start = self.read_pos;
        for i in 0..SPECDYN_FFT_SIZE {
            let idx = (out_start + i) & (SPECDYN_FFT_SIZE - 1);
            let synth_w = self.window[i] * 0.5;
            self.out_ring_l[idx] = flush_denormal(self.out_ring_l[idx] + self.re_l[i] * synth_w);
            self.out_ring_r[idx] = flush_denormal(self.out_ring_r[idx] + self.re_r[i] * synth_w);
        }
    }

    pub fn process_sample(
        &mut self,
        input: (f64, f64),
        sidechain: (f64, f64),
        has_external_sc: bool,
        params: &SpectralResonanceParams,
        delta_listen: bool,
    ) -> (f64, f64) {
        self.in_ring_l[self.write_pos] = input.0;
        self.in_ring_r[self.write_pos] = input.1;
        self.sc_ring_l[self.write_pos] = sidechain.0;
        self.sc_ring_r[self.write_pos] = sidechain.1;
        self.write_pos = (self.write_pos + 1) & (SPECDYN_FFT_SIZE - 1);

        let out_l = self.out_ring_l[self.read_pos];
        let out_r = self.out_ring_r[self.read_pos];
        self.out_ring_l[self.read_pos] = 0.0;
        self.out_ring_r[self.read_pos] = 0.0;
        self.read_pos = (self.read_pos + 1) & (SPECDYN_FFT_SIZE - 1);

        self.hop_count += 1;
        if self.hop_count >= SPECDYN_HOP_SIZE {
            self.hop_count = 0;
            self.process_hop(params, has_external_sc, delta_listen);
        }

        (out_l, out_r)
    }
}
