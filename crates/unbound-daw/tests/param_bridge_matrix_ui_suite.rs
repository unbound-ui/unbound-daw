use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

#[allow(dead_code)]
#[path = "."]
mod views {
    #[path = "../src/views/studio_theme/mod.rs"]
    pub mod studio_theme;
    #[path = "../src/views/param_bridge_matrix_ui/mod.rs"]
    pub mod param_bridge_matrix_ui;
}

use views::param_bridge_matrix_ui::copy::{
    UI_COPY_CATALOG, format_clamped_count_zh, format_row_summary_zh, format_selected_binding_zh,
};
use views::param_bridge_matrix_ui::{
    BridgeMatrixRowModel, BridgePointerPhase, CURVE_PREVIEW_POINTS_LEN,
    KEY_PARAM_BRIDGE_MATRIX_CANVAS, KEY_PARAM_BRIDGE_MATRIX_ROOT, MAX_VISIBLE_BRIDGE_ROWS,
    PARAM_BRIDGE_MATRIX_PRIMITIVE_BUDGET, ParamBridgeMatrixAction, ParamBridgeMatrixLayout,
    ParamBridgeMatrixThemeColors, ParamBridgeMatrixUiState, apply_bridge_matrix_action,
    build_bridge_matrix_layout_metrics, build_param_bridge_matrix_commands,
    build_param_bridge_matrix_commands_with_stats, build_param_bridge_matrix_view,
    clamp_curve_points, count_clamped, count_conflicts, hit_test_bridge_matrix,
    is_curve_monotone_non_decreasing, sample_exp_curve, sample_linear_curve, sample_log_curve,
    sample_stepped_curve, visible_rows,
};
use views::studio_theme::ssot::DawThemeId;

struct ParamBridgeMatrixSuiteApp {
    state: ParamBridgeMatrixUiState,
    viewport: Vec2,
    theme_id: DawThemeId,
}

impl Application for ParamBridgeMatrixSuiteApp {
    type State = ParamBridgeMatrixUiState;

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
        let _ = build_param_bridge_matrix_view(state, self.viewport, self.theme_id, builder);
    }
}

fn make_rows(count: usize) -> Vec<BridgeMatrixRowModel> {
    (0..count)
        .map(|i| BridgeMatrixRowModel {
            binding_id: 1000 + i as u32,
            source_label_zh: format!("自动化通道 {}", i + 1),
            target_label_zh: format!("参数槽位 {} · 增益", (i % 8) + 1),
            curve_label_zh: match i % 4 {
                0 => String::from("线性"),
                1 => String::from("对数"),
                2 => String::from("指数"),
                _ => String::from("阶梯"),
            },
            normalized_value: (i as f32 / count.max(1) as f32).clamp(0.0, 1.0),
            physical_display: format!("{:.1} 分贝", -24.0 + i as f32 * 0.8),
            clamped: i % 5 == 0,
            conflict: i % 6 == 0,
            locked: i % 7 == 0,
            bypassed: i % 9 == 0,
        })
        .collect()
}

fn make_state(count: usize) -> ParamBridgeMatrixUiState {
    ParamBridgeMatrixUiState {
        selected_binding: if count > 0 { Some(1000) } else { None },
        show_conflicts_only: false,
        curve_preview_points: sample_linear_curve(),
        rows: make_rows(count),
    }
}

fn is_rect_finite_and_positive(rect: Rect) -> bool {
    rect.origin.x.is_finite()
        && rect.origin.y.is_finite()
        && rect.size.x.is_finite()
        && rect.size.y.is_finite()
        && rect.size.x > 0.0
        && rect.size.y > 0.0
}

fn is_token_none(color: Draw2dColor) -> bool {
    matches!(color, Draw2dColor::Token(Token::NONE))
}

fn is_zh_only_text(text: &str) -> bool {
    !text.is_empty()
        && text.chars().any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        && !text.chars().any(|ch| ch.is_ascii_alphabetic())
}

fn count_token_none_strokes(cmds: &[Draw2dCommand]) -> usize {
    cmds.iter()
        .filter(|cmd| match cmd {
            Draw2dCommand::Rect { stroke, .. } | Draw2dCommand::RoundedRect { stroke, .. } => {
                is_token_none(*stroke)
            }
            _ => false,
        })
        .count()
}

