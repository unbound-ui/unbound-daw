use super::*;

fn sample_metadata(sr_hz: u32, ir_len: usize) -> SofaMetadata {
    SofaMetadata {
        convention: "SimpleFreeFieldHRIR".to_string(),
        version: "2.1".to_string(),
        database_name: "KEMAR-Synthetic-W86".to_string(),
        listener_short_name: "KEMAR".to_string(),
        nominal_sample_rate_hz: sr_hz,
        ir_length_samples: ir_len,
        default_source_radius_m: 1.5,
        head_radius_m: 0.0875,
        coordinate_system: SofaCoordinateSystem::SphericalDegMeter,
    }
}

fn synth_min_phase_ir(len: usize, gain: f64, decay: f64) -> Vec<f64> {
    let mut out = vec![0.0; len];
    for (idx, slot) in out.iter_mut().enumerate() {
        *slot = gain * (-decay * (idx as f64)).exp();
    }
    out
}

fn build_synthetic_sofa_grid(
    sr_hz: u32,
    ir_len: usize,
    include_poles: bool,
) -> Result<SofaSphericalGridIndex, SofaHrtfError> {
    let meta = sample_metadata(sr_hz, ir_len);
    let mut nodes = Vec::new();
    let mut next_id = 1u32;

    let elevations = [-60.0, -30.0, 0.0, 30.0, 60.0];
    let az_step = 45.0;

    for &el in &elevations {
        let mut az = 0.0;
        while az < 360.0 {
            let dir = SphericalDirection::new(az, el, meta.default_source_radius_m)?;
            let u = dir.to_unit_vec3();
            let lateral = u[1];
            let left_gain = 1.0 + 0.25 * lateral;
            let right_gain = 1.0 - 0.25 * lateral;
            let base_delay = 12.0;
            let half_itd = 8.0 * lateral;
            let left_delay = (base_delay - half_itd).max(0.0);
            let right_delay = (base_delay + half_itd).max(0.0);

            let node = MinPhaseHrirNode::new(
                next_id,
                dir,
                synth_min_phase_ir(ir_len, left_gain, 0.12),
                synth_min_phase_ir(ir_len, right_gain, 0.12),
                left_delay,
                right_delay,
            )?;
            nodes.push(node);
            next_id += 1;
            az += az_step;
        }
    }

    if include_poles {
        let north_dir = SphericalDirection::new(0.0, 90.0, meta.default_source_radius_m)?;
        nodes.push(MinPhaseHrirNode::new(
            next_id,
            north_dir,
            synth_min_phase_ir(ir_len, 1.0, 0.12),
            synth_min_phase_ir(ir_len, 1.0, 0.12),
            12.0,
            12.0,
        )?);
        next_id += 1;

        let south_dir = SphericalDirection::new(0.0, -90.0, meta.default_source_radius_m)?;
        nodes.push(MinPhaseHrirNode::new(
            next_id,
            south_dir,
            synth_min_phase_ir(ir_len, 0.95, 0.14),
            synth_min_phase_ir(ir_len, 0.95, 0.14),
            12.0,
            12.0,
        )?);
    }

    SofaSphericalGridIndex::from_measurements(meta, nodes)
}

