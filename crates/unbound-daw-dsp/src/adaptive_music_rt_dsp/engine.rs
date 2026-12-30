use crate::RenderSeed;
use crate::adaptive_music_rt_dsp::config::{
    ADAPTIVE_MAX_PENDING_COMMANDS, ADAPTIVE_MAX_SEGMENTS, ADAPTIVE_MAX_VERTICAL_LAYERS,
    ADAPTIVE_NO_SEGMENT_ID, CrossfadeCurveKind, DEFAULT_DUCK_SMOOTH_MS, DEFAULT_LAYER_SMOOTH_MS,
    LayerRtpcMapping, SegmentTimingConfig, StingerDuckConfig, linear_to_db_f32,
    sanitize_sample_f32, sanitize_sample_f64, validate_sample_rate,
};
use crate::adaptive_music_rt_dsp::crossfader::CrossfaderState;
use crate::adaptive_music_rt_dsp::error::AdaptiveDspError;
use crate::adaptive_music_rt_dsp::layer_mixer::LayerMixer;
use crate::adaptive_music_rt_dsp::scheduler::{
    RtAdaptiveCommand, RtAdaptiveCommandKind, RtCommandScheduler,
};
use crate::adaptive_music_rt_dsp::stinger_pool::StingerPool;
use crate::smoother::ParamSmoother;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RtAdaptiveMusicTelemetry {
    pub active_segment_id: u32,
    pub pending_dest_segment_id: u32,
    pub is_crossfading: bool,
    pub crossfade_progress_norm: f32,
    pub playhead_in_segment_samples: u64,
    pub active_stinger_count: u8,
    pub stinger_duck_gain_db: f32,
    pub layer_rms_linear: [f32; ADAPTIVE_MAX_VERTICAL_LAYERS],
    pub master_peak_l: f32,
    pub master_peak_r: f32,
}

impl Default for RtAdaptiveMusicTelemetry {
    fn default() -> Self {
        Self {
            active_segment_id: 0,
            pending_dest_segment_id: ADAPTIVE_NO_SEGMENT_ID,
            is_crossfading: false,
            crossfade_progress_norm: 0.0,
            playhead_in_segment_samples: 0,
            active_stinger_count: 0,
            stinger_duck_gain_db: 0.0,
            layer_rms_linear: [0.0_f32; ADAPTIVE_MAX_VERTICAL_LAYERS],
            master_peak_l: 0.0,
            master_peak_r: 0.0,
        }
    }
}

#[derive(Debug, Clone)]
struct SegmentLayerBuffer {
    left: Vec<f32>,
    right: Vec<f32>,
}

impl SegmentLayerBuffer {
    fn empty() -> Self {
        Self {
            left: Vec::new(),
            right: Vec::new(),
        }
    }

    #[inline]
    fn sample_at(&self, index: usize) -> (f64, f64) {
        if index < self.left.len() {
            (
                sanitize_sample_f64(f64::from(self.left[index])),
                sanitize_sample_f64(f64::from(self.right[index])),
            )
        } else {
            (0.0, 0.0)
        }
    }
}

#[derive(Debug, Clone)]
struct SegmentSlotData {
    layers: [SegmentLayerBuffer; ADAPTIVE_MAX_VERTICAL_LAYERS],
    length_samples: u64,
    timing: SegmentTimingConfig,
}

impl SegmentSlotData {
    fn empty() -> Self {
        Self {
            layers: std::array::from_fn(|_| SegmentLayerBuffer::empty()),
            length_samples: 0,
            timing: SegmentTimingConfig::default(),
        }
    }

    fn recompute_length(&mut self) {
        let mut max_len = 0_u64;
        for layer in &self.layers {
            let len = layer.left.len() as u64;
            if len > max_len {
                max_len = len;
            }
        }
        self.length_samples = max_len;
    }

    #[inline]
    fn entry_sample(&self) -> u64 {
        if self.length_samples == 0 {
            return 0;
        }
        self.timing
            .entry_cue_sample
            .min(self.length_samples.saturating_sub(1))
    }

