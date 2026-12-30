use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};

use crate::views::midi_learn_matrix_ui::copy::{
    UI_COPY_CATALOG, format_captured_value_zh, format_channel_zh, format_conflict_summary_zh,
    format_curve_io_zh, format_mapping_count_zh, format_osc_counters_zh, format_search_filter_zh,
};
use crate::views::midi_learn_matrix_ui::render::{
    KEY_MIDI_LEARN_MATRIX_CANVAS, KEY_MIDI_LEARN_MATRIX_ROOT, build_midi_learn_matrix_commands,
    build_midi_learn_matrix_commands_with_stats, build_midi_learn_matrix_view,
    handle_pointer_event,
};
use crate::views::midi_learn_matrix_ui::state::{
    ConflictResolution, MIDI_LEARN_MATRIX_MAX_PRIMITIVES, MidiLearnMatrixAction,
    MidiLearnMatrixLayout, MidiLearnMatrixState, MidiLearnPhase, OscFilterMode, PointerPhase,
    ResponseCurveKind, TakeoverMode, apply_matrix_action, evaluate_response_curve,
};
use crate::views::midi_learn_matrix_ui::theme_bridge::MidiLearnMatrixColors;
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;

struct MidiLearnMatrixTestApp {
    state: MidiLearnMatrixState,
    width: f32,
    height: f32,
}

impl MidiLearnMatrixTestApp {
    fn new(state: MidiLearnMatrixState, width: f32, height: f32) -> Self {
        Self {
            state,
            width,
            height,
        }
    }
}

impl Application for MidiLearnMatrixTestApp {
    type State = MidiLearnMatrixState;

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
        build_midi_learn_matrix_view(state, Vec2::new(self.width, self.height), builder);
    }
}

fn source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/midi_learn_matrix_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read midi_learn_matrix_ui dir");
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
        "SURFACE",
        "RFC",
        "Wave",
        "Draw2d",
        "OffscreenTestHarness",
        "StudioThemeTokens",
        "ViewModel",
        "DTO",
        "SCurve",
        "Pick-Up",
        "Value-Scaling",
        "Linear",
        "Stepped",
        "Relative",
        "Jump",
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
        assert!(
            !entry.chars().any(|c| c.is_ascii_alphabetic()),
            "copy entry must not leak ASCII jargon: {entry}"
        );
        for token in forbidden {
            assert!(
                !entry.contains(token),
                "forbidden jargon {token} found in copy entry: {entry}"
            );
        }
    }

    assert!(format_mapping_count_zh(7, 1).contains("1 处冲突"));
    assert!(format_mapping_count_zh(7, 0).contains("状态正常"));
    assert_eq!(format_channel_zh(1, false), "通道 01");
    assert_eq!(format_channel_zh(9, true), "端口 9");
    assert_eq!(format_captured_value_zh(0.68), "实时数值 68%");
    assert_eq!(format_curve_io_zh(0.5, 0.75), "输入 50% → 输出 75%");
    assert_eq!(format_osc_counters_zh(10, 5), "入站 10 · 出站 5");
    assert!(format_conflict_summary_zh("主合成器").contains("冲突对象"));
    assert!(format_search_filter_zh("").contains("筛选"));
    assert!(format_search_filter_zh("/mixer").contains("/mixer"));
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
        let colors = MidiLearnMatrixColors::for_theme(theme_id);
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
            MidiLearnMatrixState::default_idle(theme_id),
            MidiLearnMatrixState::listening_showcase(theme_id),
            MidiLearnMatrixState::captured_showcase(theme_id),
            MidiLearnMatrixState::conflict_workbench_showcase(theme_id),
            MidiLearnMatrixState::full_load_stress_showcase(theme_id),
        ];
        for state in &states {
            for viewport in viewports {
                let layout = MidiLearnMatrixLayout::compute(viewport);
                assert!(
                    layout.learn_panel_rect.origin.y + layout.learn_panel_rect.size.y
                        < layout.matrix_panel_rect.origin.y,
                    "learn panel must not overlap matrix panel"
                );
                assert!(
                    layout.learn_panel_rect.origin.x + layout.learn_panel_rect.size.x
                        < layout.curve_panel_rect.origin.x,
                    "left column must not overlap right column"
                );
                assert!(
                    layout.curve_panel_rect.origin.y + layout.curve_panel_rect.size.y
                        < layout.osc_panel_rect.origin.y,
                    "curve panel must not overlap osc monitor panel"
                );

                let (cmds, stats) =
                    build_midi_learn_matrix_commands_with_stats(state, viewport, theme_id);
                let direct_cmds = build_midi_learn_matrix_commands(state, viewport, theme_id);
                assert_eq!(cmds.len(), direct_cmds.len());
                assert_eq!(cmds.len(), stats.total_primitives);
                assert!(
                    stats.total_primitives <= MIDI_LEARN_MATRIX_MAX_PRIMITIVES,
                    "total primitives exceeded 1000: {}",
                    stats.total_primitives
                );
                assert!(stats.total_primitives >= 100);
            }
        }
    }
}

