use std::fs;
use std::path::{Path, PathBuf};

use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::DawThemeId;

use super::copy::{
    format_confidence_pct, format_hf_lf_ratio, format_overpolish_countdown_ms, format_pad_wear_pct,
    format_scratch_burst_count, format_scratch_risk, format_zone_count,
};
use super::{
    CMP_MONITOR_MAX_DRAW_COMMANDS, CmpEndpointDisplayState, CmpEndpointMonitorViewState,
    CmpLayerDisplayKind, CmpMonitorTab, CmpMonitorViewport, MAX_ENDPOINT_TREND_POINTS_RENDERED,
    MAX_SPECTRUM_BARS_RENDERED, MAX_WAFER_ZONES_RENDERED, UI_COPY_CATALOG,
    render_cmp_endpoint_monitor_view,
};

fn build_sample_state(tab: CmpMonitorTab) -> CmpEndpointMonitorViewState {
    let ae_rms_trend_norm = (0..36_usize)
        .map(|idx| {
            if idx < 18 {
                (0.32 + (idx as f32 * 0.25).sin().abs() * 0.08).clamp(0.0, 1.0)
            } else if idx < 24 {
                (0.38 + ((idx - 18) as f32 / 6.0) * 0.44).clamp(0.0, 1.0)
            } else {
                (0.76 + ((idx - 24) as f32 * 0.30).cos().abs() * 0.14).clamp(0.0, 1.0)
            }
        })
        .collect();

    let wafer_zone_friction_norm = (0..24_usize)
        .map(|idx| {
            let phase = idx as f32 * 0.42;
            if (6..=10).contains(&idx) {
                (0.74 + phase.sin().abs() * 0.22).clamp(0.0, 1.0)
            } else {
                (0.24 + phase.cos().abs() * 0.30).clamp(0.0, 1.0)
            }
        })
        .collect();

    let spectrum_bins_norm = (0..32_usize)
        .map(|idx| {
            let t = idx as f32 / 31.0;
            let friction = (-((t - 0.18) * 7.0).powi(2)).exp() * 0.58;
            let barrier = (-((t - 0.52) * 6.0).powi(2)).exp() * 0.64;
            let scratch_spike = (-((t - 0.84) * 10.0).powi(2)).exp() * 0.82;
            (0.12 + friction + barrier + scratch_spike).clamp(0.05, 0.96)
        })
        .collect();

    CmpEndpointMonitorViewState {
        tool_chamber_name_zh: String::from("一号三百毫米铜阻挡层抛光腔室"),
        active_tab: tab,
        layer_kind: CmpLayerDisplayKind::BarrierTaN,
        endpoint_state: CmpEndpointDisplayState::OverpolishWindow,
        endpoint_confidence_pct: 94.6,
        overpolish_elapsed_ms: 4200,
        overpolish_limit_ms: 6000,
        hf_lf_band_ratio: 2.84,
        scratch_risk_score: 74.5,
        pad_wear_index: 0.62,
        scratch_burst_count: 3,
        scratch_alert_active: true,
        ae_rms_trend_norm,
        wafer_zone_friction_norm,
        spectrum_bins_norm,
    }
}

fn module_source_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("cmp_endpoint_monitor_ui")
}

