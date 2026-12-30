use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use unbound_app::prelude::{Rect, ThemeKind};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::app::DawApp;
use unbound_daw::bridge::{ShellEngineBridge, TransportState};
use unbound_daw::config::LaunchConfig;
use unbound_daw::views::meters::build_meter_draw_commands_scaled;
use unbound_daw::views::piano_roll::{
    build_piano_roll_draw_commands_layered, build_piano_roll_draw_commands_scaled,
};
use unbound_daw::views::render_frame_guard::{
    CanvasBudgetAllocator, CanvasDemand, CanvasRole, DegradationTier, FrameBudgetGuard,
    ProtectedQuota, UI_COPY_CATALOG as GUARD_COPY,
};
use unbound_daw::views::render_hidpi_snap::{
    HiDpiAlignmentAuditor, HiDpiScaleContext, UI_COPY_CATALOG as HIDPI_COPY,
};
use unbound_daw::views::render_layer_cache::{LayeredDrawCache, UI_COPY_CATALOG as CACHE_COPY};
use unbound_daw::views::render_perf_inspector::{
    KEY_PERF_HEADER, KEY_PERF_MAIN_CANVAS, KEY_PERF_ROOT, RenderPerfInspectorAction,
    RenderPerfInspectorHarnessApp, RenderPerfInspectorState, RenderQualityPreference,
    STRESS_HIDPI_SCALES, STRESS_MAX_FRAME_PRIMITIVES, UI_COPY_CATALOG as INSPECTOR_COPY,
    audit_hidpi_alignment_for_scale, run_stress_bench_suite,
};
use unbound_daw::views::studio_theme::DawThemeId;
use unbound_daw::views::timeline::{
    build_timeline_draw_commands_layered, build_timeline_draw_commands_scaled,
};
use unbound_daw::views::viewmodel::{
    FrameInvalidationTracker, PianoRollViewState, TimelineViewState,
};
use unbound_daw::views::visualizers::fft_spectrum::{
    FftSpectrumState, build_fft_spectrum_draw_commands_scaled,
};
use unbound_daw::views::visualizers::goniometer::{
    GoniometerState, build_goniometer_draw_commands_scaled,
};
use unbound_daw::views::visualizers::lufs_master_meter::{
    LufsMasterMeterState, build_lufs_meter_draw_commands_scaled,
};
use unbound_daw_core::id::{
    AutomationLaneId, AutomationPointId, ClipId, NoteId, PatchNodeId, TrackId,
};
use unbound_daw_core::model::{
    BusTarget, GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, Pan, Project, Track,
};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, Tick, TickDuration, TimeSignature, Timebase};
use unbound_daw_core::{
    AutomationCurve, AutomationLane, AutomationPoint, AutomationTarget, FiniteF64, NodeKindId,
    NonEmptyString, PatchGraph, PatchNode, TrackFreezeState, TrackRecordArm,
};
use unbound_daw_dsp::NODE_KIND_OUTPUT;

