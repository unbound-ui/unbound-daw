#[path = "../src/automation_curve_planner/mod.rs"]
mod automation_curve_planner;

use automation_curve_planner::{
    AutomationCurveError, AutomationCurvePlan, DuplicatePolicy, InterpolationMode, Keyframe,
    PlannerConfig,
};
use std::error::Error;

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

struct EditHistory {
    config: PlannerConfig,
    undo_stack: Vec<Vec<Keyframe>>,
    redo_stack: Vec<Vec<Keyframe>>,
    current: Vec<Keyframe>,
}

impl EditHistory {
    fn new(config: PlannerConfig, initial: Vec<Keyframe>) -> Result<Self, AutomationCurveError> {
        let _ = AutomationCurvePlan::build(&initial, config)?;
        Ok(Self {
            config,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            current: initial,
        })
    }

    fn apply_edit(
        &mut self,
        next: Vec<Keyframe>,
    ) -> Result<AutomationCurvePlan, AutomationCurveError> {
        let plan = AutomationCurvePlan::build(&next, self.config)?;
        let previous = std::mem::replace(&mut self.current, next);
        self.undo_stack.push(previous);
        self.redo_stack.clear();
        Ok(plan)
    }

    fn undo(&mut self) -> Result<Option<AutomationCurvePlan>, AutomationCurveError> {
        let Some(previous) = self.undo_stack.pop() else {
            return Ok(None);
        };
        let current = std::mem::replace(&mut self.current, previous);
        self.redo_stack.push(current);
        Ok(Some(AutomationCurvePlan::build(
            &self.current,
            self.config,
        )?))
    }

    fn redo(&mut self) -> Result<Option<AutomationCurvePlan>, AutomationCurveError> {
        let Some(next) = self.redo_stack.pop() else {
            return Ok(None);
        };
        let current = std::mem::replace(&mut self.current, next);
        self.undo_stack.push(current);
        Ok(Some(AutomationCurvePlan::build(
            &self.current,
            self.config,
        )?))
    }

    fn current_plan(&self) -> Result<AutomationCurvePlan, AutomationCurveError> {
        AutomationCurvePlan::build(&self.current, self.config)
    }
}

#[test]
fn interpolation_modes_labels_and_determinism() -> Result<(), AutomationCurveError> {
    assert_eq!(InterpolationMode::Linear.as_label(), "线性");
    assert_eq!(InterpolationMode::Exponential.as_label(), "指数");
    assert_eq!(InterpolationMode::Step.as_label(), "阶跃");
    assert_eq!(InterpolationMode::SCurve.as_label(), "S曲线");

    let config = PlannerConfig::normalized_default();
    let ordered = [
        Keyframe::new(0.0, 0.0, 0.0, InterpolationMode::Linear),
        Keyframe::new(1.0, 1.0, 5.0, InterpolationMode::Exponential),
        Keyframe::new(2.0, 0.25, -5.0, InterpolationMode::Exponential),
        Keyframe::new(3.0, 0.8, 0.0, InterpolationMode::Step),
        Keyframe::new(4.0, 0.1, 8.0, InterpolationMode::SCurve),
        Keyframe::new(5.0, 0.9, -8.0, InterpolationMode::SCurve),
        Keyframe::new(6.0, 0.4, 0.0, InterpolationMode::Linear),
    ];
    let permuted = [
        Keyframe::new(4.0, 0.1, 8.0, InterpolationMode::SCurve),
        Keyframe::new(6.0, 0.4, 0.0, InterpolationMode::Linear),
        Keyframe::new(-0.0, -0.0, -0.0, InterpolationMode::Linear),
        Keyframe::new(2.0, 0.25, -5.0, InterpolationMode::Exponential),
        Keyframe::new(5.0, 0.9, -8.0, InterpolationMode::SCurve),
        Keyframe::new(1.0, 1.0, 5.0, InterpolationMode::Exponential),
        Keyframe::new(3.0, 0.8, 0.0, InterpolationMode::Step),
    ];

    let plan_a = AutomationCurvePlan::build(&ordered, config)?;
    let plan_b = AutomationCurvePlan::build(&permuted, config)?;
    assert_eq!(plan_a.digest().checksum, plan_b.digest().checksum);
    assert_eq!(
        plan_a.digest().hex_checksum(),
        plan_b.digest().hex_checksum()
    );
    assert_eq!(plan_a.digest().hex_checksum().len(), 16);
    assert_eq!(plan_a.config(), &config);
    assert_eq!(plan_a.keyframes().len(), 7);
    assert_eq!(plan_a.segments().len(), 6);

    let samples_a = plan_a.sample_uniform(121)?;
    let samples_b = plan_b.sample_uniform(121)?;
    assert_eq!(samples_a.len(), 121);
    for (sa, sb) in samples_a.iter().zip(samples_b.iter()) {
        assert_eq!(sa.time_s.to_bits(), sb.time_s.to_bits());
        assert_eq!(sa.value.to_bits(), sb.value.to_bits());
        assert_eq!(sa.mode, sb.mode);
    }

    assert!(approx_eq(plan_a.evaluate(0.5)?, 0.5, 1e-12));
    assert!(plan_a.evaluate(1.5)? > 0.625);
    assert!(plan_a.evaluate(2.5)? > 0.525);
    assert!(approx_eq(plan_a.evaluate(3.0)?, 0.8, 1e-12));
    assert!(approx_eq(plan_a.evaluate(3.999_999)?, 0.8, 1e-12));
    assert!(approx_eq(plan_a.evaluate(4.0)?, 0.1, 1e-12));
    assert!(approx_eq(plan_a.evaluate(4.5)?, 0.5, 1e-12));
    assert!(approx_eq(plan_a.evaluate(5.5)?, 0.65, 1e-12));
    Ok(())
}

