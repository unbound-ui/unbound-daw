use super::*;

#[test]
fn scope_domain_classification_matches_console_semantics() {
    assert!(!ScopeDomain::Fader.is_discrete());
    assert!(!ScopeDomain::Pan.is_discrete());
    assert!(!ScopeDomain::Eq.is_discrete());
    assert!(!ScopeDomain::Dynamics.is_discrete());
    assert!(!ScopeDomain::AuxSend.is_discrete());
    assert!(!ScopeDomain::Preamp.is_discrete());
    assert!(ScopeDomain::Mute.is_discrete());
    assert!(ScopeDomain::Solo.is_discrete());
    assert!(ScopeDomain::Routing.is_discrete());
    assert!(ScopeDomain::InsertBypass.is_discrete());
    assert_eq!(ScopeDomain::all_domains().len(), 10);
}

#[test]
fn crossfade_curve_endpoints_and_monotonicity() {
    let curves = [
        CrossfadeCurve::Linear,
        CrossfadeCurve::EqualPower,
        CrossfadeCurve::SCurve,
        CrossfadeCurve::Step,
        CrossfadeCurve::FastIn,
        CrossfadeCurve::FastOut,
    ];
    for curve in curves {
        let start = curve.evaluate(0.0);
        let mid = curve.evaluate(0.5);
        let end = curve.evaluate(1.0);
        assert!(start.is_ok());
        assert!(mid.is_ok());
        assert!(end.is_ok());
        let s = start.ok().unwrap_or(-1.0);
        let m = mid.ok().unwrap_or(-1.0);
        let e = end.ok().unwrap_or(-1.0);
        assert!((s - 0.0).abs() < 1e-12);
        assert!((e - 1.0).abs() < 1e-12);
        assert!(s <= m && m <= e);
    }
    assert!(CrossfadeCurve::Linear.evaluate(-0.01).is_err());
    assert!(CrossfadeCurve::Linear.evaluate(1.01).is_err());
    assert!(CrossfadeCurve::SCurve.evaluate(f64::NAN).is_err());
}

#[test]
fn scope_filter_precedence_and_cleanup() {
    let mut filter = ScopeFilterConfig::new();
    filter.add_global_safe(ScopeDomain::Preamp);
    assert!(filter.add_channel_full_safe(2).is_ok());
    assert!(filter.add_channel_isolate(3, ScopeDomain::Fader).is_ok());

    assert_eq!(
        filter.evaluate_decision(2, ScopeDomain::Preamp),
        RecallDecision::SkippedGlobalSafe
    );
    assert_eq!(
        filter.evaluate_decision(2, ScopeDomain::Fader),
        RecallDecision::SkippedChannelFullSafe
    );
    assert_eq!(
        filter.evaluate_decision(3, ScopeDomain::Fader),
        RecallDecision::SkippedChannelIsolate
    );
    assert_eq!(
        filter.evaluate_decision(3, ScopeDomain::Pan),
        RecallDecision::Applied
    );

    assert!(filter.remove_channel_isolate(3, ScopeDomain::Fader));
    assert!(!filter.channel_isolates.contains_key(&3));
    assert!(filter.validate().is_ok());
}

