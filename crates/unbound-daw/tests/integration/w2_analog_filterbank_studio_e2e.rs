use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, Rect, Vec2, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::bridge::analog_filterbank_studio_bridge::{
    AnalogFilterbankLockFreeBridge, dispatch_canvas_action_bridged,
    dispatch_console_action_bridged, feed_meter_snapshot_to_canvas,
};
use unbound_daw::bridge::{ShellEngineBridge, UiEngineBridge};
use unbound_daw::control::inspect::ControlInspectSummary;
use unbound_daw::views::WorkspaceViewState;
use unbound_daw::views::analog_filter_mod_console_ui::copy::UI_COPY_CATALOG as CONSOLE_UI_COPY_CATALOG;
use unbound_daw::views::analog_filter_mod_console_ui::{
    AnalogFilterConsoleAction, ConsoleAbSlot, ConsoleCircuitKind, ConsoleKnobId, ConsoleRoutingKind,
};
use unbound_daw::views::analog_filter_response_canvas_ui::AnalogFilterCanvasAction;
use unbound_daw::views::analog_filter_response_canvas_ui::copy::UI_COPY_CATALOG as CANVAS_UI_COPY_CATALOG;
use unbound_daw::views::analog_filterbank_studio_ui::{
    ANAFILT_STUDIO_COMBINED_MAX_PRIMITIVES, ANAFILT_STUDIO_HARD_CEILING_PRIMITIVES,
    AnalogFilterbankStudioWorkspaceState, KEY_ANAFILT_STUDIO_BODY, KEY_ANAFILT_STUDIO_HEADER,
    KEY_ANAFILT_STUDIO_ROOT, UI_COPY_CATALOG as STUDIO_UI_COPY_CATALOG,
    build_analog_filterbank_studio_view, measure_analog_filterbank_studio_render_stats,
};
use unbound_daw::views::studio_theme::DawThemeId;
use unbound_daw_core::NonEmptyString;
use unbound_daw_core::analog_filterbank_model::{
    ANAFILT_EXTRA_FIELD_KEY, AbSlot, FilterCircuitModel, FilterRoutingTopology,
};
use unbound_daw_core::analog_filterbank_studio_bridge::{
    analog_filterbank_health_check, evaluate_studio_response_128,
    load_project_analog_filterbank_state, save_project_analog_filterbank_state,
};
use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_daw_dsp::BLOCK_FRAMES;
use unbound_daw_dsp::nodes::analog_filterbank_studio::AnalogFilterbankStudioProcessor;

