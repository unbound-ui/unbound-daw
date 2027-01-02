use super::{
    AudioAssetRecord, BatchConversionPolicy, BitDepth, CommitPolicy, ConversionMode, DitherMode,
    FrameRoundingPolicy, OutputVerificationInput, ProjectSnapshot, RatioFamily, ResampleQuality,
    ResampleRatio, SampleRateHz, SampleRateMigrationCoordinator, SchedulingOrder, SrcRelinkError,
    TaskStatus, TimelineClipRef,
};
use std::collections::BTreeSet;

fn make_rate(hz: u32) -> SampleRateHz {
    match SampleRateHz::new(hz) {
        Ok(rate) => rate,
        Err(err) => {
            assert!(false, "创建采样率失败：{err}");
            loop {}
        }
    }
}

fn make_asset(
    id: &str,
    path: &str,
    rate_hz: u32,
    bit_depth: BitDepth,
    channels: u16,
    frames: u64,
) -> AudioAssetRecord {
    AudioAssetRecord {
        asset_id: String::from(id),
        path: String::from(path),
        sample_rate: make_rate(rate_hz),
        bit_depth,
        channels,
        frame_count: frames,
        content_checksum: frames ^ u64::from(rate_hz),
        is_offline_missing: false,
        is_read_only: false,
        is_external_managed: false,
        tags: BTreeSet::new(),
    }
}

fn make_demo_project() -> ProjectSnapshot {
    let mut snapshot = ProjectSnapshot::new("proj_001", "/studio/song_a", make_rate(44_100));
    let _ = snapshot.register_asset(make_asset(
        "vocal_main",
        "/studio/song_a/Audio/vocal.wav",
        44_100,
        BitDepth::Pcm24,
        1,
        44_100 * 10,
    ));
    let _ = snapshot.register_asset(make_asset(
        "drums_bus",
        "/studio/song_a/Audio/drums.wav",
        44_100,
        BitDepth::Float32,
        2,
        44_100 * 8,
    ));
    let _ = snapshot.register_asset(make_asset(
        "already_48k",
        "/studio/song_a/Audio/synth_48k.wav",
        48_000,
        BitDepth::Pcm24,
        2,
        48_000 * 4,
    ));
    let _ = snapshot.register_asset(make_asset(
        "unused_pool",
        "/studio/song_a/Audio/old_take.wav",
        44_100,
        BitDepth::Pcm16,
        1,
        44_100 * 2,
    ));
    let _ = snapshot.register_clip(TimelineClipRef {
        clip_id: String::from("clip_v1"),
        track_id: String::from("trk_vocal"),
        asset_id: String::from("vocal_main"),
        timeline_start_frame: 44_100,
        source_in_frame: 0,
        source_out_frame: 44_100 * 5,
        fade_in_frames: 441,
        fade_out_frames: 441,
        warp_enabled: false,
    });
    let _ = snapshot.register_clip(TimelineClipRef {
        clip_id: String::from("clip_v2"),
        track_id: String::from("trk_vocal"),
        asset_id: String::from("vocal_main"),
        timeline_start_frame: 44_100 * 6,
        source_in_frame: 44_100 * 5,
        source_out_frame: 44_100 * 10,
        fade_in_frames: 0,
        fade_out_frames: 882,
        warp_enabled: false,
    });
    let _ = snapshot.register_clip(TimelineClipRef {
        clip_id: String::from("clip_d1"),
        track_id: String::from("trk_drums"),
        asset_id: String::from("drums_bus"),
        timeline_start_frame: 0,
        source_in_frame: 0,
        source_out_frame: 44_100 * 8,
        fade_in_frames: 0,
        fade_out_frames: 0,
        warp_enabled: false,
    });
    snapshot
}

#[test]
fn ratio_classification_and_frame_conversion_accuracy() {
    let r44 = make_rate(44_100);
    let r48 = make_rate(48_000);
    let r88 = make_rate(88_200);
    let r96 = make_rate(96_000);
    let r192 = make_rate(192_000);

    assert!(r44.is_standard_daw_rate());
    assert!(r44.is_44k1_family());
    assert!(r48.is_48k_family());

    let cross = ResampleRatio::between(r44, r48);
    assert_eq!(cross.family(), RatioFamily::CrossClockFamily);
    assert_eq!(cross.numerator(), 160);
    assert_eq!(cross.denominator(), 147);
    assert_eq!(
        cross.convert_frames(44_100, FrameRoundingPolicy::RoundNearest),
        48_000
    );
    assert!((cross.as_f64() - (48_000.0 / 44_100.0)).abs() < 1e-9);
    assert_eq!(cross.cost_multiplier(), 26);

    let up = ResampleRatio::between(r48, r96);
    assert_eq!(up.family(), RatioFamily::IntegerUpsample);
    assert_eq!(up.numerator(), 2);
    assert_eq!(up.denominator(), 1);
    assert_eq!(up.convert_frames(1_000, FrameRoundingPolicy::Floor), 2_000);

    let down = ResampleRatio::between(r192, r48);
    assert_eq!(down.family(), RatioFamily::IntegerDownsample);
    assert_eq!(down.convert_frames(1_001, FrameRoundingPolicy::Floor), 250);
    assert_eq!(down.convert_frames(1_001, FrameRoundingPolicy::Ceil), 251);

    let same_fam = ResampleRatio::between(r88, r44);
    assert_eq!(same_fam.family(), RatioFamily::IntegerDownsample);
    let id = ResampleRatio::between(r48, r48);
    assert_eq!(id.family(), RatioFamily::Identity);
    assert_eq!(id.cost_multiplier(), 0);
}

