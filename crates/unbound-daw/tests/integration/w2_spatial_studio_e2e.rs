use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, Rect, Vec2, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::bridge::spatial_studio_bridge::{
    SpatialStudioLockFreeBridge, dispatch_dome_event_bridged, dispatch_surround_action_bridged,
    feed_telemetry_snapshot_to_views,
};
use unbound_daw::bridge::{ShellEngineBridge, UiEngineBridge};
use unbound_daw::control::inspect::ControlInspectSummary;
use unbound_daw::views::WorkspaceViewState;
use unbound_daw::views::spatial_dome_ui::{BedLayoutKind as DomeBedLayoutKind, SpatialDomeEvent};
use unbound_daw::views::spatial_studio_ui::{
    KEY_SPATIAL_STUDIO_BODY, KEY_SPATIAL_STUDIO_HEADER, KEY_SPATIAL_STUDIO_ROOT,
    SPATIAL_STUDIO_COMBINED_MAX_PRIMITIVES, SPATIAL_STUDIO_HARD_CEILING_PRIMITIVES,
    SpatialStudioWorkspaceState, UI_COPY_CATALOG as STUDIO_UI_COPY_CATALOG,
    build_spatial_studio_view, measure_spatial_studio_render_stats,
};
use unbound_daw::views::studio_theme::DawThemeId;
use unbound_daw::views::surround_matrix_ui::{
    LfeCrossoverHz, MonitorOutputMode, SurroundMatrixAction,
};
use unbound_daw_core::NonEmptyString;
use unbound_daw_core::model::Project;
use unbound_daw_core::spatial_bed_model::{
    BedLayoutKind as CoreBedLayoutKind, SPATIAL_STUDIO_EXTENSION_KEY,
};
use unbound_daw_core::spatial_studio_bridge::{
    load_project_spatial_studio_state, save_project_spatial_studio_state,
    spatial_studio_health_check,
};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_daw_dsp::BLOCK_FRAMES;
use unbound_daw_dsp::nodes::spatial_studio_processor::SpatialStudioProcessor;

fn make_test_project() -> Project {
    let name = NonEmptyString::new("SpatialStudioW2E2E").expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(124_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

fn make_stereo_sine(frames: usize, freq_hz: f32, amp: f32) -> (Vec<f32>, Vec<f32>) {
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    for i in 0..frames {
        let t = i as f32 / 48_000.0;
        let s = (std::f32::consts::TAU * freq_hz * t).sin() * amp
            + (std::f32::consts::TAU * 60.0 * t).sin() * (amp * 0.4);
        left.push(s);
        right.push(s * 0.95);
    }
    (left, right)
}

struct SpatialStudioHarnessApp {
    state: SpatialStudioWorkspaceState,
    viewport: Vec2,
}

impl SpatialStudioHarnessApp {
    fn new(state: SpatialStudioWorkspaceState, width: f32, height: f32) -> Self {
        Self {
            state,
            viewport: Vec2::new(width, height),
        }
    }
}

impl Application for SpatialStudioHarnessApp {
    type State = SpatialStudioWorkspaceState;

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
        let _ = build_spatial_studio_view(state, self.viewport, builder);
    }
}

#[test]
fn end_to_end_core_bridge_dsp_ui_roundtrip() {
    let mut project = make_test_project();
    let mut ws = SpatialStudioWorkspaceState::showcase_for_theme(DawThemeId::Dark);
    let bridge = SpatialStudioLockFreeBridge::new();

    let cs0 =
        save_project_spatial_studio_state(&mut project, &ws.core_state).expect("persist spatial");
    assert_ne!(cs0, 0);
    assert!(
        project
            .extra_fields
            .contains_key(SPATIAL_STUDIO_EXTENSION_KEY)
    );

    let reloaded = load_project_spatial_studio_state(&project)
        .expect("reload spatial")
        .expect("present");
    assert_eq!(reloaded, ws.core_state);

    let health = spatial_studio_health_check(&project);
    assert!(health.valid);
    assert!(health.present_in_project);
    assert_eq!(health.fnv1a_checksum, cs0);

    let cs_layout = dispatch_dome_event_bridged(
        &mut project,
        &mut ws.core_state,
        &mut ws.dome_state,
        &mut ws.matrix_state,
        &bridge,
        &SpatialDomeEvent::SelectLayout(DomeBedLayoutKind::Surround51),
    )
    .expect("dispatch dome layout");
    assert_ne!(cs_layout, cs0);
    assert_eq!(
        ws.core_state.master_bed_layout,
        CoreBedLayoutKind::Surround51
    );

    let _ = dispatch_surround_action_bridged(
        &mut project,
        &mut ws.core_state,
        &mut ws.dome_state,
        &mut ws.matrix_state,
        &bridge,
        &SurroundMatrixAction::SetLfeCrossover(LfeCrossoverHz::Hz100),
    )
    .expect("dispatch lfe cutoff");
    assert_eq!(ws.core_state.lfe_management.cutoff_hz, 100);

    let _ = dispatch_surround_action_bridged(
        &mut project,
        &mut ws.core_state,
        &mut ws.dome_state,
        &mut ws.matrix_state,
        &bridge,
        &SurroundMatrixAction::SetMonitorMode(MonitorOutputMode::BinauralHrtf),
    )
    .expect("dispatch monitor mode");
    assert!(bridge.param_revision() >= 3);

    let mut proc = SpatialStudioProcessor::from_core_state(48_000.0, &ws.core_state);
    let (in_l, in_r) = make_stereo_sine(BLOCK_FRAMES * 8, 997.0, 0.5);
    let mut out_l = vec![0.0_f32; BLOCK_FRAMES * 8];
    let mut out_r = vec![0.0_f32; BLOCK_FRAMES * 8];
    for block in 0..8 {
        let start = block * BLOCK_FRAMES;
        let end = start + BLOCK_FRAMES;
        proc.process_range_f32(&in_l, &in_r, &mut out_l, &mut out_r, start, end);
        let snap = proc.telemetry_snapshot();
        bridge.publish_telemetry_rt(&snap);
        feed_telemetry_snapshot_to_views(&snap, &mut ws.matrix_state);
    }
    assert_eq!(bridge.telemetry_sequence(), 8);
    assert!(ws.matrix_state.binaural.phase_correlation.is_finite());
    assert!(ws.matrix_state.lfe.lfe_peak_db.is_finite());
}

#[test]
fn shell_drawer_tab_inspect_and_four_theme_primitive_budget() {
    let mut ws = WorkspaceViewState::default();
    ws.layout.select_spatial_studio_tab();
    assert!(ws.layout.spatial_studio_drawer_active);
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
    assert!(summary.spatial_studio_drawer_active);
    assert_eq!(summary.active_drawer_tab, "spatial_studio");

    let viewport = Vec2::new(1680.0, 760.0);
    for theme_id in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        let state = SpatialStudioWorkspaceState::showcase_for_theme(theme_id);
        let stats = measure_spatial_studio_render_stats(&state, viewport, theme_id);
        assert!(stats.total_primitives > 0);
        assert!(
            stats.total_primitives <= SPATIAL_STUDIO_COMBINED_MAX_PRIMITIVES,
            "theme {:?} exceeded 2350 combined budget: {}",
            theme_id,
            stats.total_primitives
        );
        assert!(stats.total_primitives <= SPATIAL_STUDIO_HARD_CEILING_PRIMITIVES);
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    let forbidden = [
        "Wave-1", "Wave-2", "RFC", "DSP", "Biquad", "ITD", "ILD", "Buffer", "NaN", "Draw2d",
        "Rgba", "struct", "enum",
    ];
    for &entry in STUDIO_UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty(), "empty UI copy entry");
        for term in forbidden {
            assert!(
                !entry.contains(term),
                "forbidden internal jargon '{term}' found in UI copy '{entry}'"
            );
        }
    }
}

