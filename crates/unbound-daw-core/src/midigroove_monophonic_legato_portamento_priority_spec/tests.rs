use super::{
    LegatoTriggerMode, MonophonicVoiceTracker, NotePriorityMode, PortamentoConfig, PortamentoCurve,
    PortamentoTimeMode, TransitionAction, VoiceError, VoiceEventKind, VoiceInputEvent,
    compute_glide_duration_ms, duration_ms_to_samples, evaluate_curve_norm, sample_pitch_glide,
    summarize_transitions, validate_config,
};

fn note_on(tick: u64, note: u8, velocity: u8, channel: u8) -> VoiceInputEvent {
    VoiceInputEvent {
        tick,
        kind: VoiceEventKind::NoteOn {
            note,
            velocity,
            channel,
        },
    }
}

fn note_off(tick: u64, note: u8, channel: u8) -> VoiceInputEvent {
    VoiceInputEvent {
        tick,
        kind: VoiceEventKind::NoteOff { note, channel },
    }
}

#[test]
fn validate_config_accepts_default_and_rejects_out_of_range() {
    let default_cfg = PortamentoConfig::default();
    assert_eq!(validate_config(&default_cfg), Ok(()));

    let bad_time = PortamentoConfig {
        time_ms: 20_000,
        ..default_cfg
    };
    assert!(matches!(
        validate_config(&bad_time),
        Err(VoiceError::InvalidPortamentoMs { .. })
    ));

    let bad_curve = PortamentoConfig {
        curvature_milli: 5_000,
        ..default_cfg
    };
    assert!(matches!(
        validate_config(&bad_curve),
        Err(VoiceError::InvalidCurveCurvature { .. })
    ));

    let bad_sr = PortamentoConfig {
        sample_rate_hz: 1_000,
        ..default_cfg
    };
    assert!(matches!(
        validate_config(&bad_sr),
        Err(VoiceError::InvalidSampleRate { .. })
    ));

    let bad_ppq = PortamentoConfig {
        ppq: 48,
        ..default_cfg
    };
    assert!(matches!(
        validate_config(&bad_ppq),
        Err(VoiceError::InvalidPpq { .. })
    ));

    let bad_cap = PortamentoConfig {
        max_held_notes: 0,
        ..default_cfg
    };
    assert!(matches!(
        validate_config(&bad_cap),
        Err(VoiceError::InvalidMaxHeldNotes { .. })
    ));
}

#[test]
fn latest_priority_slides_and_returns_on_release() {
    let cfg = PortamentoConfig {
        priority_mode: NotePriorityMode::Latest,
        time_mode: PortamentoTimeMode::FixedTimeMs,
        time_ms: 90,
        ..PortamentoConfig::default()
    };
    let mut tracker = match MonophonicVoiceTracker::new(cfg) {
        Ok(value) => value,
        Err(_) => return,
    };
    let events = [
        note_on(0, 60, 100, 0),
        note_on(120, 64, 80, 0),
        note_on(240, 67, 90, 0),
        note_off(360, 67, 0),
        note_off(480, 64, 0),
        note_off(600, 60, 0),
    ];
    let transitions = match tracker.process_sequence(&events) {
        Ok(value) => value,
        Err(_) => return,
    };
    assert_eq!(transitions.len(), 6);
    assert_eq!(transitions[0].action, TransitionAction::Attack);
    assert_eq!(transitions[0].active_note, Some(60));
    assert_eq!(transitions[1].action, TransitionAction::LegatoSlide);
    assert_eq!(transitions[1].active_note, Some(64));
    assert_eq!(transitions[1].velocity, 100);
    assert_eq!(transitions[2].active_note, Some(67));
    assert_eq!(transitions[3].action, TransitionAction::ReleaseReturn);
    assert_eq!(transitions[3].active_note, Some(64));
    assert_eq!(transitions[4].active_note, Some(60));
    assert_eq!(transitions[5].action, TransitionAction::FullRelease);
    assert_eq!(transitions[5].active_note, None);
}

#[test]
fn highest_priority_ignores_lower_overlapping_note() {
    let cfg = PortamentoConfig {
        priority_mode: NotePriorityMode::Highest,
        time_mode: PortamentoTimeMode::RatePerOctaveMs,
        time_ms: 120,
        ..PortamentoConfig::default()
    };
    let mut tracker = match MonophonicVoiceTracker::new(cfg) {
        Ok(value) => value,
        Err(_) => return,
    };
    let events = [
        note_on(0, 64, 96, 0),
        note_on(100, 60, 110, 0),
        note_on(200, 76, 88, 0),
        note_off(300, 76, 0),
    ];
    let transitions = match tracker.process_sequence(&events) {
        Ok(value) => value,
        Err(_) => return,
    };
    assert_eq!(transitions[0].active_note, Some(64));
    assert_eq!(transitions[1].action, TransitionAction::Idle);
    assert_eq!(transitions[1].active_note, Some(64));
    assert_eq!(transitions[2].action, TransitionAction::LegatoSlide);
    assert_eq!(transitions[2].active_note, Some(76));
    assert_eq!(transitions[2].glide_duration_ms, 120);
    assert_eq!(transitions[3].action, TransitionAction::ReleaseReturn);
    assert_eq!(transitions[3].active_note, Some(64));
}

