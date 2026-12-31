use crate::views::studio_theme::DawThemeId;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::{
    MAX_RADAR_TARGETS, MAX_SPECTRUM_BINS, UAV_RADAR_MAX_DRAW_COMMANDS, UI_COPY_CATALOG,
    UavHarmonicDoaRadarViewState, UavRadarTab, UavRadarTargetVm, UavRadarViewport,
    render_uav_harmonic_doa_radar_view,
};

fn build_fixture_state(
    bin_count: usize,
    target_count: usize,
    active_tab: UavRadarTab,
    alert_active: bool,
) -> UavHarmonicDoaRadarViewState {
    let mut spectrum_bins_norm = Vec::with_capacity(bin_count);
    for idx in 0..bin_count {
        let t = idx as f32 / bin_count.max(1) as f32;
        let harmonic_spike = if idx % 6 == 2 { 0.88 } else { 0.22 };
        let wave = (t * 14.0).sin().abs() * 0.24;
        spectrum_bins_norm.push((harmonic_spike * 0.72 + wave).clamp(0.0, 1.0));
    }

    let mut targets = Vec::with_capacity(target_count);
    for idx in 0..target_count {
        let frac = idx as f32 / target_count.max(1) as f32;
        targets.push(UavRadarTargetVm {
            target_id: (idx + 1) as u64,
            label_zh: format!("目标{}", idx + 1),
            azimuth_deg: -165.0 + frac * 330.0,
            normalized_range: (0.18 + frac * 0.76).clamp(0.0, 1.0),
            critical: idx % 4 == 0,
        });
    }

    UavHarmonicDoaRadarViewState {
        zone_name_zh: String::from("低空多旋翼声学警戒监测网"),
        active_tab,
        detected_bpf_hz: 200.0,
        comb_snr_db: 14.8,
        azimuth_deg: 36.5,
        estimated_range_m: 185.0,
        matched_harmonics: 5,
        alert_active,
        spectrum_bins_norm,
        targets,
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
    let viewport = UavRadarViewport {
        width: 1280.0,
        height: 760.0,
    };
    for tab in [
        UavRadarTab::PolarDoaRadar,
        UavRadarTab::HarmonicCombSpectrum,
    ] {
        let state = build_fixture_state(MAX_SPECTRUM_BINS, MAX_RADAR_TARGETS, tab, true);
        let mut counts = Vec::new();
        for theme in DawThemeId::ALL {
            let (cmds, stats) = render_uav_harmonic_doa_radar_view(&state, viewport, theme);
            assert!(!cmds.is_empty());
            assert_eq!(cmds.len(), stats.total_commands);
            assert_eq!(stats.targets_rendered, MAX_RADAR_TARGETS);
            assert_eq!(stats.bins_rendered, MAX_SPECTRUM_BINS);
            assert!(stats.within_budget);
            assert!(stats.total_commands <= UAV_RADAR_MAX_DRAW_COMMANDS);
            counts.push(stats.total_commands);
        }
        assert_eq!(counts[0], counts[1]);
        assert_eq!(counts[0], counts[2]);
        assert_eq!(counts[0], counts[3]);
    }
}

#[test]
fn max_radar_targets_and_spectrum_budget_cap() {
    let viewport = UavRadarViewport {
        width: 1280.0,
        height: 760.0,
    };
    let full = build_fixture_state(
        MAX_SPECTRUM_BINS,
        MAX_RADAR_TARGETS,
        UavRadarTab::PolarDoaRadar,
        true,
    );
    let (full_cmds, full_stats) =
        render_uav_harmonic_doa_radar_view(&full, viewport, DawThemeId::Dark);
    assert_eq!(full_cmds.len(), full_stats.total_commands);
    assert_eq!(full_stats.targets_rendered, 16);
    assert_eq!(full_stats.bins_rendered, 48);
    assert!(full_stats.within_budget);
    assert_eq!(UAV_RADAR_MAX_DRAW_COMMANDS, 1150);
    assert!(full_stats.total_commands <= UAV_RADAR_MAX_DRAW_COMMANDS);

    let oversize = build_fixture_state(96, 32, UavRadarTab::HarmonicCombSpectrum, true);
    let (over_cmds, over_stats) =
        render_uav_harmonic_doa_radar_view(&oversize, viewport, DawThemeId::Dark);
    assert_eq!(over_cmds.len(), over_stats.total_commands);
    assert_eq!(over_stats.targets_rendered, 16);
    assert_eq!(over_stats.bins_rendered, 48);
    assert!(over_stats.within_budget);
    assert!(over_stats.total_commands <= UAV_RADAR_MAX_DRAW_COMMANDS);
}

#[test]
fn empty_radar_zh_copy() {
    let state = build_fixture_state(0, 0, UavRadarTab::PolarDoaRadar, false);
    let viewport = UavRadarViewport {
        width: 1280.0,
        height: 760.0,
    };
    let (cmds, stats) = render_uav_harmonic_doa_radar_view(&state, viewport, DawThemeId::Dark);
    assert_eq!(stats.targets_rendered, 0);
    assert_eq!(stats.bins_rendered, 0);
    assert!(stats.within_budget);
    let has_empty_copy = cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text == "当前暂无低空无人机声学阵列数据",
        _ => false,
    });
    assert!(has_empty_copy);
}

#[test]
fn no_rgba_token_only() {
    let state = build_fixture_state(
        MAX_SPECTRUM_BINS,
        MAX_RADAR_TARGETS,
        UavRadarTab::PolarDoaRadar,
        true,
    );
    let viewport = UavRadarViewport {
        width: 1280.0,
        height: 760.0,
    };
    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_uav_harmonic_doa_radar_view(&state, viewport, theme);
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
        .join("uav_harmonic_doa_radar_ui");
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
