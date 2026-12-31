use crate::views::studio_theme::DawThemeId;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    COPY_AUDIT_DESC_ERR, COPY_AUDIT_DESC_OK, COPY_BUCKET_ABORT, COPY_BUCKET_EARLY,
    COPY_BUCKET_NOMINAL, COPY_BUCKET_OVERPOLISH, COPY_COMBINED_LIMIT_LABEL, COPY_FOOTER_BUDGET_OK,
    COPY_FOOTER_BUDGET_OVER, COPY_FOOTER_RENDERED, COPY_KPI_AUDIT_STATE, COPY_KPI_SCRATCH_HOLD,
    COPY_KPI_TOTAL_WAFERS, COPY_KPI_YIELD_RATE, COPY_LOT_EMPTY, COPY_LOT_PREFIX,
    COPY_SECTION_DELTA_DIST, COPY_SECTION_LEDGER, COPY_SECTION_SEMI_BAR, COPY_SECTION_SUMMARY,
    COPY_THEME_DARK, COPY_THEME_HC, COPY_THEME_LIGHT, COPY_THEME_WARM, COPY_UNIT_COUNT,
    COPY_UNIT_MS, COPY_UNIT_WAFER,
};
use super::{
    CMP_COMBINED_MAX_DRAW_COMMANDS, CMP_HOST_DRAW_LIMIT, CMP_LEDGER_MAX_DRAW_COMMANDS,
    CmpDispositionFilter, CmpSemiStateKind, CmpWaferDispositionKind, CmpWaferRow,
    CmpYieldLedgerViewState, MAX_RENDER_ROWS, UI_COPY_CATALOG, render_cmp_yield_ledger_view,
};

