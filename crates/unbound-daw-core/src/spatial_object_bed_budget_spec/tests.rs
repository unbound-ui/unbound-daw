use super::*;

fn make_request(
    object_id: u32,
    priority: ObjectPriority,
    x: f64,
    y: f64,
    z: f64,
    activity_level: f64,
    binaural_mode: BinauralDistanceMode,
) -> SpatialObjectRequest {
    SpatialObjectRequest {
        object_id,
        priority,
        x,
        y,
        z,
        spread: 0.25,
        activity_level,
        binaural_mode,
        pinned_to_object: false,
        muted: false,
    }
}

#[test]
fn layout_capacity_respects_128_channel_limit() {
    let cases = [
        (BedLayoutKind::Stereo20, 2, 126),
        (BedLayoutKind::Surround51, 6, 122),
        (BedLayoutKind::Atmos712, 10, 118),
        (BedLayoutKind::Atmos714, 12, 116),
        (BedLayoutKind::Atmos914, 14, 114),
        (BedLayoutKind::Atmos916, 16, 112),
    ];
    for (layout, expected_bed, expected_obj) in cases {
        assert_eq!(layout.channel_count(), expected_bed);
        assert_eq!(layout.max_dynamic_objects(), expected_obj);
        assert_eq!(
            layout.channel_count() + layout.max_dynamic_objects(),
            MAX_TOTAL_SPATIAL_CHANNELS
        );
        assert!(!layout.label_zh().is_empty());
        assert!(layout.code() > 0);
    }
    assert!(MAX_OBJECT_TRACK_LIMIT == 128);
    assert!(MAX_SPEAKER_BED_CHANNELS == 16);
    assert!(DEFAULT_RT_SUBSYSTEM_BUDGET_PERCENT == 35);
}

#[test]
fn policy_validation_rejects_invalid_limits_and_thresholds() {
    let mut policy =
        BudgetPolicy::default_for(BedLayoutKind::Atmos712, RtProfileTier::Rate48kFrames128);
    assert!(policy.validate().is_ok());

    policy.max_object_tracks = 119;
    let err = policy.validate().err();
    assert!(matches!(
        err,
        Some(BudgetSpecError::InvalidObjectLimit {
            requested: 119,
            max_allowed: 118
        })
    ));
    if let Some(e) = err {
        assert!(!e.message_zh().is_empty());
        assert!(format!("{}", e).contains("对象轨上限无效"));
    }

    policy.max_object_tracks = 118;
    policy.degradation_threshold_percent = 0;
    assert!(matches!(
        policy.validate(),
        Err(BudgetSpecError::InvalidDegradationThreshold { percent: 0 })
    ));

    policy.degradation_threshold_percent = 85;
    policy.custom_budget_micros = Some(0);
    assert!(matches!(
        policy.validate(),
        Err(BudgetSpecError::InvalidBudgetMicros { value: 0 })
    ));

    policy.custom_budget_micros = Some(500);
    policy.max_memory_bytes = 0;
    assert!(matches!(
        policy.validate(),
        Err(BudgetSpecError::InvalidMemoryBudget { bytes: 0 })
    ));
}

#[test]
fn request_validation_checks_finite_and_bounds() {
    let mut req = make_request(
        1,
        ObjectPriority::Normal,
        0.0,
        0.5,
        0.2,
        0.8,
        BinauralDistanceMode::Mid,
    );
    assert!(req.validate().is_ok());

    req.x = f64::NAN;
    let err = req.validate().err();
    assert!(matches!(
        err,
        Some(BudgetSpecError::NonFiniteParameter { field: "x" })
    ));
    if let Some(e) = err {
        assert!(format!("{}", e).contains("非法非有限数值"));
    }

    req.x = 1.5;
    assert!(matches!(
        req.validate(),
        Err(BudgetSpecError::CoordinateOutOfRange { field: "x" })
    ));

    req.x = 0.0;
    req.z = -0.1;
    assert!(matches!(
        req.validate(),
        Err(BudgetSpecError::CoordinateOutOfRange { field: "z" })
    ));
}

