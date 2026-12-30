use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role, TextStyle};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::headphone_cue_ui::copy::{
    COPY_ACC_SPEAKER_CURVE, COPY_LEGEND_CROSSFEED, COPY_LEGEND_DIRECT, COPY_SECTION_MONITOR_SIM,
    COPY_SIM_BYPASSED,
};
use crate::views::headphone_cue_ui::theme_bridge::HeadphoneCueColors;
use crate::views::headphone_cue_ui::view_model::{
    FREQ_MAX_HZ, FREQ_MIN_HZ, GAIN_MAX_DB, GAIN_MIN_DB, HeadphoneCueState, MonitorSimMode,
};

pub const MAX_SPEAKER_CURVE_PRIMITIVES: usize = 180;

const fn curve_key(name: &str) -> u64 {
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

pub const KEY_HEADPHONE_SPEAKER_PANEL: u64 = curve_key("daw_headphone_speaker_panel");
pub const KEY_HEADPHONE_SPEAKER_CANVAS: u64 = curve_key("daw_headphone_speaker_canvas");

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeakerCurveMetrics {
    pub width: f32,
    pub height: f32,
    pub mode_bar_rect: Rect,
    pub plot_rect: Rect,
}

impl SpeakerCurveMetrics {
    #[must_use]
    pub fn new(width: f32, height: f32) -> Self {
        let w = width.max(320.0);
        let h = height.max(170.0);
        let pad = 10.0;
        let mode_bar_rect = Rect::new(pad, pad, (w - pad * 2.0).max(280.0), 22.0);
        let plot_left = pad + 34.0;
        let plot_top = pad + 44.0;
        let plot_w = (w - plot_left - pad - 4.0).max(220.0);
        let plot_h = (h - plot_top - 24.0).max(90.0);
        Self {
            width: w,
            height: h,
            mode_bar_rect,
            plot_rect: Rect::new(plot_left, plot_top, plot_w, plot_h),
        }
    }

    #[must_use]
    pub fn mode_pill_rect(&self, index: usize) -> Option<Rect> {
        if index >= MonitorSimMode::ALL.len() {
            return None;
        }
        let gap = 6.0;
        let w = ((self.mode_bar_rect.size.x - gap * 3.0) / 4.0).max(52.0);
        let x = self.mode_bar_rect.origin.x + index as f32 * (w + gap);
        Some(Rect::new(
            x,
            self.mode_bar_rect.origin.y,
            w,
            self.mode_bar_rect.size.y,
        ))
    }

    #[must_use]
    pub fn freq_to_x(&self, freq_hz: f32) -> f32 {
        let f = if freq_hz.is_finite() {
            freq_hz.clamp(FREQ_MIN_HZ, FREQ_MAX_HZ)
        } else {
            FREQ_MIN_HZ
        };
        let t = (f.ln() - FREQ_MIN_HZ.ln()) / (FREQ_MAX_HZ.ln() - FREQ_MIN_HZ.ln());
        self.plot_rect.origin.x + t.clamp(0.0, 1.0) * self.plot_rect.size.x
    }

    #[must_use]
    pub fn db_to_y(&self, db: f32) -> f32 {
        let clamped = if db.is_finite() {
            db.clamp(GAIN_MIN_DB, GAIN_MAX_DB)
        } else {
            0.0
        };
        let norm = (clamped - GAIN_MIN_DB) / (GAIN_MAX_DB - GAIN_MIN_DB);
        self.plot_rect.origin.y + (1.0 - norm.clamp(0.0, 1.0)) * self.plot_rect.size.y
    }
}

#[must_use]
pub fn hit_test_monitor_mode(metrics: SpeakerCurveMetrics, pos: Vec2) -> Option<MonitorSimMode> {
    for (idx, mode) in MonitorSimMode::ALL.into_iter().enumerate() {
        if let Some(rect) = metrics.mode_pill_rect(idx) {
            let inside_x = pos.x >= rect.origin.x && pos.x <= rect.origin.x + rect.size.x;
            let inside_y = pos.y >= rect.origin.y && pos.y <= rect.origin.y + rect.size.y;
            if inside_x && inside_y {
                return Some(mode);
            }
        }
    }
    None
}

#[must_use]
pub fn build_speaker_curve_draw_commands(
    state: &HeadphoneCueState,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let metrics = SpeakerCurveMetrics::new(width, height);
    let colors = HeadphoneCueColors::for_theme(state.theme_id);
    let curve = state.compute_freq_response();
    let mut cmds = Vec::with_capacity(80);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, metrics.width, metrics.height),
        radii: [10.0; 4],
        fill: HeadphoneCueColors::draw2d(colors.canvas_bg),
        stroke: HeadphoneCueColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for (idx, mode) in MonitorSimMode::ALL.into_iter().enumerate() {
        if let Some(rect) = metrics.mode_pill_rect(idx) {
            let active = state.monitor_sim_enabled && state.monitor_sim_mode == mode;
            cmds.push(Draw2dCommand::RoundedRect {
                rect,
                radii: [5.0; 4],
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
                    rect.origin.x + 6.0,
                    rect.origin.y + 4.5,
                    rect.size.x - 12.0,
                    14.0,
                ),
                mode.label_zh(),
                9.5,
                HeadphoneCueColors::draw2d(if active {
                    colors.text_on_accent
                } else {
                    colors.text_primary
                }),
            ));
        }
    }

    let info_y = metrics.mode_bar_rect.origin.y + metrics.mode_bar_rect.size.y + 4.0;
    let desc_text = if state.monitor_sim_enabled {
        state.monitor_sim_mode.description_zh()
    } else {
        COPY_SIM_BYPASSED
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.mode_bar_rect.origin.x,
            info_y,
            metrics.mode_bar_rect.size.x * 0.56,
            14.0,
        ),
        desc_text,
        9.0,
        HeadphoneCueColors::draw2d(colors.text_secondary),
    ));

    let legend_x = metrics.mode_bar_rect.origin.x + metrics.mode_bar_rect.size.x * 0.58;
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(legend_x + 4.0, info_y + 6.0),
        radius: 3.5,
        fill: HeadphoneCueColors::draw2d(colors.curve_direct),
        stroke: HeadphoneCueColors::draw2d(colors.canvas_bg),
        stroke_width: 0.5,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(legend_x + 11.0, info_y, 90.0, 14.0),
        COPY_LEGEND_DIRECT,
        8.5,
        HeadphoneCueColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(legend_x + 104.0, info_y + 6.0),
        radius: 3.5,
        fill: HeadphoneCueColors::draw2d(colors.curve_crossfeed),
        stroke: HeadphoneCueColors::draw2d(colors.canvas_bg),
        stroke_width: 0.5,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(legend_x + 111.0, info_y, 94.0, 14.0),
        COPY_LEGEND_CROSSFEED,
        8.5,
        HeadphoneCueColors::draw2d(colors.text_secondary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.plot_rect,
        radii: [6.0; 4],
        fill: HeadphoneCueColors::draw2d(colors.lcd_bg),
        stroke: HeadphoneCueColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let gain_ticks: [(f32, &str); 5] = [
        (12.0, "+12"),
        (6.0, "+6"),
        (0.0, "0"),
        (-6.0, "-6"),
        (-12.0, "-12"),
    ];
    for (db, label) in gain_ticks {
        let y = metrics.db_to_y(db);
        let is_zero = db.abs() < 0.01;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(metrics.plot_rect.origin.x, y),
            end: Vec2::new(metrics.plot_rect.origin.x + metrics.plot_rect.size.x, y),
            color: HeadphoneCueColors::draw2d(if is_zero {
                colors.curve_reference
            } else {
                colors.grid_minor
            }),
            width: if is_zero { 1.25 } else { 0.75 },
            opacity: if is_zero { 0.9 } else { 0.55 },
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(metrics.plot_rect.origin.x - 32.0, y - 6.0, 28.0, 12.0),
            label,
            8.5,
            HeadphoneCueColors::draw2d(colors.text_secondary),
        ));
    }

    let freq_ticks: [(f32, &str); 6] = [
        (50.0, "50"),
        (100.0, "100"),
        (500.0, "500"),
        (1000.0, "1k"),
        (5000.0, "5k"),
        (10000.0, "10k"),
    ];
    for (hz, label) in freq_ticks {
        let x = metrics.freq_to_x(hz);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, metrics.plot_rect.origin.y),
            end: Vec2::new(x, metrics.plot_rect.origin.y + metrics.plot_rect.size.y),
            color: HeadphoneCueColors::draw2d(colors.grid_major),
            width: 0.75,
            opacity: 0.5,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                x - 12.0,
                metrics.plot_rect.origin.y + metrics.plot_rect.size.y + 4.0,
                28.0,
                12.0,
            ),
            label,
            8.5,
            HeadphoneCueColors::draw2d(colors.text_secondary),
        ));
    }

    let mut direct_pts = Vec::with_capacity(curve.freqs_hz.len());
    let mut crossfeed_pts = Vec::with_capacity(curve.freqs_hz.len());
    for idx in 0..curve.freqs_hz.len() {
        let x = metrics.freq_to_x(curve.freqs_hz[idx]);
        direct_pts.push(Vec2::new(x, metrics.db_to_y(curve.direct_db[idx])));
        crossfeed_pts.push(Vec2::new(x, metrics.db_to_y(curve.crossfeed_db[idx])));
    }

    cmds.push(Draw2dCommand::Polyline {
        points: crossfeed_pts,
        color: HeadphoneCueColors::draw2d(colors.curve_crossfeed),
        width: 1.75,
        closed: false,
        opacity: if state.crossfeed.enabled { 0.9 } else { 0.35 },
    });
    cmds.push(Draw2dCommand::Polyline {
        points: direct_pts,
        color: HeadphoneCueColors::draw2d(colors.curve_direct),
        width: 2.25,
        closed: false,
        opacity: 1.0,
    });

    for anchor_idx in [10usize, 26, 42, 54] {
        let x = metrics.freq_to_x(curve.freqs_hz[anchor_idx]);
        let y = metrics.db_to_y(curve.direct_db[anchor_idx]);
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(x, y),
            radius: 3.0,
            fill: HeadphoneCueColors::draw2d(colors.curve_direct),
            stroke: HeadphoneCueColors::draw2d(colors.lcd_bg),
            stroke_width: 0.75,
            opacity: 1.0,
        });
    }

    cmds
}

