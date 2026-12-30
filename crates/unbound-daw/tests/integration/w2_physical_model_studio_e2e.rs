use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, Rect, Vec2, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::bridge::ShellEngineBridge;
use unbound_daw::bridge::UiEngineBridge;
use unbound_daw::bridge::physical_model_bridge::{
    PhysicalModelLockFreeBridge, dispatch_exciter_action_bridged,
    dispatch_resonator_action_bridged, feed_telemetry_to_resonator_view,
    load_factory_preset_bridged,
};
use unbound_daw::control::inspect::ControlInspectSummary;
use unbound_daw::views::WorkspaceViewState;
use unbound_daw::views::physical_exciter_panel_ui::{
    AcousticBodyKind as UiAcousticBodyKind, PhysicalExciterPanelAction,
    UI_COPY_CATALOG as EXCITER_UI_COPY_CATALOG,
};
use unbound_daw::views::physical_model_studio_ui::{
    KEY_PHYSICAL_MODEL_STUDIO_BODY, KEY_PHYSICAL_MODEL_STUDIO_HEADER,
    KEY_PHYSICAL_MODEL_STUDIO_ROOT, PHYSICAL_MODEL_STUDIO_COMBINED_MAX_PRIMITIVES,
    PHYSICAL_MODEL_STUDIO_HARD_CEILING_PRIMITIVES, PhysicalModelStudioWorkspaceState,
    UI_COPY_CATALOG as STUDIO_UI_COPY_CATALOG, build_physical_model_studio_view,
    measure_physical_model_studio_render_stats,
};
use unbound_daw::views::physical_resonator_ui::{
    PhysicalResonatorUiAction, ResonatorGeometryKind, UI_COPY_CATALOG as RESONATOR_UI_COPY_CATALOG,
};
use unbound_daw::views::studio_theme::DawThemeId;
use unbound_daw_core::NonEmptyString;
use unbound_daw_core::model::Project;
use unbound_daw_core::physical_model_patch::{
    FACTORY_PRESET_COUNT, PHYSICAL_MODELING_EXTRA_KEY, factory_physical_presets,
};
use unbound_daw_core::physical_model_studio_bridge::{
    DEFAULT_PHYSICAL_TRACK_KEY, load_track_physical_patch, physical_modeling_health_check,
};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_daw_dsp::nodes::physical_model_studio::PhysicalModelStudioProcessor;
use unbound_daw_dsp::{BLOCK_FRAMES, RenderSeed};

fn make_test_project() -> Project {
    let name = NonEmptyString::new("PhysModW2E2E").expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

struct PhysicalModelStudioHarnessApp {
    state: PhysicalModelStudioWorkspaceState,
    viewport: Vec2,
}

impl PhysicalModelStudioHarnessApp {
    fn new(state: PhysicalModelStudioWorkspaceState, width: f32, height: f32) -> Self {
        Self {
            state,
            viewport: Vec2::new(width, height),
        }
    }
}

impl Application for PhysicalModelStudioHarnessApp {
    type State = PhysicalModelStudioWorkspaceState;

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
        build_physical_model_studio_view(state, self.viewport, builder);
    }
}

#[test]
fn end_to_end_core_bridge_dsp_ui_twelve_presets_roundtrip() {
    let mut project = make_test_project();
    let mut workspace_state =
        PhysicalModelStudioWorkspaceState::showcase_for_theme(DawThemeId::Dark);
    let bridge = PhysicalModelLockFreeBridge::new();
    let presets = factory_physical_presets();
    assert_eq!(presets.len(), FACTORY_PRESET_COUNT);

    let seed = RenderSeed::new(0x5048_5953_4D4F_4401);
    for preset in &presets {
        let loaded = load_factory_preset_bridged(
            &mut project,
            DEFAULT_PHYSICAL_TRACK_KEY,
            &preset.id,
            &mut workspace_state.core_patch,
            &mut workspace_state.resonator_state,
            &mut workspace_state.exciter_state,
            &bridge,
        )
        .expect("load factory preset bridged");
        assert_eq!(loaded.id, preset.id);
        assert_eq!(workspace_state.exciter_state.selected_preset_id, preset.id);
        assert_eq!(workspace_state.exciter_state.patch.name_zh, preset.name_zh);

        let restored = load_track_physical_patch(&project, DEFAULT_PHYSICAL_TRACK_KEY)
            .expect("reload persisted track physical patch");
        assert_eq!(restored.canonical_hash_hex(), loaded.canonical_hash_hex());

        let mut rt_dsp = PhysicalModelStudioProcessor::new(48_000.0, seed);
        assert!(bridge.apply_pending_params_rt(&mut rt_dsp));
        rt_dsp.note_on(60, 108);

        let mut off_dsp = PhysicalModelStudioProcessor::from_core_patch(48_000.0, seed, &loaded);
        off_dsp.note_on(60, 108);

        let mut rt_l = [0.0_f32; BLOCK_FRAMES];
        let mut rt_r = [0.0_f32; BLOCK_FRAMES];
        let tel = rt_dsp.process_block_f32(&mut rt_l, &mut rt_r);
        bridge.push_dsp_telemetry_rt(&tel);
        let snapped = bridge.pull_ui_telemetry();
        feed_telemetry_to_resonator_view(&snapped, &mut workspace_state.resonator_state);

        let mut off_l = [0.0_f32; BLOCK_FRAMES];
        let mut off_r = [0.0_f32; BLOCK_FRAMES];
        let _ = off_dsp.process_block_f32(&mut off_l, &mut off_r);

        for i in 0..BLOCK_FRAMES {
            assert!(rt_l[i].is_finite() && rt_r[i].is_finite());
            assert!(off_l[i].is_finite() && off_r[i].is_finite());
        }
    }

    assert!(
        project
            .extra_fields
            .contains_key(PHYSICAL_MODELING_EXTRA_KEY)
    );
    let health = physical_modeling_health_check(&project);
    assert!(health.valid);
    assert_eq!(health.factory_preset_count, FACTORY_PRESET_COUNT);

    let hash_after_w4 = dispatch_resonator_action_bridged(
        &mut project,
        DEFAULT_PHYSICAL_TRACK_KEY,
        &mut workspace_state.core_patch,
        &mut workspace_state.resonator_state,
        &mut workspace_state.exciter_state,
        &bridge,
        &PhysicalResonatorUiAction::SelectGeometry(ResonatorGeometryKind::ModalBar),
    )
    .expect("dispatch W4 geometry action");
    assert_eq!(hash_after_w4.len(), 64);
    assert_eq!(
        workspace_state.resonator_state.geometry,
        ResonatorGeometryKind::ModalBar
    );

    let hash_after_w5 = dispatch_exciter_action_bridged(
        &mut project,
        DEFAULT_PHYSICAL_TRACK_KEY,
        &mut workspace_state.core_patch,
        &mut workspace_state.resonator_state,
        &mut workspace_state.exciter_state,
        &bridge,
        &PhysicalExciterPanelAction::SelectBodyKind(UiAcousticBodyKind::BronzeShell),
    )
    .expect("dispatch W5 body action");
    assert_eq!(hash_after_w5.len(), 64);
    assert_eq!(
        workspace_state.exciter_state.patch.body.kind,
        UiAcousticBodyKind::BronzeShell
    );
}

