use super::*;

fn build_sample_atmos_712_plus_object() -> Result<(AdmDocument, ChnaChunk), AdmBwfSpecError> {
    let mut doc = AdmDocument::new();
    let speakers = BedLayout::Atmos712.expected_speakers();
    let mut bed_channel_ids = Vec::new();
    let mut bed_uid_ids = Vec::new();
    let mut chna_records = Vec::new();

    for (idx, &spk) in speakers.iter().enumerate() {
        let num = idx + 1;
        let ch_id = format!("AC_000110{:02X}", num);
        let st_id = format!("AS_000110{:02X}", num);
        let tf_id = format!("AT_000110{:02X}_01", num);
        let uid_id = format!("ATU_{:08X}", num);

        doc.insert_channel_format(AudioChannelFormat {
            id: ch_id.clone(),
            name: format!("Bed_{spk}"),
            type_definition: AdmTypeDefinition::DirectSpeakers,
            speaker_label: Some(spk.to_string()),
            blocks: vec![AudioBlockFormat {
                id: format!("AB_000110{:02X}_00000001", num),
                rtime_ns: 0,
                duration_ns: 10_000_000_000,
                position: BlockPosition::Cartesian(CartesianPosition {
                    x: 0.0,
                    y: 1.0,
                    z: 0.0,
                }),
                gain_linear: 1.0,
                jump_position: false,
                interpolation_length_ns: None,
                zone_exclusion: false,
                object_divergence: 0.0,
            }],
        })?;
        doc.insert_stream_format(AudioStreamFormat {
            id: st_id.clone(),
            name: format!("Stream_{spk}"),
            format_label: "PCM".to_string(),
            channel_format_id: Some(ch_id.clone()),
            pack_format_id: None,
            track_format_ids: vec![tf_id.clone()],
        })?;
        doc.insert_track_format(AudioTrackFormat {
            id: tf_id.clone(),
            name: format!("Track_{spk}"),
            format_label: "PCM".to_string(),
            stream_format_id: st_id,
        })?;
        doc.insert_track_uid(AudioTrackUid {
            id: uid_id.clone(),
            sample_rate_hz: 48_000,
            bit_depth: 24,
            track_format_id: tf_id.clone(),
            pack_format_id: "AP_00011001".to_string(),
        })?;

        bed_channel_ids.push(ch_id);
        bed_uid_ids.push(uid_id.clone());
        chna_records.push(ChnaRecord {
            track_index: num as u16,
            uid: uid_id,
            track_ref: tf_id,
            pack_ref: "AP_00011001".to_string(),
        });
    }

    doc.insert_pack_format(AudioPackFormat {
        id: "AP_00011001".to_string(),
        name: "AtmosBed712".to_string(),
        type_definition: AdmTypeDefinition::DirectSpeakers,
        bed_layout: Some(BedLayout::Atmos712),
        channel_format_ids: bed_channel_ids,
        sub_pack_format_ids: Vec::new(),
    })?;

    doc.insert_channel_format(AudioChannelFormat {
        id: "AC_00031001".to_string(),
        name: "DynamicObject_01".to_string(),
        type_definition: AdmTypeDefinition::Objects,
        speaker_label: None,
        blocks: vec![
            AudioBlockFormat {
                id: "AB_00031001_00000001".to_string(),
                rtime_ns: 0,
                duration_ns: 2_000_000_000,
                position: BlockPosition::Polar(PolarPosition {
                    azimuth_deg: 170.0,
                    elevation_deg: 0.0,
                    distance: 1.0,
                }),
                gain_linear: 1.0,
                jump_position: false,
                interpolation_length_ns: None,
                zone_exclusion: false,
                object_divergence: 0.0,
            },
            AudioBlockFormat {
                id: "AB_00031001_00000002".to_string(),
                rtime_ns: 2_000_000_000,
                duration_ns: 2_000_000_000,
                position: BlockPosition::Polar(PolarPosition {
                    azimuth_deg: -170.0,
                    elevation_deg: 30.0,
                    distance: 0.8,
                }),
                gain_linear: 0.5,
                jump_position: false,
                interpolation_length_ns: None,
                zone_exclusion: false,
                object_divergence: 0.5,
            },
        ],
    })?;
    doc.insert_pack_format(AudioPackFormat {
        id: "AP_00031001".to_string(),
        name: "ObjectPack_01".to_string(),
        type_definition: AdmTypeDefinition::Objects,
        bed_layout: None,
        channel_format_ids: vec!["AC_00031001".to_string()],
        sub_pack_format_ids: Vec::new(),
    })?;
    doc.insert_stream_format(AudioStreamFormat {
        id: "AS_00031001".to_string(),
        name: "ObjectStream_01".to_string(),
        format_label: "PCM".to_string(),
        channel_format_id: Some("AC_00031001".to_string()),
        pack_format_id: Some("AP_00031001".to_string()),
        track_format_ids: vec!["AT_00031001_01".to_string()],
    })?;
    doc.insert_track_format(AudioTrackFormat {
        id: "AT_00031001_01".to_string(),
        name: "ObjectTrack_01".to_string(),
        format_label: "PCM".to_string(),
        stream_format_id: "AS_00031001".to_string(),
    })?;
    doc.insert_track_uid(AudioTrackUid {
        id: "ATU_0000000B".to_string(),
        sample_rate_hz: 48_000,
        bit_depth: 24,
        track_format_id: "AT_00031001_01".to_string(),
        pack_format_id: "AP_00031001".to_string(),
    })?;
    chna_records.push(ChnaRecord {
        track_index: 11,
        uid: "ATU_0000000B".to_string(),
        track_ref: "AT_00031001_01".to_string(),
        pack_ref: "AP_00031001".to_string(),
    });

    doc.insert_object(AudioObject {
        id: "AO_1001".to_string(),
        name: "MainBed".to_string(),
        start_ns: 0,
        duration_ns: Some(10_000_000_000),
        gain_db: 0.0,
        mute: false,
        interact: false,
        pack_format_ids: vec!["AP_00011001".to_string()],
        track_uid_ids: bed_uid_ids,
    })?;
    doc.insert_object(AudioObject {
        id: "AO_1002".to_string(),
        name: "FlybyObject".to_string(),
        start_ns: 0,
        duration_ns: Some(4_000_000_000),
        gain_db: -1.5,
        mute: false,
        interact: true,
        pack_format_ids: vec!["AP_00031001".to_string()],
        track_uid_ids: vec!["ATU_0000000B".to_string()],
    })?;
    doc.insert_content(AudioContent {
        id: "ACO_1001".to_string(),
        name: "MasterContent".to_string(),
        language: "zh".to_string(),
        loudness: Some(LoudnessMetadata {
            integrated_lufs: -20.0,
            loudness_range_lu: Some(7.5),
            max_true_peak_dbtp: Some(-1.5),
            max_momentary_lufs: Some(-14.0),
            max_short_term_lufs: Some(-16.5),
            dialogue_lufs: Some(-22.0),
        }),
        object_ids: vec!["AO_1001".to_string(), "AO_1002".to_string()],
    })?;
    doc.insert_programme(AudioProgramme {
        id: "APR_1001".to_string(),
        name: "SpatialMaster".to_string(),
        language: "zh".to_string(),
        start_ns: 0,
        end_ns: 10_000_000_000,
        loudness: Some(LoudnessMetadata {
            integrated_lufs: -19.5,
            loudness_range_lu: Some(8.0),
            max_true_peak_dbtp: Some(-1.2),
            max_momentary_lufs: Some(-13.5),
            max_short_term_lufs: Some(-16.0),
            dialogue_lufs: Some(-21.5),
        }),
        content_ids: vec!["ACO_1001".to_string()],
    })?;

    let chna = ChnaChunk {
        num_tracks: 11,
        records: chna_records,
    };
    Ok((doc, chna))
}

