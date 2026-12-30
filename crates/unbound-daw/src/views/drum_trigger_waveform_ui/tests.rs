use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};

use crate::views::drum_trigger_waveform_ui::copy::{
    UI_COPY_CATALOG, format_correlation_zh, format_db_zh, format_ms_zh, format_subsample_delay_zh,
};
use crate::views::drum_trigger_waveform_ui::render::{
    KEY_DRUM_TRIGGER_WAVEFORM_CANVAS, KEY_DRUM_TRIGGER_WAVEFORM_ROOT,
    build_drum_trigger_waveform_commands_with_stats, build_drum_trigger_waveform_view,
    handle_pointer_event,
};
use crate::views::drum_trigger_waveform_ui::state::{
    BLEED_PHASE_METERS_MAX_PRIMITIVES, DRUM_TRIGGER_WAVEFORM_MAX_PRIMITIVES, DragTarget,
    DrumTriggerWaveformAction, DrumTriggerWaveformLayout, DrumTriggerWaveformUiState,
    MAX_RETRIGGER_GUARD_MS, MAX_WAVEFORM_BUCKETS, MIN_RETRIGGER_GUARD_MS, PhaseAlignModeVm,
    PhaseLockStateVm, PointerPhase, THRESHOLD_OVERLAY_MAX_PRIMITIVES,
    WAVEFORM_CANVAS_MAX_PRIMITIVES, apply_waveform_action,
};
use crate::views::drum_trigger_waveform_ui::theme_bridge::DrumTriggerWaveformColors;
use crate::views::drum_trigger_waveform_ui::waveform_canvas::downsample_buckets;
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;

struct DrumTriggerWaveformTestApp {
    state: DrumTriggerWaveformUiState,
    width: f32,
    height: f32,
}

impl DrumTriggerWaveformTestApp {
    fn new(state: DrumTriggerWaveformUiState, width: f32, height: f32) -> Self {
        Self {
            state,
            width,
            height,
        }
    }
}

impl Application for DrumTriggerWaveformTestApp {
    type State = DrumTriggerWaveformUiState;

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
        build_drum_trigger_waveform_view(state, Vec2::new(self.width, self.height), builder);
    }
}

