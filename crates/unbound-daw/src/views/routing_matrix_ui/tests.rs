use crate::views::routing_matrix_ui::copy::{
    UI_COPY_CATALOG, format_active_routes_badge, format_gain_db, format_gain_short,
    format_loop_count_badge,
};
use crate::views::routing_matrix_ui::{
    DEFAULT_SEND_GAIN_DB, MATRIX_CELL_COUNT, MATRIX_DIM, MAX_SEND_GAIN_DB, MIN_SEND_GAIN_DB,
    ROUTING_MATRIX_MAX_PRIMITIVES, RoutingMatrixColors, RoutingMatrixHitTarget,
    RoutingMatrixLayoutMetrics, RoutingMatrixState, SendTapMode, apply_routing_matrix_pointer,
    build_routing_matrix_draw_commands, gain_db_to_normalized, hit_test_routing_matrix,
    normalized_to_gain_db, sanitize_gain_db,
};
use crate::views::studio_theme::contrast::{audit_theme_tokens, contrast_ratio};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[test]
fn all_four_themes_render_within_budget_and_preserve_contrast() {
    let state = RoutingMatrixState::default();
    for theme_id in DawThemeId::ALL {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let audit = audit_theme_tokens(&tokens);
        assert!(audit.all_passed());

        let colors = RoutingMatrixColors::for_theme(theme_id);
        assert_eq!(colors.theme_id, theme_id);
        let body_ratio = contrast_ratio(colors.text_primary, colors.panel_bg);
        assert!(body_ratio >= theme_id.min_body_contrast_ratio());

        let (cmds, stats) = build_routing_matrix_draw_commands(&state, theme_id, 960.0, 620.0);
        assert!(!cmds.is_empty());
        assert_eq!(stats.theme_id, theme_id);
        assert_eq!(stats.primitive_count, cmds.len());
        assert!(stats.primitive_count <= ROUTING_MATRIX_MAX_PRIMITIVES);
        assert_eq!(stats.active_routes, state.active_route_count());
        assert!(!stats.has_feedback_loop);
    }
}

#[test]
fn feedback_cycle_detection_handles_self_two_hop_and_three_hop_loops() {
    let mut state = RoutingMatrixState::empty();
    state.block_feedback_loops = false;

    assert!(state.toggle_crosspoint(2, 2));
    let self_report = state.feedback_report();
    assert!(self_report.has_loop);
    assert_eq!(self_report.loop_cell_count, 1);
    assert!(self_report.affected_buses[2]);
    assert!(state.cells[2][2].in_feedback_loop);

    assert_eq!(state.clear_feedback_loops(), 1);
    assert!(!state.feedback_report().has_loop);

    assert!(state.toggle_crosspoint(0, 1));
    assert!(state.toggle_crosspoint(1, 0));
    let two_hop = state.feedback_report();
    assert!(two_hop.has_loop);
    assert_eq!(two_hop.loop_cell_count, 2);
    assert!(two_hop.affected_buses[0]);
    assert!(two_hop.affected_buses[1]);

    state.toggle_crosspoint_mute(1, 0);
    assert!(!state.feedback_report().has_loop);

    state.clear_all_routes();
    assert!(state.toggle_crosspoint(0, 2));
    assert!(state.toggle_crosspoint(2, 5));
    assert!(state.toggle_crosspoint(5, 0));
    let three_hop = state.feedback_report();
    assert!(three_hop.has_loop);
    assert_eq!(three_hop.loop_cell_count, 3);
    assert_eq!(state.clear_feedback_loops(), 3);
    assert_eq!(state.active_route_count(), 0);
}

#[test]
fn feedback_guard_blocks_loop_creation_and_sets_warning() {
    let mut state = RoutingMatrixState::empty();
    state.block_feedback_loops = true;
    assert!(state.toggle_crosspoint(0, 3));
    assert!(!state.toggle_crosspoint(3, 0));
    assert!(state.last_feedback_warning);
    assert!(!state.cells[3][0].active);
    assert!(!state.feedback_report().has_loop);

    assert!(!state.toggle_crosspoint(4, 4));
    assert!(state.last_feedback_warning);
    assert!(!state.cells[4][4].active);
}

#[test]
fn send_gain_sanitization_and_normalization_roundtrip() {
    assert_eq!(sanitize_gain_db(f32::NAN), MIN_SEND_GAIN_DB);
    assert_eq!(sanitize_gain_db(f32::INFINITY), MIN_SEND_GAIN_DB);
    assert_eq!(sanitize_gain_db(f32::NEG_INFINITY), MIN_SEND_GAIN_DB);
    assert_eq!(sanitize_gain_db(-120.0), MIN_SEND_GAIN_DB);
    assert_eq!(sanitize_gain_db(48.0), MAX_SEND_GAIN_DB);
    assert_eq!(sanitize_gain_db(DEFAULT_SEND_GAIN_DB), DEFAULT_SEND_GAIN_DB);

    let samples = [MIN_SEND_GAIN_DB, -24.0, -6.0, 0.0, 6.0, MAX_SEND_GAIN_DB];
    for db in samples {
        let norm = gain_db_to_normalized(db);
        assert!((0.0..=1.0).contains(&norm));
        let back = normalized_to_gain_db(norm);
        assert!((back - db).abs() < 0.01);
    }

    assert_eq!(normalized_to_gain_db(f32::NAN), MIN_SEND_GAIN_DB);
    assert_eq!(normalized_to_gain_db(2.5), MAX_SEND_GAIN_DB);
    assert_eq!(normalized_to_gain_db(-1.0), MIN_SEND_GAIN_DB);
}

