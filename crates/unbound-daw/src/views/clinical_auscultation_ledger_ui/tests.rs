use std::fs;
use std::path::Path;

use crate::views::studio_theme::DawThemeId;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{COPY_EMPTY_ROWS, UI_COPY_CATALOG};
use super::render::render_clinical_auscultation_ledger_view;
use super::state::{
    CARDIOPULM_COMBINED_MAX_DRAW_COMMANDS, CLINICAL_LEDGER_MAX_DRAW_COMMANDS,
    ClinicalAuscultationLedgerViewState, ClinicalLedgerFilter, ClinicalLedgerRowVm,
    ClinicalLedgerViewport,
};

fn sample_row(idx: usize) -> ClinicalLedgerRowVm {
    let sites = [
        "主动脉瓣听诊区",
        "肺动脉瓣听诊区",
        "三尖瓣听诊区",
        "二尖瓣心尖区",
        "左上肺叶听诊区",
        "右上肺叶听诊区",
        "左下肺叶背侧区",
        "右下肺叶背侧区",
    ];
    let site_label_zh = sites[idx % sites.len()].to_string();
    let (murmur_ratio, wheeze_duty_pct, crackle_count, severity_label_zh, needs_review) =
        match idx % 4 {
            0 => (0.042, 0.0, 0.0, "正常参考", false),
            1 => (0.185, 4.5, 0.8, "边缘复采", true),
            2 => (0.075, 24.8, 3.6, "临床复核", true),
            _ => (0.312, 18.2, 5.4, "优先预警", true),
        };
    ClinicalLedgerRowVm {
        observation_id: (idx + 1) as u64,
        site_label_zh,
        murmur_ratio,
        wheeze_duty_pct,
        crackle_count,
        severity_label_zh: severity_label_zh.to_string(),
        needs_review,
    }
}

fn sample_state(
    row_count: usize,
    filter: ClinicalLedgerFilter,
) -> ClinicalAuscultationLedgerViewState {
    let mut rows = Vec::with_capacity(row_count);
    for idx in 0..row_count {
        rows.push(sample_row(idx));
    }
    ClinicalAuscultationLedgerViewState {
        archive_case_id: "病例归档-2026-1231".to_string(),
        filter,
        selected_observation_id: if row_count > 0 { Some(3) } else { None },
        checksum_hex: "0x7C4E91A2B5F80D63".to_string(),
        rows,
    }
}

fn module_dir() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("clinical_auscultation_ledger_ui")
}

#[test]
fn four_themes_render_parity() {
    let state = sample_state(12, ClinicalLedgerFilter::AllSites);
    let viewport = ClinicalLedgerViewport::default();
    let mut baseline_count: Option<usize> = None;
    let mut baseline_rows: Option<usize> = None;
    let mut first_fills = Vec::new();

    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_clinical_auscultation_ledger_view(&state, viewport, theme);
        assert!(!cmds.is_empty());
        assert!(stats.within_budget);
        assert_eq!(cmds.len(), stats.total_commands);
        assert!(stats.total_commands <= CLINICAL_LEDGER_MAX_DRAW_COMMANDS);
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
    let heavy_state = sample_state(256, ClinicalLedgerFilter::AllSites);
    let tall_viewport = ClinicalLedgerViewport {
        width: 1440.0,
        height: 2400.0,
    };
    let (cmds, stats) =
        render_clinical_auscultation_ledger_view(&heavy_state, tall_viewport, DawThemeId::Dark);
    assert!(stats.within_budget);
    assert_eq!(cmds.len(), stats.total_commands);
    assert!(stats.total_commands <= CLINICAL_LEDGER_MAX_DRAW_COMMANDS);
    assert!(stats.rows_rendered > 0);
}

#[test]
fn combined_w4_w5_budget_cap() {
    let w4_budget: usize = 1150;
    assert_eq!(CLINICAL_LEDGER_MAX_DRAW_COMMANDS, 950);
    assert_eq!(CARDIOPULM_COMBINED_MAX_DRAW_COMMANDS, 2100);
    assert!(w4_budget + CLINICAL_LEDGER_MAX_DRAW_COMMANDS <= CARDIOPULM_COMBINED_MAX_DRAW_COMMANDS);
    assert!(CARDIOPULM_COMBINED_MAX_DRAW_COMMANDS <= 2400);

    let heavy_state = sample_state(120, ClinicalLedgerFilter::AllSites);
    let tall_viewport = ClinicalLedgerViewport {
        width: 1440.0,
        height: 2400.0,
    };
    let (cmds, stats) =
        render_clinical_auscultation_ledger_view(&heavy_state, tall_viewport, DawThemeId::Dark);
    assert!(stats.within_budget);
    assert!(cmds.len() <= CLINICAL_LEDGER_MAX_DRAW_COMMANDS);
    assert!(w4_budget + cmds.len() <= CARDIOPULM_COMBINED_MAX_DRAW_COMMANDS);
}

#[test]
fn empty_rows_zh_copy() {
    let state = sample_state(0, ClinicalLedgerFilter::AbnormalOnly);
    let viewport = ClinicalLedgerViewport::default();
    let (cmds, stats) =
        render_clinical_auscultation_ledger_view(&state, viewport, DawThemeId::Light);

    assert!(!cmds.is_empty());
    assert_eq!(stats.rows_rendered, 0);
    assert!(stats.within_budget);

    let mut found_empty = false;
    for cmd in &cmds {
        let dbg = format!("{cmd:?}");
        if dbg.contains(COPY_EMPTY_ROWS) {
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

    let state = sample_state(8, ClinicalLedgerFilter::AllSites);
    let viewport = ClinicalLedgerViewport::default();
    let (cmds, _) = render_clinical_auscultation_ledger_view(&state, viewport, DawThemeId::Dark);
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
    let normal_state = sample_state(12, ClinicalLedgerFilter::NormalOnly);
    let (normal_cmds, normal_stats) = render_clinical_auscultation_ledger_view(
        &normal_state,
        ClinicalLedgerViewport::default(),
        DawThemeId::Dark,
    );
    assert!(!normal_cmds.is_empty());
    assert_eq!(normal_stats.rows_rendered, 3);
    assert!(normal_stats.within_budget);

    let abnormal_state = sample_state(12, ClinicalLedgerFilter::AbnormalOnly);
    let (abnormal_cmds, abnormal_stats) = render_clinical_auscultation_ledger_view(
        &abnormal_state,
        ClinicalLedgerViewport::default(),
        DawThemeId::Dark,
    );
    assert!(!abnormal_cmds.is_empty());
    assert_eq!(abnormal_stats.rows_rendered, 9);
    assert!(abnormal_stats.within_budget);

    let bad_viewports = [
        ClinicalLedgerViewport {
            width: 0.0,
            height: 760.0,
        },
        ClinicalLedgerViewport {
            width: 1280.0,
            height: -20.0,
        },
        ClinicalLedgerViewport {
            width: f32::NAN,
            height: 760.0,
        },
    ];
    for vp in bad_viewports {
        let (cmds, stats) =
            render_clinical_auscultation_ledger_view(&abnormal_state, vp, DawThemeId::Dark);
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
