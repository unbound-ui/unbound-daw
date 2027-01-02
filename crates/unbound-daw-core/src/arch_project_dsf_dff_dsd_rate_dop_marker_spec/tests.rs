use super::*;

fn build_dsf_header(
    channel_type: u32,
    channel_count: u32,
    sample_rate_hz: u32,
    bits_per_sample: u32,
    sample_count: u64,
    block_size: u32,
    data_bytes: u64,
) -> Vec<u8> {
    let mut buf = Vec::with_capacity(92);
    buf.extend_from_slice(b"DSD ");
    buf.extend_from_slice(&28_u64.to_le_bytes());
    buf.extend_from_slice(&(92 + data_bytes).to_le_bytes());
    buf.extend_from_slice(&0_u64.to_le_bytes());
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&52_u64.to_le_bytes());
    buf.extend_from_slice(&1_u32.to_le_bytes());
    buf.extend_from_slice(&0_u32.to_le_bytes());
    buf.extend_from_slice(&channel_type.to_le_bytes());
    buf.extend_from_slice(&channel_count.to_le_bytes());
    buf.extend_from_slice(&sample_rate_hz.to_le_bytes());
    buf.extend_from_slice(&bits_per_sample.to_le_bytes());
    buf.extend_from_slice(&sample_count.to_le_bytes());
    buf.extend_from_slice(&block_size.to_le_bytes());
    buf.extend_from_slice(&0_u32.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&(12 + data_bytes).to_le_bytes());
    buf
}

fn build_dff_header(
    sample_rate_hz: u32,
    channel_count: u16,
    cmpr: &[u8; 4],
    data_bytes: u64,
) -> Vec<u8> {
    let mut prop_body = Vec::new();
    prop_body.extend_from_slice(b"SND ");
    prop_body.extend_from_slice(b"FS  ");
    prop_body.extend_from_slice(&4_u64.to_be_bytes());
    prop_body.extend_from_slice(&sample_rate_hz.to_be_bytes());
    prop_body.extend_from_slice(b"CHNL");
    prop_body.extend_from_slice(&2_u64.to_be_bytes());
    prop_body.extend_from_slice(&channel_count.to_be_bytes());
    prop_body.extend_from_slice(b"CMPR");
    prop_body.extend_from_slice(&4_u64.to_be_bytes());
    prop_body.extend_from_slice(cmpr);

    let mut body = Vec::new();
    body.extend_from_slice(b"DSD ");
    body.extend_from_slice(b"FVER");
    body.extend_from_slice(&4_u64.to_be_bytes());
    body.extend_from_slice(&0x0105_0000_u32.to_be_bytes());
    body.extend_from_slice(b"PROP");
    body.extend_from_slice(&(prop_body.len() as u64).to_be_bytes());
    body.extend_from_slice(&prop_body);
    body.extend_from_slice(b"DSD ");
    body.extend_from_slice(&data_bytes.to_be_bytes());

    let mut out = Vec::new();
    out.extend_from_slice(b"FRM8");
    out.extend_from_slice(&(body.len() as u64).to_be_bytes());
    out.extend_from_slice(&body);
    out
}

#[test]
fn dsd_rates_and_dop_carriers() {
    assert_eq!(DsdRate::Dsd64.sample_rate_hz(), 2_822_400);
    assert_eq!(DsdRate::Dsd64.dop_pcm_carrier_hz(), 176_400);
    assert_eq!(DsdRate::Dsd128.sample_rate_hz(), 5_644_800);
    assert_eq!(DsdRate::Dsd128.dop_pcm_carrier_hz(), 352_800);
    assert_eq!(DsdRate::Dsd256.sample_rate_hz(), 11_289_600);
    assert_eq!(DsdRate::Dsd256.dop_pcm_carrier_hz(), 705_600);
    assert_eq!(DsdRate::from_sample_rate_hz(5_644_800), Ok(DsdRate::Dsd128));
    assert!(DsdRate::from_sample_rate_hz(48_000).is_err());
    assert_eq!(supported_sample_rates_hz().len(), 3);
}

#[test]
fn parse_valid_dsf_and_reject_invalid() {
    let raw = build_dsf_header(2, 2, 2_822_400, 1, 2_822_400, 4096, 8192);
    let hdr = parse_dsf_header(&raw);
    assert!(hdr.is_ok());
    if let Ok(h) = hdr {
        assert_eq!(h.rate, DsdRate::Dsd64);
        assert_eq!(h.channel_count, 2);
        assert_eq!(h.bit_order, DsdBitOrder::LsbFirst);
        assert_eq!(h.duration_ms(), 1000);
        assert_eq!(h.block_count(), Ok(1));
    }

    let bad_rate = build_dsf_header(2, 2, 44_100, 1, 0, 4096, 0);
    assert!(parse_dsf_header(&bad_rate).is_err());

    let bad_block = build_dsf_header(2, 2, 2_822_400, 1, 0, 2048, 0);
    assert!(parse_dsf_header(&bad_block).is_err());

    let mismatch = build_dsf_header(2, 4, 2_822_400, 1, 0, 4096, 0);
    assert!(parse_dsf_header(&mismatch).is_err());

    assert!(parse_dsf_header(&[0_u8; 16]).is_err());
}

