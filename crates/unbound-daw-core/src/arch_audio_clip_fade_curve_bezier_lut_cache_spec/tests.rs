use super::{
    BezierControlPoints, CachePolicyConfig, EvictionPolicy, FadeCacheError, FadeDirection,
    FadeLutCache, FadeLutEntry, FadePreset, InterpolationMode, LutBuildConfig,
};

#[test]
fn test_presets_and_control_point_accessors() {
    let presets = [
        FadePreset::Linear,
        FadePreset::EqualPower,
        FadePreset::Logarithmic,
        FadePreset::Exponential,
        FadePreset::SCurve,
        FadePreset::SlowStart,
        FadePreset::FastStart,
    ];
    for preset in presets {
        let pts = match BezierControlPoints::from_preset(preset) {
            Ok(v) => v,
            Err(err) => panic_free_fail(&format!("预设解析失败：{err}")),
        };
        assert!((0.0..=1.0).contains(&pts.p1x()));
        assert!((0.0..=1.0).contains(&pts.p1y()));
        assert!((0.0..=1.0).contains(&pts.p2x()));
        assert!((0.0..=1.0).contains(&pts.p2y()));
        assert!(pts.is_monotonic_y(64));
    }

    let custom_err = BezierControlPoints::from_preset(FadePreset::Custom);
    assert_eq!(custom_err, Err(FadeCacheError::CustomPresetRequiresPoints));
    assert!(
        BezierControlPoints::from_preset(FadePreset::Custom)
            .err()
            .map(|e| e.to_string().contains("自定义"))
            .unwrap_or(false)
    );
}

fn panic_free_fail(msg: &str) -> ! {
    eprintln!("{msg}");
    std::process::abort()
}

#[test]
fn test_invalid_control_points_and_error_display() {
    let cases = [
        BezierControlPoints::new(-0.1, 0.2, 0.8, 0.9),
        BezierControlPoints::new(0.2, 1.1, 0.8, 0.9),
        BezierControlPoints::new(0.2, 0.3, f64::NAN, 0.9),
        BezierControlPoints::new(0.2, 0.3, 0.8, f64::INFINITY),
    ];
    for case in cases {
        let err = match case {
            Ok(_) => panic_free_fail("预期控制点非法应返回错误"),
            Err(e) => e,
        };
        assert!(matches!(err, FadeCacheError::InvalidControlPoint { .. }));
        assert!(err.to_string().contains("贝塞尔控制点"));
    }

    let mut cfg = LutBuildConfig::default_config();
    cfg.table_size = 1;
    assert!(matches!(
        cfg.validate(),
        Err(FadeCacheError::InvalidTableSize { size: 1 })
    ));

    cfg = LutBuildConfig::default_config();
    cfg.precision_scale = 50;
    assert!(matches!(
        cfg.validate(),
        Err(FadeCacheError::InvalidPrecisionScale { scale: 50 })
    ));

    cfg = LutBuildConfig::default_config();
    cfg.newton_max_iters = 0;
    assert_eq!(cfg.validate(), Err(FadeCacheError::InvalidNewtonConfig));

    let bad_policy = CachePolicyConfig {
        max_entries: 0,
        max_memory_bytes: 1024,
        eviction_policy: EvictionPolicy::Lru,
    };
    assert_eq!(
        bad_policy.validate(),
        Err(FadeCacheError::InvalidCachePolicy)
    );
}

#[test]
fn test_bezier_solver_and_derivative_boundaries() {
    let pts = match BezierControlPoints::from_preset(FadePreset::SCurve) {
        Ok(v) => v,
        Err(err) => panic_free_fail(&format!("构建曲线失败：{err}")),
    };
    assert!((pts.sample_derivative_x(0.5)) > 0.0);
    let y0 = match pts.solve_y_for_x(0.0, 24, 1e-9) {
        Ok(v) => v,
        Err(err) => panic_free_fail(&format!("求解 x=0 失败：{err}")),
    };
    let y1 = match pts.solve_y_for_x(1.0, 24, 1e-9) {
        Ok(v) => v,
        Err(err) => panic_free_fail(&format!("求解 x=1 失败：{err}")),
    };
    let y_mid = match pts.solve_y_for_x(0.5, 24, 1e-9) {
        Ok(v) => v,
        Err(err) => panic_free_fail(&format!("求解 x=0.5 失败：{err}")),
    };
    assert!((y0 - 0.0).abs() < 1e-9);
    assert!((y1 - 1.0).abs() < 1e-9);
    assert!((y_mid - 0.5).abs() < 1e-5);

    assert!(matches!(
        pts.solve_y_for_x(1.5, 24, 1e-9),
        Err(FadeCacheError::InvalidNormalizedPosition { .. })
    ));
    assert_eq!(
        pts.solve_y_for_x(0.5, 0, 1e-9),
        Err(FadeCacheError::InvalidNewtonConfig)
    );
}

