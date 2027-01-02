use super::{
    BufferBlockSubdivBudgetPolicy, EventKind, SubBlockEvent, SubBlockSlice, SubdivBudgetError,
    ViolationCode, ViolationSeverity, compute_block_deadline_ns, plan_and_audit_subdiv_budget,
    summarize_budget_report_zh, validate_policy, verify_slice_coverage,
};
use std::collections::BTreeMap;

fn make_event(
    event_id: u64,
    node_id: u32,
    sample_offset: u32,
    kind: EventKind,
    priority: u8,
    requires_hard_split: bool,
) -> SubBlockEvent {
    SubBlockEvent {
        event_id,
        node_id,
        sample_offset,
        kind,
        priority,
        requires_hard_split,
    }
}

#[test]
fn studio_default_policy_splits_empty_block_evenly() {
    let policy = BufferBlockSubdivBudgetPolicy::studio_default(48_000, 256);
    assert!(validate_policy(&policy).is_ok());

    let report = match plan_and_audit_subdiv_budget(&policy, &[]) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };

    assert!(report.is_budget_compliant());
    assert_eq!(report.error_violation_count(), 0);
    assert_eq!(report.slices.len(), 4);
    assert_eq!(report.total_frames_covered, 256);
    assert_eq!(report.total_events_scheduled, 0);
    assert_eq!(report.total_coalesced_events, 0);
    assert!(report.violations.is_empty());
    for (idx, slice) in report.slices.iter().enumerate() {
        assert_eq!(slice.slice_index as usize, idx);
        assert_eq!(slice.frame_count, 64);
    }
}

#[test]
fn policy_validation_rejects_invalid_sample_rate_and_block_frames() {
    let mut bad_rate = BufferBlockSubdivBudgetPolicy::studio_default(48_000, 256);
    bad_rate.sample_rate_hz = 4_000;
    let err_rate = validate_policy(&bad_rate);
    assert_eq!(
        err_rate,
        Err(SubdivBudgetError::InvalidSampleRate {
            sample_rate_hz: 4_000
        })
    );
    if let Err(e) = err_rate {
        assert!(e.to_string().contains("采样率"));
    }

    let mut bad_block = BufferBlockSubdivBudgetPolicy::studio_default(48_000, 256);
    bad_block.host_block_frames = 0;
    let err_block = validate_policy(&bad_block);
    assert_eq!(
        err_block,
        Err(SubdivBudgetError::InvalidHostBlockFrames {
            host_block_frames: 0
        })
    );
    if let Err(e) = err_block {
        assert!(e.to_string().contains("宿主块帧数"));
    }
}

#[test]
fn policy_validation_rejects_invalid_bounds_limits_and_alignment() {
    let mut bad_bounds = BufferBlockSubdivBudgetPolicy::studio_default(48_000, 256);
    bad_bounds.min_subblock_frames = 128;
    bad_bounds.max_subblock_frames = 64;
    assert!(matches!(
        validate_policy(&bad_bounds),
        Err(SubdivBudgetError::InvalidSubblockBounds { .. })
    ));

    let mut bad_subblocks = BufferBlockSubdivBudgetPolicy::studio_default(48_000, 256);
    bad_subblocks.max_subblocks_per_host_block = 0;
    assert!(matches!(
        validate_policy(&bad_subblocks),
        Err(SubdivBudgetError::InvalidSubblockCountLimit { max_subblocks: 0 })
    ));

    let mut bad_ev_limit = BufferBlockSubdivBudgetPolicy::studio_default(48_000, 256);
    bad_ev_limit.max_events_per_subblock = 0;
    assert!(matches!(
        validate_policy(&bad_ev_limit),
        Err(SubdivBudgetError::InvalidEventLimit { .. })
    ));

    let mut bad_bps = BufferBlockSubdivBudgetPolicy::studio_default(48_000, 256);
    bad_bps.max_budget_utilization_bps = 12_000;
    assert!(matches!(
        validate_policy(&bad_bps),
        Err(SubdivBudgetError::InvalidUtilizationBps { bps: 12_000 })
    ));

    let mut bad_align = BufferBlockSubdivBudgetPolicy::studio_default(48_000, 256);
    bad_align.enforce_simd_alignment_frames = 6;
    assert!(matches!(
        validate_policy(&bad_align),
        Err(SubdivBudgetError::InvalidSimdAlignment { alignment: 6, .. })
    ));
}

