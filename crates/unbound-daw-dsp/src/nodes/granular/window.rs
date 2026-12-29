use std::f64::consts::{PI, TAU};

use super::params::GranularWindowKind;

const TUKEY_ALPHA: f64 = 0.4;
const GAUSSIAN_SIGMA: f64 = 0.22;

#[inline]
pub fn evaluate_window(kind: GranularWindowKind, phase: f64) -> f64 {
    if !phase.is_finite() || phase <= 0.0 || phase >= 1.0 {
        return 0.0;
    }
    match kind {
        GranularWindowKind::Hann => 0.5 * (1.0 - (TAU * phase).cos()),
        GranularWindowKind::Tukey => {
            let half_alpha = 0.5 * TUKEY_ALPHA;
            if phase < half_alpha {
                0.5 * (1.0 - (PI * phase / half_alpha).cos())
            } else if phase > 1.0 - half_alpha {
                0.5 * (1.0 - (PI * (1.0 - phase) / half_alpha).cos())
            } else {
                1.0
            }
        }
        GranularWindowKind::Gaussian => {
            let centered = (phase - 0.5) / GAUSSIAN_SIGMA;
            let raw = (-0.5 * centered * centered).exp();
            let edge_arg = 0.5 / GAUSSIAN_SIGMA;
            let edge = (-0.5 * edge_arg * edge_arg).exp();
            ((raw - edge) / (1.0 - edge)).clamp(0.0, 1.0)
        }
        GranularWindowKind::Triangle => (1.0 - (2.0 * phase - 1.0).abs()).clamp(0.0, 1.0),
    }
}

#[inline]
pub const fn window_rms_energy(kind: GranularWindowKind) -> f64 {
    match kind {
        GranularWindowKind::Hann => 0.612_372_435_695_794_5,
        GranularWindowKind::Tukey => 0.866_025_403_784_438_6,
        GranularWindowKind::Gaussian => 0.594_603_557_501_360_5,
        GranularWindowKind::Triangle => 0.577_350_269_189_625_7,
    }
}

#[inline]
pub fn density_compensation_gain(
    density_hz: f64,
    grain_size_ms: f64,
    window: GranularWindowKind,
) -> f64 {
    let overlap = (density_hz.max(0.5) * grain_size_ms.max(5.0) * 0.001).max(1.0);
    let rms = window_rms_energy(window);
    let raw = 0.65 / (overlap.sqrt() * rms);
    raw.clamp(0.06, 1.25)
}
