use super::enf_tracker::EnfQuadratureTracker;
use super::notch_bank::{ForensicBrickwallLimiter, HarmonicNotchBank, SpeechBandFilter};
use super::params::{
    ForensicAuditionMode, ForensicEnfDspError, ForensicEnfEnhanceRtConfig,
    ForensicEnfEnhanceRtTelemetry, MAX_FORENSIC_RT_BLOCK_FRAMES, linear_to_dbfs, sanitize_sample,
    validate_config,
};

fn mode_weights(mode: ForensicAuditionMode) -> [f32; 3] {
    match mode {
        ForensicAuditionMode::OriginalReadOnly => [1.0, 0.0, 0.0],
        ForensicAuditionMode::EnhancedSpeech => [0.0, 1.0, 0.0],
        ForensicAuditionMode::IsolatedEnfHumMonitor => [0.0, 0.0, 1.0],
    }
}

pub struct ForensicEnfEnhanceRtProcessor {
    sample_rate_hz: f32,
    config: ForensicEnfEnhanceRtConfig,
    processed_frames: u64,
    notch_bank: HarmonicNotchBank,
    speech_filter: SpeechBandFilter,
    limiter: ForensicBrickwallLimiter,
    enf_tracker: EnfQuadratureTracker,
    current_weights: [f32; 3],
    target_weights: [f32; 3],
    crossfade_step: f32,
}

impl ForensicEnfEnhanceRtProcessor {
    pub fn new(config: ForensicEnfEnhanceRtConfig) -> Result<Self, ForensicEnfDspError> {
        validate_config(config)?;
        let initial_weights = mode_weights(config.audition_mode);
        let crossfade_step = compute_crossfade_step(config.sample_rate_hz, config.ab_crossfade_ms);
        Ok(Self {
            sample_rate_hz: config.sample_rate_hz,
            config,
            processed_frames: 0,
            notch_bank: HarmonicNotchBank::new(
                config.sample_rate_hz,
                config.nominal_grid_hz,
                config.notch_harmonics,
                config.notch_q,
                config.notch_enabled,
            ),
            speech_filter: SpeechBandFilter::new(
                config.sample_rate_hz,
                config.speech_hpf_hz,
                config.speech_lpf_hz,
                config.presence_boost_db,
            ),
            limiter: ForensicBrickwallLimiter::new(config.sample_rate_hz, config.limiter_enabled),
            enf_tracker: EnfQuadratureTracker::new(config.sample_rate_hz, config.nominal_grid_hz),
            current_weights: initial_weights,
            target_weights: initial_weights,
            crossfade_step,
        })
    }

