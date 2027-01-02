use super::*;

fn sample_sdp() -> &'static str {
    concat!(
        "v=0\r\n",
        "o=- 123456789 2 IN IP4 10.0.10.5\r\n",
        "s=Main Console Out\r\n",
        "i=AES67 Stereo Feed\r\n",
        "c=IN IP4 239.69.12.34/32\r\n",
        "t=0 0\r\n",
        "m=audio 5004 RTP/AVP 96\r\n",
        "a=rtpmap:96 L24/48000/2\r\n",
        "a=ptime:1\r\n",
        "a=ts-refclk:ptp=IEEE1588-2008:00-1B-21-FF-FE-34-56-78:0\r\n",
        "a=mediaclk:direct=4800\r\n",
        "a=recvonly\r\n",
    )
}

#[test]
fn parse_and_roundtrip_valid_aes67_sdp() -> Result<(), Aes67SdpError> {
    let session = Aes67SdpSession::parse_sdp(sample_sdp())?;
    assert_eq!(session.version, 0);
    assert_eq!(session.session_name, "Main Console Out");
    assert_eq!(session.session_info.as_deref(), Some("AES67 Stereo Feed"));
    assert_eq!(session.media.encoding, Aes67Encoding::L24);
    assert_eq!(session.media.payload_type, 96);
    assert_eq!(session.media.sample_rate_hz, 48_000);
    assert_eq!(session.media.channels, 2);
    assert_eq!(session.media.packet_time_us, 1000);
    assert_eq!(session.media.samples_per_packet(), 48);
    assert_eq!(session.media.payload_bytes_per_packet(), 288);
    assert_eq!(session.media.endpoint.rtp_port, 5004);
    assert_eq!(session.media.endpoint.rtcp_port, 5005);
    assert!(session.media.endpoint.is_aes67_recommended_range());
    assert!(!session.media.endpoint.is_link_local());
    assert_eq!(session.media.clock_binding.domain, 0);
    assert_eq!(session.media.clock_binding.media_clock_offset, 4800);
    assert_eq!(
        session.media.clock_binding.grandmaster_id.to_hyphen_hex(),
        "00-1B-21-FF-FE-34-56-78"
    );
    assert!(session.media.recv_only);

    let encoded = session.to_sdp_string();
    let reparsed = Aes67SdpSession::parse_sdp(&encoded)?;
    assert_eq!(session, reparsed);
    Ok(())
}

#[test]
fn reject_empty_and_invalid_sdp_lines() {
    assert_eq!(
        Aes67SdpSession::parse_sdp("   "),
        Err(Aes67SdpError::EmptyDocument)
    );
    let err = Aes67SdpSession::parse_sdp("invalid_line");
    assert!(matches!(
        err,
        Err(Aes67SdpError::InvalidLineFormat { line: 1, .. })
    ));
}

#[test]
fn reject_non_multicast_and_odd_ports() {
    let unicast = sample_sdp().replace("239.69.12.34/32", "192.168.1.10/32");
    assert!(matches!(
        Aes67SdpSession::parse_sdp(&unicast),
        Err(Aes67SdpError::NotMulticastAddress { .. })
    ));

    let odd_port = sample_sdp().replace("m=audio 5004", "m=audio 5005");
    assert_eq!(
        Aes67SdpSession::parse_sdp(&odd_port),
        Err(Aes67SdpError::OddRtpPort { port: 5005 })
    );

    let low_port = sample_sdp().replace("m=audio 5004", "m=audio 500");
    assert_eq!(
        Aes67SdpSession::parse_sdp(&low_port),
        Err(Aes67SdpError::PortOutOfRange { port: 500 })
    );
}

#[test]
fn reject_unsupported_codec_sample_rate_and_channels() {
    let bad_codec = sample_sdp().replace("L24/48000/2", "PCMU/48000/2");
    assert!(matches!(
        Aes67SdpSession::parse_sdp(&bad_codec),
        Err(Aes67SdpError::UnsupportedCodec { .. })
    ));

    let bad_rate = sample_sdp().replace("L24/48000/2", "L24/32000/2");
    assert_eq!(
        Aes67SdpSession::parse_sdp(&bad_rate),
        Err(Aes67SdpError::UnsupportedSampleRate {
            sample_rate_hz: 32_000
        })
    );

    let bad_ch = sample_sdp().replace("L24/48000/2", "L16/48000/128");
    assert_eq!(
        Aes67SdpSession::parse_sdp(&bad_ch),
        Err(Aes67SdpError::InvalidChannelCount { channels: 128 })
    );
}

#[test]
fn parse_fractional_ptime_and_traceable_ptp() -> Result<(), Aes67SdpError> {
    let sdp = sample_sdp()
        .replace("a=ptime:1", "a=ptime:0.25")
        .replace("L24/48000/2", "L16/96000/4")
        .replace(
            "a=ts-refclk:ptp=IEEE1588-2008:00-1B-21-FF-FE-34-56-78:0",
            "a=ts-refclk:ptp=IEEE1588-2008:traceable",
        );
    let session = Aes67SdpSession::parse_sdp(&sdp)?;
    assert_eq!(session.media.encoding, Aes67Encoding::L16);
    assert_eq!(session.media.packet_time_us, 250);
    assert_eq!(session.media.samples_per_packet(), 24);
    assert_eq!(session.media.payload_bytes_per_packet(), 192);
    assert!(session.media.clock_binding.traceable);
    assert_eq!(
        session.media.clock_binding.to_ts_refclk_attr(),
        "ptp=IEEE1588-2008:traceable"
    );
    Ok(())
}

