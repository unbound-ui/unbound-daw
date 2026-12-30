use std::f64::consts::PI;

use super::{DspVocoderMode, DspVocoderParams, VOCODER_DSP_MAX_BANDS, linear_to_db, sanitize_f64};

#[derive(Debug, Clone, Copy)]
struct SvfBandStage {
    ic1eq: f64,
    ic2eq: f64,
}

impl SvfBandStage {
    const fn new() -> Self {
        Self {
            ic1eq: 0.0,
            ic2eq: 0.0,
        }
    }

    fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }

    #[inline]
    fn process_bandpass(&mut self, input: f64, a1: f64, a2: f64, a3: f64, k: f64) -> f64 {
        let v0 = sanitize_f64(input);
        let v3 = v0 - self.ic2eq;
        let v1 = a1 * self.ic1eq + a2 * v3;
        let v2 = self.ic2eq + a2 * self.ic1eq + a3 * v3;
        self.ic1eq = sanitize_f64(2.0 * v1 - self.ic1eq);
        self.ic2eq = sanitize_f64(2.0 * v2 - self.ic2eq);
        sanitize_f64(k * v1)
    }
}

#[derive(Debug, Clone, Copy)]
struct SvfBandCoeffs {
    a1: f64,
    a2: f64,
    a3: f64,
    k: f64,
}

impl SvfBandCoeffs {
    const fn identity() -> Self {
        Self {
            a1: 0.0,
            a2: 0.0,
            a3: 0.0,
            k: 1.0,
        }
    }

