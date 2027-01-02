use std::collections::BTreeMap;

use super::{
    ShedAction, ShedState, ThermalLevel, ThermalSample, ThermalShedError,
    ThermalThrottleShedCoordinator, ThrottlePolicy, WorkloadKind, WorkloadNode, WorkloadPriority,
};

fn build_savings(pairs: &[(ShedAction, u32)]) -> BTreeMap<ShedAction, u32> {
    let mut map = BTreeMap::new();
    for &(action, saving) in pairs {
        map.insert(action, saving);
    }
    map
}

fn sample(
    tick: u64,
    package_temp_deci_c: i32,
    hotspot_temp_deci_c: i32,
    current_freq_mhz: u32,
    base_freq_mhz: u32,
    dsp_load_bps: u32,
    xrun_delta: u32,
) -> ThermalSample {
    ThermalSample {
        tick,
        package_temp_deci_c,
        hotspot_temp_deci_c,
        current_freq_mhz,
        base_freq_mhz,
        dsp_load_bps,
        xrun_delta,
        on_battery: false,
        fan_rpm_percent: 60,
        power_limit_active: false,
    }
}

fn register_default_workloads(
    coord: &mut ThermalThrottleShedCoordinator,
) -> Result<(), ThermalShedError> {
    coord.register_workload(WorkloadNode::new(
        1,
        "主频谱分析器",
        WorkloadKind::SpectrumAnalyzer,
        WorkloadPriority::Disposable,
        900,
        ThermalLevel::Elevated,
        build_savings(&[
            (ShedAction::ReduceRefreshRate, 400),
            (ShedAction::FreezeOrSuspend, 900),
        ]),
    )?)?;
    coord.register_workload(WorkloadNode::new(
        2,
        "大厅卷积混响",
        WorkloadKind::ConvolutionTail,
        WorkloadPriority::Low,
        1_800,
        ThermalLevel::Warm,
        build_savings(&[
            (ShedAction::TruncateTail, 700),
            (ShedAction::BypassSmooth, 1_500),
            (ShedAction::FreezeOrSuspend, 1_800),
        ]),
    )?)?;
    coord.register_workload(WorkloadNode::new(
        3,
        "主唱饱和过采样",
        WorkloadKind::Oversampling,
        WorkloadPriority::Normal,
        1_400,
        ThermalLevel::Warm,
        build_savings(&[
            (ShedAction::HalveOversampling, 700),
            (ShedAction::BypassSmooth, 1_300),
        ]),
    )?)?;
    coord.register_workload(WorkloadNode::new(
        4,
        "母带安全限制器",
        WorkloadKind::MasterLimiter,
        WorkloadPriority::CriticalProtected,
        1_200,
        ThermalLevel::Critical,
        build_savings(&[(ShedAction::BypassSmooth, 1_000)]),
    )?)?;
    Ok(())
}

#[test]
fn policy_presets_and_validation() {
    assert!(ThrottlePolicy::desktop_balanced().validate().is_ok());
    assert!(ThrottlePolicy::laptop_quiet().validate().is_ok());
    assert!(ThrottlePolicy::live_performance_strict().validate().is_ok());

    let mut bad_order = ThrottlePolicy::desktop_balanced();
    bad_order.warm_temp_deci_c = bad_order.throttled_temp_deci_c;
    assert!(matches!(
        bad_order.validate(),
        Err(ThermalShedError::InvalidThresholdOrder { .. })
    ));

    let mut bad_hysteresis = ThrottlePolicy::desktop_balanced();
    bad_hysteresis.hysteresis_deci_c = 0;
    assert!(matches!(
        bad_hysteresis.validate(),
        Err(ThermalShedError::InvalidHysteresis { .. })
    ));
}

#[test]
fn hysteresis_prevents_flapping_and_escalates_cleanly() -> Result<(), ThermalShedError> {
    let mut coord = ThermalThrottleShedCoordinator::new(ThrottlePolicy::desktop_balanced())?;
    register_default_workloads(&mut coord)?;

    let d1 = coord.ingest_sample(&sample(1, 790, 800, 3_600, 4_000, 6_800, 0))?;
    assert_eq!(d1.new_level, ThermalLevel::Nominal);

    let d2 = coord.ingest_sample(&sample(2, 800, 810, 3_500, 4_000, 7_600, 0))?;
    assert_eq!(d2.new_level, ThermalLevel::Warm);
    assert!(!d2.shed_commands.is_empty());

    let d3 = coord.ingest_sample(&sample(3, 760, 760, 3_600, 4_000, 6_000, 0))?;
    assert_eq!(d3.new_level, ThermalLevel::Warm);
    Ok(())
}

