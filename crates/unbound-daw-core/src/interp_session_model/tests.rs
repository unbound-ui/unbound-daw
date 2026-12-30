use super::{
    ConferenceSeat, INTERP_SESSION_SCHEMA_KEY, INTERP_SESSION_SCHEMA_VERSION, InputSourceRef,
    InterpSessionError, InterpSessionModel, InterpreterBoothSpec, LanguageChannelSpec,
    MAX_LANGUAGE_CHANNELS, MicState, OutputBusSlot, SeatRole, SessionArbitrator,
    active_live_seat_ids, fnv1a_64,
};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

fn make_seat(seat_id: u16, role: SeatRole, time_limit_secs: u32) -> ConferenceSeat {
    ConferenceSeat {
        seat_id,
        display_name: format!("席位-{}", seat_id),
        delegation_code: format!("D{}", seat_id),
        role,
        mic_state: MicState::Off,
        time_limit_secs,
        elapsed_secs: 0,
    }
}

fn make_booth(
    booth_id: u8,
    listening_source: InputSourceRef,
    output_ch: u8,
) -> InterpreterBoothSpec {
    let mut output_channels = BTreeMap::new();
    output_channels.insert(OutputBusSlot::ChannelA, output_ch);
    InterpreterBoothSpec {
        booth_id,
        booth_label: format!("译员间-{}", booth_id),
        listening_source,
        active_output_slot: OutputBusSlot::ChannelA,
        output_channels,
        cough_muted: false,
        active_interpreter_index: 0,
    }
}

fn create_base_session(max_open_mics: usize) -> Result<InterpSessionModel, InterpSessionError> {
    let mut model = InterpSessionModel::new("国际气候峰会全会", max_open_mics)?;
    model.register_seat(make_seat(1, SeatRole::Chairman, 0))?;
    model.register_seat(make_seat(2, SeatRole::Delegate, 60))?;
    model.register_seat(make_seat(3, SeatRole::Delegate, 60))?;
    model.register_seat(make_seat(4, SeatRole::Delegate, 60))?;
    model.register_seat(make_seat(5, SeatRole::VipGuest, 120))?;
    Ok(model)
}

#[test]
fn fifo_queue_and_nom_cap() {
    let model_res = create_base_session(2);
    assert!(model_res.is_ok());
    let Ok(mut model) = model_res else {
        return;
    };

    assert_eq!(model.request_floor(2), Ok(MicState::Live));
    assert_eq!(model.request_floor(3), Ok(MicState::Live));
    assert_eq!(model.request_floor(4), Ok(MicState::Queued));
    assert_eq!(model.request_floor(5), Ok(MicState::Queued));
    assert_eq!(active_live_seat_ids(&model).len(), 2);
    assert_eq!(model.request_queue.len(), 2);
    assert_eq!(model.request_queue.front().copied(), Some(4));

    assert_eq!(model.release_floor(2), Ok(Some(4)));
    assert_eq!(
        model.seats.get(&4).map(|s| s.mic_state),
        Some(MicState::Live)
    );
    assert_eq!(
        model.seats.get(&5).map(|s| s.mic_state),
        Some(MicState::Queued)
    );
    assert_eq!(model.release_floor(3), Ok(Some(5)));
    assert_eq!(active_live_seat_ids(&model).len(), 2);
}

#[test]
fn chairman_override_preemption() {
    let model_res = create_base_session(3);
    assert!(model_res.is_ok());
    let Ok(mut model) = model_res else {
        return;
    };

    assert_eq!(model.request_floor(2), Ok(MicState::Live));
    assert_eq!(model.request_floor(3), Ok(MicState::Live));
    assert_eq!(
        model.trigger_chairman_override(2, true),
        Err(InterpSessionError::ChairmanPrivilegeRequired(2))
    );

    assert_eq!(model.trigger_chairman_override(1, true), Ok(2));
    assert!(model.chairman_override_active);
    assert_eq!(
        model.seats.get(&1).map(|s| s.mic_state),
        Some(MicState::PriorityOverride)
    );
    assert_eq!(
        model.seats.get(&2).map(|s| s.mic_state),
        Some(MicState::MutedByChairman)
    );
    assert_eq!(
        model.seats.get(&3).map(|s| s.mic_state),
        Some(MicState::MutedByChairman)
    );

    assert_eq!(model.request_floor(4), Ok(MicState::MutedByChairman));
    assert_eq!(model.trigger_chairman_override(1, false), Ok(3));
    assert!(!model.chairman_override_active);
    assert_eq!(
        model.seats.get(&1).map(|s| s.mic_state),
        Some(MicState::Off)
    );
    assert_eq!(active_live_seat_ids(&model).len(), 3);
}

