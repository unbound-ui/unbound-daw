use std::f64::consts::TAU;

use crate::smoother::flush_denormal;

use super::telemetry::GRANMORPH_FORMANT_BANDS;

const FORMANT_MIN_HZ: f64 = 80.0;
const FORMANT_MAX_HZ: f64 = 12_000.0;
const RESONATOR_BANDS: usize = 4;

#[derive(Debug, Clone, Copy, Default)]
struct BandpassBiquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1_l: f64,
    z2_l: f64,
    z1_r: f64,
    z2_r: f64,
}

impl BandpassBiquad {
    fn set_bandpass(&mut self, sample_rate: f64, center_hz: f64, q: f64) {
        let nyquist = 0.45 * sample_rate;
        let fc = center_hz.clamp(40.0, nyquist.max(80.0));
        let safe_q = q.clamp(0.8, 10.0);
        let w0 = TAU * fc / sample_rate;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * safe_q);
        let a0 = (1.0 + alpha).max(1e-9);
        self.b0 = alpha / a0;
        self.b1 = 0.0;
        self.b2 = -alpha / a0;
        self.a1 = (-2.0 * cos_w0) / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    #[inline]
    fn process_stereo(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        let out_l = flush_denormal(self.b0 * in_l + self.z1_l);
        self.z1_l = flush_denormal(self.b1 * in_l - self.a1 * out_l + self.z2_l);
        self.z2_l = flush_denormal(self.b2 * in_l - self.a2 * out_l);

        let out_r = flush_denormal(self.b0 * in_r + self.z1_r);
        self.z1_r = flush_denormal(self.b1 * in_r - self.a1 * out_r + self.z2_r);
        self.z2_r = flush_denormal(self.b2 * in_r - self.a2 * out_r);

        (out_l, out_r)
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct FourPoleFormantResonator {
    stage1: BandpassBiquad,
    stage2: BandpassBiquad,
    gain: f64,
}

impl FourPoleFormantResonator {
    fn configure(&mut self, sample_rate: f64, center_hz: f64, q: f64, gain: f64) {
        self.stage1.set_bandpass(sample_rate, center_hz, q);
        self.stage2.set_bandpass(sample_rate, center_hz, q);
        self.gain = if gain.is_finite() {
            gain.clamp(0.0, 4.0)
        } else {
            0.0
        };
    }

    #[inline]
    fn process_stereo(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        if self.gain <= 1e-6 {
            return (0.0, 0.0);
        }
        let (m_l, m_r) = self.stage1.process_stereo(in_l, in_r);
        let (o_l, o_r) = self.stage2.process_stereo(m_l, m_r);
        (o_l * self.gain, o_r * self.gain)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct FormantShaper {
    sample_rate: f64,
    band_centers_hz: [f64; GRANMORPH_FORMANT_BANDS],
    resonators: [FourPoleFormantResonator; RESONATOR_BANDS],
    active_profile: [f32; GRANMORPH_FORMANT_BANDS],
}

impl FormantShaper {
    pub fn new(sample_rate: f64) -> Self {
        let sr = sample_rate.clamp(8_000.0, 384_000.0);
        let mut band_centers_hz = [0.0_f64; GRANMORPH_FORMANT_BANDS];
        let ratio = FORMANT_MAX_HZ / FORMANT_MIN_HZ;
        let denom = (GRANMORPH_FORMANT_BANDS - 1) as f64;
        for (idx, freq) in band_centers_hz.iter_mut().enumerate() {
            *freq = FORMANT_MIN_HZ * ratio.powf((idx as f64) / denom);
        }
        let mut shaper = Self {
            sample_rate: sr,
            band_centers_hz,
            resonators: [FourPoleFormantResonator::default(); RESONATOR_BANDS],
            active_profile: [0.0; GRANMORPH_FORMANT_BANDS],
        };
        let flat = [0.5_f32; GRANMORPH_FORMANT_BANDS];
        shaper.update_from_envelope(&flat, &flat, 0.0, 1.0);
        shaper
    }

    pub fn band_center_hz(&self, band_idx: usize) -> f64 {
        self.band_centers_hz[band_idx.min(GRANMORPH_FORMANT_BANDS - 1)]
    }

    pub fn active_profile(&self) -> [f32; GRANMORPH_FORMANT_BANDS] {
        self.active_profile
    }

    pub fn update_from_envelope(
        &mut self,
        env_a: &[f32; GRANMORPH_FORMANT_BANDS],
        env_b: &[f32; GRANMORPH_FORMANT_BANDS],
        frame_frac: f64,
        formant_ratio: f64,
    ) {
        let frac = if frame_frac.is_finite() {
            frame_frac.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let rf = if formant_ratio.is_finite() {
            formant_ratio.clamp(0.25, 4.0)
        } else {
            1.0
        };

        let mut blended = [0.0_f64; GRANMORPH_FORMANT_BANDS];
        for idx in 0..GRANMORPH_FORMANT_BANDS {
            let a = sanitize_band(env_a[idx]);
            let b = sanitize_band(env_b[idx]);
            let val = a + (b - a) * frac;
            blended[idx] = val;
            self.active_profile[idx] = val as f32;
        }

        let mut peak_indices = [0_usize; RESONATOR_BANDS];
        let mut peak_amps = [0.0_f64; RESONATOR_BANDS];
        let mut peak_count = 0_usize;

        for b in 0..GRANMORPH_FORMANT_BANDS {
            let v = blended[b];
            let left = if b > 0 { blended[b - 1] } else { 0.0 };
            let right = if b + 1 < GRANMORPH_FORMANT_BANDS {
                blended[b + 1]
            } else {
                0.0
            };
            if v > 1e-6 && v >= left && v >= right && (v > left || v > right) {
                if peak_count < RESONATOR_BANDS {
                    peak_indices[peak_count] = b;
                    peak_amps[peak_count] = v;
                    peak_count += 1;
                } else {
                    let mut min_slot = 0_usize;
                    for k in 1..RESONATOR_BANDS {
                        if peak_amps[k] < peak_amps[min_slot] {
                            min_slot = k;
                        }
                    }
                    if v > peak_amps[min_slot] {
                        peak_indices[min_slot] = b;
                        peak_amps[min_slot] = v;
                    }
                }
            }
        }

        let mut region_freqs = [400.0_f64; RESONATOR_BANDS];
        let mut region_weights = [0.0_f64; RESONATOR_BANDS];
        let mut total_energy = 0.0_f64;

        if peak_count > 0 {
            for r in 0..peak_count {
                let b = peak_indices[r];
                let lo = b.saturating_sub(1);
                let hi = (b + 1).min(GRANMORPH_FORMANT_BANDS - 1);
                let mut w_log = 0.0_f64;
                let mut w_sum = 0.0_f64;
                for idx in lo..=hi {
                    let w = blended[idx] * blended[idx];
                    w_log += w * self.band_centers_hz[idx].ln();
                    w_sum += w;
                }
                let center_hz = if w_sum > 1e-12 {
                    (w_log / w_sum).exp()
                } else {
                    self.band_centers_hz[b]
                };
                let energy = peak_amps[r] * peak_amps[r];
                region_freqs[r] = center_hz * rf;
                region_weights[r] = energy;
                total_energy += energy;
            }
        } else {
            let region_size = GRANMORPH_FORMANT_BANDS / RESONATOR_BANDS;
            for r in 0..RESONATOR_BANDS {
                let mid = (r * region_size + region_size / 2).min(GRANMORPH_FORMANT_BANDS - 1);
                let energy = blended[mid] * blended[mid];
                region_freqs[r] = self.band_centers_hz[mid] * rf;
                region_weights[r] = energy;
                total_energy += energy;
            }
        }

        let norm = if total_energy > 1e-9 {
            1.65 / total_energy
        } else {
            1.0 / (RESONATOR_BANDS as f64)
        };
        for r in 0..RESONATOR_BANDS {
            let q = 5.5 + 0.3 * (r as f64);
            let gain = (region_weights[r] * norm).clamp(0.0, 2.8);
            self.resonators[r].configure(self.sample_rate, region_freqs[r], q, gain);
        }
    }

    #[inline]
    pub fn process_stereo(&mut self, in_l: f64, in_r: f64, preserve_strength: f64) -> (f64, f64) {
        let strength = if preserve_strength.is_finite() {
            preserve_strength.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let mut wet_l = 0.0_f64;
        let mut wet_r = 0.0_f64;
        for resonator in &mut self.resonators {
            let (bl, br) = resonator.process_stereo(in_l, in_r);
            wet_l += bl;
            wet_r += br;
        }
        let dry = 1.0 - strength;
        (
            flush_denormal(in_l * dry + wet_l * strength),
            flush_denormal(in_r * dry + wet_r * strength),
        )
    }
}

#[inline]
fn sanitize_band(raw: f32) -> f64 {
    if raw.is_finite() {
        f64::from(raw).clamp(0.0, 8.0)
    } else {
        0.0
    }
}
