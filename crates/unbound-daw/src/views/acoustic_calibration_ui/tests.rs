use crate::views::acoustic_calibration_ui::copy::{
    COPY_BYPASS_OFF, COPY_BYPASS_ON, COPY_EMPTY_CURVE, COPY_EMPTY_POINTS, COPY_POLARITY_INVERTED,
    UI_COPY_CATALOG, format_delay_readout, format_phase_readout, format_weight_readout,
};
use crate::views::acoustic_calibration_ui::layout::ConsoleLayoutMetrics;
use crate::views::acoustic_calibration_ui::render::{
    AcousticCalibrationConsoleView, build_room_console_scene, render_room_console_commands,
};
use crate::views::acoustic_calibration_ui::state::{
    MAX_CONSOLE_CURVE_POINTS, MAX_CONSOLE_ROWS, MAX_ROOM_CONSOLE_PRIMITIVES,
    RoomCalibrationConsoleRow, RoomCalibrationConsoleState, RoomCalibrationIntent, RoomConsoleTab,
};
use crate::views::acoustic_calibration_ui::theme_bridge::AcousticCalibrationColors;
use crate::views::studio_theme::ssot::DawThemeId;

fn full_load_state(tab: RoomConsoleTab) -> RoomCalibrationConsoleState {
    let rows = (0..20)
        .map(|idx| RoomCalibrationConsoleRow {
            id: format!("ch_{idx}"),
            label: format!("通道 {idx}"),
            delay_ms: f64::from(idx) * 0.85,
            phase_deg: f64::from(idx) * 9.0 - 90.0,
            weight: 1.0 - f64::from(idx) * 0.04,
            polarity_inverted: idx % 3 == 0,
        })
        .collect();
    let curve_points_db = (0..160)
        .map(|idx| {
            let t = idx as f32 / 159.0;
            let freq = 20.0 * 1000.0_f32.powf(t);
            let db = (t * std::f32::consts::TAU).sin() * 6.0;
            (freq, db)
        })
        .collect();
    RoomCalibrationConsoleState {
        active_tab: tab,
        selected_index: 2,
        bypass: false,
        target_name: "参考平直曲线".to_string(),
        smoothing_label: "1/3 倍频程".to_string(),
        rows,
        curve_points_db,
    }
}

#[test]
fn all_four_themes_render_distinct_palettes_within_budget() {
    let state = RoomCalibrationConsoleState::default_demo();
    let mut backgrounds = Vec::new();
    for theme_id in DawThemeId::ALL {
        let colors = AcousticCalibrationColors::for_theme(theme_id);
        assert_eq!(colors.theme_id, theme_id);
        let (cmds, tokens, count) = render_room_console_commands(&state, theme_id, 1280.0, 720.0);
        assert_eq!(tokens.id, theme_id);
        assert!(!cmds.is_empty());
        assert!(count.within_budget());
        assert!(count.total <= MAX_ROOM_CONSOLE_PRIMITIVES);
        backgrounds.push(colors.canvas_bg);
    }
    assert_eq!(backgrounds.len(), 4);
    assert_ne!(backgrounds[0], backgrounds[1]);
    assert_ne!(backgrounds[0], backgrounds[2]);
    assert_ne!(backgrounds[0], backgrounds[3]);
}

#[test]
fn full_load_points_tab_respects_primitive_budget() {
    let state = full_load_state(RoomConsoleTab::MeasurementPoints);
    assert_eq!(state.visible_rows().len(), MAX_CONSOLE_ROWS);
    assert_eq!(state.visible_curve_points().len(), MAX_CONSOLE_CURVE_POINTS);
    let (_, _, count) = render_room_console_commands(&state, DawThemeId::Dark, 1440.0, 900.0);
    assert!(count.within_budget());
    assert!(count.total <= 1150);
}

#[test]
fn full_load_phase_tab_respects_primitive_budget() {
    let state = full_load_state(RoomConsoleTab::ListenerPhase);
    let mut cmds = Vec::new();
    let breakdown = AcousticCalibrationConsoleView::render_with_breakdown(
        &mut cmds,
        1440.0,
        900.0,
        DawThemeId::WarmAnalog,
        &state,
    );
    assert!(breakdown.total <= 1150);
    assert!(breakdown.header <= 110);
    assert!(breakdown.table <= 280);
    assert!(breakdown.curve <= 360);
    assert!(breakdown.footer <= 140);
}

#[test]
fn empty_points_and_curve_render_fallback_copy() {
    let state = RoomCalibrationConsoleState {
        active_tab: RoomConsoleTab::MeasurementPoints,
        selected_index: 5,
        bypass: false,
        target_name: "默认".to_string(),
        smoothing_label: "无平滑".to_string(),
        rows: Vec::new(),
        curve_points_db: Vec::new(),
    };
    assert!(state.selected_row().is_none());
    let (labels, _, count) = build_room_console_scene(&state, DawThemeId::Light, 960.0, 640.0);
    assert!(count.within_budget());
    assert!(labels.iter().any(|item| item == COPY_EMPTY_POINTS));
    assert!(labels.iter().any(|item| item == COPY_EMPTY_CURVE));
}

#[test]
fn copy_catalog_contains_simplified_chinese_without_internal_leaks() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let forbidden = ["ADR", "PR-", "Issue", ".rs", "crates/", "ACOUSTICLAB"];
    for (key, value) in UI_COPY_CATALOG {
        assert!(!key.is_empty());
        assert!(!value.trim().is_empty());
        assert!(value.chars().any(|ch| ch as u32 >= 0x4E00));
        for token in forbidden {
            assert!(!value.contains(token));
        }
    }
}

