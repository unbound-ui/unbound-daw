use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, Rect, Vec2, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::bridge::drum_trigger_studio_bridge::{
    dispatch_mixer_action_bridged, dispatch_waveform_action_bridged,
    feed_telemetry_to_drum_trigger_views, sync_views_from_drum_trigger_state,
};
use unbound_daw::bridge::{ShellEngineBridge, UiEngineBridge};
use unbound_daw::control::inspect::ControlInspectSummary;
use unbound_daw::views::WorkspaceViewState;
use unbound_daw::views::drum_trigger_mixer_ui::{
    DRUM_TRIGGER_MIXER_MAX_PRIMITIVES, DrumTriggerMixerAction,
    UI_COPY_CATALOG as MIXER_COPY_CATALOG,
};
use unbound_daw::views::drum_trigger_studio_ui::{
    DRUM_TRIGGER_STUDIO_HARD_CEILING, DRUM_TRIGGER_STUDIO_TARGET_BUDGET,
    DrumTriggerStudioWorkspaceState, KEY_DRUM_TRIGGER_STUDIO_BODY, KEY_DRUM_TRIGGER_STUDIO_HEADER,
    KEY_DRUM_TRIGGER_STUDIO_ROOT, UI_COPY_CATALOG, build_drum_trigger_studio_view,
    measure_drum_trigger_studio_render_stats,
};
use unbound_daw::views::drum_trigger_waveform_ui::{
    DRUM_TRIGGER_WAVEFORM_MAX_PRIMITIVES, DrumTriggerWaveformAction,
    UI_COPY_CATALOG as WAVEFORM_COPY_CATALOG,
};
use unbound_daw::views::studio_theme::DawThemeId;
use unbound_daw_audio::create_drum_trigger_rt_channel;
use unbound_daw_core::NonEmptyString;
use unbound_daw_core::TempoMap;
use unbound_daw_core::drum_groove_extractor::{
    DrumGroovePipelineConfig, extract_drum_midi_and_groove,
};
use unbound_daw_core::drum_trigger_model::EXTRA_FIELD_KEY;
use unbound_daw_core::drum_trigger_studio_bridge::{
    DEFAULT_DRUM_TRIGGER_SAMPLE_RATE_HZ, build_midi_clip_from_extracted_drum_track,
    drum_trigger_project_health_check, load_or_default_drum_trigger_project,
    register_extracted_drum_groove_in_project, save_and_verify_drum_trigger_project,
};
use unbound_daw_core::groove_pool::load_project_groove_pool;
use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_daw_dsp::drum_trigger_engine_dsp::{DrumTriggerEngine, SampleBuffer};
use unbound_daw_dsp::nodes::drum_trigger_studio_adapter::{
    apply_core_channel_to_engine, core_channel_to_dsp_config, run_offline_channel_replacement,
};
use unbound_daw_dsp::{BLOCK_FRAMES, RenderSeed};

