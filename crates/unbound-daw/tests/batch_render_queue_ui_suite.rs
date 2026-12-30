use std::collections::BTreeSet;
use std::path::Path;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

mod views {
    pub mod studio_theme {
        pub use unbound_daw::views::studio_theme::palette;
        pub use unbound_daw::views::studio_theme::ssot;
    }

    #[path = "../src/views/batch_render_queue_ui/mod.rs"]
    pub mod batch_render_queue_ui;
}

use views::batch_render_queue_ui::copy::{
    COPY_DEFAULT_TASK_MASTER, COPY_EMPTY_QUEUE, COPY_ERROR_CANCELLED, COPY_FORMAT_MASTER_SPEC,
    COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE, UI_COPY_CATALOG, format_count_label, format_eta_text,
    format_progress_percent,
};
use views::batch_render_queue_ui::{
    BatchRenderQueueAction, BatchRenderQueueState, BatchRenderTask,
    MAX_BATCH_RENDER_QUEUE_COMMANDS, RenderTaskStatus, compute_batch_render_queue_layout,
    hit_test_batch_render_queue, render_batch_render_queue_commands,
    render_batch_render_queue_for_theme,
};
use views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

fn center_of(rect: Rect) -> Vec2 {
    Vec2::new(
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    )
}

fn contains_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
}

fn collect_text_commands(commands: &[Draw2dCommand]) -> Vec<&str> {
    let mut texts = Vec::new();
    for command in commands {
        if let Draw2dCommand::Text { text, .. } = command {
            texts.push(text.as_str());
        }
    }
    texts
}

fn build_heavy_queue(theme_id: DawThemeId, task_count: usize) -> BatchRenderQueueState {
    let mut state = BatchRenderQueueState::new(theme_id);
    let statuses = [
        RenderTaskStatus::Queued,
        RenderTaskStatus::Running,
        RenderTaskStatus::Completed,
        RenderTaskStatus::Failed,
        RenderTaskStatus::Cancelled,
    ];
    for idx in 0..task_count {
        let status = statuses[idx % statuses.len()];
        let progress = match status {
            RenderTaskStatus::Queued => 0.0,
            RenderTaskStatus::Completed => 1.0,
            RenderTaskStatus::Running => ((idx % 10) as f32) * 0.1,
            RenderTaskStatus::Failed => 0.35,
            RenderTaskStatus::Cancelled => 0.2,
        };
        let eta_seconds = if status == RenderTaskStatus::Running {
            Some(((idx % 5) as u32 + 1) * 30)
        } else {
            None
        };
        let error_reason = match status {
            RenderTaskStatus::Failed => Some("目标磁盘空间不足".to_owned()),
            RenderTaskStatus::Cancelled => Some(COPY_ERROR_CANCELLED.to_owned()),
            _ => None,
        };
        state.tasks.push(BatchRenderTask {
            id: 1000 + (idx as u64),
            title: format!("{COPY_DEFAULT_TASK_MASTER} {}", idx + 1),
            format_spec: COPY_FORMAT_MASTER_SPEC.to_owned(),
            status,
            progress,
            eta_seconds,
            error_reason,
        });
    }
    state.selected_task_id = state.tasks.first().map(|task| task.id);
    state
}

#[test]
fn four_themes_render_distinct_surfaces_and_match_helper() {
    assert_eq!(DawThemeId::ALL.len(), 4);
    let mut canvases = BTreeSet::new();
    let mut cards = BTreeSet::new();
    let mut panels = BTreeSet::new();

    for theme_id in DawThemeId::ALL {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let state = BatchRenderQueueState::sample(theme_id);
        canvases.insert((
            tokens.surface.canvas.r,
            tokens.surface.canvas.g,
            tokens.surface.canvas.b,
            tokens.surface.canvas.a,
        ));
        cards.insert((
            tokens.surface.card.r,
            tokens.surface.card.g,
            tokens.surface.card.b,
            tokens.surface.card.a,
        ));
        panels.insert((
            tokens.surface.panel.r,
            tokens.surface.panel.g,
            tokens.surface.panel.b,
            tokens.surface.panel.a,
        ));

        let direct = render_batch_render_queue_commands(&state, tokens, 1280.0, 800.0);
        let helper = render_batch_render_queue_for_theme(&state, 1280.0, 800.0);
        assert!(!direct.is_empty());
        assert_eq!(direct.len(), helper.len());

        let texts = collect_text_commands(&direct);
        assert!(texts.contains(&COPY_PANEL_TITLE));
        assert!(texts.contains(&COPY_PANEL_SUBTITLE));
    }

    assert_eq!(canvases.len(), 4);
    assert_eq!(cards.len(), 4);
    assert_eq!(panels.len(), 4);
}

