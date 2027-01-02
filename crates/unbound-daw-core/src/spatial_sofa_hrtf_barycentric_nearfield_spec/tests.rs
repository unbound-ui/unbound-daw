use super::{
    BarycentricMatchKind, BarycentricWeightMode, CacheEvictionReason, CrossfadeCurve,
    CrossfadePhase, CrossfadePolicy, CrossfadeState, HrtfCacheBudget, HrtfCacheKey,
    HrtfPartitionCache, ItdExtractionPolicy, NearFieldCompensationConfig, SofaConvention,
    SofaCoordinateSystem, SofaDatasetSpec, SofaGridPolicy, SofaHrtfBarycentricEngine,
    SofaHrtfError, SofaMeasurementPoint, SpatialSourceQuery, SphericalCoord,
    apply_stereo_crossfade, build_spherical_delaunay, compute_lagrange4_taps,
    compute_nearfield_compensation, decompose_min_phase_hrir, estimate_woodworth_itd_samples,
    evaluate_crossfade_weights, interpolate_hrtf_kernel, plan_block_crossfade,
    query_barycentric_weights, validate_sofa_grid,
};
use std::collections::BTreeMap;

fn synth_delayed_hrir(ir_length: usize, delay_samples: f64, gain: f64) -> Vec<f64> {
    let mut ir = vec![0.0; ir_length];
    let center = delay_samples.max(2.0);
    for (i, sample) in ir.iter_mut().enumerate() {
        let t = (i as f64) - center;
        let sinc = if t.abs() < 1.0e-9 {
            1.0
        } else {
            let x = core::f64::consts::PI * t * 0.75;
            x.sin() / x
        };
        *sample = gain * sinc * (-0.18 * t.abs()).exp();
    }
    ir
}

fn build_synthetic_sofa_dataset(sample_rate_hz: u32, ir_length: usize) -> SofaDatasetSpec {
    let mut points = Vec::new();
    let mut next_id = 1u32;
    let rings: [(f64, usize); 5] = [(90.0, 1), (45.0, 8), (0.0, 12), (-45.0, 8), (-90.0, 1)];
    for (el, count) in rings {
        for k in 0..count {
            let az = if count == 1 {
                0.0
            } else {
                -180.0 + (360.0 * (k as f64)) / (count as f64)
            };
            let pos = SphericalCoord {
                azimuth_deg: az,
                elevation_deg: el,
                radius_m: 1.5,
            };
            let itd = match estimate_woodworth_itd_samples(az, el, 0.0875, 343.0, sample_rate_hz) {
                Ok(v) => v,
                Err(_) => 0.0,
            };
            let uv = pos.to_unit_vec3();
            points.push(SofaMeasurementPoint {
                measurement_id: next_id,
                position: pos,
                left_ir: synth_delayed_hrir(
                    ir_length,
                    (16.0 - 0.5 * itd).max(3.0),
                    (0.75 + 0.2 * uv.y).clamp(0.4, 1.0),
                ),
                right_ir: synth_delayed_hrir(
                    ir_length,
                    (16.0 + 0.5 * itd).max(3.0),
                    (0.75 - 0.2 * uv.y).clamp(0.4, 1.0),
                ),
            });
            next_id += 1;
        }
    }
    SofaDatasetSpec {
        dataset_name: String::from("SOFA-合成自由场标准球网"),
        convention: SofaConvention::SimpleFreeFieldHrir,
        coordinate_system: SofaCoordinateSystem::SphericalDegMeter,
        sample_rate_hz,
        ir_length,
        head_radius_m: 0.0875,
        speed_of_sound_mps: 343.0,
        nominal_radius_m: 1.5,
        measurements: points,
    }
}

#[test]
fn sofa_grid_validation_passes_on_valid_sphere_and_fingerprint_is_deterministic() {
    let dataset = build_synthetic_sofa_dataset(48000, 128);
    let (Ok(r1), Ok(r2)) = (
        validate_sofa_grid(&dataset, SofaGridPolicy::default()),
        validate_sofa_grid(&dataset, SofaGridPolicy::default()),
    ) else {
        assert!(false, "SOFA 标准网格校验失败");
        return;
    };
    assert_eq!(r1.measurement_count, 30);
    assert_eq!(r1.dataset_fingerprint, r2.dataset_fingerprint);
    assert!(r1.has_upper_pole_coverage && r1.has_lower_pole_coverage);
    assert!(r1.min_nearest_neighbor_deg > 20.0);
}

