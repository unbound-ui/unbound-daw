use super::*;

fn default_cfg() -> WalRecoveryConfig {
    WalRecoveryConfig::default()
}

fn empty_state() -> BTreeMap<String, Vec<u8>> {
    BTreeMap::new()
}

#[test]
fn crc32_ieee_matches_standard_vector() {
    assert_eq!(crc32_ieee(b"123456789"), 0xCBF4_3926);
    assert_eq!(crc32_ieee(b""), 0x0000_0000);
}

#[test]
fn encode_and_decode_frame_roundtrip() {
    let cfg = default_cfg();
    let payload = match encode_tx_write_payload("track/0/gain", b"-3.5dB") {
        Ok(data) => data,
        Err(err) => {
            assert!(false, "编码写入载荷失败：{err}");
            return;
        }
    };
    let frame = WalFrame {
        lsn: 42,
        tx_id: 7,
        kind: WalFrameKind::TxWrite,
        flags: 0,
        payload,
    };
    let encoded = match encode_frame(&frame, &cfg) {
        Ok(data) => data,
        Err(err) => {
            assert!(false, "编码日志帧失败：{err}");
            return;
        }
    };
    let (decoded, consumed) = match decode_frame(&encoded, 0, &cfg) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "解码日志帧失败：{err}");
            return;
        }
    };
    assert_eq!(consumed, encoded.len());
    assert_eq!(decoded, frame);
    let (k, v) = match decode_tx_write_payload(&decoded.payload) {
        Ok(pair) => pair,
        Err(err) => {
            assert!(false, "解码写入载荷失败：{err}");
            return;
        }
    };
    assert_eq!(k, "track/0/gain");
    assert_eq!(v, b"-3.5dB");
}

#[test]
fn decode_frame_detects_header_and_payload_crc_errors() {
    let cfg = default_cfg();
    let frame = WalFrame {
        lsn: 1,
        tx_id: 1,
        kind: WalFrameKind::TxWrite,
        flags: 0,
        payload: match encode_tx_write_payload("tempo", b"120") {
            Ok(data) => data,
            Err(err) => {
                assert!(false, "构造载荷失败：{err}");
                return;
            }
        },
    };
    let mut bad_header = match encode_frame(&frame, &cfg) {
        Ok(data) => data,
        Err(err) => {
            assert!(false, "编码帧失败：{err}");
            return;
        }
    };
    bad_header[10] ^= 0xFF;
    assert!(matches!(
        decode_frame(&bad_header, 0, &cfg),
        Err(WalRecoveryError::HeaderCrcMismatch { .. })
    ));

    let mut bad_payload = match encode_frame(&frame, &cfg) {
        Ok(data) => data,
        Err(err) => {
            assert!(false, "编码帧失败：{err}");
            return;
        }
    };
    let last_idx = bad_payload.len() - 1;
    bad_payload[last_idx] ^= 0x01;
    assert!(matches!(
        decode_frame(&bad_payload, 0, &cfg),
        Err(WalRecoveryError::PayloadCrcMismatch { lsn: 1, .. })
    ));
}

