use super::{
    CompatibilityStatus, ContrastGrade, FallbackMissReason, GlyphBounds, GlyphId, GlyphRole,
    IconContrastPolicy, IconGlyphEntry, IconPackManifest, InstrumentFamily, PackId, PackSource,
    PackVersion, RegistryError, RgbColor, RgbaColor, ThemeIconPalette, TrackIconQuery,
    TrackIconRegistry, VersionRange, audit_theme_contrast, sha256_hex,
    suggest_accessible_foreground,
};
use std::collections::{BTreeMap, BTreeSet};

fn make_glyph(id: &str, family: InstrumentFamily, sizes: &[u16], scalable: bool) -> IconGlyphEntry {
    let gid = match GlyphId::new(id) {
        Ok(v) => v,
        Err(_) => std::process::abort(),
    };
    let optical_sizes_px: BTreeSet<u16> = sizes.iter().copied().collect();
    let mut tags = BTreeSet::new();
    tags.insert("custom".to_owned());
    match IconGlyphEntry::new(
        gid,
        family,
        family.display_name_zh(),
        GlyphBounds::square(24),
        optical_sizes_px,
        scalable,
        GlyphRole::TrackIcon,
        true,
        "M0,0 L24,0 L24,24 L0,24 Z",
        tags,
    ) {
        Ok(v) => v,
        Err(_) => std::process::abort(),
    }
}

fn make_custom_pack(
    id: &str,
    version: PackVersion,
    schema_version: u16,
    host_range: VersionRange,
    priority: i32,
) -> IconPackManifest {
    let pid = match PackId::new(id) {
        Ok(v) => v,
        Err(_) => std::process::abort(),
    };
    IconPackManifest {
        id: pid,
        display_name: "自定义测试图标包".to_owned(),
        author: "测试作者".to_owned(),
        version,
        schema_version,
        host_range,
        source: PackSource::UserLocal,
        priority,
        enabled: true,
        glyphs: BTreeMap::new(),
        aliases: BTreeMap::new(),
        key_id: "user-key-1".to_owned(),
        signature_hex: String::new(),
    }
}

#[test]
fn built_in_registry_covers_all_families_and_verifies_signature() {
    let registry = TrackIconRegistry::with_built_in_defaults();
    assert!(registry.is_ok());
    let Ok(registry) = registry else {
        return;
    };

    let builtin_id = PackId::new("unbound.builtin.track-icons");
    assert!(builtin_id.is_ok());
    let Ok(builtin_id) = builtin_id else {
        return;
    };

    let pack = registry.pack(&builtin_id);
    assert!(pack.is_some());
    let Some(pack) = pack else {
        return;
    };

    let audit = pack.audit_manifest(
        registry.host_version(),
        registry.host_schema(),
        Some(b"unbound-daw-builtin-track-icons-key-v1"),
    );
    assert!(audit.is_healthy());
    assert!(audit.signature_verified);
    assert_eq!(audit.glyph_count, InstrumentFamily::all_built_in().len());

    for family in InstrumentFamily::all_built_in() {
        let query = TrackIconQuery::by_family(family, 24);
        let res = registry.resolve(&query);
        assert!(res.is_ok());
        if let Ok(res) = res {
            assert_eq!(res.matched_family, family);
            assert!(!res.used_fallback);
            assert!(!res.used_ultimate_fallback);
        }
    }

    let remove_err = registry.clone().unregister_pack(&builtin_id);
    assert!(matches!(
        remove_err,
        Err(RegistryError::CannotRemoveBuiltInPack { .. })
    ));
}