#[test]
fn sofa_grid_validation_rejects_duplicate_angle_and_shell_tolerance_with_zh_errors() {
    let mut dataset = build_synthetic_sofa_dataset(48000, 128);
    let mut dup = dataset.measurements[5].clone();
    dup.measurement_id = 999;
    dup.position.azimuth_deg += 0.01;
    dataset.measurements.push(dup);
    let err = validate_sofa_grid(&dataset, SofaGridPolicy::default());
    assert!(matches!(err, Err(SofaHrtfError::DuplicateAngularPoint(..))));
    if let Err(e) = err {
        assert!(e.message_zh().contains("球面角距"));
    }

    let mut shell_bad = build_synthetic_sofa_dataset(48000, 128);
    shell_bad.measurements[2].position.radius_m = 2.1;
    let err2 = validate_sofa_grid(&shell_bad, SofaGridPolicy::default());
    assert!(matches!(
        err2,
        Err(SofaHrtfError::RadiusOutOfShellTolerance(..))
    ));
    if let Err(e) = err2 {
        assert!(e.message_zh().contains("径向偏差"));
    }
}

#[test]
fn spherical_delaunay_satisfies_euler_and_empty_circumcap_property() {
    let dataset = build_synthetic_sofa_dataset(48000, 128);
    let Ok(mesh) = build_spherical_delaunay(&dataset) else {
        assert!(false, "球面 Delaunay 构网失败");
        return;
    };
    assert!(mesh.is_closed_sphere);
    assert_eq!(mesh.euler_characteristic, 2);
    assert!(mesh.delaunay_empty_cap_verified);
    assert_eq!(mesh.triangles.len(), 2 * mesh.vertices.len() - 4);
}

#[test]
fn barycentric_weights_sum_to_one_across_both_modes_and_exact_vertex_snaps() {
    let dataset = build_synthetic_sofa_dataset(48000, 128);
    let Ok(mesh) = build_spherical_delaunay(&dataset) else {
        assert!(false, "球面 Delaunay 构网失败");
        return;
    };
    let (Ok(p), Ok(s)) = (
        query_barycentric_weights(
            &mesh,
            22.5,
            18.0,
            BarycentricWeightMode::PlanarRayProjection,
            0.05,
        ),
        query_barycentric_weights(
            &mesh,
            22.5,
            18.0,
            BarycentricWeightMode::SphericalSolidAngle,
            0.05,
        ),
    ) else {
        assert!(false, "重心权重查询失败");
        return;
    };
    assert_eq!(p.match_kind, BarycentricMatchKind::InteriorTriangle);
    assert_eq!(s.match_kind, BarycentricMatchKind::InteriorTriangle);
    assert_eq!(p.measurement_ids, s.measurement_ids);
    assert!((p.weights.iter().sum::<f64>() - 1.0).abs() < 1.0e-9);
    assert!((s.weights.iter().sum::<f64>() - 1.0).abs() < 1.0e-9);

    let Ok(snap) = query_barycentric_weights(
        &mesh,
        0.0,
        90.0,
        BarycentricWeightMode::PlanarRayProjection,
        0.1,
    ) else {
        assert!(false, "顶点吸附查询失败");
        return;
    };
    assert_eq!(snap.match_kind, BarycentricMatchKind::ExactVertex);
    assert!((snap.weights[0] - 1.0).abs() < 1.0e-12);
}

