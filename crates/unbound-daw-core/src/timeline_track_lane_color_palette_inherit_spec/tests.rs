use super::*;

fn sample_palette() -> Result<ColorPalette, ColorInheritError> {
    ColorPalette::new(
        "studio-default",
        "录音棚默认色盘",
        vec![
            RgbaColor::from_hex_rgb(0x3A86FF),
            RgbaColor::from_hex_rgb(0xFF006E),
            RgbaColor::from_hex_rgb(0x8338EC),
            RgbaColor::from_hex_rgb(0xFB5607),
        ],
        RgbaColor::from_hex_rgb(0x64748B),
    )
}

fn build_base_registry() -> Result<TrackColorInheritRegistry, ColorInheritError> {
    let mut reg = TrackColorInheritRegistry::new();
    reg.register_palette(sample_palette()?)?;
    reg.register_group(TrackGroupNode::new(
        "grp-drums",
        "鼓组",
        Some(RgbaColor::from_hex_rgb(0xE63946)),
        GroupSyncPolicy::PropagateToInheriting,
    )?)?;
    let track = TrackColorNode::new("trk-kick", "底鼓", ColorInheritMode::Inherit, None)?;
    reg.register_track(track)?;
    reg.assign_track_to_group("trk-kick", "grp-drums")?;
    Ok(reg)
}

#[test]
fn rgba_hex_blend_and_brightness() -> Result<(), ColorInheritError> {
    let blue = RgbaColor::from_hex_rgb(0x3A86FF);
    assert_eq!(blue.to_hex_string(), "#3A86FF");
    let semi = blue.with_alpha(128);
    assert_eq!(semi.to_hex_string(), "#3A86FF80");

    let bright = RgbaColor::from_rgb(200, 100, 10).adjust_brightness(80)?;
    assert_eq!(bright, RgbaColor::from_rgb(255, 180, 90));

    let dark = RgbaColor::from_rgb(20, 10, 5).adjust_brightness(-30)?;
    assert_eq!(dark, RgbaColor::from_rgb(0, 0, 0));

    let mixed = RgbaColor::from_rgb(0, 0, 0).blend_with(RgbaColor::from_rgb(100, 200, 50), 50)?;
    assert_eq!(mixed, RgbaColor::from_rgb(50, 100, 25));

    let bad_ratio = blue.blend_with(bright, 101);
    assert_eq!(
        bad_ratio,
        Err(ColorInheritError::InvalidBlendRatio { ratio: 101 })
    );
    let bad_delta = blue.adjust_brightness(300);
    assert_eq!(
        bad_delta,
        Err(ColorInheritError::InvalidBrightnessDelta { value: 300 })
    );
    Ok(())
}

#[test]
fn palette_validation_and_wrapping() -> Result<(), ColorInheritError> {
    let empty = ColorPalette::new("p-empty", "空色盘", vec![], RgbaColor::from_rgb(0, 0, 0));
    assert!(matches!(empty, Err(ColorInheritError::EmptyPalette { .. })));

    let pal = sample_palette()?;
    assert_eq!(pal.color_at_wrapping(0), RgbaColor::from_hex_rgb(0x3A86FF));
    assert_eq!(pal.color_at_wrapping(4), RgbaColor::from_hex_rgb(0x3A86FF));

    let mut used = BTreeSet::new();
    used.insert(RgbaColor::from_hex_rgb(0x3A86FF));
    assert_eq!(
        pal.next_unused_color(&used),
        RgbaColor::from_hex_rgb(0xFF006E)
    );
    Ok(())
}

#[test]
fn group_to_track_to_lane_to_clip_inheritance() -> Result<(), ColorInheritError> {
    let mut reg = build_base_registry()?;
    reg.register_lane(LaneColorNode::new(
        "lane-main",
        "trk-kick",
        None,
        "主自动化轨",
        ColorInheritMode::Inherit,
        None,
    )?)?;
    reg.register_lane(LaneColorNode::new(
        "lane-sub",
        "trk-kick",
        Some("lane-main".to_string()),
        "子自动化轨",
        ColorInheritMode::InheritTinted {
            brightness_delta: 20,
            alpha: 220,
        },
        None,
    )?)?;
    reg.register_clip(ClipColorNode::new(
        "clip-1",
        "trk-kick",
        Some("lane-sub".to_string()),
        "底鼓采样一",
        ColorInheritMode::Inherit,
        None,
    )?)?;

    let group_color = RgbaColor::from_hex_rgb(0xE63946);
    let trk = reg.resolve_track_color("trk-kick")?;
    assert_eq!(trk.color, group_color);
    assert!(trk.is_synced);
    assert_eq!(
        trk.source,
        ColorSource::InheritedFromGroup {
            group_id: "grp-drums".to_string()
        }
    );

    let lane_main = reg.resolve_lane_color("lane-main")?;
    assert_eq!(lane_main.color, group_color);
    assert_eq!(lane_main.depth, 2);

    let lane_sub = reg.resolve_lane_color("lane-sub")?;
    assert_eq!(
        lane_sub.color,
        group_color.adjust_brightness(20)?.with_alpha(220)
    );

    let clip = reg.resolve_clip_color("clip-1")?;
    assert_eq!(clip.color, lane_sub.color);
    assert!(!clip.is_overridden);
    Ok(())
}