#[test]
fn critical_and_xrun_trigger_immediate_shedding_and_protect_master() -> Result<(), ThermalShedError>
{
    let mut coord = ThermalThrottleShedCoordinator::new(ThrottlePolicy::desktop_balanced())?;
    register_default_workloads(&mut coord)?;

    let decision = coord.ingest_sample(&sample(1, 950, 960, 2_100, 4_000, 9_200, 2))?;
    assert_eq!(decision.new_level, ThermalLevel::Critical);
    assert!(!decision.shed_commands.is_empty());
    assert!(decision.projected_dsp_load_bps < decision.observed_dsp_load_bps);

    let master = coord
        .workload(4)
        .ok_or(ThermalShedError::WorkloadNotFound { id: 4 })?;
    assert_eq!(master.state, ShedState::Active);
    assert_eq!(master.applied_action, ShedAction::None);

    let manual_err = coord.apply_manual_shed(4, ShedAction::BypassSmooth, 2);
    assert!(matches!(
        manual_err,
        Err(ThermalShedError::ProtectedWorkloadCannotShed { id: 4 })
    ));
    Ok(())
}

#[test]
fn recording_protection_blocks_shedding_and_restores_node() -> Result<(), ThermalShedError> {
    let mut coord = ThermalThrottleShedCoordinator::new(ThrottlePolicy::desktop_balanced())?;
    register_default_workloads(&mut coord)?;

    let cmd = coord.apply_manual_shed(2, ShedAction::BypassSmooth, 1)?;
    assert_eq!(cmd.to_state, ShedState::Bypassed);

    coord.set_recording_protection(2, true)?;
    let node = coord
        .workload(2)
        .ok_or(ThermalShedError::WorkloadNotFound { id: 2 })?;
    assert_eq!(node.state, ShedState::Active);
    assert!(node.is_protected());

    assert!(matches!(
        coord.apply_manual_shed(2, ShedAction::FreezeOrSuspend, 2),
        Err(ThermalShedError::ProtectedWorkloadCannotShed { id: 2 })
    ));
    Ok(())
}

#[test]
fn recovery_after_cooldown_and_dwell_restores_high_priority_first() -> Result<(), ThermalShedError>
{
    let mut policy = ThrottlePolicy::desktop_balanced();
    policy.recover_dwell_ticks = 2;
    policy.cooldown_ticks = 1;
    let mut coord = ThermalThrottleShedCoordinator::new(policy)?;
    register_default_workloads(&mut coord)?;

    coord.apply_manual_shed(1, ShedAction::FreezeOrSuspend, 1)?;
    coord.apply_manual_shed(3, ShedAction::HalveOversampling, 2)?;

    let d3 = coord.ingest_sample(&sample(3, 520, 540, 4_000, 4_000, 4_000, 0))?;
    assert_eq!(d3.recovery_commands.len(), 2);
    assert_eq!(d3.recovery_commands[0].workload_id, 3);
    assert_eq!(d3.recovery_commands[1].workload_id, 1);

    let report = coord.audit_invariants()?;
    assert!(report.invariant_ok);
    assert_eq!(report.shed_workload_count, 0);
    Ok(())
}

#[test]
fn monotonic_tick_and_error_messages_are_chinese() -> Result<(), ThermalShedError> {
    let mut coord = ThermalThrottleShedCoordinator::new(ThrottlePolicy::laptop_quiet())?;
    register_default_workloads(&mut coord)?;

    coord.ingest_sample(&sample(10, 550, 560, 3_800, 4_000, 4_200, 0))?;
    let err = coord.ingest_sample(&sample(10, 550, 560, 3_800, 4_000, 4_200, 0));
    match err {
        Err(e) => {
            let msg = e.message_zh();
            assert!(msg.contains("单调递增"));
        }
        Ok(_) => {
            return Err(ThermalShedError::NonMonotonicTick {
                previous_tick: 10,
                incoming_tick: 10,
            });
        }
    }

    let summary = coord.render_summary_zh();
    assert!(summary.contains("温控等级："));
    assert!(summary.contains("校验和：0x"));
    Ok(())
}

#[test]
fn deterministic_checksum_and_audit_report() -> Result<(), ThermalShedError> {
    let mut c1 = ThermalThrottleShedCoordinator::new(ThrottlePolicy::live_performance_strict())?;
    let mut c2 = ThermalThrottleShedCoordinator::new(ThrottlePolicy::live_performance_strict())?;
    register_default_workloads(&mut c1)?;
    register_default_workloads(&mut c2)?;

    c1.ingest_sample(&sample(1, 760, 770, 3_600, 4_000, 7_200, 0))?;
    c2.ingest_sample(&sample(1, 760, 770, 3_600, 4_000, 7_200, 0))?;

    let r1 = c1.audit_invariants()?;
    let r2 = c2.audit_invariants()?;
    assert_eq!(r1.checksum, r2.checksum);
    assert_eq!(r1.health_score_bps, r2.health_score_bps);
    assert_eq!(r1.protected_workload_count, 1);
    assert!(r1.invariant_ok);
    Ok(())
}
