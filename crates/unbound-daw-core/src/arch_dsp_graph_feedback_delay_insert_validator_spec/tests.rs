use super::{
    DelayInsertPoint, EdgeId, EdgeKind, FeedbackDelayInsertValidator, GraphEdge, GraphNode,
    InsertPointStatus, InsertSlotId, InsertSlotPolicy, NodeId, NodeRole, ValidationIssueKind,
    ValidatorConfig, ValidatorError,
};

fn make_node(id: u64, role: NodeRole) -> GraphNode {
    GraphNode {
        id: NodeId::new(id),
        label: format!("node_{id}"),
        role,
        sample_rate_hz: 48_000,
        channel_count: 2,
        internal_latency_samples: 0,
        allows_feedback_insert: true,
        bypassed: false,
    }
}

fn make_edge(id: u64, source: u64, target: u64, kind: EdgeKind, gain_db: f64) -> GraphEdge {
    GraphEdge {
        id: EdgeId::new(id),
        source: NodeId::new(source),
        target: NodeId::new(target),
        kind,
        channel_count: 2,
        gain_db,
        muted: false,
    }
}

fn make_insert(id: u64, edge_id: u64, delay_samples: u64) -> DelayInsertPoint {
    DelayInsertPoint {
        id: InsertSlotId::new(id),
        edge_id: EdgeId::new(edge_id),
        delay_samples,
        min_delay_samples: 1,
        max_delay_samples: 4_096,
        policy: InsertSlotPolicy::AllowFeedbackDelay,
        realtime_safe: true,
        active: true,
    }
}

#[test]
fn rejects_invalid_validator_config() {
    let zero_block = ValidatorConfig {
        block_size_samples: 0,
        ..ValidatorConfig::default()
    };
    assert_eq!(
        FeedbackDelayInsertValidator::new(zero_block).err(),
        Some(ValidatorError::ZeroBlockSize)
    );

    let nan_gain = ValidatorConfig {
        max_feedback_gain_db: f64::NAN,
        ..ValidatorConfig::default()
    };
    assert_eq!(
        FeedbackDelayInsertValidator::new(nan_gain).err(),
        Some(ValidatorError::NonFiniteFeedbackGainLimit)
    );

    let zero_budget = ValidatorConfig {
        max_total_loop_delay_samples: 0,
        ..ValidatorConfig::default()
    };
    assert_eq!(
        FeedbackDelayInsertValidator::new(zero_budget).err(),
        Some(ValidatorError::ZeroLoopDelayBudget)
    );
}

#[test]
fn acyclic_graph_passes_without_inserts() {
    let Ok(validator) = FeedbackDelayInsertValidator::new(ValidatorConfig::default()) else {
        return;
    };
    let nodes = vec![
        make_node(1, NodeRole::Input),
        make_node(2, NodeRole::Processor),
        make_node(3, NodeRole::Output),
    ];
    let edges = vec![
        make_edge(10, 1, 2, EdgeKind::Signal, 0.0),
        make_edge(11, 2, 3, EdgeKind::Signal, 0.0),
    ];
    let report = validator.validate(&nodes, &edges, &[]);
    assert!(report.is_valid);
    assert_eq!(report.summary.cycle_count, 0);
    assert_eq!(report.summary.valid_cycle_count, 0);
    assert_eq!(report.summary.invalid_cycle_count, 0);
}

