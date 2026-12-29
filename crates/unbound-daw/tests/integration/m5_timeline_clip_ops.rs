use std::collections::BTreeMap;

use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc,
    ViewBuilder, ui_key,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::views::timeline_clip_ops::{
    ClipHandleKind, ClipSelectionKey, ContextMenuAction, ContextMenuKey, ContextMenuOutcome,
    HANDLE_HIT_RADIUS_PX, KEY_MENU_MUTE, MarqueeSelectionMode, TimelineClipOpsState,
    TimelineClipOpsViewProps, UI_COPY_CATALOG, begin_handle_drag, begin_marquee,
    build_timeline_clip_ops_canvas_commands, build_timeline_clip_ops_overlay, collect_clip_bounds,
    commit_batch_delete, commit_batch_move, commit_handle_drag, commit_reset_clip_gain,
    compute_clip_handle_geometry, execute_context_menu_action, fade_accent_color,
    format_fade_capsule, format_gain_capsule, format_loop_capsule, format_selection_badge,
    gain_line_color, handle_context_menu_key, handle_gain_line_click, hit_test_clip_handles,
    loop_notch_color, marquee_fill_color, open_context_menu, selection_border_color,
    update_handle_drag, update_marquee,
};
use unbound_daw::views::viewmodel::{QuantizeGrid, TimelineViewState};
use unbound_daw_core::audio_clip::{AudioAssetRef, AudioClip, AudioFadeCurve};
use unbound_daw_core::bus::{Actor, Command, HistoryConfig, Transaction, TransactionBus};
use unbound_daw_core::id::{AudioAssetId, AudioClipId, ClipId, TrackId, TransactionId};
use unbound_daw_core::model::GainDb;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::tempo_map::{AudioStretchMode, StretchRatioMilli};
use unbound_daw_core::timebase::{PPQ, Tick, TickDuration};
use unbound_daw_dsp::{DspNodeRegistry, build_demo_project};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::{ThemeKind, Token};
use unbound_ui::widgets::Draw2dCommand;

struct SeededProject {
    bus: TransactionBus,
    registry: DspNodeRegistry,
    midi_track_id: TrackId,
    midi_clip_id: ClipId,
    audio_track_id: TrackId,
    audio_clip_id: AudioClipId,
}

fn setup_seeded_project() -> SeededProject {
    let project = (*build_demo_project().expect("demo project")).clone();
    let registry = DspNodeRegistry::new();
    let track_ids: Vec<TrackId> = project.tracks.keys().copied().collect();
    let midi_track_id = track_ids[0];
    let audio_track_id = *track_ids.get(1).unwrap_or(&track_ids[0]);
    let midi_clip_id = *project.tracks[&midi_track_id]
        .clips
        .keys()
        .next()
        .expect("seeded midi clip");

    let base_id = project.id_allocator.peek_next();
    let asset_id = AudioAssetId::new(base_id + 20);
    let audio_clip_id = AudioClipId::new(base_id + 21);
    let tx_id = TransactionId::new(base_id + 22);

    let asset = AudioAssetRef {
        id: asset_id,
        name: NonEmptyString::new("鼓组循环素材").expect("asset name"),
        relative_path: "audio/loop.wav".to_string(),
        sample_rate_hz: 48_000,
        channels: 2,
        frame_count: 192_000,
        content_fnv1a_64: 0x0102_0304_0506_0708,
        extra_fields: BTreeMap::new(),
    };
    let audio_clip = AudioClip {
        id: audio_clip_id,
        asset_id,
        name: NonEmptyString::new("主鼓组切片").expect("audio clip name"),
        start: Tick::new(0),
        duration: TickDuration::new(PPQ * 4).expect("duration"),
        source_offset_frames: 0,
        gain_db: GainDb::new(-2.0).expect("gain"),
        fade_in_ticks: PPQ / 2,
        fade_out_ticks: PPQ / 2,
        fade_curve: AudioFadeCurve::Linear,
        muted: false,
        stretch_mode: AudioStretchMode::Off,
        stretch_ratio_milli: StretchRatioMilli::UNITY,
        source_bpm_milli: None,
        extra_fields: BTreeMap::new(),
    };

    let mut bus = TransactionBus::new(project, HistoryConfig::new(64).expect("history"), &registry)
        .expect("init bus");
    bus.dispatch(
        Transaction {
            id: tx_id,
            actor: Actor::Human,
            label: NonEmptyString::new("载入测试音频片段").expect("tx label"),
            commands: vec![
                Command::RegisterAudioAsset { asset },
                Command::AddAudioClip {
                    track_id: audio_track_id,
                    clip: audio_clip,
                },
            ],
        },
        &registry,
    )
    .expect("seed audio clip");

    SeededProject {
        bus,
        registry,
        midi_track_id,
        midi_clip_id,
        audio_track_id,
        audio_clip_id,
    }
}

