use super::{
    GraphCoordinator, GraphNodeSpec, MediaRole, PipeWireRoleError, QuantumRange, RtPolicyLimits,
    RtPriorityRequest, RtPriorityTier, SuspendGuardMode,
};
use std::collections::BTreeSet;

fn make_node(node_id: &str, role: MediaRole, is_capture: bool, is_active: bool) -> GraphNodeSpec {
    let quantum_range = match QuantumRange::new(64, 128, 512, 48_000) {
        Ok(q) => q,
        Err(_) => QuantumRange {
            min_quantum: 64,
            preferred_quantum: 128,
            max_quantum: 512,
            sample_rate_hz: 48_000,
        },
    };
    GraphNodeSpec {
        node_id: node_id.to_string(),
        display_name: format!("测试节点-{node_id}"),
        role,
        is_capture,
        is_active,
        is_locked_quantum: role == MediaRole::Production,
        quantum_range,
        rt_request: RtPriorityRequest::for_role(role),
        suspend_mode: role.default_suspend_mode(),
        session_epoch: 1,
        upstream_dependencies: BTreeSet::new(),
    }
}

#[test]
fn role_defaults_and_pipewire_names_match_contract() {
    assert_eq!(MediaRole::Production.as_pipewire_name(), "Production");
    assert_eq!(MediaRole::Communication.as_pipewire_name(), "Communication");
    assert_eq!(MediaRole::Game.as_pipewire_name(), "Game");
    assert_eq!(MediaRole::Music.as_pipewire_name(), "Music");
    assert_eq!(MediaRole::Notification.as_pipewire_name(), "Notification");
    assert!(MediaRole::Production.forbids_idle_suspend_by_default());
    assert!(!MediaRole::Music.forbids_idle_suspend_by_default());
    assert!(MediaRole::Production.can_preempt_clock_driver());
    assert!(!MediaRole::Notification.can_preempt_clock_driver());
    assert!(
        MediaRole::Production.base_driver_priority()
            > MediaRole::Communication.base_driver_priority()
    );
    assert!(
        MediaRole::Communication.base_driver_priority() > MediaRole::Game.base_driver_priority()
    );
    assert!(MediaRole::Game.base_driver_priority() > MediaRole::Music.base_driver_priority());
}

#[test]
fn quantum_range_validation_rejects_invalid_values() {
    assert!(matches!(
        QuantumRange::new(64, 128, 512, 0),
        Err(PipeWireRoleError::InvalidSampleRate(0))
    ));
    assert!(matches!(
        QuantumRange::new(8, 64, 512, 48_000),
        Err(PipeWireRoleError::QuantumOutOfBounds(8))
    ));
    assert!(matches!(
        QuantumRange::new(256, 128, 512, 48_000),
        Err(PipeWireRoleError::InvalidQuantumRange {
            min: 256,
            preferred: 128,
            max: 512
        })
    ));
    if let Ok(qr) = QuantumRange::new(64, 128, 512, 48_000) {
        assert_eq!(qr.latency_us(128), 2_666);
    }
}

#[test]
fn register_rejects_non_production_clock_preemption_and_bad_rt_limits() {
    let mut coord = GraphCoordinator::with_default_limits();

    let mut bad_driver = make_node("music-1", MediaRole::Music, false, true);
    bad_driver.rt_request.request_clock_driver = true;
    assert!(matches!(
        coord.register_node(bad_driver),
        Err(PipeWireRoleError::DriverPreemptionDenied(_))
    ));

    let mut bad_prio = make_node("daw-1", MediaRole::Production, true, true);
    bad_prio.rt_request.requested_priority = 99;
    assert!(matches!(
        coord.register_node(bad_prio),
        Err(PipeWireRoleError::InvalidRtPriority {
            requested: 99,
            max_allowed: 95
        })
    ));

    let mut bad_nice = make_node("daw-2", MediaRole::Production, true, true);
    bad_nice.rt_request.requested_nice = -20;
    assert!(matches!(
        coord.register_node(bad_nice),
        Err(PipeWireRoleError::InvalidNiceValue {
            requested: -20,
            min_allowed: -15
        })
    ));

    let mut bad_rttime = make_node("daw-3", MediaRole::Production, true, true);
    bad_rttime.rt_request.rttime_us_limit = 500_000;
    assert!(matches!(
        coord.register_node(bad_rttime),
        Err(PipeWireRoleError::InvalidRtTimeLimit {
            requested_us: 500_000,
            max_allowed_us: 200_000
        })
    ));
}

#[test]
fn production_role_auto_upgrades_idle_suspend_to_keepalive() {
    let mut coord = GraphCoordinator::with_default_limits();
    let mut daw = make_node("daw-main", MediaRole::Production, false, true);
    daw.suspend_mode = SuspendGuardMode::AllowIdleSuspend;

    let res = coord.register_node(daw);
    assert!(res.is_ok());
    if let Ok(outcome) = res {
        assert_eq!(outcome.suspend_guard, SuspendGuardMode::KeepAliveNoSuspend);
        assert_eq!(outcome.suspend_timeout_secs, 0);
        assert!(outcome.fallback_triggered);
        assert!(!outcome.notices.is_empty());
    }
}