#[test]
fn exponential_and_scurve_monotonicity_across_tension_regimes() -> Result<(), AutomationCurveError>
{
    let tensions = [-400.0, -25.0, -10.0, -1e-7, 0.0, 1e-7, 10.0, 25.0, 400.0];
    for &tension in &tensions {
        let config = PlannerConfig::new(0.0, 1.0, 500.0, 1e-9, 16, DuplicatePolicy::KeepLast);
        let exp_kf = [
            Keyframe::new(0.0, 0.0, tension, InterpolationMode::Exponential),
            Keyframe::new(1.0, 1.0, 0.0, InterpolationMode::Linear),
        ];
        let exp_plan = AutomationCurvePlan::build(&exp_kf, config)?;
        let exp_samples = exp_plan.sample_uniform(51)?;
        for win in exp_samples.windows(2) {
            assert!(win[0].value.is_finite() && win[1].value.is_finite());
            assert!(win[1].value + 1e-12 >= win[0].value);
            assert!(win[0].value >= 0.0 && win[0].value <= 1.0);
        }
        assert!(approx_eq(exp_samples[0].value, 0.0, 1e-12));
        assert!(approx_eq(exp_samples[50].value, 1.0, 1e-12));

        let scurve_kf = [
            Keyframe::new(0.0, 0.0, tension, InterpolationMode::SCurve),
            Keyframe::new(1.0, 1.0, 0.0, InterpolationMode::Linear),
        ];
        let scurve_plan = AutomationCurvePlan::build(&scurve_kf, config)?;
        let scurve_samples = scurve_plan.sample_uniform(51)?;
        for win in scurve_samples.windows(2) {
            assert!(win[0].value.is_finite() && win[1].value.is_finite());
            assert!(win[1].value + 1e-12 >= win[0].value);
            assert!(win[0].value >= 0.0 && win[0].value <= 1.0);
        }
        assert!(approx_eq(scurve_samples[0].value, 0.0, 1e-12));
        assert!(approx_eq(scurve_samples[25].value, 0.5, 1e-12));
        assert!(approx_eq(scurve_samples[50].value, 1.0, 1e-12));
    }
    Ok(())
}

