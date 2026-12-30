use unbound_app::prelude::AppRuntime;
use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};

use crate::views::stage_mode::copy::UI_COPY_CATALOG;
use crate::views::stage_mode::lock_guard::{
    StageLockGuard, UNLOCK_HOLD_DURATION_MS, UNLOCK_HOLD_TOLERANCE_MS,
};
use crate::views::stage_mode::render::{
    StageModeHarnessApp, build_hud_canvas_commands, build_macro_card_canvas_commands,
    build_master_meter_canvas_commands,
};
use crate::views::stage_mode::setlist::{SetlistSong, SetlistState, SongPreloadState};
use crate::views::stage_mode::state::StageModeState;
use crate::views::stage_mode::types::{
    DestructiveStageCommand, KEY_STAGE_HUD_CANVAS, KEY_STAGE_MACRO_DECK, KEY_STAGE_METER_CANVAS,
    KEY_STAGE_METER_PANEL, KEY_STAGE_ROOT, KEY_STAGE_SAFETY_BAR, KEY_STAGE_SCENE_BTN_BASE,
    KEY_STAGE_SETLIST_PANEL, STAGE_MACRO_COUNT, STAGE_MAX_FRAME_PRIMITIVES, STAGE_MIN_SCENE_HIT_PX,
    StageCommandOutcome, StageCpuAlertLevel, StageMeterSnapshot, StageModeAction, StagePalette,
    StageViewportMetrics, StageVisualTheme, indexed_stage_key,
};
use crate::views::studio_theme::contrast::contrast_ratio;

fn rects_overlap(a: Rect, b: Rect) -> bool {
    let a_right = a.origin.x + a.size.x;
    let a_bottom = a.origin.y + a.size.y;
    let b_right = b.origin.x + b.size.x;
    let b_bottom = b.origin.y + b.size.y;
    a.origin.x < b_right - 0.5
        && a_right > b.origin.x + 0.5
        && a.origin.y < b_bottom - 0.5
        && a_bottom > b.origin.y + 0.5
}

#[test]
fn setlist_supports_thirty_six_songs_reorder_skip_and_seamless_preload() {
    let songs: Vec<SetlistSong> = (0..36)
        .map(|idx| {
            SetlistSong::new(
                idx as u64 + 1,
                format!("巡演曲目 {}", idx + 1),
                110_000 + (idx as u32) * 1_000,
                (4, 4),
                64,
                "C 大调",
            )
            .with_cue_note(format!("第 {} 首现场提示", idx + 1))
        })
        .collect();
    let mut setlist = SetlistState::with_songs(songs);
    assert_eq!(setlist.len(), 36);
    assert_eq!(setlist.current_index, 0);
    assert_eq!(setlist.songs[0].preload_state, SongPreloadState::Ready);
    assert_eq!(setlist.songs[1].preload_state, SongPreloadState::Ready);

    assert!(setlist.toggle_skip(1));
    assert_eq!(setlist.next_playable_index(), Some(2));

    assert!(setlist.advance_next());
    assert_eq!(setlist.current_index, 2);
    assert_eq!(setlist.prev_playable_index(), Some(0));

    let current_id = setlist.current_song().expect("current").id;
    assert!(setlist.reorder(2, 10));
    assert_eq!(setlist.current_index, 10);
    assert_eq!(setlist.current_song().expect("current").id, current_id);

    assert!(setlist.select_index(35));
    assert_eq!(setlist.current_index, 35);
    assert!(setlist.next_song().is_none());
    assert!(!setlist.advance_next());

    assert!(setlist.step_prev());
    assert_eq!(setlist.current_index, 34);

    assert!(setlist.trigger_scene(2));
    assert_eq!(setlist.active_scene_index, 2);
    assert_eq!(setlist.queued_scene_index, Some(3));
}

