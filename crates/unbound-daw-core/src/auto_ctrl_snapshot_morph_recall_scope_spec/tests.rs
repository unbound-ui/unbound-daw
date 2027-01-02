use std::collections::{BTreeMap, BTreeSet};

use super::{
    AbMorphConfig, AbMorphSlot, AbMorphState, CategoryTransitionOverride, CrossfadeCurve,
    DiffEntryStatus, DiscreteSwitchTiming, MixerSnapshot, ParameterCategory, ParameterDomain,
    ParameterEntry, ParameterKey, ParameterValue, RecallCategoryMask, RecallSafeMatchReason,
    RecallSafePolicy, RecallSafeWhitelist, RecallScopeFilter, RecallSession, SnapshotBank,
    SnapshotRecallError, TrackDescriptor, TrackFilterMode, TrackKind, TransitionConfig,
    compute_snapshot_diff_preview,
};

struct DemoParams {
    drum_fader_db: f64,
    drum_mute: bool,
    drum_route_bus: u32,
    vocal_fader_db: f64,
    vocal_pan: f64,
    vocal_send: f64,
    vocal_mute: bool,
    vocal_plug_bypass: bool,
    master_fader_db: f64,
}

fn build_demo_snapshot(
    id: &str,
    name: &str,
    order: u32,
    p: DemoParams,
) -> Result<MixerSnapshot, SnapshotRecallError> {
    let mut snap = MixerSnapshot::new(id, name, order)?;
    snap.register_track(TrackDescriptor::new(
        "trk_drums",
        "鼓组总线",
        TrackKind::AuxBus,
        Some("rhythm".to_string()),
    )?)?;
    snap.register_track(TrackDescriptor::new(
        "trk_vocal",
        "主唱人声",
        TrackKind::Audio,
        Some("lead".to_string()),
    )?)?;
    snap.register_track(TrackDescriptor::new(
        "trk_master",
        "母带总输出",
        TrackKind::MasterBus,
        Some("master".to_string()),
    )?)?;

    let items = [
        (
            ParameterKey::new("trk_drums", ParameterCategory::Fader, 0, "volume_db")?,
            ParameterValue::Continuous(p.drum_fader_db),
            ParameterDomain::fader_db(),
        ),
        (
            ParameterKey::new("trk_drums", ParameterCategory::Mute, 0, "mute")?,
            ParameterValue::DiscreteBool(p.drum_mute),
            ParameterDomain::discrete_flag(),
        ),
        (
            ParameterKey::new("trk_drums", ParameterCategory::Routing, 0, "out_bus")?,
            ParameterValue::DiscreteIndex(p.drum_route_bus),
            ParameterDomain::discrete_selector(8),
        ),
        (
            ParameterKey::new("trk_vocal", ParameterCategory::Fader, 0, "volume_db")?,
            ParameterValue::Continuous(p.vocal_fader_db),
            ParameterDomain::fader_db(),
        ),
        (
            ParameterKey::new("trk_vocal", ParameterCategory::Pan, 0, "pan")?,
            ParameterValue::Continuous(p.vocal_pan),
            ParameterDomain::pan_bipolar(),
        ),
        (
            ParameterKey::new("trk_vocal", ParameterCategory::SendLevel, 0, "reverb_send")?,
            ParameterValue::Continuous(p.vocal_send),
            ParameterDomain::normalized(),
        ),
        (
            ParameterKey::new("trk_vocal", ParameterCategory::Mute, 0, "mute")?,
            ParameterValue::DiscreteBool(p.vocal_mute),
            ParameterDomain::discrete_flag(),
        ),
        (
            ParameterKey::new(
                "trk_vocal",
                ParameterCategory::PluginBypass,
                0,
                "comp_bypass",
            )?,
            ParameterValue::DiscreteBool(p.vocal_plug_bypass),
            ParameterDomain::discrete_flag(),
        ),
        (
            ParameterKey::new("trk_master", ParameterCategory::Fader, 0, "volume_db")?,
            ParameterValue::Continuous(p.master_fader_db),
            ParameterDomain::fader_db(),
        ),
    ];
    for (key, value, domain) in items {
        snap.upsert_parameter(ParameterEntry::new(key, value, domain)?)?;
    }
    Ok(snap)
}

