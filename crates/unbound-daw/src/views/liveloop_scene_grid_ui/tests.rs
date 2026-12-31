use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{UI_COPY_CATALOG, state_label};
use super::model::{
    CellPlaybackState, SCENE_GRID_MAX_DRAW_PRIMITIVES, SceneGridCellView, SceneGridSnapshot,
    SceneGridUiError, canonical_state_key, clamp_countdown, classify_cell_state,
    track_indicator_counts,
};
use super::render::{build_scene_grid_draw_commands, render_scene_grid_metrics};
use super::theme::{ALL_DAW_THEMES, SceneGridThemeTokens, all_theme_tokens};

fn build_full_snapshot(track_count: usize, scene_count: usize) -> SceneGridSnapshot {
    let states = [
        "state_empty",
        "state_recording",
        "state_overdub",
        "state_playing",
        "state_queued",
        "state_stopped",
    ];
    let mut cells = Vec::with_capacity(track_count.saturating_mul(scene_count));
    for scene_index in 0..scene_count {
        for track_index in 0..track_count {
            let state_key = states[(track_index + scene_index) % states.len()];
            cells.push(SceneGridCellView {
                track_index,
                scene_index,
                label: state_label(state_key).to_string(),
                state_key,
                countdown_0_to_1: 0.5,
                active: state_key == "state_playing" || state_key == "state_recording",
                queued: state_key == "state_queued",
            });
        }
    }
    SceneGridSnapshot {
        title_key: "panel_title",
        track_count,
        scene_count,
        active_scene_index: Some(0),
        cells,
        armed_tracks: (0..track_count).map(|idx| idx % 3 == 0).collect(),
        muted_tracks: (0..track_count).map(|idx| idx % 4 == 1).collect(),
        soloed_tracks: (0..track_count).map(|idx| idx % 5 == 2).collect(),
    }
}

#[test]
fn copy_catalog_non_empty_and_simplified_chinese() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let banned_terms = [
        "TODO", "TBD", "FIXME", "Issue", "PR", "ADR", "crates/", ".rs",
    ];
    for entry in UI_COPY_CATALOG {
        assert!(!entry.key.is_empty());
        assert!(!entry.zh_cn.is_empty());
        assert!(
            entry
                .zh_cn
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
        for term in banned_terms {
            assert!(!entry.zh_cn.contains(term));
        }
    }
}

#[test]
fn copy_catalog_contains_required_keys() {
    let required = [
        ("panel_title", "现场循环场景矩阵"),
        ("launch_scene", "触发场景"),
        ("stop_all", "全部停止"),
        ("arm_track", "预备录音"),
        ("mute_track", "静音"),
        ("solo_track", "独奏"),
        ("state_empty", "空槽位"),
        ("state_recording", "录音中"),
        ("state_overdub", "叠录中"),
        ("state_playing", "播放中"),
        ("state_queued", "等待量化"),
        ("state_stopped", "已停止"),
    ];
    for (key, expected_zh) in required {
        let found = UI_COPY_CATALOG.iter().find(|entry| entry.key == key);
        assert_eq!(found.map(|entry| entry.zh_cn), Some(expected_zh));
    }
}

#[test]
fn all_four_themes_covered_by_studio_theme_tokens() {
    let tokens = all_theme_tokens();
    assert_eq!(tokens.len(), 4);
    for (idx, theme_id) in ALL_DAW_THEMES.into_iter().enumerate() {
        assert_eq!(tokens[idx].theme_id, theme_id);
        assert_eq!(tokens[idx].rgba_literal_count, 0);
    }
}

#[test]
fn zero_rgba_literals_and_transparent_border_uses_token_none() {
    for theme_id in ALL_DAW_THEMES {
        let theme = SceneGridThemeTokens::for_theme(theme_id);
        assert_eq!(theme.rgba_literal_count, 0);
        assert_eq!(theme.border_none, Draw2dColor::Token(Token::NONE));
    }
}

#[test]
fn full_16x32_clipped_viewport_stays_within_primitive_budget() {
    let snapshot = build_full_snapshot(16, 32);
    let report = render_scene_grid_metrics(&snapshot, 1280, 720);
    assert!(report.is_ok());
    if let Ok(metrics) = report {
        assert!(metrics.primitive_count <= SCENE_GRID_MAX_DRAW_PRIMITIVES);
        assert_eq!(metrics.rgba_literal_count, 0);
        assert!(metrics.theme_token_refs > 0);
        assert!(metrics.rect_count > 0);
        assert!(metrics.text_count > 0);
        assert!(metrics.progress_count > 0);
    }
}

