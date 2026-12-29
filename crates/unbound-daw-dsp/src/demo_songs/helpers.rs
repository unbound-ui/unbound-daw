use std::collections::BTreeMap;

use unbound_daw_core::automation::{
    AutomationCurve, AutomationLane, AutomationPoint, AutomationTarget,
};
use unbound_daw_core::id::{
    AutomationLaneId, AutomationPointId, BusId, ClipId, NoteId, PatchEdgeId, PatchNodeId, SendId,
    TrackId,
};
use unbound_daw_core::model::{
    BusKind, BusSend, BusTarget, GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, MixerBus,
    Pan, Project, SendTap, Track,
};
use unbound_daw_core::patch::{
    FiniteF64, NodeKindId, NonEmptyString, ParamKey, ParamValue, PatchEdge, PatchGraph, PatchNode,
    PortName, PortRef,
};
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, PPQ, Tick, TickDuration, TimeSignature, Timebase,
};

use crate::{
    DspError, NODE_KIND_FX_COMPRESSOR, NODE_KIND_FX_PARAMETRIC_EQ, NODE_KIND_FX_SOFT_LIMITER,
    NODE_KIND_FX_STEREO_IMAGER, NODE_KIND_OUTPUT, PORT_AUDIO_IN, PORT_AUDIO_OUT,
};

pub const BAR_TICKS: u64 = PPQ * 4;
pub const HALF_BEAT: u64 = PPQ / 2;
pub const SIXTEENTH: u64 = PPQ / 4;

pub struct MasterChainSpec {
    pub low_freq_hz: f64,
    pub low_gain_db: f64,
    pub mid_freq_hz: f64,
    pub mid_gain_db: f64,
    pub high_freq_hz: f64,
    pub high_gain_db: f64,
    pub comp_threshold_db: f64,
    pub comp_ratio: f64,
    pub comp_attack_ms: f64,
    pub comp_release_ms: f64,
    pub comp_makeup_db: f64,
    pub mono_bass_hz: f64,
    pub stereo_width: f64,
    pub limiter_threshold_db: f64,
    pub limiter_drive_db: f64,
    pub limiter_output_gain_db: f64,
}

pub struct TrackSpec<'a> {
    pub name: &'a str,
    pub gain_db: f64,
    pub pan: f64,
    pub color_index: u8,
    pub output_target: BusTarget,
    pub sends: Vec<(BusId, f64)>,
    pub patch: PatchGraph,
    pub clip_name: &'a str,
    pub total_ticks: u64,
    pub notes: BTreeMap<NoteId, MidiNote>,
}

pub fn create_project(name: &str, bpm_milli: u32) -> Result<Project, DspError> {
    let timebase = Timebase::new(
        BpmMilli::new(bpm_milli)?,
        TimeSignature::new(4, BeatUnit::Quarter)?,
    );
    Ok(Project::new(NonEmptyString::new(name)?, timebase))
}

pub fn allocate_track(project: &mut Project) -> Result<TrackId, DspError> {
    project
        .id_allocator
        .allocate_track()
        .map_err(|e| DspError::Wav(e.to_string()))
}

pub fn allocate_bus(project: &mut Project) -> Result<BusId, DspError> {
    project
        .id_allocator
        .allocate_bus()
        .map_err(|e| DspError::Wav(e.to_string()))
}

pub fn allocate_send(project: &mut Project) -> Result<SendId, DspError> {
    project
        .id_allocator
        .allocate_send()
        .map_err(|e| DspError::Wav(e.to_string()))
}

pub fn allocate_node(project: &mut Project) -> Result<PatchNodeId, DspError> {
    project
        .id_allocator
        .allocate_patch_node()
        .map_err(|e| DspError::Wav(e.to_string()))
}

pub fn allocate_edge(project: &mut Project) -> Result<PatchEdgeId, DspError> {
    project
        .id_allocator
        .allocate_patch_edge()
        .map_err(|e| DspError::Wav(e.to_string()))
}

pub fn allocate_clip(project: &mut Project) -> Result<ClipId, DspError> {
    project
        .id_allocator
        .allocate_clip()
        .map_err(|e| DspError::Wav(e.to_string()))
}

pub fn allocate_note(project: &mut Project) -> Result<NoteId, DspError> {
    project
        .id_allocator
        .allocate_note()
        .map_err(|e| DspError::Wav(e.to_string()))
}

pub fn allocate_automation_lane(project: &mut Project) -> Result<AutomationLaneId, DspError> {
    project
        .id_allocator
        .allocate_automation_lane()
        .map_err(|e| DspError::Wav(e.to_string()))
}

pub fn allocate_automation_point(project: &mut Project) -> Result<AutomationPointId, DspError> {
    project
        .id_allocator
        .allocate_automation_point()
        .map_err(|e| DspError::Wav(e.to_string()))
}

