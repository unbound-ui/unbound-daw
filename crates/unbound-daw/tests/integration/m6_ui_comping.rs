use std::collections::BTreeMap;

use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_daw::views::comping::{
    COPY_BTN_CLEANUP_UNUSED, COPY_BTN_COLLAPSE, COPY_BTN_EXPAND, COPY_BTN_FLATTEN,
    COPY_PANEL_TITLE, CompingHitTarget, CompingViewAction, CompingViewProps, CompingViewState,
    KEY_COMPING_CLEANUP_BTN, KEY_COMPING_CROSSFADE_BTN, KEY_COMPING_EXPAND_BTN,
    KEY_COMPING_FLATTEN_BTN, KEY_COMPING_REDO_BTN, KEY_COMPING_UNDO_BTN, apply_comping_view_action,
    build_comping_canvas_commands, build_comping_panel, take_audition_btn_key,
    take_favorite_btn_key, take_lane_color,
};
use unbound_daw_core::audio_clip::{
    AudioAssetRef, WaveformPeakBucket, WaveformPeakLevel, WaveformPeaks,
};
use unbound_daw_core::comping::{
    CompingCommand, CycleRecordingInput, CycleTakeRecorder, TakeLaneGroupId, apply_comping_command,
    load_project_comping,
};
use unbound_daw_core::id::{AudioAssetId, TrackId};
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::PPQ;
use unbound_daw_dsp::build_demo_project;
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;
use unbound_ui::widgets::Draw2dCommand;

fn sample_waveform() -> WaveformPeaks {
    let buckets = (0..64)
        .map(|i| {
            let amp = 0.2 + 0.7 * ((i as f32 * 0.35).sin().abs());
            WaveformPeakBucket {
                min_l: -amp,
                max_l: amp,
                min_r: -amp,
                max_r: amp,
            }
        })
        .collect();
    WaveformPeaks {
        source_sample_rate_hz: 48_000,
        source_frame_count: 96_000,
        channels: 2,
        levels: vec![WaveformPeakLevel {
            frames_per_bucket: 1024,
            buckets,
        }],
    }
}

struct CompingTestState {
    project: Project,
    view_state: CompingViewState,
    waveforms: BTreeMap<AudioAssetId, WaveformPeaks>,
    bpm_milli: u32,
}

struct CompingTestApp {
    initial: Option<CompingTestState>,
}

impl Application for CompingTestApp {
    type State = CompingTestState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.initial.take().expect("initial state")
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let AppEvent::Theme { kind } = event {
            state.view_state.theme = kind;
            return EventOutcome::new(DirtyFlags::PAINT);
        }
        if let Some(action) = event.action::<CompingViewAction>(ctx) {
            let _ = state.view_state.apply_action(&mut state.project, action);
            return EventOutcome::new(DirtyFlags::PAINT | DirtyFlags::LAYOUT);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, view: &mut ViewBuilder<'_>) {
        let comping = load_project_comping(&state.project).ok();
        let group = comping.as_ref().and_then(|st| {
            state
                .view_state
                .active_group_id
                .and_then(|id| st.groups.get(&id))
        });
        let props = CompingViewProps {
            group,
            waveforms: &state.waveforms,
            bpm_milli: state.bpm_milli,
            canvas_size: Vec2::new(960.0, 220.0),
        };
        build_comping_panel(&state.view_state, &props, view);
    }
}

