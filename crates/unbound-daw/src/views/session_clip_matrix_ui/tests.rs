use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};

use crate::views::session_clip_matrix_ui::copy::{
    UI_COPY_CATALOG, format_clip_flags_zh, format_countdown_beats_zh, format_global_tempo_zh,
    format_scene_override_zh, format_scene_title_zh, format_viewport_window_zh,
};
use crate::views::session_clip_matrix_ui::render::{
    KEY_SESSION_CLIP_MATRIX_CANVAS, KEY_SESSION_CLIP_MATRIX_ROOT,
    build_session_clip_matrix_commands, build_session_clip_matrix_commands_with_stats,
    build_session_clip_matrix_view, handle_pointer_event,
};
use crate::views::session_clip_matrix_ui::state::{
    CLIP_MATRIX_COLS, CLIP_MATRIX_ROWS, ClipPlaybackStatus, PointerPhase,
    SESSION_CLIP_MATRIX_MAX_PRIMITIVES, SessionClipMatrixAction, SessionClipMatrixLayout,
    SessionClipMatrixState, apply_matrix_action,
};
use crate::views::session_clip_matrix_ui::theme_bridge::SessionMatrixColors;
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;

struct SessionMatrixTestApp {
    state: SessionClipMatrixState,
    width: f32,
    height: f32,
}

impl SessionMatrixTestApp {
    fn new(state: SessionClipMatrixState, width: f32, height: f32) -> Self {
        Self {
            state,
            width,
            height,
        }
    }
}

impl Application for SessionMatrixTestApp {
    type State = SessionClipMatrixState;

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
        build_session_clip_matrix_view(state, Vec2::new(self.width, self.height), builder);
    }
}

fn source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/session_clip_matrix_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read session_clip_matrix_ui dir");
    for entry in entries {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            files.push(path);
        }
    }
    files.sort();
    files
}

#[test]
fn source_hygiene_guard() {
    let files = source_files();
    assert_eq!(files.len(), 6);
    let line_comment = concat!("/", "/");
    let block_comment = concat!("/", "*");
    let unsafe_kw = concat!("un", "safe ");
    let extern_kw = concat!("ex", "tern ");
    let hash_map = concat!("Hash", "Map");
    let hash_set = concat!("Hash", "Set");
    let unwrap_call = concat!(".un", "wrap(");
    let expect_call = concat!(".ex", "pect(");
    let panic_macro = concat!("pa", "nic!(");
    let todo_macro = concat!("to", "do!(");
    let unimpl_macro = concat!("unimple", "mented!(");
    let hardcoded_rgba = concat!("Draw2d", "Color::", "Rgba");
    let color_ctor_from = concat!("from_", "rgba");
    let color_ctor_new = concat!("Rgba8", "::new(");
    let color_ctor_rgb = concat!("Rgba8", "::rgb(");

    for path in files {
        let content = fs::read_to_string(&path).expect("read source file");
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        assert!(
            !content.contains(line_comment),
            "line comment in {file_name}"
        );
        assert!(
            !content.contains(block_comment),
            "block comment in {file_name}"
        );
        assert!(
            !content.contains(unsafe_kw),
            "forbidden keyword {unsafe_kw} in {file_name}"
        );
        assert!(
            !content.contains(extern_kw),
            "forbidden keyword {extern_kw} in {file_name}"
        );
        assert!(
            !content.contains(hash_map),
            "forbidden collection {hash_map} in {file_name}"
        );
        assert!(
            !content.contains(hash_set),
            "forbidden collection {hash_set} in {file_name}"
        );
        assert!(
            !content.contains(hardcoded_rgba),
            "hardcoded color {hardcoded_rgba} in {file_name}"
        );
        assert!(
            !content.contains(color_ctor_from),
            "hardcoded color ctor {color_ctor_from} in {file_name}"
        );
        assert!(
            !content.contains(color_ctor_new),
            "hardcoded color ctor {color_ctor_new} in {file_name}"
        );
        assert!(
            !content.contains(color_ctor_rgb),
            "hardcoded color ctor {color_ctor_rgb} in {file_name}"
        );
        if file_name != "tests.rs" {
            assert!(!content.contains(unwrap_call), "unwrap in {file_name}");
            assert!(!content.contains(expect_call), "expect in {file_name}");
            assert!(!content.contains(panic_macro), "panic in {file_name}");
            assert!(!content.contains(todo_macro), "todo in {file_name}");
            assert!(
                !content.contains(unimpl_macro),
                "unimplemented in {file_name}"
            );
        }
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let forbidden = [
        "TODO",
        "FIXME",
        "SESSION",
        "RFC",
        "Draw2dCommand",
        "OffscreenTestHarness",
        "StudioThemeTokens",
        "Ableton",
        "Bitwig",
        "Logic",
        "Legato",
        "Rec-Arm",
        concat!("un", "wrap"),
        concat!("pa", "nic"),
        concat!("Hash", "Map"),
    ];
    for &entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)),
            "copy entry must contain Chinese characters: {entry}"
        );
        for token in forbidden {
            assert!(
                !entry.contains(token),
                "forbidden jargon {token} found in copy entry: {entry}"
            );
        }
    }

    assert!(format_viewport_window_zh(0, 0, 64, 128).contains("轨道 1–8/64"));
    assert!(format_global_tempo_zh(124_000, 4, 4).contains("124.0"));
    assert!(format_scene_override_zh(Some(128_000), Some((6, 8))).contains("6/8"));
    assert!(format_countdown_beats_zh(2, false).contains("倒计 2拍"));
    assert!(format_countdown_beats_zh(2, true).contains("待停 2拍"));
    assert!(format_clip_flags_zh("触发", true, true).contains("连奏"));
    assert_eq!(format_scene_title_zh(0, "序曲引入"), "01 序曲引入");
}

