use super::{
    BarBeatTick, ContinueAlignMode, MidiTransportMessage, MidiTransportStateMachine, SongEntry,
    StartResetPolicy, TimeSignature, TransportConfig, TransportSpecError, TransportState,
    align_tick_to_nearest_bar, align_tick_to_next_bar, align_tick_to_next_beat, daw_ppq,
    estimate_wait_pulses, midi_clock_ppqn, spec_metadata_summary, spp_to_ticks,
    tick_to_bar_beat_tick, ticks_per_clock_pulse, ticks_per_spp_unit, ticks_to_spp,
};

fn sample_song(song_number: u8, start_tick: u64, numerator: u8, denominator: u8) -> SongEntry {
    SongEntry {
        song_number,
        start_tick,
        length_ticks: 960 * 16,
        time_signature: TimeSignature {
            numerator,
            denominator,
        },
        default_bpm_milli: 120_000,
        label: format!("测试曲目{}", song_number),
    }
}

#[test]
fn ppq_and_clock_ratios_match_timebase_spec() {
    assert_eq!(daw_ppq(), 960);
    assert_eq!(midi_clock_ppqn(), 24);
    assert_eq!(ticks_per_clock_pulse(), 40);
    assert_eq!(ticks_per_spp_unit(), 240);
    assert_eq!(
        u64::from(midi_clock_ppqn()) * ticks_per_clock_pulse(),
        u64::from(daw_ppq())
    );
}

#[test]
fn encode_and_decode_realtime_and_system_common_messages() {
    let cases = [
        MidiTransportMessage::TimingClock,
        MidiTransportMessage::Start,
        MidiTransportMessage::Continue,
        MidiTransportMessage::Stop,
        MidiTransportMessage::ActiveSensing,
        MidiTransportMessage::SystemReset,
        MidiTransportMessage::SongSelect { song_number: 42 },
        MidiTransportMessage::SongPositionPointer { spp_14bit: 1_234 },
        MidiTransportMessage::SongPositionPointer { spp_14bit: 16_383 },
    ];
    for msg in cases {
        let encoded = msg.encode_bytes();
        assert!(encoded.is_ok());
        if let Ok(bytes) = encoded {
            assert_eq!(bytes[0], msg.status_byte());
            let decoded = MidiTransportMessage::decode_bytes(&bytes);
            assert_eq!(decoded, Ok(msg));
        }
    }
}

#[test]
fn decode_rejects_invalid_and_incomplete_messages() {
    assert!(matches!(
        MidiTransportMessage::decode_bytes(&[]),
        Err(TransportSpecError::IncompleteMessage { .. })
    ));
    assert!(matches!(
        MidiTransportMessage::decode_bytes(&[0xF3]),
        Err(TransportSpecError::IncompleteMessage {
            status: 0xF3,
            expected: 2,
            actual: 1
        })
    ));
    assert!(matches!(
        MidiTransportMessage::decode_bytes(&[0xF3, 0x80]),
        Err(TransportSpecError::InvalidDataByte {
            status: 0xF3,
            byte: 0x80
        })
    ));
    assert!(matches!(
        MidiTransportMessage::decode_bytes(&[0xF2, 0x00]),
        Err(TransportSpecError::IncompleteMessage {
            status: 0xF2,
            expected: 3,
            actual: 2
        })
    ));
    assert!(matches!(
        MidiTransportMessage::decode_bytes(&[0xF0]),
        Err(TransportSpecError::InvalidStatusByte { status: 0xF0 })
    ));
}

#[test]
fn spp_and_tick_round_trip() {
    assert_eq!(spp_to_ticks(0), Ok(0));
    assert_eq!(spp_to_ticks(16), Ok(3_840));
    assert_eq!(ticks_to_spp(3_840), Ok(16));
    assert!(matches!(
        spp_to_ticks(16_384),
        Err(TransportSpecError::InvalidSongPositionPointer { value: 16_384 })
    ));
}

