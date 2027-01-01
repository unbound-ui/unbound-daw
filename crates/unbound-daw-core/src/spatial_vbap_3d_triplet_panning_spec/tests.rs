use super::{
    FallbackApplied, FallbackRoutingPolicy, MdapConfig, PowerNormMode, RoutingMode, SphericalCoord,
    Vbap3dEngine, VbapError, VbapLayoutConfig, Vec3, build_cube_layout, build_dome_7_1_4_layout,
    build_fibonacci_sphere_probes, build_octahedron_layout,
};
use std::f64::consts::PI;

#[test]
fn spherical_coordinate_conversion_and_validation() {
    let front = SphericalCoord::new(0.0, 0.0);
    assert!(front.is_ok());
    if let Ok(coord) = front {
        let v = coord.to_unit_vector();
        assert!((v.x - 1.0).abs() < 1e-12);
        assert!(v.y.abs() < 1e-12);
        assert!(v.z.abs() < 1e-12);
    }

    let left = SphericalCoord::new(90.0, 0.0);
    assert!(left.is_ok());
    if let Ok(coord) = left {
        let v = coord.to_unit_vector();
        assert!(v.x.abs() < 1e-12);
        assert!((v.y - 1.0).abs() < 1e-12);
        assert!(v.z.abs() < 1e-12);
    }

    let wrapped = SphericalCoord::new(270.0, 30.0);
    assert!(wrapped.is_ok());
    if let Ok(coord) = wrapped {
        assert!((coord.azimuth_deg + 90.0).abs() < 1e-12);
        assert!((coord.elevation_deg - 30.0).abs() < 1e-12);
        let back = coord.to_unit_vector().to_spherical();
        assert!(back.is_ok());
        if let Ok(roundtrip) = back {
            assert!((roundtrip.azimuth_deg + 90.0).abs() < 1e-9);
            assert!((roundtrip.elevation_deg - 30.0).abs() < 1e-9);
        }
    }

    let bad_el = SphericalCoord::new(0.0, 95.0);
    assert!(matches!(bad_el, Err(VbapError::ElevationOutOfRange { .. })));
    if let Err(err) = bad_el {
        assert!(err.to_string().contains("仰角超出有效范围"));
    }

    let bad_nan = SphericalCoord::new(f64::NAN, 0.0);
    assert!(matches!(
        bad_nan,
        Err(VbapError::NonFiniteCoordinate { .. })
    ));
    if let Err(err) = bad_nan {
        assert!(err.to_string().contains("非有限浮点数"));
    }
}

#[test]
fn speaker_registration_enforces_min_angular_separation_and_uniqueness() {
    let config = VbapLayoutConfig {
        min_angular_separation_deg: 10.0,
        ..VbapLayoutConfig::default()
    };
    let engine_res = Vbap3dEngine::new(config);
    assert!(engine_res.is_ok());
    let Ok(mut engine) = engine_res else {
        return;
    };

    let c0 = SphericalCoord::new(0.0, 0.0);
    let c_close = SphericalCoord::new(4.0, 2.0);
    let c_far = SphericalCoord::new(30.0, 0.0);
    assert!(c0.is_ok() && c_close.is_ok() && c_far.is_ok());
    let (Ok(c0), Ok(c_close), Ok(c_far)) = (c0, c_close, c_far) else {
        return;
    };

    assert!(engine.register_speaker(1, "中置", c0, false).is_ok());

    let empty_label = engine.register_speaker(2, "   ", c_far, false);
    assert!(matches!(
        empty_label,
        Err(VbapError::EmptySpeakerLabel { speaker_id: 2 })
    ));

    let dup_id = engine.register_speaker(1, "重复", c_far, false);
    assert!(matches!(
        dup_id,
        Err(VbapError::DuplicateSpeakerId { speaker_id: 1 })
    ));

    let too_close = engine.register_speaker(2, "过近扬声器", c_close, false);
    assert!(matches!(
        too_close,
        Err(VbapError::AngularSeparationViolation {
            new_speaker_id: 2,
            existing_speaker_id: 1,
            ..
        })
    ));
    if let Err(err) = too_close {
        assert!(err.to_string().contains("低于最小角距阈值"));
    }

    assert!(engine.register_speaker(2, "前左", c_far, false).is_ok());
    assert_eq!(engine.speakers().len(), 2);
}

