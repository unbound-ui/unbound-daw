pub struct EnvelopeAnalysis {
    pub channels: Vec<Vec<f64>>,
    pub dc_removed_mono: Vec<f64>,
    pub osf: Vec<f64>,
    pub hf_flux: Vec<f64>,
    pub osf_rate_hz: f64,
    pub hop_samples: usize,
    pub peak_rms: f64,
    pub tail_rms: f64,
    pub crest_factor: f64,
}

pub fn extract_envelope(pcm: &[f32], sample_rate_hz: u32, channel_count: u16) -> EnvelopeAnalysis {
    let ch_count = usize::from(channel_count);
    let frames = pcm.len() / ch_count;
    let mut channels = vec![Vec::with_capacity(frames); ch_count];
    let mut mono = Vec::with_capacity(frames);
    let inv_ch = 1.0 / (ch_count as f64);

    for frame_idx in 0..frames {
        let base = frame_idx * ch_count;
        let mut sum = 0.0_f64;
        for (c, ch_buf) in channels.iter_mut().enumerate() {
            let v = f64::from(pcm[base + c]);
            ch_buf.push(v);
            sum += v;
        }
        mono.push(sum * inv_ch);
    }

    let mean = if mono.is_empty() {
        0.0
    } else {
        mono.iter().copied().sum::<f64>() / (mono.len() as f64)
    };

    let mut dc_removed_mono = Vec::with_capacity(frames);
    let mut peak_abs = 0.0_f64;
    let mut sum_sq = 0.0_f64;
    for &v in &mono {
        let centered = v - mean;
        dc_removed_mono.push(centered);
        let a = centered.abs();
        if a > peak_abs {
            peak_abs = a;
        }
        sum_sq += centered * centered;
    }

    let global_rms = if dc_removed_mono.is_empty() {
        0.0
    } else {
        (sum_sq / (dc_removed_mono.len() as f64)).sqrt()
    };
    let crest_factor = if global_rms > 1e-12 {
        peak_abs / global_rms
    } else {
        0.0
    };

    let hop_samples = ((f64::from(sample_rate_hz)) * 0.005).round().max(1.0) as usize;
    let win_samples = (hop_samples * 2).max(1);
    let osf_rate_hz = f64::from(sample_rate_hz) / (hop_samples as f64);

    let frame_count = if dc_removed_mono.is_empty() {
        0
    } else {
        dc_removed_mono.len().div_ceil(hop_samples)
    };

    let mut rms_frames = Vec::with_capacity(frame_count);
    let mut log_energy = Vec::with_capacity(frame_count);
    let mut hf_log_energy = Vec::with_capacity(frame_count);

    for f_idx in 0..frame_count {
        let start = f_idx * hop_samples;
        let end = (start + win_samples).min(dc_removed_mono.len());
        let len = end.saturating_sub(start);
        if len == 0 {
            rms_frames.push(0.0);
            log_energy.push(0.0);
            hf_log_energy.push(0.0);
            continue;
        }
        let mut e_sq = 0.0_f64;
        let mut hf_sq = 0.0_f64;
        let mut prev = if start > 0 {
            dc_removed_mono[start - 1]
        } else {
            dc_removed_mono[start]
        };
        for &s in &dc_removed_mono[start..end] {
            e_sq += s * s;
            let diff = s - prev;
            hf_sq += diff * diff;
            prev = s;
        }
        let rms = (e_sq / (len as f64)).sqrt();
        let hf_rms = (hf_sq / (len as f64)).sqrt();
        rms_frames.push(rms);
        log_energy.push((1.0 + 10.0 * rms).ln());
        hf_log_energy.push((1.0 + 15.0 * hf_rms).ln());
    }

    let mut osf = Vec::with_capacity(frame_count);
    let mut hf_flux = Vec::with_capacity(frame_count);
    for i in 0..frame_count {
        if i == 0 {
            let e0 = log_energy[0].max(0.0);
            let h0 = hf_log_energy[0].max(0.0);
            osf.push(e0 + 0.5 * h0);
            hf_flux.push(h0 + 0.35 * e0);
        } else {
            let de = (log_energy[i] - log_energy[i - 1]).max(0.0);
            let dh = (hf_log_energy[i] - hf_log_energy[i - 1]).max(0.0);
            osf.push(de + 0.5 * dh);
            hf_flux.push(dh + 0.35 * de);
        }
    }

    let peak_rms = rms_frames.iter().copied().fold(0.0_f64, f64::max);
    let tail_start = ((rms_frames.len() as f64) * 0.85).floor() as usize;
    let tail_slice = if tail_start < rms_frames.len() {
        &rms_frames[tail_start..]
    } else {
        &rms_frames[..]
    };
    let tail_rms = if tail_slice.is_empty() {
        0.0
    } else {
        let s = tail_slice.iter().map(|&r| r * r).sum::<f64>();
        (s / (tail_slice.len() as f64)).sqrt()
    };

    EnvelopeAnalysis {
        channels,
        dc_removed_mono,
        osf,
        hf_flux,
        osf_rate_hz,
        hop_samples,
        peak_rms,
        tail_rms,
        crest_factor,
    }
}
