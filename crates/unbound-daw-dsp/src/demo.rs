use std::collections::BTreeMap;
use std::sync::Arc;

use unbound_daw_core::id::{ClipId, NoteId};
use unbound_daw_core::model::{
    GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, Pan, Project, Track,
};
use unbound_daw_core::patch::{
    FiniteF64, NodeKindId, NonEmptyString, ParamKey, ParamValue, PatchEdge, PatchGraph, PatchNode,
    PortName, PortRef,
};
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, PPQ, Tick, TickDuration, TimeSignature, Timebase,
};

use crate::{
    DspError, DspNodeRegistry, NODE_KIND_DRUM_KIT, NODE_KIND_FX_SOFT_LIMITER,
    NODE_KIND_FX_SVF_FILTER, NODE_KIND_OUTPUT, NODE_KIND_SYNTH_BASS, NODE_KIND_SYNTH_POLY,
    PORT_AUDIO_IN, PORT_AUDIO_OUT,
};

pub const DEMO_BARS: u64 = 4;
pub const DEMO_TOTAL_TICKS: u64 = PPQ * 4 * DEMO_BARS;

pub fn build_demo_project() -> Result<Arc<Project>, DspError> {
    let timebase = Timebase::new(
        BpmMilli::new(120_000)?,
        TimeSignature::new(4, BeatUnit::Quarter)?,
    );
    let mut project = Project::new(NonEmptyString::new("Unbound DAW Builtin Demo")?, timebase);

    add_drum_track(&mut project)?;
    add_bass_track(&mut project)?;
    add_poly_track(&mut project)?;

    let registry = DspNodeRegistry::new();
    project.validate(&registry)?;
    Ok(Arc::new(project))
}

fn add_drum_track(project: &mut Project) -> Result<(), DspError> {
    let track_id = allocate_track(project)?;
    let drum_id = allocate_node(project)?;
    let out_id = allocate_node(project)?;
    let edge_id = allocate_edge(project)?;

    let mut drum_params = BTreeMap::new();
    drum_params.insert(
        ParamKey::new("kick_decay_ms")?,
        ParamValue::Float(FiniteF64::new(220.0)?),
    );
    drum_params.insert(
        ParamKey::new("snare_tone")?,
        ParamValue::Float(FiniteF64::new(0.7)?),
    );
    drum_params.insert(
        ParamKey::new("hat_decay_ms")?,
        ParamValue::Float(FiniteF64::new(160.0)?),
    );
    drum_params.insert(
        ParamKey::new("gain")?,
        ParamValue::Float(FiniteF64::new(0.95)?),
    );

    let mut graph = PatchGraph::new(PatchNode {
        id: out_id,
        kind: NodeKindId::new(NODE_KIND_OUTPUT)?,
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    });
    graph.nodes.insert(
        drum_id,
        PatchNode {
            id: drum_id,
            kind: NodeKindId::new(NODE_KIND_DRUM_KIT)?,
            bypass: false,
            params: drum_params,
            extra_fields: BTreeMap::new(),
        },
    );
    graph.edges.insert(
        edge_id,
        PatchEdge {
            id: edge_id,
            from: PortRef {
                node_id: drum_id,
                port: PortName::new(PORT_AUDIO_OUT)?,
            },
            to: PortRef {
                node_id: out_id,
                port: PortName::new(PORT_AUDIO_IN)?,
            },
            extra_fields: BTreeMap::new(),
        },
    );

    let mut notes = BTreeMap::new();
    let step = PPQ / 4;
    for bar in 0..DEMO_BARS {
        let bar_start = bar * PPQ * 4;
        for beat in 0..4 {
            let beat_tick = bar_start + beat * PPQ;
            push_note(project, &mut notes, beat_tick, step, 36, 118)?;
            if beat == 1 || beat == 3 {
                push_note(project, &mut notes, beat_tick, step, 38, 110)?;
                push_note(project, &mut notes, beat_tick, step, 39, 86)?;
            }
        }
        for eighth in 0..8 {
            let tick = bar_start + eighth * (PPQ / 2);
            let pitch = if eighth == 7 { 46 } else { 42 };
            let vel = if eighth % 2 == 0 { 92 } else { 74 };
            push_note(project, &mut notes, tick, step, pitch, vel)?;
        }
    }

    let clip_id = allocate_clip(project)?;
    let mut clips: BTreeMap<ClipId, MidiClip> = BTreeMap::new();
    clips.insert(
        clip_id,
        MidiClip {
            id: clip_id,
            name: NonEmptyString::new("Drum Groove")?,
            start: Tick::ZERO,
            duration: TickDuration::new(DEMO_TOTAL_TICKS)?,
            notes,
            extra_fields: BTreeMap::new(),
        },
    );

    project.tracks.insert(
        track_id,
        Track {
            id: track_id,
            name: NonEmptyString::new("Drums")?,
            mute: false,
            solo: false,
            gain_db: GainDb::new(-4.0)?,
            pan: Pan::new(0.0)?,
            color_index: 0,
            output_target: unbound_daw_core::model::BusTarget::Master,
            sends: std::collections::BTreeMap::new(),
            patch: graph,
            clips,
            extra_fields: BTreeMap::new(),
        },
    );
    Ok(())
}

