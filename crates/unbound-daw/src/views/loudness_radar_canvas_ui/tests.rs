use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};

use crate::views::loudness_radar_canvas_ui::copy::{
    UI_COPY_CATALOG, format_lra_readout, format_lufs_readout, format_phase_readout,
    format_phase_status_zh, format_target_summary_zh, format_true_peak_readout,
};
use crate::views::loudness_radar_canvas_ui::render::{
    KEY_LOUDNESS_RADAR_CANVAS, KEY_LOUDNESS_RADAR_ROOT,
    build_loudness_radar_canvas_commands_with_stats, build_loudness_radar_canvas_view,
    handle_pointer_event,
};
use crate::views::loudness_radar_canvas_ui::state::{
    CHROME_MAX_PRIMITIVES, HISTORY_CHART_MAX_PRIMITIVES, LOUDNESS_RADAR_CANVAS_MAX_PRIMITIVES,
    LoudnessRadarCanvasAction, LoudnessRadarCanvasLayout, LoudnessRadarCanvasState,
    LoudnessTargetPreset, PointerPhase, RADAR_CANVAS_MAX_PRIMITIVES, READOUT_PANEL_MAX_PRIMITIVES,
    RadarSweepSpeed, apply_radar_action,
};
use crate::views::loudness_radar_canvas_ui::theme_bridge::LoudnessRadarColors;
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;

struct LoudnessRadarTestApp {
    state: LoudnessRadarCanvasState,
    width: f32,
    height: f32,
}

impl LoudnessRadarTestApp {
    fn new(state: LoudnessRadarCanvasState, width: f32, height: f32) -> Self {
        Self {
            state,
            width,
            height,
        }
    }
}

impl Application for LoudnessRadarTestApp {
    type State = LoudnessRadarCanvasState;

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
        build_loudness_radar_canvas_view(state, Vec2::new(self.width, self.height), builder);
    }
}

fn source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/loudness_radar_canvas_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read loudness_radar_canvas_ui dir");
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
    assert_eq!(files.len(), 9);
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
        "LOUDNESS-W",
        "RFC",
        "Draw2dCommand",
        "OffscreenTestHarness",
        "StudioThemeTokens",
        "NUGEN",
        "VisLM",
        "Clarity",
        "Youlean",
        "iZotope",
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

    assert_eq!(format_lufs_readout(-23.0), "-23.0 LUFS");
    assert_eq!(format_lufs_readout(-70.0), "静音");
    assert_eq!(format_lra_readout(6.4), "6.4 LU");
    assert_eq!(format_true_peak_readout(-1.0), "-1.0 dBTP");
    assert_eq!(format_true_peak_readout(0.4), "+0.4 dBTP");
    assert_eq!(format_phase_readout(0.84), "+0.84");
    assert_eq!(format_phase_readout(-0.18), "-0.18");
    assert_eq!(format_phase_readout(0.0), "0.00");
    assert!(format_target_summary_zh("广电标准", -23.0, -1.0).contains("广电标准"));
    assert_eq!(format_phase_status_zh(0.8), "同相稳定");
    assert_eq!(format_phase_status_zh(-0.2), "反相风险");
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
        let colors = LoudnessRadarColors::for_theme(theme_id);
        let text_on_panel = contrast_ratio(colors.text_primary, colors.panel_bg);
        let text_on_card = contrast_ratio(colors.text_primary, colors.card_bg);
        let text_on_plot = contrast_ratio(colors.text_primary, colors.plot_bg);
        let scale_on_panel = contrast_ratio(colors.scale_text, colors.panel_bg);
        let short_on_plot = contrast_ratio(colors.curve_short_term, colors.plot_bg);
        let overload_on_plot = contrast_ratio(colors.radar_overload, colors.plot_bg);
        let needle_on_plot = contrast_ratio(colors.radar_needle, colors.plot_bg);

        assert!(
            text_on_panel >= 4.5,
            "text_on_panel failed for {theme_id:?}: {text_on_panel}"
        );
        assert!(
            text_on_card >= 4.5,
            "text_on_card failed for {theme_id:?}: {text_on_card}"
        );
        assert!(
            text_on_plot >= 4.5,
            "text_on_plot failed for {theme_id:?}: {text_on_plot}"
        );
        assert!(
            scale_on_panel >= 4.5,
            "scale_on_panel failed for {theme_id:?}: {scale_on_panel}"
        );
        assert!(
            short_on_plot >= 3.0,
            "short_on_plot failed for {theme_id:?}: {short_on_plot}"
        );
        assert!(
            overload_on_plot >= 3.0,
            "overload_on_plot failed for {theme_id:?}: {overload_on_plot}"
        );
        assert!(
            needle_on_plot >= 3.0,
            "needle_on_plot failed for {theme_id:?}: {needle_on_plot}"
        );
    }
}

