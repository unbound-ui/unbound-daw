use super::*;

fn build_sample_spec() -> Result<Bw64AdmSpec, AdmSpecError> {
    let mut spec = Bw64AdmSpec::new(48_000, 24, 4)?;
    let ch = AdmChannelFormat {
        channel_format_id: "AC_00031001".to_string(),
        name: "主唱对象".to_string(),
        type_definition: AdmTypeDefinition::Objects,
        blocks: vec![
            AdmBlockFormat {
                block_format_id: "AB_00031001_0001".to_string(),
                start_ns: 0,
                duration_ns: 1_000_000_000,
                position: CartesianPosition::new(-500, 200, 0)?,
                gain_millidb: 0,
                divergence_permille: 0,
                jump_position: true,
                interpolation_ns: 0,
            },
            AdmBlockFormat {
                block_format_id: "AB_00031001_0002".to_string(),
                start_ns: 1_000_000_000,
                duration_ns: 1_000_000_000,
                position: CartesianPosition::new(500, 200, 400)?,
                gain_millidb: -6000,
                divergence_permille: 200,
                jump_position: false,
                interpolation_ns: 1_000_000_000,
            },
        ],
    };
    spec.register_channel_format(ch)?;
    spec.register_pack_format(AdmPackFormat {
        pack_format_id: "AP_00031001".to_string(),
        name: "主唱包".to_string(),
        type_definition: AdmTypeDefinition::Objects,
        channel_format_ids: vec!["AC_00031001".to_string()],
    })?;
    spec.register_chna_entry(ChnaAudioId {
        track_index: 1,
        audio_track_uid: "ATU_00000001".to_string(),
        audio_track_format_id: "AT_00031001_01".to_string(),
        audio_pack_format_id: "AP_00031001".to_string(),
    })?;
    spec.register_object(AdmAudioObject {
        object_id: "AO_1001".to_string(),
        name: "Lead & Backing <1>".to_string(),
        start_ns: 0,
        duration_ns: 2_000_000_000,
        pack_format_id: "AP_00031001".to_string(),
        track_uid_refs: vec!["ATU_00000001".to_string()],
        gain_millidb: -1500,
        mute: false,
        interact_enabled: true,
    })?;
    Ok(spec)
}

#[test]
fn valid_spec_resolves_track_channel_mapping_and_report() -> Result<(), AdmSpecError> {
    let spec = build_sample_spec()?;
    let mappings = spec.resolve_track_channel_map()?;
    assert_eq!(mappings.len(), 1);
    assert_eq!(mappings[0].track_index, 1);
    assert_eq!(mappings[0].channel_slot_zero_based, 0);
    assert_eq!(mappings[0].object_id.as_deref(), Some("AO_1001"));
    assert_eq!(
        mappings[0].channel_format_id.as_deref(),
        Some("AC_00031001")
    );

    let index = spec.build_channel_slot_index()?;
    assert!(index.contains_key(&0));

    let report = spec.summarize_mapping_report()?;
    assert_eq!(report.total_channels, 4);
    assert_eq!(report.chna_entry_count, 1);
    assert_eq!(report.unique_track_uids, 1);
    assert_eq!(report.object_count, 1);
    assert_eq!(report.pack_format_count, 1);
    assert_eq!(report.channel_format_count, 1);
    assert_eq!(report.total_block_count, 2);
    assert!(!report.requires_ds64);
    Ok(())
}

#[test]
fn trajectory_sampling_handles_jump_interpolation_and_outside() -> Result<(), AdmSpecError> {
    let spec = build_sample_spec()?;
    let first = spec.sample_object_trajectory("AC_00031001", 500_000_000)?;
    let Some(s1) = first else {
        return Err(AdmSpecError::InvalidChnaPayload {
            detail: "预期命中首段轨迹".to_string(),
        });
    };
    assert_eq!(s1.position, CartesianPosition::new(-500, 200, 0)?);
    assert!(s1.is_jump);

    let mid = spec.sample_object_trajectory("AC_00031001", 1_500_000_000)?;
    let Some(s2) = mid else {
        return Err(AdmSpecError::InvalidChnaPayload {
            detail: "预期命中插值中点轨迹".to_string(),
        });
    };
    assert_eq!(s2.position, CartesianPosition::new(0, 200, 200)?);
    assert_eq!(s2.gain_millidb, -3000);
    assert_eq!(s2.divergence_permille, 100);
    assert!(!s2.is_jump);

    let outside = spec.sample_object_trajectory("AC_00031001", 2_500_000_000)?;
    assert!(outside.is_none());
    Ok(())
}

#[test]
fn chna_binary_round_trip_and_invalid_payloads() -> Result<(), AdmSpecError> {
    let spec = build_sample_spec()?;
    let encoded = spec.encode_chna_payload()?;
    assert_eq!(encoded.len(), 44);
    assert_eq!(estimate_chna_payload_bytes(1)?, 44);

    let decoded = parse_chna_payload(&encoded)?;
    assert_eq!(decoded, spec.chna_entries);

    assert!(parse_chna_payload(&[1, 2]).is_err());
    assert!(parse_chna_payload(&[0, 0, 0, 0, 1, 2, 3]).is_err());
    Ok(())
}