#[test]
fn test_full_adm_bwf_package_validation_and_deterministic_summary() -> Result<(), String> {
    assert_eq!(max_adm_tracks_limit(), 128);
    assert_eq!(chna_record_size_bytes(), 40);

    let (doc, chna) = build_sample_atmos_712_plus_object().map_err(|e| e.to_string())?;
    let report = validate_adm_bwf_package(&doc, &chna, LoudnessDeliveryProfile::DolbyAtmosHome)
        .map_err(|e| e.to_string())?;

    assert_eq!(report.channel_budget.bed_pack_count, 1);
    assert_eq!(report.channel_budget.bed_channels, 10);
    assert_eq!(report.channel_budget.object_channels, 1);
    assert_eq!(report.channel_budget.total_channels, 11);
    assert_eq!(report.channel_budget.remaining_channels, 117);
    assert_eq!(report.loudness_audit.checked_programmes, 1);
    assert_eq!(report.loudness_audit.checked_contents, 1);
    assert_eq!(report.axml_summary.programme_count, 1);
    assert_eq!(report.axml_summary.track_uid_count, 11);
    assert_eq!(report.axml_summary.total_block_formats, 12);

    let second_summary = build_canonical_axml_summary(&doc).map_err(|e| e.to_string())?;
    assert_eq!(
        report.axml_summary.fnv1a_64_hex,
        second_summary.fnv1a_64_hex
    );
    assert_eq!(
        report.axml_summary.canonical_axml,
        second_summary.canonical_axml
    );
    assert!(
        report
            .axml_summary
            .canonical_axml
            .contains("<audioProgramme")
    );
    assert!(
        report
            .axml_summary
            .canonical_axml
            .contains("<audioTrackUID")
    );
    Ok(())
}

