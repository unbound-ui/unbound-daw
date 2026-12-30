mod automation_apply;

use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::{MidiPitch, MidiVelocity, SendTap};
use unbound_daw_core::timebase::SampleFrame;

use crate::automation::CompiledParamTarget;
use crate::nodes::db_to_linear;
use crate::numeric_stability::FrameAnchoredClock;
use crate::pdc_graph::{StereoSlice, StereoSliceMut};
use crate::plan::{ChannelBlockMeter, CompiledRenderPlan, equal_power_pan_gains};
use crate::{BLOCK_FRAMES, DspError};

pub const SEEK_HARD_FADE_FRAMES: usize = 64;
const AUTO_SUBBLOCK_FRAMES: usize = 8;

use automation_apply::{
    apply_bus_node_params, apply_master_node_params, has_bus_node_targets, has_master_node_targets,
    measure_block_meter, render_tracks_paused_with_automation,
    render_tracks_playing_with_automation,
};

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
                    plan.m6.all_notes_off(&mut plan.tracks);
                }
                KernelEvent::LiveNoteOn {
                    track_id,
                    pitch,
                    velocity,
                } => {
                    for (track_idx, track) in plan.tracks.iter_mut().enumerate() {
                        if track.id == track_id {
                            if !plan
                                .m6
                                .queue_live_note_on(track_idx, pitch.get(), velocity.get())
                            {
                                track.trigger_live_note_on(pitch.get(), velocity.get());
                            }
                            plan.automation.trigger_live_note_on(track_idx);
                            break;
                        }
                    }
                }
                KernelEvent::LiveNoteOff { track_id, pitch } => {
                    for (track_idx, track) in plan.tracks.iter_mut().enumerate() {
                        if track.id == track_id {
                            if !plan.m6.queue_live_note_off(track_idx, pitch.get()) {
                                track.trigger_live_note_off(pitch.get());
                            }
                            plan.automation.trigger_live_note_off(track_idx);
                            break;
                        }
                    }
                }
            }
        }

        if let Some(target_frame) = winning_seek {
            plan.hard_fade(SEEK_HARD_FADE_FRAMES);
            plan.m6.all_notes_off(&mut plan.tracks);
            self.playhead_frame = target_frame.get();
        }

        let block_bpm = plan
            .tempo_integrator
            .bpm_at_sample(SampleFrame::new(self.playhead_frame));
        plan.sync_tempo_bpm(block_bpm);

        let has_automation = !plan.automation.is_empty();
        if has_automation {
            fill_block_frames(
                &mut plan.automation.block_frames,
                self.playhead_frame,
                self.loop_region,
                is_playing,
            );
            let sr_hz = f64::from(plan.sample_rate().get());
            plan.automation.prepare_modulators_with_tempo(
                &plan.tracks,
                sr_hz,
                is_playing,
                &plan.tempo_integrator,
            );
        }

        for track in &mut plan.tracks {
            track.reset_block_render_us();
        }

        let block_start_frame = self.playhead_frame;
        if !is_playing {
            if has_automation {
                render_tracks_paused_with_automation(plan, block_start_frame);
            } else {
                for track in &mut plan.tracks {
                    track.render_tail_only(0, BLOCK_FRAMES);
                }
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
                let sr_hz_u32 = plan.sample_rate().get();
                if has_automation {
                    render_tracks_playing_with_automation(plan, seg_start_frame, cursor, seg_len);
                } else {
                    for (track_idx, track) in plan.tracks.iter_mut().enumerate() {
                        if plan.m6.has_active_m6_stage {
                            plan.m6.render_track_segment(
                                track,
                                track_idx,
                                seg_start_frame,
                                cursor,
                                seg_len,
                                sr_hz_u32,
                            );
                        } else {
                            track.render_segment(seg_start_frame, cursor, seg_len);
                        }
                    }
                }

                plan.m6.advance_session_block(seg_len);
                self.playhead_frame = self.playhead_frame.saturating_add(seg_len as u64);
                cursor += seg_len;

                if let Some(loop_start) = wrapped_to {
                    plan.release_sequence_notes();
                    plan.m6.all_notes_off(&mut plan.tracks);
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

        let used_group_bus_adapter = if plan.use_group_bus_fast_path && !has_automation {
            if let Some(adapter) = &mut plan.group_bus_adapter {
                if adapter
                    .mix_block_from_tracks_f64(&plan.tracks, &mut plan.master_l, &mut plan.master_r)
                    .is_ok()
                {
                    for meter in adapter.track_meters() {
                        if let Some(track) = plan.tracks.iter_mut().find(|t| t.id.get() == meter.id)
                        {
                            track.meter = meter;
                        }
                    }
                    for meter in adapter.bus_meters() {
                        if let Some(bus) = plan.buses.iter_mut().find(|b| b.id.get() == meter.id) {
                            bus.meter = meter;
                        }
                    }
                    true
                } else {
                    false
                }
            } else {
                false
            }
        } else {
            false
        };

        if !used_group_bus_adapter {
            let track_count = plan.tracks.len();
            for track_idx in 0..track_count {
                let gain_target_idx = if has_automation {
                    plan.automation
                        .find_target(CompiledParamTarget::TrackGainDb { track_idx })
                } else {
                    None
                };
                let pan_target_idx = if has_automation {
                    plan.automation
                        .find_target(CompiledParamTarget::TrackPan { track_idx })
                } else {
                    None
                };

                let track = &mut plan.tracks[track_idx];
                let out_idx = track.output_buffer_idx;

                for i in 0..BLOCK_FRAMES {
                    let g = if let Some(t_idx) = gain_target_idx
                        && let Some(db) = plan.automation.evaluate_target_at(t_idx, i)
                    {
                        let lin = db_to_linear(db.clamp(-96.0, 12.0));
                        track.gain_smoother.reset(lin);
                        lin
                    } else {
                        track.gain_smoother.next()
                    };
                    let (pl, pr) = if let Some(t_idx) = pan_target_idx
                        && let Some(pan) = plan.automation.evaluate_target_at(t_idx, i)
                    {
                        let (l_g, r_g) = equal_power_pan_gains(pan);
                        track.pan_l_smoother.reset(l_g);
                        track.pan_r_smoother.reset(r_g);
                        (l_g, r_g)
                    } else {
                        (track.pan_l_smoother.next(), track.pan_r_smoother.next())
                    };
                    track.post_l[i] = track.scratch_l[out_idx][i] * g * pl;
                    track.post_r[i] = track.scratch_r[out_idx][i] * g * pr;
                }

                plan.m6.apply_track_vca_gain(track, track_idx);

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

                let send_count = track.sends.len();
                for send_idx in 0..send_count {
                    let send_target_idx = if has_automation {
                        plan.automation
                            .find_target(CompiledParamTarget::TrackSendGainDb {
                                track_idx,
                                send_idx,
                            })
                    } else {
                        None
                    };
                    let send = &mut plan.tracks[track_idx].sends[send_idx];
                    if !send.enabled {
                        continue;
                    }
                    if send_target_idx.is_none()
                        && send.gain_linear == 0.0
                        && send.gain_smoother.is_settled()
                    {
                        continue;
                    }
                    let target_bus_idx = send.target_bus_idx;
                    let tap = send.tap;
                    let target_bus = &mut plan.buses[target_bus_idx];
                    let track_ref = &mut plan.tracks[track_idx];
                    let send_ref = &mut track_ref.sends[send_idx];
                    let out_idx = track_ref.output_buffer_idx;

                    let mut send_in_l = [0.0_f64; BLOCK_FRAMES];
                    let mut send_in_r = [0.0_f64; BLOCK_FRAMES];
                    for i in 0..BLOCK_FRAMES {
                        let sg = if let Some(t_idx) = send_target_idx
                            && let Some(db) = plan.automation.evaluate_target_at(t_idx, i)
                        {
                            let lin = db_to_linear(db.clamp(-96.0, 12.0));
                            send_ref.gain_smoother.reset(lin);
                            lin
                        } else {
                            send_ref.gain_smoother.next()
                        };
                        let (src_l, src_r) = match tap {
                            SendTap::PreFader => (
                                track_ref.scratch_l[out_idx][i],
                                track_ref.scratch_r[out_idx][i],
                            ),
                            SendTap::PostFader => (track_ref.post_l[i], track_ref.post_r[i]),
                        };
                        send_in_l[i] = src_l * sg;
                        send_in_r[i] = src_r * sg;
                    }
                    if let Some(delay) = &mut send_ref.pdc_delay {
                        let mut send_out_l = [0.0_f64; BLOCK_FRAMES];
                        let mut send_out_r = [0.0_f64; BLOCK_FRAMES];
                        let _ = delay.process_block(
                            StereoSlice {
                                left: &send_in_l,
                                right: &send_in_r,
                            },
                            StereoSliceMut {
                                left: &mut send_out_l,
                                right: &mut send_out_r,
                            },
                        );
                        for i in 0..BLOCK_FRAMES {
                            target_bus.input_l[i] += send_out_l[i];
                            target_bus.input_r[i] += send_out_r[i];
                        }
                    } else {
                        for i in 0..BLOCK_FRAMES {
                            target_bus.input_l[i] += send_in_l[i];
                            target_bus.input_r[i] += send_in_r[i];
                        }
                    }
                }

                plan.tracks[track_idx].apply_pdc_delay_to_post();
                let track = &plan.tracks[track_idx];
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
                let bus_gain_target = if has_automation {
                    plan.automation
                        .find_target(CompiledParamTarget::BusGainDb { bus_idx: idx })
                } else {
                    None
                };
                let bus_pan_target = if has_automation {
                    plan.automation
                        .find_target(CompiledParamTarget::BusPan { bus_idx: idx })
                } else {
                    None
                };
                let has_bus_node_auto =
                    has_automation && has_bus_node_targets(&plan.automation, idx);

                let (left_slice, right_slice) = plan.buses.split_at_mut(idx + 1);
                let bus = &mut left_slice[idx];
                if has_bus_node_auto {
                    let mut clock = FrameAnchoredClock::new(AUTO_SUBBLOCK_FRAMES, block_start_frame);
                    clock.plan_block(BLOCK_FRAMES, |slice| {
                        if slice.triggers_update || slice.block_offset == 0 {
                            apply_bus_node_params(
                                &mut plan.automation,
                                idx,
                                bus,
                                slice.block_offset,
                            );
                        }
                        bus.process_fx_chain_range(
                            slice.block_offset,
                            slice.block_offset + slice.len,
                        );
                    });
                } else {
                    bus.process_fx_chain();
                }

                let out_idx = bus.output_buffer_idx;
                for i in 0..BLOCK_FRAMES {
                    let g = if let Some(t_idx) = bus_gain_target
                        && let Some(db) = plan.automation.evaluate_target_at(t_idx, i)
                    {
                        let lin = db_to_linear(db.clamp(-96.0, 12.0));
                        bus.gain_smoother.reset(lin);
                        lin
                    } else {
                        bus.gain_smoother.next()
                    };
                    let (pl, pr) = if let Some(t_idx) = bus_pan_target
                        && let Some(pan) = plan.automation.evaluate_target_at(t_idx, i)
                    {
                        let (l_g, r_g) = equal_power_pan_gains(pan);
                        bus.pan_l_smoother.reset(l_g);
                        bus.pan_r_smoother.reset(r_g);
                        (l_g, r_g)
                    } else {
                        (bus.pan_l_smoother.next(), bus.pan_r_smoother.next())
                    };
                    bus.post_l[i] = bus.scratch_l[out_idx][i] * g * pl;
                    bus.post_r[i] = bus.scratch_r[out_idx][i] * g * pr;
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

                bus.apply_pdc_delay_to_post();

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
        }

        plan.modular
            .process_and_mix_block(&mut plan.master_l, &mut plan.master_r);
        plan.spatial_reverb
            .process_master_block(&mut plan.master_l, &mut plan.master_r);

        if let Some(master_fx) = &mut plan.master_fx {
            if has_automation && has_master_node_targets(&plan.automation) {
                let mut clock = FrameAnchoredClock::new(AUTO_SUBBLOCK_FRAMES, block_start_frame);
                clock.plan_block(BLOCK_FRAMES, |slice| {
                    if slice.triggers_update || slice.block_offset == 0 {
                        apply_master_node_params(
                            &mut plan.automation,
                            master_fx,
                            slice.block_offset,
                        );
                    }
                    master_fx.process_in_place_range(
                        &mut plan.master_l,
                        &mut plan.master_r,
                        slice.block_offset,
                        slice.block_offset + slice.len,
                    );
                });
            } else {
                master_fx.process_in_place(&mut plan.master_l, &mut plan.master_r);
            }
        }

        plan.dc_blocker
            .process_in_place(&mut plan.master_l, &mut plan.master_r);

        for i in 0..BLOCK_FRAMES {
            out.left[i] = plan.safety_limiter.process_sample(plan.master_l[i]) as f32;
            out.right[i] = plan.safety_limiter.process_sample(plan.master_r[i]) as f32;
        }
    }
}

fn fill_block_frames(
    out_frames: &mut [u64; BLOCK_FRAMES],
    start_playhead: u64,
    loop_region: Option<LoopRegion>,
    is_playing: bool,
) {
    if !is_playing {
        out_frames.fill(start_playhead);
        return;
    }
    let mut playhead = start_playhead;
    let mut cursor = 0usize;
    while cursor < BLOCK_FRAMES {
        let remaining = BLOCK_FRAMES - cursor;
        let (seg_len, wrapped_to) = match loop_region {
            Some(region) if playhead < region.end().get() => {
                let dist = region.end().get() - playhead;
                if dist <= (remaining as u64) {
                    (dist as usize, Some(region.start().get()))
                } else {
                    (remaining, None)
                }
            }
            _ => (remaining, None),
        };
        for offset in 0..seg_len {
            out_frames[cursor + offset] = playhead.saturating_add(offset as u64);
        }
        playhead = playhead.saturating_add(seg_len as u64);
        cursor += seg_len;
        if let Some(loop_start) = wrapped_to {
            playhead = loop_start;
        }
    }
}