fn add_bass_track(project: &mut Project) -> Result<(), DspError> {
    let track_id = allocate_track(project)?;
    let bass_id = allocate_node(project)?;
    let lim_id = allocate_node(project)?;
    let out_id = allocate_node(project)?;
    let edge_a = allocate_edge(project)?;
    let edge_b = allocate_edge(project)?;

    let mut bass_params = BTreeMap::new();
    bass_params.insert(
        ParamKey::new("sub_mix")?,
        ParamValue::Float(FiniteF64::new(0.6)?),
    );
    bass_params.insert(
        ParamKey::new("cutoff_hz")?,
        ParamValue::Float(FiniteF64::new(280.0)?),
    );
    bass_params.insert(
        ParamKey::new("resonance")?,
        ParamValue::Float(FiniteF64::new(1.8)?),
    );
    bass_params.insert(
        ParamKey::new("env_amount_hz")?,
        ParamValue::Float(FiniteF64::new(1_200.0)?),
    );
    bass_params.insert(
        ParamKey::new("decay_ms")?,
        ParamValue::Float(FiniteF64::new(240.0)?),
    );
    bass_params.insert(
        ParamKey::new("drive")?,
        ParamValue::Float(FiniteF64::new(2.0)?),
    );
    bass_params.insert(
        ParamKey::new("gain")?,
        ParamValue::Float(FiniteF64::new(0.85)?),
    );

    let mut lim_params = BTreeMap::new();
    lim_params.insert(
        ParamKey::new("threshold_db")?,
        ParamValue::Float(FiniteF64::new(-3.0)?),
    );

    let mut graph = PatchGraph::new(PatchNode {
        id: out_id,
        kind: NodeKindId::new(NODE_KIND_OUTPUT)?,
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    });
    graph.nodes.insert(
        bass_id,
        PatchNode {
            id: bass_id,
            kind: NodeKindId::new(NODE_KIND_SYNTH_BASS)?,
            bypass: false,
            params: bass_params,
            extra_fields: BTreeMap::new(),
        },
    );
    graph.nodes.insert(
        lim_id,
        PatchNode {
            id: lim_id,
            kind: NodeKindId::new(NODE_KIND_FX_SOFT_LIMITER)?,
            bypass: false,
            params: lim_params,
            extra_fields: BTreeMap::new(),
        },
    );
    graph.edges.insert(
        edge_a,
        PatchEdge {
            id: edge_a,
            from: PortRef {
                node_id: bass_id,
                port: PortName::new(PORT_AUDIO_OUT)?,
            },
            to: PortRef {
                node_id: lim_id,
                port: PortName::new(PORT_AUDIO_IN)?,
            },
            extra_fields: BTreeMap::new(),
        },
    );
    graph.edges.insert(
        edge_b,
        PatchEdge {
            id: edge_b,
            from: PortRef {
                node_id: lim_id,
                port: PortName::new(PORT_AUDIO_OUT)?,
            },
            to: PortRef {
                node_id: out_id,
                port: PortName::new(PORT_AUDIO_IN)?,
            },
            extra_fields: BTreeMap::new(),
        },
    );

    let bass_roots: [u8; 4] = [36, 33, 29, 31];
    let mut notes = BTreeMap::new();
    for (bar_idx, &root) in bass_roots.iter().enumerate() {
        let bar_start = (bar_idx as u64) * PPQ * 4;
        push_note(project, &mut notes, bar_start, PPQ + PPQ / 2, root, 108)?;
        push_note(
            project,
            &mut notes,
            bar_start + PPQ * 2,
            PPQ - 60,
            root + 12,
            96,
        )?;
        push_note(
            project,
            &mut notes,
            bar_start + PPQ * 3,
            PPQ - 60,
            root + 7,
            102,
        )?;
    }

    let clip_id = allocate_clip(project)?;
    let mut clips = BTreeMap::new();
    clips.insert(
        clip_id,
        MidiClip {
            id: clip_id,
            name: NonEmptyString::new("Bass Line")?,
            start: Tick::ZERO,
            duration: TickDuration::new(DEMO_TOTAL_TICKS)?,
            notes,
            extra_fields: BTreeMap::new(),
        },
    );

    project.tracks.insert(
        track_id,
        Track {
            id: track_id,
            name: NonEmptyString::new("Bass")?,
            mute: false,
            solo: false,
            gain_db: GainDb::new(-5.0)?,
            pan: Pan::new(-0.08)?,
            color_index: 0,
            output_target: unbound_daw_core::model::BusTarget::Master,
            sends: std::collections::BTreeMap::new(),
            patch: graph,
            clips,
            extra_fields: BTreeMap::new(),
        },
    );
    Ok(())
}

