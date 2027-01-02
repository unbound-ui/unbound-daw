use super::*;

#[test]
fn osc_message_roundtrip_and_4byte_alignment() -> Result<(), OscProtocolError> {
    let msg = OscMessage::new(
        "/track/1/eq",
        vec![
            OscArg::Int(42),
            OscArg::Float(0.75),
            OscArg::Str(String::from("warm")),
            OscArg::Blob(vec![1, 2, 3]),
            OscArg::Long(-900_000_000_000),
            OscArg::Double(0.123_456_789),
            OscArg::Bool(true),
            OscArg::Bool(false),
            OscArg::Nil,
            OscArg::Impulse,
            OscArg::TimeTag(OscTimeTag::from_millis(12_345)),
        ],
    )?;
    let encoded = msg.encode()?;
    assert_eq!(encoded.len() % 4, 0);
    let decoded = OscMessage::decode(&encoded)?;
    assert_eq!(decoded.address, msg.address);
    assert_eq!(decoded.args.len(), msg.args.len());
    assert_eq!(decoded.args[0], OscArg::Int(42));
    assert_eq!(decoded.args[1], OscArg::Float(0.75));
    assert_eq!(decoded.args[2], OscArg::Str(String::from("warm")));
    assert_eq!(decoded.args[3], OscArg::Blob(vec![1, 2, 3]));
    assert_eq!(decoded.args[4], OscArg::Long(-900_000_000_000));
    assert_eq!(decoded.args[6], OscArg::Bool(true));
    assert_eq!(decoded.args[7], OscArg::Bool(false));
    assert_eq!(decoded.args[8], OscArg::Nil);
    assert_eq!(decoded.args[9], OscArg::Impulse);
    Ok(())
}

#[test]
fn osc_bundle_nested_roundtrip_and_error_cases() -> Result<(), OscProtocolError> {
    let inner = OscBundle::new(
        OscTimeTag::from_millis(500),
        vec![OscPacket::Message(OscMessage::new(
            "/bus/a/pan",
            vec![OscArg::Float(-0.25)],
        )?)],
    );
    let outer = OscBundle::new(
        OscTimeTag::immediate(),
        vec![
            OscPacket::Message(OscMessage::new(
                "/track/1/volume",
                vec![OscArg::Float(0.8)],
            )?),
            OscPacket::Bundle(inner),
        ],
    );
    let bytes = outer.encode()?;
    assert_eq!(bytes.len() % 4, 0);
    assert_eq!(&bytes[0..8], b"#bundle\0");
    let decoded = OscPacket::decode(&bytes)?;
    assert!(decoded.is_bundle());
    assert_eq!(decoded.flatten_messages().len(), 2);

    let err_unaligned = OscPacket::decode(&[0u8; 5]);
    assert!(err_unaligned.is_err());

    let mut bad_header = bytes.clone();
    bad_header[1] = b'x';
    assert!(OscBundle::decode(&bad_header).is_err());

    let mut double_slash = String::from("/");
    double_slash.push('/');
    double_slash.push_str("track");
    assert!(validate_concrete_address(&double_slash).is_err());
    Ok(())
}

#[test]
fn wildcard_address_pattern_matching() -> Result<(), OscProtocolError> {
    assert!(match_address_pattern(
        &["/track/", "*", "/volume"].concat(),
        "/track/1/volume"
    )?);
    assert!(!match_address_pattern(
        &["/track/", "*", "/volume"].concat(),
        "/track/1/2/volume"
    )?);
    assert!(match_address_pattern("/track/?/mute", "/track/3/mute")?);
    assert!(!match_address_pattern("/track/?/mute", "/track/12/mute")?);
    assert!(match_address_pattern("/track/[1-4]/solo", "/track/3/solo")?);
    assert!(!match_address_pattern(
        "/track/[1-4]/solo",
        "/track/9/solo"
    )?);
    assert!(match_address_pattern(
        "/track/[!1-3]/solo",
        "/track/4/solo"
    )?);
    assert!(match_address_pattern("/bus/{rev,dly}/mix", "/bus/dly/mix")?);
    assert!(!match_address_pattern(
        "/bus/{rev,dly}/mix",
        "/bus/cho/mix"
    )?);
    assert!(match_address_pattern("/track/[1-4/solo", "/track/1/solo").is_err());
    assert!(match_address_pattern("/bus/{rev,dly/mix", "/bus/rev/mix").is_err());
    Ok(())
}

