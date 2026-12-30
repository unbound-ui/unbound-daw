use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use unbound_daw_core::autosave::AutosavePolicy;
#[cfg(unix)]
use unbound_daw_core::autosave_runtime::inspect_session_lease;
use unbound_daw_core::autosave_runtime::{
    AutosaveRuntime, AutosaveRuntimeConfig, AutosaveRuntimeError, AutosaveRuntimeOpenParams,
    ProcessLivenessProbe, SESSION_LOCK_FILE_NAME, read_session_lease,
    recover_workspace_after_crash,
};
use unbound_daw_core::bundle::sha256_hex;
use unbound_daw_core::id::ProjectRevision;
use unbound_daw_core::recovery_guard::{
    DEFAULT_MAX_JSON_DEPTH, RecoveryGuardError, check_json_bytes_depth,
};
#[cfg(unix)]
use unbound_daw_core::snapshot_recovery::recover_latest_healthy;
use unbound_daw_core::snapshot_recovery::{
    DeltaKey, DeltaOp, FRAME_MAGIC, MANIFEST_FILE_NAME, RetentionPolicy,
    SNAPSHOT_FORMAT_VERSION_V1, SnapshotFrameHeader, SnapshotFrameKind, SnapshotJournal,
    SnapshotRecoveryError, apply_json_delta, compress_bytes, decompress_bytes,
    diagnose_checkpoint_chain, encode_frame_bytes, read_manifest_file, verify_frame_bytes,
    verify_project_envelope_json,
};
use unbound_daw_core::{
    BeatUnit, BpmMilli, BusTarget, FiniteF64, GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity,
    NodeKindId, NodeSpec, NonEmptyString, Pan, ParamKey, ParamSpec, ParamValue, PatchGraph,
    PatchNode, PortDirection, PortKind, PortName, PortSpec, Project, SCHEMA_VERSION_V1,
    StaticNodeRegistry, Tick, TickDuration, TimeSignature, Timebase, Track, TrackFreezeState,
    TrackRecordArm,
};

static SEC2_DIR_SEQ: AtomicU64 = AtomicU64::new(0);

struct Sec2TempDir {
    path: PathBuf,
}

impl Sec2TempDir {
    fn new(label: &str) -> Self {
        let pid = std::process::id();
        let seq = SEC2_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("unbound_daw_m9_sec2_{label}_{pid}_{seq}"));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create sec2 temp dir");
        Self { path }
    }
}

impl Drop for Sec2TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

struct StaticProbe {
    alive: BTreeSet<u32>,
}

impl ProcessLivenessProbe for StaticProbe {
    fn is_pid_alive(&self, pid: u32) -> bool {
        self.alive.contains(&pid)
    }
}

fn build_registry() -> StaticNodeRegistry {
    let mut registry = StaticNodeRegistry::new();
    let mut params = BTreeMap::new();
    params.insert(
        ParamKey::new("gain").expect("param key"),
        ParamSpec::Float {
            min: FiniteF64::new(0.0).expect("min"),
            max: FiniteF64::new(2.0).expect("max"),
            required: true,
        },
    );
    registry.register(NodeSpec {
        kind: NodeKindId::new("synth.out").expect("kind"),
        ports: vec![PortSpec {
            name: PortName::new("in").expect("port"),
            kind: PortKind::Audio,
            direction: PortDirection::Input,
        }],
        params,
    });
    registry
}

