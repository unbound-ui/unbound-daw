use std::collections::BTreeMap;

use super::{
    AccentCycleTemplate, AccentStep, AccentTier, ConflictKind, DynamicDecayMode, GrooveLayerSpec,
    PolyrhythmAccentSpec, PolyrhythmRatio, PolyrhythmSpecError, RationalTick, TimeSignature,
    TupletSpec, ValidationSeverity, build_validation_report, compute_polyrhythm_alignment,
    decode_spec_text, encode_spec_text, expand_groove_range, gcd_u64, lcm_u64, map_tuplet_span,
    validate_ppq,
};

fn build_step(tier: AccentTier, weight: u16, offset: i16, gate: u16) -> AccentStep {
    match AccentStep::new(tier, weight, offset, gate) {
        Ok(step) => step,
        Err(err) => {
            assert!(false, "构造测试重音步进失败：{err}");
            AccentStep {
                tier: AccentTier::Normal,
                weight_permille: 1_000,
                velocity_offset: 0,
                gate_ratio_permille: 800,
            }
        }
    }
}

fn build_default_accent(id: &str, rotation: i32, decay: DynamicDecayMode) -> AccentCycleTemplate {
    AccentCycleTemplate {
        id: id.to_string(),
        steps: vec![
            build_step(AccentTier::StrongAccent, 1_000, 0, 900),
            build_step(AccentTier::Ghost, 850, -4, 500),
            build_step(AccentTier::Normal, 1_000, 0, 750),
            build_step(AccentTier::Accent, 1_000, 5, 850),
        ],
        rotation,
        ghost_velocity: 38,
        normal_velocity: 82,
        accent_velocity: 108,
        strong_accent_velocity: 122,
        decay,
    }
}

fn build_sample_spec() -> PolyrhythmAccentSpec {
    let ts = match TimeSignature::new(4, 4) {
        Ok(v) => v,
        Err(_) => TimeSignature {
            numerator: 4,
            denominator: 4,
        },
    };
    let drift = match RationalTick::new(1, 2) {
        Ok(v) => v,
        Err(_) => RationalTick::from_integer(1),
    };
    let r32 = match PolyrhythmRatio::new(3, 2, "三对二") {
        Ok(v) => v,
        Err(_) => PolyrhythmRatio {
            pulse_count: 3,
            reference_count: 2,
            label: "三对二".to_string(),
        },
    };
    let r43 = match PolyrhythmRatio::new(4, 3, "四对三") {
        Ok(v) => v,
        Err(_) => PolyrhythmRatio {
            pulse_count: 4,
            reference_count: 3,
            label: "四对三".to_string(),
        },
    };
    let triplet = match TupletSpec::new(3, 2, 480, None) {
        Ok(v) => Some(v),
        Err(_) => None,
    };
    let quintuplet = match TupletSpec::new(5, 4, 240, Some((3, 2))) {
        Ok(v) => Some(v),
        Err(_) => None,
    };

    PolyrhythmAccentSpec {
        spec_id: "w75-poly-demo".to_string(),
        ppq: 480,
        time_signature: ts,
        max_allowed_drift: drift,
        layers: vec![
            GrooveLayerSpec {
                layer_id: "rim_3_2".to_string(),
                midi_note: 37,
                midi_channel: 9,
                polyrhythm: r32,
                tuplet: triplet,
                accent_cycle: build_default_accent(
                    "cycle_a",
                    0,
                    DynamicDecayMode::LinearPerCycle {
                        decay_permille: 50,
                        floor_permille: 600,
                    },
                ),
                phase_offset_steps: 0,
                micro_shift_ticks: 0,
            },
            GrooveLayerSpec {
                layer_id: "hat_4_3".to_string(),
                midi_note: 42,
                midi_channel: 9,
                polyrhythm: r43,
                tuplet: quintuplet,
                accent_cycle: build_default_accent(
                    "cycle_b",
                    1,
                    DynamicDecayMode::ExponentialPerCycle {
                        retention_permille: 900,
                        floor_permille: 550,
                    },
                ),
                phase_offset_steps: 1,
                micro_shift_ticks: 6,
            },
        ],
    }
}

