use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::studio_theme::palette::Rgba8;
use crate::views::surround_matrix_ui::copy::{
    COPY_CHANNEL_MUTE_SHORT, COPY_CHANNEL_SOLO_SHORT, COPY_LAYOUT_ATMOS_714, COPY_LAYOUT_STEREO_20,
    COPY_LAYOUT_SURROUND_51, COPY_MATRIX_EAR_RING_TAG, COPY_MATRIX_HEIGHT_RING_TAG,
    COPY_MATRIX_LISTENER_TAG, COPY_MATRIX_METERS_LABEL, COPY_MATRIX_SECTION_TITLE,
    COPY_MATRIX_STANDARD_BADGE, COPY_MATRIX_TOPOLOGY_LABEL, format_active_channels_badge,
    format_angle_pair, format_meter_peak_short,
};
use crate::views::surround_matrix_ui::state::{
    BedLayoutMode, ChannelMeterState, SPEAKER_CHANNEL_COUNT, SpeakerGroup, SpeakerSlotId,
    SurroundMatrixAction, SurroundMatrixState,
};
use crate::views::surround_matrix_ui::theme_bridge::SurroundMatrixColors;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeakerMatrixLayoutMetrics {
    pub width: f32,
    pub height: f32,
    pub layout_pills: [Rect; 3],
    pub topology_rect: Rect,
    pub meters_rect: Rect,
    pub speaker_node_rects: [Rect; SPEAKER_CHANNEL_COUNT],
    pub mute_rects: [Rect; SPEAKER_CHANNEL_COUNT],
    pub solo_rects: [Rect; SPEAKER_CHANNEL_COUNT],
}

impl SpeakerMatrixLayoutMetrics {
    #[must_use]
    pub fn new(width: f32, height: f32) -> Self {
        let w = width.max(480.0);
        let h = height.max(320.0);

        let pill_w = ((w * 0.145).clamp(76.0, 96.0)).floor();
        let pill_h = 24.0;
        let pill_y = 10.0;
        let pill_start_x = 160.0;
        let layout_pills = [
            Rect::new(pill_start_x, pill_y, pill_w, pill_h),
            Rect::new(pill_start_x + pill_w + 6.0, pill_y, pill_w, pill_h),
            Rect::new(
                pill_start_x + 2.0 * (pill_w + 6.0),
                pill_y,
                pill_w + 8.0,
                pill_h,
            ),
        ];

        let content_top = 46.0;
        let content_h = (h - content_top - 12.0).max(240.0);
        let topo_w = ((w - 30.0) * 0.44).clamp(210.0, 310.0);
        let topology_rect = Rect::new(12.0, content_top, topo_w, content_h);
        let meters_x = topology_rect.origin.x + topology_rect.size.x + 10.0;
        let meters_w = (w - meters_x - 12.0).max(240.0);
        let meters_rect = Rect::new(meters_x, content_top, meters_w, content_h);

        let center_x = topology_rect.origin.x + topology_rect.size.x * 0.5;
        let center_y = topology_rect.origin.y + 30.0 + (topology_rect.size.y - 64.0) * 0.5;
        let outer_r = ((topology_rect.size.x.min(topology_rect.size.y - 68.0)) * 0.40).max(66.0);
        let inner_r = outer_r * 0.56;

        let mut speaker_node_rects = [Rect::ZERO; SPEAKER_CHANNEL_COUNT];
        for (idx, slot) in SpeakerSlotId::ALL.iter().enumerate() {
            let az_rad = (slot.azimuth_deg() as f32).to_radians();
            let radius = match slot.group() {
                SpeakerGroup::Height => inner_r,
                SpeakerGroup::Lfe => outer_r * 0.78,
                SpeakerGroup::Front | SpeakerGroup::Surround => outer_r,
            };
            let nx = center_x - az_rad.sin() * radius;
            let ny = center_y - az_rad.cos() * radius;
            let node_w = 34.0;
            let node_h = 22.0;
            speaker_node_rects[idx] =
                Rect::new(nx - node_w * 0.5, ny - node_h * 0.5, node_w, node_h);
        }

        let meter_area_x = meters_rect.origin.x + 34.0;
        let meter_area_w = (meters_rect.size.x - 44.0).max(192.0);
        let col_w = meter_area_w / SPEAKER_CHANNEL_COUNT as f32;
        let mute_y = meters_rect.origin.y + meters_rect.size.y - 42.0;
        let solo_y = meters_rect.origin.y + meters_rect.size.y - 22.0;
        let mut mute_rects = [Rect::ZERO; SPEAKER_CHANNEL_COUNT];
        let mut solo_rects = [Rect::ZERO; SPEAKER_CHANNEL_COUNT];
        for idx in 0..SPEAKER_CHANNEL_COUNT {
            let cx = meter_area_x + idx as f32 * col_w;
            let btn_w = (col_w - 4.0).clamp(14.0, 22.0);
            let bx = cx + (col_w - btn_w) * 0.5;
            mute_rects[idx] = Rect::new(bx, mute_y, btn_w, 16.0);
            solo_rects[idx] = Rect::new(bx, solo_y, btn_w, 16.0);
        }

        Self {
            width: w,
            height: h,
            layout_pills,
            topology_rect,
            meters_rect,
            speaker_node_rects,
            mute_rects,
            solo_rects,
        }
    }
}