#[test]
fn test_build_lut_sample_and_apply_buffer() {
    let pts = match BezierControlPoints::from_preset(FadePreset::Linear) {
        Ok(v) => v,
        Err(err) => panic_free_fail(&format!("预设失败：{err}")),
    };
    let cfg = LutBuildConfig {
        table_size: 128,
        precision_scale: 10_000,
        newton_max_iters: 24,
        newton_tolerance: 1e-9,
        enforce_monotonic_y: true,
        interpolation: InterpolationMode::Linear,
    };
    let fade_in = match FadeLutEntry::build(pts, FadeDirection::FadeIn, &cfg, 1) {
        Ok(v) => v,
        Err(err) => panic_free_fail(&format!("构建淡入 LUT 失败：{err}")),
    };
    assert_eq!(fade_in.samples().len(), 128);
    assert_eq!(fade_in.direction(), FadeDirection::FadeIn);
    assert_eq!(fade_in.interpolation(), InterpolationMode::Linear);
    assert_eq!(fade_in.hit_count(), 1);
    assert_eq!(fade_in.last_access_tick(), 1);
    assert!(fade_in.memory_bytes() > 0);
    assert!(fade_in.max_abs_error() < 0.01);
    assert!(fade_in.verify_endpoints().is_ok());

    let mid_gain = match fade_in.sample_gain(0.5) {
        Ok(v) => v,
        Err(err) => panic_free_fail(&format!("采样失败：{err}")),
    };
    assert!((mid_gain - 0.5).abs() < 0.02);
    assert!(matches!(
        fade_in.sample_gain(-0.01),
        Err(FadeCacheError::InvalidNormalizedPosition { .. })
    ));

    let mut buffer = [1.0_f32; 5];
    if let Err(err) = fade_in.apply_to_buffer(&mut buffer, 0.0, 1.0) {
        panic_free_fail(&format!("应用淡变失败：{err}"));
    }
    assert!(buffer[0].abs() < 1e-3);
    assert!((buffer[2] - 0.5).abs() < 0.03);
    assert!((buffer[4] - 1.0).abs() < 1e-3);

    let mut single = [2.0_f32];
    assert!(fade_in.apply_to_buffer(&mut single, 0.5, 1.0).is_ok());
    assert!((single[0] - 1.0).abs() < 0.05);

    let mut empty: [f32; 0] = [];
    assert!(fade_in.apply_to_buffer(&mut empty, 0.0, 1.0).is_ok());

    assert!(matches!(
        fade_in.apply_to_buffer(&mut buffer, -0.5, 1.0),
        Err(FadeCacheError::InvalidNormalizedPosition { .. })
    ));
    assert!(matches!(
        fade_in.apply_to_buffer(&mut buffer, 0.0, 1.2),
        Err(FadeCacheError::InvalidNormalizedPosition { .. })
    ));
}

#[test]
fn test_nearest_interpolation_and_crossfade() {
    let pts = match BezierControlPoints::from_preset(FadePreset::EqualPower) {
        Ok(v) => v,
        Err(err) => panic_free_fail(&format!("预设失败：{err}")),
    };
    let cfg = LutBuildConfig {
        table_size: 64,
        precision_scale: 10_000,
        newton_max_iters: 24,
        newton_tolerance: 1e-9,
        enforce_monotonic_y: true,
        interpolation: InterpolationMode::Nearest,
    };
    let xfade_in = match FadeLutEntry::build(pts, FadeDirection::CrossfadeIn, &cfg, 1) {
        Ok(v) => v,
        Err(err) => panic_free_fail(&format!("构建交叉淡入失败：{err}")),
    };
    let xfade_out = match FadeLutEntry::build(pts, FadeDirection::CrossfadeOut, &cfg, 2) {
        Ok(v) => v,
        Err(err) => panic_free_fail(&format!("构建交叉淡出失败：{err}")),
    };
    assert!(xfade_in.verify_endpoints().is_ok());
    assert!(xfade_out.verify_endpoints().is_ok());

    let buf_in = [1.0_f32; 4];
    let buf_out = [1.0_f32; 4];
    let mut output = [0.0_f32; 4];
    if let Err(err) = xfade_in.apply_crossfade(&xfade_out, &buf_in, &buf_out, &mut output) {
        panic_free_fail(&format!("交叉淡变失败：{err}"));
    }
    assert!((output[0] - 1.0).abs() < 1e-3);
    assert!((output[3] - 1.0).abs() < 1e-3);

    let mut bad_output = [0.0_f32; 3];
    assert_eq!(
        xfade_in.apply_crossfade(&xfade_out, &buf_in, &buf_out, &mut bad_output),
        Err(FadeCacheError::BufferLengthMismatch)
    );

    let imbalance_err = xfade_in.verify_equal_power_balance(&xfade_out, 0.0001);
    assert!(matches!(
        imbalance_err,
        Err(FadeCacheError::CrossfadePowerImbalance { .. })
    ));
    assert!(xfade_in.verify_equal_power_balance(&xfade_out, 1.0).is_ok());
}

