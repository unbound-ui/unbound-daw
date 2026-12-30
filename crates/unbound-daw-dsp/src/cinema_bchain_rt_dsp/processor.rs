use super::filters::{ApproxCWeightingFilter, BiquadFilter, LinkwitzRiley4LowPass};
use super::params::{
    CINEMA_PEQ_BANDS_PER_CHANNEL, CinemaBChainDspError, CinemaBChainRtConfig,
    CinemaBChainRtTelemetry, MAX_CINEMA_DELAY_MS, MAX_CINEMA_RT_BLOCK_FRAMES,
    MAX_CINEMA_RT_CHANNELS, PinkNoiseTestMode, db_to_linear, linear_to_db_floor, validate_config,
};
use super::pink_noise::PinkNoiseSource;

const LFE_LR4_CUTOFF_HZ: f32 = 120.0;

#[inline]
fn sanitize_input_sample(sample: f32, sanitized_count: &mut u32) -> f32 {
    if !sample.is_finite() || (sample != 0.0 && (sample.is_subnormal() || sample.abs() < 1e-24)) {
        *sanitized_count = sanitized_count.saturating_add(1);
        0.0
    } else {
        sample
    }
}

pub struct CinemaBChainRtProcessor {
    sample_rate_hz: f32,
    channel_count: usize,
    max_delay_samples: usize,
    config: CinemaBChainRtConfig,
    delay_lines: Vec<Vec<f32>>,
    delay_write_pos: [usize; MAX_CINEMA_RT_CHANNELS],
    peq_filters: [[BiquadFilter; CINEMA_PEQ_BANDS_PER_CHANNEL]; MAX_CINEMA_RT_CHANNELS],
    shelf_filters: [BiquadFilter; MAX_CINEMA_RT_CHANNELS],
    lfe_filters: [LinkwitzRiley4LowPass; MAX_CINEMA_RT_CHANNELS],
    c_weight_filters: [ApproxCWeightingFilter; MAX_CINEMA_RT_CHANNELS],
    noise_source: PinkNoiseSource,
    processed_frames: u64,
}

impl CinemaBChainRtProcessor {
    pub fn new(config: CinemaBChainRtConfig) -> Result<Self, CinemaBChainDspError> {
        validate_config(&config)?;
        let max_delay_samples = ((config.sample_rate_hz * MAX_CINEMA_DELAY_MS / 1000.0).ceil()
            as usize)
            .saturating_add(4);
        let delay_lines = vec![vec![0.0_f32; max_delay_samples]; config.channel_count];
        let noise_source = PinkNoiseSource::new(config.sample_rate_hz, config.noise_mode);
        let mut proc = Self {
            sample_rate_hz: config.sample_rate_hz,
            channel_count: config.channel_count,
            max_delay_samples,
            config,
            delay_lines,
            delay_write_pos: [0; MAX_CINEMA_RT_CHANNELS],
            peq_filters: [[BiquadFilter::identity(); CINEMA_PEQ_BANDS_PER_CHANNEL];
                MAX_CINEMA_RT_CHANNELS],
            shelf_filters: [BiquadFilter::identity(); MAX_CINEMA_RT_CHANNELS],
            lfe_filters: [LinkwitzRiley4LowPass::new(); MAX_CINEMA_RT_CHANNELS],
            c_weight_filters: [ApproxCWeightingFilter::new(); MAX_CINEMA_RT_CHANNELS],
            noise_source,
            processed_frames: 0,
        };
        proc.reconfigure_filters();
        Ok(proc)
    }

    pub fn update_config(
        &mut self,
        config: CinemaBChainRtConfig,
    ) -> Result<(), CinemaBChainDspError> {
        validate_config(&config)?;
        let required_delay = ((config.sample_rate_hz * MAX_CINEMA_DELAY_MS / 1000.0).ceil()
            as usize)
            .saturating_add(4);
        if config.channel_count != self.channel_count || required_delay > self.max_delay_samples {
            self.delay_lines = vec![vec![0.0_f32; required_delay]; config.channel_count];
            self.max_delay_samples = required_delay;
            self.delay_write_pos = [0; MAX_CINEMA_RT_CHANNELS];
        }
        self.sample_rate_hz = config.sample_rate_hz;
        self.channel_count = config.channel_count;
        self.config = config;
        self.noise_source
            .configure(self.sample_rate_hz, self.config.noise_mode);
        self.reconfigure_filters();
        Ok(())
    }

    pub fn reset(&mut self) {
        let mut ch = 0usize;
        while ch < self.delay_lines.len() {
            let line = &mut self.delay_lines[ch];
            let mut idx = 0usize;
            while idx < line.len() {
                line[idx] = 0.0;
                idx += 1;
            }
            ch += 1;
        }
        self.delay_write_pos = [0; MAX_CINEMA_RT_CHANNELS];
        ch = 0;
        while ch < MAX_CINEMA_RT_CHANNELS {
            let mut band = 0usize;
            while band < CINEMA_PEQ_BANDS_PER_CHANNEL {
                self.peq_filters[ch][band].reset();
                band += 1;
            }
            self.shelf_filters[ch].reset();
            self.lfe_filters[ch].reset();
            self.c_weight_filters[ch].reset();
            ch += 1;
        }
        self.noise_source.reset();
        self.processed_frames = 0;
    }

