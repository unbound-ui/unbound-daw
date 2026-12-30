use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, Rect, Vec2, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::bridge::ShellEngineBridge;
use unbound_daw::bridge::UiEngineBridge;
use unbound_daw::bridge::fm_additive_bridge::{
    FmAdditiveLockFreeBridge, dispatch_canvas_intent_bridged, dispatch_console_intent_bridged,
    feed_telemetry_to_canvas_view, load_factory_preset_bridged,
};
use unbound_daw::control::inspect::ControlInspectSummary;
use unbound_daw::views::WorkspaceViewState;
use unbound_daw::views::fm_additive_studio_ui::{
    FM_ADDITIVE_STUDIO_COMBINED_MAX_PRIMITIVES, FM_ADDITIVE_STUDIO_HARD_CEILING_PRIMITIVES,
    FmAdditiveStudioWorkspaceState, KEY_FM_ADDITIVE_STUDIO_BODY, KEY_FM_ADDITIVE_STUDIO_HEADER,
    KEY_FM_ADDITIVE_STUDIO_ROOT, UI_COPY_CATALOG as STUDIO_UI_COPY_CATALOG,
    build_fm_additive_studio_view, measure_fm_additive_studio_render_stats,
};
use unbound_daw::views::fm_matrix_harmonic_canvas_ui::FmCanvasIntent;
use unbound_daw::views::fm_matrix_harmonic_canvas_ui::copy::UI_COPY_CATALOG as CANVAS_UI_COPY_CATALOG;
use unbound_daw::views::fm_mseg_operator_console_ui::copy::UI_COPY_CATALOG as CONSOLE_UI_COPY_CATALOG;
use unbound_daw::views::fm_mseg_operator_console_ui::{ConsoleOversample, FmConsoleIntent};
use unbound_daw::views::studio_theme::DawThemeId;
use unbound_daw_core::NonEmptyString;
use unbound_daw_core::fm_additive_studio_bridge::{
    DEFAULT_FM_ADDITIVE_TRACK_ID, FM_ADDITIVE_FACTORY_PRESET_COUNT, factory_fm_additive_presets,
    fm_additive_health_check, load_track_fm_additive_patch,
};
use unbound_daw_core::fm_additive_synth_model::FM_ADDITIVE_EXTRA_KEY;
use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_daw_dsp::fm_additive_synth_dsp::FmSynthEvent;
use unbound_daw_dsp::nodes::fm_additive_studio::FmAdditiveStudioProcessor;
use unbound_daw_dsp::{BLOCK_FRAMES, RenderSeed};

fn make_test_project() -> Project {
    let name = NonEmptyString::new("FmAdditiveW2E2E").expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

struct FmAdditiveStudioHarnessApp {
    state: FmAdditiveStudioWorkspaceState,
    viewport: Vec2,
}

impl FmAdditiveStudioHarnessApp {
    fn new(state: FmAdditiveStudioWorkspaceState, width: f32, height: f32) -> Self {
        Self {
            state,
            viewport: Vec2::new(width, height),
        }
    }
}

impl Application for FmAdditiveStudioHarnessApp {
    type State = FmAdditiveStudioWorkspaceState;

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
        build_fm_additive_studio_view(state, self.viewport, builder);
    }
}

