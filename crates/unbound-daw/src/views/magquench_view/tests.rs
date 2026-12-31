use std::path::Path;

use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::magquench_view::{
    MAGQUENCH_VIEW_MAX_DRAW_COMMANDS, MagquenchMonitorTab, MagquenchMonitorViewState,
    MagquenchMonitorViewport, UI_COPY_CATALOG, copy_text, render_magquench_monitor_view,
};
use crate::views::studio_theme::DawThemeId;

fn build_sample_state(sector_count: usize, bin_count: usize) -> MagquenchMonitorViewState {
    let mut sector_heat_norm = Vec::with_capacity(sector_count);
    for idx in 0..sector_count {
        let phase = idx as f32 / sector_count.max(1) as f32;
        let heat = (0.16 + 0.80 * (phase * 7.2).sin().abs()).clamp(0.04, 0.98);
        sector_heat_norm.push(heat);
    }
    let mut spectrum_bins_norm = Vec::with_capacity(bin_count);
    for idx in 0..bin_count {
        let phase = idx as f32 / bin_count.max(1) as f32;
        let energy = (0.14 + 0.82 * (phase * 11.3).cos().abs()).clamp(0.05, 0.99);
        spectrum_bins_norm.push(energy);
    }
    MagquenchMonitorViewState {
        magnet_name_zh: String::from("高场超导环向场线圈三号装置"),
        active_tab: MagquenchMonitorTab::SectorEventMap,
        current_a: 14850.5,
        felicity_ratio: 0.842,
        boiling_floor_db: -34.6,
        burst_count_block: 14,
        boiling_onset_active: true,
        risk_label_zh: String::from(copy_text("risk_warning")),
        spectrum_bins_norm,
        sector_heat_norm,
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
    let state = build_sample_state(24, 32);
    let viewport = MagquenchMonitorViewport::default_desktop();
    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    let mut baseline: Option<usize> = None;
    for theme in themes {
        let (commands, stats) = render_magquench_monitor_view(&state, viewport, theme);
        assert_eq!(commands.len(), stats.total_commands);
        assert!(stats.within_budget);
        assert!(stats.total_commands <= MAGQUENCH_VIEW_MAX_DRAW_COMMANDS);
        assert_eq!(stats.sectors_rendered, 24);
        assert_eq!(stats.spectrum_bars_rendered, 32);
        match baseline {
            None => baseline = Some(stats.total_commands),
            Some(expected) => assert_eq!(stats.total_commands, expected),
        }
    }
}

#[test]
fn max_sectors_and_spectrum_budget_cap() {
    let mut state = build_sample_state(128, 256);
    state.active_tab = MagquenchMonitorTab::AcousticEmissionSpectrum;
    let viewport = MagquenchMonitorViewport::default_desktop();
    let (commands, stats) = render_magquench_monitor_view(&state, viewport, DawThemeId::Dark);
    assert_eq!(commands.len(), stats.total_commands);
    assert!(stats.total_commands > 0);
    assert!(stats.within_budget);
    assert!(stats.total_commands <= MAGQUENCH_VIEW_MAX_DRAW_COMMANDS);
    assert_eq!(stats.sectors_rendered, 32);
    assert_eq!(stats.spectrum_bars_rendered, 64);
    println!(
        "magquench_w4_max_load_commands={} sectors={} spectrum_bars={}",
        stats.total_commands, stats.sectors_rendered, stats.spectrum_bars_rendered
    );
}

#[test]
fn no_rgba_token_none_only() {
    let state = build_sample_state(32, 64);
    let viewport = MagquenchMonitorViewport::default_desktop();
    for theme in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        let (commands, _) = render_magquench_monitor_view(&state, viewport, theme);
        for cmd in &commands {
            assert!(command_uses_only_tokens(cmd));
        }
    }
}

#[test]
fn ui_copy_catalog_pure_zh() {
    assert_eq!(UI_COPY_CATALOG.len(), 14);
    for &(key, val) in UI_COPY_CATALOG {
        assert!(!key.is_empty());
        assert!(!val.is_empty());
        assert!(val.chars().all(|ch| !ch.is_ascii_alphabetic()));
    }
    assert_eq!(copy_text("panel_title"), "超导磁体失超声发射监测台");
    assert_eq!(copy_text("empty_telemetry"), "当前暂无超导磁体声发射数据");
}

#[test]
fn empty_telemetry_state() {
    let state = MagquenchMonitorViewState::empty();
    let viewport = MagquenchMonitorViewport::default_desktop();
    let (commands, stats) = render_magquench_monitor_view(&state, viewport, DawThemeId::Dark);
    assert_eq!(commands.len(), stats.total_commands);
    assert!(stats.within_budget);
    assert_eq!(stats.sectors_rendered, 0);
    assert_eq!(stats.spectrum_bars_rendered, 0);
    let expected = copy_text("empty_telemetry");
    let found = commands.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text == expected,
        _ => false,
    });
    assert!(found);
}

fn contains_ident(haystack: &str, target: &str) -> bool {
    let bytes = haystack.as_bytes();
    let t_bytes = target.as_bytes();
    if t_bytes.is_empty() || bytes.len() < t_bytes.len() {
        return false;
    }
    let is_word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut i = 0;
    while i + t_bytes.len() <= bytes.len() {
        if &bytes[i..i + t_bytes.len()] == t_bytes {
            let left_ok = i == 0 || !is_word(bytes[i - 1]);
            let right_ok = i + t_bytes.len() == bytes.len() || !is_word(bytes[i + t_bytes.len()]);
            if left_ok && right_ok {
                return true;
            }
        }
        i += 1;
    }
    false
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("magquench_view");
    let banned_substrings = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("*", "/"),
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("trans", "mute"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("un", "wrap("),
        concat!("ex", "pect("),
        concat!("pan", "ic!"),
        concat!("to", "do!"),
        concat!("unimple", "mented!"),
        concat!("unreach", "able!"),
        concat!("Draw2dColor::", "Rgba"),
    ];
    let gen_ident = concat!("g", "en");
    let entries = std::fs::read_dir(&dir);
    assert!(entries.is_ok());
    if let Ok(read_dir) = entries {
        for entry in read_dir.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("rs") {
                let text = std::fs::read_to_string(&path).unwrap_or_default();
                assert!(!text.is_empty());
                for pat in &banned_substrings {
                    assert!(!text.contains(pat));
                }
                assert!(!contains_ident(&text, gen_ident));
            }
        }
    }
}
