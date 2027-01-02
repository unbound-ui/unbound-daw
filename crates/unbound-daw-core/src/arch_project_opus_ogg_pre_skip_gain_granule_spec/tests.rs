use super::{
    ChannelMappingTable, GranuleSeekIndex, OggPageAnchor, OpusHead, OpusOggError, PreSkipTrimmer,
    apply_q7_8_gain_f32, combine_q7_8_gains, db_to_q7_8, granule_to_pcm_frame_48k, linear_to_q7_8,
    pcm_frame_48k_to_granule, pcm_frame_48k_to_seconds, pre_skip_samples_for_rate, q7_8_to_db,
    q7_8_to_linear, seconds_to_pcm_frame_48k, total_duration_samples_48k, trim_eos_packet_samples,
};

#[test]
fn opus_head_stereo_roundtrip_and_gain() {
    let head = OpusHead {
        version: 1,
        channel_count: 2,
        pre_skip: 312,
        input_sample_rate: 44_100,
        output_gain_q7_8: -768,
        channel_mapping_family: 0,
        mapping_table: None,
    };
    let encoded = head.to_bytes().ok();
    assert!(encoded.is_some());
    let raw = encoded.unwrap_or_default();
    assert_eq!(raw.len(), 19);
    let parsed = OpusHead::parse(&raw);
    assert_eq!(parsed, Ok(head.clone()));
    assert!((head.output_gain_db() + 3.0).abs() < 1e-9);
    assert!((head.output_gain_linear() - 10.0_f64.powf(-3.0 / 20.0)).abs() < 1e-9);
}

#[test]
fn opus_head_surround_mapping_family_one() {
    let head = OpusHead {
        version: 1,
        channel_count: 6,
        pre_skip: 312,
        input_sample_rate: 48_000,
        output_gain_q7_8: 256,
        channel_mapping_family: 1,
        mapping_table: Some(ChannelMappingTable {
            stream_count: 4,
            coupled_count: 2,
            mapping: vec![0, 4, 1, 2, 3, 5],
        }),
    };
    let raw = head.to_bytes().unwrap_or_default();
    assert_eq!(raw.len(), 27);
    assert_eq!(OpusHead::parse(&raw), Ok(head));
}

#[test]
fn opus_head_validation_rejects_invalid_inputs() {
    let short_err = OpusHead::parse(b"OpusHead");
    assert!(matches!(
        short_err,
        Err(OpusOggError::HeaderTooShort { .. })
    ));

    let mut bad_magic = [0_u8; 19];
    bad_magic[0..8].copy_from_slice(b"NotOpus!");
    assert_eq!(OpusHead::parse(&bad_magic), Err(OpusOggError::InvalidMagic));

    let mut bad_ver = [0_u8; 19];
    bad_ver[0..8].copy_from_slice(b"OpusHead");
    bad_ver[8] = 0x10;
    bad_ver[9] = 2;
    assert_eq!(
        OpusHead::parse(&bad_ver),
        Err(OpusOggError::UnsupportedVersion { version: 0x10 })
    );

    let mut bad_family = [0_u8; 19];
    bad_family[0..8].copy_from_slice(b"OpusHead");
    bad_family[8] = 1;
    bad_family[9] = 3;
    bad_family[18] = 0;
    assert_eq!(
        OpusHead::parse(&bad_family),
        Err(OpusOggError::UnsupportedMappingFamily {
            family: 0,
            channels: 3,
        })
    );
}

#[test]
fn q7_8_conversions_and_buffer_apply() {
    let q = db_to_q7_8(6.0);
    assert_eq!(q, Ok(1536));
    assert!((q7_8_to_db(1536) - 6.0).abs() < 1e-9);

    let lin_q = linear_to_q7_8(2.0);
    assert!(lin_q.is_ok());
    let val = lin_q.unwrap_or_default();
    assert!((q7_8_to_linear(val) - 2.0).abs() < 0.01);

    assert!(matches!(
        db_to_q7_8(f64::NAN),
        Err(OpusOggError::NonFiniteGain { .. })
    ));
    assert!(matches!(
        db_to_q7_8(200.0),
        Err(OpusOggError::GainOutOfRange { .. })
    ));

    let combined = combine_q7_8_gains(30_000, 10_000, false);
    assert!(matches!(combined, Err(OpusOggError::GainOverflow { .. })));
    assert_eq!(combine_q7_8_gains(30_000, 10_000, true), Ok(i16::MAX));

    let mut buf = [0.5_f32, -0.5_f32, 0.8_f32];
    let res = apply_q7_8_gain_f32(&mut buf, 1536, true);
    assert_eq!(res, Ok(()));
    assert!((buf[0] - 0.997_63).abs() < 0.01);
    assert_eq!(buf[2], 1.0);

    let mut bad_buf = [0.0_f32, f32::INFINITY];
    assert_eq!(
        apply_q7_8_gain_f32(&mut bad_buf, 0, false),
        Err(OpusOggError::NonFiniteSample { index: 1 })
    );
}