#[test]
fn axml_summary_escapes_xml_special_characters() -> Result<(), AdmSpecError> {
    let spec = build_sample_spec()?;
    let xml = spec.build_axml_summary()?;
    assert!(xml.contains("Lead &amp; Backing &lt;1&gt;"));
    assert!(xml.contains("<audioObjectID>").not_or_false());
    assert!(xml.contains("audioObjectID=\"AO_1001\""));
    assert!(xml.contains("audioPackFormatID=\"AP_00031001\""));
    assert!(xml.contains("audioChannelFormatID=\"AC_00031001\""));
    Ok(())
}

trait BoolAssertExt {
    fn not_or_false(self) -> bool;
}

impl BoolAssertExt for bool {
    fn not_or_false(self) -> bool {
        !self
    }
}

#[test]
fn validation_rejects_duplicates_bounds_and_missing_refs() -> Result<(), AdmSpecError> {
    assert!(Bw64AdmSpec::new(22_050, 24, 2).is_err());
    assert!(Bw64AdmSpec::new(48_000, 12, 2).is_err());
    assert!(Bw64AdmSpec::new(48_000, 24, 0).is_err());
    assert!(CartesianPosition::new(1001, 0, 0).is_err());

    let mut spec = build_sample_spec()?;
    let dup_entry = spec.chna_entries[0].clone();
    assert!(spec.register_chna_entry(dup_entry).is_err());

    let bad_obj = AdmAudioObject {
        object_id: "AO_1002".to_string(),
        name: "缺失引用对象".to_string(),
        start_ns: 0,
        duration_ns: 1000,
        pack_format_id: "AP_00031001".to_string(),
        track_uid_refs: vec!["ATU_99999999".to_string()],
        gain_millidb: 0,
        mute: false,
        interact_enabled: false,
    };
    spec.register_object(bad_obj)?;
    assert!(spec.validate_all().is_err());

    let msg = AdmSpecError::UnknownTrackUid {
        audio_track_uid: "ATU_99999999".to_string(),
    }
    .to_string();
    assert!(msg.contains("未登记的轨道 UID"));
    Ok(())
}

#[test]
fn validation_rejects_overlapping_and_out_of_order_blocks() {
    let overlapping = AdmChannelFormat {
        channel_format_id: "AC_00031002".to_string(),
        name: "重叠测试".to_string(),
        type_definition: AdmTypeDefinition::Objects,
        blocks: vec![
            AdmBlockFormat {
                block_format_id: "AB_00031002_0001".to_string(),
                start_ns: 0,
                duration_ns: 500,
                position: CartesianPosition {
                    x_mp: 0,
                    y_mp: 0,
                    z_mp: 0,
                },
                gain_millidb: 0,
                divergence_permille: 0,
                jump_position: true,
                interpolation_ns: 0,
            },
            AdmBlockFormat {
                block_format_id: "AB_00031002_0002".to_string(),
                start_ns: 400,
                duration_ns: 500,
                position: CartesianPosition {
                    x_mp: 100,
                    y_mp: 0,
                    z_mp: 0,
                },
                gain_millidb: 0,
                divergence_permille: 0,
                jump_position: false,
                interpolation_ns: 0,
            },
        ],
    };
    assert!(matches!(
        overlapping.validate(),
        Err(AdmSpecError::OverlappingBlockWindow { .. })
    ));

    let out_of_order = AdmChannelFormat {
        channel_format_id: "AC_00031003".to_string(),
        name: "乱序测试".to_string(),
        type_definition: AdmTypeDefinition::Objects,
        blocks: vec![
            AdmBlockFormat {
                block_format_id: "AB_00031003_0001".to_string(),
                start_ns: 500,
                duration_ns: 100,
                position: CartesianPosition {
                    x_mp: 0,
                    y_mp: 0,
                    z_mp: 0,
                },
                gain_millidb: 0,
                divergence_permille: 0,
                jump_position: true,
                interpolation_ns: 0,
            },
            AdmBlockFormat {
                block_format_id: "AB_00031003_0002".to_string(),
                start_ns: 100,
                duration_ns: 100,
                position: CartesianPosition {
                    x_mp: 0,
                    y_mp: 0,
                    z_mp: 0,
                },
                gain_millidb: 0,
                divergence_permille: 0,
                jump_position: false,
                interpolation_ns: 0,
            },
        ],
    };
    assert!(matches!(
        out_of_order.validate(),
        Err(AdmSpecError::OutOfOrderBlockWindow { .. })
    ));
}

#[test]
fn ds64_threshold_check_matches_u32_max() -> Result<(), AdmSpecError> {
    assert!(!estimate_bw64_ds64_required(u64::from(u32::MAX) - 10, 9)?);
    assert!(estimate_bw64_ds64_required(u64::from(u32::MAX) - 10, 10)?);
    assert!(estimate_bw64_ds64_required(u64::from(u32::MAX), 0)?);
    Ok(())
}