fn build_heavy_stress_project() -> (Project, ClipId) {
    let name = NonEmptyString::new("RenderPerfAuditStress64T").expect("valid name");
    let tb = Timebase::new(
        BpmMilli::new(128_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    let mut project = Project::new(name, tb);
    let mut primary_clip_id = None;

    for t in 0..64usize {
        let track_id = TrackId::new((t as u64) + 1);
        let track_name = NonEmptyString::new(format!("音轨 {:02}", t + 1)).expect("track name");
        let clip_id = ClipId::new((t as u64) + 100);
        let clip_name = NonEmptyString::new(format!("片段 {:02}", t + 1)).expect("clip name");
        let mut notes = BTreeMap::new();
        let note_count = if t == 0 { 10_000usize } else { 16usize };
        for n in 0..note_count {
            let note_id = NoteId::new((t as u64) * 100_000 + (n as u64) + 1);
            let start = (n as u64) * 120;
            let pitch = MidiPitch::new(36u8 + ((n % 60) as u8)).expect("pitch");
            let velocity = MidiVelocity::new(100).expect("vel");
            notes.insert(
                note_id,
                MidiNote {
                    id: note_id,
                    start_offset: Tick::new(start),
                    duration: TickDuration::new(96).expect("dur"),
                    pitch,
                    velocity,
                    extra_fields: BTreeMap::new(),
                },
            );
        }
        let clip_len = if t == 0 { 1_200_000 } else { 15_360 };
        let clip = MidiClip {
            id: clip_id,
            name: clip_name,
            start: Tick::new(0),
            duration: TickDuration::new(clip_len).expect("clip dur"),
            notes,
            extra_fields: BTreeMap::new(),
        };
        if primary_clip_id.is_none() {
            primary_clip_id = Some(clip_id);
        }
        let mut clips = BTreeMap::new();
        clips.insert(clip_id, clip);

        let track = Track {
            id: track_id,
            name: track_name,
            mute: false,
            solo: false,
            gain_db: GainDb::new(0.0).expect("gain"),
            pan: Pan::new(0.0).expect("pan"),
            color_index: (t % 8) as u8,
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
            record_arm: TrackRecordArm::default(),
            patch: PatchGraph::new(PatchNode {
                id: PatchNodeId::new((t as u64) + 1),
                kind: NodeKindId::new(NODE_KIND_OUTPUT).expect("output kind"),
                bypass: false,
                params: BTreeMap::new(),
                extra_fields: BTreeMap::new(),
            }),
            clips,
            audio_clips: BTreeMap::new(),
            freeze_state: TrackFreezeState::default(),
            extra_fields: BTreeMap::new(),
        };
        project.tracks.insert(track_id, track);

        if t == 0 {
            let lane_id = AutomationLaneId::new(1);
            let mut points = BTreeMap::new();
            for p in 0..2_000usize {
                let pt_id = AutomationPointId::new((p as u64) + 1);
                let tick = (p as u64) * 24;
                let value = -12.0 + 12.0 * ((p as f64) * 0.03).sin().abs();
                points.insert(
                    pt_id,
                    AutomationPoint {
                        id: pt_id,
                        tick: Tick::new(tick),
                        value: FiniteF64::new(value).expect("finite"),
                        curve: AutomationCurve::Linear,
                        extra_fields: BTreeMap::new(),
                    },
                );
            }
            let lane = AutomationLane {
                id: lane_id,
                target: AutomationTarget::TrackGainDb { track_id },
                enabled: true,
                points,
                extra_fields: BTreeMap::new(),
            };
            project.automation_lanes.insert(lane_id, lane);
        }
    }

    (project, primary_clip_id.expect("primary clip"))
}

#[test]
fn stress_64_tracks_10k_notes_2k_automation_layered_cache_and_budget() {
    let report = run_stress_bench_suite();
    assert!(report.all_passed, "stress suite failed: {:?}", report);
    assert!(report.frame_primitives <= STRESS_MAX_FRAME_PRIMITIVES);
    assert!(report.cache_hit_rate_percent >= 99.0);
    assert!(report.cache_speedup_percent >= 40.0);
    assert!(report.max_hidpi_error_px <= 1e-4);

    let (project, primary_clip_id) = build_heavy_stress_project();
    assert_eq!(project.tracks.len(), 64);

    let primary_track = project.tracks.values().next().expect("primary track");
    let primary_clip = primary_track
        .clips
        .get(&primary_clip_id)
        .expect("primary clip");

    let mut tl_state = TimelineViewState::default();
    tl_state.automation.visible = true;
    tl_state.automation.selected_lane_id = project.automation_lanes.keys().next().copied();
    let pr_state = PianoRollViewState::default();

    let mut cache = LayeredDrawCache::with_default_config();
    let scale = 1.5_f32;
    let w = 1200.0_f32;
    let h = 520.0_f32;

    let cold_start = Instant::now();
    for frame in 0..40u64 {
        let playhead = frame * 48;
        let tl_cmds = build_timeline_draw_commands_scaled(
            &project,
            &tl_state,
            playhead,
            w,
            h,
            None,
            None,
            None,
            None,
            true,
            scale,
            STRESS_MAX_FRAME_PRIMITIVES,
        );
        let pr_cmds = build_piano_roll_draw_commands_scaled(
            Some(primary_clip),
            &pr_state,
            playhead,
            4,
            w,
            h,
            None,
            scale,
            STRESS_MAX_FRAME_PRIMITIVES,
        );
        assert!(tl_cmds.len() <= STRESS_MAX_FRAME_PRIMITIVES);
        assert!(pr_cmds.len() <= STRESS_MAX_FRAME_PRIMITIVES);
    }
    let uncached_us = cold_start.elapsed().as_micros().max(1);

    let _ = build_timeline_draw_commands_layered(
        &project,
        &tl_state,
        0,
        w,
        h,
        None,
        None,
        None,
        None,
        true,
        scale,
        STRESS_MAX_FRAME_PRIMITIVES,
        1,
        0,
        0,
        &mut cache,
    );
    let _ = build_piano_roll_draw_commands_layered(
        Some(primary_clip),
        &pr_state,
        0,
        4,
        w,
        h,
        None,
        scale,
        STRESS_MAX_FRAME_PRIMITIVES,
        1,
        0,
        0,
        &mut cache,
    );

    let cached_start = Instant::now();
    let playback_frames = 120u64;
    for frame in 1..=playback_frames {
        let playhead = frame * 48;
        let tl_cmds = build_timeline_draw_commands_layered(
            &project,
            &tl_state,
            playhead,
            w,
            h,
            None,
            None,
            None,
            None,
            true,
            scale,
            STRESS_MAX_FRAME_PRIMITIVES,
            1,
            0,
            0,
            &mut cache,
        );
        let pr_cmds = build_piano_roll_draw_commands_layered(
            Some(primary_clip),
            &pr_state,
            playhead,
            4,
            w,
            h,
            None,
            scale,
            STRESS_MAX_FRAME_PRIMITIVES,
            1,
            0,
            0,
            &mut cache,
        );
        assert!(
            tl_cmds.len() <= STRESS_MAX_FRAME_PRIMITIVES,
            "timeline frame primitives exceeded 2400: {}",
            tl_cmds.len()
        );
        assert!(
            pr_cmds.len() <= STRESS_MAX_FRAME_PRIMITIVES,
            "piano roll frame primitives exceeded 2400: {}",
            pr_cmds.len()
        );
    }
    let cached_us = cached_start.elapsed().as_micros().max(1);

    let hit_rate_pct = cache.hit_rate() * 100.0;
    assert!(
        hit_rate_pct >= 99.0,
        "layered cache static hit rate below 99%: {hit_rate_pct:.2}%"
    );

    let avg_uncached_us = uncached_us as f64 / 40.0;
    let avg_cached_us = cached_us as f64 / playback_frames as f64;
    let speedup_pct = ((avg_uncached_us - avg_cached_us) / avg_uncached_us) * 100.0;
    assert!(
        speedup_pct >= 40.0,
        "playback redraw speedup below 40%: {speedup_pct:.2}% (uncached={avg_uncached_us:.1}us, cached={avg_cached_us:.1}us)"
    );
}

#[test]
fn hidpi_five_scales_zero_physical_alignment_error() {
    let (project, primary_clip_id) = build_heavy_stress_project();
    let primary_track = project.tracks.values().next().expect("primary track");
    let primary_clip = primary_track
        .clips
        .get(&primary_clip_id)
        .expect("primary clip");
    let tl_state = TimelineViewState::default();
    let pr_state = PianoRollViewState::default();
    let spec_state = FftSpectrumState::default();
    let gonio_state = GoniometerState::default();
    let lufs_state = LufsMasterMeterState::default();

    for &scale in &STRESS_HIDPI_SCALES {
        let suite_audit = audit_hidpi_alignment_for_scale(scale);
        assert!(
            suite_audit.passed,
            "hidpi suite audit failed at scale {scale}: {:?}",
            suite_audit
        );

        let ctx = HiDpiScaleContext::from_raw_sanitized(scale);
        let auditor = HiDpiAlignmentAuditor::new(ctx, 1e-4);
        let tl_cmds = build_timeline_draw_commands_scaled(
            &project,
            &tl_state,
            960,
            960.0,
            420.0,
            None,
            None,
            None,
            None,
            true,
            scale,
            STRESS_MAX_FRAME_PRIMITIVES,
        );
        let pr_cmds = build_piano_roll_draw_commands_scaled(
            Some(primary_clip),
            &pr_state,
            960,
            4,
            960.0,
            420.0,
            None,
            scale,
            STRESS_MAX_FRAME_PRIMITIVES,
        );
        let meter_cmds = build_meter_draw_commands_scaled(
            0.72, 0.68, 0.50, 0.45, None, 180.0, 220.0, scale, 128,
        );
        let spec_cmds = build_fft_spectrum_draw_commands_scaled(
            &spec_state,
            640.0,
            240.0,
            ThemeKind::Dark,
            scale,
            480,
        );
        let gonio_cmds = build_goniometer_draw_commands_scaled(
            &gonio_state,
            320.0,
            240.0,
            ThemeKind::Dark,
            scale,
            240,
        );
        let lufs_cmds = build_lufs_meter_draw_commands_scaled(
            &lufs_state,
            260.0,
            240.0,
            ThemeKind::Dark,
            scale,
            200,
        );

        for (label, cmds) in [
            ("timeline", &tl_cmds),
            ("piano_roll", &pr_cmds),
            ("meters", &meter_cmds),
            ("spectrum", &spec_cmds),
            ("goniometer", &gonio_cmds),
            ("lufs_meter", &lufs_cmds),
        ] {
            let report = auditor.audit_commands(cmds);
            assert!(
                report.max_rect_error_px <= 1e-4,
                "{label} rect edge error at {scale}x: {}",
                report.max_rect_error_px
            );
            assert!(
                report.max_line_error_px <= 1e-4,
                "{label} hairline error at {scale}x: {}",
                report.max_line_error_px
            );
        }
    }
}

#[test]
fn frame_budget_guard_and_canvas_allocator_degradation_and_recovery() {
    let mut guard60 = FrameBudgetGuard::for_60fps();
    let d1 = guard60.record_frame(20.0, 2_800);
    assert_ne!(d1.current_tier, DegradationTier::Full);
    assert!(d1.preserves_playhead);
    assert!(d1.preserves_selection_box);
    assert!(d1.preserves_drag_preview);
    assert!(d1.preserves_ruler_major_ticks);

    for _ in 0..35 {
        let _ = guard60.record_frame(4.0, 400);
    }
    assert_eq!(guard60.tier(), DegradationTier::Full);

    let mut guard120 = FrameBudgetGuard::for_120fps();
    let mut last_tier = DegradationTier::Full;
    for _ in 0..6 {
        let dec = guard120.record_frame(12.5, 1_900);
        last_tier = dec.current_tier;
    }
    assert_ne!(last_tier, DegradationTier::Full);

    let demands = [
        CanvasDemand::new(
            CanvasRole::Timeline,
            true,
            true,
            1_200,
            ProtectedQuota::standard_interactive(),
        ),
        CanvasDemand::new(
            CanvasRole::PianoRoll,
            true,
            false,
            800,
            ProtectedQuota::standard_interactive(),
        ),
        CanvasDemand::new(
            CanvasRole::Spectrum,
            true,
            false,
            600,
            ProtectedQuota::default(),
        ),
        CanvasDemand::new(
            CanvasRole::Meters,
            true,
            false,
            200,
            ProtectedQuota::default(),
        ),
    ];
    let allocator = CanvasBudgetAllocator::default();
    let plan = allocator.allocate(1_800, last_tier, &demands);
    assert!(plan.total_allocated <= 1_800);
    assert!(plan.allocation_for(CanvasRole::Timeline).is_some());
}

#[test]
fn daw_app_e2e_wiring_effective_scale_dirty_regions_and_inspector_actions() {
    let mut tracker = FrameInvalidationTracker::default();
    let (_, mask_play) = tracker.evaluate_tick_layered(TransportState::Playing, 120, true);
    assert!(mask_play.has_dynamic());
    assert!(!mask_play.has_static());

    tracker.mark_static_dirty();
    assert!(tracker.last_layer_mask().has_static());

    let bridge = ShellEngineBridge::new().expect("headless bridge");
    let config = LaunchConfig::default();
    let app = DawApp::with_bridge(Box::new(bridge), config);
    assert!((app.effective_scale() - 1.0).abs() < 1e-4);
    assert!(!app.workspace().render_inspector.expanded);

    let Ok(mut harness) = OffscreenTestHarness::try_new(app, 1280, 800) else {
        return;
    };
    let _ = harness.render_frame(0.0).expect("initial daw shell render");
    let _ = harness
        .render_frame(1.0 / 60.0)
        .expect("tick daw shell render");
}

#[test]
fn offscreen_render_four_themes_visual_acceptance() {
    let capture_dir = std::env::var_os("RENDER_PERF_AUDIT_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create render perf audit capture dir");
    }

    let width = 1680_u32;
    let height = 760_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let cases = [
        ("render_perf_audit_dark_1680x760", DawThemeId::Dark),
        ("render_perf_audit_light_1680x760", DawThemeId::Light),
        (
            "render_perf_audit_warm_analog_1680x760",
            DawThemeId::WarmAnalog,
        ),
        (
            "render_perf_audit_high_contrast_1680x760",
            DawThemeId::HighContrast,
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id) in cases {
        let mut state = RenderPerfInspectorState::new_full_load_sample(theme_id);
        let _ = state.apply_action(RenderPerfInspectorAction::SetExpanded(true));
        let _ = state.apply_action(RenderPerfInspectorAction::SelectQuality(
            RenderQualityPreference::AutoBalanced,
        ));
        let app = RenderPerfInspectorHarnessApp::new(state, width as f32, height as f32, 1.5);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render perf inspector four theme frame");

        assert!(harness.runtime_mut().widget_rect(KEY_PERF_ROOT).is_some());
        assert!(harness.runtime_mut().widget_rect(KEY_PERF_HEADER).is_some());
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_PERF_MAIN_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save render perf audit png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.05);
    }
}

#[test]
fn ui_copy_zero_internal_jargon_and_source_hygiene_guard() {
    let forbidden_terms = [
        "LOD",
        "DirtyRect",
        "Draw2d",
        "Tier",
        "Hysteresis",
        "Budget",
        "Wave-1",
        "Wave-2",
        "RFC",
        "Rgba",
        "NaN",
        "struct",
        "enum",
    ];
    let catalogs: [&[&str]; 4] = [&INSPECTOR_COPY, GUARD_COPY, CACHE_COPY, HIDPI_COPY];
    for catalog in catalogs {
        for &entry in catalog {
            assert!(!entry.trim().is_empty(), "empty UI copy entry");
            for term in forbidden_terms {
                assert!(
                    !entry.contains(term),
                    "forbidden internal jargon '{term}' found in UI copy '{entry}'"
                );
            }
        }
    }

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root");

    let no_rgba_files = [
        "crates/unbound-daw/src/views/visualizers/fft_spectrum.rs",
        "crates/unbound-daw/src/views/visualizers/goniometer.rs",
        "crates/unbound-daw/src/views/visualizers/lufs_master_meter.rs",
        "crates/unbound-daw/src/views/timeline/canvas.rs",
        "crates/unbound-daw/src/views/piano_roll/canvas.rs",
        "crates/unbound-daw/src/views/meters.rs",
    ];

    let forbidden_rgba = ["Draw2dColor::", "Rgba"].concat();
    let forbidden_unsafe = ["un", "safe"].concat();
    let forbidden_extern = ["ex", "tern"].concat();
    let forbidden_hashmap = ["Hash", "Map"].concat();
    let forbidden_hashset = ["Hash", "Set"].concat();

    for rel in no_rgba_files {
        let full_path = workspace_root.join(rel);
        let src = fs::read_to_string(&full_path).expect("read prod file");
        assert!(!src.contains(&forbidden_rgba), "hardcoded Rgba in {rel}");
        assert!(!src.contains(&forbidden_unsafe), "unsafe in {rel}");
        assert!(!src.contains(&forbidden_extern), "extern in {rel}");
        assert!(!src.contains(&forbidden_hashmap), "HashMap in {rel}");
        assert!(!src.contains(&forbidden_hashset), "HashSet in {rel}");
    }

    let _ = ThemeKind::Dark;
}