#[test]
fn offscreen_render_four_themes_visual_acceptance() {
    let capture_dir = std::env::var_os("SPATIAL_STUDIO_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create spatial studio capture dir");
    }

    let width = 1680_u32;
    let height = 760_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let cases = [
        ("spatial_studio_dark_1680x760", DawThemeId::Dark),
        ("spatial_studio_light_1680x760", DawThemeId::Light),
        (
            "spatial_studio_warm_analog_1680x760",
            DawThemeId::WarmAnalog,
        ),
        (
            "spatial_studio_high_contrast_1680x760",
            DawThemeId::HighContrast,
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id) in cases {
        let state = SpatialStudioWorkspaceState::showcase_for_theme(theme_id);
        let app = SpatialStudioHarnessApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render spatial studio composite workspace");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_SPATIAL_STUDIO_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_SPATIAL_STUDIO_HEADER)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_SPATIAL_STUDIO_BODY)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save spatial studio png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.05);
    }
}

#[test]
fn source_hygiene_guard_for_w2_spatial_studio_files() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root");

    let prod_files = [
        "crates/unbound-daw-core/src/spatial_studio_bridge/mod.rs",
        "crates/unbound-daw-dsp/src/registry/fx_spatial_studio.rs",
        "crates/unbound-daw-dsp/src/nodes/spatial_studio_processor.rs",
        "crates/unbound-daw-audio/src/spatial_studio_rt.rs",
        "crates/unbound-daw/src/bridge/spatial_studio_bridge.rs",
        "crates/unbound-daw/src/views/spatial_studio_ui/mod.rs",
    ];

    let forbidden_comment = ["/", "/"].concat();
    let forbidden_block = ["/", "*"].concat();
    let forbidden_unsafe = ["un", "safe"].concat();
    let forbidden_extern = ["ex", "tern "].concat();
    let forbidden_extern_abi = ["ex", "tern\""].concat();
    let forbidden_hashmap = ["Hash", "Map"].concat();
    let forbidden_hashset = ["Hash", "Set"].concat();
    let forbidden_unwrap = [".un", "wrap("].concat();
    let forbidden_expect = [".ex", "pect("].concat();
    let forbidden_panic = ["pa", "nic!("].concat();
    let forbidden_rgba = ["Draw2dColor::", "Rgba"].concat();
    let forbidden_rgba8 = ["Rgba8::", "new"].concat();

    for rel in prod_files {
        let full_path = workspace_root.join(rel);
        let src = fs::read_to_string(&full_path).expect("read w2 spatial studio source file");
        assert!(!src.contains(&forbidden_comment), "line comment in {rel}");
        assert!(!src.contains(&forbidden_block), "block comment in {rel}");
        assert!(!src.contains(&forbidden_unsafe), "unsafe in {rel}");
        assert!(!src.contains(&forbidden_extern), "extern in {rel}");
        assert!(!src.contains(&forbidden_extern_abi), "extern abi in {rel}");
        assert!(!src.contains(&forbidden_hashmap), "HashMap in {rel}");
        assert!(!src.contains(&forbidden_hashset), "HashSet in {rel}");
        assert!(!src.contains(&forbidden_unwrap), "unwrap in {rel}");
        assert!(!src.contains(&forbidden_expect), "expect in {rel}");
        assert!(!src.contains(&forbidden_panic), "panic in {rel}");
        assert!(!src.contains(&forbidden_rgba), "hardcoded Rgba in {rel}");
        assert!(
            !src.contains(&forbidden_rgba8),
            "hardcoded Rgba8::new in {rel}"
        );
    }
}
