use unbound_app::prelude::{
    Align, BadgeDesc, ButtonDesc, ButtonVariant, Dim, DividerDesc, Justify, NodeFlags, RawNodeDesc,
    Role, TextStyle, ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::{ThemeKind, Token};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::tracks::is_dark_theme;

use super::copy::{
    COPY_ACC_AUDIO_CARD, COPY_ACC_COACH_CARD, COPY_ACC_PROGRESS_PILL, COPY_ACC_QUICKSTART_CARD,
    COPY_ACC_SPOTLIGHT_CANVAS, COPY_ACC_TOUR_ROOT, COPY_BTN_BACK, COPY_BTN_DISMISS,
    COPY_BTN_FINISH, COPY_BTN_NEXT, COPY_BTN_PAUSE, COPY_BTN_REPLAY, COPY_BTN_RESUME,
    COPY_BTN_RUN_AUDIO_CHECK, COPY_BTN_SKIP_STEP, COPY_BTN_SPOTLIGHT_OFF, COPY_BTN_SPOTLIGHT_ON,
    COPY_BTN_TEST_TONE, COPY_SECTION_ACTION_TITLE, COPY_SECTION_AUDIO_CHECK_SUBTITLE,
    COPY_SECTION_AUDIO_CHECK_TITLE, COPY_SECTION_QUICKSTART_SUBTITLE,
    COPY_SECTION_QUICKSTART_TITLE, COPY_SECTION_SPOTLIGHT_TITLE, COPY_STATUS_STEP_DONE,
    COPY_STATUS_STEP_PENDING, COPY_TOUR_HEADER_TITLE, COPY_TOUR_NON_BLOCKING_HINT, anchor_label,
    audio_status_label, format_audio_summary, format_completion_summary, format_estimated_seconds,
    format_step_counter, lesson_title, quick_start_desc, quick_start_title,
};
use super::lessons::default_workspace_anchors;
use super::state::{OnboardingTourState, all_lesson_ids, quick_start_choices};
use super::types::{
    OnboardingMode, OnboardingTourAction, OnboardingViewportMetrics, SpotlightRect, TourAnchorId,
    TourStep, onboarding_key,
};

pub const KEY_ONBOARDING_ROOT: u64 = onboarding_key("daw_onboarding_root");
pub const KEY_ONBOARDING_PROGRESS_PILL: u64 = onboarding_key("daw_onboarding_progress_pill");
pub const KEY_ONBOARDING_SPOTLIGHT_CANVAS: u64 = onboarding_key("daw_onboarding_spotlight_canvas");
pub const KEY_ONBOARDING_COACH_CARD: u64 = onboarding_key("daw_onboarding_coach_card");
pub const KEY_ONBOARDING_AUDIO_CARD: u64 = onboarding_key("daw_onboarding_audio_card");
pub const KEY_ONBOARDING_QUICKSTART_CARD: u64 = onboarding_key("daw_onboarding_quickstart_card");
pub const KEY_ONBOARDING_BACK_BTN: u64 = onboarding_key("daw_onboarding_back_btn");
pub const KEY_ONBOARDING_SKIP_STEP_BTN: u64 = onboarding_key("daw_onboarding_skip_step_btn");
pub const KEY_ONBOARDING_NEXT_BTN: u64 = onboarding_key("daw_onboarding_next_btn");
pub const KEY_ONBOARDING_DISMISS_BTN: u64 = onboarding_key("daw_onboarding_dismiss_btn");
pub const KEY_ONBOARDING_REPLAY_BTN: u64 = onboarding_key("daw_onboarding_replay_btn");
pub const KEY_ONBOARDING_TEST_TONE_BTN: u64 = onboarding_key("daw_onboarding_test_tone_btn");

const KEY_LESSON_TAB_BASE: u64 = onboarding_key("daw_onboarding_lesson_tab");
const KEY_STEP_DOT_BASE: u64 = onboarding_key("daw_onboarding_step_dot");
const KEY_QS_CHOICE_BASE: u64 = onboarding_key("daw_onboarding_qs_choice");

pub fn build_spotlight_overlay_commands(
    spotlight: Option<SpotlightRect>,
    active_anchor: Option<TourAnchorId>,
    viewport_size: Vec2,
    theme: ThemeKind,
) -> Vec<Draw2dCommand> {
    let w = if viewport_size.x.is_finite() {
        viewport_size.x.max(280.0)
    } else {
        640.0
    };
    let h = if viewport_size.y.is_finite() {
        viewport_size.y.max(220.0)
    } else {
        440.0
    };
    let dark = is_dark_theme(theme);

    let bg = if dark {
        Draw2dColor::Rgba([18, 22, 32, 255])
    } else {
        Draw2dColor::Rgba([244, 247, 252, 255])
    };
    let panel_fill = if dark {
        Draw2dColor::Rgba([28, 34, 48, 255])
    } else {
        Draw2dColor::Rgba([255, 255, 255, 255])
    };
    let panel_stroke = if dark {
        Draw2dColor::Rgba([54, 66, 88, 255])
    } else {
        Draw2dColor::Rgba([206, 214, 228, 255])
    };
    let clip_teal = if dark {
        Draw2dColor::Rgba([45, 212, 191, 210])
    } else {
        Draw2dColor::Rgba([13, 148, 136, 210])
    };
    let clip_amber = if dark {
        Draw2dColor::Rgba([251, 191, 36, 210])
    } else {
        Draw2dColor::Rgba([217, 119, 6, 210])
    };
    let clip_violet = if dark {
        Draw2dColor::Rgba([167, 139, 250, 210])
    } else {
        Draw2dColor::Rgba([124, 58, 237, 210])
    };
    let label_color = if dark {
        Draw2dColor::Rgba([203, 213, 225, 255])
    } else {
        Draw2dColor::Rgba([51, 65, 85, 255])
    };
    let scrim = if dark {
        Draw2dColor::Rgba([6, 9, 16, 152])
    } else {
        Draw2dColor::Rgba([15, 23, 42, 112])
    };
    let accent = if dark {
        Draw2dColor::Rgba([56, 189, 248, 255])
    } else {
        Draw2dColor::Rgba([2, 132, 199, 255])
    };
    let accent_glow = if dark {
        Draw2dColor::Rgba([56, 189, 248, 72])
    } else {
        Draw2dColor::Rgba([2, 132, 199, 58])
    };
    let badge_bg = if dark {
        Draw2dColor::Rgba([14, 116, 144, 245])
    } else {
        Draw2dColor::Rgba([3, 105, 161, 245])
    };
    let badge_fg = Draw2dColor::Rgba([255, 255, 255, 255]);

    let mut cmds = Vec::with_capacity(64);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [10.0; 4],
        fill: bg,
        stroke: panel_stroke,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let anchors = default_workspace_anchors(w, h);
    if let Some(transport) = anchors.get(&TourAnchorId::TransportBar) {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                transport.origin_x,
                transport.origin_y,
                transport.width,
                transport.height,
            ),
            radii: [8.0; 4],
            fill: panel_fill,
            stroke: panel_stroke,
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                transport.origin_x + 12.0,
                transport.origin_y + 16.0,
                180.0,
                16.0,
            ),
            "走带控制 · 124 BPM · 4/4".to_owned(),
            11.0,
            label_color,
        ));
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(
                transport.origin_x + transport.width - 110.0,
                transport.center_y(),
            ),
            radius: 6.0,
            fill: clip_teal,
            stroke: panel_stroke,
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                transport.origin_x + transport.width - 96.0,
                transport.origin_y + 16.0,
                84.0,
                16.0,
            ),
            "音频就绪".to_owned(),
            10.5,
            label_color,
        ));
    }

    let arr_y = 72.0_f32;
    let arr_h = (h * 0.44).clamp(90.0, 220.0);
    let track_w = (w * 0.28).clamp(130.0, 240.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(14.0, arr_y, track_w, arr_h),
        radii: [8.0; 4],
        fill: panel_fill,
        stroke: panel_stroke,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(22.0 + track_w, arr_y, (w - track_w - 36.0).max(80.0), arr_h),
        radii: [8.0; 4],
        fill: panel_fill,
        stroke: panel_stroke,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let track_names = ["鼓组节奏", "合成贝斯", "主旋律"];
    let track_colors = [clip_amber, clip_teal, clip_violet];
    for (idx, (name, color)) in track_names.iter().zip(track_colors.iter()).enumerate() {
        let row_y = arr_y + 14.0 + (idx as f32) * ((arr_h - 24.0) / 3.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(24.0, row_y + 4.0, (track_w - 20.0).max(60.0), 14.0),
            (*name).to_owned(),
            10.5,
            label_color,
        ));
        let clip_x = 34.0 + track_w + (idx as f32) * 24.0;
        let clip_w = ((w - track_w - 92.0) * 0.55).clamp(48.0, 210.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(clip_x, row_y, clip_w, 20.0),
            radii: [5.0; 4],
            fill: *color,
            stroke: panel_stroke,
            stroke_width: 0.8,
            opacity: 0.92,
        });
    }

    let bottom_y = (h * 0.56).max(arr_y + arr_h + 12.0);
    let bottom_h = (h - bottom_y - 14.0).max(64.0);
    let left_bottom_w = (w * 0.54).clamp(160.0, 440.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(14.0, bottom_y, left_bottom_w, bottom_h),
        radii: [8.0; 4],
        fill: panel_fill,
        stroke: panel_stroke,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(24.0, bottom_y + 10.0, 150.0, 14.0),
        "钢琴卷帘 / 调音台".to_owned(),
        10.5,
        label_color,
    ));

    for note_idx in 0..5usize {
        let nx = 26.0 + (note_idx as f32) * ((left_bottom_w - 48.0) / 5.0);
        let ny = bottom_y + 32.0 + ((note_idx % 3) as f32) * 14.0;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(nx, ny, 34.0, 10.0),
            radii: [3.0; 4],
            fill: clip_violet,
            stroke: panel_stroke,
            stroke_width: 0.6,
            opacity: 0.9,
        });
    }

    let right_bottom_x = 22.0 + left_bottom_w;
    let right_bottom_w = (w - right_bottom_x - 14.0).max(90.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(right_bottom_x, bottom_y, right_bottom_w, bottom_h),
        radii: [8.0; 4],
        fill: panel_fill,
        stroke: panel_stroke,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            right_bottom_x + 10.0,
            bottom_y + 10.0,
            right_bottom_w - 16.0,
            14.0,
        ),
        "乐器与效果器".to_owned(),
        10.5,
        label_color,
    ));

    if let Some(raw_spot) = spotlight {
        let spot = raw_spot.clamped_to_viewport(w, h);
        let no_stroke = Draw2dColor::Rgba([0, 0, 0, 0]);
        if spot.origin_y > 0.0 {
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(0.0, 0.0, w, spot.origin_y),
                fill: scrim,
                stroke: no_stroke,
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
        if spot.bottom() < h {
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(0.0, spot.bottom(), w, (h - spot.bottom()).max(0.0)),
                fill: scrim,
                stroke: no_stroke,
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
        if spot.origin_x > 0.0 {
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(0.0, spot.origin_y, spot.origin_x, spot.height),
                fill: scrim,
                stroke: no_stroke,
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
        if spot.right() < w {
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(
                    spot.right(),
                    spot.origin_y,
                    (w - spot.right()).max(0.0),
                    spot.height,
                ),
                fill: scrim,
                stroke: no_stroke,
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                (spot.origin_x - 4.0).max(1.0),
                (spot.origin_y - 4.0).max(1.0),
                (spot.width + 8.0).min(w - 2.0),
                (spot.height + 8.0).min(h - 2.0),
            ),
            radii: [spot.corner_radius + 3.0; 4],
            fill: Draw2dColor::Rgba([0, 0, 0, 0]),
            stroke: accent_glow,
            stroke_width: 5.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(spot.origin_x, spot.origin_y, spot.width, spot.height),
            radii: [spot.corner_radius; 4],
            fill: Draw2dColor::Rgba([0, 0, 0, 0]),
            stroke: accent,
            stroke_width: 2.2,
            opacity: 1.0,
        });

        let anchor_name = active_anchor.map_or("当前聚焦区域", anchor_label);
        let tag_w = 132.0_f32.min(w - 16.0);
        let tag_x = spot.origin_x.clamp(8.0, (w - tag_w - 8.0).max(8.0));
        let tag_y = if spot.origin_y >= 26.0 {
            spot.origin_y - 24.0
        } else {
            (spot.bottom() + 6.0).min(h - 24.0)
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(tag_x, tag_y, tag_w, 20.0),
            radii: [6.0; 4],
            fill: badge_bg,
            stroke: accent,
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(tag_x + 8.0, tag_y + 3.0, tag_w - 14.0, 14.0),
            anchor_name.to_owned(),
            10.5,
            badge_fg,
        ));
    }

    cmds
}

