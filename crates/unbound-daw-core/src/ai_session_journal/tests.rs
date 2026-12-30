use std::collections::BTreeMap;

use serde_json::json;

use crate::acoustic::GateVerdictStatus;
use crate::bus::{Actor, Command, HistoryConfig, Transaction, TransactionBus};
use crate::id::{PatchNodeId, TrackId, TransactionId};
use crate::model::{GainDb, Pan, Project};
use crate::patch::NonEmptyString;
use crate::patch::{NodeKindId, NodeRegistry, NodeSpec, PatchGraph, PatchNode};
use crate::sandbox::HunkId;
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

use super::{
    AiSessionJournal, CheckpointTarget, HunkDecisionRecord, HunkDecisionStatus,
    JournalAcousticDelta, JournalEntryInput, JournalError, NdjsonCodecLimits,
    canonical_project_hash, canonicalize_json_value, decode_ndjson, encode_ndjson,
    replay_and_verify, rollback_to_checkpoint, sha256_hex,
};

struct TestRegistry {
    specs: BTreeMap<NodeKindId, NodeSpec>,
}

impl TestRegistry {
    fn new() -> Self {
        let mut specs = BTreeMap::new();
        let kind = NodeKindId::new("utility.gain").unwrap();
        specs.insert(
            kind.clone(),
            NodeSpec {
                kind,
                ports: Vec::new(),
                params: BTreeMap::new(),
            },
        );
        Self { specs }
    }
}

impl NodeRegistry for TestRegistry {
    fn lookup(&self, kind: &NodeKindId) -> Option<&NodeSpec> {
        self.specs.get(kind)
    }
}

fn make_patch() -> PatchGraph {
    let node = PatchNode {
        id: PatchNodeId::new(1),
        kind: NodeKindId::new("utility.gain").unwrap(),
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    };
    PatchGraph::new(node)
}

fn make_test_project() -> Project {
    let name = NonEmptyString::new("Journal Test").unwrap();
    let bpm = BpmMilli::new(120_000).unwrap();
    let ts = TimeSignature::new(4, BeatUnit::Quarter).unwrap();
    Project::new(name, Timebase::new(bpm, ts))
}

#[allow(clippy::too_many_arguments)]
fn dispatch_and_record(
    bus: &mut TransactionBus,
    journal: &mut AiSessionJournal,
    registry: &dyn NodeRegistry,
    tx_seq: u64,
    tool_name: &str,
    checkpoint_id: Option<&str>,
    commands: Vec<Command>,
    hunk_decisions: Vec<HunkDecisionRecord>,
    acoustic_delta: Option<JournalAcousticDelta>,
) {
    let base_revision = bus.revision();
    let pre_hash = canonical_project_hash(&bus.snapshot()).unwrap();
    let label = NonEmptyString::new(format!("step {tool_name}")).unwrap();
    let tx = Transaction {
        id: TransactionId::new(tx_seq),
        actor: Actor::Agent,
        label,
        commands: commands.clone(),
    };
    let outcome = bus.dispatch(tx, registry).unwrap();
    let post_hash = canonical_project_hash(&bus.snapshot()).unwrap();
    journal
        .record_entry(JournalEntryInput {
            checkpoint_id: checkpoint_id.map(str::to_string),
            actor: Actor::Agent,
            tool_name: tool_name.to_string(),
            params: json!({
                "tool": tool_name,
                "command_count": commands.len(),
            }),
            base_revision,
            post_revision: outcome.revision,
            pre_snapshot_hash: pre_hash,
            post_snapshot_hash: post_hash,
            committed_commands: commands,
            hunk_decisions,
            acoustic_delta,
        })
        .unwrap();
}

#[test]
fn sha256_matches_fips_vectors_and_canonical_json_is_key_order_independent() {
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    let a = json!({"z": 1, "a": {"d": true, "b": [3, 2, 1]}});
    let b = json!({"a": {"b": [3, 2, 1], "d": true}, "z": 1});
    assert_eq!(
        canonicalize_json_value(&a).unwrap(),
        canonicalize_json_value(&b).unwrap()
    );
}

