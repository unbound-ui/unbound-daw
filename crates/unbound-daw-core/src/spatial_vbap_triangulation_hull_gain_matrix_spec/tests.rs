use super::*;

fn stereo_5_1_with_heights() -> Vec<SpeakerInput> {
    vec![
        SpeakerInput {
            id: 1,
            coord: SphericalCoord::new(0.0, 0.0, 2.0),
        },
        SpeakerInput {
            id: 2,
            coord: SphericalCoord::new(-30.0, 0.0, 2.0),
        },
        SpeakerInput {
            id: 3,
            coord: SphericalCoord::new(30.0, 0.0, 2.0),
        },
        SpeakerInput {
            id: 4,
            coord: SphericalCoord::new(-110.0, 0.0, 2.0),
        },
        SpeakerInput {
            id: 5,
            coord: SphericalCoord::new(110.0, 0.0, 2.0),
        },
        SpeakerInput {
            id: 6,
            coord: SphericalCoord::new(-45.0, 35.0, 2.2),
        },
        SpeakerInput {
            id: 7,
            coord: SphericalCoord::new(45.0, 35.0, 2.2),
        },
        SpeakerInput {
            id: 8,
            coord: SphericalCoord::new(-135.0, 35.0, 2.2),
        },
        SpeakerInput {
            id: 9,
            coord: SphericalCoord::new(135.0, 35.0, 2.2),
        },
    ]
}

fn octahedron_rig() -> Vec<SpeakerInput> {
    vec![
        SpeakerInput {
            id: 10,
            coord: SphericalCoord::new(0.0, 0.0, 1.5),
        },
        SpeakerInput {
            id: 11,
            coord: SphericalCoord::new(90.0, 0.0, 1.5),
        },
        SpeakerInput {
            id: 12,
            coord: SphericalCoord::new(180.0, 0.0, 1.5),
        },
        SpeakerInput {
            id: 13,
            coord: SphericalCoord::new(-90.0, 0.0, 1.5),
        },
        SpeakerInput {
            id: 14,
            coord: SphericalCoord::new(0.0, 90.0, 1.5),
        },
        SpeakerInput {
            id: 15,
            coord: SphericalCoord::new(0.0, -90.0, 1.5),
        },
    ]
}

#[test]
fn rejects_empty_and_insufficient_layouts() {
    let cfg = HullConfig::default();
    let empty_err = VbapHull::build(&[], cfg);
    assert_eq!(empty_err, Err(VbapError::EmptyLayout));
    if let Err(err) = empty_err {
        assert!(err.to_string().contains("扬声器布局不能为空"));
    }

    let two = vec![
        SpeakerInput {
            id: 1,
            coord: SphericalCoord::new(0.0, 0.0, 1.0),
        },
        SpeakerInput {
            id: 2,
            coord: SphericalCoord::new(90.0, 0.0, 1.0),
        },
    ];
    let err = VbapHull::build(&two, cfg);
    assert!(matches!(err, Err(VbapError::InsufficientSpeakers { .. })));
}

#[test]
fn rejects_duplicate_ids_invalid_coords_and_coincident_speakers() {
    let cfg = HullConfig::default();
    let dup = vec![
        SpeakerInput {
            id: 1,
            coord: SphericalCoord::new(0.0, 0.0, 1.0),
        },
        SpeakerInput {
            id: 1,
            coord: SphericalCoord::new(90.0, 0.0, 1.0),
        },
        SpeakerInput {
            id: 3,
            coord: SphericalCoord::new(180.0, 0.0, 1.0),
        },
    ];
    assert_eq!(
        VbapHull::build(&dup, cfg),
        Err(VbapError::DuplicateSpeakerId { id: 1 })
    );

    let bad_el = vec![
        SpeakerInput {
            id: 1,
            coord: SphericalCoord::new(0.0, 95.0, 1.0),
        },
        SpeakerInput {
            id: 2,
            coord: SphericalCoord::new(90.0, 0.0, 1.0),
        },
        SpeakerInput {
            id: 3,
            coord: SphericalCoord::new(180.0, 0.0, 1.0),
        },
    ];
    assert!(matches!(
        VbapHull::build(&bad_el, cfg),
        Err(VbapError::InvalidAngle { speaker_id: 1, .. })
    ));

    let bad_radius = vec![
        SpeakerInput {
            id: 1,
            coord: SphericalCoord::new(0.0, 0.0, 0.0),
        },
        SpeakerInput {
            id: 2,
            coord: SphericalCoord::new(90.0, 0.0, 1.0),
        },
        SpeakerInput {
            id: 3,
            coord: SphericalCoord::new(180.0, 0.0, 1.0),
        },
    ];
    assert!(matches!(
        VbapHull::build(&bad_radius, cfg),
        Err(VbapError::InvalidRadius { speaker_id: 1, .. })
    ));

    let coincident = vec![
        SpeakerInput {
            id: 1,
            coord: SphericalCoord::new(30.0, 10.0, 1.0),
        },
        SpeakerInput {
            id: 2,
            coord: SphericalCoord::new(30.5, 10.2, 1.0),
        },
        SpeakerInput {
            id: 3,
            coord: SphericalCoord::new(-90.0, 0.0, 1.0),
        },
    ];
    assert_eq!(
        VbapHull::build(&coincident, cfg),
        Err(VbapError::CoincidentSpeakers {
            first_id: 1,
            second_id: 2
        })
    );
}

