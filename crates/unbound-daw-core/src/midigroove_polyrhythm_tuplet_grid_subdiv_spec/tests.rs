use super::*;

#[test]
fn test_polyrhythm_presets_and_reduction() {
    let r32 = PolyrhythmRatio::three_over_two();
    assert!(r32.is_coprime());
    assert_eq!(r32.label(), "3:2");
    assert_eq!(r32.minimum_exact_ppq_factor(960).ok(), Some(1));

    let r54 = PolyrhythmRatio::five_over_four();
    assert!(r54.is_coprime());
    assert_eq!(r54.minimum_exact_ppq_factor(960).ok(), Some(1));

    let r74 = PolyrhythmRatio::seven_over_four();
    assert!(r74.is_coprime());
    assert_eq!(r74.minimum_exact_ppq_factor(960).ok(), Some(7));

    let r64 = PolyrhythmRatio::new(6, 4).ok();
    assert!(r64.is_some());
    if let Some(r) = r64 {
        assert!(!r.is_coprime());
        assert_eq!(r.reduced(), r32);
    }
}

#[test]
fn test_span_closure_for_compensating_strategies() {
    let strategies = [
        CompensationStrategy::BresenhamAccumulator,
        CompensationStrategy::FirstHeavyRemainder,
        CompensationStrategy::LastHeavyRemainder,
        CompensationStrategy::SymmetricSpread,
        CompensationStrategy::MinimumVariance,
    ];
    let ratio = PolyrhythmRatio::seven_over_four();
    for strategy in strategies {
        let grid = build_compensated_grid("sept", ratio, 3840, strategy, None);
        assert!(grid.is_ok());
        if let Ok(g) = grid {
            assert_eq!(g.stats.actual_total_ticks, 3840);
            assert_eq!(g.stats.span_closure_error_ticks, 0);
            assert!(g.stats.is_exact_closure());
        }
    }
}

#[test]
fn test_truncate_drift_vs_bresenham_zero_drift() {
    let ratio = PolyrhythmRatio::seven_over_four();
    let span = 1000_u64;
    let trunc = build_compensated_grid("v", ratio, span, CompensationStrategy::Truncate, None);
    let bres = build_compensated_grid(
        "v",
        ratio,
        span,
        CompensationStrategy::BresenhamAccumulator,
        None,
    );
    assert!(trunc.is_ok());
    assert!(bres.is_ok());
    if let (Ok(t), Ok(b)) = (trunc, bres) {
        assert!(t.stats.span_closure_error_ticks < 0);
        assert_eq!(b.stats.span_closure_error_ticks, 0);
        assert!(b.stats.max_abs_error_micro_ticks <= 1_000_000);
    }
}

#[test]
fn test_multi_bar_phase_carry_prevents_drift() {
    let ratio = PolyrhythmRatio::seven_over_four();
    let bar_span = 1000_u64;
    let bars = 16_u64;
    let steps = build_multi_bar_compensated_grid(
        "sept",
        ratio,
        bar_span,
        bars,
        CompensationStrategy::BresenhamAccumulator,
    );
    assert!(steps.is_ok());
    if let Ok(list) = steps {
        assert_eq!(list.len(), 112);
        let total: u64 = list.iter().map(|s| s.duration_ticks).sum();
        assert_eq!(total, bar_span * bars);
        for s in &list {
            assert!(s.cumulative_drift_micro_ticks.unsigned_abs() <= 1_000_000);
        }
    }
}

#[test]
fn test_nested_tuplet_subdivision_weights() {
    let leaf = TupletSubdivNode::leaf(PolyrhythmRatio::three_over_two());
    let root = TupletSubdivNode::with_children(
        PolyrhythmRatio::new(2, 1)
            .ok()
            .unwrap_or(PolyrhythmRatio::three_over_two()),
        vec![leaf.clone(), leaf],
    );
    assert_eq!(root.depth(), 2);
    let weights = root.flatten_step_ratios();
    assert!(weights.is_ok());
    if let Ok(ws) = weights {
        assert_eq!(ws.len(), 6);
        let mut sum = RationalTick::from_integer(0);
        for w in ws {
            if let Ok(next) = sum.checked_add(w) {
                sum = next;
            }
        }
        assert_eq!(sum, RationalTick::from_integer(1));
    }
}

#[test]
fn test_spec_codec_roundtrip_and_fingerprint() {
    let spec = PolyrhythmGridSpec::preset_seven_over_four();
    let encoded = encode_spec_text(&spec);
    assert!(encoded.is_ok());
    if let Ok(text) = encoded {
        let decoded = decode_spec_text(&text);
        assert!(decoded.is_ok());
        if let Ok(parsed) = decoded {
            assert_eq!(parsed, spec);
            assert_eq!(
                parsed.fingerprint_fnv1a64().ok(),
                spec.fingerprint_fnv1a64().ok()
            );
        }
    }
}

#[test]
fn test_coincidence_and_snap() {
    let spec = PolyrhythmGridSpec::preset_three_over_two();
    let coinc = spec.find_coincidence_ticks();
    assert!(coinc.is_ok());
    if let Ok(map) = coinc {
        assert!(map.contains_key(&0));
    }
    let grid = build_compensated_grid(
        "triplet",
        PolyrhythmRatio::three_over_two(),
        1920,
        CompensationStrategy::BresenhamAccumulator,
        None,
    );
    assert!(grid.is_ok());
    if let Ok(g) = grid {
        let full = snap_tick_to_grid(630, &g, 1000);
        assert!(full.is_ok());
        if let Ok(r) = full {
            assert_eq!(r.snapped_tick, 640);
            assert_eq!(r.delta_ticks, 10);
        }
        let half = snap_tick_to_grid(630, &g, 500);
        assert!(half.is_ok());
        if let Ok(r) = half {
            assert_eq!(r.snapped_tick, 635);
            assert_eq!(r.delta_ticks, 5);
        }
    }
}

#[test]
fn test_diagnostic_report_and_legacy_ppq() {
    let spec = PolyrhythmGridSpec::preset_five_over_four();
    let report = format_diagnostic_report(&spec, 1);
    assert!(report.is_ok());
    if let Ok(text) = report {
        assert!(text.contains("复节奏与连音网格细分补偿诊断报告"));
        assert!(text.contains("达标"));
    }
    assert_eq!(normalize_legacy_tick(240, 480).ok(), Some(480));
    assert_eq!(normalize_legacy_tick(-120, 480).ok(), Some(-240));
    let stats = compare_strategies("q", PolyrhythmRatio::five_over_four(), 1001);
    assert!(stats.is_ok());
    if let Ok(list) = stats {
        assert_eq!(list.len(), 7);
    }
}

#[test]
fn test_error_messages_chinese_and_validation() {
    let bad = PolyrhythmRatio::new(0, 4);
    assert!(bad.is_err());
    if let Err(err) = bad {
        assert!(err.to_string().contains("无效的复节奏比例"));
    }
    let bad_ppq = normalize_legacy_tick(10, 0);
    assert!(bad_ppq.is_err());
    if let Err(err) = bad_ppq {
        assert!(err.to_string().contains("无效的 PPQ"));
    }
    let bad_spec = PolyrhythmGridSpec {
        spec_id: "empty".to_string(),
        ppq: 960,
        span_ticks: 960,
        voices: Vec::new(),
    };
    assert!(bad_spec.validate().is_err());
}
