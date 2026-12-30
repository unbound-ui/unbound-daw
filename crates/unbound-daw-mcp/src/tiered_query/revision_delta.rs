use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use unbound_daw_core::id::ProjectRevision;
use unbound_daw_core::model::Project;

use super::budget::{ResponseByteBudget, encode_offset_cursor, parse_offset_cursor};
use super::types::{
    DeltaEntityKind, DeltaEntityRecord, RevisionDeltaPage, RevisionDeltaQuery, TieredQueryError,
};

fn compute_entity_deltas(base: &Project, current: &Project) -> Vec<DeltaEntityRecord> {
    let mut records = Vec::new();

    if base.name != current.name || base.timebase != current.timebase {
        records.push(DeltaEntityRecord {
            kind: DeltaEntityKind::ProjectMeta,
            entity_id: "project".to_string(),
            change: "modified".to_string(),
            summary: format!(
                "name={} bpm_milli={}",
                current.name.as_str(),
                current.timebase.bpm_milli().get()
            ),
        });
    }

    let mut all_track_ids = BTreeSet::new();
    for id in base.tracks.keys().chain(current.tracks.keys()) {
        all_track_ids.insert(*id);
    }

    for track_id in all_track_ids {
        match (base.tracks.get(&track_id), current.tracks.get(&track_id)) {
            (None, Some(new_t)) => {
                records.push(DeltaEntityRecord {
                    kind: DeltaEntityKind::Track,
                    entity_id: format!("track:{}", track_id.get()),
                    change: "added".to_string(),
                    summary: format!("track '{}' added", new_t.name.as_str()),
                });
            }
            (Some(old_t), None) => {
                records.push(DeltaEntityRecord {
                    kind: DeltaEntityKind::Track,
                    entity_id: format!("track:{}", track_id.get()),
                    change: "removed".to_string(),
                    summary: format!("track '{}' removed", old_t.name.as_str()),
                });
            }
            (Some(old_t), Some(new_t)) => {
                if old_t.name != new_t.name
                    || old_t.gain_db != new_t.gain_db
                    || old_t.pan != new_t.pan
                    || old_t.mute != new_t.mute
                    || old_t.solo != new_t.solo
                    || old_t.output_target != new_t.output_target
                    || old_t.freeze_state != new_t.freeze_state
                    || old_t.patch != new_t.patch
                {
                    records.push(DeltaEntityRecord {
                        kind: DeltaEntityKind::Track,
                        entity_id: format!("track:{}", track_id.get()),
                        change: "modified".to_string(),
                        summary: format!("track '{}' updated", new_t.name.as_str()),
                    });
                }

                let mut clip_ids = BTreeSet::new();
                for id in old_t.clips.keys().chain(new_t.clips.keys()) {
                    clip_ids.insert(*id);
                }
                for cid in clip_ids {
                    match (old_t.clips.get(&cid), new_t.clips.get(&cid)) {
                        (None, Some(c)) => records.push(DeltaEntityRecord {
                            kind: DeltaEntityKind::MidiClip,
                            entity_id: format!("track:{}:midi_clip:{}", track_id.get(), cid.get()),
                            change: "added".to_string(),
                            summary: format!("midi clip '{}' added", c.name.as_str()),
                        }),
                        (Some(c), None) => records.push(DeltaEntityRecord {
                            kind: DeltaEntityKind::MidiClip,
                            entity_id: format!("track:{}:midi_clip:{}", track_id.get(), cid.get()),
                            change: "removed".to_string(),
                            summary: format!("midi clip '{}' removed", c.name.as_str()),
                        }),
                        (Some(a), Some(b)) if a != b => records.push(DeltaEntityRecord {
                            kind: DeltaEntityKind::MidiClip,
                            entity_id: format!("track:{}:midi_clip:{}", track_id.get(), cid.get()),
                            change: "modified".to_string(),
                            summary: format!("midi clip '{}' modified", b.name.as_str()),
                        }),
                        _ => {}
                    }
                }

                let mut audio_ids = BTreeSet::new();
                for id in old_t.audio_clips.keys().chain(new_t.audio_clips.keys()) {
                    audio_ids.insert(*id);
                }
                for aid in audio_ids {
                    match (old_t.audio_clips.get(&aid), new_t.audio_clips.get(&aid)) {
                        (None, Some(c)) => records.push(DeltaEntityRecord {
                            kind: DeltaEntityKind::AudioClip,
                            entity_id: format!("track:{}:audio_clip:{}", track_id.get(), aid.get()),
                            change: "added".to_string(),
                            summary: format!("audio clip '{}' added", c.name.as_str()),
                        }),
                        (Some(c), None) => records.push(DeltaEntityRecord {
                            kind: DeltaEntityKind::AudioClip,
                            entity_id: format!("track:{}:audio_clip:{}", track_id.get(), aid.get()),
                            change: "removed".to_string(),
                            summary: format!("audio clip '{}' removed", c.name.as_str()),
                        }),
                        (Some(a), Some(b)) if a != b => records.push(DeltaEntityRecord {
                            kind: DeltaEntityKind::AudioClip,
                            entity_id: format!("track:{}:audio_clip:{}", track_id.get(), aid.get()),
                            change: "modified".to_string(),
                            summary: format!("audio clip '{}' modified", b.name.as_str()),
                        }),
                        _ => {}
                    }
                }
            }
            (None, None) => {}
        }
    }

    let mut bus_ids = BTreeSet::new();
    for id in base.buses.keys().chain(current.buses.keys()) {
        bus_ids.insert(*id);
    }
    for bid in bus_ids {
        match (base.buses.get(&bid), current.buses.get(&bid)) {
            (None, Some(b)) => records.push(DeltaEntityRecord {
                kind: DeltaEntityKind::Bus,
                entity_id: format!("bus:{}", bid.get()),
                change: "added".to_string(),
                summary: format!("bus '{}' added", b.name.as_str()),
            }),
            (Some(b), None) => records.push(DeltaEntityRecord {
                kind: DeltaEntityKind::Bus,
                entity_id: format!("bus:{}", bid.get()),
                change: "removed".to_string(),
                summary: format!("bus '{}' removed", b.name.as_str()),
            }),
            (Some(a), Some(b)) if a != b => records.push(DeltaEntityRecord {
                kind: DeltaEntityKind::Bus,
                entity_id: format!("bus:{}", bid.get()),
                change: "modified".to_string(),
                summary: format!("bus '{}' modified", b.name.as_str()),
            }),
            _ => {}
        }
    }

    let mut lane_ids = BTreeSet::new();
    for id in base
        .automation_lanes
        .keys()
        .chain(current.automation_lanes.keys())
    {
        lane_ids.insert(*id);
    }
    for lid in lane_ids {
        match (
            base.automation_lanes.get(&lid),
            current.automation_lanes.get(&lid),
        ) {
            (None, Some(_)) => records.push(DeltaEntityRecord {
                kind: DeltaEntityKind::AutomationLane,
                entity_id: format!("automation_lane:{}", lid.get()),
                change: "added".to_string(),
                summary: "automation lane added".to_string(),
            }),
            (Some(_), None) => records.push(DeltaEntityRecord {
                kind: DeltaEntityKind::AutomationLane,
                entity_id: format!("automation_lane:{}", lid.get()),
                change: "removed".to_string(),
                summary: "automation lane removed".to_string(),
            }),
            (Some(a), Some(b)) if a != b => records.push(DeltaEntityRecord {
                kind: DeltaEntityKind::AutomationLane,
                entity_id: format!("automation_lane:{}", lid.get()),
                change: "modified".to_string(),
                summary: "automation lane modified".to_string(),
            }),
            _ => {}
        }
    }

    records
}

