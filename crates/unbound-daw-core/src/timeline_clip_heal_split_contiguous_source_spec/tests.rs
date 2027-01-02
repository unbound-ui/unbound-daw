use super::*;

fn make_slice(
    id: u64,
    track: u64,
    source: u64,
    start_tick: u64,
    end_tick: u64,
    source_start: u64,
    source_end: u64,
) -> ClipSliceSpec {
    ClipSliceSpec {
        slice_id: SliceId(id),
        track_id: TrackId(track),
        source_asset_id: SourceAssetId(source),
        start_tick,
        end_tick,
        source_start_frame: source_start,
        source_end_frame: source_end,
        sample_rate_hz: 48_000,
        channel_count: 2,
        gain_mb: 0,
        pitch_shift_cents: 0,
        stretch_ratio_ppm: unity_stretch_ratio_ppm(),
        muted: false,
        reversed: false,
        locked: false,
        fade_in: FadeSpec::default(),
        fade_out: FadeSpec::default(),
    }
}

#[test]
fn heals_two_contiguous_slices_and_clears_internal_fades() {
    let mut left = make_slice(1, 10, 100, 0, 1000, 0, 48_000);
    left.fade_in = FadeSpec {
        frames: 256,
        curve: FadeCurveKind::EqualPower,
    };
    left.fade_out = FadeSpec {
        frames: 128,
        curve: FadeCurveKind::Linear,
    };

    let mut right = make_slice(2, 10, 100, 1000, 2000, 48_000, 96_000);
    right.fade_in = FadeSpec {
        frames: 192,
        curve: FadeCurveKind::SCurve,
    };
    right.fade_out = FadeSpec {
        frames: 512,
        curve: FadeCurveKind::Logarithmic,
    };

    let outcome = plan_heal_split(
        &[right, left],
        &BTreeSet::new(),
        &HealSplitPolicy::default(),
    );
    let outcome = match outcome {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外失败: {err}");
            return;
        }
    };

    assert_eq!(outcome.healed.healed_id, SliceId(1));
    assert_eq!(outcome.healed.start_tick, 0);
    assert_eq!(outcome.healed.end_tick, 2000);
    assert_eq!(outcome.healed.source_start_frame, 0);
    assert_eq!(outcome.healed.source_end_frame, 96_000);
    assert_eq!(outcome.healed.fade_in.frames, 256);
    assert_eq!(outcome.healed.fade_out.frames, 512);
    assert_eq!(outcome.removed_seams.len(), 1);
    assert_eq!(outcome.removed_seams[0].cleared_left_fade_out.frames, 128);
    assert_eq!(outcome.removed_seams[0].cleared_right_fade_in.frames, 192);
    assert_eq!(outcome.total_absorbed_gap_ticks, 0);
    assert_eq!(outcome.total_absorbed_source_drift_frames, 0);
    assert!(!outcome.fade_in_clamped);
    assert!(!outcome.fade_out_clamped);
    assert_eq!(restore_slices_from_outcome(&outcome).len(), 2);
}

#[test]
fn restores_original_fade_snapshot_and_clamps_when_enabled() {
    let left = make_slice(10, 1, 7, 100, 300, 1_000, 1_200);
    let right = make_slice(11, 1, 7, 300, 500, 1_200, 1_400);

    let policy = HealSplitPolicy {
        fade_restore_mode: FadeRestoreMode::RestoreOriginalSnapshot,
        clamp_fade_to_half_duration: true,
        original_snapshot: Some(OriginalFadeSnapshot {
            source_asset_id: SourceAssetId(7),
            start_tick: 100,
            end_tick: 500,
            fade_in: FadeSpec {
                frames: 350,
                curve: FadeCurveKind::SCurve,
            },
            fade_out: FadeSpec {
                frames: 80,
                curve: FadeCurveKind::Exponential,
            },
        }),
        ..HealSplitPolicy::default()
    };

    let outcome = match plan_heal_split(&[left, right], &BTreeSet::new(), &policy) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外失败: {err}");
            return;
        }
    };

    assert_eq!(outcome.healed.fade_in.frames, 200);
    assert_eq!(outcome.healed.fade_out.frames, 80);
    assert!(outcome.fade_in_clamped);
    assert!(!outcome.fade_out_clamped);
}

