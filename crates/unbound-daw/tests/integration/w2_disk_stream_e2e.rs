use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, Rect, Vec2, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::bridge::disk_stream_bridge::{
    build_disk_stream_showcase_hud_state, sync_scale_hud_from_project_state,
    sync_scale_hud_from_rt_telemetry,
};
use unbound_daw::views::scale_viewport_hud_ui::{
    KEY_SCALE_HUD_CANVAS, KEY_SCALE_HUD_ROOT, SCALE_HUD_MAX_PRIMITIVES, ScaleHudState,
    ScaleViewportHudView, UI_COPY_CATALOG, build_scale_viewport_hud_view,
};
use unbound_daw::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};
use unbound_daw::views::timeline::push_track_audio_clips_with_pyramids;
use unbound_daw::views::viewmodel::{MAX_FRAME_PRIMITIVES_BUDGET, TimelineViewState};
use unbound_daw_audio::create_disk_stream_rt_channel;
use unbound_daw_core::NonEmptyString;
use unbound_daw_core::audio_clip::{AudioClip, AudioFadeCurve};
use unbound_daw_core::disk_stream_bridge::{
    DiskStreamAssetCacheRecord, DiskStreamProjectState, disk_stream_health_check,
    load_project_disk_stream_optional, store_project_disk_stream_optional,
};
use unbound_daw_core::disk_stream_cache::{
    MAX_CONCURRENT_TRACK_STREAMS, MemoryWatermarkPolicy, PrefetchWindowPolicy, STREAM_BLOCK_FRAMES,
};
use unbound_daw_core::id::{AudioAssetId, AudioClipId, PatchNodeId, TrackId};
use unbound_daw_core::model::{BusTarget, GainDb, Pan, Project, Track};
use unbound_daw_core::patch::{NodeKindId, PatchGraph, PatchNode};
use unbound_daw_core::peak_pyramid::{PEAK_LOD_LEVELS, PeakContentFingerprint, PeakLodBucket};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, Tick, TickDuration, TimeSignature, Timebase};
use unbound_daw_core::{TrackFreezeState, TrackRecordArm};
use unbound_daw_dsp::disk_stream_engine_dsp::{
    DiskStreamAssetBacking, DiskStreamPlaybackEngine, DiskStreamTrackSpec,
    load_or_rebuild_peak_pyramid,
};
use unbound_daw_dsp::stream_prefetch_dsp::RtStreamAdapterConfig;
use unbound_daw_dsp::{BLOCK_FRAMES, NODE_KIND_OUTPUT};

fn make_test_project_with_audio_clip(asset_id: AudioAssetId) -> Project {
    let name = NonEmptyString::new("DiskStreamW2E2E".to_string()).expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    let mut project = Project::new(name, tb);
    let track_id = TrackId::new(1);
    let clip_id = AudioClipId::new(1);
    let mut audio_clips = BTreeMap::new();
    audio_clips.insert(
        clip_id,
        AudioClip {
            id: clip_id,
            asset_id,
            name: NonEmptyString::new("长音频流片段".to_string()).expect("clip name"),
            start: Tick::new(0),
            duration: TickDuration::new(96_000).expect("duration"),
            source_offset_frames: 0,
            gain_db: GainDb::new(0.0).expect("gain"),
            fade_in_ticks: 480,
            fade_out_ticks: 480,
            fade_curve: AudioFadeCurve::EqualPower,
            muted: false,
            stretch_mode: Default::default(),
            stretch_ratio_milli: Default::default(),
            source_bpm_milli: None,
            extra_fields: BTreeMap::new(),
        },
    );
    let track = Track {
        id: track_id,
        name: NonEmptyString::new("流式主轨".to_string()).expect("track name"),
        mute: false,
        solo: false,
        gain_db: GainDb::new(0.0).expect("gain"),
        pan: Pan::new(0.0).expect("pan"),
        color_index: 2,
        output_target: BusTarget::Master,
        sends: BTreeMap::new(),
        record_arm: TrackRecordArm::default(),
        patch: PatchGraph::new(PatchNode {
            id: PatchNodeId::new(1),
            kind: NodeKindId::new(NODE_KIND_OUTPUT).expect("output"),
            bypass: false,
            params: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        }),
        clips: BTreeMap::new(),
        audio_clips,
        freeze_state: TrackFreezeState::default(),
        extra_fields: BTreeMap::new(),
    };
    project.tracks.insert(track_id, track);
    project
}

struct DiskStreamHudHarnessApp {
    state: ScaleHudState,
    viewport: Vec2,
}

