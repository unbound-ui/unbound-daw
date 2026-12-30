use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_daw::views::macro_mod_ui::{
    MacroModAction, MacroModViewportMetrics, MacroModWorkspaceState, TRACK_MACRO_SLOT_COUNT,
    UI_COPY_CATALOG, apply_macro_mod_action, build_macro_mod_workspace,
};
use unbound_daw::views::studio_theme::preset::StudioThemeId;
use unbound_ui::math::Vec2;

struct MacroModIntegrationApp {
    state: MacroModWorkspaceState,
    metrics: MacroModViewportMetrics,
}

impl Application for MacroModIntegrationApp {
    type State = MacroModWorkspaceState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<MacroModAction>(ctx) {
            let _ = state.apply_action(action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_macro_mod_workspace(state, self.metrics, builder);
    }
}

#[test]
fn macro_mod_ui_renders_offscreen_across_three_themes_and_hidpi_viewports() {
    let viewports = [(1280.0_f32, 800.0_f32, 1.5_f32), (1024.0, 720.0, 1.5)];

    for theme_id in StudioThemeId::ALL {
        for (w, h, scale) in viewports {
            let mut state = MacroModWorkspaceState::new(theme_id).expect("init macro mod state");
            state
                .apply_action(MacroModAction::ToggleMappingMode(0))
                .expect("enable mapping mode");
            state
                .apply_action(MacroModAction::AdvancePulsePhase(0.35))
                .expect("advance pulse");

            let metrics = MacroModViewportMetrics::from_viewport(w, h, scale);
            let app = MacroModIntegrationApp {
                state: state.clone(),
                metrics,
            };
            let mut runtime = AppRuntime::new(app, Vec2::new(w, h));

            let changed = apply_macro_mod_action(
                &mut state,
                &mut runtime,
                MacroModAction::SetMacroValueNorm {
                    slot_index: 0,
                    value_norm: 0.82,
                },
            )
            .expect("update macro knob with invalidate");
            assert!(changed);

            let drawer_toggled =
                apply_macro_mod_action(&mut state, &mut runtime, MacroModAction::ToggleModDrawer)
                    .expect("toggle mod drawer");
            assert!(drawer_toggled);
            assert!(!state.drawer_open);

            let drawer_reopened =
                apply_macro_mod_action(&mut state, &mut runtime, MacroModAction::ToggleModDrawer)
                    .expect("reopen mod drawer");
            assert!(drawer_reopened);
            assert!(state.drawer_open);
        }
    }
}

#[test]
fn macro_mod_ui_end_to_end_mapping_inverted_clamp_and_mod_route_overlay() {
    let mut state =
        MacroModWorkspaceState::new(StudioThemeId::MidnightStudio).expect("init workspace");
    assert_eq!(state.macros.len(), TRACK_MACRO_SLOT_COUNT);

    let metrics = MacroModViewportMetrics::from_viewport(1280.0, 800.0, 1.5);
    let app = MacroModIntegrationApp {
        state: state.clone(),
        metrics,
    };
    let mut runtime = AppRuntime::new(app, Vec2::new(1280.0, 800.0));

    apply_macro_mod_action(
        &mut state,
        &mut runtime,
        MacroModAction::ToggleMappingMode(2),
    )
    .expect("enter mapping mode on macro 3");
    assert_eq!(state.active_mapping_macro, Some(2));
    assert!(
        state
            .targets
            .iter()
            .all(|t| t.overlay.mapping_target_highlight)
    );

    let target_widget_id = state.targets[1].widget_id;
    apply_macro_mod_action(
        &mut state,
        &mut runtime,
        MacroModAction::ClickTargetKnob(target_widget_id),
    )
    .expect("click highlighted knob to bind");
    let binding_id = state.macros[2].bindings[0].binding_id;

    apply_macro_mod_action(
        &mut state,
        &mut runtime,
        MacroModAction::AdjustBindingRange {
            slot_index: 2,
            binding_id,
            range_start_norm: 0.9,
            range_end_norm: 0.15,
        },
    )
    .expect("configure inverted range clamp");

    apply_macro_mod_action(
        &mut state,
        &mut runtime,
        MacroModAction::SetMacroValueNorm {
            slot_index: 2,
            value_norm: 1.0,
        },
    )
    .expect("sweep macro to 100%");

    let target = state
        .targets
        .iter()
        .find(|t| t.widget_id == target_widget_id)
        .expect("target exists");
    assert!(target.overlay.active);
    assert!(target.overlay.macro_bound);
    assert!(target.overlay.inverted_range);
    assert!((target.overlay.live_norm - 0.15).abs() < 1e-6);

    apply_macro_mod_action(
        &mut state,
        &mut runtime,
        MacroModAction::AddModRoute {
            source_id: 1,
            target_widget_id,
        },
    )
    .expect("add mod route");
    let route_id = state.routes.last().expect("route added").route_id;
    apply_macro_mod_action(
        &mut state,
        &mut runtime,
        MacroModAction::CycleRouteViaSource(route_id),
    )
    .expect("select via source");
    apply_macro_mod_action(
        &mut state,
        &mut runtime,
        MacroModAction::NudgeRouteDepth {
            route_id,
            delta: 0.25,
        },
    )
    .expect("nudge depth");

    let updated_target = state
        .targets
        .iter()
        .find(|t| t.widget_id == target_widget_id)
        .expect("target exists");
    assert!(updated_target.overlay.live_norm > 0.15);

    apply_macro_mod_action(&mut state, &mut runtime, MacroModAction::ExitMappingMode)
        .expect("exit mapping mode");
    assert!(
        state
            .targets
            .iter()
            .all(|t| !t.overlay.mapping_target_highlight)
    );
    assert!(!UI_COPY_CATALOG.is_empty());
}
