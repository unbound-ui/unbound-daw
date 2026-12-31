use super::*;

fn sample_stream(id: u32, last_octet: u8, profile: AoipProtocolProfile) -> SdpAudioStream {
    SdpAudioStream {
        id: StreamId(id),
        session_name: format!("控制室总线-{id}"),
        origin_user: String::from("unbound-daw"),
        origin_session_id: 1_700_000_000 + u64::from(id),
        origin_session_version: 2,
        origin_unicast_ipv4: [192, 168, 10, last_octet],
        profile,
        encoding: PcmEncoding::L24,
        sample_rate_hz: 48_000,
        channels: 8,
        payload_type: 96,
        ptime_micros: 1000,
        transport: DualLegTransport {
            primary: MulticastEndpoint {
                ipv4: [239, 69, 10, last_octet],
                udp_port: AES67_DEFAULT_RTP_PORT,
            },
            secondary: Some(MulticastEndpoint {
                ipv4: [239, 69, 20, last_octet],
                udp_port: AES67_DEFAULT_RTP_PORT,
            }),
            redundancy_st2022_7: true,
        },
        clock_ref: PtpClockRef {
            domain: 0,
            grandmaster_id_hex: String::from("00-1B-21-FF-FE-AA-BB-CC"),
            ts_refclk_media_offset: 0,
        },
        channel_labels: vec![String::from("左主输出"), String::from("右主输出")],
    }
}

#[test]
fn sdp_roundtrip_all_profiles() -> Result<(), AoipSdpError> {
    let profiles = [
        AoipProtocolProfile::Aes67,
        AoipProtocolProfile::SmpteSt2110_30,
        AoipProtocolProfile::DanteAes67Compat,
        AoipProtocolProfile::Ravenna,
    ];
    for (idx, profile) in profiles.into_iter().enumerate() {
        let original = sample_stream(idx as u32 + 1, idx as u8 + 10, profile);
        let text = original.render_sdp_text()?;
        let parsed = SdpAudioStream::parse_sdp_text(original.id, &text)?;
        assert_eq!(parsed, original);
    }
    Ok(())
}

#[test]
fn parse_standard_aes67_sdp_without_extensions() -> Result<(), AoipSdpError> {
    let raw = concat!(
        "v=0\r\n",
        "o=- 42 1 IN IP4 10.0.0.15\r\n",
        "s=Stagebox-A\r\n",
        "t=0 0\r\n",
        "m=audio 5004 RTP/AVP 97\r\n",
        "c=IN IP4 239.69.1.50/32\r\n",
        "a=rtpmap:97 L24/48000/4\r\n",
        "a=ptime:0.25\r\n",
        "a=mediaclk:direct=128\r\n",
        "a=ts-refclk:ptp=IEEE1588-2008:AA-BB-CC-FF-FE-11-22-33:12\r\n",
    );
    let parsed = SdpAudioStream::parse_sdp_text(StreamId(77), raw)?;
    assert_eq!(parsed.id, StreamId(77));
    assert_eq!(parsed.profile, AoipProtocolProfile::Aes67);
    assert_eq!(parsed.encoding, PcmEncoding::L24);
    assert_eq!(parsed.sample_rate_hz, 48_000);
    assert_eq!(parsed.channels, 4);
    assert_eq!(parsed.payload_type, 97);
    assert_eq!(parsed.ptime_micros, 250);
    assert_eq!(parsed.clock_ref.domain, 12);
    assert_eq!(parsed.clock_ref.ts_refclk_media_offset, 128);
    assert_eq!(parsed.transport.primary.ipv4, [239, 69, 1, 50]);
    assert_eq!(parsed.transport.secondary, None);
    assert!(!parsed.transport.redundancy_st2022_7);
    Ok(())
}

#[test]
fn packet_rate_and_payload_size_calculations() -> Result<(), AoipSdpError> {
    let mut s = sample_stream(1, 1, AoipProtocolProfile::Aes67);
    assert_eq!(s.packets_per_second()?, 1000);
    assert_eq!(s.bytes_per_rtp_payload()?, 48 * 8 * 3);

    s.encoding = PcmEncoding::L16;
    s.sample_rate_hz = 96_000;
    s.channels = 2;
    s.ptime_micros = 125;
    assert_eq!(s.packets_per_second()?, 8000);
    assert_eq!(s.bytes_per_rtp_payload()?, 12 * 2 * 2);
    Ok(())
}

