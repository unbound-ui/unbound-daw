use unbound_app::prelude::DirtyFlags;
use unbound_daw::bridge::TransportState;
use unbound_daw::views::piano_roll::build_piano_roll_draw_commands;
use unbound_daw::views::timeline::{build_timeline_draw_commands, hit_test_timeline_clip};
use unbound_daw::views::viewmodel::{
    ClipDragMode, FrameInvalidationTracker, MAX_FRAME_PRIMITIVES_BUDGET, PianoRollViewState,
    QuantizeGrid, TimelineViewState, ViewModelError, WorkspaceAction, check_clip_overlap,
    compile_workspace_action, track_color_token,
};
use unbound_daw_core::bus::Actor;
use unbound_daw_core::id::{ClipId, TrackId};
use unbound_daw_core::timebase::PPQ;

use super::{commit_action, new_test_bus};

#[test]
fn quantize_grid_exact_ppq_ticks_and_zero_drift() {
    assert_eq!(PPQ, 960);
    assert_eq!(QuantizeGrid::Quarter.ticks(), 960);
    assert_eq!(QuantizeGrid::Eighth.ticks(), 480);
    assert_eq!(QuantizeGrid::Sixteenth.ticks(), 240);
    assert_eq!(QuantizeGrid::ThirtySecond.ticks(), 120);
    assert_eq!(QuantizeGrid::EighthTriplet.ticks(), 320);
    assert_eq!(QuantizeGrid::SixteenthTriplet.ticks(), 160);

    assert_eq!(QuantizeGrid::Quarter.quantize_tick(950), 960);
    assert_eq!(QuantizeGrid::EighthTriplet.quantize_tick(310), 320);
    assert_eq!(QuantizeGrid::SixteenthTriplet.quantize_tick(155), 160);
    assert_eq!(QuantizeGrid::Sixteenth.quantize_duration(50), 240);
}

#[test]
fn timeline_clip_drag_overlap_split_duplicate_rename_and_undo_redo() {
    let mut bus = new_test_bus();

    commit_action(
        &mut bus,
        &WorkspaceAction::AddTrack {
            name: "主旋律".to_string(),
            color_index: 3,
        },
    );
    let track_id: TrackId = *bus.snapshot().tracks.keys().next().expect("track created");
    assert_eq!(bus.snapshot().tracks[&track_id].color_index, 3);

    commit_action(
        &mut bus,
        &WorkspaceAction::SetTrackColor {
            track_id,
            color_index: 7,
        },
    );
    assert_eq!(bus.snapshot().tracks[&track_id].color_index, 7);

    commit_action(
        &mut bus,
        &WorkspaceAction::SetLoopRegion {
            enabled: true,
            start_tick: Some(0),
            end_tick: Some(4 * 4 * PPQ),
        },
    );
    assert!(bus.snapshot().loop_enabled);
    assert_eq!(
        bus.snapshot().loop_region.expect("loop region").end().get(),
        4 * 4 * PPQ
    );

    commit_action(
        &mut bus,
        &WorkspaceAction::AddMidiClip {
            track_id,
            name: "段落 A".to_string(),
            start_tick: 0,
            duration_ticks: 4 * PPQ,
        },
    );
    let clip_id: ClipId = *bus.snapshot().tracks[&track_id]
        .clips
        .keys()
        .next()
        .expect("clip created");

    commit_action(
        &mut bus,
        &WorkspaceAction::AddMidiNote {
            track_id,
            clip_id,
            start_offset: 0,
            duration: 3 * PPQ,
            pitch: 60,
            velocity: 100,
        },
    );

    commit_action(
        &mut bus,
        &WorkspaceAction::RenameMidiClip {
            track_id,
            clip_id,
            name: "主歌 A".to_string(),
        },
    );
    assert_eq!(
        bus.snapshot().tracks[&track_id].clips[&clip_id]
            .name
            .as_str(),
        "主歌 A"
    );

    commit_action(
        &mut bus,
        &WorkspaceAction::DuplicateMidiClip {
            track_id,
            source_clip_id: clip_id,
            target_start_tick: 4 * PPQ,
        },
    );
    assert_eq!(bus.snapshot().tracks[&track_id].clips.len(), 2);

    let overlap_err = compile_workspace_action(
        &bus.snapshot(),
        &WorkspaceAction::MoveMidiClip {
            track_id,
            clip_id,
            start_tick: 2 * PPQ,
            duration_ticks: 4 * PPQ,
        },
        Actor::Human,
    )
    .expect_err("overlap must be rejected");
    assert_eq!(overlap_err, ViewModelError::ClipOverlap);

    let mut tl = TimelineViewState::default();
    let clip_snapshot = bus.snapshot().tracks[&track_id].clips[&clip_id].clone();
    tl.begin_clip_drag(track_id, &clip_snapshot, ClipDragMode::Move);
    tl.update_clip_drag(&bus.snapshot().tracks[&track_id], (2 * PPQ) as i64);
    assert!(tl.drag_preview.expect("drag preview").overlap_conflict);
    assert!(tl.commit_clip_drag().is_none());

    commit_action(
        &mut bus,
        &WorkspaceAction::SplitMidiClip {
            track_id,
            clip_id,
            split_tick: 2 * PPQ,
        },
    );
    assert_eq!(bus.snapshot().tracks[&track_id].clips.len(), 3);
    assert_eq!(
        bus.snapshot().tracks[&track_id].clips[&clip_id]
            .duration
            .get(),
        2 * PPQ
    );

    let _ = bus.undo().expect("undo split");
    assert_eq!(bus.snapshot().tracks[&track_id].clips.len(), 2);
    let _ = bus.redo().expect("redo split");
    assert_eq!(bus.snapshot().tracks[&track_id].clips.len(), 3);
}

