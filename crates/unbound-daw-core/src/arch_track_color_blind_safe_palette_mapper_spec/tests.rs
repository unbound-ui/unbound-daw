use super::{
    ColorBlindSafePalette, ColorVisionDeficiency, MappingPolicy, PaletteEntry, PaletteError,
    PaletteMapper, PalettePreset, PatternHint, Rgb8, TrackCategory, TrackDescriptor,
    simulated_delta_e,
};
use std::collections::BTreeSet;

#[test]
fn hex_roundtrip_and_invalid_rejected() -> Result<(), PaletteError> {
    let c = Rgb8::from_hex("#e69f00")?;
    assert_eq!(c, Rgb8::new(230, 159, 0));
    assert_eq!(c.to_hex(), "#E69F00");

    let bare = Rgb8::from_hex("0072B2")?;
    assert_eq!(bare, Rgb8::new(0, 114, 178));

    assert!(matches!(
        Rgb8::from_hex("#12345"),
        Err(PaletteError::InvalidHexFormat { .. })
    ));
    assert!(matches!(
        Rgb8::from_hex("#ZZZZZZ"),
        Err(PaletteError::InvalidHexFormat { .. })
    ));
    Ok(())
}

#[test]
fn wcag_contrast_and_luminance_extremes() {
    let white = Rgb8::new(255, 255, 255);
    let black = Rgb8::new(0, 0, 0);
    let ratio = white.contrast_ratio(black);
    assert!((ratio - 21.0).abs() < 1e-6);
    assert!((white.relative_luminance() - 1.0).abs() < 1e-6);
    assert!(black.relative_luminance() < 1e-6);
    assert!((white.contrast_ratio(white) - 1.0).abs() < 1e-6);
}

#[test]
fn cvd_simulation_reduces_red_green_distance() {
    let pure_red = Rgb8::new(220, 40, 40);
    let pure_green = Rgb8::new(40, 180, 60);
    let normal_de = simulated_delta_e(pure_red, pure_green, ColorVisionDeficiency::Normal);
    let deut_de = simulated_delta_e(pure_red, pure_green, ColorVisionDeficiency::Deuteranopia);
    let prot_de = simulated_delta_e(pure_red, pure_green, ColorVisionDeficiency::Protanopia);

    assert!(normal_de > 40.0);
    assert!(deut_de < normal_de);
    assert!(prot_de < normal_de);

    let achroma = pure_red.simulate_cvd(ColorVisionDeficiency::Achromatopsia);
    assert_eq!(achroma.r, achroma.g);
    assert_eq!(achroma.g, achroma.b);
}

#[test]
fn mapper_assigns_distinct_colors_and_audits_dark_theme() -> Result<(), PaletteError> {
    let palette = ColorBlindSafePalette::from_preset(PalettePreset::OkabeIto);
    let bg = Rgb8::new(24, 24, 28);
    let mut policy = MappingPolicy::studio_default(bg);
    policy.min_delta_e = 6.0;
    policy.min_contrast_against_bg = 3.0;

    let tracks = vec![
        TrackDescriptor::new(
            "t1",
            "主唱",
            TrackCategory::Vocal,
            Rgb8::new(220, 20, 20),
            None,
        ),
        TrackDescriptor::new(
            "t2",
            "鼓组",
            TrackCategory::Drum,
            Rgb8::new(20, 180, 20),
            None,
        ),
        TrackDescriptor::new(
            "t3",
            "贝斯",
            TrackCategory::Bass,
            Rgb8::new(20, 60, 220),
            None,
        ),
        TrackDescriptor::new(
            "t4",
            "吉他",
            TrackCategory::Guitar,
            Rgb8::new(200, 180, 0),
            None,
        ),
    ];

    let assignments = PaletteMapper::map_tracks(&palette, &tracks, &policy)?;
    assert_eq!(assignments.len(), 4);

    let mut chosen_ids = BTreeSet::new();
    for a in &assignments {
        assert!(chosen_ids.insert(a.palette_entry_id.clone()));
        assert!(a.bg_contrast >= policy.min_contrast_against_bg);
    }

    let report = PaletteMapper::audit_assignments(&assignments, &policy)?;
    assert_eq!(report.total_tracks, 4);
    assert_eq!(
        report.total_pairs_checked,
        6 * policy.target_deficiencies.len()
    );
    assert!(report.passed);
    assert!(report.score_bps >= 9000);
    assert!(report.verify_fingerprint(report.fingerprint).is_ok());

    let summary = report.render_summary_zh();
    assert!(summary.contains("通过"));
    assert!(summary.contains("轨道数：4"));
    Ok(())
}

