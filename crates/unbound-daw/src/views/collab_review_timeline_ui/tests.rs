use crate::views::collab_review_timeline_ui::copy::{
    COPY_ROLE_MASTER, COPY_ROLE_MIX, COPY_ROLE_OWNER, COPY_ROLE_REVIEWER, UI_COPY_CATALOG,
};
use crate::views::collab_review_timeline_ui::hit_test::hit_test_collab_timeline;
use crate::views::collab_review_timeline_ui::layout::compute_layout;
use crate::views::collab_review_timeline_ui::render::{
    CollabTimelineColors, build_collab_timeline_commands, count_collab_timeline_primitives,
};
use crate::views::collab_review_timeline_ui::state::{
    COLLAB_REVIEW_TIMELINE_MAX_PRIMITIVES, CollabReviewTimelineView, CollabTimelineUiCommand,
    CollabTimelineUiSnapshot, PeerChipSnapshot, STATUS_APPROVED, STATUS_CHANGES_REQUESTED,
    STATUS_OPEN, STATUS_RESOLVED, ThreadFilterTab, TimelineThreadPinSnapshot,
};
use crate::views::studio_theme::ssot::DawThemeId;

fn sample_full_snapshot() -> CollabTimelineUiSnapshot {
    let roles = [
        COPY_ROLE_OWNER,
        COPY_ROLE_MIX,
        COPY_ROLE_MASTER,
        COPY_ROLE_REVIEWER,
    ];
    let peers: Vec<PeerChipSnapshot> = (0..8)
        .map(|i| PeerChipSnapshot {
            peer_id: format!("peer-{i}"),
            display_name: format!("协作者{i}"),
            role_label_zh: roles[i % roles.len()].to_string(),
            is_playing: i % 2 == 0,
            is_followed: i == 0,
        })
        .collect();

    let pins: Vec<TimelineThreadPinSnapshot> = (0..24)
        .map(|i| TimelineThreadPinSnapshot {
            thread_id: format!("thread-{i}"),
            timecode_label: format!("0{}:{}", i / 6, (i % 6) * 10),
            position_ratio: ((i as u16) * 40).min(1000),
            title: format!("混音评审要点 {i}"),
            reply_count: (i % 5) as u16,
            status_code: (i % 4) as u8,
            selected: i == 0,
        })
        .collect();

    let mut view = CollabReviewTimelineView::new(CollabTimelineUiSnapshot {
        active_filter: ThreadFilterTab::All,
        follow_enabled: true,
        followed_peer_name: Some("协作者0".to_string()),
        peers,
        pins,
        selected_thread_id: Some("thread-0".to_string()),
        open_count: 0,
        changes_requested_count: 0,
        approved_count: 0,
    });
    view.recompute_counts();
    view.state
}

#[test]
fn primitive_budget_holds_at_1280x720() {
    let snap = sample_full_snapshot();
    let stats = count_collab_timeline_primitives(&snap, DawThemeId::Dark, 1280.0, 720.0);
    assert!(stats.total_primitives > 0);
    assert!(stats.total_primitives <= COLLAB_REVIEW_TIMELINE_MAX_PRIMITIVES);
}

#[test]
fn primitive_budget_holds_at_1920x1080() {
    let snap = sample_full_snapshot();
    let stats = count_collab_timeline_primitives(&snap, DawThemeId::Light, 1920.0, 1080.0);
    assert!(stats.total_primitives > 0);
    assert!(stats.total_primitives <= COLLAB_REVIEW_TIMELINE_MAX_PRIMITIVES);
}

#[test]
fn all_four_themes_render_within_budget() {
    let snap = sample_full_snapshot();
    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    for theme in themes {
        let (cmds, stats) = build_collab_timeline_commands(&snap, theme, 1280.0, 720.0);
        assert_eq!(cmds.len(), stats.total_primitives);
        assert!(stats.total_primitives <= COLLAB_REVIEW_TIMELINE_MAX_PRIMITIVES);
    }
}

