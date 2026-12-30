use unbound_ui::math::Vec2;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::audio_widgets::inline_edit::ParamUnit;
use crate::views::audio_widgets::knob::{
    KNOB_FINE_PRECISION_SCALE, KnobMode, KnobSpec, KnobState, build_knob_draw_commands,
};
use crate::views::macro_mod_ui::copy::UI_COPY_CATALOG;
use crate::views::macro_mod_ui::mod_drawer::{
    build_depth_slider_draw_commands, build_mod_source_waveform_draw_commands,
};
use crate::views::macro_mod_ui::mod_knob::build_modulated_knob_draw_commands;
use crate::views::macro_mod_ui::state::MacroModWorkspaceState;
use crate::views::macro_mod_ui::types::{
    KnobModulationOverlay, MAX_MACRO_NAME_CHARS, MacroModAction, MacroModError, MacroModEvent,
    MacroModViewportMetrics, ModCurveKind, ModPolarity, TRACK_MACRO_SLOT_COUNT,
};
use crate::views::studio_theme::preset::StudioThemeId;

#[test]
fn modulated_knob_draw_commands_append_ring_live_dot_badge_and_pulse() {
    let spec = KnobSpec::new(
        101,
        "截止频率",
        ParamUnit::Hertz,
        KnobMode::Unipolar,
        20.0,
        20_000.0,
        1_200.0,
        0.05,
        KNOB_FINE_PRECISION_SCALE,
        56.0,
    )
    .expect("valid knob spec");
    let knob = KnobState::new(spec, 2_400.0).expect("valid knob state");
    let canvas_size = Vec2::new(76.0, 76.0);

    let base_cmds = build_knob_draw_commands(&knob, true, canvas_size);
    let inactive_cmds = build_modulated_knob_draw_commands(
        &knob,
        &KnobModulationOverlay::inactive(),
        StudioThemeId::MidnightStudio,
        canvas_size,
    );
    assert_eq!(base_cmds.len(), inactive_cmds.len());

    let full_overlay = KnobModulationOverlay {
        active: true,
        live_norm: 0.72,
        range_min_norm: 0.2,
        range_max_norm: 0.85,
        macro_bound: true,
        mapping_target_highlight: true,
        inverted_range: true,
        pulse_phase: 0.25,
    };
    for theme_id in StudioThemeId::ALL {
        let mod_cmds =
            build_modulated_knob_draw_commands(&knob, &full_overlay, theme_id, canvas_size);
        assert!(mod_cmds.len() >= base_cmds.len() + 5);
        assert!(
            mod_cmds
                .iter()
                .any(|c| matches!(c, Draw2dCommand::Polyline { .. }))
        );
        assert!(
            mod_cmds
                .iter()
                .any(|c| matches!(c, Draw2dCommand::Circle { .. }))
        );
    }
}

