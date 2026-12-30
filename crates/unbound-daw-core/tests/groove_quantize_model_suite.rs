#[path = "../src/groove_quantize_model/mod.rs"]
mod groove_quantize_model;

use std::error::Error;

use groove_quantize_model::{
    DEFAULT_PPQ, GROOVE_QUANTIZE_SCHEMA_VERSION, GROOVE_QUANTIZE_STORAGE_KEY, GrooveQuantizeError,
    GrooveStep, GrooveTemplate, MAX_GATE_SCALE, MAX_GRID_DIVISION, MAX_GROOVE_STEPS,
    MAX_LENGTH_BEATS, MAX_MIDI_VELOCITY, MAX_PPQ, MAX_STRENGTH, MAX_SWING_AMOUNT,
    MAX_TEMPLATE_ID_LEN, MAX_TEMPLATE_NAME_LEN, MAX_VELOCITY_SCALE, MIN_GATE_SCALE,
    MIN_GRID_DIVISION, MIN_LENGTH_BEATS, MIN_PPQ, MIN_STRENGTH, MIN_SWING_AMOUNT,
    MIN_VELOCITY_SCALE, QuantizeParams,
};

fn build_rich_template() -> GrooveTemplate {
    GrooveTemplate {
        schema_version: GROOVE_QUANTIZE_SCHEMA_VERSION,
        template_id: "suite.groove_v1-main".to_string(),
        name: "集成测试律动模板".to_string(),
        ppq: DEFAULT_PPQ,
        grid_division: 16,
        length_beats: 4,
        swing_amount: 0.5,
        steps: vec![
            GrooveStep {
                step_index: 0,
                timing_offset_ticks: -20,
                velocity_scale: 1.5,
                gate_scale: 1.25,
            },
            GrooveStep {
                step_index: 1,
                timing_offset_ticks: 12,
                velocity_scale: 0.6,
                gate_scale: 0.5,
            },
            GrooveStep {
                step_index: 4,
                timing_offset_ticks: -240,
                velocity_scale: MIN_VELOCITY_SCALE,
                gate_scale: MIN_GATE_SCALE,
            },
            GrooveStep {
                step_index: 15,
                timing_offset_ticks: 240,
                velocity_scale: MAX_VELOCITY_SCALE,
                gate_scale: MAX_GATE_SCALE,
            },
        ],
    }
}

fn contains_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
}

#[test]
fn constants_and_factory_defaults_match_contract() -> Result<(), GrooveQuantizeError> {
    assert_eq!(GROOVE_QUANTIZE_STORAGE_KEY, "groove_quantize_model_v1");
    assert_eq!(GROOVE_QUANTIZE_SCHEMA_VERSION, 1);
    assert_eq!(DEFAULT_PPQ, 480);
    assert_eq!(MIN_PPQ, 24);
    assert_eq!(MAX_PPQ, 9600);
    assert_eq!(MIN_GRID_DIVISION, 1);
    assert_eq!(MAX_GRID_DIVISION, 64);
    assert_eq!(MIN_LENGTH_BEATS, 1);
    assert_eq!(MAX_LENGTH_BEATS, 64);
    assert_eq!(MAX_GROOVE_STEPS, 256);
    assert_eq!(MAX_TEMPLATE_ID_LEN, 64);
    assert_eq!(MAX_TEMPLATE_NAME_LEN, 96);
    assert_eq!(MAX_MIDI_VELOCITY, 127);

    assert_eq!(QuantizeParams::default(), QuantizeParams::full());
    assert_eq!(QuantizeParams::full().timing_strength, MAX_STRENGTH);
    assert_eq!(QuantizeParams::full().velocity_strength, MAX_STRENGTH);
    assert_eq!(QuantizeParams::full().gate_strength, MAX_STRENGTH);
    assert!(!QuantizeParams::full().preserve_offbeat);

    assert_eq!(QuantizeParams::neutral().timing_strength, MIN_STRENGTH);
    assert_eq!(QuantizeParams::neutral().velocity_strength, MIN_STRENGTH);
    assert_eq!(QuantizeParams::neutral().gate_strength, MIN_STRENGTH);
    assert!(!QuantizeParams::neutral().preserve_offbeat);

    let step = GrooveStep::neutral(7);
    assert_eq!(step.step_index, 7);
    assert_eq!(step.timing_offset_ticks, 0);
    assert_eq!(step.velocity_scale, 1.0);
    assert_eq!(step.gate_scale, 1.0);

    let straight = GrooveTemplate::straight_16th("straight-480", "直拍十六分", DEFAULT_PPQ)?;
    assert_eq!(straight.schema_version, GROOVE_QUANTIZE_SCHEMA_VERSION);
    assert_eq!(straight.grid_division, 16);
    assert_eq!(straight.length_beats, 4);
    assert_eq!(straight.swing_amount, MIN_SWING_AMOUNT);
    assert_eq!(straight.step_ticks()?, 120);
    assert_eq!(straight.total_steps()?, 16);
    assert_eq!(straight.loop_length_ticks()?, 1920);
    assert_eq!(straight.max_abs_timing_offset_ticks(), 240);
    assert!(straight.steps.is_empty());

    let swing = GrooveTemplate::swing_16th("swing-960", "摇摆十六分", 960, 0.75)?;
    assert_eq!(swing.ppq, 960);
    assert_eq!(swing.step_ticks()?, 240);
    assert_eq!(swing.total_steps()?, 16);
    assert_eq!(swing.loop_length_ticks()?, 3840);
    assert_eq!(swing.swing_offset_ticks(0)?, 0);
    assert_eq!(swing.swing_offset_ticks(1)?, 90);
    assert_eq!(swing.swing_offset_ticks(2)?, 0);
    assert_eq!(swing.swing_offset_ticks(3)?, 90);
    Ok(())
}