#[test]
fn test_cache_hit_miss_pin_and_eviction_policies() {
    let policy = CachePolicyConfig {
        max_entries: 2,
        max_memory_bytes: 64 * 1024,
        eviction_policy: EvictionPolicy::Lru,
    };
    let mut cache = match FadeLutCache::new(policy) {
        Ok(v) => v,
        Err(err) => panic_free_fail(&format!("初始化缓存失败：{err}")),
    };
    assert_eq!(cache.policy(), policy);
    assert_eq!(cache.stats().hit_rate(), 0.0);

    let cfg = LutBuildConfig::default_config();
    let lin = match BezierControlPoints::from_preset(FadePreset::Linear) {
        Ok(v) => v,
        Err(err) => panic_free_fail(&format!("预设失败：{err}")),
    };
    let exp = match BezierControlPoints::from_preset(FadePreset::Exponential) {
        Ok(v) => v,
        Err(err) => panic_free_fail(&format!("预设失败：{err}")),
    };
    let log = match BezierControlPoints::from_preset(FadePreset::Logarithmic) {
        Ok(v) => v,
        Err(err) => panic_free_fail(&format!("预设失败：{err}")),
    };

    let lin_key = match cache.get_or_build(lin, FadeDirection::FadeIn, &cfg) {
        Ok(e) => e.key(),
        Err(err) => panic_free_fail(&format!("首次写入失败：{err}")),
    };
    assert!(cache.get_cached(&lin_key).is_some());
    assert!(cache.pin_key(&lin_key).is_ok());

    let exp_key = match cache.get_or_build(exp, FadeDirection::FadeOut, &cfg) {
        Ok(e) => e.key(),
        Err(err) => panic_free_fail(&format!("第二次写入失败：{err}")),
    };

    let log_key = match cache.get_or_build(log, FadeDirection::FadeIn, &cfg) {
        Ok(e) => e.key(),
        Err(err) => panic_free_fail(&format!("第三次写入触发淘汰失败：{err}")),
    };

    assert!(cache.get_cached(&lin_key).is_some());
    assert!(cache.get_cached(&exp_key).is_none());
    assert!(cache.get_cached(&log_key).is_some());
    assert!(cache.validate_invariants().is_ok());

    let snap = cache.snapshot();
    assert_eq!(snap.len(), 2);
    assert!(snap.iter().any(|s| s.key == lin_key && s.pinned));

    let stats = cache.stats();
    assert_eq!(stats.entries_count, 2);
    assert_eq!(stats.evictions, 1);
    assert!(stats.hit_rate() > 0.0);

    assert!(cache.pin_key(&log_key).is_ok());
    assert_eq!(cache.evict_one(), Err(FadeCacheError::AllEntriesPinned));
    assert!(cache.unpin_key(&log_key).is_ok());
    assert_eq!(cache.clear_unpinned(), 1);
    assert!(cache.invalidate_key(&lin_key));
    assert!(!cache.invalidate_key(&lin_key));
    cache.clear_all();
    assert_eq!(cache.stats().entries_count, 0);
    assert_eq!(cache.stats().memory_bytes, 0);
    assert!(cache.validate_invariants().is_ok());
}

