use super::{
    SpeakerKind, SpeakerNode, VbapErrorCode, VbapLayoutConfig, VbapMode, Vec3, build_vbap_mesh,
    compute_vbap_gains, normalize_non_negative_gains,
};

fn build_stereo_pair() -> Vec<SpeakerNode> {
    let left = SpeakerNode::from_angles(1, "L", -30.0, 0.0, SpeakerKind::Real);
    let right = SpeakerNode::from_angles(2, "R", 30.0, 0.0, SpeakerKind::Real);
    match (left, right) {
        (Ok(l), Ok(r)) => vec![l, r],
        _ => Vec::new(),
    }
}

fn build_quad_ring() -> Vec<SpeakerNode> {
    let defs = [
        (1, "FL", -45.0),
        (2, "FR", 45.0),
        (3, "RR", 135.0),
        (4, "RL", -135.0),
    ];
    let mut out = Vec::new();
    for (id, name, az) in defs {
        if let Ok(s) = SpeakerNode::from_angles(id, name, az, 0.0, SpeakerKind::Real) {
            out.push(s);
        }
    }
    out
}

fn build_514_dome() -> Vec<SpeakerNode> {
    let defs = [
        (1, "L", -30.0, 0.0),
        (2, "R", 30.0, 0.0),
        (3, "C", 0.0, 0.0),
        (4, "LS", -110.0, 0.0),
        (5, "RS", 110.0, 0.0),
        (6, "TFL", -45.0, 45.0),
        (7, "TFR", 45.0, 45.0),
        (8, "TRL", -135.0, 45.0),
        (9, "TRR", 135.0, 45.0),
    ];
    let mut out = Vec::new();
    for (id, name, az, el) in defs {
        if let Ok(s) = SpeakerNode::from_angles(id, name, az, el, SpeakerKind::Real) {
            out.push(s);
        }
    }
    out
}

fn build_octahedron_3d() -> Vec<SpeakerNode> {
    let defs = [
        (1, "F", 0.0, 0.0),
        (2, "R", 90.0, 0.0),
        (3, "B", 180.0, 0.0),
        (4, "L", -90.0, 0.0),
        (5, "Z", 0.0, 90.0),
        (6, "N", 0.0, -90.0),
    ];
    let mut out = Vec::new();
    for (id, name, az, el) in defs {
        if let Ok(s) = SpeakerNode::from_angles(id, name, az, el, SpeakerKind::Real) {
            out.push(s);
        }
    }
    out
}

#[test]
fn two_d_stereo_completes_virtual_rear_speakers() {
    let speakers = build_stereo_pair();
    assert_eq!(speakers.len(), 2);
    let config = VbapLayoutConfig {
        mode: VbapMode::TwoD,
        enable_virtual_completion: true,
        virtual_gap_threshold_deg: 140.0,
        ..VbapLayoutConfig::default()
    };
    let mesh = match build_vbap_mesh(&speakers, &config) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "构建二维网格失败: {e}");
            return;
        }
    };
    assert_eq!(mesh.real_speaker_count, 2);
    assert!(mesh.virtual_speaker_count >= 1);
    assert_eq!(mesh.pairs.len(), mesh.speakers.len());
    let report = mesh.coverage_report();
    assert!(report.max_angular_gap_deg <= 140.1);
}

#[test]
fn two_d_quad_front_center_constant_power() {
    let speakers = build_quad_ring();
    let config = VbapLayoutConfig {
        mode: VbapMode::TwoD,
        enable_virtual_completion: false,
        constant_power_normalize: true,
        ..VbapLayoutConfig::default()
    };
    let mesh = match build_vbap_mesh(&speakers, &config) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "构建四声道二维网格失败: {e}");
            return;
        }
    };
    let dir = Vec3::new(0.0, 1.0, 0.0);
    let result = match compute_vbap_gains(&mesh, dir, &config) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "计算二维增益失败: {e}");
            return;
        }
    };
    assert!((result.energy_norm - 1.0).abs() < 1e-9);
    assert!(!result.used_virtual_speaker);
    assert_eq!(result.active_speaker_gains.len(), 2);
    assert!((result.active_speaker_gains[0] - result.active_speaker_gains[1]).abs() < 1e-9);
    let target_gain = 1.0 / 2.0_f64.sqrt();
    assert!((result.active_speaker_gains[0] - target_gain).abs() < 1e-9);
}

#[test]
fn three_d_octahedron_no_virtual_needed() {
    let speakers = build_octahedron_3d();
    let config = VbapLayoutConfig {
        mode: VbapMode::ThreeD,
        enable_virtual_completion: true,
        ..VbapLayoutConfig::default()
    };
    let mesh = match build_vbap_mesh(&speakers, &config) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "构建八面体网格失败: {e}");
            return;
        }
    };
    assert_eq!(mesh.real_speaker_count, 6);
    assert_eq!(mesh.virtual_speaker_count, 0);
    assert_eq!(mesh.triplets.len(), 8);
    let report = mesh.coverage_report();
    assert!(report.has_zenith_coverage);
    assert!(report.has_nadir_coverage);
}