fn setup_comping_app() -> (CompingTestApp, TrackId, TakeLaneGroupId) {
    let mut project = (*build_demo_project().expect("demo project")).clone();
    let track_id = *project.tracks.keys().next().expect("first track");
    let asset_id = project.id_allocator.allocate_audio_asset().expect("asset");
    project.audio_assets.insert(
        asset_id,
        AudioAssetRef {
            id: asset_id,
            name: NonEmptyString::new("主唱录音").expect("asset name"),
            relative_path: "audio/vocal.wav".to_string(),
            sample_rate_hz: 48_000,
            channels: 2,
            frame_count: 96_000 * 3,
            content_fnv1a_64: 0x1122_3344_5566_7788,
            extra_fields: BTreeMap::new(),
        },
    );

    let group_id = TakeLaneGroupId::new(10);
    let mut recorder = CycleTakeRecorder::with_default_crossfade(
        group_id,
        track_id,
        NonEmptyString::new("主唱选轨组").expect("group name"),
        0,
        PPQ * 4,
        1,
    )
    .expect("recorder");
    let group = recorder
        .split_recording_into_group(&CycleRecordingInput {
            asset_id,
            total_recorded_ticks: PPQ * 12,
            total_recorded_frames: 96_000 * 3,
            sample_rate_hz: 48_000,
            bpm_milli: 120_000,
            base_source_offset_frames: 0,
        })
        .expect("group");
    apply_comping_command(&mut project, &CompingCommand::UpsertGroup { group }).expect("upsert");

    let mut waveforms = BTreeMap::new();
    waveforms.insert(asset_id, sample_waveform());

    let app = CompingTestApp {
        initial: Some(CompingTestState {
            project,
            view_state: CompingViewState::with_group(group_id),
            waveforms,
            bpm_milli: 120_000,
        }),
    };
    (app, track_id, group_id)
}

