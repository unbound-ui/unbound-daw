use super::*;

fn sample_metadata() -> Sd2DocumentMetadata {
    let mut extra = BTreeMap::new();
    extra.insert(1010, "录音棚母带".to_string());
    Sd2DocumentMetadata {
        format: Sd2AudioFormat {
            sample_rate: Sd2SampleRate {
                hz_integer: 48_000,
                hz_thousandths: 0,
            },
            bit_depth: Sd2BitDepth::Pcm24,
            channels: 2,
        },
        regions: vec![
            Sd2Region {
                region_id: 1,
                start_frame: 0,
                stop_frame: 48_000,
                synch_frame: 12_000,
                timestamp_ms_first: 0,
                timestamp_ms_second: 1_000,
                name: "Intro".to_string(),
            },
            Sd2Region {
                region_id: 2,
                start_frame: 48_000,
                stop_frame: 144_000,
                synch_frame: 96_000,
                timestamp_ms_first: 1_000,
                timestamp_ms_second: 3_000,
                name: "Chorus".to_string(),
            },
        ],
        markers: vec![
            Sd2Marker {
                marker_id: 10,
                frame_position: 24_000,
                label: "Verse".to_string(),
            },
            Sd2Marker {
                marker_id: 11,
                frame_position: 96_000,
                label: "Drop".to_string(),
            },
        ],
        extra_str_entries: extra,
        dd_rl_version: Some(1),
        dd_rl_resource_date: Some(1_700_000_000),
        dd_rl_next_region_id: Some(3),
    }
}

#[test]
fn roundtrip_raw_resource_fork_metadata() {
    let original = sample_metadata();
    let encoded = encode_sd2_resource_fork(&original);
    assert!(encoded.is_ok());
    let encoded = match encoded {
        Ok(v) => v,
        Err(_) => return,
    };
    let decoded = parse_sd2_metadata_from_bytes(&encoded);
    assert_eq!(decoded, Ok(original));
}

#[test]
fn roundtrip_apple_double_container() {
    let original = sample_metadata();
    let fork = match encode_sd2_resource_fork(&original) {
        Ok(v) => v,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    let ad = match encode_apple_double(&fork) {
        Ok(v) => v,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    let decoded = parse_sd2_metadata_from_bytes(&ad);
    assert_eq!(decoded, Ok(original));
}

#[test]
fn sample_rate_parsing_and_validation() {
    let sr_int = Sd2SampleRate::parse_str("44100");
    assert_eq!(sr_int.as_ref().map(|v| v.millihertz()), Ok(44_100_000));

    let sr_frac = Sd2SampleRate::parse_str("44100.125");
    assert_eq!(sr_frac.as_ref().map(|v| v.millihertz()), Ok(44_100_125));
    assert_eq!(
        sr_frac.as_ref().map(|v| v.to_sd2_string()),
        Ok("44100.1250".to_string())
    );
    assert_eq!(sr_int.as_ref().map(|v| v.is_standard_rate()), Ok(true));
    assert_eq!(sr_frac.as_ref().map(|v| v.is_standard_rate()), Ok(false));

    assert!(Sd2SampleRate::parse_str("1000").is_err());
    assert!(Sd2SampleRate::parse_str("900000").is_err());
    assert!(Sd2SampleRate::parse_str("48.0.0").is_err());
    assert!(Sd2SampleRate::parse_str("").is_err());
}

#[test]
fn bit_depth_and_channel_validation() {
    assert_eq!(Sd2BitDepth::from_bits(8), Ok(Sd2BitDepth::Pcm8));
    assert_eq!(Sd2BitDepth::from_bits(16), Ok(Sd2BitDepth::Pcm16));
    assert_eq!(Sd2BitDepth::from_bits(24), Ok(Sd2BitDepth::Pcm24));
    assert_eq!(Sd2BitDepth::from_bits(32), Ok(Sd2BitDepth::Pcm32));
    assert!(Sd2BitDepth::from_bits(12).is_err());
    assert!(Sd2BitDepth::parse_sample_size_str("5").is_err());

    let sr = match Sd2SampleRate::from_hz_int(48_000) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!(Sd2AudioFormat::new(sr, Sd2BitDepth::Pcm16, 0).is_err());
    assert!(Sd2AudioFormat::new(sr, Sd2BitDepth::Pcm16, 257).is_err());
    assert_eq!(
        Sd2AudioFormat::new(sr, Sd2BitDepth::Pcm24, 2).map(|f| f.frame_size_bytes()),
        Ok(6)
    );
}

#[test]
fn validate_metadata_reports_warnings_and_duration() {
    let mut meta = sample_metadata();
    meta.regions[0].synch_frame = 60_000;
    meta.regions[1].stop_frame = 200_000;
    meta.markers[1].frame_position = 180_000;

    let report = validate_metadata(&meta, Some(144_000 * 6));
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.total_frames, Some(144_000));
        assert_eq!(r.duration_ms, Some(3_000));
        assert_eq!(r.warnings.len(), 3);
    }

    let misaligned = validate_metadata(&meta, Some(144_000 * 6 + 1));
    assert!(matches!(
        misaligned,
        Err(Sd2SpecError::DataForkMisaligned { .. })
    ));
}

#[test]
fn rejects_corrupt_header_and_duplicate_ids() {
    assert!(matches!(
        parse_resource_fork(&[0u8; 8]),
        Err(Sd2SpecError::BufferTooShort { .. })
    ));

    let mut bad_ddrl = Vec::new();
    bad_ddrl.extend_from_slice(&1u16.to_be_bytes());
    bad_ddrl.extend_from_slice(&18u32.to_be_bytes());
    bad_ddrl.extend_from_slice(&56u32.to_be_bytes());
    bad_ddrl.extend_from_slice(&0u32.to_be_bytes());
    bad_ddrl.extend_from_slice(&2u32.to_be_bytes());
    for _ in 0..2 {
        bad_ddrl.extend_from_slice(&7u32.to_be_bytes());
        bad_ddrl.extend_from_slice(&0u32.to_be_bytes());
        bad_ddrl.extend_from_slice(&100u32.to_be_bytes());
        bad_ddrl.extend_from_slice(&0u32.to_be_bytes());
        bad_ddrl.extend_from_slice(&0u32.to_be_bytes());
        bad_ddrl.extend_from_slice(&0u32.to_be_bytes());
        let mut slot = [0u8; 32];
        slot[0] = 1;
        slot[1] = b'A';
        bad_ddrl.extend_from_slice(&slot);
    }
    assert!(matches!(
        parse_ddrl_regions(&bad_ddrl),
        Err(Sd2SpecError::DuplicateRegionId { region_id: 7 })
    ));

    let mut bad_range = bad_ddrl[..18 + 56].to_vec();
    bad_range[18 + 4..18 + 8].copy_from_slice(&200u32.to_be_bytes());
    bad_range[18 + 8..18 + 12].copy_from_slice(&100u32.to_be_bytes());
    assert!(matches!(
        parse_ddrl_regions(&bad_range),
        Err(Sd2SpecError::InvalidRegionRange {
            region_id: 7,
            start_frame: 200,
            stop_frame: 100
        })
    ));
}
