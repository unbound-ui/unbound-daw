use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use crate::bus::{Actor, Command, HistoryConfig, Transaction, TransactionBus};
use crate::id::{ClipId, NoteId, PatchNodeId, ProjectRevision, TrackId, TransactionId};
use crate::model::{
    GainDb, MAX_TRACK_COLOR_INDEX, MidiNote, MidiPitch, MidiVelocity, Pan, Project,
};
use crate::patch::{
    NodeKindId, NodeSpec, NonEmptyString, PatchGraph, PatchNode, PortDirection, PortKind, PortName,
    PortSpec, StaticNodeRegistry,
};
use crate::persistence::encode_json;
use crate::timebase::{BeatUnit, BpmMilli, Tick, TickDuration, TimeSignature, Timebase};

use super::checkpoint::discover_checkpoints;
use super::error::WalError;
use super::lease::inspect_lease;
use super::record::{
    TxCommitPayload, WAL_FRAME_HEADER_BYTES, WAL_FRAME_MAGIC, WalRecordFrame, WalRecordKind,
    WalRecordPayload, crc32c,
};
use super::replay::{inspect_wal_readonly, replay_wal};
use super::segment::{discover_segments, segment_path, total_segment_bytes};
use super::writer::{TxWalEngine, WalDirPolicy, WalWriterConfig};

static TEST_DIR_COUNTER: AtomicU64 = AtomicU64::new(1);

struct ScopedWalTestDir {
    path: PathBuf,
}

impl ScopedWalTestDir {
    fn new(label: &str) -> Self {
        let seq = TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let path = std::env::temp_dir().join(format!("unbound-daw-tx-wal-{label}-{pid}-{seq}"));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create test wal dir");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for ScopedWalTestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

struct DeterministicRng {
    state: u64,
}

impl DeterministicRng {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }

    fn next_usize(&mut self, bound: usize) -> usize {
        (self.next_u64() as usize) % bound
    }
}

fn non_empty(text: &str) -> NonEmptyString {
    NonEmptyString::new(text.to_owned()).expect("non-empty string")
}

fn test_timebase() -> Timebase {
    Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("time signature"),
    )
}

fn test_registry() -> StaticNodeRegistry {
    let mut reg = StaticNodeRegistry::new();
    reg.register(NodeSpec {
        kind: NodeKindId::new("audio.pass").expect("kind"),
        ports: vec![PortSpec {
            name: PortName::new("out").expect("port"),
            kind: PortKind::Audio,
            direction: PortDirection::Output,
        }],
        params: BTreeMap::new(),
    });
    reg
}

fn test_patch(node_id: PatchNodeId) -> PatchGraph {
    PatchGraph::new(PatchNode {
        id: node_id,
        kind: NodeKindId::new("audio.pass").expect("kind"),
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    })
}

fn build_large_64_track_project(
    registry: &StaticNodeRegistry,
) -> (Project, Vec<TrackId>, Vec<ClipId>, u64) {
    let base = Project::new(non_empty("WalLarge64TrackProject"), test_timebase());
    let mut bus = TransactionBus::new(
        base,
        HistoryConfig::new(16).expect("history config"),
        registry,
    )
    .expect("init bus");

    let mut next_id = 1_u64;
    let mut alloc = || {
        let id = next_id;
        next_id += 1;
        id
    };

    let mut track_ids = Vec::with_capacity(64);
    let mut clip_ids = Vec::with_capacity(64);
    let mut init_commands = Vec::with_capacity(192);

    for idx in 0..64_usize {
        let track_id = TrackId::new(alloc());
        let node_id = PatchNodeId::new(alloc());
        let clip_id = ClipId::new(alloc());
        let note_id = NoteId::new(alloc());
        track_ids.push(track_id);
        clip_ids.push(clip_id);

        init_commands.push(Command::AddTrack {
            track_id,
            name: non_empty(&format!("Track-{idx:02}")),
            gain_db: GainDb::new(-3.0).expect("gain"),
            pan: Pan::new(0.0).expect("pan"),
            patch: test_patch(node_id),
        });
        init_commands.push(Command::AddMidiClip {
            track_id,
            clip_id,
            name: non_empty(&format!("Clip-{idx:02}")),
            start: Tick::new(0),
            duration: TickDuration::new(3840).expect("duration"),
        });
        init_commands.push(Command::AddMidiNote {
            track_id,
            clip_id,
            note: MidiNote {
                id: note_id,
                pitch: MidiPitch::new(60 + (idx % 12) as u8).expect("pitch"),
                velocity: MidiVelocity::new(100).expect("velocity"),
                start_offset: Tick::new(0),
                duration: TickDuration::new(480).expect("note duration"),
                extra_fields: std::collections::BTreeMap::new(),
            },
        });
    }

    let init_tx = Transaction {
        id: TransactionId::new(alloc()),
        actor: Actor::Human,
        label: non_empty("seed-64-tracks"),
        commands: init_commands,
    };
    bus.dispatch(init_tx, registry).expect("seed 64 tracks");
    let project = (*bus.snapshot()).clone();
    (project, track_ids, clip_ids, next_id)
}

