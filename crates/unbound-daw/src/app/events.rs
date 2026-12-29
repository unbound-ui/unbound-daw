use unbound_app::prelude::{
    AppContext, AppEvent, AppKey, Application, DirtyFlags, EventOutcome, LayoutQuery, ViewBuilder,
};
use unbound_app::{
    CapabilityError, CapabilityProvider, CapabilityRegistrar, CapabilityResult, InvocationContext,
};
use unbound_daw_core::audio_to_patch::AudioToPatchStage;

use crate::app::{DawApp, DawAppState};
use crate::bridge::TransportState;
use crate::control::{DawControlCapabilityProvider, resolve_capability_expected_revision};
use crate::views::freeze_panel::FreezePanelAction;
use crate::views::mastering_rack::MasteringRackAction;
use crate::views::perf_export_hud::PerfExportHudAction;
use crate::views::piano_roll_expr::PianoRollExprAction;
use crate::views::sampler_matrix::SamplerMatrixAction;
use crate::views::shortcuts::NativeFocusEvent;
use crate::views::timeline_elastic::TimelineElasticAction;
use crate::views::viewmodel::WorkspaceAction;
use crate::views::{
    DawAction, KEY_SHELL_ROOT, WorkspaceShellContext, build_workspace_shell,
    resolve_text_input_field_kind,
};

impl Application for DawApp {
    type State = DawAppState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.sync_workspace_from_bridge();
        DawAppState {
            snapshot: self.bridge.snapshot(),
            theme: self.config.theme,
            export_dir: self.config.export_dir.clone(),
            notice_message: self.startup_notice.clone(),
        }
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let AppEvent::Click { node, .. } = event {
            if resolve_text_input_field_kind(node).is_some() {
                let outcome =
                    self.apply_native_focus_event(NativeFocusEvent::Focus { widget_key: node });
                let dirty = if outcome.changed {
                    DirtyFlags::PAINT
                } else {
                    DirtyFlags::NONE
                };
                return EventOutcome::new(dirty);
            }
            if let Some(action) = event.action::<DawAction>(ctx) {
                let dirty = self.apply_action(state, action);
                return EventOutcome::new(dirty);
            }
            if let Some(action) = event.action::<WorkspaceAction>(ctx) {
                let dirty = self.apply_workspace_action(state, action);
                return EventOutcome::new(dirty);
            }
            if let Some(action) = event.action::<FreezePanelAction>(ctx) {
                let dirty = self.apply_freeze_panel_action(state, action);
                return EventOutcome::new(dirty);
            }
            if let Some(action) = event.action::<PianoRollExprAction>(ctx) {
                let dirty = self.apply_piano_roll_expr_action(state, action);
                return EventOutcome::new(dirty);
            }
            if let Some(action) = event.action::<TimelineElasticAction>(ctx) {
                let dirty = self.apply_timeline_elastic_action(state, action);
                return EventOutcome::new(dirty);
            }
            if let Some(action) = event.action::<SamplerMatrixAction>(ctx) {
                let dirty = self.apply_sampler_matrix_action(state, action);
                return EventOutcome::new(dirty);
            }
            if let Some(action) = event.action::<MasteringRackAction>(ctx) {
                let dirty = self.apply_mastering_rack_action(state, action);
                return EventOutcome::new(dirty);
            }
            if let Some(action) = event.action::<PerfExportHudAction>(ctx) {
                let dirty = self.apply_perf_export_hud_action(state, action);
                return EventOutcome::new(dirty);
            }
            if let Some(dirty) = self.handle_tempo_track_click(state, node) {
                return EventOutcome::new(dirty);
            }
        }

        match event {
            AppEvent::FocusChanged(fc) => {
                let outcome = match fc.to {
                    Some(to) if resolve_text_input_field_kind(to.raw()).is_some() => self
                        .apply_native_focus_event(NativeFocusEvent::Focus {
                            widget_key: to.raw(),
                        }),
                    _ => match fc.from {
                        Some(from) => self.apply_native_focus_event(NativeFocusEvent::Blur {
                            widget_key: from.raw(),
                        }),
                        None => self.apply_native_focus_event(NativeFocusEvent::PointerDownOutside),
                    },
                };
                let dirty = if outcome.changed {
                    DirtyFlags::PAINT
                } else {
                    DirtyFlags::NONE
                };
                EventOutcome::new(dirty)
            }
            AppEvent::PointerDown { target, .. } => {
                let clicked_text_input = target.and_then(resolve_text_input_field_kind).is_some();
                if self.workspace.text_input_focus.is_text_input_focused() && !clicked_text_input {
                    let outcome =
                        self.apply_native_focus_event(NativeFocusEvent::PointerDownOutside);
                    if outcome.changed {
                        return EventOutcome::new(DirtyFlags::PAINT);
                    }
                }
                EventOutcome::new(DirtyFlags::NONE)
            }
            AppEvent::WindowFocused(false) => {
                if self.workspace.text_input_focus.is_text_input_focused() {
                    let outcome =
                        self.apply_native_focus_event(NativeFocusEvent::PointerDownOutside);
                    if outcome.changed {
                        return EventOutcome::new(DirtyFlags::PAINT);
                    }
                }
                EventOutcome::new(DirtyFlags::NONE)
            }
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
                if self.workspace.layout.perf_export_drawer_active
                    || state.snapshot.transport == TransportState::Playing
                {
                    self.bridge
                        .m4_sample_telemetry(&mut self.workspace.perf_export_hud);
                }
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
                key: AppKey::Enter,
                pressed: true,
                ..
            } if self.workspace.text_input_focus.is_text_input_focused() => {
                if let Some(widget_key) = self.workspace.text_input_focus.active_input_key() {
                    let _ = self.apply_native_focus_event(NativeFocusEvent::Commit { widget_key });
                    return EventOutcome::new(DirtyFlags::PAINT);
                }
                EventOutcome::new(DirtyFlags::NONE)
            }
            AppEvent::Key {
                key: AppKey::Escape,
                pressed: true,
                ..
            } if self.workspace.text_input_focus.is_text_input_focused() => {
                if let Some(widget_key) = self.workspace.text_input_focus.active_input_key() {
                    let _ = self.apply_native_focus_event(NativeFocusEvent::Cancel { widget_key });
                    return EventOutcome::new(DirtyFlags::PAINT);
                }
                EventOutcome::new(DirtyFlags::NONE)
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

    fn register_capabilities(&self, registrar: &mut CapabilityRegistrar) {
        for spec in DawControlCapabilityProvider.specs() {
            registrar.register_spec(spec);
        }
    }

    fn on_capability(
        &mut self,
        state: &mut Self::State,
        method: &str,
        params: serde_json::Value,
        ctx: &InvocationContext,
        _app_ctx: &mut AppContext,
    ) -> CapabilityResult {
        if let Some(expected) = resolve_capability_expected_revision(&params, ctx)? {
            let actual = state.snapshot.project_revision;
            if actual != expected {
                return Err(CapabilityError::revision_conflict(
                    format!("工程修订号冲突：期望 {expected}，当前 {actual}"),
                    Some(expected),
                    Some(actual),
                ));
            }
        }
        if method == "daw.inspect" {
            let summary = self.inspect_summary(state);
            return serde_json::to_value(summary)
                .map_err(|err| CapabilityError::internal(err.to_string()));
        }
        let summary = self
            .execute_control(state, method, &params)
            .map_err(|err| CapabilityError::invalid_input(err.to_string()))?;
        serde_json::to_value(summary).map_err(|err| CapabilityError::internal(err.to_string()))
    }
}
