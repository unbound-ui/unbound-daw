use super::*;

fn make_atmos_714_layout() -> Result<Vec<SpeakerSlot>, VbapSpreadError> {
    let specs: [(u16, f64, f64, &'static str); 11] = [
        (1, -30.0, 0.0, "L"),
        (2, 30.0, 0.0, "R"),
        (3, 0.0, 0.0, "C"),
        (4, -90.0, 0.0, "Lss"),
        (5, 90.0, 0.0, "Rss"),
        (6, -150.0, 0.0, "Lrs"),
        (7, 150.0, 0.0, "Rrs"),
        (8, -45.0, 45.0, "Ltf"),
        (9, 45.0, 45.0, "Rtf"),
        (10, -135.0, 45.0, "Ltr"),
        (11, 135.0, 45.0, "Rtr"),
    ];
    let mut slots = Vec::with_capacity(specs.len());
    for (id, az, el, label) in specs {
        slots.push(SpeakerSlot {
            channel_id: id,
            direction: SphericalDirection::new(az, el)?.to_unit_vec3()?,
            label,
        });
    }
    Ok(slots)
}

#[test]
fn zero_spread_collapses_to_single_center_source() -> Result<(), String> {
    let config = SpreadConfig::default();
    let dir = Vec3::new(0.0, 1.0, 0.0).map_err(|e| e.to_string())?;
    let plan = build_virtual_source_ring(dir, 0.0, config).map_err(|e| e.to_string())?;
    assert_eq!(plan.points.len(), 1);
    assert!(plan.points[0].is_center);
    assert!((plan.points[0].weight - 1.0).abs() < 1e-12);
    assert!((plan.l2_energy_sum - 1.0).abs() < 1e-12);
    assert_eq!(plan.effective_asw_deg, 0.0);
    Ok(())
}

#[test]
fn asw_curves_are_monotonic_and_bounded() -> Result<(), String> {
    let curves = [
        AswCurve::Linear,
        AswCurve::Quadratic,
        AswCurve::Smoothstep,
        AswCurve::PerceptualLog,
    ];
    for curve in curves {
        let mut prev = -1.0;
        for step in 0..=20 {
            let s = (step as f64) / 20.0;
            let v = evaluate_asw_curve(s, curve).map_err(|e| e.to_string())?;
            assert!((0.0..=1.0).contains(&v));
            assert!(v >= prev);
            prev = v;
        }
        assert!(evaluate_asw_curve(0.0, curve).map_err(|e| e.to_string())? == 0.0);
        assert!((evaluate_asw_curve(1.0, curve).map_err(|e| e.to_string())? - 1.0).abs() < 1e-12);
    }
    Ok(())
}

#[test]
fn energy_normalization_policies_preserve_invariants() -> Result<(), String> {
    let dir = SphericalDirection::new(35.0, 15.0)
        .and_then(|s| s.to_unit_vec3())
        .map_err(|e| e.to_string())?;

    let mut cfg_l2 = SpreadConfig::default();
    cfg_l2.norm_policy = EnergyNormPolicy::ConstantPowerL2;
    let plan_l2 = build_virtual_source_ring(dir, 0.65, cfg_l2).map_err(|e| e.to_string())?;
    assert!((plan_l2.l2_energy_sum - 1.0).abs() < 1e-12);

    let mut cfg_l1 = SpreadConfig::default();
    cfg_l1.norm_policy = EnergyNormPolicy::ConstantAmplitudeL1;
    let plan_l1 = build_virtual_source_ring(dir, 0.65, cfg_l1).map_err(|e| e.to_string())?;
    assert!((plan_l1.l1_weight_sum - 1.0).abs() < 1e-12);

    let mut cfg_h = SpreadConfig::default();
    cfg_h.norm_policy = EnergyNormPolicy::HybridWeighted;
    cfg_h.hybrid_correlation = 0.4;
    let plan_h = build_virtual_source_ring(dir, 0.65, cfg_h).map_err(|e| e.to_string())?;
    assert!(plan_h.l1_weight_sum > 0.0 && plan_h.l1_weight_sum.is_finite());
    assert!(plan_h.l2_energy_sum > 0.0 && plan_h.l2_energy_sum.is_finite());
    Ok(())
}

#[test]
fn ring_distribution_modes_emit_expected_point_counts() -> Result<(), String> {
    let dir = Vec3::new(0.2, 0.9, 0.1).map_err(|e| e.to_string())?;

    let mut cfg_single = SpreadConfig::default();
    cfg_single.ring_points = 6;
    cfg_single.mode = RingDistributionMode::SingleCenterPlusRing;
    let p_single = build_virtual_source_ring(dir, 0.5, cfg_single).map_err(|e| e.to_string())?;
    assert_eq!(p_single.points.len(), 7);

    let mut cfg_dual = cfg_single;
    cfg_dual.mode = RingDistributionMode::DualConcentricRings;
    let p_dual = build_virtual_source_ring(dir, 0.5, cfg_dual).map_err(|e| e.to_string())?;
    assert_eq!(p_dual.points.len(), 1 + 3 + 6);

    let mut cfg_eq = cfg_single;
    cfg_eq.mode = RingDistributionMode::EquatorialHorizontalOnly;
    let p_eq = build_virtual_source_ring(dir, 0.5, cfg_eq).map_err(|e| e.to_string())?;
    assert_eq!(p_eq.points.len(), 7);
    let base_el = p_eq.points[0].spherical.elevation_deg;
    for pt in &p_eq.points {
        assert!((pt.spherical.elevation_deg - base_el).abs() < 1e-9);
    }
    Ok(())
}

#[test]
fn pole_protection_prevents_degeneration_at_zenith_and_nadir() -> Result<(), String> {
    let zenith = Vec3::new(0.0, 0.0, 1.0).map_err(|e| e.to_string())?;
    let nadir = Vec3::new(0.0, 0.0, -1.0).map_err(|e| e.to_string())?;

    for mode in [
        PoleProtectionMode::CollapseToCenter,
        PoleProtectionMode::BlendFixedReferenceBasis,
        PoleProtectionMode::CapSpreadToPolarLimit,
    ] {
        let mut cfg = SpreadConfig::default();
        cfg.pole_protection.mode = mode;
        cfg.pole_protection.polar_spread_cap_deg = 20.0;

        let pz = build_virtual_source_ring(zenith, 0.8, cfg).map_err(|e| e.to_string())?;
        let pn = build_virtual_source_ring(nadir, 0.8, cfg).map_err(|e| e.to_string())?;

        assert!(pz.pole_report.active);
        assert_eq!(pz.pole_report.hemisphere, PoleHemisphere::NorthZenith);
        assert!(pn.pole_report.active);
        assert_eq!(pn.pole_report.hemisphere, PoleHemisphere::SouthNadir);

        assert!((pz.l2_energy_sum - 1.0).abs() < 1e-12);
        assert!((pn.l2_energy_sum - 1.0).abs() < 1e-12);

        if mode == PoleProtectionMode::CollapseToCenter {
            assert_eq!(pz.effective_asw_deg, 0.0);
            assert_eq!(pz.points.len(), 1);
        } else if mode == PoleProtectionMode::CapSpreadToPolarLimit {
            assert!(pz.effective_asw_deg <= 20.0 + 1e-9);
        } else {
            assert!(pz.points.len() == cfg.ring_points + 1);
            for pt in &pz.points {
                assert!(pt.direction.x.is_finite());
                assert!(pt.direction.y.is_finite());
                assert!(pt.direction.z.is_finite());
            }
        }
    }
    Ok(())
}

#[test]
fn speaker_projection_preserves_total_energy_on_714() -> Result<(), String> {
    let layout = make_atmos_714_layout().map_err(|e| e.to_string())?;
    let engine = VbapSpreadRingEngine::with_speakers(SpreadConfig::default(), &layout)
        .map_err(|e| e.to_string())?;
    let src = SphericalDirection::new(30.0, 20.0)
        .and_then(|s| s.to_unit_vec3())
        .map_err(|e| e.to_string())?;
    let narrow = engine.project_ring(src, 0.05).map_err(|e| e.to_string())?;
    let wide = engine.project_ring(src, 0.90).map_err(|e| e.to_string())?;

    assert!(narrow.energy_conservation_error < 1e-12);
    assert!(wide.energy_conservation_error < 1e-12);
    assert!((narrow.total_speaker_energy - 1.0).abs() < 1e-12);
    assert!((wide.total_speaker_energy - 1.0).abs() < 1e-12);
    assert!(wide.active_speaker_count >= narrow.active_speaker_count);
    assert_ne!(narrow.digest, wide.digest);
    Ok(())
}

#[test]
fn deterministic_digest_repeats_identically() -> Result<(), String> {
    let cfg = SpreadConfig::default();
    let dir = Vec3::new(-0.4, 0.7, 0.3).map_err(|e| e.to_string())?;
    let p1 = build_virtual_source_ring(dir, 0.42, cfg).map_err(|e| e.to_string())?;
    let p2 = build_virtual_source_ring(dir, 0.42, cfg).map_err(|e| e.to_string())?;
    let p3 = build_virtual_source_ring(dir, 0.43, cfg).map_err(|e| e.to_string())?;
    assert_eq!(p1.fnv1a_64_digest(), p2.fnv1a_64_digest());
    assert_ne!(p1.fnv1a_64_digest(), p3.fnv1a_64_digest());
    Ok(())
}

#[test]
fn invalid_inputs_return_simplified_chinese_errors() {
    let cfg = SpreadConfig::default();
    let zero = Vec3 {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    let e_zero = build_virtual_source_ring(zero, 0.5, cfg);
    assert!(e_zero.is_err());
    if let Err(err) = e_zero {
        assert!(!err.message_zh().is_empty());
        assert!(err.message_zh().contains("向量"));
    }

    let ok_dir = Vec3 {
        x: 0.0,
        y: 1.0,
        z: 0.0,
    };
    let e_spread = build_virtual_source_ring(ok_dir, 1.5, cfg);
    assert!(e_spread.is_err());
    if let Err(err) = e_spread {
        assert!(err.message_zh().contains("范围"));
    }

    let mut bad_cfg = cfg;
    bad_cfg.ring_points = 0;
    let e_ring = VbapSpreadRingEngine::new(bad_cfg);
    assert!(e_ring.is_err());
    if let Err(err) = e_ring {
        assert!(err.message_zh().contains("环点"));
    }
}
