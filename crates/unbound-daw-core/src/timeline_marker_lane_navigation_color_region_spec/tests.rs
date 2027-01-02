use std::collections::BTreeSet;

use super::{
    BbtPosition, MarkerKind, MarkerLaneManager, ModifierMask, NavigationAction, NavigationFilter,
    OverlapPolicy, RegionColor, RegionColorPreset, RegionKind, SampleClockConfig, ShortcutChord,
    ShortcutKey, SpecError,
};

fn default_clock() -> Result<SampleClockConfig, SpecError> {
    SampleClockConfig::new(48_000, 960, 120_000, 4, 4)
}

fn contains_cjk(text: &str) -> bool {
    text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
}

#[test]
fn color_parsing_and_contrast_work() -> Result<(), SpecError> {
    let blue = RegionColor::from_preset(RegionColorPreset::OceanBlue);
    assert_eq!(blue.to_hex(), "#2563EBFF");
    let parsed_rgb = RegionColor::from_hex("#10b981")?;
    assert_eq!(
        parsed_rgb,
        RegionColor::from_preset(RegionColorPreset::EmeraldGreen)
    );
    let parsed_rgba = RegionColor::from_hex("f59e0b80")?;
    assert_eq!(parsed_rgba.alpha, 0x80);
    assert!(RegionColor::from_rgba_bytes(250, 250, 250, 255).prefers_dark_foreground());
    assert!(!RegionColor::from_rgba_bytes(10, 10, 20, 255).prefers_dark_foreground());
    let err = RegionColor::from_hex("#12345");
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(contains_cjk(&e.to_string()));
    }
    Ok(())
}

#[test]
fn sample_clock_conversions_and_snap_work() -> Result<(), SpecError> {
    let clock = default_clock()?;
    assert_eq!(clock.ticks_per_beat(), 960);
    assert_eq!(clock.ticks_per_bar(), 3840);
    assert_eq!(clock.frame_to_tick(24_000), 960);
    assert_eq!(clock.tick_to_frame(960), 24_000);
    assert_eq!(clock.frame_to_millis(48_000), 1000);

    let bbt = clock.tick_to_bbt(3840 + 960 + 120);
    assert_eq!(
        bbt,
        BbtPosition {
            bar: 2,
            beat: 2,
            tick: 120
        }
    );
    assert_eq!(clock.bbt_to_tick(bbt)?, 3840 + 960 + 120);
    assert_eq!(clock.snap_tick_to_division(900, 4)?, 960);
    assert_eq!(clock.snap_tick_to_division(100, 4)?, 0);

    assert!(SampleClockConfig::new(0, 960, 120_000, 4, 4).is_err());
    assert!(SampleClockConfig::new(48_000, 960, 120_000, 4, 3).is_err());
    Ok(())
}

#[test]
fn marker_crud_quota_lock_and_slot_conflicts() -> Result<(), SpecError> {
    let mut mgr = MarkerLaneManager::new(default_clock()?)?;
    let lane = mgr.create_lane(
        "主导航轨",
        RegionColor::from_preset(RegionColorPreset::OceanBlue),
        2,
        4,
    )?;
    let m1 = mgr.add_marker(lane, "前奏", MarkerKind::Locator, 0, None, "开场", Some(1))?;
    let _m2 = mgr.add_marker(lane, "主歌", MarkerKind::Cue, 48_000, None, "入唱", Some(2))?;

    let quota_err = mgr.add_marker(lane, "副歌", MarkerKind::Chapter, 96_000, None, "", None);
    assert!(matches!(quota_err, Err(SpecError::QuotaExceeded(_))));

    let mut mgr2 = MarkerLaneManager::new(default_clock()?)?;
    let lane2 = mgr2.create_lane(
        "主轨",
        RegionColor::from_preset(RegionColorPreset::TealCyan),
        8,
        8,
    )?;
    let a = mgr2.add_marker(lane2, "A", MarkerKind::Cue, 1000, None, "", Some(3))?;
    let dup = mgr2.add_marker(lane2, "B", MarkerKind::Cue, 2000, None, "", Some(3));
    assert!(matches!(dup, Err(SpecError::Conflict(_))));
    mgr2.assign_marker_slot(a, None)?;
    let b = mgr2.add_marker(lane2, "B", MarkerKind::Cue, 2000, None, "", Some(3))?;
    assert_eq!(
        mgr2.markers().get(&b).and_then(|m| m.shortcut_slot),
        Some(3)
    );

    mgr.set_marker_locked(m1, true)?;
    assert!(matches!(
        mgr.move_marker(m1, 500),
        Err(SpecError::Locked(_))
    ));
    assert!(matches!(mgr.remove_marker(m1), Err(SpecError::Locked(_))));

    mgr.set_lane_locked(lane, true)?;
    assert!(matches!(
        mgr.add_region(
            lane,
            "循环",
            RegionKind::Loop,
            0,
            48_000,
            None,
            128,
            &[],
            OverlapPolicy::Allow
        ),
        Err(SpecError::Locked(_))
    ));
    Ok(())
}

