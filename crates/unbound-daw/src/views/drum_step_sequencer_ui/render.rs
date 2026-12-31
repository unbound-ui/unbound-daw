use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::drum_step_sequencer_ui::copy::{
    COPY_BAKE_MIDI_BTN, COPY_EMPTY_ROWS, COPY_EUCLIDEAN_INACTIVE, COPY_EUCLIDEAN_PULSES_LABEL,
    COPY_EUCLIDEAN_ROTATION_LABEL, COPY_EUCLIDEAN_STEPS_LABEL, COPY_EUCLIDEAN_TITLE,
    COPY_MUTE_SHORT, COPY_SOLO_SHORT, COPY_STEPS_16, COPY_STEPS_32, COPY_STEPS_64,
    COPY_SWING_LABEL, format_euclidean_summary, format_groove_chip, format_swing_percent,
    page_label,
};
use crate::views::drum_step_sequencer_ui::geometry::{
    DrumStepSequencerGeometry, compute_drum_step_sequencer_geometry, euclidean_polar_point,
};
use crate::views::drum_step_sequencer_ui::state::{
    Draw2dCommandList, Draw2dRect, DrumStepSequencerHitTarget, DrumStepSequencerLayoutMetrics,
    DrumStepSequencerViewState, EuclideanParamKind, EuclideanVisualMode, HitRegion, MAX_SWING_BP,
    MIN_SWING_BP, STEPS_PER_PAGE, StepLaneRowViewModel, StepSubLaneMode, compute_euclidean_pattern,
    normalize_step_count,
};
use crate::views::drum_step_sequencer_ui::theme_bridge::{DrumStepSequencerTheme, blend_rgba8};
use crate::views::studio_theme::ssot::DawThemeId;

