use crate::views::studio_theme::DawThemeId;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::{
    CampbellViewport, NVH_CAMPBELL_MAX_DRAW_COMMANDS, NvhCampbellViewState, OrderCursorVm,
    UI_COPY_CATALOG, render_nvh_campbell_waterfall_view,
};

fn build_fixture_state(rows: usize, cols: usize) -> NvhCampbellViewState {
    let mut normalized_cells = Vec::with_capacity(rows.saturating_mul(cols));
    let rpm_min = 500.0_f32;
    let rpm_max = 16000.0_f32;
    let f_max = 12800.0_f32;
    let tracked = [24.0_f32, 36.0_f32, 48.0_f32, 60.0_f32];
    for r in 0..rows {
        let rpm_norm = (r as f32) / (rows.max(1) as f32);
        let rpm = rpm_min + rpm_norm * (rpm_max - rpm_min);
        for c in 0..cols {
            let f_norm = (c as f32) / (cols.max(1) as f32);
            let freq = f_norm * f_max;
            let mut val = 0.08 + 0.14 * (1.0 - f_norm * 0.65) + 0.08 * rpm_norm;
            for &ord in &tracked {
                let target_f = rpm * ord / 60.0;
                let dist = (freq - target_f).abs();
                if dist < 680.0 {
                    let ridge = (1.0 - dist / 680.0) * 0.62;
                    val += ridge;
                }
            }
            if (rpm - 8400.0).abs() < 1600.0 && (freq - 6720.0).abs() < 900.0 {
                val += 0.34;
            }
            normalized_cells.push(val.clamp(0.0, 1.0));
        }
    }
    NvhCampbellViewState {
        vehicle_program: String::from("八百伏纯电驱总成台架方案"),
        current_rpm: 8400.0,
        dominant_order_label_zh: String::from("四十八阶高频啸叫"),
        dominant_level_dbfs: -14.2,
        whine_alert_active: true,
        rpm_rows: rows,
        freq_cols: cols,
        normalized_cells,
        order_cursors: vec![
            OrderCursorVm {
                order_ratio: 24.0,
                label_zh: String::from("二十四阶电磁力波"),
                level_dbfs: -21.4,
            },
            OrderCursorVm {
                order_ratio: 36.0,
                label_zh: String::from("三十六阶齿频谐波"),
                level_dbfs: -26.8,
            },
            OrderCursorVm {
                order_ratio: 48.0,
                label_zh: String::from("四十八阶高频啸叫"),
                level_dbfs: -14.2,
            },
            OrderCursorVm {
                order_ratio: 60.0,
                label_zh: String::from("六十阶逆变器边带"),
                level_dbfs: -29.5,
            },
        ],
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
            Draw2dCommand::Line { color, .. } | Draw2dCommand::Text { color, .. } => {
                assert!(matches!(color, Draw2dColor::Token(_)));
            }
            Draw2dCommand::Polyline { color, .. } => {
                assert!(matches!(color, Draw2dColor::Token(_)));
            }
            Draw2dCommand::FillPolygon { .. } => {
                assert!(false);
            }
            _ => {}
        }
    }
}

#[test]
fn four_themes_render_parity() {
    let state = build_fixture_state(24, 24);
    let viewport = CampbellViewport {
        width: 1280.0,
        height: 760.0,
    };
    let mut counts = Vec::new();
    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_nvh_campbell_waterfall_view(&state, viewport, theme);
        assert!(!cmds.is_empty());
        assert_eq!(cmds.len(), stats.total_commands);
        assert!(stats.cells_rendered > 0);
        assert!(stats.within_budget);
        assert!(stats.total_commands <= NVH_CAMPBELL_MAX_DRAW_COMMANDS);
        counts.push(stats.total_commands);
    }
    assert_eq!(counts[0], counts[1]);
    assert_eq!(counts[0], counts[2]);
    assert_eq!(counts[0], counts[3]);
}

#[test]
fn max_campbell_budget_cap() {
    let state = build_fixture_state(32, 32);
    let viewport = CampbellViewport {
        width: 1280.0,
        height: 760.0,
    };
    let (cmds, stats) = render_nvh_campbell_waterfall_view(&state, viewport, DawThemeId::Dark);
    assert!(!cmds.is_empty());
    assert_eq!(cmds.len(), stats.total_commands);
    assert!(stats.cells_rendered > 0);
    assert!(stats.within_budget);
    assert!(stats.total_commands <= NVH_CAMPBELL_MAX_DRAW_COMMANDS);
    assert_eq!(NVH_CAMPBELL_MAX_DRAW_COMMANDS, 1150);

    let dense_state = build_fixture_state(96, 128);
    let (dense_cmds, dense_stats) =
        render_nvh_campbell_waterfall_view(&dense_state, viewport, DawThemeId::Dark);
    assert_eq!(dense_cmds.len(), dense_stats.total_commands);
    assert!(dense_stats.within_budget);
    assert!(dense_stats.total_commands <= NVH_CAMPBELL_MAX_DRAW_COMMANDS);
}

#[test]
fn empty_waterfall_zh_copy() {
    let state = NvhCampbellViewState {
        vehicle_program: String::from("默认纯电驱总成台架方案"),
        current_rpm: 0.0,
        dominant_order_label_zh: String::new(),
        dominant_level_dbfs: -96.0,
        whine_alert_active: false,
        rpm_rows: 0,
        freq_cols: 0,
        normalized_cells: Vec::new(),
        order_cursors: Vec::new(),
    };
    let viewport = CampbellViewport {
        width: 1080.0,
        height: 660.0,
    };
    let (cmds, stats) = render_nvh_campbell_waterfall_view(&state, viewport, DawThemeId::Dark);
    assert_eq!(stats.cells_rendered, 0);
    assert!(stats.within_budget);
    let has_empty_copy = cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text == "当前暂无阶次跟踪瀑布图数据",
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
    let state = build_fixture_state(28, 28);
    let viewport = CampbellViewport {
        width: 1280.0,
        height: 760.0,
    };
    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_nvh_campbell_waterfall_view(&state, viewport, theme);
        assert!(stats.within_budget);
        assert_command_colors_token_only(&cmds);
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("nvh_campbell_waterfall_ui");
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
