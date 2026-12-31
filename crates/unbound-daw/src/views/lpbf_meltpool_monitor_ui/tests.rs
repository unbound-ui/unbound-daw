use std::fs;
use std::path::{Path, PathBuf};

use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::DawThemeId;

use super::{
    LPBF_BAND_COUNT, LPBF_MONITOR_MAX_DRAW2D_OPS, LpbfMeltPoolRegimeView, LpbfMonitorViewState,
    LpbfRecoaterSeverityView, MAX_SCAN_TRACKS_HEATMAP, UI_COPY_CATALOG, ViewportRect,
    render_lpbf_meltpool_monitor_view,
};

fn module_source_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("lpbf_meltpool_monitor_ui")
}

fn loaded_sample_state() -> LpbfMonitorViewState {
    LpbfMonitorViewState {
        current_layer_index: 512,
        airborne_ultrasound_level_norm: 0.88,
        substrate_ae_level_norm: 0.93,
        band_energies_norm: [0.45, 0.72, 0.81, 0.94],
        peak_hold_band_norm: [0.58, 0.84, 0.90, 0.99],
        keyhole_band_ratio: 1.08,
        spatter_burst_rate_hz: 36.4,
        porosity_probability: 0.62,
        regime: LpbfMeltPoolRegimeView::KeyholePorosityRisk,
        recoater_severity: LpbfRecoaterSeverityView::SevereBladeCollision,
        scan_track_heat_norm: [0.91; MAX_SCAN_TRACKS_HEATMAP],
        pause_button_active: true,
        reset_peak_active: true,
    }
}

fn assert_all_colors_are_tokens(commands: &[Draw2dCommand]) {
    let mut saw_token_none = false;
    for cmd in commands {
        match cmd {
            Draw2dCommand::Rect { fill, stroke, .. }
            | Draw2dCommand::RoundedRect { fill, stroke, .. }
            | Draw2dCommand::Circle { fill, stroke, .. } => {
                assert!(matches!(fill, Draw2dColor::Token(_)));
                assert!(matches!(stroke, Draw2dColor::Token(_)));
                if *fill == Draw2dColor::Token(Token::NONE)
                    || *stroke == Draw2dColor::Token(Token::NONE)
                {
                    saw_token_none = true;
                }
            }
            Draw2dCommand::Line { color, .. } => {
                assert!(matches!(color, Draw2dColor::Token(_)));
            }
            Draw2dCommand::Text { color, .. } => {
                assert!(matches!(color, Draw2dColor::Token(_)));
            }
            _ => {}
        }
    }
    assert!(saw_token_none);
}

#[test]
fn draw2d_budget_and_theme_token_compliance() {
    let state = loaded_sample_state();
    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    let viewports = [
        ViewportRect::from_size(960.0, 540.0),
        ViewportRect::from_size(1280.0, 760.0),
        ViewportRect::from_size(1920.0, 1080.0),
    ];

    for viewport in viewports {
        let mut baseline_count: Option<usize> = None;
        let mut canvas_fills = Vec::with_capacity(4);
        for theme in themes {
            let output = render_lpbf_meltpool_monitor_view(&state, viewport, theme);
            assert!(!output.commands.is_empty());
            assert_eq!(output.op_count, output.commands.len());
            assert!(output.within_budget);
            assert!(output.op_count <= LPBF_MONITOR_MAX_DRAW2D_OPS);
            assert_eq!(output.tracks_rendered, MAX_SCAN_TRACKS_HEATMAP);
            assert_eq!(output.bands_rendered, LPBF_BAND_COUNT);
            assert_all_colors_are_tokens(&output.commands);

            match baseline_count {
                Some(expected) => assert_eq!(output.op_count, expected),
                None => baseline_count = Some(output.op_count),
            }
            if let Some(Draw2dCommand::Rect { fill, .. }) = output.commands.first() {
                canvas_fills.push(*fill);
            }
        }
        assert_eq!(canvas_fills.len(), 4);
        assert_ne!(canvas_fills[0], canvas_fills[1]);
    }
}

#[test]
fn ui_copy_catalog_pure_simplified_chinese() {
    let entries = UI_COPY_CATALOG.all_entries();
    assert_eq!(entries.len(), 22);
    for (_key, value) in entries {
        assert!(!value.trim().is_empty());
        assert!(
            value
                .chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
        assert!(!value.chars().any(|ch| ch.is_ascii_alphabetic()));
        for traditional in [
            '監', '測', '臺', '氣', '頻', '際', '歸', '萬', '磚', '燒', '殼', '穩', '雙', '實',
            '態', '窗', '佈', '飛', '濺', '觸', '發', '暫',
        ] {
            assert!(!value.contains(traditional));
        }
    }
}

#[test]
fn nan_inf_and_negative_viewport_resilience() {
    let state = LpbfMonitorViewState {
        current_layer_index: 0,
        airborne_ultrasound_level_norm: f32::NAN,
        substrate_ae_level_norm: f32::INFINITY,
        band_energies_norm: [f32::NAN, -1.0, 2.5, f32::NEG_INFINITY],
        peak_hold_band_norm: [f32::INFINITY, f32::NAN, 0.5, 4.0],
        keyhole_band_ratio: f32::NAN,
        spatter_burst_rate_hz: f32::NEG_INFINITY,
        porosity_probability: f32::INFINITY,
        regime: LpbfMeltPoolRegimeView::ConductionNominal,
        recoater_severity: LpbfRecoaterSeverityView::Clear,
        scan_track_heat_norm: [f32::NAN; MAX_SCAN_TRACKS_HEATMAP],
        pause_button_active: false,
        reset_peak_active: false,
    };
    let output = render_lpbf_meltpool_monitor_view(
        &state,
        ViewportRect::new(f32::NAN, -10.0, -300.0, f32::INFINITY),
        DawThemeId::Dark,
    );
    assert!(output.within_budget);
    assert_eq!(output.op_count, output.commands.len());
    assert_all_colors_are_tokens(&output.commands);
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
        concat!("unreach", "able!"),
        concat!("Draw2dColor::", "Rgba"),
    ];
    let mut checked = 0usize;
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
        checked += 1;
    }
    assert_eq!(checked, 5);
}
