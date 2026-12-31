use std::fs;
use std::path::{Path, PathBuf};

use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::DawThemeId;

use super::copy::{
    format_boiling_ratio, format_highest_risk_rack, format_kurtosis_caption, format_lead_time_sec,
    format_rack_cell_id, format_rack_count, format_risk_score_pct, format_thermal_summary,
    format_valve_pop_count, format_vent_crest,
};
use super::{
    render_bess_thermal_monitor_view, BessCellChemistryDisplay, BessMonitorTab,
    BessMonitorViewport, BessRackCellTelemetry, BessThermalMonitorViewState,
    BessThermalStageDisplay, BESS_MONITOR_MAX_DRAW_COMMANDS, MAX_AE_TREND_POINTS_RENDERED,
    MAX_RACK_MATRIX_CELLS_RENDERED, MAX_SPECTRUM_BARS_RENDERED, UI_COPY_CATALOG,
};

fn build_sample_state(tab: BessMonitorTab) -> BessThermalMonitorViewState {
    let rack_cells = (1..=32_u16)
        .map(|rack_id| {
            let phase = rack_id as f32 * 0.37;
            let risk_norm = match rack_id {
                14 => 0.91,
                13 | 15 => 0.72,
                6 | 22 => 0.54,
                _ => (0.14 + phase.sin().abs() * 0.24).clamp(0.08, 0.45),
            };
            BessRackCellTelemetry {
                rack_id,
                risk_norm,
                peak_temp_c: 29.0 + risk_norm * 68.0,
                valve_pop_count: if rack_id == 14 { 3 } else { 0 },
            }
        })
        .collect();

    let ae_rms_trend_norm = (0..36_usize)
        .map(|idx| {
            if idx < 16 {
                (0.22 + (idx as f32 * 0.28).sin().abs() * 0.09).clamp(0.0, 1.0)
            } else if idx < 25 {
                (0.30 + ((idx - 16) as f32 / 9.0) * 0.46).clamp(0.0, 1.0)
            } else {
                (0.76 + ((idx - 25) as f32 * 0.35).cos().abs() * 0.18).clamp(0.0, 1.0)
            }
        })
        .collect();

    let spectrum_bins_norm = (0..32_usize)
        .map(|idx| {
            let t = idx as f32 / 31.0;
            let swelling = (-((t - 0.16) * 7.5).powi(2)).exp() * 0.44;
            let separator = (-((t - 0.42) * 7.0).powi(2)).exp() * 0.52;
            let boiling = (-((t - 0.68) * 6.5).powi(2)).exp() * 0.78;
            let valve_jet = (-((t - 0.88) * 9.5).powi(2)).exp() * 0.90;
            (0.10 + swelling + separator + boiling + valve_jet).clamp(0.05, 0.96)
        })
        .collect();

    BessThermalMonitorViewState {
        station_name_zh: String::from("华东电网百兆瓦级一号储能电池舱"),
        active_tab: tab,
        chemistry: BessCellChemistryDisplay::LfpPrismatic,
        stage: BessThermalStageDisplay::SafetyValveVentingAlarm,
        highest_risk_rack_id: 14,
        risk_score_pct: 91.4,
        boiling_hf_ratio: 3.12,
        boiling_ratio_threshold: 1.80,
        venting_crest_factor: 8.6,
        venting_crest_threshold: 6.5,
        kurtosis: 14.8,
        estimated_lead_time_sec: 165,
        peak_temp_c: 90.8,
        temp_rise_c_per_min: 4.35,
        valve_pop_burst_count: 3,
        valve_vent_detected: true,
        rack_cells,
        ae_rms_trend_norm,
        spectrum_bins_norm,
    }
}

fn module_source_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("bess_thermal_monitor_ui")
}