#[test]
fn hundred_step_replay_is_bit_equivalent_and_deterministic() {
    let initial = make_test_project();
    let registry = TestRegistry::new();
    let mut bus =
        TransactionBus::new(initial.clone(), HistoryConfig::new(256).unwrap(), &registry).unwrap();
    let mut journal = AiSessionJournal::new("session-100-steps").unwrap();

    let track_id = TrackId::new(1);
    dispatch_and_record(
        &mut bus,
        &mut journal,
        &registry,
        1,
        "daw_add_track",
        Some("cp-track-created"),
        vec![Command::AddTrack {
            track_id,
            name: NonEmptyString::new("Lead Synth").unwrap(),
            patch: make_patch(),
            gain_db: GainDb::new(0.0).unwrap(),
            pan: Pan::new(0.0).unwrap(),
        }],
        vec![HunkDecisionRecord {
            hunk_id: HunkId::new("hunk-001").unwrap(),
            status: HunkDecisionStatus::Accepted,
            track_id: Some(track_id),
        }],
        Some(JournalAcousticDelta {
            delta_lufs: -0.4,
            delta_true_peak_dbtp: -0.2,
            delta_spectral_centroid_hz: 120.5,
            clip_count_before: 0,
            clip_count_after: 0,
            gate_verdict_status: GateVerdictStatus::Pass,
        }),
    );

    for step in 2..=100u32 {
        let gain_val = -12.0 + f64::from(step % 24) * 0.5;
        let pan_val = -0.8 + f64::from(step % 17) * 0.1;
        let checkpoint = if step == 50 { Some("cp-midway") } else { None };
        dispatch_and_record(
            &mut bus,
            &mut journal,
            &registry,
            u64::from(step),
            "daw_set_track_params",
            checkpoint,
            vec![Command::SetTrackParams {
                track_id,
                name: None,
                mute: Some(step % 10 == 0),
                solo: Some(false),
                gain_db: Some(GainDb::new(gain_val).unwrap()),
                pan: Some(Pan::new(pan_val).unwrap()),
            }],
            vec![HunkDecisionRecord {
                hunk_id: HunkId::new(format!("hunk-{step:03}")).unwrap(),
                status: if step % 5 == 0 {
                    HunkDecisionStatus::AutoIncludedDependency
                } else {
                    HunkDecisionStatus::Accepted
                },
                track_id: Some(track_id),
            }],
            None,
        );
    }

    assert_eq!(journal.len(), 100);
    let chain = journal.verify_chain().unwrap();
    assert_eq!(chain.verified_count, 100);

    let replay_a = replay_and_verify(&initial, journal.entries(), &registry).unwrap();
    let replay_b = replay_and_verify(&initial, journal.entries(), &registry).unwrap();
    assert_eq!(replay_a.verified_entries, 100);
    assert!(replay_a.first_mismatch.is_none());
    assert_eq!(replay_a.final_snapshot_hash, replay_b.final_snapshot_hash);
    assert_eq!(
        replay_a.final_snapshot_hash,
        canonical_project_hash(&bus.snapshot()).unwrap()
    );
}

#[test]
fn tamper_detection_pinpoints_exact_modified_sequence() {
    let initial = make_test_project();
    let registry = TestRegistry::new();
    let mut bus = TransactionBus::new(initial, HistoryConfig::new(64).unwrap(), &registry).unwrap();
    let mut journal = AiSessionJournal::new("session-tamper").unwrap();

    let track_id = TrackId::new(1);
    dispatch_and_record(
        &mut bus,
        &mut journal,
        &registry,
        1,
        "daw_add_track",
        None,
        vec![Command::AddTrack {
            track_id,
            name: NonEmptyString::new("Bass").unwrap(),
            patch: make_patch(),
            gain_db: GainDb::new(0.0).unwrap(),
            pan: Pan::new(0.0).unwrap(),
        }],
        Vec::new(),
        None,
    );
    for step in 2..=6u32 {
        dispatch_and_record(
            &mut bus,
            &mut journal,
            &registry,
            u64::from(step),
            "daw_set_track_params",
            None,
            vec![Command::SetTrackParams {
                track_id,
                name: None,
                mute: None,
                solo: None,
                gain_db: Some(GainDb::new(-f64::from(step)).unwrap()),
                pan: None,
            }],
            Vec::new(),
            None,
        );
    }

    let mut tampered = journal.entries().to_vec();
    tampered[2].tool_name = "tampered_tool".to_string();
    let err = AiSessionJournal::from_verified_entries("session-tamper", tampered).unwrap_err();
    match err {
        JournalError::EntryHashMismatch { seq, .. } => assert_eq!(seq, 3),
        other => panic!("unexpected error: {other:?}"),
    }

    let mut broken_chain = journal.entries().to_vec();
    broken_chain[3].prev_entry_hash = "f".repeat(64);
    let err = AiSessionJournal::from_verified_entries("session-tamper", broken_chain).unwrap_err();
    match err {
        JournalError::ChainBroken { seq, .. } => assert_eq!(seq, 4),
        other => panic!("unexpected error: {other:?}"),
    }
}

