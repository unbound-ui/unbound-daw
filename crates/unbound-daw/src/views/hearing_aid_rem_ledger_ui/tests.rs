use std::fs;
use std::path::{Path, PathBuf};

use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{COPY_EMPTY_ROWS, UI_COPY_CATALOG};
use super::render::render_hearing_aid_rem_ledger_view;
use super::state::{
    AUDIOMETRY_COMBINED_MAX_DRAW_COMMANDS, HEARING_AID_REM_MAX_DRAW_COMMANDS,
    HearingAidRemLedgerViewState, RemLedgerFilter, RemLedgerRowVm, RemLedgerViewport,
};

fn sample_row(idx: usize) -> RemLedgerRowVm {
    let freqs: [u32; 8] = [250, 500, 750, 1000, 1500, 2000, 4000, 6000];
    let freq_hz = freqs[idx % freqs.len()];
    let within_tolerance = idx % 3 != 2;
    let target_error_db = if within_tolerance {
        if idx % 2 == 0 { 1.4 } else { -1.8 }
    } else {
        4.6
    };
    RemLedgerRowVm {
        freq_hz,
        reug_db: 2.5 + (idx % 6) as f32 * 1.1,
        reig_db: 14.0 + (idx % 8) as f32 * 1.6,
        target_error_db,
        within_tolerance,
    }
}

fn sample_state(row_count: usize, filter: RemLedgerFilter) -> HearingAidRemLedgerViewState {
    let mut rows = Vec::with_capacity(row_count);
    for idx in 0..row_count {
        rows.push(sample_row(idx));
    }
    HearingAidRemLedgerViewState {
        clinic_session_code: "临床验配-2026-0831".to_string(),
        who_grade_label_zh: "中度听力损失".to_string(),
        filter,
        checksum_hex: "0x84B7D209F31A5C6E".to_string(),
        rows,
    }
}

fn module_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("hearing_aid_rem_ledger_ui")
}

fn assert_all_commands_token_only(cmds: &[Draw2dCommand]) {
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
            | Draw2dCommand::Text { color, .. }
            | Draw2dCommand::Glyph { color, .. } => {
                assert!(matches!(color, Draw2dColor::Token(_)));
            }
            _ => {}
        }
    }
}

#[test]
fn four_themes_render_parity() {
    let state = sample_state(10, RemLedgerFilter::All);
    let viewport = RemLedgerViewport::default();
    let mut baseline_count: Option<usize> = None;
    let mut baseline_rows: Option<usize> = None;
    let mut bg_signatures = Vec::new();

    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_hearing_aid_rem_ledger_view(&state, viewport, theme);
        assert!(!cmds.is_empty());
        assert!(stats.within_budget);
        assert_eq!(cmds.len(), stats.total_commands);
        assert!(stats.total_commands <= HEARING_AID_REM_MAX_DRAW_COMMANDS);
        match baseline_count {
            None => baseline_count = Some(stats.total_commands),
            Some(expected) => assert_eq!(stats.total_commands, expected),
        }
        match baseline_rows {
            None => baseline_rows = Some(stats.rows_rendered),
            Some(expected) => assert_eq!(stats.rows_rendered, expected),
        }

        let tokens = StudioThemeTokens::for_theme(theme);
        if let Some(Draw2dCommand::RoundedRect {
            fill: Draw2dColor::Token(tok),
            ..
        }) = cmds.first()
        {
            if let Some(rgba) = tokens.resolve_token(*tok) {
                bg_signatures.push((rgba.r, rgba.g, rgba.b, rgba.a));
            }
        }
    }

    assert_eq!(bg_signatures.len(), 4);
    assert_ne!(bg_signatures[0], bg_signatures[1]);
    assert_ne!(bg_signatures[0], bg_signatures[2]);
    assert_ne!(bg_signatures[0], bg_signatures[3]);
}

#[test]
fn max_ledger_rows_budget_cap() {
    let heavy_state = sample_state(256, RemLedgerFilter::All);
    let tall_viewport = RemLedgerViewport {
        width: 1440.0,
        height: 2400.0,
    };
    let (cmds, stats) =
        render_hearing_aid_rem_ledger_view(&heavy_state, tall_viewport, DawThemeId::Dark);
    assert!(stats.within_budget);
    assert_eq!(cmds.len(), stats.total_commands);
    assert!(stats.total_commands <= HEARING_AID_REM_MAX_DRAW_COMMANDS);
    assert!(stats.rows_rendered > 0);
}

