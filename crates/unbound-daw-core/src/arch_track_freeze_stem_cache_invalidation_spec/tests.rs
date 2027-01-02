use super::*;

fn sample_clip(
    clip_id: u64,
    start: u64,
    end: u64,
    media_hash: u64,
) -> Result<ClipEditSnapshot, SpecError> {
    Ok(ClipEditSnapshot {
        clip_id,
        range: SampleRange::new(start, end)?,
        source_media_hash: media_hash,
        gain_millidb: 0,
        pitch_cents: 0,
        stretch_ratio_ppm: 1_000_000,
        muted: false,
        reversed: false,
    })
}

fn sample_plugin(slot_index: usize, type_hash: u64, state_hash: u64) -> PluginSlotSnapshot {
    PluginSlotSnapshot {
        slot_index,
        plugin_type_hash: type_hash,
        state_blob_hash: state_hash,
        bypassed: false,
        latency_samples: 128,
        wet_mix_ppm: 1_000_000,
    }
}

fn make_basic_track(
    id: u64,
    freeze_through: Option<usize>,
    tail_samples: u64,
) -> Result<TrackNodeSpec, SpecError> {
    Ok(TrackNodeSpec {
        track_id: TrackId(id),
        clips: vec![sample_clip(id * 10 + 1, 0, 48_000, 0xaa00 + id)?],
        plugins: vec![
            sample_plugin(0, 0x1001, 0x2001 + id),
            sample_plugin(1, 0x1002, 0x2002 + id),
            sample_plugin(2, 0x1003, 0x2003 + id),
        ],
        automation_lanes: vec![
            AutomationLaneSnapshot {
                target_slot: Some(0),
                parameter_id: 7,
                points: vec![
                    AutomationPoint {
                        sample_pos: 0,
                        quantized_value_ppm: 500_000,
                        curve: AutomationCurveKind::Linear,
                    },
                    AutomationPoint {
                        sample_pos: 24_000,
                        quantized_value_ppm: 800_000,
                        curve: AutomationCurveKind::Smooth,
                    },
                ],
            },
            AutomationLaneSnapshot {
                target_slot: Some(2),
                parameter_id: 9,
                points: vec![AutomationPoint {
                    sample_pos: 12_000,
                    quantized_value_ppm: 250_000,
                    curve: AutomationCurveKind::Step,
                }],
            },
        ],
        boundary: TrackFreezeBoundary {
            freeze_through_slot: freeze_through,
            tail_samples,
        },
    })
}

#[test]
fn test_deterministic_fingerprint_and_partial_freeze_boundary() -> Result<(), SpecError> {
    let mut dag = StemDependencyDag::build(vec![make_basic_track(1, Some(1), 4_800)?], Vec::new())?;
    let Some(fp_initial) = dag.fingerprint(TrackId(1)) else {
        return Err(SpecError::TrackNotFound {
            track_id: TrackId(1),
        });
    };

    dag.recompute_all_fingerprints();
    let Some(fp_repeat) = dag.fingerprint(TrackId(1)) else {
        return Err(SpecError::TrackNotFound {
            track_id: TrackId(1),
        });
    };
    assert_eq!(fp_initial, fp_repeat);

    if let Some(track) = dag.track_mut(TrackId(1)) {
        track.plugins[2].state_blob_hash = 0x9999;
    }
    dag.recompute_all_fingerprints();
    let Some(fp_after_live_edit) = dag.fingerprint(TrackId(1)) else {
        return Err(SpecError::TrackNotFound {
            track_id: TrackId(1),
        });
    };
    assert_eq!(
        fp_initial.combined_stem_fingerprint,
        fp_after_live_edit.combined_stem_fingerprint
    );
    assert_ne!(
        fp_initial.live_plugin_fingerprint,
        fp_after_live_edit.live_plugin_fingerprint
    );
    assert_ne!(
        fp_initial.post_fader_output_fingerprint,
        fp_after_live_edit.post_fader_output_fingerprint
    );

    if let Some(track) = dag.track_mut(TrackId(1)) {
        track.plugins[1].state_blob_hash = 0x8888;
    }
    dag.recompute_all_fingerprints();
    let Some(fp_after_frozen_edit) = dag.fingerprint(TrackId(1)) else {
        return Err(SpecError::TrackNotFound {
            track_id: TrackId(1),
        });
    };
    assert_ne!(
        fp_initial.combined_stem_fingerprint,
        fp_after_frozen_edit.combined_stem_fingerprint
    );
    assert_ne!(
        fp_initial.frozen_plugin_fingerprint,
        fp_after_frozen_edit.frozen_plugin_fingerprint
    );
    assert_eq!(
        fp_initial.clip_fingerprint,
        fp_after_frozen_edit.clip_fingerprint
    );

    let mut hasher = DeterministicHasher64::new(0x1234);
    hasher.write_bytes(b"stem-check");
    let digest_a = hasher.finish();
    let mut hasher_b = DeterministicHasher64::new(0x1234);
    hasher_b.write_bytes(b"stem-check");
    assert_eq!(digest_a, hasher_b.finish());
    Ok(())
}

