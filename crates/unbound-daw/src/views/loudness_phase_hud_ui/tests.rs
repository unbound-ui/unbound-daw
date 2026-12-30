use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::Vec2;

use crate::views::loudness_phase_hud_ui::copy::{
    COPY_PHASE_IN_PHASE, COPY_PHASE_OUT_OF_PHASE, COPY_PHASE_WIDE, COPY_SILENCE_LABEL,
    UI_COPY_CATALOG, format_lufs_zh, format_phase_state_zh, format_phase_zh, format_true_peak_zh,
};
use crate::views::loudness_phase_hud_ui::{
    HUD_CARDS_MAX_PRIMITIVES, HUD_HEADER_MAX_PRIMITIVES, HUD_HISTORY_MAX_PRIMITIVES,
    HUD_PHASE_MAX_PRIMITIVES, KEY_LOUDNESS_PHASE_HUD_CANVAS, KEY_LOUDNESS_PHASE_HUD_ROOT,
    LOUDNESS_PHASE_HUD_MAX_PRIMITIVES, LoudnessHistoryPoint, LoudnessPhaseHudAction,
    LoudnessPhaseHudColors, LoudnessPhaseHudLayout, LoudnessPhaseHudState,
    LoudnessPhaseTargetPreset, MAX_HISTORY_SAMPLES, build_loudness_phase_hud_commands_with_stats,
    build_loudness_phase_hud_view, handle_hud_click, normalize_lufs, normalize_phase,
};
use crate::views::studio_theme::ssot::DawThemeId;

struct HudTestApp {
    state: LoudnessPhaseHudState,
    width: f32,
    height: f32,
}

impl Application for HudTestApp {
    type State = LoudnessPhaseHudState;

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
        build_loudness_phase_hud_view(state, Vec2::new(self.width, self.height), builder);
    }
}

fn source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/loudness_phase_hud_ui");
    let mut files = Vec::new();
    let entries = match fs::read_dir(&dir) {
        Ok(rd) => rd,
        Err(err) => {
            assert!(err.to_string().is_empty(), "读取目录失败：{err}");
            return files;
        }
    };
    for entry in entries.flatten() {
        let path = entry.path();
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
    assert_eq!(files.len(), 3);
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
        let content = fs::read_to_string(&path).unwrap_or_default();
        assert!(!content.is_empty());
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        assert!(!content.contains(line_comment), "发现单行注释：{name}");
        assert!(!content.contains(block_comment), "发现块注释：{name}");
        assert!(!content.contains(unsafe_kw), "发现禁用关键字：{name}");
        assert!(!content.contains(extern_kw), "发现禁用关键字：{name}");
        assert!(!content.contains(hash_map), "发现禁用集合：{name}");
        assert!(!content.contains(hash_set), "发现禁用集合：{name}");
        assert!(!content.contains(hardcoded_rgba), "发现硬编码颜色：{name}");
        assert!(!content.contains(color_ctor_from), "发现颜色构造：{name}");
        assert!(!content.contains(color_ctor_new), "发现颜色构造：{name}");
        assert!(!content.contains(color_ctor_rgb), "发现颜色构造：{name}");
        if name != "tests.rs" {
            assert!(!content.contains(unwrap_call), "发现禁用调用：{name}");
            assert!(!content.contains(expect_call), "发现禁用调用：{name}");
            assert!(!content.contains(panic_macro), "发现禁用宏：{name}");
            assert!(!content.contains(todo_macro), "发现禁用宏：{name}");
            assert!(!content.contains(unimpl_macro), "发现禁用宏：{name}");
        }
    }
}

#[test]
fn ui_copy_catalog_is_simplified_chinese_and_clean() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let banned = ["ADR", "PR#", "Issue", ".rs", "TODO", "FIXME"];
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(entry.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
        assert!(!entry.chars().any(|c| c.is_ascii_alphabetic()));
        for token in banned {
            assert!(!entry.contains(token));
        }
    }
    assert_eq!(format_lufs_zh(f32::NAN), COPY_SILENCE_LABEL);
    assert_eq!(format_true_peak_zh(-80.0), COPY_SILENCE_LABEL);
    assert_eq!(format_phase_zh(0.5), "+0.50");
    assert_eq!(format_phase_zh(-0.5), "-0.50");
    assert_eq!(format_phase_zh(f32::NAN), "0.00");
    assert_eq!(format_phase_state_zh(0.6), COPY_PHASE_IN_PHASE);
    assert_eq!(format_phase_state_zh(0.1), COPY_PHASE_WIDE);
    assert_eq!(format_phase_state_zh(-0.2), COPY_PHASE_OUT_OF_PHASE);
}

