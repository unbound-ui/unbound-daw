use std::fs;
use std::path::Path;

use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::polar_cryo_hazard_ledger_ui::copy::{UI_COPY_CATALOG, copy_text};
use crate::views::polar_cryo_hazard_ledger_ui::render::{
    CRYOACOUSTIC_COMBINED_MAX_DRAW_COMMANDS, POLAR_LEDGER_MAX_DRAW_COMMANDS,
    render_polar_cryo_hazard_ledger_view,
};
use crate::views::polar_cryo_hazard_ledger_ui::state::{
    PolarCryoHazardLedgerViewState, PolarHazardFilter, PolarHazardLedgerViewport, PolarHazardRowVm,
};
use crate::views::studio_theme::DawThemeId;

const W4_BUDGET_CAP: usize = 1150;
const GLOBAL_COMBINED_CAP: usize = 2400;

fn build_sample_rows(count: usize) -> Vec<PolarHazardRowVm> {
    let stations = [
        "冰舌前缘冰面地震站",
        "冰下融水通道水听站",
        "阿蒙森海冰架观测站",
        "斯瓦尔巴入海冰川站",
    ];
    let categories = [
        ("本底噪声", "常规观测", 0u8, false, 720u16, 4.5f32, 8.0f32),
        (
            "冻土融沉微裂",
            "融沉关注",
            1u8,
            false,
            180u16,
            135.0f32,
            16.5f32,
        ),
        ("冰川崩解", "崩解预警", 2u8, false, 30u16, 3.2f32, 42.0f32),
        (
            "冰湖溃决前兆",
            "紧急避险",
            3u8,
            true,
            15u16,
            5.8f32,
            65.0f32,
        ),
    ];
    let mut rows = Vec::with_capacity(count);
    for idx in 0..count {
        let station = stations[idx % stations.len()];
        let (cat, sev, rank, evac, win, freq, dur) = categories[idx % categories.len()];
        rows.push(PolarHazardRowVm {
            event_id: (idx as u64) + 1,
            station_label_zh: format!("{}-{}", station, idx + 1),
            category_label_zh: String::from(cat),
            dominant_freq_hz: freq + (idx % 7) as f32 * 0.4,
            duration_s: dur + (idx % 5) as f32 * 1.2,
            response_window_min: win,
            severity_label_zh: String::from(sev),
            severity_rank: rank,
            requires_evacuation: evac,
        });
    }
    rows
}

fn build_state(count: usize, filter: PolarHazardFilter) -> PolarCryoHazardLedgerViewState {
    PolarCryoHazardLedgerViewState {
        expedition_season_code: String::from("极地冰冻圈联合观测季"),
        standard_label_zh: String::from("极地冰川与冻土灾害联合评估规程"),
        filter,
        selected_event_id: if count > 0 { Some(1) } else { None },
        checksum_hex: String::from("0x9f4c8a2e71b0d3e5"),
        rows: build_sample_rows(count),
    }
}

fn assert_all_colors_are_tokens(commands: &[Draw2dCommand]) {
    for cmd in commands {
        match cmd {
            Draw2dCommand::Rect { fill, stroke, .. }
            | Draw2dCommand::RoundedRect { fill, stroke, .. }
            | Draw2dCommand::Circle { fill, stroke, .. } => {
                assert!(matches!(fill, Draw2dColor::Token(_)));
                assert!(matches!(stroke, Draw2dColor::Token(_)));
            }
            Draw2dCommand::Line { stroke, .. }
            | Draw2dCommand::Polyline { stroke, .. }
            | Draw2dCommand::Path { stroke, .. } => {
                assert!(matches!(stroke, Draw2dColor::Token(_)));
            }
            Draw2dCommand::Text { color, .. } => {
                assert!(matches!(color, Draw2dColor::Token(_)));
            }
            _ => {}
        }
    }
}

#[test]
fn four_themes_render_parity() {
    let state = build_state(16, PolarHazardFilter::AllEvents);
    let viewport = PolarHazardLedgerViewport {
        width: 1280.0,
        height: 760.0,
    };
    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    let mut expected_len: Option<usize> = None;
    for theme in themes {
        let (cmds, stats) = render_polar_cryo_hazard_ledger_view(&state, viewport, theme);
        assert!(!cmds.is_empty());
        assert_eq!(cmds.len(), stats.total_commands);
        assert!(stats.within_budget);
        assert!(stats.rows_rendered > 0);
        if let Some(prev) = expected_len {
            assert_eq!(prev, cmds.len());
        } else {
            expected_len = Some(cmds.len());
        }
    }
}

