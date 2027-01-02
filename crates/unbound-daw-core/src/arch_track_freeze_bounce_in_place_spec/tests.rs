use super::*;

fn sample_plugin(
    index: usize,
    uid: &str,
    bypassed: bool,
    latency: u32,
    tail_ms: u32,
) -> PluginSlotDescriptor {
    PluginSlotDescriptor {
        slot_index: index,
        plugin_uid: uid.to_string(),
        preset_hash: 0x1000 + index as u64,
        parameter_digest: 0x2000 + index as u64,
        bypassed,
        latency_samples: latency,
        is_instrument: index == 0,
        has_sidechain_input: index == 1,
        tail_hint_ms: tail_ms,
        estimated_cpu_permille: 120,
    }
}

fn sample_send(id: &str, bus: &str, pre_fader: bool) -> SendRouteDescriptor {
    SendRouteDescriptor {
        send_id: id.to_string(),
        destination_bus_id: bus.to_string(),
        pre_fader,
        gain_millidb: -600,
        muted: false,
    }
}

fn sample_track(id: &str) -> TrackFreezeRecord {
    let range = match SampleRange::new(0, 48_000 * 4) {
        Ok(r) => r,
        Err(_) => SampleRange {
            start_sample: 0,
            end_sample: 0,
        },
    };
    let mut track = match TrackFreezeRecord::new(id.to_string(), 48_000, 2, 32, range) {
        Ok(t) => t,
        Err(_) => TrackFreezeRecord {
            track_id: id.to_string(),
            sample_rate_hz: 48_000,
            channels: 2,
            bit_depth: 32,
            state: FreezeState::Live,
            active_mode: None,
            active_slot_point: None,
            plugins: Vec::new(),
            sends: Vec::new(),
            suspended_plugin_slots: BTreeSet::new(),
            content_range: SampleRange {
                start_sample: 0,
                end_sample: 48_000 * 4,
            },
            fader_millidb: 0,
            pan_permille: 0,
            muted: false,
            current_dependencies: DependencyGraphSnapshot::new(),
            frozen_dependency_baseline: None,
            frozen_dependency_hash: None,
            active_artifact_id: None,
            lossless_snapshot: None,
            last_tail_measurement: None,
            active_tx_id: None,
        },
    };
    track.plugins = vec![
        sample_plugin(0, "synth.poly", false, 64, 400),
        sample_plugin(1, "dyn.sidechain_comp", false, 128, 80),
        sample_plugin(2, "fx.hall_reverb", false, 256, 3500),
        sample_plugin(3, "eq.post_trim", true, 32, 0),
    ];
    track.sends = vec![
        sample_send("send_pre", "bus_cue", true),
        sample_send("send_post", "bus_delay", false),
    ];
    let _ = track.current_dependencies.upsert(DependencyNode {
        node_id: "clip_main".to_string(),
        kind: DependencyKind::SourceClipRegion,
        source_track_id: Some(id.to_string()),
        content_fingerprint: 0xAA01,
        schema_epoch: 1,
        scope: DependencyScope::Always,
        affected_range: SampleRange::new(0, 48_000 * 4).ok(),
    });
    let _ = track.current_dependencies.upsert(DependencyNode {
        node_id: "plug_0".to_string(),
        kind: DependencyKind::UpstreamPluginState,
        source_track_id: Some(id.to_string()),
        content_fingerprint: 0xBB01,
        schema_epoch: 1,
        scope: DependencyScope::InsertSlotIndex(0),
        affected_range: None,
    });
    let _ = track.current_dependencies.upsert(DependencyNode {
        node_id: "plug_2".to_string(),
        kind: DependencyKind::UpstreamPluginState,
        source_track_id: Some(id.to_string()),
        content_fingerprint: 0xBB02,
        schema_epoch: 1,
        scope: DependencyScope::InsertSlotIndex(2),
        affected_range: None,
    });
    let _ = track.current_dependencies.upsert(DependencyNode {
        node_id: "sc_kick".to_string(),
        kind: DependencyKind::SidechainFeed,
        source_track_id: Some("track_kick".to_string()),
        content_fingerprint: 0xCC01,
        schema_epoch: 1,
        scope: DependencyScope::InsertSlotIndex(1),
        affected_range: None,
    });
    let _ = track.current_dependencies.upsert(DependencyNode {
        node_id: "auto_fader".to_string(),
        kind: DependencyKind::AutomationLane,
        source_track_id: Some(id.to_string()),
        content_fingerprint: 0xDD01,
        schema_epoch: 1,
        scope: DependencyScope::FaderAndPan,
        affected_range: SampleRange::new(48_000, 96_000).ok(),
    });
    track
}

