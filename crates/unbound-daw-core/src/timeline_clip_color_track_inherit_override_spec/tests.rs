use std::collections::BTreeMap;

use super::{
    ClipColorRegistry, ClipColorSpecError, ClipId, ColorResolutionOrigin, ColorSwatchSpec,
    ColorTokenId, PaletteExportFormat, RgbColor, ThemeVariant, TrackId,
};

fn build_swatch(
    token_id: u32,
    key: &str,
    label_zh: &str,
    dark: RgbColor,
    light: RgbColor,
    warm: RgbColor,
    hc: RgbColor,
) -> ColorSwatchSpec {
    let mut variants = BTreeMap::new();
    variants.insert(ThemeVariant::Dark, dark);
    variants.insert(ThemeVariant::Light, light);
    variants.insert(ThemeVariant::WarmAnalog, warm);
    variants.insert(ThemeVariant::HighContrast, hc);
    ColorSwatchSpec {
        token_id: ColorTokenId(token_id),
        key: key.to_string(),
        label_zh: label_zh.to_string(),
        variants,
    }
}

fn setup_registry() -> Result<ClipColorRegistry, ClipColorSpecError> {
    let mut reg = ClipColorRegistry::new(ColorTokenId(1), 3.0)?;
    reg.register_swatch(build_swatch(
        1,
        "slate.neutral",
        "中性灰",
        RgbColor::new(148, 163, 184),
        RgbColor::new(51, 65, 85),
        RgbColor::new(190, 178, 162),
        RgbColor::new(220, 220, 220),
    ))?;
    reg.register_swatch(build_swatch(
        2,
        "vocal.amber",
        "主唱琥珀",
        RgbColor::new(245, 158, 11),
        RgbColor::new(180, 83, 9),
        RgbColor::new(234, 179, 8),
        RgbColor::new(255, 220, 0),
    ))?;
    reg.register_swatch(build_swatch(
        3,
        "drum.coral",
        "鼓组珊瑚",
        RgbColor::new(244, 63, 94),
        RgbColor::new(159, 18, 57),
        RgbColor::new(225, 92, 68),
        RgbColor::new(255, 96, 120),
    ))?;
    reg.register_swatch(build_swatch(
        4,
        "dim.navy",
        "暗海蓝",
        RgbColor::new(30, 34, 48),
        RgbColor::new(230, 234, 240),
        RgbColor::new(42, 38, 34),
        RgbColor::new(18, 18, 22),
    ))?;
    Ok(reg)
}

#[test]
fn rgb_hex_parse_and_roundtrip() -> Result<(), ClipColorSpecError> {
    let c = RgbColor::from_hex("#3a86ff")?;
    assert_eq!(c, RgbColor::new(0x3A, 0x86, 0xFF));
    assert_eq!(c.to_hex_string(), "#3A86FF");
    let no_hash = RgbColor::from_hex("F59E0B")?;
    assert_eq!(no_hash, RgbColor::new(0xF5, 0x9E, 0x0B));
    let err = RgbColor::from_hex("#12345").err();
    assert_eq!(
        err,
        Some(ClipColorSpecError::InvalidHexColor("#12345".to_string()))
    );
    Ok(())
}

