use super::{
    BoundingBoxSp, DynamicAnchor, DynamicHairpinError, DynamicMarkKind, HairpinAlignSpec,
    HairpinAnchor, HairpinKind, HairpinTermination, ObstacleBoxSp, align_dynamics_and_hairpins,
    split_hairpin_across_systems, validate_spec,
};

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

#[test]
fn test_default_spec_valid_and_bounds() -> Result<(), DynamicHairpinError> {
    let spec = HairpinAlignSpec::default();
    validate_spec(&spec)?;
    assert!(approx_eq(spec.aperture_height_sp, 1.5, 1e-6));

    let mut bad = spec;
    bad.aperture_height_sp = 0.5;
    let err = validate_spec(&bad).err();
    assert!(matches!(
        err,
        Some(DynamicHairpinError::ApertureOutOfRange { .. })
    ));
    if let Some(e) = err {
        assert!(e.to_string().contains("开口高度越界"));
    }

    let mut bad_nan = spec;
    bad_nan.max_group_gap_x_sp = f64::NAN;
    assert!(matches!(
        validate_spec(&bad_nan),
        Err(DynamicHairpinError::NonFiniteValue { .. })
    ));
    Ok(())
}

#[test]
fn test_horizontal_baseline_alignment_and_dynamic_trimming() -> Result<(), DynamicHairpinError> {
    let spec = HairpinAlignSpec::default();
    let dynamics = [
        DynamicAnchor {
            id: 1,
            system_index: 0,
            staff_index: 0,
            measure_index: 1,
            kind: DynamicMarkKind::P,
            center_x_sp: 2.0,
        },
        DynamicAnchor {
            id: 2,
            system_index: 0,
            staff_index: 0,
            measure_index: 2,
            kind: DynamicMarkKind::F,
            center_x_sp: 12.0,
        },
    ];
    let hairpins = [HairpinAnchor {
        id: 10,
        system_index: 0,
        staff_index: 0,
        measure_index_start: 1,
        measure_index_end: 2,
        kind: HairpinKind::Crescendo,
        termination: HairpinTermination::ClosedPoint,
        start_x_sp: 2.2,
        end_x_sp: 11.8,
        start_dynamic_id: Some(1),
        end_dynamic_id: Some(2),
        aperture_override_sp: None,
    }];

    let plan = align_dynamics_and_hairpins(&spec, &dynamics, &hairpins, &[])?;
    assert_eq!(plan.groups.len(), 1);
    let d1 = plan
        .dynamics
        .get(&1)
        .ok_or(DynamicHairpinError::UnknownDynamicReference {
            hairpin_id: 10,
            dynamic_id: 1,
        })?;
    let d2 = plan
        .dynamics
        .get(&2)
        .ok_or(DynamicHairpinError::UnknownDynamicReference {
            hairpin_id: 10,
            dynamic_id: 2,
        })?;
    let h10 = plan
        .hairpins
        .get(&10)
        .ok_or(DynamicHairpinError::InvalidHairpinSpan { id: 10 })?;

    assert_eq!(d1.group_id, d2.group_id);
    assert_eq!(d1.group_id, h10.group_id);
    assert!(approx_eq(d1.baseline_y_sp, d2.baseline_y_sp, 1e-6));
    assert!(approx_eq(d1.baseline_y_sp, h10.center_y_sp, 1e-6));
    assert!(h10.clipped_by_dynamic);
    assert!(h10.start_x_sp >= d1.bounds.max_x + spec.dynamic_to_hairpin_gap_sp - 1e-6);
    assert!(h10.end_x_sp <= d2.bounds.min_x - spec.dynamic_to_hairpin_gap_sp + 1e-6);
    assert!(approx_eq(
        h10.left_tip_y_pair.1 - h10.left_tip_y_pair.0,
        0.0,
        1e-6
    ));
    assert!(approx_eq(
        h10.right_tip_y_pair.1 - h10.right_tip_y_pair.0,
        spec.aperture_height_sp,
        1e-6
    ));
    Ok(())
}