#[test]
fn coplanar_and_ill_conditioned_triplets_are_rejected() {
    let config = VbapLayoutConfig {
        min_angular_separation_deg: 2.0,
        min_det_threshold: 1e-3,
        max_condition_number: 25.0,
        ..VbapLayoutConfig::default()
    };
    let Ok(mut engine) = Vbap3dEngine::new(config) else {
        assert!(false, "初始化引擎失败");
        return;
    };

    let coords = [
        (1_u32, "水平前", 0.0, 0.0),
        (2_u32, "水平左", 60.0, 0.0),
        (3_u32, "水平后", 120.0, 0.0),
        (4_u32, "微抬高", 60.0, 2.5),
        (5_u32, "近邻前", 4.0, 0.0),
    ];
    for (id, label, az, el) in coords {
        let Ok(c) = SphericalCoord::new(az, el) else {
            assert!(false, "构造球面坐标失败");
            return;
        };
        assert!(engine.register_speaker(id, label, c, false).is_ok());
    }

    let coplanar = engine.register_triplet(1, [1, 2, 3]);
    assert!(matches!(
        coplanar,
        Err(VbapError::DegenerateTripletDeterminant { triplet_id: 1, .. })
    ));
    if let Err(err) = coplanar {
        assert!(err.to_string().contains("共面退化"));
    }

    let ill_cond = engine.register_triplet(2, [1, 5, 4]);
    assert!(matches!(
        ill_cond,
        Err(VbapError::IllConditionedTripletMatrix { triplet_id: 2, .. })
            | Err(VbapError::DegenerateTripletDeterminant { triplet_id: 2, .. })
    ));

    let same_spk = engine.register_triplet(3, [1, 1, 2]);
    assert!(matches!(
        same_spk,
        Err(VbapError::NonDistinctTripletSpeakers { .. })
    ));

    let unknown_spk = engine.register_triplet(4, [1, 2, 999]);
    assert!(matches!(
        unknown_spk,
        Err(VbapError::UnknownSpeakerId { speaker_id: 999 })
    ));
}

#[test]
fn octahedron_hull_covers_full_sphere_with_exact_vbap_gains() {
    let Ok(engine) = build_octahedron_layout(VbapLayoutConfig::default()) else {
        assert!(false, "构建八面体布局失败");
        return;
    };

    assert_eq!(engine.speakers().len(), 6);
    assert_eq!(engine.triplets().len(), 8);

    let total_solid_angle: f64 = engine.triplets().values().map(|t| t.solid_angle_sr).sum();
    assert!((total_solid_angle - 4.0 * PI).abs() < 1e-9);

    for entry in engine.triplets().values() {
        assert!((entry.determinant.abs() - 1.0).abs() < 1e-12);
        assert!((entry.condition_number - 1.0).abs() < 1e-12);
        assert!(entry.identity_residual < 1e-12);
    }

    let Ok(diag) = Vec3::new(1.0, 1.0, 1.0) else {
        assert!(false, "构造向量失败");
        return;
    };
    let Ok(res) = engine.solve_direction(diag) else {
        assert!(false, "求解八面体对角方向失败");
        return;
    };

    assert!(matches!(
        res.routing_mode,
        RoutingMode::DirectTriplet { .. }
    ));
    assert_eq!(res.gains.len(), 3);
    let target_gain = 1.0 / 3.0_f64.sqrt();
    for g in res.gains.values() {
        assert!((*g - target_gain).abs() < 1e-12);
    }
    assert!((res.power_sum - 1.0).abs() < 1e-12);
    assert!(res.angular_error_deg < 1e-9);

    let Ok(on_speaker) = SphericalCoord::new(0.0, 90.0) else {
        assert!(false, "构造天顶坐标失败");
        return;
    };
    let Ok(zenith_res) = engine.solve_spherical(on_speaker) else {
        assert!(false, "求解天顶方向失败");
        return;
    };
    assert_eq!(zenith_res.gains.len(), 1);
    assert!(
        (match zenith_res.gains.get(&5) {
            Some(v) => *v,
            None => 0.0,
        } - 1.0)
            .abs()
            < 1e-12
    );
    assert!(zenith_res.angular_error_deg < 1e-9);
}

