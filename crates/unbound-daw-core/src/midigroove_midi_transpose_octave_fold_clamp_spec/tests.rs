use super::*;

#[test]
fn pitch_window_validation_and_helpers() -> Result<(), TransposeFoldError> {
    let win = PitchWindow::new(36, 84)?;
    assert_eq!(win.width(), 48);
    assert_eq!(win.octave_count(12), 4);
    assert!(win.contains(36));
    assert!(win.contains(84));
    assert!(!win.contains(35));
    assert!(!win.contains(85));
    win.validate_min_width(12)?;

    let err = PitchWindow::new(80, 60);
    assert!(matches!(
        err,
        Err(TransposeFoldError::InvalidPitchRange { low: 80, high: 60 })
    ));
    let err2 = PitchWindow::new(0, 128);
    assert!(matches!(
        err2,
        Err(TransposeFoldError::InvalidPitchRange { low: 0, high: 128 })
    ));
    Ok(())
}

#[test]
fn octave_fold_preserves_pitch_class() -> Result<(), TransposeFoldError> {
    let win = PitchWindow::new(48, 71)?;
    let policy = TransposeFoldPolicy::standard_octave_fold(24, win);
    let res = apply_transpose_fold_note(60, &policy)?;
    assert_eq!(res.raw_target, 84);
    assert_eq!(res.mapped_note, Some(60));
    assert!(res.pitch_class_preserved);
    assert_eq!(
        res.resolution,
        BoundaryResolution::OctaveFolded {
            octaves_shifted: -2
        }
    );

    let policy_down = TransposeFoldPolicy::standard_octave_fold(-36, win);
    let res_down = apply_transpose_fold_note(50, &policy_down)?;
    assert_eq!(res_down.raw_target, 14);
    assert_eq!(res_down.mapped_note, Some(50));
    assert!(res_down.pitch_class_preserved);
    assert_eq!(
        res_down.resolution,
        BoundaryResolution::OctaveFolded { octaves_shifted: 3 }
    );
    Ok(())
}

#[test]
fn hard_clamp_and_strict_error_modes() -> Result<(), TransposeFoldError> {
    let win = PitchWindow::new(28, 67)?;
    let clamp_policy = TransposeFoldPolicy::standard_hard_clamp(100, win);
    let hi = apply_transpose_fold_note(60, &clamp_policy)?;
    assert_eq!(hi.mapped_note, Some(67));
    assert_eq!(
        hi.resolution,
        BoundaryResolution::HardClamped { clamped_to: 67 }
    );

    let low_policy = TransposeFoldPolicy::standard_hard_clamp(-80, win);
    let lo = apply_transpose_fold_note(40, &low_policy)?;
    assert_eq!(lo.mapped_note, Some(28));
    assert_eq!(
        lo.resolution,
        BoundaryResolution::HardClamped { clamped_to: 28 }
    );

    let mut strict_policy = clamp_policy.clone();
    strict_policy.boundary_mode = FoldBoundaryMode::StrictError;
    let strict_res = apply_transpose_fold_note(60, &strict_policy);
    assert!(matches!(
        strict_res,
        Err(TransposeFoldError::UnmappedPitchDropped {
            source_note: 60,
            raw_target: 160
        })
    ));

    let mut drop_policy = clamp_policy;
    drop_policy.boundary_mode = FoldBoundaryMode::DropOutOfRange;
    let drop_res = apply_transpose_fold_note(60, &drop_policy)?;
    assert_eq!(drop_res.mapped_note, None);
    assert_eq!(drop_res.resolution, BoundaryResolution::Dropped);
    Ok(())
}

#[test]
fn narrow_window_fold_then_clamp_and_anchor() -> Result<(), TransposeFoldError> {
    let narrow = PitchWindow::new(60, 65)?;
    let mut strict_fold = TransposeFoldPolicy::standard_octave_fold(10, narrow);
    strict_fold.boundary_mode = FoldBoundaryMode::OctaveFold;
    let err = apply_transpose_fold_note(60, &strict_fold);
    assert!(matches!(
        err,
        Err(TransposeFoldError::PitchRangeTooNarrow {
            width: 5,
            min_width: 12
        })
    ));

    let mut ftc = strict_fold;
    ftc.boundary_mode = FoldBoundaryMode::FoldThenClamp;
    ftc.narrow_fallback = NarrowWindowFallback::ClampLow;
    let res = apply_transpose_fold_note(60, &ftc)?;
    assert_eq!(res.mapped_note, Some(60));
    assert!(matches!(
        res.resolution,
        BoundaryResolution::FoldThenClamped { .. }
    ));

    ftc.narrow_fallback = NarrowWindowFallback::AnchorOctaveShift;
    ftc.anchor_note = Some(63);
    let res_anchor = apply_transpose_fold_note(60, &ftc)?;
    assert_eq!(res_anchor.mapped_note, Some(65));
    Ok(())
}