fn source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/drum_trigger_waveform_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read drum_trigger_waveform_ui dir");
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
            "forbidden low-level keyword in {file_name}"
        );
        assert!(
            !content.contains(extern_kw),
            "forbidden ffi linkage keyword in {file_name}"
        );
        assert!(
            !content.contains(hash_map),
            "forbidden map type in {file_name}"
        );
        assert!(
            !content.contains(hash_set),
            "forbidden set type in {file_name}"
        );
        assert!(
            !content.contains(hardcoded_rgba),
            "hardcoded draw2d color in {file_name}"
        );
        assert!(
            !content.contains(color_ctor_from),
            "hardcoded color factory in {file_name}"
        );
        assert!(
            !content.contains(color_ctor_new),
            "hardcoded 8-bit color new in {file_name}"
        );
        assert!(
            !content.contains(color_ctor_rgb),
            "hardcoded 8-bit color rgb in {file_name}"
        );
        if file_name != "tests.rs" {
            assert!(
                !content.contains(unwrap_call),
                "forbidden unchecked unwrap in {file_name}"
            );
            assert!(
                !content.contains(expect_call),
                "forbidden unchecked expect in {file_name}"
            );
            assert!(
                !content.contains(panic_macro),
                "forbidden abort macro in {file_name}"
            );
            assert!(
                !content.contains(todo_macro),
                "forbidden todo macro in {file_name}"
            );
            assert!(
                !content.contains(unimpl_macro),
                "forbidden unimplemented macro in {file_name}"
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
        "DRUMTRIG",
        "RFC",
        "Draw2dCommand",
        "OffscreenTestHarness",
        "StudioThemeTokens",
        "Slate",
        "Addictive",
        "Superior",
        "Lagrange",
        "ZDF",
        "SVF",
        "HFC",
        "NCC",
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
            "copy entry must be 100% Simplified Chinese without ASCII letters: {entry}"
        );
        for token in forbidden {
            assert!(
                !entry.contains(token),
                "forbidden jargon {token} found in copy entry: {entry}"
            );
        }
    }

    assert!(format_db_zh(f32::NAN).contains("分贝"));
    assert!(format_ms_zh(f32::INFINITY).contains("毫秒"));
    assert!(format_subsample_delay_zh(0.36, 17.35).contains("采样点"));
    assert_eq!(format_correlation_zh(0.94), "+0.94");
    assert_eq!(format_correlation_zh(-0.42), "-0.42");
    assert_eq!(format_correlation_zh(f32::NAN), "0.00");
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
        let colors = DrumTriggerWaveformColors::for_theme(theme_id);
        let primary_on_card = contrast_ratio(colors.text_primary, colors.card_bg);
        let primary_on_panel = contrast_ratio(colors.text_primary, colors.panel_bg);
        let primary_on_plot = contrast_ratio(colors.text_primary, colors.plot_bg);
        let scale_on_panel = contrast_ratio(colors.scale_text, colors.panel_bg);
        let threshold_on_plot = contrast_ratio(colors.threshold_line, colors.plot_bg);
        let hit_on_plot = contrast_ratio(colors.valid_hit_marker, colors.plot_bg);
        let guard_on_plot = contrast_ratio(colors.retrigger_guard_border, colors.plot_bg);
        let ghost_on_plot = contrast_ratio(colors.suppressed_ghost, colors.plot_bg);

        assert!(
            primary_on_card >= 4.5,
            "primary text on card failed contrast for {theme_id:?}: {primary_on_card}"
        );
        assert!(
            primary_on_panel >= 4.5,
            "primary text on panel failed contrast for {theme_id:?}: {primary_on_panel}"
        );
        assert!(
            primary_on_plot >= 4.5,
            "primary text on plot failed contrast for {theme_id:?}: {primary_on_plot}"
        );
        assert!(
            scale_on_panel >= 4.5,
            "scale text on panel failed contrast for {theme_id:?}: {scale_on_panel}"
        );
        assert!(
            threshold_on_plot >= 3.0,
            "threshold line on plot failed contrast for {theme_id:?}: {threshold_on_plot}"
        );
        assert!(
            hit_on_plot >= 3.0,
            "valid hit marker on plot failed contrast for {theme_id:?}: {hit_on_plot}"
        );
        assert!(
            guard_on_plot >= 3.0,
            "retrigger guard border on plot failed contrast for {theme_id:?}: {guard_on_plot}"
        );
        assert!(
            ghost_on_plot >= 3.0,
            "suppressed ghost marker on plot failed contrast for {theme_id:?}: {ghost_on_plot}"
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
            DrumTriggerWaveformUiState::empty_idle(theme_id),
            DrumTriggerWaveformUiState::snare_bleed_showcase(theme_id),
            DrumTriggerWaveformUiState::kick_phase_showcase(theme_id),
            DrumTriggerWaveformUiState::heavy_stress_showcase(theme_id),
        ];
        for state in &states {
            let downsampled = downsample_buckets(&state.waveform_buckets, MAX_WAVEFORM_BUCKETS);
            assert!(downsampled.len() <= MAX_WAVEFORM_BUCKETS);

            for viewport in viewports {
                let layout = DrumTriggerWaveformLayout::compute(viewport);
                assert!(layout.waveform_plot_rect.size.x >= 200.0);
                assert!(layout.waveform_plot_rect.size.y >= 140.0);
                assert!(
                    layout.waveform_panel_rect.origin.x + layout.waveform_panel_rect.size.x
                        <= layout.bleed_panel_rect.origin.x
                );

                let (cmds, stats) =
                    build_drum_trigger_waveform_commands_with_stats(state, viewport, theme_id);
                assert!(
                    stats.waveform_primitives <= WAVEFORM_CANVAS_MAX_PRIMITIVES,
                    "waveform primitives exceeded budget: {}",
                    stats.waveform_primitives
                );
                assert!(
                    stats.threshold_primitives <= THRESHOLD_OVERLAY_MAX_PRIMITIVES,
                    "threshold primitives exceeded budget: {}",
                    stats.threshold_primitives
                );
                assert!(
                    stats.meters_primitives <= BLEED_PHASE_METERS_MAX_PRIMITIVES,
                    "meters primitives exceeded budget: {}",
                    stats.meters_primitives
                );
                assert!(
                    stats.total_primitives <= DRUM_TRIGGER_WAVEFORM_MAX_PRIMITIVES,
                    "total primitives exceeded budget 1300: {}",
                    stats.total_primitives
                );
                assert_eq!(cmds.len(), stats.total_primitives);
                assert!(stats.total_primitives >= 80);
            }
        }
    }
}

