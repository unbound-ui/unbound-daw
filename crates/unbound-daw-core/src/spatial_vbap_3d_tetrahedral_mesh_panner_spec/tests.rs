use super::*;

#[test]
fn octahedron_hull_invariants_are_exact() {
    let layout = SpeakerLayout::preset_octahedron_6().ok().into_iter().next();
    assert!(layout.is_some());
    let Some(layout) = layout else { return };
    let mesh = TetrahedralMesh::build(&layout, &MeshBuildConfig::default());
    assert!(mesh.is_ok());
    let Ok(mesh) = mesh else { return };
    let audit = mesh.audit_invariants();
    assert_eq!(audit.vertex_count, 6);
    assert_eq!(audit.edge_count, 12);
    assert_eq!(audit.face_count, 8);
    assert_eq!(audit.euler_characteristic, 2);
    assert!(audit.is_watertight);
    assert!(audit.origin_inside);
    assert!((audit.total_solid_angle_sr - 4.0 * PI).abs() < 1.0e-5);
    assert!(mesh.checksum_fnv1a != 0);
}

#[test]
fn cube_and_icosahedron_meshes_are_closed_and_watertight() {
    let Ok(cube) = SpeakerLayout::preset_cube_8() else {
        assert!(false);
        return;
    };
    let Ok(cube_mesh) = TetrahedralMesh::build(&cube, &MeshBuildConfig::default()) else {
        assert!(false);
        return;
    };
    let cube_audit = cube_mesh.audit_invariants();
    assert_eq!(cube_audit.vertex_count, 8);
    assert_eq!(cube_audit.face_count, 12);
    assert_eq!(cube_audit.euler_characteristic, 2);
    assert!(cube_audit.is_watertight);
    assert!((cube_audit.total_solid_angle_sr - 4.0 * PI).abs() < 1.0e-4);

    let Ok(ico) = SpeakerLayout::preset_icosahedron_12() else {
        assert!(false);
        return;
    };
    let Ok(ico_mesh) = TetrahedralMesh::build(&ico, &MeshBuildConfig::default()) else {
        assert!(false);
        return;
    };
    let ico_audit = ico_mesh.audit_invariants();
    assert_eq!(ico_audit.vertex_count, 12);
    assert_eq!(ico_audit.face_count, 20);
    assert_eq!(ico_audit.euler_characteristic, 2);
    assert!(ico_audit.is_watertight);
    assert!((ico_audit.total_solid_angle_sr - 4.0 * PI).abs() < 1.0e-4);
}

#[test]
fn speaker_direction_hits_single_speaker_with_unit_power() {
    let Ok(layout) = SpeakerLayout::preset_7_1_4_closed_dome() else {
        assert!(false);
        return;
    };
    let Ok(panner) = Vbap3dPanner::from_layout(
        &layout,
        &MeshBuildConfig::default(),
        PannerConfig::default(),
    ) else {
        assert!(false);
        return;
    };
    for node in layout.active_directional_speakers() {
        let Ok(req) = PanRequest::from_direction(node.unit_dir) else {
            assert!(false);
            return;
        };
        let Ok(res) = panner.pan(&req) else {
            assert!(false);
            return;
        };
        assert!(!res.used_fallback);
        assert_eq!(res.active_speaker_count, 1);
        let gain = res.gains.get(&node.id).copied().unwrap_or(0.0);
        assert!((gain - 1.0).abs() < 1.0e-5);
        assert!(res.metrics.energy_error_db.abs() < 1.0e-4);
        assert!(res.metrics.velocity_angle_error_deg < 1.0e-3);
    }
}

#[test]
fn interior_direction_reconstructs_exact_velocity_vector() {
    let Ok(layout) = SpeakerLayout::preset_icosahedron_12() else {
        assert!(false);
        return;
    };
    let Ok(panner) = Vbap3dPanner::from_layout(
        &layout,
        &MeshBuildConfig::default(),
        PannerConfig::default(),
    ) else {
        assert!(false);
        return;
    };
    let dirs = [
        (0.0, 0.0),
        (37.0, 22.0),
        (-125.0, 48.0),
        (160.0, -33.0),
        (-45.0, -70.0),
    ];
    for (az, el) in dirs {
        let Ok(req) = PanRequest::from_spherical(az, el, 1.0, 0.0, 0.0) else {
            assert!(false);
            return;
        };
        let Ok(res) = panner.pan(&req) else {
            assert!(false);
            return;
        };
        assert!(!res.used_fallback);
        assert!((res.metrics.l2_power_sum - 1.0).abs() < 1.0e-6);
        assert!(res.metrics.velocity_angle_error_deg < 1.0e-4);
        assert!(res.active_speaker_count <= 3);
    }
}

