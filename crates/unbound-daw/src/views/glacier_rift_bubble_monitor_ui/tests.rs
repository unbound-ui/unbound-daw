use std::fs;
use std::path::Path;

use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::DawThemeId;

use super::{
    GlacierRiftMonitorViewModel, MAX_BUBBLE_SPECTRUM_BINS, MAX_CRYOSEISM_SPECTRUM_BINS,
    MAX_DRAW2D_COMMANDS_W4, MAX_GLACIER_STATIONS_RENDERED, UI_COPY_CATALOG,
    render_glacier_rift_monitor_draw2d, render_glacier_rift_monitor_draw2d_with_theme,
    render_glacier_rift_monitor_with_stats,
};

fn build_full_load_model() -> GlacierRiftMonitorViewModel {
    GlacierRiftMonitorViewModel {
        site_name_zh: String::from("西南极松岛冰架裂隙监测阵"),
        active_station_count: MAX_GLACIER_STATIONS_RENDERED,
        latest_mw: 1.84,
        latest_depth_m: 265.0,
        latest_rms_s: 0.0042,
        minnaert_peak_hz: 2_850.0,
        bubble_radius_mm: 1.15,
        melt_flux_kg_m2_s: 0.285,
        cryoseism_triggered: true,
        bubble_burst_active: true,
    }
}

#[test]
fn monitor_draw2d_within_budget() {
    let model = build_full_load_model();
    let (commands, stats) =
        render_glacier_rift_monitor_with_stats(&model, 1280.0, 760.0, DawThemeId::Dark);
    assert!(!commands.is_empty());
    assert_eq!(commands.len(), stats.total_commands);
    assert_eq!(stats.stations_rendered, MAX_GLACIER_STATIONS_RENDERED);
    assert_eq!(stats.cryoseism_bars_rendered, MAX_CRYOSEISM_SPECTRUM_BINS);
    assert_eq!(stats.bubble_bars_rendered, MAX_BUBBLE_SPECTRUM_BINS);
    assert!(stats.within_budget);
    assert!(commands.len() <= MAX_DRAW2D_COMMANDS_W4);

    let default_commands = render_glacier_rift_monitor_draw2d(&model, 1280.0, 760.0);
    assert_eq!(default_commands.len(), commands.len());
}

#[test]
fn four_themes_render_parity() {
    let model = build_full_load_model();
    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    let mut baseline_count: Option<usize> = None;
    let mut canvas_fills = Vec::with_capacity(4);
    for theme in themes {
        let (commands, stats) =
            render_glacier_rift_monitor_with_stats(&model, 1280.0, 760.0, theme);
        assert!(!commands.is_empty());
        assert_eq!(commands.len(), stats.total_commands);
        assert!(stats.within_budget);
        assert!(commands.len() <= MAX_DRAW2D_COMMANDS_W4);
        match baseline_count {
            Some(expected) => assert_eq!(commands.len(), expected),
            None => baseline_count = Some(commands.len()),
        }
        if let Some(Draw2dCommand::Rect { fill, .. }) = commands.first() {
            canvas_fills.push(*fill);
        }
        let direct = render_glacier_rift_monitor_draw2d_with_theme(&model, 1280.0, 760.0, theme);
        assert_eq!(direct.len(), commands.len());
    }
    assert_eq!(canvas_fills.len(), 4);
    assert_ne!(canvas_fills[0], canvas_fills[1]);
}

fn module_source_dir() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("glacier_rift_bubble_monitor_ui")
}

#[test]
fn no_rgba_uses_token_none() {
    let dir_path = module_source_dir();
    let ctor = concat!("Draw2dColor::", "Rgba");
    for file_name in ["mod.rs", "copy.rs", "state.rs", "render.rs", "tests.rs"] {
        let content_res = fs::read_to_string(dir_path.join(file_name));
        assert!(content_res.is_ok());
        let Ok(content) = content_res else {
            return;
        };
        assert!(!content.contains(ctor));
    }

    let model = build_full_load_model();
    let commands = render_glacier_rift_monitor_draw2d(&model, 1280.0, 760.0);
    let mut found_token_none = false;
    for cmd in &commands {
        match cmd {
            Draw2dCommand::Rect { stroke, .. }
            | Draw2dCommand::RoundedRect { stroke, .. }
            | Draw2dCommand::Circle { stroke, .. }
                if *stroke == Draw2dColor::Token(Token::NONE) =>
            {
                found_token_none = true;
            }
            Draw2dCommand::Circle { fill, .. } if *fill == Draw2dColor::Token(Token::NONE) => {
                found_token_none = true;
            }
            _ => {}
        }
    }
    assert!(found_token_none);
}

