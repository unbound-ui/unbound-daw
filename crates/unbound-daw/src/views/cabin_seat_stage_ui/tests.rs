use std::fs;
use std::path::Path;

use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::cabin_seat_stage_ui::{
    CABIN_SEAT_STAGE_DRAW2D_BUDGET, CabinSeatStageThemeBridge, CabinSeatStageUiEvent,
    CabinSeatStageViewState, MAX_TRIM_DB, MIN_TRIM_DB, UI_COPY_CATALOG,
    apply_cabin_seat_stage_event, build_cabin_seat_stage_commands,
    render_cabin_seat_stage_primitives,
};
use crate::views::studio_theme::DawThemeId;

fn contains_cjk(text: &str) -> bool {
    text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
}

#[test]
fn all_four_themes_render_via_ssot_tokens_without_rgba() {
    let state = CabinSeatStageViewState::full_load_24ch_showcase();
    for theme_id in DawThemeId::ALL {
        let bridge = CabinSeatStageThemeBridge::for_theme(theme_id);
        assert_eq!(bridge.theme_id, theme_id);
        assert_eq!(bridge.transparent(), Draw2dColor::Token(Token::NONE));
        assert!(bridge.token_accent_luminance_hint() > 0);

        let (cmds, stats) = build_cabin_seat_stage_commands(&state, theme_id, 1280.0, 800.0);
        assert!(stats.within_budget);
        assert_eq!(stats.primitive_count, cmds.len());
        assert!(stats.primitive_count > 0);
        assert!(stats.primitive_count <= CABIN_SEAT_STAGE_DRAW2D_BUDGET);

        for cmd in &cmds {
            match cmd {
                Draw2dCommand::RoundedRect { fill, stroke, .. } => {
                    assert!(matches!(fill, Draw2dColor::Token(_)));
                    assert!(matches!(stroke, Draw2dColor::Token(_)));
                }
                Draw2dCommand::Circle { fill, stroke, .. } => {
                    assert!(matches!(fill, Draw2dColor::Token(_)));
                    assert!(matches!(stroke, Draw2dColor::Token(_)));
                }
                Draw2dCommand::Line { color, .. } => {
                    assert!(matches!(color, Draw2dColor::Token(_)));
                }
                Draw2dCommand::Text { color, .. } => {
                    assert!(matches!(color, Draw2dColor::Token(_)));
                }
                _ => {}
            }
        }
    }
}

#[test]
fn full_load_6_zones_24_speakers_stays_within_draw2d_budget() {
    let state = CabinSeatStageViewState::full_load_24ch_showcase();
    assert_eq!(state.zones.len(), 6);
    assert_eq!(state.speakers.len(), 24);

    let stats = render_cabin_seat_stage_primitives(&state, DawThemeId::Dark, 1440.0, 900.0);
    assert!(stats.within_budget);
    assert!(stats.primitive_count <= 1150);
    assert!(stats.primitive_count >= 60);
}

#[test]
fn ui_copy_catalog_is_non_empty_and_simplified_chinese() {
    let fields = [
        UI_COPY_CATALOG.panel_title,
        UI_COPY_CATALOG.focus_mode_label,
        UI_COPY_CATALOG.speaker_delay_label,
        UI_COPY_CATALOG.speaker_trim_label,
        UI_COPY_CATALOG.polarity_invert_label,
        UI_COPY_CATALOG.headrest_isolation_label,
        UI_COPY_CATALOG.auto_align_action,
    ];
    for value in fields {
        assert!(!value.trim().is_empty());
        assert!(contains_cjk(value));
    }
}

#[test]
fn interactive_event_state_machine_is_deterministic() {
    let mut state = CabinSeatStageViewState::full_load_24ch_showcase();

    assert!(apply_cabin_seat_stage_event(
        &mut state,
        CabinSeatStageUiEvent::SelectChannel(5)
    ));
    assert_eq!(state.selected_channel, Some(5));
    assert!(!apply_cabin_seat_stage_event(
        &mut state,
        CabinSeatStageUiEvent::SelectChannel(5)
    ));
    assert!(!apply_cabin_seat_stage_event(
        &mut state,
        CabinSeatStageUiEvent::SelectChannel(99)
    ));

    let before_polarity = state
        .speakers
        .iter()
        .find(|s| s.channel_index == 5)
        .map(|s| s.polarity_inverted);
    assert!(apply_cabin_seat_stage_event(
        &mut state,
        CabinSeatStageUiEvent::ToggleChannelPolarity(5)
    ));
    let after_polarity = state
        .speakers
        .iter()
        .find(|s| s.channel_index == 5)
        .map(|s| s.polarity_inverted);
    assert_ne!(before_polarity, after_polarity);

    assert!(apply_cabin_seat_stage_event(
        &mut state,
        CabinSeatStageUiEvent::AdjustChannelTrimDb {
            channel_index: 5,
            trim_db: 99.0,
        }
    ));
    let high_trim = state
        .speakers
        .iter()
        .find(|s| s.channel_index == 5)
        .map(|s| s.trim_db);
    assert_eq!(high_trim, Some(MAX_TRIM_DB));

    assert!(apply_cabin_seat_stage_event(
        &mut state,
        CabinSeatStageUiEvent::AdjustChannelTrimDb {
            channel_index: 5,
            trim_db: -99.0,
        }
    ));
    let low_trim = state
        .speakers
        .iter()
        .find(|s| s.channel_index == 5)
        .map(|s| s.trim_db);
    assert_eq!(low_trim, Some(MIN_TRIM_DB));

    if let Some(sp) = state.speakers.iter_mut().find(|s| s.channel_index == 5) {
        sp.auto_delay_ms = 25.0;
    }
    assert!(apply_cabin_seat_stage_event(
        &mut state,
        CabinSeatStageUiEvent::RequestAutoTimeAlignment
    ));
    let min_delay = state
        .speakers
        .iter()
        .map(|s| s.auto_delay_ms)
        .fold(f32::INFINITY, f32::min);
    assert!(min_delay >= 0.0);
    assert!(min_delay <= 1e-4);
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("cabin_seat_stage_ui");
    assert!(dir.is_dir());

    let line_comment = ["/", "/"].concat();
    let block_open = ["/", "*"].concat();
    let block_close = ["*", "/"].concat();
    let forbidden_tokens = [
        ["un", "safe"].concat(),
        ["ex", "tern"].concat(),
        ["Hash", "Map"].concat(),
        ["Hash", "Set"].concat(),
        ["un", "wrap", "("].concat(),
        ["ex", "pect", "("].concat(),
        ["pa", "nic", "!"].concat(),
        ["to", "do", "!"].concat(),
        ["unimple", "mented", "!"].concat(),
        ["Draw2dColor", "::", "Rgba"].concat(),
        line_comment,
        block_open,
        block_close,
    ];

    let entries = fs::read_dir(&dir);
    assert!(entries.is_ok());
    let mut rs_count = 0usize;
    if let Ok(iter) = entries {
        for entry in iter.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("rs") {
                continue;
            }
            rs_count += 1;
            let content = fs::read_to_string(&path);
            assert!(content.is_ok());
            if let Ok(text) = content {
                for needle in &forbidden_tokens {
                    assert!(
                        !text.contains(needle.as_str()),
                        "forbidden pattern found in {:?}",
                        path
                    );
                }
                for word in text.split(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
                    assert_ne!(word, ["g", "en"].concat(), "reserved word in {:?}", path);
                }
            }
        }
    }
    assert!(rs_count >= 5);
}
