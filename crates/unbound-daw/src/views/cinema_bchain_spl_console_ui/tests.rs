use std::fs;
use std::path::Path;

use crate::views::cinema_bchain_spl_console_ui::copy::UI_COPY_CATALOG;
use crate::views::cinema_bchain_spl_console_ui::render::{
    CINEMA_BCHAIN_COMBINED_DRAW2D_BUDGET, CINEMA_SPL_CONSOLE_DRAW2D_BUDGET,
    build_cinema_bchain_spl_console_commands,
};
use crate::views::cinema_bchain_spl_console_ui::state::{
    CinemaSplConsoleAction, MAX_TRIM_DB, MIN_TRIM_DB, reduce_cinema_spl_console_action,
    sample_714_fixture,
};
use crate::views::studio_theme::DawThemeId;

#[test]
fn all_four_themes_render_within_budget() {
    let state = sample_714_fixture();
    for theme_id in DawThemeId::ALL {
        let (cmds, stats) =
            build_cinema_bchain_spl_console_commands(&state, theme_id, 1280.0, 560.0);
        assert!(!cmds.is_empty());
        assert_eq!(stats.rendered_strips, 12);
        assert_eq!(stats.primitive_count, cmds.len());
        assert!(stats.within_budget);
        assert!(stats.primitive_count <= CINEMA_SPL_CONSOLE_DRAW2D_BUDGET);
        assert!(stats.primitive_count + 1150 <= CINEMA_BCHAIN_COMBINED_DRAW2D_BUDGET);
        assert!(CINEMA_BCHAIN_COMBINED_DRAW2D_BUDGET <= 2400);
    }
}

#[test]
fn noise_toggle_and_stop_transitions_are_deterministic() {
    let mut state = sample_714_fixture();
    assert_eq!(state.active_noise_channel, None);

    reduce_cinema_spl_console_action(&mut state, CinemaSplConsoleAction::ToggleChannelNoise(3));
    assert_eq!(state.active_noise_channel, Some(3));
    assert!(state.strips[3].noise_active);
    assert!(!state.strips[0].noise_active);

    reduce_cinema_spl_console_action(&mut state, CinemaSplConsoleAction::ToggleChannelNoise(5));
    assert_eq!(state.active_noise_channel, Some(5));
    assert!(!state.strips[3].noise_active);
    assert!(state.strips[5].noise_active);

    reduce_cinema_spl_console_action(&mut state, CinemaSplConsoleAction::ToggleChannelNoise(5));
    assert_eq!(state.active_noise_channel, None);
    assert!(!state.strips[5].noise_active);

    reduce_cinema_spl_console_action(&mut state, CinemaSplConsoleAction::ToggleChannelNoise(2));
    reduce_cinema_spl_console_action(&mut state, CinemaSplConsoleAction::StopAllNoise);
    assert_eq!(state.active_noise_channel, None);
    assert!(state.strips.iter().all(|strip| !strip.noise_active));
}

#[test]
fn trim_adjustment_clamps_and_updates_certification() {
    let mut state = sample_714_fixture();
    assert!(state.certified_pass);

    reduce_cinema_spl_console_action(
        &mut state,
        CinemaSplConsoleAction::AdjustChannelTrimDb {
            channel_index: 0,
            trim_db: 99.0,
        },
    );
    assert_eq!(state.strips[0].trim_db, MAX_TRIM_DB);
    assert!(!state.strips[0].compliant);
    assert!(!state.certified_pass);

    reduce_cinema_spl_console_action(
        &mut state,
        CinemaSplConsoleAction::AdjustChannelTrimDb {
            channel_index: 0,
            trim_db: -99.0,
        },
    );
    assert_eq!(state.strips[0].trim_db, MIN_TRIM_DB);

    reduce_cinema_spl_console_action(
        &mut state,
        CinemaSplConsoleAction::AdjustChannelTrimDb {
            channel_index: 0,
            trim_db: f32::NAN,
        },
    );
    assert_eq!(state.strips[0].trim_db, MIN_TRIM_DB);
}

#[test]
fn degenerate_viewports_are_safe() {
    let state = sample_714_fixture();
    for &(w, h) in &[
        (0.0, 0.0),
        (f32::NAN, 400.0),
        (800.0, f32::INFINITY),
        (-100.0, -50.0),
    ] {
        let (cmds, stats) =
            build_cinema_bchain_spl_console_commands(&state, DawThemeId::Dark, w, h);
        assert!(cmds.is_empty());
        assert_eq!(stats.primitive_count, 0);
        assert!(stats.within_budget);
    }
}

#[test]
fn ui_copy_catalog_is_non_empty_simplified_chinese() {
    assert_eq!(UI_COPY_CATALOG.len(), 13);
    for &(key, text) in UI_COPY_CATALOG {
        assert!(!key.is_empty());
        assert!(!text.is_empty());
        assert!(
            text.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
        assert!(!text.chars().any(|ch| ch.is_ascii_alphabetic()));
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("cinema_bchain_spl_console_ui");
    let forbidden_tokens = [
        ["un", "safe"].concat(),
        ["ex", "tern"].concat(),
        ["Hash", "Map"].concat(),
        ["Hash", "Set"].concat(),
        ["un", "wrap("].concat(),
        ["ex", "pect("].concat(),
        ["pan", "ic!("].concat(),
        ["to", "do!("].concat(),
        ["unimple", "mented!("].concat(),
        ["Draw2dColor::", "Rgba"].concat(),
        ["/", "/"].concat(),
        ["/", "*"].concat(),
        ["*", "/"].concat(),
    ];

    let files = ["mod.rs", "copy.rs", "state.rs", "render.rs", "tests.rs"];
    for file in files {
        let path = dir.join(file);
        let content = fs::read_to_string(&path).ok();
        assert!(content.is_some());
        if let Some(text) = content {
            for needle in &forbidden_tokens {
                assert!(!text.contains(needle.as_str()));
            }
        }
    }
}
