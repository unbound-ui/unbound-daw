use std::collections::{BTreeMap, BTreeSet};

use super::{
    ArtifactCacheState, AutomationLaneDigest, AutomationLaneId, ChannelLayout, ClipDigest, ClipId,
    DependencyEdgeKind, DirtyChangeEvent, DirtyChangeKind, FreezeArtifactId,
    FreezeDependencyCoordinator, FreezeDepthMode, FreezeSpecError, FrozenTrackRuntimeRecord,
    InvalidationScope, PluginInstanceId, PluginTailCategory, PluginTailProfile, SampleRateHz,
    SendBusId, SessionRevision, TailBudgetPolicy, TailBudgetRequest, TailBudgetWarning,
    TailDecayProbe, TailMeasurementMode, TailProbeDecision, TailTruncationPolicy,
    TrackFreezeSnapshot, TrackId, compute_snapshot_fingerprint, compute_tail_budget_plan,
    diff_snapshots_for_invalidation, evaluate_single_change,
};

fn sample_plugin(
    id: u64,
    slot_index: u16,
    is_post_fader: bool,
    category: PluginTailCategory,
    reported_tail_ms: u32,
    estimated_rt60_ms: u32,
    latency_samples: u32,
) -> PluginTailProfile {
    PluginTailProfile {
        plugin_id: PluginInstanceId(id),
        slot_index,
        is_post_fader,
        category,
        reported_tail_ms,
        estimated_rt60_ms,
        feedback_ratio_permille: 400,
        latency_samples,
        bypassed: false,
        is_infinite_tail: false,
        state_digest: 0x1000 + id,
    }
}

fn sample_snapshot(track_id: u64, depth_mode: FreezeDepthMode) -> TrackFreezeSnapshot {
    let mut clips = BTreeMap::new();
    clips.insert(
        ClipId(1),
        ClipDigest {
            clip_id: ClipId(1),
            start_sample: 0,
            end_sample: 480_000,
            content_digest: 0xaaaa_1111,
        },
    );
    let mut automation_lanes = BTreeMap::new();
    automation_lanes.insert(
        AutomationLaneId(10),
        AutomationLaneDigest {
            lane_id: AutomationLaneId(10),
            target_slot_index: Some(0),
            targets_post_fader: false,
            targets_fader_or_pan: false,
            curve_digest: 0xbbbb_2222,
        },
    );
    automation_lanes.insert(
        AutomationLaneId(20),
        AutomationLaneDigest {
            lane_id: AutomationLaneId(20),
            target_slot_index: None,
            targets_post_fader: true,
            targets_fader_or_pan: true,
            curve_digest: 0xcccc_3333,
        },
    );
    let mut sends = BTreeMap::new();
    sends.insert(SendBusId(1), -6_000);

    TrackFreezeSnapshot {
        track_id: TrackId(track_id),
        revision: SessionRevision(1),
        sample_rate: SampleRateHz(48_000),
        channel_layout: ChannelLayout::Stereo,
        depth_mode,
        tail_policy_digest: TailBudgetPolicy::studio_default().policy_digest(),
        tempo_map_digest: 0x1234_5678,
        time_signature_digest: 0x8765_4321,
        clips,
        plugins: vec![
            sample_plugin(
                101,
                0,
                false,
                PluginTailCategory::AlgorithmicReverb,
                2_000,
                2_500,
                256,
            ),
            sample_plugin(102, 1, false, PluginTailCategory::DryProcessor, 0, 0, 128),
            sample_plugin(
                103,
                0,
                true,
                PluginTailCategory::DelayLine,
                1_500,
                1_200,
                64,
            ),
        ],
        automation_lanes,
        sidechain_sources: BTreeSet::new(),
        upstream_child_tracks: BTreeSet::new(),
        fader_gain_millidb: 0,
        pan_permille: 0,
        post_freeze_sends: sends,
    }
}

