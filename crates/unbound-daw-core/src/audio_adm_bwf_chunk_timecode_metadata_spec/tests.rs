use super::*;

fn sample_umid() -> [u8; 64] {
    let mut u = [0u8; 64];
    u[0] = 0x06;
    u[1] = 0x0A;
    u[2] = 0x2B;
    u[3] = 0x34;
    u[31] = 0x99;
    u
}

fn sample_valid_bext_v2(time_reference: u64) -> BextChunk {
    BextChunk {
        description: String::from("Unbound DAW Master Stem"),
        originator: String::from("UnboundDAW"),
        originator_reference: String::from("UDW202701010001"),
        origination_date: String::from("2027-01-01"),
        origination_time: String::from("21:30:00"),
        time_reference,
        version: BextVersion::V2,
        umid: sample_umid(),
        loudness: BextLoudnessParams {
            loudness_value_lufs_x100: Some(-1800),
            loudness_range_lu_x100: Some(650),
            max_true_peak_dbtp_x100: Some(-120),
            max_momentary_lufs_x100: Some(-1400),
            max_short_term_lufs_x100: Some(-1600),
        },
        coding_history: String::from("A=PCM,F=48000,W=24,M=multi,T=UnboundDAW\r\n"),
    }
}

fn sample_axml_xml() -> &'static str {
    r#"
<ebuCoreMain>
  <audioProgramme audioProgrammeID="APR_1001" audioProgrammeName="MainMix">
  </audioProgramme>
  <audioObject audioObjectID="AO_1001" audioObjectName="Bed">
    <audioPackFormatIDRef>AP_00010002</audioPackFormatIDRef>
    <audioTrackUIDRef>ATU_00000001</audioTrackUIDRef>
    <audioTrackUIDRef>ATU_00000002</audioTrackUIDRef>
  </audioObject>
  <audioPackFormat audioPackFormatID="AP_00010002" audioPackFormatName="Stereo">
  </audioPackFormat>
  <audioTrackFormat audioTrackFormatID="AT_00010001_01" audioTrackFormatName="PCM_L">
  </audioTrackFormat>
  <audioTrackFormat audioTrackFormatID="AT_00010002_01" audioTrackFormatName="PCM_R">
  </audioTrackFormat>
  <audioTrackUID UID="ATU_00000001">
    <audioTrackFormatIDRef>AT_00010001_01</audioTrackFormatIDRef>
    <audioPackFormatIDRef>AP_00010002</audioPackFormatIDRef>
  </audioTrackUID>
  <audioTrackUID UID="ATU_00000002">
    <audioTrackFormatIDRef>AT_00010002_01</audioTrackFormatIDRef>
    <audioPackFormatIDRef>AP_00010002</audioPackFormatIDRef>
  </audioTrackUID>
</ebuCoreMain>
"#
}

fn sample_chna_chunk() -> ChnaChunk {
    ChnaChunk {
        num_tracks: 2,
        num_uids: 2,
        entries: vec![
            ChnaAudioIdEntry {
                track_index: 1,
                track_uid: String::from("ATU_00000001"),
                track_format_id: String::from("AT_00010001_01"),
                pack_format_id: String::from("AP_00010002"),
            },
            ChnaAudioIdEntry {
                track_index: 2,
                track_uid: String::from("ATU_00000002"),
                track_format_id: String::from("AT_00010002_01"),
                pack_format_id: String::from("AP_00010002"),
            },
        ],
    }
}

#[test]
fn bext_v2_roundtrip_preserves_64bit_time_reference_and_loudness() -> Result<(), AdmBwfError> {
    let time_ref: u64 = (3u64 << 32) | 0x0012_3456;
    let bext = sample_valid_bext_v2(time_ref);
    let encoded = bext.encode_bext_payload()?;
    assert!(encoded.len() > 602);
    let decoded = BextChunk::decode_bext_payload(&encoded)?;
    assert_eq!(decoded, bext);
    assert_eq!(decoded.time_reference_high(), 3);
    assert_eq!(decoded.time_reference_low(), 0x0012_3456);
    Ok(())
}

