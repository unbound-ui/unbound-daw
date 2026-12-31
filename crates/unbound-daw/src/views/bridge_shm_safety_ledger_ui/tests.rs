use std::fs;
use std::path::Path;

use crate::views::studio_theme::{DawThemeId, tokens_for};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{UI_COPY_CATALOG, lookup_copy};
use super::render::{render_bridge_shm_safety_ledger, render_bridge_shm_safety_ledger_panel};
use super::state::{
    BRIDGE_SHM_COMBINED_MAX_DRAW_CMDS, BRIDGE_SHM_LEDGER_MAX_DRAW_CMDS, LedgerActionStatus,
    LedgerConditionGrade, LedgerMemberKind, MAX_VISIBLE_LEDGER_ROWS, SafetyLedgerFilter,
    SafetyLedgerPanelState, SafetyLedgerRowVm, SafetyLedgerViewState, SafetyLedgerViewport,
    W4_BRIDGE_AE_CRACK_MAP_MAX_DRAW_CMDS,
};

fn contains_cjk(text: &str) -> bool {
    text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
}

fn has_transparent_token_none(cmds: &[Draw2dCommand]) -> bool {
    cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Rect { stroke, .. }
        | Draw2dCommand::RoundedRect { stroke, .. }
        | Draw2dCommand::Circle { stroke, .. } => *stroke == Draw2dColor::Token(Token::NONE),
        _ => false,
    })
}

fn full_load_panel_state(theme_id: DawThemeId) -> SafetyLedgerPanelState {
    let mut rows = Vec::with_capacity(36);
    let kinds = [
        LedgerMemberKind::StayCable,
        LedgerMemberKind::MainGirder,
        LedgerMemberKind::Pylon,
        LedgerMemberKind::Anchorage,
        LedgerMemberKind::DeckSlab,
    ];
    let grades = [
        LedgerConditionGrade::GradeOne,
        LedgerConditionGrade::GradeTwo,
        LedgerConditionGrade::GradeThree,
        LedgerConditionGrade::GradeFour,
        LedgerConditionGrade::GradeFive,
    ];
    let statuses = [
        LedgerActionStatus::Scheduled,
        LedgerActionStatus::InProgress,
        LedgerActionStatus::VerifiedClosed,
        LedgerActionStatus::Deferred,
    ];
    for idx in 0..36usize {
        rows.push(SafetyLedgerRowVm {
            member_id: format!("BR-{:03}", idx + 1),
            member_kind: kinds[idx % kinds.len()],
            span_label: String::from("主跨测试区段"),
            cumulative_wire_breaks: (idx % 12) as u32,
            total_wires: 187,
            latest_b_value: 2.0 - (idx % 10) as f64 * 0.12,
            health_score: 96.0 - (idx % 15) as f64 * 4.0,
            condition_grade: grades[idx % grades.len()],
            action_status: statuses[idx % statuses.len()],
        });
    }
    SafetyLedgerPanelState {
        summary: SafetyLedgerViewState {
            theme_id,
            bridge_name: String::from("满载压力测试大桥"),
            total_members: rows.len(),
            open_alert_count: rows.iter().filter(|row| row.is_open_alert()).count(),
            mean_health_score: 72.5,
        },
        viewport: SafetyLedgerViewport::new(1280.0, 1400.0),
        filter: SafetyLedgerFilter::All,
        selected_member_id: Some(String::from("BR-004")),
        checksum_hex: String::from("0x9e3779b97f4a7c15"),
        rows,
    }
}

