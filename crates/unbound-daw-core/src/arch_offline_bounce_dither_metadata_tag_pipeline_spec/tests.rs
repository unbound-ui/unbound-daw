use super::*;

fn sample_bext() -> BwfBextChunk {
    BwfBextChunk {
        description: "Unbound DAW Master Bounce".to_string(),
        originator: "Unbound DAW".to_string(),
        originator_reference: "UBD202701020001".to_string(),
        origination_date: "2027-01-02".to_string(),
        origination_time: "12:30:45".to_string(),
        time_reference: BwfTimeReference::from_u64(48_000 * 3661),
        version: BwfVersion::V2,
        umid: vec![0xAB; 32],
        loudness: BwfLoudnessMetadata::from_measurements(-14.2, 7.5, -1.1, -9.8, -11.4),
        coding_history: "A=PCM,F=48000,W=24,M=stereo,T=UnboundDAW\r\n".to_string(),
    }
}

fn stereo_sine_block(frames: usize, amp: f64, sr: f64) -> Vec<Vec<f64>> {
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    for i in 0..frames {
        let phase = 2.0 * std::f64::consts::PI * 1000.0 * (i as f64) / sr;
        left.push(amp * phase.sin());
        right.push(amp * phase.cos());
    }
    vec![left, right]
}

#[test]
fn spec_validation_and_rf64_promotion() {
    let wav = AudioBounceSpec::new(
        48_000,
        TargetBitDepth::Float32,
        TargetBitDepth::Int24,
        ChannelLayout::Stereo,
        OutputContainerFormat::WavBwf,
        48_000 * 60,
    );
    assert!(wav.validate().is_ok());
    assert_eq!(wav.needs_rf64_promotion(), Ok(false));
    assert_eq!(wav.effective_container(), Ok(OutputContainerFormat::WavBwf));

    let huge = AudioBounceSpec::new(
        96_000,
        TargetBitDepth::Float64,
        TargetBitDepth::Int32Pcm,
        ChannelLayout::Surround51,
        OutputContainerFormat::WavBwf,
        200_000_000,
    );
    assert_eq!(huge.needs_rf64_promotion(), Ok(true));
    assert_eq!(
        huge.effective_container(),
        Ok(OutputContainerFormat::Rf64Bwf)
    );

    let bad_sr = AudioBounceSpec::new(
        32_000,
        TargetBitDepth::Float32,
        TargetBitDepth::Int16,
        ChannelLayout::Stereo,
        OutputContainerFormat::WavBwf,
        1024,
    );
    assert!(matches!(
        bad_sr.validate(),
        Err(BounceMetadataError::InvalidSampleRate(32_000))
    ));

    let bad_mp3 = AudioBounceSpec::new(
        96_000,
        TargetBitDepth::Float32,
        TargetBitDepth::Int16,
        ChannelLayout::Stereo,
        OutputContainerFormat::Mp3Id3,
        1024,
    );
    assert!(matches!(
        bad_mp3.validate(),
        Err(BounceMetadataError::InvalidBitDepth(_))
    ));

    let empty = AudioBounceSpec::new(
        48_000,
        TargetBitDepth::Float32,
        TargetBitDepth::Int24,
        ChannelLayout::Mono,
        OutputContainerFormat::Flac,
        0,
    );
    assert!(matches!(
        empty.validate(),
        Err(BounceMetadataError::EmptyPipelineInput(_))
    ));
}

#[test]
fn bit_depth_dither_requirement_matrix() {
    assert!(TargetBitDepth::Int16.requires_dither_from(TargetBitDepth::Float32));
    assert!(TargetBitDepth::Int24.requires_dither_from(TargetBitDepth::Float64));
    assert!(TargetBitDepth::Int16.requires_dither_from(TargetBitDepth::Int24));
    assert!(!TargetBitDepth::Int24.requires_dither_from(TargetBitDepth::Int16));
    assert!(!TargetBitDepth::Int24.requires_dither_from(TargetBitDepth::Int24));
    assert!(!TargetBitDepth::Float32.requires_dither_from(TargetBitDepth::Float64));
    assert!(TargetBitDepth::Int16.noise_floor_dbfs() < -90.0);
    assert!(TargetBitDepth::Int24.noise_floor_dbfs() < -140.0);
}