#[test]
fn boundary_clamping_and_out_of_range_queries() -> Result<(), AutomationCurveError> {
    let config = PlannerConfig::new(-2.0, 4.0, 5.0, 1e-9, 16, DuplicatePolicy::KeepLast);
    let input = [
        Keyframe::new(1.0, -10.0, 20.0, InterpolationMode::Exponential),
        Keyframe::new(3.0, 9.0, -30.0, InterpolationMode::SCurve),
        Keyframe::new(5.0, 2.0, 1.0, InterpolationMode::Linear),
    ];

    let plan = AutomationCurvePlan::build(&input, config)?;
    assert_eq!(plan.digest().clamped_count, 4);
    assert!(approx_eq(plan.digest().min_value, -2.0, 1e-12));
    assert!(approx_eq(plan.digest().max_value, 4.0, 1e-12));
    assert!(approx_eq(plan.digest().start_time_s, 1.0, 1e-12));
    assert!(approx_eq(plan.digest().end_time_s, 5.0, 1e-12));

    assert!(plan.segments()[0].tension_was_clamped);
    assert!(approx_eq(plan.segments()[0].clamped_tension, 5.0, 1e-12));
    assert!(plan.segments()[1].tension_was_clamped);
    assert!(approx_eq(plan.segments()[1].clamped_tension, -5.0, 1e-12));

    assert!(approx_eq(plan.evaluate(0.0)?, -2.0, 1e-12));
    assert!(approx_eq(plan.evaluate(0.999)?, -2.0, 1e-12));
    assert!(approx_eq(plan.evaluate(1.0)?, -2.0, 1e-12));
    assert!(approx_eq(plan.evaluate(5.0)?, 2.0, 1e-12));
    assert!(approx_eq(plan.evaluate(999.0)?, 2.0, 1e-12));

    let single = [Keyframe::new(2.5, 1.5, 0.0, InterpolationMode::Step)];
    let single_plan = AutomationCurvePlan::build(&single, config)?;
    assert!(single_plan.segments().is_empty());
    assert!(approx_eq(single_plan.evaluate(0.0)?, 1.5, 1e-12));
    assert!(approx_eq(single_plan.evaluate(2.5)?, 1.5, 1e-12));
    assert!(approx_eq(single_plan.evaluate(10.0)?, 1.5, 1e-12));
    let single_samples = single_plan.sample_uniform(4)?;
    assert_eq!(single_samples.len(), 4);
    for sample in single_samples {
        assert!(approx_eq(sample.value, 1.5, 1e-12));
        assert_eq!(sample.mode, InterpolationMode::Step);
    }
    Ok(())
}

#[test]
fn duplicate_policies_and_epsilon_boundary() -> Result<(), AutomationCurveError> {
    let cluster = [
        Keyframe::new(1.0, 0.1, 1.0, InterpolationMode::Linear),
        Keyframe::new(1.0 + 4e-6, 0.5, 3.0, InterpolationMode::Exponential),
        Keyframe::new(1.0 + 8e-6, 0.9, 5.0, InterpolationMode::SCurve),
        Keyframe::new(1.0 + 2e-5, 0.2, 0.0, InterpolationMode::Step),
    ];

    let cfg_first = PlannerConfig::new(0.0, 1.0, 10.0, 1e-5, 16, DuplicatePolicy::KeepFirst);
    let plan_first = AutomationCurvePlan::build(&cluster, cfg_first)?;
    assert_eq!(plan_first.keyframes().len(), 2);
    assert_eq!(plan_first.digest().deduplicated_count, 2);
    assert!(approx_eq(plan_first.keyframes()[0].value, 0.1, 1e-12));
    assert_eq!(plan_first.keyframes()[0].mode, InterpolationMode::Linear);

    let cfg_last = PlannerConfig::new(0.0, 1.0, 10.0, 1e-5, 16, DuplicatePolicy::KeepLast);
    let plan_last = AutomationCurvePlan::build(&cluster, cfg_last)?;
    assert_eq!(plan_last.keyframes().len(), 2);
    assert_eq!(plan_last.digest().deduplicated_count, 2);
    assert!(approx_eq(plan_last.keyframes()[0].value, 0.9, 1e-12));
    assert_eq!(plan_last.keyframes()[0].mode, InterpolationMode::SCurve);

    let cfg_avg = PlannerConfig::new(0.0, 1.0, 10.0, 1e-5, 16, DuplicatePolicy::Average);
    let plan_avg = AutomationCurvePlan::build(&cluster, cfg_avg)?;
    assert_eq!(plan_avg.keyframes().len(), 2);
    assert_eq!(plan_avg.digest().deduplicated_count, 2);
    assert!(approx_eq(plan_avg.keyframes()[0].value, 0.5, 1e-12));
    assert!(approx_eq(plan_avg.keyframes()[0].curve_tension, 3.0, 1e-12));
    assert_eq!(plan_avg.keyframes()[0].mode, InterpolationMode::SCurve);

    assert_ne!(plan_first.digest().checksum, plan_last.digest().checksum);
    assert_ne!(plan_last.digest().checksum, plan_avg.digest().checksum);
    Ok(())
}

