use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};

use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;
use crate::views::tape_transport_deck_ui::copy::{
    UI_COPY_CATALOG, format_drive_bias_zh, format_head_bump_peak_zh, format_remanence_zh,
    format_vu_readout,
};
use crate::views::tape_transport_deck_ui::render::{
    KEY_TAPE_TRANSPORT_DECK_CANVAS, KEY_TAPE_TRANSPORT_DECK_ROOT,
    build_tape_transport_deck_commands_with_stats, build_tape_transport_deck_view,
    handle_pointer_event,
};
use crate::views::tape_transport_deck_ui::state::{
    ANALOG_VU_MAX_PRIMITIVES, AnalogVuBallistics, CHROME_MAX_PRIMITIVES,
    HYSTERESIS_CURVE_MAX_PRIMITIVES, PointerPhase, REEL_CANVAS_MAX_PRIMITIVES,
    TAPE_TRANSPORT_DECK_MAX_PRIMITIVES, TapeFormulaVm, TapeSpeedIps, TapeTransportDeckAction,
    TapeTransportDeckLayout, TapeTransportDeckState, TapeTransportMode, VU_REFERENCE_DBFS,
    apply_deck_action,
};
use crate::views::tape_transport_deck_ui::theme_bridge::TapeDeckColors;

struct TapeDeckTestApp {
    state: TapeTransportDeckState,
    width: f32,
    height: f32,
}

impl TapeDeckTestApp {
    fn new(state: TapeTransportDeckState, width: f32, height: f32) -> Self {
        Self {
            state,
            width,
            height,
        }
    }
}

impl Application for TapeDeckTestApp {
    type State = TapeTransportDeckState;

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
        build_tape_transport_deck_view(state, Vec2::new(self.width, self.height), builder);
    }
}

fn source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/tape_transport_deck_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read tape_transport_deck_ui dir");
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
        "TAPECON",
        "RFC",
        "Draw2dCommand",
        "OffscreenTestHarness",
        "StudioThemeTokens",
        "Jiles",
        "Atherton",
        "Studer",
        "Softube",
        "Waves",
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

    assert_eq!(format_vu_readout(0.0), "0.0 VU");
    assert_eq!(format_vu_readout(1.5), "+1.5 VU");
    assert_eq!(format_vu_readout(-6.2), "-6.2 VU");
    assert!(format_drive_bias_zh(2.5, -0.4).contains("驱动"));
    assert!(format_head_bump_peak_zh(85.0, 2.6).contains("Hz"));
    assert!(format_remanence_zh(0.44, 0.36).contains("剩磁"));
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
        let colors = TapeDeckColors::for_theme(theme_id);
        let text_on_panel = contrast_ratio(colors.text_primary, colors.panel_bg);
        let text_on_card = contrast_ratio(colors.text_primary, colors.card_bg);
        let text_on_plot = contrast_ratio(colors.text_primary, colors.plot_bg);
        let scale_on_panel = contrast_ratio(colors.scale_text, colors.panel_bg);
        let curve_on_plot = contrast_ratio(colors.curve_active, colors.plot_bg);
        let danger_on_plot = contrast_ratio(colors.vu_danger, colors.plot_bg);
        let needle_on_plot = contrast_ratio(colors.vu_needle, colors.plot_bg);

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
            curve_on_plot >= 3.0,
            "curve_on_plot failed for {theme_id:?}: {curve_on_plot}"
        );
        assert!(
            danger_on_plot >= 3.0,
            "danger_on_plot failed for {theme_id:?}: {danger_on_plot}"
        );
        assert!(
            needle_on_plot >= 3.0,
            "needle_on_plot failed for {theme_id:?}: {needle_on_plot}"
        );
    }
}

#[test]
fn vu_ballistics_iec_ansi_step_response() {
    let mut vu = AnalogVuBallistics::at_vu(-20.0);
    let mut peak_seen = -20.0_f32;
    let mut vu_at_300ms = -20.0_f32;

    for step in 1..=100 {
        vu.step_dbfs(VU_REFERENCE_DBFS, 0.01);
        let current = vu.vu_db();
        if current > peak_seen {
            peak_seen = current;
        }
        if step == 30 {
            vu_at_300ms = current;
        }
    }

    assert!(
        (vu_at_300ms - 0.0).abs() <= 0.5,
        "VU needle at 300ms should be 0 VU +- 0.5 dB, got {vu_at_300ms:.3}"
    );
    assert!(
        peak_seen <= 0.8 && peak_seen >= 0.0,
        "VU overshoot should be modest and non-divergent, peak={peak_seen:.3}"
    );
    assert!(
        vu.vu_db().abs() < 0.05,
        "VU should settle cleanly at 0 VU, got {:.3}",
        vu.vu_db()
    );
}