#[test]
fn four_themes_render_parity() {
    let state = build_sample_state(BessMonitorTab::RackRiskMatrix);
    let viewport = BessMonitorViewport::default();
    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    let mut baseline_count: Option<usize> = None;
    let mut canvas_fills = Vec::with_capacity(4);
    for theme in themes {
        let (commands, stats) = render_bess_thermal_monitor_view(&state, viewport, theme);
        assert!(!commands.is_empty());
        assert_eq!(commands.len(), stats.total_commands);
        assert!(stats.within_budget);
        assert!(commands.len() <= BESS_MONITOR_MAX_DRAW_COMMANDS);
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

    let spectrum_state = build_sample_state(BessMonitorTab::BoilingVentSpectrum);
    let (spectrum_cmds, spectrum_stats) =
        render_bess_thermal_monitor_view(&spectrum_state, viewport, DawThemeId::Dark);
    assert_eq!(spectrum_cmds.len(), spectrum_stats.total_commands);
    assert!(spectrum_stats.within_budget);
    assert!(spectrum_cmds.len() <= BESS_MONITOR_MAX_DRAW_COMMANDS);
}

#[test]
fn max_racks_and_spectrum_budget_cap() {
    let rack_cells = (1..=128_u16)
        .map(|rack_id| BessRackCellTelemetry {
            rack_id,
            risk_norm: 0.94,
            peak_temp_c: 112.5,
            valve_pop_count: 5,
        })
        .collect();
    let state = BessThermalMonitorViewState {
        station_name_zh: String::from("满载压力测试储能电站"),
        active_tab: BessMonitorTab::BoilingVentSpectrum,
        chemistry: BessCellChemistryDisplay::NcmPouch,
        stage: BessThermalStageDisplay::PropagatingRunawayCritical,
        highest_risk_rack_id: 1,
        risk_score_pct: 98.7,
        boiling_hf_ratio: 5.42,
        boiling_ratio_threshold: 1.80,
        venting_crest_factor: 12.4,
        venting_crest_threshold: 6.5,
        kurtosis: 28.6,
        estimated_lead_time_sec: 45,
        peak_temp_c: 118.2,
        temp_rise_c_per_min: 9.80,
        valve_pop_burst_count: 24,
        valve_vent_detected: true,
        rack_cells,
        ae_rms_trend_norm: vec![0.91; 512],
        spectrum_bins_norm: vec![0.93; 512],
    };
    let viewport = BessMonitorViewport::default();
    let (commands, stats) = render_bess_thermal_monitor_view(&state, viewport, DawThemeId::Dark);
    assert_eq!(stats.rack_cells_rendered, MAX_RACK_MATRIX_CELLS_RENDERED);
    assert_eq!(stats.trend_points_rendered, MAX_AE_TREND_POINTS_RENDERED);
    assert_eq!(stats.spectrum_bars_rendered, MAX_SPECTRUM_BARS_RENDERED);
    assert_eq!(commands.len(), stats.total_commands);
    assert!(stats.within_budget);
    assert!(commands.len() <= BESS_MONITOR_MAX_DRAW_COMMANDS);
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

    let state = build_sample_state(BessMonitorTab::RackRiskMatrix);
    let (commands, _) =
        render_bess_thermal_monitor_view(&state, BessMonitorViewport::default(), DawThemeId::Dark);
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
    assert_eq!(UI_COPY_CATALOG.len(), 15);
    for (key, value) in UI_COPY_CATALOG {
        assert!(!key.trim().is_empty());
        assert!(!value.trim().is_empty());
        assert!(value
            .chars()
            .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch)));
        assert!(!value.chars().any(|ch| ch.is_ascii_alphabetic()));
        for traditional_ch in [
            '監', '測', '臺', '氣', '頻', '際', '歸', '萬', '電', '壓', '閥', '穩',
        ] {
            assert!(!value.contains(traditional_ch));
        }
    }

    let formatted_samples = [
        format_risk_score_pct(91.4),
        format_boiling_ratio(3.12),
        format_vent_crest(8.6),
        format_lead_time_sec(165),
        format_kurtosis_caption(14.8),
        format_rack_count(32),
        format_valve_pop_count(3),
        format_rack_cell_id(14),
        format_highest_risk_rack(14),
        format_thermal_summary(14, 90.8, 4.35),
    ];
    for text in formatted_samples {
        assert!(!text.chars().any(|ch| ch.is_ascii_alphabetic()));
    }
}

