use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::id::TrackId;
use crate::timebase::{BpmMilli, Tick, TimeSignature};

use super::error::SessionLauncherModelError;
use super::follow_action::{
    DeterministicFollowRng, FollowActionResolution, FollowActionTarget,
    MAX_FOLLOW_ACTION_JUMP_DEPTH, resolve_follow_action_target, select_follow_action_branch,
};
use super::model::{ClipLaunchMode, SessionMatrixModel, SlotPlaybackState};
use super::quantize::compute_legato_phase_offset;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PendingTrackAction {
    Launch { scene_index: u16, launch_tick: Tick },
    Stop { stop_tick: Tick },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackRuntimeState {
    pub active_scene: Option<u16>,
    pub active_start_tick: Tick,
    pub active_phase_origin_ticks: u64,
    pub active_loop_start_ticks: u64,
    pub active_loop_length_ticks: u64,
    pub next_follow_action_tick: Option<Tick>,
    pub next_repeat_tick: Option<Tick>,
    pub repeat_interval_ticks: u64,
    pub gate_held: bool,
    pub pending: Option<PendingTrackAction>,
    pub trigger_seq: u64,
}

impl Default for TrackRuntimeState {
    fn default() -> Self {
        Self {
            active_scene: None,
            active_start_tick: Tick::ZERO,
            active_phase_origin_ticks: 0,
            active_loop_start_ticks: 0,
            active_loop_length_ticks: 0,
            next_follow_action_tick: None,
            next_repeat_tick: None,
            repeat_interval_ticks: 0,
            gate_held: false,
            pending: None,
            trigger_seq: 0,
        }
    }
}

impl TrackRuntimeState {
    pub fn current_loop_offset(&self, now_tick: Tick) -> Option<u64> {
        if self.active_scene.is_none() || self.active_loop_length_ticks == 0 {
            return None;
        }
        let elapsed = now_tick.get().saturating_sub(self.active_start_tick.get());
        let relative = self
            .active_phase_origin_ticks
            .saturating_sub(self.active_loop_start_ticks);
        let advanced = relative.saturating_add(elapsed);
        Some(advanced % self.active_loop_length_ticks)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SessionLauncherEvent {
    SlotQueued {
        track_id: TrackId,
        scene_index: u16,
        launch_tick: Tick,
    },
    SlotStarted {
        track_id: TrackId,
        scene_index: u16,
        start_tick: Tick,
        phase_offset_ticks: u64,
        legato_applied: bool,
        crossfade_samples: u32,
    },
    SlotStopQueued {
        track_id: TrackId,
        stop_tick: Tick,
    },
    SlotStopped {
        track_id: TrackId,
        scene_index: u16,
        stop_tick: Tick,
    },
    SceneLaunched {
        scene_index: u16,
        bpm_override: Option<BpmMilli>,
        time_signature_override: Option<TimeSignature>,
    },
    FollowActionTriggered {
        track_id: TrackId,
        from_scene: u16,
        target: FollowActionTarget,
        resolution: FollowActionResolution,
        trigger_seq: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionLauncherStateMachine {
    model: SessionMatrixModel,
    track_states: BTreeMap<TrackId, TrackRuntimeState>,
    current_tick: Tick,
    current_time_signature: TimeSignature,
    current_bpm_override: Option<BpmMilli>,
    active_scene_index: Option<u16>,
}

impl SessionLauncherStateMachine {
    pub fn new(model: SessionMatrixModel) -> Result<Self, SessionLauncherModelError> {
        model.validate()?;
        let mut track_states = BTreeMap::new();
        for &track_id in &model.tracks {
            track_states.insert(track_id, TrackRuntimeState::default());
        }
        let current_time_signature = model.default_time_signature;
        Ok(Self {
            model,
            track_states,
            current_tick: Tick::ZERO,
            current_time_signature,
            current_bpm_override: None,
            active_scene_index: None,
        })
    }

    pub const fn model(&self) -> &SessionMatrixModel {
        &self.model
    }

    pub const fn current_tick(&self) -> Tick {
        self.current_tick
    }

    pub const fn current_time_signature(&self) -> TimeSignature {
        self.current_time_signature
    }

    pub const fn current_bpm_override(&self) -> Option<BpmMilli> {
        self.current_bpm_override
    }

    pub const fn active_scene_index(&self) -> Option<u16> {
        self.active_scene_index
    }

    pub fn track_state(&self, track_id: TrackId) -> Option<&TrackRuntimeState> {
        self.track_states.get(&track_id)
    }

    pub fn set_time_signature(&mut self, time_signature: TimeSignature) {
        self.current_time_signature = time_signature;
    }

    pub fn launch_slot(
        &mut self,
        track_id: TrackId,
        scene_index: u16,
        now_tick: Tick,
    ) -> Result<Vec<SessionLauncherEvent>, SessionLauncherModelError> {
        if !self.model.tracks.contains(&track_id) {
            return Err(SessionLauncherModelError::UnknownTrack { track_id });
        }
        if !self.model.scenes.contains_key(&scene_index) {
            return Err(SessionLauncherModelError::UnknownScene { scene_index });
        }
        self.current_tick = now_tick;
        let Some(slot_snapshot) = self.model.slot(track_id, scene_index).cloned() else {
            return self.stop_track(track_id, now_tick);
        };
        if !slot_snapshot.is_populated() {
            return self.stop_track(track_id, now_tick);
        }

        let state = self.track_states.entry(track_id).or_default();
        if slot_snapshot.launch_mode == ClipLaunchMode::Toggle
            && state.active_scene == Some(scene_index)
        {
            return self.stop_track(track_id, now_tick);
        }
        if matches!(
            slot_snapshot.launch_mode,
            ClipLaunchMode::Gate | ClipLaunchMode::Repeat
        ) {
            state.gate_held = true;
        }

        let launch_tick = slot_snapshot.quantize_override.next_launch_tick(
            now_tick,
            self.current_time_signature,
            self.model.global_quantize,
        )?;
        let repeat_step = if slot_snapshot.launch_mode == ClipLaunchMode::Repeat {
            let step = slot_snapshot
                .quantize_override
                .step_ticks(self.current_time_signature, self.model.global_quantize)?;
            if step > 0 {
                step
            } else {
                slot_snapshot.loop_length_ticks
            }
        } else {
            0
        };

        let mut events = Vec::new();
        if launch_tick == now_tick {
            self.execute_slot_start(track_id, scene_index, now_tick, repeat_step, &mut events)?;
        } else {
            self.clear_queued_slot_markers(track_id);
            let runtime = self.track_states.entry(track_id).or_default();
            runtime.pending = Some(PendingTrackAction::Launch {
                scene_index,
                launch_tick,
            });
            runtime.repeat_interval_ticks = repeat_step;
            if let Some(slot_mut) = self.model.slot_mut(track_id, scene_index) {
                slot_mut.playback_state = SlotPlaybackState::QueuedToPlay;
            }
            events.push(SessionLauncherEvent::SlotQueued {
                track_id,
                scene_index,
                launch_tick,
            });
        }
        Ok(events)
    }

    pub fn release_slot(
        &mut self,
        track_id: TrackId,
        scene_index: u16,
        now_tick: Tick,
    ) -> Result<Vec<SessionLauncherEvent>, SessionLauncherModelError> {
        if !self.model.tracks.contains(&track_id) {
            return Err(SessionLauncherModelError::UnknownTrack { track_id });
        }
        self.current_tick = now_tick;
        let Some(slot_snapshot) = self.model.slot(track_id, scene_index).cloned() else {
            return Ok(Vec::new());
        };
        let state = self.track_states.entry(track_id).or_default();
        state.gate_held = false;
        match slot_snapshot.launch_mode {
            ClipLaunchMode::Gate => self.stop_track(track_id, now_tick),
            ClipLaunchMode::Repeat => {
                state.next_repeat_tick = None;
                state.repeat_interval_ticks = 0;
                Ok(Vec::new())
            }
            ClipLaunchMode::Trigger | ClipLaunchMode::Toggle => Ok(Vec::new()),
        }
    }

    pub fn stop_track(
        &mut self,
        track_id: TrackId,
        now_tick: Tick,
    ) -> Result<Vec<SessionLauncherEvent>, SessionLauncherModelError> {
        if !self.model.tracks.contains(&track_id) {
            return Err(SessionLauncherModelError::UnknownTrack { track_id });
        }
        self.current_tick = now_tick;
        let stop_tick = self.model.global_quantize.next_launch_tick(
            now_tick,
            self.current_time_signature,
            self.model.global_quantize,
        )?;
        let mut events = Vec::new();
        let active_scene = self
            .track_states
            .get(&track_id)
            .and_then(|s| s.active_scene);

        if active_scene.is_none() {
            self.clear_queued_slot_markers(track_id);
            if let Some(state) = self.track_states.get_mut(&track_id) {
                state.pending = None;
                state.next_repeat_tick = None;
                state.next_follow_action_tick = None;
                state.gate_held = false;
            }
            return Ok(events);
        }

        if stop_tick == now_tick {
            self.execute_track_stop(track_id, now_tick, &mut events);
        } else {
            self.clear_queued_slot_markers(track_id);
            if let Some(state) = self.track_states.get_mut(&track_id) {
                state.pending = Some(PendingTrackAction::Stop { stop_tick });
                state.next_repeat_tick = None;
            }
            if let Some(scene) = active_scene
                && let Some(slot_mut) = self.model.slot_mut(track_id, scene)
            {
                slot_mut.playback_state = SlotPlaybackState::QueuedToStop;
            }
            events.push(SessionLauncherEvent::SlotStopQueued {
                track_id,
                stop_tick,
            });
        }
        Ok(events)
    }

    pub fn stop_all(
        &mut self,
        now_tick: Tick,
    ) -> Result<Vec<SessionLauncherEvent>, SessionLauncherModelError> {
        let track_ids: Vec<TrackId> = self.model.tracks.iter().copied().collect();
        let mut all_events = Vec::new();
        for track_id in track_ids {
            let mut ev = self.stop_track(track_id, now_tick)?;
            all_events.append(&mut ev);
        }
        Ok(all_events)
    }

    pub fn launch_scene(
        &mut self,
        scene_index: u16,
        now_tick: Tick,
    ) -> Result<Vec<SessionLauncherEvent>, SessionLauncherModelError> {
        let Some(scene_spec) = self.model.scenes.get(&scene_index).cloned() else {
            return Err(SessionLauncherModelError::UnknownScene { scene_index });
        };
        self.current_tick = now_tick;
        self.active_scene_index = Some(scene_index);
        if let Some(bpm) = scene_spec.bpm_override {
            self.current_bpm_override = Some(bpm);
        }
        if let Some(ts) = scene_spec.time_signature_override {
            self.current_time_signature = ts;
        }
        let mut events = vec![SessionLauncherEvent::SceneLaunched {
            scene_index,
            bpm_override: scene_spec.bpm_override,
            time_signature_override: scene_spec.time_signature_override,
        }];
        let track_ids: Vec<TrackId> = self.model.tracks.iter().copied().collect();
        for track_id in track_ids {
            let has_clip = self
                .model
                .slot(track_id, scene_index)
                .map(|s| s.is_populated())
                .unwrap_or(false);
            if has_clip {
                let mut ev = self.launch_slot(track_id, scene_index, now_tick)?;
                events.append(&mut ev);
            } else {
                let mut ev = self.stop_track(track_id, now_tick)?;
                events.append(&mut ev);
            }
        }
        Ok(events)
    }

    pub fn advance_to(
        &mut self,
        target_tick: Tick,
    ) -> Result<Vec<SessionLauncherEvent>, SessionLauncherModelError> {
        if target_tick < self.current_tick {
            return Ok(Vec::new());
        }
        let mut events = Vec::new();
        let track_ids: Vec<TrackId> = self.model.tracks.iter().copied().collect();
        for track_id in track_ids {
            let mut follow_hops = 0usize;
            loop {
                let next_event_tick = self.next_scheduled_tick_for_track(track_id, target_tick);
                let Some(event_tick) = next_event_tick else {
                    break;
                };
                self.process_track_tick_event(track_id, event_tick, &mut follow_hops, &mut events)?;
                if follow_hops >= MAX_FOLLOW_ACTION_JUMP_DEPTH {
                    if let Some(state) = self.track_states.get_mut(&track_id) {
                        state.next_follow_action_tick = None;
                    }
                    break;
                }
            }
        }
        self.current_tick = target_tick;
        Ok(events)
    }

    fn next_scheduled_tick_for_track(&self, track_id: TrackId, target_tick: Tick) -> Option<Tick> {
        let state = self.track_states.get(&track_id)?;
        let mut earliest: Option<Tick> = None;
        if let Some(pending) = state.pending {
            let t = match pending {
                PendingTrackAction::Launch { launch_tick, .. } => launch_tick,
                PendingTrackAction::Stop { stop_tick } => stop_tick,
            };
            if t <= target_tick {
                earliest = Some(earliest.map_or(t, |cur| cur.min(t)));
            }
        }
        if let Some(t) = state.next_repeat_tick
            && t <= target_tick
        {
            earliest = Some(earliest.map_or(t, |cur| cur.min(t)));
        }
        if let Some(t) = state.next_follow_action_tick
            && t <= target_tick
        {
            earliest = Some(earliest.map_or(t, |cur| cur.min(t)));
        }
        earliest
    }

    fn process_track_tick_event(
        &mut self,
        track_id: TrackId,
        event_tick: Tick,
        follow_hops: &mut usize,
        events: &mut Vec<SessionLauncherEvent>,
    ) -> Result<(), SessionLauncherModelError> {
        let pending = self.track_states.get(&track_id).and_then(|s| s.pending);
        if let Some(action) = pending {
            match action {
                PendingTrackAction::Launch {
                    scene_index,
                    launch_tick,
                } if launch_tick == event_tick => {
                    let repeat_interval = self
                        .track_states
                        .get(&track_id)
                        .map(|s| s.repeat_interval_ticks)
                        .unwrap_or(0);
                    if let Some(state) = self.track_states.get_mut(&track_id) {
                        state.pending = None;
                    }
                    self.execute_slot_start(
                        track_id,
                        scene_index,
                        event_tick,
                        repeat_interval,
                        events,
                    )?;
                    return Ok(());
                }
                PendingTrackAction::Stop { stop_tick } if stop_tick == event_tick => {
                    if let Some(state) = self.track_states.get_mut(&track_id) {
                        state.pending = None;
                    }
                    self.execute_track_stop(track_id, event_tick, events);
                    return Ok(());
                }
                _ => {}
            }
        }

        let repeat_due = self
            .track_states
            .get(&track_id)
            .and_then(|s| s.next_repeat_tick)
            == Some(event_tick);
        if repeat_due {
            let (active_scene, gate_held, repeat_interval) = match self.track_states.get(&track_id)
            {
                Some(s) => (s.active_scene, s.gate_held, s.repeat_interval_ticks),
                None => (None, false, 0),
            };
            if let Some(scene_index) = active_scene
                && gate_held
                && repeat_interval > 0
            {
                self.execute_slot_start(
                    track_id,
                    scene_index,
                    event_tick,
                    repeat_interval,
                    events,
                )?;
                return Ok(());
            }
            if let Some(state) = self.track_states.get_mut(&track_id) {
                state.next_repeat_tick = None;
            }
            return Ok(());
        }

        let follow_due = self
            .track_states
            .get(&track_id)
            .and_then(|s| s.next_follow_action_tick)
            == Some(event_tick);
        if follow_due {
            *follow_hops += 1;
            self.execute_follow_action(track_id, event_tick, events)?;
        }
        Ok(())
    }

    fn execute_slot_start(
        &mut self,
        track_id: TrackId,
        scene_index: u16,
        start_tick: Tick,
        repeat_interval: u64,
        events: &mut Vec<SessionLauncherEvent>,
    ) -> Result<(), SessionLauncherModelError> {
        let Some(slot_snapshot) = self.model.slot(track_id, scene_index).cloned() else {
            self.execute_track_stop(track_id, start_tick, events);
            return Ok(());
        };
        if !slot_snapshot.is_populated() || slot_snapshot.loop_length_ticks == 0 {
            self.execute_track_stop(track_id, start_tick, events);
            return Ok(());
        }

        let prev_runtime = self
            .track_states
            .get(&track_id)
            .cloned()
            .unwrap_or_default();
        let prev_scene = prev_runtime.active_scene;
        let mut legato_applied = false;
        let phase_offset_ticks = if slot_snapshot.legato.enabled
            && prev_scene.is_some()
            && prev_runtime.active_loop_length_ticks > 0
        {
            if let Some(source_offset) = prev_runtime.current_loop_offset(start_tick) {
                legato_applied = true;
                compute_legato_phase_offset(
                    source_offset,
                    prev_runtime.active_loop_length_ticks,
                    slot_snapshot.loop_start_tick,
                    slot_snapshot.loop_length_ticks,
                )?
            } else {
                slot_snapshot.loop_start_tick
            }
        } else {
            slot_snapshot.loop_start_tick
        };

        if let Some(old_scene) = prev_scene
            && old_scene != scene_index
            && let Some(old_slot) = self.model.slot_mut(track_id, old_scene)
        {
            old_slot.playback_state = if old_slot.is_populated() {
                SlotPlaybackState::Stopped
            } else {
                SlotPlaybackState::Empty
            };
        }

        if let Some(slot_mut) = self.model.slot_mut(track_id, scene_index) {
            slot_mut.playback_state = SlotPlaybackState::Playing;
        }

        let next_follow_action_tick = if slot_snapshot.follow_action.enabled {
            let delta = slot_snapshot
                .follow_action
                .trigger_after_ticks(self.current_time_signature)?;
            if delta > 0 {
                let fire_at = start_tick
                    .get()
                    .checked_add(delta)
                    .ok_or(SessionLauncherModelError::TickOverflow)?;
                Some(Tick::new(fire_at))
            } else {
                None
            }
        } else {
            None
        };

        let next_repeat_tick = if slot_snapshot.launch_mode == ClipLaunchMode::Repeat
            && repeat_interval > 0
            && prev_runtime.gate_held
        {
            let next_t = start_tick
                .get()
                .checked_add(repeat_interval)
                .ok_or(SessionLauncherModelError::TickOverflow)?;
            Some(Tick::new(next_t))
        } else {
            None
        };

        let state = self.track_states.entry(track_id).or_default();
        state.active_scene = Some(scene_index);
        state.active_start_tick = start_tick;
        state.active_phase_origin_ticks = phase_offset_ticks;
        state.active_loop_start_ticks = slot_snapshot.loop_start_tick;
        state.active_loop_length_ticks = slot_snapshot.loop_length_ticks;
        state.next_follow_action_tick = next_follow_action_tick;
        state.next_repeat_tick = next_repeat_tick;
        state.repeat_interval_ticks = repeat_interval;

        events.push(SessionLauncherEvent::SlotStarted {
            track_id,
            scene_index,
            start_tick,
            phase_offset_ticks,
            legato_applied,
            crossfade_samples: slot_snapshot.legato.crossfade_samples,
        });
        Ok(())
    }

    fn execute_track_stop(
        &mut self,
        track_id: TrackId,
        stop_tick: Tick,
        events: &mut Vec<SessionLauncherEvent>,
    ) {
        self.clear_queued_slot_markers(track_id);
        let active_scene = self
            .track_states
            .get(&track_id)
            .and_then(|s| s.active_scene);
        if let Some(scene_index) = active_scene {
            if let Some(slot_mut) = self.model.slot_mut(track_id, scene_index) {
                slot_mut.playback_state = if slot_mut.is_populated() {
                    SlotPlaybackState::Stopped
                } else {
                    SlotPlaybackState::Empty
                };
            }
            events.push(SessionLauncherEvent::SlotStopped {
                track_id,
                scene_index,
                stop_tick,
            });
        }
        if let Some(state) = self.track_states.get_mut(&track_id) {
            state.active_scene = None;
            state.active_phase_origin_ticks = 0;
            state.active_loop_start_ticks = 0;
            state.active_loop_length_ticks = 0;
            state.next_follow_action_tick = None;
            state.next_repeat_tick = None;
            state.repeat_interval_ticks = 0;
            state.pending = None;
        }
    }

    fn execute_follow_action(
        &mut self,
        track_id: TrackId,
        event_tick: Tick,
        events: &mut Vec<SessionLauncherEvent>,
    ) -> Result<(), SessionLauncherModelError> {
        let Some(from_scene) = self
            .track_states
            .get(&track_id)
            .and_then(|s| s.active_scene)
        else {
            if let Some(state) = self.track_states.get_mut(&track_id) {
                state.next_follow_action_tick = None;
            }
            return Ok(());
        };
        let Some(slot_snapshot) = self.model.slot(track_id, from_scene).cloned() else {
            self.execute_track_stop(track_id, event_tick, events);
            return Ok(());
        };
        let trigger_seq = {
            let state = self.track_states.entry(track_id).or_default();
            let seq = state.trigger_seq;
            state.trigger_seq = state.trigger_seq.saturating_add(1);
            state.next_follow_action_tick = None;
            seq
        };

        let mut rng = DeterministicFollowRng::from_context(
            self.model.project_seed,
            track_id,
            from_scene,
            trigger_seq,
        );
        let target = select_follow_action_branch(&slot_snapshot.follow_action, &mut rng);
        let populated = self.model.populated_scenes_for_track(track_id);
        let resolution = resolve_follow_action_target(target, from_scene, &populated, &mut rng);

        events.push(SessionLauncherEvent::FollowActionTriggered {
            track_id,
            from_scene,
            target,
            resolution,
            trigger_seq,
        });

        match resolution {
            FollowActionResolution::NoOp => {}
            FollowActionResolution::StopTrack => {
                self.execute_track_stop(track_id, event_tick, events);
            }
            FollowActionResolution::LaunchScene(next_scene) => {
                self.execute_slot_start(track_id, next_scene, event_tick, 0, events)?;
            }
        }
        Ok(())
    }

    fn clear_queued_slot_markers(&mut self, track_id: TrackId) {
        if let Some(track_slots) = self.model.slots.get_mut(&track_id) {
            for slot in track_slots.values_mut() {
                if slot.playback_state == SlotPlaybackState::QueuedToPlay {
                    slot.playback_state = if slot.is_populated() {
                        SlotPlaybackState::Stopped
                    } else {
                        SlotPlaybackState::Empty
                    };
                } else if slot.playback_state == SlotPlaybackState::QueuedToStop {
                    slot.playback_state = SlotPlaybackState::Playing;
                }
            }
        }
    }
}
