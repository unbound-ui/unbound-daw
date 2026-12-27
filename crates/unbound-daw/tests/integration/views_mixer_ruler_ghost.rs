use std::collections::BTreeMap;

use serde_json::json;
use unbound_daw::bridge::SynthParamKey;
use unbound_daw::views::layout::{
    BOTTOM_DRAWER_RESIZE_HANDLE_PX, DEFAULT_RIGHT_METER_WIDTH_PX, DEFAULT_TOAST_MAX_CHARS,
    MAX_BOTTOM_DRAWER_HEIGHT_PX, MIN_BOTTOM_DRAWER_HEIGHT_PX, WorkspaceLayoutState,
    elide_middle_preserving_extension,
};
use unbound_daw::views::mixer::{
    MAX_MIXER_FX_SLOTS, MIXER_FADER_MAX_DB, MIXER_FADER_MIN_DB,
    build_mixer_strip_with_fader_draw_commands, collect_track_fx_slots, fader_db_to_norm,
    fader_norm_to_db, format_gain_diff_badge, fx_node_short_label, step_fader_db, step_pan,
    step_send_db,
};
use unbound_daw::views::piano_roll::build_piano_roll_draw_commands_with_diff;
use unbound_daw::views::timeline::{
    TIMELINE_RULER_HEIGHT_PX, build_timeline_draw_commands_with_diff, hit_test_loop_brace,
};
use unbound_daw::views::transport::format_bpm_diff_badge;
use unbound_daw::views::viewmodel::{
    LoopBraceDragMode, MAX_FRAME_PRIMITIVES_BUDGET, PianoRollViewState, QuantizeGrid,
    TimelineViewState, WorkspaceAction, compile_workspace_action, compute_bar_ruler_step,
    track_accent_bar_token, track_color_token,
};
use unbound_daw::views::whitebox::{
    WHITEBOX_DRAWER_PADDING_BOTTOM_PX, build_param_diff_ghost_commands, find_synth_param_diff,
    format_param_diff_badge,
};
use unbound_daw_core::bus::{Actor, Command, HistoryConfig, Transaction, TransactionBus};
use unbound_daw_core::diff::{
    DiffOverlaySnapshot, DiffSummary, GhostChangeKind, GhostClipOverlay, GhostNoteOverlay,
    GhostParamOverlay, build_diff_overlay_snapshot,
};
use unbound_daw_core::id::{BusId, ClipId, NoteId, PatchNodeId, ProjectRevision, SendId};
use unbound_daw_core::model::{
    BusKind, BusSend, BusTarget, GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, Pan, SendTap,
};
use unbound_daw_core::patch::{NodeKindId, NonEmptyString, PatchGraph, PatchNode};
use unbound_daw_core::preview::PreviewSlot;
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, PPQ, Tick, TickDuration, TickRange, TimeSignature, Timebase,
};
use unbound_daw_dsp::{
    DspNodeRegistry, NODE_KIND_FX_COMPRESSOR, NODE_KIND_FX_PARAMETRIC_EQ, NODE_KIND_FX_REVERB,
    NODE_KIND_FX_SOFT_LIMITER, NODE_KIND_FX_STEREO_DELAY, NODE_KIND_OUTPUT, build_demo_project,
};
use unbound_ui::theme::Token;

fn new_demo_bus() -> TransactionBus {
    let project = (*build_demo_project().expect("demo project")).clone();
    let registry = DspNodeRegistry::new();
    TransactionBus::new(project, HistoryConfig::new(64).expect("history"), &registry)
        .expect("init bus")
}