#[test]
fn valid_feedback_cycle_with_delay_insert_passes() {
    let Ok(validator) = FeedbackDelayInsertValidator::new(ValidatorConfig::default()) else {
        return;
    };
    let nodes = vec![
        make_node(1, NodeRole::Bus),
        make_node(2, NodeRole::Processor),
    ];
    let edges = vec![
        make_edge(10, 1, 2, EdgeKind::Signal, 0.0),
        make_edge(11, 2, 1, EdgeKind::FeedbackReturn, -3.0),
    ];
    let inserts = vec![make_insert(100, 11, 64)];

    let report = validator.validate(&nodes, &edges, &inserts);
    assert!(report.is_valid);
    assert_eq!(report.summary.cycle_count, 1);
    assert_eq!(report.summary.valid_cycle_count, 1);
    assert_eq!(report.summary.invalid_cycle_count, 0);
    assert_eq!(report.insert_results.len(), 1);
    assert_eq!(report.insert_results[0].status, InsertPointStatus::Valid);
    assert_eq!(report.insert_results[0].covers_cycle_count, 1);
    assert_eq!(report.insert_results[0].effective_delay_samples, 64);
}

#[test]
fn detects_zero_delay_cycle_and_recommends_feedback_edge() {
    let Ok(validator) = FeedbackDelayInsertValidator::new(ValidatorConfig::default()) else {
        return;
    };
    let nodes = vec![
        make_node(1, NodeRole::Bus),
        make_node(2, NodeRole::Processor),
    ];
    let edges = vec![
        make_edge(10, 1, 2, EdgeKind::Signal, 0.0),
        make_edge(11, 2, 1, EdgeKind::FeedbackReturn, -2.0),
    ];

    let report = validator.validate(&nodes, &edges, &[]);
    assert!(!report.is_valid);
    assert_eq!(report.summary.invalid_cycle_count, 1);
    assert!(
        report
            .issues
            .iter()
            .any(|issue| issue.kind == ValidationIssueKind::ZeroDelayFeedbackCycle)
    );

    let recs = validator.recommend_insert_edges(&nodes, &edges, &[]);
    assert_eq!(recs, vec![EdgeId::new(11)]);
}

#[test]
fn detects_self_loop_without_valid_delay() {
    let Ok(validator) = FeedbackDelayInsertValidator::new(ValidatorConfig::default()) else {
        return;
    };
    let nodes = vec![make_node(1, NodeRole::DelayLine)];
    let edges = vec![make_edge(10, 1, 1, EdgeKind::FeedbackReturn, -1.0)];

    let report = validator.validate(&nodes, &edges, &[]);
    assert!(!report.is_valid);
    assert_eq!(report.summary.cycle_count, 1);
    assert_eq!(report.cycles[0].nodes, vec![NodeId::new(1)]);
    assert_eq!(report.cycles[0].edges, vec![EdgeId::new(10)]);
}

#[test]
fn rejects_insert_below_block_size_and_policy_forbidden() {
    let Ok(validator) = FeedbackDelayInsertValidator::new(ValidatorConfig::default()) else {
        return;
    };
    let nodes = vec![make_node(1, NodeRole::Bus), make_node(2, NodeRole::Bus)];
    let edges = vec![
        make_edge(10, 1, 2, EdgeKind::Signal, 0.0),
        make_edge(11, 2, 1, EdgeKind::FeedbackReturn, -3.0),
    ];
    let mut bad_insert = make_insert(100, 11, 32);
    bad_insert.policy = InsertSlotPolicy::ForbidFeedbackDelay;
    bad_insert.realtime_safe = false;

    let report = validator.validate(&nodes, &edges, &[bad_insert]);
    assert!(!report.is_valid);
    assert!(
        report
            .issues
            .iter()
            .any(|issue| issue.kind == ValidationIssueKind::DelayBelowBlockSize)
    );
    assert!(
        report
            .issues
            .iter()
            .any(|issue| issue.kind == ValidationIssueKind::SlotPolicyForbidsFeedback)
    );
    assert!(
        report
            .issues
            .iter()
            .any(|issue| issue.kind == ValidationIssueKind::NonRealtimeInsert)
    );
}

