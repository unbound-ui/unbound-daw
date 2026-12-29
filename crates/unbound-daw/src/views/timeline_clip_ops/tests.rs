use std::collections::BTreeMap;

use unbound_daw_core::audio_clip::{AudioAssetRef, AudioClip, AudioFadeCurve};
use unbound_daw_core::id::{AudioAssetId, AudioClipId, ClipId, PatchNodeId, TrackId};
use unbound_daw_core::model::{GainDb, MidiClip, Pan, Project, Track};
use unbound_daw_core::patch::{NodeKindId, NonEmptyString, PatchGraph, PatchNode};
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, PPQ, Tick, TickDuration, TimeSignature, Timebase,
};
use unbound_daw_dsp::NODE_KIND_OUTPUT;
use unbound_ui::math::Vec2;

use crate::views::timeline_clip_ops::{
    CONTEXT_MENU_VIEWPORT_MARGIN_PX, ClipBatchCommit, ClipHandleKind, ClipRef, ContextMenuActionId,
    ContextMenuKeyOutcome, ContextMenuNavKey, MAX_CLIP_GAIN_DB, MIN_CLIP_GAIN_DB,
    MarqueeSelectionMode, TimelineClipOpsPointerOutcome, TimelineClipOpsState, UI_COPY_CATALOG,
    begin_marquee, build_batch_delete_commit, build_batch_move_commit,
    build_timeline_clip_ops_overlay_commands, clamp_fade_in, clamp_fade_out,
    compute_audio_handle_geometry, compute_context_menu_rect, finish_marquee,
    handle_context_menu_key, hit_test_clip_handles, open_context_menu, quantize_gain_db,
    route_double_click, route_pointer_move, route_primary_pointer_down, route_primary_pointer_up,
    route_secondary_click, update_marquee,
};
use crate::views::viewmodel::TimelineViewState;

fn make_test_patch(node_id: u64) -> PatchGraph {
    PatchGraph::new(PatchNode {
        id: PatchNodeId::new(node_id),
        kind: NodeKindId::new(NODE_KIND_OUTPUT).unwrap(),
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    })
}

fn make_test_project() -> (Project, ClipRef, ClipRef, ClipRef) {
    let mut project = Project::new(
        NonEmptyString::new("测试工程").unwrap(),
        Timebase::new(
            BpmMilli::new(120_000).unwrap(),
            TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
        ),
    );
    let asset_id = AudioAssetId::new(100);
    project.audio_assets.insert(
        asset_id,
        AudioAssetRef {
            id: asset_id,
            name: NonEmptyString::new("人声主轨.wav").unwrap(),
            relative_path: "audio/vocal.wav".to_string(),
            sample_rate_hz: 48_000,
            channels: 2,
            frame_count: 96_000,
            content_fnv1a_64: 42,
            extra_fields: BTreeMap::new(),
        },
    );

    let t1_id = TrackId::new(1);
    let midi_id = ClipId::new(11);
    let mut t1 = Track {
        id: t1_id,
        name: NonEmptyString::new("合成主旋律").unwrap(),
        mute: false,
        solo: false,
        gain_db: GainDb::new(0.0).unwrap(),
        pan: Pan::new(0.0).unwrap(),
        color_index: 0,
        output_target: Default::default(),
        sends: BTreeMap::new(),
        record_arm: Default::default(),
        patch: make_test_patch(1001),
        clips: BTreeMap::new(),
        audio_clips: BTreeMap::new(),
        freeze_state: Default::default(),
        extra_fields: BTreeMap::new(),
    };
    t1.clips.insert(
        midi_id,
        MidiClip {
            id: midi_id,
            name: NonEmptyString::new("主旋律乐段").unwrap(),
            start: Tick::new(0),
            duration: TickDuration::new(PPQ * 4).unwrap(),
            notes: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        },
    );

    let t2_id = TrackId::new(2);
    let audio_id_a = AudioClipId::new(21);
    let audio_id_b = AudioClipId::new(22);
    let mut t2 = Track {
        id: t2_id,
        name: NonEmptyString::new("人声音频").unwrap(),
        mute: false,
        solo: false,
        gain_db: GainDb::new(0.0).unwrap(),
        pan: Pan::new(0.0).unwrap(),
        color_index: 1,
        output_target: Default::default(),
        sends: BTreeMap::new(),
        record_arm: Default::default(),
        patch: make_test_patch(1001),
        clips: BTreeMap::new(),
        audio_clips: BTreeMap::new(),
        freeze_state: Default::default(),
        extra_fields: BTreeMap::new(),
    };
    t2.audio_clips.insert(
        audio_id_a,
        AudioClip {
            id: audio_id_a,
            asset_id,
            name: NonEmptyString::new("副歌人声").unwrap(),
            start: Tick::new(0),
            duration: TickDuration::new(PPQ * 4).unwrap(),
            source_offset_frames: 0,
            gain_db: GainDb::new(0.0).unwrap(),
            fade_in_ticks: 0,
            fade_out_ticks: 0,
            fade_curve: AudioFadeCurve::EqualPower,
            muted: false,
            stretch_mode: Default::default(),
            stretch_ratio_milli: Default::default(),
            source_bpm_milli: None,
            extra_fields: BTreeMap::new(),
        },
    );
    t2.audio_clips.insert(
        audio_id_b,
        AudioClip {
            id: audio_id_b,
            asset_id,
            name: NonEmptyString::new("尾声和声").unwrap(),
            start: Tick::new(PPQ * 6),
            duration: TickDuration::new(PPQ * 4).unwrap(),
            source_offset_frames: 0,
            gain_db: GainDb::new(-3.0).unwrap(),
            fade_in_ticks: PPQ / 4,
            fade_out_ticks: PPQ / 4,
            fade_curve: AudioFadeCurve::Linear,
            muted: false,
            stretch_mode: Default::default(),
            stretch_ratio_milli: Default::default(),
            source_bpm_milli: None,
            extra_fields: BTreeMap::new(),
        },
    );

    project.tracks.clear();
    project.tracks.insert(t1_id, t1);
    project.tracks.insert(t2_id, t2);

    (
        project,
        ClipRef::Midi {
            track_id: t1_id,
            clip_id: midi_id,
        },
        ClipRef::Audio {
            track_id: t2_id,
            audio_clip_id: audio_id_a,
        },
        ClipRef::Audio {
            track_id: t2_id,
            audio_clip_id: audio_id_b,
        },
    )
}