#[test]
fn track_macro_strip_has_eight_slots_and_supports_mapping_clamping_inversion_and_rename() {
    let mut state =
        MacroModWorkspaceState::new(StudioThemeId::MidnightStudio).expect("init workspace");
    assert_eq!(state.macros.len(), TRACK_MACRO_SLOT_COUNT);
    assert!(state.active_mapping_macro.is_none());

    state
        .apply_action(MacroModAction::ToggleMappingMode(1))
        .expect("enter mapping mode");
    assert_eq!(state.active_mapping_macro, Some(1));
    assert!(
        state
            .targets
            .iter()
            .all(|t| t.overlay.mapping_target_highlight)
    );

    let target_id = state.targets[1].widget_id;
    state
        .apply_action(MacroModAction::ClickTargetKnob(target_id))
        .expect("bind target knob");
    assert_eq!(state.macros[1].bindings.len(), 1);
    let binding_id = state.macros[1].bindings[0].binding_id;

    state
        .apply_action(MacroModAction::AdjustBindingRange {
            slot_index: 1,
            binding_id,
            range_start_norm: 0.8,
            range_end_norm: 0.2,
        })
        .expect("set inverted range");
    assert!(state.macros[1].bindings[0].is_inverted());
    assert!((state.macros[1].bindings[0].evaluate_norm(0.0) - 0.8).abs() < 1e-6);
    assert!((state.macros[1].bindings[0].evaluate_norm(1.0) - 0.2).abs() < 1e-6);

    state
        .apply_action(MacroModAction::InvertBindingRange {
            slot_index: 1,
            binding_id,
        })
        .expect("invert range back");
    assert!(!state.macros[1].bindings[0].is_inverted());
    assert!((state.macros[1].bindings[0].evaluate_norm(0.0) - 0.2).abs() < 1e-6);

    state
        .apply_action(MacroModAction::OpenMacroRename(1))
        .expect("open rename");
    let empty_err = state
        .apply_action(MacroModAction::CommitMacroRename {
            slot_index: 1,
            name: "   ".to_string(),
        })
        .expect_err("empty name rejected");
    assert_eq!(empty_err, MacroModError::EmptyMacroName);

    let long_name: String = std::iter::repeat_n('音', MAX_MACRO_NAME_CHARS + 1).collect();
    let long_err = state
        .apply_action(MacroModAction::CommitMacroRename {
            slot_index: 1,
            name: long_name,
        })
        .expect_err("overlong name rejected");
    assert!(matches!(long_err, MacroModError::MacroNameTooLong { .. }));

    state
        .apply_action(MacroModAction::CommitMacroRename {
            slot_index: 1,
            name: "空间呼吸感".to_string(),
        })
        .expect("commit valid chinese name");
    assert_eq!(state.macros[1].label, "空间呼吸感");
    assert_eq!(state.macros[1].knob.spec.label, "空间呼吸感");
    assert!(!state.macros[1].rename_active);

    let events = state.drain_events();
    assert!(events.iter().any(|e| matches!(
        e,
        MacroModEvent::MacroRenamed {
            slot_index: 1,
            label
        } if label == "空间呼吸感"
    )));
}

#[test]
fn mod_matrix_drawer_routes_depth_via_source_and_waveform_preview() {
    let mut state =
        MacroModWorkspaceState::new(StudioThemeId::WarmAnalog).expect("init warm analog");
    let initial_routes = state.routes.len();
    assert!(initial_routes >= 2);

    for src in &state.sources {
        let cmds = build_mod_source_waveform_draw_commands(
            src,
            StudioThemeId::WarmAnalog,
            Vec2::new(260.0, 92.0),
        );
        assert!(cmds.len() >= 6);
    }

    let target_id = state.targets[3].widget_id;
    state
        .apply_action(MacroModAction::AddModRoute {
            source_id: 2,
            target_widget_id: target_id,
        })
        .expect("add route");
    assert_eq!(state.routes.len(), initial_routes + 1);
    let new_route_id = state.routes.last().expect("route").route_id;

    let self_via = state
        .apply_action(MacroModAction::SetRouteViaSource {
            route_id: new_route_id,
            via_source_id: Some(2),
        })
        .expect_err("self via rejected");
    assert_eq!(self_via, MacroModError::SelfViaSource(2));

    state
        .apply_action(MacroModAction::SetRouteViaSource {
            route_id: new_route_id,
            via_source_id: Some(5),
        })
        .expect("set valid via source");
    state
        .apply_action(MacroModAction::SetRouteDepth {
            route_id: new_route_id,
            depth: 1.8,
        })
        .expect("depth clamped");
    let route = state
        .routes
        .iter()
        .find(|r| r.route_id == new_route_id)
        .expect("route exists");
    assert!((route.depth - 1.0).abs() < 1e-9);
    assert_eq!(route.via_source_id, Some(5));

    let slider_cmds = build_depth_slider_draw_commands(
        route.depth,
        route.enabled,
        StudioThemeId::DaylightHighContrast,
        Vec2::new(120.0, 20.0),
    );
    assert_eq!(slider_cmds.len(), 5);

    state
        .apply_action(MacroModAction::ToggleRoutePolarity(new_route_id))
        .expect("toggle polarity");
    state
        .apply_action(MacroModAction::CycleRouteCurve(new_route_id))
        .expect("cycle curve");
    let route = state
        .routes
        .iter()
        .find(|r| r.route_id == new_route_id)
        .expect("route exists");
    assert_eq!(route.polarity, ModPolarity::Unipolar);
    assert_eq!(route.curve, ModCurveKind::Exponential);
}