#[test]
fn factories_reject_invalid_inputs() {
    assert!(matches!(
        GrooveTemplate::straight_16th("", "空标识", DEFAULT_PPQ),
        Err(GrooveQuantizeError::InvalidTemplateId { .. })
    ));
    assert!(matches!(
        GrooveTemplate::straight_16th("a".repeat(MAX_TEMPLATE_ID_LEN + 1), "过长标识", DEFAULT_PPQ),
        Err(GrooveQuantizeError::InvalidTemplateId { .. })
    ));
    assert!(matches!(
        GrooveTemplate::straight_16th("valid-id", "   \t\n  ", DEFAULT_PPQ),
        Err(GrooveQuantizeError::InvalidTemplateName { .. })
    ));
    assert!(matches!(
        GrooveTemplate::straight_16th(
            "valid-id",
            "中".repeat(MAX_TEMPLATE_NAME_LEN + 1),
            DEFAULT_PPQ
        ),
        Err(GrooveQuantizeError::InvalidTemplateName { .. })
    ));
    assert!(matches!(
        GrooveTemplate::straight_16th("low-ppq", "低刻度", MIN_PPQ - 1),
        Err(GrooveQuantizeError::InvalidPpq { ppq: 23 })
    ));
    assert!(matches!(
        GrooveTemplate::straight_16th("high-ppq", "高刻度", MAX_PPQ + 1),
        Err(GrooveQuantizeError::InvalidPpq { ppq: 9601 })
    ));
    assert!(matches!(
        GrooveTemplate::swing_16th("bad-swing", "越界摇摆", DEFAULT_PPQ, 1.01),
        Err(GrooveQuantizeError::OutOfRange {
            field: "swing_amount",
            ..
        })
    ));
    assert!(matches!(
        GrooveTemplate::swing_16th("neg-swing", "负向摇摆", DEFAULT_PPQ, -0.01),
        Err(GrooveQuantizeError::OutOfRange {
            field: "swing_amount",
            ..
        })
    ));
    assert!(matches!(
        GrooveTemplate::swing_16th("nan-swing", "非有限摇摆", DEFAULT_PPQ, f64::NAN),
        Err(GrooveQuantizeError::NonFiniteValue {
            field: "swing_amount",
            ..
        })
    ));
}