#[test]
fn dither_policy_bypass_branches() {
    let policy = DitherPolicy::default();
    let float_spec = AudioBounceSpec::new(
        48_000,
        TargetBitDepth::Float64,
        TargetBitDepth::Float32,
        ChannelLayout::Stereo,
        OutputContainerFormat::WavBwf,
        512,
    );
    let d1 = evaluate_dither_policy(&float_spec, &policy, -6.0);
    assert_eq!(d1.map(|d| d.action), Ok(DitherAction::BypassedFloatTarget));

    let up_spec = AudioBounceSpec::new(
        48_000,
        TargetBitDepth::Int16,
        TargetBitDepth::Int24,
        ChannelLayout::Stereo,
        OutputContainerFormat::WavBwf,
        512,
    );
    let d2 = evaluate_dither_policy(&up_spec, &policy, -6.0);
    assert_eq!(
        d2.map(|d| d.action),
        Ok(DitherAction::BypassedBitDepthUpgrade)
    );

    let down_spec = AudioBounceSpec::new(
        48_000,
        TargetBitDepth::Float32,
        TargetBitDepth::Int16,
        ChannelLayout::Stereo,
        OutputContainerFormat::WavBwf,
        512,
    );
    let d3 = evaluate_dither_policy(&down_spec, &policy, -140.0);
    assert_eq!(d3.map(|d| d.action), Ok(DitherAction::BypassedSilenceGate));

    let d4 = evaluate_dither_policy(&down_spec, &policy, -12.0);
    assert_eq!(d4.map(|d| d.action), Ok(DitherAction::Applied));

    let mut off = DitherPolicy::default();
    off.algorithm = DitherAlgorithm::None;
    let d5 = evaluate_dither_policy(&down_spec, &off, -12.0);
    assert_eq!(d5.map(|d| d.action), Ok(DitherAction::BypassedExplicitNone));
}

#[test]
fn dither_policy_validation_rejects_bad_params() {
    let mut p = DitherPolicy::default();
    p.dither_level_lsb = 3.5;
    assert!(matches!(
        p.validate(),
        Err(BounceMetadataError::InvalidDitherConfig(_))
    ));
    p = DitherPolicy::default();
    p.silence_threshold_dbfs = -10.0;
    assert!(matches!(
        p.validate(),
        Err(BounceMetadataError::InvalidDitherConfig(_))
    ));
    p = DitherPolicy::default();
    p.headroom_guard_db = -1.0;
    assert!(matches!(
        p.validate(),
        Err(BounceMetadataError::InvalidDitherConfig(_))
    ));
}

#[test]
fn deterministic_rng_reproducibility_and_bounds() {
    let mut a = DeterministicRng::new(0x1234_5678);
    let mut b = DeterministicRng::new(0x1234_5678);
    for alg in [
        DitherAlgorithm::None,
        DitherAlgorithm::Rpdf,
        DitherAlgorithm::Tpdf,
        DitherAlgorithm::HighPassTpdf,
        DitherAlgorithm::GaussianApprox,
    ] {
        for _ in 0..128 {
            let va = a.next_dither_lsb(alg);
            let vb = b.next_dither_lsb(alg);
            assert_eq!(va.to_bits(), vb.to_bits());
            assert!(va.is_finite());
            assert!(va.abs() <= 1.000_001);
        }
    }
}

