use super::{
    AlsaDeviceAddress, AlsaKernelVersion, AlsaUmpDiscoveryCatalog, AlsaUmpSpecError,
    FallbackPolicy, FunctionBlockDescriptor, LegacyFallbackReason, UmpDirection, UmpEndpointInfo,
    UmpMidi1CompatMode, UmpProtocolVersion, UmpUiHint, build_endpoint_report,
    decode_ump_midi1_cv_to_legacy, encode_midi1_cv_to_ump, ump_packet_word_count,
    validate_ump_packet,
};

fn sample_endpoint(id: &str, card: u32, device: u32, protocols: u8) -> UmpEndpointInfo {
    UmpEndpointInfo {
        endpoint_id: id.to_string(),
        name: "主控键盘".to_string(),
        product_instance_id: "INST-001".to_string(),
        address: AlsaDeviceAddress::new(card, device, 0),
        protocol_mask: protocols,
        static_function_blocks: true,
        ump_version_major: 1,
        ump_version_minor: 1,
        legacy_port_count: 2,
        max_groups: 16,
        supports_jr_timestamps: true,
    }
}

fn sample_block(
    block_id: u8,
    name: &str,
    active: bool,
    first_group: u8,
    group_span: u8,
    midi1_compat: UmpMidi1CompatMode,
) -> FunctionBlockDescriptor {
    FunctionBlockDescriptor {
        block_id,
        name: name.to_string(),
        active,
        direction: UmpDirection::Bidirectional,
        ui_hint: UmpUiHint::Bidirectional,
        midi1_compat,
        first_group,
        group_span,
        midi_ci_version: 2,
        max_sysex8_streams: 4,
    }
}

#[test]
fn discovers_midi2_native_with_group_mapping() -> Result<(), AlsaUmpSpecError> {
    let kernel = AlsaKernelVersion::new(6, 8, 1);
    let endpoint = sample_endpoint("ep-midi2", 1, 0, 0x03);
    let blocks = vec![
        sample_block(0, "合成器", true, 0, 2, UmpMidi1CompatMode::NotMidi1),
        sample_block(
            1,
            "旧版接口",
            true,
            2,
            1,
            UmpMidi1CompatMode::Midi1UpTo32Mbps,
        ),
        sample_block(2, "备用通道", false, 3, 1, UmpMidi1CompatMode::NotMidi1),
    ];

    let report = build_endpoint_report(
        kernel,
        &endpoint,
        &blocks,
        true,
        FallbackPolicy::PreferMidi2AllowFallback,
    )?;

    assert_eq!(report.selected_protocol, UmpProtocolVersion::Midi2Ump);
    assert_eq!(report.device_path, "/dev/snd/umpC1D0");
    assert!(!report.used_fallback);
    assert_eq!(report.fallback_reason, None);
    assert_eq!(report.active_group_count, 3);
    assert!(report.inactive_groups.contains(&3));
    assert!(report.jr_timestamps_enabled);
    assert_eq!(report.legacy_port_to_group.get(&0), Some(&0));
    assert_eq!(report.legacy_port_to_group.get(&1), Some(&1));
    assert_eq!(report.legacy_port_to_group.get(&2), Some(&2));
    assert_eq!(
        report.group_mappings.get(&2).map(|m| m.protocol),
        Some(UmpProtocolVersion::Midi1Ump)
    );
    Ok(())
}

#[test]
fn falls_back_on_old_kernel_and_rejects_strict_mode() -> Result<(), AlsaUmpSpecError> {
    let old_kernel = AlsaKernelVersion::new(6, 4, 15);
    let endpoint = sample_endpoint("ep-old", 2, 1, 0x03);
    let blocks = vec![sample_block(
        0,
        "主块",
        true,
        0,
        2,
        UmpMidi1CompatMode::NotMidi1,
    )];

    let report = build_endpoint_report(
        old_kernel,
        &endpoint,
        &blocks,
        true,
        FallbackPolicy::PreferMidi2AllowFallback,
    )?;
    assert_eq!(report.selected_protocol, UmpProtocolVersion::Midi1Legacy);
    assert_eq!(report.device_path, "/dev/snd/midiC2D1");
    assert!(report.used_fallback);
    assert_eq!(
        report.fallback_reason,
        Some(LegacyFallbackReason::KernelTooOld)
    );
    assert!(!report.jr_timestamps_enabled);
    assert_eq!(report.active_group_count, 2);

    let err = build_endpoint_report(
        old_kernel,
        &endpoint,
        &blocks,
        true,
        FallbackPolicy::RequireMidi2Strict,
    );
    assert!(matches!(
        err,
        Err(AlsaUmpSpecError::LegacyDowngradeForbidden { .. })
    ));
    Ok(())
}

