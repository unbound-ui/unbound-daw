use super::{
    HopDirection, HopOutcome, SensitivityPreset, ThresholdPolicy, TransientCandidate,
    TransientHopPlanner, TransientSpecError,
};

fn build_planner(
    sample_rate_hz: u32,
    policy: ThresholdPolicy,
) -> Result<TransientHopPlanner, TransientSpecError> {
    TransientHopPlanner::new(sample_rate_hz, policy)
}

#[test]
fn presets_have_ordered_sensitivity_and_valid_debounce() -> Result<(), TransientSpecError> {
    let ultra = ThresholdPolicy::from_preset(SensitivityPreset::UltraSensitive);
    let balanced = ThresholdPolicy::from_preset(SensitivityPreset::Balanced);
    let strong = ThresholdPolicy::from_preset(SensitivityPreset::StrongPeaksOnly);

    assert!(ultra.peak_threshold_db < balanced.peak_threshold_db);
    assert!(balanced.peak_threshold_db < strong.peak_threshold_db);
    assert!(ultra.min_rise_db < balanced.min_rise_db);
    assert!(balanced.min_rise_db < strong.min_rise_db);
    assert!(ultra.min_debounce_ms < balanced.min_debounce_ms);
    assert!(balanced.min_debounce_ms < strong.min_debounce_ms);

    let d_ultra = ultra.effective_debounce_samples(48_000)?;
    let d_balanced = balanced.effective_debounce_samples(48_000)?;
    let d_strong = strong.effective_debounce_samples(48_000)?;
    assert_eq!(d_ultra, 384);
    assert_eq!(d_balanced, 720);
    assert_eq!(d_strong, 1_680);
    Ok(())
}

#[test]
fn policy_validation_rejects_invalid_values_with_chinese_errors() {
    let invalid_rate = build_planner(4_000, ThresholdPolicy::balanced());
    assert!(matches!(
        invalid_rate,
        Err(TransientSpecError::InvalidSampleRate {
            sample_rate_hz: 4_000
        })
    ));
    if let Err(err) = invalid_rate {
        assert!(err.to_string().contains("采样率无效"));
    }

    let invalid_peak = ThresholdPolicy::balanced().with_peak_threshold_db(3.0);
    let res_peak = invalid_peak.validate();
    assert!(matches!(
        res_peak,
        Err(TransientSpecError::ThresholdOutOfBounds { .. })
    ));
    if let Err(err) = res_peak {
        assert!(err.to_string().contains("瞬态峰值阈值超出范围"));
    }

    let invalid_debounce = ThresholdPolicy::balanced().with_min_debounce_ms(-1.0);
    assert!(matches!(
        invalid_debounce.validate(),
        Err(TransientSpecError::InvalidDebounceWindow { .. })
    ));

    let invalid_step = ThresholdPolicy::balanced().with_min_step_samples(0);
    assert!(matches!(
        invalid_step.validate(),
        Err(TransientSpecError::InvalidMinStepSamples {
            min_step_samples: 0
        })
    ));
}

#[test]
fn debounce_keeps_stronger_peak_within_window() -> Result<(), TransientSpecError> {
    let policy = ThresholdPolicy::balanced()
        .with_peak_threshold_db(-20.0)
        .with_min_rise_db(4.0)
        .with_min_debounce_ms(10.0)
        .with_min_step_samples(64);
    let mut planner = build_planner(48_000, policy)?;

    planner.insert_candidate(TransientCandidate::new(1, 10, 1_000, -12.0, 8.0)?)?;
    planner.insert_candidate(TransientCandidate::new(1, 10, 1_200, -6.0, 10.0)?)?;
    planner.insert_candidate(TransientCandidate::new(1, 10, 1_300, -15.0, 7.0)?)?;
    planner.insert_candidate(TransientCandidate::new(1, 10, 2_000, -10.0, 9.0)?)?;
    planner.insert_candidate(TransientCandidate::new(1, 10, 2_600, -25.0, 9.0)?)?;
    planner.insert_candidate(TransientCandidate::new(1, 10, 3_000, -8.0, 2.0)?)?;

    let filtered = planner.filter_track_transients(1)?;
    assert_eq!(filtered.accepted.len(), 2);
    assert_eq!(filtered.accepted[0].sample_pos, 1_200);
    assert_eq!(filtered.accepted[1].sample_pos, 2_000);
    assert_eq!(filtered.rejected_debounced, 2);
    assert_eq!(filtered.rejected_below_peak, 1);
    assert_eq!(filtered.rejected_low_rise, 1);
    Ok(())
}

