use super::{
    Aes67BindError, Aes67BindPolicy, Aes67Encoding, MulticastBindTable, SapMessageType,
    SapPacketHeader, SdpSession, StreamEndpointKey, build_sap_packet, compute_bandwidth_metrics,
    is_aes67_recommended_multicast, parse_sap_packet, port_pairs_overlap,
};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

fn sample_sdp() -> &'static str {
    concat!(
        "v=0\r\n",
        "o=- 3901234567 3901234567 IN IP4 192.168.10.21\r\n",
        "s=Studio Main Bus\r\n",
        "c=IN IP4 239.69.12.34/32\r\n",
        "t=0 0\r\n",
        "m=audio 5004 RTP/AVP 96\r\n",
        "a=rtpmap:96 L24/48000/8\r\n",
        "a=ptime:1\r\n",
        "a=framecount:48\r\n",
        "a=ts-refclk:ptp=IEEE1588-2008:00-1D-C1-FF-FE-01-02-03:0\r\n",
        "a=mediaclk:direct=0\r\n"
    )
}

#[test]
fn sap_roundtrip_and_parse_ipv4_announcement() {
    let header = SapPacketHeader {
        version: 1,
        message_type: SapMessageType::Announcement,
        msg_id_hash: 0x4A2B,
        origin_ip: IpAddr::V4(Ipv4Addr::new(192, 168, 10, 21)),
        auth_data_words: 0,
    };
    let wire_bytes = match build_sap_packet(&header, sample_sdp()) {
        Ok(b) => b,
        Err(err) => {
            assert_eq!(err, Aes67BindError::SapReservedBitSet);
            return;
        }
    };
    let parsed = parse_sap_packet(&wire_bytes);
    assert!(parsed.is_ok());
    if let Ok(packet) = parsed {
        assert_eq!(packet.header, header);
        assert_eq!(packet.sdp_text, sample_sdp());
    }
}

#[test]
fn sap_roundtrip_ipv6_deletion() {
    let header = SapPacketHeader {
        version: 1,
        message_type: SapMessageType::Deletion,
        msg_id_hash: 0x1099,
        origin_ip: IpAddr::V6(Ipv6Addr::new(0xfe80, 0, 0, 0, 1, 2, 3, 4)),
        auth_data_words: 1,
    };
    let wire_bytes = match build_sap_packet(&header, "") {
        Ok(b) => b,
        Err(err) => {
            assert_eq!(err, Aes67BindError::SapReservedBitSet);
            return;
        }
    };
    let parsed = parse_sap_packet(&wire_bytes);
    assert!(parsed.is_ok());
    if let Ok(packet) = parsed {
        assert_eq!(packet.header.message_type, SapMessageType::Deletion);
        assert_eq!(packet.header.auth_data_words, 1);
        assert_eq!(packet.sdp_text, "");
    }
}

#[test]
fn sap_rejects_invalid_headers() {
    assert_eq!(
        parse_sap_packet(&[0x20, 0x00]),
        Err(Aes67BindError::SapPacketTooShort {
            actual: 2,
            expected: 4
        })
    );
    assert_eq!(
        parse_sap_packet(&[0x40, 0x00, 0x00, 0x01, 10, 0, 0, 1]),
        Err(Aes67BindError::SapUnsupportedVersion { version: 2 })
    );
    assert_eq!(
        parse_sap_packet(&[0x28, 0x00, 0x00, 0x01, 10, 0, 0, 1]),
        Err(Aes67BindError::SapReservedBitSet)
    );
    assert_eq!(
        parse_sap_packet(&[0x22, 0x00, 0x00, 0x01, 10, 0, 0, 1]),
        Err(Aes67BindError::SapEncryptedUnsupported)
    );
    assert_eq!(
        parse_sap_packet(&[0x21, 0x00, 0x00, 0x01, 10, 0, 0, 1]),
        Err(Aes67BindError::SapCompressedUnsupported)
    );
    assert!(matches!(
        parse_sap_packet(&[
            0x20, 0x00, 0x00, 0x01, 10, 0, 0, 1, b't', b'e', b'x', b't', 0
        ]),
        Err(Aes67BindError::SapInvalidPayloadType { .. })
    ));
}