#[test]
fn custom_pack_version_compatibility_matrix() {
    let host = PackVersion::new(2, 4, 0);
    let schema = 2u16;

    let compatible = make_custom_pack(
        "user.ok",
        PackVersion::new(1, 2, 0),
        schema,
        VersionRange::new(PackVersion::new(2, 0, 0), Some(PackVersion::new(3, 0, 0))),
        300,
    );
    assert_eq!(
        compatible.check_compatibility(host, schema),
        CompatibilityStatus::Compatible
    );

    let preview = make_custom_pack(
        "user.preview",
        PackVersion::new(0, 9, 1),
        schema,
        VersionRange::new(PackVersion::new(2, 0, 0), Some(PackVersion::new(3, 0, 0))),
        300,
    );
    assert!(matches!(
        preview.check_compatibility(host, schema),
        CompatibilityStatus::CompatibleWithWarning { .. }
    ));

    let too_old = make_custom_pack(
        "user.too-old",
        PackVersion::new(1, 0, 0),
        schema,
        VersionRange::new(PackVersion::new(2, 6, 0), Some(PackVersion::new(3, 0, 0))),
        300,
    );
    assert!(matches!(
        too_old.check_compatibility(host, schema),
        CompatibilityStatus::HostTooOld { .. }
    ));

    let too_new = make_custom_pack(
        "user.too-new",
        PackVersion::new(1, 0, 0),
        schema,
        VersionRange::new(PackVersion::new(2, 0, 0), Some(PackVersion::new(2, 3, 0))),
        300,
    );
    assert!(matches!(
        too_new.check_compatibility(host, schema),
        CompatibilityStatus::HostTooNew { .. }
    ));

    let bad_major = make_custom_pack(
        "user.bad-major",
        PackVersion::new(1, 0, 0),
        schema,
        VersionRange::new(PackVersion::new(1, 0, 0), Some(PackVersion::new(3, 0, 0))),
        300,
    );
    assert!(matches!(
        bad_major.check_compatibility(host, schema),
        CompatibilityStatus::IncompatibleMajor { .. }
    ));

    let bad_schema = make_custom_pack(
        "user.bad-schema",
        PackVersion::new(1, 0, 0),
        schema + 1,
        VersionRange::new(PackVersion::new(2, 0, 0), Some(PackVersion::new(3, 0, 0))),
        300,
    );
    assert!(matches!(
        bad_schema.check_compatibility(host, schema),
        CompatibilityStatus::SchemaMismatch { .. }
    ));

    let Ok(mut registry) = TrackIconRegistry::with_built_in_defaults() else {
        return;
    };
    let err = registry.register_pack(bad_schema);
    assert!(matches!(
        err,
        Err(RegistryError::IncompatiblePackVersion { .. })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("版本不兼容"));
    }
}

#[test]
fn missing_glyph_fallback_chain_and_priority_override() {
    let Ok(mut registry) = TrackIconRegistry::with_built_in_defaults() else {
        return;
    };

    let mut custom = make_custom_pack(
        "user.studio.pack",
        PackVersion::new(1, 0, 0),
        2,
        VersionRange::new(PackVersion::new(2, 0, 0), Some(PackVersion::new(3, 0, 0))),
        300,
    );
    let violin_glyph = make_glyph(
        "track.strings.violin",
        InstrumentFamily::Violin,
        &[24],
        false,
    );
    custom.glyphs.insert(violin_glyph.id.clone(), violin_glyph);
    assert!(registry.register_pack(custom).is_ok());

    let mut q_exact = TrackIconQuery::by_family(InstrumentFamily::Violin, 24);
    q_exact.require_exact_optical_size = true;
    let res = registry.resolve(&q_exact);
    assert!(res.is_ok());
    if let Ok(res) = res {
        assert_eq!(res.matched_pack_id.as_str(), "user.studio.pack");
        assert!(!res.used_fallback);
    }

    let mut q_size_miss = TrackIconQuery::by_family(InstrumentFamily::Violin, 32);
    q_size_miss.require_exact_optical_size = true;
    let res_miss = registry.resolve(&q_size_miss);
    assert!(res_miss.is_ok());
    if let Ok(res_miss) = res_miss {
        assert_eq!(
            res_miss.matched_pack_id.as_str(),
            "unbound.builtin.track-icons"
        );
        assert!(
            res_miss
                .trace
                .iter()
                .any(|s| s.miss_reason == Some(FallbackMissReason::OpticalSizeMissing))
        );
    }

    let Ok(missing_id) = GlyphId::new("track.strings.erhu") else {
        return;
    };
    let q_fallback = TrackIconQuery::by_glyph(missing_id, InstrumentFamily::Violin, 24);
    let res_fb = registry.resolve(&q_fallback);
    assert!(res_fb.is_ok());
    if let Ok(res_fb) = res_fb {
        assert!(res_fb.used_fallback);
        assert_eq!(res_fb.matched_family, InstrumentFamily::Violin);
        assert_eq!(res_fb.matched_pack_id.as_str(), "user.studio.pack");
    }

    let Ok(legacy_id) = GlyphId::new("track.legacy.drumkit") else {
        return;
    };
    let q_legacy = TrackIconQuery::by_glyph(legacy_id, InstrumentFamily::Drums, 24);
    let res_legacy = registry.resolve(&q_legacy);
    assert!(res_legacy.is_ok());
    if let Ok(res_legacy) = res_legacy {
        assert!(res_legacy.used_fallback);
        assert_eq!(res_legacy.matched_family, InstrumentFamily::Drums);
    }
}

