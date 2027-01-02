use super::*;

fn sample_format() -> AudioFormatSpec {
    AudioFormatSpec {
        sample_rate_hz: 48_000,
        bit_depth: 32,
        channels: 2,
        block_size: 256,
        tail_samples: 4_096,
    }
}

fn sample_track(id: u64, source_hash: u64) -> TrackRenderInput {
    let mut parameters = BTreeMap::new();
    parameters.insert(1, 500);
    parameters.insert(2, -120);
    TrackRenderInput {
        track_id: TrackId(id),
        format: sample_format(),
        clips: vec![ClipSnapshot {
            clip_id: ClipId(id * 10 + 1),
            start_sample: 0,
            duration_samples: 48_000,
            gain_milli_db: 0,
            muted: false,
            source_hash,
        }],
        plugins: vec![PluginSnapshot {
            plugin_id: PluginId(id * 100 + 1),
            version_tag: String::from("1.2.0"),
            bypassed: false,
            preset_hash: 0xAA55,
            parameters,
        }],
        automation: vec![AutomationPoint {
            sample_pos: 1_024,
            param_id: 1,
            value_scaled: 750,
        }],
        routing_send_digest: 0x1234,
        freeze_boundary_sample: 96_000,
        tail_policy_ms: 250,
    }
}

#[test]
fn fingerprint_is_deterministic_across_clip_and_automation_order() {
    let mut a = sample_track(1, 0x1111);
    a.clips.push(ClipSnapshot {
        clip_id: ClipId(12),
        start_sample: 10_000,
        duration_samples: 5_000,
        gain_milli_db: -300,
        muted: false,
        source_hash: 0x2222,
    });
    a.automation.push(AutomationPoint {
        sample_pos: 512,
        param_id: 2,
        value_scaled: 100,
    });

    let mut b = a.clone();
    b.clips.reverse();
    b.automation.reverse();

    let fp_a = compute_track_local_fingerprint(&a);
    let fp_b = compute_track_local_fingerprint(&b);
    assert_eq!(fp_a, fp_b);
}

#[test]
fn format_validation_rejects_invalid_specs_with_chinese_errors() {
    let mut bad_rate = sample_format();
    bad_rate.sample_rate_hz = 0;
    let err = bad_rate.validate().err().map(|e| e.to_string());
    assert!(err.as_deref().is_some_and(|s| s.contains("采样率无效")));

    let mut bad_bits = sample_format();
    bad_bits.bit_depth = 8;
    let err = bad_bits.validate().err().map(|e| e.to_string());
    assert!(err.as_deref().is_some_and(|s| s.contains("位深无效")));

    let mut bad_ch = sample_format();
    bad_ch.channels = 0;
    let err = bad_ch.validate().err().map(|e| e.to_string());
    assert!(err.as_deref().is_some_and(|s| s.contains("声道数无效")));

    let mut bad_block = sample_format();
    bad_block.block_size = 0;
    let err = bad_block.validate().err().map(|e| e.to_string());
    assert!(err.as_deref().is_some_and(|s| s.contains("块大小无效")));
}

#[test]
fn sidechain_graph_detects_self_loop_and_cycle() {
    let mut graph = SidechainDependencyGraph::new();
    let self_err = graph.add_edge(SidechainEdge {
        source_track: TrackId(1),
        target_track: TrackId(1),
        target_plugin: PluginId(9),
        bus_channel_offset: 2,
        pre_fader: true,
    });
    assert!(matches!(
        self_err,
        Err(FreezeCacheError::SidechainSelfLoop(TrackId(1)))
    ));

    assert!(
        graph
            .add_edge(SidechainEdge {
                source_track: TrackId(1),
                target_track: TrackId(2),
                target_plugin: PluginId(20),
                bus_channel_offset: 2,
                pre_fader: true,
            })
            .is_ok()
    );
    assert!(
        graph
            .add_edge(SidechainEdge {
                source_track: TrackId(2),
                target_track: TrackId(3),
                target_plugin: PluginId(30),
                bus_channel_offset: 2,
                pre_fader: false,
            })
            .is_ok()
    );

    let cycle_err = graph.add_edge(SidechainEdge {
        source_track: TrackId(3),
        target_track: TrackId(1),
        target_plugin: PluginId(10),
        bus_channel_offset: 2,
        pre_fader: true,
    });
    assert!(matches!(
        cycle_err,
        Err(FreezeCacheError::SidechainCycleDetected(_))
    ));
    assert_eq!(graph.edge_count(), 2);
}

