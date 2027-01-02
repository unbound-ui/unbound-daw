use super::{
    AlsDeviceBranch, AlsDeviceKind, AlsDeviceNode, AlsProjectDocument, AlsSceneNode,
    AlsSchemaHeader, AlsSpecError, AlsTimeSignature, AlsTrackKind, AlsTrackNode, AlsXmlLimits,
    GzipEnvelopeLimits, parse_gzip_envelope_header, validate_als_gzip_and_project,
    validate_and_index_als_project, validate_schema_header, validate_time_signature,
};

fn build_gzip_sample(
    flags: u8,
    extra: Option<&[u8]>,
    fname: Option<&[u8]>,
    comment: Option<&[u8]>,
    hcrc: Option<u16>,
    payload: &[u8],
    crc32: u32,
    isize_val: u32,
) -> Vec<u8> {
    let mut out = vec![0x1F, 0x8B, 0x08, flags, 0x10, 0x20, 0x30, 0x40, 0x02, 0x03];
    if let Some(ext) = extra {
        out.extend_from_slice(&(ext.len() as u16).to_le_bytes());
        out.extend_from_slice(ext);
    }
    if let Some(name) = fname {
        out.extend_from_slice(name);
        out.push(0);
    }
    if let Some(cmt) = comment {
        out.extend_from_slice(cmt);
        out.push(0);
    }
    if let Some(crc) = hcrc {
        out.extend_from_slice(&crc.to_le_bytes());
    }
    out.extend_from_slice(payload);
    out.extend_from_slice(&crc32.to_le_bytes());
    out.extend_from_slice(&isize_val.to_le_bytes());
    out
}

fn build_valid_project() -> AlsProjectDocument {
    AlsProjectDocument {
        schema: AlsSchemaHeader {
            major_version: 5,
            minor_version: String::from("12.0_12049"),
            schema_change_count: 3,
            creator: String::from("Ableton Live 12.1"),
            revision: Some(String::from("a1b2c3d4")),
        },
        next_pointee_id: 200,
        tempo_bpm: 124.0,
        time_signature: AlsTimeSignature {
            numerator: 4,
            denominator: 4,
        },
        tracks: vec![
            AlsTrackNode {
                track_id: 1,
                pointee_id: 10,
                kind: AlsTrackKind::GroupTrack,
                name: String::from("Synth Bus"),
                color_index: 12,
                group_id: None,
                is_folded: false,
                send_count: 1,
                devices: vec![AlsDeviceNode {
                    device_id: 1,
                    pointee_id: 20,
                    kind: AlsDeviceKind::AudioEffect,
                    class_name: String::from("GlueCompressor"),
                    display_name: String::from("Glue Compressor"),
                    is_on: true,
                    branches: Vec::new(),
                }],
            },
            AlsTrackNode {
                track_id: 2,
                pointee_id: 11,
                kind: AlsTrackKind::MidiTrack,
                name: String::from("Lead Synth"),
                color_index: 25,
                group_id: Some(1),
                is_folded: false,
                send_count: 1,
                devices: vec![
                    AlsDeviceNode {
                        device_id: 1,
                        pointee_id: 21,
                        kind: AlsDeviceKind::MidiEffect,
                        class_name: String::from("MidiArpeggiator"),
                        display_name: String::from("Arpeggiator"),
                        is_on: true,
                        branches: Vec::new(),
                    },
                    AlsDeviceNode {
                        device_id: 2,
                        pointee_id: 22,
                        kind: AlsDeviceKind::InstrumentRack,
                        class_name: String::from("InstrumentGroupDevice"),
                        display_name: String::from("Lead Rack"),
                        is_on: true,
                        branches: vec![AlsDeviceBranch {
                            branch_id: 100,
                            name: String::from("Layer A"),
                            is_muted: false,
                            devices: vec![
                                AlsDeviceNode {
                                    device_id: 1,
                                    pointee_id: 23,
                                    kind: AlsDeviceKind::Instrument,
                                    class_name: String::from("UltraAnalog"),
                                    display_name: String::from("Analog"),
                                    is_on: true,
                                    branches: Vec::new(),
                                },
                                AlsDeviceNode {
                                    device_id: 2,
                                    pointee_id: 24,
                                    kind: AlsDeviceKind::AudioEffect,
                                    class_name: String::from("Eq8"),
                                    display_name: String::from("EQ Eight"),
                                    is_on: true,
                                    branches: Vec::new(),
                                },
                            ],
                        }],
                    },
                    AlsDeviceNode {
                        device_id: 3,
                        pointee_id: 25,
                        kind: AlsDeviceKind::AudioEffect,
                        class_name: String::from("Reverb"),
                        display_name: String::from("Reverb"),
                        is_on: true,
                        branches: Vec::new(),
                    },
                ],
            },
            AlsTrackNode {
                track_id: 3,
                pointee_id: 12,
                kind: AlsTrackKind::ReturnTrack,
                name: String::from("A-Reverb"),
                color_index: 40,
                group_id: None,
                is_folded: false,
                send_count: 1,
                devices: vec![AlsDeviceNode {
                    device_id: 1,
                    pointee_id: 26,
                    kind: AlsDeviceKind::AudioEffect,
                    class_name: String::from("HybridReverb"),
                    display_name: String::from("Hybrid Reverb"),
                    is_on: true,
                    branches: Vec::new(),
                }],
            },
            AlsTrackNode {
                track_id: 4,
                pointee_id: 13,
                kind: AlsTrackKind::MasterTrack,
                name: String::from("Main"),
                color_index: 0,
                group_id: None,
                is_folded: false,
                send_count: 0,
                devices: vec![AlsDeviceNode {
                    device_id: 1,
                    pointee_id: 27,
                    kind: AlsDeviceKind::AudioEffect,
                    class_name: String::from("Limiter"),
                    display_name: String::from("Limiter"),
                    is_on: true,
                    branches: Vec::new(),
                }],
            },
        ],
        scenes: vec![
            AlsSceneNode {
                scene_id: 0,
                name: String::from("Intro"),
                tempo_override_hundredths: Some(12400),
            },
            AlsSceneNode {
                scene_id: 1,
                name: String::from("Drop"),
                tempo_override_hundredths: None,
            },
        ],
    }
}

