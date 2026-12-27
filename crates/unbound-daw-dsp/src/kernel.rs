use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::{MidiPitch, MidiVelocity, SendTap};
use unbound_daw_core::timebase::SampleFrame;

use crate::plan::{ChannelBlockMeter, CompiledRenderPlan};
use crate::{BLOCK_FRAMES, DspError};

pub const SEEK_HARD_FADE_FRAMES: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopRegion {
    start: SampleFrame,
    end: SampleFrame,
}

impl LoopRegion {
    pub fn new(start: SampleFrame, end: SampleFrame) -> Result<Self, DspError> {
        if end.get() <= start.get() {
            return Err(DspError::InvalidLoopRange {
                start: start.get(),
                end: end.get(),
            });
        }
        Ok(Self { start, end })
    }

    pub const fn start(self) -> SampleFrame {
        self.start
    }

    pub const fn end(self) -> SampleFrame {
        self.end
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KernelEvent {
    SeekFrame(SampleFrame),
    SetLoop(Option<LoopRegion>),
    AllNotesOff,
    LiveNoteOn {
        track_id: TrackId,
        pitch: MidiPitch,
        velocity: MidiVelocity,
    },
    LiveNoteOff {
        track_id: TrackId,
        pitch: MidiPitch,
    },
}

#[derive(Debug, Clone, Copy)]
pub struct BlockOutput {
    pub left: [f32; BLOCK_FRAMES],
    pub right: [f32; BLOCK_FRAMES],
}

impl BlockOutput {
    pub const fn zeroed() -> Self {
        Self {
            left: [0.0; BLOCK_FRAMES],
            right: [0.0; BLOCK_FRAMES],
        }
    }
}

impl Default for BlockOutput {
    fn default() -> Self {
        Self::zeroed()
    }
}

#[derive(Debug, Clone)]
pub struct RenderKernel {
    playhead_frame: u64,
    loop_region: Option<LoopRegion>,
}

impl RenderKernel {
    pub const fn new(initial_frame: SampleFrame) -> Self {
        Self {
            playhead_frame: initial_frame.get(),
            loop_region: None,
        }
    }

    pub const fn playhead(&self) -> SampleFrame {
        SampleFrame::new(self.playhead_frame)
    }

    pub const fn loop_region(&self) -> Option<LoopRegion> {
        self.loop_region
    }

    pub fn set_loop_region(&mut self, region: Option<LoopRegion>) {
        self.loop_region = region;
    }

    pub fn process_block(
        &mut self,
        plan: &mut CompiledRenderPlan,
        is_playing: bool,
        events: &[KernelEvent],
        out: &mut BlockOutput,
    ) {
        let mut winning_seek: Option<SampleFrame> = None;
        for &event in events {
            match event {
                KernelEvent::SeekFrame(frame) => {
                    winning_seek = Some(frame);
                }
                KernelEvent::SetLoop(region) => {
                    self.loop_region = region;
                }
                KernelEvent::AllNotesOff => {
                    plan.all_notes_off();
                }
                KernelEvent::LiveNoteOn {
                    track_id,
                    pitch,
                    velocity,
                } => {
                    for track in &mut plan.tracks {
                        if track.id == track_id {
                            track.trigger_live_note_on(pitch.get(), velocity.get());
                            break;
                        }
                    }
                }
                KernelEvent::LiveNoteOff { track_id, pitch } => {
                    for track in &mut plan.tracks {
                        if track.id == track_id {
                            track.trigger_live_note_off(pitch.get());
                            break;
                        }
                    }
                }
            }
        }

        if let Some(target_frame) = winning_seek {
            plan.hard_fade(SEEK_HARD_FADE_FRAMES);
            self.playhead_frame = target_frame.get();
        }

        if !is_playing {
            for track in &mut plan.tracks {
                track.render_tail_only(0, BLOCK_FRAMES);
            }
        } else {
            let mut cursor = 0usize;
            while cursor < BLOCK_FRAMES {
                let remaining = BLOCK_FRAMES - cursor;
                let (seg_len, wrapped_to) = match self.loop_region {
                    Some(region) if self.playhead_frame < region.end().get() => {
                        let dist = region.end().get() - self.playhead_frame;
                        if dist <= (remaining as u64) {
                            (dist as usize, Some(region.start().get()))
                        } else {
                            (remaining, None)
                        }
                    }
                    _ => (remaining, None),
                };

                let seg_start_frame = self.playhead_frame;
                for track in &mut plan.tracks {
                    track.render_segment(seg_start_frame, cursor, seg_len);
                }

                self.playhead_frame = self.playhead_frame.saturating_add(seg_len as u64);
                cursor += seg_len;

                if let Some(loop_start) = wrapped_to {
                    plan.release_sequence_notes();
                    self.playhead_frame = loop_start;
                }
            }
        }

        for bus in &mut plan.buses {
            bus.input_l.fill(0.0);
            bus.input_r.fill(0.0);
        }
        plan.master_l.fill(0.0);
        plan.master_r.fill(0.0);

        for track in &mut plan.tracks {
            let out_idx = track.output_buffer_idx;
            let raw_l = &track.scratch_l[out_idx];
            let raw_r = &track.scratch_r[out_idx];

            for i in 0..BLOCK_FRAMES {
                let g = track.gain_smoother.next();
                let pl = track.pan_l_smoother.next();
                let pr = track.pan_r_smoother.next();
                track.post_l[i] = raw_l[i] * g * pl;
                track.post_r[i] = raw_r[i] * g * pr;
            }

            track.meter = if track.audible {
                measure_block_meter(track.id.get(), &track.post_l, &track.post_r)
            } else {
                ChannelBlockMeter {
                    id: track.id.get(),
                    ..ChannelBlockMeter::default()
                }
            };

            if !track.audible {
                continue;
            }

            for send in &track.sends {
                if !send.enabled || send.gain_linear == 0.0 {
                    continue;
                }
                let target_bus = &mut plan.buses[send.target_bus_idx];
                let (src_l, src_r) = match send.tap {
                    SendTap::PreFader => (raw_l, raw_r),
                    SendTap::PostFader => (&track.post_l, &track.post_r),
                };
                let sg = send.gain_linear;
                for i in 0..BLOCK_FRAMES {
                    target_bus.input_l[i] += src_l[i] * sg;
                    target_bus.input_r[i] += src_r[i] * sg;
                }
            }

            match track.output_target {
                Some(bus_idx) => {
                    let target_bus = &mut plan.buses[bus_idx];
                    for i in 0..BLOCK_FRAMES {
                        target_bus.input_l[i] += track.post_l[i];
                        target_bus.input_r[i] += track.post_r[i];
                    }
                }
                None => {
                    for i in 0..BLOCK_FRAMES {
                        plan.master_l[i] += track.post_l[i];
                        plan.master_r[i] += track.post_r[i];
                    }
                }
            }
        }

        let bus_count = plan.buses.len();
        for idx in 0..bus_count {
            let (left_slice, right_slice) = plan.buses.split_at_mut(idx + 1);
            let bus = &mut left_slice[idx];
            bus.process_fx_chain();

            let out_idx = bus.output_buffer_idx;
            let raw_l = &bus.scratch_l[out_idx];
            let raw_r = &bus.scratch_r[out_idx];
            for i in 0..BLOCK_FRAMES {
                let g = bus.gain_smoother.next();
                let pl = bus.pan_l_smoother.next();
                let pr = bus.pan_r_smoother.next();
                bus.post_l[i] = raw_l[i] * g * pl;
                bus.post_r[i] = raw_r[i] * g * pr;
            }

            bus.meter = if bus.audible {
                measure_block_meter(bus.id.get(), &bus.post_l, &bus.post_r)
            } else {
                ChannelBlockMeter {
                    id: bus.id.get(),
                    ..ChannelBlockMeter::default()
                }
            };

            if !bus.audible {
                continue;
            }

            match bus.output_target {
                Some(next_idx) if next_idx > idx => {
                    let target = &mut right_slice[next_idx - idx - 1];
                    for i in 0..BLOCK_FRAMES {
                        target.input_l[i] += bus.post_l[i];
                        target.input_r[i] += bus.post_r[i];
                    }
                }
                _ => {
                    for i in 0..BLOCK_FRAMES {
                        plan.master_l[i] += bus.post_l[i];
                        plan.master_r[i] += bus.post_r[i];
                    }
                }
            }
        }

        if let Some(master_fx) = &mut plan.master_fx {
            master_fx.process_in_place(&mut plan.master_l, &mut plan.master_r);
        }

        plan.dc_blocker
            .process_in_place(&mut plan.master_l, &mut plan.master_r);

        for i in 0..BLOCK_FRAMES {
            out.left[i] = plan.safety_limiter.process_sample(plan.master_l[i]) as f32;
            out.right[i] = plan.safety_limiter.process_sample(plan.master_r[i]) as f32;
        }
    }
}

fn measure_block_meter(
    id: u64,
    left: &[f64; BLOCK_FRAMES],
    right: &[f64; BLOCK_FRAMES],
) -> ChannelBlockMeter {
    let mut peak_l = 0.0_f64;
    let mut peak_r = 0.0_f64;
    let mut sq_l = 0.0_f64;
    let mut sq_r = 0.0_f64;
    let mut clipped = false;

    for i in 0..BLOCK_FRAMES {
        let l = left[i];
        let r = right[i];
        if l.is_finite() {
            let a = l.abs();
            if a > peak_l {
                peak_l = a;
            }
            if a >= 1.0 {
                clipped = true;
            }
            sq_l += l * l;
        }
        if r.is_finite() {
            let a = r.abs();
            if a > peak_r {
                peak_r = a;
            }
            if a >= 1.0 {
                clipped = true;
            }
            sq_r += r * r;
        }
    }

    let inv_n = 1.0 / (BLOCK_FRAMES as f64);
    ChannelBlockMeter {
        id,
        peak_l: peak_l as f32,
        peak_r: peak_r as f32,
        rms_l: (sq_l * inv_n).sqrt() as f32,
        rms_r: (sq_r * inv_n).sqrt() as f32,
        clipped,
    }
}
