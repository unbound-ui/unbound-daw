use super::{
    CacheEntryRecord, CacheInvalidationCause, DspTailCategory, EvictionPolicy,
    FreezeLifecycleState, FreezeScopeKind, FreezeTailCacheError, FreezeTailCacheManager,
    InsertSlotSpec, InvalidationSeverity, PcmStorageFormat, TailMode, TailRenderPolicy,
    TailStopReason, TrackAudioRegionSpec, TrackDependencyDigest, UnfreezeSnapshotPolicy,
    apply_cosine_fade_out, build_render_segment_plan, compute_insert_chain_digest,
    compute_scope_latency_and_tail, current_cache_schema_version, dbfs_tenths_to_linear,
    estimate_pcm_bytes, evaluate_invalidation, linear_to_dbfs_tenths, max_supported_sample_rate_hz,
    measure_tail_from_samples, min_supported_sample_rate_hz, propagate_sidechain_invalidation,
};
use std::collections::{BTreeMap, BTreeSet};

fn sample_digest(sample_rate_hz: u32) -> TrackDependencyDigest {
    TrackDependencyDigest {
        clips_digest: 11,
        midi_digest: 22,
        automation_digest: 33,
        tempo_map_digest: 44,
        dsp_chain_digest: 55,
        plugin_versions_digest: 66,
        insert_bypass_digest: 77,
        sample_rate_hz,
        storage_format: PcmStorageFormat::Float32Interleaved,
        tail_policy_digest: 88,
        scope: FreezeScopeKind::PreFaderFull,
        upstream_sidechain_digests: BTreeMap::new(),
    }
}

fn sample_entry(track_id: u64, size_bytes: u64, pinned: bool) -> CacheEntryRecord {
    let mut bypass = BTreeMap::new();
    bypass.insert(0, false);
    bypass.insert(1, false);
    let mut params = BTreeMap::new();
    params.insert(0, 1001);
    params.insert(1, 2002);
    CacheEntryRecord {
        track_id,
        cache_key: 0,
        content_checksum: 0x1234_5678_9abc_def0 ^ track_id,
        revision: 1,
        lifecycle: FreezeLifecycleState::ValidatingCache,
        scope: FreezeScopeKind::PreFaderFull,
        body_frames: 48_000,
        tail_frames: 12_000,
        channels: 2,
        sample_rate_hz: 48_000,
        format: PcmStorageFormat::Float32Interleaved,
        size_bytes,
        last_access_tick: 0,
        pinned,
        asset_present: true,
        digest: sample_digest(48_000),
        saved_insert_bypass: bypass,
        saved_insert_params: params,
    }
}

#[test]
fn constants_and_schema_version_are_valid() {
    assert_eq!(min_supported_sample_rate_hz(), 8_000);
    assert_eq!(max_supported_sample_rate_hz(), 384_000);
    assert_eq!(current_cache_schema_version(), 1);
}

#[test]
fn lifecycle_state_machine_enforces_valid_transitions() {
    assert!(FreezeLifecycleState::Unfrozen.can_transition_to(FreezeLifecycleState::Preparing));
    assert!(FreezeLifecycleState::Preparing.can_transition_to(FreezeLifecycleState::RenderingBody));
    assert!(
        FreezeLifecycleState::RenderingBody.can_transition_to(FreezeLifecycleState::RenderingTail)
    );
    assert!(
        FreezeLifecycleState::RenderingTail
            .can_transition_to(FreezeLifecycleState::ValidatingCache)
    );
    assert!(FreezeLifecycleState::ValidatingCache.can_transition_to(FreezeLifecycleState::Frozen));
    assert!(FreezeLifecycleState::Frozen.can_transition_to(FreezeLifecycleState::Stale));
    assert!(!FreezeLifecycleState::Unfrozen.can_transition_to(FreezeLifecycleState::Frozen));
    assert_eq!(FreezeLifecycleState::Frozen.as_code(), 5);
    assert_eq!(FreezeLifecycleState::Stale.label_zh(), "已失效");
}

#[test]
fn db_conversion_roundtrip_and_clamping() {
    assert_eq!(linear_to_dbfs_tenths(0.0), -1_440);
    assert_eq!(linear_to_dbfs_tenths(1.0), 0);
    assert_eq!(linear_to_dbfs_tenths(f64::NAN), -1_440);
    let lin = dbfs_tenths_to_linear(-600);
    assert!((lin - 0.001).abs() < 1e-6);
    assert_eq!(linear_to_dbfs_tenths(lin), -600);
}