    #[inline]
    fn advance_playhead(&self, playhead: u64) -> u64 {
        if self.length_samples == 0 {
            return 0;
        }
        let next = playhead.saturating_add(1);
        if self.timing.loop_enabled {
            let loop_start = self.entry_sample();
            let loop_end = if self.timing.exit_cue_sample > loop_start
                && self.timing.exit_cue_sample <= self.length_samples
            {
                self.timing.exit_cue_sample
            } else {
                self.length_samples
            };
            if next >= loop_end { loop_start } else { next }
        } else if next >= self.length_samples {
            self.length_samples
        } else {
            next
        }
    }

    #[inline]
    fn bridge_exit_sample(&self, fallback_fade_samples: u32) -> u64 {
        if self.timing.exit_cue_sample > 0 && self.timing.exit_cue_sample <= self.length_samples {
            self.timing.exit_cue_sample
        } else {
            self.length_samples
                .saturating_sub(u64::from(fallback_fade_samples))
        }
    }
}

pub struct AdaptiveMusicRtEngine {
    sample_rate_hz: f32,
    seed: RenderSeed,
    current_sample: u64,
    active_segment_slot: usize,
    active_playhead: u64,
    incoming_segment_slot: Option<usize>,
    incoming_playhead: u64,
    queued_after_bridge_slot: Option<usize>,
    queued_after_bridge_fade_samples: u32,
    stopped: bool,
    segments: [SegmentSlotData; ADAPTIVE_MAX_SEGMENTS],
    crossfader: CrossfaderState,
    default_crossfade_curve: CrossfadeCurveKind,
    layer_mixer: LayerMixer,
    layer_gain_smoothers: [ParamSmoother; ADAPTIVE_MAX_VERTICAL_LAYERS],
    stinger_pool: StingerPool,
    stinger_duck_smoother: ParamSmoother,
    scheduler: RtCommandScheduler,
    telemetry: RtAdaptiveMusicTelemetry,
}

impl AdaptiveMusicRtEngine {
    pub fn new(sample_rate_hz: f32, seed: RenderSeed) -> Result<Self, AdaptiveDspError> {
        let valid_sr = validate_sample_rate(sample_rate_hz)?;
        let sr_f64 = f64::from(valid_sr);
        let layer_gain_smoothers = [ParamSmoother::new(1.0, DEFAULT_LAYER_SMOOTH_MS, sr_f64);
            ADAPTIVE_MAX_VERTICAL_LAYERS];
        let stinger_duck_smoother = ParamSmoother::new(1.0, DEFAULT_DUCK_SMOOTH_MS, sr_f64);

        Ok(Self {
            sample_rate_hz: valid_sr,
            seed,
            current_sample: 0,
            active_segment_slot: 0,
            active_playhead: 0,
            incoming_segment_slot: None,
            incoming_playhead: 0,
            queued_after_bridge_slot: None,
            queued_after_bridge_fade_samples: 0,
            stopped: false,
            segments: std::array::from_fn(|_| SegmentSlotData::empty()),
            crossfader: CrossfaderState::new(CrossfadeCurveKind::EqualPowerCosSin),
            default_crossfade_curve: CrossfadeCurveKind::EqualPowerCosSin,
            layer_mixer: LayerMixer::new(),
            layer_gain_smoothers,
            stinger_pool: StingerPool::new(),
            stinger_duck_smoother,
            scheduler: RtCommandScheduler::new(),
            telemetry: RtAdaptiveMusicTelemetry::default(),
        })
    }

    pub const fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    pub const fn seed(&self) -> RenderSeed {
        self.seed
    }

    pub const fn current_sample(&self) -> u64 {
        self.current_sample
    }

    pub const fn telemetry(&self) -> RtAdaptiveMusicTelemetry {
        self.telemetry
    }

    pub fn set_crossfade_curve(&mut self, curve: CrossfadeCurveKind) {
        self.default_crossfade_curve = curve;
    }

    pub fn set_layer_smooth_ms(&mut self, smooth_ms: f64) -> Result<(), AdaptiveDspError> {
        if !smooth_ms.is_finite() || !(0.5..=2_000.0).contains(&smooth_ms) {
            return Err(AdaptiveDspError::InvalidParameterValue {
                name: "layer_smooth_ms",
                value: smooth_ms as f32,
            });
        }
        let sr = f64::from(self.sample_rate_hz);
        for smoother in &mut self.layer_gain_smoothers {
            let cur = smoother.current();
            let tgt = smoother.target();
            *smoother = ParamSmoother::new(cur, smooth_ms, sr);
            smoother.set_target(tgt);
        }
        Ok(())
    }