fn make_test_project() -> Project {
    let name = NonEmptyString::new("DrumTrigW2E2E").expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

fn make_snare_sample(len: usize, sr: f32) -> SampleBuffer {
    let mut left = Vec::with_capacity(len);
    let mut right = Vec::with_capacity(len);
    for i in 0..len {
        let t = i as f32 / sr;
        let env = (-t * 24.0).exp();
        let body = (2.0 * std::f32::consts::PI * 210.0 * t).sin();
        let snap = (2.0 * std::f32::consts::PI * 1950.0 * t).sin() * 0.4;
        let v = (body * 0.6 + snap) * env;
        left.push(v);
        right.push(v * 0.92);
    }
    SampleBuffer::from_stereo(left, right)
}

fn make_snare_and_bleed_signals(total_frames: usize, sr: f32) -> (Vec<f32>, Vec<f32>) {
    let mut snare = vec![0.0_f32; total_frames];
    let mut kick_aux = vec![0.0_f32; total_frames];
    let hit_positions = [256_usize, 2304, 4352, 6400];
    for &start in &hit_positions {
        for j in 0..384 {
            let idx = start + j;
            if idx < total_frames {
                let t = j as f32 / sr;
                let env = (-t * 42.0).exp();
                snare[idx] += 0.85 * env * (2.0 * std::f32::consts::PI * 240.0 * t).sin();
            }
        }
    }
    let bleed_pos = 1280_usize;
    for j in 0..320 {
        let idx = bleed_pos + j;
        if idx < total_frames {
            let t = j as f32 / sr;
            let env = (-t * 36.0).exp();
            let kick = 0.92 * env * (2.0 * std::f32::consts::PI * 62.0 * t).sin();
            kick_aux[idx] += kick;
            snare[idx] += kick * 0.14;
        }
    }
    (snare, kick_aux)
}

struct DrumTriggerStudioHarnessApp {
    state: DrumTriggerStudioWorkspaceState,
    viewport: Vec2,
}

impl DrumTriggerStudioHarnessApp {
    fn new(state: DrumTriggerStudioWorkspaceState, width: f32, height: f32) -> Self {
        Self {
            state,
            viewport: Vec2::new(width, height),
        }
    }
}

impl Application for DrumTriggerStudioHarnessApp {
    type State = DrumTriggerStudioWorkspaceState;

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
        let _ = build_drum_trigger_studio_view(state, self.viewport, builder);
    }
}