#[test]
fn reflect_bounce_stays_in_window() -> Result<(), TransposeFoldError> {
    let win = PitchWindow::new(60, 72)?;
    let (n1, b1) = reflect_note_into_window(74, win);
    assert_eq!(n1, 70);
    assert!(b1 >= 1);

    let (n2, b2) = reflect_note_into_window(58, win);
    assert_eq!(n2, 62);
    assert!(b2 >= 1);

    let (n3, b3) = reflect_note_into_window(66, win);
    assert_eq!(n3, 66);
    assert_eq!(b3, 0);
    Ok(())
}

#[test]
fn scale_alignment_after_fold() -> Result<(), TransposeFoldError> {
    let c_major_mask: u16 = 0b1010_1011_0101;
    let win = PitchWindow::new(48, 72)?;
    let mut policy = TransposeFoldPolicy::standard_octave_fold(13, win);
    policy.pitch_class_mode = PitchClassPreservation::NearestInScale { mask: c_major_mask };
    let res = apply_transpose_fold_note(60, &policy)?;
    assert!(res.mapped_note.is_some());
    if let Some(note) = res.mapped_note {
        let pc = note % 12;
        assert!((c_major_mask & (1u16 << pc)) != 0);
    }

    let bad_mask_err = snap_note_to_scale_in_window(60, 0xF000, win);
    assert!(matches!(
        bad_mask_err,
        Err(TransposeFoldError::InvalidScaleMask { mask: 0xF000 })
    ));
    Ok(())
}

#[test]
fn batch_mapping_collision_dedup_and_fingerprint() -> Result<(), TransposeFoldError> {
    let win = PitchWindow::new(48, 60)?;
    let mut policy = TransposeFoldPolicy::standard_octave_fold(12, win);
    policy.deduplicate_collisions = true;
    let events = vec![
        MidiNoteEvent {
            id: 1,
            tick: 0,
            duration_ticks: 480,
            channel: 0,
            note: 48,
            velocity: 80,
        },
        MidiNoteEvent {
            id: 2,
            tick: 0,
            duration_ticks: 480,
            channel: 0,
            note: 60,
            velocity: 110,
        },
        MidiNoteEvent {
            id: 3,
            tick: 480,
            duration_ticks: 480,
            channel: 0,
            note: 55,
            velocity: 95,
        },
    ];
    let report = map_note_batch(&events, &policy, 16)?;
    assert_eq!(report.collision_count, 1);
    assert_eq!(report.kept_events.len(), 2);
    assert!(report.dropped_ids.contains(&1));
    assert_eq!(report.kept_events[0].id, 2);

    let report2 = map_note_batch(&events, &policy, 16)?;
    assert_eq!(
        report.deterministic_fingerprint(),
        report2.deterministic_fingerprint()
    );

    let over = map_note_batch(&events, &policy, 2);
    assert!(matches!(
        over,
        Err(TransposeFoldError::BatchLimitExceeded { count: 3, max: 2 })
    ));
    Ok(())
}

#[test]
fn registry_lifecycle_and_error_messages() -> Result<(), TransposeFoldError> {
    let mut reg = TransposeRuleRegistry::new();
    let empty_err = reg.apply_named("missing", 60);
    assert!(matches!(empty_err, Err(TransposeFoldError::EmptyRuleSet)));

    let policy = TransposeFoldPolicy::standard_octave_fold(12, PitchWindow::bass_standard());
    reg.register("贝斯八度折叠".to_string(), policy)?;
    reg.lock("贝斯八度折叠")?;

    let lock_err = reg.remove("贝斯八度折叠");
    assert!(matches!(
        lock_err,
        Err(TransposeFoldError::RuleLocked { .. })
    ));

    let mapped = reg.apply_named("贝斯八度折叠", 64)?;
    assert!(mapped.mapped_note.is_some());
    assert!(mapped.pitch_class_preserved);

    let summary = reg.export_summary_map();
    assert_eq!(summary.len(), 1);
    assert_eq!(reg.list_keys(), vec!["贝斯八度折叠".to_string()]);

    reg.unlock("贝斯八度折叠")?;
    let _removed = reg.remove("贝斯八度折叠")?;
    assert!(reg.list_keys().is_empty());

    let msg = format!("{}", TransposeFoldError::InvalidMidiNote { note: 200 });
    assert!(msg.contains("MIDI 音符号越界"));
    Ok(())
}