pub fn build_onboarding_tour_view(
    state: &OnboardingTourState,
    metrics: OnboardingViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.viewport_width))
        .height(Dim::px(metrics.viewport_height))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(16.0, 14.0, 16.0, 14.0))
        .gap(12.0)
        .flags(NodeFlags::CLIP);

    view.container(KEY_ONBOARDING_ROOT, root_desc, |root| {
        build_progress_header(state, metrics, root);

        if state.mode() != OnboardingMode::Active {
            build_inactive_banner(state, metrics, root);
        } else if let Some(step) = state.current_step() {
            build_active_tour_body(state, step, metrics, root);
        }

        root.declare_semantic(KEY_ONBOARDING_ROOT, Role::Dialog, COPY_ACC_TOUR_ROOT);
    });
}

fn build_progress_header(
    state: &OnboardingTourState,
    metrics: OnboardingViewportMetrics,
    parent: &mut ViewBuilder<'_>,
) {
    let pill_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .border(Token::OUTLINE_STRONG.raw(), 1.0)
        .radius(10.0)
        .padding(Edges::ltrb(14.0, 10.0, 14.0, 10.0))
        .gap(8.0);

    parent.container(KEY_ONBOARDING_PROGRESS_PILL, pill_desc, |pill| {
        let top_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .align(Align::Center)
            .justify(Justify::SpaceBetween)
            .gap(10.0);
        pill.container(ui_key!("daw_onboarding_header_row"), top_row, |row| {
            let left_col = RawNodeDesc::container().column().gap(2.0);
            row.container(ui_key!("daw_onboarding_title_col"), left_col, |col| {
                col.text(
                    ui_key!("daw_onboarding_title"),
                    COPY_TOUR_HEADER_TITLE,
                    TextStyle::sized(if metrics.compact_layout { 15.0 } else { 17.0 }),
                );
                col.text(
                    ui_key!("daw_onboarding_subtitle"),
                    state.status_banner.clone(),
                    TextStyle::sized(11.5),
                );
            });

            let right_row = RawNodeDesc::container().row().align(Align::Center).gap(6.0);
            row.container(
                ui_key!("daw_onboarding_header_actions"),
                right_row,
                |actions| {
                    actions.badge(
                        ui_key!("daw_onboarding_done_badge"),
                        BadgeDesc::label(format_completion_summary(
                            state.active_lesson_completed_count(),
                            state.active_step_count(),
                        )),
                    );
                    let spotlight_btn = ButtonDesc::new(
                        Rect::ZERO,
                        if state.spotlight_enabled {
                            COPY_BTN_SPOTLIGHT_ON
                        } else {
                            COPY_BTN_SPOTLIGHT_OFF
                        },
                    )
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_SECTION_SPOTLIGHT_TITLE);
                    actions.button_action(
                        ui_key!("daw_onboarding_spotlight_toggle"),
                        spotlight_btn,
                        OnboardingTourAction::ToggleSpotlight(!state.spotlight_enabled),
                    );
                    let replay_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_REPLAY)
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name(COPY_BTN_REPLAY);
                    actions.button_action(
                        KEY_ONBOARDING_REPLAY_BTN,
                        replay_btn,
                        OnboardingTourAction::Replay,
                    );
                    let dismiss_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_DISMISS)
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name(COPY_BTN_DISMISS);
                    actions.button_action(
                        KEY_ONBOARDING_DISMISS_BTN,
                        dismiss_btn,
                        OnboardingTourAction::Dismiss,
                    );
                },
            );
        });

        let lesson_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .align(Align::Center)
            .justify(Justify::SpaceBetween)
            .gap(8.0);
        pill.container(ui_key!("daw_onboarding_lesson_row"), lesson_row, |row| {
            let tabs_row = RawNodeDesc::container().row().align(Align::Center).gap(6.0);
            row.container(ui_key!("daw_onboarding_lesson_tabs"), tabs_row, |tabs| {
                for (idx, lesson_id) in all_lesson_ids().into_iter().enumerate() {
                    let selected = state.persisted.active_lesson == lesson_id;
                    let label = lesson_title(lesson_id);
                    let btn = ButtonDesc::new(Rect::ZERO, label)
                        .with_variant(if selected {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        })
                        .compact()
                        .with_accessible_name(format!("切换课程 {label}"));
                    tabs.button_action(
                        KEY_LESSON_TAB_BASE ^ (idx as u64 + 1),
                        btn,
                        OnboardingTourAction::StartLesson(lesson_id),
                    );
                }
            });

            row.badge(
                ui_key!("daw_onboarding_non_blocking_badge"),
                BadgeDesc::label(COPY_TOUR_NON_BLOCKING_HINT),
            );
        });

        pill.declare_semantic(
            KEY_ONBOARDING_PROGRESS_PILL,
            Role::Group,
            COPY_ACC_PROGRESS_PILL,
        );
    });
}

