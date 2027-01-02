use super::*;

#[test]
fn test_rgba_hex_hsl_and_contrast_roundtrip() {
    let parsed = match Rgba8::from_hex("#3A86E8") {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "解析 6 位十六进制颜色失败: {}", err);
            return;
        }
    };
    assert_eq!(parsed, Rgba8::from_rgb(58, 134, 232));
    assert_eq!(parsed.to_hex_rgb(), "#3A86E8");
    assert_eq!(parsed.to_hex_rgba(), "#3A86E8FF");

    let parsed_alpha = match Rgba8::from_hex("D6454580") {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "解析 8 位十六进制颜色失败: {}", err);
            return;
        }
    };
    assert_eq!(parsed_alpha.a, 128);

    let invalid = Rgba8::from_hex("#XYZ123");
    assert!(invalid.is_err());
    if let Err(err) = invalid {
        let msg = err.to_string();
        assert!(msg.contains("无效的十六进制颜色值"));
    }

    let hsl = parsed.to_hsl();
    let back = hsl.to_rgba(255);
    assert!((i16::from(back.r) - i16::from(parsed.r)).abs() <= 2);
    assert!((i16::from(back.g) - i16::from(parsed.g)).abs() <= 2);
    assert!((i16::from(back.b) - i16::from(parsed.b)).abs() <= 2);

    let black = Rgba8::from_rgb(0, 0, 0);
    let white = Rgba8::from_rgb(255, 255, 255);
    assert_eq!(black.contrast_ratio_centi(white), 2100);
    assert_eq!(black.relative_luminance_milli(), 0);
    assert_eq!(white.relative_luminance_milli(), 1000);
}

#[test]
fn test_palette_presets_and_accessibility_audit() {
    let presets = [
        PalettePreset::UnboundStudioDark,
        PalettePreset::ClassicConsoleWarm,
        PalettePreset::HighContrastAccessible,
        PalettePreset::PastelMinimalLight,
        PalettePreset::NeonElectronicLive,
    ];
    for preset in presets {
        let theme = ColorPaletteTheme::from_preset(preset);
        assert!(theme.validate().is_ok());
        assert!(!theme.swatches.is_empty());
    }

    let hc = ColorPaletteTheme::from_preset(PalettePreset::HighContrastAccessible);
    let report = hc.audit_accessibility(
        ContrastStandard::WcagAaNormal,
        &[
            ColorBlindnessMode::Protanopia,
            ColorBlindnessMode::Deuteranopia,
            ColorBlindnessMode::Tritanopia,
        ],
        2000,
    );
    assert_eq!(report.total_swatches, 8);
    assert_eq!(report.contrast_pass_count, 8);
    assert!(report.min_foreground_contrast_centi >= 450);
}

#[test]
fn test_swatch_mutation_and_lock_guard() {
    let mut theme = ColorPaletteTheme::from_preset(PalettePreset::UnboundStudioDark);
    let custom = match PaletteSwatch::new(
        PaletteSwatchId(99),
        "custom_choir",
        "合唱团自定义青",
        Rgba8::from_rgb(80, 190, 175),
        TrackRoleCategory::BackingVocal,
    ) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "创建色板失败: {}", err);
            return;
        }
    };
    assert!(theme.add_swatch(custom.clone()).is_ok());
    assert!(matches!(
        theme.add_swatch(custom),
        Err(PaletteSpecError::DuplicateSwatchId { .. })
    ));

    if let Some(s) = theme.swatches.get_mut(&PaletteSwatchId(99)) {
        s.locked = true;
    }
    assert!(matches!(
        theme.update_swatch_color(PaletteSwatchId(99), Rgba8::from_rgb(10, 20, 30)),
        Err(PaletteSpecError::SwatchLocked { .. })
    ));
    assert!(matches!(
        theme.remove_swatch(PaletteSwatchId(99)),
        Err(PaletteSpecError::SwatchLocked { .. })
    ));

    if let Some(s) = theme.swatches.get_mut(&PaletteSwatchId(99)) {
        s.locked = false;
    }
    assert!(
        theme
            .update_swatch_color(PaletteSwatchId(99), Rgba8::from_rgb(120, 210, 195))
            .is_ok()
    );
    assert!(theme.remove_swatch(PaletteSwatchId(99)).is_ok());
}

