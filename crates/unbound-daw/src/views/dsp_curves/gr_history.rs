use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle, ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::{ThemeKind, Token};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::dsp_curves::copy::{
    COPY_COMP_LABEL_ATTACK, COPY_COMP_LABEL_RELEASE, COPY_GR_ACC_CANVAS, COPY_GR_CLEAR_HISTORY,
    COPY_GR_ENVELOPE_BALANCED, COPY_GR_ENVELOPE_FAST, COPY_GR_ENVELOPE_SMOOTH,
    COPY_GR_INSTANT_LABEL, COPY_GR_LEGEND_INPUT, COPY_GR_LEGEND_OUTPUT, COPY_GR_LEGEND_REDUCTION,
    COPY_GR_PEAK_HOLD_LABEL, COPY_GR_RESET_PEAK, COPY_GR_SECTION_TITLE,
};
use crate::views::dsp_curves::dsp_curve_key;
use crate::views::tracks::is_dark_theme;

pub const DEFAULT_GR_HISTORY_CAPACITY: usize = 256;
pub const MIN_GR_HISTORY_CAPACITY: usize = 16;
pub const MAX_GR_HISTORY_CAPACITY: usize = 2_048;
pub const GR_DISPLAY_FLOOR_DB: f32 = -60.0;
pub const GR_MAX_REDUCTION_DB: f32 = 24.0;
pub const KEY_GR_HISTORY_ROOT: u64 = dsp_curve_key("daw_dsp_gr_history_root");
pub const KEY_GR_HISTORY_CANVAS: u64 = dsp_curve_key("daw_dsp_gr_history_canvas");
pub const KEY_GR_RESET_PEAK_BTN: u64 = dsp_curve_key("daw_dsp_gr_reset_peak_btn");
pub const KEY_GR_CLEAR_HISTORY_BTN: u64 = dsp_curve_key("daw_dsp_gr_clear_history_btn");

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GrHistorySample {
    pub input_db: f32,
    pub output_db: f32,
    pub reduction_db: f32,
}

