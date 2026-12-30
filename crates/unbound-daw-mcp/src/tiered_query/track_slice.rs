use std::collections::BTreeSet;

use unbound_daw_core::model::{BusTarget, Project, Track};
use unbound_daw_core::timebase::TickRange;

use super::budget::{BudgetedPage, ResponseByteBudget, paginate_with_budget, parse_offset_cursor};
use super::types::{
    ClipHeaderSummary, TieredQueryError, TrackProjectionMask, TrackSliceFilter, TrackSliceItem,
    TrackSliceQuery,
};

pub const MAX_TRACK_SLICE_LIMIT: usize = 64;

fn track_active_in_range(track: &Track, range: TickRange) -> bool {
    let range_start = range.start().get();
    let range_end = range.end().get();
    let midi_hit = track.clips.values().any(|clip| {
        let start = clip.start.get();
        let end = start.saturating_add(clip.duration.get());
        start < range_end && end > range_start
    });
    if midi_hit {
        return true;
    }
    track.audio_clips.values().any(|clip| {
        let start = clip.start.get();
        let end = start.saturating_add(clip.duration.get());
        start < range_end && end > range_start
    })
}

fn matches_filter(
    track: &Track,
    filter: &TrackSliceFilter,
    id_set: Option<&BTreeSet<u64>>,
    name_needle: Option<&str>,
) -> bool {
    if let Some(ids) = id_set
        && !ids.contains(&track.id.get())
    {
        return false;
    }
    if let Some(bus_id) = filter.bus_id
        && track.output_target != BusTarget::Bus(bus_id)
    {
        return false;
    }
    if filter.only_unfrozen && track.freeze_state.is_frozen() {
        return false;
    }
    if let Some(mute_expected) = filter.mute_filter
        && track.mute != mute_expected
    {
        return false;
    }
    if let Some(solo_expected) = filter.solo_filter
        && track.solo != solo_expected
    {
        return false;
    }
    if let Some(needle) = name_needle
        && !track.name.as_str().to_lowercase().contains(needle)
    {
        return false;
    }
    if let Some(range) = filter.active_in_tick_range
        && !track_active_in_range(track, range)
    {
        return false;
    }
    true
}

fn project_track(track: &Track, mask: TrackProjectionMask) -> TrackSliceItem {
    let note_count = track.clips.values().map(|clip| clip.notes.len()).sum();
    let patch_node_kinds = match mask {
        TrackProjectionMask::WithPatchKinds | TrackProjectionMask::WithClipHeaders => Some(
            track
                .patch
                .nodes
                .values()
                .map(|node| node.kind.as_str().to_string())
                .collect(),
        ),
        TrackProjectionMask::MixOnly => None,
    };
    let clip_headers = match mask {
        TrackProjectionMask::WithClipHeaders => {
            let mut headers: Vec<ClipHeaderSummary> = track
                .clips
                .values()
                .map(|clip| ClipHeaderSummary {
                    clip_id: clip.id.get(),
                    is_audio: false,
                    name: clip.name.as_str().to_string(),
                    start_tick: clip.start.get(),
                    duration_ticks: clip.duration.get(),
                })
                .collect();
            headers.extend(track.audio_clips.values().map(|clip| ClipHeaderSummary {
                clip_id: clip.id.get(),
                is_audio: true,
                name: clip.name.as_str().to_string(),
                start_tick: clip.start.get(),
                duration_ticks: clip.duration.get(),
            }));
            headers.sort_by_key(|header| (header.start_tick, header.is_audio, header.clip_id));
            Some(headers)
        }
        TrackProjectionMask::MixOnly | TrackProjectionMask::WithPatchKinds => None,
    };

    TrackSliceItem {
        track_id: track.id,
        name: track.name.as_str().to_string(),
        gain_db: track.gain_db.get(),
        pan: track.pan.get(),
        mute: track.mute,
        solo: track.solo,
        is_frozen: track.freeze_state.is_frozen(),
        output_target: track.output_target,
        midi_clip_count: track.clips.len(),
        audio_clip_count: track.audio_clips.len(),
        note_count,
        patch_node_kinds,
        clip_headers,
    }
}

pub fn query_track_slice(
    project: &Project,
    query: &TrackSliceQuery,
) -> Result<BudgetedPage<TrackSliceItem>, TieredQueryError> {
    if query.limit == 0 || query.limit > MAX_TRACK_SLICE_LIMIT {
        return Err(TieredQueryError::TrackLimitExceeded {
            actual: query.limit,
            max: MAX_TRACK_SLICE_LIMIT,
        });
    }
    let budget = ResponseByteBudget::from_option(query.max_bytes)?;
    let offset = parse_offset_cursor(query.cursor.as_deref())?;

    let id_set: Option<BTreeSet<u64>> = query
        .filter
        .track_ids
        .as_ref()
        .map(|ids| ids.iter().map(|id| id.get()).collect());
    let name_needle = query
        .filter
        .name_contains
        .as_ref()
        .map(|text| text.to_lowercase());

    let matched: Vec<TrackSliceItem> = project
        .tracks
        .values()
        .filter(|track| {
            matches_filter(
                track,
                &query.filter,
                id_set.as_ref(),
                name_needle.as_deref(),
            )
        })
        .map(|track| project_track(track, query.projection))
        .collect();

    paginate_with_budget(&matched, offset, query.limit, budget)
}