#[test]
fn bext_validation_rejects_invalid_date_time_and_version_constraints() {
    let mut bad_date = sample_valid_bext_v2(0);
    bad_date.origination_date = String::from("2027-02-29");
    let err = bad_date.validate();
    assert!(matches!(
        err,
        Err(AdmBwfError::InvalidOriginationDate { .. })
    ));

    let mut bad_time = sample_valid_bext_v2(0);
    bad_time.origination_time = String::from("24:00:00");
    let err = bad_time.validate();
    assert!(matches!(
        err,
        Err(AdmBwfError::InvalidOriginationTime { .. })
    ));

    let mut bad_v0 = sample_valid_bext_v2(0);
    bad_v0.version = BextVersion::V0;
    bad_v0.loudness = BextLoudnessParams::default();
    let err = bad_v0.validate();
    assert!(matches!(err, Err(AdmBwfError::BextUmidNotAllowedForV0)));

    let mut bad_v1 = sample_valid_bext_v2(0);
    bad_v1.version = BextVersion::V1;
    let err = bad_v1.validate();
    assert!(matches!(
        err,
        Err(AdmBwfError::BextLoudnessNotAllowedForVersion { version: 1 })
    ));

    let mut bad_loudness = sample_valid_bext_v2(0);
    bad_loudness.loudness.max_true_peak_dbtp_x100 = Some(2500);
    let err = bad_loudness.validate();
    assert!(matches!(
        err,
        Err(AdmBwfError::InvalidBextLoudnessRange { .. })
    ));
}

#[test]
fn chna_binary_roundtrip_and_axml_consistency_pass() -> Result<(), AdmBwfError> {
    let chna = sample_chna_chunk();
    let payload = chna.encode_chna_payload()?;
    assert_eq!(payload.len(), 4 + 2 * 40);
    let decoded = ChnaChunk::decode_chna_payload(&payload)?;
    assert_eq!(decoded, chna);

    let axml = AxmlReferenceTable::parse_axml_snippet(sample_axml_xml())?;
    let findings = detect_dangling_adm_references(&decoded, &axml, 2);
    assert!(findings.is_empty());
    Ok(())
}

#[test]
fn dangling_adm_references_and_mismatches_are_detected_deterministically() -> Result<(), AdmBwfError>
{
    let axml = AxmlReferenceTable::parse_axml_snippet(sample_axml_xml())?;
    let chna = ChnaChunk {
        num_tracks: 2,
        num_uids: 2,
        entries: vec![
            ChnaAudioIdEntry {
                track_index: 1,
                track_uid: String::from("ATU_00000001"),
                track_format_id: String::from("AT_00010002_01"),
                pack_format_id: String::from("AP_00010002"),
            },
            ChnaAudioIdEntry {
                track_index: 3,
                track_uid: String::from("ATU_00000099"),
                track_format_id: String::from("AT_00019999_01"),
                pack_format_id: String::from("AP_00019999"),
            },
        ],
    };

    let findings = detect_dangling_adm_references(&chna, &axml, 2);
    assert!(
        findings
            .iter()
            .any(|f| f.kind == DanglingReferenceKind::TrackUidMappingMismatch)
    );
    assert!(
        findings
            .iter()
            .any(|f| f.kind == DanglingReferenceKind::MissingTrackUidInAxml)
    );
    assert!(
        findings
            .iter()
            .any(|f| f.kind == DanglingReferenceKind::MissingTrackFormatInAxml)
    );
    assert!(
        findings
            .iter()
            .any(|f| f.kind == DanglingReferenceKind::MissingPackFormatInAxml)
    );
    assert!(
        findings
            .iter()
            .any(|f| f.kind == DanglingReferenceKind::TrackIndexOutOfBounds)
    );
    assert!(
        findings
            .iter()
            .any(|f| f.kind == DanglingReferenceKind::OrphanTrackUidInAxml)
    );
    Ok(())
}

#[test]
fn ds64_roundtrip_and_4gb_downgrade_decision() -> Result<(), AdmBwfError> {
    let ds64_large = Ds64Chunk {
        riff_size: 5_000_000_128,
        data_size: 4_999_999_488,
        sample_count: 833_333_248,
        table: vec![ChunkSizeOverride {
            chunk_id: *b"axml",
            chunk_size: 16_384,
        }],
    };
    let encoded = ds64_large.encode_ds64_payload()?;
    let decoded = Ds64Chunk::decode_ds64_payload(&encoded)?;
    assert_eq!(decoded, ds64_large);

    let rf64_large = RiffContainerHeader {
        form: ContainerForm::Rf64,
        header_riff_size_u32: u32::MAX,
        header_data_size_u32: u32::MAX,
        ds64: Some(decoded),
    };
    let decision = evaluate_ds64_downgrade(&rf64_large)?;
    assert!(decision.requires_rf64);
    assert!(!decision.can_downgrade_to_riff);
    assert!(decision.sentinel_consistent);
    assert_eq!(decision.recommended_form, ContainerForm::Rf64);

    let ds64_small = Ds64Chunk {
        riff_size: 48_000_128,
        data_size: 48_000_000,
        sample_count: 8_000_000,
        table: Vec::new(),
    };
    let bw64_small = RiffContainerHeader {
        form: ContainerForm::Bw64,
        header_riff_size_u32: u32::MAX,
        header_data_size_u32: u32::MAX,
        ds64: Some(ds64_small),
    };
    let small_decision = evaluate_ds64_downgrade(&bw64_small)?;
    assert!(!small_decision.requires_rf64);
    assert!(small_decision.can_downgrade_to_riff);
    assert_eq!(small_decision.recommended_form, ContainerForm::Riff);

    let broken_riff = RiffContainerHeader {
        form: ContainerForm::Riff,
        header_riff_size_u32: u32::MAX,
        header_data_size_u32: 1024,
        ds64: None,
    };
    assert!(matches!(
        evaluate_ds64_downgrade(&broken_riff),
        Err(AdmBwfError::InvalidContainerHeader { .. })
    ));
    Ok(())
}

