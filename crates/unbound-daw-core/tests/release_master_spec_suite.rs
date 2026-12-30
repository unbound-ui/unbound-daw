use std::collections::{BTreeMap, BTreeSet};

#[path = "../src/release_master_spec/mod.rs"]
mod release_master_spec;

use release_master_spec::{
    FormatSpecRule, MasterDeliveryFormat, MasterManifestError, MasterManifestValidationReport,
    MasterQcFinding, MasterSignOffState, MasterTrackSpec, QcIssueSeverity,
    RELEASE_MASTER_MANIFEST_EXT_KEY, RELEASE_MASTER_SCHEMA_V1, ReleaseMasterManifest,
    can_transition_sign_off, compute_manifest_digest, decode_master_manifest,
    encode_master_manifest, format_spec_rule, sha256_hex, transition_sign_off_state, validate_isrc,
    validate_master_manifest, validate_relative_path, validate_sha256_hex, validate_upc_ean,
};

const ALL_STATES: [MasterSignOffState; 5] = [
    MasterSignOffState::Draft,
    MasterSignOffState::PendingQc,
    MasterSignOffState::ChangesRequired,
    MasterSignOffState::ApprovedForRelease,
    MasterSignOffState::Superseded,
];

fn make_track(id: &str, number: u16, format: MasterDeliveryFormat, path: &str) -> MasterTrackSpec {
    let (sample_rate_hz, bit_depth, channel_count, integrated_lufs, true_peak_dbtp) = match format {
        MasterDeliveryFormat::WavPcm24 => (48_000, 24, 2, -14.0, -1.2),
        MasterDeliveryFormat::WavFloat32 => (96_000, 32, 2, -18.0, -2.0),
        MasterDeliveryFormat::BwfBroadcast => (48_000, 24, 2, -23.0, -2.5),
        MasterDeliveryFormat::FlacLossless => (44_100, 24, 2, -14.0, -1.2),
        MasterDeliveryFormat::AdmBwfAtmos => (48_000, 24, 12, -18.0, -2.0),
        MasterDeliveryFormat::Mp3Cbr320 => (44_100, 0, 2, -14.0, -1.2),
        MasterDeliveryFormat::AacLc256 => (48_000, 0, 2, -14.0, -1.2),
    };
    MasterTrackSpec {
        track_id: id.to_string(),
        track_number: number,
        title: format!("边界曲目 {number}"),
        isrc: Some(format!("CN-A01-26-{number:05}")),
        format,
        sample_rate_hz,
        bit_depth,
        channel_count,
        duration_frames: 48_000,
        head_silence_ms: 100,
        tail_silence_ms: 1_000,
        integrated_lufs,
        true_peak_dbtp,
        lra_lu: 7.0,
        dc_offset_abs: 0.0005,
        clipped_samples: 0,
        sha256_hex: sha256_hex(id.as_bytes()),
        relative_path: path.to_string(),
    }
}

fn make_manifest() -> ReleaseMasterManifest {
    let mut target_formats = BTreeSet::new();
    target_formats.insert(MasterDeliveryFormat::WavPcm24);
    let mut metadata = BTreeMap::new();
    metadata.insert("engineer".to_string(), "母带组".to_string());
    ReleaseMasterManifest {
        schema_version: RELEASE_MASTER_SCHEMA_V1,
        release_id: "REL-BOUNDARY-001".to_string(),
        album_title: "边界验证专辑".to_string(),
        artist_name: "测试合奏团".to_string(),
        upc_ean: Some("4006381333931".to_string()),
        sign_off_state: MasterSignOffState::Draft,
        target_formats,
        tracks: vec![make_track(
            "trk-01",
            1,
            MasterDeliveryFormat::WavPcm24,
            "masters/wav/01.wav",
        )],
        metadata,
    }
}