#[test]
fn test_priority_resolution_manual_pin_rule_role_and_cycle() {
    let mut mgr = match ProjectColorPaletteManager::with_preset(PalettePreset::UnboundStudioDark) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "初始化管理器失败: {}", err);
            return;
        }
    };
    assert!(mgr.add_default_studio_rules().is_ok());

    let mut t1 = match TrackDescriptor::new(1, "Kick In", TrackRoleCategory::AudioGeneric, 0) {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "创建轨道失败: {}", err);
            return;
        }
    };
    t1.manual_color = Some(Rgba8::from_rgb(255, 0, 128));
    assert!(mgr.register_track(t1).is_ok());

    let mut t2 = match TrackDescriptor::new(2, "Lead Vocal", TrackRoleCategory::LeadVocal, 1) {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "创建轨道失败: {}", err);
            return;
        }
    };
    t2.pinned_swatch = Some(PaletteSwatchId(5));
    assert!(mgr.register_track(t2).is_ok());

    let t3 = match TrackDescriptor::new(3, "Sub Bass 808", TrackRoleCategory::AudioGeneric, 2) {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "创建轨道失败: {}", err);
            return;
        }
    };
    assert!(mgr.register_track(t3).is_ok());

    let t4 = match TrackDescriptor::new(4, "Acoustic Piano", TrackRoleCategory::Keys, 3) {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "创建轨道失败: {}", err);
            return;
        }
    };
    assert!(mgr.register_track(t4).is_ok());

    let t5 = match TrackDescriptor::new(5, "Room Ambience", TrackRoleCategory::AudioGeneric, 4) {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "创建轨道失败: {}", err);
            return;
        }
    };
    assert!(mgr.register_track(t5).is_ok());

    let r1 = match mgr.resolve_track(1) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "解析轨道 1 失败: {}", err);
            return;
        }
    };
    assert_eq!(
        r1.source,
        TrackColorSource::ManualOverride(Rgba8::from_rgb(255, 0, 128))
    );

    let r2 = match mgr.resolve_track(2) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "解析轨道 2 失败: {}", err);
            return;
        }
    };
    assert_eq!(r2.source, TrackColorSource::SwatchPin(PaletteSwatchId(5)));

    let r3 = match mgr.resolve_track(3) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "解析轨道 3 失败: {}", err);
            return;
        }
    };
    assert_eq!(r3.source, TrackColorSource::AutoRule(103));
    assert_eq!(r3.matched_rule_id, Some(103));

    let r4 = match mgr.resolve_track(4) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "解析轨道 4 失败: {}", err);
            return;
        }
    };
    assert_eq!(
        r4.source,
        TrackColorSource::RoleDefault(TrackRoleCategory::Keys)
    );

    let r5 = match mgr.resolve_track(5) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "解析轨道 5 失败: {}", err);
            return;
        }
    };
    assert_eq!(r5.source, TrackColorSource::PaletteCycle(4));
}

#[test]
fn test_folder_cascade_and_cycle_detection() {
    let mut mgr = match ProjectColorPaletteManager::with_preset(PalettePreset::UnboundStudioDark) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "初始化管理器失败: {}", err);
            return;
        }
    };

    let mut folder = match TrackDescriptor::new(10, "Drum Bus Folder", TrackRoleCategory::Folder, 0)
    {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "创建文件夹轨道失败: {}", err);
            return;
        }
    };
    folder.pinned_swatch = Some(PaletteSwatchId(1));
    assert!(mgr.register_track(folder).is_ok());

    let mut child = match TrackDescriptor::new(11, "Overhead L", TrackRoleCategory::AudioGeneric, 1)
    {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "创建子轨道失败: {}", err);
            return;
        }
    };
    child.folder_id = Some(10);
    assert!(mgr.register_track(child).is_ok());

    let child_res = match mgr.resolve_track(11) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "解析子轨道失败: {}", err);
            return;
        }
    };
    assert_eq!(child_res.source, TrackColorSource::FolderCascade(10));
    let folder_res = match mgr.resolve_track(10) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "解析文件夹轨道失败: {}", err);
            return;
        }
    };
    assert_ne!(child_res.base_color, folder_res.base_color);

    let mut cyc_a = match TrackDescriptor::new(20, "Loop A", TrackRoleCategory::AudioGeneric, 2) {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "创建循环轨道 A 失败: {}", err);
            return;
        }
    };
    cyc_a.folder_id = Some(21);
    let mut cyc_b = match TrackDescriptor::new(21, "Loop B", TrackRoleCategory::AudioGeneric, 3) {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "创建循环轨道 B 失败: {}", err);
            return;
        }
    };
    cyc_b.folder_id = Some(20);
    assert!(mgr.register_track(cyc_a).is_ok());
    assert!(mgr.register_track(cyc_b).is_ok());

    assert!(matches!(
        mgr.resolve_track(20),
        Err(PaletteSpecError::FolderCycleDetected { track_id: 20 })
    ));
}

