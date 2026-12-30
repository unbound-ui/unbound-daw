mod views {
    pub use unbound_daw::views::studio_theme;
    #[path = "../src/views/spectrum_waterfall_ui/mod.rs"]
    pub mod spectrum_waterfall_ui;
}

use unbound_daw::views::studio_theme::palette::Rgba8;
use unbound_daw::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use views::spectrum_waterfall_ui::copy::{
    COPY_EMPTY_OVERLAY_HINT, COPY_EMPTY_WATERFALL_HINT, COPY_STATUS_PAUSED, COPY_STATUS_RUNNING,
    COPY_UNIT_DB, COPY_UNIT_HZ, COPY_UNIT_MS, COPY_UNIT_SEC, UI_COPY_CATALOG, format_db_readout,
    format_freq_readout, format_overlay_summary, format_status_line, format_time_readout,
    format_waterfall_summary,
};
use views::spectrum_waterfall_ui::{
    DEFAULT_CEILING_DB, DEFAULT_FLOOR_DB, DEFAULT_MAX_HISTORY_SLICES, Draw2dContext,
    KEY_SPECTRUM_WATERFALL_CANVAS, KEY_SPECTRUM_WATERFALL_ROOT, MAX_HEADER_PRIMITIVES,
    MAX_LEGEND_PRIMITIVES, MAX_OVERLAY_PRIMITIVES, MAX_OVERLAY_TRACKS, MAX_WATERFALL_PRIMITIVES,
    SPECTRUM_WATERFALL_MAX_PRIMITIVES, SpectrumBandSlice, SpectrumWaterfallColors,
    SpectrumWaterfallEvent, SpectrumWaterfallLayout, SpectrumWaterfallState,
    SpectrumWaterfallView, SpectrumWaterfallViewMode, TrackSpectrumCurve, WATERFALL_BANDS,
    blend_rgba8,
};

fn rect_is_finite(rect: Rect) -> bool {
    rect.origin.x.is_finite()
        && rect.origin.y.is_finite()
        && rect.size.x.is_finite()
        && rect.size.y.is_finite()
        && rect.size.x >= 0.0
        && rect.size.y >= 0.0
}

fn rect_center(rect: Rect) -> [f32; 2] {
    [
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    ]
}

fn rect_within(inner: Rect, outer: Rect) -> bool {
    inner.origin.x >= outer.origin.x - 1e-3
        && inner.origin.y >= outer.origin.y - 1e-3
        && inner.origin.x + inner.size.x <= outer.origin.x + outer.size.x + 1e-3
        && inner.origin.y + inner.size.y <= outer.origin.y + outer.size.y + 1e-3
}

fn rects_overlap(lhs: Rect, rhs: Rect) -> bool {
    lhs.origin.x < rhs.origin.x + rhs.size.x - 1e-3
        && lhs.origin.x + lhs.size.x > rhs.origin.x + 1e-3
        && lhs.origin.y < rhs.origin.y + rhs.size.y - 1e-3
        && lhs.origin.y + lhs.size.y > rhs.origin.y + 1e-3
}

fn has_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
}

fn leaked_dev_tokens() -> [&'static str; 16] {
    [
        concat!("TO", "DO"),
        concat!("TB", "D"),
        concat!("FIX", "ME"),
        concat!("ADR", "-"),
        concat!("PR", " #"),
        concat!("Issue", " #"),
        concat!("RF", "C"),
        concat!("Draw", "2d"),
        concat!("To", "ken"),
        concat!("un", "safe"),
        concat!("pan", "ic"),
        concat!("ex", "tern"),
        concat!("Hash", "Map"),
        concat!(".r", "s"),
        concat!("cra", "tes/"),
        concat!("sr", "c/"),
    ]
}

fn assert_no_leaked_dev_copy(text: &str) {
    for token in leaked_dev_tokens() {
        assert!(!text.contains(token), "leaked token '{token}' in: {text}");
    }
}