#[test]
fn viewport_metrics_and_copy_catalog_cover_standard_and_compact_hidpi() {
    let desktop = MacroModViewportMetrics::from_viewport(1280.0, 800.0, 1.5);
    assert!(!desktop.compact);
    assert_eq!(desktop.macro_columns, 8);

    let compact = MacroModViewportMetrics::from_viewport(1024.0, 720.0, 1.5);
    assert!(compact.compact);
    assert_eq!(compact.macro_columns, 4);

    assert!(!UI_COPY_CATALOG.is_empty());
    assert!(UI_COPY_CATALOG.iter().all(|entry| !entry.trim().is_empty()));
}

#[test]
fn vpolish_w4_all_four_modules_canvas_contrast_and_theme_differentiation() {
    use crate::views::automation_pro::{
        AutomationProWorkbenchState, build_automation_pro_canvas_commands,
    };
    use crate::views::design_system::{CanvasSemanticPalette, MIN_GRID_CONTRAST_RATIO};
    use crate::views::freeze_rollback::{
        FreezeRollbackViewState, build_ab_meter_comparison_commands,
        build_cache_usage_bar_commands, build_slot_freeze_chain_commands,
    };
    use crate::views::studio_theme::contrast::contrast_ratio;
    use unbound_ui::theme::ThemeKind;

    for theme_id in StudioThemeId::ALL {
        let palette = CanvasSemanticPalette::from_theme(theme_id);
        let report = palette.audit_contrast();
        assert!(report.all_passed());
        assert!(contrast_ratio(palette.grid_major, palette.canvas_bg) >= 3.5);
        assert!(contrast_ratio(palette.grid_minor, palette.canvas_bg) >= MIN_GRID_CONTRAST_RATIO);
    }

    let auto_dark = AutomationProWorkbenchState::new(ThemeKind::Dark);
    let auto_light = AutomationProWorkbenchState::new(ThemeKind::Light);
    let cmds_dark = build_automation_pro_canvas_commands(&auto_dark, 640.0, 260.0);
    let cmds_light = build_automation_pro_canvas_commands(&auto_light, 640.0, 260.0);
    assert!(!cmds_dark.is_empty());
    assert_ne!(cmds_dark, cmds_light);

    let fr_dark = FreezeRollbackViewState {
        theme: ThemeKind::Dark,
        total_cache_bytes: 1024 * 1024,
        reclaimable_orphan_bytes: 256 * 1024,
        ..FreezeRollbackViewState::default()
    };
    let fr_light = FreezeRollbackViewState {
        theme: ThemeKind::Light,
        ..fr_dark.clone()
    };
    assert_ne!(
        build_ab_meter_comparison_commands(&fr_dark, 480.0, 26.0),
        build_ab_meter_comparison_commands(&fr_light, 480.0, 26.0)
    );
    assert_ne!(
        build_slot_freeze_chain_commands(&fr_dark, 480.0, 30.0),
        build_slot_freeze_chain_commands(&fr_light, 480.0, 30.0)
    );
    assert_ne!(
        build_cache_usage_bar_commands(&fr_dark, 480.0, 20.0),
        build_cache_usage_bar_commands(&fr_light, 480.0, 20.0)
    );
}