#[test]
fn clock_driver_selection_prefers_capture_and_deterministic_tie_break() {
    let mut coord = GraphCoordinator::with_default_limits();
    assert!(
        coord
            .register_node(make_node("daw-play", MediaRole::Production, false, true))
            .is_ok()
    );
    assert!(
        coord
            .register_node(make_node("daw-cap-b", MediaRole::Production, true, true))
            .is_ok()
    );
    assert!(
        coord
            .register_node(make_node("daw-cap-a", MediaRole::Production, true, true))
            .is_ok()
    );
    assert!(
        coord
            .register_node(make_node("comm-1", MediaRole::Communication, true, true))
            .is_ok()
    );

    assert_eq!(coord.resolve_clock_driver().as_deref(), Some("daw-cap-a"));

    if let Ok(summary) = coord.negotiate_graph() {
        assert_eq!(summary.node_count, 4);
        assert_eq!(summary.active_node_count, 4);
        assert_eq!(summary.pro_audio_count, 3);
        assert_eq!(summary.wakeup_schedule.len(), 4);
        assert_eq!(summary.wakeup_schedule[0].node_id, "daw-cap-a");
        assert_eq!(summary.wakeup_schedule[0].rank, 1);
        assert_eq!(summary.wakeup_schedule[1].node_id, "daw-cap-b");
        assert_eq!(summary.wakeup_schedule[2].node_id, "daw-play");
        assert_eq!(summary.wakeup_schedule[3].node_id, "comm-1");
    } else {
        assert!(false);
    }
}

#[test]
fn power_save_mode_preserves_production_and_relaxes_others() {
    let mut coord = GraphCoordinator::with_default_limits();
    assert!(
        coord
            .register_node(make_node("daw-1", MediaRole::Production, true, true))
            .is_ok()
    );
    assert!(
        coord
            .register_node(make_node("game-1", MediaRole::Game, false, true))
            .is_ok()
    );

    let summary_res = coord.update_power_save_mode(true);
    assert!(summary_res.is_ok());
    if let Ok(summary) = summary_res {
        assert!(summary.power_save_mode);
        if let Some(daw) = summary.outcomes.get("daw-1") {
            assert_eq!(daw.suspend_guard, SuspendGuardMode::KeepAliveNoSuspend);
            assert_eq!(daw.effective_quantum, 128);
            assert!(!daw.fallback_triggered);
        } else {
            assert!(false);
        }
        if let Some(game) = summary.outcomes.get("game-1") {
            assert!(matches!(
                game.suspend_guard,
                SuspendGuardMode::DelayIdleSuspend { .. }
            ));
            assert_eq!(game.effective_quantum, 256);
            assert!(game.fallback_triggered);
        } else {
            assert!(false);
        }
    }
}

#[test]
fn detects_suspend_priority_inversion_across_dependencies() {
    let mut coord = GraphCoordinator::with_default_limits();
    assert!(
        coord
            .register_node(make_node("bus-music", MediaRole::Music, false, true))
            .is_ok()
    );

    let mut daw = make_node("daw-master", MediaRole::Production, false, true);
    daw.upstream_dependencies.insert("bus-music".to_string());
    assert!(coord.register_node(daw).is_ok());

    let inversions = coord.detect_priority_inversions();
    assert_eq!(inversions.len(), 1);
    assert_eq!(inversions[0].high_node_id, "daw-master");
    assert_eq!(inversions[0].low_dependency_id, "bus-music");
    assert!(matches!(
        coord.verify_no_suspend_conflict(),
        Err(PipeWireRoleError::SuspendConflict { .. })
    ));
}

#[test]
fn exports_pipewire_properties_and_enforces_pro_audio_quota() {
    let limits = RtPolicyLimits {
        max_pro_audio_streams: 1,
        ..RtPolicyLimits::default()
    };
    let mut coord = GraphCoordinator::new(limits);
    assert!(
        coord
            .register_node(make_node("daw-1", MediaRole::Production, true, true))
            .is_ok()
    );
    assert!(matches!(
        coord.register_node(make_node("daw-2", MediaRole::Production, false, true)),
        Err(PipeWireRoleError::ProAudioQuotaExceeded {
            current: 1,
            limit: 1
        })
    ));

    let props_res = coord.export_pipewire_properties("daw-1");
    assert!(props_res.is_ok());
    if let Ok(props) = props_res {
        assert_eq!(
            props.get("media.role").map(String::as_str),
            Some("Production")
        );
        assert_eq!(
            props.get("node.suspend-on-idle").map(String::as_str),
            Some("false")
        );
        assert_eq!(
            props
                .get("session.suspend-timeout-seconds")
                .map(String::as_str),
            Some("0")
        );
        assert_eq!(
            props.get("node.latency").map(String::as_str),
            Some("128/48000")
        );
        assert_eq!(
            props.get("node.force-quantum").map(String::as_str),
            Some("128")
        );
        assert_eq!(props.get("rt.prio").map(String::as_str), Some("88"));
        assert_eq!(
            props.get("unbound.rt.tier").map(String::as_str),
            Some(RtPriorityTier::ProAudioRt.label())
        );
    }

    assert!(coord.remove_node("daw-1").is_ok());
    assert!(matches!(
        coord.negotiate_graph(),
        Err(PipeWireRoleError::EmptyGraph)
    ));
}
