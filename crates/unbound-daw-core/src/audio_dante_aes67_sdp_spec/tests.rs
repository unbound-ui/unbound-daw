use super::{
    AudioEncoding, MulticastIpv4, PacketTimeUs, PtpClockDomain, PtpClockId, PtpVersion,
    SampleRateHz, SdpSession, SdpSpecError,
};

fn sample_dante_session() -> Result<SdpSession, SdpSpecError> {
    let multicast_addr = MulticastIpv4::validate_media_address("239.69.10.20")?;
    let grandmaster = PtpClockId::parse("00-1D-C1-FF-FE-01-02-03")?;
    let ptp_clock = PtpClockDomain::new(PtpVersion::Ieee1588_2008, grandmaster, 0)?;
    Ok(SdpSession {
        session_name: "主控室监听立体声".to_owned(),
        origin_username: "-".to_owned(),
        session_id: 1_700_000_001,
        session_version: 2,
        unicast_origin: [10, 0, 1, 10],
        multicast_addr,
        ttl: 32,
        port: 5004,
        payload_type: 96,
        encoding: AudioEncoding::L24,
        sample_rate: SampleRateHz::Hz48000,
        channels: 2,
        packet_time: PacketTimeUs::Us1000,
        ptp_clock,
        mediaclk_direct: 0,
    })
}

#[test]
fn encoding_and_sample_rate_metadata() -> Result<(), SdpSpecError> {
    assert_eq!(AudioEncoding::parse("L24")?, AudioEncoding::L24);
    assert_eq!(AudioEncoding::parse("L16")?, AudioEncoding::L16);
    assert_eq!(AudioEncoding::L24.sdp_token(), "L24");
    assert_eq!(AudioEncoding::L16.sdp_token(), "L16");
    assert_eq!(AudioEncoding::L24.bits_per_sample(), 24);
    assert_eq!(AudioEncoding::L16.bytes_per_sample(), 2);
    assert!(AudioEncoding::L24.is_aes67_mandatory());
    assert!(!AudioEncoding::L16.is_aes67_mandatory());
    assert!(matches!(
        AudioEncoding::parse("PCM32"),
        Err(SdpSpecError::UnsupportedEncoding(_))
    ));

    assert_eq!(SampleRateHz::from_u32(44_100)?, SampleRateHz::Hz44100);
    assert_eq!(SampleRateHz::from_u32(48_000)?, SampleRateHz::Hz48000);
    assert_eq!(SampleRateHz::from_u32(96_000)?, SampleRateHz::Hz96000);
    assert!(SampleRateHz::Hz48000.is_aes67_mandatory());
    assert!(!SampleRateHz::Hz96000.is_aes67_mandatory());
    assert_eq!(
        SampleRateHz::Hz48000.default_packet_time(),
        PacketTimeUs::Us1000
    );
    assert!(matches!(
        SampleRateHz::from_u32(32_000),
        Err(SdpSpecError::UnsupportedSampleRate(32_000))
    ));
    Ok(())
}

#[test]
fn packet_time_calculations_and_edge_cases() -> Result<(), SdpSpecError> {
    assert_eq!(
        PacketTimeUs::Us1000.samples_per_packet(SampleRateHz::Hz48000)?,
        48
    );
    assert_eq!(
        PacketTimeUs::Us125.samples_per_packet(SampleRateHz::Hz48000)?,
        6
    );
    assert_eq!(
        PacketTimeUs::Us250.samples_per_packet(SampleRateHz::Hz96000)?,
        24
    );
    assert_eq!(
        PacketTimeUs::Us333.samples_per_packet(SampleRateHz::Hz48000)?,
        16
    );
    assert_eq!(
        PacketTimeUs::Us333.samples_per_packet(SampleRateHz::Hz96000)?,
        32
    );
    assert_eq!(
        PacketTimeUs::Us2000.samples_per_packet(SampleRateHz::Hz48000)?,
        96
    );
    assert_eq!(
        PacketTimeUs::Us4000.samples_per_packet(SampleRateHz::Hz48000)?,
        192
    );
    assert_eq!(
        PacketTimeUs::Us4000.samples_per_packet(SampleRateHz::Hz96000)?,
        384
    );
    assert!(
        PacketTimeUs::Us4000
            .samples_per_packet(SampleRateHz::Hz44100)
            .is_err()
    );
    assert!(
        PacketTimeUs::Us125
            .samples_per_packet(SampleRateHz::Hz44100)
            .is_err()
    );
    assert!(PacketTimeUs::Us1000.is_aes67_mandatory());
    assert!(PacketTimeUs::Us2000.is_dante_aes67_compatible());
    assert!(!PacketTimeUs::Us125.is_dante_aes67_compatible());
    assert_eq!(PacketTimeUs::from_ms_str("0.125")?, PacketTimeUs::Us125);
    assert_eq!(PacketTimeUs::from_ms_str("0.250")?, PacketTimeUs::Us250);
    assert_eq!(PacketTimeUs::from_ms_str("0.333")?, PacketTimeUs::Us333);
    assert_eq!(PacketTimeUs::from_ms_str("1")?, PacketTimeUs::Us1000);
    assert_eq!(PacketTimeUs::from_ms_str("2.0")?, PacketTimeUs::Us2000);
    assert_eq!(PacketTimeUs::from_ms_str("4")?, PacketTimeUs::Us4000);
    assert!(matches!(
        PacketTimeUs::from_ms_str("3"),
        Err(SdpSpecError::UnsupportedPacketTime(_))
    ));
    Ok(())
}