#[test]
fn cube_hull_triangulates_coplanar_faces_without_overlap() {
    let Ok(engine) = build_cube_layout(VbapLayoutConfig::default()) else {
        assert!(false, "构建正方体布局失败");
        return;
    };

    assert_eq!(engine.speakers().len(), 8);
    assert_eq!(engine.triplets().len(), 12);

    let total_solid_angle: f64 = engine.triplets().values().map(|t| t.solid_angle_sr).sum();
    assert!((total_solid_angle - 4.0 * PI).abs() < 1e-7);

    let Ok(probes) = build_fibonacci_sphere_probes(128) else {
        assert!(false, "构建斐波那契球面探针失败");
        return;
    };
    let Ok(report) = engine.audit_directions(&probes) else {
        assert!(false, "执行球面审计失败");
        return;
    };

    assert_eq!(report.total_probes, 128);
    assert_eq!(report.direct_triplet_hits, 128);
    assert_eq!(report.fallback_hits, 0);
    assert_eq!(report.muted_hits, 0);
    assert!(report.max_power_norm_error < 1e-12);
    assert!(report.direct_max_angular_error_deg < 1e-7);
    assert!(report.passed);
}

#[test]
fn mdap_spread_distributes_energy_across_surrounding_speakers() {
    let Ok(engine) = build_octahedron_layout(VbapLayoutConfig::default()) else {
        assert!(false, "构建八面体布局失败");
        return;
    };
    let Ok(front) = Vec3::new(1.0, 0.0, 0.0) else {
        assert!(false, "构造正前向量失败");
        return;
    };

    let Ok(point_res) = engine.solve_direction(front) else {
        assert!(false, "点声源求解失败");
        return;
    };
    assert_eq!(point_res.gains.len(), 1);

    let mdap_cfg = MdapConfig {
        spread_radius_deg: 35.0,
        virtual_source_count: 8,
        include_center: true,
    };
    let Ok(spread_res) = engine.solve_mdap(front, mdap_cfg) else {
        assert!(false, "MDAP 扩散求解失败");
        return;
    };

    assert!(matches!(
        spread_res.routing_mode,
        RoutingMode::MdapSpread {
            virtual_source_count: 9,
            ..
        }
    ));
    assert!(spread_res.gains.len() >= 5);
    assert!((spread_res.power_sum - 1.0).abs() < 1e-12);
    assert!(spread_res.angular_error_deg < 1e-6);

    let bad_mdap = engine.solve_mdap(
        front,
        MdapConfig {
            spread_radius_deg: 120.0,
            virtual_source_count: 8,
            include_center: false,
        },
    );
    assert!(matches!(
        bad_mdap,
        Err(VbapError::InvalidMdapParameter { .. })
    ));
}

