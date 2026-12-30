use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};

use crate::views::session_launch_inspector_ui::copy::{
    UI_COPY_CATALOG, format_bpm_readout, format_branch_target, format_captured_segments,
    format_chance_split, format_clip_coords, format_follow_timing, format_phase_error_badge,
    format_scene_range, format_snapshot_meta, format_tap_count_badge, format_time_signature,
};
use crate::views::session_launch_inspector_ui::{
    ARRANGEMENT_BAR_MAX_PRIMITIVES, ClipLaunchModeOption, FollowActionKind,
    GLOBAL_BAR_MAX_PRIMITIVES, KEY_SESSION_LAUNCH_INSPECTOR_CANVAS,
    KEY_SESSION_LAUNCH_INSPECTOR_ROOT, LAUNCH_INSPECTOR_MAX_PRIMITIVES, LaunchQuantizeOption,
    PhaseLockStatus, SESSION_CLIP_MATRIX_BUDGET_PRIMITIVES,
    SESSION_LAUNCH_INSPECTOR_MAX_PRIMITIVES, SESSION_STUDIO_COMBINED_MAX_PRIMITIVES,
    SETLIST_SNAPSHOT_MAX_PRIMITIVES, SessionLaunchInspectorAction, SessionLaunchInspectorColors,
    SessionLaunchInspectorState, SessionLaunchInspectorView, apply_session_launch_inspector_action,
    build_session_launch_inspector_commands, build_session_launch_inspector_view,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

struct SessionLaunchInspectorTestApp {
    state: SessionLaunchInspectorState,
    width: f32,
    height: f32,
}

impl SessionLaunchInspectorTestApp {
    fn new(state: SessionLaunchInspectorState, width: f32, height: f32) -> Self {
        Self {
            state,
            width,
            height,
        }
    }
}

impl Application for SessionLaunchInspectorTestApp {
    type State = SessionLaunchInspectorState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<SessionLaunchInspectorAction>(ctx) {
            apply_session_launch_inspector_action(state, &action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let _ =
            build_session_launch_inspector_view(state, Vec2::new(self.width, self.height), builder);
    }
}

fn panel_source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir
        .join("src")
        .join("views")
        .join("session_launch_inspector_ui");
    let mut files = Vec::new();
    for entry in fs::read_dir(&dir).expect("read session launch inspector ui dir") {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|s| s.to_str()) == Some("rs") {
            files.push(path);
        }
    }
    files.sort();
    files
}

