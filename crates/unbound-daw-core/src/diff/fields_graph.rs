use crate::automation::{AutomationLane, ModulationRoute, Modulator};
use crate::id::{AutomationLaneId, ModulationRouteId, ModulatorId};
use crate::patch::PatchGraph;

use super::fields::{diff_extra_fields, push_field_if_changed, to_json_opt};
use super::types::FieldChange;

pub(super) fn diff_patch_fields(
    changes: &mut Vec<FieldChange>,
    entity_kind: &str,
    entity_id: &str,
    prefix: &str,
    before: &PatchGraph,
    after: &PatchGraph,
) {
    push_field_if_changed(
        changes,
        entity_kind,
        entity_id,
        &format!("{prefix}.output_node"),
        &before.output_node,
        &after.output_node,
    );

    for (&node_id, before_node) in &before.nodes {
        if !after.nodes.contains_key(&node_id) {
            changes.push(FieldChange {
                entity_kind: entity_kind.to_string(),
                entity_id: entity_id.to_string(),
                path: format!("{prefix}.nodes.{}", node_id.get()),
                before: to_json_opt(before_node),
                after: None,
            });
        }
    }

    for (&node_id, after_node) in &after.nodes {
        let node_prefix = format!("{prefix}.nodes.{}", node_id.get());
        match before.nodes.get(&node_id) {
            None => {
                changes.push(FieldChange {
                    entity_kind: entity_kind.to_string(),
                    entity_id: entity_id.to_string(),
                    path: node_prefix,
                    before: None,
                    after: to_json_opt(after_node),
                });
            }
            Some(before_node) => {
                push_field_if_changed(
                    changes,
                    entity_kind,
                    entity_id,
                    &format!("{node_prefix}.kind"),
                    &before_node.kind,
                    &after_node.kind,
                );
                push_field_if_changed(
                    changes,
                    entity_kind,
                    entity_id,
                    &format!("{node_prefix}.bypass"),
                    &before_node.bypass,
                    &after_node.bypass,
                );
                for (key, before_val) in &before_node.params {
                    if !after_node.params.contains_key(key) {
                        changes.push(FieldChange {
                            entity_kind: entity_kind.to_string(),
                            entity_id: entity_id.to_string(),
                            path: format!("{node_prefix}.params.{}", key.as_str()),
                            before: to_json_opt(before_val),
                            after: None,
                        });
                    }
                }
                for (key, after_val) in &after_node.params {
                    match before_node.params.get(key) {
                        None => {
                            changes.push(FieldChange {
                                entity_kind: entity_kind.to_string(),
                                entity_id: entity_id.to_string(),
                                path: format!("{node_prefix}.params.{}", key.as_str()),
                                before: None,
                                after: to_json_opt(after_val),
                            });
                        }
                        Some(before_val) => {
                            push_field_if_changed(
                                changes,
                                entity_kind,
                                entity_id,
                                &format!("{node_prefix}.params.{}", key.as_str()),
                                before_val,
                                after_val,
                            );
                        }
                    }
                }
                diff_extra_fields(
                    changes,
                    entity_kind,
                    entity_id,
                    &format!("{node_prefix}.extra_fields"),
                    &before_node.extra_fields,
                    &after_node.extra_fields,
                );
            }
        }
    }

    for (&edge_id, before_edge) in &before.edges {
        if !after.edges.contains_key(&edge_id) {
            changes.push(FieldChange {
                entity_kind: entity_kind.to_string(),
                entity_id: entity_id.to_string(),
                path: format!("{prefix}.edges.{}", edge_id.get()),
                before: to_json_opt(before_edge),
                after: None,
            });
        }
    }

    for (&edge_id, after_edge) in &after.edges {
        let edge_path = format!("{prefix}.edges.{}", edge_id.get());
        match before.edges.get(&edge_id) {
            None => {
                changes.push(FieldChange {
                    entity_kind: entity_kind.to_string(),
                    entity_id: entity_id.to_string(),
                    path: edge_path,
                    before: None,
                    after: to_json_opt(after_edge),
                });
            }
            Some(before_edge) => {
                push_field_if_changed(
                    changes,
                    entity_kind,
                    entity_id,
                    &edge_path,
                    before_edge,
                    after_edge,
                );
            }
        }
    }

    diff_extra_fields(
        changes,
        entity_kind,
        entity_id,
        &format!("{prefix}.extra_fields"),
        &before.extra_fields,
        &after.extra_fields,
    );
}

pub(super) fn diff_automation_lane_fields(
    lane_id: AutomationLaneId,
    before: &AutomationLane,
    after: &AutomationLane,
    changes: &mut Vec<FieldChange>,
) {
    let entity_id = lane_id.get().to_string();
    let prefix = format!("automation_lanes.{}", lane_id.get());
    push_field_if_changed(
        changes,
        "automation_lane",
        &entity_id,
        &format!("{prefix}.target"),
        &before.target,
        &after.target,
    );
    push_field_if_changed(
        changes,
        "automation_lane",
        &entity_id,
        &format!("{prefix}.enabled"),
        &before.enabled,
        &after.enabled,
    );
    push_field_if_changed(
        changes,
        "automation_lane",
        &entity_id,
        &format!("{prefix}.points"),
        &before.points,
        &after.points,
    );
    diff_extra_fields(
        changes,
        "automation_lane",
        &entity_id,
        &format!("{prefix}.extra_fields"),
        &before.extra_fields,
        &after.extra_fields,
    );
}

pub(super) fn diff_modulator_fields(
    modulator_id: ModulatorId,
    before: &Modulator,
    after: &Modulator,
    changes: &mut Vec<FieldChange>,
) {
    let entity_id = modulator_id.get().to_string();
    let prefix = format!("modulators.{}", modulator_id.get());
    push_field_if_changed(
        changes,
        "modulator",
        &entity_id,
        &format!("{prefix}.name"),
        &before.name,
        &after.name,
    );
    push_field_if_changed(
        changes,
        "modulator",
        &entity_id,
        &format!("{prefix}.source"),
        &before.source,
        &after.source,
    );
    push_field_if_changed(
        changes,
        "modulator",
        &entity_id,
        &format!("{prefix}.enabled"),
        &before.enabled,
        &after.enabled,
    );
    diff_extra_fields(
        changes,
        "modulator",
        &entity_id,
        &format!("{prefix}.extra_fields"),
        &before.extra_fields,
        &after.extra_fields,
    );
}

pub(super) fn diff_modulation_route_fields(
    route_id: ModulationRouteId,
    before: &ModulationRoute,
    after: &ModulationRoute,
    changes: &mut Vec<FieldChange>,
) {
    let entity_id = route_id.get().to_string();
    let prefix = format!("modulation_routes.{}", route_id.get());
    push_field_if_changed(
        changes,
        "modulation_route",
        &entity_id,
        &format!("{prefix}.source_id"),
        &before.source_id,
        &after.source_id,
    );
    push_field_if_changed(
        changes,
        "modulation_route",
        &entity_id,
        &format!("{prefix}.target"),
        &before.target,
        &after.target,
    );
    push_field_if_changed(
        changes,
        "modulation_route",
        &entity_id,
        &format!("{prefix}.depth"),
        &before.depth,
        &after.depth,
    );
    push_field_if_changed(
        changes,
        "modulation_route",
        &entity_id,
        &format!("{prefix}.enabled"),
        &before.enabled,
        &after.enabled,
    );
    diff_extra_fields(
        changes,
        "modulation_route",
        &entity_id,
        &format!("{prefix}.extra_fields"),
        &before.extra_fields,
        &after.extra_fields,
    );
}
