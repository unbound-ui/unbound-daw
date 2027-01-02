use super::*;

fn sample_str_items(
    size: &str,
    rate: &str,
    channels: &str,
) -> Result<Vec<Sd2ResourceItem>, Sd2Error> {
    Ok(vec![
        Sd2ResourceItem {
            res_type: FourCc(*b"STR "),
            res_id: 1000,
            name: Some("sample-size".to_string()),
            attributes: 0,
            payload: encode_pascal_string(size)?,
        },
        Sd2ResourceItem {
            res_type: FourCc(*b"STR "),
            res_id: 1001,
            name: Some("sample-rate".to_string()),
            attributes: 0,
            payload: encode_pascal_string(rate)?,
        },
        Sd2ResourceItem {
            res_type: FourCc(*b"STR "),
            res_id: 1002,
            name: Some("channels".to_string()),
            attributes: 0,
            payload: encode_pascal_string(channels)?,
        },
    ])
}

#[test]
fn fixed_sample_rate_parses_decimal_and_integer() -> Result<(), Sd2Error> {
    let r1 = FixedSampleRate::parse_decimal_ascii("44100")?;
    assert_eq!(r1.integer_hz(), 44_100);
    assert_eq!(r1.fraction_q32(), 0);
    assert_eq!(r1.to_q16_16_rounded(), Some(44_100_u32 << 16));

    let r2 = FixedSampleRate::parse_decimal_ascii("48000.500000")?;
    assert_eq!(r2.integer_hz(), 48_000);
    assert_eq!(r2.fraction_q32(), 1_u32 << 31);
    assert_eq!(r2.format_decimal(3), "48000.500");

    let r3 = FixedSampleRate::from_q16_16((44_100_u32 << 16) | 0x8000)?;
    assert_eq!(r3.integer_hz(), 44_100);
    assert_eq!(r3.fraction_q32(), 1_u32 << 31);
    Ok(())
}

#[test]
fn fixed_sample_rate_rejects_invalid_inputs() {
    assert!(FixedSampleRate::parse_decimal_ascii("").is_err());
    assert!(FixedSampleRate::parse_decimal_ascii("-48000").is_err());
    assert!(FixedSampleRate::parse_decimal_ascii("48.0.0").is_err());
    assert!(FixedSampleRate::parse_decimal_ascii("768001").is_err());
    assert!(FixedSampleRate::parse_decimal_ascii("0").is_err());
    assert!(FixedSampleRate::parse_decimal_ascii("96000.").is_err());
    assert!(FixedSampleRate::parse_decimal_ascii("44100.abc").is_err());
    assert!(FixedSampleRate::from_q16_16(0).is_err());
    assert!(FixedSampleRate::from_q32_32((768_000_u64 << 32) | 1).is_err());
}

#[test]
fn duration_calculation_matches_expected_nanos() -> Result<(), Sd2Error> {
    let rate = FixedSampleRate::from_integer_hz(48_000)?;
    assert_eq!(rate.frames_to_duration_ns(48_000)?, 1_000_000_000);
    assert_eq!(rate.frames_to_duration_ns(24_000)?, 500_000_000);
    Ok(())
}

#[test]
fn resource_fork_round_trip_and_full_report() -> Result<(), Sd2Error> {
    let mut items = sample_str_items("3", "96000.25", "2")?;
    let regions = vec![
        Sd2Region {
            region_id: 1,
            start_frame: 0,
            stop_frame: 48_000,
            sync_frame: 12_000,
            timestamp: 100,
            flags: Sd2RegionFlags::from_raw(0b0011),
            name: "Intro".to_string(),
        },
        Sd2Region {
            region_id: 2,
            start_frame: 48_000,
            stop_frame: 96_000,
            sync_frame: 48_000,
            timestamp: 200,
            flags: Sd2RegionFlags::from_raw(0b10000),
            name: "Verse".to_string(),
        },
    ];
    let markers = vec![Sd2Marker {
        marker_id: 10,
        frame_position: 24_000,
        timestamp: 150,
        flags: 1,
        name: "CueA".to_string(),
    }];
    items.push(Sd2ResourceItem {
        res_type: FourCc(*b"ddRL"),
        res_id: 1000,
        name: Some("regions".to_string()),
        attributes: 0x04,
        payload: encode_ddrl_regions(&regions, 3_000_000_000)?,
    });
    items.push(Sd2ResourceItem {
        res_type: FourCc(*b"MARK"),
        res_id: 1000,
        name: Some("markers".to_string()),
        attributes: 0,
        payload: encode_mark_list(&markers)?,
    });

    let fork_bytes = build_resource_fork(&items)?;
    let data_fork_len = 96_000_u64 * 6;
    let report = parse_sd2_document(&fork_bytes, data_fork_len)?;

    assert_eq!(report.format.bit_depth(), 24);
    assert_eq!(report.format.channels, 2);
    assert_eq!(report.format.frame_size_bytes(), 6);
    assert_eq!(report.total_frames, 96_000);
    assert_eq!(report.trailing_bytes, 0);
    assert_eq!(report.regions.len(), 2);
    assert_eq!(report.markers.len(), 1);
    assert!(report.warnings.is_empty());
    assert_eq!(
        report.regions.get(&1).map(|r| r.flags.loop_mode()),
        Some(Sd2LoopMode::Forward)
    );
    assert_eq!(
        report.regions.get(&2).map(|r| r.flags.loop_mode()),
        Some(Sd2LoopMode::PingPong)
    );
    assert!(
        report
            .regions
            .get(&1)
            .is_some_and(|r| r.flags.is_locked() && r.is_valid_bounds())
    );
    assert!(report.canonical_summary().contains("24bit"));
    assert_eq!(report.unique_flag_bits().len(), 2);
    Ok(())
}

