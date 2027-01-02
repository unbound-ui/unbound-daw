use super::{
    AudioEdgeSpec, AudioGraphSpec, AudioNodeSpec, PdcCapPolicy, PdcOverflowMode, PdcViolationCode,
    format_errors_zh, render_report_summary_zh, samples_to_ms, validate_and_allocate,
};

fn node(id: &str, latency_samples: u64, bypassed: bool) -> AudioNodeSpec {
    AudioNodeSpec {
        id: id.to_string(),
        latency_samples,
        bypassed,
        channels: None,
        extra_buffer_samples: 0,
    }
}

fn edge(id: &str, from: &str, to: &str, is_feedback: bool, delay: u64) -> AudioEdgeSpec {
    AudioEdgeSpec {
        id: id.to_string(),
        from: from.to_string(),
        to: to.to_string(),
        channels: None,
        is_feedback,
        explicit_delay_samples: delay,
    }
}

#[test]
fn test_parallel_dag_pdc_alignment_and_summary() {
    let policy = PdcCapPolicy::default_studio();
    let graph = AudioGraphSpec {
        nodes: vec![
            node("in", 0, false),
            node("heavy_fx", 512, false),
            node("dry_fx", 64, false),
            node("mix", 0, false),
        ],
        edges: vec![
            edge("e1", "in", "heavy_fx", false, 0),
            edge("e2", "in", "dry_fx", false, 0),
            edge("e3", "heavy_fx", "mix", false, 0),
            edge("e4", "dry_fx", "mix", false, 0),
        ],
    };

    let report = match validate_and_allocate(&graph, &policy) {
        Ok(r) => r,
        Err(errs) => {
            assert!(errs.is_empty(), "预期成功但出现错误: {:?}", errs);
            return;
        }
    };

    assert_eq!(report.total_graph_latency_samples, 512);
    assert_eq!(
        report.edge_plans.get("e4").map(|p| p.applied_delay_samples),
        Some(448)
    );
    assert_eq!(report.total_compensation_buffer_samples, 896);
    assert!(report.warnings.is_empty());

    let summary = render_report_summary_zh(&report, policy.sample_rate_hz);
    assert!(summary.contains("512 采样点"));
    assert!(summary.contains("896 采样点"));
}

#[test]
fn test_bypassed_node_has_zero_effective_latency() {
    let policy = PdcCapPolicy::default_studio();
    let graph = AudioGraphSpec {
        nodes: vec![
            node("in", 0, false),
            node("eq", 1024, true),
            node("out", 0, false),
        ],
        edges: vec![
            edge("e1", "in", "eq", false, 0),
            edge("e2", "eq", "out", false, 0),
        ],
    };

    let report = match validate_and_allocate(&graph, &policy) {
        Ok(r) => r,
        Err(errs) => {
            assert!(errs.is_empty(), "预期成功但出现错误: {:?}", errs);
            return;
        }
    };

    assert_eq!(report.total_graph_latency_samples, 0);
    assert_eq!(
        report
            .node_plans
            .get("eq")
            .map(|n| n.effective_latency_samples),
        Some(0)
    );
}

#[test]
fn test_reject_unmarked_feedback_cycle() {
    let policy = PdcCapPolicy::default_studio();
    let graph = AudioGraphSpec {
        nodes: vec![node("a", 32, false), node("b", 64, false)],
        edges: vec![
            edge("e1", "a", "b", false, 0),
            edge("e2", "b", "a", false, 16),
        ],
    };

    let errs = match validate_and_allocate(&graph, &policy) {
        Ok(_) => {
            assert!(false, "预期检测出未标记的反馈环路");
            return;
        }
        Err(e) => e,
    };

    assert!(
        errs.iter()
            .any(|e| e.code == PdcViolationCode::UnmarkedFeedbackCycle)
    );
    let formatted = format_errors_zh(&errs);
    assert!(formatted.contains("未标记为反馈边"));
}