fn assert_commands_finite_and_clean(commands: &[Draw2dCommand]) {
    for cmd in commands {
        match cmd {
            Draw2dCommand::RoundedRect {
                rect,
                radii,
                stroke_width,
                opacity,
                ..
            } => {
                assert!(rect_is_finite(*rect));
                for r in radii {
                    assert!(r.is_finite() && *r >= 0.0);
                }
                assert!(stroke_width.is_finite() && *stroke_width >= 0.0);
                assert!(opacity.is_finite() && *opacity >= 0.0 && *opacity <= 1.0);
            }
            Draw2dCommand::Line {
                start,
                end,
                width,
                opacity,
                ..
            } => {
                assert!(start.x.is_finite() && start.y.is_finite());
                assert!(end.x.is_finite() && end.y.is_finite());
                assert!(width.is_finite() && *width >= 0.0);
                assert!(opacity.is_finite() && *opacity >= 0.0 && *opacity <= 1.0);
            }
            Draw2dCommand::Polyline {
                points,
                width,
                opacity,
                ..
            } => {
                assert!(!points.is_empty());
                for p in points {
                    assert!(p.x.is_finite() && p.y.is_finite());
                }
                assert!(width.is_finite() && *width >= 0.0);
                assert!(opacity.is_finite() && *opacity >= 0.0 && *opacity <= 1.0);
            }
            Draw2dCommand::FillPolygon {
                points, opacity, ..
            } => {
                assert!(points.len() >= 3);
                for p in points {
                    assert!(p.x.is_finite() && p.y.is_finite());
                }
                assert!(opacity.is_finite() && *opacity >= 0.0 && *opacity <= 1.0);
            }
            Draw2dCommand::Text { bounds, text, .. } => {
                assert!(rect_is_finite(*bounds));
                assert!(!text.trim().is_empty());
                assert_no_leaked_dev_copy(text);
            }
            _ => {}
        }
    }
}

fn collect_texts(commands: &[Draw2dCommand]) -> Vec<&str> {
    let mut out = Vec::new();
    for cmd in commands {
        if let Draw2dCommand::Text { text, .. } = cmd {
            out.push(text.as_str());
        }
    }
    out
}

#[test]
fn ui_copy_catalog_and_formatters_are_clean_simplified_chinese() {
    assert_eq!(UI_COPY_CATALOG.len(), 36);
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(entry.chars().all(|ch| !ch.is_ascii_alphabetic()));
        assert!(has_cjk(entry));
        assert_no_leaked_dev_copy(entry);
    }

    assert_eq!(
        format_db_readout(f32::NAN),
        format!("-96.0 {COPY_UNIT_DB}")
    );
    assert_eq!(
        format_db_readout(f32::NEG_INFINITY),
        format!("-96.0 {COPY_UNIT_DB}")
    );
    assert_eq!(
        format_db_readout(DEFAULT_FLOOR_DB),
        format!("-96.0 {COPY_UNIT_DB}")
    );
    assert_eq!(
        format_db_readout(DEFAULT_CEILING_DB),
        format!("+0.0 {COPY_UNIT_DB}")
    );
    assert_eq!(format_db_readout(-12.34), format!("-12.3 {COPY_UNIT_DB}"));

    assert_eq!(format_freq_readout(f32::NAN), format!("20 {COPY_UNIT_HZ}"));
    assert_eq!(
        format_freq_readout(f32::INFINITY),
        format!("20 {COPY_UNIT_HZ}")
    );
    assert_eq!(format_freq_readout(-50.0), format!("20 {COPY_UNIT_HZ}"));
    assert_eq!(format_freq_readout(440.0), format!("440 {COPY_UNIT_HZ}"));
    assert_eq!(format_freq_readout(2500.0), format!("2.5 千{COPY_UNIT_HZ}"));

    assert_eq!(format_time_readout(f64::NAN), format!("0 {COPY_UNIT_MS}"));
    assert_eq!(format_time_readout(-25.0), format!("0 {COPY_UNIT_MS}"));
    assert_eq!(format_time_readout(320.0), format!("320 {COPY_UNIT_MS}"));
    assert_eq!(format_time_readout(1500.0), format!("1.50 {COPY_UNIT_SEC}"));

    let wf_summary = format_waterfall_summary(16, 1800.0);
    assert!(wf_summary.contains("16"));
    assert!(wf_summary.contains("1.80"));
    assert_no_leaked_dev_copy(&wf_summary);

    let ov_summary = format_overlay_summary(3, 4);
    assert!(ov_summary.contains("3/4"));
    assert_no_leaked_dev_copy(&ov_summary);

    let running_status = format_status_line(false, -6.5, WATERFALL_BANDS);
    assert!(running_status.contains(COPY_STATUS_RUNNING));
    assert!(running_status.contains("-6.5"));
    assert!(running_status.contains("32"));
    assert_no_leaked_dev_copy(&running_status);

    let paused_status = format_status_line(true, f32::NAN, WATERFALL_BANDS);
    assert!(paused_status.contains(COPY_STATUS_PAUSED));
    assert!(paused_status.contains("-96.0"));
    assert_no_leaked_dev_copy(&paused_status);
}

