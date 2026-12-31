use std::fs;
use std::path::Path;

use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::DawThemeId;

use super::copy::{
    COPY_BADGE_LIGHT, COPY_BADGE_MODERATE, COPY_BADGE_PEST_FREE, COPY_BADGE_SEVERE,
    COPY_EMPTY_TELEMETRY,
};
use super::{
    SILO_PEST_MONITOR_MAX_DRAW_COMMANDS, SiloPestMonitorTab, SiloPestMonitorViewState,
    SiloPestViewport, SiloProbeBadgeVm, UI_COPY_CATALOG, render_silo_pest_monitor_view,
};

fn build_full_load_state() -> SiloPestMonitorViewState {
    let spectrum_bins_norm: Vec<f32> = (0..32_usize)
        .map(|idx| {
            let phase = idx as f32 * 0.37;
            (0.18 + 0.64 * phase.sin().abs() + if idx == 12 || idx == 21 { 0.16 } else { 0.0 })
                .clamp(0.05, 0.96)
        })
        .collect();

    let zone_names = [
        "上层东区",
        "上层南区",
        "上层西区",
        "上层北区",
        "中层东区",
        "中层南区",
        "中层西区",
        "中层北区",
    ];
    let density_labels = [
        COPY_BADGE_PEST_FREE,
        COPY_BADGE_LIGHT,
        COPY_BADGE_MODERATE,
        COPY_BADGE_SEVERE,
    ];

    let probes: Vec<SiloProbeBadgeVm> = (0..32_usize)
        .map(|idx| {
            let over_alert_threshold = idx % 7 == 0;
            let pulses_per_min = if over_alert_threshold {
                44.0 + (idx % 5) as f32 * 3.0
            } else {
                4.0 + (idx % 9) as f32 * 2.5
            };
            SiloProbeBadgeVm {
                probe_id: (idx + 1) as u16,
                zone_label_zh: String::from(zone_names[idx % zone_names.len()]),
                pulses_per_min,
                density_label_zh: String::from(density_labels[idx % density_labels.len()]),
                over_alert_threshold,
            }
        })
        .collect();

    SiloPestMonitorViewState {
        silo_name_zh: String::from("三号小麦浅圆仓"),
        active_tab: SiloPestMonitorTab::SpectrumDistribution,
        chew_pulse_rate_per_min: 38.6,
        estimated_insects_per_kg: 9.4,
        moisture_pct: 13.8,
        effective_radius_m: 2.45,
        grade_label_zh: String::from(COPY_BADGE_MODERATE),
        spectrum_bins_norm,
        probes,
    }
}

fn has_standalone_keyword(content: &str, keyword: &str) -> bool {
    let bytes = content.as_bytes();
    let kw_bytes = keyword.as_bytes();
    if kw_bytes.is_empty() || bytes.len() < kw_bytes.len() {
        return false;
    }
    let mut pos = 0_usize;
    while pos + kw_bytes.len() <= bytes.len() {
        if &bytes[pos..pos + kw_bytes.len()] == kw_bytes {
            let left_ok =
                pos == 0 || !(bytes[pos - 1].is_ascii_alphanumeric() || bytes[pos - 1] == b'_');
            let right_idx = pos + kw_bytes.len();
            let right_ok = right_idx == bytes.len()
                || !(bytes[right_idx].is_ascii_alphanumeric() || bytes[right_idx] == b'_');
            if left_ok && right_ok {
                return true;
            }
        }
        pos += 1;
    }
    false
}

#[test]
fn four_themes_render_parity() {
    let state = build_full_load_state();
    let viewport = SiloPestViewport::default_desktop();
    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    let mut baseline_count: Option<usize> = None;
    for theme in themes {
        let (commands, stats) = render_silo_pest_monitor_view(&state, viewport, theme);
        assert!(!commands.is_empty());
        assert_eq!(commands.len(), stats.total_commands);
        assert!(stats.within_budget);
        match baseline_count {
            Some(expected) => assert_eq!(commands.len(), expected),
            None => baseline_count = Some(commands.len()),
        }
    }
}