impl GrHistorySample {
    pub fn sanitized(input_db: f32, output_db: f32, reduction_db: f32) -> Self {
        let in_db = if input_db.is_finite() {
            input_db.clamp(GR_DISPLAY_FLOOR_DB, 0.0)
        } else {
            GR_DISPLAY_FLOOR_DB
        };
        let out_db = if output_db.is_finite() {
            output_db.clamp(GR_DISPLAY_FLOOR_DB, 0.0)
        } else {
            GR_DISPLAY_FLOOR_DB
        };
        let gr_db = if reduction_db.is_finite() {
            reduction_db.clamp(0.0, GR_MAX_REDUCTION_DB)
        } else {
            0.0
        };
        Self {
            input_db: in_db,
            output_db: out_db,
            reduction_db: gr_db,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GrHistoryBuffer {
    samples: Vec<GrHistorySample>,
    capacity: usize,
    write_idx: usize,
    len: usize,
    peak_gr_db: f32,
    instant_gr_db: f32,
}

impl Default for GrHistoryBuffer {
    fn default() -> Self {
        Self::new(DEFAULT_GR_HISTORY_CAPACITY)
    }
}

impl GrHistoryBuffer {
    pub fn new(capacity: usize) -> Self {
        let cap = capacity.clamp(MIN_GR_HISTORY_CAPACITY, MAX_GR_HISTORY_CAPACITY);
        Self {
            samples: vec![
                GrHistorySample::sanitized(GR_DISPLAY_FLOOR_DB, GR_DISPLAY_FLOOR_DB, 0.0);
                cap
            ],
            capacity: cap,
            write_idx: 0,
            len: 0,
            peak_gr_db: 0.0,
            instant_gr_db: 0.0,
        }
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn instant_gr_db(&self) -> f32 {
        self.instant_gr_db
    }

    pub fn peak_gr_db(&self) -> f32 {
        self.peak_gr_db
    }

    pub fn push(&mut self, sample: GrHistorySample) {
        let clean =
            GrHistorySample::sanitized(sample.input_db, sample.output_db, sample.reduction_db);
        self.samples[self.write_idx] = clean;
        self.write_idx = (self.write_idx + 1) % self.capacity;
        if self.len < self.capacity {
            self.len += 1;
        }
        self.instant_gr_db = clean.reduction_db;
        if clean.reduction_db > self.peak_gr_db {
            self.peak_gr_db = clean.reduction_db;
        }
    }

    pub fn push_slice(&mut self, samples: &[GrHistorySample]) {
        for &s in samples {
            self.push(s);
        }
    }

    pub fn reset_peak(&mut self) {
        self.peak_gr_db = self.instant_gr_db;
    }

    pub fn clear(&mut self) {
        self.write_idx = 0;
        self.len = 0;
        self.peak_gr_db = 0.0;
        self.instant_gr_db = 0.0;
    }

    pub fn ordered_samples(&self) -> Vec<GrHistorySample> {
        let mut out = Vec::with_capacity(self.len);
        if self.len == 0 {
            return out;
        }
        let start = if self.len == self.capacity {
            self.write_idx
        } else {
            0
        };
        for i in 0..self.len {
            let idx = (start + i) % self.capacity;
            out.push(self.samples[idx]);
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GrHistoryViewProps<'a> {
    pub samples: &'a [GrHistorySample],
    pub instant_gr_db: f32,
    pub peak_gr_db: f32,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub theme: ThemeKind,
    pub canvas_size: Vec2,
    pub scale_factor: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GrHistoryAction {
    ResetPeakHold,
    ClearHistory,
}

pub fn envelope_response_profile_label(attack_ms: f64, release_ms: f64) -> &'static str {
    let atk = if attack_ms.is_finite() {
        attack_ms.clamp(0.5, 200.0)
    } else {
        10.0
    };
    let rel = if release_ms.is_finite() {
        release_ms.clamp(10.0, 1_000.0)
    } else {
        120.0
    };
    if atk <= 5.0 && rel <= 80.0 {
        COPY_GR_ENVELOPE_FAST
    } else if atk >= 30.0 || rel >= 300.0 {
        COPY_GR_ENVELOPE_SMOOTH
    } else {
        COPY_GR_ENVELOPE_BALANCED
    }
}

pub fn build_gr_history_canvas_commands(props: &GrHistoryViewProps<'_>) -> Vec<Draw2dCommand> {
    let w = if props.canvas_size.x.is_finite() {
        props.canvas_size.x.max(180.0)
    } else {
        360.0
    };
    let h = if props.canvas_size.y.is_finite() {
        props.canvas_size.y.max(96.0)
    } else {
        140.0
    };
    let dark = is_dark_theme(props.theme);
    let bg = if dark {
        Draw2dColor::Rgba([16, 20, 29, 255])
    } else {
        Draw2dColor::Rgba([246, 248, 252, 255])
    };
    let border = if dark {
        Draw2dColor::Rgba([46, 56, 74, 255])
    } else {
        Draw2dColor::Rgba([206, 214, 226, 255])
    };
    let grid = if dark {
        Draw2dColor::Rgba([38, 46, 62, 255])
    } else {
        Draw2dColor::Rgba([220, 226, 236, 255])
    };
    let text_color = if dark {
        Draw2dColor::Rgba([176, 188, 208, 255])
    } else {
        Draw2dColor::Rgba([76, 88, 108, 255])
    };
    let input_color = if dark {
        Draw2dColor::Rgba([162, 174, 194, 210])
    } else {
        Draw2dColor::Rgba([116, 128, 146, 215])
    };
    let output_color = if dark {
        Draw2dColor::Rgba([56, 189, 248, 235])
    } else {
        Draw2dColor::Rgba([2, 132, 199, 235])
    };
    let gr_fill = if dark {
        Draw2dColor::Rgba([249, 115, 22, 112])
    } else {
        Draw2dColor::Rgba([234, 88, 12, 92])
    };
    let gr_stroke = if dark {
        Draw2dColor::Rgba([251, 146, 60, 245])
    } else {
        Draw2dColor::Rgba([220, 68, 18, 245])
    };

    let pad_l = 36.0_f32;
    let pad_r = 10.0_f32;
    let pad_t = 12.0_f32;
    let pad_b = 14.0_f32;
    let plot_w = (w - pad_l - pad_r).max(40.0);
    let plot_h = (h - pad_t - pad_b).max(40.0);

    let mut cmds = Vec::with_capacity(props.samples.len() + 32);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [6.0; 4],
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for tick_db in [0.0_f32, 6.0, 12.0, 18.0, 24.0] {
        let frac = (tick_db / GR_MAX_REDUCTION_DB).clamp(0.0, 1.0);
        let y = pad_t + frac * plot_h;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(pad_l, y),
            end: Vec2::new(pad_l + plot_w, y),
            color: grid,
            width: if tick_db == 0.0 { 1.2 } else { 1.0 },
            opacity: if tick_db == 0.0 { 0.9 } else { 0.65 },
        });
        let label = if tick_db == 0.0 {
            "0 dB".to_string()
        } else {
            format!("-{tick_db:.0}")
        };
        cmds.push(
            Draw2dCommand::text(
                Rect::new(4.0, (y - 6.0).max(2.0), 30.0, 12.0),
                label,
                9.5,
                text_color,
            )
            .with_opacity(0.85),
        );
    }

    let n = props.samples.len();
    if n >= 2 {
        let step_x = plot_w / (n - 1) as f32;
        let bar_w = step_x.max(1.5);
        let mut input_pts = Vec::with_capacity(n);
        let mut output_pts = Vec::with_capacity(n);
        let mut gr_pts = Vec::with_capacity(n);

        for (i, raw) in props.samples.iter().enumerate() {
            let s = GrHistorySample::sanitized(raw.input_db, raw.output_db, raw.reduction_db);
            let x = pad_l + i as f32 * step_x;

            let in_norm =
                ((s.input_db - GR_DISPLAY_FLOOR_DB) / (-GR_DISPLAY_FLOOR_DB)).clamp(0.0, 1.0);
            let out_norm =
                ((s.output_db - GR_DISPLAY_FLOOR_DB) / (-GR_DISPLAY_FLOOR_DB)).clamp(0.0, 1.0);
            let gr_norm = (s.reduction_db / GR_MAX_REDUCTION_DB).clamp(0.0, 1.0);

            let in_y = pad_t + (1.0 - in_norm) * plot_h;
            let out_y = pad_t + (1.0 - out_norm) * plot_h;
            let gr_h = gr_norm * plot_h;
            let gr_y = pad_t + gr_h;

            input_pts.push(Vec2::new(x, in_y));
            output_pts.push(Vec2::new(x, out_y));
            gr_pts.push(Vec2::new(x, gr_y));

            if gr_h > 0.5 {
                cmds.push(Draw2dCommand::Rect {
                    rect: Rect::new((x - bar_w * 0.5).max(pad_l), pad_t, bar_w, gr_h),
                    fill: gr_fill,
                    stroke: Draw2dColor::Token(Token::NONE),
                    stroke_width: 0.0,
                    opacity: 0.88,
                });
            }
        }

        cmds.push(Draw2dCommand::Polyline {
            points: input_pts,
            color: input_color,
            width: 1.4,
            closed: false,
            opacity: 0.85,
        });
        cmds.push(Draw2dCommand::Polyline {
            points: output_pts,
            color: output_color,
            width: 1.8,
            closed: false,
            opacity: 0.92,
        });
        cmds.push(Draw2dCommand::Polyline {
            points: gr_pts,
            color: gr_stroke,
            width: 2.0,
            closed: false,
            opacity: 0.98,
        });
    }

    let peak_clamped = if props.peak_gr_db.is_finite() {
        props.peak_gr_db.clamp(0.0, GR_MAX_REDUCTION_DB)
    } else {
        0.0
    };
    if peak_clamped > 0.1 {
        let peak_y = pad_t + (peak_clamped / GR_MAX_REDUCTION_DB) * plot_h;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(pad_l, peak_y),
            end: Vec2::new(pad_l + plot_w, peak_y),
            color: gr_stroke,
            width: 1.1,
            opacity: 0.72,
        });
    }

    cmds
}

pub fn build_gr_history_panel(props: &GrHistoryViewProps<'_>, view: &mut ViewBuilder<'_>) {
    let instant_gr = if props.instant_gr_db.is_finite() {
        props.instant_gr_db.clamp(0.0, GR_MAX_REDUCTION_DB)
    } else {
        0.0
    };
    let peak_gr = if props.peak_gr_db.is_finite() {
        props.peak_gr_db.clamp(0.0, GR_MAX_REDUCTION_DB)
    } else {
        0.0
    };
    let atk = if props.attack_ms.is_finite() {
        props.attack_ms.clamp(0.5, 200.0)
    } else {
        10.0
    };
    let rel = if props.release_ms.is_finite() {
        props.release_ms.clamp(10.0, 1_000.0)
    } else {
        120.0
    };

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
        .gap(6.0);
    view.container(KEY_GR_HISTORY_ROOT, root_desc, |panel| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        panel.container(ui_key!("daw_dsp_gr_header"), header_desc, |row| {
            row.text(
                ui_key!("daw_dsp_gr_title"),
                COPY_GR_SECTION_TITLE,
                TextStyle::sized(13.0),
            );
            row.badge(
                ui_key!("daw_dsp_gr_instant_badge"),
                BadgeDesc::label(format!("{COPY_GR_INSTANT_LABEL} -{instant_gr:.1} dB")),
            );
            row.badge(
                ui_key!("daw_dsp_gr_peak_badge"),
                BadgeDesc::label(format!("{COPY_GR_PEAK_HOLD_LABEL} -{peak_gr:.1} dB")),
            );
            row.badge(
                ui_key!("daw_dsp_gr_env_badge"),
                BadgeDesc::label(format!(
                    "{COPY_COMP_LABEL_ATTACK} {atk:.1} ms / {COPY_COMP_LABEL_RELEASE} {rel:.0} ms · {}",
                    envelope_response_profile_label(atk, rel)
                )),
            );
            let reset_btn = ButtonDesc::new(Rect::ZERO, COPY_GR_RESET_PEAK)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_GR_RESET_PEAK);
            row.button_action(
                KEY_GR_RESET_PEAK_BTN,
                reset_btn,
                GrHistoryAction::ResetPeakHold,
            );
            let clear_btn = ButtonDesc::new(Rect::ZERO, COPY_GR_CLEAR_HISTORY)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_GR_CLEAR_HISTORY);
            row.button_action(
                KEY_GR_CLEAR_HISTORY_BTN,
                clear_btn,
                GrHistoryAction::ClearHistory,
            );
        });

        let cmds = build_gr_history_canvas_commands(props);
        let canvas_w = props.canvas_size.x.max(180.0);
        let canvas_h = props.canvas_size.y.max(96.0);
        panel.canvas_draw_list(
            KEY_GR_HISTORY_CANVAS,
            Some(Vec2::new(canvas_w, canvas_h)),
            cmds,
        );
        panel.declare_semantic(KEY_GR_HISTORY_CANVAS, Role::Canvas, COPY_GR_ACC_CANVAS);

        let legend_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(12.0);
        panel.container(ui_key!("daw_dsp_gr_legend"), legend_desc, |row| {
            row.text(
                ui_key!("daw_dsp_gr_legend_in"),
                COPY_GR_LEGEND_INPUT,
                TextStyle::sized(11.0),
            );
            row.text(
                ui_key!("daw_dsp_gr_legend_out"),
                COPY_GR_LEGEND_OUTPUT,
                TextStyle::sized(11.0),
            );
            row.text(
                ui_key!("daw_dsp_gr_legend_red"),
                COPY_GR_LEGEND_REDUCTION,
                TextStyle::sized(11.0),
            );
        });
    });
}
