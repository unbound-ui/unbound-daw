use super::{
    AuditSeverity, AutomationLaneRef, BitDepthFormat, ChannelLayout, EnvelopeFrame, FadeCurveShape,
    FreezeEngineConfig, FreezeScope, FreezeSpecError, FreezeState, PluginParameterSnapshot,
    PluginSlotKind, PluginSlotState, PluginSuspendMode, SendId, SendRouteState, StemSwapDirection,
    TailTrimConfig, TailTrimPolicy, TrackFreezeCoordinator, TrackId, TrackKind, TrackLiveState,
    TrackSourceHash, UnfreezeMode, compute_tail_trim_plan,
};
use std::collections::BTreeMap;

fn make_param(param_id: u32, bps: u32, label: &str) -> PluginParameterSnapshot {
    PluginParameterSnapshot {
        param_id,
        normalized_bps: bps,
        display_value: String::from(label),
    }
}

fn make_plugin(
    plugin_id: u64,
    slot_index: usize,
    name: &str,
    kind: PluginSlotKind,
    latency: u64,
    tail: u64,
    cpu_bps: u32,
    bypassed: bool,
) -> PluginSlotState {
    let mut parameters = BTreeMap::new();
    parameters.insert(1, make_param(1, 5000, "50%"));
    parameters.insert(2, make_param(2, 7500, "75%"));
    PluginSlotState {
        plugin_id: super::PluginId(plugin_id),
        slot_index,
        name: String::from(name),
        kind,
        vendor_code: String::from("UBND"),
        preset_hash: plugin_id.wrapping_mul(131),
        enabled: true,
        bypassed,
        suspend_mode: PluginSuspendMode::Active,
        latency_samples: latency,
        declared_tail_samples: tail,
        estimated_cpu_bps: cpu_bps,
        parameters,
        state_blob_hash: plugin_id.wrapping_mul(9973),
        requires_offline_render: false,
        has_sidechain_input: false,
    }
}

fn make_sample_track(track_id: u64, name: &str, kind: TrackKind) -> TrackLiveState {
    let mut plugins = BTreeMap::new();
    plugins.insert(
        0,
        make_plugin(
            track_id * 100 + 1,
            0,
            "合成器主音源",
            PluginSlotKind::Instrument,
            128,
            48_000,
            1200,
            false,
        ),
    );
    plugins.insert(
        1,
        make_plugin(
            track_id * 100 + 2,
            1,
            "母带均衡器",
            PluginSlotKind::InsertEffect,
            256,
            2_400,
            450,
            false,
        ),
    );
    plugins.insert(
        2,
        make_plugin(
            track_id * 100 + 3,
            2,
            "板式混响",
            PluginSlotKind::InsertEffect,
            512,
            144_000,
            950,
            true,
        ),
    );
    plugins.insert(
        3,
        make_plugin(
            track_id * 100 + 4,
            3,
            "响度计量表",
            PluginSlotKind::MeteringOnly,
            0,
            0,
            40,
            false,
        ),
    );

    let mut sends = BTreeMap::new();
    sends.insert(
        SendId(10),
        SendRouteState {
            send_id: SendId(10),
            target_bus: TrackId(90),
            pre_fader: false,
            gain_db_milli: -6000,
            muted: false,
            preserved_during_freeze: false,
        },
    );

    let mut automation_lanes = BTreeMap::new();
    automation_lanes.insert(
        1,
        AutomationLaneRef {
            lane_id: 1,
            target_param_key: String::from("filter_cutoff"),
            point_count: 16,
            is_volume_or_pan: false,
            locked_by_freeze: false,
        },
    );
    automation_lanes.insert(
        2,
        AutomationLaneRef {
            lane_id: 2,
            target_param_key: String::from("track_volume"),
            point_count: 8,
            is_volume_or_pan: true,
            locked_by_freeze: false,
        },
    );

    TrackLiveState {
        track_id: TrackId(track_id),
        name: String::from(name),
        kind,
        sample_rate_hz: 48_000,
        channel_layout: ChannelLayout::Stereo,
        region_start_sample: 0,
        region_end_sample: 480_000,
        gain_db_milli: 0,
        pan_permille: 0,
        muted: false,
        soloed: false,
        record_armed: false,
        input_monitoring: false,
        plugins,
        sends,
        automation_lanes,
        source_hash: TrackSourceHash(track_id * 10_000 + 7),
        freeze_state: FreezeState::Live,
        active_stem_id: None,
        last_freeze_revision: 0,
    }
}