#[test]
fn zero_and_invalid_viewports_are_safe() {
    let state = RoutingMatrixState::default();
    let invalid_sizes = [
        (0.0, 0.0),
        (-100.0, 400.0),
        (800.0, -50.0),
        (f32::NAN, 600.0),
        (960.0, f32::INFINITY),
    ];
    for (w, h) in invalid_sizes {
        let metrics = RoutingMatrixLayoutMetrics::new(w, h);
        assert!(!metrics.valid);
        let (cmds, stats) = build_routing_matrix_draw_commands(&state, DawThemeId::Dark, w, h);
        assert!(cmds.is_empty());
        assert_eq!(stats.primitive_count, 0);
        assert_eq!(
            hit_test_routing_matrix(&metrics, 10.0, 10.0),
            RoutingMatrixHitTarget::None
        );
    }
}

#[test]
fn hit_testing_and_pointer_interactions_cover_controls_and_reject_invalid_coords() {
    let mut state = RoutingMatrixState::empty();
    let metrics = RoutingMatrixLayoutMetrics::new(960.0, 620.0);
    assert!(metrics.valid);

    assert_eq!(
        hit_test_routing_matrix(&metrics, f32::NAN, 10.0),
        RoutingMatrixHitTarget::None
    );
    assert_eq!(
        hit_test_routing_matrix(&metrics, -5.0, 10.0),
        RoutingMatrixHitTarget::None
    );
    assert_eq!(
        hit_test_routing_matrix(&metrics, 1200.0, 10.0),
        RoutingMatrixHitTarget::None
    );

    let cell_rect = metrics.cell_rects[1][4];
    let cx = cell_rect.origin.x + cell_rect.size.x * 0.5;
    let cy = cell_rect.origin.y + cell_rect.size.y * 0.5;
    assert_eq!(
        apply_routing_matrix_pointer(&mut state, &metrics, cx, cy),
        RoutingMatrixHitTarget::Crosspoint { row: 1, col: 4 }
    );
    assert!(state.cells[1][4].active);
    assert_eq!(state.selected_row, 1);
    assert_eq!(state.selected_col, 4);

    let tap_rect = metrics.inspector_tap_rect;
    assert_eq!(
        apply_routing_matrix_pointer(
            &mut state,
            &metrics,
            tap_rect.origin.x + 8.0,
            tap_rect.origin.y + 8.0
        ),
        RoutingMatrixHitTarget::InspectorTapMode
    );
    assert_eq!(state.selected_cell().tap_mode, SendTapMode::PreFader);

    let row_rect = metrics.row_header_rects[1];
    assert_eq!(
        apply_routing_matrix_pointer(
            &mut state,
            &metrics,
            row_rect.origin.x + 8.0,
            row_rect.origin.y + 8.0
        ),
        RoutingMatrixHitTarget::RowHeader(1)
    );
    assert!(state.row_muted[1]);

    let slider_rect = metrics.gain_slider_rect;
    let hit = apply_routing_matrix_pointer(
        &mut state,
        &metrics,
        slider_rect.origin.x + slider_rect.size.x * 0.5,
        slider_rect.origin.y + slider_rect.size.y * 0.5,
    );
    assert!(matches!(hit, RoutingMatrixHitTarget::GainSlider(_)));
    assert!((state.selected_cell().gain_db - (-24.0)).abs() < 0.5);

    let inc_rect = metrics.gain_inc_rect;
    assert_eq!(
        apply_routing_matrix_pointer(
            &mut state,
            &metrics,
            inc_rect.origin.x + 6.0,
            inc_rect.origin.y + 6.0
        ),
        RoutingMatrixHitTarget::GainIncrement
    );
    assert!((state.selected_cell().gain_db - (-21.0)).abs() < 0.5);

    let dec_rect = metrics.gain_dec_rect;
    assert_eq!(
        apply_routing_matrix_pointer(
            &mut state,
            &metrics,
            dec_rect.origin.x + 6.0,
            dec_rect.origin.y + 6.0
        ),
        RoutingMatrixHitTarget::GainDecrement
    );
    assert!((state.selected_cell().gain_db - (-24.0)).abs() < 0.5);

    let preset_rect = metrics.preset_rect;
    assert_eq!(
        apply_routing_matrix_pointer(
            &mut state,
            &metrics,
            preset_rect.origin.x + 6.0,
            preset_rect.origin.y + 6.0
        ),
        RoutingMatrixHitTarget::PresetButton
    );
    assert!(state.active_route_count() >= MATRIX_DIM);
}

#[test]
fn ui_copy_catalog_is_non_empty_unique_and_pure_simplified_chinese() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for (idx, entry) in UI_COPY_CATALOG.iter().enumerate() {
        assert!(!entry.trim().is_empty());
        assert!(!entry.chars().any(|ch| ch.is_ascii_alphabetic()));
        for prev in &UI_COPY_CATALOG[..idx] {
            assert_ne!(prev, entry);
        }
    }
    assert_eq!(format_gain_db(-60.0), "-∞ dB");
    assert_eq!(format_gain_short(-60.0), "-∞");
    assert_eq!(format_active_routes_badge(8, MATRIX_CELL_COUNT), "连通 8/64");
    assert_eq!(format_loop_count_badge(0), "回路安全");
    assert_eq!(format_loop_count_badge(2), "反馈告警 2");
}
