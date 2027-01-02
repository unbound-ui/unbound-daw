use super::{
    ClapStateContext, StateContextStreamError, StateOperation, StreamPolicy, StreamTransferRequest,
    classify_and_validate, summarize_by_context, validate_batch, validate_transfer,
};
use std::collections::BTreeMap;

#[test]
fn context_raw_roundtrip_and_labels() {
    for ctx in ClapStateContext::all() {
        let raw = ctx.to_raw();
        let parsed = ClapStateContext::from_raw(raw);
        assert_eq!(parsed, Ok(ctx));
        assert!(!ctx.label_zh().is_empty());
    }
    assert_eq!(
        ClapStateContext::from_raw(99),
        Err(StateContextStreamError::UnknownContextCode(99))
    );
    assert!(!ClapStateContext::Preset.preserves_linked_file_refs());
    assert!(ClapStateContext::Project.preserves_linked_file_refs());
    assert!(ClapStateContext::Duplicate.preserves_linked_file_refs());
    assert!(ClapStateContext::Preset.requires_deterministic_header());
    assert!(ClapStateContext::Project.requires_deterministic_header());
    assert!(!ClapStateContext::Duplicate.requires_deterministic_header());
}

#[test]
fn default_policy_is_valid_and_ordered() {
    let policy = StreamPolicy::default_policy();
    assert_eq!(policy.validate(), Ok(()));
    let preset = policy.limit_for(ClapStateContext::Preset);
    let duplicate = policy.limit_for(ClapStateContext::Duplicate);
    let project = policy.limit_for(ClapStateContext::Project);
    assert!(preset.is_ok() && duplicate.is_ok() && project.is_ok());
    if let (Ok(p), Ok(d), Ok(pr)) = (preset, duplicate, project) {
        assert!(p < d);
        assert!(d < pr);
        assert!(pr <= policy.hard_cap_bytes);
    }
}

#[test]
fn policy_rejects_invalid_limits() {
    let mut policy = StreamPolicy::default_policy();
    let too_high = policy.hard_cap_bytes.saturating_add(1);
    assert_eq!(
        policy.set_context_limit(ClapStateContext::Preset, too_high),
        Err(StateContextStreamError::ContextLimitExceedsHardCap {
            context: ClapStateContext::Preset,
            limit_bytes: too_high,
            hard_cap_bytes: policy.hard_cap_bytes,
        })
    );

    policy.min_payload_bytes = 128;
    assert_eq!(
        policy.set_context_limit(ClapStateContext::Preset, 64),
        Err(StateContextStreamError::InvalidMinPayload {
            min_bytes: 128,
            limit_bytes: 64,
        })
    );

    policy.per_context_limits.remove(&ClapStateContext::Project);
    assert_eq!(
        policy.validate(),
        Err(StateContextStreamError::ContextLimitMissing(
            ClapStateContext::Project
        ))
    );

    policy.hard_cap_bytes = 0;
    assert_eq!(
        policy.validate(),
        Err(StateContextStreamError::InvalidHardCap(0))
    );
}

#[test]
fn validate_transfer_success_and_utilization() {
    let mut policy = StreamPolicy::default_policy();
    assert_eq!(
        policy.set_context_limit(ClapStateContext::Preset, 1000),
        Ok(())
    );
    let report = classify_and_validate(
        &policy,
        "  com.unbound.synth  ",
        1,
        StateOperation::Save,
        "clap-bin-v1",
        100,
        400,
    );
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.plugin_id, "com.unbound.synth");
        assert_eq!(r.context, ClapStateContext::Preset);
        assert_eq!(r.operation, StateOperation::Save);
        assert_eq!(r.total_bytes, 500);
        assert_eq!(r.limit_bytes, 1000);
        assert_eq!(r.remaining_bytes, 500);
        assert_eq!(r.utilization_per_mille, 500);
    }
}