#[test]
fn test_local_clip_and_automation_dirty_range_with_tail() -> Result<(), SpecError> {
    let mut dag =
        StemDependencyDag::build(vec![make_basic_track(10, Some(1), 2_000)?], Vec::new())?;

    let clip_event = TrackChangeEvent::ClipEdited {
        track_id: TrackId(10),
        affected_range: SampleRange::new(10_000, 14_000)?,
    };
    let frozen_auto_event = TrackChangeEvent::AutomationChanged {
        track_id: TrackId(10),
        target_slot: Some(0),
        affected_range: SampleRange::new(15_500, 18_000)?,
    };
    let plan = dag.plan_invalidation(&[clip_event, frozen_auto_event], 500)?;
    let Some(inv) = plan.affected_tracks.get(&TrackId(10)) else {
        return Err(SpecError::TrackNotFound {
            track_id: TrackId(10),
        });
    };
    assert!(inv.stem_invalidated);
    assert!(!inv.requires_full_rebake);
    assert_eq!(inv.dirty_ranges.len(), 1);
    assert_eq!(
        inv.dirty_ranges[0],
        SampleRange {
            start_sample: 10_000,
            end_sample: 20_000,
        }
    );
    assert_eq!(inv.dirty_ranges[0].length(), 10_000);

    let live_auto_event = TrackChangeEvent::AutomationChanged {
        track_id: TrackId(10),
        target_slot: Some(2),
        affected_range: SampleRange::new(1_000, 3_000)?,
    };
    let live_plan = dag.plan_invalidation(&[live_auto_event], 0)?;
    let Some(live_inv) = live_plan.affected_tracks.get(&TrackId(10)) else {
        return Err(SpecError::TrackNotFound {
            track_id: TrackId(10),
        });
    };
    assert!(!live_inv.stem_invalidated);
    assert!(live_inv.dirty_ranges.is_empty());

    let unioned = SampleRange::new(0, 100)?.union(&SampleRange::new(50, 200)?);
    assert_eq!(unioned, SampleRange::new(0, 200)?);
    assert!(coalesce_ranges(&[], 0).is_empty());
    Ok(())
}

#[test]
fn test_sidechain_dag_transitive_invalidation_and_post_fader_tap() -> Result<(), SpecError> {
    let tracks = vec![
        make_basic_track(1, Some(1), 1_000)?,
        make_basic_track(2, Some(1), 1_500)?,
        make_basic_track(3, Some(1), 2_000)?,
    ];
    let edges = vec![
        SidechainBinding {
            source_track: TrackId(1),
            target_track: TrackId(2),
            target_slot: 0,
            tap_point: SidechainTapPoint::PostFader,
            additional_tail_samples: 500,
        },
        SidechainBinding {
            source_track: TrackId(2),
            target_track: TrackId(3),
            target_slot: 1,
            tap_point: SidechainTapPoint::PreFreeze,
            additional_tail_samples: 300,
        },
    ];
    let mut dag = StemDependencyDag::build(tracks, edges)?;
    assert_eq!(
        dag.topological_order(),
        &[TrackId(1), TrackId(2), TrackId(3)]
    );
    assert_eq!(dag.outgoing_edges(TrackId(1)).len(), 1);
    assert_eq!(dag.incoming_edges(TrackId(2)).len(), 1);

    let event = TrackChangeEvent::PluginParamChanged {
        track_id: TrackId(1),
        slot_index: 2,
    };
    let plan = dag.plan_invalidation(&[event], 0)?;
    let Some(inv1) = plan.affected_tracks.get(&TrackId(1)) else {
        return Err(SpecError::TrackNotFound {
            track_id: TrackId(1),
        });
    };
    let Some(inv2) = plan.affected_tracks.get(&TrackId(2)) else {
        return Err(SpecError::TrackNotFound {
            track_id: TrackId(2),
        });
    };
    let Some(inv3) = plan.affected_tracks.get(&TrackId(3)) else {
        return Err(SpecError::TrackNotFound {
            track_id: TrackId(3),
        });
    };

    assert!(!inv1.stem_invalidated);
    assert!(inv2.stem_invalidated);
    assert!(inv3.stem_invalidated);
    assert_eq!(inv2.propagation_depth, 1);
    assert_eq!(inv3.propagation_depth, 2);
    assert!(inv3.trigger_sources.contains(&TrackId(1)));
    assert!(inv3.trigger_sources.contains(&TrackId(2)));
    assert_eq!(inv2.dirty_ranges[0].end_sample, 49_000 + 1_500 + 500);
    assert_eq!(inv3.dirty_ranges[0].end_sample, 51_000 + 2_000 + 300);

    let boundary_event = TrackChangeEvent::FreezeBoundaryChanged {
        track_id: TrackId(2),
        new_boundary: TrackFreezeBoundary {
            freeze_through_slot: Some(0),
            tail_samples: 800,
        },
    };
    let boundary_plan = dag.plan_invalidation(&[boundary_event], 0)?;
    let Some(b_inv2) = boundary_plan.affected_tracks.get(&TrackId(2)) else {
        return Err(SpecError::TrackNotFound {
            track_id: TrackId(2),
        });
    };
    assert!(b_inv2.requires_full_rebake);
    assert!(b_inv2.stem_invalidated);
    Ok(())
}

