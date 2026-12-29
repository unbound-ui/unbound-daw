use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::id::TrackId;
use crate::tempo_map::TempoMap;
use crate::timebase::Tick;

use super::error::SessionLauncherError;
use super::quantize::next_quantize_boundary_tick;
use super::types::{
    FollowAction, LaunchQuantize, QueuedTrackAction, SceneId, SessionDocument, SlotPlayState,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SessionEvent {
    SceneAdded {
        scene_id: SceneId,
        index: usize,
    },
    SceneRemoved {
        scene_id: SceneId,
    },
    SceneUpdated {
        scene_id: SceneId,
    },
    SceneReordered {
        scene_id: SceneId,
        from_index: usize,
        to_index: usize,
    },
    SlotAssigned {
        track_id: TrackId,
        scene_id: SceneId,
    },
    SlotCleared {
        track_id: TrackId,
        scene_id: SceneId,
    },
    SlotConfigUpdated {
        track_id: TrackId,
        scene_id: SceneId,
    },
    GlobalQuantizeUpdated {
        quantize: LaunchQuantize,
    },
    PrngSeedUpdated {
        seed: u64,
    },
    SlotLaunchQueued {
        track_id: TrackId,
        scene_id: SceneId,
        target_tick: Tick,
    },
    SlotStopQueued {
        track_id: TrackId,
        target_tick: Tick,
    },
    SlotLaunched {
        track_id: TrackId,
        scene_id: SceneId,
        tick: Tick,
        is_recording: bool,
    },
    SlotStopped {
        track_id: TrackId,
        scene_id: SceneId,
        tick: Tick,
    },
    SceneTriggered {
        scene_id: SceneId,
        target_tick: Tick,
        affected_tracks: Vec<TrackId>,
    },
    StopAllTriggered {
        target_tick: Tick,
        affected_tracks: Vec<TrackId>,
    },
    FollowActionTriggered {
        track_id: TrackId,
        source_scene_id: SceneId,
        action: FollowAction,
        target_scene_id: Option<SceneId>,
        scheduled_tick: Tick,
    },
    RecordingStarted {
        start_tick: Tick,
    },
    RecordingStopped {
        end_tick: Tick,
        captured_segments: usize,
    },
    RecordingCommitted {
        written_midi_clips: usize,
        written_audio_clips: usize,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PendingEventKind {
    QueuedAction,
    FollowAction,
}

pub fn next_deterministic_u64(doc: &mut SessionDocument) -> u64 {
    let input = doc
        .prng_seed
        .wrapping_add(doc.prng_step.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    doc.prng_step = doc.prng_step.wrapping_add(1);
    let mut z = input.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

pub fn queue_launch_slot(
    doc: &mut SessionDocument,
    track_id: TrackId,
    scene_id: SceneId,
    current_tick: Tick,
    tempo_map: &TempoMap,
    record_mode: bool,
) -> Result<Vec<SessionEvent>, SessionLauncherError> {
    if doc.scene(scene_id).is_none() {
        return Err(SessionLauncherError::SceneNotFound(scene_id));
    }
    let slot_quantize = match doc.slot(track_id, scene_id) {
        Some(slot) if slot.clip.is_some() => slot.quantize,
        _ => {
            return Err(SessionLauncherError::SlotEmpty { track_id, scene_id });
        }
    };

    let target_tick =
        next_quantize_boundary_tick(current_tick, slot_quantize, doc.global_quantize, tempo_map)?;

    clear_previous_queued_state(doc, track_id);

    if target_tick == current_tick {
        return execute_launch_at_tick(
            doc,
            track_id,
            scene_id,
            target_tick,
            record_mode,
            tempo_map,
        );
    }

    let state = doc.ensure_track_state_mut(track_id);
    state.queued_action = Some(QueuedTrackAction::Launch {
        scene_id,
        target_tick,
        record_mode,
    });
    let active_scene = state.active_scene_id;

    if let Some(slot) = doc.slot_mut(track_id, scene_id)
        && active_scene != Some(scene_id)
    {
        slot.play_state = SlotPlayState::QueuedLaunch { target_tick };
    }

    Ok(vec![SessionEvent::SlotLaunchQueued {
        track_id,
        scene_id,
        target_tick,
    }])
}

pub fn queue_stop_track(
    doc: &mut SessionDocument,
    track_id: TrackId,
    current_tick: Tick,
    tempo_map: &TempoMap,
) -> Result<Vec<SessionEvent>, SessionLauncherError> {
    let active_scene = doc
        .track_state(track_id)
        .and_then(|state| state.active_scene_id);
    let slot_quantize = active_scene
        .and_then(|scene_id| doc.slot(track_id, scene_id))
        .map_or(LaunchQuantize::Global, |slot| slot.quantize);

    let target_tick =
        next_quantize_boundary_tick(current_tick, slot_quantize, doc.global_quantize, tempo_map)?;

    clear_previous_queued_state(doc, track_id);

    let Some(active_scene_id) = active_scene else {
        return Ok(Vec::new());
    };

    if target_tick == current_tick {
        return Ok(execute_stop_at_tick(doc, track_id, target_tick));
    }

    let state = doc.ensure_track_state_mut(track_id);
    state.queued_action = Some(QueuedTrackAction::Stop { target_tick });
    if let Some(slot) = doc.slot_mut(track_id, active_scene_id) {
        slot.play_state = SlotPlayState::QueuedStop { target_tick };
    }

    Ok(vec![SessionEvent::SlotStopQueued {
        track_id,
        target_tick,
    }])
}

pub fn trigger_scene(
    doc: &mut SessionDocument,
    scene_id: SceneId,
    current_tick: Tick,
    tempo_map: &TempoMap,
) -> Result<Vec<SessionEvent>, SessionLauncherError> {
    if doc.scene(scene_id).is_none() {
        return Err(SessionLauncherError::SceneNotFound(scene_id));
    }

    let mut tracks_to_launch = BTreeSet::new();
    for slot in &doc.slots {
        if slot.scene_id == scene_id && slot.clip.is_some() {
            tracks_to_launch.insert(slot.track_id);
        }
    }

    let mut tracks_to_stop = BTreeSet::new();
    for (&track_id, state) in &doc.track_states {
        if !tracks_to_launch.contains(&track_id)
            && (state.active_scene_id.is_some() || state.queued_action.is_some())
        {
            tracks_to_stop.insert(track_id);
        }
    }

    let mut all_tracks = Vec::new();
    let mut events = Vec::new();
    let scene_target_tick = next_quantize_boundary_tick(
        current_tick,
        LaunchQuantize::Global,
        doc.global_quantize,
        tempo_map,
    )?;

    for track_id in tracks_to_launch {
        all_tracks.push(track_id);
        events.extend(queue_launch_slot(
            doc,
            track_id,
            scene_id,
            current_tick,
            tempo_map,
            false,
        )?);
    }

    for track_id in tracks_to_stop {
        all_tracks.push(track_id);
        events.extend(queue_stop_track(doc, track_id, current_tick, tempo_map)?);
    }

    all_tracks.sort();
    all_tracks.dedup();
    events.insert(
        0,
        SessionEvent::SceneTriggered {
            scene_id,
            target_tick: scene_target_tick,
            affected_tracks: all_tracks,
        },
    );

    Ok(events)
}

pub fn stop_all_clips(
    doc: &mut SessionDocument,
    current_tick: Tick,
    tempo_map: &TempoMap,
) -> Result<Vec<SessionEvent>, SessionLauncherError> {
    let tracks: Vec<TrackId> = doc
        .track_states
        .iter()
        .filter_map(|(&track_id, state)| {
            if state.active_scene_id.is_some() || state.queued_action.is_some() {
                Some(track_id)
            } else {
                None
            }
        })
        .collect();

    let target_tick = next_quantize_boundary_tick(
        current_tick,
        LaunchQuantize::Global,
        doc.global_quantize,
        tempo_map,
    )?;

    let mut events = vec![SessionEvent::StopAllTriggered {
        target_tick,
        affected_tracks: tracks.clone(),
    }];

    for track_id in tracks {
        events.extend(queue_stop_track(doc, track_id, current_tick, tempo_map)?);
    }

    Ok(events)
}

pub fn advance_to_tick(
    doc: &mut SessionDocument,
    target_tick: Tick,
    tempo_map: &TempoMap,
) -> Result<Vec<SessionEvent>, SessionLauncherError> {
    let mut events = Vec::new();

    loop {
        let next = find_earliest_pending_event(doc, target_tick);
        let Some((event_tick, track_id, kind)) = next else {
            break;
        };

        match kind {
            PendingEventKind::QueuedAction => {
                let queued = doc
                    .track_states
                    .get_mut(&track_id)
                    .and_then(|state| state.queued_action.take());
                if let Some(action) = queued {
                    match action {
                        QueuedTrackAction::Launch {
                            scene_id,
                            record_mode,
                            ..
                        } => {
                            events.extend(execute_launch_at_tick(
                                doc,
                                track_id,
                                scene_id,
                                event_tick,
                                record_mode,
                                tempo_map,
                            )?);
                        }
                        QueuedTrackAction::Stop { .. } => {
                            events.extend(execute_stop_at_tick(doc, track_id, event_tick));
                        }
                    }
                }
            }
            PendingEventKind::FollowAction => {
                events.extend(execute_follow_action_at_tick(
                    doc, track_id, event_tick, tempo_map,
                )?);
            }
        }
    }

    Ok(events)
}

fn find_earliest_pending_event(
    doc: &SessionDocument,
    target_tick: Tick,
) -> Option<(Tick, TrackId, PendingEventKind)> {
    let mut best: Option<(Tick, TrackId, PendingEventKind)> = None;

    for (&track_id, state) in &doc.track_states {
        if let Some(queued) = state.queued_action {
            let tick = queued.target_tick();
            if tick <= target_tick {
                let candidate = (tick, track_id, PendingEventKind::QueuedAction);
                if is_earlier(candidate, best) {
                    best = Some(candidate);
                }
            }
        }
        if let Some(follow_tick) = state.follow_action_armed_tick
            && follow_tick <= target_tick
        {
            let candidate = (follow_tick, track_id, PendingEventKind::FollowAction);
            if is_earlier(candidate, best) {
                best = Some(candidate);
            }
        }
    }

    best
}

fn is_earlier(
    candidate: (Tick, TrackId, PendingEventKind),
    current: Option<(Tick, TrackId, PendingEventKind)>,
) -> bool {
    let Some((cur_tick, cur_track, cur_kind)) = current else {
        return true;
    };
    if candidate.0 != cur_tick {
        return candidate.0 < cur_tick;
    }
    if candidate.1 != cur_track {
        return candidate.1 < cur_track;
    }
    matches!(candidate.2, PendingEventKind::QueuedAction)
        && matches!(cur_kind, PendingEventKind::FollowAction)
}

fn clear_previous_queued_state(doc: &mut SessionDocument, track_id: TrackId) {
    let Some(state) = doc.track_states.get_mut(&track_id) else {
        return;
    };
    let active_scene = state.active_scene_id;
    let active_started = state.active_started_tick;
    let active_recording = state.active_is_recording;
    let previous = state.queued_action.take();

    if let Some(action) = previous {
        match action {
            QueuedTrackAction::Launch { scene_id, .. } => {
                if active_scene != Some(scene_id)
                    && let Some(slot) = doc.slot_mut(track_id, scene_id)
                {
                    slot.play_state = SlotPlayState::Stopped;
                }
            }
            QueuedTrackAction::Stop { .. } => {
                if let (Some(scene_id), Some(started_tick)) = (active_scene, active_started)
                    && let Some(slot) = doc.slot_mut(track_id, scene_id)
                {
                    slot.play_state = if active_recording {
                        SlotPlayState::Recording { started_tick }
                    } else {
                        SlotPlayState::Playing { started_tick }
                    };
                }
            }
        }
    }
}

fn execute_launch_at_tick(
    doc: &mut SessionDocument,
    track_id: TrackId,
    scene_id: SceneId,
    tick: Tick,
    record_mode: bool,
    tempo_map: &TempoMap,
) -> Result<Vec<SessionEvent>, SessionLauncherError> {
    let mut events = Vec::new();

    let prev_active = doc
        .track_state(track_id)
        .and_then(|state| state.active_scene_id);
    if let Some(old_scene_id) = prev_active {
        if let Some(old_slot) = doc.slot_mut(track_id, old_scene_id) {
            old_slot.play_state = SlotPlayState::Stopped;
        }
        events.push(SessionEvent::SlotStopped {
            track_id,
            scene_id: old_scene_id,
            tick,
        });
    }

    let follow_cfg = match doc.slot(track_id, scene_id) {
        Some(slot) if slot.clip.is_some() => slot.follow_action,
        _ => {
            return Err(SessionLauncherError::SlotEmpty { track_id, scene_id });
        }
    };

    if let Some(slot) = doc.slot_mut(track_id, scene_id) {
        slot.play_state = if record_mode {
            SlotPlayState::Recording { started_tick: tick }
        } else {
            SlotPlayState::Playing { started_tick: tick }
        };
    }

    let armed_tick = if follow_cfg.enabled {
        let ts = tempo_map.time_signature_at(tick);
        let duration = follow_cfg.follow_after_bars_beats.to_ticks(ts)?;
        let trigger_tick = tick
            .get()
            .checked_add(duration.get())
            .ok_or(SessionLauncherError::TickOverflow)?;
        Some(Tick::new(trigger_tick))
    } else {
        None
    };

    let state = doc.ensure_track_state_mut(track_id);
    state.active_scene_id = Some(scene_id);
    state.active_started_tick = Some(tick);
    state.active_is_recording = record_mode;
    state.queued_action = None;
    state.follow_action_armed_tick = armed_tick;

    events.push(SessionEvent::SlotLaunched {
        track_id,
        scene_id,
        tick,
        is_recording: record_mode,
    });

    Ok(events)
}

fn execute_stop_at_tick(
    doc: &mut SessionDocument,
    track_id: TrackId,
    tick: Tick,
) -> Vec<SessionEvent> {
    let mut events = Vec::new();
    let Some(state) = doc.track_states.get_mut(&track_id) else {
        return events;
    };
    let prev_active = state.active_scene_id.take();
    state.active_started_tick = None;
    state.active_is_recording = false;
    state.queued_action = None;
    state.follow_action_armed_tick = None;

    if let Some(scene_id) = prev_active {
        if let Some(slot) = doc.slot_mut(track_id, scene_id) {
            slot.play_state = SlotPlayState::Stopped;
        }
        events.push(SessionEvent::SlotStopped {
            track_id,
            scene_id,
            tick,
        });
    }

    events
}

fn execute_follow_action_at_tick(
    doc: &mut SessionDocument,
    track_id: TrackId,
    follow_tick: Tick,
    tempo_map: &TempoMap,
) -> Result<Vec<SessionEvent>, SessionLauncherError> {
    let Some(state) = doc.track_states.get_mut(&track_id) else {
        return Ok(Vec::new());
    };
    state.follow_action_armed_tick = None;
    let Some(source_scene_id) = state.active_scene_id else {
        return Ok(Vec::new());
    };

    let Some(follow_cfg) = doc
        .slot(track_id, source_scene_id)
        .map(|slot| slot.follow_action)
    else {
        return Ok(Vec::new());
    };

    if !follow_cfg.enabled {
        return Ok(Vec::new());
    }

    let chosen_action = pick_weighted_follow_action(doc, follow_cfg);
    let target_scene = resolve_follow_action_target(doc, track_id, source_scene_id, chosen_action);

    let mut events = vec![SessionEvent::FollowActionTriggered {
        track_id,
        source_scene_id,
        action: chosen_action,
        target_scene_id: target_scene,
        scheduled_tick: follow_tick,
    }];

    match chosen_action {
        FollowAction::None => {}
        FollowAction::Stop => {
            events.extend(execute_stop_at_tick(doc, track_id, follow_tick));
        }
        FollowAction::PlayAgain
        | FollowAction::Previous
        | FollowAction::Next
        | FollowAction::First
        | FollowAction::Last
        | FollowAction::Any
        | FollowAction::Other => {
            if let Some(next_scene_id) = target_scene {
                events.extend(execute_launch_at_tick(
                    doc,
                    track_id,
                    next_scene_id,
                    follow_tick,
                    false,
                    tempo_map,
                )?);
            }
        }
    }

    Ok(events)
}

fn pick_weighted_follow_action(
    doc: &mut SessionDocument,
    cfg: super::types::FollowActionConfig,
) -> FollowAction {
    if cfg.chance_a_percent == 100 {
        return cfg.action_a;
    }
    if cfg.chance_a_percent == 0 {
        return cfg.action_b;
    }
    let roll = (next_deterministic_u64(doc) % 100) as u8;
    if roll < cfg.chance_a_percent {
        cfg.action_a
    } else {
        cfg.action_b
    }
}

fn resolve_follow_action_target(
    doc: &mut SessionDocument,
    track_id: TrackId,
    source_scene_id: SceneId,
    action: FollowAction,
) -> Option<SceneId> {
    let populated = doc.populated_scenes_for_track(track_id);
    if populated.is_empty() {
        return None;
    }
    let cur_pos = populated.iter().position(|&id| id == source_scene_id);
    match action {
        FollowAction::None | FollowAction::Stop => None,
        FollowAction::PlayAgain => Some(source_scene_id),
        FollowAction::First => populated.first().copied(),
        FollowAction::Last => populated.last().copied(),
        FollowAction::Previous => {
            let idx = cur_pos?;
            let prev = if idx == 0 {
                populated.len() - 1
            } else {
                idx - 1
            };
            Some(populated[prev])
        }
        FollowAction::Next => {
            let idx = cur_pos?;
            let next = (idx + 1) % populated.len();
            Some(populated[next])
        }
        FollowAction::Any => {
            let pick = (next_deterministic_u64(doc) as usize) % populated.len();
            Some(populated[pick])
        }
        FollowAction::Other => {
            let others: Vec<SceneId> = populated
                .into_iter()
                .filter(|&id| id != source_scene_id)
                .collect();
            if others.is_empty() {
                None
            } else {
                let pick = (next_deterministic_u64(doc) as usize) % others.len();
                Some(others[pick])
            }
        }
    }
}
