use std::collections::BTreeMap;

use crate::automation::{
    AutomationCurve, AutomationTarget, MAX_AUTOMATION_TENSION, MAX_MODULATION_DEPTH,
    MIN_AUTOMATION_TENSION, MIN_MODULATION_DEPTH,
};
use crate::group_bus::GroupBusTopologyError;
use crate::id::{AudioClipId, AutomationLaneId, ClipId};
use crate::patch::{FiniteF64, NodeRegistry};
use crate::timebase::TickRange;

use super::error::ModelError;
use super::types::{BusKind, BusTarget, MAX_TRACK_COLOR_INDEX, MidiClip, MixerBus, Project, Track};
use super::validate_graph::validate_bus_routing_acyclic;

impl MixerBus {
    pub fn validate(&self, registry: &dyn NodeRegistry) -> Result<(), ModelError> {
        self.fx_chain
            .validate(registry)
            .map_err(|source| ModelError::BusPatch {
                bus_id: self.id,
                source,
            })
    }
}

impl MidiClip {
    pub fn validate(&self) -> Result<(), ModelError> {
        let _ = self.tick_range()?;
        let clip_duration = self.duration.get();
        for (&key, note) in &self.notes {
            if key != note.id {
                return Err(ModelError::NoteIdMismatch {
                    key,
                    note_id: note.id,
                });
            }
            let note_end = note.end_offset()?;
            if note_end.get() > clip_duration {
                return Err(ModelError::NoteOutOfClipBounds {
                    clip_id: self.id,
                    note_id: note.id,
                });
            }
        }
        Ok(())
    }
}

impl Track {
    pub fn validate(&self, registry: &dyn NodeRegistry) -> Result<(), ModelError> {
        if self.color_index > MAX_TRACK_COLOR_INDEX {
            return Err(ModelError::InvalidTrackColorIndex(self.color_index));
        }

        self.record_arm.validate()?;

        for (&key, send) in &self.sends {
            if key != send.id {
                return Err(ModelError::SendIdMismatch {
                    track_id: self.id,
                    key,
                    send_id: send.id,
                });
            }
        }

        self.patch
            .validate(registry)
            .map_err(|source| ModelError::Patch {
                track_id: self.id,
                source,
            })?;

        let mut clip_ranges: Vec<(TickRange, ClipId)> = Vec::with_capacity(self.clips.len());
        for (&key, clip) in &self.clips {
            if key != clip.id {
                return Err(ModelError::ClipIdMismatch {
                    key,
                    clip_id: clip.id,
                });
            }
            clip.validate()?;
            clip_ranges.push((clip.tick_range()?, clip.id));
        }

        clip_ranges.sort_by_key(|(range, id)| (range.start(), range.end(), *id));
        for pair in clip_ranges.windows(2) {
            let (first_range, first_clip) = pair[0];
            let (second_range, second_clip) = pair[1];
            if first_range.overlaps(second_range) {
                return Err(ModelError::OverlappingClips {
                    track_id: self.id,
                    first_clip,
                    second_clip,
                });
            }
        }

        let mut audio_clip_ranges: Vec<(TickRange, AudioClipId)> =
            Vec::with_capacity(self.audio_clips.len());
        for (&key, clip) in &self.audio_clips {
            if key != clip.id {
                return Err(ModelError::AudioClipIdMismatch {
                    track_id: self.id,
                    key,
                    clip_id: clip.id,
                });
            }
            audio_clip_ranges.push((clip.tick_range()?, clip.id));
        }

        audio_clip_ranges.sort_by_key(|(range, id)| (range.start(), range.end(), *id));
        for pair in audio_clip_ranges.windows(2) {
            let (first_range, first_clip) = pair[0];
            let (second_range, second_clip) = pair[1];
            if first_range.overlaps(second_range) {
                return Err(ModelError::OverlappingAudioClips {
                    track_id: self.id,
                    first_clip,
                    second_clip,
                });
            }
        }
        Ok(())
    }
}

