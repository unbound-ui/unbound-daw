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

pub fn build_electronic_house_project() -> Result<Arc<Project>, DspError> {
    let mut project = create_project("Neon Pulse — Electronic House", 124_000)?;

    let (drum_bus, _) = add_bus(
        &mut project,
        "Drum Group",
        BusKind::Group,
        -1.0,
        0.0,
        vec![
            (
                NODE_KIND_FX_PARAMETRIC_EQ,
                float_params(&[
                    ("low_freq_hz", 70.0),
                    ("low_gain_db", 1.5),
                    ("high_freq_hz", 9_000.0),
                    ("high_gain_db", 1.2),
                ])?,
            ),
            (
                NODE_KIND_FX_COMPRESSOR,
                float_params(&[
                    ("threshold_db", -14.0),
                    ("ratio", 3.0),
                    ("attack_ms", 8.0),
                    ("release_ms", 95.0),
                    ("makeup_gain_db", 1.5),
                ])?,
            ),
        ],
    )?;

    let (synth_bus, _) = add_bus(
        &mut project,
        "Synth Group",
        BusKind::Group,
        -1.5,
        0.0,
        vec![
            (
                NODE_KIND_FX_PARAMETRIC_EQ,
                float_params(&[
                    ("low_freq_hz", 140.0),
                    ("low_gain_db", -2.5),
                    ("high_freq_hz", 8_500.0),
                    ("high_gain_db", 1.8),
                ])?,
            ),
            (
                NODE_KIND_FX_COMPRESSOR,
                float_params(&[
                    ("threshold_db", -16.0),
                    ("ratio", 2.6),
                    ("attack_ms", 12.0),
                    ("release_ms", 130.0),
                    ("makeup_gain_db", 1.2),
                ])?,
            ),
        ],
    )?;

    let (reverb_return, _) = add_bus(
        &mut project,
        "Club Hall Reverb",
        BusKind::Return,
        -8.5,
        0.0,
        vec![(
            NODE_KIND_FX_REVERB,
            float_params(&[
                ("room_size", 0.78),
                ("damping", 0.40),
                ("pre_delay_ms", 20.0),
                ("width", 0.92),
                ("low_cut_hz", 180.0),
                ("mix", 1.0),
            ])?,
        )],
    )?;

    let mut delay_params = float_params(&[
        ("delay_l_ms", 242.0),
        ("delay_r_ms", 363.0),
        ("feedback", 0.34),
        ("damping_hz", 5_200.0),
        ("mix", 1.0),
    ])?;
    insert_bool(&mut delay_params, "ping_pong", true)?;
    let (delay_return, _) = add_bus(
        &mut project,
        "Sync Ping-Pong Delay",
        BusKind::Return,
        -9.5,
        0.0,
        vec![(NODE_KIND_FX_STEREO_DELAY, delay_params)],
    )?;

    let mut kick_notes = BTreeMap::new();
    for bar in 0..DEMO_SONG_BARS {
        let base = bar * BAR_TICKS;
        let is_breakdown = bar == 12 || bar == 13;
        if !is_breakdown {
            for beat in 0..4 {
                push_note(
                    &mut project,
                    &mut kick_notes,
                    base + beat * PPQ,
                    SIXTEENTH,
                    36,
                    118,
                )?;
            }
        }
        if bar >= 2 && !is_breakdown {
            push_note(&mut project, &mut kick_notes, base + PPQ, SIXTEENTH, 39, 98)?;
            push_note(
                &mut project,
                &mut kick_notes,
                base + PPQ * 3,
                SIXTEENTH,
                39,
                102,
            )?;
            if bar >= 8 {
                push_note(&mut project, &mut kick_notes, base + PPQ, SIXTEENTH, 38, 86)?;
                push_note(
                    &mut project,
                    &mut kick_notes,
                    base + PPQ * 3,
                    SIXTEENTH,
                    38,
                    92,
                )?;
            }
        }
        if bar == 7 {
            for step in 0..16 {
                let vel = (70 + step * 3).min(124) as u8;
                push_note(
                    &mut project,
                    &mut kick_notes,
                    base + step * SIXTEENTH,
                    SIXTEENTH / 2,
                    38,
                    vel,
                )?;
            }
        }
    }
    let (kick_graph, _) = build_linear_chain(
        &mut project,
        vec![(
            NODE_KIND_DRUM_KIT,
            float_params(&[
                ("kick_decay_ms", 230.0),
                ("kick_pitch_hz", 47.0),
                ("snare_tone", 0.72),
                ("snare_decay_ms", 125.0),
                ("hat_decay_ms", 140.0),
                ("tom_tune_hz", 110.0),
                ("gain", 0.92),
            ])?,
        )],
    )?;
    add_track(
        &mut project,
        TrackSpec {
            name: "Kick & Clap",
            gain_db: -4.5,
            pan: 0.0,
            color_index: 0,
            output_target: BusTarget::Bus(drum_bus),
            sends: vec![(reverb_return, -16.0)],
            patch: kick_graph,
            clip_name: "Four-on-the-Floor",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: kick_notes,
        },
    )?;

    let mut hat_notes = BTreeMap::new();
    for bar in 0..DEMO_SONG_BARS {
        let base = bar * BAR_TICKS;
        if bar == 12 {
            continue;
        }
        for eighth in 0..8 {
            let tick = base + eighth * HALF_BEAT;
            let pitch = if eighth % 2 == 1 { 46 } else { 42 };
            let vel = if eighth % 2 == 1 { 92 } else { 68 };
            push_note(&mut project, &mut hat_notes, tick, SIXTEENTH, pitch, vel)?;
        }
        if bar >= 8 && bar != 13 {
            push_note(
                &mut project,
                &mut hat_notes,
                base + SIXTEENTH * 3,
                SIXTEENTH,
                37,
                74,
            )?;
            push_note(
                &mut project,
                &mut hat_notes,
                base + SIXTEENTH * 11,
                SIXTEENTH,
                37,
                78,
            )?;
            push_note(
                &mut project,
                &mut hat_notes,
                base + PPQ * 2,
                SIXTEENTH,
                51,
                64,
            )?;
        }
    }
    let (hat_graph, _) = build_linear_chain(
        &mut project,
        vec![(
            NODE_KIND_DRUM_KIT,
            float_params(&[
                ("kick_decay_ms", 120.0),
                ("kick_pitch_hz", 52.0),
                ("snare_tone", 0.60),
                ("snare_decay_ms", 90.0),
                ("hat_decay_ms", 165.0),
                ("tom_tune_hz", 130.0),
                ("gain", 0.78),
            ])?,
        )],
    )?;
    add_track(
        &mut project,
        TrackSpec {
            name: "Hi-Hats & Perc",
            gain_db: -7.5,
            pan: 0.14,
            color_index: 1,
            output_target: BusTarget::Bus(drum_bus),
            sends: vec![(reverb_return, -13.0), (delay_return, -16.0)],
            patch: hat_graph,
            clip_name: "House Top Loop",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: hat_notes,
        },
    )?;

    let roots: [u8; 4] = [33, 29, 36, 31];
    let mut sub_notes = BTreeMap::new();
    for bar in 0..DEMO_SONG_BARS {
        let base = bar * BAR_TICKS;
        let root = roots[(bar % 4) as usize];
        if bar == 12 || bar == 13 {
            push_note(
                &mut project,
                &mut sub_notes,
                base,
                BAR_TICKS - SIXTEENTH,
                root,
                90,
            )?;
        } else {
            push_note(
                &mut project,
                &mut sub_notes,
                base + HALF_BEAT,
                PPQ,
                root,
                108,
            )?;
            push_note(
                &mut project,
                &mut sub_notes,
                base + PPQ * 2,
                HALF_BEAT,
                root,
                100,
            )?;
            push_note(
                &mut project,
                &mut sub_notes,
                base + PPQ * 2 + HALF_BEAT,
                PPQ,
                root + 12,
                96,
            )?;
        }
    }
    let mut sub_params = float_params(&[
        ("sub_mix", 0.82),
        ("glide_ms", 12.0),
        ("cutoff_hz", 220.0),
        ("resonance", 1.2),
        ("env_amount_hz", 420.0),
        ("decay_ms", 210.0),
        ("drive", 1.8),
        ("gain", 0.84),
    ])?;
    insert_enum(&mut sub_params, "waveform", "triangle")?;
    let (sub_graph, _) =
        build_linear_chain(&mut project, vec![(NODE_KIND_SYNTH_BASS, sub_params)])?;
    add_track(
        &mut project,
        TrackSpec {
            name: "Sub Bass",
            gain_db: -6.5,
            pan: 0.0,
            color_index: 2,
            output_target: BusTarget::Master,
            sends: vec![],
            patch: sub_graph,
            clip_name: "Sub Foundation",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: sub_notes,
        },
    )?;

    let mut pluck_bass_notes = BTreeMap::new();
    let bass_offsets: [(u64, i8, u8); 6] = [
        (0, 0, 104),
        (SIXTEENTH * 3, 0, 96),
        (SIXTEENTH * 6, 12, 98),
        (SIXTEENTH * 8, 7, 94),
        (SIXTEENTH * 11, 0, 102),
        (SIXTEENTH * 14, 10, 90),
    ];
    for bar in 4..DEMO_SONG_BARS {
        if bar == 12 || bar == 13 {
            continue;
        }
        let base = bar * BAR_TICKS;
        let root = roots[(bar % 4) as usize] + 12;
        for &(offset, semi, vel) in &bass_offsets {
            let pitch = (i16::from(root) + i16::from(semi)) as u8;
            push_note(
                &mut project,
                &mut pluck_bass_notes,
                base + offset,
                SIXTEENTH * 2 - 20,
                pitch,
                vel,
            )?;
        }
    }
    let mut pbass_params = float_params(&[
        ("sub_mix", 0.35),
        ("glide_ms", 6.0),
        ("cutoff_hz", 360.0),
        ("resonance", 2.4),
        ("env_amount_hz", 1_650.0),
        ("decay_ms", 160.0),
        ("drive", 2.6),
        ("gain", 0.78),
    ])?;
    insert_enum(&mut pbass_params, "waveform", "saw")?;
    let (pbass_graph, _) =
        build_linear_chain(&mut project, vec![(NODE_KIND_SYNTH_BASS, pbass_params)])?;
    add_track(
        &mut project,
        TrackSpec {
            name: "Pluck Bass",
            gain_db: -8.0,
            pan: -0.05,
            color_index: 3,
            output_target: BusTarget::Bus(synth_bus),
            sends: vec![(reverb_return, -17.0)],
            patch: pbass_graph,
            clip_name: "Syncopated Bass",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: pluck_bass_notes,
        },
    )?;

    let house_chords: [[u8; 4]; 4] = [
        [57, 60, 64, 67],
        [53, 57, 60, 64],
        [60, 64, 67, 71],
        [55, 59, 62, 67],
    ];
    let stab_steps: [u64; 5] = [
        0,
        SIXTEENTH * 3,
        SIXTEENTH * 6,
        SIXTEENTH * 10,
        SIXTEENTH * 14,
    ];
    let mut piano_notes = BTreeMap::new();
    for bar in 0..DEMO_SONG_BARS {
        let base = bar * BAR_TICKS;
        let chord = &house_chords[(bar % 4) as usize];
        if bar == 12 || bar == 13 {
            push_chord(
                &mut project,
                &mut piano_notes,
                base,
                BAR_TICKS - SIXTEENTH,
                chord,
                82,
            )?;
        } else {
            for &step in &stab_steps {
                push_chord(
                    &mut project,
                    &mut piano_notes,
                    base + step,
                    SIXTEENTH * 2,
                    chord,
                    92,
                )?;
            }
        }
    }
    let mut piano_params = float_params(&[
        ("attack_ms", 4.0),
        ("decay_ms", 260.0),
        ("sustain", 0.42),
        ("release_ms", 210.0),
        ("detune_cents", 6.0),
        ("gain", 0.72),
    ])?;
    insert_enum(&mut piano_params, "waveform", "saw")?;
    let mut piano_svf = float_params(&[("cutoff_hz", 2_800.0), ("q", 1.0), ("mix", 1.0)])?;
    insert_enum(&mut piano_svf, "mode", "lowpass")?;
    let (piano_graph, piano_nodes) = build_linear_chain(
        &mut project,
        vec![
            (NODE_KIND_SYNTH_POLY, piano_params),
            (NODE_KIND_FX_SVF_FILTER, piano_svf),
        ],
    )?;
    let (piano_track_id, _) = add_track(
        &mut project,
        TrackSpec {
            name: "House Piano Chords",
            gain_db: -8.5,
            pan: -0.18,
            color_index: 4,
            output_target: BusTarget::Bus(synth_bus),
            sends: vec![(reverb_return, -9.5), (delay_return, -13.0)],
            patch: piano_graph,
            clip_name: "House Piano Rhythm",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: piano_notes,
        },
    )?;

    let mut pad_notes = BTreeMap::new();
    for bar in 0..DEMO_SONG_BARS {
        let base = bar * BAR_TICKS;
        let chord = &house_chords[(bar % 4) as usize];
        push_chord(
            &mut project,
            &mut pad_notes,
            base,
            BAR_TICKS - SIXTEENTH,
            &chord[..3],
            76,
        )?;
    }
    let mut pad_params = float_params(&[
        ("unison_spread_cents", 18.0),
        ("stereo_width", 0.90),
        ("cutoff_hz", 1_650.0),
        ("resonance", 0.9),
        ("filter_lfo_rate_hz", 0.30),
        ("filter_lfo_depth_hz", 420.0),
        ("attack_ms", 260.0),
        ("decay_ms", 500.0),
        ("sustain", 0.78),
        ("release_ms", 650.0),
        ("gain", 0.68),
    ])?;
    insert_enum(&mut pad_params, "waveform", "saw")?;
    let (pad_graph, _) = build_linear_chain(
        &mut project,
        vec![
            (NODE_KIND_SYNTH_PAD, pad_params),
            (
                NODE_KIND_FX_STEREO_CHORUS,
                float_params(&[("rate_hz", 0.7), ("depth_ms", 4.5), ("mix", 0.35)])?,
            ),
        ],
    )?;
    add_track(
        &mut project,
        TrackSpec {
            name: "Warm Pad",
            gain_db: -11.0,
            pan: 0.10,
            color_index: 5,
            output_target: BusTarget::Bus(synth_bus),
            sends: vec![(reverb_return, -8.0)],
            patch: pad_graph,
            clip_name: "Wide Pad Bed",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: pad_notes,
        },
    )?;

    let hook_pattern: [(u64, u64, u8, u8); 8] = [
        (0, HALF_BEAT, 76, 102),
        (HALF_BEAT, HALF_BEAT, 79, 98),
        (PPQ, PPQ, 81, 106),
        (PPQ * 2, HALF_BEAT, 79, 96),
        (PPQ * 2 + HALF_BEAT, HALF_BEAT, 76, 98),
        (PPQ * 3, HALF_BEAT, 74, 94),
        (PPQ * 3 + HALF_BEAT, HALF_BEAT, 72, 100),
        (PPQ * 4, PPQ, 76, 104),
    ];
    let mut lead_notes = BTreeMap::new();
    for phrase in [8_u64, 10, 14] {
        let phrase_start = phrase * BAR_TICKS;
        for &(offset, dur, pitch, vel) in &hook_pattern {
            if phrase_start + offset + dur <= DEMO_SONG_TOTAL_TICKS {
                push_note(
                    &mut project,
                    &mut lead_notes,
                    phrase_start + offset,
                    dur,
                    pitch,
                    vel,
                )?;
            }
        }
    }
    let mut lead_params = float_params(&[
        ("osc_mix", 0.55),
        ("detune_cents", 11.0),
        ("glide_ms", 16.0),
        ("vibrato_rate_hz", 5.6),
        ("vibrato_depth_cents", 9.0),
        ("cutoff_hz", 3_200.0),
        ("resonance", 1.7),
        ("filter_env_hz", 2_600.0),
        ("attack_ms", 5.0),
        ("decay_ms", 200.0),
        ("sustain", 0.68),
        ("release_ms", 150.0),
        ("drive", 2.0),
        ("gain", 0.78),
    ])?;
    insert_enum(&mut lead_params, "waveform", "saw")?;
    let mut lead_svf = float_params(&[("cutoff_hz", 4_800.0), ("q", 1.2), ("mix", 1.0)])?;
    insert_enum(&mut lead_svf, "mode", "lowpass")?;
    let (lead_graph, lead_nodes) = build_linear_chain(
        &mut project,
        vec![
            (NODE_KIND_SYNTH_LEAD, lead_params),
            (NODE_KIND_FX_SVF_FILTER, lead_svf),
        ],
    )?;
    let (lead_track_id, _) = add_track(
        &mut project,
        TrackSpec {
            name: "Synth Lead Hook",
            gain_db: -8.0,
            pan: 0.16,
            color_index: 6,
            output_target: BusTarget::Bus(synth_bus),
            sends: vec![(delay_return, -8.5), (reverb_return, -10.0)],
            patch: lead_graph,
            clip_name: "Drop Lead Hook",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: lead_notes,
        },
    )?;

    let arp_notes_seq: [u8; 8] = [69, 72, 76, 81, 76, 72, 74, 79];
    let mut arp_notes = BTreeMap::new();
    for bar in 4..DEMO_SONG_BARS {
        let base = bar * BAR_TICKS;
        for (idx, &pitch) in arp_notes_seq.iter().enumerate() {
            let tick = base + (idx as u64) * HALF_BEAT;
            push_note(
                &mut project,
                &mut arp_notes,
                tick,
                HALF_BEAT - 40,
                pitch,
                86,
            )?;
        }
    }
    let (arp_graph, _) = build_linear_chain(
        &mut project,
        vec![(
            NODE_KIND_SYNTH_PLUCK,
            float_params(&[
                ("damping", 0.28),
                ("brightness", 0.82),
                ("decay_factor", 0.992),
                ("stereo_spread", 0.72),
                ("gain", 0.82),
            ])?,
        )],
    )?;
    add_track(
        &mut project,
        TrackSpec {
            name: "Arp Pluck",
            gain_db: -10.0,
            pan: -0.24,
            color_index: 7,
            output_target: BusTarget::Bus(synth_bus),
            sends: vec![(delay_return, -9.0), (reverb_return, -11.5)],
            patch: arp_graph,
            clip_name: "Rolling Arp",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: arp_notes,
        },
    )?;

    let mut riser_notes = BTreeMap::new();
    push_chord(
        &mut project,
        &mut riser_notes,
        4 * BAR_TICKS,
        4 * BAR_TICKS - SIXTEENTH,
        &[57, 64, 69],
        84,
    )?;
    push_chord(
        &mut project,
        &mut riser_notes,
        13 * BAR_TICKS,
        BAR_TICKS - SIXTEENTH,
        &[57, 64, 72],
        88,
    )?;
    let mut riser_pad = float_params(&[
        ("unison_spread_cents", 26.0),
        ("stereo_width", 0.95),
        ("cutoff_hz", 3_600.0),
        ("resonance", 2.6),
        ("attack_ms", 450.0),
        ("decay_ms", 400.0),
        ("sustain", 0.85),
        ("release_ms", 400.0),
        ("gain", 0.72),
    ])?;
    insert_enum(&mut riser_pad, "waveform", "saw")?;
    let mut riser_svf = float_params(&[("cutoff_hz", 450.0), ("q", 2.8), ("mix", 1.0)])?;
    insert_enum(&mut riser_svf, "mode", "bandpass")?;
    let (riser_graph, riser_nodes) = build_linear_chain(
        &mut project,
        vec![
            (NODE_KIND_SYNTH_PAD, riser_pad),
            (NODE_KIND_FX_SVF_FILTER, riser_svf),
        ],
    )?;
    let (riser_track_id, _) = add_track(
        &mut project,
        TrackSpec {
            name: "Riser Sweep",
            gain_db: -11.5,
            pan: 0.0,
            color_index: 0,
            output_target: BusTarget::Bus(synth_bus),
            sends: vec![(reverb_return, -6.5)],
            patch: riser_graph,
            clip_name: "Build-Up Sweep",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: riser_notes,
        },
    )?;

    let mut stab_notes = BTreeMap::new();
    for bar in [8_u64, 10, 14, 15] {
        let base = bar * BAR_TICKS;
        push_chord(
            &mut project,
            &mut stab_notes,
            base,
            HALF_BEAT,
            &[69, 72, 76],
            96,
        )?;
        push_chord(
            &mut project,
            &mut stab_notes,
            base + PPQ * 2 + HALF_BEAT,
            HALF_BEAT,
            &[67, 71, 74],
            90,
        )?;
    }
    let mut stab_params = float_params(&[
        ("attack_ms", 3.0),
        ("decay_ms", 180.0),
        ("sustain", 0.25),
        ("release_ms", 160.0),
        ("detune_cents", 14.0),
        ("gain", 0.76),
    ])?;
    insert_enum(&mut stab_params, "waveform", "square")?;
    let (stab_graph, _) =
        build_linear_chain(&mut project, vec![(NODE_KIND_SYNTH_POLY, stab_params)])?;
    add_track(
        &mut project,
        TrackSpec {
            name: "FX Stabs",
            gain_db: -11.0,
            pan: 0.28,
            color_index: 1,
            output_target: BusTarget::Bus(synth_bus),
            sends: vec![(delay_return, -7.5), (reverb_return, -9.0)],
            patch: stab_graph,
            clip_name: "Drop Stabs",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: stab_notes,
        },
    )?;

    add_automation_lane(
        &mut project,
        AutomationTarget::TrackNodeParam {
            track_id: riser_track_id,
            node_id: riser_nodes[1],
            param_key: ParamKey::new("cutoff_hz")?,
        },
        &[
            (4 * BAR_TICKS, 320.0, AutomationCurve::Linear),
            (8 * BAR_TICKS, 5_600.0, AutomationCurve::Linear),
            (13 * BAR_TICKS, 420.0, AutomationCurve::Linear),
            (14 * BAR_TICKS, 4_800.0, AutomationCurve::Linear),
        ],
    )?;

    add_automation_lane(
        &mut project,
        AutomationTarget::TrackNodeParam {
            track_id: lead_track_id,
            node_id: lead_nodes[1],
            param_key: ParamKey::new("cutoff_hz")?,
        },
        &[
            (8 * BAR_TICKS, 3_600.0, AutomationCurve::Linear),
            (10 * BAR_TICKS, 7_200.0, AutomationCurve::Linear),
            (14 * BAR_TICKS, 8_400.0, AutomationCurve::Linear),
        ],
    )?;

    add_automation_lane(
        &mut project,
        AutomationTarget::TrackNodeParam {
            track_id: piano_track_id,
            node_id: piano_nodes[1],
            param_key: ParamKey::new("cutoff_hz")?,
        },
        &[
            (0, 1_100.0, AutomationCurve::Linear),
            (8 * BAR_TICKS, 4_200.0, AutomationCurve::Linear),
            (12 * BAR_TICKS, 1_600.0, AutomationCurve::Linear),
            (14 * BAR_TICKS, 4_800.0, AutomationCurve::Linear),
        ],
    )?;

    add_automation_lane(
        &mut project,
        AutomationTarget::BusGainDb { bus_id: synth_bus },
        &[
            (0, -3.0, AutomationCurve::Linear),
            (8 * BAR_TICKS, -1.0, AutomationCurve::Linear),
            (12 * BAR_TICKS, -2.5, AutomationCurve::Linear),
            (14 * BAR_TICKS, -0.5, AutomationCurve::Linear),
        ],
    )?;

    project.master_fx = Some(build_master_fx_chain(
        &mut project,
        &MasterChainSpec {
            low_freq_hz: 68.0,
            low_gain_db: 1.2,
            mid_freq_hz: 1_800.0,
            mid_gain_db: 0.4,
            high_freq_hz: 10_500.0,
            high_gain_db: 1.4,
            comp_threshold_db: -14.0,
            comp_ratio: 2.4,
            comp_attack_ms: 12.0,
            comp_release_ms: 110.0,
            comp_makeup_db: 2.0,
            mono_bass_hz: 120.0,
            stereo_width: 1.12,
            limiter_threshold_db: -1.5,
            limiter_drive_db: 3.5,
            limiter_output_gain_db: -0.4,
        },
    )?);

    let registry = DspNodeRegistry::new();
    project.validate(&registry)?;
    Ok(Arc::new(project))
}
