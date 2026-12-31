use unbound_daw_core::mastering_album::{
    AlbumTrackEntry, CrossfadeCurveKind, DEFAULT_ALBUM_SAMPLE_RATE_HZ, DeliveryMedium,
};
use unbound_ui::math::Rect;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::mastering_delivery_ui::{
    COMBINED_MASTERING_DELIVERY_MAX_PRIMITIVES, DeliveryFormat, DeliveryJobStatus,
    MASTERING_DELIVERY_MAX_PRIMITIVES, MasteringDeliveryAction, MasteringDeliveryState,
    MasteringDeliveryView, UI_COPY_CATALOG,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

fn all_colors_are_tokens(cmd: &Draw2dCommand) -> bool {
    match cmd {
        Draw2dCommand::Rect { fill, stroke, .. }
        | Draw2dCommand::RoundedRect { fill, stroke, .. }
        | Draw2dCommand::Circle { fill, stroke, .. } => {
            matches!(fill, Draw2dColor::Token(_)) && matches!(stroke, Draw2dColor::Token(_))
        }
        Draw2dCommand::Line { color, .. }
        | Draw2dCommand::Polyline { color, .. }
        | Draw2dCommand::Text { color, .. } => matches!(color, Draw2dColor::Token(_)),
        _ => true,
    }
}

#[test]
fn copy_catalog_is_non_empty_and_simplified_chinese() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(entry.chars().any(|ch| ch >= '\u{4e00}' && ch <= '\u{9fff}'));
    }
}

#[test]
fn all_four_themes_render_with_tokens_only_and_within_budget() {
    let bounds = Rect::new(0.0, 0.0, 1280.0, 720.0);
    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    for theme_id in themes {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        assert_eq!(tokens.id, theme_id);

        let mut state = MasteringDeliveryState::sample_workbench();
        assert!(state.apply_action(MasteringDeliveryAction::SetTheme(theme_id)));
        let (cmds, stats) = MasteringDeliveryView::render_with_stats(&state, bounds);
        assert!(!cmds.is_empty());
        assert!(stats.total_primitives <= MASTERING_DELIVERY_MAX_PRIMITIVES);
        assert!(stats.total_primitives + 1150 <= COMBINED_MASTERING_DELIVERY_MAX_PRIMITIVES);
        assert!(cmds.iter().all(all_colors_are_tokens));
    }
}

#[test]
fn stress_render_stays_under_primitive_cap() {
    let mut state = MasteringDeliveryState::sample_workbench();
    let sr = DEFAULT_ALBUM_SAMPLE_RATE_HZ;
    state.album.tracks.clear();
    for i in 0..16u64 {
        state.album.tracks.push(AlbumTrackEntry {
            slot_id: i + 1,
            track_number: (i + 1) as u8,
            title: format!("测试曲目{}", i + 1),
            performer: "演奏者".to_string(),
            songwriter: "作词".to_string(),
            composer: "作曲".to_string(),
            arranger: "编曲".to_string(),
            message: String::new(),
            isrc: Some(format!("CNZ0126000{:02}", i + 1)),
            audio_asset_id: None,
            trim_start_frames: 0,
            trim_end_frames: u64::from(sr) * 180,
            trim_gain_db: 0.0,
            pre_gap_frames: u64::from(sr) * 2,
            crossfade_overlap_frames: 0,
            crossfade_curve: CrossfadeCurveKind::EqualPowerCosine,
        });
    }
    state.recompute_validation();
    for i in 0..10u64 {
        assert!(state.apply_action(MasteringDeliveryAction::EnqueueJob {
            format: DeliveryFormat::Wav24,
            label: format!("批量任务{}", i + 1),
        }));
    }
    let bounds = Rect::new(0.0, 0.0, 1440.0, 900.0);
    let (cmds, stats) = MasteringDeliveryView::render_with_stats(&state, bounds);
    assert_eq!(cmds.len(), stats.total_primitives);
    assert!(stats.total_primitives <= MASTERING_DELIVERY_MAX_PRIMITIVES);
    assert!(cmds.iter().all(all_colors_are_tokens));
}

#[test]
fn track_reorder_and_medium_switch_update_checksum() {
    let mut state = MasteringDeliveryState::sample_workbench();
    let initial_checksum = state.checksum;
    assert!(state.apply_action(MasteringDeliveryAction::MoveTrackDown(0)));
    assert_ne!(state.checksum, initial_checksum);
    assert_eq!(state.album.tracks[0].slot_id, 2);
    assert_eq!(state.album.tracks[1].slot_id, 1);

    assert!(state.apply_action(MasteringDeliveryAction::SwitchMedium(
        DeliveryMedium::DigitalAlbum,
    )));
    assert_eq!(state.album.medium, DeliveryMedium::DigitalAlbum);
}

#[test]
fn delivery_queue_lifecycle_transitions() {
    let mut state = MasteringDeliveryState::sample_workbench();
    assert!(state.apply_action(MasteringDeliveryAction::EnqueueJob {
        format: DeliveryFormat::Opus,
        label: "网络分发包".to_string(),
    }));
    let new_id = state.next_job_id - 1;
    assert!(state.apply_action(MasteringDeliveryAction::FailJob(new_id)));
    assert!(state.apply_action(MasteringDeliveryAction::RetryJob(new_id)));
    assert!(state.apply_action(MasteringDeliveryAction::CompleteJob(new_id)));
    let summary = state.queue_summary();
    assert_eq!(summary.completed, 2);
    assert!(state.apply_action(MasteringDeliveryAction::CancelJob(3)));
    let cancelled = state
        .jobs
        .iter()
        .find(|job| job.job_id == 3)
        .map(|job| job.status);
    assert_eq!(cancelled, Some(DeliveryJobStatus::Cancelled));
}