#[test]
fn test_config_validation_and_chinese_errors() -> Result<(), String> {
    let mut cfg = FreezeEngineConfig::default_config();
    cfg.max_plugins_per_track = 0;
    let err = match TrackFreezeCoordinator::new(cfg) {
        Ok(_) => return Err(String::from("非法插件上限应被拒绝")),
        Err(e) => e,
    };
    assert!(err.to_string().contains("单轨最大插件槽位数量必须大于零"));

    let mut bad_tail = TailTrimConfig::default_studio(48_000);
    bad_tail.threshold_dbfs_milli = 100;
    let tail_err = match bad_tail.validate() {
        Ok(()) => return Err(String::from("非法尾音阈值应被拒绝")),
        Err(e) => e,
    };
    assert!(tail_err.to_string().contains("毫分贝"));
    Ok(())
}

#[test]
fn test_full_chain_freeze_and_exact_restore() -> Result<(), String> {
    let cfg = FreezeEngineConfig::default_config();
    let mut coord = TrackFreezeCoordinator::new(cfg).map_err(|e| e.to_string())?;
    let track = make_sample_track(1, "主旋律合成器", TrackKind::Instrument);
    coord.register_track(track).map_err(|e| e.to_string())?;

    let frames = vec![
        EnvelopeFrame {
            sample_offset: 0,
            peak_abs_permille: 400,
            rms_dbfs_milli: -18_000,
        },
        EnvelopeFrame {
            sample_offset: 12_000,
            peak_abs_permille: 20,
            rms_dbfs_milli: -75_000,
        },
        EnvelopeFrame {
            sample_offset: 20_000,
            peak_abs_permille: 10,
            rms_dbfs_milli: -80_000,
        },
    ];

    let op = coord
        .freeze_track(
            TrackId(1),
            FreezeScope::FullInsertChain,
            &frames,
            None,
            -2500,
            -80_000,
        )
        .map_err(|e| e.to_string())?;

    assert_eq!(op.direction, StemSwapDirection::LiveToFrozen);
    assert_eq!(op.next_state, FreezeState::Frozen);
    assert_eq!(op.latency_before_samples, 384);
    assert_eq!(op.latency_after_samples, 0);
    assert_eq!(op.cpu_saved_bps, 1650);

    let frozen_track = coord.track(TrackId(1)).map_err(|e| e.to_string())?;
    assert_eq!(frozen_track.freeze_state, FreezeState::Frozen);
    assert_eq!(
        frozen_track.plugins.get(&0).map(|p| p.suspend_mode),
        Some(PluginSuspendMode::SuspendedKeepState)
    );
    assert_eq!(
        frozen_track.plugins.get(&3).map(|p| p.suspend_mode),
        Some(PluginSuspendMode::SkippedByScope)
    );
    assert_eq!(
        frozen_track
            .automation_lanes
            .get(&1)
            .map(|l| l.locked_by_freeze),
        Some(true)
    );
    assert_eq!(
        frozen_track
            .automation_lanes
            .get(&2)
            .map(|l| l.locked_by_freeze),
        Some(false)
    );

    let unfreeze_op = coord
        .unfreeze_track(TrackId(1), UnfreezeMode::RestoreExactSnapshot)
        .map_err(|e| e.to_string())?;
    assert_eq!(unfreeze_op.direction, StemSwapDirection::FrozenToLive);
    assert_eq!(unfreeze_op.latency_after_samples, 384);
    assert_eq!(unfreeze_op.plugin_verifications.len(), 3);
    assert!(unfreeze_op.plugin_verifications.iter().all(|v| v.is_ok()));

    let restored = coord.track(TrackId(1)).map_err(|e| e.to_string())?;
    assert_eq!(restored.freeze_state, FreezeState::Live);
    assert_eq!(restored.plugins.get(&2).map(|p| p.bypassed), Some(true));
    assert_eq!(restored.plugins.get(&0).map(|p| p.enabled), Some(true));
    assert_eq!(
        restored
            .automation_lanes
            .get(&1)
            .map(|l| l.locked_by_freeze),
        Some(false)
    );
    Ok(())
}

