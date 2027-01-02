use super::{
    BaddDescriptorHeader, BaddProfile, BaddTopology, EntityKind, PowerDomainController,
    PowerDomainDescriptor, PowerState, TopologyEntity, Uac3SpecError, WakePolicy, WakeTrigger,
    compute_average_power_mw, decode_power_domain_descriptor, encode_power_domain_descriptor,
    evaluate_idle_target, plan_wakeup, select_optimal_sleep_state,
};
use std::collections::{BTreeMap, BTreeSet};

fn sample_domain(domain_id: u8) -> PowerDomainDescriptor {
    let mut associated_entities = BTreeSet::new();
    associated_entities.insert(2);
    associated_entities.insert(3);
    associated_entities.insert(4);
    PowerDomainDescriptor {
        domain_id,
        associated_entities,
        d0_power_mw: 180,
        d1_power_mw: 90,
        d2_power_mw: 30,
        d3_power_mw: 5,
        recovery_time_d1_to_d0_us: 200,
        recovery_time_d2_to_d0_us: 1_200,
        recovery_time_d3_to_d0_us: 6_000,
        supports_d1: true,
        supports_d2: true,
        supports_d3: true,
        supports_remote_wakeup: true,
    }
}

fn sample_policy() -> WakePolicy {
    WakePolicy {
        max_wake_latency_us: 8_000,
        idle_to_d1_ms: 500,
        d1_to_d2_ms: 2_000,
        d2_to_d3_ms: 10_000,
        allow_remote_wakeup: true,
    }
}

#[test]
fn power_state_roundtrip_and_flags() {
    for code in 0..=3 {
        let state = PowerState::from_code(code).ok();
        assert!(state.is_some());
        if let Some(s) = state {
            assert_eq!(s.code(), code);
            assert_eq!(s.can_stream_audio(), code == 0);
            assert_eq!(s.is_low_power(), code != 0);
        }
    }
    assert_eq!(
        PowerState::from_code(9),
        Err(Uac3SpecError::InvalidPowerStateCode(9))
    );
}

#[test]
fn domain_descriptor_validation_rejects_invalid_curves() {
    let mut bad_power = sample_domain(1);
    bad_power.d2_power_mw = 120;
    assert_eq!(
        bad_power.validate(),
        Err(Uac3SpecError::PowerNotMonotonic { domain_id: 1 })
    );

    let mut bad_recovery = sample_domain(2);
    bad_recovery.recovery_time_d2_to_d0_us = 100;
    assert_eq!(
        bad_recovery.validate(),
        Err(Uac3SpecError::RecoveryTimeNotMonotonic { domain_id: 2 })
    );

    let bad_id = sample_domain(0);
    assert_eq!(bad_id.validate(), Err(Uac3SpecError::InvalidDomainId(0)));
}

#[test]
fn descriptor_encode_decode_roundtrip() {
    let desc = sample_domain(3);
    let encoded = match encode_power_domain_descriptor(&desc) {
        Ok(bytes) => bytes,
        Err(err) => {
            assert!(false, "编码失败：{}", err);
            return;
        }
    };
    let decoded = match decode_power_domain_descriptor(&encoded) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "解码失败：{}", err);
            return;
        }
    };
    assert_eq!(decoded, desc);
    assert_eq!(decoded.associated_entities.len(), 3);
}

#[test]
fn descriptor_header_rejects_short_slice() {
    assert_eq!(
        BaddDescriptorHeader::from_bytes(&[3, 0x24]),
        Err(Uac3SpecError::InvalidDescriptorLength {
            expected: 3,
            actual: 2,
        })
    );
}

#[test]
fn controller_blocks_sleep_with_active_stream_and_enforces_budget() {
    let mut ctrl = PowerDomainController::new(200);
    assert!(ctrl.register_domain(sample_domain(1)).is_ok());
    assert_eq!(ctrl.current_state(1), Ok(PowerState::D3Suspend));
    assert_eq!(ctrl.total_power_mw(), Ok(5));

    assert!(ctrl.attach_stream(1, 10).is_ok());
    assert_eq!(ctrl.current_state(1), Ok(PowerState::D0Active));
    assert_eq!(
        ctrl.request_transition(1, PowerState::D2Sleep),
        Err(Uac3SpecError::ActiveStreamPreventsSleep {
            domain_id: 1,
            target: PowerState::D2Sleep,
        })
    );

    assert_eq!(ctrl.detach_stream(1, 10), Ok(true));
    assert!(ctrl.request_transition(1, PowerState::D1Standby).is_ok());
    assert_eq!(ctrl.total_power_mw(), Ok(90));
    assert_eq!(ctrl.history().len(), 2);

    let mut second = sample_domain(2);
    second.d0_power_mw = 150;
    assert!(ctrl.register_domain(second).is_ok());
    assert_eq!(
        ctrl.request_transition(2, PowerState::D0Active),
        Err(Uac3SpecError::PowerBudgetExceeded {
            required_mw: 240,
            budget_mw: 200,
        })
    );
}