fn verse_params() -> DemoParams {
    DemoParams {
        drum_fader_db: -6.0,
        drum_mute: false,
        drum_route_bus: 1,
        vocal_fader_db: -4.0,
        vocal_pan: -0.2,
        vocal_send: 0.2,
        vocal_mute: false,
        vocal_plug_bypass: false,
        master_fader_db: 0.0,
    }
}

fn chorus_params() -> DemoParams {
    DemoParams {
        drum_fader_db: 0.0,
        drum_mute: true,
        drum_route_bus: 2,
        vocal_fader_db: 0.0,
        vocal_pan: 0.4,
        vocal_send: 0.8,
        vocal_mute: true,
        vocal_plug_bypass: true,
        master_fader_db: -1.5,
    }
}

#[test]
fn category_mask_operations_and_presets_work() {
    let all = RecallCategoryMask::all();
    assert_eq!(all.count(), 10);
    assert!(!all.is_empty());
    assert_eq!(all.categories().len(), 10);

    let cont = RecallCategoryMask::continuous_only();
    let disc = RecallCategoryMask::discrete_only();
    assert_eq!(cont.count(), 4);
    assert_eq!(disc.count(), 6);
    assert!(cont.intersection(disc).is_empty());
    assert_eq!(cont.union(disc), all);
    assert_eq!(all.difference(cont), disc);

    let mut custom = RecallCategoryMask::from_bits(0xffff_ffff);
    assert_eq!(custom, all);
    custom.remove(ParameterCategory::Solo);
    assert!(!custom.contains(ParameterCategory::Solo));
    custom.insert(ParameterCategory::Solo);
    assert_eq!(custom.bits(), all.bits());

    for cat in ParameterCategory::all() {
        assert!(!cat.display_name_zh().is_empty());
        assert_ne!(cat.is_continuous(), cat.is_discrete());
    }
}

#[test]
fn recall_scope_filter_track_modes_and_overrides() -> Result<(), SnapshotRecallError> {
    let snap = build_demo_snapshot("s1", "主歌场景", 1, verse_params())?;
    let drum_fader = ParameterKey::new("trk_drums", ParameterCategory::Fader, 0, "volume_db")?;
    let drum_mute = ParameterKey::new("trk_drums", ParameterCategory::Mute, 0, "mute")?;
    let vocal_send =
        ParameterKey::new("trk_vocal", ParameterCategory::SendLevel, 0, "reverb_send")?;

    let mut scope = RecallScopeFilter::levels_and_pan_only();
    assert!(scope.allows_parameter(&drum_fader, snap.tracks.get("trk_drums")));
    assert!(!scope.allows_parameter(&drum_mute, snap.tracks.get("trk_drums")));
    assert!(!scope.allows_parameter(&vocal_send, snap.tracks.get("trk_vocal")));

    scope.set_track_category_override(
        "trk_drums",
        RecallCategoryMask::from_categories(&[ParameterCategory::Mute]),
    )?;
    assert!(!scope.allows_parameter(&drum_fader, snap.tracks.get("trk_drums")));
    assert!(scope.allows_parameter(&drum_mute, snap.tracks.get("trk_drums")));

    scope.explicit_include_keys.insert(vocal_send.clone());
    assert!(scope.allows_parameter(&vocal_send, snap.tracks.get("trk_vocal")));
    scope.explicit_exclude_keys.insert(drum_mute.clone());
    assert!(!scope.allows_parameter(&drum_mute, snap.tracks.get("trk_drums")));

    let mut by_kind = RecallScopeFilter::full_mix();
    by_kind.track_mode = TrackFilterMode::ByTrackKinds(BTreeSet::from([TrackKind::Audio]));
    assert!(by_kind.allows_parameter(&vocal_send, snap.tracks.get("trk_vocal")));
    assert!(!by_kind.allows_parameter(&drum_fader, snap.tracks.get("trk_drums")));

    let mut by_group = RecallScopeFilter::full_mix();
    by_group.track_mode = TrackFilterMode::ByGroupTags(BTreeSet::from(["rhythm".to_string()]));
    assert!(by_group.allows_parameter(&drum_fader, snap.tracks.get("trk_drums")));
    assert!(!by_group.allows_parameter(&vocal_send, snap.tracks.get("trk_vocal")));

    let ids = BTreeSet::from(["trk_vocal".to_string()]);
    let mut include_only = RecallScopeFilter::full_mix();
    include_only.track_mode = TrackFilterMode::IncludeOnly(ids.clone());
    assert!(include_only.allows_track("trk_vocal", None));
    assert!(!include_only.allows_track("trk_drums", None));

    let mut exclude_tracks = RecallScopeFilter::full_mix();
    exclude_tracks.track_mode = TrackFilterMode::ExcludeTracks(ids);
    assert!(!exclude_tracks.allows_track("trk_vocal", None));
    assert!(exclude_tracks.allows_track("trk_drums", None));
    Ok(())
}

