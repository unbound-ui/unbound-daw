use super::{
    GlideCurveShape, GlideMode, MicrotonalScaleEntry, NoteExpressionKind,
    NoteExpressionMappingRule, NoteExpressionTypeDescriptor, TuningCurveMode,
    TuningMapValidationError, build_default_12tet_spec, cents_to_normalized,
    compute_glide_progress, compute_polyphonic_glide_target, normalized_to_cents,
    note_and_cents_to_hz, resolve_effective_tuning_cents, validate_tuning_map_spec,
};

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

#[test]
fn default_12tet_spec_passes_validation() {
    let spec = build_default_12tet_spec("default-12tet");
    let report = match validate_tuning_map_spec(&spec) {
        Ok(r) => r,
        Err(errs) => {
            assert!(errs.is_empty(), "意外校验错误: {:?}", errs);
            return;
        }
    };
    assert_eq!(report.expression_type_count, 1);
    assert_eq!(report.scale_entry_count, 0);
    assert_eq!(report.enabled_rule_count, 0);
    assert_eq!(report.active_channel_count, 16);
    assert!(approx_eq(report.tuning_span_cents, 2400.0, 1e-6));
}

#[test]
fn rejects_empty_spec_id_and_missing_tuning_type() {
    let mut spec = build_default_12tet_spec("   ");
    spec.schema_version = 0;
    spec.expression_types.clear();
    let errs = match validate_tuning_map_spec(&spec) {
        Ok(_) => {
            assert!(false, "应当返回校验错误");
            return;
        }
        Err(e) => e,
    };
    assert!(errs.contains(&TuningMapValidationError::EmptySpecId));
    assert!(errs.contains(&TuningMapValidationError::InvalidSchemaVersion(0)));
    assert!(errs.contains(&TuningMapValidationError::MissingTuningExpressionType));
}

#[test]
fn rejects_invalid_tuning_range_and_reference_frequency() {
    let mut spec = build_default_12tet_spec("bad-range");
    spec.tuning_range.min_cents = 500.0;
    spec.tuning_range.max_cents = 100.0;
    spec.sample_rate_hz = 4_000;
    spec.max_events_per_block = 0;
    let errs = match validate_tuning_map_spec(&spec) {
        Ok(_) => {
            assert!(false, "应当拒绝非法调音范围");
            return;
        }
        Err(e) => e,
    };
    assert!(errs.contains(&TuningMapValidationError::InvalidTuningBounds));
    assert!(errs.contains(&TuningMapValidationError::InvalidSampleRate(4_000)));
    assert!(errs.contains(&TuningMapValidationError::InvalidMaxEventsPerBlock(0)));
}

#[test]
fn validates_reserved_and_custom_expression_types() {
    let mut spec = build_default_12tet_spec("custom-expr");
    spec.reserved_type_ids.insert(100_005);
    spec.expression_types.insert(
        100_005,
        NoteExpressionTypeDescriptor {
            type_id: 100_005,
            kind: NoteExpressionKind::Custom(100_005),
            title: "微音程压力".to_string(),
            min_normalized: 0.0,
            max_normalized: 1.0,
            default_normalized: 0.5,
            is_bipolar: true,
            step_count: 0,
        },
    );
    let errs = match validate_tuning_map_spec(&spec) {
        Ok(_) => {
            assert!(false, "应当拒绝保留标识");
            return;
        }
        Err(e) => e,
    };
    assert!(errs.contains(&TuningMapValidationError::ReservedExpressionTypeId(100_005)));

    spec.reserved_type_ids.clear();
    spec.expression_types.remove(&100_005);
    spec.expression_types.insert(
        999,
        NoteExpressionTypeDescriptor {
            type_id: 999,
            kind: NoteExpressionKind::Custom(999),
            title: "非法自定义".to_string(),
            min_normalized: 0.0,
            max_normalized: 1.0,
            default_normalized: 0.5,
            is_bipolar: false,
            step_count: 0,
        },
    );
    let errs2 = match validate_tuning_map_spec(&spec) {
        Ok(_) => {
            assert!(false, "应当拒绝过小的自定义标识");
            return;
        }
        Err(e) => e,
    };
    assert!(errs2.contains(&TuningMapValidationError::InvalidCustomTypeId(999)));
}

