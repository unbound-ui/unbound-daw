use std::collections::BTreeSet;

use unbound_daw::views::acoustic_calibration_ui::copy::{
    COPY_BYPASS_OFF, COPY_BYPASS_ON, COPY_CURVE_SECTION, COPY_DELAY_MS, COPY_EMPTY_CURVE,
    COPY_EMPTY_POINTS, COPY_FREQ_HIGH, COPY_FREQ_LOW, COPY_FREQ_MID_HIGH, COPY_FREQ_MID_LOW,
    COPY_GAIN_BOTTOM, COPY_GAIN_TOP, COPY_GAIN_ZERO, COPY_LEGEND_CORRECTION, COPY_LEGEND_TARGET,
    COPY_PHASE_DEG, COPY_POLARITY_INVERTED, COPY_POLARITY_LABEL, COPY_POLARITY_NORMAL,
    COPY_ROW_NAME, COPY_SUMMARY_BYPASS, COPY_SUMMARY_READY, COPY_TAB_PHASE, COPY_TAB_POINTS,
    COPY_TABLE_SECTION_PHASE, COPY_TABLE_SECTION_POINTS, COPY_TITLE, COPY_WEIGHT_LABEL,
    format_delay_readout, format_footer_metrics, format_phase_readout, format_selected_summary,
    format_smoothing_badge, format_target_badge, format_weight_readout,
};
use unbound_daw::views::acoustic_calibration_ui::{
    AcousticCalibrationColors, AcousticCalibrationConsoleView, ConsoleLayoutMetrics,
    Draw2dPrimitiveCount, KEY_ACOUSTIC_CAL_CANVAS, KEY_ACOUSTIC_CAL_ROOT,
    MAX_CONSOLE_CURVE_POINTS, MAX_CONSOLE_ROWS, MAX_FOOTER_PRIMITIVES, MAX_HEADER_PRIMITIVES,
    MAX_PHASE_TABLE_PRIMITIVES, MAX_POINTS_LIST_PRIMITIVES, MAX_RESPONSE_CURVE_PRIMITIVES,
    MAX_ROOM_CONSOLE_PRIMITIVES, RoomCalibrationConsoleRow, RoomCalibrationConsoleState,
    RoomCalibrationIntent, RoomConsoleTab, UI_COPY_CATALOG, build_room_console_scene,
    render_room_console_commands,
};
use unbound_daw::views::studio_theme::ssot::DawThemeId;
use unbound_ui::math::Rect;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

fn has_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
}

fn rect_is_valid(rect: Rect) -> bool {
    rect.origin.x.is_finite()
        && rect.origin.y.is_finite()
        && rect.size.x.is_finite()
        && rect.size.y.is_finite()
        && rect.origin.x >= 0.0
        && rect.origin.y >= 0.0
        && rect.size.x > 0.0
        && rect.size.y > 0.0
}

fn assert_all_commands_finite(commands: &[Draw2dCommand]) {
    for cmd in commands {
        match cmd {
            Draw2dCommand::Rect { rect, .. } | Draw2dCommand::RoundedRect { rect, .. } => {
                assert!(rect_is_valid(*rect));
            }
            Draw2dCommand::Text { bounds, .. } => {
                assert!(rect_is_valid(*bounds));
            }
            Draw2dCommand::Line { start, end, .. } => {
                assert!(start.x.is_finite() && start.y.is_finite());
                assert!(end.x.is_finite() && end.y.is_finite());
            }
            Draw2dCommand::Polyline { points, .. } => {
                for point in points {
                    assert!(point.x.is_finite() && point.y.is_finite());
                }
            }
            Draw2dCommand::Circle { center, radius, .. } => {
                assert!(center.x.is_finite() && center.y.is_finite());
                assert!(radius.is_finite() && *radius > 0.0);
            }
            _ => {}
        }
    }
}