struct ClipOpsHarnessApp {
    initial_theme: ThemeKind,
    viewport_width: f32,
}

struct ClipOpsHarnessState {
    seeded: SeededProject,
    timeline: TimelineViewState,
    ops: TimelineClipOpsState,
    received_actions: Vec<ContextMenuAction>,
}

impl Application for ClipOpsHarnessApp {
    type State = ClipOpsHarnessState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        let seeded = setup_seeded_project();
        let timeline = TimelineViewState {
            pixels_per_tick: 0.2,
            snap_enabled: true,
            quantize_grid: QuantizeGrid::Quarter,
            ..TimelineViewState::default()
        };
        let mut ops = TimelineClipOpsState::with_theme(self.initial_theme, 1.5);
        let project = seeded.bus.snapshot();
        let clips = collect_clip_bounds(&project, &timeline);
        if let Some(audio_clip) = clips.iter().find(|c| c.key.is_audio()) {
            open_context_menu(
                &mut ops,
                audio_clip,
                Vec2::new(120.0, 90.0),
                PPQ * 2,
                Rect::new(0.0, 0.0, self.viewport_width, 600.0),
            );
        }
        ClipOpsHarnessState {
            seeded,
            timeline,
            ops,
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
            state.ops.theme = kind;
            return EventOutcome::new(DirtyFlags::PAINT);
        }
        if let Some(action) = event.action::<ContextMenuAction>(ctx) {
            state.received_actions.push(action);
            let _ = execute_context_menu_action(
                &mut state.seeded.bus,
                &state.seeded.registry,
                &mut state.ops,
                action,
                PPQ * 2,
            );
            return EventOutcome::new(DirtyFlags::PAINT | DirtyFlags::LAYOUT);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, view: &mut ViewBuilder<'_>) {
        let project = state.seeded.bus.snapshot();
        let props = TimelineClipOpsViewProps {
            project: &project,
            view_state: &state.timeline,
            bpm_milli: 120_000,
            canvas_size: Vec2::new((self.viewport_width - 16.0).max(240.0), 220.0),
        };
        let root_desc = RawNodeDesc::container()
            .column()
            .width(Dim::percent(100.0))
            .height(Dim::percent(100.0))
            .fill(Token::SURFACE.raw())
            .gap(6.0);
        view.container(ui_key!("daw_m5_clip_ops_test_root"), root_desc, |col| {
            build_timeline_clip_ops_overlay(&state.ops, &props, col);
        });
    }
}

#[test]
fn marquee_batch_move_and_delete_atomic_undo_redo() {
    let mut seeded = setup_seeded_project();
    let vs = TimelineViewState {
        pixels_per_tick: 0.2,
        snap_enabled: true,
        quantize_grid: QuantizeGrid::Quarter,
        ..TimelineViewState::default()
    };
    let project = seeded.bus.snapshot();
    let clips = collect_clip_bounds(&project, &vs);
    assert!(clips.len() >= 2);

    let mut state = TimelineClipOpsState::default();
    begin_marquee(
        &mut state,
        Vec2::new(0.0, 0.0),
        MarqueeSelectionMode::Replace,
    );
    let selected = update_marquee(&mut state, Vec2::new(1200.0, 800.0), &clips);
    assert!(selected >= 2);

    let orig_midi_start = project.tracks[&seeded.midi_track_id].clips[&seeded.midi_clip_id]
        .start
        .get();
    let orig_audio_start = project.tracks[&seeded.audio_track_id].audio_clips
        [&seeded.audio_clip_id]
        .start
        .get();

    commit_batch_move(
        &mut seeded.bus,
        &seeded.registry,
        &state.selection,
        PPQ as i64 * 2,
        &vs,
    )
    .expect("batch move");
    let moved = seeded.bus.snapshot();
    assert_eq!(
        moved.tracks[&seeded.midi_track_id].clips[&seeded.midi_clip_id]
            .start
            .get(),
        orig_midi_start + PPQ * 2
    );
    assert_eq!(
        moved.tracks[&seeded.audio_track_id].audio_clips[&seeded.audio_clip_id]
            .start
            .get(),
        orig_audio_start + PPQ * 2
    );

    let _ = seeded.bus.undo().expect("atomic undo batch move");
    let restored = seeded.bus.snapshot();
    assert_eq!(
        restored.tracks[&seeded.midi_track_id].clips[&seeded.midi_clip_id]
            .start
            .get(),
        orig_midi_start
    );
    assert_eq!(
        restored.tracks[&seeded.audio_track_id].audio_clips[&seeded.audio_clip_id]
            .start
            .get(),
        orig_audio_start
    );

    commit_batch_delete(&mut seeded.bus, &seeded.registry, &state.selection).expect("batch delete");
    let deleted = seeded.bus.snapshot();
    assert!(
        !deleted.tracks[&seeded.midi_track_id]
            .clips
            .contains_key(&seeded.midi_clip_id)
    );
    assert!(
        !deleted.tracks[&seeded.audio_track_id]
            .audio_clips
            .contains_key(&seeded.audio_clip_id)
    );

    let _ = seeded.bus.undo().expect("atomic undo batch delete");
    let after_undo = seeded.bus.snapshot();
    assert!(
        after_undo.tracks[&seeded.midi_track_id]
            .clips
            .contains_key(&seeded.midi_clip_id)
    );
    assert!(
        after_undo.tracks[&seeded.audio_track_id]
            .audio_clips
            .contains_key(&seeded.audio_clip_id)
    );
}