#[test]
fn alias_cycle_is_detected_and_safely_falls_back() {
    let Ok(mut registry) = TrackIconRegistry::with_built_in_defaults() else {
        return;
    };
    let mut cycle_pack = make_custom_pack(
        "user.cycle.pack",
        PackVersion::new(1, 0, 0),
        2,
        VersionRange::new(PackVersion::new(2, 0, 0), Some(PackVersion::new(3, 0, 0))),
        500,
    );
    let Ok(a) = GlyphId::new("track.alias.a") else {
        return;
    };
    let Ok(b) = GlyphId::new("track.alias.b") else {
        return;
    };
    cycle_pack.aliases.insert(a.clone(), b.clone());
    cycle_pack.aliases.insert(b, a.clone());
    assert!(registry.register_pack(cycle_pack).is_ok());

    let query = TrackIconQuery::by_glyph(a, InstrumentFamily::Piano, 24);
    let res = registry.resolve(&query);
    assert!(res.is_ok());
    if let Ok(res) = res {
        assert!(res.used_fallback);
        assert_eq!(res.matched_family, InstrumentFamily::Piano);
        assert!(
            res.trace
                .iter()
                .any(|s| s.miss_reason == Some(FallbackMissReason::AliasCycle))
        );
    }
}

#[test]
fn theme_contrast_audit_and_remediation() {
    let black = RgbColor::new(0, 0, 0);
    let white = RgbColor::new(255, 255, 255);
    let bw_ratio = black.contrast_ratio_against(white);
    assert!((bw_ratio - 21.0).abs() < 0.01);
    assert!((black.contrast_ratio_against(black) - 1.0).abs() < 0.001);

    let semi_white = RgbaColor::new(255, 255, 255, 128);
    let blended = semi_white.composite_over(black);
    assert!(blended.r > 120 && blended.r < 135);

    let policy = IconContrastPolicy::standard_wcag();
    assert!(policy.validate().is_ok());
    assert_eq!(policy.classify(2.5), ContrastGrade::Fail);
    assert_eq!(policy.classify(3.2), ContrastGrade::AaLargeUi);
    assert_eq!(policy.classify(4.8), ContrastGrade::AaNormal);
    assert_eq!(policy.classify(8.0), ContrastGrade::AaaNormal);

    let families = InstrumentFamily::all_built_in();
    for theme in [
        ThemeIconPalette::dark_studio(),
        ThemeIconPalette::light_studio(),
        ThemeIconPalette::high_contrast_dark(),
    ] {
        let report = audit_theme_contrast(&theme, &families, &policy);
        assert!(report.is_ok());
        if let Ok(report) = report {
            assert!(
                report.all_passed(),
                "主题 {} 存在 {} 处对比度不合格，最低对比度 {:.2}",
                theme.display_name,
                report.failed_count,
                report.min_ratio
            );
        }
    }

    let low_fg = RgbColor::new(58, 60, 66);
    let dark_bg = RgbColor::new(30, 32, 38);
    assert!(low_fg.contrast_ratio_against(dark_bg) < 3.0);
    let fixed = suggest_accessible_foreground(low_fg, dark_bg, 4.5);
    assert!(fixed.contrast_ratio_against(dark_bg) >= 4.5);

    let bad_policy = IconContrastPolicy {
        min_ui_ratio: 5.0,
        min_micro_ratio: 4.0,
        min_aaa_ratio: 7.0,
    };
    let err = bad_policy.validate();
    assert!(matches!(
        err,
        Err(RegistryError::InvalidContrastThreshold { .. })
    ));
}

