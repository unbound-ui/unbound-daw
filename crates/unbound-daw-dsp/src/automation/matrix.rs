use std::collections::BTreeMap;

use unbound_daw_core::id::{AutomationLaneId, BusId, ModulationRouteId, ModulatorId, TrackId};
use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::Tick;

use crate::plan::{CompiledBus, CompiledFxChain, CompiledTrack, MidiEventKind};
use crate::registry::DspNodeRegistry;
use crate::tempo::TempoIntegrator;
use crate::{BLOCK_FRAMES, DspError, RenderSeed};

use super::lane::{
    CompiledAutomationLane, CompiledAutomationLanePatch, CompiledParamTarget,
    compile_segments_with_tempo,
};
use super::modulator::{
    CompiledModSource, CompiledModulationRoute, CompiledModulator, compile_mod_source,
};
use super::targets::resolve_target;

#[derive(Debug, Clone, Copy)]
pub struct CompiledModulatedTarget {
    pub target: CompiledParamTarget,
    pub base_value: f64,
    pub min_val: f64,
    pub max_val: f64,
    pub lane_idx: Option<usize>,
    pub route_start: usize,
    pub route_len: usize,
}

#[derive(Debug, Clone)]
pub struct CompiledAutomationMatrix {
    pub lanes: Vec<CompiledAutomationLane>,
    pub modulators: Vec<CompiledModulator>,
    pub routes: Vec<CompiledModulationRoute>,
    pub targets: Vec<CompiledModulatedTarget>,
    pub mod_values: Vec<[f64; BLOCK_FRAMES]>,
    pub block_frames: [u64; BLOCK_FRAMES],
}

impl CompiledAutomationMatrix {
    pub fn empty() -> Self {
        Self {
            lanes: Vec::new(),
            modulators: Vec::new(),
            routes: Vec::new(),
            targets: Vec::new(),
            mod_values: Vec::new(),
            block_frames: [0; BLOCK_FRAMES],
        }
    }

    pub fn is_empty(&self) -> bool {
        self.lanes.is_empty() && self.routes.is_empty()
    }

    pub fn compile(
        project: &Project,
        tracks: &[CompiledTrack],
        buses: &[CompiledBus],
        master_fx: Option<&CompiledFxChain>,
        tempo: &TempoIntegrator,
        seed: RenderSeed,
        registry: &DspNodeRegistry,
    ) -> Result<Self, DspError> {
        if project.automation_lanes.is_empty()
            && project.modulators.is_empty()
            && project.modulation_routes.is_empty()
        {
            return Ok(Self::empty());
        }

        let track_idx_by_id: BTreeMap<TrackId, usize> = tracks
            .iter()
            .enumerate()
            .map(|(idx, t)| (t.id, idx))
            .collect();
        let bus_idx_by_id: BTreeMap<BusId, usize> = buses
            .iter()
            .enumerate()
            .map(|(idx, b)| (b.id, idx))
            .collect();

        let sr_hz = f64::from(tempo.sample_rate().get());
        let bpm = tempo.bpm_at_tick(Tick::ZERO);

        let mut lanes = Vec::with_capacity(project.automation_lanes.len());
        let mut target_meta: BTreeMap<CompiledParamTarget, (f64, f64, f64, Option<usize>)> =
            BTreeMap::new();

        for lane in project.automation_lanes.values() {
            if let Some((compiled_target, base_val, min_val, max_val)) = resolve_target(
                &lane.target,
                project,
                tracks,
                buses,
                master_fx,
                &track_idx_by_id,
                &bus_idx_by_id,
                registry,
            ) {
                let segments = compile_segments_with_tempo(lane, tempo)?;
                let lane_idx = lanes.len();
                lanes.push(CompiledAutomationLane {
                    lane_id: lane.id,
                    target: compiled_target,
                    enabled: lane.enabled,
                    min_val,
                    max_val,
                    segments,
                    cursor_idx: 0,
                });
                target_meta
                    .entry(compiled_target)
                    .and_modify(|e| e.3 = Some(lane_idx))
                    .or_insert((base_val, min_val, max_val, Some(lane_idx)));
            }
        }

        let mut modulators = Vec::with_capacity(project.modulators.len());
        let mut mod_idx_by_id: BTreeMap<ModulatorId, usize> = BTreeMap::new();
        for modulator in project.modulators.values() {
            let source = compile_mod_source(modulator, &track_idx_by_id, sr_hz, bpm, seed);
            if let Some(compiled_source) = source {
                let idx = modulators.len();
                mod_idx_by_id.insert(modulator.id, idx);
                modulators.push(CompiledModulator {
                    id: modulator.id,
                    enabled: modulator.enabled,
                    source: compiled_source,
                });
            }
        }

        let mut routes = Vec::with_capacity(project.modulation_routes.len());
        for route in project.modulation_routes.values() {
            let Some(&source_idx) = mod_idx_by_id.get(&route.source_id) else {
                continue;
            };
            if let Some((compiled_target, base_val, min_val, max_val)) = resolve_target(
                &route.target,
                project,
                tracks,
                buses,
                master_fx,
                &track_idx_by_id,
                &bus_idx_by_id,
                registry,
            ) {
                routes.push(CompiledModulationRoute {
                    id: route.id,
                    source_idx,
                    target: compiled_target,
                    depth: route.depth.get().clamp(-1.0, 1.0),
                    enabled: route.enabled,
                    min_val,
                    max_val,
                });
                target_meta
                    .entry(compiled_target)
                    .or_insert((base_val, min_val, max_val, None));
            }
        }

        routes.sort_by_key(|r| (r.target, r.id.get()));

        let mut targets = Vec::with_capacity(target_meta.len());
        for (target, (base_value, min_val, max_val, lane_idx)) in target_meta {
            let route_start = routes.partition_point(|r| r.target < target);
            let mut route_len = 0usize;
            while route_start + route_len < routes.len()
                && routes[route_start + route_len].target == target
            {
                route_len += 1;
            }
            targets.push(CompiledModulatedTarget {
                target,
                base_value,
                min_val,
                max_val,
                lane_idx,
                route_start,
                route_len,
            });
        }

        let mod_values = vec![[0.0; BLOCK_FRAMES]; modulators.len()];

        Ok(Self {
            lanes,
            modulators,
            routes,
            targets,
            mod_values,
            block_frames: [0; BLOCK_FRAMES],
        })
    }