fn add_poly_track(project: &mut Project) -> Result<(), DspError> {
    let track_id = allocate_track(project)?;
    let poly_id = allocate_node(project)?;
    let svf_id = allocate_node(project)?;
    let out_id = allocate_node(project)?;
    let edge_a = allocate_edge(project)?;
    let edge_b = allocate_edge(project)?;

    let mut poly_params = BTreeMap::new();
    poly_params.insert(
        ParamKey::new("waveform")?,
        ParamValue::Enum(NonEmptyString::new("saw")?),
    );
    poly_params.insert(
        ParamKey::new("attack_ms")?,
        ParamValue::Float(FiniteF64::new(12.0)?),
    );
    poly_params.insert(
        ParamKey::new("decay_ms")?,
        ParamValue::Float(FiniteF64::new(260.0)?),
    );
    poly_params.insert(
        ParamKey::new("sustain")?,
        ParamValue::Float(FiniteF64::new(0.6)?),
    );
    poly_params.insert(
        ParamKey::new("release_ms")?,
        ParamValue::Float(FiniteF64::new(220.0)?),
    );
    poly_params.insert(
        ParamKey::new("detune_cents")?,
        ParamValue::Float(FiniteF64::new(10.0)?),
    );
    poly_params.insert(
        ParamKey::new("gain")?,
        ParamValue::Float(FiniteF64::new(0.9)?),
    );

    let mut svf_params = BTreeMap::new();
    svf_params.insert(
        ParamKey::new("mode")?,
        ParamValue::Enum(NonEmptyString::new("lowpass")?),
    );
    svf_params.insert(
        ParamKey::new("cutoff_hz")?,
        ParamValue::Float(FiniteF64::new(5_200.0)?),
    );
    svf_params.insert(ParamKey::new("q")?, ParamValue::Float(FiniteF64::new(1.1)?));
    svf_params.insert(
        ParamKey::new("mix")?,
        ParamValue::Float(FiniteF64::new(1.0)?),
    );

    let mut graph = PatchGraph::new(PatchNode {
        id: out_id,
        kind: NodeKindId::new(NODE_KIND_OUTPUT)?,
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    });
    graph.nodes.insert(
        poly_id,
        PatchNode {
            id: poly_id,
            kind: NodeKindId::new(NODE_KIND_SYNTH_POLY)?,
            bypass: false,
            params: poly_params,
            extra_fields: BTreeMap::new(),
        },
    );
    graph.nodes.insert(
        svf_id,
        PatchNode {
            id: svf_id,
            kind: NodeKindId::new(NODE_KIND_FX_SVF_FILTER)?,
            bypass: false,
            params: svf_params,
            extra_fields: BTreeMap::new(),
        },
    );
    graph.edges.insert(
        edge_a,
        PatchEdge {
            id: edge_a,
            from: PortRef {
                node_id: poly_id,
                port: PortName::new(PORT_AUDIO_OUT)?,
            },
            to: PortRef {
                node_id: svf_id,
                port: PortName::new(PORT_AUDIO_IN)?,
            },
            extra_fields: BTreeMap::new(),
        },
    );
    graph.edges.insert(
        edge_b,
        PatchEdge {
            id: edge_b,
            from: PortRef {
                node_id: svf_id,
                port: PortName::new(PORT_AUDIO_OUT)?,
            },
            to: PortRef {
                node_id: out_id,
                port: PortName::new(PORT_AUDIO_IN)?,
            },
            extra_fields: BTreeMap::new(),
        },
    );

    let chords: [[u8; 4]; 4] = [
        [60, 64, 67, 71],
        [57, 60, 64, 69],
        [53, 57, 60, 64],
        [55, 59, 62, 67],
    ];
    let mut notes = BTreeMap::new();
    for (bar_idx, chord) in chords.iter().enumerate() {
        let bar_start = (bar_idx as u64) * PPQ * 4;
        for &pitch in chord {
            push_note(project, &mut notes, bar_start, PPQ * 3 + PPQ / 2, pitch, 88)?;
        }
        push_note(
            project,
            &mut notes,
            bar_start + PPQ * 2,
            PPQ / 2,
            chord[3] + 12,
            96,
        )?;
        push_note(
            project,
            &mut notes,
            bar_start + PPQ * 3,
            PPQ / 2,
            chord[2] + 12,
            92,
        )?;
    }

    let clip_id = allocate_clip(project)?;
    let mut clips = BTreeMap::new();
    clips.insert(
        clip_id,
        MidiClip {
            id: clip_id,
            name: NonEmptyString::new("Poly Chords")?,
            start: Tick::ZERO,
            duration: TickDuration::new(DEMO_TOTAL_TICKS)?,
            notes,
            extra_fields: BTreeMap::new(),
        },
    );

    project.tracks.insert(
        track_id,
        Track {
            id: track_id,
            name: NonEmptyString::new("Poly Synth")?,
            mute: false,
            solo: false,
            gain_db: GainDb::new(-6.0)?,
            pan: Pan::new(0.12)?,
            color_index: 0,
            output_target: unbound_daw_core::model::BusTarget::Master,
            sends: std::collections::BTreeMap::new(),
            patch: graph,
            clips,
            extra_fields: BTreeMap::new(),
        },
    );
    Ok(())
}