#[test]
fn recover_wal_commits_complete_tx_and_rolls_back_incomplete_and_aborted_tx() {
    let cfg = default_cfg();
    let mut writer = match WalJournalWriter::new(empty_state(), cfg.clone()) {
        Ok(w) => w,
        Err(err) => {
            assert!(false, "创建写入器失败：{err}");
            return;
        }
    };

    let tx1 = match writer.begin_tx() {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "开启 tx1 失败：{err}");
            return;
        }
    };
    assert!(writer.write_kv(tx1, "project/title", b"SongA").is_ok());
    assert!(writer.write_kv(tx1, "project/bpm", b"128").is_ok());
    assert!(writer.commit_tx(tx1, 1000).is_ok());

    let tx2 = match writer.begin_tx() {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "开启 tx2 失败：{err}");
            return;
        }
    };
    assert!(writer.write_kv(tx2, "project/bpm", b"140").is_ok());
    assert!(writer.abort_tx(tx2).is_ok());

    let tx3 = match writer.begin_tx() {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "开启 tx3 失败：{err}");
            return;
        }
    };
    assert!(writer.write_kv(tx3, "project/title", b"Crashed").is_ok());

    let outcome = match recover_wal(
        writer.as_bytes(),
        &empty_state(),
        RecoveryPolicy::LatestConsistent,
        &cfg,
    ) {
        Ok(out) => out,
        Err(err) => {
            assert!(false, "恢复失败：{err}");
            return;
        }
    };

    assert_eq!(
        outcome.state.get("project/title").map(Vec::as_slice),
        Some(b"SongA".as_slice())
    );
    assert_eq!(
        outcome.state.get("project/bpm").map(Vec::as_slice),
        Some(b"128".as_slice())
    );
    assert!(outcome.committed_txs.contains(&tx1));
    assert!(outcome.rolled_back_txs.contains(&tx2));
    assert!(outcome.rolled_back_txs.contains(&tx3));
    assert_eq!(outcome.applied_ops, 2);
    assert!(outcome.integrity_verified);
}

#[test]
fn scan_and_recover_truncate_partial_tail_frame_on_power_loss() {
    let cfg = default_cfg();
    let mut writer = match WalJournalWriter::new(empty_state(), cfg.clone()) {
        Ok(w) => w,
        Err(err) => {
            assert!(false, "创建写入器失败：{err}");
            return;
        }
    };
    let tx1 = match writer.begin_tx() {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "开启事务失败：{err}");
            return;
        }
    };
    assert!(writer.write_kv(tx1, "clip/1", b"audio_ref").is_ok());
    assert!(writer.commit_tx(tx1, 2000).is_ok());

    let mut torn_stream = writer.as_bytes().to_vec();
    let good_len = torn_stream.len();
    torn_stream.extend_from_slice(b"UDAW\x01\x00\x02\x00partial");

    let outcome = match recover_wal(
        &torn_stream,
        &empty_state(),
        RecoveryPolicy::LatestConsistent,
        &cfg,
    ) {
        Ok(out) => out,
        Err(err) => {
            assert!(false, "断电半写帧恢复失败：{err}");
            return;
        }
    };

    assert_eq!(outcome.valid_byte_end, good_len);
    assert_eq!(outcome.discarded_tail_bytes, torn_stream.len() - good_len);
    assert!(matches!(
        outcome.stop_reason,
        ScanStopReason::PartialTailFrame { .. }
    ));
    assert_eq!(
        outcome.state.get("clip/1").map(Vec::as_slice),
        Some(b"audio_ref".as_slice())
    );

    let mut strict_cfg = cfg;
    strict_cfg.allow_tail_partial_frame = false;
    assert!(matches!(
        scan_wal_stream(&torn_stream, &strict_cfg),
        Err(WalRecoveryError::TruncatedFrame { .. })
    ));
}

