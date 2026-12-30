use crate::views::studio_theme::DawThemeId;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::{
    INDACOUSTIC_MONITOR_MAX_DRAW_COMMANDS, IndustrialMonitorViewState, MachineCardVm,
    MachineHealthBadge, MonitorViewport, UI_COPY_CATALOG, render_industrial_monitor_view,
};

fn build_fixture_machines(count: usize) -> Vec<MachineCardVm> {
    let mut machines = Vec::with_capacity(count);
    for idx in 0..count {
        let badge = match idx % 4 {
            0 => MachineHealthBadge::Good,
            1 => MachineHealthBadge::Acceptable,
            2 => MachineHealthBadge::Alert,
            _ => MachineHealthBadge::Danger,
        };
        machines.push(MachineCardVm {
            asset_id: format!("M-{:03}", idx + 1),
            display_name: format!("主泵机组 {:02}", idx + 1),
            rated_rpm: 1500.0 + (idx as f32) * 15.0,
            velocity_rms_mm_s: 1.2 + (idx % 6) as f32 * 0.9,
            crest_factor: 3.1 + (idx % 5) as f32 * 0.6,
            spectral_kurtosis: 3.2 + (idx % 7) as f32 * 1.1,
            impact_events: (idx % 8) as u32,
            badge,
        });
    }
    machines
}

fn build_state(count: usize, show_alerts_only: bool) -> IndustrialMonitorViewState {
    IndustrialMonitorViewState {
        plant_name: String::from("一号核电汽机厂房"),
        show_alerts_only,
        selected_asset_id: if count > 0 {
            Some(String::from("M-001"))
        } else {
            None
        },
        machines: build_fixture_machines(count),
    }
}

#[test]
fn four_themes_render_parity() {
    let state = build_state(16, false);
    let viewport = MonitorViewport {
        width: 1280.0,
        height: 760.0,
    };
    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    let mut counts = Vec::new();
    let mut first_fills = Vec::new();
    for theme in themes {
        let (cmds, stats) = render_industrial_monitor_view(&state, viewport, theme);
        assert!(!cmds.is_empty());
        assert_eq!(cmds.len(), stats.total_commands);
        assert_eq!(stats.cards_rendered, 16);
        assert!(stats.within_budget);
        counts.push(stats.total_commands);
        let fill = match cmds.first() {
            Some(Draw2dCommand::RoundedRect { fill, .. }) => Some(*fill),
            _ => None,
        };
        first_fills.push(fill);
    }
    assert_eq!(counts[0], counts[1]);
    assert_eq!(counts[0], counts[2]);
    assert_eq!(counts[0], counts[3]);
    assert_ne!(first_fills[0], first_fills[1]);
    assert_ne!(first_fills[0], first_fills[2]);
    assert_ne!(first_fills[0], first_fills[3]);
}

#[test]
fn max_64_machines_budget_cap() {
    let state = build_state(64, false);
    let viewport = MonitorViewport {
        width: 1280.0,
        height: 820.0,
    };
    let (cmds, stats) = render_industrial_monitor_view(&state, viewport, DawThemeId::Dark);
    assert_eq!(INDACOUSTIC_MONITOR_MAX_DRAW_COMMANDS, 1150);
    assert_eq!(stats.cards_rendered, 64);
    assert!(stats.within_budget);
    assert!(stats.total_commands <= INDACOUSTIC_MONITOR_MAX_DRAW_COMMANDS);
    assert_eq!(cmds.len(), stats.total_commands);

    let overflow_state = build_state(80, false);
    let (_, overflow_stats) =
        render_industrial_monitor_view(&overflow_state, viewport, DawThemeId::Dark);
    assert_eq!(overflow_stats.cards_rendered, 64);
    assert!(overflow_stats.within_budget);
}

#[test]
fn alerts_only_filter() {
    let all_state = build_state(16, false);
    let alert_state = build_state(16, true);
    let viewport = MonitorViewport {
        width: 1280.0,
        height: 760.0,
    };
    let (_, all_stats) = render_industrial_monitor_view(&all_state, viewport, DawThemeId::Dark);
    let (_, alert_stats) = render_industrial_monitor_view(&alert_state, viewport, DawThemeId::Dark);
    assert_eq!(all_stats.cards_rendered, 16);
    assert_eq!(alert_stats.cards_rendered, 8);
    assert!(alert_stats.total_commands < all_stats.total_commands);
    assert!(alert_stats.within_budget);
}

#[test]
fn empty_fleet_zh_copy() {
    let required_keys = [
        "panel_title",
        "tab_fleet",
        "tab_envelope",
        "metric_rms",
        "metric_crest",
        "metric_kurtosis",
        "metric_impacts",
        "label_rpm",
        "filter_all",
        "filter_alert",
        "empty_fleet",
    ];
    for key in required_keys {
        assert!(UI_COPY_CATALOG.iter().any(|(k, _)| *k == key));
    }
    for (k, v) in UI_COPY_CATALOG {
        assert!(!k.is_empty());
        assert!(!v.is_empty());
        assert!(v.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
        assert!(!v.chars().any(|c| c.is_ascii_alphabetic()));
    }

    let empty_state = build_state(0, false);
    let viewport = MonitorViewport {
        width: 960.0,
        height: 600.0,
    };
    let (cmds, stats) = render_industrial_monitor_view(&empty_state, viewport, DawThemeId::Dark);
    assert_eq!(stats.cards_rendered, 0);
    assert!(stats.within_budget);
    assert!(cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text == "当前暂无在网监测机台",
        _ => false,
    }));

    let degenerate = MonitorViewport {
        width: 0.0,
        height: -10.0,
    };
    let (deg_cmds, deg_stats) =
        render_industrial_monitor_view(&empty_state, degenerate, DawThemeId::Dark);
    assert!(deg_cmds.is_empty());
    assert_eq!(deg_stats.total_commands, 0);
    assert!(deg_stats.within_budget);
}

#[test]
fn no_rgba_token_only() {
    let state = build_state(12, false);
    let viewport = MonitorViewport {
        width: 1280.0,
        height: 760.0,
    };
    for theme in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        let (cmds, _) = render_industrial_monitor_view(&state, viewport, theme);
        for cmd in cmds {
            match cmd {
                Draw2dCommand::RoundedRect { fill, stroke, .. } => {
                    assert!(matches!(fill, Draw2dColor::Token(_)));
                    assert!(matches!(stroke, Draw2dColor::Token(_)));
                }
                Draw2dCommand::Circle { fill, stroke, .. } => {
                    assert!(matches!(fill, Draw2dColor::Token(_)));
                    assert!(matches!(stroke, Draw2dColor::Token(_)));
                }
                Draw2dCommand::Line { color, .. } => {
                    assert!(matches!(color, Draw2dColor::Token(_)));
                }
                Draw2dCommand::Text { color, .. } => {
                    assert!(matches!(color, Draw2dColor::Token(_)));
                }
            }
        }
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("industrial_acoustic_monitor_ui");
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

    let prod_files = ["mod.rs", "copy.rs", "state.rs", "render.rs"];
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
        let has_g_ident = content
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .any(|tok| tok == kw_g);
        assert!(!has_g_ident);
        if prod_files.contains(&name) {
            assert!(!content.contains(&call_uw));
            assert!(!content.contains(&call_ex));
            assert!(!content.contains(&call_pn));
            assert!(!content.contains(&call_td));
            assert!(!content.contains(&call_ui));
        }
    }
}
