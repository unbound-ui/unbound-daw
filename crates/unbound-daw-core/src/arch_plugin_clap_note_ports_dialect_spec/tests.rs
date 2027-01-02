use std::collections::BTreeMap;

use super::{
    DialectMask, HostDialectPolicy, NoteDialect, NotePortDescriptor, NotePortId, NotePortRegistry,
    NotePortsSpecError, NoteRoute, PortDirection, TranslationPath, detect_port_cycles,
    negotiate_all_ports, negotiate_port_dialect, resolve_translation_path, validate_host_policy,
    validate_port_descriptor,
};

fn sample_port(
    id: u32,
    index: u32,
    direction: PortDirection,
    name: &str,
    dialects: &[NoteDialect],
    preferred: Option<NoteDialect>,
    channel_count: u8,
) -> NotePortDescriptor {
    NotePortDescriptor {
        id: NotePortId(id),
        index,
        direction,
        name: name.to_string(),
        supported_dialects: DialectMask::from_dialects(dialects),
        preferred_dialect: preferred,
        channel_count,
    }
}

#[test]
fn dialect_mask_round_trip_and_unknown_bits() {
    let mut mask = DialectMask::empty();
    assert!(mask.is_empty());
    mask.insert(NoteDialect::Clap);
    mask.insert(NoteDialect::Midi2);
    assert_eq!(mask.count(), 2);
    assert!(mask.contains(NoteDialect::Clap));
    assert!(mask.contains(NoteDialect::Midi2));
    assert!(!mask.contains(NoteDialect::Midi));
    assert_eq!(mask.unknown_bits(), 0);
    assert_eq!(
        NoteDialect::from_mask(NoteDialect::MidiMpe.to_mask()),
        Some(NoteDialect::MidiMpe)
    );
    assert_eq!(NoteDialect::from_mask(0b101), None);

    let bad = DialectMask::new(0x10);
    assert_eq!(bad.unknown_bits(), 0x10);
    assert!(NoteDialect::Clap.supports_poly_expression());
    assert!(NoteDialect::MidiMpe.supports_poly_expression());
    assert!(NoteDialect::Midi2.supports_poly_expression());
    assert!(!NoteDialect::Midi.supports_poly_expression());
}

#[test]
fn validate_port_descriptor_rejects_invalid_inputs() {
    let empty_name = sample_port(
        1,
        0,
        PortDirection::Input,
        "   ",
        &[NoteDialect::Clap],
        None,
        0,
    );
    assert_eq!(
        validate_port_descriptor(&empty_name),
        Err(NotePortsSpecError::EmptyPortName {
            port_id: NotePortId(1)
        })
    );

    let empty_mask = sample_port(2, 0, PortDirection::Input, "主音符", &[], None, 16);
    assert_eq!(
        validate_port_descriptor(&empty_mask),
        Err(NotePortsSpecError::EmptySupportedDialects {
            port_id: NotePortId(2)
        })
    );

    let bad_preferred = sample_port(
        3,
        0,
        PortDirection::Input,
        "键盘",
        &[NoteDialect::Midi],
        Some(NoteDialect::Midi2),
        16,
    );
    assert_eq!(
        validate_port_descriptor(&bad_preferred),
        Err(NotePortsSpecError::PreferredDialectNotSupported {
            port_id: NotePortId(3),
            preferred: NoteDialect::Midi2
        })
    );

    let zero_midi_channels = sample_port(
        4,
        0,
        PortDirection::Input,
        "外设",
        &[NoteDialect::Midi],
        None,
        0,
    );
    assert_eq!(
        validate_port_descriptor(&zero_midi_channels),
        Err(NotePortsSpecError::InvalidChannelCount {
            port_id: NotePortId(4),
            channel_count: 0
        })
    );

    let too_many_channels = sample_port(
        5,
        0,
        PortDirection::Input,
        "超界",
        &[NoteDialect::Midi],
        None,
        17,
    );
    assert_eq!(
        validate_port_descriptor(&too_many_channels),
        Err(NotePortsSpecError::InvalidChannelCount {
            port_id: NotePortId(5),
            channel_count: 17
        })
    );
}

#[test]
fn validate_host_policy_checks_duplicates_and_empty() {
    let mut policy = HostDialectPolicy::default();
    assert!(validate_host_policy(&policy).is_ok());

    policy.priority_order = vec![NoteDialect::Clap, NoteDialect::Clap];
    assert_eq!(
        validate_host_policy(&policy),
        Err(NotePortsSpecError::DuplicatePriorityDialect {
            dialect: NoteDialect::Clap
        })
    );

    policy.priority_order.clear();
    assert_eq!(
        validate_host_policy(&policy),
        Err(NotePortsSpecError::EmptyPriorityOrder)
    );

    policy.host_supported = DialectMask::empty();
    assert_eq!(
        validate_host_policy(&policy),
        Err(NotePortsSpecError::EmptyHostSupportedDialects)
    );
}

