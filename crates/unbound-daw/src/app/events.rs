use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, LayoutQuery, ViewBuilder,
};
use unbound_daw_core::audio_to_patch::AudioToPatchStage;

use crate::app::{DawApp, DawAppState};
use crate::bridge::TransportState;
use crate::views::viewmodel::WorkspaceAction;
use crate::views::{DawAction, KEY_SHELL_ROOT, WorkspaceShellContext, build_workspace_shell};

impl Application for DawApp {
    type State = DawAppState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.sync_workspace_from_bridge();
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
        if matches!(event, AppEvent::Click { .. }) {
            if let Some(action) = event.action::<DawAction>(ctx) {
                let dirty = self.apply_action(state, action);
                return EventOutcome::new(dirty);
            }
            if let Some(action) = event.action::<WorkspaceAction>(ctx) {
                let dirty = self.apply_workspace_action(state, action);
                return EventOutcome::new(dirty);
            }
        }

        match event {
            AppEvent::Tick { dt } => {
                let was_active = state.snapshot.transport == TransportState::Playing
                    || state.snapshot.meters.left_peak > 0.0
                    || state.snapshot.meters.right_peak > 0.0
                    || self.workspace.meter_hold.is_active();
                let mut optimizer_stepped = false;
                if self.workspace.audio_to_patch.as_ref().is_some_and(|s| {
                    matches!(
                        s.stage,
                        AudioToPatchStage::AnalyzingReference | AudioToPatchStage::Optimizing
                    )
                }) && let Ok(Some(next_snap)) = self.bridge.audio_to_patch_step(2)
                {
                    self.workspace.audio_to_patch = Some(next_snap);
                    optimizer_stepped = true;
                }
                state.snapshot = self.bridge.poll(dt);
                let device_changed = self.poll_runtime_devices();
                self.workspace.telemetry = self.bridge.workspace_telemetry();
                self.workspace.meter_hold.update(
                    state.snapshot.meters.left_peak,
                    state.snapshot.meters.right_peak,
                    dt,
                );
                let is_active = state.snapshot.transport == TransportState::Playing
                    || state.snapshot.meters.left_peak > 0.0
                    || state.snapshot.meters.right_peak > 0.0
                    || self.workspace.meter_hold.is_active()
                    || optimizer_stepped
                    || device_changed;
                if device_changed {
                    EventOutcome::new(DirtyFlags::PAINT | DirtyFlags::LAYOUT)
                } else if was_active || is_active {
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
                let dirty = self.handle_key_shortcut(state, key, modifiers);
                EventOutcome::new(dirty)
            }
            _ => EventOutcome::new(DirtyFlags::NONE),
        }
    }

    fn on_after_layout(
        &mut self,
        _state: &mut Self::State,
        layout: &LayoutQuery<'_>,
        _ctx: &mut AppContext,
    ) -> DirtyFlags {
        if let Some(rect) = layout.widget_rect(KEY_SHELL_ROOT)
            && rect.size.x >= 320.0
            && rect.size.y >= 240.0
            && ((rect.size.x - self.viewport.x).abs() > 1.0
                || (rect.size.y - self.viewport.y).abs() > 1.0)
        {
            self.viewport = rect.size;
            return DirtyFlags::PAINT | DirtyFlags::LAYOUT;
        }
        DirtyFlags::NONE
    }

    fn view(&mut self, state: &Self::State, view: &mut ViewBuilder<'_>) {
        let project = self.bridge.active_project();
        let ctx = WorkspaceShellContext {
            app_state: state,
            project: &project,
            workspace: &self.workspace,
            viewport_width: self.viewport.x,
            viewport_height: self.viewport.y,
        };
        build_workspace_shell(&ctx, view);
    }
}