#[test]
fn bidirectional_parameter_scaling_curves() -> Result<(), OscProtocolError> {
    let linear = ParameterRange::new(-10.0, 10.0, ScalingCurve::Linear, true)?;
    assert!((linear.normalize(0.0)? - 0.5).abs() < 1e-9);
    assert!((linear.denormalize(0.25)? - (-5.0)).abs() < 1e-9);

    let log_freq = ParameterRange::new(20.0, 20_000.0, ScalingCurve::Logarithmic, true)?;
    let mid_freq = log_freq.denormalize(0.5)?;
    assert!((mid_freq - 632.455_532).abs() < 0.01);
    assert!(log_freq.roundtrip_error(1000.0)? < 1e-6);

    let power = ParameterRange::new(0.0, 100.0, ScalingCurve::Power { exponent: 2.0 }, true)?;
    assert!((power.denormalize(0.5)? - 25.0).abs() < 1e-9);
    assert!((power.normalize(25.0)? - 0.5).abs() < 1e-9);

    let db = ParameterRange::new(-60.0, 6.0, ScalingCurve::Decibel { floor_db: -60.0 }, true)?;
    assert!((db.normalize(-60.0)?).abs() < 1e-9);
    assert!((db.normalize(6.0)? - 1.0).abs() < 1e-9);

    let bipolar = ParameterRange::new(-100.0, 100.0, ScalingCurve::Bipolar { center: 0.0 }, true)?;
    assert!((bipolar.normalize(0.0)? - 0.5).abs() < 1e-9);
    assert!((bipolar.denormalize(0.75)? - 50.0).abs() < 1e-9);

    let stepped = ParameterRange::new(0.0, 4.0, ScalingCurve::Stepped { steps: 5 }, true)?;
    assert!((stepped.denormalize(0.49)? - 2.0).abs() < 1e-9);

    let strict = ParameterRange::new(0.0, 1.0, ScalingCurve::Linear, false)?;
    assert!(strict.normalize(1.5).is_err());
    assert!(ParameterRange::new(10.0, 5.0, ScalingCurve::Linear, true).is_err());
    assert!(ParameterRange::new(0.0, 1.0, ScalingCurve::Logarithmic, true).is_err());
    assert!(ParameterRange::new(0.0, 1.0, ScalingCurve::Power { exponent: 0.0 }, true).is_err());
    Ok(())
}

#[test]
fn mapping_table_and_pattern_broadcast() -> Result<(), OscProtocolError> {
    let mut table = MappingTable::new();
    let gain_range =
        ParameterRange::new(-60.0, 6.0, ScalingCurve::Decibel { floor_db: -60.0 }, true)?;
    table.insert(ParameterMapping::new(
        "/track/1/volume",
        "track.1.volume",
        gain_range,
        OscValueCodec::Float32,
    )?)?;
    table.insert(ParameterMapping::new(
        "/track/2/volume",
        "track.2.volume",
        gain_range,
        OscValueCodec::Float32,
    )?)?;
    let pat = ["/track/", "*", "/volume"].concat();
    let msg = OscMessage::new(pat, vec![OscArg::Float(0.5)])?;
    let updates = table.map_inbound_message(&msg)?;
    assert_eq!(updates.len(), 2);
    assert_eq!(updates[0].target_id, "track.1.volume");
    assert_eq!(updates[1].target_id, "track.2.volume");
    assert!((updates[0].domain_value - (-27.0)).abs() < 0.05);

    let dup = ParameterMapping::new(
        "/track/1/volume",
        "track.dup",
        ParameterRange::unit_linear(),
        OscValueCodec::Float32,
    )?;
    assert!(table.insert(dup).is_err());
    Ok(())
}

#[test]
fn echo_suppression_and_touch_lock() -> Result<(), OscProtocolError> {
    let mut echo = EchoSuppressor::new(EchoPolicy {
        cooldown_ms: 100,
        value_tolerance: 0.005,
        suppress_while_touching: true,
    })?;
    echo.record_inbound("track.1.vol", 0.500, 1000);
    assert_eq!(
        echo.should_emit_outbound("track.1.vol", 0.502, ControlSource::RemoteOsc, 1010),
        EchoDecision::SuppressedRemoteOrigin
    );
    assert_eq!(
        echo.should_emit_outbound("track.1.vol", 0.502, ControlSource::EngineSync, 1020),
        EchoDecision::SuppressedEchoValue
    );
    assert_eq!(
        echo.should_emit_outbound("track.1.vol", 0.800, ControlSource::EngineSync, 1030),
        EchoDecision::SuppressedCooldown
    );
    assert_eq!(
        echo.should_emit_outbound("track.1.vol", 0.800, ControlSource::LocalUi, 1030),
        EchoDecision::Emit
    );
    echo.set_touch_state("track.1.vol", true);
    assert_eq!(
        echo.should_emit_outbound("track.1.vol", 0.900, ControlSource::LocalUi, 1200),
        EchoDecision::SuppressedTouchLock
    );
    echo.set_touch_state("track.1.vol", false);
    assert_eq!(
        echo.should_emit_outbound("track.1.vol", 0.900, ControlSource::EngineSync, 1200),
        EchoDecision::Emit
    );
    Ok(())
}

