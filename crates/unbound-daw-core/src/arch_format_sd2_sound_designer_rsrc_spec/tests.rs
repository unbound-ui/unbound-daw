use super::{
    Sd2ChannelLayout, Sd2RawStrEntry, Sd2RegionMarker, Sd2ResourceForkMeta, Sd2SampleBitDepth,
    Sd2ValidationError, compute_frame_byte_size, find_overlapping_regions, parse_sd2_str_resources,
    summarize_region_durations, validate_sd2_from_raw_str, validate_sd2_resource_fork,
};

fn base_str_entries() -> Vec<Sd2RawStrEntry> {
    vec![
        Sd2RawStrEntry {
            resource_id: 1_000,
            value: "3".to_string(),
        },
        Sd2RawStrEntry {
            resource_id: 1_001,
            value: "48000.0".to_string(),
        },
        Sd2RawStrEntry {
            resource_id: 1_002,
            value: "2".to_string(),
        },
    ]
}

fn sample_region(id: u32, start: u64, stop: u64, sync: u64, name: &str) -> Sd2RegionMarker {
    Sd2RegionMarker {
        region_id: id,
        start_frame: start,
        stop_frame: stop,
        sync_frame: sync,
        timestamp: 1_700_000_000,
        name: name.to_string(),
    }
}

#[test]
fn valid_stereo_24bit_48khz_with_regions() {
    let entries = base_str_entries();
    let regions = vec![
        sample_region(1, 0, 24_000, 12_000, "主歌"),
        sample_region(2, 24_000, 48_000, 24_000, "副歌"),
    ];
    let data_bytes = 48_000 * 6;
    let report = match validate_sd2_from_raw_str(&entries, 1, &regions, data_bytes) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外校验失败：{err}");
            return;
        }
    };
    assert_eq!(report.bit_depth, Sd2SampleBitDepth::Bit24);
    assert_eq!(report.sample_rate_hz, 48_000);
    assert_eq!(report.channels, 2);
    assert_eq!(report.channel_layout, Sd2ChannelLayout::Stereo);
    assert_eq!(report.frame_byte_size, 6);
    assert_eq!(report.total_frames, 48_000);
    assert!((report.duration_seconds - 1.0).abs() < 1e-9);
    assert_eq!(report.unique_region_names.len(), 2);
    assert!(report.warnings.is_empty());

    let durations = summarize_region_durations(&report);
    assert_eq!(durations.get(&1), Some(&24_000));
    assert_eq!(durations.get(&2), Some(&24_000));
}

#[test]
fn bit_depth_conversions() {
    assert_eq!(
        Sd2SampleBitDepth::from_bytes_per_sample(1),
        Ok(Sd2SampleBitDepth::Bit8)
    );
    assert_eq!(
        Sd2SampleBitDepth::from_bytes_per_sample(2),
        Ok(Sd2SampleBitDepth::Bit16)
    );
    assert_eq!(
        Sd2SampleBitDepth::from_bytes_per_sample(3),
        Ok(Sd2SampleBitDepth::Bit24)
    );
    assert_eq!(
        Sd2SampleBitDepth::from_bytes_per_sample(4),
        Ok(Sd2SampleBitDepth::Bit32)
    );
    assert_eq!(
        Sd2SampleBitDepth::from_bytes_per_sample(5),
        Err(Sd2ValidationError::UnsupportedBitDepth { bits: 40 })
    );
    assert_eq!(
        Sd2SampleBitDepth::from_bits(12),
        Err(Sd2ValidationError::UnsupportedBitDepth { bits: 12 })
    );
    assert_eq!(Sd2SampleBitDepth::Bit24.bits(), 24);
    assert_eq!(Sd2SampleBitDepth::Bit32.bytes_per_sample(), 4);
    assert_eq!(compute_frame_byte_size(Sd2SampleBitDepth::Bit16, 6), 12);
}

#[test]
fn str_resource_validation_errors() {
    let missing = vec![Sd2RawStrEntry {
        resource_id: 1_000,
        value: "2".to_string(),
    }];
    assert_eq!(
        parse_sd2_str_resources(&missing),
        Err(Sd2ValidationError::MissingRequiredStrResource {
            resource_id: 1_001,
            field_name: "采样率",
        })
    );

    let mut dup = base_str_entries();
    dup.push(Sd2RawStrEntry {
        resource_id: 1_002,
        value: "1".to_string(),
    });
    assert_eq!(
        parse_sd2_str_resources(&dup),
        Err(Sd2ValidationError::DuplicateStrResource { resource_id: 1_002 })
    );

    let mut bad_rate = base_str_entries();
    bad_rate[1].value = "4000".to_string();
    assert_eq!(
        parse_sd2_str_resources(&bad_rate),
        Err(Sd2ValidationError::SampleRateOutOfRange {
            sample_rate_hz: 4_000,
            min_hz: 8_000,
            max_hz: 384_000,
        })
    );

    let mut bad_ch = base_str_entries();
    bad_ch[2].value = "0".to_string();
    assert_eq!(
        parse_sd2_str_resources(&bad_ch),
        Err(Sd2ValidationError::ChannelCountOutOfRange {
            channels: 0,
            max_channels: 64,
        })
    );
}