#[must_use]
pub fn render_drum_step_sequencer(
    state: &DrumStepSequencerViewState,
    rows: &[StepLaneRowViewModel],
    swing_bp: i16,
    groove_name: &str,
    theme_id: DawThemeId,
    viewport: Draw2dRect,
    out: &mut Draw2dCommandList,
) -> DrumStepSequencerLayoutMetrics {
    let start_len = out.len();
    if !viewport.size.x.is_finite()
        || !viewport.size.y.is_finite()
        || viewport.size.x <= 1.0
        || viewport.size.y <= 1.0
    {
        return DrumStepSequencerLayoutMetrics::empty(viewport);
    }

    let theme = DrumStepSequencerTheme::for_theme(theme_id);
    let geom = compute_drum_step_sequencer_geometry(viewport, state, rows.len());
    let mut hit_regions = Vec::with_capacity(320);

    out.push(Draw2dCommand::RoundedRect {
        rect: viewport,
        radii: [6.0; 4],
        fill: DrumStepSequencerTheme::draw2d(theme.canvas_bg),
        stroke: DrumStepSequencerTheme::draw2d(theme.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    render_toolbar(
        state,
        swing_bp,
        groove_name,
        &theme,
        &geom,
        out,
        &mut hit_regions,
    );
    render_matrix(state, rows, &theme, &geom, out, &mut hit_regions);
    render_euclidean_panel(state, rows, &theme, &geom, out, &mut hit_regions);
    render_sub_lane(state, rows, &theme, &geom, out, &mut hit_regions);

    DrumStepSequencerLayoutMetrics {
        viewport,
        toolbar_rect: geom.toolbar.rect,
        matrix_rect: geom.matrix.rect,
        euclidean_rect: geom.euclidean.rect,
        sub_lane_rect: geom.sub_lane.rect,
        swing_slider_rect: geom.toolbar.swing_slider_rect,
        sub_lane_plot_rect: geom.sub_lane.plot_rect,
        visible_step_count: normalize_step_count(state.visible_step_count),
        page_index: state.clamped_page_index(),
        rendered_row_count: geom.matrix.rendered_rows,
        primitive_count: out.len().saturating_sub(start_len),
        hit_regions,
    }
}

fn render_toolbar(
    state: &DrumStepSequencerViewState,
    swing_bp: i16,
    groove_name: &str,
    theme: &DrumStepSequencerTheme,
    geom: &DrumStepSequencerGeometry,
    out: &mut Draw2dCommandList,
    hits: &mut Vec<HitRegion>,
) {
    let tb = &geom.toolbar;
    out.push(Draw2dCommand::RoundedRect {
        rect: tb.rect,
        radii: [6.0; 4],
        fill: DrumStepSequencerTheme::draw2d(theme.panel_bg),
        stroke: DrumStepSequencerTheme::draw2d(theme.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let active_steps = normalize_step_count(state.visible_step_count);
    let step_specs: [(u8, &str); 3] = [
        (16, COPY_STEPS_16),
        (32, COPY_STEPS_32),
        (64, COPY_STEPS_64),
    ];
    for (idx, (count, label)) in step_specs.into_iter().enumerate() {
        let rect = tb.step_count_rects[idx];
        let selected = active_steps == count;
        let fill = if selected {
            theme.accent_primary
        } else {
            theme.card_bg
        };
        let text_color = if selected {
            theme.text_on_accent
        } else {
            theme.text_primary
        };
        out.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [4.0; 4],
            fill: DrumStepSequencerTheme::draw2d(fill),
            stroke: DrumStepSequencerTheme::draw2d(if selected {
                theme.accent_hover
            } else {
                theme.border_subtle
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        out.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 6.0,
                rect.origin.y + 6.0,
                rect.size.x - 8.0,
                16.0,
            ),
            label,
            11.0,
            DrumStepSequencerTheme::draw2d(text_color),
        ));
        hits.push(HitRegion {
            rect,
            target: DrumStepSequencerHitTarget::StepCountButton(count),
        });
    }

    let active_page = state.clamped_page_index();
    for (page_idx, &rect) in tb.page_tab_rects.iter().enumerate() {
        let page_u8 = page_idx as u8;
        let selected = active_page == page_u8;
        out.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [4.0; 4],
            fill: DrumStepSequencerTheme::draw2d(if selected {
                theme.selection_fill
            } else {
                theme.card_bg
            }),
            stroke: DrumStepSequencerTheme::draw2d(if selected {
                theme.selection_border
            } else {
                theme.border_subtle
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        out.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 5.0,
                rect.origin.y + 6.0,
                rect.size.x - 6.0,
                16.0,
            ),
            page_label(page_u8),
            10.5,
            DrumStepSequencerTheme::draw2d(theme.text_primary),
        ));
        hits.push(HitRegion {
            rect,
            target: DrumStepSequencerHitTarget::PageTab(page_u8),
        });
    }

    out.push(Draw2dCommand::RoundedRect {
        rect: tb.groove_selector_rect,
        radii: [4.0; 4],
        fill: DrumStepSequencerTheme::draw2d(theme.lcd_bg),
        stroke: DrumStepSequencerTheme::draw2d(theme.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    out.push(Draw2dCommand::text(
        Rect::new(
            tb.groove_selector_rect.origin.x + 8.0,
            tb.groove_selector_rect.origin.y + 6.0,
            tb.groove_selector_rect.size.x - 12.0,
            16.0,
        ),
        format_groove_chip(groove_name),
        11.0,
        DrumStepSequencerTheme::draw2d(theme.lcd_digits),
    ));
    hits.push(HitRegion {
        rect: tb.groove_selector_rect,
        target: DrumStepSequencerHitTarget::GrooveSelector,
    });

    out.push(Draw2dCommand::text(
        Rect::new(
            (tb.swing_slider_rect.origin.x - 54.0).max(tb.groove_selector_rect.origin.x),
            tb.rect.origin.y + 12.0,
            52.0,
            16.0,
        ),
        COPY_SWING_LABEL,
        10.5,
        DrumStepSequencerTheme::draw2d(theme.text_secondary),
    ));

    let slider = tb.swing_slider_rect;
    out.push(Draw2dCommand::RoundedRect {
        rect: slider,
        radii: [4.0; 4],
        fill: DrumStepSequencerTheme::draw2d(theme.meter_track),
        stroke: DrumStepSequencerTheme::draw2d(theme.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let clamped_swing = swing_bp.clamp(MIN_SWING_BP, MAX_SWING_BP);
    let swing_norm = (f32::from(clamped_swing) / f32::from(MAX_SWING_BP) + 1.0) * 0.5;
    let thumb_x = slider.origin.x + swing_norm * slider.size.x;
    out.push(Draw2dCommand::Circle {
        center: Vec2::new(thumb_x, slider.origin.y + slider.size.y * 0.5),
        radius: 6.0,
        fill: DrumStepSequencerTheme::draw2d(theme.accent_primary),
        stroke: DrumStepSequencerTheme::draw2d(theme.text_on_accent),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    hits.push(HitRegion {
        rect: slider,
        target: DrumStepSequencerHitTarget::SwingSlider,
    });

    out.push(Draw2dCommand::text(
        Rect::new(
            tb.swing_value_rect.origin.x + 2.0,
            tb.swing_value_rect.origin.y + 6.0,
            tb.swing_value_rect.size.x,
            16.0,
        ),
        format_swing_percent(clamped_swing),
        10.5,
        DrumStepSequencerTheme::draw2d(theme.text_primary),
    ));

    out.push(Draw2dCommand::RoundedRect {
        rect: tb.bake_midi_rect,
        radii: [4.0; 4],
        fill: DrumStepSequencerTheme::draw2d(theme.accent_primary),
        stroke: DrumStepSequencerTheme::draw2d(theme.accent_hover),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    out.push(Draw2dCommand::text(
        Rect::new(
            tb.bake_midi_rect.origin.x + 10.0,
            tb.bake_midi_rect.origin.y + 6.0,
            tb.bake_midi_rect.size.x - 14.0,
            16.0,
        ),
        COPY_BAKE_MIDI_BTN,
        11.0,
        DrumStepSequencerTheme::draw2d(theme.text_on_accent),
    ));
    hits.push(HitRegion {
        rect: tb.bake_midi_rect,
        target: DrumStepSequencerHitTarget::BakeMidiButton,
    });
}

fn render_matrix(
    state: &DrumStepSequencerViewState,
    rows: &[StepLaneRowViewModel],
    theme: &DrumStepSequencerTheme,
    geom: &DrumStepSequencerGeometry,
    out: &mut Draw2dCommandList,
    hits: &mut Vec<HitRegion>,
) {
    let mx = &geom.matrix;
    out.push(Draw2dCommand::RoundedRect {
        rect: mx.rect,
        radii: [6.0; 4],
        fill: DrumStepSequencerTheme::draw2d(theme.panel_bg),
        stroke: DrumStepSequencerTheme::draw2d(theme.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let step_offset = state.page_step_offset();
    for local_step in 0..usize::from(STEPS_PER_PAGE) {
        let abs_step = usize::from(step_offset) + local_step;
        let cell_x = mx.grid_origin_x + (local_step as f32) * mx.step_col_width;
        let is_playhead = state.playhead_step == Some(abs_step as u8);
        let is_beat = local_step % 4 == 0;
        let lbl_color = if is_playhead {
            theme.playhead
        } else if is_beat {
            theme.text_primary
        } else {
            theme.text_secondary
        };
        out.push(Draw2dCommand::text(
            Rect::new(
                cell_x + 2.0,
                mx.header_rect.origin.y + 4.0,
                mx.step_col_width,
                14.0,
            ),
            format!("{}", abs_step + 1),
            10.0,
            DrumStepSequencerTheme::draw2d(lbl_color),
        ));
    }

    if let Some(playhead) = state.playhead_step
        && playhead >= step_offset
        && playhead < step_offset.saturating_add(STEPS_PER_PAGE)
    {
        let local_col = f32::from(playhead - step_offset);
        let ph_x = mx.grid_origin_x + local_col * mx.step_col_width;
        out.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                ph_x,
                mx.header_rect.origin.y + mx.header_rect.size.y,
                mx.step_col_width - 2.0,
                (mx.rect.size.y - mx.header_rect.size.y - 4.0).max(8.0),
            ),
            radii: [3.0; 4],
            fill: DrumStepSequencerTheme::draw2d_alpha(theme.playhead, 36),
            stroke: DrumStepSequencerTheme::draw2d(theme.playhead),
            stroke_width: 1.2,
            opacity: 1.0,
        });
    }

    if rows.is_empty() {
        out.push(Draw2dCommand::text(
            Rect::new(
                mx.rect.origin.x + 16.0,
                mx.rect.origin.y + mx.rect.size.y * 0.45,
                220.0,
                20.0,
            ),
            COPY_EMPTY_ROWS,
            12.0,
            DrumStepSequencerTheme::draw2d(theme.text_secondary),
        ));
        return;
    }

    let body_top = mx.header_rect.origin.y + mx.header_rect.size.y + 2.0;
    for (row_idx, row) in rows.iter().take(mx.rendered_rows).enumerate() {
        let row_y = body_top + (row_idx as f32) * mx.row_height;
        let is_selected = row.pad_index == state.selected_pad_row;
        let row_accent = theme.lane_accent(row.pad_index);

        let header_rect = Rect::new(
            mx.rect.origin.x + 4.0,
            row_y + 1.0,
            mx.label_col_width - 4.0,
            (mx.row_height - 2.0).max(12.0),
        );
        if is_selected {
            out.push(Draw2dCommand::RoundedRect {
                rect: header_rect,
                radii: [4.0; 4],
                fill: DrumStepSequencerTheme::draw2d(theme.selection_fill),
                stroke: DrumStepSequencerTheme::draw2d(theme.selection_border),
                stroke_width: 1.0,
                opacity: 1.0,
            });
        }

        let badge_w = 18.0_f32;
        let badge_h = (header_rect.size.y - 4.0).clamp(12.0, 18.0);
        let badge_y = header_rect.origin.y + (header_rect.size.y - badge_h) * 0.5;
        let solo_rect = Rect::new(
            header_rect.origin.x + header_rect.size.x - badge_w - 2.0,
            badge_y,
            badge_w,
            badge_h,
        );
        let mute_rect = Rect::new(
            solo_rect.origin.x - badge_w - 3.0,
            badge_y,
            badge_w,
            badge_h,
        );

        let name_w = (mute_rect.origin.x - header_rect.origin.x - 6.0).max(36.0);
        out.push(Draw2dCommand::text(
            Rect::new(
                header_rect.origin.x + 6.0,
                header_rect.origin.y + (header_rect.size.y - 13.0).max(0.0) * 0.5,
                name_w,
                14.0,
            ),
            row.pad_name.as_str(),
            11.0,
            DrumStepSequencerTheme::draw2d(if row.muted {
                theme.text_disabled
            } else {
                theme.text_primary
            }),
        ));
        hits.push(HitRegion {
            rect: Rect::new(
                header_rect.origin.x,
                header_rect.origin.y,
                name_w + 6.0,
                header_rect.size.y,
            ),
            target: DrumStepSequencerHitTarget::PadRowHeader(row.pad_index),
        });

        out.push(Draw2dCommand::RoundedRect {
            rect: mute_rect,
            radii: [3.0; 4],
            fill: DrumStepSequencerTheme::draw2d(if row.muted {
                theme.status_warning
            } else {
                theme.card_bg
            }),
            stroke: DrumStepSequencerTheme::draw2d(theme.border_subtle),
            stroke_width: 0.8,
            opacity: 1.0,
        });
        out.push(Draw2dCommand::text(
            Rect::new(
                mute_rect.origin.x + 3.0,
                mute_rect.origin.y + 1.0,
                badge_w,
                badge_h,
            ),
            COPY_MUTE_SHORT,
            9.5,
            DrumStepSequencerTheme::draw2d(if row.muted {
                theme.text_on_accent
            } else {
                theme.text_secondary
            }),
        ));
        hits.push(HitRegion {
            rect: mute_rect,
            target: DrumStepSequencerHitTarget::PadMuteButton(row.pad_index),
        });

        out.push(Draw2dCommand::RoundedRect {
            rect: solo_rect,
            radii: [3.0; 4],
            fill: DrumStepSequencerTheme::draw2d(if row.soloed {
                theme.status_success
            } else {
                theme.card_bg
            }),
            stroke: DrumStepSequencerTheme::draw2d(theme.border_subtle),
            stroke_width: 0.8,
            opacity: 1.0,
        });
        out.push(Draw2dCommand::text(
            Rect::new(
                solo_rect.origin.x + 3.0,
                solo_rect.origin.y + 1.0,
                badge_w,
                badge_h,
            ),
            COPY_SOLO_SHORT,
            9.5,
            DrumStepSequencerTheme::draw2d(if row.soloed {
                theme.text_on_accent
            } else {
                theme.text_secondary
            }),
        ));
        hits.push(HitRegion {
            rect: solo_rect,
            target: DrumStepSequencerHitTarget::PadSoloButton(row.pad_index),
        });

        for local_step in 0..usize::from(STEPS_PER_PAGE) {
            let abs_step = usize::from(step_offset) + local_step;
            let cell_rect = Rect::new(
                mx.grid_origin_x + (local_step as f32) * mx.step_col_width + 1.0,
                row_y + 2.0,
                (mx.step_col_width - 3.0).max(6.0),
                (mx.row_height - 4.0).max(8.0),
            );
            let cell = row.step_at(abs_step).copied().unwrap_or_default();
            let beat_group_alt = (local_step / 4) % 2 == 1;
            let inactive_bg = if beat_group_alt {
                theme.card_bg
            } else {
                theme.canvas_bg
            };
            let fill_color = if cell.active {
                let vel_t = (f32::from(cell.velocity.min(127)) / 127.0).clamp(0.25, 1.0);
                let blended = blend_rgba8(theme.card_bg, row_accent, vel_t);
                if row.muted {
                    blend_rgba8(theme.card_bg, blended, 0.35)
                } else {
                    blended
                }
            } else {
                inactive_bg
            };
            let border_color = if cell.active {
                row_accent
            } else if local_step % 4 == 0 {
                theme.grid_beat
            } else {
                theme.border_subtle
            };
            out.push(Draw2dCommand::RoundedRect {
                rect: cell_rect,
                radii: [3.0; 4],
                fill: DrumStepSequencerTheme::draw2d(fill_color),
                stroke: DrumStepSequencerTheme::draw2d(border_color),
                stroke_width: if cell.active { 1.1 } else { 0.7 },
                opacity: 1.0,
            });

            if cell.active && (cell.probability < 100 || cell.ratchet > 1) {
                let indicator_color = if cell.ratchet > 1 {
                    theme.status_warning
                } else {
                    theme.status_info
                };
                out.push(Draw2dCommand::Circle {
                    center: Vec2::new(
                        cell_rect.origin.x + cell_rect.size.x - 4.0,
                        cell_rect.origin.y + 4.0,
                    ),
                    radius: 2.2,
                    fill: DrumStepSequencerTheme::draw2d(indicator_color),
                    stroke: DrumStepSequencerTheme::draw2d(fill_color),
                    stroke_width: 0.4,
                    opacity: 1.0,
                });
            }

            hits.push(HitRegion {
                rect: cell_rect,
                target: DrumStepSequencerHitTarget::StepCell {
                    pad_index: row.pad_index,
                    step_index: abs_step as u8,
                },
            });
        }
    }
}

fn render_euclidean_panel(
    state: &DrumStepSequencerViewState,
    rows: &[StepLaneRowViewModel],
    theme: &DrumStepSequencerTheme,
    geom: &DrumStepSequencerGeometry,
    out: &mut Draw2dCommandList,
    hits: &mut Vec<HitRegion>,
) {
    let ep = &geom.euclidean;
    out.push(Draw2dCommand::RoundedRect {
        rect: ep.rect,
        radii: [6.0; 4],
        fill: DrumStepSequencerTheme::draw2d(theme.panel_bg),
        stroke: DrumStepSequencerTheme::draw2d(theme.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    out.push(Draw2dCommand::text(
        Rect::new(
            ep.header_rect.origin.x,
            ep.header_rect.origin.y + 5.0,
            120.0,
            18.0,
        ),
        COPY_EUCLIDEAN_TITLE,
        12.0,
        DrumStepSequencerTheme::draw2d(theme.text_primary),
    ));

    out.push(Draw2dCommand::RoundedRect {
        rect: ep.mode_toggle_rect,
        radii: [4.0; 4],
        fill: DrumStepSequencerTheme::draw2d(theme.selection_fill),
        stroke: DrumStepSequencerTheme::draw2d(theme.selection_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    out.push(Draw2dCommand::text(
        Rect::new(
            ep.mode_toggle_rect.origin.x + 8.0,
            ep.mode_toggle_rect.origin.y + 5.0,
            ep.mode_toggle_rect.size.x - 10.0,
            16.0,
        ),
        state.euclidean_mode.label(),
        10.5,
        DrumStepSequencerTheme::draw2d(theme.text_primary),
    ));
    hits.push(HitRegion {
        rect: ep.mode_toggle_rect,
        target: DrumStepSequencerHitTarget::EuclideanModeToggle,
    });

    let selected_row = rows
        .iter()
        .find(|row| row.pad_index == state.selected_pad_row)
        .or_else(|| rows.first());

    let (e_steps, e_pulses, e_rot, active_euclid) =
        match selected_row.and_then(|r| r.euclidean_pulses) {
            Some((s, p, r)) => (
                s.clamp(1, 64),
                p.min(s.clamp(1, 64)),
                r % s.clamp(1, 64),
                true,
            ),
            None => (16, 0, 0, false),
        };
    let accent = theme.lane_accent(selected_row.map_or(0, |r| r.pad_index));

    out.push(Draw2dCommand::RoundedRect {
        rect: ep.visual_rect,
        radii: [6.0; 4],
        fill: DrumStepSequencerTheme::draw2d(theme.card_bg),
        stroke: DrumStepSequencerTheme::draw2d(theme.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    if !active_euclid {
        out.push(Draw2dCommand::text(
            Rect::new(
                ep.visual_rect.origin.x + 12.0,
                ep.visual_rect.origin.y + ep.visual_rect.size.y * 0.44,
                ep.visual_rect.size.x - 24.0,
                18.0,
            ),
            COPY_EUCLIDEAN_INACTIVE,
            11.0,
            DrumStepSequencerTheme::draw2d(theme.text_secondary),
        ));
    } else {
        let pattern = compute_euclidean_pattern(e_steps, e_pulses, e_rot);
        let draw_steps = pattern.len().min(32);
        match state.euclidean_mode {
            EuclideanVisualMode::Circular => {
                out.push(Draw2dCommand::Circle {
                    center: ep.wheel_center,
                    radius: ep.wheel_radius,
                    fill: DrumStepSequencerTheme::draw2d_alpha(theme.canvas_bg, 0),
                    stroke: DrumStepSequencerTheme::draw2d(theme.border_strong),
                    stroke_width: 1.2,
                    opacity: 0.85,
                });
                let mut active_vertices = Vec::with_capacity(usize::from(e_pulses));
                for (idx, &is_hit) in pattern.iter().take(draw_steps).enumerate() {
                    let pt =
                        euclidean_polar_point(ep.wheel_center, ep.wheel_radius, idx, draw_steps);
                    if is_hit {
                        active_vertices.push(pt);
                    }
                }
                if active_vertices.len() >= 2 {
                    for idx in 0..active_vertices.len() {
                        let start = active_vertices[idx];
                        let end = active_vertices[(idx + 1) % active_vertices.len()];
                        out.push(Draw2dCommand::Line {
                            start,
                            end,
                            color: DrumStepSequencerTheme::draw2d(accent),
                            width: 1.5,
                            opacity: 0.88,
                        });
                    }
                }
                for (idx, &is_hit) in pattern.iter().take(draw_steps).enumerate() {
                    let pt =
                        euclidean_polar_point(ep.wheel_center, ep.wheel_radius, idx, draw_steps);
                    let is_playhead =
                        state.playhead_step.map(|p| usize::from(p) % draw_steps) == Some(idx);
                    let radius = if is_playhead {
                        5.2
                    } else if is_hit {
                        4.2
                    } else {
                        2.5
                    };
                    let fill = if is_playhead {
                        theme.playhead
                    } else if is_hit {
                        accent
                    } else {
                        theme.border_subtle
                    };
                    out.push(Draw2dCommand::Circle {
                        center: pt,
                        radius,
                        fill: DrumStepSequencerTheme::draw2d(fill),
                        stroke: DrumStepSequencerTheme::draw2d(theme.canvas_bg),
                        stroke_width: 0.8,
                        opacity: 1.0,
                    });
                    hits.push(HitRegion {
                        rect: Rect::new(pt.x - 6.0, pt.y - 6.0, 12.0, 12.0),
                        target: DrumStepSequencerHitTarget::EuclideanNode(idx as u8),
                    });
                }
            }
            EuclideanVisualMode::Linear => {
                let inner_x = ep.visual_rect.origin.x + 10.0;
                let inner_w = (ep.visual_rect.size.x - 20.0).max(40.0);
                let cell_w = inner_w / (draw_steps.max(1) as f32);
                let bar_y = ep.visual_rect.origin.y + ep.visual_rect.size.y * 0.36;
                let bar_h = (ep.visual_rect.size.y * 0.36).clamp(18.0, 40.0);
                for (idx, &is_hit) in pattern.iter().take(draw_steps).enumerate() {
                    let cell_rect = Rect::new(
                        inner_x + (idx as f32) * cell_w + 1.0,
                        bar_y,
                        (cell_w - 2.0).max(3.0),
                        bar_h,
                    );
                    let is_playhead =
                        state.playhead_step.map(|p| usize::from(p) % draw_steps) == Some(idx);
                    let fill = if is_playhead {
                        theme.playhead
                    } else if is_hit {
                        accent
                    } else {
                        theme.canvas_bg
                    };
                    out.push(Draw2dCommand::RoundedRect {
                        rect: cell_rect,
                        radii: [2.0; 4],
                        fill: DrumStepSequencerTheme::draw2d(fill),
                        stroke: DrumStepSequencerTheme::draw2d(theme.border_subtle),
                        stroke_width: 0.6,
                        opacity: 1.0,
                    });
                    hits.push(HitRegion {
                        rect: cell_rect,
                        target: DrumStepSequencerHitTarget::EuclideanNode(idx as u8),
                    });
                }
                out.push(Draw2dCommand::text(
                    Rect::new(inner_x, bar_y + bar_h + 8.0, inner_w, 16.0),
                    format_euclidean_summary(e_steps, e_pulses, e_rot),
                    10.5,
                    DrumStepSequencerTheme::draw2d(theme.text_secondary),
                ));
            }
        }
    }

    let stepper_specs = [
        (
            EuclideanParamKind::Steps,
            COPY_EUCLIDEAN_STEPS_LABEL,
            e_steps,
        ),
        (
            EuclideanParamKind::Pulses,
            COPY_EUCLIDEAN_PULSES_LABEL,
            e_pulses,
        ),
        (
            EuclideanParamKind::Rotation,
            COPY_EUCLIDEAN_ROTATION_LABEL,
            e_rot,
        ),
    ];
    for (idx, (kind, label, value)) in stepper_specs.into_iter().enumerate() {
        let st = &ep.steppers[idx];
        out.push(Draw2dCommand::text(
            Rect::new(
                st.row_rect.origin.x + 2.0,
                st.row_rect.origin.y + 4.0,
                76.0,
                16.0,
            ),
            label,
            10.5,
            DrumStepSequencerTheme::draw2d(theme.text_secondary),
        ));
        out.push(Draw2dCommand::RoundedRect {
            rect: st.minus_rect,
            radii: [4.0; 4],
            fill: DrumStepSequencerTheme::draw2d(theme.card_bg),
            stroke: DrumStepSequencerTheme::draw2d(theme.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        out.push(Draw2dCommand::text(
            Rect::new(
                st.minus_rect.origin.x + 6.0,
                st.minus_rect.origin.y + 3.0,
                14.0,
                16.0,
            ),
            "－",
            11.0,
            DrumStepSequencerTheme::draw2d(theme.text_primary),
        ));
        hits.push(HitRegion {
            rect: st.minus_rect,
            target: DrumStepSequencerHitTarget::EuclideanStepper {
                param: kind,
                delta: -1,
            },
        });

        out.push(Draw2dCommand::text(
            Rect::new(
                st.value_rect.origin.x + 6.0,
                st.value_rect.origin.y + 4.0,
                st.value_rect.size.x,
                16.0,
            ),
            format!("{value}"),
            11.0,
            DrumStepSequencerTheme::draw2d(theme.lcd_digits),
        ));

        out.push(Draw2dCommand::RoundedRect {
            rect: st.plus_rect,
            radii: [4.0; 4],
            fill: DrumStepSequencerTheme::draw2d(theme.card_bg),
            stroke: DrumStepSequencerTheme::draw2d(theme.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        out.push(Draw2dCommand::text(
            Rect::new(
                st.plus_rect.origin.x + 6.0,
                st.plus_rect.origin.y + 3.0,
                14.0,
                16.0,
            ),
            "＋",
            11.0,
            DrumStepSequencerTheme::draw2d(theme.text_primary),
        ));
        hits.push(HitRegion {
            rect: st.plus_rect,
            target: DrumStepSequencerHitTarget::EuclideanStepper {
                param: kind,
                delta: 1,
            },
        });
    }
}

fn render_sub_lane(
    state: &DrumStepSequencerViewState,
    rows: &[StepLaneRowViewModel],
    theme: &DrumStepSequencerTheme,
    geom: &DrumStepSequencerGeometry,
    out: &mut Draw2dCommandList,
    hits: &mut Vec<HitRegion>,
) {
    let sl = &geom.sub_lane;
    out.push(Draw2dCommand::RoundedRect {
        rect: sl.rect,
        radii: [6.0; 4],
        fill: DrumStepSequencerTheme::draw2d(theme.panel_bg),
        stroke: DrumStepSequencerTheme::draw2d(theme.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for (idx, mode) in StepSubLaneMode::ALL.into_iter().enumerate() {
        let rect = sl.mode_tab_rects[idx];
        let active = state.active_sub_lane == mode;
        out.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [4.0; 4],
            fill: DrumStepSequencerTheme::draw2d(if active {
                theme.accent_primary
            } else {
                theme.card_bg
            }),
            stroke: DrumStepSequencerTheme::draw2d(if active {
                theme.accent_hover
            } else {
                theme.border_subtle
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        out.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 8.0,
                rect.origin.y + 4.0,
                rect.size.x - 10.0,
                16.0,
            ),
            mode.label(),
            10.5,
            DrumStepSequencerTheme::draw2d(if active {
                theme.text_on_accent
            } else {
                theme.text_primary
            }),
        ));
        hits.push(HitRegion {
            rect,
            target: DrumStepSequencerHitTarget::SubLaneModeTab(mode),
        });
    }

    out.push(Draw2dCommand::RoundedRect {
        rect: sl.plot_rect,
        radii: [4.0; 4],
        fill: DrumStepSequencerTheme::draw2d(theme.card_bg),
        stroke: DrumStepSequencerTheme::draw2d(theme.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let selected_row = rows
        .iter()
        .find(|row| row.pad_index == state.selected_pad_row)
        .or_else(|| rows.first());

    let Some(row) = selected_row else {
        return;
    };

    let mode_color = match state.active_sub_lane {
        StepSubLaneMode::Velocity => theme.lane_accent(row.pad_index),
        StepSubLaneMode::Probability => theme.status_info,
        StepSubLaneMode::Ratchet => theme.status_warning,
        StepSubLaneMode::MicroTiming => theme.status_success,
    };

    if state.active_sub_lane == StepSubLaneMode::MicroTiming {
        let mid_y = sl.plot_rect.origin.y + sl.plot_rect.size.y * 0.5;
        out.push(Draw2dCommand::Line {
            start: Vec2::new(sl.plot_rect.origin.x + 2.0, mid_y),
            end: Vec2::new(sl.plot_rect.origin.x + sl.plot_rect.size.x - 2.0, mid_y),
            color: DrumStepSequencerTheme::draw2d(theme.border_strong),
            width: 1.0,
            opacity: 0.75,
        });
    }

    let step_offset = state.page_step_offset();
    for local_step in 0..usize::from(STEPS_PER_PAGE) {
        let abs_step = usize::from(step_offset) + local_step;
        let slot_x = sl.plot_rect.origin.x + (local_step as f32) * sl.bar_slot_width;
        let slot_rect = Rect::new(
            slot_x + 2.0,
            sl.plot_rect.origin.y + 2.0,
            (sl.bar_slot_width - 4.0).max(6.0),
            (sl.plot_rect.size.y - 4.0).max(8.0),
        );
        hits.push(HitRegion {
            rect: slot_rect,
            target: DrumStepSequencerHitTarget::SubLaneBar {
                pad_index: row.pad_index,
                step_index: abs_step as u8,
            },
        });

        let cell = row.step_at(abs_step).copied().unwrap_or_default();
        let norm = cell.normalized_sub_lane_value(state.active_sub_lane);
        let fill_color = if cell.active {
            mode_color
        } else {
            theme.border_subtle
        };

        let bar_rect = if state.active_sub_lane == StepSubLaneMode::MicroTiming {
            let mid_y = slot_rect.origin.y + slot_rect.size.y * 0.5;
            let half_h = slot_rect.size.y * 0.48;
            let offset_h = (norm.abs() * half_h).max(2.0);
            if norm >= 0.0 {
                Rect::new(
                    slot_rect.origin.x + 2.0,
                    mid_y - offset_h,
                    (slot_rect.size.x - 4.0).max(4.0),
                    offset_h,
                )
            } else {
                Rect::new(
                    slot_rect.origin.x + 2.0,
                    mid_y,
                    (slot_rect.size.x - 4.0).max(4.0),
                    offset_h,
                )
            }
        } else {
            let bar_h = (norm.clamp(0.0, 1.0) * slot_rect.size.y).max(2.0);
            Rect::new(
                slot_rect.origin.x + 2.0,
                slot_rect.origin.y + slot_rect.size.y - bar_h,
                (slot_rect.size.x - 4.0).max(4.0),
                bar_h,
            )
        };

        out.push(Draw2dCommand::RoundedRect {
            rect: bar_rect,
            radii: [2.0; 4],
            fill: DrumStepSequencerTheme::draw2d(fill_color),
            stroke: DrumStepSequencerTheme::draw2d(fill_color),
            stroke_width: 0.6,
            opacity: if cell.active { 0.95 } else { 0.35 },
        });
    }
}
