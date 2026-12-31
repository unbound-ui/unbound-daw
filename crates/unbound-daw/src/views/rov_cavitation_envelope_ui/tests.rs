use crate::views::studio_theme::DawThemeId;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::{
    ISO17208_THIRD_OCTAVE_BANDS, MAX_DEMON_BINS, MAX_THRUSTER_CHANNELS,
    RovCavitationEnvelopeViewState, RovCavitationTelemetryFrame, RovCavitationViewport,
    UI_COPY_CATALOG, W4_MAX_DRAW2D_OPS, build_rov_cavitation_envelope_commands,
    render_rov_cavitation_envelope_ui,
};

fn assert_command_colors_token_only(cmds: &[Draw2dCommand]) {
    for cmd in cmds {
        match cmd {
            Draw2dCommand::Rect { fill, stroke, .. }
            | Draw2dCommand::RoundedRect { fill, stroke, .. }
            | Draw2dCommand::Circle { fill, stroke, .. } => {
                assert!(matches!(fill, Draw2dColor::Token(_)));
                assert!(matches!(stroke, Draw2dColor::Token(_)));
            }
            Draw2dCommand::Line { color, .. }
            | Draw2dCommand::Polyline { color, .. }
            | Draw2dCommand::Text { color, .. } => {
                assert!(matches!(color, Draw2dColor::Token(_)));
            }
            _ => {}
        }
    }
}

#[test]
fn four_themes_render_parity() {
    let frame = RovCavitationTelemetryFrame::full_load_fixture(true);
    let viewport = RovCavitationViewport::standard();
    let mut counts = Vec::with_capacity(4);
    for (idx, theme) in DawThemeId::ALL.iter().enumerate() {
        let state = RovCavitationEnvelopeViewState {
            selected_thruster_id: 1,
            selected_theme_index: idx as u8,
            show_lloyd_correction: true,
            show_inception_threshold: true,
        };
        let (cmds, stats) =
            build_rov_cavitation_envelope_commands(&state, &frame, viewport, *theme);
        assert!(!cmds.is_empty());
        assert_eq!(cmds.len(), stats.total_commands);
        assert_eq!(stats.thrusters_rendered, MAX_THRUSTER_CHANNELS);
        assert_eq!(stats.demon_bins_rendered, MAX_DEMON_BINS);
        assert_eq!(stats.iso_bands_rendered, ISO17208_THIRD_OCTAVE_BANDS);
        assert!(stats.within_budget);
        assert!(stats.total_commands <= W4_MAX_DRAW2D_OPS);
        assert_command_colors_token_only(&cmds);

        let api_res = render_rov_cavitation_envelope_ui(&state, W4_MAX_DRAW2D_OPS);
        assert_eq!(api_res, Ok(stats.total_commands));
        counts.push(stats.total_commands);
    }
    assert_eq!(counts[0], counts[1]);
    assert_eq!(counts[0], counts[2]);
    assert_eq!(counts[0], counts[3]);
}

