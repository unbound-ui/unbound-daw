use unbound_daw_core::midi_fx::NoteRepeatParams;

use crate::midi_fx::types::{
    MidiFxEvent, MidiFxEventBuffer, MidiFxEventKind, MidiFxTransportContext,
};

const MAX_REPEAT_VOICES: usize = 32;

#[derive(Debug, Clone, Copy)]
struct RepeatVoice {
    active: bool,
    pitch: u8,
    base_velocity: u8,
    next_trigger_frame: Option<u64>,
    off_frame: Option<u64>,
    repeat_count: u8,
}

impl RepeatVoice {
    const EMPTY: Self = Self {
        active: false,
        pitch: 0,
        base_velocity: 0,
        next_trigger_frame: None,
        off_frame: None,
        repeat_count: 0,
    };
}

#[derive(Debug, Clone)]
pub struct NoteRepeatProcessor {
    params: NoteRepeatParams,
    voices: [RepeatVoice; MAX_REPEAT_VOICES],
}

impl NoteRepeatProcessor {
    pub const fn new(params: NoteRepeatParams) -> Self {
        Self {
            params,
            voices: [RepeatVoice::EMPTY; MAX_REPEAT_VOICES],
        }
    }

    pub fn process_block(
        &mut self,
        block_start_frame: u64,
        block_frames: usize,
        ctx: MidiFxTransportContext,
        input: &[MidiFxEvent],
        output: &mut MidiFxEventBuffer,
    ) {
        output.clear();
        let block_end = block_start_frame.saturating_add(block_frames as u64);
        let step_frames = self
            .params
            .effective_rate()
            .step_frames(ctx.sample_rate_hz, ctx.bpm_milli)
            .max(1);
        let gate_frames = ((step_frames as f64) * self.params.gate).round().max(1.0) as u64;
        let gate_frames = gate_frames.min(step_frames);
        let mut in_idx = 0;

        loop {
            let mut earliest: Option<u64> = None;
            if in_idx < input.len() {
                let f = block_start_frame.saturating_add(u64::from(input[in_idx].frame_offset));
                if f < block_end {
                    earliest = Some(f);
                }
            }
            for v in &self.voices {
                if !v.active {
                    continue;
                }
                if let Some(off) = v.off_frame
                    && off < block_end
                {
                    earliest = Some(match earliest {
                        Some(cur) => cur.min(off),
                        None => off,
                    });
                }
                if let Some(trig) = v.next_trigger_frame
                    && trig < block_end
                {
                    earliest = Some(match earliest {
                        Some(cur) => cur.min(trig),
                        None => trig,
                    });
                }
            }

            let Some(now) = earliest else {
                break;
            };
            let rel_offset = (now.saturating_sub(block_start_frame)) as u32;

            for v in &mut self.voices {
                if v.active && v.off_frame == Some(now) {
                    let _ = output.push(MidiFxEvent::note_off(rel_offset, v.pitch, 0));
                    v.off_frame = None;
                    if v.next_trigger_frame.is_none() {
                        *v = RepeatVoice::EMPTY;
                    }
                }
            }

            while in_idx < input.len() {
                let ev = input[in_idx];
                let ev_frame = block_start_frame.saturating_add(u64::from(ev.frame_offset));
                if ev_frame != now {
                    break;
                }
                match ev.kind {
                    MidiFxEventKind::NoteOn => {
                        let mut target_idx = None;
                        for (idx, v) in self.voices.iter().enumerate() {
                            if v.active && v.pitch == ev.pitch {
                                target_idx = Some(idx);
                                break;
                            }
                        }
                        if target_idx.is_none() {
                            for (idx, v) in self.voices.iter().enumerate() {
                                if !v.active {
                                    target_idx = Some(idx);
                                    break;
                                }
                            }
                        }
                        if let Some(idx) = target_idx {
                            if self.voices[idx].active && self.voices[idx].off_frame.is_some() {
                                let _ = output.push(MidiFxEvent::note_off(
                                    rel_offset,
                                    self.voices[idx].pitch,
                                    0,
                                ));
                            }
                            self.voices[idx] = RepeatVoice {
                                active: true,
                                pitch: ev.pitch,
                                base_velocity: ev.velocity.clamp(1, 127),
                                next_trigger_frame: Some(now),
                                off_frame: None,
                                repeat_count: 0,
                            };
                        }
                    }
                    MidiFxEventKind::NoteOff => {
                        for v in &mut self.voices {
                            if v.active && v.pitch == ev.pitch {
                                if v.off_frame.is_some() {
                                    let _ =
                                        output.push(MidiFxEvent::note_off(rel_offset, v.pitch, 0));
                                }
                                *v = RepeatVoice::EMPTY;
                            }
                        }
                    }
                }
                in_idx += 1;
            }

            for v in &mut self.voices {
                if v.active && v.next_trigger_frame == Some(now) {
                    if v.off_frame.is_some() {
                        let _ = output.push(MidiFxEvent::note_off(rel_offset, v.pitch, 0));
                    }
                    let factor = (1.0
                        + self.params.velocity_slope * f64::from(v.repeat_count) * 0.12)
                        .clamp(0.1, 2.0);
                    let vel = (f64::from(v.base_velocity) * factor)
                        .round()
                        .clamp(1.0, 127.0) as u8;
                    let _ = output.push(MidiFxEvent::note_on(rel_offset, v.pitch, vel));
                    v.off_frame = Some(now.saturating_add(gate_frames));
                    v.repeat_count = v.repeat_count.saturating_add(1);
                    if self.params.max_repeats > 0 && v.repeat_count >= self.params.max_repeats {
                        v.next_trigger_frame = None;
                    } else {
                        v.next_trigger_frame = Some(now.saturating_add(step_frames));
                    }
                }
            }
        }

        output.sort_stable_in_place();
    }

    pub fn all_notes_off(&mut self, frame_offset: u32, output: &mut MidiFxEventBuffer) {
        for v in &mut self.voices {
            if v.active && v.off_frame.is_some() {
                let _ = output.push(MidiFxEvent::note_off(frame_offset, v.pitch, 0));
            }
            *v = RepeatVoice::EMPTY;
        }
    }
}