#[test]
fn tick_quantize_clamps_to_zero_and_handles_swing_and_wrap() -> Result<(), GrooveQuantizeError> {
    let template = build_rich_template();
    let full = QuantizeParams::full();
    let preserve = QuantizeParams {
        preserve_offbeat: true,
        ..full
    };
    let half = QuantizeParams {
        timing_strength: 0.5,
        velocity_strength: 0.5,
        gate_strength: 0.5,
        preserve_offbeat: false,
    };

    assert_eq!(template.apply_to_tick(0, &full)?, 0);
    assert_eq!(template.apply_to_tick(15, &full)?, 0);
    assert_eq!(template.apply_to_tick(10, &QuantizeParams::neutral())?, 10);

    assert_eq!(template.apply_to_tick(120, &full)?, 162);
    assert_eq!(template.apply_to_tick(120, &preserve)?, 132);
    assert_eq!(template.apply_to_tick(120, &half)?, 141);

    assert_eq!(template.apply_to_tick(1920, &full)?, 1900);
    assert_eq!(template.apply_to_tick(2040, &full)?, 2082);
    assert_eq!(template.apply_to_tick(1800, &full)?, 2070);
    assert_eq!(template.apply_to_tick(1800, &preserve)?, 2040);

    let mut early_template = GrooveTemplate::straight_16th("early-clamp", "负向钳位", 48)?;
    early_template.steps.push(GrooveStep {
        step_index: 0,
        timing_offset_ticks: -24,
        velocity_scale: 1.0,
        gate_scale: 1.0,
    });
    assert_eq!(early_template.apply_to_tick(0, &full)?, 0);
    assert_eq!(early_template.apply_to_tick(4, &half)?, 0);

    let mut empty_grid = GrooveTemplate::straight_16th("empty-grid", "空网格", DEFAULT_PPQ)?;
    empty_grid.grid_division = 2;
    empty_grid.length_beats = 1;
    assert!(matches!(
        empty_grid.total_steps(),
        Err(GrooveQuantizeError::EmptyGrid)
    ));
    assert!(matches!(
        empty_grid.apply_to_tick(0, &full),
        Err(GrooveQuantizeError::EmptyGrid)
    ));
    Ok(())
}

#[test]
fn velocity_quantize_clamps_within_midi_bounds() -> Result<(), GrooveQuantizeError> {
    let template = build_rich_template();
    let full = QuantizeParams::full();
    let half = QuantizeParams {
        velocity_strength: 0.5,
        ..full
    };
    let neutral = QuantizeParams::neutral();

    assert_eq!(template.apply_to_velocity(0, 15, &full)?, 0);
    assert_eq!(template.apply_to_velocity(100, 0, &full)?, 127);
    assert_eq!(template.apply_to_velocity(100, 0, &half)?, 125);
    assert_eq!(template.apply_to_velocity(100, 0, &neutral)?, 100);
    assert_eq!(template.apply_to_velocity(100, 4, &full)?, 0);
    assert_eq!(template.apply_to_velocity(100, 4, &half)?, 50);
    assert_eq!(template.apply_to_velocity(100, 15, &full)?, 127);
    assert_eq!(template.apply_to_velocity(63, 15, &full)?, 126);
    assert_eq!(template.apply_to_velocity(64, 15, &full)?, 127);
    assert_eq!(template.apply_to_velocity(100, 16, &full)?, 127);
    assert_eq!(template.apply_to_velocity(100, 20, &full)?, 0);
    assert_eq!(template.apply_to_velocity(100, 3, &full)?, 100);
    Ok(())
}

#[test]
fn gate_quantize_preserves_zero_and_clamps_positive_to_one() -> Result<(), GrooveQuantizeError> {
    let template = build_rich_template();
    let full = QuantizeParams::full();
    let half = QuantizeParams {
        gate_strength: 0.5,
        ..full
    };
    let neutral = QuantizeParams::neutral();

    assert_eq!(template.apply_to_gate(0, 0, &full)?, 0);
    assert_eq!(template.apply_to_gate(0, 4, &full)?, 0);
    assert_eq!(template.apply_to_gate(0, 15, &full)?, 0);

    assert_eq!(template.apply_to_gate(1, 4, &full)?, 1);
    assert_eq!(template.apply_to_gate(10, 4, &full)?, 1);
    assert_eq!(template.apply_to_gate(100, 4, &full)?, 5);
    assert_eq!(template.apply_to_gate(100, 4, &half)?, 53);
    assert_eq!(template.apply_to_gate(100, 15, &full)?, 400);
    assert_eq!(template.apply_to_gate(100, 15, &half)?, 250);
    assert_eq!(template.apply_to_gate(100, 15, &neutral)?, 100);
    assert_eq!(template.apply_to_gate(100, 31, &full)?, 400);
    assert_eq!(template.apply_to_gate(100, 2, &full)?, 100);
    Ok(())
}

