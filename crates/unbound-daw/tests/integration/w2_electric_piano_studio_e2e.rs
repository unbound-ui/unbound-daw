use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, Rect, Vec2, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::bridge::ShellEngineBridge;
use unbound_daw::bridge::UiEngineBridge;
use unbound_daw::bridge::electric_piano_studio_bridge::{
    ElectricPianoLockFreeBridge, apply_telemetry_to_canvas, dispatch_canvas_intent_to_core,
    dispatch_console_intent_to_core, persist_studio_state_and_publish, sync_views_from_core_state,
};
use unbound_daw::control::inspect::ControlInspectSummary;
use unbound_daw::views::WorkspaceViewState;
use unbound_daw::views::electric_piano_studio_ui::{
    EPNO_STUDIO_COMBINED_MAX_PRIMITIVES, EPNO_STUDIO_HARD_CEILING_PRIMITIVES,
    ElectricPianoStudioWorkspaceState, KEY_ELECTRIC_PIANO_STUDIO_BODY,
    KEY_ELECTRIC_PIANO_STUDIO_HEADER, KEY_ELECTRIC_PIANO_STUDIO_ROOT,
    UI_COPY_CATALOG as STUDIO_UI_COPY_CATALOG, build_electric_piano_studio_view,
    measure_electric_piano_studio_render_stats,
};
use unbound_daw::views::epno_pickup_action_canvas_ui::EpnoCanvasIntent;
use unbound_daw::views::epno_pickup_action_canvas_ui::copy::UI_COPY_CATALOG as CANVAS_UI_COPY_CATALOG;
use unbound_daw::views::epno_voicing_console_ui::copy::UI_COPY_CATALOG as CONSOLE_UI_COPY_CATALOG;
use unbound_daw::views::epno_voicing_console_ui::{EpnoConsoleIntent, EpnoTremoloMode};
use unbound_daw::views::studio_theme::DawThemeId;
use unbound_daw_core::NonEmptyString;
use unbound_daw_core::electric_piano_model::{EPNO_EXTRA_FIELD_KEY, TremoloMode};
use unbound_daw_core::electric_piano_studio_bridge::{
    EPNO_BRIDGE_COMMERCIAL_PRESET_COUNT, apply_commercial_preset_to_state, commercial_preset_bank,
    electric_piano_health_check, load_project_electric_piano_state,
};
use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_daw_dsp::nodes::electric_piano_studio::ElectricPianoStudioProcessor;
use unbound_daw_dsp::{BLOCK_FRAMES, RenderSeed};

fn make_test_project() -> Project {
    let name = NonEmptyString::new("ElectricPianoW2E2E").expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

struct ElectricPianoStudioHarnessApp {
    state: ElectricPianoStudioWorkspaceState,
    viewport: Vec2,
}

impl ElectricPianoStudioHarnessApp {
    fn new(state: ElectricPianoStudioWorkspaceState, width: f32, height: f32) -> Self {
        Self {
            state,
            viewport: Vec2::new(width, height),
        }
    }
}

impl Application for ElectricPianoStudioHarnessApp {
    type State = ElectricPianoStudioWorkspaceState;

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
        build_electric_piano_studio_view(state, self.viewport, builder);
    }
}

#[test]
fn end_to_end_core_planner_bridge_dsp_ui_roundtrip() {
    let mut project = make_test_project();
    let mut workspace_state =
        ElectricPianoStudioWorkspaceState::showcase_for_theme(DawThemeId::Dark);
    let bridge = ElectricPianoLockFreeBridge::new();
    let presets = commercial_preset_bank();
    assert_eq!(presets.len(), EPNO_BRIDGE_COMMERCIAL_PRESET_COUNT);

    let seed = RenderSeed::new(0x4550_4E4F_5732_0909);
    for preset in presets.iter().step_by(4) {
        let applied = apply_commercial_preset_to_state(&mut workspace_state.core_state, preset.id)
            .expect("apply preset");
        assert_eq!(applied.id, preset.id);
        sync_views_from_core_state(
            &workspace_state.core_state,
            &mut workspace_state.canvas_state,
            &mut workspace_state.console_state,
        );

        let checksum = persist_studio_state_and_publish(
            &mut project,
            &workspace_state.core_state,
            workspace_state.console_state.active().sustain_pedal_down,
            &bridge,
        )
        .expect("persist and publish");
        assert_ne!(checksum, 0);

        let restored = load_project_electric_piano_state(&project)
            .expect("reload")
            .expect("must exist");
        assert_eq!(restored, workspace_state.core_state);

        let mut rt_dsp = ElectricPianoStudioProcessor::from_studio_state(48_000.0, seed, &restored);
        assert!(bridge.apply_pending_params_rt(&mut rt_dsp));
        rt_dsp.note_on(60, 114);

        let mut off_dsp =
            ElectricPianoStudioProcessor::from_studio_state(48_000.0, seed, &restored);
        off_dsp.set_sustain_pedal(workspace_state.console_state.active().sustain_pedal_down);
        off_dsp.note_on(60, 114);

        let mut rt_l = [0.0_f32; BLOCK_FRAMES];
        let mut rt_r = [0.0_f32; BLOCK_FRAMES];
        let tel = rt_dsp.process_block_f32(&mut rt_l, &mut rt_r);
        let _ = bridge.publish_telemetry_rt(&tel);
        let snapped = bridge.read_telemetry();
        apply_telemetry_to_canvas(&snapped, &mut workspace_state.canvas_state);

        let mut off_l = [0.0_f32; BLOCK_FRAMES];
        let mut off_r = [0.0_f32; BLOCK_FRAMES];
        let _ = off_dsp.render_offline_f32(BLOCK_FRAMES, &mut off_l, &mut off_r);

        let mut max_diff = 0.0_f32;
        for i in 0..BLOCK_FRAMES {
            assert!(rt_l[i].is_finite() && rt_r[i].is_finite());
            assert!(off_l[i].is_finite() && off_r[i].is_finite());
            max_diff = max_diff
                .max((rt_l[i] - off_l[i]).abs())
                .max((rt_r[i] - off_r[i]).abs());
        }
        assert!(max_diff <= 1e-6);
    }

    assert!(project.extra_fields.contains_key(EPNO_EXTRA_FIELD_KEY));
    let health = electric_piano_health_check(&project);
    assert!(health.present_in_project);
    assert!(health.valid);
    assert_eq!(health.commercial_preset_count, 24);

    dispatch_canvas_intent_to_core(
        &mut workspace_state.core_state,
        &mut workspace_state.canvas_state,
        &mut workspace_state.console_state,
        EpnoCanvasIntent::DragPickupCrosshair {
            horizontal_offset: 0.42,
            vertical_distance: 0.24,
        },
    );
    assert!(
        (workspace_state
            .core_state
            .active_engine()
            .pickup
            .horizontal_offset
            - 0.42)
            .abs()
            < 1e-5
    );
    assert!(
        (workspace_state
            .core_state
            .active_engine()
            .pickup
            .vertical_distance
            - 0.24)
            .abs()
            < 1e-5
    );

    dispatch_console_intent_to_core(
        &mut workspace_state.core_state,
        &mut workspace_state.canvas_state,
        &mut workspace_state.console_state,
        EpnoConsoleIntent::SelectTremoloMode(EpnoTremoloMode::HarmonicTremolo),
    );
    assert_eq!(
        workspace_state
            .core_state
            .active_engine()
            .preamp
            .tremolo_mode,
        TremoloMode::HarmonicTremolo
    );
}