#[test]
fn test_partial_slot_freeze_and_post_fader_send_mute() -> Result<(), String> {
    let mut cfg = FreezeEngineConfig::default_config();
    cfg.unload_plugins_instead_of_suspend = true;
    let mut coord = TrackFreezeCoordinator::new(cfg).map_err(|e| e.to_string())?;
    let track = make_sample_track(2, "节奏吉他", TrackKind::Audio);
    coord.register_track(track).map_err(|e| e.to_string())?;

    let op = coord
        .freeze_track(
            TrackId(2),
            FreezeScope::UpToSlot(0),
            &[],
            None,
            -3000,
            -78_000,
        )
        .map_err(|e| e.to_string())?;
    assert_eq!(op.latency_before_samples, 384);
    assert_eq!(op.latency_after_samples, 256);
    assert_eq!(op.cpu_saved_bps, 1200);

    let t = coord.track(TrackId(2)).map_err(|e| e.to_string())?;
    assert_eq!(
        t.plugins.get(&0).map(|p| p.suspend_mode),
        Some(PluginSuspendMode::UnloadedWithSnapshot)
    );
    assert_eq!(
        t.plugins.get(&1).map(|p| p.suspend_mode),
        Some(PluginSuspendMode::SkippedByScope)
    );
    assert_eq!(t.sends.get(&SendId(10)).map(|s| s.muted), Some(false));

    coord
        .unfreeze_track(TrackId(2), UnfreezeMode::RestoreExactSnapshot)
        .map_err(|e| e.to_string())?;
    let post_op = coord
        .freeze_track(
            TrackId(2),
            FreezeScope::PostFaderStem,
            &[],
            None,
            -2800,
            -79_000,
        )
        .map_err(|e| e.to_string())?;
    assert_eq!(post_op.next_state, FreezeState::Frozen);
    let post_track = coord.track(TrackId(2)).map_err(|e| e.to_string())?;
    assert_eq!(
        post_track.sends.get(&SendId(10)).map(|s| s.muted),
        Some(true)
    );
    assert_eq!(
        post_track
            .automation_lanes
            .get(&2)
            .map(|l| l.locked_by_freeze),
        Some(true)
    );

    coord
        .unfreeze_track(TrackId(2), UnfreezeMode::RestoreBypassedForReview)
        .map_err(|e| e.to_string())?;
    let review_track = coord.track(TrackId(2)).map_err(|e| e.to_string())?;
    assert_eq!(review_track.plugins.get(&0).map(|p| p.bypassed), Some(true));
    assert_eq!(
        review_track.sends.get(&SendId(10)).map(|s| s.muted),
        Some(false)
    );
    Ok(())
}