#[test]
fn three_d_octahedron_on_speaker_direction() {
    let speakers = build_octahedron_3d();
    let config = VbapLayoutConfig::default();
    let mesh = match build_vbap_mesh(&speakers, &config) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "构建八面体网格失败: {e}");
            return;
        }
    };
    let dir = Vec3::new(0.0, 0.0, 1.0);
    let result = match compute_vbap_gains(&mesh, dir, &config) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "计算天顶增益失败: {e}");
            return;
        }
    };
    assert!((result.energy_norm - 1.0).abs() < 1e-9);
    assert_eq!(result.all_gains.len(), 1);
    let z_gain = match result.all_gains.get(&5) {
        Some(v) => *v,
        None => 0.0,
    };
    assert!((z_gain - 1.0).abs() < 1e-9);
}

#[test]
fn three_d_514_completes_nadir_and_folds_virtual_gains() {
    let speakers = build_514_dome();
    let config = VbapLayoutConfig {
        mode: VbapMode::ThreeD,
        enable_virtual_completion: true,
        virtual_elevation_threshold_deg: 45.0,
        ..VbapLayoutConfig::default()
    };
    let mesh = match build_vbap_mesh(&speakers, &config) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "构建 5.1.4 网格失败: {e}");
            return;
        }
    };
    assert_eq!(mesh.real_speaker_count, 9);
    assert_eq!(mesh.virtual_speaker_count, 1);
    let low_dir = match Vec3::from_azimuth_elevation_deg(0.0, -60.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构造方向失败: {e}");
            return;
        }
    };
    let result = match compute_vbap_gains(&mesh, low_dir, &config) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "计算下方方向增益失败: {e}");
            return;
        }
    };
    assert!(result.used_virtual_speaker);
    assert!((result.energy_norm - 1.0).abs() < 1e-9);
    let real_energy = result
        .folded_real_gains
        .values()
        .map(|g| g * g)
        .sum::<f64>()
        .sqrt();
    assert!((real_energy - 1.0).abs() < 1e-9);
    for &id in result.folded_real_gains.keys() {
        assert!(id <= 9);
    }
}

#[test]
fn normalize_rejects_negative_gain_and_clamps_epsilon() {
    let err = normalize_non_negative_gains(&[0.5, -0.1, 0.5], 1e-6, true);
    assert!(matches!(
        err,
        Err(ref e) if e.code == VbapErrorCode::NoValidPairOrTriplet
    ));
    let ok = match normalize_non_negative_gains(&[0.6, -1e-9, 0.8], 1e-6, true) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "应容忍微小负误差并归零: {e}");
            return;
        }
    };
    assert_eq!(ok.0[1], 0.0);
    assert!((ok.1 - 1.0).abs() < 1e-9);
    assert!((ok.0[0] - 0.6).abs() < 1e-9);
    assert!((ok.0[2] - 0.8).abs() < 1e-9);
}

#[test]
fn duplicate_and_coincident_speakers_fail_with_chinese_errors() {
    let dup = vec![
        SpeakerNode::from_angles(7, "A", -30.0, 0.0, SpeakerKind::Real),
        SpeakerNode::from_angles(7, "B", 30.0, 0.0, SpeakerKind::Real),
    ];
    let mut dup_ok = Vec::new();
    for s in dup {
        if let Ok(node) = s {
            dup_ok.push(node);
        }
    }
    let res = build_vbap_mesh(&dup_ok, &VbapLayoutConfig::default());
    assert!(matches!(
        res,
        Err(ref e) if e.code == VbapErrorCode::DuplicateSpeakerId && e.message.contains("重复")
    ));

    let close_a = SpeakerNode::from_angles(1, "A", 10.0, 0.0, SpeakerKind::Real);
    let close_b = SpeakerNode::from_angles(2, "B", 10.2, 0.0, SpeakerKind::Real);
    if let (Ok(a), Ok(b)) = (close_a, close_b) {
        let res2 = build_vbap_mesh(&[a, b], &VbapLayoutConfig::default());
        assert!(matches!(
            res2,
            Err(ref e) if e.code == VbapErrorCode::CoincidentSpeakers && e.message.contains("夹角")
        ));
    }
}

#[test]
fn two_d_amplitude_normalization_mode() {
    let speakers = build_quad_ring();
    let config = VbapLayoutConfig {
        mode: VbapMode::TwoD,
        enable_virtual_completion: false,
        constant_power_normalize: false,
        ..VbapLayoutConfig::default()
    };
    let mesh = match build_vbap_mesh(&speakers, &config) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "构建网格失败: {e}");
            return;
        }
    };
    let dir = Vec3::new(0.0, 1.0, 0.0);
    let result = match compute_vbap_gains(&mesh, dir, &config) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "计算增益失败: {e}");
            return;
        }
    };
    assert!((result.amplitude_sum - 1.0).abs() < 1e-9);
    assert!((result.active_speaker_gains[0] - 0.5).abs() < 1e-9);
    assert!((result.active_speaker_gains[1] - 0.5).abs() < 1e-9);
}