#[test]
fn recall_plan_summary_and_sampling() {
    let mut filter = ScopeFilterConfig::new();
    filter.add_global_safe(ScopeDomain::Preamp);
    assert!(filter.add_channel_full_safe(2).is_ok());
    assert!(filter.add_channel_isolate(3, ScopeDomain::Eq).is_ok());

    let policy = CrossfadePolicy::standard();
    let specs = [
        RecallParameterSpec {
            channel_id: 1,
            domain: ScopeDomain::Fader,
            value: ParameterValue::Scalar {
                current: -12.0,
                target: 0.0,
            },
            duration_override_ms: Some(400),
            curve_override: Some(CrossfadeCurve::Linear),
        },
        RecallParameterSpec {
            channel_id: 1,
            domain: ScopeDomain::Preamp,
            value: ParameterValue::Scalar {
                current: 20.0,
                target: 35.0,
            },
            duration_override_ms: None,
            curve_override: None,
        },
        RecallParameterSpec {
            channel_id: 2,
            domain: ScopeDomain::Mute,
            value: ParameterValue::Toggle {
                current: false,
                target: true,
            },
            duration_override_ms: None,
            curve_override: None,
        },
        RecallParameterSpec {
            channel_id: 3,
            domain: ScopeDomain::Eq,
            value: ParameterValue::Scalar {
                current: 0.0,
                target: 3.0,
            },
            duration_override_ms: None,
            curve_override: None,
        },
        RecallParameterSpec {
            channel_id: 4,
            domain: ScopeDomain::Mute,
            value: ParameterValue::Toggle {
                current: false,
                target: true,
            },
            duration_override_ms: None,
            curve_override: None,
        },
    ];

    let summary_res = build_recall_plan(&specs, &filter, &policy);
    assert!(summary_res.is_ok());
    let summary = match summary_res {
        Ok(s) => s,
        Err(_) => return,
    };

    assert_eq!(summary.total_items, 5);
    assert_eq!(summary.applied_count, 2);
    assert_eq!(summary.skipped_global_safe_count, 1);
    assert_eq!(summary.skipped_channel_full_safe_count, 1);
    assert_eq!(summary.skipped_channel_isolate_count, 1);
    assert_eq!(summary.max_effective_duration_ms, 400);

    let half_fader = sample_recall_item(&summary.items[0], 200, &policy);
    assert_eq!(half_fader, Ok(SampledRecallValue::Scalar(-6.0)));

    let protected_preamp = sample_recall_item(&summary.items[1], 1000, &policy);
    assert_eq!(protected_preamp, Ok(SampledRecallValue::Scalar(20.0)));

    let applied_mute = sample_recall_item(&summary.items[4], 0, &policy);
    assert_eq!(applied_mute, Ok(SampledRecallValue::Toggle(true)));
}

#[test]
fn policy_and_validation_reject_invalid_inputs_in_chinese() {
    let mut policy = CrossfadePolicy::standard();
    policy.min_duration_ms = 500;
    policy.max_duration_ms = 100;
    let err = policy.validate();
    assert!(err.is_err());
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("淡变时长范围无效"));
    }

    let std_policy = CrossfadePolicy::standard();
    let discrete_err = std_policy.resolve_duration_ms(ScopeDomain::Mute, Some(50));
    assert!(discrete_err.is_err());
    if let Err(e) = discrete_err {
        assert!(e.to_string().contains("离散作用域"));
    }

    let mut filter = ScopeFilterConfig::new();
    let ch_err = filter.add_channel_full_safe(0);
    assert!(ch_err.is_err());
    if let Err(e) = ch_err {
        assert!(e.to_string().contains("通道编号"));
    }

    let dup_specs = [
        RecallParameterSpec {
            channel_id: 1,
            domain: ScopeDomain::Fader,
            value: ParameterValue::Scalar {
                current: 0.0,
                target: 1.0,
            },
            duration_override_ms: None,
            curve_override: None,
        },
        RecallParameterSpec {
            channel_id: 1,
            domain: ScopeDomain::Fader,
            value: ParameterValue::Scalar {
                current: 0.0,
                target: 2.0,
            },
            duration_override_ms: None,
            curve_override: None,
        },
    ];
    let dup_err = build_recall_plan(&dup_specs, &filter, &std_policy);
    assert!(dup_err.is_err());
    if let Err(e) = dup_err {
        assert!(e.to_string().contains("重复目标"));
    }

    let mismatch_specs = [RecallParameterSpec {
        channel_id: 1,
        domain: ScopeDomain::Mute,
        value: ParameterValue::Scalar {
            current: 0.0,
            target: 1.0,
        },
        duration_override_ms: None,
        curve_override: None,
    }];
    let mismatch_err = build_recall_plan(&mismatch_specs, &filter, &std_policy);
    assert!(mismatch_err.is_err());
    if let Err(e) = mismatch_err {
        assert!(e.to_string().contains("参数值类型与作用域不匹配"));
    }
}

#[test]
fn discrete_crossfade_respects_switch_point_when_enabled() {
    let mut policy = CrossfadePolicy::standard();
    policy.allow_discrete_crossfade = true;
    policy.discrete_switch_point = 0.6;
    assert!(policy.validate().is_ok());

    let item = RecallPlanItem {
        channel_id: 5,
        domain: ScopeDomain::Mute,
        decision: RecallDecision::Applied,
        effective_duration_ms: 100,
        effective_curve: CrossfadeCurve::Step,
        value: ParameterValue::Toggle {
            current: false,
            target: true,
        },
    };
    assert_eq!(
        sample_recall_item(&item, 59, &policy),
        Ok(SampledRecallValue::Toggle(false))
    );
    assert_eq!(
        sample_recall_item(&item, 60, &policy),
        Ok(SampledRecallValue::Toggle(true))
    );
}
