use super::{
    CoverageRequirement, DEFAULT_MIN_AUDIO_PEAK_DBFS, EvidenceArtifact, EvidenceKind,
    EvidenceMediaFormat, FindingSeverity, HIDPI_VIEWPORT_1280X800, MP4_HARD_MAX_BYTES,
    MP4_MAX_DURATION_MS, ManifestErrorCode, ManifestPolicy, NARROW_VIEWPORT_1024X720,
    STANDARD_VIEWPORT_1600X900, ThemeVariant, ViewportSpec, WEBP_HARD_MAX_BYTES,
    WEBP_TARGET_MAX_BYTES, compute_manifest_digest_hex, detect_media_format_from_bytes,
    detect_mp4_faststart, is_valid_sha256_hex, validate_artifact, validate_visual_manifest,
};

fn sample_sha256() -> String {
    "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".to_owned()
}

fn sample_webp(
    surface: &str,
    scenario: &str,
    vp: ViewportSpec,
    theme: ThemeVariant,
) -> EvidenceArtifact {
    EvidenceArtifact {
        surface_id: surface.to_owned(),
        scenario_id: scenario.to_owned(),
        kind: EvidenceKind::StaticState,
        format: EvidenceMediaFormat::Webp,
        file_size_bytes: 180 * 1024,
        duration_ms: None,
        has_faststart: false,
        has_audio_track: false,
        requires_audio: false,
        audio_peak_dbfs: None,
        ui_trigger: None,
        sha256_hex: sample_sha256(),
        viewport: vp,
        theme,
    }
}

fn sample_mp4(
    surface: &str,
    scenario: &str,
    vp: ViewportSpec,
    theme: ThemeVariant,
) -> EvidenceArtifact {
    EvidenceArtifact {
        surface_id: surface.to_owned(),
        scenario_id: scenario.to_owned(),
        kind: EvidenceKind::MotionFlow,
        format: EvidenceMediaFormat::Mp4,
        file_size_bytes: 1200 * 1024,
        duration_ms: Some(12_000),
        has_faststart: true,
        has_audio_track: true,
        requires_audio: true,
        audio_peak_dbfs: Some(-18.5),
        ui_trigger: Some("daw.transport.play".to_owned()),
        sha256_hex: sample_sha256(),
        viewport: vp,
        theme,
    }
}

fn has_code(findings: &[super::DiagnosticFinding], code: ManifestErrorCode) -> bool {
    findings.iter().any(|f| f.code == code)
}

#[test]
fn valid_full_matrix_passes_without_errors() {
    let policy = ManifestPolicy::default();
    let reqs = vec![
        CoverageRequirement {
            surface_id: "m8-release".to_owned(),
            scenario_id: "mixer_fft".to_owned(),
            kind: EvidenceKind::StaticState,
            required_viewports: vec![HIDPI_VIEWPORT_1280X800, NARROW_VIEWPORT_1024X720],
            required_themes: vec![ThemeVariant::Dark, ThemeVariant::Light],
        },
        CoverageRequirement {
            surface_id: "m8-release".to_owned(),
            scenario_id: "transport_flow".to_owned(),
            kind: EvidenceKind::MotionFlow,
            required_viewports: vec![STANDARD_VIEWPORT_1600X900],
            required_themes: vec![ThemeVariant::Dark, ThemeVariant::Light],
        },
    ];
    let artifacts = vec![
        sample_webp(
            "m8-release",
            "mixer_fft",
            HIDPI_VIEWPORT_1280X800,
            ThemeVariant::Dark,
        ),
        sample_webp(
            "m8-release",
            "mixer_fft",
            HIDPI_VIEWPORT_1280X800,
            ThemeVariant::Light,
        ),
        sample_webp(
            "m8-release",
            "mixer_fft",
            NARROW_VIEWPORT_1024X720,
            ThemeVariant::Dark,
        ),
        sample_webp(
            "m8-release",
            "mixer_fft",
            NARROW_VIEWPORT_1024X720,
            ThemeVariant::Light,
        ),
        sample_mp4(
            "m8-release",
            "transport_flow",
            STANDARD_VIEWPORT_1600X900,
            ThemeVariant::Dark,
        ),
        sample_mp4(
            "m8-release",
            "transport_flow",
            STANDARD_VIEWPORT_1600X900,
            ThemeVariant::Light,
        ),
    ];

    let report = validate_visual_manifest(&artifacts, &reqs, &policy);
    assert!(report.passed);
    assert_eq!(report.summary.total_artifacts, 6);
    assert_eq!(report.summary.webp_count, 4);
    assert_eq!(report.summary.mp4_count, 2);
    assert_eq!(report.summary.dark_count, 3);
    assert_eq!(report.summary.light_count, 3);
    assert_eq!(report.summary.required_cells, 6);
    assert_eq!(report.summary.covered_cells, 6);
    assert_eq!(report.summary.missing_cells, 0);
    assert_eq!(report.summary.error_count, 0);
    assert_eq!(report.summary.warning_count, 0);
    assert!(report.format_zh_report().contains("校验结果：通过"));
}

