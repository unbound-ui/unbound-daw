use super::{
    ClockConstraints, ForceClockTarget, GraphNodeCapability, GraphNodeRole, NegotiationPhase,
    PipewireForceError, PipewireMetadataKey, PipewireQuantumForceCoordinator, estimate_latency_us,
    is_power_of_two_quantum,
};
use std::collections::BTreeSet;

fn default_constraints() -> ClockConstraints {
    let mut allowed_rates = BTreeSet::new();
    allowed_rates.insert(44100);
    allowed_rates.insert(48000);
    allowed_rates.insert(96000);
    ClockConstraints {
        min_quantum: 64,
        max_quantum: 1024,
        default_quantum: 256,
        allowed_rates,
        default_rate: 48000,
    }
}

fn sample_node(
    node_id: u64,
    name: &str,
    role: GraphNodeRole,
    dynamic: bool,
) -> GraphNodeCapability {
    let mut supported_rates = BTreeSet::new();
    supported_rates.insert(44100);
    supported_rates.insert(48000);
    supported_rates.insert(96000);
    GraphNodeCapability {
        node_id,
        name: String::from(name),
        role,
        min_quantum: 64,
        max_quantum: 1024,
        supported_rates,
        supports_dynamic_renegotiation: dynamic,
        current_quantum: 256,
        current_rate: 48000,
        last_ack_tick: 0,
    }
}

#[test]
fn power_of_two_and_latency_helpers() {
    assert!(is_power_of_two_quantum(64));
    assert!(is_power_of_two_quantum(512));
    assert!(!is_power_of_two_quantum(0));
    assert!(!is_power_of_two_quantum(300));
    assert_eq!(estimate_latency_us(256, 48000), 5333);
    assert_eq!(estimate_latency_us(256, 0), 0);
}

#[test]
fn valid_force_switch_and_node_acks_commit() -> Result<(), PipewireForceError> {
    let mut coord = PipewireQuantumForceCoordinator::new(default_constraints(), 256, 48000, 10)?;
    coord.register_node(sample_node(
        1,
        "alsa_output",
        GraphNodeRole::AudioDriver,
        true,
    ))?;
    coord.register_node(sample_node(2, "daw_mixer", GraphNodeRole::DspFilter, true))?;

    let plan = coord.stage_force_switch(
        ForceClockTarget {
            force_quantum: 128,
            force_rate: 96000,
            allow_rate_clamping: false,
        },
        1,
    )?;
    assert_eq!(plan.phase, NegotiationPhase::AwaitingNodeAck);
    assert_eq!(plan.pending_nodes.len(), 2);
    assert_eq!(plan.estimated_latency_us, 1333);
    assert_eq!(plan.metadata_updates.len(), 2);
    assert_eq!(
        coord
            .metadata_snapshot()
            .get(&PipewireMetadataKey::ClockForceQuantum),
        Some(&128)
    );
    assert_eq!(
        coord
            .metadata_snapshot()
            .get(&PipewireMetadataKey::ClockForceRate),
        Some(&96000)
    );

    let p1 = coord.acknowledge_node(1, 128, 96000, 2)?;
    assert_eq!(p1, NegotiationPhase::AwaitingNodeAck);
    let p2 = coord.acknowledge_node(2, 128, 96000, 3)?;
    assert_eq!(p2, NegotiationPhase::Committed);
    assert!(coord.active_plan().is_none());
    assert_eq!(coord.effective_quantum(), 128);
    assert_eq!(coord.effective_rate(), 96000);
    assert_eq!(coord.history().len(), 1);
    Ok(())
}

#[test]
fn reset_to_zero_restores_default_clock() -> Result<(), PipewireForceError> {
    let mut coord = PipewireQuantumForceCoordinator::new(default_constraints(), 256, 48000, 10)?;
    coord.register_node(sample_node(10, "sink", GraphNodeRole::ClientSink, true))?;

    coord.stage_force_switch(
        ForceClockTarget {
            force_quantum: 512,
            force_rate: 44100,
            allow_rate_clamping: false,
        },
        1,
    )?;
    coord.acknowledge_node(10, 512, 44100, 2)?;
    assert_eq!(coord.effective_quantum(), 512);
    assert_eq!(coord.effective_rate(), 44100);

    let reset_plan = coord.stage_force_switch(
        ForceClockTarget {
            force_quantum: 0,
            force_rate: 0,
            allow_rate_clamping: false,
        },
        3,
    )?;
    assert_eq!(reset_plan.target_quantum, 256);
    assert_eq!(reset_plan.target_rate, 48000);
    coord.acknowledge_node(10, 256, 48000, 4)?;
    assert_eq!(coord.effective_quantum(), 256);
    assert_eq!(coord.effective_rate(), 48000);
    Ok(())
}

