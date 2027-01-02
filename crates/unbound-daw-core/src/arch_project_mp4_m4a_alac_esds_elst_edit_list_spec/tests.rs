use super::*;

fn build_stts_box(entries: &[(u32, u32)]) -> Vec<u8> {
    let size = (16 + entries.len() * 8) as u32;
    let mut buf = Vec::with_capacity(size as usize);
    buf.extend_from_slice(&size.to_be_bytes());
    buf.extend_from_slice(b"stts");
    buf.extend_from_slice(&0_u32.to_be_bytes());
    buf.extend_from_slice(&(entries.len() as u32).to_be_bytes());
    for &(count, delta) in entries {
        buf.extend_from_slice(&count.to_be_bytes());
        buf.extend_from_slice(&delta.to_be_bytes());
    }
    buf
}

fn build_ctts_box_v0(entries: &[(u32, u32)]) -> Vec<u8> {
    let size = (16 + entries.len() * 8) as u32;
    let mut buf = Vec::with_capacity(size as usize);
    buf.extend_from_slice(&size.to_be_bytes());
    buf.extend_from_slice(b"ctts");
    buf.extend_from_slice(&0_u32.to_be_bytes());
    buf.extend_from_slice(&(entries.len() as u32).to_be_bytes());
    for &(count, offset) in entries {
        buf.extend_from_slice(&count.to_be_bytes());
        buf.extend_from_slice(&offset.to_be_bytes());
    }
    buf
}

fn build_ctts_box_v1(entries: &[(u32, i32)]) -> Vec<u8> {
    let size = (16 + entries.len() * 8) as u32;
    let mut buf = Vec::with_capacity(size as usize);
    buf.extend_from_slice(&size.to_be_bytes());
    buf.extend_from_slice(b"ctts");
    buf.push(1);
    buf.extend_from_slice(&[0, 0, 0]);
    buf.extend_from_slice(&(entries.len() as u32).to_be_bytes());
    for &(count, offset) in entries {
        buf.extend_from_slice(&count.to_be_bytes());
        buf.extend_from_slice(&offset.to_be_bytes());
    }
    buf
}

fn build_esds_aac_lc(freq_index: u8, channel_cfg: u8) -> Vec<u8> {
    let b0 = (2_u8 << 3) | ((freq_index >> 1) & 0x07);
    let b1 = ((freq_index & 0x01) << 7) | ((channel_cfg & 0x0F) << 3);

    let mut dsi = vec![0x05_u8, 2, b0, b1];
    let mut dc = vec![0x04_u8, (13 + dsi.len()) as u8];
    dc.push(0x40);
    dc.push((5_u8 << 2) | 1);
    dc.extend_from_slice(&[0, 0, 0]);
    dc.extend_from_slice(&128_000_u32.to_be_bytes());
    dc.extend_from_slice(&128_000_u32.to_be_bytes());
    dc.append(&mut dsi);

    let mut es = vec![0x03_u8, (3 + dc.len()) as u8];
    es.extend_from_slice(&1_u16.to_be_bytes());
    es.push(0);
    es.append(&mut dc);

    let total_size = (12 + es.len()) as u32;
    let mut box_bytes = Vec::with_capacity(total_size as usize);
    box_bytes.extend_from_slice(&total_size.to_be_bytes());
    box_bytes.extend_from_slice(b"esds");
    box_bytes.extend_from_slice(&0_u32.to_be_bytes());
    box_bytes.append(&mut es);
    box_bytes
}

#[test]
fn elst_v0_and_v1_roundtrip_and_validation() {
    let elst_v0 = ElstBox {
        version: 0,
        flags: 0,
        entries: vec![
            ElstEntry {
                segment_duration: 1000,
                media_time: -1,
                media_rate_integer: 1,
                media_rate_fraction: 0,
            },
            ElstEntry {
                segment_duration: 48_000,
                media_time: 2112,
                media_rate_integer: 1,
                media_rate_fraction: 0,
            },
        ],
    };
    let encoded_v0 = encode_elst_box(&elst_v0);
    assert!(encoded_v0.is_ok());
    if let Ok(bytes) = encoded_v0 {
        let decoded = parse_elst_box(&bytes);
        assert_eq!(decoded, Ok(elst_v0));
    }

    let elst_v1 = ElstBox {
        version: 1,
        flags: 0,
        entries: vec![ElstEntry {
            segment_duration: 5_000_000_000,
            media_time: 1024,
            media_rate_integer: 1,
            media_rate_fraction: 0,
        }],
    };
    let encoded_v1 = encode_elst_box(&elst_v1);
    assert!(encoded_v1.is_ok());
    if let Ok(bytes) = encoded_v1 {
        let decoded = parse_elst_box(&bytes);
        assert_eq!(decoded, Ok(elst_v1));
    }

    let bad_media_time = ElstBox {
        version: 0,
        flags: 0,
        entries: vec![ElstEntry {
            segment_duration: 1000,
            media_time: -5,
            media_rate_integer: 1,
            media_rate_fraction: 0,
        }],
    };
    assert!(encode_elst_box(&bad_media_time).is_err());
}