#[test]
fn time_signature_and_bar_alignment_calculations() {
    let sig_4_4 = TimeSignature::new(4, 4);
    assert!(sig_4_4.is_ok());
    if let Ok(sig) = sig_4_4 {
        assert_eq!(sig.ticks_per_beat(), 960);
        assert_eq!(sig.ticks_per_bar(), 3_840);
        assert_eq!(sig.pulses_per_bar(), 96);
        assert_eq!(
            tick_to_bar_beat_tick(4_800, 0, sig),
            BarBeatTick {
                bar: 2,
                beat: 2,
                tick: 0
            }
        );
        assert_eq!(align_tick_to_next_bar(3_840, 0, sig), Ok(3_840));
        assert_eq!(align_tick_to_next_bar(1_000, 0, sig), Ok(3_840));
        assert_eq!(align_tick_to_next_beat(1_000, 0, sig), Ok(1_920));
        assert_eq!(align_tick_to_nearest_bar(1_000, 0, sig), Ok(0));
        assert_eq!(align_tick_to_nearest_bar(2_000, 0, sig), Ok(3_840));
        assert_eq!(estimate_wait_pulses(3_800, 3_840), 1);
        assert_eq!(estimate_wait_pulses(3_801, 3_840), 1);
        assert_eq!(estimate_wait_pulses(3_840, 3_840), 0);
    }

    let sig_3_4 = TimeSignature::new(3, 4);
    assert!(sig_3_4.is_ok());
    if let Ok(sig) = sig_3_4 {
        assert_eq!(sig.ticks_per_bar(), 2_880);
        assert_eq!(align_tick_to_next_bar(1_000, 0, sig), Ok(2_880));
    }

    assert!(matches!(
        TimeSignature::new(0, 4),
        Err(TransportSpecError::InvalidTimeSignature { .. })
    ));
    assert!(matches!(
        TimeSignature::new(4, 3),
        Err(TransportSpecError::InvalidTimeSignature { .. })
    ));
}

#[test]
fn start_stop_continue_next_bar_lifecycle() {
    let config = TransportConfig {
        continue_align_mode: ContinueAlignMode::NextBar,
        ..TransportConfig::default()
    };
    let machine = MidiTransportStateMachine::new(config);
    assert!(machine.is_ok());
    if let Ok(mut sm) = machine {
        assert_eq!(sm.register_song(sample_song(1, 3_840, 4, 4)), Ok(()));
        let sel = sm.handle_message(MidiTransportMessage::SongSelect { song_number: 1 });
        assert!(sel.is_ok());
        assert_eq!(sm.state(), TransportState::Armed);
        assert_eq!(sm.current_tick(), 3_840);
        assert!(sm.selected_history().contains(&1));

        let started = sm.handle_message(MidiTransportMessage::Start);
        assert!(started.is_ok());
        assert_eq!(sm.state(), TransportState::Playing);
        assert_eq!(sm.current_tick(), 3_840);

        let adv = sm.advance_clock_pulses(25);
        assert!(adv.is_ok());
        assert_eq!(sm.current_tick(), 4_840);

        let stopped = sm.handle_message(MidiTransportMessage::Stop);
        assert!(stopped.is_ok());
        assert_eq!(sm.state(), TransportState::Paused);
        assert_eq!(sm.current_tick(), 4_840);

        let cont = sm.handle_message(MidiTransportMessage::Continue);
        assert!(cont.is_ok());
        assert_eq!(sm.state(), TransportState::WaitingBarAlign);
        assert_eq!(sm.pending_align_tick(), Some(7_680));

        let wait_pulses = estimate_wait_pulses(4_840, 7_680);
        assert_eq!(wait_pulses, 71);

        let mid = sm.advance_clock_pulses(70);
        assert!(mid.is_ok());
        assert_eq!(sm.state(), TransportState::WaitingBarAlign);
        assert_eq!(sm.current_tick(), 7_640);

        let hit = sm.advance_clock_pulses(1);
        assert!(hit.is_ok());
        assert_eq!(sm.state(), TransportState::Playing);
        assert_eq!(sm.current_tick(), 7_680);
        assert_eq!(sm.pending_align_tick(), None);
        assert_eq!(sm.verify_invariants(), Ok(()));
    }
}