#[test]
fn test_lfu_deterministic_and_memory_budget_errors() {
    let tiny_policy = CachePolicyConfig {
        max_entries: 4,
        max_memory_bytes: 32,
        eviction_policy: EvictionPolicy::Lfu,
    };
    let mut tiny_cache = match FadeLutCache::new(tiny_policy) {
        Ok(v) => v,
        Err(err) => panic_free_fail(&format!("初始化小缓存失败：{err}")),
    };
    let cfg = LutBuildConfig::default_config();
    let lin = match BezierControlPoints::from_preset(FadePreset::Linear) {
        Ok(v) => v,
        Err(err) => panic_free_fail(&format!("预设失败：{err}")),
    };
    assert!(matches!(
        tiny_cache.get_or_build(lin, FadeDirection::FadeIn, &cfg),
        Err(FadeCacheError::EntryExceedsMemoryBudget { .. })
    ));

    let det_policy = CachePolicyConfig {
        max_entries: 2,
        max_memory_bytes: 64 * 1024,
        eviction_policy: EvictionPolicy::DeterministicKey,
    };
    let mut det_cache = match FadeLutCache::new(det_policy) {
        Ok(v) => v,
        Err(err) => panic_free_fail(&format!("初始化确定性缓存失败：{err}")),
    };
    let s_curve = match BezierControlPoints::from_preset(FadePreset::SCurve) {
        Ok(v) => v,
        Err(err) => panic_free_fail(&format!("预设失败：{err}")),
    };
    assert!(
        det_cache
            .get_or_build(lin, FadeDirection::FadeIn, &cfg)
            .is_ok()
    );
    assert!(
        det_cache
            .get_or_build(s_curve, FadeDirection::FadeIn, &cfg)
            .is_ok()
    );
    assert!(det_cache.evict_one().is_ok());

    let missing_key = match lin.quantization_key(FadeDirection::CrossfadeOut, &cfg) {
        Ok(k) => k,
        Err(err) => panic_free_fail(&format!("计算键失败：{err}")),
    };
    assert_eq!(
        det_cache.pin_key(&missing_key),
        Err(FadeCacheError::KeyNotFound)
    );
    assert_eq!(
        det_cache.unpin_key(&missing_key),
        Err(FadeCacheError::KeyNotFound)
    );

    let lfu_policy = CachePolicyConfig {
        max_entries: 2,
        max_memory_bytes: 64 * 1024,
        eviction_policy: EvictionPolicy::Lfu,
    };
    let mut lfu_cache = match FadeLutCache::new(lfu_policy) {
        Ok(v) => v,
        Err(err) => panic_free_fail(&format!("初始化 LFU 缓存失败：{err}")),
    };
    let k1 = match lfu_cache.get_or_build(lin, FadeDirection::FadeIn, &cfg) {
        Ok(e) => e.key(),
        Err(err) => panic_free_fail(&format!("LFU 写入 k1 失败：{err}")),
    };
    let _ = lfu_cache.get_cached(&k1);
    let _ = lfu_cache.get_cached(&k1);
    let k2 = match lfu_cache.get_or_build(s_curve, FadeDirection::FadeOut, &cfg) {
        Ok(e) => e.key(),
        Err(err) => panic_free_fail(&format!("LFU 写入 k2 失败：{err}")),
    };
    let evicted = match lfu_cache.evict_one() {
        Ok(Some(k)) => k,
        Ok(None) => panic_free_fail("LFU 淘汰应返回键"),
        Err(err) => panic_free_fail(&format!("LFU 淘汰失败：{err}")),
    };
    assert_eq!(evicted, k2);
}

#[test]
fn test_error_display_coverage() {
    let errors = [
        FadeCacheError::InvalidControlPoint {
            field: "p1x",
            value: 2.0,
        },
        FadeCacheError::CustomPresetRequiresPoints,
        FadeCacheError::NonMonotonicY,
        FadeCacheError::InvalidTableSize { size: 1 },
        FadeCacheError::InvalidPrecisionScale { scale: 10 },
        FadeCacheError::InvalidNewtonConfig,
        FadeCacheError::InvalidNormalizedPosition { value: -1.0 },
        FadeCacheError::BufferLengthMismatch,
        FadeCacheError::InvalidCachePolicy,
        FadeCacheError::EntryExceedsMemoryBudget {
            entry_bytes: 512,
            max_bytes: 128,
        },
        FadeCacheError::KeyNotFound,
        FadeCacheError::AllEntriesPinned,
        FadeCacheError::SolverDidNotConverge,
        FadeCacheError::InvalidEndpointGain {
            expected: 0.0,
            actual: 0.5,
        },
        FadeCacheError::CrossfadePowerImbalance {
            max_deviation: 0.2,
            tolerance: 0.05,
        },
    ];
    for err in errors {
        let text = err.to_string();
        assert!(!text.is_empty());
        assert!(text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
