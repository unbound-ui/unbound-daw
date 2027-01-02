use super::{
    ModulationBudget, ModulationGuardError, ModulationPolarity, ModulationRingRouteGuard,
    ModulationRoute, ModulationRouteId, ParamKey, PluginSlotId,
};
use std::collections::BTreeSet;
use std::error::Error;

#[test]
fn empty_graph_compiles_cleanly() -> Result<(), Box<dyn Error>> {
    let guard = ModulationRingRouteGuard::with_default_budget();
    assert_eq!(guard.active_route_count(), 0);
    assert_eq!(guard.total_route_count(), 0);
    assert!(guard.detect_cycle().is_none());
    let plan = guard.validate_and_compile()?;
    assert!(plan.order.is_empty());
    assert!(plan.steps.is_empty());
    assert!(plan.stages.is_empty());
    assert_eq!(plan.max_observed_depth, 0);
    assert_eq!(plan.max_observed_fan_out, 0);
    assert_eq!(plan.max_observed_fan_in, 0);
    assert_eq!(plan.active_route_count, 0);
    assert_eq!(plan.disabled_route_count, 0);
    Ok(())
}

#[test]
fn invalid_budget_parameters_are_rejected() {
    let cases = [
        ModulationBudget {
            max_depth: 0,
            ..ModulationBudget::default()
        },
        ModulationBudget {
            max_fan_out: 0,
            ..ModulationBudget::default()
        },
        ModulationBudget {
            max_fan_in: 0,
            ..ModulationBudget::default()
        },
        ModulationBudget {
            max_total_routes: 0,
            ..ModulationBudget::default()
        },
        ModulationBudget {
            max_cycle_report_len: 1,
            ..ModulationBudget::default()
        },
    ];
    for budget in cases {
        let res = ModulationRingRouteGuard::new(budget);
        assert!(matches!(
            res,
            Err(ModulationGuardError::InvalidBudget { .. })
        ));
        if let Err(err) = res {
            assert!(err.to_string().contains("调制预算配置无效"));
        }
    }
}

#[test]
fn invalid_route_weights_are_rejected() {
    let p1 = ParamKey::new(1, 0);
    let p2 = ParamKey::new(2, 0);
    let mut guard = ModulationRingRouteGuard::with_default_budget();

    let nan_route = ModulationRoute::new(1, p1, p2, f64::NAN, ModulationPolarity::Bipolar);
    assert!(matches!(
        guard.try_add_route(nan_route),
        Err(ModulationGuardError::InvalidRoute { .. })
    ));

    let inf_route = ModulationRoute::new(2, p1, p2, f64::INFINITY, ModulationPolarity::Bipolar);
    assert!(matches!(
        guard.try_add_route(inf_route),
        Err(ModulationGuardError::InvalidRoute { .. })
    ));

    let over_route = ModulationRoute::new(3, p1, p2, 1.2, ModulationPolarity::Unipolar);
    assert!(matches!(
        guard.try_add_route(over_route),
        Err(ModulationGuardError::InvalidRoute { .. })
    ));

    let neg_unipolar = ModulationRoute::new(4, p1, p2, -0.3, ModulationPolarity::Unipolar);
    assert!(matches!(
        guard.try_add_route(neg_unipolar),
        Err(ModulationGuardError::InvalidRoute { .. })
    ));

    let neg_bipolar = ModulationRoute::new(5, p1, p2, -0.5, ModulationPolarity::Bipolar);
    assert!(guard.try_add_route(neg_bipolar).is_ok());
}

