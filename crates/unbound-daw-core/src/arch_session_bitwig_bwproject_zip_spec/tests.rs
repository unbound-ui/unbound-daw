use std::collections::{BTreeMap, BTreeSet};

use super::{
    BitwigBwprojectArchiveSpec, BitwigDeviceChainIndex, BitwigDeviceFormat, BitwigDeviceNode,
    BitwigFormatVersion, BitwigIssueCode, BitwigIssueSeverity, BitwigMediaOrigin,
    BitwigMediaReference, BitwigMediaRole, BitwigProjectMetadata, BitwigTrackKind,
    BitwigValidationPolicy, BitwigZipCompressionMethod, BitwigZipEntry, validate_bwproject_archive,
    validate_bwproject_archive_strict,
};

fn build_valid_spec() -> BitwigBwprojectArchiveSpec {
    let mut tags = BTreeSet::new();
    tags.insert("electronic".to_string());
    tags.insert("session".to_string());

    let metadata = BitwigProjectMetadata {
        format_version: BitwigFormatVersion {
            major: 5,
            minor: 2,
            patch: 0,
        },
        application_version: "5.2.4".to_string(),
        title: "霓虹合成器工程".to_string(),
        tempo_bpm: 124.0,
        sample_rate_hz: 48_000,
        time_signature_numerator: 4,
        time_signature_denominator: 4,
        tags,
    };

    let zip_entries = vec![
        BitwigZipEntry {
            path: "project.bitwig".to_string(),
            compression: BitwigZipCompressionMethod::Deflated,
            compressed_size: 8_192,
            uncompressed_size: 32_768,
            crc32: 0x1122_3344,
        },
        BitwigZipEntry {
            path: "metadata".to_string(),
            compression: BitwigZipCompressionMethod::Deflated,
            compressed_size: 512,
            uncompressed_size: 1_024,
            crc32: 0x5566_7788,
        },
        BitwigZipEntry {
            path: "plugins-states/synth-lead.bin".to_string(),
            compression: BitwigZipCompressionMethod::Deflated,
            compressed_size: 2_048,
            uncompressed_size: 4_096,
            crc32: 0xAABB_CCDD,
        },
        BitwigZipEntry {
            path: "samples/kick-01.wav".to_string(),
            compression: BitwigZipCompressionMethod::Stored,
            compressed_size: 65_536,
            uncompressed_size: 65_536,
            crc32: 0x1234_5678,
        },
        BitwigZipEntry {
            path: "recordings/vocal-take-01.flac".to_string(),
            compression: BitwigZipCompressionMethod::Stored,
            compressed_size: 131_072,
            uncompressed_size: 131_072,
            crc32: 0x9ABC_DEF0,
        },
    ];

    let mut tracks = BTreeMap::new();
    tracks.insert("trk-inst".to_string(), BitwigTrackKind::Instrument);
    tracks.insert("trk-audio".to_string(), BitwigTrackKind::Audio);
    tracks.insert("trk-master".to_string(), BitwigTrackKind::Master);

    let mut devices = BTreeMap::new();
    devices.insert(
        "dev-rack".to_string(),
        BitwigDeviceNode {
            device_id: "dev-rack".to_string(),
            track_id: "trk-inst".to_string(),
            parent_device_id: None,
            slot_name: None,
            chain_order: 0,
            display_name: "乐器分层容器".to_string(),
            format: BitwigDeviceFormat::Container,
            plugin_uid: "bitwig.instrument_layer".to_string(),
            bypassed: false,
            plugin_state_entry: None,
            macro_parameter_ids: BTreeSet::new(),
        },
    );
    devices.insert(
        "dev-synth".to_string(),
        BitwigDeviceNode {
            device_id: "dev-synth".to_string(),
            track_id: "trk-inst".to_string(),
            parent_device_id: Some("dev-rack".to_string()),
            slot_name: Some("layer-0".to_string()),
            chain_order: 0,
            display_name: "主音合成器".to_string(),
            format: BitwigDeviceFormat::Clap,
            plugin_uid: "org.unbound.clap.lead".to_string(),
            bypassed: false,
            plugin_state_entry: Some("plugins-states/synth-lead.bin".to_string()),
            macro_parameter_ids: BTreeSet::from(["macro-cutoff".to_string()]),
        },
    );
    devices.insert(
        "dev-eq".to_string(),
        BitwigDeviceNode {
            device_id: "dev-eq".to_string(),
            track_id: "trk-inst".to_string(),
            parent_device_id: None,
            slot_name: None,
            chain_order: 1,
            display_name: "母线均衡器".to_string(),
            format: BitwigDeviceFormat::BitwigNative,
            plugin_uid: "bitwig.eq_plus".to_string(),
            bypassed: false,
            plugin_state_entry: None,
            macro_parameter_ids: BTreeSet::new(),
        },
    );

    let media_references = vec![
        BitwigMediaReference {
            reference_id: "med-kick".to_string(),
            owner_track_id: "trk-inst".to_string(),
            owner_device_id: Some("dev-synth".to_string()),
            role: BitwigMediaRole::Sample,
            origin: BitwigMediaOrigin::EmbeddedZip,
            path: "samples/kick-01.wav".to_string(),
            expected_size_bytes: Some(65_536),
            expected_crc32: Some(0x1234_5678),
            sample_rate_hz: Some(48_000),
            channel_count: Some(2),
            frame_count: Some(16_384),
        },
        BitwigMediaReference {
            reference_id: "med-vocal".to_string(),
            owner_track_id: "trk-audio".to_string(),
            owner_device_id: None,
            role: BitwigMediaRole::Recording,
            origin: BitwigMediaOrigin::EmbeddedZip,
            path: "recordings/vocal-take-01.flac".to_string(),
            expected_size_bytes: Some(131_072),
            expected_crc32: Some(0x9ABC_DEF0),
            sample_rate_hz: Some(48_000),
            channel_count: Some(1),
            frame_count: Some(65_536),
        },
    ];

    BitwigBwprojectArchiveSpec {
        metadata,
        zip_entries,
        device_chain_index: BitwigDeviceChainIndex { tracks, devices },
        media_references,
    }
}

