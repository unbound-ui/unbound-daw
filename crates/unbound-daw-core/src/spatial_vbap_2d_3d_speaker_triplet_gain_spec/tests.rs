use super::{
    MdapSpreadConfig, SpeakerRole, SpeakerSpec, SphericalDirection, VbapConfig, VbapDimension,
    VbapError, VbapSpeakerArray, VirtualSpeakerGainPolicy, energy_deviation_db,
    normalize_equal_power_l2, total_power_l2_sq,
};
use std::collections::BTreeMap;

fn assert_near(actual: f64, target: f64, tol: f64) {
    assert!(
        (actual - target).abs() <= tol,
        "数值偏差超限：实际 {:.9}，目标 {:.9}，容差 {:.9}",
        actual,
        target,
        tol
    );
}

fn make_2d_surround_5_0() -> Vec<SpeakerSpec> {
    let specs = [(1, 0.0), (2, 30.0), (3, 110.0), (4, -110.0), (5, -30.0)];
    let mut out = Vec::new();
    for (id, az) in specs {
        match SpeakerSpec::physical_2d(id, az) {
            Ok(s) => out.push(s),
            Err(e) => assert!(false, "构造二维扬声器失败：{}", e),
        }
    }
    out
}

fn make_3d_octahedron() -> Vec<SpeakerSpec> {
    let specs = [
        (1, 0.0, 0.0),
        (2, 90.0, 0.0),
        (3, 180.0, 0.0),
        (4, -90.0, 0.0),
        (5, 0.0, 90.0),
        (6, 0.0, -90.0),
    ];
    let mut out = Vec::new();
    for (id, az, el) in specs {
        match SpeakerSpec::physical(id, az, el) {
            Ok(s) => out.push(s),
            Err(e) => assert!(false, "构造八面体扬声器失败：{}", e),
        }
    }
    out
}

fn make_3d_7_1_4_layout() -> Vec<SpeakerSpec> {
    let specs = [
        (1, 0.0, 0.0),
        (2, 30.0, 0.0),
        (3, -30.0, 0.0),
        (4, 90.0, 0.0),
        (5, -90.0, 0.0),
        (6, 135.0, 0.0),
        (7, -135.0, 0.0),
        (8, 45.0, 45.0),
        (9, -45.0, 45.0),
        (10, 135.0, 45.0),
        (11, -135.0, 45.0),
    ];
    let mut out = Vec::new();
    for (id, az, el) in specs {
        match SpeakerSpec::physical(id, az, el) {
            Ok(s) => out.push(s),
            Err(e) => assert!(false, "构造 7.1.4 扬声器失败：{}", e),
        }
    }
    out
}

#[test]
fn test_2d_surround_pair_triangulation_and_exact_speaker_alignment() {
    let array = match VbapSpeakerArray::build(make_2d_surround_5_0(), VbapConfig::default_2d()) {
        Ok(a) => a,
        Err(e) => {
            assert!(false, "构建二维 5.0 阵列失败：{}", e);
            return;
        }
    };

    assert_eq!(array.report().dimension, VbapDimension::TwoD);
    assert_eq!(array.pairs_2d().len(), 5);

    let dir = match SphericalDirection::horizontal(30.0) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "构造方向失败：{}", e);
            return;
        }
    };
    let sol = match array.solve_gains(dir) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "二维增益求解失败：{}", e);
            return;
        }
    };

    assert_near(sol.total_power_l2_sq, 1.0, 1e-12);
    let g2 = match sol.speaker_gains.get(&2) {
        Some(v) => *v,
        None => 0.0,
    };
    assert_near(g2, 1.0, 1e-9);
    assert_eq!(sol.active_speaker_ids, vec![2]);
}