#[test]
fn tail_budget_hybrid_plan_and_depth_filtering() {
    let policy = TailBudgetPolicy::studio_default();
    let req = TailBudgetRequest {
        track_id: TrackId(1),
        sample_rate: SampleRateHz(48_000),
        channel_layout: ChannelLayout::Stereo,
        depth_mode: FreezeDepthMode::PreFaderInserts,
        content_start_sample: 0,
        content_end_sample: 480_000,
        instrument_release_tail_ms: 300,
        plugins: vec![
            sample_plugin(
                10,
                0,
                false,
                PluginTailCategory::AlgorithmicReverb,
                2_000,
                2_400,
                512,
            ),
            sample_plugin(
                11,
                1,
                false,
                PluginTailCategory::DryProcessor,
                9_000,
                9_000,
                128,
            ),
            sample_plugin(
                12,
                0,
                true,
                PluginTailCategory::ConvolutionReverb,
                8_000,
                8_000,
                1_024,
            ),
        ],
    };

    let plan = match compute_tail_budget_plan(&req, &policy) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "意外失败：{}", err);
            return;
        }
    };

    assert_eq!(
        plan.frozen_plugin_ids,
        vec![PluginInstanceId(10), PluginInstanceId(11)]
    );
    assert_eq!(plan.pdc_preroll_samples, 640);
    assert!(!plan.capped);
    assert_eq!(plan.overflow_ms, 0);
    assert_eq!(plan.budgeted_tail_ms, 3_580);
    assert_eq!(plan.tail_samples, 171_840);
    assert_eq!(plan.render_end_sample, 651_840);
    assert_eq!(plan.estimated_disk_bytes, 651_840 * 2 * 4);
}

#[test]
fn tail_budget_cap_truncation_and_infinite_tail_policies() {
    let mut cap_policy = TailBudgetPolicy::live_tight_budget();
    cap_policy.mode = TailMeasurementMode::PluginReportedPlusMargin;
    cap_policy.max_tail_ms = 3_000;
    cap_policy.fade_out_ms = 100;

    let mut infinite_plugin =
        sample_plugin(77, 0, false, PluginTailCategory::InfiniteHold, 0, 0, 64);
    infinite_plugin.is_infinite_tail = true;

    let req = TailBudgetRequest {
        track_id: TrackId(2),
        sample_rate: SampleRateHz(48_000),
        channel_layout: ChannelLayout::Stereo,
        depth_mode: FreezeDepthMode::PreFaderInserts,
        content_start_sample: 0,
        content_end_sample: 96_000,
        instrument_release_tail_ms: 0,
        plugins: vec![infinite_plugin],
    };

    let capped_plan = match compute_tail_budget_plan(&req, &cap_policy) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "上限截断策略不应失败：{}", err);
            return;
        }
    };
    assert!(capped_plan.capped);
    assert_eq!(capped_plan.budgeted_tail_ms, 3_000);
    assert_eq!(capped_plan.fade_out_samples, 4_800);
    assert!(capped_plan.warnings.iter().any(|w| matches!(
        w,
        TailBudgetWarning::InfiniteTailCapped {
            plugin_id: PluginInstanceId(77),
            applied_cap_ms: 3_000
        }
    )));

    let mut reject_policy = cap_policy;
    reject_policy.truncation = TailTruncationPolicy::RejectOverflow;
    let rejected = compute_tail_budget_plan(&req, &reject_policy);
    assert!(matches!(
        rejected,
        Err(FreezeSpecError::InfiniteTailRejected {
            track_id: TrackId(2),
            plugin_id: PluginInstanceId(77)
        })
    ));
}