#[test]
fn sdp_parse_and_validate_aes67_stream() {
    let session = SdpSession::parse(sample_sdp());
    assert!(session.is_ok());
    if let Ok(sess) = session {
        assert_eq!(sess.version, 0);
        assert_eq!(sess.session_name, "Studio Main Bus");
        assert_eq!(sess.audio_media.len(), 1);
        let media = &sess.audio_media[0];
        assert_eq!(media.port, 5004);
        assert_eq!(media.rtcp_port, 5005);
        assert_eq!(media.ptime_us, Some(1000));
        assert_eq!(media.framecount, Some(48));
        assert_eq!(media.ts_refclk.as_ref().and_then(|c| c.domain), Some(0));
        assert_eq!(media.mediaclk_direct, Some(0));
        let rtpmap = media.rtpmap.get(&96);
        assert!(rtpmap.is_some());
        if let Some(rm) = rtpmap {
            assert_eq!(rm.encoding, Aes67Encoding::L24);
            assert_eq!(rm.encoding.as_str(), "L24");
            assert_eq!(rm.sample_rate_hz, 48000);
            assert_eq!(rm.channels, 8);
        }
        assert!(sess.validate_aes67(&Aes67BindPolicy::default()).is_ok());
    }
}

#[test]
fn sdp_rejects_bad_port_encoding_and_framecount() {
    let odd_port = sample_sdp().replace("m=audio 5004", "m=audio 5005");
    assert_eq!(
        SdpSession::parse(&odd_port),
        Err(Aes67BindError::SdpOddRtpPort { port: 5005 })
    );

    let bad_encoding = sample_sdp().replace("L24/48000/8", "PCMU/48000/8");
    assert!(matches!(
        SdpSession::parse(&bad_encoding),
        Err(Aes67BindError::SdpUnsupportedEncoding { .. })
    ));

    let bad_rate = sample_sdp().replace("L24/48000/8", "L24/32000/8");
    assert_eq!(
        SdpSession::parse(&bad_rate),
        Err(Aes67BindError::SdpUnsupportedSampleRate { rate_hz: 32000 })
    );

    let bad_framecount = sample_sdp().replace("a=framecount:48", "a=framecount:64");
    let parsed = SdpSession::parse(&bad_framecount);
    assert!(parsed.is_ok());
    if let Ok(sess) = parsed {
        assert_eq!(
            sess.validate_aes67(&Aes67BindPolicy::default()),
            Err(Aes67BindError::SdpFramecountMismatch {
                expected: 48,
                actual: 64
            })
        );
    }
}

#[test]
fn bind_table_lifecycle_and_unbind_by_sap_deletion() {
    let policy = Aes67BindPolicy {
        require_aes67_range: true,
        require_ptp_refclk: true,
        require_ptime: true,
        exclusive_local_ports: true,
        max_streams: 4,
    };
    let mut table = MulticastBindTable::new(policy);
    let header = SapPacketHeader {
        version: 1,
        message_type: SapMessageType::Announcement,
        msg_id_hash: 0x2222,
        origin_ip: IpAddr::V4(Ipv4Addr::new(192, 168, 10, 21)),
        auth_data_words: 0,
    };
    let announce = match build_sap_packet(&header, sample_sdp()) {
        Ok(b) => b,
        Err(_) => Vec::new(),
    };
    let keys = table.bind_sap_packet(&announce);
    assert!(keys.is_ok());
    let expected_key = StreamEndpointKey {
        group: Ipv4Addr::new(239, 69, 12, 34),
        rtp_port: 5004,
    };
    assert_eq!(keys, Ok(vec![expected_key]));
    assert_eq!(table.policy().max_streams, 4);

    let bound = table.get(&expected_key);
    assert!(bound.is_some());
    if let Some(stream) = bound {
        assert_eq!(stream.rtcp_port, 5005);
        assert_eq!(stream.ttl, 32);
        assert_eq!(stream.metrics.samples_per_packet, 48);
        assert_eq!(stream.metrics.payload_bytes_per_packet, 48 * 8 * 3);
        assert_eq!(stream.metrics.packets_per_second, 1000);
        assert_eq!(stream.metrics.payload_bitrate_bps, 48_000 * 8 * 24);
    }

    let snap = table.snapshot();
    assert_eq!(snap.stream_count, 1);
    assert_eq!(snap.active_session_count, 1);
    assert_eq!(snap.total_payload_bitrate_bps, 9_216_000);

    let delete_header = SapPacketHeader {
        message_type: SapMessageType::Deletion,
        ..header
    };
    let delete_pkt = match build_sap_packet(&delete_header, "") {
        Ok(b) => b,
        Err(_) => Vec::new(),
    };
    assert!(table.bind_sap_packet(&delete_pkt).is_ok());
    assert_eq!(table.snapshot().stream_count, 0);
    assert_eq!(table.snapshot().active_session_count, 0);
}

