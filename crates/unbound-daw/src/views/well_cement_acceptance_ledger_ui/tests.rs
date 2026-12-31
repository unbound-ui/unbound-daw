use super::*;
use crate::views::studio_theme::DawThemeId;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

const W4_MAX_DRAW_COMMANDS_BUDGET: usize = 1150;
const GLOBAL_COMBINED_CAP: usize = 2400;

fn default_viewport() -> CementLedgerViewport {
    CementLedgerViewport {
        width: 1280.0,
        height: 760.0,
    }
}

fn build_full_load_state(count: usize) -> WellCementAcceptanceLedgerViewState {
    let mut rows = Vec::with_capacity(count);
    for idx in 0..count {
        let rank = (idx % 4) as u8;
        let (bi, vdl, grade_zh, rem) = match rank {
            0 => (0.93, 0.88, "优质封隔", false),
            1 => (0.78, 0.72, "合格封隔", false),
            2 => (0.52, 0.41, "微环隙预警", true),
            _ => (0.21, 0.16, "窜槽不合格", true),
        };
        let top = 2800.0 + (idx as f32) * 12.5;
        rows.push(CementIntervalRowVm {
            interval_id: (idx as u64) + 1,
            zone_label_zh: format!("目的层评价井段第{}段", idx + 1),
            top_depth_m: top,
            bottom_depth_m: top + 12.5,
            bond_index: bi,
            formation_wave_ratio: vdl,
            grade_label_zh: String::from(grade_zh),
            grade_rank: rank,
            requires_remediation: rem,
        });
    }
    WellCementAcceptanceLedgerViewState {
        well_completion_code: String::from("满载固井验收测试井"),
        standard_label_zh: String::from("石油固井质量评价方法全井段验收"),
        filter: CementLedgerFilter::AllIntervals,
        selected_interval_id: Some(4),
        checksum_hex: String::from("A1B2C3D4E5F60718"),
        rows,
    }
}

fn collect_colors(cmd: &Draw2dCommand) -> Vec<Draw2dColor> {
    match cmd {
        Draw2dCommand::Rect { fill, stroke, .. } => vec![*fill, *stroke],
        Draw2dCommand::RoundedRect { fill, stroke, .. } => vec![*fill, *stroke],
        Draw2dCommand::Line { color, .. } => vec![*color],
        Draw2dCommand::Text { color, .. } => vec![*color],
        Draw2dCommand::Circle { fill, stroke, .. } => vec![*fill, *stroke],
        Draw2dCommand::Polyline { color, .. } => vec![*color],
        Draw2dCommand::Polygon { fill, stroke, .. } => vec![*fill, *stroke],
        _ => Vec::new(),
    }
}

#[test]
fn four_themes_render_parity() {
    let state = sample_well_cement_ledger_state();
    let vp = default_viewport();
    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    let mut first_count = None;
    for theme in themes {
        let (cmds, stats) = render_well_cement_acceptance_ledger_view(&state, vp, theme);
        assert!(!cmds.is_empty());
        assert_eq!(cmds.len(), stats.total_commands);
        assert!(stats.within_budget);
        assert!(stats.total_commands <= WELL_CEMENT_LEDGER_MAX_DRAW_COMMANDS);
        assert_eq!(stats.rows_rendered, state.rows.len());
        match first_count {
            None => first_count = Some(stats.total_commands),
            Some(expected) => assert_eq!(stats.total_commands, expected),
        }
    }
}

#[test]
fn max_cement_rows_budget_cap() {
    let state = build_full_load_state(256);
    let vp = default_viewport();
    let (cmds, stats) = render_well_cement_acceptance_ledger_view(&state, vp, DawThemeId::Dark);
    assert!(stats.within_budget);
    assert_eq!(cmds.len(), stats.total_commands);
    assert!(stats.total_commands <= WELL_CEMENT_LEDGER_MAX_DRAW_COMMANDS);
    assert!(stats.rows_rendered > 0);
    assert!(stats.rows_rendered <= 16);
}

#[test]
fn combined_w4_w5_budget_cap() {
    let state = build_full_load_state(256);
    let vp = default_viewport();
    let (_, stats) = render_well_cement_acceptance_ledger_view(&state, vp, DawThemeId::Dark);
    let combined = W4_MAX_DRAW_COMMANDS_BUDGET + stats.total_commands;
    assert!(combined <= BOREHOLELOG_COMBINED_MAX_DRAW_COMMANDS);
    assert!(combined <= GLOBAL_COMBINED_CAP);
    assert!(BOREHOLELOG_COMBINED_MAX_DRAW_COMMANDS <= GLOBAL_COMBINED_CAP);
}

