use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use unbound_daw_core::autosave::{AutosavePolicy, detect_recovery_candidate, write_autosave_slot};
use unbound_daw_core::autosave_runtime::{
    AutosaveRuntime, AutosaveRuntimeConfig, AutosaveRuntimeError, AutosaveRuntimeOpenParams,
    AutosaveTickOutcome, AutosaveTriggerReason, CrashDetectionReason, LeaseStatus,
    ProcessLivenessProbe, SESSION_LOCK_FILE_NAME, inspect_workspace_recovery, read_session_lease,
    recover_workspace_after_crash,
};
use unbound_daw_core::id::ProjectRevision;
use unbound_daw_core::persistence::{
    AtomicFileOps, AtomicWriteRetryPolicy, StdAtomicFileOps, WriteWarning, detect_orphan_backups,
    load_file, write_bytes_atomic_with_ops,
};
use unbound_daw_core::snapshot_recovery::{
    MANIFEST_FILE_NAME, RetentionPolicy, SnapshotFrameKind, read_manifest_file,
};
use unbound_daw_core::{
    BeatUnit, BpmMilli, BusTarget, FiniteF64, GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity,
    NodeKindId, NodeSpec, NonEmptyString, Pan, ParamKey, ParamSpec, ParamValue, PatchGraph,
    PatchNode, PortDirection, PortKind, PortName, PortSpec, Project, StaticNodeRegistry, Tick,
    TickDuration, TimeSignature, Timebase, Track, TrackFreezeState, TrackRecordArm,
};

static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(label: &str) -> Self {
        let pid = std::process::id();
        let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("unbound_daw_m9_h1_{label}_{pid}_{seq}"));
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

struct MockProcessProbe {
    alive_pids: BTreeSet<u32>,
}

impl MockProcessProbe {
    fn with_alive(pids: &[u32]) -> Self {
        Self {
            alive_pids: pids.iter().copied().collect(),
        }
    }
}

impl ProcessLivenessProbe for MockProcessProbe {
    fn is_pid_alive(&self, pid: u32) -> bool {
        self.alive_pids.contains(&pid)
    }
}

struct FaultInjectingAtomicOps {
    inner: StdAtomicFileOps,
    rename_failures_remaining: usize,
    sync_failures_remaining: usize,
    rename_calls: usize,
    sync_calls: usize,
    recorded_delays_ms: Vec<u64>,
}

impl FaultInjectingAtomicOps {
    fn new(rename_failures: usize, sync_failures: usize) -> Self {
        Self {
            inner: StdAtomicFileOps,
            rename_failures_remaining: rename_failures,
            sync_failures_remaining: sync_failures,
            rename_calls: 0,
            sync_calls: 0,
            recorded_delays_ms: Vec::new(),
        }
    }
}

impl AtomicFileOps for FaultInjectingAtomicOps {
    fn stage_temp_file(&mut self, tmp_path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        self.inner.stage_temp_file(tmp_path, bytes)
    }

    fn rename(&mut self, from: &Path, to: &Path) -> std::io::Result<()> {
        self.rename_calls += 1;
        if self.rename_failures_remaining > 0 {
            self.rename_failures_remaining -= 1;
            let kind = if self.rename_calls % 2 == 1 {
                std::io::ErrorKind::PermissionDenied
            } else {
                std::io::ErrorKind::WouldBlock
            };
            return Err(std::io::Error::new(kind, "simulated transient file lock"));
        }
        self.inner.rename(from, to)
    }

    fn remove_file(&mut self, path: &Path) -> std::io::Result<()> {
        self.inner.remove_file(path)
    }

    fn exists(&self, path: &Path) -> bool {
        self.inner.exists(path)
    }

    fn is_dir(&self, path: &Path) -> bool {
        self.inner.is_dir(path)
    }

