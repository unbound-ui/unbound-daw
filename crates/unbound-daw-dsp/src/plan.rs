use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
use std::sync::Arc;

use unbound_daw_core::id::{PatchNodeId, ProjectRevision, TrackId};
use unbound_daw_core::model::{Project, Track};
use unbound_daw_core::patch::{ParamKey, ParamValue, PatchNode, PortKind};
use unbound_daw_core::timebase::{RoundingMode, SampleRate};

use crate::nodes::{
    DrumKit, DrumKitParams, NodeProcessor, NoteSource, SoftLimiter, SoftLimiterParams, SvfFilter,
    SvfMode, SvfParams, SynthBass, SynthBassParams, SynthPoly, SynthPolyParams, Waveform,
    db_to_linear,
};
use crate::{
    BLOCK_FRAMES, DspError, DspNodeRegistry, NODE_KIND_DRUM_KIT, NODE_KIND_FX_SOFT_LIMITER,
    NODE_KIND_FX_SVF_FILTER, NODE_KIND_OUTPUT, NODE_KIND_SYNTH_BASS, NODE_KIND_SYNTH_POLY,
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

#[derive(Debug, Clone)]
pub struct CompiledNode {
    pub input_buffers: Vec<usize>,
    pub output_buffer: usize,
    pub bypass: bool,
    pub processor: NodeProcessor,
}

#[derive(Debug, Clone)]
pub struct CompiledTrack {
    pub id: TrackId,
    pub audible: bool,
    pub gain_linear: f64,
    pub pan_l: f64,
    pub pan_r: f64,
    pub nodes: Vec<CompiledNode>,
    pub output_buffer_idx: usize,
    pub events: Vec<ScheduledMidiEvent>,
    pub scratch_l: Vec<[f64; BLOCK_FRAMES]>,
    pub scratch_r: Vec<[f64; BLOCK_FRAMES]>,
    pub in_mix_l: [f64; BLOCK_FRAMES],
    pub in_mix_r: [f64; BLOCK_FRAMES],
}

impl CompiledTrack {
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
            node.processor.process_range(
                &self.in_mix_l,
                &self.in_mix_r,
                out_l,
                out_r,
                start..end,
                node.bypass,
            );
        }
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

        let any_solo = project.tracks.values().any(|t| t.solo);
        let mut tracks = Vec::with_capacity(project.tracks.len());

        for track in project.tracks.values() {
            let audible = if any_solo {
                track.solo && !track.mute
            } else {
                !track.mute
            };
            tracks.push(compile_track(
                track,
                project,
                sample_rate,
                seed,
                audible,
                registry,
            )?);
        }

        Ok(Self {
            revision: project.revision,
            sample_rate,
            seed,
            tracks,
            master_l: [0.0; BLOCK_FRAMES],
            master_r: [0.0; BLOCK_FRAMES],
            dc_blocker: MasterDcBlocker::new(sample_rate),
            safety_limiter: SoftLimiter::with_ceiling(
                SoftLimiterParams {
                    threshold_db: -0.5,
                    drive_db: 0.0,
                    output_gain_db: 0.0,
                },
                0.995,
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

    pub fn track_audible(&self, track_id: TrackId) -> Option<bool> {
        self.tracks
            .iter()
            .find(|t| t.id == track_id)
            .map(|t| t.audible)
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

fn compile_track(
    track: &Track,
    project: &Project,
    sample_rate: SampleRate,
    seed: RenderSeed,
    audible: bool,
    registry: &DspNodeRegistry,
) -> Result<CompiledTrack, DspError> {
    let graph = &track.patch;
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
        let input_buffers = audio_inputs
            .get(&node_id)
            .map(|sources| {
                sources
                    .iter()
                    .filter_map(|src_id| buffer_index_by_node.get(src_id).copied())
                    .collect()
            })
            .unwrap_or_default();
        let salt = track
            .id
            .get()
            .wrapping_mul(0x9E37_79B9)
            .wrapping_add(node_id.get());
        let processor = build_node_processor(patch_node, sr_hz, seed, salt)?;
        nodes.push(CompiledNode {
            input_buffers,
            output_buffer: idx,
            bypass: patch_node.bypass,
            processor,
        });
    }

    let output_buffer_idx = *buffer_index_by_node.get(&graph.output_node).ok_or(
        unbound_daw_core::patch::PatchError::MissingOutputNode(graph.output_node),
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

    let gain_linear = db_to_linear(track.gain_db.get());
    let (pan_l, pan_r) = equal_power_pan_gains(track.pan.get());
    let scratch_count = nodes.len();

    Ok(CompiledTrack {
        id: track.id,
        audible,
        gain_linear,
        pan_l,
        pan_r,
        nodes,
        output_buffer_idx,
        events,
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
                gain_linear: db_to_linear(gain_db),
            })
        }
        NODE_KIND_SYNTH_POLY => {
            let waveform = match param_enum(node, "waveform", "saw")? {
                "sine" => Waveform::Sine,
                "saw" => Waveform::Saw,
                "square" => Waveform::Square,
                "triangle" => Waveform::Triangle,
                _ => {
                    return Err(DspError::InvalidParamValue {
                        node_id: node.id,
                        param: "waveform".to_owned(),
                    });
                }
            };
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
            let params = SynthBassParams {
                sub_mix: param_float(node, "sub_mix", 0.55)?,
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
                snare_tone: param_float(node, "snare_tone", 0.65)?,
                hat_decay_ms: param_float(node, "hat_decay_ms", 180.0)?,
                gain: param_float(node, "gain", 1.0)?,
            };
            Ok(NodeProcessor::DrumKit(Box::new(DrumKit::new(
                params,
                sample_rate_hz,
                seed,
                salt,
            ))))
        }
        NODE_KIND_FX_SVF_FILTER => {
            let mode = match param_enum(node, "mode", "lowpass")? {
                "lowpass" => SvfMode::Lowpass,
                "highpass" => SvfMode::Highpass,
                "bandpass" => SvfMode::Bandpass,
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
        NODE_KIND_FX_SOFT_LIMITER => {
            let params = SoftLimiterParams {
                threshold_db: param_float(node, "threshold_db", -1.5)?,
                drive_db: param_float(node, "drive_db", 0.0)?,
                output_gain_db: param_float(node, "output_gain_db", 0.0)?,
            };
            Ok(NodeProcessor::SoftLimiter(SoftLimiter::new(params)))
        }
        other => Err(DspError::UnsupportedNodeKind(other.to_owned())),
    }
}
