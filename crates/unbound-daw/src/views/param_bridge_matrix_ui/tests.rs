use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::Vec2;

use crate::views::param_bridge_matrix_ui::copy::UI_COPY_CATALOG;
use crate::views::param_bridge_matrix_ui::render::{
    build_bridge_matrix_layout_metrics, build_param_bridge_matrix_commands,
    build_param_bridge_matrix_commands_with_stats, build_param_bridge_matrix_view,
};
use crate::views::param_bridge_matrix_ui::state::{
    BridgeMatrixRowModel, BridgePointerPhase, CURVE_PREVIEW_POINTS_LEN,
    PARAM_BRIDGE_MATRIX_PRIMITIVE_BUDGET, ParamBridgeMatrixAction, ParamBridgeMatrixLayout,
    ParamBridgeMatrixThemeColors, ParamBridgeMatrixUiState, apply_bridge_matrix_action,
    clamp_curve_points, count_clamped, count_conflicts, hit_test_bridge_matrix,
    is_curve_monotone_non_decreasing, sample_exp_curve, sample_linear_curve, sample_log_curve,
    sample_stepped_curve, visible_rows,
};
use crate::views::studio_theme::ssot::DawThemeId;

struct ParamBridgeMatrixTestApp {
    state: ParamBridgeMatrixUiState,
    viewport: Vec2,
    theme_id: DawThemeId,
}

impl Application for ParamBridgeMatrixTestApp {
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

fn sample_rows(count: usize) -> Vec<BridgeMatrixRowModel> {
    (0..count)
        .map(|i| BridgeMatrixRowModel {
            binding_id: 100 + i as u32,
            source_label_zh: format!("自动化轨道 {}", i + 1),
            target_label_zh: format!("槽位 {} · 增益", (i % 8) + 1),
            curve_label_zh: match i % 4 {
                0 => String::from("线性"),
                1 => String::from("对数"),
                2 => String::from("指数"),
                _ => String::from("阶梯"),
            },
            normalized_value: (i as f32 / count.max(1) as f32).clamp(0.0, 1.0),
            physical_display: format!("{:.1} 分贝", -24.0 + i as f32 * 1.2),
            clamped: i % 5 == 0,
            conflict: i % 6 == 0,
            locked: i % 7 == 0,
            bypassed: i % 9 == 0,
        })
        .collect()
}

fn sample_state(row_count: usize) -> ParamBridgeMatrixUiState {
    ParamBridgeMatrixUiState {
        selected_binding: if row_count > 0 { Some(100) } else { None },
        show_conflicts_only: false,
        curve_preview_points: sample_linear_curve(),
        rows: sample_rows(row_count),
    }
}

fn module_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("param_bridge_matrix_ui")
}

#[test]
fn test_all_four_themes_render_without_panic() {
    let state = sample_state(24);
    let viewport = Vec2::new(1280.0, 820.0);
    for theme_id in DawThemeId::ALL {
        let colors = ParamBridgeMatrixThemeColors::for_theme(theme_id);
        assert_eq!(colors.theme_id, theme_id);
        let (cmds, stats) =
            build_param_bridge_matrix_commands_with_stats(&state, viewport, theme_id);
        assert!(!cmds.is_empty());
        assert_eq!(cmds.len(), stats.total_primitives);
        assert!(stats.total_primitives <= PARAM_BRIDGE_MATRIX_PRIMITIVE_BUDGET);
    }
}

#[test]
fn test_primitive_budget_for_24_rows() {
    let state = sample_state(24);
    let count = build_bridge_matrix_layout_metrics(&state, 1280.0, 820.0);
    assert!(count > 0);
    assert!(count <= PARAM_BRIDGE_MATRIX_PRIMITIVE_BUDGET);
}