#[test]
fn recall_safe_whitelist_priority_and_override_policy() -> Result<(), SnapshotRecallError> {
    let mut safe = RecallSafeWhitelist::live_vocal_and_master_preset("trk_vocal", "trk_master")?;
    let master_fader = ParameterKey::new("trk_master", ParameterCategory::Fader, 0, "volume_db")?;
    let vocal_mute = ParameterKey::new("trk_vocal", ParameterCategory::Mute, 0, "mute")?;
    let drum_solo = ParameterKey::new("trk_drums", ParameterCategory::Solo, 0, "solo")?;
    let vocal_send =
        ParameterKey::new("trk_vocal", ParameterCategory::SendLevel, 0, "reverb_send")?;
    safe.protect_key(vocal_send.clone())?;

    assert_eq!(
        safe.protection_reason(&master_fader, false),
        Some(RecallSafeMatchReason::ProtectedTrack)
    );
    assert_eq!(
        safe.protection_reason(&vocal_mute, false),
        Some(RecallSafeMatchReason::ProtectedTrackCategory)
    );
    assert_eq!(
        safe.protection_reason(&drum_solo, false),
        Some(RecallSafeMatchReason::GlobalProtectedCategory)
    );
    assert_eq!(
        safe.protection_reason(&vocal_send, false),
        Some(RecallSafeMatchReason::ProtectedParameterKey)
    );
    assert_eq!(
        safe.protection_reason(&master_fader, true),
        Some(RecallSafeMatchReason::ProtectedTrack)
    );

    for reason in [
        RecallSafeMatchReason::ProtectedTrack,
        RecallSafeMatchReason::ProtectedTrackCategory,
        RecallSafeMatchReason::GlobalProtectedCategory,
        RecallSafeMatchReason::ProtectedParameterKey,
    ] {
        assert!(!reason.display_name_zh().is_empty());
    }

    safe.policy = RecallSafePolicy::AllowForceOverride;
    assert_eq!(safe.protection_reason(&master_fader, true), None);
    assert!(safe.unprotect_track("trk_master"));
    assert_eq!(safe.protection_reason(&master_fader, false), None);
    Ok(())
}

