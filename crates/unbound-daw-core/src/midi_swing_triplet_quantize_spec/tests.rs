use super::*;

fn has_han_chars(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
}

#[test]
fn swing_percent_and_triplet_grid_mapping() {
    let ratio_50 = swing_percent_to_offset_ratio(50.0);
    assert_eq!(ratio_50, Ok(0.0));
    let ratio_75 = swing_percent_to_offset_ratio(75.0);
    assert_eq!(ratio_75, Ok(0.5));
    let ratio_triplet = swing_percent_to_offset_ratio(200.0 / 3.0);
    assert!(ratio_triplet.is_ok());
    if let Ok(r) = ratio_triplet {
        assert!((r - (1.0 / 3.0)).abs() < 1e-9);
    }

    let straight_offbeat = grid_step_tick(1, GridDivision::Eighth, 960, 50.0);
    assert_eq!(straight_offbeat, Ok(480.0));
    let triplet_swing_offbeat = grid_step_tick(1, GridDivision::Eighth, 960, 200.0 / 3.0);
    assert!(triplet_swing_offbeat.is_ok());
    if let Ok(t) = triplet_swing_offbeat {
        assert!((t - 800.0).abs() < 1e-6);
    }

    let hard_swing_offbeat = grid_step_tick(1, GridDivision::Eighth, 960, 75.0);
    assert!(hard_swing_offbeat.is_ok());
    if let Ok(t) = hard_swing_offbeat {
        assert!((t - 960.0).abs() < 1e-6);
    }

    let triplet_step = grid_step_tick(1, GridDivision::EighthTriplet, 960, 70.0);
    assert!(triplet_step.is_ok());
    if let Ok(t) = triplet_step {
        assert!((t - 320.0).abs() < 1e-6);
    }
}

#[test]
fn strength_interpolation_and_pull_range() {
    let mut cfg = QuantizeConfig::straight(960, GridDivision::Sixteenth).ok();
    assert!(cfg.is_some());
    if let Some(ref mut c) = cfg {
        c.start_strength = 0.5;
        c.duration_strength = 0.5;
        c.duration_policy = DurationAlignPolicy::SnapLengthToGrid;
        let note = MidiNoteEvent {
            id: 1,
            channel: 0,
            pitch: 60,
            velocity: 100,
            start_tick: 140,
            duration_ticks: 300,
        };
        let res = quantize_single_note(&note, c);
        assert!(res.is_ok());
        if let Ok(r) = res {
            assert_eq!(r.target_grid_tick, 240.0);
            assert_eq!(r.quantized_start, 190);
            assert_eq!(r.start_delta_ticks, 50);
            assert_eq!(r.quantized_duration, 270);
            assert!(!r.skipped_by_range);
        }

        c.max_pull_distance_ticks = Some(40);
        let skipped = quantize_single_note(&note, c);
        assert!(skipped.is_ok());
        if let Ok(r) = skipped {
            assert!(r.skipped_by_range);
            assert_eq!(r.quantized_start, 140);
            assert_eq!(r.quantized_duration, 300);
        }
    }
}

#[test]
fn bar_boundary_clamp_preserve_and_reject() {
    let clamped = apply_bar_boundary(3700, 300, 0, 3840, 7, BarBoundaryPolicy::ClampToBar, 1);
    assert_eq!(clamped, Ok((3700, 140, true)));

    let preserved = apply_bar_boundary(
        3700,
        300,
        0,
        3840,
        7,
        BarBoundaryPolicy::PreserveAcrossBars,
        1,
    );
    assert_eq!(preserved, Ok((3700, 300, false)));

    let rejected = apply_bar_boundary(
        3700,
        300,
        0,
        3840,
        7,
        BarBoundaryPolicy::RejectOutsideBar,
        1,
    );
    assert!(matches!(
        rejected,
        Err(QuantizeSpecError::BarBoundaryViolation { note_id: 7, .. })
    ));
    if let Err(err) = rejected {
        assert!(has_han_chars(&err.to_string()));
    }
}