    pub fn set_duck_smooth_ms(&mut self, smooth_ms: f64) -> Result<(), AdaptiveDspError> {
        if !smooth_ms.is_finite() || !(0.5..=2_000.0).contains(&smooth_ms) {
            return Err(AdaptiveDspError::InvalidParameterValue {
                name: "duck_smooth_ms",
                value: smooth_ms as f32,
            });
        }
        let cur = self.stinger_duck_smoother.current();
        let tgt = self.stinger_duck_smoother.target();
        self.stinger_duck_smoother =
            ParamSmoother::new(cur, smooth_ms, f64::from(self.sample_rate_hz));
        self.stinger_duck_smoother.set_target(tgt);
        Ok(())
    }

    pub fn set_segment_timing(
        &mut self,
        segment_slot: usize,
        timing: SegmentTimingConfig,
    ) -> Result<(), AdaptiveDspError> {
        if segment_slot >= ADAPTIVE_MAX_SEGMENTS {
            return Err(AdaptiveDspError::SegmentSlotOutOfRange {
                slot: segment_slot,
                max: ADAPTIVE_MAX_SEGMENTS,
            });
        }
        let total = self.segments[segment_slot].length_samples;
        if timing.exit_cue_sample > 0
            && (timing.entry_cue_sample >= timing.exit_cue_sample
                || (total > 0 && timing.exit_cue_sample > total))
        {
            return Err(AdaptiveDspError::InvalidSegmentCues {
                entry_sample: timing.entry_cue_sample,
                exit_sample: timing.exit_cue_sample,
                total_samples: total,
            });
        }
        if total > 0 && timing.entry_cue_sample >= total {
            return Err(AdaptiveDspError::InvalidSegmentCues {
                entry_sample: timing.entry_cue_sample,
                exit_sample: timing.exit_cue_sample,
                total_samples: total,
            });
        }
        self.segments[segment_slot].timing = timing;
        Ok(())
    }

    pub fn set_layer_base_gain_db(
        &mut self,
        layer_index: usize,
        gain_db: f32,
    ) -> Result<(), AdaptiveDspError> {
        self.layer_mixer.set_layer_base_gain_db(
            layer_index,
            gain_db,
            &mut self.layer_gain_smoothers,
        )
    }

    pub fn set_layer_pan(&mut self, layer_index: usize, pan: f32) -> Result<(), AdaptiveDspError> {
        self.layer_mixer.set_layer_pan(layer_index, pan)
    }

    pub fn set_layer_rtpc_mapping(
        &mut self,
        layer_index: usize,
        mapping: LayerRtpcMapping,
    ) -> Result<(), AdaptiveDspError> {
        self.layer_mixer.set_layer_rtpc_mapping(
            layer_index,
            mapping,
            &mut self.layer_gain_smoothers,
        )
    }

    pub fn set_stinger_duck_config(
        &mut self,
        stinger_slot: usize,
        duck_config: StingerDuckConfig,
    ) -> Result<(), AdaptiveDspError> {
        self.stinger_pool.set_duck_config(stinger_slot, duck_config)
    }

    pub fn reset(&mut self) {
        self.current_sample = 0;
        self.active_segment_slot = 0;
        self.active_playhead = self.segments[0].entry_sample();
        self.incoming_segment_slot = None;
        self.incoming_playhead = 0;
        self.queued_after_bridge_slot = None;
        self.queued_after_bridge_fade_samples = 0;
        self.stopped = false;
        self.crossfader.reset();
        self.scheduler.clear();
        self.stinger_pool.reset(&mut self.stinger_duck_smoother);
        self.layer_mixer
            .reset_runtime_state(&mut self.layer_gain_smoothers);
        self.telemetry = RtAdaptiveMusicTelemetry {
            active_segment_id: 0,
            playhead_in_segment_samples: self.active_playhead,
            ..RtAdaptiveMusicTelemetry::default()
        };
    }

