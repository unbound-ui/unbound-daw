use std::f64::consts::PI;
use std::sync::Arc;

use unbound_daw_core::id::{AudioAssetId, BusId, PatchNodeId, SendId, TrackId};
use unbound_daw_core::model::{BusKind, SendTap};
use unbound_daw_core::timebase::SampleRate;

use crate::BLOCK_FRAMES;
use crate::audio_clip::CompiledAudioClip;
use crate::nodes::{BYPASS_CROSSFADE_FRAMES, NodeProcessor, NoteSource, db_to_linear};
use crate::numeric_stability::sanitize_and_flush_f64;
use crate::pdc_graph::{StereoDelayLineF64, StereoSlice, StereoSliceMut};
use crate::smoother::ParamSmoother;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MidiEventKind {
    NoteOff = 0,
    NoteOn = 1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScheduledMidiEvent {
    pub frame: u64,
    pub kind: MidiEventKind,
    pub pitch: u8,
    pub velocity: u8,
    pub note_id: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ChannelBlockMeter {
    pub id: u64,
    pub peak_l: f32,
    pub peak_r: f32,
    pub rms_l: f32,
    pub rms_r: f32,
    pub clipped: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TrackLoadMetric {
    pub track_id: u64,
    pub active_voices: u32,
    pub active_dsp_nodes: u16,
    pub frozen: bool,
    pub render_us: f32,
}

#[derive(Debug, Clone)]
pub struct CompiledNode {
    pub node_id: PatchNodeId,
    pub input_buffers: Vec<usize>,
    pub output_buffer: usize,
    pub receives_external_input: bool,
    pub bypass: bool,
    pub(super) bypass_wet_gain: f64,
    pub processor: NodeProcessor,
}

impl CompiledNode {
    pub fn set_bypass(&mut self, bypass: bool) {
        self.bypass = bypass;
    }

    pub fn latency_samples(&self) -> usize {
        if self.bypass {
            0
        } else {
            self.processor.latency_samples()
        }
    }

    pub fn gain_reduction_db(&self) -> f32 {
        if self.bypass {
            0.0
        } else {
            self.processor.gain_reduction_db()
        }
    }

    pub fn process_with_bypass(
        &mut self,
        in_l: &[f64; BLOCK_FRAMES],
        in_r: &[f64; BLOCK_FRAMES],
        out_l: &mut [f64; BLOCK_FRAMES],
        out_r: &mut [f64; BLOCK_FRAMES],
        start: usize,
        end: usize,
    ) {
        let target_wet = if self.bypass { 0.0 } else { 1.0 };
        if self.bypass && self.bypass_wet_gain <= 0.0 {
            out_l[start..end].copy_from_slice(&in_l[start..end]);
            out_r[start..end].copy_from_slice(&in_r[start..end]);
            return;
        }
        if !self.bypass && self.bypass_wet_gain >= 1.0 {
            self.processor
                .process_range(in_l, in_r, out_l, out_r, start..end, false);
            return;
        }

        self.processor
            .process_range(in_l, in_r, out_l, out_r, start..end, false);
        let step = 1.0 / (BYPASS_CROSSFADE_FRAMES as f64);
        for i in start..end {
            if target_wet > self.bypass_wet_gain {
                self.bypass_wet_gain = (self.bypass_wet_gain + step).min(1.0);
            } else if target_wet < self.bypass_wet_gain {
                self.bypass_wet_gain = (self.bypass_wet_gain - step).max(0.0);
            }
            let wet = self.bypass_wet_gain;
            let dry = 1.0 - wet;
            out_l[i] = in_l[i] * dry + out_l[i] * wet;
            out_r[i] = in_r[i] * dry + out_r[i] * wet;
        }
    }
}

#[derive(Debug, Clone)]
pub struct CompiledSend {
    pub id: SendId,
    pub target_bus_idx: usize,
    pub gain_linear: f64,
    pub gain_smoother: ParamSmoother,
    pub tap: SendTap,
    pub enabled: bool,
    pub pdc_compensation_samples: usize,
    pub pdc_delay: Option<StereoDelayLineF64>,
}

impl CompiledSend {
    pub fn set_gain(&mut self, gain_db: f64, enabled: bool) {
        let gain_linear = db_to_linear(gain_db.clamp(-96.0, 12.0));
        self.gain_linear = gain_linear;
        self.gain_smoother.set_target(gain_linear);
        self.enabled = enabled;
    }
}

#[derive(Debug, Clone)]
pub struct CompiledFrozenBuffer {
    pub asset_id: AudioAssetId,
    pub frame_count: u64,
    pub left: Arc<[f32]>,
    pub right: Arc<[f32]>,
}

#[derive(Debug, Clone)]
pub struct CompiledTrack {
    pub id: TrackId,
    pub audible: bool,
    pub gain_linear: f64,
    pub pan_l: f64,
    pub pan_r: f64,
    pub gain_smoother: ParamSmoother,
    pub pan_l_smoother: ParamSmoother,
    pub pan_r_smoother: ParamSmoother,
    pub output_target: Option<usize>,
    pub sends: Vec<CompiledSend>,
    pub nodes: Vec<CompiledNode>,
    pub output_buffer_idx: usize,
    pub events: Vec<ScheduledMidiEvent>,
    pub audio_clips: Vec<CompiledAudioClip>,
    pub has_audio_clip_injection_node: bool,
    pub frozen_bypass: Option<CompiledFrozenBuffer>,
    pub audio_clip_l: [f64; BLOCK_FRAMES],
    pub audio_clip_r: [f64; BLOCK_FRAMES],
    pub scratch_l: Vec<[f64; BLOCK_FRAMES]>,
    pub scratch_r: Vec<[f64; BLOCK_FRAMES]>,
    pub in_mix_l: [f64; BLOCK_FRAMES],
    pub in_mix_r: [f64; BLOCK_FRAMES],
    pub post_l: [f64; BLOCK_FRAMES],
    pub post_r: [f64; BLOCK_FRAMES],
    pub meter: ChannelBlockMeter,
    pub last_render_us: f32,
    pub pdc_compensation_samples: usize,
    pub pdc_delay: Option<StereoDelayLineF64>,
}

impl CompiledTrack {
    pub const fn is_frozen_bypass(&self) -> bool {
        self.frozen_bypass.is_some()
    }

    pub fn reset_block_render_us(&mut self) {
        self.last_render_us = 0.0;
    }

    pub fn active_voice_count(&self) -> usize {
        if self.frozen_bypass.is_some() {
            return 0;
        }
        self.nodes
            .iter()
            .filter(|node| !node.bypass)
            .map(|node| node.processor.active_voice_count())
            .sum()
    }

    pub fn load_metric(&self) -> TrackLoadMetric {
        TrackLoadMetric {
            track_id: self.id.get(),
            active_voices: self.active_voice_count().min(u32::MAX as usize) as u32,
            active_dsp_nodes: self.active_dsp_nodes().min(usize::from(u16::MAX)) as u16,
            frozen: self.is_frozen_bypass(),
            render_us: self.last_render_us,
        }
    }

    pub fn active_dsp_nodes(&self) -> usize {
        if self.frozen_bypass.is_some() {
            return 0;
        }
        self.nodes
            .iter()
            .filter(|node| !node.bypass && !matches!(node.processor, NodeProcessor::Output { .. }))
            .count()
    }

    pub fn compiled_node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn scheduled_midi_event_count(&self) -> usize {
        self.events.len()
    }

    pub fn latency_samples(&self) -> usize {
        if self.frozen_bypass.is_some() {
            return 0;
        }
        self.nodes.iter().map(CompiledNode::latency_samples).sum()
    }

    pub fn gain_reduction_db(&self) -> f32 {
        if self.frozen_bypass.is_some() {
            return 0.0;
        }
        self.nodes
            .iter()
            .map(CompiledNode::gain_reduction_db)
            .fold(0.0_f32, f32::min)
    }

    pub fn set_tempo_bpm(&mut self, bpm: f64) {
        for node in &mut self.nodes {
            node.processor.set_tempo_bpm(bpm);
        }
    }

    pub fn set_gain_pan(&mut self, gain_db: f64, pan: f64) {
        let gain_linear = db_to_linear(gain_db.clamp(-96.0, 12.0));
        let (pan_l, pan_r) = equal_power_pan_gains(pan);
        self.gain_linear = gain_linear;
        self.pan_l = pan_l;
        self.pan_r = pan_r;
        self.gain_smoother.set_target(gain_linear);
        self.pan_l_smoother.set_target(pan_l);
        self.pan_r_smoother.set_target(pan_r);
    }

    pub fn trigger_live_note_on(&mut self, pitch: u8, velocity: u8) {
        for node in &mut self.nodes {
            node.processor.note_on(pitch, velocity, NoteSource::Live);
        }
    }

    pub fn trigger_live_note_off(&mut self, pitch: u8) {
        for node in &mut self.nodes {
            node.processor.note_off(pitch, NoteSource::Live);
        }
    }

    pub fn release_sequence_notes(&mut self) {
        for node in &mut self.nodes {
            node.processor.release_sequence_notes();
        }
    }

    pub fn all_notes_off(&mut self) {
        for node in &mut self.nodes {
            node.processor.all_notes_off();
        }
    }

    pub fn hard_fade(&mut self, fade_frames: usize) {
        for node in &mut self.nodes {
            node.processor.hard_fade(fade_frames);
        }
    }

    pub fn apply_pdc_delay_to_post(&mut self) {
        if let Some(delay) = &mut self.pdc_delay {
            self.in_mix_l.copy_from_slice(&self.post_l);
            self.in_mix_r.copy_from_slice(&self.post_r);
            let _ = delay.process_block(
                StereoSlice {
                    left: &self.in_mix_l,
                    right: &self.in_mix_r,
                },
                StereoSliceMut {
                    left: &mut self.post_l,
                    right: &mut self.post_r,
                },
            );
        }
    }

    pub fn render_segment(&mut self, start_frame: u64, block_offset: usize, len: usize) {
        if len == 0 {
            return;
        }
        if let Some(frozen) = &self.frozen_bypass {
            let out_idx = self.output_buffer_idx;
            let out_l = &mut self.scratch_l[out_idx];
            let out_r = &mut self.scratch_r[out_idx];
            let src_len = frozen.left.len().min(frozen.right.len()) as u64;
            let valid_frames = frozen.frame_count.min(src_len);
            for local in 0..len {
                let abs_frame = start_frame.saturating_add(local as u64);
                let dst_idx = block_offset + local;
                if abs_frame < valid_frames {
                    let src_idx = abs_frame as usize;
                    out_l[dst_idx] = f64::from(frozen.left[src_idx]);
                    out_r[dst_idx] = f64::from(frozen.right[src_idx]);
                } else {
                    out_l[dst_idx] = 0.0;
                    out_r[dst_idx] = 0.0;
                }
            }
            return;
        }
        let end_frame = start_frame.saturating_add(len as u64);
        if !self.audio_clips.is_empty() {
            self.audio_clip_l[block_offset..block_offset + len].fill(0.0);
            self.audio_clip_r[block_offset..block_offset + len].fill(0.0);
            for clip in &self.audio_clips {
                if clip.start_frame >= end_frame {
                    break;
                }
                clip.mix_into(
                    start_frame,
                    block_offset,
                    len,
                    &mut self.audio_clip_l,
                    &mut self.audio_clip_r,
                );
            }
        }
        let first_idx = self.events.partition_point(|e| e.frame < start_frame);
        let mut ev_idx = first_idx;
        let mut local_cursor = 0usize;

        while local_cursor < len {
            let current_abs = start_frame.saturating_add(local_cursor as u64);
            while ev_idx < self.events.len() && self.events[ev_idx].frame == current_abs {
                let ev = self.events[ev_idx];
                for node in &mut self.nodes {
                    match ev.kind {
                        MidiEventKind::NoteOff => {
                            node.processor.note_off(ev.pitch, NoteSource::Sequence);
                        }
                        MidiEventKind::NoteOn => {
                            node.processor
                                .note_on(ev.pitch, ev.velocity, NoteSource::Sequence);
                        }
                    }
                }
                ev_idx += 1;
            }

            let next_event_frame = if ev_idx < self.events.len() {
                self.events[ev_idx].frame.min(end_frame)
            } else {
                end_frame
            };
            let chunk_len = ((next_event_frame - current_abs) as usize).min(len - local_cursor);
            let seg_start = block_offset + local_cursor;
            let seg_end = seg_start + chunk_len;
            self.process_graph_slice(seg_start, seg_end);
            local_cursor += chunk_len;
        }
    }

    pub fn render_tail_only(&mut self, block_offset: usize, len: usize) {
        if len == 0 {
            return;
        }
        if self.frozen_bypass.is_some() {
            let out_idx = self.output_buffer_idx;
            self.scratch_l[out_idx][block_offset..block_offset + len].fill(0.0);
            self.scratch_r[out_idx][block_offset..block_offset + len].fill(0.0);
            return;
        }
        if !self.audio_clips.is_empty() {
            self.audio_clip_l[block_offset..block_offset + len].fill(0.0);
            self.audio_clip_r[block_offset..block_offset + len].fill(0.0);
        }
        self.process_graph_slice(block_offset, block_offset + len);
    }

    pub(super) fn process_graph_slice(&mut self, start: usize, end: usize) {
        let has_clips = !self.audio_clips.is_empty();
        for node in &mut self.nodes {
            if has_clips && node.receives_external_input {
                self.in_mix_l[start..end].copy_from_slice(&self.audio_clip_l[start..end]);
                self.in_mix_r[start..end].copy_from_slice(&self.audio_clip_r[start..end]);
            } else {
                self.in_mix_l[start..end].fill(0.0);
                self.in_mix_r[start..end].fill(0.0);
            }
            for &src_buf in &node.input_buffers {
                let src_l = &self.scratch_l[src_buf];
                let src_r = &self.scratch_r[src_buf];
                for i in start..end {
                    self.in_mix_l[i] += src_l[i];
                    self.in_mix_r[i] += src_r[i];
                }
            }
            let out_idx = node.output_buffer;
            let out_l = &mut self.scratch_l[out_idx];
            let out_r = &mut self.scratch_r[out_idx];
            node.process_with_bypass(&self.in_mix_l, &self.in_mix_r, out_l, out_r, start, end);
        }
        if has_clips && !self.has_audio_clip_injection_node {
            let out_idx = self.output_buffer_idx;
            for i in start..end {
                self.scratch_l[out_idx][i] += self.audio_clip_l[i];
                self.scratch_r[out_idx][i] += self.audio_clip_r[i];
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct CompiledBus {
    pub id: BusId,
    pub kind: BusKind,
    pub audible: bool,
    pub gain_linear: f64,
    pub pan_l: f64,
    pub pan_r: f64,
    pub gain_smoother: ParamSmoother,
    pub pan_l_smoother: ParamSmoother,
    pub pan_r_smoother: ParamSmoother,
    pub output_target: Option<usize>,
    pub nodes: Vec<CompiledNode>,
    pub output_buffer_idx: usize,
    pub input_l: [f64; BLOCK_FRAMES],
    pub input_r: [f64; BLOCK_FRAMES],
    pub scratch_l: Vec<[f64; BLOCK_FRAMES]>,
    pub scratch_r: Vec<[f64; BLOCK_FRAMES]>,
    pub in_mix_l: [f64; BLOCK_FRAMES],
    pub in_mix_r: [f64; BLOCK_FRAMES],
    pub post_l: [f64; BLOCK_FRAMES],
    pub post_r: [f64; BLOCK_FRAMES],
    pub meter: ChannelBlockMeter,
    pub pdc_compensation_samples: usize,
    pub pdc_delay: Option<StereoDelayLineF64>,
}

impl CompiledBus {
    pub fn apply_pdc_delay_to_post(&mut self) {
        if let Some(delay) = &mut self.pdc_delay {
            self.in_mix_l.copy_from_slice(&self.post_l);
            self.in_mix_r.copy_from_slice(&self.post_r);
            let _ = delay.process_block(
                StereoSlice {
                    left: &self.in_mix_l,
                    right: &self.in_mix_r,
                },
                StereoSliceMut {
                    left: &mut self.post_l,
                    right: &mut self.post_r,
                },
            );
        }
    }
    pub fn latency_samples(&self) -> usize {
        self.nodes.iter().map(CompiledNode::latency_samples).sum()
    }

    pub fn gain_reduction_db(&self) -> f32 {
        self.nodes
            .iter()
            .map(CompiledNode::gain_reduction_db)
            .fold(0.0_f32, f32::min)
    }

    pub fn set_tempo_bpm(&mut self, bpm: f64) {
        for node in &mut self.nodes {
            node.processor.set_tempo_bpm(bpm);
        }
    }

    pub fn set_gain_pan(&mut self, gain_db: f64, pan: f64) {
        let gain_linear = db_to_linear(gain_db.clamp(-96.0, 12.0));
        let (pan_l, pan_r) = equal_power_pan_gains(pan);
        self.gain_linear = gain_linear;
        self.pan_l = pan_l;
        self.pan_r = pan_r;
        self.gain_smoother.set_target(gain_linear);
        self.pan_l_smoother.set_target(pan_l);
        self.pan_r_smoother.set_target(pan_r);
    }

    pub fn process_fx_chain(&mut self) {
        self.process_fx_chain_range(0, BLOCK_FRAMES);
    }

    pub fn process_fx_chain_range(&mut self, start: usize, end: usize) {
        if start >= end {
            return;
        }
        for node in &mut self.nodes {
            if node.receives_external_input {
                self.in_mix_l[start..end].copy_from_slice(&self.input_l[start..end]);
                self.in_mix_r[start..end].copy_from_slice(&self.input_r[start..end]);
            } else {
                self.in_mix_l[start..end].fill(0.0);
                self.in_mix_r[start..end].fill(0.0);
            }
            for &src_buf in &node.input_buffers {
                let src_l = &self.scratch_l[src_buf];
                let src_r = &self.scratch_r[src_buf];
                for i in start..end {
                    self.in_mix_l[i] += src_l[i];
                    self.in_mix_r[i] += src_r[i];
                }
            }
            let out_idx = node.output_buffer;
            let out_l = &mut self.scratch_l[out_idx];
            let out_r = &mut self.scratch_r[out_idx];
            node.process_with_bypass(&self.in_mix_l, &self.in_mix_r, out_l, out_r, start, end);
        }
    }
}

#[derive(Debug, Clone)]
pub struct CompiledFxChain {
    pub nodes: Vec<CompiledNode>,
    pub output_buffer_idx: usize,
    pub scratch_l: Vec<[f64; BLOCK_FRAMES]>,
    pub scratch_r: Vec<[f64; BLOCK_FRAMES]>,
    pub in_mix_l: [f64; BLOCK_FRAMES],
    pub in_mix_r: [f64; BLOCK_FRAMES],
}

impl CompiledFxChain {
    pub fn latency_samples(&self) -> usize {
        self.nodes.iter().map(CompiledNode::latency_samples).sum()
    }

    pub fn gain_reduction_db(&self) -> f32 {
        self.nodes
            .iter()
            .map(CompiledNode::gain_reduction_db)
            .fold(0.0_f32, f32::min)
    }

    pub fn set_tempo_bpm(&mut self, bpm: f64) {
        for node in &mut self.nodes {
            node.processor.set_tempo_bpm(bpm);
        }
    }

    pub fn process_in_place(
        &mut self,
        buf_l: &mut [f64; BLOCK_FRAMES],
        buf_r: &mut [f64; BLOCK_FRAMES],
    ) {
        self.process_in_place_range(buf_l, buf_r, 0, BLOCK_FRAMES);
    }

    pub fn process_in_place_range(
        &mut self,
        buf_l: &mut [f64; BLOCK_FRAMES],
        buf_r: &mut [f64; BLOCK_FRAMES],
        start: usize,
        end: usize,
    ) {
        if start >= end {
            return;
        }
        for node in &mut self.nodes {
            if node.receives_external_input {
                self.in_mix_l[start..end].copy_from_slice(&buf_l[start..end]);
                self.in_mix_r[start..end].copy_from_slice(&buf_r[start..end]);
            } else {
                self.in_mix_l[start..end].fill(0.0);
                self.in_mix_r[start..end].fill(0.0);
            }
            for &src_buf in &node.input_buffers {
                let src_l = &self.scratch_l[src_buf];
                let src_r = &self.scratch_r[src_buf];
                for i in start..end {
                    self.in_mix_l[i] += src_l[i];
                    self.in_mix_r[i] += src_r[i];
                }
            }
            let out_idx = node.output_buffer;
            let out_l = &mut self.scratch_l[out_idx];
            let out_r = &mut self.scratch_r[out_idx];
            node.process_with_bypass(&self.in_mix_l, &self.in_mix_r, out_l, out_r, start, end);
        }
        buf_l[start..end].copy_from_slice(&self.scratch_l[self.output_buffer_idx][start..end]);
        buf_r[start..end].copy_from_slice(&self.scratch_r[self.output_buffer_idx][start..end]);
    }
}

#[derive(Debug, Clone, Copy)]
pub struct MasterDcBlocker {
    r: f64,
    prev_in_l: f64,
    prev_out_l: f64,
    prev_in_r: f64,
    prev_out_r: f64,
}

impl MasterDcBlocker {
    pub fn new(sample_rate: SampleRate) -> Self {
        let sr = f64::from(sample_rate.get());
        let r = (-2.0 * PI * 10.0 / sr).exp();
        Self {
            r,
            prev_in_l: 0.0,
            prev_out_l: 0.0,
            prev_in_r: 0.0,
            prev_out_r: 0.0,
        }
    }

    pub fn process_in_place(
        &mut self,
        left: &mut [f64; BLOCK_FRAMES],
        right: &mut [f64; BLOCK_FRAMES],
    ) {
        for i in 0..BLOCK_FRAMES {
            let xl = sanitize_and_flush_f64(left[i]);
            let yl = sanitize_and_flush_f64(xl - self.prev_in_l + self.r * self.prev_out_l);
            self.prev_in_l = xl;
            self.prev_out_l = yl;
            left[i] = yl;

            let xr = sanitize_and_flush_f64(right[i]);
            let yr = sanitize_and_flush_f64(xr - self.prev_in_r + self.r * self.prev_out_r);
            self.prev_in_r = xr;
            self.prev_out_r = yr;
            right[i] = yr;
        }
    }
}

pub fn equal_power_pan_gains(pan: f64) -> (f64, f64) {
    let clamped = pan.clamp(-1.0, 1.0);
    let theta = (clamped + 1.0) * 0.25 * PI;
    (theta.cos(), theta.sin())
}