#[test]
fn rejects_overlapping_function_block_groups() {
    let mut catalog = AlsaUmpDiscoveryCatalog::new();
    let endpoint = sample_endpoint("ep-dup", 0, 0, 0x03);
    assert!(catalog.register_endpoint(endpoint, true).is_ok());
    assert!(
        catalog
            .register_function_block(
                "ep-dup",
                sample_block(0, "块甲", true, 0, 3, UmpMidi1CompatMode::NotMidi1),
            )
            .is_ok()
    );
    let err = catalog.register_function_block(
        "ep-dup",
        sample_block(1, "块乙", true, 2, 2, UmpMidi1CompatMode::NotMidi1),
    );
    assert!(matches!(
        err,
        Err(AlsaUmpSpecError::OverlappingFunctionBlockGroups {
            group: 2,
            existing_block_id: 0,
            new_block_id: 1,
            ..
        })
    ));
}

#[test]
fn summarizes_catalog_across_mixed_endpoints() -> Result<(), AlsaUmpSpecError> {
    let kernel = AlsaKernelVersion::new(6, 6, 0);
    let mut catalog = AlsaUmpDiscoveryCatalog::new();

    catalog.register_endpoint(sample_endpoint("ep-a", 0, 0, 0x03), true)?;
    catalog.register_function_block(
        "ep-a",
        sample_block(0, "主合成", true, 0, 2, UmpMidi1CompatMode::NotMidi1),
    )?;

    catalog.register_endpoint(sample_endpoint("ep-b", 1, 0, 0x01), true)?;
    catalog.register_function_block(
        "ep-b",
        sample_block(
            0,
            "旧协议块",
            true,
            0,
            1,
            UmpMidi1CompatMode::Midi1UpTo32Mbps,
        ),
    )?;

    catalog.register_endpoint(sample_endpoint("ep-c", 2, 0, 0x03), false)?;

    let summary = catalog.discover_all(kernel, FallbackPolicy::PreferMidi2AllowFallback)?;
    assert_eq!(summary.total_endpoints, 3);
    assert_eq!(summary.midi2_native_endpoints, 1);
    assert_eq!(summary.midi1_ump_endpoints, 1);
    assert_eq!(summary.legacy_fallback_endpoints, 1);
    assert_eq!(summary.total_active_groups, 5);

    let resolved =
        catalog.resolve_legacy_port("ep-a", kernel, FallbackPolicy::PreferMidi2AllowFallback, 1)?;
    assert_eq!(resolved, 1);
    Ok(())
}

#[test]
fn handles_ump_packet_lengths_and_midi1_cv_roundtrip() -> Result<(), AlsaUmpSpecError> {
    assert_eq!(ump_packet_word_count(0x2), Some(1));
    assert_eq!(ump_packet_word_count(0x4), Some(2));
    assert_eq!(ump_packet_word_count(0x5), Some(4));
    assert_eq!(ump_packet_word_count(0xB), Some(3));
    assert_eq!(ump_packet_word_count(0x10), None);

    let word = encode_midi1_cv_to_ump(5, 0x92, 60, 100)?;
    let (msg_type, group) = validate_ump_packet(&[word])?;
    assert_eq!(msg_type, 0x2);
    assert_eq!(group, 5);

    let decoded = decode_ump_midi1_cv_to_legacy(word)?;
    assert_eq!(decoded, (5, 0x92, 60, 100));

    let bad = validate_ump_packet(&[0x4000_0000]);
    assert!(matches!(
        bad,
        Err(AlsaUmpSpecError::InvalidMidi2PacketWords {
            packet_type: 0x4,
            word_count: 1,
        })
    ));
    Ok(())
}