#[test]
fn all_four_themes_wcag_contrast_audit() {
    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    for theme_id in themes {
        let colors = SessionMatrixColors::for_theme(theme_id);
        let min_body = theme_id.min_body_contrast_ratio();
        let text_on_panel = contrast_ratio(colors.text_primary, colors.panel_bg);
        let text_on_card = contrast_ratio(colors.text_primary, colors.card_bg);
        let text_on_canvas = contrast_ratio(colors.text_primary, colors.canvas_bg);
        let accent_on_canvas = contrast_ratio(colors.accent_primary, colors.canvas_bg);
        let success_on_card = contrast_ratio(colors.status_success, colors.card_bg);
        let warn_on_card = contrast_ratio(colors.status_warning, colors.card_bg);
        let err_on_card = contrast_ratio(colors.status_error, colors.card_bg);

        assert!(
            text_on_panel >= min_body,
            "text_on_panel failed for {theme_id:?}: {text_on_panel} < {min_body}"
        );
        assert!(
            text_on_card >= min_body,
            "text_on_card failed for {theme_id:?}: {text_on_card} < {min_body}"
        );
        assert!(
            text_on_canvas >= min_body,
            "text_on_canvas failed for {theme_id:?}: {text_on_canvas} < {min_body}"
        );
        assert!(
            accent_on_canvas >= 3.0,
            "accent_on_canvas failed for {theme_id:?}: {accent_on_canvas}"
        );
        assert!(
            success_on_card >= 3.0,
            "success_on_card failed for {theme_id:?}: {success_on_card}"
        );
        assert!(
            warn_on_card >= 3.0,
            "warn_on_card failed for {theme_id:?}: {warn_on_card}"
        );
        assert!(
            err_on_card >= 3.0,
            "err_on_card failed for {theme_id:?}: {err_on_card}"
        );
    }
}

