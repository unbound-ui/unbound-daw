use super::{
    AuditSeverity, CoverArtSpec, DeliveryBitDepth, DeliveryFormat, DeliveryPresetKind,
    DitherAlgorithm, DitherConfig, DitherStrengthMode, LoudnessTagSummary, MetadataEntry,
    MetadataEnvelope, StandardTagKey, TagScheme, apply_dither_and_quantize,
    build_deterministic_tag_snapshot, compute_dither_noise_floor_dbfs,
    compute_envelope_fingerprint, default_delivery_spec, evaluate_delivery_package,
    preferred_tag_scheme, serialize_tag_manifest_lines, supported_tag_schemes,
    validate_dither_config, validate_isrc, validate_metadata_envelope, validate_upc,
};

fn build_valid_streaming_envelope() -> MetadataEnvelope {
    let mut envelope = MetadataEnvelope::new(
        DeliveryFormat::Wav,
        TagScheme::RiffInfo,
        "unbound-daw-exporter",
    );
    envelope.insert_entry(MetadataEntry::standard(StandardTagKey::Title, "夜航星图"));
    envelope.insert_entry(MetadataEntry::standard(StandardTagKey::Artist, "Unbound"));
    envelope.insert_entry(MetadataEntry::standard(
        StandardTagKey::Isrc,
        "CNAB12600042",
    ));
    envelope.insert_entry(MetadataEntry::standard(StandardTagKey::Year, "2026"));
    envelope.loudness = Some(LoudnessTagSummary {
        integrated_lufs: -14.0,
        true_peak_dbtp: -1.0,
        loudness_range_lu: 7.4,
    });
    envelope
}

#[test]
fn streaming_master_audit_passes_when_complete() {
    let spec = default_delivery_spec(DeliveryPresetKind::StreamingMaster);
    let envelope = build_valid_streaming_envelope();
    let report = evaluate_delivery_package(&spec, &envelope);
    assert!(report.ready_for_delivery);
    assert_eq!(report.effective_bit_depth, 24);
    assert_eq!(report.encoded_tag_count, 4);
    assert!(report.total_tag_payload_bytes > 0);
    assert!(report.estimated_noise_floor_dbfs < -130.0);
}

#[test]
fn dither_validation_rejects_invalid_combinations() {
    let float_with_tpdf = DitherConfig::new(DitherAlgorithm::Tpdf, DeliveryBitDepth::Float32, 99);
    assert!(validate_dither_config(&float_with_tpdf).is_err());

    let zero_seed = DitherConfig::new(DitherAlgorithm::Rpdf, DeliveryBitDepth::Pcm16, 0);
    assert!(validate_dither_config(&zero_seed).is_err());

    let mut bad_order = DitherConfig::new(
        DitherAlgorithm::NoiseShapedHighPass,
        DeliveryBitDepth::Pcm16,
        7,
    );
    bad_order.noise_shaping_order = 12;
    assert!(validate_dither_config(&bad_order).is_err());

    let mut non_shaped_order = DitherConfig::new(DitherAlgorithm::Tpdf, DeliveryBitDepth::Pcm24, 9);
    non_shaped_order.noise_shaping_order = 2;
    assert!(validate_dither_config(&non_shaped_order).is_err());

    let mut truncated_pcm16 = DitherConfig::new(DitherAlgorithm::None, DeliveryBitDepth::Pcm16, 0);
    truncated_pcm16.anti_truncation_guard = true;
    assert!(validate_dither_config(&truncated_pcm16).is_err());
}

#[test]
fn apply_dither_is_deterministic_and_bounds_samples() {
    let input = vec![-1.2, -0.5, 0.0, 0.25, 0.75, 1.3];
    let mut cfg = DitherConfig::new(DitherAlgorithm::Tpdf, DeliveryBitDepth::Pcm16, 42);
    cfg.strength = DitherStrengthMode::Standard;

    let first = apply_dither_and_quantize(&input, &cfg);
    let second = apply_dither_and_quantize(&input, &cfg);
    assert_eq!(first, second);

    let Ok(result) = first else {
        assert!(false);
        return;
    };
    assert_eq!(result.samples.len(), input.len());
    assert_eq!(result.clipped_count, 2);
    assert!(result.peak_abs <= 1.0);
    assert!(result.rms_delta_db < 0.0);
}

#[test]
fn apply_dither_rejects_empty_and_non_finite_buffers() {
    let cfg = DitherConfig::new(DitherAlgorithm::Tpdf, DeliveryBitDepth::Pcm24, 1);
    assert!(apply_dither_and_quantize(&[], &cfg).is_err());
    assert!(apply_dither_and_quantize(&[0.1, f64::NAN], &cfg).is_err());
    assert!(apply_dither_and_quantize(&[f64::INFINITY], &cfg).is_err());
}

#[test]
fn noise_floor_estimates_order_correctly() {
    let f16_tpdf = compute_dither_noise_floor_dbfs(DeliveryBitDepth::Pcm16, DitherAlgorithm::Tpdf);
    let f16_ps = compute_dither_noise_floor_dbfs(
        DeliveryBitDepth::Pcm16,
        DitherAlgorithm::NoiseShapedPsychoacoustic,
    );
    let f24_tpdf = compute_dither_noise_floor_dbfs(DeliveryBitDepth::Pcm24, DitherAlgorithm::Tpdf);
    assert!(f16_ps < f16_tpdf);
    assert!(f24_tpdf < f16_ps);
}