#[test]
fn four_theme_draw2d_budget() {
    assert_eq!(BRIDGE_SHM_LEDGER_MAX_DRAW_CMDS, 950);
    assert_eq!(
        W4_BRIDGE_AE_CRACK_MAP_MAX_DRAW_CMDS + BRIDGE_SHM_LEDGER_MAX_DRAW_CMDS,
        BRIDGE_SHM_COMBINED_MAX_DRAW_CMDS
    );
    assert!(BRIDGE_SHM_COMBINED_MAX_DRAW_CMDS <= 2400);

    let mut counts = Vec::with_capacity(DawThemeId::ALL.len());
    let mut canvas_fills = Vec::with_capacity(DawThemeId::ALL.len());
    for theme_id in DawThemeId::ALL {
        let panel = SafetyLedgerPanelState::sample_demo_state(theme_id);
        let tokens = tokens_for(theme_id);
        let mut cmds = Vec::new();
        let stats = render_bridge_shm_safety_ledger_panel(&panel, tokens, &mut cmds);
        assert!(stats.within_budget);
        assert_eq!(stats.total_commands, cmds.len());
        assert!(stats.total_commands > 0);
        assert!(stats.total_commands <= BRIDGE_SHM_LEDGER_MAX_DRAW_CMDS);
        assert_eq!(stats.rows_rendered, 9);
        assert!(has_transparent_token_none(&cmds));
        if let Some(Draw2dCommand::Rect { fill, .. }) = cmds.first() {
            canvas_fills.push(*fill);
        }
        counts.push(stats.total_commands);
    }
    println!("DEMO_DRAW2D_COMMANDS={}", counts[0]);
    for &count in &counts {
        assert_eq!(count, counts[0]);
    }
    assert_eq!(canvas_fills.len(), 4);
    assert_ne!(canvas_fills[0], canvas_fills[1]);
}

#[test]
fn full_load_draw2d_budget_under_cap() {
    let panel = full_load_panel_state(DawThemeId::Dark);
    let tokens = tokens_for(DawThemeId::Dark);
    let mut cmds = Vec::new();
    let stats = render_bridge_shm_safety_ledger_panel(&panel, tokens, &mut cmds);
    println!(
        "FULL_LOAD_DRAW2D_COMMANDS={} ROWS_RENDERED={}",
        stats.total_commands, stats.rows_rendered
    );
    assert!(stats.within_budget);
    assert!(stats.total_commands <= BRIDGE_SHM_LEDGER_MAX_DRAW_CMDS);
    assert!(stats.rows_rendered <= MAX_VISIBLE_LEDGER_ROWS);
    assert!(stats.rows_rendered >= 20);
    assert!(has_transparent_token_none(&cmds));
}

#[test]
fn empty_state_renders_chinese_hint_and_within_budget() {
    let state = SafetyLedgerViewState {
        theme_id: DawThemeId::Dark,
        bridge_name: String::from("空载测试桥梁"),
        total_members: 0,
        open_alert_count: 0,
        mean_health_score: 0.0,
    };
    let tokens = tokens_for(DawThemeId::Dark);
    let mut cmds = Vec::new();
    render_bridge_shm_safety_ledger(&state, tokens, &mut cmds);
    println!("EMPTY_STATE_DRAW2D_COMMANDS={}", cmds.len());
    assert!(!cmds.is_empty());
    assert!(cmds.len() <= BRIDGE_SHM_LEDGER_MAX_DRAW_CMDS);
    assert!(has_transparent_token_none(&cmds));

    let expected_hint = lookup_copy("empty_hint");
    let has_hint = cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text.contains(expected_hint),
        _ => false,
    });
    assert!(has_hint);
}

#[test]
fn ui_copy_catalog_pure_zh() {
    let required_pairs = [
        ("title", "桥梁长期服役安全评估台账"),
        ("subtitle", "汇总构件健康等级、断丝累计量与处置闭环状态"),
        ("col_member", "构件编号"),
        ("col_kind", "构件类型"),
        ("col_breaks", "累计断丝"),
        ("col_b_value", "风险斜率"),
        ("col_grade", "技术状况等级"),
        ("col_status", "处置状态"),
        ("status_scheduled", "已排期"),
        ("status_progress", "处置中"),
        ("status_closed", "已核销"),
        ("status_deferred", "待复核"),
    ];
    for &(key, expected) in &required_pairs {
        assert_eq!(lookup_copy(key), expected);
    }
    for &(key, value) in UI_COPY_CATALOG {
        assert!(!key.is_empty());
        assert!(!value.is_empty());
        assert!(contains_cjk(value));
        assert!(!value.chars().any(|c| c.is_ascii_alphabetic()));
    }
}

