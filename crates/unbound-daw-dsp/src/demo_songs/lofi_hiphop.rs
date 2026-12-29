use std::collections::BTreeMap;
use std::sync::Arc;

use unbound_daw_core::automation::{AutomationCurve, AutomationTarget};
use unbound_daw_core::model::{BusKind, BusTarget, Project};
use unbound_daw_core::patch::ParamKey;
use unbound_daw_core::timebase::PPQ;

use crate::{
    DspError, DspNodeRegistry, NODE_KIND_DRUM_KIT, NODE_KIND_FX_COMPRESSOR,
    NODE_KIND_FX_PARAMETRIC_EQ, NODE_KIND_FX_REVERB, NODE_KIND_FX_STEREO_CHORUS,
    NODE_KIND_FX_SVF_FILTER, NODE_KIND_SYNTH_BASS, NODE_KIND_SYNTH_PAD, NODE_KIND_SYNTH_PLUCK,
    NODE_KIND_SYNTH_POLY, NODE_KIND_SYNTH_WIND,
};

use super::catalog::{DEMO_SONG_BARS, DEMO_SONG_TOTAL_TICKS};
use super::helpers::{
    BAR_TICKS, HALF_BEAT, MasterChainSpec, SIXTEENTH, TrackSpec, add_automation_lane, add_bus,
    add_track, build_linear_chain, build_master_fx_chain, create_project, float_params,
    insert_enum, push_chord, push_note,
};

