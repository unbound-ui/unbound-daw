use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, Rect, Vec2, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::bridge::ShellEngineBridge;
use unbound_daw::bridge::UiEngineBridge;
use unbound_daw::bridge::tape_console_bridge::{
    TapeConsoleLockFreeBridge, build_dsp_config_from_studio_state, dispatch_deck_action_bridged,
    dispatch_rack_action_bridged, feed_telemetry_to_studio_views, sync_views_from_studio_state,
};
use unbound_daw::control::inspect::ControlInspectSummary;
use unbound_daw::views::WorkspaceViewState;
use unbound_daw::views::console_bus_rack_ui::{ConsoleBusRackAction, ConsoleTopologyKind};
use unbound_daw::views::studio_theme::DawThemeId;
use unbound_daw::views::tape_console_studio_ui::{
    KEY_TAPE_CONSOLE_STUDIO_BODY, KEY_TAPE_CONSOLE_STUDIO_HEADER, KEY_TAPE_CONSOLE_STUDIO_ROOT,
    TAPE_CONSOLE_STUDIO_COMBINED_MAX_PRIMITIVES, TAPE_CONSOLE_STUDIO_HARD_CEILING_PRIMITIVES,
    TapeConsoleStudioWorkspaceState, build_tape_console_studio_view,
    measure_tape_console_studio_render_stats,
};
use unbound_daw::views::tape_transport_deck_ui::{
    TapeFormulaVm, TapeSpeedIps as UiTapeSpeedIps, TapeTransportDeckAction,
};
use unbound_daw_core::NonEmptyString;
use unbound_daw_core::analog_calibration_planner::VuReferenceLevel;
use unbound_daw_core::model::Project;
use unbound_daw_core::tape_console_model::{
    ConsoleTopology, TapeConsoleStudioState, TapeFormula, TapeSpeedIps,
};
use unbound_daw_core::tape_console_studio_bridge::{
    DEFAULT_CALIBRATION_SAMPLE_RATE_HZ, apply_calibration_gain_staging,
    derive_default_track_levels, load_or_default_tape_console_project,
    plan_tape_console_calibration, save_and_verify_tape_console_project,
};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_daw_dsp::tape_console_dsp::TapeConsoleStudioProcessor;
use unbound_daw_dsp::{BLOCK_FRAMES, RenderSeed};

fn make_test_project() -> Project {
    let name = NonEmptyString::new("TapeConsoleW2E2E").expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

struct TapeConsoleStudioHarnessApp {
    state: TapeConsoleStudioWorkspaceState,
    viewport: Vec2,
}

impl TapeConsoleStudioHarnessApp {
    fn new(state: TapeConsoleStudioWorkspaceState, width: f32, height: f32) -> Self {
        Self {
            state,
            viewport: Vec2::new(width, height),
        }
    }
}

impl Application for TapeConsoleStudioHarnessApp {
    type State = TapeConsoleStudioWorkspaceState;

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
        build_tape_console_studio_view(state, self.viewport, builder);
    }
}