fn decay_blocks(content_end: u64, sample_rate_hz: u32) -> Vec<TailBlockMetric> {
    let block_len = u64::from(sample_rate_hz) / 20;
    let levels = [
        0.25_f64, 0.08, 0.02, 0.004, 0.0005, 0.00005, 0.00002, 0.00001, 0.00001, 0.00001, 0.00001,
        0.00001,
    ];
    levels
        .iter()
        .enumerate()
        .map(|(idx, &amp)| TailBlockMetric {
            block_start_sample: content_end + (idx as u64) * block_len,
            block_len_samples: block_len,
            peak_linear: amp,
            rms_linear: amp * 0.7,
            true_peak_linear: amp * 1.05,
            dc_offset_linear: 0.0001,
        })
        .collect()
}

#[test]
fn test_chain_partition_pre_fader_post_fx_and_full_chain() {
    let track = sample_track("trk_lead");

    let pre = build_chain_partition_plan(
        &track.plugins,
        &track.sends,
        FreezeSlotPoint::PreFader {
            insert_cutoff_index: 2,
        },
    );
    assert!(pre.is_ok());
    if let Ok(plan) = pre {
        assert_eq!(plan.frozen_slot_indices, vec![0, 1]);
        assert_eq!(plan.live_slot_indices, vec![2, 3]);
        assert!(plan.frozen_send_ids.is_empty());
        assert_eq!(plan.live_send_ids, vec!["send_post", "send_pre"]);
        assert_eq!(plan.compensated_latency_samples, 192);
        assert_eq!(plan.recommended_min_tail_ms, 400);
    }

    let post = build_chain_partition_plan(
        &track.plugins,
        &track.sends,
        FreezeSlotPoint::PostFx {
            include_post_fader_sends: true,
        },
    );
    assert!(post.is_ok());
    if let Ok(plan) = post {
        assert_eq!(plan.frozen_slot_indices, vec![0, 1, 2, 3]);
        assert!(plan.live_slot_indices.is_empty());
        assert_eq!(plan.frozen_send_ids, vec!["send_post"]);
        assert_eq!(plan.live_send_ids, vec!["send_pre"]);
        assert_eq!(plan.compensated_latency_samples, 448);
        assert_eq!(plan.recommended_min_tail_ms, 3500);
    }

    let full = build_chain_partition_plan(
        &track.plugins,
        &track.sends,
        FreezeSlotPoint::FullChain {
            include_bus_returns: true,
            include_master_trim: true,
        },
    );
    assert!(full.is_ok());
    if let Ok(plan) = full {
        assert_eq!(plan.frozen_send_ids, vec!["send_post", "send_pre"]);
        assert!(plan.live_send_ids.is_empty());
    }

    let invalid = build_chain_partition_plan(
        &track.plugins,
        &track.sends,
        FreezeSlotPoint::PreFader {
            insert_cutoff_index: 9,
        },
    );
    assert!(matches!(
        invalid,
        Err(FreezeSpecError::InvalidSlotCutoff {
            cutoff: 9,
            slot_count: 4
        })
    ));
}

#[test]
fn test_dependency_invalidation_scope_filtering_and_partial_rerender() {
    let base_track = sample_track("trk_synth");
    let baseline = base_track.current_dependencies.clone();

    let mut fader_only_changed = baseline.clone();
    if let Some(node) = fader_only_changed.nodes.get_mut("auto_fader") {
        node.content_fingerprint = 0xDD99;
    }

    let pre_report = evaluate_dependency_invalidation(
        &baseline,
        &fader_only_changed,
        FreezeSlotPoint::PreFader {
            insert_cutoff_index: 2,
        },
        48_000,
        2,
        32,
    );
    assert_eq!(pre_report.severity, InvalidationSeverity::SoftWarning);
    assert_eq!(pre_report.previous_hash, pre_report.current_hash);
    assert_eq!(pre_report.ignored_out_of_scope_changes, 1);

    let post_report = evaluate_dependency_invalidation(
        &baseline,
        &fader_only_changed,
        FreezeSlotPoint::PostFx {
            include_post_fader_sends: false,
        },
        48_000,
        2,
        32,
    );
    assert_eq!(post_report.severity, InvalidationSeverity::HardInvalidation);
    assert_ne!(post_report.previous_hash, post_report.current_hash);
    assert!(post_report.can_partial_rerender);
    assert_eq!(post_report.dirty_ranges.len(), 1);
    assert_eq!(post_report.dirty_ranges[0].start_sample, 48_000);
    assert_eq!(post_report.dirty_ranges[0].end_sample, 96_000);

    let mut sidechain_changed = baseline.clone();
    if let Some(node) = sidechain_changed.nodes.get_mut("sc_kick") {
        node.source_track_id = Some("track_snare".to_string());
        node.content_fingerprint = 0xCC99;
    }
    let sc_report = evaluate_dependency_invalidation(
        &baseline,
        &sidechain_changed,
        FreezeSlotPoint::PreFader {
            insert_cutoff_index: 2,
        },
        48_000,
        2,
        32,
    );
    assert_eq!(sc_report.severity, InvalidationSeverity::HardInvalidation);
    assert!(!sc_report.can_partial_rerender);
    assert!(sc_report.deltas.iter().any(|d| matches!(
        d,
        InvalidationDelta::SidechainSourceChanged { node_id, .. } if node_id == "sc_kick"
    )));
}

