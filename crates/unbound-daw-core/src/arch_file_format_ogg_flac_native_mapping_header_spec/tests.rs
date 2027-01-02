use super::*;

fn sample_stream_info() -> StreamInfo {
    StreamInfo {
        min_block_size: 4096,
        max_block_size: 4096,
        min_frame_size: 16,
        max_frame_size: 8192,
        sample_rate_hz: 48_000,
        channels: 2,
        bits_per_sample: 24,
        total_samples: 96_000,
        md5_signature: [
            0x01, 0x23, 0x45, 0x67, 0x89, 0xAB, 0xCD, 0xEF, 0x10, 0x32, 0x54, 0x76, 0x98, 0xBA,
            0xDC, 0xFE,
        ],
    }
}

fn build_id_packet(header_packet_count: u16, is_last: bool) -> Vec<u8> {
    let header = OggFlacIdentificationHeader {
        major_version: 1,
        minor_version: 0,
        header_packet_count,
        stream_info_is_last: is_last,
        stream_info: sample_stream_info(),
    };
    match header.encode() {
        Ok(bytes) => bytes,
        Err(err) => {
            assert!(false, "编码标识头失败：{err}");
            Vec::new()
        }
    }
}

fn build_metadata_packet(block_type: MetadataBlockType, is_last: bool, payload: &[u8]) -> Vec<u8> {
    let packet = OggFlacMetadataPacket {
        header: MetadataBlockHeader {
            is_last,
            block_type,
            length: payload.len() as u32,
        },
        payload: payload.to_vec(),
    };
    match packet.encode() {
        Ok(bytes) => bytes,
        Err(err) => {
            assert!(false, "编码元数据块失败：{err}");
            Vec::new()
        }
    }
}

fn encode_page(
    serial: u32,
    seq: u32,
    granule: u64,
    bos: bool,
    eos: bool,
    packets: &[&[u8]],
) -> Vec<u8> {
    let page = match OggPage::from_packets(serial, seq, granule, bos, eos, packets) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "构造 Ogg 页面失败：{err}");
            return Vec::new();
        }
    };
    match page.encode() {
        Ok(bytes) => bytes,
        Err(err) => {
            assert!(false, "编码 Ogg 页面失败：{err}");
            Vec::new()
        }
    }
}

#[test]
fn stream_info_roundtrip_and_validation() {
    let info = sample_stream_info();
    let encoded = match info.encode() {
        Ok(bytes) => bytes,
        Err(err) => {
            assert!(false, "编码 STREAMINFO 失败：{err}");
            return;
        }
    };
    assert_eq!(encoded.len(), 34);
    let parsed = match StreamInfo::parse(&encoded) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "解析 STREAMINFO 失败：{err}");
            return;
        }
    };
    assert_eq!(parsed, info);

    let mut bad_rate = info;
    bad_rate.sample_rate_hz = 0;
    assert_eq!(
        bad_rate.validate(),
        Err(OggFlacSpecError::InvalidSampleRate { rate_hz: 0 })
    );

    let mut bad_channels = info;
    bad_channels.channels = 9;
    assert_eq!(
        bad_channels.validate(),
        Err(OggFlacSpecError::InvalidChannelCount { channels: 9 })
    );

    let mut bad_block = info;
    bad_block.min_block_size = 512;
    bad_block.max_block_size = 256;
    assert_eq!(
        bad_block.validate(),
        Err(OggFlacSpecError::InvalidBlockSizeRange {
            min_size: 512,
            max_size: 256,
        })
    );
}

