use super::*;

fn sample_midi_filter() -> MidiGateFilterSpec {
    MidiGateFilterSpec {
        channel_mask: 0b0000_0000_0000_0001,
        min_note: 36,
        max_note: 60,
        min_velocity: 10,
        max_velocity: 127,
        cc_number: Some(64),
        cc_threshold: 64,
        cc_hysteresis: 8,
        retrigger_on_overlap: true,
    }
}

fn sample_audio_detector() -> AudioKeyDetectorSpec {
    AudioKeyDetectorSpec {
        threshold_db: -18.0,
        hysteresis_db: 4.0,
        lookahead_ms: 2.0,
        cooldown_ms: 25.0,
        peak_ceiling_db: -2.0,
        filter_band: KeyFilterBand {
            high_pass_enabled: true,
            high_pass_hz: 40.0,
            low_pass_enabled: true,
            low_pass_hz: 160.0,
        },
    }
}

fn sample_profile(id: &str, one_shot: bool) -> Result<DuckEnvelopeProfile, SidechainDuckError> {
    Ok(DuckEnvelopeProfile {
        id: EnvelopeProfileId::new(id)?,
        label: "底鼓闪避包络".to_string(),
        depth: 0.8,
        polarity: DuckPolarity::Attenuate,
        pre_delay_ms: 2.0,
        attack_ms: 8.0,
        hold_ms: 20.0,
        release_ms: 100.0,
        attack_curve: EnvelopeCurveShape::SmoothStep,
        release_curve: EnvelopeCurveShape::Exponential,
        retrigger_mode: RetriggerMode::ResumeFromCurrent,
        one_shot,
        mix_wet: 1.0,
    })
}

#[test]
fn identifier_validation_and_chinese_errors() {
    let err = TriggerSourceId::new("");
    assert!(matches!(
        err,
        Err(SidechainDuckError::EmptyIdentifier { .. })
    ));
    if let Err(msg) = err {
        assert!(msg.to_string().contains("不能为空"));
    }
    let bad = RouteId::new("bad route!");
    assert!(matches!(
        bad,
        Err(SidechainDuckError::InvalidIdentifierChar { .. })
    ));
    if let Err(msg) = bad {
        assert!(msg.to_string().contains("非法字符"));
    }
}

#[test]
fn curve_shape_bounds_and_monotonicity() {
    let shapes = [
        EnvelopeCurveShape::Linear,
        EnvelopeCurveShape::Exponential,
        EnvelopeCurveShape::Logarithmic,
        EnvelopeCurveShape::SCurve,
        EnvelopeCurveShape::SmoothStep,
        EnvelopeCurveShape::HoldStep,
    ];
    for shape in shapes {
        assert_eq!(shape.evaluate(-0.5), 0.0);
        assert_eq!(shape.evaluate(0.0), 0.0);
        assert_eq!(shape.evaluate(1.0), 1.0);
        assert_eq!(shape.evaluate(1.5), 1.0);
        let mid = shape.evaluate(0.5);
        assert!((0.0..=1.0).contains(&mid));
    }
}

#[test]
fn midi_gate_overlap_and_cc_hysteresis() -> Result<(), SidechainDuckError> {
    let filter = sample_midi_filter();
    filter.validate()?;
    let mut state = MidiGateState::new();

    let ev1 = state.process(
        &filter,
        &MidiGateEvent::NoteOn {
            channel: 0,
            note: 36,
            velocity: 100,
            timestamp_ms: 0.0,
        },
    );
    assert_eq!(ev1.edge, MidiGateEdge::Rising);
    assert!(ev1.gate_open);
    assert_eq!(ev1.active_note_count, 1);

    let ev2 = state.process(
        &filter,
        &MidiGateEvent::NoteOn {
            channel: 0,
            note: 38,
            velocity: 127,
            timestamp_ms: 10.0,
        },
    );
    assert_eq!(ev2.edge, MidiGateEdge::Retriggered);
    assert_eq!(ev2.active_note_count, 2);

    let ev3 = state.process(
        &filter,
        &MidiGateEvent::NoteOff {
            channel: 0,
            note: 36,
            timestamp_ms: 20.0,
        },
    );
    assert_eq!(ev3.edge, MidiGateEdge::Ignored);
    assert!(ev3.gate_open);

    let ev4 = state.process(
        &filter,
        &MidiGateEvent::NoteOff {
            channel: 0,
            note: 38,
            timestamp_ms: 30.0,
        },
    );
    assert_eq!(ev4.edge, MidiGateEdge::Falling);
    assert!(!ev4.gate_open);

    let cc_open = state.process(
        &filter,
        &MidiGateEvent::ControlChange {
            channel: 0,
            cc: 64,
            value: 80,
            timestamp_ms: 40.0,
        },
    );
    assert_eq!(cc_open.edge, MidiGateEdge::Rising);

    let cc_hold = state.process(
        &filter,
        &MidiGateEvent::ControlChange {
            channel: 0,
            cc: 64,
            value: 60,
            timestamp_ms: 50.0,
        },
    );
    assert_eq!(cc_hold.edge, MidiGateEdge::Ignored);
    assert!(cc_hold.gate_open);

    let cc_close = state.process(
        &filter,
        &MidiGateEvent::ControlChange {
            channel: 0,
            cc: 64,
            value: 50,
            timestamp_ms: 60.0,
        },
    );
    assert_eq!(cc_close.edge, MidiGateEdge::Falling);
    assert!(!cc_close.gate_open);
    Ok(())
}

