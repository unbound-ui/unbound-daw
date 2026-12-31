use std::fs;
use std::path::Path;

use crate::views::studio_theme::DawThemeId;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{COPY_EMPTY_MATCHES, UI_COPY_CATALOG};
use super::render::render_bearing_diag_report_view;
use super::state::{
    BEARING_REPORT_MAX_DRAW_COMMANDS, BearingDiagReportViewState, FaultMatchRowVm,
    INDACOUSTIC_COMBINED_MAX_DRAW_COMMANDS, ReportViewport,
};

fn sample_state(row_count: usize) -> BearingDiagReportViewState {
    let mut matches = Vec::with_capacity(row_count);
    for idx in 0..row_count {
        matches.push(FaultMatchRowVm {
            asset_id: format!("MTR-{:03}", idx + 1),
            fault_label_zh: "外圈故障 BPFO".to_string(),
            harmonic_order: ((idx % 4) + 1) as u8,
            expected_hz: 112.5 + idx as f32 * 0.5,
            observed_hz: 113.2 + idx as f32 * 0.5,
            error_pct: 0.62 + (idx % 7) as f32 * 0.9,
        });
    }
    BearingDiagReportViewState {
        active_asset_label: "主泵驱动电机 #1".to_string(),
        zone_a_count: 8,
        zone_b_count: 4,
        zone_c_count: 2,
        zone_d_count: 1,
        estimated_days_to_limit: Some(18.5),
        matches,
    }
}

fn manifest_dir() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("bearing_diag_report_ui")
}

#[test]
fn four_themes_render_parity() {
    let state = sample_state(6);
    let viewport = ReportViewport::default();
    let mut baseline_count: Option<usize> = None;
    let mut baseline_rows: Option<usize> = None;
    let mut first_fills = Vec::new();

    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_bearing_diag_report_view(&state, viewport, theme);
        assert!(!cmds.is_empty());
        assert!(stats.within_budget);
        assert_eq!(cmds.len(), stats.total_commands);
        assert!(stats.total_commands <= BEARING_REPORT_MAX_DRAW_COMMANDS);
        match baseline_count {
            None => baseline_count = Some(stats.total_commands),
            Some(expected) => assert_eq!(stats.total_commands, expected),
        }
        match baseline_rows {
            None => baseline_rows = Some(stats.rows_rendered),
            Some(expected) => assert_eq!(stats.rows_rendered, expected),
        }
        let first_fill = match cmds.first() {
            Some(Draw2dCommand::RoundedRect { fill, .. }) => Some(*fill),
            _ => None,
        };
        assert!(first_fill.is_some());
        first_fills.push(first_fill);
    }

    assert_ne!(first_fills[0], first_fills[1]);
    assert_ne!(first_fills[0], first_fills[2]);
    assert_ne!(first_fills[0], first_fills[3]);
}

#[test]
fn combined_w4_w5_budget_cap() {
    let w4_budget: usize = 1150;
    assert_eq!(BEARING_REPORT_MAX_DRAW_COMMANDS, 950);
    assert_eq!(INDACOUSTIC_COMBINED_MAX_DRAW_COMMANDS, 2100);
    assert!(w4_budget + BEARING_REPORT_MAX_DRAW_COMMANDS <= INDACOUSTIC_COMBINED_MAX_DRAW_COMMANDS);
    assert!(INDACOUSTIC_COMBINED_MAX_DRAW_COMMANDS <= 2400);

    let heavy_state = sample_state(80);
    let tall_viewport = ReportViewport {
        width: 1440.0,
        height: 2200.0,
    };
    let (cmds, stats) =
        render_bearing_diag_report_view(&heavy_state, tall_viewport, DawThemeId::Dark);
    assert!(stats.within_budget);
    assert!(cmds.len() <= BEARING_REPORT_MAX_DRAW_COMMANDS);
    assert!(w4_budget + cmds.len() <= INDACOUSTIC_COMBINED_MAX_DRAW_COMMANDS);
}

#[test]
fn empty_matches_zh_copy() {
    let mut state = sample_state(0);
    state.estimated_days_to_limit = None;
    let viewport = ReportViewport::default();
    let (cmds, stats) = render_bearing_diag_report_view(&state, viewport, DawThemeId::Light);

    assert!(!cmds.is_empty());
    assert_eq!(stats.rows_rendered, 0);
    assert!(stats.within_budget);

    let mut found_empty_copy = false;
    for cmd in &cmds {
        let debug_str = format!("{cmd:?}");
        if debug_str.contains(COPY_EMPTY_MATCHES) {
            found_empty_copy = true;
            break;
        }
    }
    assert!(found_empty_copy);

    for &(_, text) in UI_COPY_CATALOG {
        assert!(!text.is_empty());
        assert!(
            text.chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
    }
}

#[test]
fn no_rgba_token_only() {
    let dir = manifest_dir();
    let files = ["mod.rs", "copy.rs", "state.rs", "render.rs", "tests.rs"];
    let color_ctor = ["Draw2dColor::", "Rgba"].concat();
    for name in files {
        let content = match fs::read_to_string(dir.join(name)) {
            Ok(text) => text,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        assert!(!content.contains(&color_ctor));
    }

    let state = sample_state(6);
    let viewport = ReportViewport::default();
    let (cmds, _) = render_bearing_diag_report_view(&state, viewport, DawThemeId::Dark);
    let mut found_token_none = false;
    for cmd in &cmds {
        if let Draw2dCommand::Circle { stroke, .. } = cmd {
            if *stroke == Draw2dColor::Token(Token::NONE) {
                found_token_none = true;
            }
        }
    }
    assert!(found_token_none);
}

#[test]
fn degenerate_viewport_returns_empty() {
    let state = sample_state(4);
    let bad_viewports = [
        ReportViewport {
            width: 0.0,
            height: 760.0,
        },
        ReportViewport {
            width: 1280.0,
            height: -10.0,
        },
        ReportViewport {
            width: f32::NAN,
            height: 760.0,
        },
    ];
    for vp in bad_viewports {
        let (cmds, stats) = render_bearing_diag_report_view(&state, vp, DawThemeId::Dark);
        assert!(cmds.is_empty());
        assert_eq!(stats.total_commands, 0);
        assert_eq!(stats.rows_rendered, 0);
        assert!(stats.within_budget);
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = manifest_dir();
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
