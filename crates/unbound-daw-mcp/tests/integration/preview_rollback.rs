use serde_json::json;
use unbound_daw_core::bus::{Actor, Command, HistoryConfig, Transaction};
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::persistence::encode_json;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_daw_mcp::{
    ERR_BASE_REVISION_CONFLICT, ERR_PREVIEW_SESSION_CONFLICT, McpSessionHost,
    RESOURCE_PREVIEW_STATUS,
};

fn empty_host() -> McpSessionHost {
    let timebase = Timebase::new(
        BpmMilli::new(120_000).unwrap(),
        TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
    );
    let project = Project::new(NonEmptyString::new("Preview Test").unwrap(), timebase);
    McpSessionHost::from_project(project, HistoryConfig::new(32).unwrap()).unwrap()
}

#[test]
fn single_session_guardrail_and_missing_session_errors() {
    let mut host = empty_host();

    for (tool, args) in [
        (
            "daw_preview_apply",
            json!({
                "label": "Step",
                "commands": [{ "type": "rename_project", "name": "Nope" }]
            }),
        ),
        ("daw_preview_switch_slot", json!({ "slot": "baseline_a" })),
        ("daw_preview_diff", json!({})),
        ("daw_preview_commit", json!({})),
        ("daw_preview_discard", json!({})),
    ] {
        let err = host.call_tool(tool, args).unwrap_err();
        assert_eq!(err.rpc_code(), ERR_PREVIEW_SESSION_CONFLICT);
    }

    host.call_tool(
        "daw_preview_begin",
        json!({
            "label": "First preview",
            "commands": [{ "type": "rename_project", "name": "Draft A" }]
        }),
    )
    .unwrap();

    let dup_err = host
        .call_tool(
            "daw_preview_begin",
            json!({
                "label": "Second preview",
                "commands": [{ "type": "rename_project", "name": "Draft B" }]
            }),
        )
        .unwrap_err();
    assert_eq!(dup_err.rpc_code(), ERR_PREVIEW_SESSION_CONFLICT);

    let rev_before = host.bus().revision();
    let undo_before = host.bus().undo_depth();
    let redo_before = host.bus().redo_depth();

    let discard = host.call_tool("daw_preview_discard", json!({})).unwrap();
    assert_eq!(discard["discarded"], true);
    assert_eq!(host.bus().revision(), rev_before);
    assert_eq!(host.bus().undo_depth(), undo_before);
    assert_eq!(host.bus().redo_depth(), redo_before);
    assert_eq!(host.bus().snapshot().name.as_str(), "Preview Test");
}

#[test]
fn preview_commit_rejects_stale_base_revision_without_overwriting_human_edit() {
    let mut host = empty_host();

    host.call_tool(
        "daw_preview_begin",
        json!({
            "label": "Agent candidate",
            "commands": [{ "type": "rename_project", "name": "Agent Name" }]
        }),
    )
    .unwrap();

    let registry = host.registry().clone();
    let mut alloc = host.bus().snapshot().id_allocator.clone();
    let tx_id = alloc.allocate_transaction().unwrap();
    host.bus_mut()
        .dispatch(
            Transaction {
                id: tx_id,
                actor: Actor::Human,
                label: NonEmptyString::new("Human UI rename").unwrap(),
                commands: vec![Command::RenameProject {
                    name: NonEmptyString::new("Human Name").unwrap(),
                }],
            },
            &registry,
        )
        .unwrap();

    let err = host.call_tool("daw_preview_commit", json!({})).unwrap_err();
    assert_eq!(err.rpc_code(), ERR_BASE_REVISION_CONFLICT);
    assert_eq!(host.bus().snapshot().name.as_str(), "Human Name");
    assert_eq!(host.bus().revision().get(), 1);
}

#[test]
fn multi_step_preview_ab_switch_commit_and_byte_exact_rollback() {
    let mut host = empty_host();

    let created = host
        .call_tool("daw_upsert_track", json!({ "name": "Original Track" }))
        .unwrap();
    let track_id = created["track_id"].as_u64().unwrap();
    let rev_anchor = host.bus().revision();
    let anchor_snapshot = (*host.bus().snapshot()).clone();

    let begin = host
        .call_tool(
            "daw_preview_begin",
            json!({
                "label": "Preview step 1",
                "commands": [{
                    "type": "set_track_params",
                    "track_id": track_id,
                    "name": "Candidate Track",
                    "mute": null,
                    "solo": null,
                    "gain_db": -6.0,
                    "pan": null
                }]
            }),
        )
        .unwrap();
    assert_eq!(begin["session"]["step_count"], 1);

    let apply = host
        .call_tool(
            "daw_preview_apply",
            json!({
                "label": "Preview step 2",
                "commands": [{
                    "type": "rename_project",
                    "name": "Candidate Project"
                }]
            }),
        )
        .unwrap();
    assert_eq!(apply["session"]["step_count"], 2);
    assert!(
        !apply["detailed_diff"]["field_changes"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    assert_eq!(
        host.active_audio_snapshot().name.as_str(),
        "Candidate Project"
    );

    host.call_tool("daw_preview_switch_slot", json!({ "slot": "baseline_a" }))
        .unwrap();
    assert_eq!(host.active_audio_snapshot().name.as_str(), "Preview Test");
    assert_eq!(host.bus().revision(), rev_anchor);

    host.call_tool("daw_preview_switch_slot", json!({ "slot": "candidate_b" }))
        .unwrap();
    assert_eq!(
        host.active_audio_snapshot().name.as_str(),
        "Candidate Project"
    );

    let status = host.read_resource(RESOURCE_PREVIEW_STATUS).unwrap();
    assert_eq!(status["active"], true);
    assert_eq!(status["session"]["active_slot"], "candidate_b");

    let diff = host.call_tool("daw_preview_diff", json!({})).unwrap();
    assert_eq!(
        diff["detailed_diff"]["summary"]["project_metadata_changed"],
        true
    );

    let committed = host.call_tool("daw_preview_commit", json!({})).unwrap();
    assert_eq!(committed["outcome"]["revision"], rev_anchor.get() + 1);
    assert_eq!(host.bus().snapshot().name.as_str(), "Candidate Project");

    host.call_tool(
        "daw_set_track_mix",
        json!({
            "track_id": track_id,
            "gain_db": -12.0
        }),
    )
    .unwrap();

    host.call_tool(
        "daw_history_rollback_to_revision",
        json!({
            "target_revision": rev_anchor.get(),
            "label": "Rollback to anchor"
        }),
    )
    .unwrap();

    let mut restored = (*host.bus().snapshot()).clone();
    assert_ne!(restored.revision, anchor_snapshot.revision);
    restored.revision = anchor_snapshot.revision;
    assert_eq!(
        encode_json(&restored).unwrap(),
        encode_json(&anchor_snapshot).unwrap()
    );

    host.call_tool("daw_history_undo", json!({})).unwrap();
    assert_eq!(host.bus().snapshot().name.as_str(), "Candidate Project");
    host.call_tool("daw_history_redo", json!({})).unwrap();
    assert_eq!(host.bus().snapshot().name.as_str(), "Preview Test");
}