fn build_active_tour_body(
    state: &OnboardingTourState,
    step: &TourStep,
    metrics: OnboardingViewportMetrics,
    parent: &mut ViewBuilder<'_>,
) {
    let body_row = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .flex_grow(1.0)
        .gap(14.0)
        .flags(NodeFlags::CLIP);

    let coach_w = metrics.coach_card_width;
    let spotlight_w = (metrics.viewport_width - coach_w - 46.0).max(280.0);
    let spotlight_h = metrics.spotlight_canvas_height;

    parent.container(ui_key!("daw_onboarding_body_row"), body_row, |row| {
        let left_desc = RawNodeDesc::container()
            .column()
            .width(Dim::px(spotlight_w))
            .flex_grow(1.0)
            .fill(Token::SURFACE_SUNKEN.raw())
            .border(Token::OUTLINE.raw(), 1.0)
            .radius(10.0)
            .padding(Edges::ltrb(10.0, 10.0, 10.0, 10.0))
            .gap(8.0);
        row.container(
            ui_key!("daw_onboarding_spotlight_panel"),
            left_desc,
            |panel| {
                let panel_hdr = RawNodeDesc::container()
                    .row()
                    .width(Dim::percent(100.0))
                    .align(Align::Center)
                    .justify(Justify::SpaceBetween)
                    .gap(8.0);
                panel.container(ui_key!("daw_onboarding_spotlight_hdr"), panel_hdr, |hdr| {
                    hdr.text(
                        ui_key!("daw_onboarding_spotlight_title"),
                        COPY_SECTION_SPOTLIGHT_TITLE,
                        TextStyle::sized(13.0),
                    );
                    hdr.badge(
                        ui_key!("daw_onboarding_anchor_badge"),
                        BadgeDesc::label(anchor_label(step.anchor)),
                    );
                });

                let canvas_w = (spotlight_w - 22.0).max(240.0);
                let canvas_h = (spotlight_h - 46.0).max(180.0);
                let scaled_anchors = default_workspace_anchors(canvas_w, canvas_h);
                let active_spot = if state.spotlight_enabled {
                    scaled_anchors
                        .get(&step.anchor)
                        .copied()
                        .or_else(|| state.current_spotlight())
                } else {
                    None
                };
                let cmds = build_spotlight_overlay_commands(
                    active_spot,
                    Some(step.anchor),
                    Vec2::new(canvas_w, canvas_h),
                    state.theme,
                );
                panel.canvas_draw_list(
                    KEY_ONBOARDING_SPOTLIGHT_CANVAS,
                    Some(Vec2::new(canvas_w, canvas_h)),
                    cmds,
                );
                panel.declare_semantic(
                    KEY_ONBOARDING_SPOTLIGHT_CANVAS,
                    Role::Group,
                    COPY_ACC_SPOTLIGHT_CANVAS,
                );
            },
        );

        build_coach_card(state, step, metrics, row);
    });
}

