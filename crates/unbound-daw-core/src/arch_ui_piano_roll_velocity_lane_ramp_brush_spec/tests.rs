use super::*;

fn sample_stroke(stroke_id: u64, start_tick: u64, end_tick: u64) -> RampBrushStroke {
    RampBrushStroke {
        stroke_id,
        start_tick,
        end_tick,
        start_velocity: 32,
        end_velocity: 112,
        curve: RampCurveKind::Linear,
        blend_mode: BlendMode::Replace,
        scope: SelectionScope::AllInTimeRange,
        snap_step: 1,
        clamp_min: 1,
        clamp_max: 127,
        jitter: JitterConfig::default(),
    }
}

fn sample_note(id: u64, tick: u64, pitch: u8, channel: u8, velocity: u8) -> VelocityNoteSnapshot {
    VelocityNoteSnapshot {
        id: NoteId(id),
        tick,
        pitch,
        channel,
        velocity,
        selected: false,
        locked: false,
    }
}

fn build_demo_controller() -> Result<VelocityLaneController, VelocityLaneError> {
    let mut ctrl = VelocityLaneController::new(8)?;
    ctrl.insert_note(sample_note(1, 0, 60, 0, 64))?;
    ctrl.insert_note(sample_note(2, 240, 64, 0, 64))?;
    ctrl.insert_note(sample_note(3, 480, 67, 0, 64))?;
    ctrl.insert_note(sample_note(4, 720, 72, 1, 80))?;
    ctrl.insert_note(sample_note(5, 960, 60, 0, 50))?;
    Ok(ctrl)
}

#[test]
fn linear_ramp_forward_and_reverse_match() -> Result<(), VelocityLaneError> {
    let ctrl = build_demo_controller()?;
    let forward = sample_stroke(10, 0, 960);
    let mut reverse = sample_stroke(11, 960, 0);
    reverse.start_velocity = 112;
    reverse.end_velocity = 32;

    let p_fwd = ctrl.preview_stroke(&forward)?;
    let p_rev = ctrl.preview_stroke(&reverse)?;

    assert_eq!(p_fwd.affected_count, 5);
    assert_eq!(p_rev.affected_count, 5);
    assert_eq!(p_fwd.normalized_start_tick, 0);
    assert_eq!(p_rev.normalized_start_tick, 0);
    assert_eq!(p_fwd.normalized_end_tick, 960);
    assert_eq!(p_rev.normalized_end_tick, 960);

    let c1_fwd = p_fwd.changes.get(&NoteId(1)).map(|c| c.after_velocity);
    let c3_fwd = p_fwd.changes.get(&NoteId(3)).map(|c| c.after_velocity);
    let c5_fwd = p_fwd.changes.get(&NoteId(5)).map(|c| c.after_velocity);
    assert_eq!(c1_fwd, Some(32));
    assert_eq!(c3_fwd, Some(72));
    assert_eq!(c5_fwd, Some(112));
    assert_eq!(
        c1_fwd,
        p_rev.changes.get(&NoteId(1)).map(|c| c.after_velocity)
    );
    assert_eq!(
        c3_fwd,
        p_rev.changes.get(&NoteId(3)).map(|c| c.after_velocity)
    );
    assert_eq!(
        c5_fwd,
        p_rev.changes.get(&NoteId(5)).map(|c| c.after_velocity)
    );
    Ok(())
}

#[test]
fn curves_preserve_endpoints_and_monotonic_shape() -> Result<(), VelocityLaneError> {
    let curves = [
        RampCurveKind::Linear,
        RampCurveKind::EaseInQuad,
        RampCurveKind::EaseOutQuad,
        RampCurveKind::EaseInOutCubic,
        RampCurveKind::Exponential {
            tension_permille: 600,
        },
        RampCurveKind::Logarithmic {
            tension_permille: 500,
        },
        RampCurveKind::SCurve {
            steepness_permille: 700,
        },
        RampCurveKind::Stepped { steps: 4 },
    ];
    for curve in curves {
        curve.validate()?;
        let start = curve.evaluate(0.0);
        let mid = curve.evaluate(0.5);
        let end = curve.evaluate(1.0);
        assert!((start - 0.0).abs() < 1e-6);
        assert!((end - 1.0).abs() < 1e-6);
        assert!((0.0..=1.0).contains(&mid));
    }
    assert!(RampCurveKind::EaseInQuad.evaluate(0.5) < 0.5);
    assert!(RampCurveKind::EaseOutQuad.evaluate(0.5) > 0.5);
    assert!((RampCurveKind::EaseInOutCubic.evaluate(0.5) - 0.5).abs() < 1e-6);
    Ok(())
}

