use super::{
    ClipNode, ColorOrigin, ColorSource, FolderNode, PaletteError, PaletteTheme, RgbColor,
    ThemeMode, TrackColorHierarchy, TrackKind, TrackNode,
};
use std::collections::BTreeSet;

fn build_sample_hierarchy(theme: PaletteTheme) -> Result<TrackColorHierarchy, PaletteError> {
    let mut h = TrackColorHierarchy::new(theme);
    h.add_folder(FolderNode {
        id: "drums".to_string(),
        parent_folder_id: None,
        color_source: ColorSource::Custom(RgbColor::new(20, 30, 48)),
    })?;
    h.add_folder(FolderNode {
        id: "percussion".to_string(),
        parent_folder_id: Some("drums".to_string()),
        color_source: ColorSource::Inherit,
    })?;
    h.add_track(TrackNode {
        id: "kick".to_string(),
        kind: TrackKind::Audio,
        folder_id: Some("drums".to_string()),
        color_source: ColorSource::Inherit,
    })?;
    h.add_track(TrackNode {
        id: "snare".to_string(),
        kind: TrackKind::Audio,
        folder_id: Some("percussion".to_string()),
        color_source: ColorSource::Inherit,
    })?;
    h.add_track(TrackNode {
        id: "synth".to_string(),
        kind: TrackKind::Instrument,
        folder_id: None,
        color_source: ColorSource::AutoByKind,
    })?;
    h.add_clip(ClipNode {
        id: "clip_kick_1".to_string(),
        track_id: "kick".to_string(),
        color_source: ColorSource::Inherit,
    })?;
    h.add_clip(ClipNode {
        id: "clip_snare_override".to_string(),
        track_id: "snare".to_string(),
        color_source: ColorSource::Custom(RgbColor::new(250, 250, 210)),
    })?;
    Ok(h)
}

#[test]
fn test_hex_roundtrip_and_invalid_input() {
    let parsed = RgbColor::from_hex("#1a2B3c");
    assert_eq!(parsed, Ok(RgbColor::new(26, 43, 60)));
    assert_eq!(parsed.map(RgbColor::to_hex), Ok("#1A2B3C".to_string()));
    assert!(matches!(
        RgbColor::from_hex("#12345"),
        Err(PaletteError::InvalidHexColor(_))
    ));
    assert!(matches!(
        RgbColor::from_hex("#GGGGGG"),
        Err(PaletteError::InvalidHexColor(_))
    ));
}

#[test]
fn test_three_level_inheritance_and_override() {
    let Ok(h) = build_sample_hierarchy(PaletteTheme::preset_dark()) else {
        assert!(false);
        return;
    };

    let Ok(folder_res) = h.resolve_folder("drums") else {
        assert!(false);
        return;
    };
    assert_eq!(folder_res.background, RgbColor::new(20, 30, 48));
    assert_eq!(
        folder_res.origin,
        ColorOrigin::FolderOverride("drums".to_string())
    );

    let Ok(sub_res) = h.resolve_folder("percussion") else {
        assert!(false);
        return;
    };
    assert_eq!(sub_res.background, RgbColor::new(20, 30, 48));
    assert_eq!(
        sub_res.origin,
        ColorOrigin::FolderInherited("drums".to_string())
    );

    let Ok(track_res) = h.resolve_track("snare") else {
        assert!(false);
        return;
    };
    assert_eq!(track_res.background, RgbColor::new(20, 30, 48));
    assert_eq!(
        track_res.origin,
        ColorOrigin::FolderInherited("drums".to_string())
    );

    let Ok(clip_inh) = h.resolve_clip("clip_kick_1") else {
        assert!(false);
        return;
    };
    assert_eq!(clip_inh.background, RgbColor::new(20, 30, 48));
    assert_eq!(
        clip_inh.origin,
        ColorOrigin::FolderInherited("drums".to_string())
    );

    let Ok(clip_ovr) = h.resolve_clip("clip_snare_override") else {
        assert!(false);
        return;
    };
    assert_eq!(clip_ovr.background, RgbColor::new(250, 250, 210));
    assert_eq!(clip_ovr.origin, ColorOrigin::ClipOverride);
}

#[test]
fn test_auto_color_by_track_kind_and_theme_switch() {
    let Ok(mut h) = build_sample_hierarchy(PaletteTheme::preset_light()) else {
        assert!(false);
        return;
    };
    let Ok(light_synth) = h.resolve_track("synth") else {
        assert!(false);
        return;
    };
    assert_eq!(light_synth.background, RgbColor::new(139, 92, 246));
    assert_eq!(
        light_synth.origin,
        ColorOrigin::AutoByTrackKind(TrackKind::Instrument)
    );

    h.set_theme(PaletteTheme::preset_dark());
    let Ok(dark_synth) = h.resolve_track("synth") else {
        assert!(false);
        return;
    };
    assert_eq!(dark_synth.background, RgbColor::new(109, 40, 217));
    assert_eq!(h.theme().mode, ThemeMode::Dark);
}

