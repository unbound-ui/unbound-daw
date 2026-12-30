use std::f64::consts::PI;

use crate::smoother::ParamSmoother;
use crate::{BLOCK_FRAMES, DeterministicRng, RenderSeed};

use super::fft_cepstrum::{
    CEPSTRUM_FFT_SIZE, CEPSTRUM_HOP_SIZE, CepstralFormantShaper, CepstralScratch, Radix2Fft1024,
};
use super::psola_core::{PSOLA_LOOKAHEAD, PsolaSharedAnalysis, PsolaVoice};
use super::telemetry::{
    FORMANT_ENVELOPE_BINS, HarmonyVoiceDspParams, TelemetryTracker, VOCAL_PSOLA_VOICE_COUNT,
    VocalFormantPsolaParams, VocalFormantTelemetry, sanitize_f32, sanitize_f64, sanitize_param,
    soft_limit_f64,
};
use super::unvoiced_passthrough::UnvoicedPassthroughDetector;

const PSOLA_LATENCY_FRAMES: usize = PSOLA_LOOKAHEAD * 2;
const TOTAL_LATENCY_FRAMES: usize = PSOLA_LATENCY_FRAMES + CEPSTRUM_FFT_SIZE;
const SMOOTH_TAU_MS: f64 = 10.0;
const MAX_MICRO_DELAY_MS: f32 = 50.0;

#[derive(Debug, Clone)]
struct FractionalDelayLine {
    buf: Vec<f64>,
    mask: usize,
    write_pos: usize,
    max_delay_samples: usize,
}

impl FractionalDelayLine {
    fn new(min_capacity: usize) -> Self {
        let cap = (min_capacity.max(16)).next_power_of_two();
        Self {
            buf: vec![0.0_f64; cap],
            mask: cap - 1,
            write_pos: 0,
            max_delay_samples: cap - 2,
        }
    }

    fn reset(&mut self) {
        self.buf.fill(0.0);
        self.write_pos = 0;
    }

    #[inline]
    fn push(&mut self, sample: f64) {
        self.buf[self.write_pos & self.mask] = sanitize_f64(sample);
        self.write_pos = self.write_pos.wrapping_add(1);
    }

    #[inline]
    fn read_fixed(&self, delay_samples: usize) -> f64 {
        let d = delay_samples.min(self.max_delay_samples);
        let idx = self.write_pos.wrapping_sub(d + 1) & self.mask;
        self.buf[idx]
    }

    #[inline]
    fn read_fractional(&self, delay_samples: f64) -> f64 {
        let d = delay_samples.clamp(0.0, self.max_delay_samples as f64);
        let d0 = d.floor() as usize;
        let d1 = (d0 + 1).min(self.max_delay_samples);
        let frac = d - (d0 as f64);
        let s0 = self.buf[self.write_pos.wrapping_sub(d0 + 1) & self.mask];
        let s1 = self.buf[self.write_pos.wrapping_sub(d1 + 1) & self.mask];
        sanitize_f64(s0 + (s1 - s0) * frac)
    }
}

#[derive(Debug, Clone)]
struct HarmonyVoiceChannel {
    psola: PsolaVoice,
    shaper: CepstralFormantShaper,
    micro_delay: FractionalDelayLine,
    enabled: bool,
    enable_smoother: ParamSmoother,
    pitch_cents: ParamSmoother,
    formant_cents: ParamSmoother,
    gain_linear: ParamSmoother,
    pan: ParamSmoother,
    micro_delay_ms: ParamSmoother,
}

impl HarmonyVoiceChannel {
    fn new(sample_rate_hz: f64, defaults: &HarmonyVoiceDspParams) -> Self {
        let max_delay = ((MAX_MICRO_DELAY_MS as f64) * 0.001 * sample_rate_hz).ceil() as usize + 16;
        let init_enable = if defaults.enabled { 1.0 } else { 0.0 };
        Self {
            psola: PsolaVoice::new(),
            shaper: CepstralFormantShaper::new(),
            micro_delay: FractionalDelayLine::new(max_delay),
            enabled: defaults.enabled,
            enable_smoother: ParamSmoother::new(init_enable, SMOOTH_TAU_MS, sample_rate_hz),
            pitch_cents: ParamSmoother::new(
                sanitize_param(defaults.pitch_shift_cents, -2400.0, 2400.0, 0.0),
                SMOOTH_TAU_MS,
                sample_rate_hz,
            ),
            formant_cents: ParamSmoother::new(
                sanitize_param(defaults.formant_shift_cents, -1200.0, 1200.0, 0.0),
                SMOOTH_TAU_MS,
                sample_rate_hz,
            ),
            gain_linear: ParamSmoother::new(
                sanitize_param(defaults.gain_linear, 0.0, 4.0, 0.5),
                SMOOTH_TAU_MS,
                sample_rate_hz,
            ),
            pan: ParamSmoother::new(
                sanitize_param(defaults.pan, -1.0, 1.0, 0.0),
                SMOOTH_TAU_MS,
                sample_rate_hz,
            ),
            micro_delay_ms: ParamSmoother::new(
                sanitize_param(defaults.micro_delay_ms, 0.0, MAX_MICRO_DELAY_MS, 0.0),
                SMOOTH_TAU_MS,
                sample_rate_hz,
            ),
        }
    }