#[test]
fn ui_copy_catalog_simplified_chinese() {
    let expected_keys = [
        "title",
        "subtitle",
        "panel_stations",
        "panel_cryoseism_band",
        "panel_bubble_band",
        "metric_mw",
        "metric_depth",
        "metric_rms",
        "metric_minnaert",
        "metric_radius",
        "metric_flux",
        "status_triggered",
        "status_bubble",
        "status_quiet",
        "empty_events",
    ];
    assert_eq!(UI_COPY_CATALOG.len(), expected_keys.len());
    for (idx, (key, value)) in UI_COPY_CATALOG.iter().enumerate() {
        assert_eq!(*key, expected_keys[idx]);
        assert!(!value.trim().is_empty());
        assert!(
            value
                .chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
        for forbidden_ch in ['監', '測', '臺', '氣', '頻', '際', '歸', '萬'] {
            assert!(!value.contains(forbidden_ch));
        }
    }
}

#[test]
fn empty_state_renders_cleanly() {
    let model = GlacierRiftMonitorViewModel::empty();
    let (commands, stats) =
        render_glacier_rift_monitor_with_stats(&model, 1280.0, 760.0, DawThemeId::Dark);
    assert!(!commands.is_empty());
    assert_eq!(stats.stations_rendered, 0);
    assert_eq!(stats.cryoseism_bars_rendered, 0);
    assert_eq!(stats.bubble_bars_rendered, 0);
    assert!(stats.within_budget);
    assert!(commands.len() <= MAX_DRAW2D_COMMANDS_W4);
    let has_empty_notice = commands.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text.contains("暂无已定位的裂隙冰震事件"),
        _ => false,
    });
    assert!(has_empty_notice);
}

#[test]
fn non_finite_and_extreme_values_sanitized() {
    let model = GlacierRiftMonitorViewModel {
        site_name_zh: String::new(),
        active_station_count: 999,
        latest_mw: f64::NAN,
        latest_depth_m: f64::INFINITY,
        latest_rms_s: f64::NEG_INFINITY,
        minnaert_peak_hz: f32::NAN,
        bubble_radius_mm: -5.0,
        melt_flux_kg_m2_s: f64::NAN,
        cryoseism_triggered: true,
        bubble_burst_active: true,
    };
    let (commands, stats) =
        render_glacier_rift_monitor_with_stats(&model, f32::NAN, -100.0, DawThemeId::HighContrast);
    assert_eq!(stats.stations_rendered, MAX_GLACIER_STATIONS_RENDERED);
    assert!(stats.within_budget);
    assert!(commands.len() <= MAX_DRAW2D_COMMANDS_W4);
}

#[test]
fn source_hygiene_guard() {
    let dir_path = module_source_dir();
    let entries_res = fs::read_dir(&dir_path);
    assert!(entries_res.is_ok());
    let Ok(entries) = entries_res else {
        return;
    };
    let forbidden = [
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
        concat!("pa", "nic!"),
        concat!("to", "do!"),
        concat!("unimple", "mented!"),
        concat!("Draw2dColor::", "Rgba"),
    ];
    for entry_res in entries {
        assert!(entry_res.is_ok());
        let Ok(entry) = entry_res else {
            return;
        };
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        let content_res = fs::read_to_string(&path);
        assert!(content_res.is_ok());
        let Ok(content) = content_res else {
            return;
        };
        for needle in forbidden {
            assert!(!content.contains(needle));
        }
        for line in content.lines() {
            let trimmed = line.trim();
            assert!(!trimmed.starts_with(concat!("let ", "ge", "n")));
            assert!(!trimmed.starts_with(concat!("fn ", "ge", "n")));
            assert!(!trimmed.starts_with(concat!("pub fn ", "ge", "n")));
            assert!(!trimmed.starts_with(concat!("mod ", "ge", "n")));
        }
    }
}