#[test]
fn crossfade_curves_and_discrete_switch_timings() {
    for curve in [
        CrossfadeCurve::Linear,
        CrossfadeCurve::EqualPower,
        CrossfadeCurve::Smoothstep,
        CrossfadeCurve::ExponentialIn,
        CrossfadeCurve::ExponentialOut,
        CrossfadeCurve::SCurve,
        CrossfadeCurve::LogarithmicFader,
    ] {
        assert!(curve.evaluate(0.0).abs() < 1e-9);
        assert!((curve.evaluate(1.0) - 1.0).abs() < 1e-9);
        let mid = curve.evaluate(0.5);
        assert!(mid > 0.0 && mid < 1.0);
    }

    assert!(DiscreteSwitchTiming::AtStart.should_switch(0.0));
    assert!(!DiscreteSwitchTiming::AtMidpoint.should_switch(0.49));
    assert!(DiscreteSwitchTiming::AtMidpoint.should_switch(0.50));
    assert!(!DiscreteSwitchTiming::AtEnd.should_switch(0.99));
    assert!(DiscreteSwitchTiming::AtEnd.should_switch(1.0));
    assert!(!DiscreteSwitchTiming::AtThreshold(0.75).should_switch(0.74));
    assert!(DiscreteSwitchTiming::AtThreshold(0.75).should_switch(0.75));
    assert!(!DiscreteSwitchTiming::HoldSource.should_switch(1.0));
    assert_eq!(DiscreteSwitchTiming::HoldSource.switch_point_ratio(), None);
}

#[test]
fn diff_preview_and_smooth_recall_session_execution() -> Result<(), SnapshotRecallError> {
    let verse = build_demo_snapshot("scene_verse", "主歌", 1, verse_params())?;
    let chorus = build_demo_snapshot("scene_chorus", "副歌", 2, chorus_params())?;
    assert_ne!(verse.fingerprint_fnv1a(), chorus.fingerprint_fnv1a());
    assert_eq!(verse.track_parameter_count("trk_vocal"), 5);

    let scope = RecallScopeFilter::full_mix();
    let safe = RecallSafeWhitelist::live_vocal_and_master_preset("trk_vocal", "trk_master")?;
    let mut transition = TransitionConfig::smooth_default(1000.0)?;
    transition.set_category_override(
        ParameterCategory::Mute,
        CategoryTransitionOverride {
            duration_ms: 1000.0,
            delay_ms: 0.0,
            curve: CrossfadeCurve::Linear,
            discrete_timing: Some(DiscreteSwitchTiming::AtEnd),
        },
    )?;
    transition.set_category_override(
        ParameterCategory::PluginBypass,
        CategoryTransitionOverride {
            duration_ms: 800.0,
            delay_ms: 200.0,
            curve: CrossfadeCurve::Linear,
            discrete_timing: Some(DiscreteSwitchTiming::AtMidpoint),
        },
    )?;

    let preview = compute_snapshot_diff_preview(&verse, &chorus, &scope, &safe, &transition)?;
    assert_eq!(preview.total_protected_by_safe, 2);
    assert_eq!(preview.total_will_apply, 7);
    assert_eq!(preview.total_blocked_by_scope, 0);
    assert!((preview.estimated_total_duration_ms - 1000.0).abs() < 1e-6);

    let drum_mute_diff = preview
        .entries
        .iter()
        .find(|e| e.key.track_id == "trk_drums" && e.key.category == ParameterCategory::Mute);
    assert_eq!(
        drum_mute_diff.map(|e| e.status),
        Some(DiffEntryStatus::WillApplyDiscrete)
    );
    assert_eq!(
        drum_mute_diff.and_then(|e| e.discrete_switch_at_ms),
        Some(1000.0)
    );

    let mut session = RecallSession::new(verse, chorus, scope, safe, transition)?;
    assert!(session.diff_preview().is_ok());

    let drum_fader_key = ParameterKey::new("trk_drums", ParameterCategory::Fader, 0, "volume_db")?;
    let drum_mute_key = ParameterKey::new("trk_drums", ParameterCategory::Mute, 0, "mute")?;
    let master_fader_key =
        ParameterKey::new("trk_master", ParameterCategory::Fader, 0, "volume_db")?;

    let mid = session.advance_ms(500.0)?;
    assert!(!session.is_completed());
    assert!((session.elapsed_ms() - 500.0).abs() < 1e-6);
    assert_eq!(
        mid.values
            .get(&drum_fader_key)
            .and_then(|v| v.as_continuous()),
        Some(-3.0)
    );
    assert_eq!(
        mid.values.get(&drum_mute_key),
        Some(&ParameterValue::DiscreteBool(false))
    );
    assert_eq!(
        mid.values
            .get(&master_fader_key)
            .and_then(|v| v.as_continuous()),
        Some(0.0)
    );

    let end = session.advance_ms(500.0)?;
    assert!(session.is_completed());
    assert!(end.is_complete);
    assert_eq!(
        end.values
            .get(&drum_fader_key)
            .and_then(|v| v.as_continuous()),
        Some(0.0)
    );
    assert_eq!(
        end.values.get(&drum_mute_key),
        Some(&ParameterValue::DiscreteBool(true))
    );
    assert!(end.switched_discrete_keys.contains(&drum_mute_key));
    assert!(end.skipped_safe_keys.contains(&master_fader_key));

    let trajectory = session.sample_trajectory(5)?;
    assert_eq!(trajectory.len(), 5);
    assert!(trajectory[4].is_complete);
    Ok(())
}