#[test]
fn marquee_cross_track_selection_and_shift_additive_toggle() {
    let (project, midi_ref, audio_a, audio_b) = make_test_project();
    let view_state = TimelineViewState {
        pixels_per_tick: 0.1,
        track_height_px: 64.0,
        ..TimelineViewState::default()
    };
    let mut state = TimelineClipOpsState::default();

    begin_marquee(
        &mut state,
        Vec2::new(10.0, 40.0),
        MarqueeSelectionMode::Replace,
    );
    let count = update_marquee(&mut state, &project, &view_state, Vec2::new(150.0, 140.0));
    assert_eq!(count, 2);
    assert!(state.selection.contains(midi_ref));
    assert!(state.selection.contains(audio_a));
    assert!(!state.selection.contains(audio_b));
    let finished = finish_marquee(&mut state);
    assert_eq!(finished.len(), 2);

    let x_b = view_state.tick_to_x(PPQ * 6);
    begin_marquee(
        &mut state,
        Vec2::new(x_b + 5.0, 100.0),
        MarqueeSelectionMode::AdditiveShift,
    );
    let count_add = update_marquee(
        &mut state,
        &project,
        &view_state,
        Vec2::new(x_b + 80.0, 145.0),
    );
    assert_eq!(count_add, 3);
    assert!(state.selection.contains(audio_b));
    finish_marquee(&mut state);

    begin_marquee(
        &mut state,
        Vec2::new(10.0, 40.0),
        MarqueeSelectionMode::ToggleShift,
    );
    let count_toggle = update_marquee(&mut state, &project, &view_state, Vec2::new(120.0, 80.0));
    assert_eq!(count_toggle, 2);
    assert!(!state.selection.contains(midi_ref));
    assert!(state.selection.contains(audio_a));
    assert!(state.selection.contains(audio_b));
    finish_marquee(&mut state);

    let batch_move = build_batch_move_commit(&state, 480, 0).unwrap();
    assert_eq!(
        batch_move,
        ClipBatchCommit::BatchMoveClips {
            clips: vec![audio_a, audio_b],
            delta_ticks: 480,
            track_delta: 0,
        }
    );
    let batch_del = build_batch_delete_commit(&state).unwrap();
    assert_eq!(
        batch_del,
        ClipBatchCommit::BatchDeleteClips {
            clips: vec![audio_a, audio_b],
        }
    );
}

