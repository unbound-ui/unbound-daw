#[path = "."]
mod views {
    pub use unbound_daw::views::studio_theme;

    #[path = "../src/views/spectrum_waterfall_ui/mod.rs"]
    pub mod spectrum_waterfall_ui;
}

use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::spectrum_waterfall_ui::copy::{
    COPY_AXIS_FREQ, COPY_AXIS_LEVEL, COPY_AXIS_TIME, COPY_EMPTY_OVERLAY_HINT,
    COPY_EMPTY_WATERFALL_HINT, COPY_LEGEND_HEADING, COPY_MODE_DUAL, COPY_MODE_OVERLAY,
    COPY_MODE_WATERFALL, COPY_OVERLAY_HEADING, COPY_STATUS_PAUSED, COPY_STATUS_RUNNING,
    COPY_TOGGLE_FREEZE, COPY_TOGGLE_FROZEN, COPY_TOGGLE_GRID, COPY_TOGGLE_PEAK_HOLD,
    COPY_TRACK_STATE_HIDDEN, COPY_TRACK_STATE_MUTED, COPY_TRACK_STATE_SOLO,
    COPY_TRACK_STATE_VISIBLE, COPY_UNIT_DB, COPY_UNIT_HZ, COPY_UNIT_MS, COPY_UNIT_SEC,
    COPY_VIEW_TITLE, COPY_WATERFALL_HEADING, UI_COPY_CATALOG, format_db_readout,
    format_freq_readout, format_overlay_summary, format_status_line, format_time_readout,
    format_waterfall_summary,
};
use crate::views::spectrum_waterfall_ui::{
    DEFAULT_CEILING_DB, DEFAULT_FLOOR_DB, DEFAULT_MAX_HISTORY_SLICES, Draw2dContext,
    MAX_HEADER_PRIMITIVES, MAX_LEGEND_PRIMITIVES, MAX_OVERLAY_PRIMITIVES, MAX_OVERLAY_TRACKS,
    MAX_WATERFALL_PRIMITIVES, SPECTRUM_WATERFALL_MAX_PRIMITIVES, SpectrumBandSlice,
    SpectrumWaterfallColors, SpectrumWaterfallEvent, SpectrumWaterfallLayout,
    SpectrumWaterfallState, SpectrumWaterfallView, SpectrumWaterfallViewMode, TrackSpectrumCurve,
    WATERFALL_BANDS, blend_rgba8,
};
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

fn rect_has_positive_finite_size(r: Rect) -> bool {
    r.origin.x.is_finite()
        && r.origin.y.is_finite()
        && r.size.x.is_finite()
        && r.size.y.is_finite()
        && r.size.x > 0.0
        && r.size.y > 0.0
}

fn rect_within(inner: Rect, outer: Rect) -> bool {
    let eps = 0.01_f32;
    inner.origin.x >= outer.origin.x - eps
        && inner.origin.y >= outer.origin.y - eps
        && inner.origin.x + inner.size.x <= outer.origin.x + outer.size.x + eps
        && inner.origin.y + inner.size.y <= outer.origin.y + outer.size.y + eps
}

fn rects_overlap(a: Rect, b: Rect) -> bool {
    let eps = 0.01_f32;
    let a_right = a.origin.x + a.size.x;
    let a_bottom = a.origin.y + a.size.y;
    let b_right = b.origin.x + b.size.x;
    let b_bottom = b.origin.y + b.size.y;
    a.origin.x + eps < b_right
        && a_right - eps > b.origin.x
        && a.origin.y + eps < b_bottom
        && a_bottom - eps > b.origin.y
}

fn assert_pairwise_disjoint(labeled: &[(&str, Rect)]) {
    for (i, (name_a, rect_a)) in labeled.iter().enumerate() {
        assert!(
            rect_has_positive_finite_size(*rect_a),
            "rect {name_a} must have positive finite size: {rect_a:?}"
        );
        for (name_b, rect_b) in labeled.iter().skip(i + 1) {
            assert!(
                !rects_overlap(*rect_a, *rect_b),
                "rects {name_a} ({rect_a:?}) and {name_b} ({rect_b:?}) overlap"
            );
        }
    }
}

