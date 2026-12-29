use thiserror::Error;
use unbound_app::{AppRuntime, Application};
use unbound_daw_core::bus::Actor;
use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::session_launcher::{
    SceneId, SessionCommand, SessionEvent, SessionHistory, SessionLauncherError,
    SessionToArrangementRecorder, SessionTransaction, SlotKey, load_session_document,
};
use unbound_daw_core::timebase::Tick;
use unbound_ui::theme::ThemeKind;

use super::copy::{
    COPY_STATUS_NOTHING_TO_REDO, COPY_STATUS_NOTHING_TO_UNDO, COPY_STATUS_QUANTIZE_UPDATED,
    COPY_STATUS_READY, COPY_STATUS_RECORDING_STARTED, COPY_STATUS_RECORDING_STOPPED_EMPTY,
    COPY_STATUS_REDONE, COPY_STATUS_SCENE_ADDED, COPY_STATUS_SCENE_REMOVED,
    COPY_STATUS_SCENE_TRIGGERED, COPY_STATUS_SLOT_LAUNCHED, COPY_STATUS_SLOT_QUEUED,
    COPY_STATUS_SLOT_RECORDING, COPY_STATUS_STOP_ALL, COPY_STATUS_SWITCHED_TO_ARRANGEMENT,
    COPY_STATUS_SWITCHED_TO_SESSION, COPY_STATUS_TRACK_STOPPED, COPY_STATUS_UNDONE,
    format_recording_commit_status, format_scene_default_name,
};
use super::types::{SessionViewAction, WorkspaceViewMode};

