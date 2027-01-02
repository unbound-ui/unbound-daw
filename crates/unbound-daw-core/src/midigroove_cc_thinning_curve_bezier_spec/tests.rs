use super::{
    BezierSegment, CcBitDepth, CcEvent, CcSpecError, ResampleConfig, Split14BitPair,
    ThinningConfig, ThinningMode, apply_step_clamp_batch, build_cc_summary, combine_14bit,
    decode_14bit_events, deduplicate_same_tick_last, encode_14bit_events, resample_bezier_chain,
    resample_bezier_segment, split_14bit, thin_cc_events,
};

#[test]
fn bit_depth_clamp_and_quantize_round_trip() {
    assert_eq!(CcBitDepth::Bit7.max_value(), 127);
    assert_eq!(CcBitDepth::Bit14.max_value(), 16383);
    assert_eq!(CcBitDepth::Bit7.clamp_int(-10), 0);
    assert_eq!(CcBitDepth::Bit7.clamp_int(200), 127);
    assert_eq!(CcBitDepth::Bit14.clamp_int(-1), 0);
    assert_eq!(CcBitDepth::Bit14.clamp_int(20000), 16383);

    assert_eq!(CcBitDepth::Bit7.clamp_float(63.6), Ok(64));
    assert_eq!(CcBitDepth::Bit7.clamp_float(999.0), Ok(127));
    assert!(matches!(
        CcBitDepth::Bit7.clamp_float(f64::NAN),
        Err(CcSpecError::InvalidValue(_))
    ));

    assert_eq!(CcBitDepth::Bit7.quantize_step(13, 4), Ok(12));
    assert_eq!(CcBitDepth::Bit7.quantize_step(14, 4), Ok(16));
    assert_eq!(CcBitDepth::Bit7.quantize_step(126, 8), Ok(127));
    assert!(matches!(
        CcBitDepth::Bit7.quantize_step(10, 0),
        Err(CcSpecError::InvalidQuantizeStep(0))
    ));

    assert_eq!(CcBitDepth::Bit7.scale_to(0, CcBitDepth::Bit14), 0);
    assert_eq!(CcBitDepth::Bit7.scale_to(127, CcBitDepth::Bit14), 16383);
    assert_eq!(CcBitDepth::Bit14.scale_to(0, CcBitDepth::Bit7), 0);
    assert_eq!(CcBitDepth::Bit14.scale_to(16383, CcBitDepth::Bit7), 127);
}

#[test]
fn split_and_combine_14bit_boundaries() {
    for v in [0_u16, 1, 127, 128, 8192, 16382, 16383] {
        let (msb, lsb) = split_14bit(v);
        assert!(msb <= 127 && lsb <= 127);
        assert_eq!(combine_14bit(msb, lsb), Ok(v));
    }
    let (msb, lsb) = split_14bit(20000);
    assert_eq!(combine_14bit(msb, lsb), Ok(16383));
    assert!(matches!(
        combine_14bit(128, 0),
        Err(CcSpecError::InvalidMsbLsb { msb: 128, lsb: 0 })
    ));
}

#[test]
fn bezier_linear_and_ease_evaluation() {
    let seg = BezierSegment::linear(0, 0.0, 480, 127.0);
    assert!(seg.is_ok());
    if let Ok(s) = seg {
        assert_eq!(s.eval_clamped_at_tick(0, CcBitDepth::Bit7), Ok(0));
        assert_eq!(s.eval_clamped_at_tick(240, CcBitDepth::Bit7), Ok(64));
        assert_eq!(s.eval_clamped_at_tick(480, CcBitDepth::Bit7), Ok(127));
    }

    let ease = BezierSegment::ease_in_out(100, 0.0, 500, 100.0);
    assert!(ease.is_ok());
    if let Ok(s) = ease {
        let q1 = s.eval_value_at_tick(200);
        let q2 = s.eval_value_at_tick(300);
        let q3 = s.eval_value_at_tick(400);
        assert!(q1.is_ok() && q2.is_ok() && q3.is_ok());
        if let (Ok(v1), Ok(v2), Ok(v3)) = (q1, q2, q3) {
            assert!(v1 < 25.0);
            assert!((v2 - 50.0).abs() < 1.0);
            assert!(v3 > 75.0);
        }
    }
}

