use std::path::Path;

use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::coalseam_rockburst_monitor_ui::{
    COALSEAM_W4_MAX_DRAW2D_OPS, CoalseamMonitorTab, CoalseamMonitorViewport,
    CoalseamRockburstMonitorViewState, UI_COPY_CATALOG, copy_text,
    render_coalseam_rockburst_monitor_view,
};
use crate::views::studio_theme::DawThemeId;

fn build_sample_state(
    bin_count: usize,
    tab: CoalseamMonitorTab,
) -> CoalseamRockburstMonitorViewState {
    let mut spectrum_bins_norm = Vec::with_capacity(bin_count);
    for idx in 0..bin_count {
        let phase = if bin_count > 1 {
            idx as f32 / (bin_count - 1) as f32
        } else {
            0.0
        };
        let wave = (0.28 + 0.58 * (phase * 7.5).sin().abs() + 0.14 * ((idx % 7) as f32 / 6.0))
            .clamp(0.05, 0.98);
        spectrum_bins_norm.push(wave);
    }

    CoalseamRockburstMonitorViewState {
        workface_code: String::from("3102综采工作面"),
        active_tab: tab,
        b_value: 0.62,
        energy_index: 2.85,
        event_rate_per_hour: 19.4,
        sta_lta_ratio: 4.15,
        hazard_label_zh: String::from(copy_text("grade_moderate")),
        burst_triggered: true,
        spectrum_bins_norm,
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
    let state = build_sample_state(32, CoalseamMonitorTab::FractureSpectrum);
    let viewport = CoalseamMonitorViewport::default();
    let mut expected_total: Option<usize> = None;

    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_coalseam_rockburst_monitor_view(&state, viewport, theme);
        assert!(!cmds.is_empty());
        assert!(stats.within_budget);
        assert_eq!(cmds.len(), stats.total_commands);
        assert_eq!(stats.bars_rendered, 32);
        match expected_total {
            Some(prev) => assert_eq!(prev, stats.total_commands),
            None => expected_total = Some(stats.total_commands),
        }
    }
}

#[test]
fn max_spectrum_draw2d_cap() {
    let state = build_sample_state(2048, CoalseamMonitorTab::FractureSpectrum);
    let viewport = CoalseamMonitorViewport::default();
    let (cmds, stats) = render_coalseam_rockburst_monitor_view(&state, viewport, DawThemeId::Dark);
    assert!(stats.within_budget);
    assert!(cmds.len() <= COALSEAM_W4_MAX_DRAW2D_OPS);
    assert_eq!(stats.total_commands, cmds.len());
    assert!(stats.bars_rendered <= 64);

    let trend_state = build_sample_state(2048, CoalseamMonitorTab::EnergyTrend);
    let (trend_cmds, trend_stats) =
        render_coalseam_rockburst_monitor_view(&trend_state, viewport, DawThemeId::HighContrast);
    assert!(trend_stats.within_budget);
    assert!(trend_cmds.len() <= COALSEAM_W4_MAX_DRAW2D_OPS);
    assert_eq!(trend_stats.total_commands, trend_cmds.len());
}

#[test]
fn ui_copy_catalog_pure_zh() {
    assert_eq!(UI_COPY_CATALOG.len(), 14);
    for &(_key, value) in UI_COPY_CATALOG {
        assert!(!value.is_empty());
        let has_cjk = value
            .chars()
            .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch));
        assert!(has_cjk);
        let has_ascii_alpha = value.chars().any(|ch| ch.is_ascii_alphabetic());
        assert!(!has_ascii_alpha);
    }

    let states = [
        build_sample_state(32, CoalseamMonitorTab::FractureSpectrum),
        build_sample_state(32, CoalseamMonitorTab::EnergyTrend),
        CoalseamRockburstMonitorViewState::empty(),
    ];
    let viewport = CoalseamMonitorViewport::default();
    for state in &states {
        let (cmds, _) = render_coalseam_rockburst_monitor_view(state, viewport, DawThemeId::Dark);
        for cmd in &cmds {
            if let Draw2dCommand::Text { text, .. } = cmd {
                let has_ascii_alpha = text.chars().any(|ch| ch.is_ascii_alphabetic());
                assert!(!has_ascii_alpha);
            }
        }
    }
}

#[test]
fn no_rgba_token_only() {
    let states = [
        build_sample_state(32, CoalseamMonitorTab::FractureSpectrum),
        build_sample_state(32, CoalseamMonitorTab::EnergyTrend),
        CoalseamRockburstMonitorViewState::empty(),
    ];
    let viewport = CoalseamMonitorViewport::default();
    for state in &states {
        for theme in DawThemeId::ALL {
            let (cmds, _) = render_coalseam_rockburst_monitor_view(state, viewport, theme);
            for cmd in &cmds {
                assert!(command_uses_only_tokens(cmd));
            }
        }
    }
}

#[test]
fn empty_state_render() {
    let state = CoalseamRockburstMonitorViewState::empty();
    assert!(state.is_empty());
    let viewport = CoalseamMonitorViewport::default();
    let (cmds, stats) = render_coalseam_rockburst_monitor_view(&state, viewport, DawThemeId::Light);
    assert!(stats.within_budget);
    assert_eq!(stats.bars_rendered, 0);
    assert_eq!(stats.total_commands, cmds.len());
    let empty_hint = copy_text("empty_telemetry");
    assert_eq!(empty_hint, "当前暂无井下微震检波器实时数据");
    let has_empty_hint = cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text.contains(empty_hint),
        _ => false,
    });
    assert!(has_empty_hint);
}

#[test]
fn nan_and_tiny_viewport_resilience() {
    let mut state = build_sample_state(16, CoalseamMonitorTab::EnergyTrend);
    state.b_value = f32::NAN;
    state.energy_index = f32::INFINITY;
    state.event_rate_per_hour = f32::NEG_INFINITY;
    state.sta_lta_ratio = f32::NAN;
    state.spectrum_bins_norm.push(f32::NAN);
    let viewport = CoalseamMonitorViewport {
        width: 0.0,
        height: -20.0,
    };
    let (cmds, stats) =
        render_coalseam_rockburst_monitor_view(&state, viewport, DawThemeId::WarmAnalog);
    assert!(!cmds.is_empty());
    assert!(stats.within_budget);
    assert_eq!(stats.total_commands, cmds.len());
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
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/views/coalseam_rockburst_monitor_ui");
    let files = ["mod.rs", "copy.rs", "state.rs", "render.rs", "tests.rs"];
    let forbidden_substrings = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("*", "/"),
        concat!("Draw2dColor", "::", "Rgba"),
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("trans", "mute"),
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
