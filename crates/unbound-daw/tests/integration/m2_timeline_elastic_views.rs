use std::collections::BTreeMap;

use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc,
    ViewBuilder, ui_key,
};
use unbound_daw::views::timeline_elastic::*;
use unbound_daw::views::viewmodel::{FrameInvalidationTracker, QuantizeGrid, TimelineViewState};
use unbound_daw_core::audio_clip::{
    AudioAssetRef, AudioClip, AudioFadeCurve, WaveformPeakBucket, WaveformPeakLevel, WaveformPeaks,
};
use unbound_daw_core::bus::{Actor, Command, HistoryConfig, Transaction, TransactionBus};
use unbound_daw_core::id::{AudioAssetId, AudioClipId, TrackId, TransactionId};
use unbound_daw_core::model::GainDb;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::tempo_map::{AudioStretchMode, StretchRatioMilli};
use unbound_daw_core::timebase::{PPQ, Tick, TickDuration};
use unbound_daw_dsp::{DspNodeRegistry, build_demo_project};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::ThemeKind;
use unbound_ui::widgets::Draw2dCommand;

fn sample_waveform() -> WaveformPeaks {
    let buckets = (0..64)
        .map(|i| {
            let amp = 0.25 + 0.65 * ((i as f32 * 0.45).sin().abs());
            WaveformPeakBucket {
                min_l: -amp,
                max_l: amp,
                min_r: -amp * 0.9,
                max_r: amp * 0.9,
            }
        })
        .collect();
    WaveformPeaks {
        source_sample_rate_hz: 48_000,
        source_frame_count: 96_000,
        channels: 2,
        levels: vec![WaveformPeakLevel {
            frames_per_bucket: 1024,
            buckets,
        }],
    }
}

fn setup_bus_with_audio_clip() -> (TransactionBus, DspNodeRegistry, TrackId, AudioClipId) {
    let project = (*build_demo_project().expect("demo project")).clone();
    let registry = DspNodeRegistry::new();
    let track_id = *project.tracks.keys().next().expect("first track");
    let base_id = project.id_allocator.peek_next();
    let asset_id = AudioAssetId::new(base_id + 10);
    let clip_id = AudioClipId::new(base_id + 11);
    let tx_id = TransactionId::new(base_id + 12);

    let asset = AudioAssetRef {
        id: asset_id,
        name: NonEmptyString::new("鼓组循环").expect("asset name"),
        relative_path: "audio/drum_loop.wav".to_string(),
        sample_rate_hz: 48_000,
        channels: 2,
        frame_count: 96_000,
        content_fnv1a_64: 0x1234_5678_9abc_def0,
        extra_fields: BTreeMap::new(),
    };
    let anchors: Vec<WarpAnchorPoint> = (1..=3)
        .map(|id| WarpAnchorPoint {
            id,
            source_tick: PPQ * u64::from(id),
            target_tick: PPQ * u64::from(id),
            locked: false,
        })
        .collect();
    let transients = vec![PPQ / 2, PPQ, PPQ * 2, PPQ * 3];

    let mut extra_fields = BTreeMap::new();
    extra_fields.insert(
        EXTRA_FIELD_FADE_IN_CURVATURE.into(),
        serde_json::json!(0.0_f32),
    );
    extra_fields.insert(
        EXTRA_FIELD_FADE_OUT_CURVATURE.into(),
        serde_json::json!(0.0_f32),
    );
    extra_fields.insert(
        EXTRA_FIELD_TRANSIENTS_TICKS.into(),
        serde_json::json!(transients),
    );
    extra_fields.insert(EXTRA_FIELD_WARP_ANCHORS.into(), serde_json::json!(anchors));

    let clip = AudioClip {
        id: clip_id,
        asset_id,
        name: NonEmptyString::new("主鼓组切片").expect("clip name"),
        start: Tick::new(0),
        duration: TickDuration::new(PPQ * 4).expect("duration"),
        source_offset_frames: 0,
        gain_db: GainDb::new(0.0).expect("gain"),
        fade_in_ticks: PPQ / 2,
        fade_out_ticks: PPQ / 2,
        fade_curve: AudioFadeCurve::EqualPower,
        muted: false,
        stretch_mode: AudioStretchMode::TransientPhaseVocoder,
        stretch_ratio_milli: StretchRatioMilli::UNITY,
        source_bpm_milli: None,
        extra_fields,
    };

    let mut bus = TransactionBus::new(project, HistoryConfig::new(64).expect("history"), &registry)
        .expect("init bus");
    bus.dispatch(
        Transaction {
            id: tx_id,
            actor: Actor::Human,
            label: NonEmptyString::new("载入测试音频片段").expect("label"),
            commands: vec![
                Command::RegisterAudioAsset { asset },
                Command::AddAudioClip { track_id, clip },
            ],
        },
        &registry,
    )
    .expect("seed audio clip");
    (bus, registry, track_id, clip_id)
}

