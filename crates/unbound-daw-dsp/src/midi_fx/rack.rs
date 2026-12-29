use unbound_daw_core::id::TrackId;
use unbound_daw_core::midi_fx::{
    MAX_MIDI_FX_SLOTS, MidiFxParams, TrackMidiFxRack, validate_track_midi_fx_rack,
};

use crate::midi_fx::arpeggiator::ArpeggiatorProcessor;
use crate::midi_fx::chord_trigger::ChordTriggerProcessor;
use crate::midi_fx::note_repeat::NoteRepeatProcessor;
use crate::midi_fx::scale_quantizer::ScaleQuantizerProcessor;
use crate::midi_fx::types::{
    AbsoluteMidiFxEvent, MidiFxEngineError, MidiFxEvent, MidiFxEventBuffer, MidiFxTransportContext,
};
use crate::midi_fx::velocity_curve::VelocityCurveProcessor;
use crate::{DeterministicRng, RenderSeed};

pub const OFFLINE_CHUNK_FRAMES: usize = 2048;

#[derive(Debug, Clone)]
enum MidiFxProcessor {
    Arpeggiator(ArpeggiatorProcessor),
    ChordTrigger(Box<ChordTriggerProcessor>),
    ScaleQuantizer(ScaleQuantizerProcessor),
    NoteRepeat(NoteRepeatProcessor),
    VelocityCurve(VelocityCurveProcessor),
}

#[derive(Debug, Clone)]
struct RackSlotRuntime {
    bypass: bool,
    processor: MidiFxProcessor,
}

#[derive(Debug, Clone)]
pub struct MidiFxRackEngine {
    bypass: bool,
    slots: [Option<RackSlotRuntime>; MAX_MIDI_FX_SLOTS],
    slot_count: usize,
    buf_a: MidiFxEventBuffer,
    buf_b: MidiFxEventBuffer,
}

impl MidiFxRackEngine {
    pub fn from_rack(rack: &TrackMidiFxRack, seed: RenderSeed) -> Result<Self, MidiFxEngineError> {
        validate_track_midi_fx_rack(TrackId::new(0), rack)?;
        let mut slots: [Option<RackSlotRuntime>; MAX_MIDI_FX_SLOTS] =
            [None, None, None, None, None, None, None, None];
        for (idx, slot) in rack.slots.iter().enumerate() {
            let salt = slot.id.get().wrapping_mul(31).wrapping_add(idx as u64 + 1);
            let rng = DeterministicRng::derive(seed, salt);
            let processor = match &slot.params {
                MidiFxParams::Arpeggiator(p) => {
                    MidiFxProcessor::Arpeggiator(ArpeggiatorProcessor::new(p.clone(), rng))
                }
                MidiFxParams::ChordTrigger(p) => {
                    MidiFxProcessor::ChordTrigger(Box::new(ChordTriggerProcessor::new(p)))
                }
                MidiFxParams::ScaleQuantizer(p) => {
                    MidiFxProcessor::ScaleQuantizer(ScaleQuantizerProcessor::new(p.clone()))
                }
                MidiFxParams::NoteRepeat(p) => {
                    MidiFxProcessor::NoteRepeat(NoteRepeatProcessor::new(p.clone()))
                }
                MidiFxParams::VelocityCurve(p) => {
                    MidiFxProcessor::VelocityCurve(VelocityCurveProcessor::new(p.clone(), rng))
                }
            };
            slots[idx] = Some(RackSlotRuntime {
                bypass: slot.bypass,
                processor,
            });
        }
        Ok(Self {
            bypass: rack.bypass,
            slots,
            slot_count: rack.slots.len(),
            buf_a: MidiFxEventBuffer::new(),
            buf_b: MidiFxEventBuffer::new(),
        })
    }

    pub const fn is_bypassed(&self) -> bool {
        self.bypass
    }