#[test]
fn gcd_lcm_and_rational_arithmetic_work() {
    assert_eq!(gcd_u64(18, 24), 6);
    assert_eq!(lcm_u64(3, 4), Ok(12));
    assert_eq!(lcm_u64(0, 7), Ok(0));

    let Ok(a) = RationalTick::new(6, 4) else {
        assert!(false, "有理数构造不应失败");
        return;
    };
    assert_eq!(a.numerator, 3);
    assert_eq!(a.denominator, 2);
    assert_eq!(a.floor_tick(), 1);
    assert_eq!(a.rounded_tick(), 2);

    let Ok(b) = RationalTick::new(1, 3) else {
        assert!(false, "有理数构造不应失败");
        return;
    };
    let Ok(sum) = a.checked_add(b) else {
        assert!(false, "有理数加法不应失败");
        return;
    };
    assert_eq!(
        sum,
        RationalTick {
            numerator: 11,
            denominator: 6
        }
    );

    let Ok(prod) = a.checked_mul(b) else {
        assert!(false, "有理数乘法不应失败");
        return;
    };
    assert_eq!(
        prod,
        RationalTick {
            numerator: 1,
            denominator: 2
        }
    );

    let Ok(quot) = a.checked_div(b) else {
        assert!(false, "有理数除法不应失败");
        return;
    };
    assert_eq!(
        quot,
        RationalTick {
            numerator: 9,
            denominator: 2
        }
    );

    let div_zero = a.checked_div(RationalTick::from_integer(0));
    assert!(matches!(
        div_zero,
        Err(PolyrhythmSpecError::DivisionByZero { .. })
    ));
}

#[test]
fn polyrhythm_ratios_and_lcm_alignment_compute_accurately() {
    let Ok(r54) = PolyrhythmRatio::new(5, 4, "五对四") else {
        assert!(false, "有效比例构造失败");
        return;
    };
    assert!(r54.is_coprime());
    assert_eq!(r54.reduced(), (5, 4));
    assert_eq!(r54.cycle_lcm(), Ok(20));

    let Ok(r74) = PolyrhythmRatio::new(7, 4, "七对四") else {
        assert!(false, "有效比例构造失败");
        return;
    };
    assert!(r74.is_coprime());
    assert_eq!(r74.cycle_lcm(), Ok(28));

    let Ok(r64) = PolyrhythmRatio::new(6, 4, "六对四") else {
        assert!(false, "有效比例构造失败");
        return;
    };
    assert!(!r64.is_coprime());
    assert_eq!(r64.reduced(), (3, 2));

    let spec = build_sample_spec();
    let Ok(align) = compute_polyrhythm_alignment(&spec) else {
        assert!(false, "对齐计算失败");
        return;
    };
    assert_eq!(align.measure_ticks, 1920);
    assert_eq!(align.lcm_pulse_subdivisions, 12);
    assert_eq!(align.layer_realign_measures.get("rim_3_2"), Some(&8));
    assert_eq!(align.layer_realign_measures.get("hat_4_3"), Some(&3));
    assert_eq!(align.alignment_cycle_measures, 24);
    assert_eq!(align.alignment_total_ticks, 1920 * 24);
}

