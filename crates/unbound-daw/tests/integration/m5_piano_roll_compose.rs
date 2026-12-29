use std::collections::BTreeSet;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc,
    ViewBuilder, ui_key,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::views::piano_roll_compose::{
    ComposeCanvasProps, ComposeScaleKind, InvertConfig, InvertPivotMode, KEY_COMPOSE_FOLD_BTN,
    KEY_COMPOSE_GHOST_ALL_OFF_BTN, KEY_COMPOSE_GHOST_ALL_ON_BTN, KEY_COMPOSE_GHOST_TOGGLE_BTN,
    KEY_COMPOSE_HIGHLIGHT_BTN, KEY_COMPOSE_INVERT_APPLY_BTN, KEY_COMPOSE_INVERT_PIVOT_BTN,
    KEY_COMPOSE_INVERT_SNAP_BTN, KEY_COMPOSE_LEGATO_BTN, KEY_COMPOSE_REDO_BTN,
    KEY_COMPOSE_ROOT_NEXT_BTN, KEY_COMPOSE_STRUM_APPLY_BTN, KEY_COMPOSE_STRUM_DIR_BTN,
    KEY_COMPOSE_STRUM_STEP_INC_BTN, KEY_COMPOSE_TRANSPOSE_DEGREE_UP_BTN,
    KEY_COMPOSE_TRANSPOSE_SEMI_UP_BTN, KEY_COMPOSE_UNDO_BTN, LegatoConfig, PianoRollComposeAction,
    PianoRollComposeState, ScaleFoldConfig, ScaleFoldMap, ScaleSpec, StrumConfig, StrumDirection,
    TransposeMode, UI_COPY_CATALOG, build_piano_roll_compose_canvas_commands,
    build_piano_roll_compose_panel, collect_cross_track_ghost_notes, commit_compose_invert,
    commit_compose_legato, commit_compose_strum, commit_compose_transpose,
};
use unbound_daw::views::viewmodel::{MAX_FRAME_PRIMITIVES_BUDGET, PianoRollViewState};
use unbound_daw_core::bus::{HistoryConfig, TransactionBus};
use unbound_daw_core::id::{ClipId, NoteId, TrackId};
use unbound_daw_dsp::{DspNodeRegistry, build_demo_project};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::ThemeKind;

fn demo_bus_and_first_clip() -> (TransactionBus, DspNodeRegistry, TrackId, ClipId) {
    let project = (*build_demo_project().expect("demo project")).clone();
    let registry = DspNodeRegistry::new();
    let (track_id, clip_id) = project
        .tracks
        .values()
        .find_map(|t| {
            t.clips
                .values()
                .find(|c| !c.notes.is_empty())
                .map(|c| (t.id, c.id))
        })
        .expect("demo clip");
    let bus = TransactionBus::new(project, HistoryConfig::new(64).expect("history"), &registry)
        .expect("init bus");
    (bus, registry, track_id, clip_id)
}

struct ComposePanelHarnessApp {
    initial_theme: ThemeKind,
    viewport_width: f32,
}

struct ComposePanelHarnessState {
    bus: TransactionBus,
    registry: DspNodeRegistry,
    track_id: TrackId,
    clip_id: ClipId,
    piano_state: PianoRollViewState,
    compose: PianoRollComposeState,
    theme: ThemeKind,
    viewport_width: f32,
    received_actions: Vec<PianoRollComposeAction>,
}

