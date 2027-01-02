use super::*;

fn build_mixed_tempo_map(rate: SampleRatePreset) -> TempoRampSampleMap {
    let ts_events = vec![
        TimeSignatureEvent::new(1, 4, 4).ok(),
        TimeSignatureEvent::new(3, 3, 4).ok(),
        TimeSignatureEvent::new(5, 6, 8).ok(),
    ]
    .into_iter()
    .flatten()
    .collect();
    let ts = match TimeSignatureMap::new(ts_events, default_ppq()) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{e}");
            unreachable_fallback_ts()
        }
    };
    let nodes = vec![
        TempoNode::new(0.0, 120.0, TempoRampCurve::StepConstant),
        TempoNode::new(4.0, 100.0, TempoRampCurve::Linear),
        TempoNode::new(12.0, 160.0, TempoRampCurve::Logarithmic),
        TempoNode::new(20.0, 80.0, TempoRampCurve::SCurve { tension: 0.65 }),
        TempoNode::new(28.0, 140.0, TempoRampCurve::StepConstant),
    ];
    match TempoRampSampleMap::build(
        nodes,
        rate,
        ts,
        TempoRangePolicy::default(),
        NewtonSolverConfig::default(),
    ) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{e}");
            loop {}
        }
    }
}

fn unreachable_fallback_ts() -> TimeSignatureMap {
    match TimeSignatureMap::common_time(960) {
        Ok(m) => m,
        Err(_) => loop {},
    }
}

#[test]
fn test_step_constant_exact_analytic_mapping() {
    let ts = match TimeSignatureMap::common_time(default_ppq()) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let map = match TempoRampSampleMap::build(
        vec![
            TempoNode::new(0.0, 120.0, TempoRampCurve::StepConstant),
            TempoNode::new(8.0, 60.0, TempoRampCurve::StepConstant),
        ],
        SampleRatePreset::Hz48000,
        ts,
        TempoRangePolicy::default(),
        NewtonSolverConfig::default(),
    ) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    assert_eq!(map.sample_rate_hz(), 48_000);
    assert_eq!(map.segments().len(), 2);
    assert!((map.total_mapped_beats() - 8.0).abs() < 1.0e-12);
    assert!((map.total_mapped_seconds() - 4.0).abs() < 1.0e-12);

    let sec_at_12 = map.beat_to_seconds(12.0).ok().map_or(-1.0, |v| v);
    assert!((sec_at_12 - 8.0).abs() < 1.0e-12);

    let pos = match map.beat_to_sample_position(12.0) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(pos.sample_index, 384_000);
    assert!(pos.sub_sample_offset.abs() < 1.0e-12);

    let inv = match map.sample_index_to_beat(384_000) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!((inv.beat - 12.0).abs() < 1.0e-12);
    assert!(!inv.stats.used_newton);
    assert!(inv.stats.converged);
}

#[test]
fn test_linear_ramp_analytic_integral_and_inverse() {
    let ts = unreachable_fallback_ts();
    let map = match TempoRampSampleMap::build(
        vec![
            TempoNode::new(0.0, 60.0, TempoRampCurve::Linear),
            TempoNode::new(10.0, 120.0, TempoRampCurve::StepConstant),
        ],
        SampleRatePreset::Hz96000,
        ts,
        TempoRangePolicy::default(),
        NewtonSolverConfig::default(),
    ) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let analytic_total_sec = (60.0 * 10.0 / 60.0) * 2.0_f64.ln();
    let actual_total_sec = map.beat_to_seconds(10.0).ok().map_or(-1.0, |v| v);
    assert!((actual_total_sec - analytic_total_sec).abs() < 1.0e-13);

    let mid_sec = map.beat_to_seconds(5.0).ok().map_or(-1.0, |v| v);
    let analytic_mid_sec = 10.0 * 1.5_f64.ln();
    assert!((mid_sec - analytic_mid_sec).abs() < 1.0e-13);

    let inv = match map.seconds_to_beat(mid_sec) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!((inv.beat - 5.0).abs() < 1.0e-13);
    assert!((inv.instantaneous_bpm - 90.0).abs() < 1.0e-12);
    assert!(!inv.stats.used_newton);
}

