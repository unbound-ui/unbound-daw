use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
use std::sync::Arc;

use unbound_daw_core::id::{BusId, PatchNodeId, ProjectRevision, TrackId};
use unbound_daw_core::model::{BusKind, BusTarget, MixerBus, ModelError, Project, SendTap, Track};
use unbound_daw_core::patch::{ParamKey, ParamValue, PatchGraph, PatchNode, PortKind};
use unbound_daw_core::timebase::{RoundingMode, SampleRate};

use crate::nodes::{
    BYPASS_CROSSFADE_FRAMES, Compressor, CompressorParams, DrumKit, DrumKitParams, NodeProcessor,
    NoteSource, ParametricEq, ParametricEqParams, Reverb, ReverbParams, SoftLimiter,
    SoftLimiterParams, StereoDelay, StereoDelayParams, SvfFilter, SvfMode, SvfParams, SynthBass,
    SynthBassParams, SynthLead, SynthLeadParams, SynthPad, SynthPadParams, SynthPluck,
    SynthPluckParams, SynthPoly, SynthPolyParams, Waveform, db_to_linear,
};
use crate::smoother::ParamSmoother;
use crate::{
    BLOCK_FRAMES, DspError, DspNodeRegistry, NODE_KIND_DRUM_KIT, NODE_KIND_FX_COMPRESSOR,
    NODE_KIND_FX_PARAMETRIC_EQ, NODE_KIND_FX_REVERB, NODE_KIND_FX_SOFT_LIMITER,
    NODE_KIND_FX_STEREO_DELAY, NODE_KIND_FX_SVF_FILTER, NODE_KIND_OUTPUT, NODE_KIND_SYNTH_BASS,
    NODE_KIND_SYNTH_LEAD, NODE_KIND_SYNTH_PAD, NODE_KIND_SYNTH_PLUCK, NODE_KIND_SYNTH_POLY,
    RenderSeed,
};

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

#[derive(Debug, Clone)]
pub struct CompiledNode {
    pub node_id: PatchNodeId,
    pub input_buffers: Vec<usize>,
    pub output_buffer: usize,
    pub receives_external_input: bool,
    pub bypass: bool,
    bypass_wet_gain: f64,
    pub processor: NodeProcessor,
}