#[test]
fn apply_dither_block_deterministic_and_bounded() {
    let spec = AudioBounceSpec::new(
        48_000,
        TargetBitDepth::Float32,
        TargetBitDepth::Int16,
        ChannelLayout::Stereo,
        OutputContainerFormat::WavBwf,
        256,
    );
    let policy = DitherPolicy {
        algorithm: DitherAlgorithm::HighPassTpdf,
        shaping: NoiseShapingCurve::PowR2,
        ..DitherPolicy::default()
    };
    let input = stereo_sine_block(256, 0.5, 48_000.0);
    let r1 = apply_dither_and_quantize_block(&spec, &policy, &input);
    let r2 = apply_dither_and_quantize_block(&spec, &policy, &input);
    assert!(r1.is_ok() && r2.is_ok());
    if let (Ok((out1, dec1, st1)), Ok((out2, _, _))) = (r1, r2) {
        assert_eq!(out1, out2);
        assert_eq!(dec1.action, DitherAction::Applied);
        assert_eq!(st1.total_samples, 512);
        assert!(st1.dithered_samples > 0);
        assert_eq!(st1.clipped_samples, 0);
        assert!(st1.rms_error_lsb < 4.0);
    }
}

#[test]
fn apply_dither_rejects_non_finite_and_mismatched_buffers() {
    let spec = AudioBounceSpec::new(
        48_000,
        TargetBitDepth::Float32,
        TargetBitDepth::Int16,
        ChannelLayout::Stereo,
        OutputContainerFormat::WavBwf,
        4,
    );
    let policy = DitherPolicy::default();
    let bad_ch = vec![vec![0.0; 4]];
    assert!(matches!(
        apply_dither_and_quantize_block(&spec, &policy, &bad_ch),
        Err(BounceMetadataError::BufferLengthMismatch(2, 1))
    ));
    let bad_len = vec![vec![0.0; 4], vec![0.0; 3]];
    assert!(matches!(
        apply_dither_and_quantize_block(&spec, &policy, &bad_len),
        Err(BounceMetadataError::BufferLengthMismatch(4, 3))
    ));
    let bad_nan = vec![vec![0.0, f64::NAN, 0.0, 0.0], vec![0.0; 4]];
    assert!(matches!(
        apply_dither_and_quantize_block(&spec, &policy, &bad_nan),
        Err(BounceMetadataError::NonFiniteSample(0, 1))
    ));
}

#[test]
fn loudness_guard_evaluations() {
    let policy = DitherPolicy::default();
    let ok = evaluate_loudness_guard(
        LoudnessComplianceProfile::StreamingMinus14,
        &policy,
        -14.5,
        -1.8,
        8.0,
    );
    assert!(ok.is_ok());
    if let Ok(rep) = ok {
        assert!(rep.passed);
        assert!(!rep.ceiling_clamp_needed);
        assert!(rep.dither_headroom_ok);
    }

    let hot = evaluate_loudness_guard(
        LoudnessComplianceProfile::BroadcastEbuR128,
        &policy,
        -26.0,
        -1.0,
        20.0,
    );
    assert!(hot.is_ok());
    if let Ok(rep) = hot {
        assert!(!rep.passed);
        assert!(rep.ceiling_clamp_needed);
        assert!(rep.notes.len() >= 2);
    }

    let bad = LoudnessComplianceProfile::Custom {
        integrated_lufs: -2.0,
        true_peak_dbtp: -1.0,
        lra_lu: 8.0,
    };
    assert!(matches!(
        bad.validate(),
        Err(BounceMetadataError::InvalidLoudnessTarget(_))
    ));
}