#[test]
fn inserts_virtual_zenith_and_nadir_for_open_dome_rig() {
    let hull_res = VbapHull::build(&stereo_5_1_with_heights(), HullConfig::default());
    assert!(hull_res.is_ok());
    if let Ok(hull) = hull_res {
        assert!(hull.inserted_virtual_roles.contains(&VirtualRole::Zenith));
        assert!(hull.inserted_virtual_roles.contains(&VirtualRole::Nadir));
        assert_eq!(hull.real_speaker_ids.len(), 9);
        assert_eq!(hull.speakers.len(), 11);
        assert!(hull.triangles.len() >= 12);
        for tri in &hull.triangles {
            let p0 = hull.speakers[tri.vertices[0]].unit_pos;
            let p1 = hull.speakers[tri.vertices[1]].unit_pos;
            let p2 = hull.speakers[tri.vertices[2]].unit_pos;
            let centroid = p0.add(p1).add(p2).scale(1.0 / 3.0);
            assert!(tri.normal.dot(centroid) > 0.0);
            assert!((tri.normal.norm() - 1.0).abs() < 1e-9);
            assert!(tri.area > 0.0);
            assert!(tri.determinant.abs() > hull.config.min_det_eps);
        }
    }
}

#[test]
fn rejects_planar_ring_without_virtual_poles() {
    let planar = vec![
        SpeakerInput {
            id: 1,
            coord: SphericalCoord::new(0.0, 0.0, 1.0),
        },
        SpeakerInput {
            id: 2,
            coord: SphericalCoord::new(90.0, 0.0, 1.0),
        },
        SpeakerInput {
            id: 3,
            coord: SphericalCoord::new(180.0, 0.0, 1.0),
        },
        SpeakerInput {
            id: 4,
            coord: SphericalCoord::new(-90.0, 0.0, 1.0),
        },
    ];
    let mut cfg = HullConfig::default();
    cfg.insert_virtual_poles = false;
    let err = VbapHull::build(&planar, cfg);
    assert!(matches!(err, Err(VbapError::DegenerateHull { .. })));
}

#[test]
fn octahedron_inverse_matrix_and_exact_speaker_alignment() {
    let hull_res = VbapHull::build(&octahedron_rig(), HullConfig::default());
    assert!(hull_res.is_ok());
    if let Ok(hull) = hull_res {
        assert!(hull.inserted_virtual_roles.is_empty());
        assert_eq!(hull.triangles.len(), 8);

        for spk in &hull.speakers {
            let sol_res = hull.solve_direction(spk.unit_pos);
            assert!(sol_res.is_ok());
            if let Ok(sol) = sol_res {
                assert!((sol.total_energy - 1.0).abs() < 1e-9);
                let g = match sol.gains.get(&spk.id) {
                    Some(&v) => v,
                    None => 0.0,
                };
                assert!((g - 1.0).abs() < 1e-6);
            }
        }
    }
}

#[test]
fn spread_broadens_active_speaker_support_and_preserves_equal_power() {
    let hull_res = VbapHull::build(&octahedron_rig(), HullConfig::default());
    assert!(hull_res.is_ok());
    if let Ok(hull) = hull_res {
        let dir = SphericalCoord::new(35.0, 20.0, 1.0).to_unit_vec3();

        let tight = SpreadConfig {
            spread: 0.0,
            ..SpreadConfig::default()
        };
        let wide = SpreadConfig {
            spread: 0.85,
            max_spread_angle_deg: 65.0,
            ring_count: 3,
            samples_per_ring: 12,
            center_weight: 0.5,
            energy_blend: true,
        };

        let s_tight = hull.solve_with_spread(dir, &tight);
        let s_wide = hull.solve_with_spread(dir, &wide);
        assert!(s_tight.is_ok());
        assert!(s_wide.is_ok());

        if let (Ok(st), Ok(sw)) = (s_tight, s_wide) {
            assert!((st.total_energy - 1.0).abs() < 1e-9);
            assert!((sw.total_energy - 1.0).abs() < 1e-9);
            assert!(sw.active_triangles.len() >= st.active_triangles.len());
            assert!(sw.gains.len() > st.gains.len());
        }
    }
}

#[test]
fn gain_matrix_builds_deterministically_for_multiple_sources() {
    let hull_res = VbapHull::build(&stereo_5_1_with_heights(), HullConfig::default());
    assert!(hull_res.is_ok());
    if let Ok(hull) = hull_res {
        let dirs = vec![
            SphericalCoord::new(0.0, 0.0, 1.0).to_unit_vec3(),
            SphericalCoord::new(-45.0, 25.0, 1.0).to_unit_vec3(),
            SphericalCoord::new(120.0, 10.0, 1.0).to_unit_vec3(),
        ];
        let spread = SpreadConfig {
            spread: 0.35,
            ..SpreadConfig::default()
        };
        let m1 = hull.build_gain_matrix(&dirs, &spread);
        let m2 = hull.build_gain_matrix(&dirs, &spread);
        assert_eq!(m1, m2);
        if let Ok(rows) = m1 {
            assert_eq!(rows.len(), 3);
            for row in rows {
                assert!((row.total_energy - 1.0).abs() < 1e-9);
                for &id in row.gains.keys() {
                    assert!(hull.real_speaker_ids.contains(&id));
                }
            }
        }
    }
}