#[test]
fn bezier_validation_rejects_invalid_inputs() {
    assert!(matches!(
        BezierSegment::linear(200, 0.0, 100, 127.0),
        Err(CcSpecError::InvalidTickRange {
            start: 200,
            end: 100
        })
    ));
    assert!(matches!(
        BezierSegment::from_normalized_handles(0, 0.0, 100, 127.0, 0.8, 10.0, 0.2, 50.0),
        Err(CcSpecError::NonMonotonicBezierTick { index: 0 })
    ));
    assert!(matches!(
        BezierSegment::from_normalized_handles(0, 0.0, 100, 127.0, -0.1, 10.0, 0.5, 50.0),
        Err(CcSpecError::InvalidControlParam(_))
    ));
    assert!(matches!(
        BezierSegment::from_normalized_handles(0, 0.0, 100, f64::INFINITY, 0.3, 10.0, 0.6, 50.0),
        Err(CcSpecError::InvalidValue(_))
    ));
}

#[test]
fn resample_segment_includes_unaligned_tail_and_quantizes() {
    let seg_res = BezierSegment::linear(0, 0.0, 250, 127.0);
    assert!(seg_res.is_ok());
    if let Ok(seg) = seg_res {
        let mut cfg = ResampleConfig::new(0, 1, CcBitDepth::Bit7, 100);
        cfg.quantize_step = 4;
        let out = resample_bezier_segment(&seg, &cfg);
        assert!(out.is_ok());
        if let Ok(events) = out {
            assert_eq!(events.len(), 4);
            assert_eq!(events[0].tick, 0);
            assert_eq!(events[1].tick, 100);
            assert_eq!(events[2].tick, 200);
            assert_eq!(events[3].tick, 250);
            for e in &events {
                assert!(e.value <= 127);
                assert!(e.value % 4 == 0 || e.value == 127);
            }
        }
    }
}

#[test]
fn resample_chain_deduplicates_shared_boundary() {
    let s1 = BezierSegment::linear(0, 0.0, 240, 127.0);
    let s2 = BezierSegment::linear(240, 64.0, 480, 0.0);
    assert!(s1.is_ok() && s2.is_ok());
    if let (Ok(a), Ok(b)) = (s1, s2) {
        let cfg = ResampleConfig::new(2, 74, CcBitDepth::Bit7, 120);
        let out = resample_bezier_chain(&[a, b], &cfg);
        assert!(out.is_ok());
        if let Ok(events) = out {
            assert_eq!(events.len(), 5);
            assert_eq!(events[2].tick, 240);
            assert_eq!(events[2].value, 64);
            assert_eq!(events[4].tick, 480);
            assert_eq!(events[4].value, 0);
        }
    }
}

#[test]
fn thinning_consecutive_duplicate_and_extrema() {
    let raw = [
        CcEvent {
            tick: 0,
            channel: 0,
            controller: 1,
            value: 10,
            depth: CcBitDepth::Bit7,
        },
        CcEvent {
            tick: 10,
            channel: 0,
            controller: 1,
            value: 10,
            depth: CcBitDepth::Bit7,
        },
        CcEvent {
            tick: 20,
            channel: 0,
            controller: 1,
            value: 100,
            depth: CcBitDepth::Bit7,
        },
        CcEvent {
            tick: 30,
            channel: 0,
            controller: 1,
            value: 100,
            depth: CcBitDepth::Bit7,
        },
        CcEvent {
            tick: 40,
            channel: 0,
            controller: 1,
            value: 20,
            depth: CcBitDepth::Bit7,
        },
    ];
    let cfg = ThinningConfig::new(ThinningMode::ConsecutiveDuplicate, 0.0);
    let res = thin_cc_events(&raw, &cfg);
    assert!(res.is_ok());
    if let Ok((kept, stats)) = res {
        assert_eq!(stats.input_count, 5);
        assert_eq!(stats.output_count, 3);
        assert_eq!(stats.removed_count, 2);
        assert_eq!(
            kept.iter().map(|e| e.value).collect::<Vec<_>>(),
            vec![10, 100, 20]
        );
    }
}

#[test]
fn thinning_linear_tolerance_and_rdp_on_ramp() {
    let mut ramp = Vec::new();
    for i in 0..=10 {
        ramp.push(CcEvent {
            tick: i * 100,
            channel: 1,
            controller: 11,
            value: (i * 10) as u16,
            depth: CcBitDepth::Bit7,
        });
    }
    for mode in [
        ThinningMode::LinearTolerance,
        ThinningMode::RamerDouglasPeucker,
    ] {
        let cfg = ThinningConfig::new(mode, 0.5);
        let res = thin_cc_events(&ramp, &cfg);
        assert!(res.is_ok());
        if let Ok((kept, stats)) = res {
            assert_eq!(kept.len(), 2);
            assert_eq!(kept[0].tick, 0);
            assert_eq!(kept[1].tick, 1000);
            assert_eq!(stats.removed_count, 9);
            assert!(stats.max_abs_error <= 0.5);
        }
    }
}