#[test]
fn four_themes_render_parity() {
    let state = build_sample_state(CmpMonitorTab::EndpointTrajectory);
    let viewport = CmpMonitorViewport::default();
    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    let mut baseline_count: Option<usize> = None;
    let mut canvas_fills = Vec::with_capacity(4);
    for theme in themes {
        let (commands, stats) = render_cmp_endpoint_monitor_view(&state, viewport, theme);
        assert!(!commands.is_empty());
        assert_eq!(commands.len(), stats.total_commands);
        assert!(stats.within_budget);
        assert!(commands.len() <= CMP_MONITOR_MAX_DRAW_COMMANDS);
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

    let spectrum_state = build_sample_state(CmpMonitorTab::ScratchSpectrum);
    let (spectrum_cmds, spectrum_stats) =
        render_cmp_endpoint_monitor_view(&spectrum_state, viewport, DawThemeId::Dark);
    assert_eq!(spectrum_cmds.len(), spectrum_stats.total_commands);
    assert!(spectrum_stats.within_budget);
    assert!(spectrum_cmds.len() <= CMP_MONITOR_MAX_DRAW_COMMANDS);
}

#[test]
fn max_series_and_bands_budget_cap() {
    let state = CmpEndpointMonitorViewState {
        tool_chamber_name_zh: String::from("满载压力测试抛光腔室"),
        active_tab: CmpMonitorTab::ScratchSpectrum,
        layer_kind: CmpLayerDisplayKind::CopperBulk,
        endpoint_state: CmpEndpointDisplayState::Aborted,
        endpoint_confidence_pct: 99.4,
        overpolish_elapsed_ms: 5800,
        overpolish_limit_ms: 6000,
        hf_lf_band_ratio: 4.52,
        scratch_risk_score: 96.0,
        pad_wear_index: 0.91,
        scratch_burst_count: 19,
        scratch_alert_active: true,
        ae_rms_trend_norm: vec![0.88; 512],
        wafer_zone_friction_norm: vec![0.92; 256],
        spectrum_bins_norm: vec![0.94; 512],
    };
    let viewport = CmpMonitorViewport::default();
    let (commands, stats) = render_cmp_endpoint_monitor_view(&state, viewport, DawThemeId::Dark);
    assert_eq!(
        stats.trend_points_rendered,
        MAX_ENDPOINT_TREND_POINTS_RENDERED
    );
    assert_eq!(stats.wafer_zones_rendered, MAX_WAFER_ZONES_RENDERED);
    assert_eq!(stats.spectrum_bars_rendered, MAX_SPECTRUM_BARS_RENDERED);
    assert_eq!(commands.len(), stats.total_commands);
    assert!(stats.within_budget);
    assert!(commands.len() <= CMP_MONITOR_MAX_DRAW_COMMANDS);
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

    let state = build_sample_state(CmpMonitorTab::EndpointTrajectory);
    let (commands, _) =
        render_cmp_endpoint_monitor_view(&state, CmpMonitorViewport::default(), DawThemeId::Dark);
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
    assert_eq!(UI_COPY_CATALOG.len(), 21);
    for (key, value) in UI_COPY_CATALOG {
        assert!(!key.trim().is_empty());
        assert!(!value.trim().is_empty());
        assert!(
            value
                .chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
        assert!(!value.chars().any(|ch| ch.is_ascii_alphabetic()));
        for traditional_ch in [
            '監', '測', '臺', '氣', '頻', '際', '歸', '萬', '銅', '層', '過', '穩',
        ] {
            assert!(!value.contains(traditional_ch));
        }
    }

    let formatted_samples = [
        format_confidence_pct(94.6),
        format_overpolish_countdown_ms(1800),
        format_hf_lf_ratio(2.84),
        format_scratch_risk(74.5),
        format_pad_wear_pct(0.62),
        format_zone_count(24),
        format_scratch_burst_count(3),
    ];
    for text in formatted_samples {
        assert!(!text.chars().any(|ch| ch.is_ascii_alphabetic()));
    }
}

#[test]
fn empty_telemetry_and_sanitization_state() {
    let state = CmpEndpointMonitorViewState::empty();
    let (commands, stats) =
        render_cmp_endpoint_monitor_view(&state, CmpMonitorViewport::default(), DawThemeId::Dark);
    assert!(!commands.is_empty());
    assert_eq!(stats.trend_points_rendered, 0);
    assert_eq!(stats.wafer_zones_rendered, 0);
    assert_eq!(stats.spectrum_bars_rendered, 0);
    assert_eq!(commands.len(), stats.total_commands);
    assert!(stats.within_budget);
    assert!(commands.len() <= CMP_MONITOR_MAX_DRAW_COMMANDS);

    let has_empty_notice = commands.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text.contains("当前暂无晶圆抛光声发射采集数据"),
        _ => false,
    });
    assert!(has_empty_notice);

    let bad_state = CmpEndpointMonitorViewState {
        tool_chamber_name_zh: String::new(),
        active_tab: CmpMonitorTab::EndpointTrajectory,
        layer_kind: CmpLayerDisplayKind::ShallowTrenchOxide,
        endpoint_state: CmpEndpointDisplayState::TransitionApproaching,
        endpoint_confidence_pct: f32::NAN,
        overpolish_elapsed_ms: 9000,
        overpolish_limit_ms: 6000,
        hf_lf_band_ratio: f32::INFINITY,
        scratch_risk_score: f32::NEG_INFINITY,
        pad_wear_index: f32::NAN,
        scratch_burst_count: 0,
        scratch_alert_active: false,
        ae_rms_trend_norm: vec![f32::NAN, f32::INFINITY, -2.0],
        wafer_zone_friction_norm: vec![f32::NAN, 1.8, -0.5],
        spectrum_bins_norm: vec![f32::NAN, f32::INFINITY, 0.5],
    };
    let (sanitized_cmds, sanitized_stats) = render_cmp_endpoint_monitor_view(
        &bad_state,
        CmpMonitorViewport {
            width: f32::NAN,
            height: -50.0,
        },
        DawThemeId::HighContrast,
    );
    assert_eq!(sanitized_stats.trend_points_rendered, 3);
    assert_eq!(sanitized_stats.wafer_zones_rendered, 3);
    assert_eq!(sanitized_stats.spectrum_bars_rendered, 3);
    assert!(sanitized_stats.within_budget);
    assert_eq!(sanitized_cmds.len(), sanitized_stats.total_commands);
}

#[test]
fn layer_and_endpoint_state_coverage() {
    let layers = [
        CmpLayerDisplayKind::CopperBulk,
        CmpLayerDisplayKind::BarrierTaN,
        CmpLayerDisplayKind::ShallowTrenchOxide,
        CmpLayerDisplayKind::InterLayerDielectric,
        CmpLayerDisplayKind::TungstenPlug,
    ];
    let states = [
        CmpEndpointDisplayState::RampUp,
        CmpEndpointDisplayState::SteadyPolish,
        CmpEndpointDisplayState::TransitionApproaching,
        CmpEndpointDisplayState::EndpointReached,
        CmpEndpointDisplayState::OverpolishWindow,
        CmpEndpointDisplayState::Aborted,
    ];
    for (idx, ep_state) in states.iter().enumerate() {
        let mut vm = build_sample_state(CmpMonitorTab::EndpointTrajectory);
        vm.layer_kind = layers[idx % layers.len()];
        vm.endpoint_state = *ep_state;
        vm.scratch_alert_active = idx % 2 == 0;
        let (cmds, stats) =
            render_cmp_endpoint_monitor_view(&vm, CmpMonitorViewport::default(), DawThemeId::Dark);
        assert!(stats.within_budget);
        assert_eq!(cmds.len(), stats.total_commands);
        for cmd in &cmds {
            if let Draw2dCommand::Text { text, .. } = cmd {
                assert!(!text.chars().any(|ch| ch.is_ascii_alphabetic()));
            }
        }
    }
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