#[test]
fn speaker_clock_timeout() {
    let model_res = create_base_session(2);
    assert!(model_res.is_ok());
    let Ok(mut model) = model_res else {
        return;
    };

    assert_eq!(model.request_floor(2), Ok(MicState::Live));
    assert_eq!(model.request_floor(3), Ok(MicState::Live));
    assert_eq!(model.request_floor(4), Ok(MicState::Queued));

    let none_expired = model.advance_speaker_clocks(30);
    assert!(none_expired.is_empty());

    let expired = model.advance_speaker_clocks(30);
    assert_eq!(expired, vec![2, 3]);
    assert_eq!(
        model.seats.get(&2).map(|s| s.mic_state),
        Some(MicState::Off)
    );
    assert_eq!(
        model.seats.get(&3).map(|s| s.mic_state),
        Some(MicState::Off)
    );
    assert_eq!(
        model.seats.get(&4).map(|s| s.mic_state),
        Some(MicState::Live)
    );
}

#[test]
fn relay_dag_cycle_and_hop_limit() {
    let model_res = create_base_session(4);
    assert!(model_res.is_ok());
    let Ok(mut model) = model_res else {
        return;
    };

    assert!(
        model
            .register_booth(make_booth(1, InputSourceRef::Floor, 1))
            .is_ok()
    );
    assert!(
        model
            .register_booth(make_booth(2, InputSourceRef::LanguageChannel(1), 2))
            .is_ok()
    );
    assert!(
        model
            .register_booth(make_booth(3, InputSourceRef::LanguageChannel(2), 3))
            .is_ok()
    );
    assert!(
        model
            .register_booth(make_booth(4, InputSourceRef::LanguageChannel(3), 4))
            .is_ok()
    );

    for ch in 1..=4u8 {
        assert!(
            model
                .register_language(LanguageChannelSpec {
                    channel_index: ch,
                    iso_639_code: format!("l{}", ch),
                    display_label: format!("语种-{}", ch),
                    active_booth_id: Some(ch),
                })
                .is_ok()
        );
    }

    let ok_hops = model.validate_relay_dag(3);
    assert!(ok_hops.is_ok());
    if let Ok(hops) = ok_hops {
        assert_eq!(hops.get(&1).copied(), Some(0));
        assert_eq!(hops.get(&2).copied(), Some(1));
        assert_eq!(hops.get(&3).copied(), Some(2));
        assert_eq!(hops.get(&4).copied(), Some(3));
    }

    assert_eq!(
        model.validate_relay_dag(2),
        Err(InterpSessionError::RelayHopLimitExceeded {
            channel: 4,
            hops: 3,
            max_hops: 2,
        })
    );

    assert!(
        model
            .set_booth_listening_source(1, InputSourceRef::LanguageChannel(3))
            .is_ok()
    );
    let cycle_res = model.validate_relay_dag(4);
    assert!(matches!(
        cycle_res,
        Err(InterpSessionError::RelayCycleDetected(_))
    ));
}