#[test]
fn sha256_vector_and_manifest_signature_tamper_detection() {
    let digest = sha256_hex(b"abc");
    assert_eq!(
        digest,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );

    let mut pack = make_custom_pack(
        "user.signed.pack",
        PackVersion::new(1, 0, 0),
        2,
        VersionRange::new(PackVersion::new(2, 0, 0), Some(PackVersion::new(3, 0, 0))),
        300,
    );
    let key = b"super-secret-studio-signing-key";
    let g = make_glyph("track.keys.piano", InstrumentFamily::Piano, &[16, 24], true);
    pack.glyphs.insert(g.id.clone(), g);

    let sig = pack.sign_with_key(key);
    assert!(sig.is_ok());
    assert!(pack.verify_signature(key).is_ok());

    let wrong_key_err = pack.verify_signature(b"wrong-key");
    assert!(matches!(
        wrong_key_err,
        Err(RegistryError::SignatureMismatch { .. })
    ));

    pack.version = PackVersion::new(1, 0, 1);
    let tamper_err = pack.verify_signature(key);
    assert!(matches!(
        tamper_err,
        Err(RegistryError::SignatureMismatch { .. })
    ));

    pack.signature_hex = "abcd".to_owned();
    assert!(matches!(
        pack.verify_signature(key),
        Err(RegistryError::InvalidSignatureLength { .. })
    ));

    let mut bad_hex = pack.clone();
    bad_hex.signature_hex = "z".repeat(64);
    assert!(matches!(
        bad_hex.verify_signature(key),
        Err(RegistryError::InvalidSignatureHex { .. })
    ));

    assert!(matches!(
        pack.sign_with_key(b""),
        Err(RegistryError::EmptySigningKey { .. })
    ));
}

#[test]
fn identifier_and_glyph_validation_errors_are_simplified_chinese() {
    let e1 = PackId::new("");
    assert!(matches!(e1, Err(RegistryError::EmptyIdentifier { .. })));
    if let Err(err) = e1 {
        assert!(err.to_string().contains("不能为空"));
    }

    let e2 = GlyphId::new("track/bad icon");
    assert!(matches!(
        e2,
        Err(RegistryError::InvalidIdentifierChar { .. })
    ));
    if let Err(err) = e2 {
        assert!(err.to_string().contains("非法字符"));
    }

    let Ok(gid) = GlyphId::new("track.test.bounds") else {
        return;
    };
    let e3 = IconGlyphEntry::new(
        gid.clone(),
        InstrumentFamily::Audio,
        "测试",
        GlyphBounds {
            width: 0,
            height: 24,
            baseline_y: 24,
        },
        BTreeSet::new(),
        true,
        GlyphRole::TrackIcon,
        true,
        "M0,0 L1,1",
        BTreeSet::new(),
    );
    assert!(matches!(e3, Err(RegistryError::InvalidGlyphBounds { .. })));

    let e4 = IconGlyphEntry::new(
        gid,
        InstrumentFamily::Audio,
        "测试",
        GlyphBounds::square(24),
        BTreeSet::new(),
        true,
        GlyphRole::TrackIcon,
        true,
        "   ",
        BTreeSet::new(),
    );
    assert!(matches!(e4, Err(RegistryError::EmptyVectorPayload { .. })));
}
