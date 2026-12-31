use core::f32::consts::TAU;

use crate::pipe_gcc_phat_leak_rt_dsp::config::{
    GCC_PHAT_CURVE_BINS, GCC_PHAT_FFT_SIZE, PipeGccPhatDspConfig,
};

pub fn fft_radix2_in_place(
    re: &mut [f32; GCC_PHAT_FFT_SIZE],
    im: &mut [f32; GCC_PHAT_FFT_SIZE],
    inverse: bool,
) {
    let mut j = 0_usize;
    for i in 1..GCC_PHAT_FFT_SIZE {
        let mut bit = GCC_PHAT_FFT_SIZE >> 1;
        while (j & bit) != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }

    let sign = if inverse { 1.0_f32 } else { -1.0_f32 };
    let mut len = 2_usize;
    while len <= GCC_PHAT_FFT_SIZE {
        let half = len >> 1;
        let angle_step = sign * TAU / (len as f32);
        let mut start = 0_usize;
        while start < GCC_PHAT_FFT_SIZE {
            for k in 0..half {
                let angle = angle_step * (k as f32);
                let wr = angle.cos();
                let wi = angle.sin();
                let idx0 = start + k;
                let idx1 = idx0 + half;
                let tr = re[idx1] * wr - im[idx1] * wi;
                let ti = re[idx1] * wi + im[idx1] * wr;
                re[idx1] = re[idx0] - tr;
                im[idx1] = im[idx0] - ti;
                re[idx0] += tr;
                im[idx0] += ti;
            }
            start += len;
        }
        len <<= 1;
    }

    if inverse {
        let inv_n = 1.0_f32 / (GCC_PHAT_FFT_SIZE as f32);
        for i in 0..GCC_PHAT_FFT_SIZE {
            re[i] *= inv_n;
            im[i] *= inv_n;
        }
    }
}

pub fn load_windowed_ring(
    ring: &[f32; GCC_PHAT_FFT_SIZE],
    write_pos: usize,
    out_re: &mut [f32; GCC_PHAT_FFT_SIZE],
    out_im: &mut [f32; GCC_PHAT_FFT_SIZE],
) {
    let denom = (GCC_PHAT_FFT_SIZE - 1) as f32;
    for i in 0..GCC_PHAT_FFT_SIZE {
        let idx = (write_pos + i) & (GCC_PHAT_FFT_SIZE - 1);
        let w = 0.5_f32 * (1.0_f32 - (TAU * (i as f32) / denom).cos());
        out_re[i] = ring[idx] * w;
        out_im[i] = 0.0;
    }
}

pub fn lag_to_fft_index(lag: isize) -> usize {
    if lag >= 0 {
        lag as usize
    } else {
        GCC_PHAT_FFT_SIZE - ((-lag) as usize)
    }
}

pub struct GccPhatFrameEstimate {
    pub estimated_lag_samples: f32,
    pub peak_correlation_norm: f32,
    pub peak_to_sidelobe_db: f32,
    pub mean_band_coherence: f32,
    pub correlation_curve_norm: [f32; GCC_PHAT_CURVE_BINS],
}

pub struct GccPhatBuffers<'a> {
    pub fft_re_a: &'a mut [f32; GCC_PHAT_FFT_SIZE],
    pub fft_im_a: &'a mut [f32; GCC_PHAT_FFT_SIZE],
    pub fft_re_b: &'a mut [f32; GCC_PHAT_FFT_SIZE],
    pub fft_im_b: &'a mut [f32; GCC_PHAT_FFT_SIZE],
    pub cross_re_ema: &'a mut [f32; GCC_PHAT_FFT_SIZE],
    pub cross_im_ema: &'a mut [f32; GCC_PHAT_FFT_SIZE],
    pub psd_a_ema: &'a mut [f32; GCC_PHAT_FFT_SIZE],
    pub psd_b_ema: &'a mut [f32; GCC_PHAT_FFT_SIZE],
}

