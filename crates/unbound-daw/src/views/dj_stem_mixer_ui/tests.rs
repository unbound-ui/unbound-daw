use std::fs;
use std::path::PathBuf;

use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};

use crate::views::dj_stem_mixer_ui::DjStemMixerHarnessApp;
use crate::views::dj_stem_mixer_ui::copy::{
    UI_COPY_CATALOG, format_crossfader_balance_zh, format_cue_mix_zh, format_focused_deck_zh,
    format_fx_wet_zh, format_master_clock_zh, format_percent_zh, format_trim_db_zh,
};
use crate::views::dj_stem_mixer_ui::render::{
    KEY_DJ_STEM_MIXER_CANVAS, KEY_DJ_STEM_MIXER_ROOT, build_dj_stem_mixer_commands,
    build_dj_stem_mixer_commands_with_stats, handle_pointer_event,
};
use crate::views::dj_stem_mixer_ui::state::{
    BeatFxKind, CrossfaderAssign, CrossfaderCurve, DJ_STEM_MIXER_MAX_PRIMITIVES,
    DJ_STUDIO_COMBINED_MAX_PRIMITIVES, DJ_TURNTABLE_DECK_BUDGET_PRIMITIVES, DeckSlot,
    DjStemMixerLayout, DjStemMixerState, DjStemMixerUiAction, EqBand, PadBankMode, PointerPhase,
    apply_dj_stem_mixer_action,
};
use crate::views::dj_stem_mixer_ui::theme::DjStemMixerStyle;
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;

fn source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/dj_stem_mixer_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read dj_stem_mixer_ui dir");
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
        "DJSTEM",
        "RFC",
        "Draw2dCommand",
        "OffscreenTestHarness",
        "StudioThemeTokens",
        "Traktor",
        "Rekordbox",
        "Serato",
        "djay",
        "PadBankMode",
        "CrossfaderCurve",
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

    assert!(format_master_clock_zh(126_000, "8A").contains("126.0 BPM"));
    assert!(format_focused_deck_zh(1).contains("唱盘 B"));
    assert_eq!(format_trim_db_zh(1.5), "+1.5 dB");
    assert_eq!(format_trim_db_zh(-2.0), "-2.0 dB");
    assert_eq!(format_percent_zh(0.75), "75%");
    assert!(format_crossfader_balance_zh(0.7, 0.3).contains("A 侧 70%"));
    assert!(format_cue_mix_zh(0.45).contains("45%"));
    assert!(format_fx_wet_zh(0.62).contains("62%"));
}

