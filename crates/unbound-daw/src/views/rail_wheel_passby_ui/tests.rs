use std::path::Path;

use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::rail_wheel_passby_ui::{
    CorrugationBandBarVm, PassbyImpactBarVm, PassbySeverityTier, PassbyUiViewport,
    RailWheelPassbyViewState, UI_COPY_CATALOG, W4_MAX_DRAW2D_OPS, copy_text,
    render_rail_wheel_passby_view,
};
use crate::views::studio_theme::DawThemeId;

fn build_sample_state(
    doppler_len: usize,
    impact_count: usize,
    band_count: usize,
) -> RailWheelPassbyViewState {
    let mut doppler_track_ratios = Vec::with_capacity(doppler_len);
    for idx in 0..doppler_len {
        let phase = if doppler_len > 1 {
            (idx as f32 / (doppler_len - 1) as f32) * 2.0 - 1.0
        } else {
            0.0
        };
        let ratio = (1.0 - 0.22 * phase / (phase * phase + 0.12_f32).sqrt()).clamp(0.5, 1.5);
        doppler_track_ratios.push(ratio);
    }

    let tiers = [
        PassbySeverityTier::Normal,
        PassbySeverityTier::Watch,
        PassbySeverityTier::Warning,
        PassbySeverityTier::Critical,
    ];
    let mut impact_bars = Vec::with_capacity(impact_count);
    for idx in 0..impact_count {
        let severity = tiers[idx % tiers.len()];
        let peak_db = 88.0 + ((idx % 8) as f32) * 4.5;
        impact_bars.push(PassbyImpactBarVm {
            axle_index: (idx + 1) as u16,
            side_left: idx % 2 == 0,
            peak_impact_db_re_20upa: peak_db,
            estimated_flat_length_mm: 12.0 + ((idx % 5) as f32) * 10.5,
            crest_factor: 4.5 + ((idx % 6) as f32) * 1.6,
            severity,
        });
    }

    let mut corrugation_bands = Vec::with_capacity(band_count);
    for idx in 0..band_count {
        let wavelength_mm = 10.0 * (1.2589_f32).powi((idx % 24) as i32);
        let limit = 6.0 - ((idx % 10) as f32) * 0.5;
        let level = limit + if idx % 5 == 0 { 4.2 } else { -3.5 };
        corrugation_bands.push(CorrugationBandBarVm {
            wavelength_mm,
            roughness_level_db_re_1um: level,
            en15610_limit_db_re_1um: limit,
            exceeds_limit: level > limit,
        });
    }

    RailWheelPassbyViewState {
        station_name_zh: String::from("京沪高铁南京南轨旁监测站"),
        train_speed_kmh: 298.5,
        peak_sound_pressure_db: 112.4,
        crest_factor: 11.8,
        alert_active: true,
        doppler_track_ratios,
        impact_bars,
        corrugation_bands,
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
    let state = build_sample_state(128, 32, 32);
    let viewport = PassbyUiViewport::default();
    let mut expected_total: Option<usize> = None;

    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_rail_wheel_passby_view(&state, viewport, theme);
        assert!(!cmds.is_empty());
        assert!(stats.within_budget);
        assert!(stats.budget.within_budget());
        assert_eq!(cmds.len(), stats.total_commands);
        assert_eq!(stats.budget.total(), stats.total_commands);
        match expected_total {
            Some(prev) => assert_eq!(prev, stats.total_commands),
            None => expected_total = Some(stats.total_commands),
        }
    }
}