#[test]
fn validates_sofa_metadata_and_chinese_errors() {
    let mut bad_conv = sample_metadata(48_000, 64);
    bad_conv.convention = "MultiSpeakerBRIR".to_string();
    let err = bad_conv.validate().err();
    assert!(matches!(err, Some(SofaHrtfError::InvalidConvention { .. })));
    if let Some(e) = err {
        assert!(e.to_string().contains("SimpleFreeFieldHRIR"));
    }

    let mut bad_sr = sample_metadata(1_000, 64);
    assert!(matches!(
        bad_sr.validate(),
        Err(SofaHrtfError::InvalidSampleRate { hz: 1_000 })
    ));
    bad_sr.nominal_sample_rate_hz = 48_000;
    bad_sr.head_radius_m = 0.01;
    assert!(matches!(
        bad_sr.validate(),
        Err(SofaHrtfError::InvalidHeadRadius { .. })
    ));

    let mut bad_radius = sample_metadata(48_000, 64);
    bad_radius.default_source_radius_m = 0.05;
    assert!(matches!(
        bad_radius.validate(),
        Err(SofaHrtfError::InvalidRadius { .. })
    ));

    let mut bad_ir_len = sample_metadata(48_000, 0);
    bad_ir_len.ir_length_samples = 0;
    assert!(matches!(
        bad_ir_len.validate(),
        Err(SofaHrtfError::InvalidImpulseLength { .. })
    ));

    assert!(matches!(
        SphericalDirection::new(0.0, 95.0, 1.5),
        Err(SofaHrtfError::InvalidElevation { .. })
    ));
    assert!(matches!(
        SphericalDirection::new(f64::NAN, 0.0, 1.5),
        Err(SofaHrtfError::NonFiniteSample { .. })
    ));
    assert!(matches!(
        SphericalDirection::new(0.0, 0.0, -0.5),
        Err(SofaHrtfError::InvalidRadius { .. })
    ));
}

#[test]
fn rejects_empty_duplicate_and_mismatched_nodes() {
    let meta = sample_metadata(48_000, 16);
    assert!(matches!(
        SofaSphericalGridIndex::from_measurements(meta.clone(), Vec::new()),
        Err(SofaHrtfError::EmptyMeasurementGrid)
    ));

    let Ok(dir) = SphericalDirection::new(0.0, 0.0, 1.5) else {
        assert!(false);
        return;
    };
    let Ok(n1) = MinPhaseHrirNode::new(1, dir, vec![1.0; 16], vec![1.0; 16], 4.0, 4.0) else {
        assert!(false);
        return;
    };
    let Ok(n2) = MinPhaseHrirNode::new(2, dir, vec![1.0; 16], vec![1.0; 16], 4.0, 4.0) else {
        assert!(false);
        return;
    };
    assert!(matches!(
        SofaSphericalGridIndex::from_measurements(meta.clone(), vec![n1.clone(), n2.clone()]),
        Err(SofaHrtfError::InsufficientGridVertices { count: 2 })
    ));

    let Ok(n3_dup) = MinPhaseHrirNode::new(1, dir, vec![1.0; 16], vec![1.0; 16], 4.0, 4.0) else {
        assert!(false);
        return;
    };
    assert!(matches!(
        SofaSphericalGridIndex::from_measurements(
            meta.clone(),
            vec![n1.clone(), n2.clone(), n3_dup]
        ),
        Err(SofaHrtfError::DuplicateMeasurementId { id: 1 })
    ));

    let Ok(n3_short) = MinPhaseHrirNode::new(3, dir, vec![1.0; 8], vec![1.0; 16], 4.0, 4.0) else {
        assert!(false);
        return;
    };
    assert!(matches!(
        SofaSphericalGridIndex::from_measurements(meta, vec![n1, n2, n3_short]),
        Err(SofaHrtfError::InvalidImpulseLength {
            measurement_id: 3,
            ..
        })
    ));

    assert!(matches!(
        MinPhaseHrirNode::new(9, dir, vec![f64::INFINITY; 4], vec![0.0; 4], 1.0, 1.0),
        Err(SofaHrtfError::NonFiniteSample { measurement_id: 9 })
    ));
}

