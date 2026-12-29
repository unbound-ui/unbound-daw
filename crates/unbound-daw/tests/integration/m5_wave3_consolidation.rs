use serde_json::json;
use unbound_app::prelude::{AppEvent, AppKey, AppRuntime, DirtyFlags, Modifiers, PointerButton};
use unbound_daw::app::{ActivePointerCapture, DawApp, ProjectViewAdapter};
use unbound_daw::bridge::{TransportState, UiEngineCommand};
use unbound_daw::config::LaunchConfig;
use unbound_daw::views::command_palette::{CommandPaletteMode, KEY_PALETTE_SEARCH_INPUT};
use unbound_daw::views::mixer::MixerLayoutMode;
use unbound_daw::views::shortcuts::TextInputFieldKind;
use unbound_daw::views::studio_theme::StudioThemeAction;
use unbound_daw::views::studio_theme::preset::StudioThemeId;
use unbound_daw::views::workspace_shell::{
    KEY_BROWSER_FILTER_INPUT, KEY_SPLITTER_LEFT, SplitterId, ViewportSpec, WorkspaceLayoutPreset,
};
use unbound_daw::views::{ActiveWorkspacePane, resolve_text_input_field_kind};
use unbound_daw_core::bus::Actor;
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

#[test]
fn m5_wave3_risk1_theme_ssot_and_zero_relayout_color_patch() {
    let app = DawApp::new(LaunchConfig::default()).expect("init daw app");
    let mut runtime = AppRuntime::new(app, Vec2::new(1440.0, 900.0));
    runtime.enable_debug_sanitizers(true);
    let _ = runtime.frame(0.0);

    assert!(runtime.context().resolved_theme().is_some());
    assert!(
        runtime
            .application()
            .workspace()
            .studio_theme
            .preference_path()
            .is_none()
    );

    let dirty = {
        let (app, state) = runtime.application_and_state_mut();
        app.apply_studio_theme_action(
            state,
            StudioThemeAction::SelectTheme(StudioThemeId::WarmAnalog),
            None,
        )
    };
    assert!(dirty.contains(DirtyFlags::THEME_LUT));
    assert!(dirty.contains(DirtyFlags::PAINT));
    assert!(!dirty.contains(DirtyFlags::LAYOUT));
    assert_eq!(
        runtime.application().workspace().studio_theme.active_id(),
        StudioThemeId::WarmAnalog
    );
    assert_eq!(runtime.state().theme, ThemeKind::Dark);

    let light_dirty = {
        let (app, state) = runtime.application_and_state_mut();
        app.apply_studio_theme_action(
            state,
            StudioThemeAction::SelectTheme(StudioThemeId::DaylightHighContrast),
            None,
        )
    };
    assert!(light_dirty.contains(DirtyFlags::PAINT));
    assert_eq!(runtime.state().theme, ThemeKind::Light);
    let report = runtime.frame(1.0 / 60.0);
    assert!(report.primitives > 0);
}

#[test]
fn m5_wave3_risk2_shortcuts_s_conflict_and_five_level_interception() {
    let app = DawApp::new(LaunchConfig::default()).expect("init daw app");
    let mut runtime = AppRuntime::new(app, Vec2::new(1440.0, 900.0));
    let _ = runtime.frame(0.0);

    let initial_snap = runtime.application().workspace().timeline.snap_enabled;
    let _ = runtime.dispatch(AppEvent::Key {
        key: AppKey::Character('g'),
        pressed: true,
        modifiers: Modifiers::default(),
    });
    assert_eq!(
        runtime.application().workspace().timeline.snap_enabled,
        !initial_snap
    );

    {
        let (app, _) = runtime.application_and_state_mut();
        app.workspace_mut().active_pane = ActiveWorkspacePane::Timeline;
    }
    let snap_before_s = runtime.application().workspace().timeline.snap_enabled;
    let _ = runtime.dispatch(AppEvent::Key {
        key: AppKey::Character('s'),
        pressed: true,
        modifiers: Modifiers::default(),
    });
    assert_eq!(
        runtime.application().workspace().timeline.snap_enabled,
        snap_before_s
    );

    let _ = runtime.dispatch(AppEvent::Key {
        key: AppKey::Character('k'),
        pressed: true,
        modifiers: Modifiers {
            ctrl: true,
            ..Modifiers::default()
        },
    });
    assert_eq!(
        runtime.application().workspace().command_palette.mode,
        CommandPaletteMode::CommandSearch
    );

    let _ = runtime.dispatch(AppEvent::Key {
        key: AppKey::Space,
        pressed: true,
        modifiers: Modifiers::default(),
    });
    assert_eq!(runtime.state().snapshot.transport, TransportState::Stopped);

    let _ = runtime.dispatch(AppEvent::Key {
        key: AppKey::Escape,
        pressed: true,
        modifiers: Modifiers::default(),
    });
    assert_eq!(
        runtime.application().workspace().command_palette.mode,
        CommandPaletteMode::Closed
    );

    let _ = runtime.dispatch(AppEvent::Key {
        key: AppKey::F(1),
        pressed: true,
        modifiers: Modifiers::default(),
    });
    assert_eq!(
        runtime.application().workspace().command_palette.mode,
        CommandPaletteMode::ShortcutCheatsheet
    );

    let _ = runtime.dispatch(AppEvent::Key {
        key: AppKey::Escape,
        pressed: true,
        modifiers: Modifiers::default(),
    });
    assert_eq!(
        runtime.application().workspace().command_palette.mode,
        CommandPaletteMode::Closed
    );
}

