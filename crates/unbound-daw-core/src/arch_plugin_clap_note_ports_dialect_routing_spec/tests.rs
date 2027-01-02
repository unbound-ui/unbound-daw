use super::*;

fn sample_port(
    id: u32,
    direction: NotePortDirection,
    name: &str,
    dialects: &[NoteDialect],
    preferred: NoteDialect,
    is_default: bool,
) -> Result<NotePortInfo, DialectRoutingError> {
    NotePortInfo::new(
        id,
        direction,
        name.to_string(),
        DialectMask::from_dialects(dialects),
        preferred,
        is_default,
    )
}

#[test]
fn dialect_mask_operations_and_validation() -> Result<(), DialectRoutingError> {
    let err = DialectMask::from_raw(0b1_0000);
    assert_eq!(
        err,
        Err(DialectRoutingError::UnknownDialectBits { raw: 0b1_0000 })
    );

    let mask = DialectMask::from_dialects(&[NoteDialect::Clap, NoteDialect::Midi2]);
    assert_eq!(mask.len(), 2);
    assert!(!mask.is_empty());
    assert!(!mask.is_single_bit());
    assert_eq!(mask.to_single_dialect(), None);
    assert!(mask.contains(NoteDialect::Clap));
    assert!(mask.contains(NoteDialect::Midi2));
    assert!(!mask.contains(NoteDialect::Midi));

    let single = mask.difference(DialectMask::from_dialect(NoteDialect::Clap));
    assert!(single.is_single_bit());
    assert_eq!(single.to_single_dialect(), Some(NoteDialect::Midi2));
    assert_eq!(
        mask.iter_dialects(),
        vec![NoteDialect::Clap, NoteDialect::Midi2]
    );
    Ok(())
}

#[test]
fn port_info_validation_rejects_invalid_configs() {
    let empty_name = NotePortInfo::new(
        1,
        NotePortDirection::Input,
        "   ".to_string(),
        DialectMask::from_dialect(NoteDialect::Clap),
        NoteDialect::Clap,
        true,
    );
    assert_eq!(
        empty_name,
        Err(DialectRoutingError::EmptyPortName { port_id: 1 })
    );

    let long_name = NotePortInfo::new(
        2,
        NotePortDirection::Output,
        "a".repeat(257),
        DialectMask::from_dialect(NoteDialect::Midi),
        NoteDialect::Midi,
        false,
    );
    assert_eq!(
        long_name,
        Err(DialectRoutingError::PortNameTooLong {
            port_id: 2,
            len: 257,
            max: 256,
        })
    );

    let empty_mask = NotePortInfo::new(
        3,
        NotePortDirection::Input,
        "Main".to_string(),
        DialectMask::empty(),
        NoteDialect::Clap,
        false,
    );
    assert_eq!(empty_mask, Err(DialectRoutingError::EmptyDialectMask));

    let mismatch = NotePortInfo::new(
        4,
        NotePortDirection::Input,
        "Synth".to_string(),
        DialectMask::from_dialect(NoteDialect::Midi),
        NoteDialect::Clap,
        false,
    );
    assert_eq!(
        mismatch,
        Err(DialectRoutingError::PreferredDialectUnsupported {
            port_id: 4,
            preferred: NoteDialect::Clap,
            supported: NoteDialect::Midi.bit(),
        })
    );
}