#[test]
fn test_chna_binary_roundtrip_and_endianness_checks() -> Result<(), String> {
    let (_doc, chna) = build_sample_atmos_712_plus_object().map_err(|e| e.to_string())?;
    let encoded = encode_chna_chunk(&chna).map_err(|e| e.to_string())?;
    assert_eq!(encoded.len(), 4 + 11 * 40);
    assert_eq!(u16::from_le_bytes([encoded[0], encoded[1]]), 11);
    assert_eq!(u16::from_le_bytes([encoded[2], encoded[3]]), 11);
    assert_eq!(u16::from_le_bytes([encoded[4], encoded[5]]), 1);
    assert_eq!(encoded[43], 0x00);

    let decoded = decode_chna_chunk(&encoded).map_err(|e| e.to_string())?;
    assert_eq!(decoded, chna);

    let short_err = decode_chna_chunk(&[0x01, 0x00]);
    assert!(matches!(
        short_err,
        Err(AdmBwfSpecError::ChnaChunkTooShort { .. })
    ));

    let mut bad_pad = encoded.clone();
    bad_pad[43] = 0x7F;
    let pad_err = decode_chna_chunk(&bad_pad);
    assert!(matches!(
        pad_err,
        Err(AdmBwfSpecError::ChnaPadByteNonZero {
            record_index: 0,
            actual_pad: 0x7F
        })
    ));

    let truncated_err = decode_chna_chunk(&encoded[..encoded.len() - 1]);
    assert!(matches!(
        truncated_err,
        Err(AdmBwfSpecError::ChnaChunkLengthMismatch { .. })
    ));
    Ok(())
}

