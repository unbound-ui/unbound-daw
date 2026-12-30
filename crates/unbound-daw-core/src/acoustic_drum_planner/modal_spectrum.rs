pub const ACDRUM_SPECTRUM_POINTS: usize = 64;
pub const ACDRUM_BESSEL_MODES: [f32; 8] = [1.000, 1.593, 2.136, 2.295, 2.653, 2.917, 3.155, 3.500];

const CYMBAL_MODES: [f32; 8] = [1.000, 1.472, 2.089, 2.761, 3.418, 4.293, 5.184, 6.312];
const MIN_FREQ_HZ: f32 = 30.0;
const MAX_FREQ_HZ: f32 = 16000.0;
const MIN_DB: f32 = -96.0;
const MAX_DB: f32 = 12.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModalSpectrumPoint {
    pub freq_hz: f32,
    pub magnitude_db: f32,
}

#[derive(Debug, Clone, Copy)]
struct ShellMaterialSpec {
    helmholtz_gain: f32,
    base_q: f32,
    hf_tilt_db: f32,
    mode_decay_slope: f32,
}

const SHELL_MATERIALS: [ShellMaterialSpec; 5] = [
    ShellMaterialSpec {
        helmholtz_gain: 0.72,
        base_q: 18.0,
        hf_tilt_db: 0.0,
        mode_decay_slope: 0.32,
    },
    ShellMaterialSpec {
        helmholtz_gain: 0.62,
        base_q: 22.0,
        hf_tilt_db: 1.8,
        mode_decay_slope: 0.24,
    },
    ShellMaterialSpec {
        helmholtz_gain: 0.95,
        base_q: 16.0,
        hf_tilt_db: -2.0,
        mode_decay_slope: 0.42,
    },
    ShellMaterialSpec {
        helmholtz_gain: 0.58,
        base_q: 34.0,
        hf_tilt_db: 4.5,
        mode_decay_slope: 0.12,
    },
    ShellMaterialSpec {
        helmholtz_gain: 0.52,
        base_q: 40.0,
        hf_tilt_db: 6.2,
        mode_decay_slope: 0.08,
    },
];

fn sanitize_f32(value: f32, default: f32, min: f32, max: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        default
    }
}

fn grid_freq_hz(index: usize) -> f32 {
    if index == 0 {
        MIN_FREQ_HZ
    } else if index == ACDRUM_SPECTRUM_POINTS - 1 {
        MAX_FREQ_HZ
    } else {
        let t = index as f32 / (ACDRUM_SPECTRUM_POINTS - 1) as f32;
        MIN_FREQ_HZ * (MAX_FREQ_HZ / MIN_FREQ_HZ).powf(t)
    }
}

fn lorentzian_power(freq_hz: f32, center_hz: f32, q: f32) -> f32 {
    let ratio = (freq_hz / center_hz) - (center_hz / freq_hz);
    let denom = 1.0 + (q * ratio).powi(2);
    1.0 / denom.max(1.0)
}

pub fn evaluate_drum_modal_spectrum_64(
    tuning_hz: f32,
    shell_material_index: u8,
    damping: f32,
    strike_radius: f32,
    is_cymbal: bool,
) -> [ModalSpectrumPoint; ACDRUM_SPECTRUM_POINTS] {
    let clean_tuning = sanitize_f32(tuning_hz, 120.0, 30.0, 2000.0);
    let clean_damping = sanitize_f32(damping, 0.35, 0.0, 1.0);
    let clean_radius = sanitize_f32(strike_radius, 0.25, 0.0, 1.0);
    let mat = SHELL_MATERIALS[usize::from(shell_material_index.min(4))];

    let mut points = [ModalSpectrumPoint {
        freq_hz: MIN_FREQ_HZ,
        magnitude_db: MIN_DB,
    }; ACDRUM_SPECTRUM_POINTS];

    for (idx, point) in points.iter_mut().enumerate() {
        let freq = grid_freq_hz(idx);
        let mut energy = 1.0e-5_f32;

        if is_cymbal {
            for (k, &mode_ratio) in CYMBAL_MODES.iter().enumerate() {
                let k_f = k as f32;
                let mode_freq = clean_tuning * mode_ratio;
                let strike_weight = if k == 0 {
                    0.95 - 0.35 * clean_radius
                } else {
                    0.45 + 0.70 * clean_radius * (0.4 + 0.1 * k_f)
                };
                let decay_weight = (-0.09 * k_f).exp();
                let mode_q = (30.0 * (1.20 - 0.70 * clean_damping) / (1.0 + 0.05 * k_f)).max(3.0);
                let amp = strike_weight * decay_weight;
                energy += amp * amp * lorentzian_power(freq, mode_freq, mode_q);
            }

            let shimmer_norm = ((freq / 3200.0).log2() * 0.5).clamp(-1.0, 1.5);
            let db_raw =
                10.0 * energy.max(1.0e-9).log10() + 3.2 * shimmer_norm + 0.35 * mat.hf_tilt_db;
            point.freq_hz = freq;
            point.magnitude_db = if db_raw.is_finite() {
                db_raw.clamp(MIN_DB, MAX_DB)
            } else {
                MIN_DB
            };
        } else {
            for (k, &mode_ratio) in ACDRUM_BESSEL_MODES.iter().enumerate() {
                let k_f = k as f32;
                let mode_order_norm = k_f / 7.0;
                let mode_freq = clean_tuning * mode_ratio;
                let strike_weight = match k {
                    0 => 1.35 - 0.65 * clean_radius,
                    1 => 0.35 + 0.65 * clean_radius,
                    _ => (0.06 + 1.15 * clean_radius.powf(1.3)) * (0.65 + 0.55 * mode_order_norm),
                };
                let mat_weight = (-mat.mode_decay_slope * k_f).exp();
                let mode_q =
                    (mat.base_q * (1.25 - 0.78 * clean_damping) / (1.0 + 0.08 * k_f)).max(2.0);
                let amp = strike_weight * mat_weight;
                energy += amp * amp * lorentzian_power(freq, mode_freq, mode_q);
            }

            let helmholtz_freq = clean_tuning * 0.78;
            let helmholtz_q = (5.5 * (1.15 - 0.45 * clean_damping)).max(1.5);
            energy += mat.helmholtz_gain
                * mat.helmholtz_gain
                * lorentzian_power(freq, helmholtz_freq, helmholtz_q);

            let tilt_octaves = (freq / 1000.0).log2().clamp(-2.0, 2.0);
            let tilt_db = mat.hf_tilt_db * (0.25 * tilt_octaves);
            let db_raw = 10.0 * energy.max(1.0e-9).log10() + tilt_db;
            point.freq_hz = freq;
            point.magnitude_db = if db_raw.is_finite() {
                db_raw.clamp(MIN_DB, MAX_DB)
            } else {
                MIN_DB
            };
        }
    }

    points
}