#[test]
fn test_tail_silence_detection_truncation_and_max_clamp() {
    let policy = TailRetentionPolicy::standard_reverb_default();
    let content_end = 48_000 * 4;
    let blocks = decay_blocks(content_end, 48_000);

    let res = analyze_tail_truncation(content_end, 48_000, &policy, &blocks);
    assert!(res.is_ok());
    if let Ok(measured) = res {
        assert_eq!(
            measured.truncation_outcome,
            TailTruncationOutcome::SilenceThresholdReached
        );
        assert!(measured.detected_tail_samples > 0);
        assert!(measured.fade_len_samples > 0);
        assert!(!measured.dc_offset_warning);
        let gain_start = compute_fade_out_gain(
            measured.fade_start_sample,
            measured.fade_start_sample,
            measured.fade_len_samples,
        );
        let gain_end = compute_fade_out_gain(
            measured.effective_end_sample,
            measured.fade_start_sample,
            measured.fade_len_samples,
        );
        assert!((gain_start - 1.0).abs() < 1.0e-9);
        assert!(gain_end.abs() < 1.0e-9);
    }

    let mut short_cap_policy = TailRetentionPolicy::standard_reverb_default();
    short_cap_policy.max_tail_ms = 300;
    short_cap_policy.min_tail_ms = 50;
    short_cap_policy.hold_window_ms = 100;
    let loud_infinite: Vec<TailBlockMetric> = (0..20)
        .map(|i| TailBlockMetric {
            block_start_sample: content_end + i * 2400,
            block_len_samples: 2400,
            peak_linear: 0.4,
            rms_linear: 0.3,
            true_peak_linear: 0.42,
            dc_offset_linear: 0.02,
        })
        .collect();
    let clamped = analyze_tail_truncation(content_end, 48_000, &short_cap_policy, &loud_infinite);
    assert!(clamped.is_ok());
    if let Ok(measured) = clamped {
        assert_eq!(
            measured.truncation_outcome,
            TailTruncationOutcome::ClampedToMaxTail
        );
        assert_eq!(measured.detected_tail_samples, ms_to_samples(300, 48_000));
        assert!(measured.dc_offset_warning);
    }
}