#[test]
fn validate_transfer_rejects_boundary_violations() {
    let policy = StreamPolicy::default_policy();

    let empty = StreamTransferRequest {
        plugin_id: "   ".to_string(),
        context: ClapStateContext::Preset,
        operation: StateOperation::Load,
        format_tag: "clap-bin-v1".to_string(),
        header_bytes: 16,
        payload_bytes: 32,
    };
    assert_eq!(
        validate_transfer(&policy, &empty),
        Err(StateContextStreamError::EmptyPluginId)
    );

    let bad_format = StreamTransferRequest {
        plugin_id: "com.unbound.eq".to_string(),
        format_tag: "legacy-xml".to_string(),
        ..empty.clone()
    };
    assert_eq!(
        validate_transfer(&policy, &bad_format),
        Err(StateContextStreamError::UnsupportedFormat(
            "legacy-xml".to_string()
        ))
    );

    let big_header = StreamTransferRequest {
        plugin_id: "com.unbound.eq".to_string(),
        header_bytes: policy.max_header_bytes.saturating_add(1),
        ..empty.clone()
    };
    assert_eq!(
        validate_transfer(&policy, &big_header),
        Err(StateContextStreamError::HeaderTooLarge {
            header_bytes: policy.max_header_bytes.saturating_add(1),
            max_header_bytes: policy.max_header_bytes,
        })
    );

    let tiny_payload = StreamTransferRequest {
        plugin_id: "com.unbound.eq".to_string(),
        payload_bytes: 0,
        ..empty.clone()
    };
    assert_eq!(
        validate_transfer(&policy, &tiny_payload),
        Err(StateContextStreamError::PayloadTooSmall {
            payload_bytes: 0,
            min_payload_bytes: 1,
        })
    );

    let overflow = StreamTransferRequest {
        plugin_id: "com.unbound.eq".to_string(),
        header_bytes: 16,
        payload_bytes: u64::MAX,
        ..empty.clone()
    };
    assert_eq!(
        validate_transfer(&policy, &overflow),
        Err(StateContextStreamError::SizeOverflow)
    );

    let preset_limit = ClapStateContext::Preset.default_limit_bytes();
    let exceeds = StreamTransferRequest {
        plugin_id: "com.unbound.reverb".to_string(),
        context: ClapStateContext::Preset,
        operation: StateOperation::Load,
        format_tag: "clap-json-v1".to_string(),
        header_bytes: 64,
        payload_bytes: preset_limit,
    };
    assert_eq!(
        validate_transfer(&policy, &exceeds),
        Err(StateContextStreamError::StreamExceedsLimit {
            context: ClapStateContext::Preset,
            operation: StateOperation::Load,
            total_bytes: preset_limit.saturating_add(64),
            limit_bytes: preset_limit,
        })
    );
}

#[test]
fn batch_validation_and_context_summary() {
    let policy = StreamPolicy::default_policy();
    let requests = vec![
        StreamTransferRequest {
            plugin_id: "com.unbound.a".to_string(),
            context: ClapStateContext::Preset,
            operation: StateOperation::Save,
            format_tag: "clap-bin-v1".to_string(),
            header_bytes: 32,
            payload_bytes: 256,
        },
        StreamTransferRequest {
            plugin_id: "com.unbound.b".to_string(),
            context: ClapStateContext::Project,
            operation: StateOperation::Save,
            format_tag: "clap-json-v1".to_string(),
            header_bytes: 64,
            payload_bytes: 1024,
        },
        StreamTransferRequest {
            plugin_id: "com.unbound.c".to_string(),
            context: ClapStateContext::Project,
            operation: StateOperation::Load,
            format_tag: "clap-bin-v1".to_string(),
            header_bytes: 64,
            payload_bytes: 2048,
        },
    ];

    let batch = validate_batch(&policy, &requests);
    assert!(batch.is_ok());
    if let Ok(reports) = batch {
        assert_eq!(reports.len(), 3);
        let summary = summarize_by_context(&reports);
        assert!(summary.is_ok());
        if let Ok(s) = summary {
            let preset_agg = s.get(&ClapStateContext::Preset);
            assert!(preset_agg.is_some());
            if let Some(a) = preset_agg {
                assert_eq!(a.count, 1);
                assert_eq!(a.total_bytes, 288);
                assert_eq!(a.max_bytes, 288);
            }
            let project_agg = s.get(&ClapStateContext::Project);
            assert!(project_agg.is_some());
            if let Some(a) = project_agg {
                assert_eq!(a.count, 2);
                assert_eq!(a.total_bytes, 3200);
                assert_eq!(a.max_bytes, 2112);
            }
        }
    }

    let dup_requests = vec![requests[0].clone(), requests[0].clone()];
    assert_eq!(
        validate_batch(&policy, &dup_requests),
        Err(StateContextStreamError::DuplicatePluginEntry(
            "com.unbound.a".to_string()
        ))
    );

    let empty_map = BTreeMap::new();
    assert_eq!(summarize_by_context(&empty_map), Ok(BTreeMap::new()));
}

#[test]
fn error_messages_are_chinese() {
    let err = StateContextStreamError::StreamExceedsLimit {
        context: ClapStateContext::Duplicate,
        operation: StateOperation::Save,
        total_bytes: 100,
        limit_bytes: 80,
    };
    let msg = err.to_string();
    assert!(msg.contains("复制"));
    assert!(msg.contains("保存"));
    assert!(msg.contains("100"));
    assert!(msg.contains("80"));
}
