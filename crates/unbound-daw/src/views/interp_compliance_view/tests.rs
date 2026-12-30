use std::fs;
use std::path::Path;

use unbound_ui::widgets::Draw2dCommand;

use crate::views::interp_compliance_view::copy::{UI_COPY_CATALOG, lookup_copy};
use crate::views::interp_compliance_view::render::render_interp_compliance_view;
use crate::views::interp_compliance_view::state::{
    BoothComplianceRowVm, ComplianceBadgeLevel, ComplianceViewport, INTERP_COMBINED_HARD_CEILING,
    INTERP_COMBINED_MAX_DRAW_COMMANDS, INTERP_COMPLIANCE_MAX_DRAW_COMMANDS,
    INTERP_CONSOLE_MAX_DRAW_COMMANDS, InterpComplianceViewState, MAX_VISIBLE_BOOTHS,
};
use crate::views::studio_theme::DawThemeId;

fn build_32_booth_state() -> InterpComplianceViewState {
    let mut rows = Vec::with_capacity(MAX_VISIBLE_BOOTHS);
    let mut pass = 0usize;
    let mut warn = 0usize;
    let mut fail = 0usize;
    for idx in 0..MAX_VISIBLE_BOOTHS {
        let booth_id = (idx + 1) as u8;
        let (leq, peak, latency, xt, suppressed, level) = if idx % 7 == 0 {
            fail += 1;
            (86.4, 106.2, 124.5, 68.2, 3, ComplianceBadgeLevel::Violation)
        } else if idx % 4 == 0 {
            warn += 1;
            (83.2, 101.8, 108.0, 72.4, 1, ComplianceBadgeLevel::Warning)
        } else {
            pass += 1;
            (
                76.5 + (idx % 5) as f32 * 0.9,
                94.0,
                62.0 + (idx % 6) as f32 * 5.0,
                78.5,
                0,
                ComplianceBadgeLevel::Pass,
            )
        };
        let dose = 100.0 * 2.0_f32.powf((leq - 85.0) / 3.0);
        rows.push(BoothComplianceRowVm {
            booth_id,
            booth_label: format!("译员间 {booth_id:02}"),
            leq_8h_dba: leq,
            dose_percent: dose,
            max_peak_dbspl: peak,
            shock_suppressed_count: suppressed,
            relay_latency_ms: latency,
            crosstalk_isolation_db: xt,
            level,
        });
    }
    InterpComplianceViewState {
        session_label: "全会同传 · 32 语种合规审计".to_string(),
        exposure_limit_dba: 85.0,
        shock_limit_dbspl: 105.0,
        latency_budget_ms: 120.0,
        pass_count: pass,
        warning_count: warn,
        violation_count: fail,
        rows,
    }
}

fn contains_ident_word(source: &str, word: &str) -> bool {
    let bytes = source.as_bytes();
    let needle = word.as_bytes();
    let mut start = 0usize;
    while start + needle.len() <= bytes.len() {
        if let Some(rel) = source[start..].find(word) {
            let pos = start + rel;
            let before_ok =
                pos == 0 || !bytes[pos - 1].is_ascii_alphanumeric() && bytes[pos - 1] != b'_';
            let end = pos + needle.len();
            let after_ok =
                end == bytes.len() || !bytes[end].is_ascii_alphanumeric() && bytes[end] != b'_';
            if before_ok && after_ok {
                return true;
            }
            start = pos + 1;
        } else {
            break;
        }
    }
    false
}

#[test]
fn four_themes_render_parity() {
    let state = build_32_booth_state();
    let viewport = ComplianceViewport::new(1440.0, 960.0);
    let mut baseline_count = None;
    for theme in DawThemeId::ALL {
        let (commands, stats) = render_interp_compliance_view(&state, viewport, theme);
        assert!(!commands.is_empty());
        assert_eq!(commands.len(), stats.total_commands);
        assert_eq!(stats.rows_rendered, MAX_VISIBLE_BOOTHS);
        assert!(stats.within_budget);
        assert!(stats.total_commands <= INTERP_COMPLIANCE_MAX_DRAW_COMMANDS);
        match baseline_count {
            None => baseline_count = Some(stats.total_commands),
            Some(expected) => assert_eq!(stats.total_commands, expected),
        }
    }
}