    pub fn update_config(
        &mut self,
        config: ForensicEnfEnhanceRtConfig,
    ) -> Result<(), ForensicEnfDspError> {
        validate_config(config)?;
        let sr_changed = (self.sample_rate_hz - config.sample_rate_hz).abs() > 1.0e-3;
        self.sample_rate_hz = config.sample_rate_hz;
        self.config = config;
        self.notch_bank.configure(
            config.sample_rate_hz,
            config.nominal_grid_hz,
            config.notch_harmonics,
            config.notch_q,
            config.notch_enabled,
        );
        self.speech_filter.configure(
            config.sample_rate_hz,
            config.speech_hpf_hz,
            config.speech_lpf_hz,
            config.presence_boost_db,
        );
        self.limiter
            .configure(config.sample_rate_hz, config.limiter_enabled);
        self.enf_tracker
            .configure(config.sample_rate_hz, config.nominal_grid_hz);
        self.target_weights = mode_weights(config.audition_mode);
        self.crossfade_step = compute_crossfade_step(config.sample_rate_hz, config.ab_crossfade_ms);
        if config.ab_crossfade_ms <= 0.0 {
            self.current_weights = self.target_weights;
        }
        if sr_changed {
            self.reset();
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        self.processed_frames = 0;
        self.notch_bank.reset();
        self.speech_filter.reset();
        self.limiter.reset();
        self.enf_tracker.reset();
        self.current_weights = mode_weights(self.config.audition_mode);
        self.target_weights = self.current_weights;
    }

    pub fn process_mono_block_rt(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<ForensicEnfEnhanceRtTelemetry, ForensicEnfDspError> {
        if input.len() != output.len() || input.len() > MAX_FORENSIC_RT_BLOCK_FRAMES {
            return Err(ForensicEnfDspError::BufferShapeMismatch);
        }

        let frames = input.len();
        let mut input_sum_sq = 0.0_f64;
        let mut output_sum_sq = 0.0_f64;
        let mut max_gr_db = 0.0_f32;
        let mut sanitized_count = 0_u32;

        let mut i = 0usize;
        while i < frames {
            let (clean_in, was_sanitized) = sanitize_sample(input[i]);
            if was_sanitized {
                sanitized_count = sanitized_count.saturating_add(1);
            }
            let x64 = clean_in as f64;
            input_sum_sq += x64 * x64;

            let isolated_hum = self.enf_tracker.process_sample(x64) as f32;
            let notched = self.notch_bank.process_sample(x64);
            let focused = self.speech_filter.process_sample(notched) as f32;
            let (enhanced, gr_db) = self.limiter.process_sample(focused);
            if gr_db > max_gr_db {
                max_gr_db = gr_db;
            }

            let step = self.crossfade_step;
            let mut ch = 0usize;
            while ch < 3 {
                let cur = self.current_weights[ch];
                let tgt = self.target_weights[ch];
                let diff = tgt - cur;
                if diff.abs() <= step {
                    self.current_weights[ch] = tgt;
                } else if diff > 0.0 {
                    self.current_weights[ch] = cur + step;
                } else {
                    self.current_weights[ch] = cur - step;
                }
                ch += 1;
            }

            let mixed = self.current_weights[0] * clean_in
                + self.current_weights[1] * enhanced
                + self.current_weights[2] * isolated_hum;
            let (clean_out, out_sanitized) = sanitize_sample(mixed);
            if out_sanitized {
                sanitized_count = sanitized_count.saturating_add(1);
            }
            output[i] = clean_out;
            let y64 = clean_out as f64;
            output_sum_sq += y64 * y64;
            i += 1;
        }

        self.processed_frames = self.processed_frames.saturating_add(frames as u64);

        let inv_n = if frames > 0 {
            1.0 / (frames as f64)
        } else {
            0.0
        };
        let in_rms = (input_sum_sq * inv_n).sqrt() as f32;
        let out_rms = (output_sum_sq * inv_n).sqrt() as f32;

        Ok(ForensicEnfEnhanceRtTelemetry {
            estimated_enf_hz: self.enf_tracker.estimated_enf_hz(),
            enf_deviation_mhz: self.enf_tracker.deviation_mhz(),
            enf_carrier_snr_db: self.enf_tracker.carrier_snr_db(),
            input_rms_dbfs: linear_to_dbfs(in_rms),
            output_rms_dbfs: linear_to_dbfs(out_rms),
            limiter_gain_reduction_db: max_gr_db,
            sanitized_sample_count: sanitized_count,
            processed_frames: self.processed_frames,
        })
    }

    pub fn render_offline_reference(
        config: ForensicEnfEnhanceRtConfig,
        input: &[f32],
    ) -> Result<(Vec<f32>, ForensicEnfEnhanceRtTelemetry), ForensicEnfDspError> {
        let mut processor = Self::new(config)?;
        let mut rendered = vec![0.0_f32; input.len()];
        let mut last_telemetry = ForensicEnfEnhanceRtTelemetry {
            estimated_enf_hz: config.nominal_grid_hz,
            enf_deviation_mhz: 0.0,
            enf_carrier_snr_db: -60.0,
            input_rms_dbfs: -120.0,
            output_rms_dbfs: -120.0,
            limiter_gain_reduction_db: 0.0,
            sanitized_sample_count: 0,
            processed_frames: 0,
        };
        let mut total_sanitized = 0_u32;
        let mut max_gr_db = 0.0_f32;
        let mut in_sum_sq = 0.0_f64;
        let mut out_sum_sq = 0.0_f64;

        let mut offset = 0usize;
        while offset < input.len() {
            let end = (offset + MAX_FORENSIC_RT_BLOCK_FRAMES).min(input.len());
            let tel =
                processor.process_mono_block_rt(&input[offset..end], &mut rendered[offset..end])?;
            total_sanitized = total_sanitized.saturating_add(tel.sanitized_sample_count);
            if tel.limiter_gain_reduction_db > max_gr_db {
                max_gr_db = tel.limiter_gain_reduction_db;
            }
            last_telemetry = tel;
            offset = end;
        }

        let mut i = 0usize;
        while i < input.len() {
            let (xs, _) = sanitize_sample(input[i]);
            let ys = rendered[i];
            in_sum_sq += (xs as f64) * (xs as f64);
            out_sum_sq += (ys as f64) * (ys as f64);
            i += 1;
        }

        if !input.is_empty() {
            let inv_n = 1.0 / (input.len() as f64);
            last_telemetry.input_rms_dbfs = linear_to_dbfs((in_sum_sq * inv_n).sqrt() as f32);
            last_telemetry.output_rms_dbfs = linear_to_dbfs((out_sum_sq * inv_n).sqrt() as f32);
        }
        last_telemetry.sanitized_sample_count = total_sanitized;
        last_telemetry.limiter_gain_reduction_db = max_gr_db;

        Ok((rendered, last_telemetry))
    }
}

fn compute_crossfade_step(sample_rate_hz: f32, ab_crossfade_ms: f32) -> f32 {
    if ab_crossfade_ms <= 0.0 {
        1.0
    } else {
        let frames = (sample_rate_hz * ab_crossfade_ms * 0.001).max(1.0);
        1.0 / frames
    }
}
