use serde_json::json;
use unbound_daw_core::bus::BusError;
use unbound_daw_core::id::{ProjectRevision, TrackId};
use unbound_daw_core::sandbox::{ProposalSlot, SandboxError};
use unbound_daw_dsp::DspError;

use crate::error::McpError;
use crate::tiered_query::tiered_query_tool_descriptors;
use crate::transport_hardening::TransportHardeningError;

use super::{
    SchemaViolationKind, StructuredErrorAdvisor, all_repair_catalog_entries,
    audit_schema_strictness,
};

#[test]
fn audit_schema_strictness_passes_strict_tiered_query_schemas() {
    for desc in tiered_query_tool_descriptors() {
        let report = audit_schema_strictness(&desc.input_schema);
        assert!(
            report.passed,
            "schema '{}' failed audit: {:?}",
            desc.name, report.violations
        );
    }
}

#[test]
fn audit_schema_strictness_detects_missing_additional_properties_and_bare_objects() {
    let leaky = json!({
        "type": "object",
        "properties": {
            "nested": {
                "type": "object",
                "properties": {
                    "items": {
                        "type": "array",
                        "items": { "type": "number" }
                    },
                    "bare": {}
                }
            },
            "explicit_map": {
                "type": "object",
                "additionalProperties": { "type": "string" }
            }
        }
    });

    let report = audit_schema_strictness(&leaky);
    assert!(!report.passed);
    let kinds: Vec<SchemaViolationKind> = report.violations.iter().map(|v| v.kind).collect();
    assert!(kinds.contains(&SchemaViolationKind::MissingAdditionalPropertiesFalse));
    assert!(kinds.contains(&SchemaViolationKind::MissingExplicitType));
    assert!(kinds.contains(&SchemaViolationKind::UnboundedArray));
    assert!(kinds.contains(&SchemaViolationKind::UnboundedNumber));
    assert!(
        !report
            .violations
            .iter()
            .any(|v| v.path.ends_with(".explicit_map"))
    );
}

#[test]
fn audit_schema_strictness_walks_combinators_and_defs() {
    let schema = json!({
        "type": "object",
        "additionalProperties": false,
        "$defs": {
            "LeakyDef": {
                "type": "object",
                "properties": {
                    "x": { "type": "string" }
                }
            }
        },
        "oneOf": [
            {
                "type": "object",
                "properties": { "a": { "type": "boolean" } }
            }
        ]
    });
    let report = audit_schema_strictness(&schema);
    assert!(!report.passed);
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.path.contains("$defs.LeakyDef"))
    );
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.path.contains("oneOf[0]"))
    );
}

#[test]
fn repair_catalog_covers_at_least_35_error_codes_with_clean_natural_chinese() {
    let entries = all_repair_catalog_entries();
    assert!(entries.len() >= 35, "catalog count {} < 35", entries.len());

    let forbidden_jargon = [
        "ADR-",
        "PR #",
        "crates/",
        ".rs",
        "serde",
        concat!("tok", "io"),
        "McpError",
        "BusError",
        "SandboxError",
        "DspError",
        concat!("Hash", "Map"),
        "BTreeMap",
        "unwrap",
    ];

    for entry in entries {
        assert!(!entry.remediation_zh.trim().is_empty());
        assert!(
            entry
                .remediation_zh
                .chars()
                .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)),
            "remediation_zh for {} must contain Chinese",
            entry.machine_code
        );
        for token in forbidden_jargon {
            assert!(
                !entry.remediation_zh.contains(token),
                "remediation_zh for {} leaked jargon '{token}'",
                entry.machine_code
            );
        }
    }
}

#[test]
fn structured_error_advisor_is_deterministic_across_all_error_domains() {
    let frozen = McpError::Bus(BusError::TrackFrozenWriteProtected {
        track_id: TrackId::new(7),
    });
    let hint_a = StructuredErrorAdvisor::advise_mcp(&frozen);
    let hint_b = StructuredErrorAdvisor::advise_mcp(&frozen);
    assert_eq!(hint_a, hint_b);
    assert_eq!(hint_a.machine_code, "track_frozen_write_protected");
    assert_eq!(hint_a.suggested_tool, Some("daw_unfreeze_track"));
    assert_eq!(hint_a.context_fields.get("track_id"), Some(&json!(7)));

    let conflict = McpError::BaseRevisionConflict {
        expected: ProjectRevision::new(2),
        actual: ProjectRevision::new(5),
    };
    let conflict_hint = StructuredErrorAdvisor::advise_mcp(&conflict);
    assert_eq!(
        conflict_hint.suggested_tool,
        Some("daw_query_revision_delta")
    );
    assert!(conflict_hint.retryable);

    let sb_hint = StructuredErrorAdvisor::advise_sandbox(&SandboxError::SlotAlreadyOpen(
        ProposalSlot::ProposalA,
    ));
    assert_eq!(sb_hint.machine_code, "sandbox_slot_already_open");

    let dsp_hint = StructuredErrorAdvisor::advise_dsp(&DspError::UnsupportedNodeKind(
        "fx.unknown".to_string(),
    ));
    assert_eq!(dsp_hint.machine_code, "unsupported_node_kind");

    let tr_hint =
        StructuredErrorAdvisor::advise_transport(&TransportHardeningError::MaxDepthExceeded {
            max_depth: 48,
        });
    assert_eq!(tr_hint.machine_code, "json_max_depth_exceeded");
    assert_eq!(tr_hint.context_fields.get("max_depth"), Some(&json!(48)));
}