#[test]
fn all_four_themes_map_tokens_and_produce_distinct_palettes() {
    let mut bgs = Vec::new();
    for theme_id in DawThemeId::ALL {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let from_tokens = SpectrumWaterfallColors::from_tokens(tokens);
        let by_id = SpectrumWaterfallColors::for_theme(theme_id);
        assert_eq!(from_tokens, by_id);
        assert_eq!(from_tokens.theme_id, theme_id);
        assert_eq!(from_tokens.canvas_bg, tokens.surface.canvas);
        assert_eq!(from_tokens.panel_bg, tokens.surface.panel);
        assert_eq!(from_tokens.accent_primary, tokens.accent.primary);
        assert_eq!(from_tokens.text_primary, tokens.text.primary);
        assert_eq!(from_tokens.waterfall_low, tokens.acoustic_meter.green);
        assert_eq!(from_tokens.waterfall_mid, tokens.acoustic_meter.yellow);
        assert_eq!(from_tokens.waterfall_high, tokens.acoustic_meter.red);
        assert_eq!(
            from_tokens.track_color(MAX_OVERLAY_TRACKS + 2),
            from_tokens.track_color(2)
        );
        let low_ridge = from_tokens.waterfall_ridge_color(0.0, 0.0);
        let high_ridge = from_tokens.waterfall_ridge_color(1.0, 1.0);
        let nan_ridge = from_tokens.waterfall_ridge_color(f32::NAN, f32::NAN);
        assert_eq!(nan_ridge, low_ridge);
        assert_ne!(low_ridge, high_ridge);
        let skirt_front = from_tokens.waterfall_skirt_color(0.0);
        let skirt_back = from_tokens.waterfall_skirt_color(1.0);
        assert_eq!(skirt_front.a, 228);
        assert_eq!(skirt_back.a, 228);
        bgs.push(from_tokens.canvas_bg);
    }

    for i in 0..bgs.len() {
        for j in (i + 1)..bgs.len() {
            assert_ne!(bgs[i], bgs[j]);
        }
    }
}