#[test]
fn threshold_and_retrigger_drag_state_machine() {
    let mut state = DrumTriggerWaveformUiState::snare_bleed_showcase(DawThemeId::Dark);
    let viewport = Vec2::new(1280.0, 800.0);
    let layout = DrumTriggerWaveformLayout::compute(viewport);

    let thresh_y = layout.db_to_y(state.threshold_db);
    let down_thresh = handle_pointer_event(
        &state,
        viewport,
        Vec2::new(layout.waveform_plot_rect.origin.x + 80.0, thresh_y),
        PointerPhase::Down,
    );
    assert_eq!(
        down_thresh,
        Some(DrumTriggerWaveformAction::BeginDrag(
            DragTarget::ThresholdLine
        ))
    );
    apply_waveform_action(
        &mut state,
        &DrumTriggerWaveformAction::BeginDrag(DragTarget::ThresholdLine),
    );
    assert_eq!(state.active_drag, DragTarget::ThresholdLine);

    let new_y = layout.db_to_y(-12.0);
    let move_thresh = handle_pointer_event(
        &state,
        viewport,
        Vec2::new(layout.waveform_plot_rect.origin.x + 80.0, new_y),
        PointerPhase::Move,
    );
    assert!(matches!(
        move_thresh,
        Some(DrumTriggerWaveformAction::SetThresholdDb(v)) if (v - (-12.0)).abs() < 0.2
    ));
    if let Some(action) = move_thresh {
        apply_waveform_action(&mut state, &action);
    }
    assert!((state.threshold_db - (-12.0)).abs() < 0.2);

    let up_thresh = handle_pointer_event(
        &state,
        viewport,
        Vec2::new(layout.waveform_plot_rect.origin.x + 80.0, new_y),
        PointerPhase::Up,
    );
    assert_eq!(up_thresh, Some(DrumTriggerWaveformAction::EndDrag));
    apply_waveform_action(&mut state, &DrumTriggerWaveformAction::EndDrag);
    assert_eq!(state.active_drag, DragTarget::None);

    let guard_rect = layout.guard_edge_handle_rect(&state);
    let guard_center = Vec2::new(
        guard_rect.origin.x + guard_rect.size.x * 0.5,
        guard_rect.origin.y + 30.0,
    );
    let down_guard = handle_pointer_event(&state, viewport, guard_center, PointerPhase::Down);
    assert_eq!(
        down_guard,
        Some(DrumTriggerWaveformAction::BeginDrag(
            DragTarget::RetriggerGuardEdge
        ))
    );
    apply_waveform_action(
        &mut state,
        &DrumTriggerWaveformAction::BeginDrag(DragTarget::RetriggerGuardEdge),
    );

    let anchor_ms = state.primary_guard_anchor_ms();
    let target_x = layout.time_to_x(anchor_ms + 45.0, state.window_duration_ms);
    let move_guard = handle_pointer_event(
        &state,
        viewport,
        Vec2::new(target_x, guard_center.y),
        PointerPhase::Move,
    );
    assert!(matches!(
        move_guard,
        Some(DrumTriggerWaveformAction::SetRetriggerGuardMs(ms)) if (ms - 45.0).abs() < 0.5
    ));
    if let Some(action) = move_guard {
        apply_waveform_action(&mut state, &action);
    }
    assert!((state.retrigger_guard_ms - 45.0).abs() < 0.5);

    apply_waveform_action(
        &mut state,
        &DrumTriggerWaveformAction::SetRetriggerGuardMs(2.0),
    );
    assert!((state.retrigger_guard_ms - MIN_RETRIGGER_GUARD_MS).abs() < 1e-4);
    apply_waveform_action(
        &mut state,
        &DrumTriggerWaveformAction::SetRetriggerGuardMs(250.0),
    );
    assert!((state.retrigger_guard_ms - MAX_RETRIGGER_GUARD_MS).abs() < 1e-4);
    apply_waveform_action(&mut state, &DrumTriggerWaveformAction::EndDrag);

    let bleed_btn = Vec2::new(
        layout.bleed_toggle_rect.origin.x + 16.0,
        layout.bleed_toggle_rect.origin.y + 10.0,
    );
    assert_eq!(
        handle_pointer_event(&state, viewport, bleed_btn, PointerPhase::Down),
        Some(DrumTriggerWaveformAction::ToggleBleedGate)
    );
    let before_bleed = state.bleed.enabled;
    apply_waveform_action(&mut state, &DrumTriggerWaveformAction::ToggleBleedGate);
    assert_eq!(state.bleed.enabled, !before_bleed);

    let phase_btn = Vec2::new(
        layout.phase_mode_rect.origin.x + 16.0,
        layout.phase_mode_rect.origin.y + 10.0,
    );
    assert_eq!(
        handle_pointer_event(&state, viewport, phase_btn, PointerPhase::Down),
        Some(DrumTriggerWaveformAction::CyclePhaseAlignMode)
    );
    apply_waveform_action(&mut state, &DrumTriggerWaveformAction::CyclePhaseAlignMode);
    assert_eq!(state.phase.mode, PhaseAlignModeVm::ManualSamples);
    apply_waveform_action(&mut state, &DrumTriggerWaveformAction::CyclePhaseAlignMode);
    assert_eq!(state.phase.mode, PhaseAlignModeVm::Disabled);
    assert_eq!(state.phase.lock_state, PhaseLockStateVm::Bypassed);
}

