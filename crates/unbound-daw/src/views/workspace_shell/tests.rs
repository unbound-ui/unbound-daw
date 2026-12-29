use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

use crate::views::workspace_shell::copy::UI_COPY_CATALOG;
use crate::views::workspace_shell::inspector_pane::build_meter_summary_commands;
use crate::views::workspace_shell::persistence::{
    LayoutLoadDiagnostic, WORKSPACE_LAYOUT_SCHEMA_VERSION_V1, decode_layout_with_fallback,
    load_layout_with_fallback, save_layout_atomic,
};
use crate::views::workspace_shell::shell_view::build_workspace_shell_view;
use crate::views::workspace_shell::splitter::build_splitter_draw_commands;
use crate::views::workspace_shell::state::{WorkspaceShellState, apply_workspace_shell_action};
use crate::views::workspace_shell::types::{
    BOTTOM_DRAWER_DEFAULT_HEIGHT_PX, BOTTOM_DRAWER_MAX_HEIGHT_PX, BOTTOM_DRAWER_MIN_HEIGHT_PX,
    BottomDrawerGroup, BrowserCategory, CENTER_MAIN_MIN_WIDTH_PX, InspectorContext,
    LEFT_BROWSER_DEFAULT_WIDTH_PX, LEFT_BROWSER_MAX_WIDTH_PX, LEFT_BROWSER_MIN_WIDTH_PX,
    MeterSummaryData, RIGHT_INSPECTOR_DEFAULT_WIDTH_PX, RIGHT_INSPECTOR_MAX_WIDTH_PX,
    RIGHT_INSPECTOR_MIN_WIDTH_PX, SplitterAxis, SplitterId, SplitterVisualState, ViewportSpec,
    WorkspaceLayoutPreset, WorkspaceShellAction, WorkspaceShellError, WorkspaceShellEvent,
};

struct WorkspaceShellHarnessApp {
    initial_state: WorkspaceShellState,
    viewport: ViewportSpec,
}

impl WorkspaceShellHarnessApp {
    fn new(preset: WorkspaceLayoutPreset, theme: ThemeKind, viewport: ViewportSpec) -> Self {
        Self {
            initial_state: WorkspaceShellState::from_preset(preset, theme),
            viewport,
        }
    }
}

impl Application for WorkspaceShellHarnessApp {
    type State = WorkspaceShellState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.initial_state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<WorkspaceShellAction>(ctx)
            && let Ok(true) = state.apply_action(action)
        {
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let _ = build_workspace_shell_view(state, self.viewport, builder);
    }
}

#[test]
fn multi_resolution_geometry_invariants_hold_without_overlap_or_overflow() {
    let viewports = [
        ViewportSpec::new(1024.0, 720.0, 1.5),
        ViewportSpec::new(1280.0, 800.0, 1.5),
        ViewportSpec::new(1920.0, 1080.0, 1.0),
    ];

    for preset in WorkspaceLayoutPreset::ALL {
        let state = WorkspaceShellState::from_preset(preset, ThemeKind::Dark);
        for viewport in viewports {
            let geom = state.compute_pane_geometry(viewport);
            assert!(
                geom.fits_within_viewport(),
                "geometry overflow for preset {preset:?} at {viewport:?}: {geom:?}"
            );
            assert!(
                !geom.has_overlap(),
                "geometry overlap for preset {preset:?} at {viewport:?}: {geom:?}"
            );
            assert!(
                geom.center_main.width() >= CENTER_MAIN_MIN_WIDTH_PX - 0.5,
                "center pane shrunk below protected width for preset {preset:?} at {viewport:?}: {}",
                geom.center_main.width()
            );
        }
    }
}

