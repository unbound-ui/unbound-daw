use unbound_app::prelude::{
    AppContext, AppEvent, AppKey, Application, DirtyFlags, EventOutcome, LayoutQuery, ViewBuilder,
};
use unbound_app::{
    CapabilityError, CapabilityProvider, CapabilityRegistrar, CapabilityResult, InvocationContext,
};
use unbound_daw_core::audio_to_patch::AudioToPatchStage;
use unbound_ui::theme::ThemeKind;

use crate::app::{ActivePointerCapture, DawApp, DawAppState};
use crate::bridge::TransportState;
use crate::control::{DawControlCapabilityProvider, resolve_capability_expected_revision};
use crate::views::audio_widgets::AudioWidgetAction;
use crate::views::collab_proposal_review::ProposalReviewAction;
use crate::views::command_palette::CommandPaletteAction;
use crate::views::content_browser::ContentBrowserAction;
use crate::views::dsp_curves::DspCurvesAction;
use crate::views::freeze_panel::FreezePanelAction;
use crate::views::hardware_prefs::HardwarePrefsViewAction;
use crate::views::mastering_rack::MasteringRackAction;
use crate::views::mixer::MixerPanoramaAction;
use crate::views::perf_export_hud::PerfExportHudAction;
use crate::views::piano_roll::KEY_PIANO_ROLL_LAYER_CACHE_ID;
use crate::views::piano_roll_compose::PianoRollComposeAction;
use crate::views::piano_roll_expr::PianoRollExprAction;
use crate::views::piano_roll_lanes::PianoRollLanesAction;
use crate::views::project_archive::ProjectArchiveAction;
use crate::views::render_perf_inspector::RenderPerfInspectorAction;
use crate::views::sampler_matrix::SamplerMatrixAction;
use crate::views::shortcuts::NativeFocusEvent;
use crate::views::streaming_delivery::StreamingDeliveryAction;
use crate::views::studio_theme::StudioThemeAction;
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_transport::StudioTransportAction;
use crate::views::timeline::KEY_TIMELINE_LAYER_CACHE_ID;
use crate::views::timeline_elastic::TimelineElasticAction;
use crate::views::timeline_nav::TimelineNavAction;
use crate::views::track_header_pro::TrackHeaderProAction;
use crate::views::viewmodel::WorkspaceAction;
use crate::views::visualizers::VisualizerSuiteAction;
use crate::views::welcome_hub::WelcomeHubAction;
use crate::views::workspace_shell::{
    KEY_SPLITTER_BOTTOM, KEY_SPLITTER_LEFT, KEY_SPLITTER_RIGHT, SplitterId, ViewportSpec,
    WorkspaceShellAction,
};
use crate::views::{
    DawAction, KEY_SHELL_ROOT, WorkspaceShellContext, build_workspace_shell,
    resolve_text_input_field_kind,
};

impl Application for DawApp {
    type State = DawAppState;

