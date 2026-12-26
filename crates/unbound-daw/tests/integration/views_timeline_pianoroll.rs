use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::KeyboardA11yHarness;
use unbound_daw::app::DawAppState;
use unbound_daw::bridge::{
    EngineSnapshot, EngineStatus, ExportState, MeterLevels, SynthParamKey, SynthParamsSnapshot,
    TransportState,
};
use unbound_daw::views::layout::{
    BottomDrawerTab, KEY_BOTTOM_DRAWER_TABS, KEY_BOTTOM_DRAWER_TOGGLE, ToastNotice,
    WorkspaceLayoutState,
};
use unbound_daw::views::meters::{
    METER_FALLOFF_DB_PER_SEC, METER_HOLD_DURATION_SECS, METER_SCALE_TICKS_DBFS, MeterHoldState,
    StereoMeterHoldState, WorkspaceTelemetry, build_meter_draw_commands, dbfs_segment_token,
    dbfs_to_meter_norm, format_dbfs, linear_to_dbfs,
};
use unbound_daw::views::piano_roll::{
    build_piano_roll_draw_commands, format_pitch_name, hit_test_piano_key, hit_test_piano_note,
    is_black_key,
};
use unbound_daw::views::timeline::{build_timeline_draw_commands, hit_test_timeline_clip};
use unbound_daw::views::viewmodel::{
    ClipDragMode, FrameInvalidationTracker, MAX_FRAME_PRIMITIVES_BUDGET, MarqueeSelection,
    NoteDragMode, PianoRollViewState, QuantizeGrid, TimelineViewState, ViewModelError,
    WorkspaceAction, check_clip_overlap, compile_workspace_action, track_color_token,
};
use unbound_daw::views::whitebox::{
    default_synth_param, parse_inline_param_value, step_synth_param,
};
use unbound_daw::views::{WorkspaceShellContext, WorkspaceViewState, build_workspace_shell};
use unbound_daw_core::bus::{Actor, HistoryConfig, TransactionBus};
use unbound_daw_core::id::{ClipId, TrackId};
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, PPQ, TimeSignature, Timebase};
use unbound_daw_dsp::DspNodeRegistry;
use unbound_ui::math::Vec2;
use unbound_ui::theme::{ThemeKind, Token};

