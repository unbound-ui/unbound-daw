use std::collections::BTreeMap;

use unbound_daw_core::id::{BusId, ClipId};
use unbound_daw_core::model::{BusSend, BusTarget, GainDb, MidiClip, Pan, Project, SendTap, Track};
use unbound_daw_core::patch::{FiniteF64, NonEmptyString, ParamKey, ParamValue, PatchGraph};
use unbound_daw_core::timebase::{PPQ, Tick, TickDuration};

use crate::{
    DspError, NODE_KIND_DRUM_KIT, NODE_KIND_FX_SOFT_LIMITER, NODE_KIND_FX_SVF_FILTER,
    NODE_KIND_OUTPUT, NODE_KIND_SYNTH_BASS, NODE_KIND_SYNTH_LEAD,
};

use super::{
    DEMO_BARS, DEMO_TOTAL_TICKS, allocate_clip, allocate_edge, allocate_node, allocate_send,
    allocate_track, make_audio_edge, make_node, push_note,
};

pub(super) fn add_drum_track(project: &mut Project, reverb_bus: BusId) -> Result<(), DspError> {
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
        ParamKey::new("kick_pitch_hz")?,
        ParamValue::Float(FiniteF64::new(48.0)?),
    );
    drum_params.insert(
        ParamKey::new("snare_tone")?,
        ParamValue::Float(FiniteF64::new(0.7)?),
    );
    drum_params.insert(
        ParamKey::new("snare_decay_ms")?,
        ParamValue::Float(FiniteF64::new(135.0)?),
    );
    drum_params.insert(
        ParamKey::new("hat_decay_ms")?,
        ParamValue::Float(FiniteF64::new(150.0)?),
    );
    drum_params.insert(
        ParamKey::new("tom_tune_hz")?,
        ParamValue::Float(FiniteF64::new(115.0)?),
    );
    drum_params.insert(
        ParamKey::new("gain")?,
        ParamValue::Float(FiniteF64::new(0.88)?),
    );

    let mut graph = PatchGraph::new(make_node(out_id, NODE_KIND_OUTPUT, BTreeMap::new())?);
    graph.nodes.insert(
        drum_id,
        make_node(drum_id, NODE_KIND_DRUM_KIT, drum_params)?,
    );
    graph
        .edges
        .insert(edge_id, make_audio_edge(edge_id, drum_id, out_id)?);

    let mut notes = BTreeMap::new();
    let step = PPQ / 4;
    for bar in 0..DEMO_BARS {
        let bar_start = bar * PPQ * 4;
        for beat in 0..4 {
            let beat_tick = bar_start + beat * PPQ;
            push_note(project, &mut notes, beat_tick, step, 36, 114)?;
            if beat == 1 || beat == 3 {
                push_note(project, &mut notes, beat_tick, step, 38, 106)?;
                push_note(project, &mut notes, beat_tick, step, 39, 80)?;
            }
        }
        for eighth in 0..8 {
            let tick = bar_start + eighth * (PPQ / 2);
            let pitch = if eighth == 7 { 46 } else { 42 };
            let vel = if eighth % 2 == 0 { 88 } else { 70 };
            push_note(project, &mut notes, tick, step, pitch, vel)?;
        }
        if bar == 3 {
            push_note(
                project,
                &mut notes,
                bar_start + PPQ * 3 + PPQ / 2,
                step,
                45,
                95,
            )?;
            push_note(
                project,
                &mut notes,
                bar_start + PPQ * 3 + step * 3,
                step,
                41,
                100,
            )?;
        }
    }

    let send_id = allocate_send(project)?;
    let mut sends = BTreeMap::new();
    sends.insert(
        send_id,
        BusSend {
            id: send_id,
            target_bus: reverb_bus,
            gain_db: GainDb::new(-14.0)?,
            tap: SendTap::PostFader,
            enabled: true,
            extra_fields: BTreeMap::new(),
        },
    );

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
            gain_db: GainDb::new(-6.0)?,
            pan: Pan::new(0.0)?,
            color_index: 0,
            output_target: BusTarget::Master,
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