#[test]
fn valid_bwproject_archive_passes_strict_validation() {
    let spec = build_valid_spec();
    let policy = BitwigValidationPolicy::default();
    let result = validate_bwproject_archive_strict(&spec, &policy);
    assert!(result.is_ok());
    if let Ok(report) = result {
        assert!(report.is_valid);
        assert_eq!(report.error_count(), 0);
        assert_eq!(report.warning_count(), 0);
        assert_eq!(report.total_zip_entries, 5);
        assert_eq!(report.indexed_track_count, 3);
        assert_eq!(report.indexed_device_count, 3);
        assert_eq!(report.embedded_media_count, 2);
        assert_eq!(report.external_media_count, 0);
        assert!(report.orphan_media_entries.is_empty());
        assert!(report.orphan_plugin_state_entries.is_empty());
    }
}

#[test]
fn device_chain_index_queries_return_deterministic_order() {
    let spec = build_valid_spec();
    let top_chain = spec.device_chain_index.ordered_chain_for_track("trk-inst");
    let top_ids: Vec<&str> = top_chain.iter().map(|n| n.device_id.as_str()).collect();
    assert_eq!(top_ids, vec!["dev-rack", "dev-eq"]);

    let children = spec.device_chain_index.child_devices("dev-rack");
    let child_ids: Vec<&str> = children.iter().map(|n| n.device_id.as_str()).collect();
    assert_eq!(child_ids, vec!["dev-synth"]);

    let clap_devices = spec
        .device_chain_index
        .devices_by_format(BitwigDeviceFormat::Clap);
    assert_eq!(clap_devices.len(), 1);
    assert_eq!(clap_devices[0].device_id, "dev-synth");
}