#[test]
fn end_to_end_core_planner_bridge_dsp_ui_presets_roundtrip() {
    let mut project = make_test_project();
    let mut workspace_state = FmAdditiveStudioWorkspaceState::showcase_for_theme(DawThemeId::Dark);
    let bridge = FmAdditiveLockFreeBridge::new();
    let presets = factory_fm_additive_presets();
    assert_eq!(presets.len(), FM_ADDITIVE_FACTORY_PRESET_COUNT);

    let seed = RenderSeed::new(0x464D_4144_4457_3201);
    for preset in presets.iter().step_by(4) {
        let loaded = load_factory_preset_bridged(
            &mut project,
            DEFAULT_FM_ADDITIVE_TRACK_ID,
            &preset.patch_id,
            &mut workspace_state.core_patch,
            &mut workspace_state.canvas_state,
            &mut workspace_state.console_state,
            &bridge,
        )
        .expect("load factory preset bridged");
        assert_eq!(loaded.patch_id, preset.patch_id);

        let restored = load_track_fm_additive_patch(&project, DEFAULT_FM_ADDITIVE_TRACK_ID)
            .expect("reload persisted track fm additive patch");
        assert_eq!(restored, loaded);

        let mut rt_dsp = FmAdditiveStudioProcessor::from_core_patch(48_000.0, seed, &loaded);
        assert!(bridge.apply_pending_params_rt(&mut rt_dsp));
        rt_dsp.note_on(60, 108);

        let mut off_dsp = FmAdditiveStudioProcessor::from_core_patch(48_000.0, seed, &loaded);
        let events = [FmSynthEvent::NoteOn {
            note: 60,
            velocity: (108.0_f32 / 127.0).clamp(0.01, 1.0),
            sample_offset: 0,
        }];

        let mut rt_l = [0.0_f32; BLOCK_FRAMES];
        let mut rt_r = [0.0_f32; BLOCK_FRAMES];
        let tel = rt_dsp.process_block_f32(&mut rt_l, &mut rt_r);
        bridge.push_dsp_telemetry_rt(&tel);
        let snapped = bridge.pull_ui_telemetry();
        feed_telemetry_to_canvas_view(&snapped, &mut workspace_state.canvas_state);

        let mut off_l = [0.0_f32; BLOCK_FRAMES];
        let mut off_r = [0.0_f32; BLOCK_FRAMES];
        let _ = off_dsp.process_offline_f32(&events, &mut off_l, &mut off_r);

        for i in 0..BLOCK_FRAMES {
            assert!(rt_l[i].is_finite() && rt_r[i].is_finite());
            assert!(off_l[i].is_finite() && off_r[i].is_finite());
        }
    }

    assert!(project.extra_fields.contains_key(FM_ADDITIVE_EXTRA_KEY));
    let health = fm_additive_health_check(&project);
    assert!(health.valid);
    assert_eq!(
        health.factory_preset_count,
        FM_ADDITIVE_FACTORY_PRESET_COUNT
    );

    let checksum_after_w4 = dispatch_canvas_intent_bridged(
        &mut project,
        DEFAULT_FM_ADDITIVE_TRACK_ID,
        &mut workspace_state.core_patch,
        &mut workspace_state.canvas_state,
        &mut workspace_state.console_state,
        &bridge,
        FmCanvasIntent::SetMatrixDepth {
            src: 1,
            dst: 0,
            depth: 2.4,
        },
    )
    .expect("dispatch W4 matrix depth intent");
    assert_ne!(checksum_after_w4, 0);
    assert!((workspace_state.core_patch.matrix.mod_depths[1][0] - 2.4).abs() < 1e-5);

    let checksum_after_harm = dispatch_canvas_intent_bridged(
        &mut project,
        DEFAULT_FM_ADDITIVE_TRACK_ID,
        &mut workspace_state.core_patch,
        &mut workspace_state.canvas_state,
        &mut workspace_state.console_state,
        &bridge,
        FmCanvasIntent::PaintHarmonicBin {
            index: 5,
            amplitude: 0.85,
        },
    )
    .expect("dispatch W4 harmonic paint intent");
    assert_ne!(checksum_after_harm, 0);
    assert!((workspace_state.core_patch.additive.amplitudes[5] - 0.85).abs() < 1e-5);

    let checksum_after_w5 = dispatch_console_intent_bridged(
        &mut project,
        DEFAULT_FM_ADDITIVE_TRACK_ID,
        &mut workspace_state.core_patch,
        &mut workspace_state.canvas_state,
        &mut workspace_state.console_state,
        &bridge,
        FmConsoleIntent::SetOversample(ConsoleOversample::X4),
    )
    .expect("dispatch W5 oversample intent");
    assert_ne!(checksum_after_w5, 0);
    assert_eq!(
        workspace_state.console_state.oversample,
        ConsoleOversample::X4
    );
}

#[test]
fn shell_workspace_tab_registration_and_primitive_budget_gate() {
    let mut ws = WorkspaceViewState::default();
    assert!(!ws.layout.fm_additive_drawer_active);
    ws.layout.select_fm_additive_tab();
    assert!(ws.layout.fm_additive_drawer_active);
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
    assert!(summary.fm_additive_drawer_active);
    assert_eq!(summary.active_drawer_tab, "fm_additive_studio");

    let viewport = Vec2::new(1640.0, 860.0);
    for theme_id in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        let state = FmAdditiveStudioWorkspaceState::showcase_for_theme(theme_id);
        let stats = measure_fm_additive_studio_render_stats(&state, viewport, theme_id);
        assert!(stats.total_primitives > 0);
        assert!(
            stats.total_primitives <= FM_ADDITIVE_STUDIO_COMBINED_MAX_PRIMITIVES,
            "theme {:?} exceeded 2350 combined budget: {}",
            theme_id,
            stats.total_primitives
        );
        assert!(stats.total_primitives <= FM_ADDITIVE_STUDIO_HARD_CEILING_PRIMITIVES);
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
    let capture_dir = std::env::var_os("FM_ADDITIVE_STUDIO_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create fm additive studio capture dir");
    }

    let width = 1640_u32;
    let height = 860_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let cases = [
        ("fm_additive_studio_dark_1640x860", DawThemeId::Dark),
        ("fm_additive_studio_light_1640x860", DawThemeId::Light),
        (
            "fm_additive_studio_warm_analog_1640x860",
            DawThemeId::WarmAnalog,
        ),
        (
            "fm_additive_studio_high_contrast_1640x860",
            DawThemeId::HighContrast,
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id) in cases {
        let state = FmAdditiveStudioWorkspaceState::showcase_for_theme(theme_id);
        let app = FmAdditiveStudioHarnessApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render fm additive studio composite workspace");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_FM_ADDITIVE_STUDIO_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_FM_ADDITIVE_STUDIO_HEADER)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_FM_ADDITIVE_STUDIO_BODY)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save fm additive studio png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.05);
    }
}

#[test]
fn source_hygiene_guard_for_w2_fm_additive_files() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root");

    let prod_files = [
        "crates/unbound-daw-core/src/fm_additive_studio_bridge/mod.rs",
        "crates/unbound-daw-dsp/src/registry/synth_fm_additive_studio.rs",
        "crates/unbound-daw-dsp/src/nodes/fm_additive_studio.rs",
        "crates/unbound-daw/src/bridge/fm_additive_bridge.rs",
        "crates/unbound-daw/src/views/fm_additive_studio_ui/mod.rs",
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
        let src = fs::read_to_string(&full_path).expect("read w2 fm additive source file");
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
