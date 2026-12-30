use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use unbound_daw::views::routing_matrix_ui::copy::{
    COPY_BTN_CLEAR_ALL, COPY_BTN_CLEAR_LOOPS, COPY_BTN_PRESET, COPY_CELL_LOOP, COPY_CELL_MUTE,
    COPY_CELL_ON, COPY_DEFAULT_BUS_LABELS, COPY_FEEDBACK_ALERT, COPY_FEEDBACK_SAFE,
    COPY_GUARD_OFF, COPY_GUARD_ON, COPY_INSPECTOR_ACTIVE, COPY_INSPECTOR_INACTIVE,
    COPY_INSPECTOR_LOOP_BLOCKED, COPY_INSPECTOR_LOOP_OK, COPY_INSPECTOR_LOOP_WARN,
    COPY_PANEL_TITLE, COPY_TAP_POST, COPY_TAP_PRE, UI_COPY_CATALOG, format_active_routes_badge,
    format_gain_db, format_gain_short, format_loop_count_badge, format_selected_route_pair,
};
use unbound_daw::views::routing_matrix_ui::{
    DEFAULT_SEND_GAIN_DB, MATRIX_CELL_COUNT, MATRIX_DIM, MAX_SEND_GAIN_DB, MIN_SEND_GAIN_DB,
    ROUTING_MATRIX_MAX_PRIMITIVES, RoutingMatrixColors, RoutingMatrixHitTarget,
    RoutingMatrixLayoutMetrics, RoutingMatrixState, SEND_GAIN_STEP_DB, SendTapMode,
    apply_routing_matrix_pointer, build_routing_matrix_draw_commands, gain_db_to_normalized,
    hit_test_routing_matrix, normalized_to_gain_db, sanitize_gain_db,
};
use unbound_daw::views::studio_theme::contrast::{audit_theme_tokens, contrast_ratio};
use unbound_daw::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

const FORBIDDEN_LEAK_TERMS: [&str; 9] = [
    "PR #",
    "Issue #",
    "ADR-",
    "crates/",
    "src/",
    ".rs",
    "TODO",
    "FIXME",
    "AUDIOROUTE-",
];

fn center_of(rect: Rect) -> (f32, f32) {
    (
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    )
}

fn rect_is_finite_and_non_negative(rect: Rect) -> bool {
    rect.origin.x.is_finite()
        && rect.origin.y.is_finite()
        && rect.size.x.is_finite()
        && rect.size.y.is_finite()
        && rect.size.x >= 0.0
        && rect.size.y >= 0.0
}

fn is_non_simplified_or_latin(entry: &str) -> bool {
    entry.chars().any(|ch| ch.is_ascii_alphabetic())
}

fn assert_no_leaked_dev_copy(text: &str) {
    for term in FORBIDDEN_LEAK_TERMS {
        assert!(!text.contains(term), "leaked dev term {term} in {text}");
    }
}

fn assert_commands_finite_and_clean(commands: &[Draw2dCommand]) {
    for cmd in commands {
        match cmd {
            Draw2dCommand::Rect { rect, .. } | Draw2dCommand::RoundedRect { rect, .. } => {
                assert!(rect_is_finite_and_non_negative(*rect));
            }
            Draw2dCommand::Text { bounds, text, .. } => {
                assert!(rect_is_finite_and_non_negative(*bounds));
                assert!(!text.trim().is_empty());
                assert_no_leaked_dev_copy(text);
            }
            Draw2dCommand::Line { start, end, .. } => {
                assert!(start.x.is_finite() && start.y.is_finite());
                assert!(end.x.is_finite() && end.y.is_finite());
            }
            _ => {}
        }
    }
}

fn collect_rendered_texts(commands: &[Draw2dCommand]) -> Vec<&str> {
    let mut texts = Vec::new();
    for cmd in commands {
        if let Draw2dCommand::Text { text, .. } = cmd {
            texts.push(text.as_str());
        }
    }
    texts
}