#[test]
fn shell_workspace_tab_registration_and_primitive_budget_gate() {
    let mut ws = WorkspaceViewState::default();
    assert!(!ws.layout.electric_piano_studio_drawer_active);
    ws.layout.select_electric_piano_studio_tab();
    assert!(ws.layout.electric_piano_studio_drawer_active);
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
    assert!(summary.electric_piano_studio_drawer_active);
    assert_eq!(summary.active_drawer_tab, "electric_piano_studio");

    let viewport = Vec2::new(1440.0, 1020.0);
    for theme_id in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        let state = ElectricPianoStudioWorkspaceState::showcase_for_theme(theme_id);
        let stats = measure_electric_piano_studio_render_stats(&state, viewport, theme_id);
        assert!(stats.total_primitives > 0);
        assert!(
            stats.total_primitives <= EPNO_STUDIO_COMBINED_MAX_PRIMITIVES,
            "theme {:?} exceeded 2350 combined budget: {}",
            theme_id,
            stats.total_primitives
        );
        assert!(stats.total_primitives <= EPNO_STUDIO_HARD_CEILING_PRIMITIVES);
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    let forbidden = [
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
    let capture_dir = std::env::var_os("EPNO_STUDIO_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create electric piano studio capture dir");
    }

    let width = 1440_u32;
    let height = 1020_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let cases = [
        ("electric_piano_studio_dark_1440x1020", DawThemeId::Dark),
        ("electric_piano_studio_light_1440x1020", DawThemeId::Light),
        (
            "electric_piano_studio_warm_analog_1440x1020",
            DawThemeId::WarmAnalog,
        ),
        (
            "electric_piano_studio_high_contrast_1440x1020",
            DawThemeId::HighContrast,
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id) in cases {
        let state = ElectricPianoStudioWorkspaceState::showcase_for_theme(theme_id);
        let app = ElectricPianoStudioHarnessApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render electric piano studio composite workspace");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_ELECTRIC_PIANO_STUDIO_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_ELECTRIC_PIANO_STUDIO_HEADER)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_ELECTRIC_PIANO_STUDIO_BODY)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save electric piano studio png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.05);
    }
}

#[test]
fn source_hygiene_guard_for_w2_electric_piano_files() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root");

    let prod_files = [
        "crates/unbound-daw-core/src/electric_piano_studio_bridge/mod.rs",
        "crates/unbound-daw-dsp/src/registry/synth_electric_piano_studio.rs",
        "crates/unbound-daw-dsp/src/nodes/electric_piano_studio.rs",
        "crates/unbound-daw/src/bridge/electric_piano_studio_bridge.rs",
        "crates/unbound-daw/src/views/electric_piano_studio_ui/mod.rs",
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
    let forbidden_unimpl = ["unimple", "mented!("].concat();
    let forbidden_rgba = ["Draw2dColor::", "Rgba"].concat();
    let forbidden_rgba8 = ["Rgba8::", "new"].concat();

    for rel in prod_files {
        let full_path = workspace_root.join(rel);
        let src = fs::read_to_string(&full_path).expect("read w2 electric piano source file");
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
            !src.contains(&forbidden_unimpl),
            "unimplemented found in {rel}"
        );
        assert!(!src.contains(&forbidden_rgba), "hardcoded Rgba in {rel}");
        assert!(
            !src.contains(&forbidden_rgba8),
            "hardcoded Rgba8::new in {rel}"
        );
    }
}