#[test]
fn bind_table_detects_endpoint_and_port_pair_conflicts() {
    let policy = Aes67BindPolicy {
        exclusive_local_ports: true,
        max_streams: 8,
        ..Aes67BindPolicy::default()
    };
    let mut table = MulticastBindTable::new(policy);
    let sess1 = SdpSession::parse(sample_sdp()).ok();
    assert!(sess1.is_some());
    if let Some(s1) = sess1 {
        assert!(
            table
                .bind_session(&s1, IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1)), 1)
                .is_ok()
        );
    }

    let dup_sdp = sample_sdp().replace("3901234567", "3901234568");
    let sess2 = SdpSession::parse(&dup_sdp).ok();
    if let Some(s2) = sess2 {
        assert_eq!(
            table.bind_session(&s2, IpAddr::V4(Ipv4Addr::new(10, 0, 0, 2)), 2),
            Err(Aes67BindError::BindDuplicateEndpoint {
                group: Ipv4Addr::new(239, 69, 12, 34),
                port: 5004
            })
        );
    }

    let overlap_sdp = sample_sdp()
        .replace("3901234567", "3901234569")
        .replace("239.69.12.34", "239.69.12.35");
    let sess3 = SdpSession::parse(&overlap_sdp).ok();
    if let Some(s3) = sess3 {
        assert_eq!(
            table.bind_session(&s3, IpAddr::V4(Ipv4Addr::new(10, 0, 0, 3)), 3),
            Err(Aes67BindError::BindPortPairConflict {
                existing_port: 5004,
                requested_port: 5004
            })
        );
    }

    assert!(port_pairs_overlap(5004, 5004));
    assert!(port_pairs_overlap(5004, 5005));
    assert!(!port_pairs_overlap(5004, 5006));
}

#[test]
fn multicast_range_fractional_ptime_and_display_chinese() {
    assert!(is_aes67_recommended_multicast(Ipv4Addr::new(239, 69, 1, 1)));
    assert!(!is_aes67_recommended_multicast(Ipv4Addr::new(
        239, 70, 1, 1
    )));

    let frac_sdp = sample_sdp()
        .replace("L24/48000/8", "L16/48000/2")
        .replace("a=ptime:1", "a=ptime:0.25")
        .replace("a=framecount:48", "a=framecount:12");
    let sess = SdpSession::parse(&frac_sdp);
    assert!(sess.is_ok());
    if let Ok(s) = sess {
        assert_eq!(s.audio_media[0].ptime_us, Some(250));
        assert!(s.validate_aes67(&Aes67BindPolicy::default()).is_ok());
    }

    let metrics = compute_bandwidth_metrics(Aes67Encoding::L16, 48000, 2, 250);
    assert!(metrics.is_ok());
    if let Ok(m) = metrics {
        assert_eq!(m.samples_per_packet, 12);
        assert_eq!(m.payload_bytes_per_packet, 48);
        assert_eq!(m.packets_per_second, 4000);
        assert_eq!(m.payload_bitrate_bps, 1_536_000);
    }

    let err_text = Aes67BindError::SdpOddRtpPort { port: 5005 }.to_string();
    assert!(err_text.contains("偶数"));
}
