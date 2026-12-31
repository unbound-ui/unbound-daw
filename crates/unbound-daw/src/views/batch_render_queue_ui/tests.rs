use std::path::Path;

use crate::views::batch_render_queue_ui::{
    BatchRenderQueueAction, BatchRenderQueueState, MAX_BATCH_RENDER_QUEUE_COMMANDS,
    RenderTaskStatus, UI_COPY_CATALOG, compute_batch_render_queue_layout,
    hit_test_batch_render_queue, render_batch_render_queue_commands,
    render_batch_render_queue_for_theme,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[test]
fn ui_copy_catalog_is_fully_simplified_chinese() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let forbidden = [
        concat!("BATCH", "RENDER"),
        concat!("R", "FC"),
        concat!("Iss", "ue"),
        concat!("A", "DR"),
        concat!("Draw", "2d"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("crates", "/"),
    ];
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)),
            "文案条目必须包含简体中文: {entry}"
        );
        assert!(
            !entry.chars().any(|ch| ch.is_ascii_alphabetic()),
            "文案目录不得包含英文字符: {entry}"
        );
        for token in forbidden {
            assert!(
                !entry.contains(token),
                "文案不得包含内部术语 {token}: {entry}"
            );
        }
    }
}

#[test]
fn all_four_themes_render_within_command_budget() {
    let viewports = [(1280.0_f32, 800.0_f32), (1024.0, 720.0), (640.0, 420.0)];
    for theme_id in DawThemeId::ALL {
        let state = BatchRenderQueueState::sample(theme_id);
        let tokens = StudioThemeTokens::for_theme(theme_id);
        for (w, h) in viewports {
            let cmds = render_batch_render_queue_commands(&state, tokens, w, h);
            assert!(!cmds.is_empty());
            assert!(cmds.len() <= MAX_BATCH_RENDER_QUEUE_COMMANDS);
            let via_theme = render_batch_render_queue_for_theme(&state, w, h);
            assert_eq!(cmds.len(), via_theme.len());
        }
    }
}

#[test]
fn all_four_themes_use_distinct_studio_tokens() {
    let mut surfaces = Vec::new();
    for theme_id in DawThemeId::ALL {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        assert!(!surfaces.contains(&tokens.surface.canvas));
        surfaces.push(tokens.surface.canvas);
    }
    assert_eq!(surfaces.len(), 4);
}

#[test]
fn hit_testing_covers_toolbar_row_and_action_buttons() {
    let state = BatchRenderQueueState::sample(DawThemeId::Dark);
    let w = 1280.0;
    let h = 760.0;
    let layout = compute_batch_render_queue_layout(&state, w, h);

    let retry_all = layout.retry_all_button_rect;
    assert_eq!(
        hit_test_batch_render_queue(
            &state,
            w,
            h,
            retry_all.origin.x + retry_all.size.x * 0.5,
            retry_all.origin.y + retry_all.size.y * 0.5
        ),
        Some(BatchRenderQueueAction::RetryAllFailed)
    );

    let cancel_all = layout.cancel_active_button_rect;
    assert_eq!(
        hit_test_batch_render_queue(
            &state,
            w,
            h,
            cancel_all.origin.x + cancel_all.size.x * 0.5,
            cancel_all.origin.y + cancel_all.size.y * 0.5
        ),
        Some(BatchRenderQueueAction::CancelAllActive)
    );

    let clear_done = layout.clear_done_button_rect;
    assert_eq!(
        hit_test_batch_render_queue(
            &state,
            w,
            h,
            clear_done.origin.x + clear_done.size.x * 0.5,
            clear_done.origin.y + clear_done.size.y * 0.5
        ),
        Some(BatchRenderQueueAction::ClearCompleted)
    );

    let mut saw_retry = false;
    let mut saw_cancel = false;
    for row in &layout.rows {
        if let Some(retry_rect) = row.retry_button_rect {
            saw_retry = true;
            assert_eq!(
                hit_test_batch_render_queue(
                    &state,
                    w,
                    h,
                    retry_rect.origin.x + retry_rect.size.x * 0.5,
                    retry_rect.origin.y + retry_rect.size.y * 0.5
                ),
                Some(BatchRenderQueueAction::RetryTask(row.task_id))
            );
        }
        if let Some(cancel_rect) = row.cancel_button_rect {
            saw_cancel = true;
            assert_eq!(
                hit_test_batch_render_queue(
                    &state,
                    w,
                    h,
                    cancel_rect.origin.x + cancel_rect.size.x * 0.5,
                    cancel_rect.origin.y + cancel_rect.size.y * 0.5
                ),
                Some(BatchRenderQueueAction::CancelTask(row.task_id))
            );
        }
        assert_eq!(
            hit_test_batch_render_queue(
                &state,
                w,
                h,
                row.title_rect.origin.x + 8.0,
                row.title_rect.origin.y + 8.0
            ),
            Some(BatchRenderQueueAction::SelectTask(row.task_id))
        );
    }
    assert!(saw_retry);
    assert!(saw_cancel);
    assert_eq!(hit_test_batch_render_queue(&state, w, h, -10.0, -10.0), None);
}

