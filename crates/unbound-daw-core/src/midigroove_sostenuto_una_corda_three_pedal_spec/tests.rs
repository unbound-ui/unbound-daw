use super::*;

#[test]
fn sostenuto_snapshots_only_currently_pressed_keys() {
    let mut state_machine = ThreePedalEngine::new(ThreePedalConfig::default()).ok();
    assert!(state_machine.is_some());
    let Some(sm) = state_machine.as_mut() else {
        return;
    };

    assert!(sm.note_on(0, 60, 100, 10).is_ok());
    assert!(sm.note_on(0, 64, 96, 20).is_ok());

    let cc66 = sm.control_change(66, 127, 30);
    assert!(cc66.is_ok());
    let actions = cc66.unwrap_or_default();
    assert!(actions.contains(&PedalAction::SostenutoCaptured {
        captured_notes: BTreeSet::from([
            VoiceKey {
                channel: 0,
                note: 60,
            },
            VoiceKey {
                channel: 0,
                note: 64,
            },
        ]),
        ignored_sustain_only: BTreeSet::new(),
        tick: 30,
    }));

    assert!(sm.note_off(0, 60, 40).is_ok());
    assert!(sm.note_off(0, 64, 45).is_ok());
    assert!(sm.active_voices().contains_key(&VoiceKey {
        channel: 0,
        note: 60,
    }));
    assert!(sm.active_voices().contains_key(&VoiceKey {
        channel: 0,
        note: 64,
    }));

    assert!(sm.note_on(0, 67, 110, 50).is_ok());
    let off_67 = sm.note_off(0, 67, 60).unwrap_or_default();
    assert_eq!(
        off_67,
        vec![PedalAction::NoteReleased {
            key: VoiceKey {
                channel: 0,
                note: 67,
            },
            reason: ReleaseReason::KeyUp,
            tick: 60,
        }]
    );
    assert!(!sm.sostenuto_snapshot().contains(&VoiceKey {
        channel: 0,
        note: 67,
    }));

    let release_66 = sm.control_change(66, 0, 100).unwrap_or_default();
    assert!(release_66.contains(&PedalAction::SostenutoReleasedAll {
        released_notes: BTreeSet::from([
            VoiceKey {
                channel: 0,
                note: 60,
            },
            VoiceKey {
                channel: 0,
                note: 64,
            },
        ]),
        tick: 100,
    }));
    assert!(sm.active_voices().is_empty());
}

#[test]
fn sostenuto_ignores_notes_held_solely_by_sustain() {
    let Ok(mut sm) = ThreePedalEngine::new(ThreePedalConfig::default()) else {
        return;
    };

    assert!(sm.control_change(64, 127, 10).is_ok());
    assert!(sm.note_on(0, 48, 90, 20).is_ok());
    assert!(sm.note_off(0, 48, 30).is_ok());
    assert!(sm.note_on(0, 55, 95, 40).is_ok());

    let actions = sm.control_change(66, 127, 50).unwrap_or_default();
    assert_eq!(
        actions,
        vec![PedalAction::SostenutoCaptured {
            captured_notes: BTreeSet::from([VoiceKey {
                channel: 0,
                note: 55,
            }]),
            ignored_sustain_only: BTreeSet::from([VoiceKey {
                channel: 0,
                note: 48,
            }]),
            tick: 50,
        }]
    );

    assert!(sm.note_off(0, 55, 60).is_ok());
    let release_64 = sm.control_change(64, 0, 80).unwrap_or_default();
    assert!(release_64.contains(&PedalAction::NoteReleased {
        key: VoiceKey {
            channel: 0,
            note: 48,
        },
        reason: ReleaseReason::SustainReleased,
        tick: 80,
    }));
    assert!(sm.active_voices().contains_key(&VoiceKey {
        channel: 0,
        note: 55,
    }));

    assert!(sm.control_change(66, 0, 100).is_ok());
    assert!(sm.active_voices().is_empty());
}