#[test]
fn test_polar_cartesian_conversion_and_shortest_arc_interpolation() -> Result<(), String> {
    let left_polar = PolarPosition {
        azimuth_deg: 90.0,
        elevation_deg: 0.0,
        distance: 1.0,
    };
    let left_cart = polar_to_cartesian(left_polar).map_err(|e| e.to_string())?;
    assert!((left_cart.x - (-1.0)).abs() < 1e-9);
    assert!(left_cart.y.abs() < 1e-9);
    assert!(left_cart.z.abs() < 1e-9);

    let roundtrip = cartesian_to_polar(left_cart).map_err(|e| e.to_string())?;
    assert!((roundtrip.azimuth_deg - 90.0).abs() < 1e-9);
    assert!(roundtrip.elevation_deg.abs() < 1e-9);
    assert!((roundtrip.distance - 1.0).abs() < 1e-9);

    let (doc, _chna) = build_sample_atmos_712_plus_object().map_err(|e| e.to_string())?;
    let Some(obj_ch) = doc.channel_formats.get("AC_00031001") else {
        return Err("缺少对象通道 AC_00031001".to_string());
    };
    let mid = interpolate_block_position(obj_ch, 3_000_000_000)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "中点采样未命中时间块".to_string())?;
    match mid.position {
        BlockPosition::Polar(p) => {
            assert!((p.azimuth_deg.abs() - 180.0).abs() < 1e-6);
            assert!((p.elevation_deg - 15.0).abs() < 1e-6);
            assert!((p.distance - 0.9).abs() < 1e-6);
        }
        BlockPosition::Cartesian(_) => return Err("预期应为极坐标".to_string()),
    }
    assert!((mid.gain_linear - 0.75).abs() < 1e-6);
    assert!((mid.object_divergence - 0.25).abs() < 1e-6);
    assert!(!mid.jumped);
    Ok(())
}

#[test]
fn test_timeline_overlap_and_jump_position_detection() -> Result<(), String> {
    let overlap_channel = AudioChannelFormat {
        id: "AC_00031002".to_string(),
        name: "OverlapObj".to_string(),
        type_definition: AdmTypeDefinition::Objects,
        speaker_label: None,
        blocks: vec![
            AudioBlockFormat {
                id: "AB_00031002_00000001".to_string(),
                rtime_ns: 0,
                duration_ns: 1_500_000_000,
                position: BlockPosition::Cartesian(CartesianPosition {
                    x: 0.0,
                    y: 1.0,
                    z: 0.0,
                }),
                gain_linear: 1.0,
                jump_position: false,
                interpolation_length_ns: None,
                zone_exclusion: false,
                object_divergence: 0.0,
            },
            AudioBlockFormat {
                id: "AB_00031002_00000002".to_string(),
                rtime_ns: 1_000_000_000,
                duration_ns: 1_000_000_000,
                position: BlockPosition::Cartesian(CartesianPosition {
                    x: 1.0,
                    y: 0.0,
                    z: 0.0,
                }),
                gain_linear: 1.0,
                jump_position: false,
                interpolation_length_ns: None,
                zone_exclusion: false,
                object_divergence: 0.0,
            },
        ],
    };
    let err = validate_channel_timeline(&overlap_channel);
    assert!(matches!(
        err,
        Err(AdmBwfSpecError::BlockTimelineOverlap {
            overlap_start_ns: 1_000_000_000,
            overlap_end_ns: 1_500_000_000,
            ..
        })
    ));

    let jump_channel = AudioChannelFormat {
        id: "AC_00031003".to_string(),
        name: "JumpObj".to_string(),
        type_definition: AdmTypeDefinition::Objects,
        speaker_label: None,
        blocks: vec![
            AudioBlockFormat {
                id: "AB_00031003_00000001".to_string(),
                rtime_ns: 0,
                duration_ns: 1_000_000_000,
                position: BlockPosition::Cartesian(CartesianPosition {
                    x: -1.0,
                    y: 0.0,
                    z: 0.0,
                }),
                gain_linear: 1.0,
                jump_position: false,
                interpolation_length_ns: None,
                zone_exclusion: false,
                object_divergence: 0.0,
            },
            AudioBlockFormat {
                id: "AB_00031003_00000002".to_string(),
                rtime_ns: 1_000_000_000,
                duration_ns: 1_000_000_000,
                position: BlockPosition::Cartesian(CartesianPosition {
                    x: 1.0,
                    y: 0.0,
                    z: 0.0,
                }),
                gain_linear: 1.0,
                jump_position: true,
                interpolation_length_ns: Some(0),
                zone_exclusion: false,
                object_divergence: 0.0,
            },
        ],
    };
    let jumped = interpolate_block_position(&jump_channel, 1_000_000_001)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "跳跃块采样未命中".to_string())?;
    assert!(jumped.jumped);
    assert_eq!(
        jumped.position,
        BlockPosition::Cartesian(CartesianPosition {
            x: 1.0,
            y: 0.0,
            z: 0.0,
        })
    );

    let mut invalid_jump = jump_channel;
    invalid_jump.blocks[1].interpolation_length_ns = Some(2_000_000_000);
    let jump_err = validate_channel_timeline(&invalid_jump);
    assert!(matches!(
        jump_err,
        Err(AdmBwfSpecError::BlockJumpPositionViolation { .. })
    ));
    Ok(())
}

