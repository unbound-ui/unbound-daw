use crate::views::studio_theme::DawThemeId;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::{
    CARDIOPULM_COMBINED_MAX_DRAW_COMMANDS, CLINICAL_LEDGER_MAX_DRAW_COMMANDS,
    ClinicalAuscultationLedgerViewState, ClinicalLedgerFilter, ClinicalLedgerRowVm,
    ClinicalLedgerViewport, UI_COPY_CATALOG, render_clinical_auscultation_ledger_view,
};

fn build_fixture_state(
    row_count: usize,
    filter: ClinicalLedgerFilter,
) -> ClinicalAuscultationLedgerViewState {
    let sites = [
        "主动脉瓣听诊区",
        "肺动脉瓣听诊区",
        "三尖瓣听诊区",
        "二尖瓣心尖区",
        "左上肺叶前胸区",
        "右上肺叶前胸区",
        "左下肺叶背侧区",
        "右下肺叶背侧区",
        "左肩胛间听诊区",
        "右肩胛间听诊区",
    ];
    let mut rows = Vec::with_capacity(row_count);
    for idx in 0..row_count {
        let abnormal = idx % 3 == 1 || idx % 5 == 4;
        let critical = idx % 5 == 4;
        let murmur_ratio = if critical {
            0.48 + (idx % 3) as f32 * 0.04
        } else if abnormal {
            0.29 + (idx % 4) as f32 * 0.03
        } else {
            0.08 + (idx % 4) as f32 * 0.02
        };
        let wheeze_duty_pct = if critical {
            38.5
        } else if abnormal {
            19.2 + (idx % 4) as f32 * 2.5
        } else {
            3.4 + (idx % 3) as f32 * 1.1
        };
        let crackle_count = if critical {
            5.6
        } else if abnormal {
            2.8 + (idx % 3) as f32 * 0.5
        } else {
            0.4
        };
        let severity_label_zh = if critical {
            String::from("优先预警")
        } else if abnormal {
            String::from("临床复核")
        } else {
            String::from("正常参考")
        };
        rows.push(ClinicalLedgerRowVm {
            observation_id: (idx + 1) as u64,
            site_label_zh: String::from(sites[idx % sites.len()]),
            murmur_ratio,
            wheeze_duty_pct,
            crackle_count,
            severity_label_zh,
            needs_review: abnormal,
        });
    }
    ClinicalAuscultationLedgerViewState {
        archive_case_id: String::from("心肺听诊归档二〇二六零四一二"),
        filter,
        selected_observation_id: rows.first().map(|r| r.observation_id),
        checksum_hex: String::from("0x7a4e91c2b8f3051d"),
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
    let state = build_fixture_state(16, ClinicalLedgerFilter::AllSites);
    let viewport = ClinicalLedgerViewport {
        width: 1280.0,
        height: 760.0,
    };
    let mut counts = Vec::new();
    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_clinical_auscultation_ledger_view(&state, viewport, theme);
        assert!(!cmds.is_empty());
        assert_eq!(cmds.len(), stats.total_commands);
        assert_eq!(stats.rows_rendered, 16);
        assert!(stats.within_budget);
        assert!(stats.total_commands <= CLINICAL_LEDGER_MAX_DRAW_COMMANDS);
        counts.push(stats.total_commands);
    }
    assert_eq!(counts[0], counts[1]);
    assert_eq!(counts[0], counts[2]);
    assert_eq!(counts[0], counts[3]);
}

#[test]
fn max_ledger_rows_budget_cap() {
    let state = build_fixture_state(64, ClinicalLedgerFilter::AllSites);
    let viewport = ClinicalLedgerViewport {
        width: 1280.0,
        height: 760.0,
    };
    let (cmds, stats) =
        render_clinical_auscultation_ledger_view(&state, viewport, DawThemeId::Dark);
    assert!(!cmds.is_empty());
    assert_eq!(cmds.len(), stats.total_commands);
    assert_eq!(stats.rows_rendered, 32);
    assert!(stats.within_budget);
    assert!(stats.total_commands <= CLINICAL_LEDGER_MAX_DRAW_COMMANDS);
    assert_eq!(CLINICAL_LEDGER_MAX_DRAW_COMMANDS, 950);
}

#[test]
fn combined_w4_w5_budget_cap() {
    let w4_budget_limit = 1150usize;
    let state = build_fixture_state(32, ClinicalLedgerFilter::AllSites);
    let viewport = ClinicalLedgerViewport {
        width: 1280.0,
        height: 760.0,
    };
    let (_, stats) = render_clinical_auscultation_ledger_view(&state, viewport, DawThemeId::Dark);
    assert_eq!(CARDIOPULM_COMBINED_MAX_DRAW_COMMANDS, 2100);
    assert!(w4_budget_limit + stats.total_commands <= CARDIOPULM_COMBINED_MAX_DRAW_COMMANDS);
    assert!(CARDIOPULM_COMBINED_MAX_DRAW_COMMANDS <= 2400);
}

#[test]
fn empty_rows_zh_copy() {
    let state = build_fixture_state(0, ClinicalLedgerFilter::AbnormalOnly);
    let viewport = ClinicalLedgerViewport {
        width: 1280.0,
        height: 760.0,
    };
    let (cmds, stats) =
        render_clinical_auscultation_ledger_view(&state, viewport, DawThemeId::Dark);
    assert_eq!(stats.rows_rendered, 0);
    assert!(stats.within_budget);
    let has_empty_copy = cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text == "当前筛选条件下无临床听诊观测记录",
        _ => false,
    });
    assert!(has_empty_copy);
}

#[test]
fn filter_modes_partition_rows() {
    let state_all = build_fixture_state(12, ClinicalLedgerFilter::AllSites);
    let mut state_normal = state_all.clone();
    state_normal.filter = ClinicalLedgerFilter::NormalOnly;
    let mut state_abnormal = state_all.clone();
    state_abnormal.filter = ClinicalLedgerFilter::AbnormalOnly;
    let viewport = ClinicalLedgerViewport {
        width: 1280.0,
        height: 760.0,
    };
    let (_, stats_all) =
        render_clinical_auscultation_ledger_view(&state_all, viewport, DawThemeId::Dark);
    let (_, stats_normal) =
        render_clinical_auscultation_ledger_view(&state_normal, viewport, DawThemeId::Dark);
    let (_, stats_abnormal) =
        render_clinical_auscultation_ledger_view(&state_abnormal, viewport, DawThemeId::Dark);
    assert_eq!(
        stats_normal.rows_rendered + stats_abnormal.rows_rendered,
        stats_all.rows_rendered
    );
    assert!(stats_normal.rows_rendered > 0);
    assert!(stats_abnormal.rows_rendered > 0);
}

#[test]
fn no_rgba_token_only() {
    let state = build_fixture_state(32, ClinicalLedgerFilter::AllSites);
    let viewport = ClinicalLedgerViewport {
        width: 1280.0,
        height: 760.0,
    };
    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_clinical_auscultation_ledger_view(&state, viewport, theme);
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
        .join("clinical_auscultation_ledger_ui");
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