    pub fn load_segment_layer_buffer(
        &mut self,
        segment_slot: usize,
        layer_index: usize,
        left: &[f32],
        right: &[f32],
    ) -> Result<(), AdaptiveDspError> {
        if segment_slot >= ADAPTIVE_MAX_SEGMENTS {
            return Err(AdaptiveDspError::SegmentSlotOutOfRange {
                slot: segment_slot,
                max: ADAPTIVE_MAX_SEGMENTS,
            });
        }
        if layer_index >= ADAPTIVE_MAX_VERTICAL_LAYERS {
            return Err(AdaptiveDspError::LayerIndexOutOfRange {
                layer: layer_index,
                max: ADAPTIVE_MAX_VERTICAL_LAYERS,
            });
        }
        if left.len() != right.len() {
            return Err(AdaptiveDspError::ChannelLengthMismatch {
                left_len: left.len(),
                right_len: right.len(),
            });
        }
        if left.is_empty() {
            return Err(AdaptiveDspError::EmptyAudioBuffer);
        }
        let seg = &mut self.segments[segment_slot];
        seg.layers[layer_index].left = left.to_vec();
        seg.layers[layer_index].right = right.to_vec();
        seg.recompute_length();
        Ok(())
    }

    pub fn load_stinger_buffer(
        &mut self,
        stinger_slot: usize,
        left: &[f32],
        right: &[f32],
    ) -> Result<(), AdaptiveDspError> {
        self.stinger_pool.load_buffer(stinger_slot, left, right)
    }

    pub fn push_rt_command(&mut self, cmd: RtAdaptiveCommand) -> bool {
        self.scheduler.push(cmd)
    }

    #[inline]
    fn begin_transition_to(&mut self, dest_slot: usize, fade_samples: u32) {
        if dest_slot >= ADAPTIVE_MAX_SEGMENTS {
            return;
        }
        if self.crossfader.is_active()
            && let Some(prev_in) = self.incoming_segment_slot
            && self.crossfader.progress_norm() >= 0.5
        {
            self.active_segment_slot = prev_in;
            self.active_playhead = self.incoming_playhead;
        }
        let dest_entry = self.segments[dest_slot].entry_sample();
        if fade_samples == 0 {
            self.active_segment_slot = dest_slot;
            self.active_playhead = dest_entry;
            self.incoming_segment_slot = None;
            self.incoming_playhead = 0;
            self.crossfader.reset();
        } else {
            self.incoming_segment_slot = Some(dest_slot);
            self.incoming_playhead = dest_entry;
            let _ = self
                .crossfader
                .start(fade_samples, self.default_crossfade_curve);
        }
    }

    #[inline]
    fn apply_command(&mut self, cmd: RtAdaptiveCommand) {
        match cmd.kind {
            RtAdaptiveCommandKind::ScheduleTransition => {
                let dest_slot = cmd.target_id as usize;
                if dest_slot >= ADAPTIVE_MAX_SEGMENTS {
                    return;
                }
                self.stopped = false;
                if cmd.flag_bool && (cmd.secondary_id as usize) < ADAPTIVE_MAX_SEGMENTS {
                    let bridge_slot = cmd.secondary_id as usize;
                    self.queued_after_bridge_slot = Some(dest_slot);
                    self.queued_after_bridge_fade_samples = cmd.fade_samples;
                    self.begin_transition_to(bridge_slot, cmd.fade_samples);
                } else {
                    self.queued_after_bridge_slot = None;
                    self.queued_after_bridge_fade_samples = 0;
                    self.begin_transition_to(dest_slot, cmd.fade_samples);
                }
            }
            RtAdaptiveCommandKind::SetRtpcValue => {
                self.layer_mixer.set_rtpc_value(
                    cmd.target_id as usize,
                    cmd.value_f32,
                    &mut self.layer_gain_smoothers,
                );
            }
            RtAdaptiveCommandKind::TriggerStinger => {
                let _ = self
                    .stinger_pool
                    .trigger(cmd.target_id as usize, cmd.value_f32);
            }
            RtAdaptiveCommandKind::SetLayerMute => {
                self.layer_mixer.set_layer_mute(
                    cmd.target_id as usize,
                    cmd.flag_bool,
                    &mut self.layer_gain_smoothers,
                );
            }
            RtAdaptiveCommandKind::SetLayerSolo => {
                self.layer_mixer.set_layer_solo(
                    cmd.target_id as usize,
                    cmd.flag_bool,
                    &mut self.layer_gain_smoothers,
                );
            }
            RtAdaptiveCommandKind::StopAll => {
                self.stopped = true;
                self.incoming_segment_slot = None;
                self.queued_after_bridge_slot = None;
                self.queued_after_bridge_fade_samples = 0;
                self.crossfader.reset();
                self.stinger_pool.stop_all(&mut self.stinger_duck_smoother);
            }
        }
    }

