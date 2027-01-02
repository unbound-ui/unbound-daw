use super::*;

#[test]
fn detects_silent_immediate_tail() {
    let cfg = TailDetectionConfig {
        sample_rate_hz: 48_000,
        silence_threshold_db_milli: -60_000,
        min_silence_frames: 1024,
        max_tail_frames: 48_000,
        safety_pad_frames: 256,
        block_size_frames: 512,
    };
    let mut detector = match TailRingoutDetector::new(cfg) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "初始化失败: {}", err);
            return;
        }
    };
    assert_eq!(detector.process_block_peak(512, 0.0), Ok(None));
    let outcome = detector.process_block_peak(512, 0.0001);
    assert_eq!(
        outcome,
        Ok(Some(TailDetectionOutcome::SilentImmediate {
            effective_tail_frames: 0
        }))
    );
}

#[test]
fn detects_reverb_tail_with_safety_pad() {
    let cfg = TailDetectionConfig {
        sample_rate_hz: 48_000,
        silence_threshold_db_milli: -60_000,
        min_silence_frames: 1024,
        max_tail_frames: 48_000,
        safety_pad_frames: 256,
        block_size_frames: 512,
    };
    let mut detector = match TailRingoutDetector::new(cfg) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "初始化失败: {}", err);
            return;
        }
    };
    assert_eq!(detector.process_block_peak(512, 0.25), Ok(None));
    assert_eq!(detector.process_block_peak(512, 0.01), Ok(None));
    assert_eq!(detector.process_block_peak(512, 0.0), Ok(None));
    let outcome = detector.process_block_peak(512, 0.0);
    match outcome {
        Ok(Some(TailDetectionOutcome::DetectedEnd {
            raw_tail_frames,
            padded_tail_frames,
            peak_db_milli,
        })) => {
            assert_eq!(raw_tail_frames, 1024);
            assert_eq!(padded_tail_frames, 1280);
            assert!(peak_db_milli > -13_000);
        }
        other => assert!(false, "未得到预期的尾音结束结果: {:?}", other),
    }
}

#[test]
fn clamps_infinite_reverb_tail_at_max() {
    let cfg = TailDetectionConfig {
        sample_rate_hz: 48_000,
        silence_threshold_db_milli: -60_000,
        min_silence_frames: 512,
        max_tail_frames: 1536,
        safety_pad_frames: 256,
        block_size_frames: 512,
    };
    let mut detector = match TailRingoutDetector::new(cfg) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "初始化失败: {}", err);
            return;
        }
    };
    assert_eq!(detector.process_block_peak(512, 0.1), Ok(None));
    assert_eq!(detector.process_block_peak(512, 0.08), Ok(None));
    let outcome = detector.process_block_peak(512, 0.05);
    match outcome {
        Ok(Some(TailDetectionOutcome::TruncatedAtMax {
            clamped_tail_frames,
            last_peak_db_milli,
        })) => {
            assert_eq!(clamped_tail_frames, 1536);
            assert!(last_peak_db_milli > -30_000);
        }
        other => assert!(false, "未得到预期的最大截断结果: {:?}", other),
    }
}

#[test]
fn rejects_invalid_config_and_peak() {
    let bad_cfg = TailDetectionConfig {
        sample_rate_hz: 0,
        silence_threshold_db_milli: 3_000,
        min_silence_frames: 0,
        max_tail_frames: 0,
        safety_pad_frames: 0,
        block_size_frames: 0,
    };
    assert!(bad_cfg.validate().is_err());
    assert_eq!(
        linear_peak_to_db_milli(-0.1),
        Err(FreezeSpecError::InvalidAudioPeak)
    );
    assert_eq!(
        linear_peak_to_db_milli(f64::NAN),
        Err(FreezeSpecError::InvalidAudioPeak)
    );
}