pub fn query_revision_delta(
    current: &Project,
    revision_snapshots: &BTreeMap<ProjectRevision, Arc<Project>>,
    query: &RevisionDeltaQuery,
) -> Result<RevisionDeltaPage, TieredQueryError> {
    let budget = ResponseByteBudget::from_option(query.max_bytes)?;
    let offset = parse_offset_cursor(query.cursor.as_deref())?;
    let max_events = query.max_events.clamp(1, 256);

    if query.since_revision == current.revision {
        let mut page = RevisionDeltaPage {
            from_revision: query.since_revision,
            to_revision: current.revision,
            resync_required: false,
            changed_entities: Vec::new(),
            total_events: 0,
            truncated_by_budget: false,
            budget_bytes: budget.max_bytes,
            actual_bytes: 0,
            has_more: false,
            next_cursor: None,
        };
        page.actual_bytes = serde_json::to_string(&page)
            .map_err(|err| TieredQueryError::Serialization(err.to_string()))?
            .len();
        return Ok(page);
    }

    let Some(base_snapshot) = revision_snapshots.get(&query.since_revision) else {
        let mut page = RevisionDeltaPage {
            from_revision: query.since_revision,
            to_revision: current.revision,
            resync_required: true,
            changed_entities: Vec::new(),
            total_events: 0,
            truncated_by_budget: false,
            budget_bytes: budget.max_bytes,
            actual_bytes: 0,
            has_more: false,
            next_cursor: None,
        };
        page.actual_bytes = serde_json::to_string(&page)
            .map_err(|err| TieredQueryError::Serialization(err.to_string()))?
            .len();
        return Ok(page);
    };

    let all_deltas = compute_entity_deltas(base_snapshot, current);
    let total_events = all_deltas.len();
    let start = offset.min(total_events);
    let max_end = start.saturating_add(max_events).min(total_events);

    let mut page_events = Vec::new();
    let mut truncated_by_budget = false;

    for (rel_idx, rec) in all_deltas[start..max_end].iter().enumerate() {
        page_events.push(rec.clone());
        let next_idx = start + rel_idx + 1;
        let probe = RevisionDeltaPage {
            from_revision: query.since_revision,
            to_revision: current.revision,
            resync_required: false,
            changed_entities: page_events.clone(),
            total_events,
            truncated_by_budget: false,
            budget_bytes: budget.max_bytes,
            actual_bytes: budget.max_bytes,
            has_more: next_idx < total_events,
            next_cursor: (next_idx < total_events).then(|| encode_offset_cursor(next_idx)),
        };
        let encoded_len = serde_json::to_string(&probe)
            .map_err(|err| TieredQueryError::Serialization(err.to_string()))?
            .len();
        if encoded_len > budget.max_bytes {
            page_events.pop();
            truncated_by_budget = true;
            break;
        }
    }

    let next_offset = start + page_events.len();
    let has_more = next_offset < total_events;
    let next_cursor = has_more.then(|| encode_offset_cursor(next_offset));

    let mut final_page = RevisionDeltaPage {
        from_revision: query.since_revision,
        to_revision: current.revision,
        resync_required: false,
        changed_entities: page_events,
        total_events,
        truncated_by_budget,
        budget_bytes: budget.max_bytes,
        actual_bytes: 0,
        has_more,
        next_cursor,
    };
    for _ in 0..3 {
        final_page.actual_bytes = serde_json::to_string(&final_page)
            .map_err(|err| TieredQueryError::Serialization(err.to_string()))?
            .len();
    }

    Ok(final_page)
}