#[test]
fn track_inherit_and_propagation_preserves_overrides() -> Result<(), ClipColorSpecError> {
    let mut reg = setup_registry()?;
    let track = TrackId(10);
    reg.set_track_color(track, None, ColorTokenId(2), false)?;
    reg.register_clip(ClipId(101), track, false)?;
    reg.register_clip(ClipId(102), track, false)?;
    reg.register_clip(ClipId(103), track, false)?;
    reg.set_clip_manual_override(ClipId(102), ColorTokenId(3), "副歌重点".to_string())?;
    reg.set_clip_custom_rgb(
        ClipId(103),
        RgbColor::new(0, 210, 170),
        "待返修".to_string(),
    )?;

    let c1 = reg.resolve_clip_color(ClipId(101), ThemeVariant::Dark)?;
    assert_eq!(c1.origin, ColorResolutionOrigin::TrackInherited);
    assert_eq!(c1.resolved_token, Some(ColorTokenId(2)));
    assert_eq!(c1.label_zh, "主唱琥珀");

    reg.set_track_color(track, None, ColorTokenId(1), false)?;
    let report = reg.track_propagation_report(track, ThemeVariant::Dark)?;
    assert_eq!(report.total_clips, 3);
    assert_eq!(report.inherited_clips, 1);
    assert_eq!(report.overridden_clips, 2);
    assert_eq!(report.affected_clip_ids, vec![ClipId(101)]);
    assert_eq!(
        report.preserved_override_ids,
        vec![ClipId(102), ClipId(103)]
    );

    let c1_after = reg.resolve_clip_color(ClipId(101), ThemeVariant::Dark)?;
    assert_eq!(c1_after.resolved_token, Some(ColorTokenId(1)));
    let c2_after = reg.resolve_clip_color(ClipId(102), ThemeVariant::Dark)?;
    assert_eq!(c2_after.origin, ColorResolutionOrigin::ManualTokenOverride);
    assert_eq!(c2_after.label_zh, "副歌重点");
    Ok(())
}

#[test]
fn group_inherit_and_fallback_behavior() -> Result<(), ClipColorSpecError> {
    let mut reg = setup_registry()?;
    reg.set_group_color(7, ColorTokenId(3))?;
    reg.set_track_color(TrackId(20), Some(7), ColorTokenId(1), false)?;
    reg.register_clip(ClipId(201), TrackId(20), false)?;
    reg.set_clip_group_inherit(ClipId(201), 7)?;

    let grouped = reg.resolve_clip_color(ClipId(201), ThemeVariant::Light)?;
    assert_eq!(grouped.origin, ColorResolutionOrigin::GroupInherited);
    assert_eq!(grouped.resolved_token, Some(ColorTokenId(3)));

    reg.set_clip_group_inherit(ClipId(201), 99)?;
    let fallback = reg.resolve_clip_color(ClipId(201), ThemeVariant::Light)?;
    assert_eq!(fallback.origin, ColorResolutionOrigin::FallbackDefault);
    assert_eq!(fallback.resolved_token, Some(ColorTokenId(1)));
    Ok(())
}

#[test]
fn reset_clip_to_inherit_clears_override_tag() -> Result<(), ClipColorSpecError> {
    let mut reg = setup_registry()?;
    reg.set_track_color(TrackId(30), None, ColorTokenId(2), false)?;
    reg.register_clip(ClipId(301), TrackId(30), false)?;
    reg.set_clip_manual_override(ClipId(301), ColorTokenId(3), "临时高亮".to_string())?;
    let before = reg.audit_report(ThemeVariant::Dark)?;
    assert!(before.override_tags.contains("临时高亮"));

    reg.reset_clip_to_inherit(ClipId(301))?;
    let resolved = reg.resolve_clip_color(ClipId(301), ThemeVariant::Dark)?;
    assert_eq!(resolved.origin, ColorResolutionOrigin::TrackInherited);
    let after = reg.audit_report(ThemeVariant::Dark)?;
    assert!(after.override_tags.is_empty());
    Ok(())
}

#[test]
fn contrast_lift_adjusts_low_contrast_swatch() -> Result<(), ClipColorSpecError> {
    let mut reg = setup_registry()?;
    reg.set_track_color(TrackId(40), None, ColorTokenId(4), false)?;
    reg.register_clip(ClipId(401), TrackId(40), false)?;

    let resolved = reg.resolve_clip_color(ClipId(401), ThemeVariant::Dark)?;
    assert!(resolved.contrast_adjusted);
    assert!(resolved.contrast_ratio >= 3.0);
    assert_eq!(
        resolved.rgb.preferred_text_color(),
        RgbColor::new(255, 255, 255)
    );
    assert_eq!(
        RgbColor::new(240, 240, 240).preferred_text_color(),
        RgbColor::new(16, 16, 16)
    );
    Ok(())
}