fn assert_commands_finite(cmds: &[Draw2dCommand]) {
    for cmd in cmds {
        match cmd {
            Draw2dCommand::RoundedRect {
                rect,
                radii,
                stroke_width,
                opacity,
                ..
            } => {
                assert!(rect_has_positive_finite_size(*rect));
                for radius in radii {
                    assert!(radius.is_finite() && *radius >= 0.0);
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
                for p in points {
                    assert!(p.x.is_finite() && p.y.is_finite());
                }
                assert!(width.is_finite() && *width >= 0.0);
                assert!(opacity.is_finite() && *opacity >= 0.0 && *opacity <= 1.0);
            }
            Draw2dCommand::FillPolygon {
                points, opacity, ..
            } => {
                for p in points {
                    assert!(p.x.is_finite() && p.y.is_finite());
                }
                assert!(opacity.is_finite() && *opacity >= 0.0 && *opacity <= 1.0);
            }
            _ => {}
        }
    }
}

fn has_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
}

fn stress_state() -> SpectrumWaterfallState {
    let mut state = SpectrumWaterfallState::new();
    state.max_history_slices = DEFAULT_MAX_HISTORY_SLICES;
    for s in 0..(DEFAULT_MAX_HISTORY_SLICES + 16) {
        let mut bands = [DEFAULT_FLOOR_DB; WATERFALL_BANDS];
        for (b, slot) in bands.iter_mut().enumerate() {
            let fn_idx = b as f32 / (WATERFALL_BANDS - 1) as f32;
            let wave = (s as f32 * 0.35 + fn_idx * 5.0).sin() * 20.0;
            *slot = (-30.0 + wave - fn_idx * 15.0).clamp(DEFAULT_FLOOR_DB, DEFAULT_CEILING_DB);
        }
        state.push_slice(SpectrumBandSlice::new((s as f64) * 40.0, bands));
    }
    for t in 0..(MAX_OVERLAY_TRACKS + 2) {
        let mut bands = [DEFAULT_FLOOR_DB; WATERFALL_BANDS];
        for (b, slot) in bands.iter_mut().enumerate() {
            let val = -48.0 + (t as f32) * 3.0 + ((b as f32) * 0.4).cos() * 14.0;
            *slot = val.clamp(DEFAULT_FLOOR_DB, -0.5);
        }
        state.push_track(TrackSpectrumCurve::new(
            (t + 1) as u32,
            format!("轨{}", t + 1),
            t,
            bands,
        ));
    }
    state.selected_track_id = Some(1);
    state.hover_band_index = Some(16);
    state
}

#[test]
fn suite_four_theme_tokens_are_distinct_and_token_faithful() {
    let themes = DawThemeId::ALL;
    assert_eq!(themes.len(), 4);

    let bridges: Vec<SpectrumWaterfallColors> = themes
        .iter()
        .copied()
        .map(SpectrumWaterfallColors::for_theme)
        .collect();

    for (i, a) in bridges.iter().enumerate() {
        let tokens = StudioThemeTokens::for_theme(a.theme_id);
        assert_eq!(a.canvas_bg, tokens.surface.canvas);
        assert_eq!(a.panel_bg, tokens.surface.panel);
        assert_eq!(a.card_bg, tokens.surface.card);
        assert_eq!(a.header_bg, tokens.surface.panel);
        assert_eq!(a.plot_bg, tokens.surface.canvas);
        assert_eq!(a.border_subtle, tokens.border.subtle);
        assert_eq!(a.border_strong, tokens.border.strong);
        assert_eq!(a.focus_ring, tokens.border.focus_ring);
        assert_eq!(a.text_primary, tokens.text.primary);
        assert_eq!(a.text_secondary, tokens.text.secondary);
        assert_eq!(a.text_disabled, tokens.text.disabled);
        assert_eq!(a.text_on_accent, tokens.text.on_accent);
        assert_eq!(a.accent_primary, tokens.accent.primary);
        assert_eq!(a.accent_soft, tokens.accent.soft);
        assert_eq!(a.selection_fill, tokens.accent.selection_fill);
        assert_eq!(a.selection_border, tokens.accent.selection_border);
        assert_eq!(a.grid_major, tokens.timeline.grid_bar);
        assert_eq!(a.grid_minor, tokens.timeline.grid_beat);
        assert_eq!(a.lcd_bg, tokens.lcd.background);
        assert_eq!(a.lcd_border, tokens.lcd.border);
        assert_eq!(a.lcd_digits, tokens.lcd.primary_digits);
        assert_eq!(a.waterfall_low, tokens.acoustic_meter.green);
        assert_eq!(a.waterfall_mid, tokens.acoustic_meter.yellow);
        assert_eq!(a.waterfall_high, tokens.acoustic_meter.red);
        assert_eq!(a.peak_hold, tokens.acoustic_meter.peak_hold);
        assert_eq!(a.meter_track_bg, tokens.acoustic_meter.track_bg);
        assert_eq!(a.meter_segment_off, tokens.acoustic_meter.segment_off);
        assert_eq!(a.status_success, tokens.status.success);
        assert_eq!(a.status_warning, tokens.status.warning);
        assert_eq!(a.status_error, tokens.status.error);

        for slot in 0..MAX_OVERLAY_TRACKS {
            assert_eq!(a.track_color(slot), tokens.track_swatch(slot).accent_bar);
            assert_eq!(
                a.track_color(slot + MAX_OVERLAY_TRACKS),
                a.track_color(slot)
            );
        }

        let ridge_low = a.waterfall_ridge_color(0.0, 0.0);
        let ridge_high = a.waterfall_ridge_color(1.0, 1.0);
        assert_ne!(ridge_low, ridge_high);
        let skirt_front = a.waterfall_skirt_color(0.0);
        let skirt_back = a.waterfall_skirt_color(1.0);
        assert_eq!(skirt_front.a, 228);
        assert_eq!(skirt_back.a, 228);

        for b in bridges.iter().skip(i + 1) {
            assert_ne!(a.canvas_bg, b.canvas_bg);
            assert_ne!(a.theme_id, b.theme_id);
        }
    }
}

