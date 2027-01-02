use super::*;
use std::collections::BTreeSet;

fn assert_near(actual: f64, expected: f64, tol: f64) {
    let diff = (actual - expected).abs();
    assert!(
        diff <= tol,
        "数值偏差超出容差：actual={}, expected={}, diff={}, tol={}",
        actual,
        expected,
        diff,
        tol
    );
}

#[test]
fn equal_power_and_smoothstep_curves_preserve_invariants() {
    for curve in [
        CrossfadeCurve::Linear,
        CrossfadeCurve::EqualPower,
        CrossfadeCurve::EqualPowerCosine,
        CrossfadeCurve::SCurveSmoothstep,
        CrossfadeCurve::QuarterSine,
    ] {
        let start = curve.evaluate(0.0);
        assert_near(start.wet_gain, 1.0, 1e-12);
        assert_near(start.dry_gain, 0.0, 1e-12);

        let end = curve.evaluate(1.0);
        assert_near(end.wet_gain, 0.0, 1e-12);
        assert_near(end.dry_gain, 1.0, 1e-12);

        let neg = curve.evaluate(-0.5);
        assert_near(neg.wet_gain, 1.0, 1e-12);
        let over = curve.evaluate(1.5);
        assert_near(over.dry_gain, 1.0, 1e-12);
        let nan_pair = curve.evaluate(f64::NAN);
        assert_near(nan_pair.wet_gain, 1.0, 1e-12);
    }

    for step in 0..=100 {
        let t = step as f64 / 100.0;
        let ep = CrossfadeCurve::EqualPower.evaluate(t);
        assert_near(ep.total_power(), 1.0, 1e-12);
        let epc = CrossfadeCurve::EqualPowerCosine.evaluate(t);
        assert_near(epc.total_power(), 1.0, 1e-12);
        let lin = CrossfadeCurve::Linear.evaluate(t);
        assert_near(lin.total_amplitude(), 1.0, 1e-12);
    }
}

#[test]
fn dry_delay_line_aligns_frames_without_phase_shift() {
    let mut delay = match DryDelayLine::new(2, 4) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "初始化延迟线失败：{}", e);
            return;
        }
    };
    let mut out = [0.0; 2];
    for frame in 0..8 {
        let inp = [frame as f64 + 1.0, (frame as f64 + 1.0) * 10.0];
        let res = delay.push_and_read_frame(&inp, &mut out);
        assert!(res.is_ok());
        if frame < 4 {
            assert_near(out[0], 0.0, 1e-12);
            assert_near(out[1], 0.0, 1e-12);
        } else {
            let expected = (frame - 4 + 1) as f64;
            assert_near(out[0], expected, 1e-12);
            assert_near(out[1], expected * 10.0, 1e-12);
        }
    }
    assert!(delay.set_delay(5).is_err());
    delay.clear();
    let _ = delay.push_and_read_frame(&[1.0, 2.0], &mut out);
    assert_near(out[0], 0.0, 1e-12);
}

#[test]
fn crossfade_bypass_and_mid_fade_reversal_are_click_free() {
    let mut cfg = BypassConfig::standard(48_000, 1, 8);
    cfg.crossfade_frames = 128;
    cfg.click_delta_threshold = 0.2;
    let mut ctrl = match NodeBypassController::new(101, cfg) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "创建控制器失败：{}", e);
            return;
        }
    };

    let mut out = [0.0; 1];
    for i in 0..16 {
        let s = (i as f64 * 0.05).sin() * 0.5;
        assert!(ctrl.process_frame(&[s], &[s], &mut out).is_ok());
    }
    ctrl.request_bypass(true, 16);
    assert!(ctrl.state().is_transitioning());

    for i in 16..80 {
        let s = (i as f64 * 0.05).sin() * 0.5;
        assert!(ctrl.process_frame(&[s], &[s], &mut out).is_ok());
    }
    let mid_progress = ctrl.progress_t();
    assert!(mid_progress > 0.3 && mid_progress < 0.7);

    ctrl.request_bypass(false, 80);
    assert!(matches!(ctrl.state(), NodeBypassState::Enabling { .. }));

    for i in 80..220 {
        let s = (i as f64 * 0.05).sin() * 0.5;
        assert!(ctrl.process_frame(&[s], &[s], &mut out).is_ok());
    }
    assert!(ctrl.state().is_active());
    assert_eq!(ctrl.metrics().click_warning_count, 0);
    assert!(ctrl.events().len() >= 3);
}