#[test]
fn judge_fixes_meter_width_toast_elide_colors_and_piano_centering() {
    const { assert!(DEFAULT_RIGHT_METER_WIDTH_PX >= 196.0) };
    const { assert!(WHITEBOX_DRAWER_PADDING_BOTTOM_PX >= 14.0) };
    const { assert!(TIMELINE_RULER_HEIGHT_PX >= 32.0) };
    assert!((BOTTOM_DRAWER_RESIZE_HANDLE_PX - 6.0).abs() < f32::EPSILON);

    let default_export = "导出完成：unbound-daw-mixdown.wav";
    assert_eq!(
        elide_middle_preserving_extension(default_export, DEFAULT_TOAST_MAX_CHARS),
        default_export
    );

    let ultra_long = "导出完成：very-long-project-session-master-final-render-v24-stereo.wav";
    let elided = elide_middle_preserving_extension(ultra_long, 32);
    assert!(elided.ends_with(".wav"));
    assert!(elided.contains("..."));
    assert!(elided.chars().count() <= 32);

    assert_eq!(track_color_token(0), Token::PRIMARY);
    assert_eq!(track_color_token(1), Token::SUCCESS);
    assert_ne!(track_color_token(0), track_color_token(1));
    assert_ne!(track_accent_bar_token(0), track_accent_bar_token(1));

    let mut notes = BTreeMap::new();
    for (idx, pitch) in [36_u8, 38, 42, 46].into_iter().enumerate() {
        let note_id = NoteId::new(idx as u64 + 1);
        notes.insert(
            note_id,
            MidiNote {
                id: note_id,
                start_offset: Tick::new(idx as u64 * PPQ),
                duration: TickDuration::new(PPQ / 2).expect("dur"),
                pitch: MidiPitch::new(pitch).expect("pitch"),
                velocity: MidiVelocity::new(100).expect("vel"),
                extra_fields: BTreeMap::new(),
            },
        );
    }
    let clip = MidiClip {
        id: ClipId::new(1),
        name: NonEmptyString::new("Drum Groove").expect("name"),
        start: Tick::new(0),
        duration: TickDuration::new(4 * PPQ).expect("dur"),
        notes,
        extra_fields: BTreeMap::new(),
    };
    let mut pr = PianoRollViewState::default();
    assert_eq!(pr.scroll_top_pitch, 84);
    pr.center_on_clip_notes(&clip, 220.0);
    assert!((24..=127).contains(&pr.scroll_top_pitch));
    let (low, high) = pr.visible_pitch_range(140.0);
    assert!(low <= 41 && high >= 41);
}

#[test]
fn mixer_log_fader_pan_send_fx_slots_and_bypass_compile() {
    for db in [-60.0, -36.0, -24.0, -12.0, -6.0, 0.0, 3.0, 6.0] {
        let norm = fader_db_to_norm(db);
        assert!((0.0..=1.0).contains(&norm));
        let back = fader_norm_to_db(norm);
        assert!((back - db).abs() < 0.05);
    }

    assert!((step_fader_db(0.0, 1.0, false) - 1.0).abs() < 1e-6);
    assert!((step_fader_db(0.0, 1.0, true) - 0.1).abs() < 1e-6);
    assert_eq!(step_fader_db(5.0, 10.0, false), MIXER_FADER_MAX_DB);
    assert_eq!(step_fader_db(-58.0, -10.0, false), MIXER_FADER_MIN_DB);

    assert!((step_pan(0.0, 2.0, false) - 0.2).abs() < 1e-6);
    assert!((step_pan(0.0, 2.0, true) - 0.04).abs() < 1e-6);
    assert_eq!(step_pan(0.9, 5.0, false), 1.0);
    assert_eq!(step_pan(-0.9, -5.0, false), -1.0);
    assert_eq!(step_send_db(-6.0, 2.0, false), -4.0);

    assert_eq!(fx_node_short_label(NODE_KIND_FX_PARAMETRIC_EQ), "均衡");
    assert_eq!(fx_node_short_label(NODE_KIND_FX_COMPRESSOR), "压缩");
    assert_eq!(fx_node_short_label(NODE_KIND_FX_STEREO_DELAY), "延迟");
    assert_eq!(fx_node_short_label(NODE_KIND_FX_REVERB), "混响");
    assert_eq!(fx_node_short_label(NODE_KIND_FX_SOFT_LIMITER), "限幅");

    let mut bus = new_demo_bus();
    let snap = bus.snapshot();
    let track_id = *snap.tracks.keys().next().expect("track");
    let track = &snap.tracks[&track_id];
    let fx_slots = collect_track_fx_slots(track);
    assert!(fx_slots.len() <= MAX_MIXER_FX_SLOTS);

    if let Some(first_fx) = fx_slots.first() {
        let tx = compile_workspace_action(
            &snap,
            &WorkspaceAction::ToggleFxNodeBypass {
                track_id,
                node_id: first_fx.node_id,
            },
            Actor::Human,
        )
        .expect("compile bypass")
        .expect("tx");
        let registry = DspNodeRegistry::new();
        let _ = bus.dispatch(tx, &registry).expect("dispatch bypass");
        assert_eq!(
            bus.snapshot().tracks[&track_id].patch.nodes[&first_fx.node_id].bypass,
            !first_fx.bypass
        );
    }

    let snap2 = bus.snapshot();
    let mut alloc = snap2.id_allocator.clone();
    let bus_id = BusId::new(alloc.allocate_bus().expect("bus id").get());
    let out_id = alloc.allocate_patch_node().expect("node id");
    let out_kind = NodeKindId::new(NODE_KIND_OUTPUT).expect("out kind");
    let fx_chain = PatchGraph::new(PatchNode {
        id: out_id,
        kind: out_kind,
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    });
    let send_id = SendId::new(alloc.allocate_send().expect("send id").get());
    let setup_tx = Transaction {
        id: alloc.allocate_transaction().expect("tx id"),
        actor: Actor::Human,
        label: NonEmptyString::new("添加总线与发送").expect("label"),
        commands: vec![
            Command::AddBus {
                bus_id,
                name: NonEmptyString::new("混响总线").expect("bus name"),
                kind: BusKind::Return,
                gain_db: GainDb::new(0.0).expect("gain"),
                pan: Pan::new(0.0).expect("pan"),
                output_target: BusTarget::Master,
                fx_chain,
            },
            Command::UpsertTrackSend {
                track_id,
                send: BusSend {
                    id: send_id,
                    target_bus: bus_id,
                    gain_db: GainDb::new(-12.0).expect("send gain"),
                    tap: SendTap::PostFader,
                    enabled: true,
                    extra_fields: BTreeMap::new(),
                },
            },
        ],
    };
    let registry = DspNodeRegistry::new();
    let _ = bus.dispatch(setup_tx, &registry).expect("setup send");

    let tx_gain = compile_workspace_action(
        &bus.snapshot(),
        &WorkspaceAction::SetTrackSendGainDb {
            track_id,
            send_id,
            gain_db: -6.0,
        },
        Actor::Human,
    )
    .expect("compile send gain")
    .expect("tx");
    let _ = bus
        .dispatch(tx_gain, &registry)
        .expect("dispatch send gain");
    assert_eq!(
        bus.snapshot().tracks[&track_id].sends[&send_id]
            .gain_db
            .get(),
        -6.0
    );

    let tx_toggle = compile_workspace_action(
        &bus.snapshot(),
        &WorkspaceAction::ToggleTrackSendEnabled { track_id, send_id },
        Actor::Human,
    )
    .expect("compile send toggle")
    .expect("tx");
    let _ = bus
        .dispatch(tx_toggle, &registry)
        .expect("dispatch send toggle");
    assert!(!bus.snapshot().tracks[&track_id].sends[&send_id].enabled);
}

