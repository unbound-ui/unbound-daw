use std::fs;
use std::path::Path;

use crate::views::studio_theme::DawThemeId;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{COPY_EMPTY_TIMELINE, UI_COPY_CATALOG, copy_value};
use super::render::render_bioacoustic_soundscape_view;
use super::state::{
    BIOACOUSTIC_COMBINED_MAX_DRAW_COMMANDS, BIOACOUSTIC_SOUNDSCAPE_MAX_DRAW_COMMANDS,
    BioacousticSoundscapeAction, BioacousticSoundscapeViewState, SoundscapePanelMode,
    SoundscapeViewport, apply_soundscape_action,
};

fn sample_state(
    mode: SoundscapePanelMode,
    active_event_count: u32,
) -> BioacousticSoundscapeViewState {
    BioacousticSoundscapeViewState {
        mode,
        selected_site_id: Some("保护区-A03".to_string()),
        aci_value: 642.8,
        adi_shannon: 2.14,
        ndsi_value: 0.62,
        biophony_index: 28.4,
        spectral_entropy_norm: 0.74,
        biophony_dbfs: -24.5,
        anthrophony_dbfs: -52.0,
        active_event_count,
        dropped_event_count: 1,
    }
}

fn module_dir() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("bioacoustic_soundscape_ui")
}

#[test]
fn ui_copy_and_theme_matrix() {
    let required_keys = [
        "title",
        "subtitle",
        "metric_aci",
        "metric_adi",
        "metric_ndsi",
        "metric_bi",
        "metric_entropy",
        "band_biophony",
        "band_anthrophony",
        "status_pristine",
        "status_healthy",
        "status_moderate",
        "status_high",
        "empty_timeline",
    ];
    for key in required_keys {
        let value = copy_value(key);
        assert!(!value.is_empty());
        assert!(
            value
                .chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
    }
    assert_eq!(UI_COPY_CATALOG.len(), required_keys.len());

    let viewport = SoundscapeViewport::default();
    let w5_budget: usize = 950;
    assert_eq!(BIOACOUSTIC_SOUNDSCAPE_MAX_DRAW_COMMANDS, 1150);
    assert_eq!(BIOACOUSTIC_COMBINED_MAX_DRAW_COMMANDS, 2100);
    assert!(
        BIOACOUSTIC_SOUNDSCAPE_MAX_DRAW_COMMANDS + w5_budget
            <= BIOACOUSTIC_COMBINED_MAX_DRAW_COMMANDS
    );

    for mode in [
        SoundscapePanelMode::Overview,
        SoundscapePanelMode::Timeline,
        SoundscapePanelMode::BandBalance,
    ] {
        let state = sample_state(mode, 18);
        let mut baseline_count: Option<usize> = None;
        let mut first_fills = Vec::new();

        for theme in DawThemeId::ALL {
            let (cmds, stats) = render_bioacoustic_soundscape_view(&state, viewport, theme);
            assert!(!cmds.is_empty());
            assert!(stats.within_budget);
            assert_eq!(cmds.len(), stats.total_commands);
            assert!(stats.total_commands <= BIOACOUSTIC_SOUNDSCAPE_MAX_DRAW_COMMANDS);

            match baseline_count {
                None => baseline_count = Some(stats.total_commands),
                Some(expected) => assert_eq!(stats.total_commands, expected),
            }

            let fill = match cmds.first() {
                Some(Draw2dCommand::RoundedRect { fill, .. }) => Some(*fill),
                _ => None,
            };
            assert!(fill.is_some());
            first_fills.push(fill);
        }

        assert_ne!(first_fills[0], first_fills[1]);
        assert_ne!(first_fills[0], first_fills[2]);
        assert_ne!(first_fills[0], first_fills[3]);
    }
}

#[test]
fn empty_timeline_shows_zh_copy() {
    let state = sample_state(SoundscapePanelMode::Overview, 0);
    let (cmds, stats) =
        render_bioacoustic_soundscape_view(&state, SoundscapeViewport::default(), DawThemeId::Dark);
    assert!(stats.within_budget);
    assert_eq!(stats.markers_rendered, 0);
    let found = cmds
        .iter()
        .any(|cmd| format!("{cmd:?}").contains(COPY_EMPTY_TIMELINE));
    assert!(found);
}

#[test]
fn actions_update_state_deterministically() {
    let mut state = sample_state(SoundscapePanelMode::Overview, 9);
    let sites = ["保护区-A01", "保护区-A02", "保护区-A03"];

    apply_soundscape_action(
        &mut state,
        BioacousticSoundscapeAction::SwitchMode(SoundscapePanelMode::Timeline),
        &sites,
    );
    assert_eq!(state.mode, SoundscapePanelMode::Timeline);

    apply_soundscape_action(
        &mut state,
        BioacousticSoundscapeAction::SelectNextSite,
        &sites,
    );
    assert_eq!(state.selected_site_id.as_deref(), Some("保护区-A01"));

    apply_soundscape_action(
        &mut state,
        BioacousticSoundscapeAction::ResetDetector,
        &sites,
    );
    assert_eq!(state.active_event_count, 0);
    assert_eq!(state.dropped_event_count, 0);
}

#[test]
fn no_rgba_token_only() {
    let state = sample_state(SoundscapePanelMode::Overview, 12);
    let (cmds, _) =
        render_bioacoustic_soundscape_view(&state, SoundscapeViewport::default(), DawThemeId::Dark);
    let found_none = cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Circle { stroke, .. } => *stroke == Draw2dColor::Token(Token::NONE),
        Draw2dCommand::RoundedRect { stroke, .. } => *stroke == Draw2dColor::Token(Token::NONE),
        _ => false,
    });
    assert!(found_none);
}