#[test]
fn tail_budget_headroom_extension_and_disk_quota_guard() {
    let mut policy = TailBudgetPolicy::mastering_long_reverb();
    policy.max_tail_ms = 5_000;
    policy.emergency_headroom_ms = 2_000;
    policy.mode = TailMeasurementMode::PluginReportedPlusMargin;
    policy.safety_margin_ms = 200;

    let req = TailBudgetRequest {
        track_id: TrackId(3),
        sample_rate: SampleRateHz(96_000),
        channel_layout: ChannelLayout::Surround51,
        depth_mode: FreezeDepthMode::PreFaderInserts,
        content_start_sample: 0,
        content_end_sample: 960_000,
        instrument_release_tail_ms: 0,
        plugins: vec![sample_plugin(
            20,
            0,
            false,
            PluginTailCategory::ConvolutionReverb,
            6_000,
            4_000,
            256,
        )],
    };

    let plan = match compute_tail_budget_plan(&req, &policy) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "应急余量内延伸不应失败：{}", err);
            return;
        }
    };
    assert!(!plan.capped);
    assert_eq!(plan.budgeted_tail_ms, 6_200);
    assert!(plan.warnings.iter().any(|w| matches!(
        w,
        TailBudgetWarning::TailExtendedIntoHeadroom {
            required_tail_ms: 6_200,
            extended_tail_ms: 6_200
        }
    )));

    policy.max_disk_bytes_per_track = 100_000;
    let disk_err = compute_tail_budget_plan(&req, &policy);
    assert!(matches!(
        disk_err,
        Err(FreezeSpecError::DiskBudgetExceeded {
            track_id: TrackId(3),
            ..
        })
    ));
}

#[test]
fn tail_decay_probe_detects_silence_and_cap_fadeout() {
    let mut policy = TailBudgetPolicy::studio_default();
    policy.mode = TailMeasurementMode::FixedDurationMs;
    policy.fixed_tail_ms = 1_000;
    policy.silence_threshold_db_tenths = -720;
    policy.silence_hold_ms = 200;
    policy.fade_out_ms = 100;

    let req = TailBudgetRequest {
        track_id: TrackId(4),
        sample_rate: SampleRateHz(48_000),
        channel_layout: ChannelLayout::Stereo,
        depth_mode: FreezeDepthMode::InstrumentOnly,
        content_start_sample: 0,
        content_end_sample: 48_000,
        instrument_release_tail_ms: 0,
        plugins: Vec::new(),
    };
    let plan = match compute_tail_budget_plan(&req, &policy) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "构造计划失败：{}", err);
            return;
        }
    };

    let mut probe = match TailDecayProbe::from_plan(&plan, &policy) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "构造探测器失败：{}", err);
            return;
        }
    };

    let step1 = probe.feed_block(4_800, -300);
    assert_eq!(
        step1,
        Ok(TailProbeDecision::ContinueTail {
            rendered_tail_samples: 4_800,
            consecutive_silent_samples: 0
        })
    );
    let step2 = probe.feed_block(4_800, -800);
    assert_eq!(
        step2,
        Ok(TailProbeDecision::ContinueTail {
            rendered_tail_samples: 9_600,
            consecutive_silent_samples: 4_800
        })
    );
    let step3 = probe.feed_block(4_800, -820);
    assert_eq!(
        step3,
        Ok(TailProbeDecision::CompleteSilenceReached {
            trimmed_tail_samples: 14_400
        })
    );
    assert!(probe.is_completed());
    assert!(matches!(
        probe.feed_block(4_800, -900),
        Err(FreezeSpecError::InvalidProbeBlock { .. })
    ));
}