#[test]
fn max_32_booths_compliance_cap() {
    let state = build_32_booth_state();
    let viewport = ComplianceViewport::new(1280.0, 900.0);
    let (commands, stats) = render_interp_compliance_view(&state, viewport, DawThemeId::Dark);
    assert_eq!(stats.rows_rendered, MAX_VISIBLE_BOOTHS);
    assert_eq!(commands.len(), stats.total_commands);
    assert!(stats.within_budget);
    assert!(stats.total_commands <= INTERP_COMPLIANCE_MAX_DRAW_COMMANDS);
}

#[test]
fn combined_w4_w5_budget_cap() {
    let state = build_32_booth_state();
    let viewport = ComplianceViewport::new(1280.0, 900.0);
    let (_, stats) = render_interp_compliance_view(&state, viewport, DawThemeId::Dark);
    assert!(
        INTERP_CONSOLE_MAX_DRAW_COMMANDS + stats.total_commands
            <= INTERP_COMBINED_MAX_DRAW_COMMANDS
    );
    assert!(INTERP_COMBINED_MAX_DRAW_COMMANDS <= INTERP_COMBINED_HARD_CEILING);
}

#[test]
fn empty_telemetry_zh_copy() {
    let state = InterpComplianceViewState::empty("当前无活跃会话");
    let viewport = ComplianceViewport::new(1280.0, 720.0);
    let (commands, stats) = render_interp_compliance_view(&state, viewport, DawThemeId::Light);
    assert_eq!(stats.rows_rendered, 0);
    assert!(stats.within_budget);
    let expected = lookup_copy("empty_telemetry");
    assert_eq!(expected, "暂无译员间声学遥测数据");
    let has_empty_text = commands.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text == expected,
        _ => false,
    });
    assert!(has_empty_text);
}

#[test]
fn ui_copy_catalog_completeness() {
    let required_keys = [
        "title",
        "exposure_section",
        "shock_section",
        "latency_section",
        "crosstalk_section",
        "status_pass",
        "status_warn",
        "status_fail",
        "export_csv",
        "empty_telemetry",
    ];
    for key in required_keys {
        let value = lookup_copy(key);
        assert!(!value.is_empty());
        assert!(
            value
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
        );
    }
    assert!(UI_COPY_CATALOG.len() >= required_keys.len());
}

#[test]
fn no_rgba_token_only() {
    let rgba_needle = ["Draw2dColor", "::", "Rgba"].concat();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("interp_compliance_view");
    let entries = match fs::read_dir(&dir) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) == Some("rs") {
            let content = match fs::read_to_string(&path) {
                Ok(c) => c,
                Err(err) => {
                    assert!(false, "{err}");
                    return;
                }
            };
            assert!(!content.contains(&rgba_needle));
        }
    }
}

#[test]
fn source_hygiene_guard() {
    let slash = "/";
    let star = "*";
    let line_comment = format!("{slash}{slash}");
    let block_open = format!("{slash}{star}");
    let block_close = format!("{star}{slash}");
    let forbidden_exact = [
        line_comment,
        block_open,
        block_close,
        ["un", "safe"].concat(),
        ["ex", "tern"].concat(),
        ["trans", "mute"].concat(),
        ["Hash", "Map"].concat(),
        ["Hash", "Set"].concat(),
        ["un", "wrap", "("].concat(),
        ["ex", "pect", "("].concat(),
        ["pan", "ic!"].concat(),
        ["to", "do!"].concat(),
        ["unimpl", "emented!"].concat(),
        ["Draw2dColor", "::", "Rgba"].concat(),
    ];
    let reserved_kw = ["g", "en"].concat();

    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("interp_compliance_view");
    let entries = match fs::read_dir(&dir) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let mut checked = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) == Some("rs") {
            let content = match fs::read_to_string(&path) {
                Ok(c) => c,
                Err(err) => {
                    assert!(false, "{err}");
                    return;
                }
            };
            for needle in &forbidden_exact {
                assert!(!content.contains(needle));
            }
            assert!(!contains_ident_word(&content, &reserved_kw));
            checked += 1;
        }
    }
    assert!(checked >= 5);
}