#[test]
fn invalid_viewports_and_non_finite_coordinates_are_immune() {
    let invalid_sizes = [
        (0.0, 0.0),
        (0.0, 620.0),
        (960.0, 0.0),
        (-120.0, 480.0),
        (960.0, -40.0),
        (f32::NAN, 620.0),
        (960.0, f32::NAN),
        (f32::INFINITY, 620.0),
        (960.0, f32::INFINITY),
        (f32::NEG_INFINITY, 620.0),
        (960.0, f32::NEG_INFINITY),
    ];

    let mut state = RoutingMatrixState::default();
    let baseline = state;

    for (w, h) in invalid_sizes {
        let metrics = RoutingMatrixLayoutMetrics::new(w, h);
        assert!(!metrics.valid);
        assert_eq!(
            hit_test_routing_matrix(&metrics, 16.0, 16.0),
            RoutingMatrixHitTarget::None
        );
        assert_eq!(
            apply_routing_matrix_pointer(&mut state, &metrics, 16.0, 16.0),
            RoutingMatrixHitTarget::None
        );
        assert_eq!(state, baseline);

        for theme_id in DawThemeId::ALL {
            let (cmds, stats) = build_routing_matrix_draw_commands(&state, theme_id, w, h);
            assert!(cmds.is_empty());
            assert_eq!(stats.theme_id, theme_id);
            assert_eq!(stats.primitive_count, 0);
            assert_eq!(stats.active_routes, state.active_route_count());
        }
    }

    let valid_metrics = RoutingMatrixLayoutMetrics::new(960.0, 620.0);
    assert!(valid_metrics.valid);

    let bad_coords = [
        (f32::NAN, 100.0),
        (100.0, f32::NAN),
        (f32::NAN, f32::NAN),
        (f32::INFINITY, 100.0),
        (100.0, f32::INFINITY),
        (f32::NEG_INFINITY, 100.0),
        (100.0, f32::NEG_INFINITY),
        (-0.5, 10.0),
        (10.0, -0.5),
        (valid_metrics.width + 1.0, 10.0),
        (10.0, valid_metrics.height + 1.0),
        (f32::MAX, f32::MAX),
        (f32::MIN, f32::MIN),
    ];

    for (x, y) in bad_coords {
        assert_eq!(
            hit_test_routing_matrix(&valid_metrics, x, y),
            RoutingMatrixHitTarget::None
        );
        assert_eq!(
            apply_routing_matrix_pointer(&mut state, &valid_metrics, x, y),
            RoutingMatrixHitTarget::None
        );
        assert_eq!(state, baseline);
    }
}

#[test]
fn hit_testing_covers_every_crosspoint_header_and_inspector_control() {
    let metrics = RoutingMatrixLayoutMetrics::new(960.0, 620.0);
    assert!(metrics.valid);

    for (rect, expected) in [
        (
            metrics.feedback_led_rect,
            RoutingMatrixHitTarget::FeedbackLed,
        ),
        (
            metrics.guard_toggle_rect,
            RoutingMatrixHitTarget::FeedbackGuardToggle,
        ),
        (
            metrics.clear_loops_rect,
            RoutingMatrixHitTarget::ClearLoopsButton,
        ),
        (metrics.preset_rect, RoutingMatrixHitTarget::PresetButton),
        (
            metrics.clear_all_rect,
            RoutingMatrixHitTarget::ClearAllButton,
        ),
        (
            metrics.inspector_toggle_rect,
            RoutingMatrixHitTarget::InspectorToggleActive,
        ),
        (
            metrics.inspector_tap_rect,
            RoutingMatrixHitTarget::InspectorTapMode,
        ),
        (
            metrics.inspector_mute_rect,
            RoutingMatrixHitTarget::InspectorMute,
        ),
        (metrics.gain_dec_rect, RoutingMatrixHitTarget::GainDecrement),
        (metrics.gain_inc_rect, RoutingMatrixHitTarget::GainIncrement),
    ] {
        assert!(rect_is_finite_and_non_negative(rect));
        let (x, y) = center_of(rect);
        assert_eq!(hit_test_routing_matrix(&metrics, x, y), expected);
    }

    for idx in 0..MATRIX_DIM {
        let (rx, ry) = center_of(metrics.row_header_rects[idx]);
        assert_eq!(
            hit_test_routing_matrix(&metrics, rx, ry),
            RoutingMatrixHitTarget::RowHeader(idx)
        );
        let (cx, cy) = center_of(metrics.col_header_rects[idx]);
        assert_eq!(
            hit_test_routing_matrix(&metrics, cx, cy),
            RoutingMatrixHitTarget::ColHeader(idx)
        );
    }

    for row in 0..MATRIX_DIM {
        for col in 0..MATRIX_DIM {
            let rect = metrics.cell_rects[row][col];
            assert!(rect.size.x > 0.0 && rect.size.y > 0.0);
            let (x, y) = center_of(rect);
            assert_eq!(
                hit_test_routing_matrix(&metrics, x, y),
                RoutingMatrixHitTarget::Crosspoint { row, col }
            );
        }
    }

    let slider = metrics.gain_slider_rect;
    for frac in [0.0_f32, 0.25, 0.5, 0.75, 1.0] {
        let sx = slider.origin.x + slider.size.x * frac;
        let sy = slider.origin.y + slider.size.y * 0.5;
        let hit = hit_test_routing_matrix(&metrics, sx, sy);
        if let RoutingMatrixHitTarget::GainSlider(norm) = hit {
            assert!((norm - frac).abs() < 0.001);
        } else {
            assert!(matches!(hit, RoutingMatrixHitTarget::GainSlider(_)));
        }
    }
}

