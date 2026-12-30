mod views {
    pub use unbound_daw::views::studio_theme;
}

#[path = "../src/views/liveloop_scene_grid_ui/mod.rs"]
mod liveloop_scene_grid_ui;

use std::collections::BTreeSet;

use unbound_daw::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::Rect;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use liveloop_scene_grid_ui::{
    ALL_DAW_THEMES, CellPlaybackState, SCENE_GRID_MAX_DRAW_PRIMITIVES,
    SCENE_GRID_VISIBLE_SCENE_CAP, SCENE_GRID_VISIBLE_TRACK_CAP, SceneGridCellView,
    SceneGridSnapshot, SceneGridThemeTokens, SceneGridUiError, UI_COPY_CATALOG, all_theme_tokens,
    build_scene_grid_draw_commands, canonical_state_key, clamp_countdown, classify_cell_state,
    copy_text, format_scene_label, format_track_label, render_scene_grid_metrics, state_label,
    track_indicator_counts,
};

fn pack_rgba(r: u8, g: u8, b: u8, a: u8) -> u32 {
    ((r as u32) << 24) | ((g as u32) << 16) | ((b as u32) << 8) | (a as u32)
}

fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}

fn rects_overlap(a: Rect, b: Rect) -> bool {
    a.origin.x < b.origin.x + b.size.x
        && a.origin.x + a.size.x > b.origin.x
        && a.origin.y < b.origin.y + b.size.y
        && a.origin.y + a.size.y > b.origin.y
}

fn is_cjk_ideograph(ch: char) -> bool {
    ('\u{4e00}'..='\u{9fff}').contains(&ch)
}