#[test]
fn audio_detector_band_hysteresis_and_cooldown() -> Result<(), SidechainDuckError> {
    let spec = sample_audio_detector();
    spec.validate()?;
    let mut state = AudioKeyState::new();

    let out_of_band = state.process(
        &spec,
        &AudioFrameProbe {
            level_db: -6.0,
            dominant_freq_hz: 1200.0,
            timestamp_ms: 0.0,
        },
    );
    assert_eq!(out_of_band.edge, MidiGateEdge::Ignored);
    assert!(!out_of_band.gate_open);

    let open = state.process(
        &spec,
        &AudioFrameProbe {
            level_db: -10.0,
            dominant_freq_hz: 80.0,
            timestamp_ms: 10.0,
        },
    );
    assert_eq!(open.edge, MidiGateEdge::Rising);
    assert!(open.gate_open);
    assert!(open.strength > 0.4);

    let still_open = state.process(
        &spec,
        &AudioFrameProbe {
            level_db: -20.0,
            dominant_freq_hz: 80.0,
            timestamp_ms: 20.0,
        },
    );
    assert!(still_open.gate_open);

    let close = state.process(
        &spec,
        &AudioFrameProbe {
            level_db: -24.0,
            dominant_freq_hz: 80.0,
            timestamp_ms: 25.0,
        },
    );
    assert_eq!(close.edge, MidiGateEdge::Falling);
    assert!(!close.gate_open);

    let blocked = state.process(
        &spec,
        &AudioFrameProbe {
            level_db: -8.0,
            dominant_freq_hz: 80.0,
            timestamp_ms: 30.0,
        },
    );
    assert_eq!(blocked.edge, MidiGateEdge::Ignored);
    assert!(!blocked.gate_open);

    let reopen = state.process(
        &spec,
        &AudioFrameProbe {
            level_db: -8.0,
            dominant_freq_hz: 80.0,
            timestamp_ms: 40.0,
        },
    );
    assert_eq!(reopen.edge, MidiGateEdge::Rising);
    assert!(reopen.gate_open);
    Ok(())
}