#[test]
fn identification_header_roundtrip_and_errors() {
    let id = OggFlacIdentificationHeader {
        major_version: 1,
        minor_version: 0,
        header_packet_count: 1,
        stream_info_is_last: false,
        stream_info: sample_stream_info(),
    };
    let encoded = match id.encode() {
        Ok(bytes) => bytes,
        Err(err) => {
            assert!(false, "编码映射头失败：{err}");
            return;
        }
    };
    assert_eq!(encoded.len(), 51);
    assert_eq!(encoded[0], 0x7F);
    assert_eq!(&encoded[1..5], b"FLAC");
    assert_eq!(&encoded[9..13], b"fLaC");

    let parsed = match OggFlacIdentificationHeader::parse(&encoded) {
        Ok(h) => h,
        Err(err) => {
            assert!(false, "解析映射头失败：{err}");
            return;
        }
    };
    assert_eq!(parsed, id);

    let mut wrong_type = encoded.clone();
    wrong_type[0] = 0x01;
    assert_eq!(
        OggFlacIdentificationHeader::parse(&wrong_type),
        Err(OggFlacSpecError::InvalidPacketType { found: 0x01 })
    );

    let mut wrong_version = encoded.clone();
    wrong_version[5] = 2;
    assert_eq!(
        OggFlacIdentificationHeader::parse(&wrong_version),
        Err(OggFlacSpecError::UnsupportedMappingVersion { major: 2, minor: 0 })
    );

    let mut wrong_marker = encoded;
    wrong_marker[9] = b'X';
    assert_eq!(
        OggFlacIdentificationHeader::parse(&wrong_marker),
        Err(OggFlacSpecError::InvalidNativeFlacMarker)
    );
}

#[test]
fn header_sequence_tracker_enforces_order_and_count() {
    let id_pkt = build_id_packet(1, false);
    let comment_pkt = build_metadata_packet(MetadataBlockType::VorbisComment, true, b"vendor");
    let audio_pkt = vec![0xFF, 0xF8, 0x01, 0x02];

    let mut tracker = HeaderSequenceTracker::new();
    assert_eq!(
        tracker.ingest_packet(&id_pkt),
        Ok(PacketRole::IdentificationHeader)
    );
    assert!(!tracker.is_audio_ready());
    assert_eq!(
        tracker.ingest_packet(&comment_pkt),
        Ok(PacketRole::MetadataHeader(MetadataBlockType::VorbisComment))
    );
    assert!(tracker.is_audio_ready());
    assert_eq!(
        tracker.ingest_packet(&audio_pkt),
        Ok(PacketRole::AudioFrame)
    );

    let mut mismatch = HeaderSequenceTracker::new();
    assert_eq!(
        mismatch.ingest_packet(&build_id_packet(2, false)),
        Ok(PacketRole::IdentificationHeader)
    );
    assert_eq!(
        mismatch.ingest_packet(&comment_pkt),
        Err(OggFlacSpecError::HeaderPacketCountMismatch {
            declared: 2,
            observed: 1,
        })
    );
}

#[test]
fn ogg_page_crc_and_exact_255_boundary() {
    let exact_255 = vec![0xAAu8; 255];
    let page = match OggPage::from_packets(7, 0, 0, true, false, &[&exact_255]) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "创建 255 字节边界页失败：{err}");
            return;
        }
    };
    assert_eq!(page.header.segment_table, vec![255, 0]);

    let encoded = match page.encode() {
        Ok(bytes) => bytes,
        Err(err) => {
            assert!(false, "编码页失败：{err}");
            return;
        }
    };
    let (decoded, consumed) = match OggPage::parse(&encoded) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "解析页失败：{err}");
            return;
        }
    };
    assert_eq!(consumed, encoded.len());
    let frags = decoded.split_packet_fragments();
    assert_eq!(frags.len(), 1);
    assert!(frags[0].ends_packet);
    assert_eq!(frags[0].data, exact_255);

    let mut corrupted = encoded;
    let last_idx = corrupted.len() - 1;
    corrupted[last_idx] ^= 0x01;
    match OggPage::parse(&corrupted) {
        Err(OggFlacSpecError::OggCrcMismatch { .. }) => {}
        other => assert!(false, "应触发 CRC 校验失败，实际结果：{other:?}"),
    }
}

