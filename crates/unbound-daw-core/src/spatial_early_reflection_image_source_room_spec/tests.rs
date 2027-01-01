use super::{
    AirMediumSpec, BandTriple, ImageReflectionTap, ImageSourceIndex, ImageSourceRoomConfig,
    ImageSourceRoomError, RoomDimensionsMeters, RoomWallAbsorptionSpec, Vec3Meters, WallFace,
    build_early_reflection_room_report, compute_image_source_position, trace_wall_sequence,
    validate_room_config,
};

fn assert_approx(actual: f64, target: f64, tol: f64, label: &str) {
    let diff = (actual - target).abs();
    assert!(
        diff <= tol,
        "{} 偏差超限：实际={:.6}，预期={:.6}，误差={:.6}，容差={:.6}",
        label,
        actual,
        target,
        diff,
        tol
    );
}

#[test]
fn validates_room_geometry_and_boundary_errors_in_chinese() {
    let mut cfg = ImageSourceRoomConfig::studio_control_room_preset();
    cfg.dimensions.length_x_m = 0.2;
    let err = validate_room_config(&cfg);
    assert!(matches!(
        err,
        Err(ImageSourceRoomError::InvalidRoomDimension { axis: "X", .. })
    ));
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("房间尺寸非法"));
    }

    let mut cfg = ImageSourceRoomConfig::studio_control_room_preset();
    cfg.min_wall_margin_m = 1.6;
    let err = validate_room_config(&cfg);
    assert!(matches!(
        err,
        Err(ImageSourceRoomError::InvalidWallMargin { .. })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("最小墙距安全边距非法"));
    }

    let mut cfg = ImageSourceRoomConfig::studio_control_room_preset();
    cfg.source_m.x_m = 0.1;
    let err = validate_room_config(&cfg);
    assert!(matches!(
        err,
        Err(ImageSourceRoomError::PointOutsideRoom {
            role: "声源",
            axis: "X",
            ..
        })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("坐标超出房间安全边界"));
    }

    let mut cfg = ImageSourceRoomConfig::studio_control_room_preset();
    cfg.listener_m = Vec3Meters::new(cfg.source_m.x_m + 0.01, cfg.source_m.y_m, cfg.source_m.z_m);
    let err = validate_room_config(&cfg);
    assert!(matches!(
        err,
        Err(ImageSourceRoomError::SourceListenerCoincident { .. })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("声源与听者距离过近"));
    }
}

#[test]
fn validates_acoustic_and_filter_parameters() {
    let mut cfg = ImageSourceRoomConfig::studio_control_room_preset();
    cfg.air.temperature_c = 120.0;
    assert!(matches!(
        validate_room_config(&cfg),
        Err(ImageSourceRoomError::InvalidTemperature { .. })
    ));

    let mut cfg = ImageSourceRoomConfig::studio_control_room_preset();
    cfg.air.relative_humidity_pct = -5.0;
    assert!(matches!(
        validate_room_config(&cfg),
        Err(ImageSourceRoomError::InvalidHumidity { .. })
    ));

    let mut cfg = ImageSourceRoomConfig::studio_control_room_preset();
    cfg.sample_rate_hz = 4000.0;
    assert!(matches!(
        validate_room_config(&cfg),
        Err(ImageSourceRoomError::InvalidSampleRate { .. })
    ));

    let mut cfg = ImageSourceRoomConfig::studio_control_room_preset();
    cfg.max_order = 7;
    assert!(matches!(
        validate_room_config(&cfg),
        Err(ImageSourceRoomError::InvalidMaxOrder {
            max_order: 7,
            limit: 6
        })
    ));

    let mut cfg = ImageSourceRoomConfig::studio_control_room_preset();
    cfg.walls.ceiling_pos_z.high_4000hz = 1.2;
    assert!(matches!(
        validate_room_config(&cfg),
        Err(ImageSourceRoomError::InvalidAbsorptionCoefficient {
            wall: WallFace::CeilingPosZ,
            ..
        })
    ));

    let mut cfg = ImageSourceRoomConfig::studio_control_room_preset();
    cfg.merge_threshold_ms = -0.1;
    assert!(matches!(
        validate_room_config(&cfg),
        Err(ImageSourceRoomError::InvalidMergeThreshold { .. })
    ));

    let mut cfg = ImageSourceRoomConfig::studio_control_room_preset();
    cfg.max_early_delay_ms = 0.0;
    assert!(matches!(
        validate_room_config(&cfg),
        Err(ImageSourceRoomError::InvalidMaxEarlyDelay { .. })
    ));

    let mut cfg = ImageSourceRoomConfig::studio_control_room_preset();
    cfg.min_gain_linear = 1.0;
    assert!(matches!(
        validate_room_config(&cfg),
        Err(ImageSourceRoomError::InvalidMinGainLinear { .. })
    ));

    let mut cfg = ImageSourceRoomConfig::studio_control_room_preset();
    cfg.air.override_absorption_db_per_m = Some(BandTriple::new(0.01, -0.02, 0.03));
    assert!(matches!(
        validate_room_config(&cfg),
        Err(ImageSourceRoomError::InvalidAirAbsorption { .. })
    ));
}

