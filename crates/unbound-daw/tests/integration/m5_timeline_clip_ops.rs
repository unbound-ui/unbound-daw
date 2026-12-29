use std::collections::BTreeMap;

use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, EventOutcome, ViewBuilder,
};
use unbound_daw::views::timeline_clip_ops::{
    CONTEXT_MENU_VIEWPORT_MARGIN_PX, ClipBatchCommit, ClipHandleKind, ClipRef, ContextMenuActionId,
    ContextMenuKeyOutcome, ContextMenuNavKey, MAX_CLIP_GAIN_DB, MIN_CLIP_GAIN_DB,
    MarqueeSelectionMode, TimelineClipOpsPointerOutcome, TimelineClipOpsState, UI_COPY_CATALOG,
    begin_marquee, build_batch_delete_commit, build_batch_move_commit,
    build_timeline_clip_ops_overlay_commands, build_timeline_clip_ops_overlay_view, clamp_fade_in,
    clamp_fade_out, clip_screen_rect, compute_audio_handle_geometry, compute_context_menu_rect,
    finish_marquee, handle_context_menu_key, open_context_menu, quantize_gain_db,
    route_double_click, route_pointer_move, route_primary_pointer_down, route_primary_pointer_up,
    route_secondary_click, update_marquee,
};
use unbound_daw::views::viewmodel::TimelineViewState;
use unbound_daw_core::audio_clip::{AudioAssetRef, AudioClip, AudioFadeCurve};
use unbound_daw_core::id::{AudioAssetId, AudioClipId, ClipId, PatchNodeId, TrackId};
use unbound_daw_core::model::{GainDb, MidiClip, Pan, Project, Track};
use unbound_daw_core::patch::{NodeKindId, NonEmptyString, PatchGraph, PatchNode};
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, PPQ, Tick, TickDuration, TimeSignature, Timebase,
};
use unbound_daw_dsp::NODE_KIND_OUTPUT;
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

fn make_output_patch(node_id: u64) -> PatchGraph {
    PatchGraph::new(PatchNode {
        id: PatchNodeId::new(node_id),
        kind: NodeKindId::new(NODE_KIND_OUTPUT).expect("output kind"),
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    })
}

