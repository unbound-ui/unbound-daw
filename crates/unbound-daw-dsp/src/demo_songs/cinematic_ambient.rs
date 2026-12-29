use std::collections::BTreeMap;
use std::sync::Arc;

use unbound_daw_core::automation::{AutomationCurve, AutomationTarget};
use unbound_daw_core::model::{BusKind, BusTarget, Project};
use unbound_daw_core::patch::ParamKey;
use unbound_daw_core::timebase::PPQ;

use crate::{
    DspError, DspNodeRegistry, NODE_KIND_DRUM_KIT, NODE_KIND_FX_COMPRESSOR,
    NODE_KIND_FX_PARAMETRIC_EQ, NODE_KIND_FX_REVERB, NODE_KIND_FX_STEREO_CHORUS,
    NODE_KIND_FX_STEREO_DELAY, NODE_KIND_FX_STEREO_IMAGER, NODE_KIND_FX_SVF_FILTER,
    NODE_KIND_SYNTH_BASS, NODE_KIND_SYNTH_LEAD, NODE_KIND_SYNTH_PAD, NODE_KIND_SYNTH_PLUCK,
    NODE_KIND_SYNTH_POLY, NODE_KIND_SYNTH_WIND,
};

use super::catalog::DEMO_SONG_TOTAL_TICKS;
use super::helpers::{
    BAR_TICKS, HALF_BEAT, MasterChainSpec, SIXTEENTH, TrackSpec, add_automation_lane, add_bus,
    add_track, build_linear_chain, build_master_fx_chain, create_project, float_params,
    insert_bool, insert_enum, push_chord, push_note,
};