#[test]
fn dome_7_1_4_gap_region_triggers_configured_fallback_policies() {
    let Ok(below_dir) = SphericalCoord::new(0.0, -60.0) else {
        assert!(false, "构造下方坐标失败");
        return;
    };

    let policies = [
        FallbackRoutingPolicy::NearestSpeaker,
        FallbackRoutingPolicy::NearestTripletProjection,
        FallbackRoutingPolicy::WeightedKNearest { k: 3 },
        FallbackRoutingPolicy::Mute,
    ];

    for policy in policies {
        let cfg = VbapLayoutConfig {
            fallback_policy: policy,
            ..VbapLayoutConfig::default()
        };
        let Ok(engine) = build_dome_7_1_4_layout(cfg, false) else {
            assert!(false, "构建 7.1.4 穹顶布局失败");
            return;
        };
        let Ok(res) = engine.solve_spherical(below_dir) else {
            assert!(false, "求解缺口区域方向失败");
            return;
        };

        match policy {
            FallbackRoutingPolicy::NearestSpeaker => {
                assert!(matches!(
                    res.routing_mode,
                    RoutingMode::Fallback(FallbackApplied::NearestSpeaker { speaker_id: 2 })
                ));
                assert!((res.power_sum - 1.0).abs() < 1e-12);
            }
            FallbackRoutingPolicy::NearestTripletProjection => {
                assert!(matches!(
                    res.routing_mode,
                    RoutingMode::Fallback(FallbackApplied::NearestTripletProjection { .. })
                        | RoutingMode::Fallback(FallbackApplied::NearestSpeaker { .. })
                ));
                assert!((res.power_sum - 1.0).abs() < 1e-12);
            }
            FallbackRoutingPolicy::WeightedKNearest { k: 3 } => {
                assert!(matches!(
                    res.routing_mode,
                    RoutingMode::Fallback(FallbackApplied::WeightedKNearest { active_speakers: 3 })
                ));
                assert_eq!(res.gains.len(), 3);
                assert!((res.power_sum - 1.0).abs() < 1e-12);
            }
            FallbackRoutingPolicy::Mute => {
                assert!(matches!(
                    res.routing_mode,
                    RoutingMode::Fallback(FallbackApplied::Muted)
                ));
                assert!(res.gains.is_empty());
                assert!((res.power_sum).abs() < 1e-12);
            }
            FallbackRoutingPolicy::WeightedKNearest { .. } => {}
        }
    }

    let Ok(closed_dome) = build_dome_7_1_4_layout(VbapLayoutConfig::default(), true) else {
        assert!(false, "构建带虚拟天底的 7.1.4 布局失败");
        return;
    };
    let Ok(nadir_res) = closed_dome.solve_spherical(below_dir) else {
        assert!(false, "求解虚拟天底闭环方向失败");
        return;
    };
    assert!(!nadir_res.gains.contains_key(&99));
    assert!((nadir_res.power_sum - 1.0).abs() < 1e-12);
}

#[test]
fn constant_amplitude_mode_and_config_validation() {
    let bad_cfg = VbapLayoutConfig {
        max_condition_number: 0.5,
        ..VbapLayoutConfig::default()
    };
    assert!(matches!(
        Vbap3dEngine::new(bad_cfg),
        Err(VbapError::InvalidConfigParameter {
            field: "max_condition_number",
            ..
        })
    ));

    let amp_cfg = VbapLayoutConfig {
        power_norm_mode: PowerNormMode::ConstantAmplitude,
        ..VbapLayoutConfig::default()
    };
    let Ok(engine) = build_octahedron_layout(amp_cfg) else {
        assert!(false, "构建等幅八面体布局失败");
        return;
    };
    let Ok(diag) = Vec3::new(1.0, 1.0, 1.0) else {
        assert!(false, "构造向量失败");
        return;
    };
    let Ok(res) = engine.solve_direction(diag) else {
        assert!(false, "等幅模式求解失败");
        return;
    };
    assert!((res.amplitude_sum - 1.0).abs() < 1e-12);
    assert!(res.angular_error_deg < 1e-9);
}

#[test]
fn deterministic_audit_report_detects_gap_probes_and_repeats_identically() {
    let Ok(engine) = build_dome_7_1_4_layout(VbapLayoutConfig::default(), false) else {
        assert!(false, "构建 7.1.4 布局失败");
        return;
    };
    let Ok(probes) = build_fibonacci_sphere_probes(64) else {
        assert!(false, "构建探针集失败");
        return;
    };
    let Ok(report_a) = engine.audit_directions(&probes) else {
        assert!(false, "第一次审计失败");
        return;
    };
    let Ok(report_b) = engine.audit_directions(&probes) else {
        assert!(false, "第二次审计失败");
        return;
    };

    assert_eq!(report_a, report_b);
    assert!(report_a.direct_triplet_hits > 0);
    assert!(report_a.fallback_hits > 0);
    assert_eq!(
        report_a.direct_triplet_hits + report_a.fallback_hits,
        report_a.total_probes
    );
    assert!(report_a.max_matrix_identity_residual < 1e-12);
    assert!(report_a.passed);
}
