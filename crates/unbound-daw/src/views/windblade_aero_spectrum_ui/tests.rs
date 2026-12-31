use crate::views::studio_theme::DawThemeId;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::{
    COMBINED_MAX_DRAW2D_COMMANDS, Iec61400BandVm, TonalityStatusVm, UI_COPY_CATALOG,
    W4_MAX_DRAW2D_COMMANDS, W5_MAX_DRAW2D_COMMANDS, WindBinPointVm, WindbladeAeroSpectrumViewState,
    WindbladeViewport, build_transparent_fill, render_windblade_aero_spectrum_view,
};

fn build_fixture_state(
    band_count: usize,
    wind_count: usize,
    cols: usize,
    rows: usize,
) -> WindbladeAeroSpectrumViewState {
    let freqs: [f32; 27] = [
        20.0, 25.0, 31.5, 40.0, 50.0, 63.0, 80.0, 100.0, 125.0, 160.0, 200.0, 250.0, 315.0, 400.0,
        500.0, 630.0, 800.0, 1000.0, 1250.0, 1600.0, 2000.0, 2500.0, 3150.0, 4000.0, 5000.0,
        6300.0, 8000.0,
    ];
    let mut third_octave_bands = Vec::with_capacity(band_count);
    for (idx, &hz) in freqs.iter().take(band_count).enumerate() {
        let shape = (idx as f32 / 26.0 * std::f32::consts::PI).sin();
        let icing_bump = if (17..=21).contains(&idx) { 8.5 } else { 0.0 };
        let lwa = 76.0 + shape * 20.0 + icing_bump;
        third_octave_bands.push(Iec61400BandVm {
            center_hz: hz,
            lwa_db: lwa,
            peak_lwa_db: (lwa + 3.2).min(114.0),
        });
    }

    let mut wind_bin_curve = Vec::with_capacity(wind_count);
    for idx in 0..wind_count {
        let ws = (3 + idx) as u8;
        let lwa = 96.2 + idx as f32 * 1.15;
        wind_bin_curve.push(WindBinPointVm {
            wind_speed_ms: ws,
            lwa_db: lwa,
            reference_limit_db: 105.5,
        });
    }

    let mut heatmap_cells = Vec::with_capacity(cols * rows);
    for r in 0..rows {
        let fn_norm = r as f32 / rows.max(1) as f32;
        for c in 0..cols {
            let tn_norm = c as f32 / cols.max(1) as f32;
            let wave = (tn_norm * std::f32::consts::PI * 6.0).sin() * 0.5 + 0.5;
            let ridge = if (fn_norm - 0.56).abs() < 0.12 {
                0.35
            } else {
                0.0
            };
            heatmap_cells
                .push((0.18 + 0.45 * wave * (1.0 - fn_norm * 0.5) + ridge).clamp(0.0, 1.0));
        }
    }

    let mut modulation_envelope_norm = Vec::with_capacity(48);
    for i in 0..48 {
        let phase = i as f32 / 48.0 * std::f32::consts::PI * 10.0;
        modulation_envelope_norm.push((0.5 + 0.34 * phase.sin()).clamp(0.0, 1.0));
    }

    WindbladeAeroSpectrumViewState {
        turbine_label_zh: String::from("风电一号机组"),
        site_label_zh: String::from("北区高地一号测风点"),
        apparent_sound_power_lwa_db: 104.6,
        tonal_audibility_db: 2.8,
        bpf_modulation_depth_db: 7.4,
        active_wind_bin_ms: 8,
        tonality_status: TonalityStatusVm::Marginal,
        tip_vortex_index: 0.64,
        erosion_index: 0.38,
        icing_index: 0.58,
        hub_height_m: 110.0,
        rotor_diameter_m: 155.0,
        slant_distance_m: 186.5,
        ground_plate_correction_db: 6.0,
        air_density_kg_m3: 1.242,
        third_octave_bands,
        wind_bin_curve,
        heatmap_cols: cols,
        heatmap_rows: rows,
        heatmap_cells,
        modulation_envelope_norm,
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
    let state = build_fixture_state(27, 10, 24, 16);
    let viewport = WindbladeViewport {
        width: 1280.0,
        height: 760.0,
    };
    let mut counts = Vec::new();
    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_windblade_aero_spectrum_view(&state, viewport, theme);
        assert!(!cmds.is_empty());
        assert_eq!(cmds.len(), stats.total_commands);
        assert_eq!(stats.bands_rendered, 27);
        assert_eq!(stats.wind_bins_rendered, 10);
        assert_eq!(stats.heatmap_cells_rendered, 384);
        assert!(stats.within_budget);
        assert!(stats.total_commands <= W4_MAX_DRAW2D_COMMANDS);
        counts.push(stats.total_commands);
    }
    assert_eq!(counts[0], counts[1]);
    assert_eq!(counts[0], counts[2]);
    assert_eq!(counts[0], counts[3]);
}

#[test]
fn max_budget_cap_and_joint_limit() {
    let state = build_fixture_state(27, 10, 24, 16);
    let viewport = WindbladeViewport {
        width: 1280.0,
        height: 760.0,
    };
    let (cmds, stats) = render_windblade_aero_spectrum_view(&state, viewport, DawThemeId::Dark);
    assert_eq!(cmds.len(), stats.total_commands);
    assert!(stats.within_budget);
    assert!(stats.total_commands <= W4_MAX_DRAW2D_COMMANDS);
    assert_eq!(W4_MAX_DRAW2D_COMMANDS, 1150);
    assert_eq!(W5_MAX_DRAW2D_COMMANDS, 950);
    assert_eq!(COMBINED_MAX_DRAW2D_COMMANDS, 2100);
    assert!(W4_MAX_DRAW2D_COMMANDS + W5_MAX_DRAW2D_COMMANDS <= COMBINED_MAX_DRAW2D_COMMANDS);
}

#[test]
fn empty_state_zh_copy() {
    let mut state = build_fixture_state(0, 0, 0, 0);
    state.modulation_envelope_norm.clear();
    let viewport = WindbladeViewport {
        width: 1280.0,
        height: 760.0,
    };
    let (cmds, stats) = render_windblade_aero_spectrum_view(&state, viewport, DawThemeId::Dark);
    assert_eq!(stats.bands_rendered, 0);
    assert_eq!(stats.wind_bins_rendered, 0);
    assert_eq!(stats.heatmap_cells_rendered, 0);
    assert!(stats.within_budget);
    let has_empty_spectrum = cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text == "当前暂无风电叶片气动声学监测数据",
        _ => false,
    });
    let has_empty_curve = cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text == "当前暂无参考风速声功率归一化数据",
        _ => false,
    });
    let has_empty_heatmap = cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text == "当前暂无叶尖涡噪时频调制数据",
        _ => false,
    });
    assert!(has_empty_spectrum);
    assert!(has_empty_curve);
    assert!(has_empty_heatmap);
}

#[test]
fn no_rgba_token_only() {
    assert_eq!(build_transparent_fill(), Draw2dColor::Token(Token::NONE));
    let state = build_fixture_state(27, 10, 24, 16);
    let viewport = WindbladeViewport {
        width: 1280.0,
        height: 760.0,
    };
    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_windblade_aero_spectrum_view(&state, viewport, theme);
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
        .join("windblade_aero_spectrum_ui");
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