#[test]
fn self_modulation_and_duplicates_are_blocked() -> Result<(), Box<dyn Error>> {
    let p1 = ParamKey::new(1, 0);
    let p2 = ParamKey::new(2, 1);
    let mut guard = ModulationRingRouteGuard::with_default_budget();

    let self_err = guard.try_add_route(ModulationRoute::new(
        1,
        p1,
        p1,
        0.5,
        ModulationPolarity::Unipolar,
    ));
    assert!(matches!(
        self_err,
        Err(ModulationGuardError::SelfModulation { .. })
    ));
    if let Err(err) = self_err {
        assert!(err.to_string().contains("自调制环路拦截"));
    }

    guard.try_add_route(ModulationRoute::new(
        10,
        p1,
        p2,
        0.4,
        ModulationPolarity::Bipolar,
    ))?;

    let dup_id = guard.try_add_route(ModulationRoute::new(
        10,
        p2,
        ParamKey::new(3, 0),
        0.2,
        ModulationPolarity::Bipolar,
    ));
    assert!(matches!(
        dup_id,
        Err(ModulationGuardError::DuplicateRouteId { .. })
    ));

    let dup_edge = guard.try_add_route(ModulationRoute::new(
        11,
        p1,
        p2,
        0.8,
        ModulationPolarity::Unipolar,
    ));
    assert!(matches!(
        dup_edge,
        Err(ModulationGuardError::DuplicateEdge { .. })
    ));
    assert_eq!(guard.active_route_count(), 1);
    Ok(())
}

#[test]
fn two_hop_and_multi_hop_cycles_are_intercepted_atomically() -> Result<(), Box<dyn Error>> {
    let a = ParamKey::new(1, 0);
    let b = ParamKey::new(2, 0);
    let c = ParamKey::new(3, 0);
    let d = ParamKey::new(4, 0);
    let mut guard = ModulationRingRouteGuard::with_default_budget();

    guard.try_add_route(ModulationRoute::new(
        1,
        a,
        b,
        0.5,
        ModulationPolarity::Bipolar,
    ))?;
    let two_hop_err = guard.try_add_route(ModulationRoute::new(
        2,
        b,
        a,
        0.5,
        ModulationPolarity::Bipolar,
    ));
    assert!(matches!(
        two_hop_err,
        Err(ModulationGuardError::CycleDetected { .. })
    ));
    if let Err(ModulationGuardError::CycleDetected { cycle, route_ids }) = two_hop_err {
        assert_eq!(cycle, vec![a, b, a]);
        assert_eq!(route_ids, vec![ModulationRouteId(1), ModulationRouteId(2)]);
    }
    assert_eq!(guard.active_route_count(), 1);
    assert!(guard.get_route(ModulationRouteId(2)).is_none());

    guard.try_add_route(ModulationRoute::new(
        3,
        b,
        c,
        0.5,
        ModulationPolarity::Bipolar,
    ))?;
    guard.try_add_route(ModulationRoute::new(
        4,
        c,
        d,
        0.5,
        ModulationPolarity::Bipolar,
    ))?;
    let four_hop_err = guard.try_add_route(ModulationRoute::new(
        5,
        d,
        a,
        0.5,
        ModulationPolarity::Bipolar,
    ));
    assert!(matches!(
        four_hop_err,
        Err(ModulationGuardError::CycleDetected { .. })
    ));
    if let Err(err) = four_hop_err {
        assert!(err.to_string().contains("跨插件参数调制环形路由"));
    }
    assert_eq!(guard.active_route_count(), 3);
    assert!(guard.detect_cycle().is_none());
    Ok(())
}

