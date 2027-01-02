use super::*;

#[test]
fn canonical_960_ppq_supports_exact_3_against_4_and_5_against_4() {
    let config = PolyrhythmGridConfig {
        ppq: canonical_ppq(),
        max_lcm_divisions: default_max_lcm_divisions(),
        max_rounding_error_milliticks: 0,
        rounding_policy: TickRoundingPolicy::StrictExact,
        require_closed_cycle: true,
    };
    let layers = vec![
        PolyrhythmLayerSpec {
            layer_id: String::from("triplet_8th"),
            tuplet: TupletRatio::triplet(2),
            cycle_beats: 1,
            phase_offset_ticks: 0,
        },
        PolyrhythmLayerSpec {
            layer_id: String::from("straight_16th"),
            tuplet: TupletRatio::new(1, 1, 4),
            cycle_beats: 1,
            phase_offset_ticks: 0,
        },
        PolyrhythmLayerSpec {
            layer_id: String::from("quintuplet_16th"),
            tuplet: TupletRatio::quintuplet(4),
            cycle_beats: 1,
            phase_offset_ticks: 0,
        },
    ];

    let plan = match validate_and_plan_polyrhythm(&config, &layers) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "预期 960 PPQ 严格整除成功，却返回错误：{err}");
            return;
        }
    };

    assert_eq!(plan.ppq, 960);
    assert_eq!(plan.global_cycle_beats, 1);
    assert_eq!(plan.global_cycle_ticks, 960);
    assert_eq!(plan.lcm_grid_steps_per_cycle, 60);
    assert_eq!(plan.recommended_min_ppq, 60);
    assert!(plan.ppq_divides_lcm_exactly);
    assert_eq!(plan.lcm_unit_ticks_exact, Some(16));
    assert!(plan.coincident_grid_indices.contains(&0));
    assert_eq!(plan.coincident_grid_indices.len(), 1);

    let triplet_ticks =
        match collect_layer_cycle_ticks(&plan, "triplet_8th", TickRoundingPolicy::StrictExact) {
            Ok(v) => v,
            Err(err) => {
                assert!(false, "计算三连音滴答序列失败：{err}");
                return;
            }
        };
    assert_eq!(triplet_ticks, vec![0, 320, 640]);

    let quint_ticks = match collect_layer_cycle_ticks(
        &plan,
        "quintuplet_16th",
        TickRoundingPolicy::StrictExact,
    ) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "计算五连音滴答序列失败：{err}");
            return;
        }
    };
    assert_eq!(quint_ticks, vec![0, 192, 384, 576, 768]);
}

#[test]
fn septuplet_7_against_4_triggers_strict_error_and_recommends_ppq() {
    let layers = vec![
        PolyrhythmLayerSpec {
            layer_id: String::from("septuplet"),
            tuplet: TupletRatio::septuplet(4),
            cycle_beats: 1,
            phase_offset_ticks: 0,
        },
        PolyrhythmLayerSpec {
            layer_id: String::from("triplet"),
            tuplet: TupletRatio::triplet(2),
            cycle_beats: 1,
            phase_offset_ticks: 0,
        },
    ];

    let strict_cfg = PolyrhythmGridConfig {
        ppq: 960,
        rounding_policy: TickRoundingPolicy::StrictExact,
        ..PolyrhythmGridConfig::default()
    };
    let strict_res = validate_and_plan_polyrhythm(&strict_cfg, &layers);
    assert!(matches!(
        strict_res,
        Err(PolyrhythmLcmError::NonExactTickGrid { .. })
    ));
    if let Err(err) = strict_res {
        let msg = err.to_string();
        assert!(msg.contains("无法严格整除网格"));
    }

    let recommended = match recommend_ppq_for_polyrhythm(&layers, 960, 20_000) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "推荐最小公倍数 PPQ 失败：{err}");
            return;
        }
    };
    assert_eq!(recommended, 6720);

    let exact_cfg = PolyrhythmGridConfig {
        ppq: recommended,
        rounding_policy: TickRoundingPolicy::StrictExact,
        max_rounding_error_milliticks: 0,
        ..PolyrhythmGridConfig::default()
    };
    let exact_plan = match validate_and_plan_polyrhythm(&exact_cfg, &layers) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "使用推荐 PPQ=6720 规划失败：{err}");
            return;
        }
    };
    assert!(exact_plan.ppq_divides_lcm_exactly);
    assert_eq!(exact_plan.lcm_grid_steps_per_cycle, 21);
    assert_eq!(exact_plan.lcm_unit_ticks_exact, Some(320));
}

