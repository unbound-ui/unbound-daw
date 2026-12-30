use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};

use crate::views::control_surface_deck_ui::copy::{
    UI_COPY_CATALOG, format_bank_window_zh, format_channel_index_zh, format_fader_db_with_unit_zh,
    format_fader_db_zh, format_lcd_channel_label_zh, format_pan_value_zh,
};
use crate::views::control_surface_deck_ui::render::{
    KEY_CONTROL_SURFACE_DECK_CANVAS, KEY_CONTROL_SURFACE_DECK_ROOT,
    build_control_surface_deck_commands, build_control_surface_deck_commands_with_stats,
    build_control_surface_deck_view, handle_pointer_event,
};
use crate::views::control_surface_deck_ui::state::{
    CONTROL_SURFACE_BANK_SIZE, CONTROL_SURFACE_DECK_MAX_PRIMITIVES, ControlSurfaceDeckAction,
    ControlSurfaceDeckLayout, ControlSurfaceDeckState, LedState, PointerPhase, StripLedKind,
    TakeoverHint, TransportButtonKind, VPotLedMode, apply_deck_action,
};
use crate::views::control_surface_deck_ui::theme_bridge::ControlSurfaceColors;
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;

struct ControlSurfaceDeckTestApp {
    state: ControlSurfaceDeckState,
    width: f32,
    height: f32,
}

impl ControlSurfaceDeckTestApp {
    fn new(state: ControlSurfaceDeckState, width: f32, height: f32) -> Self {
        Self {
            state,
            width,
            height,
        }
    }
}

impl Application for ControlSurfaceDeckTestApp {
    type State = ControlSurfaceDeckState;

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
        build_control_surface_deck_view(state, Vec2::new(self.width, self.height), builder);
    }
}

fn source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/control_surface_deck_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read control_surface_deck_ui dir");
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
        "MCU",
        "OSC",
        "V-Pot",
        "Bank",
        "Nudge",
        "Mute",
        "Solo",
        "RecArm",
        "Select",
        "Draw2dCommand",
        "OffscreenTestHarness",
        "StudioThemeTokens",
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

    assert_eq!(format_bank_window_zh(0, 32), "通道 01–08 / 32");
    assert_eq!(format_channel_index_zh(0), "01");
    assert_eq!(format_lcd_channel_label_zh(0, "底鼓组"), "01 底鼓组");
    assert_eq!(format_fader_db_zh(0.75), "0.0");
    assert_eq!(format_fader_db_zh(0.0), "-∞");
    assert!(format_fader_db_with_unit_zh(0.75).contains("分贝"));
    assert_eq!(format_pan_value_zh(0.5), "居中");
    assert!(format_pan_value_zh(0.25).starts_with('左'));
    assert!(format_pan_value_zh(0.75).starts_with('右'));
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
        let colors = ControlSurfaceColors::for_theme(theme_id);
        let min_body = theme_id.min_body_contrast_ratio();
        let text_on_panel = contrast_ratio(colors.text_primary, colors.panel_bg);
        let text_on_card = contrast_ratio(colors.text_primary, colors.card_bg);
        let text_on_canvas = contrast_ratio(colors.text_primary, colors.canvas_bg);
        let lcd_on_cell = contrast_ratio(colors.lcd_text_primary, colors.lcd_cell_bg);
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
            lcd_on_cell >= min_body,
            "lcd_on_cell failed for {theme_id:?}: {lcd_on_cell} < {min_body}"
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
fn full_load_primitive_budget_and_layout_alignment() {
    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    let viewports = [Vec2::new(1280.0, 800.0), Vec2::new(1024.0, 720.0)];

    for theme_id in themes {
        let states = [
            ControlSurfaceDeckState::default_idle(theme_id),
            ControlSurfaceDeckState::studio_mix_showcase(theme_id),
            ControlSurfaceDeckState::full_load_stress_showcase(theme_id),
        ];
        for state in &states {
            for viewport in viewports {
                let layout = ControlSurfaceDeckLayout::compute(viewport);
                for col in 0..CONTROL_SURFACE_BANK_SIZE {
                    assert!(
                        (layout.lcd_channel_rects[col].origin.x - layout.strip_rects[col].origin.x)
                            .abs()
                            < 0.01,
                        "LCD column {col} must align with strip column"
                    );
                    assert!(
                        (layout.lcd_channel_rects[col].size.x - layout.strip_rects[col].size.x)
                            .abs()
                            < 0.01,
                        "LCD column width {col} must match strip width"
                    );
                }
                assert!(
                    (layout.lcd_master_rect.origin.x - layout.master_strip_rect.origin.x).abs()
                        < 0.01
                );
                assert!(
                    layout.strip_rects[CONTROL_SURFACE_BANK_SIZE - 1].origin.x
                        + layout.strip_rects[CONTROL_SURFACE_BANK_SIZE - 1].size.x
                        < layout.master_strip_rect.origin.x
                );
                assert!(
                    layout.lcd_bar_rect.origin.y + layout.lcd_bar_rect.size.y
                        < layout.strip_rects[0].origin.y
                );
                assert!(
                    layout.strip_rects[0].origin.y + layout.strip_rects[0].size.y
                        < layout.bottom_bar_rect.origin.y
                );

                let (cmds, stats) =
                    build_control_surface_deck_commands_with_stats(state, viewport, theme_id);
                let direct = build_control_surface_deck_commands(state, viewport, theme_id);
                assert_eq!(cmds.len(), direct.len());
                assert_eq!(cmds.len(), stats.total_primitives);
                assert!(
                    stats.total_primitives <= CONTROL_SURFACE_DECK_MAX_PRIMITIVES,
                    "total primitives exceeded 1350: {}",
                    stats.total_primitives
                );
                assert!(stats.total_primitives >= 200);
            }
        }
    }
}

