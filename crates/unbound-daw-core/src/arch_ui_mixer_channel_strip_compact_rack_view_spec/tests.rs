use super::*;
use std::collections::BTreeMap;

fn sample_slot(id: &str, label: &str) -> RackSlotSpec {
    RackSlotSpec {
        id: id.to_string(),
        label: label.to_string(),
        bypassed: false,
        active: true,
        pinned: false,
        preferred_height_px: None,
    }
}

fn build_registry() -> CompactRackRegistry {
    match CompactRackRegistry::with_defaults() {
        Ok(reg) => reg,
        Err(err) => {
            assert!(false, "初始化默认注册表失败：{}", err);
            CompactRackRegistry::new()
        }
    }
}

#[test]
fn default_profiles_registered_and_valid() {
    let reg = build_registry();
    let ids = reg.list_profile_ids();
    assert_eq!(ids.len(), 2);
    assert!(reg.get_profile("compact-default").is_ok());
    assert!(reg.get_profile("ultra-compact").is_ok());
    assert!(matches!(
        reg.get_profile("missing"),
        Err(CompactRackError::UnknownProfile(_))
    ));
}

#[test]
fn layout_orders_pinned_sections_correctly() {
    let reg = build_registry();
    let req = CompactRackLayoutRequest {
        strip_id: "ch-1".to_string(),
        profile_id: "compact-default".to_string(),
        viewport_height_px: 720.0,
        viewport_width_px: None,
        dpi_scale: 1.0,
        states: BTreeMap::new(),
    };
    let result = match reg.compute_layout(&req) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "计算布局失败：{}", err);
            return;
        }
    };
    assert_eq!(
        result.sections.first().map(|s| s.section_id.as_str()),
        Some("input_trim")
    );
    assert_eq!(
        result.sections.last().map(|s| s.section_id.as_str()),
        Some("routing_footer")
    );
    assert!(!result.scroll_enabled);
    assert_eq!(result.overflow_px, 0.0);
}

#[test]
fn auto_fold_low_priority_sections_when_height_constrained() {
    let reg = build_registry();
    let mut states = BTreeMap::new();
    states.insert(
        "inserts".to_string(),
        RackSectionState {
            collapse: CollapseState::Expanded,
            slots: vec![
                sample_slot("ins-1", "EQ"),
                sample_slot("ins-2", "Comp"),
                sample_slot("ins-3", "Sat"),
                sample_slot("ins-4", "Delay"),
            ],
            scroll_offset_px: 0.0,
        },
    );
    let req = CompactRackLayoutRequest {
        strip_id: "ch-2".to_string(),
        profile_id: "compact-default".to_string(),
        viewport_height_px: 340.0,
        viewport_width_px: Some(84.0),
        dpi_scale: 1.0,
        states,
    };
    let result = match reg.compute_layout(&req) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "紧凑高度计算失败：{}", err);
            return;
        }
    };
    assert!(!result.auto_folded_sections.is_empty());
    assert!(result.auto_folded_sections.contains("eq_preview"));
    assert!(
        result.find_section("fader_meter").map(|s| s.collapse) == Some(CollapseState::Expanded)
    );
}

#[test]
fn toggle_collapse_respects_locked_sections() {
    let reg = build_registry();
    let mut states = BTreeMap::new();
    let next = reg.toggle_section_collapse("compact-default", "inserts", &mut states);
    assert_eq!(next, Ok(CollapseState::Collapsed));
    let back = reg.toggle_section_collapse("compact-default", "inserts", &mut states);
    assert_eq!(back, Ok(CollapseState::Expanded));

    let locked = reg.toggle_section_collapse("compact-default", "fader_meter", &mut states);
    assert!(matches!(
        locked,
        Err(CompactRackError::CollapseLocked { .. })
    ));
}

#[test]
fn apply_collapse_presets_updates_summary() {
    let reg = build_registry();
    let mut states = BTreeMap::new();
    assert!(
        reg.apply_collapse_preset(
            "compact-default",
            CollapsePreset::HeaderOverview,
            &mut states
        )
        .is_ok()
    );

    let req = CompactRackLayoutRequest {
        strip_id: "ch-3".to_string(),
        profile_id: "compact-default".to_string(),
        viewport_height_px: 600.0,
        viewport_width_px: None,
        dpi_scale: 1.0,
        states,
    };
    let result = match reg.compute_layout(&req) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "预设布局计算失败：{}", err);
            return;
        }
    };
    let summary = result.collapse_summary();
    assert_eq!(summary.total_sections, 8);
    assert_eq!(summary.minimized_count, 5);
    assert_eq!(summary.expanded_count, 3);
}

