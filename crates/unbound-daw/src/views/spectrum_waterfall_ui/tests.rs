use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::spectrum_waterfall_ui::copy::{
    UI_COPY_CATALOG, format_db_readout, format_freq_readout, format_time_readout,
};
use crate::views::spectrum_waterfall_ui::{
    DEFAULT_FLOOR_DB, Draw2dContext, MAX_HEADER_PRIMITIVES, MAX_LEGEND_PRIMITIVES,
    MAX_OVERLAY_PRIMITIVES, MAX_WATERFALL_PRIMITIVES, SPECTRUM_WATERFALL_MAX_PRIMITIVES,
    SpectrumBandSlice, SpectrumWaterfallColors, SpectrumWaterfallEvent, SpectrumWaterfallLayout,
    SpectrumWaterfallState, SpectrumWaterfallView, SpectrumWaterfallViewMode, WATERFALL_BANDS,
    blend_rgba8,
};
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

fn assert_commands_finite(cmds: &[Draw2dCommand]) {
    for cmd in cmds {
        match cmd {
            Draw2dCommand::RoundedRect { rect, .. } => {
                assert!(rect.origin.x.is_finite());
                assert!(rect.origin.y.is_finite());
                assert!(rect.size.x.is_finite());
                assert!(rect.size.y.is_finite());
            }
            Draw2dCommand::Line { start, end, .. } => {
                assert!(start.x.is_finite());
                assert!(start.y.is_finite());
                assert!(end.x.is_finite());
                assert!(end.y.is_finite());
            }
            Draw2dCommand::Polyline { points, .. } => {
                for p in points {
                    assert!(p.x.is_finite());
                    assert!(p.y.is_finite());
                }
            }
            Draw2dCommand::FillPolygon { points, .. } => {
                for p in points {
                    assert!(p.x.is_finite());
                    assert!(p.y.is_finite());
                }
            }
            _ => {}
        }
    }
}

#[test]
fn ui_copy_catalog_is_non_empty_and_simplified_chinese_only() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry.chars().all(|ch| !ch.is_ascii_alphabetic()),
            "unexpected ASCII alphabetic char in UI copy entry: {entry}"
        );
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
    }
}

#[test]
fn all_four_themes_derive_distinct_tokens_without_literals() {
    let dark = SpectrumWaterfallColors::from_tokens(StudioThemeTokens::for_theme(DawThemeId::Dark));
    let light =
        SpectrumWaterfallColors::from_tokens(StudioThemeTokens::for_theme(DawThemeId::Light));
    let warm =
        SpectrumWaterfallColors::from_tokens(StudioThemeTokens::for_theme(DawThemeId::WarmAnalog));
    let hc = SpectrumWaterfallColors::from_tokens(StudioThemeTokens::for_theme(
        DawThemeId::HighContrast,
    ));

    assert_ne!(dark.canvas_bg, light.canvas_bg);
    assert_ne!(dark.canvas_bg, warm.canvas_bg);
    assert_ne!(dark.canvas_bg, hc.canvas_bg);
    assert_ne!(light.canvas_bg, warm.canvas_bg);
    assert_ne!(light.canvas_bg, hc.canvas_bg);
    assert_ne!(warm.canvas_bg, hc.canvas_bg);

    for theme_id in DawThemeId::ALL {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let bridge = SpectrumWaterfallColors::from_tokens(tokens);
        assert_eq!(bridge.theme_id, theme_id);
        assert_eq!(bridge.canvas_bg, tokens.surface.canvas);
        assert_eq!(bridge.accent_primary, tokens.accent.primary);
        assert_eq!(bridge.text_primary, tokens.text.primary);
        assert_eq!(bridge.waterfall_low, tokens.acoustic_meter.green);
        assert_eq!(bridge.waterfall_mid, tokens.acoustic_meter.yellow);
        assert_eq!(bridge.waterfall_high, tokens.acoustic_meter.red);
    }
}

#[test]
fn four_themes_by_two_viewports_respect_primitive_budgets() {
    let viewports = [
        Rect::new(0.0, 0.0, 960.0, 540.0),
        Rect::new(0.0, 0.0, 1440.0, 900.0),
    ];
    let mut state = SpectrumWaterfallState::demo_state();

    for theme_id in DawThemeId::ALL {
        for &viewport in &viewports {
            for mode in SpectrumWaterfallViewMode::ALL {
                state.set_mode(mode);
                let mut cmds = Draw2dContext::new();
                let stats =
                    SpectrumWaterfallView::render_with_stats(&mut cmds, viewport, theme_id, &state);
                assert!(stats.total_primitives > 0);
                assert_eq!(stats.total_primitives, cmds.len());
                assert!(stats.total_primitives <= SPECTRUM_WATERFALL_MAX_PRIMITIVES);
                assert!(stats.header_primitives <= MAX_HEADER_PRIMITIVES);
                assert!(stats.waterfall_primitives <= MAX_WATERFALL_PRIMITIVES);
                assert!(stats.overlay_primitives <= MAX_OVERLAY_PRIMITIVES);
                assert!(stats.legend_primitives <= MAX_LEGEND_PRIMITIVES);
                assert_commands_finite(&cmds);
            }
        }
    }
}