    pub fn update_base_value(&mut self, target: CompiledParamTarget, value: f64) {
        if !value.is_finite() {
            return;
        }
        if let Ok(idx) = self.targets.binary_search_by_key(&target, |t| t.target) {
            let t = &mut self.targets[idx];
            t.base_value = value.clamp(t.min_val, t.max_val);
        }
    }

    pub fn set_modulator_rate(
        &mut self,
        modulator_id: ModulatorId,
        rate_hz: f64,
        enabled: bool,
    ) -> bool {
        for m in &mut self.modulators {
            if m.id == modulator_id {
                m.enabled = enabled;
                if rate_hz.is_finite()
                    && let CompiledModSource::Lfo {
                        rate_hz: ref mut r,
                        ref mut sync_bpm,
                        ..
                    } = m.source
                {
                    *r = rate_hz.clamp(0.01, 40.0);
                    *sync_bpm = false;
                }
                return true;
            }
        }
        false
    }

    pub fn set_modulation_route_depth(
        &mut self,
        route_id: ModulationRouteId,
        depth: f64,
        enabled: bool,
    ) -> bool {
        for r in &mut self.routes {
            if r.id == route_id {
                if depth.is_finite() {
                    r.depth = depth.clamp(-1.0, 1.0);
                }
                r.enabled = enabled;
                return true;
            }
        }
        false
    }

    pub fn set_automation_lane_enabled(
        &mut self,
        lane_id: AutomationLaneId,
        enabled: bool,
    ) -> bool {
        for lane in &mut self.lanes {
            if lane.lane_id == lane_id {
                lane.enabled = enabled;
                return true;
            }
        }
        false
    }

    pub fn apply_lane_patch(&mut self, patch: &mut CompiledAutomationLanePatch) -> bool {
        for lane in &mut self.lanes {
            if lane.lane_id == patch.lane_id {
                std::mem::swap(&mut lane.segments, &mut patch.segments);
                lane.enabled = patch.enabled;
                lane.cursor_idx = 0;
                return true;
            }
        }
        false
    }

    pub fn trigger_live_note_on(&mut self, track_idx: usize) {
        for m in &mut self.modulators {
            if let CompiledModSource::AdsrMod { track_idx: tid, .. } = m.source
                && tid == track_idx
            {
                m.source.adsr_note_on();
            }
        }
    }