fn build_overlay_from_bus(
    bus: &TransactionBus,
    track_id: TrackId,
    clip_id: AudioClipId,
) -> ElasticClipOverlayModel {
    let project = bus.snapshot();
    let clip = &project.tracks[&track_id].audio_clips[&clip_id];
    let crossfades = vec![CrossfadeOverlapRegion {
        start_tick: PPQ * 3 + PPQ / 2,
        end_tick: PPQ * 4,
        neighbor_clip_id: AudioClipId::new(clip_id.get() + 99),
        curve: AudioFadeCurve::EqualPower,
    }];
    ElasticClipOverlayModel::from_audio_clip_persisted(track_id, clip, crossfades)
        .expect("valid overlay model")
}

struct ElasticHarnessApp {
    initial_theme: ThemeKind,
    viewport_width: f32,
    scale_factor: f32,
}

struct ElasticHarnessState {
    bus: TransactionBus,
    registry: DspNodeRegistry,
    track_id: TrackId,
    clip_id: AudioClipId,
    timeline: TimelineViewState,
    invalidation: FrameInvalidationTracker,
    elastic: TimelineElasticState,
    waveform: WaveformPeaks,
    received_actions: Vec<TimelineElasticAction>,
}

impl Application for ElasticHarnessApp {
    type State = ElasticHarnessState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        let (bus, registry, track_id, clip_id) = setup_bus_with_audio_clip();
        let timeline = TimelineViewState {
            pixels_per_tick: 0.25,
            snap_enabled: true,
            quantize_grid: QuantizeGrid::Eighth,
            ..TimelineViewState::default()
        };
        ElasticHarnessState {
            bus,
            registry,
            track_id,
            clip_id,
            timeline,
            invalidation: FrameInvalidationTracker::default(),
            elastic: TimelineElasticState::with_viewport(
                self.viewport_width,
                self.scale_factor,
                self.initial_theme,
            ),
            waveform: sample_waveform(),
            received_actions: Vec::new(),
        }
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let AppEvent::Theme { kind } = event {
            state.elastic.theme = kind;
            return EventOutcome::new(DirtyFlags::PAINT);
        }
        if let Some(action) = event.action::<TimelineElasticAction>(ctx) {
            state.received_actions.push(action);
            let model = build_overlay_from_bus(&state.bus, state.track_id, state.clip_id);
            let changed = state
                .elastic
                .execute_action_on_bus(
                    &mut state.bus,
                    &state.registry,
                    &model,
                    action,
                    &mut state.invalidation,
                )
                .expect("execute elastic action");
            if changed {
                return EventOutcome::new(DirtyFlags::PAINT | DirtyFlags::LAYOUT);
            }
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, view: &mut ViewBuilder<'_>) {
        let model = build_overlay_from_bus(&state.bus, state.track_id, state.clip_id);
        let props = TimelineElasticViewProps {
            model: Some(&model),
            waveform: Some(&state.waveform),
            view_state: &state.timeline,
            bpm_milli: 120_000,
            can_undo: state.bus.can_undo(),
            can_redo: state.bus.can_redo(),
            canvas_size: Vec2::new((self.viewport_width - 16.0).max(240.0), 140.0),
        };
        let root_desc = RawNodeDesc::container()
            .width(Dim::px(self.viewport_width))
            .height(Dim::px(800.0))
            .gap(6.0);
        view.container(ui_key!("daw_m2_elastic_test_root"), root_desc, |col| {
            build_timeline_elastic_panel(&state.elastic, &props, col);
        });
    }
}

