use super::*;

fn build_sample_coordinator() -> FreezeStemCacheCoordinator {
    let mut coord = FreezeStemCacheCoordinator::new(64 * 1024 * 1024);
    assert!(
        coord
            .register_track("trk_piano", 48_000, 0, 480_000)
            .is_ok()
    );
    let synth = PluginSlotSnapshot::new(
        0,
        "synth_grand",
        PluginKind::Instrument,
        false,
        111,
        1.5,
        18.0,
    );
    let eq = PluginSlotSnapshot::new(
        1,
        "eq_linear",
        PluginKind::InsertEffect,
        false,
        222,
        0.2,
        6.5,
    );
    let reverb = PluginSlotSnapshot::new(
        2,
        "reverb_hall",
        PluginKind::InsertEffect,
        false,
        333,
        4.0,
        22.0,
    );
    let limiter = PluginSlotSnapshot::new(
        3,
        "limiter_post",
        PluginKind::InsertEffect,
        false,
        444,
        0.1,
        4.0,
    );
    let meter =
        PluginSlotSnapshot::new(4, "meter_lufs", PluginKind::Metering, false, 555, 0.0, 1.0);
    assert!(synth.is_ok() && eq.is_ok() && reverb.is_ok() && limiter.is_ok() && meter.is_ok());
    if let (Ok(s), Ok(e), Ok(r), Ok(l), Ok(m)) = (synth, eq, reverb, limiter, meter) {
        assert!(coord.upsert_plugin_slot("trk_piano", s).is_ok());
        assert!(coord.upsert_plugin_slot("trk_piano", e).is_ok());
        assert!(coord.upsert_plugin_slot("trk_piano", r).is_ok());
        assert!(coord.upsert_plugin_slot("trk_piano", l).is_ok());
        assert!(coord.upsert_plugin_slot("trk_piano", m).is_ok());
    }
    assert!(
        coord
            .set_dependency(
                "trk_piano",
                DependencyFingerprint {
                    kind: DependencyKind::TempoBpm,
                    source_id: "master_clock".to_string(),
                    revision: 1,
                    digest: 1001,
                }
            )
            .is_ok()
    );
    assert!(
        coord
            .set_dependency(
                "trk_piano",
                DependencyFingerprint {
                    kind: DependencyKind::SidechainSource,
                    source_id: "trk_kick".to_string(),
                    revision: 3,
                    digest: 2003,
                }
            )
            .is_ok()
    );
    coord
}

#[test]
fn partial_freeze_up_to_slot_hibernates_only_prefix_plugins() {
    let mut coord = build_sample_coordinator();
    let policy = TailPolicy::default();
    let entry = coord.begin_freeze(
        "trk_piano",
        FreezeScope::UpToSlot(1),
        StemFormat::F32Stereo,
        "cache_p1",
        &policy,
        CacheEvictionPolicy::ReleaseOnUnfreeze,
    );
    assert!(entry.is_ok());
    assert!(coord.commit_freeze("trk_piano", 9_999).is_ok());
    assert_eq!(coord.track_state("trk_piano"), Some(FreezeState::Frozen));
    assert!((coord.total_saved_cpu_percent() - 24.5).abs() < 1e-6);

    if let Some(track) = coord.track("trk_piano") {
        assert!(track.slots.get(&0).map(|s| s.hibernated).unwrap_or(false));
        assert!(track.slots.get(&1).map(|s| s.hibernated).unwrap_or(false));
        assert!(!track.slots.get(&2).map(|s| s.hibernated).unwrap_or(true));
        assert!(!track.slots.get(&3).map(|s| s.hibernated).unwrap_or(true));
        assert!(!track.slots.get(&4).map(|s| s.hibernated).unwrap_or(true));
    }
}

