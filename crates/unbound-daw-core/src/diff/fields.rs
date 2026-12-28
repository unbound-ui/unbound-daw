use std::collections::BTreeMap;

use serde::Serialize;

use crate::model::Project;

use super::entity::{compute_project_diff, summarize_changes};
use super::fields_entities::{diff_bus_fields, diff_track_fields};
use super::fields_graph::{
    diff_automation_lane_fields, diff_modulation_route_fields, diff_modulator_fields,
    diff_patch_fields,
};
use super::types::{DetailedProjectDiff, FieldChange};

pub fn compute_detailed_project_diff(before: &Project, after: &Project) -> DetailedProjectDiff {
    let entity_diff = compute_project_diff(before, after);
    let mut field_changes = Vec::new();

    push_field_if_changed(
        &mut field_changes,
        "project",
        "project",
        "name",
        &before.name,
        &after.name,
    );
    push_field_if_changed(
        &mut field_changes,
        "project",
        "project",
        "timebase",
        &before.timebase,
        &after.timebase,
    );
    push_field_if_changed(
        &mut field_changes,
        "project",
        "project",
        "loop_enabled",
        &before.loop_enabled,
        &after.loop_enabled,
    );
    push_field_if_changed(
        &mut field_changes,
        "project",
        "project",
        "loop_region",
        &before.loop_region,
        &after.loop_region,
    );
    diff_extra_fields(
        &mut field_changes,
        "project",
        "project",
        "extra_fields",
        &before.extra_fields,
        &after.extra_fields,
    );

    for (&track_id, before_track) in &before.tracks {
        if !after.tracks.contains_key(&track_id) {
            field_changes.push(FieldChange {
                entity_kind: "track".to_string(),
                entity_id: track_id.get().to_string(),
                path: format!("tracks.{}", track_id.get()),
                before: to_json_opt(before_track),
                after: None,
            });
        }
    }

    for (&track_id, after_track) in &after.tracks {
        let entity_id = track_id.get().to_string();
        match before.tracks.get(&track_id) {
            None => {
                field_changes.push(FieldChange {
                    entity_kind: "track".to_string(),
                    entity_id,
                    path: format!("tracks.{}", track_id.get()),
                    before: None,
                    after: to_json_opt(after_track),
                });
            }
            Some(before_track) => {
                diff_track_fields(track_id, before_track, after_track, &mut field_changes);
            }
        }
    }

    for (&bus_id, before_bus) in &before.buses {
        if !after.buses.contains_key(&bus_id) {
            field_changes.push(FieldChange {
                entity_kind: "bus".to_string(),
                entity_id: bus_id.get().to_string(),
                path: format!("buses.{}", bus_id.get()),
                before: to_json_opt(before_bus),
                after: None,
            });
        }
    }

    for (&bus_id, after_bus) in &after.buses {
        let entity_id = bus_id.get().to_string();
        match before.buses.get(&bus_id) {
            None => {
                field_changes.push(FieldChange {
                    entity_kind: "bus".to_string(),
                    entity_id,
                    path: format!("buses.{}", bus_id.get()),
                    before: None,
                    after: to_json_opt(after_bus),
                });
            }
            Some(before_bus) => {
                diff_bus_fields(bus_id, before_bus, after_bus, &mut field_changes);
                let before_meta = before.group_bus_meta.get(&bus_id);
                let after_meta = after.group_bus_meta.get(&bus_id);
                if before_meta != after_meta {
                    push_field_if_changed(
                        &mut field_changes,
                        "bus",
                        &entity_id,
                        &format!("group_bus_meta.{}", bus_id.get()),
                        &before_meta,
                        &after_meta,
                    );
                }
            }
        }
    }

    match (&before.master_fx, &after.master_fx) {
        (None, None) => {}
        (Some(before_fx), None) => {
            field_changes.push(FieldChange {
                entity_kind: "master_fx".to_string(),
                entity_id: "master".to_string(),
                path: "master_fx".to_string(),
                before: to_json_opt(before_fx),
                after: None,
            });
        }
        (None, Some(after_fx)) => {
            field_changes.push(FieldChange {
                entity_kind: "master_fx".to_string(),
                entity_id: "master".to_string(),
                path: "master_fx".to_string(),
                before: None,
                after: to_json_opt(after_fx),
            });
        }
        (Some(before_fx), Some(after_fx)) => {
            diff_patch_fields(
                &mut field_changes,
                "master_fx",
                "master",
                "master_fx",
                before_fx,
                after_fx,
            );
        }
    }

    for (&lane_id, before_lane) in &before.automation_lanes {
        if !after.automation_lanes.contains_key(&lane_id) {
            field_changes.push(FieldChange {
                entity_kind: "automation_lane".to_string(),
                entity_id: lane_id.get().to_string(),
                path: format!("automation_lanes.{}", lane_id.get()),
                before: to_json_opt(before_lane),
                after: None,
            });
        }
    }

    for (&lane_id, after_lane) in &after.automation_lanes {
        match before.automation_lanes.get(&lane_id) {
            None => {
                field_changes.push(FieldChange {
                    entity_kind: "automation_lane".to_string(),
                    entity_id: lane_id.get().to_string(),
                    path: format!("automation_lanes.{}", lane_id.get()),
                    before: None,
                    after: to_json_opt(after_lane),
                });
            }
            Some(before_lane) => {
                diff_automation_lane_fields(lane_id, before_lane, after_lane, &mut field_changes);
            }
        }
    }

    for (&modulator_id, before_mod) in &before.modulators {
        if !after.modulators.contains_key(&modulator_id) {
            field_changes.push(FieldChange {
                entity_kind: "modulator".to_string(),
                entity_id: modulator_id.get().to_string(),
                path: format!("modulators.{}", modulator_id.get()),
                before: to_json_opt(before_mod),
                after: None,
            });
        }
    }

    for (&modulator_id, after_mod) in &after.modulators {
        match before.modulators.get(&modulator_id) {
            None => {
                field_changes.push(FieldChange {
                    entity_kind: "modulator".to_string(),
                    entity_id: modulator_id.get().to_string(),
                    path: format!("modulators.{}", modulator_id.get()),
                    before: None,
                    after: to_json_opt(after_mod),
                });
            }
            Some(before_mod) => {
                diff_modulator_fields(modulator_id, before_mod, after_mod, &mut field_changes);
            }
        }
    }

    for (&route_id, before_route) in &before.modulation_routes {
        if !after.modulation_routes.contains_key(&route_id) {
            field_changes.push(FieldChange {
                entity_kind: "modulation_route".to_string(),
                entity_id: route_id.get().to_string(),
                path: format!("modulation_routes.{}", route_id.get()),
                before: to_json_opt(before_route),
                after: None,
            });
        }
    }

    for (&route_id, after_route) in &after.modulation_routes {
        match before.modulation_routes.get(&route_id) {
            None => {
                field_changes.push(FieldChange {
                    entity_kind: "modulation_route".to_string(),
                    entity_id: route_id.get().to_string(),
                    path: format!("modulation_routes.{}", route_id.get()),
                    before: None,
                    after: to_json_opt(after_route),
                });
            }
            Some(before_route) => {
                diff_modulation_route_fields(
                    route_id,
                    before_route,
                    after_route,
                    &mut field_changes,
                );
            }
        }
    }

    let summary = summarize_changes(&entity_diff.changes, field_changes.len());

    DetailedProjectDiff {
        before_revision: before.revision,
        after_revision: after.revision,
        summary,
        entity_changes: entity_diff.changes,
        field_changes,
    }
}