fn make_snapshot(track_count: usize, scene_count: usize) -> SceneGridSnapshot {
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
                label: String::new(),
                state_key,
                countdown_0_to_1: if state_key == "state_queued" || state_key == "state_recording" {
                    0.5
                } else {
                    0.0
                },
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

fn extract_rounded_rects(cmds: &[Draw2dCommand]) -> Vec<Rect> {
    let mut out = Vec::new();
    for cmd in cmds {
        if let Draw2dCommand::RoundedRect { rect, .. } = cmd {
            out.push(*rect);
        }
    }
    out
}

#[test]
fn four_themes_match_studio_theme_tokens_and_are_distinct() {
    let target_themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    assert_eq!(ALL_DAW_THEMES, target_themes);
    let table = all_theme_tokens();
    assert_eq!(table.len(), 4);

    let mut canvas_colors = BTreeSet::new();
    let mut panel_colors = BTreeSet::new();
    for (idx, theme_id) in ALL_DAW_THEMES.into_iter().enumerate() {
        let studio = StudioThemeTokens::for_theme(theme_id);
        let tokens = SceneGridThemeTokens::for_theme(theme_id);
        assert_eq!(table[idx], tokens);
        assert_eq!(tokens.theme_id, studio.id);
        assert_eq!(
            tokens.surface_canvas,
            pack_rgba(
                studio.surface.canvas.r,
                studio.surface.canvas.g,
                studio.surface.canvas.b,
                studio.surface.canvas.a,
            )
        );
        assert_eq!(
            tokens.surface_panel,
            pack_rgba(
                studio.surface.panel.r,
                studio.surface.panel.g,
                studio.surface.panel.b,
                studio.surface.panel.a,
            )
        );
        assert_eq!(tokens.rgba_literal_count, 0);
        canvas_colors.insert(tokens.surface_canvas);
        panel_colors.insert(tokens.surface_panel);
    }
    assert_eq!(canvas_colors.len(), 4);
    assert_eq!(panel_colors.len(), 4);
}

#[test]
fn transparent_borders_use_token_none_and_zero_rgba_colors() {
    let snapshot = make_snapshot(4, 4);
    for theme_id in ALL_DAW_THEMES {
        let theme = SceneGridThemeTokens::for_theme(theme_id);
        assert_eq!(theme.border_none, Draw2dColor::Token(Token::NONE));
        assert_eq!(theme.rgba_literal_count, 0);

        let built = build_scene_grid_draw_commands(&snapshot, 1280, 720, theme_id);
        assert!(built.is_ok());
        if let Ok((cmds, report)) = built {
            assert_eq!(report.rgba_literal_count, 0);
            let mut zero_stroke_count = 0usize;
            for cmd in &cmds {
                match cmd {
                    Draw2dCommand::Rect {
                        fill,
                        stroke,
                        stroke_width,
                        ..
                    }
                    | Draw2dCommand::RoundedRect {
                        fill,
                        stroke,
                        stroke_width,
                        ..
                    } => {
                        assert!(matches!(fill, Draw2dColor::Token(_)));
                        assert!(matches!(stroke, Draw2dColor::Token(_)));
                        if *stroke_width == 0.0 {
                            assert_eq!(*stroke, Draw2dColor::Token(Token::NONE));
                            zero_stroke_count = zero_stroke_count.saturating_add(1);
                        } else {
                            assert_ne!(*stroke, Draw2dColor::Token(Token::NONE));
                        }
                    }
                    Draw2dCommand::Line { color, .. } | Draw2dCommand::Text { color, .. } => {
                        assert!(matches!(color, Draw2dColor::Token(_)));
                    }
                    _ => {}
                }
            }
            assert!(zero_stroke_count > 0);
        }
    }
}

#[test]
fn primitive_budget_enforced_and_report_counters_consistent() {
    assert_eq!(SCENE_GRID_MAX_DRAW_PRIMITIVES, 1150);
    assert_eq!(SCENE_GRID_VISIBLE_TRACK_CAP, 8);
    assert_eq!(SCENE_GRID_VISIBLE_SCENE_CAP, 16);

    let full = make_snapshot(16, 32);
    let built = build_scene_grid_draw_commands(&full, 1280, 720, DawThemeId::Dark);
    assert!(built.is_ok());
    if let Ok((cmds, report)) = built {
        assert_eq!(report.primitive_count, cmds.len());
        assert!(report.primitive_count <= SCENE_GRID_MAX_DRAW_PRIMITIVES);
        assert_eq!(
            report.primitive_count,
            report
                .rect_count
                .saturating_add(report.text_count)
                .saturating_add(report.progress_count)
        );
        assert_eq!(report.rgba_literal_count, 0);
        assert!(report.theme_token_refs >= report.primitive_count);
        assert!(report.progress_count > 0);
    }

    let metrics = render_scene_grid_metrics(&full, 1280, 720);
    assert!(metrics.is_ok());
    if let Ok(report) = metrics {
        assert!(report.primitive_count <= SCENE_GRID_MAX_DRAW_PRIMITIVES);
    }
}

#[test]
fn boundary_viewports_and_invalid_zero_viewports() {
    let snapshot = make_snapshot(4, 4);
    for (width, height) in [(1, 1), (320, 240), (640, 360), (1280, 720), (1920, 1080)] {
        let built = build_scene_grid_draw_commands(&snapshot, width, height, DawThemeId::Dark);
        assert!(built.is_ok());
        if let Ok((_cmds, report)) = built {
            assert!(report.primitive_count <= SCENE_GRID_MAX_DRAW_PRIMITIVES);
        }
    }

    assert_eq!(
        render_scene_grid_metrics(&snapshot, 0, 0),
        Err(SceneGridUiError::InvalidViewport {
            width: 0,
            height: 0
        })
    );
    assert_eq!(
        render_scene_grid_metrics(&snapshot, 0, 720),
        Err(SceneGridUiError::InvalidViewport {
            width: 0,
            height: 720
        })
    );
    assert_eq!(
        render_scene_grid_metrics(&snapshot, 1280, 0),
        Err(SceneGridUiError::InvalidViewport {
            width: 1280,
            height: 0
        })
    );
}

#[test]
fn over_budget_snapshot_rejected() {
    let mut snapshot = SceneGridSnapshot::default();
    for idx in 0..=SCENE_GRID_MAX_DRAW_PRIMITIVES {
        snapshot.cells.push(SceneGridCellView {
            track_index: idx % SCENE_GRID_VISIBLE_TRACK_CAP,
            scene_index: (idx / SCENE_GRID_VISIBLE_TRACK_CAP) % SCENE_GRID_VISIBLE_SCENE_CAP,
            label: String::new(),
            state_key: "state_playing",
            countdown_0_to_1: 0.25,
            active: true,
            queued: false,
        });
    }
    assert_eq!(
        build_scene_grid_draw_commands(&snapshot, 1280, 720, DawThemeId::Dark),
        Err(SceneGridUiError::PrimitiveBudgetExceeded {
            count: SCENE_GRID_MAX_DRAW_PRIMITIVES + 1,
            limit: SCENE_GRID_MAX_DRAW_PRIMITIVES,
        })
    );
}

#[test]
fn hit_testing_cells_scenes_bounds_and_clipping() {
    let viewport_w = 1280u32;
    let viewport_h = 720u32;
    let width = viewport_w as f32;
    let height = viewport_h as f32;
    let header_h = 36.0_f32.min(height * 0.25).max(16.0);
    let scene_col_w = 88.0_f32.min(width * 0.22).max(32.0);
    let track_hdr_h = 32.0_f32.min((height - header_h) * 0.2).max(14.0);

    let mut snapshot = make_snapshot(4, 4);
    snapshot.cells.push(SceneGridCellView {
        track_index: 9,
        scene_index: 0,
        label: String::new(),
        state_key: "state_playing",
        countdown_0_to_1: 0.5,
        active: true,
        queued: false,
    });
    snapshot.cells.push(SceneGridCellView {
        track_index: 0,
        scene_index: 20,
        label: String::new(),
        state_key: "state_recording",
        countdown_0_to_1: 0.5,
        active: true,
        queued: false,
    });

    let built = build_scene_grid_draw_commands(&snapshot, viewport_w, viewport_h, DawThemeId::Dark);
    assert!(built.is_ok());
    if let Ok((cmds, _report)) = built {
        let rounded = extract_rounded_rects(&cmds);
        assert_eq!(rounded.len(), 4 + 16);

        let scene_rects = &rounded[..4];
        let cell_rects = &rounded[4..];

        for (scene_idx, rect) in scene_rects.iter().enumerate() {
            assert!(rect.origin.x >= 0.0);
            assert!(rect.origin.x + rect.size.x <= scene_col_w);
            assert!(rect.origin.y >= header_h + track_hdr_h);
            assert!(rect.origin.y + rect.size.y <= height);
            let cx = rect.origin.x + rect.size.x * 0.5;
            let cy = rect.origin.y + rect.size.y * 0.5;
            let hits: Vec<usize> = scene_rects
                .iter()
                .enumerate()
                .filter(|(_i, r)| rect_contains(**r, cx, cy))
                .map(|(i, _r)| i)
                .collect();
            assert_eq!(hits, vec![scene_idx]);
        }

        for (idx, rect) in cell_rects.iter().enumerate() {
            assert!(rect.origin.x >= scene_col_w);
            assert!(rect.origin.y >= header_h + track_hdr_h);
            assert!(rect.origin.x + rect.size.x <= width);
            assert!(rect.origin.y + rect.size.y <= height);
            assert!(rect.size.x > 0.0 && rect.size.y > 0.0);
            let cx = rect.origin.x + rect.size.x * 0.5;
            let cy = rect.origin.y + rect.size.y * 0.5;
            let hits: Vec<usize> = cell_rects
                .iter()
                .enumerate()
                .filter(|(_i, r)| rect_contains(**r, cx, cy))
                .map(|(i, _r)| i)
                .collect();
            assert_eq!(hits, vec![idx]);
            for (other_idx, other) in cell_rects.iter().enumerate() {
                if other_idx != idx {
                    assert!(!rects_overlap(*rect, *other));
                }
            }
        }

        for (ox, oy) in [
            (-10.0, 100.0),
            (1300.0, 100.0),
            (400.0, -5.0),
            (400.0, 740.0),
        ] {
            assert!(rounded.iter().all(|r| !rect_contains(*r, ox, oy)));
        }
        assert!(rounded.iter().all(|r| !rect_contains(*r, 200.0, 10.0)));
    }
}

#[test]
fn state_classification_lifecycle_transitions_and_progress_bars() {
    let cases = [
        ("state_empty", "empty", CellPlaybackState::Empty, "空槽位"),
        (
            "state_recording",
            "recording",
            CellPlaybackState::Recording,
            "录音中",
        ),
        (
            "state_overdub",
            "overdub",
            CellPlaybackState::Overdub,
            "叠录中",
        ),
        (
            "state_playing",
            "playing",
            CellPlaybackState::Playing,
            "播放中",
        ),
        (
            "state_queued",
            "queued",
            CellPlaybackState::Queued,
            "等待量化",
        ),
        (
            "state_stopped",
            "stopped",
            CellPlaybackState::Stopped,
            "已停止",
        ),
    ];

    for (canonical, short, target_state, target_label) in cases {
        assert_eq!(classify_cell_state(canonical), target_state);
        assert_eq!(classify_cell_state(short), target_state);
        assert_eq!(canonical_state_key(canonical), canonical);
        assert_eq!(canonical_state_key(short), canonical);
        assert_eq!(state_label(canonical), target_label);
        assert_eq!(state_label(short), target_label);
    }

    assert_eq!(
        classify_cell_state("unknown_state"),
        CellPlaybackState::Empty
    );
    assert_eq!(canonical_state_key("unknown_state"), "state_empty");
    assert_eq!(state_label("unknown_state"), "空槽位");

    let lifecycle = [
        ("state_empty", 0.0, false, false, 0usize),
        ("state_queued", 0.0, false, true, 2usize),
        ("state_recording", 0.4, true, false, 2usize),
        ("state_playing", 0.0, true, false, 0usize),
        ("state_overdub", 0.8, true, false, 2usize),
        ("state_stopped", 0.0, false, false, 0usize),
        ("state_empty", 0.0, false, false, 0usize),
    ];

    for (state_key, countdown, active, queued, target_progress) in lifecycle {
        let snapshot = SceneGridSnapshot {
            title_key: "panel_title",
            track_count: 1,
            scene_count: 1,
            active_scene_index: Some(0),
            cells: vec![SceneGridCellView {
                track_index: 0,
                scene_index: 0,
                label: String::new(),
                state_key,
                countdown_0_to_1: countdown,
                active,
                queued,
            }],
            armed_tracks: vec![active],
            muted_tracks: vec![false],
            soloed_tracks: vec![false],
        };
        let report = render_scene_grid_metrics(&snapshot, 800, 480);
        assert!(report.is_ok());
        if let Ok(metrics) = report {
            assert_eq!(metrics.progress_count, target_progress);
        }
    }
}

#[test]
fn countdown_clamping_and_track_indicator_counts() {
    assert_eq!(clamp_countdown(-1.5), 0.0);
    assert_eq!(clamp_countdown(-0.001), 0.0);
    assert_eq!(clamp_countdown(0.0), 0.0);
    assert_eq!(clamp_countdown(0.35), 0.35);
    assert_eq!(clamp_countdown(1.0), 1.0);
    assert_eq!(clamp_countdown(2.0), 1.0);
    assert_eq!(clamp_countdown(f32::NAN), 0.0);
    assert_eq!(clamp_countdown(f32::INFINITY), 0.0);
    assert_eq!(clamp_countdown(f32::NEG_INFINITY), 0.0);

    let snapshot = SceneGridSnapshot {
        title_key: "panel_title",
        track_count: 6,
        scene_count: 3,
        active_scene_index: None,
        cells: Vec::new(),
        armed_tracks: vec![true, true, false],
        muted_tracks: vec![false, true, true, true],
        soloed_tracks: Vec::new(),
    };
    assert_eq!(track_indicator_counts(&snapshot), (2, 3, 0));
}

#[test]
fn copy_catalog_is_100_percent_simplified_chinese_and_unique() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let mut keys = BTreeSet::new();
    let banned_substrings = ["TODO", "TBD", "FIXME", "crates/", ".rs", "::"];

    for entry in UI_COPY_CATALOG {
        assert!(!entry.key.is_empty());
        assert!(keys.insert(entry.key));
        assert!(
            entry
                .key
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        );
        assert!(!entry.zh_cn.is_empty());
        assert_eq!(entry.zh_cn, entry.zh_cn.trim());
        assert!(entry.zh_cn.chars().any(is_cjk_ideograph));
        assert!(entry.zh_cn.chars().all(|ch| !ch.is_ascii_alphabetic()));
        for term in banned_substrings {
            assert!(!entry.zh_cn.contains(term));
        }
    }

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
        ("track_prefix", "音轨"),
        ("scene_prefix", "场景"),
        ("active_scene", "当前场景"),
        ("quantize_progress", "量化倒计时"),
    ];
    for (key, target_zh) in required {
        assert_eq!(copy_text(key), target_zh);
    }
}