#[test]
fn test_explicit_feedback_cycle_budget_and_zero_delay() {
    let mut policy = PdcCapPolicy::default_studio();
    policy.max_feedback_loop_delay_samples = 200;

    let ok_graph = AudioGraphSpec {
        nodes: vec![node("a", 40, false), node("b", 60, false)],
        edges: vec![
            edge("e1", "a", "b", false, 0),
            edge("fb", "b", "a", true, 100),
        ],
    };

    let report = match validate_and_allocate(&ok_graph, &policy) {
        Ok(r) => r,
        Err(errs) => {
            assert!(errs.is_empty(), "预期通过反馈预算校验: {:?}", errs);
            return;
        }
    };
    assert_eq!(report.feedback_cycles.len(), 1);
    assert_eq!(report.feedback_cycles[0].round_trip_samples, 200);
    assert!(report.feedback_cycles[0].within_budget);

    let zero_delay_graph = AudioGraphSpec {
        nodes: vec![node("a", 40, false), node("b", 60, false)],
        edges: vec![
            edge("e1", "a", "b", false, 0),
            edge("fb", "b", "a", true, 0),
        ],
    };
    let zero_errs = match validate_and_allocate(&zero_delay_graph, &policy) {
        Ok(_) => {
            assert!(false, "预期拒绝零延迟反馈边");
            return;
        }
        Err(e) => e,
    };
    assert!(
        zero_errs
            .iter()
            .any(|e| e.code == PdcViolationCode::FeedbackLoopZeroDelay)
    );

    let over_graph = AudioGraphSpec {
        nodes: vec![node("a", 40, false), node("b", 60, false)],
        edges: vec![
            edge("e1", "a", "b", false, 0),
            edge("fb", "b", "a", true, 150),
        ],
    };
    let over_errs = match validate_and_allocate(&over_graph, &policy) {
        Ok(_) => {
            assert!(false, "预期拒绝超预算反馈边");
            return;
        }
        Err(e) => e,
    };
    assert!(
        over_errs
            .iter()
            .any(|e| e.code == PdcViolationCode::FeedbackLoopBudgetExceeded)
    );
}

#[test]
fn test_overflow_reject_and_clamp_modes() {
    let mut policy = PdcCapPolicy::default_studio();
    policy.max_compensation_buffer_samples = 256;
    policy.max_total_graph_buffer_samples = 1024;
    policy.overflow_mode = PdcOverflowMode::Reject;

    let graph = AudioGraphSpec {
        nodes: vec![
            node("in", 0, false),
            node("heavy", 512, false),
            node("dry", 0, false),
            node("mix", 0, false),
        ],
        edges: vec![
            edge("e1", "in", "heavy", false, 0),
            edge("e2", "in", "dry", false, 0),
            edge("e3", "heavy", "mix", false, 0),
            edge("e4", "dry", "mix", false, 0),
        ],
    };

    let reject_errs = match validate_and_allocate(&graph, &policy) {
        Ok(_) => {
            assert!(false, "预期在 Reject 模式下拒绝超限补偿缓冲");
            return;
        }
        Err(e) => e,
    };
    assert!(
        reject_errs
            .iter()
            .any(|e| e.code == PdcViolationCode::EdgeCompensationBufferExceeded)
    );

    policy.overflow_mode = PdcOverflowMode::ClampWithWarning;
    let clamped = match validate_and_allocate(&graph, &policy) {
        Ok(r) => r,
        Err(errs) => {
            assert!(
                errs.is_empty(),
                "预期在 ClampWithWarning 模式下通过: {:?}",
                errs
            );
            return;
        }
    };
    assert_eq!(
        clamped
            .edge_plans
            .get("e4")
            .map(|p| p.applied_delay_samples),
        Some(256)
    );
    assert_eq!(clamped.edge_plans.get("e4").map(|p| p.clamped), Some(true));
    assert_eq!(clamped.warnings.len(), 1);
}

#[test]
fn test_total_graph_buffer_budget_exceeded() {
    let mut policy = PdcCapPolicy::default_studio();
    policy.max_compensation_buffer_samples = 200;
    policy.max_total_graph_buffer_samples = 200;

    let graph = AudioGraphSpec {
        nodes: vec![AudioNodeSpec {
            id: "buf_node".to_string(),
            latency_samples: 0,
            bypassed: false,
            channels: Some(2),
            extra_buffer_samples: 150,
        }],
        edges: vec![],
    };

    let errs = match validate_and_allocate(&graph, &policy) {
        Ok(_) => {
            assert!(false, "预期拒绝超过全图总缓冲预算的配置");
            return;
        }
        Err(e) => e,
    };
    assert!(
        errs.iter()
            .any(|e| e.code == PdcViolationCode::TotalGraphBufferExceeded)
    );
}

#[test]
fn test_invalid_policy_and_samples_to_ms() {
    let mut policy = PdcCapPolicy::default_studio();
    policy.sample_rate_hz = 0;
    policy.block_size_samples = 0;
    let errs = policy.validate();
    assert!(errs.len() >= 2);
    assert!(samples_to_ms(480, 0).is_none());
    let ms = samples_to_ms(480, 48_000).unwrap_or(0.0);
    assert!((ms - 10.0).abs() < 1e-6);
}