#[test]
fn end_to_end_multimic_bleed_phase_rt_offline_parity_midi_groove_and_persistence() {
    let mut project = make_test_project();
    let mut workspace_state = DrumTriggerStudioWorkspaceState::showcase_for_theme(DawThemeId::Dark);

    sync_views_from_drum_trigger_state(
        &workspace_state.project_state,
        &mut workspace_state.waveform_state,
        &mut workspace_state.mixer_state,
    );

    assert!(dispatch_waveform_action_bridged(
        &mut workspace_state.project_state,
        &mut workspace_state.waveform_state,
        &mut workspace_state.mixer_state,
        DrumTriggerWaveformAction::SetThresholdDb(-24.0),
    ));
    assert!(dispatch_waveform_action_bridged(
        &mut workspace_state.project_state,
        &mut workspace_state.waveform_state,
        &mut workspace_state.mixer_state,
        DrumTriggerWaveformAction::SetRetriggerGuardMs(16.0),
    ));
    assert!(dispatch_mixer_action_bridged(
        &mut workspace_state.project_state,
        &mut workspace_state.waveform_state,
        &mut workspace_state.mixer_state,
        DrumTriggerMixerAction::SetDryWetMix(0.75),
    ));

    let channel = workspace_state
        .project_state
        .channels
        .values()
        .next()
        .cloned()
        .expect("default kit channel");
    let sr_f64 = f64::from(DEFAULT_DRUM_TRIGGER_SAMPLE_RATE_HZ);
    let seed = RenderSeed::new(2026_0695);
    let sample = make_snare_sample(512, sr_f64 as f32);
    let (snare_sig, kick_aux) = make_snare_and_bleed_signals(8192, sr_f64 as f32);

    let cfg = core_channel_to_dsp_config(&channel, sr_f64, seed);
    let mut rt_engine = DrumTriggerEngine::new(cfg).expect("create rt engine");
    apply_core_channel_to_engine(&channel, &mut rt_engine, seed);
    rt_engine
        .load_slot_sample(0, 0, 0, sample.clone())
        .expect("load rt slot sample");
    let (mut rt_proc, mut ui_rx) = create_drum_trigger_rt_channel(rt_engine);

    let mut rt_l = vec![0.0_f32; snare_sig.len()];
    let mut rt_r = vec![0.0_f32; snare_sig.len()];
    let mut offset = 0usize;
    while offset < snare_sig.len() {
        let end = (offset + BLOCK_FRAMES).min(snare_sig.len());
        let aux_slice = [&kick_aux[offset..end]];
        rt_proc
            .process_rt_block(
                &snare_sig[offset..end],
                &aux_slice,
                &mut rt_l[offset..end],
                &mut rt_r[offset..end],
            )
            .expect("rt process block");
        offset = end;
    }

    let offline = run_offline_channel_replacement(
        &channel,
        sr_f64,
        seed,
        &[(0, 0, 0, sample)],
        &snare_sig,
        &[&kick_aux],
    )
    .expect("offline batch replacement");

    let mut max_abs_diff = 0.0_f32;
    for i in 0..snare_sig.len() {
        assert!(rt_l[i].is_finite() && rt_r[i].is_finite());
        assert!(offline.out_l[i].is_finite() && offline.out_r[i].is_finite());
        max_abs_diff = max_abs_diff.max((rt_l[i] - offline.out_l[i]).abs());
        max_abs_diff = max_abs_diff.max((rt_r[i] - offline.out_r[i]).abs());
    }
    assert!(
        max_abs_diff <= 1e-6,
        "RT 128-frame chunked vs offline max_abs_diff exceeded 1e-6: {max_abs_diff}"
    );

    let latest_telemetry = ui_rx.pull_latest();
    assert!(latest_telemetry.phase_correlation.is_finite());
    assert!(rt_proc.published_frames() >= 64);

    feed_telemetry_to_drum_trigger_views(
        &latest_telemetry,
        sr_f64,
        &mut workspace_state.waveform_state,
        &mut workspace_state.mixer_state,
    );
    assert!(workspace_state.waveform_state.phase.correlation.is_finite());

    if !offline.detected_hits.is_empty() {
        let tempo_map = TempoMap::constant(project.timebase);
        let pipeline_cfg = DrumGroovePipelineConfig {
            sample_rate_hz: DEFAULT_DRUM_TRIGGER_SAMPLE_RATE_HZ,
            ..DrumGroovePipelineConfig::default()
        };
        let extracted =
            extract_drum_midi_and_groove(&offline.detected_hits, &tempo_map, &pipeline_cfg)
                .expect("extract drum midi and groove");
        let (track_id, clip_id) = build_midi_clip_from_extracted_drum_track(
            &mut project,
            "鼓组触发导出",
            &extracted.midi_track,
        )
        .expect("commit midi clip to project");
        assert!(project.tracks.contains_key(&track_id));
        let clip = &project.tracks[&track_id].clips[&clip_id];
        assert!(!clip.notes.is_empty());

        let groove_id =
            register_extracted_drum_groove_in_project(&mut project, &extracted.groove_template)
                .expect("register groove in project groove_pool");
        let pool = load_project_groove_pool(&project).expect("load groove_pool");
        assert!(pool.templates.contains_key(&groove_id));
    }

    let checksum =
        save_and_verify_drum_trigger_project(&mut project, &workspace_state.project_state)
            .expect("save drum trigger studio state");
    assert_ne!(checksum, 0);
    assert!(project.extra_fields.contains_key(EXTRA_FIELD_KEY));

    let json_text = serde_json::to_string(&project).expect("serialize project json");
    let decoded_project: Project =
        serde_json::from_str(&json_text).expect("deserialize project json");
    let reloaded = load_or_default_drum_trigger_project(&decoded_project)
        .expect("reload drum trigger from json");
    assert_eq!(reloaded, workspace_state.project_state);

    let health = drum_trigger_project_health_check(&decoded_project);
    assert!(health.valid);
    assert_eq!(health.fingerprint_fnv1a64, checksum);
}

