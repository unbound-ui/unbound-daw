use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, Rect, Vec2, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::bridge::vocoder_studio_bridge::{
    VocoderStudioLockFreeBridge, build_dsp_params_from_vocoder_state,
    dispatch_vocoder_canvas_action_bridged, dispatch_vocoder_console_action_bridged,
    feed_telemetry_to_vocoder_views, sync_views_from_vocoder_state,
};
use unbound_daw::bridge::{ShellEngineBridge, UiEngineBridge};
use unbound_daw::control::inspect::ControlInspectSummary;
use unbound_daw::views::WorkspaceViewState;
use unbound_daw::views::studio_theme::DawThemeId;
use unbound_daw::views::vocoder_carrier_console_ui::VocoderConsoleAction;
use unbound_daw::views::vocoder_filterbank_canvas_ui::VocoderCanvasAction;
use unbound_daw::views::vocoder_studio_ui::{
    COPY_VOCODER_STUDIO_ACC_HEADER_ZH, COPY_VOCODER_STUDIO_ACC_ROOT_ZH,
    COPY_VOCODER_STUDIO_SUBTITLE_ZH, COPY_VOCODER_STUDIO_TITLE_ZH, KEY_VOCODER_STUDIO_BODY,
    KEY_VOCODER_STUDIO_HEADER, KEY_VOCODER_STUDIO_ROOT, VOCODER_STUDIO_HARD_CEILING,
    VOCODER_STUDIO_TARGET_BUDGET, VocoderStudioWorkspaceState, build_vocoder_studio_view,
    measure_vocoder_studio_render_stats,
};
use unbound_daw_core::NonEmptyString;
use unbound_daw_core::channel_vocoder_model::VocoderStudioState;
use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_daw_core::vocoder_studio_bridge::{
    DEFAULT_VOCODER_SAMPLE_RATE_HZ, apply_commercial_preset_to_studio,
    canonical_vocoder_fingerprint, load_or_default_vocoder_studio_project,
    save_and_verify_vocoder_studio_project,
};
use unbound_daw_dsp::BLOCK_FRAMES;
use unbound_daw_dsp::channel_vocoder_talkbox_dsp::ChannelVocoderTalkboxDsp;

