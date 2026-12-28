use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use unbound_daw_core::snapshot_recovery::{
    RetentionPolicy, SnapshotFrameKind, SnapshotJournal, SnapshotRecoveryError, compress_bytes,
    decompress_bytes, encode_canonical_envelope_bytes, recover_and_commit_target,
    recover_latest_healthy, recover_to_checkpoint, scan_healthy_checkpoints, verify_frame_bytes,
};
use unbound_daw_core::{
    BeatUnit, BpmMilli, BusTarget, FiniteF64, GainDb, LoadWarning, MidiClip, MidiNote, MidiPitch,
    MidiVelocity, NodeKindId, NodeSpec, NonEmptyString, Pan, ParamKey, ParamSpec, ParamValue,
    PatchGraph, PatchNode, PortDirection, PortKind, PortName, PortSpec, Project, ProjectEnvelope,
    StaticNodeRegistry, Tick, TickDuration, TimeSignature, Timebase, Track, TrackFreezeState,
    TrackRecordArm,
};

static TEST_DIR_SEQ: AtomicU64 = AtomicU64::new(0);

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(label: &str) -> Self {
        let pid = std::process::id();
        let seq = TEST_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("unbound_daw_m4_snap_{label}_{pid}_{seq}"));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn build_registry() -> StaticNodeRegistry {
    let mut registry = StaticNodeRegistry::new();
    let mut params = BTreeMap::new();
    params.insert(
        ParamKey::new("gain").unwrap(),
        ParamSpec::Float {
            min: FiniteF64::new(0.0).unwrap(),
            max: FiniteF64::new(2.0).unwrap(),
            required: true,
        },
    );
    registry.register(NodeSpec {
        kind: NodeKindId::new("synth.out").unwrap(),
        ports: vec![PortSpec {
            name: PortName::new("in").unwrap(),
            kind: PortKind::Audio,
            direction: PortDirection::Input,
        }],
        params,
    });
    registry
}

fn build_large_project(track_count: usize, notes_per_clip: usize) -> Project {
    let tb = Timebase::new(
        BpmMilli::new(120_000).unwrap(),
        TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
    );
    let mut project = Project::new(NonEmptyString::new("M4 Large Session").unwrap(), tb);

    for t in 0..track_count {
        let track_id = project.id_allocator.allocate_track().unwrap();
        let node_id = project.id_allocator.allocate_patch_node().unwrap();
        let clip_id = project.id_allocator.allocate_clip().unwrap();
        let mut notes = BTreeMap::new();
        for n in 0..notes_per_clip {
            let note_id = project.id_allocator.allocate_note().unwrap();
            let pitch = MidiPitch::new(((36 + (t * 3 + n) % 60) as u8).min(127)).unwrap();
            let velocity = MidiVelocity::new(((64 + (n * 7) % 60) as u8).clamp(1, 127)).unwrap();
            notes.insert(
                note_id,
                MidiNote {
                    id: note_id,
                    start_offset: Tick::new((n as u64) * 120),
                    duration: TickDuration::new(90).unwrap(),
                    pitch,
                    velocity,
                    extra_fields: BTreeMap::new(),
                },
            );
        }

        let mut clips = BTreeMap::new();
        clips.insert(
            clip_id,
            MidiClip {
                id: clip_id,
                name: NonEmptyString::new(format!("Clip {t}")).unwrap(),
                start: Tick::new(0),
                duration: TickDuration::new((notes_per_clip as u64) * 120 + 480).unwrap(),
                notes,
                extra_fields: BTreeMap::new(),
            },
        );

        let mut params = BTreeMap::new();
        params.insert(
            ParamKey::new("gain").unwrap(),
            ParamValue::Float(FiniteF64::new(1.0).unwrap()),
        );
        let patch = PatchGraph::new(PatchNode {
            id: node_id,
            kind: NodeKindId::new("synth.out").unwrap(),
            bypass: false,
            params,
            extra_fields: BTreeMap::new(),
        });

        let track = Track {
            id: track_id,
            name: NonEmptyString::new(format!("Track {t:03}")).unwrap(),
            mute: false,
            solo: false,
            gain_db: GainDb::new(-3.0).unwrap(),
            pan: Pan::new(0.0).unwrap(),
            color_index: (t % 12) as u8,
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
            record_arm: TrackRecordArm::default(),
            patch,
            clips,
            audio_clips: BTreeMap::new(),
            freeze_state: TrackFreezeState::Unfrozen,
            extra_fields: BTreeMap::new(),
        };
        project.tracks.insert(track_id, track);
    }

    project
}

