use super::*;

fn sample_bounds(min_w: f64, min_h: f64, max_w: f64, max_h: f64) -> LogicalBounds {
    let min_size = match LogicalSize::new(min_w, min_h) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{err}");
            return sample_bounds_fallback();
        }
    };
    let max_size = match LogicalSize::new(max_w, max_h) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{err}");
            return sample_bounds_fallback();
        }
    };
    match LogicalBounds::new(min_size, max_size) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{err}");
            sample_bounds_fallback()
        }
    }
}

fn sample_bounds_fallback() -> LogicalBounds {
    LogicalBounds {
        min_size: LogicalSize {
            width: 100.0,
            height: 100.0,
        },
        max_size: LogicalSize {
            width: 2000.0,
            height: 2000.0,
        },
    }
}

fn must_scale(bps: u32) -> ScaleFactor {
    match ScaleFactor::from_bps(bps) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{err}");
            ScaleFactor::one()
        }
    }
}

fn must_logical(w: f64, h: f64) -> LogicalSize {
    match LogicalSize::new(w, h) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{err}");
            LogicalSize {
                width: 1.0,
                height: 1.0,
            }
        }
    }
}

#[test]
fn scale_factor_validation_and_math() {
    let s125 = must_scale(12_500);
    assert!((s125.as_f64() - 1.25).abs() < 1e-6);
    assert!(!s125.is_integer());
    assert!((s125.percent() - 125.0).abs() < 1e-6);

    let s200 = must_scale(20_000);
    assert!(s200.is_integer());

    let combined = match s125.checked_mul(s200) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(combined.bps(), 25_000);

    let err_low = ScaleFactor::from_bps(1_000);
    assert!(err_low.is_err());
    if let Err(err) = err_low {
        assert!(err.to_string().contains("超出允许范围"));
    }

    let err_nan = ScaleFactor::from_f64(f64::NAN);
    assert!(err_nan.is_err());
    if let Err(err) = err_nan {
        assert!(err.to_string().contains("非法"));
    }
}

#[test]
fn rounding_policies_and_alignment() {
    let res_half_up = RoundingPolicy::RoundNearestHalfUp.round_dim(100.5);
    assert_eq!(res_half_up, Ok(101));

    let res_half_even_100 = RoundingPolicy::RoundNearestHalfToEven.round_dim(100.5);
    assert_eq!(res_half_even_100, Ok(100));

    let res_half_even_101 = RoundingPolicy::RoundNearestHalfToEven.round_dim(101.5);
    assert_eq!(res_half_even_101, Ok(102));

    let res_floor = RoundingPolicy::Floor.round_dim(199.9);
    assert_eq!(res_floor, Ok(199));

    let res_ceil = RoundingPolicy::Ceil.round_dim(199.1);
    assert_eq!(res_ceil, Ok(200));

    let res_even = RoundingPolicy::AlignToEven.round_dim(333.2);
    assert_eq!(res_even, Ok(334));

    let res_mult8 = RoundingPolicy::AlignToMultiple(8).round_dim(333.2);
    assert_eq!(res_mult8, Ok(336));

    let invalid_align = RoundingPolicy::AlignToMultiple(3).round_dim(100.0);
    assert!(invalid_align.is_err());
}