#[test]
fn feedback_scheduler_coalesces_throttles_and_splits_bundles() -> Result<(), OscProtocolError> {
    let mut sched = FeedbackScheduler::new(ThrottlePolicy {
        min_interval_ms: 20,
        max_udp_payload_bytes: 120,
        max_messages_per_bundle: 2,
        coalesce_same_address: true,
        include_immediate_timetag: true,
    })?;

    assert!(!sched.enqueue(
        "/track/1/vol",
        "t1",
        OscMessage::new("/track/1/vol", vec![OscArg::Float(0.2)])?,
        10,
        100,
    )?);
    assert!(sched.enqueue(
        "/track/1/vol",
        "t1",
        OscMessage::new("/track/1/vol", vec![OscArg::Float(0.6)])?,
        10,
        105,
    )?);
    sched.enqueue(
        "/track/2/vol",
        "t2",
        OscMessage::new("/track/2/vol", vec![OscArg::Float(0.4)])?,
        50,
        106,
    )?;
    sched.enqueue(
        "/track/3/vol",
        "t3",
        OscMessage::new("/track/3/vol", vec![OscArg::Float(0.9)])?,
        100,
        107,
    )?;
    assert_eq!(sched.pending_count(), 3);

    let first = sched.flush_due(110)?;
    assert_eq!(first.len(), 2);
    assert_eq!(first[0].elements.len(), 2);
    assert_eq!(first[1].elements.len(), 1);
    for bundle in &first {
        assert!(bundle.encode()?.len() <= 120);
    }

    let first_pkt = OscPacket::Bundle(first[0].clone());
    let first_msgs = first_pkt.flatten_messages();
    assert_eq!(first_msgs[0].address, "/track/3/vol");
    assert_eq!(first_msgs[1].address, "/track/2/vol");

    sched.enqueue(
        "/track/4/vol",
        "t4",
        OscMessage::new("/track/4/vol", vec![OscArg::Float(0.1)])?,
        10,
        115,
    )?;
    assert!(sched.flush_due(125)?.is_empty());
    let second = sched.flush_due(131)?;
    assert_eq!(second.len(), 1);
    assert_eq!(sched.stats().coalesced, 1);
    Ok(())
}

#[test]
fn end_to_end_session_bidirectional_flow() -> Result<(), OscProtocolError> {
    let mut table = MappingTable::new();
    table.insert(ParameterMapping::new(
        "/track/1/volume",
        "track.1.volume",
        ParameterRange::unit_linear(),
        OscValueCodec::Float32,
    )?)?;
    table.insert(ParameterMapping::new(
        "/track/1/mute",
        "track.1.mute",
        ParameterRange::new(0.0, 1.0, ScalingCurve::Boolean { threshold: 0.5 }, true)?,
        OscValueCodec::Bool,
    )?)?;

    let mut session =
        OscUdpFeedbackSession::new(table, EchoPolicy::default(), ThrottlePolicy::default())?;

    let inbound = OscMessage::new("/track/1/volume", vec![OscArg::Float(0.75)])?.encode()?;
    let applied = session.ingest_packet(&inbound, 1000)?;
    assert_eq!(applied.len(), 1);
    assert!((applied[0].domain_value - 0.75).abs() < 1e-6);

    assert_eq!(
        session.submit_engine_state("track.1.volume", 0.75, ControlSource::EngineSync, 1010)?,
        EchoDecision::SuppressedEchoValue
    );
    assert_eq!(
        session.submit_engine_state("track.1.mute", 1.0, ControlSource::LocalUi, 1015)?,
        EchoDecision::Emit
    );

    let datagrams = session.poll_outbound_datagrams(1020)?;
    assert_eq!(datagrams.len(), 1);
    let packet = OscPacket::decode(&datagrams[0])?;
    let msgs = packet.flatten_messages();
    assert_eq!(msgs.len(), 1);
    assert_eq!(msgs[0].address, "/track/1/mute");
    assert_eq!(msgs[0].args, vec![OscArg::Bool(true)]);
    assert_eq!(session.echo_suppressed_count(), 1);
    assert_eq!(session.mapping_count(), 2);
    Ok(())
}

#[test]
fn error_messages_are_simplified_chinese() {
    let err = OscProtocolError::EmptyAddress;
    assert_eq!(err.message_zh(), "OSC 地址不能为空");
    let err2 = OscProtocolError::PacketNotAligned { len: 7 };
    assert!(err2.to_string().contains("4 字节对齐"));
    let err3 = OscProtocolError::InvalidBundleHeader;
    assert!(err3.to_string().contains("打包头部"));
}