#[test]
fn source_hygiene_guard() {
    let files = panel_source_files();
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
    let hardcoded_from_rgba = concat!("Draw2d", "Color::", "from_rgba");
    let hardcoded_rgba8 = concat!("Rgba8", "::", "new(");

    for path in files {
        let content = fs::read_to_string(&path).expect("read source");
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        assert!(
            !content.contains(line_comment),
            "line comment found in {file_name}"
        );
        assert!(
            !content.contains(block_comment),
            "block comment found in {file_name}"
        );
        assert!(
            !content.contains(unsafe_kw),
            "forbidden kw u found in {file_name}"
        );
        assert!(
            !content.contains(extern_kw),
            "forbidden kw e found in {file_name}"
        );
        assert!(
            !content.contains(hash_map),
            "forbidden map found in {file_name}"
        );
        assert!(
            !content.contains(hash_set),
            "forbidden set found in {file_name}"
        );
        assert!(
            !content.contains(hardcoded_rgba),
            "hardcoded rgba found in {file_name}"
        );
        assert!(
            !content.contains(hardcoded_from_rgba),
            "hardcoded from_rgba found in {file_name}"
        );
        assert!(
            !content.contains(hardcoded_rgba8),
            "hardcoded rgba8 constructor found in {file_name}"
        );
        if file_name != "tests.rs" {
            assert!(
                !content.contains(unwrap_call),
                "unwrap found in {file_name}"
            );
            assert!(
                !content.contains(expect_call),
                "expect found in {file_name}"
            );
            assert!(!content.contains(panic_macro), "panic found in {file_name}");
            assert!(!content.contains(todo_macro), "todo found in {file_name}");
            assert!(
                !content.contains(unimpl_macro),
                "unimplemented found in {file_name}"
            );
        }
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let forbidden_jargon = [
        "SESSION-W1",
        "SESSION-W2",
        "SESSION-W3",
        "SESSION-W4",
        "SESSION-W5",
        "Draw2d",
        "ViewBuilder",
        "BTreeMap",
        "BTreeSet",
        "NaN",
        "RFC",
        "ADR",
        "JSON",
        "CSV",
        "DSP",
        "OffscreenTestHarness",
        "StudioThemeTokens",
        "Rgba",
        "Tap Tempo",
        "Legato",
        "Follow Actions",
        "Setlist",
        "Trigger",
        "Gate",
        "Toggle",
        "Repeat",
    ];
    let mut seen = BTreeSet::new();
    for &entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)),
            "copy must contain Simplified Chinese: {entry}"
        );
        for term in forbidden_jargon {
            assert!(
                !entry.contains(term),
                "forbidden jargon `{term}` in copy: {entry}"
            );
        }
        seen.insert(entry);
    }
    assert_eq!(seen.len(), UI_COPY_CATALOG.len());

    assert_eq!(format_bpm_readout(124.0), "124.0 拍/分");
    assert_eq!(format_bpm_readout(f32::NAN), "120.0 拍/分");
    assert_eq!(format_time_signature(4, 4), "4/4 拍");
    assert_eq!(format_tap_count_badge(4), "已敲 4 次");
    assert_eq!(
        format_phase_error_badge(0.02, 96),
        "偏差 +0.02 拍 · 置信 96%"
    );
    assert_eq!(format_clip_coords(2, 1, 4), "轨道 3 · 场景 2 · 循环 4 小节");
    assert_eq!(format_follow_timing(4, 0), "4 小节 · 0 拍");
    assert_eq!(
        format_branch_target(FollowActionKind::JumpScene, 5),
        "跳转场景 · 场景 5"
    );
    assert_eq!(format_chance_split(70, 30), "甲 70% / 乙 30%");
    assert_eq!(format_scene_range(1, 4), "场景 1–4");
    assert_eq!(
        format_captured_segments(18, 32),
        "已捕获 18 个片段段落 · 共 32 小节"
    );
    assert_eq!(format_snapshot_meta(false, 0, 120.0), "空白槽位");
}

#[test]
fn session_launch_inspector_all_four_themes_contrast_audit() {
    for theme_id in DawThemeId::ALL {
        let colors = SessionLaunchInspectorColors::for_theme(theme_id);
        assert_eq!(colors.theme_id, theme_id);

        let min_text_ratio = if theme_id == DawThemeId::HighContrast {
            7.0
        } else {
            4.5
        };
        assert!(contrast_ratio(colors.text_primary, colors.canvas_bg) >= min_text_ratio);
        assert!(contrast_ratio(colors.text_primary, colors.panel_bg) >= min_text_ratio);
        assert!(contrast_ratio(colors.text_primary, colors.card_bg) >= min_text_ratio);
        assert!(contrast_ratio(colors.text_primary, colors.overlay_bg) >= min_text_ratio);
        assert!(contrast_ratio(colors.lcd_digits, colors.lcd_bg) >= 4.5);
        assert!(contrast_ratio(colors.text_on_accent, colors.accent_primary) >= 3.0);

        let mut distinct = BTreeSet::new();
        for c in [
            colors.branch_a_accent,
            colors.branch_b_accent,
            colors.accent_primary,
            colors.status_success,
        ] {
            distinct.insert((c.r, c.g, c.b));
        }
        assert!(distinct.len() >= 3);
    }

    for legacy_id in [
        StudioThemeId::MidnightStudio,
        StudioThemeId::WarmAnalog,
        StudioThemeId::DaylightHighContrast,
    ] {
        let bridged = SessionLaunchInspectorColors::for_studio_theme(legacy_id);
        assert!(contrast_ratio(bridged.text_primary, bridged.card_bg) >= 4.5);
    }
}

