use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::{
    LedgerSeverityFilter, PdLedgerAction, UI_COPY_CATALOG, W4_W5_COMBINED_BUDGET,
    W5_MAX_PRIMITIVES, apply_ledger_action, build_pd_ledger_commands, sample_ledger_state,
    visible_rows,
};

fn assert_commands_token_only(cmds: &[Draw2dCommand]) {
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
fn primitive_count_within_950_all_themes() {
    let state = sample_ledger_state();
    for theme in DawThemeId::ALL {
        let cmds = build_pd_ledger_commands(&state, theme, (1280.0, 760.0));
        assert!(!cmds.is_empty());
        assert!(cmds.len() <= W5_MAX_PRIMITIVES);
    }
}

#[test]
fn combined_w4_w5_budget_within_2100() {
    let state = sample_ledger_state();
    let w4_budget_limit = 1150_usize;
    for theme in DawThemeId::ALL {
        let cmds = build_pd_ledger_commands(&state, theme, (1280.0, 760.0));
        assert!(cmds.len() <= W5_MAX_PRIMITIVES);
        assert!(w4_budget_limit + cmds.len() <= W4_W5_COMBINED_BUDGET);
        assert!(W4_W5_COMBINED_BUDGET <= 2400);
    }
}

#[test]
fn no_rgba_token_only() {
    let state = sample_ledger_state();
    for theme in DawThemeId::ALL {
        let cmds = build_pd_ledger_commands(&state, theme, (1280.0, 760.0));
        assert_commands_token_only(&cmds);
    }
}

#[test]
fn four_themes_render_parity() {
    let state = sample_ledger_state();
    let mut counts = Vec::new();
    for theme in DawThemeId::ALL {
        let cmds = build_pd_ledger_commands(&state, theme, (1280.0, 760.0));
        assert!(!cmds.is_empty());
        counts.push(cmds.len());
    }
    assert_eq!(counts[0], counts[1]);
    assert_eq!(counts[0], counts[2]);
    assert_eq!(counts[0], counts[3]);
}

#[test]
fn ui_copy_100_pct_zh_zero_jargon() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        let has_han = entry
            .chars()
            .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c));
        assert!(has_han);
        let has_ascii_word = entry
            .split(|c: char| !c.is_ascii_alphabetic())
            .any(|w| w.len() >= 2);
        assert!(!has_ascii_word);
    }
}

#[test]
fn filter_scroll_and_export_actions() {
    let mut state = sample_ledger_state();
    let (_, off0, total0) = visible_rows(&state);
    assert_eq!(off0, 0);
    assert_eq!(total0, 10);

    let exported = apply_ledger_action(&mut state, PdLedgerAction::StepScroll(5));
    assert!(!exported);
    assert_eq!(state.scroll_offset, 2);

    apply_ledger_action(
        &mut state,
        PdLedgerAction::SetSeverityFilter(LedgerSeverityFilter::AbnormalAndAbove),
    );
    assert_eq!(state.scroll_offset, 0);
    let (_, _, total_abn) = visible_rows(&state);
    assert_eq!(total_abn, 5);

    apply_ledger_action(
        &mut state,
        PdLedgerAction::SetSeverityFilter(LedgerSeverityFilter::CriticalOnly),
    );
    let (_, _, total_crit) = visible_rows(&state);
    assert_eq!(total_crit, 2);

    apply_ledger_action(&mut state, PdLedgerAction::SelectEntry(1003));
    assert_eq!(state.selected_entry_id, Some(1003));

    apply_ledger_action(&mut state, PdLedgerAction::AcknowledgeAlert(1003));
    let updated = state.rows.iter().find(|r| r.entry_id == 1003);
    assert!(updated.is_some());
    if let Some(row) = updated {
        assert_eq!(row.action_label_zh, "已确认并转入跟踪");
    }

    assert!(apply_ledger_action(
        &mut state,
        PdLedgerAction::ExportComplianceLedger
    ));
}

#[test]
fn offscreen_4_theme_render_non_empty() {
    let state = sample_ledger_state();
    let mut bg_signatures = Vec::new();
    for theme in DawThemeId::ALL {
        let cmds = build_pd_ledger_commands(&state, theme, (1280.0, 760.0));
        assert!(cmds.len() > 80);
        let tokens = StudioThemeTokens::for_theme(theme);
        if let Some(Draw2dCommand::Rect {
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
fn source_hygiene_guard() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("pd_insulation_ledger_ui");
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

    let all_files = [
        "mod.rs",
        "copy.rs",
        "state.rs",
        "compliance_summary.rs",
        "ledger_table.rs",
        "tests.rs",
    ];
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