#[test]
fn vpolish_w4_freeze_rollback_peak_hold_ballistics() {
    use crate::views::design_system::PEAK_FLOOR_DB;
    use crate::views::freeze_rollback::{
        FreezeRollbackAction, FreezeRollbackViewState, apply_freeze_rollback_action,
    };

    let mut state = FreezeRollbackViewState::default();
    let initial_frozen = state.frozen_peak_hold.peak_db();
    assert!((initial_frozen - state.ab_state.frozen_true_peak_dbtp).abs() < 1e-4);

    state.ab_state.frozen_true_peak_dbtp = -24.0;
    assert!(apply_freeze_rollback_action(
        &mut state,
        &FreezeRollbackAction::TickPeakBallistics { delta_ms: 1000 }
    ));
    assert!((state.frozen_peak_hold.peak_db() - initial_frozen).abs() < 1e-4);
    assert!(state.frozen_peak_hold.is_holding());

    assert!(apply_freeze_rollback_action(
        &mut state,
        &FreezeRollbackAction::TickPeakBallistics { delta_ms: 1000 }
    ));
    assert!(state.frozen_peak_hold.peak_db() < initial_frozen);
    assert!(state.frozen_peak_hold.peak_db() > -24.0);

    assert!(apply_freeze_rollback_action(
        &mut state,
        &FreezeRollbackAction::ResetPeakBallistics
    ));
    assert!((state.frozen_peak_hold.peak_db() - PEAK_FLOOR_DB).abs() < 1e-4);
}

#[test]
fn vpolish_w4_automation_pro_disabled_preserve_tooltip_and_reset() {
    use crate::views::automation_pro::{
        AutomationProAction, AutomationProViewportMetrics, AutomationProWorkbenchState,
        KEY_AUTO_PRO_CANCEL_PREVIEW_BTN, KEY_AUTO_PRO_COMMIT_PREVIEW_BTN,
        KEY_AUTO_PRO_TOOLTIP_OVERLAY, build_automation_pro_workbench,
    };
    use unbound_app::prelude::{
        AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
    };
    use unbound_app::testing::OffscreenTestHarness;
    use unbound_daw_core::automation_pro::RangeTransformOp;
    use unbound_ui::theme::ThemeKind;

    struct AutoApp {
        state: AutomationProWorkbenchState,
        w: f32,
        h: f32,
    }
    impl Application for AutoApp {
        type State = AutomationProWorkbenchState;
        fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
            self.state.clone()
        }
        fn reduce(
            &mut self,
            _state: &mut Self::State,
            _event: AppEvent,
            _ctx: &mut AppContext,
        ) -> EventOutcome {
            EventOutcome::new(DirtyFlags::NONE)
        }
        fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
            let metrics = AutomationProViewportMetrics::from_viewport(self.w, self.h, 1.0);
            build_automation_pro_workbench(state, metrics, builder);
        }
    }

    let mut state = AutomationProWorkbenchState::new(ThemeKind::Dark);
    state
        .apply_action(AutomationProAction::AdjustStampDepth(-0.3))
        .expect("adjust depth");
    assert!((state.stamp_depth - 0.5).abs() < 1e-6);
    state
        .apply_action(AutomationProAction::ResetStampDepth)
        .expect("reset depth");
    assert!((state.stamp_depth - 0.8).abs() < 1e-6);

    state
        .apply_action(AutomationProAction::HoverControl {
            target_key: KEY_AUTO_PRO_COMMIT_PREVIEW_BTN,
            param_name: "波形深度".to_string(),
            formatted_value: "80%".to_string(),
            gesture_hint: None,
        })
        .expect("hover");
    state
        .apply_action(AutomationProAction::TickTooltip(349))
        .expect("tick 349");
    assert!(!state.tooltip.is_visible());
    state
        .apply_action(AutomationProAction::TickTooltip(1))
        .expect("tick 1");
    assert!(state.tooltip.is_visible());

    let Ok(mut harness) = OffscreenTestHarness::try_new(
        AutoApp {
            state: state.clone(),
            w: 1280.0,
            h: 800.0,
        },
        1280,
        800,
    ) else {
        return;
    };
    let _ = harness.render_frame(0.0).expect("render disabled");
    let disabled_commit = harness
        .runtime_mut()
        .widget_rect(KEY_AUTO_PRO_COMMIT_PREVIEW_BTN)
        .expect("commit btn exists in disabled state");
    let disabled_cancel = harness
        .runtime_mut()
        .widget_rect(KEY_AUTO_PRO_CANCEL_PREVIEW_BTN)
        .expect("cancel btn exists in disabled state");
    assert!(
        harness
            .runtime_mut()
            .widget_rect(KEY_AUTO_PRO_TOOLTIP_OVERLAY)
            .is_some()
    );

    let mut active_state = state;
    active_state
        .apply_action(AutomationProAction::PreviewTransform(
            RangeTransformOp::Trim { delta_value: 0.08 },
        ))
        .expect("preview transform");
    let Ok(mut harness_active) = OffscreenTestHarness::try_new(
        AutoApp {
            state: active_state,
            w: 1280.0,
            h: 800.0,
        },
        1280,
        800,
    ) else {
        return;
    };
    let _ = harness_active.render_frame(0.0).expect("render active");
    let active_commit = harness_active
        .runtime_mut()
        .widget_rect(KEY_AUTO_PRO_COMMIT_PREVIEW_BTN)
        .expect("commit btn exists in active state");
    let active_cancel = harness_active
        .runtime_mut()
        .widget_rect(KEY_AUTO_PRO_CANCEL_PREVIEW_BTN)
        .expect("cancel btn exists in active state");
    assert!((disabled_commit.origin.x - active_commit.origin.x).abs() < 1.0);
    assert!((disabled_commit.width() - active_commit.width()).abs() < 1.0);
    assert!((disabled_cancel.origin.x - active_cancel.origin.x).abs() < 1.0);
}

