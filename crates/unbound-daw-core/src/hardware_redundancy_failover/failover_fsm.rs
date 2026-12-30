use std::cmp::Reverse;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::hardware_redundancy_failover::MAX_AUDIT_LOG_EVENTS;
use crate::hardware_redundancy_failover::topology::{
    FailoverReason, NodeHealthStatus, NodeRuntimeState, RedundancyNodeSpec,
};

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct FailoverAuditEvent {
    pub seq: u64,
    pub timestamp_ms: u64,
    pub from_node: String,
    pub to_node: String,
    pub reason: FailoverReason,
    pub switch_budget_ms: u32,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum FailoverDecision {
    Promoted {
        event: FailoverAuditEvent,
    },
    NodeHealthChanged {
        node_id: String,
        from: NodeHealthStatus,
        to: NodeHealthStatus,
        reason: String,
    },
    NodeFenced {
        node_id: String,
        winner_node_id: String,
        reason: String,
    },
    ManualConfirmRequired {
        from_node: String,
        target_node: String,
        reason: FailoverReason,
    },
    CooldownSuppressed {
        node_id: String,
        remaining_ms: u32,
        reason: FailoverReason,
    },
    PrimaryLockedSuppressed {
        node_id: String,
        reason: FailoverReason,
    },
    NoStandbyAvailable {
        from_node: String,
        reason: FailoverReason,
    },
    CandidateRejected {
        node_id: String,
        reason: String,
    },
}

pub fn pick_preferred_primary(nodes: &[RedundancyNodeSpec]) -> Option<&RedundancyNodeSpec> {
    nodes
        .iter()
        .filter(|node| node.role.can_become_active())
        .min_by_key(|node| {
            (
                node.role.promotion_tier(),
                Reverse(node.priority),
                node.node_id.as_str(),
            )
        })
}

pub fn compare_primary_authority(
    left: &RedundancyNodeSpec,
    right: &RedundancyNodeSpec,
) -> std::cmp::Ordering {
    (Reverse(left.priority), left.node_id.as_str())
        .cmp(&(Reverse(right.priority), right.node_id.as_str()))
}

pub fn select_standby_candidate(
    nodes: &BTreeMap<String, NodeRuntimeState>,
    current_active_id: &str,
    expected_sample_rate_hz: u32,
    expected_buffer_frames: u32,
) -> Option<String> {
    nodes
        .values()
        .filter(|state| state.spec.node_id != current_active_id)
        .filter(|state| state.spec.role.can_become_active())
        .filter(|state| state.health.is_promotable())
        .filter(|state| !state.split_brain_flagged)
        .filter(|state| state.spec.sample_rate_hz == expected_sample_rate_hz)
        .filter(|state| state.spec.buffer_frames == expected_buffer_frames)
        .min_by_key(|state| {
            (
                state.spec.role.promotion_tier(),
                Reverse(state.spec.priority),
                state.spec.node_id.as_str(),
            )
        })
        .map(|state| state.spec.node_id.clone())
}

pub fn push_audit_event(
    log: &mut Vec<FailoverAuditEvent>,
    next_seq: &mut u64,
    timestamp_ms: u64,
    from_node: String,
    to_node: String,
    reason: FailoverReason,
    switch_budget_ms: u32,
) -> FailoverAuditEvent {
    let seq = *next_seq;
    *next_seq = next_seq.saturating_add(1);
    let event = FailoverAuditEvent {
        seq,
        timestamp_ms,
        from_node,
        to_node,
        reason,
        switch_budget_ms,
    };
    if log.len() >= MAX_AUDIT_LOG_EVENTS {
        let drop_count = log.len() + 1 - MAX_AUDIT_LOG_EVENTS;
        log.drain(0..drop_count);
    }
    log.push(event.clone());
    event
}

pub fn remaining_cooldown_ms(last_switch_ms: Option<u64>, now_ms: u64, cooldown_ms: u32) -> u32 {
    if cooldown_ms == 0 {
        return 0;
    }
    let Some(last_ms) = last_switch_ms else {
        return 0;
    };
    let elapsed = now_ms.saturating_sub(last_ms);
    let limit = u64::from(cooldown_ms);
    if elapsed >= limit {
        0
    } else {
        u32::try_from(limit - elapsed).unwrap_or(u32::MAX)
    }
}
