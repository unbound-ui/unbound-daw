use super::*;

fn make_marker(
    id: u64,
    tick: TickPos,
    label: &str,
    role: ColorRole,
    color: MarkerColorToken,
    kind: MarkerKind,
    pinned: bool,
    hotkey_slot: Option<u8>,
) -> TimelineMarker {
    TimelineMarker {
        id: MarkerId(id),
        tick,
        label: label.to_string(),
        role,
        color,
        kind,
        pinned,
        hotkey_slot,
    }
}

fn make_region(
    id: u64,
    start_tick: TickPos,
    end_tick: TickPos,
    label: &str,
    role: ColorRole,
    color: MarkerColorToken,
    priority: u16,
    loop_default: bool,
    hotkey_slot: Option<u8>,
) -> TimelineRegion {
    TimelineRegion {
        id: RegionId(id),
        start_tick,
        end_tick,
        label: label.to_string(),
        role,
        color,
        locked: false,
        priority,
        loop_default,
        hotkey_slot,
    }
}

#[test]
fn hex_roundtrip_and_invalid_input() {
    let parsed = MarkerRgb::from_hex("#448AF0");
    assert_eq!(
        parsed,
        Ok(MarkerRgb {
            r: 68,
            g: 138,
            b: 240
        })
    );
    if let Ok(rgb) = parsed {
        assert_eq!(rgb.to_hex(), "#448AF0");
    }
    assert!(matches!(
        MarkerRgb::from_hex("448AF0"),
        Err(MarkerRegionSpecError::InvalidColorHex { .. })
    ));
    assert!(matches!(
        MarkerRgb::from_hex("#12345"),
        Err(MarkerRegionSpecError::InvalidColorHex { .. })
    ));
    assert!(matches!(
        MarkerRgb::from_hex("#GGGGGG"),
        Err(MarkerRegionSpecError::InvalidColorHex { .. })
    ));
}

#[test]
fn color_contrast_and_high_contrast_mode_enforcement() {
    let dark_bg = MarkerRgb {
        r: 24,
        g: 26,
        b: 32,
    };
    let mut reg = MarkerRegionColorSpecRegistry::new(dark_bg, true);
    assert!(
        reg.set_role_color(ColorRole::CuePoint, MarkerColorToken::Amber)
            .is_ok()
    );
    let low_contrast = MarkerColorToken::Custom(MarkerRgb {
        r: 32,
        g: 34,
        b: 40,
    });
    let err = reg.set_role_color(ColorRole::RevisionNote, low_contrast);
    assert!(matches!(
        err,
        Err(MarkerRegionSpecError::InsufficientContrast { .. })
    ));
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("对比度不足"));
    }
    let reports = reg.audit_color_contrast();
    assert_eq!(reports.len(), 6);
    assert!(reports.iter().all(|r| r.meets_large_ui));
}

#[test]
fn register_validation_and_hotkey_uniqueness() {
    let mut reg = MarkerRegionColorSpecRegistry::default();
    assert!(matches!(
        reg.register_marker(make_marker(
            1,
            0,
            "   ",
            ColorRole::CuePoint,
            MarkerColorToken::Amber,
            MarkerKind::Cue,
            false,
            None,
        )),
        Err(MarkerRegionSpecError::EmptyLabel)
    ));
    let long_label = "标".repeat(65);
    assert!(matches!(
        reg.register_marker(make_marker(
            2,
            0,
            &long_label,
            ColorRole::CuePoint,
            MarkerColorToken::Amber,
            MarkerKind::Cue,
            false,
            None,
        )),
        Err(MarkerRegionSpecError::LabelTooLong { len: 65, max: 64 })
    ));
    assert!(matches!(
        reg.register_region(make_region(
            10,
            960,
            960,
            "零长区间",
            ColorRole::StructuralSection,
            MarkerColorToken::Cobalt,
            1,
            false,
            None,
        )),
        Err(MarkerRegionSpecError::InvalidRegionRange {
            start_tick: 960,
            end_tick: 960
        })
    ));
    assert!(
        reg.register_marker(make_marker(
            3,
            480,
            "前奏起",
            ColorRole::CuePoint,
            MarkerColorToken::Amber,
            MarkerKind::SectionStart,
            true,
            Some(1),
        ))
        .is_ok()
    );
    assert!(matches!(
        reg.register_region(make_region(
            11,
            480,
            1920,
            "前奏段",
            ColorRole::StructuralSection,
            MarkerColorToken::Cobalt,
            2,
            true,
            Some(1),
        )),
        Err(MarkerRegionSpecError::HotkeyAlreadyBound { slot: 1 })
    ));
    assert!(matches!(
        reg.register_marker(make_marker(
            4,
            960,
            "非法热键",
            ColorRole::CuePoint,
            MarkerColorToken::Amber,
            MarkerKind::Cue,
            false,
            Some(10),
        )),
        Err(MarkerRegionSpecError::InvalidHotkeySlot { slot: 10 })
    ));
}

