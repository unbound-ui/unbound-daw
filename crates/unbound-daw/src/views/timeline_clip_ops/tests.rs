use unbound_daw_core::audio_clip::AudioFadeCurve;
use unbound_daw_core::id::{AudioClipId, ClipId, TrackId};
use unbound_daw_core::timebase::PPQ;
use unbound_ui::math::{Rect, Vec2};

use crate::views::timeline_clip_ops::context_menu::{
    CONTEXT_MENU_EDGE_MARGIN_PX, ContextMenuAction, ContextMenuKey, build_context_menu_items,
    clamp_context_menu_rect, handle_context_menu_key, open_context_menu,
};
use crate::views::timeline_clip_ops::copy::{
    UI_COPY_CATALOG, format_fade_capsule, format_gain_capsule, format_loop_capsule,
    format_selection_badge,
};
use crate::views::timeline_clip_ops::handles::{
    HANDLE_HIT_RADIUS_PX, MAX_CLIP_GAIN_DB, MIN_CLIP_GAIN_DB, begin_handle_drag,
    clamp_fade_in_ticks, clamp_fade_out_ticks, compute_clip_handle_geometry,
    compute_loop_extend_preview, gain_db_from_vertical_drag, handle_gain_line_click,
    hit_test_clip_handles, quantize_gain_db, update_handle_drag,
};
use crate::views::timeline_clip_ops::marquee::{
    begin_marquee, cancel_marquee, finish_marquee, update_marquee,
};
use crate::views::timeline_clip_ops::state::{
    ActiveHandleDrag, ClipBoundsEntry, ClipHandleKind, ClipSelectionKey, MarqueeSelectionMode,
    TimelineClipOpsState,
};
use crate::views::viewmodel::TimelineViewState;

fn make_midi_entry(track: u64, clip: u64, track_index: usize, rect: Rect) -> ClipBoundsEntry {
    ClipBoundsEntry {
        key: ClipSelectionKey::Midi {
            track_id: TrackId::new(track),
            clip_id: ClipId::new(clip),
        },
        track_index,
        rect,
        start_tick: 0,
        duration_ticks: PPQ * 4,
        source_phrase_ticks: PPQ * 4,
        fade_in_ticks: 0,
        fade_out_ticks: 0,
        fade_curve: AudioFadeCurve::Linear,
        gain_db: 0.0,
        muted: false,
        loop_enabled: false,
        color_index: 1,
        name: "主旋律片段".to_string(),
    }
}

fn make_audio_entry(track: u64, clip: u64, track_index: usize, rect: Rect) -> ClipBoundsEntry {
    ClipBoundsEntry {
        key: ClipSelectionKey::Audio {
            track_id: TrackId::new(track),
            clip_id: AudioClipId::new(clip),
        },
        track_index,
        rect,
        start_tick: 0,
        duration_ticks: PPQ * 4,
        source_phrase_ticks: PPQ * 2,
        fade_in_ticks: PPQ / 2,
        fade_out_ticks: PPQ / 2,
        fade_curve: AudioFadeCurve::EqualPower,
        gain_db: -3.5,
        muted: false,
        loop_enabled: true,
        color_index: 2,
        name: "主鼓组音频".to_string(),
    }
}

#[test]
fn marquee_cross_track_hit_and_shift_add_toggle() {
    let clips = vec![
        make_midi_entry(1, 10, 0, Rect::new(20.0, 40.0, 120.0, 48.0)),
        make_audio_entry(2, 20, 1, Rect::new(80.0, 100.0, 160.0, 48.0)),
        make_midi_entry(3, 30, 2, Rect::new(300.0, 160.0, 100.0, 48.0)),
    ];
    let mut state = TimelineClipOpsState::default();

    begin_marquee(
        &mut state,
        Vec2::new(10.0, 35.0),
        MarqueeSelectionMode::Replace,
    );
    let count = update_marquee(&mut state, Vec2::new(150.0, 130.0), &clips);
    assert_eq!(count, 2);
    assert!(state.is_selected(&clips[0].key));
    assert!(state.is_selected(&clips[1].key));
    assert!(!state.is_selected(&clips[2].key));
    assert!(finish_marquee(&mut state).is_some());

    begin_marquee(
        &mut state,
        Vec2::new(280.0, 150.0),
        MarqueeSelectionMode::Add,
    );
    let count_add = update_marquee(&mut state, Vec2::new(420.0, 220.0), &clips);
    assert_eq!(count_add, 3);
    assert!(finish_marquee(&mut state).is_some());

    begin_marquee(
        &mut state,
        Vec2::new(15.0, 35.0),
        MarqueeSelectionMode::Toggle,
    );
    let count_toggle = update_marquee(&mut state, Vec2::new(100.0, 95.0), &clips);
    assert_eq!(count_toggle, 2);
    assert!(!state.is_selected(&clips[0].key));
    assert!(state.is_selected(&clips[1].key));
    assert!(state.is_selected(&clips[2].key));

    cancel_marquee(&mut state);
    assert_eq!(state.selection_count(), 3);
    assert!(state.is_selected(&clips[0].key));
}