#[test]
fn vpot_modes_and_interactive_pointer_transitions() {
    assert_eq!(
        VPotLedMode::Single
            .active_led_mask(0.5)
            .iter()
            .filter(|&&b| b)
            .count(),
        1
    );
    assert!(
        VPotLedMode::BoostCut
            .active_led_mask(1.0)
            .iter()
            .filter(|&&b| b)
            .count()
            >= 6
    );
    assert_eq!(
        VPotLedMode::Wrap
            .active_led_mask(1.0)
            .iter()
            .filter(|&&b| b)
            .count(),
        11
    );
    assert_eq!(
        VPotLedMode::Spread
            .active_led_mask(1.0)
            .iter()
            .filter(|&&b| b)
            .count(),
        11
    );

    let viewport = Vec2::new(1280.0, 800.0);
    let layout = ControlSurfaceDeckLayout::compute(viewport);
    let mut state = ControlSurfaceDeckState::studio_mix_showcase(DawThemeId::Dark);

    let fader1 = layout.fader_track_rects[1];
    let pt = Vec2::new(
        fader1.origin.x + fader1.size.x * 0.5,
        fader1.origin.y + 30.0,
    );
    let action = handle_pointer_event(viewport, pt, PointerPhase::Down);
    assert!(matches!(
        action,
        Some(ControlSurfaceDeckAction::SetChannelFader {
            slot: 1,
            touched: true,
            ..
        })
    ));
    if let Some(a) = action {
        apply_deck_action(&mut state, &a);
    }
    assert_eq!(state.strips[1].takeover, TakeoverHint::Synced);
    assert!(state.strips[1].fader_touched);

    let mute_pt = Vec2::new(
        layout.led_mute_rects[0].origin.x + 8.0,
        layout.led_mute_rects[0].origin.y + 8.0,
    );
    let action = handle_pointer_event(viewport, mute_pt, PointerPhase::Down);
    assert_eq!(
        action,
        Some(ControlSurfaceDeckAction::ToggleChannelLed {
            slot: 0,
            kind: StripLedKind::Mute,
        })
    );
    if let Some(a) = action {
        apply_deck_action(&mut state, &a);
    }
    assert_eq!(state.strips[0].mute, LedState::On);

    let vpot_pt = Vec2::new(
        layout.vpot_rects[0].origin.x + layout.vpot_rects[0].size.x - 8.0,
        layout.vpot_rects[0].origin.y + 20.0,
    );
    let action = handle_pointer_event(viewport, vpot_pt, PointerPhase::Down);
    assert_eq!(
        action,
        Some(ControlSurfaceDeckAction::StepChannelVPot {
            slot: 0,
            delta: 0.1,
        })
    );
    if let Some(a) = action {
        apply_deck_action(&mut state, &a);
    }
    assert!(state.strips[0].vpot_norm > 0.55);

    let bank_next_pt = Vec2::new(
        layout.bank_next_rect.origin.x + 12.0,
        layout.bank_next_rect.origin.y + 12.0,
    );
    let action = handle_pointer_event(viewport, bank_next_pt, PointerPhase::Down);
    assert_eq!(
        action,
        Some(ControlSurfaceDeckAction::ShiftBank { delta_tracks: 8 })
    );
    if let Some(a) = action {
        apply_deck_action(&mut state, &a);
    }
    assert_eq!(state.bank_offset, 8);

    let nudge_left_pt = Vec2::new(
        layout.nudge_left_rect.origin.x + 12.0,
        layout.nudge_left_rect.origin.y + 12.0,
    );
    let action = handle_pointer_event(viewport, nudge_left_pt, PointerPhase::Down);
    assert_eq!(
        action,
        Some(ControlSurfaceDeckAction::ShiftBank { delta_tracks: -1 })
    );
    if let Some(a) = action {
        apply_deck_action(&mut state, &a);
    }
    assert_eq!(state.bank_offset, 7);

    let stop_pt = Vec2::new(
        layout.transport_rects[2].origin.x + 12.0,
        layout.transport_rects[2].origin.y + 12.0,
    );
    let action = handle_pointer_event(viewport, stop_pt, PointerPhase::Down);
    assert_eq!(
        action,
        Some(ControlSurfaceDeckAction::PressTransport(
            TransportButtonKind::Stop
        ))
    );
    if let Some(a) = action {
        apply_deck_action(&mut state, &a);
    }
    assert!(!state.transport.playing);

    let tc_pt = Vec2::new(
        layout.timecode_rect.origin.x + 14.0,
        layout.timecode_rect.origin.y + 14.0,
    );
    let action = handle_pointer_event(viewport, tc_pt, PointerPhase::Down);
    assert_eq!(action, Some(ControlSurfaceDeckAction::ToggleTimecodeMode));
    if let Some(a) = action {
        apply_deck_action(&mut state, &a);
    }
    assert!(state.timecode.smpte_mode);

    let prev_phase = state.blink_phase;
    apply_deck_action(
        &mut state,
        &ControlSurfaceDeckAction::AdvanceAnimation { dt_sec: 0.25 },
    );
    assert!((state.blink_phase - prev_phase).abs() > 0.1);
}