pub fn build_cinematic_ambient_project() -> Result<Arc<Project>, DspError> {
    let mut project = create_project("Aurora Vault - Cinematic Ambient", 76_000)?;

    let (atmo_bus, _) = add_bus(
        &mut project,
        "Atmosphere Group",
        BusKind::Group,
        -1.5,
        0.0,
        vec![
            (
                NODE_KIND_FX_PARAMETRIC_EQ,
                float_params(&[
                    ("low_freq_hz", 120.0),
                    ("low_gain_db", -2.0),
                    ("mid_freq_hz", 900.0),
                    ("mid_gain_db", -0.8),
                    ("mid_q", 0.9),
                    ("high_freq_hz", 8500.0),
                    ("high_gain_db", 1.8),
                    ("output_gain_db", 0.0),
                    ("mix", 1.0),
                ])?,
            ),
            (
                NODE_KIND_FX_STEREO_IMAGER,
                float_params(&[
                    ("mono_bass_hz", 140.0),
                    ("width", 1.25),
                    ("balance", 0.0),
                    ("output_gain_db", 0.0),
                ])?,
            ),
        ],
    )?;

    let (cathedral_bus, _) = add_bus(
        &mut project,
        "Cathedral Reverb",
        BusKind::Return,
        -3.0,
        0.0,
        vec![
            (
                NODE_KIND_FX_REVERB,
                float_params(&[
                    ("room_size", 0.92),
                    ("damping", 0.42),
                    ("pre_delay_ms", 42.0),
                    ("width", 1.0),
                    ("low_cut_hz", 180.0),
                    ("mix", 1.0),
                ])?,
            ),
            (
                NODE_KIND_FX_PARAMETRIC_EQ,
                float_params(&[
                    ("low_freq_hz", 200.0),
                    ("low_gain_db", -3.0),
                    ("mid_freq_hz", 1800.0),
                    ("mid_gain_db", 0.5),
                    ("mid_q", 1.0),
                    ("high_freq_hz", 7200.0),
                    ("high_gain_db", -1.5),
                    ("output_gain_db", 0.0),
                    ("mix", 1.0),
                ])?,
            ),
        ],
    )?;

    let mut delay_params = float_params(&[
        ("delay_l_ms", 395.0),
        ("delay_r_ms", 592.0),
        ("feedback", 0.46),
        ("damping_hz", 4200.0),
        ("mix", 1.0),
    ])?;
    insert_bool(&mut delay_params, "ping_pong", true)?;
    let (shimmer_bus, _) = add_bus(
        &mut project,
        "Shimmer Delay",
        BusKind::Return,
        -5.5,
        0.0,
        vec![
            (NODE_KIND_FX_STEREO_DELAY, delay_params),
            (
                NODE_KIND_FX_REVERB,
                float_params(&[
                    ("room_size", 0.80),
                    ("damping", 0.55),
                    ("pre_delay_ms", 20.0),
                    ("width", 0.95),
                    ("low_cut_hz", 260.0),
                    ("mix", 0.45),
                ])?,
            ),
        ],
    )?;

    let mut sub_params = float_params(&[
        ("sub_mix", 0.88),
        ("glide_ms", 120.0),
        ("cutoff_hz", 240.0),
        ("resonance", 0.6),
        ("env_amount_hz", 120.0),
        ("decay_ms", 1800.0),
        ("drive", 1.2),
        ("gain", 0.92),
    ])?;
    insert_enum(&mut sub_params, "waveform", "triangle")?;
    let mut sub_svf = float_params(&[("cutoff_hz", 220.0), ("q", 0.7), ("mix", 1.0)])?;
    insert_enum(&mut sub_svf, "mode", "lowpass")?;
    let (sub_patch, sub_nodes) = build_linear_chain(
        &mut project,
        vec![
            (NODE_KIND_SYNTH_BASS, sub_params),
            (NODE_KIND_FX_SVF_FILTER, sub_svf),
        ],
    )?;
    let sub_roots: [u8; 4] = [38, 36, 33, 38];
    let mut sub_notes = BTreeMap::new();
    for bar in 0..16u64 {
        let root = sub_roots[((bar / 2) as usize) % sub_roots.len()];
        let vel = if bar < 4 {
            68
        } else if bar < 12 {
            88
        } else if bar < 14 {
            102
        } else {
            72
        };
        if bar % 2 == 0 {
            push_note(
                &mut project,
                &mut sub_notes,
                bar * BAR_TICKS,
                BAR_TICKS * 2 - SIXTEENTH,
                root,
                vel,
            )?;
        }
    }
    let (sub_track_id, _) = add_track(
        &mut project,
        TrackSpec {
            name: "Sub Drone",
            gain_db: -3.5,
            pan: 0.0,
            color_index: 1,
            output_target: BusTarget::Master,
            sends: vec![(cathedral_bus, -14.0)],
            patch: sub_patch,
            clip_name: "Sub Drone Progression",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: sub_notes,
        },
    )?;

    let mut pad_low_params = float_params(&[
        ("unison_spread_cents", 18.0),
        ("stereo_width", 0.90),
        ("cutoff_hz", 720.0),
        ("resonance", 0.8),
        ("filter_lfo_rate_hz", 0.14),
        ("filter_lfo_depth_hz", 240.0),
        ("attack_ms", 950.0),
        ("decay_ms", 1200.0),
        ("sustain", 0.88),
        ("release_ms", 2600.0),
        ("gain", 0.78),
    ])?;
    insert_enum(&mut pad_low_params, "waveform", "saw")?;
    let (pad_low_patch, pad_low_nodes) = build_linear_chain(
        &mut project,
        vec![
            (NODE_KIND_SYNTH_PAD, pad_low_params),
            (
                NODE_KIND_FX_PARAMETRIC_EQ,
                float_params(&[
                    ("low_freq_hz", 160.0),
                    ("low_gain_db", -2.5),
                    ("mid_freq_hz", 700.0),
                    ("mid_gain_db", 1.2),
                    ("mid_q", 0.9),
                    ("high_freq_hz", 6200.0),
                    ("high_gain_db", -1.2),
                    ("output_gain_db", 0.0),
                    ("mix", 1.0),
                ])?,
            ),
        ],
    )?;
    let low_chords: [&[u8]; 4] = [
        &[50, 57, 60, 64],
        &[48, 55, 60, 62],
        &[45, 52, 57, 60],
        &[50, 57, 62, 65],
    ];
    let mut pad_low_notes = BTreeMap::new();
    for bar in (0..16u64).step_by(2) {
        let chord = low_chords[((bar / 2) as usize) % low_chords.len()];
        let vel = if bar < 4 {
            64
        } else if bar < 14 {
            84
        } else {
            66
        };
        push_chord(
            &mut project,
            &mut pad_low_notes,
            bar * BAR_TICKS,
            BAR_TICKS * 2 - HALF_BEAT,
            chord,
            vel,
        )?;
    }
    let (pad_low_track_id, _) = add_track(
        &mut project,
        TrackSpec {
            name: "Aurora Pad Low",
            gain_db: -4.5,
            pan: -0.15,
            color_index: 2,
            output_target: BusTarget::Bus(atmo_bus),
            sends: vec![(cathedral_bus, -6.5)],
            patch: pad_low_patch,
            clip_name: "Aurora Pad Bed",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: pad_low_notes,
        },
    )?;

    let mut pad_high_params = float_params(&[
        ("unison_spread_cents", 26.0),
        ("stereo_width", 0.96),
        ("cutoff_hz", 2400.0),
        ("resonance", 0.6),
        ("filter_lfo_rate_hz", 0.22),
        ("filter_lfo_depth_hz", 620.0),
        ("attack_ms", 1200.0),
        ("decay_ms", 1400.0),
        ("sustain", 0.82),
        ("release_ms", 3200.0),
        ("gain", 0.64),
    ])?;
    insert_enum(&mut pad_high_params, "waveform", "triangle")?;
    let (pad_high_patch, _) = build_linear_chain(
        &mut project,
        vec![
            (NODE_KIND_SYNTH_PAD, pad_high_params),
            (
                NODE_KIND_FX_STEREO_CHORUS,
                float_params(&[
                    ("rate_hz", 0.32),
                    ("depth_ms", 5.5),
                    ("delay_ms", 12.0),
                    ("feedback", 0.16),
                    ("stereo_width", 1.5),
                    ("mix", 0.42),
                ])?,
            ),
        ],
    )?;
    let high_chords: [&[u8]; 4] = [&[69, 72, 76], &[67, 72, 74], &[64, 69, 72], &[69, 74, 77]];
    let mut pad_high_notes = BTreeMap::new();
    for bar in (4..16u64).step_by(2) {
        let chord = high_chords[((bar / 2) as usize) % high_chords.len()];
        let vel = if bar < 12 {
            74
        } else if bar < 14 {
            88
        } else {
            62
        };
        push_chord(
            &mut project,
            &mut pad_high_notes,
            bar * BAR_TICKS,
            BAR_TICKS * 2 - HALF_BEAT,
            chord,
            vel,
        )?;
    }
    let _ = add_track(
        &mut project,
        TrackSpec {
            name: "Aurora Pad High",
            gain_db: -6.5,
            pan: 0.18,
            color_index: 3,
            output_target: BusTarget::Bus(atmo_bus),
            sends: vec![(cathedral_bus, -5.0), (shimmer_bus, -9.0)],
            patch: pad_high_patch,
            clip_name: "Aurora Air Layer",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: pad_high_notes,
        },
    )?;

    let (harp_patch, _) = build_linear_chain(
        &mut project,
        vec![
            (
                NODE_KIND_SYNTH_PLUCK,
                float_params(&[
                    ("damping", 0.24),
                    ("brightness", 0.72),
                    ("decay_factor", 0.9965),
                    ("pick_position", 0.22),
                    ("body_resonance", 0.58),
                    ("inharmonicity", 0.08),
                    ("mute_amount", 0.05),
                    ("stereo_spread", 0.65),
                    ("gain", 0.76),
                ])?,
            ),
            (
                NODE_KIND_FX_PARAMETRIC_EQ,
                float_params(&[
                    ("low_freq_hz", 240.0),
                    ("low_gain_db", -2.5),
                    ("mid_freq_hz", 2200.0),
                    ("mid_gain_db", 1.5),
                    ("mid_q", 1.2),
                    ("high_freq_hz", 7800.0),
                    ("high_gain_db", 1.2),
                    ("output_gain_db", 0.0),
                    ("mix", 1.0),
                ])?,
            ),
        ],
    )?;
    let harp_arps: [[u8; 8]; 4] = [
        [50, 57, 62, 65, 69, 65, 62, 57],
        [48, 55, 60, 64, 67, 64, 60, 55],
        [45, 52, 57, 60, 64, 60, 57, 52],
        [50, 57, 62, 64, 69, 65, 62, 57],
    ];
    let mut harp_notes = BTreeMap::new();
    for bar in 2..16u64 {
        let arp = harp_arps[((bar / 2) as usize) % harp_arps.len()];
        for (step, &pitch) in arp.iter().enumerate() {
            let offset = bar * BAR_TICKS + (step as u64) * HALF_BEAT;
            let vel = if step % 2 == 0 { 76 } else { 62 };
            push_note(&mut project, &mut harp_notes, offset, HALF_BEAT, pitch, vel)?;
        }
    }
    let _ = add_track(
        &mut project,
        TrackSpec {
            name: "Harp Pluck",
            gain_db: -5.5,
            pan: -0.28,
            color_index: 4,
            output_target: BusTarget::Bus(atmo_bus),
            sends: vec![(cathedral_bus, -6.0), (shimmer_bus, -7.5)],
            patch: harp_patch,
            clip_name: "Dorian Harp Arpeggio",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: harp_notes,
        },
    )?;

    let (wind_patch, _) = build_linear_chain(
        &mut project,
        vec![
            (
                NODE_KIND_SYNTH_WIND,
                float_params(&[
                    ("breath_pressure", 0.72),
                    ("reed_stiffness", 0.38),
                    ("blow_noise", 0.14),
                    ("bore_damping", 0.36),
                    ("attack_ms", 160.0),
                    ("release_ms", 380.0),
                    ("vibrato_rate_hz", 4.6),
                    ("vibrato_depth_cents", 18.0),
                    ("gain", 0.80),
                ])?,
            ),
            (
                NODE_KIND_FX_PARAMETRIC_EQ,
                float_params(&[
                    ("low_freq_hz", 260.0),
                    ("low_gain_db", -3.0),
                    ("mid_freq_hz", 1600.0),
                    ("mid_gain_db", 1.8),
                    ("mid_q", 1.3),
                    ("high_freq_hz", 6800.0),
                    ("high_gain_db", 1.0),
                    ("output_gain_db", 0.0),
                    ("mix", 1.0),
                ])?,
            ),
        ],
    )?;
    let wind_melody: &[(u64, u64, u8, u8)] = &[
        (4 * BAR_TICKS, PPQ * 3, 69, 78),
        (4 * BAR_TICKS + PPQ * 3, PPQ, 72, 74),
        (5 * BAR_TICKS, PPQ * 3, 74, 84),
        (6 * BAR_TICKS, PPQ * 2, 76, 82),
        (6 * BAR_TICKS + PPQ * 2, PPQ * 2, 72, 76),
        (7 * BAR_TICKS, PPQ * 3, 69, 78),
        (8 * BAR_TICKS, PPQ * 2, 74, 88),
        (8 * BAR_TICKS + PPQ * 2, PPQ * 2, 77, 92),
        (9 * BAR_TICKS, PPQ * 3, 76, 88),
        (9 * BAR_TICKS + PPQ * 3, PPQ, 74, 80),
        (10 * BAR_TICKS, PPQ * 2, 72, 84),
        (10 * BAR_TICKS + PPQ * 2, PPQ * 2, 69, 80),
        (11 * BAR_TICKS, PPQ * 3, 67, 78),
        (12 * BAR_TICKS, PPQ * 2, 74, 96),
        (12 * BAR_TICKS + PPQ * 2, PPQ * 2, 79, 100),
        (13 * BAR_TICKS, PPQ * 4, 81, 98),
        (14 * BAR_TICKS, PPQ * 4, 74, 76),
    ];
    let mut wind_notes = BTreeMap::new();
    for &(start, dur, pitch, vel) in wind_melody {
        push_note(&mut project, &mut wind_notes, start, dur, pitch, vel)?;
    }
    let (wind_track_id, _) = add_track(
        &mut project,
        TrackSpec {
            name: "Solo Wind",
            gain_db: -4.0,
            pan: 0.08,
            color_index: 5,
            output_target: BusTarget::Master,
            sends: vec![(cathedral_bus, -4.5), (shimmer_bus, -8.0)],
            patch: wind_patch,
            clip_name: "Solo Wind Theme",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: wind_notes,
        },
    )?;

    let mut bell_params = float_params(&[
        ("attack_ms", 8.0),
        ("decay_ms", 1400.0),
        ("sustain", 0.12),
        ("release_ms", 2200.0),
        ("detune_cents", 5.0),
        ("gain", 0.62),
    ])?;
    insert_enum(&mut bell_params, "waveform", "sine")?;
    let (bell_patch, _) = build_linear_chain(
        &mut project,
        vec![
            (NODE_KIND_SYNTH_POLY, bell_params),
            (
                NODE_KIND_FX_STEREO_CHORUS,
                float_params(&[
                    ("rate_hz", 0.45),
                    ("depth_ms", 4.0),
                    ("delay_ms", 9.0),
                    ("feedback", 0.12),
                    ("stereo_width", 1.4),
                    ("mix", 0.35),
                ])?,
            ),
        ],
    )?;
    let bell_pitches: [u8; 4] = [81, 79, 76, 86];
    let mut bell_notes = BTreeMap::new();
    for bar in (0..16u64).step_by(2) {
        let pitch = bell_pitches[((bar / 2) as usize) % bell_pitches.len()];
        push_note(
            &mut project,
            &mut bell_notes,
            bar * BAR_TICKS + PPQ,
            PPQ * 2,
            pitch,
            66,
        )?;
        push_note(
            &mut project,
            &mut bell_notes,
            (bar + 1) * BAR_TICKS + PPQ * 2,
            PPQ * 2,
            pitch - 5,
            58,
        )?;
    }
    let _ = add_track(
        &mut project,
        TrackSpec {
            name: "Glass Bell",
            gain_db: -8.0,
            pan: 0.34,
            color_index: 6,
            output_target: BusTarget::Bus(atmo_bus),
            sends: vec![(shimmer_bus, -6.0), (cathedral_bus, -7.0)],
            patch: bell_patch,
            clip_name: "Glass Bell Sparkles",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: bell_notes,
        },
    )?;

    let mut pulse_params = float_params(&[
        ("osc_mix", 0.45),
        ("detune_cents", 9.0),
        ("pulse_width", 0.42),
        ("glide_ms", 20.0),
        ("vibrato_rate_hz", 3.2),
        ("vibrato_depth_cents", 4.0),
        ("cutoff_hz", 1100.0),
        ("resonance", 1.6),
        ("filter_env_hz", 900.0),
        ("attack_ms", 12.0),
        ("decay_ms", 280.0),
        ("sustain", 0.25),
        ("release_ms", 260.0),
        ("drive", 1.4),
        ("gain", 0.66),
    ])?;
    insert_enum(&mut pulse_params, "waveform", "saw")?;
    let mut pulse_svf = float_params(&[("cutoff_hz", 1200.0), ("q", 1.1), ("mix", 1.0)])?;
    insert_enum(&mut pulse_svf, "mode", "lowpass")?;
    let (pulse_patch, pulse_nodes) = build_linear_chain(
        &mut project,
        vec![
            (NODE_KIND_SYNTH_LEAD, pulse_params),
            (NODE_KIND_FX_SVF_FILTER, pulse_svf),
        ],
    )?;
    let pulse_roots: [u8; 4] = [50, 48, 45, 50];
    let mut pulse_notes = BTreeMap::new();
    for bar in 6..14u64 {
        let root = pulse_roots[((bar / 2) as usize) % pulse_roots.len()];
        for step in 0..8u64 {
            let offset = bar * BAR_TICKS + step * HALF_BEAT;
            let pitch = if step % 4 == 3 { root + 7 } else { root };
            let vel = if bar >= 12 { 86 } else { 70 };
            push_note(
                &mut project,
                &mut pulse_notes,
                offset,
                HALF_BEAT - SIXTEENTH,
                pitch,
                vel,
            )?;
        }
    }
    let (pulse_track_id, _) = add_track(
        &mut project,
        TrackSpec {
            name: "Cinema Pulse",
            gain_db: -6.5,
            pan: -0.10,
            color_index: 7,
            output_target: BusTarget::Bus(atmo_bus),
            sends: vec![(cathedral_bus, -7.5)],
            patch: pulse_patch,
            clip_name: "Ostinato Pulse",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: pulse_notes,
        },
    )?;

    let (taiko_patch, _) = build_linear_chain(
        &mut project,
        vec![
            (
                NODE_KIND_DRUM_KIT,
                float_params(&[
                    ("kick_decay_ms", 620.0),
                    ("kick_pitch_hz", 42.0),
                    ("snare_tone", 0.35),
                    ("snare_decay_ms", 260.0),
                    ("hat_decay_ms", 180.0),
                    ("tom_tune_hz", 78.0),
                    ("gain", 0.88),
                ])?,
            ),
            (
                NODE_KIND_FX_COMPRESSOR,
                float_params(&[
                    ("threshold_db", -14.0),
                    ("ratio", 3.5),
                    ("knee_db", 4.0),
                    ("attack_ms", 15.0),
                    ("release_ms", 180.0),
                    ("makeup_gain_db", 2.0),
                    ("mix", 1.0),
                ])?,
            ),
        ],
    )?;
    let mut taiko_notes = BTreeMap::new();
    for bar in 8..14u64 {
        let base = bar * BAR_TICKS;
        let heavy = bar >= 12;
        push_note(
            &mut project,
            &mut taiko_notes,
            base,
            PPQ,
            36,
            if heavy { 112 } else { 94 },
        )?;
        push_note(
            &mut project,
            &mut taiko_notes,
            base + PPQ * 2,
            PPQ,
            41,
            if heavy { 98 } else { 80 },
        )?;
        push_note(
            &mut project,
            &mut taiko_notes,
            base + PPQ * 3 + HALF_BEAT,
            HALF_BEAT,
            45,
            if heavy { 92 } else { 72 },
        )?;
        if heavy {
            push_note(
                &mut project,
                &mut taiko_notes,
                base + PPQ,
                HALF_BEAT,
                37,
                74,
            )?;
            push_note(
                &mut project,
                &mut taiko_notes,
                base + PPQ * 3,
                HALF_BEAT,
                36,
                102,
            )?;
        }
    }
    let _ = add_track(
        &mut project,
        TrackSpec {
            name: "Taiko Percussion",
            gain_db: -4.0,
            pan: 0.0,
            color_index: 0,
            output_target: BusTarget::Master,
            sends: vec![(cathedral_bus, -6.0)],
            patch: taiko_patch,
            clip_name: "Cinematic Taiko Hits",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: taiko_notes,
        },
    )?;

    let mut horizon_params = float_params(&[
        ("attack_ms", 420.0),
        ("decay_ms", 900.0),
        ("sustain", 0.78),
        ("release_ms", 1800.0),
        ("detune_cents", 8.0),
        ("gain", 0.64),
    ])?;
    insert_enum(&mut horizon_params, "waveform", "triangle")?;
    let (horizon_patch, _) = build_linear_chain(
        &mut project,
        vec![
            (NODE_KIND_SYNTH_POLY, horizon_params),
            (
                NODE_KIND_FX_PARAMETRIC_EQ,
                float_params(&[
                    ("low_freq_hz", 200.0),
                    ("low_gain_db", -2.5),
                    ("mid_freq_hz", 1200.0),
                    ("mid_gain_db", 1.0),
                    ("mid_q", 1.0),
                    ("high_freq_hz", 6000.0),
                    ("high_gain_db", 0.8),
                    ("output_gain_db", 0.0),
                    ("mix", 1.0),
                ])?,
            ),
        ],
    )?;
    let horizon_chords: [&[u8]; 4] = [
        &[62, 65, 69, 72],
        &[60, 64, 67, 72],
        &[57, 60, 64, 69],
        &[62, 67, 69, 74],
    ];
    let mut horizon_notes = BTreeMap::new();
    for bar in (8..16u64).step_by(2) {
        let chord = horizon_chords[((bar / 2) as usize) % horizon_chords.len()];
        push_chord(
            &mut project,
            &mut horizon_notes,
            bar * BAR_TICKS,
            BAR_TICKS * 2 - HALF_BEAT,
            chord,
            if bar < 14 { 78 } else { 60 },
        )?;
    }
    let _ = add_track(
        &mut project,
        TrackSpec {
            name: "Horizon Chords",
            gain_db: -6.0,
            pan: 0.22,
            color_index: 1,
            output_target: BusTarget::Bus(atmo_bus),
            sends: vec![(cathedral_bus, -5.5)],
            patch: horizon_patch,
            clip_name: "Horizon String Swells",
            total_ticks: DEMO_SONG_TOTAL_TICKS,
            notes: horizon_notes,
        },
    )?;

    add_automation_lane(
        &mut project,
        AutomationTarget::TrackNodeParam {
            track_id: sub_track_id,
            node_id: sub_nodes[1],
            param_key: ParamKey::new("cutoff_hz")?,
        },
        &[
            (0, 140.0, AutomationCurve::Linear),
            (4 * BAR_TICKS, 260.0, AutomationCurve::Linear),
            (12 * BAR_TICKS, 680.0, AutomationCurve::Linear),
            (14 * BAR_TICKS, 220.0, AutomationCurve::Linear),
            (DEMO_SONG_TOTAL_TICKS, 130.0, AutomationCurve::Linear),
        ],
    )?;

    add_automation_lane(
        &mut project,
        AutomationTarget::TrackNodeParam {
            track_id: pad_low_track_id,
            node_id: pad_low_nodes[0],
            param_key: ParamKey::new("cutoff_hz")?,
        },
        &[
            (0, 360.0, AutomationCurve::Linear),
            (4 * BAR_TICKS, 1100.0, AutomationCurve::Linear),
            (12 * BAR_TICKS, 3400.0, AutomationCurve::Linear),
            (14 * BAR_TICKS, 1200.0, AutomationCurve::Linear),
            (DEMO_SONG_TOTAL_TICKS, 420.0, AutomationCurve::Linear),
        ],
    )?;

    add_automation_lane(
        &mut project,
        AutomationTarget::TrackNodeParam {
            track_id: pulse_track_id,
            node_id: pulse_nodes[1],
            param_key: ParamKey::new("cutoff_hz")?,
        },
        &[
            (6 * BAR_TICKS, 480.0, AutomationCurve::Linear),
            (10 * BAR_TICKS, 1800.0, AutomationCurve::Linear),
            (12 * BAR_TICKS, 3800.0, AutomationCurve::Linear),
            (14 * BAR_TICKS, 750.0, AutomationCurve::Linear),
        ],
    )?;

    add_automation_lane(
        &mut project,
        AutomationTarget::TrackGainDb {
            track_id: wind_track_id,
        },
        &[
            (0, -8.0, AutomationCurve::Linear),
            (4 * BAR_TICKS, -4.5, AutomationCurve::Linear),
            (12 * BAR_TICKS, -1.5, AutomationCurve::Linear),
            (14 * BAR_TICKS, -5.0, AutomationCurve::Linear),
            (DEMO_SONG_TOTAL_TICKS, -9.0, AutomationCurve::Linear),
        ],
    )?;

    project.master_fx = Some(build_master_fx_chain(
        &mut project,
        &MasterChainSpec {
            low_freq_hz: 65.0,
            low_gain_db: 1.0,
            mid_freq_hz: 1100.0,
            mid_gain_db: 0.4,
            high_freq_hz: 10500.0,
            high_gain_db: 1.2,
            comp_threshold_db: -15.0,
            comp_ratio: 2.2,
            comp_attack_ms: 25.0,
            comp_release_ms: 220.0,
            comp_makeup_db: 1.8,
            mono_bass_hz: 100.0,
            stereo_width: 1.16,
            limiter_threshold_db: -1.5,
            limiter_drive_db: 2.5,
            limiter_output_gain_db: -0.6,
        },
    )?);

    let registry = DspNodeRegistry::new();
    project.validate(&registry)?;
    Ok(Arc::new(project))
}