#[test]
fn fade_handles_hit_test_drag_crossfade_and_undo_redo_roundtrip() {
    let (mut bus, registry, track_id, clip_id) = setup_bus_with_audio_clip();
    let model = build_overlay_from_bus(&bus, track_id, clip_id);
    let vs = TimelineViewState {
        pixels_per_tick: 0.25,
        ..TimelineViewState::default()
    };
    let clip_rect = Rect::new(0.0, 8.0, PPQ as f32 * 4.0 * 0.25, 110.0);
    let geom = compute_fade_handle_geometry(&model, clip_rect, &vs);
    let r = DEFAULT_ELASTIC_HIT_RADIUS_PX;

    assert_eq!(
        hit_test_elastic_overlay(&model, clip_rect, &vs, geom.fade_in_handle, r),
        Some(ElasticHitTarget::FadeInHandle)
    );
    assert_eq!(
        hit_test_elastic_overlay(&model, clip_rect, &vs, geom.fade_out_handle, r),
        Some(ElasticHitTarget::FadeOutHandle)
    );
    let curve_pt = geom.fade_in_curve_handle.expect("fade in curve handle");
    assert_eq!(
        hit_test_elastic_overlay(&model, clip_rect, &vs, curve_pt, r),
        Some(ElasticHitTarget::FadeInCurveHandle)
    );

    let mut ui_state = TimelineElasticState::default();
    let mut inv = FrameInvalidationTracker::default();
    let gen_before = inv.layout_generation();

    assert!(ui_state.begin_drag(&model, ElasticHitTarget::FadeInHandle, &mut inv));
    assert!(inv.layout_generation() > gen_before);
    assert!(matches!(
        ui_state.update_fade_drag(&model, PPQ * 4, &mut inv),
        Err(ElasticOverlayError::FadeExceedsClipDuration { .. })
    ));

    ui_state
        .update_fade_drag(&model, PPQ, &mut inv)
        .expect("valid fade drag");
    let intent = ui_state
        .commit_drag(&model, &mut inv)
        .expect("fade edit intent");
    apply_elastic_edit_intent(&mut bus, &registry, &intent).expect("commit fade");
    assert_eq!(
        build_overlay_from_bus(&bus, track_id, clip_id).fade_in_ticks,
        PPQ
    );

    let _ = bus.undo().expect("undo fade");
    assert_eq!(
        build_overlay_from_bus(&bus, track_id, clip_id).fade_in_ticks,
        PPQ / 2
    );

    let _ = bus.redo().expect("redo fade");
    let after_redo = build_overlay_from_bus(&bus, track_id, clip_id);
    assert_eq!(after_redo.fade_in_ticks, PPQ);

    let mut cmds = Vec::new();
    push_fade_overlay_commands(&mut cmds, &after_redo, clip_rect, &vs, true, true, false);
    assert!(cmds.iter().any(|c| matches!(c, Draw2dCommand::Line { .. })));
    assert!(cmds.iter().any(|c| matches!(c, Draw2dCommand::Rect { .. })));
}

#[test]
fn warp_markers_grid_snap_ratio_bounds_reset_and_badge_non_overlap() {
    let (mut bus, registry, track_id, clip_id) = setup_bus_with_audio_clip();
    let model = build_overlay_from_bus(&bus, track_id, clip_id);
    let view_q = TimelineViewState {
        pixels_per_tick: 0.25,
        snap_enabled: true,
        quantize_grid: QuantizeGrid::Quarter,
        ..TimelineViewState::default()
    };

    let mut ui_state = TimelineElasticState::with_viewport(1280.0, 1.5, ThemeKind::Dark);
    let mut inv = FrameInvalidationTracker::default();
    assert!(ui_state.begin_drag(&model, ElasticHitTarget::WarpAnchor(2), &mut inv));
    assert!(matches!(
        ui_state.update_warp_drag(&model, PPQ + 60, &view_q, &mut inv),
        Err(ElasticOverlayError::WarpAnchorsNotMonotonic)
            | Err(ElasticOverlayError::StretchRatioOutOfRange { .. })
    ));

    let view_e = TimelineViewState {
        pixels_per_tick: 0.25,
        snap_enabled: true,
        quantize_grid: QuantizeGrid::Eighth,
        ..TimelineViewState::default()
    };
    let preview = ui_state
        .update_warp_drag(&model, PPQ * 2 + 300, &view_e, &mut inv)
        .expect("snapped warp drag");
    assert!(preview.snapped_to_grid);
    assert_eq!(preview.snapped_target_tick, PPQ * 2 + PPQ / 2);
    assert!((preview.local_ratio - (1.0 / 1.5)).abs() < 0.05);

    let intent = ui_state.commit_drag(&model, &mut inv).expect("warp intent");
    apply_elastic_edit_intent(&mut bus, &registry, &intent).expect("commit warp");
    let moved = build_overlay_from_bus(&bus, track_id, clip_id);
    assert_eq!(moved.warp_anchors[1].target_tick, PPQ * 2 + PPQ / 2);

    apply_elastic_edit_intent(
        &mut bus,
        &registry,
        &ElasticEditIntent::ResetWarpAnchor {
            track_id,
            clip_id,
            anchor_id: 2,
        },
    )
    .expect("reset anchor");
    assert_eq!(
        build_overlay_from_bus(&bus, track_id, clip_id).warp_anchors[1].target_tick,
        PPQ * 2
    );

    let clip_rect = Rect::new(6.0, 8.0, 1200.0, 110.0);
    let badges = layout_warp_ratio_badges(&moved, clip_rect, &view_e, 1.5);
    assert!(!badges.is_empty());
    for w in badges.windows(2) {
        assert!(
            w[0].rect.origin.x + w[0].rect.size.x + RATIO_BADGE_GAP_PX <= w[1].rect.origin.x + 0.01
        );
    }
    for b in &badges {
        assert!(b.rect.origin.x >= clip_rect.origin.x);
        assert!(b.rect.origin.x + b.rect.size.x <= clip_rect.origin.x + clip_rect.size.x);
    }
}

