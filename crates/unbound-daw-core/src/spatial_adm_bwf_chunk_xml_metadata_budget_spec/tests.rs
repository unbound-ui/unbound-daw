use super::{
    AdmBwfSpecError, AdmFrameRate, AdmMetadataBudget, AdmProfileKind, AdmTypeDefinition,
    AudioBlockFormatSpec, AudioChannelFormatSpec, AudioObjectSpec, AudioPayloadSpec,
    AxmlContinuityPolicy, AxmlDocumentSpec, ChnaAudioIdEntry, ChnaValidationPolicy,
    ContainerFormat, ExtraChunkSpec, Rf64DecisionPolicy, decide_rf64_switch,
    estimate_axml_payload_bytes, evaluate_metadata_budget, validate_adm_bwf_export,
    validate_axml_continuity, validate_chna_chunk, validate_pack_format_id,
    validate_track_format_id, validate_track_uid,
};
use std::collections::BTreeSet;

fn assert_has_zh(text: &str) {
    assert!(!text.is_empty());
    assert!(text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
}

fn sample_chna_entries() -> Vec<ChnaAudioIdEntry> {
    vec![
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
        ChnaAudioIdEntry {
            track_index: 3,
            track_uid: String::from("ATU_00000003"),
            track_format_id: String::from("AT_00031001_01"),
            pack_format_id: String::from("AP_00031001"),
        },
    ]
}

fn sample_axml_doc() -> AxmlDocumentSpec {
    AxmlDocumentSpec {
        programme_id: String::from("APR_1001"),
        programme_name: String::from("测试全景声节目"),
        frame_rate: AdmFrameRate::fps_25(),
        programme_start_ns: 0,
        programme_duration_ns: 2_000_000_000,
        objects: vec![
            AudioObjectSpec {
                object_id: String::from("AO_1001"),
                object_name: String::from("主声床"),
                type_def: AdmTypeDefinition::DirectSpeakers,
                start_ns: 0,
                duration_ns: 2_000_000_000,
                track_uids: vec![String::from("ATU_00000001"), String::from("ATU_00000002")],
            },
            AudioObjectSpec {
                object_id: String::from("AO_1002"),
                object_name: String::from("动态对象一"),
                type_def: AdmTypeDefinition::Objects,
                start_ns: 0,
                duration_ns: 2_000_000_000,
                track_uids: vec![String::from("ATU_00000003")],
            },
        ],
        channels: vec![
            AudioChannelFormatSpec {
                channel_id: String::from("AC_00010001"),
                channel_name: String::from("左声道"),
                type_def: AdmTypeDefinition::DirectSpeakers,
                blocks: vec![AudioBlockFormatSpec {
                    start_ns: 0,
                    duration_ns: 2_000_000_000,
                    label: String::from("static"),
                    is_jump_position: false,
                }],
            },
            AudioChannelFormatSpec {
                channel_id: String::from("AC_00031001"),
                channel_name: String::from("飞行对象"),
                type_def: AdmTypeDefinition::Objects,
                blocks: vec![
                    AudioBlockFormatSpec {
                        start_ns: 0,
                        duration_ns: 1_000_000_000,
                        label: String::from("seg-a"),
                        is_jump_position: false,
                    },
                    AudioBlockFormatSpec {
                        start_ns: 1_000_000_000,
                        duration_ns: 1_000_000_000,
                        label: String::from("seg-b"),
                        is_jump_position: true,
                    },
                ],
            },
        ],
    }
}

fn sample_audio_spec() -> AudioPayloadSpec {
    AudioPayloadSpec {
        sample_rate_hz: 48_000,
        bit_depth: 24,
        channel_count: 3,
        sample_frames: 96_000,
        fmt_payload_bytes: 16,
        bext_payload_bytes: 602,
        extra_chunks: Vec::new(),
    }
}

#[test]
fn test_id_format_validators() {
    assert!(validate_track_uid("ATU_0000000a").is_ok());
    assert!(validate_pack_format_id("AP_00031001").is_ok());
    assert!(validate_track_format_id("AT_00010002_0f").is_ok());

    let bad_uid = validate_track_uid("ATU_123");
    assert!(matches!(
        bad_uid,
        Err(AdmBwfSpecError::InvalidTrackIdFormat { .. })
    ));
    if let Err(err) = bad_uid {
        assert_has_zh(&err.to_string());
    }

    let bad_pack = validate_pack_format_id("AX_00010001");
    assert!(matches!(
        bad_pack,
        Err(AdmBwfSpecError::InvalidPackFormatId { .. })
    ));
    if let Err(err) = bad_pack {
        assert_has_zh(&err.to_string());
    }

    let bad_tf = validate_track_format_id("AT_00010001-01");
    assert!(matches!(
        bad_tf,
        Err(AdmBwfSpecError::InvalidTrackFormatId { .. })
    ));
    if let Err(err) = bad_tf {
        assert_has_zh(&err.to_string());
    }
}

#[test]
fn test_chna_mapping_and_errors() {
    let entries = sample_chna_entries();
    let policy = ChnaValidationPolicy {
        expected_pcm_channels: Some(3),
        ..Default::default()
    };
    let Ok(summary) = validate_chna_chunk(&entries, &policy) else {
        assert!(false, "valid chna must pass");
        return;
    };
    assert_eq!(summary.track_count, 3);
    assert_eq!(summary.uid_count, 3);
    assert_eq!(summary.chunk_payload_bytes, 124);
    assert_eq!(summary.chunk_total_bytes, 132);
    assert_eq!(
        summary.type_counts.get(&AdmTypeDefinition::DirectSpeakers),
        Some(&2)
    );
    assert_eq!(
        summary.type_counts.get(&AdmTypeDefinition::Objects),
        Some(&1)
    );
    assert!(summary.warnings.is_empty());

    let empty_err = validate_chna_chunk(&[], &ChnaValidationPolicy::default());
    assert!(matches!(
        empty_err,
        Err(AdmBwfSpecError::EmptyChunkSpec { .. })
    ));

    let mismatch_policy = ChnaValidationPolicy {
        expected_pcm_channels: Some(4),
        ..Default::default()
    };
    assert!(matches!(
        validate_chna_chunk(&entries, &mismatch_policy),
        Err(AdmBwfSpecError::ChannelCountMismatch {
            expected: 4,
            actual: 3
        })
    ));

    let mut dup_idx = entries.clone();
    dup_idx[1].track_index = 1;
    assert!(matches!(
        validate_chna_chunk(&dup_idx, &ChnaValidationPolicy::default()),
        Err(AdmBwfSpecError::DuplicateTrackIndex { index: 1 })
    ));

    let mut dup_uid = entries.clone();
    dup_uid[1].track_uid = String::from("ATU_00000001");
    assert!(matches!(
        validate_chna_chunk(&dup_uid, &ChnaValidationPolicy::default()),
        Err(AdmBwfSpecError::DuplicateTrackUid { .. })
    ));

    let mut zero_idx = entries.clone();
    zero_idx[0].track_index = 0;
    assert!(matches!(
        validate_chna_chunk(&zero_idx, &ChnaValidationPolicy::default()),
        Err(AdmBwfSpecError::InvalidTrackIndex { index: 0 })
    ));

    let mut gapped = entries.clone();
    gapped[2].track_index = 5;
    assert!(matches!(
        validate_chna_chunk(&gapped, &ChnaValidationPolicy::default()),
        Err(AdmBwfSpecError::TrackGapDetected {
            expected: 3,
            actual: 5
        })
    ));

    let relaxed = ChnaValidationPolicy {
        require_contiguous_tracks: false,
        enforce_type_consistency: true,
        expected_pcm_channels: None,
    };
    let Ok(relaxed_sum) = validate_chna_chunk(&gapped, &relaxed) else {
        assert!(false, "relaxed gap chna must pass");
        return;
    };
    assert_eq!(relaxed_sum.warnings.len(), 1);
    assert_has_zh(&relaxed_sum.warnings[0]);

    let mut type_mismatch = entries;
    type_mismatch[0].pack_format_id = String::from("AP_00031001");
    let Ok(tm_sum) = validate_chna_chunk(&type_mismatch, &relaxed) else {
        assert!(false, "type mismatch produces warning");
        return;
    };
    assert_eq!(tm_sum.warnings.len(), 1);
    assert_has_zh(&tm_sum.warnings[0]);
}

#[test]
fn test_frame_rate_alignment_and_errors() {
    assert!(AdmFrameRate::new(0, 1).is_err());
    assert!(AdmFrameRate::new(24, 0).is_err());

    let Ok(fr25) = AdmFrameRate::new(25, 1) else {
        assert!(false);
        return;
    };
    assert_eq!(fr25.frame_duration_ns().ok(), Some(40_000_000));
    assert_eq!(fr25.is_aligned_ns(80_000_000, 100).ok(), Some(true));
    assert_eq!(fr25.is_aligned_ns(80_010_000, 100).ok(), Some(false));
    assert_eq!(fr25.is_aligned_ns(79_999_950, 100).ok(), Some(true));
    assert_eq!(fr25.label_text(), "25/1");

    let fr23976 = AdmFrameRate::fps_23_976();
    assert_eq!(fr23976.frame_duration_ns().ok(), Some(41_708_333));
    assert_eq!(AdmFrameRate::fps_24().numerator, 24);
    assert_eq!(AdmFrameRate::fps_29_97().denominator, 1_001);
    assert_eq!(AdmFrameRate::fps_30().numerator, 30);
    assert_eq!(AdmFrameRate::fps_48().numerator, 48);
    assert_eq!(AdmFrameRate::fps_50().numerator, 50);
    assert_eq!(AdmFrameRate::fps_59_94().denominator, 1_001);
    assert_eq!(AdmFrameRate::fps_60().numerator, 60);
}

#[test]
fn test_axml_continuity_and_edge_cases() {
    let entries = sample_chna_entries();
    let uids: BTreeSet<String> = entries.into_iter().map(|e| e.track_uid).collect();
    let doc = sample_axml_doc();
    let budget = AdmMetadataBudget::for_profile(AdmProfileKind::DolbyAtmosHome);
    let policy = AxmlContinuityPolicy {
        enforce_frame_alignment: true,
        ..Default::default()
    };

    let Ok(sum) = validate_axml_continuity(&doc, &uids, &policy, &budget, Some(2_000_000_000))
    else {
        assert!(false, "valid axml must pass");
        return;
    };
    assert_eq!(sum.object_count, 2);
    assert_eq!(sum.bed_count, 1);
    assert_eq!(sum.bed_channel_count, 2);
    assert_eq!(sum.dynamic_object_count, 1);
    assert_eq!(sum.total_blocks, 3);
    assert_eq!(sum.max_blocks_in_channel, 2);
    assert!(sum.estimated_payload_bytes > 0);
    assert_eq!(
        sum.estimated_payload_bytes,
        estimate_axml_payload_bytes(&doc)
    );

    let mut overlap = doc.clone();
    overlap.channels[1].blocks[1].start_ns = 920_000_000;
    assert!(matches!(
        validate_axml_continuity(&overlap, &uids, &policy, &budget, None),
        Err(AdmBwfSpecError::BlockOverlap { .. })
    ));

    let mut gap = doc.clone();
    gap.channels[1].blocks[1].start_ns = 1_200_000_000;
    gap.channels[1].blocks[1].duration_ns = 800_000_000;
    assert!(matches!(
        validate_axml_continuity(&gap, &uids, &policy, &budget, None),
        Err(AdmBwfSpecError::BlockGap { .. })
    ));

    let gap_ok_policy = AxmlContinuityPolicy {
        allow_gaps: true,
        ..Default::default()
    };
    let Ok(gap_sum) = validate_axml_continuity(&gap, &uids, &gap_ok_policy, &budget, None) else {
        assert!(false, "allowed gap must succeed with warning");
        return;
    };
    assert_eq!(gap_sum.warnings.len(), 1);
    assert_has_zh(&gap_sum.warnings[0]);

    let mut zero_block = doc.clone();
    zero_block.channels[0].blocks[0].duration_ns = 0;
    assert!(matches!(
        validate_axml_continuity(&zero_block, &uids, &policy, &budget, None),
        Err(AdmBwfSpecError::BlockZeroDuration { .. })
    ));

    let init_zero_policy = AxmlContinuityPolicy {
        allow_zero_duration_initial_block: true,
        ..Default::default()
    };
    assert!(validate_axml_continuity(&zero_block, &uids, &init_zero_policy, &budget, None).is_ok());

    let mut out_of_bounds = doc.clone();
    out_of_bounds.channels[0].blocks[0].duration_ns = 2_500_000_000;
    assert!(matches!(
        validate_axml_continuity(&out_of_bounds, &uids, &policy, &budget, None),
        Err(AdmBwfSpecError::BlockOutOfBounds { .. })
    ));

    let mut misaligned = doc.clone();
    misaligned.channels[1].blocks[1].start_ns = 1_005_000_000;
    misaligned.channels[1].blocks[1].duration_ns = 995_000_000;
    assert!(matches!(
        validate_axml_continuity(&misaligned, &uids, &policy, &budget, None),
        Err(AdmBwfSpecError::BlockFrameMisaligned { .. })
    ));

    let dur_err = validate_axml_continuity(&doc, &uids, &policy, &budget, Some(2_500_000_000));
    assert!(matches!(
        dur_err,
        Err(AdmBwfSpecError::ProgramDurationMismatch { .. })
    ));

    let mut dangling = doc.clone();
    dangling.objects[1]
        .track_uids
        .push(String::from("ATU_99999999"));
    assert!(matches!(
        validate_axml_continuity(&dangling, &uids, &policy, &budget, None),
        Err(AdmBwfSpecError::DanglingObjectTrackRef { .. })
    ));

    let mut tight_budget = budget;
    tight_budget.max_block_rate_mhz = 500;
    assert!(matches!(
        validate_axml_continuity(&doc, &uids, &policy, &tight_budget, None),
        Err(AdmBwfSpecError::BlockRateExceeded { .. })
    ));
}

#[test]
fn test_metadata_budget_limits_and_warnings() {
    let entries = sample_chna_entries();
    let uids: BTreeSet<String> = entries.iter().map(|e| e.track_uid.clone()).collect();
    let doc = sample_axml_doc();
    let Ok(chna) = validate_chna_chunk(&entries, &ChnaValidationPolicy::default()) else {
        assert!(false);
        return;
    };
    let mut budget = AdmMetadataBudget::for_profile(AdmProfileKind::EbuAdmBroadcast);
    let Ok(axml) =
        validate_axml_continuity(&doc, &uids, &AxmlContinuityPolicy::default(), &budget, None)
    else {
        assert!(false);
        return;
    };

    budget.max_tracks = 3;
    budget.max_objects = 1;
    budget.warn_ratio_percent = 80;
    let Ok(usage) = evaluate_metadata_budget(&chna, &axml, &budget) else {
        assert!(false);
        return;
    };
    assert_eq!(usage.tracks_used, 3);
    assert_eq!(usage.objects_used, 1);
    assert!(usage.warnings.len() >= 2);
    for w in &usage.warnings {
        assert_has_zh(w);
    }

    let mut obj_over = budget.clone();
    obj_over.max_objects = 0;
    assert!(matches!(
        evaluate_metadata_budget(&chna, &axml, &obj_over),
        Err(AdmBwfSpecError::ObjectCountExceeded {
            actual: 1,
            limit: 0
        })
    ));

    let mut trk_over = budget.clone();
    trk_over.max_tracks = 2;
    assert!(matches!(
        evaluate_metadata_budget(&chna, &axml, &trk_over),
        Err(AdmBwfSpecError::TrackCountExceeded {
            actual: 3,
            limit: 2
        })
    ));

    let mut axml_over = budget.clone();
    axml_over.max_axml_bytes = 100;
    assert!(matches!(
        evaluate_metadata_budget(&chna, &axml, &axml_over),
        Err(AdmBwfSpecError::AxmlBudgetExceeded { .. })
    ));

    let mut chna_over = budget;
    chna_over.max_chna_bytes = 32;
    assert!(matches!(
        evaluate_metadata_budget(&chna, &axml, &chna_over),
        Err(AdmBwfSpecError::ChnaBudgetExceeded { .. })
    ));

    let mut bad_budget = AdmMetadataBudget::for_profile(AdmProfileKind::Custom);
    bad_budget.warn_ratio_percent = 0;
    assert!(matches!(
        bad_budget.validate(),
        Err(AdmBwfSpecError::InvalidBudgetConfig { .. })
    ));
}

#[test]
fn test_rf64_switch_decisions() {
    let audio = sample_audio_spec();
    let reserve_policy = Rf64DecisionPolicy::default();
    let Ok(d_junk) = decide_rf64_switch(&audio, 124, 1_500, &reserve_policy) else {
        assert!(false);
        return;
    };
    assert_eq!(d_junk.format, ContainerFormat::StandardRiffWithJunkReserve);
    assert!(d_junk.ds64.is_none());
    assert_has_zh(&d_junk.reason_zh);
    assert_has_zh(d_junk.format.label_zh());

    let plain_policy = Rf64DecisionPolicy {
        reserve_junk_when_riff: false,
        ..Default::default()
    };
    let Ok(d_plain) = decide_rf64_switch(&audio, 124, 1_501, &plain_policy) else {
        assert!(false);
        return;
    };
    assert_eq!(d_plain.format, ContainerFormat::StandardRiffWave);
    assert_eq!(d_plain.total_file_bytes % 2, 0);

    let force_policy = Rf64DecisionPolicy {
        force_rf64: true,
        ..Default::default()
    };
    let Ok(d_force) = decide_rf64_switch(&audio, 124, 1_500, &force_policy) else {
        assert!(false);
        return;
    };
    assert_eq!(d_force.format, ContainerFormat::Rf64Extended);
    assert!(d_force.ds64.is_some());

    let huge_audio = AudioPayloadSpec {
        sample_rate_hz: 48_000,
        bit_depth: 32,
        channel_count: 16,
        sample_frames: 70_000_000,
        fmt_payload_bytes: 16,
        bext_payload_bytes: 602,
        extra_chunks: vec![ExtraChunkSpec {
            fourcc: *b"cue ",
            payload_bytes: 100,
        }],
    };
    let Ok(d_data) = decide_rf64_switch(&huge_audio, 644, 4_000, &plain_policy) else {
        assert!(false);
        return;
    };
    assert_eq!(d_data.format, ContainerFormat::Rf64Extended);
    assert!(d_data.data_payload_bytes > u64::from(u32::MAX));
    assert_eq!(
        d_data.ds64.as_ref().map(|t| t.overflow_table.len()),
        Some(0)
    );

    let Ok(d_axml_ovf) = decide_rf64_switch(&audio, 124, u64::from(u32::MAX) + 16, &plain_policy)
    else {
        assert!(false);
        return;
    };
    assert_eq!(d_axml_ovf.format, ContainerFormat::Rf64Extended);
    let Some(ds64) = d_axml_ovf.ds64 else {
        assert!(false);
        return;
    };
    assert_eq!(ds64.overflow_table.len(), 1);
    assert_eq!(ds64.overflow_table[0].chunk_id, *b"axml");
    assert_eq!(ds64.chunk_payload_bytes().ok(), Some(40));

    let bad_policy = Rf64DecisionPolicy {
        safety_margin_bytes: u64::from(u32::MAX),
        ..Default::default()
    };
    assert!(matches!(
        decide_rf64_switch(&audio, 124, 100, &bad_policy),
        Err(AdmBwfSpecError::InvalidRf64Policy { .. })
    ));
}

#[test]
fn test_end_to_end_validate_adm_bwf_export() {
    let entries = sample_chna_entries();
    let doc = sample_axml_doc();
    let audio = sample_audio_spec();
    let budget = AdmMetadataBudget::for_profile(AdmProfileKind::DolbyAtmosTheatrical);

    let Ok(r1) = validate_adm_bwf_export(
        &entries,
        &ChnaValidationPolicy::default(),
        &doc,
        &AxmlContinuityPolicy::default(),
        &budget,
        &audio,
        &Rf64DecisionPolicy::default(),
    ) else {
        assert!(false, "end to end export must succeed");
        return;
    };
    let Ok(r2) = validate_adm_bwf_export(
        &entries,
        &ChnaValidationPolicy::default(),
        &doc,
        &AxmlContinuityPolicy::default(),
        &budget,
        &audio,
        &Rf64DecisionPolicy::default(),
    ) else {
        assert!(false);
        return;
    };

    assert_eq!(r1.fingerprint, r2.fingerprint);
    assert!(r1.fingerprint.starts_with("adm-w161:"));
    assert_eq!(r1.chna.track_count, 3);
    assert_eq!(r1.axml.object_count, 2);
    assert_eq!(r1.rf64.format, ContainerFormat::StandardRiffWithJunkReserve);
    assert!(r1.warnings.is_empty());
}
