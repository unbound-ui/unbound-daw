use std::path::PathBuf;

use serde_json::Value;
use unbound_app::prelude::{
    AppContext, AppEvent, AppKey, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_daw_core::bus::Actor;
use unbound_ui::theme::ThemeKind;

use crate::bridge::{
    BridgeError, EngineSnapshot, ShellEngineBridge, TransportState, UiEngineBridge, UiEngineCommand,
};
use crate::config::{DEFAULT_EXPORT_FILE_NAME, LaunchConfig};
use crate::control::{ControlInspectSummary, execute_control_action};
use crate::views::{DawAction, build_daw_shell};

pub struct DawApp {
    bridge: Box<dyn UiEngineBridge>,
    config: LaunchConfig,
}

impl DawApp {
    pub fn new(config: LaunchConfig) -> Result<Self, BridgeError> {
        let bridge = ShellEngineBridge::new()?;
        Ok(Self {
            bridge: Box::new(bridge),
            config,
        })
    }

    pub fn with_bridge(bridge: Box<dyn UiEngineBridge>, config: LaunchConfig) -> Self {
        Self { bridge, config }
    }

    pub fn initial_theme(&self) -> ThemeKind {
        self.config.theme
    }

    pub fn dispatch_bridge(
        &mut self,
        state: &mut DawAppState,
        command: UiEngineCommand,
    ) -> Result<(), BridgeError> {
        let snapshot = self.bridge.dispatch(command)?;
        state.snapshot = snapshot;
        Ok(())
    }

    pub fn execute_control(
        &mut self,
        state: &mut DawAppState,
        name: &str,
        params: &Value,
    ) -> Result<ControlInspectSummary, BridgeError> {
        let outcome = execute_control_action(
            self.bridge.as_mut(),
            state.theme,
            &state.export_dir,
            name,
            params,
        )?;
        state.snapshot = outcome.snapshot;
        state.theme = outcome.theme;
        Ok(state.inspect_summary())
    }

    pub fn apply_action(&mut self, state: &mut DawAppState, action: DawAction) -> DirtyFlags {
        state.notice_message = None;
        let result = match action {
            DawAction::TogglePlay => self.bridge.dispatch(UiEngineCommand::TogglePlay),
            DawAction::Stop => self.bridge.dispatch(UiEngineCommand::Stop),
            DawAction::ToggleLoop => self.bridge.dispatch(UiEngineCommand::ToggleLoop),
            DawAction::AdjustBpmMilli(delta) => {
                let current = i64::from(state.snapshot.bpm_milli);
                let target = (current + i64::from(delta)).clamp(20_000, 400_000) as u32;
                self.bridge.dispatch(UiEngineCommand::SetBpmMilli {
                    bpm_milli: target,
                    actor: Actor::Human,
                })
            }
            DawAction::Undo => self.bridge.dispatch(UiEngineCommand::Undo),
            DawAction::Redo => self.bridge.dispatch(UiEngineCommand::Redo),
            DawAction::ExportWav => self.bridge.dispatch(UiEngineCommand::ExportWav {
                output_dir: state.export_dir.clone(),
                file_name: DEFAULT_EXPORT_FILE_NAME.to_string(),
            }),
            DawAction::SetThemeIndex(index) => {
                state.theme = if index == 1 {
                    ThemeKind::Light
                } else {
                    ThemeKind::Dark
                };
                return DirtyFlags::PAINT | DirtyFlags::LAYOUT;
            }
            DawAction::SelectTrack(idx) => self.bridge.dispatch(UiEngineCommand::SelectTrack(idx)),
            DawAction::ToggleTrackMute(idx) => {
                self.bridge.dispatch(UiEngineCommand::ToggleTrackMute {
                    track_index: idx,
                    actor: Actor::Human,
                })
            }
            DawAction::ToggleTrackSolo(idx) => {
                self.bridge.dispatch(UiEngineCommand::ToggleTrackSolo {
                    track_index: idx,
                    actor: Actor::Human,
                })
            }
            DawAction::SetSynthParam { key, value } => {
                self.bridge.dispatch(UiEngineCommand::SetSynthParam {
                    key,
                    value: f64::from(value),
                    actor: Actor::Human,
                })
            }
        };

        match result {
            Ok(snapshot) => {
                state.snapshot = snapshot;
            }
            Err(err) => {
                state.notice_message = Some(err.to_string());
            }
        }
        DirtyFlags::PAINT | DirtyFlags::LAYOUT
    }
}

pub struct DawAppState {
    pub snapshot: EngineSnapshot,
    pub theme: ThemeKind,
    pub export_dir: PathBuf,
    pub notice_message: Option<String>,
}

impl DawAppState {
    pub fn inspect_summary(&self) -> ControlInspectSummary {
        ControlInspectSummary::from_snapshot(&self.snapshot, self.theme)
    }
}

impl Application for DawApp {
    type State = DawAppState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        DawAppState {
            snapshot: self.bridge.snapshot(),
            theme: self.config.theme,
            export_dir: self.config.export_dir.clone(),
            notice_message: None,
        }
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if matches!(event, AppEvent::Click { .. })
            && let Some(action) = event.action::<DawAction>(ctx)
        {
            let dirty = self.apply_action(state, action);
            return EventOutcome::new(dirty);
        }

        match event {
            AppEvent::Tick { dt } => {
                let was_active = state.snapshot.transport == TransportState::Playing
                    || state.snapshot.meters.left_peak > 0.0
                    || state.snapshot.meters.right_peak > 0.0;
                state.snapshot = self.bridge.poll(dt);
                let is_active = state.snapshot.transport == TransportState::Playing
                    || state.snapshot.meters.left_peak > 0.0
                    || state.snapshot.meters.right_peak > 0.0;
                if was_active || is_active {
                    EventOutcome::new(DirtyFlags::PAINT)
                } else {
                    EventOutcome::new(DirtyFlags::NONE)
                }
            }
            AppEvent::Theme { kind } => {
                state.theme = kind;
                EventOutcome::new(DirtyFlags::PAINT)
            }
            AppEvent::Key {
                key,
                pressed: true,
                modifiers,
            } => {
                let primary_mod = modifiers.ctrl || modifiers.meta;
                match key {
                    AppKey::Space if !primary_mod => {
                        let dirty = self.apply_action(state, DawAction::TogglePlay);
                        EventOutcome::new(dirty)
                    }
                    AppKey::Character('z' | 'Z') if primary_mod && modifiers.shift => {
                        let dirty = self.apply_action(state, DawAction::Redo);
                        EventOutcome::new(dirty)
                    }
                    AppKey::Character('z' | 'Z') if primary_mod => {
                        let dirty = self.apply_action(state, DawAction::Undo);
                        EventOutcome::new(dirty)
                    }
                    AppKey::Character('y' | 'Y') if primary_mod => {
                        let dirty = self.apply_action(state, DawAction::Redo);
                        EventOutcome::new(dirty)
                    }
                    AppKey::Undo => {
                        let dirty = self.apply_action(state, DawAction::Undo);
                        EventOutcome::new(dirty)
                    }
                    AppKey::Redo => {
                        let dirty = self.apply_action(state, DawAction::Redo);
                        EventOutcome::new(dirty)
                    }
                    _ => EventOutcome::new(DirtyFlags::NONE),
                }
            }
            _ => EventOutcome::new(DirtyFlags::NONE),
        }
    }

    fn view(&mut self, state: &Self::State, view: &mut ViewBuilder<'_>) {
        build_daw_shell(state, view);
    }
}