#[test]
fn timeline_elastic_dark_light_hidpi_offline_render_and_interactions() {
    let mut runtime = AppRuntime::new(
        ElasticHarnessApp {
            initial_theme: ThemeKind::Dark,
            viewport_width: 1280.0,
            scale_factor: 1.5,
        },
        Vec2::new(1280.0, 800.0),
    );
    assert!(runtime.frame(1.0 / 60.0).primitives > 0);
    assert!(runtime.state().elastic.is_compact_viewport());

    runtime.set_theme(ThemeKind::Light);
    runtime.invalidate();
    assert!(runtime.frame(1.0 / 60.0).primitives > 0);

    let click_keys = [
        KEY_ELASTIC_SNAP_BTN,
        KEY_ELASTIC_CYCLE_CURVE_BTN,
        KEY_ELASTIC_RESET_ANCHOR_BTN,
        KEY_ELASTIC_RESET_ALL_BTN,
        KEY_ELASTIC_UNDO_BTN,
        KEY_ELASTIC_REDO_BTN,
    ];
    for key in click_keys {
        runtime.dispatch(AppEvent::Click {
            node: key,
            pos: Vec2::ZERO,
            count: 1,
        });
        runtime.invalidate();
        assert!(runtime.frame(1.0 / 60.0).primitives > 0);
    }

    let state = runtime.state();
    assert!(!state.elastic.snap_to_grid);
    assert_eq!(state.received_actions.len(), click_keys.len());
    assert_ne!(fade_shade_color(true), fade_shade_color(false));
    assert_ne!(crossfade_fill_color(true), crossfade_fill_color(false));
    assert_ne!(transient_line_color(true), transient_line_color(false));
    assert_ne!(
        warp_anchor_color(true, true, true),
        warp_anchor_color(false, true, true)
    );
}

#[test]
fn timeline_elastic_ui_copy_zero_engineering_jargon() {
    let banned = "ADR,MCP,RPC,SHA-256,DSP,Epoch,Wave,Bridge,Issue,PR,DTO,PPQ,Vulkan,FFI,unbound-ui,Revision,TransactionBus,LockFree,PatchGraph,ViewBuilder,crates/";
    assert!(!UI_COPY_CATALOG.is_empty());
    let samples = [
        format_fade_duration_capsule(true, PPQ / 2, 120_000),
        format_fade_duration_capsule(false, PPQ, 120_000),
        format_curvature_capsule(0.35),
        format_crossfade_capsule(PPQ / 2, 120_000),
        format_warp_ratio_badge(1.25),
        format_warp_summary(3, 4),
    ];
    for entry in UI_COPY_CATALOG
        .iter()
        .copied()
        .chain(samples.iter().map(String::as_str))
    {
        assert!(!entry.trim().is_empty());
        assert!(banned.split(',').all(|term| !entry.contains(term)));
    }
}