#[test]
fn theme_colors_differ_between_dark_and_light() {
    let dark = CollabTimelineColors::for_theme(DawThemeId::Dark);
    let light = CollabTimelineColors::for_theme(DawThemeId::Light);
    assert_ne!(dark.canvas_bg, light.canvas_bg);
    assert_ne!(dark.text_primary, light.text_primary);
}

#[test]
fn copy_catalog_contains_simplified_chinese_only() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
        );
    }
}

#[test]
fn hit_test_selects_every_filter_tab() {
    let snap = sample_full_snapshot();
    let layout = compute_layout(&snap, 1280.0, 720.0);
    assert_eq!(layout.filter_tabs.len(), 5);
    for tab_rect in &layout.filter_tabs {
        let cx = tab_rect.rect.origin.x + tab_rect.rect.size.width * 0.5;
        let cy = tab_rect.rect.origin.y + tab_rect.rect.size.height * 0.5;
        let cmd = hit_test_collab_timeline(&snap, 1280.0, 720.0, cx, cy);
        assert_eq!(
            cmd,
            Some(CollabTimelineUiCommand::SelectFilter(tab_rect.tab))
        );
    }
}

#[test]
fn hit_test_toggles_follow_mode() {
    let snap = sample_full_snapshot();
    let layout = compute_layout(&snap, 1280.0, 720.0);
    let cx = layout.follow_toggle_rect.origin.x + 10.0;
    let cy = layout.follow_toggle_rect.origin.y + 10.0;
    let cmd = hit_test_collab_timeline(&snap, 1280.0, 720.0, cx, cy);
    assert_eq!(cmd, Some(CollabTimelineUiCommand::ToggleFollowMode(false)));
}

#[test]
fn hit_test_follows_peer_chip() {
    let snap = sample_full_snapshot();
    let layout = compute_layout(&snap, 1280.0, 720.0);
    let chip = &layout.peer_chips[2];
    let cx = chip.rect.origin.x + 12.0;
    let cy = chip.rect.origin.y + 12.0;
    let cmd = hit_test_collab_timeline(&snap, 1280.0, 720.0, cx, cy);
    assert_eq!(
        cmd,
        Some(CollabTimelineUiCommand::FollowPeer("peer-2".to_string()))
    );
}

#[test]
fn hit_test_selects_timeline_pin() {
    let snap = sample_full_snapshot();
    let layout = compute_layout(&snap, 1280.0, 720.0);
    let pin = &layout.pin_rects[5];
    let cx = pin.rect.origin.x + 10.0;
    let cy = pin.rect.origin.y + 10.0;
    let cmd = hit_test_collab_timeline(&snap, 1280.0, 720.0, cx, cy);
    assert_eq!(
        cmd,
        Some(CollabTimelineUiCommand::SelectThread(
            "thread-5".to_string()
        ))
    );
}

#[test]
fn hit_test_triggers_jump_and_status_buttons() {
    let snap = sample_full_snapshot();
    let layout = compute_layout(&snap, 1280.0, 720.0);
    let jump = layout.jump_button_rect;
    assert!(jump.is_some());
    if let Some(rect) = jump {
        let cmd = hit_test_collab_timeline(
            &snap,
            1280.0,
            720.0,
            rect.origin.x + 12.0,
            rect.origin.y + 10.0,
        );
        assert_eq!(
            cmd,
            Some(CollabTimelineUiCommand::JumpToThreadTimecode(
                "thread-0".to_string()
            ))
        );
    }

    assert_eq!(layout.status_buttons.len(), 4);
    for btn in &layout.status_buttons {
        let cmd = hit_test_collab_timeline(
            &snap,
            1280.0,
            720.0,
            btn.rect.origin.x + 10.0,
            btn.rect.origin.y + 10.0,
        );
        assert_eq!(
            cmd,
            Some(CollabTimelineUiCommand::SetThreadStatus {
                thread_id: "thread-0".to_string(),
                status_code: btn.status_code,
            })
        );
    }
}