fn build_coach_card(
    state: &OnboardingTourState,
    step: &TourStep,
    metrics: OnboardingViewportMetrics,
    parent: &mut ViewBuilder<'_>,
) {
    let card_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.coach_card_width))
        .fill(Token::SURFACE_RAISED.raw())
        .border(Token::OUTLINE_STRONG.raw(), 1.2)
        .radius(12.0)
        .padding(Edges::ltrb(16.0, 14.0, 16.0, 14.0))
        .gap(10.0)
        .flags(NodeFlags::CLIP);

    parent.container(KEY_ONBOARDING_COACH_CARD, card_desc, |card| {
        let meta_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .align(Align::Center)
            .justify(Justify::SpaceBetween)
            .gap(6.0);
        card.container(ui_key!("daw_onboarding_step_meta"), meta_row, |meta| {
            let left_meta = RawNodeDesc::container().row().align(Align::Center).gap(6.0);
            meta.container(
                ui_key!("daw_onboarding_step_meta_left"),
                left_meta,
                |left| {
                    left.badge(
                        ui_key!("daw_onboarding_step_counter"),
                        BadgeDesc::label(format_step_counter(
                            state.persisted.active_step_index,
                            state.active_step_count(),
                        )),
                    );
                    left.badge(
                        ui_key!("daw_onboarding_step_eta"),
                        BadgeDesc::label(format_estimated_seconds(step.estimated_seconds)),
                    );
                },
            );
            let done = state.persisted.is_step_completed(step.id);
            meta.badge(
                ui_key!("daw_onboarding_step_status"),
                BadgeDesc::label(if done {
                    COPY_STATUS_STEP_DONE
                } else {
                    COPY_STATUS_STEP_PENDING
                }),
            );
        });

        card.text(
            ui_key!("daw_onboarding_step_title"),
            step.title,
            TextStyle::sized(if metrics.compact_layout { 15.0 } else { 16.5 }),
        );
        card.text(
            ui_key!("daw_onboarding_step_desc"),
            step.description,
            TextStyle::sized(12.5),
        );

        card.divider(ui_key!("daw_onboarding_card_div_top"), DividerDesc::rule());

        match step.anchor {
            TourAnchorId::AudioDeviceCheck => build_audio_quick_check_card(state, card),
            TourAnchorId::QuickStartCard => build_quick_start_card(state, card),
            _ => build_action_checklist_card(step, card),
        }

        card.divider(
            ui_key!("daw_onboarding_card_div_bottom"),
            DividerDesc::rule(),
        );

        build_step_dots_and_footer(state, step, card);

        card.declare_semantic(KEY_ONBOARDING_COACH_CARD, Role::Group, COPY_ACC_COACH_CARD);
    });
}

