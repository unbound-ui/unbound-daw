use super::*;

fn sample_strips(count: usize) -> Vec<ChannelStripDescriptor> {
    let mut list = Vec::new();
    for i in 0..count {
        let mut s = ChannelStripDescriptor::new(
            format!("ch_{i}"),
            if i % 3 == 0 {
                ChannelStripRole::Audio
            } else if i % 3 == 1 {
                ChannelStripRole::Instrument
            } else {
                ChannelStripRole::AuxBus
            },
            i,
            format!("轨道 {i}"),
        );
        s.active_insert_count = if i % 2 == 0 { 2 } else { 0 };
        s.active_send_count = if i % 3 == 2 { 1 } else { 0 };
        list.push(s);
    }
    list.push(ChannelStripDescriptor::new(
        "master",
        ChannelStripRole::Master,
        count,
        "主总线",
    ));
    list
}

#[test]
fn test_tier_bounds_and_names() {
    let tiers = [
        StripDensityTier::Compact,
        StripDensityTier::Standard,
        StripDensityTier::Wide,
        StripDensityTier::Master,
    ];
    for tier in tiers {
        assert!(tier.min_width_px() <= tier.default_width_px());
        assert!(tier.default_width_px() <= tier.max_width_px());
        assert!(tier.meter_columns() >= 1);
        assert!(tier.max_label_chars() >= 6);
        assert!(!tier.display_name().is_empty());
    }
}

#[test]
fn test_dpi_scaling_and_validation() {
    assert_eq!(logical_to_physical_px(84, 100), Ok(84));
    assert_eq!(logical_to_physical_px(84, 125), Ok(105));
    assert_eq!(logical_to_physical_px(55, 150), Ok(83));
    assert_eq!(logical_to_physical_px(100, 200), Ok(200));
    assert!(matches!(
        logical_to_physical_px(100, 40),
        Err(StripDensityError::InvalidDpiScale(40))
    ));
    assert!(matches!(
        logical_to_physical_px(100, 450),
        Err(StripDensityError::InvalidDpiScale(450))
    ));
}

#[test]
fn test_config_validation_chinese_errors() {
    let mut cfg = DensitySpecConfig::default();
    cfg.viewport_width_px = 100;
    let err = cfg.validate().err();
    assert!(matches!(
        err,
        Some(StripDensityError::InvalidViewportWidth(100))
    ));
    if let Some(e) = err {
        assert!(e.to_string().contains("视口宽度非法"));
    }

    let mut cfg_gap = DensitySpecConfig::default();
    cfg_gap.min_gap_px = 64;
    let err_gap = cfg_gap.validate().err();
    assert!(matches!(
        err_gap,
        Some(StripDensityError::InvalidGapWidth(64))
    ));
    if let Some(e) = err_gap {
        assert!(e.to_string().contains("通道条间距非法"));
    }

    let mut cfg_master = DensitySpecConfig::default();
    cfg_master.viewport_width_px = 200;
    cfg_master.pinned_master_width_px = 220;
    let err_m = cfg_master.validate().err();
    assert!(matches!(
        err_m,
        Some(StripDensityError::MasterWidthExceedsViewport { .. })
    ));
    if let Some(e) = err_m {
        assert!(e.to_string().contains("主总线预留宽度"));
    }
}

#[test]
fn test_hysteresis_prevents_boundary_flicker() {
    assert_eq!(
        resolve_tier_with_hysteresis(68, None, 6),
        StripDensityTier::Standard
    );
    assert_eq!(
        resolve_tier_with_hysteresis(70, Some(StripDensityTier::Compact), 6),
        StripDensityTier::Compact
    );
    assert_eq!(
        resolve_tier_with_hysteresis(74, Some(StripDensityTier::Compact), 6),
        StripDensityTier::Standard
    );
    assert_eq!(
        resolve_tier_with_hysteresis(64, Some(StripDensityTier::Standard), 6),
        StripDensityTier::Standard
    );
    assert_eq!(
        resolve_tier_with_hysteresis(60, Some(StripDensityTier::Standard), 6),
        StripDensityTier::Compact
    );
    assert_eq!(
        resolve_tier_with_hysteresis(96, Some(StripDensityTier::Wide), 6),
        StripDensityTier::Wide
    );
    assert_eq!(
        resolve_tier_with_hysteresis(92, Some(StripDensityTier::Wide), 6),
        StripDensityTier::Standard
    );
}

