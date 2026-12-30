use std::collections::{BTreeMap, BTreeSet};

use super::codec::{decode_master_manifest, encode_master_manifest};
use super::model::{
    MasterDeliveryFormat, MasterManifestError, MasterSignOffState, MasterTrackSpec,
    QcIssueSeverity, RELEASE_MASTER_MANIFEST_EXT_KEY, RELEASE_MASTER_SCHEMA_V1,
    ReleaseMasterManifest,
};
use super::rules::{
    format_spec_rule, validate_isrc, validate_relative_path, validate_sha256_hex, validate_upc_ean,
};
use super::state::{can_transition_sign_off, transition_sign_off_state};
use super::validator::{compute_manifest_digest, sha256_hex, validate_master_manifest};

fn sample_track(
    id: &str,
    num: u16,
    fmt: MasterDeliveryFormat,
    path: &str,
    sr: u32,
    bd: u16,
    ch: u8,
    lufs: f32,
    tp: f32,
) -> MasterTrackSpec {
    MasterTrackSpec {
        track_id: id.to_string(),
        track_number: num,
        title: format!("测试曲目 {num}"),
        isrc: Some(format!("CN-A01-26-{num:05}")),
        format: fmt,
        sample_rate_hz: sr,
        bit_depth: bd,
        channel_count: ch,
        duration_frames: 48_000 * 180,
        head_silence_ms: 150,
        tail_silence_ms: 1_500,
        integrated_lufs: lufs,
        true_peak_dbtp: tp,
        lra_lu: 7.5,
        dc_offset_abs: 0.0002,
        clipped_samples: 0,
        sha256_hex: sha256_hex(id.as_bytes()),
        relative_path: path.to_string(),
    }
}

fn sample_manifest() -> ReleaseMasterManifest {
    let mut target_formats = BTreeSet::new();
    target_formats.insert(MasterDeliveryFormat::WavPcm24);
    let mut metadata = BTreeMap::new();
    metadata.insert("label".to_string(), "无界唱片".to_string());
    ReleaseMasterManifest {
        schema_version: RELEASE_MASTER_SCHEMA_V1,
        release_id: "REL-2026-001".to_string(),
        album_title: "静夜回响".to_string(),
        artist_name: "无界乐团".to_string(),
        upc_ean: Some("4006381333931".to_string()),
        sign_off_state: MasterSignOffState::Draft,
        target_formats,
        tracks: vec![sample_track(
            "trk-01",
            1,
            MasterDeliveryFormat::WavPcm24,
            "masters/wav/01_echo.wav",
            48_000,
            24,
            2,
            -14.0,
            -1.2,
        )],
        metadata,
    }
}

#[test]
fn ext_key_and_format_labels_are_stable_and_zh() {
    assert_eq!(
        RELEASE_MASTER_MANIFEST_EXT_KEY,
        "release_master_manifest_v1"
    );
    assert_eq!(MasterDeliveryFormat::ALL.len(), 7);
    for fmt in MasterDeliveryFormat::ALL {
        assert_eq!(MasterDeliveryFormat::from_code(fmt.code()), Some(fmt));
        assert!(!fmt.label_zh().is_empty());
        assert!(!fmt.label_zh().is_ascii());
    }
}

#[test]
fn validate_isrc_accepts_valid_and_rejects_invalid() {
    assert!(validate_isrc("CN-A01-26-00001").is_ok());
    assert!(validate_isrc("CNA012600001").is_ok());
    assert!(validate_isrc("USRC17607839").is_ok());
    assert!(validate_isrc("cn-a01-26-00001").is_err());
    assert!(validate_isrc("CN-A01-26-0001").is_err());
    assert!(validate_isrc("CN-A01-XX-00001").is_err());
    assert!(validate_isrc("").is_err());
}

#[test]
fn validate_upc_ean_checks_mod10_digit() {
    assert!(validate_upc_ean("4006381333931").is_ok());
    assert!(validate_upc_ean("036000291452").is_ok());
    assert!(validate_upc_ean("4006381333932").is_err());
    assert!(validate_upc_ean("036000291453").is_err());
    assert!(validate_upc_ean("12345").is_err());
}

