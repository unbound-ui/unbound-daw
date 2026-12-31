use std::collections::BTreeMap;

use super::{
    ConflictKind, FNV1A_OFFSET_BASIS, LearnState, MAX_BANKS, MidiInputMessage, MidiLearnError,
    MidiLearnMapping, MidiLearnMappingTable, MidiLearnSession, MidiSource, RelativeEncoding,
    SCHEMA_VERSION, TakeoverInput, TakeoverMode, TakeoverState, fnv1a64,
};

fn build_mapping(
    id: &str,
    bank_id: &str,
    source: MidiSource,
    target_param_id: &str,
    takeover: TakeoverMode,
) -> MidiLearnMapping {
    MidiLearnMapping {
        id: id.to_string(),
        bank_id: bank_id.to_string(),
        source,
        target_param_id: target_param_id.to_string(),
        min_norm: 0.0,
        max_norm: 1.0,
        inverted: false,
        takeover,
        enabled: true,
    }
}

fn contains_ascii_only(text: &str) -> bool {
    text.chars().all(|c| c.is_ascii())
}

#[test]
fn takeover_pickup_latches_on_window_or_crossing() -> Result<(), MidiLearnError> {
    let mode = TakeoverMode::default_pickup();
    let mut state = TakeoverState::new();
    let v1 = state.apply(mode, 0.5, TakeoverInput::Absolute(0.1))?;
    assert!((v1 - 0.5).abs() < 1e-9);
    assert!(!state.latched);

    let v2 = state.apply(mode, 0.5, TakeoverInput::Absolute(0.49))?;
    assert!(state.latched);
    assert!((v2 - 0.49).abs() < 1e-9);

    let v3 = state.apply(mode, 0.49, TakeoverInput::Absolute(0.9))?;
    assert!((v3 - 0.9).abs() < 1e-9);

    state.reset();
    assert!(!state.latched);
    let c1 = state.apply(mode, 0.5, TakeoverInput::Absolute(0.2))?;
    assert!((c1 - 0.5).abs() < 1e-9);
    let c2 = state.apply(mode, 0.5, TakeoverInput::Absolute(0.8))?;
    assert!(state.latched);
    assert!((c2 - 0.8).abs() < 1e-9);
    Ok(())
}

#[test]
fn takeover_scaled_converges_without_jump() -> Result<(), MidiLearnError> {
    let mut state = TakeoverState::new();
    let s1 = state.apply(TakeoverMode::Scaled, 0.6, TakeoverInput::Absolute(0.2))?;
    assert!((s1 - 0.6).abs() < 1e-9);
    assert!(!state.latched);

    let s2 = state.apply(TakeoverMode::Scaled, 0.6, TakeoverInput::Absolute(0.6))?;
    assert!((s2 - 0.8).abs() < 1e-9);

    let s3 = state.apply(TakeoverMode::Scaled, 0.8, TakeoverInput::Absolute(1.0))?;
    assert!(state.latched);
    assert!((s3 - 1.0).abs() < 1e-9);

    let mut down = TakeoverState::new();
    let d1 = down.apply(TakeoverMode::Scaled, 0.4, TakeoverInput::Absolute(0.8))?;
    assert!((d1 - 0.4).abs() < 1e-9);
    let d2 = down.apply(TakeoverMode::Scaled, 0.4, TakeoverInput::Absolute(0.9))?;
    assert!((d2 - 0.4).abs() < 1e-9);
    let d3 = down.apply(TakeoverMode::Scaled, 0.4, TakeoverInput::Absolute(0.45))?;
    assert!((d3 - 0.2).abs() < 1e-9);
    Ok(())
}