fn build_random_transaction(
    rng: &mut DeterministicRng,
    next_id: &mut u64,
    track_ids: &[TrackId],
    clip_ids: &[ClipId],
    step: usize,
) -> Transaction {
    let tx_id = TransactionId::new(*next_id);
    *next_id += 1;

    let track_idx = rng.next_usize(track_ids.len());
    let track_id = track_ids[track_idx];
    let clip_id = clip_ids[track_idx];

    let command = match rng.next_usize(4) {
        0 => {
            let gain_raw = -24.0 + (rng.next_usize(241) as f64) * 0.125;
            let pan_raw = -1.0 + (rng.next_usize(129) as f64) * 0.015625;
            Command::SetTrackParams {
                track_id,
                name: None,
                mute: Some(rng.next_usize(2) == 1),
                solo: Some(false),
                gain_db: Some(GainDb::new(gain_raw).expect("gain")),
                pan: Some(Pan::new(pan_raw).expect("pan")),
            }
        }
        1 => {
            let note_id = NoteId::new(*next_id);
            *next_id += 1;
            let pitch = MidiPitch::new(36 + (rng.next_usize(48) as u8)).expect("pitch");
            let velocity = MidiVelocity::new(20 + (rng.next_usize(100) as u8)).expect("vel");
            let offset = Tick::new((rng.next_usize(7) as u64) * 480);
            Command::AddMidiNote {
                track_id,
                clip_id,
                note: MidiNote {
                    id: note_id,
                    pitch,
                    velocity,
                    start_offset: offset,
                    duration: TickDuration::new(240).expect("dur"),
                    extra_fields: std::collections::BTreeMap::new(),
                },
            }
        }
        2 => Command::SetTrackColor {
            track_id,
            color_index: (rng.next_usize(usize::from(MAX_TRACK_COLOR_INDEX) + 1)) as u8,
        },
        _ => Command::RenameProject {
            name: non_empty(&format!("SessionRev-{step}")),
        },
    };

    Transaction {
        id: tx_id,
        actor: if step.is_multiple_of(2) {
            Actor::Human
        } else {
            Actor::Agent
        },
        label: non_empty(&format!("tx-{step}")),
        commands: vec![command],
    }
}

fn test_config(
    wal_dir: PathBuf,
    segment_max_bytes: u64,
    group_commit_max_delay_ms: u64,
    checkpoint_every_txs: u32,
    max_wal_total_bytes: u64,
) -> WalWriterConfig {
    WalWriterConfig {
        wal_dir,
        segment_max_bytes,
        group_commit_max_delay_ms,
        checkpoint_every_txs,
        max_wal_total_bytes,
        dir_policy: WalDirPolicy::AllowTempDirForTests,
    }
}

