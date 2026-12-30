use super::config::{
    MIN_CROSSFADE_SAMPLES, RtClipDescriptor, RtLaunchCommand, SESSION_MAX_TRACKS,
    SessionLaunchDspConfig, SessionQuantizeGrid, clamp_crossfade_samples, normalize_denominator,
    sanitize_sample_f32, sanitize_sample_f64,
};
use super::crossfader::{EqualPowerLoopCrossfader, compute_legato_start_frame};
use super::scheduler::{SampleAccurateLaunchScheduler, ScheduledSlotAction};
use super::tap_tempo::TapTempoPhaseSmoother;
use super::telemetry::{RtSessionEngineTelemetry, RtSlotPlayState};

#[derive(Debug, Clone, PartialEq)]
pub struct SessionAudioClipBuffer {
    left: Vec<f32>,
    right: Vec<f32>,
}

impl SessionAudioClipBuffer {
    pub fn new(left: Vec<f32>, right: Vec<f32>) -> Self {
        let len = left.len().min(right.len());
        let mut l = left;
        let mut r = right;
        l.truncate(len);
        r.truncate(len);
        Self { left: l, right: r }
    }

    pub fn from_mono(samples: Vec<f32>) -> Self {
        let right = samples.clone();
        Self {
            left: samples,
            right,
        }
    }

    pub fn len_frames(&self) -> u64 {
        self.left.len() as u64
    }

    pub fn is_empty(&self) -> bool {
        self.left.is_empty()
    }