#[test]
fn suite_non_overlapping_layouts_at_1280x800_and_1024x720() {
    let viewports = [
        Rect::new(0.0, 0.0, 1280.0, 800.0),
        Rect::new(0.0, 0.0, 1024.0, 720.0),
    ];

    for &viewport in &viewports {
        for mode in SpectrumWaterfallViewMode::ALL {
            let layout = SpectrumWaterfallLayout::compute(viewport, mode);

            assert!(rect_within(layout.header_rect, viewport));
            assert!(rect_within(layout.footer_rect, viewport));
            assert!(rect_within(layout.legend_rect, viewport));

            let mut major_regions = vec![
                ("header", layout.header_rect),
                ("legend", layout.legend_rect),
                ("footer", layout.footer_rect),
            ];
            if let Some(wf) = layout.waterfall_rect {
                assert!(rect_within(wf, viewport));
                major_regions.push(("waterfall", wf));
            }
            if let Some(ov) = layout.overlay_rect {
                assert!(rect_within(ov, viewport));
                major_regions.push(("overlay", ov));
            }
            assert_pairwise_disjoint(&major_regions);

            match mode {
                SpectrumWaterfallViewMode::Waterfall => {
                    assert!(layout.waterfall_rect.is_some());
                    assert!(layout.overlay_rect.is_none());
                }
                SpectrumWaterfallViewMode::MultiTrackOverlay => {
                    assert!(layout.waterfall_rect.is_none());
                    assert!(layout.overlay_rect.is_some());
                }
                SpectrumWaterfallViewMode::DualSplit => {
                    assert!(layout.waterfall_rect.is_some());
                    assert!(layout.overlay_rect.is_some());
                }
            }

            let header_controls = [
                ("tab_waterfall", layout.mode_tab_rects[0]),
                ("tab_overlay", layout.mode_tab_rects[1]),
                ("tab_dual", layout.mode_tab_rects[2]),
                ("toggle_freeze", layout.toggle_freeze_rect),
                ("toggle_peak", layout.toggle_peak_rect),
                ("toggle_grid", layout.toggle_grid_rect),
            ];
            for (name, rect) in &header_controls {
                assert!(
                    rect_within(*rect, layout.header_rect),
                    "{name} must stay inside header_rect at {viewport:?}"
                );
            }
            assert_pairwise_disjoint(&header_controls);

            let row_rects: Vec<(&str, Rect)> = [
                ("row_0", layout.track_row_rect(0)),
                ("row_1", layout.track_row_rect(1)),
                ("row_2", layout.track_row_rect(2)),
                ("row_3", layout.track_row_rect(3)),
            ]
            .to_vec();
            for (name, rect) in &row_rects {
                assert!(
                    rect_within(*rect, layout.legend_rect),
                    "{name} must stay inside legend_rect at {viewport:?}"
                );
            }
            assert_pairwise_disjoint(&row_rects);
        }
    }
}

