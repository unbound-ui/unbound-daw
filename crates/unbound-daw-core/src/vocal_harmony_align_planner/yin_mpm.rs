use serde::{Deserialize, Serialize};

use super::error::PlannerError;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PitchAnalysisConfig {
    pub hop_frames: usize,
    pub window_frames: usize,
    pub min_f0_hz: f32,
    pub max_f0_hz: f32,
    pub yin_threshold: f32,
    pub voiced_confidence_min: f32,
    pub silence_rms_db: f32,
}

impl Default for PitchAnalysisConfig {
    fn default() -> Self {
        Self {
            hop_frames: 256,
            window_frames: 2048,
            min_f0_hz: 55.0,
            max_f0_hz: 1400.0,
            yin_threshold: 0.15,
            voiced_confidence_min: 0.65,
            silence_rms_db: -50.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PitchContourFrame {
    pub frame_index: u64,
    pub f0_hz: f32,
    pub midi_cents: i32,
    pub confidence: f32,
    pub rms_energy: f32,
    pub zcr: f32,
    pub high_freq_ratio: f32,
    pub is_voiced: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PitchContour {
    pub sample_rate: u32,
    pub hop_frames: usize,
    pub frames: Vec<PitchContourFrame>,
}

struct YinWorkspace {
    frame_buf: Vec<f64>,
    prefix_sq: Vec<f64>,
    fft_a_re: Vec<f64>,
    fft_a_im: Vec<f64>,
    fft_b_re: Vec<f64>,
    fft_b_im: Vec<f64>,
    cmndf: Vec<f64>,
    nsdf: Vec<f64>,
}

impl YinWorkspace {
    fn new(win_len: usize, max_tau: usize, fft_len: usize) -> Self {
        Self {
            frame_buf: vec![0.0; win_len],
            prefix_sq: vec![0.0; win_len + 1],
            fft_a_re: vec![0.0; fft_len],
            fft_a_im: vec![0.0; fft_len],
            fft_b_re: vec![0.0; fft_len],
            fft_b_im: vec![0.0; fft_len],
            cmndf: vec![1.0; max_tau + 1],
            nsdf: vec![0.0; max_tau + 1],
        }
    }
}

pub fn hz_to_midi_cents(f0_hz: f64) -> i32 {
    if !f0_hz.is_finite() || f0_hz <= 0.0 {
        return 0;
    }
    ((69.0 + 12.0 * (f0_hz / 440.0).log2()) * 100.0).round() as i32
}

pub fn extract_pitch_contour_yin_mpm(
    mono_pcm: &[f32],
    sample_rate: u32,
    cfg: &PitchAnalysisConfig,
) -> Result<PitchContour, PlannerError> {
    if sample_rate == 0 {
        return Err(PlannerError::InvalidSampleRate(sample_rate));
    }
    if mono_pcm.is_empty() {
        return Err(PlannerError::EmptyInput);
    }
    if cfg.hop_frames == 0 {
        return Err(PlannerError::InvalidConfig("hop_frames must be positive"));
    }
    if cfg.window_frames < 64 {
        return Err(PlannerError::InvalidConfig("window_frames must be >= 64"));
    }
    if !cfg.min_f0_hz.is_finite()
        || !cfg.max_f0_hz.is_finite()
        || cfg.min_f0_hz <= 0.0
        || cfg.max_f0_hz <= cfg.min_f0_hz
    {
        return Err(PlannerError::InvalidConfig("invalid f0 range"));
    }
    if !cfg.yin_threshold.is_finite() || cfg.yin_threshold <= 0.0 || cfg.yin_threshold >= 1.0 {
        return Err(PlannerError::InvalidConfig(
            "yin_threshold must be in (0, 1)",
        ));
    }
    if !cfg.voiced_confidence_min.is_finite()
        || cfg.voiced_confidence_min < 0.0
        || cfg.voiced_confidence_min > 1.0
    {
        return Err(PlannerError::InvalidConfig(
            "voiced_confidence_min must be in [0, 1]",
        ));
    }
    if !cfg.silence_rms_db.is_finite() {
        return Err(PlannerError::InvalidConfig("silence_rms_db must be finite"));
    }

    for (index, &sample) in mono_pcm.iter().enumerate() {
        if !sample.is_finite() {
            return Err(PlannerError::NonFiniteInput { index });
        }
    }

    let sr = sample_rate as f64;
    let nyquist_cap = (sr * 0.45) as f32;
    let eff_min_f0 = cfg.min_f0_hz.max(20.0);
    let eff_max_f0 = cfg.max_f0_hz.min(nyquist_cap);
    if eff_max_f0 <= eff_min_f0 {
        return Err(PlannerError::InvalidConfig(
            "f0 range exceeds sample rate limit",
        ));
    }

    let win_len = cfg.window_frames;
    let half_w = win_len / 2;
    let min_tau = ((sr / eff_max_f0 as f64).floor() as usize).max(2);
    let max_tau = ((sr / eff_min_f0 as f64).ceil() as usize).min(half_w.saturating_sub(1));
    if max_tau <= min_tau + 2 {
        return Err(PlannerError::InvalidConfig(
            "window_frames too small for min_f0_hz",
        ));
    }

    let fft_len = (win_len + half_w).next_power_of_two();
    let hp_rc = 1.0 / (2.0 * std::f64::consts::PI * 4000.0);
    let hp_dt = 1.0 / sr;
    let hp_alpha = hp_rc / (hp_rc + hp_dt);

    let mut ws = YinWorkspace::new(win_len, max_tau, fft_len);
    let mut frames = Vec::new();
    let mut start = 0usize;

    loop {
        if start > 0 && start + win_len > mono_pcm.len() {
            break;
        }
        let avail = mono_pcm.len().saturating_sub(start).min(win_len);
        for (dst, &src) in ws
            .frame_buf
            .iter_mut()
            .take(avail)
            .zip(&mono_pcm[start..start + avail])
        {
            *dst = src as f64;
        }
        for dst in ws.frame_buf.iter_mut().skip(avail) {
            *dst = 0.0;
        }

        let frame = analyze_frame(
            start as u64,
            half_w,
            min_tau,
            max_tau,
            sr,
            hp_alpha,
            cfg,
            &mut ws,
        );
        frames.push(frame);

        if start + win_len >= mono_pcm.len() {
            break;
        }
        start = start.saturating_add(cfg.hop_frames);
    }

    Ok(PitchContour {
        sample_rate,
        hop_frames: cfg.hop_frames,
        frames,
    })
}

#[allow(clippy::too_many_arguments)]
fn analyze_frame(
    frame_index: u64,
    half_w: usize,
    min_tau: usize,
    max_tau: usize,
    sr: f64,
    hp_alpha: f64,
    cfg: &PitchAnalysisConfig,
    ws: &mut YinWorkspace,
) -> PitchContourFrame {
    let n = ws.frame_buf.len();
    let mut sum_sq = 0.0_f64;
    let mut sum_val = 0.0_f64;
    let mut zc_count = 0usize;
    let mut hp_prev = 0.0_f64;
    let mut x_prev = 0.0_f64;
    let mut hp_energy = 0.0_f64;

    for (i, &x) in ws.frame_buf.iter().enumerate() {
        sum_sq += x * x;
        sum_val += x;
        if i > 0 {
            if (x_prev >= 0.0) != (x >= 0.0) {
                zc_count += 1;
            }
            let hp = hp_alpha * (hp_prev + x - x_prev);
            hp_energy += hp * hp;
            hp_prev = hp;
        }
        x_prev = x;
    }

    let rms = (sum_sq / n as f64).sqrt();
    let rms_db = 20.0 * rms.max(1e-12).log10();
    let zcr = if n > 1 {
        (zc_count as f64 / (n - 1) as f64) as f32
    } else {
        0.0
    };
    let hfr = if sum_sq > 1e-18 {
        (hp_energy / sum_sq).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };

    if rms_db < cfg.silence_rms_db as f64 {
        return PitchContourFrame {
            frame_index,
            f0_hz: 0.0,
            midi_cents: 0,
            confidence: 0.0,
            rms_energy: rms as f32,
            zcr,
            high_freq_ratio: hfr,
            is_voiced: false,
        };
    }

    let mean = sum_val / n as f64;
    ws.prefix_sq[0] = 0.0;
    for i in 0..n {
        let centered = ws.frame_buf[i] - mean;
        ws.frame_buf[i] = centered;
        ws.prefix_sq[i + 1] = ws.prefix_sq[i] + centered * centered;
    }

    let fft_len = ws.fft_a_re.len();
    for i in 0..fft_len {
        ws.fft_a_re[i] = if i < half_w { ws.frame_buf[i] } else { 0.0 };
        ws.fft_a_im[i] = 0.0;
        ws.fft_b_re[i] = if i < n { ws.frame_buf[i] } else { 0.0 };
        ws.fft_b_im[i] = 0.0;
    }

    radix2_fft(&mut ws.fft_a_re, &mut ws.fft_a_im, false);
    radix2_fft(&mut ws.fft_b_re, &mut ws.fft_b_im, false);

    for i in 0..fft_len {
        let ar = ws.fft_a_re[i];
        let ai = -ws.fft_a_im[i];
        let br = ws.fft_b_re[i];
        let bi = ws.fft_b_im[i];
        ws.fft_a_re[i] = ar * br - ai * bi;
        ws.fft_a_im[i] = ar * bi + ai * br;
    }

    radix2_fft(&mut ws.fft_a_re, &mut ws.fft_a_im, true);

    ws.cmndf[0] = 1.0;
    ws.nsdf[0] = 1.0;
    let e0 = ws.prefix_sq[half_w];
    let mut running_sum = 0.0_f64;

    for tau in 1..=max_tau {
        let acf = ws.fft_a_re[tau];
        let e_tau = ws.prefix_sq[half_w + tau] - ws.prefix_sq[tau];
        let m = e0 + e_tau;
        let d = (m - 2.0 * acf).max(0.0);
        running_sum += d;
        ws.cmndf[tau] = if running_sum > 1e-18 {
            d * (tau as f64) / running_sum
        } else {
            1.0
        };
        ws.nsdf[tau] = if m > 1e-18 {
            (2.0 * acf / m).clamp(-1.0, 1.0)
        } else {
            0.0
        };
    }

    let yin_thresh = cfg.yin_threshold as f64;
    let mut yin_tau = min_tau;
    let mut found_below = false;
    let mut t = min_tau;
    while t <= max_tau {
        if ws.cmndf[t] < yin_thresh {
            while t < max_tau && ws.cmndf[t + 1] < ws.cmndf[t] {
                t += 1;
            }
            yin_tau = t;
            found_below = true;
            break;
        }
        t += 1;
    }
    if !found_below {
        let mut best_val = f64::INFINITY;
        for (tau, &val) in ws.cmndf.iter().enumerate().take(max_tau + 1).skip(min_tau) {
            if val < best_val {
                best_val = val;
                yin_tau = tau;
            }
        }
    }

    let mpm_tau = find_mpm_key_maximum(&ws.nsdf, min_tau, max_tau);
    let mut best_tau = yin_tau;

    if let Some(mt) = mpm_tau {
        let ratio = yin_tau as f64 / mt as f64;
        let sub_octave_fix = (1.85..=2.15).contains(&ratio)
            && ws.cmndf[mt] < (yin_thresh * 1.4).min(0.35)
            && ws.nsdf[mt] > 0.7;
        let weak_nsdf_fix = ws.nsdf[yin_tau] < 0.5 && ws.nsdf[mt] >= 0.85 && ws.cmndf[mt] < 0.30;
        if sub_octave_fix || weak_nsdf_fix {
            best_tau = mt;
        }
    }

    let half_tau = best_tau / 2;
    if half_tau >= min_tau {
        let mut local_half = half_tau;
        let lo = half_tau.saturating_sub(2).max(min_tau);
        let hi = (half_tau + 2).min(max_tau);
        for (tau, &val) in ws.cmndf.iter().enumerate().take(hi + 1).skip(lo) {
            if val < ws.cmndf[local_half] {
                local_half = tau;
            }
        }
        if ws.cmndf[local_half] <= ws.cmndf[best_tau] + 0.03
            && ws.cmndf[local_half] < (yin_thresh * 1.35).min(0.30)
            && ws.nsdf[local_half] >= 0.88 * ws.nsdf[best_tau]
        {
            best_tau = local_half;
        }
    }

    let refined_tau = parabolic_interpolate(&ws.cmndf, best_tau, min_tau, max_tau);
    let f0_hz_f64 = if refined_tau > 0.0 {
        sr / refined_tau
    } else {
        0.0
    };

    let yin_conf = (1.0 - ws.cmndf[best_tau]).clamp(0.0, 1.0);
    let mpm_conf = ws.nsdf[best_tau].clamp(0.0, 1.0);
    let confidence = (0.6 * yin_conf + 0.4 * mpm_conf) as f32;

    let f0_hz = f0_hz_f64 as f32;
    let max_allowed_cmndf = (yin_thresh * 2.5).min(0.45);
    let is_voiced = confidence >= cfg.voiced_confidence_min
        && f0_hz >= cfg.min_f0_hz
        && f0_hz <= cfg.max_f0_hz
        && ws.cmndf[best_tau] <= max_allowed_cmndf;

    PitchContourFrame {
        frame_index,
        f0_hz: if is_voiced { f0_hz } else { 0.0 },
        midi_cents: if is_voiced {
            hz_to_midi_cents(f0_hz_f64)
        } else {
            0
        },
        confidence,
        rms_energy: rms as f32,
        zcr,
        high_freq_ratio: hfr,
        is_voiced,
    }
}

fn radix2_fft(re: &mut [f64], im: &mut [f64], inverse: bool) {
    let n = re.len();
    if n <= 1 {
        return;
    }

    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }

    let sign = if inverse { 1.0 } else { -1.0 };
    let mut len = 2usize;
    while len <= n {
        let half = len >> 1;
        let angle = sign * 2.0 * std::f64::consts::PI / (len as f64);
        let wlen_re = angle.cos();
        let wlen_im = angle.sin();

        let mut i = 0usize;
        while i < n {
            let mut w_re = 1.0_f64;
            let mut w_im = 0.0_f64;
            for k in 0..half {
                let u_re = re[i + k];
                let u_im = im[i + k];
                let v_re = re[i + k + half] * w_re - im[i + k + half] * w_im;
                let v_im = re[i + k + half] * w_im + im[i + k + half] * w_re;
                re[i + k] = u_re + v_re;
                im[i + k] = u_im + v_im;
                re[i + k + half] = u_re - v_re;
                im[i + k + half] = u_im - v_im;
                let next_re = w_re * wlen_re - w_im * wlen_im;
                let next_im = w_re * wlen_im + w_im * wlen_re;
                w_re = next_re;
                w_im = next_im;
            }
            i += len;
        }
        len <<= 1;
    }

    if inverse {
        let inv_n = 1.0 / n as f64;
        for (r, i) in re.iter_mut().zip(im.iter_mut()) {
            *r *= inv_n;
            *i *= inv_n;
        }
    }
}

fn find_mpm_key_maximum(nsdf: &[f64], min_tau: usize, max_tau: usize) -> Option<usize> {
    let mut peaks: Vec<(usize, f64)> = Vec::new();
    let mut i = min_tau;
    while i <= max_tau && nsdf[i] > 0.0 {
        i += 1;
    }
    while i <= max_tau {
        while i <= max_tau && nsdf[i] <= 0.0 {
            i += 1;
        }
        if i > max_tau {
            break;
        }
        let mut best_idx = i;
        let mut best_val = nsdf[i];
        while i <= max_tau && nsdf[i] > 0.0 {
            if nsdf[i] > best_val {
                best_val = nsdf[i];
                best_idx = i;
            }
            i += 1;
        }
        if best_idx >= min_tau {
            peaks.push((best_idx, best_val));
        }
    }

    let mut max_val = 0.0_f64;
    for &(_, val) in &peaks {
        if val > max_val {
            max_val = val;
        }
    }
    if max_val <= 0.0 {
        return None;
    }
    let threshold = 0.85 * max_val;
    for &(idx, val) in &peaks {
        if val >= threshold {
            return Some(idx);
        }
    }
    None
}

fn parabolic_interpolate(values: &[f64], idx: usize, min_idx: usize, max_idx: usize) -> f64 {
    if idx <= min_idx || idx >= max_idx {
        return idx as f64;
    }
    let y_prev = values[idx - 1];
    let y_curr = values[idx];
    let y_next = values[idx + 1];
    let denom = 2.0 * (y_prev - 2.0 * y_curr + y_next);
    if denom.abs() <= 1e-12 {
        return idx as f64;
    }
    let delta = ((y_prev - y_next) / denom).clamp(-0.5, 0.5);
    idx as f64 + delta
}