#[test]
fn drawer_resize_bar_ruler_thinning_and_loop_brace_drag() {
    let mut layout = WorkspaceLayoutState::default();
    assert!(layout.resize_bottom_drawer_for_viewport(320.0, 900.0));
    assert!((layout.bottom_drawer_height_px - 320.0).abs() < 0.1);
    assert!(!layout.resize_bottom_drawer_for_viewport(320.2, 900.0));
    assert!(layout.resize_bottom_drawer_for_viewport(999.0, 800.0));
    assert!(layout.bottom_drawer_height_px <= MAX_BOTTOM_DRAWER_HEIGHT_PX);
    assert!(layout.resize_bottom_drawer_for_viewport(10.0, 800.0));
    assert_eq!(layout.bottom_drawer_height_px, MIN_BOTTOM_DRAWER_HEIGHT_PX);

    assert_eq!(compute_bar_ruler_step(80.0), 1);
    assert_eq!(compute_bar_ruler_step(30.0), 2);
    assert_eq!(compute_bar_ruler_step(16.0), 4);
    assert_eq!(compute_bar_ruler_step(8.0), 8);
    assert_eq!(compute_bar_ruler_step(2.0), 16);

    let bus = new_demo_bus();
    let mut project = (*bus.snapshot()).clone();
    let mut tl = TimelineViewState {
        quantize_grid: QuantizeGrid::Quarter,
        ..TimelineViewState::default()
    };
    let loop_range = project.loop_region.unwrap_or_else(|| {
        let range = TickRange::new(Tick::new(0), Tick::new(4 * 4 * PPQ)).expect("loop range");
        project.loop_region = Some(range);
        range
    });
    let x0 = tl.tick_to_x(loop_range.start().get());
    let x1 = tl.tick_to_x(loop_range.end().get());
    assert_eq!(
        hit_test_loop_brace(&project, &tl, x0 + 2.0, 6.0),
        Some(LoopBraceDragMode::ResizeLeft)
    );
    assert_eq!(
        hit_test_loop_brace(&project, &tl, x1 - 2.0, 6.0),
        Some(LoopBraceDragMode::ResizeRight)
    );
    assert_eq!(
        hit_test_loop_brace(&project, &tl, (x0 + x1) * 0.5, 6.0),
        Some(LoopBraceDragMode::Move)
    );
    assert_eq!(hit_test_loop_brace(&project, &tl, x0 + 2.0, 28.0), None);

    tl.begin_loop_brace_drag(0, 4 * 4 * PPQ, LoopBraceDragMode::Move);
    tl.update_loop_brace_drag(PPQ as i64 + 120);
    let action = tl.commit_loop_drag(true).expect("loop commit");
    assert_eq!(
        action,
        WorkspaceAction::SetLoopRegion {
            enabled: true,
            start_tick: Some(PPQ),
            end_tick: Some(4 * 4 * PPQ + PPQ),
        }
    );
}