#[test]
fn isrc_and_gs1_upc_ean_validation() {
    let isrc = IsrcCode::parse("us-rc1-27-00042");
    assert!(isrc.is_ok());
    if let Ok(code) = isrc {
        assert_eq!(code.format_compact(), "USRC12700042");
        assert_eq!(code.format_hyphenated(), "US-RC1-27-00042");
    }
    assert!(matches!(
        IsrcCode::parse("12-ABC-27-00001"),
        Err(BounceMetadataError::InvalidIsrcFormat(_, _))
    ));
    assert!(matches!(
        IsrcCode::parse("US-AB-27-00001"),
        Err(BounceMetadataError::InvalidIsrcFormat(_, _))
    ));

    let ean = UpcEanCode::parse("4006381333931");
    assert!(ean.is_ok());
    if let Ok(c) = ean {
        assert!(c.is_ean13());
        assert_eq!(c.as_str(), "4006381333931");
    }
    let upc = UpcEanCode::parse("036000291452");
    assert!(upc.is_ok());
    if let Ok(c) = upc {
        assert!(!c.is_ean13());
    }
    assert!(matches!(
        UpcEanCode::parse("4006381333932"),
        Err(BounceMetadataError::InvalidUpcEanFormat(_, _))
    ));
}

#[test]
fn bwf_date_time_and_bext_round_trip() {
    assert!(validate_bwf_date("2024-02-29").is_ok());
    assert!(validate_bwf_date("2025-02-29").is_err());
    assert!(validate_bwf_time("23:59:59").is_ok());
    assert!(validate_bwf_time("24:00:00").is_err());

    let orig = sample_bext();
    let tc = orig.time_reference.to_timecode(48_000, 25);
    assert_eq!(tc, Ok("01:01:01:00".to_string()));

    let chunk = orig.build_riff_chunk();
    assert!(chunk.is_ok());
    if let Ok(bytes) = chunk {
        assert_eq!(&bytes[0..4], b"bext");
        assert_eq!(bytes.len() % 2, 0);
        let decoded = BwfBextChunk::decode_payload(&bytes[8..]);
        assert!(decoded.is_ok());
        if let Ok(dec) = decoded {
            assert_eq!(dec.description, orig.description);
            assert_eq!(dec.originator, orig.originator);
            assert_eq!(dec.origination_date, orig.origination_date);
            assert_eq!(dec.origination_time, orig.origination_time);
            assert_eq!(dec.time_reference, orig.time_reference);
            assert_eq!(dec.version, BwfVersion::V2);
            assert_eq!(dec.loudness, orig.loudness);
        }
    }
}

#[test]
fn cue_list_info_and_ixml_encoding() {
    let cues = vec![
        CueMarker {
            id: 1,
            position_frames: 0,
            label: "Intro".to_string(),
            note: "Start".to_string(),
        },
        CueMarker {
            id: 2,
            position_frames: 48_000,
            label: "Verse".to_string(),
            note: String::new(),
        },
    ];
    let cue_bytes = encode_cue_chunk(&cues, 96_000);
    assert!(cue_bytes.is_ok());
    if let Ok(b) = cue_bytes {
        assert_eq!(&b[0..4], b"cue ");
        assert_eq!(b.len(), 8 + 4 + 2 * 24);
    }

    let dup = vec![cues[0].clone(), cues[0].clone()];
    assert!(matches!(
        encode_cue_chunk(&dup, 96_000),
        Err(BounceMetadataError::InvalidCueMarker(1, _))
    ));
    assert!(matches!(
        encode_cue_chunk(&cues, 10_000),
        Err(BounceMetadataError::InvalidCueMarker(2, _))
    ));

    let mut info = BTreeMap::new();
    info.insert(RiffInfoField::Title, "Test Track".to_string());
    info.insert(RiffInfoField::Software, "Unbound DAW".to_string());
    let info_bytes = encode_list_info_chunk(&info);
    assert_eq!(&info_bytes[0..4], b"LIST");
    assert_eq!(&info_bytes[8..12], b"INFO");
    assert_eq!(info_bytes.len() % 2, 0);

    let ixml = IxmlMetadata {
        project: "Film & Score".to_string(),
        scene: "S01".to_string(),
        take: "T02".to_string(),
        tape: "R1".to_string(),
        speed_numerator: 24_000,
        speed_denominator: 1001,
        track_count: 2,
        note: "<final>".to_string(),
    };
    let ixml_bytes = encode_ixml_chunk(&ixml);
    assert_eq!(&ixml_bytes[0..4], b"iXML");
    let text = String::from_utf8_lossy(&ixml_bytes[8..]);
    assert!(text.contains("Film &amp; Score"));
    assert!(text.contains("&lt;final&gt;"));
}