#[test]
fn tuplet_mapping_preserves_lossless_span_and_checks_drift() {
    let Ok(triplet) = TupletSpec::new(3, 2, 480, None) else {
        assert!(false, "三连音构造失败");
        return;
    };
    let Ok(tol) = RationalTick::new(1, 2) else {
        assert!(false, "容差构造失败");
        return;
    };
    let Ok(mapped) = map_tuplet_span(&triplet, tol) else {
        assert!(false, "三连音映射失败");
        return;
    };
    assert_eq!(mapped.slots.len(), 3);
    assert!(mapped.drift_report.is_exact_integer_grid);
    assert!(mapped.drift_report.is_lossless_span);
    assert!(mapped.drift_report.within_tolerance);
    assert_eq!(mapped.drift_report.cumulative_end_drift_ticks, 0);
    assert_eq!(mapped.slots[0].quantized_duration_ticks, 320);
    assert_eq!(mapped.slots[1].quantized_start_tick, 320);
    assert_eq!(mapped.slots[2].quantized_start_tick, 640);

    let Ok(septuplet) = TupletSpec::new(7, 4, 480, None) else {
        assert!(false, "七连音构造失败");
        return;
    };
    let Ok(strict_tol) = RationalTick::new(1, 10) else {
        assert!(false, "严格容差构造失败");
        return;
    };
    let Ok(mapped_sep) = map_tuplet_span(&septuplet, strict_tol) else {
        assert!(false, "七连音映射失败");
        return;
    };
    assert!(mapped_sep.drift_report.is_lossless_span);
    assert!(!mapped_sep.drift_report.is_exact_integer_grid);
    assert!(!mapped_sep.drift_report.within_tolerance);
    assert_eq!(mapped_sep.drift_report.recommended_ppq_multiplier, 7);
    let dur_sum: u64 = mapped_sep
        .slots
        .iter()
        .map(|s| s.quantized_duration_ticks)
        .sum();
    assert_eq!(dur_sum, 1920);
}

#[test]
fn nested_tuplet_effective_ratio_and_duration_work() {
    let Ok(nested) = TupletSpec::new(5, 4, 480, Some((3, 2))) else {
        assert!(false, "嵌套连音构造失败");
        return;
    };
    assert_eq!(nested.effective_ratio(), Ok((15, 8)));
    assert_eq!(
        nested.exact_note_duration(),
        Ok(RationalTick {
            numerator: 256,
            denominator: 1
        })
    );
}

#[test]
fn accent_cycle_rotation_tiers_and_decay_behave_deterministically() {
    let linear = build_default_accent(
        "rot_lin",
        1,
        DynamicDecayMode::LinearPerCycle {
            decay_permille: 100,
            floor_permille: 500,
        },
    );
    assert!(linear.validate().is_ok());
    assert_eq!(linear.effective_index(0), 3);
    assert_eq!(linear.effective_index(1), 0);

    let v_c0 = linear.resolve_velocity(1, 0);
    let v_c1 = linear.resolve_velocity(1, 1);
    let v_c9 = linear.resolve_velocity(1, 9);
    assert_eq!(v_c0, 122);
    assert!(v_c1 < v_c0);
    assert_eq!(linear.decay_factor_permille(9), 500);
    assert_eq!(v_c9, 61);

    let exp = build_default_accent(
        "rot_exp",
        -1,
        DynamicDecayMode::ExponentialPerCycle {
            retention_permille: 800,
            floor_permille: 400,
        },
    );
    assert_eq!(exp.effective_index(0), 1);
    assert_eq!(exp.decay_factor_permille(0), 1_000);
    assert_eq!(exp.decay_factor_permille(1), 800);
    assert_eq!(exp.decay_factor_permille(2), 640);
    assert_eq!(exp.decay_factor_permille(10), 400);

    let gate = exp.resolve_gate_ticks(400, 0);
    assert_eq!(gate, 200);
}

#[test]
fn muted_step_produces_zero_velocity_and_is_omitted_from_events() {
    let mut spec = build_sample_spec();
    spec.layers.truncate(1);
    spec.layers[0].accent_cycle.steps = vec![
        build_step(AccentTier::Accent, 1_000, 0, 800),
        build_step(AccentTier::Muted, 0, 0, 500),
    ];
    assert_eq!(spec.layers[0].accent_cycle.resolve_velocity(1, 0), 0);
    assert_eq!(spec.layers[0].accent_cycle.resolve_gate_ticks(300, 1), 0);

    let Ok(expanded) = expand_groove_range(&spec, 0, 2, None) else {
        assert!(false, "展开静音步进失败");
        return;
    };
    assert_eq!(expanded.events.len(), 2);
    assert!(expanded.events.iter().all(|e| e.velocity > 0));
}

