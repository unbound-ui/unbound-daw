use unbound_app::AppRuntime;
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw_core::model::BusTarget;
use unbound_ui::math::{Rect, Vec2};

use super::copy::UI_COPY_CATALOG;
use super::render::{MixErgonomicsHarnessApp, build_strip_workbench_canvas_commands};
use super::state::MixErgonomicsViewState;
use super::types::{
    KEY_MIX_BATCH_BAR, KEY_MIX_ERGO_ROOT, KEY_MIX_INSPECTOR_PANEL, KEY_MIX_SNAPSHOT_BAR,
    KEY_MIX_STRIP_CANVAS, MAX_MIX_ERGO_FRAME_PRIMITIVES, MixErgonomicsAction, MixErgonomicsTheme,
    MixErgonomicsViewportMetrics,
};

fn rects_overlap(a: Rect, b: Rect) -> bool {
    let x_overlap =
        a.origin.x < b.origin.x + b.size.x - 0.5 && b.origin.x < a.origin.x + a.size.x - 0.5;
    let y_overlap =
        a.origin.y < b.origin.y + b.size.y - 0.5 && b.origin.y < a.origin.y + a.size.y - 0.5;
    x_overlap && y_overlap
}

#[test]
fn mix_ergonomics_ui_copy_is_natural_chinese_without_jargon() {
    let forbidden = [
        "ADR",
        "Issue",
        "PR",
        "unbound-ui",
        "Vulkan",
        "FFI",
        "MCP",
        "Clutch",
        "Recall Scope",
        "Link Group",
        "Snapshot",
        "Clear All",
        "ViewBuilder",
        "OffscreenTestHarness",
    ];
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)),
            "copy entry must contain Chinese characters: '{entry}'"
        );
        for term in forbidden {
            assert!(
                !entry.contains(term),
                "forbidden jargon '{term}' found in '{entry}'"
            );
        }
    }
}

#[test]
fn mix_ergonomics_view_actions_exercise_full_workflow() {
    let mut state = MixErgonomicsViewState::demo_studio_session(MixErgonomicsTheme::DarkStudio);
    let tracks = state.core.strip_order.clone();
    let initial_gain_0 = state.project.tracks[&tracks[0]].gain_db.get();
    let initial_gain_1 = state.project.tracks[&tracks[1]].gain_db.get();

    state
        .apply_action(MixErgonomicsAction::AdjustLinkedFader {
            track_id: tracks[0],
            delta_db: 2.0,
        })
        .expect("linked fader");
    assert!((state.project.tracks[&tracks[0]].gain_db.get() - (initial_gain_0 + 2.0)).abs() < 1e-6);
    assert!((state.project.tracks[&tracks[1]].gain_db.get() - (initial_gain_1 + 2.0)).abs() < 1e-6);

    state
        .apply_action(MixErgonomicsAction::ToggleClutch)
        .expect("toggle clutch");
    assert!(state.core.clutch_active);
    state
        .apply_action(MixErgonomicsAction::AdjustLinkedFader {
            track_id: tracks[0],
            delta_db: -1.5,
        })
        .expect("clutch trim");
    assert!((state.project.tracks[&tracks[0]].gain_db.get() - (initial_gain_0 + 0.5)).abs() < 1e-6);
    assert!((state.project.tracks[&tracks[1]].gain_db.get() - (initial_gain_1 + 2.0)).abs() < 1e-6);

    state
        .apply_action(MixErgonomicsAction::CommitReorder {
            track_id: tracks[3],
            target_index: 0,
        })
        .expect("commit reorder");
    assert_eq!(state.core.strip_order[0], tracks[3]);

    state
        .apply_action(MixErgonomicsAction::ToggleAbSnapshot)
        .expect("toggle A/B");
    assert_eq!(state.core.active_snapshot_slot, Some(1));

    assert!(state.active_solo_count() > 0);
    state
        .apply_action(MixErgonomicsAction::ToggleClearAllSolo)
        .expect("clear solo");
    assert_eq!(state.active_solo_count(), 0);
    state
        .apply_action(MixErgonomicsAction::ToggleClearAllSolo)
        .expect("restore solo");
    assert!(state.active_solo_count() > 0);

    state
        .apply_action(MixErgonomicsAction::BatchAssignOutput(BusTarget::Master))
        .expect("batch route master");
    for tid in &state.selected_tracks {
        assert_eq!(state.project.tracks[tid].output_target, BusTarget::Master);
    }

    state.apply_action(MixErgonomicsAction::Undo).expect("undo");
    assert!(state.history.can_redo());
}