#[test]
fn test_logarithmic_ramp_analytic_integral_and_inverse() {
    let ts = unreachable_fallback_ts();
    let map = match TempoRampSampleMap::build(
        vec![
            TempoNode::new(0.0, 60.0, TempoRampCurve::Logarithmic),
            TempoNode::new(8.0, 240.0, TempoRampCurve::StepConstant),
        ],
        SampleRatePreset::Hz48000,
        ts,
        TempoRangePolicy::default(),
        NewtonSolverConfig::default(),
    ) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let mid_bpm = map.instantaneous_bpm_at_beat(4.0).ok().map_or(0.0, |v| v);
    assert!((mid_bpm - 120.0).abs() < 1.0e-12);

    let analytic_total = (60.0 * 8.0 / (60.0 * 4.0_f64.ln())) * (1.0 - 0.25);
    let actual_total = map.beat_to_seconds(8.0).ok().map_or(-1.0, |v| v);
    assert!((actual_total - analytic_total).abs() < 1.0e-13);

    for step in 0..=16 {
        let b = (step as f64) * 0.5;
        let sec = map.beat_to_seconds(b).ok().map_or(-1.0, |v| v);
        let inv = match map.seconds_to_beat(sec) {
            Ok(r) => r,
            Err(e) => {
                assert!(false, "{e}");
                return;
            }
        };
        assert!((inv.beat - b).abs() < 1.0e-12);
    }
}

#[test]
fn test_s_curve_c1_endpoints_and_newton_convergence() {
    assert!((s_curve_weight(0.0, 0.5) - 0.0).abs() < 1.0e-15);
    assert!((s_curve_weight(0.5, 0.5) - 0.5).abs() < 1.0e-15);
    assert!((s_curve_weight(1.0, 0.5) - 1.0).abs() < 1.0e-15);
    assert!(s_curve_slope(0.0, 0.8).abs() < 1.0e-15);
    assert!(s_curve_slope(1.0, 0.8).abs() < 1.0e-15);
    assert!(s_curve_slope(0.5, 0.8) > 1.0);

    let ts = unreachable_fallback_ts();
    let map = match TempoRampSampleMap::build(
        vec![
            TempoNode::new(0.0, 90.0, TempoRampCurve::SCurve { tension: 0.75 }),
            TempoNode::new(12.0, 180.0, TempoRampCurve::StepConstant),
        ],
        SampleRatePreset::Hz192000,
        ts,
        TempoRangePolicy::default(),
        NewtonSolverConfig::default(),
    ) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    for step in 1..24 {
        let beat = (step as f64) * 0.5;
        let sec = map.beat_to_seconds(beat).ok().map_or(-1.0, |v| v);
        let inv = match map.seconds_to_beat(sec) {
            Ok(r) => r,
            Err(e) => {
                assert!(false, "{e}");
                return;
            }
        };
        assert!(inv.stats.used_newton);
        assert!(inv.stats.converged);
        assert!(inv.stats.iterations <= 12);
        assert!(inv.stats.final_time_residual_seconds <= 1.0e-12);
        assert!((inv.beat - beat).abs() < 1.0e-11);
    }
}

#[test]
fn test_near_constant_ramp_numerical_stability() {
    let ts = unreachable_fallback_ts();
    let map = match TempoRampSampleMap::build(
        vec![
            TempoNode::new(0.0, 120.0, TempoRampCurve::Linear),
            TempoNode::new(8.0, 120.0 + 1.0e-11, TempoRampCurve::Logarithmic),
            TempoNode::new(
                16.0,
                120.0 - 1.0e-11,
                TempoRampCurve::SCurve { tension: 0.5 },
            ),
            TempoNode::new(24.0, 120.0, TempoRampCurve::StepConstant),
        ],
        SampleRatePreset::Hz48000,
        ts,
        TempoRangePolicy::default(),
        NewtonSolverConfig::default(),
    ) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    for beat in [2.5, 8.0, 11.75, 16.0, 20.25, 24.0] {
        let sec = map.beat_to_seconds(beat).ok().map_or(-1.0, |v| v);
        assert!((sec - beat * 0.5).abs() < 1.0e-9);
        let inv = match map.seconds_to_beat(sec) {
            Ok(r) => r,
            Err(e) => {
                assert!(false, "{e}");
                return;
            }
        };
        assert!((inv.beat - beat).abs() < 1.0e-10);
    }
}