    fn reconfigure_filters(&mut self) {
        let mut ch = 0usize;
        while ch < self.channel_count {
            let ch_cfg = &self.config.channels[ch];
            let mut band = 0usize;
            while band < CINEMA_PEQ_BANDS_PER_CHANNEL {
                let peq = &ch_cfg.peq_bands[band];
                if peq.enabled && !self.config.bypass_all_eq {
                    self.peq_filters[ch][band].set_peaking(
                        self.sample_rate_hz,
                        peq.freq_hz,
                        peq.gain_db,
                        peq.q_factor,
                    );
                } else {
                    self.peq_filters[ch][band].set_identity();
                }
                band += 1;
            }
            if !self.config.bypass_all_eq {
                self.shelf_filters[ch].set_high_shelf(
                    self.sample_rate_hz,
                    ch_cfg.screen_hf_shelf_hz,
                    ch_cfg.screen_hf_shelf_db,
                );
            } else {
                self.shelf_filters[ch].set_identity();
            }
            self.lfe_filters[ch].configure(self.sample_rate_hz, LFE_LR4_CUTOFF_HZ);
            self.c_weight_filters[ch].configure(self.sample_rate_hz);
            ch += 1;
        }
    }

    pub fn process_block_rt(
        &mut self,
        inputs: &[&[f32]],
        outputs: &mut [&mut [f32]],
    ) -> Result<CinemaBChainRtTelemetry, CinemaBChainDspError> {
        if inputs.len() != self.channel_count || outputs.len() != self.channel_count {
            return Err(CinemaBChainDspError::BufferShapeMismatch);
        }
        let frames = inputs[0].len();
        if frames > MAX_CINEMA_RT_BLOCK_FRAMES {
            return Err(CinemaBChainDspError::BufferShapeMismatch);
        }
        let mut ch = 0usize;
        while ch < self.channel_count {
            if inputs[ch].len() != frames || outputs[ch].len() != frames {
                return Err(CinemaBChainDspError::BufferShapeMismatch);
            }
            ch += 1;
        }

        let mut telemetry =
            CinemaBChainRtTelemetry::empty(self.channel_count, self.processed_frames);
        if frames == 0 {
            return Ok(telemetry);
        }

        let noise_active = self.config.noise_mode != PinkNoiseTestMode::Off;
        let noise_target = self.config.noise_target_channel;
        let noise_rms_lin = db_to_linear(self.config.noise_level_dbfs);
        let delay_len = self.max_delay_samples;
        let inv_frames = 1.0_f32 / (frames as f32);

        let mut channel_trim_lin = [1.0_f32; MAX_CINEMA_RT_CHANNELS];
        let mut channel_delay_int = [0usize; MAX_CINEMA_RT_CHANNELS];
        let mut channel_delay_frac = [0.0_f32; MAX_CINEMA_RT_CHANNELS];
        let mut sum_sq_c = [0.0_f32; MAX_CINEMA_RT_CHANNELS];
        let mut peak_lin = [0.0_f32; MAX_CINEMA_RT_CHANNELS];

        ch = 0;
        while ch < self.channel_count {
            let ch_cfg = &self.config.channels[ch];
            let base_gain = if ch_cfg.muted {
                0.0
            } else {
                db_to_linear(ch_cfg.trim_db)
            };
            channel_trim_lin[ch] = if ch_cfg.is_lfe_channel {
                base_gain * db_to_linear(ch_cfg.lfe_inband_boost_db)
            } else {
                base_gain
            };
            let delay_samples = (ch_cfg.delay_ms * self.sample_rate_hz / 1000.0)
                .clamp(0.0, (delay_len.saturating_sub(2)) as f32);
            let int_delay = delay_samples.floor() as usize;
            channel_delay_int[ch] = int_delay;
            channel_delay_frac[ch] = delay_samples - (int_delay as f32);
            ch += 1;
        }

        let mut frame = 0usize;
        while frame < frames {
            let noise_sample = if noise_active {
                self.noise_source.next_sample(noise_rms_lin)
            } else {
                0.0
            };

            ch = 0;
            while ch < self.channel_count {
                let raw_in =
                    sanitize_input_sample(inputs[ch][frame], &mut telemetry.sanitized_sample_count);
                let mut sample = if noise_active && ch == noise_target {
                    raw_in + noise_sample
                } else {
                    raw_in
                };

                let ch_cfg = &self.config.channels[ch];
                if !self.config.bypass_all_eq {
                    let mut band = 0usize;
                    while band < CINEMA_PEQ_BANDS_PER_CHANNEL {
                        sample = self.peq_filters[ch][band].process(sample);
                        band += 1;
                    }
                    sample = self.shelf_filters[ch].process(sample);
                }

                if ch_cfg.is_lfe_channel {
                    sample = self.lfe_filters[ch].process(sample);
                }

                sample *= channel_trim_lin[ch];

                let line = &mut self.delay_lines[ch];
                let w = self.delay_write_pos[ch];
                line[w] = sample;

                let int_d = channel_delay_int[ch];
                let frac = channel_delay_frac[ch];
                let delayed = if int_d == 0 && frac == 0.0 {
                    sample
                } else {
                    let idx0 = if w >= int_d {
                        w - int_d
                    } else {
                        w + delay_len - int_d
                    };
                    let idx1 = if idx0 == 0 { delay_len - 1 } else { idx0 - 1 };
                    line[idx0] + (line[idx1] - line[idx0]) * frac
                };
                let next_w = w + 1;
                self.delay_write_pos[ch] = if next_w >= delay_len { 0 } else { next_w };

                let safe_out =
                    sanitize_input_sample(delayed, &mut telemetry.sanitized_sample_count);
                outputs[ch][frame] = safe_out;

                let abs_out = safe_out.abs();
                if abs_out > peak_lin[ch] {
                    peak_lin[ch] = abs_out;
                }
                let weighted = self.c_weight_filters[ch].process(safe_out);
                sum_sq_c[ch] += weighted * weighted;

                ch += 1;
            }

            frame += 1;
        }

        self.processed_frames = self.processed_frames.saturating_add(frames as u64);
        telemetry.processed_frames = self.processed_frames;

        ch = 0;
        while ch < self.channel_count {
            let rms_c = (sum_sq_c[ch] * inv_frames).sqrt();
            telemetry.channel_rms_dbc_approx[ch] = linear_to_db_floor(rms_c, -120.0);
            telemetry.channel_peak_linear[ch] = peak_lin[ch];
            ch += 1;
        }

        Ok(telemetry)
    }