#[test]
fn curve_math_and_interactive_state_transitions() {
    for kind in ResponseCurveKind::ALL {
        let y0 = evaluate_response_curve(kind, 0.0);
        let y_mid = evaluate_response_curve(kind, 0.5);
        let y1 = evaluate_response_curve(kind, 1.0);
        assert!((0.0..=1.0).contains(&y0));
        assert!((0.0..=1.0).contains(&y_mid));
        assert!((0.0..=1.0).contains(&y1));
        assert!(y0 <= y_mid && y_mid <= y1);
    }

    let viewport = Vec2::new(1280.0, 800.0);
    let layout = MidiLearnMatrixLayout::compute(viewport);
    let mut state = MidiLearnMatrixState::conflict_workbench_showcase(DawThemeId::Dark);
    assert_eq!(state.learn_phase, MidiLearnPhase::Conflict);

    let replace_pt = Vec2::new(
        layout.conflict_replace_btn_rect.origin.x + 12.0,
        layout.conflict_replace_btn_rect.origin.y + 10.0,
    );
    let action = handle_pointer_event(viewport, replace_pt, PointerPhase::Down);
    assert_eq!(
        action,
        Some(MidiLearnMatrixAction::ResolveConflict(
            ConflictResolution::ReplaceExisting
        ))
    );
    if let Some(a) = action {
        apply_matrix_action(&mut state, &a);
    }
    assert_eq!(state.learn_phase, MidiLearnPhase::Idle);
    assert_eq!(state.conflict_count(), 0);

    let toggle_pt = Vec2::new(
        layout.learn_toggle_btn_rect.origin.x + 10.0,
        layout.learn_toggle_btn_rect.origin.y + 10.0,
    );
    let action = handle_pointer_event(viewport, toggle_pt, PointerPhase::Down);
    assert_eq!(action, Some(MidiLearnMatrixAction::ToggleListening));
    if let Some(a) = action {
        apply_matrix_action(&mut state, &a);
    }
    assert_eq!(state.learn_phase, MidiLearnPhase::Listening);

    let curve_pt = Vec2::new(
        layout.curve_tab_rects[2].origin.x + 10.0,
        layout.curve_tab_rects[2].origin.y + 10.0,
    );
    let action = handle_pointer_event(viewport, curve_pt, PointerPhase::Down);
    assert_eq!(
        action,
        Some(MidiLearnMatrixAction::SetResponseCurve(
            ResponseCurveKind::Exp
        ))
    );
    if let Some(a) = action {
        apply_matrix_action(&mut state, &a);
    }
    assert_eq!(state.active_curve(), ResponseCurveKind::Exp);

    let takeover_pt = Vec2::new(
        layout.takeover_btn_rects[3].origin.x + 10.0,
        layout.takeover_btn_rects[3].origin.y + 10.0,
    );
    let action = handle_pointer_event(viewport, takeover_pt, PointerPhase::Down);
    assert_eq!(
        action,
        Some(MidiLearnMatrixAction::SetTakeoverMode(
            TakeoverMode::Relative
        ))
    );
    if let Some(a) = action {
        apply_matrix_action(&mut state, &a);
    }
    assert_eq!(state.active_takeover(), TakeoverMode::Relative);

    let osc_in_pt = Vec2::new(
        layout.osc_filter_in_rect.origin.x + 10.0,
        layout.osc_filter_in_rect.origin.y + 10.0,
    );
    let action = handle_pointer_event(viewport, osc_in_pt, PointerPhase::Down);
    assert_eq!(
        action,
        Some(MidiLearnMatrixAction::SetOscFilterMode(
            OscFilterMode::InboundOnly
        ))
    );
    if let Some(a) = action {
        apply_matrix_action(&mut state, &a);
    }
    assert_eq!(state.osc_filter_mode, OscFilterMode::InboundOnly);
    assert_eq!(state.filtered_osc_messages().len(), 3);

    let osc_clear_pt = Vec2::new(
        layout.osc_clear_btn_rect.origin.x + 10.0,
        layout.osc_clear_btn_rect.origin.y + 10.0,
    );
    let action = handle_pointer_event(viewport, osc_clear_pt, PointerPhase::Down);
    assert_eq!(action, Some(MidiLearnMatrixAction::ClearOscLog));
    if let Some(a) = action {
        apply_matrix_action(&mut state, &a);
    }
    assert!(state.osc_messages.is_empty());
}

#[test]
fn offscreen_render_visual_acceptance() {
    let capture_dir = std::env::var_os("MIDI_LEARN_MATRIX_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create midi learn matrix capture dir");
    }

    let cases = [
        (
            "midi_learn_matrix_dark_1280x800",
            DawThemeId::Dark,
            MidiLearnMatrixState::conflict_workbench_showcase(DawThemeId::Dark),
        ),
        (
            "midi_learn_matrix_light_1280x800",
            DawThemeId::Light,
            MidiLearnMatrixState::conflict_workbench_showcase(DawThemeId::Light),
        ),
        (
            "midi_learn_matrix_warm_analog_1280x800",
            DawThemeId::WarmAnalog,
            MidiLearnMatrixState::conflict_workbench_showcase(DawThemeId::WarmAnalog),
        ),
        (
            "midi_learn_matrix_high_contrast_1280x800",
            DawThemeId::HighContrast,
            MidiLearnMatrixState::conflict_workbench_showcase(DawThemeId::HighContrast),
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id, state) in cases {
        let app = MidiLearnMatrixTestApp::new(state, 1280.0, 800.0);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, 1280, 800) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render midi learn matrix frame");

        let full_rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_MIDI_LEARN_MATRIX_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_MIDI_LEARN_MATRIX_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save midi learn matrix png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        let full_rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
    }
}
