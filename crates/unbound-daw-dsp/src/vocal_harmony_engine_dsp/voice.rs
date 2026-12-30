use std::f64::consts::PI;

use crate::smoother::{ParamSmoother, flush_denormal};
use crate::{DeterministicRng, RenderSeed};

use super::config::{
    DEFAULT_PARAM_SMOOTH_TAU_MS, HumanizeConfig, MAX_MICRO_DELAY_MS, VoiceParams, db_to_linear,
    linear_rms_to_db,
};
use super::delay_spatial::{DepthHighShelf, FractionalDelayLine, equal_power_pan, soft_limit};
use super::fft::{FFT_SIZE, FftPlan, HOP_SIZE, OLA_NORM_FACTOR, SPECTRUM_BINS, wrap_phase};
use super::formant::FormantShaper;

#[derive(Debug, Clone)]
pub struct HarmonyVoiceState {
    voice_index: usize,
    sample_rate_hz: f64,
    params: VoiceParams,
    pitch_smoother: ParamSmoother,
    formant_smoother: ParamSmoother,
    throat_smoother: ParamSmoother,
    pan_smoother: ParamSmoother,
    depth_smoother: ParamSmoother,
    gain_smoother: ParamSmoother,
    delay_ms_smoother: ParamSmoother,
    active_gate_smoother: ParamSmoother,
    rng: DeterministicRng,
    mod_pitch_cur: f64,
    mod_pitch_target: f64,
    mod_timing_cur: f64,
    mod_timing_target: f64,
    mod_formant_cur: f64,
    mod_formant_target: f64,
    mod_phase: f64,
    synth_phase: Vec<f64>,
    shifted_mag: Vec<f64>,
    shifted_freq: Vec<f64>,
    shifted_peak_mag: Vec<f64>,
    fft_re: Vec<f64>,
    fft_im: Vec<f64>,
    ola_ring: Vec<f64>,
    ola_read_pos: usize,
    delay_line: FractionalDelayLine,
    depth_shelf: DepthHighShelf,
    rms_energy_sq: f64,
    rms_coeff: f64,
}

impl HarmonyVoiceState {
    pub fn new(
        voice_index: usize,
        sample_rate_hz: f64,
        params: VoiceParams,
        seed: RenderSeed,
        effective_active: bool,
    ) -> Self {
        let clamped = params.clamped();
        let max_delay_samples =
            ((MAX_MICRO_DELAY_MS + 25.0) * 0.001 * sample_rate_hz).ceil() as usize + 8;
        let rms_coeff = 1.0 - (-1.0 / (0.040 * sample_rate_hz).max(1.0)).exp();
        let gate_init = if effective_active { 1.0 } else { 0.0 };

        let mut rng = DeterministicRng::derive(seed, (voice_index as u64).wrapping_add(1));
        let mod_pitch_target = rng.next_f64_bipolar();
        let mod_timing_target = rng.next_f64_unit();
        let mod_formant_target = rng.next_f64_bipolar();

        Self {
            voice_index,
            sample_rate_hz,
            params: clamped,
            pitch_smoother: ParamSmoother::new(
                clamped.pitch_shift_cents,
                DEFAULT_PARAM_SMOOTH_TAU_MS,
                sample_rate_hz,
            ),
            formant_smoother: ParamSmoother::new(
                clamped.formant_shift_cents,
                DEFAULT_PARAM_SMOOTH_TAU_MS,
                sample_rate_hz,
            ),
            throat_smoother: ParamSmoother::new(
                clamped.throat_length_ratio,
                DEFAULT_PARAM_SMOOTH_TAU_MS,
                sample_rate_hz,
            ),
            pan_smoother: ParamSmoother::new(
                clamped.pan,
                DEFAULT_PARAM_SMOOTH_TAU_MS,
                sample_rate_hz,
            ),
            depth_smoother: ParamSmoother::new(
                clamped.depth,
                DEFAULT_PARAM_SMOOTH_TAU_MS,
                sample_rate_hz,
            ),
            gain_smoother: ParamSmoother::new(
                db_to_linear(clamped.gain_db),
                DEFAULT_PARAM_SMOOTH_TAU_MS,
                sample_rate_hz,
            ),
            delay_ms_smoother: ParamSmoother::new(
                clamped.micro_delay_ms,
                DEFAULT_PARAM_SMOOTH_TAU_MS,
                sample_rate_hz,
            ),
            active_gate_smoother: ParamSmoother::new(gate_init, 8.0, sample_rate_hz),
            rng,
            mod_pitch_cur: 0.0,
            mod_pitch_target,
            mod_timing_cur: 0.0,
            mod_timing_target,
            mod_formant_cur: 0.0,
            mod_formant_target,
            mod_phase: 0.0,
            synth_phase: vec![0.0; SPECTRUM_BINS],
            shifted_mag: vec![0.0; SPECTRUM_BINS],
            shifted_freq: vec![0.0; SPECTRUM_BINS],
            shifted_peak_mag: vec![0.0; SPECTRUM_BINS],
            fft_re: vec![0.0; FFT_SIZE],
            fft_im: vec![0.0; FFT_SIZE],
            ola_ring: vec![0.0; FFT_SIZE * 2],
            ola_read_pos: 0,
            delay_line: FractionalDelayLine::new(max_delay_samples),
            depth_shelf: DepthHighShelf::new(sample_rate_hz),
            rms_energy_sq: 0.0,
            rms_coeff,
        }
    }