#[test]
fn validation_rejects_invalid_fields() {
    let mut s = sample_stream(1, 1, AoipProtocolProfile::Aes67);
    s.sample_rate_hz = 32_000;
    assert_eq!(
        s.validate(),
        Err(AoipSdpError::UnsupportedSampleRate(32_000))
    );

    s.sample_rate_hz = 48_000;
    s.channels = 0;
    assert_eq!(s.validate(), Err(AoipSdpError::InvalidChannelCount(0)));

    s.channels = 65;
    assert_eq!(s.validate(), Err(AoipSdpError::InvalidChannelCount(65)));

    s.channels = 2;
    s.payload_type = 95;
    assert_eq!(s.validate(), Err(AoipSdpError::InvalidPayloadType(95)));

    s.payload_type = 128;
    assert_eq!(s.validate(), Err(AoipSdpError::InvalidPayloadType(128)));

    s.payload_type = 96;
    s.ptime_micros = 750;
    assert_eq!(s.validate(), Err(AoipSdpError::InvalidPtimeMicros(750)));

    s.ptime_micros = 1000;
    s.transport.primary.ipv4 = [192, 168, 1, 1];
    assert_eq!(
        s.validate(),
        Err(AoipSdpError::InvalidMulticastAddress([192, 168, 1, 1]))
    );

    s.transport.primary.ipv4 = [239, 69, 10, 1];
    s.clock_ref.domain = 128;
    assert_eq!(s.validate(), Err(AoipSdpError::InvalidPtpDomain(128)));
}

#[test]
fn registry_conflict_detection_and_allocation() -> Result<(), AoipSdpError> {
    let mut reg = SdpSessionRegistry::new();
    let s1 = sample_stream(1, 1, AoipProtocolProfile::Aes67);
    let mut s2 = sample_stream(2, 2, AoipProtocolProfile::SmpteSt2110_30);
    s2.transport.primary = s1.transport.primary;

    reg.register_stream(s1.clone())?;
    let err = reg.register_stream(s2.clone());
    assert!(matches!(err, Err(AoipSdpError::MulticastConflict(_))));

    s2.transport.primary = MulticastEndpoint {
        ipv4: [239, 69, 10, 2],
        udp_port: AES67_DEFAULT_RTP_PORT,
    };
    s2.transport.secondary = s1.transport.secondary;
    let err_sec = reg.register_stream(s2.clone());
    assert!(matches!(err_sec, Err(AoipSdpError::MulticastConflict(_))));

    let allocated = reg.allocate_next_aes67_endpoint(10, AES67_DEFAULT_RTP_PORT)?;
    assert_eq!(allocated.ipv4, [239, 69, 10, 2]);

    reg.register_stream(s1.clone())?;
    let allocated_after = reg.allocate_next_aes67_endpoint(10, AES67_DEFAULT_RTP_PORT)?;
    assert_eq!(allocated_after.ipv4, [239, 69, 10, 2]);

    let removed = reg.remove_stream(StreamId(1))?;
    assert_eq!(removed.id, StreamId(1));
    assert_eq!(
        reg.remove_stream(StreamId(1)),
        Err(AoipSdpError::UnknownStream(StreamId(1)))
    );
    Ok(())
}

#[test]
fn registry_limit_and_deterministic_json() -> Result<(), AoipSdpError> {
    let mut reg = SdpSessionRegistry::new();
    for i in 0..MAX_STREAMS_IN_REGISTRY {
        let octet_3 = ((i / 250) + 1) as u8;
        let octet_4 = ((i % 250) + 1) as u8;
        let mut s = sample_stream(i as u32 + 1, 1, AoipProtocolProfile::Aes67);
        s.transport.primary = MulticastEndpoint {
            ipv4: [239, 69, octet_3, octet_4],
            udp_port: AES67_DEFAULT_RTP_PORT,
        };
        s.transport.secondary = None;
        s.transport.redundancy_st2022_7 = false;
        reg.register_stream(s)?;
    }
    let extra = sample_stream(9999, 250, AoipProtocolProfile::Aes67);
    assert_eq!(
        reg.register_stream(extra),
        Err(AoipSdpError::RegistryLimitExceeded)
    );
    let json_a = reg.to_deterministic_json()?;
    let json_b = reg.to_deterministic_json()?;
    assert_eq!(json_a.as_bytes(), json_b.as_bytes());
    Ok(())
}