#[test]
fn takeover_relative_encodings_decode_and_clamp() -> Result<(), MidiLearnError> {
    let mut s_bin = TakeoverState::new();
    let m_bin = TakeoverMode::Relative {
        encoding: RelativeEncoding::BinaryOffset64,
        step_permille: 20,
    };
    let r1 = s_bin.apply(m_bin, 0.5, TakeoverInput::RelativeTick(66))?;
    assert!((r1 - 0.54).abs() < 1e-9);
    let r2 = s_bin.apply(m_bin, r1, TakeoverInput::RelativeTick(60))?;
    assert!((r2 - 0.46).abs() < 1e-9);

    let mut s_twos = TakeoverState::new();
    let m_twos = TakeoverMode::default_relative(RelativeEncoding::TwosComplement);
    let t1 = s_twos.apply(m_twos, 0.5, TakeoverInput::RelativeTick(2))?;
    assert!((t1 - 0.52).abs() < 1e-9);
    let t2 = s_twos.apply(m_twos, t1, TakeoverInput::RelativeTick(126))?;
    assert!((t2 - 0.5).abs() < 1e-9);

    let mut s_sign = TakeoverState::new();
    let m_sign = TakeoverMode::default_relative(RelativeEncoding::SignBit64);
    let g1 = s_sign.apply(m_sign, 0.99, TakeoverInput::RelativeTick(5))?;
    assert!((g1 - 1.0).abs() < 1e-9);
    let g2 = s_sign.apply(m_sign, 0.01, TakeoverInput::RelativeTick(0x40 | 5))?;
    assert!((g2 - 0.0).abs() < 1e-9);
    let g3 = s_sign.apply(m_sign, 0.5, TakeoverInput::Absolute(0.5))?;
    assert!((g3 - 0.5).abs() < 1e-9);
    let g4 = s_sign.apply(m_sign, 0.5, TakeoverInput::Absolute(0.75))?;
    assert!((g4 - 0.75).abs() < 1e-9);
    Ok(())
}

#[test]
fn conflict_detection_covers_source_target_and_cc14_overlap() -> Result<(), MidiLearnError> {
    let mut table = MidiLearnMappingTable::new("主控台", "bank_a", "混音组")?;
    let m1 = build_mapping(
        "map_1",
        "bank_a",
        MidiSource::Cc7 { channel: 0, cc: 10 },
        "track.1.pan",
        TakeoverMode::default_pickup(),
    );
    assert!(table.insert_mapping(m1, true)?.is_empty());

    let dup_source = build_mapping(
        "map_2",
        "bank_a",
        MidiSource::Cc7 { channel: 0, cc: 10 },
        "track.2.pan",
        TakeoverMode::Scaled,
    );
    assert!(matches!(
        table.insert_mapping(dup_source.clone(), true),
        Err(MidiLearnError::ConflictRejected { .. })
    ));
    let c_src = table.insert_mapping(dup_source, false)?;
    assert_eq!(c_src.len(), 1);
    assert_eq!(c_src[0].kind, ConflictKind::DuplicateSource);

    let dup_target = build_mapping(
        "map_3",
        "bank_a",
        MidiSource::Cc7 { channel: 0, cc: 11 },
        "track.1.pan",
        TakeoverMode::Scaled,
    );
    let c_tgt = table.insert_mapping(dup_target, false)?;
    assert_eq!(c_tgt.len(), 1);
    assert_eq!(c_tgt[0].kind, ConflictKind::DuplicateTarget);

    let cc14_overlap = build_mapping(
        "map_4",
        "bank_a",
        MidiSource::Cc14 {
            channel: 0,
            msb_cc: 10,
            lsb_cc: 42,
        },
        "track.3.gain",
        TakeoverMode::Scaled,
    );
    let c_ov = table.insert_mapping(cc14_overlap, false)?;
    assert_eq!(c_ov.len(), 2);
    assert!(c_ov.iter().all(|c| c.kind == ConflictKind::Cc14OverlapsCc7));
    assert_eq!(table.detect_bank_conflicts("bank_a")?.len(), 4);
    assert_eq!(table.detect_all_conflicts().len(), 4);
    Ok(())
}

