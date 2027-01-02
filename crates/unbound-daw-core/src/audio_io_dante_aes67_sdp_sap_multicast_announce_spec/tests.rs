use super::*;

fn sample_dante_sdp() -> &'static str {
    "v=0\r\n\
o=- 1700001 1 IN IP4 192.168.10.20\r\n\
s=FOH-Console : Main-LR\r\n\
i=Dante AES67 Tx Flow\r\n\
c=IN IP4 239.69.10.1/32\r\n\
t=0 0\r\n\
a=keywds:Dante\r\n\
m=audio 5004 RTP/AVP 96\r\n\
a=rtpmap:96 L24/48000/2\r\n\
a=ptime:1\r\n\
a=ts-refclk:ptp=IEEE1588-2008:00-1D-C1-FF-FE-01-02-03:0\r\n\
a=mediaclk:direct=0\r\n\
a=recvonly\r\n"
}

fn sample_aes67_sdp(version: u32, addr: &str, rate: u32) -> String {
    format!(
        "v=0\r\n\
o=studio 9001 {version} IN IP4 10.0.0.5\r\n\
s=Stagebox-A\r\n\
c=IN IP4 {addr}/32\r\n\
t=0 0\r\n\
m=audio 5004 RTP/AVP 97\r\n\
a=rtpmap:97 L24/{rate}/8\r\n\
a=ptime:1\r\n\
a=ts-refclk:ptp=IEEE1588-2008:AA-BB-CC-FF-FE-11-22-33:0\r\n\
a=mediaclk:direct=128\r\n"
    )
}

#[test]
fn sap_defaults_match_standard() {
    let addr = sap_multicast_ipv4();
    assert!(addr.is_sap_global_announce());
    assert!(addr.is_multicast());
    assert_eq!(addr.to_string(), "239.255.255.255");
    assert_eq!(sap_multicast_port(), 9875);
}

#[test]
fn parse_and_roundtrip_sap_packet() -> Result<(), SdpSapSpecError> {
    let origin = parse_ipv4("192.168.10.20")?;
    let sdp = parse_sdp(sample_dante_sdp(), true, true, true)?;
    let hash = compute_sap_msg_id_hash(origin, &sdp.origin.session_id, &sdp.origin.session_version);
    let packet = build_sap_announcement(&sdp, origin, hash)?;
    let wire = encode_sap_packet(&packet)?;
    let decoded = parse_sap_packet(&wire)?;
    assert_eq!(decoded.header.version, 1);
    assert_eq!(decoded.header.kind, SapMessageKind::Announcement);
    assert_eq!(decoded.header.originating_source, origin);
    assert_eq!(decoded.header.msg_id_hash, hash);
    assert_eq!(decoded.header.payload_type, "application/sdp");
    let reparsed = parse_sdp(&decoded.payload, true, true, true)?;
    assert_eq!(reparsed.session_name, "FOH-Console : Main-LR");
    assert_eq!(
        reparsed.connection.multicast_address.to_string(),
        "239.69.10.1"
    );
    assert_eq!(reparsed.audio_media.encoding, AudioEncoding::L24);
    assert_eq!(reparsed.audio_media.sample_rate_hz, 48000);
    assert_eq!(reparsed.audio_media.channels, 2);
    assert_eq!(reparsed.audio_media.ptime_us, Some(1000));
    assert_eq!(
        classify_stream_origin(&reparsed),
        StreamOriginKind::DanteAes67
    );
    assert!(validate_aes67_compliance(&reparsed).is_empty());
    Ok(())
}

#[test]
fn reject_invalid_sap_headers() {
    assert!(matches!(
        parse_sap_packet(&[]),
        Err(SdpSapSpecError::EmptyInput)
    ));
    assert!(matches!(
        parse_sap_packet(&[0x20, 0x00, 0x01]),
        Err(SdpSapSpecError::PacketTooShort { .. })
    ));
    let mut bad_ver = [0u8; 16];
    bad_ver[0] = 0x40;
    assert!(matches!(
        parse_sap_packet(&bad_ver),
        Err(SdpSapSpecError::UnsupportedSapVersion { version: 2 })
    ));
    let mut encrypted = [0u8; 16];
    encrypted[0] = 0x22;
    assert!(matches!(
        parse_sap_packet(&encrypted),
        Err(SdpSapSpecError::EncryptedPayloadUnsupported)
    ));
    let mut compressed = [0u8; 16];
    compressed[0] = 0x21;
    assert!(matches!(
        parse_sap_packet(&compressed),
        Err(SdpSapSpecError::CompressedPayloadUnsupported)
    ));
    let mut ipv6 = [0u8; 16];
    ipv6[0] = 0x30;
    assert!(matches!(
        parse_sap_packet(&ipv6),
        Err(SdpSapSpecError::InvalidSapAddressType)
    ));
}