impl Project {
    pub fn validate(&self, registry: &dyn NodeRegistry) -> Result<(), ModelError> {
        if let Some(tempo_map) = &self.tempo_map {
            tempo_map.validate()?;
        }
        if let Some(range) = self.loop_region
            && range.start() >= range.end()
        {
            return Err(ModelError::InvalidLoopRegion {
                start: range.start(),
                end: range.end(),
            });
        }

        let mut max_id = 0_u64;

        for (&key, asset) in &self.audio_assets {
            if key != asset.id {
                return Err(ModelError::AudioAssetIdMismatch {
                    key,
                    asset_id: asset.id,
                });
            }
            max_id = max_id.max(asset.id.get());
            asset.validate()?;
        }

        for (&key, bus) in &self.buses {
            if key != bus.id {
                return Err(ModelError::BusIdMismatch {
                    key,
                    bus_id: bus.id,
                });
            }
            max_id = max_id.max(bus.id.get());
            for &node_id in bus.fx_chain.nodes.keys() {
                max_id = max_id.max(node_id.get());
            }
            for &edge_id in bus.fx_chain.edges.keys() {
                max_id = max_id.max(edge_id.get());
            }
            bus.validate(registry)?;
            if let BusTarget::Bus(target_bus_id) = bus.output_target
                && !self.buses.contains_key(&target_bus_id)
            {
                return Err(ModelError::DanglingBusOutputBus {
                    bus_id: bus.id,
                    target_bus_id,
                });
            }
        }

        validate_bus_routing_acyclic(&self.buses)?;

        for (&bus_id, meta) in &self.group_bus_meta {
            let bus = self
                .buses
                .get(&bus_id)
                .ok_or(GroupBusTopologyError::DanglingGroupBusMeta(bus_id))?;
            if bus.kind != BusKind::Group {
                return Err(GroupBusTopologyError::NonGroupBusMeta(bus_id).into());
            }
            meta.validate(bus_id)?;
        }

        for (&key, track) in &self.tracks {
            if key != track.id {
                return Err(ModelError::TrackIdMismatch {
                    key,
                    track_id: track.id,
                });
            }
            max_id = max_id.max(track.id.get());
            for &node_id in track.patch.nodes.keys() {
                max_id = max_id.max(node_id.get());
            }
            for &edge_id in track.patch.edges.keys() {
                max_id = max_id.max(edge_id.get());
            }
            for (&send_id, send) in &track.sends {
                max_id = max_id.max(send_id.get());
                if !self.buses.contains_key(&send.target_bus) {
                    return Err(ModelError::DanglingSendTargetBus {
                        track_id: track.id,
                        send_id,
                        bus_id: send.target_bus,
                    });
                }
            }
            if let BusTarget::Bus(bus_id) = track.output_target
                && !self.buses.contains_key(&bus_id)
            {
                return Err(ModelError::DanglingTrackOutputBus {
                    track_id: track.id,
                    bus_id,
                });
            }
            for (&clip_id, clip) in &track.clips {
                max_id = max_id.max(clip_id.get());
                for &note_id in clip.notes.keys() {
                    max_id = max_id.max(note_id.get());
                }
            }
            for (&audio_clip_id, audio_clip) in &track.audio_clips {
                max_id = max_id.max(audio_clip_id.get());
                let asset = self.audio_assets.get(&audio_clip.asset_id).ok_or(
                    ModelError::DanglingAudioAsset {
                        track_id: track.id,
                        clip_id: audio_clip.id,
                        asset_id: audio_clip.asset_id,
                    },
                )?;
                audio_clip.validate(asset)?;
            }
            track.validate(registry)?;
        }

        if let Some(master_fx) = &self.master_fx {
            master_fx
                .validate(registry)
                .map_err(ModelError::MasterFxPatch)?;
            for &node_id in master_fx.nodes.keys() {
                max_id = max_id.max(node_id.get());
            }
            for &edge_id in master_fx.edges.keys() {
                max_id = max_id.max(edge_id.get());
            }
        }

        let mut enabled_targets: BTreeMap<&AutomationTarget, AutomationLaneId> = BTreeMap::new();
        for (&key, lane) in &self.automation_lanes {
            if key != lane.id {
                return Err(ModelError::AutomationLaneIdMismatch {
                    key,
                    lane_id: lane.id,
                });
            }
            max_id = max_id.max(lane.id.get());
            let (min_val, max_val) =
                self.resolve_automation_target_bounds(&lane.target, registry)?;
            if lane.enabled {
                if let Some(&first_lane_id) = enabled_targets.get(&lane.target) {
                    return Err(ModelError::DuplicateEnabledAutomationTarget {
                        first_lane_id,
                        second_lane_id: lane.id,
                    });
                }
                enabled_targets.insert(&lane.target, lane.id);
            }
            for (&point_key, point) in &lane.points {
                if point_key != point.id {
                    return Err(ModelError::AutomationPointIdMismatch {
                        lane_id: lane.id,
                        key: point_key,
                        point_id: point.id,
                    });
                }
                max_id = max_id.max(point.id.get());
                if !(min_val..=max_val).contains(&point.value.get()) {
                    return Err(ModelError::InvalidAutomationPointValue {
                        lane_id: lane.id,
                        point_id: point.id,
                        value: point.value,
                        min: FiniteF64::new(min_val)?,
                        max: FiniteF64::new(max_val)?,
                    });
                }
                if let AutomationCurve::Exponential { tension } = point.curve
                    && !(MIN_AUTOMATION_TENSION..=MAX_AUTOMATION_TENSION).contains(&tension.get())
                {
                    return Err(ModelError::InvalidAutomationTension {
                        lane_id: lane.id,
                        point_id: point.id,
                        tension,
                    });
                }
            }
        }

        for (&key, modulator) in &self.modulators {
            if key != modulator.id {
                return Err(ModelError::ModulatorIdMismatch {
                    key,
                    modulator_id: modulator.id,
                });
            }
            max_id = max_id.max(modulator.id.get());
            self.validate_modulator_source(modulator)?;
        }

        for (&key, route) in &self.modulation_routes {
            if key != route.id {
                return Err(ModelError::ModulationRouteIdMismatch {
                    key,
                    route_id: route.id,
                });
            }
            max_id = max_id.max(route.id.get());
            if !self.modulators.contains_key(&route.source_id) {
                return Err(ModelError::DanglingModulationSource {
                    route_id: route.id,
                    source_id: route.source_id,
                });
            }
            let _ = self.resolve_automation_target_bounds(&route.target, registry)?;
            if !(MIN_MODULATION_DEPTH..=MAX_MODULATION_DEPTH).contains(&route.depth.get()) {
                return Err(ModelError::InvalidModulationDepth {
                    route_id: route.id,
                    depth: route.depth,
                });
            }
        }

        if self.id_allocator.peek_next() <= max_id {
            return Err(ModelError::IdAllocatorOutOfSync {
                next_id: self.id_allocator.peek_next(),
                max_existing_id: max_id,
            });
        }

        Ok(())
    }
}