#[test]
fn test_monotonicity_and_boundary_continuity_audit() {
    let map = build_mixed_tempo_map(SampleRatePreset::Hz48000);
    let report = map.validate_monotonicity_and_continuity();
    assert!(report.is_valid());
    assert!(report.strictly_monotonic_beats);
    assert!(report.strictly_monotonic_seconds);
    assert!(report.time_boundary_continuous);
    assert!(report.max_boundary_time_gap_seconds <= 1.0e-12);
    assert_eq!(report.step_discontinuity_count, 1);
    assert_eq!(report.c1_junction_count, 1);
    assert_eq!(report.c0_junction_count, 2);
    assert_eq!(report.junctions.len(), 4);
    assert_eq!(
        report.junctions[0].kind.label_zh(),
        "阶跃不连续（瞬时变速）"
    );
    assert_eq!(report.junctions[3].kind.label_zh(), "C1 一阶导数连续");
    assert_eq!(TempoRampCurve::Linear.label_zh(), "线性斜坡渐变");
    assert!(TempoRampCurve::Logarithmic.is_smooth_ramp());
    assert!(!TempoRampCurve::StepConstant.is_smooth_ramp());
}

#[test]
fn test_time_signature_bar_beat_tick_and_sample_round_trip() {
    let map = build_mixed_tempo_map(SampleRatePreset::Hz44100);
    let bbt_cases = [
        BarBeatTick {
            bar: 1,
            beat_in_bar: 1,
            tick: 0,
        },
        BarBeatTick {
            bar: 2,
            beat_in_bar: 3,
            tick: 480,
        },
        BarBeatTick {
            bar: 3,
            beat_in_bar: 2,
            tick: 240,
        },
        BarBeatTick {
            bar: 5,
            beat_in_bar: 4,
            tick: 120,
        },
    ];
    for bbt in bbt_cases {
        let pos = match map.bar_beat_tick_to_sample_position(bbt) {
            Ok(p) => p,
            Err(e) => {
                assert!(false, "{e}");
                return;
            }
        };
        let (bbt_back, inv) = match map.sample_position_to_bar_beat_tick(pos) {
            Ok(pair) => pair,
            Err(e) => {
                assert!(false, "{e}");
                return;
            }
        };
        assert_eq!(bbt_back, bbt);
        assert!(inv.stats.converged);
    }
}

