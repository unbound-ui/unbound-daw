use super::{
    NoteKey, NotePhase, PedalPolicy, ReleaseReason, SostenutoAction, SostenutoEngine,
    SostenutoError, SostenutoEvent, evaluate_pedal_transition, is_sostenuto_controller,
    sostenuto_cc_number,
};

#[test]
fn latch_held_notes_exempt_new_notes_and_release_on_pedal_up() {
    let mut engine = SostenutoEngine::with_default_policy();
    let events = vec![
        SostenutoEvent::NoteOn {
            tick: 0,
            channel: 0,
            pitch: 60,
            velocity: 96,
        },
        SostenutoEvent::NoteOn {
            tick: 10,
            channel: 0,
            pitch: 64,
            velocity: 92,
        },
        SostenutoEvent::ControlChange {
            tick: 20,
            channel: 0,
            controller: sostenuto_cc_number(),
            value: 127,
        },
        SostenutoEvent::NoteOn {
            tick: 30,
            channel: 0,
            pitch: 67,
            velocity: 100,
        },
        SostenutoEvent::NoteOff {
            tick: 40,
            channel: 0,
            pitch: 60,
        },
        SostenutoEvent::NoteOff {
            tick: 50,
            channel: 0,
            pitch: 67,
        },
    ];

    let actions = engine.apply_batch(&events).ok();
    assert!(actions.is_some());
    let actions = actions.unwrap_or_default();

    assert!(actions.contains(&SostenutoAction::NoteLatched {
        tick: 20,
        key: NoteKey {
            channel: 0,
            pitch: 60,
        },
    }));
    assert!(actions.contains(&SostenutoAction::NoteLatched {
        tick: 20,
        key: NoteKey {
            channel: 0,
            pitch: 64,
        },
    }));
    assert!(actions.contains(&SostenutoAction::PedalEngaged {
        tick: 20,
        channel: 0,
        latched_count: 2,
    }));
    assert!(actions.contains(&SostenutoAction::StartVoice {
        tick: 30,
        key: NoteKey {
            channel: 0,
            pitch: 67,
        },
        velocity: 100,
        exempt_from_latch: true,
    }));
    assert!(actions.contains(&SostenutoAction::NoteDeferredByLatch {
        tick: 40,
        key: NoteKey {
            channel: 0,
            pitch: 60,
        },
    }));
    assert!(actions.contains(&SostenutoAction::ReleaseVoice {
        tick: 50,
        key: NoteKey {
            channel: 0,
            pitch: 67,
        },
        reason: ReleaseReason::KeyUpUnlatched,
    }));

    assert_eq!(engine.is_note_sounding(0, 60), Ok(true));
    assert_eq!(engine.is_note_latched(0, 60), Ok(true));
    assert_eq!(engine.is_note_sounding(0, 64), Ok(true));
    assert_eq!(engine.is_note_sounding(0, 67), Ok(false));
    assert_eq!(engine.is_note_exempt(0, 67), Ok(false));

    let note_60 = engine.active_note_state(0, 60).ok().flatten();
    assert_eq!(note_60.map(|n| n.phase), Some(NotePhase::LatchedSustaining));

    let release_actions = engine
        .apply(SostenutoEvent::ControlChange {
            tick: 60,
            channel: 0,
            controller: 66,
            value: 0,
        })
        .ok()
        .unwrap_or_default();

    assert!(release_actions.contains(&SostenutoAction::ReleaseVoice {
        tick: 60,
        key: NoteKey {
            channel: 0,
            pitch: 60,
        },
        reason: ReleaseReason::PedalUpLatched,
    }));
    assert!(release_actions.contains(&SostenutoAction::PedalReleased {
        tick: 60,
        channel: 0,
        released_count: 1,
    }));

    assert_eq!(engine.is_note_sounding(0, 60), Ok(false));
    assert_eq!(engine.is_note_sounding(0, 64), Ok(true));
    assert_eq!(engine.is_note_latched(0, 64), Ok(false));

    let note_64 = engine.active_note_state(0, 64).ok().flatten();
    assert_eq!(note_64.map(|n| n.phase), Some(NotePhase::KeyHeld));
}

