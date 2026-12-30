use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, Rect, Vec2, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::bridge::polyrhythm_bridge::{
    PolyrhythmLockFreeBridge, dispatch_markov_action_bridged, dispatch_wheel_action_bridged,
    feed_telemetry_to_studio_views, sync_views_from_studio_state,
};
use unbound_daw::bridge::{ShellEngineBridge, UiEngineBridge};
use unbound_daw::control::inspect::ControlInspectSummary;
use unbound_daw::views::WorkspaceViewState;
use unbound_daw::views::euclidean_polyrhythm_wheel_ui::{
    EuclideanWheelAction, EuclideanWheelProps,
};
use unbound_daw::views::markov_lsystem_studio_ui::{MarkovLSystemAction, VariationSlotId};
use unbound_daw::views::polyrhythm_studio_ui::{
    KEY_POLYRHYTHM_STUDIO_BODY, KEY_POLYRHYTHM_STUDIO_HEADER, KEY_POLYRHYTHM_STUDIO_ROOT,
    POLYRHYTHM_STUDIO_COMBINED_MAX_PRIMITIVES, POLYRHYTHM_STUDIO_HARD_CEILING_PRIMITIVES,
    PolyrhythmStudioWorkspaceState, build_polyrhythm_studio_view,
    measure_polyrhythm_studio_render_stats,
};
use unbound_daw::views::studio_theme::DawThemeId;
use unbound_daw_core::NonEmptyString;
use unbound_daw_core::algorithmic_polyrhythm_model::AlgorithmicPolyrhythmStudioState;
use unbound_daw_core::model::Project;
use unbound_daw_core::polyrhythm_studio_bridge::{
    load_or_default_polyrhythm_project, save_and_verify_polyrhythm_project,
};
use unbound_daw_core::tempo_map::TempoMap;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_daw_dsp::polyrhythm_midi_gen_dsp::{
    FixedEventBlock, PolyrhythmMidiGenProcessor, TransportState,
};
use unbound_daw_dsp::{BLOCK_FRAMES, RenderSeed};

