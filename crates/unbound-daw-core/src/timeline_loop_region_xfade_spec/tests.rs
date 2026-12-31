use super::{
    LoopBoundaryError, LoopBoundaryMode, LoopBoundaryRegionSpec, LoopBoundaryRegistry,
    LoopCrossfadeCurve, LoopRegionId, LoopZeroCrossPolicy, diagnose_curve, evaluate_fade_gains,
    find_nearest_zero_cross, frames_to_ms, max_registry_regions, max_sample_rate_hz,
    max_zero_cross_search_limit, min_crossfade_frames, min_sample_rate_hz, mix_loop_frame,
    ms_to_frames, plan_with_clamp, validate_and_plan,
};

fn base_spec() -> LoopBoundaryRegionSpec {
    LoopBoundaryRegionSpec {
        region_id: LoopRegionId::new(1),
        sample_rate_hz: 48_000,
        source_start_frame: 0,
        source_end_frame: 100_000,
        loop_start_frame: 4_000,
        loop_end_frame: 52_000,
        crossfade_frames: 480,
        max_zero_cross_search_frames: 128,
        curve: LoopCrossfadeCurve::EqualPower,
        boundary_mode: LoopBoundaryMode::PreRollWrap,
        zero_cross_policy: LoopZeroCrossPolicy::PreferNearest,
    }
}

#[test]
fn bounds_helpers_and_labels_are_consistent() {
    assert_eq!(min_sample_rate_hz(), 8_000);
    assert_eq!(max_sample_rate_hz(), 384_000);
    assert_eq!(min_crossfade_frames(), 16);
    assert_eq!(max_zero_cross_search_limit(), 2_048);
    assert_eq!(max_registry_regions(), 256);

    assert_eq!(LoopCrossfadeCurve::EqualPower.label_zh(), "等功率淡化");
    assert_eq!(LoopCrossfadeCurve::Linear.label_zh(), "线性淡化");
    assert_eq!(LoopCrossfadeCurve::SCurve.label_zh(), "S型平滑淡化");
    assert_eq!(
        LoopCrossfadeCurve::EqualGainCosine.label_zh(),
        "余弦等幅淡化"
    );

    assert_eq!(LoopBoundaryMode::PreRollWrap.label_zh(), "前置余量回卷");
    assert_eq!(LoopBoundaryMode::PostRollWrap.label_zh(), "后置余量回卷");
    assert_eq!(
        LoopBoundaryMode::CenteredSymmetry.label_zh(),
        "中心对称交叉"
    );

    assert_eq!(LoopZeroCrossPolicy::Disabled.label_zh(), "关闭零交叉吸附");
    assert_eq!(
        LoopZeroCrossPolicy::PreferNearest.label_zh(),
        "优先吸附零交叉"
    );
    assert_eq!(
        LoopZeroCrossPolicy::StrictZeroCross.label_zh(),
        "强制零交叉对齐"
    );
}

