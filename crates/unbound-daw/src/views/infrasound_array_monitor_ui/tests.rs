use crate::views::studio_theme::DawThemeId;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::{
    ArrayMonitorPanelMode, ArrayMonitorViewport, INFRASOUND_ARRAY_MAX_DRAW_COMMANDS,
    InfrasoundArrayMonitorAction, InfrasoundArrayMonitorViewState, UI_COPY_CATALOG, apply_action,
    render_infrasound_array_monitor_view,
};

fn build_fixture_state(mode: ArrayMonitorPanelMode) -> InfrasoundArrayMonitorViewState {
    InfrasoundArrayMonitorViewState {
        mode,
        selected_station_id: Some(String::from("台站-01")),
        stalta_ratio: 5.4,
        coherence_score: 0.86,
        azimuth_deg: 218.5,
        slowness_s_per_km: 0.285,
        online_count: 10,
        total_count: 12,
        in_trigger: true,
        dropped_trigger_count: 1,
    }
}

fn assert_command_colors_token_only(cmds: &[Draw2dCommand]) {
    let rgba_ctor = ["Rg", "ba"].concat();
    for cmd in cmds {
        match cmd {
            Draw2dCommand::Rect { fill, stroke, .. }
            | Draw2dCommand::RoundedRect { fill, stroke, .. }
            | Draw2dCommand::Circle { fill, stroke, .. } => {
                assert!(matches!(fill, Draw2dColor::Token(_)));
                assert!(matches!(stroke, Draw2dColor::Token(_)));
            }
            Draw2dCommand::Line { color, .. } | Draw2dCommand::Text { color, .. } => {
                assert!(matches!(color, Draw2dColor::Token(_)));
            }
            Draw2dCommand::Polyline { color, .. } => {
                assert!(matches!(color, Draw2dColor::Token(_)));
            }
            other => {
                assert!(!format!("{other:?}").contains(&rgba_ctor));
            }
        }
    }
}

#[test]
fn ui_copy_and_theme_matrix() {
    assert_eq!(UI_COPY_CATALOG.len(), 15);
    for (k, v) in UI_COPY_CATALOG {
        assert!(!k.is_empty());
        assert!(!v.is_empty());
        assert!(v.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
        assert!(!v.chars().any(|c| c.is_ascii_alphabetic()));
    }

    let viewport = ArrayMonitorViewport {
        width: 1280.0,
        height: 760.0,
    };
    let modes = [
        ArrayMonitorPanelMode::PolarRadar,
        ArrayMonitorPanelMode::WaveformEnergy,
        ArrayMonitorPanelMode::ElementHealth,
    ];
    for mode in modes {
        let state = build_fixture_state(mode);
        let mut counts = Vec::new();
        for theme in DawThemeId::ALL {
            let (cmds, stats) = render_infrasound_array_monitor_view(&state, viewport, theme);
            assert!(!cmds.is_empty());
            assert_eq!(cmds.len(), stats.total_commands);
            assert!(stats.within_budget);
            assert!(stats.total_commands <= INFRASOUND_ARRAY_MAX_DRAW_COMMANDS);
            assert_command_colors_token_only(&cmds);
            counts.push(stats.total_commands);
        }
        assert_eq!(counts[0], counts[1]);
        assert_eq!(counts[0], counts[2]);
        assert_eq!(counts[0], counts[3]);
    }
}

#[test]
fn empty_station_shows_zh_copy() {
    let mut state = build_fixture_state(ArrayMonitorPanelMode::PolarRadar);
    state.selected_station_id = None;
    state.in_trigger = false;
    let viewport = ArrayMonitorViewport {
        width: 1280.0,
        height: 760.0,
    };
    let (cmds, stats) = render_infrasound_array_monitor_view(&state, viewport, DawThemeId::Dark);
    assert!(stats.within_budget);
    let has_empty = cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text == "当前未选定监测台站",
        _ => false,
    });
    assert!(has_empty);
}

#[test]
fn actions_update_state_deterministically() {
    let stations = vec![
        String::from("台站-01"),
        String::from("台站-02"),
        String::from("台站-03"),
    ];
    let mut state = build_fixture_state(ArrayMonitorPanelMode::PolarRadar);

    apply_action(
        &mut state,
        InfrasoundArrayMonitorAction::SwitchMode(ArrayMonitorPanelMode::WaveformEnergy),
        &stations,
    );
    assert_eq!(state.mode, ArrayMonitorPanelMode::WaveformEnergy);

    apply_action(
        &mut state,
        InfrasoundArrayMonitorAction::SelectNextStation,
        &stations,
    );
    assert_eq!(state.selected_station_id.as_deref(), Some("台站-02"));

    apply_action(
        &mut state,
        InfrasoundArrayMonitorAction::ResetDetector,
        &stations,
    );
    assert!(!state.in_trigger);
    assert_eq!(state.dropped_trigger_count, 0);
}

#[test]
fn zero_viewport_returns_empty() {
    let state = build_fixture_state(ArrayMonitorPanelMode::PolarRadar);
    let (cmds, stats) = render_infrasound_array_monitor_view(
        &state,
        ArrayMonitorViewport {
            width: 0.0,
            height: 760.0,
        },
        DawThemeId::Dark,
    );
    assert!(cmds.is_empty());
    assert_eq!(stats.total_commands, 0);
    assert!(stats.within_budget);
}

#[test]
fn draw2d_budget_counts_printed() {
    let viewport = ArrayMonitorViewport {
        width: 1280.0,
        height: 760.0,
    };
    for mode in [
        ArrayMonitorPanelMode::PolarRadar,
        ArrayMonitorPanelMode::WaveformEnergy,
        ArrayMonitorPanelMode::ElementHealth,
    ] {
        let state = build_fixture_state(mode);
        let (_, stats) = render_infrasound_array_monitor_view(&state, viewport, DawThemeId::Dark);
        println!("MODE={mode:?} COMMANDS={}", stats.total_commands);
        assert!(stats.within_budget);
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("infrasound_array_monitor_ui");
    let slash_slash = ["/", "/"].concat();
    let slash_star = ["/", "*"].concat();
    let star_slash = ["*", "/"].concat();
    let rgba_ctor = ["Draw2dColor", "::", "Rgba"].concat();
    let kw_u = ["un", "safe"].concat();
    let kw_e = ["ex", "tern"].concat();
    let kw_hm = ["Hash", "Map"].concat();
    let kw_hs = ["Hash", "Set"].concat();
    let call_uw = ["un", "wrap("].concat();
    let call_ex = ["ex", "pect("].concat();
    let call_pn = ["pan", "ic!("].concat();
    let call_td = ["to", "do!("].concat();
    let call_ui = ["unimple", "mented!("].concat();
    let kw_g = ["g", "en"].concat();

    let all_files = ["mod.rs", "copy.rs", "state.rs", "render.rs", "tests.rs"];
    for name in all_files {
        let path = dir.join(name);
        let content = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        assert!(!content.contains(&slash_slash));
        assert!(!content.contains(&slash_star));
        assert!(!content.contains(&star_slash));
        assert!(!content.contains(&rgba_ctor));
        assert!(!content.contains(&kw_u));
        assert!(!content.contains(&kw_e));
        assert!(!content.contains(&kw_hm));
        assert!(!content.contains(&kw_hs));
        assert!(!content.contains(&call_uw));
        assert!(!content.contains(&call_ex));
        assert!(!content.contains(&call_pn));
        assert!(!content.contains(&call_td));
        assert!(!content.contains(&call_ui));
        let has_g_ident = content
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .any(|tok| tok == kw_g);
        assert!(!has_g_ident);
    }
}
