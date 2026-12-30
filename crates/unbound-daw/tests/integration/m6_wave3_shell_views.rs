use unbound_app::prelude::AppRuntime;
use unbound_daw::app::DawApp;
use unbound_daw::config::LaunchConfig;
use unbound_daw::views::groove_pool::{AudioSlicingAction, GroovePoolAction, M6DrawerTab};
use unbound_daw::views::midi_fx_rack::MidiFxRackAction;
use unbound_daw::views::session_view::WorkspaceViewMode;
use unbound_daw::views::shortcuts::{
    ShortcutCommand, ShortcutContext, ShortcutKey, ShortcutModifiers, resolve_global_shortcut,
};
use unbound_ui::math::Vec2;

#[test]
fn m6_wave3_tab_shortcut_and_text_input_suppression() {
    let normal = resolve_global_shortcut(
        ShortcutKey::Tab,
        ShortcutModifiers::default(),
        ShortcutContext::default(),
    );
    assert_eq!(normal, Some(ShortcutCommand::ToggleWorkspaceViewMode));

    let focused_ctx = ShortcutContext {
        text_input_focused: true,
        ..ShortcutContext::default()
    };
    let suppressed =
        resolve_global_shortcut(ShortcutKey::Tab, ShortcutModifiers::default(), focused_ctx);
    assert_eq!(suppressed, None);
}

#[test]
fn m6_wave3_shell_docking_drawer_tabs_and_actions_render_cleanly() {
    let app = DawApp::new(LaunchConfig::default()).expect("daw app");
    let mut runtime = AppRuntime::new(app, Vec2::new(1600.0, 900.0));
    runtime.enable_debug_sanitizers(true);

    let r0 = runtime.frame(0.0);
    assert!(r0.primitives > 0);

    {
        let (app, state) = runtime.application_and_state_mut();
        assert_eq!(app.workspace().m6.view_mode, WorkspaceViewMode::Arrangement);
        let _ = app.toggle_workspace_view_mode(state);
        assert_eq!(app.workspace().m6.view_mode, WorkspaceViewMode::Session);
    }
    runtime.invalidate();
    let r_session = runtime.frame(0.016);
    assert!(r_session.primitives > 0);

    {
        let (app, state) = runtime.application_and_state_mut();
        let _ = app.toggle_workspace_view_mode(state);
        assert_eq!(app.workspace().m6.view_mode, WorkspaceViewMode::Arrangement);
    }

    for tab in M6DrawerTab::ALL {
        {
            let (app, state) = runtime.application_and_state_mut();
            let _ = app.select_m6_drawer_tab(state, tab);
            assert_eq!(app.workspace().layout.m6_drawer_tab, Some(tab));
        }
        runtime.invalidate();
        let r_tab = runtime.frame(0.016);
        assert!(r_tab.primitives > 0);
    }

    {
        let (app, state) = runtime.application_and_state_mut();
        let _ = app.apply_groove_pool_action(state, GroovePoolAction::StepTimingAmount(0.1));
        let _ = app.apply_audio_slicing_action(state, AudioSlicingAction::StepSensitivity(0.1));
        let _ = app.apply_midi_fx_rack_action(state, MidiFxRackAction::PrintToMidiClip);
    }
    runtime.invalidate();
    let r_final = runtime.frame(0.016);
    assert!(r_final.primitives > 0);
}