#[test]
fn reject_non_multicast_and_bad_rate() {
    let unicast = sample_aes67_sdp(1, "192.168.1.50", 48000);
    assert!(matches!(
        parse_sdp(&unicast, true, true, true),
        Err(SdpSapSpecError::NonMulticastDestination { .. })
    ));
    let bad_rate = sample_aes67_sdp(1, "239.69.1.50", 32000);
    assert!(matches!(
        parse_sdp(&bad_rate, true, true, true),
        Err(SdpSapSpecError::UnsupportedSampleRate { rate_hz: 32000 })
    ));
}

#[test]
fn registry_lifecycle_add_refresh_update_delete_and_expire() -> Result<(), SdpSapSpecError> {
    let mut config = default_registry_config();
    config.lease_ttl_ms = 10_000;
    let mut registry = SapStreamRegistry::new(config);

    let origin = parse_ipv4("10.0.0.5")?;
    let sdp_v1 = parse_sdp(&sample_aes67_sdp(1, "239.69.2.10", 48000), true, true, true)?;
    let hash = compute_sap_msg_id_hash(origin, &sdp_v1.origin.session_id, "fixed");
    let pkt_v1 = encode_sap_packet(&build_sap_announcement(&sdp_v1, origin, hash)?)?;

    let (key, action_add) = registry.ingest_packet(&pkt_v1, 1000)?;
    assert_eq!(action_add, DiscoveryAction::Added);
    assert_eq!(registry.active_streams().len(), 1);
    assert_eq!(
        registry
            .streams_by_origin(StreamOriginKind::Aes67Standard)
            .len(),
        1
    );
    assert_eq!(
        registry
            .find_by_multicast(parse_ipv4("239.69.2.10")?, 5004)
            .len(),
        1
    );

    let (_, action_refresh) = registry.ingest_packet(&pkt_v1, 3000)?;
    assert_eq!(action_refresh, DiscoveryAction::Refreshed);

    let sdp_v2 = parse_sdp(&sample_aes67_sdp(2, "239.69.2.11", 96000), true, true, true)?;
    let pkt_v2 = encode_sap_packet(&build_sap_announcement(&sdp_v2, origin, hash)?)?;
    let (_, action_update) = registry.ingest_packet(&pkt_v2, 5000)?;
    assert_eq!(action_update, DiscoveryAction::Updated);
    let rec = registry
        .get_stream(&key)
        .ok_or_else(|| SdpSapSpecError::StreamNotFound {
            key: key.to_string(),
        })?;
    assert_eq!(rec.revision_count, 2);
    assert_eq!(rec.session.audio_media.sample_rate_hz, 96000);
    assert!(registry.tracked_endpoints().contains("239.69.2.11:5004"));

    let expired_none = registry.evict_expired(14_999);
    assert!(expired_none.is_empty());
    let expired_one = registry.evict_expired(15_000);
    assert_eq!(expired_one, vec![key.clone()]);
    assert!(registry.active_streams().is_empty());

    let pkt_del = encode_sap_packet(&build_sap_deletion(&sdp_v2, origin, hash)?)?;
    let (_, action_ignored) = registry.ingest_packet(&pkt_del, 16_000)?;
    assert_eq!(action_ignored, DiscoveryAction::IgnoredMissing);

    let (_, action_readd) = registry.ingest_packet(&pkt_v2, 17_000)?;
    assert_eq!(action_readd, DiscoveryAction::Added);
    let (_, action_del) = registry.ingest_packet(&pkt_del, 18_000)?;
    assert_eq!(action_del, DiscoveryAction::Deleted);
    assert!(registry.active_streams().is_empty());

    let metrics = registry.metrics();
    assert_eq!(metrics.announcements, 4);
    assert_eq!(metrics.deletions, 2);
    assert_eq!(metrics.expired_evictions, 1);
    assert_eq!(metrics.parse_errors, 0);
    Ok(())
}

#[test]
fn non_recommended_aes67_range_reports_compliance_note() -> Result<(), SdpSapSpecError> {
    let sdp = parse_sdp(&sample_aes67_sdp(1, "239.10.1.2", 48000), true, true, true)?;
    let notes = validate_aes67_compliance(&sdp);
    assert!(notes.iter().any(|n| n.contains("239.69.0.0/16")));
    Ok(())
}

#[test]
fn reject_timestamp_regression() -> Result<(), SdpSapSpecError> {
    let mut registry = SapStreamRegistry::new(default_registry_config());
    let origin = parse_ipv4("10.0.0.5")?;
    let sdp = parse_sdp(&sample_aes67_sdp(1, "239.69.5.5", 48000), true, true, true)?;
    let hash = compute_sap_msg_id_hash(origin, &sdp.origin.session_id, "1");
    let pkt = encode_sap_packet(&build_sap_announcement(&sdp, origin, hash)?)?;
    let _ = registry.ingest_packet(&pkt, 5000)?;
    assert!(matches!(
        registry.ingest_packet(&pkt, 4999),
        Err(SdpSapSpecError::InvalidTimeStamp {
            now_ms: 4999,
            last_ms: 5000
        })
    ));
    Ok(())
}