#[test]
fn full_load_and_oversized_budget_cap() {
    let full_load = build_sample_state(128, 32, 32);
    let viewport = PassbyUiViewport::default();
    let (cmds, stats) = render_rail_wheel_passby_view(&full_load, viewport, DawThemeId::Dark);
    assert!(stats.within_budget);
    assert!(cmds.len() <= W4_MAX_DRAW2D_OPS);
    assert_eq!(stats.budget.total(), cmds.len());
    assert_eq!(stats.doppler_points_rendered, 128);
    assert_eq!(stats.impact_bars_rendered, 32);
    assert_eq!(stats.corrugation_bands_rendered, 32);
    println!(
        "FULL_LOAD_BUDGET bg={} doppler={} impact={} corr={} label={} total={}",
        stats.budget.background_ops,
        stats.budget.doppler_curve_ops,
        stats.budget.impact_bar_ops,
        stats.budget.corrugation_spectrum_ops,
        stats.budget.label_ops,
        stats.total_commands
    );

    let oversized = build_sample_state(512, 96, 64);
    let (over_cmds, over_stats) =
        render_rail_wheel_passby_view(&oversized, viewport, DawThemeId::HighContrast);
    assert!(over_stats.within_budget);
    assert!(over_cmds.len() <= W4_MAX_DRAW2D_OPS);
    assert_eq!(over_stats.budget.total(), over_cmds.len());
    assert_eq!(over_stats.doppler_points_rendered, 128);
    assert_eq!(over_stats.impact_bars_rendered, 32);
    assert_eq!(over_stats.corrugation_bands_rendered, 32);
}

#[test]
fn empty_state_zh_copy() {
    let state = RailWheelPassbyViewState::empty();
    let viewport = PassbyUiViewport::default();
    let (cmds, stats) = render_rail_wheel_passby_view(&state, viewport, DawThemeId::Light);
    assert!(stats.within_budget);
    assert_eq!(stats.budget.total(), cmds.len());
    let title = copy_text("panel_title");
    assert_eq!(title, "轨旁通过声学监控");
    let normal = copy_text("status_normal");
    assert_eq!(normal, "运行正常");
    let has_title = cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text.contains(title),
        _ => false,
    });
    assert!(has_title);
    let has_empty_hint = cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text.contains("暂无列车通过监测数据"),
        _ => false,
    });
    assert!(has_empty_hint);
}

#[test]
fn no_rgba_token_only() {
    let states = [
        build_sample_state(128, 32, 32),
        RailWheelPassbyViewState::empty(),
    ];
    let viewport = PassbyUiViewport::default();
    for state in &states {
        for theme in DawThemeId::ALL {
            let (cmds, _) = render_rail_wheel_passby_view(state, viewport, theme);
            for cmd in &cmds {
                assert!(command_uses_only_tokens(cmd));
            }
        }
    }
}

#[test]
fn ui_copy_pure_zh_guard() {
    assert_eq!(UI_COPY_CATALOG.len(), 8);
    for &(_key, value) in &UI_COPY_CATALOG {
        assert!(!value.is_empty());
        let has_cjk = value
            .chars()
            .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch));
        assert!(has_cjk);
        let has_ascii_alpha = value.chars().any(|ch| ch.is_ascii_alphabetic());
        assert!(!has_ascii_alpha);
    }

    let states = [
        build_sample_state(128, 32, 32),
        RailWheelPassbyViewState::empty(),
    ];
    let viewport = PassbyUiViewport::default();
    for state in &states {
        let (cmds, _) = render_rail_wheel_passby_view(state, viewport, DawThemeId::WarmAnalog);
        for cmd in &cmds {
            if let Draw2dCommand::Text { text, .. } = cmd {
                let has_ascii_alpha = text.chars().any(|ch| ch.is_ascii_alphabetic());
                assert!(!has_ascii_alpha);
            }
        }
    }
}

#[test]
fn nan_and_tiny_viewport_resilience() {
    let mut state = build_sample_state(32, 8, 8);
    state.train_speed_kmh = f32::NAN;
    state.peak_sound_pressure_db = f32::INFINITY;
    state.crest_factor = f32::NEG_INFINITY;
    state.doppler_track_ratios.push(f32::NAN);
    let viewport = PassbyUiViewport {
        width: 0.0,
        height: -10.0,
    };
    let (cmds, stats) = render_rail_wheel_passby_view(&state, viewport, DawThemeId::Dark);
    assert!(!cmds.is_empty());
    assert!(stats.within_budget);
    assert_eq!(stats.budget.total(), cmds.len());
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
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/views/rail_wheel_passby_ui");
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