    fn from_freq_q(freq_hz: f64, q: f64, sample_rate: f64) -> Self {
        let nyquist_guard = (sample_rate * 0.45).max(100.0);
        let fc = freq_hz.clamp(20.0, nyquist_guard);
        let safe_q = q.clamp(0.35, 32.0);
        let k = 1.0 / safe_q;
        let g = (PI * fc / sample_rate).tan();
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        Self { a1, a2, a3, k }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct VocoderSvfBank {
    sample_rate: f64,
    active_bands: usize,
    mode: DspVocoderMode,
    freeze_enabled: bool,
    attack_coeff: f64,
    release_coeff: f64,
    meter_coeff: f64,
    center_freqs: [f64; VOCODER_DSP_MAX_BANDS],
    analysis_coeffs: [SvfBandCoeffs; VOCODER_DSP_MAX_BANDS],
    synthesis_coeffs: [SvfBandCoeffs; VOCODER_DSP_MAX_BANDS],
    analysis_s1: [SvfBandStage; VOCODER_DSP_MAX_BANDS],
    analysis_s2: [SvfBandStage; VOCODER_DSP_MAX_BANDS],
    synth_l_s1: [SvfBandStage; VOCODER_DSP_MAX_BANDS],
    synth_l_s2: [SvfBandStage; VOCODER_DSP_MAX_BANDS],
    synth_r_s1: [SvfBandStage; VOCODER_DSP_MAX_BANDS],
    synth_r_s2: [SvfBandStage; VOCODER_DSP_MAX_BANDS],
    envelopes: [f64; VOCODER_DSP_MAX_BANDS],
    band_gain: [f64; VOCODER_DSP_MAX_BANDS],
    pan_l: [f64; VOCODER_DSP_MAX_BANDS],
    pan_r: [f64; VOCODER_DSP_MAX_BANDS],
    mod_meter: [f64; VOCODER_DSP_MAX_BANDS],
    car_meter: [f64; VOCODER_DSP_MAX_BANDS],
    out_meter: [f64; VOCODER_DSP_MAX_BANDS],
}

impl VocoderSvfBank {
    pub(crate) fn new(sample_rate: f64) -> Self {
        let mut bank = Self {
            sample_rate: sample_rate.clamp(8_000.0, 384_000.0),
            active_bands: 16,
            mode: DspVocoderMode::AnalogFilterBank,
            freeze_enabled: false,
            attack_coeff: 0.01,
            release_coeff: 0.001,
            meter_coeff: 0.002,
            center_freqs: [1_000.0; VOCODER_DSP_MAX_BANDS],
            analysis_coeffs: [SvfBandCoeffs::identity(); VOCODER_DSP_MAX_BANDS],
            synthesis_coeffs: [SvfBandCoeffs::identity(); VOCODER_DSP_MAX_BANDS],
            analysis_s1: [SvfBandStage::new(); VOCODER_DSP_MAX_BANDS],
            analysis_s2: [SvfBandStage::new(); VOCODER_DSP_MAX_BANDS],
            synth_l_s1: [SvfBandStage::new(); VOCODER_DSP_MAX_BANDS],
            synth_l_s2: [SvfBandStage::new(); VOCODER_DSP_MAX_BANDS],
            synth_r_s1: [SvfBandStage::new(); VOCODER_DSP_MAX_BANDS],
            synth_r_s2: [SvfBandStage::new(); VOCODER_DSP_MAX_BANDS],
            envelopes: [0.0; VOCODER_DSP_MAX_BANDS],
            band_gain: [1.0; VOCODER_DSP_MAX_BANDS],
            pan_l: [std::f64::consts::FRAC_1_SQRT_2; VOCODER_DSP_MAX_BANDS],
            pan_r: [std::f64::consts::FRAC_1_SQRT_2; VOCODER_DSP_MAX_BANDS],
            mod_meter: [0.0; VOCODER_DSP_MAX_BANDS],
            car_meter: [0.0; VOCODER_DSP_MAX_BANDS],
            out_meter: [0.0; VOCODER_DSP_MAX_BANDS],
        };
        let defaults = DspVocoderParams::default();
        bank.update_params(&defaults);
        bank
    }

    pub(crate) fn reset(&mut self) {
        for idx in 0..VOCODER_DSP_MAX_BANDS {
            self.analysis_s1[idx].reset();
            self.analysis_s2[idx].reset();
            self.synth_l_s1[idx].reset();
            self.synth_l_s2[idx].reset();
            self.synth_r_s1[idx].reset();
            self.synth_r_s2[idx].reset();
            self.envelopes[idx] = 0.0;
            self.mod_meter[idx] = 0.0;
            self.car_meter[idx] = 0.0;
            self.out_meter[idx] = 0.0;
        }
    }

    pub(crate) fn update_params(&mut self, params: &DspVocoderParams) {
        self.mode = params.mode;
        self.active_bands = params.active_bands.clamp(4, VOCODER_DSP_MAX_BANDS);
        self.freeze_enabled = params.freeze_enabled;

        let sr = self.sample_rate;
        let nyquist_guard = (sr * 0.45).max(100.0);
        let min_hz = f64::from(params.min_hz).clamp(20.0, nyquist_guard * 0.5);
        let max_hz =
            f64::from(params.max_hz).clamp((min_hz * 1.5).min(nyquist_guard), nyquist_guard);

        let attack_sec = f64::from(params.env_attack_ms).clamp(0.5, 500.0) * 0.001;
        let release_sec = f64::from(params.env_release_ms).clamp(2.0, 2_000.0) * 0.001;
        self.attack_coeff = 1.0 - (-1.0 / (attack_sec * sr)).exp();
        self.release_coeff = 1.0 - (-1.0 / (release_sec * sr)).exp();
        self.meter_coeff = 1.0 - (-1.0 / (0.025 * sr)).exp();

        let effective_scale = if self.mode == DspVocoderMode::ModernErbBank {
            2
        } else {
            params.scale_mode.min(2)
        };

        let bw_scale = f64::from(params.bandwidth_scale).clamp(0.25, 4.0);
        let mode_q_mult = match self.mode {
            DspVocoderMode::SpectralCrossSynth => 1.35,
            DspVocoderMode::ModernErbBank => 1.1,
            _ => 1.0,
        };
        let shift_ratio =
            (f64::from(params.formant_shift_semitones).clamp(-24.0, 24.0) / 12.0).exp2();

        let count = self.active_bands;
        let denom = if count > 1 { (count - 1) as f64 } else { 1.0 };

        for idx in 0..count {
            let t = (idx as f64) / denom;
            let fc =
                compute_band_freq(t, min_hz, max_hz, effective_scale).clamp(20.0, nyquist_guard);
            self.center_freqs[idx] = fc;

            let base_q = compute_band_q(fc, count, min_hz, max_hz, effective_scale);
            let q = (base_q * mode_q_mult / bw_scale).clamp(0.5, 28.0);
            self.analysis_coeffs[idx] = SvfBandCoeffs::from_freq_q(fc, q, sr);

            let synth_fc = (fc * shift_ratio).clamp(20.0, nyquist_guard);
            self.synthesis_coeffs[idx] = SvfBandCoeffs::from_freq_q(synth_fc, q, sr);
        }

        for idx in 0..VOCODER_DSP_MAX_BANDS {
            let gain = if params.band_mute[idx] {
                0.0
            } else {
                f64::from(params.band_gain_linear[idx]).clamp(0.0, 4.0)
            };
            self.band_gain[idx] = gain;

            let pan = f64::from(params.band_pan[idx]).clamp(-1.0, 1.0);
            let angle = (pan + 1.0) * 0.25 * PI;
            self.pan_l[idx] = angle.cos();
            self.pan_r[idx] = angle.sin();
        }
    }

    #[inline]
    pub(crate) fn process_sample(&mut self, mod_mono: f64, car_l: f64, car_r: f64) -> (f64, f64) {
        let mod_in = sanitize_f64(mod_mono);
        let c_l = sanitize_f64(car_l);
        let c_r = sanitize_f64(car_r);
        let count = self.active_bands;
        let makeup = 3.6;
        let enhance = self.mode == DspVocoderMode::SpectralCrossSynth;

        let mut sum_l = 0.0;
        let mut sum_r = 0.0;

        for idx in 0..count {
            let ac = self.analysis_coeffs[idx];
            let m1 = self.analysis_s1[idx].process_bandpass(mod_in, ac.a1, ac.a2, ac.a3, ac.k);
            let m2 = self.analysis_s2[idx].process_bandpass(m1, ac.a1, ac.a2, ac.a3, ac.k);
            let rectified = m2.abs();

            let env = if self.freeze_enabled {
                self.envelopes[idx]
            } else {
                let prev = self.envelopes[idx];
                let coeff = if rectified > prev {
                    self.attack_coeff
                } else {
                    self.release_coeff
                };
                let next = sanitize_f64(prev + coeff * (rectified - prev));
                self.envelopes[idx] = next;
                next
            };

            let shaped_env = if enhance {
                (env * 1.45).powf(1.12).min(4.0)
            } else {
                env
            };

            let sc = self.synthesis_coeffs[idx];
            let sl1 = self.synth_l_s1[idx].process_bandpass(c_l, sc.a1, sc.a2, sc.a3, sc.k);
            let sl2 = self.synth_l_s2[idx].process_bandpass(sl1, sc.a1, sc.a2, sc.a3, sc.k);
            let sr1 = self.synth_r_s1[idx].process_bandpass(c_r, sc.a1, sc.a2, sc.a3, sc.k);
            let sr2 = self.synth_r_s2[idx].process_bandpass(sr1, sc.a1, sc.a2, sc.a3, sc.k);

            let weight = shaped_env * self.band_gain[idx];
            let out_l = sl2 * weight * self.pan_l[idx];
            let out_r = sr2 * weight * self.pan_r[idx];
            sum_l += out_l;
            sum_r += out_r;

            let mc = self.meter_coeff;
            let car_abs = 0.5 * (sl2.abs() + sr2.abs());
            let out_abs = 0.5 * (out_l.abs() + out_r.abs());
            self.mod_meter[idx] =
                sanitize_f64(self.mod_meter[idx] + mc * (env - self.mod_meter[idx]));
            self.car_meter[idx] =
                sanitize_f64(self.car_meter[idx] + mc * (car_abs - self.car_meter[idx]));
            self.out_meter[idx] =
                sanitize_f64(self.out_meter[idx] + mc * (out_abs - self.out_meter[idx]));
        }

        (sanitize_f64(sum_l * makeup), sanitize_f64(sum_r * makeup))
    }

    pub(crate) fn write_meter_db(
        &self,
        mod_db: &mut [f32; VOCODER_DSP_MAX_BANDS],
        car_db: &mut [f32; VOCODER_DSP_MAX_BANDS],
        out_db: &mut [f32; VOCODER_DSP_MAX_BANDS],
    ) {
        for idx in 0..VOCODER_DSP_MAX_BANDS {
            if idx < self.active_bands {
                mod_db[idx] = linear_to_db(self.mod_meter[idx]);
                car_db[idx] = linear_to_db(self.car_meter[idx]);
                out_db[idx] = linear_to_db(self.out_meter[idx]);
            } else {
                mod_db[idx] = -120.0;
                car_db[idx] = -120.0;
                out_db[idx] = -120.0;
            }
        }
    }
}

fn hz_to_bark(freq_hz: f64) -> f64 {
    let f = freq_hz.max(0.0);
    13.0 * (0.000_76 * f).atan() + 3.5 * ((f / 7_500.0).powi(2)).atan()
}

fn bark_to_hz(target_bark: f64) -> f64 {
    let mut f = (600.0 * (target_bark / 6.0).sinh()).clamp(20.0, 20_000.0);
    for _ in 0..10 {
        let err = hz_to_bark(f) - target_bark;
        let d1 = 13.0 * 0.000_76 / (1.0 + (0.000_76 * f).powi(2));
        let u = f / 7_500.0;
        let d2 = 3.5 * (2.0 * u / 7_500.0) / (1.0 + u * u);
        let deriv = (d1 + d2).max(1.0e-6);
        f = (f - err / deriv).clamp(20.0, 24_000.0);
    }
    f
}

fn hz_to_erb(freq_hz: f64) -> f64 {
    21.4 * (0.004_37 * freq_hz.max(0.0) + 1.0).log10()
}

fn erb_to_hz(erb_rate: f64) -> f64 {
    (10.0_f64.powf(erb_rate / 21.4) - 1.0) / 0.004_37
}

fn compute_band_freq(t: f64, min_hz: f64, max_hz: f64, scale_mode: u8) -> f64 {
    match scale_mode {
        1 => {
            let b_min = hz_to_bark(min_hz);
            let b_max = hz_to_bark(max_hz);
            bark_to_hz(b_min + t * (b_max - b_min))
        }
        2 => {
            let e_min = hz_to_erb(min_hz);
            let e_max = hz_to_erb(max_hz);
            erb_to_hz(e_min + t * (e_max - e_min))
        }
        _ => min_hz * (max_hz / min_hz).powf(t),
    }
}

fn compute_band_q(fc: f64, count: usize, min_hz: f64, max_hz: f64, scale_mode: u8) -> f64 {
    let octaves = (max_hz / min_hz).log2().max(1.0);
    let bands_per_oct = (count as f64) / octaves;
    let base_q = (bands_per_oct * std::f64::consts::SQRT_2).clamp(1.2, 16.0);
    match scale_mode {
        1 => {
            let bw_bark = 25.0 + 75.0 * (1.0 + 1.4 * (fc * 0.001).powi(2)).powf(0.69);
            let q_bark = (fc / bw_bark.max(20.0)).clamp(1.0, 14.0);
            0.5 * base_q + 0.5 * q_bark
        }
        2 => {
            let erb_bw = 24.7 * (4.37 * fc * 0.001 + 1.0);
            let q_erb = (fc / erb_bw.max(20.0)).clamp(1.0, 14.0);
            0.4 * base_q + 0.6 * q_erb
        }
        _ => base_q,
    }
}