#[test]
fn clip_bounds_and_edges_filter_and_anchor_hops() -> Result<(), TransientSpecError> {
    let policy = ThresholdPolicy::balanced()
        .with_peak_threshold_db(-24.0)
        .with_min_rise_db(3.0)
        .with_min_debounce_ms(5.0)
        .with_include_clip_edges(true)
        .with_wrap_around(false);
    let mut planner = build_planner(48_000, policy)?;
    planner.set_clip_bounds(2, 500, 5_000)?;
    planner.insert_candidate(TransientCandidate::new(2, 99, 200, -6.0, 12.0)?)?;
    planner.insert_candidate(TransientCandidate::new(2, 99, 1_500, -8.0, 10.0)?)?;
    planner.insert_candidate(TransientCandidate::new(2, 99, 6_000, -5.0, 14.0)?)?;

    let filtered = planner.filter_track_transients(2)?;
    assert_eq!(filtered.accepted.len(), 1);
    assert_eq!(filtered.rejected_out_of_range, 2);

    let step1 = planner.hop(2, 400, HopDirection::Forward)?;
    assert_eq!(
        step1,
        HopOutcome::Jumped {
            from_sample: 400,
            to_sample: 500,
            direction: HopDirection::Forward,
            wrapped: false,
            candidate_index: 0,
        }
    );
    let step2 = planner.hop(2, 500, HopDirection::Forward)?;
    assert_eq!(
        step2,
        HopOutcome::Jumped {
            from_sample: 500,
            to_sample: 1_500,
            direction: HopDirection::Forward,
            wrapped: false,
            candidate_index: 1,
        }
    );
    let step3 = planner.hop(2, 1_500, HopDirection::Forward)?;
    assert_eq!(
        step3,
        HopOutcome::Jumped {
            from_sample: 1_500,
            to_sample: 5_000,
            direction: HopDirection::Forward,
            wrapped: false,
            candidate_index: 2,
        }
    );
    let edge = planner.hop(2, 5_000, HopDirection::Forward)?;
    assert_eq!(
        edge,
        HopOutcome::BlockedAtEdge {
            current_sample: 5_000,
            direction: HopDirection::Forward,
        }
    );
    Ok(())
}

#[test]
fn bidirectional_wrap_and_multi_step_audit() -> Result<(), TransientSpecError> {
    let policy = ThresholdPolicy::balanced()
        .with_peak_threshold_db(-20.0)
        .with_min_rise_db(4.0)
        .with_min_debounce_ms(5.0)
        .with_wrap_around(true);
    let mut planner = build_planner(48_000, policy)?;
    planner.insert_candidate(TransientCandidate::new(7, 1, 1_000, -10.0, 8.0)?)?;
    planner.insert_candidate(TransientCandidate::new(7, 1, 2_000, -9.0, 9.0)?)?;
    planner.insert_candidate(TransientCandidate::new(7, 1, 3_000, -8.0, 11.0)?)?;

    let forward_wrap = planner.hop(7, 3_000, HopDirection::Forward)?;
    assert_eq!(
        forward_wrap,
        HopOutcome::Jumped {
            from_sample: 3_000,
            to_sample: 1_000,
            direction: HopDirection::Forward,
            wrapped: true,
            candidate_index: 0,
        }
    );

    let backward_wrap = planner.hop(7, 1_000, HopDirection::Backward)?;
    assert_eq!(
        backward_wrap,
        HopOutcome::Jumped {
            from_sample: 1_000,
            to_sample: 3_000,
            direction: HopDirection::Backward,
            wrapped: true,
            candidate_index: 2,
        }
    );

    let multi = planner.hop_multi_step(7, 3_000, HopDirection::Backward, 3)?;
    assert_eq!(multi.len(), 3);
    assert!(matches!(
        multi[0],
        HopOutcome::Jumped {
            to_sample: 2_000,
            wrapped: false,
            ..
        }
    ));
    assert!(matches!(
        multi[1],
        HopOutcome::Jumped {
            to_sample: 1_000,
            wrapped: false,
            ..
        }
    ));
    assert!(matches!(
        multi[2],
        HopOutcome::Jumped {
            to_sample: 3_000,
            wrapped: true,
            ..
        }
    ));
    assert_eq!(planner.audit_log().len(), 5);
    assert_eq!(planner.audit_log()[0].sequence, 1);
    assert_eq!(planner.audit_log()[4].sequence, 5);
    Ok(())
}

#[test]
fn locked_track_and_duplicate_candidate_rejected() -> Result<(), TransientSpecError> {
    let mut planner = build_planner(44_100, ThresholdPolicy::balanced())?;
    planner.insert_candidate(TransientCandidate::new(3, 5, 4_000, -10.0, 9.0)?)?;
    let dup = planner.insert_candidate(TransientCandidate::new(3, 5, 4_000, -8.0, 10.0)?);
    assert!(matches!(
        dup,
        Err(TransientSpecError::DuplicateCandidatePosition {
            sample_pos: 4_000,
            track_id: 3,
        })
    ));

    planner.set_track_locked(3, true);
    let locked = planner.hop(3, 0, HopDirection::Forward);
    assert!(matches!(
        locked,
        Err(TransientSpecError::TrackLocked { track_id: 3 })
    ));

    planner.set_track_locked(3, false);
    assert!(planner.remove_candidate(3, 4_000).is_some());
    let empty = planner.hop(3, 0, HopDirection::Forward)?;
    assert_eq!(
        empty,
        HopOutcome::NoEligibleTransients {
            current_sample: 0,
            direction: HopDirection::Forward,
        }
    );
    Ok(())
}