#[test]
fn clamping_when_allowed_and_error_when_disallowed() -> Result<(), PipewireForceError> {
    let mut coord = PipewireQuantumForceCoordinator::new(default_constraints(), 256, 48000, 5)?;

    let err = coord.stage_force_switch(
        ForceClockTarget {
            force_quantum: 32,
            force_rate: 48000,
            allow_rate_clamping: false,
        },
        1,
    );
    assert!(matches!(
        err,
        Err(PipewireForceError::UnsupportedQuantum {
            requested: 32,
            min_allowed: 64,
            max_allowed: 1024,
        })
    ));

    let clamped = coord.stage_force_switch(
        ForceClockTarget {
            force_quantum: 2048,
            force_rate: 48000,
            allow_rate_clamping: true,
        },
        2,
    )?;
    assert_eq!(clamped.phase, NegotiationPhase::Committed);
    assert_eq!(clamped.target_quantum, 1024);
    assert_eq!(clamped.clamped_from_quantum, Some(2048));
    Ok(())
}

#[test]
fn rejection_and_rollback_restore_previous_state() -> Result<(), PipewireForceError> {
    let mut coord = PipewireQuantumForceCoordinator::new(default_constraints(), 256, 48000, 5)?;
    coord.register_node(sample_node(1, "drv", GraphNodeRole::AudioDriver, true))?;
    coord.register_node(sample_node(2, "fx", GraphNodeRole::DspFilter, true))?;
    let initial_fp = coord.compute_state_fingerprint();

    coord.stage_force_switch(
        ForceClockTarget {
            force_quantum: 128,
            force_rate: 96000,
            allow_rate_clamping: false,
        },
        1,
    )?;
    coord.acknowledge_node(1, 128, 96000, 2)?;
    let phase = coord.report_node_rejection(2, String::from("缓冲对齐失败"), 3)?;
    assert_eq!(phase, NegotiationPhase::RollingBack);

    let rolled = coord.rollback_active(4)?;
    assert_eq!(rolled.phase, NegotiationPhase::RolledBack);
    assert_eq!(coord.effective_quantum(), 256);
    assert_eq!(coord.effective_rate(), 48000);
    assert_eq!(
        coord
            .metadata_snapshot()
            .get(&PipewireMetadataKey::ClockForceQuantum),
        Some(&0)
    );
    assert_eq!(coord.compute_state_fingerprint(), initial_fp);
    Ok(())
}

#[test]
fn timeout_detection_and_chinese_error_display() -> Result<(), PipewireForceError> {
    let mut coord = PipewireQuantumForceCoordinator::new(default_constraints(), 256, 48000, 5)?;
    coord.register_node(sample_node(1, "bridge", GraphNodeRole::Bridge, true))?;

    coord.stage_force_switch(
        ForceClockTarget {
            force_quantum: 512,
            force_rate: 48000,
            allow_rate_clamping: false,
        },
        10,
    )?;
    assert_eq!(coord.poll_timeout(14)?, NegotiationPhase::AwaitingNodeAck);
    assert_eq!(coord.poll_timeout(15)?, NegotiationPhase::TimedOut);

    let msg = format!("{}", PipewireForceError::NoActiveTransition);
    assert!(msg.contains("切换事务"));
    let msg2 = format!(
        "{}",
        PipewireForceError::UnsupportedRate { requested: 192000 }
    );
    assert!(msg2.contains("采样率"));
    Ok(())
}

#[test]
fn blocks_incompatible_or_non_dynamic_node() -> Result<(), PipewireForceError> {
    let mut coord = PipewireQuantumForceCoordinator::new(default_constraints(), 256, 48000, 5)?;
    coord.register_node(sample_node(
        7,
        "static_src",
        GraphNodeRole::ClientSource,
        false,
    ))?;

    let err = coord.stage_force_switch(
        ForceClockTarget {
            force_quantum: 128,
            force_rate: 48000,
            allow_rate_clamping: false,
        },
        1,
    );
    assert!(matches!(
        err,
        Err(PipewireForceError::NodeDynamicSwitchDisabled { node_id: 7 })
    ));

    coord.unregister_node(7)?;
    assert_eq!(coord.node_count(), 0);
    Ok(())
}