#[test]
fn tail_extension_respects_bounds_and_cutoff() {
    let coord = build_sample_coordinator();
    let policy = TailPolicy {
        extra_safety_seconds: 0.5,
        min_tail_seconds: 0.25,
        max_tail_seconds: 3.5,
        silence_threshold_db: -90.0,
        include_instrument_release: true,
        include_effect_tails: true,
    };

    let partial = coord.compute_tail_extension("trk_piano", FreezeScope::UpToSlot(1), &policy);
    assert!(partial.is_ok());
    if let Ok(t) = partial {
        assert!((t.raw_tail_seconds - 1.5).abs() < 1e-6);
        assert!((t.clamped_tail_seconds - 2.0).abs() < 1e-6);
        assert_eq!(t.tail_frames, 96_000);
        assert_eq!(t.total_render_frames, 576_000);
    }

    let full = coord.compute_tail_extension("trk_piano", FreezeScope::FullTrack, &policy);
    assert!(full.is_ok());
    if let Ok(t) = full {
        assert!((t.raw_tail_seconds - 4.0).abs() < 1e-6);
        assert!((t.clamped_tail_seconds - 3.5).abs() < 1e-6);
        assert_eq!(t.tail_frames, 168_000);
    }
}

#[test]
fn read_only_edit_guardrails_block_frozen_zone_and_allow_post_cutoff() {
    let mut coord = build_sample_coordinator();
    let policy = TailPolicy::default();
    assert!(
        coord
            .begin_freeze(
                "trk_piano",
                FreezeScope::UpToSlot(1),
                StemFormat::F32Stereo,
                "cache_guard",
                &policy,
                CacheEvictionPolicy::ReleaseOnUnfreeze,
            )
            .is_ok()
    );
    assert!(coord.commit_freeze("trk_piano", 42).is_ok());

    assert!(
        coord
            .apply_edit_checked("trk_piano", EditAction::ModifyClips, None)
            .is_err()
    );
    assert!(
        coord
            .apply_edit_checked("trk_piano", EditAction::ModifyMidiNotes, None)
            .is_err()
    );
    assert!(
        coord
            .apply_edit_checked("trk_piano", EditAction::EditPreCutoffPlugin, Some(0))
            .is_err()
    );
    assert!(
        coord
            .apply_edit_checked("trk_piano", EditAction::ReorderSlotsCrossingCutoff, Some(2))
            .is_err()
    );
    assert!(
        coord
            .apply_edit_checked("trk_piano", EditAction::ChangeRoutingUpstream, None)
            .is_err()
    );

    assert!(
        coord
            .apply_edit_checked("trk_piano", EditAction::EditPostCutoffPlugin, Some(2))
            .is_ok()
    );
    assert!(
        coord
            .apply_edit_checked("trk_piano", EditAction::AdjustFaderPanMuteSolo, None)
            .is_ok()
    );
    assert_eq!(
        coord.track("trk_piano").map(|t| t.post_cutoff_edit_count),
        Some(1)
    );
}

#[test]
fn dependency_change_marks_frozen_track_stale_and_refreeze_restores_clean_state() {
    let mut coord = build_sample_coordinator();
    let policy = TailPolicy::default();
    assert!(
        coord
            .begin_freeze(
                "trk_piano",
                FreezeScope::UpToSlot(2),
                StemFormat::F32Stereo,
                "cache_dep",
                &policy,
                CacheEvictionPolicy::ReleaseOnUnfreeze,
            )
            .is_ok()
    );
    assert!(coord.commit_freeze("trk_piano", 777).is_ok());

    let unchanged =
        coord.notify_dependency_changed(DependencyKind::TempoBpm, "master_clock", 1, 1001);
    assert!(unchanged.is_empty());
    assert_eq!(coord.track_state("trk_piano"), Some(FreezeState::Frozen));

    let affected =
        coord.notify_dependency_changed(DependencyKind::TempoBpm, "master_clock", 2, 1099);
    assert_eq!(affected, vec!["trk_piano".to_string()]);
    assert_eq!(coord.track_state("trk_piano"), Some(FreezeState::Stale));
    assert_eq!(coord.stale_reasons("trk_piano").len(), 1);

    let refrozen = coord.refreeze_stale_tracks(
        StemFormat::F32Stereo,
        &policy,
        CacheEvictionPolicy::ReleaseOnUnfreeze,
    );
    assert_eq!(refrozen, Ok(vec!["trk_piano".to_string()]));
    assert_eq!(coord.track_state("trk_piano"), Some(FreezeState::Frozen));
    assert!(coord.stale_reasons("trk_piano").is_empty());
}

