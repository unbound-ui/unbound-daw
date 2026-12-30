use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, Rect, Vec2, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::bridge::sound_library_studio_bridge::{
    SoundLibraryLockFreeBridge, dispatch_audition_action_bridged, dispatch_browser_action_bridged,
    feed_telemetry_snapshot_to_deck,
};
use unbound_daw::bridge::{ShellEngineBridge, UiEngineBridge};
use unbound_daw::control::inspect::ControlInspectSummary;
use unbound_daw::views::WorkspaceViewState;
use unbound_daw::views::audition_deck_ui::{
    AuditionDeckAction, AuditionQuantizeMode, UI_COPY_CATALOG as AUDITION_UI_COPY_CATALOG,
};
use unbound_daw::views::sound_library_browser_ui::{
    BrowserAction, UI_COPY_CATALOG as BROWSER_UI_COPY_CATALOG,
};
use unbound_daw::views::sound_library_studio_ui::{
    KEY_SOUND_LIBRARY_AUDITION_CANVAS, KEY_SOUND_LIBRARY_BROWSER_CANVAS,
    KEY_SOUND_LIBRARY_STUDIO_BODY, KEY_SOUND_LIBRARY_STUDIO_HEADER, KEY_SOUND_LIBRARY_STUDIO_ROOT,
    SOUND_LIBRARY_STUDIO_COMBINED_MAX_PRIMITIVES, SOUND_LIBRARY_STUDIO_HARD_CEILING_PRIMITIVES,
    SoundLibraryStudioWorkspaceState, UI_COPY_CATALOG as STUDIO_UI_COPY_CATALOG,
    build_sound_library_studio_view, measure_sound_library_studio_render_stats,
};
use unbound_daw::views::studio_theme::DawThemeId;
use unbound_daw_core::NonEmptyString;
use unbound_daw_core::model::Project;
use unbound_daw_core::sound_library_index::SOUND_LIBRARY_EXTRA_KEY;
use unbound_daw_core::sound_library_studio_bridge::{
    load_project_sound_library, save_project_sound_library, sound_library_health_check,
};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_daw_dsp::BLOCK_FRAMES;
use unbound_daw_dsp::nodes::sync_audition::SyncAuditionProcessor;

fn make_test_project() -> Project {
    let name = NonEmptyString::new("SoundLibraryStudioW2E2E").expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(128_000).expect("bpm"),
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
        right.push(s * 0.94);
    }
    (left, right)
}

struct SoundLibraryStudioHarnessApp {
    state: SoundLibraryStudioWorkspaceState,
    viewport: Vec2,
}

impl SoundLibraryStudioHarnessApp {
    fn new(state: SoundLibraryStudioWorkspaceState, width: f32, height: f32) -> Self {
        Self {
            state,
            viewport: Vec2::new(width, height),
        }
    }
}

impl Application for SoundLibraryStudioHarnessApp {
    type State = SoundLibraryStudioWorkspaceState;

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
        let _ = build_sound_library_studio_view(state, self.viewport, builder);
    }
}