#[test]
fn color_region_overlap_policies_split_merge_move() -> Result<(), SpecError> {
    let mut mgr = MarkerLaneManager::new(default_clock()?)?;
    let lane = mgr.create_lane(
        "结构轨",
        RegionColor::from_preset(RegionColorPreset::EmeraldGreen),
        16,
        16,
    )?;
    let r1 = mgr.add_region(
        lane,
        "主歌",
        RegionKind::Verse,
        0,
        100_000,
        None,
        180,
        &["人声", "主段落"],
        OverlapPolicy::Reject,
    )?;
    let reject = mgr.add_region(
        lane,
        "冲突段",
        RegionKind::Bridge,
        50_000,
        120_000,
        None,
        180,
        &[],
        OverlapPolicy::Reject,
    );
    assert!(matches!(reject, Err(SpecError::Conflict(_))));

    let r_mid = mgr.add_region(
        lane,
        "插曲",
        RegionKind::Bridge,
        20_000,
        60_000,
        Some(RegionColor::from_preset(RegionColorPreset::AmberGold)),
        200,
        &["过渡"],
        OverlapPolicy::TrimExisting,
    )?;
    assert_eq!(mgr.regions().len(), 3);
    assert_eq!(
        mgr.regions().get(&r1).map(|r| (r.start_frame, r.end_frame)),
        Some((0, 20_000))
    );
    assert_eq!(
        mgr.regions().get(&r_mid).map(|r| r.duration_frames()),
        Some(40_000)
    );

    let pushed = mgr.add_region(
        lane,
        "尾声",
        RegionKind::Outro,
        10_000,
        30_000,
        None,
        180,
        &[],
        OverlapPolicy::PushRight,
    )?;
    assert_eq!(
        mgr.regions().get(&pushed).map(|r| r.start_frame),
        Some(100_000)
    );

    let (left_id, right_id) = mgr.split_region(r_mid, 40_000)?;
    assert_eq!(
        mgr.regions().get(&left_id).map(|r| r.end_frame),
        Some(40_000)
    );
    assert_eq!(
        mgr.regions().get(&right_id).map(|r| r.start_frame),
        Some(40_000)
    );

    let merged = mgr.merge_regions(left_id, right_id, "插曲合并")?;
    assert_eq!(
        mgr.regions()
            .get(&merged)
            .map(|r| (r.start_frame, r.end_frame)),
        Some((20_000, 60_000))
    );

    mgr.move_region(merged, 5_000)?;
    assert_eq!(
        mgr.regions().get(&merged).map(|r| r.start_frame),
        Some(25_000)
    );
    assert!(matches!(
        mgr.move_region(merged, -100_000),
        Err(SpecError::InvalidInput(_))
    ));
    Ok(())
}