#[test]
fn router_register_limit_and_namespace_isolation() -> Result<(), DialectRoutingError> {
    let mut router = ClapNotePortsRouter::new(1, 2);
    let p_in = sample_port(
        10,
        NotePortDirection::Input,
        "Keys In",
        &[NoteDialect::Clap, NoteDialect::Midi],
        NoteDialect::Clap,
        true,
    )?;
    let p_out = sample_port(
        10,
        NotePortDirection::Output,
        "Arp Out",
        &[NoteDialect::Midi],
        NoteDialect::Midi,
        true,
    )?;
    router.register_port(p_in.clone())?;
    router.register_port(p_out)?;
    assert_eq!(router.port_count(NotePortDirection::Input), 1);
    assert_eq!(router.port_count(NotePortDirection::Output), 1);

    let dup = router.register_port(p_in);
    assert_eq!(
        dup,
        Err(DialectRoutingError::DuplicatePortId {
            direction: NotePortDirection::Input,
            port_id: 10,
        })
    );

    let over = sample_port(
        11,
        NotePortDirection::Input,
        "Extra In",
        &[NoteDialect::Midi],
        NoteDialect::Midi,
        false,
    )?;
    assert_eq!(
        router.register_port(over),
        Err(DialectRoutingError::PortLimitExceeded {
            direction: NotePortDirection::Input,
            limit: 1,
        })
    );
    Ok(())
}

#[test]
fn negotiation_direct_preferred_and_fallback_order() -> Result<(), DialectRoutingError> {
    let mut router = ClapNotePortsRouter::default();
    let p_pref = sample_port(
        1,
        NotePortDirection::Input,
        "Primary",
        &[NoteDialect::Clap, NoteDialect::Midi2, NoteDialect::Midi],
        NoteDialect::Midi2,
        true,
    )?;
    router.register_port(p_pref)?;

    let policy = HostDialectPolicy::standard();
    let route = router.negotiate_port(NotePortDirection::Input, 1, &policy)?;
    assert_eq!(route.active_dialect, NoteDialect::Midi2);
    assert_eq!(
        route.outcome,
        NegotiationOutcome::DirectPreferred {
            dialect: NoteDialect::Midi2
        }
    );

    let mut fallback_policy = HostDialectPolicy::standard();
    fallback_policy.supported_dialects =
        DialectMask::from_dialects(&[NoteDialect::MidiMpe, NoteDialect::Midi, NoteDialect::Clap]);
    fallback_policy.fallback_order = vec![NoteDialect::MidiMpe, NoteDialect::Clap];
    let fb_route = router.negotiate_port(NotePortDirection::Input, 1, &fallback_policy)?;
    assert_eq!(fb_route.active_dialect, NoteDialect::Clap);
    assert_eq!(
        fb_route.outcome,
        NegotiationOutcome::DirectFallback {
            requested: NoteDialect::Midi2,
            selected: NoteDialect::Clap,
            rank: 1,
        }
    );
    router.validate_invariants()?;
    Ok(())
}

#[test]
fn strict_preferred_and_bridge_conversion_rules() -> Result<(), DialectRoutingError> {
    let mut router = ClapNotePortsRouter::default();
    router.register_port(sample_port(
        7,
        NotePortDirection::Input,
        "Expr Keys",
        &[NoteDialect::Clap],
        NoteDialect::Clap,
        true,
    )?)?;

    let mut strict_policy = HostDialectPolicy::standard();
    strict_policy.supported_dialects = DialectMask::from_dialect(NoteDialect::Midi);
    strict_policy.strict_preferred = true;
    assert_eq!(
        router.negotiate_port(NotePortDirection::Input, 7, &strict_policy),
        Err(DialectRoutingError::StrictPreferredUnavailable {
            port_id: 7,
            preferred: NoteDialect::Clap,
        })
    );

    let mut no_bridge_policy = HostDialectPolicy::standard();
    no_bridge_policy.supported_dialects = DialectMask::from_dialect(NoteDialect::Midi);
    assert_eq!(
        router.negotiate_port(NotePortDirection::Input, 7, &no_bridge_policy),
        Err(DialectRoutingError::NoCompatibleDialect {
            port_id: 7,
            port_mask: NoteDialect::Clap.bit(),
            host_mask: NoteDialect::Midi.bit(),
        })
    );

    let mut bridge_policy = HostDialectPolicy::standard();
    bridge_policy.supported_dialects = DialectMask::from_dialect(NoteDialect::Midi);
    bridge_policy.allow_bridge_conversion = true;
    let route = router.negotiate_port(NotePortDirection::Input, 7, &bridge_policy)?;
    assert_eq!(route.active_dialect, NoteDialect::Midi);
    assert_eq!(
        route.outcome,
        NegotiationOutcome::Bridged {
            source: NoteDialect::Clap,
            target: NoteDialect::Midi,
            lossy: true,
        }
    );
    assert!(route.outcome.is_lossy());
    Ok(())
}