impl DiskStreamHudHarnessApp {
    fn new(state: ScaleHudState, width: f32, height: f32) -> Self {
        Self {
            state,
            viewport: Vec2::new(width, height),
        }
    }
}

impl Application for DiskStreamHudHarnessApp {
    type State = ScaleHudState;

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
        let _ = build_scale_viewport_hud_view(state, self.viewport, builder);
    }
}

#[test]
fn end_to_end_core_dsp_audio_waveform_lod_and_hud_wiring() {
    let asset_id = AudioAssetId::new(1);
    let mut project = make_test_project_with_audio_clip(asset_id);

    let total_frames = STREAM_BLOCK_FRAMES * 16;
    let mut left = Vec::with_capacity(total_frames);
    let mut right = Vec::with_capacity(total_frames);
    for i in 0..total_frames {
        let t = i as f32 / 48_000.0;
        left.push((std::f32::consts::TAU * 261.63 * t).sin() * 0.45);
        right.push((std::f32::consts::TAU * 329.63 * t).sin() * 0.42);
    }
    let fp = PeakContentFingerprint {
        content_hash_fnv1a: 0x1020_3040_5060_7080,
        source_file_bytes: (total_frames * 8) as u64,
        source_mtime_secs: 1_760_300_000,
    };

    let peak_report = load_or_rebuild_peak_pyramid(None, fp, 48_000, 2, &left, &right)
        .expect("build peak pyramid");
    assert!(peak_report.rebuilt);

    let mut project_state = DiskStreamProjectState::default();
    project_state.asset_records.insert(
        asset_id.get(),
        DiskStreamAssetCacheRecord {
            asset_id: asset_id.get(),
            fingerprint: fp,
            udpeak_checksum_crc32: peak_report.udpeak_crc32,
            total_frames: total_frames as u64,
            sample_rate_hz: 48_000,
            channels: 2,
            udpeak_relative_path: ".udaw-cache/asset_1.udpeak".to_string(),
            corrupted_rebuilds: 0,
        },
    );
    let cs = store_project_disk_stream_optional(&mut project, Some(&project_state))
        .expect("persist disk stream state");
    assert_ne!(cs, 0);
    let reloaded = load_project_disk_stream_optional(&project)
        .expect("reload")
        .expect("present");
    assert_eq!(reloaded, project_state);
    assert!(disk_stream_health_check(&project).checksum_valid);

    let mut sources = BTreeMap::new();
    sources.insert(
        asset_id.get(),
        DiskStreamAssetBacking::from_stereo_vecs(asset_id.get(), 48_000, left, right),
    );
    let mut specs = Vec::with_capacity(MAX_CONCURRENT_TRACK_STREAMS);
    for idx in 0..MAX_CONCURRENT_TRACK_STREAMS {
        specs.push(DiskStreamTrackSpec::new(
            (idx as u32) + 1,
            asset_id.get(),
            total_frames as u64,
        ));
    }
    let mut engine = DiskStreamPlaybackEngine::new(
        48_000,
        BLOCK_FRAMES,
        MemoryWatermarkPolicy::default(),
        PrefetchWindowPolicy::default(),
        RtStreamAdapterConfig::default(),
        &specs,
    )
    .expect("engine");
    let _ = engine.pump_prefetch_tick(&sources);

    let (mut rt_proc, mut ui_rx) = create_disk_stream_rt_channel(Box::new(engine));
    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];
    for _ in 0..8 {
        let _ = rt_proc.process_rt_block(&mut out_l, &mut out_r);
    }
    let rt_snap = ui_rx.pull_latest();
    assert_eq!(rt_snap.total_underrun_events, 0);
    assert_eq!(rt_snap.active_track_count, MAX_CONCURRENT_TRACK_STREAMS);

    let mut pyramid_cache = BTreeMap::new();
    pyramid_cache.insert(asset_id, peak_report.pyramid);
    let track = project.tracks.values().next().expect("track");
    let mut scratch: Vec<PeakLodBucket> = Vec::with_capacity(256);
    let zoom_scales = [1.5_f32, 0.35_f32, 0.08_f32, 0.02_f32, 0.004_f32];
    let mut last_tier = 0usize;
    for ppt in zoom_scales {
        let view_state = TimelineViewState {
            pixels_per_tick: ppt,
            ..TimelineViewState::default()
        };
        let mut cmds = Vec::new();
        let stats = push_track_audio_clips_with_pyramids(
            &mut cmds,
            &project,
            track,
            24.0,
            72.0,
            &view_state,
            0,
            96_000,
            1200.0,
            Some(&pyramid_cache),
            None,
            true,
            128,
            true,
            &mut scratch,
        );
        assert!(stats.columns_drawn > 0);
        assert!(cmds.len() <= MAX_FRAME_PRIMITIVES_BUDGET);
        last_tier = stats.selected_lod_tier;
    }

    let mut hud = ScaleHudState::default();
    sync_scale_hud_from_project_state(&reloaded, &mut hud);
    sync_scale_hud_from_rt_telemetry(&rt_snap, last_tier, [1.0; PEAK_LOD_LEVELS], &mut hud);
    assert_eq!(hud.active_track_count, MAX_CONCURRENT_TRACK_STREAMS);
    assert_eq!(hud.total_underruns, 0);
    assert_eq!(hud.active_lod_tier, last_tier);
}

