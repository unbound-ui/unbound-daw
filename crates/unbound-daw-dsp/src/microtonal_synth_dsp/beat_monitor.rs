use super::config::MAX_MICROTONAL_VOICES;

const MAX_SIMPLE_RATIO_INT: u32 = 8;
const PURITY_BEAT_SCALE_HZ: f64 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VoicePullTelemetry {
    pub active: bool,
    pub midi_key: u8,
    pub base_freq_hz: f64,
    pub pulled_freq_hz: f64,
    pub adaptive_offset_cents: f32,
}

impl Default for VoicePullTelemetry {
    fn default() -> Self {
        Self {
            active: false,
            midi_key: 0,
            base_freq_hz: 0.0,
            pulled_freq_hz: 0.0,
            adaptive_offset_cents: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeatMonitorSnapshot {
    pub active_voice_count: u8,
    pub max_beat_freq_hz: f32,
    pub mean_purity_score: f32,
    pub worst_pair_keys: (u8, u8),
    pub voices: [VoicePullTelemetry; MAX_MICROTONAL_VOICES],
}

impl Default for BeatMonitorSnapshot {
    fn default() -> Self {
        Self {
            active_voice_count: 0,
            max_beat_freq_hz: 0.0,
            mean_purity_score: 1.0,
            worst_pair_keys: (0, 0),
            voices: [VoicePullTelemetry::default(); MAX_MICROTONAL_VOICES],
        }
    }
}

const fn gcd_u32(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let rem = a % b;
        a = b;
        b = rem;
    }
    a
}

pub fn nearest_simple_ratio(freq_a: f64, freq_b: f64) -> (u32, u32, f64) {
    if !freq_a.is_finite() || !freq_b.is_finite() || freq_a <= 0.0 || freq_b <= 0.0 {
        return (1, 1, 0.0);
    }

    let mut fa = freq_a;
    let mut fb = freq_b;
    while fa > fb * (MAX_SIMPLE_RATIO_INT as f64) {
        fa *= 0.5;
    }
    while fb > fa * (MAX_SIMPLE_RATIO_INT as f64) {
        fb *= 0.5;
    }

    let target_log = (fa / fb).ln();
    let mut best_p = 1u32;
    let mut best_q = 1u32;
    let mut best_err = f64::INFINITY;

    let mut p = 1u32;
    while p <= MAX_SIMPLE_RATIO_INT {
        let mut q = 1u32;
        while q <= MAX_SIMPLE_RATIO_INT {
            if gcd_u32(p, q) == 1 {
                let ratio_log = (f64::from(p) / f64::from(q)).ln();
                let err = (target_log - ratio_log).abs();
                if err < best_err {
                    best_err = err;
                    best_p = p;
                    best_q = q;
                }
            }
            q += 1;
        }
        p += 1;
    }

    let beat_hz = (f64::from(best_q) * fa - f64::from(best_p) * fb).abs();
    (best_p, best_q, beat_hz)
}

pub fn pair_beat_freq_hz(freq_a: f64, freq_b: f64) -> f64 {
    let (_, _, beat_hz) = nearest_simple_ratio(freq_a, freq_b);
    beat_hz
}

pub fn evaluate_beat_monitor(
    voices: &[VoicePullTelemetry; MAX_MICROTONAL_VOICES],
) -> BeatMonitorSnapshot {
    let mut active_count = 0u8;
    let mut i = 0usize;
    while i < MAX_MICROTONAL_VOICES {
        if voices[i].active {
            active_count = active_count.saturating_add(1);
        }
        i += 1;
    }

    let mut max_beat = 0.0_f64;
    let mut worst_pair = (0u8, 0u8);
    let mut purity_sum = 0.0_f64;
    let mut pair_count = 0u32;

    i = 0;
    while i < MAX_MICROTONAL_VOICES {
        if voices[i].active && voices[i].pulled_freq_hz > 0.0 {
            let mut j = i + 1;
            while j < MAX_MICROTONAL_VOICES {
                if voices[j].active && voices[j].pulled_freq_hz > 0.0 {
                    let beat =
                        pair_beat_freq_hz(voices[i].pulled_freq_hz, voices[j].pulled_freq_hz);
                    let purity = 1.0 / (1.0 + beat / PURITY_BEAT_SCALE_HZ);
                    purity_sum += purity;
                    pair_count += 1;
                    if pair_count == 1 || beat > max_beat {
                        max_beat = beat;
                        let ka = voices[i].midi_key;
                        let kb = voices[j].midi_key;
                        worst_pair = if ka <= kb { (ka, kb) } else { (kb, ka) };
                    }
                }
                j += 1;
            }
        }
        i += 1;
    }

    let mean_purity = if pair_count > 0 {
        (purity_sum / f64::from(pair_count)).clamp(0.0, 1.0)
    } else {
        1.0
    };

    BeatMonitorSnapshot {
        active_voice_count: active_count,
        max_beat_freq_hz: max_beat as f32,
        mean_purity_score: mean_purity as f32,
        worst_pair_keys: worst_pair,
        voices: *voices,
    }
}
