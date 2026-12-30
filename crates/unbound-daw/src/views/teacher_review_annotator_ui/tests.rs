use crate::views::studio_theme::DawThemeId;
use crate::views::teacher_review_annotator_ui::{
    AnnotatorMarkerVm, DeviationStripVm, MAX_DRAW2D_COMMANDS_ANNOTATOR, TeacherAnnotatorAction,
    TeacherReviewAnnotatorVm, UI_COPY_CATALOG, build_review_annotator_draw2d,
};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

fn sample_vm(marker_count: usize) -> TeacherReviewAnnotatorVm {
    let mut markers = Vec::with_capacity(marker_count);
    for idx in 0..marker_count {
        let pos = ((idx as u32 * 9_500) / marker_count.max(1) as u32) as u16;
        markers.push(AnnotatorMarkerVm {
            annotation_id: format!("ann-{idx}"),
            position_ratio: pos,
            span_ratio: 180,
            category_label: "节奏".to_string(),
            is_open: idx % 2 == 0,
            is_selected: idx == 0,
            reply_count: (idx % 4) as u16,
        });
    }
    TeacherReviewAnnotatorVm {
        only_open: false,
        selected_annotation_id: if marker_count > 0 {
            Some("ann-0".to_string())
        } else {
            None
        },
        audition_mode_index: 1,
        markers,
        deviation: DeviationStripVm {
            timing_offset_ms: -18.5,
            pitch_deviation_cents: 12.0,
            dynamics_delta_db: 2.5,
            composite_score_0_100: 88.5,
            timing_in_tolerance: true,
            pitch_in_tolerance: true,
            dynamics_in_tolerance: true,
        },
        active_message: "副歌第二小节换气略急，建议提前半拍准备。".to_string(),
        active_reply_lines: vec!["好的老师，我放慢速度重录了一遍。".to_string()],
    }
}

fn contains_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
}

fn contains_ascii_alpha(text: &str) -> bool {
    text.chars().any(|ch| ch.is_ascii_alphabetic())
}

#[test]
fn typical_and_high_density_budget_stay_within_limit() {
    let typical = sample_vm(6);
    let typical_batch = build_review_annotator_draw2d(&typical, DawThemeId::Dark, 1280.0, 720.0);
    assert!(!typical_batch.commands.is_empty());
    assert!(typical_batch.commands.len() <= MAX_DRAW2D_COMMANDS_ANNOTATOR);

    let dense = sample_vm(64);
    let dense_batch = build_review_annotator_draw2d(&dense, DawThemeId::Dark, 1280.0, 720.0);
    assert!(!dense_batch.commands.is_empty());
    assert!(dense_batch.commands.len() <= MAX_DRAW2D_COMMANDS_ANNOTATOR);

    let combined_w4_w5 = 1200 + MAX_DRAW2D_COMMANDS_ANNOTATOR;
    assert!(combined_w4_w5 <= 2400);
}

#[test]
fn all_four_themes_render_and_differ_in_color() {
    let vm = sample_vm(8);
    let mut first_colors = Vec::new();
    for theme in DawThemeId::ALL {
        let batch = build_review_annotator_draw2d(&vm, theme, 1280.0, 720.0);
        assert!(!batch.commands.is_empty());
        assert!(batch.commands.len() <= MAX_DRAW2D_COMMANDS_ANNOTATOR);
        let fill = batch.commands.iter().find_map(|cmd| match cmd {
            Draw2dCommand::Rect { fill, .. } => Some(*fill),
            _ => None,
        });
        assert!(fill.is_some());
        if let Some(color) = fill {
            first_colors.push(color);
        }
    }
    assert_eq!(first_colors.len(), 4);
    assert_ne!(first_colors[0], first_colors[1]);
    assert_ne!(first_colors[0], first_colors[2]);
    assert_ne!(first_colors[0], first_colors[3]);
    assert_ne!(first_colors[1], first_colors[2]);
}