#[test]
fn thinning_rdp_preserves_sharp_peak_and_separates_controllers() {
    let events = [
        CcEvent {
            tick: 0,
            channel: 0,
            controller: 1,
            value: 0,
            depth: CcBitDepth::Bit7,
        },
        CcEvent {
            tick: 100,
            channel: 0,
            controller: 1,
            value: 50,
            depth: CcBitDepth::Bit7,
        },
        CcEvent {
            tick: 200,
            channel: 0,
            controller: 1,
            value: 127,
            depth: CcBitDepth::Bit7,
        },
        CcEvent {
            tick: 300,
            channel: 0,
            controller: 1,
            value: 0,
            depth: CcBitDepth::Bit7,
        },
        CcEvent {
            tick: 0,
            channel: 0,
            controller: 11,
            value: 64,
            depth: CcBitDepth::Bit7,
        },
        CcEvent {
            tick: 300,
            channel: 0,
            controller: 11,
            value: 64,
            depth: CcBitDepth::Bit7,
        },
    ];
    let cfg = ThinningConfig::new(ThinningMode::RamerDouglasPeucker, 2.0);
    let res = thin_cc_events(&events, &cfg);
    assert!(res.is_ok());
    if let Ok((kept, stats)) = res {
        assert_eq!(stats.by_controller.get(&1), Some(&4));
        assert_eq!(stats.by_controller.get(&11), Some(&2));
        let summary = build_cc_summary(&kept);
        assert_eq!(summary.get(&(0, 1)), Some(&4));
        assert_eq!(summary.get(&(0, 11)), Some(&2));
    }
}

#[test]
fn encode_decode_14bit_and_batch_clamp() {
    let events = [
        CcEvent {
            tick: 0,
            channel: 3,
            controller: 1,
            value: 0,
            depth: CcBitDepth::Bit7,
        },
        CcEvent {
            tick: 120,
            channel: 3,
            controller: 1,
            value: 127,
            depth: CcBitDepth::Bit7,
        },
    ];
    let pairs = encode_14bit_events(&events, 1, 33);
    assert!(pairs.is_ok());
    if let Ok(ps) = pairs {
        assert_eq!(
            ps[1],
            Split14BitPair {
                tick: 120,
                channel: 3,
                controller_msb: 1,
                controller_lsb: 33,
                msb: 127,
                lsb: 127,
            }
        );
        let decoded = decode_14bit_events(&ps);
        assert!(decoded.is_ok());
        if let Ok(d) = decoded {
            assert_eq!(d[0].value, 0);
            assert_eq!(d[1].value, 16383);
            let quantized = apply_step_clamp_batch(&d, CcBitDepth::Bit14, 128);
            assert!(quantized.is_ok());
            if let Ok(q) = quantized {
                assert_eq!(q[0].value, 0);
                assert_eq!(q[1].value, 16383);
            }
        }
    }
}

#[test]
fn deduplicate_same_tick_keeps_latest_value() {
    let events = [
        CcEvent {
            tick: 100,
            channel: 0,
            controller: 7,
            value: 50,
            depth: CcBitDepth::Bit7,
        },
        CcEvent {
            tick: 100,
            channel: 0,
            controller: 7,
            value: 90,
            depth: CcBitDepth::Bit7,
        },
        CcEvent {
            tick: 50,
            channel: 0,
            controller: 7,
            value: 10,
            depth: CcBitDepth::Bit7,
        },
    ];
    let res = deduplicate_same_tick_last(&events);
    assert!(res.is_ok());
    if let Ok(out) = res {
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].tick, 50);
        assert_eq!(out[1].tick, 100);
        assert_eq!(out[1].value, 90);
    }
}

#[test]
fn error_display_uses_chinese_messages() {
    let errs = [
        CcSpecError::InvalidChannel(16),
        CcSpecError::InvalidController(128),
        CcSpecError::InvalidSampleStep(0),
        CcSpecError::InvalidTolerance(-1.0),
        CcSpecError::EmptyPoints,
        CcSpecError::InvalidQuantizeStep(0),
    ];
    for e in errs {
        let msg = e.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