#[test]
fn smpte_timecode_drop_frame_and_sample_rate_conversion() -> Result<(), AdmBwfError> {
    let tc_25 = SmpteTimecode {
        hours: 1,
        minutes: 2,
        seconds: 3,
        frames: 12,
        frame_rate: TimecodeFrameRate::Fps25,
    };
    let samples_48k = smpte_to_time_reference(&tc_25, 48_000)?;
    let back = time_reference_to_smpte(samples_48k, 48_000, TimecodeFrameRate::Fps25)?;
    assert_eq!(back, tc_25);
    assert_eq!(back.format_display(), "01:02:03:12");

    let samples_96k = convert_time_reference_sample_rate(samples_48k, 48_000, 96_000)?;
    assert_eq!(samples_96k, samples_48k * 2);

    let tc_df = SmpteTimecode {
        hours: 0,
        minutes: 1,
        seconds: 0,
        frames: 2,
        frame_rate: TimecodeFrameRate::Fps29_97Df,
    };
    let df_frames = tc_df.to_total_frames()?;
    assert_eq!(df_frames, 1800);
    let df_back = SmpteTimecode::from_total_frames(df_frames, TimecodeFrameRate::Fps29_97Df)?;
    assert_eq!(df_back, tc_df);
    assert_eq!(df_back.format_display(), "00:01:00;02");

    let invalid_df = SmpteTimecode {
        hours: 0,
        minutes: 1,
        seconds: 0,
        frames: 1,
        frame_rate: TimecodeFrameRate::Fps29_97Df,
    };
    assert!(matches!(
        invalid_df.validate(),
        Err(AdmBwfError::InvalidTimecode { .. })
    ));

    let alignment =
        compute_timecode_alignment_delta(samples_48k + 17, 48_000, TimecodeFrameRate::Fps25)?;
    assert!(!alignment.is_frame_aligned);
    assert_eq!(alignment.subframe_offset_samples, 17);
    assert_eq!(alignment.aligned_time_reference, samples_48k);
    Ok(())
}

#[test]
fn integrity_audit_report_is_deterministic_and_flags_violations() -> Result<(), AdmBwfError> {
    let tc = SmpteTimecode {
        hours: 1,
        minutes: 0,
        seconds: 0,
        frames: 0,
        frame_rate: TimecodeFrameRate::Fps24,
    };
    let aligned_samples = smpte_to_time_reference(&tc, 48_000)?;
    let axml = AxmlReferenceTable::parse_axml_snippet(sample_axml_xml())?;
    let input = AdmBwfAuditInput {
        container: RiffContainerHeader {
            form: ContainerForm::Bw64,
            header_riff_size_u32: u32::MAX,
            header_data_size_u32: u32::MAX,
            ds64: Some(Ds64Chunk {
                riff_size: 48_000_256,
                data_size: 48_000_000,
                sample_count: 8_000_000,
                table: Vec::new(),
            }),
        },
        sample_rate_hz: 48_000,
        channel_count: 2,
        bits_per_sample: 24,
        target_frame_rate: TimecodeFrameRate::Fps24,
        bext: Some(sample_valid_bext_v2(aligned_samples)),
        chna: Some(sample_chna_chunk()),
        axml: Some(axml),
    };

    let r1 = run_adm_bwf_integrity_audit(&input)?;
    let r2 = run_adm_bwf_integrity_audit(&input)?;
    assert_eq!(r1, r2);
    assert!(r1.is_compliant);
    assert!(r1.can_downgrade_to_riff);
    assert_eq!(r1.fingerprint_hex.len(), 16);

    let mut broken = input;
    broken.axml = None;
    let r_broken = run_adm_bwf_integrity_audit(&broken)?;
    assert!(!r_broken.is_compliant);
    assert!(
        r_broken
            .findings
            .iter()
            .any(|f| f.code == AuditFindingCode::AdmChunkIncompletePair)
    );
    Ok(())
}