#[test]
fn four_theme_primitive_budget_and_chinese_copy_guard() {
    let forbidden = [
        "LOD",
        "Cache",
        "RingBuffer",
        "Viewport",
        "AssetId",
        "HUD",
        "Wave-1",
        "Wave-2",
        "RFC",
        "Draw2d",
        "Rgba",
        "NaN",
        "struct",
        "enum",
    ];
    for &entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty(), "empty UI copy entry");
        for term in forbidden {
            assert!(
                !entry.contains(term),
                "forbidden internal jargon '{term}' found in UI copy '{entry}'"
            );
        }
    }

    let rect = Rect::new(0.0, 0.0, 1280.0, 720.0);
    for theme_id in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        let state = build_disk_stream_showcase_hud_state(theme_id);
        let theme = StudioThemeTokens::for_theme(theme_id);
        let mut cmds = Vec::new();
        let stats = ScaleViewportHudView::render_with_stats(&mut cmds, rect, theme, &state);
        assert!(stats.total_primitives > 0);
        assert!(
            stats.total_primitives <= SCALE_HUD_MAX_PRIMITIVES,
            "theme {:?} exceeded 2400 budget: {}",
            theme_id,
            stats.total_primitives
        );
    }
}

#[test]
fn offscreen_render_four_themes_visual_acceptance() {
    let capture_dir = std::env::var_os("DISK_STREAM_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create disk stream capture dir");
    }

    let width = 1280_u32;
    let height = 720_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let cases = [
        ("disk_stream_hud_dark_1280x720", DawThemeId::Dark),
        ("disk_stream_hud_light_1280x720", DawThemeId::Light),
        (
            "disk_stream_hud_warm_analog_1280x720",
            DawThemeId::WarmAnalog,
        ),
        (
            "disk_stream_hud_high_contrast_1280x720",
            DawThemeId::HighContrast,
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id) in cases {
        let state = build_disk_stream_showcase_hud_state(theme_id);
        let app = DiskStreamHudHarnessApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render disk stream hud workspace");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_SCALE_HUD_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_SCALE_HUD_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save disk stream hud png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.05);
    }
}

#[test]
fn source_hygiene_guard_for_w2_disk_stream_files() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root");

    let prod_files = [
        "crates/unbound-daw-core/src/disk_stream_bridge/mod.rs",
        "crates/unbound-daw-dsp/src/disk_stream_engine_dsp/mod.rs",
        "crates/unbound-daw-audio/src/disk_stream_rt.rs",
        "crates/unbound-daw/src/bridge/disk_stream_bridge.rs",
        "crates/unbound-daw/src/views/timeline/waveform.rs",
    ];

    let forbidden_comment = ["/", "/"].concat();
    let forbidden_block = ["/", "*"].concat();
    let forbidden_unsafe = ["un", "safe"].concat();
    let forbidden_extern_space = ["ex", "tern "].concat();
    let forbidden_extern_quote = ["ex", "tern\""].concat();
    let forbidden_hashmap = ["Hash", "Map"].concat();
    let forbidden_hashset = ["Hash", "Set"].concat();
    let forbidden_unwrap = [".un", "wrap("].concat();
    let forbidden_expect = [".ex", "pect("].concat();
    let forbidden_panic = ["pa", "nic!("].concat();
    let forbidden_rgba = ["Draw2dColor::", "Rgba"].concat();
    let forbidden_rgba8 = ["Rgba8::", "new"].concat();

    for rel in prod_files {
        let full_path = workspace_root.join(rel);
        let src = fs::read_to_string(&full_path).expect("read w2 disk stream source file");
        assert!(!src.contains(&forbidden_comment), "line comment in {rel}");
        assert!(!src.contains(&forbidden_block), "block comment in {rel}");
        assert!(!src.contains(&forbidden_unsafe), "unsafe in {rel}");
        assert!(
            !src.contains(&forbidden_extern_space) && !src.contains(&forbidden_extern_quote),
            "extern in {rel}"
        );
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
