use super::{
    AcceptedSlice, RejectedSliceReason, SliceGridSnapError, SliceGridSnapPolicy,
    TransientCandidate, compute_nearest_grid_sample, compute_signed_offset,
    default_slice_grid_snap_policy, validate_and_snap_transients, validate_policy,
    verify_slice_spacing_invariants,
};

#[test]
fn default_policy_passes_validation() {
    let policy = default_slice_grid_snap_policy();
    assert_eq!(validate_policy(&policy), Ok(()));
}

#[test]
fn policy_rejects_invalid_configurations() {
    let mut bad_rate = default_slice_grid_snap_policy();
    bad_rate.sample_rate_hz = 4_000;
    let err = validate_policy(&bad_rate);
    assert_eq!(
        err,
        Err(SliceGridSnapError::InvalidSampleRate {
            sample_rate_hz: 4_000
        })
    );
    if let Err(inner) = err {
        assert!(inner.to_string().contains("采样率非法"));
    }

    let mut zero_space = default_slice_grid_snap_policy();
    zero_space.min_spacing_samples = 0;
    assert_eq!(
        validate_policy(&zero_space),
        Err(SliceGridSnapError::ZeroMinSpacing)
    );

    let mut bad_sens = default_slice_grid_snap_policy();
    bad_sens.sensitivity_threshold_milli = 1_001;
    assert_eq!(
        validate_policy(&bad_sens),
        Err(SliceGridSnapError::SensitivityOutOfRange { value: 1_001 })
    );

    let mut bad_zc = default_slice_grid_snap_policy();
    bad_zc.max_zero_cross_offset_samples = 4_801;
    assert_eq!(
        validate_policy(&bad_zc),
        Err(SliceGridSnapError::ZeroCrossOffsetTooLarge {
            value: 4_801,
            limit: 4_800
        })
    );

    let mut bad_grid = default_slice_grid_snap_policy();
    bad_grid.grid_quantum_samples = 0;
    bad_grid.max_grid_snap_offset_samples = 100;
    assert_eq!(
        validate_policy(&bad_grid),
        Err(SliceGridSnapError::GridSnapWithoutQuantum)
    );

    let mut zero_max = default_slice_grid_snap_policy();
    zero_max.max_slice_count = 0;
    assert_eq!(
        validate_policy(&zero_max),
        Err(SliceGridSnapError::ZeroMaxSliceCount)
    );
}

#[test]
fn computes_signed_offsets_and_nearest_grid_samples() {
    assert_eq!(compute_signed_offset(1_000, 1_120), Some(120));
    assert_eq!(compute_signed_offset(1_000, 880), Some(-120));
    assert_eq!(compute_signed_offset(0, u64::MAX), None);

    assert_eq!(compute_nearest_grid_sample(11_900, 12_000), 12_000);
    assert_eq!(compute_nearest_grid_sample(18_000, 12_000), 24_000);
    assert_eq!(compute_nearest_grid_sample(17_999, 12_000), 12_000);
    assert_eq!(compute_nearest_grid_sample(500, 0), 500);
}

#[test]
fn filters_sensitivity_debounce_zero_cross_and_grid_snap() {
    let policy = SliceGridSnapPolicy {
        sample_rate_hz: 48_000,
        min_spacing_samples: 2_400,
        sensitivity_threshold_milli: 300,
        max_zero_cross_offset_samples: 200,
        grid_quantum_samples: 12_000,
        max_grid_snap_offset_samples: 800,
        max_slice_count: 10,
    };

    let candidates = vec![
        TransientCandidate {
            candidate_id: 2,
            detected_sample: 12_100,
            zero_cross_sample: 12_250,
            strength_milli: 900,
        },
        TransientCandidate {
            candidate_id: 1,
            detected_sample: 11_900,
            zero_cross_sample: 11_950,
            strength_milli: 850,
        },
        TransientCandidate {
            candidate_id: 3,
            detected_sample: 24_000,
            zero_cross_sample: 24_010,
            strength_milli: 299,
        },
        TransientCandidate {
            candidate_id: 4,
            detected_sample: 36_000,
            zero_cross_sample: 36_250,
            strength_milli: 800,
        },
        TransientCandidate {
            candidate_id: 5,
            detected_sample: 49_500,
            zero_cross_sample: 49_500,
            strength_milli: 750,
        },
        TransientCandidate {
            candidate_id: 6,
            detected_sample: 60_200,
            zero_cross_sample: 60_150,
            strength_milli: 650,
        },
    ];

    let report = match validate_and_snap_transients(&policy, &candidates) {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err, SliceGridSnapError::ZeroMinSpacing);
            return;
        }
    };

    assert_eq!(report.accepted_count(), 2);
    assert_eq!(report.rejected_count(), 4);
    assert!(report.has_accepted(1));
    assert!(report.has_accepted(6));
    assert!(!report.has_accepted(2));
    assert_eq!(report.max_abs_zero_cross_offset, 50);
    assert_eq!(report.max_abs_grid_snap_offset, 150);

    assert_eq!(report.accepted[0].snapped_sample, 12_000);
    assert_eq!(report.accepted[0].zero_cross_offset_samples, 50);
    assert_eq!(report.accepted[0].grid_snap_offset_samples, 50);
    assert_eq!(report.accepted[1].snapped_sample, 60_000);
    assert_eq!(report.accepted[1].zero_cross_offset_samples, -50);
    assert_eq!(report.accepted[1].grid_snap_offset_samples, -150);

    assert_eq!(
        report
            .reason_counts
            .get(&RejectedSliceReason::DebouncedMinSpacing),
        Some(&1)
    );
    assert_eq!(
        report
            .reason_counts
            .get(&RejectedSliceReason::BelowSensitivityThreshold),
        Some(&1)
    );
    assert_eq!(
        report
            .reason_counts
            .get(&RejectedSliceReason::ZeroCrossOffsetExceeded),
        Some(&1)
    );
    assert_eq!(
        report
            .reason_counts
            .get(&RejectedSliceReason::GridSnapOffsetExceeded),
        Some(&1)
    );
}