#[test]
fn pointer_interactions_drive_matrix_state_feedback_guard_and_gain_controls() {
    let mut state = RoutingMatrixState::empty();
    let metrics = RoutingMatrixLayoutMetrics::new(960.0, 620.0);
    assert!(metrics.valid);

    let (c01_x, c01_y) = center_of(metrics.cell_rects[0][1]);
    assert_eq!(
        apply_routing_matrix_pointer(&mut state, &metrics, c01_x, c01_y),
        RoutingMatrixHitTarget::Crosspoint { row: 0, col: 1 }
    );
    assert!(state.cells[0][1].active);
    assert_eq!(state.selected_row, 0);
    assert_eq!(state.selected_col, 1);

    let (c10_x, c10_y) = center_of(metrics.cell_rects[1][0]);
    assert_eq!(
        apply_routing_matrix_pointer(&mut state, &metrics, c10_x, c10_y),
        RoutingMatrixHitTarget::Crosspoint { row: 1, col: 0 }
    );
    assert!(!state.cells[1][0].active);
    assert!(state.last_feedback_warning);
    assert!(!state.feedback_report().has_loop);

    let (guard_x, guard_y) = center_of(metrics.guard_toggle_rect);
    assert_eq!(
        apply_routing_matrix_pointer(&mut state, &metrics, guard_x, guard_y),
        RoutingMatrixHitTarget::FeedbackGuardToggle
    );
    assert!(!state.block_feedback_loops);

    assert_eq!(
        apply_routing_matrix_pointer(&mut state, &metrics, c10_x, c10_y),
        RoutingMatrixHitTarget::Crosspoint { row: 1, col: 0 }
    );
    assert!(state.cells[1][0].active);
    assert!(state.feedback_report().has_loop);
    assert_eq!(state.feedback_report().loop_cell_count, 2);

    let (led_x, led_y) = center_of(metrics.feedback_led_rect);
    assert_eq!(
        apply_routing_matrix_pointer(&mut state, &metrics, led_x, led_y),
        RoutingMatrixHitTarget::FeedbackLed
    );
    assert!(state.last_feedback_warning);

    let (clear_loops_x, clear_loops_y) = center_of(metrics.clear_loops_rect);
    assert_eq!(
        apply_routing_matrix_pointer(&mut state, &metrics, clear_loops_x, clear_loops_y),
        RoutingMatrixHitTarget::ClearLoopsButton
    );
    assert!(!state.feedback_report().has_loop);
    assert_eq!(state.active_route_count(), 0);

    let (toggle_x, toggle_y) = center_of(metrics.inspector_toggle_rect);
    assert_eq!(
        apply_routing_matrix_pointer(&mut state, &metrics, toggle_x, toggle_y),
        RoutingMatrixHitTarget::InspectorToggleActive
    );
    assert!(state.selected_cell().active);

    let (tap_x, tap_y) = center_of(metrics.inspector_tap_rect);
    assert_eq!(
        apply_routing_matrix_pointer(&mut state, &metrics, tap_x, tap_y),
        RoutingMatrixHitTarget::InspectorTapMode
    );
    assert_eq!(state.selected_cell().tap_mode, SendTapMode::PreFader);

    let (mute_x, mute_y) = center_of(metrics.inspector_mute_rect);
    assert_eq!(
        apply_routing_matrix_pointer(&mut state, &metrics, mute_x, mute_y),
        RoutingMatrixHitTarget::InspectorMute
    );
    assert!(state.selected_cell().muted);

    let (rh_x, rh_y) = center_of(metrics.row_header_rects[1]);
    assert_eq!(
        apply_routing_matrix_pointer(&mut state, &metrics, rh_x, rh_y),
        RoutingMatrixHitTarget::RowHeader(1)
    );
    assert!(state.row_muted[1]);

    let (ch_x, ch_y) = center_of(metrics.col_header_rects[0]);
    assert_eq!(
        apply_routing_matrix_pointer(&mut state, &metrics, ch_x, ch_y),
        RoutingMatrixHitTarget::ColHeader(0)
    );
    assert!(state.col_muted[0]);

    let slider = metrics.gain_slider_rect;
    let right_x = slider.origin.x + slider.size.x;
    let mid_y = slider.origin.y + slider.size.y * 0.5;
    let hit = apply_routing_matrix_pointer(&mut state, &metrics, right_x, mid_y);
    assert!(matches!(hit, RoutingMatrixHitTarget::GainSlider(_)));
    assert!((state.selected_cell().gain_db - MAX_SEND_GAIN_DB).abs() < 0.01);

    let (dec_x, dec_y) = center_of(metrics.gain_dec_rect);
    assert_eq!(
        apply_routing_matrix_pointer(&mut state, &metrics, dec_x, dec_y),
        RoutingMatrixHitTarget::GainDecrement
    );
    assert!((state.selected_cell().gain_db - (MAX_SEND_GAIN_DB - SEND_GAIN_STEP_DB)).abs() < 0.01);

    let (inc_x, inc_y) = center_of(metrics.gain_inc_rect);
    assert_eq!(
        apply_routing_matrix_pointer(&mut state, &metrics, inc_x, inc_y),
        RoutingMatrixHitTarget::GainIncrement
    );
    assert!((state.selected_cell().gain_db - MAX_SEND_GAIN_DB).abs() < 0.01);

    let before_nan = state.selected_cell().gain_db;
    state.nudge_selected_gain_db(f32::NAN);
    state.nudge_selected_gain_db(f32::INFINITY);
    state.nudge_selected_gain_db(f32::NEG_INFINITY);
    assert_eq!(state.selected_cell().gain_db, before_nan);

    let (preset_x, preset_y) = center_of(metrics.preset_rect);
    assert_eq!(
        apply_routing_matrix_pointer(&mut state, &metrics, preset_x, preset_y),
        RoutingMatrixHitTarget::PresetButton
    );
    assert!(state.active_route_count() >= MATRIX_DIM);

    let (clear_all_x, clear_all_y) = center_of(metrics.clear_all_rect);
    assert_eq!(
        apply_routing_matrix_pointer(&mut state, &metrics, clear_all_x, clear_all_y),
        RoutingMatrixHitTarget::ClearAllButton
    );
    assert_eq!(state.active_route_count(), 0);
}

