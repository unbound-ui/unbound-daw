use super::*;

fn stereo_48k_16bit_geometry() -> DirectSoundRingGeometry {
    DirectSoundRingGeometry {
        format: DirectSoundBufferFormat {
            sample_rate_hz: 48_000,
            channels: 2,
            bits_per_sample: 16,
        },
        buffer_bytes: 16_384,
        segment_count: 4,
    }
}

fn default_margin_policy() -> SafeMarginPolicy {
    SafeMarginPolicy {
        min_safe_lead_bytes: 256,
        max_commit_gap_bytes: 4_096,
        require_block_alignment: true,
        allow_equal_cursors_when_stopped: true,
    }
}

fn default_notify_policy() -> NotifyTablePolicy {
    NotifyTablePolicy {
        max_positions: 16,
        min_notify_spacing_bytes: 1_024,
        require_block_alignment: true,
        require_sorted_ascending: true,
        require_stop_sentinel: true,
    }
}

#[test]
fn test_ring_geometry_validation_and_metrics() {
    let geometry = stereo_48k_16bit_geometry();
    let metrics = match geometry.validate() {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "合法环形缓冲配置不应失败：{}", err);
            return;
        }
    };
    assert_eq!(metrics.block_align, 4);
    assert_eq!(metrics.total_frames, 4_096);
    assert_eq!(metrics.segment_bytes, 4_096);
    assert_eq!(metrics.segment_frames, 1_024);
    assert_eq!(metrics.segment_duration_us, 21_333);
    assert_eq!(dsbsize_min_bytes(), 4);
    assert_eq!(dsbsize_max_bytes(), 0x0FFF_FFFF);

    let mut bad_align = geometry;
    bad_align.buffer_bytes = 16_386;
    let err = match bad_align.validate() {
        Ok(_) => {
            assert!(false, "未对齐缓冲长度应被拒绝");
            return;
        }
        Err(e) => e,
    };
    assert_eq!(err.code, DirectSoundNotifyErrorCode::BufferNotBlockAligned);
    assert!(err.to_string().contains("未按帧对齐字节数"));
}

#[test]
fn test_cursor_margin_assessment_wraparound_and_stopped() {
    let geometry = stereo_48k_16bit_geometry();
    let policy = default_margin_policy();

    let wrapped_snapshot = CursorSnapshot {
        play_cursor_bytes: 15_360,
        write_cursor_bytes: 1_024,
        is_playing: true,
    };
    let assessment = match assess_cursor_margin(&geometry, &wrapped_snapshot, &policy) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "合法回绕游标快照不应失败：{}", err);
            return;
        }
    };
    assert_eq!(assessment.commit_gap_bytes, 2_048);
    assert_eq!(assessment.commit_gap_frames, 512);
    assert_eq!(assessment.writable_bytes, 14_336);
    assert_eq!(assessment.safe_write_start_bytes, 1_280);
    assert_eq!(assessment.health, CursorMarginHealth::Safe);

    let stopped_snapshot = CursorSnapshot {
        play_cursor_bytes: 4_096,
        write_cursor_bytes: 4_096,
        is_playing: false,
    };
    let stopped_res = match assess_cursor_margin(&geometry, &stopped_snapshot, &policy) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "停止态重合游标在策略允许时应通过：{}", err);
            return;
        }
    };
    assert_eq!(stopped_res.health, CursorMarginHealth::StoppedAligned);

    let bad_playing = CursorSnapshot {
        play_cursor_bytes: 4_096,
        write_cursor_bytes: 4_096,
        is_playing: true,
    };
    let playing_err = match assess_cursor_margin(&geometry, &bad_playing, &policy) {
        Ok(_) => {
            assert!(false, "播放态重合游标必须报错");
            return;
        }
        Err(e) => e,
    };
    assert_eq!(
        playing_err.code,
        DirectSoundNotifyErrorCode::ZeroCommitGapWhilePlaying
    );
}

