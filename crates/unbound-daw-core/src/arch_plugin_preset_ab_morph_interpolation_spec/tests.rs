use super::{
    AbMorphEngine, DiscretePolicy, MissingParamPolicy, MorphCurve, MorphError, MorphGroup,
    MorphGroupId, MorphSmoother, ParamId, ParamKind, ParamMorphOverride, ParameterDescriptor,
    PresetId, PresetSnapshot,
};
use std::collections::BTreeMap;

fn sample_engine() -> AbMorphEngine {
    let mut engine = AbMorphEngine::new();
    if let Ok(gid) = MorphGroupId::new("osc")
        && let Ok(group) = MorphGroup::new(gid, "振荡器", 1.0, 0.0)
    {
        let _ = engine.add_group(group);
    }
    if let Ok(gid) = MorphGroupId::new("fx")
        && let Ok(group) = MorphGroup::new(gid, "效果器", 1.0, 0.0)
    {
        let _ = engine.add_group(group);
    }

    if let (Ok(id), Ok(gid)) = (ParamId::new("cutoff"), MorphGroupId::new("osc"))
        && let Ok(desc) = ParameterDescriptor::new(
            id,
            "截止频率",
            ParamKind::Logarithmic,
            20.0,
            20_000.0,
            0.5,
            "Hz",
            Some(gid),
        )
    {
        let _ = engine.register_descriptor(desc);
    }
    if let (Ok(id), Ok(gid)) = (ParamId::new("mix"), MorphGroupId::new("fx"))
        && let Ok(desc) = ParameterDescriptor::new(
            id,
            "干湿比",
            ParamKind::ContinuousLinear,
            0.0,
            100.0,
            0.5,
            "%",
            Some(gid),
        )
    {
        let _ = engine.register_descriptor(desc);
    }
    if let Ok(id) = ParamId::new("bypass")
        && let Ok(desc) = ParameterDescriptor::new(
            id,
            "旁通开关",
            ParamKind::BooleanToggle,
            0.0,
            1.0,
            0.0,
            "",
            None,
        )
    {
        let _ = engine.register_descriptor(desc);
    }
    if let Ok(id) = ParamId::new("mode")
        && let Ok(desc) = ParameterDescriptor::new(
            id,
            "滤波模式",
            ParamKind::EnumChoice { variants: 4 },
            0.0,
            3.0,
            0.0,
            "",
            None,
        )
    {
        let _ = engine.register_descriptor(desc);
    }
    engine
}

fn build_preset(
    preset_id: &str,
    name: &str,
    plugin_id: &str,
    schema_version: u32,
    entries: &[(&str, f64)],
) -> Result<PresetSnapshot, MorphError> {
    let mut values = BTreeMap::new();
    for (k, v) in entries {
        values.insert(ParamId::new(k)?, *v);
    }
    PresetSnapshot::new(
        PresetId::new(preset_id)?,
        name,
        plugin_id,
        schema_version,
        values,
    )
}

#[test]
fn curve_evaluation_and_equal_power_conservation() {
    let curves = [
        MorphCurve::Linear,
        MorphCurve::EqualPower,
        MorphCurve::SmoothStep,
        MorphCurve::SmootherStep,
        MorphCurve::EaseInCubic,
        MorphCurve::EaseOutCubic,
        MorphCurve::Exponential { tension: 3.0 },
        MorphCurve::StepMidpoint,
    ];
    for curve in curves {
        let start = curve.evaluate(0.0);
        let end = curve.evaluate(1.0);
        assert_eq!(start, Ok(0.0));
        assert_eq!(end, Ok(1.0));
    }
    let gains = MorphCurve::equal_power_gains(0.37);
    assert!(gains.is_ok());
    if let Ok((ga, gb)) = gains {
        let power = ga * ga + gb * gb;
        assert!((power - 1.0).abs() < 1e-12);
    }
    assert!(matches!(
        MorphCurve::Exponential { tension: 0.0 }.validate(),
        Err(MorphError::InvalidCurveTension { .. })
    ));
}