fn build_audio_quick_check_card(state: &OnboardingTourState, parent: &mut ViewBuilder<'_>) {
    let box_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_SUNKEN.raw())
        .border(Token::OUTLINE.raw(), 1.0)
        .radius(8.0)
        .padding(Edges::ltrb(12.0, 10.0, 12.0, 10.0))
        .gap(6.0);

    parent.container(KEY_ONBOARDING_AUDIO_CARD, box_desc, |card| {
        let hdr = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .align(Align::Center)
            .justify(Justify::SpaceBetween)
            .gap(6.0);
        card.container(ui_key!("daw_onboarding_audio_hdr"), hdr, |row| {
            row.text(
                ui_key!("daw_onboarding_audio_title"),
                COPY_SECTION_AUDIO_CHECK_TITLE,
                TextStyle::sized(13.0),
            );
            row.badge(
                ui_key!("daw_onboarding_audio_status_badge"),
                BadgeDesc::label(audio_status_label(state.audio_check.status)),
            );
        });
        card.text(
            ui_key!("daw_onboarding_audio_sub"),
            COPY_SECTION_AUDIO_CHECK_SUBTITLE,
            TextStyle::sized(11.5),
        );
        card.text(
            ui_key!("daw_onboarding_audio_device"),
            format!("当前输出：{}", state.audio_check.device_name),
            TextStyle::sized(12.0),
        );
        card.text(
            ui_key!("daw_onboarding_audio_metrics"),
            format_audio_summary(
                state.audio_check.sample_rate_hz,
                state.audio_check.buffer_frames,
                state.audio_check.estimated_latency_ms,
            ),
            TextStyle::sized(11.5),
        );

        let btn_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        card.container(ui_key!("daw_onboarding_audio_btns"), btn_row, |row| {
            let probe_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_RUN_AUDIO_CHECK)
                .with_variant(ButtonVariant::Primary)
                .compact()
                .with_accessible_name(COPY_BTN_RUN_AUDIO_CHECK);
            row.button_action(
                ui_key!("daw_onboarding_run_audio_check_btn"),
                probe_btn,
                OnboardingTourAction::RunAudioCheck,
            );

            let tone_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_TEST_TONE)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_BTN_TEST_TONE);
            row.button_action(
                KEY_ONBOARDING_TEST_TONE_BTN,
                tone_btn,
                OnboardingTourAction::TriggerTestTone,
            );
        });

        card.declare_semantic(KEY_ONBOARDING_AUDIO_CARD, Role::Group, COPY_ACC_AUDIO_CARD);
    });
}

