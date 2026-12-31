use std::fs;
use std::path::Path;

use crate::views::studio_theme::DawThemeId;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    COPY_CHECKSUM_ERR, COPY_CHECKSUM_OK, COPY_EMPTY_LEDGER, COPY_LEVEL_ACCEL, COPY_LEVEL_ADVISORY,
    COPY_LEVEL_IMMINENT, COPY_LEVEL_NORMAL, UI_COPY_CATALOG,
};
use super::render::{render_ice_shelf_ledger_draw2d, render_ice_shelf_ledger_draw2d_with_stats};
use super::state::{
    COMBINED_DRAW2D_BUDGET_LIMIT, IceShelfLedgerViewModel, MAX_DRAW2D_COMMANDS_W4_REF,
    MAX_DRAW2D_COMMANDS_W5,
};

fn sample_row(idx: usize) -> (String, String, String, String, bool) {
    let (category, level, flux, ack) = match idx % 4 {
        0 => ("基底气泡融冰通量", COPY_LEVEL_NORMAL, "0.0142", true),
        1 => ("裂隙扩展突发脉冲", COPY_LEVEL_ACCEL, "0.0386", true),
        2 => ("崩解前缘脱离监测", COPY_LEVEL_ADVISORY, "0.0894", false),
        _ => ("临近崩解警报事件", COPY_LEVEL_IMMINENT, "0.1725", false),
    };
    (
        format!("{:.1}", idx as f64 * 12.5),
        category.to_string(),
        level.to_string(),
        flux.to_string(),
        ack,
    )
}

fn sample_model(row_count: usize, checksum_valid: bool) -> IceShelfLedgerViewModel {
    let mut visible_rows = Vec::with_capacity(row_count);
    let mut unack = 0usize;
    for idx in 0..row_count {
        let row = sample_row(idx);
        if !row.4 {
            unack = unack.saturating_add(1);
        }
        visible_rows.push(row);
    }
    IceShelfLedgerViewModel {
        shelf_name_zh: "思韦茨东翼冰架监测区".to_string(),
        total_entries: row_count,
        unacknowledged_warnings: unack,
        cumulative_freshwater_m3: row_count as f64 * 1240.5,
        mean_melt_flux_kg_m2_s: 0.0786,
        checksum_valid,
        visible_rows,
    }
}

fn module_dir() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("ice_shelf_calving_ledger_ui")
}

#[test]
fn ledger_draw2d_within_budget() {
    let heavy_model = sample_model(128, true);
    let (cmds, stats) =
        render_ice_shelf_ledger_draw2d_with_stats(&heavy_model, 1440.0, 2400.0, DawThemeId::Dark);
    assert!(stats.within_budget);
    assert_eq!(cmds.len(), stats.total_commands);
    assert!(stats.total_commands <= MAX_DRAW2D_COMMANDS_W5);
    assert!(stats.rows_rendered > 0);
}

#[test]
fn combined_budget_under_2400() {
    assert_eq!(MAX_DRAW2D_COMMANDS_W4_REF, 1150);
    assert_eq!(MAX_DRAW2D_COMMANDS_W5, 950);
    assert_eq!(COMBINED_DRAW2D_BUDGET_LIMIT, 2400);
    assert!(MAX_DRAW2D_COMMANDS_W4_REF + MAX_DRAW2D_COMMANDS_W5 <= 2100);
    assert!(2100 <= COMBINED_DRAW2D_BUDGET_LIMIT);

    let heavy_model = sample_model(128, false);
    let cmds = render_ice_shelf_ledger_draw2d(&heavy_model, 1440.0, 2400.0);
    assert!(cmds.len() <= MAX_DRAW2D_COMMANDS_W5);
    assert!(MAX_DRAW2D_COMMANDS_W4_REF + cmds.len() <= COMBINED_DRAW2D_BUDGET_LIMIT);
}