#[test]
fn test_sample_rate_switch_chain_zero_drift() {
    let map_441 = build_mixed_tempo_map(SampleRatePreset::Hz44100);
    let mut ctrl = match PlayheadTempoController::new(map_441) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(
        ctrl.register_anchor_at_beat("loop_in", AnchorKind::LoopStart, 6.5)
            .is_ok()
    );
    assert!(
        ctrl.register_anchor_at_beat("loop_out", AnchorKind::LoopEnd, 22.25)
            .is_ok()
    );
    assert!(
        ctrl.register_anchor_at_beat("clip_a", AnchorKind::ClipStart, 14.75)
            .is_ok()
    );
    assert!(
        ctrl.register_anchor_at_beat("cue_1", AnchorKind::Marker, 29.5)
            .is_ok()
    );
    let before = match ctrl.seek_to_beat(24.375) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let chain = [
        SampleRatePreset::Hz48000,
        SampleRatePreset::Hz96000,
        SampleRatePreset::Hz192000,
        SampleRatePreset::Hz88200,
        SampleRatePreset::Hz44100,
    ];
    for rate in chain {
        let rep = match ctrl.switch_sample_rate(rate, SampleRateAnchorMode::MusicalBeatLocked) {
            Ok(r) => r,
            Err(e) => {
                assert!(false, "{e}");
                return;
            }
        };
        assert!(rep.zero_drift_verified);
        assert!(rep.max_beat_drift <= 1.0e-12);
        assert!(rep.max_seconds_drift <= 1.0e-12);
        assert_eq!(rep.anchor_deltas.len(), 5);
    }

    let after = match ctrl.current_snapshot() {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!((after.beat - before.beat).abs() < 1.0e-12);
    assert!((after.seconds - before.seconds).abs() < 1.0e-12);
    assert_eq!(
        after.sample_position.sample_index,
        before.sample_position.sample_index
    );
    assert!(
        (after.sample_position.exact_samples - before.sample_position.exact_samples).abs() < 1.0e-9
    );
}

#[test]
fn test_playhead_round_trip_guarantee_all_rates() {
    let cfg = RoundTripGuaranteeConfig::default();
    for preset in SampleRatePreset::standard_presets() {
        let map = build_mixed_tempo_map(preset);
        let rep = match map.verify_playhead_round_trip(cfg) {
            Ok(r) => r,
            Err(e) => {
                assert!(false, "{e}");
                return;
            }
        };
        assert!(rep.guaranteed);
        assert!(rep.probes_tested >= 80);
        assert!(rep.max_beat_to_exact_sample_to_beat_error <= 1.0e-10);
        assert!(rep.max_sample_to_beat_to_sample_error <= 1.0e-7);
        assert!(rep.max_integer_sample_to_beat_to_sample_error <= 0.500_001);
    }
}

#[test]
fn test_controller_seek_modes_and_span_delta() {
    let map = build_mixed_tempo_map(SampleRatePreset::Hz96000);
    let mut ctrl = match PlayheadTempoController::new(map) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let s1 = match ctrl.seek_to_bar_beat_tick(BarBeatTick {
        bar: 3,
        beat_in_bar: 2,
        tick: 480,
    }) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(
        s1.bar_beat_tick,
        BarBeatTick {
            bar: 3,
            beat_in_bar: 2,
            tick: 480
        }
    );
    let s2 = match ctrl.seek_to_sample_index(s1.sample_position.sample_index) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(
        (s2.sample_position.exact_samples - (s1.sample_position.sample_index as f64)).abs()
            < 1.0e-6
    );

    let span = ctrl
        .sample_span_between_beats(4.0, 20.0)
        .ok()
        .map_or(0.0, |v| v);
    assert!(span > 0.0);
    assert_eq!(SamplePosition::from_integer(1024).sample_index, 1024);
}

#[test]
fn test_fingerprint_determinism_and_wall_clock_switch_mode() {
    let m1 = build_mixed_tempo_map(SampleRatePreset::Hz48000);
    let m2 = build_mixed_tempo_map(SampleRatePreset::Hz48000);
    let m3 = build_mixed_tempo_map(SampleRatePreset::Hz96000);
    assert_eq!(m1.fingerprint(), m2.fingerprint());
    assert_ne!(m1.fingerprint(), m3.fingerprint());

    let mut ctrl = match PlayheadTempoController::new(m1) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(ctrl.seek_to_beat(23.25).is_ok());
    let rep = match ctrl.switch_sample_rate(
        SampleRatePreset::Custom(176_400),
        SampleRateAnchorMode::WallClockSecondsLocked,
    ) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(rep.zero_drift_verified);
    assert_eq!(ctrl.map().sample_rate_hz(), 176_400);
}

#[test]
fn test_validation_errors_are_simplified_chinese() {
    let ts = unreachable_fallback_ts();
    let cases: Vec<Result<TempoRampSampleMap, TempoMapError>> = vec![
        TempoRampSampleMap::build(
            vec![],
            SampleRatePreset::Hz48000,
            ts.clone(),
            TempoRangePolicy::default(),
            NewtonSolverConfig::default(),
        ),
        TempoRampSampleMap::build(
            vec![TempoNode::new(1.0, 120.0, TempoRampCurve::StepConstant)],
            SampleRatePreset::Hz48000,
            ts.clone(),
            TempoRangePolicy::default(),
            NewtonSolverConfig::default(),
        ),
        TempoRampSampleMap::build(
            vec![
                TempoNode::new(0.0, 120.0, TempoRampCurve::Linear),
                TempoNode::new(0.0, 140.0, TempoRampCurve::StepConstant),
            ],
            SampleRatePreset::Hz48000,
            ts.clone(),
            TempoRangePolicy::default(),
            NewtonSolverConfig::default(),
        ),
        TempoRampSampleMap::build(
            vec![TempoNode::new(0.0, 0.2, TempoRampCurve::StepConstant)],
            SampleRatePreset::Hz48000,
            ts.clone(),
            TempoRangePolicy::default(),
            NewtonSolverConfig::default(),
        ),
        TempoRampSampleMap::build(
            vec![TempoNode::new(
                0.0,
                120.0,
                TempoRampCurve::SCurve { tension: 1.5 },
            )],
            SampleRatePreset::Hz48000,
            ts.clone(),
            TempoRangePolicy::default(),
            NewtonSolverConfig::default(),
        ),
        TempoRampSampleMap::build(
            vec![TempoNode::new(0.0, 120.0, TempoRampCurve::StepConstant)],
            SampleRatePreset::Custom(1000),
            ts,
            TempoRangePolicy::default(),
            NewtonSolverConfig::default(),
        ),
    ];
    for res in cases {
        match res {
            Ok(_) => assert!(false, "应当返回错误"),
            Err(err) => {
                let msg = err.to_string();
                assert!(!msg.is_empty());
                assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
            }
        }
    }
    assert!(TimeSignatureEvent::new(1, 4, 3).is_err());
    assert!(TimeSignatureMap::common_time(8).is_err());
    assert!(SamplePosition::from_fractional(-5.0).is_err());
}