#[test]
fn shell_workspace_tab_registration_and_primitive_budget_gate() {
    let mut ws = WorkspaceViewState::default();
    assert!(!ws.layout.physical_model_drawer_active);
    ws.layout.select_physical_model_tab();
    assert!(ws.layout.physical_model_drawer_active);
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
    assert!(summary.physical_model_drawer_active);
    assert_eq!(summary.active_drawer_tab, "physical_model_studio");

    let viewport = Vec2::new(1600.0, 860.0);
    for theme_id in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        let state = PhysicalModelStudioWorkspaceState::showcase_for_theme(theme_id);
        let stats = measure_physical_model_studio_render_stats(&state, viewport, theme_id);
        assert!(stats.total_primitives > 0);
        assert!(
            stats.total_primitives <= PHYSICAL_MODEL_STUDIO_COMBINED_MAX_PRIMITIVES,
            "theme {:?} exceeded 2350 combined budget: {}",
            theme_id,
            stats.total_primitives
        );
        assert!(stats.total_primitives <= PHYSICAL_MODEL_STUDIO_HARD_CEILING_PRIMITIVES);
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
        RESONATOR_UI_COPY_CATALOG,
        EXCITER_UI_COPY_CATALOG,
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
    let capture_dir = std::env::var_os("PHYSICAL_MODEL_STUDIO_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create physical model studio capture dir");
    }

    let width = 1600_u32;
    let height = 860_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let cases = [
        ("physical_model_studio_dark_1600x860", DawThemeId::Dark),
        ("physical_model_studio_light_1600x860", DawThemeId::Light),
        (
            "physical_model_studio_warm_analog_1600x860",
            DawThemeId::WarmAnalog,
        ),
        (
            "physical_model_studio_high_contrast_1600x860",
            DawThemeId::HighContrast,
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id) in cases {
        let state = PhysicalModelStudioWorkspaceState::showcase_for_theme(theme_id);
        let app = PhysicalModelStudioHarnessApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render physical model studio composite workspace");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_PHYSICAL_MODEL_STUDIO_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_PHYSICAL_MODEL_STUDIO_HEADER)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_PHYSICAL_MODEL_STUDIO_BODY)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save physical model studio png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.05);
    }
}

#[test]
fn source_hygiene_guard_for_w2_physical_model_files() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root");

    let prod_files = [
        "crates/unbound-daw-core/src/physical_model_studio_bridge/mod.rs",
        "crates/unbound-daw-dsp/src/registry/synth_physical_model_studio.rs",
        "crates/unbound-daw-dsp/src/nodes/physical_model_studio.rs",
        "crates/unbound-daw/src/bridge/physical_model_bridge.rs",
        "crates/unbound-daw/src/views/physical_model_studio_ui/mod.rs",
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
    let forbidden_rgba = ["Draw2dColor::", "Rgba"].concat();
    let forbidden_rgba8 = ["Rgba8::", "new"].concat();

    for rel in prod_files {
        let full_path = workspace_root.join(rel);
        let src = fs::read_to_string(&full_path).expect("read w2 physical model source file");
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
        assert!(
            !src.contains(&forbidden_rgba8),
            "hardcoded Rgba8::new in {rel}"
        );
    }
}