#[test]
fn nan_and_inf_sanitization_rejects_all_fields() {
    let config = PlannerConfig::normalized_default();
    let bad_values = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY];

    for bad in bad_values {
        let kf_time = [Keyframe::new(bad, 0.5, 0.0, InterpolationMode::Linear)];
        assert_eq!(
            AutomationCurvePlan::build(&kf_time, config),
            Err(AutomationCurveError::NonFiniteKeyframeField {
                field: "时间",
                index: 0,
            })
        );

        let kf_val = [
            Keyframe::new(0.0, 0.2, 0.0, InterpolationMode::Linear),
            Keyframe::new(1.0, bad, 0.0, InterpolationMode::Linear),
        ];
        assert_eq!(
            AutomationCurvePlan::build(&kf_val, config),
            Err(AutomationCurveError::NonFiniteKeyframeField {
                field: "数值",
                index: 1,
            })
        );

        let kf_tension = [Keyframe::new(0.0, 0.5, bad, InterpolationMode::Linear)];
        assert_eq!(
            AutomationCurvePlan::build(&kf_tension, config),
            Err(AutomationCurveError::NonFiniteKeyframeField {
                field: "曲率",
                index: 0,
            })
        );

        let ok_kf = [Keyframe::new(0.0, 0.5, 0.0, InterpolationMode::Linear)];
        let bad_min = PlannerConfig::new(bad, 1.0, 10.0, 1e-9, 16, DuplicatePolicy::KeepLast);
        assert_eq!(
            AutomationCurvePlan::build(&ok_kf, bad_min),
            Err(AutomationCurveError::NonFiniteConfigField {
                field: "值域下限"
            })
        );
        let bad_max = PlannerConfig::new(0.0, bad, 10.0, 1e-9, 16, DuplicatePolicy::KeepLast);
        assert_eq!(
            AutomationCurvePlan::build(&ok_kf, bad_max),
            Err(AutomationCurveError::NonFiniteConfigField {
                field: "值域上限"
            })
        );
        let bad_curv = PlannerConfig::new(0.0, 1.0, bad, 1e-9, 16, DuplicatePolicy::KeepLast);
        assert_eq!(
            AutomationCurvePlan::build(&ok_kf, bad_curv),
            Err(AutomationCurveError::InvalidCurvatureLimit)
        );
        let bad_eps = PlannerConfig::new(0.0, 1.0, 10.0, bad, 16, DuplicatePolicy::KeepLast);
        assert_eq!(
            AutomationCurvePlan::build(&ok_kf, bad_eps),
            Err(AutomationCurveError::InvalidTimeEpsilon)
        );
    }

    let overflow_avg_cfg = PlannerConfig::new(
        -f64::MAX,
        f64::MAX,
        10.0,
        1e-9,
        16,
        DuplicatePolicy::Average,
    );
    let overflow_avg_kf = [
        Keyframe::new(0.0, f64::MAX, 0.0, InterpolationMode::Linear),
        Keyframe::new(0.0, f64::MAX, 0.0, InterpolationMode::Linear),
    ];
    assert_eq!(
        AutomationCurvePlan::build(&overflow_avg_kf, overflow_avg_cfg),
        Err(AutomationCurveError::NonFiniteOutput)
    );
}

