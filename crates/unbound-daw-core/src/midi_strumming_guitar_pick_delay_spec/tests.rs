use super::{
    BoundaryPolicy, GuitarNoteInput, GuitarTuningPreset, MultiStrumSequencer, NoteOffAlignment,
    PickDelayConfig, PickDelayError, PickDelayPreset, StrokeKind, StrumDirection, TensionCurve,
    TimingUnit, VelocityDecayCurve, apply_pick_delay_strum, evaluate_tension_progress,
    evaluate_velocity_scale, resolve_spread_ticks,
};

fn e_major_open_chord() -> Vec<GuitarNoteInput> {
    vec![
        GuitarNoteInput::new(1, 40, 0, 960, 98).with_string(1),
        GuitarNoteInput::new(2, 47, 0, 960, 96).with_string(2),
        GuitarNoteInput::new(3, 52, 0, 960, 94).with_string(3),
        GuitarNoteInput::new(4, 56, 0, 960, 92).with_string(4),
        GuitarNoteInput::new(5, 59, 0, 960, 90).with_string(5),
        GuitarNoteInput::new(6, 64, 0, 960, 88).with_string(6),
    ]
}

#[test]
fn down_and_up_strum_ordering() {
    let chord = e_major_open_chord();
    let down_cfg = PickDelayConfig {
        direction: StrumDirection::Down,
        timing_unit: TimingUnit::Ticks,
        spread_ticks: 100,
        tension_curve: TensionCurve::Linear,
        tension_amount: 0.0,
        acceleration_bias: 0.0,
        pick_position: 0.5,
        micro_humanize_ticks: 0,
        ..PickDelayConfig::default()
    };
    let down_res = apply_pick_delay_strum(&chord, &down_cfg, 0);
    assert!(down_res.is_ok());
    let Ok(down) = down_res else {
        return;
    };
    assert_eq!(down.summary.stroke, StrokeKind::DownStroke);
    assert_eq!(down.notes[0].pitch, 40);
    assert_eq!(down.notes[5].pitch, 64);
    for pair in down.notes.windows(2) {
        assert!(pair[0].delayed_start_tick <= pair[1].delayed_start_tick);
        assert!(pair[0].pitch < pair[1].pitch);
    }

    let up_cfg = PickDelayConfig {
        direction: StrumDirection::Up,
        ..down_cfg
    };
    let up_res = apply_pick_delay_strum(&chord, &up_cfg, 0);
    assert!(up_res.is_ok());
    let Ok(up) = up_res else {
        return;
    };
    assert_eq!(up.summary.stroke, StrokeKind::UpStroke);
    assert_eq!(up.notes[0].pitch, 64);
    assert_eq!(up.notes[5].pitch, 40);
    for pair in up.notes.windows(2) {
        assert!(pair[0].delayed_start_tick <= pair[1].delayed_start_tick);
        assert!(pair[0].pitch > pair[1].pitch);
    }
}

#[test]
fn alternate_and_custom_pattern_sequencer() {
    let chord = e_major_open_chord();
    let cfg = PickDelayConfig {
        direction: StrumDirection::PatternCustom,
        custom_pattern: vec![
            StrokeKind::DownStroke,
            StrokeKind::DownStroke,
            StrokeKind::UpStroke,
        ],
        timing_unit: TimingUnit::Ticks,
        spread_ticks: 60,
        micro_humanize_ticks: 0,
        ..PickDelayConfig::default()
    };
    let seq_res = MultiStrumSequencer::new(cfg);
    assert!(seq_res.is_ok());
    let Ok(mut seq) = seq_res else {
        return;
    };
    let r0 = seq.process_chord(&chord);
    let r1 = seq.process_chord(&chord);
    let r2 = seq.process_chord(&chord);
    let r3 = seq.process_chord(&chord);
    assert!(r0.is_ok() && r1.is_ok() && r2.is_ok() && r3.is_ok());
    if let (Ok(b0), Ok(b1), Ok(b2), Ok(b3)) = (r0, r1, r2, r3) {
        assert_eq!(b0.summary.stroke, StrokeKind::DownStroke);
        assert_eq!(b1.summary.stroke, StrokeKind::DownStroke);
        assert_eq!(b2.summary.stroke, StrokeKind::UpStroke);
        assert_eq!(b3.summary.stroke, StrokeKind::DownStroke);
    }
    assert_eq!(seq.step_counter(), 4);
    assert_ne!(seq.sequence_digest(), 0);
    seq.reset();
    assert_eq!(seq.step_counter(), 0);
    assert!(seq.history().is_empty());
}

#[test]
fn tension_curve_nonlinear_acceleration_shape() {
    let lin = evaluate_tension_progress(0.5, TensionCurve::Linear, 0.8, 0.0);
    let accel = evaluate_tension_progress(0.5, TensionCurve::Accelerate, 0.8, 0.0);
    let decel = evaluate_tension_progress(0.5, TensionCurve::Decelerate, 0.8, 0.0);
    let whip = evaluate_tension_progress(0.5, TensionCurve::ExponentialWhip, 0.8, 0.0);
    let scurve = evaluate_tension_progress(0.5, TensionCurve::SCurve, 0.8, 0.0);

    assert!((lin - 0.5).abs() < 1e-9);
    assert!(accel > 0.5);
    assert!(decel < 0.5);
    assert!(whip < 0.5);
    assert!((scurve - 0.5).abs() < 1e-9);
    assert_eq!(
        evaluate_tension_progress(0.0, TensionCurve::Accelerate, 0.9, 0.4),
        0.0
    );
    assert_eq!(
        evaluate_tension_progress(1.0, TensionCurve::Decelerate, 0.9, -0.4),
        1.0
    );
}