fn build_fixture_state(row_count: usize, checksum_valid: bool) -> CmpYieldLedgerViewState {
    let semi_states = [
        CmpSemiStateKind::Productive,
        CmpSemiStateKind::Standby,
        CmpSemiStateKind::Engineering,
        CmpSemiStateKind::ScheduledDown,
        CmpSemiStateKind::UnscheduledDown,
        CmpSemiStateKind::NonScheduled,
    ];
    let dispositions = [
        CmpWaferDispositionKind::Pass,
        CmpWaferDispositionKind::Pass,
        CmpWaferDispositionKind::ReworkPolish,
        CmpWaferDispositionKind::OpticalInspectHold,
        CmpWaferDispositionKind::Scrap,
    ];
    let deltas = [-180, -45, 20, 85, 210, 410];
    let mut rows = Vec::with_capacity(row_count);
    for idx in 0..row_count {
        let disp = dispositions[idx % dispositions.len()];
        let scratches = match disp {
            CmpWaferDispositionKind::Pass => 0,
            CmpWaferDispositionKind::ReworkPolish => 1,
            CmpWaferDispositionKind::OpticalInspectHold => 2,
            CmpWaferDispositionKind::Scrap => 4,
        };
        rows.push(CmpWaferRow {
            wafer_code_zh: format!("晶圆甲{:03}号", idx + 1),
            scratch_events: scratches,
            endpoint_delta_ms: deltas[idx % deltas.len()],
            semi_state: semi_states[idx % semi_states.len()],
            disposition: disp,
        });
    }
    CmpYieldLedgerViewState {
        lot_label_zh: String::from("三百毫米铜互连抛光三号机台"),
        total_wafers: row_count,
        checksum_valid,
        active_filter: CmpDispositionFilter::AllWafers,
        semi_state_minutes: [420, 85, 40, 35, 25, 15],
        rows,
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

fn assert_commands_in_bounds(cmds: &[Draw2dCommand], max_w: f32, max_h: f32) {
    let eps = 0.01;
    for cmd in cmds {
        match cmd {
            Draw2dCommand::Rect { rect, .. }
            | Draw2dCommand::RoundedRect { rect, .. }
            | Draw2dCommand::Text { bounds: rect, .. } => {
                assert!(rect.origin.x.is_finite());
                assert!(rect.origin.y.is_finite());
                assert!(rect.width().is_finite());
                assert!(rect.height().is_finite());
                assert!(rect.origin.x >= -eps);
                assert!(rect.origin.y >= -eps);
                assert!(rect.width() >= 0.0);
                assert!(rect.height() >= 0.0);
                assert!(rect.origin.x + rect.width() <= max_w + eps);
                assert!(rect.origin.y + rect.height() <= max_h + eps);
            }
            Draw2dCommand::Circle { center, radius, .. } => {
                assert!(center.x.is_finite());
                assert!(center.y.is_finite());
                assert!(radius.is_finite());
                assert!(center.x >= -eps && center.x <= max_w + eps);
                assert!(center.y >= -eps && center.y <= max_h + eps);
            }
            Draw2dCommand::Line { start, end, .. } => {
                assert!(start.x.is_finite() && start.y.is_finite());
                assert!(end.x.is_finite() && end.y.is_finite());
                assert!(start.x >= -eps && start.x <= max_w + eps);
                assert!(end.x >= -eps && end.x <= max_w + eps);
                assert!(start.y >= -eps && start.y <= max_h + eps);
                assert!(end.y >= -eps && end.y <= max_h + eps);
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
        let (cmds, count) = render_cmp_yield_ledger_view(&state, 1280.0, 760.0, theme);
        assert!(!cmds.is_empty());
        assert_eq!(cmds.len(), count);
        assert!(count <= CMP_LEDGER_MAX_DRAW_COMMANDS);
        assert_commands_in_bounds(&cmds, 1280.0, 760.0);
        println!("CMPWAFER_W5_THEME_{theme:?}_24={count}");
        counts.push(count);
    }
    assert_eq!(counts[0], counts[1]);
    assert_eq!(counts[0], counts[2]);
    assert_eq!(counts[0], counts[3]);
}

#[test]
fn draw2d_within_950_full_load() {
    let state = build_fixture_state(64, true);
    let (cmds, count) = render_cmp_yield_ledger_view(&state, 1280.0, 760.0, DawThemeId::Dark);
    assert!(!cmds.is_empty());
    assert_eq!(cmds.len(), count);
    assert_eq!(CMP_LEDGER_MAX_DRAW_COMMANDS, 950);
    assert_eq!(MAX_RENDER_ROWS, 20);
    assert!(count <= CMP_LEDGER_MAX_DRAW_COMMANDS);
    assert_commands_in_bounds(&cmds, 1280.0, 760.0);
    println!("CMPWAFER_W5_FULL_LOAD_64={count}");
}

#[test]
fn combined_budget_under_2400() {
    let w4_budget_limit = 1150usize;
    let state = build_fixture_state(64, true);
    let (_, count) = render_cmp_yield_ledger_view(&state, 1280.0, 760.0, DawThemeId::Dark);
    assert_eq!(CMP_COMBINED_MAX_DRAW_COMMANDS, 2100);
    assert_eq!(CMP_HOST_DRAW_LIMIT, 2400);
    assert!(w4_budget_limit + count <= CMP_COMBINED_MAX_DRAW_COMMANDS);
    const {
        assert!(CMP_COMBINED_MAX_DRAW_COMMANDS <= CMP_HOST_DRAW_LIMIT);
    }
}

#[test]
fn no_rgba_token_none_only() {
    let state = build_fixture_state(32, false);
    for theme in DawThemeId::ALL {
        let (cmds, count) = render_cmp_yield_ledger_view(&state, 1280.0, 760.0, theme);
        assert_eq!(cmds.len(), count);
        assert_command_colors_token_only(&cmds);
    }
}

#[test]
fn ui_copy_catalog_pure_zh() {
    assert_eq!(UI_COPY_CATALOG.len(), 23);
    for (k, v) in UI_COPY_CATALOG {
        assert!(!k.is_empty());
        assert!(!v.is_empty());
        assert!(v.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
        assert!(!v.chars().any(|c| c.is_ascii_alphabetic()));
    }
    let extra_copy = [
        COPY_THEME_DARK,
        COPY_THEME_LIGHT,
        COPY_THEME_WARM,
        COPY_THEME_HC,
        COPY_LOT_PREFIX,
        COPY_LOT_EMPTY,
        COPY_KPI_TOTAL_WAFERS,
        COPY_KPI_YIELD_RATE,
        COPY_KPI_SCRATCH_HOLD,
        COPY_KPI_AUDIT_STATE,
        COPY_UNIT_WAFER,
        COPY_UNIT_COUNT,
        COPY_UNIT_MS,
        COPY_SECTION_LEDGER,
        COPY_SECTION_SEMI_BAR,
        COPY_SECTION_DELTA_DIST,
        COPY_SECTION_SUMMARY,
        COPY_BUCKET_EARLY,
        COPY_BUCKET_NOMINAL,
        COPY_BUCKET_OVERPOLISH,
        COPY_BUCKET_ABORT,
        COPY_AUDIT_DESC_OK,
        COPY_AUDIT_DESC_ERR,
        COPY_FOOTER_RENDERED,
        COPY_FOOTER_BUDGET_OK,
        COPY_FOOTER_BUDGET_OVER,
        COPY_COMBINED_LIMIT_LABEL,
    ];
    for text in extra_copy {
        assert!(!text.is_empty());
        assert!(text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
        assert!(!text.chars().any(|c| c.is_ascii_alphabetic()));
    }
}

#[test]
fn empty_and_extreme_bounds_safe() {
    let empty_state = build_fixture_state(0, true);
    let (cmds, count) =
        render_cmp_yield_ledger_view(&empty_state, 1280.0, 760.0, DawThemeId::Light);
    assert_eq!(cmds.len(), count);
    assert!(count <= CMP_LEDGER_MAX_DRAW_COMMANDS);
    assert_commands_in_bounds(&cmds, 1280.0, 760.0);
    println!("CMPWAFER_W5_EMPTY_0={count}");
    let has_empty = cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text == "当前筛选条件下无晶圆良率处置记录",
        _ => false,
    });
    assert!(has_empty);

    let full_state = build_fixture_state(64, false);
    let (fallback_cmds, fallback_count) =
        render_cmp_yield_ledger_view(&full_state, f32::NAN, -100.0, DawThemeId::Dark);
    assert_eq!(fallback_cmds.len(), fallback_count);
    assert!(fallback_count <= CMP_LEDGER_MAX_DRAW_COMMANDS);
    assert_commands_in_bounds(&fallback_cmds, 1280.0, 760.0);

    let (compact_cmds, compact_count) =
        render_cmp_yield_ledger_view(&full_state, 640.0, 420.0, DawThemeId::HighContrast);
    assert_eq!(compact_cmds.len(), compact_count);
    assert!(compact_count <= CMP_LEDGER_MAX_DRAW_COMMANDS);
    assert_commands_in_bounds(&compact_cmds, 640.0, 420.0);
}

#[test]
fn audit_and_semi_state_badges_zh() {
    let state_ok = build_fixture_state(12, true);
    let (cmds_ok, _) =
        render_cmp_yield_ledger_view(&state_ok, 1280.0, 760.0, DawThemeId::WarmAnalog);
    assert!(cmds_ok.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text == "台账校验一致",
        _ => false,
    }));
    assert!(cmds_ok.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text.contains("生产运行"),
        _ => false,
    }));

    let state_err = build_fixture_state(12, false);
    let (cmds_err, _) =
        render_cmp_yield_ledger_view(&state_err, 1280.0, 760.0, DawThemeId::HighContrast);
    assert!(cmds_err.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text == "台账校验异常",
        _ => false,
    }));
}

#[test]
fn source_hygiene_guard() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("cmp_yield_ledger_ui");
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