    pub fn trigger_live_note_off(&mut self, track_idx: usize) {
        for m in &mut self.modulators {
            if let CompiledModSource::AdsrMod { track_idx: tid, .. } = m.source
                && tid == track_idx
            {
                m.source.adsr_note_off();
            }
        }
    }

    pub fn release_all_adsr(&mut self) {
        for m in &mut self.modulators {
            m.source.adsr_release_all();
        }
    }

    pub fn prepare_modulators(
        &mut self,
        tracks: &[CompiledTrack],
        sample_rate_hz: f64,
        is_playing: bool,
    ) {
        self.prepare_modulators_inner(tracks, sample_rate_hz, is_playing, None);
    }

    pub fn prepare_modulators_with_tempo(
        &mut self,
        tracks: &[CompiledTrack],
        sample_rate_hz: f64,
        is_playing: bool,
        tempo: &TempoIntegrator,
    ) {
        self.prepare_modulators_inner(tracks, sample_rate_hz, is_playing, Some(tempo));
    }

    fn prepare_modulators_inner(
        &mut self,
        tracks: &[CompiledTrack],
        sample_rate_hz: f64,
        is_playing: bool,
        tempo: Option<&TempoIntegrator>,
    ) {
        for (mod_idx, modulator) in self.modulators.iter_mut().enumerate() {
            let out_buf = &mut self.mod_values[mod_idx];
            if !modulator.enabled {
                out_buf.fill(0.0);
                continue;
            }
            match &mut modulator.source {
                CompiledModSource::Lfo { .. } => {
                    for (i, slot) in out_buf.iter_mut().enumerate() {
                        *slot = match tempo {
                            Some(integrator) => modulator.source.evaluate_lfo_at_with_tempo(
                                self.block_frames[i],
                                sample_rate_hz,
                                integrator,
                            ),
                            None => modulator
                                .source
                                .evaluate_lfo_at(self.block_frames[i], sample_rate_hz),
                        };
                    }
                }
                CompiledModSource::EnvelopeFollower {
                    source_track_idx, ..
                } => {
                    let src_idx = *source_track_idx;
                    if let Some(track) = tracks.get(src_idx) {
                        for (i, slot) in out_buf.iter_mut().enumerate() {
                            *slot = modulator
                                .source
                                .step_envelope_follower(track.post_l[i], track.post_r[i]);
                        }
                    } else {
                        out_buf.fill(0.0);
                    }
                }
                CompiledModSource::AdsrMod { track_idx, .. } => {
                    let tid = *track_idx;
                    if is_playing && let Some(track) = tracks.get(tid) {
                        let events = &track.events;
                        for (i, slot) in out_buf.iter_mut().enumerate() {
                            let abs_frame = self.block_frames[i];
                            let mut ev_idx = events.partition_point(|e| e.frame < abs_frame);
                            while ev_idx < events.len() && events[ev_idx].frame == abs_frame {
                                match events[ev_idx].kind {
                                    MidiEventKind::NoteOff => modulator.source.adsr_note_off(),
                                    MidiEventKind::NoteOn => modulator.source.adsr_note_on(),
                                }
                                ev_idx += 1;
                            }
                            *slot = modulator.source.step_adsr_sample();
                        }
                    } else {
                        for slot in out_buf.iter_mut() {
                            *slot = modulator.source.step_adsr_sample();
                        }
                    }
                }
            }
        }
    }

    pub fn evaluate_target_at(&mut self, target_idx: usize, sample_idx: usize) -> Option<f64> {
        let entry = self.targets[target_idx];
        let abs_frame = self.block_frames[sample_idx];
        let auto_val = entry
            .lane_idx
            .and_then(|idx| self.lanes[idx].evaluate_at(abs_frame));

        let mut mod_sum = 0.0_f64;
        let mut any_active_route = false;
        let span = entry.max_val - entry.min_val;
        for r in &self.routes[entry.route_start..entry.route_start + entry.route_len] {
            if !r.enabled || !self.modulators[r.source_idx].enabled {
                continue;
            }
            any_active_route = true;
            mod_sum += r.depth * span * self.mod_values[r.source_idx][sample_idx];
        }

        if auto_val.is_none() && !any_active_route {
            return None;
        }
        let base = auto_val.unwrap_or(entry.base_value);
        Some((base + mod_sum).clamp(entry.min_val, entry.max_val))
    }

    pub fn find_target(&self, target: CompiledParamTarget) -> Option<usize> {
        self.targets
            .binary_search_by_key(&target, |t| t.target)
            .ok()
    }
}