#[test]
fn combined_w4_w5_budget_cap() {
    let w4_budget: usize = 1150;
    assert_eq!(HEARING_AID_REM_MAX_DRAW_COMMANDS, 950);
    assert_eq!(AUDIOMETRY_COMBINED_MAX_DRAW_COMMANDS, 2100);
    assert!(w4_budget + HEARING_AID_REM_MAX_DRAW_COMMANDS <= AUDIOMETRY_COMBINED_MAX_DRAW_COMMANDS);
    assert!(AUDIOMETRY_COMBINED_MAX_DRAW_COMMANDS <= 2400);

    let heavy_state = sample_state(128, RemLedgerFilter::All);
    let tall_viewport = RemLedgerViewport {
        width: 1440.0,
        height: 2400.0,
    };
    let (cmds, stats) =
        render_hearing_aid_rem_ledger_view(&heavy_state, tall_viewport, DawThemeId::Dark);
    assert!(stats.within_budget);
    assert!(cmds.len() <= HEARING_AID_REM_MAX_DRAW_COMMANDS);
    assert!(w4_budget + cmds.len() <= AUDIOMETRY_COMBINED_MAX_DRAW_COMMANDS);
}

#[test]
fn empty_rows_zh_copy() {
    let state = sample_state(0, RemLedgerFilter::ExceededOnly);
    let viewport = RemLedgerViewport::default();
    let (cmds, stats) = render_hearing_aid_rem_ledger_view(&state, viewport, DawThemeId::Light);

    assert!(!cmds.is_empty());
    assert_eq!(stats.rows_rendered, 0);
    assert!(stats.within_budget);

    let mut found_empty = false;
    for cmd in &cmds {
        if let Draw2dCommand::Text { text, .. } = cmd {
            if text == COPY_EMPTY_ROWS {
                found_empty = true;
                break;
            }
        }
    }
    assert!(found_empty);

    assert!(!UI_COPY_CATALOG.is_empty());
    for &(_, text) in UI_COPY_CATALOG {
        assert!(!text.is_empty());
        assert!(
            text.chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
        assert!(!text.chars().any(|ch| ch.is_ascii_alphabetic()));
    }
}

#[test]
fn no_rgba_token_only() {
    let dir = module_dir();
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

    let state = sample_state(8, RemLedgerFilter::All);
    let viewport = RemLedgerViewport::default();
    let mut found_token_none = false;
    for theme in DawThemeId::ALL {
        let (cmds, _) = render_hearing_aid_rem_ledger_view(&state, viewport, theme);
        assert_all_commands_token_only(&cmds);
        for cmd in &cmds {
            if let Draw2dCommand::Circle { stroke, .. } = cmd {
                if *stroke == Draw2dColor::Token(Token::NONE) {
                    found_token_none = true;
                }
            }
        }
    }
    assert!(found_token_none);
}

#[test]
fn filter_modes_and_degenerate_viewport() {
    let state = sample_state(9, RemLedgerFilter::ExceededOnly);
    let (exc_cmds, exc_stats) =
        render_hearing_aid_rem_ledger_view(&state, RemLedgerViewport::default(), DawThemeId::Dark);
    assert!(!exc_cmds.is_empty());
    assert_eq!(exc_stats.rows_rendered, 3);
    assert!(exc_stats.within_budget);

    let passed_state = sample_state(9, RemLedgerFilter::PassedOnly);
    let (_, pass_stats) = render_hearing_aid_rem_ledger_view(
        &passed_state,
        RemLedgerViewport::default(),
        DawThemeId::WarmAnalog,
    );
    assert_eq!(pass_stats.rows_rendered, 6);
    assert!(pass_stats.within_budget);

    let bad_viewports = [
        RemLedgerViewport {
            width: 0.0,
            height: 760.0,
        },
        RemLedgerViewport {
            width: 1280.0,
            height: -12.0,
        },
        RemLedgerViewport {
            width: f32::NAN,
            height: 760.0,
        },
        RemLedgerViewport {
            width: f32::INFINITY,
            height: 760.0,
        },
    ];
    for vp in bad_viewports {
        let (cmds, stats) = render_hearing_aid_rem_ledger_view(&state, vp, DawThemeId::Dark);
        assert!(cmds.is_empty());
        assert_eq!(stats.total_commands, 0);
        assert_eq!(stats.rows_rendered, 0);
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