#[test]
fn test_cycle_detection_and_invalid_graph_errors_in_chinese() -> Result<(), SpecError> {
    let tracks = vec![
        make_basic_track(1, Some(1), 500)?,
        make_basic_track(2, Some(1), 500)?,
    ];
    let cyclic_edges = vec![
        SidechainBinding {
            source_track: TrackId(1),
            target_track: TrackId(2),
            target_slot: 0,
            tap_point: SidechainTapPoint::PreFreeze,
            additional_tail_samples: 0,
        },
        SidechainBinding {
            source_track: TrackId(2),
            target_track: TrackId(1),
            target_slot: 0,
            tap_point: SidechainTapPoint::PreFreeze,
            additional_tail_samples: 0,
        },
    ];
    let cycle_err = match StemDependencyDag::build(tracks.clone(), cyclic_edges) {
        Ok(_) => {
            return Err(SpecError::InvalidFreezeStateTransition {
                track_id: TrackId(1),
                current_state: "合法",
                action: "预期环路报错",
            });
        }
        Err(err) => err,
    };
    assert!(cycle_err.to_string().contains("侧链依赖环路"));

    let self_err = match StemDependencyDag::build(
        tracks,
        vec![SidechainBinding {
            source_track: TrackId(1),
            target_track: TrackId(1),
            target_slot: 0,
            tap_point: SidechainTapPoint::PreFreeze,
            additional_tail_samples: 0,
        }],
    ) {
        Ok(_) => {
            return Err(SpecError::SelfSidechainNotAllowed {
                track_id: TrackId(1),
            });
        }
        Err(err) => err,
    };
    assert!(self_err.to_string().contains("不允许将自身作为侧链输入源"));

    let bad_range = match SampleRange::new(500, 500) {
        Ok(_) => {
            return Err(SpecError::InvalidSampleRange {
                start_sample: 500,
                end_sample: 500,
            });
        }
        Err(err) => err,
    };
    assert!(bad_range.to_string().contains("采样区间无效"));

    let bad_quota = match StemCacheManager::new(StemCacheQuotaConfig {
        max_bytes: 1_000,
        high_watermark_bytes: 1_200,
        target_bytes: 800,
        max_versions_per_track: 2,
    }) {
        Ok(_) => {
            return Err(SpecError::InvalidQuotaConfig {
                max_bytes: 1_000,
                high_watermark_bytes: 1_200,
                target_bytes: 800,
                max_versions_per_track: 2,
            });
        }
        Err(err) => err,
    };
    assert!(bad_quota.to_string().contains("磁盘配额配置非法"));
    Ok(())
}