fn build_quick_start_card(state: &OnboardingTourState, parent: &mut ViewBuilder<'_>) {
    let box_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_SUNKEN.raw())
        .border(Token::OUTLINE.raw(), 1.0)
        .radius(8.0)
        .padding(Edges::ltrb(12.0, 10.0, 12.0, 10.0))
        .gap(6.0);

    parent.container(KEY_ONBOARDING_QUICKSTART_CARD, box_desc, |card| {
        card.text(
            ui_key!("daw_onboarding_qs_title"),
            COPY_SECTION_QUICKSTART_TITLE,
            TextStyle::sized(13.0),
        );
        card.text(
            ui_key!("daw_onboarding_qs_sub"),
            COPY_SECTION_QUICKSTART_SUBTITLE,
            TextStyle::sized(11.5),
        );

        for (idx, choice) in quick_start_choices().into_iter().enumerate() {
            let selected = state.persisted.selected_quick_start == Some(choice);
            let item_row = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .align(Align::Center)
                .justify(Justify::SpaceBetween)
                .fill(if selected {
                    Token::ACCENT_SOFT.raw()
                } else {
                    Token::SURFACE_RAISED.raw()
                })
                .border(Token::OUTLINE.raw(), 1.0)
                .radius(6.0)
                .padding(Edges::ltrb(8.0, 6.0, 8.0, 6.0))
                .gap(8.0);
            card.container(KEY_QS_CHOICE_BASE ^ (idx as u64 + 1), item_row, |row| {
                let info_col = RawNodeDesc::container().column().flex_grow(1.0).gap(2.0);
                row.container(
                    ui_key!("daw_onboarding_qs_info") ^ (idx as u64 + 1),
                    info_col,
                    |col| {
                        col.text(
                            ui_key!("daw_onboarding_qs_item_title") ^ (idx as u64 + 1),
                            quick_start_title(choice),
                            TextStyle::sized(12.0),
                        );
                        col.text(
                            ui_key!("daw_onboarding_qs_item_desc") ^ (idx as u64 + 1),
                            quick_start_desc(choice),
                            TextStyle::sized(10.5),
                        );
                    },
                );
                let btn = ButtonDesc::new(
                    Rect::ZERO,
                    if selected {
                        "已选择"
                    } else {
                        "立即启动"
                    },
                )
                .with_variant(if selected {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(format!("选择 {}", quick_start_title(choice)));
                row.button_action(
                    ui_key!("daw_onboarding_qs_btn") ^ (idx as u64 + 1),
                    btn,
                    OnboardingTourAction::SelectQuickStart(choice),
                );
            });
        }

        card.declare_semantic(
            KEY_ONBOARDING_QUICKSTART_CARD,
            Role::Group,
            COPY_ACC_QUICKSTART_CARD,
        );
    });
}

fn build_action_checklist_card(step: &TourStep, parent: &mut ViewBuilder<'_>) {
    let box_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_SUNKEN.raw())
        .border(Token::OUTLINE.raw(), 1.0)
        .radius(8.0)
        .padding(Edges::ltrb(12.0, 10.0, 12.0, 10.0))
        .gap(6.0);

    parent.container(ui_key!("daw_onboarding_action_card"), box_desc, |card| {
        let hdr = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .align(Align::Center)
            .justify(Justify::SpaceBetween)
            .gap(6.0);
        card.container(ui_key!("daw_onboarding_action_hdr"), hdr, |row| {
            row.text(
                ui_key!("daw_onboarding_action_title"),
                COPY_SECTION_ACTION_TITLE,
                TextStyle::sized(13.0),
            );
            row.badge(
                ui_key!("daw_onboarding_action_anchor"),
                BadgeDesc::label(anchor_label(step.anchor)),
            );
        });
        card.text(
            ui_key!("daw_onboarding_action_hint"),
            step.action_hint,
            TextStyle::sized(12.5),
        );
        card.badge(
            ui_key!("daw_onboarding_shortcut_hint"),
            BadgeDesc::label(step.shortcut_hint),
        );
    });
}