#[test]
fn test_wcag_contrast_fallback_for_light_and_dark_themes() {
    let light_theme = PaletteTheme::preset_light();
    let (fg_on_dark, ratio_dark, aa_dark, fallback_dark) =
        light_theme.resolve_foreground(RgbColor::new(12, 18, 30));
    assert_eq!(fg_on_dark, light_theme.light_text);
    assert!(ratio_dark >= 4.5);
    assert!(aa_dark);
    assert!(fallback_dark);

    let dark_theme = PaletteTheme::preset_dark();
    let (fg_on_bright, ratio_bright, aa_bright, fallback_bright) =
        dark_theme.resolve_foreground(RgbColor::new(250, 250, 210));
    assert_eq!(fg_on_bright, dark_theme.dark_text);
    assert!(ratio_bright >= 4.5);
    assert!(aa_bright);
    assert!(fallback_bright);

    assert!(matches!(
        PaletteTheme::preset_dark().with_min_contrast(0.5),
        Err(PaletteError::InvalidContrastThreshold(_))
    ));
}

#[test]
fn test_batch_recolor_tracks_and_undo_snapshot() {
    let Ok(mut h) = build_sample_hierarchy(PaletteTheme::preset_dark()) else {
        assert!(false);
        return;
    };
    let mut ids = BTreeSet::new();
    ids.insert("kick".to_string());
    ids.insert("synth".to_string());
    let new_color = RgbColor::new(255, 100, 50);
    let Ok(changed) = h.batch_recolor_tracks(
        "snap-1",
        "批量重着色选中轨",
        &ids,
        ColorSource::Custom(new_color),
    ) else {
        assert!(false);
        return;
    };
    assert_eq!(changed, 2);
    assert_eq!(h.snapshot_count(), 1);

    let Ok(kick_after) = h.resolve_track("kick") else {
        assert!(false);
        return;
    };
    assert_eq!(kick_after.background, new_color);
    assert_eq!(kick_after.origin, ColorOrigin::TrackOverride);

    let Ok(undone_id) = h.undo_latest() else {
        assert!(false);
        return;
    };
    assert_eq!(undone_id, Some("snap-1".to_string()));
    assert_eq!(h.snapshot_count(), 0);

    let Ok(kick_restored) = h.resolve_track("kick") else {
        assert!(false);
        return;
    };
    assert_eq!(kick_restored.background, RgbColor::new(20, 30, 48));
    assert_eq!(
        kick_restored.origin,
        ColorOrigin::FolderInherited("drums".to_string())
    );
}

#[test]
fn test_batch_recolor_folder_subtree_and_undo() {
    let Ok(mut h) = build_sample_hierarchy(PaletteTheme::preset_dark()) else {
        assert!(false);
        return;
    };
    let subtree_color = RgbColor::new(0, 128, 128);
    let Ok(changed) = h.batch_recolor_folder_subtree(
        "snap-subtree",
        "重着色鼓组子树",
        "drums",
        ColorSource::Custom(subtree_color),
        true,
    ) else {
        assert!(false);
        return;
    };
    assert_eq!(changed, 6);

    let Ok(clip_after) = h.resolve_clip("clip_snare_override") else {
        assert!(false);
        return;
    };
    assert_eq!(clip_after.background, subtree_color);

    let Ok(restored) = h.undo_snapshot("snap-subtree") else {
        assert!(false);
        return;
    };
    assert_eq!(restored, 6);

    let Ok(clip_restored) = h.resolve_clip("clip_snare_override") else {
        assert!(false);
        return;
    };
    assert_eq!(clip_restored.background, RgbColor::new(250, 250, 210));
}

#[test]
fn test_error_paths_are_simplified_chinese() {
    let mut h = TrackColorHierarchy::new(PaletteTheme::preset_dark());
    let Err(err_missing) = h.resolve_track("not_exist") else {
        assert!(false);
        return;
    };
    assert!(err_missing.to_string().contains("未找到轨道"));

    let Err(err_empty) = h.add_folder(FolderNode {
        id: "   ".to_string(),
        parent_folder_id: None,
        color_source: ColorSource::Inherit,
    }) else {
        assert!(false);
        return;
    };
    assert!(err_empty.to_string().contains("标识符不能为空"));

    let Err(err_snap) = h.undo_snapshot("missing_snap") else {
        assert!(false);
        return;
    };
    assert!(err_snap.to_string().contains("未找到撤销快照"));
}

#[test]
fn test_folder_fallback_to_track_kind_when_root_inherits() {
    let mut h = TrackColorHierarchy::new(PaletteTheme::preset_light());
    let Ok(()) = h.add_folder(FolderNode {
        id: "root".to_string(),
        parent_folder_id: None,
        color_source: ColorSource::Inherit,
    }) else {
        assert!(false);
        return;
    };
    let Ok(()) = h.add_track(TrackNode {
        id: "vox".to_string(),
        kind: TrackKind::Audio,
        folder_id: Some("root".to_string()),
        color_source: ColorSource::Inherit,
    }) else {
        assert!(false);
        return;
    };
    let Ok(folder_res) = h.resolve_folder("root") else {
        assert!(false);
        return;
    };
    assert_eq!(
        folder_res.origin,
        ColorOrigin::ThemeDefault(ThemeMode::Light)
    );
    let Ok(track_res) = h.resolve_track("vox") else {
        assert!(false);
        return;
    };
    assert_eq!(
        track_res.origin,
        ColorOrigin::AutoByTrackKind(TrackKind::Audio)
    );
}
