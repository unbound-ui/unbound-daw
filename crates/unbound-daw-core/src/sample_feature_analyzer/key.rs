use super::types::KeyEstimate;
use std::f64::consts::PI;

const KRUMHANSL_MAJOR: [f64; 12] = [
    6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88,
];

const KRUMHANSL_MINOR: [f64; 12] = [
    6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17,
];

const MIN_MIDI_NOTE: i32 = 36;
const MAX_MIDI_NOTE: i32 = 95;
const MAX_ANALYSIS_FRAMES: usize = 48;

pub fn detect_key(mono: &[f64], sample_rate_hz: u32) -> KeyEstimate {
    if mono.len() < 64 {
        return KeyEstimate {
            pitch_class: 0,
            is_minor: false,
            confidence: 0.0,
        };
    }

    let fs = f64::from(sample_rate_hz);
    let target_win = ((fs * 0.185).round() as usize).clamp(256, 8192);
    let win_len = target_win.min(mono.len());
    let num_frames = if mono.len() <= win_len {
        1
    } else {
        let natural = (mono.len() - win_len) / (win_len / 2).max(1) + 1;
        natural.min(MAX_ANALYSIS_FRAMES)
    };

    let mut hann = Vec::with_capacity(win_len);
    let denom_win = (win_len.saturating_sub(1)).max(1) as f64;
    for i in 0..win_len {
        hann.push(0.5 * (1.0 - (2.0 * PI * (i as f64) / denom_win).cos()));
    }

    let mut note_coeffs = Vec::new();
    for midi in MIN_MIDI_NOTE..=MAX_MIDI_NOTE {
        let freq = 440.0 * 2.0_f64.powf(f64::from(midi - 69) / 12.0);
        if freq < fs * 0.45 && freq > 20.0 {
            let omega = 2.0 * PI * freq / fs;
            let coeff = 2.0 * omega.cos();
            let pc = (midi.rem_euclid(12)) as usize;
            note_coeffs.push((pc, coeff));
        }
    }

    let mut chroma = [0.0_f64; 12];
    let mut windowed = vec![0.0_f64; win_len];

    for frame_idx in 0..num_frames {
        let start = if num_frames == 1 {
            0
        } else {
            (frame_idx * (mono.len() - win_len)) / (num_frames - 1)
        };
        let mut frame_energy = 0.0_f64;
        for i in 0..win_len {
            let v = mono[start + i] * hann[i];
            windowed[i] = v;
            frame_energy += v * v;
        }
        if frame_energy <= 1e-14 {
            continue;
        }

        for &(pc, coeff) in &note_coeffs {
            let mag = goertzel_magnitude(&windowed, coeff);
            chroma[pc] += mag;
        }
    }

    let chroma_sum: f64 = chroma.iter().copied().sum();
    if chroma_sum <= 1e-12 {
        return KeyEstimate {
            pitch_class: 0,
            is_minor: false,
            confidence: 0.0,
        };
    }

    for v in &mut chroma {
        *v /= chroma_sum;
    }

    let mut best_pc = 0_u8;
    let mut best_is_minor = false;
    let mut best_corr = f64::NEG_INFINITY;
    let mut second_corr = f64::NEG_INFINITY;

    for pc in 0..12_usize {
        let mut rotated = [0.0_f64; 12];
        for i in 0..12 {
            rotated[i] = chroma[(pc + i) % 12];
        }
        let corr_major = pearson_correlation(&rotated, &KRUMHANSL_MAJOR);
        update_best(
            pc as u8,
            false,
            corr_major,
            &mut best_pc,
            &mut best_is_minor,
            &mut best_corr,
            &mut second_corr,
        );

        let corr_minor = pearson_correlation(&rotated, &KRUMHANSL_MINOR);
        update_best(
            pc as u8,
            true,
            corr_minor,
            &mut best_pc,
            &mut best_is_minor,
            &mut best_corr,
            &mut second_corr,
        );
    }

    if !best_corr.is_finite() || best_corr <= 0.0 {
        return KeyEstimate {
            pitch_class: 0,
            is_minor: false,
            confidence: 0.0,
        };
    }

    let margin = if second_corr.is_finite() {
        ((best_corr - second_corr) * 2.5).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let confidence = (0.75 * best_corr.clamp(0.0, 1.0) + 0.25 * margin).clamp(0.0, 1.0);

    KeyEstimate {
        pitch_class: best_pc,
        is_minor: best_is_minor,
        confidence: confidence as f32,
    }
}

fn goertzel_magnitude(samples: &[f64], coeff: f64) -> f64 {
    let mut s1 = 0.0_f64;
    let mut s2 = 0.0_f64;
    for &x in samples {
        let s0 = x + coeff * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    let power = (s1 * s1 + s2 * s2 - coeff * s1 * s2).max(0.0);
    power.sqrt()
}

fn pearson_correlation(a: &[f64; 12], b: &[f64; 12]) -> f64 {
    let mean_a = a.iter().copied().sum::<f64>() / 12.0;
    let mean_b = b.iter().copied().sum::<f64>() / 12.0;
    let mut num = 0.0_f64;
    let mut da2 = 0.0_f64;
    let mut db2 = 0.0_f64;
    for i in 0..12 {
        let da = a[i] - mean_a;
        let db = b[i] - mean_b;
        num += da * db;
        da2 += da * da;
        db2 += db * db;
    }
    let denom = (da2 * db2).sqrt();
    if denom <= 1e-12 {
        0.0
    } else {
        (num / denom).clamp(-1.0, 1.0)
    }
}

fn update_best(
    pc: u8,
    is_minor: bool,
    corr: f64,
    best_pc: &mut u8,
    best_is_minor: &mut bool,
    best_corr: &mut f64,
    second_corr: &mut f64,
) {
    if corr > *best_corr {
        *second_corr = *best_corr;
        *best_corr = corr;
        *best_pc = pc;
        *best_is_minor = is_minor;
    } else if corr > *second_corr {
        *second_corr = corr;
    }
}