fn build_project(name: &str, track_count: usize) -> Project {
    let tb = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    let mut project = Project::new(NonEmptyString::new(name).expect("name"), tb);
    for idx in 0..track_count {
        let track_id = project.id_allocator.allocate_track().expect("track");
        let node_id = project.id_allocator.allocate_patch_node().expect("node");
        let clip_id = project.id_allocator.allocate_clip().expect("clip");
        let note_id = project.id_allocator.allocate_note().expect("note");

        let mut notes = BTreeMap::new();
        notes.insert(
            note_id,
            MidiNote {
                id: note_id,
                start_offset: Tick::new(0),
                duration: TickDuration::new(480).expect("dur"),
                pitch: MidiPitch::new(60 + (idx as u8 % 12)).expect("pitch"),
                velocity: MidiVelocity::new(96).expect("vel"),
                extra_fields: BTreeMap::new(),
            },
        );
        let mut clips = BTreeMap::new();
        clips.insert(
            clip_id,
            MidiClip {
                id: clip_id,
                name: NonEmptyString::new(format!("Clip {idx}")).expect("clip name"),
                start: Tick::new(0),
                duration: TickDuration::new(1920).expect("clip dur"),
                notes,
                extra_fields: BTreeMap::new(),
            },
        );
        let mut params = BTreeMap::new();
        params.insert(
            ParamKey::new("gain").expect("key"),
            ParamValue::Float(FiniteF64::new(1.0).expect("val")),
        );
        let patch = PatchGraph::new(PatchNode {
            id: node_id,
            kind: NodeKindId::new("synth.out").expect("kind"),
            bypass: false,
            params,
            extra_fields: BTreeMap::new(),
        });
        project.tracks.insert(
            track_id,
            Track {
                id: track_id,
                name: NonEmptyString::new(format!("Track {idx}")).expect("track name"),
                mute: false,
                solo: false,
                gain_db: GainDb::new(-3.0).expect("gain"),
                pan: Pan::new(0.0).expect("pan"),
                color_index: (idx % 12) as u8,
                output_target: BusTarget::Master,
                sends: BTreeMap::new(),
                record_arm: TrackRecordArm::default(),
                patch,
                clips,
                audio_clips: BTreeMap::new(),
                freeze_state: TrackFreezeState::Unfrozen,
                extra_fields: BTreeMap::new(),
            },
        );
    }
    project
}

fn craft_lz77_bomb(match_tokens: usize, declared_uncompressed: u64) -> Vec<u8> {
    let mut tokens = Vec::with_capacity(2 + match_tokens * 3);
    tokens.push(0x00);
    tokens.push(b'A');
    for _ in 0..match_tokens {
        tokens.push(0xFF);
        tokens.extend_from_slice(&1_u16.to_le_bytes());
    }
    let mut out = Vec::with_capacity(21 + tokens.len());
    out.extend_from_slice(b"UDCZ");
    out.push(1);
    out.extend_from_slice(&declared_uncompressed.to_le_bytes());
    out.extend_from_slice(&(tokens.len() as u64).to_le_bytes());
    out.extend_from_slice(&tokens);
    out
}

fn wrap_raw_frame(seq: u64, compressed_payload: &[u8], declared_uncompressed: u64) -> Vec<u8> {
    let header = SnapshotFrameHeader {
        format_version: SNAPSHOT_FORMAT_VERSION_V1,
        schema_version: SCHEMA_VERSION_V1,
        seq,
        base_seq: seq,
        kind: SnapshotFrameKind::Base,
        parent_sha256: None,
        uncompressed_sha256: sha256_hex(b"placeholder"),
        payload_sha256: sha256_hex(compressed_payload),
        uncompressed_len: declared_uncompressed,
        compressed_len: compressed_payload.len() as u64,
    };
    let header_json = serde_json::to_vec(&header).expect("serialize header");
    let header_len = u32::try_from(header_json.len()).expect("header len");

    let mut frame = Vec::new();
    frame.extend_from_slice(FRAME_MAGIC);
    frame.extend_from_slice(&header_len.to_le_bytes());
    frame.extend_from_slice(&(compressed_payload.len() as u64).to_le_bytes());
    frame.extend_from_slice(&header_json);
    frame.extend_from_slice(compressed_payload);
    let sha = sha256_hex(&frame);
    frame.extend_from_slice(sha.as_bytes());
    frame
}

#[test]
fn tampered_manifest_path_traversal_cannot_delete_or_read_outside_files() {
    let parent = Sec2TempDir::new("manifest_traversal");
    let workspace = parent.path.join("workspace");
    fs::create_dir_all(&workspace).expect("create workspace");
    let victim = parent.path.join("victim.txt");
    fs::write(&victim, b"precious-user-file").expect("write victim");

    let policy = RetentionPolicy {
        max_bases: 1,
        max_deltas_per_base: 1,
    };
    let mut journal = SnapshotJournal::open(&workspace, policy).expect("open journal");
    let mut project = build_project("Traversal Defense", 2);
    journal.commit_project(&project).expect("commit base 1");

    let manifest_path = workspace.join(MANIFEST_FILE_NAME);
    let mut manifest = read_manifest_file(&manifest_path).expect("read manifest");
    manifest.entries[0].file_name = "../victim.txt".to_owned();
    let tampered_bytes = serde_json::to_vec_pretty(&manifest).expect("serialize tampered");
    fs::write(&manifest_path, tampered_bytes).expect("write tampered manifest");

    let err = read_manifest_file(&manifest_path).unwrap_err();
    assert!(matches!(
        err,
        SnapshotRecoveryError::SecurityGuard(RecoveryGuardError::PathTraversal { .. })
    ));

    let scan = diagnose_checkpoint_chain(&workspace, &manifest);
    assert!(scan.healthy_checkpoints.is_empty());
    assert_eq!(scan.corrupt_issues.len(), 1);

    let mut reopened = SnapshotJournal::open(&workspace, policy).expect("reopen safely");
    for step in 1..=3 {
        project.revision = ProjectRevision::new(step);
        reopened
            .commit_project(&project)
            .expect("commit after reopen");
    }

    assert!(
        victim.exists(),
        "outside file must never be deleted during prune"
    );
    assert_eq!(
        fs::read(&victim).expect("read victim"),
        b"precious-user-file"
    );
}