#[test]
fn rejects_excessive_fade_when_clamping_disabled() {
    let mut left = make_slice(1, 1, 1, 0, 100, 0, 100);
    left.fade_in = FadeSpec {
        frames: 150,
        curve: FadeCurveKind::Linear,
    };
    let mut right = make_slice(2, 1, 1, 100, 200, 100, 200);
    right.fade_out = FadeSpec {
        frames: 100,
        curve: FadeCurveKind::Linear,
    };
    let policy = HealSplitPolicy {
        clamp_fade_to_half_duration: false,
        ..HealSplitPolicy::default()
    };

    let err = plan_heal_split(&[left, right], &BTreeSet::new(), &policy).err();
    assert_eq!(
        err,
        Some(HealSplitError::FadeExceedsDuration {
            fade_in_frames: 150,
            fade_out_frames: 100,
            total_frames: 200,
        })
    );
}

#[test]
fn zero_all_fades_mode_clears_outer_fades() {
    let mut left = make_slice(1, 1, 1, 0, 100, 0, 1000);
    left.fade_in = FadeSpec {
        frames: 200,
        curve: FadeCurveKind::EqualPower,
    };
    let mut right = make_slice(2, 1, 1, 100, 200, 1000, 2000);
    right.fade_out = FadeSpec {
        frames: 300,
        curve: FadeCurveKind::EqualPower,
    };
    let policy = HealSplitPolicy {
        fade_restore_mode: FadeRestoreMode::ZeroAllFades,
        ..HealSplitPolicy::default()
    };

    let outcome = match plan_heal_split(&[left, right], &BTreeSet::new(), &policy) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外失败: {err}");
            return;
        }
    };

    assert_eq!(outcome.healed.fade_in.frames, 0);
    assert_eq!(outcome.healed.fade_out.frames, 0);
}

#[test]
fn honors_gap_and_source_drift_tolerances() {
    let left = make_slice(1, 2, 5, 0, 1000, 0, 48_000);
    let right = make_slice(2, 2, 5, 1004, 2004, 48_008, 96_008);

    let strict_err = plan_heal_split(
        &[left.clone(), right.clone()],
        &BTreeSet::new(),
        &HealSplitPolicy::default(),
    )
    .err();
    assert_eq!(
        strict_err,
        Some(HealSplitError::TimelineGapExceeded {
            left: SliceId(1),
            right: SliceId(2),
            gap_ticks: 4,
            tolerance_ticks: 0,
        })
    );

    let drift_only_policy = HealSplitPolicy {
        max_gap_tolerance_ticks: 4,
        max_source_drift_frames: 7,
        ..HealSplitPolicy::default()
    };
    let drift_err = plan_heal_split(
        &[left.clone(), right.clone()],
        &BTreeSet::new(),
        &drift_only_policy,
    )
    .err();
    assert_eq!(
        drift_err,
        Some(HealSplitError::SourceFrameDiscontinuous {
            left: SliceId(1),
            right: SliceId(2),
            drift_frames: 8,
            tolerance_frames: 7,
        })
    );

    let relaxed_policy = HealSplitPolicy {
        max_gap_tolerance_ticks: 4,
        max_source_drift_frames: 8,
        ..HealSplitPolicy::default()
    };
    let outcome = match plan_heal_split(&[left, right], &BTreeSet::new(), &relaxed_policy) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外失败: {err}");
            return;
        }
    };

    assert_eq!(outcome.total_absorbed_gap_ticks, 4);
    assert_eq!(outcome.total_absorbed_source_drift_frames, 8);
}

