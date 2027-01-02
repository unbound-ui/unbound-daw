use super::{
    FRAME_HEADER_LEN, QuarantineReason, RecoveryHealthStatus, WAL_MAGIC, WalFrame, WalFrameKind,
    WalReplayEngine, WalReplayError, WalReplayPolicy, encode_journal,
};

fn build_frame(kind: WalFrameKind, lsn: u64, payload: &[u8]) -> WalFrame {
    match WalFrame::new(kind, lsn, 0, payload.to_vec()) {
        Ok(frame) => frame,
        Err(err) => {
            assert!(false, "构建测试帧失败：{err}");
            loop {}
        }
    }
}

fn make_engine(base_lsn: u64, policy: WalReplayPolicy) -> WalReplayEngine {
    match WalReplayEngine::new(base_lsn, policy) {
        Ok(engine) => engine,
        Err(err) => {
            assert!(false, "构建重放引擎失败：{err}");
            loop {}
        }
    }
}

fn encode_all(frames: &[WalFrame]) -> Vec<u8> {
    match encode_journal(frames) {
        Ok(bytes) => bytes,
        Err(err) => {
            assert!(false, "编码测试日志失败：{err}");
            loop {}
        }
    }
}

#[test]
fn clean_monotonic_replay_applies_all_frames() {
    let frames = vec![
        build_frame(WalFrameKind::SessionCheckpoint, 1, b"cp-1"),
        build_frame(WalFrameKind::TrackMutation, 2, b"track-add"),
        build_frame(WalFrameKind::ClipMutation, 3, b"clip-move"),
        build_frame(WalFrameKind::CommitBarrier, 4, b"barrier"),
    ];
    let mut engine = make_engine(0, WalReplayPolicy::default());
    let report = match engine.replay_frames(&frames) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "洁净重放失败：{err}");
            return;
        }
    };

    assert_eq!(report.health_status, RecoveryHealthStatus::Clean);
    assert_eq!(report.base_committed_lsn, 0);
    assert_eq!(report.final_committed_lsn, 4);
    assert_eq!(report.scanned_frames, 4);
    assert_eq!(report.applied_records.len(), 4);
    assert!(report.skipped_idempotent_lsns.is_empty());
    assert!(report.quarantined_frames.is_empty());
    assert!(report.tail_truncation.is_none());
    assert_eq!(engine.committed_lsn(), 4);
    assert!(engine.has_seen_lsn(2));
    assert!(report.summary_line().contains("完整洁净恢复"));
}

#[test]
fn idempotent_replay_skips_committed_and_duplicate_sequences() {
    let frames = vec![
        build_frame(WalFrameKind::TrackMutation, 1, b"old-1"),
        build_frame(WalFrameKind::TrackMutation, 2, b"old-2"),
        build_frame(WalFrameKind::ClipMutation, 3, b"new-3"),
        build_frame(WalFrameKind::MixerParameter, 4, b"new-4"),
    ];
    let mut engine = make_engine(2, WalReplayPolicy::default());
    let first = match engine.replay_frames(&frames) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "首次重放失败：{err}");
            return;
        }
    };

    assert_eq!(first.applied_records.len(), 2);
    assert_eq!(first.skipped_idempotent_lsns, vec![1, 2]);
    assert_eq!(first.final_committed_lsn, 4);

    let second = match engine.replay_frames(&frames) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "二次幂等重放失败：{err}");
            return;
        }
    };
    assert_eq!(second.applied_records.len(), 0);
    assert_eq!(second.skipped_idempotent_lsns, vec![1, 2, 3, 4]);
    assert_eq!(second.final_committed_lsn, 4);
    assert_eq!(second.health_status, RecoveryHealthStatus::Clean);
}