#[test]
fn fade_gain_and_loop_handles_drag_commit_and_undo_redo() {
    let mut seeded = setup_seeded_project();
    let vs = TimelineViewState {
        pixels_per_tick: 0.25,
        snap_enabled: true,
        quantize_grid: QuantizeGrid::Quarter,
        ..TimelineViewState::default()
    };
    let mut state = TimelineClipOpsState::default();

    let project = seeded.bus.snapshot();
    let clips = collect_clip_bounds(&project, &vs);
    let audio_key = ClipSelectionKey::Audio {
        track_id: seeded.audio_track_id,
        clip_id: seeded.audio_clip_id,
    };
    let audio_entry = clips
        .iter()
        .find(|c| c.key == audio_key)
        .expect("audio clip entry")
        .clone();
    let geom = compute_clip_handle_geometry(&audio_entry, &vs);

    assert_eq!(
        hit_test_clip_handles(&clips, &vs, geom.fade_in_center, HANDLE_HIT_RADIUS_PX),
        Some((audio_key, ClipHandleKind::FadeIn))
    );
    assert!(begin_handle_drag(
        &mut state,
        &audio_entry,
        ClipHandleKind::FadeIn,
        geom.fade_in_center,
    ));
    assert!(update_handle_drag(
        &mut state,
        &audio_entry,
        Vec2::new(
            audio_entry.rect.origin.x + PPQ as f32 * 0.25,
            geom.fade_in_center.y,
        ),
        &vs,
        120_000,
    ));
    commit_handle_drag(&mut seeded.bus, &seeded.registry, &mut state)
        .expect("commit fade in")
        .expect("fade outcome");
    assert_eq!(
        seeded.bus.snapshot().tracks[&seeded.audio_track_id].audio_clips[&seeded.audio_clip_id]
            .fade_in_ticks,
        PPQ
    );

    let gain_pt = Vec2::new(
        (geom.gain_line_x0 + geom.gain_line_x1) * 0.5,
        geom.gain_line_y,
    );
    assert!(begin_handle_drag(
        &mut state,
        &audio_entry,
        ClipHandleKind::GainLine,
        gain_pt,
    ));
    assert!(update_handle_drag(
        &mut state,
        &audio_entry,
        Vec2::new(gain_pt.x, gain_pt.y - 10.0),
        &vs,
        120_000,
    ));
    commit_handle_drag(&mut seeded.bus, &seeded.registry, &mut state)
        .expect("commit gain")
        .expect("gain outcome");
    let raised_gain = seeded.bus.snapshot().tracks[&seeded.audio_track_id].audio_clips
        [&seeded.audio_clip_id]
        .gain_db
        .get();
    assert!(raised_gain > -2.0);

    assert!(!handle_gain_line_click(&mut state, audio_key, 500));
    assert!(handle_gain_line_click(&mut state, audio_key, 720));
    commit_reset_clip_gain(
        &mut seeded.bus,
        &seeded.registry,
        seeded.audio_track_id,
        seeded.audio_clip_id,
    )
    .expect("reset gain");
    assert_eq!(
        seeded.bus.snapshot().tracks[&seeded.audio_track_id].audio_clips[&seeded.audio_clip_id]
            .gain_db
            .get(),
        0.0
    );

    let loop_center = Vec2::new(
        geom.loop_extend_rect.origin.x + geom.loop_extend_rect.size.x * 0.5,
        geom.loop_extend_rect.origin.y + geom.loop_extend_rect.size.y * 0.5,
    );
    assert!(begin_handle_drag(
        &mut state,
        &audio_entry,
        ClipHandleKind::LoopExtend,
        loop_center,
    ));
    assert!(update_handle_drag(
        &mut state,
        &audio_entry,
        Vec2::new(vs.tick_to_x(PPQ * 12), loop_center.y),
        &vs,
        120_000,
    ));
    let preview_cmds = build_timeline_clip_ops_canvas_commands(
        &state,
        &seeded.bus.snapshot(),
        &vs,
        Vec2::new(1200.0, 300.0),
    );
    assert!(
        preview_cmds
            .iter()
            .any(|c| matches!(c, Draw2dCommand::Line { .. }))
    );
    commit_handle_drag(&mut seeded.bus, &seeded.registry, &mut state)
        .expect("commit loop extend")
        .expect("loop outcome");
    assert_eq!(
        seeded.bus.snapshot().tracks[&seeded.audio_track_id].audio_clips[&seeded.audio_clip_id]
            .duration
            .get(),
        PPQ * 12
    );

    let _ = seeded.bus.undo().expect("undo loop extend");
    assert_eq!(
        seeded.bus.snapshot().tracks[&seeded.audio_track_id].audio_clips[&seeded.audio_clip_id]
            .duration
            .get(),
        PPQ * 4
    );
}