#[test]
fn test_multi_version_cache_refcount_protection_and_lru_priority_eviction() -> Result<(), SpecError>
{
    let config = StemCacheQuotaConfig {
        max_bytes: 1_000,
        high_watermark_bytes: 900,
        target_bytes: 600,
        max_versions_per_track: 2,
    };
    let mut cache = StemCacheManager::new(config)?;
    let full = SampleRange::new(0, 48_000)?;

    let _ = cache.insert_entry(
        StemCacheKey(1),
        TrackId(1),
        0x11,
        full,
        350,
        CachePriority::PlaybackPinned,
        true,
    )?;
    let _ = cache.insert_entry(
        StemCacheKey(2),
        TrackId(2),
        0x22,
        full,
        300,
        CachePriority::UndoHistory,
        false,
    )?;
    let _ = cache.insert_entry(
        StemCacheKey(3),
        TrackId(3),
        0x33,
        full,
        200,
        CachePriority::SpeculativePrewarm,
        false,
    )?;
    cache.touch(StemCacheKey(2))?;

    let report = cache.insert_entry(
        StemCacheKey(4),
        TrackId(4),
        0x44,
        full,
        250,
        CachePriority::ActiveFrozen,
        false,
    )?;

    assert!(report.budget_satisfied);
    assert!(report.evicted_keys.contains(&StemCacheKey(3)));
    assert!(report.evicted_keys.contains(&StemCacheKey(2)));
    assert!(cache.entry(StemCacheKey(1)).is_some());
    assert!(cache.entry(StemCacheKey(4)).is_some());
    assert_eq!(cache.used_bytes(), 600);
    assert_eq!(cache.pinned_bytes(), 350);
    assert!(cache.logical_clock() >= 4);

    let overflow_err = match cache.insert_entry(
        StemCacheKey(5),
        TrackId(5),
        0x55,
        full,
        700,
        CachePriority::PlaybackPinned,
        true,
    ) {
        Ok(_) => {
            return Err(SpecError::QuotaExhaustedByPinnedEntries {
                requested_bytes: 700,
                pinned_bytes: 350,
                max_bytes: 1_000,
            });
        }
        Err(err) => err,
    };
    assert!(overflow_err.to_string().contains("磁盘缓存配额不足"));

    assert_eq!(cache.release_ref(StemCacheKey(1))?, 0);
    let underflow_err = match cache.release_ref(StemCacheKey(1)) {
        Ok(_) => {
            return Err(SpecError::RefCountUnderflow {
                key: StemCacheKey(1),
            });
        }
        Err(err) => err,
    };
    assert!(underflow_err.to_string().contains("引用计数已为零"));
    Ok(())
}

#[test]
fn test_invalidation_marks_overlapping_cache_entries_stale_and_reclaims() -> Result<(), SpecError> {
    let mut dag = StemDependencyDag::build(vec![make_basic_track(7, Some(1), 1_000)?], Vec::new())?;
    let Some(old_fp) = dag.fingerprint(TrackId(7)) else {
        return Err(SpecError::TrackNotFound {
            track_id: TrackId(7),
        });
    };

    let mut cache = StemCacheManager::new(StemCacheQuotaConfig {
        max_bytes: 2_000,
        high_watermark_bytes: 1_800,
        target_bytes: 1_000,
        max_versions_per_track: 4,
    })?;

    let _ = cache.insert_entry(
        StemCacheKey(701),
        TrackId(7),
        old_fp.combined_stem_fingerprint,
        SampleRange::new(0, 10_000)?,
        400,
        CachePriority::ActiveFrozen,
        false,
    )?;
    let _ = cache.insert_entry(
        StemCacheKey(702),
        TrackId(7),
        old_fp.combined_stem_fingerprint,
        SampleRange::new(20_000, 30_000)?,
        400,
        CachePriority::ActiveFrozen,
        false,
    )?;

    if let Some(track) = dag.track_mut(TrackId(7)) {
        track.clips[0].gain_millidb = 300;
    }
    let plan = dag.plan_invalidation(
        &[TrackChangeEvent::ClipEdited {
            track_id: TrackId(7),
            affected_range: SampleRange::new(2_000, 6_000)?,
        }],
        0,
    )?;

    let marked = cache.mark_stale_for_invalidation(&plan);
    assert_eq!(marked, vec![StemCacheKey(701)]);
    assert_eq!(cache.entries_for_track(TrackId(7)).len(), 2);

    let evict = cache.evict_to_budget(400);
    assert_eq!(evict.evicted_keys, vec![StemCacheKey(701)]);
    assert_eq!(evict.reclaimed_bytes, 400);
    assert!(cache.entry(StemCacheKey(702)).is_some());
    Ok(())
}

