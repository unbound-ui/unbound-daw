use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle, ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_core::tempo_map::{AudioStretchMode, TempoCurve, TempoMap, TempoPoint};
use unbound_daw_core::timebase::Tick;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::{
    KEY_TEMPO_ADD_POINT_BTN, KEY_TEMPO_ADD_TS_BTN, KEY_TEMPO_CURVE_LINEAR_BTN,
    KEY_TEMPO_CURVE_STEP_BTN, KEY_TEMPO_REMOVE_POINT_BTN, KEY_TEMPO_STRETCH_OFF_BTN,
    KEY_TEMPO_STRETCH_TRANSIENT_BTN, KEY_TEMPO_STRETCH_WSOLA_BTN, KEY_TEMPO_TRACK_CANVAS,
    KEY_TEMPO_TRACK_PANEL, KEY_TEMPO_TRACK_TOGGLE_BTN, TEMPO_GUIDE_BPMS,
    TEMPO_TRACK_RULER_HEIGHT_PX, TempoTrackViewState, bpm_to_y, effective_lane_height_px,
    format_time_signature_badge, stretch_mode_label, tempo_curve_label, tick_to_lane_x,
};

fn resolved_tempo_points(map: &TempoMap, state: &TempoTrackViewState) -> Vec<TempoPoint> {
    let mut points = map.tempo_points.clone();
    if let Some(preview) = state.drag_preview {
        let preview_pt = TempoPoint {
            tick: preview.tick,
            bpm_milli: preview.bpm_milli,
            curve: preview.curve,
        };
        match points.binary_search_by_key(&preview.tick, |p| p.tick) {
            Ok(idx) => points[idx] = preview_pt,
            Err(idx) => points.insert(idx, preview_pt),
        }
    }
    points
}