#[test]
fn empty_rows_zh_copy() {
    assert_eq!(UI_COPY_CATALOG.len(), 15);
    for (key, value) in UI_COPY_CATALOG {
        assert!(!key.is_empty());
        assert!(!value.trim().is_empty());
        assert!(
            !value.chars().any(|ch| ch.is_ascii_alphabetic()),
            "UI_COPY_CATALOG entry contains ASCII letter: {key} => {value}"
        );
    }

    let empty_state = WellCementAcceptanceLedgerViewState {
        well_completion_code: String::from("空井段验收验证井"),
        standard_label_zh: String::from("固井质量评价规范"),
        filter: CementLedgerFilter::ChannelingRejectOnly,
        selected_interval_id: None,
        checksum_hex: String::new(),
        rows: Vec::new(),
    };
    let (cmds, stats) = render_well_cement_acceptance_ledger_view(
        &empty_state,
        default_viewport(),
        DawThemeId::Dark,
    );
    assert_eq!(stats.rows_rendered, 0);
    assert!(stats.within_budget);
    let expected_empty = UI_COPY_CATALOG
        .iter()
        .find(|(k, _)| *k == "empty_rows")
        .map(|(_, v)| *v)
        .unwrap_or("");
    assert!(!expected_empty.is_empty());
    let found_empty_text = cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text.contains(expected_empty),
        _ => false,
    });
    assert!(found_empty_text);
}

#[test]
fn no_rgba_token_only() {
    let state = build_full_load_state(32);
    let vp = default_viewport();
    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    for theme in themes {
        let (cmds, _) = render_well_cement_acceptance_ledger_view(&state, vp, theme);
        for cmd in &cmds {
            for color in collect_colors(cmd) {
                assert!(matches!(color, Draw2dColor::Token(_)));
            }
        }
    }
}

#[test]
fn filter_modes_and_invalid_viewport() {
    let mut state = sample_well_cement_ledger_state();
    let vp = default_viewport();

    state.filter = CementLedgerFilter::QualifiedOnly;
    let (_, q_stats) = render_well_cement_acceptance_ledger_view(&state, vp, DawThemeId::Light);
    assert_eq!(q_stats.rows_rendered, 6);

    state.filter = CementLedgerFilter::MicroannulusAndPoor;
    let (_, m_stats) =
        render_well_cement_acceptance_ledger_view(&state, vp, DawThemeId::WarmAnalog);
    assert_eq!(m_stats.rows_rendered, 2);

    state.filter = CementLedgerFilter::ChannelingRejectOnly;
    let (_, c_stats) =
        render_well_cement_acceptance_ledger_view(&state, vp, DawThemeId::HighContrast);
    assert_eq!(c_stats.rows_rendered, 1);

    let (empty_cmds, invalid_stats) = render_well_cement_acceptance_ledger_view(
        &state,
        CementLedgerViewport {
            width: f32::NAN,
            height: 760.0,
        },
        DawThemeId::Dark,
    );
    assert!(empty_cmds.is_empty());
    assert_eq!(invalid_stats.total_commands, 0);
    assert!(invalid_stats.within_budget);
}

#[test]
fn source_hygiene_guard() {
    let files: [(&str, &str); 5] = [
        ("mod.rs", include_str!("mod.rs")),
        ("copy.rs", include_str!("copy.rs")),
        ("state.rs", include_str!("state.rs")),
        ("render.rs", include_str!("render.rs")),
        ("tests.rs", include_str!("tests.rs")),
    ];

    let p_01 = concat!("/", "/");
    let p_02 = concat!("/", "*");
    let p_03 = concat!("*", "/");
    let p_04 = concat!("un", "safe");
    let p_05 = concat!("ex", "tern");
    let p_06 = concat!("trans", "mute");
    let p_07 = concat!("Hash", "Map");
    let p_08 = concat!("Hash", "Set");
    let p_09 = concat!(".un", "wrap(");
    let p_10 = concat!(".ex", "pect(");
    let p_11 = concat!("pa", "nic!(");
    let p_12 = concat!("to", "do!(");
    let p_13 = concat!("unimple", "mented!(");
    let p_14 = concat!("Draw2dColor::", "Rgba");
    let p_15 = concat!("g", "en");

    let forbidden = [
        p_01, p_02, p_03, p_04, p_05, p_06, p_07, p_08, p_09, p_10, p_11, p_12, p_13, p_14,
    ];

    for (name, src) in files {
        for needle in forbidden {
            assert!(
                !src.contains(needle),
                "forbidden pattern detected in {name}: {needle}"
            );
        }
        for token in src.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')) {
            assert!(
                token != p_15,
                "forbidden Rust 2024 keyword identifier in {name}"
            );
        }
    }
}