#[test]
fn rejects_unaligned_data_fork() {
    let meta = Sd2ResourceForkMeta {
        sample_rate_hz: 44_100,
        sample_rate_fractional_hz: 44_100.0,
        sample_size_bytes: 2,
        channels: 2,
        ddrl_version: 1,
        regions: Vec::new(),
    };
    assert_eq!(
        validate_sd2_resource_fork(&meta, 102),
        Err(Sd2ValidationError::DataForkUnaligned {
            data_fork_bytes: 102,
            frame_byte_size: 4,
        })
    );
}

#[test]
fn region_marker_edge_cases() {
    let base_meta = |regions: Vec<Sd2RegionMarker>| Sd2ResourceForkMeta {
        sample_rate_hz: 48_000,
        sample_rate_fractional_hz: 48_000.0,
        sample_size_bytes: 2,
        channels: 1,
        ddrl_version: 1,
        regions,
    };

    assert_eq!(
        validate_sd2_resource_fork(&base_meta(vec![sample_region(1, 0, 10, 5, "   ")]), 200),
        Err(Sd2ValidationError::EmptyRegionName { region_id: 1 })
    );

    let too_long = "a".repeat(32);
    assert_eq!(
        validate_sd2_resource_fork(&base_meta(vec![sample_region(1, 0, 10, 5, &too_long)]), 200),
        Err(Sd2ValidationError::RegionNameTooLong {
            region_id: 1,
            byte_len: 32,
            max_len: 31,
        })
    );

    assert_eq!(
        validate_sd2_resource_fork(&base_meta(vec![sample_region(1, 0, 10, 5, "坏\n名")]), 200),
        Err(Sd2ValidationError::RegionNameHasControlChar { region_id: 1 })
    );

    assert_eq!(
        validate_sd2_resource_fork(
            &base_meta(vec![
                sample_region(7, 0, 10, 5, "甲"),
                sample_region(7, 10, 20, 15, "乙"),
            ]),
            200
        ),
        Err(Sd2ValidationError::DuplicateRegionId { region_id: 7 })
    );

    assert_eq!(
        validate_sd2_resource_fork(&base_meta(vec![sample_region(2, 20, 20, 20, "空段")]), 200),
        Err(Sd2ValidationError::InvalidRegionRange {
            region_id: 2,
            start_frame: 20,
            stop_frame: 20,
        })
    );

    assert_eq!(
        validate_sd2_resource_fork(
            &base_meta(vec![sample_region(3, 10, 30, 5, "越界同步")]),
            200
        ),
        Err(Sd2ValidationError::RegionSyncOutOfBounds {
            region_id: 3,
            sync_frame: 5,
            start_frame: 10,
            stop_frame: 30,
        })
    );

    assert_eq!(
        validate_sd2_resource_fork(&base_meta(vec![sample_region(4, 10, 150, 20, "超长")]), 200),
        Err(Sd2ValidationError::RegionExceedsDataFork {
            region_id: 4,
            stop_frame: 150,
            total_frames: 100,
        })
    );
}

#[test]
fn detects_overlapping_regions_and_reports_warning() {
    let regions = vec![
        sample_region(10, 0, 50, 0, "甲"),
        sample_region(20, 40, 80, 40, "乙"),
        sample_region(30, 80, 100, 80, "丙"),
    ];
    let overlaps = find_overlapping_regions(&regions);
    assert_eq!(overlaps, vec![(10, 20)]);

    let meta = Sd2ResourceForkMeta {
        sample_rate_hz: 48_000,
        sample_rate_fractional_hz: 48_002.5,
        sample_size_bytes: 2,
        channels: 1,
        ddrl_version: 1,
        regions,
    };
    let report = match validate_sd2_resource_fork(&meta, 200) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外校验失败：{err}");
            return;
        }
    };
    assert_eq!(report.warnings.len(), 2);
}

#[test]
fn error_display_is_simplified_chinese() {
    let err = Sd2ValidationError::InvalidDdrlVersion { version: 9 };
    let msg = format!("{err}");
    assert!(msg.contains("版本号"));
    assert!(msg.contains("9"));
}
