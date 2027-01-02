use std::collections::BTreeSet;

use super::{
    LfoPhaseState, LfoSyncDivision, LfoSyncError, LfoSyncEvent, LfoSyncMode, LfoSyncRegistry,
    LfoSyncSpec, LfoWaveformKind, OneShotEndPolicy, PhaseResetTrigger, SyncEventKind,
    advance_state_to_beat, effective_cycle_beats, evaluate_waveform, reset_phase_on_event,
    simulate_sync_timeline, validate_sync_spec,
};

#[test]
fn validate_accepts_default_tempo_sync_and_one_shot_specs() {
    let tempo = LfoSyncSpec::tempo_sync_default("lfo-filter", LfoSyncDivision::Quarter, 120.0);
    assert_eq!(validate_sync_spec(&tempo), Ok(()));
    assert_eq!(effective_cycle_beats(&tempo), Ok(1.0));

    let shot = LfoSyncSpec::one_shot_default("lfo-pluck", LfoSyncDivision::Eighth, 120.0);
    assert_eq!(validate_sync_spec(&shot), Ok(()));
    assert_eq!(effective_cycle_beats(&shot), Ok(0.5));
}

#[test]
fn validate_rejects_invalid_parameters_with_chinese_errors() {
    let mut bad = LfoSyncSpec::tempo_sync_default("", LfoSyncDivision::Quarter, 120.0);
    let err = validate_sync_spec(&bad);
    assert!(matches!(err, Err(LfoSyncError::EmptyId)));
    if let Err(detail) = err {
        assert!(detail.message_zh().contains("不能为空"));
    }

    bad.id = "lfo-bad".to_string();
    bad.bpm = 500.0;
    assert!(matches!(
        validate_sync_spec(&bad),
        Err(LfoSyncError::InvalidBpm { .. })
    ));

    bad.bpm = 120.0;
    bad.start_phase_norm = 1.0;
    assert!(matches!(
        validate_sync_spec(&bad),
        Err(LfoSyncError::InvalidStartPhase { .. })
    ));

    bad.start_phase_norm = 0.0;
    bad.reset_triggers.insert(PhaseResetTrigger::None);
    assert!(matches!(
        validate_sync_spec(&bad),
        Err(LfoSyncError::ConflictingNoneTrigger)
    ));
}

#[test]
fn one_shot_requires_cycles_and_valid_trigger() {
    let mut spec = LfoSyncSpec::one_shot_default("shot-1", LfoSyncDivision::Quarter, 120.0);
    spec.one_shot_cycles = 0;
    assert!(matches!(
        validate_sync_spec(&spec),
        Err(LfoSyncError::InvalidOneShotCycles { .. })
    ));

    spec.one_shot_cycles = 1;
    spec.reset_triggers = BTreeSet::new();
    spec.reset_triggers.insert(PhaseResetTrigger::None);
    assert!(matches!(
        validate_sync_spec(&spec),
        Err(LfoSyncError::EmptyOneShotTriggers)
    ));
}

#[test]
fn free_run_cycle_beats_scales_with_bpm_and_hz() {
    let mut spec = LfoSyncSpec::tempo_sync_default("free-1", LfoSyncDivision::Quarter, 120.0);
    spec.mode = LfoSyncMode::FreeRun;
    spec.free_rate_hz = 2.0;
    let beats = effective_cycle_beats(&spec);
    assert_eq!(beats, Ok(1.0));

    spec.bpm = 180.0;
    let faster = effective_cycle_beats(&spec);
    assert_eq!(faster, Ok(1.5));
}

#[test]
fn tempo_sync_phase_resets_on_loop_wrap_and_bar_boundary() {
    let mut spec = LfoSyncSpec::tempo_sync_default("sync-loop", LfoSyncDivision::Half, 120.0);
    spec.waveform = LfoWaveformKind::SawUp;
    spec.start_phase_norm = 0.25;
    spec.reset_triggers.insert(PhaseResetTrigger::BarBoundary);

    let events = vec![
        LfoSyncEvent {
            at_beat: 0.0,
            kind: SyncEventKind::TransportPlay,
            velocity_norm: None,
        },
        LfoSyncEvent {
            at_beat: 4.0,
            kind: SyncEventKind::LoopWrap,
            velocity_norm: None,
        },
    ];
    let queries = vec![0.0, 1.0, 2.5, 4.0, 4.5];
    let report = simulate_sync_timeline(&spec, &events, &queries);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.accepted_resets, 2);
        assert_eq!(r.ignored_resets, 0);
        assert_eq!(r.samples.len(), 5);
        assert!((r.samples[0].phase_norm - 0.25).abs() < 1e-9);
        assert!((r.samples[3].phase_norm - 0.25).abs() < 1e-9);
        assert!(r.samples[3].reset_occurred);
    }
}