#[test]
fn snapshot_fingerprint_ignores_post_freeze_controls() {
    let base = sample_snapshot(10, FreezeDepthMode::PreFaderInserts);
    let mut live_tweaked = base.clone();
    live_tweaked.fader_gain_millidb = -9_500;
    live_tweaked.pan_permille = 350;
    live_tweaked.post_freeze_sends.insert(SendBusId(2), -12_000);
    if let Some(post_plugin) = live_tweaked.plugins.get_mut(2) {
        post_plugin.state_digest = 0xdead_beef;
    }

    let diff_live = diff_snapshots_for_invalidation(&base, &live_tweaked);
    assert_eq!(diff_live, Ok(InvalidationScope::NoInvalidation));

    let mut clip_edited = base.clone();
    if let Some(clip) = clip_edited.clips.get_mut(&ClipId(1)) {
        clip.content_digest = 0x9999_8888;
    }
    assert_eq!(
        diff_snapshots_for_invalidation(&base, &clip_edited),
        Ok(InvalidationScope::PartialRegionRerender)
    );

    let mut plugin_edited = base.clone();
    if let Some(plugin) = plugin_edited.plugins.get_mut(0) {
        plugin.state_digest = 0x7777_6666;
    }
    assert_eq!(
        diff_snapshots_for_invalidation(&base, &plugin_edited),
        Ok(InvalidationScope::FullTrackRerender)
    );

    let mut rate_changed = base.clone();
    rate_changed.sample_rate = SampleRateHz(96_000);
    assert_eq!(
        diff_snapshots_for_invalidation(&base, &rate_changed),
        Ok(InvalidationScope::UnfreezeRequired)
    );
}

#[test]
fn single_change_partial_vs_full_threshold_and_boundary_isolation() {
    let small_clip_edit = DirtyChangeEvent {
        track_id: TrackId(10),
        revision: SessionRevision(2),
        kind: DirtyChangeKind::ClipEdited {
            clip_id: ClipId(1),
            start_sample: 10_000,
            end_sample: 20_000,
        },
    };
    let dec_small = match evaluate_single_change(
        FreezeDepthMode::PreFaderInserts,
        4_000,
        480_000,
        400,
        &small_clip_edit,
    ) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "局部编辑判定失败：{}", err);
            return;
        }
    };
    assert_eq!(dec_small.scope, InvalidationScope::PartialRegionRerender);
    assert_eq!(dec_small.dirty_ranges.ranges().len(), 1);
    assert_eq!(dec_small.dirty_ranges.ranges()[0].end_sample, 24_000);

    let huge_clip_edit = DirtyChangeEvent {
        track_id: TrackId(10),
        revision: SessionRevision(3),
        kind: DirtyChangeKind::ClipEdited {
            clip_id: ClipId(1),
            start_sample: 0,
            end_sample: 300_000,
        },
    };
    let dec_huge = match evaluate_single_change(
        FreezeDepthMode::PreFaderInserts,
        4_000,
        480_000,
        400,
        &huge_clip_edit,
    ) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "大范围编辑判定失败：{}", err);
            return;
        }
    };
    assert_eq!(dec_huge.scope, InvalidationScope::FullTrackRerender);

    let fader_event = DirtyChangeEvent {
        track_id: TrackId(10),
        revision: SessionRevision(4),
        kind: DirtyChangeKind::FaderOrPanAdjusted,
    };
    let dec_pre = evaluate_single_change(
        FreezeDepthMode::PreFaderInserts,
        4_000,
        480_000,
        400,
        &fader_event,
    );
    assert!(matches!(
        dec_pre,
        Ok(d) if d.scope == InvalidationScope::NoInvalidation
    ));
    let dec_full = evaluate_single_change(
        FreezeDepthMode::FullChannelStrip,
        4_000,
        480_000,
        400,
        &fader_event,
    );
    assert!(matches!(
        dec_full,
        Ok(d) if d.scope == InvalidationScope::FullTrackRerender
    ));
}

