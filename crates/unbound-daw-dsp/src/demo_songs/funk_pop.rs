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
    NODE_KIND_SYNTH_PAD, NODE_KIND_SYNTH_PLUCK, NODE_KIND_SYNTH_POLY, NODE_KIND_SYNTH_WIND,
};

use super::catalog::DEMO_SONG_TOTAL_TICKS;
use super::helpers::{
    BAR_TICKS, HALF_BEAT, MasterChainSpec, SIXTEENTH, TrackSpec, add_automation_lane, add_bus,
    add_track, build_linear_chain, build_master_fx_chain, create_project, float_params,
    insert_bool, insert_enum, push_chord, push_note,
};

pub fn build_funk_pop_project() -> Result<Arc<Project>, DspError> {
    let mut project = create_project("City Groove - Funk Pop", 116_000)?;

    let (drum_bus, _) = add_bus(
        &mut project,
        "Drum Bus",
        BusKind::Group,
        -1.0,
        0.0,
        vec![
            (
                NODE_KIND_FX_COMPRESSOR,
                float_params(&[
                    ("threshold_db", -12.0),
                    ("ratio", 3.6),
                    ("knee_db", 3.0),
                    ("attack_ms", 12.0),
                    ("release_ms", 85.0),
                    ("makeup_gain_db", 2.2),
                    ("mix", 0.85),
                ])?,
            ),
            (
                NODE_KIND_FX_PARAMETRIC_EQ,
                float_params(&[
                    ("low_freq_hz", 85.0),
                    ("low_gain_db", 1.5),
                    ("mid_freq_hz", 2400.0),
                    ("mid_gain_db", 1.2),
                    ("mid_q", 1.3),
                    ("high_freq_hz", 9500.0),
                    ("high_gain_db", 1.4),
                    ("output_gain_db", 0.0),
                    ("mix", 1.0),
                ])?,
            ),
        ],
    )?;

    let (groove_bus, _) = add_bus(
        &mut project,
        "Groove Bus",
        BusKind::Group,
        -1.5,
        0.0,
        vec![
            (
                NODE_KIND_FX_PARAMETRIC_EQ,
                float_params(&[
                    ("low_freq_hz", 150.0),
                    ("low_gain_db", -2.2),
                    ("mid_freq_hz", 1900.0),
                    ("mid_gain_db", 1.2),
                    ("mid_q", 1.1),
                    ("high_freq_hz", 8500.0),
                    ("high_gain_db", 1.0),
                    ("output_gain_db", 0.0),
                    ("mix", 1.0),
                ])?,
            ),
            (
                NODE_KIND_FX_COMPRESSOR,
                float_params(&[
                    ("threshold_db", -15.0),
                    ("ratio", 2.6),
                    ("knee_db", 4.0),
                    ("attack_ms", 16.0),
                    ("release_ms", 110.0),
                    ("makeup_gain_db", 1.4),
                    ("mix", 0.8),
                ])?,
            ),
        ],
    )?;

    let (plate_bus, _) = add_bus(
        &mut project,
        "Tight Plate",
        BusKind::Return,
        -5.5,
        0.0,
        vec![(
            NODE_KIND_FX_REVERB,
            float_params(&[
                ("room_size", 0.44),
                ("damping", 0.46),
                ("pre_delay_ms", 14.0),
                ("width", 0.85),
                ("low_cut_hz", 240.0),
                ("mix", 1.0),
            ])?,
        )],
    )?;

    let mut slap_params = float_params(&[
        ("delay_l_ms", 129.0),
        ("delay_r_ms", 258.0),
        ("feedback", 0.24),
        ("damping_hz", 5800.0),
        ("mix", 1.0),
    ])?;
    insert_bool(&mut slap_params, "ping_pong", true)?;
    let (delay_bus, _) = add_bus(
        &mut project,
        "Slap Delay",
        BusKind::Return,
        -6.5,
        0.0,
        vec![(NODE_KIND_FX_STEREO_DELAY, slap_params)],
    )?;

    let (kit_patch, _) = build_linear_chain(
        &mut project,
        vec![
            (
                NODE_KIND_DRUM_KIT,
                float_params(&[
                    ("kick_decay_ms", 190.0),
                    ("kick_pitch_hz", 54.0),
                    ("snare_tone", 0.72),
                    ("snare_decay_ms", 160.0),
                    ("hat_decay_ms", 42.0),
                    ("tom_tune_hz", 115.0),
                    ("gain", 0.96),
                ])?,
            ),
            (
                NODE_KIND_FX_COMPRESSOR,
                float_params(&[
                    ("threshold_db", -11.0),
                    ("ratio", 3.0),
                    ("knee_db", 2.0),
                    ("attack_ms", 8.0),
                    ("release_ms", 70.0),
                    ("makeup_gain_db", 1.5),
                    ("mix", 0.75),
                ])?,
            ),
        ],
    )?;
    let mut kit_notes = BTreeMap::new();
    for bar in 0..16u64 {
        let base = bar * BAR_TICKS;
        push_note(&mut project, &mut kit_notes, base, SIXTEENTH * 2, 36, 114)?;
        push_note(
            &mut project,
            &mut kit_notes,
            base + PPQ + HALF_BEAT + SIXTEENTH,
            SIXTEENTH * 2,
            36,
            96,
        )?;
        push_note(
            &mut project,
            &mut kit_notes,
            base + PPQ * 2 + HALF_BEAT,
            SIXTEENTH * 2,
            36,
            106,
        )?;
        push_note(
            &mut project,
            &mut kit_notes,
            base + PPQ,
            SIXTEENTH * 2,
            38,
            110,
        )?;
        push_note(
            &mut project,
            &mut kit_notes,
            base + PPQ * 3,
            SIXTEENTH * 2,
            38,
            114,
        )?;
        push_note(
            &mut project,
            &mut kit_notes,
            base + PPQ * 3 + SIXTEENTH * 3,
            SIXTEENTH,
            38,
            62,
        )?;
        for step in 0..8u64 {
            let open = step == 7 && bar % 2 == 1;
            let pitch = if open { 46 } else { 42 };
            let vel = if step % 2 == 0 { 86 } else { 68 };
            push_note(
                &mut project,
                &mut kit_notes,
                base + step * HALF_BEAT,
                SIXTEENTH,
                pitch,
                vel,
            )?;
        }
    }
    let _ = add_track(
        &mut project,
        TrackSpec {
            name: "Pocket Kit",
            gain_db: -2.0,
            pan: 0.0,
            color_index: 1,
            output_target: BusTarget::Bus(drum_bus),
            sends: vec![(plate_bus, -11.0)],
            patch: kit_patch,
            clip_name: "Funk Pocket Groove",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: kit_notes,
        },
    )?;

    let (perc_patch, _) = build_linear_chain(
        &mut project,
        vec![
            (
                NODE_KIND_DRUM_KIT,
                float_params(&[
                    ("kick_decay_ms", 120.0),
                    ("kick_pitch_hz", 68.0),
                    ("snare_tone", 0.85),
                    ("snare_decay_ms", 110.0),
                    ("hat_decay_ms", 28.0),
                    ("tom_tune_hz", 160.0),
                    ("gain", 0.72),
                ])?,
            ),
            (
                NODE_KIND_FX_PARAMETRIC_EQ,
                float_params(&[
                    ("low_freq_hz", 260.0),
                    ("low_gain_db", -5.0),
                    ("mid_freq_hz", 3200.0),
                    ("mid_gain_db", 1.8),
                    ("mid_q", 1.4),
                    ("high_freq_hz", 10000.0),
                    ("high_gain_db", 2.0),
                    ("output_gain_db", 0.0),
                    ("mix", 1.0),
                ])?,
            ),
        ],
    )?;
    let mut perc_notes = BTreeMap::new();
    for bar in 2..16u64 {
        let base = bar * BAR_TICKS;
        for step in 0..16u64 {
            let offset = base + step * SIXTEENTH;
            let vel = match step % 4 {
                0 => 64,
                2 => 78,
                _ => 46,
            };
            push_note(&mut project, &mut perc_notes, offset, SIXTEENTH, 42, vel)?;
        }
        if bar >= 8 {
            push_note(&mut project, &mut perc_notes, base + PPQ, SIXTEENTH, 39, 84)?;
            push_note(
                &mut project,
                &mut perc_notes,
                base + PPQ * 3,
                SIXTEENTH,
                39,
                88,
            )?;
        }
    }
    let _ = add_track(
        &mut project,
        TrackSpec {
            name: "Shaker Perc",
            gain_db: -6.5,
            pan: 0.24,
            color_index: 2,
            output_target: BusTarget::Bus(drum_bus),
            sends: vec![(plate_bus, -9.5)],
            patch: perc_patch,
            clip_name: "Sixteenth Shaker Clap",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: perc_notes,
        },
    )?;

    let mut bass_params = float_params(&[
        ("sub_mix", 0.36),
        ("glide_ms", 18.0),
        ("cutoff_hz", 1800.0),
        ("resonance", 2.4),
        ("env_amount_hz", 2600.0),
        ("decay_ms", 210.0),
        ("drive", 2.2),
        ("gain", 0.90),
    ])?;
    insert_enum(&mut bass_params, "waveform", "saw")?;
    let (bass_patch, bass_nodes) = build_linear_chain(
        &mut project,
        vec![
            (NODE_KIND_SYNTH_BASS, bass_params),
            (
                NODE_KIND_FX_COMPRESSOR,
                float_params(&[
                    ("threshold_db", -12.0),
                    ("ratio", 3.4),
                    ("knee_db", 3.0),
                    ("attack_ms", 10.0),
                    ("release_ms", 90.0),
                    ("makeup_gain_db", 1.8),
                    ("mix", 1.0),
                ])?,
            ),
        ],
    )?;
    let bass_roots: [u8; 4] = [40, 45, 43, 47];
    let mut bass_notes = BTreeMap::new();
    for bar in 0..16u64 {
        let base = bar * BAR_TICKS;
        let root = bass_roots[(bar as usize) % bass_roots.len()];
        let riff: &[(u64, u64, u8, u8)] = &[
            (0, SIXTEENTH * 3, root, 108),
            (SIXTEENTH * 3, SIXTEENTH * 2, root + 12, 98),
            (HALF_BEAT + SIXTEENTH * 2, SIXTEENTH * 2, root, 94),
            (PPQ + HALF_BEAT, SIXTEENTH * 2, root + 7, 100),
            (PPQ * 2, SIXTEENTH * 2, root + 10, 96),
            (PPQ * 2 + HALF_BEAT, SIXTEENTH * 2, root + 12, 106),
            (PPQ * 3 + SIXTEENTH, SIXTEENTH * 2, root + 7, 94),
            (PPQ * 3 + SIXTEENTH * 3, SIXTEENTH, root + 5, 88),
        ];
        for &(off, dur, pitch, vel) in riff {
            push_note(&mut project, &mut bass_notes, base + off, dur, pitch, vel)?;
        }
    }
    let (bass_track_id, _) = add_track(
        &mut project,
        TrackSpec {
            name: "Slap Bass",
            gain_db: -2.5,
            pan: 0.0,
            color_index: 3,
            output_target: BusTarget::Master,
            sends: vec![],
            patch: bass_patch,
            clip_name: "Syncopated Funk Bass",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: bass_notes,
        },
    )?;

    let mut sub_params = float_params(&[
        ("sub_mix", 0.90),
        ("glide_ms", 25.0),
        ("cutoff_hz", 180.0),
        ("resonance", 0.5),
        ("env_amount_hz", 60.0),
        ("decay_ms", 260.0),
        ("drive", 1.1),
        ("gain", 0.80),
    ])?;
    insert_enum(&mut sub_params, "waveform", "triangle")?;
    let mut sub_svf = float_params(&[("cutoff_hz", 160.0), ("q", 0.7), ("mix", 1.0)])?;
    insert_enum(&mut sub_svf, "mode", "lowpass")?;
    let (sub_patch, _) = build_linear_chain(
        &mut project,
        vec![
            (NODE_KIND_SYNTH_BASS, sub_params),
            (NODE_KIND_FX_SVF_FILTER, sub_svf),
        ],
    )?;
    let mut sub_notes = BTreeMap::new();
    for bar in 4..16u64 {
        let base = bar * BAR_TICKS;
        let root = bass_roots[(bar as usize) % bass_roots.len()] - 12;
        push_note(
            &mut project,
            &mut sub_notes,
            base,
            PPQ + HALF_BEAT,
            root,
            92,
        )?;
        push_note(
            &mut project,
            &mut sub_notes,
            base + PPQ * 2 + HALF_BEAT,
            PPQ,
            root,
            88,
        )?;
    }
    let _ = add_track(
        &mut project,
        TrackSpec {
            name: "Sub Support",
            gain_db: -5.5,
            pan: 0.0,
            color_index: 4,
            output_target: BusTarget::Master,
            sends: vec![],
            patch: sub_patch,
            clip_name: "Sub Anchor",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: sub_notes,
        },
    )?;

    let mut clav_params = float_params(&[
        ("attack_ms", 2.0),
        ("decay_ms", 210.0),
        ("sustain", 0.16),
        ("release_ms", 90.0),
        ("detune_cents", 4.0),
        ("gain", 0.72),
    ])?;
    insert_enum(&mut clav_params, "waveform", "square")?;
    let (clav_patch, _) = build_linear_chain(
        &mut project,
        vec![
            (NODE_KIND_SYNTH_POLY, clav_params),
            (
                NODE_KIND_FX_PARAMETRIC_EQ,
                float_params(&[
                    ("low_freq_hz", 260.0),
                    ("low_gain_db", -3.5),
                    ("mid_freq_hz", 1800.0),
                    ("mid_gain_db", 2.2),
                    ("mid_q", 1.4),
                    ("high_freq_hz", 6800.0),
                    ("high_gain_db", -1.0),
                    ("output_gain_db", 0.0),
                    ("mix", 1.0),
                ])?,
            ),
        ],
    )?;
    let funk_chords: [&[u8]; 4] = [
        &[64, 67, 71, 74],
        &[69, 72, 76, 79],
        &[67, 71, 74, 78],
        &[66, 69, 71, 76],
    ];
    let mut clav_notes = BTreeMap::new();
    for bar in 0..16u64 {
        let base = bar * BAR_TICKS;
        let chord = funk_chords[(bar as usize) % funk_chords.len()];
        let hits: [u64; 5] = [
            SIXTEENTH * 2,
            PPQ + SIXTEENTH * 2,
            PPQ * 2 + SIXTEENTH,
            PPQ * 2 + SIXTEENTH * 3,
            PPQ * 3 + SIXTEENTH * 2,
        ];
        for &hit in &hits {
            push_chord(
                &mut project,
                &mut clav_notes,
                base + hit,
                SIXTEENTH * 2,
                chord,
                84,
            )?;
        }
    }
    let _ = add_track(
        &mut project,
        TrackSpec {
            name: "Clavinet Chords",
            gain_db: -5.5,
            pan: -0.32,
            color_index: 5,
            output_target: BusTarget::Bus(groove_bus),
            sends: vec![(plate_bus, -8.5)],
            patch: clav_patch,
            clip_name: "Clavinet Stabs",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: clav_notes,
        },
    )?;

    let (guitar_patch, _) = build_linear_chain(
        &mut project,
        vec![
            (
                NODE_KIND_SYNTH_PLUCK,
                float_params(&[
                    ("damping", 0.42),
                    ("brightness", 0.84),
                    ("decay_factor", 0.986),
                    ("pick_position", 0.14),
                    ("body_resonance", 0.34),
                    ("inharmonicity", 0.12),
                    ("mute_amount", 0.24),
                    ("stereo_spread", 0.45),
                    ("gain", 0.78),
                ])?,
            ),
            (
                NODE_KIND_FX_STEREO_CHORUS,
                float_params(&[
                    ("rate_hz", 1.1),
                    ("depth_ms", 3.5),
                    ("delay_ms", 8.5),
                    ("feedback", 0.14),
                    ("stereo_width", 1.3),
                    ("mix", 0.30),
                ])?,
            ),
        ],
    )?;
    let mut guitar_notes = BTreeMap::new();
    for bar in 2..16u64 {
        let base = bar * BAR_TICKS;
        let chord = funk_chords[(bar as usize) % funk_chords.len()];
        let strums: [u64; 6] = [
            0,
            SIXTEENTH * 3,
            PPQ + SIXTEENTH,
            PPQ * 2,
            PPQ * 2 + SIXTEENTH * 2,
            PPQ * 3 + SIXTEENTH * 3,
        ];
        for (idx, &pos) in strums.iter().enumerate() {
            let vel = if idx % 2 == 0 { 88 } else { 70 };
            push_chord(
                &mut project,
                &mut guitar_notes,
                base + pos,
                SIXTEENTH,
                chord,
                vel,
            )?;
        }
    }
    let (guitar_track_id, _) = add_track(
        &mut project,
        TrackSpec {
            name: "Funk Guitar Pluck",
            gain_db: -5.0,
            pan: 0.30,
            color_index: 6,
            output_target: BusTarget::Bus(groove_bus),
            sends: vec![(delay_bus, -9.0), (plate_bus, -8.0)],
            patch: guitar_patch,
            clip_name: "Nile Rhythm Guitar",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: guitar_notes,
        },
    )?;

    let mut brass_params = float_params(&[
        ("osc_mix", 0.52),
        ("detune_cents", 11.0),
        ("pulse_width", 0.48),
        ("glide_ms", 8.0),
        ("vibrato_rate_hz", 5.2),
        ("vibrato_depth_cents", 8.0),
        ("cutoff_hz", 3600.0),
        ("resonance", 1.1),
        ("filter_env_hz", 2400.0),
        ("attack_ms", 16.0),
        ("decay_ms", 260.0),
        ("sustain", 0.65),
        ("release_ms", 160.0),
        ("drive", 1.8),
        ("gain", 0.76),
    ])?;
    insert_enum(&mut brass_params, "waveform", "saw")?;
    let (brass_patch, _) = build_linear_chain(
        &mut project,
        vec![
            (NODE_KIND_SYNTH_LEAD, brass_params),
            (
                NODE_KIND_FX_PARAMETRIC_EQ,
                float_params(&[
                    ("low_freq_hz", 240.0),
                    ("low_gain_db", -2.5),
                    ("mid_freq_hz", 1400.0),
                    ("mid_gain_db", 1.5),
                    ("mid_q", 1.2),
                    ("high_freq_hz", 7200.0),
                    ("high_gain_db", 1.0),
                    ("output_gain_db", 0.0),
                    ("mix", 1.0),
                ])?,
            ),
        ],
    )?;
    let brass_notes_seq: [u8; 4] = [71, 76, 74, 78];
    let mut brass_notes = BTreeMap::new();
    for bar in 4..16u64 {
        let base = bar * BAR_TICKS;
        let pitch = brass_notes_seq[(bar as usize) % brass_notes_seq.len()];
        push_note(
            &mut project,
            &mut brass_notes,
            base + PPQ,
            SIXTEENTH * 3,
            pitch,
            96,
        )?;
        push_note(
            &mut project,
            &mut brass_notes,
            base + PPQ * 3 + HALF_BEAT,
            HALF_BEAT,
            pitch + 3,
            92,
        )?;
    }
    let (brass_track_id, _) = add_track(
        &mut project,
        TrackSpec {
            name: "Brass Synth Stabs",
            gain_db: -5.5,
            pan: -0.18,
            color_index: 7,
            output_target: BusTarget::Bus(groove_bus),
            sends: vec![(plate_bus, -7.0)],
            patch: brass_patch,
            clip_name: "Funk Horn Stabs",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: brass_notes,
        },
    )?;

    let mut lead_params = float_params(&[
        ("osc_mix", 0.48),
        ("detune_cents", 8.0),
        ("pulse_width", 0.45),
        ("glide_ms", 28.0),
        ("vibrato_rate_hz", 5.8),
        ("vibrato_depth_cents", 14.0),
        ("cutoff_hz", 4200.0),
        ("resonance", 1.5),
        ("filter_env_hz", 2600.0),
        ("attack_ms", 6.0),
        ("decay_ms", 220.0),
        ("sustain", 0.58),
        ("release_ms", 220.0),
        ("drive", 1.9),
        ("gain", 0.80),
    ])?;
    insert_enum(&mut lead_params, "waveform", "saw")?;
    let (lead_patch, lead_nodes) = build_linear_chain(
        &mut project,
        vec![
            (NODE_KIND_SYNTH_LEAD, lead_params),
            (
                NODE_KIND_FX_STEREO_CHORUS,
                float_params(&[
                    ("rate_hz", 0.8),
                    ("depth_ms", 3.2),
                    ("delay_ms", 8.0),
                    ("feedback", 0.12),
                    ("stereo_width", 1.25),
                    ("mix", 0.28),
                ])?,
            ),
        ],
    )?;
    let hook_phrase: &[(u64, u64, u8, u8)] = &[
        (0, HALF_BEAT, 76, 98),
        (HALF_BEAT, HALF_BEAT, 79, 96),
        (PPQ, PPQ, 83, 104),
        (PPQ * 2 + HALF_BEAT, HALF_BEAT, 81, 96),
        (PPQ * 3, HALF_BEAT, 79, 94),
        (PPQ * 3 + HALF_BEAT, HALF_BEAT, 76, 90),
        (BAR_TICKS, HALF_BEAT, 74, 96),
        (BAR_TICKS + HALF_BEAT, PPQ, 76, 102),
        (BAR_TICKS + PPQ * 2, HALF_BEAT, 79, 98),
        (BAR_TICKS + PPQ * 2 + HALF_BEAT, PPQ, 83, 106),
    ];
    let mut lead_notes = BTreeMap::new();
    for &start_bar in &[8u64, 10, 12] {
        for &(off, dur, pitch, vel) in hook_phrase {
            push_note(
                &mut project,
                &mut lead_notes,
                start_bar * BAR_TICKS + off,
                dur,
                pitch,
                vel,
            )?;
        }
    }
    let (lead_track_id, _) = add_track(
        &mut project,
        TrackSpec {
            name: "Pop Lead Hook",
            gain_db: -3.5,
            pan: 0.04,
            color_index: 0,
            output_target: BusTarget::Master,
            sends: vec![(delay_bus, -7.5), (plate_bus, -7.0)],
            patch: lead_patch,
            clip_name: "Chorus Synth Hook",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: lead_notes,
        },
    )?;

    let mut pad_params = float_params(&[
        ("unison_spread_cents", 14.0),
        ("stereo_width", 0.84),
        ("cutoff_hz", 1900.0),
        ("resonance", 0.6),
        ("filter_lfo_rate_hz", 0.35),
        ("filter_lfo_depth_hz", 280.0),
        ("attack_ms", 260.0),
        ("decay_ms", 700.0),
        ("sustain", 0.72),
        ("release_ms", 900.0),
        ("gain", 0.62),
    ])?;
    insert_enum(&mut pad_params, "waveform", "triangle")?;
    let (pad_patch, _) = build_linear_chain(
        &mut project,
        vec![
            (NODE_KIND_SYNTH_PAD, pad_params),
            (
                NODE_KIND_FX_PARAMETRIC_EQ,
                float_params(&[
                    ("low_freq_hz", 220.0),
                    ("low_gain_db", -3.0),
                    ("mid_freq_hz", 1000.0),
                    ("mid_gain_db", 0.8),
                    ("mid_q", 1.0),
                    ("high_freq_hz", 6500.0),
                    ("high_gain_db", -0.8),
                    ("output_gain_db", 0.0),
                    ("mix", 1.0),
                ])?,
            ),
        ],
    )?;
    let mut pad_notes = BTreeMap::new();
    for bar in 4..16u64 {
        let chord = funk_chords[(bar as usize) % funk_chords.len()];
        push_chord(
            &mut project,
            &mut pad_notes,
            bar * BAR_TICKS,
            BAR_TICKS - SIXTEENTH,
            chord,
            66,
        )?;
    }
    let _ = add_track(
        &mut project,
        TrackSpec {
            name: "Warm Rhodes Pad",
            gain_db: -7.5,
            pan: 0.0,
            color_index: 1,
            output_target: BusTarget::Bus(groove_bus),
            sends: vec![(plate_bus, -7.5)],
            patch: pad_patch,
            clip_name: "Warm Pad Cushion",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: pad_notes,
        },
    )?;

    let (flute_patch, _) = build_linear_chain(
        &mut project,
        vec![
            (
                NODE_KIND_SYNTH_WIND,
                float_params(&[
                    ("breath_pressure", 0.76),
                    ("reed_stiffness", 0.28),
                    ("blow_noise", 0.12),
                    ("bore_damping", 0.30),
                    ("attack_ms", 45.0),
                    ("release_ms", 160.0),
                    ("vibrato_rate_hz", 5.5),
                    ("vibrato_depth_cents", 16.0),
                    ("gain", 0.72),
                ])?,
            ),
            (
                NODE_KIND_FX_PARAMETRIC_EQ,
                float_params(&[
                    ("low_freq_hz", 300.0),
                    ("low_gain_db", -3.5),
                    ("mid_freq_hz", 2400.0),
                    ("mid_gain_db", 1.4),
                    ("mid_q", 1.2),
                    ("high_freq_hz", 8200.0),
                    ("high_gain_db", 1.2),
                    ("output_gain_db", 0.0),
                    ("mix", 1.0),
                ])?,
            ),
        ],
    )?;
    let mut flute_notes = BTreeMap::new();
    let flute_bars: [u64; 6] = [5, 7, 9, 11, 13, 15];
    for &bar in &flute_bars {
        let base = bar * BAR_TICKS;
        push_note(
            &mut project,
            &mut flute_notes,
            base + PPQ * 2,
            HALF_BEAT,
            83,
            84,
        )?;
        push_note(
            &mut project,
            &mut flute_notes,
            base + PPQ * 2 + HALF_BEAT,
            HALF_BEAT,
            86,
            88,
        )?;
        push_note(&mut project, &mut flute_notes, base + PPQ * 3, PPQ, 88, 90)?;
    }
    let _ = add_track(
        &mut project,
        TrackSpec {
            name: "Flute Counter",
            gain_db: -7.0,
            pan: -0.24,
            color_index: 2,
            output_target: BusTarget::Bus(groove_bus),
            sends: vec![(plate_bus, -6.5), (delay_bus, -8.5)],
            patch: flute_patch,
            clip_name: "Funk Flute Fills",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: flute_notes,
        },
    )?;

    add_automation_lane(
        &mut project,
        AutomationTarget::TrackNodeParam {
            track_id: bass_track_id,
            node_id: bass_nodes[0],
            param_key: ParamKey::new("cutoff_hz")?,
        },
        &[
            (0, 1100.0, AutomationCurve::Linear),
            (4 * BAR_TICKS, 1900.0, AutomationCurve::Linear),
            (10 * BAR_TICKS, 3200.0, AutomationCurve::Linear),
            (14 * BAR_TICKS, 1600.0, AutomationCurve::Linear),
            (DEMO_SONG_TOTAL_TICKS, 1200.0, AutomationCurve::Linear),
        ],
    )?;

    add_automation_lane(
        &mut project,
        AutomationTarget::TrackNodeParam {
            track_id: lead_track_id,
            node_id: lead_nodes[0],
            param_key: ParamKey::new("cutoff_hz")?,
        },
        &[
            (8 * BAR_TICKS, 2200.0, AutomationCurve::Linear),
            (10 * BAR_TICKS, 5400.0, AutomationCurve::Linear),
            (12 * BAR_TICKS, 6800.0, AutomationCurve::Linear),
            (14 * BAR_TICKS, 3000.0, AutomationCurve::Linear),
        ],
    )?;

    add_automation_lane(
        &mut project,
        AutomationTarget::TrackGainDb {
            track_id: brass_track_id,
        },
        &[
            (0, -10.0, AutomationCurve::Linear),
            (4 * BAR_TICKS, -6.0, AutomationCurve::Linear),
            (10 * BAR_TICKS, -3.5, AutomationCurve::Linear),
            (14 * BAR_TICKS, -7.5, AutomationCurve::Linear),
        ],
    )?;

    add_automation_lane(
        &mut project,
        AutomationTarget::TrackPan {
            track_id: guitar_track_id,
        },
        &[
            (0, 0.30, AutomationCurve::Linear),
            (6 * BAR_TICKS, -0.30, AutomationCurve::Linear),
            (10 * BAR_TICKS, 0.34, AutomationCurve::Linear),
            (14 * BAR_TICKS, 0.15, AutomationCurve::Linear),
        ],
    )?;

    project.master_fx = Some(build_master_fx_chain(
        &mut project,
        &MasterChainSpec {
            low_freq_hz: 70.0,
            low_gain_db: 1.4,
            mid_freq_hz: 1600.0,
            mid_gain_db: 0.6,
            high_freq_hz: 10000.0,
            high_gain_db: 1.5,
            comp_threshold_db: -13.0,
            comp_ratio: 2.6,
            comp_attack_ms: 14.0,
            comp_release_ms: 110.0,
            comp_makeup_db: 2.0,
            mono_bass_hz: 120.0,
            stereo_width: 1.12,
            limiter_threshold_db: -1.4,
            limiter_drive_db: 3.0,
            limiter_output_gain_db: -0.6,
        },
    )?);

    let registry = DspNodeRegistry::new();
    project.validate(&registry)?;
    Ok(Arc::new(project))
}