#[test]
fn vpolish_w4_keymap_studio_narrow_no_overflow_and_disabled_coexist() {
    use crate::views::keymap_studio::{
        KEY_KEYMAP_BINDING_LIST, KEY_KEYMAP_CONFLICT_COEXIST_BTN, KEY_KEYMAP_PRESET_ROW,
        KEY_KEYMAP_STUDIO_ROOT, KEY_KEYMAP_TOOLTIP_OVERLAY, KeyCaptureState, KeymapStudioAction,
        KeymapStudioState, KeymapStudioViewportMetrics, build_keymap_studio_view,
    };
    use unbound_app::prelude::{
        AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
    };
    use unbound_app::testing::OffscreenTestHarness;
    use unbound_daw_core::keymap::{KeyChord, KeyCode, KeyConflict, KeyModifiers, KeyScope};

    struct KeymapApp {
        state: KeymapStudioState,
        w: f32,
        h: f32,
        scale: f32,
    }
    impl Application for KeymapApp {
        type State = KeymapStudioState;
        fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
            self.state.clone()
        }
        fn reduce(
            &mut self,
            _state: &mut Self::State,
            _event: AppEvent,
            _ctx: &mut AppContext,
        ) -> EventOutcome {
            EventOutcome::new(DirtyFlags::NONE)
        }
        fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
            let metrics = KeymapStudioViewportMetrics::from_viewport(self.w, self.h, self.scale);
            build_keymap_studio_view(state, metrics, builder);
        }
    }

    let mut state = KeymapStudioState::default();
    let first_binding = state.profile.bindings[0].clone();
    state.capture = KeyCaptureState::ConflictPrompt {
        target: first_binding.target.clone(),
        scope: KeyScope::Global,
        chord: KeyChord::new(KeyCode::Space, KeyModifiers::NONE),
        conflicts: vec![KeyConflict {
            existing_target: first_binding.target.clone(),
            existing_scope: KeyScope::Global,
            chord: KeyChord::new(KeyCode::Space, KeyModifiers::NONE),
            same_scope: true,
        }],
    };
    state.apply_action(KeymapStudioAction::HoverControl {
        target_key: KEY_KEYMAP_CONFLICT_COEXIST_BTN,
        param_name: "快捷键冲突".to_string(),
        formatted_value: "Space".to_string(),
        gesture_hint: None,
    });
    state.apply_action(KeymapStudioAction::TickTooltip(350));
    assert!(state.tooltip.is_visible());

    let narrow_w = 560.0_f32;
    let narrow_h = 420.0_f32;
    let Ok(mut harness) = OffscreenTestHarness::try_new(
        KeymapApp {
            state,
            w: narrow_w,
            h: narrow_h,
            scale: 1.5,
        },
        narrow_w as u32,
        narrow_h as u32,
    ) else {
        return;
    };
    let _ = harness.render_frame(0.0).expect("render narrow keymap");
    let root_rect = harness
        .runtime_mut()
        .widget_rect(KEY_KEYMAP_STUDIO_ROOT)
        .expect("root rect");
    assert!(root_rect.width() <= narrow_w + 0.5);
    let preset_rect = harness
        .runtime_mut()
        .widget_rect(KEY_KEYMAP_PRESET_ROW)
        .expect("preset rect");
    assert!(preset_rect.origin.x + preset_rect.width() <= narrow_w + 0.5);
    let list_rect = harness
        .runtime_mut()
        .widget_rect(KEY_KEYMAP_BINDING_LIST)
        .expect("list rect");
    assert!(list_rect.origin.x + list_rect.width() <= narrow_w + 0.5);
    assert!(
        harness
            .runtime_mut()
            .widget_rect(KEY_KEYMAP_CONFLICT_COEXIST_BTN)
            .is_some()
    );
    assert!(
        harness
            .runtime_mut()
            .widget_rect(KEY_KEYMAP_TOOLTIP_OVERLAY)
            .is_some()
    );
}

