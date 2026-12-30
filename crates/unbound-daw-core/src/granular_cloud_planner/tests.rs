use super::{
    CloudSpreadParams, CloudWindowKind, CloudWindowParams, GRANULAR_CLOUD_SCHEMA_VERSION,
    GrainDistributionMode, GranularCloudParams, GranularCloudPlannerError, MAX_DENSITY_HZ,
    MAX_GRAIN_DURATION_MS, MAX_OVERLAP_CAP, MAX_SCHEDULED_GRAINS, MIN_DENSITY_HZ,
    MIN_GRAIN_DURATION_MS, OverlapLimitPolicy, compute_overlap_profile,
    decode_cloud_params_json, decode_cloud_plan_json, encode_cloud_params_json,
    encode_cloud_plan_json, plan_granular_cloud, verify_cloud_plan,
};

fn build_valid_params() -> GranularCloudParams {
    GranularCloudParams {
        schema_version: GRANULAR_CLOUD_SCHEMA_VERSION,
        sample_rate_hz: 48_000,
        grain_duration_ms: 120.0,
        density_hz: 32.0,
        overlap_cap: 6,
        overlap_policy: OverlapLimitPolicy::DropNew,
        distribution_mode: GrainDistributionMode::Jittered,
        window: CloudWindowParams {
            kind: CloudWindowKind::Hann,
            shape: 0.5,
            skew: 0.0,
            gain_norm: true,
        },
        spread: CloudSpreadParams {
            position_norm: 0.4,
            position_spray: 0.25,
            timing_jitter: 0.4,
            duration_jitter: 0.15,
            pitch_semitones: 0.0,
            pitch_spray_cents: 15.0,
            pan_center: 0.0,
            pan_spread: 0.7,
            reverse_prob: 0.25,
        },
        gain_db: 0.0,
        energy_compensation: true,
        seed: 42_026,
    }
}

#[test]
fn window_evaluation_and_energy_factor_are_bounded() -> Result<(), GranularCloudPlannerError> {
    let kinds = [
        CloudWindowKind::Hann,
        CloudWindowKind::Tukey,
        CloudWindowKind::Blackman,
        CloudWindowKind::Gaussian,
        CloudWindowKind::Triangular,
        CloudWindowKind::Trapezoid,
    ];
    for kind in kinds {
        let win = CloudWindowParams {
            kind,
            shape: 0.5,
            skew: 0.25,
            gain_norm: true,
        };
        for step in 0..=20 {
            let phase = step as f64 / 20.0;
            let amp = win.evaluate(phase)?;
            assert!(amp.is_finite());
            assert!((0.0..=1.0).contains(&amp));
        }
        let energy = win.energy_factor(64);
        assert!(energy.is_finite() && energy > 0.0 && energy <= 1.0);
    }

    let hann = CloudWindowParams::default();
    assert!(hann.evaluate(0.0)? < 1e-9);
    assert!((hann.evaluate(0.5)? - 1.0).abs() < 1e-9);
    assert!(hann.evaluate(1.0)? < 1e-9);
    assert!(matches!(
        hann.evaluate(1.5),
        Err(GranularCloudPlannerError::InvalidWindowPhase { .. })
    ));
    assert!(matches!(
        hann.evaluate(f64::NAN),
        Err(GranularCloudPlannerError::InvalidWindowPhase { .. })
    ));
    Ok(())
}

#[test]
fn parameter_validation_rejects_invalid_inputs_with_chinese_messages() {
    let mut bad_schema = build_valid_params();
    bad_schema.schema_version = 99;
    let err = bad_schema.validate().err();
    assert!(matches!(
        err,
        Some(GranularCloudPlannerError::UnsupportedSchemaVersion { .. })
    ));
    if let Some(e) = err {
        assert!(e.to_string().contains("版本"));
    }

    let mut bad_sr = build_valid_params();
    bad_sr.sample_rate_hz = 1_000;
    assert!(matches!(
        bad_sr.validate(),
        Err(GranularCloudPlannerError::InvalidSampleRate { .. })
    ));

    let mut bad_dur = build_valid_params();
    bad_dur.grain_duration_ms = MAX_GRAIN_DURATION_MS + 10.0;
    assert!(matches!(
        bad_dur.validate(),
        Err(GranularCloudPlannerError::ParameterOutOfRange {
            field: "grain_duration_ms",
            ..
        })
    ));

    let mut nan_density = build_valid_params();
    nan_density.density_hz = f64::NAN;
    assert!(matches!(
        nan_density.validate(),
        Err(GranularCloudPlannerError::NonFiniteParameter {
            field: "density_hz"
        })
    ));

    let mut bad_cap = build_valid_params();
    bad_cap.overlap_cap = MAX_OVERLAP_CAP + 1;
    assert!(matches!(
        bad_cap.validate(),
        Err(GranularCloudPlannerError::InvalidOverlapCap { .. })
    ));

    let mut low_dur = build_valid_params();
    low_dur.grain_duration_ms = MIN_GRAIN_DURATION_MS - 0.5;
    assert!(low_dur.validate().is_err());

    let mut low_density = build_valid_params();
    low_density.density_hz = MIN_DENSITY_HZ - 0.05;
    assert!(low_density.validate().is_err());

    let mut high_density = build_valid_params();
    high_density.density_hz = MAX_DENSITY_HZ + 1.0;
    assert!(high_density.validate().is_err());
}

