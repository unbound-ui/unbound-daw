use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role, TextStyle};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::control_room_ui::copy::{
    COPY_ACC_K_METER, COPY_METER_CHANNEL_L, COPY_METER_CHANNEL_R, COPY_METER_CLIP_ALERT,
    COPY_METER_CLIP_SAFE, COPY_METER_CORRELATION, COPY_SECTION_K_METER, format_correlation_readout,
    format_k_meter_readout,
};
use crate::views::control_room_ui::theme_bridge::ControlRoomColors;
use crate::views::control_room_ui::view_model::{
    ControlRoomAction, ControlRoomViewState, KScaleMode,
};

pub const MAX_K_METER_PRIMITIVES: usize = 420;
const METER_SEGMENTS: usize = 24;

const fn meter_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const KEY_CR_K_METER_PANEL: u64 = meter_key("daw_cr_k_meter_panel");
pub const KEY_CR_K_METER_CANVAS: u64 = meter_key("daw_cr_k_meter_canvas");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KMeterHitTarget {
    Scale(KScaleMode),
    ClipReset,
}

impl KMeterHitTarget {
    pub const fn to_action(self) -> ControlRoomAction {
        match self {
            Self::Scale(scale) => ControlRoomAction::SelectKScale(scale),
            Self::ClipReset => ControlRoomAction::ClearClipIndicators,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KMeterMetrics {
    pub width: f32,
    pub height: f32,
    pub scale_rects: [Rect; 3],
    pub clip_rect: Rect,
    pub left_bar_rect: Rect,
    pub right_bar_rect: Rect,
    pub ruler_x: f32,
    pub readout_rect: Rect,
    pub corr_rect: Rect,
}

impl KMeterMetrics {
    pub fn new(width: f32, height: f32) -> Self {
        let w = width.max(210.0);
        let h = height.max(240.0);
        let pad = 10.0;
        let inner_w = (w - pad * 2.0).max(190.0);

        let gap = 5.0;
        let scale_w = (inner_w - gap * 2.0) / 3.0;
        let mut scale_rects = [Rect::ZERO; 3];
        for (idx, rect) in scale_rects.iter_mut().enumerate() {
            *rect = Rect::new(pad + idx as f32 * (scale_w + gap), 10.0, scale_w, 24.0);
        }

        let clip_rect = Rect::new(pad, 40.0, inner_w, 20.0);

        let bottom_block_h = 78.0;
        let meter_top = 68.0;
        let meter_h = (h - meter_top - bottom_block_h - 14.0).max(84.0);
        let ruler_w = 42.0;
        let bar_w = ((inner_w - ruler_w - 14.0) * 0.5).clamp(24.0, 56.0);
        let total_bars_w = bar_w * 2.0 + ruler_w + 14.0;
        let start_x = pad + ((inner_w - total_bars_w) * 0.5).max(0.0);

        let left_bar_rect = Rect::new(start_x, meter_top, bar_w, meter_h);
        let ruler_x = start_x + bar_w + 7.0;
        let right_bar_rect = Rect::new(ruler_x + ruler_w + 7.0, meter_top, bar_w, meter_h);

        let readout_y = meter_top + meter_h + 18.0;
        let readout_rect = Rect::new(pad, readout_y, inner_w, 22.0);
        let corr_rect = Rect::new(pad, readout_y + 28.0, inner_w, 26.0);

        Self {
            width: w,
            height: h,
            scale_rects,
            clip_rect,
            left_bar_rect,
            right_bar_rect,
            ruler_x,
            readout_rect,
            corr_rect,
        }
    }

    pub fn k_db_to_norm(k_db: f32, scale: KScaleMode) -> f32 {
        let min_k = scale.min_k_db();
        let max_k = scale.max_k_db();
        ((k_db - min_k) / (max_k - min_k)).clamp(0.0, 1.0)
    }

    pub fn y_for_k_db(&self, k_db: f32, scale: KScaleMode) -> f32 {
        let norm = Self::k_db_to_norm(k_db, scale);
        self.left_bar_rect.origin.y + self.left_bar_rect.size.y * (1.0 - norm)
    }
}

fn rect_has_point(rect: Rect, point: Vec2) -> bool {
    point.x >= rect.origin.x
        && point.x <= rect.origin.x + rect.size.x
        && point.y >= rect.origin.y
        && point.y <= rect.origin.y + rect.size.y
}

pub fn hit_test_k_meter(point: Vec2, width: f32, height: f32) -> Option<KMeterHitTarget> {
    let metrics = KMeterMetrics::new(width, height);
    for (idx, scale) in KScaleMode::ALL.iter().enumerate() {
        if rect_has_point(metrics.scale_rects[idx], point) {
            return Some(KMeterHitTarget::Scale(*scale));
        }
    }
    if rect_has_point(metrics.clip_rect, point) {
        return Some(KMeterHitTarget::ClipReset);
    }
    None
}

fn render_channel_bar(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    rms_k_db: f32,
    peak_k_db: f32,
    hold_k_db: f32,
    scale: KScaleMode,
    colors: &ControlRoomColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: ControlRoomColors::draw2d(colors.meter_track),
        stroke: ControlRoomColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let rms_norm = KMeterMetrics::k_db_to_norm(rms_k_db, scale);
    let peak_norm = KMeterMetrics::k_db_to_norm(peak_k_db, scale);
    let hold_norm = KMeterMetrics::k_db_to_norm(hold_k_db, scale);

    let inner_pad = 3.0;
    let seg_gap = 2.0;
    let inner_h = (rect.size.y - inner_pad * 2.0).max(24.0);
    let seg_h =
        ((inner_h - seg_gap * (METER_SEGMENTS - 1) as f32) / METER_SEGMENTS as f32).max(2.0);
    let seg_w = (rect.size.x - inner_pad * 2.0).max(8.0);
    let min_k = scale.min_k_db();
    let max_k = scale.max_k_db();

    for seg in 0..METER_SEGMENTS {
        let seg_bottom_norm = seg as f32 / METER_SEGMENTS as f32;
        let seg_mid_k = min_k + (seg_bottom_norm + 0.5 / METER_SEGMENTS as f32) * (max_k - min_k);
        let y = rect.origin.y + rect.size.y
            - inner_pad
            - (seg as f32 + 1.0) * seg_h
            - seg as f32 * seg_gap;

        let zone_color = if seg_mid_k >= 4.0 {
            colors.meter_red
        } else if seg_mid_k >= 0.0 {
            colors.meter_amber
        } else {
            colors.meter_green
        };

        let (fill, opacity) = if seg_bottom_norm <= rms_norm {
            (zone_color, 1.0)
        } else if seg_bottom_norm <= peak_norm {
            (zone_color, 0.45)
        } else {
            (colors.meter_off, 0.35)
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(rect.origin.x + inner_pad, y, seg_w, seg_h),
            radii: [1.5; 4],
            fill: ControlRoomColors::draw2d(fill),
            stroke: ControlRoomColors::draw2d(fill),
            stroke_width: 0.0,
            opacity,
        });
    }

    if hold_norm > 0.01 {
        let hold_y = rect.origin.y + rect.size.y - inner_pad - hold_norm * inner_h;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(rect.origin.x + 2.0, hold_y),
            end: Vec2::new(rect.origin.x + rect.size.x - 2.0, hold_y),
            color: ControlRoomColors::draw2d(colors.meter_peak_hold),
            width: 2.0,
            opacity: 1.0,
        });
    }
}