#[test]
fn test_empty_and_degenerate_viewports_are_safe() {
    let state = ParamBridgeMatrixUiState::default();
    let count_zero = build_bridge_matrix_layout_metrics(&state, 0.0, 0.0);
    let count_nan = build_bridge_matrix_layout_metrics(&state, f32::NAN, f32::INFINITY);
    assert!(count_zero > 0 && count_zero <= PARAM_BRIDGE_MATRIX_PRIMITIVE_BUDGET);
    assert!(count_nan > 0 && count_nan <= PARAM_BRIDGE_MATRIX_PRIMITIVE_BUDGET);
}

#[test]
fn test_ui_copy_catalog_is_non_empty_unique_and_chinese() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let mut keys = BTreeSet::new();
    for (key, value) in UI_COPY_CATALOG {
        assert!(!key.is_empty());
        assert!(keys.insert(*key));
        assert!(!value.is_empty());
        assert!(
            value
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
        assert!(!value.chars().any(|ch| ch.is_ascii_alphabetic()));
    }
}

#[test]
fn test_source_files_have_no_rgba_literal_or_forbidden_tokens() {
    let rgba_token = ["Draw2dColor", "::", "Rgba"].concat();
    let unsafe_kw = ["un", "safe"].concat();
    let extern_kw = ["ex", "tern"].concat();
    let hashmap_kw = ["Hash", "Map"].concat();
    let hashset_kw = ["Hash", "Set"].concat();
    let line_comment = ["/", "/"].concat();
    let block_comment = ["/", "*"].concat();
    let unwrap_call = [".un", "wrap("].concat();
    let expect_call = [".ex", "pect("].concat();
    let panic_macro = ["pan", "ic!("].concat();

    for name in ["mod.rs", "copy.rs", "state.rs", "render.rs"] {
        let path = module_dir().join(name);
        let content = fs::read_to_string(&path);
        assert!(content.is_ok());
        let text = content.unwrap_or_default();
        assert!(!text.contains(&rgba_token));
        assert!(!text.contains(&unsafe_kw));
        assert!(!text.contains(&extern_kw));
        assert!(!text.contains(&hashmap_kw));
        assert!(!text.contains(&hashset_kw));
        assert!(!text.contains(&line_comment));
        assert!(!text.contains(&block_comment));
        assert!(!text.contains(&unwrap_call));
        assert!(!text.contains(&expect_call));
        assert!(!text.contains(&panic_macro));
    }
}

#[test]
fn test_curve_preview_normalization_and_monotonicity() {
    let linear = sample_linear_curve();
    let log = sample_log_curve();
    let exp = sample_exp_curve();
    let stepped = sample_stepped_curve(5);

    for curve in [linear, log, exp, stepped] {
        assert_eq!(curve.len(), CURVE_PREVIEW_POINTS_LEN);
        assert!(curve.iter().all(|v| (0.0..=1.0).contains(v)));
        assert!(is_curve_monotone_non_decreasing(&curve));
    }

    let mut dirty = [0.5; CURVE_PREVIEW_POINTS_LEN];
    dirty[0] = -2.0;
    dirty[1] = 3.5;
    dirty[2] = f32::NAN;
    let clamped = clamp_curve_points(&dirty);
    assert_eq!(clamped[0], 0.0);
    assert_eq!(clamped[1], 1.0);
    assert_eq!(clamped[2], 0.0);
}

#[test]
fn test_select_binding_action() {
    let mut state = sample_state(6);
    assert!(apply_bridge_matrix_action(
        &mut state,
        ParamBridgeMatrixAction::SelectBinding { binding_id: 103 }
    ));
    assert_eq!(state.selected_binding, Some(103));
    assert!(!apply_bridge_matrix_action(
        &mut state,
        ParamBridgeMatrixAction::SelectBinding { binding_id: 103 }
    ));
    assert!(!apply_bridge_matrix_action(
        &mut state,
        ParamBridgeMatrixAction::SelectBinding { binding_id: 999 }
    ));
}

#[test]
fn test_toggle_lock_action() {
    let mut state = sample_state(4);
    let before = state.rows[1].locked;
    assert!(apply_bridge_matrix_action(
        &mut state,
        ParamBridgeMatrixAction::ToggleLock { binding_id: 101 }
    ));
    assert_eq!(state.rows[1].locked, !before);
    assert!(!apply_bridge_matrix_action(
        &mut state,
        ParamBridgeMatrixAction::ToggleLock { binding_id: 999 }
    ));
}