#[test]
fn mdap_spread_and_divergence_preserve_power() {
    let Ok(layout) = SpeakerLayout::preset_7_1_4_closed_dome() else {
        assert!(false);
        return;
    };
    let Ok(panner) = Vbap3dPanner::from_layout(
        &layout,
        &MeshBuildConfig::default(),
        PannerConfig::default(),
    ) else {
        assert!(false);
        return;
    };
    let Ok(spread_req) = PanRequest::from_spherical(15.0, 20.0, 1.0, 45.0, 0.0) else {
        assert!(false);
        return;
    };
    let Ok(spread_res) = panner.pan(&spread_req) else {
        assert!(false);
        return;
    };
    assert!(spread_res.used_mdap_spread);
    assert!(spread_res.active_speaker_count >= 3);
    assert!((spread_res.metrics.l2_power_sum - 1.0).abs() < 1.0e-6);

    let Ok(div_req) = PanRequest::from_spherical(0.0, 0.0, 1.0, 0.0, 0.5) else {
        assert!(false);
        return;
    };
    let Ok(div_res) = panner.pan(&div_req) else {
        assert!(false);
        return;
    };
    assert_eq!(
        div_res.active_speaker_count,
        layout.active_directional_speakers().len()
    );
    assert!((div_res.metrics.l2_power_sum - 1.0).abs() < 1.0e-6);
}

#[test]
fn gain_smoother_and_trajectory_audit_work() {
    let Ok(layout) = SpeakerLayout::preset_octahedron_6() else {
        assert!(false);
        return;
    };
    let Ok(panner) = Vbap3dPanner::from_layout(
        &layout,
        &MeshBuildConfig::default(),
        PannerConfig::default(),
    ) else {
        assert!(false);
        return;
    };
    let mut requests = Vec::new();
    for step in 0..=12 {
        let az = (step as f64) * 30.0 - 180.0;
        let el = ((step as f64) * 0.5).sin() * 40.0;
        if let Ok(req) = PanRequest::from_spherical(az, el, 1.0, 0.0, 0.0) {
            requests.push(req);
        }
    }
    let Ok(report) = panner.audit_trajectory(&requests) else {
        assert!(false);
        return;
    };
    assert_eq!(report.sample_count, 13);
    assert_eq!(report.fallback_count, 0);
    assert!(report.max_energy_error_db < 1.0e-4);
    assert!(report.summary_zh.contains("轨迹审计完成"));

    let Ok(mut smoother) = GainSmoother::new(0.5) else {
        assert!(false);
        return;
    };
    let mut target = BTreeMap::new();
    target.insert(1, 1.0);
    let Ok(step1) = smoother.update(&target) else {
        assert!(false);
        return;
    };
    assert!((step1.get(&1).copied().unwrap_or(0.0) - 0.5).abs() < 1.0e-9);
    let Ok(step2) = smoother.update(&target) else {
        assert!(false);
        return;
    };
    assert!((step2.get(&1).copied().unwrap_or(0.0) - 0.75).abs() < 1.0e-9);
}

#[test]
fn validation_rejects_coplanar_and_invalid_inputs() {
    let mut flat = SpeakerLayout::new("共面布局");
    let flat_pts = [
        (1, "FL", Vec3::new(-1.0, 1.0, 0.0)),
        (2, "FR", Vec3::new(1.0, 1.0, 0.0)),
        (3, "RL", Vec3::new(-1.0, -1.0, 0.0)),
        (4, "RR", Vec3::new(1.0, -1.0, 0.0)),
    ];
    for (id, label, pos) in flat_pts {
        let Ok(node) = SpeakerNode::from_position(id, label, pos, SpeakerRole::Standard) else {
            assert!(false);
            return;
        };
        assert!(flat.add_speaker(node).is_ok());
    }
    let res = TetrahedralMesh::build(&flat, &MeshBuildConfig::default());
    assert_eq!(res, Err(VbapError::CoplanarSpeakers));

    let err_msg = VbapError::CoplanarSpeakers.message_zh();
    assert!(err_msg.contains("共面"));
    assert!(PanRequest::from_spherical(0.0, 95.0, 1.0, 0.0, 0.0).is_err());
    assert!(PanRequest::from_spherical(0.0, 0.0, 0.0, 0.0, 0.0).is_err());
    assert!(PanRequest::from_spherical(0.0, 0.0, 1.0, 200.0, 0.0).is_err());
}

#[test]
fn open_5_1_4_dome_triggers_fallback_or_rejects_below_horizon() {
    let Ok(layout) = SpeakerLayout::preset_5_1_4() else {
        assert!(false);
        return;
    };
    let mesh_cfg = MeshBuildConfig {
        require_origin_inside: false,
        ..MeshBuildConfig::default()
    };
    let mesh_res = TetrahedralMesh::build(&layout, &mesh_cfg);
    assert!(mesh_res.is_err());
}
