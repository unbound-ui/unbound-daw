use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::classroom_assignment_hub_ui::copy::UI_COPY_CATALOG;
use crate::views::classroom_assignment_hub_ui::render::{
    MAX_DRAW2D_COMMANDS_HUB, build_assignment_hub_draw2d,
};
use crate::views::classroom_assignment_hub_ui::state::{
    AssignmentHubRow, ClassroomAssignmentHubVm, ClassroomHubAction, HubFilter, RubricRowVm,
};
use crate::views::studio_theme::ssot::DawThemeId;

fn sample_vm() -> ClassroomAssignmentHubVm {
    let mut vm = ClassroomAssignmentHubVm {
        filter: HubFilter::All,
        selected_assignment_id: Some("asg-1".to_owned()),
        rows: vec![
            AssignmentHubRow {
                assignment_id: "asg-1".to_owned(),
                title: "节奏切分听写".to_owned(),
                due_label: "本周五 18:00".to_owned(),
                status_label: "进行中".to_owned(),
                final_score_bps: None,
                unresolved_notes: 0,
            },
            AssignmentHubRow {
                assignment_id: "asg-2".to_owned(),
                title: "四部和声连接".to_owned(),
                due_label: "已逾期 1 天".to_owned(),
                status_label: "待修订".to_owned(),
                final_score_bps: None,
                unresolved_notes: 3,
            },
            AssignmentHubRow {
                assignment_id: "asg-3".to_owned(),
                title: "均衡与压缩混音".to_owned(),
                due_label: "已提交".to_owned(),
                status_label: "已评分".to_owned(),
                final_score_bps: Some(9250),
                unresolved_notes: 0,
            },
        ],
        rubric_rows: vec![
            RubricRowVm {
                criterion_id: "c1".to_owned(),
                title: "音准稳定性".to_owned(),
                awarded_points: 18,
                max_points: 20,
                weight_bps: 4000,
            },
            RubricRowVm {
                criterion_id: "c2".to_owned(),
                title: "节奏准确度".to_owned(),
                awarded_points: 15,
                max_points: 20,
                weight_bps: 6000,
            },
        ],
        summary_score_bps: 0,
        late_penalty_bps: 500,
        is_instructor_view: true,
    };
    vm.recompute_summary_score();
    vm
}

fn command_uses_only_tokens(cmd: &Draw2dCommand) -> bool {
    match cmd {
        Draw2dCommand::RoundedRect { fill, stroke, .. } => {
            matches!(fill, Draw2dColor::Token(_)) && matches!(stroke, Draw2dColor::Token(_))
        }
        Draw2dCommand::Line { color, .. } => matches!(color, Draw2dColor::Token(_)),
        Draw2dCommand::Text { color, .. } => matches!(color, Draw2dColor::Token(_)),
        _ => true,
    }
}

#[test]
fn draw2d_budget_holds_for_typical_and_dense_rubrics() {
    let mut vm = sample_vm();
    let typical = build_assignment_hub_draw2d(&vm, DawThemeId::Dark, 1280.0, 800.0);
    assert!(!typical.is_empty());
    assert!(typical.len() <= MAX_DRAW2D_COMMANDS_HUB);

    vm.rubric_rows = (0..40)
        .map(|i| RubricRowVm {
            criterion_id: format!("c-{i}"),
            title: format!("维度 {i}"),
            awarded_points: 8,
            max_points: 10,
            weight_bps: 250,
        })
        .collect();
    let dense = build_assignment_hub_draw2d(&vm, DawThemeId::Light, 1440.0, 1200.0);
    assert!(!dense.is_empty());
    assert!(dense.len() <= MAX_DRAW2D_COMMANDS_HUB);
}

#[test]
fn all_four_themes_have_distinct_snapshots_and_zero_rgba_commands() {
    let vm = sample_vm();
    let batches: Vec<_> = DawThemeId::ALL
        .iter()
        .map(|theme| build_assignment_hub_draw2d(&vm, *theme, 1024.0, 720.0))
        .collect();

    for batch in &batches {
        assert!(!batch.is_empty());
        assert!(batch.commands().iter().all(command_uses_only_tokens));
    }

    for i in 0..batches.len() {
        for j in (i + 1)..batches.len() {
            assert_ne!(batches[i].theme_snapshot, batches[j].theme_snapshot);
        }
    }
}

#[test]
fn ui_copy_catalog_is_non_empty_simplified_chinese() {
    for entry in UI_COPY_CATALOG.all_entries() {
        assert!(!entry.trim().is_empty());
        assert!(!entry.chars().any(|ch| ch.is_ascii_alphabetic()));
    }
}

#[test]
fn filters_actions_and_student_permission_guard_are_deterministic() {
    let mut vm = sample_vm();
    assert_eq!(vm.rubric_weight_sum_bps(), 10_000);
    assert_eq!(vm.summary_score_bps, 8100);
    assert_eq!(vm.effective_score_bps(), 7600);

    assert!(vm.apply_action(ClassroomHubAction::ChangeFilter(HubFilter::NeedsRevision)));
    let revision_rows = vm.filtered_rows();
    assert_eq!(revision_rows.len(), 1);
    assert_eq!(revision_rows[0].assignment_id, "asg-2");

    assert!(vm.apply_action(ClassroomHubAction::OpenReviewDrawer("asg-1".to_owned())));
    assert_eq!(vm.selected_assignment_id.as_deref(), Some("asg-1"));

    vm.is_instructor_view = false;
    assert!(!vm.apply_action(ClassroomHubAction::RequestScoreUpdate {
        criterion_id: "c1".to_owned(),
        awarded_points: 20,
    }));
    assert!(!vm.apply_action(ClassroomHubAction::PublishGrade));

    vm.is_instructor_view = true;
    assert!(vm.apply_action(ClassroomHubAction::RequestScoreUpdate {
        criterion_id: "c1".to_owned(),
        awarded_points: 25,
    }));
    assert_eq!(vm.rubric_rows[0].awarded_points, 20);
    assert!(vm.apply_action(ClassroomHubAction::PublishGrade));
    assert_eq!(vm.rows[0].final_score_bps, Some(vm.effective_score_bps()));
}

#[test]
fn non_finite_dimensions_are_sanitized() {
    let vm = sample_vm();
    let batch = build_assignment_hub_draw2d(&vm, DawThemeId::WarmAnalog, f32::NAN, f32::INFINITY);
    assert!(batch.width.is_finite());
    assert!(batch.height.is_finite());
    assert!(batch.width >= 320.0);
    assert!(batch.height >= 240.0);
    assert!(!batch.is_empty());
}
