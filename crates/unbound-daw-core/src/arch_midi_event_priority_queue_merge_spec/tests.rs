use super::{
    ActiveNoteLedger, DiagnosticSeverity, EventPriorityClass, MergeConfig, MergeSpecError,
    MidiMessage, MidiSourceKind, MidiSourceStream, NoteKey, OrphanNoteOffPolicy, OutOfBoundsPolicy,
    RawMidiEvent, RetriggerNotePolicy, SameSampleNoteOnPolicy, compute_sequence_fingerprint,
    merge_midi_block, verify_merged_block_invariants,
};

fn build_stream(
    source_id: u32,
    name: &str,
    kind: MidiSourceKind,
    source_priority: u8,
    events: Vec<RawMidiEvent>,
) -> MidiSourceStream {
    MidiSourceStream {
        source_id,
        stream_name: name.to_string(),
        kind,
        source_priority,
        events,
    }
}

fn raw_event(sample_offset: u32, input_sequence: u64, message: MidiMessage) -> RawMidiEvent {
    RawMidiEvent {
        sample_offset,
        input_sequence,
        message,
    }
}

#[test]
fn test_same_sample_strict_priority_total_order() -> Result<(), String> {
    let mut ledger = ActiveNoteLedger::new();
    ledger.record_note_on(NoteKey::new(0, 60), 1, 0, 100);

    let streams = vec![
        build_stream(
            30,
            "琶音器插件",
            MidiSourceKind::MidiPluginOutput,
            2,
            vec![
                raw_event(
                    64,
                    0,
                    MidiMessage::NoteOn {
                        channel: 0,
                        note: 64,
                        velocity: 110,
                    },
                ),
                raw_event(
                    64,
                    1,
                    MidiMessage::ControlChange {
                        channel: 0,
                        controller: 74,
                        value: 90,
                    },
                ),
            ],
        ),
        build_stream(
            20,
            "主旋律音轨",
            MidiSourceKind::TrackPlayback,
            1,
            vec![
                raw_event(
                    64,
                    0,
                    MidiMessage::ProgramChange {
                        channel: 0,
                        program: 5,
                    },
                ),
                raw_event(
                    64,
                    1,
                    MidiMessage::BankSelectLsb {
                        channel: 0,
                        value: 2,
                    },
                ),
                raw_event(
                    64,
                    2,
                    MidiMessage::BankSelectMsb {
                        channel: 0,
                        value: 1,
                    },
                ),
                raw_event(
                    64,
                    3,
                    MidiMessage::PitchBend {
                        channel: 0,
                        value: 9000,
                    },
                ),
            ],
        ),
        build_stream(
            10,
            "主键盘控制器",
            MidiSourceKind::HardwareController,
            0,
            vec![
                raw_event(
                    64,
                    0,
                    MidiMessage::NoteOff {
                        channel: 0,
                        note: 60,
                        velocity: 0,
                    },
                ),
                raw_event(64, 1, MidiMessage::SystemReset),
            ],
        ),
    ];

    let config = MergeConfig::standard(256, 64);
    let mut cfg = config;
    cfg.orphan_note_off_policy = OrphanNoteOffPolicy::PassThrough;
    let result = merge_midi_block(&streams, &cfg, &mut ledger).map_err(|e| e.to_string())?;

    let observed_classes: Vec<EventPriorityClass> =
        result.events.iter().map(|e| e.priority_class).collect();
    assert_eq!(
        observed_classes,
        vec![
            EventPriorityClass::SystemReset,
            EventPriorityClass::NoteOff,
            EventPriorityClass::BankAndProgram,
            EventPriorityClass::BankAndProgram,
            EventPriorityClass::BankAndProgram,
            EventPriorityClass::ControlAndPitch,
            EventPriorityClass::ControlAndPitch,
            EventPriorityClass::NoteOn,
        ]
    );

    assert_eq!(result.events[0].message, MidiMessage::SystemReset);
    assert_eq!(
        result.events[1].message,
        MidiMessage::NoteOff {
            channel: 0,
            note: 60,
            velocity: 0,
        }
    );
    assert_eq!(
        result.events[2].message,
        MidiMessage::BankSelectMsb {
            channel: 0,
            value: 1,
        }
    );
    assert_eq!(
        result.events[3].message,
        MidiMessage::BankSelectLsb {
            channel: 0,
            value: 2,
        }
    );
    assert_eq!(
        result.events[4].message,
        MidiMessage::ProgramChange {
            channel: 0,
            program: 5,
        }
    );
    assert_eq!(
        result.events[5].message,
        MidiMessage::ControlChange {
            channel: 0,
            controller: 74,
            value: 90,
        }
    );
    assert_eq!(
        result.events[6].message,
        MidiMessage::PitchBend {
            channel: 0,
            value: 9000,
        }
    );
    assert_eq!(
        result.events[7].message,
        MidiMessage::NoteOn {
            channel: 0,
            note: 64,
            velocity: 110,
        }
    );
    Ok(())
}