#[test]
fn webp_size_thresholds_emit_warning_and_error() {
    let policy = ManifestPolicy::default();
    let mut warn_item = sample_webp(
        "m8",
        "workspace",
        STANDARD_VIEWPORT_1600X900,
        ThemeVariant::Dark,
    );
    warn_item.file_size_bytes = WEBP_TARGET_MAX_BYTES;
    let warn_findings = validate_artifact(&warn_item, &policy);
    assert!(has_code(
        &warn_findings,
        ManifestErrorCode::SizeOverTargetWarning
    ));
    assert!(
        warn_findings
            .iter()
            .all(|f| f.severity == FindingSeverity::Warning)
    );

    let mut err_item = warn_item;
    err_item.file_size_bytes = WEBP_HARD_MAX_BYTES + 1;
    let err_findings = validate_artifact(&err_item, &policy);
    assert!(has_code(&err_findings, ManifestErrorCode::FileTooLarge));
}

#[test]
fn mp4_constraints_enforce_size_duration_faststart_and_audio() {
    let policy = ManifestPolicy::default();
    let mut bad = sample_mp4(
        "m8",
        "workflow",
        STANDARD_VIEWPORT_1600X900,
        ThemeVariant::Dark,
    );
    bad.file_size_bytes = MP4_HARD_MAX_BYTES + 10;
    bad.duration_ms = Some(MP4_MAX_DURATION_MS + 1);
    bad.has_faststart = false;
    bad.audio_peak_dbfs = Some(DEFAULT_MIN_AUDIO_PEAK_DBFS - 5.0);
    bad.ui_trigger = Some("   ".to_owned());

    let findings = validate_artifact(&bad, &policy);
    assert!(has_code(&findings, ManifestErrorCode::FileTooLarge));
    assert!(has_code(&findings, ManifestErrorCode::DurationExceeded));
    assert!(has_code(&findings, ManifestErrorCode::MissingFastStart));
    assert!(has_code(&findings, ManifestErrorCode::SilentAudioTrack));
    assert!(has_code(&findings, ManifestErrorCode::MissingUiTrigger));

    bad.has_audio_track = false;
    let missing_audio_findings = validate_artifact(&bad, &policy);
    assert!(has_code(
        &missing_audio_findings,
        ManifestErrorCode::MissingAudioTrack
    ));
}

#[test]
fn rejects_disallowed_media_formats() {
    let policy = ManifestPolicy::default();
    let mut png = sample_webp("m8", "s1", STANDARD_VIEWPORT_1600X900, ThemeVariant::Dark);
    png.format = EvidenceMediaFormat::parse_extension(".PNG");
    assert_eq!(png.format, EvidenceMediaFormat::Png);
    assert!(has_code(
        &validate_artifact(&png, &policy),
        ManifestErrorCode::UnsupportedFormat
    ));

    let mut webm = sample_mp4("m8", "f1", STANDARD_VIEWPORT_1600X900, ThemeVariant::Light);
    webm.format = EvidenceMediaFormat::parse_extension("webm");
    assert!(has_code(
        &validate_artifact(&webm, &policy),
        ManifestErrorCode::UnsupportedFormat
    ));

    let mut gif = sample_mp4("m8", "f2", STANDARD_VIEWPORT_1600X900, ThemeVariant::Light);
    gif.format = EvidenceMediaFormat::parse_extension("gif");
    assert!(has_code(
        &validate_artifact(&gif, &policy),
        ManifestErrorCode::UnsupportedFormat
    ));
}

