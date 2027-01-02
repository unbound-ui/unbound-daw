use super::*;

fn ok<T>(r: BridgeResult<T>) -> Result<T, String> {
    r.map_err(|e| e.to_string())
}

fn base_cfg() -> BridgeConfigSpec {
    BridgeConfigSpec {
        direction: BridgeDirection::PolyToChannelAndCc,
        deadzone_and_curve: DeadzoneAndCurveSpec {
            lower_threshold: 0.0,
            upper_ceiling: 1.0,
            ..DeadzoneAndCurveSpec::default()
        },
        smoother: EnvelopeSmootherSpec {
            mode: EnvelopeSmootherMode::Bypass,
            attack_ms: 0.0,
            release_ms: 0.0,
            note_off_decay_ms: 0.0,
            snap_epsilon: 0.0,
            sample_rate_hz: 48000,
        },
        thinning: ThinningPolicySpec {
            enabled: false,
            min_interval_us: 0,
            min_value_delta_u7: 0,
            min_value_delta_u14: 0,
            max_messages_per_second: 1000,
            always_pass_extremes: true,
            coalesce_pending: true,
        },
        ..BridgeConfigSpec::default()
    }
}

fn note_on(ts: u64, ch: u8, n: u8, v: u8) -> MidiBridgeEvent {
    MidiBridgeEvent::new(ts, ch, MidiBridgeEventKind::NoteOn(n, v))
}

fn note_off(ts: u64, ch: u8, n: u8) -> MidiBridgeEvent {
    MidiBridgeEvent::new(ts, ch, MidiBridgeEventKind::NoteOff(n))
}

fn poly_at(ts: u64, ch: u8, n: u8, p: u8) -> MidiBridgeEvent {
    MidiBridgeEvent::new(ts, ch, MidiBridgeEventKind::PolyAftertouch(n, p))
}

fn ch_at(ts: u64, ch: u8, p: u8) -> MidiBridgeEvent {
    MidiBridgeEvent::new(ts, ch, MidiBridgeEventKind::ChannelAftertouch(p))
}

fn cc7(ts: u64, ch: u8, cc: u8, v: u8) -> MidiBridgeEvent {
    MidiBridgeEvent::new(ts, ch, MidiBridgeEventKind::ControlChange(cc, v))
}

#[test]
fn test_deadzone_and_all_response_curves() -> Result<(), String> {
    let mut spec = DeadzoneAndCurveSpec {
        lower_threshold: 0.1,
        upper_ceiling: 0.9,
        ..DeadzoneAndCurveSpec::default()
    };
    ok(spec.validate())?;
    assert_eq!(
        (
            spec.apply_normalized(0.0),
            spec.apply_normalized(0.1),
            spec.apply_normalized(0.9)
        ),
        (0.0, 0.0, 1.0)
    );
    assert!((spec.apply_normalized(0.5) - 0.5).abs() < 1e-6);

    spec.curve = ResponseCurveKind::Exponential(2.0);
    ok(spec.validate())?;
    assert!((spec.apply_normalized(0.5) - 0.25).abs() < 1e-6);

    spec.curve = ResponseCurveKind::Logarithmic(9.0);
    ok(spec.validate())?;
    assert!((0.65..0.85).contains(&spec.apply_normalized(0.5)));

    spec.curve = ResponseCurveKind::SCurve(3.0);
    ok(spec.validate())?;
    assert!((spec.apply_normalized(0.5) - 0.5).abs() < 1e-6);
    assert!(spec.apply_normalized(0.3) < 0.2 && spec.apply_normalized(0.7) > 0.8);

    spec.curve = ResponseCurveKind::Stepped(5);
    ok(spec.validate())?;
    assert!((spec.apply_normalized(0.5) - 0.5).abs() < 1e-6);

    spec.curve = ResponseCurveKind::CustomTable(vec![(0.0, 0.0), (0.5, 0.8), (1.0, 1.0)]);
    ok(spec.validate())?;
    assert!((spec.apply_normalized(0.5) - 0.8).abs() < 1e-6);

    spec.invert = true;
    assert!((spec.apply_normalized(0.5) - 0.2).abs() < 1e-6);
    let lut = spec.evaluate_lut_128();
    assert_eq!((lut[0], lut[127]), (127, 0));
    Ok(())
}

#[test]
fn test_validation_errors_are_simplified_chinese() {
    let bad_dz = DeadzoneAndCurveSpec {
        lower_threshold: 0.8,
        upper_ceiling: 0.8,
        ..DeadzoneAndCurveSpec::default()
    };
    assert!(
        bad_dz
            .validate()
            .is_err_and(|e| e.to_string().contains("压力死区配置非法"))
    );

    let bad_tbl = ResponseCurveKind::CustomTable(vec![(0.0, 0.0), (0.6, 0.5), (0.5, 0.9)]);
    assert!(
        bad_tbl
            .validate()
            .is_err_and(|e| e.to_string().contains("自定义响应查找表"))
    );

    let bad_cap = SynthAftertouchCapability {
        supports_mpe_per_note_channel: true,
        supports_channel_aftertouch: false,
        ..SynthAftertouchCapability::default()
    };
    assert!(
        bad_cap
            .validate()
            .is_err_and(|e| e.to_string().contains("目标合成器能力配置冲突"))
    );
}