#[test]
fn rejects_duplicate_event_ids_and_out_of_range_offsets() {
    let policy = BufferBlockSubdivBudgetPolicy::studio_default(48_000, 128);
    let dup_events = vec![
        make_event(10, 1, 16, EventKind::MidiNote, 1, false),
        make_event(10, 2, 32, EventKind::MidiNote, 1, false),
    ];
    let dup_res = plan_and_audit_subdiv_budget(&policy, &dup_events);
    assert_eq!(
        dup_res,
        Err(SubdivBudgetError::DuplicateEventId { event_id: 10 })
    );
    if let Err(err) = dup_res {
        assert!(err.to_string().contains("重复的事件编号"));
    }

    let oob_events = vec![make_event(
        20,
        1,
        128,
        EventKind::ParameterAutomation,
        2,
        false,
    )];
    let oob_res = plan_and_audit_subdiv_budget(&policy, &oob_events);
    assert_eq!(
        oob_res,
        Err(SubdivBudgetError::EventOffsetOutOfRange {
            event_id: 20,
            sample_offset: 128,
            host_block_frames: 128
        })
    );
    if let Err(err) = oob_res {
        assert!(err.to_string().contains("采样偏移"));
    }
}

#[test]
fn hard_split_events_create_exact_sample_accurate_boundaries() {
    let policy = BufferBlockSubdivBudgetPolicy::studio_default(48_000, 256);
    let events = vec![
        make_event(1, 100, 32, EventKind::TransportBoundary, 0, false),
        make_event(2, 101, 96, EventKind::PluginBypassToggle, 1, true),
        make_event(3, 102, 192, EventKind::TempoMapChange, 0, false),
    ];

    let report = match plan_and_audit_subdiv_budget(&policy, &events) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };

    assert!(report.is_budget_compliant());
    assert!(report.hard_split_offsets.contains(&32));
    assert!(report.hard_split_offsets.contains(&96));
    assert!(report.hard_split_offsets.contains(&192));
    assert_eq!(report.total_coalesced_events, 0);

    let starts: Vec<u32> = report.slices.iter().map(|s| s.start_frame).collect();
    assert!(starts.contains(&0));
    assert!(starts.contains(&32));
    assert!(starts.contains(&96));
    assert!(starts.contains(&192));
}

#[test]
fn soft_events_within_coalesce_window_merge_into_current_slice() {
    let policy = BufferBlockSubdivBudgetPolicy::studio_default(48_000, 128);
    let events = vec![
        make_event(1, 7, 32, EventKind::MidiNote, 1, false),
        make_event(2, 7, 35, EventKind::ParameterAutomation, 2, false),
        make_event(3, 8, 36, EventKind::ParameterAutomation, 2, false),
    ];

    let report = match plan_and_audit_subdiv_budget(&policy, &events) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };

    assert!(report.is_budget_compliant());
    assert_eq!(report.total_events_scheduled, 3);
    assert_eq!(report.total_coalesced_events, 2);
    assert_eq!(report.node_event_histogram.get(&7), Some(&2));
    assert_eq!(report.node_event_histogram.get(&8), Some(&1));

    let slice_at_32 = report.slices.iter().find(|s| s.start_frame == 32);
    assert!(slice_at_32.is_some());
    if let Some(slice) = slice_at_32 {
        assert_eq!(slice.event_ids, vec![1, 2, 3]);
        assert_eq!(slice.coalesced_event_count, 2);
        assert_eq!(
            slice.event_counts_by_kind.get(&EventKind::MidiNote),
            Some(&1)
        );
        assert_eq!(
            slice
                .event_counts_by_kind
                .get(&EventKind::ParameterAutomation),
            Some(&2)
        );
    }
}

#[test]
fn deterministic_plan_is_invariant_under_input_event_order() {
    let policy = BufferBlockSubdivBudgetPolicy::studio_default(48_000, 256);
    let forward = vec![
        make_event(1, 10, 0, EventKind::MidiNote, 2, false),
        make_event(2, 10, 48, EventKind::ParameterAutomation, 1, false),
        make_event(3, 11, 48, EventKind::MidiNote, 0, false),
        make_event(4, 12, 128, EventKind::TransportBoundary, 0, true),
    ];
    let reversed = vec![
        make_event(4, 12, 128, EventKind::TransportBoundary, 0, true),
        make_event(2, 10, 48, EventKind::ParameterAutomation, 1, false),
        make_event(3, 11, 48, EventKind::MidiNote, 0, false),
        make_event(1, 10, 0, EventKind::MidiNote, 2, false),
    ];

    let rep_a = match plan_and_audit_subdiv_budget(&policy, &forward) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let rep_b = match plan_and_audit_subdiv_budget(&policy, &reversed) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(rep_a, rep_b);
}