#[test]
fn test_obstacle_collision_shifts_entire_group() -> Result<(), DynamicHairpinError> {
    let spec = HairpinAlignSpec::default();
    let dynamics = [DynamicAnchor {
        id: 1,
        system_index: 0,
        staff_index: 0,
        measure_index: 1,
        kind: DynamicMarkKind::Mf,
        center_x_sp: 4.0,
    }];
    let hairpins = [HairpinAnchor {
        id: 2,
        system_index: 0,
        staff_index: 0,
        measure_index_start: 1,
        measure_index_end: 2,
        kind: HairpinKind::Diminuendo,
        termination: HairpinTermination::NienteCircle,
        start_x_sp: 6.0,
        end_x_sp: 14.0,
        start_dynamic_id: Some(1),
        end_dynamic_id: None,
        aperture_override_sp: Some(1.8),
    }];
    let obstacles = [ObstacleBoxSp {
        system_index: 0,
        staff_index: 0,
        bounds: BoundingBoxSp {
            min_x: 8.0,
            min_y: 3.0,
            max_x: 10.0,
            max_y: 8.5,
        },
    }];

    let plan = align_dynamics_and_hairpins(&spec, &dynamics, &hairpins, &obstacles)?;
    let d1 = plan
        .dynamics
        .get(&1)
        .ok_or(DynamicHairpinError::UnknownDynamicReference {
            hairpin_id: 2,
            dynamic_id: 1,
        })?;
    let h2 = plan
        .hairpins
        .get(&2)
        .ok_or(DynamicHairpinError::InvalidHairpinSpan { id: 2 })?;
    let group = plan
        .groups
        .get(&d1.group_id)
        .ok_or(DynamicHairpinError::InvalidHairpinSpan { id: 2 })?;

    assert!(group.collision_shifted_sp > 3.0);
    assert!(approx_eq(d1.baseline_y_sp, h2.center_y_sp, 1e-6));
    assert!(d1.bounds.min_y >= 8.5 + spec.collision_padding_sp - 1e-6);
    assert!(h2.bounds.min_y >= 8.5 + spec.collision_padding_sp - 1e-6);
    assert!(approx_eq(
        h2.right_tip_y_pair.1 - h2.right_tip_y_pair.0,
        spec.niente_circle_radius_sp * 2.0,
        1e-6
    ));
    Ok(())
}

#[test]
fn test_above_staff_alignment_for_vocal_lines() -> Result<(), DynamicHairpinError> {
    let spec = HairpinAlignSpec {
        above_staff: true,
        ..HairpinAlignSpec::default()
    };
    let dynamics = [DynamicAnchor {
        id: 5,
        system_index: 1,
        staff_index: 0,
        measure_index: 4,
        kind: DynamicMarkKind::Pp,
        center_x_sp: 5.0,
    }];
    let obstacles = [ObstacleBoxSp {
        system_index: 1,
        staff_index: 0,
        bounds: BoundingBoxSp {
            min_x: 4.0,
            min_y: -3.2,
            max_x: 6.0,
            max_y: 0.0,
        },
    }];

    let plan = align_dynamics_and_hairpins(&spec, &dynamics, &[], &obstacles)?;
    let d5 = plan
        .dynamics
        .get(&5)
        .ok_or(DynamicHairpinError::UnknownDynamicReference {
            hairpin_id: 0,
            dynamic_id: 5,
        })?;
    assert!(d5.bounds.max_y <= -3.2 - spec.collision_padding_sp + 1e-6);
    Ok(())
}

#[test]
fn test_separate_groups_when_far_apart() -> Result<(), DynamicHairpinError> {
    let spec = HairpinAlignSpec::default();
    let dynamics = [
        DynamicAnchor {
            id: 1,
            system_index: 0,
            staff_index: 0,
            measure_index: 1,
            kind: DynamicMarkKind::P,
            center_x_sp: 2.0,
        },
        DynamicAnchor {
            id: 2,
            system_index: 0,
            staff_index: 0,
            measure_index: 6,
            kind: DynamicMarkKind::Fff,
            center_x_sp: 30.0,
        },
    ];
    let obstacles = [ObstacleBoxSp {
        system_index: 0,
        staff_index: 0,
        bounds: BoundingBoxSp {
            min_x: 28.0,
            min_y: 4.0,
            max_x: 32.0,
            max_y: 9.0,
        },
    }];

    let plan = align_dynamics_and_hairpins(&spec, &dynamics, &[], &obstacles)?;
    assert_eq!(plan.groups.len(), 2);
    let d1 = plan
        .dynamics
        .get(&1)
        .ok_or(DynamicHairpinError::UnknownDynamicReference {
            hairpin_id: 0,
            dynamic_id: 1,
        })?;
    let d2 = plan
        .dynamics
        .get(&2)
        .ok_or(DynamicHairpinError::UnknownDynamicReference {
            hairpin_id: 0,
            dynamic_id: 2,
        })?;
    assert_ne!(d1.group_id, d2.group_id);
    assert!(d2.baseline_y_sp > d1.baseline_y_sp + 3.0);
    Ok(())
}

