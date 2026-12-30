use std::fs;
use std::path::PathBuf;

use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};

use crate::views::dj_turntable_deck_ui::DjTurntableDeckHarnessApp;
use crate::views::dj_turntable_deck_ui::copy::{
    UI_COPY_CATALOG, format_bar_number_zh, format_bpm_readout, format_deck_title_zh,
    format_hot_cue_badge, format_loop_beats_zh, format_master_deck_label_zh,
    format_phase_offset_zh, format_pitch_percent, format_time_mmss_tenths,
};
use crate::views::dj_turntable_deck_ui::render::{
    KEY_DJ_TURNTABLE_DECK_CANVAS, KEY_DJ_TURNTABLE_DECK_ROOT, build_dj_turntable_deck_commands,
    build_dj_turntable_deck_commands_with_stats, handle_pointer_event,
};
use crate::views::dj_turntable_deck_ui::state::{
    DJ_TURNTABLE_DECK_MAX_PRIMITIVES, DeckId, DeckViewMode, DjTurntableDeckLayout,
    DjTurntableDeckState, DjTurntableUiAction, PointerPhase, apply_turntable_action,
};
use crate::views::dj_turntable_deck_ui::theme::DjTurntableStyle;
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;

fn source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/dj_turntable_deck_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read dj_turntable_deck_ui dir");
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
        "Wave-1",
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

    assert_eq!(format_bpm_readout(128_000), "128.00 BPM");
    assert_eq!(format_master_deck_label_zh('A'), "主盘 A");
    assert_eq!(format_deck_title_zh('B'), "唱盘 B");
    assert_eq!(format_pitch_percent(1.6), "+1.60%");
    assert_eq!(format_pitch_percent(-0.8), "-0.80%");
    assert_eq!(format_phase_offset_zh(0.0), "0.00 拍");
    assert_eq!(format_phase_offset_zh(0.12), "+0.12 拍");
    assert_eq!(format_time_mmss_tenths(134.6, true), "-02:14.6");
    assert_eq!(format_loop_beats_zh(4.0, true), "循环 4 拍");
    assert_eq!(format_hot_cue_badge(0), "Cue 1");
    assert_eq!(format_bar_number_zh(17), "第17小节");
}

#[test]
fn all_four_themes_wcag_contrast_audit() {
    for theme_id in DawThemeId::ALL {
        let style = DjTurntableStyle::from_theme(theme_id);
        let min_body = theme_id.min_body_contrast_ratio();
        let text_on_panel = contrast_ratio(style.text_primary, style.panel_bg);
        let text_on_card = contrast_ratio(style.text_primary, style.card_bg);
        let text_on_canvas = contrast_ratio(style.text_primary, style.canvas_bg);
        let lcd_contrast = contrast_ratio(style.lcd_digits, style.lcd_bg);
        let accent_on_canvas = contrast_ratio(style.accent_primary, style.canvas_bg);
        let lock_on_card = contrast_ratio(style.phase_lock, style.card_bg);
        let warn_on_card = contrast_ratio(style.phase_warn, style.card_bg);
        let alert_on_card = contrast_ratio(style.phase_alert, style.card_bg);
        let wave_mid_on_canvas = contrast_ratio(style.waveform_mid, style.canvas_bg);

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
            lcd_contrast >= 4.5,
            "lcd_contrast failed for {theme_id:?}: {lcd_contrast}"
        );
        assert!(
            accent_on_canvas >= 3.0,
            "accent_on_canvas failed for {theme_id:?}: {accent_on_canvas}"
        );
        assert!(
            lock_on_card >= 3.0,
            "lock_on_card failed for {theme_id:?}: {lock_on_card}"
        );
        assert!(
            warn_on_card >= 3.0,
            "warn_on_card failed for {theme_id:?}: {warn_on_card}"
        );
        assert!(
            alert_on_card >= 3.0,
            "alert_on_card failed for {theme_id:?}: {alert_on_card}"
        );
        assert!(
            wave_mid_on_canvas >= 3.0,
            "wave_mid_on_canvas failed for {theme_id:?}: {wave_mid_on_canvas}"
        );
    }
}

#[test]
fn full_load_primitive_budget_four_themes_two_modes_two_resolutions() {
    let viewports = [Vec2::new(1280.0, 800.0), Vec2::new(1024.0, 720.0)];
    let modes = [DeckViewMode::TwoDeck, DeckViewMode::FourDeck];

    for theme_id in DawThemeId::ALL {
        for mode in modes {
            let states = [
                DjTurntableDeckState::performance_showcase(theme_id, mode),
                DjTurntableDeckState::full_load_stress_showcase(theme_id, mode),
            ];
            for state in &states {
                for viewport in viewports {
                    let layout = DjTurntableDeckLayout::compute(viewport, mode);
                    let visible = mode.visible_deck_count();
                    for idx in 0..visible {
                        let card = &layout.deck_cards[idx];
                        assert!(
                            card.card_rect.origin.y
                                > layout.header_rect.origin.y + layout.header_rect.size.y,
                            "deck card must sit below master header"
                        );
                        assert!(
                            card.card_rect.origin.y + card.card_rect.size.y
                                < layout.footer_rect.origin.y,
                            "deck card must sit above footer"
                        );
                        assert!(
                            card.platter_hit_rect.origin.x + card.platter_hit_rect.size.x
                                < card.waveform_rect.origin.x,
                            "platter must not overlap waveform"
                        );
                    }

                    let (cmds, stats) =
                        build_dj_turntable_deck_commands_with_stats(state, viewport, theme_id);
                    let direct_cmds = build_dj_turntable_deck_commands(state, viewport, theme_id);
                    assert_eq!(cmds.len(), direct_cmds.len());
                    assert_eq!(cmds.len(), stats.total_primitives);
                    assert!(
                        stats.total_primitives <= DJ_TURNTABLE_DECK_MAX_PRIMITIVES,
                        "total primitives exceeded 1300 for {theme_id:?}/{mode:?}: {}",
                        stats.total_primitives
                    );
                    assert!(stats.total_primitives >= 250);
                }
            }
        }
    }
}

