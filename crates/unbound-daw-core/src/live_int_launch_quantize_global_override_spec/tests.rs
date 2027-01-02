use super::*;

fn make_resolver() -> LaunchQuantizeResolver {
    let sig = TimeSignature::standard_four_four();
    let policy = LaunchPolicyConfig::default_policy();
    LaunchQuantizeResolver::new(sig, policy)
        .ok()
        .unwrap_or_else(|| LaunchQuantizeResolver {
            signature: sig,
            policy,
            track_defaults: BTreeMap::new(),
            scene_defaults: BTreeMap::new(),
            clips: BTreeMap::new(),
            history_seq: 0,
            decision_counts: BTreeMap::new(),
            active_immediate_clips: BTreeSet::new(),
        })
}

#[test]
fn hierarchy_priority_order_is_respected() {
    let mut resolver = make_resolver();
    assert!(
        resolver
            .set_scene_default(1, QuantizationGrid::Bar2)
            .is_ok()
    );
    assert!(
        resolver
            .set_track_default(10, QuantizationGrid::Quarter)
            .is_ok()
    );

    let clip_global = ClipQuantizeConfig::new(100, 99, 99);
    let clip_scene = ClipQuantizeConfig::new(101, 99, 1);
    let clip_track = ClipQuantizeConfig::new(102, 10, 1);
    let mut clip_override = ClipQuantizeConfig::new(103, 10, 1);
    clip_override.override_grid = Some(QuantizationGrid::Sixteenth);

    assert!(resolver.register_clip(clip_global).is_ok());
    assert!(resolver.register_clip(clip_scene).is_ok());
    assert!(resolver.register_clip(clip_track).is_ok());
    assert!(resolver.register_clip(clip_override).is_ok());

    let d_global = resolver.resolve_clip(100);
    assert!(matches!(
        d_global,
        Ok(ResolvedQuantizeDecision {
            effective_grid: QuantizationGrid::Bar1,
            source: QuantizeSource::GlobalDefault,
            grid_ticks: 3840,
            overridden_by_global: false,
            ..
        })
    ));

    let d_scene = resolver.resolve_clip(101);
    assert!(matches!(
        d_scene,
        Ok(ResolvedQuantizeDecision {
            effective_grid: QuantizationGrid::Bar2,
            source: QuantizeSource::SceneDefault,
            grid_ticks: 7680,
            overridden_by_global: false,
            ..
        })
    ));

    let d_track = resolver.resolve_clip(102);
    assert!(matches!(
        d_track,
        Ok(ResolvedQuantizeDecision {
            effective_grid: QuantizationGrid::Quarter,
            source: QuantizeSource::TrackDefault,
            grid_ticks: 960,
            overridden_by_global: false,
            ..
        })
    ));

    let d_override = resolver.resolve_clip(103);
    assert!(matches!(
        d_override,
        Ok(ResolvedQuantizeDecision {
            effective_grid: QuantizationGrid::Sixteenth,
            source: QuantizeSource::ClipOverride,
            grid_ticks: 240,
            overridden_by_global: false,
            ..
        })
    ));
}

#[test]
fn global_override_modes_and_immediate_bypass_semantics() {
    let mut resolver = make_resolver();

    let mut clip_imm = ClipQuantizeConfig::new(1, 1, 1);
    clip_imm.override_grid = Some(QuantizationGrid::None);
    let mut clip_locked = ClipQuantizeConfig::new(2, 1, 1);
    clip_locked.override_grid = Some(QuantizationGrid::Eighth);
    clip_locked.lock_clip_priority = true;
    let mut clip_normal = ClipQuantizeConfig::new(3, 1, 1);
    clip_normal.override_grid = Some(QuantizationGrid::Half);

    assert!(resolver.register_clip(clip_imm).is_ok());
    assert!(resolver.register_clip(clip_locked).is_ok());
    assert!(resolver.register_clip(clip_normal).is_ok());

    assert!(
        resolver
            .set_global_override(
                GlobalOverrideMode::OverrideAllExceptImmediate,
                Some(QuantizationGrid::Quarter),
            )
            .is_ok()
    );

    assert_eq!(resolver.active_immediate_clip_ids(), vec![1]);
    assert!(matches!(
        resolver.resolve_clip(1),
        Ok(ResolvedQuantizeDecision {
            effective_grid: QuantizationGrid::None,
            source: QuantizeSource::ClipImmediateBypass,
            immediate_bypass: true,
            overridden_by_global: false,
            ..
        })
    ));
    assert!(matches!(
        resolver.resolve_clip(2),
        Ok(ResolvedQuantizeDecision {
            effective_grid: QuantizationGrid::Eighth,
            source: QuantizeSource::ClipOverride,
            overridden_by_global: false,
            ..
        })
    ));
    assert!(matches!(
        resolver.resolve_clip(3),
        Ok(ResolvedQuantizeDecision {
            effective_grid: QuantizationGrid::Quarter,
            source: QuantizeSource::GlobalForced,
            overridden_by_global: true,
            ..
        })
    ));

    assert!(
        resolver
            .set_global_override(
                GlobalOverrideMode::ForceGlobalGrid,
                Some(QuantizationGrid::Bar1),
            )
            .is_ok()
    );
    assert!(resolver.active_immediate_clip_ids().is_empty());
    assert!(matches!(
        resolver.resolve_clip(1),
        Ok(ResolvedQuantizeDecision {
            effective_grid: QuantizationGrid::Bar1,
            source: QuantizeSource::GlobalForced,
            immediate_bypass: false,
            overridden_by_global: true,
            ..
        })
    ));

    assert!(
        resolver
            .set_global_override(GlobalOverrideMode::ForceImmediateBypass, None)
            .is_ok()
    );
    assert_eq!(resolver.active_immediate_clip_ids(), vec![1, 2, 3]);
    assert!(matches!(
        resolver.resolve_clip(3),
        Ok(ResolvedQuantizeDecision {
            effective_grid: QuantizationGrid::None,
            source: QuantizeSource::GlobalImmediateBypass,
            immediate_bypass: true,
            overridden_by_global: true,
            ..
        })
    ));
}

