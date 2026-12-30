use super::bar_quantizer::{BarQuantizer, compute_countdown_frames};
use super::loudness_trim::{
    EqualPowerRamp, GainSmoother, SoftPeakLimiter, compute_loudness_gain_linear,
};
use super::overlap_stretch::DualGrainStretcher;
use super::types::{
    AuditionTelemetry, DEFAULT_LIMITER_CEILING_DBFS, SyncAuditionError, SyncAuditionParams,
    resolve_semitone_shift, resolve_tempo_ratio, sanitize_f32, sanitize_sample,
    sanitize_sample_rate, semitones_to_pitch_ratio,
};

const GAIN_SMOOTH_TAU_MS: f32 = 5.0;

#[derive(Debug, Clone)]
struct StereoSourceSlot {
    left: Vec<f32>,
    right: Vec<f32>,
    len: usize,
}

impl StereoSourceSlot {
    fn new(capacity: usize) -> Self {
        Self {
            left: vec![0.0_f32; capacity],
            right: vec![0.0_f32; capacity],
            len: 0,
        }
    }

    fn load_sanitized(&mut self, left: &[f32], right: &[f32]) {
        let count = left.len().min(right.len()).min(self.left.len());
        for i in 0..count {
            self.left[i] = sanitize_sample(left[i]);
            self.right[i] = sanitize_sample(right[i]);
        }
        self.len = count;
    }
}

#[derive(Debug, Clone)]
pub struct SyncAuditionEngine {
    max_block_frames: usize,
    max_source_frames: usize,
    sample_rate_hz: f32,
    slots: [StereoSourceSlot; 2],
    active_slot: usize,
    staged_slot: Option<usize>,
    active_stretcher: DualGrainStretcher,
    fadeout_stretcher: DualGrainStretcher,
    fadeout_slot: usize,
    fadeout_active: bool,
    fadeout_tempo_ratio: f64,
    fadeout_pitch_ratio: f64,
    fadeout_loop_enabled: bool,
    active_fade: EqualPowerRamp,
    fadeout_fade: EqualPowerRamp,
    params: SyncAuditionParams,
    manual_semitone_offset: f32,
    fine_pitch_cents: f32,
    is_playing: bool,
    stopping: bool,
    quantizer: BarQuantizer,
    pending_params: Option<SyncAuditionParams>,
    gain_smoother: GainSmoother,
    limiter: SoftPeakLimiter,
    applied_tempo_ratio: f32,
    applied_semitone_shift: f32,
    applied_pitch_ratio: f64,
}

impl SyncAuditionEngine {
    pub fn new(max_block_frames: usize, max_source_frames: usize, sample_rate_hz: f32) -> Self {
        let sr = sanitize_sample_rate(sample_rate_hz);
        let safe_block = max_block_frames.max(1);
        let safe_source = max_source_frames.max(1);
        let default_params = SyncAuditionParams::default();
        let initial_gain = compute_loudness_gain_linear(&default_params);
        Self {
            max_block_frames: safe_block,
            max_source_frames: safe_source,
            sample_rate_hz: sr,
            slots: [
                StereoSourceSlot::new(safe_source),
                StereoSourceSlot::new(safe_source),
            ],
            active_slot: 0,
            staged_slot: None,
            active_stretcher: DualGrainStretcher::new(sr),
            fadeout_stretcher: DualGrainStretcher::new(sr),
            fadeout_slot: 0,
            fadeout_active: false,
            fadeout_tempo_ratio: 1.0,
            fadeout_pitch_ratio: 1.0,
            fadeout_loop_enabled: false,
            active_fade: EqualPowerRamp::new_silent(),
            fadeout_fade: EqualPowerRamp::new_silent(),
            params: default_params,
            manual_semitone_offset: 0.0,
            fine_pitch_cents: 0.0,
            is_playing: false,
            stopping: false,
            quantizer: BarQuantizer::new(),
            pending_params: None,
            gain_smoother: GainSmoother::new(initial_gain, GAIN_SMOOTH_TAU_MS, sr),
            limiter: SoftPeakLimiter::new(sr, DEFAULT_LIMITER_CEILING_DBFS),
            applied_tempo_ratio: 1.0,
            applied_semitone_shift: 0.0,
            applied_pitch_ratio: 1.0,
        }
    }