#[test]
fn rollback_to_checkpoint_restores_exact_hash_and_appends_audit_entry() {
    let initial = make_test_project();
    let registry = TestRegistry::new();
    let mut bus =
        TransactionBus::new(initial.clone(), HistoryConfig::new(64).unwrap(), &registry).unwrap();
    let mut journal = AiSessionJournal::new("session-rollback").unwrap();

    let track_id = TrackId::new(1);
    dispatch_and_record(
        &mut bus,
        &mut journal,
        &registry,
        1,
        "daw_add_track",
        Some("cp-initial-track"),
        vec![Command::AddTrack {
            track_id,
            name: NonEmptyString::new("Drums").unwrap(),
            patch: make_patch(),
            gain_db: GainDb::new(-3.0).unwrap(),
            pan: Pan::new(0.0).unwrap(),
        }],
        Vec::new(),
        None,
    );
    let expected_cp_hash = canonical_project_hash(&bus.snapshot()).unwrap();

    dispatch_and_record(
        &mut bus,
        &mut journal,
        &registry,
        2,
        "daw_set_track_params",
        None,
        vec![Command::SetTrackParams {
            track_id,
            name: Some(NonEmptyString::new("Drums Loud").unwrap()),
            mute: Some(true),
            solo: None,
            gain_db: Some(GainDb::new(3.0).unwrap()),
            pan: Some(Pan::new(0.5).unwrap()),
        }],
        Vec::new(),
        None,
    );
    assert_ne!(
        canonical_project_hash(&bus.snapshot()).unwrap(),
        expected_cp_hash
    );

    let report = rollback_to_checkpoint(
        &mut bus,
        &mut journal,
        CheckpointTarget::ByCheckpointId("cp-initial-track".to_string()),
        "rollback to initial track",
    )
    .unwrap();

    assert_eq!(report.target_seq, 1);
    assert_eq!(report.audit_entry_seq, 3);
    assert_eq!(report.restored_snapshot_hash, expected_cp_hash);
    assert_eq!(
        canonical_project_hash(&bus.snapshot()).unwrap(),
        expected_cp_hash
    );
    assert_eq!(journal.len(), 3);
    journal.verify_chain().unwrap();

    let replay = replay_and_verify(&initial, journal.entries(), &registry).unwrap();
    assert_eq!(replay.verified_entries, 3);
    assert!(replay.first_mismatch.is_none());
    assert_eq!(replay.final_snapshot_hash, expected_cp_hash);
}

#[test]
fn ndjson_codec_round_trip_and_enforces_bounds() {
    let initial = make_test_project();
    let registry = TestRegistry::new();
    let mut bus = TransactionBus::new(initial, HistoryConfig::new(32).unwrap(), &registry).unwrap();
    let mut journal = AiSessionJournal::new("session-codec").unwrap();
    let track_id = TrackId::new(1);
    dispatch_and_record(
        &mut bus,
        &mut journal,
        &registry,
        1,
        "daw_add_track",
        Some("cp-1"),
        vec![Command::AddTrack {
            track_id,
            name: NonEmptyString::new("Keys").unwrap(),
            patch: make_patch(),
            gain_db: GainDb::new(0.0).unwrap(),
            pan: Pan::new(0.0).unwrap(),
        }],
        Vec::new(),
        None,
    );

    let encoded = encode_ndjson(journal.entries(), NdjsonCodecLimits::default()).unwrap();
    let decoded = decode_ndjson(&encoded, NdjsonCodecLimits::default()).unwrap();
    assert_eq!(decoded, journal.entries());

    let line_limit_err = decode_ndjson(
        &encoded,
        NdjsonCodecLimits {
            max_line_bytes: 32,
            max_entries: 100,
        },
    )
    .unwrap_err();
    assert!(matches!(line_limit_err, JournalError::LineTooLong { .. }));

    let count_limit_err = decode_ndjson(
        &encoded,
        NdjsonCodecLimits {
            max_line_bytes: 1_048_576,
            max_entries: 0,
        },
    )
    .unwrap_err();
    assert!(matches!(
        count_limit_err,
        JournalError::TooManyEntries { .. }
    ));
}