#[test]
fn handle_hit_priority_and_boundary_clamping() {
    let view_state = TimelineViewState {
        pixels_per_tick: 0.25,
        ..TimelineViewState::default()
    };
    let audio = make_audio_entry(
        1,
        100,
        0,
        Rect::new(0.0, 36.0, PPQ as f32 * 4.0 * 0.25, 64.0),
    );
    let geom = compute_clip_handle_geometry(&audio, &view_state);

    assert_eq!(
        hit_test_clip_handles(
            std::slice::from_ref(&audio),
            &view_state,
            geom.fade_in_center,
            HANDLE_HIT_RADIUS_PX,
        ),
        Some((audio.key, ClipHandleKind::FadeIn))
    );
    assert_eq!(
        hit_test_clip_handles(
            std::slice::from_ref(&audio),
            &view_state,
            geom.fade_out_center,
            HANDLE_HIT_RADIUS_PX,
        ),
        Some((audio.key, ClipHandleKind::FadeOut))
    );
    let loop_center = Vec2::new(
        geom.loop_extend_rect.origin.x + geom.loop_extend_rect.size.x * 0.5,
        geom.loop_extend_rect.origin.y + geom.loop_extend_rect.size.y * 0.5,
    );
    assert_eq!(
        hit_test_clip_handles(
            std::slice::from_ref(&audio),
            &view_state,
            loop_center,
            HANDLE_HIT_RADIUS_PX,
        ),
        Some((audio.key, ClipHandleKind::LoopExtend))
    );
    let gain_mid = Vec2::new(
        (geom.gain_line_x0 + geom.gain_line_x1) * 0.5,
        geom.gain_line_y,
    );
    assert_eq!(
        hit_test_clip_handles(
            std::slice::from_ref(&audio),
            &view_state,
            gain_mid,
            HANDLE_HIT_RADIUS_PX,
        ),
        Some((audio.key, ClipHandleKind::GainLine))
    );

    assert_eq!(clamp_fade_in_ticks(PPQ * 5, PPQ, PPQ * 4), PPQ * 3);
    assert_eq!(clamp_fade_out_ticks(PPQ * 5, PPQ * 2, PPQ * 4), PPQ * 2);

    assert_eq!(quantize_gain_db(20.0), MAX_CLIP_GAIN_DB);
    assert_eq!(quantize_gain_db(-40.0), MIN_CLIP_GAIN_DB);
    assert!((quantize_gain_db(3.14) - 3.1).abs() < 1e-6);
    assert_eq!(quantize_gain_db(-0.01), 0.0);

    let higher = gain_db_from_vertical_drag(0.0, -24.0, 64.0);
    assert!(higher > 0.0 && higher <= MAX_CLIP_GAIN_DB);
    let lower = gain_db_from_vertical_drag(0.0, 24.0, 64.0);
    assert!(lower < 0.0 && lower >= MIN_CLIP_GAIN_DB);

    let (dur, reps) = compute_loop_extend_preview(PPQ * 2, PPQ * 6);
    assert_eq!(dur, PPQ * 6);
    assert_eq!(reps, 3);

    let mut state = TimelineClipOpsState::default();
    assert!(!handle_gain_line_click(&mut state, audio.key, 1_000));
    assert!(handle_gain_line_click(&mut state, audio.key, 1_250));
    assert!(!handle_gain_line_click(&mut state, audio.key, 2_000));

    assert!(begin_handle_drag(
        &mut state,
        &audio,
        ClipHandleKind::FadeIn,
        geom.fade_in_center,
    ));
    assert!(update_handle_drag(
        &mut state,
        &audio,
        Vec2::new(audio.rect.size.x * 2.0, geom.fade_in_center.y),
        &view_state,
        120_000,
    ));
    match state.active_handle {
        Some(ActiveHandleDrag::FadeIn { preview_ticks, .. }) => {
            assert_eq!(preview_ticks + audio.fade_out_ticks, audio.duration_ticks);
        }
        other => panic!("unexpected drag state: {other:?}"),
    }
}