#[test]
fn multi_bank_switching_and_dispatch_isolation() -> Result<(), MidiLearnError> {
    let mut table = MidiLearnMappingTable::new("X-Touch", "bank_1", "推子组")?;
    table.add_bank("bank_2", "效果组")?;
    table.insert_mapping(
        build_mapping(
            "m1",
            "bank_1",
            MidiSource::Cc7 { channel: 0, cc: 7 },
            "master.gain",
            TakeoverMode::Scaled,
        ),
        true,
    )?;
    let mut inverted_map = build_mapping(
        "m2",
        "bank_2",
        MidiSource::Cc7 { channel: 0, cc: 7 },
        "fx.reverb.mix",
        TakeoverMode::Pickup {
            window_permille: 50,
        },
    );
    inverted_map.min_norm = 0.2;
    inverted_map.max_norm = 0.8;
    inverted_map.inverted = true;
    table.insert_mapping(inverted_map, true)?;
    assert!(table.detect_all_conflicts().is_empty());

    let msg = MidiInputMessage::Cc7 {
        channel: 0,
        cc: 7,
        value: 127,
    };
    let mut current = BTreeMap::new();
    current.insert("master.gain".to_string(), 1.0);
    current.insert("fx.reverb.mix".to_string(), 1.0);
    let mut states = BTreeMap::new();

    let out_b1 = table.dispatch_message(&msg, &current, &mut states)?;
    assert_eq!(out_b1.len(), 1);
    assert_eq!(out_b1[0].0, "master.gain");
    assert!((out_b1[0].1 - 1.0).abs() < 1e-6);

    assert_eq!(table.cycle_bank(true)?, "bank_2");
    assert_eq!(table.active_bank()?.name, "效果组");
    let out_b2 = table.dispatch_message(&msg, &current, &mut states)?;
    assert_eq!(out_b2.len(), 1);
    assert_eq!(out_b2[0].0, "fx.reverb.mix");
    assert!((out_b2[0].1 - 0.2).abs() < 1e-6);

    assert_eq!(table.cycle_bank(false)?, "bank_1");
    table.switch_bank("bank_2")?;
    let removed = table.remove_bank("bank_2")?;
    assert_eq!(removed.id, "bank_2");
    assert_eq!(table.active_bank_id, "bank_1");
    assert!(matches!(
        table.remove_bank("bank_1"),
        Err(MidiLearnError::LastBankCannotBeRemoved)
    ));
    Ok(())
}

#[test]
fn learn_session_captures_and_detects_conflicts() -> Result<(), MidiLearnError> {
    let mut table = MidiLearnMappingTable::new("APC", "bank_a", "主层")?;
    let mut session = MidiLearnSession::new();
    assert!(matches!(
        session.capture(
            &mut table,
            &MidiInputMessage::PitchBend14 {
                channel: 0,
                value14: 8192,
            },
            true,
        ),
        Err(MidiLearnError::LearnNotListening)
    ));

    session.begin_listen(
        &table,
        "bank_a",
        "learn_1",
        "track.1.volume",
        TakeoverMode::default_pickup(),
    )?;
    let state = session.capture(
        &mut table,
        &MidiInputMessage::Nrpn14 {
            channel: 1,
            param_msb: 2,
            param_lsb: 3,
            value14: 1000,
        },
        true,
    )?;
    assert!(matches!(state, LearnState::Captured { .. }));

    session.begin_listen(
        &table,
        "bank_a",
        "learn_2",
        "track.2.volume",
        TakeoverMode::Scaled,
    )?;
    let conflict_state = session.capture(
        &mut table,
        &MidiInputMessage::Nrpn14 {
            channel: 1,
            param_msb: 2,
            param_lsb: 3,
            value14: 2000,
        },
        false,
    )?;
    assert!(matches!(
        conflict_state,
        LearnState::ConflictDetected { .. }
    ));
    session.cancel();
    assert_eq!(session.state, LearnState::Idle);
    Ok(())
}

#[test]
fn deterministic_json_roundtrip_and_fnv1a_checksum() -> Result<(), MidiLearnError> {
    let mut table = MidiLearnMappingTable::new("控台 \"中文\" \\ 测试", "b2", "副组")?;
    table.add_bank("b1", "主组")?;
    table.insert_mapping(
        build_mapping(
            "m_note",
            "b1",
            MidiSource::Note {
                channel: 2,
                note: 60,
            },
            "transport.play",
            TakeoverMode::Pickup {
                window_permille: 25,
            },
        ),
        true,
    )?;
    table.insert_mapping(
        build_mapping(
            "m_rel",
            "b2",
            MidiSource::Cc7 { channel: 3, cc: 16 },
            "synth.cutoff",
            TakeoverMode::Relative {
                encoding: RelativeEncoding::BinaryOffset64,
                step_permille: 15,
            },
        ),
        true,
    )?;
    table.insert_mapping(
        build_mapping(
            "m_cc14",
            "b2",
            MidiSource::Cc14 {
                channel: 4,
                msb_cc: 1,
                lsb_cc: 33,
            },
            "synth.res",
            TakeoverMode::Scaled,
        ),
        true,
    )?;
    table.insert_mapping(
        build_mapping(
            "m_pb",
            "b2",
            MidiSource::PitchBend14 { channel: 5 },
            "synth.bend",
            TakeoverMode::Scaled,
        ),
        true,
    )?;

    let json1 = table.canonical_json();
    let json2 = table.canonical_json();
    assert_eq!(json1, json2);

    let parsed = MidiLearnMappingTable::from_json(&json1)?;
    assert_eq!(parsed, table);
    assert_eq!(parsed.schema_version, SCHEMA_VERSION);
    assert_eq!(parsed.payload_checksum_hex(), table.payload_checksum_hex());
    assert_eq!(fnv1a64(b""), FNV1A_OFFSET_BASIS);

    let tampered = json1.replace("synth.cutoff", "synth.filter");
    assert!(matches!(
        MidiLearnMappingTable::from_json(&tampered),
        Err(MidiLearnError::ChecksumMismatch { .. })
    ));

    let wrong_version = json1.replace("\"schema_version\":1", "\"schema_version\":99");
    assert!(matches!(
        MidiLearnMappingTable::from_json(&wrong_version),
        Err(MidiLearnError::SchemaVersionMismatch {
            expected: 1,
            found: 99,
        })
    ));

    assert!(matches!(
        MidiLearnMappingTable::from_json("{invalid"),
        Err(MidiLearnError::JsonParse { .. })
    ));
    Ok(())
}