#[test]
fn quantize_params_clamping_and_validation() -> Result<(), GrooveQuantizeError> {
    let raw = QuantizeParams {
        timing_strength: -1.5,
        velocity_strength: 2.5,
        gate_strength: 0.35,
        preserve_offbeat: true,
    };
    assert!(matches!(
        raw.validate(),
        Err(GrooveQuantizeError::OutOfRange {
            field: "timing_strength",
            ..
        })
    ));

    let clamped = raw.clamped()?;
    assert_eq!(clamped.timing_strength, MIN_STRENGTH);
    assert_eq!(clamped.velocity_strength, MAX_STRENGTH);
    assert!((clamped.gate_strength - 0.35).abs() < 1e-12);
    assert!(clamped.preserve_offbeat);
    clamped.validate()?;

    let non_finite_vel = QuantizeParams {
        velocity_strength: f64::INFINITY,
        ..QuantizeParams::full()
    };
    assert!(matches!(
        non_finite_vel.clamped(),
        Err(GrooveQuantizeError::NonFiniteValue {
            field: "velocity_strength",
            ..
        })
    ));

    let non_finite_gate = QuantizeParams {
        gate_strength: f64::NEG_INFINITY,
        ..QuantizeParams::full()
    };
    assert!(matches!(
        non_finite_gate.clamped(),
        Err(GrooveQuantizeError::NonFiniteValue {
            field: "gate_strength",
            ..
        })
    ));
    assert!(matches!(
        non_finite_gate.validate(),
        Err(GrooveQuantizeError::NonFiniteValue {
            field: "gate_strength",
            ..
        })
    ));
    Ok(())
}

#[test]
fn deterministic_json_roundtrip_and_auto_validation() -> Result<(), GrooveQuantizeError> {
    let original = build_rich_template();
    let json_first = original.to_json()?;
    let json_second = original.to_json()?;
    assert_eq!(json_first, json_second);

    let decoded = GrooveTemplate::from_json(&json_first)?;
    assert_eq!(decoded, original);
    assert_eq!(decoded.to_json()?, json_first);

    let mut permuted = original.clone();
    permuted.steps.reverse();
    assert!(matches!(
        permuted.to_json(),
        Err(GrooveQuantizeError::UnsortedSteps {
            previous: 15,
            current: 4
        })
    ));
    permuted.canonicalize_steps()?;
    assert_eq!(permuted.to_json()?, json_first);

    assert!(matches!(
        GrooveTemplate::from_json("{"),
        Err(GrooveQuantizeError::DeserializeFailed(_))
    ));

    let bad_version_json = json_first.replace("\"schema_version\":1", "\"schema_version\":2");
    assert!(matches!(
        GrooveTemplate::from_json(&bad_version_json),
        Err(GrooveQuantizeError::UnsupportedSchemaVersion {
            expected: 1,
            found: 2
        })
    ));

    let bad_swing_json = json_first.replace("\"swing_amount\":0.5", "\"swing_amount\":1.5");
    assert!(matches!(
        GrooveTemplate::from_json(&bad_swing_json),
        Err(GrooveQuantizeError::OutOfRange {
            field: "swing_amount",
            ..
        })
    ));

    let unsorted_json = serde_json::to_string(&GrooveTemplate {
        steps: vec![GrooveStep::neutral(3), GrooveStep::neutral(1)],
        ..GrooveTemplate::straight_16th("unsorted-json", "乱序 JSON", DEFAULT_PPQ)?
    })
    .map_err(|err| GrooveQuantizeError::SerializeFailed(err.to_string()))?;
    assert!(matches!(
        GrooveTemplate::from_json(&unsorted_json),
        Err(GrooveQuantizeError::UnsortedSteps {
            previous: 3,
            current: 1
        })
    ));
    Ok(())
}

