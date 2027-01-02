use super::*;

#[test]
fn test_adm_cube_lossless_cartesian_spherical_round_trip() -> Result<(), String> {
    let transform = AdmCoordinateTransform::new(SphericalMappingMode::AdmCubeNormalized);
    let samples = [
        CartesianCoord::new(0.0, 0.0, 0.0).map_err(|e| e.to_string())?,
        CartesianCoord::new(0.0, 1.0, 0.0).map_err(|e| e.to_string())?,
        CartesianCoord::new(-1.0, 0.0, 0.0).map_err(|e| e.to_string())?,
        CartesianCoord::new(1.0, 0.0, 0.0).map_err(|e| e.to_string())?,
        CartesianCoord::new(0.0, -1.0, 0.0).map_err(|e| e.to_string())?,
        CartesianCoord::new(0.0, 0.0, 1.0).map_err(|e| e.to_string())?,
        CartesianCoord::new(0.0, 0.0, -1.0).map_err(|e| e.to_string())?,
        CartesianCoord::new(-1.0, 1.0, 1.0).map_err(|e| e.to_string())?,
        CartesianCoord::new(1.0, -1.0, -1.0).map_err(|e| e.to_string())?,
        CartesianCoord::new(0.37, -0.82, 0.61).map_err(|e| e.to_string())?,
        CartesianCoord::new(-0.95, -0.12, -0.44).map_err(|e| e.to_string())?,
    ];

    for pt in samples {
        let err = transform
            .round_trip_error_cartesian(pt)
            .map_err(|e| e.to_string())?;
        assert!(err < 1e-12, "往返误差超出阈值: {}", err);
    }

    let front = transform
        .cartesian_to_spherical(CartesianCoord::new(0.0, 1.0, 0.0).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    assert!(front.azimuth_deg.abs() < 1e-9);
    assert!(front.elevation_deg.abs() < 1e-9);
    assert!((front.distance - 1.0).abs() < 1e-9);

    let left = transform
        .cartesian_to_spherical(CartesianCoord::new(-1.0, 0.0, 0.0).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    assert!((left.azimuth_deg - 90.0).abs() < 1e-9);

    let sph_samples = [
        SphericalCoord::new(0.0, 0.0, 1.0).map_err(|e| e.to_string())?,
        SphericalCoord::new(45.0, 35.0, 0.8).map_err(|e| e.to_string())?,
        SphericalCoord::new(-135.0, -20.0, 0.5).map_err(|e| e.to_string())?,
        SphericalCoord::new(180.0, 0.0, 1.0).map_err(|e| e.to_string())?,
        SphericalCoord::new(0.0, 90.0, 1.0).map_err(|e| e.to_string())?,
    ];
    for sph in sph_samples {
        let err = transform
            .round_trip_error_spherical(sph)
            .map_err(|e| e.to_string())?;
        assert!(err < 1e-12, "球坐标往返误差超出阈值: {}", err);
    }

    Ok(())
}

#[test]
fn test_unit_sphere_mode_and_range_validation() -> Result<(), String> {
    let unit_transform = AdmCoordinateTransform::new(SphericalMappingMode::UnitSphere);
    let corner = CartesianCoord::new(1.0, 1.0, 1.0).map_err(|e| e.to_string())?;
    let res = unit_transform.cartesian_to_spherical(corner);
    assert!(matches!(
        res,
        Err(AdmSpecError::UnitSphereRadiusExceeded { .. })
    ));

    let inner = CartesianCoord::new(0.5, 0.5, 0.5).map_err(|e| e.to_string())?;
    let err = unit_transform
        .round_trip_error_cartesian(inner)
        .map_err(|e| e.to_string())?;
    assert!(err < 1e-12);

    assert!(matches!(
        CartesianCoord::new(1.2, 0.0, 0.0),
        Err(AdmSpecError::CartesianOutOfRange { axis: "X", .. })
    ));
    assert!(matches!(
        CartesianCoord::new(f64::NAN, 0.0, 0.0),
        Err(AdmSpecError::NonFiniteNumber { field: "x" })
    ));
    assert!(matches!(
        SphericalCoord::new(190.0, 0.0, 1.0),
        Err(AdmSpecError::SphericalOutOfRange {
            field: "azimuth_deg",
            ..
        })
    ));
    assert!(matches!(
        SphericalCoord::new(0.0, -95.0, 1.0),
        Err(AdmSpecError::SphericalOutOfRange {
            field: "elevation_deg",
            ..
        })
    ));
    assert!(matches!(
        SphericalCoord::new(0.0, 0.0, 1.5),
        Err(AdmSpecError::SphericalOutOfRange {
            field: "distance",
            ..
        })
    ));

    assert_eq!(
        SphericalMappingMode::AdmCubeNormalized.label_zh(),
        "ADM 立方体全区间无损双射"
    );
    assert_eq!(
        SphericalMappingMode::UnitSphere.label_zh(),
        "欧氏单位球面映射"
    );
    assert_eq!(CoordinateSystem::Cartesian.label_zh(), "笛卡尔坐标系");
    assert_eq!(CoordinateSystem::Polar.label_zh(), "球面极坐标系");

    Ok(())
}

#[test]
fn test_spherical_shortest_arc_interpolation_across_back_seam() -> Result<(), String> {
    let transform = AdmCoordinateTransform::new(SphericalMappingMode::AdmCubeNormalized);
    let from = SphericalCoord::new(170.0, 10.0, 1.0).map_err(|e| e.to_string())?;
    let to = SphericalCoord::new(-170.0, 30.0, 0.6).map_err(|e| e.to_string())?;
    let mid = transform
        .interpolate_spherical(from, to, 0.5)
        .map_err(|e| e.to_string())?;
    assert!((mid.azimuth_deg.abs() - 180.0).abs() < 1e-9);
    assert!((mid.elevation_deg - 20.0).abs() < 1e-9);
    assert!((mid.distance - 0.8).abs() < 1e-9);
    Ok(())
}

#[test]
fn test_7_1_2_bed_and_118_dynamic_object_bus_budget_quota() -> Result<(), String> {
    assert_eq!(total_bus_channels(), 128);
    assert_eq!(bed_7_1_2_channel_count(), 10);
    assert_eq!(max_dynamic_objects_for_7_1_2(), 118);

    let mut budget = AtmosBusBudget::new_default_7_1_2().map_err(|e| e.to_string())?;
    assert_eq!(budget.bed_channel_count(), 10);
    assert_eq!(budget.dynamic_object_quota(), 118);
    assert_eq!(budget.remaining_object_quota(), 118);
    assert_eq!(budget.free_slots().len(), 118);
    assert_eq!(budget.free_slots()[0], 11);

    for idx in 1..=118u32 {
        let slot = budget
            .allocate_object(
                idx,
                format!("对象-{}", idx),
                (idx % 10) as u8,
                BinauralRenderMode::Mid,
                false,
                Some(1),
            )
            .map_err(|e| e.to_string())?;
        assert_eq!(slot, (idx + 10) as u16);
    }

    assert_eq!(budget.used_channel_count(), 128);
    assert_eq!(budget.remaining_object_quota(), 0);
    assert!(budget.free_slots().is_empty());

    let overflow =
        budget.allocate_object(119, "超额对象", 9, BinauralRenderMode::Near, false, None);
    assert!(matches!(
        overflow,
        Err(AdmSpecError::DynamicObjectQuotaExceeded {
            active: 119,
            quota: 118
        })
    ));

    let Some(reclaimed) = budget.reclaim_lowest_importance_object(5) else {
        return Err("应成功回收低重要度对象".to_string());
    };
    assert_eq!(reclaimed.importance, 0);
    assert_eq!(budget.remaining_object_quota(), 1);

    let new_slot = budget
        .allocate_object(119, "高优对象", 9, BinauralRenderMode::Far, true, None)
        .map_err(|e| e.to_string())?;
    assert_eq!(new_slot, reclaimed.bus_channel_slot);
    budget.validate().map_err(|e| e.to_string())?;
    Ok(())
}

#[test]
fn test_bed_slot_conflict_and_lfe_binaural_contract() -> Result<(), String> {
    let mut budget = AtmosBusBudget::new_default_7_1_2().map_err(|e| e.to_string())?;

    let conflict_bed = BedAllocation::standard_7_1_2(2, "冲突床", 5).map_err(|e| e.to_string())?;
    let res = budget.add_bed(conflict_bed);
    assert!(matches!(
        res,
        Err(AdmSpecError::ChannelSlotConflict { slot: 5, .. })
    ));

    let second_bed =
        BedAllocation::standard_7_1_2(2, "副 7.1.2 床", 11).map_err(|e| e.to_string())?;
    budget.add_bed(second_bed).map_err(|e| e.to_string())?;
    assert_eq!(budget.bed_channel_count(), 20);
    assert_eq!(budget.dynamic_object_quota(), 108);

    let removed = budget.remove_bed(2).map_err(|e| e.to_string())?;
    assert_eq!(removed.bed_id, 2);
    assert_eq!(budget.dynamic_object_quota(), 118);

    let bad_lfe = BedChannelAssignment {
        speaker: BedSpeakerLabel::Lfe,
        bus_channel_slot: 4,
        binaural_mode: BinauralRenderMode::Near,
        gain_db: 0.0,
    };
    assert!(matches!(
        bad_lfe.validate(),
        Err(AdmSpecError::LfeBinauralModeForbidden {
            mode: BinauralRenderMode::Near,
            ..
        })
    ));

    let mut binaural_cfg = BinauralDownmixConfig::default_7_1_2();
    assert!(matches!(
        binaural_cfg.set_bed_mode(BedSpeakerLabel::Lfe, BinauralRenderMode::Mid),
        Err(AdmSpecError::LfeBinauralModeForbidden { .. })
    ));
    binaural_cfg
        .set_bed_mode(BedSpeakerLabel::LeftTopFront, BinauralRenderMode::Far)
        .map_err(|e| e.to_string())?;
    binaural_cfg.validate().map_err(|e| e.to_string())?;

    for mode in [
        BinauralRenderMode::Off,
        BinauralRenderMode::Near,
        BinauralRenderMode::Mid,
        BinauralRenderMode::Far,
    ] {
        let profile = mode.distance_profile();
        assert_eq!(profile.mode, mode);
        assert!(!mode.label_zh().is_empty());
        assert!(!mode.adm_tag().is_empty());
        if mode == BinauralRenderMode::Off {
            assert!(!profile.hrtf_enabled);
        } else {
            assert!(profile.hrtf_enabled);
            assert!(profile.virtual_distance_m > 0.0);
        }
    }

    for layout in [
        BedLayout::Stereo2_0,
        BedLayout::Surround5_1,
        BedLayout::Surround7_1,
        BedLayout::Atmos7_1_2,
        BedLayout::Atmos7_1_4,
    ] {
        assert_eq!(
            layout.required_speakers().len(),
            usize::from(layout.channel_count())
        );
        for sp in layout.required_speakers() {
            sp.nominal_cartesian()
                .validate()
                .map_err(|e| e.to_string())?;
        }
    }

    Ok(())
}

#[test]
fn test_size_divergence_and_channel_lock_specs() -> Result<(), String> {
    let size_a = ObjectSizeSpec::point_source();
    assert!(size_a.is_point_source());
    let size_b = ObjectSizeSpec::new(0.6, 0.4, 0.2, 0.8).map_err(|e| e.to_string())?;
    assert!(!size_b.is_point_source());
    assert!(size_b.effective_spread_ratio() > 0.4);
    let size_mid = size_a.lerp(size_b, 0.5);
    assert!((size_mid.width - 0.3).abs() < 1e-9);
    assert!((size_mid.diffuse - 0.4).abs() < 1e-9);

    let div = ObjectDivergenceSpec::new(0.5, 45.0, 0.4).map_err(|e| e.to_string())?;
    let triad = div
        .compute_diverged_triad(CartesianCoord::new(0.0, 1.0, 0.0).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let total_energy = triad[0].energy_weight + triad[1].energy_weight + triad[2].energy_weight;
    assert!((total_energy - 1.0).abs() < 1e-9);
    assert!((triad[1].position.x - (-0.4)).abs() < 1e-9);
    assert!((triad[2].position.x - 0.4).abs() < 1e-9);

    let lock = ChannelLockSpec::enabled_with_max_distance(Some(0.25)).map_err(|e| e.to_string())?;
    assert!(lock.should_snap(0.20));
    assert!(!lock.should_snap(0.30));
    assert!(!ChannelLockSpec::disabled().should_snap(0.0));
    assert!(matches!(
        ChannelLockSpec::enabled_with_max_distance(Some(3.0)),
        Err(AdmSpecError::InvalidChannelLockDistance { .. })
    ));

    Ok(())
}

#[test]
fn test_adm_block_format_segmented_interpolation_and_jump_position() -> Result<(), String> {
    let mode = SphericalMappingMode::AdmCubeNormalized;
    let b0 = AdmAudioBlockFormat::from_cartesian(
        "AB_0001_00000001",
        0,
        1_000_000_000,
        CartesianCoord::new(-1.0, 1.0, 0.0).map_err(|e| e.to_string())?,
        mode,
    )
    .map_err(|e| e.to_string())?;

    let mut b1 = AdmAudioBlockFormat::from_cartesian(
        "AB_0001_00000002",
        1_000_000_000,
        1_000_000_000,
        CartesianCoord::new(1.0, 1.0, 0.0).map_err(|e| e.to_string())?,
        mode,
    )
    .map_err(|e| e.to_string())?;
    b1.gain_db = -6.0;

    let mut b2 = AdmAudioBlockFormat::from_cartesian(
        "AB_0001_00000003",
        2_000_000_000,
        1_000_000_000,
        CartesianCoord::new(0.0, -1.0, 1.0).map_err(|e| e.to_string())?,
        mode,
    )
    .map_err(|e| e.to_string())?;
    b2.jump_position = AdmJumpPosition::ramped_jump(200_000_000);

    let mut b3 = AdmAudioBlockFormat::from_cartesian(
        "AB_0001_00000004",
        3_000_000_000,
        1_000_000_000,
        CartesianCoord::new(-0.5, 0.5, -0.5).map_err(|e| e.to_string())?,
        mode,
    )
    .map_err(|e| e.to_string())?;
    b3.jump_position = AdmJumpPosition::instant_jump();

    let trajectory = AdmObjectTrajectory::new(1, vec![b0, b1, b2, b3]);
    let policy = TrajectoryValidationPolicy::strict_default();
    let audit = trajectory.validate(&policy).map_err(|e| e.to_string())?;
    assert_eq!(audit.block_count, 4);
    assert_eq!(audit.jump_block_count, 2);
    assert_eq!(audit.total_duration_ns, 4_000_000_000);

    let s_mid = trajectory
        .evaluate_at(1_500_000_000, mode)
        .map_err(|e| e.to_string())?;
    assert!(s_mid.cartesian.x.abs() < 1e-9);
    assert!((s_mid.gain_db - (-3.0)).abs() < 1e-9);
    assert!(!s_mid.is_jump_transition);

    let s_jump_mid = trajectory
        .evaluate_at(2_100_000_000, mode)
        .map_err(|e| e.to_string())?;
    assert!(s_jump_mid.is_jump_transition);
    assert!((s_jump_mid.interpolation_progress - 0.5).abs() < 1e-9);
    assert!((s_jump_mid.cartesian.x - 0.5).abs() < 1e-9);
    assert!((s_jump_mid.cartesian.y - 0.0).abs() < 1e-9);
    assert!((s_jump_mid.cartesian.z - 0.5).abs() < 1e-9);

    let s_jump_hold = trajectory
        .evaluate_at(2_500_000_000, mode)
        .map_err(|e| e.to_string())?;
    assert!((s_jump_hold.interpolation_progress - 1.0).abs() < 1e-9);
    assert!((s_jump_hold.cartesian.y - (-1.0)).abs() < 1e-9);

    let s_instant = trajectory
        .evaluate_at(3_000_000_000, mode)
        .map_err(|e| e.to_string())?;
    assert!(s_instant.is_jump_transition);
    assert!((s_instant.cartesian.x - (-0.5)).abs() < 1e-9);

    Ok(())
}

#[test]
fn test_trajectory_validation_rejects_overlap_gap_and_invalid_jump() -> Result<(), String> {
    let mode = SphericalMappingMode::AdmCubeNormalized;
    let policy = TrajectoryValidationPolicy::strict_default();

    let b0 =
        AdmAudioBlockFormat::from_cartesian("B0", 0, 1_000_000_000, CartesianCoord::origin(), mode)
            .map_err(|e| e.to_string())?;

    let b_overlap = AdmAudioBlockFormat::from_cartesian(
        "B1",
        500_000_000,
        1_000_000_000,
        CartesianCoord::origin(),
        mode,
    )
    .map_err(|e| e.to_string())?;
    let overlap_traj = AdmObjectTrajectory::new(10, vec![b0.clone(), b_overlap]);
    assert!(matches!(
        overlap_traj.validate(&policy),
        Err(AdmSpecError::BlockTimeOverlap { .. })
    ));

    let b_gap = AdmAudioBlockFormat::from_cartesian(
        "B2",
        1_500_000_000,
        1_000_000_000,
        CartesianCoord::origin(),
        mode,
    )
    .map_err(|e| e.to_string())?;
    let gap_traj = AdmObjectTrajectory::new(10, vec![b0.clone(), b_gap]);
    assert!(matches!(
        gap_traj.validate(&policy),
        Err(AdmSpecError::BlockTimeGapForbidden { .. })
    ));

    let mut b_bad_jump = AdmAudioBlockFormat::from_cartesian(
        "B3",
        1_000_000_000,
        500_000_000,
        CartesianCoord::origin(),
        mode,
    )
    .map_err(|e| e.to_string())?;
    b_bad_jump.jump_position = AdmJumpPosition::ramped_jump(600_000_000);
    let bad_jump_traj = AdmObjectTrajectory::new(10, vec![b0.clone(), b_bad_jump]);
    assert!(matches!(
        bad_jump_traj.validate(&policy),
        Err(AdmSpecError::JumpInterpolationExceedsDuration { .. })
    ));

    let b_polar = AdmAudioBlockFormat::from_spherical(
        "B4",
        1_000_000_000,
        500_000_000,
        SphericalCoord::new(30.0, 15.0, 0.8).map_err(|e| e.to_string())?,
        mode,
    )
    .map_err(|e| e.to_string())?;
    let mixed_traj = AdmObjectTrajectory::new(10, vec![b0, b_polar]);
    assert!(matches!(
        mixed_traj.validate(&policy),
        Err(AdmSpecError::MixedCoordinateSystemForbidden { .. })
    ));

    Ok(())
}

#[test]
fn test_session_spec_end_to_end_audit_and_deterministic_fingerprint() -> Result<(), String> {
    let mut session =
        AtmosAdmSessionSpec::new_standard_7_1_2("电影混音母带-W97", 48_000, 5_000_000_000)
            .map_err(|e| e.to_string())?;

    let mode = session.policy.mapping_mode;
    let obj1_blocks = vec![
        AdmAudioBlockFormat::from_spherical(
            "OBJ1_B0",
            0,
            2_500_000_000,
            SphericalCoord::new(45.0, 10.0, 0.9).map_err(|e| e.to_string())?,
            mode,
        )
        .map_err(|e| e.to_string())?,
        AdmAudioBlockFormat::from_spherical(
            "OBJ1_B1",
            2_500_000_000,
            2_500_000_000,
            SphericalCoord::new(-45.0, 30.0, 0.9).map_err(|e| e.to_string())?,
            mode,
        )
        .map_err(|e| e.to_string())?,
    ];

    let slot1 = session
        .register_object_with_trajectory(
            101,
            "直升机飞越",
            9,
            BinauralRenderMode::Far,
            false,
            Some(1),
            obj1_blocks,
        )
        .map_err(|e| e.to_string())?;
    assert_eq!(slot1, 11);

    let scene = session
        .evaluate_scene_at(3_750_000_000)
        .map_err(|e| e.to_string())?;
    let Some(state_101) = scene.get(&101) else {
        return Err("场景求值缺少对象 101".to_string());
    };
    assert!(state_101.spherical.azimuth_deg.abs() < 1e-9);
    assert!((state_101.spherical.elevation_deg - 20.0).abs() < 1e-9);

    let report_a = session.audit().map_err(|e| e.to_string())?;
    let report_b = session.audit().map_err(|e| e.to_string())?;
    assert_eq!(report_a.fingerprint, report_b.fingerprint);
    assert_eq!(report_a.bus_report.bed_channels_used, 10);
    assert_eq!(report_a.bus_report.active_objects, 1);
    assert_eq!(report_a.bus_report.remaining_object_slots, 117);
    assert!(report_a.summary_zh().contains("电影混音母带-W97"));

    for diag in &report_a.diagnostics {
        assert!(!diag.severity.label_zh().is_empty());
        assert!(!diag.code.is_empty());
        assert!(!diag.message_zh.is_empty());
    }

    assert!(session.bus_budget.slot_owners().contains_key(&11));
    assert!(session.bus_budget.beds().contains_key(&1));

    session
        .binaural_config
        .set_object_mode(101, BinauralRenderMode::Near);
    assert!(matches!(
        session.audit(),
        Err(AdmSpecError::BinauralModeMismatch { object_id: 101, .. })
    ));

    Ok(())
}