pub(super) fn diff_extra_fields(
    changes: &mut Vec<FieldChange>,
    entity_kind: &str,
    entity_id: &str,
    prefix: &str,
    before: &BTreeMap<String, serde_json::Value>,
    after: &BTreeMap<String, serde_json::Value>,
) {
    for (key, before_val) in before {
        if !after.contains_key(key) {
            changes.push(FieldChange {
                entity_kind: entity_kind.to_string(),
                entity_id: entity_id.to_string(),
                path: format!("{prefix}.{key}"),
                before: Some(before_val.clone()),
                after: None,
            });
        }
    }
    for (key, after_val) in after {
        match before.get(key) {
            None => {
                changes.push(FieldChange {
                    entity_kind: entity_kind.to_string(),
                    entity_id: entity_id.to_string(),
                    path: format!("{prefix}.{key}"),
                    before: None,
                    after: Some(after_val.clone()),
                });
            }
            Some(before_val) => {
                if before_val != after_val {
                    changes.push(FieldChange {
                        entity_kind: entity_kind.to_string(),
                        entity_id: entity_id.to_string(),
                        path: format!("{prefix}.{key}"),
                        before: Some(before_val.clone()),
                        after: Some(after_val.clone()),
                    });
                }
            }
        }
    }
}

pub(super) fn push_field_if_changed<T: PartialEq + Serialize>(
    changes: &mut Vec<FieldChange>,
    entity_kind: &str,
    entity_id: &str,
    path: &str,
    before: &T,
    after: &T,
) {
    if before != after {
        changes.push(FieldChange {
            entity_kind: entity_kind.to_string(),
            entity_id: entity_id.to_string(),
            path: path.to_string(),
            before: to_json_opt(before),
            after: to_json_opt(after),
        });
    }
}

pub(super) fn to_json_opt<T: Serialize>(value: &T) -> Option<serde_json::Value> {
    serde_json::to_value(value).ok()
}
