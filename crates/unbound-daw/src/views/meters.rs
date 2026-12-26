use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    BadgeDesc, CardDesc, Dim, DividerDesc, RawNodeDesc, Role, TextStyle, ui_key,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::app::DawAppState;
use crate::bridge::{EngineStatus, ExportState};
use crate::views::{KEY_METERS_CANVAS, KEY_METERS_CARD, KEY_STATUS_BAR};

const METER_CANVAS_WIDTH: f32 = 128.0;
const METER_CANVAS_HEIGHT: f32 = 260.0;

pub fn build_meters_panel(state: &DawAppState, view: &mut ViewBuilder<'_>) {
    let col_desc = RawNodeDesc::container().width(Dim::px(164.0)).gap(8.0);
    view.container(ui_key!("daw_meters_col"), col_desc, |col| {
        col.card(KEY_METERS_CARD, CardDesc::default(), |card| {
            card.text(
                ui_key!("daw_meters_heading"),
                "主总线电平 L/R",
                TextStyle::sized(14.0),
            );
            card.divider(ui_key!("daw_meters_div"), DividerDesc::rule());

            let commands = build_meter_draw_commands(state);
            card.canvas_draw_list(
                KEY_METERS_CANVAS,
                Some(Vec2::new(METER_CANVAS_WIDTH, METER_CANVAS_HEIGHT)),
                commands,
            );
            card.declare_semantic(KEY_METERS_CANVAS, Role::Meter, "立体声主输出电平表");

            let peak_text = format!(
                "L {:.0}%  R {:.0}%",
                state.snapshot.meters.left_peak * 100.0,
                state.snapshot.meters.right_peak * 100.0
            );
            card.badge(ui_key!("daw_meter_peak_badge"), BadgeDesc::label(peak_text));
        });
    });
}

pub fn build_status_bar(state: &DawAppState, view: &mut ViewBuilder<'_>) {
    let bar_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .height(Dim::px(32.0))
        .gap(12.0);
    view.container(KEY_STATUS_BAR, bar_desc, |bar| {
        let engine_label = match state.snapshot.status {
            EngineStatus::Ready => "音频引擎：就绪",
            EngineStatus::Offline => "音频引擎：离线占位",
        };
        bar.badge(ui_key!("daw_status_engine"), BadgeDesc::label(engine_label));

        let sr_label = format!("{} Hz", state.snapshot.sample_rate_hz);
        bar.badge(ui_key!("daw_status_sr"), BadgeDesc::label(sr_label));

        let history_label = format!(
            "历史：可撤销 {} / 可重做 {}",
            state.snapshot.undo_depth, state.snapshot.redo_depth
        );
        bar.badge(
            ui_key!("daw_status_history"),
            BadgeDesc::label(history_label),
        );

        let notice_text = if let Some(notice) = &state.notice_message {
            notice.clone()
        } else {
            match &state.snapshot.export_state {
                ExportState::Idle => "就绪：可点击播放或导出 WAV".to_string(),
                ExportState::Completed { bytes, .. } => {
                    format!("导出完成（{} KB）", bytes / 1024)
                }
                ExportState::Failed { message } => format!("导出失败：{message}"),
            }
        };
        bar.text(
            ui_key!("daw_status_notice"),
            notice_text,
            TextStyle::sized(13.0),
        );
    });
}

fn build_meter_draw_commands(state: &DawAppState) -> Vec<Draw2dCommand> {
    let mut cmds = Vec::new();
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, METER_CANVAS_WIDTH, METER_CANVAS_HEIGHT),
        radii: [6.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let bar_w = 34.0;
    let bar_h = METER_CANVAS_HEIGHT - 24.0;
    let bar_y = 12.0;
    let left_x = 22.0;
    let right_x = 72.0;

    for (x, peak, rms) in [
        (
            left_x,
            state.snapshot.meters.left_peak,
            state.snapshot.meters.left_rms,
        ),
        (
            right_x,
            state.snapshot.meters.right_peak,
            state.snapshot.meters.right_rms,
        ),
    ] {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x, bar_y, bar_w, bar_h),
            radii: [4.0; 4],
            fill: Draw2dColor::Token(Token::SURFACE),
            stroke: Draw2dColor::Token(Token::OUTLINE),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let peak_clamped = peak.clamp(0.0, 1.0);
        if peak_clamped > 0.005 {
            let fill_h = bar_h * peak_clamped;
            let fill_y = bar_y + (bar_h - fill_h);
            let tone = if peak_clamped > 0.90 {
                Token::ERROR
            } else if peak_clamped > 0.72 {
                Token::WARNING
            } else {
                Token::SUCCESS
            };
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(x + 2.0, fill_y, bar_w - 4.0, fill_h),
                radii: [3.0; 4],
                fill: Draw2dColor::Token(tone),
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 0.92,
            });
        }

        let rms_clamped = rms.clamp(0.0, 1.0);
        if rms_clamped > 0.005 {
            let rms_y = bar_y + bar_h * (1.0 - rms_clamped);
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(x + 2.0, rms_y),
                end: Vec2::new(x + bar_w - 2.0, rms_y),
                color: Draw2dColor::Token(Token::ON_SURFACE),
                width: 2.0,
                opacity: 0.85,
            });
        }
    }

    cmds
}
