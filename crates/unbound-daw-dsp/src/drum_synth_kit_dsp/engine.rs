use crate::smoother::flush_denormal;
use crate::{BLOCK_FRAMES, RenderSeed};

use super::voice::DrumVoiceSlot;
use super::{
    DrumSynthEventKind, DrumSynthTriggerEvent, DrumVoiceMeterSnapshot, DrumVoiceModel,
    DrumVoiceParams, MAX_POLYPHONY, MAX_QUEUED_EVENTS, PAD_COUNT,
};

#[derive(Debug, Clone, Copy)]
struct PendingBlockEvent {
    sample_offset: usize,
    kind: DrumSynthEventKind,
}

impl PendingBlockEvent {
    const EMPTY: Self = Self {
        sample_offset: usize::MAX,
        kind: DrumSynthEventKind::ChokeGroup { group_id: 0 },
    };
}

pub struct DrumSynthKitEngine {
    sample_rate: f32,
    seed: RenderSeed,
    trigger_counter: u64,
    pad_params: [DrumVoiceParams; PAD_COUNT],
    voices: [DrumVoiceSlot; MAX_POLYPHONY],
    pending_events: [PendingBlockEvent; MAX_QUEUED_EVENTS],
    pending_count: usize,
    meter: DrumVoiceMeterSnapshot,
}

impl DrumSynthKitEngine {
    pub fn new(sample_rate: f32, seed: RenderSeed) -> Self {
        let sr = if sample_rate.is_finite() {
            sample_rate.max(8000.0)
        } else {
            48_000.0
        };
        let pad_params = std::array::from_fn(|idx| {
            let model = DrumVoiceModel::ALL[idx % DrumVoiceModel::ALL.len()];
            DrumVoiceParams::default_for_model(model)
        });
        let voices = std::array::from_fn(|slot_idx| DrumVoiceSlot::new(sr, seed, slot_idx));
        Self {
            sample_rate: sr,
            seed,
            trigger_counter: 0,
            pad_params,
            voices,
            pending_events: [PendingBlockEvent::EMPTY; MAX_QUEUED_EVENTS],
            pending_count: 0,
            meter: DrumVoiceMeterSnapshot::default(),
        }
    }

    pub fn reset(&mut self, seed: RenderSeed) {
        self.seed = seed;
        self.trigger_counter = 0;
        self.pending_count = 0;
        self.meter = DrumVoiceMeterSnapshot::default();
        for (slot_idx, voice) in self.voices.iter_mut().enumerate() {
            voice.reset(seed, slot_idx);
        }
    }

    pub const fn sample_rate(&self) -> f32 {
        self.sample_rate
    }

    pub fn set_pad_params(&mut self, pad_index: u8, params: DrumVoiceParams) {
        let idx = usize::from(pad_index);
        if idx < PAD_COUNT {
            self.pad_params[idx] = params.sanitized();
        }
    }

    pub fn pad_params(&self, pad_index: u8) -> DrumVoiceParams {
        let idx = usize::from(pad_index);
        if idx < PAD_COUNT {
            self.pad_params[idx]
        } else {
            DrumVoiceParams::default()
        }
    }

    pub fn trigger_pad(&mut self, pad_index: u8, velocity: f32, sample_offset: usize) {
        if usize::from(pad_index) >= PAD_COUNT {
            return;
        }
        self.enqueue_event(PendingBlockEvent {
            sample_offset,
            kind: DrumSynthEventKind::TriggerPad {
                pad_index,
                velocity,
            },
        });
    }

    pub fn choke_group(&mut self, group_id: u8, sample_offset: usize) {
        if group_id == 0 {
            return;
        }
        self.enqueue_event(PendingBlockEvent {
            sample_offset,
            kind: DrumSynthEventKind::ChokeGroup { group_id },
        });
    }

    pub fn process_block(&mut self, out_left: &mut [f32], out_right: &mut [f32]) {
        let frames = out_left.len().min(out_right.len());
        self.meter.pad_peaks = [0.0; PAD_COUNT];
        self.meter.pad_active = [false; PAD_COUNT];
        self.meter.master_peak_left = 0.0;
        self.meter.master_peak_right = 0.0;

        for frame in 0..frames {
            self.dispatch_events_at_frame(frame);
            let (left, right) = self.render_single_frame();
            out_left[frame] = left;
            out_right[frame] = right;
        }

        self.advance_pending_events(frames);
        self.refresh_active_meter_flags();
    }