#[test]
fn context_menu_actions_split_duplicate_curve_mute_and_rename() {
    let mut seeded = setup_seeded_project();
    let vs = TimelineViewState {
        pixels_per_tick: 0.25,
        ..TimelineViewState::default()
    };
    let mut state = TimelineClipOpsState::default();
    let viewport = Rect::new(0.0, 0.0, 1024.0, 600.0);

    let clips = collect_clip_bounds(&seeded.bus.snapshot(), &vs);
    let audio_entry = clips
        .iter()
        .find(|c| c.key.is_audio())
        .expect("audio")
        .clone();
    open_context_menu(
        &mut state,
        &audio_entry,
        Vec2::new(980.0, 560.0),
        PPQ * 2,
        viewport,
    );

    let action = handle_context_menu_key(&mut state, ContextMenuKey::Enter)
        .expect("first enabled action is split");
    assert_eq!(action, ContextMenuAction::SplitAtPlayhead);
    execute_context_menu_action(
        &mut seeded.bus,
        &seeded.registry,
        &mut state,
        action,
        PPQ * 2,
    )
    .expect("split audio clip");
    assert_eq!(
        seeded.bus.snapshot().tracks[&seeded.audio_track_id]
            .audio_clips
            .len(),
        2
    );

    let _ = seeded.bus.undo().expect("undo split");
    assert_eq!(
        seeded.bus.snapshot().tracks[&seeded.audio_track_id]
            .audio_clips
            .len(),
        1
    );

    state.selection.replace_single(audio_entry.key);
    execute_context_menu_action(
        &mut seeded.bus,
        &seeded.registry,
        &mut state,
        ContextMenuAction::SetFadeCurve(AudioFadeCurve::EqualPower),
        PPQ * 2,
    )
    .expect("set fade curve");
    assert_eq!(
        seeded.bus.snapshot().tracks[&seeded.audio_track_id].audio_clips[&seeded.audio_clip_id]
            .fade_curve,
        AudioFadeCurve::EqualPower
    );

    execute_context_menu_action(
        &mut seeded.bus,
        &seeded.registry,
        &mut state,
        ContextMenuAction::DuplicateClip,
        PPQ * 2,
    )
    .expect("duplicate audio");
    assert_eq!(
        seeded.bus.snapshot().tracks[&seeded.audio_track_id]
            .audio_clips
            .len(),
        2
    );

    let rename = execute_context_menu_action(
        &mut seeded.bus,
        &seeded.registry,
        &mut state,
        ContextMenuAction::OpenRename,
        PPQ * 2,
    )
    .expect("open rename");
    assert!(matches!(rename, ContextMenuOutcome::RenameRequested(_)));

    let color = execute_context_menu_action(
        &mut seeded.bus,
        &seeded.registry,
        &mut state,
        ContextMenuAction::OpenColorPicker,
        PPQ * 2,
    )
    .expect("open color picker");
    assert!(matches!(color, ContextMenuOutcome::ColorPickerRequested(_)));
}

