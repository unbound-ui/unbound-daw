use super::{
    GlideRedirectPolicy, LegatoSpecError, MidiControlEvent, MonoLegatoSpecConfig,
    MonoLegatoStateMachine, NotePriorityMode, PortamentoCurve, ReleaseReturnPolicy,
    SemitoneTruncationPolicy, SustainPedalMode, TimeBase, TriggerMode, VoiceGateState,
    apply_semitone_truncation, sample_glide_curve, validate_config,
};

fn build_machine(config: MonoLegatoSpecConfig) -> Result<MonoLegatoStateMachine, String> {
    MonoLegatoStateMachine::new(config).map_err(|errs| {
        errs.into_iter()
            .map(|e| e.to_string())
            .collect::<Vec<String>>()
            .join("；")
    })
}

#[test]
fn test_config_validation_rejects_invalid_parameters_in_chinese() {
    let bad = MonoLegatoSpecConfig {
        portamento_time_ms: -5.0,
        constant_rate_ms_per_octave: 0.0,
        exponential_curvature: 99.0,
        time_base: TimeBase::SampleClock {
            sample_rate_hz: 100,
        },
        sustain_threshold: 0,
        semitone_truncation: SemitoneTruncationPolicy::SnapWithinCents(150.0),
        max_stack_depth: 0,
        min_midi_note: 80,
        max_midi_note: 40,
        pitch_bend_range_semitones: 60.0,
        ..MonoLegatoSpecConfig::default()
    };

    let result = validate_config(&bad);
    assert!(result.is_err());
    if let Err(errors) = result {
        assert_eq!(errors.len(), 9);
        assert!(errors.contains(&LegatoSpecError::InvalidSampleRate(100)));
        assert!(errors.contains(&LegatoSpecError::InvalidPortamentoTimeMs(-5.0)));
        assert!(errors.contains(&LegatoSpecError::InvalidSustainThreshold(0)));
        assert!(errors.contains(&LegatoSpecError::InvalidStackDepth(0)));
        for err in &errors {
            let msg = err.to_string();
            assert!(!msg.is_empty());
            assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
        }
    }

    let bad_tick = MonoLegatoSpecConfig {
        time_base: TimeBase::TickClock {
            ppq: 4,
            bpm_hundredths: 100,
        },
        ..MonoLegatoSpecConfig::default()
    };
    let tick_res = validate_config(&bad_tick);
    assert!(tick_res.is_err());
    if let Err(errs) = tick_res {
        assert!(errs.contains(&LegatoSpecError::InvalidPpq(4)));
        assert!(errs.contains(&LegatoSpecError::InvalidBpmHundredths(100)));
    }
}

#[test]
fn test_note_priority_modes_low_high_and_last() -> Result<(), String> {
    let modes = [
        (NotePriorityMode::LowNote, 55u8),
        (NotePriorityMode::HighNote, 72u8),
        (NotePriorityMode::LastNote, 64u8),
    ];

    for (mode, target_note) in modes {
        let cfg = MonoLegatoSpecConfig {
            priority: mode,
            portamento_enabled: false,
            ..MonoLegatoSpecConfig::default()
        };
        let mut sm = build_machine(cfg)?;
        let events = [
            MidiControlEvent::NoteOn {
                position: 0,
                channel: 0,
                note: 60,
                velocity: 100,
            },
            MidiControlEvent::NoteOn {
                position: 100,
                channel: 0,
                note: 72,
                velocity: 105,
            },
            MidiControlEvent::NoteOn {
                position: 200,
                channel: 0,
                note: 55,
                velocity: 95,
            },
            MidiControlEvent::NoteOn {
                position: 300,
                channel: 0,
                note: 64,
                velocity: 110,
            },
        ];
        let report = sm.run_sequence(&events).map_err(|e| e.to_string())?;
        assert_eq!(report.final_snapshot.active_note, Some(target_note));
        assert_eq!(report.final_snapshot.physical_held_count, 4);
        assert!(report.diagnostic.is_healthy);
    }
    Ok(())
}

