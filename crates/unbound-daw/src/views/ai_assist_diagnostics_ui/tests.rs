use std::fs;
use std::path::Path;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::ai_assist_diagnostics_ui::{
    AiAssistDiagnosticsColors, AiAssistDiagnosticsView, CARD_LIST_MAX_PRIMITIVES,
    EVIDENCE_MAX_PRIMITIVES, FOOTER_MAX_PRIMITIVES, HEADER_MAX_PRIMITIVES, MAX_VISIBLE_CARDS,
    MIX_ADVISOR_UI_PRIMITIVE_BUDGET, MixAdvisorConsoleEvent, MixAdvisorConsoleViewModel,
    MixAdvisorFindingRow, ParameterDeltaPreview, SEVERITY_MASK_ALL, SEVERITY_MASK_CRITICAL,
    SEVERITY_MASK_INFO, SEVERITY_MASK_WARN, UI_COPY_CATALOG, apply_console_event,
    build_ai_assist_diagnostics_commands, sample_console_view_model,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

fn make_overflow_view_model(total_rows: usize) -> MixAdvisorConsoleViewModel {
    let mut vm = MixAdvisorConsoleViewModel::default();
    vm.ruleset_version = String::from("v2.5.0");
    vm.suppressed_count = 3;
    for idx in 0..total_rows {
        let id = format!("diag-{idx:02}");
        if idx == 0 {
            vm.selected_finding_id = Some(id.clone());
            vm.expanded_evidence_ids.insert(id.clone());
        }
        vm.rows.push(MixAdvisorFindingRow {
            finding_id: id,
            track_label: format!("轨道 {idx}"),
            title: format!("诊断问题 {idx}"),
            rationale: String::from("本地白盒规则检测超出参考包络范围"),
            severity_rank: (idx % 3) as u8,
            confidence_percent: (60 + (idx * 5) % 40) as u8,
            delta_count: 2,
            evidence_lines: vec![
                String::from("证据条一：频段能量偏移超出阈值"),
                String::from("证据条二：动态瞬态对比度偏低"),
                String::from("证据条三：立体声相关性偏离目标"),
            ],
            parameter_deltas: vec![
                ParameterDeltaPreview {
                    parameter_name: String::from("增益微调"),
                    before_value: String::from("0.0 dB"),
                    after_value: String::from("-2.0 dB"),
                },
                ParameterDeltaPreview {
                    parameter_name: String::from("高通截止"),
                    before_value: String::from("30 Hz"),
                    after_value: String::from("45 Hz"),
                },
            ],
            is_staged: idx % 2 == 0,
        });
    }
    vm
}

#[test]
fn renders_all_four_daw_themes_within_budget() {
    let vm = sample_console_view_model();
    let rect = Rect::new(0.0, 0.0, 1280.0, 760.0);

    for theme_id in DawThemeId::ALL {
        let theme = StudioThemeTokens::for_theme(theme_id);
        let mut cmds: Vec<Draw2dCommand> = Vec::new();
        let stats = AiAssistDiagnosticsView::render_with_stats(&mut cmds, rect, theme, &vm);

        assert!(stats.total_primitives > 0);
        assert_eq!(stats.total_primitives, cmds.len());
        assert!(stats.header_primitives <= HEADER_MAX_PRIMITIVES);
        assert!(stats.card_list_primitives <= CARD_LIST_MAX_PRIMITIVES);
        assert!(stats.evidence_primitives <= EVIDENCE_MAX_PRIMITIVES);
        assert!(stats.footer_primitives <= FOOTER_MAX_PRIMITIVES);
        assert!(stats.total_primitives <= MIX_ADVISOR_UI_PRIMITIVE_BUDGET);
    }
}

#[test]
fn four_themes_expose_distinct_palettes() {
    let dark = AiAssistDiagnosticsColors::for_theme(DawThemeId::Dark);
    let light = AiAssistDiagnosticsColors::for_theme(DawThemeId::Light);
    let warm = AiAssistDiagnosticsColors::for_theme(DawThemeId::WarmAnalog);
    let high = AiAssistDiagnosticsColors::for_theme(DawThemeId::HighContrast);

    assert_ne!(dark.canvas_bg, light.canvas_bg);
    assert_ne!(dark.canvas_bg, warm.canvas_bg);
    assert_ne!(dark.canvas_bg, high.canvas_bg);
    assert_ne!(light.canvas_bg, warm.canvas_bg);
    assert_ne!(light.canvas_bg, high.canvas_bg);
    assert_ne!(warm.canvas_bg, high.canvas_bg);
}

#[test]
fn budget_holds_with_overflow_cards_and_multiple_viewports() {
    let vm = make_overflow_view_model(16);
    assert_eq!(vm.visible_rows_capped().len(), MAX_VISIBLE_CARDS);
    assert_eq!(vm.hidden_visible_count(), 8);

    let viewports = [
        Vec2::new(800.0, 520.0),
        Vec2::new(1280.0, 760.0),
        Vec2::new(1920.0, 1080.0),
    ];

    for vp in viewports {
        for theme_id in DawThemeId::ALL {
            let cmds = build_ai_assist_diagnostics_commands(&vm, vp, theme_id);
            assert!(!cmds.is_empty());
            assert!(cmds.len() <= MIX_ADVISOR_UI_PRIMITIVE_BUDGET);
        }
    }
}

#[test]
fn empty_state_renders_cleanly() {
    let vm = MixAdvisorConsoleViewModel::default();
    let cmds =
        build_ai_assist_diagnostics_commands(&vm, Vec2::new(1024.0, 640.0), DawThemeId::Dark);
    assert!(!cmds.is_empty());
    assert!(cmds.len() <= MIX_ADVISOR_UI_PRIMITIVE_BUDGET);
}

#[test]
fn select_finding_updates_active_selection() {
    let mut vm = sample_console_view_model();
    apply_console_event(&mut vm, MixAdvisorConsoleEvent::SelectFinding(2));
    assert_eq!(vm.selected_finding_id.as_deref(), Some("diag-03"));
    assert_eq!(
        vm.selected_row().map(|row| row.finding_id.as_str()),
        Some("diag-03")
    );

    apply_console_event(&mut vm, MixAdvisorConsoleEvent::SelectFinding(99));
    assert_eq!(vm.selected_finding_id.as_deref(), Some("diag-03"));
}

#[test]
fn toggle_evidence_expands_and_collapses_selected_row() {
    let mut vm = sample_console_view_model();
    assert!(vm.is_evidence_expanded("diag-01"));

    apply_console_event(&mut vm, MixAdvisorConsoleEvent::ToggleEvidence(0));
    assert!(!vm.is_evidence_expanded("diag-01"));

    apply_console_event(&mut vm, MixAdvisorConsoleEvent::ToggleEvidence(0));
    assert!(vm.is_evidence_expanded("diag-01"));
}

#[test]
fn toggle_stage_and_batch_stage_clear_work() {
    let mut vm = sample_console_view_model();
    assert_eq!(vm.staged_finding_ids.len(), 1);

    apply_console_event(&mut vm, MixAdvisorConsoleEvent::ToggleStageFinding(1));
    assert!(vm.staged_finding_ids.contains("diag-02"));
    assert!(vm.rows[1].is_staged);

    apply_console_event(&mut vm, MixAdvisorConsoleEvent::ToggleStageFinding(1));
    assert!(!vm.staged_finding_ids.contains("diag-02"));
    assert!(!vm.rows[1].is_staged);

    apply_console_event(&mut vm, MixAdvisorConsoleEvent::StageAllVisible);
    assert_eq!(vm.staged_finding_ids.len(), vm.rows.len());
    assert!(vm.rows.iter().all(|row| row.is_staged));

    apply_console_event(&mut vm, MixAdvisorConsoleEvent::ClearStaged);
    assert!(vm.staged_finding_ids.is_empty());
    assert!(vm.rows.iter().all(|row| !row.is_staged));
}

#[test]
fn severity_filter_masks_and_fallback_selection() {
    let mut vm = sample_console_view_model();
    assert_eq!(vm.severity_filter_mask, SEVERITY_MASK_ALL);
    assert_eq!(vm.visible_indices().len(), 5);

    apply_console_event(
        &mut vm,
        MixAdvisorConsoleEvent::ToggleSeverityFilter(SEVERITY_MASK_CRITICAL),
    );
    assert_eq!(
        vm.severity_filter_mask,
        SEVERITY_MASK_WARN | SEVERITY_MASK_INFO
    );
    assert_eq!(vm.visible_indices().len(), 3);
    assert_eq!(
        vm.selected_row().map(|row| row.finding_id.as_str()),
        Some("diag-03")
    );

    apply_console_event(
        &mut vm,
        MixAdvisorConsoleEvent::ToggleSeverityFilter(SEVERITY_MASK_WARN),
    );
    assert_eq!(vm.visible_indices().len(), 1);
    assert_eq!(
        vm.selected_row().map(|row| row.finding_id.as_str()),
        Some("diag-05")
    );

    apply_console_event(
        &mut vm,
        MixAdvisorConsoleEvent::ToggleSeverityFilter(SEVERITY_MASK_INFO),
    );
    assert!(vm.visible_indices().is_empty());
    assert!(vm.selected_row().is_none());
}

#[test]
fn set_theme_event_updates_model() {
    let mut vm = sample_console_view_model();
    apply_console_event(
        &mut vm,
        MixAdvisorConsoleEvent::SetTheme(DawThemeId::WarmAnalog),
    );
    assert_eq!(vm.theme_id, DawThemeId::WarmAnalog);
}

#[test]
fn ui_copy_catalog_is_simplified_chinese_without_placeholders() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let banned = ["TODO", "TBD", "FIXME", "XXX", "PLACEHOLDER"];
    for (key, value) in UI_COPY_CATALOG {
        assert!(!key.is_empty());
        assert!(!value.trim().is_empty());
        assert!(
            value
                .chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch)),
            "copy key {key} must contain Chinese text"
        );
        for token in banned {
            assert!(!value.contains(token));
        }
    }
}