#[test]
fn gzip_envelope_valid_with_optional_fields() -> Result<(), String> {
    let flags = 0x04 | 0x08 | 0x10 | 0x02;
    let payload = [0xED, 0xC1, 0x01, 0x0D, 0x00, 0x00, 0x00, 0xC2];
    let bytes = build_gzip_sample(
        flags,
        Some(&[0x41, 0x4C, 0x01, 0x00]),
        Some(b"demo.als"),
        Some(b"ableton"),
        Some(0xABCD),
        &payload,
        0x11223344,
        256,
    );
    let info = parse_gzip_envelope_header(&bytes, &GzipEnvelopeLimits::standard())
        .map_err(|e| e.to_string())?;
    assert_eq!(info.flags, flags);
    assert_eq!(info.compressed_payload_bytes, payload.len());
    assert_eq!(info.original_filename.as_deref(), Some("demo.als"));
    assert_eq!(info.comment.as_deref(), Some("ableton"));
    assert_eq!(info.header_crc16, Some(0xABCD));
    assert_eq!(info.trailer_crc32, 0x11223344);
    assert_eq!(info.trailer_isize, 256);
    Ok(())
}

#[test]
fn gzip_envelope_rejects_bad_magic_and_bomb_ratio() {
    let bad = vec![
        0x50, 0x4B, 0x03, 0x04, 0, 0, 0, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8,
    ];
    let err = parse_gzip_envelope_header(&bad, &GzipEnvelopeLimits::standard());
    assert!(matches!(
        err,
        Err(AlsSpecError::GzipInvalidMagic {
            first: 0x50,
            second: 0x4B
        })
    ));

    let bomb = build_gzip_sample(0x00, None, None, None, None, &[0x01, 0x02], 0, 10_000);
    let limits = GzipEnvelopeLimits {
        max_compressed_bytes: 1024,
        max_uncompressed_bytes: 1_000_000,
        max_expansion_ratio: 50,
    };
    let bomb_err = parse_gzip_envelope_header(&bomb, &limits);
    assert!(matches!(
        bomb_err,
        Err(AlsSpecError::GzipExpansionRatioExceeded { .. })
    ));
}