#[test]
fn crc32c_matches_castagnoli_standard_vector_and_frame_roundtrip() {
    assert_eq!(crc32c(b"123456789"), 0xE306_9283);

    let tx = Transaction {
        id: TransactionId::new(42),
        actor: Actor::Human,
        label: non_empty("rename"),
        commands: vec![Command::RenameProject {
            name: non_empty("Alpha"),
        }],
    };
    let payload = WalRecordPayload::TxCommit(TxCommitPayload {
        revision: ProjectRevision::new(7),
        transaction: tx,
    });
    let frame = WalRecordFrame::from_payload(1, 0, 0, &payload).expect("build frame");
    assert_eq!(frame.magic, WAL_FRAME_MAGIC);
    assert_eq!(frame.record_kind, WalRecordKind::TxCommit);

    let encoded = frame.encode();
    assert_eq!(encoded.len(), WAL_FRAME_HEADER_BYTES + frame.payload.len());

    let (decoded, consumed) = WalRecordFrame::decode_at(&encoded, 0).expect("decode frame");
    assert_eq!(consumed, encoded.len());
    assert_eq!(decoded, frame);
    assert_eq!(decoded.decode_payload().expect("decode payload"), payload);

    let mut flipped = encoded;
    let last = flipped.len() - 1;
    flipped[last] ^= 0x01;
    let err = WalRecordFrame::decode_at(&flipped, 0).expect_err("bit flip must fail crc");
    assert!(matches!(
        err,
        WalError::FrameChecksumMismatch { lsn: 1, .. }
    ));
}

#[test]
fn persistent_policy_explicitly_rejects_system_temp_dir() {
    let temp_target = std::env::temp_dir().join("unbound-daw-rejected-temp-wal");
    let cfg =
        WalWriterConfig::persistent(temp_target.clone(), 1024 * 1024, 10, 100, 8 * 1024 * 1024);
    let err = cfg
        .validate()
        .expect_err("persistent policy must reject temp_dir");
    assert!(matches!(err, WalError::TempDirNotAllowed { path } if path == temp_target));
}

#[test]
fn lease_prevents_concurrent_writers_and_clean_shutdown_releases_lease() {
    let dir = ScopedWalTestDir::new("lease");
    let cfg = test_config(
        dir.path().to_path_buf(),
        1024 * 1024,
        0,
        100,
        8 * 1024 * 1024,
    );

    let mut engine = TxWalEngine::open(cfg.clone()).expect("open primary engine");
    let conflict = TxWalEngine::open(cfg.clone())
        .err()
        .expect("second open must conflict");
    assert!(matches!(conflict, WalError::LeaseConflict { .. }));

    let tx = Transaction {
        id: TransactionId::new(1),
        actor: Actor::Human,
        label: non_empty("rename"),
        commands: vec![Command::RenameProject {
            name: non_empty("CleanProject"),
        }],
    };
    engine
        .append_transaction(&tx, ProjectRevision::new(1))
        .expect("append tx");
    let shutdown_receipt = engine.clean_shutdown().expect("clean shutdown");
    assert!(shutdown_receipt.synced);
    assert!(inspect_lease(dir.path()).expect("inspect lease").is_none());

    let registry = test_registry();
    let base = Project::new(non_empty("Initial"), test_timebase());
    let replayed = replay_wal(dir.path(), &base, &registry).expect("replay after clean shutdown");
    assert!(replayed.report.clean_shutdown_detected);
    assert!(!replayed.report.lease_conflict);
    assert_eq!(replayed.report.replayed_tx_count, 1);
    assert_eq!(replayed.project.name.as_str(), "CleanProject");

    let reopened = TxWalEngine::open(cfg).expect("reopen after clean shutdown");
    reopened.clean_shutdown().expect("second clean shutdown");
}