#[test]
fn all_four_themes_wcag_contrast_audit() {
    for theme_id in DawThemeId::ALL {
        let style = DjStemMixerStyle::from_theme(theme_id);
        let min_body = theme_id.min_body_contrast_ratio();
        let text_on_panel = contrast_ratio(style.text_primary, style.panel_bg);
        let text_on_card = contrast_ratio(style.text_primary, style.card_bg);
        let text_on_canvas = contrast_ratio(style.text_primary, style.canvas_bg);
        let accent_on_canvas = contrast_ratio(style.accent_primary, style.canvas_bg);
        let success_on_card = contrast_ratio(style.status_success, style.card_bg);
        let warn_on_card = contrast_ratio(style.status_warning, style.card_bg);
        let err_on_card = contrast_ratio(style.status_error, style.card_bg);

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
    let viewports = [Vec2::new(1280.0, 800.0), Vec2::new(1024.0, 720.0)];

    for theme_id in DawThemeId::ALL {
        let states = [
            DjStemMixerState::default_idle(theme_id),
            DjStemMixerState::live_performance_showcase(theme_id),
            DjStemMixerState::full_load_stress_showcase(theme_id),
        ];
        for state in &states {
            for viewport in viewports {
                let layout = DjStemMixerLayout::compute(viewport);
                assert!(
                    layout.mixer_panel_rect.origin.x + layout.mixer_panel_rect.size.x
                        < layout.stem_panel_rect.origin.x,
                    "mixer panel must not overlap right column"
                );
                assert!(
                    layout.mixer_panel_rect.origin.y + layout.mixer_panel_rect.size.y
                        < layout.crossfader_panel_rect.origin.y,
                    "mixer panel must not overlap crossfader panel"
                );
                assert!(
                    layout.stem_panel_rect.origin.y + layout.stem_panel_rect.size.y
                        < layout.beat_fx_panel_rect.origin.y,
                    "stem panel must not overlap beat fx panel"
                );
                assert!(
                    layout.beat_fx_panel_rect.origin.y + layout.beat_fx_panel_rect.size.y
                        < layout.pads_panel_rect.origin.y,
                    "beat fx panel must not overlap pads panel"
                );

                let (cmds, stats) =
                    build_dj_stem_mixer_commands_with_stats(state, viewport, theme_id);
                let direct_cmds = build_dj_stem_mixer_commands(state, viewport, theme_id);
                assert_eq!(cmds.len(), direct_cmds.len());
                assert_eq!(cmds.len(), stats.total_primitives);
                assert!(
                    stats.total_primitives <= DJ_STEM_MIXER_MAX_PRIMITIVES,
                    "total primitives exceeded 1050: {}",
                    stats.total_primitives
                );
                assert!(
                    stats.total_primitives + DJ_TURNTABLE_DECK_BUDGET_PRIMITIVES
                        <= DJ_STUDIO_COMBINED_MAX_PRIMITIVES,
                    "combined primitives exceeded 2400"
                );
                assert!(stats.total_primitives >= 250);
            }
        }
    }
}

#[test]
fn interactive_pointer_hit_testing_and_state_transitions() {
    let viewport = Vec2::new(1280.0, 800.0);
    let layout = DjStemMixerLayout::compute(viewport);
    let mut state = DjStemMixerState::live_performance_showcase(DawThemeId::Dark);

    let deck_b_hdr = layout.channel_strips[1].header_rect;
    let action = handle_pointer_event(
        viewport,
        Vec2::new(deck_b_hdr.origin.x + 12.0, deck_b_hdr.origin.y + 10.0),
        PointerPhase::Down,
    );
    assert_eq!(action, Some(DjStemMixerUiAction::FocusDeck(DeckSlot::B)));
    if let Some(a) = action {
        apply_dj_stem_mixer_action(&mut state, &a);
    }
    assert_eq!(state.focused_deck, DeckSlot::B);

    let kill_low = layout.channel_strips[0].eq_kill_rects[2];
    let action = handle_pointer_event(
        viewport,
        Vec2::new(kill_low.origin.x + 8.0, kill_low.origin.y + 8.0),
        PointerPhase::Down,
    );
    assert_eq!(
        action,
        Some(DjStemMixerUiAction::ToggleEqKill {
            deck: DeckSlot::A,
            band: EqBand::Low,
        })
    );
    if let Some(a) = action {
        apply_dj_stem_mixer_action(&mut state, &a);
    }
    assert!(state.channels[0].kill_low);

    let assign_thru = layout.channel_strips[0].assign_rects[1];
    let action = handle_pointer_event(
        viewport,
        Vec2::new(assign_thru.origin.x + 8.0, assign_thru.origin.y + 8.0),
        PointerPhase::Down,
    );
    assert_eq!(
        action,
        Some(DjStemMixerUiAction::SetCrossfaderAssign {
            deck: DeckSlot::A,
            assign: CrossfaderAssign::Thru,
        })
    );
    if let Some(a) = action {
        apply_dj_stem_mixer_action(&mut state, &a);
    }
    assert_eq!(state.channels[0].crossfader_assign, CrossfaderAssign::Thru);

    let pfl_a = layout.channel_strips[0].pfl_rect;
    let action = handle_pointer_event(
        viewport,
        Vec2::new(pfl_a.origin.x + 12.0, pfl_a.origin.y + 8.0),
        PointerPhase::Down,
    );
    assert_eq!(action, Some(DjStemMixerUiAction::TogglePflCue(DeckSlot::A)));
    if let Some(a) = action {
        apply_dj_stem_mixer_action(&mut state, &a);
    }
    assert!(state.channels[0].pfl_cue);

    let curve_fast = layout.curve_btn_rects[2];
    let action = handle_pointer_event(
        viewport,
        Vec2::new(curve_fast.origin.x + 16.0, curve_fast.origin.y + 16.0),
        PointerPhase::Down,
    );
    assert_eq!(
        action,
        Some(DjStemMixerUiAction::SetCrossfaderCurve(
            CrossfaderCurve::FastCutScratch
        ))
    );
    if let Some(a) = action {
        apply_dj_stem_mixer_action(&mut state, &a);
    }
    assert_eq!(state.crossfader_curve, CrossfaderCurve::FastCutScratch);

    let stem_kill = layout.stem_strips[2].kill_rect;
    let action = handle_pointer_event(
        viewport,
        Vec2::new(stem_kill.origin.x + 8.0, stem_kill.origin.y + 8.0),
        PointerPhase::Down,
    );
    assert_eq!(action, Some(DjStemMixerUiAction::ToggleStemKill(2)));
    if let Some(a) = action {
        apply_dj_stem_mixer_action(&mut state, &a);
    }
    assert!(state.focused_channel().stems[2].killed);

    let fx_roll = layout.fx_kind_rects[1];
    let action = handle_pointer_event(
        viewport,
        Vec2::new(fx_roll.origin.x + 12.0, fx_roll.origin.y + 10.0),
        PointerPhase::Down,
    );
    assert_eq!(
        action,
        Some(DjStemMixerUiAction::SelectBeatFxKind(BeatFxKind::BeatRoll))
    );
    if let Some(a) = action {
        apply_dj_stem_mixer_action(&mut state, &a);
    }
    assert_eq!(state.beat_fx.kind, BeatFxKind::BeatRoll);

    let mode_roll = layout.pad_mode_rects[1];
    let action = handle_pointer_event(
        viewport,
        Vec2::new(mode_roll.origin.x + 12.0, mode_roll.origin.y + 10.0),
        PointerPhase::Down,
    );
    assert_eq!(
        action,
        Some(DjStemMixerUiAction::SelectPadMode(PadBankMode::LoopRoll))
    );
    if let Some(a) = action {
        apply_dj_stem_mixer_action(&mut state, &a);
    }
    assert_eq!(state.pad_mode, PadBankMode::LoopRoll);

    let pad_4 = layout.pad_rects[4];
    let action = handle_pointer_event(
        viewport,
        Vec2::new(pad_4.origin.x + 12.0, pad_4.origin.y + 12.0),
        PointerPhase::Down,
    );
    assert_eq!(action, Some(DjStemMixerUiAction::TriggerPad(4)));
    if let Some(a) = action {
        apply_dj_stem_mixer_action(&mut state, &a);
    }
    assert!(state.pads[4].active);

    let trans_btn = layout.transition_btn_rect;
    let action = handle_pointer_event(
        viewport,
        Vec2::new(trans_btn.origin.x + 16.0, trans_btn.origin.y + 12.0),
        PointerPhase::Down,
    );
    assert_eq!(action, Some(DjStemMixerUiAction::TriggerAutoTransition));
    if let Some(a) = action {
        apply_dj_stem_mixer_action(&mut state, &a);
    }
    assert!(state.transition_active);
}

#[test]
fn offscreen_render_visual_acceptance() {
    let capture_dir = std::env::var_os("DJ_STEM_MIXER_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create dj stem mixer capture dir");
    }

    let cases = [
        (
            "dj_stem_mixer_dark_1280x800",
            DawThemeId::Dark,
            DjStemMixerState::live_performance_showcase(DawThemeId::Dark),
        ),
        (
            "dj_stem_mixer_light_1280x800",
            DawThemeId::Light,
            DjStemMixerState::live_performance_showcase(DawThemeId::Light),
        ),
        (
            "dj_stem_mixer_warm_analog_1280x800",
            DawThemeId::WarmAnalog,
            DjStemMixerState::live_performance_showcase(DawThemeId::WarmAnalog),
        ),
        (
            "dj_stem_mixer_high_contrast_1280x800",
            DawThemeId::HighContrast,
            DjStemMixerState::live_performance_showcase(DawThemeId::HighContrast),
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id, state) in cases {
        let app = DjStemMixerHarnessApp::new(state, 1280.0, 800.0);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, 1280, 800) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render dj stem mixer frame");

        let full_rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_DJ_STEM_MIXER_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_DJ_STEM_MIXER_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save dj stem mixer png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        let full_rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
    }
}