#[test]
fn builds_spherical_mesh_and_solves_barycentric_weights() {
    let Ok(grid) = build_synthetic_sofa_grid(48_000, 64, true) else {
        assert!(false);
        return;
    };
    assert_eq!(grid.node_count(), 42);
    assert_eq!(grid.elevation_band_count(), 7);
    assert!(grid.triangle_count() >= 64);
    assert!(grid.has_north_pole_node());
    assert!(grid.has_south_pole_node());
    assert_eq!(
        grid.metadata().coordinate_system,
        SofaCoordinateSystem::SphericalDegMeter
    );
    assert!(grid.node(1).is_some());
    assert!(!grid.triangles().is_empty());

    let Ok(query_dir) = SphericalDirection::new(22.5, 15.0, 1.5) else {
        assert!(false);
        return;
    };
    let cart = query_dir.to_cartesian_m();
    let cart_len = (cart[0] * cart[0] + cart[1] * cart[1] + cart[2] * cart[2]).sqrt();
    assert!((cart_len - 1.5).abs() < 1e-9);

    let Ok(sel) = grid.locate_barycentric(query_dir, InterpolationConfig::default()) else {
        assert!(false);
        return;
    };
    assert_eq!(sel.pole_mode, PoleCapMode::NormalSurface);
    assert!(!sel.fallback_used);
    let w_sum = sel.weights[0] + sel.weights[1] + sel.weights[2];
    assert!((w_sum - 1.0).abs() < 1e-9);
    assert!(sel.weights.iter().all(|w| *w >= 0.0));
    assert!(sel.angular_error_deg < 1.0);
}

#[test]
fn separates_min_phase_hrir_and_pure_itd_interpolation() {
    let Ok(grid) = build_synthetic_sofa_grid(48_000, 64, true) else {
        assert!(false);
        return;
    };
    let Ok(left_dir) = SphericalDirection::new(90.0, 0.0, 1.5) else {
        assert!(false);
        return;
    };
    let req = BinauralEvalRequest {
        direction: left_dir,
        target_sample_rate_hz: 48_000,
        resample_quality: ResampleQuality::StandardSinc32,
        interpolation: InterpolationConfig::default(),
        near_field: NearFieldConfig::for_metadata(grid.metadata()),
        reconstruct_full_phase: true,
    };
    let Ok(res) = grid.evaluate_binaural(&req) else {
        assert!(false);
        return;
    };
    assert!(res.right_delay_samples > res.left_delay_samples);
    assert!((res.itd_samples - 16.0).abs() < 0.25);
    assert!((res.itd_microseconds - (res.itd_samples * 1_000_000.0 / 48_000.0)).abs() < 1e-6);
    assert!(res.left_min_phase_ir[0] > res.right_min_phase_ir[0]);

    let (Some(full_l), Some(full_r)) = (&res.reconstructed_left_ir, &res.reconstructed_right_ir)
    else {
        assert!(false);
        return;
    };
    let onset_l = estimate_onset_delay_samples(full_l, 0.5);
    let onset_r = estimate_onset_delay_samples(full_r, 0.5);
    assert!(onset_r > onset_l + 10.0);
}