#[test]
fn computes_exact_image_source_coordinates_and_wall_sequences() {
    let dims = RoomDimensionsMeters::new(6.0, 5.0, 3.0);
    let source = Vec3Meters::new(2.0, 3.0, 1.0);
    let listener = Vec3Meters::new(3.0, 2.0, 1.5);

    let west = compute_image_source_position(dims, source, ImageSourceIndex::new(-1, 0, 0));
    assert_approx(west.x_m, -2.0, 1e-9, "左墙一阶镜像X");
    assert_approx(west.y_m, 3.0, 1e-9, "左墙一阶镜像Y");
    assert_approx(west.z_m, 1.0, 1e-9, "左墙一阶镜像Z");
    assert_eq!(
        trace_wall_sequence(dims, listener, west, ImageSourceIndex::new(-1, 0, 0)),
        vec![WallFace::WestNegX]
    );

    let east = compute_image_source_position(dims, source, ImageSourceIndex::new(1, 0, 0));
    assert_approx(east.x_m, 10.0, 1e-9, "右墙一阶镜像X");
    assert_eq!(
        trace_wall_sequence(dims, listener, east, ImageSourceIndex::new(1, 0, 0)),
        vec![WallFace::EastPosX]
    );

    let double_pos_x = compute_image_source_position(dims, source, ImageSourceIndex::new(2, 0, 0));
    assert_approx(double_pos_x.x_m, 14.0, 1e-9, "X轴正二阶镜像X");
    assert_eq!(
        trace_wall_sequence(dims, listener, double_pos_x, ImageSourceIndex::new(2, 0, 0)),
        vec![WallFace::WestNegX, WallFace::EastPosX]
    );

    let double_neg_x = compute_image_source_position(dims, source, ImageSourceIndex::new(-2, 0, 0));
    assert_approx(double_neg_x.x_m, -10.0, 1e-9, "X轴负二阶镜像X");
    assert_eq!(
        trace_wall_sequence(
            dims,
            listener,
            double_neg_x,
            ImageSourceIndex::new(-2, 0, 0)
        ),
        vec![WallFace::EastPosX, WallFace::WestNegX]
    );

    let mixed = compute_image_source_position(dims, source, ImageSourceIndex::new(-1, 1, -1));
    let seq = trace_wall_sequence(dims, listener, mixed, ImageSourceIndex::new(-1, 1, -1));
    assert_eq!(seq.len(), 3);
    assert!(seq.contains(&WallFace::WestNegX));
    assert!(seq.contains(&WallFace::NorthPosY));
    assert!(seq.contains(&WallFace::FloorNegZ));
}