#[test]
fn validation_rejects_invalid_rates_duplicates_and_bounds_in_chinese() {
    let bad_rate = SampleRateHz::new(1_000);
    assert!(matches!(
        bad_rate,
        Err(SrcRelinkError::InvalidSampleRate { rate_hz: 1_000 })
    ));
    if let Err(err) = bad_rate {
        assert!(err.to_string().contains("采样率"));
    }

    let mut proj = ProjectSnapshot::new("p", "/tmp/p", make_rate(48_000));
    let asset = make_asset("a1", "/tmp/p/a1.wav", 48_000, BitDepth::Pcm24, 2, 10_000);
    assert!(proj.register_asset(asset.clone()).is_ok());
    let dup = proj.register_asset(asset);
    assert!(matches!(dup, Err(SrcRelinkError::DuplicateAssetId { .. })));

    let bad_clip = TimelineClipRef {
        clip_id: String::from("c1"),
        track_id: String::from("t1"),
        asset_id: String::from("a1"),
        timeline_start_frame: 0,
        source_in_frame: 100,
        source_out_frame: 20_000,
        fade_in_frames: 0,
        fade_out_frames: 0,
        warp_enabled: false,
    };
    assert!(matches!(
        proj.register_clip(bad_clip),
        Err(SrcRelinkError::InvalidClipRange { .. })
    ));

    let same_rate = SampleRateMigrationCoordinator::build(
        &proj,
        make_rate(48_000),
        BatchConversionPolicy::default(),
    );
    assert!(matches!(
        same_rate,
        Err(SrcRelinkError::IdenticalSampleRate { rate_hz: 48_000 })
    ));
}

#[test]
fn plan_deduplicates_shared_assets_and_respects_active_filter() {
    let mut proj = make_demo_project();
    let _ = proj.register_clip(TimelineClipRef {
        clip_id: String::from("clip_s1"),
        track_id: String::from("trk_synth"),
        asset_id: String::from("already_48k"),
        timeline_start_frame: 0,
        source_in_frame: 0,
        source_out_frame: 48_000 * 2,
        fade_in_frames: 0,
        fade_out_frames: 0,
        warp_enabled: false,
    });
    let policy = BatchConversionPolicy {
        only_active_timeline_assets: true,
        target_bit_depth: Some(BitDepth::Pcm24),
        scheduling_order: SchedulingOrder::ActiveTimelineFirst,
        ..BatchConversionPolicy::default()
    };

    let coord = match SampleRateMigrationCoordinator::build(&proj, make_rate(48_000), policy) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "构建迁移计划失败：{err}");
            return;
        }
    };

    let plan = coord.plan();
    assert_eq!(plan.pre_flight.total_assets, 4);
    assert_eq!(plan.pre_flight.tasks_to_convert, 2);
    assert_eq!(plan.pre_flight.skipped_matching, 1);
    assert_eq!(plan.pre_flight.skipped_unreferenced, 1);
    assert!(plan.pre_flight.is_ready());
    assert_eq!(plan.ordered_asset_ids[0], "vocal_main");

    let vocal_task = &plan.tasks["vocal_main"];
    assert_eq!(vocal_task.referenced_clip_ids.len(), 2);
    assert_eq!(vocal_task.expected_target_frames, 480_000);
    assert_eq!(vocal_task.dither_applied, DitherMode::None);

    let drums_task = &plan.tasks["drums_bus"];
    assert_eq!(drums_task.dither_applied, DitherMode::TriangularTpdf);
    assert_eq!(
        drums_task.mode,
        ConversionMode::KeepPitchAndDurationResample
    );
    assert!(drums_task.target_path.contains("48000Hz"));
    assert_eq!(ResampleQuality::MasteringSinc256.sinc_taps(), 256);
    assert_eq!(ResampleQuality::MasteringSinc256.latency_samples(), 128);
}