#[test]
fn handle_hit_priority_fade_clamp_gain_step_and_loop_extend() {
    let (project, _midi_ref, audio_a, _audio_b) = make_test_project();
    let view_state = TimelineViewState {
        pixels_per_tick: 0.1,
        track_height_px: 64.0,
        ..TimelineViewState::default()
    };
    let mut state = TimelineClipOpsState::default();
    let track2 = project.tracks.get(&TrackId::new(2)).unwrap();
    let clip_a = track2.audio_clips.get(&AudioClipId::new(21)).unwrap();
    let clip_rect = crate::views::timeline_clip_ops::clip_screen_rect(
        1,
        clip_a.start.get(),
        clip_a.duration.get(),
        &view_state,
    );
    let geom = compute_audio_handle_geometry(clip_a, clip_rect, &view_state, None);

    let fade_in_hit = hit_test_clip_handles(&project, &view_state, geom.fade_in_center.unwrap());
    assert_eq!(fade_in_hit.map(|h| h.kind), Some(ClipHandleKind::FadeIn));

    let fade_out_hit = hit_test_clip_handles(&project, &view_state, geom.fade_out_center.unwrap());
    assert_eq!(fade_out_hit.map(|h| h.kind), Some(ClipHandleKind::FadeOut));

    let gain_pt = Vec2::new(
        (geom.gain_line_x0 + geom.gain_line_x1) * 0.5,
        geom.gain_line_y.unwrap(),
    );
    let gain_hit = hit_test_clip_handles(&project, &view_state, gain_pt);
    assert_eq!(gain_hit.map(|h| h.kind), Some(ClipHandleKind::GainLine));

    let loop_pt = Vec2::new(
        geom.loop_handle_rect.origin.x + geom.loop_handle_rect.size.x * 0.5,
        geom.loop_handle_rect.origin.y + geom.loop_handle_rect.size.y * 0.5,
    );
    let loop_hit = hit_test_clip_handles(&project, &view_state, loop_pt);
    assert_eq!(loop_hit.map(|h| h.kind), Some(ClipHandleKind::LoopExtend));

    let (clamped_in, was_clamped) = clamp_fade_in(PPQ * 5, PPQ, PPQ * 4);
    assert_eq!(clamped_in, PPQ * 3);
    assert!(was_clamped);
    let (clamped_out, was_out_clamped) = clamp_fade_out(PPQ * 3, PPQ * 2, PPQ * 4);
    assert_eq!(clamped_out, PPQ * 2);
    assert!(was_out_clamped);

    assert!((quantize_gain_db(2.44) - 2.4).abs() < 1e-6);
    assert_eq!(quantize_gain_db(-99.0), MIN_CLIP_GAIN_DB);
    assert_eq!(quantize_gain_db(48.0), MAX_CLIP_GAIN_DB);

    let start_gain =
        route_primary_pointer_down(&mut state, &project, &view_state, gain_pt, false, false);
    assert!(matches!(
        start_gain,
        TimelineClipOpsPointerOutcome::StartedHandleDrag(_)
    ));
    let _ = route_pointer_move(
        &mut state,
        &project,
        &view_state,
        Vec2::new(gain_pt.x, gain_pt.y - 15.0),
    );
    let committed = route_primary_pointer_up(&mut state);
    assert_eq!(
        committed,
        TimelineClipOpsPointerOutcome::Committed(ClipBatchCommit::SetAudioClipGainDb {
            clips: vec![audio_a],
            gain_db: 3.0,
        })
    );

    let reset = route_double_click(&mut state, &project, &view_state, gain_pt);
    assert_eq!(
        reset,
        TimelineClipOpsPointerOutcome::Committed(ClipBatchCommit::SetAudioClipGainDb {
            clips: vec![audio_a],
            gain_db: 0.0,
        })
    );

    let start_loop =
        route_primary_pointer_down(&mut state, &project, &view_state, loop_pt, false, false);
    assert!(matches!(
        start_loop,
        TimelineClipOpsPointerOutcome::StartedHandleDrag(_)
    ));
    let target_x = view_state.tick_to_x(PPQ * 12);
    let _ = route_pointer_move(
        &mut state,
        &project,
        &view_state,
        Vec2::new(target_x, loop_pt.y),
    );
    let overlay_cmds = build_timeline_clip_ops_overlay_commands(
        &project,
        &view_state,
        &state,
        1280.0,
        720.0,
        true,
    );
    assert!(!overlay_cmds.is_empty());
    let loop_commit = route_primary_pointer_up(&mut state);
    assert_eq!(
        loop_commit,
        TimelineClipOpsPointerOutcome::Committed(ClipBatchCommit::SetClipLoopDuration {
            clip: audio_a,
            source_duration_ticks: PPQ * 4,
            total_duration_ticks: PPQ * 12,
            repeats: 3,
        })
    );
}