#[test]
fn logarithmic_interpolation_and_discrete_policies() {
    let mut engine = sample_engine();
    let a = build_preset(
        "preset_a",
        "温暖贝斯",
        "unbound.synth",
        1,
        &[
            ("cutoff", 0.0),
            ("mix", 0.2),
            ("bypass", 0.0),
            ("mode", 0.0),
        ],
    );
    let b = build_preset(
        "preset_b",
        "明亮主音",
        "unbound.synth",
        1,
        &[
            ("cutoff", 1.0),
            ("mix", 0.8),
            ("bypass", 1.0),
            ("mode", 1.0),
        ],
    );
    assert!(a.is_ok() && b.is_ok());
    if let (Ok(pa), Ok(pb)) = (a, b) {
        assert_eq!(engine.load_slot_a(pa), Ok(()));
        assert_eq!(engine.load_slot_b(pb), Ok(()));
    }

    let mid = engine.evaluate_at(0.5);
    assert!(mid.is_ok());
    if let Ok(res) = mid {
        if let Ok(id) = ParamId::new("cutoff") {
            let hz = res.physical_values.get(&id).copied().unwrap_or(0.0);
            let geometric_mean = (20.0_f64 * 20_000.0_f64).sqrt();
            assert!((hz - geometric_mean).abs() < 1e-6);
        }
        if let Ok(id) = ParamId::new("mode") {
            assert_eq!(res.normalized_values.get(&id).copied(), Some(1.0));
        }
    }

    assert_eq!(
        engine.set_default_discrete_policy(DiscretePolicy::QuantizedSweep),
        Ok(())
    );
    let swept = engine.evaluate_at(0.34);
    assert!(swept.is_ok());
    if let (Ok(res), Ok(mode_id)) = (swept, ParamId::new("mode")) {
        let val = res.normalized_values.get(&mode_id).copied().unwrap_or(-1.0);
        assert!((val - (1.0 / 3.0)).abs() < 1e-9);
    }
}

#[test]
fn group_weight_lock_and_override_invert() {
    let mut engine = sample_engine();
    let a = build_preset(
        "a",
        "预设A",
        "unbound.synth",
        1,
        &[
            ("cutoff", 0.0),
            ("mix", 0.0),
            ("bypass", 0.0),
            ("mode", 0.0),
        ],
    );
    let b = build_preset(
        "b",
        "预设B",
        "unbound.synth",
        1,
        &[
            ("cutoff", 1.0),
            ("mix", 1.0),
            ("bypass", 1.0),
            ("mode", 1.0),
        ],
    );
    if let (Ok(pa), Ok(pb)) = (a, b) {
        assert_eq!(engine.load_slot_a(pa), Ok(()));
        assert_eq!(engine.load_slot_b(pb), Ok(()));
    }

    if let Ok(osc) = MorphGroupId::new("osc") {
        assert_eq!(engine.set_group_locked(&osc, true), Ok(()));
    }
    if let Ok(mix_id) = ParamId::new("mix") {
        assert_eq!(
            engine.set_param_override(
                &mix_id,
                ParamMorphOverride {
                    locked: false,
                    weight: 0.5,
                    invert_direction: true,
                    curve_override: Some(MorphCurve::Linear),
                    discrete_override: None,
                },
            ),
            Ok(())
        );
    }

    let eval = engine.evaluate_at(0.4);
    assert!(eval.is_ok());
    if let (Ok(res), Ok(cutoff_id), Ok(mix_id)) =
        (eval, ParamId::new("cutoff"), ParamId::new("mix"))
    {
        assert_eq!(res.normalized_values.get(&cutoff_id).copied(), Some(0.0));
        assert!(res.locked_params.contains(&cutoff_id));
        let mix = res.normalized_values.get(&mix_id).copied().unwrap_or(-1.0);
        assert!((mix - 0.8).abs() < 1e-9);
    }
}