#[test]
fn preemption_and_fallback_to_bed_are_deterministic() -> Result<(), BudgetSpecError> {
    let mut policy =
        BudgetPolicy::default_for(BedLayoutKind::Atmos714, RtProfileTier::Rate48kFrames128);
    policy.max_object_tracks = 2;
    policy.fallback_policy = FallbackPolicy::PreemptByPriority;

    let requests = [
        make_request(
            10,
            ObjectPriority::Background,
            0.0,
            0.8,
            0.1,
            0.4,
            BinauralDistanceMode::Far,
        ),
        make_request(
            20,
            ObjectPriority::Critical,
            -0.5,
            0.5,
            0.2,
            0.9,
            BinauralDistanceMode::Near,
        ),
        make_request(
            30,
            ObjectPriority::High,
            0.4,
            -0.6,
            0.8,
            0.7,
            BinauralDistanceMode::Mid,
        ),
        make_request(
            40,
            ObjectPriority::Normal,
            0.9,
            -0.2,
            0.1,
            0.6,
            BinauralDistanceMode::Off,
        ),
    ];

    let report_a = audit_spatial_budget(&policy, &requests)?;
    let report_b = audit_spatial_budget(&policy, &requests)?;
    assert_eq!(report_a.audit_hash_fnv1a_64, report_b.audit_hash_fnv1a_64);
    report_a.verify_hash()?;

    assert_eq!(report_a.active_object_count, 2);
    assert_eq!(report_a.preempted_count, 2);
    assert_eq!(report_a.fallback_bed_count, 2);
    assert_eq!(report_a.total_used_channels, 14);
    assert_eq!(report_a.severity, AuditSeverity::Degraded);
    assert!(!report_a.warnings_zh.is_empty());

    let rec_20 = report_a.allocations.get(&20).copied();
    assert_eq!(
        rec_20.map(|r| r.disposition),
        Some(AllocationDisposition::ActiveObject)
    );
    let rec_30 = report_a.allocations.get(&30).copied();
    assert_eq!(
        rec_30.map(|r| r.disposition),
        Some(AllocationDisposition::ActiveObject)
    );
    let rec_10 = report_a.allocations.get(&10).copied();
    assert_eq!(
        rec_10.map(|r| r.disposition),
        Some(AllocationDisposition::PreemptedBy { preemptor_id: 20 })
    );
    Ok(())
}

#[test]
fn fallback_policies_cover_reject_drop_and_fold() -> Result<(), BudgetSpecError> {
    let mut requests = Vec::new();
    requests.push(make_request(
        1,
        ObjectPriority::Critical,
        0.0,
        0.5,
        0.0,
        0.9,
        BinauralDistanceMode::Off,
    ));
    requests.push(make_request(
        2,
        ObjectPriority::Normal,
        0.0,
        0.7,
        0.8,
        0.5,
        BinauralDistanceMode::Off,
    ));

    let mut reject_policy =
        BudgetPolicy::default_for(BedLayoutKind::Stereo20, RtProfileTier::Rate48kFrames128);
    reject_policy.max_object_tracks = 1;
    reject_policy.fallback_policy = FallbackPolicy::RejectOverflow;
    let err = audit_spatial_budget(&reject_policy, &requests).err();
    assert!(matches!(
        err,
        Some(BudgetSpecError::ObjectLimitExceeded {
            active_count: 2,
            max_allowed: 1
        })
    ));

    let mut drop_policy = reject_policy.clone();
    drop_policy.fallback_policy = FallbackPolicy::DropLowestPriority;
    let dropped_report = audit_spatial_budget(&drop_policy, &requests)?;
    assert_eq!(dropped_report.dropped_count, 1);
    assert_eq!(dropped_report.fallback_bed_count, 0);

    let mut nearest_policy = reject_policy.clone();
    nearest_policy.fallback_policy = FallbackPolicy::FoldToNearestBed;
    let nearest_report = audit_spatial_budget(&nearest_policy, &requests)?;
    assert_eq!(nearest_report.fallback_bed_count, 1);
    assert_eq!(
        nearest_report
            .bed_fallback_counts
            .get(&BedTargetGroup::TopOverhead)
            .copied(),
        Some(1)
    );

    let mut center_policy = reject_policy;
    center_policy.fallback_policy = FallbackPolicy::FoldToCenterBed;
    let center_report = audit_spatial_budget(&center_policy, &requests)?;
    assert_eq!(
        center_report
            .bed_fallback_counts
            .get(&BedTargetGroup::Center)
            .copied(),
        Some(1)
    );
    Ok(())
}

