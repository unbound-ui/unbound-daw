use super::*;

fn must_ok<T, E: std::fmt::Display>(result: Result<T, E>) -> Option<T> {
    match result {
        Ok(value) => Some(value),
        Err(err) => {
            assert_eq!("预期成功", format!("实际失败: {err}"));
            None
        }
    }
}

fn must_err<T: std::fmt::Debug, E>(result: Result<T, E>) -> Option<E> {
    match result {
        Ok(value) => {
            assert_eq!("预期失败", format!("实际成功: {value:?}"));
            None
        }
        Err(err) => Some(err),
    }
}

fn assert_close(actual: f64, expected: f64, tolerance: f64) {
    let diff = (actual - expected).abs();
    assert!(
        diff <= tolerance,
        "数值偏差超限：实际={actual}，预期={expected}，偏差={diff}，容差={tolerance}"
    );
}

#[test]
fn hold_constant_tempo_matches_analytical_solution() {
    assert_eq!(default_ppq(), 960);
    assert_close(min_bpm(), 20.0, 1e-12);
    assert_close(max_bpm(), 400.0, 1e-12);

    let Some(map) = must_ok(TempoMap::constant(960, 120.0)) else {
        return;
    };
    assert_eq!(map.ppq(), 960);
    assert_eq!(map.nodes().len(), 1);
    assert!(map.segments().is_empty());

    let Some(t0) = must_ok(map.tick_to_seconds(0.0)) else {
        return;
    };
    let Some(t1) = must_ok(map.tick_to_seconds(960.0)) else {
        return;
    };
    let Some(t4) = must_ok(map.tick_to_seconds(3840.0)) else {
        return;
    };
    assert_close(t0, 0.0, 1e-15);
    assert_close(t1, 0.5, 1e-15);
    assert_close(t4, 2.0, 1e-15);

    let Some(rt_tick) = must_ok(map.seconds_to_tick(2.0)) else {
        return;
    };
    assert_close(rt_tick, 3840.0, 1e-9);

    let Some(piecewise_hold) = must_ok(TempoMap::new(
        480,
        vec![
            TempoNode::new(0, 60.0, TempoCurveKind::Hold),
            TempoNode::new(960, 120.0, TempoCurveKind::Hold),
            TempoNode::new(1920, 240.0, TempoCurveKind::Hold),
        ],
    )) else {
        return;
    };

    let Some(s_at_960) = must_ok(piecewise_hold.tick_to_seconds(960.0)) else {
        return;
    };
    let Some(s_at_1920) = must_ok(piecewise_hold.tick_to_seconds(1920.0)) else {
        return;
    };
    let Some(s_at_2400) = must_ok(piecewise_hold.tick_to_seconds(2400.0)) else {
        return;
    };
    assert_close(s_at_960, 2.0, 1e-12);
    assert_close(s_at_1920, 3.0, 1e-12);
    assert_close(s_at_2400, 3.25, 1e-12);

    let Some(inv_2400) = must_ok(piecewise_hold.seconds_to_tick(3.25)) else {
        return;
    };
    assert_close(inv_2400, 2400.0, 1e-9);
}

#[test]
fn linear_ramp_accelerando_and_ritardando_match_closed_form() {
    let Some(accel) = must_ok(TempoMap::with_default_ppq(vec![
        TempoNode::new(0, 60.0, TempoCurveKind::LinearRamp),
        TempoNode::new(960, 120.0, TempoCurveKind::Hold),
    ])) else {
        return;
    };
    let expected_end = 2.0_f64.ln();
    let Some(actual_end) = must_ok(accel.tick_to_seconds(960.0)) else {
        return;
    };
    assert_close(actual_end, expected_end, 1e-12);

    let expected_mid = 1.5_f64.ln();
    let Some(actual_mid) = must_ok(accel.tick_to_seconds(480.0)) else {
        return;
    };
    assert_close(actual_mid, expected_mid, 1e-12);

    let Some(ritard) = must_ok(TempoMap::with_default_ppq(vec![
        TempoNode::new(0, 120.0, TempoCurveKind::LinearRamp),
        TempoNode::new(960, 60.0, TempoCurveKind::Hold),
    ])) else {
        return;
    };
    let Some(ritard_end) = must_ok(ritard.tick_to_seconds(960.0)) else {
        return;
    };
    assert_close(ritard_end, expected_end, 1e-12);

    let Some(nearly_flat) = must_ok(TempoMap::with_default_ppq(vec![
        TempoNode::new(0, 120.0, TempoCurveKind::LinearRamp),
        TempoNode::new(960, 120.0 + 1e-10, TempoCurveKind::Hold),
    ])) else {
        return;
    };
    let Some(flat_end) = must_ok(nearly_flat.tick_to_seconds(960.0)) else {
        return;
    };
    assert_close(flat_end, 0.5, 1e-10);
}