#[test]
fn max_spectrum_and_probes_budget_cap() {
    let state = build_full_load_state();
    let viewport = SiloPestViewport::default_desktop();
    let (commands, stats) = render_silo_pest_monitor_view(&state, viewport, DawThemeId::Dark);
    assert_eq!(stats.spectrum_bars_rendered, 32);
    assert_eq!(stats.probes_rendered, 32);
    assert!(stats.within_budget);
    assert!(commands.len() <= SILO_PEST_MONITOR_MAX_DRAW_COMMANDS);

    let mut rect_count = 0_usize;
    let mut rounded_rect_count = 0_usize;
    let mut circle_count = 0_usize;
    let mut line_count = 0_usize;
    let mut text_count = 0_usize;
    let mut other_count = 0_usize;
    for cmd in &commands {
        match cmd {
            Draw2dCommand::Rect { .. } => rect_count += 1,
            Draw2dCommand::RoundedRect { .. } => rounded_rect_count += 1,
            Draw2dCommand::Circle { .. } => circle_count += 1,
            Draw2dCommand::Line { .. } => line_count += 1,
            Draw2dCommand::Text { .. } => text_count += 1,
            _ => other_count += 1,
        }
    }
    assert_eq!(
        rect_count + rounded_rect_count + circle_count + line_count + text_count + other_count,
        stats.total_commands
    );
    println!(
        "FULL_LOAD_COUNTS rect={} rounded_rect={} circle={} line={} text={} other={} total={}",
        rect_count,
        rounded_rect_count,
        circle_count,
        line_count,
        text_count,
        other_count,
        stats.total_commands
    );
}

#[test]
fn empty_telemetry_zh_copy() {
    let state = SiloPestMonitorViewState::empty();
    let viewport = SiloPestViewport::default_desktop();
    let (commands, stats) = render_silo_pest_monitor_view(&state, viewport, DawThemeId::Dark);
    assert_eq!(stats.spectrum_bars_rendered, 0);
    assert_eq!(stats.probes_rendered, 0);
    assert!(stats.within_budget);
    let has_empty_notice = commands.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text.contains(COPY_EMPTY_TELEMETRY),
        _ => false,
    });
    assert!(has_empty_notice);
}

#[test]
fn no_rgba_token_only() {
    let dir = Path::new(file!()).parent();
    assert!(dir.is_some());
    let Some(dir_path) = dir else {
        return;
    };
    let ctor = ["Draw2dColor::", "Rgba"].concat();
    for file_name in ["mod.rs", "copy.rs", "state.rs", "render.rs", "tests.rs"] {
        let content_res = fs::read_to_string(dir_path.join(file_name));
        assert!(content_res.is_ok());
        let Ok(content) = content_res else {
            return;
        };
        assert!(!content.contains(&ctor));
    }

    let state = build_full_load_state();
    let viewport = SiloPestViewport::default_desktop();
    let (commands, _) = render_silo_pest_monitor_view(&state, viewport, DawThemeId::Dark);
    let mut found_none = false;
    for cmd in &commands {
        if let Draw2dCommand::Rect { stroke, .. } = cmd
            && *stroke == Draw2dColor::Token(Token::NONE)
        {
            found_none = true;
        }
    }
    assert!(found_none);

    for (key, value) in UI_COPY_CATALOG {
        assert!(!key.is_empty());
        assert!(!value.trim().is_empty());
        assert!(value.chars().all(|ch| !ch.is_ascii_alphabetic()));
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(file!()).parent();
    assert!(dir.is_some());
    let Some(dir_path) = dir else {
        return;
    };
    let entries_res = fs::read_dir(dir_path);
    assert!(entries_res.is_ok());
    let Ok(entries) = entries_res else {
        return;
    };

    let line_comment = ["/", "/"].concat();
    let block_comment = ["/", "*"].concat();
    let forbidden_substrings = [
        line_comment,
        block_comment,
        ["un", "safe"].concat(),
        ["ex", "tern"].concat(),
        ["trans", "mute"].concat(),
        ["Hash", "Map"].concat(),
        ["Hash", "Set"].concat(),
        ["un", "wrap("].concat(),
        ["ex", "pect("].concat(),
        ["pa", "nic!"].concat(),
        ["to", "do!"].concat(),
        ["unimple", "mented!"].concat(),
        ["Draw2dColor::", "Rgba"].concat(),
    ];
    let reserved_kw = ["g", "en"].concat();

    let mut checked_files = 0_usize;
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
        checked_files += 1;
        for token in &forbidden_substrings {
            assert!(!content.contains(token.as_str()));
        }
        assert!(!has_standalone_keyword(&content, &reserved_kw));
    }
    assert_eq!(checked_files, 5);
}