#[test]
fn id3_syncsafe_and_v23_v24_round_trip() {
    for val in [0u32, 127, 128, 16_383, 1_048_576, 0x0FFF_FFFF] {
        let enc = encode_syncsafe_u32(val);
        assert!(enc.is_ok());
        if let Ok(b) = enc {
            assert_eq!(decode_syncsafe_u32(b), Ok(val));
        }
    }
    assert!(encode_syncsafe_u32(0x1000_0000).is_err());
    assert!(decode_syncsafe_u32([0x80, 0, 0, 0]).is_err());

    let mut v24 = Id3TagDocument::new(Id3Version::V2_4);
    v24.footer = true;
    assert!(
        v24.add_text_frame("TIT2", Id3TextEncoding::Utf8, "星海")
            .is_ok()
    );
    assert!(
        v24.add_text_frame("TDRC", Id3TextEncoding::Utf8, "2027")
            .is_ok()
    );
    if let Ok(isrc) = IsrcCode::parse("CN-A01-27-00123") {
        assert!(v24.add_isrc(&isrc).is_ok());
    }
    assert!(matches!(
        v24.add_text_frame("TYER", Id3TextEncoding::Utf8, "2027"),
        Err(BounceMetadataError::InvalidId3Compatibility(_))
    ));
    let enc = v24.encode();
    assert!(enc.is_ok());
    if let Ok(bytes) = enc {
        assert_eq!(&bytes[0..3], b"ID3");
        assert!(bytes.windows(3).any(|w| w == b"3DI"));
        let dec = Id3TagDocument::decode(&bytes);
        assert!(dec.is_ok());
        if let Ok(d) = dec {
            assert_eq!(d.version, Id3Version::V2_4);
            assert_eq!(d.frame_count(), 3);
            assert!(d.footer);
        }
    }

    let mut v23 = Id3TagDocument::new(Id3Version::V2_3);
    assert!(matches!(
        v23.add_text_frame("TIT2", Id3TextEncoding::Utf8, "Bad"),
        Err(BounceMetadataError::InvalidId3Compatibility(_))
    ));
    assert!(
        v23.add_text_frame("TIT2", Id3TextEncoding::Utf16Bom, "你好")
            .is_ok()
    );
    assert!(
        v23.add_text_frame("TYER", Id3TextEncoding::Iso8859_1, "2027")
            .is_ok()
    );
    let enc23 = v23.encode();
    assert!(enc23.is_ok());
    if let Ok(bytes) = enc23 {
        let dec23 = Id3TagDocument::decode(&bytes);
        assert_eq!(dec23.map(|d| d.frame_count()), Ok(2));
    }
}