#[test]
fn isrc_boundary_cases() {
    for valid in [
        "CN-A01-26-00000",
        "CN-A01-26-99999",
        "GB-28K-00-00001",
        "USRC17607839",
        "JP-9Z9-99-12345",
    ] {
        assert_eq!(validate_isrc(valid), Ok(()));
    }
    for invalid in [
        "",
        "CN-A01-26-0001",
        "CN-A01-26-000001",
        "cn-A01-26-00001",
        "C1-A01-26-00001",
        "CN-A_1-26-00001",
        "CN-A01-2A-00001",
        "CN-A01-26-0000A",
        "CN-A01-26-0000\u{4e2d}",
    ] {
        assert_eq!(
            validate_isrc(invalid),
            Err(MasterManifestError::InvalidIsrcFormat(invalid.to_string()))
        );
    }
}

#[test]
fn upc_ean_mod10_boundary_cases() {
    for valid in [
        "036000291452",
        "012345678905",
        "4006381333931",
        "000000000000",
    ] {
        assert_eq!(validate_upc_ean(valid), Ok(()));
    }
    for invalid in [
        "",
        "03600029145",
        "03600029145200",
        "036000291453",
        "4006381333930",
        "400638133393a",
    ] {
        assert_eq!(
            validate_upc_ean(invalid),
            Err(MasterManifestError::InvalidUpcEanFormat(
                invalid.to_string()
            ))
        );
    }
}