#[test]
fn test_kway_merge_determinism_across_stream_permutations() -> Result<(), String> {
    let stream_a = build_stream(
        1,
        "硬件键盘",
        MidiSourceKind::HardwareController,
        0,
        vec![
            raw_event(
                48,
                0,
                MidiMessage::NoteOn {
                    channel: 1,
                    note: 60,
                    velocity: 95,
                },
            ),
            raw_event(
                12,
                1,
                MidiMessage::ControlChange {
                    channel: 1,
                    controller: 1,
                    value: 64,
                },
            ),
        ],
    );
    let stream_b = build_stream(
        2,
        "轨回放",
        MidiSourceKind::TrackPlayback,
        1,
        vec![
            raw_event(
                12,
                0,
                MidiMessage::NoteOn {
                    channel: 1,
                    note: 62,
                    velocity: 80,
                },
            ),
            raw_event(
                48,
                1,
                MidiMessage::NoteOff {
                    channel: 1,
                    note: 62,
                    velocity: 0,
                },
            ),
        ],
    );
    let stream_c = build_stream(
        3,
        "和弦插件",
        MidiSourceKind::MidiPluginOutput,
        2,
        vec![
            raw_event(
                48,
                0,
                MidiMessage::NoteOn {
                    channel: 1,
                    note: 67,
                    velocity: 88,
                },
            ),
            raw_event(
                96,
                1,
                MidiMessage::NoteOff {
                    channel: 1,
                    note: 60,
                    velocity: 0,
                },
            ),
        ],
    );

    let config = MergeConfig::standard(128, 32);
    let mut ledger_1 = ActiveNoteLedger::new();
    let res_1 = merge_midi_block(
        &[stream_a.clone(), stream_b.clone(), stream_c.clone()],
        &config,
        &mut ledger_1,
    )
    .map_err(|e| e.to_string())?;

    let mut ledger_2 = ActiveNoteLedger::new();
    let res_2 = merge_midi_block(&[stream_c, stream_a, stream_b], &config, &mut ledger_2)
        .map_err(|e| e.to_string())?;

    assert_eq!(res_1.events, res_2.events);
    assert_eq!(
        res_1.audit.deterministic_fingerprint,
        res_2.audit.deterministic_fingerprint
    );
    assert_eq!(
        res_1.audit.deterministic_fingerprint,
        compute_sequence_fingerprint(&res_1.events)
    );
    Ok(())
}

#[test]
fn test_zero_velocity_note_on_normalizes_to_note_off_before_new_note_on() -> Result<(), String> {
    let mut ledger = ActiveNoteLedger::new();
    ledger.record_note_on(NoteKey::new(2, 69), 1, 0, 100);

    let streams = vec![build_stream(
        1,
        "硬件控制器",
        MidiSourceKind::HardwareController,
        0,
        vec![
            raw_event(
                32,
                0,
                MidiMessage::NoteOn {
                    channel: 2,
                    note: 69,
                    velocity: 120,
                },
            ),
            raw_event(
                32,
                1,
                MidiMessage::NoteOn {
                    channel: 2,
                    note: 69,
                    velocity: 0,
                },
            ),
        ],
    )];

    let config = MergeConfig::standard(128, 32);
    let result = merge_midi_block(&streams, &config, &mut ledger).map_err(|e| e.to_string())?;

    assert_eq!(result.audit.normalized_zero_vel_note_ons, 1);
    assert_eq!(result.events.len(), 2);
    assert_eq!(
        result.events[0].message,
        MidiMessage::NoteOff {
            channel: 2,
            note: 69,
            velocity: 0,
        }
    );
    assert_eq!(
        result.events[1].message,
        MidiMessage::NoteOn {
            channel: 2,
            note: 69,
            velocity: 120,
        }
    );
    assert!(ledger.is_active(NoteKey::new(2, 69)));
    Ok(())
}