#[test]
fn offscreen_render_visual_acceptance() {
    let capture_dir = std::env::var_os("DRUM_TRIGGER_WAVEFORM_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create drum trigger waveform capture dir");
    }

    let dark_1280 = DrumTriggerWaveformUiState::snare_bleed_showcase(DawThemeId::Dark);
    let light_1280 = DrumTriggerWaveformUiState::snare_bleed_showcase(DawThemeId::Light);
    let mut dark_1024 = DrumTriggerWaveformUiState::kick_phase_showcase(DawThemeId::Dark);
    dark_1024.selected_hit_index = Some(4);
    let mut light_1024 = DrumTriggerWaveformUiState::kick_phase_showcase(DawThemeId::Light);
    light_1024.phase.correlation = -0.36;
    light_1024.phase.lock_state = PhaseLockStateVm::InvertedWarning;

    let cases = [
        (
            "drum_trigger_waveform_dark_1280x800",
            DawThemeId::Dark,
            dark_1280,
            1280u32,
            800u32,
        ),
        (
            "drum_trigger_waveform_light_1280x800",
            DawThemeId::Light,
            light_1280,
            1280u32,
            800u32,
        ),
        (
            "drum_trigger_waveform_dark_1024x720",
            DawThemeId::Dark,
            dark_1024,
            1024u32,
            720u32,
        ),
        (
            "drum_trigger_waveform_light_1024x720",
            DawThemeId::Light,
            light_1024,
            1024u32,
            720u32,
        ),
    ];

    let mut pair_1280 = Vec::new();
    for (name, theme_id, state, width, height) in cases {
        let app = DrumTriggerWaveformTestApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render drum trigger waveform frame");

        let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_DRUM_TRIGGER_WAVEFORM_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_DRUM_TRIGGER_WAVEFORM_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save drum trigger waveform png");
        }
        if width == 1280 {
            pair_1280.push(img);
        }
    }

    if pair_1280.len() == 2 {
        let full_rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
        assert!(pair_1280[0].diff_region_ratio(&pair_1280[1], full_rect, 4) > 0.15);
    }
}
