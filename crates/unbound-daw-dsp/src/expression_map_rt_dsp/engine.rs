use thiserror::Error;

use crate::BLOCK_FRAMES;
use crate::expression_map_rt_dsp::cc_smoother::{
    CcSmootherConfig, MAX_SAMPLE_RATE_HZ, MAX_SMOOTH_TAU_MS, MIN_SAMPLE_RATE_HZ, MIN_SMOOTH_TAU_MS,
    MultiChannelCcBank,
};
use crate::expression_map_rt_dsp::crossfade_router::{
    ChannelBlockControlEnvelope, DynamicLayerConfig, MAX_DYNAMIC_LAYERS,
    compute_layer_crossfade_gains,
};
use crate::expression_map_rt_dsp::event_ring::{
    CC_EXPRESSION, CC_MODULATION, CC_VIBRATO, DEFAULT_EVENT_RING_CAPACITY, DispatchedBlockEvent,
    FixedMidiEventRing, FixedRemoteTriggerQueue, MAX_BLOCK_EMITTED_EVENTS,
    MAX_REMOTE_TRIGGERS_PER_BLOCK, MIDI_CHANNEL_COUNT, RemoteKeyswitchPad, RingPushOutcome,
    RtMidiEventKind, ScheduledRtMidiEvent, sort_dispatched_events_in_place,
};

#[derive(Debug, Error, Clone, PartialEq)]
pub enum ExpressionMapRtError {
    #[error(
        "sample rate {0} Hz must be finite and within {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ}"
    )]
    InvalidSampleRate(f64),
    #[error(
        "smoothing time constant {0} ms must be finite and within {MIN_SMOOTH_TAU_MS}..={MAX_SMOOTH_TAU_MS}"
    )]
    InvalidSmoothingTauMs(f64),
    #[error("MIDI channel {0} is out of range 0..=15")]
    InvalidChannel(u8),
    #[error("dynamic layer count {0} must be within 1..={MAX_DYNAMIC_LAYERS}")]
    InvalidLayerCount(usize),
    #[error("block frame count {0} must be within 1..={BLOCK_FRAMES}")]
    InvalidBlockFrames(usize),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExpressionMapRtConfig {
    pub sample_rate_hz: f64,
    pub cc1_tau_ms: f64,
    pub cc11_tau_ms: f64,
    pub cc21_tau_ms: f64,
    pub layer_config: DynamicLayerConfig,
}

impl Default for ExpressionMapRtConfig {
    fn default() -> Self {
        let cc = CcSmootherConfig::default();
        Self {
            sample_rate_hz: cc.sample_rate_hz,
            cc1_tau_ms: cc.cc1_tau_ms,
            cc11_tau_ms: cc.cc11_tau_ms,
            cc21_tau_ms: cc.cc21_tau_ms,
            layer_config: DynamicLayerConfig::default(),
        }
    }
}