#[test]
fn duck_envelope_lifecycle_and_retrigger() -> Result<(), SidechainDuckError> {
    let profile = sample_profile("kick_duck", false)?;
    let mut engine = DuckEnvelopeEngine::new(profile)?;
    assert_eq!(engine.stage(), EnvelopeStage::Idle);
    assert_eq!(engine.current_modulation(), 1.0);

    engine.trigger(1.0);
    assert_eq!(engine.stage(), EnvelopeStage::PreDelay);
    assert_eq!(engine.trigger_count(), 1);

    let mod_after_predelay = engine.advance(2.0)?;
    assert_eq!(engine.stage(), EnvelopeStage::Attack);
    assert_eq!(mod_after_predelay, 1.0);

    let mod_mid_attack = engine.advance(4.0)?;
    assert!(mod_mid_attack < 1.0 && mod_mid_attack > 0.2);

    let mod_hold = engine.advance(4.0)?;
    assert_eq!(engine.stage(), EnvelopeStage::Hold);
    assert!((mod_hold - 0.2).abs() < 1e-9);

    engine.release();
    assert_eq!(engine.stage(), EnvelopeStage::Release);

    let mod_mid_release = engine.advance(50.0)?;
    assert!(mod_mid_release > 0.2 && mod_mid_release < 1.0);

    let mod_idle = engine.advance(50.0)?;
    assert_eq!(engine.stage(), EnvelopeStage::Idle);
    assert!((mod_idle - 1.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn routing_matrix_validation_combine_and_audit() -> Result<(), SidechainDuckError> {
    let mut matrix = SidechainRoutingMatrix::with_defaults();

    let src_midi = TriggerSourceSpec {
        id: TriggerSourceId::new("src_midi_kick")?,
        label: "底鼓 MIDI 门限".to_string(),
        kind: KeyTriggerKind::MidiNoteGate,
        audio_detector: None,
        midi_filter: Some(sample_midi_filter()),
        tempo_bpm: None,
        sync_beats: None,
    };
    let src_audio = TriggerSourceSpec {
        id: TriggerSourceId::new("src_audio_kick")?,
        label: "底鼓音频侧链".to_string(),
        kind: KeyTriggerKind::AudioTransient,
        audio_detector: Some(sample_audio_detector()),
        midi_filter: None,
        tempo_bpm: None,
        sync_beats: None,
    };
    let src_tempo = TriggerSourceSpec {
        id: TriggerSourceId::new("src_tempo_qtr")?,
        label: "四分音符脉冲".to_string(),
        kind: KeyTriggerKind::TempoSyncPulse,
        audio_detector: None,
        midi_filter: None,
        tempo_bpm: Some(120.0),
        sync_beats: Some(1.0),
    };
    assert_eq!(src_tempo.tempo_period_ms(), Some(500.0));

    matrix.register_source(src_midi)?;
    matrix.register_source(src_audio)?;
    matrix.register_source(src_tempo)?;

    let prof_gate = sample_profile("prof_gate", false)?;
    let prof_oneshot = sample_profile("prof_oneshot", true)?;
    matrix.register_profile(prof_gate)?;
    matrix.register_profile(prof_oneshot)?;

    let bad_route = ModulationRoute {
        id: RouteId::new("route_bad")?,
        source_id: TriggerSourceId::new("src_midi_kick")?,
        profile_id: EnvelopeProfileId::new("prof_oneshot")?,
        target_param: TargetParamId::new("bass.gain")?,
        priority: 10,
        amount: 1.0,
        combine_mode: ModulationCombineMode::Multiply,
        enabled: true,
        invert_output: false,
    };
    let mismatch = matrix.register_route(bad_route);
    assert!(matches!(
        mismatch,
        Err(SidechainDuckError::RouteKindMismatch { .. })
    ));

    let target = TargetParamId::new("bass.gain")?;
    let r1 = RouteId::new("route_1")?;
    let r2 = RouteId::new("route_2")?;
    matrix.register_route(ModulationRoute {
        id: r1.clone(),
        source_id: TriggerSourceId::new("src_midi_kick")?,
        profile_id: EnvelopeProfileId::new("prof_gate")?,
        target_param: target.clone(),
        priority: 10,
        amount: 1.0,
        combine_mode: ModulationCombineMode::Multiply,
        enabled: true,
        invert_output: false,
    })?;
    matrix.register_route(ModulationRoute {
        id: r2.clone(),
        source_id: TriggerSourceId::new("src_audio_kick")?,
        profile_id: EnvelopeProfileId::new("prof_oneshot")?,
        target_param: target.clone(),
        priority: 10,
        amount: 1.0,
        combine_mode: ModulationCombineMode::Multiply,
        enabled: true,
        invert_output: false,
    })?;

    let mut values = BTreeMap::new();
    values.insert(r1.clone(), 0.5);
    values.insert(r2.clone(), 0.4);
    let combined = matrix.combine_target_output(&target, &values);
    assert!((combined - 0.2).abs() < 1e-9);

    let report = matrix.audit();
    assert_eq!(report.total_sources, 3);
    assert_eq!(report.total_profiles, 2);
    assert_eq!(report.total_routes, 2);
    assert_eq!(report.enabled_routes, 2);
    assert_eq!(report.midi_routes, 1);
    assert_eq!(report.audio_routes, 1);
    assert_eq!(report.priority_conflicts.len(), 1);
    assert!(report.summary_zh().contains("优先级冲突 1 项"));

    let blocked_rm = matrix.remove_source(&TriggerSourceId::new("src_midi_kick")?);
    assert!(matches!(
        blocked_rm,
        Err(SidechainDuckError::SourceReferencedByRoutes { .. })
    ));

    matrix.remove_route(&r1)?;
    matrix.remove_route(&r2)?;
    let _removed = matrix.remove_source(&TriggerSourceId::new("src_midi_kick")?)?;
    Ok(())
}