#[test]
fn command_budget_never_exceeds_1050_primitives() {
    assert_eq!(MAX_BATCH_RENDER_QUEUE_COMMANDS, 1050);
    let viewports = [
        (640.0_f32, 420.0_f32),
        (1024.0_f32, 720.0_f32),
        (1280.0_f32, 800.0_f32),
        (1920.0_f32, 12000.0_f32),
    ];

    for theme_id in DawThemeId::ALL {
        let heavy = build_heavy_queue(theme_id, 180);
        for (width, height) in viewports {
            let cmds = render_batch_render_queue_for_theme(&heavy, width, height);
            assert!(!cmds.is_empty());
            assert!(cmds.len() <= MAX_BATCH_RENDER_QUEUE_COMMANDS);
        }
    }

    let extreme = build_heavy_queue(DawThemeId::Dark, 220);
    let truncated = render_batch_render_queue_for_theme(&extreme, 1440.0, 16000.0);
    assert_eq!(truncated.len(), MAX_BATCH_RENDER_QUEUE_COMMANDS);
}

#[test]
fn empty_queue_layout_progress_and_actions_are_safe() {
    for theme_id in DawThemeId::ALL {
        let mut state = BatchRenderQueueState::new(theme_id);
        assert_eq!(state.counts().total, 0);
        assert_eq!(state.overall_progress(), 0.0);

        assert!(!state.apply_action(BatchRenderQueueAction::SelectTask(999)));
        assert!(!state.apply_action(BatchRenderQueueAction::RetryTask(999)));
        assert!(!state.apply_action(BatchRenderQueueAction::CancelTask(999)));
        assert!(!state.apply_action(BatchRenderQueueAction::RetryAllFailed));
        assert!(!state.apply_action(BatchRenderQueueAction::CancelAllActive));
        assert!(!state.apply_action(BatchRenderQueueAction::ClearCompleted));

        let layout = compute_batch_render_queue_layout(&state, 960.0, 600.0);
        assert!(layout.rows.is_empty());
        assert_eq!(layout.overall_progress_fill_rect.size.x, 0.0);

        let cmds = render_batch_render_queue_for_theme(&state, 960.0, 600.0);
        assert!(!cmds.is_empty());
        assert!(cmds.len() <= MAX_BATCH_RENDER_QUEUE_COMMANDS);
        let texts = collect_text_commands(&cmds);
        assert!(texts.contains(&COPY_EMPTY_QUEUE));
    }
}

