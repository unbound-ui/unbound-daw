use std::fs;
use std::path::Path;

use crate::views::studio_theme::DawThemeId;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{COPY_EMPTY_PATCHES, UI_COPY_CATALOG};
use super::render::render_acoustic_retrofit_ledger_view;
use super::state::{
    ACOUSTIC_RETROFIT_LEDGER_MAX_DRAW_COMMANDS, ARCHACOUSTIC_COMBINED_MAX_DRAW_COMMANDS,
    AcousticRetrofitLedgerViewState, LedgerGradeBadge, RetrofitLedgerViewport, RetrofitPatchRowVm,
};

fn sample_patch(idx: usize) -> RetrofitPatchRowVm {
    let surfaces = [
        "侧墙中后部反射区",
        "观众席后墙主立面",
        "顶棚扩散吊挂区",
        "楼座栏板下沿",
        "舞台上空反声板侧翼",
        "前区低频陷阱角部",
    ];
    let materials = [
        "微穿孔木质吸声板",
        "聚酯纤维吸声棉",
        "空间悬挂吸声体",
        "槽木共振吸声体",
        "宽频膜式低频陷阱",
        "矿棉声学扩散复合板",
    ];
    let area = 36.0 + (idx % 9) as f32 * 14.5;
    let unit_cost = 240.0 + (idx % 6) as f32 * 95.0;
    RetrofitPatchRowVm {
        patch_id: (idx + 1) as u32,
        surface_label: surfaces[idx % surfaces.len()].to_string(),
        material_label: materials[idx % materials.len()].to_string(),
        area_m2: area,
        subtotal_cny: area * unit_cost,
    }
}

fn sample_state(row_count: usize, grade: LedgerGradeBadge) -> AcousticRetrofitLedgerViewState {
    let mut rows = Vec::with_capacity(row_count);
    let mut total_area = 0.0_f32;
    let mut total_budget = 0.0_f32;
    for idx in 0..row_count {
        let row = sample_patch(idx);
        total_area += row.area_m2;
        total_budget += row.subtotal_cny;
        rows.push(row);
    }
    AcousticRetrofitLedgerViewState {
        project_title: "星海交响音乐厅混响声学改造一期".to_string(),
        standard_label: "交响音乐厅标准".to_string(),
        formula_label: "艾润混响公式".to_string(),
        baseline_rt60_s: [2.72, 2.54, 2.41, 2.36, 2.18, 1.92],
        projected_rt60_s: [2.16, 1.98, 1.94, 1.91, 1.74, 1.52],
        target_min_rt60_s: [1.80, 1.70, 1.70, 1.70, 1.50, 1.30],
        target_max_rt60_s: [2.40, 2.20, 2.10, 2.10, 1.90, 1.70],
        baseline_sti: 0.54,
        projected_sti: 0.67,
        total_area_m2: total_area,
        total_budget_cny: total_budget,
        overall_grade: grade,
        rows,
    }
}

fn module_dir() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("acoustic_retrofit_ledger_ui")
}

#[test]
fn four_themes_render_parity() {
    let state = sample_state(10, LedgerGradeBadge::Pass);
    let viewport = RetrofitLedgerViewport::default();
    let mut baseline_count: Option<usize> = None;
    let mut baseline_rows: Option<usize> = None;
    let mut first_fills = Vec::new();

    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_acoustic_retrofit_ledger_view(&state, viewport, theme);
        assert!(!cmds.is_empty());
        assert!(stats.within_budget);
        assert_eq!(cmds.len(), stats.total_commands);
        assert!(stats.total_commands <= ACOUSTIC_RETROFIT_LEDGER_MAX_DRAW_COMMANDS);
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
fn max_32_patches_ledger_budget_cap() {
    let heavy_state = sample_state(32, LedgerGradeBadge::Marginal);
    let tall_viewport = RetrofitLedgerViewport {
        width: 1280.0,
        height: 1440.0,
    };
    let (cmds, stats) =
        render_acoustic_retrofit_ledger_view(&heavy_state, tall_viewport, DawThemeId::Dark);
    assert!(stats.within_budget);
    assert_eq!(cmds.len(), stats.total_commands);
    assert_eq!(stats.rows_rendered, 32);
    assert!(stats.total_commands <= ACOUSTIC_RETROFIT_LEDGER_MAX_DRAW_COMMANDS);
}

#[test]
fn combined_w4_w5_budget_cap() {
    let w4_budget: usize = 1150;
    assert_eq!(ACOUSTIC_RETROFIT_LEDGER_MAX_DRAW_COMMANDS, 950);
    assert_eq!(ARCHACOUSTIC_COMBINED_MAX_DRAW_COMMANDS, 2100);
    assert!(
        w4_budget + ACOUSTIC_RETROFIT_LEDGER_MAX_DRAW_COMMANDS
            <= ARCHACOUSTIC_COMBINED_MAX_DRAW_COMMANDS
    );
    assert!(ARCHACOUSTIC_COMBINED_MAX_DRAW_COMMANDS <= 2400);

    let heavy_state = sample_state(32, LedgerGradeBadge::Fail);
    let tall_viewport = RetrofitLedgerViewport {
        width: 1280.0,
        height: 1440.0,
    };
    let (cmds, stats) =
        render_acoustic_retrofit_ledger_view(&heavy_state, tall_viewport, DawThemeId::Dark);
    assert!(stats.within_budget);
    assert!(cmds.len() <= ACOUSTIC_RETROFIT_LEDGER_MAX_DRAW_COMMANDS);
    assert!(w4_budget + cmds.len() <= ARCHACOUSTIC_COMBINED_MAX_DRAW_COMMANDS);
}

#[test]
fn empty_patches_zh_copy() {
    let state = sample_state(0, LedgerGradeBadge::Pass);
    let viewport = RetrofitLedgerViewport::default();
    let (cmds, stats) = render_acoustic_retrofit_ledger_view(&state, viewport, DawThemeId::Light);

    assert!(!cmds.is_empty());
    assert_eq!(stats.rows_rendered, 0);
    assert!(stats.within_budget);

    let found_empty = cmds
        .iter()
        .any(|cmd| format!("{cmd:?}").contains(COPY_EMPTY_PATCHES));
    assert!(found_empty);
}

#[test]
fn ui_copy_pure_zh_guard() {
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

    let state = sample_state(6, LedgerGradeBadge::Pass);
    let viewport = RetrofitLedgerViewport::default();
    let (cmds, _) = render_acoustic_retrofit_ledger_view(&state, viewport, DawThemeId::Dark);
    let found_token_none = cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Circle { stroke, .. } => *stroke == Draw2dColor::Token(Token::NONE),
        _ => false,
    });
    assert!(found_token_none);
}

#[test]
fn degenerate_viewport_guard() {
    let state = sample_state(4, LedgerGradeBadge::Pass);
    let bad_viewports = [
        RetrofitLedgerViewport {
            width: 0.0,
            height: 760.0,
        },
        RetrofitLedgerViewport {
            width: 1280.0,
            height: -10.0,
        },
        RetrofitLedgerViewport {
            width: f32::NAN,
            height: 760.0,
        },
    ];
    for vp in bad_viewports {
        let (cmds, stats) = render_acoustic_retrofit_ledger_view(&state, vp, DawThemeId::Dark);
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