#[test]
fn valid_project_and_combined_pipeline_index_correctly() -> Result<(), String> {
    let doc = build_valid_project();
    let gzip_bytes = build_gzip_sample(
        0x08,
        None,
        Some(b"set.als"),
        None,
        None,
        &[1, 2, 3, 4],
        9,
        120,
    );
    let (gzip_info, report) = validate_als_gzip_and_project(
        &gzip_bytes,
        &GzipEnvelopeLimits::standard(),
        &doc,
        &AlsXmlLimits::standard(),
    )
    .map_err(|e| e.to_string())?;

    assert_eq!(gzip_info.original_filename.as_deref(), Some("set.als"));
    assert_eq!(report.total_tracks, 4);
    assert_eq!(report.total_devices, 8);
    assert_eq!(report.total_scenes, 2);
    assert_eq!(report.total_pointees, 12);
    assert_eq!(report.max_observed_group_depth, 1);
    assert_eq!(report.max_observed_rack_depth, 1);
    assert_eq!(report.next_pointee_id_headroom, 172);
    assert_eq!(
        report.track_counts_by_kind.get(&AlsTrackKind::MidiTrack),
        Some(&1)
    );
    assert_eq!(
        report
            .device_counts_by_kind
            .get(&AlsDeviceKind::AudioEffect),
        Some(&5)
    );
    let nested_entry = report
        .device_index_by_pointee
        .get(&23)
        .ok_or_else(|| String::from("缺少预期嵌套设备索引"))?;
    assert_eq!(nested_entry.rack_depth, 1);
    assert_eq!(
        nested_entry.canonical_path,
        "track[1]:2>dev[1]:2>branch[0]:100>dev[0]:1"
    );
    Ok(())
}

#[test]
fn schema_header_and_time_signature_validation() {
    let bad_header = AlsSchemaHeader {
        major_version: 2,
        minor_version: String::from("12.0"),
        schema_change_count: 1,
        creator: String::from("Ableton Live 12"),
        revision: None,
    };
    assert_eq!(
        validate_schema_header(&bad_header),
        Err(AlsSpecError::InvalidMajorVersion { version: 2 })
    );

    let bad_rev = AlsSchemaHeader {
        major_version: 5,
        minor_version: String::from("12.0"),
        schema_change_count: 1,
        creator: String::from("Ableton Live 12"),
        revision: Some(String::from("xyz-invalid")),
    };
    assert!(matches!(
        validate_schema_header(&bad_rev),
        Err(AlsSpecError::InvalidRevision { .. })
    ));

    assert_eq!(
        validate_time_signature(AlsTimeSignature {
            numerator: 4,
            denominator: 3,
        }),
        Err(AlsSpecError::InvalidTimeSignature {
            numerator: 4,
            denominator: 3,
        })
    );
}

#[test]
fn rejects_duplicate_and_out_of_bound_pointee_id() {
    let mut dup_doc = build_valid_project();
    dup_doc.tracks[0].devices[0].pointee_id = 10;
    assert_eq!(
        validate_and_index_als_project(&dup_doc, &AlsXmlLimits::standard()),
        Err(AlsSpecError::DuplicatePointeeId { pointee_id: 10 })
    );

    let mut oob_doc = build_valid_project();
    oob_doc.next_pointee_id = 25;
    assert_eq!(
        validate_and_index_als_project(&oob_doc, &AlsXmlLimits::standard()),
        Err(AlsSpecError::PointeeIdOutOfBound {
            pointee_id: 25,
            next_pointee_id: 25,
        })
    );
}