#[test]
fn full_pipeline_wav_bwf_and_integrity_audit() {
    let mut spec = AudioBounceSpec::new(
        48_000,
        TargetBitDepth::Float32,
        TargetBitDepth::Int24,
        ChannelLayout::Stereo,
        OutputContainerFormat::WavBwf,
        48_000,
    );
    spec.embed_id3_in_wav_id3_chunk = true;
    let policy = DitherPolicy::default();
    let input = stereo_sine_block(128, 0.35, 48_000.0);

    let mut id3 = Id3TagDocument::new(Id3Version::V2_4);
    assert!(
        id3.add_text_frame("TIT2", Id3TextEncoding::Utf8, "Master")
            .is_ok()
    );
    let mut info = BTreeMap::new();
    info.insert(RiffInfoField::Title, "Master".to_string());
    let bundle = BounceMetadataBundle {
        bext: Some(sample_bext()),
        catalog: CatalogIdentifier {
            isrc: IsrcCode::parse("US-RC1-27-00001").ok(),
            upc_ean: UpcEanCode::parse("4006381333931").ok(),
            catalog_number: Some("CAT-001".to_string()),
        },
        cues: vec![CueMarker {
            id: 1,
            position_frames: 100,
            label: "Drop".to_string(),
            note: String::new(),
        }],
        riff_info: info,
        ixml: Some(IxmlMetadata {
            project: "Demo".to_string(),
            track_count: 2,
            ..IxmlMetadata::default()
        }),
        id3: Some(id3),
        measured_lufs: Some(-14.2),
        measured_true_peak_dbtp: Some(-1.4),
        measured_lra_lu: Some(7.0),
    };

    let res = run_bounce_metadata_pipeline(
        &spec,
        &policy,
        LoudnessComplianceProfile::StreamingMinus14,
        &input,
        &bundle,
    );
    assert!(res.is_ok());
    if let Ok((_out, mut art, manifest)) = res {
        assert!(manifest.verified);
        assert_eq!(manifest.stage_records.len(), 11);
        assert!(manifest.total_metadata_bytes > 600);
        assert!(verify_manifest_integrity(&manifest, &art).is_ok());
        let audit = format_audit_report(&manifest);
        assert!(audit.contains("通过"));

        art.bext_chunk[0] ^= 0xFF;
        assert!(matches!(
            verify_manifest_integrity(&manifest, &art),
            Err(BounceMetadataError::ChecksumMismatch(_, _))
        ));
    }
}

#[test]
fn full_pipeline_mp3_skips_bwf_chunks() {
    let spec = AudioBounceSpec::new(
        44_100,
        TargetBitDepth::Float32,
        TargetBitDepth::Int16,
        ChannelLayout::Stereo,
        OutputContainerFormat::Mp3Id3,
        44_100,
    );
    let mut id3 = Id3TagDocument::new(Id3Version::V2_4);
    assert!(
        id3.add_text_frame("TIT2", Id3TextEncoding::Utf8, "MP3 Cut")
            .is_ok()
    );
    let bundle = BounceMetadataBundle {
        bext: Some(sample_bext()),
        id3: Some(id3),
        ..BounceMetadataBundle::default()
    };
    let input = stereo_sine_block(64, 0.25, 44_100.0);
    let res = run_bounce_metadata_pipeline(
        &spec,
        &DitherPolicy::default(),
        LoudnessComplianceProfile::MasteringUnnormalized,
        &input,
        &bundle,
    );
    assert!(res.is_ok());
    if let Ok((_, art, manifest)) = res {
        assert!(art.bext_chunk.is_empty());
        assert!(art.cue_chunk.is_empty());
        assert!(art.ixml_chunk.is_empty());
        assert!(!art.id3_tag.is_empty());
        assert!(verify_manifest_integrity(&manifest, &art).is_ok());
    }
}

#[test]
fn stage_status_transition_rules() {
    assert!(StageStatus::Pending.can_transition_to(StageStatus::Running));
    assert!(StageStatus::Pending.can_transition_to(StageStatus::Skipped));
    assert!(StageStatus::Running.can_transition_to(StageStatus::Completed));
    assert!(StageStatus::Running.can_transition_to(StageStatus::Failed));
    assert!(!StageStatus::Completed.can_transition_to(StageStatus::Running));
    assert!(!StageStatus::Skipped.can_transition_to(StageStatus::Completed));
    assert!(!StageStatus::Failed.can_transition_to(StageStatus::Completed));
}

#[test]
fn error_display_messages_are_chinese() {
    let errors = [
        BounceMetadataError::InvalidSampleRate(11_025),
        BounceMetadataError::InvalidId3Version(2),
        BounceMetadataError::InvalidOriginationDate("bad".to_string()),
        BounceMetadataError::InvalidOriginationTime("bad".to_string()),
        BounceMetadataError::NonFiniteSample(0, 1),
    ];
    for e in errors {
        let msg = e.to_string();
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}