#[test]
fn stage_lock_blocks_all_destructive_commands_and_enforces_1200ms_hold_unlock() {
    let mut state = StageModeState::new(StageVisualTheme::DarkStage);
    assert!(state.lock_guard.locked);

    let destructive_cmds = [
        DestructiveStageCommand::DeleteTrack,
        DestructiveStageCommand::DeleteClip,
        DestructiveStageCommand::CloseProject,
        DestructiveStageCommand::ClearSlot,
        DestructiveStageCommand::OverwriteProject,
        DestructiveStageCommand::ReorderSetlist,
    ];
    for cmd in destructive_cmds {
        assert_eq!(
            state.apply_action(StageModeAction::RequestDestructive(cmd)),
            StageCommandOutcome::BlockedByStageLock(cmd)
        );
    }
    assert_eq!(
        state.apply_action(StageModeAction::ReorderSong { from: 0, to: 1 }),
        StageCommandOutcome::BlockedByStageLock(DestructiveStageCommand::ReorderSetlist)
    );

    assert_eq!(
        state.apply_action(StageModeAction::TogglePlay),
        StageCommandOutcome::Executed
    );
    assert_eq!(
        state.apply_action(StageModeAction::NextSong),
        StageCommandOutcome::Executed
    );
    assert_eq!(
        state.apply_action(StageModeAction::TriggerScene(1)),
        StageCommandOutcome::Executed
    );
    assert_eq!(
        state.apply_action(StageModeAction::NudgeMacro {
            slot: 0,
            delta: 0.05,
        }),
        StageCommandOutcome::Executed
    );
    assert_eq!(
        state.apply_action(StageModeAction::ToggleMasterMute),
        StageCommandOutcome::Executed
    );
    assert_eq!(
        state.apply_action(StageModeAction::TriggerAllNotesOff),
        StageCommandOutcome::Executed
    );
    assert_eq!(state.all_notes_off_count, 1);

    assert_eq!(
        state.apply_action(StageModeAction::BeginUnlockHold),
        StageCommandOutcome::Executed
    );
    assert_eq!(
        state.apply_action(StageModeAction::TickUnlockHold {
            delta_ms: UNLOCK_HOLD_DURATION_MS - UNLOCK_HOLD_TOLERANCE_MS - 1,
        }),
        StageCommandOutcome::Ignored
    );
    assert!(state.lock_guard.locked);
    assert!(state.lock_guard.hold_progress() > 0.9);

    assert_eq!(
        state.apply_action(StageModeAction::CancelUnlockHold),
        StageCommandOutcome::Executed
    );
    assert!(state.lock_guard.locked);
    assert!((state.lock_guard.hold_progress() - 0.0).abs() < 1e-6);

    assert_eq!(
        state.apply_action(StageModeAction::BeginUnlockHold),
        StageCommandOutcome::Executed
    );
    assert_eq!(
        state.apply_action(StageModeAction::TickUnlockHold { delta_ms: 600 }),
        StageCommandOutcome::Ignored
    );
    assert!(state.lock_guard.locked);
    assert_eq!(
        state.apply_action(StageModeAction::TickUnlockHold { delta_ms: 600 }),
        StageCommandOutcome::Executed
    );
    assert!(!state.lock_guard.locked);

    assert_eq!(
        state.apply_action(StageModeAction::RequestDestructive(
            DestructiveStageCommand::DeleteTrack
        )),
        StageCommandOutcome::Executed
    );

    let mut guard = StageLockGuard::default();
    assert!(guard.force_unlock_shortcut());
    assert!(!guard.locked);
}

#[test]
fn cpu_alert_thresholds_and_master_meter_clip_latch_work() {
    let mut state = StageModeState::new(StageVisualTheme::DarkStage);
    assert_eq!(state.cpu_alert_level(), StageCpuAlertLevel::Normal);

    state.ingest_telemetry(StageMeterSnapshot {
        left_peak_db: -4.2,
        right_peak_db: 0.4,
        left_rms_db: -11.0,
        right_rms_db: -9.5,
        left_hold_db: -4.2,
        right_hold_db: 0.4,
        left_clipped: false,
        right_clipped: false,
        cpu_load_percent: 84.0,
        xrun_count: 1,
    });
    assert_eq!(state.cpu_alert_level(), StageCpuAlertLevel::Warning);
    assert!(state.meter.right_clipped);
    assert!(!state.meter.left_clipped);

    state.ingest_telemetry(StageMeterSnapshot {
        left_peak_db: -18.0,
        right_peak_db: -16.0,
        left_rms_db: -24.0,
        right_rms_db: -22.0,
        left_hold_db: -18.0,
        right_hold_db: -16.0,
        left_clipped: false,
        right_clipped: false,
        cpu_load_percent: 96.5,
        xrun_count: 3,
    });
    assert_eq!(state.cpu_alert_level(), StageCpuAlertLevel::Critical);
    assert!(state.meter.right_clipped);
    assert!(state.meter.right_hold_db >= 0.0);

    assert_eq!(
        state.apply_action(StageModeAction::ClearMeterClips),
        StageCommandOutcome::Executed
    );
    assert!(!state.meter.right_clipped);
    assert!((state.meter.right_hold_db - (-16.0)).abs() < 1e-4);
}

