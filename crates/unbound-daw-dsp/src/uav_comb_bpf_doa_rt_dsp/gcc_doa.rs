use core::f32::consts::PI;

use super::config::{
    UAV_RT_DENORMAL_FLOOR, UAV_RT_FFT_SIZE, UAV_RT_MAX_LAG_SAMPLES, UavCombDoaDspConfig,
};

pub(crate) fn fft_radix2(
    re: &mut [f32; UAV_RT_FFT_SIZE],
    im: &mut [f32; UAV_RT_FFT_SIZE],
    inverse: bool,
) {
    let n = UAV_RT_FFT_SIZE;
    let mut j = 0_usize;
    let mut i = 1_usize;
    while i < n {
        let mut bit = n >> 1;
        while (j & bit) != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
        i += 1;
    }

    let sign = if inverse { 1.0_f32 } else { -1.0_f32 };
    let mut len = 2_usize;
    while len <= n {
        let half = len >> 1;
        let angle_step = sign * 2.0 * PI / (len as f32);
        let wlen_re = angle_step.cos();
        let wlen_im = angle_step.sin();
        let mut start = 0_usize;
        while start < n {
            let mut w_re = 1.0_f32;
            let mut w_im = 0.0_f32;
            let mut k = 0_usize;
            while k < half {
                let u_idx = start + k;
                let v_idx = u_idx + half;
                let t_re = w_re * re[v_idx] - w_im * im[v_idx];
                let t_im = w_re * im[v_idx] + w_im * re[v_idx];
                let u_re = re[u_idx];
                let u_im = im[u_idx];
                re[u_idx] = u_re + t_re;
                im[u_idx] = u_im + t_im;
                re[v_idx] = u_re - t_re;
                im[v_idx] = u_im - t_im;
                let next_w_re = w_re * wlen_re - w_im * wlen_im;
                let next_w_im = w_re * wlen_im + w_im * wlen_re;
                w_re = next_w_re;
                w_im = next_w_im;
                k += 1;
            }
            start += len;
        }
        len <<= 1;
    }

    if inverse {
        let inv_n = 1.0_f32 / (n as f32);
        let mut idx = 0_usize;
        while idx < n {
            re[idx] *= inv_n;
            im[idx] *= inv_n;
            idx += 1;
        }
    }
}

pub(crate) fn estimate_gcc_phat_tdoa_doa(
    fft_re_0: &[f32; UAV_RT_FFT_SIZE],
    fft_im_0: &[f32; UAV_RT_FFT_SIZE],
    fft_re_1: &[f32; UAV_RT_FFT_SIZE],
    fft_im_1: &[f32; UAV_RT_FFT_SIZE],
    cross_re: &mut [f32; UAV_RT_FFT_SIZE],
    cross_im: &mut [f32; UAV_RT_FFT_SIZE],
    config: &UavCombDoaDspConfig,
) -> (f32, f32) {
    let mut max_mag = 0.0_f32;
    let mut k = 0_usize;
    while k < UAV_RT_FFT_SIZE {
        let g_re = fft_re_0[k] * fft_re_1[k] + fft_im_0[k] * fft_im_1[k];
        let g_im = fft_re_0[k] * fft_im_1[k] - fft_im_0[k] * fft_re_1[k];
        cross_re[k] = g_re;
        cross_im[k] = g_im;
        let mag = (g_re * g_re + g_im * g_im).sqrt();
        if mag > max_mag {
            max_mag = mag;
        }
        k += 1;
    }

    if max_mag <= UAV_RT_DENORMAL_FLOOR {
        return (0.0, 0.0);
    }

    let phat_floor = max_mag * 1.0e-3 + UAV_RT_DENORMAL_FLOOR;
    let mut idx = 0_usize;
    while idx < UAV_RT_FFT_SIZE {
        let mag = (cross_re[idx] * cross_re[idx] + cross_im[idx] * cross_im[idx]).sqrt();
        let denom = mag.max(phat_floor);
        cross_re[idx] /= denom;
        cross_im[idx] /= denom;
        idx += 1;
    }

    fft_radix2(cross_re, cross_im, true);

    let max_lag_f = (config.baseline_m * config.sample_rate_hz) / config.speed_of_sound_m_s;
    let max_lag = (max_lag_f.ceil() as usize).clamp(1, UAV_RT_MAX_LAG_SAMPLES);
    let max_lag_i = max_lag as isize;

    let mut best_lag = 0_isize;
    let mut best_val = f32::NEG_INFINITY;
    let mut lag = -max_lag_i;
    while lag <= max_lag_i {
        let bin = lag_to_index(lag);
        let val = cross_re[bin];
        if val > best_val {
            best_val = val;
            best_lag = lag;
        }
        lag += 1;
    }

    let ym = cross_re[lag_to_index(best_lag - 1)];
    let y0 = cross_re[lag_to_index(best_lag)];
    let yp = cross_re[lag_to_index(best_lag + 1)];
    let denom = ym - 2.0 * y0 + yp;
    let delta = if denom.abs() > 1.0e-12 && denom.is_finite() {
        (0.5 * (ym - yp) / denom).clamp(-0.5, 0.5)
    } else {
        0.0
    };

    let tdoa_samples = (best_lag as f32) + delta;
    let tdoa_s = tdoa_samples / config.sample_rate_hz;
    let sin_theta = ((config.speed_of_sound_m_s * tdoa_s) / config.baseline_m).clamp(-1.0, 1.0);
    let azimuth_deg = sin_theta.asin().to_degrees();
    (tdoa_samples, azimuth_deg)
}

#[inline]
fn lag_to_index(lag: isize) -> usize {
    if lag >= 0 {
        (lag as usize) & (UAV_RT_FFT_SIZE - 1)
    } else {
        ((UAV_RT_FFT_SIZE as isize) + lag) as usize & (UAV_RT_FFT_SIZE - 1)
    }
}