    fn sync_file_write_handle(&mut self, path: &Path) -> std::io::Result<()> {
        self.sync_calls += 1;
        if self.sync_failures_remaining > 0 {
            self.sync_failures_remaining -= 1;
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "simulated antivirus post-sync lock",
            ));
        }
        self.inner.sync_file_write_handle(path)
    }

    fn sync_parent_dir(&mut self, parent: &Path) -> std::io::Result<()> {
        self.inner.sync_parent_dir(parent)
    }

    fn sleep(&mut self, delay: Duration) {
        self.recorded_delays_ms
            .push(u64::try_from(delay.as_millis()).unwrap_or(u64::MAX));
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
        BpmMilli::new(122_000).expect("bpm"),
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
                velocity: MidiVelocity::new(100).expect("vel"),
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
                gain_db: GainDb::new(-2.0).expect("gain"),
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

#[test]
fn atomic_write_retries_transient_locks_and_defers_post_sync_without_orphans() {
    let dir = TempDirGuard::new("atomic_retry");
    let target = dir.path.join("session.udaw.json");
    fs::write(&target, b"initial-content").expect("seed target");

    let zero_policy = AtomicWriteRetryPolicy::zero_delay(6);
    let mut ops = FaultInjectingAtomicOps::new(3, 0);
    let outcome = write_bytes_atomic_with_ops(&target, b"updated-v2", zero_policy, true, &mut ops)
        .expect("atomic write should succeed on 4th attempt");

    assert_eq!(outcome.replace_attempts, 4);
    assert_eq!(outcome.sync_attempts, 1);
    assert!(outcome.warnings.is_empty());
    assert_eq!(ops.rename_calls, 4);
    assert_eq!(ops.recorded_delays_ms, vec![0, 0, 0]);
    assert_eq!(fs::read(&target).expect("read target"), b"updated-v2");

    let leftover: Vec<String> = fs::read_dir(&dir.path)
        .expect("read dir")
        .map(|entry| {
            entry
                .expect("entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .filter(|name| name.contains(".tmp.") || name.contains(".bak."))
        .collect();
    assert!(
        leftover.is_empty(),
        "found orphan temp/bak files: {leftover:?}"
    );

    let backoff_policy = AtomicWriteRetryPolicy::default();
    let mut post_sync_ops = FaultInjectingAtomicOps::new(0, 10);
    let sync_deferred = write_bytes_atomic_with_ops(
        &target,
        b"updated-v3",
        backoff_policy,
        true,
        &mut post_sync_ops,
    )
    .expect("post sync lock must degrade to warning instead of false failure");

    assert_eq!(fs::read(&target).expect("read target v3"), b"updated-v3");
    assert_eq!(sync_deferred.sync_attempts, 6);
    assert!(matches!(
        sync_deferred.warnings.as_slice(),
        [WriteWarning::PostSyncDeferred { attempts: 6, .. }]
    ));
    assert_eq!(post_sync_ops.recorded_delays_ms, vec![5, 10, 20, 40, 80]);

    let orphan_bak = dir.path.join(".session.udaw.json.bak.42.9");
    fs::write(&orphan_bak, b"orphan-backup-bytes").expect("write orphan bak");
    let detected = detect_orphan_backups(&target).expect("detect orphan backups");
    assert_eq!(detected.len(), 1);
    assert_eq!(detected[0].backup_path, orphan_bak);
    assert_eq!(detected[0].byte_len, 19);
}

#[test]
fn autosave_runtime_schedules_debounce_max_interval_and_enforces_session_lease() {
    let dir = TempDirGuard::new("runtime_lease");
    let source_path = dir.path.join("song.udaw.json");
    let probe = MockProcessProbe::with_alive(&[1001, 2002]);

    let config = AutosaveRuntimeConfig {
        debounce_ms: 3_000,
        max_interval_ms: 10_000,
        min_revision_delta: 1,
        heartbeat_interval_ms: 5_000,
        lease_stale_timeout_ms: 15_000,
        journal_retention: RetentionPolicy {
            max_bases: 2,
            max_deltas_per_base: 4,
        },
        legacy_autosave_policy: AutosavePolicy::default(),
        sync_legacy_slot_on_base: true,
        enabled: true,
    };

    let mut runtime = AutosaveRuntime::open(AutosaveRuntimeOpenParams {
        workspace_dir: dir.path.clone(),
        project_key: "m9-song".to_owned(),
        source_project_path: Some(source_path.clone()),
        session_id: "sess-a".to_owned(),
        pid: 1001,
        config: config.clone(),
        now_unix_ms: 1_000_000,
        probe: &probe,
    })
    .expect("open primary runtime");
    assert_eq!(*runtime.initial_lease_status(), LeaseStatus::Clean);

    let conflict_err = AutosaveRuntime::open(AutosaveRuntimeOpenParams {
        workspace_dir: dir.path.clone(),
        project_key: "m9-song".to_owned(),
        source_project_path: Some(source_path.clone()),
        session_id: "sess-b".to_owned(),
        pid: 2002,
        config: config.clone(),
        now_unix_ms: 1_002_000,
        probe: &probe,
    })
    .err()
    .expect("second active instance must be rejected");
    assert!(matches!(
        conflict_err,
        AutosaveRuntimeError::SessionLocked { ref existing }
            if existing.session_id == "sess-a" && existing.pid == 1001
    ));

    let mut project = build_project("M9 Session", 4);
    project.revision = ProjectRevision::new(1);
    runtime.mark_dirty(project.revision, 1_001_000);

    let deferred = runtime
        .tick(&project, 1_002_500)
        .expect("tick before debounce");
    assert!(matches!(
        deferred,
        AutosaveTickOutcome::Deferred {
            next_due_unix_ms: 1_004_000
        }
    ));

    let first_save = runtime
        .tick(&project, 1_004_000)
        .expect("tick after debounce");
    match first_save {
        AutosaveTickOutcome::Saved {
            entry,
            trigger,
            synced_legacy_slot,
        } => {
            assert_eq!(entry.kind, SnapshotFrameKind::Base);
            assert_eq!(entry.seq, 1);
            assert_eq!(trigger, AutosaveTriggerReason::DebounceElapsed);
            assert!(synced_legacy_slot.is_some());
        }
        other => panic!("expected Saved on debounce, got {other:?}"),
    }

    project.revision = ProjectRevision::new(2);
    let t0 = *project.tracks.keys().next().expect("first track");
    project.tracks.get_mut(&t0).expect("track").mute = true;
    runtime.mark_dirty(project.revision, 1_005_000);

    for step in 1_u64..=3 {
        let now = 1_005_000 + step * 2_000;
        project.revision = ProjectRevision::new(2 + step);
        runtime.mark_dirty(project.revision, now);
        let outcome = runtime.tick(&project, now).expect("continuous edit tick");
        assert!(matches!(outcome, AutosaveTickOutcome::Deferred { .. }));
    }

    let max_interval_save = runtime
        .tick(&project, 1_015_000)
        .expect("tick hitting max_interval");
    match max_interval_save {
        AutosaveTickOutcome::Saved {
            entry,
            trigger,
            synced_legacy_slot,
        } => {
            assert_eq!(entry.kind, SnapshotFrameKind::Delta);
            assert_eq!(entry.seq, 2);
            assert_eq!(trigger, AutosaveTriggerReason::MaxIntervalElapsed);
            assert!(synced_legacy_slot.is_none());
        }
        other => panic!("expected Saved on max interval, got {other:?}"),
    }

    runtime
        .shutdown_cleanly(project.revision, 1_020_000)
        .expect("clean shutdown");
    let lease_after_close = read_session_lease(&dir.path)
        .expect("read lease")
        .expect("lease exists");
    assert!(lease_after_close.clean_shutdown);

    let second_runtime = AutosaveRuntime::open(AutosaveRuntimeOpenParams {
        workspace_dir: dir.path.clone(),
        project_key: "m9-song".to_owned(),
        source_project_path: Some(source_path),
        session_id: "sess-b".to_owned(),
        pid: 2002,
        config,
        now_unix_ms: 1_021_000,
        probe: &probe,
    })
    .expect("second instance can open after clean shutdown");
    assert_eq!(*second_runtime.initial_lease_status(), LeaseStatus::Clean);
}

#[test]
fn crash_with_corrupt_manifest_and_latest_delta_self_heals_to_previous_healthy_checkpoint() {
    let dir = TempDirGuard::new("crash_self_heal");
    let registry = build_registry();
    let target_project_path = dir.path.join("recovered.udaw.json");
    let probe_alive = MockProcessProbe::with_alive(&[3003]);
    let probe_dead = MockProcessProbe::with_alive(&[]);

    let config = AutosaveRuntimeConfig {
        debounce_ms: 1_000,
        max_interval_ms: 10_000,
        min_revision_delta: 1,
        heartbeat_interval_ms: 5_000,
        lease_stale_timeout_ms: 15_000,
        journal_retention: RetentionPolicy {
            max_bases: 2,
            max_deltas_per_base: 8,
        },
        legacy_autosave_policy: AutosavePolicy::default(),
        sync_legacy_slot_on_base: true,
        enabled: true,
    };

    let mut project = build_project("Crash Recovery Demo", 4);
    let first_track_id = *project.tracks.keys().next().expect("track");
    let expected_second_newest;
    let newest_delta_file;

    {
        let mut runtime = AutosaveRuntime::open(AutosaveRuntimeOpenParams {
            workspace_dir: dir.path.clone(),
            project_key: "crash-demo".to_owned(),
            source_project_path: Some(target_project_path.clone()),
            session_id: "sess-crash".to_owned(),
            pid: 3003,
            config,
            now_unix_ms: 2_000_000,
            probe: &probe_alive,
        })
        .expect("open runtime");

        project.revision = ProjectRevision::new(1);
        runtime.mark_dirty(project.revision, 2_000_100);
        runtime.tick(&project, 2_001_200).expect("save base seq 1");

        project.tracks.get_mut(&first_track_id).expect("track").mute = true;
        project.revision = ProjectRevision::new(2);
        runtime.mark_dirty(project.revision, 2_002_000);
        runtime.tick(&project, 2_003_100).expect("save delta seq 2");
        expected_second_newest = project.clone();

        project.tracks.get_mut(&first_track_id).expect("track").solo = true;
        project.revision = ProjectRevision::new(3);
        runtime.mark_dirty(project.revision, 2_004_000);
        let outcome = runtime.tick(&project, 2_005_100).expect("save delta seq 3");
        newest_delta_file = match outcome {
            AutosaveTickOutcome::Saved { entry, .. } => {
                assert_eq!(entry.seq, 3);
                assert_eq!(entry.kind, SnapshotFrameKind::Delta);
                entry.file_name
            }
            other => panic!("expected Saved for seq 3, got {other:?}"),
        };
    }

    let lock_record = read_session_lease(&dir.path)
        .expect("read lock")
        .expect("lock file present");
    assert!(!lock_record.clean_shutdown);
    assert!(dir.path.join(SESSION_LOCK_FILE_NAME).exists());

    fs::write(
        dir.path.join(MANIFEST_FILE_NAME),
        b"{corrupt truncated manifest",
    )
    .expect("corrupt snapshot_manifest.json");

    let latest_delta_path = dir.path.join(&newest_delta_file);
    let mut delta_bytes = fs::read(&latest_delta_path).expect("read newest delta");
    let mid = delta_bytes.len() / 2;
    delta_bytes[mid] ^= 0xFF;
    fs::write(&latest_delta_path, &delta_bytes).expect("corrupt newest delta");

    let inspection = inspect_workspace_recovery(
        &dir.path,
        Some(&target_project_path),
        15_000,
        2_006_000,
        &probe_dead,
    )
    .expect("inspect crash workspace");

    assert!(inspection.needs_recovery);
    assert!(inspection.manifest_rebuilt);
    assert_eq!(inspection.latest_healthy_seq, Some(2));
    assert_eq!(inspection.skipped_corrupt_frames.len(), 1);
    assert_eq!(inspection.skipped_corrupt_frames[0].seq, 3);
    assert!(matches!(
        inspection.lease_status,
        LeaseStatus::UncleanCrash {
            reason: CrashDetectionReason::ProcessNotAlive,
            ..
        }
    ));

    let recovered =
        recover_workspace_after_crash(&dir.path, Some(&target_project_path), true, &registry)
            .expect("recover workspace with self-heal");

    assert!(recovered.healed.manifest_rebuilt);
    assert!(recovered.healed.manifest_persisted);
    assert!(recovered.healed.recovery.used_fallback);
    assert_eq!(recovered.healed.recovery.restored_seq, 2);
    assert_eq!(recovered.healed.recovery.base_seq, 1);
    assert_eq!(recovered.healed.recovery.replayed_deltas, 1);
    assert_eq!(recovered.healed.recovery.skipped_corrupt_frames.len(), 1);
    assert_eq!(
        recovered.healed.recovery.outcome.project,
        expected_second_newest
    );

    let reloaded = load_file(&target_project_path, &registry).expect("load committed project");
    assert_eq!(reloaded.project, expected_second_newest);

    let persisted_manifest =
        read_manifest_file(&dir.path.join(MANIFEST_FILE_NAME)).expect("rebuilt manifest valid");
    assert_eq!(persisted_manifest.entries.len(), 2);
    assert_eq!(persisted_manifest.active_base_seq, Some(1));
    assert_eq!(persisted_manifest.next_seq, 4);
}

#[test]
fn legacy_autosave_manifest_corruption_self_heals_from_disk_slots() {
    let dir = TempDirGuard::new("legacy_manifest_heal");
    let registry = build_registry();
    let policy = AutosavePolicy::default();

    let mut project = build_project("Legacy Slot Heal", 2);
    project.revision = ProjectRevision::new(10);
    write_autosave_slot(&dir.path, "legacy-key", None, &project, &policy, 10_000)
        .expect("write slot 1");

    project.revision = ProjectRevision::new(11);
    let expected_project = project.clone();
    write_autosave_slot(&dir.path, "legacy-key", None, &project, &policy, 20_000)
        .expect("write slot 2");

    project.revision = ProjectRevision::new(12);
    let slot3 = write_autosave_slot(&dir.path, "legacy-key", None, &project, &policy, 30_000)
        .expect("write slot 3");

    fs::write(dir.path.join("manifest.json"), b"not-valid-json{{{").expect("corrupt manifest");
    fs::write(dir.path.join(&slot3.relative_file_name), b"{truncated").expect("corrupt slot 3");

    let candidate = detect_recovery_candidate(&dir.path, &registry)
        .expect("detect with self-heal")
        .expect("healthy candidate found");
    assert_eq!(candidate.sequence, 2);
    assert_eq!(candidate.project_revision, ProjectRevision::new(11));
    assert_eq!(candidate.skipped_corrupt_slots, 1);

    let loaded = load_file(&candidate.slot_path, &registry).expect("load candidate");
    assert_eq!(loaded.project, expected_project);
}