#[test]
fn copy_helpers_format_labels_and_fallback_safely() {
    assert_eq!(copy_text("nonexistent_key"), "现场循环场景矩阵");
    assert_eq!(format_track_label(0), "音轨1");
    assert_eq!(format_track_label(7), "音轨8");
    assert!(format_track_label(usize::MAX).starts_with("音轨"));
    assert_eq!(format_scene_label(0), "场景1");
    assert_eq!(format_scene_label(15), "场景16");
    assert!(format_scene_label(usize::MAX).starts_with("场景"));
}

#[test]
fn theme_state_fill_and_progress_token_mappings() {
    for theme_id in ALL_DAW_THEMES {
        let theme = SceneGridThemeTokens::for_theme(theme_id);
        assert_eq!(theme.fill_for_state("state_empty"), theme.cell_empty_fill);
        assert_eq!(
            theme.fill_for_state("state_recording"),
            theme.cell_recording_fill
        );
        assert_eq!(
            theme.fill_for_state("state_overdub"),
            theme.cell_overdub_fill
        );
        assert_eq!(
            theme.fill_for_state("state_playing"),
            theme.cell_playing_fill
        );
        assert_eq!(theme.fill_for_state("state_queued"), theme.cell_queued_fill);
        assert_eq!(
            theme.fill_for_state("state_stopped"),
            theme.cell_stopped_fill
        );
        assert_eq!(theme.fill_for_state("other"), theme.cell_empty_fill);

        assert_eq!(
            theme.progress_for_state("state_recording"),
            theme.progress_recording
        );
        assert_eq!(
            theme.progress_for_state("state_overdub"),
            theme.progress_queued
        );
        assert_eq!(
            theme.progress_for_state("state_queued"),
            theme.progress_queued
        );
        assert_eq!(
            theme.progress_for_state("state_playing"),
            theme.progress_playing
        );
    }
}

#[test]
fn render_is_deterministic_across_all_four_themes() {
    let snapshot = make_snapshot(8, 12);
    for theme_id in ALL_DAW_THEMES {
        let first = build_scene_grid_draw_commands(&snapshot, 1280, 720, theme_id);
        let second = build_scene_grid_draw_commands(&snapshot, 1280, 720, theme_id);
        assert!(first.is_ok());
        assert!(second.is_ok());
        if let (Ok((cmds_a, report_a)), Ok((cmds_b, report_b))) = (first, second) {
            assert_eq!(report_a, report_b);
            assert_eq!(cmds_a.len(), cmds_b.len());
            assert_eq!(report_a.primitive_count, cmds_a.len());
        }
    }
}
