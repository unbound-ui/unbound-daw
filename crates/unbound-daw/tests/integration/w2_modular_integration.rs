use unbound_app::AppRuntime;
use unbound_daw::app::DawApp;
use unbound_daw::bridge::{ShellEngineBridge, UiEngineBridge, UiEngineCommand};
use unbound_daw::config::LaunchConfig;
use unbound_daw::views::modular_macro_browser_ui::{
    ModularMacroBrowserAction, ModularMacroBrowserView,
};
use unbound_daw::views::modular_patchbay_canvas_ui::{
    ModularPatchbayIntent, build_modular_patchbay_commands_with_stats,
};
use unbound_daw::views::modular_studio_view::{MODULAR_STUDIO_COMBINED_BUDGET, ModularStudioState};
use unbound_daw::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};
use unbound_daw::views::viewmodel::WorkspaceAction;
use unbound_ui::math::{Rect, Vec2};

#[test]
fn w2_modular_bridge_commit_undo_redo_and_rt_macro_telemetry() {
    let mut bridge = ShellEngineBridge::new().expect("create shell engine bridge");
    let studio = ModularStudioState::new(DawThemeId::Dark);
    let patch = studio.build_core_patch();

    let snap = bridge
        .modular_commit_patch("集成测试写入补丁", Some(patch.clone()))
        .expect("commit modular patch");
    assert!(snap.can_undo);

    let loaded = bridge
        .modular_patch_load()
        .expect("load modular patch")
        .expect("patch should be present");
    assert_eq!(loaded.modules.len(), patch.modules.len());

    let health = bridge.modular_health_check();
    assert!(health.present);
    assert!(health.checksum_valid);
    assert!(health.plan_valid);
    assert!(health.diagnostic.is_none());

    let telemetry = bridge
        .modular_set_macro_rt(0, 0.81)
        .expect("rt macro update");
    assert!(telemetry.active);
    assert!((telemetry.macro_values[0] - 0.81).abs() < 1e-4);

    let _ = bridge.dispatch(UiEngineCommand::Undo).expect("undo");
    assert!(
        bridge
            .modular_patch_load()
            .expect("load after undo")
            .is_none()
    );

    let _ = bridge.dispatch(UiEngineCommand::Redo).expect("redo");
    assert!(
        bridge
            .modular_patch_load()
            .expect("load after redo")
            .is_some()
    );
}

#[test]
fn w2_modular_workspace_shell_routing_and_joint_budget() {
    let app = DawApp::new(LaunchConfig::default()).expect("create daw app");
    let mut runtime = AppRuntime::new(app, Vec2::new(1680.0, 960.0));
    let _ = runtime.frame(0.0);

    {
        let (app, state) = runtime.application_and_state_mut();
        let _ = app.apply_workspace_action(state, WorkspaceAction::SelectModularStudioTab);
        assert!(app.workspace().layout.modular_studio_drawer_active);

        let _ = app.apply_workspace_action(
            state,
            WorkspaceAction::ModularPatchbayIntent(ModularPatchbayIntent::SelectModule(1)),
        );
        let _ = app.apply_workspace_action(
            state,
            WorkspaceAction::ModularMacroBrowserAction(ModularMacroBrowserAction::SetMacroValue {
                slot_index: 0,
                value_norm: 0.68,
            }),
        );
        let _ = app.apply_workspace_action(state, WorkspaceAction::ModularCommitPatch);
    }

    let _ = runtime.frame(0.016);

    for theme_id in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        let studio = ModularStudioState::new(theme_id);
        let (_, pb_stats) = build_modular_patchbay_commands_with_stats(
            &studio.patchbay,
            Vec2::new(970.0, 860.0),
            theme_id,
        );
        let mut browser_cmds = Vec::new();
        let br_stats = ModularMacroBrowserView::render_with_stats(
            &mut browser_cmds,
            Rect::new(0.0, 0.0, 702.0, 860.0),
            StudioThemeTokens::for_theme(theme_id),
            &studio.macro_browser,
        );
        let total = pb_stats.total_primitives + br_stats.total_primitives;
        assert!(total <= MODULAR_STUDIO_COMBINED_BUDGET);
        assert!(total <= 2400);
    }
}