#[test]
fn one_click_unfreeze_restores_plugins_and_releases_non_pinned_cache() {
    let mut coord = build_sample_coordinator();
    let policy = TailPolicy::default();
    assert!(
        coord
            .begin_freeze(
                "trk_piano",
                FreezeScope::UpToSlot(1),
                StemFormat::F32Stereo,
                "cache_unfreeze",
                &policy,
                CacheEvictionPolicy::ReleaseOnUnfreeze,
            )
            .is_ok()
    );
    assert!(coord.commit_freeze("trk_piano", 12_345).is_ok());

    let report = coord.unfreeze_track("trk_piano");
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.restored_plugins, 2);
        assert_eq!(r.released_cache_id, Some("cache_unfreeze".to_string()));
        assert_eq!(r.preserved_post_cutoff_slots, 3);
        assert!((r.cpu_restored_percent - 24.5).abs() < 1e-6);
    }
    assert_eq!(coord.track_state("trk_piano"), Some(FreezeState::Live));
    assert_eq!(coord.total_cache_bytes(), 0);
    assert!((coord.total_saved_cpu_percent() - 0.0).abs() < 1e-6);
}

#[test]
fn abort_freeze_rolls_back_state_and_wakes_plugins() {
    let mut coord = build_sample_coordinator();
    let policy = TailPolicy::default();
    assert!(
        coord
            .begin_freeze(
                "trk_piano",
                FreezeScope::FullTrack,
                StemFormat::F64Stereo,
                "cache_abort",
                &policy,
                CacheEvictionPolicy::KeepUntilUnfreeze,
            )
            .is_ok()
    );
    assert_eq!(coord.track_state("trk_piano"), Some(FreezeState::Rendering));
    assert!(coord.abort_freeze("trk_piano", "磁盘空间不足").is_ok());
    assert_eq!(coord.track_state("trk_piano"), Some(FreezeState::Live));
    assert_eq!(coord.total_cache_bytes(), 0);
    assert!((coord.total_saved_cpu_percent() - 0.0).abs() < 1e-6);
}

#[test]
fn cache_budget_and_pinned_archive_eviction_behave_correctly() {
    let mut tight = FreezeStemCacheCoordinator::new(1024);
    assert!(tight.register_track("trk_small", 48_000, 0, 10_000).is_ok());
    if let Ok(s) = PluginSlotSnapshot::new(0, "inst", PluginKind::Instrument, false, 1, 0.2, 5.0) {
        assert!(tight.upsert_plugin_slot("trk_small", s).is_ok());
    }
    let err = tight.begin_freeze(
        "trk_small",
        FreezeScope::FullTrack,
        StemFormat::F32Stereo,
        "cache_too_big",
        &TailPolicy::default(),
        CacheEvictionPolicy::ReleaseOnUnfreeze,
    );
    assert!(matches!(
        err,
        Err(FreezeSpecError::CacheBudgetExceeded { .. })
    ));

    let mut coord = build_sample_coordinator();
    assert!(
        coord
            .begin_freeze(
                "trk_piano",
                FreezeScope::FullTrack,
                StemFormat::F32Stereo,
                "cache_pinned",
                &TailPolicy::default(),
                CacheEvictionPolicy::PinForArchive,
            )
            .is_ok()
    );
    assert!(coord.commit_freeze("trk_piano", 88).is_ok());
    let report = coord.unfreeze_track("trk_piano");
    assert!(report.is_ok());
    assert_eq!(report.map(|r| r.released_cache_id), Ok(None));
    assert!(coord.cache("cache_pinned").is_some());
    assert_eq!(coord.evict_unreferenced_caches(), 0);
}

#[test]
fn error_messages_are_chinese_and_invalid_transitions_rejected() {
    let mut coord = build_sample_coordinator();
    let res = coord.unfreeze_track("trk_piano");
    assert!(matches!(
        res,
        Err(FreezeSpecError::InvalidStateTransition { .. })
    ));
    if let Err(err) = res {
        let msg = err.to_string();
        assert!(msg.contains("不允许"));
    }
    let missing = coord.track_state("no_such_track");
    assert_eq!(missing, None);
    let invalid_slot = coord.compute_tail_extension(
        "trk_piano",
        FreezeScope::UpToSlot(99),
        &TailPolicy::default(),
    );
    assert!(matches!(
        invalid_slot,
        Err(FreezeSpecError::InvalidCutoffSlot(99))
    ));
}