fn make_demo_clip_ops_project() -> (Project, ClipRef, ClipRef, ClipRef) {
    let mut project = Project::new(
        NonEmptyString::new("编曲测试工程").expect("project name"),
        Timebase::new(
            BpmMilli::new(120_000).expect("bpm"),
            TimeSignature::new(4, BeatUnit::Quarter).expect("time signature"),
        ),
    );
    let asset_id = AudioAssetId::new(500);
    project.audio_assets.insert(
        asset_id,
        AudioAssetRef {
            id: asset_id,
            name: NonEmptyString::new("鼓组循环.wav").expect("asset name"),
            relative_path: "audio/drums.wav".to_string(),
            sample_rate_hz: 48_000,
            channels: 2,
            frame_count: 96_000,
            content_fnv1a_64: 0xBEEF,
            extra_fields: BTreeMap::new(),
        },
    );

    let t1_id = TrackId::new(10);
    let midi_id = ClipId::new(101);
    let mut t1 = Track {
        id: t1_id,
        name: NonEmptyString::new("键盘主轨").expect("track name"),
        mute: false,
        solo: false,
        gain_db: GainDb::new(0.0).expect("gain"),
        pan: Pan::new(0.0).expect("pan"),
        color_index: 0,
        output_target: Default::default(),
        sends: BTreeMap::new(),
        record_arm: Default::default(),
        patch: make_output_patch(2001),
        clips: BTreeMap::new(),
        audio_clips: BTreeMap::new(),
        freeze_state: Default::default(),
        extra_fields: BTreeMap::new(),
    };
    t1.clips.insert(
        midi_id,
        MidiClip {
            id: midi_id,
            name: NonEmptyString::new("主歌和弦").expect("clip name"),
            start: Tick::new(0),
            duration: TickDuration::new(PPQ * 4).expect("duration"),
            notes: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        },
    );

    let t2_id = TrackId::new(20);
    let audio_a_id = AudioClipId::new(201);
    let audio_b_id = AudioClipId::new(202);
    let mut t2 = Track {
        id: t2_id,
        name: NonEmptyString::new("人声主唱").expect("track name"),
        mute: false,
        solo: false,
        gain_db: GainDb::new(0.0).expect("gain"),
        pan: Pan::new(0.0).expect("pan"),
        color_index: 2,
        output_target: Default::default(),
        sends: BTreeMap::new(),
        record_arm: Default::default(),
        patch: make_output_patch(2002),
        clips: BTreeMap::new(),
        audio_clips: BTreeMap::new(),
        freeze_state: Default::default(),
        extra_fields: BTreeMap::new(),
    };
    t2.audio_clips.insert(
        audio_a_id,
        AudioClip {
            id: audio_a_id,
            asset_id,
            name: NonEmptyString::new("副歌主唱").expect("clip name"),
            start: Tick::new(0),
            duration: TickDuration::new(PPQ * 4).expect("duration"),
            source_offset_frames: 0,
            gain_db: GainDb::new(0.0).expect("gain"),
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
        audio_b_id,
        AudioClip {
            id: audio_b_id,
            asset_id,
            name: NonEmptyString::new("尾声和声").expect("clip name"),
            start: Tick::new(PPQ * 6),
            duration: TickDuration::new(PPQ * 4).expect("duration"),
            source_offset_frames: 0,
            gain_db: GainDb::new(-2.5).expect("gain"),
            fade_in_ticks: PPQ / 2,
            fade_out_ticks: PPQ / 2,
            fade_curve: AudioFadeCurve::Linear,
            muted: false,
            stretch_mode: Default::default(),
            stretch_ratio_milli: Default::default(),
            source_bpm_milli: None,
            extra_fields: BTreeMap::new(),
        },
    );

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
            audio_clip_id: audio_a_id,
        },
        ClipRef::Audio {
            track_id: t2_id,
            audio_clip_id: audio_b_id,
        },
    )
}

struct ClipContextMenuHarnessApp {
    initial_ops: TimelineClipOpsState,
}

impl Application for ClipContextMenuHarnessApp {
    type State = TimelineClipOpsState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.initial_ops.clone()
    }

    fn reduce(
        &mut self,
        _state: &mut Self::State,
        _event: AppEvent,
        _ctx: &mut AppContext,
    ) -> EventOutcome {
        EventOutcome::default()
    }

    fn view(&mut self, state: &Self::State, view: &mut ViewBuilder<'_>) {
        build_timeline_clip_ops_overlay_view(state, view);
    }
}

#[test]
fn m5_marquee_cross_track_and_batch_commit_workflow() {
    let (project, midi_ref, audio_a, audio_b) = make_demo_clip_ops_project();
    let view_state = TimelineViewState::default();
    let mut ops = TimelineClipOpsState::default();

    begin_marquee(&mut ops, Vec2::new(2.0, 2.0), MarqueeSelectionMode::Replace);
    let count = update_marquee(&mut ops, &project, &view_state, Vec2::new(250.0, 120.0));
    assert_eq!(count, 2);
    assert!(ops.selection.contains(midi_ref));
    assert!(ops.selection.contains(audio_a));
    assert!(!ops.selection.contains(audio_b));

    let dark_cmds =
        build_timeline_clip_ops_overlay_commands(&project, &view_state, &ops, 1280.0, 480.0, true);
    let light_cmds =
        build_timeline_clip_ops_overlay_commands(&project, &view_state, &ops, 1280.0, 480.0, false);
    assert!(!dark_cmds.is_empty());
    assert!(!light_cmds.is_empty());

    assert_eq!(finish_marquee(&mut ops).len(), 2);
    assert!(ops.marquee.is_none());

    begin_marquee(
        &mut ops,
        Vec2::new(350.0, 72.0),
        MarqueeSelectionMode::AdditiveShift,
    );
    let count_all = update_marquee(&mut ops, &project, &view_state, Vec2::new(620.0, 130.0));
    assert_eq!(count_all, 3);
    let _ = finish_marquee(&mut ops);

    let expected_clips: Vec<ClipRef> = ops.selection.iter().collect();
    let move_commit = build_batch_move_commit(&ops, PPQ as i64, 1).expect("move commit");
    assert_eq!(
        move_commit,
        ClipBatchCommit::BatchMoveClips {
            clips: expected_clips.clone(),
            delta_ticks: PPQ as i64,
            track_delta: 1,
        }
    );

    let delete_commit = build_batch_delete_commit(&ops).expect("delete commit");
    assert_eq!(
        delete_commit,
        ClipBatchCommit::BatchDeleteClips {
            clips: expected_clips,
        }
    );
}