#[test]
fn reports_missing_matrix_cells_and_duplicates() {
    let policy = ManifestPolicy::default();
    let reqs = vec![CoverageRequirement {
        surface_id: "m8".to_owned(),
        scenario_id: "prefs".to_owned(),
        kind: EvidenceKind::StaticState,
        required_viewports: vec![STANDARD_VIEWPORT_1600X900],
        required_themes: vec![ThemeVariant::Dark, ThemeVariant::Light],
    }];
    let a = sample_webp(
        "m8",
        "prefs",
        STANDARD_VIEWPORT_1600X900,
        ThemeVariant::Dark,
    );
    let artifacts = vec![a.clone(), a];

    let report = validate_visual_manifest(&artifacts, &reqs, &policy);
    assert!(!report.passed);
    assert_eq!(report.summary.missing_cells, 1);
    assert!(has_code(
        &report.findings,
        ManifestErrorCode::DuplicateEvidenceKey
    ));
    assert!(has_code(
        &report.findings,
        ManifestErrorCode::MissingCoverageCell
    ));
    let rendered = report.format_zh_report();
    assert!(rendered.contains("未通过"));
    assert!(rendered.contains("缺失矩阵单元：m8/prefs"));
    assert!(rendered.contains("亮色主题"));
}

#[test]
fn digest_is_deterministic_across_input_order() {
    let a = sample_webp("m8", "a", STANDARD_VIEWPORT_1600X900, ThemeVariant::Dark);
    let b = sample_webp("m8", "b", HIDPI_VIEWPORT_1280X800, ThemeVariant::Light);
    let reqs = vec![CoverageRequirement {
        surface_id: "m8".to_owned(),
        scenario_id: "a".to_owned(),
        kind: EvidenceKind::StaticState,
        required_viewports: vec![STANDARD_VIEWPORT_1600X900],
        required_themes: vec![ThemeVariant::Dark],
    }];

    let d1 = compute_manifest_digest_hex(&[a.clone(), b.clone()], &reqs);
    let d2 = compute_manifest_digest_hex(&[b, a], &reqs);
    assert_eq!(d1, d2);
    assert_eq!(d1.len(), 16);
}

#[test]
fn byte_sniffers_and_faststart_detector_work() {
    let mut webp = [0u8; 16];
    webp[0..4].copy_from_slice(b"RIFF");
    webp[8..12].copy_from_slice(b"WEBP");
    assert_eq!(
        detect_media_format_from_bytes(&webp),
        EvidenceMediaFormat::Webp
    );

    let mut mp4 = [0u8; 16];
    mp4[4..8].copy_from_slice(b"ftyp");
    assert_eq!(
        detect_media_format_from_bytes(&mp4),
        EvidenceMediaFormat::Mp4
    );

    assert_eq!(
        detect_media_format_from_bytes(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]),
        EvidenceMediaFormat::Png
    );
    assert_eq!(
        detect_media_format_from_bytes(&[0xFF, 0xD8, 0xFF, 0xE0]),
        EvidenceMediaFormat::Jpeg
    );
    assert_eq!(
        detect_media_format_from_bytes(&[0x1A, 0x45, 0xDF, 0xA3]),
        EvidenceMediaFormat::Webm
    );
    assert_eq!(
        detect_media_format_from_bytes(b"GIF89a"),
        EvidenceMediaFormat::Gif
    );
    assert_eq!(
        detect_media_format_from_bytes(b"junk"),
        EvidenceMediaFormat::Other
    );

    let fast = [
        0, 0, 0, 16, b'f', b't', b'y', b'p', 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 8, b'm', b'o', b'o',
        b'v', 0, 0, 0, 8, b'm', b'd', b'a', b't',
    ];
    let slow = [
        0, 0, 0, 16, b'f', b't', b'y', b'p', 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 8, b'm', b'd', b'a',
        b't', 0, 0, 0, 8, b'm', b'o', b'o', b'v',
    ];
    assert!(detect_mp4_faststart(&fast));
    assert!(!detect_mp4_faststart(&slow));
    assert!(!detect_mp4_faststart(&[]));
}

#[test]
fn empty_manifest_and_invalid_fields_are_caught() {
    let policy = ManifestPolicy::default();
    let empty_report = validate_visual_manifest(&[], &[], &policy);
    assert!(!empty_report.passed);
    assert!(has_code(
        &empty_report.findings,
        ManifestErrorCode::EmptyManifest
    ));

    let mut invalid = sample_webp(
        "",
        "",
        ViewportSpec {
            width: 100,
            height: 100,
            scale_percent: 50,
        },
        ThemeVariant::Dark,
    );
    invalid.sha256_hex = "bad".to_owned();
    invalid.file_size_bytes = 0;
    let findings = validate_artifact(&invalid, &policy);
    assert!(has_code(&findings, ManifestErrorCode::EmptyField));
    assert!(has_code(&findings, ManifestErrorCode::InvalidViewport));
    assert!(has_code(&findings, ManifestErrorCode::InvalidSha256));
    assert!(!is_valid_sha256_hex("bad"));
    assert!(is_valid_sha256_hex(&sample_sha256()));
}