#[cfg(unix)]
#[test]
fn symlink_outside_sandbox_is_rejected_for_snapshot_frames_and_session_lease() {
    let parent = Sec2TempDir::new("symlink_escape");
    let workspace = parent.path.join("workspace");
    fs::create_dir_all(&workspace).expect("create workspace");
    let outside_secret = parent.path.join("outside.json");
    fs::write(&outside_secret, b"{\"secret\":true}").expect("write outside");

    let frame_link = workspace.join("base_00000001.udsnap");
    std::os::unix::fs::symlink(&outside_secret, &frame_link).expect("create frame symlink");
    let lease_link = workspace.join(SESSION_LOCK_FILE_NAME);
    std::os::unix::fs::symlink(&outside_secret, &lease_link).expect("create lease symlink");

    let lease_err = read_session_lease(&workspace).unwrap_err();
    assert!(matches!(
        lease_err,
        AutosaveRuntimeError::SecurityGuard(RecoveryGuardError::SymlinkEscape { .. })
    ));

    let probe = StaticProbe {
        alive: BTreeSet::new(),
    };
    let inspect_err =
        inspect_session_lease(&workspace, None, None, 15_000, 100_000, &probe).unwrap_err();
    assert!(matches!(
        inspect_err,
        AutosaveRuntimeError::SecurityGuard(RecoveryGuardError::SymlinkEscape { .. })
    ));

    let registry = build_registry();
    let recover_err = recover_latest_healthy(&workspace, &registry).unwrap_err();
    assert!(matches!(
        recover_err,
        SnapshotRecoveryError::NoHealthyCheckpoint
    ));
    assert!(outside_secret.exists());
}

#[test]
fn lz77_decompression_bombs_abort_fast_without_oom() {
    let bomb_4gib = craft_lz77_bomb(32_000, 4_u64 * 1024 * 1024 * 1024);
    let started = Instant::now();
    let err = decompress_bytes(&bomb_4gib).unwrap_err();
    let elapsed_ms = started.elapsed().as_millis();
    assert!(matches!(
        err,
        SnapshotRecoveryError::SecurityGuard(
            RecoveryGuardError::DecompressionSizeLimitExceeded { .. }
        )
    ));
    assert!(
        elapsed_ms < 500,
        "4 GiB bomb must reject immediately, took {elapsed_ms}ms"
    );

    let ratio_tokens = 2_000;
    let ratio_declared = (1 + ratio_tokens * 130) as u64;
    let ratio_bomb = craft_lz77_bomb(ratio_tokens, ratio_declared);
    let ratio_err = decompress_bytes(&ratio_bomb).unwrap_err();
    assert!(matches!(
        ratio_err,
        SnapshotRecoveryError::SecurityGuard(RecoveryGuardError::ExpansionRatioExceeded { .. })
    ));

    let wrapped_frame = wrap_raw_frame(1, &ratio_bomb, ratio_declared);
    let frame_err = verify_frame_bytes(&wrapped_frame, Some(1), None, None).unwrap_err();
    assert!(matches!(
        frame_err,
        SnapshotRecoveryError::SecurityGuard(RecoveryGuardError::ExpansionRatioExceeded { .. })
    ));
}

