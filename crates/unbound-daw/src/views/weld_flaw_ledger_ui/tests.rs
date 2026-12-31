use std::fs;
use std::path::Path;

use crate::views::studio_theme::DawThemeId;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{COPY_EMPTY_LEDGER, UI_COPY_CATALOG};
use super::render::render_weld_flaw_ledger_view;
use super::state::{
    ULTRANDT_COMBINED_MAX_DRAW_COMMANDS, WELD_FLAW_LEDGER_MAX_DRAW_COMMANDS,
    WeldFlawLedgerViewState, WeldFlawRowVm, WeldLedgerFilter, WeldLedgerViewport,
};

fn sample_row(idx: usize) -> WeldFlawRowVm {
    let bucket = idx % 3;
    let (kind_label_zh, verdict_label_zh, review_label_zh, rejected, rel_db) = match bucket {
        0 => ("气孔集群", "合格放行", "已签认", false, -6.4),
        1 => ("夹渣显示", "仅作记录", "待复核", false, -1.8),
        _ => ("坡口未熔合", "超标返修", "退回复检", true, 3.2),
    };
    WeldFlawRowVm {
        indication_id: (idx + 1) as u64,
        weld_seam_id: format!("环焊缝-{:02}", (idx % 12) + 1),
        kind_label_zh: kind_label_zh.to_string(),
        depth_mm: 4.5 + (idx % 18) as f32 * 0.9,
        length_mm: 6.0 + (idx % 15) as f32 * 1.4,
        relative_db_to_dac: rel_db,
        verdict_label_zh: verdict_label_zh.to_string(),
        review_label_zh: review_label_zh.to_string(),
        rejected,
    }
}

fn sample_state(row_count: usize, filter: WeldLedgerFilter) -> WeldFlawLedgerViewState {
    let mut rows = Vec::with_capacity(row_count);
    let mut pass_count = 0usize;
    let mut record_count = 0usize;
    let mut reject_count = 0usize;
    for idx in 0..row_count {
        let row = sample_row(idx);
        match idx % 3 {
            0 => pass_count = pass_count.saturating_add(1),
            1 => record_count = record_count.saturating_add(1),
            _ => reject_count = reject_count.saturating_add(1),
        }
        rows.push(row);
    }
    WeldFlawLedgerViewState {
        work_order_code: "检验单-2026-0817".to_string(),
        standard_label_zh: "相控阵验收二级".to_string(),
        filter,
        selected_indication_id: if row_count > 0 { Some(3) } else { None },
        pass_count,
        record_count,
        reject_count,
        checksum_hex: "0x9A4F2C81E5B70D33".to_string(),
        rows,
    }
}

fn module_dir() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("weld_flaw_ledger_ui")
}

#[test]
fn four_themes_render_parity() {
    let state = sample_state(12, WeldLedgerFilter::All);
    let viewport = WeldLedgerViewport::default();
    let mut baseline_count: Option<usize> = None;
    let mut baseline_rows: Option<usize> = None;
    let mut first_fills = Vec::new();

    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_weld_flaw_ledger_view(&state, viewport, theme);
        assert!(!cmds.is_empty());
        assert!(stats.within_budget);
        assert_eq!(cmds.len(), stats.total_commands);
        assert!(stats.total_commands <= WELD_FLAW_LEDGER_MAX_DRAW_COMMANDS);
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
fn max_ledger_rows_budget_cap() {
    let heavy_state = sample_state(256, WeldLedgerFilter::All);
    let tall_viewport = WeldLedgerViewport {
        width: 1440.0,
        height: 2400.0,
    };
    let (cmds, stats) = render_weld_flaw_ledger_view(&heavy_state, tall_viewport, DawThemeId::Dark);
    assert!(stats.within_budget);
    assert_eq!(cmds.len(), stats.total_commands);
    assert!(stats.total_commands <= WELD_FLAW_LEDGER_MAX_DRAW_COMMANDS);
    assert!(stats.rows_rendered > 0);
}

#[test]
fn combined_w4_w5_budget_cap() {
    let w4_budget: usize = 1150;
    assert_eq!(WELD_FLAW_LEDGER_MAX_DRAW_COMMANDS, 950);
    assert_eq!(ULTRANDT_COMBINED_MAX_DRAW_COMMANDS, 2100);
    assert!(w4_budget + WELD_FLAW_LEDGER_MAX_DRAW_COMMANDS <= ULTRANDT_COMBINED_MAX_DRAW_COMMANDS);
    assert!(ULTRANDT_COMBINED_MAX_DRAW_COMMANDS <= 2400);

    let heavy_state = sample_state(120, WeldLedgerFilter::All);
    let tall_viewport = WeldLedgerViewport {
        width: 1440.0,
        height: 2400.0,
    };
    let (cmds, stats) = render_weld_flaw_ledger_view(&heavy_state, tall_viewport, DawThemeId::Dark);
    assert!(stats.within_budget);
    assert!(cmds.len() <= WELD_FLAW_LEDGER_MAX_DRAW_COMMANDS);
    assert!(w4_budget + cmds.len() <= ULTRANDT_COMBINED_MAX_DRAW_COMMANDS);
}

#[test]
fn empty_ledger_zh_copy() {
    let state = sample_state(0, WeldLedgerFilter::RejectedOnly);
    let viewport = WeldLedgerViewport::default();
    let (cmds, stats) = render_weld_flaw_ledger_view(&state, viewport, DawThemeId::Light);

    assert!(!cmds.is_empty());
    assert_eq!(stats.rows_rendered, 0);
    assert!(stats.within_budget);

    let mut found_empty = false;
    for cmd in &cmds {
        let dbg = format!("{cmd:?}");
        if dbg.contains(COPY_EMPTY_LEDGER) {
            found_empty = true;
            break;
        }
    }
    assert!(found_empty);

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

    let state = sample_state(6, WeldLedgerFilter::All);
    let viewport = WeldLedgerViewport::default();
    let (cmds, _) = render_weld_flaw_ledger_view(&state, viewport, DawThemeId::Dark);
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
fn filter_modes_and_degenerate_viewport() {
    let state = sample_state(9, WeldLedgerFilter::RejectedOnly);
    let (rej_cmds, rej_stats) =
        render_weld_flaw_ledger_view(&state, WeldLedgerViewport::default(), DawThemeId::Dark);
    assert!(!rej_cmds.is_empty());
    assert_eq!(rej_stats.rows_rendered, 3);
    assert!(rej_stats.within_budget);

    let bad_viewports = [
        WeldLedgerViewport {
            width: 0.0,
            height: 760.0,
        },
        WeldLedgerViewport {
            width: 1280.0,
            height: -20.0,
        },
        WeldLedgerViewport {
            width: f32::NAN,
            height: 760.0,
        },
    ];
    for vp in bad_viewports {
        let (cmds, stats) = render_weld_flaw_ledger_view(&state, vp, DawThemeId::Dark);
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