#[test]
fn test_toggle_bypass_action() {
    let mut state = sample_state(4);
    let before = state.rows[2].bypassed;
    assert!(apply_bridge_matrix_action(
        &mut state,
        ParamBridgeMatrixAction::ToggleBypass { binding_id: 102 }
    ));
    assert_eq!(state.rows[2].bypassed, !before);
    assert!(!apply_bridge_matrix_action(
        &mut state,
        ParamBridgeMatrixAction::ToggleBypass { binding_id: 999 }
    ));
}

#[test]
fn test_conflict_filter_and_counts() {
    let mut state = sample_state(12);
    let total_conflicts = count_conflicts(&state);
    let total_clamped = count_clamped(&state);
    assert_eq!(total_conflicts, 2);
    assert_eq!(total_clamped, 3);
    assert_eq!(visible_rows(&state).len(), 12);

    assert!(apply_bridge_matrix_action(
        &mut state,
        ParamBridgeMatrixAction::ToggleConflictFilter
    ));
    assert!(state.show_conflicts_only);
    assert_eq!(visible_rows(&state).len(), total_conflicts);
    assert!(visible_rows(&state).iter().all(|row| row.conflict));
}

#[test]
fn test_hit_testing_dispatches_expected_actions() {
    let state = sample_state(4);
    let viewport = Vec2::new(1024.0, 720.0);
    let layout = ParamBridgeMatrixLayout::compute(&state, viewport);

    let filter_pt = Vec2::new(
        layout.filter_btn_rect.origin.x + 5.0,
        layout.filter_btn_rect.origin.y + 5.0,
    );
    assert_eq!(
        hit_test_bridge_matrix(&state, viewport, filter_pt, BridgePointerPhase::Down),
        Some(ParamBridgeMatrixAction::ToggleConflictFilter)
    );
    assert_eq!(
        hit_test_bridge_matrix(&state, viewport, filter_pt, BridgePointerPhase::Up),
        None
    );

    let row0 = &layout.rows[0];
    let lock_pt = Vec2::new(
        row0.lock_btn_rect.origin.x + 4.0,
        row0.lock_btn_rect.origin.y + 4.0,
    );
    assert_eq!(
        hit_test_bridge_matrix(&state, viewport, lock_pt, BridgePointerPhase::Down),
        Some(ParamBridgeMatrixAction::ToggleLock {
            binding_id: row0.binding_id
        })
    );

    let bypass_pt = Vec2::new(
        row0.bypass_btn_rect.origin.x + 4.0,
        row0.bypass_btn_rect.origin.y + 4.0,
    );
    assert_eq!(
        hit_test_bridge_matrix(&state, viewport, bypass_pt, BridgePointerPhase::Down),
        Some(ParamBridgeMatrixAction::ToggleBypass {
            binding_id: row0.binding_id
        })
    );

    let select_pt = Vec2::new(row0.row_rect.origin.x + 12.0, row0.row_rect.origin.y + 6.0);
    assert_eq!(
        hit_test_bridge_matrix(&state, viewport, select_pt, BridgePointerPhase::Down),
        Some(ParamBridgeMatrixAction::SelectBinding {
            binding_id: row0.binding_id
        })
    );
}

#[test]
fn test_offscreen_view_smoke_across_themes() {
    let state = sample_state(16);
    let viewport = Vec2::new(1280.0, 820.0);
    for theme_id in DawThemeId::ALL {
        let app = ParamBridgeMatrixTestApp {
            state: state.clone(),
            viewport,
            theme_id,
        };
        if let Ok(mut harness) = OffscreenTestHarness::try_new(app, 1280, 820) {
            let _ = harness.render_frame(0.016);
        }
        let cmds = build_param_bridge_matrix_commands(&state, viewport, theme_id);
        assert!(cmds.len() <= PARAM_BRIDGE_MATRIX_PRIMITIVE_BUDGET);
    }
}
