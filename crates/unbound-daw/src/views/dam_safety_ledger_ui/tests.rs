use crate::views::studio_theme::DawThemeId;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::{
    DAM_LEDGER_MAX_DRAW_COMMANDS, DAMSEEP_COMBINED_MAX_DRAW_COMMANDS, DAMSEEP_HOST_DRAW_LIMIT,
    DamSafetyLedgerViewState, MAX_RENDER_ROWS, UI_COPY_CATALOG, render_dam_safety_ledger_view,
};

fn build_fixture_state(row_count: usize, checksum_valid: bool) -> DamSafetyLedgerViewState {
    let zones = [
        "重力坝心墙",
        "拱坝左坝肩",
        "溢洪道消力池",
        "坝基防渗墙",
        "廊道排水孔",
    ];
    let levels = ["常态巡检", "渗漏关注", "结构警戒", "应急泄洪"];
    let statuses = ["持续监测", "注浆排期", "申请降库", "已闭环核验"];
    let mut visible_rows = Vec::with_capacity(row_count);
    let mut unclosed_alerts = 0usize;
    for idx in 0..row_count {
        let level_idx = idx % levels.len();
        let status_idx = if level_idx == 0 { 3 } else { idx % 3 };
        if level_idx > 0 && status_idx != 3 {
            unclosed_alerts = unclosed_alerts.saturating_add(1);
        }
        let flow_text = format!("{:.1} 升每秒", 1.2 + (idx as f32) * 0.45);
        let bval_text = format!("{:.2}", 1.35 - (level_idx as f32) * 0.22);
        visible_rows.push((
            String::from(zones[idx % zones.len()]),
            flow_text,
            bval_text,
            String::from(levels[level_idx]),
            String::from(statuses[status_idx]),
        ));
    }
    DamSafetyLedgerViewState {
        station_code_zh: String::from("西南高坝枢纽一号站"),
        total_records: row_count,
        unclosed_alerts,
        checksum_valid,
        visible_rows,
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
    let state = build_fixture_state(24, true);
    let mut counts = Vec::new();
    for theme in DawThemeId::ALL {
        let (cmds, count) = render_dam_safety_ledger_view(&state, 1280.0, 760.0, theme);
        assert!(!cmds.is_empty());
        assert_eq!(cmds.len(), count);
        assert!(count <= DAM_LEDGER_MAX_DRAW_COMMANDS);
        println!("DAMSEEP_W5_THEME_{theme:?}_24={count}");
        counts.push(count);
    }
    assert_eq!(counts[0], counts[1]);
    assert_eq!(counts[0], counts[2]);
    assert_eq!(counts[0], counts[3]);
}

#[test]
fn draw2d_within_950() {
    let state = build_fixture_state(64, true);
    let (cmds, count) = render_dam_safety_ledger_view(&state, 1280.0, 760.0, DawThemeId::Dark);
    assert!(!cmds.is_empty());
    assert_eq!(cmds.len(), count);
    assert_eq!(DAM_LEDGER_MAX_DRAW_COMMANDS, 950);
    assert_eq!(MAX_RENDER_ROWS, 32);
    assert!(count <= DAM_LEDGER_MAX_DRAW_COMMANDS);
    println!("DAMSEEP_W5_FULL_LOAD_64={count}");
}

#[test]
fn combined_budget_under_2400() {
    let w4_budget_limit = 1150usize;
    let state = build_fixture_state(32, true);
    let (_, count) = render_dam_safety_ledger_view(&state, 1280.0, 760.0, DawThemeId::Dark);
    assert_eq!(DAMSEEP_COMBINED_MAX_DRAW_COMMANDS, 2100);
    assert_eq!(DAMSEEP_HOST_DRAW_LIMIT, 2400);
    assert!(w4_budget_limit + count <= DAMSEEP_COMBINED_MAX_DRAW_COMMANDS);
    assert!(DAMSEEP_COMBINED_MAX_DRAW_COMMANDS <= DAMSEEP_HOST_DRAW_LIMIT);
}

#[test]
fn no_rgba_token_none_only() {
    let state = build_fixture_state(32, false);
    for theme in DawThemeId::ALL {
        let (cmds, count) = render_dam_safety_ledger_view(&state, 1280.0, 760.0, theme);
        assert_eq!(cmds.len(), count);
        assert_command_colors_token_only(&cmds);
    }
}

#[test]
fn ui_copy_catalog_pure_zh() {
    assert_eq!(UI_COPY_CATALOG.len(), 17);
    for (k, v) in UI_COPY_CATALOG {
        assert!(!k.is_empty());
        assert!(!v.is_empty());
        assert!(v.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
        assert!(!v.chars().any(|c| c.is_ascii_alphabetic()));
    }
}

#[test]
fn empty_rows_zh_copy() {
    let state = build_fixture_state(0, true);
    let (cmds, count) = render_dam_safety_ledger_view(&state, 1280.0, 760.0, DawThemeId::Light);
    assert_eq!(cmds.len(), count);
    assert!(count <= DAM_LEDGER_MAX_DRAW_COMMANDS);
    println!("DAMSEEP_W5_EMPTY_0={count}");
    let has_empty = cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text == "当前筛选条件下无大坝安全台账记录",
        _ => false,
    });
    assert!(has_empty);
}

#[test]
fn checksum_status_badge_zh() {
    let state_ok = build_fixture_state(8, true);
    let (cmds_ok, _) =
        render_dam_safety_ledger_view(&state_ok, 1280.0, 760.0, DawThemeId::WarmAnalog);
    assert!(cmds_ok.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text == "校验一致",
        _ => false,
    }));

    let state_err = build_fixture_state(8, false);
    let (cmds_err, _) =
        render_dam_safety_ledger_view(&state_err, 1280.0, 760.0, DawThemeId::HighContrast);
    assert!(cmds_err.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text == "校验异常",
        _ => false,
    }));
}

#[test]
fn source_hygiene_guard() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("dam_safety_ledger_ui");
    let slash_slash = ["/", "/"].concat();
    let slash_star = ["/", "*"].concat();
    let star_slash = ["*", "/"].concat();
    let rgba_ctor = ["Draw2dColor", "::", "Rgba"].concat();
    let kw_u = ["un", "safe"].concat();
    let kw_e = ["ex", "tern"].concat();
    let kw_tm = ["trans", "mute"].concat();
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
        assert!(!content.contains(&kw_tm));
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
