use super::{
    CrossfadeCurve, SpliceCandidate, SpliceError, SpliceGuardPolicy, TakeSlice, ZeroCrossingMode,
    audit_comp_splices, evaluate_curve_gains, find_nearest_zero_crossing, validate_policy,
    validate_splice,
};

fn default_policy() -> SpliceGuardPolicy {
    SpliceGuardPolicy {
        sample_rate_hz: 48_000,
        min_crossfade_frames: 16,
        max_crossfade_frames: 4_800,
        default_curve: CrossfadeCurve::EqualPower,
        zero_crossing_mode: ZeroCrossingMode::RequireStrict,
        zero_crossing_search_window_frames: 64,
        max_zero_crossing_residual: 0.02,
        max_dc_step_amplitude: 0.15,
        allow_phase_polarity_mismatch: false,
    }
}

fn sample_take(
    take_id: &str,
    lane_index: u32,
    start: u64,
    end: u64,
    head_handle: u64,
    tail_handle: u64,
    inverted: bool,
) -> TakeSlice {
    TakeSlice {
        take_id: take_id.to_string(),
        lane_index,
        timeline_start_frame: start,
        timeline_end_frame: end,
        source_offset_frame: 0,
        head_handle_frames: head_handle,
        tail_handle_frames: tail_handle,
        polarity_inverted: inverted,
    }
}

fn sample_splice(
    splice_id: &str,
    outgoing_id: &str,
    incoming_id: &str,
    splice_frame: u64,
    crossfade_frames: u64,
) -> SpliceCandidate {
    SpliceCandidate {
        splice_id: splice_id.to_string(),
        outgoing_take_id: outgoing_id.to_string(),
        incoming_take_id: incoming_id.to_string(),
        splice_frame,
        crossfade_frames,
        curve: CrossfadeCurve::EqualPower,
        outgoing_edge_sample: 0.01,
        incoming_edge_sample: -0.01,
        window_origin_frame: splice_frame.saturating_sub(4),
        outgoing_samples: vec![0.4, 0.25, 0.1, 0.01, -0.08, -0.2, -0.3, -0.4],
        incoming_samples: vec![-0.3, -0.15, -0.005, 0.09, 0.2, 0.3, 0.25, 0.1],
    }
}

#[test]
fn policy_validation_rejects_invalid_bounds() {
    let mut bad = default_policy();
    bad.sample_rate_hz = 1_000;
    assert_eq!(
        validate_policy(&bad),
        Err(SpliceError::InvalidSampleRate {
            sample_rate_hz: 1_000
        })
    );
    if let Err(err) = validate_policy(&bad) {
        assert!(err.to_string().contains("采样率"));
    }

    let mut bad_fade = default_policy();
    bad_fade.min_crossfade_frames = 100;
    bad_fade.max_crossfade_frames = 50;
    assert!(matches!(
        validate_policy(&bad_fade),
        Err(SpliceError::InvalidCrossfadeBounds { .. })
    ));

    let mut bad_res = default_policy();
    bad_res.max_zero_crossing_residual = f64::NAN;
    assert!(matches!(
        validate_policy(&bad_res),
        Err(SpliceError::InvalidResidualThreshold { .. })
    ));

    let mut bad_dc = default_policy();
    bad_dc.max_dc_step_amplitude = 0.0;
    assert!(matches!(
        validate_policy(&bad_dc),
        Err(SpliceError::InvalidDcStepThreshold { .. })
    ));
}

#[test]
fn equal_power_curve_preserves_unit_energy() {
    let mut idx = 0;
    while idx <= 10 {
        let progress = f64::from(idx) / 10.0;
        let res = evaluate_curve_gains(CrossfadeCurve::EqualPower, progress);
        assert!(res.is_ok());
        if let Ok((out_gain, in_gain)) = res {
            let energy = out_gain * out_gain + in_gain * in_gain;
            assert!((energy - 1.0).abs() < 1e-12);
        }
        idx += 1;
    }
    assert!(matches!(
        evaluate_curve_gains(CrossfadeCurve::Linear, 1.5),
        Err(SpliceError::ProgressOutOfRange { .. })
    ));
}

#[test]
fn zero_crossing_search_selects_closest_point() {
    let wave = vec![0.5, 0.2, 0.01, -0.1, -0.2, 0.005, 0.2];
    let result = find_nearest_zero_crossing(&wave, 100, 103, 10, 0.02);
    assert!(result.is_ok());
    if let Ok(found) = result {
        assert!(found.is_some());
        if let Some(pt) = found {
            assert_eq!(pt.frame, 102);
            assert_eq!(pt.offset_from_target, -1);
            assert!((pt.residual_amplitude - 0.01).abs() < 1e-12);
        }
    }
    let bad_wave = vec![0.1, f64::INFINITY, -0.1];
    assert_eq!(
        find_nearest_zero_crossing(&bad_wave, 0, 1, 5, 0.05),
        Err(SpliceError::NonFiniteSample {
            context: "过零点检测窗口"
        })
    );
}