pub fn build_lofi_hiphop_project() -> Result<Arc<Project>, DspError> {
    let mut project = create_project("Rainy Cafe — Lo-Fi Hip-Hop", 82_000)?;

    let (drum_bus, _) = add_bus(
        &mut project,
        "Dusty Drum Bus",
        BusKind::Group,
        -1.5,
        0.0,
        vec![
            (
                NODE_KIND_FX_PARAMETRIC_EQ,
                float_params(&[
                    ("low_freq_hz", 85.0),
                    ("low_gain_db", 1.2),
                    ("high_freq_hz", 6_500.0),
                    ("high_gain_db", -2.5),
                ])?,
            ),
            (
                NODE_KIND_FX_COMPRESSOR,
                float_params(&[
                    ("threshold_db", -16.0),
                    ("ratio", 2.8),
                    ("attack_ms", 14.0),
                    ("release_ms", 130.0),
                    ("makeup_gain_db", 1.6),
                ])?,
            ),
        ],
    )?;

    let (keys_bus, _) = add_bus(
        &mut project,
        "Keys & Melodic Bus",
        BusKind::Group,
        -1.0,
        0.0,
        vec![
            (
                NODE_KIND_FX_PARAMETRIC_EQ,
                float_params(&[
                    ("low_freq_hz", 150.0),
                    ("low_gain_db", -1.5),
                    ("high_freq_hz", 7_200.0),
                    ("high_gain_db", -1.8),
                ])?,
            ),
            (
                NODE_KIND_FX_COMPRESSOR,
                float_params(&[
                    ("threshold_db", -18.0),
                    ("ratio", 2.2),
                    ("attack_ms", 18.0),
                    ("release_ms", 160.0),
                    ("makeup_gain_db", 1.4),
                ])?,
            ),
        ],
    )?;

    let (reverb_return, _) = add_bus(
        &mut project,
        "Warm Room Reverb",
        BusKind::Return,
        -8.5,
        0.0,
        vec![(
            NODE_KIND_FX_REVERB,
            float_params(&[
                ("room_size", 0.64),
                ("damping", 0.62),
                ("pre_delay_ms", 14.0),
                ("width", 0.80),
                ("low_cut_hz", 160.0),
                ("mix", 1.0),
            ])?,
        )],
    )?;

    let swing_delay: u64 = 45;
    let mut drum_notes = BTreeMap::new();
    for bar in 2..DEMO_SONG_BARS {
        if bar == 14 || bar == 15 {
            continue;
        }
        let base = bar * BAR_TICKS;
        push_note(&mut project, &mut drum_notes, base, SIXTEENTH, 36, 108)?;
        push_note(
            &mut project,
            &mut drum_notes,
            base + PPQ + swing_delay / 2,
            SIXTEENTH,
            38,
            96,
        )?;
        push_note(
            &mut project,
            &mut drum_notes,
            base + PPQ * 2 + HALF_BEAT + swing_delay,
            SIXTEENTH,
            36,
            94,
        )?;
        push_note(
            &mut project,
            &mut drum_notes,
            base + PPQ * 3 + swing_delay / 2,
            SIXTEENTH,
            38,
            98,
        )?;
        if bar % 2 == 1 {
            push_note(
                &mut project,
                &mut drum_notes,
                base + PPQ * 2 + SIXTEENTH,
                SIXTEENTH,
                36,
                82,
            )?;
        }
    }
    let (drum_graph, _) = build_linear_chain(
        &mut project,
        vec![(
            NODE_KIND_DRUM_KIT,
            float_params(&[
                ("kick_decay_ms", 260.0),
                ("kick_pitch_hz", 44.0),
                ("snare_tone", 0.45),
                ("snare_decay_ms", 150.0),
                ("hat_decay_ms", 120.0),
                ("tom_tune_hz", 102.0),
                ("gain", 0.88),
            ])?,
        )],
    )?;
    add_track(
        &mut project,
        TrackSpec {
            name: "Dusty Kick & Snare",
            gain_db: -5.5,
            pan: 0.0,
            color_index: 0,
            output_target: BusTarget::Bus(drum_bus),
            sends: vec![(reverb_return, -12.5)],
            patch: drum_graph,
            clip_name: "Swung Boom Bap",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: drum_notes,
        },
    )?;

    let mut perc_notes = BTreeMap::new();
    for bar in 0..DEMO_SONG_BARS {
        let base = bar * BAR_TICKS;
        for eighth in 0..8 {
            let swing = if eighth % 2 == 1 { swing_delay } else { 0 };
            let tick = base + eighth * HALF_BEAT + swing;
            if tick + SIXTEENTH <= DEMO_SONG_TOTAL_TICKS {
                let vel = if eighth % 2 == 0 { 76 } else { 58 };
                push_note(&mut project, &mut perc_notes, tick, SIXTEENTH, 42, vel)?;
            }
        }
        if (4..14).contains(&bar) {
            push_note(
                &mut project,
                &mut perc_notes,
                base + PPQ * 2 - SIXTEENTH,
                SIXTEENTH,
                37,
                68,
            )?;
            push_note(
                &mut project,
                &mut perc_notes,
                base + PPQ * 3 + HALF_BEAT,
                SIXTEENTH,
                37,
                62,
            )?;
        }
    }
    let (perc_graph, _) = build_linear_chain(
        &mut project,
        vec![(
            NODE_KIND_DRUM_KIT,
            float_params(&[
                ("kick_decay_ms", 150.0),
                ("kick_pitch_hz", 50.0),
                ("snare_tone", 0.40),
                ("snare_decay_ms", 110.0),
                ("hat_decay_ms", 95.0),
                ("tom_tune_hz", 120.0),
                ("gain", 0.72),
            ])?,
        )],
    )?;
    add_track(
        &mut project,
        TrackSpec {
            name: "Shaker & Rim",
            gain_db: -9.0,
            pan: 0.18,
            color_index: 1,
            output_target: BusTarget::Bus(drum_bus),
            sends: vec![(reverb_return, -11.0)],
            patch: perc_graph,
            clip_name: "Swung Hats & Rim",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: perc_notes,
        },
    )?;

    let jazz_chords: [[u8; 4]; 4] = [
        [53, 57, 60, 64],
        [50, 53, 57, 60],
        [55, 58, 62, 65],
        [48, 52, 55, 58],
    ];
    let mut ep_notes = BTreeMap::new();
    for bar in 0..DEMO_SONG_BARS {
        let base = bar * BAR_TICKS;
        let chord = &jazz_chords[(bar % 4) as usize];
        push_chord(
            &mut project,
            &mut ep_notes,
            base,
            PPQ * 2 + HALF_BEAT,
            chord,
            84,
        )?;
        if bar % 2 == 1 {
            push_chord(
                &mut project,
                &mut ep_notes,
                base + PPQ * 2 + HALF_BEAT + swing_delay / 2,
                PPQ + SIXTEENTH,
                chord,
                74,
            )?;
        }
    }
    let mut ep_params = float_params(&[
        ("attack_ms", 12.0),
        ("decay_ms", 420.0),
        ("sustain", 0.52),
        ("release_ms", 380.0),
        ("detune_cents", 9.0),
        ("gain", 0.80),
    ])?;
    insert_enum(&mut ep_params, "waveform", "triangle")?;
    let mut ep_svf = float_params(&[("cutoff_hz", 2_200.0), ("q", 0.85), ("mix", 1.0)])?;
    insert_enum(&mut ep_svf, "mode", "lowpass")?;
    let (ep_graph, ep_nodes) = build_linear_chain(
        &mut project,
        vec![
            (NODE_KIND_SYNTH_POLY, ep_params),
            (
                NODE_KIND_FX_STEREO_CHORUS,
                float_params(&[("rate_hz", 0.55), ("depth_ms", 4.2), ("mix", 0.32)])?,
            ),
            (NODE_KIND_FX_SVF_FILTER, ep_svf),
        ],
    )?;
    let (ep_track_id, _) = add_track(
        &mut project,
        TrackSpec {
            name: "Warm Electric Piano",
            gain_db: -6.5,
            pan: -0.14,
            color_index: 2,
            output_target: BusTarget::Bus(keys_bus),
            sends: vec![(reverb_return, -8.5)],
            patch: ep_graph,
            clip_name: "Jazz Seventh Chords",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: ep_notes,
        },
    )?;

    let bass_roots: [u8; 4] = [41, 38, 43, 36];
    let mut bass_notes = BTreeMap::new();
    for bar in 0..DEMO_SONG_BARS {
        let base = bar * BAR_TICKS;
        let root = bass_roots[(bar % 4) as usize];
        push_note(&mut project, &mut bass_notes, base, PPQ * 2, root, 96)?;
        push_note(
            &mut project,
            &mut bass_notes,
            base + PPQ * 2 + HALF_BEAT,
            PPQ,
            root + 7,
            84,
        )?;
    }
    let mut bass_params = float_params(&[
        ("sub_mix", 0.78),
        ("glide_ms", 28.0),
        ("cutoff_hz", 240.0),
        ("resonance", 1.1),
        ("env_amount_hz", 280.0),
        ("decay_ms", 260.0),
        ("drive", 1.4),
        ("gain", 0.86),
    ])?;
    insert_enum(&mut bass_params, "waveform", "triangle")?;
    let (bass_graph, _) =
        build_linear_chain(&mut project, vec![(NODE_KIND_SYNTH_BASS, bass_params)])?;
    add_track(
        &mut project,
        TrackSpec {
            name: "Mellow Sub Bass",
            gain_db: -6.0,
            pan: 0.0,
            color_index: 3,
            output_target: BusTarget::Master,
            sends: vec![],
            patch: bass_graph,
            clip_name: "Warm Sub Line",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: bass_notes,
        },
    )?;

    let guitar_lick: [(u64, u64, u8, u8); 6] = [
        (HALF_BEAT, PPQ, 65, 82),
        (PPQ + HALF_BEAT, HALF_BEAT, 69, 78),
        (PPQ * 2, PPQ, 72, 86),
        (PPQ * 3, HALF_BEAT, 69, 76),
        (PPQ * 3 + HALF_BEAT, HALF_BEAT, 67, 74),
        (PPQ * 4, PPQ, 64, 80),
    ];
    let mut guitar_notes = BTreeMap::new();
    for phrase in [4_u64, 8, 12] {
        let start = phrase * BAR_TICKS;
        for &(offset, dur, pitch, vel) in &guitar_lick {
            if start + offset + dur <= DEMO_SONG_TOTAL_TICKS {
                push_note(
                    &mut project,
                    &mut guitar_notes,
                    start + offset,
                    dur,
                    pitch,
                    vel,
                )?;
            }
        }
    }
    let (guitar_graph, _) = build_linear_chain(
        &mut project,
        vec![(
            NODE_KIND_SYNTH_PLUCK,
            float_params(&[
                ("damping", 0.48),
                ("brightness", 0.56),
                ("decay_factor", 0.994),
                ("body_resonance", 0.45),
                ("stereo_spread", 0.55),
                ("gain", 0.84),
            ])?,
        )],
    )?;
    add_track(
        &mut project,
        TrackSpec {
            name: "Jazz Guitar Pluck",
            gain_db: -8.5,
            pan: 0.22,
            color_index: 4,
            output_target: BusTarget::Bus(keys_bus),
            sends: vec![(reverb_return, -8.0)],
            patch: guitar_graph,
            clip_name: "Mellow Guitar",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: guitar_notes,
        },
    )?;

    let mut pad_notes = BTreeMap::new();
    for bar in 0..DEMO_SONG_BARS {
        let base = bar * BAR_TICKS;
        let chord = &jazz_chords[(bar % 4) as usize];
        push_chord(
            &mut project,
            &mut pad_notes,
            base,
            BAR_TICKS - SIXTEENTH,
            &chord[..3],
            70,
        )?;
    }
    let mut pad_params = float_params(&[
        ("unison_spread_cents", 14.0),
        ("stereo_width", 0.85),
        ("cutoff_hz", 1_350.0),
        ("resonance", 0.8),
        ("filter_lfo_rate_hz", 0.22),
        ("filter_lfo_depth_hz", 260.0),
        ("attack_ms", 380.0),
        ("decay_ms", 600.0),
        ("sustain", 0.74),
        ("release_ms", 800.0),
        ("gain", 0.65),
    ])?;
    insert_enum(&mut pad_params, "waveform", "triangle")?;
    let (pad_graph, _) = build_linear_chain(&mut project, vec![(NODE_KIND_SYNTH_PAD, pad_params)])?;
    add_track(
        &mut project,
        TrackSpec {
            name: "Nostalgic Pad",
            gain_db: -10.5,
            pan: -0.08,
            color_index: 5,
            output_target: BusTarget::Bus(keys_bus),
            sends: vec![(reverb_return, -7.5)],
            patch: pad_graph,
            clip_name: "Warm Vinyl Pad",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: pad_notes,
        },
    )?;

    let flute_melody: [(u64, u64, u8, u8); 6] = [
        (0, PPQ * 2, 72, 84),
        (PPQ * 2, PPQ, 74, 80),
        (PPQ * 3, PPQ, 76, 86),
        (PPQ * 4, PPQ * 2, 72, 82),
        (PPQ * 6, PPQ, 69, 78),
        (PPQ * 7, PPQ, 67, 76),
    ];
    let mut flute_notes = BTreeMap::new();
    for start_bar in [8_u64, 10] {
        let base = start_bar * BAR_TICKS;
        for &(offset, dur, pitch, vel) in &flute_melody {
            if base + offset + dur <= DEMO_SONG_TOTAL_TICKS {
                push_note(
                    &mut project,
                    &mut flute_notes,
                    base + offset,
                    dur,
                    pitch,
                    vel,
                )?;
            }
        }
    }
    let (flute_graph, _) = build_linear_chain(
        &mut project,
        vec![(
            NODE_KIND_SYNTH_WIND,
            float_params(&[
                ("breath_pressure", 0.56),
                ("reed_stiffness", 0.36),
                ("blow_noise", 0.18),
                ("bore_damping", 0.42),
                ("attack_ms", 65.0),
                ("release_ms", 240.0),
                ("vibrato_rate_hz", 4.6),
                ("vibrato_depth_cents", 11.0),
                ("gain", 0.62),
            ])?,
        )],
    )?;
    let (flute_track_id, flute_sends) = add_track(
        &mut project,
        TrackSpec {
            name: "Flute Counter-Melody",
            gain_db: -9.5,
            pan: 0.12,
            color_index: 6,
            output_target: BusTarget::Bus(keys_bus),
            sends: vec![(reverb_return, -8.5)],
            patch: flute_graph,
            clip_name: "Chill Flute",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: flute_notes,
        },
    )?;

    let mut texture_notes = BTreeMap::new();
    for bar in (0..DEMO_SONG_BARS).step_by(4) {
        push_note(
            &mut project,
            &mut texture_notes,
            bar * BAR_TICKS,
            BAR_TICKS * 4 - SIXTEENTH,
            53,
            54,
        )?;
    }
    let mut tex_svf = float_params(&[("cutoff_hz", 1_400.0), ("q", 1.8), ("mix", 1.0)])?;
    insert_enum(&mut tex_svf, "mode", "bandpass")?;
    let (tex_graph, tex_nodes) = build_linear_chain(
        &mut project,
        vec![
            (
                NODE_KIND_SYNTH_WIND,
                float_params(&[
                    ("breath_pressure", 0.32),
                    ("reed_stiffness", 0.20),
                    ("blow_noise", 0.45),
                    ("bore_damping", 0.68),
                    ("attack_ms", 300.0),
                    ("release_ms", 600.0),
                    ("gain", 0.42),
                ])?,
            ),
            (NODE_KIND_FX_SVF_FILTER, tex_svf),
        ],
    )?;
    let (tex_track_id, _) = add_track(
        &mut project,
        TrackSpec {
            name: "Lo-Fi Texture Layer",
            gain_db: -14.0,
            pan: -0.25,
            color_index: 7,
            output_target: BusTarget::Bus(keys_bus),
            sends: vec![(reverb_return, -9.0)],
            patch: tex_graph,
            clip_name: "Rainy Room Air",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: texture_notes,
        },
    )?;

    let mut bell_notes = BTreeMap::new();
    for bar in [0_u64, 4, 8, 12, 14] {
        let base = bar * BAR_TICKS;
        push_note(&mut project, &mut bell_notes, base, PPQ * 2, 77, 74)?;
        push_note(
            &mut project,
            &mut bell_notes,
            base + PPQ * 2,
            PPQ * 2,
            81,
            68,
        )?;
    }
    let (bell_graph, _) = build_linear_chain(
        &mut project,
        vec![(
            NODE_KIND_SYNTH_PLUCK,
            float_params(&[
                ("damping", 0.22),
                ("brightness", 0.72),
                ("decay_factor", 0.996),
                ("stereo_spread", 0.68),
                ("gain", 0.74),
            ])?,
        )],
    )?;
    add_track(
        &mut project,
        TrackSpec {
            name: "Bell Accents",
            gain_db: -12.0,
            pan: 0.26,
            color_index: 0,
            output_target: BusTarget::Bus(keys_bus),
            sends: vec![(reverb_return, -7.0)],
            patch: bell_graph,
            clip_name: "Sparkle Bells",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: bell_notes,
        },
    )?;

    add_automation_lane(
        &mut project,
        AutomationTarget::TrackNodeParam {
            track_id: tex_track_id,
            node_id: tex_nodes[1],
            param_key: ParamKey::new("cutoff_hz")?,
        },
        &[
            (0, 900.0, AutomationCurve::Linear),
            (8 * BAR_TICKS, 2_200.0, AutomationCurve::Linear),
            (16 * BAR_TICKS, 1_100.0, AutomationCurve::Linear),
        ],
    )?;

    add_automation_lane(
        &mut project,
        AutomationTarget::TrackNodeParam {
            track_id: ep_track_id,
            node_id: ep_nodes[2],
            param_key: ParamKey::new("cutoff_hz")?,
        },
        &[
            (0, 1_400.0, AutomationCurve::Linear),
            (4 * BAR_TICKS, 2_600.0, AutomationCurve::Linear),
            (12 * BAR_TICKS, 1_800.0, AutomationCurve::Linear),
            (16 * BAR_TICKS, 1_200.0, AutomationCurve::Linear),
        ],
    )?;

    add_automation_lane(
        &mut project,
        AutomationTarget::BusGainDb { bus_id: keys_bus },
        &[
            (0, -2.5, AutomationCurve::Linear),
            (8 * BAR_TICKS, -0.8, AutomationCurve::Linear),
            (14 * BAR_TICKS, -2.8, AutomationCurve::Linear),
        ],
    )?;

    add_automation_lane(
        &mut project,
        AutomationTarget::TrackSendGainDb {
            track_id: flute_track_id,
            send_id: flute_sends[0],
        },
        &[
            (8 * BAR_TICKS, -10.5, AutomationCurve::Linear),
            (10 * BAR_TICKS, -6.5, AutomationCurve::Linear),
            (12 * BAR_TICKS, -9.0, AutomationCurve::Linear),
        ],
    )?;

    project.master_fx = Some(build_master_fx_chain(
        &mut project,
        &MasterChainSpec {
            low_freq_hz: 90.0,
            low_gain_db: 1.4,
            mid_freq_hz: 1_200.0,
            mid_gain_db: 0.6,
            high_freq_hz: 7_800.0,
            high_gain_db: -1.2,
            comp_threshold_db: -15.0,
            comp_ratio: 2.2,
            comp_attack_ms: 16.0,
            comp_release_ms: 150.0,
            comp_makeup_db: 2.0,
            mono_bass_hz: 110.0,
            stereo_width: 1.04,
            limiter_threshold_db: -1.5,
            limiter_drive_db: 3.0,
            limiter_output_gain_db: -0.4,
        },
    )?);

    let registry = DspNodeRegistry::new();
    project.validate(&registry)?;
    Ok(Arc::new(project))
}