#[test]
fn handles_north_and_south_pole_degeneracy_smoothly() {
    let Ok(grid_with_poles) = build_synthetic_sofa_grid(48_000, 48, true) else {
        assert!(false);
        return;
    };
    let Ok(grid_no_poles) = build_synthetic_sofa_grid(48_000, 48, false) else {
        assert!(false);
        return;
    };
    assert!(!grid_no_poles.has_north_pole_node());
    assert!(!grid_no_poles.has_south_pole_node());

    let Ok(n_az0) = SphericalDirection::new(0.0, 90.0, 1.5) else {
        assert!(false);
        return;
    };
    let Ok(n_az137) = SphericalDirection::new(137.0, 90.0, 1.5) else {
        assert!(false);
        return;
    };
    let Ok(s_az45) = SphericalDirection::new(45.0, -89.5, 1.5) else {
        assert!(false);
        return;
    };

    let make_req = |dir: SphericalDirection, meta: &SofaMetadata| BinauralEvalRequest {
        direction: dir,
        target_sample_rate_hz: 48_000,
        resample_quality: ResampleQuality::FastLinear,
        interpolation: InterpolationConfig::default(),
        near_field: NearFieldConfig::for_metadata(meta),
        reconstruct_full_phase: false,
    };

    let Ok(res0) = grid_with_poles.evaluate_binaural(&make_req(n_az0, grid_with_poles.metadata()))
    else {
        assert!(false);
        return;
    };
    let Ok(res137) =
        grid_with_poles.evaluate_binaural(&make_req(n_az137, grid_with_poles.metadata()))
    else {
        assert!(false);
        return;
    };
    assert_eq!(res0.selection.pole_mode, PoleCapMode::NorthPoleCap);
    assert_eq!(res137.selection.pole_mode, PoleCapMode::NorthPoleCap);
    assert!(res0.itd_samples.abs() < 1e-6);
    assert!(res137.itd_samples.abs() < 1e-6);
    assert!((res0.left_min_phase_ir[0] - res137.left_min_phase_ir[0]).abs() < 1e-6);

    let Ok(res_south) =
        grid_no_poles.evaluate_binaural(&make_req(s_az45, grid_no_poles.metadata()))
    else {
        assert!(false);
        return;
    };
    assert_eq!(res_south.selection.pole_mode, PoleCapMode::SouthPoleCap);
    assert!(res_south.itd_samples.abs() < 0.15);
    let Ok(s_exact) = SphericalDirection::new(45.0, -90.0, 1.5) else {
        assert!(false);
        return;
    };
    let Ok(res_south_exact) =
        grid_no_poles.evaluate_binaural(&make_req(s_exact, grid_no_poles.metadata()))
    else {
        assert!(false);
        return;
    };
    assert!(res_south_exact.itd_samples.abs() < 1e-6);
    assert!(
        res_south
            .diagnostics
            .iter()
            .any(|d| d.code == "POLE_CAP_STABILIZED")
    );
}

#[test]
fn applies_near_field_distance_attenuation_and_head_shadow_compensation() {
    let Ok(grid) = build_synthetic_sofa_grid(48_000, 64, true) else {
        assert!(false);
        return;
    };
    let nf_cfg = NearFieldConfig::for_metadata(grid.metadata());

    let Ok(near_left) = SphericalDirection::new(90.0, 0.0, 0.30) else {
        assert!(false);
        return;
    };
    let Ok(far_left) = SphericalDirection::new(90.0, 0.0, 1.50) else {
        assert!(false);
        return;
    };

    let Ok(near_comp) = compute_near_field_compensation(near_left, nf_cfg, 48_000) else {
        assert!(false);
        return;
    };
    let Ok(far_comp) = compute_near_field_compensation(far_left, nf_cfg, 48_000) else {
        assert!(false);
        return;
    };

    assert!(near_comp.is_near_field_active);
    assert!(!far_comp.is_near_field_active);
    assert!(near_comp.distance_gain_db > 10.0);
    assert!(near_comp.left_ear_distance_m < near_comp.right_ear_distance_m);
    assert!(near_comp.left_ear_gain_linear > near_comp.right_ear_gain_linear);
    assert!(near_comp.ild_enhancement_db > 3.0);
    assert!(near_comp.contralateral_shadow_cutoff_hz < 8_000.0);

    let req_near = BinauralEvalRequest {
        direction: near_left,
        target_sample_rate_hz: 48_000,
        resample_quality: ResampleQuality::FastLinear,
        interpolation: InterpolationConfig::default(),
        near_field: nf_cfg,
        reconstruct_full_phase: false,
    };
    let req_far = BinauralEvalRequest {
        direction: far_left,
        target_sample_rate_hz: 48_000,
        resample_quality: ResampleQuality::FastLinear,
        interpolation: InterpolationConfig::default(),
        near_field: nf_cfg,
        reconstruct_full_phase: false,
    };
    let Ok(out_near) = grid.evaluate_binaural(&req_near) else {
        assert!(false);
        return;
    };
    let Ok(out_far) = grid.evaluate_binaural(&req_far) else {
        assert!(false);
        return;
    };
    assert!(out_near.left_min_phase_ir[0] > out_far.left_min_phase_ir[0] * 4.0);
    assert!(
        out_near
            .diagnostics
            .iter()
            .any(|d| d.code == "NEAR_FIELD_COMPENSATION_ACTIVE")
    );
}