#[test]
fn layout_narrow_and_wide_windows_have_non_negative_bounds() {
    for (w, h) in [
        (320.0, 240.0),
        (640.0, 480.0),
        (1280.0, 720.0),
        (1920.0, 1080.0),
    ] {
        let m = ConsoleLayoutMetrics::compute(w, h);
        for rect in [
            m.root_rect,
            m.header_rect,
            m.tab_points_rect,
            m.tab_phase_rect,
            m.table_card_rect,
            m.table_body_rect,
            m.curve_card_rect,
            m.curve_plot_rect,
            m.footer_rect,
            m.bypass_button_rect,
        ] {
            assert!(rect.origin.x >= 0.0);
            assert!(rect.origin.y >= 0.0);
            assert!(rect.size.x > 0.0);
            assert!(rect.size.y > 0.0);
        }
    }
}

#[test]
fn bypass_toggle_updates_scene_labels() {
    let mut state = RoomCalibrationConsoleState::default_demo();
    let (labels_on, _, _) =
        build_room_console_scene(&state, DawThemeId::HighContrast, 1200.0, 700.0);
    assert!(labels_on.iter().any(|s| s == COPY_BYPASS_OFF));

    state.apply_intent(&RoomCalibrationIntent::ToggleBypass);
    assert!(state.bypass);
    let (labels_bypass, _, _) =
        build_room_console_scene(&state, DawThemeId::HighContrast, 1200.0, 700.0);
    assert!(labels_bypass.iter().any(|s| s == COPY_BYPASS_ON));
}

#[test]
fn tab_and_selection_intents_clamp_properly() {
    let mut state = RoomCalibrationConsoleState::default_demo();
    state.apply_intent(&RoomCalibrationIntent::SetTab(
        RoomConsoleTab::ListenerPhase,
    ));
    assert_eq!(state.active_tab, RoomConsoleTab::ListenerPhase);

    state.apply_intent(&RoomCalibrationIntent::SelectRow(99));
    assert_eq!(state.selected_index, state.rows.len() - 1);

    let prev = state.rows[state.selected_index].polarity_inverted;
    state.apply_intent(&RoomCalibrationIntent::ToggleSelectedPolarity);
    assert_ne!(state.rows[state.selected_index].polarity_inverted, prev);
}

#[test]
fn phase_tab_shows_inverted_polarity_label() {
    let mut state = RoomCalibrationConsoleState::default_demo();
    state.active_tab = RoomConsoleTab::ListenerPhase;
    let (labels, _, count) = build_room_console_scene(&state, DawThemeId::Dark, 1280.0, 720.0);
    assert!(count.within_budget());
    assert!(labels.iter().any(|s| s == COPY_POLARITY_INVERTED));
}

#[test]
fn nan_and_inf_values_are_sanitized() {
    let row = RoomCalibrationConsoleRow {
        id: "bad".to_string(),
        label: "异常测点".to_string(),
        delay_ms: f64::NAN,
        phase_deg: f64::INFINITY,
        weight: f64::NEG_INFINITY,
        polarity_inverted: false,
    };
    assert_eq!(row.sanitized_delay_ms(), 0.0);
    assert_eq!(row.sanitized_phase_deg(), 0.0);
    assert_eq!(row.sanitized_weight(), 0.0);

    let state = RoomCalibrationConsoleState {
        active_tab: RoomConsoleTab::MeasurementPoints,
        selected_index: 0,
        bypass: false,
        target_name: "测试".to_string(),
        smoothing_label: "1/6".to_string(),
        rows: vec![row],
        curve_points_db: vec![(f32::NAN, 0.0), (100.0, f32::INFINITY), (1000.0, 2.0)],
    };
    let clean = state.visible_curve_points();
    assert_eq!(clean, vec![(1000.0, 2.0)]);
}

#[test]
fn formatters_clamp_and_produce_readable_strings() {
    assert_eq!(format_delay_readout(1.234), "1.23 毫秒");
    assert_eq!(format_delay_readout(f64::NAN), "0.00 毫秒");
    assert_eq!(format_phase_readout(-6.5), "-6.5°");
    assert_eq!(format_weight_readout(0.72), "72%");
}

#[test]
fn layout_frequency_and_db_projections_are_monotonic() {
    let m = ConsoleLayoutMetrics::compute(1280.0, 720.0);
    let x_low = m.freq_to_x(20.0);
    let x_mid = m.freq_to_x(632.0);
    let x_high = m.freq_to_x(20_000.0);
    assert!(x_low < x_mid);
    assert!(x_mid < x_high);

    let y_top = m.db_to_y(9.0);
    let y_zero = m.db_to_y(0.0);
    let y_bottom = m.db_to_y(-18.0);
    assert!(y_top < y_zero);
    assert!(y_zero < y_bottom);
}

#[test]
fn delay_status_color_uses_theme_tokens() {
    for theme_id in DawThemeId::ALL {
        let c = AcousticCalibrationColors::for_theme(theme_id);
        assert_eq!(c.delay_status_color(1.0), c.status_active);
        assert_eq!(c.delay_status_color(4.0), c.status_warning);
        assert_eq!(c.delay_status_color(12.0), c.status_error);
    }
}

#[test]
fn total_weight_and_max_delay_match_visible_rows() {
    let state = RoomCalibrationConsoleState::default_demo();
    assert!((state.total_weight() - 2.98).abs() < 1.0e-6);
    assert!((state.max_delay_ms() - 3.85).abs() < 1.0e-6);
}