#[test]
fn test_envelope_smoother_modes_and_decay() -> Result<(), String> {
    let exp = EnvelopeSmootherSpec {
        mode: EnvelopeSmootherMode::OnePoleExponential,
        attack_ms: 10.0,
        release_ms: 40.0,
        note_off_decay_ms: 80.0,
        snap_epsilon: 0.0001,
        sample_rate_hz: 48000,
    };
    ok(exp.validate())?;
    let mut st = EnvelopeSmootherState::default();
    assert_eq!(ok(st.step(1.0, 0, &exp))?, 0.0);
    let v1 = ok(st.step(1.0, 10_000, &exp))?;
    assert!((0.60..0.66).contains(&v1));
    let v2 = ok(st.step(0.0, 20_000, &exp))?;
    assert!(v2 < v1 && v2 > 0.40);
    st.set_note_off_decay(true);
    let v3 = ok(st.step(0.0, 30_000, &exp))?;
    assert!(v3 < v2 && (v2 - v3) < (v1 - v2));
    assert!(matches!(
        st.step(0.0, 25_000, &exp),
        Err(PolyAftertouchBridgeError::InvalidTimestampRegression(
            30_000, 25_000
        ))
    ));

    let lin_spec = EnvelopeSmootherSpec {
        mode: EnvelopeSmootherMode::LinearSlew,
        attack_ms: 20.0,
        release_ms: 20.0,
        note_off_decay_ms: 20.0,
        snap_epsilon: 0.0001,
        sample_rate_hz: 48000,
    };
    let mut lin = EnvelopeSmootherState::default();
    let _ = ok(lin.step(1.0, 0, &lin_spec))?;
    assert!((ok(lin.step(1.0, 5_000, &lin_spec))? - 0.25).abs() < 1e-6);

    let dual_spec = EnvelopeSmootherSpec {
        mode: EnvelopeSmootherMode::AsymmetricDualStage,
        attack_ms: 10.0,
        release_ms: 20.0,
        note_off_decay_ms: 30.0,
        snap_epsilon: 0.0001,
        sample_rate_hz: 48000,
    };
    let mut dual = EnvelopeSmootherState::default();
    let _ = ok(dual.step(1.0, 0, &dual_spec))?;
    assert!((0.3..0.6).contains(&ok(dual.step(1.0, 5_000, &dual_spec))?));
    Ok(())
}

#[test]
fn test_all_pressure_aggregation_modes() -> Result<(), String> {
    let batch = [
        note_on(1000, 0, 50, 100),
        note_on(2000, 0, 64, 100),
        note_on(3000, 0, 72, 100),
        poly_at(4000, 0, 50, 100),
        poly_at(5000, 0, 64, 40),
        poly_at(6000, 0, 72, 70),
    ];
    let (p50, p64, p72) = (normalize_u7(100), normalize_u7(40), normalize_u7(70));
    let cases = [
        (PressureAggregationMode::Maximum, p50),
        (PressureAggregationMode::Average, (p50 + p64 + p72) / 3.0),
        (PressureAggregationMode::LatestNote, p72),
        (PressureAggregationMode::HighestNote, p72),
        (PressureAggregationMode::LowestNote, p50),
        (
            PressureAggregationMode::WeightedAverage,
            (p50 * 3.0 + p64 + p72) / 5.0,
        ),
    ];
    for (mode, expected) in cases {
        let mut cfg = base_cfg();
        cfg.aggregation_mode = mode;
        cfg.capability = SynthAftertouchCapability::legacy_channel_only("经典合成器");
        cfg.fallback.fallback_aggregation = mode;
        cfg.pitch_routes.push(PitchRouteRule {
            route_id: 1,
            name: String::from("低音加权区"),
            source_channel: Some(0),
            low_note: 48,
            high_note: 59,
            weight: 3.0,
            scale: 1.0,
            offset_normalized: 0.0,
            target: RouteOutputTarget::ChannelAftertouch(0),
            curve_override: None,
            enabled: true,
        });
        let mut engine = ok(PolyAftertouchBridgeEngine::new(cfg))?;
        let _ = ok(engine.process_batch(&batch))?;
        assert!((engine.compute_aggregated_pressure(0) - expected).abs() < 1e-6);
    }
    Ok(())
}