#[test]
fn four_themes_by_three_viewports_by_three_modes_respect_budgets_and_finiteness() {
    let viewports = [
        Rect::new(0.0, 0.0, 960.0, 540.0),
        Rect::new(0.0, 0.0, 1280.0, 720.0),
        Rect::new(0.0, 0.0, 1440.0, 900.0),
    ];
    let mut state = SpectrumWaterfallState::demo_state();
    state.hover_band_index = Some(12);

    for theme_id in DawThemeId::ALL {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        for &viewport in &viewports {
            for mode in SpectrumWaterfallViewMode::ALL {
                state.set_mode(mode);
                let mut ctx = Draw2dContext::new();
                let stats =
                    SpectrumWaterfallView::render_with_stats(&mut ctx, viewport, theme_id, &state);
                assert!(stats.total_primitives > 0);
                assert_eq!(stats.total_primitives, ctx.len());
                assert!(stats.total_primitives <= SPECTRUM_WATERFALL_MAX_PRIMITIVES);
                assert!(stats.header_primitives <= MAX_HEADER_PRIMITIVES);
                assert!(stats.waterfall_primitives <= MAX_WATERFALL_PRIMITIVES);
                assert!(stats.overlay_primitives <= MAX_OVERLAY_PRIMITIVES);
                assert!(stats.legend_primitives <= MAX_LEGEND_PRIMITIVES);
                assert_commands_finite_and_clean(&ctx);

                let mut ctx_tokens = Draw2dContext::new();
                let stats_tokens = SpectrumWaterfallView::render_with_tokens(
                    &mut ctx_tokens,
                    viewport,
                    tokens,
                    &state,
                );
                assert_eq!(stats, stats_tokens);
                assert_eq!(ctx.len(), ctx_tokens.len());

                let mut ctx_wrap = Draw2dContext::new();
                let count = SpectrumWaterfallView::render(&mut ctx_wrap, viewport, theme_id, &state);
                assert_eq!(count, stats.total_primitives);
            }
        }
    }
}

#[test]
fn layout_geometry_is_ordered_and_mode_specific() {
    let viewport = Rect::new(0.0, 0.0, 1280.0, 720.0);

    let wf = SpectrumWaterfallLayout::compute(viewport, SpectrumWaterfallViewMode::Waterfall);
    assert!(wf.waterfall_rect.is_some());
    assert!(wf.overlay_rect.is_none());

    let ov =
        SpectrumWaterfallLayout::compute(viewport, SpectrumWaterfallViewMode::MultiTrackOverlay);
    assert!(ov.waterfall_rect.is_none());
    assert!(ov.overlay_rect.is_some());

    let dual = SpectrumWaterfallLayout::compute(viewport, SpectrumWaterfallViewMode::DualSplit);
    assert!(dual.waterfall_rect.is_some());
    assert!(dual.overlay_rect.is_some());

    if let (Some(wf_rect), Some(ov_rect)) = (dual.waterfall_rect, dual.overlay_rect) {
        assert!(!rects_overlap(wf_rect, ov_rect));
        assert!(!rects_overlap(wf_rect, dual.legend_rect));
        assert!(!rects_overlap(ov_rect, dual.legend_rect));
        assert!(wf_rect.origin.y + wf_rect.size.y <= ov_rect.origin.y + 1e-3);
    }

    let header_controls = [
        dual.mode_tab_rects[0],
        dual.mode_tab_rects[1],
        dual.mode_tab_rects[2],
        dual.toggle_freeze_rect,
        dual.toggle_peak_rect,
        dual.toggle_grid_rect,
    ];
    for i in 0..header_controls.len() {
        assert!(rect_within(header_controls[i], dual.header_rect));
        for j in (i + 1)..header_controls.len() {
            assert!(!rects_overlap(header_controls[i], header_controls[j]));
        }
    }

    let row0 = dual.track_row_rect(0);
    let row1 = dual.track_row_rect(1);
    let row2 = dual.track_row_rect(2);
    assert!(row0.origin.y + row0.size.y <= row1.origin.y + 1e-3);
    assert!(row1.origin.y + row1.size.y <= row2.origin.y + 1e-3);
}

