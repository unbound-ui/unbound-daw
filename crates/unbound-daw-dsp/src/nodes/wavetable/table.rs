use std::f64::consts::{PI, TAU};
use std::sync::{Arc, OnceLock};

pub const WAVETABLE_FRAME_LEN: usize = 2048;
pub const WAVETABLE_FRAMES_PER_BANK: usize = 8;
pub const WAVETABLE_MIP_LEVELS: usize = 10;

const MIP_MAX_HARMONICS: [usize; WAVETABLE_MIP_LEVELS] = [512, 256, 128, 64, 32, 16, 8, 4, 2, 1];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WavetableBankKind {
    BasicAnalog,
    PwmSync,
    Formant,
    DigitalBell,
    HarmonicSeries,
}

impl WavetableBankKind {
    pub const ALL: [Self; 5] = [
        Self::BasicAnalog,
        Self::PwmSync,
        Self::Formant,
        Self::DigitalBell,
        Self::HarmonicSeries,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::BasicAnalog => 0,
            Self::PwmSync => 1,
            Self::Formant => 2,
            Self::DigitalBell => 3,
            Self::HarmonicSeries => 4,
        }
    }

    pub const fn from_index(index: usize) -> Self {
        match index {
            0 => Self::BasicAnalog,
            1 => Self::PwmSync,
            2 => Self::Formant,
            3 => Self::DigitalBell,
            _ => Self::HarmonicSeries,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::BasicAnalog => "basic_analog",
            Self::PwmSync => "pwm_sync",
            Self::Formant => "formant",
            Self::DigitalBell => "digital_bell",
            Self::HarmonicSeries => "harmonic_series",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "basic_analog" => Some(Self::BasicAnalog),
            "pwm_sync" => Some(Self::PwmSync),
            "formant" => Some(Self::Formant),
            "digital_bell" => Some(Self::DigitalBell),
            "harmonic_series" => Some(Self::HarmonicSeries),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct WavetableMipFrame {
    mips: Vec<Vec<f64>>,
}

impl WavetableMipFrame {
    pub fn from_harmonics(cos_coeffs: &[f64], sin_coeffs: &[f64]) -> Self {
        let max_k = cos_coeffs.len().max(sin_coeffs.len());
        let mut mips = Vec::with_capacity(WAVETABLE_MIP_LEVELS);
        for &harmonic_cap in &MIP_MAX_HARMONICS {
            let cap = harmonic_cap.min(max_k);
            let mut active_cos = Vec::with_capacity(cap);
            let mut active_sin = Vec::with_capacity(cap);
            for h in 1..=cap {
                let c = cos_coeffs.get(h - 1).copied().unwrap_or(0.0);
                let s = sin_coeffs.get(h - 1).copied().unwrap_or(0.0);
                let sigma = if cap > 4 {
                    let x = PI * (h as f64) / ((cap + 1) as f64);
                    if x.abs() < 1e-12 { 1.0 } else { x.sin() / x }
                } else {
                    1.0
                };
                active_cos.push(sigma * c);
                active_sin.push(sigma * s);
            }
            let mut table = vec![0.0_f64; WAVETABLE_FRAME_LEN + 1];
            for (i, slot) in table.iter_mut().take(WAVETABLE_FRAME_LEN).enumerate() {
                let theta = TAU * (i as f64) / (WAVETABLE_FRAME_LEN as f64);
                let cos_step = theta.cos();
                let sin_step = theta.sin();
                let mut cos_h = cos_step;
                let mut sin_h = sin_step;
                let mut sum = 0.0;
                for h in 0..cap {
                    let c = active_cos[h];
                    let s = active_sin[h];
                    if c != 0.0 || s != 0.0 {
                        sum += c * cos_h + s * sin_h;
                    }
                    let next_cos = cos_h * cos_step - sin_h * sin_step;
                    let next_sin = sin_h * cos_step + cos_h * sin_step;
                    cos_h = next_cos;
                    sin_h = next_sin;
                }
                *slot = sum;
            }
            let mean =
                table[..WAVETABLE_FRAME_LEN].iter().sum::<f64>() / (WAVETABLE_FRAME_LEN as f64);
            let mut peak = 0.0_f64;
            for v in &mut table[..WAVETABLE_FRAME_LEN] {
                *v -= mean;
                peak = peak.max(v.abs());
            }
            if peak > 1e-9 {
                let scale = 0.98 / peak;
                for v in &mut table[..WAVETABLE_FRAME_LEN] {
                    *v *= scale;
                }
            }
            table[WAVETABLE_FRAME_LEN] = table[0];
            mips.push(table);
        }
        Self { mips }
    }

    #[inline]
    pub fn sample_mip(&self, mip_level: usize, phase: f64) -> f64 {
        let clamped_level = mip_level.min(WAVETABLE_MIP_LEVELS - 1);
        let table = &self.mips[clamped_level];
        let wrapped = phase.rem_euclid(1.0);
        let pos = wrapped * (WAVETABLE_FRAME_LEN as f64);
        let idx = (pos as usize) & (WAVETABLE_FRAME_LEN - 1);
        let frac = pos - (idx as f64);
        let s0 = table[idx];
        let s1 = table[idx + 1];
        s0 + (s1 - s0) * frac
    }

    #[inline]
    pub fn sample_bandlimited(
        &self,
        phase: f64,
        effective_freq_hz: f64,
        sample_rate_hz: f64,
    ) -> f64 {
        let (mip_lo, mip_hi, blend) = select_mip_levels(effective_freq_hz, sample_rate_hz);
        if blend <= 1e-6 || mip_lo == mip_hi {
            self.sample_mip(mip_lo, phase)
        } else {
            let a = self.sample_mip(mip_lo, phase);
            let b = self.sample_mip(mip_hi, phase);
            a + (b - a) * blend
        }
    }

    pub fn base_table(&self) -> &[f64] {
        &self.mips[0][..WAVETABLE_FRAME_LEN]
    }
}

#[inline]
pub fn select_mip_levels(effective_freq_hz: f64, sample_rate_hz: f64) -> (usize, usize, f64) {
    let safe_sr = sample_rate_hz.max(8_000.0);
    let safe_freq = effective_freq_hz.abs().max(1.0);
    let nyquist_margin = safe_sr * 0.45;
    let max_safe_harmonic = (nyquist_margin / safe_freq).max(1.0);
    let max_base = MIP_MAX_HARMONICS[0] as f64;
    if max_safe_harmonic >= max_base {
        return (0, 0, 0.0);
    }
    let continuous_level = (max_base / max_safe_harmonic)
        .log2()
        .clamp(0.0, (WAVETABLE_MIP_LEVELS - 1) as f64);
    let lo = (continuous_level.ceil() as usize).min(WAVETABLE_MIP_LEVELS - 1);
    let hi = (lo + 1).min(WAVETABLE_MIP_LEVELS - 1);
    let frac = (continuous_level - continuous_level.floor()).clamp(0.0, 1.0);
    if lo == 0 { (0, 1, frac) } else { (lo, hi, 0.0) }
}

#[derive(Debug, Clone)]
pub struct WavetableBank {
    kind: WavetableBankKind,
    frames: Vec<WavetableMipFrame>,
}

impl WavetableBank {
    pub fn build(kind: WavetableBankKind) -> Self {
        let mut frames = Vec::with_capacity(WAVETABLE_FRAMES_PER_BANK);
        for frame_idx in 0..WAVETABLE_FRAMES_PER_BANK {
            let (cos_c, sin_c) = synthesize_bank_harmonics(kind, frame_idx);
            frames.push(WavetableMipFrame::from_harmonics(&cos_c, &sin_c));
        }
        Self { kind, frames }
    }

    pub const fn kind(&self) -> WavetableBankKind {
        self.kind
    }

    pub fn frame_count(&self) -> usize {
        self.frames.len()
    }

    #[inline]
    pub fn sample(
        &self,
        morph: f64,
        phase: f64,
        effective_freq_hz: f64,
        sample_rate_hz: f64,
    ) -> f64 {
        let max_idx = self.frames.len().saturating_sub(1);
        let scaled = morph.clamp(0.0, 1.0) * (max_idx as f64);
        let idx_a = (scaled.floor() as usize).min(max_idx);
        let idx_b = (idx_a + 1).min(max_idx);
        let frac = (scaled - (idx_a as f64)).clamp(0.0, 1.0);
        let sample_a =
            self.frames[idx_a].sample_bandlimited(phase, effective_freq_hz, sample_rate_hz);
        if frac <= 1e-6 || idx_a == idx_b {
            sample_a
        } else {
            let sample_b =
                self.frames[idx_b].sample_bandlimited(phase, effective_freq_hz, sample_rate_hz);
            sample_a + (sample_b - sample_a) * frac
        }
    }

    pub fn preview_waveform_into(&self, morph: f64, out: &mut [f64]) {
        if out.is_empty() {
            return;
        }
        let max_idx = self.frames.len().saturating_sub(1);
        let scaled = morph.clamp(0.0, 1.0) * (max_idx as f64);
        let idx_a = (scaled.floor() as usize).min(max_idx);
        let idx_b = (idx_a + 1).min(max_idx);
        let frac = (scaled - (idx_a as f64)).clamp(0.0, 1.0);
        let len = out.len();
        for (i, slot) in out.iter_mut().enumerate() {
            let phase = (i as f64) / (len as f64);
            let a = self.frames[idx_a].sample_mip(0, phase);
            let b = self.frames[idx_b].sample_mip(0, phase);
            *slot = a + (b - a) * frac;
        }
    }

    pub fn sample_frame_waveform(&self, morph: f64, point_count: usize) -> Vec<f64> {
        let mut out = vec![0.0_f64; point_count];
        self.preview_waveform_into(morph, &mut out);
        out
    }

    pub fn frame_base_table(&self, frame_idx: usize) -> Option<&[f64]> {
        self.frames
            .get(frame_idx)
            .map(WavetableMipFrame::base_table)
    }
}

#[derive(Debug, Clone)]
pub struct WavetableLibrary {
    banks: Vec<WavetableBank>,
}

impl WavetableLibrary {
    pub fn build_default() -> Self {
        let mut banks = Vec::with_capacity(WavetableBankKind::ALL.len());
        for kind in WavetableBankKind::ALL {
            banks.push(WavetableBank::build(kind));
        }
        Self { banks }
    }

    pub fn shared() -> Arc<Self> {
        static SHARED_LIBRARY: OnceLock<Arc<WavetableLibrary>> = OnceLock::new();
        Arc::clone(SHARED_LIBRARY.get_or_init(|| Arc::new(Self::build_default())))
    }

    #[inline]
    pub fn bank(&self, kind: WavetableBankKind) -> &WavetableBank {
        &self.banks[kind.index()]
    }
}

fn synthesize_bank_harmonics(kind: WavetableBankKind, frame_idx: usize) -> (Vec<f64>, Vec<f64>) {
    let max_h = MIP_MAX_HARMONICS[0];
    let mut cos_c = vec![0.0_f64; max_h];
    let mut sin_c = vec![0.0_f64; max_h];
    match kind {
        WavetableBankKind::BasicAnalog => fill_basic_analog(frame_idx, &mut cos_c, &mut sin_c),
        WavetableBankKind::PwmSync => fill_pwm_sync(frame_idx, &mut cos_c, &mut sin_c),
        WavetableBankKind::Formant => fill_formant(frame_idx, &mut cos_c, &mut sin_c),
        WavetableBankKind::DigitalBell => fill_digital_bell(frame_idx, &mut cos_c, &mut sin_c),
        WavetableBankKind::HarmonicSeries => {
            fill_harmonic_series(frame_idx, &mut cos_c, &mut sin_c)
        }
    }
    (cos_c, sin_c)
}

fn fill_basic_analog(frame_idx: usize, cos_c: &mut [f64], sin_c: &mut [f64]) {
    let max_h = sin_c.len();
    match frame_idx {
        0 => {
            sin_c[0] = 1.0;
        }
        1 => {
            for h in 1..=max_h {
                if h % 2 == 1 {
                    let sign = if ((h - 1) / 2) % 2 == 0 { 1.0 } else { -1.0 };
                    sin_c[h - 1] = sign / ((h * h) as f64);
                }
            }
        }
        2 => {
            for h in 1..=max_h {
                sin_c[h - 1] = 1.0 / (h as f64).powf(1.35);
            }
        }
        3 => {
            for h in 1..=max_h {
                let sign = if h % 2 == 1 { 1.0 } else { -1.0 };
                sin_c[h - 1] = sign / (h as f64);
            }
        }
        4 => {
            for h in 1..=max_h {
                if h % 2 == 1 {
                    sin_c[h - 1] = 1.0 / (h as f64);
                }
            }
        }
        5 => {
            let duty = 0.25;
            for h in 1..=max_h {
                let hf = h as f64;
                sin_c[h - 1] = (PI * hf * duty).sin() / hf;
            }
        }
        6 => {
            let drawbars: [(usize, f64); 8] = [
                (1, 1.0),
                (2, 0.72),
                (3, 0.55),
                (4, 0.48),
                (6, 0.34),
                (8, 0.26),
                (12, 0.16),
                (16, 0.10),
            ];
            for (h, amp) in drawbars {
                if h <= max_h {
                    sin_c[h - 1] = amp;
                }
            }
        }
        _ => {
            for h in 1..=max_h {
                let hf = h as f64;
                sin_c[h - 1] = 1.0 / hf;
                cos_c[h - 1] = 0.35 * (hf * 0.7).sin() / hf;
            }
        }
    }
}

fn fill_pwm_sync(frame_idx: usize, cos_c: &mut [f64], sin_c: &mut [f64]) {
    let max_h = sin_c.len();
    let t = (frame_idx as f64) / ((WAVETABLE_FRAMES_PER_BANK - 1) as f64);
    let duty = 0.5 - 0.38 * t;
    let sync_ratio = 1.0 + 4.5 * t;
    for h in 1..=max_h {
        let hf = h as f64;
        let pwm = (PI * hf * duty).sin() / hf;
        let dist = (hf - sync_ratio * (hf / sync_ratio).round()).abs();
        let sync_env = (-dist * 0.85).exp() / (hf.powf(0.72));
        sin_c[h - 1] = 0.55 * pwm + 0.65 * sync_env;
        cos_c[h - 1] = 0.25 * sync_env * (hf * 0.5).cos();
    }
}

fn fill_formant(frame_idx: usize, cos_c: &mut [f64], sin_c: &mut [f64]) {
    let max_h = sin_c.len();
    let formants: [(f64, f64, f64); WAVETABLE_FRAMES_PER_BANK] = [
        (3.0, 9.0, 18.0),
        (2.5, 13.0, 22.0),
        (2.0, 16.0, 26.0),
        (3.5, 7.0, 19.0),
        (2.2, 5.5, 17.0),
        (4.0, 11.0, 21.0),
        (5.0, 14.5, 25.0),
        (6.0, 18.0, 30.0),
    ];
    let (f1, f2, f3) = formants[frame_idx.min(WAVETABLE_FRAMES_PER_BANK - 1)];
    for h in 1..=max_h {
        let hf = h as f64;
        let g1 = (-((hf - f1) / 1.6).powi(2)).exp();
        let g2 = 0.75 * (-((hf - f2) / 2.4).powi(2)).exp();
        let g3 = 0.45 * (-((hf - f3) / 3.2).powi(2)).exp();
        let base = 0.25 / hf;
        let amp = (base + g1 + g2 + g3) / (1.0 + 0.04 * hf);
        sin_c[h - 1] = amp;
        cos_c[h - 1] = 0.15 * amp * (hf * 0.4).sin();
    }
}

fn fill_digital_bell(frame_idx: usize, cos_c: &mut [f64], sin_c: &mut [f64]) {
    let max_h = sin_c.len();
    let brightness = 1.0 + (frame_idx as f64) * 0.85;
    let partials: [(usize, f64); 10] = [
        (1, 1.0),
        (2, 0.42),
        (3, 0.58),
        (5, 0.36),
        (7, 0.44),
        (11, 0.32),
        (13, 0.28),
        (17, 0.22),
        (23, 0.18),
        (29, 0.14),
    ];
    for (idx, &(h, weight)) in partials.iter().enumerate() {
        let shifted = ((h as f64) * (1.0 + 0.08 * (frame_idx as f64))).round() as usize;
        let clamped_h = shifted.clamp(1, max_h);
        let tilt = ((idx as f64) * 0.18 * brightness).min(2.5);
        let amp = weight * (1.0 + tilt) / (clamped_h as f64).powf(0.45);
        if idx % 2 == 0 {
            sin_c[clamped_h - 1] += amp;
        } else {
            cos_c[clamped_h - 1] += amp;
        }
    }
}

fn fill_harmonic_series(frame_idx: usize, cos_c: &mut [f64], sin_c: &mut [f64]) {
    let max_h = sin_c.len();
    let max_active = (4_usize << frame_idx.min(6)).min(max_h);
    let slope = 1.45 - 0.12 * (frame_idx as f64);
    for h in 1..=max_active {
        let hf = h as f64;
        let emph = if frame_idx % 2 == 1 && h % 2 == 0 {
            0.35
        } else {
            1.0
        };
        sin_c[h - 1] = emph / hf.powf(slope.max(0.55));
        if h % 3 == 0 {
            cos_c[h - 1] = 0.25 * emph / hf.powf(slope.max(0.65));
        }
    }
}
