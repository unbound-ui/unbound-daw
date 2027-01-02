use super::{
    AdaptiveBreakpointSpec, ChannelStripInput, ChannelStripRole, LayoutError, LayoutRect,
    MixerStripLayoutEngine, StripLayoutMode, StripSectionKind, StripVisibilityPolicy,
};
use std::collections::BTreeMap;

#[test]
fn breakpoint_resolution_and_hysteresis_stability() {
    let bp = AdaptiveBreakpointSpec::default();
    assert_eq!(
        bp.resolve_mode(60.0, None),
        Ok(StripLayoutMode::CompactNarrow)
    );
    assert_eq!(bp.resolve_mode(96.0, None), Ok(StripLayoutMode::Standard));
    assert_eq!(
        bp.resolve_mode(140.0, None),
        Ok(StripLayoutMode::ExpandedWide)
    );

    assert_eq!(
        bp.resolve_mode(79.0, Some(StripLayoutMode::CompactNarrow)),
        Ok(StripLayoutMode::CompactNarrow)
    );
    assert_eq!(
        bp.resolve_mode(82.0, Some(StripLayoutMode::CompactNarrow)),
        Ok(StripLayoutMode::Standard)
    );
    assert_eq!(
        bp.resolve_mode(75.0, Some(StripLayoutMode::Standard)),
        Ok(StripLayoutMode::Standard)
    );
    assert_eq!(
        bp.resolve_mode(72.0, Some(StripLayoutMode::Standard)),
        Ok(StripLayoutMode::CompactNarrow)
    );
    assert_eq!(
        bp.resolve_mode(121.0, Some(StripLayoutMode::ExpandedWide)),
        Ok(StripLayoutMode::ExpandedWide)
    );
    assert_eq!(
        bp.resolve_mode(118.0, Some(StripLayoutMode::ExpandedWide)),
        Ok(StripLayoutMode::Standard)
    );
}

#[test]
fn narrow_standard_wide_visibility_rules() {
    let engine = MixerStripLayoutEngine::default();
    let input = ChannelStripInput::new("ch-1", ChannelStripRole::AudioTrack);

    let narrow = match engine.compute_single_strip(&input, 60.0, 640.0, 1.0, 0.0, None) {
        Ok(layout) => layout,
        Err(err) => {
            assert!(false, "窄幅布局计算失败: {err}");
            return;
        }
    };
    assert_eq!(narrow.mode, StripLayoutMode::CompactNarrow);
    assert!(!narrow.dual_column_controls);
    assert!(!narrow.inline_send_labels);
    assert!(!narrow.has_overlap());
    assert_eq!(
        narrow
            .find_section(StripSectionKind::EqPreview)
            .map(|s| s.visible),
        Some(false)
    );
    assert_eq!(
        narrow
            .find_section(StripSectionKind::InputGain)
            .map(|s| s.visible),
        Some(false)
    );
    assert_eq!(
        narrow
            .find_section(StripSectionKind::InsertRack)
            .map(|s| s.compact_badge_only),
        Some(true)
    );

    let standard = match engine.compute_single_strip(&input, 96.0, 640.0, 1.0, 0.0, None) {
        Ok(layout) => layout,
        Err(err) => {
            assert!(false, "标准布局计算失败: {err}");
            return;
        }
    };
    assert_eq!(standard.mode, StripLayoutMode::Standard);
    assert!(!standard.dual_column_controls);
    assert!(standard.inline_send_labels);
    assert!(!standard.has_overlap());
    assert_eq!(
        standard
            .find_section(StripSectionKind::InputGain)
            .map(|s| s.visible),
        Some(true)
    );
    assert_eq!(
        standard
            .find_section(StripSectionKind::EqPreview)
            .map(|s| s.visible),
        Some(false)
    );

    let wide = match engine.compute_single_strip(&input, 152.0, 720.0, 2.0, 0.0, None) {
        Ok(layout) => layout,
        Err(err) => {
            assert!(false, "宽幅布局计算失败: {err}");
            return;
        }
    };
    assert_eq!(wide.mode, StripLayoutMode::ExpandedWide);
    assert!(wide.dual_column_controls);
    assert!(wide.inline_send_labels);
    assert!(!wide.has_overlap());
    assert_eq!(
        wide.find_section(StripSectionKind::EqPreview)
            .map(|s| s.visible),
        Some(true)
    );
}

#[test]
fn tight_height_collapses_optional_sections_by_priority() {
    let engine = MixerStripLayoutEngine::default();
    let input = ChannelStripInput::new("ch-tight", ChannelStripRole::InstrumentTrack);
    let layout = match engine.compute_single_strip(&input, 150.0, 320.0, 1.0, 0.0, None) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "紧凑高度折叠测试失败: {err}");
            return;
        }
    };
    assert!(!layout.has_overlap());
    assert!(
        layout
            .collapsed_due_to_height
            .contains(&StripSectionKind::EqPreview)
    );
    assert!(
        layout
            .collapsed_due_to_height
            .contains(&StripSectionKind::DynamicsBadge)
    );
    assert_eq!(
        layout
            .find_section(StripSectionKind::Header)
            .map(|s| s.visible),
        Some(true)
    );
    assert_eq!(
        layout
            .find_section(StripSectionKind::FaderAndMeter)
            .map(|s| s.visible),
        Some(true)
    );
    assert_eq!(
        layout
            .find_section(StripSectionKind::MuteSoloArm)
            .map(|s| s.visible),
        Some(true)
    );
    assert_eq!(
        layout
            .find_section(StripSectionKind::FooterRouting)
            .map(|s| s.visible),
        Some(true)
    );
}