#[test]
fn lowest_priority_prefers_bass_note() {
    let cfg = PortamentoConfig {
        priority_mode: NotePriorityMode::Lowest,
        time_mode: PortamentoTimeMode::RatePerSemitoneMs,
        time_ms: 10,
        ..PortamentoConfig::default()
    };
    let mut tracker = match MonophonicVoiceTracker::new(cfg) {
        Ok(value) => value,
        Err(_) => return,
    };
    let events = [
        note_on(0, 67, 90, 0),
        note_on(100, 72, 100, 0),
        note_on(200, 55, 105, 0),
        note_off(300, 55, 0),
    ];
    let transitions = match tracker.process_sequence(&events) {
        Ok(value) => value,
        Err(_) => return,
    };
    assert_eq!(transitions[0].active_note, Some(67));
    assert_eq!(transitions[1].action, TransitionAction::Idle);
    assert_eq!(transitions[2].active_note, Some(55));
    assert_eq!(transitions[2].glide_duration_ms, 120);
    assert_eq!(transitions[3].active_note, Some(67));
}

#[test]
fn always_glide_slides_from_last_released_note() {
    let cfg = PortamentoConfig {
        priority_mode: NotePriorityMode::Latest,
        time_mode: PortamentoTimeMode::FixedTimeMs,
        legato_trigger: LegatoTriggerMode::AlwaysGlide,
        time_ms: 60,
        ..PortamentoConfig::default()
    };
    let mut tracker = match MonophonicVoiceTracker::new(cfg) {
        Ok(value) => value,
        Err(_) => return,
    };
    let events = [
        note_on(0, 60, 100, 0),
        note_off(100, 60, 0),
        note_on(200, 72, 100, 0),
    ];
    let transitions = match tracker.process_sequence(&events) {
        Ok(value) => value,
        Err(_) => return,
    };
    assert_eq!(transitions[2].action, TransitionAction::Attack);
    assert_eq!(transitions[2].previous_note, Some(60));
    assert_eq!(transitions[2].glide_duration_ms, 60);
    assert!((transitions[2].glide_distance_semitones - 12.0).abs() < 1e-9);
}

#[test]
fn glide_duration_modes_and_sample_conversion() {
    assert_eq!(
        compute_glide_duration_ms(60, 72, PortamentoTimeMode::Off, 100),
        Ok(0)
    );
    assert_eq!(
        compute_glide_duration_ms(60, 72, PortamentoTimeMode::FixedTimeMs, 150),
        Ok(150)
    );
    assert_eq!(
        compute_glide_duration_ms(60, 66, PortamentoTimeMode::RatePerOctaveMs, 200),
        Ok(100)
    );
    assert_eq!(
        compute_glide_duration_ms(60, 65, PortamentoTimeMode::RatePerSemitoneMs, 25),
        Ok(125)
    );
    assert_eq!(duration_ms_to_samples(100, 48_000), Ok(4_800));
    assert_eq!(duration_ms_to_samples(0, 44_100), Ok(0));
}

#[test]
fn curve_evaluation_and_sampling_stay_bounded() {
    let curves = [
        PortamentoCurve::Linear,
        PortamentoCurve::Exponential,
        PortamentoCurve::Logarithmic,
        PortamentoCurve::SCurve,
    ];
    for curve in curves {
        assert!((evaluate_curve_norm(curve, 0.0, 0) - 0.0).abs() < 1e-9);
        assert!((evaluate_curve_norm(curve, 1.0, 0) - 1.0).abs() < 1e-9);
        let mid = evaluate_curve_norm(curve, 0.5, 500);
        assert!((0.0..=1.0).contains(&mid));
    }
    let sample = match sample_pitch_glide(60, 72, PortamentoCurve::Linear, 0, 500) {
        Ok(value) => value,
        Err(_) => return,
    };
    assert!((sample.current_pitch_semitones - 66.0).abs() < 1e-9);
    assert!((sample.target_pitch_semitones - 72.0).abs() < 1e-9);
}

#[test]
fn chinese_error_messages_and_monotonic_tick_check() {
    let cfg = PortamentoConfig::default();
    let mut tracker = match MonophonicVoiceTracker::new(cfg) {
        Ok(value) => value,
        Err(_) => return,
    };
    let _ = tracker.apply_event(&note_on(200, 60, 90, 0));
    let err = tracker.apply_event(&note_on(100, 64, 90, 0));
    assert!(matches!(err, Err(VoiceError::InvalidTickOrder { .. })));
    if let Err(detail) = err {
        let message = detail.to_string();
        assert!(message.contains("单调递增"));
    }

    let empty = tracker.process_sequence(&[]);
    assert!(matches!(empty, Err(VoiceError::EmptyEventSequence)));
}

#[test]
fn summary_and_all_notes_off_by_channel() {
    let cfg = PortamentoConfig::default();
    let mut tracker = match MonophonicVoiceTracker::new(cfg) {
        Ok(value) => value,
        Err(_) => return,
    };
    let events = [
        note_on(0, 60, 90, 0),
        note_on(50, 64, 95, 1),
        VoiceInputEvent {
            tick: 100,
            kind: VoiceEventKind::AllNotesOff { channel: Some(1) },
        },
        VoiceInputEvent {
            tick: 150,
            kind: VoiceEventKind::SetPriority {
                mode: NotePriorityMode::Highest,
            },
        },
        note_on(200, 72, 100, 0),
        VoiceInputEvent {
            tick: 300,
            kind: VoiceEventKind::AllNotesOff { channel: None },
        },
    ];
    let transitions = match tracker.process_sequence(&events) {
        Ok(value) => value,
        Err(_) => return,
    };
    let summary = summarize_transitions(&transitions);
    assert_eq!(summary.total_events, 6);
    assert_eq!(summary.attack_count, 1);
    assert_eq!(summary.full_release_count, 1);
    assert_eq!(summary.max_held_count, 2);
    assert!(summary.unique_notes_played.contains(&60));
    assert!(summary.unique_notes_played.contains(&64));
    assert!(summary.unique_notes_played.contains(&72));
    assert_eq!(summary.active_note_counts.get(&60).copied(), Some(3));
}