#[test]
fn validates_overlap_locks_duplicates_and_limits() {
    let left = make_slice(1, 1, 1, 0, 1000, 0, 48_000);
    let overlap = make_slice(2, 1, 1, 950, 1950, 48_000, 96_000);
    assert_eq!(
        plan_heal_split(
            &[left.clone(), overlap],
            &BTreeSet::new(),
            &HealSplitPolicy::default()
        )
        .err(),
        Some(HealSplitError::TimelineOverlap {
            left: SliceId(1),
            right: SliceId(2),
            overlap_ticks: 50,
        })
    );

    let mut locked = make_slice(2, 1, 1, 1000, 2000, 48_000, 96_000);
    locked.locked = true;
    assert_eq!(
        plan_heal_split(
            &[left.clone(), locked],
            &BTreeSet::new(),
            &HealSplitPolicy::default()
        )
        .err(),
        Some(HealSplitError::SliceLocked(SliceId(2)))
    );

    let mut protected = BTreeSet::new();
    protected.insert(TrackId(1));
    let right = make_slice(2, 1, 1, 1000, 2000, 48_000, 96_000);
    assert_eq!(
        plan_heal_split(
            &[left.clone(), right.clone()],
            &protected,
            &HealSplitPolicy::default()
        )
        .err(),
        Some(HealSplitError::TrackProtected(TrackId(1)))
    );

    assert_eq!(
        plan_heal_split(
            &[left.clone(), left.clone()],
            &BTreeSet::new(),
            &HealSplitPolicy::default()
        )
        .err(),
        Some(HealSplitError::DuplicateSliceId(SliceId(1)))
    );

    assert_eq!(
        plan_heal_split(
            &[left.clone()],
            &BTreeSet::new(),
            &HealSplitPolicy::default()
        )
        .err(),
        Some(HealSplitError::InsufficientSlices { actual: 1 })
    );

    let tiny_policy = HealSplitPolicy {
        max_slices: 1,
        ..HealSplitPolicy::default()
    };
    assert_eq!(
        plan_heal_split(
            &[left.clone(), right.clone()],
            &BTreeSet::new(),
            &tiny_policy
        )
        .err(),
        Some(HealSplitError::InvalidPolicyLimit)
    );

    let third = make_slice(3, 1, 1, 2000, 3000, 96_000, 144_000);
    let capped_policy = HealSplitPolicy {
        max_slices: 2,
        ..HealSplitPolicy::default()
    };
    assert_eq!(
        plan_heal_split(&[left, right, third], &BTreeSet::new(), &capped_policy).err(),
        Some(HealSplitError::TooManySlices {
            actual: 3,
            limit: 2,
        })
    );
}