#[test]
fn max_draw2d_budget_guard() {
    let mut oversize_frame = RovCavitationTelemetryFrame::full_load_fixture(true);
    oversize_frame.demon_bins = vec![0.75; 256];
    let extra_thrusters = oversize_frame.thrusters.clone();
    oversize_frame.thrusters.extend(extra_thrusters);

    let state = RovCavitationEnvelopeViewState {
        selected_thruster_id: 1,
        selected_theme_index: 0,
        show_lloyd_correction: true,
        show_inception_threshold: true,
    };
    let (cmds, stats) = build_rov_cavitation_envelope_commands(
        &state,
        &oversize_frame,
        RovCavitationViewport::standard(),
        DawThemeId::Dark,
    );
    assert_eq!(cmds.len(), stats.total_commands);
    assert_eq!(stats.thrusters_rendered, MAX_THRUSTER_CHANNELS);
    assert_eq!(stats.demon_bins_rendered, MAX_DEMON_BINS);
    assert_eq!(stats.iso_bands_rendered, ISO17208_THIRD_OCTAVE_BANDS);
    assert!(stats.within_budget);
    assert!(stats.total_commands <= W4_MAX_DRAW2D_OPS);

    let (mut n_rect, mut n_rrect, mut n_circle, mut n_line, mut n_poly, mut n_text, mut n_other) = (
        0_usize, 0_usize, 0_usize, 0_usize, 0_usize, 0_usize, 0_usize,
    );
    for cmd in &cmds {
        match cmd {
            Draw2dCommand::Rect { .. } => n_rect += 1,
            Draw2dCommand::RoundedRect { .. } => n_rrect += 1,
            Draw2dCommand::Circle { .. } => n_circle += 1,
            Draw2dCommand::Line { .. } => n_line += 1,
            Draw2dCommand::Polyline { .. } => n_poly += 1,
            Draw2dCommand::Text { .. } => n_text += 1,
            _ => n_other += 1,
        }
    }
    println!(
        "FULL_LOAD_STATS total={} budget={} rect={} rounded_rect={} circle={} line={} polyline={} text={} other={}",
        stats.total_commands,
        W4_MAX_DRAW2D_OPS,
        n_rect,
        n_rrect,
        n_circle,
        n_line,
        n_poly,
        n_text,
        n_other
    );

    let tight_err = render_rov_cavitation_envelope_ui(&state, 16);
    assert!(tight_err.is_err());
    if let Err(msg) = tight_err {
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}

#[test]
fn empty_and_super_cavitation_alert_states() {
    let empty_state = RovCavitationEnvelopeViewState {
        selected_thruster_id: 0,
        selected_theme_index: 0,
        show_lloyd_correction: false,
        show_inception_threshold: false,
    };
    let empty_frame = RovCavitationTelemetryFrame::empty("深海一号作业潜器");
    let (empty_cmds, empty_stats) = build_rov_cavitation_envelope_commands(
        &empty_state,
        &empty_frame,
        RovCavitationViewport::standard(),
        DawThemeId::Dark,
    );
    assert_eq!(empty_stats.thrusters_rendered, 0);
    assert_eq!(empty_stats.demon_bins_rendered, 0);
    assert_eq!(empty_stats.iso_bands_rendered, 0);
    assert!(empty_stats.within_budget);
    let has_empty_copy = empty_cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text == "等待水听器实时遥测数据",
        _ => false,
    });
    assert!(has_empty_copy);
    assert!(render_rov_cavitation_envelope_ui(&empty_state, W4_MAX_DRAW2D_OPS).is_ok());

    let alert_state = RovCavitationEnvelopeViewState {
        selected_thruster_id: 1,
        selected_theme_index: 3,
        show_lloyd_correction: true,
        show_inception_threshold: true,
    };
    let alert_frame = RovCavitationTelemetryFrame::full_load_fixture(true);
    let (alert_cmds, alert_stats) = build_rov_cavitation_envelope_commands(
        &alert_state,
        &alert_frame,
        RovCavitationViewport::standard(),
        DawThemeId::HighContrast,
    );
    assert!(alert_stats.within_budget);
    let has_super_alert = alert_cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text.contains("超空化告警"),
        _ => false,
    });
    assert!(has_super_alert);
}