#[test]
fn degenerate_viewport_returns_empty() {
    let state = sample_state(SoundscapePanelMode::Overview, 5);
    for vp in [
        SoundscapeViewport {
            width: 0.0,
            height: 760.0,
        },
        SoundscapeViewport {
            width: 1280.0,
            height: -5.0,
        },
        SoundscapeViewport {
            width: f32::NAN,
            height: 760.0,
        },
    ] {
        let (cmds, stats) = render_bioacoustic_soundscape_view(&state, vp, DawThemeId::Dark);
        assert!(cmds.is_empty());
        assert_eq!(stats.total_commands, 0);
        assert!(stats.within_budget);
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = module_dir();
    let files = ["mod.rs", "copy.rs", "state.rs", "render.rs", "tests.rs"];
    let c_sl = ["/", "/"].concat();
    let c_bs = ["/", "*"].concat();
    let c_be = ["*", "/"].concat();
    let kw_u = ["un", "safe"].concat();
    let kw_e = ["ex", "tern"].concat();
    let kw_hm = ["Hash", "Map"].concat();
    let kw_hs = ["Hash", "Set"].concat();
    let color_ctor = ["Draw2dColor::", "Rgba"].concat();
    let call_uw = [".un", "wrap("].concat();
    let call_ex = [".ex", "pect("].concat();
    let call_pn = ["pan", "ic!"].concat();
    let call_td = ["to", "do!"].concat();
    let call_ui = ["unimple", "mented!"].concat();
    let kw_g = ["g", "en"].concat();

    for name in files {
        let content = match fs::read_to_string(dir.join(name)) {
            Ok(text) => text,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        assert!(!content.contains(&c_sl));
        assert!(!content.contains(&c_bs));
        assert!(!content.contains(&c_be));
        assert!(!content.contains(&kw_u));
        assert!(!content.contains(&kw_e));
        assert!(!content.contains(&kw_hm));
        assert!(!content.contains(&kw_hs));
        assert!(!content.contains(&color_ctor));
        assert!(!content.contains(&call_uw));
        assert!(!content.contains(&call_ex));
        assert!(!content.contains(&call_pn));
        assert!(!content.contains(&call_td));
        assert!(!content.contains(&call_ui));
        let has_reserved_ident = content
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .any(|tok| tok == kw_g);
        assert!(!has_reserved_ident);
    }
}