#[test]
fn sidechain_upstream_change_penetrates_and_invalidates_downstream() {
    let mut registry = FreezeCacheRegistry::new();
    assert!(registry.upsert_track_input(sample_track(1, 0xAAAA)).is_ok());
    assert!(registry.upsert_track_input(sample_track(2, 0xBBBB)).is_ok());
    assert!(registry.upsert_track_input(sample_track(3, 0xCCCC)).is_ok());

    assert!(
        registry
            .add_sidechain_edge(SidechainEdge {
                source_track: TrackId(1),
                target_track: TrackId(2),
                target_plugin: PluginId(201),
                bus_channel_offset: 2,
                pre_fader: true,
            })
            .is_ok()
    );
    assert!(
        registry
            .add_sidechain_edge(SidechainEdge {
                source_track: TrackId(2),
                target_track: TrackId(3),
                target_plugin: PluginId(301),
                bus_channel_offset: 2,
                pre_fader: false,
            })
            .is_ok()
    );

    assert!(
        registry
            .freeze_track(TrackId(1), CacheArtifactId(101), 1_024, 10)
            .is_ok()
    );
    assert!(
        registry
            .freeze_track(TrackId(2), CacheArtifactId(102), 2_048, 11)
            .is_ok()
    );
    assert!(
        registry
            .freeze_track(TrackId(3), CacheArtifactId(103), 4_096, 12)
            .is_ok()
    );

    let updated_kick = sample_track(1, 0xDDDD);
    assert!(registry.upsert_track_input(updated_kick).is_ok());

    let mut dirty = BTreeSet::new();
    dirty.insert(TrackId(1));
    let reports = match registry.propagate_invalidation(&dirty) {
        Ok(val) => val,
        Err(e) => {
            assert!(false, "不应失败: {e}");
            return;
        }
    };
    assert_eq!(reports.len(), 3);
    assert_eq!(registry.track_state(TrackId(1)), Some(FreezeState::Stale));
    assert_eq!(registry.track_state(TrackId(2)), Some(FreezeState::Stale));
    assert_eq!(registry.track_state(TrackId(3)), Some(FreezeState::Stale));

    let report_t3 = reports.get(&TrackId(3));
    assert!(report_t3.is_some_and(|r| {
        r.reasons
            .contains(&InvalidationReason::SidechainUpstreamChanged(TrackId(1)))
    }));
}

#[test]
fn unfreeze_marks_orphan_and_disk_reclamation_respects_grace_and_pins() {
    let mut registry = FreezeCacheRegistry::new();
    assert!(registry.upsert_track_input(sample_track(1, 0x1001)).is_ok());
    assert!(registry.upsert_track_input(sample_track(2, 0x1002)).is_ok());
    assert!(registry.upsert_track_input(sample_track(3, 0x1003)).is_ok());

    assert!(
        registry
            .freeze_track(TrackId(1), CacheArtifactId(1), 500, 10)
            .is_ok()
    );
    assert!(
        registry
            .freeze_track(TrackId(2), CacheArtifactId(2), 600, 20)
            .is_ok()
    );
    assert!(
        registry
            .freeze_track(TrackId(3), CacheArtifactId(3), 700, 30)
            .is_ok()
    );

    assert!(registry.pin_artifact(CacheArtifactId(2)).is_ok());
    assert!(registry.unfreeze_track(TrackId(1), 40).is_ok());
    assert_eq!(registry.track_state(TrackId(1)), Some(FreezeState::Live));
    assert_eq!(
        registry.artifact(CacheArtifactId(1)).map(|r| r.state),
        Some(FreezeState::Orphaned)
    );

    let policy = DiskQuotaPolicy {
        soft_limit_bytes: 1_000,
        hard_limit_bytes: 1_200,
        orphan_grace_ticks: 50,
        max_retained_stale_per_track: 0,
        keep_latest_frozen_always: false,
    };

    let early_plan = match registry.plan_disk_reclamation(&policy, 60) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "不应失败: {e}");
            return;
        }
    };
    let evicted_early = early_plan
        .decisions
        .iter()
        .filter(|d| d.action == ReclamationAction::EvictOrphan)
        .count();
    assert_eq!(evicted_early, 0);

    let late_plan = match registry.plan_disk_reclamation(&policy, 120) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "不应失败: {e}");
            return;
        }
    };
    assert!(late_plan.meets_hard_limit);
    assert!(
        late_plan
            .decisions
            .iter()
            .any(|d| d.artifact_id == CacheArtifactId(1)
                && d.action == ReclamationAction::EvictOrphan)
    );
    assert!(
        late_plan
            .decisions
            .iter()
            .any(|d| d.artifact_id == CacheArtifactId(2) && d.action == ReclamationAction::Keep)
    );

    let reclaimed = registry.apply_reclamation_plan(&late_plan);
    assert!(reclaimed.is_ok_and(|bytes| bytes >= 500));
    assert!(registry.artifact(CacheArtifactId(1)).is_none());
    assert!(registry.artifact(CacheArtifactId(2)).is_some());
}

