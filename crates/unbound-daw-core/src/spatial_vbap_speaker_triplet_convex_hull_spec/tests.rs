use super::*;

#[test]
fn spherical_roundtrip_is_consistent() {
    let cases = [
        (0.0, 0.0),
        (-30.0, 0.0),
        (45.0, 45.0),
        (-135.0, 30.0),
        (90.0, -25.0),
        (0.0, 90.0),
        (0.0, -90.0),
    ];
    for (az, el) in cases {
        let coord = SphericalCoord::new(az, el);
        assert!(coord.is_ok());
        let coord = match coord {
            Ok(c) => c,
            Err(_) => return,
        };
        let v = match coord.to_unit_vec3() {
            Ok(v) => v,
            Err(_) => return,
        };
        assert!((v.norm() - 1.0).abs() < 1.0e-12);
        let back = match SphericalCoord::from_unit_vec3(v) {
            Ok(c) => c,
            Err(_) => return,
        };
        assert!((back.elevation_deg - el).abs() < 1.0e-9);
        if el.abs() < 89.9 {
            assert!((back.azimuth_deg - az).abs() < 1.0e-9);
        }
    }
}

#[test]
fn rejects_non_finite_and_invalid_inputs() {
    assert_eq!(
        Vec3::new(f64::NAN, 0.0, 0.0),
        Err(VbapError::NonFiniteValue { field: "x" })
    );
    assert_eq!(
        Vec3::new(0.0, f64::INFINITY, 0.0),
        Err(VbapError::NonFiniteValue { field: "y" })
    );
    assert_eq!(
        Vec3 {
            x: 0.0,
            y: 0.0,
            z: 0.0
        }
        .normalized(),
        Err(VbapError::ZeroLengthVector)
    );
    assert!(SphericalCoord::new(0.0, 91.0).is_err());
    assert!(
        SpreadConfig {
            spread: 1.5,
            ..SpreadConfig::default()
        }
        .validate()
        .is_err()
    );
}