#[test]
fn test_plan_layout_compact_standard_wide() {
    let strips = sample_strips(8);

    let mut compact_cfg = DensitySpecConfig::default();
    compact_cfg.viewport_width_px = 600;
    let compact_plan = plan_layout(&compact_cfg, &strips, None);
    assert!(compact_plan.is_ok());
    if let Ok(plan) = compact_plan {
        assert_eq!(plan.active_tier, StripDensityTier::Compact);
        assert_eq!(plan.master_reserved_px, 140);
        assert_eq!(plan.allocations.len(), 9);
        assert_eq!(
            plan.allocations.last().map(|s| s.role),
            Some(ChannelStripRole::Master)
        );
    }

    let mut standard_cfg = DensitySpecConfig::default();
    standard_cfg.viewport_width_px = 860;
    let standard_plan = plan_layout(&standard_cfg, &strips, None);
    assert!(standard_plan.is_ok());
    if let Ok(plan) = standard_plan {
        assert_eq!(plan.active_tier, StripDensityTier::Standard);
        assert_eq!(
            plan.tier_distribution.get(&StripDensityTier::Standard),
            Some(&8)
        );
        assert_eq!(
            plan.tier_distribution.get(&StripDensityTier::Master),
            Some(&1)
        );
    }

    let mut wide_cfg = DensitySpecConfig::default();
    wide_cfg.viewport_width_px = 1400;
    let wide_plan = plan_layout(&wide_cfg, &strips, None);
    assert!(wide_plan.is_ok());
    if let Ok(plan) = wide_plan {
        assert_eq!(plan.active_tier, StripDensityTier::Wide);
        assert!(
            plan.section_visibility_summary
                .get(&StripSectionKind::OutputRouting)
                .copied()
                .map_or(0, |v| v)
                >= 8
        );
    }
}

#[test]
fn test_duplicate_and_empty_strip_errors() {
    let cfg = DensitySpecConfig::default();
    let empty: Vec<ChannelStripDescriptor> = Vec::new();
    assert!(matches!(
        plan_layout(&cfg, &empty, None),
        Err(StripDensityError::EmptyChannelList)
    ));

    let dup = vec![
        ChannelStripDescriptor::new("dup_id", ChannelStripRole::Audio, 0, "A"),
        ChannelStripDescriptor::new("dup_id", ChannelStripRole::Midi, 1, "B"),
    ];
    assert!(matches!(
        plan_layout(&cfg, &dup, None),
        Err(StripDensityError::DuplicateStripId(_))
    ));
}

#[test]
fn test_scroll_viewport_slice_keeps_pinned_strips() {
    let mut cfg = DensitySpecConfig::default();
    cfg.viewport_width_px = 500;
    let mut strips = sample_strips(12);
    strips[0].pinned = true;

    let plan = plan_layout(&cfg, &strips, None);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert!(p.requires_horizontal_scroll);
        let slice = compute_scroll_viewport_slice(&p, 240, 260);
        assert!(slice.is_ok());
        if let Ok(ids) = slice {
            assert!(ids.contains(&"ch_0".to_string()));
            assert!(ids.contains(&"master".to_string()));
        }
    }
}

#[test]
fn test_estimate_max_visible_strips() {
    let res = estimate_max_visible_strips(1280, StripDensityTier::Standard, 4, 140);
    assert_eq!(res, Ok(15));
    let compact_res = estimate_max_visible_strips(1280, StripDensityTier::Compact, 4, 140);
    assert_eq!(compact_res, Ok(23));
    assert!(matches!(
        estimate_max_visible_strips(1280, StripDensityTier::Compact, 4, 1300),
        Err(StripDensityError::MasterWidthExceedsViewport { .. })
    ));
}

#[test]
fn test_session_lifecycle_and_transitions() {
    let cfg = DensitySpecConfig::default();
    let session_res = StripDensitySession::new(cfg);
    assert!(session_res.is_ok());
    if let Ok(mut session) = session_res {
        for strip in sample_strips(6) {
            assert!(session.register_strip(strip).is_ok());
        }
        assert!(session.set_strip_collapsed("ch_1", true).is_ok());
        assert!(
            session
                .set_strip_locked_tier("ch_0", Some(StripDensityTier::Compact))
                .is_ok()
        );
        assert!(session.set_strip_pinned("ch_2", true).is_ok());

        let wide_plan = session.resize_viewport(1400);
        assert!(wide_plan.is_ok());
        assert_eq!(session.last_tier(), Some(StripDensityTier::Wide));
        assert_eq!(session.revision(), 1);
        assert_eq!(session.transition_history().len(), 1);

        let compact_plan = session.resize_viewport(420);
        assert!(compact_plan.is_ok());
        assert_eq!(session.last_tier(), Some(StripDensityTier::Compact));
        assert_eq!(session.revision(), 2);
        assert_eq!(session.transition_history().len(), 2);

        let fp = session.snapshot_fingerprint();
        assert_eq!(fp.len(), 7);
        assert_eq!(fp.get("ch_1").map(|v| v.1), Some(true));
        assert_eq!(fp.get("ch_2").map(|v| v.2), Some(true));

        assert!(session.remove_strip("ch_5").is_ok());
        assert!(matches!(
            session.remove_strip("missing_id"),
            Err(StripDensityError::StripNotFound(_))
        ));
    }
}

#[test]
fn test_section_resolution_for_vca_and_inserts() {
    let vca_sections = resolve_sections_for_tier(
        StripDensityTier::Standard,
        ChannelStripRole::Vca,
        84,
        false,
        false,
    );
    assert!(!vca_sections.contains(&StripSectionKind::PanControl));
    assert!(!vca_sections.contains(&StripSectionKind::InsertSlots));

    let audio_sections = resolve_sections_for_tier(
        StripDensityTier::Standard,
        ChannelStripRole::Audio,
        88,
        true,
        true,
    );
    assert!(audio_sections.contains(&StripSectionKind::PanControl));
    assert!(audio_sections.contains(&StripSectionKind::InsertSlots));
    assert!(audio_sections.contains(&StripSectionKind::SendKnobs));
    assert!(audio_sections.contains(&StripSectionKind::DbReadout));
}
