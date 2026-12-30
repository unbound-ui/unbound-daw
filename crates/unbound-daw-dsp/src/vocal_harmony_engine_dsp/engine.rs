use std::f64::consts::PI;

use crate::smoother::{ParamSmoother, flush_denormal};

use super::config::{
    BreathProtectionConfig, DEFAULT_PARAM_SMOOTH_TAU_MS, HumanizeConfig, MAX_HARMONY_VOICES,
    VocalHarmonyConfig, VocalHarmonyTelemetrySnapshot, VoiceParams,
};
use super::delay_spatial::{FractionalDelayLine, soft_limit};
use super::error::VocalHarmonyError;
use super::fft::{FFT_SIZE, FftPlan, HOP_SIZE, SPECTRUM_BINS, wrap_phase};
use super::formant::FormantShaper;
use super::sibilance::SibilanceDetector;
use super::voice::HarmonyVoiceState;

const ANALYSIS_DRY_LATENCY_SAMPLES: usize = FFT_SIZE - HOP_SIZE + 1;

#[derive(Debug, Clone)]
pub struct VocalHarmonyEngine {
    config: VocalHarmonyConfig,
    fft: FftPlan,
    formant_shaper: FormantShaper,
    sibilance_detector: SibilanceDetector,
    voices: Vec<HarmonyVoiceState>,
    input_ring: Vec<f64>,
    input_write_pos: usize,
    hop_counter: usize,
    dry_align_delay: FractionalDelayLine,
    windowed_frame: Vec<f64>,
    analysis_re: Vec<f64>,
    analysis_im: Vec<f64>,
    analysis_mag: Vec<f64>,
    analysis_prev_phase: Vec<f64>,
    analysis_true_freq: Vec<f64>,
    dry_mix_smoother: ParamSmoother,
    wet_mix_smoother: ParamSmoother,
    bypass_weight_smoother: ParamSmoother,
    f32_in_scratch: Vec<f64>,
    f32_out_l_scratch: Vec<f64>,
    f32_out_r_scratch: Vec<f64>,
    selected_telemetry_voice: usize,
    telemetry: VocalHarmonyTelemetrySnapshot,
}

impl VocalHarmonyEngine {
    pub fn new(config: VocalHarmonyConfig) -> Result<Self, VocalHarmonyError> {
        config.validate()?;
        let normalized = config.normalized();
        let sr = normalized.sample_rate_hz;
        let fft = FftPlan::new(FFT_SIZE);
        let formant_shaper = FormantShaper::new(normalized.lpc_order);
        let sibilance_detector = SibilanceDetector::new(sr);

        let any_solo = normalized
            .voices
            .iter()
            .any(|v| v.enabled && v.solo && !v.mute);
        let mut voices = Vec::with_capacity(MAX_HARMONY_VOICES);
        for i in 0..MAX_HARMONY_VOICES {
            let v = normalized.voices[i];
            let effective_active = Self::compute_effective_active(v, any_solo);
            voices.push(HarmonyVoiceState::new(
                i,
                sr,
                v,
                normalized.humanize.seed,
                effective_active,
            ));
        }

        let selected_telemetry_voice = normalized
            .voices
            .iter()
            .position(|v| v.enabled && !v.mute)
            .unwrap_or(0);

        let mut engine = Self {
            dry_mix_smoother: ParamSmoother::new(
                normalized.dry_mix,
                DEFAULT_PARAM_SMOOTH_TAU_MS,
                sr,
            ),
            wet_mix_smoother: ParamSmoother::new(
                normalized.wet_mix,
                DEFAULT_PARAM_SMOOTH_TAU_MS,
                sr,
            ),
            bypass_weight_smoother: ParamSmoother::new(0.0, 4.0, sr),
            f32_in_scratch: vec![0.0; normalized.max_block_frames],
            f32_out_l_scratch: vec![0.0; normalized.max_block_frames],
            f32_out_r_scratch: vec![0.0; normalized.max_block_frames],
            config: normalized,
            fft,
            formant_shaper,
            sibilance_detector,
            voices,
            input_ring: vec![0.0; FFT_SIZE],
            input_write_pos: 0,
            hop_counter: 0,
            dry_align_delay: FractionalDelayLine::new(ANALYSIS_DRY_LATENCY_SAMPLES + 4),
            windowed_frame: vec![0.0; FFT_SIZE],
            analysis_re: vec![0.0; FFT_SIZE],
            analysis_im: vec![0.0; FFT_SIZE],
            analysis_mag: vec![0.0; SPECTRUM_BINS],
            analysis_prev_phase: vec![0.0; SPECTRUM_BINS],
            analysis_true_freq: vec![0.0; SPECTRUM_BINS],
            selected_telemetry_voice,
            telemetry: VocalHarmonyTelemetrySnapshot::default(),
        };
        engine.refresh_telemetry_metadata();
        Ok(engine)
    }

