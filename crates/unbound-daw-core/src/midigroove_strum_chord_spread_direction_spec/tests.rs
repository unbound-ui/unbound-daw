use super::*;

fn sample_c_major_chord() -> Vec<ChordNoteInput> {
    vec![
        ChordNoteInput {
            note_id: 1,
            pitch: 48,
            velocity: 100,
            start_tick: 480,
            duration_ticks: 480,
            channel: 0,
        },
        ChordNoteInput {
            note_id: 2,
            pitch: 55,
            velocity: 96,
            start_tick: 480,
            duration_ticks: 480,
            channel: 0,
        },
        ChordNoteInput {
            note_id: 3,
            pitch: 60,
            velocity: 92,
            start_tick: 480,
            duration_ticks: 480,
            channel: 0,
        },
        ChordNoteInput {
            note_id: 4,
            pitch: 64,
            velocity: 88,
            start_tick: 480,
            duration_ticks: 480,
            channel: 0,
        },
    ]
}

#[test]
fn down_strum_orders_low_to_high_linear_spread() {
    let notes = sample_c_major_chord();
    let cfg = StrumConfig {
        direction: StrumDirection::Down,
        curve: SpreadCurve::Linear,
        total_spread_ticks: 90,
        tail_align: TailAlignMode::PreserveDuration,
        velocity_ramp: VelocityRamp::None,
        min_duration_ticks: 1,
        max_start_delta_ticks: 10,
        micro_jitter_ticks: 0,
        jitter_seed: 0,
        preserve_pitch_tie_order: true,
    };
    let report = compute_strum_plan(&notes, &cfg);
    assert!(report.is_ok());
    let report = match report {
        Ok(r) => r,
        Err(_) => return,
    };
    assert_eq!(report.total_chords, 1);
    assert_eq!(report.total_notes, 4);
    let pitches: Vec<u8> = report.notes.iter().map(|n| n.pitch).collect();
    assert_eq!(pitches, vec![48, 55, 60, 64]);
    let offsets: Vec<u64> = report.notes.iter().map(|n| n.offset_ticks).collect();
    assert_eq!(offsets, vec![0, 30, 60, 90]);
    let ends: Vec<u64> = report.notes.iter().map(|n| n.aligned_end_tick).collect();
    assert_eq!(ends, vec![960, 990, 1020, 1050]);
}

#[test]
fn up_strum_orders_high_to_low() {
    let notes = sample_c_major_chord();
    let cfg = StrumConfig::default_harp_spread(60);
    let report = compute_strum_plan(&notes, &cfg);
    assert!(report.is_ok());
    let report = match report {
        Ok(r) => r,
        Err(_) => return,
    };
    let pitches: Vec<u8> = report.notes.iter().map(|n| n.pitch).collect();
    assert_eq!(pitches, vec![64, 60, 55, 48]);
    assert_eq!(report.chords[0].resolved_direction, ResolvedDirection::Up);
}

#[test]
fn alternate_direction_switches_per_chord() {
    let mut notes = sample_c_major_chord();
    for i in 0..4 {
        let mut copy = notes[i];
        copy.note_id += 10;
        copy.start_tick = 1920;
        notes.push(copy);
    }
    let cfg = StrumConfig::default_guitar_alternate(60);
    let report = compute_strum_plan(&notes, &cfg);
    assert!(report.is_ok());
    let report = match report {
        Ok(r) => r,
        Err(_) => return,
    };
    assert_eq!(report.total_chords, 2);
    assert_eq!(report.chords[0].resolved_direction, ResolvedDirection::Down);
    assert_eq!(report.chords[1].resolved_direction, ResolvedDirection::Up);
}

#[test]
fn outside_in_and_inside_out_orders() {
    let notes = sample_c_major_chord();
    let (res_oi, oi) = resolve_chord_order(&notes, StrumDirection::OutsideIn, 0, true);
    assert_eq!(res_oi, ResolvedDirection::OutsideIn);
    let oi_pitches: Vec<u8> = oi.iter().map(|&i| notes[i].pitch).collect();
    assert_eq!(oi_pitches, vec![48, 64, 55, 60]);

    let (res_io, io) = resolve_chord_order(&notes, StrumDirection::InsideOut, 0, true);
    assert_eq!(res_io, ResolvedDirection::InsideOut);
    let io_pitches: Vec<u8> = io.iter().map(|&i| notes[i].pitch).collect();
    assert_eq!(io_pitches, vec![55, 60, 48, 64]);
}

#[test]
fn random_seeded_is_deterministic() {
    let notes = sample_c_major_chord();
    let (_, order_a) =
        resolve_chord_order(&notes, StrumDirection::RandomSeeded { seed: 42 }, 0, true);
    let (_, order_b) =
        resolve_chord_order(&notes, StrumDirection::RandomSeeded { seed: 42 }, 0, true);
    assert_eq!(order_a, order_b);
}