#[test]
fn comping_view_renders_swipe_interaction_audition_flatten_and_invalidates() {
    let (app, track_id, group_id) = setup_comping_app();
    let mut runtime = AppRuntime::new(app, Vec2::new(1280.0, 720.0));
    assert!(runtime.frame(1.0 / 60.0).primitives > 0);

    let (t1, t2) = {
        let st = load_project_comping(&runtime.state().project).expect("load");
        let g = &st.groups[&group_id];
        (g.lanes[0].id, g.lanes[1].id)
    };

    let (master_rect, lane_layouts) = {
        let st = load_project_comping(&runtime.state().project).expect("load");
        CompingViewState::compute_lane_layouts(&st.groups[&group_id], 960.0)
    };
    assert_eq!(lane_layouts.len(), 3);
    assert!(master_rect.size.x > 100.0);

    let swipe_start_pt = Vec2::new(
        lane_layouts[0].body_rect.origin.x + lane_layouts[0].body_rect.size.x * 0.1,
        lane_layouts[0].body_rect.origin.y + 10.0,
    );
    let swipe_end_pt = Vec2::new(
        lane_layouts[0].body_rect.origin.x + lane_layouts[0].body_rect.size.x * 0.5,
        lane_layouts[0].body_rect.origin.y + 10.0,
    );

    let (hit_start, hit_end) = {
        let st = load_project_comping(&runtime.state().project).expect("load");
        (
            CompingViewState::hit_test(&st.groups[&group_id], 960.0, swipe_start_pt),
            CompingViewState::hit_test(&st.groups[&group_id], 960.0, swipe_end_pt),
        )
    };
    let (start_tick, end_tick) = match (hit_start, hit_end) {
        (
            Some(CompingHitTarget::TakeBody {
                take_id: id_a,
                tick: ta,
            }),
            Some(CompingHitTarget::TakeBody {
                take_id: id_b,
                tick: tb,
            }),
        ) => {
            assert_eq!(id_a, t1);
            assert_eq!(id_b, t1);
            (ta, tb)
        }
        other => panic!("expected TakeBody hits, got {other:?}"),
    };

    let mut detached_state = runtime.state().view_state.clone();
    let mut detached_project = runtime.state().project.clone();
    assert!(
        apply_comping_view_action(
            &mut detached_state,
            &mut detached_project,
            &mut runtime,
            CompingViewAction::BeginSwipe {
                take_id: t1,
                tick: start_tick,
            },
        )
        .expect("begin swipe")
    );
    assert!(
        apply_comping_view_action(
            &mut detached_state,
            &mut detached_project,
            &mut runtime,
            CompingViewAction::UpdateSwipe { tick: end_tick },
        )
        .expect("update swipe")
    );
    assert!(
        apply_comping_view_action(
            &mut detached_state,
            &mut detached_project,
            &mut runtime,
            CompingViewAction::CommitSwipe { bpm_milli: 120_000 },
        )
        .expect("commit swipe")
    );

    let swiped = load_project_comping(&detached_project).expect("load swiped");
    assert!(swiped.groups[&group_id].comp_regions.len() >= 2);
    assert!(!swiped.groups[&group_id].seams.is_empty());

    let cmds = build_comping_canvas_commands(
        &detached_state,
        &swiped.groups[&group_id],
        &runtime.state().waveforms,
        960.0,
        220.0,
    );
    assert!(cmds.iter().any(|c| matches!(c, Draw2dCommand::Line { .. })));

    assert!(
        apply_comping_view_action(
            &mut detached_state,
            &mut detached_project,
            &mut runtime,
            CompingViewAction::ToggleAuditionTake(t2),
        )
        .expect("audition")
    );
    assert_eq!(
        load_project_comping(&detached_project)
            .expect("load")
            .groups[&group_id]
            .audition_take_id,
        Some(t2)
    );

    assert!(
        apply_comping_view_action(
            &mut detached_state,
            &mut detached_project,
            &mut runtime,
            CompingViewAction::FlattenComp {
                cleanup_unused_takes: true,
                bpm_milli: 120_000,
            },
        )
        .expect("flatten")
    );
    assert!(!detached_project.tracks[&track_id].audio_clips.is_empty());

    assert!(
        apply_comping_view_action(
            &mut detached_state,
            &mut detached_project,
            &mut runtime,
            CompingViewAction::Undo,
        )
        .expect("undo")
    );
    assert!(detached_project.tracks[&track_id].audio_clips.is_empty());

    assert!(
        apply_comping_view_action(
            &mut detached_state,
            &mut detached_project,
            &mut runtime,
            CompingViewAction::Redo,
        )
        .expect("redo")
    );
    assert!(!detached_project.tracks[&track_id].audio_clips.is_empty());

    let button_keys = [
        KEY_COMPING_CROSSFADE_BTN,
        KEY_COMPING_FLATTEN_BTN,
        KEY_COMPING_CLEANUP_BTN,
        KEY_COMPING_UNDO_BTN,
        KEY_COMPING_REDO_BTN,
        take_audition_btn_key(t1),
        take_favorite_btn_key(t1),
        KEY_COMPING_EXPAND_BTN,
    ];
    for key in button_keys {
        runtime.dispatch(AppEvent::Click {
            node: key,
            pos: Vec2::ZERO,
            count: 1,
        });
        runtime.invalidate();
        assert!(runtime.frame(1.0 / 60.0).primitives > 0);
    }

    runtime.set_theme(ThemeKind::Light);
    runtime.invalidate();
    assert!(runtime.frame(1.0 / 60.0).primitives > 0);
    assert_ne!(take_lane_color(0, true), take_lane_color(0, false));
}

#[test]
fn ui_copy_is_chinese_and_free_of_internal_jargon() {
    let copies = [
        COPY_PANEL_TITLE,
        COPY_BTN_EXPAND,
        COPY_BTN_COLLAPSE,
        COPY_BTN_FLATTEN,
        COPY_BTN_CLEANUP_UNUSED,
    ];
    let forbidden = [
        "ADR",
        "Issue",
        "PR",
        "unbound-ui",
        "Vulkan",
        "FFI",
        "MCP",
        "ViewBuilder",
    ];
    for text in copies {
        assert!(text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
        for bad in forbidden {
            assert!(!text.contains(bad), "forbidden jargon {bad} in {text}");
        }
    }
}