#[test]
fn enumerates_target_image_counts_per_order() {
    let mut cfg = ImageSourceRoomConfig::studio_control_room_preset();
    cfg.max_early_delay_ms = 500.0;
    cfg.min_gain_linear = 0.0;

    cfg.max_order = 1;
    let r1 = build_early_reflection_room_report(&cfg);
    assert!(r1.is_ok());
    if let Ok(report) = r1 {
        assert_eq!(report.enumerated_image_count, 6);
        assert_eq!(report.reflections.len(), 6);
        assert_eq!(report.order_counts.get(&1).copied(), Some(6));
    }

    cfg.max_order = 2;
    let r2 = build_early_reflection_room_report(&cfg);
    assert!(r2.is_ok());
    if let Ok(report) = r2 {
        assert_eq!(report.enumerated_image_count, 24);
        assert_eq!(report.reflections.len(), 24);
        assert_eq!(report.order_counts.get(&1).copied(), Some(6));
        assert_eq!(report.order_counts.get(&2).copied(), Some(18));
    }

    cfg.max_order = 3;
    let r3 = build_early_reflection_room_report(&cfg);
    assert!(r3.is_ok());
    if let Ok(report) = r3 {
        assert_eq!(report.enumerated_image_count, 62);
        assert_eq!(report.order_counts.get(&3).copied(), Some(38));
    }
}

#[test]
fn speed_of_sound_and_air_absorption_respond_to_temperature_and_humidity() {
    let cold = AirMediumSpec {
        temperature_c: 0.0,
        relative_humidity_pct: 50.0,
        override_absorption_db_per_m: None,
    };
    let warm = AirMediumSpec {
        temperature_c: 20.0,
        relative_humidity_pct: 50.0,
        override_absorption_db_per_m: None,
    };
    assert_approx(cold.speed_of_sound_mps(), 331.3, 1e-6, "零摄氏度声速");
    assert_approx(warm.speed_of_sound_mps(), 343.21, 0.05, "二十摄氏度声速");
    assert!(warm.speed_of_sound_mps() > cold.speed_of_sound_mps());

    let dry = AirMediumSpec {
        temperature_c: 20.0,
        relative_humidity_pct: 15.0,
        override_absorption_db_per_m: None,
    };
    let humid = AirMediumSpec {
        temperature_c: 20.0,
        relative_humidity_pct: 80.0,
        override_absorption_db_per_m: None,
    };
    let dry_db = dry.effective_absorption_db_per_m();
    let humid_db = humid.effective_absorption_db_per_m();
    assert!(dry_db.high_4000hz > dry_db.mid_1000hz);
    assert!(dry_db.mid_1000hz > dry_db.low_250hz);
    assert!(dry_db.high_4000hz > humid_db.high_4000hz);
}

#[test]
fn reflection_gains_follow_wall_absorption_and_distance_attenuation() {
    let mut cfg = ImageSourceRoomConfig::studio_control_room_preset();
    cfg.max_order = 1;
    cfg.walls = RoomWallAbsorptionSpec::uniform(BandTriple::new(0.10, 0.50, 0.90));
    cfg.air.override_absorption_db_per_m = Some(BandTriple::new(0.0, 0.01, 0.05));

    let res = build_early_reflection_room_report(&cfg);
    assert!(res.is_ok());
    if let Ok(report) = res {
        for tap in &report.reflections {
            assert!(tap.distance_m > report.direct_path.distance_m);
            assert!(tap.total_gain.low_250hz > tap.total_gain.mid_1000hz);
            assert!(tap.total_gain.mid_1000hz > tap.total_gain.high_4000hz);
            assert!(tap.broadband_gain < report.direct_path.broadband_gain);
            assert_approx(
                tap.wall_reflection_gain.low_250hz,
                0.90_f64.sqrt(),
                1e-9,
                "低频墙面反射压力增益",
            );
            assert_approx(
                tap.wall_reflection_gain.high_4000hz,
                0.10_f64.sqrt(),
                1e-9,
                "高频墙面反射压力增益",
            );
        }
    }
}