#[test]
fn test_cross_system_reference_and_short_hairpin_errors() {
    let spec = HairpinAlignSpec::default();
    let dynamics = [DynamicAnchor {
        id: 1,
        system_index: 0,
        staff_index: 0,
        measure_index: 1,
        kind: DynamicMarkKind::P,
        center_x_sp: 2.0,
    }];
    let cross_hp = [HairpinAnchor {
        id: 2,
        system_index: 1,
        staff_index: 0,
        measure_index_start: 4,
        measure_index_end: 5,
        kind: HairpinKind::Crescendo,
        termination: HairpinTermination::ClosedPoint,
        start_x_sp: 1.0,
        end_x_sp: 8.0,
        start_dynamic_id: Some(1),
        end_dynamic_id: None,
        aperture_override_sp: None,
    }];
    assert!(matches!(
        align_dynamics_and_hairpins(&spec, &dynamics, &cross_hp, &[]),
        Err(DynamicHairpinError::CrossSystemOrStaffReference { .. })
    ));

    let short_hp = [HairpinAnchor {
        id: 3,
        system_index: 0,
        staff_index: 0,
        measure_index_start: 1,
        measure_index_end: 1,
        kind: HairpinKind::Crescendo,
        termination: HairpinTermination::OpenSmall,
        start_x_sp: 2.0,
        end_x_sp: 3.5,
        start_dynamic_id: Some(1),
        end_dynamic_id: None,
        aperture_override_sp: None,
    }];
    assert!(matches!(
        align_dynamics_and_hairpins(&spec, &dynamics, &short_hp, &[]),
        Err(DynamicHairpinError::HairpinTooShort { id: 3 })
    ));
}

#[test]
fn test_split_hairpin_across_systems_continuity() -> Result<(), DynamicHairpinError> {
    let spec = HairpinAlignSpec::default();
    let (head, tail) = split_hairpin_across_systems(
        42,
        HairpinKind::Crescendo,
        HairpinTermination::ClosedPoint,
        1.6,
        &spec,
        0,
        10.0,
        16.0,
        1,
        2.0,
        6.0,
    )?;
    assert!(head.is_continuation_head);
    assert!(!head.is_continuation_tail);
    assert!(!tail.is_continuation_head);
    assert!(tail.is_continuation_tail);
    assert!(approx_eq(head.left_half_height_sp, 0.0, 1e-6));
    assert!(approx_eq(head.right_half_height_sp, 0.48, 1e-6));
    assert!(approx_eq(tail.left_half_height_sp, 0.48, 1e-6));
    assert!(approx_eq(tail.right_half_height_sp, 0.8, 1e-6));

    assert!(matches!(
        split_hairpin_across_systems(
            42,
            HairpinKind::Crescendo,
            HairpinTermination::ClosedPoint,
            1.6,
            &spec,
            1,
            10.0,
            16.0,
            1,
            2.0,
            6.0,
        ),
        Err(DynamicHairpinError::InvalidSplitGeometry)
    ));
    Ok(())
}

#[test]
fn test_deterministic_fingerprint_and_loudness_rank() -> Result<(), DynamicHairpinError> {
    let spec = HairpinAlignSpec::default();
    let dynamics = [
        DynamicAnchor {
            id: 2,
            system_index: 0,
            staff_index: 0,
            measure_index: 2,
            kind: DynamicMarkKind::Sfz,
            center_x_sp: 10.0,
        },
        DynamicAnchor {
            id: 1,
            system_index: 0,
            staff_index: 0,
            measure_index: 1,
            kind: DynamicMarkKind::Ppp,
            center_x_sp: 3.0,
        },
    ];
    let p1 = align_dynamics_and_hairpins(&spec, &dynamics, &[], &[])?;
    let reversed = [dynamics[1], dynamics[0]];
    let p2 = align_dynamics_and_hairpins(&spec, &reversed, &[], &[])?;
    assert_eq!(p1.fingerprint_hex, p2.fingerprint_hex);
    assert_eq!(p1.fingerprint_hex.len(), 16);
    assert!(DynamicMarkKind::Ppp.loudness_rank() < DynamicMarkKind::Sfz.loudness_rank());
    Ok(())
}