#[test]
fn ab_morph_interpolation_hysteresis_swap_and_capture() -> Result<(), SnapshotRecallError> {
    let snap_a = build_demo_snapshot("var_a", "变体A", 1, verse_params())?;
    let snap_b = build_demo_snapshot("var_b", "变体B", 2, chorus_params())?;
    let mut base_p = verse_params();
    base_p.master_fader_db = -0.5;
    let baseline = build_demo_snapshot("live_base", "实时混音", 0, base_p)?;

    let scope = RecallScopeFilter::full_mix();
    let safe = RecallSafeWhitelist::live_vocal_and_master_preset("trk_vocal", "trk_master")?;
    let mut cfg = AbMorphConfig::default_config();
    cfg.curve = CrossfadeCurve::Linear;
    cfg.discrete_hysteresis = 0.10;
    cfg.set_track_weight("trk_vocal", 0.5)?;

    let mut morph = AbMorphState::new(snap_a, snap_b, baseline, scope, safe, cfg)?;
    assert!(morph.preview_a_to_b_diff().is_ok());
    assert_eq!(morph.slot_snapshot(AbMorphSlot::SlotA).snapshot_id, "var_a");
    assert_eq!(morph.slot_snapshot(AbMorphSlot::SlotB).snapshot_id, "var_b");

    let drum_mute_key = ParameterKey::new("trk_drums", ParameterCategory::Mute, 0, "mute")?;
    let vocal_fader_key = ParameterKey::new("trk_vocal", ParameterCategory::Fader, 0, "volume_db")?;
    let master_fader_key =
        ParameterKey::new("trk_master", ParameterCategory::Fader, 0, "volume_db")?;

    let eval_52 = morph.set_position(0.52)?;
    assert_eq!(
        eval_52.values.get(&drum_mute_key),
        Some(&ParameterValue::DiscreteBool(false))
    );

    let eval_60 = morph.set_position(0.60)?;
    assert_eq!(
        eval_60.values.get(&drum_mute_key),
        Some(&ParameterValue::DiscreteBool(true))
    );
    assert_eq!(
        eval_60
            .values
            .get(&vocal_fader_key)
            .and_then(|v| v.as_continuous()),
        Some(-2.8)
    );
    assert_eq!(
        eval_60
            .values
            .get(&master_fader_key)
            .and_then(|v| v.as_continuous()),
        Some(-0.5)
    );
    assert_eq!(eval_60.protected_safe_count, 2);

    let eval_48 = morph.set_position(0.48)?;
    assert_eq!(
        eval_48.values.get(&drum_mute_key),
        Some(&ParameterValue::DiscreteBool(true))
    );

    let eval_40 = morph.set_position(0.40)?;
    assert_eq!(
        eval_40.values.get(&drum_mute_key),
        Some(&ParameterValue::DiscreteBool(false))
    );

    let captured = morph.capture_morphed_snapshot("morph_cap", "中间态快照", 9)?;
    assert_eq!(
        captured
            .get_parameter(&master_fader_key)
            .and_then(|e| e.value.as_continuous()),
        Some(-0.5)
    );

    morph.set_locked(true);
    assert!(morph.is_locked());
    assert_eq!(
        morph.set_position(0.2),
        Err(SnapshotRecallError::MorphLocked)
    );
    morph.set_locked(false);

    let swapped = morph.swap_a_b()?;
    assert!((morph.position() - 0.60).abs() < 1e-9);
    assert!(swapped.digest != 0);
    morph.copy_slot(AbMorphSlot::SlotA, AbMorphSlot::SlotB)?;
    assert_eq!(
        morph.slot_snapshot(AbMorphSlot::SlotA).snapshot_id,
        morph.slot_snapshot(AbMorphSlot::SlotB).snapshot_id
    );
    Ok(())
}

