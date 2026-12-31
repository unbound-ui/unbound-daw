use std::fs;
use std::path::{Path, PathBuf};

use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::DawThemeId;

use super::{
    KILN_MONITOR_MAX_DRAW_COMMANDS, KilnMonitorTab, KilnMonitorViewport,
    KilnSpallCombustionViewState, MAX_SHELL_ZONES_RENDERED, MAX_SPECTRUM_BARS_RENDERED,
    UI_COPY_CATALOG, render_kiln_spall_combustion_view,
};

fn build_sample_state(tab: KilnMonitorTab) -> KilnSpallCombustionViewState {
    let shell_zone_heat_norm = (0..36_usize)
        .map(|idx| {
            let phase = idx as f32 * 0.35;
            if (10..=15).contains(&idx) {
                (0.76 + (phase.sin().abs() * 0.20)).clamp(0.0, 1.0)
            } else {
                (0.22 + (phase.cos().abs() * 0.32)).clamp(0.0, 1.0)
            }
        })
        .collect();

    let spectrum_bins_norm = (0..32_usize)
        .map(|idx| {
            let t = idx as f32 / 31.0;
            let low_surge = (-((t - 0.16) * 8.0).powi(2)).exp() * 0.72;
            let main_flame = (-((t - 0.45) * 5.0).powi(2)).exp() * 0.56;
            (0.14 + low_surge + main_flame).clamp(0.05, 0.96)
        })
        .collect();

    KilnSpallCombustionViewState {
        kiln_name_zh: String::from("一号五千吨级新型干法水泥回转窑"),
        active_tab: tab,
        impact_rate_per_rev: 5.42,
        remaining_brick_ratio: 0.48,
        shell_peak_temp_c: 386.5,
        burner_rms_db: 94.2,
        burner_surge_active: true,
        severity_label_zh: String::from("耐火砖剥落预警"),
        spectrum_bins_norm,
        shell_zone_heat_norm,
    }
}

fn module_source_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("kiln_spall_combustion_monitor_ui")
}

#[test]
fn four_themes_render_parity() {
    let state = build_sample_state(KilnMonitorTab::ShellCircumferentialMap);
    let viewport = KilnMonitorViewport::default();
    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    let mut baseline_count: Option<usize> = None;
    let mut canvas_fills = Vec::with_capacity(4);
    for theme in themes {
        let (commands, stats) = render_kiln_spall_combustion_view(&state, viewport, theme);
        assert!(!commands.is_empty());
        assert_eq!(commands.len(), stats.total_commands);
        assert!(stats.within_budget);
        assert!(commands.len() <= KILN_MONITOR_MAX_DRAW_COMMANDS);
        match baseline_count {
            Some(expected) => assert_eq!(commands.len(), expected),
            None => baseline_count = Some(commands.len()),
        }
        if let Some(Draw2dCommand::Rect { fill, .. }) = commands.first() {
            canvas_fills.push(*fill);
        }
    }
    assert_eq!(canvas_fills.len(), 4);
    assert_ne!(canvas_fills[0], canvas_fills[1]);

    let burner_state = build_sample_state(KilnMonitorTab::BurnerAcousticSpectrum);
    let (burner_cmds, burner_stats) =
        render_kiln_spall_combustion_view(&burner_state, viewport, DawThemeId::Dark);
    assert_eq!(burner_cmds.len(), burner_stats.total_commands);
    assert!(burner_stats.within_budget);
}

