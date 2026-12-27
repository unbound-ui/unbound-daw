use std::collections::BTreeMap;
use std::f64::consts::TAU;

use unbound_daw_core::automation::{
    AutomationCurve, AutomationLane, AutomationTarget, LfoWaveform, ModSourceSpec, ModulationRoute,
    Modulator,
};
use unbound_daw_core::id::{
    AutomationLaneId, BusId, ModulationRouteId, ModulatorId, PatchNodeId, SendId, TrackId,
};
use unbound_daw_core::model::{
    MAX_TRACK_GAIN_DB, MAX_TRACK_PAN, MIN_TRACK_GAIN_DB, MIN_TRACK_PAN, Project,
};
use unbound_daw_core::patch::{NodeRegistry, ParamKey, ParamSpec, ParamValue};
use unbound_daw_core::timebase::{RoundingMode, SampleRate, Timebase};

use crate::plan::{CompiledBus, CompiledFxChain, CompiledTrack, MidiEventKind};
use crate::registry::DspNodeRegistry;
use crate::smoother::{flush_denormal, param_key_hash};
use crate::{BLOCK_FRAMES, DspError, RenderSeed};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CompiledParamTarget {
    TrackGainDb {
        track_idx: usize,
    },
    TrackPan {
        track_idx: usize,
    },
    TrackSendGainDb {
        track_idx: usize,
        send_idx: usize,
    },
    TrackNodeParam {
        track_idx: usize,
        node_idx: usize,
        param_hash: u64,
    },
    BusGainDb {
        bus_idx: usize,
    },
    BusPan {
        bus_idx: usize,
    },
    BusNodeParam {
        bus_idx: usize,
        node_idx: usize,
        param_hash: u64,
    },
    MasterNodeParam {
        node_idx: usize,
        param_hash: u64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompiledAutomationSegment {
    pub start_frame: u64,
    pub end_frame: u64,
    pub start_value: f64,
    pub end_value: f64,
    pub curve: AutomationCurve,
}

#[derive(Debug, Clone)]
pub struct CompiledAutomationLane {
    pub lane_id: AutomationLaneId,
    pub target: CompiledParamTarget,
    pub enabled: bool,
    pub min_val: f64,
    pub max_val: f64,
    pub segments: Vec<CompiledAutomationSegment>,
    pub cursor_idx: usize,
}

impl CompiledAutomationLane {
    pub fn evaluate_at(&mut self, abs_frame: u64) -> Option<f64> {
        if !self.enabled || self.segments.is_empty() {
            return None;
        }
        let first = self.segments[0];
        if abs_frame < first.start_frame {
            self.cursor_idx = 0;
            return Some(first.start_value.clamp(self.min_val, self.max_val));
        }
        let last_idx = self.segments.len() - 1;
        let last = self.segments[last_idx];
        if abs_frame >= last.end_frame {
            self.cursor_idx = last_idx;
            return Some(last.end_value.clamp(self.min_val, self.max_val));
        }

        if self.cursor_idx >= self.segments.len()
            || abs_frame < self.segments[self.cursor_idx].start_frame
        {
            let idx = self.segments.partition_point(|s| s.end_frame <= abs_frame);
            self.cursor_idx = idx.min(last_idx);
        }
        while self.cursor_idx + 1 < self.segments.len()
            && abs_frame >= self.segments[self.cursor_idx].end_frame
        {
            self.cursor_idx += 1;
        }

        let seg = self.segments[self.cursor_idx];
        let raw = if seg.end_frame <= seg.start_frame {
            if abs_frame >= seg.end_frame {
                seg.end_value
            } else {
                seg.start_value
            }
        } else {
            let span = (seg.end_frame - seg.start_frame) as f64;
            let t = (((abs_frame - seg.start_frame) as f64) / span).clamp(0.0, 1.0);
            evaluate_segment_curve(seg.start_value, seg.end_value, t, seg.curve)
        };
        Some(raw.clamp(self.min_val, self.max_val))
    }

    pub fn next_segment_boundary(&self, abs_frame: u64, end_frame: u64) -> Option<u64> {
        if !self.enabled || self.segments.is_empty() || abs_frame >= end_frame {
            return None;
        }
        let idx = self.segments.partition_point(|s| s.end_frame <= abs_frame);
        if idx < self.segments.len() {
            let seg = self.segments[idx];
            if seg.start_frame > abs_frame && seg.start_frame < end_frame {
                return Some(seg.start_frame);
            }
            if seg.end_frame > abs_frame && seg.end_frame < end_frame {
                return Some(seg.end_frame);
            }
        }
        None
    }
}

pub fn evaluate_segment_curve(
    start_value: f64,
    end_value: f64,
    t: f64,
    curve: AutomationCurve,
) -> f64 {
    let clamped_t = t.clamp(0.0, 1.0);
    match curve {
        AutomationCurve::Step => start_value,
        AutomationCurve::Linear => start_value + (end_value - start_value) * clamped_t,
        AutomationCurve::Exponential { tension } => {
            let k = 6.0 * tension.get().clamp(-1.0, 1.0);
            if k.abs() < 1e-6 {
                start_value + (end_value - start_value) * clamped_t
            } else {
                let norm = (k * clamped_t).exp_m1() / k.exp_m1();
                start_value + (end_value - start_value) * norm
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct CompiledAutomationLanePatch {
    pub lane_id: AutomationLaneId,
    pub enabled: bool,
    pub segments: Vec<CompiledAutomationSegment>,
}

pub fn compile_automation_lane_patch(
    lane: &AutomationLane,
    timebase: &Timebase,
    sample_rate: SampleRate,
) -> Result<CompiledAutomationLanePatch, DspError> {
    let segments = compile_segments(lane, timebase, sample_rate)?;
    Ok(CompiledAutomationLanePatch {
        lane_id: lane.id,
        enabled: lane.enabled,
        segments,
    })
}

fn compile_segments(
    lane: &AutomationLane,
    timebase: &Timebase,
    sample_rate: SampleRate,
) -> Result<Vec<CompiledAutomationSegment>, DspError> {
    if lane.points.is_empty() {
        return Ok(Vec::new());
    }
    let mut ordered = Vec::with_capacity(lane.points.len());
    for (&point_id, point) in &lane.points {
        let frame = timebase
            .tick_to_sample(point.tick, sample_rate, RoundingMode::Floor)?
            .get();
        ordered.push((frame, point_id.get(), point.value.get(), point.curve));
    }
    ordered.sort_by_key(|&(frame, id, _, _)| (frame, id));

    if ordered.len() == 1 {
        let (frame, _, value, curve) = ordered[0];
        return Ok(vec![CompiledAutomationSegment {
            start_frame: frame,
            end_frame: frame,
            start_value: value,
            end_value: value,
            curve,
        }]);
    }

    let mut segments = Vec::with_capacity(ordered.len() - 1);
    for pair in ordered.windows(2) {
        let (start_frame, _, start_value, curve) = pair[0];
        let (end_frame, _, end_value, _) = pair[1];
        segments.push(CompiledAutomationSegment {
            start_frame,
            end_frame,
            start_value,
            end_value,
            curve,
        });
    }
    Ok(segments)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdsrModStage {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
}

#[derive(Debug, Clone)]
pub enum CompiledModSource {
    Lfo {
        waveform: LfoWaveform,
        rate_hz: f64,
        phase_offset: f64,
        sync_bpm: bool,
        sync_beats: Option<f64>,
        bipolar: bool,
        bpm: f64,
        seed_salt: u64,
    },
    EnvelopeFollower {
        source_track_idx: usize,
        attack_coef: f64,
        release_coef: f64,
        gain: f64,
        env_state: f64,
    },
    AdsrMod {
        track_idx: usize,
        attack_rate: f64,
        decay_rate: f64,
        sustain: f64,
        release_rate: f64,
        stage: AdsrModStage,
        level: f64,
        held_notes: u32,
    },
}

impl CompiledModSource {
    pub fn evaluate_lfo_at(&self, abs_frame: u64, sample_rate_hz: f64) -> f64 {
        let Self::Lfo {
            waveform,
            rate_hz,
            phase_offset,
            sync_bpm,
            sync_beats,
            bipolar,
            bpm,
            seed_salt,
        } = *self
        else {
            return 0.0;
        };
        let effective_rate = if sync_bpm {
            match sync_beats {
                Some(beats) if beats > 0.0 => (bpm / 60.0) / beats,
                _ => bpm / 60.0,
            }
        } else {
            rate_hz
        }
        .clamp(0.01, 40.0);

        let raw_cycles = (abs_frame as f64) * effective_rate / sample_rate_hz + phase_offset;
        let phase = raw_cycles.rem_euclid(1.0);
        let bipolar_val = match waveform {
            LfoWaveform::Sine => (TAU * phase).sin(),
            LfoWaveform::Triangle => {
                let shifted = (phase + 0.25).rem_euclid(1.0);
                1.0 - 4.0 * (shifted - 0.5).abs()
            }
            LfoWaveform::SawUp => 2.0 * phase - 1.0,
            LfoWaveform::SawDown => 1.0 - 2.0 * phase,
            LfoWaveform::Square => {
                if phase < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            LfoWaveform::SampleAndHold => {
                deterministic_sh_value(seed_salt, raw_cycles.floor() as i64)
            }
        };
        if bipolar {
            bipolar_val
        } else {
            0.5 * (bipolar_val + 1.0)
        }
    }

    pub fn adsr_note_on(&mut self) {
        if let Self::AdsrMod {
            stage, held_notes, ..
        } = self
        {
            *held_notes = held_notes.saturating_add(1);
            *stage = AdsrModStage::Attack;
        }
    }

    pub fn adsr_note_off(&mut self) {
        if let Self::AdsrMod {
            stage, held_notes, ..
        } = self
        {
            *held_notes = held_notes.saturating_sub(1);
            if *held_notes == 0 && !matches!(*stage, AdsrModStage::Idle) {
                *stage = AdsrModStage::Release;
            }
        }
    }

    pub fn adsr_release_all(&mut self) {
        if let Self::AdsrMod {
            stage, held_notes, ..
        } = self
        {
            *held_notes = 0;
            if !matches!(*stage, AdsrModStage::Idle) {
                *stage = AdsrModStage::Release;
            }
        }
    }

    pub fn step_adsr_sample(&mut self) -> f64 {
        let Self::AdsrMod {
            attack_rate,
            decay_rate,
            sustain,
            release_rate,
            stage,
            level,
            ..
        } = self
        else {
            return 0.0;
        };
        match *stage {
            AdsrModStage::Idle => {
                *level = 0.0;
            }
            AdsrModStage::Attack => {
                *level += *attack_rate;
                if *level >= 1.0 {
                    *level = 1.0;
                    *stage = AdsrModStage::Decay;
                }
            }
            AdsrModStage::Decay => {
                *level -= *decay_rate;
                if *level <= *sustain {
                    *level = *sustain;
                    *stage = AdsrModStage::Sustain;
                }
            }
            AdsrModStage::Sustain => {
                *level = *sustain;
            }
            AdsrModStage::Release => {
                *level -= *release_rate;
                if *level <= 0.0 {
                    *level = 0.0;
                    *stage = AdsrModStage::Idle;
                }
            }
        }
        flush_denormal(*level).clamp(0.0, 1.0)
    }

    pub fn step_envelope_follower(&mut self, left: f64, right: f64) -> f64 {
        let Self::EnvelopeFollower {
            attack_coef,
            release_coef,
            gain,
            env_state,
            ..
        } = self
        else {
            return 0.0;
        };
        let input = 0.5 * (left.abs() + right.abs());
        let coef = if input > *env_state {
            *attack_coef
        } else {
            *release_coef
        };
        *env_state = flush_denormal(*env_state + (input - *env_state) * coef);
        (*env_state * *gain).clamp(0.0, 1.0)
    }
}

fn deterministic_sh_value(seed_salt: u64, cycle: i64) -> f64 {
    let mut z = seed_salt.wrapping_add((cycle as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))
        ^ 0xBF58_476D_1CE4_E5B9;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    let unit = ((z >> 11) as f64) * (1.0 / ((1_u64 << 53) as f64));
    unit * 2.0 - 1.0
}

#[derive(Debug, Clone)]
pub struct CompiledModulator {
    pub id: ModulatorId,
    pub enabled: bool,
    pub source: CompiledModSource,
}

#[derive(Debug, Clone, Copy)]
pub struct CompiledModulationRoute {
    pub id: ModulationRouteId,
    pub source_idx: usize,
    pub target: CompiledParamTarget,
    pub depth: f64,
    pub enabled: bool,
    pub min_val: f64,
    pub max_val: f64,
}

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

    #[expect(clippy::too_many_arguments)]
    pub fn compile(
        project: &Project,
        tracks: &[CompiledTrack],
        buses: &[CompiledBus],
        master_fx: Option<&CompiledFxChain>,
        sample_rate: SampleRate,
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

        let sr_hz = f64::from(sample_rate.get());
        let bpm = f64::from(project.timebase.bpm_milli().get()) / 1_000.0;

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
                let segments = compile_segments(lane, &project.timebase, sample_rate)?;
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
                        sync_bpm,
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
        for (mod_idx, modulator) in self.modulators.iter_mut().enumerate() {
            let out_buf = &mut self.mod_values[mod_idx];
            if !modulator.enabled {
                out_buf.fill(0.0);
                continue;
            }
            match &mut modulator.source {
                CompiledModSource::Lfo { .. } => {
                    for (i, slot) in out_buf.iter_mut().enumerate() {
                        *slot = modulator
                            .source
                            .evaluate_lfo_at(self.block_frames[i], sample_rate_hz);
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

fn compile_mod_source(
    modulator: &Modulator,
    track_idx_by_id: &BTreeMap<TrackId, usize>,
    sample_rate_hz: f64,
    bpm: f64,
    seed: RenderSeed,
) -> Option<CompiledModSource> {
    match &modulator.source {
        ModSourceSpec::Lfo {
            waveform,
            rate_hz,
            phase_offset,
            sync_bpm,
            sync_beats,
            bipolar,
        } => {
            let seed_salt = seed.get().wrapping_mul(0x9E37_79B9_7F4A_7C15)
                ^ modulator.id.get().wrapping_mul(0xBF58_476D_1CE4_E5B9);
            Some(CompiledModSource::Lfo {
                waveform: *waveform,
                rate_hz: rate_hz.get().clamp(0.01, 40.0),
                phase_offset: phase_offset.get().rem_euclid(1.0),
                sync_bpm: *sync_bpm,
                sync_beats: sync_beats.map(|b| b.get()),
                bipolar: *bipolar,
                bpm,
                seed_salt,
            })
        }
        ModSourceSpec::EnvelopeFollower {
            source_track_id,
            attack_ms,
            release_ms,
            gain,
        } => {
            let &source_track_idx = track_idx_by_id.get(source_track_id)?;
            let atk_samples = (attack_ms.get().max(0.1) * 0.001 * sample_rate_hz).max(1.0);
            let rel_samples = (release_ms.get().max(0.1) * 0.001 * sample_rate_hz).max(1.0);
            Some(CompiledModSource::EnvelopeFollower {
                source_track_idx,
                attack_coef: (1.0 - (-1.0 / atk_samples).exp()).clamp(1e-6, 1.0),
                release_coef: (1.0 - (-1.0 / rel_samples).exp()).clamp(1e-6, 1.0),
                gain: gain.get().max(0.0),
                env_state: 0.0,
            })
        }
        ModSourceSpec::AdsrMod {
            track_id,
            attack_ms,
            decay_ms,
            sustain,
            release_ms,
        } => {
            let &track_idx = track_idx_by_id.get(track_id)?;
            let atk_samples = (attack_ms.get().max(0.1) * 0.001 * sample_rate_hz).max(1.0);
            let dec_samples = (decay_ms.get().max(0.1) * 0.001 * sample_rate_hz).max(1.0);
            let rel_samples = (release_ms.get().max(0.1) * 0.001 * sample_rate_hz).max(1.0);
            let sus = sustain.get().clamp(0.0, 1.0);
            Some(CompiledModSource::AdsrMod {
                track_idx,
                attack_rate: 1.0 / atk_samples,
                decay_rate: (1.0 - sus).max(1e-6) / dec_samples,
                sustain: sus,
                release_rate: sus.max(0.1) / rel_samples,
                stage: AdsrModStage::Idle,
                level: 0.0,
                held_notes: 0,
            })
        }
    }
}

#[expect(clippy::too_many_arguments)]
fn resolve_target(
    target: &AutomationTarget,
    project: &Project,
    tracks: &[CompiledTrack],
    buses: &[CompiledBus],
    master_fx: Option<&CompiledFxChain>,
    track_idx_by_id: &BTreeMap<TrackId, usize>,
    bus_idx_by_id: &BTreeMap<BusId, usize>,
    registry: &DspNodeRegistry,
) -> Option<(CompiledParamTarget, f64, f64, f64)> {
    match target {
        AutomationTarget::TrackGainDb { track_id } => {
            let &track_idx = track_idx_by_id.get(track_id)?;
            let track = project.tracks.get(track_id)?;
            Some((
                CompiledParamTarget::TrackGainDb { track_idx },
                track.gain_db.get(),
                MIN_TRACK_GAIN_DB,
                MAX_TRACK_GAIN_DB,
            ))
        }
        AutomationTarget::TrackPan { track_id } => {
            let &track_idx = track_idx_by_id.get(track_id)?;
            let track = project.tracks.get(track_id)?;
            Some((
                CompiledParamTarget::TrackPan { track_idx },
                track.pan.get(),
                MIN_TRACK_PAN,
                MAX_TRACK_PAN,
            ))
        }
        AutomationTarget::TrackSendGainDb { track_id, send_id } => {
            let &track_idx = track_idx_by_id.get(track_id)?;
            let track = project.tracks.get(track_id)?;
            let send = track.sends.get(send_id)?;
            let send_idx = tracks[track_idx]
                .sends
                .iter()
                .position(|s| s.id == *send_id)?;
            Some((
                CompiledParamTarget::TrackSendGainDb {
                    track_idx,
                    send_idx,
                },
                send.gain_db.get(),
                MIN_TRACK_GAIN_DB,
                MAX_TRACK_GAIN_DB,
            ))
        }
        AutomationTarget::TrackNodeParam {
            track_id,
            node_id,
            param_key,
        } => {
            let &track_idx = track_idx_by_id.get(track_id)?;
            let track = project.tracks.get(track_id)?;
            let patch_node = track.patch.nodes.get(node_id)?;
            let node_idx = tracks[track_idx]
                .nodes
                .iter()
                .position(|n| n.node_id == *node_id)?;
            let (base, min_v, max_v) = resolve_node_param_bounds(patch_node, param_key, registry)?;
            Some((
                CompiledParamTarget::TrackNodeParam {
                    track_idx,
                    node_idx,
                    param_hash: param_key_hash(param_key.as_str()),
                },
                base,
                min_v,
                max_v,
            ))
        }
        AutomationTarget::BusGainDb { bus_id } => {
            let &bus_idx = bus_idx_by_id.get(bus_id)?;
            let bus = project.buses.get(bus_id)?;
            Some((
                CompiledParamTarget::BusGainDb { bus_idx },
                bus.gain_db.get(),
                MIN_TRACK_GAIN_DB,
                MAX_TRACK_GAIN_DB,
            ))
        }
        AutomationTarget::BusPan { bus_id } => {
            let &bus_idx = bus_idx_by_id.get(bus_id)?;
            let bus = project.buses.get(bus_id)?;
            Some((
                CompiledParamTarget::BusPan { bus_idx },
                bus.pan.get(),
                MIN_TRACK_PAN,
                MAX_TRACK_PAN,
            ))
        }
        AutomationTarget::BusNodeParam {
            bus_id,
            node_id,
            param_key,
        } => {
            let &bus_idx = bus_idx_by_id.get(bus_id)?;
            let bus = project.buses.get(bus_id)?;
            let patch_node = bus.fx_chain.nodes.get(node_id)?;
            let node_idx = buses[bus_idx]
                .nodes
                .iter()
                .position(|n| n.node_id == *node_id)?;
            let (base, min_v, max_v) = resolve_node_param_bounds(patch_node, param_key, registry)?;
            Some((
                CompiledParamTarget::BusNodeParam {
                    bus_idx,
                    node_idx,
                    param_hash: param_key_hash(param_key.as_str()),
                },
                base,
                min_v,
                max_v,
            ))
        }
        AutomationTarget::MasterNodeParam { node_id, param_key } => {
            let graph = project.master_fx.as_ref()?;
            let master = master_fx?;
            let patch_node = graph.nodes.get(node_id)?;
            let node_idx = master.nodes.iter().position(|n| n.node_id == *node_id)?;
            let (base, min_v, max_v) = resolve_node_param_bounds(patch_node, param_key, registry)?;
            Some((
                CompiledParamTarget::MasterNodeParam {
                    node_idx,
                    param_hash: param_key_hash(param_key.as_str()),
                },
                base,
                min_v,
                max_v,
            ))
        }
    }
}

fn resolve_node_param_bounds(
    patch_node: &unbound_daw_core::patch::PatchNode,
    param_key: &ParamKey,
    registry: &DspNodeRegistry,
) -> Option<(f64, f64, f64)> {
    let spec = NodeRegistry::lookup(registry, &patch_node.kind)?;
    let param_spec = spec.params.get(param_key)?;
    let ParamSpec::Float { min, max, .. } = param_spec else {
        return None;
    };
    let min_v = min.get();
    let max_v = max.get();
    let default_v = registry
        .descriptor(&patch_node.kind)
        .and_then(|d| d.param(param_key.as_str()))
        .and_then(|m| match m.default_value {
            ParamValue::Float(v) => Some(v.get()),
            _ => None,
        })
        .unwrap_or(min_v);
    let base = match patch_node.params.get(param_key) {
        Some(ParamValue::Float(v)) => v.get().clamp(min_v, max_v),
        _ => default_v.clamp(min_v, max_v),
    };
    Some((base, min_v, max_v))
}

pub fn find_send_idx(track: &CompiledTrack, send_id: SendId) -> Option<usize> {
    track.sends.iter().position(|s| s.id == send_id)
}

pub fn find_node_idx(nodes: &[crate::plan::CompiledNode], node_id: PatchNodeId) -> Option<usize> {
    nodes.iter().position(|n| n.node_id == node_id)
}