#[test]
fn sha256_and_relative_path_boundary_cases() {
    let empty_digest = sha256_hex(b"");
    assert_eq!(
        empty_digest,
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(validate_sha256_hex(&empty_digest), Ok(()));
    assert!(validate_sha256_hex(&empty_digest[..63]).is_err());
    assert!(validate_sha256_hex(&format!("{empty_digest}0")).is_err());
    assert!(validate_sha256_hex(&empty_digest.to_ascii_uppercase()).is_err());
    assert!(validate_sha256_hex(&"g".repeat(64)).is_err());

    for valid in ["01.wav", "a/b/c/track.v1.wav", "masters/2026/mix.flac"] {
        assert_eq!(validate_relative_path(valid), Ok(()));
    }
    let double_slash = format!("a{0}{0}b.wav", '/');
    for invalid in [
        "",
        "/abs.wav",
        "\\abs.wav",
        "a\\b.wav",
        "a\0b.wav",
        "C:/a.wav",
        double_slash.as_str(),
        "./a.wav",
        "a/./b.wav",
        "../a.wav",
        "a/../b.wav",
        "a/\nb.wav",
        "a/\tb.wav",
    ] {
        assert_eq!(
            validate_relative_path(invalid),
            Err(MasterManifestError::InvalidPathTraversal(
                invalid.to_string()
            ))
        );
    }
}

#[test]
fn format_spec_rules_are_internally_consistent() {
    assert_eq!(
        RELEASE_MASTER_MANIFEST_EXT_KEY,
        "release_master_manifest_v1"
    );
    assert!(MasterDeliveryFormat::from_code("WAV_PCM24").is_none());
    assert!(MasterDeliveryFormat::from_code("unknown").is_none());
    for fmt in MasterDeliveryFormat::ALL {
        let rule: FormatSpecRule = format_spec_rule(fmt);
        assert_eq!(rule.format, fmt);
        assert!(!rule.allowed_extensions.is_empty());
        assert!(!rule.allowed_sample_rates_hz.is_empty());
        assert!(!rule.allowed_bit_depths.is_empty());
        assert!(rule.min_channels >= 1);
        assert!(rule.min_channels <= rule.max_channels);
        assert!(rule.min_lufs < rule.max_lufs);
        assert!(rule.warn_true_peak_dbtp <= rule.max_true_peak_dbtp);
        assert!(rule.max_lra_lu > 0.0);
        assert!(rule.max_dc_offset_abs > 0.0);
        assert!(!fmt.label_zh().is_empty());
    }
    let atmos = format_spec_rule(MasterDeliveryFormat::AdmBwfAtmos);
    assert_eq!(atmos.min_channels, 10);
    assert_eq!(atmos.max_channels, 128);
}

#[test]
fn wav_pcm24_exact_inclusive_bounds_pass_cleanly() -> Result<(), MasterManifestError> {
    let mut manifest = make_manifest();
    let track = &mut manifest.tracks[0];
    track.sample_rate_hz = 44_100;
    track.channel_count = 1;
    track.duration_frames = 1;
    track.head_silence_ms = 50;
    track.tail_silence_ms = 10_000;
    track.integrated_lufs = -24.0;
    track.true_peak_dbtp = -1.0;
    track.lra_lu = 0.0;
    track.dc_offset_abs = 0.0;
    let low_report = validate_master_manifest(&manifest)?;
    assert!(low_report.passed);
    assert_eq!(low_report.blocker_count, 0);
    assert_eq!(low_report.warning_count, 0);

    let track = &mut manifest.tracks[0];
    track.sample_rate_hz = 192_000;
    track.channel_count = 2;
    track.integrated_lufs = -6.0;
    track.lra_lu = 20.0;
    track.dc_offset_abs = 0.005;
    let high_report = validate_master_manifest(&manifest)?;
    assert!(high_report.passed);
    assert_eq!(high_report.blocker_count, 0);
    assert_eq!(high_report.warning_count, 0);
    Ok(())
}

#[test]
fn true_peak_warning_and_blocker_thresholds() -> Result<(), MasterManifestError> {
    let mut manifest = make_manifest();
    manifest.tracks[0].true_peak_dbtp = -0.99;
    let warn_low = validate_master_manifest(&manifest)?;
    assert!(warn_low.passed);
    assert_eq!(warn_low.blocker_count, 0);
    assert!(warn_low.findings.iter().any(|f| f.code == "TRUE_PEAK_HIGH"));

    manifest.tracks[0].true_peak_dbtp = -0.1;
    let warn_edge = validate_master_manifest(&manifest)?;
    assert!(warn_edge.passed);
    assert_eq!(warn_edge.blocker_count, 0);
    assert!(
        warn_edge
            .findings
            .iter()
            .any(|f| f.code == "TRUE_PEAK_HIGH" && f.severity == QcIssueSeverity::Warning)
    );

    manifest.tracks[0].true_peak_dbtp = -0.09;
    let blocked = validate_master_manifest(&manifest)?;
    assert!(!blocked.passed);
    assert!(
        blocked
            .findings
            .iter()
            .any(|f| f.code == "TRUE_PEAK_EXCEEDED" && f.severity == QcIssueSeverity::Blocker)
    );
    Ok(())
}

#[test]
fn loudness_lra_dc_and_duration_boundary_violations() -> Result<(), MasterManifestError> {
    let mut manifest = make_manifest();
    let track = &mut manifest.tracks[0];
    track.duration_frames = 0;
    track.integrated_lufs = -24.1;
    track.lra_lu = -0.1;
    track.dc_offset_abs = -0.0001;
    let low_report = validate_master_manifest(&manifest)?;
    assert!(!low_report.passed);
    assert!(
        low_report
            .findings
            .iter()
            .any(|f| f.code == "DURATION_ZERO")
    );
    assert!(
        low_report
            .findings
            .iter()
            .any(|f| f.code == "LOUDNESS_OUT_OF_RANGE")
    );
    assert!(
        low_report
            .findings
            .iter()
            .any(|f| f.code == "LRA_OUT_OF_RANGE" && f.severity == QcIssueSeverity::Warning)
    );
    assert!(
        low_report
            .findings
            .iter()
            .any(|f| f.code == "DC_OFFSET_HIGH")
    );

    let track = &mut manifest.tracks[0];
    track.duration_frames = 1;
    track.integrated_lufs = -5.9;
    track.lra_lu = 20.1;
    track.dc_offset_abs = 0.0051;
    let high_report = validate_master_manifest(&manifest)?;
    assert!(!high_report.passed);
    assert!(
        high_report
            .findings
            .iter()
            .any(|f| f.code == "LOUDNESS_OUT_OF_RANGE")
    );
    assert!(
        high_report
            .findings
            .iter()
            .any(|f| f.code == "LRA_OUT_OF_RANGE")
    );
    assert!(
        high_report
            .findings
            .iter()
            .any(|f| f.code == "DC_OFFSET_HIGH")
    );
    Ok(())
}

#[test]
fn empty_collections_and_missing_metadata_severities() -> Result<(), MasterManifestError> {
    let mut manifest = make_manifest();
    manifest.album_title = "  ".to_string();
    manifest.artist_name = String::new();
    manifest.target_formats.clear();
    manifest.tracks.clear();
    let report = validate_master_manifest(&manifest)?;
    assert!(!report.passed);
    let codes: BTreeSet<&str> = report.findings.iter().map(|f| f.code.as_str()).collect();
    assert!(codes.contains("ALBUM_TITLE_EMPTY"));
    assert!(codes.contains("ARTIST_NAME_EMPTY"));
    assert!(codes.contains("NO_TARGET_FORMATS"));
    assert!(codes.contains("NO_TRACKS"));

    let mut info_only = make_manifest();
    info_only.tracks[0].isrc = None;
    let info_report = validate_master_manifest(&info_only)?;
    assert!(info_report.passed);
    assert_eq!(info_report.blocker_count, 0);
    assert_eq!(info_report.warning_count, 0);
    assert!(
        info_report
            .findings
            .iter()
            .any(|f: &MasterQcFinding| f.code == "ISRC_MISSING"
                && f.severity == QcIssueSeverity::Info)
    );
    for sev in [
        QcIssueSeverity::Info,
        QcIssueSeverity::Warning,
        QcIssueSeverity::Blocker,
    ] {
        assert!(!sev.label_zh().is_empty());
        assert!(!sev.label_zh().is_ascii());
    }
    Ok(())
}

#[test]
fn atmos_channel_boundaries_and_extension_matching() -> Result<(), MasterManifestError> {
    let mut manifest = make_manifest();
    manifest.target_formats.clear();
    manifest
        .target_formats
        .insert(MasterDeliveryFormat::AdmBwfAtmos);
    manifest.tracks = vec![make_track(
        "atmos-01",
        1,
        MasterDeliveryFormat::AdmBwfAtmos,
        "masters/atmos/01.BWF",
    )];

    for (ch, should_pass) in [(9, false), (10, true), (128, true), (129, false)] {
        manifest.tracks[0].channel_count = ch;
        let report = validate_master_manifest(&manifest)?;
        let has_ch_err = report
            .findings
            .iter()
            .any(|f| f.code == "CHANNEL_COUNT_INVALID");
        assert_eq!(!has_ch_err, should_pass);
    }

    manifest.tracks[0].channel_count = 12;
    manifest.tracks[0].relative_path = "masters/atmos/no_ext".to_string();
    let no_ext = validate_master_manifest(&manifest)?;
    assert!(
        no_ext
            .findings
            .iter()
            .any(|f| f.code == "FILE_EXTENSION_MISMATCH")
    );
    Ok(())
}

#[test]
fn isrc_uniqueness_is_scoped_per_format_and_normalized() -> Result<(), MasterManifestError> {
    let mut manifest = make_manifest();
    manifest
        .target_formats
        .insert(MasterDeliveryFormat::FlacLossless);
    let mut flac = make_track(
        "trk-flac",
        1,
        MasterDeliveryFormat::FlacLossless,
        "masters/flac/01.FLAC",
    );
    flac.isrc = Some("CNA012600001".to_string());
    manifest.tracks.push(flac);

    let cross_fmt = validate_master_manifest(&manifest)?;
    assert!(cross_fmt.passed);
    assert!(
        !cross_fmt
            .findings
            .iter()
            .any(|f| f.code == "DUPLICATE_ISRC_IN_FORMAT")
    );

    let mut dup_wav = make_track(
        "trk-wav-dup",
        2,
        MasterDeliveryFormat::WavPcm24,
        "masters/wav/02.wav",
    );
    dup_wav.isrc = Some("CNA012600001".to_string());
    manifest.tracks.push(dup_wav);

    let same_fmt = validate_master_manifest(&manifest)?;
    assert!(!same_fmt.passed);
    assert!(
        same_fmt
            .findings
            .iter()
            .any(|f| f.code == "DUPLICATE_ISRC_IN_FORMAT")
    );
    Ok(())
}

#[test]
fn unrequested_target_format_emits_warning() -> Result<(), MasterManifestError> {
    let mut manifest = make_manifest();
    manifest.tracks.push(make_track(
        "trk-mp3",
        2,
        MasterDeliveryFormat::Mp3Cbr320,
        "masters/mp3/02.mp3",
    ));
    let report = validate_master_manifest(&manifest)?;
    assert!(report.passed);
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == "FORMAT_NOT_IN_TARGETS" && f.severity == QcIssueSeverity::Warning)
    );
    Ok(())
}

