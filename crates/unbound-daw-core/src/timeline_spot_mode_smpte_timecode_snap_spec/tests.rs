use super::*;

fn default_config(frame_rate: SmpteFrameRate, start_offset_frames: u64) -> SpotGridConfig {
    SpotGridConfig {
        sample_rate: 48_000,
        frame_rate,
        session_start_offset_frames: start_offset_frames,
        sub_frame_resolution: 80,
        snap_to_frame: true,
        rounding: SnapRounding::Nearest,
        tolerance_samples: 0,
        min_sample: 0,
        max_sample: 48_000 * 3_600 * 24,
    }
}

#[test]
fn drop_frame_2997_rejects_dropped_addresses_on_non_tenth_minutes() {
    let err = SmpteTimecode::new(0, 1, 0, 0, SmpteFrameRate::Fps2997Df);
    assert!(matches!(
        err,
        Err(SpotModeError::DroppedFrameAddress { .. })
    ));

    let err_f1 = SmpteTimecode::new(0, 1, 0, 1, SmpteFrameRate::Fps2997Df);
    assert!(matches!(
        err_f1,
        Err(SpotModeError::DroppedFrameAddress { .. })
    ));

    let ok_f2 = SmpteTimecode::new(0, 1, 0, 2, SmpteFrameRate::Fps2997Df);
    assert!(ok_f2.is_ok());

    let ok_10m = SmpteTimecode::new(0, 10, 0, 0, SmpteFrameRate::Fps2997Df);
    assert!(ok_10m.is_ok());
}

#[test]
fn drop_frame_5994_rejects_four_dropped_addresses() {
    for frame in 0..4 {
        let err = SmpteTimecode::new(0, 2, 0, frame, SmpteFrameRate::Fps5994Df);
        assert!(matches!(
            err,
            Err(SpotModeError::DroppedFrameAddress { .. })
        ));
    }
    assert!(SmpteTimecode::new(0, 2, 0, 4, SmpteFrameRate::Fps5994Df).is_ok());
    assert!(SmpteTimecode::new(0, 20, 0, 0, SmpteFrameRate::Fps5994Df).is_ok());
}

#[test]
fn smpte_2997_df_round_trip_across_minute_and_hour_boundaries() {
    let checkpoints = [
        0, 1_799, 1_800, 1_801, 17_981, 17_982, 107_891, 107_892, 2_589_407,
    ];
    for frame in checkpoints {
        let tc = match SmpteTimecode::from_total_frames(frame, SmpteFrameRate::Fps2997Df) {
            Ok(v) => v,
            Err(e) => return assert!(false, "转换失败: {e}"),
        };
        let back = match tc.to_total_frames() {
            Ok(v) => v,
            Err(e) => return assert!(false, "逆转换失败: {e}"),
        };
        assert_eq!(back, frame);
    }

    let one_hour_df = match SmpteTimecode::from_total_frames(107_892, SmpteFrameRate::Fps2997Df) {
        Ok(v) => v,
        Err(e) => return assert!(false, "转换一小时失败: {e}"),
    };
    assert_eq!(one_hour_df.format_display(), "01:00:00;00");
}

#[test]
fn parse_and_format_display_enforce_separator_convention() {
    let parsed_df = match SmpteTimecode::parse_display("01:05:12;19", SmpteFrameRate::Fps2997Df) {
        Ok(v) => v,
        Err(e) => return assert!(false, "解析 DF 失败: {e}"),
    };
    assert_eq!(parsed_df.format_display(), "01:05:12;19");

    let wrong_sep = SmpteTimecode::parse_display("01:05:12:19", SmpteFrameRate::Fps2997Df);
    assert!(matches!(
        wrong_sep,
        Err(SpotModeError::TimecodeParseFailed { .. })
    ));

    let parsed_ndf = match SmpteTimecode::parse_display("01:05:12:19", SmpteFrameRate::Fps2997Ndf) {
        Ok(v) => v,
        Err(e) => return assert!(false, "解析 NDF 失败: {e}"),
    };
    assert_eq!(parsed_ndf.format_display(), "01:05:12:19");
}

