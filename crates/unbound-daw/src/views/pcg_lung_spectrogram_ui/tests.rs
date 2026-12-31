use crate::views::studio_theme::DawThemeId;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::{
    CardiacEventMarkerVm, PCG_LUNG_MAX_DRAW_COMMANDS, PcgLungSpectrogramViewState, PcgLungViewport,
    UI_COPY_CATALOG, render_pcg_lung_spectrogram_view,
};

fn build_fixture_state(
    cols: usize,
    rows: usize,
    marker_count: usize,
    wheeze_active: bool,
    crackle_count: u32,
) -> PcgLungSpectrogramViewState {
    let mut normalized_cells = Vec::with_capacity(cols * rows);
    for r in 0..rows {
        let freq_norm = r as f32 / (rows.max(1) as f32);
        for c in 0..cols {
            let time_norm = c as f32 / (cols.max(1) as f32);
            let breath_wave = (time_norm * std::f32::consts::PI * 4.0).sin().abs();
            let base = (1.0 - freq_norm * 0.65) * (0.2 + 0.5 * breath_wave);
            let wheeze_ridge = if wheeze_active && (freq_norm - 0.58).abs() < 0.08 {
                0.42
            } else {
                0.0
            };
            let crackle_spike = if crackle_count > 0 && (c == 6 || c == 14 || c == 23) && r > 12 {
                0.35
            } else {
                0.0
            };
            normalized_cells.push((base + wheeze_ridge + crackle_spike).clamp(0.0, 1.0));
        }
    }

    let mut cardiac_envelope_norm = Vec::with_capacity(128);
    for idx in 0..128 {
        let phase = (idx as f32 / 128.0) * 6.0;
        let beat = phase.fract();
        let s1 = (-((beat - 0.14) / 0.045).powi(2)).exp() * 0.92;
        let s2 = (-((beat - 0.48) / 0.038).powi(2)).exp() * 0.66;
        let murmur = (-((beat - 0.31) / 0.075).powi(2)).exp() * 0.18;
        cardiac_envelope_norm.push((0.04 + s1 + s2 + murmur).clamp(0.0, 1.0));
    }

    let mut heart_markers = Vec::with_capacity(marker_count);
    for idx in 0..marker_count {
        let is_s1 = idx % 2 == 0;
        let cycle = (idx / 2) as f32;
        let nx = ((cycle + if is_s1 { 0.14 } else { 0.48 }) / 6.0).clamp(0.0, 1.0);
        heart_markers.push(CardiacEventMarkerVm {
            normalized_x: nx,
            is_first_heart_sound: is_s1,
            amplitude_norm: if is_s1 { 0.94 } else { 0.68 },
        });
    }

    PcgLungSpectrogramViewState {
        active_site_label_zh: String::from("二尖瓣心尖听诊区"),
        filter_mode_label_zh: String::from("宽频听诊模式"),
        heart_rate_bpm: 75.0,
        murmur_energy_ratio: 0.182,
        signal_quality_index: 0.92,
        wheeze_active,
        crackle_count,
        time_cols: cols,
        freq_rows: rows,
        normalized_cells,
        cardiac_envelope_norm,
        heart_markers,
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
    let state = build_fixture_state(32, 24, 12, true, 3);
    let viewport = PcgLungViewport {
        width: 1280.0,
        height: 760.0,
    };
    let mut counts = Vec::new();
    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_pcg_lung_spectrogram_view(&state, viewport, theme);
        assert!(!cmds.is_empty());
        assert_eq!(cmds.len(), stats.total_commands);
        assert_eq!(stats.cells_rendered, 768);
        assert!(stats.within_budget);
        assert!(stats.total_commands <= PCG_LUNG_MAX_DRAW_COMMANDS);
        counts.push(stats.total_commands);
    }
    assert_eq!(counts[0], counts[1]);
    assert_eq!(counts[0], counts[2]);
    assert_eq!(counts[0], counts[3]);
}

#[test]
fn max_spectrogram_budget_cap() {
    let state = build_fixture_state(32, 24, 24, true, 6);
    let viewport = PcgLungViewport {
        width: 1280.0,
        height: 760.0,
    };
    let (cmds, stats) = render_pcg_lung_spectrogram_view(&state, viewport, DawThemeId::Dark);
    assert!(!cmds.is_empty());
    assert_eq!(cmds.len(), stats.total_commands);
    assert_eq!(stats.cells_rendered, 768);
    assert!(stats.within_budget);
    assert!(stats.total_commands <= PCG_LUNG_MAX_DRAW_COMMANDS);
    assert_eq!(PCG_LUNG_MAX_DRAW_COMMANDS, 1150);
}

#[test]
fn empty_spectrogram_zh_copy() {
    let mut state = build_fixture_state(0, 0, 0, false, 0);
    state.cardiac_envelope_norm.clear();
    let viewport = PcgLungViewport {
        width: 1280.0,
        height: 760.0,
    };
    let (cmds, stats) = render_pcg_lung_spectrogram_view(&state, viewport, DawThemeId::Dark);
    assert_eq!(stats.cells_rendered, 0);
    assert!(stats.within_budget);
    let has_empty_copy = cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text == "当前暂无心肺听诊时频采集数据",
        _ => false,
    });
    assert!(has_empty_copy);
}

#[test]
fn no_rgba_token_only() {
    let state = build_fixture_state(32, 24, 12, true, 3);
    let viewport = PcgLungViewport {
        width: 1280.0,
        height: 760.0,
    };
    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_pcg_lung_spectrogram_view(&state, viewport, theme);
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
        .join("pcg_lung_spectrogram_ui");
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
