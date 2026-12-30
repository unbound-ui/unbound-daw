use crate::intercom_matrix_routing_model::serialize::compute_matrix_checksum;
use crate::intercom_matrix_routing_model::types::{
    CrosspointMode, IntercomMatrixError, IntercomMatrixPlan, IntercomPort, MAX_INTERCOM_PORTS,
    MAX_PARTYLINE_GROUPS, MatrixCrosspoint, PartylineGroup, ResolvedBusFeed,
};
use std::collections::BTreeMap;

const MIN_CROSSPOINT_GAIN_DB_X10: i16 = -960;
const MAX_CROSSPOINT_GAIN_DB_X10: i16 = 120;
const UNITY_GAIN_DB_X10: i16 = 0;

fn validate_gain(gain_db_x10: i16) -> Result<(), IntercomMatrixError> {
    if !(MIN_CROSSPOINT_GAIN_DB_X10..=MAX_CROSSPOINT_GAIN_DB_X10).contains(&gain_db_x10) {
        return Err(IntercomMatrixError::GainOutOfRange { gain_db_x10 });
    }
    Ok(())
}

pub fn register_intercom_port(
    plan: &mut IntercomMatrixPlan,
    port: IntercomPort,
) -> Result<(), IntercomMatrixError> {
    if plan.ports.contains_key(&port.port_id) {
        return Err(IntercomMatrixError::DuplicatePort {
            port_id: port.port_id,
        });
    }
    if plan.ports.len() >= MAX_INTERCOM_PORTS {
        return Err(IntercomMatrixError::PortLimitExceeded {
            limit: MAX_INTERCOM_PORTS,
        });
    }
    plan.ports.insert(port.port_id.clone(), port);
    plan.checksum_fnv1a_64 = compute_matrix_checksum(plan);
    Ok(())
}

pub fn set_crosspoint(
    plan: &mut IntercomMatrixPlan,
    crosspoint: MatrixCrosspoint,
) -> Result<(), IntercomMatrixError> {
    if !plan.ports.contains_key(&crosspoint.source_port_id) {
        return Err(IntercomMatrixError::UnknownPort {
            port_id: crosspoint.source_port_id,
        });
    }
    let Some(dest_port) = plan.ports.get(&crosspoint.dest_port_id) else {
        return Err(IntercomMatrixError::UnknownPort {
            port_id: crosspoint.dest_port_id,
        });
    };
    validate_gain(crosspoint.gain_db_x10)?;
    if crosspoint.source_port_id == crosspoint.dest_port_id
        && crosspoint.mode != CrosspointMode::Off
        && dest_port.mix_minus_enabled
    {
        return Err(IntercomMatrixError::SelfLoopForbidden {
            port_id: crosspoint.dest_port_id,
        });
    }
    let key = (
        crosspoint.source_port_id.clone(),
        crosspoint.dest_port_id.clone(),
    );
    plan.crosspoints.insert(key, crosspoint);
    plan.checksum_fnv1a_64 = compute_matrix_checksum(plan);
    Ok(())
}

pub fn register_partyline_group(
    plan: &mut IntercomMatrixPlan,
    group: PartylineGroup,
) -> Result<(), IntercomMatrixError> {
    if !plan.partylines.contains_key(&group.group_id)
        && plan.partylines.len() >= MAX_PARTYLINE_GROUPS
    {
        return Err(IntercomMatrixError::PartylineLimitExceeded {
            limit: MAX_PARTYLINE_GROUPS,
        });
    }
    for member_id in &group.member_port_ids {
        if !plan.ports.contains_key(member_id) {
            return Err(IntercomMatrixError::UnknownPort {
                port_id: member_id.clone(),
            });
        }
    }
    plan.partylines.insert(group.group_id.clone(), group);
    plan.checksum_fnv1a_64 = compute_matrix_checksum(plan);
    Ok(())
}