pub fn make_node(
    id: PatchNodeId,
    kind: &str,
    params: BTreeMap<ParamKey, ParamValue>,
) -> Result<PatchNode, DspError> {
    Ok(PatchNode {
        id,
        kind: NodeKindId::new(kind)?,
        bypass: false,
        params,
        extra_fields: BTreeMap::new(),
    })
}

pub fn make_audio_edge(
    id: PatchEdgeId,
    from_node: PatchNodeId,
    to_node: PatchNodeId,
) -> Result<PatchEdge, DspError> {
    Ok(PatchEdge {
        id,
        from: PortRef {
            node_id: from_node,
            port: PortName::new(PORT_AUDIO_OUT)?,
        },
        to: PortRef {
            node_id: to_node,
            port: PortName::new(PORT_AUDIO_IN)?,
        },
        extra_fields: BTreeMap::new(),
    })
}

pub fn insert_float(
    params: &mut BTreeMap<ParamKey, ParamValue>,
    key: &str,
    value: f64,
) -> Result<(), DspError> {
    params.insert(
        ParamKey::new(key)?,
        ParamValue::Float(FiniteF64::new(value)?),
    );
    Ok(())
}

pub fn insert_enum(
    params: &mut BTreeMap<ParamKey, ParamValue>,
    key: &str,
    value: &str,
) -> Result<(), DspError> {
    params.insert(
        ParamKey::new(key)?,
        ParamValue::Enum(NonEmptyString::new(value)?),
    );
    Ok(())
}

pub fn insert_bool(
    params: &mut BTreeMap<ParamKey, ParamValue>,
    key: &str,
    value: bool,
) -> Result<(), DspError> {
    params.insert(ParamKey::new(key)?, ParamValue::Bool(value));
    Ok(())
}

pub fn float_params(entries: &[(&str, f64)]) -> Result<BTreeMap<ParamKey, ParamValue>, DspError> {
    let mut params = BTreeMap::new();
    for &(key, value) in entries {
        insert_float(&mut params, key, value)?;
    }
    Ok(params)
}

pub fn build_linear_chain(
    project: &mut Project,
    stages: Vec<(&str, BTreeMap<ParamKey, ParamValue>)>,
) -> Result<(PatchGraph, Vec<PatchNodeId>), DspError> {
    let out_id = allocate_node(project)?;
    let mut graph = PatchGraph::new(make_node(out_id, NODE_KIND_OUTPUT, BTreeMap::new())?);
    let mut node_ids = Vec::with_capacity(stages.len());

    for (kind, params) in stages {
        let node_id = allocate_node(project)?;
        graph
            .nodes
            .insert(node_id, make_node(node_id, kind, params)?);
        node_ids.push(node_id);
    }

    for pair in node_ids.windows(2) {
        let edge_id = allocate_edge(project)?;
        graph
            .edges
            .insert(edge_id, make_audio_edge(edge_id, pair[0], pair[1])?);
    }

    if let Some(&last_id) = node_ids.last() {
        let edge_id = allocate_edge(project)?;
        graph
            .edges
            .insert(edge_id, make_audio_edge(edge_id, last_id, out_id)?);
    }

    Ok((graph, node_ids))
}

pub fn add_bus(
    project: &mut Project,
    name: &str,
    kind: BusKind,
    gain_db: f64,
    pan: f64,
    stages: Vec<(&str, BTreeMap<ParamKey, ParamValue>)>,
) -> Result<(BusId, Vec<PatchNodeId>), DspError> {
    let bus_id = allocate_bus(project)?;
    let (fx_chain, node_ids) = build_linear_chain(project, stages)?;
    project.buses.insert(
        bus_id,
        MixerBus {
            id: bus_id,
            name: NonEmptyString::new(name)?,
            kind,
            mute: false,
            solo: false,
            gain_db: GainDb::new(gain_db)?,
            pan: Pan::new(pan)?,
            output_target: BusTarget::Master,
            fx_chain,
            extra_fields: BTreeMap::new(),
        },
    );
    Ok((bus_id, node_ids))
}

