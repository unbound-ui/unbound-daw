use crate::views::studio_theme::DawThemeId;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::{
    GateOverlayVm, PautScanViewport, UI_COPY_CATALOG, ULTRASONIC_PAUT_SCAN_MAX_DRAW_COMMANDS,
    UltrasonicPautScanViewState, render_ultrasonic_paut_scan_view,
};

fn build_fixture_state(
    beams: usize,
    depths: usize,
    ascan_len: usize,
) -> UltrasonicPautScanViewState {
    let mut sector_cells = Vec::with_capacity(beams.saturating_mul(depths));
    for b in 0..beams {
        let bf = (b as f32) / (beams.max(1) as f32);
        for d in 0..depths {
            let df = (d as f32) / (depths.max(1) as f32);
            let noise = 0.08 + 0.06 * ((b * 7 + d * 13) % 10) as f32 / 10.0;
            let flaw_dx = (bf - 0.52) / 0.11;
            let flaw_dy = (df - 0.44) / 0.09;
            let flaw = 0.88 * (-(flaw_dx * flaw_dx + flaw_dy * flaw_dy)).exp();
            let backwall_dy = (df - 0.86) / 0.05;
            let backwall = 0.72 * (-(backwall_dy * backwall_dy)).exp();
            sector_cells.push((noise + flaw + backwall).clamp(0.0, 1.0));
        }
    }
    let mut ascan_samples = Vec::with_capacity(ascan_len);
    for idx in 0..ascan_len {
        let t = (idx as f32) / (ascan_len.max(1) as f32);
        let init_pulse = 0.92 * (-((t - 0.04) / 0.025).powi(2)).exp();
        let flaw_echo = 0.84 * (-((t - 0.42) / 0.035).powi(2)).exp();
        let backwall_echo = 0.74 * (-((t - 0.84) / 0.030).powi(2)).exp();
        let floor = 0.05 + 0.03 * ((idx * 17) % 7) as f32 / 7.0;
        ascan_samples.push((floor + init_pulse + flaw_echo + backwall_echo).clamp(0.0, 1.0));
    }
    UltrasonicPautScanViewState {
        plan_name_zh: String::from("碳钢对接焊缝五兆赫十六晶片扇扫方案"),
        material_name_zh: String::from("低合金高强碳素钢"),
        thickness_mm: 25.0,
        active_angle_deg: 55.0,
        gate_a_peak_percent: 84.2,
        gate_b_peak_percent: 74.0,
        gate_a_tof_us: 14.85,
        coupling_lost: false,
        sector_beam_count: beams,
        sector_depth_bins: depths,
        sector_cells,
        ascan_samples,
        gate_a_overlay: GateOverlayVm {
            start_ratio: 0.28,
            end_ratio: 0.60,
            threshold_ratio: 0.45,
            triggered: true,
        },
        gate_b_overlay: GateOverlayVm {
            start_ratio: 0.74,
            end_ratio: 0.94,
            threshold_ratio: 0.35,
            triggered: true,
        },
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
    let state = build_fixture_state(32, 24, 256);
    let viewport = PautScanViewport {
        width: 1280.0,
        height: 760.0,
    };
    let mut counts = Vec::new();
    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_ultrasonic_paut_scan_view(&state, viewport, theme);
        assert!(!cmds.is_empty());
        assert_eq!(cmds.len(), stats.total_commands);
        assert!(stats.sector_cells_rendered > 0);
        assert!(stats.within_budget);
        assert!(stats.total_commands <= ULTRASONIC_PAUT_SCAN_MAX_DRAW_COMMANDS);
        counts.push(stats.total_commands);
    }
    assert_eq!(counts[0], counts[1]);
    assert_eq!(counts[0], counts[2]);
    assert_eq!(counts[0], counts[3]);
}

#[test]
fn max_sscan_ascan_budget_cap() {
    let state = build_fixture_state(64, 64, 1024);
    let viewport = PautScanViewport {
        width: 1280.0,
        height: 760.0,
    };
    let (cmds, stats) = render_ultrasonic_paut_scan_view(&state, viewport, DawThemeId::Dark);
    assert!(!cmds.is_empty());
    assert_eq!(cmds.len(), stats.total_commands);
    assert!(stats.sector_cells_rendered > 0);
    assert!(stats.within_budget);
    assert!(stats.total_commands <= ULTRASONIC_PAUT_SCAN_MAX_DRAW_COMMANDS);
    assert_eq!(ULTRASONIC_PAUT_SCAN_MAX_DRAW_COMMANDS, 1150);
}

#[test]
fn empty_scan_zh_copy() {
    let state = UltrasonicPautScanViewState {
        plan_name_zh: String::from("空态自检方案"),
        material_name_zh: String::from("碳素钢"),
        thickness_mm: 20.0,
        active_angle_deg: 55.0,
        gate_a_peak_percent: 0.0,
        gate_b_peak_percent: 0.0,
        gate_a_tof_us: 0.0,
        coupling_lost: true,
        sector_beam_count: 0,
        sector_depth_bins: 0,
        sector_cells: Vec::new(),
        ascan_samples: Vec::new(),
        gate_a_overlay: GateOverlayVm {
            start_ratio: 0.25,
            end_ratio: 0.55,
            threshold_ratio: 0.40,
            triggered: false,
        },
        gate_b_overlay: GateOverlayVm {
            start_ratio: 0.72,
            end_ratio: 0.92,
            threshold_ratio: 0.30,
            triggered: false,
        },
    };
    let viewport = PautScanViewport {
        width: 1080.0,
        height: 660.0,
    };
    let (cmds, stats) = render_ultrasonic_paut_scan_view(&state, viewport, DawThemeId::Dark);
    assert_eq!(stats.sector_cells_rendered, 0);
    assert!(stats.within_budget);
    let has_empty_copy = cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text == "当前暂无相控阵超声回波数据",
        _ => false,
    });
    assert!(has_empty_copy);
    for (k, v) in UI_COPY_CATALOG {
        assert!(!k.is_empty());
        assert!(!v.is_empty());
        assert!(v.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
        assert!(!v.chars().any(|c| c.is_ascii_alphabetic()));
    }
}

#[test]
fn no_rgba_token_only() {
    let state = build_fixture_state(32, 24, 512);
    let viewport = PautScanViewport {
        width: 1120.0,
        height: 700.0,
    };
    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_ultrasonic_paut_scan_view(&state, viewport, theme);
        assert!(stats.within_budget);
        assert_command_colors_token_only(&cmds);
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("ultrasonic_paut_scan_ui");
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
