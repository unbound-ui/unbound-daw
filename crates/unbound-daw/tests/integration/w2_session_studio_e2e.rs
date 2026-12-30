use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, Rect, Vec2, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::bridge::session_studio_bridge::{
    SessionArrangementBakeController, SessionStudioLockFreeBridge,
    apply_inspector_action_and_sync_core, apply_matrix_action_and_sync_core,
    persist_session_model_to_project,
};
use unbound_daw::bridge::{ShellEngineBridge, UiEngineBridge};
use unbound_daw::control::inspect::ControlInspectSummary;
use unbound_daw::views::WorkspaceViewState;
use unbound_daw::views::session_clip_matrix_ui::{
    SessionClipMatrixAction, UI_COPY_CATALOG as MATRIX_UI_COPY_CATALOG,
};
use unbound_daw::views::session_launch_inspector_ui::{
    ClipLaunchModeOption, LaunchQuantizeOption, SESSION_STUDIO_COMBINED_MAX_PRIMITIVES,
    SessionLaunchInspectorAction, UI_COPY_CATALOG as INSPECTOR_UI_COPY_CATALOG,
};
use unbound_daw::views::session_studio_ui::{
    KEY_SESSION_STUDIO_BODY, KEY_SESSION_STUDIO_HEADER, KEY_SESSION_STUDIO_ROOT,
    SESSION_STUDIO_HARD_CEILING_PRIMITIVES, SessionStudioWorkspaceState,
    UI_COPY_CATALOG as STUDIO_UI_COPY_CATALOG, build_session_studio_view,
    measure_session_studio_render_stats,
};
use unbound_daw::views::studio_theme::ssot::DawThemeId;
use unbound_daw_core::freeze::TrackFreezeState;
use unbound_daw_core::id::TrackId;
use unbound_daw_core::midi_record::TrackRecordArm;
use unbound_daw_core::model::{BusTarget, GainDb, Pan, Project, Track};
use unbound_daw_core::patch::{NodeKindId, NonEmptyString, PatchGraph, PatchNode};
use unbound_daw_core::session_arrangement_bridge::{ArrangementBakeOptions, CapturedEventKind};
use unbound_daw_core::session_launcher_model::{ClipLaunchMode, LaunchQuantizeGrid};
use unbound_daw_core::session_studio_bridge::{
    SessionStudioPersistenceHealth, load_project_live_session_model_or_fallback,
};
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, PPQ, SampleFrame, SampleRate, Tick, TimeSignature, Timebase,
};
use unbound_daw_dsp::nodes::session_launch_studio::SessionLaunchStudioProcessor;
use unbound_daw_dsp::session_launch_engine_dsp::{RtLaunchCommand, SessionQuantizeGrid};

struct SessionStudioHarnessApp {
    state: SessionStudioWorkspaceState,
    viewport: Vec2,
}

impl SessionStudioHarnessApp {
    fn new(state: SessionStudioWorkspaceState, width: f32, height: f32) -> Self {
        Self {
            state,
            viewport: Vec2::new(width, height),
        }
    }
}

impl Application for SessionStudioHarnessApp {
    type State = SessionStudioWorkspaceState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        _state: &mut Self::State,
        _event: AppEvent,
        _ctx: &mut AppContext,
    ) -> EventOutcome {
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let _ = build_session_studio_view(state, self.viewport, builder);
    }
}