#[test]
fn integrity_check_and_input_diff_cover_all_reasons() {
    let mut registry = FreezeCacheRegistry::new();
    let base = sample_track(10, 0x7777);
    assert!(registry.upsert_track_input(base.clone()).is_ok());
    let fp = match registry.freeze_track(TrackId(10), CacheArtifactId(90), 8_192, 1) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "不应失败: {e}");
            return;
        }
    };
    let record = match registry.artifact(CacheArtifactId(90)) {
        Some(r) => r.clone(),
        None => {
            assert!(false, "产物应存在");
            return;
        }
    };
    assert!(verify_artifact_integrity(&record, fp, 8_192).is_ok());
    let mismatch = verify_artifact_integrity(&record, CacheFingerprint(fp.0 ^ 1), 4_096);
    assert!(mismatch.is_err_and(|set| {
        set.contains(&InvalidationReason::ChecksumMismatch)
            && set.contains(&InvalidationReason::ByteSizeMismatch)
    }));

    let mut next = base.clone();
    next.format.sample_rate_hz = 96_000;
    next.clips[0].gain_milli_db = 100;
    next.plugins[0].bypassed = true;
    next.automation[0].value_scaled = 999;
    next.freeze_boundary_sample = 120_000;
    let diff = diff_render_inputs(&base, &next);
    assert!(diff.contains(&InvalidationReason::FormatChanged));
    assert!(diff.contains(&InvalidationReason::ClipContentChanged));
    assert!(diff.contains(&InvalidationReason::PluginChainChanged));
    assert!(diff.contains(&InvalidationReason::AutomationChanged));
    assert!(diff.contains(&InvalidationReason::BoundaryChanged));
}

#[test]
fn lru_eviction_and_stats_snapshot_work_as_designed() {
    let mut registry = FreezeCacheRegistry::new();
    assert!(registry.upsert_track_input(sample_track(1, 1)).is_ok());
    assert!(registry.upsert_track_input(sample_track(2, 2)).is_ok());
    assert!(registry.upsert_track_input(sample_track(3, 3)).is_ok());
    assert!(
        registry
            .freeze_track(TrackId(1), CacheArtifactId(11), 1_000, 10)
            .is_ok()
    );
    assert!(
        registry
            .freeze_track(TrackId(2), CacheArtifactId(12), 1_000, 20)
            .is_ok()
    );
    assert!(
        registry
            .freeze_track(TrackId(3), CacheArtifactId(13), 1_000, 30)
            .is_ok()
    );
    assert!(registry.touch_artifact(CacheArtifactId(11), 50).is_ok());

    let stats = registry.stats_snapshot();
    assert_eq!(stats.total_artifacts, 3);
    assert_eq!(stats.frozen_tracks, 3);
    assert_eq!(stats.total_bytes, 3_000);

    let policy = DiskQuotaPolicy {
        soft_limit_bytes: 1_500,
        hard_limit_bytes: 2_000,
        orphan_grace_ticks: 0,
        max_retained_stale_per_track: 0,
        keep_latest_frozen_always: false,
    };
    let plan = match registry.plan_disk_reclamation(&policy, 100) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "不应失败: {e}");
            return;
        }
    };
    assert!(plan.decisions.iter().any(|d| {
        d.artifact_id == CacheArtifactId(12) && d.action == ReclamationAction::EvictLruFrozen
    }));
    assert!(
        plan.decisions.iter().any(|d| {
            d.artifact_id == CacheArtifactId(11) && d.action == ReclamationAction::Keep
        })
    );
    assert!(plan.meets_hard_limit);

    let invalid_policy = DiskQuotaPolicy {
        soft_limit_bytes: 2_000,
        hard_limit_bytes: 1_000,
        orphan_grace_ticks: 0,
        max_retained_stale_per_track: 0,
        keep_latest_frozen_always: true,
    };
    assert!(matches!(
        registry.plan_disk_reclamation(&invalid_policy, 100),
        Err(FreezeCacheError::InvalidQuotaPolicy { .. })
    ));
}

#[test]
fn staleness_evaluation_and_edge_removal_update_state() {
    let mut registry = FreezeCacheRegistry::new();
    assert!(registry.upsert_track_input(sample_track(1, 10)).is_ok());
    assert!(registry.upsert_track_input(sample_track(2, 20)).is_ok());
    let edge = SidechainEdge {
        source_track: TrackId(1),
        target_track: TrackId(2),
        target_plugin: PluginId(201),
        bus_channel_offset: 2,
        pre_fader: true,
    };
    assert!(registry.add_sidechain_edge(edge.clone()).is_ok());
    assert!(
        registry
            .freeze_track(TrackId(2), CacheArtifactId(200), 2_048, 5)
            .is_ok()
    );
    assert!(
        registry
            .evaluate_track_staleness(TrackId(2))
            .is_ok_and(|r| r.is_none())
    );
    assert!(registry.remove_sidechain_edge(&edge));
    let report = registry.evaluate_track_staleness(TrackId(2));
    assert!(report.is_ok_and(|r| r.is_some()));
    assert_eq!(registry.track_state(TrackId(2)), Some(FreezeState::Stale));
}