#[test]
fn empty_telemetry_and_sanitization_state() {
    let state = BessThermalMonitorViewState::empty();
    let (commands, stats) =
        render_bess_thermal_monitor_view(&state, BessMonitorViewport::default(), DawThemeId::Dark);
    assert!(!commands.is_empty());
    assert_eq!(stats.rack_cells_rendered, 0);
    assert_eq!(stats.trend_points_rendered, 0);
    assert_eq!(stats.spectrum_bars_rendered, 0);
    assert_eq!(commands.len(), stats.total_commands);
    assert!(stats.within_budget);
    assert!(commands.len() <= BESS_MONITOR_MAX_DRAW_COMMANDS);

    let has_empty_notice = commands.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text.contains("当前暂无储能电池簇声发射数据"),
        _ => false,
    });
    assert!(has_empty_notice);

    let bad_state = BessThermalMonitorViewState {
        station_name_zh: String::new(),
        active_tab: BessMonitorTab::RackRiskMatrix,
        chemistry: BessCellChemistryDisplay::SodiumIon,
        stage: BessThermalStageDisplay::ElectrolyteBoilingWarning,
        highest_risk_rack_id: 2,
        risk_score_pct: f32::NAN,
        boiling_hf_ratio: f32::INFINITY,
        boiling_ratio_threshold: f32::NAN,
        venting_crest_factor: f32::NEG_INFINITY,
        venting_crest_threshold: -1.0,
        kurtosis: f32::NAN,
        estimated_lead_time_sec: 999_999,
        peak_temp_c: f32::INFINITY,
        temp_rise_c_per_min: f32::NAN,
        valve_pop_burst_count: 0,
        valve_vent_detected: false,
        rack_cells: vec![BessRackCellTelemetry {
            rack_id: 2,
            risk_norm: f32::NAN,
            peak_temp_c: f32::INFINITY,
            valve_pop_count: 0,
        }],
        ae_rms_trend_norm: vec![f32::NAN, f32::INFINITY, -2.0],
        spectrum_bins_norm: vec![f32::NAN, f32::INFINITY, 0.5],
    };
    let (sanitized_cmds, sanitized_stats) = render_bess_thermal_monitor_view(
        &bad_state,
        BessMonitorViewport {
            width: f32::NAN,
            height: -50.0,
        },
        DawThemeId::HighContrast,
    );
    assert_eq!(sanitized_stats.rack_cells_rendered, 1);
    assert_eq!(sanitized_stats.trend_points_rendered, 3);
    assert_eq!(sanitized_stats.spectrum_bars_rendered, 3);
    assert!(sanitized_stats.within_budget);
    assert_eq!(sanitized_cmds.len(), sanitized_stats.total_commands);
}

#[test]
fn chemistry_and_stage_coverage() {
    let chemistries = [
        BessCellChemistryDisplay::LfpPrismatic,
        BessCellChemistryDisplay::NcmPouch,
        BessCellChemistryDisplay::NcmCylindrical,
        BessCellChemistryDisplay::SodiumIon,
    ];
    let stages = [
        BessThermalStageDisplay::NominalIdle,
        BessThermalStageDisplay::SwellingStrainPrecursor,
        BessThermalStageDisplay::ElectrolyteBoilingWarning,
        BessThermalStageDisplay::SafetyValveVentingAlarm,
        BessThermalStageDisplay::PropagatingRunawayCritical,
    ];
    for (idx, stage) in stages.iter().enumerate() {
        let mut vm = build_sample_state(BessMonitorTab::RackRiskMatrix);
        vm.chemistry = chemistries[idx % chemistries.len()];
        vm.stage = *stage;
        vm.valve_vent_detected = idx >= 3;
        let (cmds, stats) =
            render_bess_thermal_monitor_view(&vm, BessMonitorViewport::default(), DawThemeId::Dark);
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