#[test]
fn rpo_zero_64_track_1000_transactions_crash_replay_byte_identical() {
    let dir = ScopedWalTestDir::new("rpo-zero-64t-1000tx");
    let registry = test_registry();
    let (base_project, track_ids, clip_ids, mut next_id) = build_large_64_track_project(&registry);

    let mut bus = TransactionBus::new(
        base_project.clone(),
        HistoryConfig::new(32).expect("history config"),
        &registry,
    )
    .expect("init bus");

    let cfg = test_config(
        dir.path().to_path_buf(),
        256 * 1024,
        25,
        2000,
        32 * 1024 * 1024,
    );
    let mut wal = TxWalEngine::open(cfg).expect("open wal");
    let mut rng = DeterministicRng::new(0x5250_4F30_0000_1000);
    let mut last_lsn = 0_u64;

    for step in 0..1000_usize {
        let tx = build_random_transaction(&mut rng, &mut next_id, &track_ids, &clip_ids, step);
        let outcome = bus.dispatch(tx.clone(), &registry).expect("dispatch tx");
        let receipt = wal
            .append_transaction(&tx, outcome.revision)
            .expect("append tx to wal");
        last_lsn = receipt.lsn;
    }

    assert_eq!(last_lsn, 1000);
    let expected_project = (*bus.snapshot()).clone();
    wal.simulate_crash();

    let replayed = replay_wal(dir.path(), &base_project, &registry).expect("replay after crash");
    assert_eq!(replayed.report.base_revision, base_project.revision);
    assert_eq!(replayed.report.replayed_lsn_range, Some((1, 1000)));
    assert_eq!(replayed.report.replayed_tx_count, 1000);
    assert_eq!(replayed.report.truncated_tail_bytes, 0);
    assert_eq!(replayed.report.corrupt_tail_lsn, None);
    assert!(!replayed.report.clean_shutdown_detected);
    assert!(replayed.report.lease_conflict);
    assert_eq!(replayed.last_valid_lsn, 1000);

    let expected_bytes = encode_json(&expected_project).expect("encode expected");
    let recovered_bytes = encode_json(&replayed.project).expect("encode recovered");
    assert_eq!(recovered_bytes, expected_bytes);
    assert_eq!(replayed.project, expected_project);
}

#[test]
fn append_transaction_p99_latency_under_half_millisecond_without_project_clone() {
    let dir = ScopedWalTestDir::new("latency-p99");
    let registry = test_registry();
    let (_base_project, track_ids, clip_ids, mut next_id) = build_large_64_track_project(&registry);

    let cfg = test_config(
        dir.path().to_path_buf(),
        4 * 1024 * 1024,
        1000,
        10_000,
        64 * 1024 * 1024,
    );
    let mut wal = TxWalEngine::open(cfg).expect("open wal");
    let mut rng = DeterministicRng::new(0x004C_4154_454E_4359);

    let warmup_tx = build_random_transaction(&mut rng, &mut next_id, &track_ids, &clip_ids, 0);
    wal.append_transaction(&warmup_tx, ProjectRevision::new(2))
        .expect("warmup append");

    let sample_count = 500_usize;
    let mut latencies_us = Vec::with_capacity(sample_count);

    for step in 1..=sample_count {
        let tx = build_random_transaction(&mut rng, &mut next_id, &track_ids, &clip_ids, step);
        let rev = ProjectRevision::new(2 + step as u64);
        let start = Instant::now();
        let receipt = wal.append_transaction(&tx, rev).expect("append tx");
        let elapsed_us = start.elapsed().as_micros();
        assert_eq!(receipt.lsn, (step + 1) as u64);
        latencies_us.push(elapsed_us);
    }

    latencies_us.sort_unstable();
    let p99_index = ((sample_count * 99) / 100).min(sample_count - 1);
    let p99_us = latencies_us[p99_index];
    assert!(
        p99_us <= 500,
        "expected WAL append P99 <= 500us (0.5ms), observed {p99_us}us"
    );

    wal.clean_shutdown().expect("clean shutdown");
}