    pub const fn latency_samples(&self) -> usize {
        ANALYSIS_DRY_LATENCY_SAMPLES
    }

    pub const fn config(&self) -> &VocalHarmonyConfig {
        &self.config
    }

    pub const fn telemetry_snapshot(&self) -> VocalHarmonyTelemetrySnapshot {
        self.telemetry
    }

    pub fn set_selected_telemetry_voice(
        &mut self,
        voice_index: usize,
    ) -> Result<(), VocalHarmonyError> {
        if voice_index >= MAX_HARMONY_VOICES {
            return Err(VocalHarmonyError::InvalidVoiceIndex { voice_index });
        }
        self.selected_telemetry_voice = voice_index;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.formant_shaper.reset();
        self.sibilance_detector.reset();
        let any_solo = self.any_voice_solo();
        for i in 0..MAX_HARMONY_VOICES {
            let active = Self::compute_effective_active(self.config.voices[i], any_solo);
            self.voices[i].reset(self.config.humanize.seed, active);
        }
        self.input_ring.fill(0.0);
        self.input_write_pos = 0;
        self.hop_counter = 0;
        self.dry_align_delay.reset();
        self.windowed_frame.fill(0.0);
        self.analysis_re.fill(0.0);
        self.analysis_im.fill(0.0);
        self.analysis_mag.fill(0.0);
        self.analysis_prev_phase.fill(0.0);
        self.analysis_true_freq.fill(0.0);
        self.dry_mix_smoother.reset(self.config.dry_mix);
        self.wet_mix_smoother.reset(self.config.wet_mix);
        self.bypass_weight_smoother.reset(0.0);
        self.telemetry = VocalHarmonyTelemetrySnapshot::default();
        self.refresh_telemetry_metadata();
    }

    pub fn set_voice_params(
        &mut self,
        voice_index: usize,
        params: VoiceParams,
    ) -> Result<(), VocalHarmonyError> {
        if voice_index >= MAX_HARMONY_VOICES {
            return Err(VocalHarmonyError::InvalidVoiceIndex { voice_index });
        }
        self.config.voices[voice_index] = params.clamped();
        let any_solo = self.any_voice_solo();
        for i in 0..MAX_HARMONY_VOICES {
            let active = Self::compute_effective_active(self.config.voices[i], any_solo);
            if i == voice_index {
                self.voices[i].set_params(self.config.voices[i], active);
            } else {
                self.voices[i].set_effective_active(active);
            }
        }
        self.refresh_telemetry_metadata();
        Ok(())
    }

    pub fn set_breath_protection(&mut self, breath_protection: BreathProtectionConfig) {
        self.config.breath_protection = breath_protection.clamped();
    }

    pub fn set_humanize(&mut self, humanize: HumanizeConfig) {
        self.config.humanize = humanize.clamped();
    }

    pub fn set_dry_wet_mix(&mut self, dry_mix: f64, wet_mix: f64) {
        let dry = if dry_mix.is_finite() {
            dry_mix.clamp(0.0, 2.0)
        } else {
            self.config.dry_mix
        };
        let wet = if wet_mix.is_finite() {
            wet_mix.clamp(0.0, 2.0)
        } else {
            self.config.wet_mix
        };
        self.config.dry_mix = dry;
        self.config.wet_mix = wet;
        self.dry_mix_smoother.set_target(dry);
        self.wet_mix_smoother.set_target(wet);
    }