#[test]
fn dome_closure_builds_watertight_hull_for_atmos_layouts() {
    let presets = [
        SpeakerLayoutPreset::Surround51,
        SpeakerLayoutPreset::Atmos712,
        SpeakerLayoutPreset::Atmos714,
        SpeakerLayoutPreset::Atmos914,
        SpeakerLayoutPreset::Atmos916,
    ];
    for preset in presets {
        let topo = match SpeakerTopology::from_preset(preset, DomeClosurePolicy::FullClosure) {
            Ok(t) => t,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        let hull = match VbapConvexHull::build(topo) {
            Ok(h) => h,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        assert!(hull.triplet_count() >= 4);
        assert!(hull.is_closed_hull());
    }
}

#[test]
fn stereo_without_closure_fails_3d_hull() {
    let topo = match SpeakerTopology::from_preset(
        SpeakerLayoutPreset::Stereo20,
        DomeClosurePolicy::None,
    ) {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(matches!(
        VbapConvexHull::build(topo),
        Err(VbapError::InsufficientSpeakers { .. })
    ));
}

#[test]
fn horizontal_51_without_closure_is_flat() {
    let topo = match SpeakerTopology::from_preset(
        SpeakerLayoutPreset::Surround51,
        DomeClosurePolicy::None,
    ) {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(matches!(
        VbapConvexHull::build(topo),
        Err(VbapError::FlatSpeakerArray)
    ));
}

#[test]
fn exact_speaker_direction_isolates_gain_and_preserves_power() {
    let topo = match SpeakerTopology::from_preset(
        SpeakerLayoutPreset::Atmos714,
        DomeClosurePolicy::BottomNadir,
    ) {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let hull = match VbapConvexHull::build(topo) {
        Ok(h) => h,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    for node in hull.topology().speakers().values() {
        if node.is_lfe || node.kind != SpeakerKind::Physical {
            continue;
        }
        let sol =
            match hull.solve_direction(node.position, VirtualHandling::RenormalizePhysical, 1.0) {
                Ok(s) => s,
                Err(_) => {
                    assert!(false);
                    return;
                }
            };
        assert!((sol.total_energy - 1.0).abs() < 1.0e-9);
        let target_g = sol.gains.get(&node.id).copied().unwrap_or(0.0);
        assert!(target_g > 0.999);
        for (&id, &g) in &sol.gains {
            assert!(g >= 0.0);
            if id != node.id {
                assert!(g < 1.0e-4);
            }
        }
    }
}

#[test]
fn intermediate_direction_produces_non_negative_constant_power_gains() {
    let topo = match SpeakerTopology::from_preset(
        SpeakerLayoutPreset::Atmos916,
        DomeClosurePolicy::FullClosure,
    ) {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let hull = match VbapConvexHull::build(topo) {
        Ok(h) => h,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let dir = match SphericalCoord::new(22.0, 18.0).and_then(|c| c.to_unit_vec3()) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let sol = match hull.solve_direction(dir, VirtualHandling::RenormalizePhysical, 1.0) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!((sol.total_energy - 1.0).abs() < 1.0e-9);
    assert!(sol.gains.len() >= 2 && sol.gains.len() <= 3);
    for &g in sol.gains.values() {
        assert!(g >= 0.0 && g <= 1.0 + 1.0e-9);
    }
}

#[test]
fn virtual_fold_and_discard_behave_distinctly() {
    let topo = match SpeakerTopology::from_preset(
        SpeakerLayoutPreset::Atmos714,
        DomeClosurePolicy::BottomNadir,
    ) {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let hull = match VbapConvexHull::build(topo) {
        Ok(h) => h,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let downward = match SphericalCoord::new(0.0, -45.0).and_then(|c| c.to_unit_vec3()) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let discarded = match hull.solve_direction(downward, VirtualHandling::Discard, 1.0) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let folded = match hull.solve_direction(downward, VirtualHandling::FoldToNearestPhysical, 1.0) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(discarded.virtual_energy_discarded > 0.1);
    assert!((folded.virtual_energy_discarded).abs() < 1.0e-12);
    assert!((discarded.total_energy - 1.0).abs() < 1.0e-9);
    assert!((folded.total_energy - 1.0).abs() < 1.0e-9);
}

#[test]
fn spread_increases_active_speakers_and_preserves_energy() {
    let topo = match SpeakerTopology::from_preset(
        SpeakerLayoutPreset::Atmos916,
        DomeClosurePolicy::FullClosure,
    ) {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let hull = match VbapConvexHull::build(topo) {
        Ok(h) => h,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let dir = match SphericalCoord::new(15.0, 15.0).and_then(|c| c.to_unit_vec3()) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let tight = match hull.solve_with_spread(
        dir,
        SpreadConfig {
            spread: 0.0,
            ..SpreadConfig::default()
        },
        VirtualHandling::RenormalizePhysical,
        1.0,
    ) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let wide = match hull.solve_with_spread(
        dir,
        SpreadConfig {
            spread: 0.85,
            ring_samples: 12,
            max_half_angle_deg: 65.0,
            center_weight: 0.5,
        },
        VirtualHandling::RenormalizePhysical,
        1.0,
    ) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(tight.spread_samples_used, 1);
    assert_eq!(wide.spread_samples_used, 13);
    assert!((tight.total_energy - 1.0).abs() < 1.0e-9);
    assert!((wide.total_energy - 1.0).abs() < 1.0e-9);
    assert!(wide.gains.len() > tight.gains.len());
}

#[test]
fn hull_fingerprint_is_deterministic_across_insertion_orders() {
    let nodes_a = match preset_speaker_nodes(SpeakerLayoutPreset::Atmos714) {
        Ok(n) => n,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut nodes_b = nodes_a.clone();
    nodes_b.reverse();

    let topo_a = match SpeakerTopology::new(nodes_a, DomeClosurePolicy::FullClosure) {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let topo_b = match SpeakerTopology::new(nodes_b, DomeClosurePolicy::FullClosure) {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let hull_a = match VbapConvexHull::build(topo_a) {
        Ok(h) => h,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let hull_b = match VbapConvexHull::build(topo_b) {
        Ok(h) => h,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(hull_a.fingerprint(), hull_b.fingerprint());
    assert_eq!(
        hull_a.triplets().keys().collect::<Vec<_>>(),
        hull_b.triplets().keys().collect::<Vec<_>>()
    );
}

#[test]
fn error_messages_are_non_empty_chinese() {
    let errors = [
        VbapError::NonFiniteValue { field: "x" },
        VbapError::ZeroLengthVector,
        VbapError::InvalidElevation {
            elevation_deg: 95.0,
        },
        VbapError::InvalidSpread { spread: -0.1 },
        VbapError::FlatSpeakerArray,
        VbapError::DirectionOutsideHull,
        VbapError::SingularTriplet { det: 0.0 },
    ];
    for err in errors {
        let msg = err.message_zh();
        assert!(!msg.is_empty());
        assert_eq!(format!("{err}"), msg);
    }
}

#[test]
fn duplicate_ids_and_close_speakers_are_rejected() {
    let a = match SpeakerNode::physical(1, "A", 0.0, 0.0) {
        Ok(n) => n,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let b = match SpeakerNode::physical(1, "B", 30.0, 0.0) {
        Ok(n) => n,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(matches!(
        SpeakerTopology::new(vec![a.clone(), b], DomeClosurePolicy::None),
        Err(VbapError::DuplicateSpeakerId { id: 1 })
    ));

    let c = match SpeakerNode::physical(2, "C", 0.2, 0.0) {
        Ok(n) => n,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(matches!(
        SpeakerTopology::new(vec![a, c], DomeClosurePolicy::None),
        Err(VbapError::SpeakersTooClose { .. })
    ));
}