#[test]
fn full_load_primitive_budget_four_themes_two_resolutions() {
    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    let viewports = [Vec2::new(1280.0, 800.0), Vec2::new(1024.0, 720.0)];

    for theme_id in themes {
        let states = [
            SessionClipMatrixState::default_idle(theme_id),
            SessionClipMatrixState::live_performance_showcase(theme_id),
            SessionClipMatrixState::full_load_stress_showcase(theme_id),
        ];
        for state in &states {
            for viewport in viewports {
                let layout = SessionClipMatrixLayout::compute(viewport);
                let last_col = layout.cell_rects[0][CLIP_MATRIX_COLS - 1];
                assert!(
                    last_col.origin.x + last_col.size.x < layout.scene_row_rects[0].origin.x,
                    "matrix cells must not overlap scene column"
                );
                let last_row = layout.cell_rects[CLIP_MATRIX_ROWS - 1][0];
                assert!(
                    last_row.origin.y + last_row.size.y < layout.track_stop_rects[0].origin.y,
                    "matrix cells must not overlap bottom stop bar"
                );

                let (cmds, stats) =
                    build_session_clip_matrix_commands_with_stats(state, viewport, theme_id);
                let direct_cmds = build_session_clip_matrix_commands(state, viewport, theme_id);
                assert_eq!(cmds.len(), direct_cmds.len());
                assert_eq!(cmds.len(), stats.total_primitives);
                assert!(
                    stats.total_primitives <= SESSION_CLIP_MATRIX_MAX_PRIMITIVES,
                    "total primitives exceeded 1350: {}",
                    stats.total_primitives
                );
                assert!(stats.total_primitives >= 180);
            }
        }
    }
}