#[test]
fn test_trigger_strategies_retrigger_legato_and_fingered() -> Result<(), String> {
    let cfg_retrig = MonoLegatoSpecConfig {
        trigger_mode: TriggerMode::Retrigger,
        portamento_enabled: true,
        portamento_time_ms: 50.0,
        ..MonoLegatoSpecConfig::default()
    };
    let mut sm_retrig = build_machine(cfg_retrig)?;
    let a1 = sm_retrig
        .process_event(MidiControlEvent::NoteOn {
            position: 0,
            channel: 0,
            note: 60,
            velocity: 100,
        })
        .map_err(|e| e.to_string())?;
    assert!(a1.envelope_retriggered);
    assert!(!a1.glide_started);

    let a2 = sm_retrig
        .process_event(MidiControlEvent::NoteOn {
            position: 480,
            channel: 0,
            note: 67,
            velocity: 90,
        })
        .map_err(|e| e.to_string())?;
    assert!(a2.envelope_retriggered);
    assert!(!a2.legato_transition);
    assert!(a2.glide_started);

    let cfg_fingered = MonoLegatoSpecConfig {
        trigger_mode: TriggerMode::FingeredPortamento,
        portamento_enabled: true,
        portamento_time_ms: 100.0,
        ..MonoLegatoSpecConfig::default()
    };
    let mut sm_fingered = build_machine(cfg_fingered)?;
    let f1 = sm_fingered
        .process_event(MidiControlEvent::NoteOn {
            position: 0,
            channel: 0,
            note: 60,
            velocity: 100,
        })
        .map_err(|e| e.to_string())?;
    assert!(f1.envelope_retriggered);
    assert!(!f1.glide_started);

    let _ = sm_fingered
        .process_event(MidiControlEvent::NoteOff {
            position: 1000,
            channel: 0,
            note: 60,
            release_velocity: 0,
        })
        .map_err(|e| e.to_string())?;

    let f2 = sm_fingered
        .process_event(MidiControlEvent::NoteOn {
            position: 2000,
            channel: 0,
            note: 72,
            velocity: 100,
        })
        .map_err(|e| e.to_string())?;
    assert!(f2.envelope_retriggered);
    assert!(!f2.glide_started);

    let f3 = sm_fingered
        .process_event(MidiControlEvent::NoteOn {
            position: 2500,
            channel: 0,
            note: 76,
            velocity: 100,
        })
        .map_err(|e| e.to_string())?;
    assert!(!f3.envelope_retriggered);
    assert!(f3.legato_transition);
    assert!(f3.glide_started);
    assert_eq!(sm_fingered.voice_gate(), VoiceGateState::SustainingLegato);

    Ok(())
}