impl CompiledNode {
    pub fn set_bypass(&mut self, bypass: bool) {
        self.bypass = bypass;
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

#[derive(Debug, Clone, Copy)]
pub struct CompiledSend {
    pub target_bus_idx: usize,
    pub gain_linear: f64,
    pub tap: SendTap,
    pub enabled: bool,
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
    pub scratch_l: Vec<[f64; BLOCK_FRAMES]>,
    pub scratch_r: Vec<[f64; BLOCK_FRAMES]>,
    pub in_mix_l: [f64; BLOCK_FRAMES],
    pub in_mix_r: [f64; BLOCK_FRAMES],
    pub post_l: [f64; BLOCK_FRAMES],
    pub post_r: [f64; BLOCK_FRAMES],
    pub meter: ChannelBlockMeter,
}

impl CompiledTrack {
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

    pub fn render_segment(&mut self, start_frame: u64, block_offset: usize, len: usize) {
        if len == 0 {
            return;
        }
        let end_frame = start_frame.saturating_add(len as u64);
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
        self.process_graph_slice(block_offset, block_offset + len);
    }

    fn process_graph_slice(&mut self, start: usize, end: usize) {
        for node in &mut self.nodes {
            self.in_mix_l[start..end].fill(0.0);
            self.in_mix_r[start..end].fill(0.0);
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
}

impl CompiledBus {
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
        for node in &mut self.nodes {
            if node.receives_external_input {
                self.in_mix_l = self.input_l;
                self.in_mix_r = self.input_r;
            } else {
                self.in_mix_l.fill(0.0);
                self.in_mix_r.fill(0.0);
            }
            for &src_buf in &node.input_buffers {
                let src_l = &self.scratch_l[src_buf];
                let src_r = &self.scratch_r[src_buf];
                for i in 0..BLOCK_FRAMES {
                    self.in_mix_l[i] += src_l[i];
                    self.in_mix_r[i] += src_r[i];
                }
            }
            let out_idx = node.output_buffer;
            let out_l = &mut self.scratch_l[out_idx];
            let out_r = &mut self.scratch_r[out_idx];
            node.process_with_bypass(
                &self.in_mix_l,
                &self.in_mix_r,
                out_l,
                out_r,
                0,
                BLOCK_FRAMES,
            );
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
    pub fn process_in_place(
        &mut self,
        buf_l: &mut [f64; BLOCK_FRAMES],
        buf_r: &mut [f64; BLOCK_FRAMES],
    ) {
        for node in &mut self.nodes {
            if node.receives_external_input {
                self.in_mix_l = *buf_l;
                self.in_mix_r = *buf_r;
            } else {
                self.in_mix_l.fill(0.0);
                self.in_mix_r.fill(0.0);
            }
            for &src_buf in &node.input_buffers {
                let src_l = &self.scratch_l[src_buf];
                let src_r = &self.scratch_r[src_buf];
                for i in 0..BLOCK_FRAMES {
                    self.in_mix_l[i] += src_l[i];
                    self.in_mix_r[i] += src_r[i];
                }
            }
            let out_idx = node.output_buffer;
            let out_l = &mut self.scratch_l[out_idx];
            let out_r = &mut self.scratch_r[out_idx];
            node.process_with_bypass(
                &self.in_mix_l,
                &self.in_mix_r,
                out_l,
                out_r,
                0,
                BLOCK_FRAMES,
            );
        }
        *buf_l = self.scratch_l[self.output_buffer_idx];
        *buf_r = self.scratch_r[self.output_buffer_idx];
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
            let xl = left[i];
            let yl = xl - self.prev_in_l + self.r * self.prev_out_l;
            self.prev_in_l = xl;
            self.prev_out_l = yl;
            left[i] = yl;

            let xr = right[i];
            let yr = xr - self.prev_in_r + self.r * self.prev_out_r;
            self.prev_in_r = xr;
            self.prev_out_r = yr;
            right[i] = yr;
        }
    }
}

#[derive(Debug, Clone)]
pub struct CompiledRenderPlan {
    revision: ProjectRevision,
    sample_rate: SampleRate,
    seed: RenderSeed,
    pub(crate) tracks: Vec<CompiledTrack>,
    pub(crate) buses: Vec<CompiledBus>,
    pub(crate) master_fx: Option<CompiledFxChain>,
    pub(crate) master_l: [f64; BLOCK_FRAMES],
    pub(crate) master_r: [f64; BLOCK_FRAMES],
    pub(crate) dc_blocker: MasterDcBlocker,
    pub(crate) safety_limiter: SoftLimiter,
}

impl CompiledRenderPlan {
    pub fn compile(
        project: &Arc<Project>,
        sample_rate: SampleRate,
        seed: RenderSeed,
        registry: &DspNodeRegistry,
    ) -> Result<Self, DspError> {
        project.validate(registry)?;

        let bus_topo_ids = topo_sort_buses(&project.buses)?;
        let mut bus_idx_by_id: BTreeMap<BusId, usize> = BTreeMap::new();
        for (idx, &bus_id) in bus_topo_ids.iter().enumerate() {
            bus_idx_by_id.insert(bus_id, idx);
        }

        let (track_audibility, bus_audibility) = compute_solo_mute_audibility(project);

        let mut tracks = Vec::with_capacity(project.tracks.len());
        for track in project.tracks.values() {
            let audible = track_audibility.get(&track.id).copied().unwrap_or(false);
            tracks.push(compile_track(
                track,
                project,
                sample_rate,
                seed,
                audible,
                &bus_idx_by_id,
                registry,
            )?);
        }

        let mut buses = Vec::with_capacity(bus_topo_ids.len());
        for &bus_id in &bus_topo_ids {
            let bus = project
                .buses
                .get(&bus_id)
                .ok_or(ModelError::DanglingBusOutputBus {
                    bus_id,
                    target_bus_id: bus_id,
                })?;
            let audible = bus_audibility.get(&bus_id).copied().unwrap_or(false);
            buses.push(compile_bus(
                bus,
                sample_rate,
                seed,
                audible,
                &bus_idx_by_id,
                registry,
            )?);
        }

        let master_fx = match &project.master_fx {
            Some(graph) => Some(compile_fx_chain(
                graph,
                sample_rate,
                seed,
                0xA5A5_5A5A,
                registry,
            )?),
            None => None,
        };

        let sr_hz = f64::from(sample_rate.get());
        Ok(Self {
            revision: project.revision,
            sample_rate,
            seed,
            tracks,
            buses,
            master_fx,
            master_l: [0.0; BLOCK_FRAMES],
            master_r: [0.0; BLOCK_FRAMES],
            dc_blocker: MasterDcBlocker::new(sample_rate),
            safety_limiter: SoftLimiter::with_ceiling_and_sample_rate(
                SoftLimiterParams {
                    threshold_db: -0.5,
                    drive_db: 0.0,
                    output_gain_db: 0.0,
                },
                0.995,
                sr_hz,
            ),
        })
    }

    pub const fn revision(&self) -> ProjectRevision {
        self.revision
    }

    pub const fn sample_rate(&self) -> SampleRate {
        self.sample_rate
    }

    pub const fn seed(&self) -> RenderSeed {
        self.seed
    }

    pub fn track_count(&self) -> usize {
        self.tracks.len()
    }

    pub fn bus_count(&self) -> usize {
        self.buses.len()
    }

    pub fn track_audible(&self, track_id: TrackId) -> Option<bool> {
        self.tracks
            .iter()
            .find(|t| t.id == track_id)
            .map(|t| t.audible)
    }

    pub fn bus_audible(&self, bus_id: BusId) -> Option<bool> {
        self.buses
            .iter()
            .find(|b| b.id == bus_id)
            .map(|b| b.audible)
    }

    pub fn track_meters(&self) -> impl Iterator<Item = ChannelBlockMeter> + '_ {
        self.tracks.iter().map(|t| t.meter)
    }

    pub fn bus_meters(&self) -> impl Iterator<Item = ChannelBlockMeter> + '_ {
        self.buses.iter().map(|b| b.meter)
    }

    pub fn set_track_gain_pan(&mut self, track_id: TrackId, gain_db: f64, pan: f64) -> bool {
        for track in &mut self.tracks {
            if track.id == track_id {
                track.set_gain_pan(gain_db, pan);
                return true;
            }
        }
        false
    }

    pub fn set_bus_gain_pan(&mut self, bus_id: BusId, gain_db: f64, pan: f64) -> bool {
        for bus in &mut self.buses {
            if bus.id == bus_id {
                bus.set_gain_pan(gain_db, pan);
                return true;
            }
        }
        false
    }

    pub fn set_node_float_param(
        &mut self,
        node_id: PatchNodeId,
        param_hash: u64,
        value: f64,
    ) -> bool {
        for track in &mut self.tracks {
            for node in &mut track.nodes {
                if node.node_id == node_id {
                    return node.processor.set_float_param_by_hash(param_hash, value);
                }
            }
        }
        for bus in &mut self.buses {
            for node in &mut bus.nodes {
                if node.node_id == node_id {
                    return node.processor.set_float_param_by_hash(param_hash, value);
                }
            }
        }
        if let Some(master) = &mut self.master_fx {
            for node in &mut master.nodes {
                if node.node_id == node_id {
                    return node.processor.set_float_param_by_hash(param_hash, value);
                }
            }
        }
        false
    }

    pub fn set_node_bypass(&mut self, node_id: PatchNodeId, bypass: bool) -> bool {
        for track in &mut self.tracks {
            for node in &mut track.nodes {
                if node.node_id == node_id {
                    node.set_bypass(bypass);
                    return true;
                }
            }
        }
        for bus in &mut self.buses {
            for node in &mut bus.nodes {
                if node.node_id == node_id {
                    node.set_bypass(bypass);
                    return true;
                }
            }
        }
        if let Some(master) = &mut self.master_fx {
            for node in &mut master.nodes {
                if node.node_id == node_id {
                    node.set_bypass(bypass);
                    return true;
                }
            }
        }
        false
    }

    pub fn release_sequence_notes(&mut self) {
        for track in &mut self.tracks {
            track.release_sequence_notes();
        }
    }

    pub fn all_notes_off(&mut self) {
        for track in &mut self.tracks {
            track.all_notes_off();
        }
    }

    pub fn hard_fade(&mut self, fade_frames: usize) {
        for track in &mut self.tracks {
            track.hard_fade(fade_frames);
        }
    }
}

pub fn equal_power_pan_gains(pan: f64) -> (f64, f64) {
    let clamped = pan.clamp(-1.0, 1.0);
    let theta = (clamped + 1.0) * 0.25 * PI;
    (theta.cos(), theta.sin())
}

fn topo_sort_buses(buses: &BTreeMap<BusId, MixerBus>) -> Result<Vec<BusId>, DspError> {
    if buses.is_empty() {
        return Ok(Vec::new());
    }
    let mut indegree: BTreeMap<BusId, usize> = buses.keys().map(|&id| (id, 0)).collect();
    let mut adjacency: BTreeMap<BusId, Vec<BusId>> =
        buses.keys().map(|&id| (id, Vec::new())).collect();

    for (&bus_id, bus) in buses {
        if let BusTarget::Bus(target_id) = bus.output_target {
            if !buses.contains_key(&target_id) {
                return Err(DspError::Model(ModelError::DanglingBusOutputBus {
                    bus_id,
                    target_bus_id: target_id,
                }));
            }
            if let Some(neighbors) = adjacency.get_mut(&bus_id) {
                neighbors.push(target_id);
            }
            if let Some(deg) = indegree.get_mut(&target_id) {
                *deg += 1;
            }
        }
    }

    let mut ready: BTreeSet<BusId> = indegree
        .iter()
        .filter_map(|(&id, &deg)| if deg == 0 { Some(id) } else { None })
        .collect();
    let mut order = Vec::with_capacity(buses.len());

    while let Some(bus_id) = ready.pop_first() {
        order.push(bus_id);
        if let Some(neighbors) = adjacency.get(&bus_id) {
            for &next in neighbors {
                if let Some(deg) = indegree.get_mut(&next) {
                    *deg -= 1;
                    if *deg == 0 {
                        ready.insert(next);
                    }
                }
            }
        }
    }

    if order.len() != buses.len() {
        return Err(DspError::Model(ModelError::BusRoutingCycle));
    }

    Ok(order)
}

fn compute_solo_mute_audibility(
    project: &Project,
) -> (BTreeMap<TrackId, bool>, BTreeMap<BusId, bool>) {
    let any_solo =
        project.tracks.values().any(|t| t.solo) || project.buses.values().any(|b| b.solo);

    let mut track_audible = BTreeMap::new();
    let mut bus_audible = BTreeMap::new();

    if !any_solo {
        for (&id, track) in &project.tracks {
            track_audible.insert(id, !track.mute);
        }
        for (&id, bus) in &project.buses {
            bus_audible.insert(id, !bus.mute);
        }
        return (track_audible, bus_audible);
    }

    for (&id, track) in &project.tracks {
        track_audible.insert(id, track.solo && !track.mute);
    }
    for (&id, bus) in &project.buses {
        bus_audible.insert(id, bus.solo && !bus.mute);
    }

    let mut pending_buses: Vec<BusId> = Vec::new();
    for track in project.tracks.values() {
        if !track_audible.get(&track.id).copied().unwrap_or(false) {
            continue;
        }
        if let BusTarget::Bus(target_id) = track.output_target {
            pending_buses.push(target_id);
        }
        for send in track.sends.values() {
            if send.enabled && send.tap == SendTap::PostFader {
                pending_buses.push(send.target_bus);
            }
        }
    }
    for bus in project.buses.values() {
        if bus_audible.get(&bus.id).copied().unwrap_or(false)
            && let BusTarget::Bus(target_id) = bus.output_target
        {
            pending_buses.push(target_id);
        }
    }

    let mut visited = BTreeSet::new();
    while let Some(bus_id) = pending_buses.pop() {
        if !visited.insert(bus_id) {
            continue;
        }
        if let Some(bus) = project.buses.get(&bus_id)
            && !bus.mute
        {
            bus_audible.insert(bus_id, true);
            if let BusTarget::Bus(next_id) = bus.output_target {
                pending_buses.push(next_id);
            }
        }
    }

    (track_audible, bus_audible)
}

fn compile_patch_nodes(
    graph: &PatchGraph,
    sample_rate: SampleRate,
    seed: RenderSeed,
    salt_base: u64,
    registry: &DspNodeRegistry,
    allow_external_input: bool,
) -> Result<(Vec<CompiledNode>, usize), DspError> {
    let mut indegree: BTreeMap<PatchNodeId, usize> =
        graph.nodes.keys().map(|&id| (id, 0)).collect();
    let mut adjacency: BTreeMap<PatchNodeId, Vec<PatchNodeId>> =
        graph.nodes.keys().map(|&id| (id, Vec::new())).collect();
    let mut audio_inputs: BTreeMap<PatchNodeId, Vec<PatchNodeId>> =
        graph.nodes.keys().map(|&id| (id, Vec::new())).collect();

    for edge in graph.edges.values() {
        if let Some(neighbors) = adjacency.get_mut(&edge.from.node_id) {
            neighbors.push(edge.to.node_id);
        }
        if let Some(deg) = indegree.get_mut(&edge.to.node_id) {
            *deg += 1;
        }
        if let Some(from_node) = graph.nodes.get(&edge.from.node_id)
            && let Some(spec) =
                unbound_daw_core::patch::NodeRegistry::lookup(registry, &from_node.kind)
            && let Some(port) = spec.find_port(&edge.from.port)
            && port.kind == PortKind::Audio
            && let Some(list) = audio_inputs.get_mut(&edge.to.node_id)
        {
            list.push(edge.from.node_id);
        }
    }

    let mut ready: BTreeSet<PatchNodeId> = indegree
        .iter()
        .filter_map(|(&id, &deg)| if deg == 0 { Some(id) } else { None })
        .collect();
    let mut topo_order: Vec<PatchNodeId> = Vec::with_capacity(graph.nodes.len());

    while let Some(node_id) = ready.pop_first() {
        topo_order.push(node_id);
        if let Some(neighbors) = adjacency.get(&node_id) {
            for &next in neighbors {
                if let Some(deg) = indegree.get_mut(&next) {
                    *deg -= 1;
                    if *deg == 0 {
                        ready.insert(next);
                    }
                }
            }
        }
    }

    let mut buffer_index_by_node: BTreeMap<PatchNodeId, usize> = BTreeMap::new();
    for (idx, &node_id) in topo_order.iter().enumerate() {
        buffer_index_by_node.insert(node_id, idx);
    }

    let sr_hz = f64::from(sample_rate.get());
    let mut nodes = Vec::with_capacity(topo_order.len());
    for (idx, &node_id) in topo_order.iter().enumerate() {
        let patch_node = graph.nodes.get(&node_id).ok_or(
            unbound_daw_core::patch::PatchError::MissingOutputNode(node_id),
        )?;
        let input_buffers: Vec<usize> = audio_inputs
            .get(&node_id)
            .map(|sources| {
                sources
                    .iter()
                    .filter_map(|src_id| buffer_index_by_node.get(src_id).copied())
                    .collect()
            })
            .unwrap_or_default();
        let salt = salt_base
            .wrapping_mul(0x9E37_79B9)
            .wrapping_add(node_id.get());
        let processor = build_node_processor(patch_node, sr_hz, seed, salt)?;
        let receives_external_input = allow_external_input && input_buffers.is_empty();
        nodes.push(CompiledNode {
            node_id,
            input_buffers,
            output_buffer: idx,
            receives_external_input,
            bypass: patch_node.bypass,
            bypass_wet_gain: if patch_node.bypass { 0.0 } else { 1.0 },
            processor,
        });
    }

    let output_buffer_idx = *buffer_index_by_node.get(&graph.output_node).ok_or(
        unbound_daw_core::patch::PatchError::MissingOutputNode(graph.output_node),
    )?;

    Ok((nodes, output_buffer_idx))
}

fn compile_track(
    track: &Track,
    project: &Project,
    sample_rate: SampleRate,
    seed: RenderSeed,
    audible: bool,
    bus_idx_by_id: &BTreeMap<BusId, usize>,
    registry: &DspNodeRegistry,
) -> Result<CompiledTrack, DspError> {
    let (nodes, output_buffer_idx) = compile_patch_nodes(
        &track.patch,
        sample_rate,
        seed,
        track.id.get(),
        registry,
        false,
    )?;

    let mut events = Vec::new();
    for clip in track.clips.values() {
        for note in clip.notes.values() {
            let start_tick = unbound_daw_core::timebase::Tick::new(
                clip.start.get().saturating_add(note.start_offset.get()),
            );
            let end_tick = start_tick
                .checked_add(note.duration)
                .ok_or(unbound_daw_core::timebase::TimebaseError::Overflow)?;
            let start_frame = project
                .timebase
                .tick_to_sample(start_tick, sample_rate, RoundingMode::Nearest)?
                .get();
            let raw_end_frame = project
                .timebase
                .tick_to_sample(end_tick, sample_rate, RoundingMode::Nearest)?
                .get();
            let end_frame = raw_end_frame.max(start_frame.saturating_add(1));
            events.push(ScheduledMidiEvent {
                frame: start_frame,
                kind: MidiEventKind::NoteOn,
                pitch: note.pitch.get(),
                velocity: note.velocity.get(),
                note_id: note.id.get(),
            });
            events.push(ScheduledMidiEvent {
                frame: end_frame,
                kind: MidiEventKind::NoteOff,
                pitch: note.pitch.get(),
                velocity: 0,
                note_id: note.id.get(),
            });
        }
    }

    events.sort_by_key(|ev| (ev.frame, ev.kind, ev.pitch, ev.note_id));

    let output_target = match track.output_target {
        BusTarget::Master => None,
        BusTarget::Bus(bus_id) => {
            let idx = *bus_idx_by_id
                .get(&bus_id)
                .ok_or(ModelError::DanglingTrackOutputBus {
                    track_id: track.id,
                    bus_id,
                })?;
            Some(idx)
        }
    };

    let mut sends = Vec::with_capacity(track.sends.len());
    for send in track.sends.values() {
        let target_bus_idx =
            *bus_idx_by_id
                .get(&send.target_bus)
                .ok_or(ModelError::DanglingSendTargetBus {
                    track_id: track.id,
                    send_id: send.id,
                    bus_id: send.target_bus,
                })?;
        sends.push(CompiledSend {
            target_bus_idx,
            gain_linear: db_to_linear(send.gain_db.get()),
            tap: send.tap,
            enabled: send.enabled,
        });
    }

    let sr_hz = f64::from(sample_rate.get());
    let gain_linear = db_to_linear(track.gain_db.get());
    let (pan_l, pan_r) = equal_power_pan_gains(track.pan.get());
    let scratch_count = nodes.len();

    Ok(CompiledTrack {
        id: track.id,
        audible,
        gain_linear,
        pan_l,
        pan_r,
        gain_smoother: ParamSmoother::new(gain_linear, 8.0, sr_hz),
        pan_l_smoother: ParamSmoother::new(pan_l, 8.0, sr_hz),
        pan_r_smoother: ParamSmoother::new(pan_r, 8.0, sr_hz),
        output_target,
        sends,
        nodes,
        output_buffer_idx,
        events,
        scratch_l: vec![[0.0; BLOCK_FRAMES]; scratch_count],
        scratch_r: vec![[0.0; BLOCK_FRAMES]; scratch_count],
        in_mix_l: [0.0; BLOCK_FRAMES],
        in_mix_r: [0.0; BLOCK_FRAMES],
        post_l: [0.0; BLOCK_FRAMES],
        post_r: [0.0; BLOCK_FRAMES],
        meter: ChannelBlockMeter {
            id: track.id.get(),
            ..ChannelBlockMeter::default()
        },
    })
}

fn compile_bus(
    bus: &MixerBus,
    sample_rate: SampleRate,
    seed: RenderSeed,
    audible: bool,
    bus_idx_by_id: &BTreeMap<BusId, usize>,
    registry: &DspNodeRegistry,
) -> Result<CompiledBus, DspError> {
    let (nodes, output_buffer_idx) = compile_patch_nodes(
        &bus.fx_chain,
        sample_rate,
        seed,
        bus.id.get().wrapping_add(0xB050_0000),
        registry,
        true,
    )?;

    let output_target = match bus.output_target {
        BusTarget::Master => None,
        BusTarget::Bus(target_bus_id) => {
            let idx =
                *bus_idx_by_id
                    .get(&target_bus_id)
                    .ok_or(ModelError::DanglingBusOutputBus {
                        bus_id: bus.id,
                        target_bus_id,
                    })?;
            Some(idx)
        }
    };

    let sr_hz = f64::from(sample_rate.get());
    let gain_linear = db_to_linear(bus.gain_db.get());
    let (pan_l, pan_r) = equal_power_pan_gains(bus.pan.get());
    let scratch_count = nodes.len();

    Ok(CompiledBus {
        id: bus.id,
        kind: bus.kind,
        audible,
        gain_linear,
        pan_l,
        pan_r,
        gain_smoother: ParamSmoother::new(gain_linear, 8.0, sr_hz),
        pan_l_smoother: ParamSmoother::new(pan_l, 8.0, sr_hz),
        pan_r_smoother: ParamSmoother::new(pan_r, 8.0, sr_hz),
        output_target,
        nodes,
        output_buffer_idx,
        input_l: [0.0; BLOCK_FRAMES],
        input_r: [0.0; BLOCK_FRAMES],
        scratch_l: vec![[0.0; BLOCK_FRAMES]; scratch_count],
        scratch_r: vec![[0.0; BLOCK_FRAMES]; scratch_count],
        in_mix_l: [0.0; BLOCK_FRAMES],
        in_mix_r: [0.0; BLOCK_FRAMES],
        post_l: [0.0; BLOCK_FRAMES],
        post_r: [0.0; BLOCK_FRAMES],
        meter: ChannelBlockMeter {
            id: bus.id.get(),
            ..ChannelBlockMeter::default()
        },
    })
}

fn compile_fx_chain(
    graph: &PatchGraph,
    sample_rate: SampleRate,
    seed: RenderSeed,
    salt_base: u64,
    registry: &DspNodeRegistry,
) -> Result<CompiledFxChain, DspError> {
    let (nodes, output_buffer_idx) =
        compile_patch_nodes(graph, sample_rate, seed, salt_base, registry, true)?;
    let scratch_count = nodes.len();
    Ok(CompiledFxChain {
        nodes,
        output_buffer_idx,
        scratch_l: vec![[0.0; BLOCK_FRAMES]; scratch_count],
        scratch_r: vec![[0.0; BLOCK_FRAMES]; scratch_count],
        in_mix_l: [0.0; BLOCK_FRAMES],
        in_mix_r: [0.0; BLOCK_FRAMES],
    })
}

fn param_float(node: &PatchNode, key: &str, default: f64) -> Result<f64, DspError> {
    let param_key = ParamKey::new(key)?;
    match node.params.get(&param_key) {
        None => Ok(default),
        Some(ParamValue::Float(v)) => Ok(v.get()),
        Some(_) => Err(DspError::InvalidParamValue {
            node_id: node.id,
            param: key.to_owned(),
        }),
    }
}

fn param_bool(node: &PatchNode, key: &str, default: bool) -> Result<bool, DspError> {
    let param_key = ParamKey::new(key)?;
    match node.params.get(&param_key) {
        None => Ok(default),
        Some(ParamValue::Bool(v)) => Ok(*v),
        Some(_) => Err(DspError::InvalidParamValue {
            node_id: node.id,
            param: key.to_owned(),
        }),
    }
}

fn param_enum<'a>(node: &'a PatchNode, key: &str, default: &'a str) -> Result<&'a str, DspError> {
    let param_key = ParamKey::new(key)?;
    match node.params.get(&param_key) {
        None => Ok(default),
        Some(ParamValue::Enum(v)) => Ok(v.as_str()),
        Some(_) => Err(DspError::InvalidParamValue {
            node_id: node.id,
            param: key.to_owned(),
        }),
    }
}

fn parse_waveform(node: &PatchNode, default: &str) -> Result<Waveform, DspError> {
    match param_enum(node, "waveform", default)? {
        "sine" => Ok(Waveform::Sine),
        "saw" => Ok(Waveform::Saw),
        "square" => Ok(Waveform::Square),
        "triangle" => Ok(Waveform::Triangle),
        _ => Err(DspError::InvalidParamValue {
            node_id: node.id,
            param: "waveform".to_owned(),
        }),
    }
}

fn build_node_processor(
    node: &PatchNode,
    sample_rate_hz: f64,
    seed: RenderSeed,
    salt: u64,
) -> Result<NodeProcessor, DspError> {
    match node.kind.as_str() {
        NODE_KIND_OUTPUT => {
            let gain_db = param_float(node, "gain_db", 0.0)?;
            Ok(NodeProcessor::Output {
                gain_smoother: ParamSmoother::new(db_to_linear(gain_db), 8.0, sample_rate_hz),
            })
        }
        NODE_KIND_SYNTH_POLY => {
            let waveform = parse_waveform(node, "saw")?;
            let params = SynthPolyParams {
                waveform,
                attack_ms: param_float(node, "attack_ms", 8.0)?,
                decay_ms: param_float(node, "decay_ms", 180.0)?,
                sustain: param_float(node, "sustain", 0.65)?,
                release_ms: param_float(node, "release_ms", 160.0)?,
                detune_cents: param_float(node, "detune_cents", 8.0)?,
                gain: param_float(node, "gain", 1.0)?,
            };
            Ok(NodeProcessor::SynthPoly(Box::new(SynthPoly::new(
                params,
                sample_rate_hz,
            ))))
        }
        NODE_KIND_SYNTH_BASS => {
            let waveform = parse_waveform(node, "saw")?;
            let params = SynthBassParams {
                waveform,
                sub_mix: param_float(node, "sub_mix", 0.55)?,
                glide_ms: param_float(node, "glide_ms", 0.0)?,
                cutoff_hz: param_float(node, "cutoff_hz", 320.0)?,
                resonance: param_float(node, "resonance", 2.0)?,
                env_amount_hz: param_float(node, "env_amount_hz", 1_400.0)?,
                decay_ms: param_float(node, "decay_ms", 220.0)?,
                drive: param_float(node, "drive", 2.2)?,
                gain: param_float(node, "gain", 1.0)?,
            };
            Ok(NodeProcessor::SynthBass(Box::new(SynthBass::new(
                params,
                sample_rate_hz,
            ))))
        }
        NODE_KIND_DRUM_KIT => {
            let params = DrumKitParams {
                kick_decay_ms: param_float(node, "kick_decay_ms", 240.0)?,
                kick_pitch_hz: param_float(node, "kick_pitch_hz", 46.0)?,
                snare_tone: param_float(node, "snare_tone", 0.65)?,
                snare_decay_ms: param_float(node, "snare_decay_ms", 140.0)?,
                hat_decay_ms: param_float(node, "hat_decay_ms", 180.0)?,
                tom_tune_hz: param_float(node, "tom_tune_hz", 110.0)?,
                gain: param_float(node, "gain", 1.0)?,
            };
            Ok(NodeProcessor::DrumKit(Box::new(DrumKit::new(
                params,
                sample_rate_hz,
                seed,
                salt,
            ))))
        }
        NODE_KIND_SYNTH_LEAD => {
            let waveform = parse_waveform(node, "saw")?;
            let params = SynthLeadParams {
                waveform,
                osc_mix: param_float(node, "osc_mix", 0.5)?,
                detune_cents: param_float(node, "detune_cents", 12.0)?,
                pulse_width: param_float(node, "pulse_width", 0.5)?,
                glide_ms: param_float(node, "glide_ms", 25.0)?,
                vibrato_rate_hz: param_float(node, "vibrato_rate_hz", 5.5)?,
                vibrato_depth_cents: param_float(node, "vibrato_depth_cents", 8.0)?,
                cutoff_hz: param_float(node, "cutoff_hz", 2_800.0)?,
                resonance: param_float(node, "resonance", 1.6)?,
                filter_env_hz: param_float(node, "filter_env_hz", 2_400.0)?,
                attack_ms: param_float(node, "attack_ms", 6.0)?,
                decay_ms: param_float(node, "decay_ms", 220.0)?,
                sustain: param_float(node, "sustain", 0.7)?,
                release_ms: param_float(node, "release_ms", 140.0)?,
                drive: param_float(node, "drive", 1.8)?,
                gain: param_float(node, "gain", 0.9)?,
            };
            Ok(NodeProcessor::SynthLead(Box::new(SynthLead::new(
                params,
                sample_rate_hz,
            ))))
        }
        NODE_KIND_SYNTH_PAD => {
            let waveform = parse_waveform(node, "saw")?;
            let params = SynthPadParams {
                waveform,
                unison_spread_cents: param_float(node, "unison_spread_cents", 16.0)?,
                stereo_width: param_float(node, "stereo_width", 0.85)?,
                cutoff_hz: param_float(node, "cutoff_hz", 1_800.0)?,
                resonance: param_float(node, "resonance", 0.9)?,
                filter_lfo_rate_hz: param_float(node, "filter_lfo_rate_hz", 0.35)?,
                filter_lfo_depth_hz: param_float(node, "filter_lfo_depth_hz", 600.0)?,
                attack_ms: param_float(node, "attack_ms", 320.0)?,
                decay_ms: param_float(node, "decay_ms", 600.0)?,
                sustain: param_float(node, "sustain", 0.78)?,
                release_ms: param_float(node, "release_ms", 900.0)?,
                gain: param_float(node, "gain", 0.85)?,
            };
            Ok(NodeProcessor::SynthPad(Box::new(SynthPad::new(
                params,
                sample_rate_hz,
            ))))
        }
        NODE_KIND_SYNTH_PLUCK => {
            let params = SynthPluckParams {
                damping: param_float(node, "damping", 0.35)?,
                brightness: param_float(node, "brightness", 0.75)?,
                decay_factor: param_float(node, "decay_factor", 0.992)?,
                pick_position: param_float(node, "pick_position", 0.22)?,
                gain: param_float(node, "gain", 0.95)?,
            };
            Ok(NodeProcessor::SynthPluck(Box::new(SynthPluck::new(
                params,
                sample_rate_hz,
                seed,
                salt,
            ))))
        }
        NODE_KIND_FX_PARAMETRIC_EQ => {
            let params = ParametricEqParams {
                low_freq_hz: param_float(node, "low_freq_hz", 100.0)?,
                low_gain_db: param_float(node, "low_gain_db", 0.0)?,
                mid_freq_hz: param_float(node, "mid_freq_hz", 1_000.0)?,
                mid_gain_db: param_float(node, "mid_gain_db", 0.0)?,
                mid_q: param_float(node, "mid_q", 1.0)?,
                high_freq_hz: param_float(node, "high_freq_hz", 8_000.0)?,
                high_gain_db: param_float(node, "high_gain_db", 0.0)?,
                output_gain_db: param_float(node, "output_gain_db", 0.0)?,
                mix: param_float(node, "mix", 1.0)?,
            };
            Ok(NodeProcessor::ParametricEq(Box::new(ParametricEq::new(
                params,
                sample_rate_hz,
            ))))
        }
        NODE_KIND_FX_SVF_FILTER => {
            let mode = match param_enum(node, "mode", "lowpass")? {
                "lowpass" => SvfMode::Lowpass,
                "highpass" => SvfMode::Highpass,
                "bandpass" => SvfMode::Bandpass,
                "notch" => SvfMode::Notch,
                _ => {
                    return Err(DspError::InvalidParamValue {
                        node_id: node.id,
                        param: "mode".to_owned(),
                    });
                }
            };
            let params = SvfParams {
                mode,
                cutoff_hz: param_float(node, "cutoff_hz", 4_000.0)?,
                q: param_float(node, "q", 0.707)?,
                mix: param_float(node, "mix", 1.0)?,
            };
            Ok(NodeProcessor::SvfFilter(SvfFilter::new(
                params,
                sample_rate_hz,
            )))
        }
        NODE_KIND_FX_COMPRESSOR => {
            let params = CompressorParams {
                threshold_db: param_float(node, "threshold_db", -18.0)?,
                ratio: param_float(node, "ratio", 4.0)?,
                knee_db: param_float(node, "knee_db", 6.0)?,
                attack_ms: param_float(node, "attack_ms", 10.0)?,
                release_ms: param_float(node, "release_ms", 120.0)?,
                makeup_gain_db: param_float(node, "makeup_gain_db", 0.0)?,
                mix: param_float(node, "mix", 1.0)?,
            };
            Ok(NodeProcessor::Compressor(Box::new(Compressor::new(
                params,
                sample_rate_hz,
            ))))
        }
        NODE_KIND_FX_SOFT_LIMITER => {
            let params = SoftLimiterParams {
                threshold_db: param_float(node, "threshold_db", -1.5)?,
                drive_db: param_float(node, "drive_db", 0.0)?,
                output_gain_db: param_float(node, "output_gain_db", 0.0)?,
            };
            Ok(NodeProcessor::SoftLimiter(
                SoftLimiter::new_with_sample_rate(params, sample_rate_hz),
            ))
        }
        NODE_KIND_FX_STEREO_DELAY => {
            let params = StereoDelayParams {
                delay_l_ms: param_float(node, "delay_l_ms", 250.0)?,
                delay_r_ms: param_float(node, "delay_r_ms", 375.0)?,
                feedback: param_float(node, "feedback", 0.35)?,
                ping_pong: param_bool(node, "ping_pong", false)?,
                damping_hz: param_float(node, "damping_hz", 6_000.0)?,
                mix: param_float(node, "mix", 0.25)?,
            };
            Ok(NodeProcessor::StereoDelay(Box::new(StereoDelay::new(
                params,
                sample_rate_hz,
            ))))
        }
        NODE_KIND_FX_REVERB => {
            let params = ReverbParams {
                room_size: param_float(node, "room_size", 0.72)?,
                damping: param_float(node, "damping", 0.45)?,
                pre_delay_ms: param_float(node, "pre_delay_ms", 15.0)?,
                width: param_float(node, "width", 0.85)?,
                mix: param_float(node, "mix", 0.25)?,
            };
            Ok(NodeProcessor::Reverb(Box::new(Reverb::new(
                params,
                sample_rate_hz,
            ))))
        }
        other => Err(DspError::UnsupportedNodeKind(other.to_owned())),
    }
}