#[test]
fn custom_override_and_group_sync_respect_policies() -> Result<(), ColorInheritError> {
    let mut reg = build_base_registry()?;
    reg.register_track(TrackColorNode::new(
        "trk-snare",
        "军鼓",
        ColorInheritMode::Override,
        Some(RgbaColor::from_hex_rgb(0x00FFAA)),
    )?)?;
    reg.assign_track_to_group("trk-snare", "grp-drums")?;

    reg.register_track(TrackColorNode::new(
        "trk-hat",
        "踩镲",
        ColorInheritMode::Inherit,
        None,
    )?)?;
    reg.assign_track_to_group("trk-hat", "grp-drums")?;
    reg.set_track_allow_group_sync("trk-hat", false)?;

    let new_color = RgbaColor::from_hex_rgb(0x1D3557);
    let report = reg.sync_group_color("grp-drums", new_color, CascadeScope::FullSubtree, false)?;
    assert_eq!(report.updated_count, 1);
    assert_eq!(report.skipped_override_count, 1);
    assert_eq!(report.skipped_disabled_count, 1);
    assert_eq!(reg.resolve_track_color("trk-kick")?.color, new_color);
    assert_eq!(
        reg.resolve_track_color("trk-snare")?.color,
        RgbaColor::from_hex_rgb(0x00FFAA)
    );

    let forced_color = RgbaColor::from_hex_rgb(0x457B9D);
    let forced =
        reg.sync_group_color("grp-drums", forced_color, CascadeScope::FullSubtree, true)?;
    assert_eq!(forced.updated_count, 3);
    assert_eq!(forced.skipped_override_count, 0);
    assert_eq!(forced.skipped_disabled_count, 0);
    assert_eq!(reg.resolve_track_color("trk-snare")?.color, forced_color);
    assert!(!reg.resolve_track_color("trk-snare")?.is_overridden);
    Ok(())
}

#[test]
fn locked_group_rejects_color_change_and_sync() -> Result<(), ColorInheritError> {
    let mut reg = build_base_registry()?;
    reg.set_group_locked("grp-drums", true)?;
    let set_err = reg.set_group_color("grp-drums", Some(RgbaColor::from_rgb(1, 2, 3)));
    assert_eq!(
        set_err,
        Err(ColorInheritError::GroupLocked {
            group_id: "grp-drums".to_string()
        })
    );
    let sync_err = reg.sync_group_color(
        "grp-drums",
        RgbaColor::from_rgb(1, 2, 3),
        CascadeScope::TrackOnly,
        true,
    );
    assert_eq!(
        sync_err,
        Err(ColorInheritError::GroupLocked {
            group_id: "grp-drums".to_string()
        })
    );
    Ok(())
}

#[test]
fn lane_depth_and_track_mismatch_validation() -> Result<(), ColorInheritError> {
    let mut reg = build_base_registry()?;
    reg.register_track(TrackColorNode::new(
        "trk-bass",
        "贝斯",
        ColorInheritMode::Inherit,
        None,
    )?)?;
    reg.register_lane(LaneColorNode::new(
        "lane-a",
        "trk-kick",
        None,
        "A",
        ColorInheritMode::Inherit,
        None,
    )?)?;
    let mismatch = reg.register_lane(LaneColorNode::new(
        "lane-b",
        "trk-bass",
        Some("lane-a".to_string()),
        "B",
        ColorInheritMode::Inherit,
        None,
    )?);
    assert!(matches!(
        mismatch,
        Err(ColorInheritError::LaneTrackMismatch { .. })
    ));

    let clip_mismatch = reg.register_clip(ClipColorNode::new(
        "clip-bad",
        "trk-bass",
        Some("lane-a".to_string()),
        "错配片段",
        ColorInheritMode::Inherit,
        None,
    )?);
    assert!(matches!(
        clip_mismatch,
        Err(ColorInheritError::ClipLaneMismatch { .. })
    ));

    let self_cycle = reg.register_lane(LaneColorNode::new(
        "lane-self",
        "trk-kick",
        Some("lane-self".to_string()),
        "自环",
        ColorInheritMode::Inherit,
        None,
    )?);
    assert!(matches!(
        self_cycle,
        Err(ColorInheritError::ParentLaneCycle { .. })
    ));

    let mut shallow = TrackColorInheritRegistry::new().with_max_inherit_depth(1);
    shallow.register_palette(sample_palette()?)?;
    shallow.register_track(TrackColorNode::new(
        "t1",
        "轨1",
        ColorInheritMode::Inherit,
        None,
    )?)?;
    shallow.register_lane(LaneColorNode::new(
        "l1",
        "t1",
        None,
        "L1",
        ColorInheritMode::Inherit,
        None,
    )?)?;
    shallow.register_lane(LaneColorNode::new(
        "l2",
        "t1",
        Some("l1".to_string()),
        "L2",
        ColorInheritMode::Inherit,
        None,
    )?)?;
    shallow.register_lane(LaneColorNode::new(
        "l3",
        "t1",
        Some("l2".to_string()),
        "L3",
        ColorInheritMode::Inherit,
        None,
    )?)?;
    let deep_err = shallow.resolve_lane_color("l3");
    assert!(matches!(
        deep_err,
        Err(ColorInheritError::MaxInheritDepthExceeded { .. })
    ));
    Ok(())
}