#[test]
fn duplicate_object_id_and_muted_handling() -> Result<(), BudgetSpecError> {
    let policy =
        BudgetPolicy::default_for(BedLayoutKind::Surround51, RtProfileTier::Rate48kFrames64);
    let dup = [
        make_request(
            7,
            ObjectPriority::Normal,
            0.0,
            0.0,
            0.0,
            0.5,
            BinauralDistanceMode::Off,
        ),
        make_request(
            7,
            ObjectPriority::High,
            0.1,
            0.1,
            0.1,
            0.6,
            BinauralDistanceMode::Near,
        ),
    ];
    assert!(matches!(
        audit_spatial_budget(&policy, &dup),
        Err(BudgetSpecError::DuplicateObjectId { object_id: 7 })
    ));

    let mut muted_req = make_request(
        8,
        ObjectPriority::Background,
        0.0,
        0.0,
        0.0,
        0.0,
        BinauralDistanceMode::Off,
    );
    muted_req.muted = true;
    let report = audit_spatial_budget(&policy, &[muted_req])?;
    assert_eq!(report.muted_count, 1);
    assert_eq!(report.active_object_count, 0);
    assert_eq!(report.severity, AuditSeverity::Ok);
    Ok(())
}

#[test]
fn rt_budget_degradation_and_over_budget_detection() -> Result<(), BudgetSpecError> {
    let mut policy =
        BudgetPolicy::default_for(BedLayoutKind::Atmos916, RtProfileTier::Rate96kFrames64);
    policy.render_mode = SpatialRenderMode::HoaOrder3;
    policy.custom_budget_micros = Some(60);

    let mut requests = Vec::new();
    for id in 1..=10u32 {
        requests.push(make_request(
            id,
            ObjectPriority::High,
            0.2,
            0.2,
            0.3,
            0.8,
            BinauralDistanceMode::Far,
        ));
    }

    let report = audit_spatial_budget(&policy, &requests)?;
    assert_eq!(report.severity, AuditSeverity::OverBudget);
    assert!(report.cost.early_reflections_simplified);
    assert!(report.cost.total_cost_micros > report.cost.budget_micros);

    let mut tampered = report.clone();
    tampered.audit_hash_fnv1a_64 ^= 1;
    let err = tampered.verify_hash().err();
    assert!(matches!(
        err,
        Some(BudgetSpecError::AuditHashMismatch { .. })
    ));
    if let Some(e) = err {
        assert!(format!("{}", e).contains("审计哈希校验失败"));
    }
    Ok(())
}

#[test]
fn fnv1a_64_matches_known_vectors_and_labels_are_zh() {
    assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(fnv1a_64(b"a"), 0xaf63_dc4c_8601_ec8c);
    assert_eq!(fnv1a_64(b"foobar"), 0x8594_4171_f739_67e8);

    assert_eq!(RtProfileTier::Rate48kFrames128.sample_rate_hz(), 48_000);
    assert_eq!(RtProfileTier::Rate48kFrames128.block_frames(), 128);
    assert_eq!(
        RtProfileTier::Rate48kFrames128.callback_period_micros(),
        2_667
    );
    assert_eq!(RtProfileTier::Rate48kFrames128.spatial_budget_micros(), 933);
    assert_eq!(RtProfileTier::Rate96kFrames128.spatial_budget_micros(), 466);
    assert_eq!(RtProfileTier::Rate96kFrames64.spatial_budget_micros(), 233);

    assert!(!ObjectPriority::Background.label_zh().is_empty());
    assert!(!FallbackPolicy::RejectOverflow.label_zh().is_empty());
    assert!(!BinauralDistanceMode::Off.label_zh().is_empty());
    assert!(!SpatialRenderMode::Vbap3d.label_zh().is_empty());
    assert!(!SpatialRenderMode::HoaOrder1.label_zh().is_empty());
    assert!(!RtProfileTier::Rate48kFrames128.label_zh().is_empty());
    assert!(!BedTargetGroup::Lfe.label_zh().is_empty());
    assert!(!AllocationDisposition::ActiveObject.label_zh().is_empty());
    assert!(!AuditSeverity::Ok.label_zh().is_empty());
    assert!(!AuditSeverity::Degraded.label_zh().is_empty());
    assert!(!AuditSeverity::OverBudget.label_zh().is_empty());
}