#[test]
fn vpolish_w4_offscreen_render_four_m9_views_dark_light_two_resolutions() {
    use crate::views::automation_pro::{
        AutomationProAction, AutomationProViewportMetrics, AutomationProWorkbenchState,
        build_automation_pro_workbench,
    };
    use crate::views::freeze_rollback::{
        FreezeRollbackViewState, FreezeRollbackViewportMetrics, build_freeze_rollback_panel,
    };
    use crate::views::keymap_studio::{
        KeymapStudioState, KeymapStudioViewportMetrics, build_keymap_studio_view,
    };
    use crate::views::macro_mod_ui::{
        build_macro_mod_workspace, types::studio_theme_from_theme_kind,
    };
    use unbound_app::prelude::{
        AppContext, AppEvent, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc, ViewBuilder,
    };
    use unbound_app::testing::OffscreenTestHarness;
    use unbound_daw_core::automation_pro::RangeTransformOp;
    use unbound_ui::math::Rect;
    use unbound_ui::theme::{ThemeKind, Token};

    struct W4CompositeApp {
        theme: ThemeKind,
        w: f32,
        h: f32,
    }

    #[derive(Clone)]
    struct W4CompositeState {
        macro_mod: MacroModWorkspaceState,
        auto_pro: AutomationProWorkbenchState,
        freeze_rb: FreezeRollbackViewState,
        keymap: KeymapStudioState,
    }

    impl Application for W4CompositeApp {
        type State = W4CompositeState;

        fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
            let studio_theme = studio_theme_from_theme_kind(self.theme);
            let macro_mod =
                MacroModWorkspaceState::new(studio_theme).expect("macro mod state init");
            let mut auto_pro = AutomationProWorkbenchState::new(self.theme);
            let _ = auto_pro.apply_action(AutomationProAction::PreviewTransform(
                RangeTransformOp::Trim { delta_value: 0.08 },
            ));
            let freeze_rb = FreezeRollbackViewState {
                theme: self.theme,
                total_cache_bytes: 2 * 1024 * 1024,
                reclaimable_orphan_bytes: 512 * 1024,
                orphan_file_count: 3,
                ..FreezeRollbackViewState::default()
            };
            let keymap = KeymapStudioState {
                theme: self.theme,
                ..KeymapStudioState::default()
            };
            W4CompositeState {
                macro_mod,
                auto_pro,
                freeze_rb,
                keymap,
            }
        }

        fn reduce(
            &mut self,
            _state: &mut Self::State,
            _event: AppEvent,
            _ctx: &mut AppContext,
        ) -> EventOutcome {
            EventOutcome::new(DirtyFlags::NONE)
        }

        fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
            let half_w = (self.w - 12.0) * 0.5;
            let half_h = (self.h - 12.0) * 0.5;
            let root_desc = RawNodeDesc::container()
                .column()
                .width(Dim::px(self.w))
                .height(Dim::px(self.h))
                .fill(Token::SURFACE.raw())
                .gap(4.0);
            builder.container(0x5734_0001, root_desc, |root| {
                let row_desc = RawNodeDesc::container()
                    .row()
                    .width(Dim::px(self.w))
                    .height(Dim::px(half_h))
                    .gap(4.0);
                root.container(0x5734_0002, row_desc, |top| {
                    let m1 = MacroModViewportMetrics::from_viewport(half_w, half_h, 1.0);
                    build_macro_mod_workspace(&state.macro_mod, m1, top);
                    let m2 = AutomationProViewportMetrics::from_viewport(half_w, half_h, 1.0);
                    build_automation_pro_workbench(&state.auto_pro, m2, top);
                });
                root.container(0x5734_0003, row_desc, |bot| {
                    let m3 = FreezeRollbackViewportMetrics::from_viewport(half_w, half_h, 1.0);
                    build_freeze_rollback_panel(&state.freeze_rb, m3, bot);
                    let m4 = KeymapStudioViewportMetrics::from_viewport(half_w, half_h, 1.0);
                    build_keymap_studio_view(&state.keymap, m4, bot);
                });
            });
        }
    }

    let capture_dir =
        std::env::var_os("UNBOUND_VPOLISH_W4_CAPTURE_DIR").map(std::path::PathBuf::from);
    if let Some(dir) = &capture_dir {
        std::fs::create_dir_all(dir).expect("create capture dir");
    }

    let cases = [
        ("vpolish_w4_dark_1280x800", ThemeKind::Dark, 1280u32, 800u32),
        (
            "vpolish_w4_light_1280x800",
            ThemeKind::Light,
            1280u32,
            800u32,
        ),
        ("vpolish_w4_dark_1024x720", ThemeKind::Dark, 1024u32, 720u32),
        (
            "vpolish_w4_light_1024x720",
            ThemeKind::Light,
            1024u32,
            720u32,
        ),
    ];

    let mut desktop_frames = Vec::new();
    for (name, theme, w, h) in cases {
        let app = W4CompositeApp {
            theme,
            w: w as f32,
            h: h as f32,
        };
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, w, h) else {
            return;
        };
        harness.runtime_mut().set_theme(theme);
        let img = harness.render_frame(0.0).expect("render w4 composite");
        let full = Rect::new(0.0, 0.0, w as f32, h as f32);
        assert!(!img.region_is_uniform(full));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save w4 png");
        }
        if w == 1280 {
            desktop_frames.push(img);
        }
    }

    if desktop_frames.len() == 2 {
        let full = Rect::new(0.0, 0.0, 1280.0, 800.0);
        assert!(desktop_frames[0].diff_region_ratio(&desktop_frames[1], full, 4) > 0.15);
    }
}