#[test]
fn reset_subtree_auto_palette_and_audit() -> Result<(), ColorInheritError> {
    let mut reg = build_base_registry()?;
    reg.register_track(TrackColorNode::new(
        "trk-vox",
        "人声",
        ColorInheritMode::Inherit,
        None,
    )?)?;
    reg.register_track(TrackColorNode::new(
        "trk-keys",
        "键盘",
        ColorInheritMode::Inherit,
        None,
    )?)?;
    let assigned = reg.auto_assign_palette_colors()?;
    assert_eq!(assigned, 3);
    assert_ne!(
        reg.resolve_track_color("trk-vox")?.color,
        reg.resolve_track_color("trk-keys")?.color
    );

    reg.register_lane(LaneColorNode::new(
        "lane-vox",
        "trk-vox",
        None,
        "人声包络",
        ColorInheritMode::Override,
        Some(RgbaColor::from_rgb(10, 10, 10)),
    )?)?;
    reg.register_clip(ClipColorNode::new(
        "clip-vox",
        "trk-vox",
        Some("lane-vox".to_string()),
        "主歌片段",
        ColorInheritMode::Override,
        Some(RgbaColor::from_rgb(20, 20, 20)),
    )?)?;

    let reset = reg.reset_subtree_to_inherit("trk-vox", true, true)?;
    assert_eq!(reset, 2);
    assert!(!reg.resolve_lane_color("lane-vox")?.is_overridden);
    assert!(!reg.resolve_clip_color("clip-vox")?.is_overridden);

    reg.set_track_override("trk-vox", RgbaColor::from_rgb(15, 15, 15))?;
    let audit = reg.audit(RgbaColor::from_rgb(10, 10, 10), 450)?;
    assert_eq!(audit.total_groups, 1);
    assert_eq!(audit.total_tracks, 3);
    assert_eq!(audit.total_lanes, 1);
    assert_eq!(audit.total_clips, 1);
    assert_eq!(audit.override_count, 1);
    assert!(!audit.low_contrast_warnings.is_empty());

    let resolved = reg.resolve_conflict("trk-vox", ConflictResolution::PreferParentTrack)?;
    assert!(!resolved.is_overridden);
    assert!(!reg.change_log().is_empty());
    reg.clear_change_log();
    assert!(reg.change_log().is_empty());
    Ok(())
}

#[test]
fn manual_group_policy_and_chinese_error_messages() -> Result<(), ColorInheritError> {
    let mut reg = build_base_registry()?;
    reg.set_group_sync_policy("grp-drums", GroupSyncPolicy::Manual)?;
    let report = reg.sync_group_color(
        "grp-drums",
        RgbaColor::from_hex_rgb(0x2A9D8F),
        CascadeScope::TrackOnly,
        false,
    )?;
    assert_eq!(report.updated_count, 0);

    let err = reg.resolve_track_color("missing-track");
    if let Err(e) = err {
        assert!(e.to_string().contains("未找到音轨"));
    } else {
        return Err(ColorInheritError::TrackNotFound {
            track_id: "missing-track".to_string(),
        });
    }
    let bad_mode = TrackColorNode::new("trk-x", "X", ColorInheritMode::Override, None);
    if let Err(e) = bad_mode {
        assert!(e.to_string().contains("自定义覆写"));
    } else {
        return Err(ColorInheritError::MissingCustomColor {
            entity: "音轨",
            id: "trk-x".to_string(),
        });
    }
    Ok(())
}
