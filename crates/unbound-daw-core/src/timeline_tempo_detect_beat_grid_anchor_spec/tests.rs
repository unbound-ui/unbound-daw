use super::{
    AnchorInterpolationMode, BeatGridAnchor, BeatGridAnchorError, BeatGridAnchorPlan, TimeSignature,
};

fn build_base_plan(
    mode: AnchorInterpolationMode,
) -> Result<BeatGridAnchorPlan, BeatGridAnchorError> {
    let sig = TimeSignature::new(4, 4)?;
    BeatGridAnchorPlan::new(48_000, 960, 120.0, sig, mode)
}

#[test]
fn rejects_invalid_plan_and_anchor_parameters() -> Result<(), BeatGridAnchorError> {
    let sig = TimeSignature::new(4, 4)?;

    assert_eq!(
        TimeSignature::new(0, 4),
        Err(BeatGridAnchorError::InvalidTimeSignature {
            numerator: 0,
            denominator: 4,
        })
    );
    assert_eq!(
        TimeSignature::new(3, 6),
        Err(BeatGridAnchorError::InvalidTimeSignature {
            numerator: 3,
            denominator: 6,
        })
    );
    assert_eq!(
        BeatGridAnchorPlan::new(0, 960, 120.0, sig, AnchorInterpolationMode::Linear).err(),
        Some(BeatGridAnchorError::InvalidSampleRate { sample_rate_hz: 0 })
    );
    assert_eq!(
        BeatGridAnchorPlan::new(48_000, 0, 120.0, sig, AnchorInterpolationMode::Linear).err(),
        Some(BeatGridAnchorError::InvalidPpq { ppq: 0 })
    );
    assert_eq!(
        BeatGridAnchorPlan::new(48_000, 960, 500.0, sig, AnchorInterpolationMode::Linear).err(),
        Some(BeatGridAnchorError::InvalidBpm { bpm: 500.0 })
    );
    assert_eq!(
        BeatGridAnchor::new(0, 0, 0.0, 120.0, false, 800),
        Err(BeatGridAnchorError::InvalidAnchorId { anchor_id: 0 })
    );
    assert_eq!(
        BeatGridAnchor::new(1, 0, -1.0, 120.0, false, 800),
        Err(BeatGridAnchorError::InvalidBeatPosition { beat_pos: -1.0 })
    );
    assert_eq!(
        BeatGridAnchor::new(1, 0, 0.0, 120.0, false, 1001),
        Err(BeatGridAnchorError::InvalidConfidence {
            confidence_permille: 1001,
        })
    );
    Ok(())
}

#[test]
fn enforces_unique_ids_samples_and_monotonic_beats() -> Result<(), BeatGridAnchorError> {
    let mut plan = build_base_plan(AnchorInterpolationMode::Linear)?;
    plan.add_anchor(BeatGridAnchor::new(1, 0, 0.0, 120.0, true, 1000)?)?;
    plan.add_anchor(BeatGridAnchor::new(2, 96_000, 4.0, 120.0, false, 900)?)?;

    assert_eq!(
        plan.add_anchor(BeatGridAnchor::new(1, 144_000, 6.0, 120.0, false, 900)?),
        Err(BeatGridAnchorError::DuplicateAnchorId { anchor_id: 1 })
    );
    assert_eq!(
        plan.add_anchor(BeatGridAnchor::new(3, 96_000, 5.0, 120.0, false, 900)?),
        Err(BeatGridAnchorError::DuplicateSamplePosition { sample_pos: 96_000 })
    );
    assert_eq!(
        plan.add_anchor(BeatGridAnchor::new(3, 48_000, 4.5, 120.0, false, 900)?),
        Err(BeatGridAnchorError::NonMonotonicBeatOrder {
            sample_pos: 48_000,
            beat_pos: 4.5,
        })
    );
    assert_eq!(
        plan.remove_anchor(1),
        Err(BeatGridAnchorError::AnchorLocked { anchor_id: 1 })
    );
    plan.set_anchor_locked(1, false)?;
    plan.move_anchor(1, 12_000, 0.5, 125.0)?;
    assert_eq!(plan.anchor_by_id(1).map(|a| a.sample_pos), Some(12_000));
    Ok(())
}