#[test]
fn test_2d_midpoint_equal_power_constant_energy_sweep() {
    let array = match VbapSpeakerArray::build(make_2d_surround_5_0(), VbapConfig::default_2d()) {
        Ok(a) => a,
        Err(e) => {
            assert!(false, "构建二维 5.0 阵列失败：{}", e);
            return;
        }
    };

    let mid = match SphericalDirection::horizontal(15.0) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "构造中点方向失败：{}", e);
            return;
        }
    };
    let mid_sol = match array.solve_gains(mid) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "中点增益求解失败：{}", e);
            return;
        }
    };
    let g1 = match mid_sol.speaker_gains.get(&1) {
        Some(v) => *v,
        None => 0.0,
    };
    let g2 = match mid_sol.speaker_gains.get(&2) {
        Some(v) => *v,
        None => 0.0,
    };
    let half_power = 0.5_f64.sqrt();
    assert_near(g1, half_power, 1e-9);
    assert_near(g2, half_power, 1e-9);
    assert_near(mid_sol.total_power_l2_sq, 1.0, 1e-12);

    let mut az = -180;
    while az < 180 {
        let d = match SphericalDirection::horizontal(az as f64) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "扫描方向非法：{}", e);
                return;
            }
        };
        let sol = match array.solve_gains(d) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "方位角 {}° 求解失败：{}", az, e);
                return;
            }
        };
        assert_near(sol.total_power_l2_sq, 1.0, 1e-11);
        for g in sol.speaker_gains.values() {
            assert!(*g >= 0.0, "二维增益出现负值：{}", g);
        }
        az += 5;
    }
}

#[test]
fn test_2d_open_stereo_arc_coverage_and_gap_rejection() {
    let stereo = match (
        SpeakerSpec::physical_2d(1, 30.0),
        SpeakerSpec::physical_2d(2, -30.0),
    ) {
        (Ok(l), Ok(r)) => vec![l, r],
        _ => {
            assert!(false, "构造立体声扬声器失败");
            return;
        }
    };

    let strict_res = VbapSpeakerArray::build(stereo.clone(), VbapConfig::default_2d());
    assert!(matches!(
        strict_res,
        Err(VbapError::InsufficientSpeakers { .. })
    ));

    let mut open_cfg = VbapConfig::default_2d();
    open_cfg.allow_open_2d_arc = true;
    let array = match VbapSpeakerArray::build(stereo, open_cfg) {
        Ok(a) => a,
        Err(e) => {
            assert!(false, "构建开放立体声弧失败：{}", e);
            return;
        }
    };
    assert_eq!(array.pairs_2d().len(), 1);

    let front = match SphericalDirection::horizontal(0.0) {
        Ok(d) => d,
        Err(_) => return,
    };
    let sol = match array.solve_gains(front) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "正前方立体声求解失败：{}", e);
            return;
        }
    };
    assert_near(sol.total_power_l2_sq, 1.0, 1e-12);
    assert_eq!(sol.active_speaker_ids, vec![1, 2]);

    let rear = match SphericalDirection::horizontal(180.0) {
        Ok(d) => d,
        Err(_) => return,
    };
    assert!(matches!(
        array.solve_gains(rear),
        Err(VbapError::DirectionOutsideCoverage { .. })
    ));
}

#[test]
fn test_3d_octahedron_triangulation_and_full_sphere_equal_power() {
    let mut cfg = VbapConfig::default_3d();
    cfg.auto_add_virtual_zenith = false;
    cfg.auto_add_virtual_nadir = false;

    let array = match VbapSpeakerArray::build(make_3d_octahedron(), cfg) {
        Ok(a) => a,
        Err(e) => {
            assert!(false, "构建三维八面体阵列失败：{}", e);
            return;
        }
    };

    assert_eq!(array.triplets_3d().len(), 8);
    assert!(array.report().virtual_audit.hull_closed);
    assert!(!array.report().virtual_audit.added_virtual_zenith);
    assert!(!array.report().virtual_audit.added_virtual_nadir);
    assert!(array.report().rejected_coplanar_count > 0);

    let octant_center = match SphericalDirection::new(45.0, 35.26438968) {
        Ok(d) => d,
        Err(_) => return,
    };
    let sol = match array.solve_gains(octant_center) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "卦限中心求解失败：{}", e);
            return;
        }
    };
    assert_near(sol.total_power_l2_sq, 1.0, 1e-12);
    assert_eq!(sol.active_speaker_ids.len(), 3);
    let target_gain = (1.0_f64 / 3.0).sqrt();
    for id in &sol.active_speaker_ids {
        let g = match sol.speaker_gains.get(id) {
            Some(v) => *v,
            None => 0.0,
        };
        assert_near(g, target_gain, 1e-5);
    }

    let elevations = [-75.0, -45.0, -15.0, 0.0, 15.0, 45.0, 75.0];
    for el in elevations {
        let mut az = -180;
        while az < 180 {
            let dir = match SphericalDirection::new(az as f64, el) {
                Ok(d) => d,
                Err(_) => return,
            };
            let s = match array.solve_gains(dir) {
                Ok(v) => v,
                Err(e) => {
                    assert!(false, "球面扫描 ({}, {}) 失败：{}", az, el, e);
                    return;
                }
            };
            assert_near(s.total_power_l2_sq, 1.0, 1e-11);
            for g in s.speaker_gains.values() {
                assert!(*g >= 0.0, "三维增益出现负值：{}", g);
            }
            az += 30;
        }
    }
}