fn build_step_dots_and_footer(
    state: &OnboardingTourState,
    step: &TourStep,
    parent: &mut ViewBuilder<'_>,
) {
    let dots_row = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .align(Align::Center)
        .justify(Justify::SpaceBetween)
        .gap(6.0);
    parent.container(ui_key!("daw_onboarding_dots_row"), dots_row, |row| {
        let steps_group = RawNodeDesc::container().row().align(Align::Center).gap(4.0);
        row.container(ui_key!("daw_onboarding_step_dots"), steps_group, |dots| {
            for (idx, item) in state.active_lesson().steps.iter().enumerate() {
                let current = idx == state.persisted.active_step_index;
                let done = state.persisted.is_step_completed(item.id);
                let label = if done {
                    format!("✓ {}", idx + 1)
                } else {
                    format!("{}", idx + 1)
                };
                let dot_btn = ButtonDesc::new(Rect::ZERO, label)
                    .with_variant(if current {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(format!("跳转到第 {} 步 {}", idx + 1, item.title));
                dots.button_action(
                    KEY_STEP_DOT_BASE ^ (idx as u64 + 1),
                    dot_btn,
                    OnboardingTourAction::JumpToStep(idx),
                );
            }
        });

        let pause_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_PAUSE)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(COPY_BTN_PAUSE);
        row.button_action(
            ui_key!("daw_onboarding_pause_btn"),
            pause_btn,
            OnboardingTourAction::Pause,
        );
    });

    let footer_row = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .align(Align::Center)
        .justify(Justify::SpaceBetween)
        .gap(8.0);
    parent.container(ui_key!("daw_onboarding_footer_row"), footer_row, |row| {
        let back_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_BACK)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(COPY_BTN_BACK);
        row.button_action(
            KEY_ONBOARDING_BACK_BTN,
            back_btn,
            OnboardingTourAction::Back,
        );

        let right_btns = RawNodeDesc::container().row().align(Align::Center).gap(6.0);
        row.container(
            ui_key!("daw_onboarding_footer_right"),
            right_btns,
            |right| {
                if step.skippable {
                    let skip_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_SKIP_STEP)
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name(COPY_BTN_SKIP_STEP);
                    right.button_action(
                        KEY_ONBOARDING_SKIP_STEP_BTN,
                        skip_btn,
                        OnboardingTourAction::SkipStep,
                    );
                }

                let next_label = if state.is_last_step() {
                    COPY_BTN_FINISH
                } else {
                    COPY_BTN_NEXT
                };
                let next_btn = ButtonDesc::new(Rect::ZERO, next_label)
                    .with_variant(ButtonVariant::Primary)
                    .compact()
                    .with_accessible_name(next_label);
                right.button_action(
                    KEY_ONBOARDING_NEXT_BTN,
                    next_btn,
                    OnboardingTourAction::Next,
                );
            },
        );
    });
}