#[test]
fn multipoint_editing_undo_redo_and_failed_edit_isolation() -> Result<(), AutomationCurveError> {
    let config = PlannerConfig::normalized_default();
    let probe_times = [0.0, 0.25, 0.5, 0.75, 1.0, 1.5, 2.0, 3.0];

    let v0 = vec![
        Keyframe::new(0.0, 0.0, 0.0, InterpolationMode::Linear),
        Keyframe::new(2.0, 1.0, 0.0, InterpolationMode::Linear),
    ];
    let mut history = EditHistory::new(config, v0)?;
    let p0 = history.current_plan()?;
    let eval0 = p0.evaluate_batch(&probe_times)?;

    let v1 = vec![
        Keyframe::new(0.0, 0.0, 0.0, InterpolationMode::Linear),
        Keyframe::new(1.0, 0.8, 3.0, InterpolationMode::Exponential),
        Keyframe::new(2.0, 0.2, 0.0, InterpolationMode::SCurve),
        Keyframe::new(3.0, 1.0, 0.0, InterpolationMode::Linear),
    ];
    let p1 = history.apply_edit(v1)?;
    let eval1 = p1.evaluate_batch(&probe_times)?;
    assert_ne!(p0.digest().checksum, p1.digest().checksum);

    let v2 = vec![
        Keyframe::new(3.0, 0.9, 0.0, InterpolationMode::Linear),
        Keyframe::new(0.0, 0.1, 0.0, InterpolationMode::Step),
        Keyframe::new(1.5, 0.6, -2.0, InterpolationMode::SCurve),
    ];
    let p2 = history.apply_edit(v2)?;
    let eval2 = p2.evaluate_batch(&probe_times)?;
    assert_ne!(p1.digest().checksum, p2.digest().checksum);

    let invalid = vec![Keyframe::new(0.0, f64::NAN, 0.0, InterpolationMode::Linear)];
    assert!(history.apply_edit(invalid).is_err());
    assert_eq!(
        history.current_plan()?.digest().checksum,
        p2.digest().checksum
    );

    let undone_1 = history.undo()?;
    assert!(undone_1.is_some());
    if let Some(plan) = undone_1 {
        assert_eq!(plan.digest().checksum, p1.digest().checksum);
        assert_eq!(plan.evaluate_batch(&probe_times)?, eval1);
    }

    let undone_0 = history.undo()?;
    assert!(undone_0.is_some());
    if let Some(plan) = undone_0 {
        assert_eq!(plan.digest().checksum, p0.digest().checksum);
        assert_eq!(plan.evaluate_batch(&probe_times)?, eval0);
    }
    assert!(history.undo()?.is_none());

    let redone_1 = history.redo()?;
    assert!(redone_1.is_some());
    if let Some(plan) = redone_1 {
        assert_eq!(plan.digest().checksum, p1.digest().checksum);
        assert_eq!(plan.evaluate_batch(&probe_times)?, eval1);
    }

    let v3 = vec![
        Keyframe::new(0.0, 0.3, 0.0, InterpolationMode::Linear),
        Keyframe::new(3.0, 0.7, 0.0, InterpolationMode::Linear),
    ];
    let p3 = history.apply_edit(v3)?;
    assert!(history.redo()?.is_none());
    assert_ne!(p3.digest().checksum, p2.digest().checksum);
    assert_ne!(eval2, p3.evaluate_batch(&probe_times)?);
    Ok(())
}