#[test]
fn non_finite_metrics_trigger_blocker_for_every_metric() -> Result<(), MasterManifestError> {
    for idx in 0..4 {
        let mut manifest = make_manifest();
        match idx {
            0 => manifest.tracks[0].integrated_lufs = f32::NEG_INFINITY,
            1 => manifest.tracks[0].true_peak_dbtp = f32::INFINITY,
            2 => manifest.tracks[0].lra_lu = f32::NAN,
            _ => manifest.tracks[0].dc_offset_abs = f32::INFINITY,
        }
        let report = validate_master_manifest(&manifest)?;
        assert!(!report.passed);
        assert!(
            report
                .findings
                .iter()
                .any(|f| f.code == "METRIC_NON_FINITE" && f.severity == QcIssueSeverity::Blocker)
        );
    }
    Ok(())
}

#[test]
fn sign_off_transition_matrix_and_error_gates() -> Result<(), MasterManifestError> {
    assert!(MasterSignOffState::from_code("DRAFT").is_none());
    for from in ALL_STATES {
        assert_eq!(MasterSignOffState::from_code(from.code()), Some(from));
        assert!(!from.label_zh().is_empty());
        for to in ALL_STATES {
            let allowed = matches!(
                (from, to),
                (MasterSignOffState::Draft, MasterSignOffState::PendingQc)
                    | (
                        MasterSignOffState::PendingQc,
                        MasterSignOffState::ChangesRequired
                    )
                    | (
                        MasterSignOffState::PendingQc,
                        MasterSignOffState::ApprovedForRelease
                    )
                    | (
                        MasterSignOffState::ChangesRequired,
                        MasterSignOffState::PendingQc
                    )
                    | (
                        MasterSignOffState::ChangesRequired,
                        MasterSignOffState::Draft
                    )
                    | (
                        MasterSignOffState::ApprovedForRelease,
                        MasterSignOffState::Superseded
                    )
            );
            assert_eq!(can_transition_sign_off(from, to), allowed);
        }
    }

    let mut manifest = make_manifest();
    manifest.sign_off_state = MasterSignOffState::PendingQc;
    let fake_fail_zero = MasterManifestValidationReport {
        passed: false,
        blocker_count: 0,
        warning_count: 0,
        findings: Vec::new(),
        manifest_digest_hex: sha256_hex(b"zero"),
    };
    assert_eq!(
        transition_sign_off_state(
            &mut manifest,
            MasterSignOffState::ApprovedForRelease,
            &fake_fail_zero
        ),
        Err(MasterManifestError::SignOffBlockedByErrors(1))
    );

    let fake_fail_three = MasterManifestValidationReport {
        passed: false,
        blocker_count: 3,
        warning_count: 0,
        findings: Vec::new(),
        manifest_digest_hex: sha256_hex(b"three"),
    };
    assert_eq!(
        transition_sign_off_state(
            &mut manifest,
            MasterSignOffState::ApprovedForRelease,
            &fake_fail_three
        ),
        Err(MasterManifestError::SignOffBlockedByErrors(3))
    );

    transition_sign_off_state(
        &mut manifest,
        MasterSignOffState::ChangesRequired,
        &fake_fail_three,
    )?;
    assert_eq!(manifest.sign_off_state, MasterSignOffState::ChangesRequired);
    transition_sign_off_state(&mut manifest, MasterSignOffState::Draft, &fake_fail_three)?;
    assert_eq!(manifest.sign_off_state, MasterSignOffState::Draft);
    Ok(())
}

