use thiserror::Error;

use crate::group_bus::GroupBusTopologyError;
use crate::id::{
    AudioAssetId, AudioClipId, AutomationLaneId, AutomationPointId, BusId, ClipId,
    ModulationRouteId, ModulatorId, NoteId, SendId, TrackId,
};
use crate::patch::{FiniteF64, PatchError, ValueError};
use crate::tempo_map::TempoMapError;
use crate::timebase::{Tick, TimebaseError};

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ModelError {
    #[error("midi pitch {0} is out of allowed range 0..=127")]
    InvalidMidiPitch(u8),
    #[error("midi velocity {0} is out of allowed range 1..=127")]
    InvalidMidiVelocity(u8),
    #[error("track gain_db {} is out of allowed range -96.0..=12.0", .0.get())]
    InvalidGainDb(FiniteF64),
    #[error("track pan {} is out of allowed range -1.0..=1.0", .0.get())]
    InvalidPan(FiniteF64),
    #[error("track color_index {0} is out of allowed range 0..=11")]
    InvalidTrackColorIndex(u8),
    #[error("invalid loop region: start {} must be strictly less than end {}", start.get(), end.get())]
    InvalidLoopRegion { start: Tick, end: Tick },
    #[error(transparent)]
    Value(#[from] ValueError),
    #[error(transparent)]
    Timebase(#[from] TimebaseError),
    #[error(transparent)]
    TempoMap(#[from] TempoMapError),
    #[error(transparent)]
    GroupBus(#[from] GroupBusTopologyError),
    #[error("track {} patch error: {source}", track_id.get())]
    Patch {
        track_id: TrackId,
        #[source]
        source: PatchError,
    },
    #[error("bus {} fx_chain patch error: {source}", bus_id.get())]
    BusPatch {
        bus_id: BusId,
        #[source]
        source: PatchError,
    },
    #[error("master_fx patch error: {0}")]
    MasterFxPatch(#[source] PatchError),
    #[error("track map key {} does not match track id {}", key.get(), track_id.get())]
    TrackIdMismatch { key: TrackId, track_id: TrackId },
    #[error("clip map key {} does not match clip id {}", key.get(), clip_id.get())]
    ClipIdMismatch { key: ClipId, clip_id: ClipId },
    #[error("note map key {} does not match note id {}", key.get(), note_id.get())]
    NoteIdMismatch { key: NoteId, note_id: NoteId },
    #[error("bus map key {} does not match bus id {}", key.get(), bus_id.get())]
    BusIdMismatch { key: BusId, bus_id: BusId },
    #[error("send map key {} does not match send id {} on track {}", key.get(), send_id.get(), track_id.get())]
    SendIdMismatch {
        track_id: TrackId,
        key: SendId,
        send_id: SendId,
    },
    #[error("track {} references missing output bus {}", track_id.get(), bus_id.get())]
    DanglingTrackOutputBus { track_id: TrackId, bus_id: BusId },
    #[error("send {} on track {} references missing target bus {}", send_id.get(), track_id.get(), bus_id.get())]
    DanglingSendTargetBus {
        track_id: TrackId,
        send_id: SendId,
        bus_id: BusId,
    },
    #[error("bus {} references missing output bus {}", bus_id.get(), target_bus_id.get())]
    DanglingBusOutputBus { bus_id: BusId, target_bus_id: BusId },
    #[error("mixer bus routing graph contains a cycle")]
    BusRoutingCycle,
    #[error("track {} has overlapping clips {} and {}", track_id.get(), first_clip.get(), second_clip.get())]
    OverlappingClips {
        track_id: TrackId,
        first_clip: ClipId,
        second_clip: ClipId,
    },
    #[error("note {} exceeds clip {} duration", note_id.get(), clip_id.get())]
    NoteOutOfClipBounds { clip_id: ClipId, note_id: NoteId },
    #[error(
        "id allocator next_id {next_id} is not strictly greater than max existing id {max_existing_id}"
    )]
    IdAllocatorOutOfSync { next_id: u64, max_existing_id: u64 },
    #[error("automation lane map key {} does not match lane id {}", key.get(), lane_id.get())]
    AutomationLaneIdMismatch {
        key: AutomationLaneId,
        lane_id: AutomationLaneId,
    },
    #[error("automation point map key {} does not match point id {} in lane {}", key.get(), point_id.get(), lane_id.get())]
    AutomationPointIdMismatch {
        lane_id: AutomationLaneId,
        key: AutomationPointId,
        point_id: AutomationPointId,
    },
    #[error("duplicate enabled automation lane for the same target: {} and {}", first_lane_id.get(), second_lane_id.get())]
    DuplicateEnabledAutomationTarget {
        first_lane_id: AutomationLaneId,
        second_lane_id: AutomationLaneId,
    },
    #[error("invalid automation target: {reason}")]
    InvalidAutomationTarget { reason: String },
    #[error("automation point {} in lane {} has value {} outside allowed range {}..={}", point_id.get(), lane_id.get(), value.get(), min.get(), max.get())]
    InvalidAutomationPointValue {
        lane_id: AutomationLaneId,
        point_id: AutomationPointId,
        value: FiniteF64,
        min: FiniteF64,
        max: FiniteF64,
    },
    #[error("automation point {} in lane {} has tension {} outside allowed range -1.0..=1.0", point_id.get(), lane_id.get(), tension.get())]
    InvalidAutomationTension {
        lane_id: AutomationLaneId,
        point_id: AutomationPointId,
        tension: FiniteF64,
    },
    #[error("modulator map key {} does not match modulator id {}", key.get(), modulator_id.get())]
    ModulatorIdMismatch {
        key: ModulatorId,
        modulator_id: ModulatorId,
    },
    #[error("modulator {} has invalid source configuration: {reason}", modulator_id.get())]
    InvalidModulatorSource {
        modulator_id: ModulatorId,
        reason: String,
    },
    #[error("modulation route map key {} does not match route id {}", key.get(), route_id.get())]
    ModulationRouteIdMismatch {
        key: ModulationRouteId,
        route_id: ModulationRouteId,
    },
    #[error("modulation route {} references missing modulator {}", route_id.get(), source_id.get())]
    DanglingModulationSource {
        route_id: ModulationRouteId,
        source_id: ModulatorId,
    },
    #[error("modulation route {} has depth {} outside allowed range -1.0..=1.0", route_id.get(), depth.get())]
    InvalidModulationDepth {
        route_id: ModulationRouteId,
        depth: FiniteF64,
    },
    #[error("midi input channel {0} is out of allowed range 0..=15")]
    InvalidInputMidiChannel(u8),
    #[error("audio asset map key {} does not match asset id {}", key.get(), asset_id.get())]
    AudioAssetIdMismatch {
        key: AudioAssetId,
        asset_id: AudioAssetId,
    },
    #[error("audio clip map key {} does not match clip id {} on track {}", key.get(), clip_id.get(), track_id.get())]
    AudioClipIdMismatch {
        track_id: TrackId,
        key: AudioClipId,
        clip_id: AudioClipId,
    },
    #[error("audio clip {} on track {} references missing audio asset {}", clip_id.get(), track_id.get(), asset_id.get())]
    DanglingAudioAsset {
        track_id: TrackId,
        clip_id: AudioClipId,
        asset_id: AudioAssetId,
    },
    #[error("track {} has overlapping audio clips {} and {}", track_id.get(), first_clip.get(), second_clip.get())]
    OverlappingAudioClips {
        track_id: TrackId,
        first_clip: AudioClipId,
        second_clip: AudioClipId,
    },
    #[error("audio asset {} has invalid metadata: {reason}", asset_id.get())]
    InvalidAudioAssetMeta {
        asset_id: AudioAssetId,
        reason: String,
    },
    #[error("audio clip {} source_offset_frames {source_offset_frames} out of bounds for asset {} frame_count {asset_frame_count}", clip_id.get(), asset_id.get())]
    AudioClipSourceOffsetOutOfBounds {
        clip_id: AudioClipId,
        asset_id: AudioAssetId,
        source_offset_frames: u64,
        asset_frame_count: u64,
    },
    #[error("audio clip {} fades ({fade_in_ticks} + {fade_out_ticks}) exceed duration {duration_ticks}", clip_id.get())]
    InvalidAudioClipFades {
        clip_id: AudioClipId,
        fade_in_ticks: u64,
        fade_out_ticks: u64,
        duration_ticks: u64,
    },
}
