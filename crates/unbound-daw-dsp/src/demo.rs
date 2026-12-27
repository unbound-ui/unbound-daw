use std::collections::BTreeMap;
use std::sync::Arc;

use unbound_daw_core::id::{BusId, ClipId, NoteId, PatchEdgeId, PatchNodeId, SendId, TrackId};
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
    DspError, DspNodeRegistry, NODE_KIND_DRUM_KIT, NODE_KIND_FX_COMPRESSOR,
    NODE_KIND_FX_PARAMETRIC_EQ, NODE_KIND_FX_REVERB, NODE_KIND_FX_SOFT_LIMITER,
    NODE_KIND_FX_STEREO_DELAY, NODE_KIND_FX_SVF_FILTER, NODE_KIND_OUTPUT, NODE_KIND_SYNTH_BASS,
    NODE_KIND_SYNTH_LEAD, NODE_KIND_SYNTH_PAD, NODE_KIND_SYNTH_PLUCK, PORT_AUDIO_IN,
    PORT_AUDIO_OUT,
};

pub const DEMO_BARS: u64 = 4;
pub const DEMO_TOTAL_TICKS: u64 = PPQ * 4 * DEMO_BARS;

pub fn build_demo_project() -> Result<Arc<Project>, DspError> {
    let timebase = Timebase::new(
        BpmMilli::new(120_000)?,
        TimeSignature::new(4, BeatUnit::Quarter)?,
    );
    let mut project = Project::new(NonEmptyString::new("Unbound DAW Builtin Demo")?, timebase);

    let synth_group_id = add_synth_group_bus(&mut project)?;
    let reverb_return_id = add_reverb_return_bus(&mut project)?;
    let delay_return_id = add_delay_return_bus(&mut project)?;

    add_drum_track(&mut project, reverb_return_id)?;
    add_bass_track(&mut project)?;
    add_lead_track(
        &mut project,
        synth_group_id,
        delay_return_id,
        reverb_return_id,
    )?;
    add_pad_track(&mut project, synth_group_id, reverb_return_id)?;
    add_pluck_track(&mut project, synth_group_id, delay_return_id)?;

    project.master_fx = Some(build_master_fx(&mut project)?);

    let registry = DspNodeRegistry::new();
    project.validate(&registry)?;
    Ok(Arc::new(project))
}

fn add_synth_group_bus(project: &mut Project) -> Result<BusId, DspError> {
    let bus_id = allocate_bus(project)?;
    let eq_id = allocate_node(project)?;
    let comp_id = allocate_node(project)?;
    let out_id = allocate_node(project)?;
    let edge_a = allocate_edge(project)?;
    let edge_b = allocate_edge(project)?;

    let mut eq_params = BTreeMap::new();
    eq_params.insert(
        ParamKey::new("low_freq_hz")?,
        ParamValue::Float(FiniteF64::new(120.0)?),
    );
    eq_params.insert(
        ParamKey::new("low_gain_db")?,
        ParamValue::Float(FiniteF64::new(-2.0)?),
    );
    eq_params.insert(
        ParamKey::new("high_freq_hz")?,
        ParamValue::Float(FiniteF64::new(8_000.0)?),
    );
    eq_params.insert(
        ParamKey::new("high_gain_db")?,
        ParamValue::Float(FiniteF64::new(1.5)?),
    );

    let mut comp_params = BTreeMap::new();
    comp_params.insert(
        ParamKey::new("threshold_db")?,
        ParamValue::Float(FiniteF64::new(-16.0)?),
    );
    comp_params.insert(
        ParamKey::new("ratio")?,
        ParamValue::Float(FiniteF64::new(2.5)?),
    );
    comp_params.insert(
        ParamKey::new("attack_ms")?,
        ParamValue::Float(FiniteF64::new(15.0)?),
    );
    comp_params.insert(
        ParamKey::new("release_ms")?,
        ParamValue::Float(FiniteF64::new(140.0)?),
    );

    let mut graph = PatchGraph::new(make_node(out_id, NODE_KIND_OUTPUT, BTreeMap::new())?);
    graph.nodes.insert(
        eq_id,
        make_node(eq_id, NODE_KIND_FX_PARAMETRIC_EQ, eq_params)?,
    );
    graph.nodes.insert(
        comp_id,
        make_node(comp_id, NODE_KIND_FX_COMPRESSOR, comp_params)?,
    );
    graph
        .edges
        .insert(edge_a, make_audio_edge(edge_a, eq_id, comp_id)?);
    graph
        .edges
        .insert(edge_b, make_audio_edge(edge_b, comp_id, out_id)?);

    project.buses.insert(
        bus_id,
        MixerBus {
            id: bus_id,
            name: NonEmptyString::new("Synth Bus")?,
            kind: BusKind::Group,
            mute: false,
            solo: false,
            gain_db: GainDb::new(-2.0)?,
            pan: Pan::new(0.0)?,
            output_target: BusTarget::Master,
            fx_chain: graph,
            extra_fields: BTreeMap::new(),
        },
    );
    Ok(bus_id)
}