#[test]
fn rejects_feedback_gain_above_limit_and_delay_budget_exceeded() {
    let config = ValidatorConfig {
        max_feedback_gain_db: -1.0,
        max_total_loop_delay_samples: 512,
        ..ValidatorConfig::default()
    };
    let Ok(validator) = FeedbackDelayInsertValidator::new(config) else {
        return;
    };
    let mut n1 = make_node(1, NodeRole::Bus);
    n1.internal_latency_samples = 200;
    let n2 = make_node(2, NodeRole::Processor);
    let edges = vec![
        make_edge(10, 1, 2, EdgeKind::Signal, 1.0),
        make_edge(11, 2, 1, EdgeKind::FeedbackReturn, 0.0),
    ];
    let inserts = vec![make_insert(100, 11, 400)];

    let report = validator.validate(&[n1, n2], &edges, &inserts);
    assert!(!report.is_valid);
    assert!(
        report
            .issues
            .iter()
            .any(|issue| issue.kind == ValidationIssueKind::FeedbackGainExceeded)
    );
    assert!(
        report
            .issues
            .iter()
            .any(|issue| issue.kind == ValidationIssueKind::LoopDelayBudgetExceeded)
    );
}

#[test]
fn marks_insert_outside_cycle_as_redundant() {
    let Ok(validator) = FeedbackDelayInsertValidator::new(ValidatorConfig::default()) else {
        return;
    };
    let nodes = vec![
        make_node(1, NodeRole::Input),
        make_node(2, NodeRole::Output),
    ];
    let edges = vec![make_edge(10, 1, 2, EdgeKind::Signal, 0.0)];
    let inserts = vec![make_insert(100, 10, 128)];

    let report = validator.validate(&nodes, &edges, &inserts);
    assert!(report.is_valid);
    assert_eq!(report.summary.redundant_insert_count, 1);
    assert_eq!(
        report.insert_results[0].status,
        InsertPointStatus::RedundantOutsideCycle
    );
}

#[test]
fn rejects_bypassed_endpoint_and_explicit_tag_requirement() {
    let config = ValidatorConfig {
        require_explicit_feedback_edge: true,
        allow_bypassed_delay_in_cycle: false,
        ..ValidatorConfig::default()
    };
    let Ok(validator) = FeedbackDelayInsertValidator::new(config) else {
        return;
    };
    let mut n1 = make_node(1, NodeRole::Bus);
    n1.bypassed = true;
    let n2 = make_node(2, NodeRole::Processor);
    let edges = vec![
        make_edge(10, 1, 2, EdgeKind::Signal, 0.0),
        make_edge(11, 2, 1, EdgeKind::Signal, -3.0),
    ];
    let inserts = vec![make_insert(100, 11, 128)];

    let report = validator.validate(&[n1, n2], &edges, &inserts);
    assert!(!report.is_valid);
    assert!(
        report
            .issues
            .iter()
            .any(|issue| issue.kind == ValidationIssueKind::InactiveOrBypassedDelay)
    );
    assert!(
        report
            .issues
            .iter()
            .any(|issue| issue.kind == ValidationIssueKind::MissingExplicitFeedbackTag)
    );
}

#[test]
fn validates_single_insert_and_reports_missing_edge() {
    let Ok(validator) = FeedbackDelayInsertValidator::new(ValidatorConfig::default()) else {
        return;
    };
    let nodes = vec![make_node(1, NodeRole::Bus), make_node(2, NodeRole::Bus)];
    let edges = vec![
        make_edge(10, 1, 2, EdgeKind::Signal, 0.0),
        make_edge(11, 2, 1, EdgeKind::FeedbackReturn, -2.0),
    ];
    let valid_slot = make_insert(100, 11, 64);
    let result = validator.validate_single_insert(&nodes, &edges, &valid_slot);
    assert!(result.is_ok());
    if let Ok(item) = result {
        assert_eq!(item.status, InsertPointStatus::Valid);
        assert_eq!(item.covers_cycle_count, 1);
    }

    let missing_slot = make_insert(101, 999, 64);
    assert_eq!(
        validator.validate_single_insert(&nodes, &edges, &missing_slot),
        Err(ValidatorError::MissingEdge(EdgeId::new(999)))
    );
}