#[test]
fn test_same_sample_duplicate_note_on_and_note_off_deduplication() -> Result<(), String> {
    let mut ledger = ActiveNoteLedger::new();
    ledger.record_note_on(NoteKey::new(0, 55), 1, 0, 90);

    let streams = vec![
        build_stream(
            1,
            "键盘输入",
            MidiSourceKind::HardwareController,
            0,
            vec![
                raw_event(
                    16,
                    0,
                    MidiMessage::NoteOff {
                        channel: 0,
                        note: 55,
                        velocity: 0,
                    },
                ),
                raw_event(
                    16,
                    1,
                    MidiMessage::NoteOn {
                        channel: 0,
                        note: 60,
                        velocity: 70,
                    },
                ),
            ],
        ),
        build_stream(
            2,
            "音轨回放",
            MidiSourceKind::TrackPlayback,
            1,
            vec![
                raw_event(
                    16,
                    0,
                    MidiMessage::NoteOff {
                        channel: 0,
                        note: 55,
                        velocity: 64,
                    },
                ),
                raw_event(
                    16,
                    1,
                    MidiMessage::NoteOn {
                        channel: 0,
                        note: 60,
                        velocity: 118,
                    },
                ),
            ],
        ),
    ];

    let mut config = MergeConfig::standard(128, 32);
    config.same_sample_note_on_policy = SameSampleNoteOnPolicy::KeepHighestVelocity;
    let result = merge_midi_block(&streams, &config, &mut ledger).map_err(|e| e.to_string())?;

    assert_eq!(result.audit.same_sample_note_off_deduped, 1);
    assert_eq!(result.audit.same_sample_note_on_deduped, 1);
    assert_eq!(result.events.len(), 2);
    assert_eq!(
        result.events[0].message,
        MidiMessage::NoteOff {
            channel: 0,
            note: 55,
            velocity: 0,
        }
    );
    assert_eq!(
        result.events[1].message,
        MidiMessage::NoteOn {
            channel: 0,
            note: 60,
            velocity: 118,
        }
    );
    Ok(())
}

#[test]
fn test_retrigger_stuck_note_guard_injects_synthetic_note_off() -> Result<(), String> {
    let mut ledger = ActiveNoteLedger::new();
    let streams = vec![build_stream(
        1,
        "主键盘",
        MidiSourceKind::HardwareController,
        0,
        vec![
            raw_event(
                10,
                0,
                MidiMessage::NoteOn {
                    channel: 0,
                    note: 72,
                    velocity: 90,
                },
            ),
            raw_event(
                40,
                1,
                MidiMessage::NoteOn {
                    channel: 0,
                    note: 72,
                    velocity: 105,
                },
            ),
        ],
    )];

    let config = MergeConfig::standard(128, 32);
    let result = merge_midi_block(&streams, &config, &mut ledger).map_err(|e| e.to_string())?;

    assert_eq!(result.audit.synthetic_note_offs_injected, 1);
    assert_eq!(result.events.len(), 3);
    assert_eq!(result.events[0].sample_offset, 10);
    assert_eq!(result.events[1].sample_offset, 40);
    assert!(result.events[1].synthetic);
    assert_eq!(
        result.events[1].message,
        MidiMessage::NoteOff {
            channel: 0,
            note: 72,
            velocity: 0,
        }
    );
    assert_eq!(result.events[2].sample_offset, 40);
    assert!(!result.events[2].synthetic);
    assert_eq!(
        result.events[2].message,
        MidiMessage::NoteOn {
            channel: 0,
            note: 72,
            velocity: 105,
        }
    );
    Ok(())
}