#[test]
fn test_thinning_coalesce_extremes_and_flush() -> Result<(), String> {
    let mut cfg = base_cfg();
    cfg.thinning = ThinningPolicySpec {
        enabled: true,
        min_interval_us: 10_000,
        min_value_delta_u7: 5,
        min_value_delta_u14: 64,
        max_messages_per_second: 100,
        always_pass_extremes: true,
        coalesce_pending: true,
    };
    cfg.capability = SynthAftertouchCapability::cc_only("复古合成器", &[1], false);
    let mut eng = ok(PolyAftertouchBridgeEngine::new(cfg))?;
    assert_eq!(ok(eng.process_event(&poly_at(1_000, 0, 60, 50)))?.len(), 1);
    assert!(ok(eng.process_event(&poly_at(15_000, 0, 60, 52)))?.is_empty());
    assert_eq!(ok(eng.process_event(&poly_at(16_000, 0, 60, 80)))?.len(), 1);
    assert!(ok(eng.process_event(&poly_at(18_000, 0, 60, 95)))?.is_empty());
    assert_eq!(eng.telemetry().thinned_coalesced_count, 1);
    assert!(ok(eng.flush_pending(20_000))?.is_empty());
    assert_eq!(ok(eng.flush_pending(27_000))?, vec![cc7(27_000, 0, 1, 95)]);
    assert_eq!(
        ok(eng.process_event(&poly_at(28_000, 0, 60, 127)))?,
        vec![cc7(28_000, 0, 1, 127)]
    );
    Ok(())
}

#[test]
fn test_auto_fallback_routing_matrix() -> Result<(), String> {
    let policy = FallbackPolicySpec {
        preferred_fallback_cc: 1,
        preferred_lsb_cc: Some(33),
        mpe_channel_range: (2, 15),
        ..FallbackPolicySpec::default()
    };
    let native = ok(policy.resolve_target(
        &SynthAftertouchCapability::default(),
        PressureAggregationMode::Average,
    ))?;
    assert!(
        !native.degraded
            && native.effective_target == FallbackTargetKind::PassThroughPolyAftertouch
    );

    let mpe = ok(policy.resolve_target(
        &SynthAftertouchCapability::mpe_capable("MPE音源"),
        PressureAggregationMode::Maximum,
    ))?;
    assert_eq!(mpe.reason_code, FallbackReasonCode::DegradedToMpePerNote);

    let ch = ok(policy.resolve_target(
        &SynthAftertouchCapability::legacy_channel_only("通道触后音源"),
        PressureAggregationMode::Average,
    ))?;
    assert_eq!(ch.effective_target, FallbackTargetKind::ChannelAftertouch);

    let cc14 = ok(policy.resolve_target(
        &SynthAftertouchCapability::cc_only("高精度音源", &[1, 33], true),
        PressureAggregationMode::Maximum,
    ))?;
    assert_eq!(
        cc14.effective_target,
        FallbackTargetKind::HighResCcPair(1, 33)
    );

    let alt = ok(policy.resolve_target(
        &SynthAftertouchCapability::cc_only("滤波CC音源", &[74], false),
        PressureAggregationMode::Maximum,
    ))?;
    assert_eq!(
        (alt.effective_target, alt.reason_code),
        (
            FallbackTargetKind::SingleCc(74),
            FallbackReasonCode::DegradedToAlternativeCc
        )
    );

    let mute = ok(policy.resolve_target(
        &SynthAftertouchCapability::cc_only("无调制音源", &[], false),
        PressureAggregationMode::Maximum,
    ))?;
    assert_eq!(mute.effective_target, FallbackTargetKind::MuteAndDrop);
    Ok(())
}

#[test]
fn test_mpe_fallback_channel_allocation_and_release() -> Result<(), String> {
    let mut cfg = base_cfg();
    cfg.capability = SynthAftertouchCapability::mpe_capable("MPE合成器");
    cfg.fallback.mpe_channel_range = (2, 4);
    let mut eng = ok(PolyAftertouchBridgeEngine::new(cfg))?;
    let _ = ok(eng.process_batch(&[note_on(1000, 0, 60, 110), note_on(2000, 0, 64, 100)]))?;
    let out_c = ok(eng.process_event(&poly_at(3000, 0, 60, 90)))?;
    let out_e = ok(eng.process_event(&poly_at(4000, 0, 64, 60)))?;
    assert_ne!(out_c[0].channel, out_e[0].channel);
    assert!((2..=4).contains(&out_c[0].channel) && (2..=4).contains(&out_e[0].channel));
    assert_eq!(
        ok(eng.process_event(&note_off(5000, 0, 60)))?,
        vec![ch_at(5000, out_c[0].channel, 0)]
    );
    Ok(())
}