#[test]
fn test_plan_circular_lock_split_and_hazard_rejection() {
    let geometry = stereo_48k_16bit_geometry();
    let policy = default_margin_policy();
    let snapshot = CursorSnapshot {
        play_cursor_bytes: 2_048,
        write_cursor_bytes: 4_096,
        is_playing: true,
    };

    let plan = match plan_circular_lock(&geometry, &snapshot, &policy, 14_336, 4_096) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "安全跨尾回绕锁定应成功：{}", err);
            return;
        }
    };
    assert_eq!(
        plan.primary_segment,
        LockSplitSegment {
            offset_bytes: 14_336,
            length_bytes: 2_048
        }
    );
    assert_eq!(
        plan.wrap_segment,
        Some(LockSplitSegment {
            offset_bytes: 0,
            length_bytes: 2_048
        })
    );
    assert_eq!(plan.lead_ahead_of_write_cursor_bytes, 10_240);
    assert_eq!(plan.remaining_writable_after_lock_bytes, 0);

    let hazard_err = match plan_circular_lock(&geometry, &snapshot, &policy, 3_072, 1_024) {
        Ok(_) => {
            assert!(false, "落入禁写区的锁定必须被拦截");
            return;
        }
        Err(e) => e,
    };
    assert_eq!(
        hazard_err.code,
        DirectSoundNotifyErrorCode::LockOverlapsHazardZone
    );

    let tight_lead_err = match plan_circular_lock(&geometry, &snapshot, &policy, 4_224, 1_024) {
        Ok(_) => {
            assert!(false, "前置安全间距不足时必须被拦截");
            return;
        }
        Err(e) => e,
    };
    assert_eq!(
        tight_lead_err.code,
        DirectSoundNotifyErrorCode::InsufficientSafeLead
    );
}

#[test]
fn test_build_and_validate_segmented_notify_positions() {
    let geometry = stereo_48k_16bit_geometry();
    let policy = default_notify_policy();
    let entries =
        match build_segmented_notify_table(&geometry, NotifyAnchorMode::SegmentEnd, 100, true) {
            Ok(v) => v,
            Err(err) => {
                assert!(false, "构造分段通知位置表失败：{}", err);
                return;
            }
        };
    assert_eq!(entries.len(), 5);
    assert_eq!(entries[0].offset_bytes, 4_092);
    assert_eq!(entries[3].offset_bytes, 16_380);
    assert_eq!(entries[4].offset_bytes, dsbpn_offset_stop());
    assert!(entries[4].is_stop_sentinel());

    let summary = match validate_notify_positions(&geometry, &policy, &entries) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "分段通知位置表校验不应失败：{}", err);
            return;
        }
    };
    assert_eq!(summary.playback_notify_count, 4);
    assert!(summary.has_stop_sentinel);
    assert_eq!(summary.min_circular_spacing_bytes, 4_096);
    assert_eq!(summary.max_circular_spacing_bytes, 4_096);
    assert_eq!(
        summary.offset_to_event_slot.get(&dsbpn_offset_stop()),
        Some(&104)
    );
}

#[test]
fn test_notify_validation_rejects_wrap_spacing_and_duplicates() {
    let geometry = stereo_48k_16bit_geometry();
    let policy = default_notify_policy();

    let bad_wrap_spacing = vec![
        NotifyPositionEntry {
            offset_bytes: 256,
            event_slot_id: 1,
        },
        NotifyPositionEntry {
            offset_bytes: 16_128,
            event_slot_id: 2,
        },
        NotifyPositionEntry {
            offset_bytes: dsbpn_offset_stop(),
            event_slot_id: 3,
        },
    ];
    let wrap_err = match validate_notify_positions(&geometry, &policy, &bad_wrap_spacing) {
        Ok(_) => {
            assert!(false, "跨尾部回绕间距过小应被拒绝");
            return;
        }
        Err(e) => e,
    };
    assert_eq!(
        wrap_err.code,
        DirectSoundNotifyErrorCode::NotifySpacingTooSmall
    );

    let dup_slot = vec![
        NotifyPositionEntry {
            offset_bytes: 0,
            event_slot_id: 7,
        },
        NotifyPositionEntry {
            offset_bytes: 8_192,
            event_slot_id: 7,
        },
        NotifyPositionEntry {
            offset_bytes: dsbpn_offset_stop(),
            event_slot_id: 8,
        },
    ];
    let dup_err = match validate_notify_positions(&geometry, &policy, &dup_slot) {
        Ok(_) => {
            assert!(false, "重复事件槽位编号应被拒绝");
            return;
        }
        Err(e) => e,
    };
    assert_eq!(
        dup_err.code,
        DirectSoundNotifyErrorCode::DuplicateEventSlotId
    );
}