#[test]
fn empty_and_tiny_viewports_render_safely_with_hints() {
    let empty = SpectrumWaterfallState::new();
    let viewport = Rect::new(0.0, 0.0, 1280.0, 720.0);
    let mut ctx = Draw2dContext::new();
    let stats =
        SpectrumWaterfallView::render_with_stats(&mut ctx, viewport, DawThemeId::Dark, &empty);
    assert!(stats.total_primitives > 0);
    assert!(stats.total_primitives <= SPECTRUM_WATERFALL_MAX_PRIMITIVES);
    assert_commands_finite_and_clean(&ctx);
    let texts = collect_texts(&ctx);
    assert!(texts.iter().any(|t| *t == COPY_EMPTY_WATERFALL_HINT));
    assert!(texts.iter().any(|t| *t == COPY_EMPTY_OVERLAY_HINT));

    let tiny = Rect::new(0.0, 0.0, 120.0, 120.0);
    let mut tiny_ctx = Draw2dContext::new();
    let demo = SpectrumWaterfallState::demo_state();
    let tiny_stats =
        SpectrumWaterfallView::render_with_stats(&mut tiny_ctx, tiny, DawThemeId::Light, &demo);
    assert!(tiny_stats.total_primitives <= SPECTRUM_WATERFALL_MAX_PRIMITIVES);
    assert_commands_finite_and_clean(&tiny_ctx);
}

#[test]
fn slice_history_cap_freeze_and_peak_computation() {
    let negative_slice = SpectrumBandSlice::new(-42.0, [f32::NAN; WATERFALL_BANDS]);
    assert_eq!(negative_slice.time_ms, 0.0);
    assert_eq!(negative_slice.peak_db(), DEFAULT_FLOOR_DB);

    let nan_time_slice = SpectrumBandSlice::new(f64::NAN, [-18.0; WATERFALL_BANDS]);
    assert_eq!(nan_time_slice.time_ms, 0.0);
    assert_eq!(nan_time_slice.peak_db(), -18.0);

    let mut state = SpectrumWaterfallState::default();
    state.max_history_slices = 0;
    state.push_slice(SpectrumBandSlice::new(10.0, [-30.0; WATERFALL_BANDS]));
    state.push_slice(SpectrumBandSlice::new(20.0, [-12.0; WATERFALL_BANDS]));
    assert_eq!(state.slices.len(), 1);
    assert_eq!(state.slices[0].time_ms, 20.0);

    assert!(state.toggle_freeze());
    state.push_slice(SpectrumBandSlice::new(30.0, [-1.0; WATERFALL_BANDS]));
    assert_eq!(state.slices.len(), 1);
    assert_eq!(state.slices[0].time_ms, 20.0);

    assert!(!state.toggle_freeze());
    state.clear_history();
    assert!(state.slices.is_empty());
}

#[test]
fn track_push_limit_update_solo_mute_and_visibility_matrix() {
    let mut state = SpectrumWaterfallState::new();
    for id in 0..(MAX_OVERLAY_TRACKS as u32 + 3) {
        let mut bands = [-40.0; WATERFALL_BANDS];
        bands[0] = -10.0 - (id as f32);
        state.push_track(TrackSpectrumCurve::new(
            id + 1,
            format!("轨 {}", id + 1),
            id as usize,
            bands,
        ));
    }
    assert_eq!(state.tracks.len(), MAX_OVERLAY_TRACKS);

    assert_eq!(state.toggle_track_visibility(999), None);
    assert_eq!(state.toggle_track_solo(999), None);

    let mut curve = TrackSpectrumCurve::new(1, "主轨".to_string(), 0, [-12.0; WATERFALL_BANDS]);
    let mut next = [-24.0; WATERFALL_BANDS];
    next[0] = f32::NAN;
    curve.update_bands(next, 3.0);
    assert_eq!(curve.band_db[0], DEFAULT_FLOOR_DB);
    assert_eq!(curve.peak_db[0], -15.0);
    curve.update_bands([-6.0; WATERFALL_BANDS], -10.0);
    assert_eq!(curve.peak_db[0], -6.0);

    state.tracks[0].muted = true;
    assert_eq!(state.visible_tracks().len(), MAX_OVERLAY_TRACKS - 1);
    assert_eq!(state.toggle_track_solo(2), Some(true));
    let solo_list = state.visible_tracks();
    assert_eq!(solo_list.len(), 1);
    assert_eq!(solo_list[0].track_id, 2);
    assert_eq!(state.toggle_track_visibility(2), Some(false));
    assert_eq!(state.visible_tracks().len(), MAX_OVERLAY_TRACKS - 2);
    assert!(state.current_peak_db().is_finite());
}

