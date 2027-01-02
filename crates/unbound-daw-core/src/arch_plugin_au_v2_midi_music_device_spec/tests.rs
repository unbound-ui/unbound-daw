use super::{
    AuV2MidiError, AuV2MidiKind, AuV2MusicDeviceQueue, AuV2NoteKey, AuV2QueueConfig,
    parse_raw_midi_message, split_sysex_payload, validate_complete_sysex,
};

#[test]
fn config_validation_rejects_invalid_values() {
    let mut cfg = AuV2QueueConfig::default();
    cfg.block_frames = 0;
    assert!(matches!(
        AuV2MusicDeviceQueue::new(cfg),
        Err(AuV2MidiError::InvalidConfig(_))
    ));

    let mut cfg2 = AuV2QueueConfig::default();
    cfg2.max_events_per_offset = cfg2.max_events_per_block + 1;
    assert!(matches!(
        AuV2MusicDeviceQueue::new(cfg2),
        Err(AuV2MidiError::InvalidConfig(_))
    ));

    let mut cfg3 = AuV2QueueConfig::default();
    cfg3.max_sysex_chunk_bytes = cfg3.max_sysex_bytes + 1;
    assert!(matches!(
        AuV2MusicDeviceQueue::new(cfg3),
        Err(AuV2MidiError::InvalidConfig(_))
    ));
}