#[test]
fn interpolates_local_bpm_across_modes() -> Result<(), BeatGridAnchorError> {
    let mut step_plan = build_base_plan(AnchorInterpolationMode::Step)?;
    let mut linear_plan = build_base_plan(AnchorInterpolationMode::Linear)?;
    let mut smooth_plan = build_base_plan(AnchorInterpolationMode::SmoothStep)?;

    let a = BeatGridAnchor::new(1, 0, 0.0, 100.0, false, 1000)?;
    let b = BeatGridAnchor::new(2, 96_000, 4.0, 160.0, false, 1000)?;
    for plan in [&mut step_plan, &mut linear_plan, &mut smooth_plan] {
        plan.add_anchor(a)?;
        plan.add_anchor(b)?;
    }

    assert_eq!(step_plan.interpolate_bpm_at_sample(48_000), Ok(100.0));
    assert_eq!(linear_plan.interpolate_bpm_at_sample(48_000), Ok(130.0));
    assert_eq!(smooth_plan.interpolate_bpm_at_sample(48_000), Ok(130.0));

    let linear_quarter = linear_plan.interpolate_bpm_at_sample(24_000)?;
    let smooth_quarter = smooth_plan.interpolate_bpm_at_sample(24_000)?;
    assert!((linear_quarter - 115.0).abs() < 1e-9);
    assert!(smooth_quarter < linear_quarter);
    Ok(())
}

#[test]
fn roundtrips_sample_and_beat_for_variable_tempo() -> Result<(), BeatGridAnchorError> {
    for mode in [
        AnchorInterpolationMode::Step,
        AnchorInterpolationMode::Linear,
        AnchorInterpolationMode::SmoothStep,
    ] {
        let mut plan = build_base_plan(mode)?;
        plan.add_anchor(BeatGridAnchor::new(1, 0, 0.0, 100.0, true, 1000)?)?;
        plan.add_anchor(BeatGridAnchor::new(2, 96_000, 4.0, 140.0, false, 950)?)?;
        plan.add_anchor(BeatGridAnchor::new(3, 192_000, 9.0, 120.0, false, 950)?)?;

        for sample in [0_u64, 16_000, 48_000, 96_000, 140_000, 192_000, 240_000] {
            let beat = plan.sample_to_beat(sample)?;
            let roundtrip = plan.beat_to_sample(beat)?;
            let diff = sample.abs_diff(roundtrip);
            assert!(diff <= 1);
        }
    }
    Ok(())
}

#[test]
fn recalculates_measures_with_time_signature_change() -> Result<(), BeatGridAnchorError> {
    let mut plan = build_base_plan(AnchorInterpolationMode::Linear)?;
    plan.add_anchor(BeatGridAnchor::new(1, 0, 0.0, 120.0, true, 1000)?)?;
    plan.add_anchor(BeatGridAnchor::new(2, 240_000, 10.0, 120.0, true, 1000)?)?;
    let three_four = TimeSignature::new(3, 4)?;
    plan.set_time_signature_at_measure(2, three_four)?;

    let spans = plan.recalculate_measures(0, 240_000)?;
    assert_eq!(spans.len(), 3);
    assert_eq!(spans[0].measure_index, 1);
    assert!((spans[0].start_beat - 0.0).abs() < 1e-9);
    assert!((spans[0].end_beat - 4.0).abs() < 1e-9);
    assert_eq!(spans[1].measure_index, 2);
    assert_eq!(spans[1].time_signature, three_four);
    assert!((spans[1].end_beat - 7.0).abs() < 1e-9);
    assert_eq!(spans[2].measure_index, 3);
    assert!((spans[2].end_beat - 10.0).abs() < 1e-9);

    let bar_beat = plan.sample_to_bar_beat(120_000)?;
    assert_eq!(bar_beat.measure, 2);
    assert_eq!(bar_beat.beat, 2);
    assert_eq!(bar_beat.sub_beat_tick, 0);
    Ok(())
}

#[test]
fn snaps_to_grid_prunes_unlocked_and_formats_chinese_errors() -> Result<(), BeatGridAnchorError> {
    let mut plan = build_base_plan(AnchorInterpolationMode::Linear)?;
    plan.add_anchor(BeatGridAnchor::new(1, 0, 0.0, 120.0, true, 400)?)?;
    plan.add_anchor(BeatGridAnchor::new(2, 48_000, 2.0, 120.0, false, 300)?)?;
    plan.add_anchor(BeatGridAnchor::new(3, 96_000, 4.0, 120.0, false, 900)?)?;

    let snapped = plan.snap_sample_to_grid(25_000, 4)?;
    assert_eq!(snapped, 24_000);

    let pruned = plan.prune_unlocked_low_confidence(500)?;
    assert_eq!(pruned.len(), 1);
    assert!(pruned.contains(&2));
    assert!(plan.anchor_by_id(1).is_some());
    assert!(plan.anchor_by_id(3).is_some());

    let summary = plan.summary()?;
    assert_eq!(summary.anchor_count, 2);
    assert_eq!(summary.locked_count, 1);
    assert_eq!(summary.segment_count, 1);

    let err_text = format!("{}", BeatGridAnchorError::AnchorLocked { anchor_id: 9 });
    assert!(err_text.contains("锁定"));
    assert!(err_text.contains("9"));
    Ok(())
}