#[test]
fn test_next_notify_after_cursor_and_wire_roundtrip() {
    let geometry = stereo_48k_16bit_geometry();
    let entries =
        match build_segmented_notify_table(&geometry, NotifyAnchorMode::SegmentStart, 10, true) {
            Ok(v) => v,
            Err(err) => {
                assert!(false, "构造通知表失败：{}", err);
                return;
            }
        };

    let wire = encode_notify_positions_le(&entries);
    assert_eq!(wire.len(), 40);
    let decoded = match decode_notify_positions_le(&wire) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "线协议解码失败：{}", err);
            return;
        }
    };
    assert_eq!(decoded, entries);

    let next = match next_notify_after_cursor(&geometry, &decoded, 13_312) {
        Ok(Some(v)) => v,
        Ok(None) => {
            assert!(false, "应命中下一个回绕通知位置");
            return;
        }
        Err(err) => {
            assert!(false, "查询下一通知点失败：{}", err);
            return;
        }
    };
    assert_eq!(next.entry.offset_bytes, 0);
    assert_eq!(next.entry.event_slot_id, 10);
    assert_eq!(next.distance_bytes, 3_072);
    assert_eq!(next.distance_frames, 768);
    assert_eq!(next.eta_us, 16_000);

    let bad_wire_err = match decode_notify_positions_le(&[1, 2, 3]) {
        Ok(_) => {
            assert!(false, "非 8 字节倍数线协议数据应报错");
            return;
        }
        Err(e) => e,
    };
    assert_eq!(
        bad_wire_err.code,
        DirectSoundNotifyErrorCode::InvalidWireLength
    );
}

#[test]
fn test_audit_notify_table_matrix_aggregation() {
    let geometry = stereo_48k_16bit_geometry();
    let policy = default_notify_policy();
    let valid_table =
        match build_segmented_notify_table(&geometry, NotifyAnchorMode::SegmentStart, 20, true) {
            Ok(v) => v,
            Err(err) => {
                assert!(false, "构造合法通知表失败：{}", err);
                return;
            }
        };
    let missing_stop = vec![
        NotifyPositionEntry {
            offset_bytes: 0,
            event_slot_id: 1,
        },
        NotifyPositionEntry {
            offset_bytes: 8_192,
            event_slot_id: 2,
        },
    ];
    let unsorted = vec![
        NotifyPositionEntry {
            offset_bytes: 8_192,
            event_slot_id: 1,
        },
        NotifyPositionEntry {
            offset_bytes: 0,
            event_slot_id: 2,
        },
        NotifyPositionEntry {
            offset_bytes: dsbpn_offset_stop(),
            event_slot_id: 3,
        },
    ];

    let report =
        audit_notify_table_matrix(&geometry, &policy, &[valid_table, missing_stop, unsorted]);
    assert_eq!(report.accepted_indices, vec![0]);
    assert_eq!(report.rejected_indices, vec![1, 2]);
    assert_eq!(report.valid_playback_offsets.len(), 4);
    assert_eq!(
        report
            .error_distribution
            .get(&DirectSoundNotifyErrorCode::StopSentinelRequired),
        Some(&1)
    );
    assert_eq!(
        report
            .error_distribution
            .get(&DirectSoundNotifyErrorCode::NotifyOrderNotAscending),
        Some(&1)
    );
}
