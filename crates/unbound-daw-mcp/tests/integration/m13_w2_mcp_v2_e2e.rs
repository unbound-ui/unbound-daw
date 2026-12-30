use std::collections::BTreeMap;
use std::io::Cursor;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use unbound_daw_core::ai_session_journal::canonical_project_hash;
use unbound_daw_core::bus::{Actor, Command, HistoryConfig, Transaction, TransactionBus};
use unbound_daw_core::id::{ClipId, NoteId, PatchNodeId, TrackId, TransactionId};
use unbound_daw_core::model::{GainDb, MidiNote, MidiPitch, MidiVelocity, Pan, Project};
use unbound_daw_core::patch::{NodeKindId, NonEmptyString, PatchGraph, PatchNode};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, Tick, TickDuration, TimeSignature, Timebase};
use unbound_daw_dsp::{DspNodeRegistry, NODE_KIND_SYNTH_PLUCK};
use unbound_daw_mcp::batch_plan_preview::batch_plan_tool_descriptors;
use unbound_daw_mcp::schema_diagnostics::audit_schema_strictness;
use unbound_daw_mcp::tiered_query::tiered_query_tool_descriptors;
use unbound_daw_mcp::tools::mcp_v2::journal_tool_descriptors;
use unbound_daw_mcp::transport_hardening::{
    ERR_REQUEST_CANCELLED, HardenedLoopConfig, JsonScanConfig,
};
use unbound_daw_mcp::{
    ERR_BASE_REVISION_CONFLICT, ERR_ENTITY_OR_ID, ERR_TELEMETRY_RENDER_INVALID,
    ERR_TRACK_FROZEN_WRITE_PROTECTED, JSONRPC_INVALID_REQUEST, JSONRPC_PARSE_ERROR, McpSessionHost,
    RESOURCE_PROJECT_SNAPSHOT, build_daw_mcp_dispatcher, build_default_daw_mcp_dispatcher,
    run_stdio_loop_with_config,
};
use unbound_mcp::{ERR_UNAUTHORIZED_TIER, McpCapabilityTier, McpPolicy};

fn make_synth_host() -> McpSessionHost {
    let registry = DspNodeRegistry::default_registry();
    let timebase = Timebase::new(
        BpmMilli::new(120_000).unwrap(),
        TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
    );
    let project = Project::new(NonEmptyString::new("MCP2E2E").unwrap(), timebase);
    let mut bus =
        TransactionBus::new(project, HistoryConfig::new(128).unwrap(), &registry).unwrap();

    let synth_node = PatchNode {
        id: PatchNodeId::new(1),
        kind: NodeKindId::new(NODE_KIND_SYNTH_PLUCK).unwrap(),
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    };
    let patch = PatchGraph::new(synth_node);

    let init_tx = Transaction {
        id: TransactionId::new(1),
        actor: Actor::Human,
        label: NonEmptyString::new("InitTrack").unwrap(),
        commands: vec![
            Command::AddTrack {
                track_id: TrackId::new(1),
                name: NonEmptyString::new("Lead").unwrap(),
                gain_db: GainDb::new(-3.0).unwrap(),
                pan: Pan::new(0.0).unwrap(),
                patch,
            },
            Command::AddMidiClip {
                track_id: TrackId::new(1),
                clip_id: ClipId::new(1),
                name: NonEmptyString::new("LeadClip").unwrap(),
                start: Tick::new(0),
                duration: TickDuration::new(1920).unwrap(),
            },
            Command::AddMidiNote {
                track_id: TrackId::new(1),
                clip_id: ClipId::new(1),
                note: MidiNote {
                    id: NoteId::new(1),
                    pitch: MidiPitch::new(69).unwrap(),
                    velocity: MidiVelocity::new(100).unwrap(),
                    start_offset: Tick::new(0),
                    duration: TickDuration::new(960).unwrap(),
                    extra_fields: BTreeMap::new(),
                },
            },
        ],
    };
    bus.dispatch(init_tx, &registry).unwrap();
    McpSessionHost::new(bus, registry)
}

