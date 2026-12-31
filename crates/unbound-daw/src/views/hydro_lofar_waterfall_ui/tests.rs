use crate::views::studio_theme::DawThemeId;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::{
    HYDRO_LOFAR_MAX_DRAW_COMMANDS, HydroLofarViewState, TonalMarkerVm, UI_COPY_CATALOG,
    WaterfallViewport, render_hydro_lofar_waterfall_view,
};

fn build_fixture_state(bins: usize, rows: usize) -> HydroLofarViewState {
    let mut normalized_cells = Vec::with_capacity(bins.saturating_mul(rows));
    for r in 0..rows {
        for c in 0..bins {
            let t = (r as f32) / (rows.max(1) as f32);
            let f = (c as f32) / (bins.max(1) as f32);
            let base = (0.15 + 0.55 * (1.0 - t) * (1.0 - (f - 0.35).abs())).clamp(0.0, 1.0);
            let tonal = if (f - 0.22).abs() < 0.03 || (f - 0.64).abs() < 0.025 {
                0.35
            } else {
                0.0
            };
            normalized_cells.push((base + tonal).clamp(0.0, 1.0));
        }
    }
    HydroLofarViewState {
        array_name: String::from("八元拖曳线列阵"),
        sound_speed_m_s: 1507.4,
        beam_rms_dbfs: -24.6,
        snr_estimate_db: 14.2,
        transient_events: 3,
        bin_count: bins,
        row_count: rows,
        normalized_cells,
        tonal_markers: vec![
            TonalMarkerVm {
                frequency_hz: 120.0,
                amplitude_db: 16.4,
                label_zh: String::from("轴频基波线谱"),
            },
            TonalMarkerVm {
                frequency_hz: 360.0,
                amplitude_db: 12.1,
                label_zh: String::from("叶频三次谐波"),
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
            Draw2dCommand::FillPolygon { fill, stroke, .. } => {
                assert!(matches!(fill, Draw2dColor::Token(_)));
                assert!(matches!(stroke, Draw2dColor::Token(_)));
            }
            _ => {}
        }
    }
}

#[test]
fn four_themes_render_parity() {
    let state = build_fixture_state(16, 12);
    let viewport = WaterfallViewport {
        width: 1120.0,
        height: 680.0,
    };
    let mut counts = Vec::new();
    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_hydro_lofar_waterfall_view(&state, viewport, theme);
        assert!(!cmds.is_empty());
        assert_eq!(cmds.len(), stats.total_commands);
        assert!(stats.cells_rendered > 0);
        assert!(stats.within_budget);
        assert!(stats.total_commands <= HYDRO_LOFAR_MAX_DRAW_COMMANDS);
        counts.push(stats.total_commands);
    }
    assert_eq!(counts[0], counts[1]);
    assert_eq!(counts[0], counts[2]);
    assert_eq!(counts[0], counts[3]);
}

#[test]
fn max_waterfall_budget_cap() {
    let state = build_fixture_state(128, 96);
    let viewport = WaterfallViewport {
        width: 1280.0,
        height: 760.0,
    };
    let (cmds, stats) = render_hydro_lofar_waterfall_view(&state, viewport, DawThemeId::Dark);
    assert!(!cmds.is_empty());
    assert_eq!(cmds.len(), stats.total_commands);
    assert!(stats.cells_rendered > 0);
    assert!(stats.within_budget);
    assert!(stats.total_commands <= HYDRO_LOFAR_MAX_DRAW_COMMANDS);
    assert_eq!(HYDRO_LOFAR_MAX_DRAW_COMMANDS, 1150);
}

#[test]
fn empty_waterfall_zh_copy() {
    let state = HydroLofarViewState {
        array_name: String::from("一号阵列"),
        sound_speed_m_s: 1500.0,
        beam_rms_dbfs: -96.0,
        snr_estimate_db: 0.0,
        transient_events: 0,
        bin_count: 0,
        row_count: 0,
        normalized_cells: Vec::new(),
        tonal_markers: Vec::new(),
    };
    let viewport = WaterfallViewport {
        width: 960.0,
        height: 600.0,
    };
    let (cmds, stats) = render_hydro_lofar_waterfall_view(&state, viewport, DawThemeId::Dark);
    assert_eq!(stats.cells_rendered, 0);
    assert!(stats.within_budget);
    let has_empty_copy = cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text == "当前暂无水听器瀑布数据",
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
    let state = build_fixture_state(24, 18);
    let viewport = WaterfallViewport {
        width: 1080.0,
        height: 660.0,
    };
    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_hydro_lofar_waterfall_view(&state, viewport, theme);
        assert!(stats.within_budget);
        assert_command_colors_token_only(&cmds);
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("hydro_lofar_waterfall_ui");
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
