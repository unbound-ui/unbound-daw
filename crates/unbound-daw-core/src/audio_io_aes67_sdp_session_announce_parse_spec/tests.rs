use super::*;

fn sample_aes67_sdp() -> &'static str {
    "v=0\r\n\
     o=- 1700000001 1 IN IP4 192.168.10.20\r\n\
     s=MainMix-TX1\r\n\
     i=AES67 Stereo Feed\r\n\
     c=IN IP4 239.69.1.10/32\r\n\
     t=0 0\r\n\
     m=audio 5004 RTP/AVP 96\r\n\
     a=rtpmap:96 L24/48000/2\r\n\
     a=ptime:1\r\n\
     a=ts-refclk:ptp=IEEE1588-2008:00-1D-C1-FF-FE-01-02-03:0\r\n\
     a=mediaclk:direct=0\r\n\
     a=fmtp:96 channel-order=SMPTE2110.(L,R)\r\n\
     a=source-filter: incl IN IP4 239.69.1.10 192.168.10.20\r\n"
}

#[test]
fn parse_valid_aes67_sdp() -> Result<(), SdpParseError> {
    let spec = parse_aes67_sdp(sample_aes67_sdp())?;
    assert_eq!(spec.version, 0);
    assert_eq!(spec.session_name, "MainMix-TX1");
    assert_eq!(spec.session_info.as_deref(), Some("AES67 Stereo Feed"));
    assert_eq!(spec.endpoint.address, [239, 69, 1, 10]);
    assert_eq!(spec.endpoint.ttl, 32);
    assert_eq!(spec.endpoint.port, 5004);
    assert_eq!(spec.payload_type, 96);
    assert_eq!(spec.encoding, AudioEncoding::L24);
    assert_eq!(spec.sample_rate_hz, 48_000);
    assert_eq!(spec.channel_count, 2);
    assert!((spec.packet_time_us - 1000.0).abs() < 0.01);
    assert_eq!(spec.samples_per_packet, 48);
    assert_eq!(spec.bandwidth_kbps_estimate, 2304);
    assert!(spec.has_ptp_clock_sync());
    assert!(spec.is_aes67_compliant());
    assert_eq!(spec.source_filter_ip.as_deref(), Some("192.168.10.20"));
    assert_eq!(
        spec.ref_clk,
        Some(RefClkSource::Ptp {
            version: PtpVersion::Ieee1588_2008,
            grandmaster_id: "00-1D-C1-FF-FE-01-02-03".to_string(),
            domain: Some(0),
            traceable: false,
        })
    );
    assert_eq!(spec.media_clk, Some(MediaClkMode::Direct { offset: 0 }));
    let roles = spec.channel_roles_set();
    assert!(roles.contains("L"));
    assert!(roles.contains("R"));
    assert_eq!(roles.len(), 2);
    Ok(())
}

#[test]
fn parse_sap_packet_with_sdp() -> Result<(), SdpParseError> {
    let mut pkt = vec![0x20, 0x00, 0xAB, 0xCD, 192, 168, 10, 20];
    pkt.extend_from_slice(b"application/sdp\0");
    pkt.extend_from_slice(sample_aes67_sdp().as_bytes());
    let msg = parse_sap_packet(&pkt)?;
    assert_eq!(msg.header.version, 1);
    assert!(!msg.header.is_ipv6);
    assert!(!msg.header.is_deletion);
    assert_eq!(msg.header.msg_id_hash, 0xABCD);
    assert_eq!(msg.header.origin_ip, [192, 168, 10, 20]);
    assert_eq!(msg.header.payload_type, "application/sdp");
    assert_eq!(msg.stream.session_name, "MainMix-TX1");
    Ok(())
}

#[test]
fn parse_sap_rejects_bad_header() {
    let short = [0x20u8, 0x00, 0x01];
    assert!(matches!(
        parse_sap_packet(&short),
        Err(SdpParseError::InvalidSapHeader(_))
    ));
    let bad_ver = [0x40u8, 0x00, 0x00, 0x01, 10, 0, 0, 1];
    assert!(matches!(
        parse_sap_packet(&bad_ver),
        Err(SdpParseError::InvalidSapHeader(_))
    ));
    let ipv6_flag = [0x30u8, 0x00, 0x00, 0x01, 10, 0, 0, 1];
    assert!(matches!(
        parse_sap_packet(&ipv6_flag),
        Err(SdpParseError::InvalidSapHeader(_))
    ));
}