#[test]
fn test_track_state_modifiers_and_clip_policies() {
    let mut mgr = match ProjectColorPaletteManager::with_preset(PalettePreset::UnboundStudioDark) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "初始化管理器失败: {}", err);
            return;
        }
    };

    let mut track = match TrackDescriptor::new(1, "Synth Lead", TrackRoleCategory::Synth, 0) {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "创建轨道失败: {}", err);
            return;
        }
    };
    track.state.frozen = true;
    track.state.muted = true;
    track.state.disabled = true;
    assert!(mgr.register_track(track).is_ok());

    let track_res = match mgr.resolve_track(1) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "解析轨道失败: {}", err);
            return;
        }
    };
    assert_eq!(track_res.display_color.a, mgr.config().disabled_alpha);
    assert_ne!(track_res.display_color, track_res.base_color);

    let mut clip1 = match ClipDescriptor::new(1001, 1, "Take 1", ClipKind::TakeLane) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "创建片段 1 失败: {}", err);
            return;
        }
    };
    clip1.take_index = 1;
    clip1.policy_override = Some(ClipColorPolicy::FollowTrackWithTakeVariation {
        hue_step_deg: 18,
        max_steps: 4,
    });
    assert!(mgr.register_clip(clip1).is_ok());

    let mut clip2 = match ClipDescriptor::new(1002, 1, "Take 2", ClipKind::TakeLane) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "创建片段 2 失败: {}", err);
            return;
        }
    };
    clip2.take_index = 2;
    clip2.locked = true;
    clip2.policy_override = Some(ClipColorPolicy::FollowTrackWithTakeVariation {
        hue_step_deg: 18,
        max_steps: 4,
    });
    assert!(mgr.register_clip(clip2).is_ok());

    let c1 = match mgr.resolve_clip(1001) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "解析片段 1 失败: {}", err);
            return;
        }
    };
    let c2 = match mgr.resolve_clip(1002) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "解析片段 2 失败: {}", err);
            return;
        }
    };
    assert_ne!(c1.body_color, c2.body_color);
    assert!(c1.meets_contrast);
    assert!(c2.meets_contrast);
}

#[test]
fn test_gradient_recolor_theme_migration_diff_and_manifest_integrity() {
    let mut mgr = match ProjectColorPaletteManager::with_preset(PalettePreset::UnboundStudioDark) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "初始化管理器失败: {}", err);
            return;
        }
    };

    for i in 1..=4_u32 {
        let mut t = match TrackDescriptor::new(
            i,
            format!("Strings {}", i),
            TrackRoleCategory::Strings,
            (i - 1) as usize,
        ) {
            Ok(track) => track,
            Err(err) => {
                assert!(false, "创建弦乐轨道失败: {}", err);
                return;
            }
        };
        if i == 4 {
            t.pinned_swatch = Some(PaletteSwatchId(9));
        }
        assert!(mgr.register_track(t).is_ok());
    }

    let before = match mgr.resolve_all_tracks() {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "解析初始轨道失败: {}", err);
            return;
        }
    };

    let grad = match mgr.recolor_tracks_by_gradient(
        &[1, 2, 3],
        Rgba8::from_rgb(220, 40, 40),
        Rgba8::from_rgb(40, 120, 220),
    ) {
        Ok(g) => g,
        Err(err) => {
            assert!(false, "渐变着色失败: {}", err);
            return;
        }
    };
    assert_eq!(grad.get(&1), Some(&Rgba8::from_rgb(220, 40, 40)));
    assert_eq!(grad.get(&3), Some(&Rgba8::from_rgb(40, 120, 220)));

    let after = match mgr.resolve_all_tracks() {
        Ok(a) => a,
        Err(err) => {
            assert!(false, "解析渐变后轨道失败: {}", err);
            return;
        }
    };
    let diff = diff_resolved_tracks(&before, &after);
    assert_eq!(diff.changed_tracks.len(), 3);
    assert_eq!(diff.unchanged_count, 1);

    let migration = match mgr.migrate_theme(
        ColorPaletteTheme::from_preset(PalettePreset::HighContrastAccessible),
        true,
    ) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "主题迁移失败: {}", err);
            return;
        }
    };
    assert_eq!(migration.preserved_manual_tracks, 3);
    assert_eq!(migration.remapped_tracks, 1);

    let mut manifest = match mgr.export_manifest() {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "导出清单失败: {}", err);
            return;
        }
    };
    assert!(verify_manifest_integrity(&manifest).is_ok());
    manifest.fnv1a_checksum ^= 1;
    assert!(matches!(
        verify_manifest_integrity(&manifest),
        Err(PaletteSpecError::ManifestChecksumMismatch { .. })
    ));
}

#[test]
fn test_rule_validation_and_chinese_error_messages() {
    let deep = MatchCondition::Not(Box::new(MatchCondition::Not(Box::new(
        MatchCondition::Not(Box::new(MatchCondition::Not(Box::new(
            MatchCondition::Not(Box::new(MatchCondition::Not(Box::new(
                MatchCondition::Not(Box::new(MatchCondition::Not(Box::new(
                    MatchCondition::Not(Box::new(MatchCondition::TrackRoleIs(
                        TrackRoleCategory::Drums,
                    ))),
                )))),
            )))),
        )))),
    ))));
    let err = deep.validate(0);
    assert!(matches!(
        err,
        Err(PaletteSpecError::RuleConditionDepthExceeded { max_depth: 8 })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("嵌套层级超过最大限制"));
    }

    let empty_comp = MatchCondition::AllOf(Vec::new()).validate(0);
    assert!(matches!(
        empty_comp,
        Err(PaletteSpecError::EmptyCompositeCondition)
    ));

    let bad_hsl = HslColor::new(360, 500, 500);
    assert!(matches!(
        bad_hsl,
        Err(PaletteSpecError::InvalidHslRange { .. })
    ));
    if let Err(e) = bad_hsl {
        assert!(e.to_string().contains("色相角度"));
    }
}