#[test]
fn fan_out_fan_in_total_and_depth_budgets_enforced() -> Result<(), Box<dyn Error>> {
    let budget = ModulationBudget {
        max_depth: 2,
        max_fan_out: 2,
        max_fan_in: 2,
        max_total_routes: 4,
        max_cycle_report_len: 8,
    };
    let mut guard = ModulationRingRouteGuard::new(budget)?;
    let s = ParamKey::new(1, 0);
    let t1 = ParamKey::new(2, 0);
    let t2 = ParamKey::new(3, 0);
    let t3 = ParamKey::new(4, 0);
    let u = ParamKey::new(5, 0);

    guard.try_add_route(ModulationRoute::new(
        1,
        s,
        t1,
        0.2,
        ModulationPolarity::Unipolar,
    ))?;
    guard.try_add_route(ModulationRoute::new(
        2,
        s,
        t2,
        0.3,
        ModulationPolarity::Unipolar,
    ))?;

    let fan_out_err = guard.try_add_route(ModulationRoute::new(
        3,
        s,
        t3,
        0.4,
        ModulationPolarity::Unipolar,
    ));
    assert!(matches!(
        fan_out_err,
        Err(ModulationGuardError::FanOutExceeded {
            current: 3,
            limit: 2,
            ..
        })
    ));

    guard.try_add_route(ModulationRoute::new(
        4,
        t1,
        u,
        0.5,
        ModulationPolarity::Unipolar,
    ))?;
    guard.try_add_route(ModulationRoute::new(
        5,
        t2,
        u,
        0.5,
        ModulationPolarity::Unipolar,
    ))?;

    let total_err = guard.try_add_route(ModulationRoute::new(
        6,
        t3,
        u,
        0.5,
        ModulationPolarity::Unipolar,
    ));
    assert!(matches!(
        total_err,
        Err(ModulationGuardError::TotalRoutesExceeded {
            current: 5,
            limit: 4
        })
    ));

    guard.remove_route(ModulationRouteId(2))?;
    guard.remove_route(ModulationRouteId(5))?;
    guard.try_add_route(ModulationRoute::new(
        7,
        t3,
        u,
        0.5,
        ModulationPolarity::Unipolar,
    ))?;

    let fan_in_budget = ModulationBudget {
        max_depth: 2,
        max_fan_out: 4,
        max_fan_in: 2,
        max_total_routes: 10,
        max_cycle_report_len: 8,
    };
    let mut fan_in_guard = ModulationRingRouteGuard::new(fan_in_budget)?;
    fan_in_guard.try_add_route(ModulationRoute::new(
        1,
        t1,
        u,
        0.5,
        ModulationPolarity::Unipolar,
    ))?;
    fan_in_guard.try_add_route(ModulationRoute::new(
        2,
        t2,
        u,
        0.5,
        ModulationPolarity::Unipolar,
    ))?;
    let fan_in_err = fan_in_guard.try_add_route(ModulationRoute::new(
        3,
        t3,
        u,
        0.5,
        ModulationPolarity::Unipolar,
    ));
    assert!(matches!(
        fan_in_err,
        Err(ModulationGuardError::FanInExceeded {
            current: 3,
            limit: 2,
            ..
        })
    ));

    let depth_err = guard.try_add_route(ModulationRoute::new(
        8,
        u,
        t2,
        0.5,
        ModulationPolarity::Unipolar,
    ));
    assert!(matches!(
        depth_err,
        Err(ModulationGuardError::DepthBudgetExceeded {
            depth: 3,
            limit: 2,
            ..
        })
    ));
    Ok(())
}

#[test]
fn deterministic_evaluation_order_and_diamond_stages() -> Result<(), Box<dyn Error>> {
    let a = ParamKey::new(1, 0);
    let b = ParamKey::new(2, 0);
    let c = ParamKey::new(3, 0);
    let d = ParamKey::new(4, 0);

    let r1 = ModulationRoute::new(1, a, b, 0.25, ModulationPolarity::Bipolar);
    let r2 = ModulationRoute::new(2, a, c, 0.5, ModulationPolarity::Bipolar);
    let r3 = ModulationRoute::new(3, b, d, 0.75, ModulationPolarity::Bipolar);
    let r4 = ModulationRoute::new(4, c, d, 0.1, ModulationPolarity::Bipolar);
    let r5 = ModulationRoute::new(5, a, d, 0.3, ModulationPolarity::Bipolar);

    let plan_fwd = ModulationRingRouteGuard::compile_routes(
        ModulationBudget::default(),
        &[r1.clone(), r2.clone(), r3.clone(), r4.clone(), r5.clone()],
    )?;
    let plan_rev = ModulationRingRouteGuard::compile_routes(
        ModulationBudget::default(),
        &[r5, r4, r3, r2, r1],
    )?;

    assert_eq!(plan_fwd, plan_rev);
    assert_eq!(plan_fwd.order, vec![a, b, c, d]);
    assert_eq!(plan_fwd.max_observed_depth, 2);
    assert_eq!(plan_fwd.max_observed_fan_out, 3);
    assert_eq!(plan_fwd.max_observed_fan_in, 3);
    assert_eq!(plan_fwd.stages.len(), 3);
    assert_eq!(plan_fwd.stages[0].params, vec![a]);
    assert_eq!(plan_fwd.stages[1].params, vec![b, c]);
    assert_eq!(plan_fwd.stages[2].params, vec![d]);
    assert_eq!(plan_fwd.depth_by_param.get(&d).copied(), Some(2));
    assert_eq!(plan_fwd.steps[3].incoming_routes.len(), 3);
    Ok(())
}