#[test]
fn validate_and_plan_supports_all_three_boundary_modes() {
    let mut spec = base_spec();
    let pre = match validate_and_plan(&spec) {
        Ok(plan) => plan,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert!(!pre.clamped);
    assert_eq!(pre.loop_length_frames, 48_000);
    assert_eq!(pre.crossfade_frames, 480);
    assert_eq!(pre.effective_out_start_frame, 51_520);
    assert_eq!(pre.effective_out_end_frame, 52_000);
    assert_eq!(pre.effective_in_start_frame, 3_520);
    assert_eq!(pre.effective_in_end_frame, 4_000);
    assert_eq!(pre.required_pre_handle_frames, 480);
    assert_eq!(pre.required_post_handle_frames, 0);
    assert_eq!(pre.available_pre_handle_frames, 4_000);
    assert_eq!(pre.available_post_handle_frames, 48_000);
    assert_eq!(pre.snap_radius_frames, 128);
    assert_eq!(pre.curve, LoopCrossfadeCurve::EqualPower);
    assert_eq!(pre.boundary_mode, LoopBoundaryMode::PreRollWrap);
    assert_eq!(pre.zero_cross_policy, LoopZeroCrossPolicy::PreferNearest);

    spec.boundary_mode = LoopBoundaryMode::PostRollWrap;
    spec.zero_cross_policy = LoopZeroCrossPolicy::Disabled;
    let post = match validate_and_plan(&spec) {
        Ok(plan) => plan,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(post.effective_out_start_frame, 52_000);
    assert_eq!(post.effective_out_end_frame, 52_480);
    assert_eq!(post.effective_in_start_frame, 4_000);
    assert_eq!(post.effective_in_end_frame, 4_480);
    assert_eq!(post.required_pre_handle_frames, 0);
    assert_eq!(post.required_post_handle_frames, 480);
    assert_eq!(post.snap_radius_frames, 0);

    spec.boundary_mode = LoopBoundaryMode::CenteredSymmetry;
    spec.crossfade_frames = 481;
    let centered = match validate_and_plan(&spec) {
        Ok(plan) => plan,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(
        centered.effective_out_end_frame - centered.effective_out_start_frame,
        481
    );
    assert_eq!(
        centered.effective_in_end_frame - centered.effective_in_start_frame,
        481
    );
    assert_eq!(centered.required_pre_handle_frames, 240);
    assert_eq!(centered.required_post_handle_frames, 241);
}

#[test]
fn validate_and_plan_rejects_invalid_bounds_and_handles() {
    let mut bad_rate = base_spec();
    bad_rate.sample_rate_hz = 4_000;
    assert_eq!(
        validate_and_plan(&bad_rate),
        Err(LoopBoundaryError::InvalidSampleRate(4_000))
    );

    let mut bad_source = base_spec();
    bad_source.source_end_frame = bad_source.source_start_frame;
    assert_eq!(
        validate_and_plan(&bad_source),
        Err(LoopBoundaryError::InvalidSourceBounds { start: 0, end: 0 })
    );

    let mut bad_loop = base_spec();
    bad_loop.loop_end_frame = bad_loop.loop_start_frame;
    assert_eq!(
        validate_and_plan(&bad_loop),
        Err(LoopBoundaryError::InvalidLoopBounds {
            start: 4_000,
            end: 4_000
        })
    );

    let mut outside = base_spec();
    outside.loop_end_frame = 120_000;
    assert_eq!(
        validate_and_plan(&outside),
        Err(LoopBoundaryError::LoopOutsideSource)
    );

    let mut too_short = base_spec();
    too_short.loop_end_frame = too_short.loop_start_frame + 20;
    assert_eq!(
        validate_and_plan(&too_short),
        Err(LoopBoundaryError::LoopTooShort {
            length: 20,
            min_length: 32
        })
    );

    let mut xfade_short = base_spec();
    xfade_short.crossfade_frames = 8;
    assert_eq!(
        validate_and_plan(&xfade_short),
        Err(LoopBoundaryError::CrossfadeTooShort {
            frames: 8,
            min_frames: 16
        })
    );

    let mut xfade_long = base_spec();
    xfade_long.crossfade_frames = 30_000;
    assert_eq!(
        validate_and_plan(&xfade_long),
        Err(LoopBoundaryError::CrossfadeExceedsHalfLoop {
            frames: 30_000,
            max_frames: 24_000
        })
    );

    let mut no_pre = base_spec();
    no_pre.loop_start_frame = 100;
    assert_eq!(
        validate_and_plan(&no_pre),
        Err(LoopBoundaryError::InsufficientPreHandle {
            required: 480,
            available: 100
        })
    );

    let mut no_post = base_spec();
    no_post.boundary_mode = LoopBoundaryMode::PostRollWrap;
    no_post.loop_end_frame = 99_900;
    assert_eq!(
        validate_and_plan(&no_post),
        Err(LoopBoundaryError::InsufficientPostHandle {
            required: 480,
            available: 100
        })
    );

    let mut bad_radius = base_spec();
    bad_radius.max_zero_cross_search_frames = 4_096;
    assert_eq!(
        validate_and_plan(&bad_radius),
        Err(LoopBoundaryError::ZeroCrossSearchOverflow {
            radius: 4_096,
            limit: 2_048
        })
    );
}

#[test]
fn plan_with_clamp_clamps_crossfade_and_reports_short_handles() {
    let mut spec = base_spec();
    spec.loop_start_frame = 200;
    spec.crossfade_frames = 1_000;
    let clamped_pre = match plan_with_clamp(&spec) {
        Ok(plan) => plan,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert!(clamped_pre.clamped);
    assert_eq!(clamped_pre.crossfade_frames, 200);

    let mut post_spec = base_spec();
    post_spec.boundary_mode = LoopBoundaryMode::PostRollWrap;
    post_spec.loop_end_frame = 99_800;
    post_spec.crossfade_frames = 1_000;
    let clamped_post = match plan_with_clamp(&post_spec) {
        Ok(plan) => plan,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert!(clamped_post.clamped);
    assert_eq!(clamped_post.crossfade_frames, 200);

    let mut centered_spec = base_spec();
    centered_spec.boundary_mode = LoopBoundaryMode::CenteredSymmetry;
    centered_spec.loop_start_frame = 100;
    centered_spec.crossfade_frames = 1_000;
    let clamped_centered = match plan_with_clamp(&centered_spec) {
        Ok(plan) => plan,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert!(clamped_centered.clamped);
    assert_eq!(clamped_centered.crossfade_frames, 200);

    let mut impossible_pre = base_spec();
    impossible_pre.loop_start_frame = 8;
    assert_eq!(
        plan_with_clamp(&impossible_pre),
        Err(LoopBoundaryError::InsufficientPreHandle {
            required: 16,
            available: 8
        })
    );

    let mut impossible_post = base_spec();
    impossible_post.boundary_mode = LoopBoundaryMode::PostRollWrap;
    impossible_post.loop_end_frame = 99_992;
    assert_eq!(
        plan_with_clamp(&impossible_post),
        Err(LoopBoundaryError::InsufficientPostHandle {
            required: 16,
            available: 8
        })
    );
}

#[test]
fn curves_diagnose_as_seamless_and_mix_frames_accurately() {
    let curves = [
        LoopCrossfadeCurve::EqualPower,
        LoopCrossfadeCurve::Linear,
        LoopCrossfadeCurve::SCurve,
        LoopCrossfadeCurve::EqualGainCosine,
    ];
    for curve in curves {
        let diag = match diagnose_curve(curve, 65) {
            Ok(value) => value,
            Err(err) => {
                assert_eq!(err.to_string(), "");
                return;
            }
        };
        assert!(diag.is_seamless);
        assert_eq!(diag.sample_points_checked, 65);
        assert!((diag.endpoint_fade_out_start - 1.0).abs() <= 1e-6);
        assert!((diag.endpoint_fade_in_end - 1.0).abs() <= 1e-6);
        if matches!(curve, LoopCrossfadeCurve::EqualPower) {
            assert!(diag.energy_deviation_max <= 1e-5);
        } else {
            assert!(diag.linear_deviation_max <= 1e-5);
        }
    }

    assert_eq!(
        evaluate_fade_gains(LoopCrossfadeCurve::EqualPower, -0.1),
        Err(LoopBoundaryError::InvalidProgress)
    );
    assert_eq!(
        evaluate_fade_gains(LoopCrossfadeCurve::Linear, f64::NAN),
        Err(LoopBoundaryError::InvalidProgress)
    );
    let mid_mixed = match mix_loop_frame(1.0, 1.0, LoopCrossfadeCurve::Linear, 0.5) {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert!((mid_mixed - 1.0).abs() <= 1e-12);
    assert_eq!(
        mix_loop_frame(f64::INFINITY, 0.0, LoopCrossfadeCurve::Linear, 0.5),
        Err(LoopBoundaryError::NonFiniteSample)
    );
}

#[test]
fn zero_cross_search_handles_disabled_prefer_and_strict_policies() {
    let samples = [-0.5, -0.2, 0.1, 0.4, 0.8];
    assert_eq!(
        find_nearest_zero_cross(&samples, 3, 2, LoopZeroCrossPolicy::Disabled),
        Ok(Some(3))
    );
    assert_eq!(
        find_nearest_zero_cross(&samples, 3, 3, LoopZeroCrossPolicy::PreferNearest),
        Ok(Some(2))
    );
    assert_eq!(
        find_nearest_zero_cross(&samples, 2, 2, LoopZeroCrossPolicy::StrictZeroCross),
        Ok(Some(2))
    );

    let flat = [0.2, 0.3, 0.4, 0.5];
    assert_eq!(
        find_nearest_zero_cross(&flat, 2, 2, LoopZeroCrossPolicy::PreferNearest),
        Ok(None)
    );
    assert_eq!(
        find_nearest_zero_cross(&flat, 2, 2, LoopZeroCrossPolicy::StrictZeroCross),
        Err(LoopBoundaryError::ZeroCrossNotFound {
            target_frame: 2,
            radius: 2
        })
    );

    assert_eq!(
        find_nearest_zero_cross(&[], 0, 2, LoopZeroCrossPolicy::PreferNearest),
        Err(LoopBoundaryError::EmptySampleWindow)
    );
    assert_eq!(
        find_nearest_zero_cross(&[0.0, f64::NAN], 0, 1, LoopZeroCrossPolicy::PreferNearest),
        Err(LoopBoundaryError::NonFiniteSample)
    );
    assert_eq!(
        find_nearest_zero_cross(&samples, 2, 4_096, LoopZeroCrossPolicy::PreferNearest),
        Err(LoopBoundaryError::ZeroCrossSearchOverflow {
            radius: 4_096,
            limit: 2_048
        })
    );
}

#[test]
fn duration_conversion_and_registry_ordering_work() {
    assert_eq!(ms_to_frames(10.0, 48_000), Ok(480));
    let ms = match frames_to_ms(480, 48_000) {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert!((ms - 10.0).abs() <= 1e-12);
    assert_eq!(
        ms_to_frames(-1.0, 48_000),
        Err(LoopBoundaryError::InvalidDuration)
    );
    assert_eq!(
        ms_to_frames(10.0, 1_000),
        Err(LoopBoundaryError::InvalidSampleRate(1_000))
    );
    assert_eq!(
        frames_to_ms(480, 1_000),
        Err(LoopBoundaryError::InvalidSampleRate(1_000))
    );

    let mut registry = LoopBoundaryRegistry::new();
    assert!(registry.is_empty());
    let mut s2 = base_spec();
    s2.region_id = LoopRegionId::new(20);
    let mut s1 = base_spec();
    s1.region_id = LoopRegionId::new(5);

    assert!(registry.register_plan(&s2).is_ok());
    assert!(registry.register_plan(&s1).is_ok());
    assert_eq!(registry.len(), 2);
    assert_eq!(
        registry.ordered_ids(),
        vec![LoopRegionId::new(5), LoopRegionId::new(20)]
    );
    assert!(registry.get(LoopRegionId::new(5)).is_some());
    assert_eq!(
        registry.register_plan(&s1),
        Err(LoopBoundaryError::DuplicateRegionId(5))
    );
    assert!(registry.remove(LoopRegionId::new(5)).is_some());
    assert_eq!(registry.len(), 1);
}

#[test]
fn registry_enforces_region_limit_and_chinese_error_messages() {
    let mut registry = LoopBoundaryRegistry::new();
    for raw_id in 0..(max_registry_regions() as u64) {
        let mut spec = base_spec();
        spec.region_id = LoopRegionId::new(raw_id);
        assert!(registry.register_plan(&spec).is_ok());
    }
    let mut overflow = base_spec();
    overflow.region_id = LoopRegionId::new(999);
    let err = registry.register_plan(&overflow);
    assert_eq!(
        err,
        Err(LoopBoundaryError::RegionLimitExceeded {
            count: 257,
            limit: 256
        })
    );
    if let Err(error) = err {
        let msg = error.to_string();
        assert!(msg.contains("循环选区数量超出上限"));
    }
}
