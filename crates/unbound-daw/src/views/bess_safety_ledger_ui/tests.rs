use crate::views::studio_theme::DawThemeId;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::{
    BESS_COMBINED_HARD_CAP, BESS_COMBINED_MAX_DRAW_COMMANDS, BESS_LEDGER_MAX_DRAW_COMMANDS,
    BessLedgerFilter, BessSafetyLedgerRowVm, BessSafetyLedgerViewState, BessSafetyLedgerViewport,
    MAX_RENDER_ROWS, UI_COPY_CATALOG, render_bess_safety_ledger_view,
};

fn build_fixture_state(row_count: usize, filter: BessLedgerFilter) -> BessSafetyLedgerViewState {
    let racks = [
        "一号舱一号簇·一模组",
        "一号舱二号簇·三模组",
        "二号舱三号簇·二模组",
        "二号舱四号簇·五模组",
        "三号舱二号簇·四模组",
    ];
    let actions = ["持续监测", "加强液冷", "簇级断开隔离", "触发消防联动"];
    let statuses = ["复核闭环", "值班确认", "待复核", "消防联动中"];
    let mut rows = Vec::with_capacity(row_count);
    for idx in 0..row_count {
        let sev = (idx % 4) as u8;
        let requires_suppression = sev == 3;
        let peak_temp = match sev {
            0 => 41.2 + ((idx % 5) as f32) * 1.1,
            1 => 56.4 + ((idx % 5) as f32) * 1.6,
            2 => 84.5 + ((idx % 5) as f32) * 2.4,
            _ => 136.8 + ((idx % 5) as f32) * 4.2,
        };
        rows.push(BessSafetyLedgerRowVm {
            event_id: 10_001 + (idx as u64),
            timestamp_ms: (28_800 + (idx as u64) * 53) * 1_000,
            rack_label_zh: String::from(racks[idx % racks.len()]),
            peak_temp_label_zh: format!("{peak_temp:.1} ℃"),
            action_label_zh: String::from(actions[sev as usize]),
            status_label_zh: String::from(statuses[sev as usize]),
            valve_pop_events: if sev >= 2 { (sev as u32) - 1 } else { 0 },
            severity_rank: sev,
            requires_suppression,
        });
    }
    BessSafetyLedgerViewState {
        station_label_zh: String::from("华东电网侧百兆瓦级磷酸铁锂储能站"),
        filter,
        selected_event_id: rows.first().map(|r| r.event_id),
        checksum_hex: String::from("7e3a91c48b52d0f6a418c72e90b35d14"),
        rows,
    }
}

fn default_viewport() -> BessSafetyLedgerViewport {
    BessSafetyLedgerViewport {
        width: 1280.0,
        height: 760.0,
    }
}

fn assert_command_colors_token_only(cmds: &[Draw2dCommand]) {
    let mut saw_token_none = false;
    for cmd in cmds {
        match cmd {
            Draw2dCommand::Rect { fill, stroke, .. }
            | Draw2dCommand::RoundedRect { fill, stroke, .. }
            | Draw2dCommand::Circle { fill, stroke, .. } => {
                assert!(matches!(fill, Draw2dColor::Token(_)));
                assert!(matches!(stroke, Draw2dColor::Token(_)));
                if matches!(fill, Draw2dColor::Token(Token::NONE))
                    || matches!(stroke, Draw2dColor::Token(Token::NONE))
                {
                    saw_token_none = true;
                }
            }
            Draw2dCommand::Line { color, .. }
            | Draw2dCommand::Polyline { color, .. }
            | Draw2dCommand::Text { color, .. } => {
                assert!(matches!(color, Draw2dColor::Token(_)));
            }
            _ => {}
        }
    }
    assert!(saw_token_none);
}

#[test]
fn four_themes_render_parity() {
    let state = build_fixture_state(24, BessLedgerFilter::AllEvents);
    let viewport = default_viewport();
    let mut totals = Vec::new();
    let mut rows_counts = Vec::new();
    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_bess_safety_ledger_view(&state, viewport, theme);
        assert!(!cmds.is_empty());
        assert_eq!(cmds.len(), stats.total_commands);
        assert!(stats.within_budget);
        assert!(stats.total_commands <= BESS_LEDGER_MAX_DRAW_COMMANDS);
        totals.push(stats.total_commands);
        rows_counts.push(stats.rows_rendered);
    }
    assert_eq!(totals[0], totals[1]);
    assert_eq!(totals[0], totals[2]);
    assert_eq!(totals[0], totals[3]);
    assert_eq!(rows_counts[0], rows_counts[1]);
    assert_eq!(rows_counts[0], rows_counts[2]);
    assert_eq!(rows_counts[0], rows_counts[3]);
}

