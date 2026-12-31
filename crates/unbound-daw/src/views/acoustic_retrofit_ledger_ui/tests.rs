use crate::views::studio_theme::DawThemeId;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::{
    ACOUSTIC_RETROFIT_LEDGER_MAX_DRAW_COMMANDS, ARCHACOUSTIC_COMBINED_MAX_DRAW_COMMANDS,
    AcousticRetrofitLedgerViewState, LedgerGradeBadge, RetrofitLedgerViewport, RetrofitPatchRowVm,
    UI_COPY_CATALOG, render_acoustic_retrofit_ledger_view,
};

fn build_fixture_state(row_count: usize) -> AcousticRetrofitLedgerViewState {
    let zones = [
        "侧墙中前段",
        "后墙二层挑台",
        "池座顶部反声板",
        "舞台后墙上部",
        "楼座底部吊顶",
        "侧墙吸声帘幕",
        "管风琴侧翼墙",
        "入口声闸内壁",
    ];
    let materials = [
        "微穿孔木质吸声板",
        "高密度聚酯纤维棉",
        "槽木共振吸声体",
        "空间悬挂吸声体",
        "穿孔石膏复合板",
        "宽频带膜式低频陷阱",
    ];
    let mut rows = Vec::with_capacity(row_count);
    let mut total_area_m2 = 0.0_f32;
    let mut total_budget_cny = 0.0_f32;
    for idx in 0..row_count {
        let area_m2 = 24.0 + (idx % 7) as f32 * 8.5;
        let unit_cost = 320.0 + (idx % 5) as f32 * 95.0;
        let subtotal_cny = area_m2 * unit_cost;
        total_area_m2 += area_m2;
        total_budget_cny += subtotal_cny;
        rows.push(RetrofitPatchRowVm {
            patch_id: (idx + 1) as u32,
            surface_label: String::from(zones[idx % zones.len()]),
            material_label: String::from(materials[idx % materials.len()]),
            area_m2,
            subtotal_cny,
        });
    }
    AcousticRetrofitLedgerViewState {
        project_title: String::from("国家大剧院音乐厅声学改造二期方案"),
        standard_label: String::from("交响音乐厅标准"),
        formula_label: String::from("伊林混响公式"),
        baseline_rt60_s: [2.62, 2.48, 2.34, 2.28, 2.02, 1.74],
        projected_rt60_s: [2.14, 2.02, 1.92, 1.88, 1.66, 1.44],
        target_min_rt60_s: [1.80, 1.70, 1.70, 1.70, 1.50, 1.30],
        target_max_rt60_s: [2.40, 2.20, 2.10, 2.10, 1.90, 1.70],
        baseline_sti: 0.53,
        projected_sti: 0.64,
        total_area_m2,
        total_budget_cny,
        overall_grade: LedgerGradeBadge::Pass,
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

#[test]
fn four_themes_render_parity() {
    let state = build_fixture_state(16);
    let viewport = RetrofitLedgerViewport {
        width: 1280.0,
        height: 760.0,
    };
    let mut counts = Vec::new();
    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_acoustic_retrofit_ledger_view(&state, viewport, theme);
        assert!(!cmds.is_empty());
        assert_eq!(cmds.len(), stats.total_commands);
        assert_eq!(stats.rows_rendered, 16);
        assert!(stats.within_budget);
        assert!(stats.total_commands <= ACOUSTIC_RETROFIT_LEDGER_MAX_DRAW_COMMANDS);
        counts.push(stats.total_commands);
    }
    assert_eq!(counts[0], counts[1]);
    assert_eq!(counts[0], counts[2]);
    assert_eq!(counts[0], counts[3]);
}

#[test]
fn max_32_patches_ledger_budget_cap() {
    let state = build_fixture_state(32);
    let viewport = RetrofitLedgerViewport {
        width: 1280.0,
        height: 760.0,
    };
    let (cmds, stats) = render_acoustic_retrofit_ledger_view(&state, viewport, DawThemeId::Dark);
    assert!(!cmds.is_empty());
    assert_eq!(cmds.len(), stats.total_commands);
    assert_eq!(stats.rows_rendered, 32);
    assert!(stats.within_budget);
    assert!(stats.total_commands <= ACOUSTIC_RETROFIT_LEDGER_MAX_DRAW_COMMANDS);
    assert_eq!(ACOUSTIC_RETROFIT_LEDGER_MAX_DRAW_COMMANDS, 950);
}

#[test]
fn combined_w4_w5_budget_cap() {
    let w4_budget_limit = 1150usize;
    let state = build_fixture_state(32);
    let viewport = RetrofitLedgerViewport {
        width: 1280.0,
        height: 760.0,
    };
    let (_, stats) = render_acoustic_retrofit_ledger_view(&state, viewport, DawThemeId::Dark);
    assert_eq!(ARCHACOUSTIC_COMBINED_MAX_DRAW_COMMANDS, 2100);
    assert!(w4_budget_limit + stats.total_commands <= ARCHACOUSTIC_COMBINED_MAX_DRAW_COMMANDS);
    assert!(ARCHACOUSTIC_COMBINED_MAX_DRAW_COMMANDS <= 2400);
}

#[test]
fn empty_patches_zh_copy() {
    let mut state = build_fixture_state(0);
    state.total_area_m2 = 0.0;
    state.total_budget_cny = 0.0;
    state.overall_grade = LedgerGradeBadge::Marginal;
    let viewport = RetrofitLedgerViewport {
        width: 1280.0,
        height: 760.0,
    };
    let (cmds, stats) = render_acoustic_retrofit_ledger_view(&state, viewport, DawThemeId::Dark);
    assert_eq!(stats.rows_rendered, 0);
    assert!(stats.within_budget);
    let has_empty_copy = cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text == "当前尚未添加吸声改造方案条目",
        _ => false,
    });
    assert!(has_empty_copy);
}

#[test]
fn no_rgba_token_only() {
    let state = build_fixture_state(32);
    let viewport = RetrofitLedgerViewport {
        width: 1280.0,
        height: 760.0,
    };
    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_acoustic_retrofit_ledger_view(&state, viewport, theme);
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
        .join("acoustic_retrofit_ledger_ui");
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
