use super::*;

#[test]
fn test_hex_roundtrip_and_invalid_input() {
    let color = RgbColor::from_hex_str("#2979ff").ok();
    assert_eq!(color, Some(RgbColor::new(41, 121, 255)));
    assert_eq!(RgbColor::new(41, 121, 255).to_hex_string(), "#2979FF");
    let no_hash = RgbColor::from_hex_str("00a86b").ok();
    assert_eq!(no_hash, Some(RgbColor::new(0, 168, 107)));
    let bad = RgbColor::from_hex_str("#12ZZ34");
    assert!(matches!(bad, Err(PaletteSpecError::InvalidHexFormat(_))));
    let short = RgbColor::from_hex_str("#123");
    assert!(matches!(short, Err(PaletteSpecError::InvalidHexFormat(_))));
}

#[test]
fn test_luminance_and_contrast_basics() {
    let black = RgbColor::new(0, 0, 0);
    let white = RgbColor::new(255, 255, 255);
    assert!((black.relative_luminance() - 0.0).abs() < 1e-9);
    assert!((white.relative_luminance() - 1.0).abs() < 1e-9);
    let bw_ratio = black.contrast_ratio(white);
    assert!((bw_ratio - 21.0).abs() < 1e-6);
    assert!((white.contrast_ratio(black) - 21.0).abs() < 1e-6);
    let same_ratio = white.contrast_ratio(white);
    assert!((same_ratio - 1.0).abs() < 1e-9);
}

#[test]
fn test_blend_and_rgba_composite() {
    let fg = RgbColor::new(255, 0, 0);
    let bg = RgbColor::new(0, 0, 255);
    let mid = fg.blend_over(bg, 0.5).ok();
    assert_eq!(mid, Some(RgbColor::new(128, 0, 128)));
    assert!(fg.blend_over(bg, 1.5).is_err());
    assert!(fg.blend_over(bg, -0.1).is_err());
    assert!(fg.blend_over(bg, f64::NAN).is_err());

    let rgba = RgbaColor::new(255, 255, 255, 128);
    let comp = rgba.composite_over(RgbColor::new(0, 0, 0));
    assert_eq!(comp.red, 128);
    assert_eq!(comp.green, 128);
    assert_eq!(comp.blue, 128);
}

#[test]
fn test_color_vision_simulation_modes() {
    let red = RgbColor::new(220, 40, 40);
    assert_eq!(simulate_color_vision(red, ColorVisionMode::Normal), red);

    let gray = simulate_color_vision(red, ColorVisionMode::Achromatopsia);
    assert_eq!(gray.red, gray.green);
    assert_eq!(gray.green, gray.blue);

    let protan = simulate_color_vision(red, ColorVisionMode::Protanopia);
    let green = RgbColor::new(40, 180, 60);
    let protan_green = simulate_color_vision(green, ColorVisionMode::Protanopia);
    assert!(protan.distance_sq(protan_green) < red.distance_sq(green));

    let deut = simulate_color_vision(red, ColorVisionMode::Deuteranopia);
    let trit = simulate_color_vision(red, ColorVisionMode::Tritanopia);
    assert_ne!(deut, red);
    assert_ne!(trit, red);
}

#[test]
fn test_adapt_color_for_contrast_meets_wcag() {
    let bg = RgbColor::new(34, 38, 46);
    let low_contrast = RgbColor::new(50, 56, 66);
    let res = adapt_color_for_contrast(low_contrast, bg, 4.5);
    assert!(res.is_ok());
    if let Ok(adapted) = res {
        assert!(adapted.was_adjusted);
        assert!(adapted.meets_target);
        assert!(adapted.achieved_ratio >= 4.5);
    }

    let already_ok = RgbColor::new(240, 244, 248);
    let res_ok = adapt_color_for_contrast(already_ok, bg, 4.5);
    assert!(res_ok.is_ok());
    if let Ok(adapted) = res_ok {
        assert!(!adapted.was_adjusted);
        assert!(adapted.meets_target);
        assert_eq!(adapted.adapted, already_ok);
    }

    assert!(matches!(
        adapt_color_for_contrast(already_ok, bg, 0.5),
        Err(PaletteSpecError::InvalidContrastTarget(_))
    ));
    assert!(matches!(
        adapt_color_for_contrast(already_ok, bg, 25.0),
        Err(PaletteSpecError::InvalidContrastTarget(_))
    ));
}

#[test]
fn test_theme_presets_validation_and_missing_surface() {
    let themes = [
        ThemeSpec::default_dark(),
        ThemeSpec::default_light(),
        ThemeSpec::high_contrast_dark(),
        ThemeSpec::high_contrast_light(),
    ];
    for theme in &themes {
        assert!(theme.validate().is_ok());
    }
    let mut broken = ThemeSpec::default_dark();
    broken.surfaces.remove(&SurfaceRole::MutedOverlay);
    assert!(matches!(
        broken.validate(),
        Err(PaletteSpecError::InvalidThemeSurface(_))
    ));
}