#[test]
fn stage_palettes_meet_wcag_aaa_contrast_ratio_seven_to_one() {
    for theme in StageVisualTheme::ALL {
        let p = StagePalette::for_theme(theme);
        let primary_on_canvas = contrast_ratio(p.text_primary, p.canvas_bg);
        let secondary_on_canvas = contrast_ratio(p.text_secondary, p.canvas_bg);
        let accent_on_canvas = contrast_ratio(p.hud_accent, p.canvas_bg);
        let primary_on_card = contrast_ratio(p.text_primary, p.card_bg);

        assert!(
            primary_on_canvas >= 7.0,
            "theme {theme:?} primary_on_canvas={primary_on_canvas:.2}"
        );
        assert!(
            secondary_on_canvas >= 7.0,
            "theme {theme:?} secondary_on_canvas={secondary_on_canvas:.2}"
        );
        assert!(
            accent_on_canvas >= 7.0,
            "theme {theme:?} accent_on_canvas={accent_on_canvas:.2}"
        );
        assert!(
            primary_on_card >= 7.0,
            "theme {theme:?} primary_on_card={primary_on_card:.2}"
        );
    }
}

#[test]
fn stage_mode_ui_copy_is_natural_chinese_without_jargon() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let forbidden = [
        "ADR",
        "Issue",
        "PR",
        "unbound-ui",
        "Vulkan",
        "FFI",
        "MCP",
        "PatchGraph",
        "ViewBuilder",
        "OffscreenTestHarness",
    ];
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)),
            "expected natural Chinese UI copy: {entry}"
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
fn stage_mode_draw_commands_and_frame_primitives_stay_under_budget() {
    for (w, h) in [(1_280.0_f32, 800.0_f32), (1_024.0_f32, 720.0_f32)] {
        let metrics = StageViewportMetrics::from_viewport(w, h, 1.5);
        let state = StageModeState::new(StageVisualTheme::DarkStage);
        let palette = StagePalette::for_theme(state.visual_theme);

        let hud_cmds = build_hud_canvas_commands(&state, metrics.hud_canvas_size, metrics.compact);
        let meter_cmds = build_master_meter_canvas_commands(&state, metrics.meter_canvas_size);
        let macro_cmds: usize = state
            .macros
            .iter()
            .map(|slot| {
                build_macro_card_canvas_commands(slot, palette, metrics.macro_canvas_size).len()
            })
            .sum();

        assert_eq!(state.macros.len(), STAGE_MACRO_COUNT);
        assert!(!hud_cmds.is_empty());
        assert!(!meter_cmds.is_empty());
        assert!(hud_cmds.len() + meter_cmds.len() + macro_cmds < 220);

        let app = StageModeHarnessApp::new(state, w, h, 1.5);
        let mut runtime = AppRuntime::new(app, Vec2::new(w, h));
        let frame = runtime.frame(0.0);
        assert!(frame.primitives > 0);
        assert!(
            frame.primitives < STAGE_MAX_FRAME_PRIMITIVES,
            "viewport {w}x{h} primitives={} exceeded {}",
            frame.primitives,
            STAGE_MAX_FRAME_PRIMITIVES
        );
    }
}