#[test]
fn all_error_paths_and_chinese_display_messages() -> Result<(), AutomationCurveError> {
    let config = PlannerConfig::normalized_default();
    let ok_kf = [Keyframe::new(0.0, 0.5, 0.0, InterpolationMode::Linear)];

    let too_many_cfg = PlannerConfig::new(0.0, 1.0, 10.0, 1e-9, 2, DuplicatePolicy::KeepLast);
    let three_kf = [
        Keyframe::new(0.0, 0.0, 0.0, InterpolationMode::Linear),
        Keyframe::new(1.0, 0.5, 0.0, InterpolationMode::Linear),
        Keyframe::new(2.0, 1.0, 0.0, InterpolationMode::Linear),
    ];
    let zero_max_cfg = PlannerConfig::new(0.0, 1.0, 10.0, 1e-9, 0, DuplicatePolicy::KeepLast);
    let bad_range_cfg = PlannerConfig::new(1.5, 0.5, 10.0, 1e-9, 8, DuplicatePolicy::KeepLast);
    let neg_curv_cfg = PlannerConfig::new(0.0, 1.0, -0.5, 1e-9, 8, DuplicatePolicy::KeepLast);
    let neg_eps_cfg = PlannerConfig::new(0.0, 1.0, 10.0, -1e-6, 8, DuplicatePolicy::KeepLast);

    let plan = AutomationCurvePlan::build(&ok_kf, config)?;

    let errors = [
        AutomationCurvePlan::build(&[], config),
        AutomationCurvePlan::build(&three_kf, too_many_cfg),
        AutomationCurvePlan::build(&ok_kf, zero_max_cfg),
        AutomationCurvePlan::build(&ok_kf, bad_range_cfg),
        AutomationCurvePlan::build(&ok_kf, neg_curv_cfg),
        AutomationCurvePlan::build(&ok_kf, neg_eps_cfg),
        AutomationCurvePlan::build(
            &[Keyframe::new(-0.25, 0.5, 0.0, InterpolationMode::Linear)],
            config,
        ),
    ];
    assert_eq!(errors[0], Err(AutomationCurveError::EmptyKeyframes));
    assert_eq!(
        errors[1],
        Err(AutomationCurveError::TooManyKeyframes { count: 3, max: 2 })
    );
    assert_eq!(errors[2], Err(AutomationCurveError::InvalidMaxKeyframes));
    assert_eq!(errors[3], Err(AutomationCurveError::InvalidValueRange));
    assert_eq!(errors[4], Err(AutomationCurveError::InvalidCurvatureLimit));
    assert_eq!(errors[5], Err(AutomationCurveError::InvalidTimeEpsilon));
    assert_eq!(
        errors[6],
        Err(AutomationCurveError::NegativeKeyframeTime { index: 0 })
    );

    assert_eq!(
        plan.evaluate(f64::NAN),
        Err(AutomationCurveError::InvalidQueryTime)
    );
    assert_eq!(
        plan.evaluate(f64::INFINITY),
        Err(AutomationCurveError::InvalidQueryTime)
    );
    assert_eq!(
        plan.evaluate(f64::NEG_INFINITY),
        Err(AutomationCurveError::InvalidQueryTime)
    );
    assert_eq!(
        plan.evaluate(-1e-9),
        Err(AutomationCurveError::InvalidQueryTime)
    );
    assert_eq!(
        plan.evaluate_batch(&[0.0, f64::NAN]),
        Err(AutomationCurveError::InvalidQueryTime)
    );
    assert_eq!(
        plan.sample_uniform(0),
        Err(AutomationCurveError::InvalidSampleCount)
    );
    assert_eq!(
        plan.sample_uniform(1),
        Err(AutomationCurveError::InvalidSampleCount)
    );

    let all_variants = [
        AutomationCurveError::EmptyKeyframes,
        AutomationCurveError::TooManyKeyframes { count: 3, max: 2 },
        AutomationCurveError::NonFiniteKeyframeField {
            field: "数值",
            index: 0,
        },
        AutomationCurveError::NegativeKeyframeTime { index: 0 },
        AutomationCurveError::NonFiniteConfigField {
            field: "值域下限"
        },
        AutomationCurveError::InvalidValueRange,
        AutomationCurveError::InvalidCurvatureLimit,
        AutomationCurveError::InvalidTimeEpsilon,
        AutomationCurveError::InvalidMaxKeyframes,
        AutomationCurveError::InvalidSampleCount,
        AutomationCurveError::InvalidQueryTime,
        AutomationCurveError::NonFiniteOutput,
    ];
    for err in &all_variants {
        let text = err.to_string();
        assert!(!text.is_empty());
        assert!(text.chars().any(|ch| ch as u32 >= 0x4E00));
        let as_dyn: &dyn Error = err;
        assert!(as_dyn.source().is_none());
    }
    Ok(())
}