#[test]
fn end_to_end_execute_commit_relink_and_exact_rollback() {
    let mut proj = make_demo_project();
    let original_checksum = proj.compute_checksum();
    let mut coord = match SampleRateMigrationCoordinator::build(
        &proj,
        make_rate(48_000),
        BatchConversionPolicy::default(),
    ) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "构建迁移计划失败：{err}");
            return;
        }
    };

    let executed = match coord.execute_all_pending_simulated() {
        Ok(n) => n,
        Err(err) => {
            assert!(false, "模拟执行失败：{err}");
            return;
        }
    };
    assert_eq!(executed, 3);
    assert_eq!(coord.progress().completion_bps, 10_000);

    let tx = match coord.commit_relink(&mut proj, "tx_001") {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "提交重链接事务失败：{err}");
            return;
        }
    };
    assert!(tx.committed);
    assert_eq!(proj.sample_rate.value(), 48_000);
    assert_eq!(proj.assets["vocal_main"].frame_count, 480_000);
    assert_eq!(proj.clips["clip_v1"].timeline_start_frame, 48_000);
    assert_eq!(proj.clips["clip_v1"].source_out_frame, 240_000);
    assert_eq!(proj.clips["clip_v2"].source_in_frame, 240_000);
    assert_eq!(proj.clips["clip_v2"].source_out_frame, 480_000);

    let audit = coord.build_audit_report(&proj);
    assert!(audit.committed);
    assert_eq!(audit.health_score_bps, 10_000);
    assert!(audit.summary_zh.contains("已提交重链接"));

    assert!(coord.rollback_relink(&mut proj).is_ok());
    assert_eq!(proj.sample_rate.value(), 44_100);
    assert_eq!(proj.compute_checksum(), original_checksum);
    let after_rollback = coord.build_audit_report(&proj);
    assert!(after_rollback.rolled_back);
    assert!(after_rollback.summary_zh.contains("已回滚"));
    assert_eq!(
        coord.plan().tasks["vocal_main"].status,
        TaskStatus::RolledBack
    );
}

#[test]
fn pre_flight_blocks_missing_offline_assets_and_low_disk_space() {
    let mut proj = make_demo_project();
    let mut offline = make_asset(
        "missing_one",
        "/studio/song_a/Audio/missing.wav",
        44_100,
        BitDepth::Pcm24,
        2,
        44_100,
    );
    offline.is_offline_missing = true;
    assert!(proj.register_asset(offline).is_ok());

    let coord = match SampleRateMigrationCoordinator::build(
        &proj,
        make_rate(96_000),
        BatchConversionPolicy {
            available_disk_bytes: 1_024,
            ..BatchConversionPolicy::default()
        },
    ) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "构建计划失败：{err}");
            return;
        }
    };
    assert!(!coord.plan().pre_flight.is_ready());
    assert!(matches!(
        coord.ensure_pre_flight_ready(),
        Err(SrcRelinkError::InsufficientDiskSpace { .. })
    ));

    let coord_offline = match SampleRateMigrationCoordinator::build(
        &proj,
        make_rate(96_000),
        BatchConversionPolicy::default(),
    ) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "构建计划失败：{err}");
            return;
        }
    };
    assert!(matches!(
        coord_offline.ensure_pre_flight_ready(),
        Err(SrcRelinkError::MissingOfflineSourceAssets { count: 1 })
    ));
}

#[test]
fn verification_failure_blocks_all_or_nothing_commit() {
    let mut proj = make_demo_project();
    let mut coord = match SampleRateMigrationCoordinator::build(
        &proj,
        make_rate(48_000),
        BatchConversionPolicy {
            commit_policy: CommitPolicy::AllOrNothing,
            only_active_timeline_assets: true,
            ..BatchConversionPolicy::default()
        },
    ) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "构建计划失败：{err}");
            return;
        }
    };

    assert!(
        coord
            .transition_task("vocal_main", TaskStatus::Queued)
            .is_ok()
    );
    assert!(
        coord
            .transition_task("vocal_main", TaskStatus::Running)
            .is_ok()
    );
    let bad_verify = coord.complete_and_verify_task(
        "vocal_main",
        OutputVerificationInput {
            actual_sample_rate: make_rate(48_000),
            actual_frame_count: 100,
            actual_channels: 1,
            output_checksum: 99,
        },
    );
    assert!(matches!(
        bad_verify,
        Err(SrcRelinkError::OutputVerificationFailed { .. })
    ));
    assert_eq!(coord.plan().tasks["vocal_main"].status, TaskStatus::Failed);

    assert!(
        coord
            .transition_task("drums_bus", TaskStatus::Queued)
            .is_ok()
    );
    assert!(
        coord
            .transition_task("drums_bus", TaskStatus::Running)
            .is_ok()
    );
    assert!(
        coord
            .complete_and_verify_task(
                "drums_bus",
                OutputVerificationInput {
                    actual_sample_rate: make_rate(48_000),
                    actual_frame_count: 384_000,
                    actual_channels: 2,
                    output_checksum: 777,
                },
            )
            .is_ok()
    );

    let commit = coord.commit_relink(&mut proj, "tx_fail");
    assert!(matches!(
        commit,
        Err(SrcRelinkError::RelinkCommitRejected { .. })
    ));
}
