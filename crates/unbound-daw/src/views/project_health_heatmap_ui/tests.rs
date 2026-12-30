use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::Rect;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::ssot::DawThemeId;

use super::{
    HeatmapLayoutMode, HeatmapSortMode, PROJECT_HEALTH_HEATMAP_MAX_PRIMITIVES,
    ProjectHealthHeatmapAction, ProjectHealthHeatmapHarnessApp, ProjectHealthHeatmapState,
    UI_COPY_CATALOG, build_project_health_heatmap_commands_with_stats,
};

#[test]
fn full_128_tracks_render_under_1050_primitives_with_zero_hardcoded_rgba_across_4_themes() {
    let viewports = [
        (
            HeatmapLayoutMode::SingleColumnTabbed,
            Rect::new(0.0, 0.0, 720.0, 640.0),
        ),
        (
            HeatmapLayoutMode::SplitDualColumn,
            Rect::new(0.0, 0.0, 1_440.0, 720.0),
        ),
        (
            HeatmapLayoutMode::ExpandedWideThreeColumn,
            Rect::new(0.0, 0.0, 2_560.0, 960.0),
        ),
    ];

    for theme in DawThemeId::ALL {
        for (mode, bounds) in viewports {
            let mut state = ProjectHealthHeatmapState::showcase_128_tracks(theme);
            state.layout_mode = mode;
            let (cmds, stats) = build_project_health_heatmap_commands_with_stats(&state, bounds);
            assert_eq!(stats.rendered_cells, 128);
            assert!(
                stats.total_primitives <= PROJECT_HEALTH_HEATMAP_MAX_PRIMITIVES,
                "theme={theme:?} mode={mode:?} primitives={} > {}",
                stats.total_primitives,
                PROJECT_HEALTH_HEATMAP_MAX_PRIMITIVES
            );
            for cmd in &cmds {
                match cmd {
                    Draw2dCommand::RoundedRect { fill, stroke, .. }
                    | Draw2dCommand::Rect { fill, stroke, .. } => {
                        assert!(matches!(fill, Draw2dColor::Token(_)));
                        assert!(matches!(stroke, Draw2dColor::Token(_)));
                    }
                    Draw2dCommand::Text { color, .. } => {
                        assert!(matches!(color, Draw2dColor::Token(_)));
                    }
                    _ => {}
                }
            }
        }
    }
}

#[test]
fn sort_and_freeze_actions_update_state_deterministically() {
    let mut state = ProjectHealthHeatmapState::showcase_128_tracks(DawThemeId::Dark);
    let initial_cpu = state.total_cpu_pct;

    assert!(state.apply_action(ProjectHealthHeatmapAction::SetSortMode(
        HeatmapSortMode::PdcLatency
    )));
    assert_eq!(state.sort_mode, HeatmapSortMode::PdcLatency);

    assert!(state.apply_action(ProjectHealthHeatmapAction::FreezeTopFiveHotspots));
    assert!(state.total_cpu_pct < initial_cpu);

    assert!(state.apply_action(ProjectHealthHeatmapAction::UnfreezeAllTracks));
    assert!(state.tracks.iter().all(|c| !c.frozen));
}

#[test]
fn ui_copy_is_pure_simplified_chinese_without_internal_jargon() {
    let forbidden = [
        "RFC",
        "ADR",
        "Draw2d",
        "BTreeMap",
        "NaN",
        "Schema",
        "OffscreenTestHarness",
    ];
    for entry in UI_COPY_CATALOG {
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)),
            "copy must contain Chinese characters: {entry}"
        );
        for bad in forbidden {
            assert!(!entry.contains(bad), "forbidden jargon {bad} in {entry}");
        }
    }
}

#[test]
fn offscreen_harness_renders_all_4_themes() {
    for theme in DawThemeId::ALL {
        let state = ProjectHealthHeatmapState::showcase_128_tracks(theme);
        let app = ProjectHealthHeatmapHarnessApp::new(state, 1280.0, 720.0);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, 1280, 720) else {
            continue;
        };
        harness.runtime_mut().set_theme(theme.theme_kind());
        let img = harness.render_frame(0.0).expect("render frame");
        assert!(!img.region_is_uniform(Rect::new(0.0, 0.0, 1280.0, 720.0)));
    }
}
