use super::*;

fn sample_journal() -> CrashRecoveryJournal {
    let cfg = JournalConfig::default_safe("session-arch-w630".to_string());
    assert!(cfg.is_ok());
    let cfg = match cfg {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return CrashRecoveryJournal {
                config: JournalConfig {
                    session_id: String::new(),
                    max_records_per_tx: 1,
                    max_payload_bytes: 1,
                    fsync_every_records: 1,
                    checkpoint_interval: 1,
                    strict_hash_chain: true,
                },
                next_seq: 1,
                next_tx_id: 1,
                next_checkpoint_id: 1,
                chain_head_hash: FNV_OFFSET_BASIS,
                entries: BTreeMap::new(),
                transactions: BTreeMap::new(),
                checkpoints: BTreeMap::new(),
                fsync_pending_count: 0,
                total_fsync_count: 0,
                materialized_state: BTreeMap::new(),
                compacted_before_seq: 0,
            };
        }
    };
    match CrashRecoveryJournal::new(cfg) {
        Ok(j) => j,
        Err(e) => {
            assert!(false, "{e}");
            loop {}
        }
    }
}

#[test]
fn config_validation_rejects_empty_and_zero_limits() {
    assert_eq!(
        JournalConfig::default_safe("   ".to_string()),
        Err(JournalError::EmptyIdentifier("session_id".to_string()))
    );
    assert!(matches!(
        JournalConfig::new("s1".to_string(), 0, 1024, 4, 16, true),
        Err(JournalError::InvalidLimit(_))
    ));
    assert!(matches!(
        JournalConfig::new("s1".to_string(), 8, 0, 4, 16, true),
        Err(JournalError::InvalidLimit(_))
    ));
    assert!(matches!(
        JournalConfig::new("s1".to_string(), 8, 1024, 0, 16, true),
        Err(JournalError::InvalidLimit(_))
    ));
    assert!(matches!(
        JournalConfig::new("s1".to_string(), 8, 1024, 4, 0, true),
        Err(JournalError::InvalidLimit(_))
    ));
}

#[test]
fn atomic_commit_and_integrity_verification_succeed() {
    let mut journal = sample_journal();
    let tx1 = journal.begin_tx();
    let s1 = journal.append_op(
        tx1,
        1_000,
        JournalOpKind::TrackUpsert,
        "track/1".to_string(),
        b"vocal".to_vec(),
    );
    assert_eq!(s1, Ok(1));
    let s2 = journal.append_op(
        tx1,
        1_010,
        JournalOpKind::ClipInsert,
        "clip/10".to_string(),
        b"verse".to_vec(),
    );
    assert_eq!(s2, Ok(2));
    assert!(journal.prepare_tx(tx1).is_ok());
    let cseq = journal.commit_tx(tx1, 1_020);
    assert_eq!(cseq, Ok(3));
    assert_eq!(journal.committed_tx_count(), 1);
    assert!(journal.pending_tx_ids().is_empty());
    assert!(journal.verify_integrity().is_ok());

    let replayed = journal.replay_incremental(None);
    assert!(replayed.is_ok());
    if let Ok((state, report)) = replayed {
        assert_eq!(report.status, ReplayStatus::Clean);
        assert_eq!(report.replayed_tx_ids, vec![tx1]);
        assert!(report.rolled_back_tx_ids.is_empty());
        assert_eq!(report.applied_entries, 2);
        assert_eq!(state.get("track/1"), Some(&b"vocal".to_vec()));
        assert_eq!(state.get("clip/10"), Some(&b"verse".to_vec()));
    }
}