#[test]
fn repeated_pedal_on_does_not_latch_exempt_notes() {
    let mut engine = SostenutoEngine::with_default_policy();
    let _ = engine.apply(SostenutoEvent::NoteOn {
        tick: 0,
        channel: 1,
        pitch: 48,
        velocity: 80,
    });
    let _ = engine.apply(SostenutoEvent::ControlChange {
        tick: 10,
        channel: 1,
        controller: 66,
        value: 100,
    });
    let _ = engine.apply(SostenutoEvent::NoteOn {
        tick: 20,
        channel: 1,
        pitch: 55,
        velocity: 90,
    });
    let dup = engine
        .apply(SostenutoEvent::ControlChange {
            tick: 30,
            channel: 1,
            controller: 66,
            value: 127,
        })
        .ok()
        .unwrap_or_default();
    assert!(dup.is_empty());
    assert_eq!(engine.is_note_latched(1, 48), Ok(true));
    assert_eq!(engine.is_note_latched(1, 55), Ok(false));
    assert_eq!(engine.is_note_exempt(1, 55), Ok(true));
}

#[test]
fn hysteresis_and_controller_helpers_work() {
    assert!(is_sostenuto_controller(66));
    assert!(!is_sostenuto_controller(64));
    assert_eq!(evaluate_pedal_transition(false, 63, 64, 63), None);
    assert_eq!(evaluate_pedal_transition(false, 64, 64, 63), Some(true));
    assert_eq!(evaluate_pedal_transition(true, 64, 64, 63), None);
    assert_eq!(evaluate_pedal_transition(true, 63, 64, 63), Some(false));
    assert_eq!(evaluate_pedal_transition(false, 70, 80, 40), None);
    assert_eq!(evaluate_pedal_transition(false, 80, 80, 40), Some(true));
    assert_eq!(evaluate_pedal_transition(true, 50, 80, 40), None);
    assert_eq!(evaluate_pedal_transition(true, 40, 80, 40), Some(false));
}

#[test]
fn retriggering_latched_note_keeps_it_latched() {
    let mut engine = SostenutoEngine::with_default_policy();
    let _ = engine.apply(SostenutoEvent::NoteOn {
        tick: 0,
        channel: 2,
        pitch: 62,
        velocity: 70,
    });
    let _ = engine.apply(SostenutoEvent::ControlChange {
        tick: 5,
        channel: 2,
        controller: 66,
        value: 90,
    });
    let _ = engine.apply(SostenutoEvent::NoteOff {
        tick: 10,
        channel: 2,
        pitch: 62,
    });
    let retrigger = engine
        .apply(SostenutoEvent::NoteOn {
            tick: 15,
            channel: 2,
            pitch: 62,
            velocity: 115,
        })
        .ok()
        .unwrap_or_default();

    let key = NoteKey {
        channel: 2,
        pitch: 62,
    };
    assert!(retrigger.contains(&SostenutoAction::ReleaseVoice {
        tick: 15,
        key,
        reason: ReleaseReason::Retriggered,
    }));
    assert!(
        retrigger.contains(&SostenutoAction::NoteRetriggeredWhileLatched {
            tick: 15,
            key,
            velocity: 115,
        })
    );
    assert!(retrigger.contains(&SostenutoAction::StartVoice {
        tick: 15,
        key,
        velocity: 115,
        exempt_from_latch: false,
    }));
    assert_eq!(engine.is_note_latched(2, 62), Ok(true));
}

