use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, CardDesc, Dim, DividerDesc, RawNodeDesc, Role, TextStyle,
    ui_key,
};
use unbound_daw_core::acoustic::ExportAcousticSummary;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::app::DawAppState;
use crate::bridge::{EngineStatus, ExportState};
use crate::views::layout::DEFAULT_RIGHT_METER_WIDTH_PX;
use crate::views::render_hidpi_snap::{
    BaselineAligner, HiDpiScaleContext, PixelSnapper, TextAnchorKind,
};
use crate::views::{KEY_METERS_CANVAS, KEY_METERS_CARD, KEY_STATUS_BAR};

pub const METER_FLOOR_DBFS: f32 = -60.0;
pub const METER_YELLOW_THRESHOLD_DBFS: f32 = -12.0;
pub const METER_RED_THRESHOLD_DBFS: f32 = -3.0;
pub const METER_HOLD_DURATION_SECS: f32 = 1.2;
pub const METER_FALLOFF_DB_PER_SEC: f32 = 24.0;
pub const METER_SCALE_TICKS_DBFS: [f32; 5] = [-60.0, -24.0, -12.0, -6.0, 0.0];

const METER_CANVAS_WIDTH: f32 = 164.0;
const METER_CANVAS_HEIGHT: f32 = 340.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeterHoldState {
    pub hold_dbfs: f32,
    pub hold_timer_secs: f32,
    pub clipped: bool,
}

impl Default for MeterHoldState {
    fn default() -> Self {
        Self {
            hold_dbfs: f32::NEG_INFINITY,
            hold_timer_secs: 0.0,
            clipped: false,
        }
    }
}

impl MeterHoldState {
    pub fn update(&mut self, peak_linear: f32, dt_secs: f32) {
        let dt = if dt_secs.is_finite() && dt_secs > 0.0 {
            dt_secs
        } else {
            0.0
        };
        let incoming_dbfs = linear_to_dbfs(peak_linear);
        if incoming_dbfs >= 0.0 {
            self.clipped = true;
        }

        if incoming_dbfs > METER_FLOOR_DBFS && incoming_dbfs >= self.hold_dbfs {
            self.hold_dbfs = incoming_dbfs.min(0.0);
            self.hold_timer_secs = METER_HOLD_DURATION_SECS;
            return;
        }

        if self.hold_dbfs <= METER_FLOOR_DBFS || !self.hold_dbfs.is_finite() {
            self.hold_dbfs = f32::NEG_INFINITY;
            self.hold_timer_secs = 0.0;
            return;
        }

        if self.hold_timer_secs > 0.0 {
            let remaining = self.hold_timer_secs - dt;
            if remaining >= 0.0 {
                self.hold_timer_secs = remaining;
                return;
            }
            self.hold_timer_secs = 0.0;
            let fall_dt = -remaining;
            self.hold_dbfs -= METER_FALLOFF_DB_PER_SEC * fall_dt;
        } else {
            self.hold_dbfs -= METER_FALLOFF_DB_PER_SEC * dt;
        }

        if self.hold_dbfs <= METER_FLOOR_DBFS {
            self.hold_dbfs = f32::NEG_INFINITY;
        }
    }

    pub fn reset_clip(&mut self) {
        self.clipped = false;
    }