#[test]
fn checksum_mismatch_is_quarantined_and_subsequent_frames_recover() {
    let f1 = build_frame(WalFrameKind::TrackMutation, 10, b"alpha");
    let f2 = build_frame(WalFrameKind::ClipMutation, 11, b"bravo");
    let f3 = build_frame(WalFrameKind::AutomationPoint, 12, b"charlie");
    let mut raw = encode_all(&[f1.clone(), f2.clone(), f3.clone()]);

    let f2_offset = FRAME_HEADER_LEN + f1.payload.len();
    raw[f2_offset + FRAME_HEADER_LEN] ^= 0xAA;

    let mut engine = make_engine(0, WalReplayPolicy::default());
    let report = match engine.replay_bytes(&raw) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "带损坏帧重放失败：{err}");
            return;
        }
    };

    assert_eq!(
        report.health_status,
        RecoveryHealthStatus::RecoveredWithQuarantine
    );
    assert_eq!(report.applied_records.len(), 2);
    assert_eq!(report.applied_records[0].lsn, 10);
    assert_eq!(report.applied_records[1].lsn, 12);
    assert_eq!(report.quarantined_frames.len(), 1);
    assert_eq!(report.quarantined_frames[0].lsn_hint, Some(11));
    assert_eq!(report.quarantined_frames[0].byte_offset, f2_offset);
    assert!(matches!(
        report.quarantined_frames[0].reason,
        QuarantineReason::ChecksumMismatch { .. }
    ));
}

#[test]
fn partial_tail_frame_header_and_payload_are_safely_truncated() {
    let f1 = build_frame(WalFrameKind::TrackMutation, 1, b"ok");
    let f2 = build_frame(WalFrameKind::ClipMutation, 2, b"incomplete-payload");
    let mut raw_header_cut = encode_all(&[f1.clone()]);
    raw_header_cut.extend_from_slice(&WAL_MAGIC);
    raw_header_cut.extend_from_slice(&[1, 0, 2, 0]);

    let mut engine = make_engine(0, WalReplayPolicy::default());
    let header_report = match engine.replay_bytes(&raw_header_cut) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "截断帧头重放失败：{err}");
            return;
        }
    };
    assert_eq!(
        header_report.health_status,
        RecoveryHealthStatus::RecoveredWithTailTruncation
    );
    assert_eq!(header_report.applied_records.len(), 1);
    let trunc = header_report.tail_truncation.as_ref();
    assert!(trunc.is_some());
    if let Some(info) = trunc {
        assert_eq!(info.truncate_at_offset, FRAME_HEADER_LEN + f1.payload.len());
        assert_eq!(info.discarded_bytes, 8);
    }

    let full_two = encode_all(&[f1.clone(), f2]);
    let raw_payload_cut = &full_two[..full_two.len() - 5];
    let mut engine2 = make_engine(0, WalReplayPolicy::default());
    let payload_report = match engine2.replay_bytes(raw_payload_cut) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "截断载荷重放失败：{err}");
            return;
        }
    };
    assert_eq!(
        payload_report.health_status,
        RecoveryHealthStatus::RecoveredWithTailTruncation
    );
    assert_eq!(payload_report.applied_records.len(), 1);
    if let Some(info) = payload_report.tail_truncation.as_ref() {
        assert_eq!(info.truncate_at_offset, FRAME_HEADER_LEN + f1.payload.len());
    }
}

#[test]
fn degraded_recovery_handles_corrupt_mid_frame_and_partial_tail() {
    let f1 = build_frame(WalFrameKind::TrackMutation, 1, b"first");
    let f2 = build_frame(WalFrameKind::MixerParameter, 2, b"second");
    let mut raw = vec![0xDE, 0xAD, 0xBE, 0xEF];
    raw.extend_from_slice(&encode_all(&[f1, f2]));
    raw.extend_from_slice(&WAL_MAGIC);
    raw.extend_from_slice(&[0u8; 5]);

    let mut engine = make_engine(0, WalReplayPolicy::default());
    let report = match engine.replay_bytes(&raw) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "降级恢复失败：{err}");
            return;
        }
    };

    assert_eq!(
        report.health_status,
        RecoveryHealthStatus::RecoveredDegraded
    );
    assert_eq!(report.applied_records.len(), 2);
    assert_eq!(report.quarantined_frames.len(), 1);
    assert!(matches!(
        report.quarantined_frames[0].reason,
        QuarantineReason::InvalidMagic
    ));
    assert!(report.tail_truncation.is_some());
    assert!(report.summary_line().contains("降级恢复"));
}