#[test]
fn interactive_pointer_hit_testing_and_state_transitions() {
    let viewport = Vec2::new(1280.0, 800.0);
    let mut state =
        DjTurntableDeckState::performance_showcase(DawThemeId::Dark, DeckViewMode::TwoDeck);
    let layout_two = DjTurntableDeckLayout::compute(viewport, DeckViewMode::TwoDeck);

    let mode_four_pt = Vec2::new(
        layout_two.mode_four_rect.origin.x + 12.0,
        layout_two.mode_four_rect.origin.y + 10.0,
    );
    let action = handle_pointer_event(viewport, state.view_mode, mode_four_pt, PointerPhase::Down);
    assert_eq!(
        action,
        Some(DjTurntableUiAction::SetViewMode(DeckViewMode::FourDeck))
    );
    if let Some(a) = action {
        apply_turntable_action(&mut state, &a);
    }
    assert_eq!(state.view_mode, DeckViewMode::FourDeck);

    let layout_four = DjTurntableDeckLayout::compute(viewport, DeckViewMode::FourDeck);
    let deck_b_master_pt = Vec2::new(
        layout_four.deck_cards[1].master_badge_rect.origin.x + 8.0,
        layout_four.deck_cards[1].master_badge_rect.origin.y + 8.0,
    );
    let action = handle_pointer_event(
        viewport,
        state.view_mode,
        deck_b_master_pt,
        PointerPhase::Down,
    );
    assert_eq!(action, Some(DjTurntableUiAction::SetMasterDeck(DeckId::B)));
    if let Some(a) = action {
        apply_turntable_action(&mut state, &a);
    }
    assert_eq!(state.master_deck, DeckId::B);
    assert!(state.decks[1].is_master);
    assert!(!state.decks[0].is_master);

    let slip_pt = Vec2::new(
        layout_four.deck_cards[0].slip_rect.origin.x + 8.0,
        layout_four.deck_cards[0].slip_rect.origin.y + 8.0,
    );
    let action = handle_pointer_event(viewport, state.view_mode, slip_pt, PointerPhase::Down);
    assert_eq!(action, Some(DjTurntableUiAction::ToggleSlipMode(DeckId::A)));
    if let Some(a) = action {
        apply_turntable_action(&mut state, &a);
    }
    assert!(state.decks[0].slip_mode_enabled);

    let key_lock_pt = Vec2::new(
        layout_four.deck_cards[0].key_lock_rect.origin.x + 8.0,
        layout_four.deck_cards[0].key_lock_rect.origin.y + 8.0,
    );
    let action = handle_pointer_event(viewport, state.view_mode, key_lock_pt, PointerPhase::Down);
    assert_eq!(action, Some(DjTurntableUiAction::ToggleKeyLock(DeckId::A)));
    if let Some(a) = action {
        apply_turntable_action(&mut state, &a);
    }
    assert!(!state.decks[0].key_lock_enabled);

    let cue_pt = Vec2::new(
        layout_four.deck_cards[0].hot_cue_rects[3].origin.x + 8.0,
        layout_four.deck_cards[0].hot_cue_rects[3].origin.y + 8.0,
    );
    let action = handle_pointer_event(viewport, state.view_mode, cue_pt, PointerPhase::Down);
    assert_eq!(
        action,
        Some(DjTurntableUiAction::TriggerHotCue {
            deck: DeckId::A,
            cue_index: 3,
        })
    );
    if let Some(a) = action {
        apply_turntable_action(&mut state, &a);
    }
    assert_eq!(state.decks[0].active_hot_cue, Some(3));

    let prev_angle = state.decks[0].platter_angle_rad;
    apply_turntable_action(
        &mut state,
        &DjTurntableUiAction::AdvanceAnimation { dt_sec: 0.25 },
    );
    assert!((state.decks[0].platter_angle_rad - prev_angle).abs() > 0.1);
}

#[test]
fn offscreen_render_visual_acceptance() {
    let capture_dir = std::env::var_os("DJ_TURNTABLE_DECK_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create dj turntable capture dir");
    }

    let cases = [
        (
            "dj_turntable_deck_dark_1280x800",
            DawThemeId::Dark,
            DjTurntableDeckState::performance_showcase(DawThemeId::Dark, DeckViewMode::FourDeck),
        ),
        (
            "dj_turntable_deck_light_1280x800",
            DawThemeId::Light,
            DjTurntableDeckState::performance_showcase(DawThemeId::Light, DeckViewMode::FourDeck),
        ),
        (
            "dj_turntable_deck_warm_analog_1280x800",
            DawThemeId::WarmAnalog,
            DjTurntableDeckState::performance_showcase(
                DawThemeId::WarmAnalog,
                DeckViewMode::TwoDeck,
            ),
        ),
        (
            "dj_turntable_deck_high_contrast_1280x800",
            DawThemeId::HighContrast,
            DjTurntableDeckState::performance_showcase(
                DawThemeId::HighContrast,
                DeckViewMode::FourDeck,
            ),
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id, state) in cases {
        let app = DjTurntableDeckHarnessApp::new(state, 1280.0, 800.0);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, 1280, 800) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render dj turntable deck frame");

        let full_rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_DJ_TURNTABLE_DECK_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_DJ_TURNTABLE_DECK_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save dj turntable deck png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        let full_rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
    }
}