#[test]
fn state_machine_retry_cancel_and_clear_transitions() {
    let mut state = BatchRenderQueueState::sample(DawThemeId::WarmAnalog);

    assert!(state.apply_action(BatchRenderQueueAction::RetryTask(104)));
    let task_104 = state.tasks.iter().find(|task| task.id == 104);
    assert!(matches!(
        task_104,
        Some(task) if task.status == RenderTaskStatus::Queued
            && task.progress == 0.0
            && task.error_reason.is_none()
    ));

    assert!(state.apply_action(BatchRenderQueueAction::CancelTask(101)));
    let task_101 = state.tasks.iter().find(|task| task.id == 101);
    assert!(matches!(
        task_101,
        Some(task) if task.status == RenderTaskStatus::Cancelled
    ));

    assert!(state.apply_action(BatchRenderQueueAction::CancelAllActive));
    assert_eq!(state.counts().running, 0);
    assert_eq!(state.counts().queued, 0);

    assert!(state.apply_action(BatchRenderQueueAction::ClearCompleted));
    assert_eq!(state.counts().completed, 0);
}

#[test]
fn empty_queue_progress_and_render_are_safe() {
    let state = BatchRenderQueueState::new(DawThemeId::Light);
    assert_eq!(state.overall_progress(), 0.0);
    let cmds = render_batch_render_queue_for_theme(&state, 960.0, 600.0);
    assert!(!cmds.is_empty());
    assert!(cmds.len() <= MAX_BATCH_RENDER_QUEUE_COMMANDS);
}

#[test]
fn progress_bar_fill_scales_with_progress_and_clamps() {
    let mut state = BatchRenderQueueState::sample(DawThemeId::HighContrast);
    if let Some(task) = state.tasks.iter_mut().find(|item| item.id == 101) {
        task.progress = 1.75;
    }
    let layout = compute_batch_render_queue_layout(&state, 1280.0, 800.0);
    if let Some(row) = layout.rows.iter().find(|item| item.task_id == 101) {
        assert!((row.progress_fill_rect.size.x - row.progress_track_rect.size.x).abs() < 1e-3);
    }
    assert!(
        layout.overall_progress_fill_rect.size.x <= layout.overall_progress_track_rect.size.x + 1e-3
    );
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/views/batch_render_queue_ui");
    let tok_rgba = concat!("Draw2dColor", "::", "Rgba");
    let tok_raw = concat!("un", "safe");
    let tok_abi = concat!("ext", "ern");
    let tok_umap = concat!("Hash", "Map");
    let tok_uset = concat!("Hash", "Set");
    let tok_line_comment = concat!("/", "/");
    let tok_block_open = concat!("/", "*");
    let tok_block_close = concat!("*", "/");
    let tok_uw = concat!("un", "wrap");
    let tok_ex = concat!("ex", "pect");
    let tok_pn = concat!("pan", "ic!");

    let entries = std::fs::read_dir(&dir);
    assert!(entries.is_ok());
    let mut checked = 0usize;
    if let Ok(read_dir) = entries {
        for entry in read_dir.flatten() {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
                continue;
            }
            checked += 1;
            let Ok(content) = std::fs::read_to_string(&path) else {
                continue;
            };
            assert!(!content.is_empty());
            for forbidden in [
                tok_rgba,
                tok_raw,
                tok_abi,
                tok_umap,
                tok_uset,
                tok_line_comment,
                tok_block_open,
                tok_block_close,
                tok_uw,
                tok_ex,
                tok_pn,
            ] {
                assert!(
                    !content.contains(forbidden),
                    "禁用标记 {forbidden} 出现在 {:?}",
                    path
                );
            }
        }
    }
    assert_eq!(checked, 3);
}