#[test]
fn hit_test_out_of_bounds_returns_none() {
    let snap = sample_full_snapshot();
    assert_eq!(
        hit_test_collab_timeline(&snap, 1280.0, 720.0, -5.0, 10.0),
        None
    );
    assert_eq!(
        hit_test_collab_timeline(&snap, 1280.0, 720.0, 10.0, -5.0),
        None
    );
    assert_eq!(
        hit_test_collab_timeline(&snap, 1280.0, 720.0, 2000.0, 10.0),
        None
    );
    assert_eq!(
        hit_test_collab_timeline(&snap, 1280.0, 720.0, 10.0, 900.0),
        None
    );
    assert_eq!(
        hit_test_collab_timeline(&snap, 1280.0, 720.0, f32::NAN, 10.0),
        None
    );
}

#[test]
fn apply_command_updates_filter_and_counts() {
    let mut view = CollabReviewTimelineView::new(sample_full_snapshot());
    assert_eq!(view.state.open_count, 6);
    assert_eq!(view.state.changes_requested_count, 6);
    assert_eq!(view.state.approved_count, 6);

    view.apply_command(&CollabTimelineUiCommand::SetThreadStatus {
        thread_id: "thread-0".to_string(),
        status_code: STATUS_APPROVED,
    });
    assert_eq!(view.state.open_count, 5);
    assert_eq!(view.state.approved_count, 7);

    view.apply_command(&CollabTimelineUiCommand::SelectFilter(
        ThreadFilterTab::ChangesRequested,
    ));
    assert_eq!(view.filtered_pins().len(), 6);
    assert!(
        view.filtered_pins()
            .iter()
            .all(|p| p.status_code == STATUS_CHANGES_REQUESTED)
    );
}

#[test]
fn apply_command_follow_peer_and_disable() {
    let mut view = CollabReviewTimelineView::new(sample_full_snapshot());
    view.apply_command(&CollabTimelineUiCommand::FollowPeer("peer-3".to_string()));
    assert!(view.state.follow_enabled);
    assert_eq!(view.state.followed_peer_name.as_deref(), Some("协作者3"));
    assert!(view.state.peers[3].is_followed);
    assert!(!view.state.peers[0].is_followed);

    view.apply_command(&CollabTimelineUiCommand::ToggleFollowMode(false));
    assert!(!view.state.follow_enabled);
    assert_eq!(view.state.followed_peer_name, None);
    assert!(view.state.peers.iter().all(|p| !p.is_followed));
}

#[test]
fn filter_tabs_cover_all_statuses() {
    let view = CollabReviewTimelineView::new(sample_full_snapshot());
    assert_eq!(view.filtered_pins().len(), 24);
    assert!(ThreadFilterTab::OpenOnly.matches_status(STATUS_OPEN));
    assert!(ThreadFilterTab::ChangesRequested.matches_status(STATUS_CHANGES_REQUESTED));
    assert!(ThreadFilterTab::Approved.matches_status(STATUS_APPROVED));
    assert!(ThreadFilterTab::Resolved.matches_status(STATUS_RESOLVED));
    assert!(!ThreadFilterTab::OpenOnly.matches_status(STATUS_APPROVED));
}

#[test]
fn empty_snapshot_renders_safely() {
    let snap = CollabTimelineUiSnapshot::default();
    let stats = count_collab_timeline_primitives(&snap, DawThemeId::WarmAnalog, 1280.0, 720.0);
    assert!(stats.total_primitives > 0);
    assert!(stats.total_primitives <= COLLAB_REVIEW_TIMELINE_MAX_PRIMITIVES);
    let layout = compute_layout(&snap, 1280.0, 720.0);
    assert!(layout.jump_button_rect.is_none());
    assert!(layout.status_buttons.is_empty());
}

#[test]
fn rendering_is_deterministic() {
    let snap = sample_full_snapshot();
    let (cmds_a, stats_a) =
        build_collab_timeline_commands(&snap, DawThemeId::HighContrast, 1280.0, 720.0);
    let (cmds_b, stats_b) =
        build_collab_timeline_commands(&snap, DawThemeId::HighContrast, 1280.0, 720.0);
    assert_eq!(stats_a, stats_b);
    assert_eq!(cmds_a.len(), cmds_b.len());
}