    fn reset(&mut self) {
        self.psola.reset();
        self.shaper.reset();
        self.micro_delay.reset();
        self.enable_smoother
            .reset(if self.enabled { 1.0 } else { 0.0 });
        self.pitch_cents.reset(self.pitch_cents.target());
        self.formant_cents.reset(self.formant_cents.target());
        self.gain_linear.reset(self.gain_linear.target());
        self.pan.reset(self.pan.target());
        self.micro_delay_ms.reset(self.micro_delay_ms.target());
    }

    fn set_params(&mut self, params: &HarmonyVoiceDspParams) {
        self.enabled = params.enabled;
        self.enable_smoother
            .set_target(if params.enabled { 1.0 } else { 0.0 });
        self.pitch_cents.set_target(sanitize_param(
            params.pitch_shift_cents,
            -2400.0,
            2400.0,
            0.0,
        ));
        self.formant_cents.set_target(sanitize_param(
            params.formant_shift_cents,
            -1200.0,
            1200.0,
            0.0,
        ));
        self.gain_linear
            .set_target(sanitize_param(params.gain_linear, 0.0, 4.0, 0.5));
        self.pan
            .set_target(sanitize_param(params.pan, -1.0, 1.0, 0.0));
        self.micro_delay_ms.set_target(sanitize_param(
            params.micro_delay_ms,
            0.0,
            MAX_MICRO_DELAY_MS,
            0.0,
        ));
    }

    #[inline]
    fn is_active(&self) -> bool {
        self.enabled || self.enable_smoother.current() > 1e-6
    }
}

#[derive(Debug, Clone)]
pub struct VocalFormantPsolaEngine {
    sample_rate_hz: f64,
    max_block_frames: usize,
    rng: DeterministicRng,
    sample_counter: u64,
    fft: Radix2Fft1024,
    cepstral_scratch: CepstralScratch,
    psola_analysis: PsolaSharedAnalysis,
    lead_psola: PsolaVoice,
    lead_shaper: CepstralFormantShaper,
    dry_delay: FractionalDelayLine,
    dry_cepstrum_ring: Vec<f64>,
    dry_cepstrum_write: usize,
    dry_cepstrum_mask: usize,
    unvoiced_detector: UnvoicedPassthroughDetector,
    voices: Vec<HarmonyVoiceChannel>,
    telemetry: TelemetryTracker,
    telemetry_env_scratch: [f32; FORMANT_ENVELOPE_BINS],
    lead_pitch_cents: ParamSmoother,
    lead_formant_cents: ParamSmoother,
    formant_preserve: ParamSmoother,
    unvoiced_amount: ParamSmoother,
    zcr_threshold: ParamSmoother,
    hfr_threshold: ParamSmoother,
    lead_gain: ParamSmoother,
    dry_wet: ParamSmoother,
}