fn add_reverb_return_bus(project: &mut Project) -> Result<BusId, DspError> {
    let bus_id = allocate_bus(project)?;
    let rev_id = allocate_node(project)?;
    let out_id = allocate_node(project)?;
    let edge_a = allocate_edge(project)?;

    let mut rev_params = BTreeMap::new();
    rev_params.insert(
        ParamKey::new("room_size")?,
        ParamValue::Float(FiniteF64::new(0.76)?),
    );
    rev_params.insert(
        ParamKey::new("damping")?,
        ParamValue::Float(FiniteF64::new(0.42)?),
    );
    rev_params.insert(
        ParamKey::new("pre_delay_ms")?,
        ParamValue::Float(FiniteF64::new(18.0)?),
    );
    rev_params.insert(
        ParamKey::new("width")?,
        ParamValue::Float(FiniteF64::new(0.9)?),
    );
    rev_params.insert(
        ParamKey::new("mix")?,
        ParamValue::Float(FiniteF64::new(1.0)?),
    );

    let mut graph = PatchGraph::new(make_node(out_id, NODE_KIND_OUTPUT, BTreeMap::new())?);
    graph
        .nodes
        .insert(rev_id, make_node(rev_id, NODE_KIND_FX_REVERB, rev_params)?);
    graph
        .edges
        .insert(edge_a, make_audio_edge(edge_a, rev_id, out_id)?);

    project.buses.insert(
        bus_id,
        MixerBus {
            id: bus_id,
            name: NonEmptyString::new("Reverb Return")?,
            kind: BusKind::Return,
            mute: false,
            solo: false,
            gain_db: GainDb::new(-8.0)?,
            pan: Pan::new(0.0)?,
            output_target: BusTarget::Master,
            fx_chain: graph,
            extra_fields: BTreeMap::new(),
        },
    );
    Ok(bus_id)
}

fn add_delay_return_bus(project: &mut Project) -> Result<BusId, DspError> {
    let bus_id = allocate_bus(project)?;
    let delay_id = allocate_node(project)?;
    let out_id = allocate_node(project)?;
    let edge_a = allocate_edge(project)?;

    let mut delay_params = BTreeMap::new();
    delay_params.insert(
        ParamKey::new("delay_l_ms")?,
        ParamValue::Float(FiniteF64::new(250.0)?),
    );
    delay_params.insert(
        ParamKey::new("delay_r_ms")?,
        ParamValue::Float(FiniteF64::new(375.0)?),
    );
    delay_params.insert(
        ParamKey::new("feedback")?,
        ParamValue::Float(FiniteF64::new(0.32)?),
    );
    delay_params.insert(ParamKey::new("ping_pong")?, ParamValue::Bool(true));
    delay_params.insert(
        ParamKey::new("damping_hz")?,
        ParamValue::Float(FiniteF64::new(5_500.0)?),
    );
    delay_params.insert(
        ParamKey::new("mix")?,
        ParamValue::Float(FiniteF64::new(1.0)?),
    );

    let mut graph = PatchGraph::new(make_node(out_id, NODE_KIND_OUTPUT, BTreeMap::new())?);
    graph.nodes.insert(
        delay_id,
        make_node(delay_id, NODE_KIND_FX_STEREO_DELAY, delay_params)?,
    );
    graph
        .edges
        .insert(edge_a, make_audio_edge(edge_a, delay_id, out_id)?);

    project.buses.insert(
        bus_id,
        MixerBus {
            id: bus_id,
            name: NonEmptyString::new("Delay Return")?,
            kind: BusKind::Return,
            mute: false,
            solo: false,
            gain_db: GainDb::new(-10.0)?,
            pan: Pan::new(0.0)?,
            output_target: BusTarget::Master,
            fx_chain: graph,
            extra_fields: BTreeMap::new(),
        },
    );
    Ok(bus_id)
}

