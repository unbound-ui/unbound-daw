use crate::views::studio_theme::DawThemeId;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::{
    CETACEANPAM_COMBINED_MAX_DRAW_COMMANDS, MITIGATION_LEDGER_MAX_DRAW_COMMANDS,
    MarineMitigationLedgerViewState, MitigationLedgerFilter, MitigationLedgerRowVm,
    MitigationLedgerViewport, UI_COPY_CATALOG, render_marine_mitigation_ledger_view,
};

fn build_fixture_state(
    row_count: usize,
    filter: MitigationLedgerFilter,
) -> MarineMitigationLedgerViewState {
    let species = [
        "中华白海豚（高频齿鲸）",
        "江豚（极高频鼠海豚）",
        "宽吻海豚（中频齿鲸）",
        "抹香鲸（中频齿鲸）",
        "座头鲸（低频须鲸）",
        "布氏鲸（低频须鲸）",
    ];
    let mut rows = Vec::with_capacity(row_count);
    for idx in 0..row_count {
        let exceeded = idx % 3 == 0;
        let range = if exceeded {
            210.0 + (idx % 5) as f32 * 55.0
        } else {
            680.0 + (idx % 6) as f32 * 115.0
        };
        let sel = if exceeded {
            186.4 + (idx % 4) as f32 * 2.8
        } else {
            168.2 + (idx % 5) as f32 * 2.4
        };
        let spl = if exceeded {
            220.5 + (idx % 4) as f32 * 2.1
        } else {
            198.0 + (idx % 5) as f32 * 3.2
        };
        let action_label_zh = if exceeded {
            String::from("立即停工")
        } else if idx % 2 == 0 {
            String::from("软启动缓升")
        } else {
            String::from("正常施工")
        };
        rows.push(MitigationLedgerRowVm {
            event_id: (idx + 1) as u64,
            species_label_zh: String::from(species[idx % species.len()]),
            estimated_range_meters: range,
            measured_sel_cum_db: sel,
            measured_spl_pk_db: spl,
            action_label_zh,
            exceeded,
        });
    }
    MarineMitigationLedgerViewState {
        permit_code: String::from("OWF-2026-0418"),
        filter,
        selected_event_id: if row_count > 0 { Some(1) } else { None },
        checksum_hex: String::from("0x9f4a21c8e703b512"),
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
    let state = build_fixture_state(16, MitigationLedgerFilter::All);
    let viewport = MitigationLedgerViewport {
        width: 1280.0,
        height: 760.0,
    };
    let mut counts = Vec::new();
    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_marine_mitigation_ledger_view(&state, viewport, theme);
        assert!(!cmds.is_empty());
        assert_eq!(cmds.len(), stats.total_commands);
        assert_eq!(stats.rows_rendered, 16);
        assert!(stats.within_budget);
        assert!(stats.total_commands <= MITIGATION_LEDGER_MAX_DRAW_COMMANDS);
        counts.push(stats.total_commands);
    }
    assert_eq!(counts[0], counts[1]);
    assert_eq!(counts[0], counts[2]);
    assert_eq!(counts[0], counts[3]);
}

#[test]
fn max_ledger_rows_budget_cap() {
    let state = build_fixture_state(256, MitigationLedgerFilter::All);
    let viewport = MitigationLedgerViewport {
        width: 1280.0,
        height: 760.0,
    };
    let (cmds, stats) = render_marine_mitigation_ledger_view(&state, viewport, DawThemeId::Dark);
    assert!(!cmds.is_empty());
    assert_eq!(cmds.len(), stats.total_commands);
    assert_eq!(stats.rows_rendered, 32);
    assert!(stats.within_budget);
    assert!(stats.total_commands <= MITIGATION_LEDGER_MAX_DRAW_COMMANDS);
    assert_eq!(MITIGATION_LEDGER_MAX_DRAW_COMMANDS, 950);
}

#[test]
fn combined_w4_w5_budget_cap() {
    let w4_budget_limit = 1150usize;
    let state = build_fixture_state(256, MitigationLedgerFilter::All);
    let viewport = MitigationLedgerViewport {
        width: 1280.0,
        height: 760.0,
    };
    let (_, stats) = render_marine_mitigation_ledger_view(&state, viewport, DawThemeId::Dark);
    assert_eq!(CETACEANPAM_COMBINED_MAX_DRAW_COMMANDS, 2100);
    assert!(w4_budget_limit + stats.total_commands <= CETACEANPAM_COMBINED_MAX_DRAW_COMMANDS);
    const {
        assert!(CETACEANPAM_COMBINED_MAX_DRAW_COMMANDS <= 2400);
    }
}

#[test]
fn empty_rows_zh_copy() {
    let state = build_fixture_state(0, MitigationLedgerFilter::ShutdownOnly);
    let viewport = MitigationLedgerViewport {
        width: 1280.0,
        height: 760.0,
    };
    let (cmds, stats) = render_marine_mitigation_ledger_view(&state, viewport, DawThemeId::Dark);
    assert_eq!(stats.rows_rendered, 0);
    assert!(stats.within_budget);
    let has_empty_copy = cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text == "当前筛选条件下无声学缓减事件记录",
        _ => false,
    });
    assert!(has_empty_copy);
}

#[test]
fn filter_modes_select_expected_rows() {
    let state_shutdown = build_fixture_state(12, MitigationLedgerFilter::ShutdownOnly);
    let state_compliant = build_fixture_state(12, MitigationLedgerFilter::CompliantOnly);
    let viewport = MitigationLedgerViewport {
        width: 1280.0,
        height: 760.0,
    };
    let (_, stats_shutdown) =
        render_marine_mitigation_ledger_view(&state_shutdown, viewport, DawThemeId::Dark);
    let (_, stats_compliant) =
        render_marine_mitigation_ledger_view(&state_compliant, viewport, DawThemeId::Dark);
    assert_eq!(stats_shutdown.rows_rendered, 4);
    assert_eq!(stats_compliant.rows_rendered, 8);
    assert!(stats_shutdown.within_budget);
    assert!(stats_compliant.within_budget);
}

#[test]
fn no_rgba_token_only() {
    let state = build_fixture_state(32, MitigationLedgerFilter::All);
    let viewport = MitigationLedgerViewport {
        width: 1280.0,
        height: 760.0,
    };
    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_marine_mitigation_ledger_view(&state, viewport, theme);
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
        .join("marine_mitigation_ledger_ui");
    let slash_slash = ["/", "/"].concat();
    let slash_star = ["/", "*"].concat();
    let star_slash = ["*", "/"].concat();
    let rgba_ctor = ["Draw2dColor", "::", "Rgba"].concat();
    let kw_u = ["un", "safe"].concat();
    let kw_e = ["ex", "tern"].concat();
    let kw_t = ["trans", "mute"].concat();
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
        let read_result = std::fs::read_to_string(&path);
        assert!(read_result.is_ok());
        let Ok(content) = read_result else {
            return;
        };
        assert!(!content.contains(&slash_slash));
        assert!(!content.contains(&slash_star));
        assert!(!content.contains(&star_slash));
        assert!(!content.contains(&rgba_ctor));
        assert!(!content.contains(&kw_u));
        assert!(!content.contains(&kw_e));
        assert!(!content.contains(&kw_t));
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