#[test]
fn min_phase_decomposition_preserves_energy_and_separates_itd_accurately() {
    let dataset = build_synthetic_sofa_dataset(48000, 128);
    let Some(point) = dataset.measurements.iter().find(|p| {
        (p.position.azimuth_deg - 90.0).abs() < 1.0 && p.position.elevation_deg.abs() < 1.0
    }) else {
        assert!(false, "未找到正左方 90 度测量点");
        return;
    };
    let Ok(d) = decompose_min_phase_hrir(
        point,
        dataset.sample_rate_hz,
        dataset.head_radius_m,
        dataset.speed_of_sound_mps,
        ItdExtractionPolicy::CrossCorrelationPeak {
            max_lag_samples: 48,
        },
    ) else {
        assert!(false, "最小相位分解失败");
        return;
    };
    assert!(d.left_energy_ratio > 0.85 && d.left_energy_ratio < 1.15);
    assert!(d.right_energy_ratio > 0.85 && d.right_energy_ratio < 1.15);
    assert!(d.itd_samples > 20.0 && d.itd_samples < 45.0);

    let Ok(lag) = compute_lagrange4_taps(3.35) else {
        assert!(false, "Lagrange 分数延迟系数计算失败");
        return;
    };
    assert!((lag.taps.iter().sum::<f64>() - 1.0).abs() < 1.0e-12);
}

#[test]
fn separated_interpolation_blends_min_phase_and_itd_without_comb_cancellation() {
    let dataset = build_synthetic_sofa_dataset(48000, 128);
    let Ok(mesh) = build_spherical_delaunay(&dataset) else {
        return;
    };
    let mut decomps = BTreeMap::new();
    for p in &dataset.measurements {
        if let Ok(d) = decompose_min_phase_hrir(
            p,
            48000,
            dataset.head_radius_m,
            dataset.speed_of_sound_mps,
            ItdExtractionPolicy::WoodworthSphericalModel,
        ) {
            decomps.insert(p.measurement_id, d);
        }
    }
    let Ok(bary) = query_barycentric_weights(
        &mesh,
        45.0,
        15.0,
        BarycentricWeightMode::SphericalSolidAngle,
        0.05,
    ) else {
        return;
    };
    let Ok(kernel) = interpolate_hrtf_kernel(&decomps, bary, 45.0, 15.0, 48000) else {
        assert!(false, "分离插值失败");
        return;
    };
    assert!(kernel.min_phase_left.iter().map(|v| v * v).sum::<f64>() > 0.1);
    assert!(kernel.min_phase_right.iter().map(|v| v * v).sum::<f64>() > 0.1);
    assert!(kernel.itd_micros > 150.0);
}

#[test]
fn nearfield_compensation_boosts_ipsilateral_low_freq_ild_and_bypasses_farfield() {
    let cfg = NearFieldCompensationConfig::default();
    let Ok(far) = compute_nearfield_compensation(90.0, 0.0, 1.5, cfg) else {
        return;
    };
    assert!(!far.is_nearfield);
    assert_eq!(far.low_freq_ild_boost_db, 0.0);
    assert_eq!(far.left.biquad.b0, 1.0);

    let Ok(near) = compute_nearfield_compensation(90.0, 0.0, 0.25, cfg) else {
        return;
    };
    assert!(near.is_nearfield && !near.distance_clamped);
    assert!(near.low_freq_ild_boost_db > 3.0);
    assert!(near.left.low_freq_shelf_db > near.right.low_freq_shelf_db);
    assert!(near.band_points[0].ild_delta_db.abs() > near.band_points[8].ild_delta_db.abs() * 10.0);

    let Ok(clamped) = compute_nearfield_compensation(90.0, 0.0, 0.05, cfg) else {
        return;
    };
    assert!(clamped.distance_clamped);
    assert_eq!(clamped.effective_distance_m, cfg.min_safe_distance_m);
}

