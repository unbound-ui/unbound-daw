use super::{
    AsioBufferError, AsioBufferRange, AsioBufferRegistry, AsioGranularityMode, NegotiationPolicy,
    NegotiationRequest, build_latency_table, negotiate_buffer_size,
};

#[test]
fn power_of_two_range_validation_and_enumeration() {
    let range = AsioBufferRange::new(32, 1024, 128, -1);
    assert!(range.is_ok());
    let range = match range {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };
    assert_eq!(range.validate(), Ok(AsioGranularityMode::PowerOfTwo));
    assert_eq!(
        range.enumerate_sizes(16),
        Ok(vec![32, 64, 128, 256, 512, 1024])
    );
    assert!(range.is_supported_size(128));
    assert!(!range.is_supported_size(192));
    assert!(!range.is_supported_size(16));
    assert!(!range.is_supported_size(2048));
}

#[test]
fn linear_step_range_validation_and_snapping() {
    let range = match AsioBufferRange::new(64, 512, 192, 64) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };
    assert_eq!(range.validate(), Ok(AsioGranularityMode::LinearStep(64)));
    assert!(range.is_supported_size(256));
    assert!(!range.is_supported_size(200));
    assert_eq!(range.snap_floor(200), Ok(192));
    assert_eq!(range.snap_ceil(200), Ok(256));
    assert_eq!(range.snap_nearest(200), Ok(192));
    assert_eq!(range.snap_nearest(230), Ok(256));
}

#[test]
fn linear_step_non_divisible_max_clamps_to_last_aligned() {
    let range = match AsioBufferRange::new(64, 500, 128, 64) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };
    assert_eq!(range.snap_floor(999), Ok(448));
    assert_eq!(range.snap_ceil(460), Ok(448));
    assert_eq!(range.snap_ceil(999), Ok(448));
}

#[test]
fn fixed_mode_requires_equal_bounds() {
    let ok = AsioBufferRange::new(256, 256, 256, 0);
    assert!(ok.is_ok());
    let range = match ok {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };
    assert_eq!(range.validate(), Ok(AsioGranularityMode::Fixed));
    assert_eq!(range.enumerate_sizes(8), Ok(vec![256]));
    assert_eq!(range.snap_nearest(64), Ok(256));

    let bad = AsioBufferRange::new(128, 256, 128, 0);
    assert_eq!(
        bad,
        Err(AsioBufferError::FixedRangeMismatch {
            min_frames: 128,
            max_frames: 256,
            preferred_frames: 128,
        })
    );
}

#[test]
fn rejects_invalid_granularity_and_boundaries() {
    assert_eq!(
        AsioBufferRange::new(0, 256, 128, -1),
        Err(AsioBufferError::ZeroBufferSize)
    );
    assert_eq!(
        AsioBufferRange::new(512, 256, 256, -1),
        Err(AsioBufferError::InvalidRange {
            min_frames: 512,
            max_frames: 256,
        })
    );
    assert_eq!(
        AsioBufferRange::new(64, 512, 1024, -1),
        Err(AsioBufferError::PreferredOutOfRange {
            preferred_frames: 1024,
            min_frames: 64,
            max_frames: 512,
        })
    );
    assert_eq!(
        AsioBufferRange::new(64, 512, 128, -2),
        Err(AsioBufferError::InvalidGranularity { granularity: -2 })
    );
    assert_eq!(
        AsioBufferRange::new(96, 512, 128, -1),
        Err(AsioBufferError::NonPowerOfTwoBoundary { size_frames: 96 })
    );
    assert_eq!(
        AsioBufferRange::new(64, 512, 100, 64),
        Err(AsioBufferError::PreferredNotAligned {
            preferred_frames: 100,
            min_frames: 64,
            granularity: 64,
        })
    );
}