    pub fn process_block(
        &mut self,
        input_mono: &[f64],
        out_left: &mut [f64],
        out_right: &mut [f64],
    ) -> Result<VocalHarmonyTelemetrySnapshot, VocalHarmonyError> {
        let frames = input_mono.len();
        if out_left.len() != frames || out_right.len() != frames {
            return Err(VocalHarmonyError::BufferLengthMismatch {
                input_len: frames,
                out_left_len: out_left.len(),
                out_right_len: out_right.len(),
            });
        }
        if frames == 0 {
            return Ok(self.telemetry);
        }
        self.process_samples_inner(input_mono, out_left, out_right);
        Ok(self.telemetry)
    }

    pub fn process_block_f32(
        &mut self,
        input_mono: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<VocalHarmonyTelemetrySnapshot, VocalHarmonyError> {
        let frames = input_mono.len();
        if out_left.len() != frames || out_right.len() != frames {
            return Err(VocalHarmonyError::BufferLengthMismatch {
                input_len: frames,
                out_left_len: out_left.len(),
                out_right_len: out_right.len(),
            });
        }
        if frames > self.config.max_block_frames {
            return Err(VocalHarmonyError::BlockExceedsMaxFrames {
                frames,
                max_block_frames: self.config.max_block_frames,
            });
        }
        if frames == 0 {
            return Ok(self.telemetry);
        }
        for i in 0..frames {
            let s = f64::from(input_mono[i]);
            self.f32_in_scratch[i] = if s.is_finite() { s } else { 0.0 };
        }
        let mut idx = 0usize;
        while idx < frames {
            let x = self.f32_in_scratch[idx];
            let (l, r) = self.process_single_sample(x);
            self.f32_out_l_scratch[idx] = l;
            self.f32_out_r_scratch[idx] = r;
            idx += 1;
        }
        for i in 0..frames {
            out_left[i] = self.f32_out_l_scratch[i] as f32;
            out_right[i] = self.f32_out_r_scratch[i] as f32;
        }
        self.update_telemetry_levels();
        Ok(self.telemetry)
    }

    pub fn render_offline(
        &mut self,
        input_mono: &[f64],
    ) -> Result<(Vec<f64>, Vec<f64>, VocalHarmonyTelemetrySnapshot), VocalHarmonyError> {
        self.reset();
        let mut out_left = vec![0.0_f64; input_mono.len()];
        let mut out_right = vec![0.0_f64; input_mono.len()];
        let snapshot = self.process_block(input_mono, &mut out_left, &mut out_right)?;
        Ok((out_left, out_right, snapshot))
    }

    fn process_samples_inner(
        &mut self,
        input_mono: &[f64],
        out_left: &mut [f64],
        out_right: &mut [f64],
    ) {
        let frames = input_mono.len();
        for i in 0..frames {
            let (l, r) = self.process_single_sample(input_mono[i]);
            out_left[i] = l;
            out_right[i] = r;
        }
        self.update_telemetry_levels();
    }

    #[inline]
    fn process_single_sample(&mut self, raw_sample: f64) -> (f64, f64) {
        let sample = if raw_sample.is_finite() {
            flush_denormal(raw_sample)
        } else {
            0.0
        };

        let dry_mix = self.dry_mix_smoother.next();
        let wet_mix = self.wet_mix_smoother.next();
        let bypass_weight = self.bypass_weight_smoother.next().clamp(0.0, 1.0);
        let humanize = self.config.humanize;

        for voice in &mut self.voices {
            voice.advance_sample_controls(&humanize);
        }

        self.input_ring[self.input_write_pos] = sample;
        self.input_write_pos += 1;
        if self.input_write_pos >= FFT_SIZE {
            self.input_write_pos = 0;
        }
        self.dry_align_delay.push(sample);
        self.sibilance_detector.push_sample(sample);

        self.hop_counter += 1;
        if self.hop_counter >= HOP_SIZE {
            self.hop_counter = 0;
            self.process_stft_hop();
        }

        let aligned_dry = self
            .dry_align_delay
            .read_integer(ANALYSIS_DRY_LATENCY_SAMPLES);

        let mut wet_l = 0.0_f64;
        let mut wet_r = 0.0_f64;
        for voice in &mut self.voices {
            let (vl, vr) = voice.pull_stereo_sample(bypass_weight, &humanize);
            wet_l += vl;
            wet_r += vr;
        }

        let effective_dry_mix = if self.config.lead_dry_protect {
            dry_mix
        } else {
            dry_mix * (1.0 - 0.5 * bypass_weight)
        };
        let sibilance_dry_boost = if self.config.breath_protection.enabled {
            bypass_weight * self.config.breath_protection.unvoiced_dry_mix * wet_mix * 0.5
        } else {
            0.0
        };
        let dry_contrib = aligned_dry * (effective_dry_mix + sibilance_dry_boost);
        let out_l = soft_limit(dry_contrib + wet_l * wet_mix);
        let out_r = soft_limit(dry_contrib + wet_r * wet_mix);
        (out_l, out_r)
    }

    fn process_stft_hop(&mut self) {
        let window = self.fft.hann_window();
        for i in 0..FFT_SIZE {
            let idx = (self.input_write_pos + i) % FFT_SIZE;
            let w_sample = flush_denormal(self.input_ring[idx] * window[i]);
            self.windowed_frame[i] = w_sample;
            self.analysis_re[i] = w_sample;
            self.analysis_im[i] = 0.0;
        }

        self.fft
            .forward(&mut self.analysis_re, &mut self.analysis_im);

        let expected_phase_step = 2.0 * PI * (HOP_SIZE as f64) / (FFT_SIZE as f64);
        let inv_phase_step = (FFT_SIZE as f64) / (2.0 * PI * (HOP_SIZE as f64));
        for k in 0..SPECTRUM_BINS {
            let re = self.analysis_re[k];
            let im = self.analysis_im[k];
            let mag = flush_denormal((re * re + im * im).sqrt());
            let phase = im.atan2(re);
            let delta =
                wrap_phase(phase - self.analysis_prev_phase[k] - expected_phase_step * (k as f64));
            self.analysis_prev_phase[k] = phase;
            self.analysis_mag[k] = mag;
            self.analysis_true_freq[k] = (k as f64) + delta * inv_phase_step;
        }

        let sib_activity = self
            .sibilance_detector
            .analyze_frame(&self.analysis_mag, &self.config.breath_protection);
        let target_bypass = if self.config.breath_protection.enabled {
            (sib_activity * self.config.breath_protection.sibilance_bypass_amount).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.bypass_weight_smoother.set_target(target_bypass);
        self.telemetry.sibilance_bypass_active = target_bypass as f32;

        self.formant_shaper
            .extract_dry_envelope(&self.windowed_frame, &self.fft);
        FormantShaper::write_telemetry_envelope(
            self.formant_shaper.dry_envelope(),
            &mut self.telemetry.dry_formant_env,
        );

        let humanize = self.config.humanize;
        for voice in &mut self.voices {
            voice.synthesize_hop(
                &self.analysis_mag,
                &self.analysis_true_freq,
                &mut self.formant_shaper,
                &self.fft,
                &humanize,
            );
        }

        let sel_idx = self.selected_telemetry_voice.min(MAX_HARMONY_VOICES - 1);
        let sel_formant = self.voices[sel_idx].current_effective_formant_cents(&humanize);
        let sel_throat = self.voices[sel_idx].current_throat_ratio();
        let warped = self
            .formant_shaper
            .compute_warped_envelope(sel_formant, sel_throat);
        FormantShaper::write_telemetry_envelope(warped, &mut self.telemetry.shifted_formant_env);
    }

    fn update_telemetry_levels(&mut self) {
        for i in 0..MAX_HARMONY_VOICES {
            self.telemetry.voice_rms_db[i] = self.voices[i].rms_db();
        }
    }

    fn refresh_telemetry_metadata(&mut self) {
        let any_solo = self.any_voice_solo();
        for i in 0..MAX_HARMONY_VOICES {
            let v = self.config.voices[i];
            let active = Self::compute_effective_active(v, any_solo);
            self.telemetry.active_midi_notes[i] = if active { v.target_midi_note } else { 0 };
        }
    }

    fn any_voice_solo(&self) -> bool {
        self.config
            .voices
            .iter()
            .any(|v| v.enabled && v.solo && !v.mute)
    }

    #[inline]
    const fn compute_effective_active(v: VoiceParams, any_solo: bool) -> bool {
        if !v.enabled || v.mute {
            false
        } else if any_solo {
            v.solo
        } else {
            true
        }
    }
}