#[test]
fn m5_wave3_risk3_focus_resolution_pointer_capture_and_tick_pump() {
    assert_eq!(
        resolve_text_input_field_kind(KEY_PALETTE_SEARCH_INPUT),
        Some(TextInputFieldKind::SearchFilter)
    );
    assert_eq!(
        resolve_text_input_field_kind(KEY_BROWSER_FILTER_INPUT),
        Some(TextInputFieldKind::SearchFilter)
    );

    let app = DawApp::new(LaunchConfig::default()).expect("init daw app");
    let mut runtime = AppRuntime::new(app, Vec2::new(1440.0, 900.0));
    let _ = runtime.frame(0.0);

    let _ = runtime.dispatch(AppEvent::PointerDown {
        pos: Vec2::new(260.0, 300.0),
        target: Some(KEY_SPLITTER_LEFT),
        button: PointerButton::Left,
        click_count: 1,
    });
    assert_eq!(
        runtime.application().pointer_capture(),
        ActivePointerCapture::WorkspaceSplitter(SplitterId::LeftBrowser)
    );

    let _ = runtime.dispatch(AppEvent::PointerMove {
        pos: Vec2::new(300.0, 300.0),
        hovered: Some(KEY_SPLITTER_LEFT),
    });
    let _ = runtime.dispatch(AppEvent::PointerUp {
        pos: Vec2::new(300.0, 300.0),
        target: Some(KEY_SPLITTER_LEFT),
        button: PointerButton::Left,
    });
    assert_eq!(
        runtime.application().pointer_capture(),
        ActivePointerCapture::None
    );

    for _ in 0..5 {
        let _ = runtime.dispatch(AppEvent::Tick { dt: 1.0 / 60.0 });
        let report = runtime.frame(1.0 / 60.0);
        assert!(report.primitives > 0);
    }
}

#[test]
fn m5_wave3_risk4_project_view_adapter_bridge_and_control_actions() {
    let app = DawApp::new(LaunchConfig::default()).expect("init daw app");
    let mut runtime = AppRuntime::new(app, Vec2::new(1440.0, 900.0));
    let _ = runtime.frame(0.0);

    let (app, state) = runtime.application_and_state_mut();
    let project = app.active_project();
    assert!(!project.tracks.is_empty());
    for (idx, (&tid, _)) in project.tracks.iter().enumerate() {
        assert_eq!(
            ProjectViewAdapter::track_id_to_index(&project, tid),
            Some(idx)
        );
        assert_eq!(
            ProjectViewAdapter::track_index_to_id(&project, idx),
            Some(tid)
        );
    }

    app.execute_control(
        state,
        "daw.workspace.preset",
        &json!({ "preset": "mixing" }),
    )
    .expect("set workspace preset");
    assert_eq!(
        app.workspace().shell.active_preset,
        WorkspaceLayoutPreset::FocusedMixing
    );

    app.execute_control(state, "daw.mixer.mode", &json!({ "mode": "panorama" }))
        .expect("set mixer mode");
    assert_eq!(
        app.workspace().mixer_panorama.mode,
        MixerLayoutMode::Panorama
    );

    app.execute_control(state, "daw.palette.open", &json!({ "mode": "palette" }))
        .expect("open command palette");
    assert_eq!(
        app.workspace().command_palette.mode,
        CommandPaletteMode::CommandSearch
    );
    app.execute_control(state, "daw.palette.open", &json!({ "mode": "close" }))
        .expect("close command palette");
    assert_eq!(
        app.workspace().command_palette.mode,
        CommandPaletteMode::Closed
    );

    app.execute_control(state, "daw.welcome.open", &json!({ "open": true }))
        .expect("open welcome hub");
    assert!(app.workspace().welcome_hub_visible);
    app.execute_control(state, "daw.welcome.open", &json!({ "open": false }))
        .expect("close welcome hub");
    assert!(!app.workspace().welcome_hub_visible);

    app.execute_control(state, "daw.visualizer.reset", &json!({}))
        .expect("reset visualizer");

    app.dispatch_bridge(
        state,
        UiEngineCommand::SetTrackPan {
            track_index: 0,
            pan: 0.25,
            actor: Actor::Human,
        },
    )
    .expect("set track pan");
}

#[test]
fn m5_wave3_risk5_three_viewports_dual_theme_and_compact_auto_collapse() {
    let viewports = [(1440.0, 900.0), (1280.0, 800.0), (1024.0, 720.0)];
    for (w, h) in viewports {
        for theme in [ThemeKind::Dark, ThemeKind::Light] {
            let cfg = LaunchConfig {
                theme,
                window_width: w as u32,
                window_height: h as u32,
                ..LaunchConfig::default()
            };
            let app = DawApp::new(cfg).expect("init daw app");
            let mut runtime = AppRuntime::new(app, Vec2::new(w, h));
            runtime.set_theme(theme);
            runtime.enable_debug_sanitizers(true);
            let report = runtime.frame(0.0);
            assert!(
                report.primitives > 0,
                "viewport {w}x{h} theme {theme:?} must render primitives"
            );
            if w <= 1024.0 {
                let geom = runtime
                    .application()
                    .workspace()
                    .shell
                    .compute_pane_geometry(ViewportSpec::new(w, h, 1.5));
                assert!(geom.center_main.width() >= 300.0);
                assert!(geom.center_main.height() >= 120.0);
            }
        }
    }
}