#[test]
fn test_sustain_pedal_hold_and_release_return_policies() -> Result<(), String> {
    let cfg = MonoLegatoSpecConfig {
        priority: NotePriorityMode::LastNote,
        trigger_mode: TriggerMode::LegatoOnly,
        sustain_mode: SustainPedalMode::StandardHold,
        release_return: ReleaseReturnPolicy::ReturnWithoutRetrigger,
        portamento_enabled: true,
        portamento_time_ms: 40.0,
        ..MonoLegatoSpecConfig::default()
    };
    let mut sm = build_machine(cfg)?;

    let _ = sm
        .process_event(MidiControlEvent::NoteOn {
            position: 0,
            channel: 0,
            note: 60,
            velocity: 100,
        })
        .map_err(|e| e.to_string())?;
    let _ = sm
        .process_event(MidiControlEvent::SustainPedal {
            position: 100,
            channel: 0,
            value: 127,
        })
        .map_err(|e| e.to_string())?;
    let _ = sm
        .process_event(MidiControlEvent::NoteOn {
            position: 200,
            channel: 0,
            note: 67,
            velocity: 110,
        })
        .map_err(|e| e.to_string())?;
    let off_held = sm
        .process_event(MidiControlEvent::NoteOff {
            position: 300,
            channel: 0,
            note: 67,
            release_velocity: 0,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(off_held.active_note, Some(67));
    assert_eq!(sm.snapshot().sustained_only_count, 1);

    let pedal_up = sm
        .process_event(MidiControlEvent::SustainPedal {
            position: 500,
            channel: 0,
            value: 0,
        })
        .map_err(|e| e.to_string())?;
    assert!(pedal_up.release_returned);
    assert!(!pedal_up.envelope_retriggered);
    assert!(pedal_up.legato_transition);
    assert_eq!(pedal_up.active_note, Some(60));

    let cfg_silence = MonoLegatoSpecConfig {
        release_return: ReleaseReturnPolicy::SilenceOnActiveRelease,
        ..MonoLegatoSpecConfig::default()
    };
    let mut sm_sil = build_machine(cfg_silence)?;
    let _ = sm_sil
        .process_event(MidiControlEvent::NoteOn {
            position: 0,
            channel: 0,
            note: 60,
            velocity: 100,
        })
        .map_err(|e| e.to_string())?;
    let _ = sm_sil
        .process_event(MidiControlEvent::NoteOn {
            position: 100,
            channel: 0,
            note: 65,
            velocity: 100,
        })
        .map_err(|e| e.to_string())?;
    let rel = sm_sil
        .process_event(MidiControlEvent::NoteOff {
            position: 200,
            channel: 0,
            note: 65,
            release_velocity: 0,
        })
        .map_err(|e| e.to_string())?;
    assert!(!rel.release_returned);
    assert_eq!(rel.active_note, None);
    assert_eq!(rel.gate_state, VoiceGateState::Releasing);

    Ok(())
}

#[test]
fn test_portamento_curves_constant_rate_and_tick_clock() -> Result<(), String> {
    let lin_mid = sample_glide_curve(PortamentoCurve::Linear, 0.5, 3.0);
    let exp_mid = sample_glide_curve(PortamentoCurve::Exponential, 0.5, 3.0);
    assert!((lin_mid - 0.5).abs() < 1.0e-9);
    assert!(exp_mid > 0.5 && exp_mid < 1.0);
    assert!((sample_glide_curve(PortamentoCurve::Exponential, 0.0, 3.0) - 0.0).abs() < 1.0e-9);
    assert!((sample_glide_curve(PortamentoCurve::Exponential, 1.0, 3.0) - 1.0).abs() < 1.0e-9);

    let cfg_rate = MonoLegatoSpecConfig {
        portamento_curve: PortamentoCurve::ConstantRate,
        constant_rate_ms_per_octave: 500.0,
        time_base: TimeBase::TickClock {
            ppq: 480,
            bpm_hundredths: 12_000,
        },
        ..MonoLegatoSpecConfig::default()
    };
    let sm_rate = build_machine(cfg_rate)?;
    let dur_octave = sm_rate.compute_glide_duration_units(60.0, 72.0);
    let dur_two_octaves = sm_rate.compute_glide_duration_units(60.0, 84.0);
    assert_eq!(dur_octave, 480);
    assert_eq!(dur_two_octaves, 960);

    let cfg_time = MonoLegatoSpecConfig {
        portamento_curve: PortamentoCurve::ConstantTime,
        portamento_time_ms: 500.0,
        time_base: TimeBase::TickClock {
            ppq: 480,
            bpm_hundredths: 12_000,
        },
        ..MonoLegatoSpecConfig::default()
    };
    let sm_time = build_machine(cfg_time)?;
    assert_eq!(sm_time.compute_glide_duration_units(60.0, 72.0), 480);
    assert_eq!(sm_time.compute_glide_duration_units(60.0, 84.0), 480);

    Ok(())
}

#[test]
fn test_mid_glide_redirection_and_semitone_truncation() -> Result<(), String> {
    let cfg = MonoLegatoSpecConfig {
        portamento_curve: PortamentoCurve::Linear,
        portamento_time_ms: 100.0,
        time_base: TimeBase::SampleClock {
            sample_rate_hz: 10_000,
        },
        glide_redirect: GlideRedirectPolicy::FromCurrentPitch,
        semitone_truncation: SemitoneTruncationPolicy::FloorTowardTarget,
        ..MonoLegatoSpecConfig::default()
    };
    let mut sm = build_machine(cfg)?;
    let _ = sm
        .process_event(MidiControlEvent::NoteOn {
            position: 0,
            channel: 0,
            note: 60,
            velocity: 100,
        })
        .map_err(|e| e.to_string())?;
    let start_glide = sm
        .process_event(MidiControlEvent::NoteOn {
            position: 100,
            channel: 0,
            note: 72,
            velocity: 100,
        })
        .map_err(|e| e.to_string())?;
    assert!(start_glide.glide_started);
    assert_eq!(start_glide.glide_duration_units, 1000);

    let mid = sm.advance_by(250).map_err(|e| e.to_string())?;
    assert!(mid.glide_active);
    assert!((mid.current_semitone - 63.0).abs() < 1.0e-6);
    assert!((mid.quantized_semitone - 63.0).abs() < 1.0e-6);

    let redirect = sm
        .process_event(MidiControlEvent::NoteOn {
            position: 350,
            channel: 0,
            note: 60,
            velocity: 100,
        })
        .map_err(|e| e.to_string())?;
    assert!(redirect.glide_redirected);
    assert!((redirect.glide_from_semitone - 63.0).abs() < 1.0e-6);
    assert!((redirect.glide_to_semitone - 60.0).abs() < 1.0e-6);

    let finish = sm.advance_by(1000).map_err(|e| e.to_string())?;
    assert!(!finish.glide_active);
    assert!(finish.completed_now);
    assert!((finish.current_semitone - 60.0).abs() < 1.0e-9);

    let snapped = apply_semitone_truncation(
        SemitoneTruncationPolicy::SnapWithinCents(15.0),
        69.92,
        60.0,
        70.0,
    );
    assert!((snapped - 70.0).abs() < 1.0e-9);

    let rounded = apply_semitone_truncation(
        SemitoneTruncationPolicy::RoundNearestSemitone,
        64.6,
        60.0,
        72.0,
    );
    assert!((rounded - 65.0).abs() < 1.0e-9);

    Ok(())
}

#[test]
fn test_deterministic_snapshot_fingerprint_and_error_guards() -> Result<(), String> {
    let events = [
        MidiControlEvent::NoteOn {
            position: 0,
            channel: 0,
            note: 60,
            velocity: 100,
        },
        MidiControlEvent::NoteOn {
            position: 240,
            channel: 0,
            note: 64,
            velocity: 96,
        },
        MidiControlEvent::NoteOn {
            position: 480,
            channel: 0,
            note: 64,
            velocity: 0,
        },
    ];

    let mut sm_a = build_machine(MonoLegatoSpecConfig::default())?;
    let mut sm_b = build_machine(MonoLegatoSpecConfig::default())?;
    let rep_a = sm_a.run_sequence(&events).map_err(|e| e.to_string())?;
    let rep_b = sm_b.run_sequence(&events).map_err(|e| e.to_string())?;

    assert_eq!(
        rep_a.final_snapshot.fingerprint_fnv1a64,
        rep_b.final_snapshot.fingerprint_fnv1a64
    );
    assert_eq!(rep_a.final_snapshot.active_note, Some(60));
    assert!(rep_a.diagnostic.summary_zh.contains("单音连奏状态机诊断"));

    let regress_err = sm_a.process_event(MidiControlEvent::NoteOn {
        position: 100,
        channel: 0,
        note: 67,
        velocity: 80,
    });
    assert!(matches!(
        regress_err,
        Err(LegatoSpecError::EventTimestampRegressed {
            previous: 480,
            current: 100
        })
    ));
    let diag = sm_a.diagnostic_report();
    assert!(!diag.is_healthy);
    assert_eq!(diag.rejected_events, 1);

    Ok(())
}

#[test]
fn test_stack_overflow_and_all_notes_sound_off() -> Result<(), String> {
    let cfg = MonoLegatoSpecConfig {
        max_stack_depth: 2,
        ..MonoLegatoSpecConfig::default()
    };
    let mut sm = build_machine(cfg)?;
    let _ = sm
        .process_event(MidiControlEvent::NoteOn {
            position: 0,
            channel: 0,
            note: 60,
            velocity: 100,
        })
        .map_err(|e| e.to_string())?;
    let _ = sm
        .process_event(MidiControlEvent::NoteOn {
            position: 10,
            channel: 0,
            note: 62,
            velocity: 100,
        })
        .map_err(|e| e.to_string())?;
    let overflow = sm.process_event(MidiControlEvent::NoteOn {
        position: 20,
        channel: 0,
        note: 64,
        velocity: 100,
    });
    assert_eq!(
        overflow,
        Err(LegatoSpecError::StackOverflow { capacity: 2 })
    );

    let all_off = sm
        .process_event(MidiControlEvent::AllNotesOff { position: 30 })
        .map_err(|e| e.to_string())?;
    assert_eq!(all_off.gate_state, VoiceGateState::Releasing);
    assert_eq!(all_off.active_note, None);

    let sound_off = sm
        .process_event(MidiControlEvent::AllSoundOff { position: 40 })
        .map_err(|e| e.to_string())?;
    assert_eq!(sound_off.gate_state, VoiceGateState::Idle);
    assert_eq!(sm.snapshot().physical_held_count, 0);

    Ok(())
}
