use super::{
    AutoColorStrategy, RgbColor, TrackColorIconError, TrackColorRole, TrackIconKind,
    TrackNameStyle, TrackNamingRule, TrackPalettePreset, batch_assign_appearances,
    format_indexed_name, next_incremented_name, resolve_track_color, split_name_and_suffix,
    suggest_appearance, validate_appearance,
};

#[test]
fn role_and_icon_tables_are_complete_and_chinese() {
    for role in TrackColorRole::all() {
        assert!(!role.label_zh().is_empty());
        assert!(!role.default_icon().label_zh().is_empty());
        assert!(!role.default_icon().code().is_empty());
        assert!(role.default_palette_index() < 16);
    }
    for icon in TrackIconKind::all() {
        assert!(!icon.code().is_empty());
        assert!(!icon.label_zh().is_empty());
    }
}

#[test]
fn category_hint_matches_zh_and_en() {
    assert_eq!(
        TrackColorRole::from_category_hint("主唱 人声"),
        TrackColorRole::Vocal
    );
    assert_eq!(
        TrackColorRole::from_category_hint("Lead Vox"),
        TrackColorRole::Vocal
    );
    assert_eq!(
        TrackColorRole::from_category_hint("底鼓"),
        TrackColorRole::Drum
    );
    assert_eq!(
        TrackColorRole::from_category_hint("Snare Top"),
        TrackColorRole::Drum
    );
    assert_eq!(
        TrackColorRole::from_category_hint("电贝斯"),
        TrackColorRole::Bass
    );
    assert_eq!(
        TrackColorRole::from_category_hint("木吉他"),
        TrackColorRole::Guitar
    );
    assert_eq!(
        TrackColorRole::from_category_hint("三角钢琴"),
        TrackColorRole::Keys
    );
    assert_eq!(
        TrackColorRole::from_category_hint("Warm Pad"),
        TrackColorRole::Synth
    );
    assert_eq!(
        TrackColorRole::from_category_hint("大提琴"),
        TrackColorRole::Strings
    );
    assert_eq!(
        TrackColorRole::from_category_hint("混响返回"),
        TrackColorRole::FxReturn
    );
    assert_eq!(
        TrackColorRole::from_category_hint("Master Bus"),
        TrackColorRole::GroupBus
    );
    assert_eq!(
        TrackColorRole::from_category_hint("母带输出"),
        TrackColorRole::Master
    );
    assert_eq!(
        TrackColorRole::from_category_hint("未知轨道"),
        TrackColorRole::Audio
    );
}

#[test]
fn rgb_hex_roundtrip_and_contrast_helpers() {
    let color = RgbColor::parse_hex("#3a7bd5");
    assert_eq!(color, Ok(RgbColor::new(0x3A, 0x7B, 0xD5)));
    if let Ok(parsed) = color {
        assert_eq!(parsed.to_hex(), "#3A7BD5");
        let fg = parsed.preferred_foreground();
        assert_eq!(parsed.is_legible_on(fg, 3.0), Ok(true));
    }
    let deep = RgbColor::new(0x1E, 0x3A, 0x8A);
    assert_eq!(
        deep.is_legible_on(deep.preferred_foreground(), 4.5),
        Ok(true)
    );
    assert!(matches!(
        RgbColor::parse_hex("12345"),
        Err(TrackColorIconError::InvalidHexColor { .. })
    ));
    assert!(matches!(
        RgbColor::parse_hex("#ZZZZZZ"),
        Err(TrackColorIconError::InvalidHexColor { .. })
    ));

    let black = RgbColor::new(0, 0, 0);
    let white = RgbColor::new(255, 255, 255);
    assert!((black.contrast_ratio(white) - 21.0).abs() < 0.01);
    assert_eq!(black.blend(white, 0.5), Ok(RgbColor::new(128, 128, 128)));
    assert!(matches!(
        black.blend(white, -0.1),
        Err(TrackColorIconError::InvalidBlendFactor { .. })
    ));
    assert!(matches!(
        black.blend(white, f64::NAN),
        Err(TrackColorIconError::InvalidBlendFactor { .. })
    ));
    assert!(matches!(
        black.is_legible_on(white, 0.5),
        Err(TrackColorIconError::InvalidContrastThreshold { .. })
    ));
}

#[test]
fn palette_presets_have_16_swatches_and_wrap() {
    let presets = [
        TrackPalettePreset::StudioDefault,
        TrackPalettePreset::WarmAnalog,
        TrackPalettePreset::HighContrast,
        TrackPalettePreset::PastelLight,
        TrackPalettePreset::NeonNight,
    ];
    for preset in presets {
        assert!(!preset.label_zh().is_empty());
        assert_eq!(preset.swatches().len(), preset.swatch_count());
        assert_eq!(preset.color_at(0), preset.color_at(16));
        assert_eq!(preset.next_auto_color(3), preset.color_at(19));
    }
}

#[test]
fn split_and_format_names() {
    assert_eq!(
        split_name_and_suffix("人声 2"),
        ("人声".to_owned(), Some(2))
    );
    assert_eq!(
        split_name_and_suffix("Lead_03"),
        ("Lead".to_owned(), Some(3))
    );
    assert_eq!(split_name_and_suffix("主鼓"), ("主鼓".to_owned(), None));
    assert_eq!(split_name_and_suffix("鼓 0"), ("鼓 0".to_owned(), None));
    assert_eq!(
        format_indexed_name("人声", 2, TrackNameStyle::SpaceNumber),
        "人声 2"
    );
    assert_eq!(
        format_indexed_name("人声", 2, TrackNameStyle::ZeroPaddedTwo),
        "人声 02"
    );
    assert_eq!(
        format_indexed_name("人声", 2, TrackNameStyle::ZeroPaddedThree),
        "人声 002"
    );
    assert_eq!(
        format_indexed_name("人声", 2, TrackNameStyle::UnderscoreNumber),
        "人声_2"
    );
}