#[test]
fn negotiate_prefers_plugin_preference_and_supports_priority_fallback() {
    let policy = HostDialectPolicy::default();
    let port_pref = sample_port(
        10,
        0,
        PortDirection::Input,
        "主输入",
        &[NoteDialect::Clap, NoteDialect::Midi2, NoteDialect::Midi],
        Some(NoteDialect::Midi2),
        16,
    );
    let neg_pref = negotiate_port_dialect(&port_pref, &policy);
    assert!(neg_pref.is_ok());
    if let Ok(item) = neg_pref {
        assert_eq!(item.dialect, NoteDialect::Midi2);
        assert!(item.used_preferred);
        assert!(!item.fallback_applied);
    }

    let mut no_pref_policy = HostDialectPolicy::default();
    no_pref_policy.require_preferred_if_supported = false;
    no_pref_policy.priority_order =
        vec![NoteDialect::Clap, NoteDialect::MidiMpe, NoteDialect::Midi];
    let port_fallback = sample_port(
        11,
        1,
        PortDirection::Output,
        "备选输出",
        &[NoteDialect::MidiMpe, NoteDialect::Midi],
        None,
        16,
    );
    let neg_fb = negotiate_port_dialect(&port_fallback, &no_pref_policy);
    assert!(neg_fb.is_ok());
    if let Ok(item) = neg_fb {
        assert_eq!(item.dialect, NoteDialect::MidiMpe);
        assert!(!item.used_preferred);
        assert!(item.fallback_applied);
    }
}

#[test]
fn negotiate_rejects_disallowed_midi_fallback_and_disjoint_masks() {
    let mut strict_policy = HostDialectPolicy::default();
    strict_policy.allow_fallback_to_midi = false;
    let midi_only = sample_port(
        20,
        0,
        PortDirection::Input,
        "仅 MIDI 端口",
        &[NoteDialect::Midi],
        Some(NoteDialect::Midi),
        16,
    );
    assert_eq!(
        negotiate_port_dialect(&midi_only, &strict_policy),
        Err(NotePortsSpecError::FallbackDisallowed {
            port_id: NotePortId(20),
            dialect: NoteDialect::Midi
        })
    );

    let mut clap_only_host = HostDialectPolicy::default();
    clap_only_host.host_supported = DialectMask::from_dialects(&[NoteDialect::Clap]);
    assert_eq!(
        negotiate_port_dialect(&midi_only, &clap_only_host),
        Err(NotePortsSpecError::NoCommonDialect {
            port_id: NotePortId(20)
        })
    );
}

#[test]
fn negotiate_all_ports_detects_duplicates_and_builds_report() {
    let policy = HostDialectPolicy::default();
    let ports = vec![
        sample_port(
            1,
            0,
            PortDirection::Output,
            "音序器输出",
            &[NoteDialect::Clap, NoteDialect::Midi2],
            Some(NoteDialect::Clap),
            16,
        ),
        sample_port(
            2,
            0,
            PortDirection::Input,
            "合成器输入",
            &[NoteDialect::Midi2, NoteDialect::Midi],
            None,
            16,
        ),
    ];
    let res = negotiate_all_ports(&ports, &policy);
    assert!(res.is_ok());
    if let Ok((_, report)) = res {
        assert_eq!(report.input_port_count, 1);
        assert_eq!(report.output_port_count, 1);
        assert_eq!(report.preferred_hit_count, 1);
        assert_eq!(report.fallback_count, 1);
        assert_eq!(report.dialect_counts.get(&NoteDialect::Clap), Some(&1));
        assert_eq!(report.dialect_counts.get(&NoteDialect::Midi2), Some(&1));
    }

    let dup_id = vec![
        sample_port(
            1,
            0,
            PortDirection::Input,
            "A",
            &[NoteDialect::Clap],
            None,
            0,
        ),
        sample_port(
            1,
            1,
            PortDirection::Input,
            "B",
            &[NoteDialect::Clap],
            None,
            0,
        ),
    ];
    assert_eq!(
        negotiate_all_ports(&dup_id, &policy),
        Err(NotePortsSpecError::DuplicatePortId {
            port_id: NotePortId(1)
        })
    );

    let dup_idx = vec![
        sample_port(
            1,
            0,
            PortDirection::Input,
            "A",
            &[NoteDialect::Clap],
            None,
            0,
        ),
        sample_port(
            2,
            0,
            PortDirection::Input,
            "B",
            &[NoteDialect::Clap],
            None,
            0,
        ),
    ];
    assert_eq!(
        negotiate_all_ports(&dup_idx, &policy),
        Err(NotePortsSpecError::DuplicatePortIndex {
            direction: PortDirection::Input,
            index: 0
        })
    );
}