pub(super) fn add_bass_track(project: &mut Project) -> Result<(), DspError> {
    let track_id = allocate_track(project)?;
    let bass_id = allocate_node(project)?;
    let lim_id = allocate_node(project)?;
    let out_id = allocate_node(project)?;
    let edge_a = allocate_edge(project)?;
    let edge_b = allocate_edge(project)?;

    let mut bass_params = BTreeMap::new();
    bass_params.insert(
        ParamKey::new("waveform")?,
        ParamValue::Enum(NonEmptyString::new("saw")?),
    );
    bass_params.insert(
        ParamKey::new("sub_mix")?,
        ParamValue::Float(FiniteF64::new(0.6)?),
    );
    bass_params.insert(
        ParamKey::new("glide_ms")?,
        ParamValue::Float(FiniteF64::new(18.0)?),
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
        ParamValue::Float(FiniteF64::new(1_150.0)?),
    );
    bass_params.insert(
        ParamKey::new("decay_ms")?,
        ParamValue::Float(FiniteF64::new(230.0)?),
    );
    bass_params.insert(
        ParamKey::new("drive")?,
        ParamValue::Float(FiniteF64::new(2.0)?),
    );
    bass_params.insert(
        ParamKey::new("gain")?,
        ParamValue::Float(FiniteF64::new(0.8)?),
    );

    let mut lim_params = BTreeMap::new();
    lim_params.insert(
        ParamKey::new("threshold_db")?,
        ParamValue::Float(FiniteF64::new(-3.0)?),
    );

    let mut graph = PatchGraph::new(make_node(out_id, NODE_KIND_OUTPUT, BTreeMap::new())?);
    graph.nodes.insert(
        bass_id,
        make_node(bass_id, NODE_KIND_SYNTH_BASS, bass_params)?,
    );
    graph.nodes.insert(
        lim_id,
        make_node(lim_id, NODE_KIND_FX_SOFT_LIMITER, lim_params)?,
    );
    graph
        .edges
        .insert(edge_a, make_audio_edge(edge_a, bass_id, lim_id)?);
    graph
        .edges
        .insert(edge_b, make_audio_edge(edge_b, lim_id, out_id)?);

    let bass_roots: [u8; 4] = [36, 33, 29, 31];
    let mut notes = BTreeMap::new();
    for (bar_idx, &root) in bass_roots.iter().enumerate() {
        let bar_start = (bar_idx as u64) * PPQ * 4;
        push_note(project, &mut notes, bar_start, PPQ + PPQ / 2, root, 106)?;
        push_note(
            project,
            &mut notes,
            bar_start + PPQ * 2,
            PPQ - 60,
            root + 12,
            94,
        )?;
        push_note(
            project,
            &mut notes,
            bar_start + PPQ * 3,
            PPQ - 60,
            root + 7,
            98,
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
            gain_db: GainDb::new(-7.0)?,
            pan: Pan::new(-0.06)?,
            color_index: 1,
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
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

pub(super) fn add_lead_track(
    project: &mut Project,
    group_bus: BusId,
    delay_bus: BusId,
    reverb_bus: BusId,
) -> Result<(), DspError> {
    let track_id = allocate_track(project)?;
    let lead_id = allocate_node(project)?;
    let svf_id = allocate_node(project)?;
    let out_id = allocate_node(project)?;
    let edge_a = allocate_edge(project)?;
    let edge_b = allocate_edge(project)?;

    let mut lead_params = BTreeMap::new();
    lead_params.insert(
        ParamKey::new("waveform")?,
        ParamValue::Enum(NonEmptyString::new("saw")?),
    );
    lead_params.insert(
        ParamKey::new("detune_cents")?,
        ParamValue::Float(FiniteF64::new(10.0)?),
    );
    lead_params.insert(
        ParamKey::new("cutoff_hz")?,
        ParamValue::Float(FiniteF64::new(2_600.0)?),
    );
    lead_params.insert(
        ParamKey::new("gain")?,
        ParamValue::Float(FiniteF64::new(0.8)?),
    );

    let mut svf_params = BTreeMap::new();
    svf_params.insert(
        ParamKey::new("mode")?,
        ParamValue::Enum(NonEmptyString::new("lowpass")?),
    );
    svf_params.insert(
        ParamKey::new("cutoff_hz")?,
        ParamValue::Float(FiniteF64::new(6_500.0)?),
    );
    svf_params.insert(ParamKey::new("q")?, ParamValue::Float(FiniteF64::new(0.9)?));

    let mut graph = PatchGraph::new(make_node(out_id, NODE_KIND_OUTPUT, BTreeMap::new())?);
    graph.nodes.insert(
        lead_id,
        make_node(lead_id, NODE_KIND_SYNTH_LEAD, lead_params)?,
    );
    graph.nodes.insert(
        svf_id,
        make_node(svf_id, NODE_KIND_FX_SVF_FILTER, svf_params)?,
    );
    graph
        .edges
        .insert(edge_a, make_audio_edge(edge_a, lead_id, svf_id)?);
    graph
        .edges
        .insert(edge_b, make_audio_edge(edge_b, svf_id, out_id)?);

    let melody: [(u64, u64, u8, u8); 8] = [
        (0, PPQ, 72, 98),
        (PPQ + PPQ / 2, PPQ / 2, 74, 92),
        (PPQ * 2, PPQ, 76, 102),
        (PPQ * 4, PPQ, 79, 100),
        (PPQ * 6, PPQ, 76, 94),
        (PPQ * 8, PPQ + PPQ / 2, 74, 96),
        (PPQ * 10, PPQ, 72, 92),
        (PPQ * 12, PPQ * 2, 79, 104),
    ];
    let mut notes = BTreeMap::new();
    for (start, dur, pitch, vel) in melody {
        push_note(project, &mut notes, start, dur, pitch, vel)?;
    }

    let send_delay = allocate_send(project)?;
    let send_rev = allocate_send(project)?;
    let mut sends = BTreeMap::new();
    sends.insert(
        send_delay,
        BusSend {
            id: send_delay,
            target_bus: delay_bus,
            gain_db: GainDb::new(-10.0)?,
            tap: SendTap::PostFader,
            enabled: true,
            extra_fields: BTreeMap::new(),
        },
    );
    sends.insert(
        send_rev,
        BusSend {
            id: send_rev,
            target_bus: reverb_bus,
            gain_db: GainDb::new(-12.0)?,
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
            name: NonEmptyString::new("Lead Melody")?,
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
            name: NonEmptyString::new("Lead")?,
            mute: false,
            solo: false,
            gain_db: GainDb::new(-8.0)?,
            pan: Pan::new(0.14)?,
            color_index: 2,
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