#[test]
fn thousand_level_nested_json_and_deep_delta_paths_are_rejected_without_stack_overflow() {
    let mut nested = String::with_capacity(2_010);
    for _ in 0..1_000 {
        nested.push('[');
    }
    nested.push('0');
    for _ in 0..1_000 {
        nested.push(']');
    }

    let depth_err = check_json_bytes_depth(nested.as_bytes(), DEFAULT_MAX_JSON_DEPTH).unwrap_err();
    assert!(matches!(
        depth_err,
        RecoveryGuardError::JsonDepthExceeded { .. }
    ));

    let registry = build_registry();
    let env_err = verify_project_envelope_json(nested.as_bytes(), &registry).unwrap_err();
    assert!(matches!(
        env_err,
        SnapshotRecoveryError::SecurityGuard(RecoveryGuardError::JsonDepthExceeded { .. })
    ));

    let (deep_frame, _, _) =
        encode_frame_bytes(1, 1, SnapshotFrameKind::Base, None, nested.as_bytes())
            .expect("encode deep frame");
    let frame_err = verify_frame_bytes(&deep_frame, Some(1), None, None).unwrap_err();
    assert!(matches!(
        frame_err,
        SnapshotRecoveryError::SecurityGuard(RecoveryGuardError::JsonDepthExceeded { .. })
    ));

    let dir = Sec2TempDir::new("deep_lease");
    fs::write(dir.path.join(SESSION_LOCK_FILE_NAME), nested.as_bytes()).expect("write deep lease");
    let lease_err = read_session_lease(&dir.path).unwrap_err();
    assert!(matches!(
        lease_err,
        AutosaveRuntimeError::SecurityGuard(RecoveryGuardError::JsonDepthExceeded { .. })
    ));

    let mut base = serde_json::json!({ "root": {} });
    let deep_path: Vec<DeltaKey> = (0..200)
        .map(|idx| DeltaKey::Key(format!("level_{idx}")))
        .collect();
    let ops = vec![DeltaOp::Set {
        path: deep_path,
        value: serde_json::json!(42),
    }];
    let delta_err = apply_json_delta(2, &mut base, &ops).unwrap_err();
    assert!(matches!(
        delta_err,
        SnapshotRecoveryError::SecurityGuard(RecoveryGuardError::DeltaDepthExceeded { .. })
    ));
}

#[test]
fn deterministic_fuzz_random_and_truncated_frames_never_panic() {
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    let mut next_u64 = || {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    };

    let sample_valid = compress_bytes(b"{\"schema_version\":1,\"tracks\":{}}");
    for cut in 0..sample_valid.len() {
        let _ = decompress_bytes(&sample_valid[..cut]);
    }

    for i in 0..2_000_usize {
        let len = (next_u64() as usize) % 256;
        let mut buf = Vec::with_capacity(len);
        for _ in 0..len {
            buf.push((next_u64() & 0xFF) as u8);
        }
        if i % 4 == 0 && buf.len() >= 5 {
            buf[..4].copy_from_slice(b"UDCZ");
            buf[4] = 1;
        }
        let _ = decompress_bytes(&buf);
        let _ = verify_frame_bytes(&buf, Some(1), None, None);
    }
}

#[test]
fn healthy_autosave_and_snapshot_recovery_remain_100_percent_backward_compatible() {
    let dir = Sec2TempDir::new("healthy_compat");
    let registry = build_registry();
    let target_path = dir.path.join("restored_song.udaw.json");
    let probe_alive = StaticProbe {
        alive: BTreeSet::from([4242]),
    };

    let config = AutosaveRuntimeConfig {
        debounce_ms: 500,
        max_interval_ms: 5_000,
        min_revision_delta: 1,
        heartbeat_interval_ms: 2_000,
        lease_stale_timeout_ms: 10_000,
        journal_retention: RetentionPolicy {
            max_bases: 2,
            max_deltas_per_base: 4,
        },
        legacy_autosave_policy: AutosavePolicy::default(),
        sync_legacy_slot_on_base: true,
        enabled: true,
    };

    let mut project = build_project("Healthy Compat Session", 6);
    let first_track = *project.tracks.keys().next().expect("first track");

    {
        let mut runtime = AutosaveRuntime::open(AutosaveRuntimeOpenParams {
            workspace_dir: dir.path.clone(),
            project_key: "compat-song".to_owned(),
            source_project_path: Some(target_path.clone()),
            session_id: "sess-compat".to_owned(),
            pid: 4242,
            config,
            now_unix_ms: 100_000,
            probe: &probe_alive,
        })
        .expect("open runtime");

        for step in 1_u64..=6 {
            project.tracks.get_mut(&first_track).expect("track").mute = step % 2 == 1;
            project.revision = ProjectRevision::new(step);
            runtime.mark_dirty(project.revision, 100_000 + step * 1_000);
            runtime
                .tick(&project, 100_000 + step * 1_000 + 600)
                .expect("save checkpoint");
        }
    }

    let recovered = recover_workspace_after_crash(&dir.path, Some(&target_path), true, &registry)
        .expect("recover healthy workspace");
    assert_eq!(recovered.healed.recovery.restored_seq, 6);
    assert_eq!(recovered.healed.recovery.outcome.project, project);
    assert!(target_path.exists());
}
