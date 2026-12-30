use super::config::{AdaptiveJustConfig, AdaptiveJustMode, MAX_MICROTONAL_VOICES};

const MAX_INTERVAL_CAPTURE_CENTS: f64 = 45.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HermodeVoiceInput {
    pub active: bool,
    pub releasing: bool,
    pub midi_key: u8,
    pub base_freq_hz: f64,
    pub current_offset_cents: f64,
}

impl Default for HermodeVoiceInput {
    fn default() -> Self {
        Self {
            active: false,
            releasing: false,
            midi_key: 0,
            base_freq_hz: 440.0,
            current_offset_cents: 0.0,
        }
    }
}

pub fn target_interval_offset_cents(mode: AdaptiveJustMode, semitone_mod_12: u8) -> Option<f64> {
    let ratio = match (mode, semitone_mod_12) {
        (AdaptiveJustMode::Off, _) => return None,
        (
            AdaptiveJustMode::ClassicTriads
            | AdaptiveJustMode::FullFiveLimit
            | AdaptiveJustMode::SevenLimitNatural,
            3,
        ) => 6.0_f64 / 5.0_f64,
        (
            AdaptiveJustMode::ClassicTriads
            | AdaptiveJustMode::FullFiveLimit
            | AdaptiveJustMode::SevenLimitNatural,
            4,
        ) => 5.0_f64 / 4.0_f64,
        (
            AdaptiveJustMode::ClassicTriads
            | AdaptiveJustMode::FullFiveLimit
            | AdaptiveJustMode::SevenLimitNatural,
            7,
        ) => 3.0_f64 / 2.0_f64,
        (AdaptiveJustMode::FullFiveLimit | AdaptiveJustMode::SevenLimitNatural, 5) => {
            4.0_f64 / 3.0_f64
        }
        (AdaptiveJustMode::FullFiveLimit | AdaptiveJustMode::SevenLimitNatural, 8) => {
            8.0_f64 / 5.0_f64
        }
        (AdaptiveJustMode::FullFiveLimit | AdaptiveJustMode::SevenLimitNatural, 9) => {
            5.0_f64 / 3.0_f64
        }
        (AdaptiveJustMode::SevenLimitNatural, 10) => 7.0_f64 / 4.0_f64,
        _ => return None,
    };
    Some(1200.0 * ratio.log2() - 100.0 * f64::from(semitone_mod_12))
}

fn cents_in_octave(freq_a: f64, freq_b: f64) -> Option<(u8, f64, f64)> {
    if !freq_a.is_finite() || !freq_b.is_finite() || freq_a <= 0.0 || freq_b <= 0.0 {
        return None;
    }
    let raw_cents = 1200.0 * (freq_b / freq_a).log2();
    let wrapped = raw_cents.rem_euclid(1200.0);
    let rounded_semi = (wrapped / 100.0).round() as i32;
    let semitone = rounded_semi.rem_euclid(12) as u8;
    let mut err = wrapped - (rounded_semi as f64) * 100.0;
    if err > 600.0 {
        err -= 1200.0;
    } else if err < -600.0 {
        err += 1200.0;
    }
    Some((semitone, wrapped, err))
}

fn select_root_index(
    voices: &[HermodeVoiceInput; MAX_MICROTONAL_VOICES],
    participating: &[bool; MAX_MICROTONAL_VOICES],
    mode: AdaptiveJustMode,
) -> Option<usize> {
    let mut best_idx: Option<usize> = None;
    let mut best_score: i32 = -1;
    let mut best_freq: f64 = f64::INFINITY;

    let mut i = 0usize;
    while i < MAX_MICROTONAL_VOICES {
        if participating[i] {
            let mut score = 0i32;
            let mut j = 0usize;
            while j < MAX_MICROTONAL_VOICES {
                if i != j
                    && participating[j]
                    && let Some((semi, _, err)) =
                        cents_in_octave(voices[i].base_freq_hz, voices[j].base_freq_hz)
                    && err.abs() <= MAX_INTERVAL_CAPTURE_CENTS
                {
                    score += match semi {
                        7 => 4,
                        4 | 3 => 3,
                        10 if mode == AdaptiveJustMode::SevenLimitNatural => 1,
                        _ => 0,
                    };
                }
                j += 1;
            }
            let freq = voices[i].base_freq_hz;
            let better = match best_idx {
                None => true,
                Some(_) => score > best_score || (score == best_score && freq < best_freq - 1e-9),
            };
            if better {
                best_idx = Some(i);
                best_score = score;
                best_freq = freq;
            }
        }
        i += 1;
    }
    best_idx
}

pub fn compute_hermode_offsets_cents(
    voices: &[HermodeVoiceInput; MAX_MICROTONAL_VOICES],
    config: AdaptiveJustConfig,
) -> [f64; MAX_MICROTONAL_VOICES] {
    let mut offsets = [0.0_f64; MAX_MICROTONAL_VOICES];
    let cfg = config.sanitized();
    if cfg.mode == AdaptiveJustMode::Off || cfg.depth <= 0.0 {
        return offsets;
    }

    let mut participating = [false; MAX_MICROTONAL_VOICES];
    let mut held_count = 0usize;
    let mut i = 0usize;
    while i < MAX_MICROTONAL_VOICES {
        if voices[i].active && !voices[i].releasing {
            participating[i] = true;
            held_count += 1;
        }
        i += 1;
    }

    if held_count < 2 {
        let mut active_count = 0usize;
        i = 0;
        while i < MAX_MICROTONAL_VOICES {
            participating[i] = voices[i].active;
            if voices[i].active {
                active_count += 1;
            }
            i += 1;
        }
        if active_count < 2 {
            return offsets;
        }
    }

    let root_idx = match select_root_index(voices, &participating, cfg.mode) {
        Some(idx) => idx,
        None => return offsets,
    };

    let drift_limit = f64::from(cfg.anchor_root_hz_drift_limit_cents);
    let root_anchor = if voices[root_idx].current_offset_cents.is_finite() {
        voices[root_idx]
            .current_offset_cents
            .clamp(-drift_limit, drift_limit)
    } else {
        0.0
    };
    let root_freq = voices[root_idx].base_freq_hz;
    let depth = f64::from(cfg.depth);

    offsets[root_idx] = root_anchor;

    i = 0;
    while i < MAX_MICROTONAL_VOICES {
        if participating[i]
            && i != root_idx
            && let Some((semi, _, err)) = cents_in_octave(root_freq, voices[i].base_freq_hz)
        {
            if err.abs() <= MAX_INTERVAL_CAPTURE_CENTS {
                if semi == 0 {
                    offsets[i] = root_anchor - err * depth;
                } else if let Some(target_delta) = target_interval_offset_cents(cfg.mode, semi) {
                    let raw_delta = target_delta - err;
                    offsets[i] = root_anchor + raw_delta * depth;
                } else {
                    offsets[i] = root_anchor;
                }
            } else {
                offsets[i] = root_anchor;
            }
        }
        i += 1;
    }

    offsets
}