#[test]
fn strict_mode_and_validation_return_chinese_errors() {
    let invalid_policy = PedalPolicy {
        engage_threshold: 50,
        release_threshold: 50,
        ..PedalPolicy::default()
    };
    let err = SostenutoEngine::new(invalid_policy).err();
    assert_eq!(
        err,
        Some(SostenutoError::InvalidThresholdOrder {
            engage: 50,
            release: 50,
        })
    );
    if let Some(e) = err {
        assert!(e.to_string().contains("踏板阈值关系无效"));
    }

    let strict_policy = PedalPolicy {
        strict_note_lifecycle: true,
        reject_zero_velocity_note_on: true,
        ..PedalPolicy::default()
    };
    let mut engine = SostenutoEngine::new(strict_policy)
        .ok()
        .unwrap_or_else(SostenutoEngine::with_default_policy);
    assert_eq!(
        engine.apply(SostenutoEvent::NoteOff {
            tick: 1,
            channel: 0,
            pitch: 60,
        }),
        Err(SostenutoError::OrphanNoteOff {
            channel: 0,
            pitch: 60,
        })
    );
    assert_eq!(
        engine.apply(SostenutoEvent::NoteOn {
            tick: 2,
            channel: 0,
            pitch: 60,
            velocity: 0,
        }),
        Err(SostenutoError::ZeroVelocityNoteOn {
            channel: 0,
            pitch: 60,
        })
    );
    assert_eq!(
        engine
            .apply(SostenutoEvent::NoteOn {
                tick: 10,
                channel: 0,
                pitch: 60,
                velocity: 80,
            })
            .is_ok(),
        true
    );
    assert_eq!(
        engine.apply(SostenutoEvent::NoteOn {
            tick: 9,
            channel: 0,
            pitch: 61,
            velocity: 80,
        }),
        Err(SostenutoError::NonMonotonicTick {
            previous: 10,
            current: 9,
        })
    );
    assert_eq!(
        engine.apply(SostenutoEvent::NoteOn {
            tick: 11,
            channel: 16,
            pitch: 60,
            velocity: 80,
        }),
        Err(SostenutoError::InvalidChannel(16))
    );
}

#[test]
fn channel_isolation_and_reset_all_controllers() {
    let mut engine = SostenutoEngine::with_default_policy();
    let _ = engine.apply(SostenutoEvent::NoteOn {
        tick: 0,
        channel: 0,
        pitch: 60,
        velocity: 80,
    });
    let _ = engine.apply(SostenutoEvent::NoteOn {
        tick: 0,
        channel: 3,
        pitch: 60,
        velocity: 85,
    });
    let _ = engine.apply(SostenutoEvent::ControlChange {
        tick: 5,
        channel: 0,
        controller: 66,
        value: 127,
    });
    let _ = engine.apply(SostenutoEvent::NoteOff {
        tick: 10,
        channel: 0,
        pitch: 60,
    });
    let _ = engine.apply(SostenutoEvent::NoteOff {
        tick: 10,
        channel: 3,
        pitch: 60,
    });

    assert_eq!(engine.is_note_sounding(0, 60), Ok(true));
    assert_eq!(engine.is_note_sounding(3, 60), Ok(false));

    let reset = engine
        .apply(SostenutoEvent::ResetAllControllers {
            tick: 20,
            channel: 0,
        })
        .ok()
        .unwrap_or_default();
    assert!(reset.contains(&SostenutoAction::ReleaseVoice {
        tick: 20,
        key: NoteKey {
            channel: 0,
            pitch: 60,
        },
        reason: ReleaseReason::ChannelReset,
    }));
    assert!(reset.contains(&SostenutoAction::PedalReleased {
        tick: 20,
        channel: 0,
        released_count: 1,
    }));
    assert_eq!(engine.is_pedal_down(0), Ok(false));
    assert_eq!(engine.snapshot(0).ok().map(|s| s.latched_count), Some(0));
}

#[test]
fn zero_velocity_note_on_acts_as_note_off_by_default_and_all_notes_off() {
    let mut engine = SostenutoEngine::with_default_policy();
    let _ = engine.apply(SostenutoEvent::NoteOn {
        tick: 0,
        channel: 4,
        pitch: 72,
        velocity: 95,
    });
    let _ = engine.apply(SostenutoEvent::ControlChange {
        tick: 10,
        channel: 4,
        controller: 66,
        value: 127,
    });
    let deferred = engine
        .apply(SostenutoEvent::NoteOn {
            tick: 20,
            channel: 4,
            pitch: 72,
            velocity: 0,
        })
        .ok()
        .unwrap_or_default();
    assert_eq!(
        deferred,
        vec![SostenutoAction::NoteDeferredByLatch {
            tick: 20,
            key: NoteKey {
                channel: 4,
                pitch: 72,
            },
        }]
    );

    let all_off = engine
        .apply(SostenutoEvent::AllNotesOff {
            tick: 30,
            channel: 4,
        })
        .ok()
        .unwrap_or_default();
    assert_eq!(
        all_off,
        vec![SostenutoAction::ReleaseVoice {
            tick: 30,
            key: NoteKey {
                channel: 4,
                pitch: 72,
            },
            reason: ReleaseReason::AllNotesOff,
        }]
    );
    assert_eq!(engine.is_note_sounding(4, 72), Ok(false));
}