#[test]
fn progress_normalization_and_bars_clamp_invalid_and_extreme_values() {
    let mut state = BatchRenderQueueState::new(DawThemeId::HighContrast);
    state.tasks = vec![
        BatchRenderTask {
            id: 1,
            title: "越界超额任务".to_owned(),
            format_spec: COPY_FORMAT_MASTER_SPEC.to_owned(),
            status: RenderTaskStatus::Running,
            progress: 2.5,
            eta_seconds: Some(12),
            error_reason: None,
        },
        BatchRenderTask {
            id: 2,
            title: "负值任务".to_owned(),
            format_spec: COPY_FORMAT_MASTER_SPEC.to_owned(),
            status: RenderTaskStatus::Running,
            progress: -0.75,
            eta_seconds: None,
            error_reason: None,
        },
        BatchRenderTask {
            id: 3,
            title: "非数任务".to_owned(),
            format_spec: COPY_FORMAT_MASTER_SPEC.to_owned(),
            status: RenderTaskStatus::Failed,
            progress: f32::NAN,
            eta_seconds: None,
            error_reason: None,
        },
        BatchRenderTask {
            id: 4,
            title: "无穷任务".to_owned(),
            format_spec: COPY_FORMAT_MASTER_SPEC.to_owned(),
            status: RenderTaskStatus::Cancelled,
            progress: f32::INFINITY,
            eta_seconds: None,
            error_reason: None,
        },
        BatchRenderTask {
            id: 5,
            title: "已完成任务".to_owned(),
            format_spec: COPY_FORMAT_MASTER_SPEC.to_owned(),
            status: RenderTaskStatus::Completed,
            progress: 0.1,
            eta_seconds: None,
            error_reason: None,
        },
        BatchRenderTask {
            id: 6,
            title: "排队任务".to_owned(),
            format_spec: COPY_FORMAT_MASTER_SPEC.to_owned(),
            status: RenderTaskStatus::Queued,
            progress: 0.9,
            eta_seconds: None,
            error_reason: None,
        },
    ];

    assert_eq!(state.tasks[0].normalized_progress(), 1.0);
    assert_eq!(state.tasks[1].normalized_progress(), 0.0);
    assert_eq!(state.tasks[2].normalized_progress(), 0.0);
    assert_eq!(state.tasks[3].normalized_progress(), 0.0);
    assert_eq!(state.tasks[4].normalized_progress(), 1.0);
    assert_eq!(state.tasks[5].normalized_progress(), 0.0);

    let overall = state.overall_progress();
    assert!((overall - (2.0 / 6.0)).abs() < 1e-4);

    let layout = compute_batch_render_queue_layout(&state, 1280.0, 900.0);
    assert!(layout.overall_progress_fill_rect.size.x >= 0.0);
    assert!(
        layout.overall_progress_fill_rect.size.x <= layout.overall_progress_track_rect.size.x + 1e-3
    );

    for row in &layout.rows {
        assert!(row.progress_fill_rect.size.x >= 0.0);
        assert!(row.progress_fill_rect.size.x <= row.progress_track_rect.size.x + 1e-3);
        if row.task_id == 1 || row.task_id == 5 {
            assert!((row.progress_fill_rect.size.x - row.progress_track_rect.size.x).abs() < 1e-3);
        }
        if row.task_id == 2 || row.task_id == 3 || row.task_id == 4 || row.task_id == 6 {
            assert!(row.progress_fill_rect.size.x.abs() < 1e-3);
        }
    }

    assert_eq!(format_progress_percent(f32::NAN), "0%");
    assert_eq!(format_progress_percent(f32::NEG_INFINITY), "0%");
    assert_eq!(format_progress_percent(-0.2), "0%");
    assert_eq!(format_progress_percent(1.8), "100%");
    assert_eq!(format_progress_percent(0.64), "64%");
}

#[test]
fn hit_testing_and_button_visibility_follow_task_status() {
    let state = BatchRenderQueueState::sample(DawThemeId::Dark);
    let width = 1280.0;
    let height = 760.0;
    let layout = compute_batch_render_queue_layout(&state, width, height);

    let retry_all = center_of(layout.retry_all_button_rect);
    assert_eq!(
        hit_test_batch_render_queue(&state, width, height, retry_all.x, retry_all.y),
        Some(BatchRenderQueueAction::RetryAllFailed)
    );
    let cancel_all = center_of(layout.cancel_active_button_rect);
    assert_eq!(
        hit_test_batch_render_queue(&state, width, height, cancel_all.x, cancel_all.y),
        Some(BatchRenderQueueAction::CancelAllActive)
    );
    let clear_done = center_of(layout.clear_done_button_rect);
    assert_eq!(
        hit_test_batch_render_queue(&state, width, height, clear_done.x, clear_done.y),
        Some(BatchRenderQueueAction::ClearCompleted)
    );

    assert_eq!(
        hit_test_batch_render_queue(&state, width, height, -20.0, -20.0),
        None
    );
    assert_eq!(
        hit_test_batch_render_queue(&state, width, height, width + 50.0, height + 50.0),
        None
    );
    assert_eq!(
        hit_test_batch_render_queue(&state, width, height, f32::NAN, 100.0),
        None
    );
    assert_eq!(
        hit_test_batch_render_queue(&state, width, height, 100.0, f32::INFINITY),
        None
    );

    for row in &layout.rows {
        let Some(task) = state.tasks.iter().find(|item| item.id == row.task_id) else {
            continue;
        };
        assert_eq!(row.retry_button_rect.is_some(), task.status.can_retry());
        assert_eq!(row.cancel_button_rect.is_some(), task.status.can_cancel());

        let title_pt = center_of(row.title_rect);
        assert_eq!(
            hit_test_batch_render_queue(&state, width, height, title_pt.x, title_pt.y),
            Some(BatchRenderQueueAction::SelectTask(row.task_id))
        );
        if let Some(retry_rect) = row.retry_button_rect {
            let pt = center_of(retry_rect);
            assert_eq!(
                hit_test_batch_render_queue(&state, width, height, pt.x, pt.y),
                Some(BatchRenderQueueAction::RetryTask(row.task_id))
            );
        }
        if let Some(cancel_rect) = row.cancel_button_rect {
            let pt = center_of(cancel_rect);
            assert_eq!(
                hit_test_batch_render_queue(&state, width, height, pt.x, pt.y),
                Some(BatchRenderQueueAction::CancelTask(row.task_id))
            );
        }
    }
}