#[test]
fn corrupt_tail_self_healing_across_220_deterministic_fault_cases() {
    let registry = test_registry();
    let base_project = Project::new(non_empty("FaultBase"), test_timebase());

    let mut bus = TransactionBus::new(
        base_project.clone(),
        HistoryConfig::new(16).expect("history config"),
        &registry,
    )
    .expect("init bus");

    let mut healthy_txs = Vec::new();
    for step in 1..=6_u64 {
        let tx = Transaction {
            id: TransactionId::new(step),
            actor: Actor::Human,
            label: non_empty(&format!("healthy-{step}")),
            commands: vec![Command::RenameProject {
                name: non_empty(&format!("HealthyState-{step}")),
            }],
        };
        let outcome = bus
            .dispatch(tx.clone(), &registry)
            .expect("dispatch healthy");
        healthy_txs.push((tx, outcome.revision));
    }
    let expected_healthy_project = (*bus.snapshot()).clone();
    let expected_healthy_json = encode_json(&expected_healthy_project).expect("encode healthy");

    let extra_tx = Transaction {
        id: TransactionId::new(999),
        actor: Actor::Agent,
        label: non_empty("tail-doomed"),
        commands: vec![Command::RenameProject {
            name: non_empty("DoomedTailState"),
        }],
    };
    let extra_rev = ProjectRevision::new(7);

    let total_cases = 220_usize;
    let mut rng = DeterministicRng::new(0x00FA_0177_2026_0220);

    for case_idx in 0..total_cases {
        let dir = ScopedWalTestDir::new(&format!("fault-{case_idx}"));
        let seg_max = if case_idx % 11 == 0 { 512 } else { 64 * 1024 };
        let cfg = test_config(dir.path().to_path_buf(), seg_max, 0, 1000, 1024 * 1024);

        let mut wal = TxWalEngine::open(cfg).expect("open wal");
        for (tx, rev) in &healthy_txs {
            wal.append_transaction(tx, *rev).expect("append healthy");
        }
        let healthy_seg_seq = wal.active_segment_seq();
        let healthy_seg_path = segment_path(dir.path(), healthy_seg_seq);
        let healthy_len = fs::metadata(&healthy_seg_path)
            .expect("healthy metadata")
            .len() as usize;

        wal.append_transaction(&extra_tx, extra_rev)
            .expect("append doomed tail");
        let tail_seg_seq = wal.active_segment_seq();
        let tail_seg_path = segment_path(dir.path(), tail_seg_seq);
        wal.simulate_crash();

        let mut tail_bytes = fs::read(&tail_seg_path).expect("read tail segment");
        let tail_frame_start = if tail_seg_seq == healthy_seg_seq {
            healthy_len
        } else {
            0
        };
        let tail_frame_len = tail_bytes.len().saturating_sub(tail_frame_start);
        assert!(tail_frame_len > WAL_FRAME_HEADER_BYTES);

        match case_idx % 5 {
            0 => {
                let cut = 1 + (case_idx % (WAL_FRAME_HEADER_BYTES - 1));
                tail_bytes.truncate(tail_frame_start + cut);
            }
            1 => {
                let payload_bytes = tail_frame_len - WAL_FRAME_HEADER_BYTES;
                let cut = WAL_FRAME_HEADER_BYTES + (case_idx % payload_bytes.max(1));
                tail_bytes.truncate(tail_frame_start + cut);
            }
            2 => {
                let flip_offset = tail_frame_start + (case_idx % tail_frame_len);
                tail_bytes[flip_offset] ^= 0x5A;
            }
            3 => {
                let magic_offset = tail_frame_start + (case_idx % 4);
                tail_bytes[magic_offset] ^= 0xFF;
            }
            _ => {
                tail_bytes.truncate(tail_frame_start);
                let garbage_len = 1 + rng.next_usize(48);
                for _ in 0..garbage_len {
                    tail_bytes.push((rng.next_u64() & 0xFF) as u8);
                }
                if tail_bytes.len() >= tail_frame_start + 4
                    && tail_bytes[tail_frame_start..tail_frame_start + 4] == WAL_FRAME_MAGIC
                {
                    tail_bytes[tail_frame_start] ^= 0xAA;
                }
            }
        }

        let mut file = OpenOptions::new()
            .write(true)
            .truncate(true)
            .open(&tail_seg_path)
            .expect("rewrite corrupted tail");
        file.write_all(&tail_bytes).expect("write corrupt bytes");
        file.sync_all().expect("sync corrupt tail");
        drop(file);

        let replayed = replay_wal(dir.path(), &base_project, &registry)
            .expect("replay must self-heal corrupt tail");
        assert_eq!(replayed.report.replayed_tx_count, 6);
        assert_eq!(replayed.report.replayed_lsn_range, Some((1, 6)));
        assert!(replayed.report.truncated_tail_bytes > 0);
        assert!(replayed.report.corrupt_tail_lsn.is_some());
        assert!(!replayed.report.clean_shutdown_detected);

        let recovered_json = encode_json(&replayed.project).expect("encode recovered");
        assert_eq!(recovered_json, expected_healthy_json);

        let verify_healed =
            inspect_wal_readonly(dir.path(), &base_project, &registry).expect("inspect healed wal");
        assert_eq!(verify_healed.report.truncated_tail_bytes, 0);
        assert_eq!(verify_healed.report.replayed_tx_count, 6);
    }
}