#[test]
fn mix_ergonomics_draw_commands_and_frame_primitives_stay_under_budget() {
    for (w, h) in [(1_280.0_f32, 800.0_f32), (1_024.0_f32, 720.0_f32)] {
        let metrics = MixErgonomicsViewportMetrics::from_viewport(w, h, 1.5);
        let state = MixErgonomicsViewState::demo_studio_session(MixErgonomicsTheme::DarkStudio);
        let cmds = build_strip_workbench_canvas_commands(
            &state,
            metrics.strip_canvas_size,
            metrics.compact,
        );
        assert!(!cmds.is_empty());
        assert!(cmds.len() < 320, "canvas commands {} too high", cmds.len());

        let app = MixErgonomicsHarnessApp::new(state, w, h, 1.5);
        let mut runtime = AppRuntime::new(app, Vec2::new(w, h));
        let frame = runtime.frame(0.0);
        assert!(frame.primitives > 0);
        assert!(
            frame.primitives < MAX_MIX_ERGO_FRAME_PRIMITIVES,
            "viewport {w}x{h} primitives={} exceeded {}",
            frame.primitives,
            MAX_MIX_ERGO_FRAME_PRIMITIVES
        );
    }
}

#[test]
fn mix_ergonomics_offscreen_render_dual_themes_and_viewports() {
    let capture_dir = std::env::var_os("MIX_ERGONOMICS_CAPTURE_DIR").map(std::path::PathBuf::from);
    if let Some(dir) = &capture_dir {
        std::fs::create_dir_all(dir).expect("create capture dir");
    }

    let cases = [
        (
            "mix_ergonomics_1280x800_dark",
            1280u32,
            800u32,
            1.5_f32,
            MixErgonomicsTheme::DarkStudio,
        ),
        (
            "mix_ergonomics_1280x800_light",
            1280u32,
            800u32,
            1.5_f32,
            MixErgonomicsTheme::LightStudio,
        ),
        (
            "mix_ergonomics_1024x720_dark",
            1024u32,
            720u32,
            1.5_f32,
            MixErgonomicsTheme::DarkStudio,
        ),
        (
            "mix_ergonomics_1024x720_light",
            1024u32,
            720u32,
            1.5_f32,
            MixErgonomicsTheme::LightStudio,
        ),
    ];

    let mut standard_dark_img = None;
    for (name, w, h, scale, theme) in cases {
        let state = MixErgonomicsViewState::demo_studio_session(theme);
        let app = MixErgonomicsHarnessApp::new(state, w as f32, h as f32, scale);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, w, h) else {
            return;
        };
        harness.runtime_mut().set_theme(theme.theme_kind());
        let img = harness.render_frame(0.0).expect("render offscreen frame");

        let root_rect = harness
            .runtime_mut()
            .widget_rect(KEY_MIX_ERGO_ROOT)
            .expect("root rect");
        let snapshot_bar_rect = harness
            .runtime_mut()
            .widget_rect(KEY_MIX_SNAPSHOT_BAR)
            .expect("snapshot bar rect");
        let canvas_rect = harness
            .runtime_mut()
            .widget_rect(KEY_MIX_STRIP_CANVAS)
            .expect("strip canvas rect");
        let inspector_rect = harness
            .runtime_mut()
            .widget_rect(KEY_MIX_INSPECTOR_PANEL)
            .expect("inspector rect");
        let batch_bar_rect = harness
            .runtime_mut()
            .widget_rect(KEY_MIX_BATCH_BAR)
            .expect("batch bar rect");

        assert!(root_rect.size.x >= 1000.0);
        assert!(snapshot_bar_rect.size.y >= 44.0);
        assert!(canvas_rect.size.x >= 520.0);
        assert!(inspector_rect.size.x >= 240.0);
        assert!(batch_bar_rect.size.y >= 44.0);

        assert!(!rects_overlap(snapshot_bar_rect, canvas_rect));
        assert!(!rects_overlap(snapshot_bar_rect, inspector_rect));
        assert!(!rects_overlap(canvas_rect, inspector_rect));
        assert!(!rects_overlap(canvas_rect, batch_bar_rect));
        assert!(!rects_overlap(inspector_rect, batch_bar_rect));

        let full_rect = Rect::new(0.0, 0.0, w as f32, h as f32);
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save screenshot png");
        }

        if name == "mix_ergonomics_1280x800_dark" {
            standard_dark_img = Some(img);
        } else if name == "mix_ergonomics_1280x800_light"
            && let Some(dark_img) = &standard_dark_img
        {
            assert!(img.diff_region_ratio(dark_img, full_rect, 4) > 0.05);
        }
    }
}