#[test]
fn validates_parameter_compatibility_and_snapshot_guards() {
    let base = make_slice(1, 1, 1, 0, 1000, 0, 48_000);

    let wrong_track = make_slice(2, 2, 1, 1000, 2000, 48_000, 96_000);
    assert_eq!(
        plan_heal_split(
            &[base.clone(), wrong_track],
            &BTreeSet::new(),
            &HealSplitPolicy::default()
        )
        .err(),
        Some(HealSplitError::TrackMismatch {
            expected: TrackId(1),
            actual: TrackId(2),
            slice_id: SliceId(2),
        })
    );

    let wrong_source = make_slice(2, 1, 99, 1000, 2000, 48_000, 96_000);
    assert_eq!(
        plan_heal_split(
            &[base.clone(), wrong_source],
            &BTreeSet::new(),
            &HealSplitPolicy::default()
        )
        .err(),
        Some(HealSplitError::SourceAssetMismatch {
            expected: SourceAssetId(1),
            actual: SourceAssetId(99),
            slice_id: SliceId(2),
        })
    );

    let mut wrong_gain = make_slice(2, 1, 1, 1000, 2000, 48_000, 96_000);
    wrong_gain.gain_mb = -300;
    assert_eq!(
        plan_heal_split(
            &[base.clone(), wrong_gain.clone()],
            &BTreeSet::new(),
            &HealSplitPolicy::default()
        )
        .err(),
        Some(HealSplitError::GainMismatch {
            expected_mb: 0,
            actual_mb: -300,
            slice_id: SliceId(2),
        })
    );

    let allow_gain_policy = HealSplitPolicy {
        require_matching_gain: false,
        ..HealSplitPolicy::default()
    };
    assert!(
        plan_heal_split(
            &[base.clone(), wrong_gain],
            &BTreeSet::new(),
            &allow_gain_policy
        )
        .is_ok()
    );

    let mut wrong_mute = make_slice(2, 1, 1, 1000, 2000, 48_000, 96_000);
    wrong_mute.muted = true;
    assert_eq!(
        plan_heal_split(
            &[base.clone(), wrong_mute],
            &BTreeSet::new(),
            &HealSplitPolicy::default()
        )
        .err(),
        Some(HealSplitError::MuteStateMismatch(SliceId(2)))
    );

    let mut wrong_reverse = make_slice(2, 1, 1, 1000, 2000, 48_000, 96_000);
    wrong_reverse.reversed = true;
    assert_eq!(
        plan_heal_split(
            &[base.clone(), wrong_reverse],
            &BTreeSet::new(),
            &HealSplitPolicy::default()
        )
        .err(),
        Some(HealSplitError::ReverseStateMismatch(SliceId(2)))
    );

    let mut wrong_pitch = make_slice(2, 1, 1, 1000, 2000, 48_000, 96_000);
    wrong_pitch.pitch_shift_cents = 100;
    assert_eq!(
        plan_heal_split(
            &[base.clone(), wrong_pitch],
            &BTreeSet::new(),
            &HealSplitPolicy::default()
        )
        .err(),
        Some(HealSplitError::PitchMismatch {
            expected_cents: 0,
            actual_cents: 100,
            slice_id: SliceId(2),
        })
    );

    let mut wrong_stretch = make_slice(2, 1, 1, 1000, 2000, 48_000, 96_000);
    wrong_stretch.stretch_ratio_ppm = 900_000;
    assert_eq!(
        plan_heal_split(
            &[base.clone(), wrong_stretch],
            &BTreeSet::new(),
            &HealSplitPolicy::default()
        )
        .err(),
        Some(HealSplitError::StretchMismatch {
            expected_ppm: unity_stretch_ratio_ppm(),
            actual_ppm: 900_000,
            slice_id: SliceId(2),
        })
    );

    let right = make_slice(2, 1, 1, 1000, 2000, 48_000, 96_000);
    let missing_snap_policy = HealSplitPolicy {
        fade_restore_mode: FadeRestoreMode::RestoreOriginalSnapshot,
        original_snapshot: None,
        ..HealSplitPolicy::default()
    };
    assert_eq!(
        plan_heal_split(
            &[base.clone(), right.clone()],
            &BTreeSet::new(),
            &missing_snap_policy
        )
        .err(),
        Some(HealSplitError::MissingOriginalSnapshot)
    );

    let bad_snap_policy = HealSplitPolicy {
        fade_restore_mode: FadeRestoreMode::RestoreOriginalSnapshot,
        original_snapshot: Some(OriginalFadeSnapshot {
            source_asset_id: SourceAssetId(1),
            start_tick: 10,
            end_tick: 2000,
            fade_in: FadeSpec::default(),
            fade_out: FadeSpec::default(),
        }),
        ..HealSplitPolicy::default()
    };
    assert_eq!(
        plan_heal_split(&[base, right], &BTreeSet::new(), &bad_snap_policy).err(),
        Some(HealSplitError::OriginalSnapshotMismatch)
    );
}

#[test]
fn batches_by_track_deterministically_and_formats_chinese_errors() {
    let slices = vec![
        make_slice(4, 20, 2, 1000, 2000, 48_000, 96_000),
        make_slice(1, 10, 1, 0, 500, 0, 24_000),
        make_slice(3, 20, 2, 0, 1000, 0, 48_000),
        make_slice(2, 10, 1, 500, 1200, 24_000, 57_600),
    ];

    let report =
        match plan_heal_split_by_track(&slices, &BTreeSet::new(), &HealSplitPolicy::default()) {
            Ok(value) => value,
            Err(err) => {
                assert!(false, "意外失败: {err}");
                return;
            }
        };

    assert_eq!(report.outcomes.len(), 2);
    assert_eq!(report.total_merged_slices, 4);
    assert_eq!(report.total_removed_seams, 2);

    let keys: Vec<TrackId> = report.outcomes.keys().copied().collect();
    assert_eq!(keys, vec![TrackId(10), TrackId(20)]);

    let err_msg = HealSplitError::TimelineOverlap {
        left: SliceId(1),
        right: SliceId(2),
        overlap_ticks: 10,
    }
    .to_string();
    assert!(err_msg.contains("重叠"));
    assert!(err_msg.contains("无法直接缝合"));
}