#[test]
fn detects_subblock_count_event_limits_and_time_budget_overrun() {
    let mut policy = BufferBlockSubdivBudgetPolicy::studio_default(48_000, 128);
    policy.max_subblocks_per_host_block = 2;
    policy.max_events_per_host_block = 3;
    policy.max_events_per_subblock = 2;
    policy.per_frame_dsp_ns = 30_000;
    policy.max_budget_utilization_bps = 5_000;

    let events = vec![
        make_event(1, 1, 0, EventKind::MidiNote, 0, false),
        make_event(2, 1, 1, EventKind::MidiNote, 1, false),
        make_event(3, 1, 2, EventKind::MidiNote, 2, false),
        make_event(4, 2, 32, EventKind::TransportBoundary, 0, true),
        make_event(5, 3, 64, EventKind::TransportBoundary, 0, true),
    ];

    let report = match plan_and_audit_subdiv_budget(&policy, &events) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };

    assert!(!report.is_budget_compliant());
    assert!(report.error_violation_count() >= 4);
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.code == ViolationCode::SubblockCountExceeded)
    );
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.code == ViolationCode::TotalEventsExceeded)
    );
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.code == ViolationCode::SubblockEventsExceeded)
    );
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.code == ViolationCode::TimeBudgetExceeded)
    );
    for v in &report.violations {
        assert!(!v.to_string().is_empty());
    }
}

#[test]
fn short_unaligned_hard_split_emits_warnings_without_breaking_compliance() {
    let policy = BufferBlockSubdivBudgetPolicy::studio_default(48_000, 128);
    let events = vec![make_event(1, 5, 5, EventKind::TransportBoundary, 0, true)];

    let report = match plan_and_audit_subdiv_budget(&policy, &events) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };

    assert!(report.is_budget_compliant());
    assert_eq!(report.error_violation_count(), 0);
    assert!(report.violations.iter().any(|v| {
        v.code == ViolationCode::SubblockTooShort && v.severity == ViolationSeverity::Warning
    }));
    assert!(report.violations.iter().any(|v| {
        v.code == ViolationCode::SimdAlignmentMismatch && v.severity == ViolationSeverity::Warning
    }));
}

#[test]
fn verify_slice_coverage_catches_empty_gap_zero_frame_and_mismatch() {
    assert!(matches!(
        verify_slice_coverage(64, &[]),
        Err(SubdivBudgetError::InvalidSliceCoverage { .. })
    ));

    let bad_gap = vec![
        SubBlockSlice {
            slice_index: 0,
            start_frame: 0,
            frame_count: 32,
            event_ids: Vec::new(),
            event_counts_by_kind: BTreeMap::new(),
            coalesced_event_count: 0,
            estimated_cost_ns: 0,
        },
        SubBlockSlice {
            slice_index: 1,
            start_frame: 36,
            frame_count: 28,
            event_ids: Vec::new(),
            event_counts_by_kind: BTreeMap::new(),
            coalesced_event_count: 0,
            estimated_cost_ns: 0,
        },
    ];
    assert!(matches!(
        verify_slice_coverage(64, &bad_gap),
        Err(SubdivBudgetError::InvalidSliceCoverage { .. })
    ));

    let bad_total = vec![SubBlockSlice {
        slice_index: 0,
        start_frame: 0,
        frame_count: 48,
        event_ids: Vec::new(),
        event_counts_by_kind: BTreeMap::new(),
        coalesced_event_count: 0,
        estimated_cost_ns: 0,
    }];
    assert!(matches!(
        verify_slice_coverage(64, &bad_total),
        Err(SubdivBudgetError::InvalidSliceCoverage { .. })
    ));
}

#[test]
fn compute_block_deadline_and_chinese_summary_format() {
    let d48 = compute_block_deadline_ns(48, 48_000);
    assert_eq!(d48, Ok(1_000_000));

    let d96 = compute_block_deadline_ns(96, 96_000);
    assert_eq!(d96, Ok(1_000_000));

    let policy = BufferBlockSubdivBudgetPolicy::studio_default(48_000, 128);
    let report = match plan_and_audit_subdiv_budget(&policy, &[]) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let summary = summarize_budget_report_zh(&report);
    assert!(summary.contains("块切分预算审计通过"));
    assert!(summary.contains("覆盖 128 帧"));
    assert_eq!(EventKind::TransportBoundary.label_zh(), "走带边界");
    assert_eq!(EventKind::MidiNote.label_zh(), "音符事件");
    assert_eq!(EventKind::ParameterAutomation.label_zh(), "参数自动化");
    assert_eq!(EventKind::PluginBypassToggle.label_zh(), "旁通切换");
    assert_eq!(EventKind::TempoMapChange.label_zh(), "速度变更");
}