    pub fn is_active(&self) -> bool {
        self.hold_dbfs.is_finite() && self.hold_dbfs > METER_FLOOR_DBFS
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct StereoMeterHoldState {
    pub left: MeterHoldState,
    pub right: MeterHoldState,
}

impl StereoMeterHoldState {
    pub fn update(&mut self, left_peak: f32, right_peak: f32, dt_secs: f32) {
        self.left.update(left_peak, dt_secs);
        self.right.update(right_peak, dt_secs);
    }

    pub fn reset_clip(&mut self) {
        self.left.reset_clip();
        self.right.reset_clip();
    }

    pub fn is_active(&self) -> bool {
        self.left.is_active() || self.right.is_active()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TrackMeterReading {
    pub track_id: u64,
    pub peak_l: f32,
    pub peak_r: f32,
    pub rms_l: f32,
    pub rms_r: f32,
    pub clipped: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BusMeterReading {
    pub bus_id: u64,
    pub peak_l: f32,
    pub peak_r: f32,
    pub rms_l: f32,
    pub rms_r: f32,
    pub clipped: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct WorkspaceTelemetry {
    pub dsp_load_percent: f32,
    pub xrun_count: u64,
    pub swap_deferred_count: u64,
    pub track_meters: Vec<TrackMeterReading>,
    pub bus_meters: Vec<BusMeterReading>,
}

impl WorkspaceTelemetry {
    pub fn track_meter(&self, track_id: u64) -> TrackMeterReading {
        self.track_meters
            .iter()
            .copied()
            .find(|slot| slot.track_id == track_id)
            .unwrap_or(TrackMeterReading {
                track_id,
                ..TrackMeterReading::default()
            })
    }

    pub fn formatted_cpu_xrun(&self) -> String {
        let load = if self.dsp_load_percent.is_finite() && self.dsp_load_percent >= 0.0 {
            self.dsp_load_percent
        } else {
            0.0
        };
        if self.xrun_count > 0 {
            format!("负载 {:.0}% · 欠载 {}", load, self.xrun_count)
        } else {
            format!("负载 {:.0}%", load)
        }
    }
}

pub fn linear_to_dbfs(linear: f32) -> f32 {
    if !linear.is_finite() || linear <= 1e-6 {
        return f32::NEG_INFINITY;
    }
    (20.0 * linear.log10()).min(6.0)
}

pub fn dbfs_to_meter_norm(dbfs: f32) -> f32 {
    if !dbfs.is_finite() || dbfs <= METER_FLOOR_DBFS {
        return 0.0;
    }
    let clamped = dbfs.clamp(METER_FLOOR_DBFS, 0.0);
    if clamped <= -24.0 {
        let t = (clamped - METER_FLOOR_DBFS) / (-24.0 - METER_FLOOR_DBFS);
        0.35 * t
    } else if clamped <= -12.0 {
        let t = (clamped - (-24.0)) / (-12.0 - (-24.0));
        0.35 + 0.30 * t
    } else if clamped <= -6.0 {
        let t = (clamped - (-12.0)) / (-6.0 - (-12.0));
        0.65 + 0.175 * t
    } else {
        let t = (clamped - (-6.0)) / 6.0;
        0.825 + 0.175 * t
    }
}

pub fn format_dbfs(dbfs: f32) -> String {
    if !dbfs.is_finite() || dbfs <= METER_FLOOR_DBFS {
        "-∞ dB".to_string()
    } else {
        format!("{dbfs:.1} dB")
    }
}

pub fn dbfs_segment_token(dbfs: f32) -> Token {
    if dbfs >= METER_RED_THRESHOLD_DBFS {
        Token::ERROR
    } else if dbfs >= METER_YELLOW_THRESHOLD_DBFS {
        Token::WARNING
    } else {
        Token::SUCCESS
    }
}

pub fn build_meters_panel(state: &DawAppState, view: &mut ViewBuilder<'_>) {
    build_meters_panel_with_hold(state, None, view);
}

pub fn build_meters_panel_with_hold(
    state: &DawAppState,
    hold: Option<&StereoMeterHoldState>,
    view: &mut ViewBuilder<'_>,
) {
    let col_desc = RawNodeDesc::container()
        .width(Dim::px(DEFAULT_RIGHT_METER_WIDTH_PX))
        .height(Dim::percent(100.0))
        .gap(6.0);
    view.container(ui_key!("daw_meters_col"), col_desc, |col| {
        col.card(KEY_METERS_CARD, CardDesc::default(), |card| {
            card.text(
                ui_key!("daw_meters_heading"),
                "主总线电平 L/R",
                TextStyle::sized(13.0),
            );
            card.divider(ui_key!("daw_meters_div"), DividerDesc::rule());

            let commands = build_meter_draw_commands(
                state.snapshot.meters.left_peak,
                state.snapshot.meters.right_peak,
                state.snapshot.meters.left_rms,
                state.snapshot.meters.right_rms,
                hold,
                METER_CANVAS_WIDTH,
                METER_CANVAS_HEIGHT,
            );
            card.canvas_draw_list(
                KEY_METERS_CANVAS,
                Some(Vec2::new(METER_CANVAS_WIDTH, METER_CANVAS_HEIGHT)),
                commands,
            );
            card.declare_semantic(KEY_METERS_CANVAS, Role::Meter, "立体声对数主输出电平表");

            let left_db = linear_to_dbfs(state.snapshot.meters.left_peak);
            let right_db = linear_to_dbfs(state.snapshot.meters.right_peak);
            let peak_text = format!("L {}  R {}", format_dbfs(left_db), format_dbfs(right_db));
            card.badge(ui_key!("daw_meter_peak_badge"), BadgeDesc::label(peak_text));

            let scale_hint = "0 / -6 / -12 / -24 / -60 dB";
            card.text(
                ui_key!("daw_meter_scale_hint"),
                scale_hint,
                TextStyle::sized(10.5),
            );
        });
    });
}

pub fn format_status_bar_export_notice(
    export_state: &ExportState,
    export_summary: Option<&ExportAcousticSummary>,
) -> String {
    match export_state {
        ExportState::Idle => "就绪：可播放、编曲或导出 WAV".to_string(),
        ExportState::Completed { path, bytes } => {
            let file_name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("output.wav");
            let kb = (bytes / 1024).max(1);
            if let Some(summary) = export_summary {
                let loudness = summary.format_compact_loudness();
                if summary.clip_sample_count > 0 || summary.nan_inf_count > 0 {
                    format!("已导出 {file_name}（{kb} KB · {loudness} · 存在削波）")
                } else {
                    format!("已导出 {file_name}（{kb} KB · {loudness}）")
                }
            } else {
                format!("已导出 {file_name}（{kb} KB）")
            }
        }
        ExportState::Failed { message } => format!("导出失败：{message}"),
    }
}

pub fn build_status_bar(state: &DawAppState, view: &mut ViewBuilder<'_>) {
    build_status_bar_with_export_summary(state, None, None, view);
}

pub fn build_status_bar_with_telemetry(
    state: &DawAppState,
    telemetry: Option<&WorkspaceTelemetry>,
    view: &mut ViewBuilder<'_>,
) {
    build_status_bar_with_export_summary(state, telemetry, None, view);
}

pub fn build_status_bar_with_export_summary(
    state: &DawAppState,
    telemetry: Option<&WorkspaceTelemetry>,
    export_summary: Option<&ExportAcousticSummary>,
    view: &mut ViewBuilder<'_>,
) {
    let bar_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .height(Dim::px(28.0))
        .fill(Token::SURFACE.raw())
        .gap(10.0);
    view.container(KEY_STATUS_BAR, bar_desc, |bar| {
        let engine_label = match state.snapshot.status {
            EngineStatus::Ready => "音频引擎：就绪",
            EngineStatus::Offline => "音频引擎：离线占位",
        };
        bar.badge(ui_key!("daw_status_engine"), BadgeDesc::label(engine_label));

        let sr_label = format!("{} Hz", state.snapshot.sample_rate_hz);
        bar.badge(ui_key!("daw_status_sr"), BadgeDesc::label(sr_label));

        let cpu_label = telemetry
            .map(WorkspaceTelemetry::formatted_cpu_xrun)
            .unwrap_or_else(|| "负载 0%".to_string());
        bar.badge(ui_key!("daw_status_cpu"), BadgeDesc::label(cpu_label));

        let history_label = format!(
            "历史：可撤销 {} / 可重做 {}",
            state.snapshot.undo_depth, state.snapshot.redo_depth
        );
        bar.badge(
            ui_key!("daw_status_history"),
            BadgeDesc::label(history_label),
        );

        let collab_btn = ButtonDesc::new(Rect::ZERO, "智能协同")
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name("智能协同状态");
        bar.button(ui_key!("daw_status_collab"), collab_btn);

        let notice_text = if let Some(notice) = &state.notice_message {
            notice.clone()
        } else {
            format_status_bar_export_notice(&state.snapshot.export_state, export_summary)
        };
        bar.text(
            ui_key!("daw_status_notice"),
            notice_text,
            TextStyle::sized(12.0),
        );
    });
}

pub fn build_meter_draw_commands(
    left_peak: f32,
    right_peak: f32,
    left_rms: f32,
    right_rms: f32,
    hold: Option<&StereoMeterHoldState>,
    canvas_width: f32,
    canvas_height: f32,
) -> Vec<Draw2dCommand> {
    build_meter_draw_commands_scaled(
        left_peak,
        right_peak,
        left_rms,
        right_rms,
        hold,
        canvas_width,
        canvas_height,
        1.0,
        96,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn build_meter_draw_commands_scaled(
    left_peak: f32,
    right_peak: f32,
    left_rms: f32,
    right_rms: f32,
    hold: Option<&StereoMeterHoldState>,
    canvas_width: f32,
    canvas_height: f32,
    scale_factor: f32,
    primitive_budget: usize,
) -> Vec<Draw2dCommand> {
    let scale_ctx = HiDpiScaleContext::from_raw_sanitized(scale_factor);
    let snapper = PixelSnapper::new(scale_ctx);
    let aligner = BaselineAligner::new(scale_ctx);
    let budget = primitive_budget.max(24);
    let mut cmds = Vec::with_capacity(56);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, canvas_width, canvas_height),
        radii: [6.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let clip_lamp_h = 8.0;
    let top_pad = 10.0;
    let bottom_pad = 14.0;
    let bar_y = top_pad + clip_lamp_h + 6.0;
    let bar_h = (canvas_height - bar_y - bottom_pad).max(40.0);
    let label_col_w = 34.0;
    let bar_w = ((canvas_width - label_col_w - 38.0) * 0.5).clamp(20.0, 38.0);
    let left_x = 12.0;
    let right_x = left_x + bar_w + 8.0;
    let scale_x = right_x + bar_w + 6.0;

    for tick_db in METER_SCALE_TICKS_DBFS {
        if cmds.len() + 18 >= budget {
            break;
        }
        let norm = dbfs_to_meter_norm(tick_db);
        let y = bar_y + bar_h * (1.0 - norm);
        let tick_token = if tick_db >= METER_RED_THRESHOLD_DBFS {
            Token::ERROR
        } else if tick_db >= METER_YELLOW_THRESHOLD_DBFS {
            Token::WARNING
        } else {
            Token::GRID
        };
        let tick_end = (scale_x + 8.0).min(canvas_width - 4.0);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(scale_x, y),
            end: Vec2::new(tick_end, y),
            color: Draw2dColor::Token(tick_token),
            width: 1.0,
            opacity: 0.9,
        });
        let label_x = (tick_end + 3.0).min(canvas_width - 24.0);
        let label_w = (canvas_width - label_x - 4.0).max(16.0);
        let tick_label = format!("{:.0}", tick_db);
        let aligned = aligner.align_text_box(
            Vec2::new(label_x, (y - 6.0).max(2.0)),
            label_w,
            12.0,
            9.5,
            TextAnchorKind::MeterScale,
        );
        cmds.push(
            Draw2dCommand::text(
                aligned.bounds,
                tick_label,
                aligned.font_size,
                Draw2dColor::Token(Token::ON_SURFACE),
            )
            .with_opacity(0.78),
        );
    }

    let channels = [
        (left_x, left_peak, left_rms, hold.map(|h| h.left)),
        (right_x, right_peak, right_rms, hold.map(|h| h.right)),
    ];

    let yellow_norm = dbfs_to_meter_norm(METER_YELLOW_THRESHOLD_DBFS);
    let red_norm = dbfs_to_meter_norm(METER_RED_THRESHOLD_DBFS);

    for (x, peak, rms, ch_hold) in channels {
        let peak_db = linear_to_dbfs(peak);
        let peak_norm = dbfs_to_meter_norm(peak_db);
        let rms_norm = dbfs_to_meter_norm(linear_to_dbfs(rms));
        let is_clipped = peak_db >= 0.0 || ch_hold.is_some_and(|h| h.clipped);

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x, top_pad, bar_w, clip_lamp_h),
            radii: [2.0; 4],
            fill: Draw2dColor::Token(if is_clipped {
                Token::ERROR
            } else {
                Token::SURFACE
            }),
            stroke: Draw2dColor::Token(Token::OUTLINE),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x, bar_y, bar_w, bar_h),
            radii: [4.0; 4],
            fill: Draw2dColor::Token(Token::SURFACE),
            stroke: Draw2dColor::Token(Token::OUTLINE),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let segments = [
            (0.0_f32, yellow_norm, Token::SUCCESS),
            (yellow_norm, red_norm, Token::WARNING),
            (red_norm, 1.0_f32, Token::ERROR),
        ];

        for (seg_lo, seg_hi, tone) in segments {
            let active_hi = peak_norm.min(seg_hi);
            if active_hi > seg_lo + 0.002 {
                let y_top = bar_y + bar_h * (1.0 - active_hi);
                let y_bot = bar_y + bar_h * (1.0 - seg_lo);
                let h = (y_bot - y_top).max(1.5);
                cmds.push(Draw2dCommand::Rect {
                    rect: Rect::new(x + 2.0, y_top, (bar_w - 4.0).max(4.0), h),
                    fill: Draw2dColor::Token(tone),
                    stroke: Draw2dColor::Token(Token::NONE),
                    stroke_width: 0.0,
                    opacity: 0.92,
                });
            }
        }

        if rms_norm > 0.004 {
            let rms_y = bar_y + bar_h * (1.0 - rms_norm);
            let rms_h = (bar_y + bar_h - rms_y).max(2.0);
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(x + bar_w * 0.28, rms_y, (bar_w * 0.44).max(3.0), rms_h),
                fill: Draw2dColor::Token(Token::ON_SURFACE),
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 0.32,
            });
        }

        if let Some(hold_state) = ch_hold
            && hold_state.is_active()
        {
            let hold_norm = dbfs_to_meter_norm(hold_state.hold_dbfs);
            let hold_y = bar_y + bar_h * (1.0 - hold_norm);
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(x + 2.0, hold_y),
                end: Vec2::new(x + bar_w - 2.0, hold_y),
                color: Draw2dColor::Token(dbfs_segment_token(hold_state.hold_dbfs)),
                width: 2.0,
                opacity: 1.0,
            });
        }
    }

    snapper.snap_draw_commands(&cmds)
}