#[test]
fn locked_track_and_clip_reject_mutations() -> Result<(), ClipColorSpecError> {
    let mut reg = setup_registry()?;
    reg.set_track_color(TrackId(50), None, ColorTokenId(2), true)?;
    let track_err = reg
        .set_track_color(TrackId(50), None, ColorTokenId(3), true)
        .err();
    assert_eq!(
        track_err,
        Some(ClipColorSpecError::TrackLocked(TrackId(50)))
    );

    reg.register_clip(ClipId(501), TrackId(50), true)?;
    let clip_err = reg
        .set_clip_manual_override(ClipId(501), ColorTokenId(3), "不可改".to_string())
        .err();
    assert_eq!(clip_err, Some(ClipColorSpecError::ClipLocked(ClipId(501))));
    Ok(())
}

#[test]
fn export_bundle_mapping_and_duplicate_target_rejection() -> Result<(), ClipColorSpecError> {
    let mut reg = setup_registry()?;
    reg.set_track_color(TrackId(60), None, ColorTokenId(2), false)?;
    reg.register_clip(ClipId(601), TrackId(60), false)?;
    reg.register_clip(ClipId(602), TrackId(60), false)?;
    reg.set_clip_custom_rgb(
        ClipId(602),
        RgbColor::new(20, 200, 140),
        "自定义".to_string(),
    )?;

    let mut overrides = BTreeMap::new();
    overrides.insert(ColorTokenId(2), "track.vocal.lead".to_string());
    let bundle = reg.build_export_bundle(
        ThemeVariant::WarmAnalog,
        PaletteExportFormat::CssVariables,
        &overrides,
    )?;
    assert_eq!(bundle.mappings.len(), 4);
    assert_eq!(
        bundle
            .clip_target_keys
            .get(&ClipId(601))
            .map(String::as_str),
        Some("track.vocal.lead")
    );
    assert_eq!(
        bundle
            .clip_target_keys
            .get(&ClipId(602))
            .map(String::as_str),
        Some("#14C88C")
    );
    let bundle_again = reg.build_export_bundle(
        ThemeVariant::WarmAnalog,
        PaletteExportFormat::CssVariables,
        &overrides,
    )?;
    assert_eq!(bundle.fingerprint, bundle_again.fingerprint);

    let mut dup = BTreeMap::new();
    dup.insert(ColorTokenId(2), "slate.neutral".to_string());
    let dup_err = reg
        .build_export_bundle(ThemeVariant::Dark, PaletteExportFormat::Json, &dup)
        .err();
    assert_eq!(
        dup_err,
        Some(ClipColorSpecError::DuplicateExportTargetKey(
            "slate.neutral".to_string()
        ))
    );
    Ok(())
}

#[test]
fn error_messages_are_simplified_chinese_and_audit_deterministic() -> Result<(), ClipColorSpecError>
{
    let bad_threshold = ClipColorRegistry::new(ColorTokenId(1), f64::NAN).err();
    assert_eq!(
        bad_threshold,
        Some(ClipColorSpecError::InvalidContrastThreshold)
    );
    let msg = ClipColorSpecError::InvalidContrastThreshold.to_string();
    assert!(msg.contains("对比度阈值"));

    let mut reg = setup_registry()?;
    reg.set_track_color(TrackId(70), None, ColorTokenId(3), false)?;
    reg.register_clip(ClipId(701), TrackId(70), false)?;
    let a1 = reg.audit_report(ThemeVariant::HighContrast)?;
    let a2 = reg.audit_report(ThemeVariant::HighContrast)?;
    assert_eq!(a1.fingerprint, a2.fingerprint);
    assert_eq!(a1.clip_count, 1);
    assert_eq!(a1.swatch_count, 4);
    Ok(())
}