#[test]
fn end_to_end_core_planner_bridge_dsp_ui_roundtrip() {
    let mut project = make_test_project();
    let mut workspace_state = TapeConsoleStudioWorkspaceState::showcase_for_theme(DawThemeId::Dark);
    let bridge = TapeConsoleLockFreeBridge::new();

    let mut studio = TapeConsoleStudioState::default();
    let levels = derive_default_track_levels(&project, &studio, VuReferenceLevel::Minus18Dbfs);
    let plan = plan_tape_console_calibration(
        &project,
        &studio,
        Some(&levels),
        VuReferenceLevel::Minus18Dbfs,
        DEFAULT_CALIBRATION_SAMPLE_RATE_HZ,
    );
    apply_calibration_gain_staging(&mut studio, &plan);
    let saved_digest = save_and_verify_tape_console_project(&mut project, &studio)
        .expect("persist studio state in project");
    let loaded = load_or_default_tape_console_project(&project).expect("reload studio state");
    assert_eq!(loaded.compute_deterministic_digest(), saved_digest);

    workspace_state.studio_state = loaded;
    sync_views_from_studio_state(
        &workspace_state.studio_state,
        Some(&plan),
        &mut workspace_state.deck_state,
        &mut workspace_state.rack_state,
    );
    let seed = RenderSeed::new(0x7A9E_C050_2026_0717);
    let gen0 = bridge.publish_studio_state(
        &workspace_state.studio_state,
        Some(&plan),
        f64::from(DEFAULT_CALIBRATION_SAMPLE_RATE_HZ),
        seed,
    );
    assert!(gen0 >= 1);

    let _ = dispatch_deck_action_bridged(
        &project,
        &mut workspace_state.studio_state,
        &mut workspace_state.deck_state,
        &mut workspace_state.rack_state,
        &bridge,
        &TapeTransportDeckAction::SetFormula(TapeFormulaVm::Formula900),
        Some(&levels),
    );
    assert_eq!(
        workspace_state.studio_state.tape_formula,
        TapeFormula::Formula900
    );

    let _ = dispatch_deck_action_bridged(
        &project,
        &mut workspace_state.studio_state,
        &mut workspace_state.deck_state,
        &mut workspace_state.rack_state,
        &bridge,
        &TapeTransportDeckAction::SetSpeed(UiTapeSpeedIps::Ips30),
        Some(&levels),
    );
    assert_eq!(workspace_state.studio_state.tape_speed, TapeSpeedIps::Ips30);

    let _ = dispatch_rack_action_bridged(
        &project,
        &mut workspace_state.studio_state,
        &mut workspace_state.deck_state,
        &mut workspace_state.rack_state,
        &bridge,
        &ConsoleBusRackAction::SelectTopology(ConsoleTopologyKind::AmericanDiscrete),
        Some(&levels),
    );
    assert_eq!(
        workspace_state.studio_state.console_topology,
        ConsoleTopology::AmericanDiscrete
    );

    let initial_cfg = build_dsp_config_from_studio_state(
        &workspace_state.studio_state,
        Some(&plan),
        f64::from(DEFAULT_CALIBRATION_SAMPLE_RATE_HZ),
        seed,
    );
    let mut dsp = TapeConsoleStudioProcessor::new(initial_cfg).expect("create dsp processor");
    assert!(bridge.apply_pending_params_rt(&mut dsp));

    let mut buf_l = [0.0_f32; BLOCK_FRAMES];
    let mut buf_r = [0.0_f32; BLOCK_FRAMES];
    for i in 0..BLOCK_FRAMES {
        let t = i as f32 / 48_000.0;
        buf_l[i] = 0.4 * (2.0 * std::f32::consts::PI * 440.0 * t).sin();
        buf_r[i] = 0.35 * (2.0 * std::f32::consts::PI * 660.0 * t).cos();
    }
    dsp.process_block_in_place(&mut buf_l, &mut buf_r)
        .expect("process tape console dsp block");
    let telemetry = dsp.telemetry();
    bridge.push_dsp_telemetry_rt(&telemetry);
    assert!(bridge.telemetry_generation() >= 1);

    let snapped = bridge.pull_ui_telemetry();
    assert!(snapped.vu_left_db.is_finite());
    assert!(snapped.vu_right_db.is_finite());

    feed_telemetry_to_studio_views(
        &snapped,
        Some(&plan),
        &mut workspace_state.deck_state,
        &mut workspace_state.rack_state,
        0.016,
    );
    assert!(workspace_state.deck_state.input_drive_db.is_finite());
}