pub fn add_track(
    project: &mut Project,
    spec: TrackSpec<'_>,
) -> Result<(TrackId, Vec<SendId>), DspError> {
    let track_id = allocate_track(project)?;
    let mut sends = BTreeMap::new();
    let mut send_ids = Vec::with_capacity(spec.sends.len());

    for (target_bus, send_gain_db) in spec.sends {
        let send_id = allocate_send(project)?;
        sends.insert(
            send_id,
            BusSend {
                id: send_id,
                target_bus,
                gain_db: GainDb::new(send_gain_db)?,
                tap: SendTap::PostFader,
                enabled: true,
                extra_fields: BTreeMap::new(),
            },
        );
        send_ids.push(send_id);
    }

    let clip_id = allocate_clip(project)?;
    let mut clips = BTreeMap::new();
    clips.insert(
        clip_id,
        MidiClip {
            id: clip_id,
            name: NonEmptyString::new(spec.clip_name)?,
            start: Tick::ZERO,
            duration: TickDuration::new(spec.total_ticks)?,
            notes: spec.notes,
            extra_fields: BTreeMap::new(),
        },
    );

    project.tracks.insert(
        track_id,
        Track {
            id: track_id,
            name: NonEmptyString::new(spec.name)?,
            mute: false,
            solo: false,
            gain_db: GainDb::new(spec.gain_db)?,
            pan: Pan::new(spec.pan)?,
            color_index: spec.color_index,
            output_target: spec.output_target,
            sends,
            record_arm: Default::default(),
            patch: spec.patch,
            clips,
            audio_clips: BTreeMap::new(),
            freeze_state: Default::default(),
            extra_fields: BTreeMap::new(),
        },
    );

    Ok((track_id, send_ids))
}

pub fn push_note(
    project: &mut Project,
    notes: &mut BTreeMap<NoteId, MidiNote>,
    start_offset: u64,
    duration: u64,
    pitch: u8,
    velocity: u8,
) -> Result<(), DspError> {
    let note_id = allocate_note(project)?;
    notes.insert(
        note_id,
        MidiNote {
            id: note_id,
            start_offset: Tick::new(start_offset),
            duration: TickDuration::new(duration.max(1))?,
            pitch: MidiPitch::new(pitch)?,
            velocity: MidiVelocity::new(velocity.clamp(1, 127))?,
            extra_fields: BTreeMap::new(),
        },
    );
    Ok(())
}

pub fn push_chord(
    project: &mut Project,
    notes: &mut BTreeMap<NoteId, MidiNote>,
    start_offset: u64,
    duration: u64,
    pitches: &[u8],
    velocity: u8,
) -> Result<(), DspError> {
    for &pitch in pitches {
        push_note(project, notes, start_offset, duration, pitch, velocity)?;
    }
    Ok(())
}

pub fn add_automation_lane(
    project: &mut Project,
    target: AutomationTarget,
    keyframes: &[(u64, f64, AutomationCurve)],
) -> Result<AutomationLaneId, DspError> {
    let lane_id = allocate_automation_lane(project)?;
    let mut points = BTreeMap::new();
    for &(tick, value, curve) in keyframes {
        let point_id = allocate_automation_point(project)?;
        points.insert(
            point_id,
            AutomationPoint {
                id: point_id,
                tick: Tick::new(tick),
                value: FiniteF64::new(value)?,
                curve,
                extra_fields: BTreeMap::new(),
            },
        );
    }
    project.automation_lanes.insert(
        lane_id,
        AutomationLane {
            id: lane_id,
            target,
            enabled: true,
            points,
            extra_fields: BTreeMap::new(),
        },
    );
    Ok(lane_id)
}

pub fn build_master_fx_chain(
    project: &mut Project,
    spec: &MasterChainSpec,
) -> Result<PatchGraph, DspError> {
    let eq_params = float_params(&[
        ("low_freq_hz", spec.low_freq_hz),
        ("low_gain_db", spec.low_gain_db),
        ("mid_freq_hz", spec.mid_freq_hz),
        ("mid_gain_db", spec.mid_gain_db),
        ("mid_q", 1.1),
        ("high_freq_hz", spec.high_freq_hz),
        ("high_gain_db", spec.high_gain_db),
        ("output_gain_db", 0.0),
        ("mix", 1.0),
    ])?;

    let comp_params = float_params(&[
        ("threshold_db", spec.comp_threshold_db),
        ("ratio", spec.comp_ratio),
        ("knee_db", 4.0),
        ("attack_ms", spec.comp_attack_ms),
        ("release_ms", spec.comp_release_ms),
        ("makeup_gain_db", spec.comp_makeup_db),
        ("mix", 1.0),
    ])?;

    let imager_params = float_params(&[
        ("mono_bass_hz", spec.mono_bass_hz),
        ("width", spec.stereo_width),
        ("balance", 0.0),
        ("output_gain_db", 0.0),
    ])?;

    let lim_params = float_params(&[
        ("threshold_db", spec.limiter_threshold_db),
        ("drive_db", spec.limiter_drive_db),
        ("output_gain_db", spec.limiter_output_gain_db),
    ])?;

    let (graph, _) = build_linear_chain(
        project,
        vec![
            (NODE_KIND_FX_PARAMETRIC_EQ, eq_params),
            (NODE_KIND_FX_COMPRESSOR, comp_params),
            (NODE_KIND_FX_STEREO_IMAGER, imager_params),
            (NODE_KIND_FX_SOFT_LIMITER, lim_params),
        ],
    )?;
    Ok(graph)
}