#[test]
fn multi_port_mask_routing_and_channel_filtering() -> Result<(), DialectRoutingError> {
    let mut router = ClapNotePortsRouter::default();
    router.register_port(sample_port(
        10,
        NotePortDirection::Input,
        "Legacy",
        &[NoteDialect::Midi],
        NoteDialect::Midi,
        false,
    )?)?;
    router.register_port(sample_port(
        20,
        NotePortDirection::Input,
        "Native Default",
        &[NoteDialect::Clap, NoteDialect::Midi2],
        NoteDialect::Clap,
        true,
    )?)?;
    router.register_port(sample_port(
        30,
        NotePortDirection::Output,
        "Out MPE",
        &[NoteDialect::MidiMpe, NoteDialect::Midi],
        NoteDialect::MidiMpe,
        true,
    )?)?;

    let report = router.negotiate_all(&HostDialectPolicy::standard())?;
    assert_eq!(report.input_routes, 2);
    assert_eq!(report.output_routes, 1);
    assert_eq!(report.direct_preferred_count, 3);
    assert_eq!(report.fallback_count, 0);
    assert_eq!(report.bridged_count, 0);

    router.assign_channel_mask(NotePortDirection::Input, 10, 0b0000_0000_0000_0010)?;
    router.assign_channel_mask(NotePortDirection::Input, 20, 0b0000_0000_0000_0111)?;

    assert_eq!(
        router.assign_channel_mask(NotePortDirection::Input, 10, 0),
        Err(DialectRoutingError::InvalidChannelMask { port_id: 10 })
    );
    assert_eq!(
        router.resolve_targets(NotePortDirection::Input, DialectMask::empty(), Some(16)),
        Err(DialectRoutingError::InvalidMidiChannel { channel: 16 })
    );

    let ch1 = router.resolve_targets(NotePortDirection::Input, DialectMask::empty(), Some(1))?;
    assert_eq!(ch1, vec![20, 10]);

    let clap_only = router.resolve_targets(
        NotePortDirection::Input,
        DialectMask::from_dialect(NoteDialect::Clap),
        None,
    )?;
    assert_eq!(clap_only, vec![20]);

    assert_eq!(
        router.compute_aggregate_mask(NotePortDirection::Output),
        DialectMask::from_dialects(&[NoteDialect::MidiMpe, NoteDialect::Midi])
    );

    router.unregister_port(NotePortDirection::Input, 10)?;
    assert!(router.active_route(NotePortDirection::Input, 10).is_none());
    router.validate_invariants()?;
    Ok(())
}

#[test]
fn policy_validation_and_chinese_error_display() {
    let mut bad_policy = HostDialectPolicy::standard();
    bad_policy.supported_dialects = DialectMask::empty();
    assert_eq!(
        bad_policy.validate(),
        Err(DialectRoutingError::EmptyHostDialects)
    );

    let mut dup_policy = HostDialectPolicy::standard();
    dup_policy.fallback_order = vec![NoteDialect::Clap, NoteDialect::Clap];
    assert_eq!(
        dup_policy.validate(),
        Err(DialectRoutingError::DuplicateFallbackDialect {
            dialect: NoteDialect::Clap
        })
    );

    let msg = format!("{}", DialectRoutingError::EmptyHostDialects);
    assert!(msg.contains("宿主"));
    let msg2 = format!(
        "{}",
        DialectRoutingError::InvalidMidiChannel { channel: 20 }
    );
    assert!(msg2.contains("MIDI 通道"));
}