impl VocalFormantPsolaEngine {
    pub fn new(sample_rate: f32, max_block_frames: usize, seed: RenderSeed) -> Self {
        let sr = if sample_rate.is_finite() && sample_rate >= 8000.0 {
            sample_rate as f64
        } else {
            48_000.0
        };
        let defaults = VocalFormantPsolaParams::default();
        let cepstrum_ring_len = CEPSTRUM_FFT_SIZE * 2;
        let mut voices = Vec::with_capacity(VOCAL_PSOLA_VOICE_COUNT);
        for voice_cfg in &defaults.voices {
            voices.push(HarmonyVoiceChannel::new(sr, voice_cfg));
        }

        Self {
            sample_rate_hz: sr,
            max_block_frames: max_block_frames.max(1),
            rng: DeterministicRng::from_seed(seed),
            sample_counter: 0,
            fft: Radix2Fft1024::new(),
            cepstral_scratch: CepstralScratch::new(),
            psola_analysis: PsolaSharedAnalysis::new(sr),
            lead_psola: PsolaVoice::new(),
            lead_shaper: CepstralFormantShaper::new(),
            dry_delay: FractionalDelayLine::new(TOTAL_LATENCY_FRAMES + 32),
            dry_cepstrum_ring: vec![0.0_f64; cepstrum_ring_len],
            dry_cepstrum_write: 0,
            dry_cepstrum_mask: cepstrum_ring_len - 1,
            unvoiced_detector: UnvoicedPassthroughDetector::new(sr),
            voices,
            telemetry: TelemetryTracker::new(sr),
            telemetry_env_scratch: [0.0_f32; FORMANT_ENVELOPE_BINS],
            lead_pitch_cents: ParamSmoother::new(
                defaults.lead_pitch_shift_cents as f64,
                SMOOTH_TAU_MS,
                sr,
            ),
            lead_formant_cents: ParamSmoother::new(
                defaults.lead_formant_shift_cents as f64,
                SMOOTH_TAU_MS,
                sr,
            ),
            formant_preserve: ParamSmoother::new(
                defaults.formant_preserve_amount as f64,
                SMOOTH_TAU_MS,
                sr,
            ),
            unvoiced_amount: ParamSmoother::new(
                defaults.unvoiced_passthrough_amount as f64,
                SMOOTH_TAU_MS,
                sr,
            ),
            zcr_threshold: ParamSmoother::new(
                defaults.sibilance_zcr_threshold as f64,
                SMOOTH_TAU_MS,
                sr,
            ),
            hfr_threshold: ParamSmoother::new(
                defaults.sibilance_hfr_threshold as f64,
                SMOOTH_TAU_MS,
                sr,
            ),
            lead_gain: ParamSmoother::new(defaults.lead_gain_linear as f64, SMOOTH_TAU_MS, sr),
            dry_wet: ParamSmoother::new(defaults.dry_wet as f64, SMOOTH_TAU_MS, sr),
        }
    }

    pub fn reset(&mut self, seed: RenderSeed) {
        self.rng = DeterministicRng::from_seed(seed);
        self.sample_counter = 0;
        self.cepstral_scratch.reset();
        self.psola_analysis.reset();
        self.lead_psola.reset();
        self.lead_shaper.reset();
        self.dry_delay.reset();
        self.dry_cepstrum_ring.fill(0.0);
        self.dry_cepstrum_write = 0;
        self.unvoiced_detector.reset();
        for voice in &mut self.voices {
            voice.reset();
        }
        self.telemetry.reset();
        self.telemetry_env_scratch.fill(0.0);
        self.lead_pitch_cents.reset(self.lead_pitch_cents.target());
        self.lead_formant_cents
            .reset(self.lead_formant_cents.target());
        self.formant_preserve.reset(self.formant_preserve.target());
        self.unvoiced_amount.reset(self.unvoiced_amount.target());
        self.zcr_threshold.reset(self.zcr_threshold.target());
        self.hfr_threshold.reset(self.hfr_threshold.target());
        self.lead_gain.reset(self.lead_gain.target());
        self.dry_wet.reset(self.dry_wet.target());
    }

    pub fn set_params(&mut self, params: &VocalFormantPsolaParams) {
        self.lead_pitch_cents.set_target(sanitize_param(
            params.lead_pitch_shift_cents,
            -2400.0,
            2400.0,
            0.0,
        ));
        self.lead_formant_cents.set_target(sanitize_param(
            params.lead_formant_shift_cents,
            -1200.0,
            1200.0,
            0.0,
        ));
        self.formant_preserve.set_target(sanitize_param(
            params.formant_preserve_amount,
            0.0,
            1.0,
            1.0,
        ));
        self.unvoiced_amount.set_target(sanitize_param(
            params.unvoiced_passthrough_amount,
            0.0,
            1.0,
            0.85,
        ));
        self.zcr_threshold.set_target(sanitize_param(
            params.sibilance_zcr_threshold,
            0.02,
            0.95,
            0.16,
        ));
        self.hfr_threshold.set_target(sanitize_param(
            params.sibilance_hfr_threshold,
            0.02,
            0.95,
            0.32,
        ));
        self.lead_gain
            .set_target(sanitize_param(params.lead_gain_linear, 0.0, 4.0, 1.0));
        self.dry_wet
            .set_target(sanitize_param(params.dry_wet, 0.0, 1.0, 1.0));
        for (voice, cfg) in self.voices.iter_mut().zip(params.voices.iter()) {
            voice.set_params(cfg);
        }
    }