#[test]
fn enqueue_validates_offset_channel_and_data_bytes() {
    let mut q = match AuV2MusicDeviceQueue::new(AuV2QueueConfig {
        block_frames: 128,
        ..AuV2QueueConfig::default()
    }) {
        Ok(q) => q,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    assert!(matches!(
        q.enqueue(
            128,
            0,
            AuV2MidiKind::NoteOn {
                note: 60,
                velocity: 100
            }
        ),
        Err(AuV2MidiError::OffsetOutOfRange { .. })
    ));
    assert!(matches!(
        q.enqueue(
            0,
            16,
            AuV2MidiKind::NoteOn {
                note: 60,
                velocity: 100
            }
        ),
        Err(AuV2MidiError::ChannelOutOfRange { channel: 16 })
    ));
    assert!(matches!(
        q.enqueue(
            0,
            0,
            AuV2MidiKind::NoteOn {
                note: 128,
                velocity: 100
            }
        ),
        Err(AuV2MidiError::DataByteOutOfRange { .. })
    ));
    assert!(matches!(
        q.enqueue(0, 0, AuV2MidiKind::PitchBend { value: 16_384 }),
        Err(AuV2MidiError::PitchBendOutOfRange { value: 16_384 })
    ));
}

#[test]
fn drain_orders_by_sample_offset_and_priority() {
    let mut q = match AuV2MusicDeviceQueue::new(AuV2QueueConfig::default()) {
        Ok(q) => q,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(
        q.enqueue(
            64,
            0,
            AuV2MidiKind::NoteOn {
                note: 60,
                velocity: 90
            }
        )
        .is_ok()
    );
    assert!(
        q.enqueue(
            16,
            0,
            AuV2MidiKind::NoteOn {
                note: 64,
                velocity: 100
            }
        )
        .is_ok()
    );
    assert!(
        q.enqueue(
            16,
            0,
            AuV2MidiKind::ControlChange {
                controller: 7,
                value: 110
            }
        )
        .is_ok()
    );
    assert!(
        q.enqueue(16, 0, AuV2MidiKind::ProgramChange { program: 5 })
            .is_ok()
    );

    let (dispatches, sysex, summary) = match q.drain_ordered() {
        Ok(res) => res,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(sysex.is_empty());
    assert_eq!(dispatches.len(), 2);
    assert_eq!(dispatches[0].sample_offset, 16);
    assert_eq!(dispatches[1].sample_offset, 64);
    assert!(matches!(
        dispatches[0].events[0].kind,
        AuV2MidiKind::ProgramChange { program: 5 }
    ));
    assert!(matches!(
        dispatches[0].events[1].kind,
        AuV2MidiKind::ControlChange {
            controller: 7,
            value: 110
        }
    ));
    assert!(matches!(
        dispatches[0].events[2].kind,
        AuV2MidiKind::NoteOn {
            note: 64,
            velocity: 100
        }
    ));
    assert_eq!(summary.total_events, 4);
    assert_eq!(summary.note_on_count, 2);
    assert_eq!(summary.active_voices_remaining, 2);
    assert_eq!(q.pending_event_count(), 0);
}

#[test]
fn note_velocity_zero_and_all_notes_off_lifecycle() {
    let mut q = match AuV2MusicDeviceQueue::new(AuV2QueueConfig::default()) {
        Ok(q) => q,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(
        q.enqueue(
            0,
            1,
            AuV2MidiKind::NoteOn {
                note: 60,
                velocity: 100
            }
        )
        .is_ok()
    );
    assert!(
        q.enqueue(
            10,
            1,
            AuV2MidiKind::NoteOn {
                note: 60,
                velocity: 0
            }
        )
        .is_ok()
    );
    assert!(
        q.enqueue(
            20,
            2,
            AuV2MidiKind::NoteOn {
                note: 62,
                velocity: 80
            }
        )
        .is_ok()
    );
    assert!(
        q.enqueue(
            25,
            2,
            AuV2MidiKind::NoteOn {
                note: 65,
                velocity: 85
            }
        )
        .is_ok()
    );
    assert!(q.enqueue(30, 2, AuV2MidiKind::AllNotesOff).is_ok());

    let (_, _, summary) = match q.drain_ordered() {
        Ok(res) => res,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(summary.note_on_count, 3);
    assert_eq!(summary.note_off_count, 1);
    assert_eq!(summary.active_voices_remaining, 0);
    assert_eq!(summary.active_voice_peak, 2);
    assert!(q.active_channels().is_empty());
}

#[test]
fn note_retrigger_disabled_and_voice_limit() {
    let mut q = match AuV2MusicDeviceQueue::new(AuV2QueueConfig {
        max_active_voices: 1,
        allow_note_retrigger: false,
        ..AuV2QueueConfig::default()
    }) {
        Ok(q) => q,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(
        q.enqueue(
            0,
            0,
            AuV2MidiKind::NoteOn {
                note: 60,
                velocity: 100
            }
        )
        .is_ok()
    );
    assert!(
        q.enqueue(
            5,
            0,
            AuV2MidiKind::NoteOn {
                note: 60,
                velocity: 110
            }
        )
        .is_ok()
    );
    assert!(matches!(
        q.drain_ordered(),
        Err(AuV2MidiError::DuplicateActiveNote {
            channel: 0,
            note: 60
        })
    ));

    let mut q2 = match AuV2MusicDeviceQueue::new(AuV2QueueConfig {
        max_active_voices: 1,
        allow_note_retrigger: true,
        ..AuV2QueueConfig::default()
    }) {
        Ok(q) => q,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(
        q2.enqueue(
            0,
            0,
            AuV2MidiKind::NoteOn {
                note: 60,
                velocity: 100
            }
        )
        .is_ok()
    );
    assert!(
        q2.enqueue(
            10,
            0,
            AuV2MidiKind::NoteOn {
                note: 64,
                velocity: 90
            }
        )
        .is_ok()
    );
    assert!(matches!(
        q2.drain_ordered(),
        Err(AuV2MidiError::ActiveVoiceLimitExceeded { max_voices: 1 })
    ));
}

#[test]
fn note_off_inactive_errors_and_active_map_updates() {
    let mut q = match AuV2MusicDeviceQueue::new(AuV2QueueConfig::default()) {
        Ok(q) => q,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(
        q.enqueue(
            0,
            3,
            AuV2MidiKind::NoteOff {
                note: 50,
                velocity: 0
            }
        )
        .is_ok()
    );
    assert!(matches!(
        q.drain_ordered(),
        Err(AuV2MidiError::NoteNotActive {
            channel: 3,
            note: 50
        })
    ));

    assert!(
        q.enqueue(
            0,
            3,
            AuV2MidiKind::NoteOn {
                note: 50,
                velocity: 88
            }
        )
        .is_ok()
    );
    assert!(q.drain_ordered().is_ok());
    assert!(q.active_notes().contains_key(&AuV2NoteKey {
        channel: 3,
        note: 50
    }));
}

#[test]
fn sysex_fragmentation_and_reassembly() {
    let mut q = match AuV2MusicDeviceQueue::new(AuV2QueueConfig {
        max_sysex_bytes: 32,
        max_sysex_chunk_bytes: 4,
        ..AuV2QueueConfig::default()
    }) {
        Ok(q) => q,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let msg = [0xF0, 0x7E, 0x01, 0x06, 0x01, 0x02, 0x03, 0x04, 0xF7];
    let seqs = match q.enqueue_sysex_message(24, 0, 77, &msg) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(seqs.len(), 3);

    let (_, frames, summary) = match q.drain_ordered() {
        Ok(res) => res,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].session_id, 77);
    assert_eq!(frames[0].sample_offset, 24);
    assert_eq!(frames[0].bytes, msg);
    assert_eq!(summary.sysex_chunk_count, 3);
    assert_eq!(summary.sysex_completed_count, 1);
    assert!(q.finalize_sysex_check().is_ok());
}

#[test]
fn sysex_error_cases() {
    assert!(matches!(
        validate_complete_sysex(&[0xF0], 16),
        Err(AuV2MidiError::InvalidSysExFrame(_))
    ));
    assert!(matches!(
        validate_complete_sysex(&[0xF0, 0x81, 0xF7], 16),
        Err(AuV2MidiError::InvalidSysExFrame(_))
    ));
    assert!(matches!(
        split_sysex_payload(&[0xF0, 0xF7], 0),
        Err(AuV2MidiError::InvalidConfig(_))
    ));

    let mut q = match AuV2MusicDeviceQueue::new(AuV2QueueConfig::default()) {
        Ok(q) => q,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(
        q.enqueue(
            0,
            0,
            AuV2MidiKind::SysExChunk {
                session_id: 9,
                seq: 1,
                payload: vec![0x01, 0xF7],
                is_last: true,
            }
        )
        .is_ok()
    );
    assert!(matches!(
        q.drain_ordered(),
        Err(AuV2MidiError::SysExUnexpectedContinuation { session_id: 9 })
    ));

    assert!(
        q.enqueue(
            0,
            0,
            AuV2MidiKind::SysExChunk {
                session_id: 10,
                seq: 0,
                payload: vec![0xF0, 0x7E],
                is_last: false,
            }
        )
        .is_ok()
    );
    assert!(q.drain_ordered().is_ok());
    assert!(matches!(
        q.finalize_sysex_check(),
        Err(AuV2MidiError::SysExIncomplete { session_id: 10 })
    ));
}

#[test]
fn parse_raw_and_music_device_args_roundtrip() {
    let (ch, kind) = match parse_raw_midi_message(0xE2, 0x00, 0x40) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(ch, 2);
    assert_eq!(kind, AuV2MidiKind::PitchBend { value: 8192 });

    let mut q = match AuV2MusicDeviceQueue::new(AuV2QueueConfig::default()) {
        Ok(q) => q,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(q.enqueue(42, ch, kind).is_ok());
    let sliced = match q.drain_slice(0, 64) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(sliced.len(), 1);
    let args = match sliced[0].to_music_device_args() {
        Ok(a) => a,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(args, (0xE2, 0x00, 0x40, 42));
}

#[test]
fn capacity_invariants_and_reset() {
    let mut q = match AuV2MusicDeviceQueue::new(AuV2QueueConfig {
        max_events_per_block: 2,
        max_events_per_offset: 2,
        ..AuV2QueueConfig::default()
    }) {
        Ok(q) => q,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(
        q.enqueue(
            0,
            0,
            AuV2MidiKind::NoteOn {
                note: 60,
                velocity: 100
            }
        )
        .is_ok()
    );
    assert!(
        q.enqueue(
            0,
            0,
            AuV2MidiKind::NoteOn {
                note: 62,
                velocity: 100
            }
        )
        .is_ok()
    );
    assert!(matches!(
        q.enqueue(
            0,
            0,
            AuV2MidiKind::NoteOn {
                note: 64,
                velocity: 100
            }
        ),
        Err(AuV2MidiError::QueueCapacityExceeded { max_events: 2 })
    ));
    assert!(q.validate_block_invariants().is_ok());
    let m = q.metrics();
    assert_eq!(m.pending_events, 2);
    assert_eq!(m.total_enqueued, 2);
    q.reset_block();
    assert_eq!(q.pending_event_count(), 0);
    q.reset_all();
    assert_eq!(q.metrics().total_enqueued, 0);
}