#[test]
fn schedule_launch_handles_exact_boundary_and_late_window() {
    let sig = TimeSignature::standard_four_four();
    let policy = LaunchPolicyConfig {
        global_default: QuantizationGrid::Quarter,
        global_override_mode: GlobalOverrideMode::FollowHierarchy,
        global_override_grid: None,
        late_trigger_window_ticks: 60,
        snap_exact_boundary_now: true,
        max_pending_entries: 64,
    };
    let mut resolver = match LaunchQuantizeResolver::new(sig, policy) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "初始化失败: {err}");
            return;
        }
    };
    assert!(
        resolver
            .register_clip(ClipQuantizeConfig::new(7, 1, 1))
            .is_ok()
    );

    let exact = resolver.schedule_launch(7, 1920);
    assert!(matches!(
        exact,
        Ok(LaunchSchedulePlan {
            scheduled_tick: 1920,
            wait_ticks: 0,
            late_compensated: false,
            ..
        })
    ));

    let late = resolver.schedule_launch(7, 1970);
    assert!(matches!(
        late,
        Ok(LaunchSchedulePlan {
            scheduled_tick: 1970,
            wait_ticks: 0,
            late_compensated: true,
            ..
        })
    ));

    let next_beat = resolver.schedule_launch(7, 2000);
    assert!(matches!(
        next_beat,
        Ok(LaunchSchedulePlan {
            scheduled_tick: 2880,
            wait_ticks: 880,
            late_compensated: false,
            ..
        })
    ));
}

#[test]
fn immediate_bypass_forbidden_and_missing_override_grid_errors_are_chinese() {
    let mut resolver = make_resolver();
    let mut clip = ClipQuantizeConfig::new(42, 1, 1);
    clip.allow_immediate_bypass = false;
    clip.override_grid = Some(QuantizationGrid::None);

    let err_bypass = resolver.register_clip(clip);
    assert!(matches!(
        err_bypass,
        Err(LaunchQuantizeError::ImmediateBypassForbidden { clip_id: 42 })
    ));
    if let Err(err) = err_bypass {
        assert!(err.to_string().contains("即时直通"));
    }

    let err_missing = resolver.set_global_override(GlobalOverrideMode::ForceGlobalGrid, None);
    assert!(matches!(
        err_missing,
        Err(LaunchQuantizeError::MissingGlobalOverrideGrid { .. })
    ));
    if let Err(err) = err_missing {
        assert!(err.to_string().contains("全局覆盖量化网格"));
    }
}

#[test]
fn triplet_and_time_signature_validation_checks_ppq_divisor() {
    let sig_odd = TimeSignature {
        numerator: 3,
        denominator: 4,
        ppq: 100,
    };
    let err = QuantizationGrid::EighthTriplet.ticks_for_signature(sig_odd);
    assert!(matches!(
        err,
        Err(LaunchQuantizeError::UnsupportedGridDivisor { ppq: 100, .. })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("无法整除"));
    }

    let sig_three_four = TimeSignature {
        numerator: 3,
        denominator: 4,
        ppq: 960,
    };
    assert_eq!(
        QuantizationGrid::Bar1.ticks_for_signature(sig_three_four),
        Ok(2880)
    );
    assert_eq!(
        QuantizationGrid::SixteenthTriplet.ticks_for_signature(sig_three_four),
        Ok(160)
    );
}

#[test]
fn batch_schedule_and_telemetry_fingerprint_are_deterministic() {
    let mut resolver = make_resolver();
    let mut clip_imm = ClipQuantizeConfig::new(11, 1, 1);
    clip_imm.override_grid = Some(QuantizationGrid::None);
    let clip_normal = ClipQuantizeConfig::new(12, 1, 1);

    assert!(resolver.register_clip(clip_imm).is_ok());
    assert!(resolver.register_clip(clip_normal).is_ok());
    assert!(
        resolver
            .set_global_override(
                GlobalOverrideMode::OverrideOnlyUnsetClips,
                Some(QuantizationGrid::Eighth),
            )
            .is_ok()
    );

    let fp_before = resolver.compute_state_fingerprint();
    let summary = resolver.schedule_batch(&[(11, 100), (12, 100)]);
    assert!(matches!(
        summary,
        Ok(BatchScheduleSummary {
            immediate_count: 1,
            quantized_count: 1,
            global_override_count: 1,
            max_wait_ticks: 380,
            ..
        })
    ));

    let snap = resolver.telemetry_snapshot();
    assert_eq!(snap.total_clips, 2);
    assert_eq!(snap.active_immediate_clips, 1);
    assert_ne!(snap.fingerprint, fp_before);
    assert_eq!(
        snap.decision_counts
            .get(&QuantizeSource::ClipImmediateBypass),
        Some(&1)
    );
    assert_eq!(
        snap.decision_counts
            .get(&QuantizeSource::GlobalOverrideFallback),
        Some(&1)
    );
}