#[test]
fn module_source_obeys_all_redlines() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/views/ai_assist_diagnostics_ui");
    let tok_e = concat!("Draw2dColor", "::Rgba");
    let tok_c = concat!("Hash", "Map");
    let tok_d = concat!("Hash", "Set");
    let tok_a = concat!("un", "safe");
    let tok_b = concat!("ex", "tern");
    let tok_f = concat!(".un", "wrap(");
    let tok_g = concat!(".ex", "pect(");
    let tok_h = concat!("pa", "nic!");
    let tok_i = concat!("to", "do!");
    let tok_j = concat!("unimple", "mented!");
    let line_comment = concat!("/", "/");
    let block_comment = concat!("/", "*");

    let entries = fs::read_dir(&dir);
    assert!(entries.is_ok());
    let mut checked_files = 0usize;
    if let Ok(entries) = entries {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
                continue;
            }
            let content = fs::read_to_string(&path);
            assert!(content.is_ok());
            if let Ok(text) = content {
                checked_files += 1;
                let file_name = path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("");
                assert!(!text.contains(tok_e), "rgba in {file_name}");
                assert!(!text.contains(tok_c), "hmap in {file_name}");
                assert!(!text.contains(tok_d), "hset in {file_name}");
                assert!(!text.contains(tok_a), "uns in {file_name}");
                assert!(!text.contains(tok_b), "ext in {file_name}");
                assert!(!text.contains(line_comment), "line comment in {file_name}");
                assert!(
                    !text.contains(block_comment),
                    "block comment in {file_name}"
                );
                assert!(!text.contains(tok_f), "unw in {file_name}");
                assert!(!text.contains(tok_g), "exp in {file_name}");
                assert!(!text.contains(tok_h), "pan in {file_name}");
                assert!(!text.contains(tok_i), "td in {file_name}");
                assert!(!text.contains(tok_j), "unimp in {file_name}");
            }
        }
    }
    assert!(checked_files >= 6);
}