#[test]
fn nearest_rounding_mode_bounds_error_and_rejects_tight_tolerance() {
    let layers = vec![PolyrhythmLayerSpec {
        layer_id: String::from("septuplet"),
        tuplet: TupletRatio::septuplet(4),
        cycle_beats: 1,
        phase_offset_ticks: 0,
    }];

    let loose_cfg = PolyrhythmGridConfig {
        ppq: 960,
        max_rounding_error_milliticks: 500,
        rounding_policy: TickRoundingPolicy::NearestTick,
        ..PolyrhythmGridConfig::default()
    };
    let plan = match validate_and_plan_polyrhythm(&loose_cfg, &layers) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "四舍五入容差 500 毫滴答应通过：{err}");
            return;
        }
    };
    let report = match plan.layers.get("septuplet") {
        Some(r) => r,
        None => {
            assert!(false, "缺少七连音声部报告");
            return;
        }
    };
    assert!(!report.is_exact_tick_grid);
    assert_eq!(report.exact_step_ticks_num, 960);
    assert_eq!(report.exact_step_ticks_den, 7);
    assert!(report.max_rounding_error_milliticks <= 500);

    let tight_cfg = PolyrhythmGridConfig {
        ppq: 960,
        max_rounding_error_milliticks: 200,
        rounding_policy: TickRoundingPolicy::NearestTick,
        ..PolyrhythmGridConfig::default()
    };
    let tight_res = validate_and_plan_polyrhythm(&tight_cfg, &layers);
    assert!(matches!(
        tight_res,
        Err(PolyrhythmLcmError::RoundingErrorExceeded { .. })
    ));
}

#[test]
fn multi_beat_cross_rhythm_cycle_closure_and_coincident_points() {
    let config = PolyrhythmGridConfig {
        ppq: 960,
        rounding_policy: TickRoundingPolicy::StrictExact,
        max_rounding_error_milliticks: 0,
        ..PolyrhythmGridConfig::default()
    };
    let layers = vec![
        PolyrhythmLayerSpec {
            layer_id: String::from("pulse_3_over_2"),
            tuplet: TupletRatio::new(3, 2, 1),
            cycle_beats: 2,
            phase_offset_ticks: 0,
        },
        PolyrhythmLayerSpec {
            layer_id: String::from("pulse_4_over_3"),
            tuplet: TupletRatio::new(4, 3, 1),
            cycle_beats: 3,
            phase_offset_ticks: 0,
        },
    ];

    let plan = match validate_and_plan_polyrhythm(&config, &layers) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "跨拍复节奏规划失败：{err}");
            return;
        }
    };
    assert_eq!(plan.global_cycle_beats, 6);
    assert_eq!(plan.global_cycle_ticks, 5760);
    assert_eq!(plan.lcm_grid_steps_per_cycle, 72);
    assert_eq!(plan.lcm_unit_ticks_exact, Some(80));
    assert_eq!(plan.coincident_grid_indices.len(), 1);
    assert!(plan.coincident_grid_indices.contains(&0));
}

#[test]
fn audit_midi_tick_stream_detects_aligned_and_misaligned_events() {
    let config = PolyrhythmGridConfig::default();
    let layers = vec![
        PolyrhythmLayerSpec {
            layer_id: String::from("triplets"),
            tuplet: TupletRatio::triplet(2),
            cycle_beats: 1,
            phase_offset_ticks: 10,
        },
        PolyrhythmLayerSpec {
            layer_id: String::from("sixteenths"),
            tuplet: TupletRatio::new(1, 1, 4),
            cycle_beats: 1,
            phase_offset_ticks: 0,
        },
    ];

    let plan = match validate_and_plan_polyrhythm(&config, &layers) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "规划失败：{err}");
            return;
        }
    };

    let events = [
        ("triplets", 10_u64),
        ("triplets", 332_u64),
        ("triplets", 680_u64),
        ("sixteenths", 240_u64),
        ("sixteenths", 485_u64),
    ];

    let audit = match audit_midi_tick_stream(&plan, &events, 5, TickRoundingPolicy::NearestTick) {
        Ok(a) => a,
        Err(err) => {
            assert!(false, "事件流审计失败：{err}");
            return;
        }
    };

    assert_eq!(audit.total_events, 5);
    assert_eq!(audit.aligned_events, 4);
    assert_eq!(audit.misaligned_events, 1);
    assert_eq!(audit.max_abs_error_ticks, 30);
    assert_eq!(audit.per_layer_aligned.get("triplets"), Some(&2));
    assert_eq!(audit.per_layer_misaligned.get("triplets"), Some(&1));
    assert_eq!(audit.per_layer_aligned.get("sixteenths"), Some(&2));
    assert_eq!(audit.per_layer_misaligned.get("sixteenths"), None);

    assert_eq!(audit.checks[1].snapped_tick, 330);
    assert_eq!(audit.checks[1].signed_offset_ticks, 2);
    assert!(audit.checks[1].within_tolerance);

    assert_eq!(audit.checks[2].snapped_tick, 650);
    assert_eq!(audit.checks[2].signed_offset_ticks, 30);
    assert!(!audit.checks[2].within_tolerance);
}

