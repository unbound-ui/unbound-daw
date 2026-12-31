use std::path::Path;

use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::DawThemeId;
use crate::views::uav_harmonic_doa_radar_ui::{
    UAV_RADAR_MAX_DRAW_COMMANDS, UI_COPY_CATALOG, UavHarmonicDoaRadarViewState, UavRadarTab,
    UavRadarTargetVm, UavRadarViewport, copy_text, render_uav_harmonic_doa_radar_view,
};

fn build_sample_state(bin_count: usize, target_count: usize) -> UavHarmonicDoaRadarViewState {
    let mut bins = Vec::with_capacity(bin_count);
    for idx in 0..bin_count {
        let harmonic_peak = if idx == 6 || idx == 12 || idx == 18 || idx == 24 || idx == 30 {
            0.88 - (idx as f32 * 0.01)
        } else {
            0.12 + 0.16 * (idx as f32 * 0.57).sin().abs()
        };
        bins.push(harmonic_peak.clamp(0.05, 1.0));
    }

    let mut targets = Vec::with_capacity(target_count);
    for idx in 0..target_count {
        let angle = -135.0 + (idx as f32 * 29.0) % 270.0;
        let range_norm = 0.22 + ((idx % 5) as f32 * 0.15);
        targets.push(UavRadarTargetVm {
            target_id: (idx + 1) as u64,
            label_zh: format!("目标{}", idx + 1),
            azimuth_deg: angle,
            normalized_range: range_norm,
            critical: idx % 4 == 0,
        });
    }

    UavHarmonicDoaRadarViewState {
        zone_name_zh: String::from("重点设施低空防区一号"),
        active_tab: UavRadarTab::PolarDoaRadar,
        detected_bpf_hz: 200.4,
        comb_snr_db: 16.8,
        azimuth_deg: 38.5,
        estimated_range_m: 145.0,
        matched_harmonics: 5,
        alert_active: true,
        spectrum_bins_norm: bins,
        targets,
    }
}

fn is_token_only(color: &Draw2dColor) -> bool {
    matches!(color, Draw2dColor::Token(_))
}

fn command_uses_only_tokens(cmd: &Draw2dCommand) -> bool {
    match cmd {
        Draw2dCommand::Rect { fill, stroke, .. } => is_token_only(fill) && is_token_only(stroke),
        Draw2dCommand::RoundedRect { fill, stroke, .. } => {
            is_token_only(fill) && is_token_only(stroke)
        }
        Draw2dCommand::Circle { fill, stroke, .. } => is_token_only(fill) && is_token_only(stroke),
        Draw2dCommand::Line { color, .. } => is_token_only(color),
        Draw2dCommand::Polyline { color, .. } => is_token_only(color),
        Draw2dCommand::Text { color, .. } => is_token_only(color),
        _ => true,
    }
}

#[test]
fn four_themes_render_parity() {
    let state = build_sample_state(48, 8);
    let viewport = UavRadarViewport::default();
    let mut expected_count: Option<usize> = None;

    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_uav_harmonic_doa_radar_view(&state, viewport, theme);
        assert!(!cmds.is_empty());
        assert!(stats.within_budget);
        assert_eq!(cmds.len(), stats.total_commands);
        match expected_count {
            Some(prev) => assert_eq!(prev, stats.total_commands),
            None => expected_count = Some(stats.total_commands),
        }
    }

    let mut spectrum_state = state;
    spectrum_state.active_tab = UavRadarTab::HarmonicCombSpectrum;
    let mut spectrum_count: Option<usize> = None;
    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_uav_harmonic_doa_radar_view(&spectrum_state, viewport, theme);
        assert!(!cmds.is_empty());
        assert!(stats.within_budget);
        match spectrum_count {
            Some(prev) => assert_eq!(prev, stats.total_commands),
            None => spectrum_count = Some(stats.total_commands),
        }
    }
}

