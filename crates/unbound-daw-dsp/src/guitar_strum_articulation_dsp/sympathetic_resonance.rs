use core::f64::consts::PI;

use crate::smoother::{ParamSmoother, flush_denormal};

use super::strum_scheduler::MAX_STRUM_STRINGS;

pub const SYMPATHETIC_MAX_DELAY_SAMPLES: usize = 4096;

const DEFAULT_OPEN_STRING_FREQS_HZ: [f32; MAX_STRUM_STRINGS] = [
    82.406_89, 110.0, 146.832_38, 195.997_72, 246.941_65, 329.627_56, 0.0, 0.0,
];

#[derive(Debug, Clone)]
struct OpenStringResonator {
    delay_line: [f32; SYMPATHETIC_MAX_DELAY_SAMPLES],
    write_pos: usize,
    frequency_hz: f32,
    delay_int: usize,
    allpass_coeff: f64,
    allpass_prev_in: f64,
    allpass_prev_out: f64,
    lp_state: f64,
    lp_coeff: f64,
    feedback_gain: f64,
    active: bool,
}

impl OpenStringResonator {
    fn new() -> Self {
        Self {
            delay_line: [0.0; SYMPATHETIC_MAX_DELAY_SAMPLES],
            write_pos: 0,
            frequency_hz: 0.0,
            delay_int: 64,
            allpass_coeff: 0.0,
            allpass_prev_in: 0.0,
            allpass_prev_out: 0.0,
            lp_state: 0.0,
            lp_coeff: 0.35,
            feedback_gain: 0.0,
            active: false,
        }
    }

    fn reset(&mut self) {
        self.delay_line.fill(0.0);
        self.write_pos = 0;
        self.allpass_prev_in = 0.0;
        self.allpass_prev_out = 0.0;
        self.lp_state = 0.0;
    }

    fn configure(&mut self, frequency_hz: f32, sample_rate: f32, decay_seconds: f32, active: bool) {
        if !active || !frequency_hz.is_finite() || frequency_hz < 25.0 || frequency_hz > 2_000.0 {
            self.active = false;
            self.frequency_hz = 0.0;
            self.feedback_gain = 0.0;
            return;
        }

        let sr = f64::from(sample_rate);
        let freq = f64::from(frequency_hz);
        let lp_cutoff = (freq * 16.0).clamp(1_800.0, (sr * 0.38).max(1_800.0));
        let lp_coeff = (1.0 - (-2.0 * PI * lp_cutoff / sr).exp()).clamp(0.05, 0.95);
        let omega = 2.0 * PI * freq / sr;
        let pole = 1.0 - lp_coeff;
        let lp_phase_rad = (pole * omega.sin()).atan2(1.0 - pole * omega.cos());
        let lp_phase_delay = if omega > 1e-9 {
            (lp_phase_rad / omega).clamp(0.0, 16.0)
        } else {
            0.0
        };

        let total_delay =
            (sr / freq - lp_phase_delay).clamp(4.0, (SYMPATHETIC_MAX_DELAY_SAMPLES - 4) as f64);
        let mut delay_int = total_delay.floor() as usize;
        let mut frac = total_delay - (delay_int as f64);
        if frac < 0.1 && delay_int > 4 {
            delay_int -= 1;
            frac += 1.0;
        }
        let allpass_coeff = ((1.0 - frac) / (1.0 + frac)).clamp(-0.9, 0.9);

        let safe_decay = if decay_seconds.is_finite() {
            f64::from(decay_seconds.clamp(0.05, 8.0))
        } else {
            1.5
        };
        let cycles_in_t60 = (safe_decay * freq).max(1.0);
        let feedback_gain = 10.0_f64.powf(-3.0 / cycles_in_t60).clamp(0.2, 0.994);

        self.frequency_hz = frequency_hz;
        self.delay_int = delay_int.clamp(2, SYMPATHETIC_MAX_DELAY_SAMPLES - 2);
        self.allpass_coeff = allpass_coeff;
        self.lp_coeff = lp_coeff;
        self.feedback_gain = feedback_gain;
        self.active = true;
    }

    #[inline]
    fn process_sample(&mut self, excitation: f64, coupling_gain: f64) -> f64 {
        if !self.active {
            return 0.0;
        }
        let read_pos = (self.write_pos + SYMPATHETIC_MAX_DELAY_SAMPLES - self.delay_int)
            % SYMPATHETIC_MAX_DELAY_SAMPLES;
        let delayed = f64::from(self.delay_line[read_pos]);
        let ap_out = flush_denormal(
            self.allpass_coeff * delayed + self.allpass_prev_in
                - self.allpass_coeff * self.allpass_prev_out,
        );
        self.allpass_prev_in = flush_denormal(delayed);
        self.allpass_prev_out = ap_out;

        let lp_out = flush_denormal(self.lp_state + self.lp_coeff * (ap_out - self.lp_state));
        self.lp_state = lp_out;

        let fed = flush_denormal(excitation * coupling_gain + lp_out * self.feedback_gain);
        let bounded = fed.clamp(-4.0, 4.0);
        self.delay_line[self.write_pos] = bounded as f32;
        self.write_pos = (self.write_pos + 1) % SYMPATHETIC_MAX_DELAY_SAMPLES;
        lp_out
    }
}