#[test]
fn display_topology_hit_testing_and_primary() {
    let mut topo = DisplayTopology::new();
    assert!(topo.primary_monitor().is_err());

    let m1_rect = match LogicalRect::new(0.0, 0.0, 1920.0, 1080.0) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let m1_phys = match PhysicalSize::new(1920, 1080) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let m1 = match MonitorDescriptor::new(
        1,
        "主屏",
        m1_rect,
        m1_phys,
        must_scale(10_000),
        true,
        false,
        60_000,
        false,
    ) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    let m2_rect = match LogicalRect::new(1920.0, 0.0, 1920.0, 1080.0) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let m2_phys = match PhysicalSize::new(3840, 2160) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let m2 = match MonitorDescriptor::new(
        2,
        "4K副屏",
        m2_rect,
        m2_phys,
        must_scale(20_000),
        false,
        true,
        120_000,
        true,
    ) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    assert!(topo.register_monitor(m1.clone()).is_ok());
    assert!(topo.register_monitor(m2).is_ok());
    assert!(topo.register_monitor(m1).is_err());

    let win_mostly_m2 = match LogicalRect::new(1800.0, 100.0, 600.0, 400.0) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let chosen = match topo.resolve_monitor_for_rect(win_mostly_m2) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(chosen.id, 2);

    let max_s = match topo.max_scale_factor() {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(max_s.bps(), 20_000);
}

#[test]
fn negotiate_fractional_and_discrete_scales() {
    let mut negotiator = FrameNegotiator::new();
    let req_frac = NegotiationRequest {
        window_id: "win-eq-01".to_string(),
        plugin_id: "unbound.eq.pro".to_string(),
        desired_logical_size: must_logical(800.0, 600.0),
        logical_bounds: sample_bounds(400.0, 300.0, 2000.0, 1500.0),
        resize_policy: ResizePolicy::AspectLocked {
            width_ratio: 4,
            height_ratio: 3,
        },
        plugin_capability: PluginScaleCapability::ContinuousRange {
            min_bps: 5_000,
            max_bps: 30_000,
        },
        host_awareness: HostDpiAwareness::PerMonitorV2,
        monitor_id: 2,
        monitor_scale: must_scale(15_000),
        system_scale: must_scale(10_000),
        user_zoom: must_scale(10_000),
        rounding_policy: RoundingPolicy::AlignToEven,
        frame_budget: FrameBudgetPolicy::default(),
    };

    let dec = match negotiator.negotiate(&req_frac) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(dec.aligned_physical_size.width, 1200);
    assert_eq!(dec.aligned_physical_size.height, 900);
    assert!(!dec.host_bitmap_scaling_required);
    assert!(!dec.discrete_scale_snapped);
    assert!(dec.verify_checksum().is_ok());

    let mut discrete_set = BTreeSet::new();
    discrete_set.insert(10_000);
    discrete_set.insert(20_000);
    let req_discrete = NegotiationRequest {
        plugin_capability: PluginScaleCapability::DiscreteScales(discrete_set),
        monitor_scale: must_scale(16_000),
        rounding_policy: RoundingPolicy::AlignToMultiple(16),
        ..req_frac
    };
    let dec_disc = match negotiator.negotiate(&req_discrete) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(dec_disc.effective_plugin_scale.bps(), 20_000);
    assert!(dec_disc.discrete_scale_snapped);
    assert!(dec_disc.host_bitmap_scaling_required);
    assert_eq!(dec_disc.aligned_physical_size.width % 16, 0);
    assert_eq!(dec_disc.aligned_physical_size.height % 16, 0);
}

#[test]
fn texture_limit_clamp_and_memory_budget_error() {
    let mut negotiator = FrameNegotiator::new();
    let req_clamped = NegotiationRequest {
        window_id: "win-big-01".to_string(),
        plugin_id: "unbound.synth".to_string(),
        desired_logical_size: must_logical(3000.0, 2000.0),
        logical_bounds: sample_bounds(400.0, 300.0, 4000.0, 4000.0),
        resize_policy: ResizePolicy::Freeform,
        plugin_capability: PluginScaleCapability::HostDrivenAutoScale,
        host_awareness: HostDpiAwareness::WaylandFractional,
        monitor_id: 1,
        monitor_scale: must_scale(20_000),
        system_scale: must_scale(10_000),
        user_zoom: must_scale(10_000),
        rounding_policy: RoundingPolicy::RoundNearestHalfToEven,
        frame_budget: FrameBudgetPolicy {
            max_texture_dim: 4096,
            max_frame_pixels: 20_000_000,
            max_frame_bytes: 100_000_000,
            bytes_per_pixel: 4,
            enforce_memory_budget: true,
            preserve_aspect_on_clamp: true,
        },
    };
    let dec = match negotiator.negotiate(&req_clamped) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(dec.texture_limit_clamped);
    assert!(dec.aligned_physical_size.width <= 4096);
    assert!(dec.aligned_physical_size.height <= 4096);

    let req_oom = NegotiationRequest {
        frame_budget: FrameBudgetPolicy {
            max_texture_dim: 8192,
            max_frame_pixels: 40_000_000,
            max_frame_bytes: 1024,
            bytes_per_pixel: 4,
            enforce_memory_budget: true,
            preserve_aspect_on_clamp: true,
        },
        ..req_clamped
    };
    let err = negotiator.negotiate(&req_oom);
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("显存占用超出预算"));
    }
}

#[test]
fn transition_tracker_hysteresis_and_commit() {
    let mut tracker = match TransitionTracker::new(1, must_scale(10_000), 3) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(
        tracker.observe_monitor(1, must_scale(10_000)),
        Ok(TransitionOutcome::NoChange {
            active_monitor: 1,
            active_scale: must_scale(10_000),
        })
    );
    assert_eq!(
        tracker.observe_monitor(2, must_scale(20_000)),
        Ok(TransitionOutcome::PendingDwell {
            active_monitor: 1,
            target_monitor: 2,
            remaining_ticks: 2,
        })
    );
    assert_eq!(
        tracker.observe_monitor(2, must_scale(20_000)),
        Ok(TransitionOutcome::PendingDwell {
            active_monitor: 1,
            target_monitor: 2,
            remaining_ticks: 1,
        })
    );
    assert_eq!(
        tracker.observe_monitor(2, must_scale(20_000)),
        Ok(TransitionOutcome::Committed {
            from_monitor: 1,
            to_monitor: 2,
            old_scale: must_scale(10_000),
            new_scale: must_scale(20_000),
            scale_changed: true,
        })
    );
    assert_eq!(tracker.active_monitor(), 2);
}

#[test]
fn preset_registry_and_audit_report_manifest() {
    let registry = match NegotiatorPresetRegistry::with_built_in_defaults() {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(registry.len(), 5);
    assert!(registry.get("windows-pmv2-fractional").is_ok());
    assert!(registry.get("missing-preset").is_err());

    let preset = match registry.get("macos-retina-integer") {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    let mut negotiator = FrameNegotiator::new();
    let req = NegotiationRequest {
        window_id: "win-mac-01".to_string(),
        plugin_id: "unbound.comp".to_string(),
        desired_logical_size: must_logical(640.0, 480.0),
        logical_bounds: sample_bounds(320.0, 240.0, 2560.0, 1440.0),
        resize_policy: ResizePolicy::StepQuantized {
            step_w: 32.0,
            step_h: 24.0,
        },
        plugin_capability: preset.plugin_capability.clone(),
        host_awareness: preset.host_awareness,
        monitor_id: 1,
        monitor_scale: must_scale(20_000),
        system_scale: must_scale(20_000),
        user_zoom: must_scale(10_000),
        rounding_policy: preset.rounding_policy,
        frame_budget: preset.frame_budget,
    };
    let dec = match negotiator.negotiate(&req) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let fp = negotiate_fingerprint(&dec, preset.rounding_policy, preset.host_awareness);
    assert_ne!(fp, 0);
    assert!(dec.format_summary_zh().contains("校验=0x"));

    let report = negotiator.build_report();
    assert_eq!(report.total_decisions, 1);
    assert!(
        report
            .format_manifest_zh()
            .starts_with("ARCH_HIDPI_NEGOTIATION_REPORT_V1|")
    );
}