#[test]
fn enforces_max_slice_count_and_without_grid_mode() {
    let policy = SliceGridSnapPolicy {
        sample_rate_hz: 44_100,
        min_spacing_samples: 1_000,
        sensitivity_threshold_milli: 200,
        max_zero_cross_offset_samples: 100,
        grid_quantum_samples: 0,
        max_grid_snap_offset_samples: 0,
        max_slice_count: 2,
    };

    let candidates = vec![
        TransientCandidate {
            candidate_id: 10,
            detected_sample: 2_000,
            zero_cross_sample: 2_020,
            strength_milli: 500,
        },
        TransientCandidate {
            candidate_id: 11,
            detected_sample: 5_000,
            zero_cross_sample: 4_980,
            strength_milli: 600,
        },
        TransientCandidate {
            candidate_id: 12,
            detected_sample: 9_000,
            zero_cross_sample: 9_010,
            strength_milli: 700,
        },
    ];

    let report = match validate_and_snap_transients(&policy, &candidates) {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err, SliceGridSnapError::ZeroMaxSliceCount);
            return;
        }
    };

    assert_eq!(report.accepted_count(), 2);
    assert_eq!(report.accepted[0].snapped_sample, 2_020);
    assert_eq!(report.accepted[1].snapped_sample, 4_980);
    assert_eq!(report.max_abs_grid_snap_offset, 0);
    assert_eq!(
        report
            .reason_counts
            .get(&RejectedSliceReason::ExceedsMaxSliceCount),
        Some(&1)
    );
}

#[test]
fn rejects_duplicate_id_and_invalid_strength() {
    let policy = default_slice_grid_snap_policy();
    let dup = vec![
        TransientCandidate {
            candidate_id: 7,
            detected_sample: 12_000,
            zero_cross_sample: 12_000,
            strength_milli: 500,
        },
        TransientCandidate {
            candidate_id: 7,
            detected_sample: 24_000,
            zero_cross_sample: 24_000,
            strength_milli: 500,
        },
    ];
    assert_eq!(
        validate_and_snap_transients(&policy, &dup),
        Err(SliceGridSnapError::DuplicateCandidateId { candidate_id: 7 })
    );

    let bad_strength = vec![TransientCandidate {
        candidate_id: 8,
        detected_sample: 12_000,
        zero_cross_sample: 12_000,
        strength_milli: 1_200,
    }];
    assert_eq!(
        validate_and_snap_transients(&policy, &bad_strength),
        Err(SliceGridSnapError::CandidateStrengthOutOfRange {
            candidate_id: 8,
            strength_milli: 1_200,
        })
    );
}

#[test]
fn verify_invariants_detects_violations() {
    let policy = default_slice_grid_snap_policy();
    let bad_order = vec![
        AcceptedSlice {
            candidate_id: 1,
            detected_sample: 24_000,
            zero_cross_sample: 24_000,
            snapped_sample: 24_000,
            zero_cross_offset_samples: 0,
            grid_snap_offset_samples: 0,
            strength_milli: 600,
        },
        AcceptedSlice {
            candidate_id: 2,
            detected_sample: 12_000,
            zero_cross_sample: 12_000,
            snapped_sample: 12_000,
            zero_cross_offset_samples: 0,
            grid_snap_offset_samples: 0,
            strength_milli: 600,
        },
    ];
    assert_eq!(
        verify_slice_spacing_invariants(&policy, &bad_order),
        Err(SliceGridSnapError::NonMonotonicSlices {
            prev_sample: 24_000,
            next_sample: 12_000
        })
    );

    let bad_gap = vec![
        AcceptedSlice {
            candidate_id: 1,
            detected_sample: 12_000,
            zero_cross_sample: 12_000,
            snapped_sample: 12_000,
            zero_cross_offset_samples: 0,
            grid_snap_offset_samples: 0,
            strength_milli: 600,
        },
        AcceptedSlice {
            candidate_id: 2,
            detected_sample: 12_500,
            zero_cross_sample: 12_500,
            snapped_sample: 12_500,
            zero_cross_offset_samples: 0,
            grid_snap_offset_samples: 0,
            strength_milli: 600,
        },
    ];
    assert_eq!(
        verify_slice_spacing_invariants(&policy, &bad_gap),
        Err(SliceGridSnapError::SpacingInvariantViolated {
            prev_id: 1,
            next_id: 2,
            gap_samples: 500,
            min_spacing: 2_400,
        })
    );
}