#[test]
fn auto_checkpoint_compaction_reclaims_old_segments_within_budget_and_recovers() {
    let dir = ScopedWalTestDir::new("checkpoint-reclaim");
    let registry = test_registry();
    let base_project = Project::new(non_empty("CheckpointBase"), test_timebase());

    let mut bus = TransactionBus::new(
        base_project.clone(),
        HistoryConfig::new(16).expect("history config"),
        &registry,
    )
    .expect("init bus");

    let max_wal_total_bytes = 16 * 1024_u64;
    let cfg = test_config(dir.path().to_path_buf(), 1024, 0, 15, max_wal_total_bytes);
    let mut wal = TxWalEngine::open(cfg).expect("open wal");

    let mut compaction_count = 0_usize;
    let mut total_reclaimed_segments = 0_usize;

    for step in 1..=120_u64 {
        let tx = Transaction {
            id: TransactionId::new(step),
            actor: Actor::Human,
            label: non_empty(&format!("cp-tx-{step}")),
            commands: vec![Command::RenameProject {
                name: non_empty(&format!("CompactedProject-{step}")),
            }],
        };
        let outcome = bus.dispatch(tx.clone(), &registry).expect("dispatch");
        let receipt = wal
            .append_transaction(&tx, outcome.revision)
            .expect("append tx");

        if receipt.checkpoint_recommended {
            let current = bus.snapshot();
            let report = wal
                .maybe_auto_checkpoint(&current)
                .expect("auto checkpoint")
                .expect("checkpoint should trigger");
            compaction_count += 1;
            total_reclaimed_segments += report.reclaimed_segments;

            assert!(report.reclaimed_segments >= 1);
            assert!(report.remaining_wal_bytes <= max_wal_total_bytes);

            let live_segments = discover_segments(dir.path()).expect("discover segments");
            assert_eq!(live_segments.len(), 1);
            let live_checkpoints = discover_checkpoints(dir.path()).expect("discover checkpoints");
            assert_eq!(live_checkpoints.len(), 1);
            assert!(total_segment_bytes(dir.path()).expect("total bytes") <= max_wal_total_bytes);
        }
    }

    assert!(compaction_count >= 6);
    assert!(total_reclaimed_segments >= 6);

    let expected_final = (*bus.snapshot()).clone();
    wal.simulate_crash();

    let recovered =
        replay_wal(dir.path(), &base_project, &registry).expect("replay from checkpoint + tail");
    assert!(!recovered.report.clean_shutdown_detected);
    assert!(recovered.report.lease_conflict);
    assert_eq!(recovered.report.truncated_tail_bytes, 0);
    assert!(recovered.latest_checkpoint_seq >= 6);

    let expected_json = encode_json(&expected_final).expect("encode expected");
    let recovered_json = encode_json(&recovered.project).expect("encode recovered");
    assert_eq!(recovered_json, expected_json);
    assert_eq!(recovered.project, expected_final);

    let (reopened, prior_lease) = TxWalEngine::open_recovering_stale_lease(test_config(
        dir.path().to_path_buf(),
        1024,
        0,
        15,
        max_wal_total_bytes,
    ))
    .expect("take over stale lease");
    assert!(prior_lease.is_some());
    reopened.clean_shutdown().expect("clean shutdown");
}