fn make_test_project() -> Project {
    let name = NonEmptyString::new("PolyrhythmW2E2E").expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(124_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

struct PolyrhythmStudioHarnessApp {
    state: PolyrhythmStudioWorkspaceState,
    viewport: Vec2,
}

impl PolyrhythmStudioHarnessApp {
    fn new(state: PolyrhythmStudioWorkspaceState, width: f32, height: f32) -> Self {
        Self {
            state,
            viewport: Vec2::new(width, height),
        }
    }
}

impl Application for PolyrhythmStudioHarnessApp {
    type State = PolyrhythmStudioWorkspaceState;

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
        build_polyrhythm_studio_view(state, self.viewport, builder);
    }
}

#[test]
fn end_to_end_core_solver_bridge_dsp_ui_roundtrip() {
    let mut project = make_test_project();
    let tempo_map = TempoMap::constant(Timebase::new(
        BpmMilli::new(124_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    ));
    let mut workspace_state = PolyrhythmStudioWorkspaceState::showcase_for_theme(DawThemeId::Dark);
    let bridge = PolyrhythmLockFreeBridge::new();

    let studio = AlgorithmicPolyrhythmStudioState::default();
    let saved_digest = save_and_verify_polyrhythm_project(&mut project, &studio)
        .expect("persist polyrhythm state");
    let loaded = load_or_default_polyrhythm_project(&project).expect("reload polyrhythm state");
    assert_eq!(
        loaded.canonical_state_fingerprint().expect("fp"),
        saved_digest
    );

    workspace_state.studio_state = loaded;
    sync_views_from_studio_state(
        &workspace_state.studio_state,
        &mut workspace_state.wheel_props,
        &mut workspace_state.markov_props,
    );

    let wheel_outcome = dispatch_wheel_action_bridged(
        &mut workspace_state.studio_state,
        &mut workspace_state.wheel_props,
        &mut workspace_state.markov_props,
        &bridge,
        &tempo_map,
        124.0,
        EuclideanWheelAction::SetPulses {
            lane_index: 0,
            pulses: 7,
        },
    )
    .expect("dispatch wheel set pulses");
    assert!(wheel_outcome.snapshot_generation >= 1);
    assert_eq!(workspace_state.studio_state.lanes[0].euclidean.pulses, 7);

    let markov_outcome = dispatch_markov_action_bridged(
        &mut workspace_state.studio_state,
        &mut workspace_state.wheel_props,
        &mut workspace_state.markov_props,
        &bridge,
        &tempo_map,
        124.0,
        &MarkovLSystemAction::SelectVariationSlot(VariationSlotId::B),
    )
    .expect("dispatch markov slot");
    assert!(markov_outcome.snapshot_generation > wheel_outcome.snapshot_generation);

    let bake_outcome = dispatch_markov_action_bridged(
        &mut workspace_state.studio_state,
        &mut workspace_state.wheel_props,
        &mut workspace_state.markov_props,
        &bridge,
        &tempo_map,
        124.0,
        &MarkovLSystemAction::BakeToMidiClip,
    )
    .expect("dispatch bake to midi clip");
    let baked_clip = bake_outcome.baked_clip.expect("baked clip present");
    assert!(!baked_clip.notes.is_empty());

    let mut dsp = PolyrhythmMidiGenProcessor::new(
        48_000.0,
        RenderSeed::new(workspace_state.studio_state.master_seed),
    );
    assert!(bridge.apply_pending_snapshot_rt(&mut dsp));
    assert!(!bridge.apply_pending_snapshot_rt(&mut dsp));

    let mut events = FixedEventBlock::new();
    dsp.set_transport(
        TransportState {
            is_playing: true,
            bpm: 124.0,
            position_frames: 0,
            loop_enabled: false,
            loop_start_frames: 0,
            loop_end_frames: 0,
        },
        &mut events,
    );
    for _ in 0..48 {
        let frame = dsp.process_block(BLOCK_FRAMES, &mut events);
        bridge.push_dsp_telemetry_rt(&frame);
    }
    assert!(bridge.telemetry_generation() >= 48);

    let pulled = bridge.pull_ui_telemetry();
    assert!(pulled.is_playing);
    assert!(pulled.total_notes_triggered > 0);
    feed_telemetry_to_studio_views(
        &pulled,
        &mut workspace_state.wheel_props,
        &mut workspace_state.markov_props,
    );
    assert!(workspace_state.wheel_props.playing);
}

#[test]
fn shell_workspace_tab_registration_and_primitive_budget_gate() {
    let mut ws = WorkspaceViewState::default();
    assert!(!ws.layout.polyrhythm_studio_drawer_active);
    ws.layout.select_polyrhythm_studio_tab();
    assert!(ws.layout.polyrhythm_studio_drawer_active);
    assert!(ws.layout.bottom_drawer_open);

    let shell_bridge = ShellEngineBridge::new().expect("create shell engine bridge");
    let snapshot = shell_bridge.snapshot();
    let telemetry = shell_bridge.workspace_telemetry();
    let collab = shell_bridge.collab_status();
    let summary = ControlInspectSummary::from_workspace(
        &snapshot,
        &make_test_project(),
        unbound_app::prelude::ThemeKind::Dark,
        &ws,
        &telemetry,
        &collab,
        None,
        0,
    );
    assert!(summary.polyrhythm_studio_drawer_active);
    assert_eq!(summary.active_drawer_tab, "polyrhythm_studio");

    let viewport = Vec2::new(1600.0, 860.0);
    for theme_id in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        let state = PolyrhythmStudioWorkspaceState::showcase_for_theme(theme_id);
        let stats = measure_polyrhythm_studio_render_stats(&state, viewport, theme_id);
        assert!(stats.total_primitives > 0);
        assert!(
            stats.total_primitives <= POLYRHYTHM_STUDIO_COMBINED_MAX_PRIMITIVES,
            "theme {:?} exceeded 2350 combined budget: {}",
            theme_id,
            stats.total_primitives
        );
        assert!(stats.total_primitives <= POLYRHYTHM_STUDIO_HARD_CEILING_PRIMITIVES);
    }

    let mut worst_case = PolyrhythmStudioWorkspaceState::showcase_for_theme(DawThemeId::Dark);
    worst_case.wheel_props = EuclideanWheelProps::worst_case_8x64(DawThemeId::Dark);
    let worst_stats =
        measure_polyrhythm_studio_render_stats(&worst_case, viewport, DawThemeId::Dark);
    assert!(
        worst_stats.total_primitives <= POLYRHYTHM_STUDIO_HARD_CEILING_PRIMITIVES,
        "worst-case 8x64 exceeded 2400 ceiling: {}",
        worst_stats.total_primitives
    );
}

#[test]
fn offscreen_render_four_themes_visual_acceptance() {
    let capture_dir = std::env::var_os("POLYRHYTHM_STUDIO_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create polyrhythm studio capture dir");
    }

    let width = 1600_u32;
    let height = 860_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let cases = [
        ("polyrhythm_studio_dark_1600x860", DawThemeId::Dark),
        ("polyrhythm_studio_light_1600x860", DawThemeId::Light),
        (
            "polyrhythm_studio_warm_analog_1600x860",
            DawThemeId::WarmAnalog,
        ),
        (
            "polyrhythm_studio_high_contrast_1600x860",
            DawThemeId::HighContrast,
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id) in cases {
        let state = PolyrhythmStudioWorkspaceState::showcase_for_theme(theme_id);
        let app = PolyrhythmStudioHarnessApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render polyrhythm studio composite workspace");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_POLYRHYTHM_STUDIO_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_POLYRHYTHM_STUDIO_HEADER)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_POLYRHYTHM_STUDIO_BODY)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save polyrhythm studio png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.05);
    }
}

#[test]
fn source_hygiene_guard_for_w2_polyrhythm_files() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root");

    let prod_files = [
        "crates/unbound-daw-core/src/polyrhythm_studio_bridge/mod.rs",
        "crates/unbound-daw-dsp/src/polyrhythm_studio_adapter.rs",
        "crates/unbound-daw/src/bridge/polyrhythm_bridge.rs",
        "crates/unbound-daw/src/views/polyrhythm_studio_ui/mod.rs",
    ];

    let forbidden_comment = ["/", "/"].concat();
    let forbidden_block = ["/", "*"].concat();
    let forbidden_unsafe = ["un", "safe"].concat();
    let forbidden_extern = ["ex", "tern "].concat();
    let forbidden_hashmap = ["Hash", "Map"].concat();
    let forbidden_hashset = ["Hash", "Set"].concat();
    let forbidden_unwrap = [".un", "wrap("].concat();
    let forbidden_expect = [".ex", "pect("].concat();
    let forbidden_panic = ["pa", "nic!("].concat();
    let forbidden_rgba = ["Draw2dColor::", "Rgba"].concat();

    for rel in prod_files {
        let full_path = workspace_root.join(rel);
        let src = fs::read_to_string(&full_path).expect("read w2 polyrhythm source file");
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
        assert!(!src.contains(&forbidden_rgba), "hardcoded Rgba in {rel}");
    }
}
