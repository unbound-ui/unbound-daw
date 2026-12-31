use std::collections::BTreeMap;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use super::{
    DEFAULT_VIEWPORT_HEIGHT, DEFAULT_VIEWPORT_WIDTH, MACRO_BUILDER_MAX_PRIMITIVES,
    MAX_VISIBLE_GUARDS, MAX_VISIBLE_ISSUES, MAX_VISIBLE_MACROS, MAX_VISIBLE_STEPS,
    MacroBuilderAction, MacroBuilderScope, MacroBuilderViewSnapshot, MacroGuardBadge,
    MacroItemSnapshot, MacroStepSnapshot, MacroValidationIssue, MacroValidationSeverity,
    hit_test_macro_builder, render_macro_builder, render_macro_builder_for_theme,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

fn default_viewport() -> Rect {
    Rect::new(0.0, 0.0, DEFAULT_VIEWPORT_WIDTH, DEFAULT_VIEWPORT_HEIGHT)
}

fn sample_step(idx: usize, has_error: bool) -> MacroStepSnapshot {
    let mut params = BTreeMap::new();
    params.insert("轨道".to_string(), format!("{}", idx + 1));
    params.insert("增益".to_string(), "-3.0dB".to_string());
    params.insert("静音".to_string(), "否".to_string());
    params.insert("模式".to_string(), "自动".to_string());
    MacroStepSnapshot {
        step_id: format!("step_{idx}"),
        command_id: format!("daw.track.action_{idx}"),
        label: format!("执行编排动作 {}", idx + 1),
        params,
        continue_on_error: idx % 2 == 1,
        has_error,
    }
}

fn sample_snapshot() -> MacroBuilderViewSnapshot {
    let macro_a = MacroItemSnapshot {
        id: "macro_mix_prep".to_string(),
        name: "混音前初始化".to_string(),
        description: "清理静音轨并校准母线电平".to_string(),
        scope: MacroBuilderScope::Mixer,
        enabled: true,
        digest_hex: "A1B2C3D4E5F60718".to_string(),
        guards: vec![
            MacroGuardBadge::RequiresSelection,
            MacroGuardBadge::RequiresStoppedTransport,
            MacroGuardBadge::RequiresTrackCountAtLeast(4),
        ],
        steps: vec![
            sample_step(0, false),
            sample_step(1, true),
            sample_step(2, false),
        ],
        issues: vec![
            MacroValidationIssue {
                severity: MacroValidationSeverity::Warning,
                step_index: Some(1),
                message: "目标命令启用了出错继续".to_string(),
            },
            MacroValidationIssue {
                severity: MacroValidationSeverity::Error,
                step_index: None,
                message: "检测到潜在重入引用".to_string(),
            },
        ],
    };
    let macro_b = MacroItemSnapshot {
        id: "macro_export_stem".to_string(),
        name: "批量导出分轨".to_string(),
        description: "按命名模板导出所有编组".to_string(),
        scope: MacroBuilderScope::Global,
        enabled: false,
        digest_hex: "0123456789ABCDEF".to_string(),
        guards: vec![MacroGuardBadge::RequiresScope(MacroBuilderScope::Arrange)],
        steps: vec![sample_step(0, false)],
        issues: Vec::new(),
    };
    MacroBuilderViewSnapshot {
        macros: vec![macro_a, macro_b],
        selected_macro_id: Some("macro_mix_prep".to_string()),
        selected_step_index: Some(1),
        active_theme: DawThemeId::Dark,
        total_issue_count: 2,
    }
}

fn region_center(rect: Rect) -> Vec2 {
    Vec2::new(
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    )
}

#[test]
fn empty_library_renders_within_budget() {
    let snapshot = MacroBuilderViewSnapshot::default();
    let out = render_macro_builder_for_theme(&snapshot, DawThemeId::Dark, default_viewport());
    assert!(out.primitive_count > 0);
    assert!(out.primitive_count <= MACRO_BUILDER_MAX_PRIMITIVES);
    assert_eq!(out.macro_rows_drawn, 0);
    assert_eq!(out.step_cards_drawn, 0);
    assert_eq!(out.issue_badges_drawn, 0);
    assert!(!out.truncated_by_budget);
    assert!(
        out.hit_regions
            .iter()
            .any(|r| r.action == MacroBuilderAction::AddMacro)
    );
}

#[test]
fn populated_macro_renders_steps_guards_and_issues() {
    let snapshot = sample_snapshot();
    let out = render_macro_builder(
        &snapshot,
        StudioThemeTokens::for_theme(DawThemeId::Dark),
        default_viewport(),
    );
    assert!(out.primitive_count <= MACRO_BUILDER_MAX_PRIMITIVES);
    assert_eq!(out.macro_rows_drawn, 2);
    assert_eq!(out.step_cards_drawn, 3);
    assert_eq!(out.issue_badges_drawn, 2);
    assert!(!out.truncated_by_budget);

    let add_step = out
        .hit_regions
        .iter()
        .find(|r| r.action == MacroBuilderAction::AddStep);
    assert!(add_step.is_some());

    let move_up = out
        .hit_regions
        .iter()
        .find(|r| r.action == MacroBuilderAction::MoveStepUp(1));
    assert!(move_up.is_some());

    let move_down = out
        .hit_regions
        .iter()
        .find(|r| r.action == MacroBuilderAction::MoveStepDown(1));
    assert!(move_down.is_some());

    let delete_step = out
        .hit_regions
        .iter()
        .find(|r| r.action == MacroBuilderAction::DeleteStep(1));
    assert!(delete_step.is_some());

    if let Some(region) = move_up {
        let hit = hit_test_macro_builder(&out.hit_regions, region_center(region.rect));
        assert_eq!(
            hit.map(|item| &item.action),
            Some(&MacroBuilderAction::MoveStepUp(1))
        );
    }
    assert!(hit_test_macro_builder(&out.hit_regions, Vec2::new(-10.0, -10.0)).is_none());
}

#[test]
fn all_four_themes_drive_distinct_surfaces() {
    let snapshot = sample_snapshot();
    let mut backgrounds = Vec::new();
    for theme_id in DawThemeId::ALL {
        let out = render_macro_builder_for_theme(&snapshot, theme_id, default_viewport());
        assert_eq!(out.theme_id, theme_id);
        assert!(out.primitive_count <= MACRO_BUILDER_MAX_PRIMITIVES);
        let first_fill = out.commands.iter().find_map(|cmd| match cmd {
            Draw2dCommand::RoundedRect { fill, .. } => Some(*fill),
            _ => None,
        });
        assert!(first_fill.is_some());
        if let Some(color) = first_fill {
            backgrounds.push(color);
        }
    }
    assert_eq!(backgrounds.len(), 4);
    for i in 0..backgrounds.len() {
        for j in (i + 1)..backgrounds.len() {
            assert_ne!(backgrounds[i], backgrounds[j]);
        }
    }
}

#[test]
fn oversized_snapshot_respects_primitive_and_row_caps() {
    let macros = (0..20)
        .map(|idx| MacroItemSnapshot {
            id: format!("m_{idx}"),
            name: format!("宏命令 {idx}"),
            description: "压力测试数据".to_string(),
            scope: MacroBuilderScope::Studio,
            enabled: idx % 2 == 0,
            digest_hex: "DEADBEEF00112233".to_string(),
            guards: (0..(MAX_VISIBLE_GUARDS + 4))
                .map(|g| MacroGuardBadge::RequiresTrackCountAtLeast(g as u32 + 1))
                .collect(),
            steps: (0..20).map(|s| sample_step(s, s % 3 == 0)).collect(),
            issues: (0..(MAX_VISIBLE_ISSUES + 4))
                .map(|e| MacroValidationIssue {
                    severity: MacroValidationSeverity::Error,
                    step_index: Some(e),
                    message: format!("告警详情 {e}"),
                })
                .collect(),
        })
        .collect();
    let snapshot = MacroBuilderViewSnapshot {
        macros,
        selected_macro_id: Some("m_0".to_string()),
        selected_step_index: Some(0),
        active_theme: DawThemeId::HighContrast,
        total_issue_count: 16,
    };
    let out =
        render_macro_builder_for_theme(&snapshot, DawThemeId::HighContrast, default_viewport());
    assert!(out.primitive_count <= MACRO_BUILDER_MAX_PRIMITIVES);
    assert!(out.macro_rows_drawn <= MAX_VISIBLE_MACROS);
    assert!(out.step_cards_drawn <= MAX_VISIBLE_STEPS);
    assert!(out.issue_badges_drawn <= MAX_VISIBLE_ISSUES);
}

#[test]
fn invalid_viewport_falls_back_safely() {
    let snapshot = sample_snapshot();
    let invalid = Rect::new(f32::NAN, f32::INFINITY, -50.0, 0.0);
    let out = render_macro_builder_for_theme(&snapshot, DawThemeId::WarmAnalog, invalid);
    assert!(out.primitive_count > 0);
    assert!(out.primitive_count <= MACRO_BUILDER_MAX_PRIMITIVES);
}