#[test]
fn context_menu_viewport_clamping_and_keyboard_navigation() {
    let viewport = Rect::new(0.0, 0.0, 640.0, 400.0);
    let clamped =
        clamp_context_menu_rect(Vec2::new(630.0, 390.0), Vec2::new(232.0, 310.0), viewport);
    assert!(clamped.origin.x >= CONTEXT_MENU_EDGE_MARGIN_PX);
    assert!(clamped.origin.y >= CONTEXT_MENU_EDGE_MARGIN_PX);
    assert!(
        clamped.origin.x + clamped.size.x <= viewport.size.x - CONTEXT_MENU_EDGE_MARGIN_PX + 0.1
    );
    assert!(
        clamped.origin.y + clamped.size.y <= viewport.size.y - CONTEXT_MENU_EDGE_MARGIN_PX + 0.1
    );

    let midi = make_midi_entry(1, 10, 0, Rect::new(20.0, 40.0, 120.0, 48.0));
    let midi_items = build_context_menu_items(&midi, 0, 1);
    assert!(!midi_items[0].enabled);
    assert!(!midi_items[2].enabled);
    assert!(!midi_items[3].enabled);
    assert!(midi_items[1].enabled);

    let mut state = TimelineClipOpsState::default();
    open_context_menu(&mut state, &midi, Vec2::new(620.0, 380.0), 0, viewport);
    let focused_first = state
        .context_menu
        .as_ref()
        .and_then(|m| m.focused_index)
        .expect("focused enabled item");
    assert_eq!(focused_first, 1);

    assert_eq!(
        handle_context_menu_key(&mut state, ContextMenuKey::Down),
        None
    );
    let focused_next = state
        .context_menu
        .as_ref()
        .and_then(|m| m.focused_index)
        .expect("skipped disabled items");
    assert_eq!(focused_next, 7);

    assert_eq!(
        handle_context_menu_key(&mut state, ContextMenuKey::Enter),
        Some(ContextMenuAction::OpenColorPicker)
    );
    assert!(state.context_menu.is_none());

    open_context_menu(&mut state, &midi, Vec2::new(100.0, 100.0), PPQ, viewport);
    assert_eq!(
        handle_context_menu_key(&mut state, ContextMenuKey::End),
        None
    );
    assert_eq!(
        handle_context_menu_key(&mut state, ContextMenuKey::Enter),
        Some(ContextMenuAction::DeleteClip)
    );

    open_context_menu(&mut state, &midi, Vec2::new(100.0, 100.0), PPQ, viewport);
    assert_eq!(
        handle_context_menu_key(&mut state, ContextMenuKey::Escape),
        None
    );
    assert!(state.context_menu.is_none());
}

#[test]
fn ui_copy_catalog_pure_chinese_no_jargon() {
    let forbidden = [
        "ADR",
        "Issue",
        "PR",
        "unbound-ui",
        "Vulkan",
        "FFI",
        "MCP",
        "PPQ",
        "TransactionBus",
        "ViewBuilder",
    ];
    let dynamic = [
        format_fade_capsule(true, PPQ / 2, 120_000),
        format_fade_capsule(false, PPQ, 120_000),
        format_gain_capsule(3.2),
        format_gain_capsule(-6.0),
        format_gain_capsule(0.0),
        format_loop_capsule(3, PPQ * 12),
        format_selection_badge(4),
    ];
    for text in UI_COPY_CATALOG
        .iter()
        .copied()
        .chain(dynamic.iter().map(String::as_str))
    {
        assert!(!text.trim().is_empty());
        for term in forbidden {
            assert!(!text.contains(term), "forbidden term {term} in {text}");
        }
    }
}