#[derive(Debug, Clone)]
pub struct SympatheticResonanceBank {
    strings: [OpenStringResonator; MAX_STRUM_STRINGS],
    freqs_hz: [f32; MAX_STRUM_STRINGS],
    string_count: usize,
    sample_rate: f32,
    decay_seconds: f32,
    mix_smoother: ParamSmoother,
    energy_rms_state: f64,
}

impl SympatheticResonanceBank {
    pub fn new(sample_rate: f32) -> Self {
        let safe_sr = sanitize_sample_rate(sample_rate);
        let mut bank = Self {
            strings: core::array::from_fn(|_| OpenStringResonator::new()),
            freqs_hz: DEFAULT_OPEN_STRING_FREQS_HZ,
            string_count: 6,
            sample_rate: safe_sr,
            decay_seconds: 1.8,
            mix_smoother: ParamSmoother::new(0.18, 12.0, f64::from(safe_sr)),
            energy_rms_state: 0.0,
        };
        bank.reconfigure_strings();
        bank
    }

    pub fn reset(&mut self) {
        for resonator in &mut self.strings {
            resonator.reset();
        }
        let target_mix = self.mix_smoother.target();
        self.mix_smoother.reset(target_mix);
        self.energy_rms_state = 0.0;
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        let safe_sr = sanitize_sample_rate(sample_rate);
        let current_mix = self.mix_smoother.target();
        self.sample_rate = safe_sr;
        self.mix_smoother = ParamSmoother::new(current_mix, 12.0, f64::from(safe_sr));
        self.reconfigure_strings();
    }

    pub fn set_open_string_frequencies(
        &mut self,
        string_count: u8,
        freqs_hz: [f32; MAX_STRUM_STRINGS],
    ) {
        self.string_count = usize::from(string_count).clamp(1, MAX_STRUM_STRINGS);
        self.freqs_hz = freqs_hz;
        self.reconfigure_strings();
    }

    pub fn set_params(&mut self, mix: f32, decay_seconds: f32) {
        let safe_mix = if mix.is_finite() {
            f64::from(mix.clamp(0.0, 1.0))
        } else {
            0.0
        };
        self.mix_smoother.set_target(safe_mix);

        let safe_decay = if decay_seconds.is_finite() {
            decay_seconds.clamp(0.05, 8.0)
        } else {
            1.8
        };
        if (self.decay_seconds - safe_decay).abs() > 1e-6 {
            self.decay_seconds = safe_decay;
            self.reconfigure_strings();
        }
    }

    #[inline]
    pub fn process_stereo_sample(&mut self, in_left: f64, in_right: f64) -> (f64, f64) {
        let mix = self.mix_smoother.next();
        let excitation = 0.5 * (in_left + in_right);
        let active_count = self.string_count.max(1);
        let coupling_gain = 0.085 / (active_count as f64).sqrt();

        let mut res_l = 0.0_f64;
        let mut res_r = 0.0_f64;

        for (idx, resonator) in self.strings.iter_mut().enumerate().take(active_count) {
            let out = resonator.process_sample(excitation, coupling_gain);
            let pan = if active_count <= 1 {
                0.0
            } else {
                let norm = (idx as f64) / ((active_count - 1) as f64);
                (norm * 2.0 - 1.0) * 0.35
            };
            let gain_l = 0.5 * (1.0 - pan);
            let gain_r = 0.5 * (1.0 + pan);
            res_l += out * gain_l;
            res_r += out * gain_r;
        }

        let res_energy = 0.5 * (res_l * res_l + res_r * res_r);
        self.energy_rms_state = flush_denormal(self.energy_rms_state * 0.995 + res_energy * 0.005);

        let out_l = flush_denormal(in_left + res_l * mix);
        let out_r = flush_denormal(in_right + res_r * mix);
        (out_l, out_r)
    }

    pub fn current_energy(&self) -> f32 {
        self.energy_rms_state.max(0.0).sqrt() as f32
    }

    fn reconfigure_strings(&mut self) {
        for idx in 0..MAX_STRUM_STRINGS {
            let active = idx < self.string_count;
            let freq = self.freqs_hz[idx];
            self.strings[idx].configure(freq, self.sample_rate, self.decay_seconds, active);
        }
    }
}

fn sanitize_sample_rate(sample_rate: f32) -> f32 {
    if sample_rate.is_finite() && sample_rate >= 8_000.0 {
        sample_rate.min(384_000.0)
    } else {
        48_000.0
    }
}