#[test]
fn rejects_invalid_inputs_with_chinese_diagnostics() {
    let bad_ppq = PolyrhythmGridConfig {
        ppq: 12,
        ..PolyrhythmGridConfig::default()
    };
    let valid_layer = PolyrhythmLayerSpec {
        layer_id: String::from("a"),
        tuplet: TupletRatio::triplet(2),
        cycle_beats: 1,
        phase_offset_ticks: 0,
    };
    let err_ppq = validate_and_plan_polyrhythm(&bad_ppq, std::slice::from_ref(&valid_layer));
    assert!(matches!(
        err_ppq,
        Err(PolyrhythmLcmError::InvalidPpq { .. })
    ));

    let empty_err = validate_and_plan_polyrhythm(&PolyrhythmGridConfig::default(), &[]);
    assert!(matches!(empty_err, Err(PolyrhythmLcmError::EmptyLayers)));

    let dup_err = validate_and_plan_polyrhythm(
        &PolyrhythmGridConfig::default(),
        &[valid_layer.clone(), valid_layer.clone()],
    );
    assert!(matches!(
        dup_err,
        Err(PolyrhythmLcmError::DuplicateLayerId { .. })
    ));

    let unclosed = PolyrhythmLayerSpec {
        layer_id: String::from("unclosed"),
        tuplet: TupletRatio::new(2, 3, 1),
        cycle_beats: 1,
        phase_offset_ticks: 0,
    };
    let unclosed_err = validate_and_plan_polyrhythm(&PolyrhythmGridConfig::default(), &[unclosed]);
    assert!(matches!(
        unclosed_err,
        Err(PolyrhythmLcmError::CycleNotClosed { .. })
    ));
    if let Err(err) = unclosed_err {
        assert!(err.to_string().contains("无法闭合为整数步"));
    }

    let bad_phase = PolyrhythmLayerSpec {
        layer_id: String::from("phase_overflow"),
        tuplet: TupletRatio::triplet(2),
        cycle_beats: 1,
        phase_offset_ticks: 960,
    };
    let phase_err = validate_and_plan_polyrhythm(&PolyrhythmGridConfig::default(), &[bad_phase]);
    assert!(matches!(
        phase_err,
        Err(PolyrhythmLcmError::PhaseOffsetOutOfRange { .. })
    ));
}

#[test]
fn lcm_limit_and_overflow_guards_work() {
    let primes = [11_u64, 13, 17, 19, 23];
    let exceeded = lcm_slice_checked(&primes, 10_000);
    assert!(matches!(
        exceeded,
        Err(PolyrhythmLcmError::LcmResolutionExceeded { .. })
    ));

    let overflow = lcm_u64_checked(u64::MAX, u64::MAX - 1);
    assert!(matches!(
        overflow,
        Err(PolyrhythmLcmError::LcmOverflow { .. })
    ));

    let zero_den = reduce_ratio(5, 0);
    assert!(matches!(
        zero_den,
        Err(PolyrhythmLcmError::InvalidZeroDenominator)
    ));
}

#[test]
fn too_many_layers_and_unknown_layer_queries_are_rejected() {
    let mut many = Vec::new();
    for idx in 0..=max_layers_per_spec() {
        many.push(PolyrhythmLayerSpec {
            layer_id: format!("layer_{idx}"),
            tuplet: TupletRatio::new(1, 1, 2),
            cycle_beats: 1,
            phase_offset_ticks: 0,
        });
    }
    let res = validate_and_plan_polyrhythm(&PolyrhythmGridConfig::default(), &many);
    assert!(matches!(res, Err(PolyrhythmLcmError::TooManyLayers { .. })));

    let plan = match validate_and_plan_polyrhythm(&PolyrhythmGridConfig::default(), &many[..2]) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "前两层规划应成功：{err}");
            return;
        }
    };
    let unknown = compute_layer_step_ticks(&plan, "missing", 0, TickRoundingPolicy::NearestTick);
    assert!(matches!(
        unknown,
        Err(PolyrhythmLcmError::UnknownLayerId { .. })
    ));
}