#[test]
fn high_density_viewport_culling_and_60fps_invalidation_budget() {
    let mut bus = new_test_bus();
    for i in 0..16u8 {
        commit_action(
            &mut bus,
            &WorkspaceAction::AddTrack {
                name: format!("音轨 {}", i + 1),
                color_index: i % 12,
            },
        );
    }

    let track_ids: Vec<TrackId> = bus.snapshot().tracks.keys().copied().collect();
    for &tid in &track_ids {
        for bar in 0..16u64 {
            commit_action(
                &mut bus,
                &WorkspaceAction::AddMidiClip {
                    track_id: tid,
                    name: format!("片段 {bar}"),
                    start_tick: bar * 4 * PPQ,
                    duration_ticks: 4 * PPQ,
                },
            );
        }
    }

    let first_tid = track_ids[0];
    let first_cid = *bus.snapshot().tracks[&first_tid]
        .clips
        .keys()
        .next()
        .expect("clip");
    for n in 0..200u64 {
        commit_action(
            &mut bus,
            &WorkspaceAction::AddMidiNote {
                track_id: first_tid,
                clip_id: first_cid,
                start_offset: (n % 32) * 120,
                duration: 120,
                pitch: (36 + (n % 48)) as u8,
                velocity: 96,
            },
        );
    }

    let tl_state = TimelineViewState::default();
    let tl_cmds = build_timeline_draw_commands(&bus.snapshot(), &tl_state, 960, 820.0, 340.0);
    assert!(!tl_cmds.is_empty());
    assert!(tl_cmds.len() <= MAX_FRAME_PRIMITIVES_BUDGET);

    let hit = hit_test_timeline_clip(&bus.snapshot(), &tl_state, 20.0, 40.0);
    assert_eq!(hit, Some((first_tid, first_cid, ClipDragMode::Move)));

    let pr_state = PianoRollViewState::default();
    let pr_cmds = build_piano_roll_draw_commands(
        Some(&bus.snapshot().tracks[&first_tid].clips[&first_cid]),
        &pr_state,
        960,
        4,
        900.0,
        220.0,
    );
    assert!(!pr_cmds.is_empty());
    assert!(pr_cmds.len() <= MAX_FRAME_PRIMITIVES_BUDGET);

    let mut tracker = FrameInvalidationTracker::default();
    assert_eq!(
        tracker.evaluate_tick(TransportState::Stopped, 0, false),
        DirtyFlags::NONE
    );
    assert_eq!(
        tracker.evaluate_tick(TransportState::Playing, 120, true),
        DirtyFlags::PAINT
    );
    assert_eq!(
        tracker.evaluate_tick(TransportState::Stopped, 120, false),
        DirtyFlags::PAINT
    );
    assert_eq!(
        tracker.evaluate_tick(TransportState::Stopped, 120, false),
        DirtyFlags::NONE
    );
    assert_eq!(
        tracker.notify_layout_change(),
        DirtyFlags::PAINT | DirtyFlags::LAYOUT
    );

    assert_ne!(track_color_token(0), track_color_token(1));
    assert!(!check_clip_overlap(
        &bus.snapshot().tracks[&first_tid],
        None,
        200 * PPQ,
        4 * PPQ
    ));
}
