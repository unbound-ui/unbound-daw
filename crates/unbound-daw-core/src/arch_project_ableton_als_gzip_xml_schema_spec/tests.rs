use super::*;

fn build_gzip_bytes(flags: u8, extra: &[u8], name: Option<&str>, isize_val: u32) -> Vec<u8> {
    let mut buf = vec![0x1f, 0x8b, 0x08, flags, 0x78, 0x56, 0x34, 0x12, 0x00, 0x03];
    if flags & 0x04 != 0 {
        let len = extra.len() as u16;
        buf.extend_from_slice(&len.to_le_bytes());
        buf.extend_from_slice(extra);
    }
    if let Some(file_name) = name {
        buf.extend_from_slice(file_name.as_bytes());
        buf.push(0);
    }
    if flags & 0x02 != 0 {
        buf.extend_from_slice(&[0xaa, 0xbb]);
    }
    buf.extend_from_slice(&[0x03, 0x00]);
    buf.extend_from_slice(&[0x11, 0x22, 0x33, 0x44]);
    buf.extend_from_slice(&isize_val.to_le_bytes());
    buf
}

#[test]
fn gzip_header_and_envelope_valid() {
    let raw = build_gzip_bytes(0x08 | 0x04 | 0x02, b"ab", Some("demo.als"), 4096);
    let result = validate_gzip_envelope(&raw, default_max_isize_bytes());
    assert!(result.is_ok());
    if let Ok((header, isize_val)) = result {
        assert_eq!(header.extra_len, Some(2));
        assert_eq!(header.original_name.as_deref(), Some("demo.als"));
        assert!(header.has_header_crc);
        assert_eq!(header.mtime, 0x1234_5678);
        assert_eq!(isize_val, 4096);
    }
}

#[test]
fn gzip_rejects_bad_magic_and_method() {
    assert_eq!(parse_gzip_header(&[]), Err(AlsSchemaError::EmptyPayload));
    let mut bad_magic = build_gzip_bytes(0, &[], None, 128);
    bad_magic[0] = 0x50;
    assert_eq!(
        parse_gzip_header(&bad_magic),
        Err(AlsSchemaError::InvalidGzipMagic {
            found: [0x50, 0x8b]
        })
    );
    let mut bad_method = build_gzip_bytes(0, &[], None, 128);
    bad_method[2] = 0x09;
    assert_eq!(
        parse_gzip_header(&bad_method),
        Err(AlsSchemaError::UnsupportedCompressionMethod { method: 0x09 })
    );
}

#[test]
fn gzip_rejects_oversized_trailer() {
    let raw = build_gzip_bytes(0, &[], None, 2048);
    assert_eq!(
        validate_gzip_envelope(&raw, 1024),
        Err(AlsSchemaError::InvalidTrailerSize {
            declared_isize: 2048,
            max_allowed: 1024,
        })
    );
}

#[test]
fn project_header_parses_modern_and_legacy_versions() {
    let modern = r#"<Ableton MajorVersion="5" MinorVersion="12.0_12050" SchemaChangeCount="4" Creator="Ableton Live 12.0" Revision="abc123">"#;
    let parsed = parse_als_project_header(modern);
    assert_eq!(
        parsed,
        Ok(AlsProjectHeader {
            major_version: 5,
            minor_version: "12.0_12050".to_string(),
            schema_change_count: 4,
            creator: "Ableton Live 12.0".to_string(),
            revision: Some("abc123".to_string()),
            compatibility_tier: AlsCompatibilityTier::Modern,
        })
    );

    let legacy = r#"<Ableton MajorVersion="4" MinorVersion="9.7_320" SchemaChangeCount="2" Creator="Ableton Live 9.7"/>"#;
    let legacy_res = parse_als_project_header(legacy);
    assert!(matches!(
        legacy_res,
        Ok(AlsProjectHeader {
            compatibility_tier: AlsCompatibilityTier::Legacy,
            revision: None,
            ..
        })
    ));

    let unsupported = r#"<Ableton MajorVersion="2" MinorVersion="6.0" SchemaChangeCount="1" Creator="Ableton Live 6"/>"#;
    assert_eq!(
        parse_als_project_header(unsupported),
        Err(AlsSchemaError::UnsupportedMajorVersion {
            version: "2".to_string()
        })
    );
}