#[test]
fn hit_test_finds_header_and_slot() {
    let reg = build_registry();
    let mut states = BTreeMap::new();
    states.insert(
        "inserts".to_string(),
        RackSectionState {
            collapse: CollapseState::Expanded,
            slots: vec![sample_slot("ins-1", "均衡"), sample_slot("ins-2", "压缩")],
            scroll_offset_px: 0.0,
        },
    );
    let req = CompactRackLayoutRequest {
        strip_id: "ch-4".to_string(),
        profile_id: "compact-default".to_string(),
        viewport_height_px: 720.0,
        viewport_width_px: None,
        dpi_scale: 1.0,
        states,
    };
    let result = match reg.compute_layout(&req) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "命中测试布局计算失败：{}", err);
            return;
        }
    };
    let inserts = match result.find_section("inserts") {
        Some(s) => s,
        None => {
            assert!(false, "缺少插入效果分区");
            return;
        }
    };
    assert_eq!(
        result.hit_test(inserts.header_rect.x + 2.0, inserts.header_rect.y + 2.0),
        Some(HitTarget::SectionHeader("inserts".to_string()))
    );
    let slot = match result.find_slot("ins-1") {
        Some(s) => s,
        None => {
            assert!(false, "缺少槽位 ins-1");
            return;
        }
    };
    assert_eq!(
        result.hit_test(slot.rect.x + 2.0, slot.rect.y + 2.0),
        Some(HitTarget::Slot {
            section_id: "inserts".to_string(),
            slot_id: "ins-1".to_string(),
        })
    );
    assert_eq!(result.hit_test(999.0, 999.0), None);
}

#[test]
fn validation_rejects_bad_inputs_in_chinese() {
    let reg = build_registry();
    let bad_scale = CompactRackLayoutRequest {
        strip_id: "ch-5".to_string(),
        profile_id: "compact-default".to_string(),
        viewport_height_px: 500.0,
        viewport_width_px: None,
        dpi_scale: 0.0,
        states: BTreeMap::new(),
    };
    let err = reg.compute_layout(&bad_scale);
    assert!(matches!(err, Err(CompactRackError::InvalidScaleFactor(_))));
    if let Err(e) = err {
        assert!(e.to_string().contains("缩放倍率非法"));
    }

    let tiny = CompactRackLayoutRequest {
        strip_id: "ch-6".to_string(),
        profile_id: "compact-default".to_string(),
        viewport_height_px: 40.0,
        viewport_width_px: None,
        dpi_scale: 1.0,
        states: BTreeMap::new(),
    };
    let tiny_err = reg.compute_layout(&tiny);
    assert!(matches!(
        tiny_err,
        Err(CompactRackError::ViewportTooSmall { .. })
    ));
}

#[test]
fn truncate_policy_hides_extra_slots() {
    let mut profile = RackStripProfile::new("trunc-test", "截断策略测试", RackDensityTier::Compact);
    profile.overflow_policy = OverflowPolicy::TruncateWithBadge;
    assert!(
        profile
            .add_section(RackSectionSpec {
                id: "fx".to_string(),
                title: "效果".to_string(),
                kind: SectionKind::InsertChain,
                priority: 10,
                collapsible: true,
                pin_mode: SectionPinMode::Unpinned,
                min_height_px: 20.0,
                default_height_px: 40.0,
                max_height_px: 60.0,
                header_height_px: 18.0,
                max_slots: 2,
                slot_height_px: 18.0,
                slot_gap_px: 2.0,
                default_collapse: CollapseState::Expanded,
            })
            .is_ok()
    );
    let mut reg = CompactRackRegistry::new();
    assert!(reg.register_profile(profile).is_ok());

    let mut states = BTreeMap::new();
    states.insert(
        "fx".to_string(),
        RackSectionState {
            collapse: CollapseState::Expanded,
            slots: vec![
                sample_slot("s1", "1"),
                sample_slot("s2", "2"),
                sample_slot("s3", "3"),
            ],
            scroll_offset_px: 0.0,
        },
    );
    let req = CompactRackLayoutRequest {
        strip_id: "ch-7".to_string(),
        profile_id: "trunc-test".to_string(),
        viewport_height_px: 300.0,
        viewport_width_px: None,
        dpi_scale: 1.0,
        states,
    };
    let result = match reg.compute_layout(&req) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "截断策略计算失败：{}", err);
            return;
        }
    };
    let fx = match result.find_section("fx") {
        Some(s) => s,
        None => {
            assert!(false, "缺少 fx 分区");
            return;
        }
    };
    assert_eq!(fx.hidden_slot_count, 1);
    assert_eq!(result.find_slot("s3").map(|s| s.visible), Some(false));
}

#[test]
fn slot_overflow_rejected_for_non_truncate_policy() {
    let reg = build_registry();
    let mut states = BTreeMap::new();
    let mut slots = Vec::new();
    for i in 0..9 {
        slots.push(sample_slot(&format!("ins-{}", i), &format!("插件{}", i)));
    }
    states.insert(
        "inserts".to_string(),
        RackSectionState {
            collapse: CollapseState::Expanded,
            slots,
            scroll_offset_px: 0.0,
        },
    );
    let req = CompactRackLayoutRequest {
        strip_id: "ch-8".to_string(),
        profile_id: "compact-default".to_string(),
        viewport_height_px: 800.0,
        viewport_width_px: None,
        dpi_scale: 1.0,
        states,
    };
    assert!(matches!(
        reg.compute_layout(&req),
        Err(CompactRackError::SlotOverflow { .. })
    ));
}