#[test]
fn badd_profile_and_standard_topology_validation() {
    let profile = BaddProfile::from_subclass_code(0x24);
    assert_eq!(profile, Ok(BaddProfile::Headset));
    assert!(BaddProfile::Headset.supports_sidetone());
    assert!(!BaddProfile::Headphone.supports_sidetone());

    let topo = match BaddTopology::build_standard(BaddProfile::Headset, 2, 48_000) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "拓扑构建失败：{}", err);
            return;
        }
    };
    assert_eq!(topo.entities_in_domain(1), vec![1, 2, 3, 4]);
    let order = topo.topological_order();
    assert_eq!(order, Ok(vec![1, 2, 3, 4]));
}

#[test]
fn badd_topology_detects_cycle_and_missing_feature_unit() {
    let mut entities = BTreeMap::new();
    let mut power_domains = BTreeSet::new();
    power_domains.insert(1);
    let mut sample_rates_hz = BTreeSet::new();
    sample_rates_hz.insert(48_000);

    entities.insert(
        1,
        TopologyEntity {
            entity_id: 1,
            kind: EntityKind::ClockSource,
            domain_id: 1,
            clock_source_id: None,
            source_ids: Vec::new(),
            channels: 0,
            terminal_type: None,
        },
    );
    entities.insert(
        2,
        TopologyEntity {
            entity_id: 2,
            kind: EntityKind::InputTerminal,
            domain_id: 1,
            clock_source_id: Some(1),
            source_ids: vec![4],
            channels: 2,
            terminal_type: Some(0x0101),
        },
    );
    entities.insert(
        3,
        TopologyEntity {
            entity_id: 3,
            kind: EntityKind::FeatureUnit,
            domain_id: 1,
            clock_source_id: Some(1),
            source_ids: vec![2],
            channels: 2,
            terminal_type: None,
        },
    );
    entities.insert(
        4,
        TopologyEntity {
            entity_id: 4,
            kind: EntityKind::OutputTerminal,
            domain_id: 1,
            clock_source_id: Some(1),
            source_ids: vec![3],
            channels: 2,
            terminal_type: Some(0x0302),
        },
    );

    let cyclic = BaddTopology {
        profile: BaddProfile::Headphone,
        entities,
        sample_rates_hz,
        power_domains,
    };
    assert!(matches!(
        cyclic.validate(),
        Err(Uac3SpecError::TopologyCycleDetected(_))
    ));

    let mut no_fu = match BaddTopology::build_standard(BaddProfile::Speaker, 2, 48_000) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "构建拓扑失败：{}", err);
            return;
        }
    };
    no_fu.entities.remove(&3);
    if let Some(out) = no_fu.entities.get_mut(&4) {
        out.source_ids = vec![2];
    }
    assert_eq!(
        no_fu.validate(),
        Err(Uac3SpecError::MissingRequiredEntity {
            profile: BaddProfile::Speaker,
            kind: EntityKind::FeatureUnit,
        })
    );
}

#[test]
fn idle_policy_and_wakeup_planning() {
    let desc = sample_domain(1);
    let policy = sample_policy();
    assert_eq!(
        evaluate_idle_target(&policy, &desc, 100),
        Ok(PowerState::D0Active)
    );
    assert_eq!(
        evaluate_idle_target(&policy, &desc, 600),
        Ok(PowerState::D1Standby)
    );
    assert_eq!(
        evaluate_idle_target(&policy, &desc, 3_000),
        Ok(PowerState::D2Sleep)
    );
    assert_eq!(
        evaluate_idle_target(&policy, &desc, 12_000),
        Ok(PowerState::D3Suspend)
    );

    assert_eq!(
        select_optimal_sleep_state(&desc, 1_500),
        Ok(PowerState::D2Sleep)
    );
    assert_eq!(
        select_optimal_sleep_state(&desc, 100),
        Ok(PowerState::D0Active)
    );

    let decision = plan_wakeup(
        &desc,
        &policy,
        PowerState::D3Suspend,
        WakeTrigger::VoiceActivityDetected,
    );
    assert!(decision.is_ok());
    if let Ok(d) = decision {
        assert_eq!(d.estimated_latency_us, 6_000);
        assert!(d.within_budget);
        assert!(d.requires_clock_relock);
    }

    let strict_policy = WakePolicy {
        max_wake_latency_us: 1_000,
        ..policy
    };
    assert_eq!(
        plan_wakeup(
            &desc,
            &strict_policy,
            PowerState::D2Sleep,
            WakeTrigger::HostStreamStart
        ),
        Err(Uac3SpecError::WakeLatencyExceeded {
            required_us: 1_200,
            limit_us: 1_000,
        })
    );
}

#[test]
fn average_power_calculation_and_zero_duration_error() {
    let desc = sample_domain(1);
    let avg = match compute_average_power_mw(500, 500, 0, 0, &desc) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "平均功耗计算失败：{}", err);
            return;
        }
    };
    assert!((avg - 135.0).abs() < 1e-6);
    assert_eq!(
        compute_average_power_mw(0, 0, 0, 0, &desc),
        Err(Uac3SpecError::ZeroTotalDuration)
    );
}