#[test]
fn test_retrigger_suppress_and_nested_refcount_policies() -> Result<(), String> {
    let streams = vec![build_stream(
        1,
        "音轨回放",
        MidiSourceKind::TrackPlayback,
        0,
        vec![
            raw_event(
                5,
                0,
                MidiMessage::NoteOn {
                    channel: 3,
                    note: 64,
                    velocity: 80,
                },
            ),
            raw_event(
                20,
                1,
                MidiMessage::NoteOn {
                    channel: 3,
                    note: 64,
                    velocity: 100,
                },
            ),
            raw_event(
                50,
                2,
                MidiMessage::NoteOff {
                    channel: 3,
                    note: 64,
                    velocity: 0,
                },
            ),
        ],
    )];

    let mut suppress_cfg = MergeConfig::standard(128, 32);
    suppress_cfg.retrigger_note_policy = RetriggerNotePolicy::SuppressDuplicate;
    let mut ledger_suppress = ActiveNoteLedger::new();
    let res_suppress = merge_midi_block(&streams, &suppress_cfg, &mut ledger_suppress)
        .map_err(|e| e.to_string())?;
    assert_eq!(res_suppress.audit.duplicate_retrigger_suppressed, 1);
    assert_eq!(res_suppress.events.len(), 2);
    assert!(!ledger_suppress.is_active(NoteKey::new(3, 64)));

    let mut nested_cfg = MergeConfig::standard(128, 32);
    nested_cfg.retrigger_note_policy = RetriggerNotePolicy::AllowNestedRefCount;
    let mut ledger_nested = ActiveNoteLedger::new();
    let res_nested =
        merge_midi_block(&streams, &nested_cfg, &mut ledger_nested).map_err(|e| e.to_string())?;
    assert_eq!(res_nested.events.len(), 3);
    assert!(ledger_nested.is_active(NoteKey::new(3, 64)));

    let stale_before = ledger_nested.detect_stale_notes(1);
    assert!(stale_before.is_empty());
    ledger_nested.advance_block_age();
    let stale_after = ledger_nested.detect_stale_notes(1);
    assert_eq!(stale_after.len(), 1);
    let panic_events = ledger_nested.build_panic_release_events(0);
    assert_eq!(panic_events.len(), 1);
    assert!(panic_events[0].synthetic);
    Ok(())
}

#[test]
fn test_orphan_note_off_drop_and_audit() -> Result<(), String> {
    let mut ledger = ActiveNoteLedger::new();
    let streams = vec![build_stream(
        5,
        "MIDI插件",
        MidiSourceKind::MidiPluginOutput,
        0,
        vec![raw_event(
            24,
            0,
            MidiMessage::NoteOff {
                channel: 4,
                note: 48,
                velocity: 0,
            },
        )],
    )];

    let config = MergeConfig::standard(128, 32);
    let result = merge_midi_block(&streams, &config, &mut ledger).map_err(|e| e.to_string())?;

    assert_eq!(result.audit.orphan_note_offs_dropped, 1);
    assert!(result.events.is_empty());
    assert_eq!(result.audit.diagnostics.len(), 1);
    assert!(
        result.audit.diagnostics[0]
            .message_zh
            .contains("孤立音符释放")
    );
    Ok(())
}