const DEFAULT_SESSION_HISTORY_DEPTH: usize = 64;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum SessionViewError {
    #[error("无法执行场景视图操作：{0}")]
    Core(#[from] SessionLauncherError),
    #[error("场景名称不能为空")]
    EmptySceneName,
    #[error("未找到目标音轨")]
    TrackNotFound(TrackId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionViewState {
    pub view_mode: WorkspaceViewMode,
    pub selected_track_id: Option<TrackId>,
    pub selected_scene_id: Option<SceneId>,
    pub selected_slot: Option<SlotKey>,
    pub hovered_slot: Option<SlotKey>,
    pub current_tick: Tick,
    pub is_playing: bool,
    pub record_to_arrangement_armed: bool,
    pub last_committed_midi_clips: usize,
    pub last_committed_audio_clips: usize,
    pub status_message: String,
    pub last_error: Option<String>,
    pub revision: u64,
    pub theme: ThemeKind,
}

impl Default for SessionViewState {
    fn default() -> Self {
        Self {
            view_mode: WorkspaceViewMode::Session,
            selected_track_id: None,
            selected_scene_id: None,
            selected_slot: None,
            hovered_slot: None,
            current_tick: Tick::ZERO,
            is_playing: false,
            record_to_arrangement_armed: false,
            last_committed_midi_clips: 0,
            last_committed_audio_clips: 0,
            status_message: COPY_STATUS_READY.to_string(),
            last_error: None,
            revision: 0,
            theme: ThemeKind::Dark,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SessionViewController {
    pub history: SessionHistory,
    pub recorder: SessionToArrangementRecorder,
    pub view_state: SessionViewState,
}

impl Default for SessionViewController {
    fn default() -> Self {
        Self::new()
    }
}

impl SessionViewController {
    pub fn new() -> Self {
        let history = match SessionHistory::new(DEFAULT_SESSION_HISTORY_DEPTH) {
            Ok(h) => h,
            Err(_) => unreachable!(),
        };
        Self {
            history,
            recorder: SessionToArrangementRecorder::new(),
            view_state: SessionViewState::default(),
        }
    }

    pub fn handle_tab_shortcut(&mut self, project: &mut Project) -> Result<bool, SessionViewError> {
        self.apply_action(project, SessionViewAction::ToggleViewMode)
    }

    fn commit_commands(
        &mut self,
        project: &mut Project,
        label: &str,
        commands: Vec<SessionCommand>,
    ) -> Result<Vec<SessionEvent>, SessionViewError> {
        let tx_label = NonEmptyString::new(label).map_err(|_| SessionViewError::EmptySceneName)?;
        let tx = SessionTransaction::new(Actor::Human, tx_label, commands)?;
        let outcome = self.history.commit(project, tx)?;
        if self.recorder.is_recording() {
            let doc = load_session_document(project)?;
            self.recorder.record_events(&outcome.events, &doc);
        }
        Ok(outcome.events)
    }

    pub fn apply_action(
        &mut self,
        project: &mut Project,
        action: SessionViewAction,
    ) -> Result<bool, SessionViewError> {
        self.view_state.last_error = None;
        let changed = match action {
            SessionViewAction::SetViewMode(mode) => {
                if self.view_state.view_mode == mode {
                    false
                } else {
                    self.view_state.view_mode = mode;
                    self.view_state.status_message = match mode {
                        WorkspaceViewMode::Session => COPY_STATUS_SWITCHED_TO_SESSION.to_string(),
                        WorkspaceViewMode::Arrangement => {
                            COPY_STATUS_SWITCHED_TO_ARRANGEMENT.to_string()
                        }
                    };
                    true
                }
            }
            SessionViewAction::ToggleViewMode => {
                let next = self.view_state.view_mode.toggled();
                self.view_state.view_mode = next;
                self.view_state.status_message = match next {
                    WorkspaceViewMode::Session => COPY_STATUS_SWITCHED_TO_SESSION.to_string(),
                    WorkspaceViewMode::Arrangement => {
                        COPY_STATUS_SWITCHED_TO_ARRANGEMENT.to_string()
                    }
                };
                true
            }
            SessionViewAction::SelectSlot(slot) => {
                if self.view_state.selected_slot == slot {
                    false
                } else {
                    self.view_state.selected_slot = slot;
                    if let Some(key) = slot {
                        self.view_state.selected_track_id = Some(key.track_id);
                        self.view_state.selected_scene_id = Some(key.scene_id);
                    }
                    true
                }
            }
            SessionViewAction::HoverSlot(slot) => {
                if self.view_state.hovered_slot == slot {
                    false
                } else {
                    self.view_state.hovered_slot = slot;
                    true
                }
            }
            SessionViewAction::SelectTrack(track_id) => {
                if self.view_state.selected_track_id == track_id {
                    false
                } else {
                    self.view_state.selected_track_id = track_id;
                    true
                }
            }
            SessionViewAction::SelectScene(scene_id) => {
                if self.view_state.selected_scene_id == scene_id {
                    false
                } else {
                    self.view_state.selected_scene_id = scene_id;
                    true
                }
            }
            SessionViewAction::ClickSlot { track_id, scene_id } => {
                let doc = load_session_document(project)?;
                let has_clip = doc
                    .slot(track_id, scene_id)
                    .is_some_and(|slot| slot.clip.is_some());
                let track_armed = project
                    .tracks
                    .get(&track_id)
                    .is_some_and(|track| track.record_arm.armed);
                self.view_state.selected_slot = Some(SlotKey::new(track_id, scene_id));
                self.view_state.selected_track_id = Some(track_id);
                self.view_state.selected_scene_id = Some(scene_id);

                if has_clip {
                    let events = self.commit_commands(
                        project,
                        "触发片段槽位",
                        vec![SessionCommand::LaunchSlot {
                            track_id,
                            scene_id,
                            current_tick: self.view_state.current_tick,
                            record_mode: track_armed,
                        }],
                    )?;
                    self.view_state.is_playing = true;
                    self.view_state.status_message = status_from_launch_events(&events).to_string();
                } else {
                    self.commit_commands(
                        project,
                        "停止音轨片段",
                        vec![SessionCommand::StopTrack {
                            track_id,
                            current_tick: self.view_state.current_tick,
                        }],
                    )?;
                    self.view_state.status_message = COPY_STATUS_TRACK_STOPPED.to_string();
                }
                true
            }
            SessionViewAction::LaunchSlot {
                track_id,
                scene_id,
                record_mode,
            } => {
                let events = self.commit_commands(
                    project,
                    "触发片段槽位",
                    vec![SessionCommand::LaunchSlot {
                        track_id,
                        scene_id,
                        current_tick: self.view_state.current_tick,
                        record_mode,
                    }],
                )?;
                self.view_state.selected_slot = Some(SlotKey::new(track_id, scene_id));
                self.view_state.selected_track_id = Some(track_id);
                self.view_state.selected_scene_id = Some(scene_id);
                self.view_state.is_playing = true;
                self.view_state.status_message = status_from_launch_events(&events).to_string();
                true
            }
            SessionViewAction::StopTrack { track_id } => {
                self.commit_commands(
                    project,
                    "停止音轨片段",
                    vec![SessionCommand::StopTrack {
                        track_id,
                        current_tick: self.view_state.current_tick,
                    }],
                )?;
                self.view_state.selected_track_id = Some(track_id);
                self.view_state.status_message = COPY_STATUS_TRACK_STOPPED.to_string();
                true
            }
            SessionViewAction::TriggerScene { scene_id } => {
                self.commit_commands(
                    project,
                    "触发整行场景",
                    vec![SessionCommand::TriggerScene {
                        scene_id,
                        current_tick: self.view_state.current_tick,
                    }],
                )?;
                self.view_state.selected_scene_id = Some(scene_id);
                self.view_state.is_playing = true;
                self.view_state.status_message = COPY_STATUS_SCENE_TRIGGERED.to_string();
                true
            }
            SessionViewAction::StopAllClips => {
                self.commit_commands(
                    project,
                    "停止全部片段",
                    vec![SessionCommand::StopAllClips {
                        current_tick: self.view_state.current_tick,
                    }],
                )?;
                self.view_state.status_message = COPY_STATUS_STOP_ALL.to_string();
                true
            }
            SessionViewAction::AddScene {
                name,
                color_index,
                bpm_override,
                time_signature_override,
            } => {
                let doc = load_session_document(project)?;
                let raw_name =
                    name.unwrap_or_else(|| format_scene_default_name(doc.scenes.len() + 1));
                let scene_name =
                    NonEmptyString::new(raw_name).map_err(|_| SessionViewError::EmptySceneName)?;
                let events = self.commit_commands(
                    project,
                    "新增场景行",
                    vec![SessionCommand::AddScene {
                        scene_id: None,
                        name: scene_name,
                        color_index,
                        bpm_override,
                        time_signature_override,
                    }],
                )?;
                if let Some(SessionEvent::SceneAdded { scene_id, .. }) = events.first() {
                    self.view_state.selected_scene_id = Some(*scene_id);
                }
                self.view_state.status_message = COPY_STATUS_SCENE_ADDED.to_string();
                true
            }
            SessionViewAction::RemoveScene { scene_id } => {
                self.commit_commands(
                    project,
                    "移除场景行",
                    vec![SessionCommand::RemoveScene { scene_id }],
                )?;
                if self.view_state.selected_scene_id == Some(scene_id) {
                    self.view_state.selected_scene_id = None;
                }
                if self
                    .view_state
                    .selected_slot
                    .is_some_and(|slot| slot.scene_id == scene_id)
                {
                    self.view_state.selected_slot = None;
                }
                self.view_state.status_message = COPY_STATUS_SCENE_REMOVED.to_string();
                true
            }
            SessionViewAction::AssignSlotClip {
                track_id,
                scene_id,
                clip,
            } => {
                self.commit_commands(
                    project,
                    "装载片段至槽位",
                    vec![SessionCommand::AssignSlotClip {
                        track_id,
                        scene_id,
                        clip,
                    }],
                )?;
                self.view_state.selected_slot = Some(SlotKey::new(track_id, scene_id));
                true
            }
            SessionViewAction::ClearSlotClip { track_id, scene_id } => {
                self.commit_commands(
                    project,
                    "清空片段槽位",
                    vec![SessionCommand::ClearSlotClip { track_id, scene_id }],
                )?;
                true
            }
            SessionViewAction::SetGlobalQuantize(quantize) => {
                self.commit_commands(
                    project,
                    "切换全局量化",
                    vec![SessionCommand::SetGlobalQuantize { quantize }],
                )?;
                self.view_state.status_message = COPY_STATUS_QUANTIZE_UPDATED.to_string();
                true
            }
            SessionViewAction::SetSlotQuantize {
                track_id,
                scene_id,
                quantize,
            } => {
                self.commit_commands(
                    project,
                    "切换槽位量化",
                    vec![SessionCommand::SetSlotQuantize {
                        track_id,
                        scene_id,
                        quantize,
                    }],
                )?;
                self.view_state.status_message = COPY_STATUS_QUANTIZE_UPDATED.to_string();
                true
            }
            SessionViewAction::ToggleTrackMute(track_id) => {
                let track = project
                    .tracks
                    .get_mut(&track_id)
                    .ok_or(SessionViewError::TrackNotFound(track_id))?;
                track.mute = !track.mute;
                self.view_state.selected_track_id = Some(track_id);
                true
            }
            SessionViewAction::ToggleTrackSolo(track_id) => {
                let track = project
                    .tracks
                    .get_mut(&track_id)
                    .ok_or(SessionViewError::TrackNotFound(track_id))?;
                track.solo = !track.solo;
                self.view_state.selected_track_id = Some(track_id);
                true
            }
            SessionViewAction::ToggleTrackRecordArm(track_id) => {
                let track = project
                    .tracks
                    .get_mut(&track_id)
                    .ok_or(SessionViewError::TrackNotFound(track_id))?;
                track.record_arm.armed = !track.record_arm.armed;
                self.view_state.selected_track_id = Some(track_id);
                true
            }
            SessionViewAction::ToggleRecordToArrangement => {
                if self.recorder.is_recording() {
                    self.recorder.stop_recording(self.view_state.current_tick)?;
                    self.view_state.record_to_arrangement_armed = false;
                    let plan = self.recorder.build_materialization_plan(project)?;
                    if plan.is_empty() {
                        self.view_state.last_committed_midi_clips = 0;
                        self.view_state.last_committed_audio_clips = 0;
                        self.view_state.status_message =
                            COPY_STATUS_RECORDING_STOPPED_EMPTY.to_string();
                    } else {
                        let events = self.commit_commands(
                            project,
                            "写入场景演出至时间轴",
                            vec![SessionCommand::CommitArrangementPlan { plan }],
                        )?;
                        let (midi_count, audio_count) = events
                            .iter()
                            .find_map(|event| match event {
                                SessionEvent::RecordingCommitted {
                                    written_midi_clips,
                                    written_audio_clips,
                                } => Some((*written_midi_clips, *written_audio_clips)),
                                _ => None,
                            })
                            .unwrap_or((0, 0));
                        self.view_state.last_committed_midi_clips = midi_count;
                        self.view_state.last_committed_audio_clips = audio_count;
                        self.view_state.status_message =
                            format_recording_commit_status(midi_count, audio_count);
                    }
                } else {
                    let doc = load_session_document(project)?;
                    self.recorder
                        .start_recording(self.view_state.current_tick, &doc)?;
                    self.view_state.record_to_arrangement_armed = true;
                    self.view_state.status_message = COPY_STATUS_RECORDING_STARTED.to_string();
                }
                true
            }
            SessionViewAction::AdvancePlayhead(target_tick) => {
                if target_tick == self.view_state.current_tick {
                    false
                } else {
                    self.view_state.current_tick = target_tick;
                    let _ = self.commit_commands(
                        project,
                        "推进量化调度时钟",
                        vec![SessionCommand::AdvanceToTick { target_tick }],
                    )?;
                    true
                }
            }
            SessionViewAction::SetPlaying(playing) => {
                if self.view_state.is_playing == playing {
                    false
                } else {
                    self.view_state.is_playing = playing;
                    true
                }
            }
            SessionViewAction::Undo => {
                if !self.history.can_undo() {
                    self.view_state.status_message = COPY_STATUS_NOTHING_TO_UNDO.to_string();
                    false
                } else {
                    self.history.undo(project)?;
                    self.view_state.status_message = COPY_STATUS_UNDONE.to_string();
                    true
                }
            }
            SessionViewAction::Redo => {
                if !self.history.can_redo() {
                    self.view_state.status_message = COPY_STATUS_NOTHING_TO_REDO.to_string();
                    false
                } else {
                    self.history.redo(project)?;
                    self.view_state.status_message = COPY_STATUS_REDONE.to_string();
                    true
                }
            }
        };

        if changed {
            self.view_state.revision = self.view_state.revision.saturating_add(1);
        }
        Ok(changed)
    }
}

fn status_from_launch_events(events: &[SessionEvent]) -> &'static str {
    for event in events {
        match event {
            SessionEvent::SlotLaunched {
                is_recording: true, ..
            } => return COPY_STATUS_SLOT_RECORDING,
            SessionEvent::SlotLaunched {
                is_recording: false,
                ..
            } => return COPY_STATUS_SLOT_LAUNCHED,
            SessionEvent::SlotLaunchQueued { .. } => return COPY_STATUS_SLOT_QUEUED,
            _ => {}
        }
    }
    COPY_STATUS_SLOT_LAUNCHED
}

pub fn apply_session_view_action<A: Application>(
    controller: &mut SessionViewController,
    project: &mut Project,
    runtime: &mut AppRuntime<A>,
    action: SessionViewAction,
) -> Result<bool, SessionViewError> {
    let result = controller.apply_action(project, action);
    match &result {
        Ok(true) => {
            runtime.invalidate();
        }
        Err(err) => {
            controller.view_state.last_error = Some(err.to_string());
            controller.view_state.status_message = err.to_string();
            runtime.invalidate();
        }
        Ok(false) => {}
    }
    result
}