    fn init(&mut self, ctx: &mut AppContext) -> Self::State {
        let _ = self.theme_host.sync_to_context(ctx);
        let synced_theme = ctx.theme();
        let _ = self.sync_effective_scale(ctx.effective_scale());
        self.sync_workspace_from_bridge();
        let state = DawAppState {
            snapshot: self.bridge.snapshot(),
            theme: synced_theme,
            export_dir: self.config.export_dir.clone(),
            notice_message: self.startup_notice.clone(),
        };
        self.sync_m5_projections(&state);
        state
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
            if let Some(action) = event.action::<WorkspaceShellAction>(ctx) {
                let dirty = self.apply_workspace_shell_action(state, action);
                return EventOutcome::new(dirty);
            }
            if let Some(action) = event.action::<CommandPaletteAction>(ctx) {
                let dirty = self.apply_command_palette_action(state, action);
                return EventOutcome::new(dirty);
            }
            if let Some(action) = event.action::<StudioTransportAction>(ctx) {
                let dirty = self.apply_studio_transport_action(state, action);
                return EventOutcome::new(dirty);
            }
            if let Some(action) = event.action::<StudioThemeAction>(ctx) {
                let dirty = self.apply_studio_theme_action(state, action, Some(ctx));
                return EventOutcome::new(dirty);
            }
            if let Some(action) = event.action::<WelcomeHubAction>(ctx) {
                let dirty = self.apply_welcome_hub_action(state, action);
                return EventOutcome::new(dirty);
            }
            if let Some(action) = event.action::<TimelineNavAction>(ctx) {
                let dirty = self.apply_timeline_nav_action(state, action);
                return EventOutcome::new(dirty);
            }
            if let Some(action) = event.action::<TrackHeaderProAction>(ctx) {
                let dirty = self.apply_track_header_pro_action(state, action);
                return EventOutcome::new(dirty);
            }
            if let Some(action) = event.action::<PianoRollComposeAction>(ctx) {
                let dirty = self.apply_piano_roll_compose_action(state, action);
                return EventOutcome::new(dirty);
            }
            if let Some(action) = event.action::<PianoRollLanesAction>(ctx) {
                let dirty = self.apply_piano_roll_lanes_action(state, action);
                return EventOutcome::new(dirty);
            }
            if let Some(action) = event.action::<MixerPanoramaAction>(ctx) {
                let dirty = self.apply_mixer_panorama_action(state, action);
                return EventOutcome::new(dirty);
            }
            if let Some(action) = event.action::<VisualizerSuiteAction>(ctx) {
                let dirty = self.apply_visualizer_suite_action(state, action);
                return EventOutcome::new(dirty);
            }
            if let Some(action) = event.action::<DspCurvesAction>(ctx) {
                let dirty = self.apply_dsp_curves_action(state, action);
                return EventOutcome::new(dirty);
            }
            if let Some(action) = event.action::<AudioWidgetAction>(ctx) {
                let dirty = self.apply_audio_widget_action(state, action);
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
            if let Some(action) = event.action::<RenderPerfInspectorAction>(ctx) {
                let dirty = self.apply_render_perf_inspector_action(state, action);
                return EventOutcome::new(dirty);
            }
            if let Some(dirty) = self.try_handle_m6_event(state, &event, ctx) {
                return EventOutcome::new(dirty);
            }
            if let Some(action) = event.action::<HardwarePrefsViewAction>(ctx) {
                let dirty = self.apply_hardware_prefs_action(state, action);
                return EventOutcome::new(dirty);
            }
            if let Some(action) = event.action::<ProjectArchiveAction>(ctx) {
                let dirty = self.apply_project_archive_action(state, action);
                return EventOutcome::new(dirty);
            }
            if let Some(action) = event.action::<StreamingDeliveryAction>(ctx) {
                let dirty = self.apply_streaming_delivery_action(state, action);
                return EventOutcome::new(dirty);
            }
            if let Some(action) = event.action::<ProposalReviewAction>(ctx) {
                let dirty = self.apply_collab_proposal_review_action(state, action);
                return EventOutcome::new(dirty);
            }
            if let Some(action) = event.action::<ContentBrowserAction>(ctx) {
                let dirty = self.apply_content_browser_action(state, action);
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
                if self.workspace.command_palette.mode
                    != crate::views::command_palette::CommandPaletteMode::Closed
                {
                    let _ = self
                        .workspace
                        .command_palette
                        .sync_focus_tracker(&mut self.workspace.text_input_focus);
                }
                let dirty = if outcome.changed {
                    DirtyFlags::PAINT
                } else {
                    DirtyFlags::NONE
                };
                EventOutcome::new(dirty)
            }
            AppEvent::PointerDown { target, pos, .. } => {
                let clicked_text_input = target.and_then(resolve_text_input_field_kind).is_some();
                let mut dirty = DirtyFlags::NONE;
                if self.workspace.text_input_focus.is_text_input_focused() && !clicked_text_input {
                    let outcome =
                        self.apply_native_focus_event(NativeFocusEvent::PointerDownOutside);
                    if outcome.changed {
                        dirty |= DirtyFlags::PAINT;
                    }
                }
                if let Some(node) = target {
                    let splitter = if node == KEY_SPLITTER_LEFT {
                        Some((SplitterId::LeftBrowser, pos.x))
                    } else if node == KEY_SPLITTER_RIGHT {
                        Some((SplitterId::RightInspector, pos.x))
                    } else if node == KEY_SPLITTER_BOTTOM {
                        Some((SplitterId::BottomDrawer, pos.y))
                    } else {
                        None
                    };
                    if let Some((sid, ptr_px)) = splitter {
                        self.pointer_capture = ActivePointerCapture::WorkspaceSplitter(sid);
                        dirty |= self.apply_workspace_shell_action(
                            state,
                            WorkspaceShellAction::BeginSplitterDrag {
                                splitter: sid,
                                pointer_px: ptr_px,
                            },
                        );
                    }
                }
                EventOutcome::new(dirty)
            }
            AppEvent::PointerMove { pos, .. } => {
                if let ActivePointerCapture::WorkspaceSplitter(sid) = self.pointer_capture {
                    let ptr_px = match sid {
                        SplitterId::BottomDrawer => pos.y,
                        SplitterId::LeftBrowser | SplitterId::RightInspector => pos.x,
                    };
                    let vp = ViewportSpec::new(
                        self.viewport.x.max(640.0),
                        self.viewport.y.max(480.0),
                        ctx.effective_scale(),
                    );
                    let dirty = self.apply_workspace_shell_action(
                        state,
                        WorkspaceShellAction::UpdateSplitterDrag {
                            pointer_px: ptr_px,
                            viewport: vp,
                        },
                    );
                    return EventOutcome::new(dirty);
                }
                EventOutcome::new(DirtyFlags::NONE)
            }
            AppEvent::PointerUp { .. } => {
                if matches!(
                    self.pointer_capture,
                    ActivePointerCapture::WorkspaceSplitter(_)
                ) {
                    self.pointer_capture = ActivePointerCapture::None;
                    let dirty = self
                        .apply_workspace_shell_action(state, WorkspaceShellAction::EndSplitterDrag);
                    return EventOutcome::new(dirty);
                }
                self.pointer_capture = ActivePointerCapture::None;
                EventOutcome::new(DirtyFlags::NONE)
            }
            AppEvent::WindowFocused(false) => {
                self.pointer_capture = ActivePointerCapture::None;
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
                let m5_dirty = self.pump_m5_animations(state, dt);
                let is_active = state.snapshot.transport == TransportState::Playing
                    || state.snapshot.meters.left_peak > 0.0
                    || state.snapshot.meters.right_peak > 0.0
                    || self.workspace.meter_hold.is_active()
                    || optimizer_stepped
                    || device_changed;
                let scale_changed = self.sync_effective_scale(ctx.effective_scale());
                let meters_active = state.snapshot.meters.left_peak > 0.0
                    || state.snapshot.meters.right_peak > 0.0
                    || self.workspace.meter_hold.is_active();
                let (_tick_dirty, layer_mask) = self.workspace.invalidation.evaluate_tick_layered(
                    state.snapshot.transport,
                    state.snapshot.playhead_tick,
                    meters_active,
                );
                if layer_mask.has_static() {
                    self.workspace.render_cache.invalidate_all();
                } else if layer_mask.has_dynamic() {
                    let dynamic_rect = unbound_ui::math::Rect::new(
                        0.0,
                        0.0,
                        self.viewport.x.max(640.0),
                        self.viewport.y.max(480.0),
                    );
                    self.workspace
                        .invalidation
                        .mark_dynamic_region(dynamic_rect);
                    self.workspace
                        .render_cache
                        .mark_dirty_region(KEY_TIMELINE_LAYER_CACHE_ID, dynamic_rect);
                    self.workspace
                        .render_cache
                        .mark_dirty_region(KEY_PIANO_ROLL_LAYER_CACHE_ID, dynamic_rect);
                }
                let mut dirty = m5_dirty;
                if device_changed || scale_changed {
                    dirty |= DirtyFlags::PAINT | DirtyFlags::LAYOUT;
                } else if was_active || is_active {
                    dirty |= DirtyFlags::PAINT;
                }
                EventOutcome::new(dirty)
            }
            AppEvent::Theme { kind } => {
                if kind == ThemeKind::HighContrast {
                    let _ = self
                        .theme_host
                        .set_theme_kind(ThemeKind::HighContrast, true);
                    let dirty = self.theme_host.sync_to_context(ctx);
                    state.theme = ctx.theme();
                    return EventOutcome::new(dirty | DirtyFlags::PAINT);
                }
                let target_id = match kind {
                    ThemeKind::Light => StudioThemeId::DaylightHighContrast,
                    ThemeKind::Dark | ThemeKind::HighContrast => StudioThemeId::MidnightStudio,
                };
                let dirty = self.apply_studio_theme_action(
                    state,
                    StudioThemeAction::SelectTheme(target_id),
                    Some(ctx),
                );
                EventOutcome::new(dirty)
            }
            AppEvent::Key {
                key: AppKey::Enter,
                pressed: true,
                ..
            } if self.workspace.text_input_focus.is_text_input_focused()
                && self.workspace.command_palette.mode
                    == crate::views::command_palette::CommandPaletteMode::Closed =>
            {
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
            } if self.workspace.text_input_focus.is_text_input_focused()
                && self.workspace.command_palette.mode
                    == crate::views::command_palette::CommandPaletteMode::Closed =>
            {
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
        ctx: &mut AppContext,
    ) -> DirtyFlags {
        let scale_changed = self.sync_effective_scale(ctx.effective_scale());
        if let Some(rect) = layout.widget_rect(KEY_SHELL_ROOT)
            && rect.size.x >= 320.0
            && rect.size.y >= 240.0
            && ((rect.size.x - self.viewport.x).abs() > 1.0
                || (rect.size.y - self.viewport.y).abs() > 1.0)
        {
            self.viewport = rect.size;
            self.workspace
                .invalidation
                .resize_canvas_bounds(unbound_ui::math::Rect::new(
                    0.0,
                    0.0,
                    rect.size.x,
                    rect.size.y,
                ));
            self.workspace.render_cache.invalidate_all();
            let vp = ViewportSpec::new(rect.size.x, rect.size.y, self.effective_scale);
            let _ = self.workspace.shell.auto_collapse_for_compact_viewport(vp);
            return DirtyFlags::PAINT | DirtyFlags::LAYOUT;
        }
        if scale_changed {
            return DirtyFlags::PAINT | DirtyFlags::LAYOUT;
        }
        DirtyFlags::NONE
    }

    fn view(&mut self, state: &Self::State, view: &mut ViewBuilder<'_>) {
        let frame_start = std::time::Instant::now();
        let project = self.bridge.active_project();
        let ctx = WorkspaceShellContext {
            app_state: state,
            project: &project,
            workspace: &self.workspace,
            viewport_width: self.viewport.x,
            viewport_height: self.viewport.y,
            effective_scale: self.effective_scale,
        };
        build_workspace_shell(&ctx, view);
        let elapsed_ms = frame_start.elapsed().as_secs_f32() * 1000.0;
        self.record_render_frame_metrics(elapsed_ms, self.last_frame_primitives);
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
        app_ctx: &mut AppContext,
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
        let _ = self.theme_host.sync_to_context(app_ctx);
        serde_json::to_value(summary).map_err(|err| CapabilityError::internal(err.to_string()))
    }
}