#[test]
fn blend_modes_behave_as_specified() {
    assert_eq!(BlendMode::Replace.apply(50, 90), 90);
    assert_eq!(BlendMode::Offset.apply(50, 84), 70);
    assert_eq!(BlendMode::MinCap.apply(50, 90), 50);
    assert_eq!(BlendMode::MaxCap.apply(50, 90), 90);
    assert_eq!(
        BlendMode::Mix {
            weight_permille: 500
        }
        .apply(40, 100),
        70
    );
    assert_eq!(BlendMode::Scale.apply(100, 127), 100);
}

#[test]
fn scope_and_locked_filtering_work() -> Result<(), VelocityLaneError> {
    let mut ctrl = VelocityLaneController::default();
    let mut n1 = sample_note(1, 0, 60, 0, 60);
    n1.selected = true;
    let mut n2 = sample_note(2, 240, 64, 0, 60);
    n2.selected = true;
    n2.locked = true;
    let n3 = sample_note(3, 480, 67, 1, 60);
    ctrl.insert_note(n1)?;
    ctrl.insert_note(n2)?;
    ctrl.insert_note(n3)?;

    let mut stroke = sample_stroke(20, 0, 480);
    stroke.scope = SelectionScope::SelectedOnly;
    let preview = ctrl.preview_stroke(&stroke)?;
    assert_eq!(preview.affected_count, 1);
    assert_eq!(preview.skipped_locked_count, 1);
    assert_eq!(preview.skipped_scope_count, 1);
    assert!(preview.changes.contains_key(&NoteId(1)));
    assert!(!preview.changes.contains_key(&NoteId(2)));

    let mut pitches = BTreeSet::new();
    pitches.insert(67);
    stroke.scope = SelectionScope::PitchSet(pitches);
    let p_pitch = ctrl.preview_stroke(&stroke)?;
    assert_eq!(p_pitch.affected_count, 1);
    assert!(p_pitch.changes.contains_key(&NoteId(3)));

    stroke.scope = SelectionScope::ChannelFilter(1);
    let p_ch = ctrl.preview_stroke(&stroke)?;
    assert_eq!(p_ch.affected_count, 1);
    assert!(p_ch.changes.contains_key(&NoteId(3)));
    Ok(())
}

#[test]
fn deterministic_jitter_and_chord_lock() -> Result<(), VelocityLaneError> {
    let mut ctrl = VelocityLaneController::default();
    ctrl.insert_note(sample_note(10, 480, 60, 0, 70))?;
    ctrl.insert_note(sample_note(11, 480, 64, 0, 70))?;
    ctrl.insert_note(sample_note(12, 480, 67, 0, 70))?;

    let mut stroke = sample_stroke(30, 0, 960);
    stroke.jitter = JitterConfig {
        enabled: true,
        amount: 16,
        distribution: JitterDistribution::GaussianApprox,
        seed: 12345,
        preserve_min_floor: 20,
        preserve_max_ceil: 110,
        chord_lock_same_tick: true,
        accent_step_every_n: None,
    };

    let p1 = ctrl.preview_stroke(&stroke)?;
    let p2 = ctrl.preview_stroke(&stroke)?;
    assert_eq!(p1, p2);

    let d10 = p1.changes.get(&NoteId(10)).map(|c| c.jitter_delta);
    let d11 = p1.changes.get(&NoteId(11)).map(|c| c.jitter_delta);
    let d12 = p1.changes.get(&NoteId(12)).map(|c| c.jitter_delta);
    assert_eq!(d10, d11);
    assert_eq!(d11, d12);

    let p_reseed = ctrl.reseed_preview(&stroke, 99999)?;
    let d10_alt = p_reseed.changes.get(&NoteId(10)).map(|c| c.jitter_delta);
    assert!(d10_alt.is_some());
    Ok(())
}

#[test]
fn jitter_accent_step_suppression_and_bipolar_bounds() -> Result<(), VelocityLaneError> {
    let ctrl = build_demo_controller()?;
    let mut stroke = sample_stroke(40, 0, 960);
    stroke.jitter = JitterConfig {
        enabled: true,
        amount: 10,
        distribution: JitterDistribution::BipolarAccent {
            accent_prob_permille: 1000,
            accent_boost: 8,
        },
        seed: 77,
        preserve_min_floor: 15,
        preserve_max_ceil: 120,
        chord_lock_same_tick: false,
        accent_step_every_n: Some(2),
    };
    let preview = ctrl.preview_stroke(&stroke)?;
    assert_eq!(
        preview.changes.get(&NoteId(1)).map(|c| c.jitter_delta),
        Some(0)
    );
    assert_eq!(
        preview.changes.get(&NoteId(3)).map(|c| c.jitter_delta),
        Some(0)
    );
    for change in preview.changes.values() {
        assert!((15..=120).contains(&change.after_velocity));
    }
    Ok(())
}