#[test]
fn snapshot_bank_and_chinese_error_validation() -> Result<(), SnapshotRecallError> {
    let mut bank = SnapshotBank::new(RecallSafeWhitelist::new(RecallSafePolicy::StrictProtect))?;
    let s1 = build_demo_snapshot("s_intro", "前奏", 20, verse_params())?;
    let s2 = build_demo_snapshot("s_drop", "高潮", 10, chorus_params())?;

    bank.register_snapshot(s1.clone())?;
    bank.register_snapshot(s2)?;
    assert_eq!(
        bank.ordered_snapshot_ids(),
        vec!["s_drop".to_string(), "s_intro".to_string()]
    );
    assert!(bank.active_safe_whitelist().enabled);

    let dup_err = bank.register_snapshot(s1);
    assert!(matches!(
        dup_err,
        Err(SnapshotRecallError::DuplicateSnapshotId(_))
    ));
    if let Err(err) = dup_err {
        assert!(err.to_string().contains("已存在"));
    }

    bank.register_scope_preset("自定义发送", RecallScopeFilter::sends_and_plugins_only())?;
    let instant = TransitionConfig::instant();
    assert!(
        bank.preview_recall("s_intro", "s_drop", "自定义发送", &instant)
            .is_ok()
    );
    assert!(
        bank.create_recall_session("s_intro", "s_drop", "仅静音与路由", instant)
            .is_ok()
    );
    assert!(
        bank.create_ab_morph(
            "s_intro",
            "s_drop",
            "s_intro",
            "全混音召回",
            AbMorphConfig::default_config(),
        )
        .is_ok()
    );
    assert!(bank.remove_snapshot("s_drop").is_ok());
    assert!(matches!(
        bank.get_snapshot("s_drop"),
        Err(SnapshotRecallError::SnapshotNotFound(_))
    ));

    let empty_scope = RecallScopeFilter {
        global_categories: RecallCategoryMask::empty(),
        track_mode: TrackFilterMode::AllTracks,
        track_category_overrides: BTreeMap::new(),
        explicit_include_keys: BTreeSet::new(),
        explicit_exclude_keys: BTreeSet::new(),
    };
    let scope_err = empty_scope.validate();
    assert_eq!(scope_err, Err(SnapshotRecallError::EmptyRecallScope));
    if let Err(err) = scope_err {
        assert!(err.to_string().contains("召回作用域掩码为空"));
    }
    assert!(matches!(
        TransitionConfig::smooth_default(-5.0),
        Err(SnapshotRecallError::InvalidTransitionDuration(_))
    ));
    assert!(matches!(
        DiscreteSwitchTiming::AtThreshold(1.5).validate(),
        Err(SnapshotRecallError::InvalidSwitchThreshold(_))
    ));
    assert!(matches!(
        ParameterKey::new("   ", ParameterCategory::Fader, 0, "vol"),
        Err(SnapshotRecallError::EmptyIdentifier(_))
    ));
    Ok(())
}