#[test]
fn max_hazard_rows_budget_cap() {
    let state = build_state(128, PolarHazardFilter::AllEvents);
    let viewport = PolarHazardLedgerViewport {
        width: 1280.0,
        height: 760.0,
    };
    let (cmds, stats) = render_polar_cryo_hazard_ledger_view(&state, viewport, DawThemeId::Dark);
    println!(
        "CRYOACOUSTIC_W5_STATS total_commands={} rows_rendered={} within_budget={}",
        stats.total_commands, stats.rows_rendered, stats.within_budget
    );
    assert!(stats.within_budget);
    assert_eq!(cmds.len(), stats.total_commands);
    assert!(stats.total_commands <= POLAR_LEDGER_MAX_DRAW_COMMANDS);
    assert_eq!(stats.rows_rendered, 12);
}

#[test]
fn combined_w4_w5_budget_cap() {
    let state = build_state(128, PolarHazardFilter::AllEvents);
    let viewport = PolarHazardLedgerViewport {
        width: 1280.0,
        height: 760.0,
    };
    let (_, stats) = render_polar_cryo_hazard_ledger_view(&state, viewport, DawThemeId::Dark);
    let combined = W4_BUDGET_CAP + stats.total_commands;
    assert!(combined <= CRYOACOUSTIC_COMBINED_MAX_DRAW_COMMANDS);
    assert!(CRYOACOUSTIC_COMBINED_MAX_DRAW_COMMANDS <= GLOBAL_COMBINED_CAP);
}

#[test]
fn empty_rows_zh_copy() {
    let state = build_state(0, PolarHazardFilter::EmergencyOnly);
    let viewport = PolarHazardLedgerViewport {
        width: 1280.0,
        height: 760.0,
    };
    let (cmds, stats) = render_polar_cryo_hazard_ledger_view(&state, viewport, DawThemeId::Dark);
    assert_eq!(stats.rows_rendered, 0);
    assert!(stats.within_budget);
    let expected = copy_text("empty_rows");
    assert!(!expected.is_empty());
    let has_empty_copy = cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text == expected,
        _ => false,
    });
    assert!(has_empty_copy);
}

#[test]
fn no_rgba_token_only() {
    let viewport = PolarHazardLedgerViewport {
        width: 1280.0,
        height: 760.0,
    };
    let full_state = build_state(128, PolarHazardFilter::AllEvents);
    let empty_state = build_state(0, PolarHazardFilter::EmergencyOnly);
    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    for theme in themes {
        let (full_cmds, _) = render_polar_cryo_hazard_ledger_view(&full_state, viewport, theme);
        assert_all_colors_are_tokens(&full_cmds);
        let (empty_cmds, _) = render_polar_cryo_hazard_ledger_view(&empty_state, viewport, theme);
        assert_all_colors_are_tokens(&empty_cmds);
    }
}

#[test]
fn ui_copy_pure_zh_guard() {
    assert_eq!(UI_COPY_CATALOG.len(), 15);
    for &(_key, text) in UI_COPY_CATALOG {
        assert!(!text.is_empty());
        assert!(!text.chars().any(|ch| ch.is_ascii_alphabetic()));
    }
}

fn has_standalone_identifier(source: &str, target: &str) -> bool {
    let mut token = String::new();
    for ch in source.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            token.push(ch);
        } else {
            if token == target {
                return true;
            }
            token.clear();
        }
    }
    token == target
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("polar_cryo_hazard_ledger_ui");
    let entries = match fs::read_dir(&dir) {
        Ok(iter) => iter,
        Err(err) => {
            assert_eq!(err.kind(), std::io::ErrorKind::Other);
            return;
        }
    };
    let forbidden_tokens = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("*", "/"),
        concat!("un", "safe"),
        concat!("ext", "ern"),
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
    let reserved_ident = concat!("g", "en");
    let mut checked = 0usize;
    for entry_res in entries {
        let entry = match entry_res {
            Ok(item) => item,
            Err(_) => continue,
        };
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        let content = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(err) => {
                assert_eq!(err.kind(), std::io::ErrorKind::Other);
                continue;
            }
        };
        for pat in forbidden_tokens {
            assert!(!content.contains(pat));
        }
        assert!(!has_standalone_identifier(&content, reserved_ident));
        checked += 1;
    }
    assert_eq!(checked, 5);
}