impl Application for ComposePanelHarnessApp {
    type State = ComposePanelHarnessState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        let (bus, registry, track_id, clip_id) = demo_bus_and_first_clip();
        ComposePanelHarnessState {
            bus,
            registry,
            track_id,
            clip_id,
            piano_state: PianoRollViewState::default(),
            compose: PianoRollComposeState::default(),
            theme: self.initial_theme,
            viewport_width: self.viewport_width,
            received_actions: Vec::new(),
        }
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let AppEvent::Theme { kind } = event {
            state.theme = kind;
            return EventOutcome::new(DirtyFlags::PAINT);
        }
        if let Some(action) = event.action::<PianoRollComposeAction>(ctx) {
            state.received_actions.push(action.clone());
            let outcome = state
                .compose
                .apply_action(
                    &action,
                    &mut state.bus,
                    &state.registry,
                    state.track_id,
                    state.clip_id,
                    &state.piano_state.selected_notes,
                )
                .expect("compose action");
            if outcome.state_changed {
                return EventOutcome::new(DirtyFlags::LAYOUT | DirtyFlags::PAINT);
            }
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, view: &mut ViewBuilder<'_>) {
        let project = state.bus.snapshot();
        let active_clip = project
            .tracks
            .get(&state.track_id)
            .and_then(|t| t.clips.get(&state.clip_id));
        let root_desc = RawNodeDesc::container()
            .width(Dim::px(state.viewport_width))
            .height(Dim::px(520.0));
        view.container(ui_key!("m5_compose_harness_root"), root_desc, |root| {
            let props = ComposeCanvasProps {
                project: &project,
                active_track_id: Some(state.track_id),
                active_clip,
                view_state: &state.piano_state,
                playhead_tick: 0,
                time_sig_numerator: 4,
                canvas_size: Vec2::new((state.viewport_width - 24.0).max(320.0), 320.0),
                theme: state.theme,
            };
            build_piano_roll_compose_panel(
                &state.compose,
                &props,
                state.bus.can_undo(),
                state.bus.can_redo(),
                state.viewport_width,
                root,
            );
        });
    }
}

#[test]
fn compose_panel_dark_light_narrow_render_and_interactive_clicks() {
    for (theme, width) in [
        (ThemeKind::Dark, 1440.0),
        (ThemeKind::Light, 1440.0),
        (ThemeKind::Dark, 960.0),
    ] {
        let mut runtime = AppRuntime::new(
            ComposePanelHarnessApp {
                initial_theme: theme,
                viewport_width: width,
            },
            Vec2::new(width, 520.0),
        );
        assert!(runtime.frame(1.0 / 60.0).primitives > 0);
    }

    let mut runtime = AppRuntime::new(
        ComposePanelHarnessApp {
            initial_theme: ThemeKind::Dark,
            viewport_width: 1440.0,
        },
        Vec2::new(1440.0, 520.0),
    );
    assert!(runtime.frame(1.0 / 60.0).primitives > 0);
    runtime.set_theme(ThemeKind::Light);
    assert!(runtime.frame(1.0 / 60.0).primitives > 0);

    let click_keys = [
        KEY_COMPOSE_ROOT_NEXT_BTN,
        KEY_COMPOSE_HIGHLIGHT_BTN,
        KEY_COMPOSE_FOLD_BTN,
        KEY_COMPOSE_GHOST_ALL_OFF_BTN,
        KEY_COMPOSE_GHOST_ALL_ON_BTN,
        KEY_COMPOSE_GHOST_TOGGLE_BTN,
        KEY_COMPOSE_LEGATO_BTN,
        KEY_COMPOSE_STRUM_DIR_BTN,
        KEY_COMPOSE_STRUM_STEP_INC_BTN,
        KEY_COMPOSE_STRUM_APPLY_BTN,
        KEY_COMPOSE_TRANSPOSE_SEMI_UP_BTN,
        KEY_COMPOSE_TRANSPOSE_DEGREE_UP_BTN,
        KEY_COMPOSE_INVERT_PIVOT_BTN,
        KEY_COMPOSE_INVERT_SNAP_BTN,
        KEY_COMPOSE_INVERT_APPLY_BTN,
        KEY_COMPOSE_UNDO_BTN,
        KEY_COMPOSE_REDO_BTN,
    ];
    for key in click_keys {
        runtime.dispatch(AppEvent::Click {
            node: key,
            pos: Vec2::ZERO,
            count: 1,
        });
        assert!(runtime.frame(1.0 / 60.0).primitives > 0);
    }
    assert_eq!(runtime.state().received_actions.len(), click_keys.len());
    assert!(runtime.state().compose.scale_fold.fold_enabled);
}