    pub fn reset(&mut self, seed: RenderSeed, effective_active: bool) {
        let clamped = self.params.clamped();
        self.pitch_smoother.reset(clamped.pitch_shift_cents);
        self.formant_smoother.reset(clamped.formant_shift_cents);
        self.throat_smoother.reset(clamped.throat_length_ratio);
        self.pan_smoother.reset(clamped.pan);
        self.depth_smoother.reset(clamped.depth);
        self.gain_smoother.reset(db_to_linear(clamped.gain_db));
        self.delay_ms_smoother.reset(clamped.micro_delay_ms);
        self.active_gate_smoother
            .reset(if effective_active { 1.0 } else { 0.0 });

        self.rng = DeterministicRng::derive(seed, (self.voice_index as u64).wrapping_add(1));
        self.mod_pitch_cur = 0.0;
        self.mod_pitch_target = self.rng.next_f64_bipolar();
        self.mod_timing_cur = 0.0;
        self.mod_timing_target = self.rng.next_f64_unit();
        self.mod_formant_cur = 0.0;
        self.mod_formant_target = self.rng.next_f64_bipolar();
        self.mod_phase = 0.0;

        self.synth_phase.fill(0.0);
        self.shifted_mag.fill(0.0);
        self.shifted_freq.fill(0.0);
        self.shifted_peak_mag.fill(0.0);
        self.fft_re.fill(0.0);
        self.fft_im.fill(0.0);
        self.ola_ring.fill(0.0);
        self.ola_read_pos = 0;
        self.delay_line.reset();
        self.depth_shelf.reset();
        self.rms_energy_sq = 0.0;
    }

    pub fn set_params(&mut self, params: VoiceParams, effective_active: bool) {
        let clamped = params.clamped();
        self.params = clamped;
        self.pitch_smoother.set_target(clamped.pitch_shift_cents);
        self.formant_smoother
            .set_target(clamped.formant_shift_cents);
        self.throat_smoother.set_target(clamped.throat_length_ratio);
        self.pan_smoother.set_target(clamped.pan);
        self.depth_smoother.set_target(clamped.depth);
        self.gain_smoother.set_target(db_to_linear(clamped.gain_db));
        self.delay_ms_smoother.set_target(clamped.micro_delay_ms);
        self.active_gate_smoother
            .set_target(if effective_active { 1.0 } else { 0.0 });
    }