#[test]
fn parse_valid_dff_and_reject_missing_chunk() {
    let raw = build_dff_header(11_289_600, 2, b"DSD ", 16_384);
    let hdr = parse_dff_header(&raw);
    assert!(hdr.is_ok());
    if let Ok(h) = hdr {
        assert_eq!(h.rate, DsdRate::Dsd256);
        assert_eq!(h.channel_count, 2);
        assert_eq!(h.compression, DffCompression::Dsd);
        assert_eq!(h.bit_order(), DsdBitOrder::MsbFirst);
        assert_eq!(h.total_bitrate_bps(), Ok(22_579_200));
    }

    let bad_cmpr = build_dff_header(5_644_800, 2, b"FLAC", 0);
    assert!(parse_dff_header(&bad_cmpr).is_err());
}

#[test]
fn dop_marker_pack_unpack_and_sequence_check() {
    let payload = [0x11_u8, 0x22, 0x33, 0x44, 0x55, 0x66];
    let packed = pack_dsd_to_dop_words(&payload, DopMarker::Even05);
    assert!(packed.is_ok());
    if let Ok(words) = packed {
        assert_eq!(words.len(), 3);
        assert_eq!((words[0] >> 16) as u8, 0x05);
        assert_eq!((words[1] >> 16) as u8, 0xFA);
        assert_eq!((words[2] >> 16) as u8, 0x05);

        let unpacked = unpack_dop_words_to_dsd(&words, DopMarker::Even05);
        assert_eq!(unpacked, Ok(payload.to_vec()));

        let mut broken = words.clone();
        broken[1] = (0x05_u32 << 16) | (broken[1] & 0xFFFF);
        assert!(unpack_dop_words_to_dsd(&broken, DopMarker::Even05).is_err());
    }

    assert!(pack_dsd_to_dop_words(&[0xAA], DopMarker::Even05).is_err());
    assert!(DopFrame::from_u24_word(0x7F_11_22).is_err());
}

#[test]
fn block_interleave_roundtrip_and_slice() {
    let ch0 = vec![1_u8, 2, 3, 4, 5, 6, 7, 8];
    let ch1 = vec![11_u8, 12, 13, 14, 15, 16, 17, 18];
    let interleaved = interleave_blocks(&[ch0.clone(), ch1.clone()], 4);
    assert_eq!(
        interleaved,
        Ok(vec![1, 2, 3, 4, 11, 12, 13, 14, 5, 6, 7, 8, 15, 16, 17, 18])
    );
    if let Ok(raw) = interleaved {
        assert_eq!(channel_block_slice(&raw, 2, 4, 1, 0), Ok(&[5, 6, 7, 8][..]));
        assert_eq!(
            channel_block_slice(&raw, 2, 4, 0, 1),
            Ok(&[11, 12, 13, 14][..])
        );
        assert!(channel_block_slice(&raw, 2, 4, 2, 0).is_err());
        assert!(channel_block_slice(&raw, 2, 4, 0, 2).is_err());
        let de = deinterleave_blocks(&raw, 2, 4);
        assert_eq!(de, Ok(vec![ch0, ch1]));
    }
    assert!(deinterleave_blocks(&[1, 2, 3], 2, 2).is_err());
}

#[test]
fn dop_channel_map_and_session_ledger() {
    let mut map = BTreeMap::new();
    let ch0 = pack_dsd_to_dop_words(&[0x01, 0x02, 0x03, 0x04], DopMarker::Even05);
    let ch1 = pack_dsd_to_dop_words(&[0xA1, 0xA2, 0xA3, 0xA4], DopMarker::Even05);
    assert!(ch0.is_ok() && ch1.is_ok());
    if let (Ok(w0), Ok(w1)) = (ch0, ch1) {
        map.insert(0_u32, w0);
        map.insert(1_u32, w1);
        let decoded = validate_dop_channel_map(&map, DopMarker::Even05);
        assert!(decoded.is_ok());
        if let Ok(d) = decoded {
            assert_eq!(d.get(&0), Some(&vec![0x01, 0x02, 0x03, 0x04]));
            assert_eq!(d.get(&1), Some(&vec![0xA1, 0xA2, 0xA3, 0xA4]));
        }
    }

    let mut ledger = DsdSessionLedger::new();
    assert!(
        ledger
            .register(DsdStreamEntry {
                stream_id: "track-a".to_string(),
                container: DsdContainerFormat::Dsf,
                rate: DsdRate::Dsd64,
                channel_count: 2,
                bit_order: DsdBitOrder::LsbFirst,
                data_bytes: 705_600,
            })
            .is_ok()
    );
    assert!(ledger.has_uniform_rate());
    assert_eq!(ledger.total_data_bytes(), Ok(705_600));
    if let Some(entry) = ledger.get("track-a") {
        assert_eq!(entry.estimated_duration_ms(), Ok(1000));
    }
    assert!(
        ledger
            .register(DsdStreamEntry {
                stream_id: "track-a".to_string(),
                container: DsdContainerFormat::Dff,
                rate: DsdRate::Dsd128,
                channel_count: 2,
                bit_order: DsdBitOrder::MsbFirst,
                data_bytes: 100,
            })
            .is_err()
    );
}