#[test]
fn test_channel_budget_128_limit_and_514_bed_layout() -> Result<(), String> {
    assert_eq!(BedLayout::Atmos514.channel_count(), 10);
    assert_eq!(BedLayout::Atmos714.channel_count(), 12);

    let mut doc = AdmDocument::new();
    doc.insert_pack_format(AudioPackFormat {
        id: "AP_00031001".to_string(),
        name: "ObjectsPack".to_string(),
        type_definition: AdmTypeDefinition::Objects,
        bed_layout: None,
        channel_format_ids: Vec::new(),
        sub_pack_format_ids: Vec::new(),
    })
    .map_err(|e| e.to_string())?;
    doc.insert_stream_format(AudioStreamFormat {
        id: "AS_00031001".to_string(),
        name: "Stream".to_string(),
        format_label: "PCM".to_string(),
        channel_format_id: None,
        pack_format_id: Some("AP_00031001".to_string()),
        track_format_ids: vec!["AT_00031001_01".to_string()],
    })
    .map_err(|e| e.to_string())?;
    doc.insert_track_format(AudioTrackFormat {
        id: "AT_00031001_01".to_string(),
        name: "Track".to_string(),
        format_label: "PCM".to_string(),
        stream_format_id: "AS_00031001".to_string(),
    })
    .map_err(|e| e.to_string())?;

    for idx in 1..=129 {
        doc.insert_track_uid(AudioTrackUid {
            id: format!("ATU_{idx:08X}"),
            sample_rate_hz: 48_000,
            bit_depth: 24,
            track_format_id: "AT_00031001_01".to_string(),
            pack_format_id: "AP_00031001".to_string(),
        })
        .map_err(|e| e.to_string())?;
    }

    let err = validate_routing_and_channel_budget(&doc, max_adm_tracks_limit());
    assert!(matches!(
        err,
        Err(AdmBwfSpecError::ChannelBudgetExceeded {
            total_channels: 129,
            max_channels: 128,
            ..
        })
    ));
    Ok(())
}

#[test]
fn test_loudness_consistency_and_chinese_error_messages() -> Result<(), String> {
    let (mut doc, _chna) = build_sample_atmos_712_plus_object().map_err(|e| e.to_string())?;
    if let Some(prog) = doc.programmes.get_mut("APR_1001") {
        prog.loudness = Some(LoudnessMetadata {
            integrated_lufs: -16.0,
            loudness_range_lu: Some(6.0),
            max_true_peak_dbtp: Some(-0.5),
            max_momentary_lufs: Some(-12.0),
            max_short_term_lufs: Some(-14.0),
            dialogue_lufs: Some(-18.0),
        });
    }

    let atmos_err = validate_loudness_consistency(&doc, LoudnessDeliveryProfile::DolbyAtmosHome);
    match atmos_err {
        Err(err) => {
            let msg = err.to_string();
            assert!(msg.contains("杜比全景声"));
            assert!(msg.contains("-18.0"));
        }
        Ok(_) => return Err("预期杜比全景声响度超限应报错".to_string()),
    }

    let type_err = AdmTypeDefinition::from_type_code("AC_00090001", 0x0099);
    match type_err {
        Err(err) => assert!(err.to_string().contains("ITU-R BS.2076")),
        Ok(_) => return Err("预期无效通道类型码应报错".to_string()),
    }
    Ok(())
}