#[test]
fn splitter_drag_clamping_and_double_click_reset_work_for_all_axes() {
    let mut state = WorkspaceShellState::default();
    let viewport = ViewportSpec::new(1920.0, 1080.0, 1.0);

    state
        .apply_action(WorkspaceShellAction::BeginSplitterDrag {
            splitter: SplitterId::LeftBrowser,
            pointer_px: 260.0,
        })
        .expect("begin left drag");
    assert_eq!(
        state.splitter_visual_state(SplitterId::LeftBrowser),
        SplitterVisualState::Dragging
    );

    state
        .apply_action(WorkspaceShellAction::UpdateSplitterDrag {
            pointer_px: 900.0,
            viewport,
        })
        .expect("clamp left max");
    assert!((state.left_browser_width_px - LEFT_BROWSER_MAX_WIDTH_PX).abs() < 0.01);

    state
        .apply_action(WorkspaceShellAction::UpdateSplitterDrag {
            pointer_px: -200.0,
            viewport,
        })
        .expect("clamp left min");
    assert!((state.left_browser_width_px - LEFT_BROWSER_MIN_WIDTH_PX).abs() < 0.01);

    state
        .apply_action(WorkspaceShellAction::DoubleClickResetSplitter(
            SplitterId::LeftBrowser,
        ))
        .expect("reset left splitter");
    assert!((state.left_browser_width_px - LEFT_BROWSER_DEFAULT_WIDTH_PX).abs() < 0.01);

    state
        .apply_action(WorkspaceShellAction::BeginSplitterDrag {
            splitter: SplitterId::RightInspector,
            pointer_px: 1600.0,
        })
        .expect("begin right drag");
    state
        .apply_action(WorkspaceShellAction::UpdateSplitterDrag {
            pointer_px: 1200.0,
            viewport,
        })
        .expect("clamp right max");
    assert!((state.right_inspector_width_px - RIGHT_INSPECTOR_MAX_WIDTH_PX).abs() < 0.01);

    state
        .apply_action(WorkspaceShellAction::UpdateSplitterDrag {
            pointer_px: 2000.0,
            viewport,
        })
        .expect("clamp right min");
    assert!((state.right_inspector_width_px - RIGHT_INSPECTOR_MIN_WIDTH_PX).abs() < 0.01);

    state
        .apply_action(WorkspaceShellAction::DoubleClickResetSplitter(
            SplitterId::RightInspector,
        ))
        .expect("reset right splitter");
    assert!((state.right_inspector_width_px - RIGHT_INSPECTOR_DEFAULT_WIDTH_PX).abs() < 0.01);

    state
        .apply_action(WorkspaceShellAction::BeginSplitterDrag {
            splitter: SplitterId::BottomDrawer,
            pointer_px: 800.0,
        })
        .expect("begin bottom drag");
    state
        .apply_action(WorkspaceShellAction::UpdateSplitterDrag {
            pointer_px: 100.0,
            viewport,
        })
        .expect("clamp bottom max");
    assert!((state.bottom_drawer_height_px - BOTTOM_DRAWER_MAX_HEIGHT_PX).abs() < 0.01);

    state
        .apply_action(WorkspaceShellAction::UpdateSplitterDrag {
            pointer_px: 1500.0,
            viewport,
        })
        .expect("clamp bottom min");
    assert!((state.bottom_drawer_height_px - BOTTOM_DRAWER_MIN_HEIGHT_PX).abs() < 0.01);

    state
        .apply_action(WorkspaceShellAction::DoubleClickResetSplitter(
            SplitterId::BottomDrawer,
        ))
        .expect("reset bottom splitter");
    assert!((state.bottom_drawer_height_px - BOTTOM_DRAWER_DEFAULT_HEIGHT_PX).abs() < 0.01);

    let err = state.apply_action(WorkspaceShellAction::UpdateSplitterDrag {
        pointer_px: 100.0,
        viewport,
    });
    assert_eq!(err, Err(WorkspaceShellError::NoActiveSplitterDrag));
}