#[test]
fn abort_tx_rolls_back_and_reports_recovered() {
    let mut journal = sample_journal();
    let tx1 = journal.begin_tx();
    assert!(
        journal
            .append_op(
                tx1,
                100,
                JournalOpKind::TrackUpsert,
                "track/1".to_string(),
                b"kick".to_vec(),
            )
            .is_ok()
    );
    assert!(journal.commit_tx(tx1, 110).is_ok());

    let tx2 = journal.begin_tx();
    assert!(
        journal
            .append_op(
                tx2,
                120,
                JournalOpKind::TrackUpsert,
                "track/2".to_string(),
                b"snare".to_vec(),
            )
            .is_ok()
    );
    assert!(journal.abort_tx(tx2, 130).is_ok());
    assert_eq!(journal.aborted_tx_count(), 1);

    let replayed = journal.replay_incremental(None);
    assert!(replayed.is_ok());
    if let Ok((state, report)) = replayed {
        assert_eq!(report.status, ReplayStatus::Recovered);
        assert_eq!(report.replayed_tx_ids, vec![tx1]);
        assert_eq!(report.rolled_back_tx_ids, vec![tx2]);
        assert!(state.contains_key("track/1"));
        assert!(!state.contains_key("track/2"));
    }
}

#[test]
fn uncommitted_tail_is_truncated_on_crash_replay() {
    let mut journal = sample_journal();
    let tx1 = journal.begin_tx();
    assert!(
        journal
            .append_op(
                tx1,
                200,
                JournalOpKind::MixerParamSet,
                "mixer/1/gain".to_string(),
                b"-3.0".to_vec(),
            )
            .is_ok()
    );
    assert!(journal.commit_tx(tx1, 210).is_ok());

    let tx2 = journal.begin_tx();
    assert!(
        journal
            .append_op(
                tx2,
                220,
                JournalOpKind::MixerParamSet,
                "mixer/1/gain".to_string(),
                b"+6.0".to_vec(),
            )
            .is_ok()
    );

    let replayed = journal.replay_incremental(None);
    assert!(replayed.is_ok());
    if let Ok((state, report)) = replayed {
        assert_eq!(report.status, ReplayStatus::TruncatedTail);
        assert_eq!(report.replayed_tx_ids, vec![tx1]);
        assert_eq!(report.rolled_back_tx_ids, vec![tx2]);
        assert_eq!(report.truncated_tail_count, 1);
        assert_eq!(state.get("mixer/1/gain"), Some(&b"-3.0".to_vec()));
    }
}

#[test]
fn incremental_replay_from_checkpoint_and_compaction() {
    let mut journal = sample_journal();
    let tx1 = journal.begin_tx();
    assert!(
        journal
            .append_op(
                tx1,
                300,
                JournalOpKind::TrackUpsert,
                "track/1".to_string(),
                b"bass".to_vec(),
            )
            .is_ok()
    );
    assert!(journal.commit_tx(tx1, 310).is_ok());

    let cp = journal.create_checkpoint(320);
    assert!(cp.is_ok());
    let cp_seq = match cp {
        Ok(r) => r.through_seq,
        Err(_) => 0,
    };
    let snap = journal.snapshot();

    let tx2 = journal.begin_tx();
    assert!(
        journal
            .append_op(
                tx2,
                330,
                JournalOpKind::TrackUpsert,
                "track/2".to_string(),
                b"synth".to_vec(),
            )
            .is_ok()
    );
    assert!(
        journal
            .append_op(
                tx2,
                340,
                JournalOpKind::TrackRemove,
                "track/1".to_string(),
                Vec::new(),
            )
            .is_ok()
    );
    assert!(journal.commit_tx(tx2, 350).is_ok());

    let removed = journal.compact_before_checkpoint(cp_seq);
    assert!(removed.is_ok());
    assert!(journal.verify_integrity().is_ok());

    let replayed = journal.replay_incremental(Some(&snap));
    assert!(replayed.is_ok());
    if let Ok((state, report)) = replayed {
        assert_eq!(report.status, ReplayStatus::Clean);
        assert_eq!(report.base_checkpoint_seq, cp_seq);
        assert_eq!(report.replayed_tx_ids, vec![tx2]);
        assert!(!state.contains_key("track/1"));
        assert_eq!(state.get("track/2"), Some(&b"synth".to_vec()));
    }
}