#[test]
fn swap_ab_preserves_audible_state_and_rollback_restores() {
    let mut engine = sample_engine();
    let a = build_preset(
        "a",
        "槽位A",
        "unbound.synth",
        2,
        &[
            ("cutoff", 0.1),
            ("mix", 0.2),
            ("bypass", 0.0),
            ("mode", 0.0),
        ],
    );
    let b = build_preset(
        "b",
        "槽位B",
        "unbound.synth",
        2,
        &[
            ("cutoff", 0.9),
            ("mix", 0.8),
            ("bypass", 1.0),
            ("mode", 1.0),
        ],
    );
    if let (Ok(pa), Ok(pb)) = (a, b) {
        assert_eq!(engine.load_slot_a(pa), Ok(()));
        assert_eq!(engine.load_slot_b(pb), Ok(()));
    }
    assert_eq!(engine.set_morph_position(0.3), Ok(()));
    let before = engine.evaluate();
    assert_eq!(engine.swap_ab(), Ok(()));
    assert!((engine.position() - 0.7).abs() < 1e-12);
    let after = engine.evaluate();
    if let (Ok(res_before), Ok(res_after), Ok(mix_id)) = (before, after, ParamId::new("mix")) {
        let m1 = res_before
            .normalized_values
            .get(&mix_id)
            .copied()
            .unwrap_or(0.0);
        let m2 = res_after
            .normalized_values
            .get(&mix_id)
            .copied()
            .unwrap_or(0.0);
        assert!((m1 - m2).abs() < 1e-9);
    }

    let rolled = engine.rollback();
    assert!(rolled.is_ok());
    assert!((engine.position() - 0.3).abs() < 1e-12);
}

#[test]
fn compatibility_and_missing_param_policies() {
    let mut engine = sample_engine();
    let a = build_preset("a", "A", "plugin.one", 1, &[("cutoff", 0.2), ("mix", 0.5)]);
    let b = build_preset("b", "B", "plugin.two", 1, &[("cutoff", 0.8)]);
    if let (Ok(pa), Ok(pb)) = (a, b) {
        assert_eq!(engine.load_slot_a(pa), Ok(()));
        let err = engine.load_slot_b(pb);
        assert!(matches!(err, Err(MorphError::PluginMismatch { .. })));
        if let Err(e) = err {
            assert!(e.to_string().contains("插件不一致"));
        }
    }

    let b_ok = build_preset("b2", "B2", "plugin.one", 1, &[("cutoff", 0.8)]);
    if let Ok(pb) = b_ok {
        assert_eq!(engine.load_slot_b(pb), Ok(()));
    }
    engine.set_missing_policy(MissingParamPolicy::StrictReject);
    assert!(matches!(
        engine.evaluate_at(0.5),
        Err(MorphError::MissingParameterStrict { .. })
    ));

    engine.set_missing_policy(MissingParamPolicy::FallbackToDefault);
    let eval = engine.evaluate_at(0.5);
    assert!(eval.is_ok());
    if let Ok(res) = eval {
        assert!(!res.warnings.is_empty());
        assert!(res.render_summary_zh().contains("形变位置"));
    }
}

#[test]
fn smoother_and_block_plan_generate_bounded_events() {
    let mut engine = sample_engine();
    let a = build_preset(
        "a",
        "起始",
        "unbound.synth",
        1,
        &[
            ("cutoff", 0.0),
            ("mix", 0.0),
            ("bypass", 0.0),
            ("mode", 0.0),
        ],
    );
    let b = build_preset(
        "b",
        "目标",
        "unbound.synth",
        1,
        &[
            ("cutoff", 1.0),
            ("mix", 1.0),
            ("bypass", 1.0),
            ("mode", 1.0),
        ],
    );
    if let (Ok(pa), Ok(pb)) = (a, b) {
        assert_eq!(engine.load_slot_a(pa), Ok(()));
        assert_eq!(engine.load_slot_b(pb), Ok(()));
    }
    let smoother_res = MorphSmoother::new(0.0, 48_000, 1.0, 0.05);
    assert!(smoother_res.is_ok());
    if let Ok(mut smoother) = smoother_res {
        assert_eq!(smoother.set_target(1.0), Ok(()));
        let plan = engine.plan_block_morph(&mut smoother, 64, 0.02);
        assert!(plan.is_ok());
        if let Ok(p) = plan {
            assert_eq!(p.block_size, 64);
            assert!(p.end_position > p.start_position);
            assert!(!p.events.is_empty());
        }
    }

    let diff = engine.diff_ab();
    assert!(diff.is_ok());
    if let Ok(d) = diff {
        assert_eq!(d.changed_params, 4);
        assert!(d.render_summary_zh().contains("存在差异 4 个"));
    }

    let audit = engine.audit();
    assert!(audit.is_ready);
    assert!(audit.render_summary_zh().contains("就绪"));
}