#[test]
fn initialize_resource_subscription_and_bounded_snapshot_delta_e2e() {
    let mut host = make_synth_host();
    host.set_max_revision_snapshots(2).unwrap();

    let init_resp = host
        .handle_json_rpc_line(
            &json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": {}
            })
            .to_string(),
        )
        .unwrap();
    assert_eq!(
        init_resp.result.as_ref().unwrap()["capabilities"]["resources"]["subscribe"],
        true
    );

    let sub_resp = host
        .handle_json_rpc_line(
            &json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "resources/subscribe",
                "params": { "uri": RESOURCE_PROJECT_SNAPSHOT }
            })
            .to_string(),
        )
        .unwrap();
    assert_eq!(sub_resp.result.as_ref().unwrap()["subscribed"], true);
    assert!(
        host.subscribed_resources()
            .contains(RESOURCE_PROJECT_SNAPSHOT)
    );

    let base_rev = host.bus().revision().get();
    let _ = host
        .call_tool(
            "daw_set_track_mix",
            json!({
                "track_id": 1,
                "gain_db": -6.0,
                "mode": "commit"
            }),
        )
        .unwrap();
    let notes = host.drain_notifications();
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0]["method"], "notifications/resources/updated");
    assert_eq!(notes[0]["params"]["uri"], RESOURCE_PROJECT_SNAPSHOT);

    let delta = host
        .call_tool(
            "daw_query_revision_delta",
            json!({
                "since_revision": base_rev
            }),
        )
        .unwrap();
    assert_eq!(delta["resync_required"], false);
    assert!(!delta["changed_entities"].as_array().unwrap().is_empty());

    let _ = host
        .call_tool(
            "daw_set_track_mix",
            json!({ "track_id": 1, "gain_db": -9.0, "mode": "commit" }),
        )
        .unwrap();
    let _ = host
        .call_tool(
            "daw_set_track_mix",
            json!({ "track_id": 1, "gain_db": -12.0, "mode": "commit" }),
        )
        .unwrap();
    assert!(host.revision_snapshots().len() <= 2);

    let evicted_delta = host
        .call_tool(
            "daw_query_revision_delta",
            json!({
                "since_revision": base_rev
            }),
        )
        .unwrap();
    assert_eq!(evicted_delta["resync_required"], true);

    let unsub_resp = host
        .handle_json_rpc_line(
            &json!({
                "jsonrpc": "2.0",
                "id": 3,
                "method": "resources/unsubscribe",
                "params": { "uri": RESOURCE_PROJECT_SNAPSHOT }
            })
            .to_string(),
        )
        .unwrap();
    assert_eq!(unsub_resp.result.as_ref().unwrap()["unsubscribed"], true);
    assert!(host.subscribed_resources().is_empty());
}