#[test]
fn planner_is_strictly_deterministic_for_same_seed() -> Result<(), GranularCloudPlannerError> {
    let params = build_valid_params();
    let plan_a = plan_granular_cloud(&params, 96_000, 1_500.0, 256)?;
    let plan_b = plan_granular_cloud(&params, 96_000, 1_500.0, 256)?;
    assert_eq!(plan_a, plan_b);
    assert_eq!(plan_a.fingerprint_fnv1a64, plan_b.fingerprint_fnv1a64);
    assert!(!plan_a.events.is_empty());
    verify_cloud_plan(&plan_a)?;

    let mut other_seed = params;
    other_seed.seed = 99_999;
    let plan_c = plan_granular_cloud(&other_seed, 96_000, 1_500.0, 256)?;
    assert_ne!(plan_a.fingerprint_fnv1a64, plan_c.fingerprint_fnv1a64);
    verify_cloud_plan(&plan_c)?;
    Ok(())
}

#[test]
fn all_distribution_modes_produce_valid_sorted_plans() -> Result<(), GranularCloudPlannerError> {
    let modes = [
        GrainDistributionMode::Periodic,
        GrainDistributionMode::Jittered,
        GrainDistributionMode::PoissonLike,
        GrainDistributionMode::BurstCluster,
    ];
    for mode in modes {
        let mut params = build_valid_params();
        params.distribution_mode = mode;
        params.overlap_cap = 12;
        let plan = plan_granular_cloud(&params, 120_000, 2_000.0, 512)?;
        assert!(!plan.events.is_empty());
        assert!(plan.overlap_stats.peak_overlap <= params.overlap_cap);
        verify_cloud_plan(&plan)?;
    }

    let mut periodic = build_valid_params();
    periodic.distribution_mode = GrainDistributionMode::Periodic;
    periodic.density_hz = 10.0;
    periodic.grain_duration_ms = 50.0;
    periodic.overlap_cap = 8;
    periodic.spread.duration_jitter = 0.0;
    let plan = plan_granular_cloud(&periodic, 48_000, 500.0, 32)?;
    assert_eq!(plan.events.len(), 5);
    assert_eq!(plan.events[0].onset_frame, 0);
    assert_eq!(plan.events[1].onset_frame, 4_800);
    assert_eq!(plan.events[2].onset_frame, 9_600);
    Ok(())
}

#[test]
fn overlap_policies_enforce_strict_cap() -> Result<(), GranularCloudPlannerError> {
    let policies = [
        OverlapLimitPolicy::DropNew,
        OverlapLimitPolicy::StealOldest,
        OverlapLimitPolicy::DeferToNextSlot,
    ];
    for policy in policies {
        let mut params = build_valid_params();
        params.grain_duration_ms = 400.0;
        params.density_hz = 50.0;
        params.overlap_cap = 4;
        params.overlap_policy = policy;
        params.spread.duration_jitter = 0.0;

        let plan = plan_granular_cloud(&params, 96_000, 1_000.0, 512)?;
        verify_cloud_plan(&plan)?;
        assert!(plan.overlap_stats.peak_overlap <= 4);
        let (peak, avg) = compute_overlap_profile(&plan.events, plan.horizon_frames);
        assert!(peak <= 4);
        assert!(avg > 0.0 && avg <= 4.0);
        match policy {
            OverlapLimitPolicy::DropNew => assert!(plan.overlap_stats.dropped_count > 0),
            OverlapLimitPolicy::StealOldest => assert!(plan.overlap_stats.stolen_count > 0),
            OverlapLimitPolicy::DeferToNextSlot => assert!(plan.overlap_stats.deferred_count > 0),
        }
    }
    Ok(())
}