#[test]
fn test_palette_validation_and_role_resolution() {
    let palette_res = TrackPalette::default_studio_palette();
    assert!(palette_res.is_ok());
    if let Ok(mut palette) = palette_res {
        assert!(palette.validate().is_ok());
        assert_eq!(
            palette
                .resolve_entry_for_role(TrackRole::Audio)
                .map(|e| e.slot_id.as_str()),
            Some("cobalt")
        );
        assert_eq!(
            palette
                .resolve_entry_for_role(TrackRole::Master)
                .map(|e| e.slot_id.as_str()),
            Some("slate-gold")
        );

        let dup_entry = PaletteEntry::new(
            "cobalt",
            "重复钴蓝",
            RgbColor::new(0, 0, 255),
            &[TrackRole::Audio],
            true,
        );
        assert!(dup_entry.is_ok());
        if let Ok(dup) = dup_entry {
            assert!(matches!(
                palette.insert_entry(dup),
                Err(PaletteSpecError::DuplicateSlotId(_))
            ));
        }

        assert!(matches!(
            palette.set_role_default(TrackRole::Audio, "nonexistent"),
            Err(PaletteSpecError::MissingRoleDefault(_))
        ));
    }
}

#[test]
fn test_adapt_entry_across_all_themes_meets_contrast() {
    let palette_res = TrackPalette::default_studio_palette();
    assert!(palette_res.is_ok());
    let themes = [
        ThemeSpec::default_dark(),
        ThemeSpec::default_light(),
        ThemeSpec::high_contrast_dark(),
        ThemeSpec::high_contrast_light(),
    ];
    if let Ok(palette) = palette_res {
        for theme in &themes {
            for entry in palette.entries.values() {
                let adapted_res = adapt_entry_to_theme(entry, theme);
                assert!(adapted_res.is_ok());
                if let Ok(style) = adapted_res {
                    assert!(style.text_contrast.ratio >= theme.min_text_contrast.min_ratio());
                    assert!(style.waveform_contrast.ratio >= theme.min_ui_contrast.min_ratio());
                }
            }
        }
    }
}

#[test]
fn test_audit_palette_detects_close_colors_and_missing_roles() {
    let mut palette = match TrackPalette::new("audit-test", "审计测试调色板") {
        Ok(p) => p,
        Err(_) => return,
    };
    let e1 = PaletteEntry::new(
        "slot-a",
        "近似红甲",
        RgbColor::new(200, 50, 50),
        &[TrackRole::Audio],
        true,
    );
    let e2 = PaletteEntry::new(
        "slot-b",
        "近似红乙",
        RgbColor::new(204, 52, 52),
        &[TrackRole::Midi],
        true,
    );
    assert!(e1.is_ok() && e2.is_ok());
    if let (Ok(entry1), Ok(entry2)) = (e1, e2) {
        assert!(palette.insert_entry(entry1).is_ok());
        assert!(palette.insert_entry(entry2).is_ok());
        assert!(palette.set_role_default(TrackRole::Audio, "slot-a").is_ok());
        assert!(palette.set_role_default(TrackRole::Midi, "slot-b").is_ok());
    }

    let theme = ThemeSpec::default_dark();
    let report_res = audit_palette_for_theme(
        &palette,
        &theme,
        1600,
        &[ColorVisionMode::Protanopia, ColorVisionMode::Deuteranopia],
    );
    assert!(report_res.is_ok());
    if let Ok(report) = report_res {
        assert!(!report.is_compliant);
        assert!(
            report
                .issues
                .iter()
                .any(|i| i.kind == PaletteAuditIssueKind::LowSlotSeparation)
        );
        assert!(
            report
                .issues
                .iter()
                .any(|i| i.kind == PaletteAuditIssueKind::LowCvdSeparation)
        );
        assert!(
            report
                .issues
                .iter()
                .any(|i| i.kind == PaletteAuditIssueKind::MissingRoleDefault)
        );
    }
}

#[test]
fn test_theme_adaptation_matrix_completeness() {
    let palette_res = TrackPalette::default_studio_palette();
    assert!(palette_res.is_ok());
    let themes = [
        ThemeSpec::default_dark(),
        ThemeSpec::default_light(),
        ThemeSpec::high_contrast_dark(),
        ThemeSpec::high_contrast_light(),
    ];
    if let Ok(palette) = palette_res {
        let matrix_res = build_theme_adaptation_matrix(&palette, &themes);
        assert!(matrix_res.is_ok());
        if let Ok(matrix) = matrix_res {
            assert_eq!(matrix.len(), 4);
            for theme in &themes {
                let row = matrix.get(&theme.theme_id);
                assert!(row.is_some());
                if let Some(by_slot) = row {
                    assert_eq!(by_slot.len(), palette.entries.len());
                }
            }
        }
    }
}

#[test]
fn test_error_messages_are_simplified_chinese() {
    let errors = [
        PaletteSpecError::InvalidHexFormat("bad".to_string()),
        PaletteSpecError::EmptyIdentifier("slot_id".to_string()),
        PaletteSpecError::InvalidThemeSurface("缺少轨道头".to_string()),
        PaletteSpecError::MissingRoleDefault("音频轨".to_string()),
        PaletteSpecError::InvalidContrastTarget("0.5".to_string()),
        PaletteSpecError::InvalidPaletteEntry("空".to_string()),
        PaletteSpecError::DuplicateSlotId("cobalt".to_string()),
        PaletteSpecError::IncompatibleAlpha("2.0".to_string()),
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
