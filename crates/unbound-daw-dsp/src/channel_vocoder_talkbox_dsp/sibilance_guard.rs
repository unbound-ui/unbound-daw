use std::f64::consts::PI;

use super::{DspSibilanceMode, DspVocoderParams, sanitize_f64, sanitize_f64_to_f32};

#[derive(Debug, Clone, Copy)]
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    #[inline]
    fn next_f64_bipolar(&mut self) -> f64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        let norm = (z >> 11) as f64 / ((1u64 << 53) as f64);
        norm * 2.0 - 1.0
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct UnvoicedSibilanceGuard {
    sample_rate: f64,
    mode: DspSibilanceMode,
    sensitivity: f64,
    level_linear: f64,
    a1: f64,
    a2: f64,
    a3: f64,
    k: f64,
    mod_ic1eq: f64,
    mod_ic2eq: f64,
    noise_l_ic1eq: f64,
    noise_l_ic2eq: f64,
    noise_r_ic1eq: f64,
    noise_r_ic2eq: f64,
    prev_sample: f64,
    zcr_ema: f64,
    hp_energy_ema: f64,
    total_energy_ema: f64,
    hp_env: f64,
    activity: f64,
    det_coeff: f64,
    act_attack: f64,
    act_release: f64,
    rng_l: SplitMix64,
    rng_r: SplitMix64,
}

impl UnvoicedSibilanceGuard {
    pub(crate) fn new(sample_rate: f64) -> Self {
        let sr = sample_rate.clamp(8_000.0, 384_000.0);
        let fc = 4_200.0_f64.clamp(20.0, (sr * 0.45).max(100.0));
        let k = 1.0 / std::f64::consts::FRAC_1_SQRT_2;
        let g = (PI * fc / sr).tan();
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        Self {
            sample_rate: sr,
            mode: DspSibilanceMode::NoiseInjection,
            sensitivity: 0.5,
            level_linear: 0.35,
            a1,
            a2,
            a3,
            k,
            mod_ic1eq: 0.0,
            mod_ic2eq: 0.0,
            noise_l_ic1eq: 0.0,
            noise_l_ic2eq: 0.0,
            noise_r_ic1eq: 0.0,
            noise_r_ic2eq: 0.0,
            prev_sample: 0.0,
            zcr_ema: 0.0,
            hp_energy_ema: 0.0,
            total_energy_ema: 0.0,
            hp_env: 0.0,
            activity: 0.0,
            det_coeff: 1.0 - (-1.0 / (0.008 * sr)).exp(),
            act_attack: 1.0 - (-1.0 / (0.004 * sr)).exp(),
            act_release: 1.0 - (-1.0 / (0.030 * sr)).exp(),
            rng_l: SplitMix64::new(0xDEAD_BEEF_CAFE_BABE),
            rng_r: SplitMix64::new(0x0123_4567_89AB_CDEF),
        }
    }

    pub(crate) fn reset(&mut self) {
        self.mod_ic1eq = 0.0;
        self.mod_ic2eq = 0.0;
        self.noise_l_ic1eq = 0.0;
        self.noise_l_ic2eq = 0.0;
        self.noise_r_ic1eq = 0.0;
        self.noise_r_ic2eq = 0.0;
        self.prev_sample = 0.0;
        self.zcr_ema = 0.0;
        self.hp_energy_ema = 0.0;
        self.total_energy_ema = 0.0;
        self.hp_env = 0.0;
        self.activity = 0.0;
        self.rng_l = SplitMix64::new(0xDEAD_BEEF_CAFE_BABE);
        self.rng_r = SplitMix64::new(0x0123_4567_89AB_CDEF);
    }

    pub(crate) fn update_params(&mut self, params: &DspVocoderParams) {
        self.mode = params.sibilance_mode;
        self.sensitivity = f64::from(params.sibilance_sensitivity).clamp(0.0, 1.0);
        self.level_linear = f64::from(params.sibilance_level_linear).clamp(0.0, 2.0);
        let _ = self.sample_rate;
    }