    pub fn load_stereo_slice(
        &mut self,
        left: &[f32],
        right: &[f32],
    ) -> Result<(), SyncAuditionError> {
        if left.len() != right.len() {
            return Err(SyncAuditionError::ChannelLengthMismatch {
                left: left.len(),
                right: right.len(),
            });
        }
        if left.is_empty() {
            return Err(SyncAuditionError::EmptySource);
        }
        if left.len() > self.max_source_frames {
            return Err(SyncAuditionError::SourceExceedsCapacity {
                frames: left.len(),
                max_frames: self.max_source_frames,
            });
        }
        let target_slot = if self.is_playing || self.fadeout_active {
            1 - self.active_slot
        } else {
            self.active_slot
        };
        self.slots[target_slot].load_sanitized(left, right);
        self.staged_slot = Some(target_slot);
        Ok(())
    }

    pub fn set_manual_semitone_offset(&mut self, semitones: f32) {
        self.manual_semitone_offset = sanitize_f32(semitones, 0.0);
        self.recompute_derived_params(true);
    }

    pub fn set_fine_pitch_cents(&mut self, cents: f32) {
        self.fine_pitch_cents = sanitize_f32(cents, 0.0);
        self.recompute_derived_params(true);
    }

    pub fn set_limiter_ceiling_dbfs(&mut self, ceiling_dbfs: f32) {
        self.limiter.set_ceiling_dbfs(ceiling_dbfs);
    }

    #[inline]
    pub const fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    #[inline]
    pub const fn max_block_frames(&self) -> usize {
        self.max_block_frames
    }

    #[inline]
    pub const fn max_source_frames(&self) -> usize {
        self.max_source_frames
    }

    #[inline]
    pub fn active_source_frames(&self) -> usize {
        self.slots[self.active_slot].len
    }

    #[inline]
    pub const fn limiter_ceiling_linear(&self) -> f32 {
        self.limiter.ceiling_linear()
    }

    #[inline]
    pub const fn quantizer_remaining_frames(&self) -> usize {
        self.quantizer.remaining_frames()
    }

    pub fn trigger(
        &mut self,
        params: SyncAuditionParams,
        transport_beat_pos: f64,
        beats_per_bar: f64,
    ) {
        let countdown = compute_countdown_frames(
            params.quantize_mode,
            transport_beat_pos,
            beats_per_bar,
            params.project_bpm,
            self.sample_rate_hz,
        );
        if countdown == 0 {
            self.quantizer.cancel();
            self.pending_params = None;
            self.activate_launch(params);
        } else {
            self.quantizer.arm(countdown);
            self.pending_params = Some(params);
            if !self.is_playing {
                self.params = params;
                self.recompute_derived_params(false);
            }
        }
    }

    pub fn stop(&mut self) {
        self.quantizer.cancel();
        self.pending_params = None;
        if self.is_playing && !self.stopping {
            self.stopping = true;
            self.active_fade
                .start_fade_out_from_current(self.params.fade_ms, self.sample_rate_hz);
        }
    }

    pub fn update_params(&mut self, params: SyncAuditionParams) {
        if self.quantizer.is_waiting() && self.pending_params.is_some() {
            self.pending_params = Some(params);
        }
        self.params = params;
        self.recompute_derived_params(true);
    }

    pub fn process_block(&mut self, out_l: &mut [f32], out_r: &mut [f32]) -> AuditionTelemetry {
        let frames = out_l.len().min(out_r.len());
        let mut peak_l = 0.0_f32;
        let mut peak_r = 0.0_f32;

        for i in 0..frames {
            let (l, r) = self.process_single_frame();
            out_l[i] = l;
            out_r[i] = r;
            let abs_l = l.abs();
            let abs_r = r.abs();
            if abs_l > peak_l {
                peak_l = abs_l;
            }
            if abs_r > peak_r {
                peak_r = abs_r;
            }
        }

        for sample in out_l.iter_mut().skip(frames) {
            *sample = 0.0;
        }
        for sample in out_r.iter_mut().skip(frames) {
            *sample = 0.0;
        }

        let active_len = self.slots[self.active_slot].len;
        let playhead_norm = if self.is_playing && active_len > 0 {
            ((self.active_stretcher.timeline_pos() / (active_len as f64)).clamp(0.0, 1.0)) as f32
        } else {
            0.0
        };

        AuditionTelemetry {
            is_playing: self.is_playing || self.fadeout_active,
            waiting_for_boundary: self.quantizer.is_waiting(),
            playhead_norm,
            peak_l: sanitize_sample(peak_l),
            peak_r: sanitize_sample(peak_r),
            applied_tempo_ratio: self.applied_tempo_ratio,
            applied_semitone_shift: self.applied_semitone_shift,
            applied_gain_linear: self.gain_smoother.current(),
        }
    }