#[test]
fn compose_demo_project_workflow_and_scale_fold_integration() {
    let (mut bus, registry, track_id, clip_id) = demo_bus_and_first_clip();
    let project = bus.snapshot();
    let active_clip = project.tracks[&track_id]
        .clips
        .get(&clip_id)
        .expect("active clip");

    let mut state = PianoRollComposeState::default();
    let empty_sel = BTreeSet::<NoteId>::new();

    let ghosts = collect_cross_track_ghost_notes(
        &project,
        track_id,
        active_clip,
        &state.ghost_notes,
        0,
        active_clip.duration.get(),
    );
    assert!(project.tracks.len() <= 1 || ghosts.iter().all(|g| g.source_track_id != track_id));

    for kind in ComposeScaleKind::ALL {
        let cfg = ScaleFoldConfig {
            spec: ScaleSpec::new(2, kind),
            highlight_enabled: true,
            fold_enabled: true,
            preserve_out_of_scale_notes: true,
        };
        let map = ScaleFoldMap::build(cfg, Some(active_clip));
        for note in active_clip.notes.values() {
            assert!(map.pitch_to_row(note.pitch.get()).is_some());
        }
    }

    let original_notes = active_clip.notes.clone();

    let _ = commit_compose_legato(
        &mut bus,
        &registry,
        track_id,
        clip_id,
        &empty_sel,
        LegatoConfig::default(),
    )
    .expect("legato");
    let _ = commit_compose_strum(
        &mut bus,
        &registry,
        track_id,
        clip_id,
        &empty_sel,
        StrumConfig {
            direction: StrumDirection::Alternate,
            step_ticks: 20,
            chord_window_ticks: 24,
            velocity_slope_pct: -10,
        },
    )
    .expect("strum");
    let _ = commit_compose_transpose(
        &mut bus,
        &registry,
        track_id,
        clip_id,
        &empty_sel,
        TransposeMode::Semitones(2),
    )
    .expect("transpose");
    let _ = commit_compose_invert(
        &mut bus,
        &registry,
        track_id,
        clip_id,
        &empty_sel,
        InvertConfig {
            pivot: InvertPivotMode::FirstNote,
            snap_to_scale: Some(ScaleSpec::new(0, ComposeScaleKind::Major)),
        },
    )
    .expect("invert");

    while bus.can_undo() {
        bus.undo().expect("undo");
    }
    assert_eq!(
        bus.snapshot().tracks[&track_id].clips[&clip_id].notes,
        original_notes
    );

    let view_state = PianoRollViewState::default();
    state.scale_fold.fold_enabled = true;
    let snap = bus.snapshot();
    let cmds = build_piano_roll_compose_canvas_commands(
        &state,
        &ComposeCanvasProps {
            project: &snap,
            active_track_id: Some(track_id),
            active_clip: snap.tracks[&track_id].clips.get(&clip_id),
            view_state: &view_state,
            playhead_tick: 0,
            time_sig_numerator: 4,
            canvas_size: Vec2::new(1280.0, 360.0),
            theme: ThemeKind::Dark,
        },
    );
    assert!(!cmds.is_empty());
    assert!(cmds.len() <= MAX_FRAME_PRIMITIVES_BUDGET);

    for copy in UI_COPY_CATALOG {
        assert!(!copy.trim().is_empty());
    }
}

#[test]
fn compose_panel_offscreen_render_dark_light_and_folded() {
    let app = ComposePanelHarnessApp {
        initial_theme: ThemeKind::Dark,
        viewport_width: 1600.0,
    };
    let Ok(mut harness) = OffscreenTestHarness::try_new(app, 1600, 520) else {
        return;
    };
    let full = Rect::new(0.0, 0.0, 1600.0, 520.0);

    let dark_unfolded = harness.render_frame(0.0).expect("render dark unfolded");
    assert!(!dark_unfolded.region_is_uniform(full));

    harness.runtime_mut().dispatch(AppEvent::Click {
        node: KEY_COMPOSE_FOLD_BTN,
        pos: Vec2::ZERO,
        count: 1,
    });
    let dark_folded = harness
        .render_frame(1.0 / 60.0)
        .expect("render dark folded");
    assert!(!dark_folded.region_is_uniform(full));

    harness.runtime_mut().set_theme(ThemeKind::Light);
    let light_folded = harness
        .render_frame(2.0 / 60.0)
        .expect("render light folded");
    assert!(!light_folded.region_is_uniform(full));

    if let Ok(dir) = std::env::var("COMPOSE_CAPTURE_DIR") {
        let out_dir = PathBuf::from(dir);
        std::fs::create_dir_all(&out_dir).expect("create capture dir");
        dark_unfolded
            .save_png(out_dir.join("compose_dark_unfolded.png"))
            .expect("save dark unfolded");
        dark_folded
            .save_png(out_dir.join("compose_dark_folded.png"))
            .expect("save dark folded");
        light_folded
            .save_png(out_dir.join("compose_light_folded.png"))
            .expect("save light folded");
    }
}
