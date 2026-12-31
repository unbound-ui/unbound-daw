use super::{BiquadState, WindbladeRtTelemetry};

#[derive(Clone, Copy, Debug)]
pub struct WindbladeTipVortexProcessor {
    sample_rate_hz: f32,
    tip_vortex_bp: BiquadState,
    erosion_bp: BiquadState,
    icing_bp: BiquadState,
    env_fast: f32,
    env_slow: f32,
    env_min: f32,
    env_max: f32,
    energy_total: f32,
    energy_tip: f32,
    energy_erosion: f32,
    energy_icing: f32,
}

impl WindbladeTipVortexProcessor {
    pub fn new(sample_rate_hz: f32) -> Self {
        let sr = if sample_rate_hz.is_finite() && sample_rate_hz >= 8000.0 {
            sample_rate_hz
        } else {
            48000.0
        };
        Self {
            sample_rate_hz: sr,
            tip_vortex_bp: Self::design_bandpass(sr, 1400.0, 1.4),
            erosion_bp: Self::design_bandpass(sr, 4000.0, 1.6),
            icing_bp: Self::design_bandpass(sr, 2400.0, 2.2),
            env_fast: 0.0,
            env_slow: 0.0,
            env_min: 1.0e-6,
            env_max: 1.0e-6,
            energy_total: 1.0e-9,
            energy_tip: 1.0e-9,
            energy_erosion: 1.0e-9,
            energy_icing: 1.0e-9,
        }
    }

    pub fn design_bandpass(sample_rate_hz: f32, center_hz: f32, q: f32) -> BiquadState {
        let sr = if sample_rate_hz.is_finite() && sample_rate_hz > 0.0 {
            sample_rate_hz
        } else {
            48000.0
        };
        let omega = 2.0 * core::f32::consts::PI * (center_hz / sr).clamp(0.001, 0.45);
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * q.max(0.2));
        let a0 = 1.0 + alpha;
        BiquadState {
            b0: alpha / a0,
            b1: 0.0,
            b2: -alpha / a0,
            a1: (-2.0 * cos_w) / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.tip_vortex_bp.reset();
        self.erosion_bp.reset();
        self.icing_bp.reset();
        self.env_fast = 0.0;
        self.env_slow = 0.0;
        self.env_min = 1.0e-6;
        self.env_max = 1.0e-6;
        self.energy_total = 1.0e-9;
        self.energy_tip = 1.0e-9;
        self.energy_erosion = 1.0e-9;
        self.energy_icing = 1.0e-9;
    }

    pub fn process_block(&mut self, input: &[f32]) -> WindbladeRtTelemetry {
        let smooth = 0.01_f32;
        let retain = 1.0 - smooth;
        let mut block_min = f32::MAX;
        let mut block_max = 0.0_f32;
        for &raw in input {
            let x = if raw.is_finite() { raw } else { 0.0 };
            let tip = self.tip_vortex_bp.process_sample(x);
            let ero = self.erosion_bp.process_sample(x);
            let ice = self.icing_bp.process_sample(x);
            self.energy_total = retain * self.energy_total + smooth * (x * x);
            self.energy_tip = retain * self.energy_tip + smooth * (tip * tip);
            self.energy_erosion = retain * self.energy_erosion + smooth * (ero * ero);
            self.energy_icing = retain * self.energy_icing + smooth * (ice * ice);
            let mag = x.abs();
            self.env_fast = 0.90 * self.env_fast + 0.10 * mag;
            self.env_slow = 0.995 * self.env_slow + 0.005 * mag;
            if self.env_fast < block_min {
                block_min = self.env_fast;
            }
            if self.env_fast > block_max {
                block_max = self.env_fast;
            }
        }
        if !input.is_empty() {
            self.env_min = block_min.max(1.0e-6);
            self.env_max = block_max.max(self.env_min);
        }
        let to_db = |e: f32| 10.0 * e.max(1.0e-12).log10();
        let mod_depth = 20.0 * (self.env_max / self.env_min).max(1.0).log10();
        let total = self.energy_total.max(1.0e-9);
        let icing_idx = (self.energy_icing / total * 2.4).clamp(0.0, 1.0);
        let erosion_idx = (self.energy_erosion / total * 2.8).clamp(0.0, 1.0);
        WindbladeRtTelemetry {
            broadband_rms_db: to_db(self.energy_total),
            tip_vortex_band_rms_db: to_db(self.energy_tip),
            erosion_band_rms_db: to_db(self.energy_erosion),
            icing_band_rms_db: to_db(self.energy_icing),
            bpf_modulation_depth_db: mod_depth,
            acoustic_icing_index: icing_idx,
            acoustic_erosion_index: erosion_idx,
        }
    }

    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }
}