#[test]
fn pre_skip_trimmer_across_packets_and_sample_rates() {
    assert_eq!(pre_skip_samples_for_rate(312, 48_000), Ok(312));
    assert_eq!(pre_skip_samples_for_rate(312, 44_100), Ok(287));
    assert_eq!(
        pre_skip_samples_for_rate(312, 0),
        Err(OpusOggError::InvalidSampleRate { sample_rate: 0 })
    );

    let mut trimmer = PreSkipTrimmer::new(312, 48_000).unwrap_or(PreSkipTrimmer {
        remaining_pre_skip: 0,
        total_pre_skip: 0,
        emitted_samples: 0,
    });
    assert_eq!(trimmer.trim_range(120), Ok((120, 0)));
    assert_eq!(trimmer.remaining(), 192);
    assert_eq!(trimmer.trim_range(960), Ok((192, 768)));
    assert_eq!(trimmer.remaining(), 0);
    assert_eq!(trimmer.trim_range(960), Ok((0, 960)));
    assert_eq!(trimmer.emitted(), 1728);
    trimmer.reset();
    assert_eq!(trimmer.remaining(), 312);
    assert_eq!(trimmer.emitted(), 0);
}

#[test]
fn eos_trim_and_granule_conversions() {
    assert_eq!(trim_eos_packet_samples(10_000, 960, 10_400), Ok(400));
    assert_eq!(trim_eos_packet_samples(10_000, 960, 12_000), Ok(960));
    assert!(matches!(
        trim_eos_packet_samples(10_000, 960, 9_999),
        Err(OpusOggError::EndGranuleBeforePacketStart { .. })
    ));

    let g = pcm_frame_48k_to_granule(48_000, 312);
    assert_eq!(g, 48_312);
    assert_eq!(granule_to_pcm_frame_48k(g, 312), Ok(48_000));
    assert!(matches!(
        granule_to_pcm_frame_48k(100, 312),
        Err(OpusOggError::InvalidGranuleBeforePreSkip { .. })
    ));

    assert_eq!(seconds_to_pcm_frame_48k(1.5), Ok(72_000));
    assert!((pcm_frame_48k_to_seconds(72_000) - 1.5).abs() < 1e-9);
    assert_eq!(total_duration_samples_48k(312, 48_312, 312), Ok(48_000));
}

#[test]
fn granule_seek_index_pre_roll_and_diagnostics() {
    let mut index = GranuleSeekIndex::new(312);
    let pages = [
        OggPageAnchor {
            page_seq: 0,
            byte_offset: 0,
            granule_position: u64::MAX,
            is_bos: true,
            is_eos: false,
            is_continued: false,
            completed_packets: 0,
        },
        OggPageAnchor {
            page_seq: 1,
            byte_offset: 1_024,
            granule_position: 24_000,
            is_bos: false,
            is_eos: false,
            is_continued: false,
            completed_packets: 25,
        },
        OggPageAnchor {
            page_seq: 2,
            byte_offset: 4_096,
            granule_position: 48_000,
            is_bos: false,
            is_eos: false,
            is_continued: false,
            completed_packets: 25,
        },
        OggPageAnchor {
            page_seq: 3,
            byte_offset: 8_192,
            granule_position: 96_000,
            is_bos: false,
            is_eos: true,
            is_continued: false,
            completed_packets: 50,
        },
    ];
    for p in pages {
        assert_eq!(index.insert_page(p), Ok(()));
    }
    assert_eq!(index.page_count(), 3);
    assert_eq!(index.eos_granule(), Some(96_000));

    let plan = index.plan_seek_seconds(1.0);
    assert!(plan.is_ok());
    let plan = plan.unwrap_or(super::SeekPlan {
        target_pcm_frame_48k: 0,
        target_granule: 0,
        pre_roll_granule: 0,
        anchor_page_seq: 0,
        anchor_byte_offset: 0,
        anchor_granule: 0,
        discard_samples_48k: 0,
        used_pre_skip_fallback: false,
    });
    assert_eq!(plan.target_pcm_frame_48k, 48_000);
    assert_eq!(plan.target_granule, 48_312);
    assert_eq!(plan.pre_roll_granule, 44_472);
    assert_eq!(plan.anchor_page_seq, 1);
    assert_eq!(plan.anchor_byte_offset, 1_024);
    assert_eq!(plan.discard_samples_48k, 24_312);
    assert!(!plan.used_pre_skip_fallback);

    let early = index.plan_seek(1_000);
    assert!(early.is_ok());
    assert!(early.map(|p| p.used_pre_skip_fallback).unwrap_or(false));

    let diag = index.diagnostic_summary();
    assert_eq!(diag.get("indexed_pages").map(String::as_str), Some("3"));
    assert_eq!(diag.get("eos_granule").map(String::as_str), Some("96000"));
}

#[test]
fn granule_seek_index_rejects_monotonic_and_duplicate_violations() {
    let mut index = GranuleSeekIndex::new(312);
    let p1 = OggPageAnchor {
        page_seq: 1,
        byte_offset: 100,
        granule_position: 48_000,
        is_bos: false,
        is_eos: false,
        is_continued: false,
        completed_packets: 10,
    };
    assert_eq!(index.insert_page(p1.clone()), Ok(()));
    assert_eq!(
        index.insert_page(p1),
        Err(OpusOggError::DuplicatePageSequence { page_seq: 1 })
    );
    let p2 = OggPageAnchor {
        page_seq: 2,
        byte_offset: 200,
        granule_position: 47_999,
        is_bos: false,
        is_eos: false,
        is_continued: false,
        completed_packets: 10,
    };
    assert_eq!(
        index.insert_page(p2),
        Err(OpusOggError::NonMonotonicGranule {
            page_seq: 2,
            previous: 48_000,
            current: 47_999,
        })
    );
}