    pub fn render_offline(
        &mut self,
        total_frames: usize,
        block_size: usize,
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        let frames = total_frames.min(out_l.len()).min(out_r.len());
        let step = block_size.max(1).min(self.max_block_frames.max(1));
        let mut offset = 0;
        while offset < frames {
            let end = (offset + step).min(frames);
            let _ = self.process_block(&mut out_l[offset..end], &mut out_r[offset..end]);
            offset = end;
        }
        for sample in out_l.iter_mut().skip(frames) {
            *sample = 0.0;
        }
        for sample in out_r.iter_mut().skip(frames) {
            *sample = 0.0;
        }
    }

    fn recompute_derived_params(&mut self, smooth_gain: bool) {
        self.applied_tempo_ratio = resolve_tempo_ratio(&self.params);
        self.applied_semitone_shift = resolve_semitone_shift(
            &self.params,
            self.manual_semitone_offset,
            self.fine_pitch_cents,
        );
        self.applied_pitch_ratio = semitones_to_pitch_ratio(self.applied_semitone_shift);
        let target_gain = compute_loudness_gain_linear(&self.params);
        if smooth_gain {
            self.gain_smoother.set_target(target_gain);
        } else {
            self.gain_smoother.set_immediate(target_gain);
        }
    }

    fn activate_launch(&mut self, params: SyncAuditionParams) {
        let was_playing = self.is_playing;
        if was_playing && self.slots[self.active_slot].len > 0 {
            self.fadeout_stretcher
                .copy_state_from(&self.active_stretcher);
            self.fadeout_slot = self.active_slot;
            self.fadeout_tempo_ratio = f64::from(self.applied_tempo_ratio);
            self.fadeout_pitch_ratio = self.applied_pitch_ratio;
            self.fadeout_loop_enabled = self.params.loop_enabled;
            self.fadeout_fade = self.active_fade;
            self.fadeout_fade
                .start_fade_out_from_current(params.fade_ms, self.sample_rate_hz);
            self.fadeout_active = true;
        }

        if let Some(staged) = self.staged_slot.take() {
            self.active_slot = staged;
        }

        self.params = params;
        self.recompute_derived_params(was_playing);
        self.active_stretcher.reset();

        if self.slots[self.active_slot].len > 0 {
            self.active_fade
                .start_fade_in(params.fade_ms, self.sample_rate_hz);
            self.is_playing = true;
            self.stopping = false;
        } else {
            self.active_fade.reset_silent();
            self.is_playing = false;
            self.stopping = false;
        }
    }

    #[inline]
    fn process_single_frame(&mut self) -> (f32, f32) {
        if self.quantizer.consume_if_ready()
            && let Some(pending) = self.pending_params.take()
        {
            self.activate_launch(pending);
        }

        let mut mix_l = 0.0_f32;
        let mut mix_r = 0.0_f32;

        if self.is_playing {
            let slot = &self.slots[self.active_slot];
            let (raw_l, raw_r) = self.active_stretcher.process_frame(
                &slot.left,
                &slot.right,
                slot.len,
                f64::from(self.applied_tempo_ratio),
                self.applied_pitch_ratio,
                self.params.loop_enabled,
            );
            let env = self.active_fade.next_gain();
            mix_l += raw_l * env;
            mix_r += raw_r * env;

            if (self.stopping && self.active_fade.is_fade_out_complete())
                || (!self.params.loop_enabled && self.active_stretcher.reached_end())
            {
                self.is_playing = false;
                self.stopping = false;
                self.active_fade.reset_silent();
            }
        }

        if self.fadeout_active {
            let slot = &self.slots[self.fadeout_slot];
            let (raw_l, raw_r) = self.fadeout_stretcher.process_frame(
                &slot.left,
                &slot.right,
                slot.len,
                self.fadeout_tempo_ratio,
                self.fadeout_pitch_ratio,
                self.fadeout_loop_enabled,
            );
            let env = self.fadeout_fade.next_gain();
            mix_l += raw_l * env;
            mix_r += raw_r * env;

            if self.fadeout_fade.is_fade_out_complete() {
                self.fadeout_active = false;
                self.fadeout_fade.reset_silent();
            }
        }

        let gain = self.gain_smoother.next_value();
        self.limiter.process_frame(mix_l * gain, mix_r * gain)
    }
}