#[test]
fn m5_handles_fade_gain_loop_end_to_end() {
    let (project, _midi_ref, audio_a, _audio_b) = make_demo_clip_ops_project();
    let view_state = TimelineViewState::default();
    let mut ops = TimelineClipOpsState::default();

    let (track_id, audio_clip_id) = match audio_a {
        ClipRef::Audio {
            track_id,
            audio_clip_id,
        } => (track_id, audio_clip_id),
        ClipRef::Midi { .. } => unreachable!(),
    };
    let clip = &project.tracks[&track_id].audio_clips[&audio_clip_id];
    let rect = clip_screen_rect(1, clip.start.get(), clip.duration.get(), &view_state);
    let geom = compute_audio_handle_geometry(clip, rect, &view_state, None);

    assert_eq!(clamp_fade_in(PPQ * 5, PPQ, PPQ * 4), (PPQ * 3, true));
    assert_eq!(clamp_fade_out(PPQ * 5, PPQ, PPQ * 4), (PPQ * 3, true));
    assert!((quantize_gain_db(2.36) - 2.4).abs() < 1e-4);
    assert!((quantize_gain_db(40.0) - MAX_CLIP_GAIN_DB).abs() < 1e-4);
    assert!((quantize_gain_db(-40.0) - MIN_CLIP_GAIN_DB).abs() < 1e-4);

    let fade_in_center = geom.fade_in_center.expect("fade in center");
    let down_fade = route_primary_pointer_down(
        &mut ops,
        &project,
        &view_state,
        fade_in_center,
        false,
        false,
    );
    assert!(matches!(
        down_fade,
        TimelineClipOpsPointerOutcome::StartedHandleDrag(hit)
            if hit.kind == ClipHandleKind::FadeIn
    ));
    let _ = route_pointer_move(
        &mut ops,
        &project,
        &view_state,
        Vec2::new(fade_in_center.x + 48.0, fade_in_center.y),
    );
    let overlay_during_fade =
        build_timeline_clip_ops_overlay_commands(&project, &view_state, &ops, 1280.0, 480.0, true);
    assert!(!overlay_during_fade.is_empty());
    let up_fade = route_primary_pointer_up(&mut ops);
    assert!(matches!(
        up_fade,
        TimelineClipOpsPointerOutcome::Committed(ClipBatchCommit::SetAudioClipFades { .. })
    ));

    let gain_y = geom.gain_line_y.expect("gain line y");
    let reset = route_double_click(
        &mut ops,
        &project,
        &view_state,
        Vec2::new((geom.gain_line_x0 + geom.gain_line_x1) * 0.5, gain_y),
    );
    assert!(matches!(
        reset,
        TimelineClipOpsPointerOutcome::Committed(ClipBatchCommit::SetAudioClipGainDb { gain_db, .. })
            if gain_db.abs() < 1e-4
    ));

    let loop_center = Vec2::new(
        geom.loop_handle_rect.origin.x + geom.loop_handle_rect.size.x * 0.5,
        geom.loop_handle_rect.origin.y + geom.loop_handle_rect.size.y * 0.5,
    );
    let down_loop =
        route_primary_pointer_down(&mut ops, &project, &view_state, loop_center, false, false);
    assert!(matches!(
        down_loop,
        TimelineClipOpsPointerOutcome::StartedHandleDrag(hit)
            if hit.kind == ClipHandleKind::LoopExtend
    ));
    let _ = route_pointer_move(
        &mut ops,
        &project,
        &view_state,
        Vec2::new(loop_center.x + 260.0, loop_center.y),
    );
    let up_loop = route_primary_pointer_up(&mut ops);
    assert!(matches!(
        up_loop,
        TimelineClipOpsPointerOutcome::Committed(ClipBatchCommit::SetClipLoopDuration {
            repeats,
            ..
        }) if repeats >= 2
    ));
}