#[test]
fn large_96_track_base_and_deltas_roundtrip_and_compress() {
    let dir = TempDirGuard::new("large_roundtrip");
    let registry = build_registry();
    let policy = RetentionPolicy {
        max_bases: 2,
        max_deltas_per_base: 8,
    };

    let mut journal = SnapshotJournal::open(&dir.path, policy).unwrap();
    let mut project = build_large_project(96, 64);

    let base_entry = journal.commit_project(&project).unwrap();
    assert_eq!(base_entry.kind, SnapshotFrameKind::Base);
    assert_eq!(base_entry.seq, 1);
    assert!(
        base_entry.compressed_len * 3 < base_entry.uncompressed_len,
        "expected strong base compression: compressed={} uncompressed={}",
        base_entry.compressed_len,
        base_entry.uncompressed_len
    );

    let first_track_id = *project.tracks.keys().next().unwrap();
    let mut expected_snapshots = vec![(1u64, project.clone())];

    for step in 1..=4u64 {
        let track = project.tracks.get_mut(&first_track_id).unwrap();
        track.name = NonEmptyString::new(format!("Edited Track Step {step}")).unwrap();
        track.mute = step % 2 == 1;
        project.revision = project.revision.next().unwrap();

        let delta_entry = journal.commit_project(&project).unwrap();
        assert_eq!(delta_entry.kind, SnapshotFrameKind::Delta);
        assert_eq!(delta_entry.seq, step + 1);
        assert_eq!(delta_entry.base_seq, 1);
        assert!(
            delta_entry.compressed_len * 10 < base_entry.uncompressed_len,
            "expected compact delta: delta_compressed={} base_uncompressed={}",
            delta_entry.compressed_len,
            base_entry.uncompressed_len
        );
        expected_snapshots.push((delta_entry.seq, project.clone()));
    }

    let latest = recover_latest_healthy(&dir.path, &registry).unwrap();
    assert_eq!(latest.restored_seq, 5);
    assert_eq!(latest.base_seq, 1);
    assert_eq!(latest.replayed_deltas, 4);
    assert!(!latest.used_fallback);
    assert_eq!(latest.outcome.project, project);

    for (seq, expected_proj) in expected_snapshots {
        let restored = recover_to_checkpoint(&dir.path, seq, &registry).unwrap();
        assert_eq!(restored.restored_seq, seq);
        assert_eq!(restored.outcome.project, expected_proj);
    }
}

#[test]
fn corruption_truncation_and_chain_break_fail_fast_with_fallback() {
    let dir = TempDirGuard::new("corrupt_fallback");
    let registry = build_registry();
    let policy = RetentionPolicy {
        max_bases: 2,
        max_deltas_per_base: 8,
    };

    let mut journal = SnapshotJournal::open(&dir.path, policy).unwrap();
    let mut project = build_large_project(8, 16);
    let e1 = journal.commit_project(&project).unwrap();

    let t0 = *project.tracks.keys().next().unwrap();
    project.tracks.get_mut(&t0).unwrap().mute = true;
    project.revision = project.revision.next().unwrap();
    let e2 = journal.commit_project(&project).unwrap();
    let expected_at_2 = project.clone();

    project.tracks.get_mut(&t0).unwrap().solo = true;
    project.revision = project.revision.next().unwrap();
    let e3 = journal.commit_project(&project).unwrap();

    project.tracks.get_mut(&t0).unwrap().mute = false;
    project.revision = project.revision.next().unwrap();
    let e4 = journal.commit_project(&project).unwrap();

    let e3_path = dir.path.join(&e3.file_name);
    let original_e3 = fs::read(&e3_path).unwrap();

    let mut flipped = original_e3.clone();
    let mid = flipped.len() / 2;
    flipped[mid] ^= 0x5A;
    let err = verify_frame_bytes(&flipped, Some(e3.seq), Some(&e2.frame_sha256), Some(e2.seq))
        .unwrap_err();
    assert!(
        matches!(
            err,
            SnapshotRecoveryError::ChecksumMismatch {
                frame_seq: 3,
                last_healthy_seq: Some(2),
                ..
            }
        ),
        "unexpected error: {err:?}"
    );

    let truncated = &original_e3[..original_e3.len() - 10];
    let trunc_err = verify_frame_bytes(
        truncated,
        Some(e3.seq),
        Some(&e2.frame_sha256),
        Some(e2.seq),
    )
    .unwrap_err();
    assert!(matches!(
        trunc_err,
        SnapshotRecoveryError::TruncatedPayload { .. }
    ));

    let chain_err =
        verify_frame_bytes(&original_e3, Some(e3.seq), Some("deadbeef"), Some(e2.seq)).unwrap_err();
    assert!(matches!(
        chain_err,
        SnapshotRecoveryError::HashChainBroken {
            frame_seq: 3,
            last_healthy_seq: Some(2),
            ..
        }
    ));

    let seq_err = verify_frame_bytes(&original_e3, Some(99), Some(&e2.frame_sha256), Some(e2.seq))
        .unwrap_err();
    assert!(matches!(
        seq_err,
        SnapshotRecoveryError::SequenceGap {
            expected: 99,
            found: 3,
            ..
        }
    ));

    fs::write(&e3_path, &flipped).unwrap();

    let scan = scan_healthy_checkpoints(&dir.path).unwrap();
    assert_eq!(scan.first_corrupt_seq, Some(e3.seq));
    assert_eq!(scan.latest_healthy_seq, Some(e2.seq));
    assert_eq!(scan.healthy_checkpoints.len(), 2);
    assert_eq!(scan.corrupt_issues.len(), 2);

    let target_project_path = dir.path.join("recovered_project.json");
    let recovered =
        recover_and_commit_target(&dir.path, None, &target_project_path, &registry).unwrap();
    assert!(recovered.used_fallback);
    assert_eq!(recovered.restored_seq, e2.seq);
    assert_eq!(recovered.outcome.project, expected_at_2);
    assert!(target_project_path.exists());
    assert!(e1.seq < e4.seq);
}