#[test]
fn clip_ops_headless_dark_light_render_and_menu_click() {
    let mut runtime = AppRuntime::new(
        ClipOpsHarnessApp {
            initial_theme: ThemeKind::Dark,
            viewport_width: 1280.0,
        },
        Vec2::new(1280.0, 720.0),
    );
    assert!(runtime.frame(1.0 / 60.0).primitives > 0);

    runtime.set_theme(ThemeKind::Light);
    runtime.invalidate();
    assert!(runtime.frame(1.0 / 60.0).primitives > 0);

    runtime.dispatch(AppEvent::Click {
        node: KEY_MENU_MUTE,
        pos: Vec2::ZERO,
        count: 1,
    });
    runtime.invalidate();
    assert!(runtime.frame(1.0 / 60.0).primitives > 0);

    let state = runtime.state();
    assert_eq!(state.received_actions, vec![ContextMenuAction::ToggleMute]);
    assert!(
        state.seeded.bus.snapshot().tracks[&state.seeded.audio_track_id].audio_clips
            [&state.seeded.audio_clip_id]
            .muted
    );
    assert_ne!(marquee_fill_color(true), marquee_fill_color(false));
    assert_ne!(
        selection_border_color(true, true),
        selection_border_color(false, true)
    );
    assert_ne!(
        fade_accent_color(true, true),
        fade_accent_color(false, true)
    );
    assert_ne!(gain_line_color(true, true), gain_line_color(false, true));
    assert_ne!(loop_notch_color(true, true), loop_notch_color(false, true));
}

#[test]
fn clip_ops_ui_copy_zero_engineering_jargon() {
    let banned = "ADR,MCP,RPC,SHA-256,DSP,Epoch,Wave,Bridge,Issue,PR,DTO,PPQ,Vulkan,FFI,unbound-ui,Revision,TransactionBus,LockFree,PatchGraph,ViewBuilder,crates/";
    assert!(!UI_COPY_CATALOG.is_empty());
    let dynamic = [
        format_fade_capsule(true, PPQ / 2, 120_000),
        format_fade_capsule(false, PPQ, 120_000),
        format_gain_capsule(2.4),
        format_loop_capsule(4, PPQ * 16),
        format_selection_badge(3),
    ];
    for text in UI_COPY_CATALOG
        .iter()
        .copied()
        .chain(dynamic.iter().map(String::as_str))
    {
        assert!(!text.trim().is_empty());
        assert!(banned.split(',').all(|term| !text.contains(term)));
    }
}

#[test]
fn m5_timeline_clip_ops_offscreen_render_standard_and_narrow_dual_theme() {
    let capture_dir =
        std::env::var_os("TIMELINE_CLIP_OPS_CAPTURE_DIR").map(std::path::PathBuf::from);
    if let Some(dir) = &capture_dir {
        std::fs::create_dir_all(dir).expect("create capture dir");
    }

    let cases = [
        ("standard_1280x800_dark", 1280u32, 800u32, ThemeKind::Dark),
        ("standard_1280x800_light", 1280u32, 800u32, ThemeKind::Light),
        ("narrow_1024x720_dark", 1024u32, 720u32, ThemeKind::Dark),
        ("narrow_1024x720_light", 1024u32, 720u32, ThemeKind::Light),
    ];

    let mut standard_dark_img = None;

    for (name, w, h, theme) in cases {
        let app = ClipOpsHarnessApp {
            initial_theme: theme,
            viewport_width: w as f32,
        };
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, w, h) else {
            return;
        };
        harness.runtime_mut().set_theme(theme);
        let img = harness.render_frame(0.0).expect("render offscreen frame");

        let full_rect = Rect::new(0.0, 0.0, w as f32, h as f32);
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save screenshot png");
        }

        if name == "standard_1280x800_dark" {
            standard_dark_img = Some(img);
        } else if name == "standard_1280x800_light"
            && let Some(dark_img) = &standard_dark_img
        {
            assert!(img.diff_region_ratio(dark_img, full_rect, 4) > 0.01);
        }
    }
}