#[test]
fn exponential_ramp_matches_closed_form_and_is_strictly_monotonic() {
    let Some(exp_accel) = must_ok(TempoMap::with_default_ppq(vec![
        TempoNode::new(0, 60.0, TempoCurveKind::ExponentialRamp),
        TempoNode::new(960, 120.0, TempoCurveKind::Hold),
    ])) else {
        return;
    };
    let expected_exp = 1.0 / (2.0 * 2.0_f64.ln());
    let Some(actual_exp) = must_ok(exp_accel.tick_to_seconds(960.0)) else {
        return;
    };
    assert_close(actual_exp, expected_exp, 1e-12);
    assert!(actual_exp > 2.0_f64.ln());

    let Some(exp_ritard) = must_ok(TempoMap::with_default_ppq(vec![
        TempoNode::new(0, 120.0, TempoCurveKind::ExponentialRamp),
        TempoNode::new(960, 60.0, TempoCurveKind::Hold),
    ])) else {
        return;
    };
    let Some(ritard_exp) = must_ok(exp_ritard.tick_to_seconds(960.0)) else {
        return;
    };
    assert_close(ritard_exp, expected_exp, 1e-12);

    let Some(nearly_flat) = must_ok(TempoMap::with_default_ppq(vec![
        TempoNode::new(0, 120.0, TempoCurveKind::ExponentialRamp),
        TempoNode::new(960, 120.0 + 1e-10, TempoCurveKind::Hold),
    ])) else {
        return;
    };
    let Some(flat_end) = must_ok(nearly_flat.tick_to_seconds(960.0)) else {
        return;
    };
    assert_close(flat_end, 0.5, 1e-10);

    let mut previous_sec = -1.0;
    for step in 0..=160 {
        let tick = step as f64 * 12.0;
        let Some(sec) = must_ok(exp_accel.tick_to_seconds(tick)) else {
            return;
        };
        assert!(sec > previous_sec);
        let Some(recovered_tick) = must_ok(exp_accel.seconds_to_tick(sec)) else {
            return;
        };
        let Some(recovered_sec) = must_ok(exp_accel.tick_to_seconds(recovered_tick)) else {
            return;
        };
        assert_close(recovered_sec, sec, 1e-6);
        assert_close(recovered_tick, tick, 1e-6);
        previous_sec = sec;
    }
}

#[test]
fn mixed_segments_preserve_boundary_continuity_and_roundtrip_accuracy() {
    let Some(map) = must_ok(TempoMap::with_default_ppq(vec![
        TempoNode::new(0, 90.0, TempoCurveKind::Hold),
        TempoNode::new(1920, 90.0, TempoCurveKind::LinearRamp),
        TempoNode::new(3840, 150.0, TempoCurveKind::ExponentialRamp),
        TempoNode::new(5760, 75.0, TempoCurveKind::LinearRamp),
        TempoNode::new(7680, 120.0, TempoCurveKind::Hold),
    ])) else {
        return;
    };

    assert_eq!(map.segments().len(), 4);
    assert_eq!(map.total_mapped_ticks(), 7680);

    for pair in map.segments().windows(2) {
        assert_eq!(pair[0].end_tick, pair[1].start_tick);
        assert_close(pair[0].end_seconds, pair[1].start_seconds, 1e-15);
    }

    for boundary in [1920.0, 3840.0, 5760.0, 7680.0] {
        let Some(before) = must_ok(map.tick_to_seconds(boundary - 1e-6)) else {
            return;
        };
        let Some(exact) = must_ok(map.tick_to_seconds(boundary)) else {
            return;
        };
        let Some(after) = must_ok(map.tick_to_seconds(boundary + 1e-6)) else {
            return;
        };
        assert!(before < exact);
        assert!(exact < after);
        assert!((exact - before) < 1e-6);
        assert!((after - exact) < 1e-6);
    }

    let mut last_seconds = -1.0;
    for step in 0..=200 {
        let tick = step as f64 * 48.0;
        let Some(seconds) = must_ok(map.tick_to_seconds(tick)) else {
            return;
        };
        assert!(seconds > last_seconds);
        let Some(rt_tick) = must_ok(map.seconds_to_tick(seconds)) else {
            return;
        };
        let Some(rt_seconds) = must_ok(map.tick_to_seconds(rt_tick)) else {
            return;
        };
        assert_close(rt_seconds, seconds, 1e-6);
        assert_close(rt_tick, tick, 1e-5);
        last_seconds = seconds;
    }

    let total_sec = map.total_mapped_seconds();
    for step in 0..=100 {
        let sec = (step as f64 / 100.0) * (total_sec + 2.5);
        let Some(tick) = must_ok(map.seconds_to_tick(sec)) else {
            return;
        };
        let Some(rt_sec) = must_ok(map.tick_to_seconds(tick)) else {
            return;
        };
        assert_close(rt_sec, sec, 1e-6);
    }
}