#[test]
fn preview_disable_reenable_and_update_budget_behave_safely() -> Result<(), Box<dyn Error>> {
    let a = ParamKey::new(1, 0);
    let b = ParamKey::new(2, 0);
    let c = ParamKey::new(3, 0);

    let mut guard = ModulationRingRouteGuard::new(ModulationBudget::default())?;
    guard.try_add_route(ModulationRoute::new(
        1,
        a,
        b,
        0.5,
        ModulationPolarity::Bipolar,
    ))?;
    guard.try_add_route(ModulationRoute::new(
        2,
        b,
        c,
        0.5,
        ModulationPolarity::Bipolar,
    ))?;

    let cyclic = ModulationRoute::new(3, c, a, 0.5, ModulationPolarity::Bipolar);
    let preview_bad = guard.preview_route(&cyclic)?;
    assert!(!preview_bad.accepted);
    assert!(preview_bad.reason.is_some());
    assert_eq!(guard.active_route_count(), 2);

    let mut disabled_route = cyclic.clone();
    disabled_route.enabled = false;
    let preview_disabled = guard.preview_route(&disabled_route)?;
    assert!(preview_disabled.accepted);
    let plan_with_disabled = guard.try_add_route(disabled_route)?;
    assert_eq!(plan_with_disabled.active_route_count, 2);
    assert_eq!(plan_with_disabled.disabled_route_count, 1);

    let reenable_err = guard.set_route_enabled(ModulationRouteId(3), true);
    assert!(matches!(
        reenable_err,
        Err(ModulationGuardError::CycleDetected { .. })
    ));

    guard.set_route_enabled(ModulationRouteId(1), false)?;
    let plan_after_toggle = guard.set_route_enabled(ModulationRouteId(3), true)?;
    assert_eq!(plan_after_toggle.active_route_count, 2);
    assert_eq!(plan_after_toggle.disabled_route_count, 1);

    let tight_budget = ModulationBudget {
        max_depth: 1,
        max_fan_out: 4,
        max_fan_in: 4,
        max_total_routes: 8,
        max_cycle_report_len: 8,
    };
    let budget_err = guard.update_budget(tight_budget);
    assert!(matches!(
        budget_err,
        Err(ModulationGuardError::DepthBudgetExceeded { .. })
    ));
    assert_eq!(guard.budget().max_depth, 16);

    assert!(matches!(
        guard.remove_route(ModulationRouteId(999)),
        Err(ModulationGuardError::RouteNotFound { .. })
    ));
    Ok(())
}

#[test]
fn downstream_and_upstream_queries_and_display_formatting() -> Result<(), Box<dyn Error>> {
    let a = ParamKey::new(10, 0);
    let b = ParamKey::new(20, 1);
    let c = ParamKey::new(30, 2);
    let mut guard = ModulationRingRouteGuard::with_default_budget();

    guard.try_add_route(ModulationRoute::new(
        1,
        a,
        b,
        0.5,
        ModulationPolarity::Unipolar,
    ))?;
    guard.try_add_route(ModulationRoute::new(
        2,
        b,
        c,
        0.5,
        ModulationPolarity::Unipolar,
    ))?;

    let down = guard.affected_downstream(a);
    assert_eq!(down, BTreeSet::from([b, c]));
    let up = guard.upstream_dependencies(c);
    assert_eq!(up, BTreeSet::from([a, b]));
    assert_eq!(PluginSlotId(10).to_string(), "插件槽#10");
    assert_eq!(a.to_string(), "插件槽#10.参数#0");
    assert_eq!(ModulationRouteId(2).to_string(), "路由#2");
    Ok(())
}