#[test]
fn cross_measure_phase_continuation_matches_single_contiguous_expansion() {
    let spec = build_sample_spec();
    let Ok(full) = expand_groove_range(&spec, 0, 6, None) else {
        assert!(false, "连续展开失败");
        return;
    };
    let Ok(part1) = expand_groove_range(&spec, 0, 2, None) else {
        assert!(false, "第一段展开失败");
        return;
    };
    let Ok(part2) = expand_groove_range(&spec, 2, 4, Some(&part1.ending_phases)) else {
        assert!(false, "第二段延续展开失败");
        return;
    };

    let mut combined = part1.events;
    combined.extend(part2.events);
    assert_eq!(full.events, combined);
    assert_eq!(full.ending_phases, part2.ending_phases);
}

#[test]
fn conflict_detection_catches_collision_overlap_and_negative_micro_shift() {
    let mut spec = build_sample_spec();
    let base_layer = spec.layers[0].clone();
    let mut collide_layer = base_layer.clone();
    collide_layer.layer_id = "rim_dup".to_string();
    collide_layer.micro_shift_ticks = 0;

    let mut overlap_layer = base_layer.clone();
    overlap_layer.layer_id = "rim_overlap".to_string();
    overlap_layer.micro_shift_ticks = 100;

    let mut neg_layer = base_layer;
    neg_layer.layer_id = "rim_neg".to_string();
    neg_layer.micro_shift_ticks = -20;

    spec.layers = vec![neg_layer, collide_layer, overlap_layer];
    spec.layers[1].micro_shift_ticks = 0;

    let Ok(res) = expand_groove_range(&spec, 0, 2, None) else {
        assert!(false, "冲突检测展开失败");
        return;
    };
    let has_neg = res
        .conflicts
        .iter()
        .any(|c| c.kind == ConflictKind::MicroShiftOutOfBounds);
    let has_collision = res
        .conflicts
        .iter()
        .any(|c| c.kind == ConflictKind::SameTickSameChannelNoteCollision);
    let has_overlap = res
        .conflicts
        .iter()
        .any(|c| c.kind == ConflictKind::SameNoteOverlap);
    assert!(has_neg);
    assert!(has_collision);
    assert!(has_overlap);
}

#[test]
fn validation_report_flags_fractional_polyrhythm_and_drift_exceeded() {
    let mut spec = build_sample_spec();
    let Ok(r74) = PolyrhythmRatio::new(7, 4, "七对四") else {
        assert!(false, "七对四构造失败");
        return;
    };
    let Ok(sep) = TupletSpec::new(7, 4, 480, None) else {
        assert!(false, "七连音构造失败");
        return;
    };
    let Ok(tight_tol) = RationalTick::new(1, 20) else {
        assert!(false, "容差构造失败");
        return;
    };
    spec.max_allowed_drift = tight_tol;
    spec.layers[0].polyrhythm = r74;
    spec.layers[0].tuplet = Some(sep);

    let Ok(report) = build_validation_report(&spec) else {
        assert!(false, "校验报告生成失败");
        return;
    };
    assert!(!report.is_valid);
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.severity == ValidationSeverity::Warning)
    );
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.severity == ValidationSeverity::Error)
    );
    assert_eq!(report.recommended_ppq, 3360);

    let Ok(expanded) = expand_groove_range(&spec, 0, 1, None) else {
        assert!(false, "漂移超限展开失败");
        return;
    };
    assert!(
        expanded
            .conflicts
            .iter()
            .any(|c| c.kind == ConflictKind::DriftExceedsTolerance)
    );
}