#[test]
fn track_device_chain_validation_checks_duplicates_and_groups() {
    let valid_tracks = vec![
        AlsTrackSpec {
            track_id: 1,
            name: "Drums Bus".to_string(),
            kind: AlsTrackKind::GroupTrack,
            group_id: None,
            muted: false,
            soloed: false,
            devices: vec![AlsDeviceNode {
                device_id: 10,
                name: "Glue Compressor".to_string(),
                kind: AlsDeviceKind::AudioEffect,
                enabled: true,
                wet_dry: 0.5,
            }],
        },
        AlsTrackSpec {
            track_id: 2,
            name: "Kick".to_string(),
            kind: AlsTrackKind::AudioTrack,
            group_id: Some(1),
            muted: false,
            soloed: false,
            devices: vec![AlsDeviceNode {
                device_id: 20,
                name: "EQ Eight".to_string(),
                kind: AlsDeviceKind::AudioEffect,
                enabled: true,
                wet_dry: 1.0,
            }],
        },
    ];
    let summary = validate_track_device_chains(&valid_tracks);
    assert!(summary.is_ok());
    if let Ok(s) = summary {
        assert_eq!(s.total_tracks, 2);
        assert_eq!(s.total_devices, 2);
        assert_eq!(s.tracks_by_kind.get(&AlsTrackKind::GroupTrack), Some(&1));
        assert_eq!(s.devices_by_kind.get(&AlsDeviceKind::AudioEffect), Some(&2));
    }

    let missing_group = vec![AlsTrackSpec {
        track_id: 3,
        name: "Bass".to_string(),
        kind: AlsTrackKind::MidiTrack,
        group_id: Some(99),
        muted: false,
        soloed: false,
        devices: vec![],
    }];
    assert_eq!(
        validate_track_device_chains(&missing_group),
        Err(AlsSchemaError::UnknownTrackId { track_id: 99 })
    );
}

#[test]
fn sample_ref_normalizes_and_rejects_traversal() {
    let rel = AlsSampleRef {
        sample_id: "s1".to_string(),
        raw_path: r".\Samples\Imported\\kick.WAV".to_string(),
        is_external: false,
    };
    assert_eq!(
        parse_and_validate_sample_ref(&rel),
        Ok(NormalizedSampleRef {
            sample_id: "s1".to_string(),
            normalized_path: "Samples/Imported/kick.WAV".to_string(),
            kind: SamplePathKind::RelativeToProject,
            extension: "wav".to_string(),
            is_external: false,
        })
    );

    let traversal = AlsSampleRef {
        sample_id: "s2".to_string(),
        raw_path: "Samples/../../secret.wav".to_string(),
        is_external: false,
    };
    assert_eq!(
        parse_and_validate_sample_ref(&traversal),
        Err(AlsSchemaError::PathTraversalDetected {
            path: "Samples/../../secret.wav".to_string()
        })
    );

    let bad_ext = AlsSampleRef {
        sample_id: "s3".to_string(),
        raw_path: "/opt/audio/note.txt".to_string(),
        is_external: true,
    };
    assert_eq!(
        parse_and_validate_sample_ref(&bad_ext),
        Err(AlsSchemaError::InvalidSampleExtension {
            path: "/opt/audio/note.txt".to_string(),
            extension: "txt".to_string(),
        })
    );
}

#[test]
fn end_to_end_als_xml_validation() {
    let xml = r#"
<Ableton MajorVersion="5" MinorVersion="12.1_12100" SchemaChangeCount="5" Creator="Ableton Live 12.1" Revision="r1">
  <LiveSet>
    <Tempo><Manual Value="128.0"/></Tempo>
    <GroupTrack Id="10" Name="Synths"/>
    <MidiTrack Id="11" Name="Lead" GroupId="10"/>
    <FileRef>
      <RelativePath Value="Samples/Recorded/lead_01.wav"/>
    </FileRef>
    <FileRef>
      <Path Value="C:\AudioLib\pad.aiff"/>
    </FileRef>
  </LiveSet>
</Ableton>
"#;
    let report = validate_als_xml(xml);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.tempo_bpm, Some(128.0));
        assert_eq!(r.chain_summary.total_tracks, 2);
        assert_eq!(r.samples.by_id.len(), 2);
        assert_eq!(r.samples.external_ids.len(), 1);
        assert!(r.samples.unique_extensions.contains("wav"));
        assert!(r.samples.unique_extensions.contains("aiff"));
    }
}

#[test]
fn error_messages_are_chinese() {
    let msg = AlsSchemaError::EmptyPayload.to_string();
    assert!(!msg.is_empty());
    assert!(msg.contains("工程文件"));
}