#[test]
fn max_zones_and_spectrum_budget_cap() {
    let state = KilnSpallCombustionViewState {
        kiln_name_zh: String::from("三号特种回转窑满载压测"),
        active_tab: KilnMonitorTab::BurnerAcousticSpectrum,
        impact_rate_per_rev: 11.8,
        remaining_brick_ratio: 0.28,
        shell_peak_temp_c: 448.0,
        burner_rms_db: 102.5,
        burner_surge_active: true,
        severity_label_zh: String::from("红窑急停告警"),
        spectrum_bins_norm: vec![0.92; 512],
        shell_zone_heat_norm: vec![0.88; 512],
    };
    let viewport = KilnMonitorViewport {
        width: 1280.0,
        height: 760.0,
    };
    let (commands, stats) = render_kiln_spall_combustion_view(&state, viewport, DawThemeId::Dark);
    assert_eq!(stats.zones_rendered, MAX_SHELL_ZONES_RENDERED);
    assert_eq!(stats.spectrum_bars_rendered, MAX_SPECTRUM_BARS_RENDERED);
    assert_eq!(commands.len(), stats.total_commands);
    assert!(stats.within_budget);
    assert!(commands.len() <= KILN_MONITOR_MAX_DRAW_COMMANDS);
}

#[test]
fn no_rgba_token_none_only() {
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

    let state = build_sample_state(KilnMonitorTab::ShellCircumferentialMap);
    let (commands, _) =
        render_kiln_spall_combustion_view(&state, KilnMonitorViewport::default(), DawThemeId::Dark);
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
fn ui_copy_catalog_pure_zh() {
    let expected_keys = [
        "panel_title",
        "tab_shell_map",
        "tab_burner_spectrum",
        "metric_spall_rate",
        "metric_brick_ratio",
        "metric_shell_temp",
        "metric_burner_rms",
        "stage_intact",
        "stage_watch",
        "stage_warning",
        "stage_emergency",
        "badge_surge",
        "badge_steady",
        "empty_telemetry",
    ];
    assert_eq!(UI_COPY_CATALOG.len(), 14);
    assert_eq!(UI_COPY_CATALOG.len(), expected_keys.len());
    for (idx, (key, value)) in UI_COPY_CATALOG.iter().enumerate() {
        assert_eq!(*key, expected_keys[idx]);
        assert!(!value.trim().is_empty());
        assert!(
            value
                .chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
        assert!(!value.chars().any(|ch| ch.is_ascii_alphabetic()));
        for traditional_ch in [
            '監', '測', '臺', '氣', '頻', '際', '歸', '萬', '磚', '燒', '殼', '穩',
        ] {
            assert!(!value.contains(traditional_ch));
        }
    }
}

#[test]
fn empty_telemetry_state() {
    let state = KilnSpallCombustionViewState::empty();
    let (commands, stats) =
        render_kiln_spall_combustion_view(&state, KilnMonitorViewport::default(), DawThemeId::Dark);
    assert!(!commands.is_empty());
    assert_eq!(stats.zones_rendered, 0);
    assert_eq!(stats.spectrum_bars_rendered, 0);
    assert_eq!(commands.len(), stats.total_commands);
    assert!(stats.within_budget);
    assert!(commands.len() <= KILN_MONITOR_MAX_DRAW_COMMANDS);

    let has_empty_notice = commands.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text.contains("当前暂无回转窑声学采集数据"),
        _ => false,
    });
    assert!(has_empty_notice);

    let bad_state = KilnSpallCombustionViewState {
        kiln_name_zh: String::new(),
        active_tab: KilnMonitorTab::ShellCircumferentialMap,
        impact_rate_per_rev: f32::NAN,
        remaining_brick_ratio: f32::INFINITY,
        shell_peak_temp_c: f32::NEG_INFINITY,
        burner_rms_db: f32::NAN,
        burner_surge_active: false,
        severity_label_zh: String::new(),
        spectrum_bins_norm: vec![f32::NAN, f32::INFINITY, -2.0],
        shell_zone_heat_norm: vec![f32::NAN, 1.8, -0.5],
    };
    let (sanitized_cmds, sanitized_stats) = render_kiln_spall_combustion_view(
        &bad_state,
        KilnMonitorViewport {
            width: f32::NAN,
            height: -50.0,
        },
        DawThemeId::HighContrast,
    );
    assert_eq!(sanitized_stats.zones_rendered, 3);
    assert_eq!(sanitized_stats.spectrum_bars_rendered, 3);
    assert!(sanitized_stats.within_budget);
    assert_eq!(sanitized_cmds.len(), sanitized_stats.total_commands);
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