    pub fn render_offline(
        &mut self,
        events: &[DrumSynthTriggerEvent],
        total_frames: usize,
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) {
        let frames = total_frames.min(out_left.len()).min(out_right.len());
        let mut cursor = 0;
        while cursor < frames {
            let end = (cursor + BLOCK_FRAMES).min(frames);
            for event in events {
                if event.sample_frame >= cursor && event.sample_frame < end {
                    let offset = event.sample_frame - cursor;
                    match event.kind {
                        DrumSynthEventKind::TriggerPad {
                            pad_index,
                            velocity,
                        } => self.trigger_pad(pad_index, velocity, offset),
                        DrumSynthEventKind::ChokeGroup { group_id } => {
                            self.choke_group(group_id, offset);
                        }
                    }
                }
            }
            self.process_block(&mut out_left[cursor..end], &mut out_right[cursor..end]);
            cursor = end;
        }
    }

    pub const fn meter_snapshot(&self) -> DrumVoiceMeterSnapshot {
        self.meter
    }

    pub fn active_voice_count(&self) -> usize {
        self.voices.iter().filter(|v| v.is_active()).count()
    }

    fn enqueue_event(&mut self, event: PendingBlockEvent) {
        if self.pending_count < MAX_QUEUED_EVENTS {
            self.pending_events[self.pending_count] = event;
            self.pending_count += 1;
        }
    }

    fn dispatch_events_at_frame(&mut self, frame: usize) {
        let count = self.pending_count;
        for idx in 0..count {
            let event = self.pending_events[idx];
            if event.sample_offset == frame {
                match event.kind {
                    DrumSynthEventKind::TriggerPad {
                        pad_index,
                        velocity,
                    } => self.apply_trigger_pad(pad_index, velocity),
                    DrumSynthEventKind::ChokeGroup { group_id } => {
                        self.apply_choke_group(group_id);
                    }
                }
            }
        }
    }

    fn advance_pending_events(&mut self, frames: usize) {
        let mut write_idx = 0;
        for read_idx in 0..self.pending_count {
            let mut event = self.pending_events[read_idx];
            if event.sample_offset >= frames {
                event.sample_offset -= frames;
                self.pending_events[write_idx] = event;
                write_idx += 1;
            }
        }
        self.pending_count = write_idx;
    }

    fn apply_choke_group(&mut self, group_id: u8) {
        if group_id == 0 {
            return;
        }
        for voice in &mut self.voices {
            if voice.is_active() && voice.choke_group() == group_id {
                voice.trigger_choke();
            }
        }
    }

    fn apply_trigger_pad(&mut self, pad_index: u8, velocity: f32) {
        let idx = usize::from(pad_index);
        if idx >= PAD_COUNT {
            return;
        }
        let params = self.pad_params[idx];
        if params.choke_group > 0 {
            self.apply_choke_group(params.choke_group);
        }
        let slot_idx = self.select_voice_slot();
        self.trigger_counter = self.trigger_counter.wrapping_add(1);
        self.voices[slot_idx].trigger(pad_index, velocity, params, self.seed, self.trigger_counter);
    }

    fn select_voice_slot(&self) -> usize {
        for (idx, voice) in self.voices.iter().enumerate() {
            if !voice.is_active() {
                return idx;
            }
        }
        let mut chosen = 0;
        let mut oldest_age = 0_u64;
        for (idx, voice) in self.voices.iter().enumerate() {
            if voice.age_samples() >= oldest_age {
                oldest_age = voice.age_samples();
                chosen = idx;
            }
        }
        chosen
    }

    #[inline]
    fn render_single_frame(&mut self) -> (f32, f32) {
        let mut sum_l = 0.0_f64;
        let mut sum_r = 0.0_f64;
        for voice in &mut self.voices {
            if voice.is_active() {
                let (l, r) = voice.process_sample();
                sum_l += l;
                sum_r += r;
                let pad_idx = usize::from(voice.pad_index());
                if pad_idx < PAD_COUNT {
                    let level = voice.last_abs_output() as f32;
                    if level > self.meter.pad_peaks[pad_idx] {
                        self.meter.pad_peaks[pad_idx] = level;
                    }
                }
            }
        }
        let out_l = flush_denormal(sum_l) as f32;
        let out_r = flush_denormal(sum_r) as f32;
        let abs_l = out_l.abs();
        let abs_r = out_r.abs();
        if abs_l > self.meter.master_peak_left {
            self.meter.master_peak_left = abs_l;
        }
        if abs_r > self.meter.master_peak_right {
            self.meter.master_peak_right = abs_r;
        }
        (out_l, out_r)
    }

    fn refresh_active_meter_flags(&mut self) {
        let mut active_count = 0_u8;
        for voice in &self.voices {
            if voice.is_active() {
                active_count = active_count.saturating_add(1);
                let pad_idx = usize::from(voice.pad_index());
                if pad_idx < PAD_COUNT {
                    self.meter.pad_active[pad_idx] = true;
                }
            }
        }
        self.meter.active_voice_count = active_count;
    }
}