#[test]
fn max_rows_budget_cap() {
    let state = build_fixture_state(256, BessLedgerFilter::AllEvents);
    let tall_viewport = BessSafetyLedgerViewport {
        width: 1280.0,
        height: 2400.0,
    };
    let (cmds, stats) = render_bess_safety_ledger_view(&state, tall_viewport, DawThemeId::Dark);
    assert_eq!(cmds.len(), stats.total_commands);
    assert_eq!(BESS_LEDGER_MAX_DRAW_COMMANDS, 950);
    assert!(stats.rows_rendered <= MAX_RENDER_ROWS);
    assert!(stats.within_budget);
    assert!(stats.total_commands <= BESS_LEDGER_MAX_DRAW_COMMANDS);
}

#[test]
fn combined_w4_w5_budget_cap() {
    let w4_budget_limit = 1150usize;
    let state = build_fixture_state(64, BessLedgerFilter::AllEvents);
    let (_, stats) = render_bess_safety_ledger_view(&state, default_viewport(), DawThemeId::Dark);
    assert_eq!(BESS_COMBINED_MAX_DRAW_COMMANDS, 2100);
    assert_eq!(BESS_COMBINED_HARD_CAP, 2400);
    assert!(w4_budget_limit + stats.total_commands <= BESS_COMBINED_MAX_DRAW_COMMANDS);
    const {
        assert!(BESS_COMBINED_MAX_DRAW_COMMANDS <= BESS_COMBINED_HARD_CAP);
    }
    println!(
        "BESSVENT_W5_DARK_64_CMDS={} ROWS={}",
        stats.total_commands, stats.rows_rendered
    );
}

#[test]
fn no_rgba_token_none_only() {
    let populated = build_fixture_state(24, BessLedgerFilter::AllEvents);
    let empty = build_fixture_state(0, BessLedgerFilter::SuppressionOnly);
    for theme in DawThemeId::ALL {
        let (cmds_pop, stats_pop) =
            render_bess_safety_ledger_view(&populated, default_viewport(), theme);
        assert_eq!(cmds_pop.len(), stats_pop.total_commands);
        assert_command_colors_token_only(&cmds_pop);

        let (cmds_empty, stats_empty) =
            render_bess_safety_ledger_view(&empty, default_viewport(), theme);
        assert_eq!(cmds_empty.len(), stats_empty.total_commands);
        assert_command_colors_token_only(&cmds_empty);
    }
}

#[test]
fn ui_copy_catalog_pure_zh() {
    assert_eq!(UI_COPY_CATALOG.len(), 15);
    for (k, v) in UI_COPY_CATALOG {
        assert!(!k.is_empty());
        assert!(!v.is_empty());
        assert!(v.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
        assert!(!v.chars().any(|c| c.is_ascii_alphabetic()));
    }
}

#[test]
fn filter_modes_and_empty_state() {
    let cooling_state = build_fixture_state(16, BessLedgerFilter::CoolingAndAbove);
    let (_, cooling_stats) =
        render_bess_safety_ledger_view(&cooling_state, default_viewport(), DawThemeId::Dark);
    assert_eq!(cooling_stats.rows_rendered, 12);

    let isolate_state = build_fixture_state(16, BessLedgerFilter::IsolateAndAbove);
    let (_, isolate_stats) =
        render_bess_safety_ledger_view(&isolate_state, default_viewport(), DawThemeId::Dark);
    assert_eq!(isolate_stats.rows_rendered, 8);

    let suppression_state = build_fixture_state(16, BessLedgerFilter::SuppressionOnly);
    let (_, suppression_stats) =
        render_bess_safety_ledger_view(&suppression_state, default_viewport(), DawThemeId::Dark);
    assert_eq!(suppression_stats.rows_rendered, 4);

    let empty_state = build_fixture_state(0, BessLedgerFilter::AllEvents);
    let (cmds, empty_stats) =
        render_bess_safety_ledger_view(&empty_state, default_viewport(), DawThemeId::Light);
    assert_eq!(empty_stats.rows_rendered, 0);
    assert!(empty_stats.within_budget);
    assert!(cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text == "当前筛选条件下无安全处置记录",
        _ => false,
    }));
}

#[test]
fn invalid_viewport_dimensions_fallback() {
    let state = build_fixture_state(12, BessLedgerFilter::CoolingAndAbove);
    let bad_vp = BessSafetyLedgerViewport {
        width: f32::NAN,
        height: -120.0,
    };
    let (cmds, stats) = render_bess_safety_ledger_view(&state, bad_vp, DawThemeId::WarmAnalog);
    assert!(!cmds.is_empty());
    assert_eq!(cmds.len(), stats.total_commands);
    assert!(stats.within_budget);
}

#[test]
fn source_hygiene_guard() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("bess_safety_ledger_ui");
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
    let call_ur = ["unreach", "able!("].concat();
    let kw_g = ["g", "en"].concat();

    let all_files = ["mod.rs", "copy.rs", "state.rs", "render.rs", "tests.rs"];
    for name in all_files {
        let path = dir.join(name);
        let read_res = std::fs::read_to_string(&path);
        assert!(read_res.is_ok());
        let Ok(content) = read_res else {
            return;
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
        assert!(!content.contains(&call_ur));
        let has_g_ident = content
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .any(|tok| tok == kw_g);
        assert!(!has_g_ident);
    }
}