#[test]
fn clean_stream_assembly_and_recovery_report() {
    let id_pkt = build_id_packet(1, false);
    let comment_pkt = build_metadata_packet(MetadataBlockType::VorbisComment, true, b"UnboundDAW");
    let audio_1 = vec![0xFF, 0xF8, 0x10, 0x20, 0x30];
    let audio_2 = vec![0xFF, 0xF8, 0x40, 0x50, 0x60];

    let mut stream = Vec::new();
    stream.extend_from_slice(&encode_page(42, 0, 0, true, false, &[&id_pkt]));
    stream.extend_from_slice(&encode_page(42, 1, 0, false, false, &[&comment_pkt]));
    stream.extend_from_slice(&encode_page(42, 2, 4096, false, false, &[&audio_1]));
    stream.extend_from_slice(&encode_page(42, 3, 8192, false, true, &[&audio_2]));

    let report = recover_ogg_flac_stream(&stream, 65_536);
    assert_eq!(report.health, RecoveryHealth::Clean);
    assert_eq!(report.pages_accepted, 4);
    assert_eq!(report.packets_assembled, 4);
    assert_eq!(report.header_packets_verified, 2);
    assert_eq!(report.audio_packets_seen, 2);
    assert_eq!(report.bytes_skipped, 0);
    assert!(report.anomalies.is_empty());
}

#[test]
fn stream_recovery_handles_noise_crc_corruption_and_missing_eos() {
    let id_pkt = build_id_packet(0, true);
    let audio_1 = vec![0xFF, 0xF8, 0xAA, 0xBB];
    let audio_2 = vec![0xFF, 0xF8, 0xCC, 0xDD];

    let page0 = encode_page(99, 0, 0, true, false, &[&id_pkt]);
    let mut bad_page1 = encode_page(99, 1, 4096, false, false, &[&audio_1]);
    let last_idx = bad_page1.len() - 1;
    bad_page1[last_idx] ^= 0xFF;
    let page2 = encode_page(99, 2, 8192, false, false, &[&audio_2]);

    let mut stream = Vec::new();
    stream.extend_from_slice(b"NOISE123");
    stream.extend_from_slice(&page0);
    stream.extend_from_slice(&bad_page1);
    stream.extend_from_slice(&page2);

    let report = recover_ogg_flac_stream(&stream, 65_536);
    assert_eq!(report.pages_accepted, 2);
    assert_eq!(report.header_packets_verified, 1);
    assert_eq!(report.audio_packets_seen, 1);
    assert!(report.bytes_skipped >= 12);
    assert!(report.anomaly_counts.contains_key(&AnomalyKind::LostSync));
    assert!(report.anomaly_counts.contains_key(&AnomalyKind::BadCrc));
    assert!(
        report
            .anomaly_counts
            .contains_key(&AnomalyKind::SequenceGap)
    );
    assert!(
        report
            .anomaly_counts
            .contains_key(&AnomalyKind::UnclosedStreamAtEof)
    );
    assert_ne!(report.health, RecoveryHealth::Clean);
}

#[test]
fn packet_assembler_reassembles_cross_page_packet() {
    let id_pkt = build_id_packet(0, true);
    let large_audio: Vec<u8> = (0..600).map(|i| (i % 251) as u8).collect();
    let split_at = 510usize;

    let seg0 = vec![255u8, 255u8];
    let body0 = large_audio[..split_at].to_vec();
    let seg1 = vec![90u8];
    let body1 = large_audio[split_at..].to_vec();

    let p0 = match OggPage::from_packets(11, 0, 0, true, false, &[&id_pkt]) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "创建 BOS 页失败：{err}");
            return;
        }
    };
    let p1 = match OggPage::new(11, 1, u64::MAX, false, false, false, seg0, body0) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "创建续接起始页失败：{err}");
            return;
        }
    };
    let p2 = match OggPage::new(11, 2, 4096, true, false, true, seg1, body1) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "创建续接结束页失败：{err}");
            return;
        }
    };

    let mut assembler = PacketAssembler::new(4096);
    assert!(matches!(assembler.push_page(&p0), Ok(v) if v.len() == 1));
    assert!(matches!(assembler.push_page(&p1), Ok(v) if v.is_empty()));
    match assembler.push_page(&p2) {
        Ok(packets) => {
            assert_eq!(packets.len(), 1);
            assert_eq!(packets[0].role, PacketRole::AudioFrame);
            assert_eq!(packets[0].granule_position, 4096);
            assert_eq!(packets[0].data, large_audio);
        }
        Err(err) => assert!(false, "跨页重组失败：{err}"),
    }
}