#[test]
fn pointer_events_cover_hover_tabs_toggles_tracks_and_non_finite_coords() {
    let viewport = Rect::new(0.0, 0.0, 1280.0, 720.0);
    let mut state = SpectrumWaterfallState::demo_state();
    let layout = SpectrumWaterfallLayout::compute(viewport, state.mode);

    assert!(
        SpectrumWaterfallView::handle_pointer_event(viewport, [f32::NAN, 10.0], true, &mut state)
            .is_empty()
    );
    assert!(
        SpectrumWaterfallView::handle_pointer_event(
            viewport,
            [10.0, f32::INFINITY],
            true,
            &mut state
        )
        .is_empty()
    );

    if let Some(ov_rect) = layout.overlay_rect {
        let hover_pt = rect_center(ov_rect);
        let hover_ev =
            SpectrumWaterfallView::handle_pointer_event(viewport, hover_pt, false, &mut state);
        assert_eq!(hover_ev.len(), 1);
        assert!(matches!(hover_ev[0], SpectrumWaterfallEvent::HoverBand(_)));
        let repeat_ev =
            SpectrumWaterfallView::handle_pointer_event(viewport, hover_pt, false, &mut state);
        assert!(repeat_ev.is_empty());
    }

    for (idx, expected_mode) in SpectrumWaterfallViewMode::ALL.iter().copied().enumerate() {
        let tab_pt = rect_center(layout.mode_tab_rects[idx]);
        let ev = SpectrumWaterfallView::handle_pointer_event(viewport, tab_pt, true, &mut state);
        assert_eq!(ev, vec![SpectrumWaterfallEvent::SelectMode(expected_mode)]);
        assert_eq!(state.mode, expected_mode);
    }

    let freeze_ev = SpectrumWaterfallView::handle_pointer_event(
        viewport,
        rect_center(layout.toggle_freeze_rect),
        true,
        &mut state,
    );
    assert_eq!(freeze_ev, vec![SpectrumWaterfallEvent::ToggleFreeze(true)]);

    let peak_ev = SpectrumWaterfallView::handle_pointer_event(
        viewport,
        rect_center(layout.toggle_peak_rect),
        true,
        &mut state,
    );
    assert_eq!(
        peak_ev,
        vec![SpectrumWaterfallEvent::TogglePeakHold(false)]
    );

    let grid_ev = SpectrumWaterfallView::handle_pointer_event(
        viewport,
        rect_center(layout.toggle_grid_rect),
        true,
        &mut state,
    );
    assert_eq!(grid_ev, vec![SpectrumWaterfallEvent::ToggleGrid(false)]);

    let row1_ev = SpectrumWaterfallView::handle_pointer_event(
        viewport,
        rect_center(layout.track_row_rect(1)),
        true,
        &mut state,
    );
    assert_eq!(
        row1_ev,
        vec![
            SpectrumWaterfallEvent::SelectTrack(2),
            SpectrumWaterfallEvent::ToggleTrackVisible {
                track_id: 2,
                visible: false,
            }
        ]
    );
    assert_eq!(state.selected_track_id, Some(2));
}

