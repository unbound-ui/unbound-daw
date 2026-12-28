use std::f64::consts::TAU;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use unbound_daw_core::timebase::SampleRate;

use crate::{DeterministicRng, RenderSeed};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WhiteboxDrumKind {
    Kick,
    Snare,
    ClosedHat,
    OpenHat,
    Clap,
    LowTom,
    MidTom,
    HighTom,
    Rim,
    Ride,
}

impl WhiteboxDrumKind {
    pub const fn salt(self) -> u64 {
        match self {
            Self::Kick => 0x51A0_0001,
            Self::Snare => 0x51A0_0002,
            Self::ClosedHat => 0x51A0_0003,
            Self::OpenHat => 0x51A0_0004,
            Self::Clap => 0x51A0_0005,
            Self::LowTom => 0x51A0_0006,
            Self::MidTom => 0x51A0_0007,
            Self::HighTom => 0x51A0_0008,
            Self::Rim => 0x51A0_0009,
            Self::Ride => 0x51A0_000A,
        }
    }
}

pub fn render_whitebox_percussion(
    kind: WhiteboxDrumKind,
    duration_ms: f64,
    sample_rate: SampleRate,
    seed: RenderSeed,
    slot_salt: u64,
) -> (Arc<[f32]>, Arc<[f32]>) {
    let sr = f64::from(sample_rate.get());
    let total_frames = ((duration_ms * 0.001 * sr).round() as usize).max(16);
    let mut left = Vec::with_capacity(total_frames);
    let mut right = Vec::with_capacity(total_frames);
    let mut rng = DeterministicRng::derive(seed, kind.salt() ^ slot_salt);

    let mut phase_a = 0.0_f64;
    let mut phase_b = 0.0_f64;
    let mut phase_c = 0.0_f64;
    let mut hp_prev_in = 0.0_f64;
    let mut hp_prev_out = 0.0_f64;
    let mut lp_state = 0.0_f64;

    let fade_in_frames = (total_frames / 64).clamp(1, 16);
    let fade_out_frames = (total_frames / 16).clamp(8, 128);

    for i in 0..total_frames {
        let t = (i as f64) / sr;
        let noise = rng.next_f64_bipolar();
        let hp_noise = 0.88 * (hp_prev_out + noise - hp_prev_in);
        hp_prev_in = noise;
        hp_prev_out = hp_noise;

        let (mut l, mut r) = match kind {
            WhiteboxDrumKind::Kick => {
                let pitch_hz = 48.0 + 135.0 * (-t / 0.022).exp();
                phase_a = (phase_a + TAU * pitch_hz / sr) % TAU;
                let body = phase_a.sin() * (-t / 0.19).exp();
                let click = noise * (-t / 0.003).exp() * 0.30;
                let s = (body * 0.85 + click).tanh() * 0.85;
                (s, s)
            }
            WhiteboxDrumKind::Snare => {
                let body_hz = 185.0 + 45.0 * (-t / 0.015).exp();
                phase_a = (phase_a + TAU * body_hz / sr) % TAU;
                let body = phase_a.sin() * (-t / 0.075).exp() * 0.55;
                let wires = hp_noise * (-t / 0.12).exp() * 0.65;
                let l_val = (body + wires * 0.95).clamp(-0.95, 0.95) * 0.8;
                let r_val = (body + wires * 1.05).clamp(-0.95, 0.95) * 0.8;
                (l_val, r_val)
            }
            WhiteboxDrumKind::ClosedHat => {
                let metal = metallic_partials(sr, &mut phase_a, &mut phase_b, &mut phase_c, 1.0);
                let env = (-t / 0.032).exp();
                let s = (metal * 0.45 + hp_noise * 0.55) * env * 0.65;
                (s, s * 0.96)
            }
            WhiteboxDrumKind::OpenHat => {
                let metal = metallic_partials(sr, &mut phase_a, &mut phase_b, &mut phase_c, 1.04);
                let env = (-t / 0.28).exp();
                let l_val = (metal * 0.45 + hp_noise * 0.55) * env * 0.62;
                let r_val = (metal * 0.50 + hp_noise * 0.50) * env * 0.62;
                (l_val, r_val)
            }
            WhiteboxDrumKind::Clap => {
                let burst_a = (-((t - 0.000).max(0.0)) / 0.009).exp();
                let burst_b = if t >= 0.011 {
                    (-((t - 0.011) / 0.009)).exp()
                } else {
                    0.0
                };
                let burst_c = if t >= 0.023 {
                    (-((t - 0.023) / 0.010)).exp()
                } else {
                    0.0
                };
                let tail = if t >= 0.032 {
                    (-((t - 0.032) / 0.11)).exp() * 0.75
                } else {
                    0.0
                };
                lp_state += 0.35 * (hp_noise - lp_state);
                let env = (burst_a + burst_b * 0.9 + burst_c * 0.85 + tail).min(1.5);
                let s = lp_state * env * 0.55;
                (s, s * 0.98)
            }
            WhiteboxDrumKind::LowTom => {
                let pitch_hz = 88.0 + 48.0 * (-t / 0.032).exp();
                phase_a = (phase_a + TAU * pitch_hz / sr) % TAU;
                let s = (phase_a.sin() * (-t / 0.22).exp() * 0.82
                    + noise * (-t / 0.005).exp() * 0.18)
                    * 0.85;
                (s, s)
            }
            WhiteboxDrumKind::MidTom => {
                let pitch_hz = 132.0 + 62.0 * (-t / 0.028).exp();
                phase_a = (phase_a + TAU * pitch_hz / sr) % TAU;
                let s = (phase_a.sin() * (-t / 0.18).exp() * 0.82
                    + noise * (-t / 0.005).exp() * 0.18)
                    * 0.85;
                (s, s)
            }
            WhiteboxDrumKind::HighTom => {
                let pitch_hz = 192.0 + 75.0 * (-t / 0.024).exp();
                phase_a = (phase_a + TAU * pitch_hz / sr) % TAU;
                let s = (phase_a.sin() * (-t / 0.14).exp() * 0.82
                    + noise * (-t / 0.004).exp() * 0.18)
                    * 0.85;
                (s, s)
            }
            WhiteboxDrumKind::Rim => {
                phase_a = (phase_a + TAU * 780.0 / sr) % TAU;
                phase_b = (phase_b + TAU * 1_640.0 / sr) % TAU;
                let env = (-t / 0.018).exp();
                let s = (phase_a.sin() * 0.6 + phase_b.sin() * 0.4 + hp_noise * 0.2) * env * 0.75;
                (s, s)
            }
            WhiteboxDrumKind::Ride => {
                let metal = metallic_partials(sr, &mut phase_a, &mut phase_b, &mut phase_c, 1.32);
                let ping = (phase_a * 2.1).sin() * (-t / 0.045).exp() * 0.35;
                let body = (metal * 0.6 + hp_noise * 0.25) * (-t / 0.45).exp();
                let l_val = (ping + body) * 0.6;
                let r_val = (ping * 0.94 + body * 1.03) * 0.6;
                (l_val, r_val)
            }
        };

        if i < fade_in_frames {
            let g = (i as f64) / (fade_in_frames as f64);
            l *= g;
            r *= g;
        }
        let rem = total_frames.saturating_sub(1 + i);
        if rem < fade_out_frames {
            let g = (rem as f64) / (fade_out_frames as f64);
            l *= g;
            r *= g;
        }

        left.push(l.clamp(-0.98, 0.98) as f32);
        right.push(r.clamp(-0.98, 0.98) as f32);
    }

    remove_dc_offset(&mut left);
    remove_dc_offset(&mut right);

    (Arc::from(left), Arc::from(right))
}

fn metallic_partials(
    sr: f64,
    phase_a: &mut f64,
    phase_b: &mut f64,
    phase_c: &mut f64,
    scale: f64,
) -> f64 {
    *phase_a = (*phase_a + TAU * (305.0 * scale) / sr) % TAU;
    *phase_b = (*phase_b + TAU * (442.0 * scale) / sr) % TAU;
    *phase_c = (*phase_c + TAU * (587.0 * scale) / sr) % TAU;
    let a = phase_a.sin().signum();
    let b = phase_b.sin().signum();
    let c = phase_c.sin().signum();
    let d = (*phase_a * 1.73).sin().signum();
    let e = (*phase_b * 2.11).sin().signum();
    let f = (*phase_c * 2.47).sin().signum();
    (a + b + c + d + e + f) / 6.0
}

fn remove_dc_offset(samples: &mut [f32]) {
    if samples.is_empty() {
        return;
    }
    let mean = samples.iter().map(|&s| f64::from(s)).sum::<f64>() / (samples.len() as f64);
    if mean.abs() <= 1e-9 {
        return;
    }
    for s in samples {
        *s = (f64::from(*s) - mean).clamp(-0.98, 0.98) as f32;
    }
}