#[test]
fn test_tail_trim_policies_and_block_alignment() -> Result<(), String> {
    let frames = vec![
        EnvelopeFrame {
            sample_offset: 0,
            peak_abs_permille: 500,
            rms_dbfs_milli: -12_000,
        },
        EnvelopeFrame {
            sample_offset: 10_000,
            peak_abs_permille: 15,
            rms_dbfs_milli: -74_000,
        },
        EnvelopeFrame {
            sample_offset: 16_000,
            peak_abs_permille: 8,
            rms_dbfs_milli: -81_000,
        },
    ];

    let mut cfg = TailTrimConfig::default_studio(48_000);
    cfg.policy = TailTrimPolicy::EnergyThresholdTrim;
    cfg.min_silence_hold_samples = 4_800;
    cfg.align_to_block_samples = 512;
    cfg.fade_out_samples = 1_024;
    cfg.fade_curve = FadeCurveShape::EqualPower;
    let plan = compute_tail_trim_plan(480_000, 96_000, &frames, &cfg).map_err(|e| e.to_string())?;
    assert_eq!(plan.below_threshold_at_sample, Some(10_000));
    assert_eq!(plan.recommended_tail_samples, 10_240);
    assert!(plan.aligned_to_block);
    assert_eq!(plan.applied_fade_samples, 1_024);
    assert_eq!(plan.trimmed_samples, 96_000 - 10_240);

    cfg.policy = TailTrimPolicy::HardCutAtRegionEnd;
    let hard = compute_tail_trim_plan(480_000, 96_000, &frames, &cfg).map_err(|e| e.to_string())?;
    assert_eq!(hard.recommended_tail_samples, 0);
    assert_eq!(hard.final_end_sample, 480_000);

    cfg.policy = TailTrimPolicy::FixedExtraTail;
    cfg.fixed_extra_tail_samples = 900_000;
    cfg.max_tail_samples = 200_000;
    let capped =
        compute_tail_trim_plan(480_000, 96_000, &frames, &cfg).map_err(|e| e.to_string())?;
    assert!(capped.hit_max_cap);
    assert_eq!(capped.recommended_tail_samples, 200_000);
    Ok(())
}

#[test]
fn test_record_armed_protection_and_auto_disarm() -> Result<(), String> {
    let cfg = FreezeEngineConfig::default_config();
    let mut coord = TrackFreezeCoordinator::new(cfg).map_err(|e| e.to_string())?;
    let mut track = make_sample_track(3, "人声主唱", TrackKind::Audio);
    track.record_armed = true;
    track.input_monitoring = true;
    coord.register_track(track).map_err(|e| e.to_string())?;

    let err = coord.freeze_track(
        TrackId(3),
        FreezeScope::FullInsertChain,
        &[],
        None,
        -1000,
        -75_000,
    );
    assert!(matches!(
        err,
        Err(FreezeSpecError::RecordArmedBlocked { .. })
    ));

    let mut auto_cfg = FreezeEngineConfig::default_config();
    auto_cfg.auto_disarm_on_freeze = true;
    let mut coord2 = TrackFreezeCoordinator::new(auto_cfg).map_err(|e| e.to_string())?;
    let mut track2 = make_sample_track(4, "人声和声", TrackKind::Audio);
    track2.record_armed = true;
    track2.input_monitoring = true;
    coord2.register_track(track2).map_err(|e| e.to_string())?;
    coord2
        .freeze_track(
            TrackId(4),
            FreezeScope::FullInsertChain,
            &[],
            None,
            -1000,
            -75_000,
        )
        .map_err(|e| e.to_string())?;
    let updated = coord2.track(TrackId(4)).map_err(|e| e.to_string())?;
    assert!(!updated.record_armed);
    assert!(!updated.input_monitoring);
    Ok(())
}