#[test]
fn test_overflow_truncation_protects_critical_note_off_and_reset() -> Result<(), String> {
    let mut ledger = ActiveNoteLedger::new();
    ledger.record_note_on(NoteKey::new(0, 60), 1, 0, 100);

    let streams = vec![build_stream(
        1,
        "高密度控制流",
        MidiSourceKind::HardwareController,
        0,
        vec![
            raw_event(
                4,
                0,
                MidiMessage::ControlChange {
                    channel: 0,
                    controller: 1,
                    value: 10,
                },
            ),
            raw_event(
                8,
                1,
                MidiMessage::ControlChange {
                    channel: 0,
                    controller: 1,
                    value: 20,
                },
            ),
            raw_event(
                12,
                2,
                MidiMessage::NoteOn {
                    channel: 0,
                    note: 64,
                    velocity: 100,
                },
            ),
            raw_event(
                16,
                3,
                MidiMessage::NoteOff {
                    channel: 0,
                    note: 60,
                    velocity: 0,
                },
            ),
            raw_event(
                20,
                4,
                MidiMessage::NoteOn {
                    channel: 0,
                    note: 67,
                    velocity: 100,
                },
            ),
            raw_event(24, 5, MidiMessage::SystemReset),
        ],
    )];

    let config = MergeConfig::standard(128, 3);
    let result = merge_midi_block(&streams, &config, &mut ledger).map_err(|e| e.to_string())?;

    assert!(result.audit.overflow_audit.overflow_triggered);
    assert_eq!(result.audit.overflow_audit.candidate_count, 6);
    assert_eq!(result.audit.overflow_audit.emitted_count, 3);
    assert_eq!(result.audit.overflow_audit.truncated_count, 3);
    assert!(result.audit.overflow_audit.critical_slot_protection_engaged);
    assert!(!result.audit.overflow_audit.critical_event_dropped);

    let has_note_off = result
        .events
        .iter()
        .any(|e| matches!(e.message, MidiMessage::NoteOff { note: 60, .. }));
    let has_reset = result
        .events
        .iter()
        .any(|e| matches!(e.message, MidiMessage::SystemReset));
    assert!(has_note_off);
    assert!(has_reset);
    assert_eq!(
        result
            .audit
            .overflow_audit
            .truncated_by_priority
            .get(&EventPriorityClass::NoteOn)
            .copied(),
        Some(2)
    );
    assert_eq!(
        result
            .audit
            .overflow_audit
            .truncated_by_source
            .get(&1)
            .copied(),
        Some(3)
    );
    Ok(())
}

#[test]
fn test_overflow_critical_event_dropped_emits_critical_diagnostic() -> Result<(), String> {
    let mut ledger = ActiveNoteLedger::new();
    ledger.record_note_on(NoteKey::new(0, 60), 1, 0, 100);
    ledger.record_note_on(NoteKey::new(0, 62), 1, 0, 100);

    let streams = vec![build_stream(
        1,
        "紧急事件流",
        MidiSourceKind::HardwareController,
        0,
        vec![
            raw_event(
                10,
                0,
                MidiMessage::NoteOff {
                    channel: 0,
                    note: 60,
                    velocity: 0,
                },
            ),
            raw_event(
                20,
                1,
                MidiMessage::NoteOff {
                    channel: 0,
                    note: 62,
                    velocity: 0,
                },
            ),
            raw_event(30, 2, MidiMessage::SystemReset),
        ],
    )];

    let config = MergeConfig::standard(128, 2);
    let result = merge_midi_block(&streams, &config, &mut ledger).map_err(|e| e.to_string())?;

    assert!(result.audit.overflow_audit.overflow_triggered);
    assert!(result.audit.overflow_audit.critical_event_dropped);
    assert!(
        result
            .audit
            .diagnostics
            .iter()
            .any(|d| d.severity == DiagnosticSeverity::Critical
                && d.message_zh.contains("关键事件丢失=是"))
    );
    Ok(())
}

#[test]
fn test_out_of_bounds_policies_and_error_messages_in_zh() {
    let streams = vec![build_stream(
        9,
        "越界流",
        MidiSourceKind::TrackPlayback,
        0,
        vec![raw_event(
            512,
            0,
            MidiMessage::NoteOn {
                channel: 0,
                note: 60,
                velocity: 100,
            },
        )],
    )];

    let mut reject_cfg = MergeConfig::standard(256, 32);
    reject_cfg.out_of_bounds_policy = OutOfBoundsPolicy::Reject;
    let mut ledger_reject = ActiveNoteLedger::new();
    let reject_err = merge_midi_block(&streams, &reject_cfg, &mut ledger_reject);
    assert_eq!(
        reject_err,
        Err(MergeSpecError::SampleOffsetOutOfBounds {
            source_id: 9,
            sample_offset: 512,
            block_frames: 256,
        })
    );
    if let Err(err) = reject_err {
        assert!(err.to_string().contains("采样偏移超出音频块范围"));
    }

    let mut clamp_cfg = MergeConfig::standard(256, 32);
    clamp_cfg.out_of_bounds_policy = OutOfBoundsPolicy::ClampToBlockEnd;
    let mut ledger_clamp = ActiveNoteLedger::new();
    let clamp_res = merge_midi_block(&streams, &clamp_cfg, &mut ledger_clamp);
    assert!(clamp_res.is_ok());
    if let Ok(res) = clamp_res {
        assert_eq!(res.audit.out_of_bounds_clamped, 1);
        assert_eq!(res.events[0].sample_offset, 255);
    }

    let mut drop_cfg = MergeConfig::standard(256, 32);
    drop_cfg.out_of_bounds_policy = OutOfBoundsPolicy::DropAndAudit;
    let mut ledger_drop = ActiveNoteLedger::new();
    let drop_res = merge_midi_block(&streams, &drop_cfg, &mut ledger_drop);
    assert!(drop_res.is_ok());
    if let Ok(res) = drop_res {
        assert_eq!(res.audit.out_of_bounds_dropped, 1);
        assert!(res.events.is_empty());
    }
}