#[test]
fn test_3d_cube_coplanar_quad_fan_triangulation() {
    let el = (1.0_f64 / 3.0_f64.sqrt()).asin().to_degrees();
    let specs = [
        (1, 45.0, el),
        (2, 135.0, el),
        (3, -135.0, el),
        (4, -45.0, el),
        (5, 45.0, -el),
        (6, 135.0, -el),
        (7, -135.0, -el),
        (8, -45.0, -el),
    ];
    let mut speakers = Vec::new();
    for (id, az, elev) in specs {
        if let Ok(s) = SpeakerSpec::physical(id, az, elev) {
            speakers.push(s);
        }
    }

    let mut cfg = VbapConfig::default_3d();
    cfg.auto_add_virtual_zenith = false;
    cfg.auto_add_virtual_nadir = false;
    let array = match VbapSpeakerArray::build(speakers, cfg) {
        Ok(a) => a,
        Err(e) => {
            assert!(false, "构建正方体阵列失败：{}", e);
            return;
        }
    };

    assert_eq!(array.triplets_3d().len(), 12);
    assert!(array.report().virtual_audit.hull_closed);

    let face_center = match SphericalDirection::new(0.0, 0.0) {
        Ok(d) => d,
        Err(_) => return,
    };
    let sol = match array.solve_gains(face_center) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "正方体面心求解失败：{}", e);
            return;
        }
    };
    assert_near(sol.total_power_l2_sq, 1.0, 1e-12);
}

#[test]
fn test_3d_7_1_4_virtual_zenith_and_nadir_completion_and_pole_fallback() {
    let array = match VbapSpeakerArray::build(make_3d_7_1_4_layout(), VbapConfig::default_3d()) {
        Ok(a) => a,
        Err(e) => {
            assert!(false, "构建 7.1.4 阵列失败：{}", e);
            return;
        }
    };

    let audit = &array.report().virtual_audit;
    assert!(audit.added_virtual_zenith);
    assert!(audit.added_virtual_nadir);
    assert!(audit.hull_closed);
    assert_eq!(array.report().physical_speaker_count, 11);
    assert_eq!(array.report().total_speaker_count, 13);

    let zenith_dir = match SphericalDirection::new(0.0, 90.0) {
        Ok(d) => d,
        Err(_) => return,
    };
    let sol = match array.solve_gains(zenith_dir) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "天顶极点求解失败：{}", e);
            return;
        }
    };
    assert!(sol.used_virtual_speaker_fallback);
    assert_near(sol.total_power_l2_sq, 1.0, 1e-12);
    assert_eq!(sol.active_speaker_ids, vec![8, 9, 10, 11]);
    for id in &sol.active_speaker_ids {
        let role = match array.speakers().get(id) {
            Some(s) => s.role,
            None => SpeakerRole::VirtualZenith,
        };
        assert_eq!(role, SpeakerRole::Physical);
    }

    let mut redist_cfg = VbapConfig::default_3d();
    redist_cfg.virtual_gain_policy = VirtualSpeakerGainPolicy::RedistributeToActivePhysical;
    let redist_array = match VbapSpeakerArray::build(make_3d_7_1_4_layout(), redist_cfg) {
        Ok(a) => a,
        Err(e) => {
            assert!(false, "构建重分配策略 7.1.4 阵列失败：{}", e);
            return;
        }
    };
    let high_dir = match SphericalDirection::new(45.0, 70.0) {
        Ok(d) => d,
        Err(_) => return,
    };
    let high_sol = match redist_array.solve_gains(high_dir) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "高仰角重分配求解失败：{}", e);
            return;
        }
    };
    assert_near(high_sol.total_power_l2_sq, 1.0, 1e-12);
    assert!(high_sol.used_virtual_speaker_fallback);
}

#[test]
fn test_3d_coplanar_horizontal_array_rejected_without_virtual_poles() {
    let mut cfg = VbapConfig::default_3d();
    cfg.auto_add_virtual_zenith = false;
    cfg.auto_add_virtual_nadir = false;

    let res = VbapSpeakerArray::build(make_2d_surround_5_0(), cfg);
    assert!(matches!(res, Err(VbapError::NoValidTriangulation { .. })));
    if let Err(err) = res {
        let msg = err.to_string();
        assert!(msg.contains("共面") || msg.contains("奇异"));
    }
}