#[test]
fn strict_lsn_gap_and_regression_errors_return_chinese_messages() {
    let gap_frames = vec![
        build_frame(WalFrameKind::TrackMutation, 1, b"a"),
        build_frame(WalFrameKind::TrackMutation, 3, b"c"),
    ];
    let strict_policy = WalReplayPolicy {
        allow_lsn_gap: false,
        quarantine_corrupt_frames: false,
        truncate_partial_tail: false,
        ..WalReplayPolicy::default()
    };
    let mut engine = make_engine(0, strict_policy.clone());
    let err = engine.replay_frames(&gap_frames);
    assert!(matches!(
        err,
        Err(WalReplayError::LsnGap {
            expected_lsn: 2,
            actual_lsn: 3,
            ..
        })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("断层"));
    }

    let reg_frames = vec![
        build_frame(WalFrameKind::TrackMutation, 5, b"hi"),
        build_frame(WalFrameKind::TrackMutation, 3, b"lo"),
    ];
    let mut engine2 = make_engine(0, strict_policy);
    let err2 = engine2.replay_frames(&reg_frames);
    assert!(matches!(
        err2,
        Err(WalReplayError::LsnRegression {
            prev_lsn: 5,
            current_lsn: 3,
            ..
        })
    ));
    if let Err(e) = err2 {
        assert!(e.to_string().contains("回退"));
    }
}

#[test]
fn invalid_policy_is_rejected_with_chinese_error() {
    let bad = WalReplayPolicy {
        max_frame_payload_bytes: 0,
        ..WalReplayPolicy::default()
    };
    let res = WalReplayEngine::new(0, bad);
    assert!(matches!(res, Err(WalReplayError::InvalidPolicy(_))));
    if let Err(e) = res {
        assert!(e.to_string().contains("策略无效"));
    }
}

#[test]
fn partial_tail_rejection_when_truncation_disabled() {
    let mut policy = WalReplayPolicy::default();
    policy.truncate_partial_tail = false;
    let mut engine = make_engine(0, policy);
    let res = engine.replay_bytes(&[1, 2, 3]);
    assert!(matches!(
        res,
        Err(WalReplayError::PartialTailFrame {
            offset: 0,
            remaining_bytes: 3,
            required_bytes: FRAME_HEADER_LEN,
        })
    ));
    if let Err(e) = res {
        assert!(e.to_string().contains("尾部半写帧"));
    }
}

#[test]
fn unknown_version_and_kind_are_quarantined() {
    let f1 = build_frame(WalFrameKind::TrackMutation, 1, b"ok");
    let f2 = build_frame(WalFrameKind::ClipMutation, 2, b"bad-ver");
    let f3 = build_frame(WalFrameKind::MixerParameter, 3, b"bad-kind");
    let mut raw = encode_all(&[f1.clone(), f2.clone(), f3.clone()]);

    let off2 = FRAME_HEADER_LEN + f1.payload.len();
    raw[off2 + 4..off2 + 6].copy_from_slice(&9u16.to_le_bytes());

    let off3 = off2 + FRAME_HEADER_LEN + f2.payload.len();
    raw[off3 + 6..off3 + 8].copy_from_slice(&99u16.to_le_bytes());

    let mut engine = make_engine(0, WalReplayPolicy::default());
    let report = match engine.replay_bytes(&raw) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "隔离未知版本与类型失败：{err}");
            return;
        }
    };

    assert_eq!(report.applied_records.len(), 1);
    assert_eq!(report.quarantined_frames.len(), 2);
    assert!(matches!(
        report.quarantined_frames[0].reason,
        QuarantineReason::UnsupportedVersion { version: 9 }
    ));
    assert!(matches!(
        report.quarantined_frames[1].reason,
        QuarantineReason::UnknownFrameKind { kind_code: 99 }
    ));
}