    pub fn render_offline_reference(
        config: CinemaBChainRtConfig,
        inputs: &[&[f32]],
    ) -> Result<(Vec<Vec<f32>>, CinemaBChainRtTelemetry), CinemaBChainDspError> {
        let mut proc = Self::new(config)?;
        if inputs.len() != config.channel_count {
            return Err(CinemaBChainDspError::BufferShapeMismatch);
        }
        let total_frames = inputs[0].len();
        let mut ch = 0usize;
        while ch < config.channel_count {
            if inputs[ch].len() != total_frames {
                return Err(CinemaBChainDspError::BufferShapeMismatch);
            }
            ch += 1;
        }

        let mut rendered = vec![vec![0.0_f32; total_frames]; config.channel_count];
        let mut telemetry = CinemaBChainRtTelemetry::empty(config.channel_count, 0);
        if total_frames == 0 {
            return Ok((rendered, telemetry));
        }

        let mut sum_sq_accum = [0.0_f64; MAX_CINEMA_RT_CHANNELS];
        let mut peak_accum = [0.0_f32; MAX_CINEMA_RT_CHANNELS];
        let mut sanitized_accum = 0u32;

        let mut offset = 0usize;
        while offset < total_frames {
            let chunk = (total_frames - offset).min(MAX_CINEMA_RT_BLOCK_FRAMES);
            let mut in_slices: Vec<&[f32]> = Vec::with_capacity(config.channel_count);
            let mut out_vecs: Vec<Vec<f32>> = vec![vec![0.0_f32; chunk]; config.channel_count];
            ch = 0;
            while ch < config.channel_count {
                in_slices.push(&inputs[ch][offset..offset + chunk]);
                ch += 1;
            }
            let mut out_slices: Vec<&mut [f32]> =
                out_vecs.iter_mut().map(|v| v.as_mut_slice()).collect();
            let block_tel = proc.process_block_rt(&in_slices, &mut out_slices)?;
            sanitized_accum = sanitized_accum.saturating_add(block_tel.sanitized_sample_count);

            ch = 0;
            while ch < config.channel_count {
                let mut i = 0usize;
                while i < chunk {
                    rendered[ch][offset + i] = out_vecs[ch][i];
                    i += 1;
                }
                if block_tel.channel_peak_linear[ch] > peak_accum[ch] {
                    peak_accum[ch] = block_tel.channel_peak_linear[ch];
                }
                let rms_lin = db_to_linear(block_tel.channel_rms_dbc_approx[ch]) as f64;
                sum_sq_accum[ch] += rms_lin * rms_lin * (chunk as f64);
                ch += 1;
            }
            offset += chunk;
        }

        telemetry.processed_frames = total_frames as u64;
        telemetry.sanitized_sample_count = sanitized_accum;
        let inv_total = 1.0_f64 / (total_frames as f64);
        ch = 0;
        while ch < config.channel_count {
            let avg_rms = (sum_sq_accum[ch] * inv_total).sqrt() as f32;
            telemetry.channel_rms_dbc_approx[ch] = linear_to_db_floor(avg_rms, -120.0);
            telemetry.channel_peak_linear[ch] = peak_accum[ch];
            ch += 1;
        }

        Ok((rendered, telemetry))
    }
}