#[test]
fn suite_primitive_budgets_across_themes_viewports_and_states() {
    let viewports = [
        Rect::new(0.0, 0.0, 1280.0, 800.0),
        Rect::new(0.0, 0.0, 1024.0, 720.0),
    ];
    let states = [
        SpectrumWaterfallState::new(),
        SpectrumWaterfallState::demo_state(),
        stress_state(),
    ];

    for theme_id in DawThemeId::ALL {
        for &viewport in &viewports {
            for base_state in &states {
                let mut state = base_state.clone();
                for mode in SpectrumWaterfallViewMode::ALL {
                    state.set_mode(mode);
                    let mut cmds = Draw2dContext::new();
                    let stats = SpectrumWaterfallView::render_with_stats(
                        &mut cmds, viewport, theme_id, &state,
                    );
                    assert!(stats.total_primitives > 0);
                    assert_eq!(stats.total_primitives, cmds.len());
                    assert!(stats.total_primitives <= SPECTRUM_WATERFALL_MAX_PRIMITIVES);
                    assert!(stats.header_primitives <= MAX_HEADER_PRIMITIVES);
                    assert!(stats.waterfall_primitives <= MAX_WATERFALL_PRIMITIVES);
                    assert!(stats.overlay_primitives <= MAX_OVERLAY_PRIMITIVES);
                    assert!(stats.legend_primitives <= MAX_LEGEND_PRIMITIVES);
                    assert_eq!(
                        stats.total_primitives,
                        stats.header_primitives
                            + stats.waterfall_primitives
                            + stats.overlay_primitives
                            + stats.legend_primitives
                    );
                    assert_commands_finite(&cmds);

                    let mut render_only_cmds = Draw2dContext::new();
                    let rendered = SpectrumWaterfallView::render(
                        &mut render_only_cmds,
                        viewport,
                        theme_id,
                        &state,
                    );
                    assert_eq!(rendered, stats.total_primitives);
                }
            }
        }
    }
}

#[test]
fn suite_simplified_chinese_copy_and_formatters() {
    assert_eq!(UI_COPY_CATALOG.len(), 36);
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry.chars().all(|ch| !ch.is_ascii_alphabetic()),
            "copy entry contains ASCII letter: {entry}"
        );
        assert!(
            has_cjk(entry),
            "copy entry must include Simplified Chinese characters: {entry}"
        );
    }

    assert_eq!(
        SpectrumWaterfallViewMode::Waterfall.label(),
        COPY_MODE_WATERFALL
    );
    assert_eq!(
        SpectrumWaterfallViewMode::MultiTrackOverlay.label(),
        COPY_MODE_OVERLAY
    );
    assert_eq!(SpectrumWaterfallViewMode::DualSplit.label(), COPY_MODE_DUAL);

    let required_constants = [
        COPY_VIEW_TITLE,
        COPY_TOGGLE_FREEZE,
        COPY_TOGGLE_FROZEN,
        COPY_TOGGLE_PEAK_HOLD,
        COPY_TOGGLE_GRID,
        COPY_WATERFALL_HEADING,
        COPY_OVERLAY_HEADING,
        COPY_LEGEND_HEADING,
        COPY_AXIS_FREQ,
        COPY_AXIS_TIME,
        COPY_AXIS_LEVEL,
        COPY_TRACK_STATE_VISIBLE,
        COPY_TRACK_STATE_HIDDEN,
        COPY_TRACK_STATE_SOLO,
        COPY_TRACK_STATE_MUTED,
        COPY_EMPTY_WATERFALL_HINT,
        COPY_EMPTY_OVERLAY_HINT,
    ];
    for item in required_constants {
        assert!(UI_COPY_CATALOG.contains(&item));
    }

    let db_nan = format_db_readout(f32::NAN);
    assert!(db_nan.contains("-96.0") && db_nan.contains(COPY_UNIT_DB));
    let db_pos = format_db_readout(-3.25);
    assert!(db_pos.contains("-3.2") || db_pos.contains("-3.3"));
    assert!(db_pos.contains(COPY_UNIT_DB));

    let hz_low = format_freq_readout(0.0);
    assert!(hz_low.contains("20") && hz_low.contains(COPY_UNIT_HZ));
    let hz_high = format_freq_readout(4500.0);
    assert!(hz_high.contains("4.5") && hz_high.contains(COPY_UNIT_HZ));

    let ms_neg = format_time_readout(-5.0);
    assert!(ms_neg.contains("0") && ms_neg.contains(COPY_UNIT_MS));
    let sec_val = format_time_readout(2250.0);
    assert!(sec_val.contains("2.25") && sec_val.contains(COPY_UNIT_SEC));

    let wf_summary = format_waterfall_summary(16, 1800.0);
    assert!(wf_summary.contains("16") && wf_summary.contains("1.80"));
    let ov_summary = format_overlay_summary(3, 4);
    assert!(ov_summary.contains("3/4") && has_cjk(&ov_summary));

    let status_live = format_status_line(false, -6.0, WATERFALL_BANDS);
    assert!(status_live.contains(COPY_STATUS_RUNNING) && status_live.contains("32"));
    let status_frozen = format_status_line(true, f32::INFINITY, WATERFALL_BANDS);
    assert!(status_frozen.contains(COPY_STATUS_PAUSED) && status_frozen.contains("-96.0"));
}