#[test]
fn recovery_policies_select_expected_lsn_and_checkpoint_integrity() {
    let cfg = default_cfg();
    let mut writer = match WalJournalWriter::new(empty_state(), cfg.clone()) {
        Ok(w) => w,
        Err(err) => {
            assert!(false, "创建写入器失败：{err}");
            return;
        }
    };

    let tx1 = match writer.begin_tx() {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "开启 tx1 失败：{err}");
            return;
        }
    };
    assert!(writer.write_kv(tx1, "k1", b"v1").is_ok());
    let tx1_commit_lsn = match writer.commit_tx(tx1, 1000) {
        Ok(lsn) => lsn,
        Err(err) => {
            assert!(false, "提交 tx1 失败：{err}");
            return;
        }
    };
    let cp1 = match writer.record_checkpoint(1500) {
        Ok(meta) => meta,
        Err(err) => {
            assert!(false, "记录检查点失败：{err}");
            return;
        }
    };

    let tx2 = match writer.begin_tx() {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "开启 tx2 失败：{err}");
            return;
        }
    };
    assert!(writer.write_kv(tx2, "k2", b"v2").is_ok());
    assert!(writer.commit_tx(tx2, 3000).is_ok());

    let cp_outcome = match recover_wal(
        writer.as_bytes(),
        &empty_state(),
        RecoveryPolicy::LatestCheckpointOnly,
        &cfg,
    ) {
        Ok(out) => out,
        Err(err) => {
            assert!(false, "检查点恢复失败：{err}");
            return;
        }
    };
    assert_eq!(cp_outcome.recovery_point.target_lsn, cp1.checkpoint_lsn);
    assert_eq!(
        cp_outcome.recovery_point.checkpoint_lsn,
        Some(cp1.checkpoint_lsn)
    );
    assert!(cp_outcome.state.contains_key("k1"));
    assert!(!cp_outcome.state.contains_key("k2"));

    let lsn_outcome = match recover_wal(
        writer.as_bytes(),
        &empty_state(),
        RecoveryPolicy::UpToLsn(tx1_commit_lsn),
        &cfg,
    ) {
        Ok(out) => out,
        Err(err) => {
            assert!(false, "指定序号恢复失败：{err}");
            return;
        }
    };
    assert_eq!(lsn_outcome.recovery_point.target_lsn, tx1_commit_lsn);
    assert!(lsn_outcome.state.contains_key("k1"));
    assert!(!lsn_outcome.state.contains_key("k2"));

    let ts_outcome = match recover_wal(
        writer.as_bytes(),
        &empty_state(),
        RecoveryPolicy::UpToTimestampMs(2000),
        &cfg,
    ) {
        Ok(out) => out,
        Err(err) => {
            assert!(false, "指定时间戳恢复失败：{err}");
            return;
        }
    };
    assert_eq!(ts_outcome.recovery_point.target_lsn, cp1.checkpoint_lsn);
    assert!(!ts_outcome.state.contains_key("k2"));
}

#[test]
fn checkpoint_mismatch_rejected_in_strict_mode() {
    let cfg = default_cfg();
    let mut writer = match WalJournalWriter::new(empty_state(), cfg.clone()) {
        Ok(w) => w,
        Err(err) => {
            assert!(false, "创建写入器失败：{err}");
            return;
        }
    };
    let tx1 = match writer.begin_tx() {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "开启事务失败：{err}");
            return;
        }
    };
    assert!(writer.write_kv(tx1, "bus/master", b"0dB").is_ok());
    assert!(writer.commit_tx(tx1, 1000).is_ok());
    assert!(writer.record_checkpoint(1100).is_ok());

    let mut wrong_base = empty_state();
    wrong_base.insert("extra".to_string(), b"drift".to_vec());

    assert!(matches!(
        recover_wal(
            writer.as_bytes(),
            &wrong_base,
            RecoveryPolicy::LatestConsistent,
            &cfg
        ),
        Err(WalRecoveryError::CheckpointIntegrityFailed { .. })
    ));

    let mut lenient = cfg;
    lenient.require_checkpoint_hash_match = false;
    let outcome = match recover_wal(
        writer.as_bytes(),
        &wrong_base,
        RecoveryPolicy::LatestConsistent,
        &lenient,
    ) {
        Ok(out) => out,
        Err(err) => {
            assert!(false, "非严格模式恢复失败：{err}");
            return;
        }
    };
    assert!(!outcome.integrity_verified);
    assert!(!outcome.warnings.is_empty());
}