    pub fn set_effective_active(&mut self, effective_active: bool) {
        self.active_gate_smoother
            .set_target(if effective_active { 1.0 } else { 0.0 });
    }

    pub const fn params(&self) -> VoiceParams {
        self.params
    }

    pub fn is_audibly_active(&self) -> bool {
        self.active_gate_smoother.current() > 1e-4 || self.active_gate_smoother.target() > 1e-4
    }

    #[inline]
    pub fn advance_sample_controls(&mut self, humanize: &HumanizeConfig) {
        self.pitch_smoother.next();
        self.formant_smoother.next();
        self.throat_smoother.next();
        self.pan_smoother.next();
        self.depth_smoother.next();
        self.gain_smoother.next();
        self.delay_ms_smoother.next();
        self.active_gate_smoother.next();

        let phase_inc = humanize.mod_rate_hz / self.sample_rate_hz;
        self.mod_phase += phase_inc;
        if self.mod_phase >= 1.0 {
            self.mod_phase -= 1.0;
            self.mod_pitch_target = self.rng.next_f64_bipolar();
            self.mod_timing_target = self.rng.next_f64_unit();
            self.mod_formant_target = self.rng.next_f64_bipolar();
        }
        let mod_alpha = (phase_inc * 6.0).clamp(1e-5, 0.05);
        self.mod_pitch_cur = flush_denormal(
            self.mod_pitch_cur + (self.mod_pitch_target - self.mod_pitch_cur) * mod_alpha,
        );
        self.mod_timing_cur = flush_denormal(
            self.mod_timing_cur + (self.mod_timing_target - self.mod_timing_cur) * mod_alpha,
        );
        self.mod_formant_cur = flush_denormal(
            self.mod_formant_cur + (self.mod_formant_target - self.mod_formant_cur) * mod_alpha,
        );
    }

    pub fn current_effective_formant_cents(&self, humanize: &HumanizeConfig) -> f64 {
        (self.formant_smoother.current() + self.mod_formant_cur * humanize.formant_drift_cents)
            .clamp(-1_200.0, 1_200.0)
    }

    pub fn current_throat_ratio(&self) -> f64 {
        self.throat_smoother.current().clamp(0.5, 2.0)
    }