#[test]
fn reel_angular_velocity_scales_with_tape_speed() {
    let mut state = TapeTransportDeckState::default_idle(DawThemeId::Dark);
    assert_eq!(state.left_angular_velocity_rad_s(), 0.0);

    state.transport_mode = TapeTransportMode::Playing;
    state.speed = TapeSpeedIps::Ips7_5;
    let w_7_5 = state.left_angular_velocity_rad_s();

    state.speed = TapeSpeedIps::Ips15;
    let w_15 = state.left_angular_velocity_rad_s();

    state.speed = TapeSpeedIps::Ips30;
    let w_30 = state.left_angular_velocity_rad_s();

    assert!(((w_15 / w_7_5) - 2.0).abs() < 1e-4);
    assert!(((w_30 / w_15) - 2.0).abs() < 1e-4);

    state.transport_mode = TapeTransportMode::Rewinding;
    assert!(state.left_angular_velocity_rad_s() < 0.0);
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
            TapeTransportDeckState::default_idle(theme_id),
            TapeTransportDeckState::playback_15ips_showcase(theme_id),
            TapeTransportDeckState::recording_30ips_hot_showcase(theme_id),
            TapeTransportDeckState::vintage_7_5ips_showcase(theme_id),
        ];
        for state in &states {
            for viewport in viewports {
                let layout = TapeTransportDeckLayout::compute(viewport);
                assert!(
                    layout.reel_panel_rect.origin.x + layout.reel_panel_rect.size.x
                        <= layout.vu_panel_rect.origin.x
                );
                let (cmds, stats) =
                    build_tape_transport_deck_commands_with_stats(state, viewport, theme_id);
                assert!(stats.chrome_primitives <= CHROME_MAX_PRIMITIVES);
                assert!(stats.reel_primitives <= REEL_CANVAS_MAX_PRIMITIVES);
                assert!(stats.vu_primitives <= ANALOG_VU_MAX_PRIMITIVES);
                assert!(stats.curve_primitives <= HYSTERESIS_CURVE_MAX_PRIMITIVES);
                assert!(
                    stats.total_primitives <= TAPE_TRANSPORT_DECK_MAX_PRIMITIVES,
                    "total primitives exceeded 1300: {}",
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
    let layout = TapeTransportDeckLayout::compute(viewport);
    let mut state = TapeTransportDeckState::default_idle(DawThemeId::Dark);

    let speed_30_pt = Vec2::new(
        layout.speed_rects[2].origin.x + 12.0,
        layout.speed_rects[2].origin.y + 10.0,
    );
    let action = handle_pointer_event(viewport, speed_30_pt, PointerPhase::Down);
    assert_eq!(
        action,
        Some(TapeTransportDeckAction::SetSpeed(TapeSpeedIps::Ips30))
    );
    if let Some(a) = action {
        apply_deck_action(&mut state, &a);
    }
    assert_eq!(state.speed, TapeSpeedIps::Ips30);

    let formula_gp9_pt = Vec2::new(
        layout.formula_rects[2].origin.x + 12.0,
        layout.formula_rects[2].origin.y + 10.0,
    );
    let action = handle_pointer_event(viewport, formula_gp9_pt, PointerPhase::Down);
    assert_eq!(
        action,
        Some(TapeTransportDeckAction::SetFormula(
            TapeFormulaVm::FormulaGp9
        ))
    );
    if let Some(a) = action {
        apply_deck_action(&mut state, &a);
    }
    assert_eq!(state.formula, TapeFormulaVm::FormulaGp9);

    let cmp_pt = Vec2::new(
        layout.compare_toggle_rect.origin.x + 12.0,
        layout.compare_toggle_rect.origin.y + 10.0,
    );
    let action = handle_pointer_event(viewport, cmp_pt, PointerPhase::Down);
    assert_eq!(action, Some(TapeTransportDeckAction::ToggleBaselineCompare));
    if let Some(a) = action {
        apply_deck_action(&mut state, &a);
    }
    assert!(!state.compare_baseline_enabled);

    let cal_pt = Vec2::new(
        layout.calibrate_btn_rect.origin.x + 12.0,
        layout.calibrate_btn_rect.origin.y + 10.0,
    );
    let action = handle_pointer_event(viewport, cal_pt, PointerPhase::Down);
    assert_eq!(action, Some(TapeTransportDeckAction::TriggerCalibration));
    if let Some(a) = action {
        apply_deck_action(&mut state, &a);
    }
    assert!(state.calibration_active);
    assert_eq!(state.calibration_count, 1);

    apply_deck_action(
        &mut state,
        &TapeTransportDeckAction::AdvanceTime {
            dt_sec: 0.3,
            left_dbfs: VU_REFERENCE_DBFS,
            right_dbfs: VU_REFERENCE_DBFS,
        },
    );
    assert!(state.left_vu.vu_db() > -2.0);
}

#[test]
fn offscreen_render_visual_acceptance() {
    let capture_dir = std::env::var_os("TAPE_TRANSPORT_DECK_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create tape transport deck capture dir");
    }

    let cases = [
        (
            "tape_transport_deck_dark_1280x800",
            DawThemeId::Dark,
            TapeTransportDeckState::playback_15ips_showcase(DawThemeId::Dark),
        ),
        (
            "tape_transport_deck_light_1280x800",
            DawThemeId::Light,
            TapeTransportDeckState::playback_15ips_showcase(DawThemeId::Light),
        ),
        (
            "tape_transport_deck_warm_analog_1280x800",
            DawThemeId::WarmAnalog,
            TapeTransportDeckState::vintage_7_5ips_showcase(DawThemeId::WarmAnalog),
        ),
        (
            "tape_transport_deck_high_contrast_1280x800",
            DawThemeId::HighContrast,
            TapeTransportDeckState::recording_30ips_hot_showcase(DawThemeId::HighContrast),
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id, state) in cases {
        let app = TapeDeckTestApp::new(state, 1280.0, 800.0);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, 1280, 800) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render tape transport deck frame");

        let full_rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_TAPE_TRANSPORT_DECK_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_TAPE_TRANSPORT_DECK_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save tape transport deck png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        let full_rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
    }
}