fn make_test_project() -> Project {
    let name = NonEmptyString::new("AnalogFilterbankStudioW2E2E").expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(126_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

fn make_stereo_saw(frames: usize, freq_hz: f32, amp: f32) -> (Vec<f32>, Vec<f32>) {
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    for i in 0..frames {
        let t = i as f32 / 48_000.0;
        let saw = ((t * freq_hz).fract() * 2.0 - 1.0) * amp;
        left.push(saw);
        right.push(saw * 0.94);
    }
    (left, right)
}

struct AnalogFilterbankStudioHarnessApp {
    state: AnalogFilterbankStudioWorkspaceState,
    viewport: Vec2,
}

impl AnalogFilterbankStudioHarnessApp {
    fn new(state: AnalogFilterbankStudioWorkspaceState, width: f32, height: f32) -> Self {
        Self {
            state,
            viewport: Vec2::new(width, height),
        }
    }
}

impl Application for AnalogFilterbankStudioHarnessApp {
    type State = AnalogFilterbankStudioWorkspaceState;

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
        let _ = build_analog_filterbank_studio_view(state, self.viewport, builder);
    }
}

#[test]
fn end_to_end_core_planner_bridge_dsp_ui_roundtrip() {
    let mut project = make_test_project();
    let mut ws = AnalogFilterbankStudioWorkspaceState::showcase_for_theme(DawThemeId::Dark);
    let bridge = AnalogFilterbankLockFreeBridge::new();

    let cs0 = save_project_analog_filterbank_state(&mut project, &ws.core_state)
        .expect("persist analog filterbank state");
    assert_ne!(cs0, 0);
    assert!(project.extra_fields.contains_key(ANAFILT_EXTRA_FIELD_KEY));

    let reloaded = load_project_analog_filterbank_state(&project)
        .expect("reload analog filterbank state")
        .expect("present");
    assert_eq!(reloaded, ws.core_state);

    let health = analog_filterbank_health_check(&project);
    assert!(health.valid);
    assert!(health.present_in_project);
    assert_eq!(health.fnv1a_checksum, cs0);

    let plan = evaluate_studio_response_128(&ws.core_state, 48_000.0);
    assert!(plan.combined_mag_db.iter().all(|v| v.is_finite()));

    let cs_drag = dispatch_canvas_action_bridged(
        &mut project,
        &mut ws.core_state,
        &mut ws.canvas_state,
        &mut ws.console_state,
        &bridge,
        AnalogFilterCanvasAction::DragNodeCutoffResonance {
            node_index: 1,
            cutoff_hz: 1_850.0,
            resonance: 0.76,
        },
        48_000.0,
    )
    .expect("dispatch canvas node drag");
    assert_ne!(cs_drag, cs0);
    assert!((ws.console_state.cutoff_hz - 1_850.0).abs() < 1e-2);
    assert!((ws.console_state.resonance - 0.76).abs() < 1e-3);

    let _ = dispatch_canvas_action_bridged(
        &mut project,
        &mut ws.core_state,
        &mut ws.canvas_state,
        &mut ws.console_state,
        &bridge,
        AnalogFilterCanvasAction::SetStepValue {
            step_index: 3,
            value: 0.88,
        },
        48_000.0,
    )
    .expect("dispatch step edit");
    assert!((ws.core_state.active_engine().sequencer.steps[3] - 0.88).abs() < 1e-4);

    let _ = dispatch_console_action_bridged(
        &mut project,
        &mut ws.core_state,
        &mut ws.canvas_state,
        &mut ws.console_state,
        &bridge,
        AnalogFilterConsoleAction::SelectCircuit(ConsoleCircuitKind::TripleFormantVowel),
        48_000.0,
    )
    .expect("dispatch circuit switch");
    assert_eq!(
        ws.core_state.active_engine().nodes[1].circuit,
        FilterCircuitModel::TripleFormantVowel
    );

    let _ = dispatch_console_action_bridged(
        &mut project,
        &mut ws.core_state,
        &mut ws.canvas_state,
        &mut ws.console_state,
        &bridge,
        AnalogFilterConsoleAction::SelectRouting(ConsoleRoutingKind::MidSideMatrix),
        48_000.0,
    )
    .expect("dispatch routing switch");
    assert_eq!(
        ws.core_state.active_engine().routing,
        FilterRoutingTopology::MidSideMatrix
    );

    let _ = dispatch_console_action_bridged(
        &mut project,
        &mut ws.core_state,
        &mut ws.canvas_state,
        &mut ws.console_state,
        &bridge,
        AnalogFilterConsoleAction::SwitchAbSlot(ConsoleAbSlot::SlotB),
        48_000.0,
    )
    .expect("dispatch ab slot switch");
    assert_eq!(ws.core_state.active_slot, AbSlot::SlotB);

    let _ = dispatch_console_action_bridged(
        &mut project,
        &mut ws.core_state,
        &mut ws.canvas_state,
        &mut ws.console_state,
        &bridge,
        AnalogFilterConsoleAction::AdjustKnob {
            knob: ConsoleKnobId::DryWetMix,
            normalized: 0.75,
        },
        48_000.0,
    )
    .expect("dispatch dry wet knob");
    assert!((ws.core_state.active_engine().dry_wet_mix - 0.75).abs() < 1e-3);
    assert!(bridge.param_revision() >= 6);

    let mut proc =
        AnalogFilterbankStudioProcessor::from_core_state(48_000.0, &ws.core_state, 126.0);
    let (in_l, in_r) = make_stereo_saw(BLOCK_FRAMES * 8, 180.0, 0.6);
    let mut out_l = vec![0.0_f32; BLOCK_FRAMES * 8];
    let mut out_r = vec![0.0_f32; BLOCK_FRAMES * 8];
    for block in 0..8 {
        let start = block * BLOCK_FRAMES;
        let end = start + BLOCK_FRAMES;
        proc.process_range_f32(&in_l, &in_r, &mut out_l, &mut out_r, start, end);
        let snap = proc.meter_snapshot();
        bridge.publish_meter_rt(&snap);
        feed_meter_snapshot_to_canvas(&snap, &mut ws.canvas_state);
    }
    assert_eq!(bridge.telemetry_sequence(), 8);
    assert!(
        ws.canvas_state
            .combined_response_db
            .iter()
            .all(|v| v.is_finite())
    );
    assert!(ws.canvas_state.input_peak_l > 0.1);
}

#[test]
fn shell_drawer_tab_inspect_and_four_theme_primitive_budget() {
    let mut ws = WorkspaceViewState::default();
    ws.layout.select_analog_filterbank_studio_tab();
    assert!(ws.layout.analog_filterbank_studio_drawer_active);
    assert!(ws.layout.bottom_drawer_open);

    let bridge = ShellEngineBridge::new().expect("create shell engine bridge");
    let snapshot = bridge.snapshot();
    let telemetry = bridge.workspace_telemetry();
    let collab = bridge.collab_status();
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
    assert!(summary.analog_filterbank_studio_drawer_active);
    assert_eq!(summary.active_drawer_tab, "analog_filterbank_studio");

    let viewport = Vec2::new(1280.0, 1040.0);
    for theme_id in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        let state = AnalogFilterbankStudioWorkspaceState::showcase_for_theme(theme_id);
        let stats = measure_analog_filterbank_studio_render_stats(&state, viewport, theme_id);
        assert!(stats.total_primitives > 0);
        assert!(
            stats.total_primitives <= ANAFILT_STUDIO_COMBINED_MAX_PRIMITIVES,
            "theme {:?} exceeded 2350 combined budget: {}",
            theme_id,
            stats.total_primitives
        );
        assert!(stats.total_primitives <= ANAFILT_STUDIO_HARD_CEILING_PRIMITIVES);
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    let forbidden = [
        "ANAFILT",
        "Wave-1",
        "Wave-2",
        "RFC",
        "DSP",
        "JSON",
        "API",
        "TODO",
        "FIXME",
        "W4",
        "W5",
        "M12",
        "ZDF",
        "SVF",
        "ADAA",
        "LFO",
        "MS20",
        "SEM",
        "Moog",
        "Draw2d",
        "Rgba",
        "NaN",
        "extra_fields",
        "struct",
        "enum",
    ];
    let catalogs: [&[&str]; 3] = [
        STUDIO_UI_COPY_CATALOG,
        CANVAS_UI_COPY_CATALOG,
        CONSOLE_UI_COPY_CATALOG,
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
    let capture_dir = std::env::var_os("ANAFILT_STUDIO_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create analog filterbank studio capture dir");
    }

    let width = 1280_u32;
    let height = 1040_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let cases = [
        ("analog_filterbank_studio_dark_1280x1040", DawThemeId::Dark),
        (
            "analog_filterbank_studio_light_1280x1040",
            DawThemeId::Light,
        ),
        (
            "analog_filterbank_studio_warm_analog_1280x1040",
            DawThemeId::WarmAnalog,
        ),
        (
            "analog_filterbank_studio_high_contrast_1280x1040",
            DawThemeId::HighContrast,
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id) in cases {
        let state = AnalogFilterbankStudioWorkspaceState::showcase_for_theme(theme_id);
        let app = AnalogFilterbankStudioHarnessApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render analog filterbank studio composite workspace");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_ANAFILT_STUDIO_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_ANAFILT_STUDIO_HEADER)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_ANAFILT_STUDIO_BODY)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save analog filterbank studio png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.05);
    }
}

#[test]
fn source_hygiene_guard_for_w2_anafilt_files() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root");

    let prod_files = [
        "crates/unbound-daw-core/src/analog_filterbank_studio_bridge/mod.rs",
        "crates/unbound-daw-dsp/src/registry/fx_analog_filterbank_studio.rs",
        "crates/unbound-daw-dsp/src/nodes/analog_filterbank_studio.rs",
        "crates/unbound-daw-audio/src/analog_filterbank_rt.rs",
        "crates/unbound-daw/src/bridge/analog_filterbank_studio_bridge.rs",
        "crates/unbound-daw/src/views/analog_filterbank_studio_ui/mod.rs",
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
        let src = fs::read_to_string(&full_path).expect("read w2 analog filterbank source file");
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