#[test]
fn velocity_decay_curves_and_tilt() {
    let flat = evaluate_velocity_scale(0.8, VelocityDecayCurve::Flat, -0.5, 0.5);
    let lin_decay = evaluate_velocity_scale(0.8, VelocityDecayCurve::Linear, -0.5, 0.5);
    let log_decay = evaluate_velocity_scale(0.5, VelocityDecayCurve::Logarithmic, -0.5, 0.5);
    let exp_decay = evaluate_velocity_scale(0.5, VelocityDecayCurve::Exponential, -0.5, 0.5);
    let edge_mid = evaluate_velocity_scale(0.5, VelocityDecayCurve::ConcaveHighlight, 0.4, 0.5);
    let edge_end = evaluate_velocity_scale(1.0, VelocityDecayCurve::ConcaveHighlight, 0.4, 0.5);

    assert!(lin_decay < flat);
    assert!(log_decay < exp_decay);
    assert!(edge_end > edge_mid);
}

#[test]
fn note_off_alignment_modes_and_clip_boundary() {
    let chord = vec![
        GuitarNoteInput::new(1, 40, 100, 400, 96).with_string(1),
        GuitarNoteInput::new(2, 47, 100, 700, 92).with_string(2),
        GuitarNoteInput::new(3, 52, 100, 500, 90).with_string(3),
    ];
    let latest_cfg = PickDelayConfig {
        timing_unit: TimingUnit::Ticks,
        spread_ticks: 90,
        note_off_alignment: NoteOffAlignment::AlignToLatestEnd,
        micro_humanize_ticks: 0,
        ..PickDelayConfig::default()
    };
    let latest_res = apply_pick_delay_strum(&chord, &latest_cfg, 0);
    assert!(latest_res.is_ok());
    if let Ok(res) = latest_res {
        for note in &res.notes {
            assert_eq!(note.aligned_end_tick, 800);
        }
    }

    let strict_cfg = PickDelayConfig {
        max_clip_end_tick: Some(750),
        boundary_policy: BoundaryPolicy::StrictError,
        ..latest_cfg.clone()
    };
    let strict_err = apply_pick_delay_strum(&chord, &strict_cfg, 0);
    assert!(matches!(
        strict_err,
        Err(PickDelayError::ClipBoundaryExceeded { .. })
    ));

    let clamp_cfg = PickDelayConfig {
        max_clip_end_tick: Some(750),
        boundary_policy: BoundaryPolicy::ClampSafe,
        ..latest_cfg
    };
    let clamp_res = apply_pick_delay_strum(&chord, &clamp_cfg, 0);
    assert!(clamp_res.is_ok());
    if let Ok(res) = clamp_res {
        assert!(res.summary.clamped_count > 0);
        for note in &res.notes {
            assert!(note.aligned_end_tick <= 750);
        }
    }
}

#[test]
fn presets_tunings_and_chinese_errors() {
    let presets = [
        PickDelayPreset::AcousticFolkDown,
        PickDelayPreset::FunkTightAlternate,
        PickDelayPreset::PopUpBright,
        PickDelayPreset::BalladSlowArpStrum,
        PickDelayPreset::RockPowerMute,
    ];
    let chord = e_major_open_chord();
    for preset in presets {
        let cfg = preset.build_config();
        let spread = resolve_spread_ticks(&cfg);
        assert!(spread.is_ok());
        let res = apply_pick_delay_strum(&chord, &cfg, 0);
        assert!(res.is_ok());
        assert!(!preset.label_zh().is_empty());
    }

    let tunings = [
        GuitarTuningPreset::StandardSix,
        GuitarTuningPreset::DropD,
        GuitarTuningPreset::OpenG,
        GuitarTuningPreset::UkuleleFour,
        GuitarTuningPreset::SevenStringStandard,
        GuitarTuningPreset::TwelveStringPaired,
    ];
    for tuning in tunings {
        assert_eq!(tuning.open_midi_pitches().len(), tuning.string_count());
        assert!(!tuning.label_zh().is_empty());
    }

    let empty_err = apply_pick_delay_strum(&[], &PickDelayConfig::default(), 0);
    assert!(matches!(empty_err, Err(PickDelayError::EmptyChordNotes)));
    if let Err(err) = empty_err {
        assert!(err.message_zh().contains("不能为空"));
    }

    let dup_chord = vec![
        GuitarNoteInput::new(42, 40, 0, 480, 90),
        GuitarNoteInput::new(42, 47, 0, 480, 90),
    ];
    let dup_err = apply_pick_delay_strum(&dup_chord, &PickDelayConfig::default(), 0);
    assert!(matches!(
        dup_err,
        Err(PickDelayError::DuplicateNoteId { id: 42 })
    ));

    let bad_pattern_cfg = PickDelayConfig {
        direction: StrumDirection::PatternCustom,
        custom_pattern: Vec::new(),
        ..PickDelayConfig::default()
    };
    let pat_err = apply_pick_delay_strum(&chord, &bad_pattern_cfg, 0);
    assert!(matches!(pat_err, Err(PickDelayError::EmptyCustomPattern)));
}

#[test]
fn deterministic_digest_and_ms_conversion() {
    let chord = e_major_open_chord();
    let cfg = PickDelayPreset::AcousticFolkDown.build_config();
    let first = apply_pick_delay_strum(&chord, &cfg, 0);
    let second = apply_pick_delay_strum(&chord, &cfg, 0);
    assert!(first.is_ok() && second.is_ok());
    if let (Ok(r1), Ok(r2)) = (first, second) {
        assert_eq!(r1.summary.digest_fnv1a64, r2.summary.digest_fnv1a64);
        assert_eq!(r1.notes, r2.notes);
        assert!(r1.summary.total_spread_ticks > 0);
        assert_eq!(r1.summary.string_counts.len(), 6);
    }
}