#[test]
fn rejects_group_cycle_and_forbidden_return_grouping() {
    let mut cycle_doc = build_valid_project();
    cycle_doc.tracks.push(AlsTrackNode {
        track_id: 9,
        pointee_id: 50,
        kind: AlsTrackKind::GroupTrack,
        name: String::from("Group B"),
        color_index: 5,
        group_id: Some(1),
        is_folded: false,
        send_count: 1,
        devices: Vec::new(),
    });
    cycle_doc.tracks[0].group_id = Some(9);
    assert!(matches!(
        validate_and_index_als_project(&cycle_doc, &AlsXmlLimits::standard()),
        Err(AlsSpecError::GroupCycleDetected { .. })
    ));

    let mut ret_doc = build_valid_project();
    ret_doc.tracks[2].group_id = Some(1);
    assert_eq!(
        validate_and_index_als_project(&ret_doc, &AlsXmlLimits::standard()),
        Err(AlsSpecError::ForbiddenTrackGrouping {
            track_id: 3,
            kind: AlsTrackKind::ReturnTrack,
        })
    );
}

#[test]
fn rejects_invalid_signal_flow_and_incompatible_devices() {
    let mut order_doc = build_valid_project();
    order_doc.tracks[1].devices.push(AlsDeviceNode {
        device_id: 99,
        pointee_id: 99,
        kind: AlsDeviceKind::MidiEffect,
        class_name: String::from("MidiChord"),
        display_name: String::from("Chord"),
        is_on: true,
        branches: Vec::new(),
    });
    assert!(matches!(
        validate_and_index_als_project(&order_doc, &AlsXmlLimits::standard()),
        Err(AlsSpecError::InvalidSignalFlowOrder {
            track_id: 2,
            device_id: 99,
            ..
        })
    ));

    let mut audio_doc = build_valid_project();
    audio_doc.tracks[0].devices.push(AlsDeviceNode {
        device_id: 88,
        pointee_id: 88,
        kind: AlsDeviceKind::Instrument,
        class_name: String::from("Operator"),
        display_name: String::from("Operator"),
        is_on: true,
        branches: Vec::new(),
    });
    assert_eq!(
        validate_and_index_als_project(&audio_doc, &AlsXmlLimits::standard()),
        Err(AlsSpecError::IncompatibleDeviceInTrack {
            track_id: 1,
            device_id: 88,
            track_kind: AlsTrackKind::GroupTrack,
            device_kind: AlsDeviceKind::Instrument,
        })
    );
}

#[test]
fn rejects_rack_depth_exceeded_and_non_rack_branches() {
    let mut non_rack_doc = build_valid_project();
    non_rack_doc.tracks[0].devices[0]
        .branches
        .push(AlsDeviceBranch {
            branch_id: 1,
            name: String::from("Illegal"),
            is_muted: false,
            devices: Vec::new(),
        });
    assert_eq!(
        validate_and_index_als_project(&non_rack_doc, &AlsXmlLimits::standard()),
        Err(AlsSpecError::UnexpectedDeviceBranches {
            track_id: 1,
            device_id: 1,
            kind: AlsDeviceKind::AudioEffect,
        })
    );

    let doc = build_valid_project();
    let mut tight_limits = AlsXmlLimits::standard();
    tight_limits.max_rack_depth = 1;
    let mut deep_doc = doc;
    deep_doc.tracks[1].devices[1].branches[0].devices[1] = AlsDeviceNode {
        device_id: 2,
        pointee_id: 24,
        kind: AlsDeviceKind::AudioEffectRack,
        class_name: String::from("AudioEffectGroupDevice"),
        display_name: String::from("Nested FX Rack"),
        is_on: true,
        branches: Vec::new(),
    };
    assert_eq!(
        validate_and_index_als_project(&deep_doc, &tight_limits),
        Err(AlsSpecError::RackDepthExceeded {
            track_id: 2,
            device_id: 2,
            depth: 2,
            limit: 1,
        })
    );
}

#[test]
fn error_messages_are_simplified_chinese() {
    let err = AlsSpecError::GzipEmptyPayload;
    assert!(err.to_string().contains("载荷为空"));
    let err2 = AlsSpecError::InvalidMasterTrackCount { actual: 0 };
    assert!(err2.to_string().contains("主输出轨道数量"));
}