#[test]
fn suite_four_themes_have_distinct_tokens_and_commands() {
    assert_eq!(DawThemeId::ALL.len(), 4);
    assert_ne!(KEY_PARAM_BRIDGE_MATRIX_ROOT, 0);
    assert_ne!(KEY_PARAM_BRIDGE_MATRIX_CANVAS, 0);
    assert_ne!(KEY_PARAM_BRIDGE_MATRIX_ROOT, KEY_PARAM_BRIDGE_MATRIX_CANVAS);

    let state = make_state(16);
    let viewport = Vec2::new(1280.0, 820.0);
    let mut color_signatures = BTreeSet::new();
    let mut command_signatures = BTreeSet::new();

    for theme_id in DawThemeId::ALL {
        let colors = ParamBridgeMatrixThemeColors::for_theme(theme_id);
        assert_eq!(colors.theme_id, theme_id);
        let sig = (
            colors.canvas_bg.to_rgba_array(),
            colors.panel_bg.to_rgba_array(),
            colors.card_bg.to_rgba_array(),
            colors.accent_primary.to_rgba_array(),
            colors.text_primary.to_rgba_array(),
        );
        assert!(color_signatures.insert(sig));

        let cmds = build_param_bridge_matrix_commands(&state, viewport, theme_id);
        assert!(!cmds.is_empty());
        assert!(cmds.len() <= PARAM_BRIDGE_MATRIX_PRIMITIVE_BUDGET);
        assert!(command_signatures.insert(format!("{cmds:?}")));

        let app = ParamBridgeMatrixSuiteApp {
            state: state.clone(),
            viewport,
            theme_id,
        };
        if let Ok(mut harness) = OffscreenTestHarness::try_new(app, 1280, 820) {
            let _ = harness.render_frame(0.016);
        }
    }

    assert_eq!(color_signatures.len(), 4);
    assert_eq!(command_signatures.len(), 4);
}

#[test]
fn suite_token_none_contract_in_theme_helper_and_draw_commands() {
    assert!(is_token_none(ParamBridgeMatrixThemeColors::none()));

    let state = make_state(8);
    let viewport = Vec2::new(1024.0, 720.0);
    for theme_id in DawThemeId::ALL {
        let (cmds, stats) =
            build_param_bridge_matrix_commands_with_stats(&state, viewport, theme_id);
        assert_eq!(cmds.len(), stats.total_primitives);
        let none_strokes = count_token_none_strokes(&cmds);
        assert!(none_strokes >= 2);
    }
}

#[test]
fn suite_primitive_budget_and_row_cap_enforced() {
    let viewport = Vec2::new(1280.0, 820.0);
    for row_count in [0usize, 1, 12, MAX_VISIBLE_BRIDGE_ROWS, 60] {
        let state = make_state(row_count);
        let layout = ParamBridgeMatrixLayout::compute(&state, viewport);
        assert!(layout.rows.len() <= MAX_VISIBLE_BRIDGE_ROWS);
        assert_eq!(layout.rows.len(), row_count.min(MAX_VISIBLE_BRIDGE_ROWS));

        let (cmds, stats) =
            build_param_bridge_matrix_commands_with_stats(&state, viewport, DawThemeId::Dark);
        assert_eq!(cmds.len(), stats.total_primitives);
        assert!(stats.total_primitives > 0);
        assert!(stats.total_primitives <= PARAM_BRIDGE_MATRIX_PRIMITIVE_BUDGET);

        let metrics_count = build_bridge_matrix_layout_metrics(&state, viewport.x, viewport.y);
        assert_eq!(metrics_count, stats.total_primitives);

        let summed = stats
            .header_primitives
            .saturating_add(stats.curve_primitives)
            .saturating_add(stats.table_primitives)
            .saturating_add(stats.footer_primitives);
        assert_eq!(stats.total_primitives, summed.min(PARAM_BRIDGE_MATRIX_PRIMITIVE_BUDGET));
    }
}

