use std::collections::BTreeMap;
use std::sync::Arc;

use unbound_daw_core::audio_slicing::load_project_audio_slicing;
use unbound_daw_core::comping::{TakeLaneGroupId, TakeLaneId, TakeMediaRef, load_project_comping};
use unbound_daw_core::folder_vca::{
    VcaGroupId, evaluate_all_tracks_vca_at_tick, load_project_folder_vca,
};
use unbound_daw_core::groove_pool::{load_project_groove_pool, resolve_clip_groove_template};
use unbound_daw_core::id::{AudioClipId, TrackId};
use unbound_daw_core::midi_fx::load_project_midi_fx;
use unbound_daw_core::model::{Project, Track};
use unbound_daw_core::session_launcher::{SceneId, load_session_document};
use unbound_daw_core::step_sequencer::{
    EvaluatedStepEvent, MAX_EVALUATED_STEP_EVENTS, evaluate_step_events_with_swing_into,
    load_project_step_sequencer,
};
use unbound_daw_core::timebase::{PPQ, RoundingMode, SampleRate, Tick};

use crate::audio_clip::{AudioAssetStore, resample_stereo_sinc};
use crate::audio_slicing::CompiledSliceSequence;
use crate::comping_render::{CompingAudioRenderer, TakeAudioSource, compile_comp_plan};
use crate::groove_pool::evaluate_clip_with_groove;
use crate::midi_fx::{
    MidiFxEvent, MidiFxEventBuffer, MidiFxEventKind, MidiFxRackEngine, MidiFxTransportContext,
};
use crate::nodes::{NoteSource, db_to_linear};
use crate::tempo::TempoIntegrator;
use crate::vca_mix::{DEFAULT_VCA_SMOOTHING_TAU_MS, VcaGainProcessor, VcaMixConfig};
use crate::{BLOCK_FRAMES, DspError, RenderSeed};

use super::compiler::ResampledStereoCache;
use super::runtime::{CompiledTrack, MidiEventKind, ScheduledMidiEvent};

pub const MAX_M6_TELEMETRY_SLOTS: usize = 32;
pub const MAX_M6_SESSION_TRACKS: usize = 64;
const DEFAULT_STEP_SEQ_BARS: u64 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SessionSlotTelemetry {
    pub track_id: u64,
    pub scene_id: u64,
    pub playing: bool,
    pub queued: bool,
    pub progress_permille: u16,
}