#[test]
fn freeze_locks_mutes_and_unfreeze_restores_verbatim() {
    let mut ctrl = TrackFreezeController::new();
    let tid = TrackId(7);
    let mut initial = TrackRuntimeState::new_active(tid, 3);
    initial.muted = false;
    initial.soloed = true;
    initial.record_armed = true;
    initial.bypassed_insert_indices.insert(1);
    let baseline = initial.clone();

    assert_eq!(ctrl.register_track(initial), Ok(()));
    let cfg = TailDetectionConfig {
        sample_rate_hz: 48_000,
        silence_threshold_db_milli: -60_000,
        min_silence_frames: 1024,
        max_tail_frames: 96_000,
        safety_pad_frames: 512,
        block_size_frames: 512,
    };
    let blocks = [(512, 0.2), (512, 0.05), (512, 0.0), (512, 0.0)];
    let snap = match ctrl.freeze_track(tid, 100_000, &cfg, &blocks) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "冻结失败: {}", err);
            return;
        }
    };
    assert_eq!(snap.content_end_frame, 100_000);
    assert_eq!(snap.tail_frames, 1536);
    assert_eq!(snap.frozen_end_frame, 101_536);
    assert_eq!(ctrl.total_frozen_tail_frames(), 1536);
    assert!(ctrl.frozen_track_ids().contains(&tid));

    let frozen = match ctrl.track_state(tid) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "读取轨道状态失败: {}", err);
            return;
        }
    };
    assert_eq!(frozen.freeze_state, FreezeState::Frozen);
    assert!(frozen.muted);
    assert!(!frozen.soloed);
    assert!(!frozen.record_armed);
    assert!(!frozen.editable);
    assert_eq!(frozen.bypassed_insert_indices.len(), 3);
    assert_eq!(frozen.frozen_audio_start_frame, Some(0));
    assert_eq!(frozen.frozen_audio_end_frame, Some(101_536));

    assert!(
        ctrl.check_mutation_allowed(tid, TrackMutationOp::EditClip)
            .is_err()
    );
    assert!(
        ctrl.check_mutation_allowed(tid, TrackMutationOp::ToggleMute)
            .is_err()
    );
    assert!(
        ctrl.check_mutation_allowed(tid, TrackMutationOp::ToggleRecordArm)
            .is_err()
    );
    assert!(
        ctrl.check_mutation_allowed(tid, TrackMutationOp::ModifyInsertChain)
            .is_err()
    );
    assert!(
        ctrl.check_mutation_allowed(tid, TrackMutationOp::DeleteTrack)
            .is_err()
    );

    let restored_snap = match ctrl.unfreeze_track(tid) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "解冻失败: {}", err);
            return;
        }
    };
    assert_eq!(restored_snap.snapshot_id, snap.snapshot_id);
    assert!(ctrl.frozen_track_ids().is_empty());
    assert_eq!(ctrl.total_frozen_tail_frames(), 0);

    let after = match ctrl.track_state(tid) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "读取解冻状态失败: {}", err);
            return;
        }
    };
    assert_eq!(after, &baseline);
    assert!(
        ctrl.check_mutation_allowed(tid, TrackMutationOp::EditClip)
            .is_ok()
    );
}

#[test]
fn detects_tampered_snapshot_checksum() {
    let mut ctrl = TrackFreezeController::new();
    let tid = TrackId(42);
    assert_eq!(
        ctrl.register_track(TrackRuntimeState::new_active(tid, 1)),
        Ok(())
    );
    let cfg = TailDetectionConfig::standard_reverb(48_000);
    let snap = match ctrl.freeze_track(tid, 4_096, &cfg, &[(512, 0.1)]) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "冻结失败: {}", err);
            return;
        }
    };
    let mut tampered = snap.clone();
    tampered.tail_frames = 999_999;
    assert!(matches!(
        tampered.verify_checksum(),
        Err(FreezeSpecError::SnapshotChecksumFailed { .. })
    ));
}

#[test]
fn standard_reverb_config_is_valid() {
    let cfg = TailDetectionConfig::standard_reverb(48_000);
    assert_eq!(cfg.validate(), Ok(()));
    assert_eq!(cfg.max_tail_frames, 48_000 * 12);
    assert_eq!(cfg.min_silence_frames, 12_000);
}