#[test]
fn symmetric_room_merges_equal_delay_reflections_and_computes_itdg() {
    let cfg = ImageSourceRoomConfig {
        dimensions: RoomDimensionsMeters::new(6.0, 6.0, 6.0),
        source_m: Vec3Meters::new(3.0, 4.0, 3.0),
        listener_m: Vec3Meters::new(3.0, 2.0, 3.0),
        min_wall_margin_m: 0.25,
        air: AirMediumSpec::standard_room(),
        sample_rate_hz: 48000.0,
        max_order: 1,
        walls: RoomWallAbsorptionSpec::uniform(BandTriple::new(0.2, 0.3, 0.4)),
        merge_threshold_ms: 0.05,
        max_early_delay_ms: 100.0,
        min_gain_linear: 0.0001,
    };

    let res = build_early_reflection_room_report(&cfg);
    assert!(res.is_ok());
    if let Ok(report) = res {
        assert_approx(
            report.direct_path.distance_m,
            2.0,
            1e-9,
            "对称房间直达声距离",
        );
        assert_approx(
            report.direct_path.azimuth_deg,
            0.0,
            1e-9,
            "直达声正前方方位角",
        );
        assert_approx(
            report.direct_path.elevation_deg,
            0.0,
            1e-9,
            "直达声水平俯仰角",
        );

        assert_eq!(report.reflections.len(), 6);
        let first_two: Vec<&ImageReflectionTap> = report.reflections.iter().take(2).collect();
        assert_approx(first_two[0].distance_m, 6.0, 1e-9, "前后墙首反射距离");
        assert_approx(first_two[1].distance_m, 6.0, 1e-9, "前后墙次反射距离");

        let target_itdg_ms = (6.0 - 2.0) / report.speed_of_sound_mps * 1000.0;
        assert!(report.itdg_ms.is_some());
        if let Some(itdg_ms) = report.itdg_ms {
            assert_approx(itdg_ms, target_itdg_ms, 1e-6, "ITDG 毫秒");
        }
        if let Some(itdg_samples) = report.itdg_samples {
            assert_approx(
                itdg_samples,
                target_itdg_ms / 1000.0 * 48000.0,
                1e-3,
                "ITDG 采样点",
            );
        }

        assert_eq!(report.clusters.len(), 2);
        assert_eq!(report.clusters[0].member_count, 2);
        assert_eq!(report.clusters[1].member_count, 4);
    }
}

#[test]
fn fingerprint_is_deterministic_and_diagnostic_summary_is_chinese() {
    let cfg = ImageSourceRoomConfig::studio_control_room_preset();
    let r1 = build_early_reflection_room_report(&cfg);
    let r2 = build_early_reflection_room_report(&cfg);
    assert!(r1.is_ok() && r2.is_ok());

    if let (Ok(rep1), Ok(rep2)) = (r1, r2) {
        assert_eq!(rep1.fingerprint_fnv1a64, rep2.fingerprint_fnv1a64);
        assert_eq!(rep1.diagnostic_summary_zh, rep2.diagnostic_summary_zh);
        assert!(
            rep1.diagnostic_summary_zh
                .contains("三维镜像声源房间规范摘要")
        );
        assert!(rep1.diagnostic_summary_zh.contains("初始时间延迟间隙"));
        assert!(rep1.diagnostic_summary_zh.contains("确定性指纹 0x"));

        for pair in rep1.reflections.windows(2) {
            assert!(pair[0].delay_s <= pair[1].delay_s);
        }

        let mut modified = cfg;
        modified.air.temperature_c = 25.0;
        let r3 = build_early_reflection_room_report(&modified);
        assert!(r3.is_ok());
        if let Ok(rep3) = r3 {
            assert_ne!(rep1.fingerprint_fnv1a64, rep3.fingerprint_fnv1a64);
        }
    }
}