#[test]
fn coordinator_propagates_dirty_dependencies_and_rejects_cycles() {
    let mut coordinator = FreezeDependencyCoordinator::new(500, 10_000_000);

    for (tid, aid, disk) in [
        (1u64, 101u64, 4_000_000u64),
        (2, 102, 4_000_000),
        (3, 103, 4_000_000),
    ] {
        let snap = sample_snapshot(tid, FreezeDepthMode::PreFaderInserts);
        let fp = match compute_snapshot_fingerprint(&snap) {
            Ok(f) => f,
            Err(err) => {
                assert!(false, "指纹计算失败：{}", err);
                return;
            }
        };
        let reg = coordinator.register_frozen_track(FrozenTrackRuntimeRecord {
            track_id: TrackId(tid),
            artifact_id: FreezeArtifactId(aid),
            depth_mode: FreezeDepthMode::PreFaderInserts,
            tail_samples: 8_000,
            total_render_samples: 480_000,
            disk_bytes: disk,
            fingerprint: fp,
            last_verified_revision: SessionRevision(tid),
        });
        assert!(reg.is_ok());
    }

    assert!(
        coordinator
            .add_dependency(TrackId(1), TrackId(2), DependencyEdgeKind::SidechainFeed)
            .is_ok()
    );
    assert!(
        coordinator
            .add_dependency(TrackId(2), TrackId(3), DependencyEdgeKind::FolderBusChild)
            .is_ok()
    );

    let cycle_res =
        coordinator.add_dependency(TrackId(3), TrackId(1), DependencyEdgeKind::SidechainFeed);
    assert!(matches!(
        cycle_res,
        Err(FreezeSpecError::DependencyCycleDetected { .. })
    ));

    let events = vec![DirtyChangeEvent {
        track_id: TrackId(1),
        revision: SessionRevision(10),
        kind: DirtyChangeKind::ClipEdited {
            clip_id: ClipId(1),
            start_sample: 48_000,
            end_sample: 96_000,
        },
    }];
    let report = match coordinator.apply_change_events(&events) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "级联传播失败：{}", err);
            return;
        }
    };

    assert_eq!(
        report.affected_order,
        vec![TrackId(1), TrackId(2), TrackId(3)]
    );
    assert_eq!(
        coordinator.cache_state(TrackId(1)),
        Some(ArtifactCacheState::PartiallyDirty)
    );
    assert_eq!(
        coordinator.cache_state(TrackId(2)),
        Some(ArtifactCacheState::PartiallyDirty)
    );
    assert_eq!(
        coordinator.cache_state(TrackId(3)),
        Some(ArtifactCacheState::PartiallyDirty)
    );

    if let Some(d3) = report.decisions.get(&TrackId(3)) {
        assert_eq!(
            d3.dirty_ranges.ranges()[0].end_sample,
            96_000 + 8_000 + 8_000 + 8_000
        );
    } else {
        assert!(false, "下游轨道 3 应出现在级联失效决策中");
    }

    let audit_before = coordinator.audit_cache();
    assert!(audit_before.quota_exceeded);
    assert_eq!(audit_before.partially_dirty_count, 3);

    let eviction = coordinator.plan_stale_eviction();
    assert!(eviction.within_quota);
    assert_eq!(eviction.evicted_artifacts, vec![FreezeArtifactId(101)]);
    assert_eq!(eviction.reclaimed_bytes, 4_000_000);
    assert_eq!(eviction.remaining_bytes, 8_000_000);

    let audit_after = coordinator.audit_cache();
    assert!(!audit_after.quota_exceeded);
    assert_eq!(audit_after.evicted_count, 1);
    assert_eq!(audit_after.partially_dirty_count, 2);
}

#[test]
fn error_messages_are_simplified_chinese_and_validation_catches_bad_inputs() {
    let bad_sr = SampleRateHz(4_000).validate();
    match bad_sr {
        Err(err) => {
            let msg = err.to_string();
            assert!(msg.contains("采样率"));
        }
        Ok(_) => assert!(false, "非法采样率应返回错误"),
    }

    let mut bad_policy = TailBudgetPolicy::studio_default();
    bad_policy.bytes_per_sample = 5;
    match bad_policy.validate() {
        Err(err) => {
            let msg = err.to_string();
            assert!(msg.contains("每采样字节数"));
        }
        Ok(_) => assert!(false, "非法每采样字节数应返回错误"),
    }
}