#[test]
fn test_mdap_spread_2d_and_3d_energy_preservation_and_widening() {
    let array_3d = match VbapSpeakerArray::build(make_3d_7_1_4_layout(), VbapConfig::default_3d()) {
        Ok(a) => a,
        Err(e) => {
            assert!(false, "构建 7.1.4 阵列失败：{}", e);
            return;
        }
    };

    let center = match SphericalDirection::new(0.0, 0.0) {
        Ok(d) => d,
        Err(_) => return,
    };

    let zero_cfg = match MdapSpreadConfig::new(0.0) {
        Ok(c) => c,
        Err(_) => return,
    };
    let zero_res = match array_3d.solve_mdap_spread(center, &zero_cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "零扩散 MDAP 求解失败：{}", e);
            return;
        }
    };
    assert_eq!(zero_res.virtual_source_count, 1);
    assert_eq!(zero_res.active_physical_speaker_count, 1);
    assert_near(zero_res.total_power_l2_sq, 1.0, 1e-12);
    assert_near(zero_res.energy_deviation_db, 0.0, 1e-9);

    let wide_cfg = match MdapSpreadConfig::new(90.0) {
        Ok(c) => c,
        Err(_) => return,
    };
    let wide_res = match array_3d.solve_mdap_spread(center, &wide_cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "宽扩散 MDAP 求解失败：{}", e);
            return;
        }
    };
    assert!(wide_res.virtual_source_count > 1);
    assert!(wide_res.active_physical_speaker_count > zero_res.active_physical_speaker_count);
    assert_near(wide_res.total_power_l2_sq, 1.0, 1e-12);
    assert_near(wide_res.energy_deviation_db, 0.0, 1e-9);

    let array_2d = match VbapSpeakerArray::build(make_2d_surround_5_0(), VbapConfig::default_2d()) {
        Ok(a) => a,
        Err(_) => return,
    };
    let wide_2d = match array_2d.solve_mdap_spread(center, &wide_cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "二维 MDAP 求解失败：{}", e);
            return;
        }
    };
    assert_near(wide_2d.total_power_l2_sq, 1.0, 1e-12);
    assert!(wide_2d.active_physical_speaker_count >= 3);
}

#[test]
fn test_validation_errors_and_chinese_diagnostics() {
    let dup_id = vec![
        match SpeakerSpec::physical_2d(1, 0.0) {
            Ok(s) => s,
            Err(_) => return,
        },
        match SpeakerSpec::physical_2d(1, 120.0) {
            Ok(s) => s,
            Err(_) => return,
        },
        match SpeakerSpec::physical_2d(2, -120.0) {
            Ok(s) => s,
            Err(_) => return,
        },
    ];
    let err_dup = VbapSpeakerArray::build(dup_id, VbapConfig::default_2d());
    assert!(matches!(err_dup, Err(VbapError::DuplicateSpeakerId { .. })));

    let near_dir = vec![
        match SpeakerSpec::physical_2d(1, 0.0) {
            Ok(s) => s,
            Err(_) => return,
        },
        match SpeakerSpec::physical_2d(2, 0.2) {
            Ok(s) => s,
            Err(_) => return,
        },
        match SpeakerSpec::physical_2d(3, 180.0) {
            Ok(s) => s,
            Err(_) => return,
        },
    ];
    let err_near = VbapSpeakerArray::build(near_dir, VbapConfig::default_2d());
    assert!(matches!(
        err_near,
        Err(VbapError::DuplicateSpeakerDirection { .. })
    ));

    assert!(matches!(
        SphericalDirection::new(0.0, 95.0),
        Err(VbapError::InvalidDirection { .. })
    ));
    assert!(matches!(
        MdapSpreadConfig::new(200.0),
        Err(VbapError::InvalidSpreadConfig { .. })
    ));

    let mut zero_map = BTreeMap::new();
    zero_map.insert(1, 0.0);
    zero_map.insert(2, 0.0);
    assert!(matches!(
        normalize_equal_power_l2(&mut zero_map),
        Err(VbapError::ZeroEnergyGainVector)
    ));
    assert_near(total_power_l2_sq(&zero_map), 0.0, 1e-12);
    assert!(energy_deviation_db(&zero_map).is_infinite());
}