fn contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}

fn group_color(group: SpeakerGroup, colors: &SurroundMatrixColors) -> Rgba8 {
    match group {
        SpeakerGroup::Front => colors.speaker_front,
        SpeakerGroup::Surround => colors.speaker_surround,
        SpeakerGroup::Height => colors.speaker_height,
        SpeakerGroup::Lfe => colors.speaker_lfe,
    }
}

fn layout_label(layout: BedLayoutMode) -> &'static str {
    match layout {
        BedLayoutMode::Stereo20 => COPY_LAYOUT_STEREO_20,
        BedLayoutMode::Surround51 => COPY_LAYOUT_SURROUND_51,
        BedLayoutMode::Atmos714 => COPY_LAYOUT_ATMOS_714,
    }
}

#[must_use]
pub fn build_speaker_matrix_draw_commands(
    state: &SurroundMatrixState,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let metrics = SpeakerMatrixLayoutMetrics::new(width, height);
    let colors = SurroundMatrixColors::for_theme(state.theme_id);
    let mut cmds = Vec::with_capacity(280);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, metrics.width, metrics.height),
        radii: [8.0; 4],
        fill: SurroundMatrixColors::draw2d(colors.card_bg),
        stroke: SurroundMatrixColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(14.0, 13.0, 142.0, 18.0),
        COPY_MATRIX_SECTION_TITLE,
        13.0,
        SurroundMatrixColors::draw2d(colors.text_primary),
    ));

    for (idx, layout) in BedLayoutMode::ALL.iter().enumerate() {
        let rect = metrics.layout_pills[idx];
        let active = state.bed_layout == *layout;
        let fill = if active {
            colors.accent_primary
        } else {
            colors.overlay_bg
        };
        let stroke = if active {
            colors.accent_selection_border
        } else {
            colors.control_border
        };
        let fg = if active {
            colors.text_on_accent
        } else {
            colors.text_primary
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill: SurroundMatrixColors::draw2d(fill),
            stroke: SurroundMatrixColors::draw2d(stroke),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 8.0,
                rect.origin.y + 5.0,
                rect.size.x - 14.0,
                14.0,
            ),
            layout_label(*layout),
            10.5,
            SurroundMatrixColors::draw2d(fg),
        ));
    }

    let badge_w = 96.0;
    let active_badge_rect = Rect::new(metrics.width - badge_w - 12.0, 10.0, badge_w, 24.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: active_badge_rect,
        radii: [5.0; 4],
        fill: SurroundMatrixColors::draw2d(colors.lcd_bg),
        stroke: SurroundMatrixColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            active_badge_rect.origin.x + 8.0,
            active_badge_rect.origin.y + 5.0,
            active_badge_rect.size.x - 12.0,
            14.0,
        ),
        format_active_channels_badge(
            state.active_audible_count(),
            state.bed_layout.channel_count(),
        ),
        10.0,
        SurroundMatrixColors::draw2d(colors.lcd_digits),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.topology_rect,
        radii: [7.0; 4],
        fill: SurroundMatrixColors::draw2d(colors.canvas_bg),
        stroke: SurroundMatrixColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.topology_rect.origin.x + 10.0,
            metrics.topology_rect.origin.y + 8.0,
            140.0,
            14.0,
        ),
        COPY_MATRIX_TOPOLOGY_LABEL,
        10.5,
        SurroundMatrixColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.topology_rect.origin.x + metrics.topology_rect.size.x - 84.0,
            metrics.topology_rect.origin.y + 8.0,
            76.0,
            14.0,
        ),
        COPY_MATRIX_STANDARD_BADGE,
        9.5,
        SurroundMatrixColors::draw2d(colors.meter_scale_text),
    ));

    let cx = metrics.topology_rect.origin.x + metrics.topology_rect.size.x * 0.5;
    let cy = metrics.topology_rect.origin.y + 30.0 + (metrics.topology_rect.size.y - 64.0) * 0.5;
    let outer_r = ((metrics
        .topology_rect
        .size
        .x
        .min(metrics.topology_rect.size.y - 68.0))
        * 0.40)
        .max(66.0);
    let inner_r = outer_r * 0.56;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(cx - outer_r, cy - outer_r, outer_r * 2.0, outer_r * 2.0),
        radii: [outer_r; 4],
        fill: colors.transparent(),
        stroke: SurroundMatrixColors::draw2d(colors.border_strong),
        stroke_width: 1.2,
        opacity: 0.9,
    });
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(cx - inner_r, cy - inner_r, inner_r * 2.0, inner_r * 2.0),
        radii: [inner_r; 4],
        fill: colors.transparent(),
        stroke: SurroundMatrixColors::draw2d(colors.divider),
        stroke_width: 1.0,
        opacity: 0.85,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(cx - outer_r - 8.0, cy),
        end: Vec2::new(cx + outer_r + 8.0, cy),
        color: SurroundMatrixColors::draw2d(colors.border_subtle),
        width: 1.0,
        opacity: 0.8,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(cx, cy - outer_r - 8.0),
        end: Vec2::new(cx, cy + outer_r + 8.0),
        color: SurroundMatrixColors::draw2d(colors.border_subtle),
        width: 1.0,
        opacity: 0.8,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(cx - 18.0, cy - 12.0, 36.0, 24.0),
        radii: [12.0; 4],
        fill: SurroundMatrixColors::draw2d(colors.overlay_bg),
        stroke: SurroundMatrixColors::draw2d(colors.accent_primary),
        stroke_width: 1.2,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(cx - 14.0, cy - 6.0, 30.0, 12.0),
        COPY_MATRIX_LISTENER_TAG,
        9.0,
        SurroundMatrixColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(cx - 24.0, cy + inner_r - 14.0, 56.0, 12.0),
        COPY_MATRIX_HEIGHT_RING_TAG,
        8.5,
        SurroundMatrixColors::draw2d(colors.meter_scale_text),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(cx - 24.0, cy + outer_r + 4.0, 56.0, 12.0),
        COPY_MATRIX_EAR_RING_TAG,
        8.5,
        SurroundMatrixColors::draw2d(colors.meter_scale_text),
    ));

    for (idx, slot) in SpeakerSlotId::ALL.iter().enumerate() {
        let rect = metrics.speaker_node_rects[idx];
        let ch = state.channel(*slot);
        let in_layout = state.bed_layout.is_slot_active(*slot);
        let audible = state.is_channel_audible(*slot);
        let selected = state.selected_speaker == *slot;
        let accent = group_color(slot.group(), &colors);

        if in_layout && audible && ch.energy_norm > 0.05 {
            let halo_pad = 3.0 + ch.energy_norm.clamp(0.0, 1.0) * 6.0;
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(
                    rect.origin.x - halo_pad,
                    rect.origin.y - halo_pad,
                    rect.size.x + halo_pad * 2.0,
                    rect.size.y + halo_pad * 2.0,
                ),
                radii: [12.0; 4],
                fill: SurroundMatrixColors::draw2d(accent),
                stroke: colors.transparent(),
                stroke_width: 0.0,
                opacity: 0.16 + ch.energy_norm.clamp(0.0, 1.0) * 0.22,
            });
        }

        let (fill, stroke, fg, opacity) = if !in_layout {
            (
                colors.panel_bg,
                colors.border_subtle,
                colors.text_disabled,
                0.45,
            )
        } else if ch.muted {
            (
                colors.status_error_soft,
                colors.status_error,
                colors.text_primary,
                0.9,
            )
        } else if selected {
            (accent, colors.focus_ring, colors.text_on_accent, 1.0)
        } else if audible {
            (colors.overlay_bg, accent, colors.text_primary, 1.0)
        } else {
            (
                colors.panel_bg,
                colors.border_subtle,
                colors.text_secondary,
                0.65,
            )
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill: SurroundMatrixColors::draw2d(fill),
            stroke: SurroundMatrixColors::draw2d(stroke),
            stroke_width: if selected { 2.0 } else { 1.2 },
            opacity,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 4.0,
                rect.origin.y + 5.0,
                rect.size.x - 6.0,
                12.0,
            ),
            slot.short_label(),
            9.5,
            SurroundMatrixColors::draw2d(fg),
        ));
    }

    let focus_bar = Rect::new(
        metrics.topology_rect.origin.x + 8.0,
        metrics.topology_rect.origin.y + metrics.topology_rect.size.y - 26.0,
        metrics.topology_rect.size.x - 16.0,
        20.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: focus_bar,
        radii: [4.0; 4],
        fill: SurroundMatrixColors::draw2d(colors.lcd_bg),
        stroke: SurroundMatrixColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let focus_text = format!(
        "焦点 {} · {}",
        state.selected_speaker.short_label(),
        format_angle_pair(
            state.selected_speaker.azimuth_deg(),
            state.selected_speaker.elevation_deg()
        )
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            focus_bar.origin.x + 8.0,
            focus_bar.origin.y + 3.0,
            focus_bar.size.x - 12.0,
            14.0,
        ),
        focus_text,
        9.5,
        SurroundMatrixColors::draw2d(colors.lcd_digits),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.meters_rect,
        radii: [7.0; 4],
        fill: SurroundMatrixColors::draw2d(colors.canvas_bg),
        stroke: SurroundMatrixColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.meters_rect.origin.x + 10.0,
            metrics.meters_rect.origin.y + 8.0,
            180.0,
            14.0,
        ),
        COPY_MATRIX_METERS_LABEL,
        10.5,
        SurroundMatrixColors::draw2d(colors.text_secondary),
    ));

    let meter_top = metrics.meters_rect.origin.y + 34.0;
    let meter_bottom = metrics.meters_rect.origin.y + metrics.meters_rect.size.y - 78.0;
    let meter_h = (meter_bottom - meter_top).max(96.0);
    let meter_area_x = metrics.meters_rect.origin.x + 34.0;
    let meter_area_w = (metrics.meters_rect.size.x - 44.0).max(192.0);
    let col_w = meter_area_w / SPEAKER_CHANNEL_COUNT as f32;

    for db_tick in [0.0_f32, -6.0, -12.0, -24.0, -48.0] {
        let norm = ChannelMeterState::normalized_level(db_tick);
        let y = meter_bottom - norm * meter_h;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(meter_area_x - 2.0, y),
            end: Vec2::new(meter_area_x + meter_area_w, y),
            color: SurroundMatrixColors::draw2d(colors.border_subtle),
            width: 1.0,
            opacity: 0.7,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(metrics.meters_rect.origin.x + 4.0, y - 6.0, 28.0, 12.0),
            format!("{db_tick:.0}"),
            8.5,
            SurroundMatrixColors::draw2d(colors.meter_scale_text),
        ));
    }

    for (idx, slot) in SpeakerSlotId::ALL.iter().enumerate() {
        let ch = state.channel(*slot);
        let in_layout = state.bed_layout.is_slot_active(*slot);
        let audible = state.is_channel_audible(*slot);
        let cx = meter_area_x + idx as f32 * col_w;
        let bar_w = (col_w * 0.54).clamp(10.0, 16.0);
        let bar_x = cx + (col_w - bar_w) * 0.5;

        let clip_color = if ch.clipped && audible {
            colors.meter_clip
        } else {
            colors.meter_segment_off
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bar_x, meter_top - 8.0, bar_w, 5.0),
            radii: [2.0; 4],
            fill: SurroundMatrixColors::draw2d(clip_color),
            stroke: colors.transparent(),
            stroke_width: 0.0,
            opacity: if in_layout { 1.0 } else { 0.35 },
        });

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bar_x, meter_top, bar_w, meter_h),
            radii: [3.0; 4],
            fill: SurroundMatrixColors::draw2d(colors.meter_track),
            stroke: SurroundMatrixColors::draw2d(if state.selected_speaker == *slot {
                colors.focus_ring
            } else {
                colors.border_subtle
            }),
            stroke_width: 1.0,
            opacity: if in_layout { 1.0 } else { 0.4 },
        });

        let level_norm = if audible {
            ChannelMeterState::normalized_level(ch.peak_db)
        } else if in_layout {
            ChannelMeterState::normalized_level(ch.peak_db) * 0.25
        } else {
            0.0
        };

        let green_cap = ChannelMeterState::normalized_level(-12.0);
        let yellow_cap = ChannelMeterState::normalized_level(-3.0);

        let green_fill = level_norm.min(green_cap);
        if green_fill > 0.01 {
            let fh = green_fill * meter_h;
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(bar_x + 1.5, meter_bottom - fh, bar_w - 3.0, fh),
                radii: [2.0; 4],
                fill: SurroundMatrixColors::draw2d(if audible {
                    colors.meter_green
                } else {
                    colors.text_disabled
                }),
                stroke: colors.transparent(),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }

        if level_norm > green_cap {
            let yellow_fill = level_norm.min(yellow_cap) - green_cap;
            let fy_bottom = meter_bottom - green_cap * meter_h;
            let fy_h = yellow_fill * meter_h;
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(bar_x + 1.5, fy_bottom - fy_h, bar_w - 3.0, fy_h),
                radii: [1.5; 4],
                fill: SurroundMatrixColors::draw2d(colors.meter_yellow),
                stroke: colors.transparent(),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }

        if level_norm > yellow_cap {
            let red_fill = level_norm - yellow_cap;
            let fr_bottom = meter_bottom - yellow_cap * meter_h;
            let fr_h = red_fill * meter_h;
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(bar_x + 1.5, fr_bottom - fr_h, bar_w - 3.0, fr_h),
                radii: [1.5; 4],
                fill: SurroundMatrixColors::draw2d(colors.meter_red),
                stroke: colors.transparent(),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }

        if audible {
            let hold_norm = ChannelMeterState::normalized_level(ch.peak_hold_db);
            let hold_y = (meter_bottom - hold_norm * meter_h).clamp(meter_top + 1.0, meter_bottom);
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(bar_x + 1.0, hold_y),
                end: Vec2::new(bar_x + bar_w - 1.0, hold_y),
                color: SurroundMatrixColors::draw2d(colors.meter_peak_hold),
                width: 2.0,
                opacity: 1.0,
            });
        }

        cmds.push(Draw2dCommand::text(
            Rect::new(cx + 1.0, meter_bottom + 4.0, col_w - 2.0, 12.0),
            slot.short_label(),
            9.0,
            SurroundMatrixColors::draw2d(if in_layout {
                colors.text_primary
            } else {
                colors.text_disabled
            }),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(cx + 1.0, meter_bottom + 17.0, col_w - 2.0, 11.0),
            if in_layout {
                format_meter_peak_short(ch.peak_db)
            } else {
                "--".to_string()
            },
            8.0,
            SurroundMatrixColors::draw2d(colors.meter_scale_text),
        ));

        let mute_rect = metrics.mute_rects[idx];
        let (m_bg, m_fg) = if ch.muted {
            (colors.status_error, colors.text_on_accent)
        } else {
            (colors.overlay_bg, colors.text_secondary)
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: mute_rect,
            radii: [3.0; 4],
            fill: SurroundMatrixColors::draw2d(m_bg),
            stroke: SurroundMatrixColors::draw2d(colors.control_border),
            stroke_width: 0.8,
            opacity: if in_layout { 1.0 } else { 0.4 },
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                mute_rect.origin.x + 3.0,
                mute_rect.origin.y + 2.0,
                14.0,
                12.0,
            ),
            COPY_CHANNEL_MUTE_SHORT,
            8.5,
            SurroundMatrixColors::draw2d(m_fg),
        ));

        let solo_rect = metrics.solo_rects[idx];
        let (s_bg, s_fg) = if ch.solo {
            (colors.status_warning, colors.text_on_accent)
        } else {
            (colors.overlay_bg, colors.text_secondary)
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: solo_rect,
            radii: [3.0; 4],
            fill: SurroundMatrixColors::draw2d(s_bg),
            stroke: SurroundMatrixColors::draw2d(colors.control_border),
            stroke_width: 0.8,
            opacity: if in_layout { 1.0 } else { 0.4 },
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                solo_rect.origin.x + 3.0,
                solo_rect.origin.y + 2.0,
                14.0,
                12.0,
            ),
            COPY_CHANNEL_SOLO_SHORT,
            8.5,
            SurroundMatrixColors::draw2d(s_fg),
        ));
    }

    cmds
}

#[must_use]
pub fn hit_test_speaker_matrix(
    width: f32,
    height: f32,
    local_x: f32,
    local_y: f32,
) -> Option<SurroundMatrixAction> {
    let metrics = SpeakerMatrixLayoutMetrics::new(width, height);
    for (idx, layout) in BedLayoutMode::ALL.iter().enumerate() {
        if contains(metrics.layout_pills[idx], local_x, local_y) {
            return Some(SurroundMatrixAction::SelectBedLayout(*layout));
        }
    }
    for (idx, slot) in SpeakerSlotId::ALL.iter().enumerate() {
        if contains(metrics.speaker_node_rects[idx], local_x, local_y) {
            return Some(SurroundMatrixAction::SelectSpeaker(*slot));
        }
        if contains(metrics.mute_rects[idx], local_x, local_y) {
            return Some(SurroundMatrixAction::ToggleChannelMute(*slot));
        }
        if contains(metrics.solo_rects[idx], local_x, local_y) {
            return Some(SurroundMatrixAction::ToggleChannelSolo(*slot));
        }
    }
    None
}