    #[inline]
    pub fn sample_at(&self, frame: u64, anomaly_counter: &mut u64) -> (f64, f64) {
        let idx = frame as usize;
        if idx >= self.left.len() {
            return (0.0, 0.0);
        }
        let l = sanitize_sample_f64(f64::from(self.left[idx]), anomaly_counter);
        let r = sanitize_sample_f64(f64::from(self.right[idx]), anomaly_counter);
        (l, r)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct VoiceHead {
    active: bool,
    clip: RtClipDescriptor,
    read_frame: u64,
    gain: f64,
    seam_fader: EqualPowerLoopCrossfader,
    seam_tail_frame: u64,
    seam_active: bool,
}

impl Default for VoiceHead {
    fn default() -> Self {
        Self {
            active: false,
            clip: RtClipDescriptor::default(),
            read_frame: 0,
            gain: 1.0,
            seam_fader: EqualPowerLoopCrossfader::default(),
            seam_tail_frame: 0,
            seam_active: false,
        }
    }
}

impl VoiceHead {
    fn start_clip(&mut self, clip: RtClipDescriptor, start_frame: u64) {
        let valid_length = if clip.looping {
            clip.loop_length_frames > 0 && clip.total_frames > 0
        } else {
            clip.total_frames > 0
        };
        if !valid_length {
            self.active = false;
            self.seam_active = false;
            self.seam_fader.reset();
            return;
        }
        self.active = true;
        self.clip = clip;
        self.read_frame = start_frame.min(clip.total_frames.saturating_sub(1));
        self.gain = clip.gain_linear();
        self.seam_active = false;
        self.seam_tail_frame = 0;
        self.seam_fader.reset();
    }

    fn clear(&mut self) {
        self.active = false;
        self.seam_active = false;
        self.seam_tail_frame = 0;
        self.seam_fader.reset();
    }

    fn loop_relative_offset(&self) -> u64 {
        if !self.active {
            return 0;
        }
        if self.clip.looping && self.clip.loop_length_frames > 0 {
            self.read_frame.saturating_sub(self.clip.loop_start_frame)
                % self.clip.loop_length_frames
        } else {
            self.read_frame.saturating_sub(self.clip.loop_start_frame)
        }
    }

    fn play_progress(&self) -> f32 {
        if !self.active {
            return 0.0;
        }
        if self.clip.looping && self.clip.loop_length_frames > 0 {
            let rel = self.loop_relative_offset();
            ((rel as f64) / (self.clip.loop_length_frames as f64)).clamp(0.0, 1.0) as f32
        } else if self.clip.total_frames > 0 {
            ((self.read_frame as f64) / (self.clip.total_frames as f64)).clamp(0.0, 1.0) as f32
        } else {
            0.0
        }
    }

    #[inline]
    fn render_sample(
        &mut self,
        clip_bank: &[SessionAudioClipBuffer],
        default_crossfade_samples: usize,
        anomaly_counter: &mut u64,
    ) -> (f64, f64) {
        if !self.active {
            return (0.0, 0.0);
        }
        let buf_idx = usize::from(self.clip.buffer_index);
        let Some(buffer) = clip_bank.get(buf_idx) else {
            self.active = false;
            return (0.0, 0.0);
        };
        if buffer.is_empty() || self.clip.total_frames == 0 {
            self.active = false;
            return (0.0, 0.0);
        }
        if self.clip.looping && self.clip.loop_length_frames == 0 {
            self.active = false;
            return (0.0, 0.0);
        }

        let (head_l, head_r) = buffer.sample_at(self.read_frame, anomaly_counter);
        let (out_l, out_r) = if self.seam_active && self.seam_fader.is_active() {
            let (tail_l, tail_r) = buffer.sample_at(self.seam_tail_frame, anomaly_counter);
            self.seam_tail_frame = self.seam_tail_frame.saturating_add(1);
            let mixed = self
                .seam_fader
                .mix_stereo(tail_l, tail_r, head_l, head_r, anomaly_counter);
            if !self.seam_fader.is_active() {
                self.seam_active = false;
            }
            mixed
        } else {
            (head_l, head_r)
        };

        let next_frame = self.read_frame.saturating_add(1);
        if self.clip.looping {
            let loop_end = self
                .clip
                .loop_start_frame
                .saturating_add(self.clip.loop_length_frames);
            if next_frame >= loop_end {
                let effective_total = self.clip.total_frames.min(buffer.len_frames());
                let max_seam =
                    default_crossfade_samples.min((self.clip.loop_length_frames / 2) as usize);
                if max_seam >= MIN_CROSSFADE_SAMPLES
                    && loop_end.saturating_add(max_seam as u64) <= effective_total
                {
                    self.seam_fader.start(clamp_crossfade_samples(max_seam));
                    self.seam_tail_frame = loop_end;
                    self.seam_active = true;
                }
                self.read_frame = self.clip.loop_start_frame;
            } else {
                self.read_frame = next_frame;
            }
        } else if next_frame >= self.clip.total_frames.min(buffer.len_frames()) {
            self.active = false;
        } else {
            self.read_frame = next_frame;
        }

        let g = self.gain;
        (
            sanitize_sample_f64(out_l * g, anomaly_counter),
            sanitize_sample_f64(out_r * g, anomaly_counter),
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct TrackVoiceSlot {
    current: VoiceHead,
    outgoing: VoiceHead,
    transition_fader: EqualPowerLoopCrossfader,
    block_peak_l: f32,
    block_peak_r: f32,
}

impl TrackVoiceSlot {
    fn reset(&mut self) {
        self.current.clear();
        self.outgoing.clear();
        self.transition_fader.reset();
        self.block_peak_l = 0.0;
        self.block_peak_r = 0.0;
    }

    fn trigger_launch(&mut self, clip: RtClipDescriptor, legato: bool, crossfade_samples: usize) {
        let start_frame = if legato && self.current.active {
            let src_offset = self.current.loop_relative_offset();
            compute_legato_start_frame(src_offset, clip.loop_start_frame, clip.loop_length_frames)
        } else {
            clip.loop_start_frame
        };

        if self.current.active {
            self.outgoing = self.current;
        } else {
            self.outgoing.clear();
        }
        self.current.start_clip(clip, start_frame);
        self.transition_fader.start(crossfade_samples);
    }

    fn trigger_stop(&mut self, crossfade_samples: usize) {
        if self.current.active {
            self.outgoing = self.current;
            self.current.clear();
            self.transition_fader.start(crossfade_samples);
        } else if !self.transition_fader.is_active() {
            self.outgoing.clear();
        }
    }

    fn is_audible(&self) -> bool {
        self.current.active || (self.transition_fader.is_active() && self.outgoing.active)
    }

    #[inline]
    fn render_sample(
        &mut self,
        clip_bank: &[SessionAudioClipBuffer],
        default_crossfade_samples: usize,
        anomaly_counter: &mut u64,
    ) -> (f64, f64) {
        let (l, r) = if self.transition_fader.is_active() {
            let (out_l, out_r) =
                self.outgoing
                    .render_sample(clip_bank, default_crossfade_samples, anomaly_counter);
            let (in_l, in_r) =
                self.current
                    .render_sample(clip_bank, default_crossfade_samples, anomaly_counter);
            let mixed = self
                .transition_fader
                .mix_stereo(out_l, out_r, in_l, in_r, anomaly_counter);
            if !self.transition_fader.is_active() {
                self.outgoing.clear();
            }
            mixed
        } else {
            self.current
                .render_sample(clip_bank, default_crossfade_samples, anomaly_counter)
        };

        let abs_l = l.abs() as f32;
        let abs_r = r.abs() as f32;
        if abs_l > self.block_peak_l {
            self.block_peak_l = abs_l;
        }
        if abs_r > self.block_peak_r {
            self.block_peak_r = abs_r;
        }
        (l, r)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SessionLaunchDspEngine {
    config: SessionLaunchDspConfig,
    scheduler: SampleAccurateLaunchScheduler,
    tap_tempo: TapTempoPhaseSmoother,
    slots: [TrackVoiceSlot; SESSION_MAX_TRACKS],
    abs_sample: u64,
    global_quantize: SessionQuantizeGrid,
    time_sig_num: u8,
    time_sig_den: u8,
    sanitized_anomaly_count: u64,
    telemetry: RtSessionEngineTelemetry,
}

impl SessionLaunchDspEngine {
    pub fn new(config: SessionLaunchDspConfig) -> Self {
        let cfg = config.sanitized();
        let tap_tempo = TapTempoPhaseSmoother::new(
            cfg.initial_bpm_milli,
            cfg.sample_rate_hz,
            cfg.tempo_smooth_tau_ms,
            cfg.phase_lock_gain,
        );
        let mut engine = Self {
            config: cfg,
            scheduler: SampleAccurateLaunchScheduler::new(),
            tap_tempo,
            slots: [TrackVoiceSlot::default(); SESSION_MAX_TRACKS],
            abs_sample: 0,
            global_quantize: cfg.default_global_quantize,
            time_sig_num: cfg.time_signature_numerator,
            time_sig_den: cfg.time_signature_denominator,
            sanitized_anomaly_count: 0,
            telemetry: RtSessionEngineTelemetry::default(),
        };
        engine.refresh_telemetry();
        engine
    }

    pub fn reset(&mut self) {
        self.scheduler.reset();
        self.tap_tempo.reset(self.config.initial_bpm_milli);
        let mut i = 0;
        while i < SESSION_MAX_TRACKS {
            self.slots[i].reset();
            i += 1;
        }
        self.abs_sample = 0;
        self.global_quantize = self.config.default_global_quantize;
        self.time_sig_num = self.config.time_signature_numerator;
        self.time_sig_den = self.config.time_signature_denominator;
        self.sanitized_anomaly_count = 0;
        self.refresh_telemetry();
    }

    pub const fn config(&self) -> SessionLaunchDspConfig {
        self.config
    }

    pub const fn abs_sample(&self) -> u64 {
        self.abs_sample
    }

    pub fn current_tick(&self) -> u64 {
        self.tap_tempo.current_tick()
    }

    pub fn current_bpm_milli(&self) -> u32 {
        self.tap_tempo.current_bpm_milli()
    }

    pub const fn scheduler(&self) -> &SampleAccurateLaunchScheduler {
        &self.scheduler
    }

    pub const fn tap_tempo(&self) -> &TapTempoPhaseSmoother {
        &self.tap_tempo
    }

    pub const fn telemetry(&self) -> &RtSessionEngineTelemetry {
        &self.telemetry
    }

    pub const fn sanitized_anomaly_count(&self) -> u64 {
        self.sanitized_anomaly_count
    }

    pub fn slot_read_frame(&self, track_slot: usize) -> Option<u64> {
        let slot = self.slots.get(track_slot)?;
        if slot.current.active {
            Some(slot.current.read_frame)
        } else {
            None
        }
    }

    pub fn process_block(
        &mut self,
        commands: &[RtLaunchCommand],
        clip_bank: &[SessionAudioClipBuffer],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) {
        let frames = out_left.len().min(out_right.len());
        if frames == 0 {
            return;
        }

        let mut i = 0;
        while i < SESSION_MAX_TRACKS {
            self.slots[i].block_peak_l = 0.0;
            self.slots[i].block_peak_r = 0.0;
            i += 1;
        }

        let mut sample_idx = 0;
        while sample_idx < frames {
            let (l, r) = self.step_single_sample(sample_idx, frames, commands, clip_bank);
            out_left[sample_idx] = sanitize_sample_f32(l as f32);
            out_right[sample_idx] = sanitize_sample_f32(r as f32);
            sample_idx += 1;
        }

        self.refresh_telemetry();
    }

    pub fn process_block_f64(
        &mut self,
        commands: &[RtLaunchCommand],
        clip_bank: &[SessionAudioClipBuffer],
        out_left: &mut [f64],
        out_right: &mut [f64],
    ) {
        let frames = out_left.len().min(out_right.len());
        if frames == 0 {
            return;
        }

        let mut i = 0;
        while i < SESSION_MAX_TRACKS {
            self.slots[i].block_peak_l = 0.0;
            self.slots[i].block_peak_r = 0.0;
            i += 1;
        }

        let mut sample_idx = 0;
        while sample_idx < frames {
            let (l, r) = self.step_single_sample(sample_idx, frames, commands, clip_bank);
            out_left[sample_idx] = l;
            out_right[sample_idx] = r;
            sample_idx += 1;
        }

        self.refresh_telemetry();
    }

    #[inline]
    fn step_single_sample(
        &mut self,
        sample_idx: usize,
        frames_in_block: usize,
        commands: &[RtLaunchCommand],
        clip_bank: &[SessionAudioClipBuffer],
    ) -> (f64, f64) {
        if !commands.is_empty() {
            let max_offset = frames_in_block.saturating_sub(1);
            let mut cmd_idx = 0;
            while cmd_idx < commands.len() {
                let cmd = commands[cmd_idx];
                let effective_offset = (cmd.sample_offset() as usize).min(max_offset);
                if effective_offset == sample_idx {
                    self.apply_command(cmd);
                }
                cmd_idx += 1;
            }
        }

        let current_tick = self.tap_tempo.current_tick();
        let default_xfade = self.config.default_crossfade_samples;
        let mut sum_l = 0.0_f64;
        let mut sum_r = 0.0_f64;
        let mut slot_idx = 0;
        while slot_idx < SESSION_MAX_TRACKS {
            if let Some(action) = self
                .scheduler
                .take_due(slot_idx, self.abs_sample, current_tick)
            {
                match action {
                    ScheduledSlotAction::Launch {
                        clip,
                        legato,
                        crossfade_samples,
                    } => {
                        self.slots[slot_idx].trigger_launch(clip, legato, crossfade_samples);
                    }
                    ScheduledSlotAction::Stop { crossfade_samples } => {
                        self.slots[slot_idx].trigger_stop(crossfade_samples);
                    }
                }
            }
            if self.slots[slot_idx].is_audible() {
                let (sl, sr) = self.slots[slot_idx].render_sample(
                    clip_bank,
                    default_xfade,
                    &mut self.sanitized_anomaly_count,
                );
                sum_l += sl;
                sum_r += sr;
            }
            slot_idx += 1;
        }

        let clean_l = sanitize_sample_f64(sum_l, &mut self.sanitized_anomaly_count);
        let clean_r = sanitize_sample_f64(sum_r, &mut self.sanitized_anomaly_count);

        let _ = self.tap_tempo.advance_sample();
        self.abs_sample = self.abs_sample.saturating_add(1);

        (clean_l, clean_r)
    }

    fn apply_command(&mut self, command: RtLaunchCommand) {
        let current_tick = self.tap_tempo.current_tick();
        let current_bpm = self.tap_tempo.current_bpm();
        match command {
            RtLaunchCommand::LaunchClip {
                track_slot,
                clip,
                quantize,
                legato,
                crossfade_samples,
                ..
            } => {
                let resolved_xfade = SampleAccurateLaunchScheduler::resolve_crossfade_samples(
                    crossfade_samples,
                    self.config.default_crossfade_samples,
                );
                let _ = self.scheduler.schedule_quantized(
                    track_slot,
                    ScheduledSlotAction::Launch {
                        clip,
                        legato,
                        crossfade_samples: resolved_xfade,
                    },
                    quantize,
                    self.global_quantize,
                    self.abs_sample,
                    current_tick,
                    current_bpm,
                    self.config.sample_rate_hz,
                    self.time_sig_num,
                    self.time_sig_den,
                );
            }
            RtLaunchCommand::StopTrack {
                track_slot,
                quantize,
                crossfade_samples,
                ..
            } => {
                let resolved_xfade = SampleAccurateLaunchScheduler::resolve_crossfade_samples(
                    crossfade_samples,
                    self.config.default_crossfade_samples,
                );
                let _ = self.scheduler.schedule_quantized(
                    track_slot,
                    ScheduledSlotAction::Stop {
                        crossfade_samples: resolved_xfade,
                    },
                    quantize,
                    self.global_quantize,
                    self.abs_sample,
                    current_tick,
                    current_bpm,
                    self.config.sample_rate_hz,
                    self.time_sig_num,
                    self.time_sig_den,
                );
            }
            RtLaunchCommand::StopAll {
                quantize,
                crossfade_samples,
                ..
            } => {
                let resolved_xfade = SampleAccurateLaunchScheduler::resolve_crossfade_samples(
                    crossfade_samples,
                    self.config.default_crossfade_samples,
                );
                let mut i = 0;
                while i < SESSION_MAX_TRACKS {
                    if self.slots[i].is_audible() || self.scheduler.peek(i as u8).is_some() {
                        let _ = self.scheduler.schedule_quantized(
                            i as u8,
                            ScheduledSlotAction::Stop {
                                crossfade_samples: resolved_xfade,
                            },
                            quantize,
                            self.global_quantize,
                            self.abs_sample,
                            current_tick,
                            current_bpm,
                            self.config.sample_rate_hz,
                            self.time_sig_num,
                            self.time_sig_den,
                        );
                    }
                    i += 1;
                }
            }
            RtLaunchCommand::TapTempo { .. } => {
                let _ = self.tap_tempo.register_tap(self.abs_sample);
            }
            RtLaunchCommand::SetTargetBpm {
                bpm_milli,
                immediate,
                ..
            } => {
                self.tap_tempo.set_target_bpm(bpm_milli, immediate);
            }
            RtLaunchCommand::SetGlobalQuantize { quantize, .. } => {
                self.global_quantize = match quantize {
                    SessionQuantizeGrid::Global => self.global_quantize,
                    other => other,
                };
            }
            RtLaunchCommand::SetTimeSignature {
                numerator,
                denominator,
                ..
            } => {
                self.time_sig_num = numerator.clamp(1, 16);
                self.time_sig_den = normalize_denominator(denominator);
            }
            RtLaunchCommand::ResetTransport { .. } => {
                self.tap_tempo.reset_phase_only();
                self.scheduler.reset();
            }
        }
    }

    fn refresh_telemetry(&mut self) {
        let current_tick = self.tap_tempo.current_tick();
        let current_bpm = self.tap_tempo.current_bpm();
        let mut active_count = 0_u8;
        let mut queued_count = 0_u8;

        let mut i = 0;
        while i < SESSION_MAX_TRACKS {
            let slot = &self.slots[i];
            let pending = self.scheduler.peek(i as u8);
            let is_xfading = slot.transition_fader.is_active();
            let is_active = slot.current.active || is_xfading;
            if is_active {
                active_count = active_count.saturating_add(1);
            }
            let (queued_clip_id, state) = match pending {
                Some(ev) => {
                    queued_count = queued_count.saturating_add(1);
                    match ev.action {
                        ScheduledSlotAction::Launch { clip, .. } => {
                            (clip.clip_id, RtSlotPlayState::QueuedLaunch)
                        }
                        ScheduledSlotAction::Stop { .. } => (0, RtSlotPlayState::QueuedStop),
                    }
                }
                None => {
                    let st = if is_xfading {
                        RtSlotPlayState::Crossfading
                    } else if slot.current.active {
                        RtSlotPlayState::Playing
                    } else {
                        RtSlotPlayState::Stopped
                    };
                    (0, st)
                }
            };

            let countdown_samples = self.scheduler.countdown_samples(
                i,
                self.abs_sample,
                current_tick,
                current_bpm,
                self.config.sample_rate_hz,
            );
            let countdown_beats = self.scheduler.countdown_beats(
                i,
                current_tick,
                self.abs_sample,
                current_bpm,
                self.config.sample_rate_hz,
            );

            self.telemetry.slots[i] = super::telemetry::RtSessionSlotTelemetry {
                track_slot: i as u8,
                state,
                active_clip_id: if slot.current.active {
                    slot.current.clip.clip_id
                } else {
                    0
                },
                queued_clip_id,
                play_progress: slot.current.play_progress(),
                countdown_samples,
                countdown_beats,
                peak_left: sanitize_sample_f32(slot.block_peak_l),
                peak_right: sanitize_sample_f32(slot.block_peak_r),
                is_crossfading: is_xfading,
            };
            i += 1;
        }

        self.telemetry.abs_sample = self.abs_sample;
        self.telemetry.current_tick = current_tick;
        self.telemetry.current_bpm_milli = self.tap_tempo.current_bpm_milli();
        self.telemetry.target_bpm_milli = self.tap_tempo.target_bpm_milli();
        self.telemetry.phase_error_beats =
            sanitize_sample_f32(self.tap_tempo.phase_error_beats() as f32);
        self.telemetry.tap_confidence = sanitize_sample_f32(self.tap_tempo.tap_confidence());
        self.telemetry.phase_locked = self.tap_tempo.is_phase_locked();
        self.telemetry.active_slot_count = active_count;
        self.telemetry.queued_slot_count = queued_count;
        self.telemetry.global_quantize = self.global_quantize;
        self.telemetry.sanitized_anomaly_count = self.sanitized_anomaly_count;
    }
}