#[test]
fn sample_conversion_and_frame_index_roundtrip_at_standard_rates() {
    let Some(map) = must_ok(TempoMap::with_default_ppq(vec![
        TempoNode::new(0, 120.0, TempoCurveKind::LinearRamp),
        TempoNode::new(1920, 180.0, TempoCurveKind::ExponentialRamp),
        TempoNode::new(3840, 100.0, TempoCurveKind::Hold),
    ])) else {
        return;
    };

    for sample_rate in [44_100.0, 48_000.0, 96_000.0] {
        for tick in [0.0, 480.0, 1920.0, 2880.0, 3840.0, 5200.0] {
            let Some(samples) = must_ok(map.tick_to_samples(tick, sample_rate)) else {
                return;
            };
            let Some(rt_tick) = must_ok(map.samples_to_tick(samples, sample_rate)) else {
                return;
            };
            let Some(rt_sec) = must_ok(map.tick_to_seconds(rt_tick)) else {
                return;
            };
            let Some(orig_sec) = must_ok(map.tick_to_seconds(tick)) else {
                return;
            };
            assert_close(rt_sec, orig_sec, 1e-6);

            let Some(frame) = must_ok(map.tick_to_sample_frame(tick, sample_rate)) else {
                return;
            };
            assert_eq!(frame, samples.round() as u64);
        }
    }
}

#[test]
fn beat_helpers_and_bpm_queries_are_consistent() {
    let Some(map) = must_ok(TempoMap::with_default_ppq(vec![
        TempoNode::new(0, 60.0, TempoCurveKind::LinearRamp),
        TempoNode::new(1920, 120.0, TempoCurveKind::ExponentialRamp),
        TempoNode::new(3840, 240.0, TempoCurveKind::Hold),
    ])) else {
        return;
    };

    let Some(bpm_mid_linear) = must_ok(map.bpm_at_tick(960.0)) else {
        return;
    };
    assert_close(bpm_mid_linear, 90.0, 1e-12);

    let Some(bpm_mid_exp) = must_ok(map.bpm_at_tick(2880.0)) else {
        return;
    };
    assert_close(bpm_mid_exp, 120.0 * 2.0_f64.sqrt(), 1e-12);

    let Some(sec_at_3_beats) = must_ok(map.beat_to_seconds(3.0)) else {
        return;
    };
    let Some(rt_beat) = must_ok(map.seconds_to_beat(sec_at_3_beats)) else {
        return;
    };
    assert_close(rt_beat, 3.0, 1e-9);

    let Some(bpm_at_sec) = must_ok(map.bpm_at_seconds(sec_at_3_beats)) else {
        return;
    };
    assert_close(bpm_at_sec, bpm_mid_exp, 1e-9);
}

#[test]
fn rejects_invalid_ppq_and_unordered_or_missing_origin_nodes() {
    let Some(err_ppq) = must_err(TempoMap::constant(0, 120.0)) else {
        return;
    };
    assert_eq!(err_ppq, TempoMapError::InvalidPpq { ppq: 0 });

    let Some(err_empty) = must_err(TempoMap::with_default_ppq(Vec::new())) else {
        return;
    };
    assert_eq!(err_empty, TempoMapError::EmptyTempoMap);

    let Some(err_origin) = must_err(TempoMap::with_default_ppq(vec![TempoNode::new(
        960,
        120.0,
        TempoCurveKind::Hold,
    )])) else {
        return;
    };
    assert_eq!(
        err_origin,
        TempoMapError::MissingOriginNode { first_tick: 960 }
    );

    let Some(err_dup) = must_err(TempoMap::with_default_ppq(vec![
        TempoNode::new(0, 120.0, TempoCurveKind::Hold),
        TempoNode::new(960, 130.0, TempoCurveKind::Hold),
        TempoNode::new(960, 140.0, TempoCurveKind::Hold),
    ])) else {
        return;
    };
    assert_eq!(
        err_dup,
        TempoMapError::NonIncreasingNodeTick {
            index: 2,
            previous_tick: 960,
            current_tick: 960,
        }
    );

    let Some(err_desc) = must_err(TempoMap::with_default_ppq(vec![
        TempoNode::new(0, 120.0, TempoCurveKind::Hold),
        TempoNode::new(1920, 130.0, TempoCurveKind::Hold),
        TempoNode::new(960, 140.0, TempoCurveKind::Hold),
    ])) else {
        return;
    };
    assert_eq!(
        err_desc,
        TempoMapError::NonIncreasingNodeTick {
            index: 2,
            previous_tick: 1920,
            current_tick: 960,
        }
    );
}