#[test]
fn isrc_and_upc_validators_work() {
    assert!(validate_isrc("CNAB12600042"));
    assert!(validate_isrc(" USRC17607839 "));
    assert!(!validate_isrc("CNAB1260004"));
    assert!(!validate_isrc("12AB12600042"));
    assert!(!validate_isrc("CNAB1260004A"));

    assert!(validate_upc("012345678905"));
    assert!(validate_upc("0012345678905"));
    assert!(!validate_upc("01234567890"));
    assert!(!validate_upc("01234567890X"));
}

#[test]
fn metadata_validation_enforces_scheme_and_constraints() {
    let spec = default_delivery_spec(DeliveryPresetKind::BroadcastBwf);
    assert!(supported_tag_schemes(DeliveryFormat::Bwf).contains(&TagScheme::BextChunk));
    assert_eq!(
        preferred_tag_scheme(DeliveryFormat::Bwf),
        TagScheme::BextChunk
    );

    let mut wrong_scheme =
        MetadataEnvelope::new(DeliveryFormat::Bwf, TagScheme::Mp4Ilst, "unbound-daw");
    wrong_scheme.insert_entry(MetadataEntry::standard(StandardTagKey::Title, "广播母带"));
    wrong_scheme.insert_entry(MetadataEntry::standard(StandardTagKey::Artist, "Unbound"));
    wrong_scheme.loudness = Some(LoudnessTagSummary {
        integrated_lufs: -23.0,
        true_peak_dbtp: -1.0,
        loudness_range_lu: 5.0,
    });
    assert!(validate_metadata_envelope(&spec, &wrong_scheme).is_err());

    let mut valid_bwf =
        MetadataEnvelope::new(DeliveryFormat::Bwf, TagScheme::BextChunk, "unbound-daw");
    valid_bwf.insert_entry(MetadataEntry::standard(StandardTagKey::Title, "广播母带"));
    valid_bwf.insert_entry(MetadataEntry::standard(StandardTagKey::Artist, "Unbound"));
    valid_bwf.insert_entry(MetadataEntry::standard(
        StandardTagKey::OriginationDate,
        "2026-12-31",
    ));
    valid_bwf.insert_entry(MetadataEntry::standard(
        StandardTagKey::OriginationTime,
        "23:59:59",
    ));
    valid_bwf.insert_entry(MetadataEntry::standard(StandardTagKey::Bpm, "120"));
    valid_bwf.insert_entry(MetadataEntry::standard(StandardTagKey::TrackNumber, "1/8"));
    valid_bwf.loudness = Some(LoudnessTagSummary {
        integrated_lufs: -23.0,
        true_peak_dbtp: -1.0,
        loudness_range_lu: 5.2,
    });
    assert!(validate_metadata_envelope(&spec, &valid_bwf).is_ok());

    valid_bwf.insert_entry(MetadataEntry::standard(
        StandardTagKey::OriginationDate,
        "2026-13-01",
    ));
    assert!(validate_metadata_envelope(&spec, &valid_bwf).is_err());
}

#[test]
fn metadata_validation_checks_cover_art_and_payload_limits() {
    let spec = default_delivery_spec(DeliveryPresetKind::StreamingMaster);
    let mut envelope = build_valid_streaming_envelope();
    envelope.cover_art = Some(CoverArtSpec {
        mime_type: "image/png".to_string(),
        width_px: 1400,
        height_px: 1400,
        payload_bytes: 512_000,
        sha256_hex: "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".to_string(),
    });
    assert!(validate_metadata_envelope(&spec, &envelope).is_ok());

    let oversized = "a".repeat(300);
    envelope.insert_entry(MetadataEntry::standard(StandardTagKey::Comment, &oversized));
    assert!(validate_metadata_envelope(&spec, &envelope).is_err());
}

#[test]
fn audit_reports_non_preferred_scheme_and_lossy_violation() {
    let mut spec = default_delivery_spec(DeliveryPresetKind::StreamingMaster);
    let mut envelope = build_valid_streaming_envelope();
    envelope.tag_scheme = TagScheme::Id3v24;
    let report = evaluate_delivery_package(&spec, &envelope);
    assert!(report.ready_for_delivery);
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == "NON_PREFERRED_TAG_SCHEME" && f.severity == AuditSeverity::Info)
    );

    spec.format = DeliveryFormat::Mp3;
    spec.allow_lossy_transcode = false;
    envelope.format = DeliveryFormat::Mp3;
    let bad_report = evaluate_delivery_package(&spec, &envelope);
    assert!(!bad_report.ready_for_delivery);
    assert!(
        bad_report
            .findings
            .iter()
            .any(|f| f.code == "LOSSY_FORMAT_DISALLOWED")
    );
}

#[test]
fn snapshot_fingerprint_and_manifest_are_deterministic() {
    let spec = default_delivery_spec(DeliveryPresetKind::StreamingMaster);
    let mut envelope = build_valid_streaming_envelope();
    envelope.insert_entry(MetadataEntry::custom("mood", "calm"));

    let snap = build_deterministic_tag_snapshot(&envelope);
    assert_eq!(snap.get("mood").map(String::as_str), Some("calm"));

    let fp1 = compute_envelope_fingerprint(&spec, &envelope);
    let fp2 = compute_envelope_fingerprint(&spec, &envelope);
    assert_eq!(fp1, fp2);

    let Ok(lines) = serialize_tag_manifest_lines(&spec, &envelope) else {
        assert!(false);
        return;
    };
    assert!(lines.iter().any(|l| l == "format=wav"));
    assert!(lines.iter().any(|l| l == "tag.mood=calm"));
    assert!(lines.iter().any(|l| l.starts_with("fingerprint=")));
}