#[test]
fn spot_clip_with_user_timestamp_and_custom_sync_point() {
    let cfg = default_config(SmpteFrameRate::Fps25, 0);
    let mut engine = match SpotModeEngine::new(cfg) {
        Ok(v) => v,
        Err(e) => return assert!(false, "初始化引擎失败: {e}"),
    };
    let clip = SpotClipRecord {
        clip_id: "sfx_hit".to_string(),
        start_sample: 0,
        length_samples: 9_600,
        sync_offset_samples: 1_920,
        original_timestamp_samples: Some(48_000),
        user_timestamp_samples: None,
        locked: false,
    };
    assert!(engine.register_clip(clip).is_ok());

    let user_tc = match SmpteTimecode::new(0, 0, 10, 5, SmpteFrameRate::Fps25) {
        Ok(v) => v,
        Err(e) => return assert!(false, "构造时间码失败: {e}"),
    };
    let user_sample = match engine.set_user_timestamp("sfx_hit", user_tc) {
        Ok(v) => v,
        Err(e) => return assert!(false, "设置用户时间戳失败: {e}"),
    };
    assert_eq!(user_sample, 10 * 48_000 + 5 * 1_920);

    let placed = match engine.spot_clip(
        "sfx_hit",
        SpotTargetSpec::UseUserTimestamp,
        SpotSyncAnchorKind::CustomSyncPoint,
        SpotCollisionPolicy::RejectOverlap,
    ) {
        Ok(v) => v,
        Err(e) => return assert!(false, "吸附失败: {e}"),
    };
    assert_eq!(placed.snapped_target_sample, user_sample);
    assert_eq!(placed.resolved_clip_start_sample, user_sample - 1_920);
    assert_eq!(placed.resolved_clip_end_sample, user_sample - 1_920 + 9_600);
    assert_eq!(placed.resolved_timecode.format_display(), "00:00:10:05");
}

#[test]
fn spot_snap_rounding_modes_and_tolerance() {
    let cfg = SpotGridConfig {
        snap_to_frame: true,
        rounding: SnapRounding::Nearest,
        tolerance_samples: 200,
        ..default_config(SmpteFrameRate::Fps25, 0)
    };
    let engine = match SpotModeEngine::new(cfg) {
        Ok(v) => v,
        Err(e) => return assert!(false, "初始化引擎失败: {e}"),
    };

    let floor_s = match engine.snap_sample_to_frame(1_900, SnapRounding::Floor) {
        Ok(v) => v,
        Err(e) => return assert!(false, "向下取整失败: {e}"),
    };
    let ceil_s = match engine.snap_sample_to_frame(1_900, SnapRounding::Ceil) {
        Ok(v) => v,
        Err(e) => return assert!(false, "向上取整失败: {e}"),
    };
    let near_s = match engine.snap_sample_to_frame(1_900, SnapRounding::Nearest) {
        Ok(v) => v,
        Err(e) => return assert!(false, "最近取整失败: {e}"),
    };
    assert_eq!(floor_s, 0);
    assert_eq!(ceil_s, 1_920);
    assert_eq!(near_s, 1_920);
}