fn full_load_state(tab: RoomConsoleTab) -> RoomCalibrationConsoleState {
    let rows = (0..24)
        .map(|idx| RoomCalibrationConsoleRow {
            id: format!("cal_row_{idx}"),
            label: format!("校准测点 {idx}"),
            delay_ms: f64::from(idx) * 1.15,
            phase_deg: f64::from(idx) * 15.0 - 175.0,
            weight: 1.0 - f64::from(idx) * 0.035,
            polarity_inverted: idx % 2 == 1,
        })
        .collect();
    let curve_points_db = (0..180)
        .map(|idx| {
            let t = idx as f32 / 179.0;
            let freq = 20.0 * 1000.0_f32.powf(t);
            let db = (t * std::f32::consts::TAU * 2.0).sin() * 8.0;
            (freq, db)
        })
        .collect();
    RoomCalibrationConsoleState {
        active_tab: tab,
        selected_index: 3,
        bypass: false,
        target_name: "近场监听目标".to_string(),
        smoothing_label: "1/6 倍频程".to_string(),
        rows,
        curve_points_db,
    }
}

fn empty_state(tab: RoomConsoleTab, bypass: bool) -> RoomCalibrationConsoleState {
    RoomCalibrationConsoleState {
        active_tab: tab,
        selected_index: 8,
        bypass,
        target_name: "默认参考".to_string(),
        smoothing_label: "无平滑".to_string(),
        rows: Vec::new(),
        curve_points_db: Vec::new(),
    }
}

#[test]
fn stable_keys_are_nonzero_and_distinct() {
    assert_ne!(KEY_ACOUSTIC_CAL_ROOT, 0);
    assert_ne!(KEY_ACOUSTIC_CAL_CANVAS, 0);
    assert_ne!(KEY_ACOUSTIC_CAL_ROOT, KEY_ACOUSTIC_CAL_CANVAS);
}

#[test]
fn all_four_themes_bridge_distinct_palettes_and_root_fills() {
    let state = RoomCalibrationConsoleState::default_demo();
    let mut canvas_bgs = Vec::new();
    let mut root_fills = BTreeSet::new();

    for theme_id in DawThemeId::ALL {
        let colors = AcousticCalibrationColors::for_theme(theme_id);
        assert_eq!(colors.theme_id, theme_id);
        assert_eq!(
            AcousticCalibrationColors::none(),
            Draw2dColor::Token(Token::NONE)
        );

        let (cmds, tokens, count) = render_room_console_commands(&state, theme_id, 1280.0, 720.0);
        assert_eq!(tokens.id, theme_id);
        assert!(!cmds.is_empty());
        assert_eq!(cmds.len(), count.total);
        assert!(count.within_budget());
        assert_all_commands_finite(&cmds);

        let first = cmds.first();
        assert!(first.is_some());
        if let Some(Draw2dCommand::RoundedRect { fill, .. }) = first {
            assert_eq!(*fill, AcousticCalibrationColors::draw2d(colors.canvas_bg));
            root_fills.insert(format!("{fill:?}"));
        }

        assert!(!canvas_bgs.contains(&colors.canvas_bg));
        canvas_bgs.push(colors.canvas_bg);
    }

    assert_eq!(canvas_bgs.len(), 4);
    assert_eq!(root_fills.len(), 4);
}

#[test]
fn four_themes_times_two_tabs_across_viewports_stay_within_budget() {
    let viewports = [
        (320.0_f32, 240.0_f32),
        (640.0_f32, 480.0_f32),
        (819.0_f32, 600.0_f32),
        (820.0_f32, 600.0_f32),
        (1280.0_f32, 720.0_f32),
        (1920.0_f32, 1080.0_f32),
    ];

    for theme_id in DawThemeId::ALL {
        for tab in RoomConsoleTab::ALL {
            let state = full_load_state(tab);
            let table_cap = match tab {
                RoomConsoleTab::MeasurementPoints => MAX_POINTS_LIST_PRIMITIVES,
                RoomConsoleTab::ListenerPhase => MAX_PHASE_TABLE_PRIMITIVES,
            };

            for (width, height) in viewports {
                let mut cmds = Vec::new();
                let breakdown = AcousticCalibrationConsoleView::render_with_breakdown(
                    &mut cmds, width, height, theme_id, &state,
                );
                assert!(breakdown.header <= MAX_HEADER_PRIMITIVES);
                assert!(breakdown.table <= table_cap);
                assert!(breakdown.curve <= MAX_RESPONSE_CURVE_PRIMITIVES);
                assert!(breakdown.footer <= MAX_FOOTER_PRIMITIVES);
                assert!(breakdown.total <= MAX_ROOM_CONSOLE_PRIMITIVES);
                assert_eq!(cmds.len(), breakdown.total);
                assert!(Draw2dPrimitiveCount::new(breakdown.total).within_budget());
                assert_all_commands_finite(&cmds);
            }
        }
    }
}

