use crate::views::studio_theme::DawThemeId;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::{
    BOREHOLE_LOG_MAX_DRAW_COMMANDS, BoreholeCblVdlLogViewState, BoreholeLogTab,
    BoreholeLogViewport, DepthLogSampleVm, UI_COPY_CATALOG, render_borehole_cbl_vdl_log_view,
};

fn build_fixture_state(
    vdl_rows: usize,
    vdl_cols: usize,
    stc_bins: usize,
    depth_count: usize,
    active_tab: BoreholeLogTab,
    mud_frame_locked: bool,
) -> BoreholeCblVdlLogViewState {
    let mut vdl_normalized_cells = Vec::with_capacity(vdl_rows * vdl_cols);
    for r in 0..vdl_rows {
        let depth_norm = r as f32 / vdl_rows.max(1) as f32;
        for c in 0..vdl_cols {
            let time_norm = c as f32 / vdl_cols.max(1) as f32;
            let casing_wave = (-(time_norm - 0.24).powi(2) / 0.008).exp()
                * (0.35 + 0.55 * (depth_norm * 5.2).sin().abs());
            let formation_arrival =
                (-(time_norm - (0.58 + 0.08 * (depth_norm * 3.1).sin())).powi(2) / 0.015).exp()
                    * (0.5 + 0.4 * (depth_norm * 7.4).cos().abs());
            let carrier =
                (casing_wave + formation_arrival) * (0.68 + 0.32 * (time_norm * 24.0).sin().abs());
            vdl_normalized_cells.push(carrier.clamp(0.0, 1.0));
        }
    }

    let mut stc_semblance_norm = Vec::with_capacity(stc_bins);
    for idx in 0..stc_bins {
        let x = idx as f32 / stc_bins.max(1) as f32;
        let peak_p = (-(x - 0.26).powi(2) / 0.006).exp() * 0.94;
        let peak_s = (-(x - 0.72).powi(2) / 0.009).exp() * 0.86;
        let floor = 0.08 + 0.06 * (x * 12.0).sin().abs();
        stc_semblance_norm.push((floor + peak_p + peak_s).clamp(0.0, 1.0));
    }

    let mut depth_samples = Vec::with_capacity(depth_count);
    for idx in 0..depth_count {
        let t = idx as f32 / depth_count.max(1) as f32;
        let depth_m = 2840.0 + t * 180.0;
        let bond_index =
            (0.86 - 0.38 * ((t * 4.5).sin().max(0.0)) + 0.1 * (t * 9.0).cos()).clamp(0.18, 0.98);
        let cbl_amplitude_norm = (1.0 - bond_index * 0.82).clamp(0.06, 0.95);
        let dt_p_us_m = 248.0 + 18.0 * (t * 6.0).sin();
        let dt_s_us_m = 432.0 + 26.0 * (t * 6.0 + 0.4).sin();
        depth_samples.push(DepthLogSampleVm {
            depth_m,
            cbl_amplitude_norm,
            bond_index,
            dt_p_us_m,
            dt_s_us_m,
        });
    }

    BoreholeCblVdlLogViewState {
        well_name_zh: String::from("川南页岩气平台三号水平井"),
        active_tab,
        current_depth_m: 2948.5,
        dt_compressional_us_m: 250.0,
        dt_shear_us_m: 433.0,
        current_bond_index: 0.84,
        current_cbl_mv: 12.6,
        mud_pulse_snr_db: 16.4,
        mud_frame_locked,
        vdl_rows,
        vdl_cols,
        vdl_normalized_cells,
        stc_semblance_norm,
        depth_samples,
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
    let state = build_fixture_state(32, 24, 48, 64, BoreholeLogTab::CblVdlImaging, true);
    let viewport = BoreholeLogViewport {
        width: 1280.0,
        height: 760.0,
    };
    let mut counts = Vec::new();
    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_borehole_cbl_vdl_log_view(&state, viewport, theme);
        assert!(!cmds.is_empty());
        assert_eq!(cmds.len(), stats.total_commands);
        assert_eq!(stats.cells_rendered, 768);
        assert_eq!(stats.depth_points_rendered, 64);
        assert!(stats.within_budget);
        assert!(stats.total_commands <= BOREHOLE_LOG_MAX_DRAW_COMMANDS);
        counts.push(stats.total_commands);
    }
    assert_eq!(counts[0], counts[1]);
    assert_eq!(counts[0], counts[2]);
    assert_eq!(counts[0], counts[3]);
}

#[test]
fn max_vdl_and_stc_budget_cap() {
    let state = build_fixture_state(32, 24, 48, 64, BoreholeLogTab::CblVdlImaging, true);
    let viewport = BoreholeLogViewport {
        width: 1280.0,
        height: 760.0,
    };
    let (cmds, stats) = render_borehole_cbl_vdl_log_view(&state, viewport, DawThemeId::Dark);
    assert_eq!(cmds.len(), stats.total_commands);
    assert_eq!(stats.cells_rendered, 768);
    assert_eq!(stats.depth_points_rendered, 64);
    assert!(stats.within_budget);
    assert!(stats.total_commands <= BOREHOLE_LOG_MAX_DRAW_COMMANDS);
    assert_eq!(BOREHOLE_LOG_MAX_DRAW_COMMANDS, 1150);

    let oversize = build_fixture_state(48, 36, 96, 128, BoreholeLogTab::StcSlownessMap, false);
    let (over_cmds, over_stats) =
        render_borehole_cbl_vdl_log_view(&oversize, viewport, DawThemeId::Dark);
    assert_eq!(over_cmds.len(), over_stats.total_commands);
    assert_eq!(over_stats.cells_rendered, 768);
    assert_eq!(over_stats.depth_points_rendered, 64);
    assert!(over_stats.within_budget);
    assert!(over_stats.total_commands <= BOREHOLE_LOG_MAX_DRAW_COMMANDS);
}

#[test]
fn empty_well_log_zh_copy() {
    let state = build_fixture_state(0, 0, 0, 0, BoreholeLogTab::CblVdlImaging, false);
    let viewport = BoreholeLogViewport {
        width: 1280.0,
        height: 760.0,
    };
    let (cmds, stats) = render_borehole_cbl_vdl_log_view(&state, viewport, DawThemeId::Dark);
    assert_eq!(stats.cells_rendered, 0);
    assert_eq!(stats.depth_points_rendered, 0);
    assert!(stats.within_budget);
    let has_empty_copy = cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text == "当前暂无随钻声波与固井变密度测井数据",
        _ => false,
    });
    assert!(has_empty_copy);
}

#[test]
fn no_rgba_token_only() {
    let state = build_fixture_state(32, 24, 48, 64, BoreholeLogTab::CblVdlImaging, true);
    let viewport = BoreholeLogViewport {
        width: 1280.0,
        height: 760.0,
    };
    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_borehole_cbl_vdl_log_view(&state, viewport, theme);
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
        .join("borehole_cbl_vdl_log_ui");
    let slash_slash = ["/", "/"].concat();
    let slash_star = ["/", "*"].concat();
    let star_slash = ["*", "/"].concat();
    let rgba_ctor = ["Draw2dColor", "::", "Rgba"].concat();
    let kw_u = ["un", "safe"].concat();
    let kw_e = ["ex", "tern"].concat();
    let kw_tr = ["trans", "mute"].concat();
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
        assert!(!content.contains(&kw_tr));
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