#[test]
fn stts_parsing_and_dts_lookup() {
    let raw = build_stts_box(&[(3, 1024), (2, 512)]);
    let stts = parse_stts_box(&raw);
    assert!(stts.is_ok());
    if let Ok(table) = stts {
        assert_eq!(table.total_samples(), Ok(5));
        assert_eq!(table.total_duration(), Ok(4096));
        assert_eq!(table.dts_for_sample(0), Ok(0));
        assert_eq!(table.dts_for_sample(2), Ok(2048));
        assert_eq!(table.dts_for_sample(3), Ok(3072));
        assert_eq!(table.dts_for_sample(4), Ok(3584));
        assert!(table.dts_for_sample(5).is_err());
        assert_eq!(table.sample_at_dts(0), Ok(0));
        assert_eq!(table.sample_at_dts(1500), Ok(1));
        assert_eq!(table.sample_at_dts(3600), Ok(4));
        assert!(table.sample_at_dts(4096).is_err());
    }

    let zero_delta = build_stts_box(&[(2, 0)]);
    assert!(parse_stts_box(&zero_delta).is_err());
}

#[test]
fn ctts_v0_and_v1_signed_offsets() {
    let raw_v0 = build_ctts_box_v0(&[(2, 0), (2, 512)]);
    let ctts_v0 = parse_ctts_box(&raw_v0);
    assert!(ctts_v0.is_ok());
    if let Ok(table) = ctts_v0 {
        assert_eq!(table.total_samples(), Ok(4));
        assert_eq!(table.offset_for_sample(1), Ok(0));
        assert_eq!(table.offset_for_sample(3), Ok(512));
        assert_eq!(table.min_offset(), Some(0));
        assert_eq!(table.max_offset(), Some(512));
    }

    let raw_v1 = build_ctts_box_v1(&[(1, -256), (2, 512)]);
    let ctts_v1 = parse_ctts_box(&raw_v1);
    assert!(ctts_v1.is_ok());
    if let Ok(table) = ctts_v1 {
        assert_eq!(table.offset_for_sample(0), Ok(-256));
        assert_eq!(table.offset_for_sample(2), Ok(512));
        assert_eq!(table.min_offset(), Some(-256));
        assert_eq!(table.max_offset(), Some(512));
    }
}

#[test]
fn elst_priming_delay_and_empty_edit_compensation() {
    let elst = ElstBox {
        version: 0,
        flags: 0,
        entries: vec![
            ElstEntry {
                segment_duration: 1000,
                media_time: -1,
                media_rate_integer: 1,
                media_rate_fraction: 0,
            },
            ElstEntry {
                segment_duration: 5000,
                media_time: 2112,
                media_rate_integer: 1,
                media_rate_fraction: 0,
            },
        ],
    };
    let plan = build_compensation_plan(&elst, 1000, 48_000);
    assert!(plan.is_ok());
    let stts_raw = build_stts_box(&[(5, 1024)]);
    let stts = parse_stts_box(&stts_raw);
    assert!(stts.is_ok());
    if let (Ok(p), Ok(table)) = (plan, stts) {
        assert_eq!(p.leading_empty_ticks, 1000);
        assert_eq!(p.encoder_delay_samples, 2112);
        assert_eq!(p.effective_duration_ticks, 6000);
        assert_eq!(compute_compensated_pts(0, &table, None, &p), Ok(None));
        assert_eq!(compute_compensated_pts(1, &table, None, &p), Ok(None));
        assert_eq!(compute_compensated_pts(2, &table, None, &p), Ok(None));
        assert_eq!(
            compute_compensated_pts(3, &table, None, &p),
            Ok(Some(3072 - 2112 + 48_000))
        );
        let mut ledger = TrackTimingLedger::new();
        assert!(ledger.register(1, p.clone()).is_ok());
        assert_eq!(ledger.len(), 1);
        assert_eq!(ledger.max_encoder_delay_samples(), 2112);
        assert!(ledger.register(1, p).is_err());
    }
}

#[test]
fn parse_alac_cookie_and_esds_config() {
    let mut cookie = Vec::with_capacity(24);
    cookie.extend_from_slice(&4096_u32.to_be_bytes());
    cookie.push(0);
    cookie.push(24);
    cookie.push(40);
    cookie.push(10);
    cookie.push(14);
    cookie.push(2);
    cookie.extend_from_slice(&255_u16.to_be_bytes());
    cookie.extend_from_slice(&12_000_u32.to_be_bytes());
    cookie.extend_from_slice(&900_000_u32.to_be_bytes());
    cookie.extend_from_slice(&48_000_u32.to_be_bytes());

    let parsed_alac = parse_alac_cookie(&cookie);
    assert!(parsed_alac.is_ok());
    if let Ok(alac) = parsed_alac {
        assert_eq!(alac.frame_length, 4096);
        assert_eq!(alac.bit_depth, 24);
        assert_eq!(alac.num_channels, 2);
        assert_eq!(alac.sample_rate, 48_000);
    }
    assert!(parse_alac_cookie(&[0_u8; 10]).is_err());

    let esds_raw = build_esds_aac_lc(3, 2);
    let parsed_esds = parse_esds_box(&esds_raw);
    assert!(parsed_esds.is_ok());
    if let Ok(cfg) = parsed_esds {
        assert_eq!(cfg.codec_kind, AudioCodecKind::AacLc);
        assert_eq!(cfg.sampling_frequency_hz, 48_000);
        assert_eq!(cfg.channel_configuration, 2);
    }
}

#[test]
fn rescale_ticks_and_error_display_chinese() {
    assert_eq!(rescale_ticks(1000, 1000, 44_100), Ok(44_100));
    assert_eq!(rescale_ticks(2048, 48_000, 1000), Ok(42));
    assert!(rescale_ticks(100, 0, 48_000).is_err());
    let err = Mp4EditListError::EmptyEditList;
    assert!(err.to_string().contains("编辑列表为空"));
}