impl ExpressionMapRtConfig {
    pub fn validate(&self) -> Result<(), ExpressionMapRtError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(ExpressionMapRtError::InvalidSampleRate(self.sample_rate_hz));
        }
        for tau in [self.cc1_tau_ms, self.cc11_tau_ms, self.cc21_tau_ms] {
            if !tau.is_finite() || !(MIN_SMOOTH_TAU_MS..=MAX_SMOOTH_TAU_MS).contains(&tau) {
                return Err(ExpressionMapRtError::InvalidSmoothingTauMs(tau));
            }
        }
        if self.layer_config.layer_count == 0 || self.layer_config.layer_count > MAX_DYNAMIC_LAYERS
        {
            return Err(ExpressionMapRtError::InvalidLayerCount(
                self.layer_config.layer_count,
            ));
        }
        Ok(())
    }

    pub const fn cc_config(&self) -> CcSmootherConfig {
        CcSmootherConfig {
            sample_rate_hz: self.sample_rate_hz,
            cc1_tau_ms: self.cc1_tau_ms,
            cc11_tau_ms: self.cc11_tau_ms,
            cc21_tau_ms: self.cc21_tau_ms,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockProcessTelemetry {
    pub block_start_sample: u64,
    pub frames_processed: usize,
    pub emitted_events: usize,
    pub remote_triggers_applied: usize,
    pub ring_overflow_drops: u64,
    pub output_overflow_drops: u64,
    pub active_slots: [u32; MIDI_CHANNEL_COUNT],
}

impl BlockProcessTelemetry {
    pub const fn zeroed() -> Self {
        Self {
            block_start_sample: 0,
            frames_processed: 0,
            emitted_events: 0,
            remote_triggers_applied: 0,
            ring_overflow_drops: 0,
            output_overflow_drops: 0,
            active_slots: [0_u32; MIDI_CHANNEL_COUNT],
        }
    }
}

#[derive(Debug, Clone)]
pub struct BlockProcessOutput {
    pub telemetry: BlockProcessTelemetry,
    pub emitted_events: [DispatchedBlockEvent; MAX_BLOCK_EMITTED_EVENTS],
    pub emitted_len: usize,
    pub channels: [ChannelBlockControlEnvelope; MIDI_CHANNEL_COUNT],
}

impl Default for BlockProcessOutput {
    fn default() -> Self {
        Self::new()
    }
}

impl BlockProcessOutput {
    pub const fn new() -> Self {
        Self {
            telemetry: BlockProcessTelemetry::zeroed(),
            emitted_events: [DispatchedBlockEvent::EMPTY; MAX_BLOCK_EMITTED_EVENTS],
            emitted_len: 0,
            channels: [ChannelBlockControlEnvelope::zeroed(); MIDI_CHANNEL_COUNT],
        }
    }

    pub fn emitted_slice(&self) -> &[DispatchedBlockEvent] {
        &self.emitted_events[..self.emitted_len]
    }
}

#[derive(Debug, Clone)]
pub struct OfflineChannelEnvelope {
    pub cc1: Vec<f32>,
    pub cc11: Vec<f32>,
    pub cc21: Vec<f32>,
    pub dynamic_gain: Vec<f32>,
    pub primary_layer_gain: Vec<f32>,
    pub secondary_layer_gain: Vec<f32>,
    pub vibrato_amount: Vec<f32>,
    pub primary_layer_index: Vec<u8>,
    pub secondary_layer_index: Vec<u8>,
    pub active_slot_id: u32,
}

impl OfflineChannelEnvelope {
    fn with_capacity(frames: usize) -> Self {
        Self {
            cc1: Vec::with_capacity(frames),
            cc11: Vec::with_capacity(frames),
            cc21: Vec::with_capacity(frames),
            dynamic_gain: Vec::with_capacity(frames),
            primary_layer_gain: Vec::with_capacity(frames),
            secondary_layer_gain: Vec::with_capacity(frames),
            vibrato_amount: Vec::with_capacity(frames),
            primary_layer_index: Vec::with_capacity(frames),
            secondary_layer_index: Vec::with_capacity(frames),
            active_slot_id: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct OfflineExpressionRenderOutput {
    pub total_frames: usize,
    pub channels: [OfflineChannelEnvelope; MIDI_CHANNEL_COUNT],
    pub emitted_events: Vec<DispatchedBlockEvent>,
    pub active_slots: [u32; MIDI_CHANNEL_COUNT],
}

#[derive(Debug, Clone)]
pub struct ExpressionMapRtEngine<const CAP: usize = DEFAULT_EVENT_RING_CAPACITY> {
    config: ExpressionMapRtConfig,
    ring: FixedMidiEventRing<CAP>,
    remote_queue: FixedRemoteTriggerQueue<MAX_REMOTE_TRIGGERS_PER_BLOCK>,
    cc_bank: MultiChannelCcBank,
    current_sample: u64,
    remote_sequence_counter: u64,
}

impl<const CAP: usize> ExpressionMapRtEngine<CAP> {
    pub fn new(config: ExpressionMapRtConfig) -> Result<Self, ExpressionMapRtError> {
        config.validate()?;
        Ok(Self {
            cc_bank: MultiChannelCcBank::new(config.cc_config()),
            config,
            ring: FixedMidiEventRing::new(),
            remote_queue: FixedRemoteTriggerQueue::new(),
            current_sample: 0,
            remote_sequence_counter: 1,
        })
    }

    pub const fn config(&self) -> ExpressionMapRtConfig {
        self.config
    }

    pub fn reset(&mut self) {
        self.ring.clear();
        self.remote_queue.clear();
        self.cc_bank.reset();
        self.current_sample = 0;
        self.remote_sequence_counter = 1;
    }

    pub fn schedule_event(&mut self, event: ScheduledRtMidiEvent) -> RingPushOutcome {
        self.ring.push(event)
    }

    pub fn trigger_remote_pad(&mut self, pad: RemoteKeyswitchPad) -> RingPushOutcome {
        self.remote_queue.push(pad)
    }

    pub fn set_channel_cc_target_norm(
        &mut self,
        channel: u8,
        controller: u8,
        normalized: f64,
    ) -> Result<(), ExpressionMapRtError> {
        if channel as usize >= MIDI_CHANNEL_COUNT {
            return Err(ExpressionMapRtError::InvalidChannel(channel));
        }
        self.cc_bank
            .set_target_norm(channel, controller, normalized);
        Ok(())
    }

    pub fn active_slot(&self, channel: u8) -> u32 {
        self.cc_bank.channel(channel).active_slot_id()
    }

    pub const fn pending_events(&self) -> usize {
        self.ring.len()
    }

    pub const fn pending_remote_triggers(&self) -> usize {
        self.remote_queue.len()
    }

    pub const fn dropped_events(&self) -> u64 {
        self.ring.dropped_count() + self.remote_queue.dropped_count()
    }

    pub const fn current_sample(&self) -> u64 {
        self.current_sample
    }

    pub fn process_block(&mut self, block_start_sample: u64, out: &mut BlockProcessOutput) {
        self.process_frames_internal(block_start_sample, BLOCK_FRAMES, out);
    }

    pub fn process_block_frames(
        &mut self,
        block_start_sample: u64,
        frames: usize,
        out: &mut BlockProcessOutput,
    ) -> Result<(), ExpressionMapRtError> {
        if frames == 0 || frames > BLOCK_FRAMES {
            return Err(ExpressionMapRtError::InvalidBlockFrames(frames));
        }
        self.process_frames_internal(block_start_sample, frames, out);
        Ok(())
    }

    fn push_emitted_event(
        out: &mut [DispatchedBlockEvent],
        written: &mut usize,
        overflow: &mut u64,
        ev: DispatchedBlockEvent,
    ) {
        if *written < out.len() {
            out[*written] = ev;
            *written += 1;
        } else {
            *overflow = overflow.saturating_add(1);
        }
    }

    fn next_remote_seq(&mut self) -> u64 {
        let seq = self.remote_sequence_counter;
        self.remote_sequence_counter = self.remote_sequence_counter.saturating_add(1);
        seq
    }

    fn apply_event_to_bank(cc_bank: &mut MultiChannelCcBank, ev: &DispatchedBlockEvent) {
        match ev.kind {
            RtMidiEventKind::Keyswitch { slot_id, .. } => {
                cc_bank.set_active_slot(ev.channel, slot_id);
            }
            RtMidiEventKind::ProgramChange { slot_id, .. } => {
                if slot_id != 0 {
                    cc_bank.set_active_slot(ev.channel, slot_id);
                }
            }
            RtMidiEventKind::ControlChange { controller, value } => {
                cc_bank.set_cc_midi(ev.channel, controller, value);
            }
            RtMidiEventKind::NoteOn { slot_id, .. } => {
                if slot_id != 0 {
                    cc_bank.set_active_slot(ev.channel, slot_id);
                }
            }
            RtMidiEventKind::NoteOff { .. } => {}
        }
    }

    fn process_frames_internal(
        &mut self,
        block_start_sample: u64,
        frames: usize,
        out: &mut BlockProcessOutput,
    ) {
        let mut written = 0_usize;
        let mut output_overflow = 0_u64;
        let mut remote_applied = 0_usize;

        while let Some(pad) = self.remote_queue.pop() {
            remote_applied += 1;
            let ks_seq = self.next_remote_seq();
            Self::push_emitted_event(
                &mut out.emitted_events,
                &mut written,
                &mut output_overflow,
                DispatchedBlockEvent {
                    sample_offset: 0,
                    sample_frame: block_start_sample,
                    channel: pad.channel,
                    sequence_id: ks_seq,
                    kind: RtMidiEventKind::Keyswitch {
                        pitch: pad.keyswitch_pitch,
                        velocity: pad.keyswitch_velocity,
                        slot_id: pad.slot_id,
                    },
                    from_remote: true,
                },
            );

            if let Some(program) = pad.program_change {
                let pc_seq = self.next_remote_seq();
                Self::push_emitted_event(
                    &mut out.emitted_events,
                    &mut written,
                    &mut output_overflow,
                    DispatchedBlockEvent {
                        sample_offset: 0,
                        sample_frame: block_start_sample,
                        channel: pad.channel,
                        sequence_id: pc_seq,
                        kind: RtMidiEventKind::ProgramChange {
                            bank_msb: None,
                            bank_lsb: None,
                            program,
                            slot_id: pad.slot_id,
                        },
                        from_remote: true,
                    },
                );
            }

            if let Some(v) = pad.cc1_override {
                let seq = self.next_remote_seq();
                Self::push_emitted_event(
                    &mut out.emitted_events,
                    &mut written,
                    &mut output_overflow,
                    DispatchedBlockEvent {
                        sample_offset: 0,
                        sample_frame: block_start_sample,
                        channel: pad.channel,
                        sequence_id: seq,
                        kind: RtMidiEventKind::ControlChange {
                            controller: CC_MODULATION,
                            value: v,
                        },
                        from_remote: true,
                    },
                );
            }
            if let Some(v) = pad.cc11_override {
                let seq = self.next_remote_seq();
                Self::push_emitted_event(
                    &mut out.emitted_events,
                    &mut written,
                    &mut output_overflow,
                    DispatchedBlockEvent {
                        sample_offset: 0,
                        sample_frame: block_start_sample,
                        channel: pad.channel,
                        sequence_id: seq,
                        kind: RtMidiEventKind::ControlChange {
                            controller: CC_EXPRESSION,
                            value: v,
                        },
                        from_remote: true,
                    },
                );
            }
            if let Some(v) = pad.cc21_override {
                let seq = self.next_remote_seq();
                Self::push_emitted_event(
                    &mut out.emitted_events,
                    &mut written,
                    &mut output_overflow,
                    DispatchedBlockEvent {
                        sample_offset: 0,
                        sample_frame: block_start_sample,
                        channel: pad.channel,
                        sequence_id: seq,
                        kind: RtMidiEventKind::ControlChange {
                            controller: CC_VIBRATO,
                            value: v,
                        },
                        from_remote: true,
                    },
                );
            }
        }

        let (total_written, ring_out_overflow) =
            self.ring
                .drain_block(block_start_sample, frames, &mut out.emitted_events, written);
        output_overflow = output_overflow.saturating_add(ring_out_overflow);
        out.emitted_len = total_written;

        sort_dispatched_events_in_place(&mut out.emitted_events[..total_written]);

        let mut ev_cursor = 0_usize;
        let layer_cfg = self.config.layer_config;

        for frame in 0..frames {
            while ev_cursor < total_written
                && out.emitted_events[ev_cursor].sample_offset as usize == frame
            {
                Self::apply_event_to_bank(&mut self.cc_bank, &out.emitted_events[ev_cursor]);
                ev_cursor += 1;
            }

            for (ch, env) in out.channels.iter_mut().enumerate() {
                let triple = self.cc_bank.channel_mut(ch as u8).next_sample();
                let gains = compute_layer_crossfade_gains(triple, layer_cfg);
                env.cc1[frame] = triple.cc1;
                env.cc11[frame] = triple.cc11;
                env.cc21[frame] = triple.cc21;
                env.dynamic_gain[frame] = gains.master_dynamic_gain;
                env.primary_layer_gain[frame] = gains.primary_gain;
                env.secondary_layer_gain[frame] = gains.secondary_gain;
                env.vibrato_amount[frame] = gains.vibrato_amount;
                env.primary_layer_index[frame] = gains.primary_layer;
                env.secondary_layer_index[frame] = gains.secondary_layer;
            }
        }

        let active_slots = self.cc_bank.active_slots();
        for ch in 0..MIDI_CHANNEL_COUNT {
            out.channels[ch].active_slot_id = active_slots[ch];
        }

        self.current_sample = block_start_sample.saturating_add(frames as u64);
        out.telemetry = BlockProcessTelemetry {
            block_start_sample,
            frames_processed: frames,
            emitted_events: total_written,
            remote_triggers_applied: remote_applied,
            ring_overflow_drops: self.ring.dropped_count(),
            output_overflow_drops: output_overflow,
            active_slots,
        };
    }

    pub fn render_offline_block_equivalent(
        config: ExpressionMapRtConfig,
        events: &[ScheduledRtMidiEvent],
        remote_triggers: &[(u64, RemoteKeyswitchPad)],
        total_frames: usize,
    ) -> Result<OfflineExpressionRenderOutput, ExpressionMapRtError> {
        config.validate()?;
        let mut cc_bank = MultiChannelCcBank::new(config.cc_config());
        let mut channels =
            core::array::from_fn(|_| OfflineChannelEnvelope::with_capacity(total_frames));

        let mut timeline: Vec<DispatchedBlockEvent> =
            Vec::with_capacity(events.len() + remote_triggers.len() * 5);

        let mut next_remote_seq = 1_u64;
        for &(trigger_sample, raw_pad) in remote_triggers {
            if trigger_sample >= total_frames as u64 {
                continue;
            }
            let pad = raw_pad.sanitized();
            let block_offset = (trigger_sample % (BLOCK_FRAMES as u64)) as u16;
            let aligned_sample = trigger_sample - (block_offset as u64);

            timeline.push(DispatchedBlockEvent {
                sample_offset: 0,
                sample_frame: aligned_sample,
                channel: pad.channel,
                sequence_id: next_remote_seq,
                kind: RtMidiEventKind::Keyswitch {
                    pitch: pad.keyswitch_pitch,
                    velocity: pad.keyswitch_velocity,
                    slot_id: pad.slot_id,
                },
                from_remote: true,
            });
            next_remote_seq = next_remote_seq.saturating_add(1);

            if let Some(program) = pad.program_change {
                timeline.push(DispatchedBlockEvent {
                    sample_offset: 0,
                    sample_frame: aligned_sample,
                    channel: pad.channel,
                    sequence_id: next_remote_seq,
                    kind: RtMidiEventKind::ProgramChange {
                        bank_msb: None,
                        bank_lsb: None,
                        program,
                        slot_id: pad.slot_id,
                    },
                    from_remote: true,
                });
                next_remote_seq = next_remote_seq.saturating_add(1);
            }

            if let Some(v) = pad.cc1_override {
                timeline.push(DispatchedBlockEvent {
                    sample_offset: 0,
                    sample_frame: aligned_sample,
                    channel: pad.channel,
                    sequence_id: next_remote_seq,
                    kind: RtMidiEventKind::ControlChange {
                        controller: CC_MODULATION,
                        value: v,
                    },
                    from_remote: true,
                });
                next_remote_seq = next_remote_seq.saturating_add(1);
            }
            if let Some(v) = pad.cc11_override {
                timeline.push(DispatchedBlockEvent {
                    sample_offset: 0,
                    sample_frame: aligned_sample,
                    channel: pad.channel,
                    sequence_id: next_remote_seq,
                    kind: RtMidiEventKind::ControlChange {
                        controller: CC_EXPRESSION,
                        value: v,
                    },
                    from_remote: true,
                });
                next_remote_seq = next_remote_seq.saturating_add(1);
            }
            if let Some(v) = pad.cc21_override {
                timeline.push(DispatchedBlockEvent {
                    sample_offset: 0,
                    sample_frame: aligned_sample,
                    channel: pad.channel,
                    sequence_id: next_remote_seq,
                    kind: RtMidiEventKind::ControlChange {
                        controller: CC_VIBRATO,
                        value: v,
                    },
                    from_remote: true,
                });
                next_remote_seq = next_remote_seq.saturating_add(1);
            }
        }

        let mut next_sched_seq = 1_u64;
        for raw_ev in events {
            let mut clean = raw_ev.sanitized();
            if clean.sequence_id == 0 {
                clean.sequence_id = next_sched_seq;
                next_sched_seq = next_sched_seq.saturating_add(1);
            } else if clean.sequence_id >= next_sched_seq {
                next_sched_seq = clean.sequence_id.saturating_add(1);
            }
            if clean.sample_frame >= total_frames as u64 {
                continue;
            }
            timeline.push(DispatchedBlockEvent {
                sample_offset: (clean.sample_frame % (BLOCK_FRAMES as u64)) as u16,
                sample_frame: clean.sample_frame,
                channel: clean.channel,
                sequence_id: clean.sequence_id,
                kind: clean.kind,
                from_remote: false,
            });
        }

        timeline.sort_by_key(|ev| {
            (
                ev.sample_frame,
                ev.kind.priority().rank(),
                ev.sequence_id,
                ev.channel,
            )
        });

        let mut cursor = 0_usize;
        let layer_cfg = config.layer_config;

        for frame in 0..total_frames {
            while cursor < timeline.len() && timeline[cursor].sample_frame == frame as u64 {
                Self::apply_event_to_bank(&mut cc_bank, &timeline[cursor]);
                cursor += 1;
            }

            for (ch, env) in channels.iter_mut().enumerate() {
                let triple = cc_bank.channel_mut(ch as u8).next_sample();
                let gains = compute_layer_crossfade_gains(triple, layer_cfg);
                env.cc1.push(triple.cc1);
                env.cc11.push(triple.cc11);
                env.cc21.push(triple.cc21);
                env.dynamic_gain.push(gains.master_dynamic_gain);
                env.primary_layer_gain.push(gains.primary_gain);
                env.secondary_layer_gain.push(gains.secondary_gain);
                env.vibrato_amount.push(gains.vibrato_amount);
                env.primary_layer_index.push(gains.primary_layer);
                env.secondary_layer_index.push(gains.secondary_layer);
            }
        }

        let active_slots = cc_bank.active_slots();
        for ch in 0..MIDI_CHANNEL_COUNT {
            channels[ch].active_slot_id = active_slots[ch];
        }

        Ok(OfflineExpressionRenderOutput {
            total_frames,
            channels,
            emitted_events: timeline,
            active_slots,
        })
    }
}