fn build_inactive_banner(
    state: &OnboardingTourState,
    metrics: OnboardingViewportMetrics,
    parent: &mut ViewBuilder<'_>,
) {
    let banner_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.coach_card_width))
        .fill(Token::SURFACE_RAISED.raw())
        .border(Token::OUTLINE_STRONG.raw(), 1.0)
        .radius(12.0)
        .padding(Edges::ltrb(16.0, 14.0, 16.0, 14.0))
        .gap(10.0);

    parent.container(KEY_ONBOARDING_COACH_CARD, banner_desc, |card| {
        card.text(
            ui_key!("daw_onboarding_inactive_title"),
            state.status_banner.clone(),
            TextStyle::sized(14.0),
        );
        let btn_row = RawNodeDesc::container().row().align(Align::Center).gap(8.0);
        card.container(ui_key!("daw_onboarding_inactive_actions"), btn_row, |row| {
            if state.mode() == OnboardingMode::Paused {
                let resume_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_RESUME)
                    .with_variant(ButtonVariant::Primary)
                    .compact()
                    .with_accessible_name(COPY_BTN_RESUME);
                row.button_action(
                    ui_key!("daw_onboarding_resume_btn"),
                    resume_btn,
                    OnboardingTourAction::Resume,
                );
            }
            let replay_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_REPLAY)
                .with_variant(ButtonVariant::Primary)
                .compact()
                .with_accessible_name(COPY_BTN_REPLAY);
            row.button_action(
                ui_key!("daw_onboarding_banner_replay_btn"),
                replay_btn,
                OnboardingTourAction::Replay,
            );
        });
    });
}