#[test]
fn diff_ghost_overlay_renders_within_budget_and_formats_badges() {
    assert_eq!(format_bpm_diff_badge(120_000, 124_000), "120 → 124 BPM");
    assert_eq!(
        format_param_diff_badge(SynthParamKey::CutoffHz, 1200.0, 2400.0),
        "1.2 kHz → 2.4 kHz"
    );
    assert_eq!(format_gain_diff_badge(0.0, -2.5), "+0.0 → -2.5 dB");

    let bus = new_demo_bus();
    let before = bus.snapshot();
    let mut after = (*before).clone();
    after.timebase = Timebase::new(
        BpmMilli::new(124_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    let track_id = *before.tracks.keys().next().expect("track");
    let clip_id = *before.tracks[&track_id].clips.keys().next().expect("clip");
    after.tracks.get_mut(&track_id).expect("track").gain_db = GainDb::new(-2.5).expect("gain");

    let mut overlay =
        build_diff_overlay_snapshot(&before, &after, None, Some(PreviewSlot::CandidateB));
    overlay.clip_overlays.push(GhostClipOverlay {
        track_id,
        clip_id,
        change: GhostChangeKind::Added,
        before_start: None,
        before_duration: None,
        after_start: Some(Tick::new(PPQ)),
        after_duration: Some(TickDuration::new(2 * PPQ).expect("dur")),
    });
    overlay.note_overlays.push(GhostNoteOverlay {
        track_id,
        clip_id,
        note_id: NoteId::new(999),
        change: GhostChangeKind::Added,
        before: None,
        after: Some(MidiNote {
            id: NoteId::new(999),
            start_offset: Tick::new(0),
            duration: TickDuration::new(PPQ).expect("dur"),
            pitch: MidiPitch::new(42).expect("pitch"),
            velocity: MidiVelocity::new(100).expect("vel"),
            extra_fields: BTreeMap::new(),
        }),
    });
    overlay.param_overlays.push(GhostParamOverlay {
        scope: "track_patch".to_string(),
        entity_id: track_id.get().to_string(),
        node_id: Some(PatchNodeId::new(1)),
        path: "cutoff_hz".to_string(),
        change: GhostChangeKind::Modified,
        before: Some(json!(1200.0)),
        after: Some(json!(2400.0)),
    });

    assert_eq!(
        find_synth_param_diff(&overlay, Some(track_id), SynthParamKey::CutoffHz),
        Some((1200.0, 2400.0))
    );
    let ghost_bar =
        build_param_diff_ghost_commands(SynthParamKey::CutoffHz, 1200.0, 2400.0, 220.0, 10.0);
    assert_eq!(ghost_bar.len(), 4);

    let tl = TimelineViewState::default();
    let tl_off = build_timeline_draw_commands_with_diff(&before, &tl, 0, 840.0, 320.0, None);
    let tl_on =
        build_timeline_draw_commands_with_diff(&before, &tl, 0, 840.0, 320.0, Some(&overlay));
    assert!(tl_on.len() > tl_off.len());
    assert!(tl_on.len() <= MAX_FRAME_PRIMITIVES_BUDGET);

    let clip = &before.tracks[&track_id].clips[&clip_id];
    let mut pr = PianoRollViewState::default();
    pr.center_on_clip_notes(clip, 240.0);
    let pr_off =
        build_piano_roll_draw_commands_with_diff(Some(clip), &pr, 0, 4, 800.0, 240.0, None);
    let pr_on = build_piano_roll_draw_commands_with_diff(
        Some(clip),
        &pr,
        0,
        4,
        800.0,
        240.0,
        Some(&overlay),
    );
    assert!(pr_on.len() > pr_off.len());
    assert!(pr_on.len() <= MAX_FRAME_PRIMITIVES_BUDGET);

    let mix_off = build_mixer_strip_with_fader_draw_commands(
        0.5,
        0.4,
        0.0,
        None,
        Token::PRIMARY,
        104.0,
        92.0,
    );
    let mix_on = build_mixer_strip_with_fader_draw_commands(
        0.5,
        0.4,
        -2.5,
        Some((0.0, -2.5)),
        Token::PRIMARY,
        104.0,
        92.0,
    );
    assert!(mix_on.len() > mix_off.len());

    let empty_overlay = DiffOverlaySnapshot {
        session_id: None,
        before_revision: ProjectRevision::new(0),
        after_revision: ProjectRevision::new(0),
        active_slot: None,
        summary: DiffSummary::default(),
        bpm_change: None,
        clip_overlays: Vec::new(),
        note_overlays: Vec::new(),
        param_overlays: Vec::new(),
    };
    assert_eq!(
        find_synth_param_diff(&empty_overlay, Some(track_id), SynthParamKey::CutoffHz),
        None
    );
}