#[test]
fn json_round_trip_preserves_params_and_plan_integrity() -> Result<(), GranularCloudPlannerError> {
    let params = build_valid_params();
    let params_json = encode_cloud_params_json(&params)?;
    let decoded_params = decode_cloud_params_json(&params_json)?;
    assert_eq!(params, decoded_params);

    let plan = plan_granular_cloud(&params, 96_000, 1_200.0, 256)?;
    let plan_json = encode_cloud_plan_json(&plan)?;
    let decoded_plan = decode_cloud_plan_json(&plan_json)?;
    assert_eq!(plan.schema_version, decoded_plan.schema_version);
    assert_eq!(plan.source_frames, decoded_plan.source_frames);
    assert_eq!(plan.horizon_frames, decoded_plan.horizon_frames);
    assert_eq!(plan.fingerprint_fnv1a64, decoded_plan.fingerprint_fnv1a64);
    assert_eq!(plan.overlap_stats.peak_overlap, decoded_plan.overlap_stats.peak_overlap);
    assert_eq!(plan.overlap_stats.dropped_count, decoded_plan.overlap_stats.dropped_count);
    assert_eq!(plan.overlap_stats.stolen_count, decoded_plan.overlap_stats.stolen_count);
    assert_eq!(plan.overlap_stats.deferred_count, decoded_plan.overlap_stats.deferred_count);
    assert!((plan.overlap_stats.average_overlap - decoded_plan.overlap_stats.average_overlap).abs() < 1e-12);
    assert_eq!(plan.events.len(), decoded_plan.events.len());
    for (orig, rt) in plan.events.iter().zip(decoded_plan.events.iter()) {
        assert_eq!(orig.grain_id, rt.grain_id);
        assert_eq!(orig.onset_frame, rt.onset_frame);
        assert_eq!(orig.end_frame, rt.end_frame);
        assert_eq!(orig.duration_frames, rt.duration_frames);
        assert_eq!(orig.source_start_frame, rt.source_start_frame);
        assert_eq!(orig.reversed, rt.reversed);
        assert_eq!(orig.window_kind, rt.window_kind);
        assert_eq!(orig.active_overlap_at_onset, rt.active_overlap_at_onset);
        assert!((orig.playback_rate - rt.playback_rate).abs() < 1e-12);
        assert!((orig.pitch_cents_offset - rt.pitch_cents_offset).abs() < 1e-12);
        assert!((orig.pan - rt.pan).abs() < 1e-12);
        assert!((orig.gain - rt.gain).abs() < 1e-12);
        assert!((orig.window_shape - rt.window_shape).abs() < 1e-12);
        assert!((orig.window_skew - rt.window_skew).abs() < 1e-12);
    }

    let mut tampered = decoded_plan;
    if let Some(first) = tampered.events.first_mut() {
        first.pan = 0.99;
    }
    let tampered_err = verify_cloud_plan(&tampered);
    assert!(matches!(
        tampered_err,
        Err(GranularCloudPlannerError::InconsistentPlan { .. })
    ));

    let bad_json = decode_cloud_plan_json("{not-json");
    assert!(matches!(
        bad_json,
        Err(GranularCloudPlannerError::DeserializationFailed { .. })
    ));
    Ok(())
}

#[test]
fn planner_rejects_invalid_horizon_source_and_limit() {
    let params = build_valid_params();
    assert!(matches!(
        plan_granular_cloud(&params, 0, 500.0, 64),
        Err(GranularCloudPlannerError::InvalidSourceFrameCount { .. })
    ));
    assert!(matches!(
        plan_granular_cloud(&params, 48_000, 0.0, 64),
        Err(GranularCloudPlannerError::InvalidPlanHorizon { .. })
    ));
    assert!(matches!(
        plan_granular_cloud(&params, 48_000, 500.0, 0),
        Err(GranularCloudPlannerError::InvalidGrainCountLimit { .. })
    ));
    assert!(matches!(
        plan_granular_cloud(&params, 48_000, 500.0, MAX_SCHEDULED_GRAINS + 1),
        Err(GranularCloudPlannerError::InvalidGrainCountLimit { .. })
    ));
}

#[test]
fn energy_compensation_scales_gain_down_with_higher_overlap() {
    let params = build_valid_params();
    let win_energy = params.window.energy_factor(64);
    let gain_single = params.gain_for_overlap(1, win_energy);
    let gain_four = params.gain_for_overlap(4, win_energy);
    assert!(gain_four < gain_single);
    assert!(((gain_single / gain_four) - 2.0).abs() < 1e-9);
}