#[test]
fn routing_validation_covers_translation_remap_and_errors() {
    let policy = HostDialectPolicy::default();
    let ports = vec![
        sample_port(
            100,
            0,
            PortDirection::Output,
            "主输出",
            &[NoteDialect::Clap],
            Some(NoteDialect::Clap),
            16,
        ),
        sample_port(
            200,
            0,
            PortDirection::Input,
            "MIDI1 输入",
            &[NoteDialect::Midi],
            Some(NoteDialect::Midi),
            16,
        ),
        sample_port(
            300,
            1,
            PortDirection::Input,
            "CLAP 输入",
            &[NoteDialect::Clap],
            Some(NoteDialect::Clap),
            16,
        ),
    ];

    let mut remap = BTreeMap::new();
    remap.insert(0, 1);
    remap.insert(2, 3);
    let route_ok = NoteRoute {
        route_id: "r_lossy_ok".to_string(),
        source_port: NotePortId(100),
        target_port: NotePortId(200),
        channel_remap: remap,
        allow_lossy_translation: true,
    };
    let built = NotePortRegistry::build(&ports, &[route_ok], &policy);
    assert!(built.is_ok());
    if let Ok((registry, _)) = built {
        let r = registry.routes().get("r_lossy_ok");
        assert!(r.is_some());
        if let Some(item) = r {
            assert_eq!(item.translation, TranslationPath::ClapToMidi1);
            assert!(item.is_lossy);
            assert_eq!(item.channel_remap.get(&0), Some(&1));
        }
    }

    let route_lossy_blocked = NoteRoute {
        route_id: "r_block".to_string(),
        source_port: NotePortId(100),
        target_port: NotePortId(200),
        channel_remap: BTreeMap::new(),
        allow_lossy_translation: false,
    };
    assert_eq!(
        NotePortRegistry::build(&ports, &[route_lossy_blocked], &policy),
        Err(NotePortsSpecError::LossyTranslationDisallowed {
            route_id: "r_block".to_string(),
            translation: TranslationPath::ClapToMidi1
        })
    );

    let route_bad_dir = NoteRoute {
        route_id: "r_dir".to_string(),
        source_port: NotePortId(200),
        target_port: NotePortId(100),
        channel_remap: BTreeMap::new(),
        allow_lossy_translation: true,
    };
    assert_eq!(
        NotePortRegistry::build(&ports, &[route_bad_dir], &policy),
        Err(NotePortsSpecError::InvalidRouteDirection {
            route_id: "r_dir".to_string(),
            source_direction: PortDirection::Input,
            target_direction: PortDirection::Output
        })
    );

    let mut conflict_remap = BTreeMap::new();
    conflict_remap.insert(0, 5);
    conflict_remap.insert(1, 5);
    let route_conflict = NoteRoute {
        route_id: "r_conflict".to_string(),
        source_port: NotePortId(100),
        target_port: NotePortId(300),
        channel_remap: conflict_remap,
        allow_lossy_translation: true,
    };
    assert_eq!(
        NotePortRegistry::build(&ports, &[route_conflict], &policy),
        Err(NotePortsSpecError::ChannelRemapConflict {
            route_id: "r_conflict".to_string(),
            target_channel: 5
        })
    );

    let route_self = NoteRoute {
        route_id: "r_self".to_string(),
        source_port: NotePortId(100),
        target_port: NotePortId(100),
        channel_remap: BTreeMap::new(),
        allow_lossy_translation: false,
    };
    assert_eq!(
        NotePortRegistry::build(&ports, &[route_self], &policy),
        Err(NotePortsSpecError::SelfLoopRoute {
            route_id: "r_self".to_string(),
            port_id: NotePortId(100)
        })
    );
}

#[test]
fn detect_port_cycles_and_translation_matrix() {
    assert_eq!(
        resolve_translation_path(NoteDialect::Midi, NoteDialect::Midi2),
        TranslationPath::Midi1ToMidi2
    );
    assert!(!TranslationPath::Midi1ToMidi2.is_lossy());
    assert!(TranslationPath::Midi2ToMidi1.is_lossy());
    assert_eq!(
        resolve_translation_path(NoteDialect::Midi2, NoteDialect::Midi2),
        TranslationPath::Direct
    );

    let acyclic = vec![
        (NotePortId(1), NotePortId(2)),
        (NotePortId(2), NotePortId(3)),
    ];
    assert!(detect_port_cycles(&acyclic).is_ok());

    let cyclic = vec![
        (NotePortId(1), NotePortId(2)),
        (NotePortId(2), NotePortId(3)),
        (NotePortId(3), NotePortId(1)),
    ];
    assert!(matches!(
        detect_port_cycles(&cyclic),
        Err(NotePortsSpecError::CycleDetected { .. })
    ));
}