#[test]
fn validation_report_and_text_codec_round_trip_deterministically() {
    let spec = build_sample_spec();
    let Ok(report_a) = build_validation_report(&spec) else {
        assert!(false, "校验报告构造失败");
        return;
    };
    let Ok(report_b) = build_validation_report(&spec) else {
        assert!(false, "二次校验报告构造失败");
        return;
    };
    assert!(report_a.is_valid);
    assert_eq!(
        report_a.deterministic_fingerprint,
        report_b.deterministic_fingerprint
    );
    assert_eq!(report_a.lcm_alignment_measures, 24);
    assert!(
        report_a
            .findings
            .iter()
            .any(|f| f.severity == ValidationSeverity::Info)
    );

    let encoded = encode_spec_text(&spec);
    let Ok(decoded) = decode_spec_text(&encoded) else {
        assert!(false, "规范文本反序列化失败");
        return;
    };
    assert_eq!(spec, decoded);
}

#[test]
fn compound_time_signature_and_downbeat_realignment_verify() {
    let mut spec = build_sample_spec();
    let Ok(ts68) = TimeSignature::new(6, 8) else {
        assert!(false, "六八拍构造失败");
        return;
    };
    spec.time_signature = ts68;
    spec.layers.truncate(1);
    spec.layers[0].accent_cycle.steps.truncate(3);

    let Ok(align) = compute_polyrhythm_alignment(&spec) else {
        assert!(false, "六八拍对齐失败");
        return;
    };
    assert_eq!(align.measure_ticks, 1440);
    assert_eq!(align.alignment_cycle_measures, 2);

    let Ok(res) = expand_groove_range(&spec, 0, 2, None) else {
        assert!(false, "六八拍展开失败");
        return;
    };
    let Some(phase) = res.ending_phases.get("rim_3_2") else {
        assert!(false, "缺少声部层相位状态");
        return;
    };
    assert!(phase.is_aligned_on_downbeat);
    assert_eq!(phase.accent_step_cursor, 0);
}

#[test]
fn validation_and_codec_errors_are_simplified_chinese() {
    let cases: Vec<Result<(), PolyrhythmSpecError>> = vec![
        validate_ppq(12),
        TimeSignature::new(0, 4).map(|_| ()),
        TimeSignature::new(4, 3).map(|_| ()),
        PolyrhythmRatio::new(0, 2, "坏比例").map(|_| ()),
        TupletSpec::new(0, 2, 480, None).map(|_| ()),
        TupletSpec::new(3, 2, 0, None).map(|_| ()),
        decode_spec_text("BAD|1|2").map(|_| ()),
        decode_spec_text("").map(|_| ()),
        decode_spec_text("SPEC|id|480|4/4").map(|_| ()),
    ];

    for case in cases {
        let Err(err) = case else {
            assert!(false, "非法输入应当返回错误");
            return;
        };
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }

    let mut dup_spec = build_sample_spec();
    let cloned = dup_spec.layers[0].clone();
    dup_spec.layers.push(cloned);
    let dup_err = dup_spec.validate();
    assert!(matches!(
        dup_err,
        Err(PolyrhythmSpecError::DuplicateLayerId { .. })
    ));

    let mut bad_vel_spec = build_sample_spec();
    bad_vel_spec.layers[0].accent_cycle.ghost_velocity = 120;
    bad_vel_spec.layers[0].accent_cycle.normal_velocity = 60;
    assert!(matches!(
        bad_vel_spec.validate(),
        Err(PolyrhythmSpecError::InvalidAccentTemplate { .. })
    ));

    let empty_phases: BTreeMap<String, super::PhaseState> = BTreeMap::new();
    let zero_range = expand_groove_range(&build_sample_spec(), 0, 0, Some(&empty_phases));
    assert!(matches!(
        zero_range,
        Err(PolyrhythmSpecError::InvalidMeasureRange { measure_count: 0 })
    ));
}