pub fn build_k_meter_draw_commands(
    state: &ControlRoomViewState,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let metrics = KMeterMetrics::new(width, height);
    let colors = ControlRoomColors::for_theme(state.theme_id);
    let mut cmds = Vec::with_capacity(112);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, metrics.width, metrics.height),
        radii: [10.0; 4],
        fill: ControlRoomColors::draw2d(colors.canvas_bg),
        stroke: ControlRoomColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for (idx, scale) in KScaleMode::ALL.iter().enumerate() {
        let rect = metrics.scale_rects[idx];
        let active = state.k_scale == *scale;
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [5.0; 4],
            fill: ControlRoomColors::draw2d(if active {
                colors.selection_fill
            } else {
                colors.card_bg
            }),
            stroke: ControlRoomColors::draw2d(if active {
                colors.accent_primary
            } else {
                colors.border_subtle
            }),
            stroke_width: if active { 1.5 } else { 0.9 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 6.0,
                rect.origin.y + 5.0,
                (rect.size.x - 10.0).max(24.0),
                14.0,
            ),
            scale.short_label(),
            10.5,
            ControlRoomColors::draw2d(colors.text_primary),
        ));
    }

    let any_clip = state.meter.any_clip();
    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.clip_rect,
        radii: [5.0; 4],
        fill: ControlRoomColors::draw2d(if any_clip {
            colors.status_error_soft
        } else {
            colors.panel_bg
        }),
        stroke: ControlRoomColors::draw2d(if any_clip {
            colors.status_error
        } else {
            colors.border_subtle
        }),
        stroke_width: if any_clip { 1.4 } else { 0.9 },
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(
            metrics.clip_rect.origin.x + 10.0,
            metrics.clip_rect.origin.y + metrics.clip_rect.size.y * 0.5,
        ),
        radius: 3.5,
        fill: ControlRoomColors::draw2d(if any_clip {
            colors.meter_red
        } else {
            colors.status_success
        }),
        stroke: ControlRoomColors::draw2d(colors.border_subtle),
        stroke_width: 0.5,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.clip_rect.origin.x + 20.0,
            metrics.clip_rect.origin.y + 3.0,
            (metrics.clip_rect.size.x - 24.0).max(80.0),
            14.0,
        ),
        if any_clip {
            COPY_METER_CLIP_ALERT
        } else {
            COPY_METER_CLIP_SAFE
        },
        10.0,
        ControlRoomColors::draw2d(if any_clip {
            colors.status_error
        } else {
            colors.text_secondary
        }),
    ));

    let rms_k_l = state.meter.rms_k_left(state.k_scale);
    let rms_k_r = state.meter.rms_k_right(state.k_scale);
    render_channel_bar(
        &mut cmds,
        metrics.left_bar_rect,
        rms_k_l,
        state.meter.peak_k_left(state.k_scale),
        state.meter.hold_k_left(state.k_scale),
        state.k_scale,
        &colors,
    );
    render_channel_bar(
        &mut cmds,
        metrics.right_bar_rect,
        rms_k_r,
        state.meter.peak_k_right(state.k_scale),
        state.meter.hold_k_right(state.k_scale),
        state.k_scale,
        &colors,
    );

    let tick_values: [f32; 7] = [
        state.k_scale.max_k_db(),
        4.0,
        0.0,
        -6.0,
        -12.0,
        -24.0,
        -42.0,
    ];
    for tick_k in tick_values {
        let y = metrics.y_for_k_db(tick_k, state.k_scale);
        let is_zero = tick_k.abs() < 0.05;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(metrics.left_bar_rect.origin.x, y),
            end: Vec2::new(
                metrics.right_bar_rect.origin.x + metrics.right_bar_rect.size.x,
                y,
            ),
            color: ControlRoomColors::draw2d(if is_zero {
                colors.meter_amber
            } else {
                colors.border_subtle
            }),
            width: if is_zero { 1.4 } else { 0.7 },
            opacity: if is_zero { 0.9 } else { 0.45 },
        });
        let label = if tick_k > 0.05 {
            format!("+{tick_k:.0}")
        } else {
            format!("{tick_k:.0}")
        };
        cmds.push(Draw2dCommand::text(
            Rect::new(metrics.ruler_x + 4.0, y - 6.0, 34.0, 12.0),
            label,
            9.0,
            ControlRoomColors::draw2d(if is_zero {
                colors.meter_amber
            } else {
                colors.meter_scale_text
            }),
        ));
    }

    let ch_y = metrics.left_bar_rect.origin.y + metrics.left_bar_rect.size.y + 3.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.left_bar_rect.origin.x,
            ch_y,
            metrics.left_bar_rect.size.x,
            12.0,
        ),
        COPY_METER_CHANNEL_L,
        9.0,
        ControlRoomColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.right_bar_rect.origin.x,
            ch_y,
            metrics.right_bar_rect.size.x,
            12.0,
        ),
        COPY_METER_CHANNEL_R,
        9.0,
        ControlRoomColors::draw2d(colors.text_secondary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.readout_rect,
        radii: [5.0; 4],
        fill: ControlRoomColors::draw2d(colors.lcd_bg),
        stroke: ControlRoomColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let max_peak = state.meter.peak_left_dbfs.max(state.meter.peak_right_dbfs);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.readout_rect.origin.x + 6.0,
            metrics.readout_rect.origin.y + 4.0,
            (metrics.readout_rect.size.x - 12.0).max(80.0),
            14.0,
        ),
        format_k_meter_readout(rms_k_l, rms_k_r, max_peak),
        9.0,
        ControlRoomColors::draw2d(colors.lcd_digits),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.corr_rect,
        radii: [5.0; 4],
        fill: ControlRoomColors::draw2d(colors.panel_bg),
        stroke: ControlRoomColors::draw2d(colors.border_subtle),
        stroke_width: 0.9,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.corr_rect.origin.x + 6.0,
            metrics.corr_rect.origin.y + 2.0,
            (metrics.corr_rect.size.x - 12.0).max(80.0),
            12.0,
        ),
        format!(
            "{} · {}",
            COPY_METER_CORRELATION,
            format_correlation_readout(state.meter.correlation)
        ),
        8.5,
        ControlRoomColors::draw2d(colors.text_secondary),
    ));

    let track_x = metrics.corr_rect.origin.x + 8.0;
    let track_y = metrics.corr_rect.origin.y + 16.0;
    let track_w = (metrics.corr_rect.size.x - 16.0).max(60.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(track_x, track_y, track_w, 6.0),
        radii: [3.0; 4],
        fill: ControlRoomColors::draw2d(colors.meter_track),
        stroke: ControlRoomColors::draw2d(colors.border_subtle),
        stroke_width: 0.6,
        opacity: 1.0,
    });
    let center_x = track_x + track_w * 0.5;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(center_x, track_y - 1.0),
        end: Vec2::new(center_x, track_y + 7.0),
        color: ControlRoomColors::draw2d(colors.border_strong),
        width: 1.0,
        opacity: 0.85,
    });
    let corr_norm = ((state.meter.correlation + 1.0) * 0.5).clamp(0.0, 1.0);
    let cursor_x = track_x + corr_norm * track_w;
    let corr_color = if state.meter.correlation < 0.0 {
        colors.meter_red
    } else if state.meter.correlation < 0.25 {
        colors.meter_amber
    } else {
        colors.meter_green
    };
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(cursor_x, track_y + 3.0),
        radius: 3.5,
        fill: ControlRoomColors::draw2d(corr_color),
        stroke: ControlRoomColors::draw2d(colors.lcd_bg),
        stroke_width: 0.7,
        opacity: 1.0,
    });

    cmds
}

pub fn build_k_meter_panel(
    state: &ControlRoomViewState,
    width: f32,
    height: f32,
    view: &mut ViewBuilder<'_>,
) {
    let colors = ControlRoomColors::for_theme(state.theme_id);
    let panel_w = width.max(210.0);
    let panel_h = height.max(240.0);
    let canvas_h = (panel_h - 28.0).max(210.0);

    let panel_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(panel_w))
        .height(Dim::px(panel_h))
        .fill_rgba(colors.card_bg.to_rgba_array())
        .gap(6.0);

    view.container(KEY_CR_K_METER_PANEL, panel_desc, |panel| {
        panel.text(
            meter_key("daw_cr_k_meter_heading"),
            format!("{} · {}", COPY_SECTION_K_METER, state.k_scale.label_zh()),
            TextStyle::sized(13.5),
        );
        let cmds = build_k_meter_draw_commands(state, panel_w, canvas_h);
        panel.canvas_draw_list(
            KEY_CR_K_METER_CANVAS,
            Some(Vec2::new(panel_w, canvas_h)),
            cmds,
        );
        panel.declare_semantic(KEY_CR_K_METER_CANVAS, Role::Group, COPY_ACC_K_METER);
    });
}