#[test]
fn max_radar_targets_and_spectrum_budget_cap() {
    let state = build_sample_state(48, 16);
    let viewport = UavRadarViewport::default();
    let (cmds, stats) = render_uav_harmonic_doa_radar_view(&state, viewport, DawThemeId::Dark);
    assert!(stats.within_budget);
    assert!(cmds.len() <= UAV_RADAR_MAX_DRAW_COMMANDS);
    assert_eq!(stats.targets_rendered, 16);
    assert_eq!(stats.bins_rendered, 48);

    let oversized = build_sample_state(96, 32);
    let (over_cmds, over_stats) =
        render_uav_harmonic_doa_radar_view(&oversized, viewport, DawThemeId::HighContrast);
    assert!(over_stats.within_budget);
    assert!(over_cmds.len() <= UAV_RADAR_MAX_DRAW_COMMANDS);
    assert!(over_stats.targets_rendered <= 16);
    assert!(over_stats.bins_rendered <= 48);
}

#[test]
fn empty_radar_zh_copy() {
    let state = UavHarmonicDoaRadarViewState::empty();
    let viewport = UavRadarViewport::default();
    let (cmds, stats) = render_uav_harmonic_doa_radar_view(&state, viewport, DawThemeId::Dark);
    assert!(stats.within_budget);
    let expected = copy_text("empty_radar");
    assert_eq!(expected, "当前暂无低空无人机声学阵列数据");
    let found = cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text.contains(expected),
        _ => false,
    });
    assert!(found);
}

#[test]
fn no_rgba_token_only() {
    let states = [
        build_sample_state(48, 16),
        UavHarmonicDoaRadarViewState::empty(),
    ];
    let viewport = UavRadarViewport::default();
    for state in &states {
        for theme in DawThemeId::ALL {
            let (cmds, _) = render_uav_harmonic_doa_radar_view(state, viewport, theme);
            for cmd in &cmds {
                assert!(command_uses_only_tokens(cmd));
            }
        }
    }
}

#[test]
fn ui_copy_pure_zh_guard() {
    assert_eq!(UI_COPY_CATALOG.len(), 12);
    for &(_key, value) in UI_COPY_CATALOG {
        assert!(!value.is_empty());
        let has_cjk = value
            .chars()
            .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch));
        assert!(has_cjk);
        let has_ascii_alpha = value.chars().any(|ch| ch.is_ascii_alphabetic());
        assert!(!has_ascii_alpha);
    }
}

fn contains_standalone_ident(source: &str, ident: &str) -> bool {
    let bytes = source.as_bytes();
    let needle = ident.as_bytes();
    if needle.is_empty() || bytes.len() < needle.len() {
        return false;
    }
    let is_ident_byte = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut pos = 0usize;
    while pos + needle.len() <= bytes.len() {
        if &bytes[pos..pos + needle.len()] == needle {
            let left_ok = pos == 0 || !is_ident_byte(bytes[pos - 1]);
            let right_ok =
                pos + needle.len() == bytes.len() || !is_ident_byte(bytes[pos + needle.len()]);
            if left_ok && right_ok {
                return true;
            }
        }
        pos += 1;
    }
    false
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/views/uav_harmonic_doa_radar_ui");
    let files = ["mod.rs", "copy.rs", "state.rs", "render.rs", "tests.rs"];
    let forbidden_substrings = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("*", "/"),
        concat!("Draw2dColor", "::", "Rgba"),
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("un", "wrap("),
        concat!("ex", "pect("),
        concat!("pan", "ic!("),
        concat!("to", "do!("),
        concat!("unimple", "mented!("),
    ];
    let forbidden_ident = concat!("ge", "n");

    for file in files {
        let path = dir.join(file);
        let content = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(_) => {
                assert!(false);
                String::new()
            }
        };
        for needle in forbidden_substrings {
            assert!(!content.contains(needle));
        }
        assert!(!contains_standalone_ident(&content, forbidden_ident));
    }
}