#[test]
fn bidirectional_bridge_rt_telemetry_and_bake_rollback_e2e() {
    let mut state = SessionStudioWorkspaceState::showcase_for_theme(DawThemeId::Dark);
    let bridge = SessionStudioLockFreeBridge::new();

    apply_matrix_action_and_sync_core(
        SessionClipMatrixAction::TriggerClip {
            track_index: 0,
            scene_index: 2,
        },
        &mut state.core_model,
        &mut state.matrix_state,
        &mut state.inspector_state,
        &bridge,
    );
    assert!(bridge.param_revision() >= 1);

    apply_inspector_action_and_sync_core(
        SessionLaunchInspectorAction::SetGlobalQuantize(LaunchQuantizeOption::Bar2),
        &mut state.core_model,
        &mut state.matrix_state,
        &mut state.inspector_state,
        &bridge,
    );
    assert_eq!(state.core_model.global_quantize, LaunchQuantizeGrid::Bar2);

    apply_inspector_action_and_sync_core(
        SessionLaunchInspectorAction::SetClipLaunchMode(ClipLaunchModeOption::Gate),
        &mut state.core_model,
        &mut state.matrix_state,
        &mut state.inspector_state,
        &bridge,
    );
    let (sel_col, sel_row) = state.matrix_state.selected_slot;
    let track_id = *state
        .core_model
        .tracks
        .iter()
        .nth(sel_col)
        .expect("selected track");
    assert_eq!(
        state
            .core_model
            .slot(track_id, sel_row as u16)
            .expect("slot")
            .launch_mode,
        ClipLaunchMode::Gate
    );

    let mut dsp = SessionLaunchStudioProcessor::new(48_000.0);
    let clip = dsp.builtin_clip_descriptor(0, 501);
    let _ = dsp.push_launch_command(RtLaunchCommand::LaunchClip {
        track_slot: 0,
        clip,
        quantize: SessionQuantizeGrid::None,
        legato: false,
        crossfade_samples: 240,
        sample_offset_in_block: 0,
    });
    let zeros = [0.0_f32; 128];
    let mut out_l = [0.0_f32; 128];
    let mut out_r = [0.0_f32; 128];
    dsp.process_range_f32(&zeros, &zeros, &mut out_l, &mut out_r, 0, 128);
    bridge.publish_telemetry(&dsp.telemetry());
    bridge.apply_telemetry_to_views(&mut state.matrix_state, &mut state.inspector_state);
    assert!(bridge.telemetry_sequence() >= 1);
    assert!(bridge.active_slot_count() >= 1);

    let mut project = Project::new(
        NonEmptyString::new("现场演出端到端工程").expect("project name"),
        Timebase::new(
            BpmMilli::new(124_000).expect("bpm"),
            TimeSignature::new(4, BeatUnit::Quarter).expect("ts"),
        ),
    );
    for i in 1..=8_u64 {
        let tid = TrackId::new(i);
        let out_id = project
            .id_allocator
            .allocate_patch_node()
            .expect("alloc node");
        let patch = PatchGraph::new(PatchNode {
            id: out_id,
            kind: NodeKindId::new("audio.out").expect("kind"),
            bypass: false,
            params: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        });
        project.tracks.insert(
            tid,
            Track {
                id: tid,
                name: NonEmptyString::new(format!("轨道 {i}")).expect("track name"),
                mute: false,
                solo: false,
                gain_db: GainDb::new(0.0).expect("gain"),
                pan: Pan::new(0.0).expect("pan"),
                color_index: (i % 12) as u8,
                output_target: BusTarget::Master,
                sends: BTreeMap::new(),
                record_arm: TrackRecordArm::default(),
                patch,
                clips: BTreeMap::new(),
                audio_clips: BTreeMap::new(),
                freeze_state: TrackFreezeState::default(),
                extra_fields: BTreeMap::new(),
            },
        );
    }
    persist_session_model_to_project(&mut project, &state.core_model).expect("persist");
    let loaded = load_project_live_session_model_or_fallback(&project);
    assert_eq!(loaded.health, SessionStudioPersistenceHealth::PresentValid);

    let mut bake_ctrl = SessionArrangementBakeController::new(
        SampleRate::new(48_000).expect("sr"),
        BpmMilli::new(124_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("ts"),
    );
    bake_ctrl.push_event(
        Tick::ZERO,
        SampleFrame::ZERO,
        CapturedEventKind::SlotLaunch {
            track_id: TrackId::new(1),
            scene_index: 0,
            legato: false,
            source_offset_ticks: 0,
            source_offset_frames: 0,
        },
    );
    bake_ctrl.push_event(
        Tick::new(PPQ * 4),
        SampleFrame::new(92_903),
        CapturedEventKind::SlotStop {
            track_id: TrackId::new(1),
        },
    );
    bake_ctrl.set_capture_end_tick(Tick::new(PPQ * 4));
    let _receipt = bake_ctrl
        .bake_into_project(
            &mut project,
            &state.core_model,
            ArrangementBakeOptions::default(),
        )
        .expect("bake into project");
    assert!(bake_ctrl.has_rollback_receipt());
    assert!(
        !project
            .tracks
            .get(&TrackId::new(1))
            .expect("t1")
            .clips
            .is_empty()
    );

    let rolled = bake_ctrl
        .rollback_last_bake(&mut project)
        .expect("rollback");
    assert!(rolled);
    assert!(
        project
            .tracks
            .get(&TrackId::new(1))
            .expect("t1")
            .clips
            .is_empty()
    );
}

#[test]
fn workspace_bottom_drawer_tab_and_inspect_summary() {
    let mut workspace = WorkspaceViewState::default();
    workspace.layout.select_session_studio_tab();
    assert!(workspace.layout.bottom_drawer_open);
    assert!(workspace.layout.session_studio_drawer_active);

    let project = Project::new(
        NonEmptyString::new("测试工程").expect("project name"),
        Timebase::new(
            BpmMilli::new(120_000).expect("bpm"),
            TimeSignature::new(4, BeatUnit::Quarter).expect("ts"),
        ),
    );
    let bridge = ShellEngineBridge::new().expect("create shell engine bridge");
    let snapshot = bridge.snapshot();
    let telemetry = bridge.workspace_telemetry();
    let collab = bridge.collab_status();
    let summary = ControlInspectSummary::from_workspace(
        &snapshot,
        &project,
        unbound_app::prelude::ThemeKind::Dark,
        &workspace,
        &telemetry,
        &collab,
        None,
        0,
    );
    assert!(summary.session_studio_drawer_active);
    assert_eq!(summary.active_drawer_tab, "session_studio");
}

#[test]
fn four_themes_combined_primitive_budget_under_2350() {
    let viewport = Vec2::new(1280.0, 1040.0);
    for theme_id in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        let state = SessionStudioWorkspaceState::full_load_stress_for_theme(theme_id);
        let stats = measure_session_studio_render_stats(&state, viewport, theme_id);
        assert!(
            stats.total_primitives <= SESSION_STUDIO_COMBINED_MAX_PRIMITIVES,
            "theme {:?} exceeded 2350 budget: {}",
            theme_id,
            stats.total_primitives
        );
        assert!(stats.total_primitives <= SESSION_STUDIO_HARD_CEILING_PRIMITIVES);
        assert!(stats.total_primitives > 100);
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    let forbidden = [
        "TODO",
        "FIXME",
        "Draw2d",
        "Rgba",
        "NaN",
        "extra_fields",
        "struct",
        "enum",
        "fnv1a",
        "SessionMatrixModel",
    ];
    let catalogs: [&[&str]; 3] = [
        STUDIO_UI_COPY_CATALOG,
        MATRIX_UI_COPY_CATALOG,
        INSPECTOR_UI_COPY_CATALOG,
    ];
    for catalog in catalogs {
        for &entry in catalog {
            assert!(!entry.trim().is_empty(), "empty UI copy entry");
            for term in forbidden {
                assert!(
                    !entry.contains(term),
                    "forbidden internal jargon '{term}' found in UI copy '{entry}'"
                );
            }
        }
    }
}

#[test]
fn offscreen_render_four_themes_visual_acceptance() {
    let capture_dir = std::env::var_os("SESSION_STUDIO_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create session studio capture dir");
    }

    let width = 1280_u32;
    let height = 1040_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let cases = [
        ("session_studio_dark_1280x1040", DawThemeId::Dark),
        ("session_studio_light_1280x1040", DawThemeId::Light),
        (
            "session_studio_warm_analog_1280x1040",
            DawThemeId::WarmAnalog,
        ),
        (
            "session_studio_high_contrast_1280x1040",
            DawThemeId::HighContrast,
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id) in cases {
        let state = SessionStudioWorkspaceState::showcase_for_theme(theme_id);
        let app = SessionStudioHarnessApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render session studio composite workspace");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_SESSION_STUDIO_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_SESSION_STUDIO_HEADER)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_SESSION_STUDIO_BODY)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save session studio png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.05);
    }
}

#[test]
fn source_hygiene_guard_for_w2_session_files() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root");

    let prod_files = [
        "crates/unbound-daw-core/src/session_studio_bridge/mod.rs",
        "crates/unbound-daw-dsp/src/registry/fx_session_launch_studio.rs",
        "crates/unbound-daw-dsp/src/nodes/session_launch_studio.rs",
        "crates/unbound-daw-audio/src/session_launch_rt.rs",
        "crates/unbound-daw/src/bridge/session_studio_bridge.rs",
        "crates/unbound-daw/src/views/session_studio_ui/mod.rs",
    ];

    let forbidden_comment = ["/", "/"].concat();
    let forbidden_block = ["/", "*"].concat();
    let forbidden_unsafe = ["un", "safe"].concat();
    let forbidden_extern = ["ex", "tern"].concat();
    let forbidden_hashmap = ["Hash", "Map"].concat();
    let forbidden_hashset = ["Hash", "Set"].concat();
    let forbidden_unwrap = [".un", "wrap("].concat();
    let forbidden_expect = [".ex", "pect("].concat();
    let forbidden_panic = ["pa", "nic!("].concat();
    let forbidden_todo = ["to", "do!("].concat();
    let forbidden_unimplemented = ["un", "implemented!("].concat();
    let forbidden_rgba = ["Draw2dColor::", "Rgba"].concat();
    let forbidden_rgba8 = ["Rgba8::", "new"].concat();

    for rel in prod_files {
        let full_path = workspace_root.join(rel);
        let src = fs::read_to_string(&full_path).expect("read w2 session source file");
        assert!(
            !src.contains(&forbidden_comment),
            "line comment found in {rel}"
        );
        assert!(
            !src.contains(&forbidden_block),
            "block comment found in {rel}"
        );
        assert!(!src.contains(&forbidden_unsafe), "unsafe found in {rel}");
        assert!(!src.contains(&forbidden_extern), "extern found in {rel}");
        assert!(!src.contains(&forbidden_hashmap), "HashMap found in {rel}");
        assert!(!src.contains(&forbidden_hashset), "HashSet found in {rel}");
        assert!(!src.contains(&forbidden_unwrap), "unwrap found in {rel}");
        assert!(!src.contains(&forbidden_expect), "expect found in {rel}");
        assert!(!src.contains(&forbidden_panic), "panic found in {rel}");
        assert!(!src.contains(&forbidden_todo), "todo found in {rel}");
        assert!(
            !src.contains(&forbidden_unimplemented),
            "unimplemented found in {rel}"
        );
        assert!(!src.contains(&forbidden_rgba), "hardcoded Rgba in {rel}");
        assert!(
            !src.contains(&forbidden_rgba8),
            "hardcoded Rgba8::new in {rel}"
        );
    }
}