#[test]
fn layout_states_and_primitive_budget_four_themes_two_resolutions() {
    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    let viewports = [Vec2::new(1280.0, 800.0), Vec2::new(1024.0, 720.0)];

    for theme_id in themes {
        let states = [
            LoudnessRadarCanvasState::default_idle(theme_id),
            LoudnessRadarCanvasState::broadcast_compliant_showcase(theme_id),
            LoudnessRadarCanvasState::streaming_dynamic_showcase(theme_id),
            LoudnessRadarCanvasState::overload_alert_showcase(theme_id),
        ];
        for state in &states {
            for viewport in viewports {
                let layout = LoudnessRadarCanvasLayout::compute(viewport);
                assert!(
                    layout.radar_panel_rect.origin.x + layout.radar_panel_rect.size.x
                        <= layout.readout_panel_rect.origin.x
                );
                assert!(
                    layout.readout_panel_rect.origin.y + layout.readout_panel_rect.size.y
                        <= layout.history_panel_rect.origin.y
                );
                let (cmds, stats) =
                    build_loudness_radar_canvas_commands_with_stats(state, viewport, theme_id);
                assert!(stats.chrome_primitives <= CHROME_MAX_PRIMITIVES);
                assert!(stats.radar_primitives <= RADAR_CANVAS_MAX_PRIMITIVES);
                assert!(stats.readout_primitives <= READOUT_PANEL_MAX_PRIMITIVES);
                assert!(stats.history_primitives <= HISTORY_CHART_MAX_PRIMITIVES);
                assert!(
                    stats.total_primitives <= LOUDNESS_RADAR_CANVAS_MAX_PRIMITIVES,
                    "total primitives exceeded 1350: {}",
                    stats.total_primitives
                );
                assert_eq!(cmds.len(), stats.total_primitives);
                assert!(stats.total_primitives >= 120);
            }
        }
    }
}

#[test]
fn interactive_actions_and_hit_testing() {
    let viewport = Vec2::new(1280.0, 800.0);
    let layout = LoudnessRadarCanvasLayout::compute(viewport);
    let mut state = LoudnessRadarCanvasState::overload_alert_showcase(DawThemeId::Dark);
    assert!(state.readout.true_peak_latched);

    let preset_pt = Vec2::new(
        layout.preset_rects[0].origin.x + 12.0,
        layout.preset_rects[0].origin.y + 10.0,
    );
    let action = handle_pointer_event(viewport, preset_pt, PointerPhase::Down);
    assert_eq!(
        action,
        Some(LoudnessRadarCanvasAction::SelectTargetPreset(
            LoudnessTargetPreset::Broadcast
        ))
    );
    if let Some(a) = action {
        apply_radar_action(&mut state, &a);
    }
    assert_eq!(state.target_preset, LoudnessTargetPreset::Broadcast);
    assert!((state.readout.target_lufs - (-23.0)).abs() < 1e-4);

    let sweep_pt = Vec2::new(
        layout.sweep_rects[2].origin.x + 12.0,
        layout.sweep_rects[2].origin.y + 10.0,
    );
    let action = handle_pointer_event(viewport, sweep_pt, PointerPhase::Down);
    assert_eq!(
        action,
        Some(LoudnessRadarCanvasAction::SelectSweepSpeed(
            RadarSweepSpeed::FourMinutes
        ))
    );
    if let Some(a) = action {
        apply_radar_action(&mut state, &a);
    }
    assert_eq!(state.sweep_speed, RadarSweepSpeed::FourMinutes);

    let banner_pt = Vec2::new(
        layout.latch_banner_rect.origin.x + 20.0,
        layout.latch_banner_rect.origin.y + 12.0,
    );
    let action = handle_pointer_event(viewport, banner_pt, PointerPhase::Down);
    assert_eq!(action, Some(LoudnessRadarCanvasAction::ResetPeakLatch));
    if let Some(a) = action {
        apply_radar_action(&mut state, &a);
    }
    assert!(!state.readout.true_peak_latched);
    assert!(!state.readout.loudness_over_latched);
    assert_eq!(state.reset_latch_count, 1);

    apply_radar_action(
        &mut state,
        &LoudnessRadarCanvasAction::PushSample {
            momentary_lufs: -18.0,
            short_term_lufs: -19.2,
            integrated_lufs: -21.0,
            loudness_range_lu: 5.5,
            true_peak_dbtp: 0.3,
            phase_correlation: 0.72,
        },
    );
    assert!(state.readout.true_peak_latched);
    assert!(state.readout.loudness_over_latched);

    let clear_pt = Vec2::new(
        layout.clear_meter_btn_rect.origin.x + 12.0,
        layout.clear_meter_btn_rect.origin.y + 10.0,
    );
    let action = handle_pointer_event(viewport, clear_pt, PointerPhase::Down);
    assert_eq!(action, Some(LoudnessRadarCanvasAction::ResetMeasurement));
    if let Some(a) = action {
        apply_radar_action(&mut state, &a);
    }
    assert!(state.history.is_empty());
    assert!(!state.readout.true_peak_latched);
    assert_eq!(state.clear_meter_count, 1);
}

#[test]
fn offscreen_render_visual_acceptance() {
    let capture_dir = std::env::var_os("LOUDNESS_RADAR_CANVAS_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create loudness radar canvas capture dir");
    }

    let cases = [
        (
            "loudness_radar_canvas_dark_1280x800",
            DawThemeId::Dark,
            LoudnessRadarCanvasState::broadcast_compliant_showcase(DawThemeId::Dark),
        ),
        (
            "loudness_radar_canvas_light_1280x800",
            DawThemeId::Light,
            LoudnessRadarCanvasState::broadcast_compliant_showcase(DawThemeId::Light),
        ),
        (
            "loudness_radar_canvas_warm_analog_1280x800",
            DawThemeId::WarmAnalog,
            LoudnessRadarCanvasState::streaming_dynamic_showcase(DawThemeId::WarmAnalog),
        ),
        (
            "loudness_radar_canvas_high_contrast_1280x800",
            DawThemeId::HighContrast,
            LoudnessRadarCanvasState::overload_alert_showcase(DawThemeId::HighContrast),
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id, state) in cases {
        let app = LoudnessRadarTestApp::new(state, 1280.0, 800.0);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, 1280, 800) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render loudness radar canvas frame");

        let full_rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_LOUDNESS_RADAR_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_LOUDNESS_RADAR_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save loudness radar canvas png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        let full_rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
    }
}