#[test]
fn validate_splice_accepts_valid_comp_boundary() {
    let policy = default_policy();
    let out_take = sample_take("take_a", 0, 0, 1_000, 256, 256, false);
    let in_take = sample_take("take_b", 1, 1_000, 2_000, 256, 256, false);
    let splice = sample_splice("sp_1", "take_a", "take_b", 1_000, 128);
    let outcome = validate_splice(&policy, &out_take, &in_take, &splice);
    assert!(outcome.is_ok());
    if let Ok(val) = outcome {
        assert_eq!(val.effective_crossfade_frames, 128);
        assert!(val.outgoing_zero_crossing.is_some());
        assert!(val.incoming_zero_crossing.is_some());
        assert!(!val.polarity_warning);
        assert!((val.edge_dc_step - 0.02).abs() < 1e-12);
        assert!(val.midpoint_fade_out_gain > 0.7);
        assert!(val.midpoint_fade_in_gain > 0.7);
    }
}

#[test]
fn validate_splice_enforces_handles_dc_and_polarity() {
    let policy = default_policy();
    let out_short = sample_take("take_a", 0, 0, 1_000, 100, 10, false);
    let in_take = sample_take("take_b", 1, 1_000, 2_000, 256, 256, false);
    let splice = sample_splice("sp_short", "take_a", "take_b", 1_000, 128);
    assert!(matches!(
        validate_splice(&policy, &out_short, &in_take, &splice),
        Err(SpliceError::InsufficientHandleFrames { .. })
    ));

    let out_ok = sample_take("take_a", 0, 0, 1_000, 256, 256, false);
    let mut high_dc = sample_splice("sp_dc", "take_a", "take_b", 1_000, 128);
    high_dc.outgoing_edge_sample = 0.4;
    high_dc.incoming_edge_sample = -0.3;
    assert!(matches!(
        validate_splice(&policy, &out_ok, &in_take, &high_dc),
        Err(SpliceError::DcStepExceeded { .. })
    ));

    let in_inv = sample_take("take_b", 1, 1_000, 2_000, 256, 256, true);
    assert!(matches!(
        validate_splice(&policy, &out_ok, &in_inv, &splice),
        Err(SpliceError::PolarityMismatchForbidden { .. })
    ));

    let mut warn_policy = default_policy();
    warn_policy.allow_phase_polarity_mismatch = true;
    let warn_res = validate_splice(&warn_policy, &out_ok, &in_inv, &splice);
    assert!(warn_res.is_ok());
    if let Ok(val) = warn_res {
        assert!(val.polarity_warning);
    }
}

#[test]
fn validate_splice_rejects_missing_zero_crossing_when_strict() {
    let policy = default_policy();
    let out_take = sample_take("take_a", 0, 0, 1_000, 256, 256, false);
    let in_take = sample_take("take_b", 1, 1_000, 2_000, 256, 256, false);
    let mut splice = sample_splice("sp_no_zc", "take_a", "take_b", 1_000, 128);
    splice.outgoing_samples = vec![0.3, 0.35, 0.4, 0.42, 0.38];
    let err = validate_splice(&policy, &out_take, &in_take, &splice);
    assert!(matches!(err, Err(SpliceError::ZeroCrossingMissing { .. })));
    if let Err(msg) = err {
        assert!(msg.to_string().contains("未找到有效过零点"));
    }
}

#[test]
fn audit_comp_splices_aggregates_and_catches_duplicates() {
    let mut policy = default_policy();
    policy.allow_phase_polarity_mismatch = true;
    let takes = vec![
        sample_take("t1", 0, 0, 1_000, 200, 200, false),
        sample_take("t2", 1, 1_000, 2_000, 200, 200, true),
        sample_take("t3", 2, 2_000, 3_000, 200, 200, true),
    ];
    let splices = vec![
        sample_splice("s1", "t1", "t2", 1_000, 64),
        sample_splice("s2", "t2", "t3", 2_000, 96),
    ];
    let report = audit_comp_splices(&policy, &takes, &splices);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.total_takes, 3);
        assert_eq!(r.total_splices, 2);
        assert_eq!(r.covered_lanes.len(), 3);
        assert_eq!(r.referenced_takes.len(), 3);
        assert_eq!(r.total_crossfade_frames, 160);
        assert_eq!(r.polarity_mismatch_splices.len(), 1);
        assert!(r.polarity_mismatch_splices.contains("s1"));
    }

    let dup_takes = vec![
        sample_take("t1", 0, 0, 500, 100, 100, false),
        sample_take("t1", 1, 500, 1_000, 100, 100, false),
    ];
    assert!(matches!(
        audit_comp_splices(&policy, &dup_takes, &[]),
        Err(SpliceError::DuplicateTakeId { .. })
    ));
}
