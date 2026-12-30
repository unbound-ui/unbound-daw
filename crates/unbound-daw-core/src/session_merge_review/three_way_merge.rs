use std::collections::{BTreeMap, BTreeSet};

use crate::id::TrackId;
use crate::model::{Project, Track};
use crate::patch::NonEmptyString;
use crate::session_merge_review::error::SessionMergeReviewError;
use crate::session_merge_review::types::{
    ConflictResolutionStrategy, MergeConflictDomain, MergeExecutionReport, SessionMergeConflict,
    ThreeWayMergePlan,
};

pub fn plan_three_way_merge(
    base: &Project,
    current: &Project,
    incoming: &Project,
    selected_tracks: Option<&BTreeSet<TrackId>>,
) -> Result<ThreeWayMergePlan, SessionMergeReviewError> {
    let mut track_ids = BTreeSet::new();
    for &id in base.tracks.keys() {
        track_ids.insert(id);
    }
    for &id in current.tracks.keys() {
        track_ids.insert(id);
    }
    for &id in incoming.tracks.keys() {
        track_ids.insert(id);
    }

    let mut auto_applied_tracks = Vec::new();
    let mut conflicts = Vec::new();

    for track_id in track_ids {
        if let Some(filter) = selected_tracks
            && !filter.contains(&track_id)
        {
            continue;
        }
        let b = base.tracks.get(&track_id);
        let c = current.tracks.get(&track_id);
        let i = incoming.tracks.get(&track_id);

        if c == i {
            continue;
        }
        if b == c && i.is_some() {
            auto_applied_tracks.push(track_id);
            continue;
        }
        if b == i {
            continue;
        }

        match (b, c, i) {
            (Some(bt), Some(ct), Some(it)) => {
                collect_track_conflicts(track_id, bt, ct, it, &mut conflicts);
            }
            (None, Some(ct), Some(it)) => {
                conflicts.push(SessionMergeConflict {
                    conflict_id: format!("track.{}.both_added", track_id.get()),
                    track_id,
                    track_name: ct.name.as_str().to_string(),
                    domain: MergeConflictDomain::TrackProperty,
                    field_path: format!("tracks.{}.add", track_id.get()),
                    base_summary: "基线无此轨".to_string(),
                    current_summary: format!("当前新增「{}」", ct.name.as_str()),
                    incoming_summary: format!("远端新增「{}」", it.name.as_str()),
                    resolution: None,
                });
            }
            (Some(bt), Some(ct), None) => {
                conflicts.push(SessionMergeConflict {
                    conflict_id: format!("track.{}.delete_vs_modify", track_id.get()),
                    track_id,
                    track_name: ct.name.as_str().to_string(),
                    domain: MergeConflictDomain::TrackProperty,
                    field_path: format!("tracks.{}.presence", track_id.get()),
                    base_summary: format!("基线存在「{}」", bt.name.as_str()),
                    current_summary: format!("当前已修改「{}」", ct.name.as_str()),
                    incoming_summary: "远端已删除该轨".to_string(),
                    resolution: None,
                });
            }
            (Some(bt), None, Some(it)) => {
                conflicts.push(SessionMergeConflict {
                    conflict_id: format!("track.{}.modify_vs_delete", track_id.get()),
                    track_id,
                    track_name: it.name.as_str().to_string(),
                    domain: MergeConflictDomain::TrackProperty,
                    field_path: format!("tracks.{}.presence", track_id.get()),
                    base_summary: format!("基线存在「{}」", bt.name.as_str()),
                    current_summary: "当前已删除该轨".to_string(),
                    incoming_summary: format!("远端已修改「{}」", it.name.as_str()),
                    resolution: None,
                });
            }
            _ => {}
        }
    }

    Ok(ThreeWayMergePlan {
        auto_applied_tracks,
        conflicts,
    })
}

fn collect_track_conflicts(
    track_id: TrackId,
    base: &Track,
    current: &Track,
    incoming: &Track,
    out: &mut Vec<SessionMergeConflict>,
) {
    let track_name = current.name.as_str().to_string();

    if current.name != incoming.name && base.name != current.name && base.name != incoming.name {
        out.push(SessionMergeConflict {
            conflict_id: format!("track.{}.name", track_id.get()),
            track_id,
            track_name: track_name.clone(),
            domain: MergeConflictDomain::TrackProperty,
            field_path: format!("tracks.{}.name", track_id.get()),
            base_summary: base.name.as_str().to_string(),
            current_summary: current.name.as_str().to_string(),
            incoming_summary: incoming.name.as_str().to_string(),
            resolution: None,
        });
    }

    if (current.gain_db != incoming.gain_db
        && base.gain_db != current.gain_db
        && base.gain_db != incoming.gain_db)
        || (current.pan != incoming.pan && base.pan != current.pan && base.pan != incoming.pan)
    {
        out.push(SessionMergeConflict {
            conflict_id: format!("track.{}.mixer_gain_pan", track_id.get()),
            track_id,
            track_name: track_name.clone(),
            domain: MergeConflictDomain::MixerGainPan,
            field_path: format!("tracks.{}.mixer", track_id.get()),
            base_summary: format!("{:+.1} dB / {:+.2}", base.gain_db.get(), base.pan.get()),
            current_summary: format!(
                "{:+.1} dB / {:+.2}",
                current.gain_db.get(),
                current.pan.get()
            ),
            incoming_summary: format!(
                "{:+.1} dB / {:+.2}",
                incoming.gain_db.get(),
                incoming.pan.get()
            ),
            resolution: None,
        });
    }

    if current.clips != incoming.clips
        && base.clips != current.clips
        && base.clips != incoming.clips
    {
        out.push(SessionMergeConflict {
            conflict_id: format!("track.{}.midi_clips", track_id.get()),
            track_id,
            track_name: track_name.clone(),
            domain: MergeConflictDomain::MidiClipNotes,
            field_path: format!("tracks.{}.clips", track_id.get()),
            base_summary: format!("{} 个片段", base.clips.len()),
            current_summary: format!("{} 个片段", current.clips.len()),
            incoming_summary: format!("{} 个片段", incoming.clips.len()),
            resolution: None,
        });
    }

    if current.patch != incoming.patch
        && base.patch != current.patch
        && base.patch != incoming.patch
    {
        out.push(SessionMergeConflict {
            conflict_id: format!("track.{}.plugin_chain", track_id.get()),
            track_id,
            track_name,
            domain: MergeConflictDomain::PluginChain,
            field_path: format!("tracks.{}.patch", track_id.get()),
            base_summary: format!("{} 个插件节点", base.patch.nodes.len()),
            current_summary: format!("{} 个插件节点", current.patch.nodes.len()),
            incoming_summary: format!("{} 个插件节点", incoming.patch.nodes.len()),
            resolution: None,
        });
    }
}