    pub fn latency_frames(&self) -> usize {
        let _ = self.max_block_frames;
        TOTAL_LATENCY_FRAMES
    }

    pub fn process_block(&mut self, in_mono: &[f32], out_left: &mut [f32], out_right: &mut [f32]) {
        let frames = in_mono.len().min(out_left.len()).min(out_right.len());
        for i in 0..frames {
            let (l, r) = self.process_sample(in_mono[i]);
            out_left[i] = l;
            out_right[i] = r;
        }
        for sample in out_left.iter_mut().skip(frames) {
            *sample = 0.0;
        }
        for sample in out_right.iter_mut().skip(frames) {
            *sample = 0.0;
        }
    }

    pub fn process_offline(
        &mut self,
        in_mono: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) {
        let total = in_mono.len().min(out_left.len()).min(out_right.len());
        let mut offset = 0usize;
        while offset < total {
            let end = (offset + BLOCK_FRAMES).min(total);
            self.process_block(
                &in_mono[offset..end],
                &mut out_left[offset..end],
                &mut out_right[offset..end],
            );
            offset = end;
        }
        for sample in out_left.iter_mut().skip(total) {
            *sample = 0.0;
        }
        for sample in out_right.iter_mut().skip(total) {
            *sample = 0.0;
        }
    }

    pub fn telemetry_snapshot(&self) -> VocalFormantTelemetry {
        self.telemetry.snapshot()
    }