#[test]
fn language_capacity_and_range_validation() {
    let model_res = create_base_session(4);
    assert!(model_res.is_ok());
    let Ok(mut model) = model_res else {
        return;
    };

    assert_eq!(
        model.register_language(LanguageChannelSpec {
            channel_index: 0,
            iso_639_code: "xx".to_string(),
            display_label: "越界零".to_string(),
            active_booth_id: None,
        }),
        Err(InterpSessionError::ChannelIndexOutOfRange(0))
    );

    assert_eq!(
        model.register_language(LanguageChannelSpec {
            channel_index: 33,
            iso_639_code: "yy".to_string(),
            display_label: "越界三十三".to_string(),
            active_booth_id: None,
        }),
        Err(InterpSessionError::ChannelIndexOutOfRange(33))
    );

    for ch in 1..=(MAX_LANGUAGE_CHANNELS as u8) {
        assert!(
            model
                .register_language(LanguageChannelSpec {
                    channel_index: ch,
                    iso_639_code: format!("c{}", ch),
                    display_label: format!("信道-{}", ch),
                    active_booth_id: None,
                })
                .is_ok()
        );
    }

    let full_hops = model.validate_relay_dag(2);
    assert!(full_hops.is_ok());
    if let Ok(hops) = full_hops {
        assert_eq!(hops.len(), MAX_LANGUAGE_CHANNELS);
    }

    assert_eq!(
        InterpSessionModel::new("无效会话", 0),
        Err(InterpSessionError::InvalidOpenMicLimit(0))
    );
    assert_eq!(
        InterpSessionModel::new("无效会话", 9),
        Err(InterpSessionError::InvalidOpenMicLimit(9))
    );
}

#[test]
fn fnv1a_64_roundtrip_and_tamper() {
    assert_eq!(INTERP_SESSION_SCHEMA_KEY, "interp_session_model_v1");
    assert_eq!(INTERP_SESSION_SCHEMA_VERSION, 1);
    assert_eq!(fnv1a_64(b"unbound-daw"), fnv1a_64(b"unbound-daw"));

    let model_res = create_base_session(2);
    assert!(model_res.is_ok());
    let Ok(mut model) = model_res else {
        return;
    };

    assert_eq!(model.request_floor(2), Ok(MicState::Live));
    assert!(model.recompute_checksum().is_ok());
    assert!(model.verify_checksum().is_ok());

    let exported_res = model.export_extra_field_json();
    assert!(exported_res.is_ok());
    let Ok(exported) = exported_res else {
        return;
    };

    let imported_res = InterpSessionModel::import_extra_field_json(&exported);
    assert!(imported_res.is_ok());
    if let Ok(imported) = imported_res {
        assert_eq!(imported, model);
    }

    let tampered = exported.replace("国际气候峰会全会", "国际气候峰会篡改");
    assert_ne!(tampered, exported);
    let tamper_res = InterpSessionModel::import_extra_field_json(&tampered);
    assert!(matches!(
        tamper_res,
        Err(InterpSessionError::ChecksumMismatch { .. })
    ));
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("interp_session_model");
    let entries_res = fs::read_dir(&dir);
    assert!(entries_res.is_ok());
    let Ok(entries) = entries_res else {
        return;
    };

    let line_comment = concat!("/", "/");
    let block_comment_open = concat!("/", "*");
    let block_comment_close = concat!("*", "/");
    let banned_tokens = [
        line_comment,
        block_comment_open,
        block_comment_close,
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("un", "wrap("),
        concat!("ex", "pect("),
        concat!("pan", "ic!("),
        concat!("to", "do!("),
        concat!("unimple", "mented!("),
        concat!("trans", "mute"),
    ];

    let mut checked = 0usize;
    for entry_res in entries {
        assert!(entry_res.is_ok());
        let Ok(entry) = entry_res else {
            return;
        };
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        let content_res = fs::read_to_string(&path);
        assert!(content_res.is_ok());
        let Ok(content) = content_res else {
            return;
        };
        for token in banned_tokens {
            assert!(
                !content.contains(token),
                "文件 {:?} 含禁用词条 {}",
                path,
                token
            );
        }
        let reserved_kw = concat!("g", "en");
        for line in content.lines() {
            for word in line.split(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
                assert_ne!(
                    word, reserved_kw,
                    "文件 {:?} 含禁用保留字 {}",
                    path, reserved_kw
                );
            }
        }
        checked += 1;
    }
    assert!(checked >= 6);
}