#[test]
fn degenerate_and_non_finite_viewports_sanitize_safely() {
    let state = RoomCalibrationConsoleState::default_demo();
    let degenerate_cases = [
        (0.0_f32, 0.0_f32),
        (-640.0_f32, -480.0_f32),
        (f32::NAN, 720.0_f32),
        (1280.0_f32, f32::INFINITY),
        (f32::NEG_INFINITY, f32::NAN),
    ];

    for (width, height) in degenerate_cases {
        let layout = ConsoleLayoutMetrics::compute(width, height);
        for rect in [
            layout.root_rect,
            layout.header_rect,
            layout.tab_points_rect,
            layout.tab_phase_rect,
            layout.table_card_rect,
            layout.table_body_rect,
            layout.curve_card_rect,
            layout.curve_plot_rect,
            layout.footer_rect,
            layout.bypass_button_rect,
        ] {
            assert!(rect_is_valid(rect));
        }

        let (cmds, _, count) =
            render_room_console_commands(&state, DawThemeId::Dark, width, height);
        assert!(count.within_budget());
        assert_all_commands_finite(&cmds);
    }
}

#[test]
fn layout_switches_between_stacked_and_side_by_side_at_breakpoint() {
    let narrow = ConsoleLayoutMetrics::compute(819.0, 720.0);
    assert_eq!(narrow.table_card_rect.origin.x, narrow.curve_card_rect.origin.x);
    assert!(narrow.curve_card_rect.origin.y > narrow.table_card_rect.origin.y);

    let wide = ConsoleLayoutMetrics::compute(820.0, 720.0);
    assert_eq!(wide.table_card_rect.origin.y, wide.curve_card_rect.origin.y);
    assert!(wide.curve_card_rect.origin.x > wide.table_card_rect.origin.x);
}

#[test]
fn layout_projections_are_monotonic_and_handle_non_finite_inputs() {
    let layout = ConsoleLayoutMetrics::compute(1280.0, 720.0);
    let x_low = layout.freq_to_x(20.0);
    let x_mid_low = layout.freq_to_x(200.0);
    let x_mid_high = layout.freq_to_x(2000.0);
    let x_high = layout.freq_to_x(20_000.0);
    assert!(x_low < x_mid_low);
    assert!(x_mid_low < x_mid_high);
    assert!(x_mid_high < x_high);
    assert_eq!(layout.freq_to_x(f32::NAN), x_low);
    assert_eq!(layout.freq_to_x(-10.0), x_low);
    assert_eq!(layout.freq_to_x(40_000.0), x_high);

    let y_top = layout.db_to_y(9.0);
    let y_zero = layout.db_to_y(0.0);
    let y_bottom = layout.db_to_y(-18.0);
    assert!(y_top < y_zero);
    assert!(y_zero < y_bottom);
    assert_eq!(layout.db_to_y(f32::INFINITY), y_zero);
    assert_eq!(layout.db_to_y(f32::NAN), y_zero);
    assert_eq!(layout.db_to_y(30.0), y_top);
    assert_eq!(layout.db_to_y(-60.0), y_bottom);
}