#[test]
fn offscreen_render_visual_acceptance() {
    let capture_dir = std::env::var_os("CONTROL_SURFACE_DECK_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create control surface deck capture dir");
    }

    let cases = [
        (
            "control_surface_deck_dark_1280x800",
            DawThemeId::Dark,
            ControlSurfaceDeckState::studio_mix_showcase(DawThemeId::Dark),
        ),
        (
            "control_surface_deck_light_1280x800",
            DawThemeId::Light,
            ControlSurfaceDeckState::studio_mix_showcase(DawThemeId::Light),
        ),
        (
            "control_surface_deck_warm_analog_1280x800",
            DawThemeId::WarmAnalog,
            ControlSurfaceDeckState::studio_mix_showcase(DawThemeId::WarmAnalog),
        ),
        (
            "control_surface_deck_high_contrast_1280x800",
            DawThemeId::HighContrast,
            ControlSurfaceDeckState::studio_mix_showcase(DawThemeId::HighContrast),
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id, state) in cases {
        let app = ControlSurfaceDeckTestApp::new(state, 1280.0, 800.0);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, 1280, 800) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render control surface deck frame");

        let full_rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_CONTROL_SURFACE_DECK_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_CONTROL_SURFACE_DECK_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save control surface deck png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        let full_rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
    }
}
