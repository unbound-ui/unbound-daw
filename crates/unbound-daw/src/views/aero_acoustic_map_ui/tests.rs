use crate::views::studio_theme::DawThemeId;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::{
    AERO_ACOUSTIC_MAP_MAX_DRAW_COMMANDS, AeroAcousticMapViewState, AeroHotspotVm, AeroMapViewport,
    UI_COPY_CATALOG, render_aero_acoustic_map_view,
};

fn build_fixture_state(cols: usize, rows: usize, hotspot_count: usize) -> AeroAcousticMapViewState {
    let mut normalized_cells = Vec::with_capacity(cols.saturating_mul(rows));
    for r in 0..rows {
        let ny = 1.0 - (r as f32) / (rows.max(1) as f32);
        for c in 0..cols {
            let nx = (c as f32) / (cols.max(1) as f32);
            let floor = 0.08 + 0.05 * ((c * 11 + r * 7) % 9) as f32 / 9.0;
            let dx1 = (nx - 0.36) / 0.11;
            let dy1 = (ny - 0.62) / 0.10;
            let gear_peak = 0.90 * (-(dx1 * dx1 + dy1 * dy1)).exp();
            let dx2 = (nx - 0.68) / 0.13;
            let dy2 = (ny - 0.41) / 0.11;
            let flap_peak = 0.76 * (-(dx2 * dx2 + dy2 * dy2)).exp();
            let dx3 = (nx - 0.24) / 0.09;
            let dy3 = (ny - 0.30) / 0.08;
            let slat_peak = 0.62 * (-(dx3 * dx3 + dy3 * dy3)).exp();
            normalized_cells.push((floor + gear_peak + flap_peak + slat_peak).clamp(0.0, 1.0));
        }
    }

    let labels = [
        "主起落架支柱",
        "襟翼外侧端涡",
        "缝翼前缘空腔",
        "短舱进气唇口",
        "机翼翼尖涡流",
        "尾翼铰链缝隙",
    ];
    let mut hotspots = Vec::with_capacity(hotspot_count);
    for idx in 0..hotspot_count {
        let label = labels[idx % labels.len()];
        hotspots.push(AeroHotspotVm {
            label_zh: String::from(label),
            norm_x: (0.20 + 0.12 * (idx % 6) as f32).clamp(0.05, 0.95),
            norm_y: (0.72 - 0.09 * (idx % 6) as f32).clamp(0.08, 0.92),
            level_db: 112.4 - 3.2 * (idx as f32),
        });
    }

    AeroAcousticMapViewState {
        campaign_name_zh: String::from("低速开口风洞十六通道螺旋阵起落架噪声成像"),
        mach_number: 0.24,
        oaspl_db: 114.8,
        diagonal_removal_enabled: true,
        tonal_alert_active: true,
        dynamic_range_db: 18.0,
        grid_cols: cols,
        grid_rows: rows,
        normalized_cells,
        hotspots,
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
    let state = build_fixture_state(24, 20, 4);
    let viewport = AeroMapViewport {
        width: 1280.0,
        height: 760.0,
    };
    let mut counts = Vec::new();
    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_aero_acoustic_map_view(&state, viewport, theme);
        assert!(!cmds.is_empty());
        assert_eq!(cmds.len(), stats.total_commands);
        assert!(stats.cells_rendered > 0);
        assert!(stats.within_budget);
        assert!(stats.total_commands <= AERO_ACOUSTIC_MAP_MAX_DRAW_COMMANDS);
        counts.push(stats.total_commands);
    }
    assert_eq!(counts[0], counts[1]);
    assert_eq!(counts[0], counts[2]);
    assert_eq!(counts[0], counts[3]);
}

#[test]
fn max_source_map_budget_cap() {
    let viewport = AeroMapViewport {
        width: 1280.0,
        height: 760.0,
    };
    let dense_32 = build_fixture_state(32, 32, 10);
    let (cmds_32, stats_32) = render_aero_acoustic_map_view(&dense_32, viewport, DawThemeId::Dark);
    assert!(!cmds_32.is_empty());
    assert_eq!(cmds_32.len(), stats_32.total_commands);
    assert!(stats_32.cells_rendered > 0);
    assert!(stats_32.within_budget);
    assert!(stats_32.total_commands <= AERO_ACOUSTIC_MAP_MAX_DRAW_COMMANDS);
    assert_eq!(AERO_ACOUSTIC_MAP_MAX_DRAW_COMMANDS, 1150);

    let dense_64 = build_fixture_state(64, 64, 16);
    let (cmds_64, stats_64) = render_aero_acoustic_map_view(&dense_64, viewport, DawThemeId::Dark);
    assert_eq!(cmds_64.len(), stats_64.total_commands);
    assert!(stats_64.within_budget);
    assert!(stats_64.total_commands <= AERO_ACOUSTIC_MAP_MAX_DRAW_COMMANDS);
}

#[test]
fn empty_map_zh_copy() {
    let state = AeroAcousticMapViewState {
        campaign_name_zh: String::from("空态自检风洞试验"),
        mach_number: 0.0,
        oaspl_db: 0.0,
        diagonal_removal_enabled: false,
        tonal_alert_active: false,
        dynamic_range_db: 12.0,
        grid_cols: 0,
        grid_rows: 0,
        normalized_cells: Vec::new(),
        hotspots: Vec::new(),
    };
    let viewport = AeroMapViewport {
        width: 1080.0,
        height: 680.0,
    };
    let (cmds, stats) = render_aero_acoustic_map_view(&state, viewport, DawThemeId::Dark);
    assert_eq!(stats.cells_rendered, 0);
    assert!(stats.within_budget);
    let has_empty_copy = cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text == "当前暂无风洞相控阵声源云图数据",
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
    let state = build_fixture_state(32, 32, 6);
    let viewport = AeroMapViewport {
        width: 1280.0,
        height: 760.0,
    };
    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_aero_acoustic_map_view(&state, viewport, theme);
        assert!(stats.within_budget);
        assert_command_colors_token_only(&cmds);
    }
}

#[test]
fn degenerate_viewport_safe() {
    let state = build_fixture_state(16, 16, 3);
    let cases = [
        AeroMapViewport {
            width: 0.0,
            height: 760.0,
        },
        AeroMapViewport {
            width: 1280.0,
            height: -10.0,
        },
        AeroMapViewport {
            width: f32::NAN,
            height: 760.0,
        },
        AeroMapViewport {
            width: f32::INFINITY,
            height: 760.0,
        },
    ];
    for viewport in cases {
        let (cmds, stats) = render_aero_acoustic_map_view(&state, viewport, DawThemeId::Dark);
        assert!(cmds.is_empty());
        assert_eq!(stats.total_commands, 0);
        assert_eq!(stats.cells_rendered, 0);
        assert!(stats.within_budget);
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("aero_acoustic_map_ui");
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