#[test]
fn session_launch_inspector_full_load_primitive_budget_four_themes_dual_res() {
    const {
        assert!(SESSION_STUDIO_COMBINED_MAX_PRIMITIVES <= 2400);
        assert!(
            SESSION_LAUNCH_INSPECTOR_MAX_PRIMITIVES + SESSION_CLIP_MATRIX_BUDGET_PRIMITIVES
                <= SESSION_STUDIO_COMBINED_MAX_PRIMITIVES
        );
    }

    for theme_id in DawThemeId::ALL {
        let theme = StudioThemeTokens::for_theme(theme_id);
        let state = SessionLaunchInspectorState::demo_full_load(theme_id);
        for (w, h) in [(1280.0f32, 800.0f32), (1024.0f32, 720.0f32)] {
            let mut cmds = Vec::new();
            let stats = SessionLaunchInspectorView::render_with_stats(
                &mut cmds,
                Rect::new(0.0, 0.0, w, h),
                theme,
                &state,
            );
            assert!(stats.global_bar_primitives <= GLOBAL_BAR_MAX_PRIMITIVES);
            assert!(stats.inspector_primitives <= LAUNCH_INSPECTOR_MAX_PRIMITIVES);
            assert!(stats.setlist_primitives <= SETLIST_SNAPSHOT_MAX_PRIMITIVES);
            assert!(stats.arrangement_bar_primitives <= ARRANGEMENT_BAR_MAX_PRIMITIVES);
            assert!(stats.total_primitives <= SESSION_LAUNCH_INSPECTOR_MAX_PRIMITIVES);
            assert_eq!(stats.total_primitives, cmds.len());
            assert!(
                stats.total_primitives + SESSION_CLIP_MATRIX_BUDGET_PRIMITIVES
                    <= SESSION_STUDIO_COMBINED_MAX_PRIMITIVES
            );

            let via_fn = build_session_launch_inspector_commands(&state, Vec2::new(w, h), theme_id);
            assert_eq!(via_fn.len(), cmds.len());
        }
    }
}