#[test]
fn auto_increment_naming_handles_collisions_and_limits() {
    let rule = TrackNamingRule::default();
    assert_eq!(
        next_incremented_name("人声", &[], &rule),
        Ok("人声".to_owned())
    );
    assert_eq!(
        next_incremented_name("人声", &["人声"], &rule),
        Ok("人声 2".to_owned())
    );
    assert_eq!(
        next_incremented_name("人声", &["人声", "人声 2", "人声 4"], &rule),
        Ok("人声 5".to_owned())
    );

    let padded = TrackNamingRule {
        style: TrackNameStyle::ZeroPaddedTwo,
        ..TrackNamingRule::default()
    };
    assert_eq!(
        next_incremented_name("吉他", &["吉他"], &padded),
        Ok("吉他 02".to_owned())
    );

    assert_eq!(
        next_incremented_name("   ", &[], &rule),
        Err(TrackColorIconError::EmptyBaseName)
    );

    let tight = TrackNamingRule {
        max_name_chars: 4,
        ..TrackNamingRule::default()
    };
    assert!(matches!(
        next_incremented_name("主唱轨道", &["主唱轨道"], &tight),
        Err(TrackColorIconError::NameTooLong { .. })
    ));

    let invalid = TrackNamingRule {
        max_name_chars: 0,
        ..TrackNamingRule::default()
    };
    assert!(matches!(
        next_incremented_name("鼓组", &[], &invalid),
        Err(TrackColorIconError::InvalidMaxNameChars { .. })
    ));
}

#[test]
fn color_strategy_and_suggest_appearance() {
    let preset = TrackPalettePreset::StudioDefault;
    let parent = RgbColor::new(10, 20, 30);
    assert_eq!(
        resolve_track_color(
            TrackColorRole::Vocal,
            preset,
            AutoColorStrategy::ByCategory,
            5,
            Some(parent)
        ),
        preset.color_for_role(TrackColorRole::Vocal)
    );
    assert_eq!(
        resolve_track_color(
            TrackColorRole::Vocal,
            preset,
            AutoColorStrategy::RoundRobin,
            5,
            Some(parent)
        ),
        preset.color_at(5)
    );
    assert_eq!(
        resolve_track_color(
            TrackColorRole::Vocal,
            preset,
            AutoColorStrategy::InheritParent,
            5,
            Some(parent)
        ),
        parent
    );
    assert_eq!(
        resolve_track_color(
            TrackColorRole::Vocal,
            preset,
            AutoColorStrategy::InheritParent,
            5,
            None
        ),
        preset.color_for_role(TrackColorRole::Vocal)
    );

    let rule = TrackNamingRule::default();
    let spec = suggest_appearance(
        "钢琴",
        &["钢琴"],
        preset,
        AutoColorStrategy::ByCategory,
        None,
        &rule,
    );
    assert!(spec.is_ok());
    if let Ok(item) = spec {
        assert_eq!(item.name, "钢琴 2");
        assert_eq!(item.role, TrackColorRole::Keys);
        assert_eq!(item.icon, TrackIconKind::Piano);
        assert_eq!(validate_appearance(&item, &["钢琴"], &rule), Ok(()));
        assert!(matches!(
            validate_appearance(&item, &["钢琴 2"], &rule),
            Err(TrackColorIconError::DuplicateTrackName { .. })
        ));
    }
}

#[test]
fn batch_assign_generates_unique_names_and_rejects_empty() {
    let rule = TrackNamingRule::default();
    assert_eq!(
        batch_assign_appearances(
            &[],
            &[],
            TrackPalettePreset::WarmAnalog,
            AutoColorStrategy::ByCategory,
            None,
            &rule,
        ),
        Err(TrackColorIconError::EmptyBatch)
    );

    let assigned = batch_assign_appearances(
        &[
            TrackColorRole::Vocal,
            TrackColorRole::Vocal,
            TrackColorRole::Drum,
        ],
        &["人声"],
        TrackPalettePreset::WarmAnalog,
        AutoColorStrategy::RoundRobin,
        None,
        &rule,
    );
    assert!(assigned.is_ok());
    if let Ok(list) = assigned {
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].name, "人声 2");
        assert_eq!(list[1].name, "人声 3");
        assert_eq!(list[2].name, "鼓组");
        assert_ne!(list[0].color, list[1].color);
    }
}

#[test]
fn error_display_is_simplified_chinese() {
    let errors = [
        TrackColorIconError::EmptyBaseName,
        TrackColorIconError::NameTooLong {
            length: 60,
            max_chars: 48,
        },
        TrackColorIconError::InvalidMaxNameChars { value: 200 },
        TrackColorIconError::InvalidHexColor {
            raw: "xyz".to_owned(),
        },
        TrackColorIconError::InvalidBlendFactor { value: 1.5 },
        TrackColorIconError::InvalidContrastThreshold { value: 0.2 },
        TrackColorIconError::DuplicateTrackName {
            name: "人声".to_owned(),
        },
        TrackColorIconError::SequenceExhausted {
            base_name: "人声".to_owned(),
        },
        TrackColorIconError::EmptyBatch,
        TrackColorIconError::InvalidBatchSize {
            count: 300,
            max_count: 256,
        },
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}