#[test]
fn multicast_address_validation_rules() -> Result<(), SdpSpecError> {
    let dante_addr: MulticastIpv4 = "239.69.1.42".parse()?;
    assert_eq!(dante_addr.octets(), [239, 69, 1, 42]);
    assert!(dante_addr.is_admin_scoped());
    assert!(dante_addr.is_dante_aes67_default_range());
    assert!(dante_addr.is_valid_media_stream());
    assert!(!dante_addr.is_ptp_address());
    assert!(!dante_addr.is_sap_address());
    assert!(!dante_addr.is_link_local_control());

    let ptp = MulticastIpv4::from_octets([224, 0, 1, 129])?;
    assert!(ptp.is_ptp_address());
    assert!(!ptp.is_valid_media_stream());
    assert!(matches!(
        MulticastIpv4::validate_media_address("224.0.1.129"),
        Err(SdpSpecError::ReservedControlMulticast(_))
    ));

    let sap = MulticastIpv4::from_octets([239, 255, 255, 255])?;
    assert!(sap.is_sap_address());
    assert!(matches!(
        MulticastIpv4::validate_media_address("224.2.127.254"),
        Err(SdpSpecError::ReservedControlMulticast(_))
    ));

    assert!(matches!(
        MulticastIpv4::validate_media_address("224.0.0.251"),
        Err(SdpSpecError::ReservedControlMulticast(_))
    ));
    assert!(matches!(
        MulticastIpv4::validate_media_address("192.168.1.10"),
        Err(SdpSpecError::NotMulticastAddress(_))
    ));
    assert!(matches!(
        MulticastIpv4::validate_media_address("239.069.1.1"),
        Err(SdpSpecError::InvalidIpv4Format(_))
    ));
    assert!(matches!(
        MulticastIpv4::validate_media_address("239.69.1"),
        Err(SdpSpecError::InvalidIpv4Format(_))
    ));
    Ok(())
}

#[test]
fn ptp_clock_id_and_domain_roundtrip() -> Result<(), SdpSpecError> {
    let lower = PtpClockId::parse("00-1d-c1-ff-fe-aa-bb-cc")?;
    assert_eq!(
        lower.as_bytes(),
        [0x00, 0x1D, 0xC1, 0xFF, 0xFE, 0xAA, 0xBB, 0xCC]
    );
    assert_eq!(lower.to_string(), "00-1D-C1-FF-FE-AA-BB-CC");
    assert_eq!(PtpClockId::from_bytes(lower.as_bytes()), lower);
    assert!(matches!(
        PtpClockId::parse("00-1D-C1-ZZ-FE-AA-BB-CC"),
        Err(SdpSpecError::InvalidPtpClockId(_))
    ));

    let domain = PtpClockDomain::new(PtpVersion::Ieee1588_2008, lower, 0)?;
    assert!(domain.is_aes67_default());
    let attr = domain.to_ts_refclk_attr();
    assert_eq!(attr, "ptp=IEEE1588-2008:00-1D-C1-FF-FE-AA-BB-CC:0");
    let parsed = PtpClockDomain::parse_ts_refclk(&attr)?;
    assert!(domain.compatible_with(parsed));

    let v21 = PtpClockDomain::new(PtpVersion::Ieee1588_2019, lower, 24)?;
    assert!(!v21.is_aes67_default());
    assert!(!domain.compatible_with(v21));
    assert_eq!(
        PtpClockDomain::parse_ts_refclk(&v21.to_ts_refclk_attr())?,
        v21
    );

    assert!(matches!(
        PtpClockDomain::new(PtpVersion::Ieee1588_2008, lower, 128),
        Err(SdpSpecError::InvalidPtpDomain(128))
    ));
    assert!(matches!(
        PtpClockDomain::parse_ts_refclk("localmac=00-11-22-33-44-55"),
        Err(SdpSpecError::InvalidTsRefclk(_))
    ));
    assert!(matches!(
        PtpClockDomain::parse_ts_refclk("ptp=IEEE1588-2002:00-1D-C1-FF-FE-AA-BB-CC:0"),
        Err(SdpSpecError::UnsupportedPtpVersion(_))
    ));
    Ok(())
}