#[test]
fn rendering_preserves_existing_command_buffer_prefix() {
    let state = RoomCalibrationConsoleState::default_demo();
    let sentinel_rect = Rect::new(1.0, 2.0, 3.0, 4.0);
    let mut cmds = vec![Draw2dCommand::RoundedRect {
        rect: sentinel_rect,
        radii: [0.0; 4],
        fill: AcousticCalibrationColors::none(),
        stroke: AcousticCalibrationColors::none(),
        stroke_width: 0.0,
        opacity: 1.0,
    }];

    let breakdown = AcousticCalibrationConsoleView::render_with_breakdown(
        &mut cmds,
        1280.0,
        720.0,
        DawThemeId::WarmAnalog,
        &state,
    );

    assert_eq!(cmds.len(), 1 + breakdown.total);
    assert!(breakdown.total <= MAX_ROOM_CONSOLE_PRIMITIVES);
    let kept = matches!(
        cmds.first(),
        Some(Draw2dCommand::RoundedRect { rect, .. }) if *rect == sentinel_rect
    );
    assert!(kept);
}

#[test]
fn calibration_mode_tab_selection_bypass_and_polarity_transitions() {
    let mut state = RoomCalibrationConsoleState::default_demo();
    assert_eq!(state.active_tab, RoomConsoleTab::MeasurementPoints);
    assert!(!state.bypass);

    let (points_labels, _, points_count) =
        build_room_console_scene(&state, DawThemeId::Dark, 1280.0, 720.0);
    assert!(points_count.within_budget());
    assert!(points_labels.iter().any(|s| s == COPY_TABLE_SECTION_POINTS));
    assert!(!points_labels.iter().any(|s| s == COPY_TABLE_SECTION_PHASE));
    assert!(points_labels.iter().any(|s| s == COPY_BYPASS_OFF));

    state.apply_intent(&RoomCalibrationIntent::SetTab(
        RoomConsoleTab::ListenerPhase,
    ));
    assert_eq!(state.active_tab, RoomConsoleTab::ListenerPhase);
    let (phase_labels, _, phase_count) =
        build_room_console_scene(&state, DawThemeId::Dark, 1280.0, 720.0);
    assert!(phase_count.within_budget());
    assert!(phase_labels.iter().any(|s| s == COPY_TABLE_SECTION_PHASE));
    assert!(phase_labels.iter().any(|s| s == COPY_POLARITY_NORMAL));
    assert!(phase_labels.iter().any(|s| s == COPY_POLARITY_INVERTED));

    state.apply_intent(&RoomCalibrationIntent::SelectRow(999));
    assert_eq!(state.selected_index, state.rows.len().saturating_sub(1));
    let before_polarity = state.rows[state.selected_index].polarity_inverted;
    state.apply_intent(&RoomCalibrationIntent::ToggleSelectedPolarity);
    assert_ne!(
        state.rows[state.selected_index].polarity_inverted,
        before_polarity
    );

    state.apply_intent(&RoomCalibrationIntent::SetBypass(true));
    assert!(state.bypass);
    let (bypass_labels, _, _) =
        build_room_console_scene(&state, DawThemeId::HighContrast, 1280.0, 720.0);
    assert!(bypass_labels.iter().any(|s| s == COPY_BYPASS_ON));
    assert!(bypass_labels.iter().any(|s| s == COPY_SUMMARY_BYPASS));

    state.apply_intent(&RoomCalibrationIntent::ToggleBypass);
    assert!(!state.bypass);
    let (active_labels, _, _) =
        build_room_console_scene(&state, DawThemeId::HighContrast, 1280.0, 720.0);
    assert!(active_labels.iter().any(|s| s == COPY_BYPASS_OFF));
}

#[test]
fn bypass_mode_updates_response_curve_polyline_color_and_opacity() {
    let mut state = RoomCalibrationConsoleState::default_demo();
    let colors = AcousticCalibrationColors::for_theme(DawThemeId::Dark);

    let (active_cmds, _, _) = render_room_console_commands(&state, DawThemeId::Dark, 1280.0, 720.0);
    let active_poly = active_cmds.iter().find_map(|cmd| match cmd {
        Draw2dCommand::Polyline { color, opacity, .. } => Some((*color, *opacity)),
        _ => None,
    });
    assert_eq!(
        active_poly,
        Some((AcousticCalibrationColors::draw2d(colors.curve_correction), 0.95))
    );

    state.apply_intent(&RoomCalibrationIntent::SetBypass(true));
    let (bypass_cmds, _, _) = render_room_console_commands(&state, DawThemeId::Dark, 1280.0, 720.0);
    let bypass_poly = bypass_cmds.iter().find_map(|cmd| match cmd {
        Draw2dCommand::Polyline { color, opacity, .. } => Some((*color, *opacity)),
        _ => None,
    });
    assert_eq!(
        bypass_poly,
        Some((AcousticCalibrationColors::draw2d(colors.text_secondary), 0.55))
    );
}

