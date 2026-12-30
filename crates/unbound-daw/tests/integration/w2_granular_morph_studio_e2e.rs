use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, Rect, Vec2, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::bridge::granular_morph_bridge::{
    GranularMorphLockFreeBridge, build_dsp_param_block_from_patch, dispatch_canvas_action_bridged,
    dispatch_matrix_action_bridged, feed_telemetry_to_studio_views, load_compiled_bank_into_engine,
    sync_views_from_patch_and_bank,
};
use unbound_daw::bridge::{ShellEngineBridge, UiEngineBridge};
use unbound_daw::control::inspect::ControlInspectSummary;
use unbound_daw::views::WorkspaceViewState;
use unbound_daw::views::granular_mod_matrix_ui::{
    GrainWindowKind as MatrixWindowKind, GranularModMatrixAction,
};
use unbound_daw::views::granular_morph_studio_ui::{
    GRANULAR_MORPH_STUDIO_COMBINED_MAX_PRIMITIVES, GRANULAR_MORPH_STUDIO_HARD_CEILING_PRIMITIVES,
    GranularMorphStudioWorkspaceState, KEY_GRANULAR_MORPH_STUDIO_BODY,
    KEY_GRANULAR_MORPH_STUDIO_HEADER, KEY_GRANULAR_MORPH_STUDIO_ROOT,
    build_granular_morph_studio_view, measure_granular_morph_studio_render_stats,
};
use unbound_daw::views::studio_theme::DawThemeId;
use unbound_daw::views::wavetable_grain_canvas_ui::{
    GrainWindowKindMirror, WavetableGrainCanvasAction,
};
use unbound_daw_core::NonEmptyString;
use unbound_daw_core::granular_morph_studio_bridge::{
    DEFAULT_GRANMORPH_SAMPLE_RATE_HZ, compile_wavetable_bank_from_patch,
    load_or_default_granular_morph_project, save_and_verify_granular_morph_project,
};
use unbound_daw_core::granular_wavetable_model::{GrainWindowKind, GranularMorphPatch};
use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_daw_dsp::granular_morph_dsp::GranularMorphSynthEngine;
use unbound_daw_dsp::{BLOCK_FRAMES, RenderSeed};

fn make_test_project() -> Project {
    let name = NonEmptyString::new("GranMorphW2E2E").expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

struct GranularMorphStudioHarnessApp {
    state: GranularMorphStudioWorkspaceState,
    viewport: Vec2,
}

impl GranularMorphStudioHarnessApp {
    fn new(state: GranularMorphStudioWorkspaceState, width: f32, height: f32) -> Self {
        Self {
            state,
            viewport: Vec2::new(width, height),
        }
    }
}

impl Application for GranularMorphStudioHarnessApp {
    type State = GranularMorphStudioWorkspaceState;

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
        build_granular_morph_studio_view(state, self.viewport, builder);
    }
}

#[test]
fn end_to_end_core_planner_bridge_dsp_ui_roundtrip() {
    let mut project = make_test_project();
    let mut workspace = GranularMorphStudioWorkspaceState::showcase_for_theme(DawThemeId::Dark);
    let bridge = GranularMorphLockFreeBridge::new();

    let mut patch = GranularMorphPatch::default();
    patch.wavetable.morph_position = 0.38;
    patch.grain_cloud.density_hz = 56.0;
    patch.formant.shift_semitones = 2.0;

    let saved_digest = save_and_verify_granular_morph_project(&mut project, &patch)
        .expect("persist granular morph patch in project");
    let loaded = load_or_default_granular_morph_project(&project).expect("reload patch");
    assert_eq!(loaded.content_hash_fnv1a64(), saved_digest);

    let bank = compile_wavetable_bank_from_patch(&loaded, None).expect("compile 256-frame bank");
    workspace.patch = loaded;
    workspace.compiled_bank_hash = bank.bank_hash_fnv1a64;

    sync_views_from_patch_and_bank(
        &workspace.patch,
        Some(&bank),
        &mut workspace.canvas_state,
        &mut workspace.matrix_state,
    );
    let gen0 = bridge.publish_patch(&workspace.patch);
    assert!(gen0 >= 1);

    let gen1 = dispatch_canvas_action_bridged(
        &mut workspace.patch,
        Some(&bank),
        &mut workspace.canvas_state,
        &mut workspace.matrix_state,
        &bridge,
        &WavetableGrainCanvasAction::SetMorphPosition {
            position_norm: 0.72,
        },
    );
    assert!(gen1 > gen0);
    assert!((workspace.patch.wavetable.morph_position - 0.72).abs() < 1e-5);

    let gen2 = dispatch_canvas_action_bridged(
        &mut workspace.patch,
        Some(&bank),
        &mut workspace.canvas_state,
        &mut workspace.matrix_state,
        &bridge,
        &WavetableGrainCanvasAction::SelectWindowKind(GrainWindowKindMirror::Blackman),
    );
    assert!(gen2 > gen1);
    assert_eq!(
        workspace.patch.grain_cloud.window_kind,
        GrainWindowKind::Blackman
    );
    assert_eq!(
        workspace.matrix_state.summary.window_kind,
        MatrixWindowKind::Blackman
    );

    let gen3 = dispatch_matrix_action_bridged(
        &mut workspace.patch,
        Some(&bank),
        &mut workspace.canvas_state,
        &mut workspace.matrix_state,
        &bridge,
        &GranularModMatrixAction::SetMacroValue {
            macro_index: 0,
            value_norm: 0.85,
        },
    );
    assert!(gen3 > gen2);
    assert!((workspace.patch.macro_knobs[0].value - 0.85).abs() < 1e-5);

    let seed = RenderSeed::new(0x4752_414E_2026_0787);
    let mut engine =
        GranularMorphSynthEngine::new(f64::from(DEFAULT_GRANMORPH_SAMPLE_RATE_HZ), seed);
    load_compiled_bank_into_engine(&bank, &mut engine);
    engine.note_on(60, 0.92);

    let mut dsp_params = build_dsp_param_block_from_patch(&GranularMorphPatch::default());
    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];
    let applied = bridge.apply_pending_params_rt(&mut dsp_params);
    let mut peak = 0.0_f32;
    for _ in 0..12 {
        let snap = engine.process_block(&dsp_params, &mut out_l, &mut out_r);
        bridge.push_dsp_telemetry_rt(&snap);
        for s in out_l.iter().chain(out_r.iter()) {
            peak = peak.max(s.abs());
        }
    }

    assert!(applied);
    assert!((dsp_params.wavetable_pos - 0.72).abs() < 1e-5);
    assert!((dsp_params.macros[0] - 0.85).abs() < 1e-5);
    assert!(peak > 1e-4, "expected audible output, got {peak}");
    assert!(bridge.telemetry_generation() >= 12);

    let snapped = bridge.pull_ui_telemetry();
    assert!(snapped.active_grain_count > 0);
    feed_telemetry_to_studio_views(
        &snapped,
        &mut workspace.canvas_state,
        &mut workspace.matrix_state,
    );
    assert!(workspace.canvas_state.active_grain_count > 0);
}