#[test]
fn gain_sanitization_and_normalization_handle_bounds_and_non_finite() {
    assert_eq!(sanitize_gain_db(f32::NAN), MIN_SEND_GAIN_DB);
    assert_eq!(sanitize_gain_db(f32::INFINITY), MIN_SEND_GAIN_DB);
    assert_eq!(sanitize_gain_db(f32::NEG_INFINITY), MIN_SEND_GAIN_DB);
    assert_eq!(sanitize_gain_db(-99.0), MIN_SEND_GAIN_DB);
    assert_eq!(sanitize_gain_db(36.0), MAX_SEND_GAIN_DB);
    assert_eq!(sanitize_gain_db(DEFAULT_SEND_GAIN_DB), DEFAULT_SEND_GAIN_DB);

    assert_eq!(normalized_to_gain_db(f32::NAN), MIN_SEND_GAIN_DB);
    assert_eq!(normalized_to_gain_db(f32::INFINITY), MIN_SEND_GAIN_DB);
    assert_eq!(normalized_to_gain_db(f32::NEG_INFINITY), MIN_SEND_GAIN_DB);
    assert_eq!(normalized_to_gain_db(-0.25), MIN_SEND_GAIN_DB);
    assert_eq!(normalized_to_gain_db(1.75), MAX_SEND_GAIN_DB);

    for db in [MIN_SEND_GAIN_DB, -36.0, -18.0, -6.0, 0.0, 6.0, MAX_SEND_GAIN_DB] {
        let norm = gain_db_to_normalized(db);
        assert!((0.0..=1.0).contains(&norm));
        let restored = normalized_to_gain_db(norm);
        assert!((restored - db).abs() < 0.01);
    }
}