#[test]
fn negotiate_policies_cover_default_snap_budget_stability_and_exact() {
    let range = match AsioBufferRange::new(64, 1024, 256, -1) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };

    let req_default = NegotiationRequest::with_default_limit(
        "测试驱动A",
        48_000,
        range,
        NegotiationPolicy::PreferDriverDefault,
    );
    let out_default = match negotiate_buffer_size(&req_default) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };
    assert_eq!(out_default.chosen_frames, 256);
    assert!(!out_default.fallback_applied);
    assert_eq!(out_default.single_buffer_micros, 5_333);

    let req_snap = NegotiationRequest::with_default_limit(
        "测试驱动A",
        48_000,
        range,
        NegotiationPolicy::ClosestToTarget { target_frames: 200 },
    );
    let out_snap = match negotiate_buffer_size(&req_snap) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };
    assert_eq!(out_snap.chosen_frames, 256);
    assert!(out_snap.fallback_applied);

    let req_budget = NegotiationRequest::with_default_limit(
        "测试驱动A",
        48_000,
        range,
        NegotiationPolicy::LowestLatencyWithinBudget {
            max_buffer_micros: 2_000,
        },
    );
    let out_budget = match negotiate_buffer_size(&req_budget) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };
    assert_eq!(out_budget.chosen_frames, 64);
    assert_eq!(out_budget.single_buffer_micros, 1_333);

    let req_budget_fail = NegotiationRequest::with_default_limit(
        "测试驱动A",
        48_000,
        range,
        NegotiationPolicy::LowestLatencyWithinBudget {
            max_buffer_micros: 500,
        },
    );
    assert_eq!(
        negotiate_buffer_size(&req_budget_fail),
        Err(AsioBufferError::LatencyBudgetExceeded {
            actual_micros: 1_333,
            budget_micros: 500,
        })
    );

    let req_stable = NegotiationRequest::with_default_limit(
        "测试驱动A",
        48_000,
        range,
        NegotiationPolicy::MaximumStability,
    );
    let out_stable = match negotiate_buffer_size(&req_stable) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };
    assert_eq!(out_stable.chosen_frames, 1024);

    let req_exact_fail = NegotiationRequest::with_default_limit(
        "测试驱动A",
        48_000,
        range,
        NegotiationPolicy::StrictExact { exact_frames: 192 },
    );
    assert_eq!(
        negotiate_buffer_size(&req_exact_fail),
        Err(AsioBufferError::ExactSizeUnsupported {
            requested_frames: 192,
        })
    );
}

#[test]
fn latency_table_and_round_trip_micros() {
    let range = match AsioBufferRange::new(64, 256, 128, -1) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };
    let table = match build_latency_table(&range, 48_000, 16) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };
    assert_eq!(table.len(), 3);
    assert_eq!(table.get(&64), Some(&1_333));
    assert_eq!(table.get(&128), Some(&2_667));
    assert_eq!(table.get(&256), Some(&5_333));
    assert_eq!(range.round_trip_micros(128, 48_000, 32, 32), Ok(6_667));
    assert_eq!(
        build_latency_table(&range, 0, 16),
        Err(AsioBufferError::InvalidSampleRate { sample_rate_hz: 0 })
    );
}

#[test]
fn registry_computes_common_buffer_sizes() {
    let mut registry = AsioBufferRegistry::new();
    let drv_a = match AsioBufferRange::new(64, 1024, 128, -1) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };
    let drv_b = match AsioBufferRange::new(64, 512, 256, 64) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };
    let drv_c = match AsioBufferRange::new(192, 192, 192, 0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };

    assert!(registry.register("驱动甲", drv_a).is_ok());
    assert!(registry.register("驱动乙", drv_b).is_ok());
    assert!(registry.register("驱动丙", drv_c).is_ok());
    assert_eq!(registry.driver_count(), 3);

    let common = match registry.common_supported_sizes(&["驱动甲", "驱动乙"], 64) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };
    let values: Vec<u32> = common.into_iter().collect();
    assert_eq!(values, vec![64, 128, 256, 512]);
    assert_eq!(
        registry.negotiate_common_size(&["驱动甲", "驱动乙"], 220, 64),
        Ok(256)
    );
    assert_eq!(
        registry.common_supported_sizes(&["驱动甲", "驱动丙"], 64),
        Err(AsioBufferError::NoCommonBufferSize)
    );
    assert_eq!(
        registry.get("不存在"),
        Err(AsioBufferError::DriverNotFound {
            driver_name: String::from("不存在"),
        })
    );
}
