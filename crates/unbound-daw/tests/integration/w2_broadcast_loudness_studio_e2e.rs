use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, Rect, Vec2, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::bridge::broadcast_loudness_studio_bridge::{
    BroadcastLoudnessLockFreeBridge, dispatch_checklist_action_bridged,
    dispatch_radar_action_bridged, feed_telemetry_snapshot_to_views,
};
use unbound_daw::bridge::{ShellEngineBridge, UiEngineBridge};
use unbound_daw::control::inspect::ControlInspectSummary;
use unbound_daw::views::WorkspaceViewState;
use unbound_daw::views::broadcast_loudness_studio_ui::{
    BROADCAST_LOUDNESS_STUDIO_COMBINED_MAX_PRIMITIVES,
    BROADCAST_LOUDNESS_STUDIO_HARD_CEILING_PRIMITIVES, BroadcastLoudnessStudioWorkspaceState,
    KEY_BROADCAST_LOUDNESS_STUDIO_BODY, KEY_BROADCAST_LOUDNESS_STUDIO_HEADER,
    KEY_BROADCAST_LOUDNESS_STUDIO_ROOT, UI_COPY_CATALOG as STUDIO_UI_COPY_CATALOG,
    build_broadcast_loudness_studio_view, measure_broadcast_loudness_studio_render_stats,
};
use unbound_daw::views::delivery_qc_checklist_ui::{
    DeliveryQcAction, LoudnessStandardId as UiLoudnessStandardId,
    UI_COPY_CATALOG as CHECKLIST_UI_COPY_CATALOG,
};
use unbound_daw::views::loudness_radar_canvas_ui::{
    LoudnessRadarCanvasAction, LoudnessTargetPreset, UI_COPY_CATALOG as RADAR_UI_COPY_CATALOG,
};
use unbound_daw::views::studio_theme::DawThemeId;
use unbound_daw_core::NonEmptyString;
use unbound_daw_core::broadcast_loudness_spec::{
    BROADCAST_LOUDNESS_QC_EXTENSION_KEY, LoudnessStandardId as CoreLoudnessStandardId,
};
use unbound_daw_core::broadcast_loudness_studio_bridge::{
    broadcast_loudness_health_check, load_project_broadcast_loudness_config,
    save_project_broadcast_loudness_config,
};
use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_daw_dsp::BLOCK_FRAMES;
use unbound_daw_dsp::nodes::broadcast_loudness_qc::BroadcastLoudnessQcProcessor;

fn make_test_project() -> Project {
    let name = NonEmptyString::new("BroadcastLoudnessStudioW2E2E").expect("valid project name");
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
        let s = (std::f32::consts::TAU * freq_hz * t).sin() * amp;
        left.push(s);
        right.push(s * 0.96);
    }
    (left, right)
}

struct BroadcastLoudnessStudioHarnessApp {
    state: BroadcastLoudnessStudioWorkspaceState,
    viewport: Vec2,
}

impl BroadcastLoudnessStudioHarnessApp {
    fn new(state: BroadcastLoudnessStudioWorkspaceState, width: f32, height: f32) -> Self {
        Self {
            state,
            viewport: Vec2::new(width, height),
        }
    }
}

impl Application for BroadcastLoudnessStudioHarnessApp {
    type State = BroadcastLoudnessStudioWorkspaceState;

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
        let _ = build_broadcast_loudness_studio_view(state, self.viewport, builder);
    }
}

#[test]
fn end_to_end_core_bridge_dsp_ui_roundtrip() {
    let mut project = make_test_project();
    let mut ws = BroadcastLoudnessStudioWorkspaceState::showcase_for_theme(DawThemeId::Dark);
    let bridge = BroadcastLoudnessLockFreeBridge::new();

    let cs0 = save_project_broadcast_loudness_config(&mut project, &ws.core_config)
        .expect("persist broadcast loudness config");
    assert_ne!(cs0, 0);
    assert!(
        project
            .extra_fields
            .contains_key(BROADCAST_LOUDNESS_QC_EXTENSION_KEY)
    );

    let reloaded = load_project_broadcast_loudness_config(&project)
        .expect("reload broadcast loudness config")
        .expect("present");
    assert_eq!(reloaded, ws.core_config);

    let health = broadcast_loudness_health_check(&project);
    assert!(health.valid);
    assert!(health.present_in_project);
    assert_eq!(health.fnv1a_checksum, cs0);

    let cs_std = dispatch_checklist_action_bridged(
        &mut project,
        &mut ws.core_config,
        &mut ws.radar_state,
        &mut ws.checklist_state,
        &bridge,
        &DeliveryQcAction::SelectStandard(UiLoudnessStandardId::AtscA85),
    )
    .expect("dispatch standard switch");
    assert_ne!(cs_std, cs0);
    assert_eq!(
        ws.core_config.primary_standard,
        CoreLoudnessStandardId::AtscA85
    );
    assert_eq!(
        ws.radar_state.target_preset,
        LoudnessTargetPreset::Television
    );

    let _ = dispatch_checklist_action_bridged(
        &mut project,
        &mut ws.core_config,
        &mut ws.radar_state,
        &mut ws.checklist_state,
        &bridge,
        &DeliveryQcAction::ToggleNormAudition,
    )
    .expect("dispatch norm audition");
    assert!(ws.core_config.norm_audition_enabled);

    let _ = dispatch_radar_action_bridged(
        &mut project,
        &mut ws.core_config,
        &mut ws.radar_state,
        &mut ws.checklist_state,
        &bridge,
        &LoudnessRadarCanvasAction::SelectTargetPreset(LoudnessTargetPreset::Streaming),
    )
    .expect("dispatch radar preset");
    assert_eq!(
        ws.core_config.primary_standard,
        CoreLoudnessStandardId::Spotify
    );
    assert!(bridge.param_revision() >= 3);

    let mut proc = BroadcastLoudnessQcProcessor::from_core_config(48_000.0, &ws.core_config);
    let (in_l, in_r) = make_stereo_sine(BLOCK_FRAMES * 12, 997.0, 0.55);
    let mut out_l = vec![0.0_f32; BLOCK_FRAMES * 12];
    let mut out_r = vec![0.0_f32; BLOCK_FRAMES * 12];
    for block in 0..12 {
        let start = block * BLOCK_FRAMES;
        let end = start + BLOCK_FRAMES;
        proc.process_range_f32(&in_l, &in_r, &mut out_l, &mut out_r, start, end);
        let snap = proc.telemetry_snapshot();
        bridge.publish_telemetry_rt(&snap);
        feed_telemetry_snapshot_to_views(&snap, &mut ws.radar_state, &mut ws.checklist_state);
    }
    assert_eq!(bridge.telemetry_sequence(), 12);
    assert!(ws.radar_state.readout.true_peak_dbtp.is_finite());
    assert!(ws.checklist_state.measured_true_peak_dbtp.is_finite());
}