#[test]
fn reject_empty_and_non_multicast_sdp() {
    assert!(matches!(
        parse_aes67_sdp("   "),
        Err(SdpParseError::EmptyPayload)
    ));
    assert!(matches!(
        validate_aes67_multicast_ip("192.168.1.1"),
        Err(SdpParseError::InvalidMulticastAddress(_))
    ));
    assert!(matches!(
        validate_aes67_multicast_ip("240.0.0.1"),
        Err(SdpParseError::InvalidMulticastAddress(_))
    ));
}

#[test]
fn reject_odd_port_and_unsupported_rate() {
    let odd_port = sample_aes67_sdp().replace("5004", "5005");
    assert!(matches!(
        parse_aes67_sdp(&odd_port),
        Err(SdpParseError::InvalidPort(_))
    ));
    let bad_rate = sample_aes67_sdp().replace("48000", "32000");
    assert!(matches!(
        parse_aes67_sdp(&bad_rate),
        Err(SdpParseError::InvalidSampleRate(32000))
    ));
}

#[test]
fn reject_channel_mapping_mismatch() {
    let bad_map = sample_aes67_sdp().replace("SMPTE2110.(L,R)", "SMPTE2110.(L,R,C)");
    assert!(matches!(
        parse_aes67_sdp(&bad_map),
        Err(SdpParseError::ChannelMappingMismatch {
            declared: 2,
            mapped: 3,
        })
    ));
}

#[test]
fn reject_missing_required_and_duplicate_media() {
    let missing_s = sample_aes67_sdp().replace("s=MainMix-TX1\r\n", "");
    assert!(matches!(
        parse_aes67_sdp(&missing_s),
        Err(SdpParseError::MissingRequiredField { field: "s" })
    ));
    let dup_m = format!("{}{}", sample_aes67_sdp(), "m=audio 5006 RTP/AVP 96\r\n");
    assert!(matches!(
        parse_aes67_sdp(&dup_m),
        Err(SdpParseError::DuplicateMediaSection)
    ));
}

#[test]
fn routing_table_and_conflict_detection() -> Result<(), SdpParseError> {
    let s1 = parse_aes67_sdp(sample_aes67_sdp())?;
    let s2_sdp = sample_aes67_sdp()
        .replace("MainMix-TX1", "AuxFeed-TX2")
        .replace("239.69.1.10", "239.69.1.11");
    let s2 = parse_aes67_sdp(&s2_sdp)?;
    let s3_sdp = sample_aes67_sdp().replace("MainMix-TX1", "Conflict-TX3");
    let s3 = parse_aes67_sdp(&s3_sdp)?;

    let table = build_sdp_routing_table(&[s1.clone(), s2.clone()]);
    assert_eq!(table.len(), 2);
    assert!(table.contains_key("239.69.1.10:5004"));
    assert!(table.contains_key("239.69.1.11:5004"));

    let conflicts = detect_multicast_conflicts(&[s1, s2, s3]);
    assert_eq!(conflicts.len(), 1);
    assert!(conflicts.contains("239.69.1.10:5004"));
    Ok(())
}

#[test]
fn parse_traceable_ptp_and_surround_mapping() -> Result<(), SdpParseError> {
    let surround_sdp = "v=0\n\
        o=- 2 2 IN IP4 10.0.0.5\n\
        s=SurroundBus\n\
        c=IN IP4 239.69.2.1/16\n\
        t=0 0\n\
        m=audio 5008 RTP/AVP 97\n\
        a=rtpmap:97 L16/48000/6\n\
        a=framecount:12\n\
        a=ts-refclk:ptp=IEEE1588-2008:traceable\n\
        a=mediaclk:sender\n\
        a=fmtp:97 channel-order=AES67.(L,R,C,LFE,Ls,Rs)\n";
    let spec = parse_aes67_sdp(surround_sdp)?;
    assert_eq!(spec.channel_count, 6);
    assert_eq!(spec.samples_per_packet, 12);
    assert!((spec.packet_time_us - 250.0).abs() < 0.01);
    assert_eq!(spec.media_clk, Some(MediaClkMode::Sender));
    assert!(spec.is_aes67_compliant());
    assert_eq!(spec.channel_order.len(), 6);
    assert_eq!(spec.channel_order[3].role, ChannelRole::Lfe);
    Ok(())
}