#[test]
fn digest_reacts_to_field_changes() {
    let base = make_manifest();
    let base_digest = compute_manifest_digest(&base);

    let mut changed_upc = base.clone();
    changed_upc.upc_ean = None;
    assert_ne!(compute_manifest_digest(&changed_upc), base_digest);

    let mut changed_state = base.clone();
    changed_state.sign_off_state = MasterSignOffState::PendingQc;
    assert_ne!(compute_manifest_digest(&changed_state), base_digest);

    let mut changed_meta = base.clone();
    changed_meta
        .metadata
        .insert("region".to_string(), "cn".to_string());
    assert_ne!(compute_manifest_digest(&changed_meta), base_digest);

    let mut changed_fmt = base.clone();
    changed_fmt
        .target_formats
        .insert(MasterDeliveryFormat::AacLc256);
    assert_ne!(compute_manifest_digest(&changed_fmt), base_digest);

    let mut changed_peak = base;
    changed_peak.tracks[0].true_peak_dbtp = -1.25;
    assert_ne!(compute_manifest_digest(&changed_peak), base_digest);
}

#[test]
fn codec_round_trip_edge_values_and_blank_lines() -> Result<(), MasterManifestError> {
    let mut manifest = make_manifest();
    manifest.album_title = String::new();
    manifest.upc_ean = None;
    manifest.tracks[0].isrc = None;
    manifest.tracks[0].dc_offset_abs = -0.0_f32;
    manifest
        .metadata
        .insert("k=a|b\\c\nd\re".to_string(), "v=1|2\\3\n4\r5".to_string());

    let encoded = format!("\n{}\n\n", encode_master_manifest(&manifest));
    let decoded = decode_master_manifest(&encoded)?;
    assert_eq!(decoded.upc_ean, None);
    assert_eq!(decoded.tracks[0].isrc, None);
    assert_eq!(
        decoded.tracks[0].dc_offset_abs.to_bits(),
        (-0.0_f32).to_bits()
    );
    assert_eq!(decoded.metadata, manifest.metadata);
    assert_eq!(
        encode_master_manifest(&decoded),
        encode_master_manifest(&manifest)
    );
    Ok(())
}