#[test]
fn suite_pointer_interactions_and_state_invariants() {
    let viewports = [
        Rect::new(0.0, 0.0, 1280.0, 800.0),
        Rect::new(0.0, 0.0, 1024.0, 720.0),
    ];

    for &viewport in &viewports {
        let mut state = SpectrumWaterfallState::demo_state();
        let layout = SpectrumWaterfallLayout::compute(viewport, state.mode);

        let nan_events = SpectrumWaterfallView::handle_pointer_event(
            viewport,
            [f32::NAN, 10.0],
            true,
            &mut state,
        );
        assert!(nan_events.is_empty());

        let peak_btn = layout.toggle_peak_rect;
        let peak_ev = SpectrumWaterfallView::handle_pointer_event(
            viewport,
            [peak_btn.origin.x + 10.0, peak_btn.origin.y + 10.0],
            true,
            &mut state,
        );
        assert_eq!(peak_ev, vec![SpectrumWaterfallEvent::TogglePeakHold(false)]);
        assert!(!state.show_peak_hold);

        let grid_btn = layout.toggle_grid_rect;
        let grid_ev = SpectrumWaterfallView::handle_pointer_event(
            viewport,
            [grid_btn.origin.x + 10.0, grid_btn.origin.y + 10.0],
            true,
            &mut state,
        );
        assert_eq!(grid_ev, vec![SpectrumWaterfallEvent::ToggleGrid(false)]);
        assert!(!state.show_grid);

        if let Some(ov) = layout.overlay_rect {
            let hover_ev = SpectrumWaterfallView::handle_pointer_event(
                viewport,
                [ov.origin.x + ov.size.x * 0.5, ov.origin.y + ov.size.y * 0.5],
                false,
                &mut state,
            );
            assert_eq!(hover_ev.len(), 1);
            assert!(matches!(hover_ev[0], SpectrumWaterfallEvent::HoverBand(_)));
            assert!(state.hover_band_index.is_some());
        }

        let overlay_tab = layout.mode_tab_rects[1];
        let mode_ev = SpectrumWaterfallView::handle_pointer_event(
            viewport,
            [overlay_tab.origin.x + 10.0, overlay_tab.origin.y + 10.0],
            true,
            &mut state,
        );
        assert_eq!(
            mode_ev,
            vec![SpectrumWaterfallEvent::SelectMode(
                SpectrumWaterfallViewMode::MultiTrackOverlay
            )]
        );
    }

    let stressed = stress_state();
    assert_eq!(stressed.slices.len(), DEFAULT_MAX_HISTORY_SLICES);
    assert_eq!(stressed.tracks.len(), MAX_OVERLAY_TRACKS);

    let mut curve = TrackSpectrumCurve::new(10, "测试轨".to_string(), 0, [-12.0; WATERFALL_BANDS]);
    curve.update_bands([f32::NAN; WATERFALL_BANDS], 3.0);
    assert_eq!(curve.band_db[0], DEFAULT_FLOOR_DB);
    assert_eq!(curve.peak_db[0], -15.0);

    let a = Rgba8::new(0, 100, 200, 255);
    let b = Rgba8::new(200, 100, 0, 255);
    assert_eq!(blend_rgba8(a, b, -2.0), a);
    assert_eq!(blend_rgba8(a, b, 2.0), b);
}