#[test]
fn zip_manifest_rejects_traversal_duplicates_and_zip_bomb() {
    let mut spec = build_valid_spec();
    spec.zip_entries.retain(|e| e.path != "metadata");
    spec.zip_entries.push(BitwigZipEntry {
        path: "../escape.wav".to_string(),
        compression: BitwigZipCompressionMethod::Stored,
        compressed_size: 16,
        uncompressed_size: 16,
        crc32: 1,
    });
    spec.zip_entries.push(BitwigZipEntry {
        path: "project.bitwig".to_string(),
        compression: BitwigZipCompressionMethod::Deflated,
        compressed_size: 10,
        uncompressed_size: 50_000,
        crc32: 2,
    });
    spec.zip_entries.push(BitwigZipEntry {
        path: "samples/bad-stored.wav".to_string(),
        compression: BitwigZipCompressionMethod::Stored,
        compressed_size: 100,
        uncompressed_size: 200,
        crc32: 3,
    });
    spec.zip_entries.push(BitwigZipEntry {
        path: "samples/bad-method.wav".to_string(),
        compression: BitwigZipCompressionMethod::Unsupported(99),
        compressed_size: 100,
        uncompressed_size: 100,
        crc32: 4,
    });

    let report = validate_bwproject_archive(&spec, &BitwigValidationPolicy::default());
    assert!(!report.is_valid);
    let codes: BTreeSet<BitwigIssueCode> = report.issues.iter().map(|i| i.code).collect();
    assert!(codes.contains(&BitwigIssueCode::MissingRequiredZipEntry));
    assert!(codes.contains(&BitwigIssueCode::InvalidZipEntryPath));
    assert!(codes.contains(&BitwigIssueCode::DuplicateZipEntryPath));
    assert!(codes.contains(&BitwigIssueCode::ZipCompressionRatioExceeded));
    assert!(codes.contains(&BitwigIssueCode::StoredSizeMismatch));
    assert!(codes.contains(&BitwigIssueCode::UnsupportedZipCompression));
}

#[test]
fn metadata_validation_catches_invalid_fields() {
    let mut spec = build_valid_spec();
    spec.metadata.format_version.major = 0;
    spec.metadata.title = "   ".to_string();
    spec.metadata.tempo_bpm = 1_500.0;
    spec.metadata.sample_rate_hz = 22_050;
    spec.metadata.time_signature_denominator = 3;

    let report = validate_bwproject_archive(&spec, &BitwigValidationPolicy::default());
    assert!(!report.is_valid);
    let codes: BTreeSet<BitwigIssueCode> = report.issues.iter().map(|i| i.code).collect();
    assert!(codes.contains(&BitwigIssueCode::InvalidFormatVersion));
    assert!(codes.contains(&BitwigIssueCode::EmptyProjectTitle));
    assert!(codes.contains(&BitwigIssueCode::InvalidTempoBpm));
    assert!(codes.contains(&BitwigIssueCode::UnsupportedSampleRate));
    assert!(codes.contains(&BitwigIssueCode::InvalidTimeSignature));
}

#[test]
fn device_chain_detects_cycle_non_container_and_missing_state() {
    let mut spec = build_valid_spec();
    if let Some(rack) = spec.device_chain_index.devices.get_mut("dev-rack") {
        rack.parent_device_id = Some("dev-synth".to_string());
    }
    if let Some(synth) = spec.device_chain_index.devices.get_mut("dev-synth") {
        synth.plugin_state_entry = Some("plugins-states/missing.bin".to_string());
    }

    let report = validate_bwproject_archive(&spec, &BitwigValidationPolicy::default());
    assert!(!report.is_valid);
    let codes: BTreeSet<BitwigIssueCode> = report.issues.iter().map(|i| i.code).collect();
    assert!(codes.contains(&BitwigIssueCode::DeviceChainCycle));
    assert!(codes.contains(&BitwigIssueCode::NonContainerParentDevice));
    assert!(codes.contains(&BitwigIssueCode::MissingPluginStateEntry));
}