#[test]
fn tiered_query_tools_execute_end_to_end() {
    let mut host = make_synth_host();

    let outline = host
        .call_tool(
            "daw_query_project_outline",
            json!({ "include_sandbox_slots": true }),
        )
        .unwrap();
    assert_eq!(outline["total_tracks"], 1);
    assert_eq!(outline["total_midi_clips"], 1);
    assert_eq!(outline["total_notes"], 1);
    assert!(serde_json::to_string(&outline).unwrap().len() <= 4096);

    let slice = host
        .call_tool(
            "daw_query_track_slice",
            json!({
                "projection": "with_clip_headers",
                "limit": 16,
                "max_bytes": 8192
            }),
        )
        .unwrap();
    assert_eq!(slice["returned_count"], 1);
    assert_eq!(slice["items"][0]["track_id"], 1);

    let window = host
        .call_tool(
            "daw_query_clip_window",
            json!({
                "track_ids": [1],
                "tick_range": { "start": 0, "end": 1920 },
                "include_midi_notes": true
            }),
        )
        .unwrap();
    assert_eq!(window["returned_count"], 1);
    assert_eq!(
        window["items"][0]["midi_clips"][0]["notes"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn batch_plan_preview_commit_and_journal_time_travel_replay_e2e() {
    let mut host = make_synth_host();
    let rev_before = host.bus().revision().get();

    let cp = host
        .call_tool(
            "daw_journal_checkpoint_create",
            json!({
                "checkpoint_id": "cp-before-plan",
                "note": "批处理预演前检查点"
            }),
        )
        .unwrap();
    let cp_hash = cp["post_snapshot_hash"].as_str().unwrap().to_string();

    let preview = host
        .call_tool(
            "daw_batch_plan_preview",
            json!({
                "plan_id": "plan-w2-e2e",
                "expected_revision": rev_before,
                "steps": [
                    {
                        "title": "重命名工程",
                        "commands": [
                            { "type": "rename_project", "name": "MCP2AfterBatch" }
                        ]
                    },
                    {
                        "title": "调整主音轨增益",
                        "commands": [
                            {
                                "type": "set_track_params",
                                "track_id": 1,
                                "name": null,
                                "mute": null,
                                "solo": null,
                                "gain_db": -6.0,
                                "pan": null
                            }
                        ]
                    }
                ],
                "skip_acoustic_preview": true
            }),
        )
        .unwrap();
    assert_eq!(host.bus().revision().get(), rev_before);
    assert_eq!(preview["approval_ready"], true);
    assert_eq!(preview["step_count"], 2);

    let approved = host
        .call_tool(
            "daw_batch_plan_approve",
            json!({
                "plan_id": "plan-w2-e2e",
                "transaction_id": 2,
                "label": "提交批量编排方案"
            }),
        )
        .unwrap();
    assert_eq!(approved["phase"], "committed");
    assert_eq!(host.bus().snapshot().name.as_str(), "MCP2AfterBatch");

    let listed = host
        .call_tool("daw_journal_list", json!({ "include_ndjson": true }))
        .unwrap();
    assert_eq!(listed["chain_verified"], true);
    assert!(listed["total_entries"].as_u64().unwrap() >= 2);
    let ndjson = listed["ndjson"].as_str().unwrap().to_string();

    let rollback = host
        .call_tool(
            "daw_journal_rollback",
            json!({
                "checkpoint_id": "cp-before-plan",
                "label": "回滚到批处理前"
            }),
        )
        .unwrap();
    assert_eq!(rollback["restored_snapshot_hash"], cp_hash);
    assert_eq!(
        canonical_project_hash(&host.bus().snapshot()).unwrap(),
        cp_hash
    );
    assert_eq!(host.bus().snapshot().name.as_str(), "MCP2E2E");

    let replay_live = host
        .call_tool("daw_journal_replay_verify", json!({}))
        .unwrap();
    assert!(replay_live["first_mismatch"].is_null());
    assert_eq!(replay_live["final_snapshot_hash"], cp_hash);

    let replay_ndjson = host
        .call_tool(
            "daw_journal_replay_verify",
            json!({ "entries_ndjson": ndjson }),
        )
        .unwrap();
    assert!(replay_ndjson["first_mismatch"].is_null());
}

#[test]
fn hardened_stdio_transport_rejects_malicious_frames_and_recovers() {
    let mut host = make_synth_host();
    let oversized = format!("{{\"a\":\"{}\"}}\n", "x".repeat(2048));
    let too_deep = format!("{}{}\n", "[".repeat(40), "]".repeat(40));
    let valid_ping = json!({
        "jsonrpc": "2.0",
        "id": 42,
        "method": "ping"
    })
    .to_string()
        + "\n";
    let input = format!("{oversized}{too_deep}{valid_ping}");

    let config = HardenedLoopConfig {
        frame_limit_bytes: 1024,
        json_scan: JsonScanConfig {
            max_depth: 16,
            max_string_bytes: 1024,
            max_collection_items: 64,
        },
        request_timeout: Duration::from_secs(10),
    };
    let cancel_flag = Arc::new(AtomicBool::new(false));
    let mut output = Vec::new();
    let stats = run_stdio_loop_with_config(
        &mut host,
        Cursor::new(input.as_bytes()),
        &mut output,
        config,
        Arc::clone(&cancel_flag),
    )
    .unwrap();
    assert_eq!(stats.rejected_frames, 2);
    assert_eq!(stats.processed_frames, 1);

    let lines: Vec<&str> = std::str::from_utf8(&output).unwrap().lines().collect();
    assert_eq!(lines.len(), 3);

    let err0: Value = serde_json::from_str(lines[0]).unwrap();
    assert_eq!(err0["error"]["code"], JSONRPC_INVALID_REQUEST);
    assert_eq!(err0["error"]["data"]["code"], "frame_too_large");
    assert!(
        err0["error"]["data"]["remediation_zh"]
            .as_str()
            .unwrap()
            .contains("传输上限")
    );

    let err1: Value = serde_json::from_str(lines[1]).unwrap();
    assert_eq!(err1["error"]["code"], JSONRPC_PARSE_ERROR);
    assert_eq!(err1["error"]["data"]["code"], "json_max_depth_exceeded");
    assert!(
        err1["error"]["data"]["remediation_zh"]
            .as_str()
            .unwrap()
            .contains("嵌套层级")
    );

    let ok2: Value = serde_json::from_str(lines[2]).unwrap();
    assert_eq!(ok2["id"], 42);
    assert!(ok2["error"].is_null());

    cancel_flag.store(true, Ordering::SeqCst);
    let mut cancelled_out = Vec::new();
    let cancel_stats = run_stdio_loop_with_config(
        &mut host,
        Cursor::new(valid_ping.as_bytes()),
        &mut cancelled_out,
        config,
        cancel_flag,
    )
    .unwrap();
    assert_eq!(cancel_stats.rejected_frames, 1);
    let cancel_resp: Value = serde_json::from_slice(&cancelled_out).unwrap();
    assert_eq!(cancel_resp["error"]["code"], ERR_REQUEST_CANCELLED);
    assert_eq!(cancel_resp["error"]["data"]["code"], "request_cancelled");
}

#[test]
fn structured_error_advisor_and_schema_and_policy_tiers_e2e() {
    for desc in tiered_query_tool_descriptors()
        .into_iter()
        .chain(batch_plan_tool_descriptors())
        .chain(journal_tool_descriptors())
    {
        let report = audit_schema_strictness(&desc.input_schema);
        assert!(
            report.passed,
            "tool '{}' failed schema strictness audit: {:?}",
            desc.name, report.violations
        );
    }

    let mut host = make_synth_host();
    let missing_res = host
        .handle_json_rpc_line(
            &json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "resources/subscribe",
                "params": { "uri": "daw://missing/resource" }
            })
            .to_string(),
        )
        .unwrap();
    let err = missing_res.error.unwrap();
    assert_eq!(err.code, ERR_ENTITY_OR_ID);
    let data = err.data.unwrap();
    assert_eq!(data["code"], "resource_not_found");
    assert_eq!(data["suggested_tool"], "daw_query_project_outline");
    assert!(data["remediation_zh"].as_str().unwrap().contains("资源"));

    let _ = host
        .call_tool("daw_freeze_track", json!({ "track_id": 1 }))
        .unwrap();
    let frozen_resp = host
        .handle_json_rpc_line(
            &json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "tools/call",
                "params": {
                    "name": "daw_upsert_midi_clip",
                    "arguments": {
                        "track_id": 1,
                        "clip_id": 99,
                        "name": "FrozenBlocked",
                        "start": 0,
                        "duration": 960
                    }
                }
            })
            .to_string(),
        )
        .unwrap();
    let frozen_err = frozen_resp.error.unwrap();
    assert_eq!(frozen_err.code, ERR_TRACK_FROZEN_WRITE_PROTECTED);
    let frozen_data = frozen_err.data.unwrap();
    assert_eq!(frozen_data["suggested_tool"], "daw_unfreeze_track");
    assert!(
        frozen_data["remediation_zh"]
            .as_str()
            .unwrap()
            .contains("冻结")
    );

    let rev_conflict_resp = host
        .handle_json_rpc_line(
            &json!({
                "jsonrpc": "2.0",
                "id": 3,
                "method": "tools/call",
                "params": {
                    "name": "daw_batch_plan_preview",
                    "arguments": {
                        "plan_id": "plan-rev-conflict",
                        "expected_revision": 999,
                        "steps": [{
                            "title": "重命名",
                            "commands": [{ "type": "rename_project", "name": "Nope" }]
                        }],
                        "skip_acoustic_preview": true
                    }
                }
            })
            .to_string(),
        )
        .unwrap();
    let conflict_err = rev_conflict_resp.error.unwrap();
    assert_eq!(conflict_err.code, ERR_BASE_REVISION_CONFLICT);
    assert_eq!(
        conflict_err.data.as_ref().unwrap()["suggested_tool"],
        "daw_query_revision_delta"
    );

    let missing_cp = host
        .handle_json_rpc_line(
            &json!({
                "jsonrpc": "2.0",
                "id": 4,
                "method": "tools/call",
                "params": {
                    "name": "daw_journal_rollback",
                    "arguments": { "checkpoint_id": "cp-nonexistent" }
                }
            })
            .to_string(),
        )
        .unwrap();
    assert_eq!(missing_cp.error.as_ref().unwrap().code, ERR_ENTITY_OR_ID);

    let bad_gate = host
        .call_tool(
            "daw_batch_plan_preview",
            json!({
                "plan_id": "plan-clip-block",
                "steps": [{
                    "title": "超载测试",
                    "commands": [
                        {
                            "type": "add_track",
                            "track_id": 2,
                            "name": "Loud2",
                            "gain_db": 12.0,
                            "pan": 0.0,
                            "patch": {
                                "nodes": {
                                    "1": {
                                        "id": 1,
                                        "kind": NODE_KIND_SYNTH_PLUCK,
                                        "bypass": false,
                                        "params": {}
                                    }
                                },
                                "edges": {},
                                "output_node": 1
                            }
                        },
                        {
                            "type": "add_midi_clip",
                            "track_id": 2,
                            "clip_id": 2,
                            "name": "LoudClip",
                            "start": 0,
                            "duration": 1920
                        },
                        {
                            "type": "add_midi_note",
                            "track_id": 2,
                            "clip_id": 2,
                            "note": {
                                "id": 10,
                                "pitch": 69,
                                "velocity": 127,
                                "start_offset": 0,
                                "duration": 1920
                            }
                        },
                        {
                            "type": "add_midi_note",
                            "track_id": 2,
                            "clip_id": 2,
                            "note": {
                                "id": 11,
                                "pitch": 73,
                                "velocity": 127,
                                "start_offset": 0,
                                "duration": 1920
                            }
                        },
                        {
                            "type": "add_midi_note",
                            "track_id": 2,
                            "clip_id": 2,
                            "note": {
                                "id": 12,
                                "pitch": 76,
                                "velocity": 127,
                                "start_offset": 0,
                                "duration": 1920
                            }
                        }
                    ]
                }],
                "preview_window": { "mode": "auto_affected_window", "max_duration_secs": 0.4 },
                "skip_acoustic_preview": false
            }),
        )
        .unwrap();
    if bad_gate["approval_ready"] == false {
        let blocked = host
            .handle_json_rpc_line(
                &json!({
                    "jsonrpc": "2.0",
                    "id": 5,
                    "method": "tools/call",
                    "params": {
                        "name": "daw_batch_plan_approve",
                        "arguments": {
                            "plan_id": "plan-clip-block",
                            "transaction_id": 200,
                            "label": "尝试绕过门控",
                            "allow_gate_warning": false
                        }
                    }
                })
                .to_string(),
            )
            .unwrap();
        assert_eq!(
            blocked.error.as_ref().unwrap().code,
            ERR_TELEMETRY_RENDER_INVALID
        );
    }

    let shared_host = Arc::new(Mutex::new(make_synth_host()));
    let readonly = build_default_daw_mcp_dispatcher(Arc::clone(&shared_host));
    let list_ro = readonly
        .handle_value(json!({ "jsonrpc": "2.0", "id": 10, "method": "tools/list" }))
        .unwrap();
    let ro_tools = list_ro["result"]["tools"].as_array().unwrap();
    assert!(
        ro_tools
            .iter()
            .any(|t| t["name"] == "daw_query_project_outline")
    );
    assert!(
        ro_tools
            .iter()
            .any(|t| t["name"] == "daw_batch_plan_preview")
    );
    assert!(ro_tools.iter().any(|t| t["name"] == "daw_journal_list"));
    assert!(!ro_tools.iter().any(|t| t["name"] == "daw_journal_rollback"));
    assert!(
        !ro_tools
            .iter()
            .any(|t| t["name"] == "daw_batch_plan_approve")
    );

    let write_disp = build_daw_mcp_dispatcher(
        Arc::clone(&shared_host),
        McpPolicy::allow_only([McpCapabilityTier::ReadOnly, McpCapabilityTier::Write]),
    );
    let deny_rollback = write_disp
        .handle_value(json!({
            "jsonrpc": "2.0",
            "id": 11,
            "method": "tools/call",
            "params": {
                "name": "daw_journal_rollback",
                "arguments": { "seq": 1 }
            }
        }))
        .unwrap();
    assert_eq!(deny_rollback["error"]["code"], ERR_UNAUTHORIZED_TIER);
}