#[test]
fn test_per_note_pitch_routing_and_zone_dispatch() -> Result<(), String> {
    let mut cfg = base_cfg();
    cfg.pitch_routes.push(PitchRouteRule {
        route_id: 10,
        name: String::from("左手低音区"),
        source_channel: Some(0),
        low_note: 36,
        high_note: 59,
        weight: 1.0,
        scale: 1.0,
        offset_normalized: 0.0,
        target: RouteOutputTarget::ControlChange7Bit(1, 74),
        curve_override: None,
        enabled: true,
    });
    cfg.pitch_routes.push(PitchRouteRule {
        route_id: 20,
        name: String::from("右手高音区"),
        source_channel: Some(0),
        low_note: 60,
        high_note: 96,
        weight: 1.0,
        scale: 0.5,
        offset_normalized: 0.25,
        target: RouteOutputTarget::ControlChange14Bit(2, 1, 33),
        curve_override: None,
        enabled: true,
    });
    let mut eng = ok(PolyAftertouchBridgeEngine::new(cfg))?;
    assert_eq!(
        ok(eng.process_event(&poly_at(1000, 0, 48, 100)))?,
        vec![cc7(1000, 1, 74, 100)]
    );
    assert_eq!(
        ok(eng.process_event(&poly_at(2000, 0, 72, 127)))?,
        vec![MidiBridgeEvent::new(
            2000,
            2,
            MidiBridgeEventKind::ControlChange14Bit(1, 33, denormalize_u14(0.75))
        )]
    );
    assert_eq!(ok(eng.remove_route(10))?.route_id, 10);
    assert!(matches!(
        eng.remove_route(10),
        Err(PolyAftertouchBridgeError::RouteNotFound(10))
    ));
    Ok(())
}

#[test]
fn test_bidirectional_reverse_channel_at_and_cc_to_poly() -> Result<(), String> {
    let mut cfg = base_cfg();
    cfg.direction = BridgeDirection::Bidirectional;
    cfg.reverse_dispatch_mode = ReverseDispatchMode::WeightedByVelocity;
    let mut eng = ok(PolyAftertouchBridgeEngine::new(cfg))?;
    let _ = ok(eng.process_batch(&[note_on(1000, 0, 60, 127), note_on(2000, 0, 67, 64)]))?;
    let rev = ok(eng.process_event(&ch_at(3000, 0, 100)))?;
    assert_eq!(rev.len(), 2);
    let mut by_note = BTreeMap::new();
    for m in rev {
        if let MidiBridgeEventKind::PolyAftertouch(note, pressure) = m.kind {
            by_note.insert(note, pressure);
        }
    }
    assert_eq!(by_note.get(&60).copied(), Some(100));
    assert!((49..=52).contains(&by_note.get(&67).copied().unwrap_or(0)));
    let cc14 = ok(eng.process_event(&MidiBridgeEvent::new(
        4000,
        0,
        MidiBridgeEventKind::ControlChange14Bit(1, 33, 16383),
    )))?;
    assert_eq!(cc14.len(), 2);
    Ok(())
}

#[test]
fn test_cc14_codec_audit_hot_swap_and_all_notes_off() -> Result<(), String> {
    let (msb, lsb) = split_cc14(12345);
    assert_eq!(ok(combine_cc14(msb, lsb))?, 12345);
    assert!(combine_cc14(128, 0).is_err());

    let mut cfg = base_cfg();
    cfg.pitch_routes.push(PitchRouteRule {
        route_id: 1,
        name: String::from("主键盘区"),
        source_channel: None,
        low_note: 21,
        high_note: 108,
        weight: 1.0,
        scale: 1.0,
        offset_normalized: 0.0,
        target: RouteOutputTarget::ChannelAftertouch(0),
        curve_override: None,
        enabled: true,
    });
    let report = ok(evaluate_bridge_spec_compliance(&cfg))?;
    assert!(report.valid && !report.degraded_mode_active && report.pitch_coverage_count == 88);

    cfg.pitch_routes.clear();
    let mut eng = ok(PolyAftertouchBridgeEngine::new(cfg))?;
    let _ = ok(eng.process_event(&note_on(1000, 0, 60, 100)))?;
    let res = ok(eng.update_capability(SynthAftertouchCapability::cc_only(
        "降级CC合成器",
        &[1],
        false,
    )))?;
    assert_eq!(res.effective_target, FallbackTargetKind::SingleCc(1));
    assert_eq!(
        ok(eng.process_event(&poly_at(2000, 0, 60, 90)))?,
        vec![cc7(2000, 0, 1, 90)]
    );
    assert_eq!(
        ok(eng.process_event(&MidiBridgeEvent::new(
            3000,
            0,
            MidiBridgeEventKind::AllNotesOff
        )))?,
        vec![cc7(3000, 0, 1, 0)]
    );
    assert_eq!(eng.active_key_count(), 0);
    eng.reset_runtime_state();
    assert_eq!(eng.telemetry().poly_in_count, 0);
    Ok(())
}