#[test]
fn empty_state_intents_and_fallback_copy_are_safe_on_both_tabs() {
    for tab in RoomConsoleTab::ALL {
        let mut state = empty_state(tab, false);
        assert!(state.selected_row().is_none());
        assert_eq!(state.clamped_selected_index(), None);
        assert_eq!(state.total_weight(), 0.0);
        assert_eq!(state.max_delay_ms(), 0.0);

        state.apply_intent(&RoomCalibrationIntent::SelectRow(4));
        state.apply_intent(&RoomCalibrationIntent::ToggleSelectedPolarity);
        assert!(state.rows.is_empty());

        let (labels, _, count) =
            build_room_console_scene(&state, DawThemeId::Light, 1024.0, 680.0);
        assert!(count.within_budget());
        assert!(labels.iter().any(|s| s == COPY_EMPTY_POINTS));
        assert!(labels.iter().any(|s| s == COPY_EMPTY_CURVE));
        assert!(labels.iter().any(|s| s == COPY_SUMMARY_READY));
    }
}

#[test]
fn full_load_caps_visible_rows_and_curve_points() {
    let state = full_load_state(RoomConsoleTab::ListenerPhase);
    assert_eq!(state.visible_rows().len(), MAX_CONSOLE_ROWS);
    assert_eq!(state.visible_curve_points().len(), MAX_CONSOLE_CURVE_POINTS);

    let mut state_over = state;
    state_over.apply_intent(&RoomCalibrationIntent::SelectRow(100));
    assert_eq!(state_over.selected_index, MAX_CONSOLE_ROWS - 1);
}

#[test]
fn nan_and_inf_row_and_curve_inputs_are_sanitized() {
    let rows = vec![
        RoomCalibrationConsoleRow {
            id: "nan_row".to_string(),
            label: "异常测点甲".to_string(),
            delay_ms: f64::NAN,
            phase_deg: f64::INFINITY,
            weight: f64::NEG_INFINITY,
            polarity_inverted: false,
        },
        RoomCalibrationConsoleRow {
            id: "clamp_row".to_string(),
            label: "越界测点乙".to_string(),
            delay_ms: 999.0,
            phase_deg: -540.0,
            weight: 4.5,
            polarity_inverted: true,
        },
    ];
    assert_eq!(rows[0].sanitized_delay_ms(), 0.0);
    assert_eq!(rows[0].sanitized_phase_deg(), 0.0);
    assert_eq!(rows[0].sanitized_weight(), 0.0);
    assert_eq!(rows[1].sanitized_delay_ms(), 50.0);
    assert_eq!(rows[1].sanitized_phase_deg(), -180.0);
    assert_eq!(rows[1].sanitized_weight(), 1.0);

    let state = RoomCalibrationConsoleState {
        active_tab: RoomConsoleTab::ListenerPhase,
        selected_index: 0,
        bypass: false,
        target_name: "异常输入校验".to_string(),
        smoothing_label: "1/3 倍频程".to_string(),
        rows,
        curve_points_db: vec![
            (f32::NAN, 0.0),
            (0.0, 2.0),
            (-50.0, 1.0),
            (100.0, f32::INFINITY),
            (5.0, 30.0),
            (50_000.0, -40.0),
        ],
    };
    assert_eq!(
        state.visible_curve_points(),
        vec![(20.0, 9.0), (20_000.0, -18.0)]
    );
    let (cmds, _, count) =
        render_room_console_commands(&state, DawThemeId::Dark, 1280.0, 720.0);
    assert!(count.within_budget());
    assert_all_commands_finite(&cmds);
}