#[test]
fn shortcut_navigation_wrap_deadzone_and_history_work() -> Result<(), SpecError> {
    let mut mgr = MarkerLaneManager::new(default_clock()?)?;
    let lane = mgr.create_lane(
        "标记轨",
        RegionColor::from_preset(RegionColorPreset::VioletPurple),
        16,
        16,
    )?;
    let _m1 = mgr.add_marker(lane, "前奏", MarkerKind::Locator, 0, None, "", Some(1))?;
    let m2 = mgr.add_marker(lane, "主歌", MarkerKind::Cue, 48_000, None, "", Some(2))?;
    let _m3 = mgr.add_marker(lane, "副歌", MarkerKind::Chapter, 96_000, None, "", Some(3))?;
    let _r1 = mgr.add_region(
        lane,
        "主歌区",
        RegionKind::Verse,
        48_000,
        96_000,
        None,
        180,
        &["vocal"],
        OverlapPolicy::Allow,
    )?;
    let _r2 = mgr.add_region(
        lane,
        "副歌区",
        RegionKind::Chorus,
        96_000,
        144_000,
        None,
        200,
        &["hook"],
        OverlapPolicy::Allow,
    )?;

    let filter = NavigationFilter::permissive();
    let next_chord = ShortcutChord::new(ModifierMask::none(), ShortcutKey::RightBracket)?;
    let prev_chord = ShortcutChord::new(ModifierMask::none(), ShortcutKey::LeftBracket)?;
    let back_chord = ShortcutChord::new(
        ModifierMask {
            ctrl: false,
            shift: false,
            alt: true,
            meta: false,
        },
        ShortcutKey::Comma,
    )?;
    let fwd_chord = ShortcutChord::new(
        ModifierMask {
            ctrl: false,
            shift: false,
            alt: true,
            meta: false,
        },
        ShortcutKey::Period,
    )?;

    let jump1 = mgr.execute_shortcut(&next_chord, 0, &filter)?;
    assert_eq!(jump1.marker_id, Some(m2));
    assert_eq!(jump1.target_frame, 48_000);
    assert_eq!(mgr.history().back_len(), 1);

    let back = mgr.execute_shortcut(&back_chord, 48_000, &filter)?;
    assert_eq!(back.target_frame, 0);
    let fwd = mgr.execute_shortcut(&fwd_chord, 0, &filter)?;
    assert_eq!(fwd.target_frame, 48_000);

    let mut wrap_filter = NavigationFilter::permissive();
    wrap_filter.wrap_around = true;
    let wrapped_prev = mgr.execute_shortcut(&prev_chord, 0, &wrap_filter)?;
    assert!(wrapped_prev.wrapped);
    assert_eq!(wrapped_prev.target_frame, 96_000);

    let mut deadzone_filter = NavigationFilter::permissive();
    deadzone_filter.deadzone_frames = 50_000;
    let far_next = mgr.jump_next_marker(0, &deadzone_filter)?;
    assert_eq!(far_next.target_frame, 96_000);

    let slot_hit = mgr.execute_action(NavigationAction::JumpToSlot(2), 0, &filter)?;
    assert_eq!(slot_hit.target_frame, 48_000);

    let next_reg = mgr.jump_next_region(0, &filter)?;
    assert_eq!(next_reg.label, "主歌区");

    let mut kind_filter = NavigationFilter::permissive();
    let mut kinds = BTreeSet::new();
    kinds.insert(MarkerKind::Cue);
    kind_filter.marker_kinds = kinds;
    assert_eq!(mgr.jump_first_marker(&kind_filter)?.marker_id, Some(m2));
    assert_eq!(mgr.regions_containing_frame(50_000).len(), 1);
    assert_eq!(mgr.search_by_keyword("hook").len(), 1);
    Ok(())
}

#[test]
fn snapshot_roundtrip_audit_and_tamper_detection() -> Result<(), SpecError> {
    let mut mgr = MarkerLaneManager::new(default_clock()?)?;
    let lane = mgr.create_lane(
        "主轨道\tA",
        RegionColor::from_preset(RegionColorPreset::CrimsonRed),
        32,
        32,
    )?;
    let _m = mgr.add_marker(
        lane,
        "段落1",
        MarkerKind::Chapter,
        24_000,
        None,
        "第一行\n第二行",
        Some(5),
    )?;
    let _r = mgr.add_region(
        lane,
        "高潮,A",
        RegionKind::Chorus,
        24_000,
        96_000,
        None,
        210,
        &["tag,1", "lead"],
        OverlapPolicy::Allow,
    )?;

    let report_before = mgr.audit();
    assert!(report_before.issues.is_empty());

    let snapshot = mgr.export_snapshot();
    let restored = MarkerLaneManager::import_snapshot(&snapshot)?;
    let report_after = restored.audit();
    assert!(report_after.issues.is_empty());
    assert_eq!(report_before.fingerprint, report_after.fingerprint);
    assert_eq!(restored.markers().len(), 1);
    assert_eq!(restored.regions().len(), 1);

    let tampered = snapshot.replace("高潮\\cA", "篡改区域");
    let err = MarkerLaneManager::import_snapshot(&tampered);
    assert!(matches!(err, Err(SpecError::CorruptedSnapshot(_))));
    if let Err(e) = err {
        assert!(contains_cjk(&e.to_string()));
    }
    Ok(())
}