#[test]
fn four_themes_by_two_viewports_primitive_budget() {
    let viewports = [Vec2::new(1280.0, 720.0), Vec2::new(640.0, 360.0)];
    let mut canvas_bgs = Vec::new();
    for theme_id in DawThemeId::ALL {
        let colors = LoudnessPhaseHudColors::for_theme(theme_id);
        canvas_bgs.push(colors.canvas_bg);
        for vp in viewports {
            let state = LoudnessPhaseHudState::sample_demo(theme_id);
            let (cmds, stats) = build_loudness_phase_hud_commands_with_stats(&state, vp, theme_id);
            assert!(!cmds.is_empty());
            assert_eq!(cmds.len(), stats.total_primitives);
            assert!(stats.header_primitives <= HUD_HEADER_MAX_PRIMITIVES);
            assert!(stats.card_primitives <= HUD_CARDS_MAX_PRIMITIVES);
            assert!(stats.phase_primitives <= HUD_PHASE_MAX_PRIMITIVES);
            assert!(stats.history_primitives <= HUD_HISTORY_MAX_PRIMITIVES);
            assert!(stats.total_primitives <= LOUDNESS_PHASE_HUD_MAX_PRIMITIVES);
        }
    }
    assert_eq!(canvas_bgs.len(), 4);
    assert_ne!(canvas_bgs[0], canvas_bgs[1]);
}

#[test]
fn normalization_and_true_peak_latch_behave_safely() {
    assert!((normalize_phase(-2.0) - (-1.0)).abs() < 1e-6);
    assert!((normalize_phase(2.0) - 1.0).abs() < 1e-6);
    assert!((normalize_phase(f32::NAN) - 0.0).abs() < 1e-6);
    assert!((normalize_lufs(-48.0) - 0.0).abs() < 1e-6);
    assert!((normalize_lufs(0.0) - 1.0).abs() < 1e-6);
    assert!((normalize_lufs(f32::INFINITY) - 0.0).abs() < 1e-6);

    let mut state = LoudnessPhaseHudState::new(DawThemeId::Dark);
    state.push_sample(LoudnessHistoryPoint {
        short_term_lufs: -12.0,
        integrated_lufs: -13.0,
        true_peak_dbtp: -0.2,
        phase_correlation: 0.4,
        true_peak_exceeded: false,
    });
    assert!(state.snapshot.true_peak_over_active);
    assert!(state.snapshot.true_peak_over_latched);

    state.push_sample(LoudnessHistoryPoint {
        short_term_lufs: -15.0,
        integrated_lufs: -14.0,
        true_peak_dbtp: -2.0,
        phase_correlation: 0.6,
        true_peak_exceeded: false,
    });
    assert!(!state.snapshot.true_peak_over_active);
    assert!(state.snapshot.true_peak_over_latched);

    state.apply_action(LoudnessPhaseHudAction::ResetTruePeakLatch);
    assert!(!state.snapshot.true_peak_over_latched);
}

#[test]
fn history_buffer_is_bounded_and_renderable_at_capacity() {
    let mut state = LoudnessPhaseHudState::new(DawThemeId::WarmAnalog);
    for i in 0..(MAX_HISTORY_SAMPLES + 20) {
        let ratio = (i % 10) as f32;
        state.push_sample(LoudnessHistoryPoint {
            short_term_lufs: -20.0 + ratio,
            integrated_lufs: -16.0 + ratio * 0.2,
            true_peak_dbtp: if i % 4 == 0 { -0.4 } else { -2.0 },
            phase_correlation: -0.5 + ratio * 0.14,
            true_peak_exceeded: i % 4 == 0,
        });
    }
    assert_eq!(state.history.len(), MAX_HISTORY_SAMPLES);
    for vp in [Vec2::new(1280.0, 720.0), Vec2::new(640.0, 360.0)] {
        let (cmds, stats) =
            build_loudness_phase_hud_commands_with_stats(&state, vp, DawThemeId::WarmAnalog);
        assert_eq!(cmds.len(), stats.total_primitives);
        assert!(stats.total_primitives <= LOUDNESS_PHASE_HUD_MAX_PRIMITIVES);
    }
}

#[test]
fn pointer_hit_testing_maps_presets_and_reset() {
    let vp = Vec2::new(1000.0, 560.0);
    let layout = LoudnessPhaseHudLayout::compute(vp);
    for (idx, preset) in LoudnessPhaseTargetPreset::ALL.iter().enumerate() {
        let r = layout.preset_rects[idx];
        let hit = Vec2::new(r.origin.x + r.size.x * 0.5, r.origin.y + r.size.y * 0.5);
        assert_eq!(
            handle_hud_click(vp, hit),
            Some(LoudnessPhaseHudAction::SelectPreset(*preset))
        );
    }
    let rr = layout.reset_btn_rect;
    let reset_hit = Vec2::new(
        rr.origin.x + rr.size.x * 0.5,
        rr.origin.y + rr.size.y * 0.5,
    );
    assert_eq!(
        handle_hud_click(vp, reset_hit),
        Some(LoudnessPhaseHudAction::ResetTruePeakLatch)
    );
    assert_eq!(handle_hud_click(vp, Vec2::new(4.0, 4.0)), None);
}

#[test]
fn offscreen_view_builder_mounts_all_four_themes() {
    for theme_id in DawThemeId::ALL {
        let app = HudTestApp {
            state: LoudnessPhaseHudState::sample_demo(theme_id),
            width: 960.0,
            height: 540.0,
        };
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, 960, 540) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let frame = harness.render_frame(0.0);
        assert!(frame.is_ok());
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_LOUDNESS_PHASE_HUD_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_LOUDNESS_PHASE_HUD_CANVAS)
                .is_some()
        );
    }
}