#[test]
fn suite_pointer_hit_testing_and_action_transitions() {
    let mut state = make_state(12);
    let viewport = Vec2::new(1024.0, 720.0);
    let layout = ParamBridgeMatrixLayout::compute(&state, viewport);

    assert_eq!(
        hit_test_bridge_matrix(&state, viewport, Vec2::new(-5.0, -5.0), BridgePointerPhase::Down),
        None
    );
    assert_eq!(
        hit_test_bridge_matrix(
            &state,
            viewport,
            Vec2::new(f32::NAN, 100.0),
            BridgePointerPhase::Down
        ),
        None
    );
    assert_eq!(
        hit_test_bridge_matrix(
            &state,
            viewport,
            Vec2::new(500.0, f32::INFINITY),
            BridgePointerPhase::Down
        ),
        None
    );

    let filter_pt = Vec2::new(
        layout.filter_btn_rect.origin.x + 8.0,
        layout.filter_btn_rect.origin.y + 8.0,
    );
    assert_eq!(
        hit_test_bridge_matrix(&state, viewport, filter_pt, BridgePointerPhase::Move),
        None
    );
    assert_eq!(
        hit_test_bridge_matrix(&state, viewport, filter_pt, BridgePointerPhase::Up),
        None
    );
    assert_eq!(
        hit_test_bridge_matrix(&state, viewport, filter_pt, BridgePointerPhase::Down),
        Some(ParamBridgeMatrixAction::ToggleConflictFilter)
    );

    let row1 = &layout.rows[1];
    let lock_pt = Vec2::new(
        row1.lock_btn_rect.origin.x + 4.0,
        row1.lock_btn_rect.origin.y + 4.0,
    );
    let bypass_pt = Vec2::new(
        row1.bypass_btn_rect.origin.x + 4.0,
        row1.bypass_btn_rect.origin.y + 4.0,
    );
    let row_pt = Vec2::new(row1.row_rect.origin.x + 12.0, row1.row_rect.origin.y + 6.0);

    assert_eq!(
        hit_test_bridge_matrix(&state, viewport, lock_pt, BridgePointerPhase::Down),
        Some(ParamBridgeMatrixAction::ToggleLock {
            binding_id: row1.binding_id
        })
    );
    assert_eq!(
        hit_test_bridge_matrix(&state, viewport, bypass_pt, BridgePointerPhase::Down),
        Some(ParamBridgeMatrixAction::ToggleBypass {
            binding_id: row1.binding_id
        })
    );
    assert_eq!(
        hit_test_bridge_matrix(&state, viewport, row_pt, BridgePointerPhase::Down),
        Some(ParamBridgeMatrixAction::SelectBinding {
            binding_id: row1.binding_id
        })
    );

    assert!(apply_bridge_matrix_action(
        &mut state,
        ParamBridgeMatrixAction::SelectBinding {
            binding_id: row1.binding_id
        }
    ));
    assert!(!apply_bridge_matrix_action(
        &mut state,
        ParamBridgeMatrixAction::SelectBinding {
            binding_id: row1.binding_id
        }
    ));
    assert!(!apply_bridge_matrix_action(
        &mut state,
        ParamBridgeMatrixAction::SelectBinding { binding_id: 99999 }
    ));

    let prev_locked = state.rows[1].locked;
    assert!(apply_bridge_matrix_action(
        &mut state,
        ParamBridgeMatrixAction::ToggleLock {
            binding_id: row1.binding_id
        }
    ));
    assert_eq!(state.rows[1].locked, !prev_locked);

    let prev_bypassed = state.rows[1].bypassed;
    assert!(apply_bridge_matrix_action(
        &mut state,
        ParamBridgeMatrixAction::ToggleBypass {
            binding_id: row1.binding_id
        }
    ));
    assert_eq!(state.rows[1].bypassed, !prev_bypassed);

    let conflicts = count_conflicts(&state);
    let clamped = count_clamped(&state);
    assert_eq!(conflicts, 2);
    assert_eq!(clamped, 3);
    assert!(apply_bridge_matrix_action(
        &mut state,
        ParamBridgeMatrixAction::ToggleConflictFilter
    ));
    let filtered = visible_rows(&state);
    assert_eq!(filtered.len(), conflicts);
    assert!(filtered.iter().all(|row| row.conflict));

    let filtered_layout = ParamBridgeMatrixLayout::compute(&state, viewport);
    assert_eq!(filtered_layout.rows.len(), conflicts);
}