#[test]
fn una_corda_scales_velocity_and_offsets_timbre_layer() {
    let Ok(mut sm) = ThreePedalEngine::new(ThreePedalConfig {
        una_corda_velocity_scale_bps: 7000,
        una_corda_timbre_shift: -2,
        ..ThreePedalConfig::default_grand_piano()
    }) else {
        return;
    };

    let dry = sm.note_on(0, 60, 100, 10).unwrap_or_default();
    assert_eq!(
        dry,
        vec![PedalAction::NoteSounded {
            key: VoiceKey {
                channel: 0,
                note: 60,
            },
            raw_velocity: 100,
            effective_velocity: 100,
            timbre_layer_offset: 0,
            una_corda_active: false,
            tick: 10,
        }]
    );

    let uc_on = sm.control_change(67, 127, 20).unwrap_or_default();
    assert_eq!(
        uc_on,
        vec![PedalAction::UnaCordaChanged {
            active: true,
            value: 127,
            velocity_scale_bps: 7000,
            timbre_layer_offset: -2,
            tick: 20,
        }]
    );

    let soft = sm.note_on(0, 64, 100, 30).unwrap_or_default();
    assert_eq!(
        soft,
        vec![PedalAction::NoteSounded {
            key: VoiceKey {
                channel: 0,
                note: 64,
            },
            raw_velocity: 100,
            effective_velocity: 70,
            timbre_layer_offset: -2,
            una_corda_active: true,
            tick: 30,
        }]
    );

    let min_vel = sm.effective_velocity(1);
    assert_eq!(min_vel, Ok(1));

    let partial = sm.control_change(67, 96, 40).unwrap_or_default();
    assert_eq!(partial.len(), 1);
    let partial_bps = sm.current_velocity_scale_bps();
    assert!(partial_bps > 7000 && partial_bps < 10000);
    assert_eq!(sm.current_timbre_shift(), -2);

    let existing_60 = sm.active_voices().get(&VoiceKey {
        channel: 0,
        note: 60,
    });
    assert_eq!(existing_60.map(|v| v.effective_velocity), Some(100));
    assert_eq!(existing_60.map(|v| v.timbre_layer_offset), Some(0));
}

#[test]
fn three_pedal_interleaved_release_order_preserves_remaining_holds() {
    let Ok(mut sm) = ThreePedalEngine::new(ThreePedalConfig::default()) else {
        return;
    };

    assert!(sm.note_on(0, 36, 110, 0).is_ok());
    assert!(sm.control_change(66, 127, 10).is_ok());
    assert!(sm.control_change(64, 127, 20).is_ok());
    assert!(sm.control_change(67, 127, 25).is_ok());
    assert!(sm.note_off(0, 36, 30).is_ok());
    assert!(sm.note_on(0, 72, 100, 40).is_ok());
    assert!(sm.note_off(0, 72, 50).is_ok());

    let rel_66 = sm.control_change(66, 0, 60).unwrap_or_default();
    assert!(rel_66.contains(&PedalAction::SostenutoReleasedAll {
        released_notes: BTreeSet::new(),
        tick: 60,
    }));
    assert!(sm.active_voices().contains_key(&VoiceKey {
        channel: 0,
        note: 36,
    }));
    assert!(sm.active_voices().contains_key(&VoiceKey {
        channel: 0,
        note: 72,
    }));

    let rel_64 = sm.control_change(64, 0, 80).unwrap_or_default();
    assert!(rel_64.contains(&PedalAction::NoteReleased {
        key: VoiceKey {
            channel: 0,
            note: 36,
        },
        reason: ReleaseReason::SustainReleased,
        tick: 80,
    }));
    assert!(rel_64.contains(&PedalAction::NoteReleased {
        key: VoiceKey {
            channel: 0,
            note: 72,
        },
        reason: ReleaseReason::SustainReleased,
        tick: 80,
    }));
    assert!(sm.active_voices().is_empty());

    let rel_67 = sm.control_change(67, 0, 90).unwrap_or_default();
    assert_eq!(
        rel_67,
        vec![PedalAction::UnaCordaChanged {
            active: false,
            value: 0,
            velocity_scale_bps: 10000,
            timbre_layer_offset: 0,
            tick: 90,
        }]
    );
}