#[test]
fn smart_tail_bypass_waits_for_tail_decay_before_suspend() {
    let mut cfg = BypassConfig::standard(48_000, 1, 0);
    cfg.mode = BypassMode::SmartTailBypass;
    cfg.crossfade_frames = 32;
    cfg.max_tail_frames = 200;
    cfg.tail_threshold_linear = 0.01;
    let mut ctrl = match NodeBypassController::new(202, cfg) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "创建控制器失败：{}", e);
            return;
        }
    };

    ctrl.request_bypass(true, 0);
    let mut out = [0.0; 1];
    for _ in 0..32 {
        assert!(ctrl.process_frame(&[0.0], &[0.5], &mut out).is_ok());
    }
    assert!(matches!(ctrl.state(), NodeBypassState::TailDraining { .. }));
    assert!(!ctrl.should_auto_suspend());

    for _ in 0..40 {
        assert!(ctrl.process_frame(&[0.0], &[0.0001], &mut out).is_ok());
    }
    assert!(ctrl.should_auto_suspend());
    assert!(ctrl.state().is_fully_bypassed());
}

#[test]
fn non_finite_policy_sanitizes_or_rejects_with_chinese_error() {
    let mut sanitize_cfg = BypassConfig::standard(48_000, 1, 0);
    sanitize_cfg.non_finite_policy = NonFinitePolicy::SanitizeToZero;
    let mut s_ctrl = match NodeBypassController::new(301, sanitize_cfg) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "创建控制器失败：{}", e);
            return;
        }
    };
    let mut out = [0.0; 1];
    assert!(
        s_ctrl
            .process_frame(&[f64::NAN], &[f64::INFINITY], &mut out)
            .is_ok()
    );
    assert_near(out[0], 0.0, 1e-12);
    assert!(s_ctrl.metrics().sanitized_sample_count >= 2);

    let mut reject_cfg = BypassConfig::standard(48_000, 1, 0);
    reject_cfg.non_finite_policy = NonFinitePolicy::RejectWithError;
    let mut r_ctrl = match NodeBypassController::new(302, reject_cfg) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "创建控制器失败：{}", e);
            return;
        }
    };
    let err = r_ctrl.process_frame(&[f64::NAN], &[0.0], &mut out);
    assert!(err.is_err());
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("非有限采样值"));
    }
}

#[test]
fn graph_coordinator_audits_latency_and_toggles_ab_groups() {
    let mut graph = GraphBypassCoordinator::new();
    let cfg_eq = BypassConfig::standard(48_000, 2, 16);
    let cfg_comp = BypassConfig::standard(48_000, 2, 64);
    let cfg_bus = BypassConfig::standard(48_000, 2, 8);

    assert!(
        graph
            .register_node(GraphNodeSpec {
                node_id: 1,
                label: String::from("均衡器"),
                config: cfg_eq,
                upstream_ids: BTreeSet::new(),
            })
            .is_ok()
    );
    assert!(
        graph
            .register_node(GraphNodeSpec {
                node_id: 2,
                label: String::from("压缩器"),
                config: cfg_comp,
                upstream_ids: BTreeSet::new(),
            })
            .is_ok()
    );
    let mut bus_up = BTreeSet::new();
    bus_up.insert(1);
    bus_up.insert(2);
    assert!(
        graph
            .register_node(GraphNodeSpec {
                node_id: 3,
                label: String::from("总输出"),
                config: cfg_bus,
                upstream_ids: bus_up,
            })
            .is_ok()
    );

    let audit = match graph.audit_graph_latency() {
        Ok(a) => a,
        Err(e) => {
            assert!(false, "延迟审计失败：{}", e);
            return;
        }
    };
    assert!(audit.zero_latency_shift_verified);
    assert_eq!(audit.total_graph_latency, 72);
    assert_eq!(audit.parallel_branch_compensation.get(&1), Some(&48));

    let fp_before = graph.state_fingerprint();
    let mut a = BTreeSet::new();
    a.insert(1);
    let mut b = BTreeSet::new();
    b.insert(2);
    let plans = match graph.toggle_ab_group(&a, &b, true, 100) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "A/B 切换失败：{}", e);
            return;
        }
    };
    assert_eq!(plans.len(), 2);
    let fp_after = graph.state_fingerprint();
    assert_ne!(fp_before, fp_after);
}

#[test]
fn batch_bypass_rejects_duplicate_and_unknown_nodes() {
    let mut graph = GraphBypassCoordinator::new();
    assert!(
        graph
            .register_node(GraphNodeSpec {
                node_id: 10,
                label: String::from("限幅器"),
                config: BypassConfig::standard(48_000, 2, 0),
                upstream_ids: BTreeSet::new(),
            })
            .is_ok()
    );

    let dup = [
        BatchBypassEntry {
            node_id: 10,
            target_bypassed: true,
        },
        BatchBypassEntry {
            node_id: 10,
            target_bypassed: false,
        },
    ];
    let err_dup = graph.apply_batch_bypass(&dup, 0);
    assert!(err_dup.is_err());

    let missing = [BatchBypassEntry {
        node_id: 999,
        target_bypassed: true,
    }];
    let err_missing = graph.apply_batch_bypass(&missing, 0);
    assert!(err_missing.is_err());
    if let Err(e) = err_missing {
        assert!(e.to_string().contains("批量旁通事务校验失败"));
    }
}