#[test]
fn m5_context_menu_builds_in_unbound_ui_and_clamps_in_viewport() {
    let (project, _midi_ref, audio_a, _audio_b) = make_demo_clip_ops_project();
    let view_state = TimelineViewState::default();
    let mut ops = TimelineClipOpsState::default();

    let opened = route_secondary_click(
        &mut ops,
        &project,
        &view_state,
        Vec2::new(40.0, 96.0),
        PPQ * 2,
        1280.0,
        800.0,
    );
    assert_eq!(opened, TimelineClipOpsPointerOutcome::OpenedContextMenu);
    assert!(ops.context_menu.open);

    let clamped_rect = compute_context_menu_rect(
        Vec2::new(1275.0, 795.0),
        1280.0,
        800.0,
        ops.context_menu.items.len(),
        2,
    );
    assert!(
        clamped_rect.origin.x + clamped_rect.size.x
            <= 1280.0 - CONTEXT_MENU_VIEWPORT_MARGIN_PX + 0.01
    );
    assert!(
        clamped_rect.origin.y + clamped_rect.size.y
            <= 800.0 - CONTEXT_MENU_VIEWPORT_MARGIN_PX + 0.01
    );

    assert!(open_context_menu(
        &mut ops,
        &project,
        audio_a,
        Vec2::new(1240.0, 760.0),
        PPQ * 2,
        1280.0,
        800.0,
    ));

    let mut runtime = AppRuntime::new(
        ClipContextMenuHarnessApp {
            initial_ops: ops.clone(),
        },
        Vec2::new(1280.0, 800.0),
    );
    runtime.set_theme(ThemeKind::Dark);
    assert!(runtime.frame(1.0 / 60.0).primitives > 0);
    runtime.set_theme(ThemeKind::Light);
    runtime.invalidate();
    assert!(runtime.frame(1.0 / 60.0).primitives > 0);

    let confirm = handle_context_menu_key(&mut ops, &project, ContextMenuNavKey::Enter, PPQ * 2);
    assert!(matches!(
        confirm,
        ContextMenuKeyOutcome::Activated(ClipBatchCommit::SplitAtPlayhead { .. })
    ));
    assert!(!ops.context_menu.open);

    let _ = open_context_menu(
        &mut ops,
        &project,
        audio_a,
        Vec2::new(100.0, 100.0),
        PPQ * 2,
        1280.0,
        800.0,
    );
    let _ = handle_context_menu_key(&mut ops, &project, ContextMenuNavKey::End, PPQ * 2);
    let focused_idx = ops.context_menu.focused_index.expect("focused index");
    assert_eq!(
        ops.context_menu.items[focused_idx].id,
        ContextMenuActionId::DeleteClips
    );
    assert_eq!(
        handle_context_menu_key(&mut ops, &project, ContextMenuNavKey::Escape, PPQ * 2),
        ContextMenuKeyOutcome::Closed
    );
    assert!(!ops.context_menu.open);
}

#[test]
fn m5_clip_ops_copy_catalog_has_zero_forbidden_terms() {
    let forbidden = [
        "ADR",
        "Issue",
        "PR",
        "unbound-ui",
        "Vulkan",
        "FFI",
        "MCP",
        "Consolidator",
        "PatchGraph",
        "BpmMilli",
        "SampleFrame",
        "PPQ",
        "EngineSnapshot",
        "ViewBuilder",
    ];
    for text in UI_COPY_CATALOG {
        assert!(!text.trim().is_empty());
        assert!(text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
        for bad in forbidden {
            assert!(!text.contains(bad), "forbidden term {bad} in {text}");
        }
    }
}