#[test]
fn shell_workspace_tab_registration_and_primitive_budget_gate() {
    let mut ws = WorkspaceViewState::default();
    assert!(!ws.layout.granular_morph_drawer_active);
    ws.layout.select_granular_morph_tab();
    assert!(ws.layout.granular_morph_drawer_active);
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
    assert!(summary.granular_morph_drawer_active);
    assert_eq!(summary.active_drawer_tab, "granular_morph_studio");

    let viewport = Vec2::new(1600.0, 860.0);
    for theme_id in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        let state = GranularMorphStudioWorkspaceState::showcase_for_theme(theme_id);
        let stats = measure_granular_morph_studio_render_stats(&state, viewport, theme_id);
        assert!(stats.total_primitives > 0);
        assert!(
            stats.total_primitives <= GRANULAR_MORPH_STUDIO_COMBINED_MAX_PRIMITIVES,
            "theme {:?} exceeded 2350 combined budget: {}",
            theme_id,
            stats.total_primitives
        );
        assert!(stats.total_primitives <= GRANULAR_MORPH_STUDIO_HARD_CEILING_PRIMITIVES);
    }
}

#[test]
fn offscreen_render_four_themes_visual_acceptance() {
    let capture_dir = std::env::var_os("GRANULAR_MORPH_STUDIO_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create granular morph studio capture dir");
    }

    let width = 1600_u32;
    let height = 860_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let cases = [
        ("granular_morph_studio_dark_1600x860", DawThemeId::Dark),
        ("granular_morph_studio_light_1600x860", DawThemeId::Light),
        (
            "granular_morph_studio_warm_analog_1600x860",
            DawThemeId::WarmAnalog,
        ),
        (
            "granular_morph_studio_high_contrast_1600x860",
            DawThemeId::HighContrast,
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id) in cases {
        let state = GranularMorphStudioWorkspaceState::showcase_for_theme(theme_id);
        let app = GranularMorphStudioHarnessApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render granular morph studio composite workspace");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_GRANULAR_MORPH_STUDIO_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_GRANULAR_MORPH_STUDIO_HEADER)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_GRANULAR_MORPH_STUDIO_BODY)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save granular morph studio png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.05);
    }
}

#[test]
fn source_hygiene_guard_for_w2_granular_morph_files() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root");

    let prod_files = [
        "crates/unbound-daw-core/src/granular_morph_studio_bridge/mod.rs",
        "crates/unbound-daw-dsp/src/registry/synth_granular_morph.rs",
        "crates/unbound-daw-dsp/src/nodes/granular_morph_adapter.rs",
        "crates/unbound-daw/src/bridge/granular_morph_bridge.rs",
        "crates/unbound-daw/src/views/granular_morph_studio_ui/mod.rs",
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
        assert!(!src.contains(&forbidden_extern), "extern found in {rel}");
        assert!(!src.contains(&forbidden_hashmap), "HashMap found in {rel}");
        assert!(!src.contains(&forbidden_hashset), "HashSet found in {rel}");
        assert!(!src.contains(&forbidden_unwrap), "unwrap found in {rel}");
        assert!(!src.contains(&forbidden_expect), "expect found in {rel}");
        assert!(!src.contains(&forbidden_panic), "panic found in {rel}");
        assert!(!src.contains(&forbidden_rgba), "hardcoded Rgba in {rel}");
    }
}