#[test]
fn toggles_invalid_theme_and_degenerate_viewport() {
    let frame = RovCavitationTelemetryFrame::full_load_fixture(false);
    let on_state = RovCavitationEnvelopeViewState {
        selected_thruster_id: 2,
        selected_theme_index: 1,
        show_lloyd_correction: true,
        show_inception_threshold: true,
    };
    let off_state = RovCavitationEnvelopeViewState {
        selected_thruster_id: 2,
        selected_theme_index: 1,
        show_lloyd_correction: false,
        show_inception_threshold: false,
    };
    let (_on_cmds, on_stats) = build_rov_cavitation_envelope_commands(
        &on_state,
        &frame,
        RovCavitationViewport::standard(),
        DawThemeId::Light,
    );
    let (_off_cmds, off_stats) = build_rov_cavitation_envelope_commands(
        &off_state,
        &frame,
        RovCavitationViewport::standard(),
        DawThemeId::Light,
    );
    assert!(on_stats.total_commands > off_stats.total_commands);

    let (deg_cmds, deg_stats) = build_rov_cavitation_envelope_commands(
        &on_state,
        &frame,
        RovCavitationViewport {
            width: 0.0,
            height: 0.0,
        },
        DawThemeId::Dark,
    );
    assert!(deg_cmds.is_empty());
    assert_eq!(deg_stats.total_commands, 0);
    assert!(deg_stats.within_budget);

    let invalid_theme = RovCavitationEnvelopeViewState {
        selected_thruster_id: 1,
        selected_theme_index: 9,
        show_lloyd_correction: true,
        show_inception_threshold: true,
    };
    assert!(render_rov_cavitation_envelope_ui(&invalid_theme, W4_MAX_DRAW2D_OPS).is_err());
}

#[test]
fn ui_copy_catalog_zh_guard() {
    let expected_keys = [
        "title",
        "subtitle",
        "panel_sigma",
        "panel_envelope",
        "panel_iso17208",
        "stage_silent",
        "stage_incipient",
        "stage_developed",
        "stage_super",
        "metric_bpf",
        "metric_sr",
        "metric_depth",
        "metric_sl",
        "metric_lloyd",
        "empty_state",
    ];
    let allowed_abbr = ["ISO", "DEMON", "BPF", "SR", "VIV", "ROV", "AUV"];

    assert_eq!(UI_COPY_CATALOG.len(), expected_keys.len());
    for expected in expected_keys {
        let found = UI_COPY_CATALOG.iter().find(|(k, _)| *k == expected);
        assert!(found.is_some());
    }
    for (k, v) in UI_COPY_CATALOG {
        assert!(!k.is_empty());
        assert!(!v.is_empty());
        assert!(v.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
        for word in v.split(|c: char| !c.is_ascii_alphabetic()) {
            if !word.is_empty() {
                assert!(allowed_abbr.contains(&word));
            }
        }
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("rov_cavitation_envelope_ui");
    let slash_slash = ["/", "/"].concat();
    let slash_star = ["/", "*"].concat();
    let star_slash = ["*", "/"].concat();
    let rgba_ctor = ["Draw2dColor", "::", "Rgba"].concat();
    let kw_u = ["un", "safe"].concat();
    let kw_e = ["ex", "tern"].concat();
    let kw_tr = ["trans", "mute"].concat();
    let kw_hm = ["Hash", "Map"].concat();
    let kw_hs = ["Hash", "Set"].concat();
    let call_uw = ["un", "wrap("].concat();
    let call_ex = ["ex", "pect("].concat();
    let call_pn = ["pan", "ic!("].concat();
    let call_td = ["to", "do!("].concat();
    let call_ui = ["unimple", "mented!("].concat();
    let call_ur = ["unreach", "able!("].concat();
    let kw_g = ["g", "en"].concat();

    let all_files = ["mod.rs", "copy.rs", "state.rs", "render.rs", "tests.rs"];
    for name in all_files {
        let path = dir.join(name);
        let content_res = std::fs::read_to_string(&path);
        assert!(content_res.is_ok());
        if let Ok(content) = content_res {
            assert!(!content.contains(&slash_slash));
            assert!(!content.contains(&slash_star));
            assert!(!content.contains(&star_slash));
            assert!(!content.contains(&rgba_ctor));
            assert!(!content.contains(&kw_u));
            assert!(!content.contains(&kw_e));
            assert!(!content.contains(&kw_tr));
            assert!(!content.contains(&kw_hm));
            assert!(!content.contains(&kw_hs));
            assert!(!content.contains(&call_uw));
            assert!(!content.contains(&call_ex));
            assert!(!content.contains(&call_pn));
            assert!(!content.contains(&call_td));
            assert!(!content.contains(&call_ui));
            assert!(!content.contains(&call_ur));
            let has_g_ident = content
                .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .any(|tok| tok == kw_g);
            assert!(!has_g_ident);
        }
    }
}