#[test]
fn sap_packet_encode_decode_and_registry_lifecycle() -> Result<(), Aes67SdpError> {
    assert_eq!(SapPacketHeader::sap_multicast_port(), 9875);
    let header = SapPacketHeader {
        version: 1,
        is_ipv6: false,
        kind: SapMessageKind::Announcement,
        is_encrypted: false,
        is_compressed: false,
        auth_length: 0,
        msg_id_hash: 0x1A2B,
        originating_source: Ipv4Addr::new(10, 0, 10, 5),
        payload_type: "application/sdp".to_string(),
    };
    let packet = header.encode_packet(sample_sdp());

    let mut registry = Aes67SessionRegistry::new(Some(0))?;
    let key = registry.ingest_sap_packet(&packet, 100)?;
    assert_eq!(key, "10.0.10.5:123456789");
    assert_eq!(registry.active_count(), 1);
    assert_eq!(registry.seen_hash_count(), 1);
    assert_eq!(registry.active_keys(), vec![key.clone()]);

    let conflict_err = registry.check_port_available(Ipv4Addr::new(239, 69, 12, 34), 5004);
    assert!(matches!(
        conflict_err,
        Err(Aes67SdpError::PortConflict { .. })
    ));

    let other_sdp = sample_sdp()
        .replace("123456789", "999999999")
        .replace("239.69.12.34/32", "239.69.12.35/32");
    let other_hdr = SapPacketHeader {
        msg_id_hash: 0x3C4D,
        ..header.clone()
    };
    let other_pkt = other_hdr.encode_packet(&other_sdp);
    let other_key = registry.ingest_sap_packet(&other_pkt, 200)?;
    assert_eq!(registry.active_count(), 2);

    let bad_clock = PtpClockBinding::new(
        PtpGrandmasterId::from_octets([0x00, 0x1B, 0x21, 0xFF, 0xFE, 0xAA, 0xBB, 0xCC]),
        7,
        0,
        false,
    )?;
    assert_eq!(
        registry.rebind_ptp_clock(&key, bad_clock),
        Err(Aes67SdpError::ClockDomainMismatch {
            expected_domain: 0,
            actual_domain: 7
        })
    );

    let valid_clock = PtpClockBinding::new(
        PtpGrandmasterId::from_octets([0x00, 0x1B, 0x21, 0xFF, 0xFE, 0xAA, 0xBB, 0xCC]),
        0,
        9600,
        false,
    )?;
    registry.rebind_ptp_clock(&key, valid_clock)?;
    let rec = registry.get_session(&key);
    assert!(rec.is_some());
    if let Some(found) = rec {
        assert_eq!(found.session.media.clock_binding.media_clock_offset, 9600);
    }

    let pruned = registry.prune_expired(450);
    assert_eq!(pruned, 1);
    assert_eq!(registry.active_count(), 1);
    assert!(registry.get_session(&key).is_none());
    assert!(registry.get_session(&other_key).is_some());

    let del_hdr = SapPacketHeader {
        kind: SapMessageKind::Deletion,
        msg_id_hash: 0x3C4E,
        ..other_hdr
    };
    let del_pkt = del_hdr.encode_packet(&other_sdp);
    let _ = registry.ingest_sap_packet(&del_pkt, 460)?;
    assert_eq!(registry.active_count(), 0);
    Ok(())
}

#[test]
fn detect_port_conflict_across_sessions() -> Result<(), Aes67SdpError> {
    let mut registry = Aes67SessionRegistry::new(None)?;
    let hdr1 = SapPacketHeader {
        version: 1,
        is_ipv6: false,
        kind: SapMessageKind::Announcement,
        is_encrypted: false,
        is_compressed: false,
        auth_length: 0,
        msg_id_hash: 1,
        originating_source: Ipv4Addr::new(10, 0, 10, 5),
        payload_type: "application/sdp".to_string(),
    };
    let _ = registry.ingest_sap_packet(&hdr1.encode_packet(sample_sdp()), 10)?;

    let sdp2 = sample_sdp().replace("123456789", "222222222");
    let hdr2 = SapPacketHeader {
        msg_id_hash: 2,
        ..hdr1
    };
    let err = registry.ingest_sap_packet(&hdr2.encode_packet(&sdp2), 20);
    assert!(matches!(err, Err(Aes67SdpError::PortConflict { .. })));
    Ok(())
}

#[test]
fn error_messages_are_chinese_and_ptp_domain_checked() {
    let err = Aes67SdpError::InvalidPtpDomain { domain: 200 };
    assert!(err.to_string().contains("PTP 域号"));
    assert_eq!(
        Aes67SessionRegistry::new(Some(200)).err(),
        Some(Aes67SdpError::InvalidPtpDomain { domain: 200 })
    );
    assert!(matches!(
        PtpGrandmasterId::parse("00-11-22"),
        Err(Aes67SdpError::InvalidPtpGrandmasterId { .. })
    ));
}