#[test]
fn partition_cache_enforces_lru_eviction_and_protects_pinned_bed_entries() {
    let dataset = build_synthetic_sofa_dataset(48000, 128);
    let Ok(mesh) = build_spherical_delaunay(&dataset) else {
        return;
    };
    let mut decomps = BTreeMap::new();
    for p in &dataset.measurements {
        if let Ok(d) = decompose_min_phase_hrir(
            p,
            48000,
            0.0875,
            343.0,
            ItdExtractionPolicy::WoodworthSphericalModel,
        ) {
            decomps.insert(p.measurement_id, d);
        }
    }
    let budget = HrtfCacheBudget {
        max_entries: 2,
        max_memory_bytes: 32 * 1024,
        partition_size: 128,
        angular_quantization_deg: 2.5,
        complex_scalar_bytes: 8,
    };
    let Ok(mut cache) = HrtfPartitionCache::new(budget) else {
        return;
    };
    let make = |az: f64| {
        let b = query_barycentric_weights(
            &mesh,
            az,
            0.0,
            BarycentricWeightMode::PlanarRayProjection,
            0.05,
        )
        .ok()?;
        let k = interpolate_hrtf_kernel(&decomps, b, az, 0.0, 48000).ok()?;
        let nf =
            compute_nearfield_compensation(az, 0.0, 0.8, NearFieldCompensationConfig::default())
                .ok()?;
        let key = HrtfCacheKey::from_spatial(az, 0.0, 0.8, 2.5, 48000, 128, 1.0).ok()?;
        Some((key, k, nf))
    };
    let (Some((k1, kern1, nf1)), Some((k2, kern2, nf2)), Some((k3, kern3, nf3))) =
        (make(30.0), make(-30.0), make(110.0))
    else {
        assert!(false, "构造缓存测试条目失败");
        return;
    };
    assert!(cache.insert(k1, kern1, nf1, true).is_ok());
    assert!(cache.insert(k2, kern2, nf2, false).is_ok());
    let Ok(evictions) = cache.insert(k3, kern3, nf3, false) else {
        assert!(false, "LRU 淘汰插入失败");
        return;
    };
    assert_eq!(evictions.len(), 1);
    assert_eq!(evictions[0].evicted_key, k2);
    assert_eq!(evictions[0].reason, CacheEvictionReason::EntryCountExceeded);
    assert!(cache.get(k1).is_some());
    assert!(cache.get(k2).is_none());
    assert!(cache.get(k3).is_some());
}

#[test]
fn partition_cache_reports_zh_error_when_pinned_entries_exhaust_budget() {
    let dataset = build_synthetic_sofa_dataset(48000, 128);
    let Ok(mesh) = build_spherical_delaunay(&dataset) else {
        return;
    };
    let mut decomps = BTreeMap::new();
    for p in &dataset.measurements {
        if let Ok(d) = decompose_min_phase_hrir(
            p,
            48000,
            0.0875,
            343.0,
            ItdExtractionPolicy::WoodworthSphericalModel,
        ) {
            decomps.insert(p.measurement_id, d);
        }
    }
    let budget = HrtfCacheBudget {
        max_entries: 1,
        max_memory_bytes: 16 * 1024,
        partition_size: 128,
        angular_quantization_deg: 2.5,
        complex_scalar_bytes: 8,
    };
    let Ok(mut cache) = HrtfPartitionCache::new(budget) else {
        return;
    };
    let Ok(b1) = query_barycentric_weights(
        &mesh,
        15.0,
        0.0,
        BarycentricWeightMode::PlanarRayProjection,
        0.05,
    ) else {
        return;
    };
    let Ok(k1_kern) = interpolate_hrtf_kernel(&decomps, b1, 15.0, 0.0, 48000) else {
        return;
    };
    let Ok(nf1) =
        compute_nearfield_compensation(15.0, 0.0, 1.2, NearFieldCompensationConfig::default())
    else {
        return;
    };
    let (Ok(key1), Ok(key2)) = (
        HrtfCacheKey::from_spatial(15.0, 0.0, 1.2, 2.5, 48000, 128, 1.0),
        HrtfCacheKey::from_spatial(-60.0, 0.0, 1.2, 2.5, 48000, 128, 1.0),
    ) else {
        return;
    };
    assert!(
        cache
            .insert(key1, k1_kern.clone(), nf1.clone(), true)
            .is_ok()
    );
    let overflow = cache.insert(key2, k1_kern, nf1, false);
    assert!(matches!(
        overflow,
        Err(SofaHrtfError::BudgetExceededByPinnedEntries(..))
    ));
    if let Err(e) = overflow {
        assert!(e.message_zh().contains("常驻锁定条目"));
    }
}