fn build_master_fx(project: &mut Project) -> Result<PatchGraph, DspError> {
    let eq_id = allocate_node(project)?;
    let comp_id = allocate_node(project)?;
    let out_id = allocate_node(project)?;
    let edge_a = allocate_edge(project)?;
    let edge_b = allocate_edge(project)?;

    let mut eq_params = BTreeMap::new();
    eq_params.insert(
        ParamKey::new("low_freq_hz")?,
        ParamValue::Float(FiniteF64::new(80.0)?),
    );
    eq_params.insert(
        ParamKey::new("low_gain_db")?,
        ParamValue::Float(FiniteF64::new(0.5)?),
    );
    eq_params.insert(
        ParamKey::new("high_freq_hz")?,
        ParamValue::Float(FiniteF64::new(10_000.0)?),
    );
    eq_params.insert(
        ParamKey::new("high_gain_db")?,
        ParamValue::Float(FiniteF64::new(1.0)?),
    );

    let mut comp_params = BTreeMap::new();
    comp_params.insert(
        ParamKey::new("threshold_db")?,
        ParamValue::Float(FiniteF64::new(-12.0)?),
    );
    comp_params.insert(
        ParamKey::new("ratio")?,
        ParamValue::Float(FiniteF64::new(2.0)?),
    );
    comp_params.insert(
        ParamKey::new("attack_ms")?,
        ParamValue::Float(FiniteF64::new(15.0)?),
    );
    comp_params.insert(
        ParamKey::new("release_ms")?,
        ParamValue::Float(FiniteF64::new(120.0)?),
    );
    comp_params.insert(
        ParamKey::new("makeup_gain_db")?,
        ParamValue::Float(FiniteF64::new(0.0)?),
    );

    let mut graph = PatchGraph::new(make_node(out_id, NODE_KIND_OUTPUT, BTreeMap::new())?);
    graph.nodes.insert(
        eq_id,
        make_node(eq_id, NODE_KIND_FX_PARAMETRIC_EQ, eq_params)?,
    );
    graph.nodes.insert(
        comp_id,
        make_node(comp_id, NODE_KIND_FX_COMPRESSOR, comp_params)?,
    );
    graph
        .edges
        .insert(edge_a, make_audio_edge(edge_a, eq_id, comp_id)?);
    graph
        .edges
        .insert(edge_b, make_audio_edge(edge_b, comp_id, out_id)?);
    Ok(graph)
}

fn add_drum_track(project: &mut Project, reverb_bus: BusId) -> Result<(), DspError> {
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
            extra_fields: BTreeMap::new(),
        },
    );
    Ok(())
}

fn add_lead_track(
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
            extra_fields: BTreeMap::new(),
        },
    );
    Ok(())
}

fn add_pad_track(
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
            extra_fields: BTreeMap::new(),
        },
    );
    Ok(())
}

fn add_pluck_track(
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
            extra_fields: BTreeMap::new(),
        },
    );
    Ok(())
}

fn make_node(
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

fn make_audio_edge(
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

fn allocate_track(project: &mut Project) -> Result<TrackId, DspError> {
    project
        .id_allocator
        .allocate_track()
        .map_err(|e| DspError::Wav(e.to_string()))
}

fn allocate_bus(project: &mut Project) -> Result<BusId, DspError> {
    project
        .id_allocator
        .allocate_bus()
        .map_err(|e| DspError::Wav(e.to_string()))
}

fn allocate_send(project: &mut Project) -> Result<SendId, DspError> {
    project
        .id_allocator
        .allocate_send()
        .map_err(|e| DspError::Wav(e.to_string()))
}

fn allocate_node(project: &mut Project) -> Result<PatchNodeId, DspError> {
    project
        .id_allocator
        .allocate_patch_node()
        .map_err(|e| DspError::Wav(e.to_string()))
}

fn allocate_edge(project: &mut Project) -> Result<PatchEdgeId, DspError> {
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