#[test]
fn apple_double_container_unwraps_resource_fork() -> Result<(), Sd2Error> {
    let items = sample_str_items("2", "44100", "2")?;
    let fork_bytes = build_resource_fork(&items)?;
    let wrapped = wrap_in_apple_double(&fork_bytes);
    let report = parse_sd2_from_apple_double(&wrapped, 44_100 * 4)?;
    assert_eq!(report.format.bit_depth(), 16);
    assert_eq!(report.total_frames, 44_100);
    assert_eq!(report.duration_ns, 1_000_000_000);
    Ok(())
}

#[test]
fn fallback_name_lookup_works_when_str_ids_differ() -> Result<(), Sd2Error> {
    let items = vec![
        Sd2ResourceItem {
            res_type: FourCc(*b"STR "),
            res_id: 2000,
            name: Some("sample-size".to_string()),
            attributes: 0,
            payload: encode_pascal_string("4")?,
        },
        Sd2ResourceItem {
            res_type: FourCc(*b"STR "),
            res_id: 2001,
            name: Some("sample-rate".to_string()),
            attributes: 0,
            payload: encode_pascal_string("48000")?,
        },
        Sd2ResourceItem {
            res_type: FourCc(*b"STR "),
            res_id: 2002,
            name: Some("channels".to_string()),
            attributes: 0,
            payload: encode_pascal_string("1")?,
        },
    ];
    let fork_bytes = build_resource_fork(&items)?;
    let report = parse_sd2_document(&fork_bytes, 48_000 * 4)?;
    assert_eq!(report.format.bit_depth(), 32);
    assert_eq!(report.format.channels, 1);
    Ok(())
}

#[test]
fn warnings_flag_partial_frame_overlap_and_bounds() -> Result<(), Sd2Error> {
    let mut items = sample_str_items("2", "48000", "2")?;
    let regions = vec![
        Sd2Region {
            region_id: 1,
            start_frame: 100,
            stop_frame: 500,
            sync_frame: 600,
            timestamp: 1,
            flags: Sd2RegionFlags::from_raw(0),
            name: "SyncOut".to_string(),
        },
        Sd2Region {
            region_id: 2,
            start_frame: 400,
            stop_frame: 1_200,
            sync_frame: 450,
            timestamp: 2,
            flags: Sd2RegionFlags::from_raw(0),
            name: "OverEnd".to_string(),
        },
        Sd2Region {
            region_id: 3,
            start_frame: 800,
            stop_frame: 200,
            sync_frame: 500,
            timestamp: 3,
            flags: Sd2RegionFlags::from_raw(0),
            name: "Inverted".to_string(),
        },
    ];
    let markers = vec![Sd2Marker {
        marker_id: 7,
        frame_position: 2_000,
        timestamp: 4,
        flags: 0,
        name: "PastEnd".to_string(),
    }];
    items.push(Sd2ResourceItem {
        res_type: FourCc(*b"ddRL"),
        res_id: 1000,
        name: None,
        attributes: 0,
        payload: encode_ddrl_regions(&regions, 0)?,
    });
    items.push(Sd2ResourceItem {
        res_type: FourCc(*b"MARK"),
        res_id: 1000,
        name: None,
        attributes: 0,
        payload: encode_mark_list(&markers)?,
    });

    let fork_bytes = build_resource_fork(&items)?;
    let report = parse_sd2_document(&fork_bytes, 1_000 * 4 + 2)?;
    assert_eq!(report.trailing_bytes, 2);
    assert!(report.warnings.len() >= 5);
    for w in &report.warnings {
        assert!(!w.to_string().is_empty());
    }
    Ok(())
}

#[test]
fn duplicate_ids_and_corrupted_containers_return_chinese_errors() -> Result<(), Sd2Error> {
    let dup_regions = vec![
        Sd2Region {
            region_id: 5,
            start_frame: 0,
            stop_frame: 10,
            sync_frame: 0,
            timestamp: 0,
            flags: Sd2RegionFlags::from_raw(0),
            name: "A".to_string(),
        },
        Sd2Region {
            region_id: 5,
            start_frame: 10,
            stop_frame: 20,
            sync_frame: 10,
            timestamp: 0,
            flags: Sd2RegionFlags::from_raw(0),
            name: "B".to_string(),
        },
    ];
    let encoded_dup = encode_ddrl_regions(&dup_regions, 0)?;
    let err = parse_ddrl_regions(&encoded_dup);
    assert!(matches!(
        err,
        Err(Sd2Error::DuplicateRegionId { region_id: 5 })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("重复的区域 ID"));
    }

    let empty_fork = build_resource_fork(&[])?;
    let parsed_empty = parse_resource_fork(&empty_fork)?;
    assert_eq!(parsed_empty.total_items(), 0);
    let missing_err = parse_sample_format(&parsed_empty);
    assert!(matches!(
        missing_err,
        Err(Sd2Error::MissingRequiredParameter { .. })
    ));

    let bad_ad = extract_apple_double_resource_fork(&[0_u8; 32]);
    assert!(matches!(bad_ad, Err(Sd2Error::InvalidAppleDouble { .. })));

    let bad_rf = parse_resource_fork(&[0_u8; 8]);
    assert!(matches!(bad_rf, Err(Sd2Error::BufferTooShort { .. })));
    Ok(())
}