fn make_test_project() -> Project {
    let name = NonEmptyString::new("VocoderStudioW2E2E").expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(124_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

fn synth_modulator_phrase(sample_rate: f32, frames: usize) -> Vec<f32> {
    let mut pcm = vec![0.0_f32; frames];
    for (i, slot) in pcm.iter_mut().enumerate() {
        let t = i as f32 / sample_rate;
        let syllable = 0.5 + 0.5 * (2.0 * std::f32::consts::PI * 3.0 * t).sin();
        *slot = syllable
            * (0.40 * (2.0 * std::f32::consts::PI * 195.0 * t).sin()
                + 0.24 * (2.0 * std::f32::consts::PI * 520.0 * t).sin()
                + 0.16 * (2.0 * std::f32::consts::PI * 1480.0 * t).sin()
                + 0.08 * (2.0 * std::f32::consts::PI * 3100.0 * t).sin());
    }
    pcm
}

struct VocoderStudioHarnessApp {
    state: VocoderStudioWorkspaceState,
    viewport: Vec2,
}

impl VocoderStudioHarnessApp {
    fn new(state: VocoderStudioWorkspaceState, width: f32, height: f32) -> Self {
        Self {
            state,
            viewport: Vec2::new(width, height),
        }
    }
}

impl Application for VocoderStudioHarnessApp {
    type State = VocoderStudioWorkspaceState;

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
        build_vocoder_studio_view(state, self.viewport, builder);
    }
}

#[test]
fn end_to_end_core_planner_bridge_dsp_ui_roundtrip() {
    let mut project = make_test_project();
    let mut studio = VocoderStudioState::default();
    assert!(apply_commercial_preset_to_studio(&mut studio, 8).is_some());

    let digest =
        save_and_verify_vocoder_studio_project(&mut project, &studio).expect("persist vocoder");
    let loaded = load_or_default_vocoder_studio_project(&project).expect("reload vocoder");
    assert_eq!(canonical_vocoder_fingerprint(&loaded).expect("fp"), digest);

    let mut workspace = VocoderStudioWorkspaceState::showcase_for_theme(DawThemeId::Dark);
    workspace.studio_state = loaded;
    sync_views_from_vocoder_state(
        &workspace.studio_state,
        DEFAULT_VOCODER_SAMPLE_RATE_HZ,
        &mut workspace.canvas_state,
        &mut workspace.console_state,
    );

    let bridge = VocoderStudioLockFreeBridge::new();
    let gen0 = bridge.publish_studio_state(&workspace.studio_state);
    assert!(gen0 >= 1);

    dispatch_vocoder_canvas_action_bridged(
        &mut workspace.studio_state,
        &mut workspace.canvas_state,
        &mut workspace.console_state,
        &bridge,
        DEFAULT_VOCODER_SAMPLE_RATE_HZ,
        VocoderCanvasAction::SetBandGainDb {
            band_index: 5,
            gain_db: 6.5,
        },
    );
    dispatch_vocoder_console_action_bridged(
        &mut workspace.studio_state,
        &mut workspace.canvas_state,
        &mut workspace.console_state,
        &bridge,
        DEFAULT_VOCODER_SAMPLE_RATE_HZ,
        VocoderConsoleAction::SetFormantShiftSemitones(3.0),
    );
    assert!(bridge.param_generation() >= 3);
    assert!((workspace.canvas_state.formant_shift_semitones - 3.0).abs() < 1e-4);

    let init_params = build_dsp_params_from_vocoder_state(&workspace.studio_state);
    let mut dsp = ChannelVocoderTalkboxDsp::new(48_000.0);
    dsp.update_params(&init_params);
    dsp.note_on(48, 0.9);
    dsp.note_on(55, 0.85);
    assert!(bridge.apply_pending_params_rt(&mut dsp));

    let pcm = synth_modulator_phrase(48_000.0, BLOCK_FRAMES * 16);
    let zeros = [0.0_f32; BLOCK_FRAMES];
    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];
    for chunk in 0..16 {
        let s = chunk * BLOCK_FRAMES;
        dsp.process_block(
            &pcm[s..s + BLOCK_FRAMES],
            &pcm[s..s + BLOCK_FRAMES],
            &zeros,
            &zeros,
            &mut out_l,
            &mut out_r,
        );
    }
    let telem = dsp.meter_snapshot();
    bridge.push_dsp_telemetry_rt(&telem);
    assert!(bridge.telemetry_generation() >= 1);

    let pulled = bridge.pull_ui_telemetry();
    assert!(pulled.output_peak_l.is_finite());
    feed_telemetry_to_vocoder_views(&pulled, &mut workspace.canvas_state);
    assert!(workspace.canvas_state.sibilance_activity.is_finite());
}

#[test]
fn shell_workspace_tab_registration_and_primitive_budget_gate() {
    let mut ws = WorkspaceViewState::default();
    assert!(!ws.layout.vocoder_studio_drawer_active);
    ws.layout.select_vocoder_studio_tab();
    assert!(ws.layout.vocoder_studio_drawer_active);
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
    assert!(summary.vocoder_studio_drawer_active);
    assert_eq!(summary.active_drawer_tab, "vocoder_studio");

    let viewport = Vec2::new(1600.0, 1080.0);
    for theme_id in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        let state = VocoderStudioWorkspaceState::showcase_for_theme(theme_id);
        let stats = measure_vocoder_studio_render_stats(&state, viewport, theme_id);
        assert!(stats.total_primitives > 0);
        assert!(
            stats.total_primitives <= VOCODER_STUDIO_TARGET_BUDGET,
            "theme {:?} exceeded 2350 combined budget: {}",
            theme_id,
            stats.total_primitives
        );
        assert!(stats.total_primitives <= VOCODER_STUDIO_HARD_CEILING);
    }
}

