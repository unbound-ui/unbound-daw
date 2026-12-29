use std::collections::BTreeMap;
use std::sync::Arc;

use unbound_daw_core::automation::{AutomationCurve, AutomationTarget};
use unbound_daw_core::model::{BusKind, BusTarget, Project};
use unbound_daw_core::patch::ParamKey;
use unbound_daw_core::timebase::PPQ;

use crate::{
    DspError, DspNodeRegistry, NODE_KIND_DRUM_KIT, NODE_KIND_FX_COMPRESSOR,
    NODE_KIND_FX_PARAMETRIC_EQ, NODE_KIND_FX_REVERB, NODE_KIND_FX_STEREO_CHORUS,
    NODE_KIND_FX_STEREO_DELAY, NODE_KIND_FX_SVF_FILTER, NODE_KIND_SYNTH_BASS, NODE_KIND_SYNTH_LEAD,
    NODE_KIND_SYNTH_PAD, NODE_KIND_SYNTH_PLUCK, NODE_KIND_SYNTH_POLY,
};

use super::catalog::{DEMO_SONG_BARS, DEMO_SONG_TOTAL_TICKS};
use super::helpers::{
    BAR_TICKS, HALF_BEAT, MasterChainSpec, SIXTEENTH, TrackSpec, add_automation_lane, add_bus,
    add_track, build_linear_chain, build_master_fx_chain, create_project, float_params,
    insert_bool, insert_enum, push_chord, push_note,
};

