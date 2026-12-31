use crate::views::studio_theme::DawThemeId;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::{
    CETACEAN_PAM_VIEW_MAX_DRAW_COMMANDS, CetaceanPamDetectorViewState, PamDetectorViewport,
    PamTargetBlipVm, UI_COPY_CATALOG, render_cetacean_pam_detector_view,
};

fn build_fixture_state(
    rows: usize,
    cols: usize,
    blip_count: usize,
    exclusion_alert_active: bool,
) -> CetaceanPamDetectorViewState {
    let mut normalized_cells = Vec::with_capacity(rows * cols);
    for r in 0..rows {
        let time_norm = r as f32 / (rows.max(1) as f32);
        for c in 0..cols {
            let freq_norm = c as f32 / (cols.max(1) as f32);
            let ambient = 0.14 + 0.12 * (1.0 - freq_norm);
            let moan_band = if freq_norm < 0.28 {
                0.38 * ((time_norm * std::f32::consts::PI * 3.0).sin().abs())
            } else {
                0.0
            };
            let click_train = if freq_norm > 0.62 && (r % 5 == 1 || r % 7 == 3) {
                0.62 * (1.0 - (freq_norm - 0.78).abs() * 2.2).max(0.0)
            } else {
                0.0
            };
            normalized_cells.push((ambient + moan_band + click_train).clamp(0.0, 1.0));
        }
    }

    let mut target_blips = Vec::with_capacity(blip_count);
    for idx in 0..blip_count {
        let bearing_deg = (idx as f32 * 43.0 + 18.0) % 360.0;
        let inside_exclusion = exclusion_alert_active && idx % 4 == 0;
        let normalized_range = if inside_exclusion {
            0.22 + (idx % 3) as f32 * 0.06
        } else {
            0.52 + (idx % 5) as f32 * 0.09
        };
        target_blips.push(PamTargetBlipVm {
            bearing_deg,
            normalized_range,
            inside_exclusion,
        });
    }

    CetaceanPamDetectorViewState {
        survey_site_zh: String::from("南海北部风电单桩一号测站"),
        click_count: 148,
        estimated_ici_ms: 42.5,
        moan_energy_ratio: 3.84,
        exclusion_alert_active,
        time_rows: rows,
        freq_cols: cols,
        normalized_cells,
        target_blips,
    }
}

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
    let state = build_fixture_state(32, 32, 12, true);
    let viewport = PamDetectorViewport {
        width: 1280.0,
        height: 760.0,
    };
    let mut counts = Vec::new();
    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_cetacean_pam_detector_view(&state, viewport, theme);
        assert!(!cmds.is_empty());
        assert_eq!(cmds.len(), stats.total_commands);
        assert_eq!(stats.cells_rendered, 1024);
        assert!(stats.within_budget);
        assert!(stats.total_commands <= CETACEAN_PAM_VIEW_MAX_DRAW_COMMANDS);
        counts.push(stats.total_commands);
    }
    assert_eq!(counts[0], counts[1]);
    assert_eq!(counts[0], counts[2]);
    assert_eq!(counts[0], counts[3]);
}

#[test]
fn max_pam_budget_cap() {
    let state = build_fixture_state(32, 32, 24, true);
    let viewport = PamDetectorViewport {
        width: 1280.0,
        height: 760.0,
    };
    let (cmds, stats) = render_cetacean_pam_detector_view(&state, viewport, DawThemeId::Dark);
    assert!(!cmds.is_empty());
    assert_eq!(cmds.len(), stats.total_commands);
    assert_eq!(stats.cells_rendered, 1024);
    assert!(stats.within_budget);
    assert!(stats.total_commands <= CETACEAN_PAM_VIEW_MAX_DRAW_COMMANDS);
    assert_eq!(CETACEAN_PAM_VIEW_MAX_DRAW_COMMANDS, 1150);

    let oversize_state = build_fixture_state(48, 48, 40, true);
    let (over_cmds, over_stats) =
        render_cetacean_pam_detector_view(&oversize_state, viewport, DawThemeId::Dark);
    assert_eq!(over_cmds.len(), over_stats.total_commands);
    assert!(over_stats.within_budget);
    assert!(over_stats.total_commands <= CETACEAN_PAM_VIEW_MAX_DRAW_COMMANDS);
}

#[test]
fn empty_waterfall_zh_copy() {
    let state = build_fixture_state(0, 0, 0, false);
    let viewport = PamDetectorViewport {
        width: 1280.0,
        height: 760.0,
    };
    let (cmds, stats) = render_cetacean_pam_detector_view(&state, viewport, DawThemeId::Dark);
    assert_eq!(stats.cells_rendered, 0);
    assert!(stats.within_budget);
    let has_empty_copy = cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text == "当前暂无鲸豚被动声学监测数据",
        _ => false,
    });
    assert!(has_empty_copy);
}

#[test]
fn no_rgba_token_only() {
    let state = build_fixture_state(32, 32, 12, true);
    let viewport = PamDetectorViewport {
        width: 1280.0,
        height: 760.0,
    };
    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_cetacean_pam_detector_view(&state, viewport, theme);
        assert!(stats.within_budget);
        assert_command_colors_token_only(&cmds);
    }
}

#[test]
fn ui_copy_pure_zh_guard() {
    for (k, v) in UI_COPY_CATALOG {
        assert!(!k.is_empty());
        assert!(!v.is_empty());
        assert!(v.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
        assert!(!v.chars().any(|c| c.is_ascii_alphabetic()));
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("cetacean_pam_detector_ui");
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
        assert!(!content.contains(&kw_tr));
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