#[test]
fn context_menu_viewport_clamping_and_keyboard_navigation() {
    let (project, midi_ref, audio_a, _audio_b) = make_test_project();
    let view_state = TimelineViewState {
        pixels_per_tick: 0.1,
        track_height_px: 64.0,
        ..TimelineViewState::default()
    };
    let mut state = TimelineClipOpsState::default();

    let popup = compute_context_menu_rect(Vec2::new(1260.0, 780.0), 1280.0, 800.0, 10, 3);
    assert!(popup.origin.x >= CONTEXT_MENU_VIEWPORT_MARGIN_PX);
    assert!(popup.origin.y >= CONTEXT_MENU_VIEWPORT_MARGIN_PX);
    assert!(popup.origin.x + popup.size.x <= 1280.0 - CONTEXT_MENU_VIEWPORT_MARGIN_PX + 0.01);
    assert!(popup.origin.y + popup.size.y <= 800.0 - CONTEXT_MENU_VIEWPORT_MARGIN_PX + 0.01);

    let opened = open_context_menu(
        &mut state,
        &project,
        midi_ref,
        Vec2::new(40.0, 50.0),
        0,
        1280.0,
        800.0,
    );
    assert!(opened);
    assert_eq!(
        state.context_menu.focused_action(),
        Some(ContextMenuActionId::DuplicateClips)
    );

    let moved = handle_context_menu_key(&mut state, &project, ContextMenuNavKey::Down, 0);
    assert!(matches!(moved, ContextMenuKeyOutcome::MovedFocus(_)));
    assert_eq!(
        state.context_menu.focused_action(),
        Some(ContextMenuActionId::ToggleMuteClips)
    );

    let skipped_audio = handle_context_menu_key(&mut state, &project, ContextMenuNavKey::Down, 0);
    assert!(matches!(
        skipped_audio,
        ContextMenuKeyOutcome::MovedFocus(_)
    ));
    assert_eq!(
        state.context_menu.focused_action(),
        Some(ContextMenuActionId::TriggerRecolor)
    );

    let closed = handle_context_menu_key(&mut state, &project, ContextMenuNavKey::Escape, 0);
    assert_eq!(closed, ContextMenuKeyOutcome::Closed);
    assert!(!state.context_menu.open);

    let clip_rect = crate::views::timeline_clip_ops::clip_screen_rect(1, 0, PPQ * 4, &view_state);
    let right_click = route_secondary_click(
        &mut state,
        &project,
        &view_state,
        Vec2::new(clip_rect.origin.x + 20.0, clip_rect.origin.y + 20.0),
        PPQ * 2,
        1280.0,
        800.0,
    );
    assert_eq!(
        right_click,
        TimelineClipOpsPointerOutcome::OpenedContextMenu
    );
    assert_eq!(
        state.context_menu.focused_action(),
        Some(ContextMenuActionId::SplitAtPlayhead)
    );
    let activated =
        handle_context_menu_key(&mut state, &project, ContextMenuNavKey::Enter, PPQ * 2);
    assert_eq!(
        activated,
        ContextMenuKeyOutcome::Activated(ClipBatchCommit::SplitAtPlayhead {
            clips: vec![audio_a],
            playhead_tick: PPQ * 2,
        })
    );
    assert!(!state.context_menu.open);
}

#[test]
fn ui_copy_catalog_is_pure_chinese_without_internal_jargon() {
    let forbidden = [
        "ADR",
        "Issue",
        "PR",
        "unbound-ui",
        "Vulkan",
        "FFI",
        "MCP",
        "PatchGraph",
        "ViewBuilder",
    ];
    for &entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)),
            "copy entry must contain Chinese characters: {entry}"
        );
        for term in forbidden {
            assert!(
                !entry.contains(term),
                "copy entry leaked forbidden term {term}: {entry}"
            );
        }
    }
}
