use std::f64::consts::FRAC_PI_2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WarpMode {
    None,
    BendPlus,
    BendMinus,
    Asym,
    Fold,
    HardSync,
}

impl WarpMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::BendPlus => "bend_plus",
            Self::BendMinus => "bend_minus",
            Self::Asym => "asym",
            Self::Fold => "fold",
            Self::HardSync => "hard_sync",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "none" => Some(Self::None),
            "bend_plus" => Some(Self::BendPlus),
            "bend_minus" => Some(Self::BendMinus),
            "asym" => Some(Self::Asym),
            "fold" => Some(Self::Fold),
            "hard_sync" => Some(Self::HardSync),
            _ => None,
        }
    }
}

#[inline]
pub fn warp_phase_and_freq_scale(phase: f64, mode: WarpMode, amount: f64) -> (f64, f64, f64) {
    let p = phase.rem_euclid(1.0);
    let amt = amount.clamp(0.0, 1.0);
    match mode {
        WarpMode::None => (p, 1.0, 1.0),
        WarpMode::BendPlus => {
            let exp = 1.0 + amt * 2.5;
            let warped = p.powf(exp);
            (warped, exp, 1.0)
        }
        WarpMode::BendMinus => {
            let exp = 1.0 / (1.0 + amt * 2.5);
            let warped = 1.0 - (1.0 - p).powf(1.0 / exp);
            (warped.clamp(0.0, 1.0 - 1e-12), 1.0 / exp, 1.0)
        }
        WarpMode::Asym => {
            let split = 0.5 - 0.36 * amt;
            let warped = if p < split {
                0.5 * (p / split)
            } else {
                0.5 + 0.5 * ((p - split) / (1.0 - split))
            };
            let slope_max = (0.5 / split).max(0.5 / (1.0 - split));
            (warped.rem_euclid(1.0), slope_max, 1.0)
        }
        WarpMode::Fold => (p, 1.0 + 2.0 * amt, 1.0),
        WarpMode::HardSync => {
            let ratio = 1.0 + amt * 5.0;
            let synced = (p * ratio).rem_euclid(1.0);
            let window = if p > 0.985 {
                ((1.0 - p) / 0.015).clamp(0.0, 1.0)
            } else if p < 0.015 {
                (p / 0.015).clamp(0.0, 1.0)
            } else {
                1.0
            };
            (synced, ratio, window)
        }
    }
}

#[inline]
pub fn apply_post_warp_shaping(sample: f64, mode: WarpMode, amount: f64) -> f64 {
    let amt = amount.clamp(0.0, 1.0);
    if mode == WarpMode::Fold && amt > 1e-6 {
        let gain = 1.0 + amt * 3.0;
        (sample * gain * FRAC_PI_2).sin()
    } else {
        sample
    }
}

#[inline]
pub fn apply_phase_fm(phase: f64, mod_signal: f64, fm_amount: f64) -> (f64, f64) {
    let safe_mod = if mod_signal.is_finite() {
        mod_signal.clamp(-2.0, 2.0)
    } else {
        0.0
    };
    let safe_amt = fm_amount.clamp(0.0, 1.0);
    let mod_index = safe_amt * 0.45;
    let modulated = (phase + safe_mod * mod_index).rem_euclid(1.0);
    let freq_scale = 1.0 + safe_amt * 3.0;
    (modulated, freq_scale)
}