#[test]
fn presets_browser_and_inspector_actions_update_state_and_emit_events() {
    let mut state = WorkspaceShellState::default();

    state
        .apply_action(WorkspaceShellAction::ApplyPreset(
            WorkspaceLayoutPreset::FocusedMixing,
        ))
        .expect("apply mixing preset");
    assert!(!state.left_browser_open);
    assert!(state.right_inspector_open);
    assert!(state.bottom_drawer_open);
    assert_eq!(state.active_bottom_group, BottomDrawerGroup::Mixing);

    state
        .apply_action(WorkspaceShellAction::ApplyPreset(
            WorkspaceLayoutPreset::MinimalArrange,
        ))
        .expect("apply minimal preset");
    assert!(!state.left_browser_open);
    assert!(!state.right_inspector_open);
    assert!(!state.bottom_drawer_open);

    state
        .apply_action(WorkspaceShellAction::ResetDefaultLayout)
        .expect("reset layout");
    assert_eq!(
        state.active_preset,
        WorkspaceLayoutPreset::DefaultArrangement
    );
    assert!(state.left_browser_open);
    assert!(state.right_inspector_open);
    assert!(state.bottom_drawer_open);

    state
        .apply_action(WorkspaceShellAction::SelectBrowserCategory(
            BrowserCategory::Presets,
        ))
        .expect("select presets");
    state
        .apply_action(WorkspaceShellAction::SetBrowserFilter("贝斯".to_string()))
        .expect("filter bass");
    let matched = state.filtered_browser_items();
    assert_eq!(matched.len(), 1);
    assert_eq!(matched[0].id, "preset_punchy_sub_bass");

    state
        .apply_action(WorkspaceShellAction::ActivateBrowserItem(
            "preset_punchy_sub_bass".to_string(),
        ))
        .expect("activate preset");
    let events = state.drain_events();
    assert!(events.contains(&WorkspaceShellEvent::BrowserItemActivated {
        id: "preset_punchy_sub_bass".to_string(),
        category: BrowserCategory::Presets,
    }));

    state
        .apply_action(WorkspaceShellAction::ToggleTrackFreeze)
        .expect("toggle freeze");
    assert!(matches!(
        state.inspector_context,
        InspectorContext::Track(ref t) if t.frozen
    ));

    state
        .apply_action(WorkspaceShellAction::SwitchInspectorToClip)
        .expect("switch to clip");
    state
        .apply_action(WorkspaceShellAction::AdjustClipTranspose(3))
        .expect("transpose clip");
    state
        .apply_action(WorkspaceShellAction::ToggleClipElasticStretch)
        .expect("toggle elastic");
    assert!(matches!(
        state.inspector_context,
        InspectorContext::Clip(ref c) if c.transpose_semitones == 3 && !c.elastic_stretch_enabled
    ));
}