#[test]
fn duration_alignment_policies() {
    let mut cfg = QuantizeConfig::straight(960, GridDivision::Quarter).ok();
    assert!(cfg.is_some());
    if let Some(ref mut c) = cfg {
        c.duration_policy = DurationAlignPolicy::AlignEndToGrid;
        let note = MidiNoteEvent {
            id: 2,
            channel: 0,
            pitch: 64,
            velocity: 96,
            start_tick: 60,
            duration_ticks: 850,
        };
        let res = quantize_single_note(&note, c);
        assert!(res.is_ok());
        if let Ok(r) = res {
            assert_eq!(r.quantized_start, 0);
            assert_eq!(r.quantized_duration, 960);
        }

        c.duration_policy = DurationAlignPolicy::QuantizeStartAndEnd;
        c.min_duration_ticks = 120;
        let tiny = MidiNoteEvent {
            id: 3,
            channel: 0,
            pitch: 65,
            velocity: 90,
            start_tick: 10,
            duration_ticks: 50,
        };
        let res_tiny = quantize_single_note(&tiny, c);
        assert!(res_tiny.is_ok());
        if let Ok(r) = res_tiny {
            assert_eq!(r.quantized_start, 0);
            assert_eq!(r.quantized_duration, 960);
        }
    }
}

#[test]
fn batch_quantize_overlap_trim_and_digest_determinism() {
    let mut cfg = QuantizeConfig::triplet_swing(960, GridDivision::EighthTriplet).ok();
    assert!(cfg.is_some());
    if let Some(ref mut c) = cfg {
        c.overlap_resolution = OverlapResolution::TrimToNextSamePitch;
        let notes = [
            MidiNoteEvent {
                id: 20,
                channel: 0,
                pitch: 60,
                velocity: 100,
                start_tick: 330,
                duration_ticks: 400,
            },
            MidiNoteEvent {
                id: 10,
                channel: 0,
                pitch: 60,
                velocity: 110,
                start_tick: 20,
                duration_ticks: 600,
            },
        ];
        let report_a = quantize_note_batch(&notes, c);
        let report_b = quantize_note_batch(&notes, c);
        assert!(report_a.is_ok());
        assert!(report_b.is_ok());
        if let (Ok(ra), Ok(rb)) = (report_a, report_b) {
            assert_eq!(ra.total_notes, 2);
            assert_eq!(ra.overlap_trimmed_notes, 1);
            assert_eq!(ra.digest_fnv1a64, rb.digest_fnv1a64);
            assert_eq!(ra.results[0].id, 10);
            assert_eq!(ra.results[0].quantized_start, 0);
            assert_eq!(ra.results[0].quantized_duration, 320);
            assert!(ra.results[0].overlap_trimmed);
            assert_eq!(ra.results[1].id, 20);
            assert_eq!(ra.results[1].quantized_start, 320);
        }
    }
}

#[test]
fn validation_errors_use_simplified_chinese() {
    let errors = [
        validate_ppq(12),
        validate_swing_percent(49.5),
        validate_swing_percent(f64::NAN),
        TimeSignature::new(0, 4).map(|_| ()),
        TimeSignature::new(4, 3).map(|_| ()),
        interpolate_tick(0.0, 100.0, 1.5).map(|_| ()),
        QuantizeConfig::straight(960, GridDivision::Eighth)
            .and_then(|c| quantize_note_batch(&[], &c))
            .map(|_| ()),
    ];
    for result in errors {
        assert!(result.is_err());
        if let Err(err) = result {
            assert!(has_han_chars(&err.message_zh()));
            assert_eq!(err.message_zh(), err.to_string());
        }
    }

    let dup_notes = [
        MidiNoteEvent {
            id: 1,
            channel: 0,
            pitch: 60,
            velocity: 100,
            start_tick: 0,
            duration_ticks: 240,
        },
        MidiNoteEvent {
            id: 1,
            channel: 0,
            pitch: 62,
            velocity: 100,
            start_tick: 240,
            duration_ticks: 240,
        },
    ];
    let cfg = QuantizeConfig::straight(960, GridDivision::Eighth);
    assert!(cfg.is_ok());
    if let Ok(c) = cfg {
        let dup_res = quantize_note_batch(&dup_notes, &c);
        assert!(matches!(
            dup_res,
            Err(QuantizeSpecError::DuplicateNoteId(1))
        ));
        if let Err(err) = dup_res {
            assert!(has_han_chars(&err.message_zh()));
        }
    }
}