#[test]
fn unknown_fields_preserved_and_deterministic_serialization() {
    let dir = TempDirGuard::new("unknown_det");
    let registry = build_registry();
    let mut project = build_large_project(4, 8);
    project
        .extra_fields
        .insert("z_ext".to_owned(), serde_json::json!({"b": 2, "a": 1}));
    project
        .extra_fields
        .insert("a_ext".to_owned(), serde_json::json!("hello"));

    let t0 = *project.tracks.keys().next().unwrap();
    project.tracks.get_mut(&t0).unwrap().extra_fields.insert(
        "track_plugin_meta".to_owned(),
        serde_json::json!({"vendor": "unbound", "ver": 3}),
    );

    let mut env_a = ProjectEnvelope::v1(project.clone());
    env_a
        .extra_fields
        .insert("env_flag".to_owned(), serde_json::json!(true));
    let mut env_b = ProjectEnvelope::v1(project.clone());
    env_b
        .extra_fields
        .insert("env_flag".to_owned(), serde_json::json!(true));

    let bytes_a = encode_canonical_envelope_bytes(&env_a).unwrap();
    let bytes_b = encode_canonical_envelope_bytes(&env_b).unwrap();
    assert_eq!(bytes_a, bytes_b);

    let compressed = compress_bytes(&bytes_a);
    let decompressed = decompress_bytes(&compressed).unwrap();
    assert_eq!(decompressed, bytes_a);

    let mut journal = SnapshotJournal::open(&dir.path, RetentionPolicy::default()).unwrap();
    journal.commit_envelope(&env_a).unwrap();

    env_a
        .extra_fields
        .insert("env_step2".to_owned(), serde_json::json!([1, 2, 3]));
    env_a.project.revision = env_a.project.revision.next().unwrap();
    journal.commit_envelope(&env_a).unwrap();

    let report = recover_latest_healthy(&dir.path, &registry).unwrap();
    assert_eq!(report.outcome.envelope_extra_fields, env_a.extra_fields);
    assert_eq!(
        report.outcome.project.extra_fields,
        env_a.project.extra_fields
    );
    assert!(
        report.outcome.warnings.iter().any(
            |w| matches!(w, LoadWarning::UnknownField { key, .. } if key == "track_plugin_meta")
        )
    );
}

#[test]
fn retention_policy_prunes_old_bases_and_reopen_hydrates_tip() {
    let dir = TempDirGuard::new("retention_reopen");
    let registry = build_registry();
    let policy = RetentionPolicy {
        max_bases: 2,
        max_deltas_per_base: 2,
    };

    let mut project = build_large_project(2, 4);
    let t0 = *project.tracks.keys().next().unwrap();

    {
        let mut journal = SnapshotJournal::open(&dir.path, policy).unwrap();
        let e1 = journal.commit_project(&project).unwrap();
        assert_eq!(e1.kind, SnapshotFrameKind::Base);
        project.revision = project.revision.next().unwrap();
        let e2 = journal.commit_project(&project).unwrap();
        assert_eq!(e2.kind, SnapshotFrameKind::Delta);
    }

    {
        let mut reopened = SnapshotJournal::open(&dir.path, policy).unwrap();
        project.tracks.get_mut(&t0).unwrap().mute = true;
        project.revision = project.revision.next().unwrap();
        let e3 = reopened.commit_project(&project).unwrap();
        assert_eq!(e3.kind, SnapshotFrameKind::Delta);
        assert_eq!(e3.base_seq, 1);

        for _ in 0..7 {
            project.revision = project.revision.next().unwrap();
            reopened.commit_project(&project).unwrap();
        }

        let base_count = reopened
            .manifest()
            .entries
            .iter()
            .filter(|e| e.kind == SnapshotFrameKind::Base)
            .count();
        assert_eq!(base_count, 2);
        assert!(
            !dir.path.join("base_00000001.udsnap").exists(),
            "old evicted base file should be deleted"
        );
    }

    let report = recover_latest_healthy(&dir.path, &registry).unwrap();
    assert_eq!(report.outcome.project, project);
}