#[test]
fn ui_copy_catalog_is_simplified_chinese_without_ascii_placeholders() {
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
        assert!(contains_cjk(text));
        assert!(!contains_ascii_alpha(text));
    }
}

#[test]
fn extreme_deviations_and_invalid_viewports_are_bounded() {
    let mut vm = sample_vm(4);
    vm.deviation = DeviationStripVm {
        timing_offset_ms: 500.0,
        pitch_deviation_cents: -1200.0,
        dynamics_delta_db: 48.0,
        composite_score_0_100: 150.0,
        timing_in_tolerance: false,
        pitch_in_tolerance: false,
        dynamics_in_tolerance: false,
    };
    let width = 1024.0;
    let height = 640.0;
    let batch = build_review_annotator_draw2d(&vm, DawThemeId::HighContrast, width, height);
    assert!(!batch.commands.is_empty());
    assert!(batch.commands.len() <= MAX_DRAW2D_COMMANDS_ANNOTATOR);

    for cmd in &batch.commands {
        match cmd {
            Draw2dCommand::Rect { rect, .. } | Draw2dCommand::RoundedRect { rect, .. } => {
                assert!(rect.origin.x.is_finite());
                assert!(rect.origin.y.is_finite());
                assert!(rect.size.x.is_finite() && rect.size.x >= 0.0);
                assert!(rect.size.y.is_finite() && rect.size.y >= 0.0);
                assert!(rect.origin.x >= -1.0);
                assert!(rect.origin.y >= -1.0);
                assert!(rect.origin.x + rect.size.x <= width + 1.0);
                assert!(rect.origin.y + rect.size.y <= height + 1.0);
            }
            Draw2dCommand::Line { start, end, .. } => {
                assert!(start.x.is_finite() && start.y.is_finite());
                assert!(end.x.is_finite() && end.y.is_finite());
            }
            Draw2dCommand::Circle { center, radius, .. } => {
                assert!(center.x.is_finite() && center.y.is_finite());
                assert!(radius.is_finite() && *radius >= 0.0);
            }
            _ => {}
        }
    }

    let neg_vm = TeacherReviewAnnotatorVm {
        deviation: DeviationStripVm {
            timing_offset_ms: -500.0,
            pitch_deviation_cents: 1200.0,
            dynamics_delta_db: -48.0,
            composite_score_0_100: -10.0,
            timing_in_tolerance: false,
            pitch_in_tolerance: false,
            dynamics_in_tolerance: false,
        },
        ..sample_vm(0)
    };
    let neg_batch = build_review_annotator_draw2d(&neg_vm, DawThemeId::WarmAnalog, 800.0, 520.0);
    assert!(!neg_batch.commands.is_empty());

    let nan_batch = build_review_annotator_draw2d(&vm, DawThemeId::Light, f32::NAN, 720.0);
    assert!(nan_batch.commands.is_empty());
    let zero_batch = build_review_annotator_draw2d(&vm, DawThemeId::Light, 0.0, 720.0);
    assert!(zero_batch.commands.is_empty());
}

#[test]
fn actions_and_draw2d_colors_are_well_formed() {
    let act = TeacherAnnotatorAction::SetAnnotationResolved {
        annotation_id: "ann-0".to_string(),
        resolved: true,
    };
    assert_eq!(
        act,
        TeacherAnnotatorAction::SetAnnotationResolved {
            annotation_id: "ann-0".to_string(),
            resolved: true,
        }
    );

    let vm = sample_vm(3);
    let batch = build_review_annotator_draw2d(&vm, DawThemeId::Dark, 1280.0, 720.0);
    let has_non_empty = batch.commands.iter().any(|cmd| match cmd {
        Draw2dCommand::Rect { fill, .. } => {
            *fill != Draw2dColor::Token(unbound_ui::theme::Token::NONE)
        }
        _ => false,
    });
    assert!(has_non_empty);
}
