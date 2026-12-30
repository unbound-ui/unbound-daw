use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::ssot::DawThemeId;
use crate::views::teacher_review_annotator_ui::{
    AnnotatorMarkerVm, DeviationStripVm, MAX_DRAW2D_COMMANDS_ANNOTATOR, TeacherAnnotatorAction,
    TeacherReviewAnnotatorVm, UI_COPY_CATALOG, build_review_annotator_draw2d,
};

fn is_token_color(color: &Draw2dColor) -> bool {
    matches!(color, Draw2dColor::Token(_))
}

fn assert_all_colors_are_tokens(commands: &[Draw2dCommand]) {
    for cmd in commands {
        match cmd {
            Draw2dCommand::Rect { fill, stroke, .. }
            | Draw2dCommand::RoundedRect { fill, stroke, .. }
            | Draw2dCommand::Circle { fill, stroke, .. } => {
                assert!(is_token_color(fill));
                assert!(is_token_color(stroke));
            }
            Draw2dCommand::Polyline { color, .. } => {
                assert!(is_token_color(color));
            }
            Draw2dCommand::Text { color, .. } => {
                assert!(is_token_color(color));
            }
            _ => {}
        }
    }
}

fn sample_vm(marker_count: usize) -> TeacherReviewAnnotatorVm {
    let mut markers = Vec::with_capacity(marker_count);
    for idx in 0..marker_count {
        let pos = ((idx as u32 * 150) % 9500) as u16;
        markers.push(AnnotatorMarkerVm {
            annotation_id: format!("ann-{idx}"),
            position_ratio: pos,
            span_ratio: 320,
            category_label: if idx % 3 == 0 {
                "节奏".to_string()
            } else if idx % 3 == 1 {
                "音准".to_string()
            } else {
                "力度".to_string()
            },
            is_open: idx % 2 == 0,
            is_selected: idx == 0,
            reply_count: (idx % 5) as u16,
        });
    }
    TeacherReviewAnnotatorVm {
        only_open: false,
        selected_annotation_id: Some("ann-0".to_string()),
        audition_mode_index: 2,
        markers,
        deviation: DeviationStripVm {
            timing_offset_ms: -12.5,
            pitch_deviation_cents: 8.2,
            dynamics_delta_db: -1.6,
            composite_score_0_100: 91.0,
            timing_in_tolerance: true,
            pitch_in_tolerance: true,
            dynamics_in_tolerance: true,
        },
        active_message: "副歌第 3 拍切入略早，建议随节拍器慢练。".to_string(),
        active_reply_lines: vec![
            "学生：已按 80 BPM 重新录一遍。".to_string(),
            "老师：节奏稳定很多，继续保持。".to_string(),
        ],
    }
}

#[test]
fn all_four_themes_render_token_only_colors_within_budget() {
    let vm = sample_vm(8);
    let mut seen_batches = Vec::with_capacity(DawThemeId::ALL.len());
    for theme_id in DawThemeId::ALL {
        let batch = build_review_annotator_draw2d(&vm, theme_id, 960.0, 640.0);
        assert_eq!(batch.theme_id, theme_id);
        assert!(!batch.commands.is_empty());
        assert!(batch.commands.len() <= MAX_DRAW2D_COMMANDS_ANNOTATOR);
        assert_all_colors_are_tokens(&batch.commands);
        seen_batches.push(batch.commands);
    }
    assert_ne!(seen_batches[0], seen_batches[1]);
    assert_ne!(seen_batches[0], seen_batches[2]);
    assert_ne!(seen_batches[0], seen_batches[3]);
}

#[test]
fn high_density_64_markers_respects_budget_1000() {
    let vm = sample_vm(64);
    let batch = build_review_annotator_draw2d(&vm, DawThemeId::Dark, 1280.0, 720.0);
    assert!(batch.commands.len() <= MAX_DRAW2D_COMMANDS_ANNOTATOR);
    assert_all_colors_are_tokens(&batch.commands);
}

#[test]
fn extreme_deviation_and_non_finite_values_stay_bounded() {
    let mut vm = sample_vm(4);
    vm.deviation = DeviationStripVm {
        timing_offset_ms: 9999.0,
        pitch_deviation_cents: -9999.0,
        dynamics_delta_db: f32::NAN,
        composite_score_0_100: f32::INFINITY,
        timing_in_tolerance: false,
        pitch_in_tolerance: false,
        dynamics_in_tolerance: false,
    };
    let batch = build_review_annotator_draw2d(&vm, DawThemeId::HighContrast, 900.0, 560.0);
    assert!(batch.commands.len() <= MAX_DRAW2D_COMMANDS_ANNOTATOR);
    for cmd in &batch.commands {
        if let Draw2dCommand::Rect { rect, .. } | Draw2dCommand::RoundedRect { rect, .. } = cmd {
            assert!(rect.x.is_finite());
            assert!(rect.y.is_finite());
            assert!(rect.width.is_finite());
            assert!(rect.height.is_finite());
            assert!(rect.width >= 0.0);
            assert!(rect.height >= 0.0);
        }
    }
}

#[test]
fn ui_copy_catalog_is_simplified_chinese() {
    let entries = [
        UI_COPY_CATALOG.panel_title,
        UI_COPY_CATALOG.tab_all_notes,
        UI_COPY_CATALOG.tab_open_notes,
        UI_COPY_CATALOG.audition_student,
        UI_COPY_CATALOG.audition_reference,
        UI_COPY_CATALOG.audition_split,
        UI_COPY_CATALOG.deviation_timing_label,
        UI_COPY_CATALOG.deviation_pitch_label,
        UI_COPY_CATALOG.deviation_dynamics_label,
        UI_COPY_CATALOG.mark_resolved_btn,
        UI_COPY_CATALOG.reopen_btn,
        UI_COPY_CATALOG.reply_placeholder,
        UI_COPY_CATALOG.stamp_timing_rush,
        UI_COPY_CATALOG.stamp_timing_drag,
        UI_COPY_CATALOG.stamp_pitch_sharp,
        UI_COPY_CATALOG.stamp_pitch_flat,
        UI_COPY_CATALOG.stamp_great_take,
    ];
    for text in entries {
        assert!(!text.is_empty());
        assert!(text.chars().any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch)));
        assert!(!text.chars().any(|ch| ch.is_ascii_alphabetic()));
    }
}

#[test]
fn open_filter_and_actions_behave_deterministically() {
    let mut vm = sample_vm(6);
    assert_eq!(vm.visible_markers().len(), 6);
    let _ = vm.apply_action(TeacherAnnotatorAction::ToggleOnlyOpen(true));
    assert_eq!(vm.visible_markers().len(), 3);
    let _ = vm.apply_action(TeacherAnnotatorAction::SwitchAuditionMode(9));
    assert_eq!(vm.audition_mode_index, 2);
    let target = vm.apply_action(TeacherAnnotatorAction::SetAnnotationResolved {
        annotation_id: "ann-0".to_string(),
        resolved: true,
    });
    assert_eq!(target.as_deref(), Some("ann-0"));
    assert_eq!(vm.visible_markers().len(), 2);
    let jumped = vm.apply_action(TeacherAnnotatorAction::JumpToMarker("ann-2".to_string()));
    assert_eq!(jumped.as_deref(), Some("ann-2"));
    assert_eq!(vm.selected_annotation_id.as_deref(), Some("ann-2"));
    let _ = vm.apply_action(TeacherAnnotatorAction::ApplyQuickStamp(
        UI_COPY_CATALOG.stamp_great_take,
    ));
    assert!(vm.active_message.contains(UI_COPY_CATALOG.stamp_great_take));
}