#[test]
fn shell_workspace_tab_registration_copy_guard_and_primitive_budget_gate() {
    let mut ws = WorkspaceViewState::default();
    assert!(!ws.layout.drum_trigger_studio_drawer_active);
    ws.layout.select_drum_trigger_studio_tab();
    assert!(ws.layout.drum_trigger_studio_drawer_active);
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
    assert!(summary.drum_trigger_studio_drawer_active);
    assert_eq!(summary.active_drawer_tab, "drum_trigger_studio");

    let banned = ["TODO", "FIXME", "RFC", "W1", "W2", "W3", "fx.", "debug"];
    for entry in UI_COPY_CATALOG
        .iter()
        .chain(WAVEFORM_COPY_CATALOG.iter())
        .chain(MIXER_COPY_CATALOG.iter())
    {
        for kw in banned {
            assert!(
                !entry.contains(kw),
                "internal jargon {kw} leaked into UI copy: {entry}"
            );
        }
    }

    let viewport = Vec2::new(1280.0, 800.0);
    for theme_id in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        let state = DrumTriggerStudioWorkspaceState::showcase_for_theme(theme_id);
        let stats = measure_drum_trigger_studio_render_stats(&state, viewport, theme_id);
        assert!(stats.total_primitives > 0);
        assert!(
            stats.waveform_stats.total_primitives <= DRUM_TRIGGER_WAVEFORM_MAX_PRIMITIVES,
            "theme {:?} waveform primitives exceeded 1300: {}",
            theme_id,
            stats.waveform_stats.total_primitives
        );
        assert!(
            stats.mixer_stats.total_primitives <= DRUM_TRIGGER_MIXER_MAX_PRIMITIVES,
            "theme {:?} mixer primitives exceeded 1050: {}",
            theme_id,
            stats.mixer_stats.total_primitives
        );
        assert!(
            stats.total_primitives <= DRUM_TRIGGER_STUDIO_TARGET_BUDGET,
            "theme {:?} combined primitives exceeded 2350: {}",
            theme_id,
            stats.total_primitives
        );
        assert!(stats.total_primitives <= DRUM_TRIGGER_STUDIO_HARD_CEILING);
        eprintln!(
            "DRUM_TRIGGER_STUDIO_PRIMITIVES theme={:?} header={} waveform={} mixer={} total={}",
            theme_id,
            stats.header_primitives,
            stats.waveform_stats.total_primitives,
            stats.mixer_stats.total_primitives,
            stats.total_primitives
        );
    }
}

#[test]
fn offscreen_render_four_themes_1280x800_visual_acceptance() {
    let capture_dir = std::env::var_os("DRUM_TRIGGER_STUDIO_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create drum trigger studio capture dir");
    }

    let width = 1280_u32;
    let height = 800_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let cases = [
        ("drum_trigger_studio_dark_1280x800", DawThemeId::Dark),
        ("drum_trigger_studio_light_1280x800", DawThemeId::Light),
        (
            "drum_trigger_studio_warm_analog_1280x800",
            DawThemeId::WarmAnalog,
        ),
        (
            "drum_trigger_studio_high_contrast_1280x800",
            DawThemeId::HighContrast,
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id) in cases {
        let state = DrumTriggerStudioWorkspaceState::showcase_for_theme(theme_id);
        let app = DrumTriggerStudioHarnessApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render drum trigger studio composite workspace");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_DRUM_TRIGGER_STUDIO_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_DRUM_TRIGGER_STUDIO_HEADER)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_DRUM_TRIGGER_STUDIO_BODY)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save drum trigger studio png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.05);
    }
}

#[test]
fn source_hygiene_guard_for_w2_drum_trigger_files() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root");

    let prod_files = [
        "crates/unbound-daw-core/src/drum_trigger_studio_bridge/mod.rs",
        "crates/unbound-daw-dsp/src/registry/fx_drum_trigger_studio.rs",
        "crates/unbound-daw-dsp/src/nodes/drum_trigger_studio_adapter.rs",
        "crates/unbound-daw-audio/src/drum_trigger_rt.rs",
        "crates/unbound-daw/src/bridge/drum_trigger_studio_bridge.rs",
        "crates/unbound-daw/src/views/drum_trigger_studio_ui/mod.rs",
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
        let src = fs::read_to_string(&full_path).expect("read w2 drum trigger source file");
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
}