#[test]
fn shell_drawer_tab_inspect_and_four_theme_primitive_budget() {
    let mut ws = WorkspaceViewState::default();
    ws.layout.select_broadcast_loudness_studio_tab();
    assert!(ws.layout.broadcast_loudness_studio_drawer_active);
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
    assert!(summary.broadcast_loudness_studio_drawer_active);
    assert_eq!(summary.active_drawer_tab, "broadcast_loudness_studio");

    let viewport = Vec2::new(1680.0, 760.0);
    for theme_id in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        let state = BroadcastLoudnessStudioWorkspaceState::showcase_for_theme(theme_id);
        let stats = measure_broadcast_loudness_studio_render_stats(&state, viewport, theme_id);
        assert!(stats.total_primitives > 0);
        assert!(
            stats.total_primitives <= BROADCAST_LOUDNESS_STUDIO_COMBINED_MAX_PRIMITIVES,
            "theme {:?} exceeded 2350 combined budget: {}",
            theme_id,
            stats.total_primitives
        );
        assert!(stats.total_primitives <= BROADCAST_LOUDNESS_STUDIO_HARD_CEILING_PRIMITIVES);
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    let forbidden = [
        "Wave-1",
        "Wave-2",
        "RFC",
        "DSP",
        "API",
        "TODO",
        "FIXME",
        "W4",
        "W5",
        "M12",
        "Draw2d",
        "Rgba",
        "NaN",
        "extra_fields",
        "struct",
        "enum",
    ];
    let catalogs: [&[&str]; 3] = [
        STUDIO_UI_COPY_CATALOG,
        RADAR_UI_COPY_CATALOG,
        CHECKLIST_UI_COPY_CATALOG,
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
    let capture_dir = std::env::var_os("BROADCAST_LOUDNESS_STUDIO_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create broadcast loudness studio capture dir");
    }

    let width = 1680_u32;
    let height = 760_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let cases = [
        ("broadcast_loudness_studio_dark_1680x760", DawThemeId::Dark),
        (
            "broadcast_loudness_studio_light_1680x760",
            DawThemeId::Light,
        ),
        (
            "broadcast_loudness_studio_warm_analog_1680x760",
            DawThemeId::WarmAnalog,
        ),
        (
            "broadcast_loudness_studio_high_contrast_1680x760",
            DawThemeId::HighContrast,
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id) in cases {
        let state = BroadcastLoudnessStudioWorkspaceState::showcase_for_theme(theme_id);
        let app = BroadcastLoudnessStudioHarnessApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render broadcast loudness studio composite workspace");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_BROADCAST_LOUDNESS_STUDIO_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_BROADCAST_LOUDNESS_STUDIO_HEADER)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_BROADCAST_LOUDNESS_STUDIO_BODY)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save broadcast loudness studio png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.05);
    }
}

#[test]
fn source_hygiene_guard_for_w2_loudness_files() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root");

    let prod_files = [
        "crates/unbound-daw-core/src/broadcast_loudness_studio_bridge/mod.rs",
        "crates/unbound-daw-dsp/src/registry/fx_broadcast_loudness_qc.rs",
        "crates/unbound-daw-dsp/src/nodes/broadcast_loudness_qc.rs",
        "crates/unbound-daw-audio/src/broadcast_loudness_rt.rs",
        "crates/unbound-daw/src/bridge/broadcast_loudness_studio_bridge.rs",
        "crates/unbound-daw/src/views/broadcast_loudness_studio_ui/mod.rs",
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
        let src = fs::read_to_string(&full_path).expect("read w2 broadcast loudness source file");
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