pub fn compute_gcc_phat_estimate(
    config: &PipeGccPhatDspConfig,
    ring_upstream: &[f32; GCC_PHAT_FFT_SIZE],
    ring_downstream: &[f32; GCC_PHAT_FFT_SIZE],
    ring_write_pos: usize,
    bufs: GccPhatBuffers<'_>,
) -> GccPhatFrameEstimate {
    load_windowed_ring(ring_upstream, ring_write_pos, bufs.fft_re_a, bufs.fft_im_a);
    load_windowed_ring(
        ring_downstream,
        ring_write_pos,
        bufs.fft_re_b,
        bufs.fft_im_b,
    );

    fft_radix2_in_place(bufs.fft_re_a, bufs.fft_im_a, false);
    fft_radix2_in_place(bufs.fft_re_b, bufs.fft_im_b, false);

    let alpha = config.cross_spec_smoothing_alpha;
    let one_minus_alpha = 1.0_f32 - alpha;
    let eps = config.phat_whitening_epsilon;

    let half_n = GCC_PHAT_FFT_SIZE >> 1;
    let bin_hz = config.sample_rate_hz / (GCC_PHAT_FFT_SIZE as f32);
    let k_low = ((config.bandpass_low_hz / bin_hz).floor() as usize).clamp(1, half_n - 1);
    let k_high = ((config.bandpass_high_hz / bin_hz).ceil() as usize).clamp(k_low, half_n - 1);

    let mut coh_sum = 0.0_f32;
    let mut coh_count = 0_usize;
    let mut active_bins = 0_usize;

    for k in 0..GCC_PHAT_FFT_SIZE {
        let ar = bufs.fft_re_a[k];
        let ai = bufs.fft_im_a[k];
        let br = bufs.fft_re_b[k];
        let bi = bufs.fft_im_b[k];

        let g_re = br * ar + bi * ai;
        let g_im = bi * ar - br * ai;
        let pa = ar * ar + ai * ai;
        let pb = br * br + bi * bi;

        bufs.cross_re_ema[k] = one_minus_alpha * bufs.cross_re_ema[k] + alpha * g_re;
        bufs.cross_im_ema[k] = one_minus_alpha * bufs.cross_im_ema[k] + alpha * g_im;
        bufs.psd_a_ema[k] = one_minus_alpha * bufs.psd_a_ema[k] + alpha * pa;
        bufs.psd_b_ema[k] = one_minus_alpha * bufs.psd_b_ema[k] + alpha * pb;

        let in_pos_band = k >= k_low && k <= k_high;
        let in_neg_band = k >= GCC_PHAT_FFT_SIZE - k_high && k <= GCC_PHAT_FFT_SIZE - k_low;
        if in_pos_band || in_neg_band {
            let cre = bufs.cross_re_ema[k];
            let cim = bufs.cross_im_ema[k];
            let mag = (cre * cre + cim * cim).sqrt();
            let denom = mag + eps;
            bufs.fft_re_a[k] = cre / denom;
            bufs.fft_im_a[k] = cim / denom;
            active_bins += 1;

            if in_pos_band {
                let psd_prod = bufs.psd_a_ema[k] * bufs.psd_b_ema[k];
                if psd_prod > eps * eps {
                    let coh = ((cre * cre + cim * cim) / psd_prod).clamp(0.0, 1.0);
                    coh_sum += coh;
                    coh_count += 1;
                }
            }
        } else {
            bufs.fft_re_a[k] = 0.0;
            bufs.fft_im_a[k] = 0.0;
        }
    }

    fft_radix2_in_place(bufs.fft_re_a, bufs.fft_im_a, true);

    let max_lag = config.max_search_lag_samples as isize;
    let mut best_lag = 0_isize;
    let mut best_val = f32::NEG_INFINITY;
    for lag in -max_lag..=max_lag {
        let val = bufs.fft_re_a[lag_to_fft_index(lag)];
        if val > best_val {
            best_val = val;
            best_lag = lag;
        }
    }

    let mut estimated_lag = best_lag as f32;
    if best_lag > -max_lag && best_lag < max_lag {
        let ym = bufs.fft_re_a[lag_to_fft_index(best_lag - 1)];
        let y0 = best_val;
        let yp = bufs.fft_re_a[lag_to_fft_index(best_lag + 1)];
        let denom = ym - 2.0_f32 * y0 + yp;
        if denom.abs() > 1.0e-12 {
            let delta = (0.5_f32 * (ym - yp) / denom).clamp(-0.5, 0.5);
            estimated_lag += delta;
        }
    }

    let mut side_sq_sum = 0.0_f32;
    let mut side_count = 0_usize;
    for lag in -max_lag..=max_lag {
        if (lag - best_lag).abs() > 3 {
            let v = bufs.fft_re_a[lag_to_fft_index(lag)];
            side_sq_sum += v * v;
            side_count += 1;
        }
    }
    let side_rms = if side_count > 0 {
        (side_sq_sum / (side_count as f32)).sqrt()
    } else {
        1.0e-12
    };
    let psr_db = 20.0_f32 * (best_val.max(1.0e-12) / side_rms.max(1.0e-12)).log10();

    let norm_scale = if active_bins > 0 {
        (active_bins as f32) / (GCC_PHAT_FFT_SIZE as f32)
    } else {
        1.0
    };
    let peak_correlation_norm = (best_val.max(0.0) / norm_scale.max(1.0e-6)).clamp(0.0, 1.0);
    let mean_band_coherence = if coh_count > 0 {
        (coh_sum / (coh_count as f32)).clamp(0.0, 1.0)
    } else {
        0.0
    };

    let mut curve = [0.0_f32; GCC_PHAT_CURVE_BINS];
    let curve_denom = (GCC_PHAT_CURVE_BINS - 1) as f32;
    let max_lag_f = config.max_search_lag_samples as f32;
    let scale_inv = 1.0_f32 / norm_scale.max(1.0e-6);
    for (i, slot) in curve.iter_mut().enumerate() {
        let frac = (i as f32) / curve_denom;
        let lag_f = (2.0_f32 * frac - 1.0_f32) * max_lag_f;
        let l0 = lag_f.floor() as isize;
        let l1 = (l0 + 1).min(max_lag);
        let t = lag_f - (l0 as f32);
        let v0 = bufs.fft_re_a[lag_to_fft_index(l0.max(-max_lag))];
        let v1 = bufs.fft_re_a[lag_to_fft_index(l1)];
        let interp = v0 + (v1 - v0) * t;
        *slot = (interp * scale_inv).clamp(-1.0, 1.0);
    }

    GccPhatFrameEstimate {
        estimated_lag_samples: estimated_lag,
        peak_correlation_norm,
        peak_to_sidelobe_db: psr_db.max(0.0),
        mean_band_coherence,
        correlation_curve_norm: curve,
    }
}