#[test]
fn empty_state_renders_safely_within_budget() {
    let state = SpectrumWaterfallState::new();
    let viewport = Rect::new(0.0, 0.0, 1280.0, 720.0);
    let mut cmds = Draw2dContext::new();
    let stats =
        SpectrumWaterfallView::render_with_stats(&mut cmds, viewport, DawThemeId::Dark, &state);
    assert!(stats.total_primitives > 0);
    assert!(stats.total_primitives <= SPECTRUM_WATERFALL_MAX_PRIMITIVES);
    assert_commands_finite(&cmds);
}

#[test]
fn freeze_and_history_cap_work_as_expected() {
    let mut state = SpectrumWaterfallState::new();
    state.max_history_slices = 4;
    for i in 0..7_u32 {
        let bands = [-(i as f32) * 3.0; WATERFALL_BANDS];
        state.push_slice(SpectrumBandSlice::new(f64::from(i) * 50.0, bands));
    }
    assert_eq!(state.slices.len(), 4);
    assert_eq!(state.slices[0].time_ms, 150.0);

    assert!(state.toggle_freeze());
    state.push_slice(SpectrumBandSlice::new(999.0, [0.0; WATERFALL_BANDS]));
    assert_eq!(state.slices.len(), 4);
    assert_eq!(state.slices[3].time_ms, 300.0);

    state.clear_history();
    assert!(state.slices.is_empty());
}

#[test]
fn solo_mute_and_visibility_filter_overlay_tracks() {
    let mut state = SpectrumWaterfallState::demo_state();
    assert_eq!(state.visible_tracks().len(), 4);

    assert_eq!(state.toggle_track_visibility(2), Some(false));
    assert_eq!(state.visible_tracks().len(), 3);

    assert_eq!(state.toggle_track_solo(4), Some(true));
    let solo_only = state.visible_tracks();
    assert_eq!(solo_only.len(), 1);
    assert_eq!(solo_only[0].track_id, 4);

    if let Some(track) = state.tracks.iter_mut().find(|t| t.track_id == 4) {
        track.muted = true;
    }
    assert!(state.visible_tracks().is_empty());
}

#[test]
fn pointer_events_toggle_mode_and_controls() {
    let viewport = Rect::new(0.0, 0.0, 1280.0, 720.0);
    let mut state = SpectrumWaterfallState::demo_state();
    let layout = SpectrumWaterfallLayout::compute(viewport, state.mode);

    let wf_tab = layout.mode_tab_rects[0];
    let events = SpectrumWaterfallView::handle_pointer_event(
        viewport,
        [wf_tab.origin.x + 8.0, wf_tab.origin.y + 8.0],
        true,
        &mut state,
    );
    assert_eq!(
        events,
        vec![SpectrumWaterfallEvent::SelectMode(
            SpectrumWaterfallViewMode::Waterfall
        )]
    );
    assert_eq!(state.mode, SpectrumWaterfallViewMode::Waterfall);

    let freeze_btn = layout.toggle_freeze_rect;
    let freeze_events = SpectrumWaterfallView::handle_pointer_event(
        viewport,
        [freeze_btn.origin.x + 8.0, freeze_btn.origin.y + 8.0],
        true,
        &mut state,
    );
    assert_eq!(
        freeze_events,
        vec![SpectrumWaterfallEvent::ToggleFreeze(true)]
    );

    let row0 = layout.track_row_rect(0);
    let row_events = SpectrumWaterfallView::handle_pointer_event(
        viewport,
        [row0.origin.x + 12.0, row0.origin.y + 12.0],
        true,
        &mut state,
    );
    assert_eq!(
        row_events,
        vec![
            SpectrumWaterfallEvent::SelectTrack(1),
            SpectrumWaterfallEvent::ToggleTrackVisible {
                track_id: 1,
                visible: false,
            }
        ]
    );
}

#[test]
fn blend_and_formatters_clamp_non_finite_inputs() {
    let a = Rgba8::new(10, 20, 30, 255);
    let b = Rgba8::new(210, 220, 230, 255);
    assert_eq!(blend_rgba8(a, b, 0.0), a);
    assert_eq!(blend_rgba8(a, b, 1.0), b);
    assert_eq!(blend_rgba8(a, b, f32::NAN), a);
    assert_eq!(blend_rgba8(a, b, 0.5), Rgba8::new(110, 120, 130, 255));

    assert!(format_db_readout(f32::NAN).contains("-96.0"));
    assert!(format_db_readout(DEFAULT_FLOOR_DB).contains("-96.0"));
    assert!(format_freq_readout(f32::INFINITY).contains("20"));
    assert!(format_freq_readout(2500.0).contains("2.5"));
    assert!(format_time_readout(-10.0).contains("0"));
    assert!(format_time_readout(1500.0).contains("1.50"));
}