#[test]
fn delay_status_color_thresholds_match_theme_tokens() {
    for theme_id in DawThemeId::ALL {
        let colors = AcousticCalibrationColors::for_theme(theme_id);
        assert_eq!(colors.delay_status_color(0.0), colors.status_active);
        assert_eq!(colors.delay_status_color(2.99), colors.status_active);
        assert_eq!(colors.delay_status_color(3.0), colors.status_warning);
        assert_eq!(colors.delay_status_color(9.99), colors.status_warning);
        assert_eq!(colors.delay_status_color(10.0), colors.status_error);
        assert_eq!(colors.delay_status_color(25.0), colors.status_error);
    }
}

#[test]
fn copy_catalog_and_constants_are_simplified_chinese_without_leaks() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let forbidden = [
        "ADR",
        "PR-",
        "Issue",
        ".rs",
        "crates/",
        "ACOUSTICLAB",
        "TODO",
        "FIXME",
    ];
    let mut keys = BTreeSet::new();

    for (key, value) in UI_COPY_CATALOG {
        assert!(!key.is_empty());
        assert!(keys.insert(*key));
        assert!(!value.trim().is_empty());
        assert!(has_cjk(value));
        for token in forbidden {
            assert!(!value.contains(token));
        }
    }

    for text in [
        COPY_TITLE,
        COPY_TAB_POINTS,
        COPY_TAB_PHASE,
        COPY_DELAY_MS,
        COPY_PHASE_DEG,
        COPY_WEIGHT_LABEL,
        COPY_POLARITY_LABEL,
        COPY_POLARITY_NORMAL,
        COPY_POLARITY_INVERTED,
        COPY_ROW_NAME,
        COPY_CURVE_SECTION,
        COPY_LEGEND_CORRECTION,
        COPY_LEGEND_TARGET,
        COPY_FREQ_LOW,
        COPY_FREQ_MID_LOW,
        COPY_FREQ_MID_HIGH,
        COPY_FREQ_HIGH,
        COPY_GAIN_TOP,
        COPY_GAIN_ZERO,
        COPY_GAIN_BOTTOM,
    ] {
        assert!(has_cjk(text));
        for token in forbidden {
            assert!(!text.contains(token));
        }
    }
}

#[test]
fn formatters_and_rendered_scene_labels_are_clean_chinese() {
    assert_eq!(format_delay_readout(2.345), "2.35 毫秒");
    assert_eq!(format_delay_readout(f64::NAN), "0.00 毫秒");
    assert_eq!(format_delay_readout(2000.0), "999.90 毫秒");
    assert_eq!(format_phase_readout(12.34), "+12.3°");
    assert_eq!(format_phase_readout(f64::NEG_INFINITY), "+0.0°");
    assert_eq!(format_phase_readout(-720.0), "-360.0°");
    assert_eq!(format_weight_readout(0.846), "85%");
    assert_eq!(format_weight_readout(f64::NAN), "0%");
    assert_eq!(format_weight_readout(3.0), "100%");

    let target_badge = format_target_badge("平直参考");
    let smoothing_badge = format_smoothing_badge("1/6 倍频程");
    let footer = format_footer_metrics(4, 3.85, false);
    let summary = format_selected_summary("低音炮通道", 3.85, 178.0, true);
    for text in [&target_badge, &smoothing_badge, &footer, &summary] {
        assert!(has_cjk(text));
    }
    assert!(footer.contains(COPY_BYPASS_OFF));
    assert!(summary.contains(COPY_POLARITY_INVERTED));

    let forbidden = ["ADR", "PR-", "Issue", ".rs", "crates/", "ACOUSTICLAB"];
    for theme_id in DawThemeId::ALL {
        for tab in RoomConsoleTab::ALL {
            let state = full_load_state(tab);
            let (labels, _, count) =
                build_room_console_scene(&state, theme_id, 1280.0, 720.0);
            assert!(count.within_budget());
            assert!(labels.iter().any(|s| s == COPY_TITLE));
            assert!(labels.iter().any(|s| s == COPY_TAB_POINTS));
            assert!(labels.iter().any(|s| s == COPY_TAB_PHASE));
            assert!(labels.iter().any(|s| s == COPY_CURVE_SECTION));
            for label in &labels {
                for token in forbidden {
                    assert!(!label.contains(token));
                }
            }
        }
    }
}
