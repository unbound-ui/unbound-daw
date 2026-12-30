use std::f64::consts::{FRAC_1_SQRT_2, PI};

use super::config::{
    AudioToMidiConfig, DetectedTransient, DrumHitKind, RawNoteEvent, amplitude_to_velocity,
    frames_to_ticks,
};

const LOW_CUTOFF_HZ: f64 = 180.0;
const HIGH_CUTOFF_HZ: f64 = 2500.0;
const DC_CUTOFF_HZ: f64 = 20.0;
const SHORT_WIN_MS: f64 = 5.0;
const LONG_WIN_MS: f64 = 40.0;
const ANALYSIS_WIN_MS: f64 = 30.0;
const DECAY_WIN_MS: f64 = 240.0;
const MIN_IOI_MS: f64 = 35.0;
const FFT_SIZE: usize = 512;

#[derive(Debug, Clone, Copy)]
struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    fn lowpass(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let clamped = cutoff_hz.clamp(10.0, sample_rate_hz * 0.45);
        let omega = 2.0 * PI * clamped / sample_rate_hz;
        let cos_w = omega.cos();
        let sin_w = omega.sin();
        let alpha = sin_w / (2.0 * FRAC_1_SQRT_2);
        let a0 = 1.0 + alpha;
        let b1 = 1.0 - cos_w;
        let b0 = b1 * 0.5;
        let b2 = b0;
        let a1 = -2.0 * cos_w;
        let a2 = 1.0 - alpha;
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn highpass(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let clamped = cutoff_hz.clamp(10.0, sample_rate_hz * 0.45);
        let omega = 2.0 * PI * clamped / sample_rate_hz;
        let cos_w = omega.cos();
        let sin_w = omega.sin();
        let alpha = sin_w / (2.0 * FRAC_1_SQRT_2);
        let a0 = 1.0 + alpha;
        let b0 = (1.0 + cos_w) * 0.5;
        let b1 = -(1.0 + cos_w);
        let b2 = b0;
        let a1 = -2.0 * cos_w;
        let a2 = 1.0 - alpha;
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn process(&mut self, input: f64) -> f64 {
        let out = self.b0 * input + self.z1;
        self.z1 = self.b1 * input - self.a1 * out + self.z2;
        self.z2 = self.b2 * input - self.a2 * out;
        out
    }
}

fn filter_slice(samples: &[f64], mut filter: Biquad) -> Vec<f64> {
    let mut out = Vec::with_capacity(samples.len());
    for &x in samples {
        out.push(filter.process(x));
    }
    out
}

fn prefix_sum_squares(samples: &[f64]) -> Vec<f64> {
    let mut prefix = Vec::with_capacity(samples.len() + 1);
    prefix.push(0.0);
    let mut acc = 0.0;
    for &x in samples {
        acc += x * x;
        prefix.push(acc);
    }
    prefix
}

fn window_rms(prefix: &[f64], start: usize, end: usize) -> f64 {
    if end <= start || end >= prefix.len() {
        return 0.0;
    }
    let energy = (prefix[end] - prefix[start]).max(0.0);
    (energy / ((end - start) as f64)).sqrt()
}

fn median_f64(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let mid = sorted.len() / 2;
    if sorted.len() % 2 == 1 {
        sorted[mid]
    } else {
        0.5 * (sorted[mid - 1] + sorted[mid])
    }
}

fn radix2_fft_magnitudes(window: &[f64]) -> Vec<f64> {
    let n = FFT_SIZE;
    let mut re = vec![0.0_f64; n];
    let mut im = vec![0.0_f64; n];
    let copy_len = window.len().min(n);
    for i in 0..copy_len {
        let hann = 0.5 * (1.0 - (2.0 * PI * (i as f64) / (n as f64)).cos());
        re[i] = window[i] * hann;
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

    let mut len = 2usize;
    while len <= n {
        let half = len >> 1;
        let angle_step = -2.0 * PI / (len as f64);
        let mut start = 0usize;
        while start < n {
            for k in 0..half {
                let angle = angle_step * (k as f64);
                let wr = angle.cos();
                let wi = angle.sin();
                let idx_even = start + k;
                let idx_odd = idx_even + half;
                let tr = wr * re[idx_odd] - wi * im[idx_odd];
                let ti = wr * im[idx_odd] + wi * re[idx_odd];
                re[idx_odd] = re[idx_even] - tr;
                im[idx_odd] = im[idx_even] - ti;
                re[idx_even] += tr;
                im[idx_even] += ti;
            }
            start += len;
        }
        len <<= 1;
    }

    let bins = n / 2 + 1;
    let mut mags = Vec::with_capacity(bins);
    for k in 0..bins {
        mags.push(re[k].hypot(im[k]));
    }
    mags
}

fn spectral_centroid_hz(window: &[f64], sample_rate_hz: f64) -> f64 {
    let mags = radix2_fft_magnitudes(window);
    let bin_hz = sample_rate_hz / (FFT_SIZE as f64);
    let mut weighted_sum = 0.0;
    let mut mag_sum = 0.0;
    for (k, &m) in mags.iter().enumerate().skip(1) {
        weighted_sum += (k as f64) * bin_hz * m;
        mag_sum += m;
    }
    if mag_sum <= 1e-12 {
        0.0
    } else {
        weighted_sum / mag_sum
    }
}

fn zero_crossing_rate(window: &[f64]) -> f64 {
    if window.len() < 2 {
        return 0.0;
    }
    let mut crossings = 0usize;
    for pair in window.windows(2) {
        let a = pair[0];
        let b = pair[1];
        if (a >= 0.0 && b < 0.0) || (a < 0.0 && b >= 0.0) {
            crossings += 1;
        }
    }
    (crossings as f64) / ((window.len() - 1) as f64)
}

fn estimate_decay_half_life_ms(
    samples: &[f64],
    onset: usize,
    limit: usize,
    sample_rate_hz: f64,
) -> f64 {
    let step = ((sample_rate_hz * 0.005).round() as usize).max(16);
    let end = limit.min(samples.len());
    if end <= onset + step {
        return 0.0;
    }
    let mut envs = Vec::new();
    let mut pos = onset;
    while pos + step <= end {
        let mut energy = 0.0;
        for &s in &samples[pos..pos + step] {
            energy += s * s;
        }
        envs.push((energy / (step as f64)).sqrt());
        pos += step;
    }
    if envs.is_empty() {
        return 0.0;
    }
    let search_peak_end = envs.len().min(4);
    let mut peak_idx = 0usize;
    let mut peak_val = 0.0_f64;
    for (idx, &v) in envs[..search_peak_end].iter().enumerate() {
        if v > peak_val {
            peak_val = v;
            peak_idx = idx;
        }
    }
    if peak_val <= 1e-9 {
        return 0.0;
    }
    let half_target = peak_val * 0.5;
    for (idx, &v) in envs.iter().enumerate().skip(peak_idx + 1) {
        if v <= half_target {
            let delta_frames = (idx - peak_idx) * step;
            return (delta_frames as f64) * 1000.0 / sample_rate_hz;
        }
    }
    let total_frames = (envs.len().saturating_sub(peak_idx)) * step;
    (total_frames as f64) * 1000.0 / sample_rate_hz
}

fn classify_drum_hit(
    r_low: f64,
    r_mid: f64,
    r_high: f64,
    centroid_hz: f64,
    zcr: f64,
    half_life_ms: f64,
) -> DrumHitKind {
    if r_low >= 0.52 && centroid_hz < 350.0 {
        return DrumHitKind::Kick;
    }
    if (r_high >= 0.45 && centroid_hz > 3200.0) || zcr > 0.22 {
        return if half_life_ms < 70.0 {
            DrumHitKind::ClosedHiHat
        } else {
            DrumHitKind::OpenHiHat
        };
    }
    if (600.0..=3200.0).contains(&centroid_hz) {
        return DrumHitKind::Snare;
    }
    if (180.0..600.0).contains(&centroid_hz) && r_low < 0.52 {
        return DrumHitKind::MidTom;
    }
    if r_high >= r_mid && r_high >= r_low {
        if half_life_ms < 70.0 {
            DrumHitKind::ClosedHiHat
        } else {
            DrumHitKind::OpenHiHat
        }
    } else if r_low > r_mid {
        DrumHitKind::Kick
    } else {
        DrumHitKind::Snare
    }
}

pub(crate) fn extract_drums(
    samples: &[f64],
    sample_rate_hz: u32,
    config: &AudioToMidiConfig,
) -> (Vec<RawNoteEvent>, Vec<DetectedTransient>) {
    let sr = f64::from(sample_rate_hz);
    let dc_removed = filter_slice(samples, Biquad::highpass(DC_CUTOFF_HZ, sr));
    let low_band = filter_slice(&dc_removed, Biquad::lowpass(LOW_CUTOFF_HZ, sr));
    let mid_hp = filter_slice(&dc_removed, Biquad::highpass(LOW_CUTOFF_HZ, sr));
    let mid_band = filter_slice(&mid_hp, Biquad::lowpass(HIGH_CUTOFF_HZ, sr));
    let high_band = filter_slice(&dc_removed, Biquad::highpass(HIGH_CUTOFF_HZ, sr));

    let low_prefix = prefix_sum_squares(&low_band);
    let mid_prefix = prefix_sum_squares(&mid_band);
    let high_prefix = prefix_sum_squares(&high_band);

    let hop = ((sr * 0.0025).round() as usize).max(16);
    let short_len = ((sr * SHORT_WIN_MS * 0.001).round() as usize).max(hop);
    let long_len = ((sr * LONG_WIN_MS * 0.001).round() as usize).max(short_len * 2);

    if samples.len() <= short_len {
        return (Vec::new(), Vec::new());
    }

    let num_frames = (samples.len() - short_len) / hop + 1;
    let mut flux = Vec::with_capacity(num_frames);
    let mut max_flux = 0.0_f64;

    for frame_idx in 0..num_frames {
        let pos = frame_idx * hop;
        let short_end = (pos + short_len).min(samples.len());
        let long_start = pos.saturating_sub(long_len);

        let ls = window_rms(&low_prefix, pos, short_end);
        let ll = window_rms(&low_prefix, long_start, pos);
        let ms = window_rms(&mid_prefix, pos, short_end);
        let ml = window_rms(&mid_prefix, long_start, pos);
        let hs = window_rms(&high_prefix, pos, short_end);
        let hl = window_rms(&high_prefix, long_start, pos);

        let fl = ((1.0 + 20.0 * ls).ln() - (1.0 + 20.0 * ll).ln()).max(0.0);
        let fm = ((1.0 + 20.0 * ms).ln() - (1.0 + 20.0 * ml).ln()).max(0.0);
        let fh = ((1.0 + 20.0 * hs).ln() - (1.0 + 20.0 * hl).ln()).max(0.0);
        let combined = 1.2 * fl + 1.0 * fm + 1.2 * fh;
        if combined > max_flux {
            max_flux = combined;
        }
        flux.push(combined);
    }

    if max_flux < 0.03 {
        return (Vec::new(), Vec::new());
    }

    let sens = config.sensitivity.clamp(0.0, 1.0);
    let rel_floor = (0.38 - 0.34 * sens).clamp(0.04, 0.45) * max_flux;
    let abs_floor = 0.04 + (1.0 - sens) * 0.28;
    let med_mult = 2.6 - 1.6 * sens;
    let med_radius = ((sr * 0.15) / (hop as f64)).round() as usize;
    let min_ioi_frames = (((sr * MIN_IOI_MS * 0.001) / (hop as f64)).round() as usize).max(1);

    let mut raw_peaks: Vec<(usize, f64)> = Vec::new();
    for idx in 0..flux.len() {
        let val = flux[idx];
        let prev = if idx > 0 { flux[idx - 1] } else { 0.0 };
        let next = if idx + 1 < flux.len() {
            flux[idx + 1]
        } else {
            0.0
        };
        if val < prev || val <= next {
            continue;
        }
        let win_start = idx.saturating_sub(med_radius);
        let win_end = (idx + med_radius + 1).min(flux.len());
        let local_med = median_f64(&flux[win_start..win_end]);
        let thresh = (local_med * med_mult + abs_floor).max(rel_floor);
        if val < thresh {
            continue;
        }
        if let Some(last) = raw_peaks.last_mut()
            && idx - last.0 < min_ioi_frames
        {
            if val > last.1 {
                *last = (idx, val);
            }
            continue;
        }
        raw_peaks.push((idx, val));
    }

    let analysis_len = ((sr * ANALYSIS_WIN_MS * 0.001).round() as usize).max(FFT_SIZE);
    let decay_len = ((sr * DECAY_WIN_MS * 0.001).round() as usize).max(analysis_len);
    let drum_duration_ticks = config.min_note_duration_ticks.max(120);

    let mut notes = Vec::with_capacity(raw_peaks.len());
    let mut transients = Vec::with_capacity(raw_peaks.len());

    for (peak_i, &(env_idx, flux_val)) in raw_peaks.iter().enumerate() {
        let sample_onset = env_idx * hop;
        let analysis_end = (sample_onset + analysis_len).min(samples.len());
        if analysis_end <= sample_onset {
            continue;
        }

        let e_low = (low_prefix[analysis_end] - low_prefix[sample_onset]).max(0.0);
        let e_mid = (mid_prefix[analysis_end] - mid_prefix[sample_onset]).max(0.0);
        let e_high = (high_prefix[analysis_end] - high_prefix[sample_onset]).max(0.0);
        let e_total = e_low + e_mid + e_high + 1e-12;
        let r_low = e_low / e_total;
        let r_mid = e_mid / e_total;
        let r_high = e_high / e_total;

        let window = &dc_removed[sample_onset..analysis_end];
        let centroid_hz = spectral_centroid_hz(window, sr);
        let zcr = zero_crossing_rate(window);

        let next_onset = raw_peaks
            .get(peak_i + 1)
            .map(|&(next_idx, _)| next_idx * hop)
            .unwrap_or(samples.len());
        let decay_limit = (sample_onset + decay_len).min(next_onset);
        let half_life_ms = estimate_decay_half_life_ms(&dc_removed, sample_onset, decay_limit, sr);

        let drum_kind = classify_drum_hit(r_low, r_mid, r_high, centroid_hz, zcr, half_life_ms);

        let mut peak_amp = 0.0_f64;
        for &s in window {
            let a = s.abs();
            if a > peak_amp {
                peak_amp = a;
            }
        }
        let velocity = amplitude_to_velocity(peak_amp);
        let tick = frames_to_ticks(sample_onset, sample_rate_hz, config.target_bpm_milli);
        let strength = (flux_val / max_flux).clamp(0.0, 1.0);

        transients.push(DetectedTransient {
            frame_index: sample_onset,
            time_seconds: (sample_onset as f64) / sr,
            tick,
            strength,
            drum_kind: Some(drum_kind),
        });
        notes.push(RawNoteEvent {
            start_tick: tick,
            duration_ticks: drum_duration_ticks,
            pitch: drum_kind.gm_midi_pitch(),
            velocity,
        });
    }

    (notes, transients)
}