    pub fn synthesize_hop(
        &mut self,
        analysis_mag: &[f64],
        analysis_true_freq: &[f64],
        formant_shaper: &mut FormantShaper,
        fft: &FftPlan,
        humanize: &HumanizeConfig,
    ) {
        if !self.is_audibly_active() {
            return;
        }

        let pitch_cents = (self.pitch_smoother.current()
            + self.mod_pitch_cur * humanize.pitch_cents_spread)
            .clamp(-2_400.0, 2_400.0);
        let pitch_ratio = 2.0_f64.powf(pitch_cents / 1200.0);
        let formant_cents = self.current_effective_formant_cents(humanize);
        let throat_ratio = self.current_throat_ratio();

        for k in 0..SPECTRUM_BINS {
            self.shifted_mag[k] = 0.0;
            self.shifted_freq[k] = k as f64;
            self.shifted_peak_mag[k] = 0.0;
        }

        let max_bin = SPECTRUM_BINS - 1;
        for k in 1..max_bin {
            let mag = analysis_mag[k];
            if mag <= 1e-12 {
                continue;
            }
            let target_f = (k as f64) * pitch_ratio;
            let dst = target_f.round() as usize;
            if dst >= 1 && dst < max_bin {
                self.shifted_mag[dst] += mag;
                if mag > self.shifted_peak_mag[dst] {
                    self.shifted_peak_mag[dst] = mag;
                    self.shifted_freq[dst] = analysis_true_freq[k] * pitch_ratio;
                }
            }
        }
        self.shifted_mag[0] = analysis_mag[0];
        self.shifted_mag[max_bin] = analysis_mag[max_bin];

        let _ = formant_shaper.compute_warped_envelope(formant_cents, throat_ratio);
        let warped_env = formant_shaper.warped_envelope();
        let mut pre_energy = 1e-12_f64;
        let mut post_energy = 1e-12_f64;
        for k in 1..max_bin {
            let m = self.shifted_mag[k];
            if m <= 1e-12 {
                continue;
            }
            pre_energy += m * m;
            let src_bin = (k as f64) / pitch_ratio;
            let dry_at_src = formant_shaper.sample_dry_envelope(src_bin).max(1e-4);
            let target_env = warped_env[k].max(1e-4);
            let env_gain = (target_env / dry_at_src).clamp(0.125, 4.0);
            let shaped = m * env_gain;
            self.shifted_mag[k] = shaped;
            post_energy += shaped * shaped;
        }

        let energy_comp = (pre_energy / post_energy).sqrt().clamp(0.25, 2.0);
        let phase_step = 2.0 * PI * (HOP_SIZE as f64) / (FFT_SIZE as f64);

        for k in 0..SPECTRUM_BINS {
            let mag = flush_denormal(self.shifted_mag[k] * energy_comp);
            let next_phase = wrap_phase(self.synth_phase[k] + phase_step * self.shifted_freq[k]);
            self.synth_phase[k] = next_phase;
            self.fft_re[k] = flush_denormal(mag * next_phase.cos());
            self.fft_im[k] = flush_denormal(mag * next_phase.sin());
        }
        self.fft_im[0] = 0.0;
        self.fft_im[max_bin] = 0.0;

        for k in 1..max_bin {
            let mirror = FFT_SIZE - k;
            self.fft_re[mirror] = self.fft_re[k];
            self.fft_im[mirror] = -self.fft_im[k];
        }

        fft.inverse(&mut self.fft_re, &mut self.fft_im);

        let window = fft.hann_window();
        let ring_len = self.ola_ring.len();
        let inv_norm = 1.0 / OLA_NORM_FACTOR;
        for i in 0..FFT_SIZE {
            let idx = (self.ola_read_pos + i) % ring_len;
            let sample = flush_denormal(self.fft_re[i] * window[i] * inv_norm);
            self.ola_ring[idx] = flush_denormal(self.ola_ring[idx] + sample);
        }
    }

    #[inline]
    pub fn pull_stereo_sample(
        &mut self,
        sibilance_bypass_weight: f64,
        humanize: &HumanizeConfig,
    ) -> (f64, f64) {
        let raw_ola = self.ola_ring[self.ola_read_pos];
        self.ola_ring[self.ola_read_pos] = 0.0;
        self.ola_read_pos += 1;
        if self.ola_read_pos >= self.ola_ring.len() {
            self.ola_read_pos = 0;
        }

        let gate = self.active_gate_smoother.current();
        let wet_scale = (1.0 - sibilance_bypass_weight).clamp(0.0, 1.0);
        let limited_voice = soft_limit(raw_ola * wet_scale * gate);
        self.delay_line.push(limited_voice);

        let delay_ms = (self.delay_ms_smoother.current()
            + self.mod_timing_cur * humanize.timing_ms_spread)
            .clamp(0.0, MAX_MICRO_DELAY_MS + 20.0);
        let delay_samples = 1.0 + delay_ms * 0.001 * self.sample_rate_hz;
        let delayed = self.delay_line.read_lagrange3(delay_samples);

        let depth = self.depth_smoother.current();
        let filtered = self.depth_shelf.process(delayed, depth);
        let gained = flush_denormal(filtered * self.gain_smoother.current());

        self.rms_energy_sq = flush_denormal(
            self.rms_energy_sq + (gained * gained - self.rms_energy_sq) * self.rms_coeff,
        );

        let (pan_l, pan_r) = equal_power_pan(self.pan_smoother.current());
        (
            flush_denormal(gained * pan_l),
            flush_denormal(gained * pan_r),
        )
    }

    pub fn rms_db(&self) -> f32 {
        linear_rms_to_db(self.rms_energy_sq.sqrt())
    }
}