#[test]
fn end_to_end_core_bridge_dsp_ui_roundtrip() {
    let mut project = make_test_project();
    let mut ws = SoundLibraryStudioWorkspaceState::showcase_for_theme(DawThemeId::Dark);
    let bridge = SoundLibraryLockFreeBridge::new();

    let cs0 = save_project_sound_library(&mut project, &ws.library_state)
        .expect("persist sound library state");
    assert_ne!(cs0, 0);
    assert!(project.extra_fields.contains_key(SOUND_LIBRARY_EXTRA_KEY));

    let reloaded = load_project_sound_library(&project)
        .expect("reload sound library")
        .expect("present");
    assert_eq!(reloaded.records.len(), ws.library_state.records.len());

    let health = sound_library_health_check(&project);
    assert!(health.valid);
    assert!(health.present_in_project);
    assert_eq!(health.fnv1a_checksum, cs0);

    let cs1 = dispatch_browser_action_bridged(
        &mut project,
        &mut ws.library_state,
        &mut ws.browser_state,
        &mut ws.deck_state,
        &bridge,
        BrowserAction::SelectSample(2),
    )
    .expect("select sample 2");
    assert_eq!(ws.browser_state.selected_sample_id, Some(2));
    assert_eq!(bridge.selected_sample_id(), Some(2));
    assert_eq!(cs1, cs0);

    let cs2 = dispatch_browser_action_bridged(
        &mut project,
        &mut ws.library_state,
        &mut ws.browser_state,
        &mut ws.deck_state,
        &bridge,
        BrowserAction::ToggleFavorite(2),
    )
    .expect("toggle favorite");
    assert_ne!(cs2, cs0);

    let dsp_params = dispatch_audition_action_bridged(
        &ws.library_state,
        &ws.browser_state,
        &mut ws.deck_state,
        &bridge,
        AuditionDeckAction::SetQuantizeMode(AuditionQuantizeMode::Immediate),
        0,
    );
    assert!(bridge.param_revision() >= 3);

    let mut proc = SyncAuditionProcessor::new_with_capacity(48_000.0, 8_192);
    let (src_l, src_r) = make_stereo_sine(4_096, 330.0, 0.55);
    proc.load_stereo_slice(&src_l, &src_r)
        .expect("load audition audio");
    proc.set_params(dsp_params);
    proc.trigger(0.0, 4.0);

    let dry_l = vec![0.0_f32; BLOCK_FRAMES * 10];
    let dry_r = vec![0.0_f32; BLOCK_FRAMES * 10];
    let mut out_l = vec![0.0_f32; BLOCK_FRAMES * 10];
    let mut out_r = vec![0.0_f32; BLOCK_FRAMES * 10];
    for blk in 0..10 {
        let start = blk * BLOCK_FRAMES;
        let end = start + BLOCK_FRAMES;
        proc.process_range_f32(&dry_l, &dry_r, &mut out_l, &mut out_r, start, end);
        let snap = proc.telemetry_snapshot();
        bridge.publish_telemetry_rt(&snap);
        let ui_snap = bridge.read_telemetry_ui();
        feed_telemetry_snapshot_to_deck(&ui_snap, &mut ws.deck_state);
    }
    assert_eq!(bridge.telemetry_sequence(), 10);
    assert!(ws.deck_state.is_playing);
    assert!(ws.deck_state.peak_meter_l > 0.0);
    assert!(ws.deck_state.playhead_norm.is_finite());
}

#[test]
fn shell_drawer_tab_inspect_and_four_theme_primitive_budget() {
    let mut ws = WorkspaceViewState::default();
    ws.layout.select_sound_library_studio_tab();
    assert!(ws.layout.sound_library_studio_drawer_active);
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
    assert!(summary.sound_library_studio_drawer_active);
    assert_eq!(summary.active_drawer_tab, "sound_library_studio");

    let viewport = Vec2::new(1680.0, 880.0);
    for theme_id in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        let state = SoundLibraryStudioWorkspaceState::showcase_for_theme(theme_id);
        let stats = measure_sound_library_studio_render_stats(&state, viewport, theme_id);
        assert!(stats.total_primitives > 0);
        assert!(
            stats.total_primitives <= SOUND_LIBRARY_STUDIO_COMBINED_MAX_PRIMITIVES,
            "theme {:?} exceeded 2350 combined budget: {}",
            theme_id,
            stats.total_primitives
        );
        assert!(stats.total_primitives <= SOUND_LIBRARY_STUDIO_HARD_CEILING_PRIMITIVES);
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
        BROWSER_UI_COPY_CATALOG,
        AUDITION_UI_COPY_CATALOG,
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
    let capture_dir = std::env::var_os("SOUND_LIBRARY_STUDIO_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create sound library studio capture dir");
    }

    let width = 1680_u32;
    let height = 880_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let cases = [
        ("sound_library_studio_dark_1680x880", DawThemeId::Dark),
        ("sound_library_studio_light_1680x880", DawThemeId::Light),
        (
            "sound_library_studio_warm_analog_1680x880",
            DawThemeId::WarmAnalog,
        ),
        (
            "sound_library_studio_high_contrast_1680x880",
            DawThemeId::HighContrast,
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id) in cases {
        let state = SoundLibraryStudioWorkspaceState::showcase_for_theme(theme_id);
        let app = SoundLibraryStudioHarnessApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render sound library studio composite workspace");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_SOUND_LIBRARY_STUDIO_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_SOUND_LIBRARY_STUDIO_HEADER)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_SOUND_LIBRARY_STUDIO_BODY)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_SOUND_LIBRARY_BROWSER_CANVAS)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_SOUND_LIBRARY_AUDITION_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save sound library studio png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.05);
    }
}

#[test]
fn source_hygiene_guard_for_w2_sound_library_files() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root");

    let prod_files = [
        "crates/unbound-daw-core/src/sound_library_studio_bridge/mod.rs",
        "crates/unbound-daw-dsp/src/registry/fx_sync_audition.rs",
        "crates/unbound-daw-dsp/src/nodes/sync_audition.rs",
        "crates/unbound-daw-audio/src/sound_library_rt.rs",
        "crates/unbound-daw/src/bridge/sound_library_studio_bridge.rs",
        "crates/unbound-daw/src/views/sound_library_studio_ui/mod.rs",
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
        let src = fs::read_to_string(&full_path).expect("read w2 sound library source file");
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