#[test]
fn canonicalize_steps_and_lookup_boundaries() -> Result<(), GrooveQuantizeError> {
    let mut empty = GrooveTemplate::straight_16th("empty-steps", "空步进", DEFAULT_PPQ)?;
    empty.canonicalize_steps()?;
    assert!(empty.step_at(0).is_none());

    let mut template = build_rich_template();
    template.steps.swap(0, 3);
    template.steps.swap(1, 2);
    template.canonicalize_steps()?;
    let indices: Vec<u32> = template.steps.iter().map(|step| step.step_index).collect();
    assert_eq!(indices, vec![0, 1, 4, 15]);
    assert_eq!(
        template.step_at(4).map(|s| s.timing_offset_ticks),
        Some(-240)
    );
    assert!(template.step_at(2).is_none());

    template.steps.push(GrooveStep::neutral(4));
    assert!(matches!(
        template.canonicalize_steps(),
        Err(GrooveQuantizeError::DuplicateStepIndex { step_index: 4 })
    ));
    Ok(())
}

#[test]
fn boundary_validation_for_grid_ppq_length_and_steps() -> Result<(), GrooveQuantizeError> {
    let min_boundary = GrooveTemplate {
        schema_version: GROOVE_QUANTIZE_SCHEMA_VERSION,
        template_id: "a".to_string(),
        name: "名".repeat(MAX_TEMPLATE_NAME_LEN),
        ppq: MIN_PPQ,
        grid_division: MIN_GRID_DIVISION,
        length_beats: 4,
        swing_amount: MIN_SWING_AMOUNT,
        steps: vec![GrooveStep::neutral(0)],
    };
    min_boundary.validate()?;
    assert_eq!(min_boundary.step_ticks()?, 96);
    assert_eq!(min_boundary.total_steps()?, 1);
    assert_eq!(min_boundary.loop_length_ticks()?, 96);
    assert_eq!(min_boundary.max_abs_timing_offset_ticks(), 12);

    let max_boundary = GrooveTemplate {
        schema_version: GROOVE_QUANTIZE_SCHEMA_VERSION,
        template_id: "Z".repeat(MAX_TEMPLATE_ID_LEN),
        name: "高边界模板".to_string(),
        ppq: MAX_PPQ,
        grid_division: MAX_GRID_DIVISION,
        length_beats: MAX_LENGTH_BEATS,
        swing_amount: MAX_SWING_AMOUNT,
        steps: (0..MAX_GROOVE_STEPS as u32)
            .map(GrooveStep::neutral)
            .collect(),
    };
    max_boundary.validate()?;
    assert_eq!(max_boundary.step_ticks()?, 600);
    assert_eq!(max_boundary.total_steps()?, 1024);
    assert_eq!(max_boundary.loop_length_ticks()?, 614_400);

    let mut odd_ppq = GrooveTemplate::straight_16th("odd-ppq", "奇数刻度", 25)?;
    assert_eq!(odd_ppq.max_abs_timing_offset_ticks(), 12);
    odd_ppq.steps.push(GrooveStep {
        step_index: 0,
        timing_offset_ticks: 13,
        velocity_scale: 1.0,
        gate_scale: 1.0,
    });
    assert!(matches!(
        odd_ppq.validate(),
        Err(GrooveQuantizeError::TimingOffsetOutOfRange {
            step_index: 0,
            offset_ticks: 13,
            max_abs_offset_ticks: 12,
        })
    ));

    let mut bad_grid = GrooveTemplate::straight_16th("bad-grid", "越界细分", DEFAULT_PPQ)?;
    bad_grid.grid_division = 0;
    assert!(matches!(
        bad_grid.step_ticks(),
        Err(GrooveQuantizeError::InvalidGridDivision {
            grid_division: 0,
            ppq: DEFAULT_PPQ,
        })
    ));
    bad_grid.grid_division = MAX_GRID_DIVISION + 1;
    assert!(matches!(
        bad_grid.total_steps(),
        Err(GrooveQuantizeError::InvalidGridDivision {
            grid_division: 65,
            ppq: DEFAULT_PPQ,
        })
    ));

    let mut bad_len = GrooveTemplate::straight_16th("bad-len", "越界拍长", DEFAULT_PPQ)?;
    bad_len.length_beats = MIN_LENGTH_BEATS - 1;
    assert!(matches!(
        bad_len.total_steps(),
        Err(GrooveQuantizeError::InvalidLengthBeats { length_beats: 0 })
    ));
    bad_len.length_beats = MAX_LENGTH_BEATS + 1;
    assert!(matches!(
        bad_len.total_steps(),
        Err(GrooveQuantizeError::InvalidLengthBeats { length_beats: 65 })
    ));

    let mut out_of_bounds = GrooveTemplate::straight_16th("oob", "越界索引", DEFAULT_PPQ)?;
    out_of_bounds.steps.push(GrooveStep::neutral(16));
    assert!(matches!(
        out_of_bounds.validate(),
        Err(GrooveQuantizeError::StepIndexOutOfBounds {
            step_index: 16,
            total_steps: 16,
        })
    ));

    let mut too_many = max_boundary;
    too_many
        .steps
        .push(GrooveStep::neutral(MAX_GROOVE_STEPS as u32));
    assert!(matches!(
        too_many.validate(),
        Err(GrooveQuantizeError::TooManySteps { count: 257 })
    ));
    Ok(())
}