#[test]
fn state_machine_handles_selection_retry_cancel_and_cleanup() {
    let mut state = BatchRenderQueueState::sample(DawThemeId::WarmAnalog);
    assert!(state.apply_action(BatchRenderQueueAction::SelectTask(102)));
    assert_eq!(state.selected_task_id, Some(102));
    assert!(!state.apply_action(BatchRenderQueueAction::SelectTask(102)));

    assert!(state.apply_action(BatchRenderQueueAction::RetryAllFailed));
    assert_eq!(state.counts().failed, 0);
    assert!(!state.apply_action(BatchRenderQueueAction::RetryAllFailed));

    assert!(state.apply_action(BatchRenderQueueAction::CancelAllActive));
    assert_eq!(state.counts().running, 0);
    assert_eq!(state.counts().queued, 0);
    assert!(!state.apply_action(BatchRenderQueueAction::CancelAllActive));

    state.selected_task_id = Some(103);
    assert!(state.apply_action(BatchRenderQueueAction::ClearCompleted));
    assert_eq!(state.counts().completed, 0);
    assert_ne!(state.selected_task_id, Some(103));
    assert!(!state.apply_action(BatchRenderQueueAction::ClearCompleted));
}

#[test]
fn pure_simplified_chinese_copy_and_formatters_pass_audit() {
    assert_eq!(UI_COPY_CATALOG.len(), 38);
    let forbidden = [
        concat!("BATCH", "RENDER"),
        concat!("R", "FC"),
        concat!("A", "DR"),
        concat!("Iss", "ue"),
        concat!("Draw", "2d"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("crates", "/"),
    ];

    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(contains_cjk(entry));
        assert!(!entry.chars().any(|ch| ch.is_ascii_alphabetic()));
        for token in forbidden {
            assert!(!entry.contains(token));
        }
    }

    assert_eq!(format_count_label("排队中", 4), "排队中 4");
    assert_eq!(format_eta_text(42), "预计剩余 42秒");
    assert_eq!(format_eta_text(125), "预计剩余 2分05秒");

    let state = BatchRenderQueueState::sample(DawThemeId::Light);
    let cmds = render_batch_render_queue_for_theme(&state, 1280.0, 800.0);
    for text in collect_text_commands(&cmds) {
        assert!(contains_cjk(text) || text.ends_with('%'));
        assert!(!text.chars().any(|ch| ch.is_ascii_alphabetic()));
    }
}

#[test]
fn suite_file_keeps_source_hygiene() {
    let suite_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("batch_render_queue_ui_suite.rs");
    let content = std::fs::read_to_string(&suite_path).unwrap_or_default();
    assert!(!content.is_empty());

    let tok_rgba = concat!("Draw2dColor", "::", "Rgba");
    let tok_raw = concat!("un", "safe");
    let tok_abi = concat!("ext", "ern");
    let tok_umap = concat!("Hash", "Map");
    let tok_uset = concat!("Hash", "Set");
    let tok_line = concat!("/", "/");
    let tok_open = concat!("/", "*");
    let tok_close = concat!("*", "/");

    for forbidden in [
        tok_rgba, tok_raw, tok_abi, tok_umap, tok_uset, tok_line, tok_open, tok_close,
    ] {
        assert!(!content.contains(forbidden));
    }
}