#[test]
fn continue_immediate_and_song_select_guard() {
    let config = TransportConfig {
        continue_align_mode: ContinueAlignMode::Immediate,
        require_stopped_for_song_select: true,
        start_reset_policy: StartResetPolicy::ResetToZero,
        ..TransportConfig::default()
    };
    let machine = MidiTransportStateMachine::new(config);
    assert!(machine.is_ok());
    if let Ok(mut sm) = machine {
        assert_eq!(sm.register_song(sample_song(2, 1_920, 4, 4)), Ok(()));
        assert!(sm.handle_message(MidiTransportMessage::Start).is_ok());
        assert!(matches!(
            sm.handle_message(MidiTransportMessage::SongSelect { song_number: 2 }),
            Err(TransportSpecError::SongSelectWhilePlaying { .. })
        ));
        assert!(sm.advance_clock_pulses(10).is_ok());
        assert!(sm.handle_message(MidiTransportMessage::Stop).is_ok());
        assert_eq!(sm.state(), TransportState::Paused);
        let cont = sm.handle_message(MidiTransportMessage::Continue);
        assert!(cont.is_ok());
        assert_eq!(sm.state(), TransportState::Playing);
        assert_eq!(sm.current_tick(), 400);

        assert!(sm.handle_message(MidiTransportMessage::Stop).is_ok());
        assert!(sm.handle_message(MidiTransportMessage::Stop).is_ok());
        assert_eq!(sm.state(), TransportState::Stopped);
        let sel = sm.handle_message(MidiTransportMessage::SongSelect { song_number: 2 });
        assert!(sel.is_ok());
        assert_eq!(sm.current_tick(), 1_920);
        let start_zero = sm.handle_message(MidiTransportMessage::Start);
        assert!(start_zero.is_ok());
        assert_eq!(sm.current_tick(), 0);
    }
}

#[test]
fn force_align_commit_and_system_reset() {
    let config = TransportConfig::default();
    let machine = MidiTransportStateMachine::new(config);
    assert!(machine.is_ok());
    if let Ok(mut sm) = machine {
        assert!(matches!(
            sm.force_align_commit(),
            Err(TransportSpecError::BarAlignNotPending)
        ));
        assert!(
            sm.handle_message(MidiTransportMessage::SongPositionPointer { spp_14bit: 2 })
                .is_ok()
        );
        assert_eq!(sm.current_tick(), 480);
        assert!(sm.handle_message(MidiTransportMessage::Continue).is_ok());
        assert_eq!(sm.state(), TransportState::WaitingBarAlign);
        let committed = sm.force_align_commit();
        assert!(committed.is_ok());
        assert_eq!(sm.state(), TransportState::Playing);
        assert_eq!(sm.current_tick(), 3_840);
        assert!(
            sm.handle_message(MidiTransportMessage::ActiveSensing)
                .is_ok()
        );
        assert_eq!(sm.active_sensing_count(), 1);
        assert!(sm.handle_message(MidiTransportMessage::SystemReset).is_ok());
        assert_eq!(sm.state(), TransportState::Stopped);
        assert_eq!(sm.current_tick(), 0);
        assert_eq!(sm.system_reset_count(), 1);
        assert!(!sm.audit_log().is_empty());
        sm.clear_audit_log();
        assert!(sm.audit_log().is_empty());
    }
}

#[test]
fn error_messages_are_chinese_and_metadata_present() {
    let err = TransportSpecError::SongNotFound { song_number: 7 };
    assert!(err.to_string().contains("未找到已注册的曲目编号"));
    let meta = spec_metadata_summary();
    assert_eq!(
        meta.get("wave").map(String::as_str),
        Some("MIDIGROOVE-W210")
    );
    assert_eq!(meta.get("daw_ppq").map(String::as_str), Some("960"));
}
