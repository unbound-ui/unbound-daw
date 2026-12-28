use std::collections::BTreeMap;

use unbound_daw_core::id::BusId;
use unbound_daw_core::model::{BusSend, BusTarget, GainDb, MidiClip, Pan, Project, SendTap, Track};
use unbound_daw_core::patch::{FiniteF64, NonEmptyString, ParamKey, ParamValue, PatchGraph};
use unbound_daw_core::timebase::{PPQ, Tick, TickDuration};

use crate::{DspError, NODE_KIND_OUTPUT, NODE_KIND_SYNTH_PAD, NODE_KIND_SYNTH_PLUCK};

use super::{
    DEMO_BARS, DEMO_TOTAL_TICKS, allocate_clip, allocate_edge, allocate_node, allocate_send,
    allocate_track, make_audio_edge, make_node, push_note,
};

pub(super) fn add_pad_track(
    project: &mut Project,
    group_bus: BusId,
    reverb_bus: BusId,
) -> Result<(), DspError> {
    let track_id = allocate_track(project)?;
    let pad_id = allocate_node(project)?;
    let out_id = allocate_node(project)?;
    let edge_a = allocate_edge(project)?;

    let mut pad_params = BTreeMap::new();
    pad_params.insert(
        ParamKey::new("waveform")?,
        ParamValue::Enum(NonEmptyString::new("saw")?),
    );
    pad_params.insert(
        ParamKey::new("attack_ms")?,
        ParamValue::Float(FiniteF64::new(180.0)?),
    );
    pad_params.insert(
        ParamKey::new("release_ms")?,
        ParamValue::Float(FiniteF64::new(500.0)?),
    );
    pad_params.insert(
        ParamKey::new("cutoff_hz")?,
        ParamValue::Float(FiniteF64::new(2_100.0)?),
    );
    pad_params.insert(
        ParamKey::new("gain")?,
        ParamValue::Float(FiniteF64::new(0.85)?),
    );

    let mut graph = PatchGraph::new(make_node(out_id, NODE_KIND_OUTPUT, BTreeMap::new())?);
    graph
        .nodes
        .insert(pad_id, make_node(pad_id, NODE_KIND_SYNTH_PAD, pad_params)?);
    graph
        .edges
        .insert(edge_a, make_audio_edge(edge_a, pad_id, out_id)?);

    let chords: [[u8; 3]; 4] = [[60, 64, 67], [57, 60, 64], [53, 57, 60], [55, 59, 62]];
    let mut notes = BTreeMap::new();
    for (bar_idx, chord) in chords.iter().enumerate() {
        let bar_start = (bar_idx as u64) * PPQ * 4;
        for &pitch in chord {
            push_note(project, &mut notes, bar_start, PPQ * 3 + PPQ / 2, pitch, 84)?;
        }
    }

    let send_rev = allocate_send(project)?;
    let mut sends = BTreeMap::new();
    sends.insert(
        send_rev,
        BusSend {
            id: send_rev,
            target_bus: reverb_bus,
            gain_db: GainDb::new(-9.0)?,
            tap: SendTap::PostFader,
            enabled: true,
            extra_fields: BTreeMap::new(),
        },
    );

    let clip_id = allocate_clip(project)?;
    let mut clips = BTreeMap::new();
    clips.insert(
        clip_id,
        MidiClip {
            id: clip_id,
            name: NonEmptyString::new("Pad Chords")?,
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
            name: NonEmptyString::new("Pad")?,
            mute: false,
            solo: false,
            gain_db: GainDb::new(-9.0)?,
            pan: Pan::new(-0.12)?,
            color_index: 3,
            output_target: BusTarget::Bus(group_bus),
            sends,
            record_arm: Default::default(),
            patch: graph,
            clips,
            audio_clips: BTreeMap::new(),
            freeze_state: Default::default(),
            extra_fields: BTreeMap::new(),
        },
    );
    Ok(())
}

pub(super) fn add_pluck_track(
    project: &mut Project,
    group_bus: BusId,
    delay_bus: BusId,
) -> Result<(), DspError> {
    let track_id = allocate_track(project)?;
    let pluck_id = allocate_node(project)?;
    let out_id = allocate_node(project)?;
    let edge_a = allocate_edge(project)?;

    let mut pluck_params = BTreeMap::new();
    pluck_params.insert(
        ParamKey::new("damping")?,
        ParamValue::Float(FiniteF64::new(0.32)?),
    );
    pluck_params.insert(
        ParamKey::new("brightness")?,
        ParamValue::Float(FiniteF64::new(0.78)?),
    );
    pluck_params.insert(
        ParamKey::new("decay_factor")?,
        ParamValue::Float(FiniteF64::new(0.993)?),
    );
    pluck_params.insert(
        ParamKey::new("gain")?,
        ParamValue::Float(FiniteF64::new(0.9)?),
    );

    let mut graph = PatchGraph::new(make_node(out_id, NODE_KIND_OUTPUT, BTreeMap::new())?);
    graph.nodes.insert(
        pluck_id,
        make_node(pluck_id, NODE_KIND_SYNTH_PLUCK, pluck_params)?,
    );
    graph
        .edges
        .insert(edge_a, make_audio_edge(edge_a, pluck_id, out_id)?);

    let arp: [u8; 8] = [60, 64, 67, 72, 67, 64, 69, 72];
    let mut notes = BTreeMap::new();
    for bar in 0..DEMO_BARS {
        let bar_start = bar * PPQ * 4;
        for (idx, &pitch) in arp.iter().enumerate() {
            let tick = bar_start + (idx as u64) * (PPQ / 2);
            push_note(project, &mut notes, tick, PPQ / 2 - 40, pitch, 92)?;
        }
    }

    let send_delay = allocate_send(project)?;
    let mut sends = BTreeMap::new();
    sends.insert(
        send_delay,
        BusSend {
            id: send_delay,
            target_bus: delay_bus,
            gain_db: GainDb::new(-11.0)?,
            tap: SendTap::PostFader,
            enabled: true,
            extra_fields: BTreeMap::new(),
        },
    );

    let clip_id = allocate_clip(project)?;
    let mut clips = BTreeMap::new();
    clips.insert(
        clip_id,
        MidiClip {
            id: clip_id,
            name: NonEmptyString::new("Pluck Arp")?,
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
            name: NonEmptyString::new("Pluck")?,
            mute: false,
            solo: false,
            gain_db: GainDb::new(-8.0)?,
            pan: Pan::new(0.22)?,
            color_index: 4,
            output_target: BusTarget::Bus(group_bus),
            sends,
            record_arm: Default::default(),
            patch: graph,
            clips,
            audio_clips: BTreeMap::new(),
            freeze_state: Default::default(),
            extra_fields: BTreeMap::new(),
        },
    );
    Ok(())
}