#[test]
fn test_freeze_unfreeze_lifecycle_and_clean_audit() -> Result<(), SpecError> {
    let dag = StemDependencyDag::build(vec![make_basic_track(20, Some(1), 2_000)?], Vec::new())?;
    let Some(fp) = dag.fingerprint(TrackId(20)) else {
        return Err(SpecError::TrackNotFound {
            track_id: TrackId(20),
        });
    };

    let mut cache = StemCacheManager::new(StemCacheQuotaConfig {
        max_bytes: 4_096,
        high_watermark_bytes: 3_500,
        target_bytes: 2_048,
        max_versions_per_track: 3,
    })?;
    let mut ledger = FreezeStateLedger::new();

    ledger.begin_freeze(TrackId(20), &dag, 100)?;
    let _ = cache.insert_entry(
        StemCacheKey(2001),
        TrackId(20),
        fp.combined_stem_fingerprint,
        SampleRange::new(0, 50_000)?,
        1_024,
        CachePriority::ActiveFrozen,
        false,
    )?;
    ledger.commit_freeze(TrackId(20), StemCacheKey(2001), &dag, &mut cache)?;

    let clean_report = audit_freeze_consistency(&dag, &cache, &ledger, 105, 50);
    assert!(clean_report.is_consistent());
    assert!(clean_report.findings.is_empty());

    let released_key = ledger.unfreeze_track(TrackId(20), &mut cache)?;
    assert_eq!(released_key, StemCacheKey(2001));
    assert_eq!(ledger.state_of(TrackId(20)), TrackFreezeState::Unfrozen);
    let Some(entry) = cache.entry(StemCacheKey(2001)) else {
        return Err(SpecError::CacheEntryNotFound {
            key: StemCacheKey(2001),
        });
    };
    assert_eq!(entry.ref_count, 0);
    Ok(())
}

#[test]
fn test_consistency_audit_detects_corrupted_states() -> Result<(), SpecError> {
    let tracks = vec![
        make_basic_track(1, Some(1), 500)?,
        make_basic_track(2, Some(1), 500)?,
        make_basic_track(3, Some(1), 500)?,
        make_basic_track(4, Some(1), 500)?,
    ];
    let edges = vec![SidechainBinding {
        source_track: TrackId(1),
        target_track: TrackId(2),
        target_slot: 0,
        tap_point: SidechainTapPoint::PreFreeze,
        additional_tail_samples: 0,
    }];
    let mut dag = StemDependencyDag::build(tracks, edges)?;
    let Some(old_fp2) = dag.fingerprint(TrackId(2)) else {
        return Err(SpecError::TrackNotFound {
            track_id: TrackId(2),
        });
    };

    let mut cache = StemCacheManager::new(StemCacheQuotaConfig {
        max_bytes: 4_096,
        high_watermark_bytes: 3_500,
        target_bytes: 2_048,
        max_versions_per_track: 3,
    })?;
    let _ = cache.insert_entry(
        StemCacheKey(202),
        TrackId(2),
        old_fp2.combined_stem_fingerprint,
        SampleRange::new(0, 48_500)?,
        512,
        CachePriority::ActiveFrozen,
        false,
    )?;

    if let Some(track1) = dag.track_mut(TrackId(1)) {
        track1.clips[0].gain_millidb = 600;
    }
    let plan = dag.plan_invalidation(
        &[TrackChangeEvent::ClipEdited {
            track_id: TrackId(1),
            affected_range: SampleRange::new(0, 24_000)?,
        }],
        0,
    )?;
    let _ = cache.mark_stale_for_invalidation(&plan);

    let mut ledger = FreezeStateLedger::new();
    ledger.set_state_for_audit(
        TrackId(2),
        TrackFreezeState::Frozen {
            active_cache_key: StemCacheKey(202),
            active_fingerprint: old_fp2.combined_stem_fingerprint,
            boundary: TrackFreezeBoundary {
                freeze_through_slot: Some(1),
                tail_samples: 500,
            },
        },
    );
    ledger.set_state_for_audit(
        TrackId(3),
        TrackFreezeState::Frozen {
            active_cache_key: StemCacheKey(9999),
            active_fingerprint: 0xdead,
            boundary: TrackFreezeBoundary {
                freeze_through_slot: Some(1),
                tail_samples: 500,
            },
        },
    );
    ledger.set_state_for_audit(
        TrackId(4),
        TrackFreezeState::Freezing {
            target_fingerprint: 0xbeef,
            started_tick: 10,
        },
    );

    let report = audit_freeze_consistency(&dag, &cache, &ledger, 100, 30);
    assert!(!report.is_consistent());
    assert!(report.has_finding(AuditFindingKind::FingerprintMismatch));
    assert!(report.has_finding(AuditFindingKind::ZeroRefCountOnActiveFrozen));
    assert!(report.has_finding(AuditFindingKind::StaleCacheStillActive));
    assert!(report.has_finding(AuditFindingKind::SidechainUpstreamOutOfSync));
    assert!(report.has_finding(AuditFindingKind::MissingCacheEntry));
    assert!(report.has_finding(AuditFindingKind::OrphanedInFlightState));
    Ok(())
}