#[test]
fn validates_microtonal_scale_and_mapping_rules() {
    let mut spec = build_default_12tet_spec("just-intonation");
    spec.scale_entries.insert(
        64,
        MicrotonalScaleEntry {
            midi_note: 64,
            cent_offset: -13.69,
            label: "纯律大三度 E4".to_string(),
        },
    );
    spec.mapping_rules.insert(
        "rule-a".to_string(),
        NoteExpressionMappingRule {
            rule_id: "rule-a".to_string(),
            bus_index: 0,
            channel: 1,
            source_type_id: 2,
            target_note_min: 36,
            target_note_max: 84,
            scale_cents_multiplier: 1.5,
            priority: 10,
            enabled: true,
        },
    );
    let report = match validate_tuning_map_spec(&spec) {
        Ok(r) => r,
        Err(errs) => {
            assert!(errs.is_empty(), "不应有错误: {:?}", errs);
            return;
        }
    };
    assert_eq!(report.scale_entry_count, 1);
    assert_eq!(report.enabled_rule_count, 1);

    let effective = match resolve_effective_tuning_cents(&spec, 64, 0.75, Some("rule-a")) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "计算失败: {}", err);
            return;
        }
    };
    assert!(approx_eq(effective, 600.0 * 1.5 - 13.69, 1e-6));
}

#[test]
fn detects_duplicate_rule_priority_conflict() {
    let mut spec = build_default_12tet_spec("priority-conflict");
    for name in ["r1", "r2"] {
        spec.mapping_rules.insert(
            name.to_string(),
            NoteExpressionMappingRule {
                rule_id: name.to_string(),
                bus_index: 0,
                channel: 2,
                source_type_id: 2,
                target_note_min: 0,
                target_note_max: 127,
                scale_cents_multiplier: 1.0,
                priority: 5,
                enabled: true,
            },
        );
    }
    let errs = match validate_tuning_map_spec(&spec) {
        Ok(_) => {
            assert!(false, "应当检测同通道优先级冲突");
            return;
        }
        Err(e) => e,
    };
    assert!(
        errs.contains(&TuningMapValidationError::DuplicateRulePriorityConflict {
            channel: 2,
            priority: 5,
        })
    );
}

#[test]
fn normalized_and_cents_conversion_round_trip() {
    let spec = build_default_12tet_spec("round-trip");
    let c = match normalized_to_cents(&spec.tuning_range, 0.25) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "归一化转音分失败: {}", err);
            return;
        }
    };
    assert!(approx_eq(c, -600.0, 1e-6));
    let n = match cents_to_normalized(&spec.tuning_range, c) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "音分转归一化失败: {}", err);
            return;
        }
    };
    assert!(approx_eq(n, 0.25, 1e-6));

    let mut exp_range = spec.tuning_range.clone();
    exp_range.curve_mode = TuningCurveMode::ExponentialRatio;
    let c_exp = match normalized_to_cents(&exp_range, 0.75) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "指数曲线转换失败: {}", err);
            return;
        }
    };
    assert!(approx_eq(c_exp, 300.0, 1e-6));
}

#[test]
fn note_frequency_and_polyphonic_glide_calculations() {
    let hz_a4 = match note_and_cents_to_hz(440.0, 69, 0.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "频率计算失败: {}", err);
            return;
        }
    };
    assert!(approx_eq(hz_a4, 440.0, 1e-6));

    let hz_a5 = match note_and_cents_to_hz(440.0, 69, 1200.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "倍频计算失败: {}", err);
            return;
        }
    };
    assert!(approx_eq(hz_a5, 880.0, 1e-6));

    let mut spec = build_default_12tet_spec("glide-test");
    spec.glide.mode = GlideMode::PolyphonicPerNote;
    spec.glide.curve_shape = GlideCurveShape::Linear;
    spec.glide.glide_time_ms = 100.0;
    spec.glide.max_glide_interval_semitones = 12.0;

    let step = match compute_polyphonic_glide_target(&spec, 45, 69, 50.0) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "滑音目标计算失败: {}", err);
            return;
        }
    };
    assert!(approx_eq(step.clamped_interval_semitones, 12.0, 1e-6));
    assert!(approx_eq(step.progress, 0.5, 1e-6));
    assert!(approx_eq(step.current_note_position, 63.0, 1e-6));

    spec.glide.mode = GlideMode::Disabled;
    let disabled_progress = match compute_glide_progress(&spec.glide, 10.0) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "禁用滑音计算失败: {}", err);
            return;
        }
    };
    assert!(approx_eq(disabled_progress, 1.0, 1e-6));
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let err = TuningMapValidationError::MissingTuningExpressionType;
    let text = format!("{}", err);
    assert!(!text.is_empty());
    assert!(text.contains("音高调音"));
}