#[test]
fn region_lane_stacking_handles_overlap_and_touch() {
    let mut reg = MarkerRegionColorSpecRegistry::default();
    assert!(
        reg.register_region(make_region(
            1,
            0,
            1000,
            "段落甲",
            ColorRole::StructuralSection,
            MarkerColorToken::Cobalt,
            1,
            false,
            None,
        ))
        .is_ok()
    );
    assert!(
        reg.register_region(make_region(
            2,
            500,
            1500,
            "段落乙",
            ColorRole::LoopAnchor,
            MarkerColorToken::Violet,
            2,
            true,
            None,
        ))
        .is_ok()
    );
    assert!(
        reg.register_region(make_region(
            3,
            1000,
            2000,
            "段落丙",
            ColorRole::ExportBoundary,
            MarkerColorToken::Teal,
            1,
            false,
            None,
        ))
        .is_ok()
    );
    let lanes = reg.compute_region_lanes();
    assert_eq!(lanes.get(&RegionId(1)), Some(&0));
    assert_eq!(lanes.get(&RegionId(2)), Some(&1));
    assert_eq!(lanes.get(&RegionId(3)), Some(&0));
}

#[test]
fn jump_navigation_wrap_filter_and_preroll() {
    let mut reg = MarkerRegionColorSpecRegistry::default();
    assert!(
        reg.register_marker(make_marker(
            1,
            480,
            "鼓点切入",
            ColorRole::CuePoint,
            MarkerColorToken::Amber,
            MarkerKind::Cue,
            true,
            Some(1),
        ))
        .is_ok()
    );
    assert!(
        reg.register_marker(make_marker(
            2,
            1920,
            "主歌人声",
            ColorRole::StructuralSection,
            MarkerColorToken::Cobalt,
            MarkerKind::SectionStart,
            false,
            Some(2),
        ))
        .is_ok()
    );
    assert!(
        reg.register_region(make_region(
            10,
            1920,
            3840,
            "主歌循环",
            ColorRole::LoopAnchor,
            MarkerColorToken::Violet,
            5,
            true,
            Some(3),
        ))
        .is_ok()
    );

    let mut filter = JumpFilter::default();
    filter.include_region_ends = true;
    let policy = JumpPolicy {
        wrap_around: true,
        minimum_distance_ticks: 1,
        prefer_region_start_on_tie: true,
        preroll_ticks: 120,
        quantize_grid_ticks: Some(240),
    };

    let next_from_zero = reg.jump_from(0, JumpDirection::Next, &filter, &policy);
    assert!(next_from_zero.is_ok());
    if let Ok(outcome) = next_from_zero {
        assert_eq!(outcome.target, JumpTarget::Marker(MarkerId(1)));
        assert_eq!(outcome.raw_tick, 480);
        assert_eq!(outcome.landed_tick, 360);
        assert!(!outcome.wrapped);
    }

    let tie_check = reg.jump_from(1000, JumpDirection::Next, &filter, &policy);
    assert!(tie_check.is_ok());
    if let Ok(outcome) = tie_check {
        assert_eq!(outcome.target, JumpTarget::RegionStart(RegionId(10)));
        assert_eq!(outcome.raw_tick, 1920);
    }

    let wrapped = reg.jump_from(4000, JumpDirection::Next, &filter, &policy);
    assert!(wrapped.is_ok());
    if let Ok(outcome) = wrapped {
        assert!(outcome.wrapped);
        assert_eq!(outcome.target, JumpTarget::Marker(MarkerId(1)));
    }

    let hotkey = reg.jump_by_hotkey(3, &policy);
    assert!(hotkey.is_ok());
    if let Ok(outcome) = hotkey {
        assert_eq!(outcome.target, JumpTarget::RegionStart(RegionId(10)));
    }

    let mut pinned_filter = JumpFilter::default();
    pinned_filter.pinned_only = true;
    let pinned_prev = reg.jump_from(500, JumpDirection::Previous, &pinned_filter, &policy);
    assert!(pinned_prev.is_ok());
    if let Ok(outcome) = pinned_prev {
        assert_eq!(outcome.target, JumpTarget::Marker(MarkerId(1)));
    }
}

