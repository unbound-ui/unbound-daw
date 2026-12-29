use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, TextStyle,
    ViewBuilder, ui_key,
};
use unbound_daw::views::workspace_shell::{
    BottomDrawerGroup, BrowserCategory, CENTER_MAIN_MIN_WIDTH_PX, InspectorContext,
    LayoutLoadDiagnostic, SplitterId, ViewportSpec, WorkspaceLayoutPreset, WorkspaceShellAction,
    WorkspaceShellEvent, WorkspaceShellState, apply_workspace_shell_action,
    build_workspace_shell_with_slots, load_layout_with_fallback, save_layout_atomic,
};
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

struct EmbeddedSlotsShellApp {
    viewport: ViewportSpec,
    initial_state: WorkspaceShellState,
}

impl Application for EmbeddedSlotsShellApp {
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
            && state.apply_action(action).unwrap_or(false)
        {
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let geom = build_workspace_shell_with_slots(
            state,
            self.viewport,
            builder,
            |center, _rect| {
                center.text(
                    ui_key!("m5_ws_embedded_center"),
                    "自定义中央编曲插槽",
                    TextStyle::sized(14.0),
                );
            },
            |bottom, group, _rect| {
                bottom.text(
                    ui_key!("m5_ws_embedded_bottom"),
                    format!("当前底部插槽分组：{group:?}"),
                    TextStyle::sized(12.0),
                );
            },
        );
        assert!(geom.fits_within_viewport());
        assert!(!geom.has_overlap());
    }
}

#[test]
fn m5_workspace_shell_supports_custom_slots_presets_and_multi_resolution_rendering() {
    let viewports = [
        ViewportSpec::new(1024.0, 720.0, 1.5),
        ViewportSpec::new(1280.0, 800.0, 1.5),
        ViewportSpec::new(1920.0, 1080.0, 1.0),
    ];

    for theme in [ThemeKind::Dark, ThemeKind::Light] {
        for viewport in viewports {
            let app = EmbeddedSlotsShellApp {
                viewport,
                initial_state: WorkspaceShellState::from_preset(
                    WorkspaceLayoutPreset::DefaultArrangement,
                    theme,
                ),
            };
            let mut runtime =
                AppRuntime::new(app, Vec2::new(viewport.width_px, viewport.height_px));
            runtime.enable_debug_sanitizers(true);
            let frame0 = runtime.frame(0.0);
            assert!(frame0.primitives > 0);

            for preset in WorkspaceLayoutPreset::ALL {
                let mut shadow_state = runtime.state().clone();
                let changed = apply_workspace_shell_action(
                    &mut shadow_state,
                    &mut runtime,
                    WorkspaceShellAction::ApplyPreset(preset),
                )
                .expect("apply preset");
                assert!(changed);
                let geom = shadow_state.compute_pane_geometry(viewport);
                assert!(geom.fits_within_viewport());
                assert!(!geom.has_overlap());
                assert!(geom.center_main.width() >= CENTER_MAIN_MIN_WIDTH_PX - 0.5);
                let frame = runtime.frame(0.016);
                assert!(frame.primitives > 0);
            }
        }
    }
}

#[test]
fn m5_workspace_shell_end_to_end_drag_browser_inspector_and_atomic_persistence() {
    let temp_dir =
        std::env::temp_dir().join(format!("unbound_daw_m5_ws_shell_it_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp_dir);
    let path = temp_dir.join("shell_layout_v1.json");

    let viewport = ViewportSpec::new(1280.0, 800.0, 1.5);
    let mut state = WorkspaceShellState::from_preset(
        WorkspaceLayoutPreset::DefaultArrangement,
        ThemeKind::Dark,
    );

    state
        .apply_action(WorkspaceShellAction::BeginSplitterDrag {
            splitter: SplitterId::LeftBrowser,
            pointer_px: 256.0,
        })
        .expect("begin left drag");
    state
        .apply_action(WorkspaceShellAction::UpdateSplitterDrag {
            pointer_px: 310.0,
            viewport,
        })
        .expect("update left drag");
    state
        .apply_action(WorkspaceShellAction::EndSplitterDrag)
        .expect("end left drag");

    state
        .apply_action(WorkspaceShellAction::SelectBottomGroup(
            BottomDrawerGroup::Mastering,
        ))
        .expect("select mastering group");
    state
        .apply_action(WorkspaceShellAction::SelectBrowserCategory(
            BrowserCategory::EffectChains,
        ))
        .expect("select effect chains");
    state
        .apply_action(WorkspaceShellAction::ActivateBrowserItem(
            "fx_master_clean_chain".to_string(),
        ))
        .expect("activate effect chain");

    let events = state.drain_events();
    assert!(events.contains(&WorkspaceShellEvent::BottomGroupSelected(
        BottomDrawerGroup::Mastering
    )));
    assert!(events.contains(&WorkspaceShellEvent::BrowserItemActivated {
        id: "fx_master_clean_chain".to_string(),
        category: BrowserCategory::EffectChains,
    }));

    state
        .apply_action(WorkspaceShellAction::SwitchInspectorToClip)
        .expect("switch to clip");
    state
        .apply_action(WorkspaceShellAction::AdjustClipTranspose(-2))
        .expect("transpose down");
    assert!(matches!(
        state.inspector_context,
        InspectorContext::Clip(ref c) if c.transpose_semitones == -2
    ));

    save_layout_atomic(&path, &state).expect("save layout atomically");
    let reloaded = load_layout_with_fallback(&path, ThemeKind::Dark);
    assert!(!reloaded.used_fallback);
    assert_eq!(
        reloaded.state.active_bottom_group,
        BottomDrawerGroup::Mastering
    );
    assert_eq!(
        reloaded.state.browser_category,
        BrowserCategory::EffectChains
    );
    assert!((reloaded.state.left_browser_width_px - state.left_browser_width_px).abs() < 0.01);

    std::fs::write(&path, "{broken").expect("corrupt layout file");
    let recovered = load_layout_with_fallback(&path, ThemeKind::Light);
    assert!(recovered.used_fallback);
    assert!(matches!(
        recovered.diagnostic,
        Some(LayoutLoadDiagnostic::CorruptPayload { .. })
    ));
    assert_eq!(
        recovered.state.active_preset,
        WorkspaceLayoutPreset::DefaultArrangement
    );

    let _ = std::fs::remove_dir_all(&temp_dir);
}
