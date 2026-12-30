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