#[test]
fn commit_undo_redo_and_history_limit() -> Result<(), VelocityLaneError> {
    let mut ctrl = VelocityLaneController::new(2)?;
    ctrl.insert_note(sample_note(1, 0, 60, 0, 50))?;
    ctrl.insert_note(sample_note(2, 480, 64, 0, 50))?;

    let mut s1 = sample_stroke(101, 0, 480);
    s1.start_velocity = 20;
    s1.end_velocity = 60;
    ctrl.commit_stroke(&s1)?;
    assert_eq!(ctrl.get_note(NoteId(1)).map(|n| n.velocity), Some(20));

    let mut s2 = sample_stroke(102, 0, 480);
    s2.start_velocity = 40;
    s2.end_velocity = 80;
    ctrl.commit_stroke(&s2)?;
    assert_eq!(ctrl.get_note(NoteId(1)).map(|n| n.velocity), Some(40));

    let mut s3 = sample_stroke(103, 0, 480);
    s3.start_velocity = 90;
    s3.end_velocity = 120;
    ctrl.commit_stroke(&s3)?;
    assert_eq!(ctrl.export_summary().undo_depth, 2);
    assert!(matches!(
        ctrl.has_stroke_in_history(101),
        Err(VelocityLaneError::StrokeNotFound { stroke_id: 101 })
    ));

    let undone = ctrl.undo()?;
    assert_eq!(undone, 103);
    assert_eq!(ctrl.get_note(NoteId(1)).map(|n| n.velocity), Some(40));
    assert_eq!(ctrl.export_summary().redo_depth, 1);

    let redone = ctrl.redo()?;
    assert_eq!(redone, 103);
    assert_eq!(ctrl.get_note(NoteId(1)).map(|n| n.velocity), Some(90));
    Ok(())
}

#[test]
fn snap_step_and_polyline_envelope_generation() -> Result<(), VelocityLaneError> {
    let ctrl = build_demo_controller()?;
    let mut stroke = sample_stroke(50, 0, 960);
    stroke.snap_step = 10;
    stroke.jitter = JitterConfig {
        enabled: true,
        amount: 12,
        distribution: JitterDistribution::Triangular,
        seed: 42,
        preserve_min_floor: 10,
        preserve_max_ceil: 110,
        chord_lock_same_tick: false,
        accent_step_every_n: None,
    };

    let preview = ctrl.preview_stroke(&stroke)?;
    for change in preview.changes.values() {
        assert!((10..=110).contains(&change.after_velocity));
    }

    let polyline = compute_ramp_polyline_points(&stroke, 4)?;
    assert_eq!(polyline.len(), 5);
    assert_eq!(polyline[0].tick, 0);
    assert_eq!(polyline[4].tick, 960);

    let bands = compute_jitter_envelope(&stroke, 4)?;
    assert_eq!(bands.len(), 5);
    for band in &bands {
        assert!(band.lower_velocity <= band.upper_velocity);
        assert!(band.lower_velocity >= 10);
        assert!(band.upper_velocity <= 110);
    }
    Ok(())
}

#[test]
fn validation_errors_are_simplified_chinese() {
    let mut stroke = sample_stroke(60, 100, 100);
    let err_zero = stroke.validate();
    assert!(matches!(err_zero, Err(VelocityLaneError::ZeroTickSpan)));
    if let Err(err) = err_zero {
        assert!(err.to_string().contains("斜坡画笔"));
    }

    stroke.end_tick = 200;
    stroke.start_velocity = 0;
    if let Err(err) = stroke.validate() {
        assert!(err.to_string().contains("起始力度"));
    } else {
        assert!(false);
    }

    stroke.start_velocity = 40;
    stroke.snap_step = 0;
    assert!(matches!(
        stroke.validate(),
        Err(VelocityLaneError::InvalidSnapStep { step: 0 })
    ));

    stroke.snap_step = 1;
    stroke.curve = RampCurveKind::Stepped { steps: 1 };
    assert!(matches!(
        stroke.validate(),
        Err(VelocityLaneError::InvalidCurveParam { .. })
    ));

    let theme = VelocityLaneVisualTheme::default();
    assert_eq!(
        theme.bar_color_for(&sample_note(1, 0, 60, 0, 64)),
        theme.bar_fill
    );
    assert!(theme.bar_height_px(127) >= theme.bar_height_px(1));
    assert_eq!(theme.ramp_line.alpha(), 0xFF);
}