#[test]
fn codec_rejects_malformed_lines_and_fields() {
    let bad_payloads = [
        "   \n\t\n",
        "no_equals_here\n",
        "schema=1\nrelease_id=R\n",
        "schema=1\nsign_off=draft\n",
        "release_id=R\nsign_off=draft\n",
        "schema=1\nrelease_id=R\\n\\\nsign_off=draft\n",
        "schema=1\nrelease_id=R\\x\nsign_off=draft\n",
        "schema=1\nrelease_id=R\nupc_ean=2:123\nsign_off=draft\n",
        "schema=1\nrelease_id=R\nsign_off=draft\ntarget_formats=bogus\n",
        "schema=1\nrelease_id=R\nsign_off=draft\nmeta=missing_eq\n",
        "schema=1\nrelease_id=R\nsign_off=draft\ntrack=t1|1|title|0|wav_pcm24|48000|24|2|1|0|0|00000000|00000000|00000000|00000000|0|abc\n",
        "schema=1\nrelease_id=R\nsign_off=draft\ntrack=t1|1|title|0|wav_pcm24|48000|24|2|1|0|0|7fc00000|00000000|00000000|00000000|0|abc|a.wav\n",
        "schema=1\nrelease_id=R\nsign_off=draft\ntrack=t1|1|title|0|wav_pcm24|48000|24|2|1|0|0|7f800000|00000000|00000000|00000000|0|abc|a.wav\n",
    ];
    for payload in bad_payloads {
        assert!(decode_master_manifest(payload).is_err());
    }
}

#[test]
fn error_display_messages_are_non_empty_zh() {
    let errors = [
        MasterManifestError::EmptyReleaseId,
        MasterManifestError::DuplicateTrackId("t1".to_string()),
        MasterManifestError::InvalidIsrcFormat("BAD".to_string()),
        MasterManifestError::InvalidUpcEanFormat("123".to_string()),
        MasterManifestError::InvalidSha256Hex("abc".to_string()),
        MasterManifestError::InvalidPathTraversal("../a".to_string()),
        MasterManifestError::InvalidTransition {
            from: MasterSignOffState::Draft,
            to: MasterSignOffState::Superseded,
        },
        MasterManifestError::SignOffBlockedByErrors(2),
        MasterManifestError::DecodeFailed("坏数据".to_string()),
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(!msg.is_ascii());
    }
}