pub fn apply_three_way_merge(
    base: &Project,
    current: &Project,
    incoming: &Project,
    plan: &ThreeWayMergePlan,
    resolutions: &BTreeMap<String, ConflictResolutionStrategy>,
) -> Result<(Project, MergeExecutionReport), SessionMergeReviewError> {
    let valid_conflict_ids: BTreeSet<&str> = plan
        .conflicts
        .iter()
        .map(|c| c.conflict_id.as_str())
        .collect();
    for key in resolutions.keys() {
        if !valid_conflict_ids.contains(key.as_str()) {
            return Err(SessionMergeReviewError::UnknownConflict(key.clone()));
        }
    }
    for conflict in &plan.conflicts {
        if !resolutions.contains_key(&conflict.conflict_id) && conflict.resolution.is_none() {
            return Err(SessionMergeReviewError::UnresolvedConflict(
                conflict.conflict_id.clone(),
            ));
        }
    }

    let mut merged = current.clone();
    let mut report = MergeExecutionReport::default();

    for &track_id in &plan.auto_applied_tracks {
        if let Some(inc_track) = incoming.tracks.get(&track_id) {
            merged.tracks.insert(track_id, inc_track.clone());
            let _ = merged.id_allocator.ensure_above(track_id.get());
            report.auto_applied_track_count += 1;
        }
    }

    let mut conflict_tracks_coexisted = BTreeSet::new();

    for (&track_id, inc_track) in &incoming.tracks {
        if plan.auto_applied_tracks.contains(&track_id) {
            continue;
        }
        let Some(base_track) = base.tracks.get(&track_id) else {
            continue;
        };
        let Some(cur_track) = merged.tracks.get_mut(&track_id) else {
            continue;
        };
        if base_track.gain_db == cur_track.gain_db && base_track.gain_db != inc_track.gain_db {
            cur_track.gain_db = inc_track.gain_db;
        }
        if base_track.pan == cur_track.pan && base_track.pan != inc_track.pan {
            cur_track.pan = inc_track.pan;
        }
        if base_track.clips == cur_track.clips && base_track.clips != inc_track.clips {
            cur_track.clips = inc_track.clips.clone();
        }
        if base_track.patch == cur_track.patch && base_track.patch != inc_track.patch {
            cur_track.patch = inc_track.patch.clone();
        }
    }

    for conflict in &plan.conflicts {
        let strategy = resolutions
            .get(&conflict.conflict_id)
            .copied()
            .or(conflict.resolution)
            .ok_or_else(|| {
                SessionMergeReviewError::UnresolvedConflict(conflict.conflict_id.clone())
            })?;

        match strategy {
            ConflictResolutionStrategy::KeepCurrent => {
                report.resolved_keep_current += 1;
            }
            ConflictResolutionStrategy::TakeIncoming => {
                report.resolved_take_incoming += 1;
                if let Some(inc_track) = incoming.tracks.get(&conflict.track_id) {
                    if let Some(dst) = merged.tracks.get_mut(&conflict.track_id) {
                        match conflict.domain {
                            MergeConflictDomain::TrackProperty => {
                                dst.name = inc_track.name.clone();
                            }
                            MergeConflictDomain::MixerGainPan => {
                                dst.gain_db = inc_track.gain_db;
                                dst.pan = inc_track.pan;
                            }
                            MergeConflictDomain::MidiClipNotes => {
                                dst.clips = inc_track.clips.clone();
                            }
                            MergeConflictDomain::PluginChain => {
                                dst.patch = inc_track.patch.clone();
                            }
                            MergeConflictDomain::AutomationLane => {}
                        }
                    } else {
                        merged.tracks.insert(conflict.track_id, inc_track.clone());
                    }
                } else {
                    merged.tracks.remove(&conflict.track_id);
                }
            }
            ConflictResolutionStrategy::CoexistNewTrack => {
                report.resolved_coexist_new_track += 1;
                if conflict_tracks_coexisted.insert(conflict.track_id)
                    && let Some(inc_track) = incoming.tracks.get(&conflict.track_id)
                {
                    let new_id = merged
                        .id_allocator
                        .allocate_track()
                        .map_err(|e| SessionMergeReviewError::IdAllocation(e.to_string()))?;
                    let mut cloned = inc_track.clone();
                    cloned.id = new_id;
                    let new_name = format!("{}（远端并存）", inc_track.name.as_str());
                    cloned.name = NonEmptyString::new(new_name)
                        .map_err(|e| SessionMergeReviewError::Serialization(e.to_string()))?;
                    merged.tracks.insert(new_id, cloned);
                    report.created_coexist_track_ids.push(new_id);
                }
            }
        }
    }

    Ok((merged, report))
}