#[test]
fn sdp_format_parse_roundtrip_and_metrics() -> Result<(), SdpSpecError> {
    let session = sample_dante_session()?;
    assert_eq!(session.payload_bytes_per_packet()?, 288);
    assert_eq!(session.udp_payload_bytes()?, 300);
    assert_eq!(session.ethernet_frame_bytes()?, 342);
    assert_eq!(session.check_mtu_1500()?, 342);
    assert_eq!(session.audio_bitrate_bps(), 2_304_000);
    session.check_dante_aes67_interop()?;

    let sdp = session.format_sdp()?;
    assert!(sdp.contains("\r\n"));
    assert!(sdp.contains("a=rtpmap:96 L24/48000/2\r\n"));
    assert!(sdp.contains("a=ts-refclk:ptp=IEEE1588-2008:00-1D-C1-FF-FE-01-02-03:0\r\n"));

    let reparsed = SdpSession::parse_sdp(&sdp)?;
    assert_eq!(reparsed, session);
    Ok(())
}

#[test]
fn sdp_validation_rejects_invalid_configs_with_chinese_errors() -> Result<(), SdpSpecError> {
    let mut bad = sample_dante_session()?;
    bad.session_name = String::new();
    let err = bad.validate().err();
    assert_eq!(err, Some(SdpSpecError::EmptySessionName));
    if let Some(e) = err {
        assert!(e.to_string().contains("会话名称"));
    }

    let mut bad = sample_dante_session()?;
    bad.port = 5005;
    assert_eq!(bad.validate(), Err(SdpSpecError::InvalidRtpPort(5005)));

    let mut bad = sample_dante_session()?;
    bad.payload_type = 95;
    assert_eq!(bad.validate(), Err(SdpSpecError::InvalidPayloadType(95)));

    let mut bad = sample_dante_session()?;
    bad.ttl = 0;
    assert_eq!(bad.validate(), Err(SdpSpecError::InvalidTtl(0)));

    let mut bad = sample_dante_session()?;
    bad.channels = 64;
    bad.packet_time = PacketTimeUs::Us1000;
    assert!(matches!(
        bad.check_mtu_1500(),
        Err(SdpSpecError::MtuExceeded { .. })
    ));

    let mut bad = sample_dante_session()?;
    bad.channels = 16;
    assert!(matches!(
        bad.check_dante_aes67_interop(),
        Err(SdpSpecError::DanteInteropViolation(_))
    ));

    let mut bad = sample_dante_session()?;
    bad.multicast_addr = MulticastIpv4::validate_media_address("239.10.10.10")?;
    assert!(matches!(
        bad.check_dante_aes67_interop(),
        Err(SdpSpecError::DanteInteropViolation(_))
    ));

    let mut bad = sample_dante_session()?;
    bad.unicast_origin = [239, 1, 1, 1];
    assert!(matches!(
        bad.validate(),
        Err(SdpSpecError::InvalidUnicastOrigin(_))
    ));

    let mut bad = sample_dante_session()?;
    bad.origin_username = "bad user".to_owned();
    assert_eq!(bad.validate(), Err(SdpSpecError::InvalidOriginUsername));

    let mut bad = sample_dante_session()?;
    bad.session_name = "行一\n行二".to_owned();
    assert!(matches!(
        bad.validate(),
        Err(SdpSpecError::InvalidSessionText(_))
    ));

    let mismatch_sdp = sample_dante_session()?
        .format_sdp()?
        .replace("a=rtpmap:96", "a=rtpmap:97");
    assert_eq!(
        SdpSession::parse_sdp(&mismatch_sdp),
        Err(SdpSpecError::PayloadTypeMismatch {
            expected: 96,
            actual: 97
        })
    );

    assert_eq!(
        SdpSession::parse_sdp("o=- 1 1 IN IP4 10.0.0.1\r\n"),
        Err(SdpSpecError::MissingSdpField("v="))
    );
    Ok(())
}