#[test]
fn test_validation_errors_and_invariant_checker() {
    let mut ledger = ActiveNoteLedger::new();
    let bad_block = MergeConfig::standard(0, 16);
    assert_eq!(
        merge_midi_block(&[], &bad_block, &mut ledger),
        Err(MergeSpecError::InvalidBlockFrames)
    );

    let bad_cap = MergeConfig::standard(64, 0);
    assert_eq!(
        merge_midi_block(&[], &bad_cap, &mut ledger),
        Err(MergeSpecError::InvalidMaxOutputEvents)
    );

    let dup_streams = vec![
        build_stream(7, "流A", MidiSourceKind::HardwareController, 0, vec![]),
        build_stream(7, "流B", MidiSourceKind::TrackPlayback, 1, vec![]),
    ];
    let ok_cfg = MergeConfig::standard(64, 16);
    assert_eq!(
        merge_midi_block(&dup_streams, &ok_cfg, &mut ledger),
        Err(MergeSpecError::DuplicateSourceId { source_id: 7 })
    );

    let invalid_note_stream = vec![build_stream(
        1,
        "越界音高流",
        MidiSourceKind::HardwareController,
        0,
        vec![raw_event(
            0,
            0,
            MidiMessage::NoteOn {
                channel: 0,
                note: 128,
                velocity: 100,
            },
        )],
    )];
    let invalid_res = merge_midi_block(&invalid_note_stream, &ok_cfg, &mut ledger);
    assert_eq!(
        invalid_res,
        Err(MergeSpecError::InvalidMessageData {
            field: "音高",
            value: 128,
            max_allowed: 127,
        })
    );

    let valid_stream = vec![build_stream(
        1,
        "正常流",
        MidiSourceKind::HardwareController,
        0,
        vec![
            raw_event(
                2,
                0,
                MidiMessage::ControlChange {
                    channel: 0,
                    controller: 0,
                    value: 3,
                },
            ),
            raw_event(
                2,
                1,
                MidiMessage::ControlChange {
                    channel: 0,
                    controller: 32,
                    value: 4,
                },
            ),
            raw_event(
                2,
                2,
                MidiMessage::ControlChange {
                    channel: 0,
                    controller: 123,
                    value: 0,
                },
            ),
        ],
    )];
    let ok_res = merge_midi_block(&valid_stream, &ok_cfg, &mut ledger);
    assert!(ok_res.is_ok());
    if let Ok(mut res) = ok_res {
        assert_eq!(
            res.events[0].message,
            MidiMessage::AllNotesOff { channel: 0 }
        );
        assert_eq!(
            res.events[1].message,
            MidiMessage::BankSelectMsb {
                channel: 0,
                value: 3
            }
        );
        assert_eq!(
            res.events[2].message,
            MidiMessage::BankSelectLsb {
                channel: 0,
                value: 4
            }
        );
        res.audit.deterministic_fingerprint ^= 1;
        let check = verify_merged_block_invariants(&res, &ok_cfg);
        assert!(matches!(
            check,
            Err(MergeSpecError::InvariantViolation { .. })
        ));
    }
}