#[test]
fn media_validation_checks_crc_size_external_policy_and_orphans() {
    let mut spec = build_valid_spec();
    spec.media_references[0].expected_size_bytes = Some(999);
    spec.media_references[0].expected_crc32 = Some(0xDEAD_BEEF);
    spec.media_references.push(BitwigMediaReference {
        reference_id: "med-ext".to_string(),
        owner_track_id: "trk-audio".to_string(),
        owner_device_id: None,
        role: BitwigMediaRole::Bounce,
        origin: BitwigMediaOrigin::ExternalAbsolute,
        path: "/mnt/library/ext.wav".to_string(),
        expected_size_bytes: None,
        expected_crc32: None,
        sample_rate_hz: Some(48_000),
        channel_count: Some(2),
        frame_count: None,
    });
    spec.zip_entries.push(BitwigZipEntry {
        path: "bounces/unused-bounce.wav".to_string(),
        compression: BitwigZipCompressionMethod::Stored,
        compressed_size: 4_096,
        uncompressed_size: 4_096,
        crc32: 0x1010_2020,
    });
    spec.zip_entries.push(BitwigZipEntry {
        path: "plugins-states/orphan.bin".to_string(),
        compression: BitwigZipCompressionMethod::Deflated,
        compressed_size: 128,
        uncompressed_size: 256,
        crc32: 0x3030_4040,
    });

    let strict_policy = BitwigValidationPolicy::default();
    let strict_report = validate_bwproject_archive(&spec, &strict_policy);
    assert!(!strict_report.is_valid);
    let strict_codes: BTreeSet<BitwigIssueCode> =
        strict_report.issues.iter().map(|i| i.code).collect();
    assert!(strict_codes.contains(&BitwigIssueCode::EmbeddedMediaSizeMismatch));
    assert!(strict_codes.contains(&BitwigIssueCode::EmbeddedMediaCrcMismatch));
    assert!(strict_codes.contains(&BitwigIssueCode::ExternalMediaForbidden));
    assert!(strict_codes.contains(&BitwigIssueCode::OrphanMediaZipEntry));
    assert!(strict_codes.contains(&BitwigIssueCode::OrphanPluginStateZipEntry));
    assert!(
        strict_report
            .orphan_media_entries
            .contains("bounces/unused-bounce.wav")
    );
    assert!(
        strict_report
            .orphan_plugin_state_entries
            .contains("plugins-states/orphan.bin")
    );

    let mut relaxed_policy = BitwigValidationPolicy::default();
    relaxed_policy.require_self_contained = false;
    spec.media_references[0].expected_size_bytes = Some(65_536);
    spec.media_references[0].expected_crc32 = Some(0x1234_5678);
    let relaxed_report = validate_bwproject_archive(&spec, &relaxed_policy);
    assert!(relaxed_report.is_valid);
    assert_eq!(relaxed_report.external_media_count, 1);
    assert!(relaxed_report.issues.iter().any(|issue| {
        issue.severity == BitwigIssueSeverity::Warning
            && issue.code == BitwigIssueCode::ExternalMediaReferenceNotice
    }));
}

#[test]
fn strict_error_display_is_simplified_chinese() {
    let mut spec = build_valid_spec();
    spec.metadata.title = String::new();
    let err = validate_bwproject_archive_strict(&spec, &BitwigValidationPolicy::default());
    assert!(err.is_err());
    if let Err(spec_err) = err {
        let rendered = spec_err.to_string();
        assert!(rendered.contains("Bitwig 工程规范校验失败"));
        assert!(rendered.contains("工程标题不能为空"));
    }
}