#[test]
fn insufficient_height_returns_chinese_error() {
    let engine = MixerStripLayoutEngine::default();
    let input = ChannelStripInput::new("ch-err", ChannelStripRole::AudioTrack);
    let err = engine.compute_single_strip(&input, 96.0, 100.0, 1.0, 0.0, None);
    assert!(matches!(
        err,
        Err(LayoutError::InsufficientHeightForCoreSections { .. })
    ));
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("可用高度不足"));
    }
}

#[test]
fn rack_layout_computes_scroll_and_rejects_duplicates() {
    let engine = MixerStripLayoutEngine::default();
    let inputs = vec![
        ChannelStripInput::new("audio-1", ChannelStripRole::AudioTrack),
        ChannelStripInput::new("inst-1", ChannelStripRole::InstrumentTrack),
        ChannelStripInput::new("bus-1", ChannelStripRole::BusReturn),
        ChannelStripInput::new("master", ChannelStripRole::MasterBus),
    ];
    let prev = BTreeMap::new();
    let plan = match engine.compute_rack_layout(&inputs, 200.0, 680.0, 1.5, &prev) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "机架布局计算失败: {err}");
            return;
        }
    };
    assert_eq!(plan.strips.len(), 4);
    assert!(plan.horizontal_scroll_needed);
    assert!(plan.strip_by_id("master").is_some());
    assert!(plan.total_width_px > 200.0);

    let dup_inputs = vec![
        ChannelStripInput::new("dup", ChannelStripRole::AudioTrack),
        ChannelStripInput::new("dup", ChannelStripRole::BusReturn),
    ];
    let dup_err = engine.compute_rack_layout(&dup_inputs, 320.0, 680.0, 1.0, &prev);
    assert!(matches!(
        dup_err,
        Err(LayoutError::DuplicateChannelId { .. })
    ));
    if let Err(e) = dup_err {
        assert!(e.to_string().contains("重复"));
    }
}

#[test]
fn custom_policy_and_pixel_snapping_work() {
    let mut engine = MixerStripLayoutEngine::default();
    engine.section_policies.set_policy(
        StripSectionKind::EqPreview,
        StripVisibilityPolicy::AlwaysVisible,
    );
    let input = ChannelStripInput::new("ch-eq", ChannelStripRole::AudioTrack);
    let layout = match engine.compute_single_strip(&input, 60.0, 720.0, 2.0, 0.25, None) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "自定义策略计算失败: {err}");
            return;
        }
    };
    assert_eq!(
        layout
            .find_section(StripSectionKind::EqPreview)
            .map(|s| s.visible),
        Some(true)
    );
    assert_eq!(layout.bounds.x, 0.5);
    assert!(layout.fader_rect.width > 0.0);
    assert!(layout.meter_rect.width > 0.0);

    let snapped = MixerStripLayoutEngine::snap_to_physical_pixel(10.3, 2.0);
    assert_eq!(snapped, Ok(10.5));
    assert!(matches!(
        MixerStripLayoutEngine::snap_to_physical_pixel(10.0, 0.0),
        Err(LayoutError::InvalidDpiScale { .. })
    ));
}

#[test]
fn layout_rect_geometry_helpers() {
    let a = LayoutRect::new(0.0, 0.0, 100.0, 40.0);
    let b = LayoutRect::new(50.0, 20.0, 100.0, 40.0);
    let c = LayoutRect::new(100.0, 0.0, 50.0, 40.0);
    assert!(a.is_valid());
    assert!(a.contains_point(10.0, 20.0));
    assert!(!a.contains_point(150.0, 20.0));
    assert!(a.intersects(&b));
    assert!(!a.intersects(&c));
}

#[test]
fn invalid_inputs_and_breakpoint_validation() {
    let bad_bp = AdaptiveBreakpointSpec {
        narrow_min_px: 50.0,
        narrow_max_px: 120.0,
        standard_max_px: 100.0,
        wide_max_px: 200.0,
        hysteresis_px: 4.0,
    };
    assert!(matches!(
        bad_bp.validate(),
        Err(LayoutError::InvalidThresholdOrder { .. })
    ));

    let empty = ChannelStripInput::new("   ", ChannelStripRole::AudioTrack);
    assert!(matches!(empty.validate(), Err(LayoutError::EmptyChannelId)));

    let engine = MixerStripLayoutEngine::default();
    let input = ChannelStripInput::new("ch-ok", ChannelStripRole::VcaGroup);
    assert!(matches!(
        engine.compute_single_strip(&input, -10.0, 600.0, 1.0, 0.0, None),
        Err(LayoutError::InvalidStripWidth { .. })
    ));
    assert!(matches!(
        engine.compute_single_strip(&input, 90.0, f32::NAN, 1.0, 0.0, None),
        Err(LayoutError::InvalidStripHeight { .. })
    ));
}