#[test]
fn all_four_themes_map_ssot_tokens_pass_contrast_and_render_within_budget() {
    let default_state = RoutingMatrixState::default();
    let mut loop_state = RoutingMatrixState::empty();
    loop_state.block_feedback_loops = false;
    assert!(loop_state.toggle_crosspoint(0, 2));
    assert!(loop_state.toggle_crosspoint(2, 5));
    assert!(loop_state.toggle_crosspoint(5, 0));
    assert!(loop_state.feedback_report().has_loop);
    assert_eq!(loop_state.feedback_report().loop_cell_count, 3);

    for theme_id in DawThemeId::ALL {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let audit = audit_theme_tokens(&tokens);
        assert!(audit.all_passed());

        let colors = RoutingMatrixColors::for_theme(theme_id);
        assert_eq!(colors.theme_id, theme_id);
        assert_eq!(colors.canvas_bg, tokens.surface.canvas);
        assert_eq!(colors.panel_bg, tokens.surface.panel);
        assert_eq!(colors.card_bg, tokens.surface.card);
        assert_eq!(colors.overlay_bg, tokens.surface.overlay);
        assert_eq!(colors.border_subtle, tokens.border.subtle);
        assert_eq!(colors.border_strong, tokens.border.strong);
        assert_eq!(colors.control_border, tokens.border.control_border);
        assert_eq!(colors.divider, tokens.border.divider);
        assert_eq!(colors.focus_ring, tokens.border.focus_ring);
        assert_eq!(colors.text_primary, tokens.text.primary);
        assert_eq!(colors.text_secondary, tokens.text.secondary);
        assert_eq!(colors.text_disabled, tokens.text.disabled);
        assert_eq!(colors.text_on_accent, tokens.text.on_accent);
        assert_eq!(colors.accent_primary, tokens.accent.primary);
        assert_eq!(colors.accent_hover, tokens.accent.hover);
        assert_eq!(colors.accent_soft, tokens.accent.soft);
        assert_eq!(colors.accent_selection_fill, tokens.accent.selection_fill);
        assert_eq!(
            colors.accent_selection_border,
            tokens.accent.selection_border
        );
        assert_eq!(colors.meter_track, tokens.acoustic_meter.track_bg);
        assert_eq!(
            colors.meter_segment_off,
            tokens.acoustic_meter.segment_off
        );
        assert_eq!(colors.meter_green, tokens.acoustic_meter.green);
        assert_eq!(colors.meter_yellow, tokens.acoustic_meter.yellow);
        assert_eq!(colors.meter_red, tokens.acoustic_meter.red);
        assert_eq!(colors.meter_clip, tokens.acoustic_meter.clip);
        assert_eq!(colors.meter_peak_hold, tokens.acoustic_meter.peak_hold);
        assert_eq!(colors.status_success, tokens.status.success);
        assert_eq!(colors.status_success_soft, tokens.status.success_soft);
        assert_eq!(colors.status_warning, tokens.status.warning);
        assert_eq!(colors.status_warning_soft, tokens.status.warning_soft);
        assert_eq!(colors.status_error, tokens.status.error);
        assert_eq!(colors.status_error_soft, tokens.status.error_soft);
        assert_eq!(colors.lcd_bg, tokens.lcd.background);
        assert_eq!(colors.lcd_border, tokens.lcd.border);
        assert_eq!(colors.lcd_digits, tokens.lcd.primary_digits);
        assert_eq!(colors.lcd_label, tokens.lcd.secondary_label);

        assert!(
            contrast_ratio(colors.text_primary, colors.panel_bg)
                >= theme_id.min_body_contrast_ratio()
        );
        assert!(
            contrast_ratio(colors.text_primary, colors.card_bg)
                >= theme_id.min_body_contrast_ratio()
        );

        assert_eq!(colors.gain_color(f32::NAN), colors.meter_green);
        assert_eq!(colors.gain_color(-24.0), colors.meter_green);
        assert_eq!(colors.gain_color(-10.0), colors.accent_primary);
        assert_eq!(colors.gain_color(-1.0), colors.meter_yellow);
        assert_eq!(colors.gain_color(3.0), colors.meter_red);
        assert_eq!(colors.gain_color(9.0), colors.meter_clip);

        let (cmds, stats) =
            build_routing_matrix_draw_commands(&default_state, theme_id, 960.0, 620.0);
        assert!(!cmds.is_empty());
        assert_eq!(stats.theme_id, theme_id);
        assert_eq!(stats.primitive_count, cmds.len());
        assert!(stats.primitive_count <= ROUTING_MATRIX_MAX_PRIMITIVES);
        assert_eq!(stats.active_routes, default_state.active_route_count());
        assert_eq!(stats.loop_cells, 0);
        assert!(!stats.has_feedback_loop);
        assert_commands_finite_and_clean(&cmds);

        let default_texts = collect_rendered_texts(&cmds);
        assert!(default_texts.contains(&COPY_PANEL_TITLE));
        assert!(default_texts.contains(&COPY_FEEDBACK_SAFE));
        assert!(default_texts.contains(&COPY_GUARD_ON));
        assert!(default_texts.contains(&COPY_BTN_CLEAR_LOOPS));
        assert!(default_texts.contains(&COPY_BTN_PRESET));
        assert!(default_texts.contains(&COPY_BTN_CLEAR_ALL));
        assert!(default_texts.contains(&COPY_INSPECTOR_LOOP_OK));

        let (loop_cmds, loop_stats) =
            build_routing_matrix_draw_commands(&loop_state, theme_id, 960.0, 620.0);
        assert!(!loop_cmds.is_empty());
        assert_eq!(loop_stats.theme_id, theme_id);
        assert_eq!(loop_stats.primitive_count, loop_cmds.len());
        assert!(loop_stats.primitive_count <= ROUTING_MATRIX_MAX_PRIMITIVES);
        assert!(loop_stats.has_feedback_loop);
        assert_eq!(loop_stats.loop_cells, 3);
        assert_commands_finite_and_clean(&loop_cmds);

        let loop_texts = collect_rendered_texts(&loop_cmds);
        assert!(loop_texts.contains(&COPY_GUARD_OFF));
        assert!(loop_texts.contains(&COPY_INSPECTOR_LOOP_WARN));
    }
}