#[test]
fn spot_collision_policies_reject_and_push_later() {
    let cfg = default_config(SmpteFrameRate::Fps24, 0);
    let mut engine = match SpotModeEngine::new(cfg) {
        Ok(v) => v,
        Err(e) => return assert!(false, "初始化引擎失败: {e}"),
    };
    let c1 = SpotClipRecord {
        clip_id: "clip_a".to_string(),
        start_sample: 4_000,
        length_samples: 6_000,
        sync_offset_samples: 0,
        original_timestamp_samples: None,
        user_timestamp_samples: None,
        locked: false,
    };
    let c2 = SpotClipRecord {
        clip_id: "clip_b".to_string(),
        start_sample: 0,
        length_samples: 2_000,
        sync_offset_samples: 0,
        original_timestamp_samples: None,
        user_timestamp_samples: None,
        locked: false,
    };
    assert!(engine.register_clip(c1).is_ok());
    assert!(engine.register_clip(c2).is_ok());

    let reject_err = engine.spot_clip(
        "clip_b",
        SpotTargetSpec::Samples(6_000),
        SpotSyncAnchorKind::ClipStart,
        SpotCollisionPolicy::RejectOverlap,
    );
    assert!(matches!(
        reject_err,
        Err(SpotModeError::ClipOverlapDetected { .. })
    ));

    let pushed = match engine.spot_clip(
        "clip_b",
        SpotTargetSpec::Samples(6_000),
        SpotSyncAnchorKind::ClipStart,
        SpotCollisionPolicy::PushLater,
    ) {
        Ok(v) => v,
        Err(e) => return assert!(false, "顺延失败: {e}"),
    };
    assert_eq!(pushed.resolved_clip_start_sample, 10_000);
    assert_eq!(pushed.resolved_clip_end_sample, 12_000);
}

#[test]
fn spot_batch_skips_locked_clips_and_records_warnings() {
    let cfg = default_config(SmpteFrameRate::Fps30, 0);
    let mut engine = match SpotModeEngine::new(cfg) {
        Ok(v) => v,
        Err(e) => return assert!(false, "初始化引擎失败: {e}"),
    };
    let locked_clip = SpotClipRecord {
        clip_id: "locked_1".to_string(),
        start_sample: 0,
        length_samples: 1_600,
        sync_offset_samples: 0,
        original_timestamp_samples: None,
        user_timestamp_samples: None,
        locked: true,
    };
    let free_clip = SpotClipRecord {
        clip_id: "free_1".to_string(),
        start_sample: 0,
        length_samples: 1_600,
        sync_offset_samples: 0,
        original_timestamp_samples: None,
        user_timestamp_samples: None,
        locked: false,
    };
    assert!(engine.register_clip(locked_clip).is_ok());
    assert!(engine.register_clip(free_clip).is_ok());

    let requests = vec![
        (
            "locked_1".to_string(),
            SpotTargetSpec::Samples(3_200),
            SpotSyncAnchorKind::ClipStart,
        ),
        (
            "free_1".to_string(),
            SpotTargetSpec::Samples(3_200),
            SpotSyncAnchorKind::ClipStart,
        ),
    ];
    let plan = match engine.spot_batch(&requests, SpotCollisionPolicy::AllowOverlap) {
        Ok(v) => v,
        Err(e) => return assert!(false, "批量吸附失败: {e}"),
    };
    assert!(plan.skipped_locked.contains("locked_1"));
    assert_eq!(plan.warnings.len(), 1);
    assert!(plan.placements.contains_key("free_1"));
}

#[test]
fn df_ndf_drift_matches_exact_dropped_frame_samples() {
    let cfg = default_config(SmpteFrameRate::Fps2997Df, 0);
    let engine = match SpotModeEngine::new(cfg) {
        Ok(v) => v,
        Err(e) => return assert!(false, "初始化引擎失败: {e}"),
    };
    let drift_60 = match engine.verify_df_ndf_drift(60) {
        Ok(v) => v,
        Err(e) => return assert!(false, "漂移计算失败: {e}"),
    };
    assert!(drift_60 > 170_000 && drift_60 < 175_000);
}

#[test]
fn error_messages_use_simplified_chinese() {
    let err = SpotModeError::InvalidSampleRate { sample_rate: 1_000 };
    let msg = format!("{err}");
    assert!(msg.contains("采样率"));

    let err_lock = SpotModeError::ClipLocked {
        clip_id: "c1".to_string(),
    };
    assert!(format!("{err_lock}").contains("已锁定"));
}