#[test]
fn test_orchestrator_freeze_dedup_invalidation_and_lossless_unfreeze() {
    let mut orch = FreezeBounceOrchestrator::new(2);
    assert!(orch.register_track(sample_track("trk_a")).is_ok());
    assert!(orch.register_track(sample_track("trk_b")).is_ok());

    let slot_point = FreezeSlotPoint::PostFx {
        include_post_fader_sends: false,
    };

    let tx_a = match orch.begin_operation("trk_a", BounceMode::TrackFreeze, slot_point) {
        Ok((id, _)) => id,
        Err(_) => 0,
    };
    assert!(tx_a > 0);

    let commit_a = orch.complete_operation(
        "trk_a",
        tx_a,
        RenderCommitPayload {
            artifact_id: "art_shared_01".to_string(),
            file_path: "/cache/freeze/art_shared_01.wav".to_string(),
            checksum_fnv64: 0x9988_7766,
            byte_size: 4_096_000,
            tail_policy: TailRetentionPolicy::standard_reverb_default(),
            tail_blocks: decay_blocks(48_000 * 4, 48_000),
        },
    );
    assert!(commit_a.is_ok());
    if let Ok(out_a) = commit_a {
        assert!(!out_a.reused_cached_artifact);
        assert_eq!(out_a.artifact_id, "art_shared_01");
    }

    if let Some(trk_b) = orch.tracks.get_mut("trk_b") {
        for key in ["clip_main", "plug_0", "plug_2", "auto_fader"] {
            if let Some(node) = trk_b.current_dependencies.nodes.get_mut(key) {
                node.source_track_id = Some("trk_a".to_string());
            }
        }
    }

    let tx_b = match orch.begin_operation("trk_b", BounceMode::TrackFreeze, slot_point) {
        Ok((id, _)) => id,
        Err(_) => 0,
    };
    assert!(tx_b > 0);

    let mismatch = orch.complete_operation(
        "trk_b",
        tx_b,
        RenderCommitPayload {
            artifact_id: "art_bad_cksum".to_string(),
            file_path: "/cache/freeze/art_bad.wav".to_string(),
            checksum_fnv64: 0x1111_2222,
            byte_size: 4_096_000,
            tail_policy: TailRetentionPolicy::standard_reverb_default(),
            tail_blocks: decay_blocks(48_000 * 4, 48_000),
        },
    );
    assert!(matches!(
        mismatch,
        Err(FreezeSpecError::ArtifactChecksumMismatch { .. })
    ));

    let commit_b = orch.complete_operation(
        "trk_b",
        tx_b,
        RenderCommitPayload {
            artifact_id: "art_dup_candidate".to_string(),
            file_path: "/cache/freeze/art_dup.wav".to_string(),
            checksum_fnv64: 0x9988_7766,
            byte_size: 4_096_000,
            tail_policy: TailRetentionPolicy::standard_reverb_default(),
            tail_blocks: decay_blocks(48_000 * 4, 48_000),
        },
    );
    assert!(commit_b.is_ok());
    if let Ok(out_b) = commit_b {
        assert!(out_b.reused_cached_artifact);
        assert_eq!(out_b.artifact_id, "art_shared_01");
    }

    assert_eq!(
        orch.pool
            .artifacts
            .get("art_shared_01")
            .map(|r| r.ref_count),
        Some(2)
    );
    assert!(orch.verify_global_invariants().is_ok());

    if let Some(trk_a) = orch.tracks.get_mut("trk_a") {
        if let Some(p0) = trk_a.current_dependencies.nodes.get_mut("plug_0") {
            p0.content_fingerprint = 0xFFFF;
        }
    }
    assert!(orch.evaluate_track_invalidation("trk_a").is_ok());
    assert_eq!(
        orch.tracks.get("trk_a").map(|t| t.state),
        Some(FreezeState::StaleFrozen)
    );

    let unf_a = orch.unfreeze_lossless("trk_a", true);
    assert!(unf_a.is_ok());
    if let Ok(u) = unf_a {
        assert_eq!(u.restored_plugin_count, 4);
        assert_eq!(u.restored_send_count, 2);
        assert!(u.snapshot_digest_verified);
    }

    assert!(orch.unfreeze_lossless("trk_b", false).is_ok());

    orch.pool.advance_epoch(5);
    let gc1 = orch.pool.collect_unreferenced();
    assert!(gc1.collected_artifact_ids.is_empty());
    assert_eq!(gc1.skipped_undo_pinned_count, 1);

    assert!(orch.pool.unpin_from_undo("art_shared_01").is_ok());
    orch.pool.advance_epoch(3);
    let gc2 = orch.pool.collect_unreferenced();
    assert_eq!(gc2.collected_artifact_ids, vec!["art_shared_01"]);
    assert_eq!(gc2.reclaimed_bytes, 4_096_000);
    assert!(orch.verify_global_invariants().is_ok());
}

#[test]
fn test_transaction_abort_rollback_refreeze_and_chinese_errors() {
    let mut orch = FreezeBounceOrchestrator::new(1);
    assert!(orch.register_track(sample_track("trk_rb")).is_ok());

    let tx_id = match orch.begin_operation(
        "trk_rb",
        BounceMode::BounceInPlaceReplace,
        FreezeSlotPoint::FullChain {
            include_bus_returns: false,
            include_master_trim: false,
        },
    ) {
        Ok((id, _)) => id,
        Err(_) => 0,
    };
    assert!(tx_id > 0);

    let dup_begin = orch.begin_operation(
        "trk_rb",
        BounceMode::TrackFreeze,
        FreezeSlotPoint::PostFx {
            include_post_fader_sends: false,
        },
    );
    assert!(matches!(
        dup_begin,
        Err(FreezeSpecError::TransactionAlreadyActive { .. })
    ));
    if let Err(err) = dup_begin {
        assert!(err.to_string().contains("存在进行中的事务"));
    }

    assert!(
        orch.abort_and_rollback("trk_rb", tx_id, "磁盘空间不足")
            .is_ok()
    );
    assert_eq!(
        orch.tracks.get("trk_rb").map(|t| t.state),
        Some(FreezeState::Live)
    );
    assert_eq!(
        orch.transactions.get(&tx_id).map(|t| t.phase),
        Some(TransactionPhase::RolledBack)
    );

    let bad_rate = TrackFreezeRecord::new(
        "trk_bad".to_string(),
        100,
        2,
        24,
        SampleRange {
            start_sample: 0,
            end_sample: 1000,
        },
    );
    assert!(matches!(
        bad_rate,
        Err(FreezeSpecError::InvalidSampleRate(100))
    ));
    if let Err(e) = bad_rate {
        assert!(e.to_string().contains("采样率"));
    }

    let summary = orch.diagnostics_summary();
    assert_eq!(summary.live_tracks, 1);
    assert_eq!(summary.rolled_back_transactions, 1);
    assert!(orch.verify_global_invariants().is_ok());
}