#[test]
fn error_messages_are_chinese_and_enforce_limits() -> Result<(), MidiLearnError> {
    let sample_errors = [
        MidiLearnError::EmptyControllerName,
        MidiLearnError::EmptyBankId,
        MidiLearnError::EmptyBankName,
        MidiLearnError::EmptyMappingId,
        MidiLearnError::EmptyTargetParamId,
        MidiLearnError::InvalidMidiChannel { channel: 20 },
        MidiLearnError::InvalidMidiData7 {
            label: "CC 编号",
            value: 200,
        },
        MidiLearnError::InvalidMidiData14 {
            label: "弯音数值",
            value: 20000,
        },
        MidiLearnError::InvalidRange { field: "min_norm" },
        MidiLearnError::InvalidPickupWindow { window_permille: 0 },
        MidiLearnError::InvalidRelativeStep { step_permille: 0 },
        MidiLearnError::InvalidControlValue {
            detail: "NaN".to_string(),
        },
        MidiLearnError::DuplicateBankId {
            bank_id: "b1".to_string(),
        },
        MidiLearnError::BankNotFound {
            bank_id: "b9".to_string(),
        },
        MidiLearnError::LastBankCannotBeRemoved,
        MidiLearnError::BankLimitExceeded { max: MAX_BANKS },
        MidiLearnError::DuplicateMappingId {
            mapping_id: "m1".to_string(),
        },
        MidiLearnError::MappingNotFound {
            mapping_id: "m9".to_string(),
        },
        MidiLearnError::BankMappingLimitExceeded {
            bank_id: "b1".to_string(),
            max: 128,
        },
        MidiLearnError::TotalMappingLimitExceeded { max: 512 },
        MidiLearnError::LearnNotListening,
        MidiLearnError::ConflictRejected {
            detail: "重复".to_string(),
        },
        MidiLearnError::JsonParse {
            detail: "语法错误".to_string(),
        },
        MidiLearnError::SchemaVersionMismatch {
            expected: 1,
            found: 2,
        },
        MidiLearnError::ChecksumMismatch {
            expected: "a".to_string(),
            actual: "b".to_string(),
        },
    ];
    for err in sample_errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(!contains_ascii_only(&msg));
    }

    let mut table = MidiLearnMappingTable::new("测试器", "b0", "第0组")?;
    for idx in 1..MAX_BANKS {
        table.add_bank(&format!("b{idx}"), &format!("第{idx}组"))?;
    }
    assert!(matches!(
        table.add_bank("overflow", "溢出组"),
        Err(MidiLearnError::BankLimitExceeded { max: MAX_BANKS })
    ));

    let bad_channel = MidiSource::Cc7 { channel: 16, cc: 1 };
    assert!(bad_channel.validate().is_err());
    let mut bad_map = build_mapping("m", "b0", bad_channel, "p", TakeoverMode::Scaled);
    assert!(bad_map.validate().is_err());
    bad_map.source = MidiSource::Cc14 {
        channel: 0,
        msb_cc: 10,
        lsb_cc: 10,
    };
    assert!(bad_map.validate().is_err());
    bad_map.source = MidiSource::Note {
        channel: 0,
        note: 60,
    };
    bad_map.min_norm = 0.8;
    bad_map.max_norm = 0.2;
    assert!(bad_map.validate().is_err());
    Ok(())
}