#[test]
fn grid_and_peak_hold_toggles_affect_rendered_primitives() {
    let viewport = Rect::new(0.0, 0.0, 1280.0, 720.0);
    let mut state = SpectrumWaterfallState::demo_state();

    let mut full_ctx = Draw2dContext::new();
    let full_stats =
        SpectrumWaterfallView::render_with_stats(&mut full_ctx, viewport, DawThemeId::Dark, &state);

    state.toggle_peak_hold();
    let mut no_peak_ctx = Draw2dContext::new();
    let no_peak_stats = SpectrumWaterfallView::render_with_stats(
        &mut no_peak_ctx,
        viewport,
        DawThemeId::Dark,
        &state,
    );
    assert!(no_peak_stats.overlay_primitives < full_stats.overlay_primitives);

    state.toggle_grid();
    let mut no_grid_ctx = Draw2dContext::new();
    let no_grid_stats = SpectrumWaterfallView::render_with_stats(
        &mut no_grid_ctx,
        viewport,
        DawThemeId::Dark,
        &state,
    );
    assert!(no_grid_stats.waterfall_primitives < no_peak_stats.waterfall_primitives);
    assert!(no_grid_stats.overlay_primitives < no_peak_stats.overlay_primitives);
}

#[test]
fn keys_and_blend_rgba8_invariants() {
    assert_ne!(KEY_SPECTRUM_WATERFALL_ROOT, 0);
    assert_ne!(KEY_SPECTRUM_WATERFALL_CANVAS, 0);
    assert_ne!(KEY_SPECTRUM_WATERFALL_ROOT, KEY_SPECTRUM_WATERFALL_CANVAS);

    let a = Rgba8::new(20, 40, 60, 100);
    let b = Rgba8::new(220, 240, 200, 200);
    assert_eq!(blend_rgba8(a, b, -1.0), a);
    assert_eq!(blend_rgba8(a, b, 0.0), a);
    assert_eq!(blend_rgba8(a, b, f32::NAN), a);
    assert_eq!(blend_rgba8(a, b, f32::INFINITY), a);
    assert_eq!(blend_rgba8(a, b, 1.0), b);
    assert_eq!(blend_rgba8(a, b, 2.5), b);
    assert_eq!(blend_rgba8(a, b, 0.5), Rgba8::new(120, 140, 130, 150));
}

#[test]
fn high_slice_count_samples_within_primitive_budget() {
    let mut state = SpectrumWaterfallState::new();
    for s in 0..DEFAULT_MAX_HISTORY_SLICES {
        let level = -6.0 - ((s % 12) as f32) * 3.0;
        state.push_slice(SpectrumBandSlice::new((s as f64) * 33.3, [level; WATERFALL_BANDS]));
    }
    for t in 0..MAX_OVERLAY_TRACKS {
        let level = -14.0 - (t as f32) * 4.0;
        state.push_track(TrackSpectrumCurve::new(
            (t as u32) + 1,
            format!("轨 {}", t + 1),
            t,
            [level; WATERFALL_BANDS],
        ));
    }
    state.selected_track_id = Some(1);
    state.hover_band_index = Some(WATERFALL_BANDS - 1);

    let viewport = Rect::new(0.0, 0.0, 1440.0, 900.0);
    let mut ctx = Draw2dContext::new();
    let stats =
        SpectrumWaterfallView::render_with_stats(&mut ctx, viewport, DawThemeId::WarmAnalog, &state);
    assert_eq!(stats.total_primitives, ctx.len());
    assert!(stats.header_primitives <= MAX_HEADER_PRIMITIVES);
    assert!(stats.waterfall_primitives <= MAX_WATERFALL_PRIMITIVES);
    assert!(stats.overlay_primitives <= MAX_OVERLAY_PRIMITIVES);
    assert!(stats.legend_primitives <= MAX_LEGEND_PRIMITIVES);
    assert!(stats.total_primitives <= SPECTRUM_WATERFALL_MAX_PRIMITIVES);
    assert_commands_finite_and_clean(&ctx);
}