#[test]
fn no_rgba_token_only() -> Result<(), String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("bridge_shm_safety_ledger_ui");
    let rgba_lit = concat!("Draw2dColor", "::", "Rgba");
    let files = ["mod.rs", "copy.rs", "state.rs", "render.rs", "tests.rs"];
    for name in files {
        let content = fs::read_to_string(dir.join(name)).map_err(|err| err.to_string())?;
        if content.contains(rgba_lit) {
            return Err(format!("文件 {} 包含禁止的颜色字面量", name));
        }
    }
    for theme_id in DawThemeId::ALL {
        let panel = SafetyLedgerPanelState::sample_demo_state(theme_id);
        let tokens = tokens_for(theme_id);
        let mut cmds = Vec::new();
        let _ = render_bridge_shm_safety_ledger_panel(&panel, tokens, &mut cmds);
        assert!(has_transparent_token_none(&cmds));
    }
    Ok(())
}

#[test]
fn invalid_viewport_produces_no_commands() {
    let mut panel = SafetyLedgerPanelState::sample_demo_state(DawThemeId::Light);
    panel.viewport = SafetyLedgerViewport::new(0.0, 760.0);
    let tokens = tokens_for(DawThemeId::Light);
    let mut cmds = Vec::new();
    let stats = render_bridge_shm_safety_ledger_panel(&panel, tokens, &mut cmds);
    assert_eq!(stats.total_commands, 0);
    assert_eq!(stats.rows_rendered, 0);
    assert!(stats.within_budget);
    assert!(cmds.is_empty());
}

#[test]
fn filter_modes_and_alert_counts() {
    let mut panel = SafetyLedgerPanelState::sample_demo_state(DawThemeId::WarmAnalog);
    assert_eq!(panel.filtered_rows().len(), 9);
    assert_eq!(panel.open_alert_rows_count(), 4);

    panel.filter = SafetyLedgerFilter::OpenAlerts;
    assert_eq!(panel.filtered_rows().len(), 4);

    panel.filter = SafetyLedgerFilter::HighRiskOnly;
    assert_eq!(panel.filtered_rows().len(), 2);

    panel.filter = SafetyLedgerFilter::VerifiedClosed;
    assert_eq!(panel.filtered_rows().len(), 3);
}

fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn contains_ident(source: &str, ident: &str) -> bool {
    let bytes = source.as_bytes();
    let target = ident.as_bytes();
    let mut idx = 0usize;
    while idx + target.len() <= bytes.len() {
        if &bytes[idx..idx + target.len()] == target {
            let before_ok = idx == 0 || !is_ident_byte(bytes[idx - 1]);
            let after_ok =
                idx + target.len() == bytes.len() || !is_ident_byte(bytes[idx + target.len()]);
            if before_ok && after_ok {
                return true;
            }
        }
        idx += 1;
    }
    false
}

#[test]
fn source_hygiene_guard() -> Result<(), String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("bridge_shm_safety_ledger_ui");
    let entries = fs::read_dir(&dir).map_err(|err| err.to_string())?;
    let forbidden_substrings = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("*", "/"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("trans", "mute"),
        concat!("pan", "ic!"),
        concat!("to", "do!"),
        concat!("unimple", "mented!"),
        concat!("Draw2dColor::", "Rgba"),
    ];
    let forbidden_idents = [
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("un", "wrap"),
        concat!("ex", "pect"),
        concat!("g", "en"),
    ];
    let mut scanned = 0usize;
    for entry in entries {
        let entry = entry.map_err(|err| err.to_string())?;
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        scanned += 1;
        let content = fs::read_to_string(&path).map_err(|err| err.to_string())?;
        for token in forbidden_substrings {
            if content.contains(token) {
                return Err(format!(
                    "文件 {:?} 命中禁用片段: {}",
                    path.file_name(),
                    token
                ));
            }
        }
        for ident in forbidden_idents {
            if contains_ident(&content, ident) {
                return Err(format!(
                    "文件 {:?} 命中禁用标识符: {}",
                    path.file_name(),
                    ident
                ));
            }
        }
    }
    assert!(scanned >= 5);
    Ok(())
}