#[test]
fn stage_mode_offscreen_render_adaptive_layouts_and_dual_themes() {
    let capture_dir = std::env::var_os("STAGE_MODE_CAPTURE_DIR").map(std::path::PathBuf::from);
    if let Some(dir) = &capture_dir {
        std::fs::create_dir_all(dir).expect("create capture dir");
    }

    let cases = [
        (
            "stage_1280x800_dark",
            1280u32,
            800u32,
            1.5_f32,
            StageVisualTheme::DarkStage,
        ),
        (
            "stage_1280x800_high_contrast",
            1280u32,
            800u32,
            1.5_f32,
            StageVisualTheme::HighContrastStage,
        ),
        (
            "stage_1280x800_light",
            1280u32,
            800u32,
            1.5_f32,
            StageVisualTheme::LightRehearsal,
        ),
        (
            "stage_1024x720_dark",
            1024u32,
            720u32,
            1.5_f32,
            StageVisualTheme::DarkStage,
        ),
        (
            "stage_1024x720_high_contrast",
            1024u32,
            720u32,
            1.5_f32,
            StageVisualTheme::HighContrastStage,
        ),
        (
            "stage_1024x720_light",
            1024u32,
            720u32,
            1.5_f32,
            StageVisualTheme::LightRehearsal,
        ),
    ];

    let mut standard_dark_img = None;
    for (name, w, h, scale, visual_theme) in cases {
        let mut state = StageModeState::new(visual_theme);
        state.ingest_telemetry(StageMeterSnapshot {
            left_peak_db: -6.2,
            right_peak_db: -5.4,
            left_rms_db: -12.8,
            right_rms_db: -11.9,
            left_hold_db: -3.5,
            right_hold_db: -2.8,
            left_clipped: false,
            right_clipped: false,
            cpu_load_percent: 42.0,
            xrun_count: 0,
        });
        let app = StageModeHarnessApp::new(state, w as f32, h as f32, scale);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, w, h) else {
            return;
        };
        harness.runtime_mut().set_theme(visual_theme.theme_kind());
        let img = harness.render_frame(0.0).expect("render offscreen frame");

        let root_rect = harness
            .runtime_mut()
            .widget_rect(KEY_STAGE_ROOT)
            .expect("stage root rect");
        let safety_rect = harness
            .runtime_mut()
            .widget_rect(KEY_STAGE_SAFETY_BAR)
            .expect("safety bar rect");
        let setlist_rect = harness
            .runtime_mut()
            .widget_rect(KEY_STAGE_SETLIST_PANEL)
            .expect("setlist panel rect");
        let hud_rect = harness
            .runtime_mut()
            .widget_rect(KEY_STAGE_HUD_CANVAS)
            .expect("hud canvas rect");
        let macro_rect = harness
            .runtime_mut()
            .widget_rect(KEY_STAGE_MACRO_DECK)
            .expect("macro deck rect");
        let meter_panel_rect = harness
            .runtime_mut()
            .widget_rect(KEY_STAGE_METER_PANEL)
            .expect("meter panel rect");
        let meter_canvas_rect = harness
            .runtime_mut()
            .widget_rect(KEY_STAGE_METER_CANVAS)
            .expect("meter canvas rect");
        let scene0_rect = harness
            .runtime_mut()
            .widget_rect(indexed_stage_key(KEY_STAGE_SCENE_BTN_BASE, 0))
            .expect("scene 0 button rect");

        assert!(root_rect.size.x >= 1000.0);
        assert!(safety_rect.size.y >= 40.0);
        assert!(setlist_rect.size.x >= 240.0);
        assert!(hud_rect.size.x >= 360.0);
        assert!(macro_rect.size.x >= 360.0);
        assert!(meter_panel_rect.size.x >= 130.0);
        assert!(meter_canvas_rect.size.y >= 200.0);
        assert!(scene0_rect.size.x >= STAGE_MIN_SCENE_HIT_PX - 0.5);
        assert!(scene0_rect.size.y >= STAGE_MIN_SCENE_HIT_PX - 0.5);

        assert!(!rects_overlap(setlist_rect, hud_rect));
        assert!(!rects_overlap(hud_rect, meter_panel_rect));
        assert!(!rects_overlap(hud_rect, macro_rect));
        assert!(!rects_overlap(setlist_rect, meter_panel_rect));
        assert!(!rects_overlap(safety_rect, setlist_rect));

        let full_rect = Rect::new(0.0, 0.0, w as f32, h as f32);
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save screenshot png");
        }

        if name == "stage_1280x800_dark" {
            standard_dark_img = Some(img);
        } else if name == "stage_1280x800_light"
            && let Some(dark_img) = &standard_dark_img
        {
            assert!(img.diff_region_ratio(dark_img, full_rect, 4) > 0.05);
        }
    }
}