#[test]
fn loop_localization_stepping_and_transitions() {
    let mut reg = MarkerRegionColorSpecRegistry::default();
    assert!(
        reg.register_marker(make_marker(
            1,
            960,
            "副歌起",
            ColorRole::LoopAnchor,
            MarkerColorToken::Violet,
            MarkerKind::SectionStart,
            true,
            None,
        ))
        .is_ok()
    );
    assert!(
        reg.register_marker(make_marker(
            2,
            2880,
            "副歌止",
            ColorRole::ExportBoundary,
            MarkerColorToken::Teal,
            MarkerKind::ExportEnd,
            false,
            None,
        ))
        .is_ok()
    );
    assert!(
        reg.register_region(make_region(
            1,
            0,
            4000,
            "全局底段",
            ColorRole::StructuralSection,
            MarkerColorToken::Slate,
            1,
            false,
            None,
        ))
        .is_ok()
    );
    assert!(
        reg.register_region(make_region(
            2,
            960,
            2880,
            "副歌精循环",
            ColorRole::LoopAnchor,
            MarkerColorToken::Violet,
            10,
            true,
            None,
        ))
        .is_ok()
    );

    let policy = LoopSnapPolicy {
        preroll_ticks: 240,
        postroll_ticks: 120,
        min_loop_ticks: 480,
        quantize_grid_ticks: Some(240),
        align_playhead_to_start: true,
        cycle_adjacent_regions: true,
    };

    let containing = reg.localize_loop_containing_tick(1200, &policy);
    assert!(containing.is_ok());
    if let Ok(plan) = containing {
        assert_eq!(plan.mode, LoopMode::RegionLoop);
        assert_eq!(plan.range.source, LoopAnchorSource::Region(RegionId(2)));
        assert_eq!(plan.range.start_tick, 960);
        assert_eq!(plan.range.end_tick, 2880);
        assert_eq!(plan.range.effective_playhead_tick, 720);
        assert_eq!(plan.contained_marker_ids, vec![MarkerId(1), MarkerId(2)]);
        assert_eq!(plan.active_region_ids, vec![RegionId(1), RegionId(2)]);

        assert_eq!(
            MarkerRegionColorSpecRegistry::evaluate_loop_transition(800, &plan.range, 120),
            LoopTransition::BeforeStartPreroll {
                remaining_ticks: 160
            }
        );
        assert_eq!(
            MarkerRegionColorSpecRegistry::evaluate_loop_transition(1500, &plan.range, 120),
            LoopTransition::Stay
        );
        assert_eq!(
            MarkerRegionColorSpecRegistry::evaluate_loop_transition(3000, &plan.range, 120),
            LoopTransition::WrapToStart { target_tick: 960 }
        );
    }

    let between = reg.localize_loop_between_markers(MarkerId(2), MarkerId(1), &policy);
    assert!(between.is_ok());
    if let Ok(plan) = between {
        assert_eq!(plan.mode, LoopMode::MarkerSpanLoop);
        assert_eq!(plan.range.label, "副歌起 至 副歌止");
        assert_eq!(plan.range.duration_ticks(), 1920);
    }

    let stepped = reg.step_loop_region(RegionId(2), JumpDirection::Next, &policy);
    assert!(stepped.is_ok());
    if let Ok(plan) = stepped {
        assert_eq!(plan.range.source, LoopAnchorSource::Region(RegionId(1)));
    }
}

#[test]
fn distribution_summary_recolor_and_removal_clean_hotkeys() {
    let mut reg = MarkerRegionColorSpecRegistry::default();
    assert!(
        reg.register_marker(make_marker(
            7,
            240,
            "录音切入",
            ColorRole::TakeHighlight,
            MarkerColorToken::Emerald,
            MarkerKind::PunchPoint,
            true,
            Some(5),
        ))
        .is_ok()
    );
    assert!(
        reg.recolor_marker(MarkerId(7), MarkerColorToken::Magenta)
            .is_ok()
    );
    let summary = reg.summarize_color_distribution();
    assert_eq!(summary.total_markers, 1);
    assert_eq!(summary.total_regions, 0);
    assert_eq!(summary.by_color.get(&MarkerColorToken::Magenta), Some(&1));
    assert_eq!(summary.by_role.get(&ColorRole::TakeHighlight), Some(&1));

    let index = reg.export_jump_index();
    assert_eq!(index.len(), 1);
    assert_eq!(index[0].color_token, MarkerColorToken::Magenta);

    assert!(reg.remove_marker(MarkerId(7)).is_ok());
    assert!(
        reg.register_region(make_region(
            9,
            0,
            960,
            "释放后重绑",
            ColorRole::CuePoint,
            MarkerColorToken::Amber,
            1,
            false,
            Some(5),
        ))
        .is_ok()
    );
}
