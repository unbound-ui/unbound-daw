use std::collections::{BTreeMap, BTreeSet};

use unbound_daw_core::automation::AutomationTarget;
use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::Project;

use super::budget::{BudgetedPage, ResponseByteBudget, paginate_with_budget, parse_offset_cursor};
use super::types::{
    AudioClipWindowItem, AutomationPointWindowItem, ClipWindowItem, ClipWindowQuery,
    MidiClipWindowItem, MidiNoteWindowItem, PatchParamSummary, TieredQueryError,
};

pub const MAX_CLIP_WINDOW_TRACKS: usize = 8;
pub const MAX_NOTES_PER_CLIP: usize = 512;

fn automation_target_track_id(target: &AutomationTarget) -> Option<TrackId> {
    match target {
        AutomationTarget::TrackGainDb { track_id }
        | AutomationTarget::TrackPan { track_id }
        | AutomationTarget::TrackSendGainDb { track_id, .. }
        | AutomationTarget::TrackNodeParam { track_id, .. } => Some(*track_id),
        _ => None,
    }
}

pub fn query_clip_window(
    project: &Project,
    query: &ClipWindowQuery,
) -> Result<BudgetedPage<ClipWindowItem>, TieredQueryError> {
    if query.track_ids.is_empty() || query.track_ids.len() > MAX_CLIP_WINDOW_TRACKS {
        return Err(TieredQueryError::ClipWindowTrackCountInvalid {
            actual: query.track_ids.len(),
            max: MAX_CLIP_WINDOW_TRACKS,
        });
    }
    if query.max_notes_per_clip > MAX_NOTES_PER_CLIP {
        return Err(TieredQueryError::NotesPerClipExceeded {
            actual: query.max_notes_per_clip,
            max: MAX_NOTES_PER_CLIP,
        });
    }
    let budget = ResponseByteBudget::from_option(query.max_bytes)?;
    let offset = parse_offset_cursor(query.cursor.as_deref())?;

    let range_start = query.tick_range.start().get();
    let range_end = query.tick_range.end().get();

    let mut ordered_ids: BTreeSet<TrackId> = BTreeSet::new();
    for id in &query.track_ids {
        ordered_ids.insert(*id);
    }

    let mut items = Vec::new();
    for track_id in ordered_ids {
        let Some(track) = project.tracks.get(&track_id) else {
            continue;
        };

        let mut midi_clips = Vec::new();
        for clip in track.clips.values() {
            let start = clip.start.get();
            let end = start.saturating_add(clip.duration.get());
            if start >= range_end || end <= range_start {
                continue;
            }
            let total_notes = clip.notes.len();
            let (notes, notes_truncated) = if query.include_midi_notes {
                let mut collected: Vec<MidiNoteWindowItem> = clip
                    .notes
                    .values()
                    .filter(|note| {
                        let note_abs_start = start.saturating_add(note.start_offset.get());
                        let note_abs_end = note_abs_start.saturating_add(note.duration.get());
                        note_abs_start < range_end && note_abs_end > range_start
                    })
                    .map(|note| MidiNoteWindowItem {
                        note_id: note.id,
                        start_offset: note.start_offset.get(),
                        duration_ticks: note.duration.get(),
                        pitch: note.pitch.get(),
                        velocity: note.velocity.get(),
                    })
                    .collect();
                collected.sort_by_key(|note| (note.start_offset, note.pitch, note.note_id.get()));
                let truncated = collected.len() > query.max_notes_per_clip;
                collected.truncate(query.max_notes_per_clip);
                (collected, truncated)
            } else {
                (Vec::new(), false)
            };

            midi_clips.push(MidiClipWindowItem {
                clip_id: clip.id,
                name: clip.name.as_str().to_string(),
                start_tick: start,
                duration_ticks: clip.duration.get(),
                total_notes,
                notes_truncated,
                notes,
            });
        }

        let audio_clips = if query.include_audio_clips {
            track
                .audio_clips
                .values()
                .filter(|clip| {
                    let start = clip.start.get();
                    let end = start.saturating_add(clip.duration.get());
                    start < range_end && end > range_start
                })
                .map(|clip| AudioClipWindowItem {
                    clip_id: clip.id,
                    name: clip.name.as_str().to_string(),
                    start_tick: clip.start.get(),
                    duration_ticks: clip.duration.get(),
                    gain_db: clip.gain_db.get(),
                    muted: clip.muted,
                })
                .collect()
        } else {
            Vec::new()
        };

        let automation_points = if query.include_automation_points {
            let mut pts = Vec::new();
            for lane in project.automation_lanes.values() {
                if automation_target_track_id(&lane.target) != Some(track_id) {
                    continue;
                }
                for point in lane.points.values() {
                    let t = point.tick.get();
                    if t >= range_start && t <= range_end {
                        pts.push(AutomationPointWindowItem {
                            lane_id: lane.id,
                            tick: t,
                            value: point.value.get(),
                        });
                    }
                }
            }
            pts.sort_by_key(|p| (p.lane_id.get(), p.tick));
            pts
        } else {
            Vec::new()
        };

        let patch_params = if query.include_patch_params {
            track
                .patch
                .nodes
                .values()
                .map(|node| {
                    let mut params = BTreeMap::new();
                    for (k, v) in &node.params {
                        if let Ok(json_v) = serde_json::to_value(v) {
                            params.insert(k.as_str().to_string(), json_v);
                        }
                    }
                    PatchParamSummary {
                        node_id: node.id,
                        kind: node.kind.as_str().to_string(),
                        bypass: node.bypass,
                        params,
                    }
                })
                .collect()
        } else {
            Vec::new()
        };

        items.push(ClipWindowItem {
            track_id,
            track_name: track.name.as_str().to_string(),
            midi_clips,
            audio_clips,
            automation_points,
            patch_params,
        });
    }

    paginate_with_budget(&items, offset, MAX_CLIP_WINDOW_TRACKS, budget)
}