pub fn build_speaker_curve_panel(
    state: &HeadphoneCueState,
    width: f32,
    height: f32,
    view: &mut ViewBuilder<'_>,
) {
    let colors = HeadphoneCueColors::for_theme(state.theme_id);
    let panel_w = width.max(320.0);
    let panel_h = height.max(190.0);
    let canvas_h = (panel_h - 28.0).max(162.0);

    let panel_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(panel_w))
        .height(Dim::px(panel_h))
        .fill_rgba(colors.card_bg.to_rgba_array())
        .gap(4.0);

    view.container(KEY_HEADPHONE_SPEAKER_PANEL, panel_desc, |panel| {
        panel.text(
            curve_key("daw_headphone_speaker_heading"),
            COPY_SECTION_MONITOR_SIM,
            TextStyle::sized(13.0),
        );
        let cmds = build_speaker_curve_draw_commands(state, panel_w, canvas_h);
        panel.canvas_draw_list(
            KEY_HEADPHONE_SPEAKER_CANVAS,
            Some(Vec2::new(panel_w, canvas_h)),
            cmds,
        );
        panel.declare_semantic(
            KEY_HEADPHONE_SPEAKER_CANVAS,
            Role::Group,
            COPY_ACC_SPEAKER_CURVE,
        );
    });
}