#[allow(clippy::too_many_arguments)]
pub fn build_tempo_track_draw_commands(
    map: &TempoMap,
    state: &TempoTrackViewState,
    scroll_x_ticks: u64,
    pixels_per_tick: f32,
    playhead_tick: u64,
    canvas_width: f32,
    canvas_height: f32,
    dark: bool,
) -> Vec<Draw2dCommand> {
    let w = canvas_width.max(160.0);
    let h = canvas_height.max(56.0);
    let mut cmds = Vec::with_capacity(48);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [6.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(
            1.0,
            1.0,
            (w - 2.0).max(1.0),
            TEMPO_TRACK_RULER_HEIGHT_PX - 1.0,
        ),
        fill: Draw2dColor::Token(Token::SURFACE_RAISED),
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 0.95,
    });

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(1.0, TEMPO_TRACK_RULER_HEIGHT_PX),
        end: Vec2::new(w - 1.0, TEMPO_TRACK_RULER_HEIGHT_PX),
        color: Draw2dColor::Token(Token::OUTLINE),
        width: 1.0,
        opacity: 0.8,
    });

    for guide_bpm in TEMPO_GUIDE_BPMS {
        let y = bpm_to_y(guide_bpm, h);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(4.0, y),
            end: Vec2::new(w - 34.0, y),
            color: Draw2dColor::Token(Token::GRID),
            width: 1.0,
            opacity: if dark { 0.45 } else { 0.65 },
        });
        cmds.push(
            Draw2dCommand::text(
                Rect::new(
                    (w - 32.0).max(4.0),
                    (y - 6.0).max(TEMPO_TRACK_RULER_HEIGHT_PX),
                    30.0,
                    12.0,
                ),
                format!("{guide_bpm:.0}"),
                9.5,
                Draw2dColor::Token(Token::ON_SURFACE),
            )
            .with_opacity(0.76),
        );
    }

    for ts_pt in &map.time_signature_points {
        let x = tick_to_lane_x(ts_pt.tick.get(), scroll_x_ticks, pixels_per_tick);
        if x < -40.0 || x > w + 12.0 {
            continue;
        }
        let clamped_x = x.max(2.0);
        let selected = state.selected_time_signature_tick == Some(ts_pt.tick.get());
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(clamped_x, 3.0, 34.0, TEMPO_TRACK_RULER_HEIGHT_PX - 6.0),
            radii: [4.0; 4],
            fill: Draw2dColor::Token(if selected {
                Token::ACCENT
            } else {
                Token::SURFACE
            }),
            stroke: Draw2dColor::Token(if selected {
                Token::ACCENT
            } else {
                Token::OUTLINE
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(clamped_x + 4.0, 4.0, 28.0, 14.0),
            format_time_signature_badge(ts_pt.time_signature),
            10.0,
            Draw2dColor::Token(if selected {
                Token::ON_PRIMARY
            } else {
                Token::ON_SURFACE
            }),
        ));
    }

    let points = resolved_tempo_points(map, state);
    if !points.is_empty() {
        let mut poly = Vec::with_capacity(points.len() * 2 + 1);
        for (idx, point) in points.iter().enumerate() {
            let x0 = tick_to_lane_x(point.tick.get(), scroll_x_ticks, pixels_per_tick);
            let y0 = bpm_to_y(f64::from(point.bpm_milli.get()) / 1_000.0, h);
            if idx == 0 {
                poly.push(Vec2::new(x0.clamp(0.0, w), y0));
            }
            if let Some(next) = points.get(idx + 1) {
                let x1 = tick_to_lane_x(next.tick.get(), scroll_x_ticks, pixels_per_tick);
                let y1 = bpm_to_y(f64::from(next.bpm_milli.get()) / 1_000.0, h);
                match point.curve {
                    TempoCurve::Step => {
                        poly.push(Vec2::new(x1.clamp(0.0, w), y0));
                        poly.push(Vec2::new(x1.clamp(0.0, w), y1));
                    }
                    TempoCurve::Linear => {
                        poly.push(Vec2::new(x1.clamp(0.0, w), y1));
                    }
                }
            } else {
                poly.push(Vec2::new(w, y0));
            }
        }
        cmds.push(Draw2dCommand::Polyline {
            points: poly,
            color: Draw2dColor::Token(Token::ACCENT),
            width: 2.0,
            closed: false,
            opacity: 0.96,
        });

        for point in &points {
            let px = tick_to_lane_x(point.tick.get(), scroll_x_ticks, pixels_per_tick);
            if px < -10.0 || px > w + 10.0 {
                continue;
            }
            let py = bpm_to_y(f64::from(point.bpm_milli.get()) / 1_000.0, h);
            let is_dragged = state.drag_preview.is_some_and(|d| d.tick == point.tick);
            let is_selected = state.selected_tempo_tick == Some(point.tick.get()) || is_dragged;
            let is_hovered = state.hovered_tempo_tick == Some(point.tick.get());
            let radius = if is_selected {
                5.0
            } else if is_hovered {
                4.5
            } else {
                3.8
            };
            let fill = if is_selected {
                Draw2dColor::Token(Token::ACCENT)
            } else if dark {
                Draw2dColor::Token(Token::ON_PRIMARY)
            } else {
                Draw2dColor::Rgba([255, 255, 255, 255])
            };
            match point.curve {
                TempoCurve::Step => {
                    cmds.push(Draw2dCommand::Circle {
                        center: Vec2::new(px, py),
                        radius,
                        fill,
                        stroke: Draw2dColor::Token(Token::ACCENT),
                        stroke_width: 1.6,
                        opacity: 1.0,
                    });
                }
                TempoCurve::Linear => {
                    let diamond = vec![
                        Vec2::new(px, py - radius),
                        Vec2::new(px + radius, py),
                        Vec2::new(px, py + radius),
                        Vec2::new(px - radius, py),
                    ];
                    cmds.push(Draw2dCommand::Polyline {
                        points: diamond,
                        color: Draw2dColor::Token(Token::ACCENT),
                        width: 1.8,
                        closed: true,
                        opacity: 1.0,
                    });
                    cmds.push(Draw2dCommand::Circle {
                        center: Vec2::new(px, py),
                        radius: (radius * 0.45).max(1.5),
                        fill,
                        stroke: Draw2dColor::Token(Token::ACCENT),
                        stroke_width: 1.0,
                        opacity: 1.0,
                    });
                }
            }
        }
    }

    let playhead_x = tick_to_lane_x(playhead_tick, scroll_x_ticks, pixels_per_tick);
    if playhead_x >= 0.0 && playhead_x <= w {
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(playhead_x, 0.0),
            end: Vec2::new(playhead_x, h),
            color: Draw2dColor::Token(Token::ERROR),
            width: 1.4,
            opacity: 0.9,
        });
    }

    cmds
}