#[test]
fn all_six_cell_states_map_and_render_correctly() {
    let expected = [
        ("state_empty", CellPlaybackState::Empty, "空槽位"),
        ("state_recording", CellPlaybackState::Recording, "录音中"),
        ("state_overdub", CellPlaybackState::Overdub, "叠录中"),
        ("state_playing", CellPlaybackState::Playing, "播放中"),
        ("state_queued", CellPlaybackState::Queued, "等待量化"),
        ("state_stopped", CellPlaybackState::Stopped, "已停止"),
    ];
    for (key, state_enum, label) in expected {
        assert_eq!(classify_cell_state(key), state_enum);
        assert_eq!(canonical_state_key(key), key);
        assert_eq!(state_label(key), label);
    }
}

#[test]
fn quantize_countdown_clamped_to_unit_interval() {
    assert_eq!(clamp_countdown(-0.5), 0.0);
    assert_eq!(clamp_countdown(0.0), 0.0);
    assert_eq!(clamp_countdown(0.42), 0.42);
    assert_eq!(clamp_countdown(1.5), 1.0);
    assert_eq!(clamp_countdown(f32::NAN), 0.0);
    assert_eq!(clamp_countdown(f32::INFINITY), 0.0);
    assert_eq!(clamp_countdown(f32::NEG_INFINITY), 0.0);
}

#[test]
fn invalid_zero_viewport_returns_error() {
    let snapshot = build_full_snapshot(4, 4);
    assert_eq!(
        render_scene_grid_metrics(&snapshot, 0, 0),
        Err(SceneGridUiError::InvalidViewport {
            width: 0,
            height: 0
        })
    );
    assert_eq!(
        render_scene_grid_metrics(&snapshot, 0, 480),
        Err(SceneGridUiError::InvalidViewport {
            width: 0,
            height: 480
        })
    );
    assert_eq!(
        render_scene_grid_metrics(&snapshot, 640, 0),
        Err(SceneGridUiError::InvalidViewport {
            width: 640,
            height: 0
        })
    );
}

#[test]
fn over_budget_input_returns_primitive_budget_exceeded() {
    let mut snapshot = build_full_snapshot(2, 2);
    snapshot.cells.clear();
    for idx in 0..=SCENE_GRID_MAX_DRAW_PRIMITIVES {
        snapshot.cells.push(SceneGridCellView {
            track_index: idx % 8,
            scene_index: (idx / 8) % 16,
            label: String::new(),
            state_key: "state_playing",
            countdown_0_to_1: 0.25,
            active: true,
            queued: false,
        });
    }
    assert_eq!(
        render_scene_grid_metrics(&snapshot, 1280, 720),
        Err(SceneGridUiError::PrimitiveBudgetExceeded {
            count: SCENE_GRID_MAX_DRAW_PRIMITIVES + 1,
            limit: SCENE_GRID_MAX_DRAW_PRIMITIVES,
        })
    );
}

#[test]
fn track_arm_mute_solo_indicator_counts_match_snapshot() {
    let snapshot = SceneGridSnapshot {
        title_key: "panel_title",
        track_count: 5,
        scene_count: 2,
        active_scene_index: Some(1),
        cells: Vec::new(),
        armed_tracks: vec![true, false, true, false, false],
        muted_tracks: vec![false, true, true, false, true],
        soloed_tracks: vec![false, false, false, true, false],
    };
    assert_eq!(track_indicator_counts(&snapshot), (2, 3, 1));
}

#[test]
fn render_report_is_deterministic_and_reproducible() {
    let snapshot = build_full_snapshot(6, 8);
    let first = render_scene_grid_metrics(&snapshot, 1024, 640);
    let second = render_scene_grid_metrics(&snapshot, 1024, 640);
    assert_eq!(first, second);
}

#[test]
fn draw_commands_contain_no_rgba_colors_across_themes() {
    let snapshot = build_full_snapshot(4, 4);
    for theme_id in ALL_DAW_THEMES {
        let built = build_scene_grid_draw_commands(&snapshot, 960, 540, theme_id);
        assert!(built.is_ok());
        if let Ok((cmds, report)) = built {
            assert_eq!(report.rgba_literal_count, 0);
            for cmd in cmds {
                match cmd {
                    Draw2dCommand::Rect { fill, stroke, .. }
                    | Draw2dCommand::RoundedRect { fill, stroke, .. } => {
                        assert!(matches!(fill, Draw2dColor::Token(_)));
                        assert!(matches!(stroke, Draw2dColor::Token(_)));
                    }
                    Draw2dCommand::Line { color, .. } | Draw2dCommand::Text { color, .. } => {
                        assert!(matches!(color, Draw2dColor::Token(_)));
                    }
                    _ => {}
                }
            }
        }
    }
}