pub fn validate_intercom_matrix(plan: &IntercomMatrixPlan) -> Result<(), IntercomMatrixError> {
    if plan.ports.len() > MAX_INTERCOM_PORTS {
        return Err(IntercomMatrixError::PortLimitExceeded {
            limit: MAX_INTERCOM_PORTS,
        });
    }
    if plan.partylines.len() > MAX_PARTYLINE_GROUPS {
        return Err(IntercomMatrixError::PartylineLimitExceeded {
            limit: MAX_PARTYLINE_GROUPS,
        });
    }
    for group in plan.partylines.values() {
        for member_id in &group.member_port_ids {
            if !plan.ports.contains_key(member_id) {
                return Err(IntercomMatrixError::UnknownPort {
                    port_id: member_id.clone(),
                });
            }
        }
    }
    for (owner_id, assignments) in &plan.keypanels {
        if !plan.ports.contains_key(owner_id) {
            return Err(IntercomMatrixError::UnknownPort {
                port_id: owner_id.clone(),
            });
        }
        for assignment in assignments {
            if assignment.is_partyline_target {
                if !plan.partylines.contains_key(&assignment.target_id) {
                    return Err(IntercomMatrixError::UnknownPartyline {
                        group_id: assignment.target_id.clone(),
                    });
                }
            } else if !plan.ports.contains_key(&assignment.target_id) {
                return Err(IntercomMatrixError::UnknownPort {
                    port_id: assignment.target_id.clone(),
                });
            }
        }
    }
    for crosspoint in plan.crosspoints.values() {
        if !plan.ports.contains_key(&crosspoint.source_port_id) {
            return Err(IntercomMatrixError::UnknownPort {
                port_id: crosspoint.source_port_id.clone(),
            });
        }
        let Some(dest_port) = plan.ports.get(&crosspoint.dest_port_id) else {
            return Err(IntercomMatrixError::UnknownPort {
                port_id: crosspoint.dest_port_id.clone(),
            });
        };
        validate_gain(crosspoint.gain_db_x10)?;
        if crosspoint.source_port_id == crosspoint.dest_port_id
            && crosspoint.mode != CrosspointMode::Off
            && dest_port.mix_minus_enabled
        {
            return Err(IntercomMatrixError::SelfLoopForbidden {
                port_id: crosspoint.dest_port_id.clone(),
            });
        }
    }
    Ok(())
}

pub fn resolve_mix_minus_feeds(
    plan: &IntercomMatrixPlan,
) -> Result<BTreeMap<String, ResolvedBusFeed>, IntercomMatrixError> {
    validate_intercom_matrix(plan)?;
    let mut resolved = BTreeMap::new();
    for (dest_port_id, dest_port) in &plan.ports {
        let mut contributor_gains_db_x10 = BTreeMap::new();
        let mut excluded_self_feed = false;

        for group in plan.partylines.values() {
            if !group.member_port_ids.contains(dest_port_id) {
                continue;
            }
            for member_id in &group.member_port_ids {
                if member_id == dest_port_id {
                    if dest_port.mix_minus_enabled || !group.allow_self_listen {
                        excluded_self_feed = true;
                        continue;
                    }
                    contributor_gains_db_x10
                        .entry(member_id.clone())
                        .or_insert(UNITY_GAIN_DB_X10);
                } else {
                    contributor_gains_db_x10
                        .entry(member_id.clone())
                        .or_insert(UNITY_GAIN_DB_X10);
                }
            }
        }

        for crosspoint in plan.crosspoints.values() {
            if crosspoint.dest_port_id != *dest_port_id || crosspoint.mode == CrosspointMode::Off {
                continue;
            }
            if crosspoint.source_port_id == *dest_port_id && dest_port.mix_minus_enabled {
                excluded_self_feed = true;
                continue;
            }
            contributor_gains_db_x10
                .insert(crosspoint.source_port_id.clone(), crosspoint.gain_db_x10);
        }

        if dest_port.mix_minus_enabled {
            contributor_gains_db_x10.remove(dest_port_id);
            excluded_self_feed = true;
        }

        resolved.insert(
            dest_port_id.clone(),
            ResolvedBusFeed {
                dest_port_id: dest_port_id.clone(),
                contributor_gains_db_x10,
                excluded_self_feed,
            },
        );
    }
    Ok(resolved)
}