#[allow(clippy::too_many_arguments)]
pub fn build_tempo_track_panel(
    map: &TempoMap,
    state: &TempoTrackViewState,
    scroll_x_ticks: u64,
    pixels_per_tick: f32,
    playhead_tick: u64,
    viewport_width: f32,
    dark: bool,
    view: &mut ViewBuilder<'_>,
) {
    let panel_desc = RawNodeDesc::container()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(6.0, 4.0, 6.0, 4.0))
        .gap(4.0);

    view.container(KEY_TEMPO_TRACK_PANEL, panel_desc, |panel| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        panel.container(ui_key!("daw_tempo_track_header"), header_desc, |row| {
            let toggle_label = if state.expanded {
                "收起速度轨"
            } else {
                "速度轨"
            };
            row.button(
                KEY_TEMPO_TRACK_TOGGLE_BTN,
                ButtonDesc::new(Rect::ZERO, toggle_label)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name("切换速度轨显示"),
            );

            let current_bpm = map.bpm_at(Tick::new(playhead_tick));
            row.badge(
                ui_key!("daw_tempo_bpm_badge"),
                BadgeDesc::label(format!("当前速度 {:.1} BPM", current_bpm)),
            );

            let current_ts = map.time_signature_at(Tick::new(playhead_tick));
            row.badge(
                ui_key!("daw_tempo_ts_badge"),
                BadgeDesc::label(format!("拍号 {}", format_time_signature_badge(current_ts))),
            );

            let step_variant = if state.pending_curve == TempoCurve::Step {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Subtle
            };
            row.button(
                KEY_TEMPO_CURVE_STEP_BTN,
                ButtonDesc::new(Rect::ZERO, tempo_curve_label(TempoCurve::Step))
                    .with_variant(step_variant)
                    .compact(),
            );

            let linear_variant = if state.pending_curve == TempoCurve::Linear {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Subtle
            };
            row.button(
                KEY_TEMPO_CURVE_LINEAR_BTN,
                ButtonDesc::new(Rect::ZERO, tempo_curve_label(TempoCurve::Linear))
                    .with_variant(linear_variant)
                    .compact(),
            );

            row.button(
                KEY_TEMPO_ADD_POINT_BTN,
                ButtonDesc::new(Rect::ZERO, "新增节点")
                    .with_variant(ButtonVariant::Subtle)
                    .compact(),
            );
            row.button(
                KEY_TEMPO_REMOVE_POINT_BTN,
                ButtonDesc::new(Rect::ZERO, "删除节点")
                    .with_variant(ButtonVariant::Subtle)
                    .compact(),
            );
            row.button(
                KEY_TEMPO_ADD_TS_BTN,
                ButtonDesc::new(Rect::ZERO, "拍号标记")
                    .with_variant(ButtonVariant::Subtle)
                    .compact(),
            );

            row.text(
                ui_key!("daw_tempo_stretch_label"),
                "节拍伸缩",
                TextStyle::sized(11.5),
            );
            for (key, mode) in [
                (KEY_TEMPO_STRETCH_OFF_BTN, AudioStretchMode::Off),
                (KEY_TEMPO_STRETCH_WSOLA_BTN, AudioStretchMode::Wsola),
                (
                    KEY_TEMPO_STRETCH_TRANSIENT_BTN,
                    AudioStretchMode::TransientPhaseVocoder,
                ),
            ] {
                let variant = if state.selected_stretch_mode == mode {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                };
                row.button(
                    key,
                    ButtonDesc::new(Rect::ZERO, stretch_mode_label(mode))
                        .with_variant(variant)
                        .compact(),
                );
            }
        });

        if state.expanded {
            let canvas_w = (viewport_width - 16.0).max(240.0);
            let canvas_h = effective_lane_height_px(viewport_width, state);
            let commands = build_tempo_track_draw_commands(
                map,
                state,
                scroll_x_ticks,
                pixels_per_tick,
                playhead_tick,
                canvas_w,
                canvas_h,
                dark,
            );
            panel.canvas_draw_list(
                KEY_TEMPO_TRACK_CANVAS,
                Some(Vec2::new(canvas_w, canvas_h)),
                commands,
            );
            panel.declare_semantic(
                KEY_TEMPO_TRACK_CANVAS,
                Role::Canvas,
                "速度轨曲线与多拍号标尺画布",
            );
        }
    });
}