#[test]
fn shell_workspace_tab_registration_and_primitive_budget_gate() {
    let mut ws = WorkspaceViewState::default();
    assert!(!ws.layout.tape_console_drawer_active);
    ws.layout.select_tape_console_tab();
    assert!(ws.layout.tape_console_drawer_active);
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
    assert!(summary.tape_console_drawer_active);
    assert_eq!(summary.active_drawer_tab, "tape_console_studio");

    let viewport = Vec2::new(1600.0, 860.0);
    for theme_id in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        let state = TapeConsoleStudioWorkspaceState::showcase_for_theme(theme_id);
        let stats = measure_tape_console_studio_render_stats(&state, viewport, theme_id);
        assert!(stats.total_primitives > 0);
        assert!(
            stats.total_primitives <= TAPE_CONSOLE_STUDIO_COMBINED_MAX_PRIMITIVES,
            "theme {:?} exceeded 2350 combined budget: {}",
            theme_id,
            stats.total_primitives
        );
        assert!(stats.total_primitives <= TAPE_CONSOLE_STUDIO_HARD_CEILING_PRIMITIVES);
    }
}

#[test]
fn offscreen_render_four_themes_visual_acceptance() {
    let capture_dir = std::env::var_os("TAPE_CONSOLE_STUDIO_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create tape console studio capture dir");
    }

    let width = 1600_u32;
    let height = 860_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let cases = [
        ("tape_console_studio_dark_1600x860", DawThemeId::Dark),
        ("tape_console_studio_light_1600x860", DawThemeId::Light),
        (
            "tape_console_studio_warm_analog_1600x860",
            DawThemeId::WarmAnalog,
        ),
        (
            "tape_console_studio_high_contrast_1600x860",
            DawThemeId::HighContrast,
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id) in cases {
        let state = TapeConsoleStudioWorkspaceState::showcase_for_theme(theme_id);
        let app = TapeConsoleStudioHarnessApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render tape console studio composite workspace");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_TAPE_CONSOLE_STUDIO_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_TAPE_CONSOLE_STUDIO_HEADER)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_TAPE_CONSOLE_STUDIO_BODY)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save tape console studio png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.05);
    }
}

#[test]
fn source_hygiene_guard_for_w2_tape_console_files() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root");

    let prod_files = [
        "crates/unbound-daw-core/src/tape_console_studio_bridge/mod.rs",
        "crates/unbound-daw-dsp/src/registry/fx_tape_console.rs",
        "crates/unbound-daw-dsp/src/nodes/tape_console_adapter.rs",
        "crates/unbound-daw/src/bridge/tape_console_bridge.rs",
        "crates/unbound-daw/src/views/tape_console_studio_ui/mod.rs",
    ];

    let forbidden_comment = ["/", "/"].concat();
    let forbidden_block = ["/", "*"].concat();
    let forbidden_unsafe = ["un", "safe"].concat();
    let forbidden_hashmap = ["Hash", "Map"].concat();
    let forbidden_hashset = ["Hash", "Set"].concat();
    let forbidden_unwrap = [".un", "wrap("].concat();
    let forbidden_expect = [".ex", "pect("].concat();
    let forbidden_panic = ["pa", "nic!("].concat();
    let forbidden_rgba = ["Draw2dColor::", "Rgba"].concat();

    for rel in prod_files {
        let full_path = workspace_root.join(rel);
        let src = fs::read_to_string(&full_path).expect("read w2 source file");
        assert!(
            !src.contains(&forbidden_comment),
            "line comment found in {rel}"
        );
        assert!(
            !src.contains(&forbidden_block),
            "block comment found in {rel}"
        );
        assert!(!src.contains(&forbidden_unsafe), "unsafe found in {rel}");
        assert!(!src.contains(&forbidden_hashmap), "HashMap found in {rel}");
        assert!(!src.contains(&forbidden_hashset), "HashSet found in {rel}");
        assert!(!src.contains(&forbidden_unwrap), "unwrap found in {rel}");
        assert!(!src.contains(&forbidden_expect), "expect found in {rel}");
        assert!(!src.contains(&forbidden_panic), "panic found in {rel}");
        assert!(!src.contains(&forbidden_rgba), "hardcoded Rgba in {rel}");
    }
}
