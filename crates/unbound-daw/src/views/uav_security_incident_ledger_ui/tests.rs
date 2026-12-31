use std::fs;
use std::path::Path;

use crate::views::studio_theme::DawThemeId;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{COPY_EMPTY_ROWS, UI_COPY_CATALOG};
use super::render::render_uav_security_incident_ledger_view;
use super::state::{
    UAV_INCIDENT_LEDGER_MAX_DRAW_COMMANDS, UAVACOUSTIC_COMBINED_MAX_DRAW_COMMANDS, UavLedgerFilter,
    UavLedgerRowVm, UavLedgerViewport, UavSecurityIncidentLedgerViewState,
};

fn sample_row(idx: usize) -> UavLedgerRowVm {
    let bucket = idx % 4;
    let (sector, profile, threat_label, threat_rank, requires_cm, range_m, sla_s) = match bucket {
        0 => (
            "东区外围监测哨",
            "微型四旋翼无人机",
            "常规监测",
            0,
            false,
            460.0,
            300,
        ),
        1 => (
            "南区进近缓冲带",
            "消费级四旋翼机型",
            "疑似复核",
            1,
            false,
            310.0,
            120,
        ),
        2 => (
            "西区变电围界哨",
            "重载六旋翼巡检机",
            "预警追踪",
            2,
            false,
            175.0,
            45,
        ),
        _ => (
            "北区核心禁飞区",
            "八旋翼载荷无人机",
            "紧急处置",
            3,
            true,
            88.0,
            15,
        ),
    };
    UavLedgerRowVm {
        incident_id: (idx + 1) as u64,
        sector_label_zh: format!("{sector}-{:02}", (idx % 8) + 1),
        profile_label_zh: profile.to_string(),
        azimuth_deg: -75.0 + ((idx % 12) as f32 * 13.5),
        estimated_range_m: range_m + (idx % 5) as f32 * 6.0,
        response_sla_seconds: sla_s,
        threat_label_zh: threat_label.to_string(),
        threat_rank,
        requires_countermeasure: requires_cm,
    }
}

fn sample_state(row_count: usize, filter: UavLedgerFilter) -> UavSecurityIncidentLedgerViewState {
    let mut rows = Vec::with_capacity(row_count);
    for idx in 0..row_count {
        rows.push(sample_row(idx));
    }
    UavSecurityIncidentLedgerViewState {
        duty_shift_code: "值班批次-2026-1231".to_string(),
        policy_label_zh: "核心禁飞区一级策略".to_string(),
        filter,
        selected_incident_id: if row_count > 0 { Some(4) } else { None },
        checksum_hex: "0x7F3A9C12E84B50D1".to_string(),
        rows,
    }
}

fn module_dir() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("uav_security_incident_ledger_ui")
}

#[test]
fn four_themes_render_parity() {
    let state = sample_state(12, UavLedgerFilter::AllIncidents);
    let viewport = UavLedgerViewport::default();
    let mut baseline_count: Option<usize> = None;
    let mut baseline_rows: Option<usize> = None;
    let mut first_fills = Vec::new();

    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_uav_security_incident_ledger_view(&state, viewport, theme);
        assert!(!cmds.is_empty());
        assert!(stats.within_budget);
        assert_eq!(cmds.len(), stats.total_commands);
        assert!(stats.total_commands <= UAV_INCIDENT_LEDGER_MAX_DRAW_COMMANDS);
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
fn max_incident_rows_budget_cap() {
    let heavy_state = sample_state(128, UavLedgerFilter::AllIncidents);
    let tall_viewport = UavLedgerViewport {
        width: 1440.0,
        height: 2400.0,
    };
    let (cmds, stats) =
        render_uav_security_incident_ledger_view(&heavy_state, tall_viewport, DawThemeId::Dark);
    assert!(stats.within_budget);
    assert_eq!(cmds.len(), stats.total_commands);
    assert!(stats.total_commands <= UAV_INCIDENT_LEDGER_MAX_DRAW_COMMANDS);
    assert!(stats.rows_rendered > 0);
}

#[test]
fn combined_w4_w5_budget_cap() {
    let w4_budget: usize = 1150;
    assert_eq!(UAV_INCIDENT_LEDGER_MAX_DRAW_COMMANDS, 950);
    assert_eq!(UAVACOUSTIC_COMBINED_MAX_DRAW_COMMANDS, 2100);
    assert!(
        w4_budget + UAV_INCIDENT_LEDGER_MAX_DRAW_COMMANDS <= UAVACOUSTIC_COMBINED_MAX_DRAW_COMMANDS
    );
    assert!(UAVACOUSTIC_COMBINED_MAX_DRAW_COMMANDS <= 2400);

    let heavy_state = sample_state(128, UavLedgerFilter::AllIncidents);
    let tall_viewport = UavLedgerViewport {
        width: 1440.0,
        height: 2400.0,
    };
    let (cmds, stats) =
        render_uav_security_incident_ledger_view(&heavy_state, tall_viewport, DawThemeId::Dark);
    assert!(stats.within_budget);
    assert!(cmds.len() <= UAV_INCIDENT_LEDGER_MAX_DRAW_COMMANDS);
    assert!(w4_budget + cmds.len() <= UAVACOUSTIC_COMBINED_MAX_DRAW_COMMANDS);
}

#[test]
fn empty_rows_zh_copy() {
    let state = sample_state(0, UavLedgerFilter::CriticalOnly);
    let viewport = UavLedgerViewport::default();
    let (cmds, stats) =
        render_uav_security_incident_ledger_view(&state, viewport, DawThemeId::Light);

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

    let state = sample_state(8, UavLedgerFilter::AllIncidents);
    let viewport = UavLedgerViewport::default();
    let (cmds, _) = render_uav_security_incident_ledger_view(&state, viewport, DawThemeId::Dark);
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
    let state_review = sample_state(12, UavLedgerFilter::ReviewAndAbove);
    let (_, stats_review) = render_uav_security_incident_ledger_view(
        &state_review,
        UavLedgerViewport::default(),
        DawThemeId::Dark,
    );
    assert_eq!(stats_review.rows_rendered, 9);
    assert!(stats_review.within_budget);

    let state_alert = sample_state(12, UavLedgerFilter::AlertAndAbove);
    let (_, stats_alert) = render_uav_security_incident_ledger_view(
        &state_alert,
        UavLedgerViewport::default(),
        DawThemeId::Dark,
    );
    assert_eq!(stats_alert.rows_rendered, 6);
    assert!(stats_alert.within_budget);

    let state_crit = sample_state(12, UavLedgerFilter::CriticalOnly);
    let (_, stats_crit) = render_uav_security_incident_ledger_view(
        &state_crit,
        UavLedgerViewport::default(),
        DawThemeId::Dark,
    );
    assert_eq!(stats_crit.rows_rendered, 3);
    assert!(stats_crit.within_budget);

    let bad_viewports = [
        UavLedgerViewport {
            width: 0.0,
            height: 760.0,
        },
        UavLedgerViewport {
            width: 1280.0,
            height: -20.0,
        },
        UavLedgerViewport {
            width: f32::NAN,
            height: 760.0,
        },
    ];
    for vp in bad_viewports {
        let (cmds, stats) =
            render_uav_security_incident_ledger_view(&state_crit, vp, DawThemeId::Dark);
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