#[test]
fn test_source_modified_refresh_and_missing_stem_audit() -> Result<(), String> {
    let cfg = FreezeEngineConfig::default_config();
    let mut coord = TrackFreezeCoordinator::new(cfg).map_err(|e| e.to_string())?;
    coord
        .register_track(make_sample_track(10, "钢琴伴奏", TrackKind::Instrument))
        .map_err(|e| e.to_string())?;
    coord
        .register_track(make_sample_track(11, "弦乐群", TrackKind::Instrument))
        .map_err(|e| e.to_string())?;

    coord
        .freeze_track(
            TrackId(10),
            FreezeScope::FullInsertChain,
            &[],
            None,
            -2000,
            -77_000,
        )
        .map_err(|e| e.to_string())?;
    coord
        .freeze_track(
            TrackId(11),
            FreezeScope::FullInsertChain,
            &[],
            None,
            -2200,
            -76_000,
        )
        .map_err(|e| e.to_string())?;

    let dirty_state = coord
        .mark_source_modified(TrackId(10), TrackSourceHash(999_999))
        .map_err(|e| e.to_string())?;
    assert_eq!(dirty_state, FreezeState::DirtySourceModified);
    coord
        .mark_stem_missing(TrackId(11))
        .map_err(|e| e.to_string())?;

    let audit = coord.export_audit_report();
    assert_eq!(audit.total_tracks, 2);
    assert_eq!(audit.frozen_tracks, 2);
    assert_eq!(audit.dirty_tracks, 1);
    assert_eq!(audit.missing_stem_tracks, 1);
    assert!(
        audit
            .findings
            .iter()
            .any(|f| f.severity == AuditSeverity::Warning)
    );
    assert!(
        audit
            .findings
            .iter()
            .any(|f| f.severity == AuditSeverity::Critical)
    );

    let refresh_op = coord
        .refresh_frozen_stem(TrackId(10), &[], None, -1900, -79_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(refresh_op.direction, StemSwapDirection::RefreshStemInPlace);
    assert_eq!(refresh_op.next_state, FreezeState::Frozen);
    assert!(coord.render_summary_zh().contains("工程轨道冻结审计报告"));
    Ok(())
}

#[test]
fn test_tampered_snapshot_checksum_blocks_unfreeze() -> Result<(), String> {
    let cfg = FreezeEngineConfig::default_config();
    let mut coord = TrackFreezeCoordinator::new(cfg).map_err(|e| e.to_string())?;
    coord
        .register_track(make_sample_track(20, "低音贝斯", TrackKind::Audio))
        .map_err(|e| e.to_string())?;
    coord
        .freeze_track(
            TrackId(20),
            FreezeScope::FullInsertChain,
            &[],
            None,
            -1800,
            -80_000,
        )
        .map_err(|e| e.to_string())?;

    coord.tamper_snapshot_checksum_for_test(TrackId(20), 0xdead_beef_cafe_babe);
    let err = coord.unfreeze_track(TrackId(20), UnfreezeMode::RestoreExactSnapshot);
    assert!(matches!(err, Err(FreezeSpecError::ChecksumMismatch { .. })));
    Ok(())
}

#[test]
fn test_stem_byte_estimation_and_non_freezable_track_kind() -> Result<(), String> {
    let mut cfg = FreezeEngineConfig::default_config();
    cfg.bit_depth = BitDepthFormat::Float64;
    let mut coord = TrackFreezeCoordinator::new(cfg).map_err(|e| e.to_string())?;
    let vca = make_sample_track(30, "鼓组VCA", TrackKind::Vca);
    coord.register_track(vca).map_err(|e| e.to_string())?;
    let err = coord.freeze_track(
        TrackId(30),
        FreezeScope::FullInsertChain,
        &[],
        None,
        0,
        -80_000,
    );
    assert!(matches!(
        err,
        Err(FreezeSpecError::TrackKindNotFreezable { .. })
    ));

    let audio = make_sample_track(31, "底鼓分轨", TrackKind::Audio);
    coord.register_track(audio).map_err(|e| e.to_string())?;
    let op = coord
        .freeze_track(
            TrackId(31),
            FreezeScope::FullInsertChain,
            &[],
            None,
            -1200,
            -82_000,
        )
        .map_err(|e| e.to_string())?;
    let art = coord.stem(op.stem_id).map_err(|e| e.to_string())?;
    assert_eq!(art.bit_depth, BitDepthFormat::Float64);
    assert_eq!(art.bytes_estimated, art.total_rendered_samples() * 8 * 2);
    art.verify_checksum().map_err(|e| e.to_string())?;
    Ok(())
}