#[test]
fn interactive_pointer_hit_testing_and_state_transitions() {
    let viewport = Vec2::new(1280.0, 800.0);
    let layout = SessionClipMatrixLayout::compute(viewport);
    let mut state = SessionClipMatrixState::live_performance_showcase(DawThemeId::Dark);

    let cell_pt = Vec2::new(
        layout.cell_rects[0][1].origin.x + 12.0,
        layout.cell_rects[0][1].origin.y + 12.0,
    );
    let action = handle_pointer_event(viewport, cell_pt, PointerPhase::Down);
    assert_eq!(
        action,
        Some(SessionClipMatrixAction::TriggerClip {
            track_index: 1,
            scene_index: 0,
        })
    );
    if let Some(a) = action {
        apply_matrix_action(&mut state, &a);
    }
    assert_eq!(state.selected_slot, (1, 0));
    assert_eq!(state.slots[0][1].status, ClipPlaybackStatus::Queued);

    let scene_pt = Vec2::new(
        layout.scene_launch_rects[3].origin.x + 10.0,
        layout.scene_launch_rects[3].origin.y + 8.0,
    );
    let action = handle_pointer_event(viewport, scene_pt, PointerPhase::Down);
    assert_eq!(action, Some(SessionClipMatrixAction::LaunchScene(3)));
    if let Some(a) = action {
        apply_matrix_action(&mut state, &a);
    }
    assert!(state.scenes[3].active);
    assert_eq!(state.global_bpm_milli, 128_000);

    let mute_pt = Vec2::new(
        layout.track_mute_rects[0].origin.x + 6.0,
        layout.track_mute_rects[0].origin.y + 6.0,
    );
    let action = handle_pointer_event(viewport, mute_pt, PointerPhase::Down);
    assert_eq!(action, Some(SessionClipMatrixAction::ToggleTrackMute(0)));
    if let Some(a) = action {
        apply_matrix_action(&mut state, &a);
    }
    assert!(state.tracks[0].muted);

    let solo_pt = Vec2::new(
        layout.track_solo_rects[1].origin.x + 6.0,
        layout.track_solo_rects[1].origin.y + 6.0,
    );
    let action = handle_pointer_event(viewport, solo_pt, PointerPhase::Down);
    assert_eq!(action, Some(SessionClipMatrixAction::ToggleTrackSolo(1)));
    if let Some(a) = action {
        apply_matrix_action(&mut state, &a);
    }
    assert!(state.tracks[1].soloed);

    let arm_pt = Vec2::new(
        layout.track_arm_rects[2].origin.x + 6.0,
        layout.track_arm_rects[2].origin.y + 6.0,
    );
    let action = handle_pointer_event(viewport, arm_pt, PointerPhase::Down);
    assert_eq!(action, Some(SessionClipMatrixAction::ToggleTrackArm(2)));
    if let Some(a) = action {
        apply_matrix_action(&mut state, &a);
    }
    assert!(state.tracks[2].armed);

    let pan_right_pt = Vec2::new(
        layout.pan_right_rect.origin.x + 10.0,
        layout.pan_right_rect.origin.y + 10.0,
    );
    let action = handle_pointer_event(viewport, pan_right_pt, PointerPhase::Down);
    assert_eq!(action, Some(SessionClipMatrixAction::PanTracks(1)));
    if let Some(a) = action {
        apply_matrix_action(&mut state, &a);
    }
    assert_eq!(state.track_offset, 1);

    let pan_down_pt = Vec2::new(
        layout.pan_down_rect.origin.x + 10.0,
        layout.pan_down_rect.origin.y + 10.0,
    );
    let action = handle_pointer_event(viewport, pan_down_pt, PointerPhase::Down);
    assert_eq!(action, Some(SessionClipMatrixAction::PanScenes(1)));
    if let Some(a) = action {
        apply_matrix_action(&mut state, &a);
    }
    assert_eq!(state.scene_offset, 1);

    let stop_track_pt = Vec2::new(
        layout.track_stop_rects[0].origin.x + 10.0,
        layout.track_stop_rects[0].origin.y + 10.0,
    );
    let action = handle_pointer_event(viewport, stop_track_pt, PointerPhase::Down);
    assert_eq!(action, Some(SessionClipMatrixAction::StopTrack(0)));
    if let Some(a) = action {
        apply_matrix_action(&mut state, &a);
    }
    assert!(!state.track_has_active_clip(0));

    let stop_all_pt = Vec2::new(
        layout.stop_all_rect.origin.x + 12.0,
        layout.stop_all_rect.origin.y + 10.0,
    );
    let action = handle_pointer_event(viewport, stop_all_pt, PointerPhase::Down);
    assert_eq!(action, Some(SessionClipMatrixAction::StopAll));
    if let Some(a) = action {
        apply_matrix_action(&mut state, &a);
    }
    assert!(!state.scenes[3].active);
    for col in 0..CLIP_MATRIX_COLS {
        assert!(!state.track_has_active_clip(col));
    }

    let prev_phase = state.blink_phase;
    apply_matrix_action(
        &mut state,
        &SessionClipMatrixAction::AdvanceAnimation { dt_sec: 0.2 },
    );
    assert!((state.blink_phase - prev_phase).abs() > 0.1);
}

#[test]
fn offscreen_render_visual_acceptance() {
    let capture_dir = std::env::var_os("SESSION_CLIP_MATRIX_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create session clip matrix capture dir");
    }

    let cases = [
        (
            "session_clip_matrix_dark_1280x800",
            DawThemeId::Dark,
            SessionClipMatrixState::live_performance_showcase(DawThemeId::Dark),
        ),
        (
            "session_clip_matrix_light_1280x800",
            DawThemeId::Light,
            SessionClipMatrixState::live_performance_showcase(DawThemeId::Light),
        ),
        (
            "session_clip_matrix_warm_analog_1280x800",
            DawThemeId::WarmAnalog,
            SessionClipMatrixState::live_performance_showcase(DawThemeId::WarmAnalog),
        ),
        (
            "session_clip_matrix_high_contrast_1280x800",
            DawThemeId::HighContrast,
            SessionClipMatrixState::live_performance_showcase(DawThemeId::HighContrast),
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id, state) in cases {
        let app = SessionMatrixTestApp::new(state, 1280.0, 800.0);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, 1280, 800) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render session clip matrix frame");

        let full_rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_SESSION_CLIP_MATRIX_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_SESSION_CLIP_MATRIX_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save session clip matrix png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        let full_rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
    }
}
