use super::types::{AoipRoutingError, FailoverPolicy, LinkHealth, LinkLeg, RoomNode};

pub fn health_of_leg(node: &RoomNode, leg: LinkLeg) -> LinkHealth {
    match leg {
        LinkLeg::Primary => node.primary_health,
        LinkLeg::Secondary => node.secondary_health,
    }
}

pub fn is_hitless_ready(node: &RoomNode) -> bool {
    matches!(node.failover_policy, FailoverPolicy::HitlessMergeSt2022_7)
        && node.primary_health == LinkHealth::Up
        && node.secondary_health == LinkHealth::Up
}

pub fn evaluate_recovery_hold_elapsed(policy: FailoverPolicy, elapsed_ms: u32) -> bool {
    match policy {
        FailoverPolicy::AutoPreferPrimary { recover_hold_ms }
        | FailoverPolicy::AutoPreferSecondary { recover_hold_ms } => elapsed_ms >= recover_hold_ms,
        FailoverPolicy::HitlessMergeSt2022_7 | FailoverPolicy::ManualLock(_) => true,
    }
}

pub fn choose_active_leg(node: &RoomNode, current: LinkLeg) -> Result<LinkLeg, AoipRoutingError> {
    match node.failover_policy {
        FailoverPolicy::ManualLock(locked_leg) => {
            if health_of_leg(node, locked_leg).is_usable() {
                Ok(locked_leg)
            } else {
                Err(AoipRoutingError::NoHealthyLink(node.node_id))
            }
        }
        FailoverPolicy::AutoPreferPrimary { .. } => {
            select_preferred(node, LinkLeg::Primary)
        }
        FailoverPolicy::AutoPreferSecondary { .. } => {
            select_preferred(node, LinkLeg::Secondary)
        }
        FailoverPolicy::HitlessMergeSt2022_7 => {
            let current_health = health_of_leg(node, current);
            let other = current.other();
            let other_health = health_of_leg(node, other);

            if current_health == LinkHealth::Up {
                Ok(current)
            } else if other_health == LinkHealth::Up {
                Ok(other)
            } else if current_health == LinkHealth::Degraded {
                Ok(current)
            } else if other_health == LinkHealth::Degraded {
                Ok(other)
            } else {
                Err(AoipRoutingError::NoHealthyLink(node.node_id))
            }
        }
    }
}

fn select_preferred(node: &RoomNode, preferred: LinkLeg) -> Result<LinkLeg, AoipRoutingError> {
    let fallback = preferred.other();
    let pref_health = health_of_leg(node, preferred);
    let fall_health = health_of_leg(node, fallback);

    if pref_health == LinkHealth::Up {
        Ok(preferred)
    } else if fall_health == LinkHealth::Up {
        Ok(fallback)
    } else if pref_health == LinkHealth::Degraded {
        Ok(preferred)
    } else if fall_health == LinkHealth::Degraded {
        Ok(fallback)
    } else {
        Err(AoipRoutingError::NoHealthyLink(node.node_id))
    }
}