    #[inline]
    fn sample_segment_frame(
        &self,
        segment_slot: usize,
        playhead: u64,
        gains: &[f64; ADAPTIVE_MAX_VERTICAL_LAYERS],
        weight: f64,
        layer_energy_acc: &mut [f64; ADAPTIVE_MAX_VERTICAL_LAYERS],
    ) -> (f64, f64) {
        let seg = &self.segments[segment_slot];
        if seg.length_samples == 0 || playhead >= seg.length_samples {
            return (0.0, 0.0);
        }
        let idx = playhead as usize;
        let mut sum_l = 0.0_f64;
        let mut sum_r = 0.0_f64;

        for (layer_idx, gain) in gains.iter().enumerate() {
            let g = *gain;
            if g <= 0.0 {
                continue;
            }
            let buf = &seg.layers[layer_idx];
            if idx >= buf.left.len() {
                continue;
            }
            let (raw_l, raw_r) = buf.sample_at(idx);
            let (pan_l, pan_r) = match self.layer_mixer.layer(layer_idx) {
                Some(l) => (l.pan_gain_l, l.pan_gain_r),
                None => (1.0, 1.0),
            };
            let out_l = raw_l * g * pan_l;
            let out_r = raw_r * g * pan_r;
            sum_l += out_l;
            sum_r += out_r;
            let wl = out_l * weight;
            let wr = out_r * weight;
            layer_energy_acc[layer_idx] += 0.5 * (wl * wl + wr * wr);
        }
        (sanitize_sample_f64(sum_l), sanitize_sample_f64(sum_r))
    }