pub fn build_synthwave_project() -> Result<Arc<Project>, DspError> {
    let mut project = create_project("Midnight Highway 1984 — Synthwave", 110_000)?;

    let (drum_bus, _) = add_bus(
        &mut project,
        "Retro Drum Bus",
        BusKind::Group,
        -1.0,
        0.0,
        vec![
            (
                NODE_KIND_FX_PARAMETRIC_EQ,
                float_params(&[
                    ("low_freq_hz", 75.0),
                    ("low_gain_db", 1.8),
                    ("high_freq_hz", 8_500.0),
                    ("high_gain_db", 1.4),
                ])?,
            ),
            (
                NODE_KIND_FX_COMPRESSOR,
                float_params(&[
                    ("threshold_db", -14.0),
                    ("ratio", 3.2),
                    ("attack_ms", 10.0),
                    ("release_ms", 110.0),
                    ("makeup_gain_db", 1.5),
                ])?,
            ),
        ],
    )?;

    let (synth_bus, _) = add_bus(
        &mut project,
        "Analog Synth Bus",
        BusKind::Group,
        -1.2,
        0.0,
        vec![
            (
                NODE_KIND_FX_PARAMETRIC_EQ,
                float_params(&[
                    ("low_freq_hz", 130.0),
                    ("low_gain_db", -2.0),
                    ("high_freq_hz", 9_200.0),
                    ("high_gain_db", 1.5),
                ])?,
            ),
            (
                NODE_KIND_FX_COMPRESSOR,
                float_params(&[
                    ("threshold_db", -15.5),
                    ("ratio", 2.4),
                    ("attack_ms", 14.0),
                    ("release_ms", 140.0),
                    ("makeup_gain_db", 1.2),
                ])?,
            ),
        ],
    )?;

    let mut delay_params = float_params(&[
        ("delay_l_ms", 273.0),
        ("delay_r_ms", 409.0),
        ("feedback", 0.38),
        ("damping_hz", 4_800.0),
        ("mix", 1.0),
    ])?;
    insert_bool(&mut delay_params, "ping_pong", true)?;
    let (delay_return, _) = add_bus(
        &mut project,
        "Neon Stereo Delay",
        BusKind::Return,
        -9.0,
        0.0,
        vec![(NODE_KIND_FX_STEREO_DELAY, delay_params)],
    )?;

    let (reverb_return, _) = add_bus(
        &mut project,
        "Chorus Hall Reverb",
        BusKind::Return,
        -8.0,
        0.0,
        vec![
            (
                NODE_KIND_FX_STEREO_CHORUS,
                float_params(&[("rate_hz", 0.65), ("depth_ms", 5.0), ("mix", 0.45)])?,
            ),
            (
                NODE_KIND_FX_REVERB,
                float_params(&[
                    ("room_size", 0.82),
                    ("damping", 0.36),
                    ("pre_delay_ms", 24.0),
                    ("width", 0.94),
                    ("low_cut_hz", 140.0),
                    ("mix", 1.0),
                ])?,
            ),
        ],
    )?;

    let mut drum_notes = BTreeMap::new();
    for bar in 2..DEMO_SONG_BARS {
        if bar == 12 {
            continue;
        }
        let base = bar * BAR_TICKS;
        push_note(&mut project, &mut drum_notes, base, SIXTEENTH, 36, 116)?;
        push_note(
            &mut project,
            &mut drum_notes,
            base + PPQ,
            SIXTEENTH,
            38,
            112,
        )?;
        push_note(
            &mut project,
            &mut drum_notes,
            base + PPQ * 2,
            SIXTEENTH,
            36,
            114,
        )?;
        push_note(
            &mut project,
            &mut drum_notes,
            base + PPQ * 3,
            SIXTEENTH,
            38,
            114,
        )?;
        for eighth in 0..8 {
            let pitch = if eighth == 7 { 46 } else { 42 };
            let vel = if eighth % 2 == 0 { 84 } else { 66 };
            push_note(
                &mut project,
                &mut drum_notes,
                base + eighth * HALF_BEAT,
                SIXTEENTH,
                pitch,
                vel,
            )?;
        }
    }
    let (drum_graph, _) = build_linear_chain(
        &mut project,
        vec![(
            NODE_KIND_DRUM_KIT,
            float_params(&[
                ("kick_decay_ms", 250.0),
                ("kick_pitch_hz", 46.0),
                ("snare_tone", 0.78),
                ("snare_decay_ms", 180.0),
                ("hat_decay_ms", 145.0),
                ("tom_tune_hz", 108.0),
                ("gain", 0.90),
            ])?,
        )],
    )?;
    add_track(
        &mut project,
        TrackSpec {
            name: "Retro Linn Drums",
            gain_db: -5.0,
            pan: 0.0,
            color_index: 0,
            output_target: BusTarget::Bus(drum_bus),
            sends: vec![(reverb_return, -10.5)],
            patch: drum_graph,
            clip_name: "80s Backbeat",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: drum_notes,
        },
    )?;

    let mut tom_notes = BTreeMap::new();
    for fill_bar in [3_u64, 7, 11, 13, 15] {
        let base = fill_bar * BAR_TICKS;
        push_note(
            &mut project,
            &mut tom_notes,
            base + PPQ * 2,
            SIXTEENTH,
            48,
            102,
        )?;
        push_note(
            &mut project,
            &mut tom_notes,
            base + PPQ * 2 + HALF_BEAT,
            SIXTEENTH,
            45,
            104,
        )?;
        push_note(
            &mut project,
            &mut tom_notes,
            base + PPQ * 3,
            SIXTEENTH,
            45,
            106,
        )?;
        push_note(
            &mut project,
            &mut tom_notes,
            base + PPQ * 3 + HALF_BEAT,
            SIXTEENTH,
            41,
            110,
        )?;
    }
    let (tom_graph, _) = build_linear_chain(
        &mut project,
        vec![(
            NODE_KIND_DRUM_KIT,
            float_params(&[
                ("kick_decay_ms", 160.0),
                ("kick_pitch_hz", 50.0),
                ("snare_tone", 0.65),
                ("snare_decay_ms", 140.0),
                ("hat_decay_ms", 120.0),
                ("tom_tune_hz", 118.0),
                ("gain", 0.86),
            ])?,
        )],
    )?;
    add_track(
        &mut project,
        TrackSpec {
            name: "Tom Fills",
            gain_db: -7.0,
            pan: -0.06,
            color_index: 1,
            output_target: BusTarget::Bus(drum_bus),
            sends: vec![(reverb_return, -8.5)],
            patch: tom_graph,
            clip_name: "Retro Tom Fills",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: tom_notes,
        },
    )?;

    let roots: [u8; 4] = [36, 32, 34, 31];
    let mut arp_bass_notes = BTreeMap::new();
    for bar in 0..DEMO_SONG_BARS {
        let base = bar * BAR_TICKS;
        let root = roots[(bar % 4) as usize];
        for eighth in 0..8 {
            let pitch = if eighth % 4 == 2 { root + 12 } else { root };
            let vel = if eighth % 2 == 0 { 104 } else { 90 };
            push_note(
                &mut project,
                &mut arp_bass_notes,
                base + eighth * HALF_BEAT,
                HALF_BEAT - 35,
                pitch,
                vel,
            )?;
        }
    }
    let mut arp_bass_params = float_params(&[
        ("sub_mix", 0.52),
        ("glide_ms", 8.0),
        ("cutoff_hz", 420.0),
        ("resonance", 2.2),
        ("env_amount_hz", 1_800.0),
        ("decay_ms", 175.0),
        ("drive", 2.5),
        ("gain", 0.84),
    ])?;
    insert_enum(&mut arp_bass_params, "waveform", "saw")?;
    let (arp_bass_graph, arp_bass_nodes) =
        build_linear_chain(&mut project, vec![(NODE_KIND_SYNTH_BASS, arp_bass_params)])?;
    let (arp_bass_track_id, _) = add_track(
        &mut project,
        TrackSpec {
            name: "Driving 8th Bass",
            gain_db: -6.5,
            pan: 0.0,
            color_index: 2,
            output_target: BusTarget::Master,
            sends: vec![(reverb_return, -18.0)],
            patch: arp_bass_graph,
            clip_name: "Rolling 8th Bass",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: arp_bass_notes,
        },
    )?;

    let mut sub_notes = BTreeMap::new();
    for bar in 4..DEMO_SONG_BARS {
        let base = bar * BAR_TICKS;
        let root = roots[(bar % 4) as usize];
        push_note(
            &mut project,
            &mut sub_notes,
            base,
            BAR_TICKS - SIXTEENTH,
            root,
            92,
        )?;
    }
    let mut sub_params = float_params(&[
        ("sub_mix", 0.85),
        ("glide_ms", 20.0),
        ("cutoff_hz", 190.0),
        ("resonance", 1.0),
        ("env_amount_hz", 240.0),
        ("decay_ms", 320.0),
        ("drive", 1.4),
        ("gain", 0.78),
    ])?;
    insert_enum(&mut sub_params, "waveform", "triangle")?;
    let (sub_graph, _) =
        build_linear_chain(&mut project, vec![(NODE_KIND_SYNTH_BASS, sub_params)])?;
    add_track(
        &mut project,
        TrackSpec {
            name: "Sub Foundation",
            gain_db: -8.5,
            pan: 0.0,
            color_index: 3,
            output_target: BusTarget::Master,
            sends: vec![],
            patch: sub_graph,
            clip_name: "Low Sub Pad",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: sub_notes,
        },
    )?;

    let chords: [[u8; 3]; 4] = [[60, 63, 67], [56, 60, 63], [58, 62, 65], [55, 58, 62]];
    let mut pad_notes = BTreeMap::new();
    for bar in 0..DEMO_SONG_BARS {
        let base = bar * BAR_TICKS;
        push_chord(
            &mut project,
            &mut pad_notes,
            base,
            BAR_TICKS - SIXTEENTH,
            &chords[(bar % 4) as usize],
            84,
        )?;
    }
    let mut pad_params = float_params(&[
        ("unison_spread_cents", 22.0),
        ("stereo_width", 0.94),
        ("cutoff_hz", 1_900.0),
        ("resonance", 1.1),
        ("filter_lfo_rate_hz", 0.40),
        ("filter_lfo_depth_hz", 520.0),
        ("attack_ms", 240.0),
        ("decay_ms", 500.0),
        ("sustain", 0.80),
        ("release_ms", 700.0),
        ("gain", 0.72),
    ])?;
    insert_enum(&mut pad_params, "waveform", "saw")?;
    let (pad_graph, pad_nodes) = build_linear_chain(
        &mut project,
        vec![
            (NODE_KIND_SYNTH_PAD, pad_params),
            (
                NODE_KIND_FX_STEREO_CHORUS,
                float_params(&[("rate_hz", 0.8), ("depth_ms", 5.2), ("mix", 0.42)])?,
            ),
        ],
    )?;
    let (pad_track_id, _) = add_track(
        &mut project,
        TrackSpec {
            name: "Analog Brass Pad",
            gain_db: -8.5,
            pan: -0.16,
            color_index: 4,
            output_target: BusTarget::Bus(synth_bus),
            sends: vec![(reverb_return, -8.0)],
            patch: pad_graph,
            clip_name: "Juno Style Pad",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: pad_notes,
        },
    )?;

    let lead_phrase: [(u64, u64, u8, u8); 8] = [
        (0, PPQ, 72, 102),
        (PPQ, HALF_BEAT, 75, 96),
        (PPQ + HALF_BEAT, HALF_BEAT, 79, 104),
        (PPQ * 2, PPQ + HALF_BEAT, 77, 98),
        (PPQ * 3 + HALF_BEAT, HALF_BEAT, 75, 94),
        (PPQ * 4, PPQ, 74, 100),
        (PPQ * 5, PPQ, 72, 96),
        (PPQ * 6, PPQ * 2, 79, 106),
    ];
    let mut lead_notes = BTreeMap::new();
    for start_bar in [8_u64, 10, 14] {
        let base = start_bar * BAR_TICKS;
        for &(offset, dur, pitch, vel) in &lead_phrase {
            if base + offset + dur <= DEMO_SONG_TOTAL_TICKS {
                push_note(
                    &mut project,
                    &mut lead_notes,
                    base + offset,
                    dur,
                    pitch,
                    vel,
                )?;
            }
        }
    }
    let mut lead_params = float_params(&[
        ("osc_mix", 0.62),
        ("detune_cents", 14.0),
        ("glide_ms", 28.0),
        ("vibrato_rate_hz", 5.4),
        ("vibrato_depth_cents", 12.0),
        ("cutoff_hz", 2_900.0),
        ("resonance", 1.8),
        ("filter_env_hz", 2_800.0),
        ("attack_ms", 8.0),
        ("decay_ms", 220.0),
        ("sustain", 0.72),
        ("release_ms", 180.0),
        ("drive", 2.2),
        ("gain", 0.78),
    ])?;
    insert_enum(&mut lead_params, "waveform", "saw")?;
    let mut lead_svf = float_params(&[("cutoff_hz", 5_200.0), ("q", 1.1), ("mix", 1.0)])?;
    insert_enum(&mut lead_svf, "mode", "lowpass")?;
    let (lead_graph, _) = build_linear_chain(
        &mut project,
        vec![
            (NODE_KIND_SYNTH_LEAD, lead_params),
            (NODE_KIND_FX_SVF_FILTER, lead_svf),
        ],
    )?;
    let (lead_track_id, _) = add_track(
        &mut project,
        TrackSpec {
            name: "Nostalgic Saw Lead",
            gain_db: -7.5,
            pan: 0.14,
            color_index: 5,
            output_target: BusTarget::Bus(synth_bus),
            sends: vec![(delay_return, -7.5), (reverb_return, -9.0)],
            patch: lead_graph,
            clip_name: "Neon Chorus Lead",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: lead_notes,
        },
    )?;

    let bell_arp: [u8; 8] = [72, 75, 79, 84, 79, 75, 77, 82];
    let mut bell_notes = BTreeMap::new();
    for bar in 0..DEMO_SONG_BARS {
        let base = bar * BAR_TICKS;
        for (idx, &pitch) in bell_arp.iter().enumerate() {
            push_note(
                &mut project,
                &mut bell_notes,
                base + (idx as u64) * HALF_BEAT,
                HALF_BEAT - 30,
                pitch,
                84,
            )?;
        }
    }
    let (bell_graph, _) = build_linear_chain(
        &mut project,
        vec![(
            NODE_KIND_SYNTH_PLUCK,
            float_params(&[
                ("damping", 0.24),
                ("brightness", 0.86),
                ("decay_factor", 0.994),
                ("stereo_spread", 0.78),
                ("gain", 0.76),
            ])?,
        )],
    )?;
    add_track(
        &mut project,
        TrackSpec {
            name: "Crystal Bell Pluck",
            gain_db: -10.0,
            pan: 0.24,
            color_index: 6,
            output_target: BusTarget::Bus(synth_bus),
            sends: vec![(delay_return, -8.5), (reverb_return, -9.5)],
            patch: bell_graph,
            clip_name: "Crystal Arp",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: bell_notes,
        },
    )?;

    let mut stab_notes = BTreeMap::new();
    for bar in 4..DEMO_SONG_BARS {
        if bar == 12 || bar == 13 {
            continue;
        }
        let base = bar * BAR_TICKS;
        let chord = &chords[(bar % 4) as usize];
        push_chord(&mut project, &mut stab_notes, base, HALF_BEAT, chord, 90)?;
        push_chord(
            &mut project,
            &mut stab_notes,
            base + PPQ * 2 + HALF_BEAT,
            HALF_BEAT,
            chord,
            86,
        )?;
    }
    let mut stab_params = float_params(&[
        ("attack_ms", 6.0),
        ("decay_ms", 200.0),
        ("sustain", 0.35),
        ("release_ms", 190.0),
        ("detune_cents", 10.0),
        ("gain", 0.74),
    ])?;
    insert_enum(&mut stab_params, "waveform", "square")?;
    let (stab_graph, _) =
        build_linear_chain(&mut project, vec![(NODE_KIND_SYNTH_POLY, stab_params)])?;
    add_track(
        &mut project,
        TrackSpec {
            name: "Poly Synth Stabs",
            gain_db: -10.0,
            pan: -0.22,
            color_index: 7,
            output_target: BusTarget::Bus(synth_bus),
            sends: vec![(delay_return, -10.0), (reverb_return, -11.0)],
            patch: stab_graph,
            clip_name: "Synth Stabs",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: stab_notes,
        },
    )?;

    let mut counter_notes = BTreeMap::new();
    for bar in [4_u64, 5, 6, 7, 12, 13] {
        let base = bar * BAR_TICKS;
        let chord = &chords[(bar % 4) as usize];
        for step in 0..8 {
            let pitch = chord[(step % 3) as usize] + 12;
            push_note(
                &mut project,
                &mut counter_notes,
                base + step * HALF_BEAT + SIXTEENTH,
                SIXTEENTH * 2 - 20,
                pitch,
                78,
            )?;
        }
    }
    let (counter_graph, _) = build_linear_chain(
        &mut project,
        vec![(
            NODE_KIND_SYNTH_PLUCK,
            float_params(&[
                ("damping", 0.35),
                ("brightness", 0.74),
                ("decay_factor", 0.991),
                ("stereo_spread", 0.65),
                ("gain", 0.74),
            ])?,
        )],
    )?;
    add_track(
        &mut project,
        TrackSpec {
            name: "Counter Arp",
            gain_db: -11.5,
            pan: -0.28,
            color_index: 0,
            output_target: BusTarget::Bus(synth_bus),
            sends: vec![(delay_return, -9.0)],
            patch: counter_graph,
            clip_name: "Offbeat Arp",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: counter_notes,
        },
    )?;

    let mut choir_notes = BTreeMap::new();
    for bar in 8..DEMO_SONG_BARS {
        let base = bar * BAR_TICKS;
        let chord = &chords[(bar % 4) as usize];
        push_chord(
            &mut project,
            &mut choir_notes,
            base,
            BAR_TICKS - SIXTEENTH,
            &[chord[0] + 12, chord[2] + 12],
            72,
        )?;
    }
    let mut choir_params = float_params(&[
        ("unison_spread_cents", 18.0),
        ("stereo_width", 0.92),
        ("cutoff_hz", 2_400.0),
        ("resonance", 0.8),
        ("attack_ms", 420.0),
        ("decay_ms", 500.0),
        ("sustain", 0.82),
        ("release_ms", 850.0),
        ("gain", 0.64),
    ])?;
    insert_enum(&mut choir_params, "waveform", "triangle")?;
    let (choir_graph, _) =
        build_linear_chain(&mut project, vec![(NODE_KIND_SYNTH_PAD, choir_params)])?;
    add_track(
        &mut project,
        TrackSpec {
            name: "Airy Choir Pad",
            gain_db: -11.5,
            pan: 0.12,
            color_index: 1,
            output_target: BusTarget::Bus(synth_bus),
            sends: vec![(reverb_return, -7.0)],
            patch: choir_graph,
            clip_name: "Chorus Air Layer",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: choir_notes,
        },
    )?;

    add_automation_lane(
        &mut project,
        AutomationTarget::TrackNodeParam {
            track_id: arp_bass_track_id,
            node_id: arp_bass_nodes[0],
            param_key: ParamKey::new("cutoff_hz")?,
        },
        &[
            (0, 260.0, AutomationCurve::Linear),
            (4 * BAR_TICKS, 520.0, AutomationCurve::Linear),
            (8 * BAR_TICKS, 880.0, AutomationCurve::Linear),
            (12 * BAR_TICKS, 420.0, AutomationCurve::Linear),
            (14 * BAR_TICKS, 960.0, AutomationCurve::Linear),
        ],
    )?;

    add_automation_lane(
        &mut project,
        AutomationTarget::TrackPan {
            track_id: lead_track_id,
        },
        &[
            (8 * BAR_TICKS, -0.18, AutomationCurve::Linear),
            (10 * BAR_TICKS, 0.22, AutomationCurve::Linear),
            (14 * BAR_TICKS, -0.12, AutomationCurve::Linear),
            (16 * BAR_TICKS, 0.16, AutomationCurve::Linear),
        ],
    )?;

    add_automation_lane(
        &mut project,
        AutomationTarget::TrackNodeParam {
            track_id: pad_track_id,
            node_id: pad_nodes[0],
            param_key: ParamKey::new("cutoff_hz")?,
        },
        &[
            (0, 1_100.0, AutomationCurve::Linear),
            (8 * BAR_TICKS, 3_400.0, AutomationCurve::Linear),
            (12 * BAR_TICKS, 1_500.0, AutomationCurve::Linear),
            (14 * BAR_TICKS, 3_800.0, AutomationCurve::Linear),
        ],
    )?;

    add_automation_lane(
        &mut project,
        AutomationTarget::BusGainDb { bus_id: synth_bus },
        &[
            (0, -2.8, AutomationCurve::Linear),
            (8 * BAR_TICKS, -0.8, AutomationCurve::Linear),
            (12 * BAR_TICKS, -2.0, AutomationCurve::Linear),
            (14 * BAR_TICKS, -0.5, AutomationCurve::Linear),
        ],
    )?;

    project.master_fx = Some(build_master_fx_chain(
        &mut project,
        &MasterChainSpec {
            low_freq_hz: 72.0,
            low_gain_db: 1.5,
            mid_freq_hz: 1_500.0,
            mid_gain_db: 0.3,
            high_freq_hz: 9_800.0,
            high_gain_db: 1.3,
            comp_threshold_db: -14.5,
            comp_ratio: 2.4,
            comp_attack_ms: 14.0,
            comp_release_ms: 120.0,
            comp_makeup_db: 2.0,
            mono_bass_hz: 115.0,
            stereo_width: 1.15,
            limiter_threshold_db: -1.5,
            limiter_drive_db: 3.2,
            limiter_output_gain_db: -0.4,
        },
    )?);

    let registry = DspNodeRegistry::new();
    project.validate(&registry)?;
    Ok(Arc::new(project))
}