#[test]
fn session_launch_inspector_actions_update_state_deterministically() {
    let mut state = SessionLaunchInspectorState::demo_full_load(DawThemeId::Dark);

    apply_session_launch_inspector_action(
        &mut state,
        &SessionLaunchInspectorAction::SetGlobalQuantize(LaunchQuantizeOption::Bar4),
    );
    assert_eq!(state.global_bar.global_quantize, LaunchQuantizeOption::Bar4);

    apply_session_launch_inspector_action(
        &mut state,
        &SessionLaunchInspectorAction::TriggerTapTempo { interval_ms: 480.0 },
    );
    assert!(state.global_bar.bpm > 124.0 && state.global_bar.bpm <= 125.0);
    assert_eq!(state.global_bar.phase_lock, PhaseLockStatus::Locked);

    apply_session_launch_inspector_action(
        &mut state,
        &SessionLaunchInspectorAction::ToggleBeatPhaseLock,
    );
    assert_eq!(state.global_bar.phase_lock, PhaseLockStatus::Unlocked);
    apply_session_launch_inspector_action(
        &mut state,
        &SessionLaunchInspectorAction::ToggleBeatPhaseLock,
    );
    assert_eq!(state.global_bar.phase_lock, PhaseLockStatus::Locked);

    apply_session_launch_inspector_action(
        &mut state,
        &SessionLaunchInspectorAction::SetClipQuantizeOverride(LaunchQuantizeOption::Eighth),
    );
    assert_eq!(
        state.selected_clip.quantize_override,
        LaunchQuantizeOption::Eighth
    );

    apply_session_launch_inspector_action(
        &mut state,
        &SessionLaunchInspectorAction::SetClipLaunchMode(ClipLaunchModeOption::Gate),
    );
    assert_eq!(state.selected_clip.launch_mode, ClipLaunchModeOption::Gate);

    apply_session_launch_inspector_action(
        &mut state,
        &SessionLaunchInspectorAction::ToggleClipLegato,
    );
    assert!(!state.selected_clip.legato_enabled);

    apply_session_launch_inspector_action(
        &mut state,
        &SessionLaunchInspectorAction::StepFollowActionBars(2),
    );
    assert_eq!(state.selected_clip.follow_action.after_bars, 6);
    apply_session_launch_inspector_action(
        &mut state,
        &SessionLaunchInspectorAction::StepFollowActionBeats(2),
    );
    assert_eq!(state.selected_clip.follow_action.after_beats, 2);
    apply_session_launch_inspector_action(
        &mut state,
        &SessionLaunchInspectorAction::SetFollowActionChanceA(80),
    );
    assert_eq!(state.selected_clip.follow_action.chance_a_pct, 80);
    assert_eq!(state.selected_clip.follow_action.chance_b_pct, 20);
    apply_session_launch_inspector_action(
        &mut state,
        &SessionLaunchInspectorAction::CycleFollowActionA,
    );
    assert_eq!(
        state.selected_clip.follow_action.action_a,
        FollowActionKind::First
    );

    apply_session_launch_inspector_action(
        &mut state,
        &SessionLaunchInspectorAction::SelectSetlistEntry(2),
    );
    assert_eq!(state.active_setlist_index, 2);
    assert!((state.global_bar.bpm - 118.0).abs() < 1e-5);
    assert_eq!(state.global_bar.time_sig_num, 3);

    apply_session_launch_inspector_action(
        &mut state,
        &SessionLaunchInspectorAction::SavePerformanceSnapshot(3),
    );
    assert!(state.snapshots[3].occupied);
    assert_eq!(state.active_snapshot_slot, 3);

    apply_session_launch_inspector_action(
        &mut state,
        &SessionLaunchInspectorAction::RecallPerformanceSnapshot(1),
    );
    assert_eq!(state.active_snapshot_slot, 1);
    assert!((state.global_bar.bpm - 128.0).abs() < 1e-5);

    apply_session_launch_inspector_action(
        &mut state,
        &SessionLaunchInspectorAction::RecordCapturedSegment { bars: 4 },
    );
    assert_eq!(state.recorder.captured_segments, 19);
    assert_eq!(state.recorder.captured_bars, 36);

    apply_session_launch_inspector_action(
        &mut state,
        &SessionLaunchInspectorAction::BakeSessionToArrangement,
    );
    assert!(state.recorder.has_baked_result);
    assert_eq!(state.recorder.last_baked_segments, 19);
    assert!(state.recorder.can_rollback);

    apply_session_launch_inspector_action(
        &mut state,
        &SessionLaunchInspectorAction::RollbackArrangementBake,
    );
    assert!(!state.recorder.has_baked_result);
    assert!(!state.recorder.can_rollback);
    assert_eq!(state.recorder.rollback_count, 1);
}

#[test]
fn session_launch_inspector_offscreen_render_four_themes_visual_acceptance() {
    let capture_dir = std::env::var_os("SESSION_LAUNCH_INSPECTOR_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create session launch inspector capture dir");
    }

    let cases = [
        (
            "session_launch_inspector_dark_1280x800",
            DawThemeId::Dark,
            SessionLaunchInspectorState::demo_full_load(DawThemeId::Dark),
        ),
        (
            "session_launch_inspector_light_1280x800",
            DawThemeId::Light,
            SessionLaunchInspectorState::demo_full_load(DawThemeId::Light),
        ),
        (
            "session_launch_inspector_warm_analog_1280x800",
            DawThemeId::WarmAnalog,
            SessionLaunchInspectorState::demo_recording_baked(DawThemeId::WarmAnalog),
        ),
        (
            "session_launch_inspector_high_contrast_1280x800",
            DawThemeId::HighContrast,
            SessionLaunchInspectorState::demo_full_load(DawThemeId::HighContrast),
        ),
    ];

    let width = 1280u32;
    let height = 800u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let mut rendered = Vec::new();

    for (name, theme_id, state) in cases {
        let app = SessionLaunchInspectorTestApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render session launch inspector frame");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_SESSION_LAUNCH_INSPECTOR_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_SESSION_LAUNCH_INSPECTOR_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save session launch inspector png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[2], full_rect, 4) > 0.10);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.10);
    }
}