#[test]
fn pure_simplified_chinese_copy_catalog_and_formatters_are_clean() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let mut seen = BTreeSet::new();
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(!is_non_simplified_or_latin(entry));
        assert_no_leaked_dev_copy(entry);
        assert!(seen.insert(*entry));
    }

    assert_eq!(COPY_DEFAULT_BUS_LABELS.len(), MATRIX_DIM);
    for label in COPY_DEFAULT_BUS_LABELS {
        assert!(seen.contains(label));
    }

    for token in [
        COPY_CELL_ON,
        COPY_CELL_MUTE,
        COPY_CELL_LOOP,
        COPY_TAP_PRE,
        COPY_TAP_POST,
        COPY_INSPECTOR_ACTIVE,
        COPY_INSPECTOR_INACTIVE,
        COPY_INSPECTOR_LOOP_BLOCKED,
        COPY_FEEDBACK_ALERT,
    ] {
        assert!(seen.contains(token));
    }

    assert_eq!(format_gain_db(-60.0), "-∞ dB");
    assert_eq!(format_gain_db(f32::NAN), "-∞ dB");
    assert_eq!(format_gain_db(f32::INFINITY), "-∞ dB");
    assert_eq!(format_gain_db(0.0), "+0.0 dB");
    assert_eq!(format_gain_db(-6.5), "-6.5 dB");
    assert_eq!(format_gain_short(-60.0), "-∞");
    assert_eq!(format_gain_short(f32::NAN), "-∞");
    assert_eq!(format_gain_short(6.0), "+6");
    assert_eq!(
        format_active_routes_badge(8, MATRIX_CELL_COUNT),
        "连通 8/64"
    );
    assert_eq!(format_loop_count_badge(0), "回路安全");
    assert_eq!(format_loop_count_badge(3), "反馈告警 3");
    assert_eq!(
        format_selected_route_pair(COPY_DEFAULT_BUS_LABELS[0], COPY_DEFAULT_BUS_LABELS[4]),
        "主唱总线 → 混响发送"
    );
}

#[test]
fn routing_matrix_source_files_respect_static_redlines() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mod_path = manifest_dir.join("src/views/routing_matrix_ui/mod.rs");
    let copy_path = manifest_dir.join("src/views/routing_matrix_ui/copy.rs");

    let banned_tokens = [
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("Draw2dColor", "::", "Rgba"),
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("*", "/"),
    ];

    for path in [mod_path, copy_path] {
        let content = fs::read_to_string(&path);
        assert!(content.is_ok());
        if let Ok(source) = content {
            for token in banned_tokens {
                assert!(!source.contains(token));
            }
        }
    }
}