#[test]
fn suite_non_finite_viewports_and_dirty_values_are_bounded() {
    let mut state = make_state(4);
    state.rows[0].normalized_value = f32::NAN;
    state.rows[1].normalized_value = f32::INFINITY;
    state.rows[2].normalized_value = -10.0;
    state.rows[3].normalized_value = 10.0;
    state.curve_preview_points = [f32::NAN; CURVE_PREVIEW_POINTS_LEN];
    state.curve_preview_points[0] = -3.0;
    state.curve_preview_points[1] = 4.0;
    state.curve_preview_points[2] = f32::INFINITY;

    let clamped = clamp_curve_points(&state.curve_preview_points);
    assert_eq!(clamped[0], 0.0);
    assert_eq!(clamped[1], 1.0);
    assert_eq!(clamped[2], 0.0);
    assert!(clamped.iter().all(|v| v.is_finite() && (0.0..=1.0).contains(v)));

    for curve in [
        sample_linear_curve(),
        sample_log_curve(),
        sample_exp_curve(),
        sample_stepped_curve(5),
    ] {
        assert_eq!(curve.len(), CURVE_PREVIEW_POINTS_LEN);
        assert!(curve.iter().all(|v| v.is_finite() && (0.0..=1.0).contains(v)));
        assert!(is_curve_monotone_non_decreasing(&curve));
    }

    let degenerate_viewports = [
        Vec2::new(0.0, 0.0),
        Vec2::new(-320.0, -240.0),
        Vec2::new(f32::NAN, f32::NAN),
        Vec2::new(f32::INFINITY, f32::NEG_INFINITY),
        Vec2::new(f32::NAN, 720.0),
        Vec2::new(1280.0, f32::INFINITY),
    ];

    for viewport in degenerate_viewports {
        let layout = ParamBridgeMatrixLayout::compute(&state, viewport);
        assert!(is_rect_finite_and_positive(layout.root_rect));
        assert!(is_rect_finite_and_positive(layout.header_rect));
        assert!(is_rect_finite_and_positive(layout.curve_card_rect));
        assert!(is_rect_finite_and_positive(layout.curve_plot_rect));
        assert!(is_rect_finite_and_positive(layout.table_rect));
        assert!(is_rect_finite_and_positive(layout.footer_rect));

        for theme_id in DawThemeId::ALL {
            let cmds = build_param_bridge_matrix_commands(&state, viewport, theme_id);
            assert!(!cmds.is_empty());
            assert!(cmds.len() <= PARAM_BRIDGE_MATRIX_PRIMITIVE_BUDGET);
        }
    }
}

#[test]
fn suite_ui_copy_catalog_simplified_chinese_validation() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let mut keys = BTreeSet::new();
    for (key, value) in UI_COPY_CATALOG {
        assert!(!key.is_empty());
        assert!(keys.insert(*key));
        assert!(is_zh_only_text(value));
    }

    for required in [
        "acc_root",
        "acc_canvas",
        "workbench_title",
        "filter_conflicts_off",
        "filter_conflicts_on",
    ] {
        assert!(keys.contains(required));
    }

    assert!(is_zh_only_text(&format_row_summary_zh(24, 12, 3)));
    assert!(is_zh_only_text(&format_clamped_count_zh(5)));
    assert!(is_zh_only_text(&format_selected_binding_zh(Some(1001))));
    assert!(is_zh_only_text(&format_selected_binding_zh(None)));
}

#[test]
fn suite_source_files_comply_with_hygiene_constraints() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let targets = [
        manifest_dir.join("tests").join("param_bridge_matrix_ui_suite.rs"),
        manifest_dir
            .join("src")
            .join("views")
            .join("param_bridge_matrix_ui")
            .join("mod.rs"),
        manifest_dir
            .join("src")
            .join("views")
            .join("param_bridge_matrix_ui")
            .join("copy.rs"),
        manifest_dir
            .join("src")
            .join("views")
            .join("param_bridge_matrix_ui")
            .join("state.rs"),
        manifest_dir
            .join("src")
            .join("views")
            .join("param_bridge_matrix_ui")
            .join("render.rs"),
    ];

    let forbidden = [
        ["un", "safe"].concat(),
        ["ex", "tern"].concat(),
        ["Hash", "Map"].concat(),
        ["Hash", "Set"].concat(),
        ["Draw2dColor", "::", "Rgba"].concat(),
        ["/", "/"].concat(),
        ["/", "*"].concat(),
        [".un", "wrap("].concat(),
        [".ex", "pect("].concat(),
        ["pan", "ic!("].concat(),
    ];

    for path in targets {
        let content = fs::read_to_string(&path);
        assert!(content.is_ok());
        let text = match content { Ok(v) => v, Err(_) => String::new() };
        for token in &forbidden {
            assert!(!text.contains(token.as_str()));
        }
    }
}