#[test]
fn reuse_triggers_pattern_fallback_when_tracks_exceed_palette() -> Result<(), PaletteError> {
    let palette = ColorBlindSafePalette::from_preset(PalettePreset::TolBright);
    let bg = Rgb8::new(20, 20, 24);
    let mut policy = MappingPolicy::studio_default(bg);
    policy.allow_color_reuse = true;
    policy.allow_pattern_fallback = true;
    policy.min_delta_e = 5.0;

    let mut tracks = Vec::new();
    for i in 0..10 {
        tracks.push(TrackDescriptor::new(
            &format!("trk-{:02}", i),
            &format!("轨道 {}", i),
            TrackCategory::Synth,
            Rgb8::new(100, 100, 100),
            None,
        ));
    }

    let assignments = PaletteMapper::map_tracks(&palette, &tracks, &policy)?;
    assert_eq!(assignments.len(), 10);
    let fallback_count = assignments
        .iter()
        .filter(|a| a.used_pattern_fallback)
        .count();
    assert!(fallback_count >= 3);

    policy.allow_color_reuse = false;
    let err = PaletteMapper::map_tracks(&palette, &tracks, &policy);
    assert!(matches!(
        err,
        Err(PaletteError::InsufficientPaletteCapacity {
            required: 10,
            available: 7
        })
    ));
    Ok(())
}

#[test]
fn policy_and_palette_validation_errors_in_chinese() -> Result<(), PaletteError> {
    let empty_res = ColorBlindSafePalette::new("空", Vec::new());
    assert!(matches!(empty_res, Err(PaletteError::EmptyPalette)));
    if let Err(e) = empty_res {
        assert!(e.to_string().contains("调色板不能为空"));
    }

    let entry_a = PaletteEntry::new(
        "c1",
        "颜色一",
        Rgb8::new(230, 159, 0),
        PatternHint::Solid,
        BTreeSet::new(),
    )?;
    let entry_b = PaletteEntry::new(
        "c1",
        "颜色二",
        Rgb8::new(0, 114, 178),
        PatternHint::Dotted,
        BTreeSet::new(),
    )?;
    let dup = ColorBlindSafePalette::new("重复测试", vec![entry_a, entry_b]);
    assert!(matches!(dup, Err(PaletteError::DuplicateEntryId { .. })));

    let mut bad_policy = MappingPolicy::studio_default(Rgb8::new(20, 20, 20));
    bad_policy.min_delta_e = f64::NAN;
    assert!(matches!(
        bad_policy.validate(),
        Err(PaletteError::NonFiniteNumeric { .. })
    ));

    bad_policy.min_delta_e = 10.0;
    bad_policy.min_contrast_against_bg = 25.0;
    assert!(matches!(
        bad_policy.validate(),
        Err(PaletteError::InvalidContrastTarget { .. })
    ));
    Ok(())
}

#[test]
fn audit_palette_detects_identical_colors_and_low_contrast() -> Result<(), PaletteError> {
    let e1 = PaletteEntry::new(
        "a",
        "暗灰甲",
        Rgb8::new(40, 40, 44),
        PatternHint::Solid,
        BTreeSet::new(),
    )?;
    let e2 = PaletteEntry::new(
        "b",
        "暗灰乙",
        Rgb8::new(40, 40, 44),
        PatternHint::Solid,
        BTreeSet::new(),
    )?;
    let palette = ColorBlindSafePalette::new("不良调色板", vec![e1, e2])?;
    let policy = MappingPolicy::studio_default(Rgb8::new(36, 36, 40));

    let report = PaletteMapper::audit_palette(&palette, &policy)?;
    assert!(!report.passed);
    assert!(!report.pairwise_conflicts.is_empty());
    assert_eq!(report.contrast_violations.len(), 2);
    assert!(report.min_delta_e_overall < 0.01);
    assert!(report.render_summary_zh().contains("未通过"));
    assert!(matches!(
        report.verify_fingerprint(report.fingerprint.wrapping_add(1)),
        Err(PaletteError::ChecksumMismatch { .. })
    ));
    Ok(())
}

#[test]
fn preset_fingerprints_are_deterministic_and_distinct() {
    let oi_1 = ColorBlindSafePalette::from_preset(PalettePreset::OkabeIto).fingerprint();
    let oi_2 = ColorBlindSafePalette::from_preset(PalettePreset::OkabeIto).fingerprint();
    let tb = ColorBlindSafePalette::from_preset(PalettePreset::TolBright).fingerprint();
    let tm = ColorBlindSafePalette::from_preset(PalettePreset::TolMuted).fingerprint();
    let hc = ColorBlindSafePalette::from_preset(PalettePreset::HighContrastStudio).fingerprint();

    assert_eq!(oi_1, oi_2);
    assert_ne!(oi_1, tb);
    assert_ne!(tb, tm);
    assert_ne!(tm, hc);
}