    #[inline]
    fn highpass_stage(
        input: f64,
        ic1eq: &mut f64,
        ic2eq: &mut f64,
        a1: f64,
        a2: f64,
        a3: f64,
        k: f64,
    ) -> f64 {
        let v0 = sanitize_f64(input);
        let v3 = v0 - *ic2eq;
        let v1 = a1 * *ic1eq + a2 * v3;
        let v2 = *ic2eq + a2 * *ic1eq + a3 * v3;
        *ic1eq = sanitize_f64(2.0 * v1 - *ic1eq);
        *ic2eq = sanitize_f64(2.0 * v2 - *ic2eq);
        sanitize_f64(v0 - k * v1 - v2)
    }

    #[inline]
    pub(crate) fn process_sample(&mut self, mod_mono: f64) -> (f64, f64) {
        let x = sanitize_f64(mod_mono);
        let hp = Self::highpass_stage(
            x,
            &mut self.mod_ic1eq,
            &mut self.mod_ic2eq,
            self.a1,
            self.a2,
            self.a3,
            self.k,
        );

        let zero_cross = if (x >= 0.0) != (self.prev_sample >= 0.0) {
            1.0
        } else {
            0.0
        };
        self.prev_sample = x;

        let dc = self.det_coeff;
        self.zcr_ema = sanitize_f64(self.zcr_ema + dc * (zero_cross - self.zcr_ema));
        self.hp_energy_ema = sanitize_f64(self.hp_energy_ema + dc * (hp * hp - self.hp_energy_ema));
        self.total_energy_ema =
            sanitize_f64(self.total_energy_ema + dc * (x * x - self.total_energy_ema));
        let hp_abs = hp.abs();
        let env_c = if hp_abs > self.hp_env {
            self.act_attack
        } else {
            self.act_release
        };
        self.hp_env = sanitize_f64(self.hp_env + env_c * (hp_abs - self.hp_env));

        let hf_ratio = (self.hp_energy_ema / (self.total_energy_ema + 1.0e-9)).clamp(0.0, 1.0);
        let energy_gate = ((self.total_energy_ema * 10_000.0).min(1.0)).clamp(0.0, 1.0);
        let zcr_score = (self.zcr_ema * 6.0).clamp(0.0, 1.0);
        let threshold = 0.65 - 0.50 * self.sensitivity;
        let raw_score = (0.65 * hf_ratio + 0.35 * zcr_score) * energy_gate;
        let target_act = if raw_score > threshold {
            ((raw_score - threshold) / (1.0 - threshold).max(0.1)).clamp(0.0, 1.0)
        } else {
            0.0
        };

        let act_c = if target_act > self.activity {
            self.act_attack
        } else {
            self.act_release
        };
        self.activity =
            sanitize_f64(self.activity + act_c * (target_act - self.activity)).clamp(0.0, 1.0);

        match self.mode {
            DspSibilanceMode::Off => (0.0, 0.0),
            DspSibilanceMode::NoiseInjection => {
                let nl = self.rng_l.next_f64_bipolar();
                let nr = self.rng_r.next_f64_bipolar();
                let hp_nl = Self::highpass_stage(
                    nl,
                    &mut self.noise_l_ic1eq,
                    &mut self.noise_l_ic2eq,
                    self.a1,
                    self.a2,
                    self.a3,
                    self.k,
                );
                let hp_nr = Self::highpass_stage(
                    nr,
                    &mut self.noise_r_ic1eq,
                    &mut self.noise_r_ic2eq,
                    self.a1,
                    self.a2,
                    self.a3,
                    self.k,
                );
                let gain = self.activity * self.level_linear * self.hp_env * 2.0;
                (
                    sanitize_f64((hp_nl * gain).tanh()),
                    sanitize_f64((hp_nr * gain).tanh()),
                )
            }
            DspSibilanceMode::HighPassDryBypass => {
                let gain = self.activity * self.level_linear;
                let s = sanitize_f64((hp * gain).tanh());
                (s, s)
            }
        }
    }

    pub(crate) fn activity(&self) -> f32 {
        sanitize_f64_to_f32(self.activity)
    }
}