#[test]
fn one_shot_respects_end_policy_and_retrigger_gap() {
    let mut spec = LfoSyncSpec::one_shot_default("shot-gap", LfoSyncDivision::Quarter, 120.0);
    spec.waveform = LfoWaveformKind::Square;
    spec.one_shot_end_policy = OneShotEndPolicy::MuteOutput;
    spec.allow_retrigger_while_active = false;
    spec.min_retrigger_gap_beats = 2.0;

    let events = vec![
        LfoSyncEvent {
            at_beat: 0.0,
            kind: SyncEventKind::NoteOn,
            velocity_norm: Some(0.9),
        },
        LfoSyncEvent {
            at_beat: 0.5,
            kind: SyncEventKind::NoteOn,
            velocity_norm: Some(0.8),
        },
        LfoSyncEvent {
            at_beat: 1.5,
            kind: SyncEventKind::NoteOn,
            velocity_norm: Some(0.7),
        },
        LfoSyncEvent {
            at_beat: 2.5,
            kind: SyncEventKind::NoteOn,
            velocity_norm: Some(1.0),
        },
    ];
    let queries = vec![0.25, 0.75, 1.25, 2.0, 2.75];
    let report = simulate_sync_timeline(&spec, &events, &queries);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.accepted_resets, 2);
        assert_eq!(r.ignored_resets, 2);
        assert_eq!(r.one_shot_completions, 1);
        assert_eq!(r.samples[2].value, 0.0);
        assert_eq!(r.samples[4].value, 1.0);
    }
}

#[test]
fn retrigger_delay_holds_start_phase_until_elapsed() {
    let mut spec = LfoSyncSpec::one_shot_default("shot-delay", LfoSyncDivision::Quarter, 120.0);
    spec.retrigger_delay_beats = 0.5;
    spec.waveform = LfoWaveformKind::SawUp;
    let state_res = LfoPhaseState::from_spec(&spec);
    assert!(state_res.is_ok());
    if let Ok(mut state) = state_res {
        let ev = LfoSyncEvent {
            at_beat: 0.0,
            kind: SyncEventKind::NoteOn,
            velocity_norm: Some(1.0),
        };
        assert_eq!(reset_phase_on_event(&spec, &mut state, &ev), Ok(true));
        let s1 = advance_state_to_beat(&spec, &mut state, 0.25);
        assert!(s1.is_ok());
        if let Ok(p) = s1 {
            assert!((p.phase_norm - 0.0).abs() < 1e-9);
        }
        let s2 = advance_state_to_beat(&spec, &mut state, 0.75);
        assert!(s2.is_ok());
        if let Ok(p) = s2 {
            assert!((p.phase_norm - 0.25).abs() < 1e-9);
        }
    }
}

#[test]
fn waveform_and_registry_operations_behave_consistently() {
    assert!((evaluate_waveform(LfoWaveformKind::Sine, 0.25) - 1.0).abs() < 1e-9);
    assert!((evaluate_waveform(LfoWaveformKind::Triangle, 0.25) - 1.0).abs() < 1e-9);
    assert!((evaluate_waveform(LfoWaveformKind::SawDown, 0.0) - 1.0).abs() < 1e-9);

    let mut registry = LfoSyncRegistry::new();
    let s1 = LfoSyncSpec::tempo_sync_default("a-tempo", LfoSyncDivision::Quarter, 120.0);
    let s2 = LfoSyncSpec::one_shot_default("b-shot", LfoSyncDivision::Sixteenth, 120.0);
    assert_eq!(registry.register(s1.clone()), Ok(()));
    assert!(matches!(
        registry.register(s1),
        Err(LfoSyncError::DuplicateSpecId { .. })
    ));
    assert_eq!(registry.register(s2), Ok(()));
    assert_eq!(registry.len(), 2);
    let summary = registry.summary_by_mode();
    assert_eq!(summary.get(&LfoSyncMode::TempoSync).copied(), Some(1));
    assert_eq!(summary.get(&LfoSyncMode::OneShot).copied(), Some(1));
    assert!(registry.remove("a-tempo").is_ok());
    assert!(matches!(
        registry.get("a-tempo"),
        Err(LfoSyncError::SpecNotFound { .. })
    ));
}