#[test]
fn all_error_variants_render_simplified_chinese_and_implement_error_trait() {
    let errors: Vec<(GrooveQuantizeError, &str)> = vec![
        (
            GrooveQuantizeError::UnsupportedSchemaVersion {
                expected: 1,
                found: 3,
            },
            "不支持的律动模板架构版本",
        ),
        (
            GrooveQuantizeError::InvalidTemplateId {
                id: "bad!".to_string(),
                reason: "非法字符".to_string(),
            },
            "模板标识",
        ),
        (
            GrooveQuantizeError::InvalidTemplateName {
                name: " ".to_string(),
            },
            "模板名称",
        ),
        (
            GrooveQuantizeError::InvalidPpq { ppq: 12 },
            "每四分音符刻度数",
        ),
        (
            GrooveQuantizeError::InvalidGridDivision {
                grid_division: 128,
                ppq: DEFAULT_PPQ,
            },
            "网格细分",
        ),
        (
            GrooveQuantizeError::InvalidLengthBeats { length_beats: 0 },
            "模板拍数长度",
        ),
        (
            GrooveQuantizeError::NonFiniteValue {
                field: "swing_amount",
                value: "NaN".to_string(),
            },
            "非有限浮点数",
        ),
        (
            GrooveQuantizeError::OutOfRange {
                field: "velocity_scale",
                value: "3".to_string(),
                min: "0".to_string(),
                max: "2".to_string(),
            },
            "超出允许范围",
        ),
        (
            GrooveQuantizeError::TooManySteps { count: 257 },
            "律动步进数量",
        ),
        (
            GrooveQuantizeError::StepIndexOutOfBounds {
                step_index: 16,
                total_steps: 16,
            },
            "超出模板总步进数",
        ),
        (
            GrooveQuantizeError::DuplicateStepIndex { step_index: 2 },
            "重复定义",
        ),
        (
            GrooveQuantizeError::UnsortedSteps {
                previous: 5,
                current: 2,
            },
            "严格递增排列",
        ),
        (
            GrooveQuantizeError::TimingOffsetOutOfRange {
                step_index: 1,
                offset_ticks: 300,
                max_abs_offset_ticks: 240,
            },
            "时间偏移",
        ),
        (GrooveQuantizeError::EmptyGrid, "模板总步进数为零"),
        (
            GrooveQuantizeError::SerializeFailed("原因".to_string()),
            "序列化失败",
        ),
        (
            GrooveQuantizeError::DeserializeFailed("原因".to_string()),
            "反序列化失败",
        ),
    ];

    for (err, expected_keyword) in errors {
        let message = err.to_string();
        assert!(
            contains_cjk(&message),
            "预期为简体中文错误文案，实际为：{message}"
        );
        assert!(
            message.contains(expected_keyword),
            "预期错误文案「{message}」包含关键词「{expected_keyword}」"
        );
        let dyn_err: &dyn Error = &err;
        assert!(dyn_err.source().is_none());
    }
}