fn new_test_bus() -> TransactionBus {
    let timebase = Timebase::new(
        BpmMilli::new(120_000).expect("valid bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("valid sig"),
    );
    let project = Project::new(NonEmptyString::new("测试工程").expect("name"), timebase);
    let registry = DspNodeRegistry::new();
    TransactionBus::new(project, HistoryConfig::new(64).expect("history"), &registry)
        .expect("init bus")
}

fn commit_action(bus: &mut TransactionBus, action: &WorkspaceAction) {
    let snap = bus.snapshot();
    let tx = compile_workspace_action(&snap, action, Actor::Human)
        .expect("compile action")
        .expect("expected transaction");
    let registry = DspNodeRegistry::new();
    let _ = bus.dispatch(tx, &registry).expect("dispatch transaction");
}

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
fn piano_roll_marquee_drag_quantize_velocity_ramp_and_undo_redo() {
    let mut bus = new_test_bus();
    commit_action(
        &mut bus,
        &WorkspaceAction::AddTrack {
            name: "钢琴".to_string(),
            color_index: 1,
        },
    );
    let track_id = *bus.snapshot().tracks.keys().next().expect("track");
    commit_action(
        &mut bus,
        &WorkspaceAction::AddMidiClip {
            track_id,
            name: "和弦".to_string(),
            start_tick: 0,
            duration_ticks: 4 * PPQ,
        },
    );
    let clip_id = *bus.snapshot().tracks[&track_id]
        .clips
        .keys()
        .next()
        .expect("clip");

    for (start, pitch, vel) in [(15, 60, 70), (315, 64, 70), (650, 67, 70)] {
        commit_action(
            &mut bus,
            &WorkspaceAction::AddMidiNote {
                track_id,
                clip_id,
                start_offset: start,
                duration: 200,
                pitch,
                velocity: vel,
            },
        );
    }

    let mut pr = PianoRollViewState {
        quantize_grid: QuantizeGrid::EighthTriplet,
        ..PianoRollViewState::default()
    };
    pr.select_in_marquee(
        &bus.snapshot().tracks[&track_id].clips[&clip_id],
        MarqueeSelection {
            start_tick: 0,
            end_tick: 1000,
            min_pitch: 58,
            max_pitch: 70,
        },
    );
    assert_eq!(pr.selected_notes.len(), 3);

    let q_action = pr
        .build_quantize_action(track_id, &bus.snapshot().tracks[&track_id].clips[&clip_id])
        .expect("quantize action");
    commit_action(&mut bus, &q_action);
    for note in bus.snapshot().tracks[&track_id].clips[&clip_id]
        .notes
        .values()
    {
        assert_eq!(note.start_offset.get() % 320, 0);
        assert_eq!(note.duration.get(), 320);
    }

    let ramp_action = pr
        .build_velocity_ramp_action(
            track_id,
            &bus.snapshot().tracks[&track_id].clips[&clip_id],
            0,
            640,
            40,
            120,
        )
        .expect("velocity ramp");
    commit_action(&mut bus, &ramp_action);
    let vels: Vec<u8> = bus.snapshot().tracks[&track_id].clips[&clip_id]
        .notes
        .values()
        .map(|n| n.velocity.get())
        .collect();
    assert_eq!(vels, vec![40, 80, 120]);

    pr.begin_note_drag(NoteDragMode::Move);
    pr.update_note_drag(320, 2);
    let drag_action = pr
        .commit_note_drag(track_id, &bus.snapshot().tracks[&track_id].clips[&clip_id])
        .expect("drag action");
    commit_action(&mut bus, &drag_action);
    let pitches: Vec<u8> = bus.snapshot().tracks[&track_id].clips[&clip_id]
        .notes
        .values()
        .map(|n| n.pitch.get())
        .collect();
    assert_eq!(pitches, vec![62, 66, 69]);

    let _ = bus.undo().expect("undo drag");
    let restored_pitches: Vec<u8> = bus.snapshot().tracks[&track_id].clips[&clip_id]
        .notes
        .values()
        .map(|n| n.pitch.get())
        .collect();
    assert_eq!(restored_pitches, vec![60, 64, 67]);

    assert!(is_black_key(61));
    assert!(!is_black_key(60));
    assert_eq!(format_pitch_name(60), "C4");
    assert_eq!(format_pitch_name(69), "A4");

    let hit_key_out_of_view = hit_test_piano_key(&pr, 12.0, pr.pitch_to_y(60) + 4.0, 240.0);
    assert_eq!(hit_key_out_of_view, None);
    let hit_key = hit_test_piano_key(&pr, 12.0, pr.pitch_to_y(60) + 4.0, 480.0);
    assert_eq!(hit_key, Some(60));

    let snap_for_hit = bus.snapshot();
    let first_note = snap_for_hit.tracks[&track_id].clips[&clip_id]
        .notes
        .values()
        .next()
        .expect("first note");
    let note_hit = hit_test_piano_note(
        &bus.snapshot().tracks[&track_id].clips[&clip_id],
        &pr,
        52.0 + pr.tick_to_x(first_note.start_offset.get()) + 4.0,
        pr.pitch_to_y(first_note.pitch.get()) + 4.0,
    );
    assert_eq!(note_hit, Some((first_note.id, NoteDragMode::Move)));
}

#[test]
fn logarithmic_dbfs_meter_scale_colors_and_peak_hold() {
    let norms: Vec<f32> = METER_SCALE_TICKS_DBFS
        .iter()
        .map(|&db| dbfs_to_meter_norm(db))
        .collect();
    for pair in norms.windows(2) {
        assert!(pair[1] > pair[0]);
    }
    assert_eq!(norms[0], 0.0);
    assert!((norms[4] - 1.0).abs() < 1e-5);

    let norm_neg16_6 = dbfs_to_meter_norm(-16.6);
    assert!(norm_neg16_6 > 0.45 && norm_neg16_6 < 0.65);

    assert_eq!(dbfs_segment_token(-24.0), Token::SUCCESS);
    assert_eq!(dbfs_segment_token(-12.0), Token::WARNING);
    assert_eq!(dbfs_segment_token(-6.0), Token::WARNING);
    assert_eq!(dbfs_segment_token(-3.0), Token::ERROR);
    assert_eq!(dbfs_segment_token(0.0), Token::ERROR);

    assert_eq!(format_dbfs(linear_to_dbfs(0.0)), "-∞ dB");
    assert_eq!(format_dbfs(-16.6), "-16.6 dB");

    let mut hold = MeterHoldState::default();
    hold.update(0.5, 0.016);
    let initial_hold = hold.hold_dbfs;
    assert!((initial_hold - (-6.0206)).abs() < 0.05);
    assert!(hold.is_active());

    hold.update(0.0, METER_HOLD_DURATION_SECS * 0.5);
    assert!((hold.hold_dbfs - initial_hold).abs() < 1e-4);

    hold.update(0.0, METER_HOLD_DURATION_SECS);
    let expected_drop = METER_FALLOFF_DB_PER_SEC * (METER_HOLD_DURATION_SECS * 0.5);
    assert!((hold.hold_dbfs - (initial_hold - expected_drop)).abs() < 0.25);

    hold.update(0.0, 5.0);
    assert!(!hold.is_active());

    let mut stereo = StereoMeterHoldState::default();
    stereo.update(1.05, 0.25, 0.016);
    assert!(stereo.left.clipped);
    assert!(!stereo.right.clipped);
    stereo.reset_clip();
    assert!(!stereo.left.clipped);

    let cmds = build_meter_draw_commands(0.5, 0.25, 0.3, 0.15, Some(&stereo), 148.0, 320.0);
    assert!(cmds.len() >= 10);
}

#[test]
fn whitebox_fine_step_reset_inline_parse_and_layout_drawer() {
    let default_cutoff = default_synth_param(SynthParamKey::CutoffHz);
    let coarse = step_synth_param(SynthParamKey::CutoffHz, default_cutoff, 1.0, false);
    let fine = step_synth_param(SynthParamKey::CutoffHz, default_cutoff, 1.0, true);
    assert!((coarse - default_cutoff) > (fine - default_cutoff) * 9.0);

    assert_eq!(
        parse_inline_param_value(SynthParamKey::CutoffHz, "3200 Hz"),
        Some(3200.0)
    );
    assert_eq!(
        parse_inline_param_value(SynthParamKey::Sustain, "50%"),
        Some(0.5)
    );
    assert_eq!(
        parse_inline_param_value(SynthParamKey::Resonance, "nan"),
        None
    );

    let mut layout = WorkspaceLayoutState::default();
    let open_geom = layout.compute_panel_rects(1280.0, 800.0);
    layout.toggle_bottom_drawer();
    let collapsed_geom = layout.compute_panel_rects(1280.0, 800.0);
    assert!(collapsed_geom.timeline_height > open_geom.timeline_height);

    layout.select_bottom_tab(BottomDrawerTab::Mixer);
    assert!(layout.bottom_drawer_open);
    assert_eq!(layout.bottom_drawer_tab, BottomDrawerTab::Mixer);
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

struct WorkspaceHarnessApp;

struct WorkspaceHarnessState {
    app_state: DawAppState,
    project: Project,
    workspace: WorkspaceViewState,
}

impl Application for WorkspaceHarnessApp {
    type State = WorkspaceHarnessState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        let mut bus = new_test_bus();
        commit_action(
            &mut bus,
            &WorkspaceAction::AddTrack {
                name: "合成主音".to_string(),
                color_index: 0,
            },
        );
        let tid = *bus.snapshot().tracks.keys().next().expect("track");
        commit_action(
            &mut bus,
            &WorkspaceAction::AddMidiClip {
                track_id: tid,
                name: "乐段 1".to_string(),
                start_tick: 0,
                duration_ticks: 4 * PPQ,
            },
        );
        let cid = *bus.snapshot().tracks[&tid]
            .clips
            .keys()
            .next()
            .expect("clip");
        commit_action(
            &mut bus,
            &WorkspaceAction::AddMidiNote {
                track_id: tid,
                clip_id: cid,
                start_offset: 0,
                duration: 480,
                pitch: 60,
                velocity: 100,
            },
        );

        let snapshot = EngineSnapshot {
            project_name: "测试工程".to_string(),
            project_revision: 1,
            transport: TransportState::Stopped,
            loop_enabled: true,
            bpm_milli: 120_000,
            playhead_tick: 480,
            bar: 1,
            beat: 1,
            tick_in_beat: 480,
            sample_rate_hz: 48_000,
            meters: MeterLevels {
                left_peak: 0.4,
                right_peak: 0.35,
                left_rms: 0.25,
                right_rms: 0.22,
            },
            can_undo: true,
            can_redo: false,
            undo_depth: 1,
            redo_depth: 0,
            status: EngineStatus::Ready,
            active_track_index: 0,
            tracks: Vec::new(),
            synth_params: SynthParamsSnapshot::default(),
            export_state: ExportState::Idle,
            last_actor: None,
        };

        let mut workspace = WorkspaceViewState::default();
        workspace.timeline.selected_track_id = Some(tid);
        workspace.timeline.selected_clip_id = Some(cid);
        workspace.telemetry = WorkspaceTelemetry {
            dsp_load_percent: 12.0,
            xrun_count: 0,
            swap_deferred_count: 0,
            track_meters: Vec::new(),
            bus_meters: Vec::new(),
        };
        workspace.layout.toast_notice = Some(ToastNotice {
            message: "已导出 demo.wav".to_string(),
            detail: Some("384 KB".to_string()),
            is_error: false,
        });

        WorkspaceHarnessState {
            app_state: DawAppState {
                snapshot,
                theme: ThemeKind::Dark,
                export_dir: PathBuf::from("/tmp"),
                notice_message: None,
            },
            project: (*bus.snapshot()).clone(),
            workspace,
        }
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if matches!(event, AppEvent::Click { .. })
            && let Some(action) = event.action::<WorkspaceAction>(ctx)
        {
            match action {
                WorkspaceAction::SetBottomDrawerTab(tab) => {
                    state.workspace.layout.select_bottom_tab(tab);
                    return EventOutcome::new(state.workspace.invalidation.notify_layout_change());
                }
                WorkspaceAction::ToggleBottomDrawer => {
                    state.workspace.layout.toggle_bottom_drawer();
                    return EventOutcome::new(state.workspace.invalidation.notify_layout_change());
                }
                _ => {}
            }
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, view: &mut ViewBuilder<'_>) {
        let ctx = WorkspaceShellContext {
            app_state: &state.app_state,
            project: &state.project,
            workspace: &state.workspace,
            viewport_width: 1280.0,
            viewport_height: 800.0,
        };
        build_workspace_shell(&ctx, view);
    }
}

#[test]
fn workspace_shell_drawer_tabs_collapse_a11y_and_dual_theme_smoke() {
    let mut runtime = AppRuntime::new(WorkspaceHarnessApp, Vec2::new(1280.0, 800.0));
    runtime.set_theme(ThemeKind::Dark);
    let dark_report = runtime.frame(0.0);
    assert!(dark_report.primitives > 0);
    assert!(runtime.widget_rect(KEY_BOTTOM_DRAWER_TABS).is_some());

    for tab in BottomDrawerTab::ALL {
        let (_, state) = runtime.application_and_state_mut();
        state.workspace.layout.select_bottom_tab(tab);
        let report = runtime.frame(1.0 / 60.0);
        assert!(report.primitives > 0);
    }

    runtime.set_theme(ThemeKind::Light);
    let light_report = runtime.frame(1.0 / 60.0);
    assert!(light_report.primitives > 0);

    let mut a11y = KeyboardA11yHarness::new(WorkspaceHarnessApp, 1280, 800);
    let _ = a11y.settle_frame();
    let _ = a11y.tab();
    let _ = a11y.click_node(KEY_BOTTOM_DRAWER_TOGGLE);
    let _ = a11y.settle_frame();
    assert!(!a11y.state().workspace.layout.bottom_drawer_open);

    let _ = a11y.click_node(KEY_BOTTOM_DRAWER_TOGGLE);
    let _ = a11y.settle_frame();
    assert!(a11y.state().workspace.layout.bottom_drawer_open);
}