    pub fn process_block(
        &mut self,
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> RtAdaptiveMusicTelemetry {
        let frames = out_left.len().min(out_right.len());
        for sample in out_left.iter_mut().skip(frames) {
            *sample = 0.0;
        }
        for sample in out_right.iter_mut().skip(frames) {
            *sample = 0.0;
        }

        let mut layer_energy_acc = [0.0_f64; ADAPTIVE_MAX_VERTICAL_LAYERS];
        let mut master_peak_l = 0.0_f64;
        let mut master_peak_r = 0.0_f64;
        let mut last_duck_linear = self.stinger_duck_smoother.current();
        let mut last_active_stingers = self.stinger_pool.active_count();

        for i in 0..frames {
            while let Some(cmd) = self.scheduler.pop_due(self.current_sample) {
                self.apply_command(cmd);
            }

            if !self.stopped
                && !self.crossfader.is_active()
                && let Some(next_dest) = self.queued_after_bridge_slot
            {
                let bridge_exit = self.segments[self.active_segment_slot]
                    .bridge_exit_sample(self.queued_after_bridge_fade_samples);
                if self.active_playhead >= bridge_exit {
                    let fade = self.queued_after_bridge_fade_samples;
                    self.queued_after_bridge_slot = None;
                    self.queued_after_bridge_fade_samples = 0;
                    self.begin_transition_to(next_dest, fade);
                }
            }

            let layer_gains = self
                .layer_mixer
                .step_smoothers(&mut self.layer_gain_smoothers);

            let (music_l, music_r) = if self.stopped {
                (0.0, 0.0)
            } else if self.crossfader.is_active()
                && let Some(in_slot) = self.incoming_segment_slot
            {
                let (gains, finished) = self.crossfader.next_gains();
                let (out_l, out_r) = self.sample_segment_frame(
                    self.active_segment_slot,
                    self.active_playhead,
                    &layer_gains,
                    gains.out_gain,
                    &mut layer_energy_acc,
                );
                let (in_l, in_r) = self.sample_segment_frame(
                    in_slot,
                    self.incoming_playhead,
                    &layer_gains,
                    gains.in_gain,
                    &mut layer_energy_acc,
                );
                self.active_playhead =
                    self.segments[self.active_segment_slot].advance_playhead(self.active_playhead);
                self.incoming_playhead =
                    self.segments[in_slot].advance_playhead(self.incoming_playhead);
                if finished {
                    self.active_segment_slot = in_slot;
                    self.active_playhead = self.incoming_playhead;
                    self.incoming_segment_slot = None;
                    self.incoming_playhead = 0;
                }
                (
                    sanitize_sample_f64(out_l * gains.out_gain + in_l * gains.in_gain),
                    sanitize_sample_f64(out_r * gains.out_gain + in_r * gains.in_gain),
                )
            } else {
                let (l, r) = self.sample_segment_frame(
                    self.active_segment_slot,
                    self.active_playhead,
                    &layer_gains,
                    1.0,
                    &mut layer_energy_acc,
                );
                self.active_playhead =
                    self.segments[self.active_segment_slot].advance_playhead(self.active_playhead);
                (l, r)
            };

            let (stinger_l, stinger_r, duck_linear, active_stingers) = self
                .stinger_pool
                .process_sample(&mut self.stinger_duck_smoother);
            last_duck_linear = duck_linear;
            last_active_stingers = active_stingers;

            let mix_l = sanitize_sample_f64(music_l * duck_linear + stinger_l);
            let mix_r = sanitize_sample_f64(music_r * duck_linear + stinger_r);

            let out_l_f32 = sanitize_sample_f32(mix_l as f32);
            let out_r_f32 = sanitize_sample_f32(mix_r as f32);
            out_left[i] = out_l_f32;
            out_right[i] = out_r_f32;

            let abs_l = f64::from(out_l_f32).abs();
            let abs_r = f64::from(out_r_f32).abs();
            if abs_l > master_peak_l {
                master_peak_l = abs_l;
            }
            if abs_r > master_peak_r {
                master_peak_r = abs_r;
            }

            self.current_sample = self.current_sample.saturating_add(1);
        }

        let mut layer_rms_linear = [0.0_f32; ADAPTIVE_MAX_VERTICAL_LAYERS];
        if frames > 0 {
            let inv_frames = 1.0 / (frames as f64);
            for (dst, &energy) in layer_rms_linear.iter_mut().zip(layer_energy_acc.iter()) {
                *dst = sanitize_sample_f32((energy * inv_frames).max(0.0).sqrt() as f32);
            }
        }

        let pending_dest = match self.incoming_segment_slot {
            Some(slot) => slot as u32,
            None => match self.queued_after_bridge_slot {
                Some(slot) => slot as u32,
                None => ADAPTIVE_NO_SEGMENT_ID,
            },
        };

        self.telemetry = RtAdaptiveMusicTelemetry {
            active_segment_id: self.active_segment_slot as u32,
            pending_dest_segment_id: pending_dest,
            is_crossfading: self.crossfader.is_active(),
            crossfade_progress_norm: self.crossfader.progress_norm(),
            playhead_in_segment_samples: self.active_playhead,
            active_stinger_count: last_active_stingers,
            stinger_duck_gain_db: linear_to_db_f32(last_duck_linear),
            layer_rms_linear,
            master_peak_l: sanitize_sample_f32(master_peak_l as f32),
            master_peak_r: sanitize_sample_f32(master_peak_r as f32),
        };
        self.telemetry
    }

    pub fn render_offline_reference(
        &mut self,
        commands: &[RtAdaptiveCommand],
        total_frames: usize,
    ) -> Result<(Vec<f32>, Vec<f32>, RtAdaptiveMusicTelemetry), AdaptiveDspError> {
        if total_frames == 0 {
            return Err(AdaptiveDspError::InvalidRenderLength { frames: 0 });
        }
        if commands.len() > ADAPTIVE_MAX_PENDING_COMMANDS {
            return Err(AdaptiveDspError::CommandQueueFull {
                capacity: ADAPTIVE_MAX_PENDING_COMMANDS,
            });
        }
        self.reset();
        for &cmd in commands {
            if !self.push_rt_command(cmd) {
                return Err(AdaptiveDspError::CommandQueueFull {
                    capacity: ADAPTIVE_MAX_PENDING_COMMANDS,
                });
            }
        }
        let mut out_left = vec![0.0_f32; total_frames];
        let mut out_right = vec![0.0_f32; total_frames];
        let telemetry = self.process_block(&mut out_left, &mut out_right);
        Ok((out_left, out_right, telemetry))
    }
}