    pub const fn slot_count(&self) -> usize {
        self.slot_count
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
        if block_frames == 0 {
            return;
        }
        if self.bypass || self.slot_count == 0 {
            output.copy_from_slice(input);
            output.sort_stable_in_place();
            return;
        }

        self.buf_a.copy_from_slice(input);
        self.buf_a.sort_stable_in_place();
        let mut read_from_a = true;

        for idx in 0..self.slot_count {
            let Some(slot) = self.slots[idx].as_mut() else {
                continue;
            };
            if slot.bypass {
                continue;
            }
            let (src, dst) = if read_from_a {
                (self.buf_a.as_slice(), &mut self.buf_b)
            } else {
                (self.buf_b.as_slice(), &mut self.buf_a)
            };
            match &mut slot.processor {
                MidiFxProcessor::Arpeggiator(proc) => {
                    proc.process_block(block_start_frame, block_frames, ctx, src, dst);
                }
                MidiFxProcessor::ChordTrigger(proc) => {
                    proc.process_block(block_start_frame, block_frames, src, dst);
                }
                MidiFxProcessor::ScaleQuantizer(proc) => {
                    proc.process_block(src, dst);
                }
                MidiFxProcessor::NoteRepeat(proc) => {
                    proc.process_block(block_start_frame, block_frames, ctx, src, dst);
                }
                MidiFxProcessor::VelocityCurve(proc) => {
                    proc.process_block(src, dst);
                }
            }
            read_from_a = !read_from_a;
        }

        let final_slice = if read_from_a {
            self.buf_a.as_slice()
        } else {
            self.buf_b.as_slice()
        };
        output.copy_from_slice(final_slice);
        output.sort_stable_in_place();
    }

    pub fn all_notes_off(&mut self, frame_offset: u32, output: &mut MidiFxEventBuffer) {
        output.clear();
        for idx in 0..self.slot_count {
            let Some(slot) = self.slots[idx].as_mut() else {
                continue;
            };
            match &mut slot.processor {
                MidiFxProcessor::Arpeggiator(proc) => proc.all_notes_off(frame_offset, output),
                MidiFxProcessor::ChordTrigger(proc) => proc.all_notes_off(frame_offset, output),
                MidiFxProcessor::ScaleQuantizer(proc) => proc.all_notes_off(frame_offset, output),
                MidiFxProcessor::NoteRepeat(proc) => proc.all_notes_off(frame_offset, output),
                MidiFxProcessor::VelocityCurve(proc) => proc.all_notes_off(frame_offset, output),
            }
        }
        output.sort_stable_in_place();
    }

    pub fn process_offline(
        &mut self,
        total_frames: u64,
        ctx: MidiFxTransportContext,
        input: &[AbsoluteMidiFxEvent],
    ) -> Result<Vec<AbsoluteMidiFxEvent>, MidiFxEngineError> {
        if !ctx.is_valid() {
            return Err(MidiFxEngineError::InvalidTransport {
                sample_rate_hz: ctx.sample_rate_hz,
                bpm_milli: ctx.bpm_milli,
            });
        }
        let mut sorted_input = input.to_vec();
        sorted_input.sort_by_key(|e| (e.frame, e.kind, e.pitch));

        let mut results = Vec::new();
        let mut chunk_in = MidiFxEventBuffer::new();
        let mut chunk_out = MidiFxEventBuffer::new();
        let mut in_cursor = 0;
        let mut block_start = 0_u64;

        while block_start < total_frames {
            let remaining = total_frames.saturating_sub(block_start);
            let block_frames = (remaining.min(OFFLINE_CHUNK_FRAMES as u64)) as usize;
            let block_end = block_start.saturating_add(block_frames as u64);

            chunk_in.clear();
            while in_cursor < sorted_input.len() && sorted_input[in_cursor].frame < block_end {
                let ev = sorted_input[in_cursor];
                if ev.frame >= block_start {
                    let _ = chunk_in.push(MidiFxEvent {
                        frame_offset: (ev.frame - block_start) as u32,
                        kind: ev.kind,
                        pitch: ev.pitch,
                        velocity: ev.velocity,
                    });
                }
                in_cursor += 1;
            }

            self.process_block(
                block_start,
                block_frames,
                ctx,
                chunk_in.as_slice(),
                &mut chunk_out,
            );

            for &ev in chunk_out.as_slice() {
                results.push(AbsoluteMidiFxEvent {
                    frame: block_start.saturating_add(u64::from(ev.frame_offset)),
                    kind: ev.kind,
                    pitch: ev.pitch,
                    velocity: ev.velocity,
                });
            }
            block_start = block_end;
        }

        Ok(results)
    }
}