#[test]
fn validate_sha256_and_relative_path_guards() {
    let valid = sha256_hex(b"abc");
    assert_eq!(
        valid,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert!(validate_sha256_hex(&valid).is_ok());
    assert!(validate_sha256_hex(&valid.to_ascii_uppercase()).is_err());
    assert!(validate_sha256_hex("deadbeef").is_err());

    assert!(validate_relative_path("masters/wav/01_track.wav").is_ok());
    assert!(validate_relative_path("../secret.wav").is_err());
    assert!(validate_relative_path("/etc/passwd").is_err());
    assert!(validate_relative_path("masters\\01.wav").is_err());
    assert!(validate_relative_path(&format!("masters{0}{0}01.wav", '/')).is_err());
    assert!(validate_relative_path("C:/audio.wav").is_err());
}

#[test]
fn valid_manifest_passes_all_checks() -> Result<(), MasterManifestError> {
    let manifest = sample_manifest();
    let report = validate_master_manifest(&manifest)?;
    assert!(report.passed);
    assert_eq!(report.blocker_count, 0);
    assert_eq!(report.warning_count, 0);
    assert_eq!(report.manifest_digest_hex.len(), 64);
    Ok(())
}

#[test]
fn all_seven_formats_have_valid_canonical_tracks() -> Result<(), MasterManifestError> {
    let specs = [
        (
            MasterDeliveryFormat::WavPcm24,
            "a.wav",
            48_000,
            24,
            2,
            -14.0,
            -1.5,
        ),
        (
            MasterDeliveryFormat::WavFloat32,
            "b.wav",
            96_000,
            32,
            2,
            -18.0,
            -2.0,
        ),
        (
            MasterDeliveryFormat::BwfBroadcast,
            "c.bwf",
            48_000,
            24,
            2,
            -23.0,
            -2.5,
        ),
        (
            MasterDeliveryFormat::FlacLossless,
            "d.flac",
            44_100,
            24,
            2,
            -13.0,
            -1.2,
        ),
        (
            MasterDeliveryFormat::AdmBwfAtmos,
            "e.bwf",
            48_000,
            24,
            12,
            -18.0,
            -2.0,
        ),
        (
            MasterDeliveryFormat::Mp3Cbr320,
            "f.mp3",
            44_100,
            0,
            2,
            -14.0,
            -1.2,
        ),
        (
            MasterDeliveryFormat::AacLc256,
            "g.m4a",
            48_000,
            0,
            2,
            -14.0,
            -1.2,
        ),
    ];
    for (idx, (fmt, path, sr, bd, ch, lufs, tp)) in specs.into_iter().enumerate() {
        let mut target_formats = BTreeSet::new();
        target_formats.insert(fmt);
        let manifest = ReleaseMasterManifest {
            schema_version: RELEASE_MASTER_SCHEMA_V1,
            release_id: format!("REL-FMT-{idx}"),
            album_title: "全格式专辑".to_string(),
            artist_name: "测试艺人".to_string(),
            upc_ean: None,
            sign_off_state: MasterSignOffState::Draft,
            target_formats,
            tracks: vec![sample_track(
                &format!("t-{idx}"),
                (idx + 1) as u16,
                fmt,
                path,
                sr,
                bd,
                ch,
                lufs,
                tp,
            )],
            metadata: BTreeMap::new(),
        };
        let report = validate_master_manifest(&manifest)?;
        assert!(
            report.passed,
            "format {:?} failed: {:?}",
            fmt, report.findings
        );
        assert_eq!(report.blocker_count, 0);
        assert_eq!(format_spec_rule(fmt).format, fmt);
    }
    Ok(())
}

#[test]
fn empty_release_id_and_duplicate_track_id_return_errors() {
    let mut empty = sample_manifest();
    empty.release_id = "   ".to_string();
    assert_eq!(
        validate_master_manifest(&empty),
        Err(MasterManifestError::EmptyReleaseId)
    );

    let mut dup = sample_manifest();
    let second = dup.tracks[0].clone();
    dup.tracks.push(second);
    assert_eq!(
        validate_master_manifest(&dup),
        Err(MasterManifestError::DuplicateTrackId("trk-01".to_string()))
    );
}

#[test]
fn audio_metric_violations_produce_blocker_findings() -> Result<(), MasterManifestError> {
    let mut manifest = sample_manifest();
    let track = &mut manifest.tracks[0];
    track.sample_rate_hz = 32_000;
    track.bit_depth = 16;
    track.channel_count = 6;
    track.true_peak_dbtp = 0.2;
    track.dc_offset_abs = 0.02;
    track.clipped_samples = 17;
    track.integrated_lufs = -3.0;
    let report = validate_master_manifest(&manifest)?;
    assert!(!report.passed);
    assert!(report.blocker_count >= 7);
    let codes: BTreeSet<&str> = report
        .findings
        .iter()
        .filter(|f| f.severity == QcIssueSeverity::Blocker)
        .map(|f| f.code.as_str())
        .collect();
    assert!(codes.contains("SAMPLE_RATE_INVALID"));
    assert!(codes.contains("BIT_DEPTH_INVALID"));
    assert!(codes.contains("CHANNEL_COUNT_INVALID"));
    assert!(codes.contains("TRUE_PEAK_EXCEEDED"));
    assert!(codes.contains("DC_OFFSET_HIGH"));
    assert!(codes.contains("CLIPPED_SAMPLES_DETECTED"));
    assert!(codes.contains("LOUDNESS_OUT_OF_RANGE"));
    Ok(())
}

#[test]
fn missing_target_format_and_duplicate_isrc_are_blocked() -> Result<(), MasterManifestError> {
    let mut manifest = sample_manifest();
    manifest
        .target_formats
        .insert(MasterDeliveryFormat::FlacLossless);
    let mut dup_isrc = sample_track(
        "trk-02",
        2,
        MasterDeliveryFormat::WavPcm24,
        "masters/wav/02_echo.wav",
        48_000,
        24,
        2,
        -14.0,
        -1.2,
    );
    dup_isrc.isrc = Some("CN-A01-26-00001".to_string());
    manifest.tracks.push(dup_isrc);

    let report = validate_master_manifest(&manifest)?;
    assert!(!report.passed);
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == "TARGET_FORMAT_MISSING_TRACK")
    );
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == "DUPLICATE_ISRC_IN_FORMAT")
    );
    Ok(())
}