#[test]
fn tampered_payload_and_broken_hash_chain_detected() {
    let mut journal = sample_journal();
    let tx1 = journal.begin_tx();
    let s1 = journal.append_op(
        tx1,
        400,
        JournalOpKind::ProjectMetadataSet,
        "meta/title".to_string(),
        b"song-a".to_vec(),
    );
    assert_eq!(s1, Ok(1));
    assert!(journal.commit_tx(tx1, 410).is_ok());

    if let Some(entry) = journal.entries.get_mut(&1) {
        entry.payload = b"song-z".to_vec();
    }
    assert!(matches!(
        journal.verify_integrity(),
        Err(JournalError::ChecksumMismatch { seq: 1, .. })
    ));

    let replayed = journal.replay_incremental(None);
    assert!(replayed.is_ok());
    if let Ok((_state, report)) = replayed {
        assert_eq!(report.status, ReplayStatus::Corrupted);
        assert!(!report.anomalies.is_empty());
    }
}

#[test]
fn hash_chain_break_detected_when_prev_hash_modified() {
    let mut journal = sample_journal();
    let tx1 = journal.begin_tx();
    assert!(
        journal
            .append_op(
                tx1,
                500,
                JournalOpKind::MarkerSet,
                "marker/1".to_string(),
                b"intro".to_vec(),
            )
            .is_ok()
    );
    assert!(journal.commit_tx(tx1, 510).is_ok());

    if let Some(entry) = journal.entries.get_mut(&2) {
        entry.prev_hash = entry.prev_hash.wrapping_add(1);
        entry.entry_hash = compute_entry_hash(
            entry.seq,
            entry.tx_id,
            entry.timestamp_ms,
            entry.op_kind,
            &entry.target_key,
            entry.prev_hash,
            entry.payload_checksum,
        );
    }
    assert!(matches!(
        journal.verify_integrity(),
        Err(JournalError::HashChainBroken { seq: 2, .. })
    ));
}

#[test]
fn frame_encode_decode_roundtrip_and_truncation() {
    let mut journal = sample_journal();
    let tx1 = journal.begin_tx();
    assert!(
        journal
            .append_op(
                tx1,
                600,
                JournalOpKind::AutomationPointSet,
                "auto/vol/1".to_string(),
                b"0.75".to_vec(),
            )
            .is_ok()
    );
    let entry = match journal.entry(1) {
        Some(e) => e.clone(),
        None => {
            assert!(false, "未找到预期记录");
            return;
        }
    };
    let encoded = encode_entry_frame(&entry);
    let decoded = decode_entry_frame(&encoded);
    assert_eq!(decoded, Ok(entry));

    let truncated = &encoded[..encoded.len() - 4];
    assert!(matches!(
        decode_entry_frame(truncated),
        Err(JournalError::TruncatedFrame { .. })
    ));
    let mut corrupted = encoded.clone();
    if let Some(last) = corrupted.last_mut() {
        *last ^= 0x55;
    }
    assert!(matches!(
        decode_entry_frame(&corrupted),
        Err(JournalError::ChecksumMismatch { .. })
    ));
}

#[test]
fn record_limit_and_payload_limit_enforced() {
    let cfg = JournalConfig::new("limit-test".to_string(), 1, 4, 2, 10, true);
    assert!(cfg.is_ok());
    let mut journal = match cfg.and_then(CrashRecoveryJournal::new) {
        Ok(j) => j,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let tx1 = journal.begin_tx();
    assert!(matches!(
        journal.append_op(
            tx1,
            10,
            JournalOpKind::TrackUpsert,
            "t1".to_string(),
            b"12345".to_vec(),
        ),
        Err(JournalError::PayloadTooLarge { size: 5, max: 4 })
    ));
    assert!(
        journal
            .append_op(
                tx1,
                11,
                JournalOpKind::TrackUpsert,
                "t1".to_string(),
                b"ok".to_vec(),
            )
            .is_ok()
    );
    assert!(matches!(
        journal.append_op(
            tx1,
            12,
            JournalOpKind::TrackUpsert,
            "t2".to_string(),
            b"no".to_vec(),
        ),
        Err(JournalError::RecordLimitExceeded { max: 1 })
    ));
}