#[test]
fn plans_and_executes_resampling_for_sample_rate_mismatch() {
    let Ok(pass_plan) = plan_resampling(48_000, 48_000, 128, ResampleQuality::StandardSinc32)
    else {
        assert!(false);
        return;
    };
    assert_eq!(pass_plan.action, ResampleAction::PassThrough);
    assert_eq!(pass_plan.ratio_num, 1);
    assert_eq!(pass_plan.ratio_den, 1);
    assert_eq!(pass_plan.target_ir_len, 128);
    assert!(pass_plan.anti_aliasing_cutoff_hz.is_none());

    let Ok(up_plan) = plan_resampling(44_100, 96_000, 128, ResampleQuality::HighPrecisionSinc64)
    else {
        assert!(false);
        return;
    };
    assert_eq!(up_plan.action, ResampleAction::Upsample);
    assert_eq!(up_plan.ratio_num, 320);
    assert_eq!(up_plan.ratio_den, 147);
    assert!(up_plan.target_ir_len > 250);
    assert!(
        up_plan
            .diagnostics
            .iter()
            .any(|d| d.code == "SR_MISMATCH_UPSAMPLE")
    );

    let Ok(down_plan) = plan_resampling(96_000, 48_000, 128, ResampleQuality::StandardSinc32)
    else {
        assert!(false);
        return;
    };
    assert_eq!(down_plan.action, ResampleAction::Downsample);
    assert_eq!(down_plan.ratio_num, 1);
    assert_eq!(down_plan.ratio_den, 2);
    assert_eq!(down_plan.target_ir_len, 64);
    assert!(down_plan.anti_aliasing_cutoff_hz.is_some());

    let src_ir = synth_min_phase_ir(128, 1.0, 0.08);
    let Ok(down_ir) = resample_hrir_with_plan(&src_ir, &down_plan) else {
        assert!(false);
        return;
    };
    assert_eq!(down_ir.len(), 64);
    assert!(down_ir.iter().all(|v| v.is_finite()));

    let Ok(extreme_plan) = plan_resampling(192_000, 22_050, 64, ResampleQuality::FastLinear) else {
        assert!(false);
        return;
    };
    assert!(
        extreme_plan
            .diagnostics
            .iter()
            .any(|d| d.severity == DiagnosticSeverity::Critical)
    );
    assert!(matches!(
        plan_resampling(48_000, 48_000, 0, ResampleQuality::FastLinear),
        Err(SofaHrtfError::InvalidResampleConfig { .. })
    ));
}

#[test]
fn verifies_solid_angle_degenerate_triangle_and_error_display_variants() {
    let a = [1.0, 0.0, 0.0];
    let b = [0.0, 1.0, 0.0];
    let c = [0.0, 0.0, 1.0];
    let octant_sr = spherical_triangle_solid_angle(a, b, c);
    assert!((octant_sr - std::f64::consts::FRAC_PI_2).abs() < 1e-9);

    let w = solve_spherical_barycentric(
        [
            1.0 / 3.0_f64.sqrt(),
            1.0 / 3.0_f64.sqrt(),
            1.0 / 3.0_f64.sqrt(),
        ],
        a,
        b,
        c,
    );
    assert!(w.is_some());
    if let Some(weights) = w {
        for v in weights {
            assert!((v - (1.0 / 3.0)).abs() < 1e-9);
        }
    }
    assert!(solve_spherical_barycentric([1.0, 0.0, 0.0], a, a, b).is_none());

    let deg_err = SofaHrtfError::DegenerateTriangle { ids: [1, 2, 3] };
    assert!(deg_err.to_string().contains("退化"));
    let unresolved = SofaHrtfError::TargetDirectionUnresolved;
    assert!(unresolved.to_string().contains("目标方向"));
}