#[test]
fn sign_off_state_machine_blocks_approval_on_errors() -> Result<(), MasterManifestError> {
    let mut manifest = sample_manifest();
    let ok_report = validate_master_manifest(&manifest)?;
    assert!(!can_transition_sign_off(
        MasterSignOffState::Draft,
        MasterSignOffState::ApprovedForRelease
    ));
    assert_eq!(
        transition_sign_off_state(
            &mut manifest,
            MasterSignOffState::ApprovedForRelease,
            &ok_report
        ),
        Err(MasterManifestError::InvalidTransition {
            from: MasterSignOffState::Draft,
            to: MasterSignOffState::ApprovedForRelease,
        })
    );

    transition_sign_off_state(&mut manifest, MasterSignOffState::PendingQc, &ok_report)?;
    let mut bad = manifest.clone();
    bad.tracks[0].clipped_samples = 3;
    let bad_report = validate_master_manifest(&bad)?;
    assert_eq!(
        transition_sign_off_state(
            &mut manifest,
            MasterSignOffState::ApprovedForRelease,
            &bad_report
        ),
        Err(MasterManifestError::SignOffBlockedByErrors(1))
    );

    transition_sign_off_state(
        &mut manifest,
        MasterSignOffState::ApprovedForRelease,
        &ok_report,
    )?;
    assert_eq!(
        manifest.sign_off_state,
        MasterSignOffState::ApprovedForRelease
    );
    transition_sign_off_state(&mut manifest, MasterSignOffState::Superseded, &ok_report)?;
    assert_eq!(manifest.sign_off_state, MasterSignOffState::Superseded);
    Ok(())
}

#[test]
fn digest_is_deterministic_across_track_order() {
    let mut a = sample_manifest();
    a.tracks.push(sample_track(
        "trk-02",
        2,
        MasterDeliveryFormat::WavPcm24,
        "masters/wav/02_echo.wav",
        48_000,
        24,
        2,
        -13.5,
        -1.5,
    ));
    let mut b = a.clone();
    b.tracks.reverse();
    assert_eq!(compute_manifest_digest(&a), compute_manifest_digest(&b));
}

#[test]
fn codec_round_trip_preserves_special_characters() -> Result<(), MasterManifestError> {
    let mut manifest = sample_manifest();
    manifest.album_title = "星辰|大海=终章\n典藏版\\母带".to_string();
    manifest
        .metadata
        .insert("note=1|2".to_string(), "发行\n说明\\v1".to_string());
    let encoded = encode_master_manifest(&manifest);
    let decoded = decode_master_manifest(&encoded)?;
    assert_eq!(decoded, manifest);
    assert_eq!(encode_master_manifest(&decoded), encoded);
    Ok(())
}

#[test]
fn codec_rejects_corrupted_payloads() {
    assert!(decode_master_manifest("").is_err());
    assert!(decode_master_manifest("schema=99\nrelease_id=X\nsign_off=draft\n").is_err());
    assert!(decode_master_manifest("schema=1\nunknown=1\nrelease_id=X\nsign_off=draft\n").is_err());
    assert!(decode_master_manifest("schema=1\nrelease_id=X\nsign_off=invalid\n").is_err());
    assert!(decode_master_manifest("schema=1\nrelease_id=X\nsign_off=draft\ntrack=a|b\n").is_err());
}

#[test]
fn non_finite_metrics_and_silence_warnings_are_detected() -> Result<(), MasterManifestError> {
    let mut manifest = sample_manifest();
    manifest.tracks[0].integrated_lufs = f32::NAN;
    manifest.tracks[0].head_silence_ms = 5;
    manifest.tracks[0].tail_silence_ms = 20_000;
    let report = validate_master_manifest(&manifest)?;
    assert!(!report.passed);
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == "METRIC_NON_FINITE")
    );
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == "HEAD_SILENCE_TOO_SHORT")
    );
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == "TAIL_SILENCE_TOO_LONG")
    );
    Ok(())
}