#[test]
fn offscreen_render_four_themes_visual_acceptance() {
    let capture_dir = std::env::var_os("VOCODER_STUDIO_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create vocoder studio capture dir");
    }

    let width = 1600_u32;
    let height = 1080_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let cases = [
        ("vocoder_studio_dark_1600x1080", DawThemeId::Dark),
        ("vocoder_studio_light_1600x1080", DawThemeId::Light),
        (
            "vocoder_studio_warm_analog_1600x1080",
            DawThemeId::WarmAnalog,
        ),
        (
            "vocoder_studio_high_contrast_1600x1080",
            DawThemeId::HighContrast,
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id) in cases {
        let state = VocoderStudioWorkspaceState::showcase_for_theme(theme_id);
        let app = VocoderStudioHarnessApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render vocoder studio composite workspace");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_VOCODER_STUDIO_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_VOCODER_STUDIO_HEADER)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_VOCODER_STUDIO_BODY)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save vocoder studio png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.05);
    }
}

#[test]
fn source_hygiene_and_copy_guard_for_w2_vocoder_files() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root");

    let prod_files = [
        "crates/unbound-daw-core/src/vocoder_studio_bridge/mod.rs",
        "crates/unbound-daw-dsp/src/registry/fx_channel_vocoder_studio.rs",
        "crates/unbound-daw-dsp/src/nodes/channel_vocoder_studio_adapter.rs",
        "crates/unbound-daw/src/bridge/vocoder_studio_bridge.rs",
        "crates/unbound-daw/src/views/vocoder_studio_ui/mod.rs",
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

    let has_keyword = |text: &str, kw: &str| {
        text.split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .any(|tok| tok == kw)
    };

    for rel in prod_files {
        let full_path = workspace_root.join(rel);
        let src = fs::read_to_string(&full_path).expect("read w2 vocoder source file");
        assert!(
            !src.contains(&forbidden_comment),
            "line comment found in {rel}"
        );
        assert!(
            !src.contains(&forbidden_block),
            "block comment found in {rel}"
        );
        assert!(
            !has_keyword(&src, &forbidden_unsafe),
            "forbidden kw1 found in {rel}"
        );
        assert!(
            !has_keyword(&src, &forbidden_extern),
            "forbidden kw2 found in {rel}"
        );
        assert!(
            !src.contains(&forbidden_hashmap),
            "forbidden map found in {rel}"
        );
        assert!(
            !src.contains(&forbidden_hashset),
            "forbidden set found in {rel}"
        );
        assert!(!src.contains(&forbidden_unwrap), "unwrap found in {rel}");
        assert!(!src.contains(&forbidden_expect), "expect found in {rel}");
        assert!(!src.contains(&forbidden_panic), "panic found in {rel}");
        assert!(!src.contains(&forbidden_rgba), "hardcoded Rgba in {rel}");
    }

    for copy in [
        COPY_VOCODER_STUDIO_TITLE_ZH,
        COPY_VOCODER_STUDIO_SUBTITLE_ZH,
        COPY_VOCODER_STUDIO_ACC_ROOT_ZH,
        COPY_VOCODER_STUDIO_ACC_HEADER_ZH,
    ] {
        assert!(!copy.is_empty());
        assert!(copy.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
        for jargon in [
            "RFC", "Wave-", "VOCODER", "LPC", "ERB", "Bark", "SVF", "ZDF", "PolyBLEP", "FFT",
            "Draw2d", "Rgba", "NaN", "TODO", "FIXME", "M12", "W4", "W5",
        ] {
            assert!(!copy.contains(jargon), "internal jargon {jargon} in {copy}");
        }
    }
}