#[test]
fn retrigger_and_velocity_zero_note_on_follow_pedal_rules() {
    let Ok(mut sm) = ThreePedalEngine::new(ThreePedalConfig::default()) else {
        return;
    };

    assert!(sm.note_on(0, 60, 100, 10).is_ok());
    assert!(sm.control_change(66, 127, 20).is_ok());
    assert!(sm.note_on(0, 60, 0, 30).is_ok());
    assert!(sm.active_voices().contains_key(&VoiceKey {
        channel: 0,
        note: 60,
    }));

    assert!(sm.control_change(67, 127, 35).is_ok());
    let retrigger = sm.note_on(0, 60, 100, 40).unwrap_or_default();
    assert_eq!(
        retrigger,
        vec![PedalAction::NoteRetriggered {
            key: VoiceKey {
                channel: 0,
                note: 60,
            },
            raw_velocity: 100,
            effective_velocity: 72,
            timbre_layer_offset: -1,
            una_corda_active: true,
            tick: 40,
        }]
    );

    assert!(sm.note_off(0, 60, 50).is_ok());
    assert!(sm.active_voices().contains_key(&VoiceKey {
        channel: 0,
        note: 60,
    }));
    assert!(sm.control_change(66, 0, 60).is_ok());
    assert!(sm.active_voices().is_empty());
}

#[test]
fn error_messages_are_chinese_and_reject_invalid_inputs() {
    let bad_cfg = ThreePedalConfig {
        una_corda_velocity_scale_bps: 0,
        ..ThreePedalConfig::default()
    };
    let err = ThreePedalEngine::new(bad_cfg).err();
    assert!(err.is_some());
    assert!(
        err.map(|e| e.to_string().contains("万分比"))
            .unwrap_or(false)
    );

    let Ok(mut sm) = ThreePedalEngine::new(ThreePedalConfig::default()) else {
        return;
    };
    let cc_err = sm.control_change(65, 127, 10).err();
    assert!(
        cc_err
            .map(|e| e.to_string().contains("不支持的踏板控制器"))
            .unwrap_or(false)
    );
    let tick_ok = sm.note_on(0, 60, 80, 100);
    assert!(tick_ok.is_ok());
    let tick_err = sm.note_off(0, 60, 99).err();
    assert!(
        tick_err
            .map(|e| e.to_string().contains("单调递增"))
            .unwrap_or(false)
    );
}

#[test]
fn voice_limit_evicts_sustain_only_before_pressed_keys() {
    let Ok(mut sm) = ThreePedalEngine::new(ThreePedalConfig {
        max_polyphony: 2,
        ..ThreePedalConfig::default()
    }) else {
        return;
    };

    assert!(sm.control_change(64, 127, 0).is_ok());
    assert!(sm.note_on(0, 60, 90, 10).is_ok());
    assert!(sm.note_off(0, 60, 20).is_ok());
    assert!(sm.note_on(0, 64, 90, 30).is_ok());

    let actions = sm.note_on(0, 67, 90, 40).unwrap_or_default();
    assert_eq!(actions.len(), 2);
    assert_eq!(
        actions[0],
        PedalAction::NoteReleased {
            key: VoiceKey {
                channel: 0,
                note: 60,
            },
            reason: ReleaseReason::VoiceLimitEvicted,
            tick: 40,
        }
    );
    assert!(!sm.active_voices().contains_key(&VoiceKey {
        channel: 0,
        note: 60,
    }));
    assert!(sm.active_voices().contains_key(&VoiceKey {
        channel: 0,
        note: 64,
    }));
    assert!(sm.active_voices().contains_key(&VoiceKey {
        channel: 0,
        note: 67,
    }));

    let snap = sm.snapshot();
    assert_eq!(snap.active_voices.len(), 2);
    assert!(snap.sustain_active);
    assert!(sm.all_notes_off(50).is_ok());
    assert!(sm.active_voices().is_empty());
    sm.reset();
    assert!(!sm.is_sustain_active());
    assert_eq!(sm.sustain_value(), 0);
}