impl SessionSlotTelemetry {
    pub const fn empty() -> Self {
        Self {
            track_id: 0,
            scene_id: 0,
            playing: false,
            queued: false,
            progress_permille: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct M6DspTelemetry {
    pub workspace_is_session: bool,
    pub active_scene_id: u64,
    pub active_slot_count: u16,
    pub active_midi_fx_tracks: u16,
    pub active_vca_groups: u16,
    pub active_comping_tracks: u16,
    pub active_slicing_clips: u16,
    pub slots: [SessionSlotTelemetry; MAX_M6_TELEMETRY_SLOTS],
}

impl M6DspTelemetry {
    pub const fn initial() -> Self {
        Self {
            workspace_is_session: false,
            active_scene_id: 0,
            active_slot_count: 0,
            active_midi_fx_tracks: 0,
            active_vca_groups: 0,
            active_comping_tracks: 0,
            active_slicing_clips: 0,
            slots: [SessionSlotTelemetry::empty(); MAX_M6_TELEMETRY_SLOTS],
        }
    }
}

impl Default for M6DspTelemetry {
    fn default() -> Self {
        Self::initial()
    }
}

#[derive(Debug, Clone)]
struct CompiledTrackMidiFx {
    track_id: TrackId,
    engine: MidiFxRackEngine,
    bypass_override: Option<bool>,
    in_buf: MidiFxEventBuffer,
    out_buf: MidiFxEventBuffer,
    live_buf: MidiFxEventBuffer,
}

impl CompiledTrackMidiFx {
    fn is_effectively_bypassed(&self) -> bool {
        self.bypass_override
            .unwrap_or_else(|| self.engine.is_bypassed())
    }
}

#[derive(Debug, Clone)]
struct CompiledTrackComping {
    group_id: TakeLaneGroupId,
    start_frame: u64,
    renderer: CompingAudioRenderer,
    take_ids: Vec<TakeLaneId>,
    scratch_l: [f32; BLOCK_FRAMES],
    scratch_r: [f32; BLOCK_FRAMES],
}

#[derive(Debug, Clone)]
struct CompiledTrackSliceClip {
    _clip_id: AudioClipId,
    start_frame: u64,
    src_l: Arc<[f32]>,
    src_r: Arc<[f32]>,
    sequence: CompiledSliceSequence,
}

#[derive(Debug, Clone)]
struct CompiledVcaState {
    has_vca: bool,
    processor: VcaGainProcessor,
    group_ids: Vec<VcaGroupId>,
    group_gain_db: Vec<f64>,
    track_group_indices: Vec<Vec<usize>>,
    track_target_linear_gain: Vec<f64>,
    scratch_l: [f32; BLOCK_FRAMES],
    scratch_r: [f32; BLOCK_FRAMES],
}

impl CompiledVcaState {
    fn recompute_track_gains(&mut self) {
        for (track_idx, groups) in self.track_group_indices.iter().enumerate() {
            let mut sum_db = 0.0_f64;
            for &g_idx in groups {
                if let Some(&db) = self.group_gain_db.get(g_idx) {
                    sum_db += db;
                }
            }
            if let Some(slot) = self.track_target_linear_gain.get_mut(track_idx) {
                *slot = db_to_linear(sum_db.clamp(-96.0, 24.0));
            }
        }
    }

    fn set_group_gain(&mut self, group_id: VcaGroupId, gain_db: f64) -> bool {
        if !gain_db.is_finite() {
            return false;
        }
        let clamped = gain_db.clamp(-96.0, 12.0);
        for (idx, &gid) in self.group_ids.iter().enumerate() {
            if gid == group_id {
                self.group_gain_db[idx] = clamped;
                self.has_vca = true;
                self.recompute_track_gains();
                return true;
            }
        }
        false
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct SessionTrackRuntime {
    track_id: u64,
    playing_scene_id: u64,
    queued_scene_id: u64,
    play_frames: u64,
    loop_frames: u64,
}

#[derive(Debug, Clone)]
struct CompiledSessionDeck {
    workspace_is_session: bool,
    active_scene_id: u64,
    track_count: usize,
    tracks: [SessionTrackRuntime; MAX_M6_SESSION_TRACKS],
}

impl CompiledSessionDeck {
    fn from_project(project: &Project, sample_rate: SampleRate) -> Self {
        let mut tracks = [SessionTrackRuntime::default(); MAX_M6_SESSION_TRACKS];
        let mut track_count = 0usize;
        let default_loop_frames = u64::from(sample_rate.get()).saturating_mul(2);

        for &track_id in project.tracks.keys() {
            if track_count >= MAX_M6_SESSION_TRACKS {
                break;
            }
            tracks[track_count] = SessionTrackRuntime {
                track_id: track_id.get(),
                playing_scene_id: 0,
                queued_scene_id: 0,
                play_frames: 0,
                loop_frames: default_loop_frames.max(1),
            };
            track_count += 1;
        }

        let mut active_scene_id = 0_u64;
        if let Ok(doc) = load_session_document(project) {
            if let Some(first_scene) = doc.scenes.first() {
                active_scene_id = first_scene.id.get();
            }
            for (tid, tstate) in &doc.track_states {
                if let Some(entry) = tracks[..track_count]
                    .iter_mut()
                    .find(|e| e.track_id == tid.get())
                {
                    if let Some(playing) = tstate.active_scene_id {
                        entry.playing_scene_id = playing.get();
                    }
                    if let Some(unbound_daw_core::session_launcher::QueuedTrackAction::Launch {
                        scene_id,
                        ..
                    }) = tstate.queued_action
                    {
                        entry.queued_scene_id = scene_id.get();
                    }
                }
            }
        }

        Self {
            workspace_is_session: false,
            active_scene_id,
            track_count,
            tracks,
        }
    }

    fn set_workspace_mode(&mut self, is_session: bool) {
        self.workspace_is_session = is_session;
    }

    fn launch_slot(&mut self, track_id: TrackId, scene_id: SceneId) {
        for entry in &mut self.tracks[..self.track_count] {
            if entry.track_id == track_id.get() {
                entry.playing_scene_id = scene_id.get();
                entry.queued_scene_id = 0;
                entry.play_frames = 0;
                self.active_scene_id = scene_id.get();
                return;
            }
        }
        if self.track_count < MAX_M6_SESSION_TRACKS {
            self.tracks[self.track_count] = SessionTrackRuntime {
                track_id: track_id.get(),
                playing_scene_id: scene_id.get(),
                queued_scene_id: 0,
                play_frames: 0,
                loop_frames: 96_000,
            };
            self.track_count += 1;
            self.active_scene_id = scene_id.get();
        }
    }

    fn trigger_scene(&mut self, scene_id: SceneId) {
        self.active_scene_id = scene_id.get();
        for entry in &mut self.tracks[..self.track_count] {
            entry.playing_scene_id = scene_id.get();
            entry.queued_scene_id = 0;
            entry.play_frames = 0;
        }
    }

    fn stop_track(&mut self, track_id: TrackId) {
        for entry in &mut self.tracks[..self.track_count] {
            if entry.track_id == track_id.get() {
                entry.playing_scene_id = 0;
                entry.queued_scene_id = 0;
                entry.play_frames = 0;
                return;
            }
        }
    }

    fn stop_all(&mut self) {
        for entry in &mut self.tracks[..self.track_count] {
            entry.playing_scene_id = 0;
            entry.queued_scene_id = 0;
            entry.play_frames = 0;
        }
    }

    fn advance_block(&mut self, frames: usize) {
        let delta = frames as u64;
        for entry in &mut self.tracks[..self.track_count] {
            if entry.playing_scene_id != 0 {
                let len = entry.loop_frames.max(1);
                entry.play_frames = entry.play_frames.saturating_add(delta) % len;
            }
        }
    }

    fn fill_telemetry(&self, out: &mut M6DspTelemetry) {
        out.workspace_is_session = self.workspace_is_session;
        out.active_scene_id = self.active_scene_id;
        let mut count = 0usize;
        for entry in &self.tracks[..self.track_count] {
            let playing = entry.playing_scene_id != 0;
            let queued = entry.queued_scene_id != 0;
            if !playing && !queued {
                continue;
            }
            if count < MAX_M6_TELEMETRY_SLOTS {
                let progress = if playing && entry.loop_frames > 0 {
                    ((entry.play_frames.saturating_mul(1000)) / entry.loop_frames).min(1000) as u16
                } else {
                    0
                };
                out.slots[count] = SessionSlotTelemetry {
                    track_id: entry.track_id,
                    scene_id: if playing {
                        entry.playing_scene_id
                    } else {
                        entry.queued_scene_id
                    },
                    playing,
                    queued,
                    progress_permille: progress,
                };
            }
            count += 1;
        }
        out.active_slot_count = count.min(usize::from(u16::MAX)) as u16;
    }
}

#[derive(Debug, Clone)]
pub(crate) struct CompiledM6State {
    pub(crate) has_active_m6_stage: bool,
    midi_fx: Vec<Option<CompiledTrackMidiFx>>,
    comping: Vec<Option<CompiledTrackComping>>,
    slicing: Vec<Vec<CompiledTrackSliceClip>>,
    slice_scratch_l: [f32; BLOCK_FRAMES],
    slice_scratch_r: [f32; BLOCK_FRAMES],
    vca: CompiledVcaState,
    session: CompiledSessionDeck,
    bpm_milli: u32,
}

impl CompiledM6State {
    pub(crate) fn compile(
        project: &Project,
        tracks: &mut [CompiledTrack],
        tempo: &TempoIntegrator,
        sample_rate: SampleRate,
        seed: RenderSeed,
        assets: &AudioAssetStore,
        resampled_cache: &mut ResampledStereoCache,
    ) -> Result<Self, DspError> {
        let track_count = tracks.len();
        let sr_hz = f64::from(sample_rate.get());
        let bpm_milli = project.timebase.bpm_milli().get();

        let groove_state = load_project_groove_pool(project).unwrap_or_default();
        let step_state = load_project_step_sequencer(project).unwrap_or_default();
        let midi_fx_state = load_project_midi_fx(project).unwrap_or_default();
        let comping_state = load_project_comping(project).unwrap_or_default();
        let slicing_state = load_project_audio_slicing(project).unwrap_or_default();
        let folder_vca_state = load_project_folder_vca(project).unwrap_or_default();

        let mut has_active_m6_stage = false;

        if !groove_state.bindings.is_empty() || !step_state.patterns.is_empty() {
            for compiled_track in tracks.iter_mut() {
                if compiled_track.frozen_bypass.is_some() {
                    continue;
                }
                let Some(track) = project.tracks.get(&compiled_track.id) else {
                    continue;
                };
                let has_groove_for_track = track
                    .clips
                    .keys()
                    .any(|cid| groove_state.bindings.contains_key(cid));
                let has_steps_for_track = step_state
                    .patterns
                    .values()
                    .any(|pat| pat.track_id == track.id);
                if has_groove_for_track || has_steps_for_track {
                    has_active_m6_stage = true;
                    rebuild_track_events_with_m6(
                        project,
                        track,
                        compiled_track,
                        &step_state.patterns,
                        tempo,
                        seed,
                    )?;
                }
            }
        }

        let mut midi_fx = Vec::with_capacity(track_count);
        for compiled_track in tracks.iter() {
            if compiled_track.frozen_bypass.is_some() {
                midi_fx.push(None);
                continue;
            }
            if let Some(rack) = midi_fx_state.tracks.get(&compiled_track.id)
                && !rack.slots.is_empty()
            {
                let track_seed = RenderSeed::new(
                    seed.get() ^ compiled_track.id.get().wrapping_mul(0x9E37_79B9_7F4A_7C15),
                );
                if let Ok(engine) = MidiFxRackEngine::from_rack(rack, track_seed) {
                    has_active_m6_stage = true;
                    midi_fx.push(Some(CompiledTrackMidiFx {
                        track_id: compiled_track.id,
                        engine,
                        bypass_override: None,
                        in_buf: MidiFxEventBuffer::new(),
                        out_buf: MidiFxEventBuffer::new(),
                        live_buf: MidiFxEventBuffer::new(),
                    }));
                    continue;
                }
            }
            midi_fx.push(None);
        }

        let mut comping = Vec::with_capacity(track_count);
        for compiled_track in tracks.iter() {
            if compiled_track.frozen_bypass.is_some() {
                comping.push(None);
                continue;
            }
            let maybe_group = comping_state
                .groups
                .values()
                .find(|g| g.track_id == compiled_track.id && !g.flattened && !g.lanes.is_empty());
            if let Some(group) = maybe_group {
                let mut sources = Vec::new();
                let mut take_ids = Vec::new();
                for lane in &group.lanes {
                    if let TakeMediaRef::Audio {
                        asset_id,
                        source_offset_frames,
                        ..
                    } = lane.media
                        && let Some((left, right)) =
                            load_resampled_asset(asset_id, sample_rate, assets, resampled_cache)
                        && let Ok(src) = TakeAudioSource::from_stereo(
                            lane.id,
                            left,
                            right,
                            source_offset_frames as usize,
                        )
                    {
                        sources.push(src);
                        take_ids.push(lane.id);
                    }
                }
                if !sources.is_empty()
                    && let Ok(plan) =
                        compile_comp_plan(group, sources, sample_rate.get(), bpm_milli)
                {
                    let start_frame = tempo
                        .tick_to_sample(Tick::new(group.start_tick), RoundingMode::Nearest)?
                        .get();
                    has_active_m6_stage = true;
                    comping.push(Some(CompiledTrackComping {
                        group_id: group.id,
                        start_frame,
                        renderer: CompingAudioRenderer::new(plan),
                        take_ids,
                        scratch_l: [0.0; BLOCK_FRAMES],
                        scratch_r: [0.0; BLOCK_FRAMES],
                    }));
                    continue;
                }
            }
            comping.push(None);
        }

        let mut slicing = Vec::with_capacity(track_count);
        for compiled_track in tracks.iter() {
            if compiled_track.frozen_bypass.is_some() {
                slicing.push(Vec::new());
                continue;
            }
            let mut track_slices = Vec::new();
            if let Some(track) = project.tracks.get(&compiled_track.id) {
                for clip in track.audio_clips.values() {
                    if let Some(plan) = slicing_state.plans.get(&clip.id)
                        && !plan.markers.is_empty()
                        && let Some((src_l, src_r)) = load_resampled_asset(
                            plan.asset_id,
                            sample_rate,
                            assets,
                            resampled_cache,
                        )
                    {
                        let total_src = src_l.len().min(src_r.len());
                        if let Ok(sequence) = CompiledSliceSequence::from_markers(
                            &plan.markers,
                            total_src,
                            sample_rate.get(),
                            &plan.crossfade,
                        ) {
                            let start_frame = tempo
                                .tick_to_sample(clip.start, RoundingMode::Nearest)?
                                .get();
                            has_active_m6_stage = true;
                            track_slices.push(CompiledTrackSliceClip {
                                _clip_id: clip.id,
                                start_frame,
                                src_l,
                                src_r,
                                sequence,
                            });
                        }
                    }
                }
            }
            slicing.push(track_slices);
        }

        let vca_config = VcaMixConfig::new(sr_hz, track_count.max(1), DEFAULT_VCA_SMOOTHING_TAU_MS)
            .map_err(|_| DspError::Wav("invalid vca mix config".to_string()))?;
        let mut vca_processor = VcaGainProcessor::new(vca_config)
            .map_err(|_| DspError::Wav("failed to initialize vca processor".to_string()))?;
        let mut group_ids = Vec::new();
        let mut group_gain_db = Vec::new();
        let mut track_group_indices = vec![Vec::new(); track_count];
        let mut track_target_linear_gain = vec![1.0_f64; track_count];
        let mut has_vca = false;

        if !folder_vca_state.vca_groups.is_empty() {
            has_vca = true;
            has_active_m6_stage = true;
            let mut group_index_map: BTreeMap<VcaGroupId, usize> = BTreeMap::new();
            for (&gid, group) in &folder_vca_state.vca_groups {
                let g_idx = group_ids.len();
                group_ids.push(gid);
                group_gain_db.push(group.master_gain_db.get());
                group_index_map.insert(gid, g_idx);
            }
            if let Ok(eval_map) =
                evaluate_all_tracks_vca_at_tick(project, &folder_vca_state, Tick::new(0))
            {
                for (track_idx, compiled_track) in tracks.iter_mut().enumerate() {
                    if let Some(eff) = eval_map.get(&compiled_track.id) {
                        if !eff.audible {
                            compiled_track.audible = false;
                        }
                        let vca_linear = db_to_linear(eff.vca_offset_db.clamp(-96.0, 24.0));
                        track_target_linear_gain[track_idx] = vca_linear;
                        let _ = vca_processor.reset_track(track_idx, vca_linear);
                        for &gid in &eff.contributing_vca_ids {
                            if let Some(&g_idx) = group_index_map.get(&gid) {
                                track_group_indices[track_idx].push(g_idx);
                            }
                        }
                    }
                }
            }
        }

        let session = CompiledSessionDeck::from_project(project, sample_rate);

        Ok(Self {
            has_active_m6_stage,
            midi_fx,
            comping,
            slicing,
            slice_scratch_l: [0.0; BLOCK_FRAMES],
            slice_scratch_r: [0.0; BLOCK_FRAMES],
            vca: CompiledVcaState {
                has_vca,
                processor: vca_processor,
                group_ids,
                group_gain_db,
                track_group_indices,
                track_target_linear_gain,
                scratch_l: [0.0; BLOCK_FRAMES],
                scratch_r: [0.0; BLOCK_FRAMES],
            },
            session,
            bpm_milli,
        })
    }

    pub(crate) fn queue_live_note_on(&mut self, track_idx: usize, pitch: u8, velocity: u8) -> bool {
        if let Some(Some(fx)) = self.midi_fx.get_mut(track_idx)
            && !fx.is_effectively_bypassed()
        {
            let _ = fx.live_buf.push(MidiFxEvent::note_on(0, pitch, velocity));
            return true;
        }
        false
    }

    pub(crate) fn queue_live_note_off(&mut self, track_idx: usize, pitch: u8) -> bool {
        if let Some(Some(fx)) = self.midi_fx.get_mut(track_idx)
            && !fx.is_effectively_bypassed()
        {
            let _ = fx.live_buf.push(MidiFxEvent::note_off(0, pitch, 0));
            return true;
        }
        false
    }

    pub(crate) fn render_track_segment(
        &mut self,
        track: &mut CompiledTrack,
        track_idx: usize,
        start_frame: u64,
        block_offset: usize,
        len: usize,
        sample_rate_hz: u32,
    ) {
        if len == 0 {
            return;
        }
        let has_fx = self
            .midi_fx
            .get(track_idx)
            .and_then(|slot| slot.as_ref())
            .is_some_and(|fx| !fx.is_effectively_bypassed());

        if has_fx && track.frozen_bypass.is_none() {
            self.render_track_segment_via_midi_fx(
                track,
                track_idx,
                start_frame,
                block_offset,
                len,
                sample_rate_hz,
            );
        } else {
            track.render_segment(start_frame, block_offset, len);
        }

        if track.frozen_bypass.is_none() {
            self.mix_track_comping_and_slicing(track, track_idx, start_frame, block_offset, len);
        }
    }

    fn render_track_segment_via_midi_fx(
        &mut self,
        track: &mut CompiledTrack,
        track_idx: usize,
        start_frame: u64,
        block_offset: usize,
        len: usize,
        sample_rate_hz: u32,
    ) {
        let Some(Some(fx)) = self.midi_fx.get_mut(track_idx) else {
            track.render_segment(start_frame, block_offset, len);
            return;
        };

        let end_frame = start_frame.saturating_add(len as u64);
        if !track.audio_clips.is_empty() {
            track.audio_clip_l[block_offset..block_offset + len].fill(0.0);
            track.audio_clip_r[block_offset..block_offset + len].fill(0.0);
            for clip in &track.audio_clips {
                if clip.start_frame >= end_frame {
                    break;
                }
                clip.mix_into(
                    start_frame,
                    block_offset,
                    len,
                    &mut track.audio_clip_l,
                    &mut track.audio_clip_r,
                );
            }
        }

        fx.in_buf.clear();
        for &live_ev in fx.live_buf.as_slice() {
            let _ = fx.in_buf.push(live_ev);
        }
        fx.live_buf.clear();

        let first_idx = track.events.partition_point(|e| e.frame < start_frame);
        let mut ev_idx = first_idx;
        while ev_idx < track.events.len() && track.events[ev_idx].frame < end_frame {
            let ev = track.events[ev_idx];
            let offset = (ev.frame - start_frame) as u32;
            let fx_ev = match ev.kind {
                MidiEventKind::NoteOn => MidiFxEvent::note_on(offset, ev.pitch, ev.velocity),
                MidiEventKind::NoteOff => MidiFxEvent::note_off(offset, ev.pitch, 0),
            };
            let _ = fx.in_buf.push(fx_ev);
            ev_idx += 1;
        }

        let ctx = MidiFxTransportContext::new(sample_rate_hz, self.bpm_milli);
        fx.engine
            .process_block(start_frame, len, ctx, fx.in_buf.as_slice(), &mut fx.out_buf);

        let out_slice = fx.out_buf.as_slice();
        let mut out_idx = 0usize;
        let mut local_cursor = 0usize;

        while local_cursor < len {
            while out_idx < out_slice.len()
                && (out_slice[out_idx].frame_offset as usize) <= local_cursor
            {
                let ev = out_slice[out_idx];
                for node in &mut track.nodes {
                    match ev.kind {
                        MidiFxEventKind::NoteOff => {
                            node.processor.note_off(ev.pitch, NoteSource::Sequence);
                        }
                        MidiFxEventKind::NoteOn => {
                            node.processor
                                .note_on(ev.pitch, ev.velocity, NoteSource::Sequence);
                        }
                    }
                }
                out_idx += 1;
            }
            let next_offset = if out_idx < out_slice.len() {
                (out_slice[out_idx].frame_offset as usize).min(len)
            } else {
                len
            };
            let chunk_len = next_offset.saturating_sub(local_cursor).max(1);
            let seg_start = block_offset + local_cursor;
            let seg_end = (seg_start + chunk_len).min(block_offset + len);
            track.process_graph_slice(seg_start, seg_end);
            local_cursor += seg_end - seg_start;
        }
    }

    fn mix_track_comping_and_slicing(
        &mut self,
        track: &mut CompiledTrack,
        track_idx: usize,
        start_frame: u64,
        block_offset: usize,
        len: usize,
    ) {
        let out_idx = track.output_buffer_idx;

        if let Some(Some(comp)) = self.comping.get_mut(track_idx)
            && start_frame.saturating_add(len as u64) > comp.start_frame
        {
            let rel_start = start_frame.saturating_sub(comp.start_frame) as usize;
            let skip = comp.start_frame.saturating_sub(start_frame) as usize;
            if skip < len {
                let render_len = len - skip;
                comp.renderer.render_block(
                    rel_start,
                    &mut comp.scratch_l[..render_len],
                    &mut comp.scratch_r[..render_len],
                );
                for i in 0..render_len {
                    let dst = block_offset + skip + i;
                    track.scratch_l[out_idx][dst] += f64::from(comp.scratch_l[i]);
                    track.scratch_r[out_idx][dst] += f64::from(comp.scratch_r[i]);
                }
            }
        }

        if let Some(slice_clips) = self.slicing.get(track_idx) {
            for slice_clip in slice_clips {
                if start_frame.saturating_add(len as u64) <= slice_clip.start_frame {
                    continue;
                }
                let rel_start = start_frame.saturating_sub(slice_clip.start_frame) as usize;
                let skip = slice_clip.start_frame.saturating_sub(start_frame) as usize;
                if skip < len {
                    let render_len = len - skip;
                    slice_clip.sequence.render_block(
                        &slice_clip.src_l,
                        &slice_clip.src_r,
                        rel_start,
                        &mut self.slice_scratch_l[..render_len],
                        &mut self.slice_scratch_r[..render_len],
                    );
                    for i in 0..render_len {
                        let dst = block_offset + skip + i;
                        track.scratch_l[out_idx][dst] += f64::from(self.slice_scratch_l[i]);
                        track.scratch_r[out_idx][dst] += f64::from(self.slice_scratch_r[i]);
                    }
                }
            }
        }
    }

    pub(crate) fn apply_track_vca_gain(&mut self, track: &mut CompiledTrack, track_idx: usize) {
        if !self.vca.has_vca {
            return;
        }
        let Some(&target_gain) = self.vca.track_target_linear_gain.get(track_idx) else {
            return;
        };
        for i in 0..BLOCK_FRAMES {
            self.vca.scratch_l[i] = track.post_l[i] as f32;
            self.vca.scratch_r[i] = track.post_r[i] as f32;
        }
        let _ = self.vca.processor.process_track_stereo(
            track_idx,
            &mut self.vca.scratch_l,
            &mut self.vca.scratch_r,
            target_gain,
            target_gain,
        );
        for i in 0..BLOCK_FRAMES {
            track.post_l[i] = f64::from(self.vca.scratch_l[i]);
            track.post_r[i] = f64::from(self.vca.scratch_r[i]);
        }
    }

    pub(crate) fn all_notes_off(&mut self, tracks: &mut [CompiledTrack]) {
        for (track_idx, slot) in self.midi_fx.iter_mut().enumerate() {
            if let Some(fx) = slot.as_mut() {
                fx.live_buf.clear();
                fx.engine.all_notes_off(0, &mut fx.out_buf);
                if let Some(track) = tracks.get_mut(track_idx) {
                    for &ev in fx.out_buf.as_slice() {
                        if ev.kind == MidiFxEventKind::NoteOff {
                            for node in &mut track.nodes {
                                node.processor.note_off(ev.pitch, NoteSource::Sequence);
                            }
                        }
                    }
                }
            }
        }
    }

    pub(crate) fn set_workspace_playback_mode(&mut self, is_session: bool) {
        self.session.set_workspace_mode(is_session);
    }

    pub(crate) fn session_launch_slot(&mut self, track_id: TrackId, scene_id: SceneId) {
        self.session.launch_slot(track_id, scene_id);
    }

    pub(crate) fn session_trigger_scene(&mut self, scene_id: SceneId) {
        self.session.trigger_scene(scene_id);
    }

    pub(crate) fn session_stop_track(&mut self, track_id: TrackId) {
        self.session.stop_track(track_id);
    }

    pub(crate) fn session_stop_all(&mut self) {
        self.session.stop_all();
    }

    pub(crate) fn set_midi_fx_bypass(&mut self, track_id: TrackId, bypass: bool) -> bool {
        for slot in &mut self.midi_fx {
            if let Some(fx) = slot.as_mut()
                && fx.track_id == track_id
            {
                fx.bypass_override = Some(bypass);
                return true;
            }
        }
        false
    }

    pub(crate) fn set_vca_group_gain(&mut self, group_id: VcaGroupId, gain_db: f64) -> bool {
        self.vca.set_group_gain(group_id, gain_db)
    }

    pub(crate) fn set_comping_audition_take(
        &mut self,
        group_id: TakeLaneGroupId,
        take_id: Option<TakeLaneId>,
    ) -> bool {
        for slot in &mut self.comping {
            if let Some(comp) = slot.as_mut()
                && comp.group_id == group_id
            {
                let idx = take_id.and_then(|tid| comp.take_ids.iter().position(|&id| id == tid));
                comp.renderer.set_audition_source_index(idx);
                return true;
            }
        }
        false
    }

    pub(crate) fn advance_session_block(&mut self, frames: usize) {
        self.session.advance_block(frames);
    }

    pub(crate) fn telemetry_snapshot(&self) -> M6DspTelemetry {
        let mut out = M6DspTelemetry::default();
        self.session.fill_telemetry(&mut out);
        out.active_midi_fx_tracks = self
            .midi_fx
            .iter()
            .filter(|s| s.as_ref().is_some_and(|fx| !fx.is_effectively_bypassed()))
            .count()
            .min(usize::from(u16::MAX)) as u16;
        out.active_vca_groups = self.vca.group_ids.len().min(usize::from(u16::MAX)) as u16;
        out.active_comping_tracks = self
            .comping
            .iter()
            .filter(|s| s.is_some())
            .count()
            .min(usize::from(u16::MAX)) as u16;
        out.active_slicing_clips = self
            .slicing
            .iter()
            .map(Vec::len)
            .sum::<usize>()
            .min(usize::from(u16::MAX)) as u16;
        out
    }
}

type StereoSampleBuffers = (Arc<[f32]>, Arc<[f32]>);

fn load_resampled_asset(
    asset_id: unbound_daw_core::id::AudioAssetId,
    target_rate: SampleRate,
    assets: &AudioAssetStore,
    resampled_cache: &mut ResampledStereoCache,
) -> Option<StereoSampleBuffers> {
    if let Some(cached) = resampled_cache.get(&asset_id) {
        return Some((Arc::clone(&cached.0), Arc::clone(&cached.1)));
    }
    let decoded = assets.get(asset_id)?;
    let pair = if decoded.sample_rate_hz == target_rate.get() {
        (Arc::clone(&decoded.left), Arc::clone(&decoded.right))
    } else {
        let (rl, rr) = resample_stereo_sinc(
            &decoded.left,
            &decoded.right,
            decoded.sample_rate_hz,
            target_rate.get(),
        );
        (Arc::from(rl), Arc::from(rr))
    };
    resampled_cache.insert(asset_id, (Arc::clone(&pair.0), Arc::clone(&pair.1)));
    Some(pair)
}

fn rebuild_track_events_with_m6(
    project: &Project,
    track: &Track,
    compiled_track: &mut CompiledTrack,
    patterns: &BTreeMap<
        unbound_daw_core::step_sequencer::StepPatternId,
        unbound_daw_core::step_sequencer::StepPattern,
    >,
    tempo: &TempoIntegrator,
    seed: RenderSeed,
) -> Result<(), DspError> {
    let mut events = Vec::new();
    let mut max_end_tick = PPQ.saturating_mul(4).saturating_mul(DEFAULT_STEP_SEQ_BARS);

    for clip in track.clips.values() {
        let clip_end = clip.start.get().saturating_add(clip.duration.get());
        if clip_end > max_end_tick {
            max_end_tick = clip_end;
        }
        if let Ok(Some((binding, template))) = resolve_clip_groove_template(project, clip.id)
            && let Ok(grooved) = evaluate_clip_with_groove(clip, &template, &binding)
        {
            for ev in grooved {
                let start_tick = Tick::new(clip.start.get().saturating_add(ev.start_tick));
                let end_tick = Tick::new(start_tick.get().saturating_add(ev.duration_ticks.max(1)));
                let start_frame = tempo
                    .tick_to_sample(start_tick, RoundingMode::Nearest)?
                    .get();
                let raw_end_frame = tempo.tick_to_sample(end_tick, RoundingMode::Nearest)?.get();
                let end_frame = raw_end_frame.max(start_frame.saturating_add(1));
                events.push(ScheduledMidiEvent {
                    frame: start_frame,
                    kind: MidiEventKind::NoteOn,
                    pitch: ev.pitch,
                    velocity: ev.velocity,
                    note_id: ev.note_id,
                });
                events.push(ScheduledMidiEvent {
                    frame: end_frame,
                    kind: MidiEventKind::NoteOff,
                    pitch: ev.pitch,
                    velocity: 0,
                    note_id: ev.note_id,
                });
            }
            continue;
        }

        for note in clip.notes.values() {
            let start_tick = Tick::new(clip.start.get().saturating_add(note.start_offset.get()));
            let end_tick = start_tick
                .checked_add(note.duration)
                .ok_or(unbound_daw_core::timebase::TimebaseError::Overflow)?;
            let start_frame = tempo
                .tick_to_sample(start_tick, RoundingMode::Nearest)?
                .get();
            let raw_end_frame = tempo.tick_to_sample(end_tick, RoundingMode::Nearest)?.get();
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

    let mut step_scratch = [EvaluatedStepEvent {
        start_offset: Tick::new(0),
        duration: unbound_daw_core::timebase::TickDuration::new(1).map_err(DspError::Timebase)?,
        pitch: unbound_daw_core::model::MidiPitch::new(60).map_err(DspError::Model)?,
        velocity: unbound_daw_core::model::MidiVelocity::new(100).map_err(DspError::Model)?,
    }; MAX_EVALUATED_STEP_EVENTS];

    let mut synthetic_note_id = 0x8000_0000_0000_0000_u64;
    for pattern in patterns.values() {
        if pattern.track_id != track.id {
            continue;
        }
        let step_ticks = pattern.division.ticks_per_step().max(1);
        let any_solo = pattern.lanes.iter().any(|l| l.solo);
        let pattern_seed = seed.get() ^ pattern.id.get().wrapping_mul(0xBF58_476D_1CE4_E5B9);

        for lane in &pattern.lanes {
            let audible = if any_solo {
                lane.solo && !lane.mute
            } else {
                !lane.mute
            };
            if !audible {
                continue;
            }
            let lane_steps = usize::from(lane.step_count);
            if lane_steps == 0 {
                continue;
            }
            let cycle_ticks = step_ticks.saturating_mul(lane_steps as u64).max(1);
            let total_cycles = max_end_tick.div_ceil(cycle_ticks).max(1);

            for cycle_idx in 0..total_cycles {
                let cycle_base = cycle_idx.saturating_mul(cycle_ticks);
                for step_idx in 0..lane_steps {
                    let count = evaluate_step_events_with_swing_into(
                        lane,
                        pattern.swing,
                        step_idx,
                        cycle_idx,
                        pattern_seed,
                        &mut step_scratch,
                    );
                    for ev in &step_scratch[..count] {
                        let abs_start = cycle_base.saturating_add(ev.start_offset.get());
                        if abs_start >= max_end_tick {
                            continue;
                        }
                        let abs_end = abs_start
                            .saturating_add(ev.duration.get())
                            .min(max_end_tick);
                        let start_frame = tempo
                            .tick_to_sample(Tick::new(abs_start), RoundingMode::Nearest)?
                            .get();
                        let raw_end_frame = tempo
                            .tick_to_sample(Tick::new(abs_end), RoundingMode::Nearest)?
                            .get();
                        let end_frame = raw_end_frame.max(start_frame.saturating_add(1));
                        synthetic_note_id = synthetic_note_id.wrapping_add(1);
                        events.push(ScheduledMidiEvent {
                            frame: start_frame,
                            kind: MidiEventKind::NoteOn,
                            pitch: ev.pitch.get(),
                            velocity: ev.velocity.get(),
                            note_id: synthetic_note_id,
                        });
                        events.push(ScheduledMidiEvent {
                            frame: end_frame,
                            kind: MidiEventKind::NoteOff,
                            pitch: ev.pitch.get(),
                            velocity: 0,
                            note_id: synthetic_note_id,
                        });
                    }
                }
            }
        }
    }

    events.sort_by_key(|ev| (ev.frame, ev.kind, ev.pitch, ev.note_id));
    compiled_track.events = events;
    Ok(())
}