#[test]
fn spread_curves_are_bounded_and_monotonic() {
    let curves = [
        SpreadCurve::Linear,
        SpreadCurve::Accelerando { power: 2.5 },
        SpreadCurve::Ritardando { power: 2.5 },
        SpreadCurve::SCurve,
        SpreadCurve::Exponential { tension: 3.0 },
        SpreadCurve::Exponential { tension: -3.0 },
        SpreadCurve::Exponential { tension: 0.0 },
    ];
    for curve in curves {
        let mut prev = -0.01;
        for step in 0..=10 {
            let t = (step as f64) / 10.0;
            let val = evaluate_spread_curve(curve, t);
            assert!(val.is_ok());
            let v = match val {
                Ok(x) => x,
                Err(_) => return,
            };
            assert!((0.0..=1.0).contains(&v));
            assert!(v >= prev - 1e-12);
            prev = v;
        }
    }
}

#[test]
fn tail_align_modes_and_min_duration_clamping() {
    let notes = vec![
        ChordNoteInput {
            note_id: 1,
            pitch: 60,
            velocity: 90,
            start_tick: 0,
            duration_ticks: 40,
            channel: 0,
        },
        ChordNoteInput {
            note_id: 2,
            pitch: 64,
            velocity: 90,
            start_tick: 0,
            duration_ticks: 40,
            channel: 0,
        },
    ];
    let cfg = StrumConfig {
        direction: StrumDirection::Down,
        curve: SpreadCurve::Linear,
        total_spread_ticks: 100,
        tail_align: TailAlignMode::AlignToChordEnd,
        velocity_ramp: VelocityRamp::None,
        min_duration_ticks: 20,
        max_start_delta_ticks: 5,
        micro_jitter_ticks: 0,
        jitter_seed: 0,
        preserve_pitch_tie_order: true,
    };
    let report = compute_strum_plan(&notes, &cfg);
    assert!(report.is_ok());
    let report = match report {
        Ok(r) => r,
        Err(_) => return,
    };
    assert_eq!(report.total_clamped_notes, 1);
    assert_eq!(report.notes[1].strummed_start_tick, 100);
    assert_eq!(report.notes[1].aligned_end_tick, 120);

    let grid_cfg = StrumConfig {
        tail_align: TailAlignMode::AlignToGridEnd { grid_ticks: 120 },
        ..cfg
    };
    let grid_report = compute_strum_plan(&notes, &grid_cfg);
    assert!(grid_report.is_ok());
    let grid_report = match grid_report {
        Ok(r) => r,
        Err(_) => return,
    };
    for n in &grid_report.notes {
        assert_eq!(n.aligned_end_tick % 120, 0);
        assert_eq!(n.aligned_end_tick, 240);
    }
}

#[test]
fn velocity_ramp_scales_and_clamps() {
    let notes = sample_c_major_chord();
    let cfg = StrumConfig {
        velocity_ramp: VelocityRamp::AccentFirst {
            first_scale: 1.5,
            rest_scale: 0.5,
        },
        ..StrumConfig::default_guitar_down(60)
    };
    let report = compute_strum_plan(&notes, &cfg);
    assert!(report.is_ok());
    let report = match report {
        Ok(r) => r,
        Err(_) => return,
    };
    assert_eq!(report.notes[0].velocity, 127);
    assert_eq!(report.notes[1].velocity, 48);
    assert_eq!(report.notes[2].velocity, 46);
    assert_eq!(report.notes[3].velocity, 44);
}

#[test]
fn validation_rejects_invalid_inputs_with_chinese_errors() {
    let mut bad = sample_c_major_chord();
    bad[0].pitch = 128;
    let err = validate_chord_notes(&bad).err();
    assert!(err.is_some());
    if let Some(e) = err {
        assert!(e.to_string().contains("音高"));
    }

    let bad_cfg = StrumConfig {
        min_duration_ticks: 0,
        ..StrumConfig::default_guitar_down(40)
    };
    let err2 = validate_strum_config(&bad_cfg).err();
    assert!(err2.is_some());
    if let Some(e) = err2 {
        assert!(e.to_string().contains("最小时值"));
    }

    let bad_grid = StrumConfig {
        tail_align: TailAlignMode::AlignToGridEnd { grid_ticks: 0 },
        ..StrumConfig::default_guitar_down(40)
    };
    let err3 = validate_strum_config(&bad_grid).err();
    assert!(err3.is_some());
    if let Some(e) = err3 {
        assert!(e.to_string().contains("网格"));
    }
}

#[test]
fn histogram_counts_offset_buckets() {
    let notes = sample_c_major_chord();
    let cfg = StrumConfig {
        total_spread_ticks: 0,
        ..StrumConfig::default_guitar_down(0)
    };
    let report = compute_strum_plan(&notes, &cfg);
    assert!(report.is_ok());
    let report = match report {
        Ok(r) => r,
        Err(_) => return,
    };
    let hist = compute_note_delta_histogram(&report);
    assert_eq!(hist.get(&0).copied(), Some(4));
}

#[test]
fn empty_input_returns_empty_report() {
    let report = compute_strum_plan(&[], &StrumConfig::default_guitar_down(40));
    assert!(report.is_ok());
    let report = match report {
        Ok(r) => r,
        Err(_) => return,
    };
    assert_eq!(report.total_notes, 0);
    assert_eq!(report.total_chords, 0);
    assert!(report.touched_channels.is_empty());
}
