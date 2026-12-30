use std::f32::consts::PI;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role, TextStyle};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::headphone_cue_ui::copy::{
    COPY_ACC_HEAD_STAGE, COPY_CROSSFEED_BYPASSED, COPY_CROSSFEED_ENABLED,
    COPY_METRIC_BINAURAL_DELAY, COPY_METRIC_CORRELATION, COPY_METRIC_CUTOFF,
    COPY_METRIC_FEED_DEPTH, COPY_METRIC_HEAD_SHADOW, COPY_SECTION_CROSSFEED, COPY_STAGE_LEFT_EAR,
    COPY_STAGE_RIGHT_EAR, COPY_STAGE_VIRTUAL_SPEAKER, format_binaural_delay_readout,
    format_correlation_readout, format_cutoff_hz_readout, format_feed_depth_readout,
    format_head_shadow_readout,
};
use crate::views::headphone_cue_ui::theme_bridge::HeadphoneCueColors;
use crate::views::headphone_cue_ui::view_model::{CrossfeedPreset, HeadphoneCueState};

pub const MAX_HEAD_STAGE_PRIMITIVES: usize = 180;

const fn stage_key(name: &str) -> u64 {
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

pub const KEY_HEADPHONE_STAGE_PANEL: u64 = stage_key("daw_headphone_stage_panel");
pub const KEY_HEADPHONE_STAGE_CANVAS: u64 = stage_key("daw_headphone_stage_canvas");

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeadStageMetrics {
    pub width: f32,
    pub height: f32,
    pub stage_rect: Rect,
    pub info_rect: Rect,
}

impl HeadStageMetrics {
    #[must_use]
    pub fn new(width: f32, height: f32) -> Self {
        let w = width.max(320.0);
        let h = height.max(150.0);
        let pad = 10.0;
        let gap = 10.0;
        let inner_w = (w - pad * 2.0 - gap).max(260.0);
        let stage_w = (inner_w * 0.46).max(130.0);
        let info_w = (inner_w - stage_w).max(140.0);
        let inner_h = (h - pad * 2.0).max(120.0);
        Self {
            width: w,
            height: h,
            stage_rect: Rect::new(pad, pad, stage_w, inner_h),
            info_rect: Rect::new(pad + stage_w + gap, pad, info_w, inner_h),
        }
    }

    #[must_use]
    pub fn preset_rect(&self, preset_index: usize) -> Option<Rect> {
        if preset_index >= CrossfeedPreset::ALL.len() {
            return None;
        }
        let gap = 4.0;
        let btn_w = ((self.info_rect.size.x - gap * 3.0) / 4.0).max(32.0);
        let x = self.info_rect.origin.x + preset_index as f32 * (btn_w + gap);
        let y = self.info_rect.origin.y + 22.0;
        Some(Rect::new(x, y, btn_w, 20.0))
    }
}

#[must_use]
pub fn hit_test_crossfeed_preset(metrics: HeadStageMetrics, pos: Vec2) -> Option<CrossfeedPreset> {
    for (idx, preset) in CrossfeedPreset::ALL.into_iter().enumerate() {
        if let Some(rect) = metrics.preset_rect(idx) {
            let inside_x = pos.x >= rect.origin.x && pos.x <= rect.origin.x + rect.size.x;
            let inside_y = pos.y >= rect.origin.y && pos.y <= rect.origin.y + rect.size.y;
            if inside_x && inside_y {
                return Some(preset);
            }
        }
    }
    None
}

#[must_use]
pub fn build_head_stage_draw_commands(
    state: &HeadphoneCueState,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let metrics = HeadStageMetrics::new(width, height);
    let colors = HeadphoneCueColors::for_theme(state.theme_id);
    let cf = state.crossfeed;
    let mut cmds = Vec::with_capacity(96);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, metrics.width, metrics.height),
        radii: [10.0; 4],
        fill: HeadphoneCueColors::draw2d(colors.canvas_bg),
        stroke: HeadphoneCueColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.stage_rect,
        radii: [8.0; 4],
        fill: HeadphoneCueColors::draw2d(colors.lcd_bg),
        stroke: HeadphoneCueColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.stage_rect.origin.x + 8.0,
            metrics.stage_rect.origin.y + 6.0,
            metrics.stage_rect.size.x - 16.0,
            14.0,
        ),
        COPY_STAGE_VIRTUAL_SPEAKER,
        9.5,
        HeadphoneCueColors::draw2d(colors.lcd_label),
    ));

    let center = Vec2::new(
        metrics.stage_rect.origin.x + metrics.stage_rect.size.x * 0.5,
        metrics.stage_rect.origin.y + metrics.stage_rect.size.y * 0.62,
    );
    let stage_r = (metrics.stage_rect.size.x.min(metrics.stage_rect.size.y) * 0.42).max(34.0);
    let head_r = (stage_r * 0.36).clamp(14.0, 26.0);

    let mut arc_points = Vec::with_capacity(17);
    for step in 0..=16 {
        let frac = step as f32 / 16.0;
        let angle = -PI * 0.78 + frac * (PI * 0.56);
        arc_points.push(Vec2::new(
            center.x + stage_r * angle.cos(),
            center.y + stage_r * angle.sin(),
        ));
    }
    cmds.push(Draw2dCommand::Polyline {
        points: arc_points,
        color: HeadphoneCueColors::draw2d(colors.border_strong),
        width: 1.25,
        closed: false,
        opacity: 0.75,
    });

    let left_spk_angle = -PI * 0.5 - PI / 6.0;
    let right_spk_angle = -PI * 0.5 + PI / 6.0;
    let left_spk = Vec2::new(
        center.x + stage_r * left_spk_angle.cos(),
        center.y + stage_r * left_spk_angle.sin(),
    );
    let right_spk = Vec2::new(
        center.x + stage_r * right_spk_angle.cos(),
        center.y + stage_r * right_spk_angle.sin(),
    );
    let left_ear = Vec2::new(center.x - head_r - 4.0, center.y);
    let right_ear = Vec2::new(center.x + head_r + 4.0, center.y);

    let direct_opacity = (0.55 + cf.left_energy.max(cf.right_energy) * 0.4).clamp(0.4, 0.95);
    cmds.push(Draw2dCommand::Line {
        start: left_spk,
        end: left_ear,
        color: HeadphoneCueColors::draw2d(colors.curve_direct),
        width: 2.0,
        opacity: direct_opacity,
    });
    cmds.push(Draw2dCommand::Line {
        start: right_spk,
        end: right_ear,
        color: HeadphoneCueColors::draw2d(colors.curve_direct),
        width: 2.0,
        opacity: direct_opacity,
    });

    if cf.enabled && cf.feed_amount > 0.01 {
        let cf_opacity = (0.35 + cf.feed_amount * 0.6).clamp(0.3, 0.95);
        cmds.push(Draw2dCommand::Line {
            start: left_spk,
            end: right_ear,
            color: HeadphoneCueColors::draw2d(colors.curve_crossfeed),
            width: 1.6,
            opacity: cf_opacity,
        });
        cmds.push(Draw2dCommand::Line {
            start: right_spk,
            end: left_ear,
            color: HeadphoneCueColors::draw2d(colors.curve_crossfeed),
            width: 1.6,
            opacity: cf_opacity,
        });
    }

    for spk in [left_spk, right_spk] {
        cmds.push(Draw2dCommand::Circle {
            center: spk,
            radius: 5.0,
            fill: HeadphoneCueColors::draw2d(if cf.enabled {
                colors.accent_primary
            } else {
                colors.border_strong
            }),
            stroke: HeadphoneCueColors::draw2d(colors.lcd_bg),
            stroke_width: 1.0,
            opacity: 1.0,
        });
    }

    cmds.push(Draw2dCommand::Circle {
        center,
        radius: head_r,
        fill: HeadphoneCueColors::draw2d(colors.card_bg),
        stroke: HeadphoneCueColors::draw2d(colors.control_border),
        stroke_width: 1.5,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(center.x, center.y - head_r),
        radius: 3.0,
        fill: HeadphoneCueColors::draw2d(colors.accent_primary),
        stroke: HeadphoneCueColors::draw2d(colors.lcd_bg),
        stroke_width: 0.75,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(left_ear.x - 4.0, left_ear.y - 9.0, 7.0, 18.0),
        radii: [3.0; 4],
        fill: HeadphoneCueColors::draw2d(colors.accent_primary),
        stroke: HeadphoneCueColors::draw2d(colors.lcd_bg),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(right_ear.x - 3.0, right_ear.y - 9.0, 7.0, 18.0),
        radii: [3.0; 4],
        fill: HeadphoneCueColors::draw2d(colors.accent_primary),
        stroke: HeadphoneCueColors::draw2d(colors.lcd_bg),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(left_ear.x - 28.0, left_ear.y - 6.0, 22.0, 13.0),
        COPY_STAGE_LEFT_EAR,
        9.0,
        HeadphoneCueColors::draw2d(colors.lcd_digits),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(right_ear.x + 7.0, right_ear.y - 6.0, 24.0, 13.0),
        COPY_STAGE_RIGHT_EAR,
        9.0,
        HeadphoneCueColors::draw2d(colors.lcd_digits),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.info_rect.origin.x,
            metrics.info_rect.origin.y + 2.0,
            metrics.info_rect.size.x,
            16.0,
        ),
        if cf.enabled {
            COPY_CROSSFEED_ENABLED
        } else {
            COPY_CROSSFEED_BYPASSED
        },
        11.0,
        HeadphoneCueColors::draw2d(if cf.enabled {
            colors.status_success
        } else {
            colors.text_secondary
        }),
    ));

    for (idx, preset) in CrossfeedPreset::ALL.into_iter().enumerate() {
        if let Some(rect) = metrics.preset_rect(idx) {
            let active = cf.preset == preset && (cf.enabled || preset == CrossfeedPreset::Off);
            cmds.push(Draw2dCommand::RoundedRect {
                rect,
                radii: [4.0; 4],
                fill: HeadphoneCueColors::draw2d(if active {
                    colors.accent_primary
                } else {
                    colors.card_bg
                }),
                stroke: HeadphoneCueColors::draw2d(if active {
                    colors.focus_ring
                } else {
                    colors.border_subtle
                }),
                stroke_width: 1.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    rect.origin.x + 4.0,
                    rect.origin.y + 3.5,
                    rect.size.x - 8.0,
                    13.0,
                ),
                preset.label_zh(),
                9.0,
                HeadphoneCueColors::draw2d(if active {
                    colors.text_on_accent
                } else {
                    colors.text_primary
                }),
            ));
        }
    }

    let cards_top = metrics.info_rect.origin.y + 48.0;
    let card_gap = 6.0;
    let card_w = ((metrics.info_rect.size.x - card_gap) * 0.5).max(60.0);
    let card_h = 34.0;
    let metric_items = [
        (
            COPY_METRIC_FEED_DEPTH,
            format_feed_depth_readout(cf.feed_depth_db, cf.feed_amount),
        ),
        (COPY_METRIC_CUTOFF, format_cutoff_hz_readout(cf.cutoff_hz)),
        (
            COPY_METRIC_BINAURAL_DELAY,
            format_binaural_delay_readout(cf.binaural_delay_us),
        ),
        (
            COPY_METRIC_HEAD_SHADOW,
            format_head_shadow_readout(cf.effective_head_shadow_db()),
        ),
    ];

    for (idx, (label, value)) in metric_items.into_iter().enumerate() {
        let col = idx % 2;
        let row = idx / 2;
        let cx = metrics.info_rect.origin.x + col as f32 * (card_w + card_gap);
        let cy = cards_top + row as f32 * (card_h + card_gap);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(cx, cy, card_w, card_h),
            radii: [5.0; 4],
            fill: HeadphoneCueColors::draw2d(colors.lcd_bg),
            stroke: HeadphoneCueColors::draw2d(colors.lcd_border),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(cx + 6.0, cy + 3.0, card_w - 12.0, 12.0),
            label,
            8.5,
            HeadphoneCueColors::draw2d(colors.lcd_label),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(cx + 6.0, cy + 16.0, card_w - 12.0, 14.0),
            value,
            10.0,
            HeadphoneCueColors::draw2d(colors.lcd_digits),
        ));
    }

    let corr_y = (cards_top + (card_h + card_gap) * 2.0 + 2.0)
        .min(metrics.info_rect.origin.y + metrics.info_rect.size.y - 22.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.info_rect.origin.x,
            corr_y,
            metrics.info_rect.size.x,
            13.0,
        ),
        format!(
            "{COPY_METRIC_CORRELATION} {}",
            format_correlation_readout(cf.correlation)
        ),
        9.0,
        HeadphoneCueColors::draw2d(colors.text_secondary),
    ));
    let bar_y = corr_y + 14.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            metrics.info_rect.origin.x,
            bar_y,
            metrics.info_rect.size.x,
            6.0,
        ),
        radii: [3.0; 4],
        fill: HeadphoneCueColors::draw2d(colors.meter_bg),
        stroke: HeadphoneCueColors::draw2d(colors.border_subtle),
        stroke_width: 0.75,
        opacity: 1.0,
    });
    let corr_t = ((cf.correlation.clamp(-1.0, 1.0) + 1.0) * 0.5).clamp(0.0, 1.0);
    let corr_x = metrics.info_rect.origin.x + metrics.info_rect.size.x * corr_t;
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(corr_x, bar_y + 3.0),
        radius: 4.0,
        fill: HeadphoneCueColors::draw2d(if cf.correlation >= 0.0 {
            colors.status_success
        } else {
            colors.status_warning
        }),
        stroke: HeadphoneCueColors::draw2d(colors.canvas_bg),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds
}

pub fn build_head_stage_panel(
    state: &HeadphoneCueState,
    width: f32,
    height: f32,
    view: &mut ViewBuilder<'_>,
) {
    let colors = HeadphoneCueColors::for_theme(state.theme_id);
    let panel_w = width.max(320.0);
    let panel_h = height.max(170.0);
    let canvas_h = (panel_h - 28.0).max(142.0);

    let panel_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(panel_w))
        .height(Dim::px(panel_h))
        .fill_rgba(colors.card_bg.to_rgba_array())
        .gap(4.0);

    view.container(KEY_HEADPHONE_STAGE_PANEL, panel_desc, |panel| {
        panel.text(
            stage_key("daw_headphone_stage_heading"),
            COPY_SECTION_CROSSFEED,
            TextStyle::sized(13.0),
        );
        let cmds = build_head_stage_draw_commands(state, panel_w, canvas_h);
        panel.canvas_draw_list(
            KEY_HEADPHONE_STAGE_CANVAS,
            Some(Vec2::new(panel_w, canvas_h)),
            cmds,
        );
        panel.declare_semantic(KEY_HEADPHONE_STAGE_CANVAS, Role::Group, COPY_ACC_HEAD_STAGE);
    });
}