#[test]
fn four_themes_render_parity() {
    let model = sample_model(12, true);
    let mut baseline_count: Option<usize> = None;
    let mut baseline_rows: Option<usize> = None;
    let mut first_fills = Vec::new();

    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_ice_shelf_ledger_draw2d_with_stats(&model, 1280.0, 760.0, theme);
        assert!(!cmds.is_empty());
        assert!(stats.within_budget);
        assert_eq!(cmds.len(), stats.total_commands);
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
fn ui_copy_catalog_simplified_chinese() {
    let required_keys = [
        "title",
        "subtitle",
        "col_time",
        "col_category",
        "col_level",
        "col_flux",
        "col_ack",
        "level_normal",
        "level_accel",
        "level_advisory",
        "level_imminent",
        "ack_yes",
        "ack_no",
        "summary_total",
        "summary_unack",
        "summary_runoff",
        "checksum_ok",
        "checksum_err",
        "empty_ledger",
    ];
    assert_eq!(UI_COPY_CATALOG.len(), required_keys.len());
    for req in required_keys {
        assert!(UI_COPY_CATALOG.iter().any(|&(k, _)| k == req));
    }
    for &(_, text) in UI_COPY_CATALOG {
        assert!(!text.is_empty());
        assert!(
            text.chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
    }
}

#[test]
fn checksum_status_badge_accuracy() {
    let ok_model = sample_model(4, true);
    let ok_cmds = render_ice_shelf_ledger_draw2d(&ok_model, 1280.0, 760.0);
    let has_ok = ok_cmds
        .iter()
        .any(|cmd| format!("{cmd:?}").contains(COPY_CHECKSUM_OK));
    let has_err_in_ok = ok_cmds
        .iter()
        .any(|cmd| format!("{cmd:?}").contains(COPY_CHECKSUM_ERR));
    assert!(has_ok);
    assert!(!has_err_in_ok);

    let err_model = sample_model(4, false);
    let err_cmds = render_ice_shelf_ledger_draw2d(&err_model, 1280.0, 760.0);
    let has_err = err_cmds
        .iter()
        .any(|cmd| format!("{cmd:?}").contains(COPY_CHECKSUM_ERR));
    let has_ok_in_err = err_cmds
        .iter()
        .any(|cmd| format!("{cmd:?}").contains(COPY_CHECKSUM_OK));
    assert!(has_err);
    assert!(!has_ok_in_err);
}

#[test]
fn empty_state_renders_cleanly() {
    let model = sample_model(0, true);
    let (cmds, stats) =
        render_ice_shelf_ledger_draw2d_with_stats(&model, 1280.0, 760.0, DawThemeId::Light);
    assert!(!cmds.is_empty());
    assert_eq!(stats.rows_rendered, 0);
    assert!(stats.within_budget);
    assert!(
        cmds.iter()
            .any(|cmd| format!("{cmd:?}").contains(COPY_EMPTY_LEDGER))
    );

    let bad_dims = [(0.0, 760.0), (1280.0, -10.0), (f32::NAN, 760.0)];
    for (w, h) in bad_dims {
        let (empty_cmds, empty_stats) =
            render_ice_shelf_ledger_draw2d_with_stats(&model, w, h, DawThemeId::Dark);
        assert!(empty_cmds.is_empty());
        assert_eq!(empty_stats.total_commands, 0);
        assert_eq!(empty_stats.rows_rendered, 0);
        assert!(empty_stats.within_budget);
    }
}

#[test]
fn no_rgba_uses_token_none() {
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

    let model = sample_model(6, true);
    let cmds = render_ice_shelf_ledger_draw2d(&model, 1280.0, 760.0);
    let found_token_none = cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Circle { stroke, .. } => *stroke == Draw2dColor::Token(Token::NONE),
        _ => false,
    });
    assert!(found_token_none);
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
    let kw_t = ["trans", "mute"].concat();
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
        assert!(!content.contains(&kw_t));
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
