use super::error::LooperDspError;
use super::sanitize::{clamp_safety_ceiling, sanitize_gain, sanitize_sample};
use super::seam::{compute_seam_span, seam_blend_sample};

pub const LOOPER_MAX_CHANNELS: usize = 2;
pub const LOOPER_MIN_SAMPLE_RATE_HZ: u32 = 8_000;
pub const LOOPER_MAX_SAMPLE_RATE_HZ: u32 = 384_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LooperTransportMode {
    Idle,
    Recording,
    Playing,
    Overdubbing,
    PunchInOverdub,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LooperParams {
    pub feedback: f32,
    pub dry_mix: f32,
    pub wet_mix: f32,
    pub reverse: bool,
    pub safety_ceiling: f32,
    pub crossfade_samples: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LooperTelemetry {
    pub mode: LooperTransportMode,
    pub loop_length_frames: usize,
    pub playhead_frame: usize,
    pub peak_out_linear: f32,
    pub sanitized_count: u64,
    pub seam_fade_active: bool,
}

pub struct LiveLoopRtEngine {
    sample_rate_hz: u32,
    max_frames: usize,
    buf_l: Vec<f32>,
    buf_r: Vec<f32>,
    loop_length: usize,
    playhead: usize,
    mode: LooperTransportMode,
    pending_mode: Option<(LooperTransportMode, u64)>,
    sample_cursor: u64,
    params: LooperParams,
    sanitized_count: u64,
    peak_out: f32,
    seam_remaining: usize,
    last_out_l: f32,
    last_out_r: f32,
}

impl LiveLoopRtEngine {
    pub fn with_capacity(
        sample_rate_hz: u32,
        max_frames: usize,
        params: LooperParams,
    ) -> Result<Self, LooperDspError> {
        if !(LOOPER_MIN_SAMPLE_RATE_HZ..=LOOPER_MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
            return Err(LooperDspError::InvalidSampleRate { sample_rate_hz });
        }
        if max_frames <= params.crossfade_samples {
            return Err(LooperDspError::InvalidCapacity {
                max_frames,
                crossfade_frames: params.crossfade_samples,
            });
        }
        Self::validate_feedback(params.feedback)?;
        let normalized_params = Self::normalize_params(params);
        Ok(Self {
            sample_rate_hz,
            max_frames,
            buf_l: vec![0.0; max_frames],
            buf_r: vec![0.0; max_frames],
            loop_length: 0,
            playhead: 0,
            mode: LooperTransportMode::Idle,
            pending_mode: None,
            sample_cursor: 0,
            params: normalized_params,
            sanitized_count: 0,
            peak_out: 0.0,
            seam_remaining: 0,
            last_out_l: 0.0,
            last_out_r: 0.0,
        })
    }

    pub fn set_params(&mut self, params: LooperParams) -> Result<(), LooperDspError> {
        if self.max_frames <= params.crossfade_samples {
            return Err(LooperDspError::InvalidCapacity {
                max_frames: self.max_frames,
                crossfade_frames: params.crossfade_samples,
            });
        }
        Self::validate_feedback(params.feedback)?;
        self.params = Self::normalize_params(params);
        Ok(())
    }

    pub fn schedule_mode(&mut self, mode: LooperTransportMode, trigger_at_sample: u64) {
        self.pending_mode = Some((mode, trigger_at_sample));
    }

    pub fn clear_loop(&mut self) {
        self.buf_l.fill(0.0);
        self.buf_r.fill(0.0);
        self.loop_length = 0;
        self.playhead = 0;
        self.mode = LooperTransportMode::Idle;
        self.pending_mode = None;
        self.peak_out = 0.0;
        self.seam_remaining = 0;
        self.last_out_l = 0.0;
        self.last_out_r = 0.0;
    }

    pub fn process_stereo_block(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<LooperTelemetry, LooperDspError> {
        let frames = in_l.len();
        if in_r.len() != frames {
            return Err(LooperDspError::BufferLengthMismatch {
                left_len: frames,
                right_len: in_r.len(),
            });
        }
        if out_l.len() != frames || out_r.len() != frames {
            return Err(LooperDspError::BufferLengthMismatch {
                left_len: out_l.len(),
                right_len: out_r.len(),
            });
        }

        let _ = self.sample_rate_hz;
        let mut block_peak = 0.0_f32;
        let dry_mix = self.params.dry_mix;
        let wet_mix = self.params.wet_mix;
        let feedback = self.params.feedback;
        let reverse = self.params.reverse;
        let ceiling = self.params.safety_ceiling;
        let seam_total = compute_seam_span(self.params.crossfade_samples, self.loop_length);

        for i in 0..frames {
            if let Some((target_mode, trigger_sample)) = self.pending_mode
                && self.sample_cursor >= trigger_sample
            {
                self.pending_mode = None;
                self.apply_mode_transition(target_mode)?;
            }

            let active_seam_total = if seam_total > 0 {
                seam_total
            } else {
                compute_seam_span(self.params.crossfade_samples, self.loop_length)
            };

            let x_l = sanitize_sample(in_l[i], &mut self.sanitized_count);
            let x_r = sanitize_sample(in_r[i], &mut self.sanitized_count);

            let (raw_wet_l, raw_wet_r) = match self.mode {
                LooperTransportMode::Idle => (0.0, 0.0),
                LooperTransportMode::Recording => {
                    if self.playhead < self.max_frames {
                        self.buf_l[self.playhead] = x_l;
                        self.buf_r[self.playhead] = x_r;
                        self.playhead += 1;
                        self.loop_length = self.playhead;
                        if self.playhead >= self.max_frames {
                            self.playhead = 0;
                            self.mode = LooperTransportMode::Playing;
                            self.seam_remaining =
                                compute_seam_span(self.params.crossfade_samples, self.loop_length);
                        }
                    }
                    (0.0, 0.0)
                }
                LooperTransportMode::Playing => {
                    if self.loop_length == 0 {
                        (0.0, 0.0)
                    } else {
                        let idx = self.read_write_index(reverse);
                        let w_l = self.buf_l[idx];
                        let w_r = self.buf_r[idx];
                        self.advance_playhead();
                        (w_l, w_r)
                    }
                }
                LooperTransportMode::Overdubbing | LooperTransportMode::PunchInOverdub => {
                    if self.loop_length == 0 {
                        (0.0, 0.0)
                    } else {
                        let idx = self.read_write_index(reverse);
                        let next_l = sanitize_sample(
                            self.buf_l[idx] * feedback + x_l,
                            &mut self.sanitized_count,
                        );
                        let next_r = sanitize_sample(
                            self.buf_r[idx] * feedback + x_r,
                            &mut self.sanitized_count,
                        );
                        self.buf_l[idx] = next_l;
                        self.buf_r[idx] = next_r;
                        self.advance_playhead();
                        (next_l, next_r)
                    }
                }
            };

            let (wet_l, wet_r) = if self.seam_remaining > 0 && active_seam_total > 0 {
                let b_l = seam_blend_sample(
                    self.last_out_l,
                    raw_wet_l,
                    self.seam_remaining,
                    active_seam_total,
                );
                let b_r = seam_blend_sample(
                    self.last_out_r,
                    raw_wet_r,
                    self.seam_remaining,
                    active_seam_total,
                );
                self.seam_remaining -= 1;
                (b_l, b_r)
            } else {
                (raw_wet_l, raw_wet_r)
            };

            let mixed_l =
                sanitize_sample(x_l * dry_mix + wet_l * wet_mix, &mut self.sanitized_count);
            let mixed_r =
                sanitize_sample(x_r * dry_mix + wet_r * wet_mix, &mut self.sanitized_count);
            let y_l = clamp_safety_ceiling(mixed_l, ceiling);
            let y_r = clamp_safety_ceiling(mixed_r, ceiling);

            out_l[i] = y_l;
            out_r[i] = y_r;
            self.last_out_l = y_l;
            self.last_out_r = y_r;

            let abs_l = y_l.abs();
            let abs_r = y_r.abs();
            if abs_l > block_peak {
                block_peak = abs_l;
            }
            if abs_r > block_peak {
                block_peak = abs_r;
            }

            self.sample_cursor = self.sample_cursor.saturating_add(1);
        }

        self.peak_out = block_peak;
        Ok(self.telemetry())
    }

    pub fn telemetry(&self) -> LooperTelemetry {
        LooperTelemetry {
            mode: self.mode,
            loop_length_frames: self.loop_length,
            playhead_frame: self.playhead,
            peak_out_linear: self.peak_out,
            sanitized_count: self.sanitized_count,
            seam_fade_active: self.seam_remaining > 0,
        }
    }

    fn apply_mode_transition(
        &mut self,
        next_mode: LooperTransportMode,
    ) -> Result<(), LooperDspError> {
        let prev_mode = self.mode;
        match next_mode {
            LooperTransportMode::Idle => {
                if self.loop_length > 0 && prev_mode != LooperTransportMode::Idle {
                    self.seam_remaining =
                        compute_seam_span(self.params.crossfade_samples, self.loop_length);
                }
                self.mode = LooperTransportMode::Idle;
            }
            LooperTransportMode::Recording => {
                self.loop_length = 0;
                self.playhead = 0;
                self.seam_remaining = 0;
                self.mode = LooperTransportMode::Recording;
            }
            LooperTransportMode::Playing
            | LooperTransportMode::Overdubbing
            | LooperTransportMode::PunchInOverdub => {
                if self.loop_length == 0 {
                    return Err(LooperDspError::EmptyLoopBuffer);
                }
                if prev_mode == LooperTransportMode::Recording {
                    self.playhead = 0;
                    self.seam_remaining =
                        compute_seam_span(self.params.crossfade_samples, self.loop_length);
                } else if self.playhead >= self.loop_length {
                    self.playhead %= self.loop_length;
                }
                if prev_mode == LooperTransportMode::Idle {
                    self.seam_remaining =
                        compute_seam_span(self.params.crossfade_samples, self.loop_length);
                }
                self.mode = next_mode;
            }
        }
        Ok(())
    }

    #[inline]
    fn read_write_index(&self, reverse: bool) -> usize {
        if self.loop_length == 0 {
            return 0;
        }
        let wrapped = self.playhead % self.loop_length;
        if reverse {
            self.loop_length - 1 - wrapped
        } else {
            wrapped
        }
    }

    #[inline]
    fn advance_playhead(&mut self) {
        if self.loop_length == 0 {
            self.playhead = 0;
            return;
        }
        let next = self.playhead + 1;
        if next >= self.loop_length {
            self.playhead = 0;
            self.seam_remaining =
                compute_seam_span(self.params.crossfade_samples, self.loop_length);
        } else {
            self.playhead = next;
        }
    }

    fn validate_feedback(feedback: f32) -> Result<(), LooperDspError> {
        if !feedback.is_finite() || !(0.0..=1.0).contains(&feedback) {
            return Err(LooperDspError::InvalidFeedback {
                feedback_bits: feedback.to_bits(),
            });
        }
        Ok(())
    }

    fn normalize_params(params: LooperParams) -> LooperParams {
        LooperParams {
            feedback: params.feedback,
            dry_mix: sanitize_gain(params.dry_mix, 0.0),
            wet_mix: sanitize_gain(params.wet_mix, 0.0),
            reverse: params.reverse,
            safety_ceiling: if params.safety_ceiling.is_finite() && params.safety_ceiling >= 0.0 {
                params.safety_ceiling
            } else {
                1.0
            },
            crossfade_samples: params.crossfade_samples,
        }
    }
}