fn push_note(
    project: &mut Project,
    notes: &mut BTreeMap<NoteId, MidiNote>,
    start_offset: u64,
    duration: u64,
    pitch: u8,
    velocity: u8,
) -> Result<(), DspError> {
    let note_id = project
        .id_allocator
        .allocate_note()
        .map_err(|e| DspError::Wav(e.to_string()))?;
    notes.insert(
        note_id,
        MidiNote {
            id: note_id,
            start_offset: Tick::new(start_offset),
            duration: TickDuration::new(duration)?,
            pitch: MidiPitch::new(pitch)?,
            velocity: MidiVelocity::new(velocity)?,
            extra_fields: BTreeMap::new(),
        },
    );
    Ok(())
}

fn allocate_track(project: &mut Project) -> Result<unbound_daw_core::id::TrackId, DspError> {
    project
        .id_allocator
        .allocate_track()
        .map_err(|e| DspError::Wav(e.to_string()))
}

fn allocate_node(project: &mut Project) -> Result<unbound_daw_core::id::PatchNodeId, DspError> {
    project
        .id_allocator
        .allocate_patch_node()
        .map_err(|e| DspError::Wav(e.to_string()))
}

fn allocate_edge(project: &mut Project) -> Result<unbound_daw_core::id::PatchEdgeId, DspError> {
    project
        .id_allocator
        .allocate_patch_edge()
        .map_err(|e| DspError::Wav(e.to_string()))
}

fn allocate_clip(project: &mut Project) -> Result<ClipId, DspError> {
    project
        .id_allocator
        .allocate_clip()
        .map_err(|e| DspError::Wav(e.to_string()))
}