#[test]
fn checkpoint_truncation_preserves_retained_checkpoint_and_active_tx() {
    let mut cfg = default_cfg();
    cfg.max_retained_checkpoints = 1;
    let mut writer = match WalJournalWriter::new(empty_state(), cfg.clone()) {
        Ok(w) => w,
        Err(err) => {
            assert!(false, "创建写入器失败：{err}");
            return;
        }
    };

    let tx1 = match writer.begin_tx() {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "开启 tx1 失败：{err}");
            return;
        }
    };
    assert!(writer.write_kv(tx1, "a", b"1").is_ok());
    assert!(writer.commit_tx(tx1, 100).is_ok());
    assert!(writer.record_checkpoint(110).is_ok());

    let tx2 = match writer.begin_tx() {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "开启 tx2 失败：{err}");
            return;
        }
    };
    assert!(writer.write_kv(tx2, "b", b"2").is_ok());
    assert!(writer.commit_tx(tx2, 200).is_ok());
    let cp2 = match writer.record_checkpoint(210) {
        Ok(meta) => meta,
        Err(err) => {
            assert!(false, "记录检查点失败：{err}");
            return;
        }
    };

    let plan = match plan_checkpoint_truncation(writer.as_bytes(), &cfg) {
        Ok(Some(p)) => p,
        Ok(None) => {
            assert!(false, "应生成截断计划");
            return;
        }
        Err(err) => {
            assert!(false, "生成截断计划失败：{err}");
            return;
        }
    };
    assert_eq!(plan.retained_checkpoint_lsn, cp2.checkpoint_lsn);
    assert_eq!(plan.truncate_before_lsn, cp2.checkpoint_lsn);
    assert!(plan.dropped_frame_count > 0);

    let (truncated, exec_plan) =
        match truncate_wal_before_lsn(writer.as_bytes(), plan.truncate_before_lsn, &cfg) {
            Ok(val) => val,
            Err(err) => {
                assert!(false, "执行截断失败：{err}");
                return;
            }
        };
    assert_eq!(exec_plan.retained_frame_count, 1);
    assert!(truncated.len() < writer.as_bytes().len());

    let tx_open = match writer.begin_tx() {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "开启未提交事务失败：{err}");
            return;
        }
    };
    assert!(writer.write_kv(tx_open, "c", b"3").is_ok());
    assert!(writer.record_checkpoint(300).is_ok());

    let protected_plan = match plan_checkpoint_truncation(writer.as_bytes(), &cfg) {
        Ok(Some(p)) => p,
        Ok(None) => {
            assert!(false, "应生成保护未提交事务的截断计划");
            return;
        }
        Err(err) => {
            assert!(false, "保护截断计划失败：{err}");
            return;
        }
    };
    assert!(protected_plan.truncate_before_lsn < protected_plan.retained_checkpoint_lsn);
}

#[test]
fn sequence_regression_and_config_validation_are_reported_in_chinese() {
    let mut bad_cfg = default_cfg();
    bad_cfg.max_payload_bytes = 0;
    let err = match bad_cfg.validate() {
        Err(e) => e,
        Ok(()) => {
            assert!(false, "无效配置应报错");
            return;
        }
    };
    assert!(err.to_string().contains("预写日志配置无效"));

    let cfg = default_cfg();
    let f1 = WalFrame {
        lsn: 5,
        tx_id: 0,
        kind: WalFrameKind::SnapshotBarrier,
        flags: 0,
        payload: encode_timestamp_payload(100),
    };
    let f2 = WalFrame {
        lsn: 5,
        tx_id: 0,
        kind: WalFrameKind::SnapshotBarrier,
        flags: 0,
        payload: encode_timestamp_payload(200),
    };
    let mut stream = match encode_frame(&f1, &cfg) {
        Ok(data) => data,
        Err(err) => {
            assert!(false, "编码 f1 失败：{err}");
            return;
        }
    };
    let b2 = match encode_frame(&f2, &cfg) {
        Ok(data) => data,
        Err(err) => {
            assert!(false, "编码 f2 失败：{err}");
            return;
        }
    };
    stream.extend_from_slice(&b2);
    let seq_err = match scan_wal_stream(&stream, &cfg) {
        Err(e) => e,
        Ok(_) => {
            assert!(false, "重复序号应报错");
            return;
        }
    };
    assert!(matches!(
        seq_err,
        WalRecoveryError::SequenceRegression {
            previous: 5,
            found: 5
        }
    ));
    assert!(seq_err.to_string().contains("日志序号发生回退"));
}