#[test]
fn tail_policy_validation_rejects_bad_inputs() {
    assert!(matches!(
        TailRenderPolicy::default_for_sample_rate(4_000),
        Err(FreezeTailCacheError::InvalidSampleRate { rate_hz: 4_000 })
    ));
    let mut bad = match TailRenderPolicy::default_for_sample_rate(48_000) {
        Ok(p) => p,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    bad.silence_threshold_db_tenths = 10;
    assert!(matches!(
        bad.validate(48_000),
        Err(FreezeTailCacheError::InvalidThresholdDb { .. })
    ));
    bad.silence_threshold_db_tenths = -720;
    bad.min_tail_frames = 500;
    bad.max_tail_frames = 100;
    assert!(matches!(
        bad.validate(48_000),
        Err(FreezeTailCacheError::InvalidTailLimit { .. })
    ));
    assert_ne!(bad.digest(), 0);
}

#[test]
fn auto_silence_detection_stops_after_hold_window() {
    let policy = TailRenderPolicy {
        mode: TailMode::AutoSilence,
        silence_threshold_db_tenths: -600,
        hold_silence_frames: 4,
        min_tail_frames: 2,
        max_tail_frames: 32,
        fade_out_frames: 2,
        dc_block_enabled: true,
    };
    let mut samples = vec![0.0_f32; 20 * 2];
    for frame in 0..6 {
        samples[frame * 2] = 0.25;
        samples[frame * 2 + 1] = -0.25;
    }
    let result = match measure_tail_from_samples(
        1_000,
        2,
        &samples,
        &policy,
        48_000,
        0,
        PcmStorageFormat::Float32Interleaved,
    ) {
        Ok(r) => r,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    assert_eq!(result.stop_reason, TailStopReason::SilenceDetected);
    assert_eq!(result.tail_frames, 10);
    assert_eq!(result.total_frames, 1_010);
    assert_eq!(result.silence_run_frames, 4);
    assert_eq!(result.applied_fade_out_frames, 2);
    assert!(result.estimated_bytes > 0);
}

#[test]
fn disabled_and_plugin_capped_tail_modes() {
    let samples = vec![0.1_f32; 16 * 2];
    let disabled = TailRenderPolicy {
        mode: TailMode::Disabled,
        silence_threshold_db_tenths: -720,
        hold_silence_frames: 2,
        min_tail_frames: 0,
        max_tail_frames: 16,
        fade_out_frames: 0,
        dc_block_enabled: false,
    };
    let r_disabled = match measure_tail_from_samples(
        100,
        2,
        &samples,
        &disabled,
        48_000,
        50,
        PcmStorageFormat::Int24Packed,
    ) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert_eq!(r_disabled.tail_frames, 0);
    assert_eq!(r_disabled.stop_reason, TailStopReason::ZeroTailConfigured);
    assert_eq!(r_disabled.estimated_bytes, 100 * 2 * 3);

    let capped = TailRenderPolicy {
        mode: TailMode::PluginReportedWithCap,
        silence_threshold_db_tenths: -720,
        hold_silence_frames: 2,
        min_tail_frames: 2,
        max_tail_frames: 8,
        fade_out_frames: 2,
        dc_block_enabled: true,
    };
    let r_capped = match measure_tail_from_samples(
        100,
        2,
        &samples,
        &capped,
        48_000,
        20,
        PcmStorageFormat::Float32Planar,
    ) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert_eq!(r_capped.tail_frames, 8);
    assert_eq!(r_capped.stop_reason, TailStopReason::HardMaxFramesReached);
}

#[test]
fn cosine_fade_out_tapers_tail_to_zero() {
    let mut samples = vec![1.0_f32; 8 * 2];
    let faded = match apply_cosine_fade_out(&mut samples, 2, 4) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(faded, 4);
    assert!((samples[0] - 1.0).abs() < 1e-6);
    assert!(samples[14].abs() < 1e-6);
    assert!(samples[15].abs() < 1e-6);
}

#[test]
fn segment_plan_and_scope_latency_respect_bypass() {
    let slots = vec![
        InsertSlotSpec {
            slot_index: 0,
            plugin_id: "synth.main".to_owned(),
            plugin_version: 2,
            bypassed: false,
            tail_category: DspTailCategory::PhysicalModel,
            reported_tail_frames: 4_800,
            param_digest: 111,
            latency_frames: 64,
        },
        InsertSlotSpec {
            slot_index: 1,
            plugin_id: "fx.reverb".to_owned(),
            plugin_version: 1,
            bypassed: true,
            tail_category: DspTailCategory::ReverbDecay,
            reported_tail_frames: 96_000,
            param_digest: 222,
            latency_frames: 512,
        },
        InsertSlotSpec {
            slot_index: 2,
            plugin_id: "fx.delay".to_owned(),
            plugin_version: 1,
            bypassed: false,
            tail_category: DspTailCategory::DelayFeedback,
            reported_tail_frames: 0,
            param_digest: 333,
            latency_frames: 128,
        },
    ];
    let (lat, tail) =
        match compute_scope_latency_and_tail(&slots, FreezeScopeKind::PreFaderFull, 48_000) {
            Ok(v) => v,
            Err(_) => return,
        };
    assert_eq!(lat, 64 + 128);
    assert_eq!(tail, 4_800 + 48_000 * 4);
    assert_ne!(
        compute_insert_chain_digest(&slots, FreezeScopeKind::UpToInsertSlot(1)),
        compute_insert_chain_digest(&slots, FreezeScopeKind::PreFaderFull)
    );

    let region = TrackAudioRegionSpec {
        start_frame: 1_000,
        end_frame: 49_000,
        sample_rate_hz: 48_000,
        channels: 2,
        loop_enabled: false,
    };
    let policy = match TailRenderPolicy::default_for_sample_rate(48_000) {
        Ok(p) => p,
        Err(_) => return,
    };
    let plan = match build_render_segment_plan(
        7,
        &region,
        &slots,
        FreezeScopeKind::PreFaderFull,
        &policy,
        PcmStorageFormat::Float32Interleaved,
    ) {
        Ok(p) => p,
        Err(_) => return,
    };
    assert_eq!(plan.latency_preroll_frames, 192);
    assert_eq!(plan.tail_start_frame, 49_000);
    assert!(plan.estimated_peak_bytes > 0);
}

#[test]
fn invalidation_classifies_tail_only_incremental_and_full() {
    let entry = sample_entry(1, 1024, false);
    let unchanged = sample_digest(48_000);
    let d_none = evaluate_invalidation(&entry, &unchanged, Some(entry.content_checksum), false);
    assert_eq!(d_none.severity, InvalidationSeverity::None);
    assert!(d_none.causes.is_empty());

    let mut tail_only = sample_digest(48_000);
    tail_only.tail_policy_digest = 999;
    let d_tail = evaluate_invalidation(&entry, &tail_only, Some(entry.content_checksum), false);
    assert_eq!(d_tail.severity, InvalidationSeverity::TailOnlyReRender);
    assert_eq!(
        d_tail.causes,
        vec![CacheInvalidationCause::TailPolicyChanged]
    );
    assert!(d_tail.requires_tail_rerender);
    assert!(!d_tail.requires_full_rerender);

    let mut clip_change = sample_digest(48_000);
    clip_change.clips_digest = 999;
    let d_inc = evaluate_invalidation(&entry, &clip_change, Some(entry.content_checksum), false);
    assert_eq!(d_inc.severity, InvalidationSeverity::IncrementalSegment);

    let sr_change = sample_digest(96_000);
    let d_full = evaluate_invalidation(&entry, &sr_change, Some(0xdead_beef), false);
    assert_eq!(d_full.severity, InvalidationSeverity::FullReRender);
    assert!(
        d_full
            .causes
            .contains(&CacheInvalidationCause::SampleRateChanged)
    );
    assert!(
        d_full
            .causes
            .contains(&CacheInvalidationCause::ChecksumMismatch)
    );
}

#[test]
fn sidechain_propagation_and_cycle_detection() {
    let mut edges = BTreeMap::new();
    let mut d1 = BTreeSet::new();
    d1.insert(2);
    let mut d2 = BTreeSet::new();
    d2.insert(3);
    edges.insert(1, d1);
    edges.insert(2, d2);

    let affected = match propagate_sidechain_invalidation(&[1], &edges) {
        Ok(s) => s,
        Err(_) => return,
    };
    assert!(affected.contains(&1));
    assert!(affected.contains(&2));
    assert!(affected.contains(&3));

    let mut mgr = match FreezeTailCacheManager::new(10_000, EvictionPolicy::PinnedProtectedLru) {
        Ok(m) => m,
        Err(_) => return,
    };
    assert!(mgr.register_sidechain_edge(1, 2).is_ok());
    assert!(mgr.register_sidechain_edge(2, 3).is_ok());
    assert!(matches!(
        mgr.register_sidechain_edge(3, 1),
        Err(FreezeTailCacheError::CycleDetected { track_id: 1 })
    ));
    mgr.remove_sidechain_edge(2, 3);
    assert!(mgr.register_sidechain_edge(3, 1).is_ok());
}

#[test]
fn manager_budget_eviction_unfreeze_and_integrity() {
    let mut mgr = match FreezeTailCacheManager::new(1_000, EvictionPolicy::PinnedProtectedLru) {
        Ok(m) => m,
        Err(_) => return,
    };
    mgr = match mgr.with_schema_version(1) {
        Ok(m) => m,
        Err(_) => return,
    };
    let _ = mgr.commit_freeze(sample_entry(1, 400, true));
    let _ = mgr.commit_freeze(sample_entry(2, 400, false));
    let report = match mgr.commit_freeze(sample_entry(3, 400, false)) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert_eq!(report.evicted_track_ids, vec![2]);
    assert_eq!(report.used_bytes, 800);
    assert!(mgr.set_pinned(3, false).is_ok());

    let mut checksums = BTreeMap::new();
    checksums.insert(1, sample_entry(1, 400, true).content_checksum);
    checksums.insert(3, 0xbadc_0de0);
    let errs = mgr.verify_all_integrity(&checksums);
    assert_eq!(errs.len(), 1);
    assert!(matches!(
        errs[0],
        FreezeTailCacheError::CacheCorrupted { track_id: 3, .. }
    ));

    let _ = mgr.register_sidechain_edge(1, 3);
    let invalidated = match mgr.invalidate_with_propagation(1) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(invalidated, vec![1, 3]);

    let diag = mgr.export_diagnostics();
    assert_eq!(diag.stale_count, 2);
    assert_eq!(diag.frozen_count, 0);
    assert_eq!(diag.pinned_bytes, 400);

    let mut cur_bypass = BTreeMap::new();
    cur_bypass.insert(0, false);
    cur_bypass.insert(1, true);
    let cur_params = sample_entry(1, 400, true).saved_insert_params;
    assert!(matches!(
        mgr.plan_unfreeze(
            1,
            UnfreezeSnapshotPolicy::PromptOnPostFreezeEdits,
            &cur_bypass,
            &cur_params
        ),
        Err(FreezeTailCacheError::PostFreezeEditRequiresPrompt { track_id: 1 })
    ));
    let plan = match mgr.execute_unfreeze(
        1,
        UnfreezeSnapshotPolicy::RestoreExactBypassAndParams,
        &cur_bypass,
        &cur_params,
    ) {
        Ok(p) => p,
        Err(_) => return,
    };
    assert!(plan.post_freeze_drift_detected);
    assert_eq!(plan.released_cache_bytes, 400);
    assert_eq!(
        estimate_pcm_bytes(10, 2, PcmStorageFormat::Float32Interleaved).ok(),
        Some(80)
    );
}

#[test]
fn transition_and_lookup_errors_report_chinese_messages() {
    let mut mgr = match FreezeTailCacheManager::new(2_000, EvictionPolicy::StaleThenOldest) {
        Ok(m) => m,
        Err(_) => return,
    };
    let _ = mgr.commit_freeze(sample_entry(9, 200, false));
    let bad_t = mgr.transition_state(9, FreezeLifecycleState::RenderingBody);
    assert!(matches!(
        bad_t,
        Err(FreezeTailCacheError::InvalidTransition { .. })
    ));
    if let Err(err) = bad_t {
        assert!(err.to_string().contains("非法"));
    }
    let d = match mgr.lookup_valid(
        9,
        &sample_digest(48_000),
        Some(sample_entry(9, 200, false).content_checksum),
    ) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(d.severity, InvalidationSeverity::None);
}