#[test]
fn atomic_persistence_roundtrip_and_corrupt_or_unknown_version_fallback() {
    let temp_dir = std::env::temp_dir().join(format!(
        "unbound_daw_ws_shell_persist_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&temp_dir);
    let layout_path = temp_dir.join("workspace_layout.json");

    let missing = load_layout_with_fallback(&layout_path, ThemeKind::Dark);
    assert!(missing.used_fallback);
    assert_eq!(missing.diagnostic, Some(LayoutLoadDiagnostic::MissingFile));
    assert!(missing.user_notice.is_some());

    let mut state =
        WorkspaceShellState::from_preset(WorkspaceLayoutPreset::SoundDesign, ThemeKind::Dark);
    state.left_browser_width_px = 312.0;
    state.right_inspector_width_px = 248.0;
    state.bottom_drawer_height_px = 320.0;
    state.active_bottom_group = BottomDrawerGroup::Mastering;
    save_layout_atomic(&layout_path, &state).expect("atomic save layout");

    let loaded = load_layout_with_fallback(&layout_path, ThemeKind::Light);
    assert!(!loaded.used_fallback);
    assert!(loaded.diagnostic.is_none());
    assert_eq!(
        loaded.state.active_preset,
        WorkspaceLayoutPreset::SoundDesign
    );
    assert!((loaded.state.left_browser_width_px - 312.0).abs() < 0.01);
    assert!((loaded.state.right_inspector_width_px - 248.0).abs() < 0.01);
    assert!((loaded.state.bottom_drawer_height_px - 320.0).abs() < 0.01);
    assert_eq!(
        loaded.state.active_bottom_group,
        BottomDrawerGroup::Mastering
    );

    let corrupt = decode_layout_with_fallback("{not valid json", ThemeKind::Dark);
    assert!(corrupt.used_fallback);
    assert!(matches!(
        corrupt.diagnostic,
        Some(LayoutLoadDiagnostic::CorruptPayload { .. })
    ));

    let future_version = decode_layout_with_fallback(
        r#"{"schema_version": 99, "active_preset": "default_arrangement"}"#,
        ThemeKind::Dark,
    );
    assert!(future_version.used_fallback);
    assert_eq!(
        future_version.diagnostic,
        Some(LayoutLoadDiagnostic::UnsupportedSchemaVersion {
            found: Some(99),
            supported: WORKSPACE_LAYOUT_SCHEMA_VERSION_V1,
        })
    );

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn offscreen_runtime_renders_dark_and_light_across_viewports_and_presets() {
    let viewports = [
        ViewportSpec::new(1024.0, 720.0, 1.5),
        ViewportSpec::new(1280.0, 800.0, 1.5),
        ViewportSpec::new(1920.0, 1080.0, 1.0),
    ];

    for theme in [ThemeKind::Dark, ThemeKind::Light] {
        for preset in WorkspaceLayoutPreset::ALL {
            for viewport in viewports {
                let app = WorkspaceShellHarnessApp::new(preset, theme, viewport);
                let mut runtime =
                    AppRuntime::new(app, Vec2::new(viewport.width_px, viewport.height_px));
                let frame = runtime.frame(0.0);
                assert!(
                    frame.primitives > 0,
                    "expected rendered primitives for {theme:?} {preset:?} {viewport:?}"
                );
            }
        }
    }

    let viewport = ViewportSpec::new(1280.0, 800.0, 1.5);
    let app = WorkspaceShellHarnessApp::new(
        WorkspaceLayoutPreset::DefaultArrangement,
        ThemeKind::Dark,
        viewport,
    );
    let mut runtime = AppRuntime::new(app, Vec2::new(viewport.width_px, viewport.height_px));
    let mut state = WorkspaceShellState::default();
    let rev_before = state.revision;
    assert!(
        apply_workspace_shell_action(
            &mut state,
            &mut runtime,
            WorkspaceShellAction::SelectBottomGroup(BottomDrawerGroup::Performance),
        )
        .expect("apply action and invalidate")
    );
    assert!(state.revision > rev_before);

    let cmds = build_splitter_draw_commands(
        SplitterAxis::Vertical,
        6.0,
        400.0,
        SplitterVisualState::Dragging,
        true,
    );
    assert!(cmds.len() >= 3);
    let meter_cmds = build_meter_summary_commands(MeterSummaryData::default(), 220.0, 38.0, true);
    assert!(meter_cmds.len() >= 5);
}

#[test]
fn ui_copy_catalog_is_pure_natural_chinese_without_internal_jargon() {
    let forbidden = [
        concat!("A", "DR"),
        concat!("Iss", "ue"),
        concat!("P", "R"),
        concat!("unbound-", "ui"),
        concat!("unbound-", "webview"),
        concat!("Vul", "kan"),
        concat!("F", "FI"),
        concat!("M", "CP"),
        concat!("Con", "solidator"),
        concat!("Patch", "Graph"),
        concat!("Bpm", "Milli"),
        concat!("Sample", "Frame"),
        concat!("P", "PQ"),
        concat!("Engine", "Snapshot"),
        concat!("View", "Builder"),
        concat!("Offscreen", "TestHarness"),
        concat!("Lava", "pipe"),
        concat!("Win", "VDD"),
    ];

    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)),
            "copy entry must contain Chinese characters: {entry}"
        );
        for token in forbidden {
            assert!(
                !entry.contains(token),
                "unexpected internal token {token} in copy: {entry}"
            );
        }
    }
}