#[test]
fn crossfade_equal_power_preserves_unity_power_and_coalesces_rapid_moves() {
    for step in 0..=10 {
        let (wo, wn) =
            evaluate_crossfade_weights(CrossfadeCurve::EqualPowerSinCos, (step as f64) / 10.0);
        assert!((wo * wo + wn * wn - 1.0).abs() < 1.0e-12);
    }
    let policy = CrossfadePolicy {
        block_size: 64,
        min_crossfade_blocks: 1,
        max_crossfade_blocks: 2,
        angular_trigger_deg: 2.0,
        itd_trigger_samples: 0.25,
        distance_trigger_m: 0.05,
        rapid_motion_deg_per_block: 10.0,
        curve: CrossfadeCurve::EqualPowerSinCos,
        max_seamless_step_delta: 0.2,
    };
    let (Ok(pos0), Ok(pos1), Ok(pos2)) = (
        SphericalCoord::new(0.0, 0.0, 1.0),
        SphericalCoord::new(30.0, 0.0, 0.6),
        SphericalCoord::new(60.0, 10.0, 0.4),
    ) else {
        return;
    };
    let (Ok(k0), Ok(k1), Ok(k2)) = (
        HrtfCacheKey::from_spatial(0.0, 0.0, 1.0, 2.5, 48000, 128, 1.0),
        HrtfCacheKey::from_spatial(30.0, 0.0, 0.6, 2.5, 48000, 128, 1.0),
        HrtfCacheKey::from_spatial(60.0, 10.0, 0.4, 2.5, 48000, 128, 1.0),
    ) else {
        return;
    };
    let mut state = CrossfadeState {
        phase: CrossfadePhase::Steady,
        active_key: k0,
        target_key: None,
        pending_key: None,
        active_position: pos0,
        active_itd_samples: 0.0,
        blocks_elapsed: 0,
        total_span_blocks: 0,
    };
    let Ok(plan1) = plan_block_crossfade(&mut state, k1, pos1, 12.0, policy) else {
        return;
    };
    assert!(plan1.triggered && plan1.span_blocks == 2);
    let Ok(plan2) = plan_block_crossfade(&mut state, k2, pos2, 24.0, policy) else {
        return;
    };
    assert!(plan2.coalesced_pending_update && state.phase == CrossfadePhase::DeferredPending);

    let buf = vec![0.5; 64];
    let Ok(r1) = apply_stereo_crossfade(&mut state, &buf, &buf, &buf, &buf, policy, pos1, 12.0)
    else {
        return;
    };
    assert!(r1.is_seamless && !r1.completed_after_block);
    let Ok(r2) = apply_stereo_crossfade(&mut state, &buf, &buf, &buf, &buf, policy, pos1, 12.0)
    else {
        return;
    };
    assert!(r2.completed_after_block && state.active_key == k1 && state.target_key == Some(k2));
}

#[test]
fn end_to_end_engine_coordinates_barycentric_nearfield_cache_and_crossfade() {
    let dataset = build_synthetic_sofa_dataset(48000, 128);
    let Ok(mut engine) = SofaHrtfBarycentricEngine::build(
        &dataset,
        SofaGridPolicy::default(),
        ItdExtractionPolicy::LeadingEdgeThresholdDb { relative_db: -12.0 },
        BarycentricWeightMode::SphericalSolidAngle,
        NearFieldCompensationConfig::default(),
        HrtfCacheBudget::default(),
        CrossfadePolicy::default(),
    ) else {
        assert!(false, "端到端引擎构建失败");
        return;
    };
    let q1 = SpatialSourceQuery {
        source_id: 7,
        azimuth_deg: 35.0,
        elevation_deg: 10.0,
        distance_m: 0.45,
        pin_in_cache: false,
    };
    let Ok(s1) = engine.resolve_source_step(q1) else {
        return;
    };
    assert!(
        !s1.cache_hit
            && s1.is_nearfield
            && s1.low_freq_ild_boost_db > 0.5
            && !s1.crossfade_plan.triggered
    );
    let Ok(s2) = engine.resolve_source_step(q1) else {
        return;
    };
    assert!(s2.cache_hit && s2.telemetry.hit_count == 1);
    let q3 = SpatialSourceQuery {
        source_id: 7,
        azimuth_deg: -45.0,
        elevation_deg: 20.0,
        distance_m: 0.35,
        pin_in_cache: false,
    };
    let Ok(s3) = engine.resolve_source_step(q3) else {
        return;
    };
    assert!(!s3.cache_hit && s3.crossfade_plan.triggered && s3.low_freq_ild_boost_db < -0.5);
    assert_ne!(engine.summary_digest(), 0);
}