#[test]
fn rejects_invalid_bpm_and_non_finite_or_negative_inputs() {
    let Some(err_low) = must_err(TempoMap::constant(960, 19.999)) else {
        return;
    };
    assert!(matches!(err_low, TempoMapError::BpmOutOfRange { .. }));

    let Some(err_high) = must_err(TempoMap::constant(960, 400.001)) else {
        return;
    };
    assert!(matches!(err_high, TempoMapError::BpmOutOfRange { .. }));

    let Some(err_nan) = must_err(TempoMap::constant(960, f64::NAN)) else {
        return;
    };
    assert!(matches!(err_nan, TempoMapError::NonFiniteValue { .. }));

    let Some(err_inf) = must_err(TempoMap::constant(960, f64::INFINITY)) else {
        return;
    };
    assert!(matches!(err_inf, TempoMapError::NonFiniteValue { .. }));

    let Some(map) = must_ok(TempoMap::constant(960, 120.0)) else {
        return;
    };

    assert!(matches!(
        map.tick_to_seconds(-1.0),
        Err(TempoMapError::NegativeTick { .. })
    ));
    assert!(matches!(
        map.tick_to_seconds(f64::NAN),
        Err(TempoMapError::NonFiniteValue { .. })
    ));
    assert!(matches!(
        map.tick_to_seconds(f64::INFINITY),
        Err(TempoMapError::NonFiniteValue { .. })
    ));
    assert!(matches!(
        map.seconds_to_tick(-0.1),
        Err(TempoMapError::NegativeSeconds { .. })
    ));
    assert!(matches!(
        map.seconds_to_tick(f64::NAN),
        Err(TempoMapError::NonFiniteValue { .. })
    ));
    assert!(matches!(
        map.tick_to_samples(960.0, 0.0),
        Err(TempoMapError::InvalidSampleRate { .. })
    ));
    assert!(matches!(
        map.tick_to_samples(960.0, -48_000.0),
        Err(TempoMapError::InvalidSampleRate { .. })
    ));
    assert!(matches!(
        map.tick_to_samples(960.0, f64::NAN),
        Err(TempoMapError::NonFiniteValue { .. })
    ));
    assert!(matches!(
        map.samples_to_tick(-10.0, 48_000.0),
        Err(TempoMapError::NegativeSamples { .. })
    ));
    assert!(matches!(
        map.samples_to_tick(f64::INFINITY, 48_000.0),
        Err(TempoMapError::NonFiniteValue { .. })
    ));
    assert!(matches!(
        map.beat_to_seconds(-0.5),
        Err(TempoMapError::NegativeBeat { .. })
    ));
    assert!(matches!(
        map.tick_to_seconds(1e308),
        Err(TempoMapError::NumericOverflow { .. })
    ));
}

#[test]
fn error_display_messages_are_simplified_chinese() {
    let errors = [
        TempoMapError::InvalidPpq { ppq: 0 },
        TempoMapError::EmptyTempoMap,
        TempoMapError::MissingOriginNode { first_tick: 120 },
        TempoMapError::NonIncreasingNodeTick {
            index: 1,
            previous_tick: 960,
            current_tick: 480,
        },
        TempoMapError::NonFiniteValue {
            field: "每分钟拍数",
        },
        TempoMapError::BpmOutOfRange {
            index: 0,
            bpm: 500.0,
            min_bpm: 20.0,
            max_bpm: 400.0,
        },
        TempoMapError::NegativeTick { tick: -1.0 },
        TempoMapError::NegativeSeconds { seconds: -0.5 },
        TempoMapError::NegativeSamples { samples: -4.0 },
        TempoMapError::NegativeBeat { beat: -2.0 },
        TempoMapError::InvalidSampleRate {
            sample_rate_hz: 0.0,
        },
        TempoMapError::NumericOverflow {
            operation: "脉冲转秒",
        },
    ];

    for err in errors {
        let text = err.to_string();
        assert!(!text.is_empty());
        assert!(
            text.chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch)),
            "错误文案缺少简体中文字符: {text}"
        );
    }
}