    #[inline]
    fn process_sample(&mut self, input_f32: f32) -> (f32, f32) {
        let clean_in = if input_f32.is_finite() {
            sanitize_f64(input_f32 as f64)
        } else {
            0.0
        };
        let _ = self.rng;

        let lead_pitch_cents = self.lead_pitch_cents.next();
        let lead_formant_cents = self.lead_formant_cents.next();
        let preserve_amount = self.formant_preserve.next().clamp(0.0, 1.0);
        let unvoiced_amt = self.unvoiced_amount.next().clamp(0.0, 1.0);
        let zcr_thr = self.zcr_threshold.next();
        let hfr_thr = self.hfr_threshold.next();
        let lead_gain = self.lead_gain.next();
        let dry_wet = self.dry_wet.next().clamp(0.0, 1.0);

        self.dry_delay.push(clean_in);
        let dry_psola_aligned = self.dry_delay.read_fixed(PSOLA_LATENCY_FRAMES);
        let dry_total_aligned = self.dry_delay.read_fixed(TOTAL_LATENCY_FRAMES);

        self.dry_cepstrum_ring[self.dry_cepstrum_write & self.dry_cepstrum_mask] =
            dry_psola_aligned;
        self.dry_cepstrum_write = self.dry_cepstrum_write.wrapping_add(1);

        self.psola_analysis.push_sample(clean_in);

        let lead_pitch_ratio = 2.0_f64.powf(lead_pitch_cents / 1200.0);
        let lead_psola_out = self
            .lead_psola
            .process_sample(&self.psola_analysis, lead_pitch_ratio);
        self.lead_shaper.push_sample(lead_psola_out);

        let mut voice_pitch_ratios = [1.0_f64; VOCAL_PSOLA_VOICE_COUNT];
        let mut voice_formant_ratios = [1.0_f64; VOCAL_PSOLA_VOICE_COUNT];
        let mut voice_enable_gains = [0.0_f64; VOCAL_PSOLA_VOICE_COUNT];
        let mut voice_gains = [0.0_f64; VOCAL_PSOLA_VOICE_COUNT];
        let mut voice_pans = [0.0_f64; VOCAL_PSOLA_VOICE_COUNT];
        let mut voice_delays_ms = [0.0_f64; VOCAL_PSOLA_VOICE_COUNT];
        let mut voice_active = [false; VOCAL_PSOLA_VOICE_COUNT];

        for i in 0..VOCAL_PSOLA_VOICE_COUNT {
            let voice = &mut self.voices[i];
            let en_g = voice.enable_smoother.next();
            let v_pitch_cents = voice.pitch_cents.next();
            let v_formant_cents = voice.formant_cents.next();
            let v_gain = voice.gain_linear.next();
            let v_pan = voice.pan.next();
            let v_delay = voice.micro_delay_ms.next();
            let active = voice.is_active();

            voice_enable_gains[i] = en_g;
            voice_pitch_ratios[i] = 2.0_f64.powf(v_pitch_cents / 1200.0);
            voice_formant_ratios[i] = 2.0_f64.powf(v_formant_cents / 1200.0);
            voice_gains[i] = v_gain;
            voice_pans[i] = v_pan;
            voice_delays_ms[i] = v_delay;
            voice_active[i] = active;

            let psola_sample = if active {
                voice
                    .psola
                    .process_sample(&self.psola_analysis, voice_pitch_ratios[i])
            } else {
                0.0
            };
            voice.shaper.push_sample(psola_sample);
        }

        self.sample_counter = self.sample_counter.wrapping_add(1);
        if self.sample_counter.is_multiple_of(CEPSTRUM_HOP_SIZE as u64) {
            self.psola_analysis.analyze_pitch();
            self.cepstral_scratch.analyze_dry_frame(
                &self.fft,
                &self.dry_cepstrum_ring,
                self.dry_cepstrum_write,
                self.dry_cepstrum_mask,
            );
            self.cepstral_scratch
                .build_telemetry_envelope(self.sample_rate_hz, &mut self.telemetry_env_scratch);
            self.telemetry
                .update_formant_envelope(&self.telemetry_env_scratch);

            let lead_user_formant = 2.0_f64.powf(lead_formant_cents / 1200.0);
            let lead_eff_formant = lead_pitch_ratio.powf(1.0 - preserve_amount) * lead_user_formant;
            self.lead_shaper.process_hop(
                &self.fft,
                &mut self.cepstral_scratch,
                lead_eff_formant,
                true,
            );

            for i in 0..VOCAL_PSOLA_VOICE_COUNT {
                if voice_active[i] {
                    let v_eff_formant =
                        voice_pitch_ratios[i].powf(1.0 - preserve_amount) * voice_formant_ratios[i];
                    self.voices[i].shaper.process_hop(
                        &self.fft,
                        &mut self.cepstral_scratch,
                        v_eff_formant,
                        true,
                    );
                }
            }
        }

        let lead_shaped = self.lead_shaper.pop_sample();
        let unvoiced_mask = self.unvoiced_detector.process_sample(
            dry_total_aligned,
            zcr_thr,
            hfr_thr,
            unvoiced_amt,
        );
        let lead_blended =
            sanitize_f64(lead_shaped * (1.0 - unvoiced_mask) + dry_total_aligned * unvoiced_mask);
        let lead_scaled = sanitize_f64(lead_blended * lead_gain);

        let mut mix_l = lead_scaled;
        let mut mix_r = lead_scaled;
        let mut voice_rms_samples = [0.0_f64; VOCAL_PSOLA_VOICE_COUNT];
        let voice_sibilance_duck = 1.0 - 0.65 * unvoiced_mask;

        for i in 0..VOCAL_PSOLA_VOICE_COUNT {
            let shaped = self.voices[i].shaper.pop_sample();
            self.voices[i].micro_delay.push(shaped);
            let delay_samples = voice_delays_ms[i] * 0.001 * self.sample_rate_hz;
            let delayed = self.voices[i].micro_delay.read_fractional(delay_samples);
            let v_mono = sanitize_f64(
                delayed * voice_enable_gains[i] * voice_gains[i] * voice_sibilance_duck,
            );
            voice_rms_samples[i] = v_mono;
            let angle = (voice_pans[i].clamp(-1.0, 1.0) + 1.0) * 0.25 * PI;
            mix_l = sanitize_f64(mix_l + v_mono * angle.cos());
            mix_r = sanitize_f64(mix_r + v_mono * angle.sin());
        }

        let out_l_raw = dry_total_aligned * (1.0 - dry_wet) + mix_l * dry_wet;
        let out_r_raw = dry_total_aligned * (1.0 - dry_wet) + mix_r * dry_wet;
        let out_l = sanitize_f32(soft_limit_f64(out_l_raw) as f32);
        let out_r = sanitize_f32(soft_limit_f64(out_r_raw) as f32);

        self.telemetry.update_sample(
            lead_scaled,
            &voice_rms_samples,
            self.psola_analysis.detected_f0_hz(),
            lead_pitch_ratio,
            unvoiced_mask,
        );

        (out_l, out_r)
    }
}
