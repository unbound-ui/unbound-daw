use std::f32::consts::PI;

use unbound_app::Edges;
use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle, ViewBuilder,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::amp_pedalboard_studio::state::{
    AmpPedalboardStudioState, AmpStudioAction, AmpStudioViewportMetrics, COPY_ACC_PEDAL_CANVAS,
    COPY_BTN_MOVE_LEFT, COPY_BTN_MOVE_RIGHT, COPY_BTN_TOGGLE_PEDAL_BYPASS,
    COPY_BTN_TOGGLE_PEDAL_ZONE, COPY_LABEL_DRAG_TARGET, COPY_LABEL_POST_AMP, COPY_LABEL_PRE_AMP,
    COPY_SECTION_PEDALBOARD, KEY_AMP_PEDAL_BYPASS_BTN, KEY_AMP_PEDAL_MOVE_LEFT_BTN,
    KEY_AMP_PEDAL_MOVE_RIGHT_BTN, KEY_AMP_PEDAL_PARAM_MINUS_BASE, KEY_AMP_PEDAL_PARAM_PLUS_BASE,
    KEY_AMP_PEDAL_ZONE_BTN, KEY_AMP_PEDALBOARD_CANVAS, KEY_AMP_PEDALBOARD_PANEL, MAX_PEDAL_SLOTS,
    PedalZone, amp_studio_key, indexed_amp_key, palette_for_theme,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PedalCardLayout {
    pub index: usize,
    pub rect: Rect,
}

pub fn compute_pedal_card_layouts(
    state: &AmpPedalboardStudioState,
    canvas_size: Vec2,
) -> (Vec<PedalCardLayout>, f32) {
    let w = canvas_size.x.max(640.0);
    let h = canvas_size.y.max(164.0);
    let pad_x = 14.0;
    let top_y = 30.0;
    let card_h = (h - top_y - 16.0).max(118.0);
    let divider_gap = 20.0;
    let gap = 8.0;
    let pre_count = state.pre_amp_count();
    let total = state.pedals.len().clamp(1, MAX_PEDAL_SLOTS);
    let usable_w =
        (w - pad_x * 2.0 - divider_gap - gap * (MAX_PEDAL_SLOTS as f32 - 1.0)).max(480.0);
    let card_w = (usable_w / MAX_PEDAL_SLOTS as f32).clamp(62.0, 142.0);

    let mut layouts = Vec::with_capacity(state.pedals.len());
    let mut cursor_x = pad_x;
    let mut divider_x = pad_x + pre_count as f32 * (card_w + gap) + divider_gap * 0.5 - gap * 0.5;
    if pre_count == 0 {
        divider_x = pad_x + divider_gap * 0.5;
    }

    for idx in 0..total.min(state.pedals.len()) {
        if idx == pre_count {
            cursor_x += divider_gap;
        }
        layouts.push(PedalCardLayout {
            index: idx,
            rect: Rect::new(cursor_x, top_y, card_w, card_h),
        });
        cursor_x += card_w + gap;
    }
    (layouts, divider_x)
}

pub fn hit_test_pedal_slot(
    state: &AmpPedalboardStudioState,
    canvas_size: Vec2,
    point: Vec2,
) -> Option<usize> {
    let (layouts, _) = compute_pedal_card_layouts(state, canvas_size);
    layouts.into_iter().find_map(|item| {
        let r = item.rect;
        if point.x >= r.origin.x
            && point.x <= r.origin.x + r.size.x
            && point.y >= r.origin.y
            && point.y <= r.origin.y + r.size.y
        {
            Some(item.index)
        } else {
            None
        }
    })
}

pub fn compute_drop_insert_index(
    state: &AmpPedalboardStudioState,
    canvas_size: Vec2,
    point: Vec2,
) -> usize {
    let (layouts, _) = compute_pedal_card_layouts(state, canvas_size);
    for item in &layouts {
        let mid_x = item.rect.origin.x + item.rect.size.x * 0.5;
        if point.x < mid_x {
            return item.index;
        }
    }
    layouts.len()
}

pub fn build_pedalboard_canvas_commands(
    state: &AmpPedalboardStudioState,
    canvas_size: Vec2,
    compact: bool,
) -> Vec<Draw2dCommand> {
    let palette = palette_for_theme(state.theme);
    let w = canvas_size.x.max(640.0);
    let h = canvas_size.y.max(164.0);
    let mut cmds = Vec::with_capacity(240);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [10.0; 4],
        fill: palette.surface.sunken.to_draw2d(),
        stroke: palette.border.strong.to_draw2d(),
        stroke_width: 1.4,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(12.0, 24.0),
        end: Vec2::new(w - 12.0, 24.0),
        color: palette.border.divider.to_draw2d(),
        width: 1.0,
        opacity: 0.7,
    });

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(16.0, h * 0.56),
        end: Vec2::new(w - 16.0, h * 0.56),
        color: palette.border.subtle.to_draw2d(),
        width: 2.0,
        opacity: 0.55,
    });

    let (layouts, divider_x) = compute_pedal_card_layouts(state, canvas_size);

    cmds.push(Draw2dCommand::text(
        Rect::new(16.0, 6.0, 120.0, 16.0),
        COPY_LABEL_PRE_AMP,
        11.0,
        palette.text.secondary.to_draw2d(),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new((divider_x + 10.0).min(w - 120.0), 6.0, 120.0, 16.0),
        COPY_LABEL_POST_AMP,
        11.0,
        palette.text.secondary.to_draw2d(),
    ));

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(divider_x, 8.0),
        end: Vec2::new(divider_x, h - 8.0),
        color: palette.accent.primary.to_draw2d(),
        width: 2.0,
        opacity: 0.85,
    });

    for item in &layouts {
        let Some(slot) = state.pedals.get(item.index) else {
            continue;
        };
        let r = item.rect;
        let swatch = palette.track_swatch(slot.kind.swatch_index());
        let selected = state.selected_pedal_index == Some(item.index);
        let dragging = state
            .drag_state
            .is_some_and(|drag| drag.source_index == item.index);

        let card_opacity = if dragging {
            0.55
        } else if slot.bypassed {
            0.64
        } else {
            1.0
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: r,
            radii: [8.0; 4],
            fill: palette.surface.raised.to_draw2d(),
            stroke: if selected {
                palette.accent.selection_border.to_draw2d()
            } else {
                swatch.border.to_draw2d()
            },
            stroke_width: if selected { 2.4 } else { 1.3 },
            opacity: card_opacity,
        });

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(r.origin.x + 3.0, r.origin.y + 3.0, r.size.x - 6.0, 26.0),
            radii: [5.0; 4],
            fill: swatch.fill.to_draw2d(),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: if slot.bypassed { 0.42 } else { 0.92 },
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(r.origin.x + 6.0, r.origin.y + 8.0, r.size.x - 24.0, 16.0),
            slot.kind.label(),
            if compact { 10.5 } else { 11.5 },
            swatch.label_on_fill.to_draw2d(),
        ));

        let led_center = Vec2::new(r.origin.x + r.size.x - 12.0, r.origin.y + 16.0);
        cmds.push(Draw2dCommand::Circle {
            center: led_center,
            radius: 4.2,
            fill: if slot.bypassed {
                palette.meter.segment_off.to_draw2d()
            } else {
                palette.status.success.to_draw2d()
            },
            stroke: palette.border.strong.to_draw2d(),
            stroke_width: 0.8,
            opacity: 1.0,
        });

        let knob_y = r.origin.y + 54.0;
        let mini_r = if compact { 8.5 } else { 10.0 };
        let start_a = 0.75 * PI;
        let sweep_a = 1.5 * PI;
        for (k, raw_val) in slot.params.iter().copied().enumerate().take(3) {
            let kx = r.origin.x + r.size.x * (0.22 + k as f32 * 0.28);
            let kc = Vec2::new(kx, knob_y);
            let val = raw_val.clamp(0.0, 1.0);
            cmds.push(Draw2dCommand::Circle {
                center: kc,
                radius: mini_r,
                fill: palette.surface.sunken.to_draw2d(),
                stroke: palette.border.strong.to_draw2d(),
                stroke_width: 1.0,
                opacity: card_opacity,
            });
            let ang = start_a + sweep_a * val;
            cmds.push(Draw2dCommand::Line {
                start: kc,
                end: Vec2::new(
                    kc.x + (mini_r - 2.0) * ang.cos(),
                    kc.y + (mini_r - 2.0) * ang.sin(),
                ),
                color: palette.text.primary.to_draw2d(),
                width: 1.6,
                opacity: card_opacity,
            });
        }

        let badge_y = r.origin.y + 76.0;
        cmds.push(Draw2dCommand::text(
            Rect::new(r.origin.x + 6.0, badge_y, r.size.x - 12.0, 14.0),
            match slot.zone {
                PedalZone::PreAmp => "前级",
                PedalZone::PostAmpLoop => "后级",
            },
            9.5,
            palette.text.secondary.to_draw2d(),
        ));

        let switch_center = Vec2::new(r.origin.x + r.size.x * 0.5, r.origin.y + r.size.y - 24.0);
        cmds.push(Draw2dCommand::Circle {
            center: switch_center,
            radius: 12.5,
            fill: palette.surface.sunken.to_draw2d(),
            stroke: palette.border.strong.to_draw2d(),
            stroke_width: 1.8,
            opacity: card_opacity,
        });
        cmds.push(Draw2dCommand::Circle {
            center: switch_center,
            radius: 6.5,
            fill: if slot.bypassed {
                palette.border.subtle.to_draw2d()
            } else {
                swatch.fill.to_draw2d()
            },
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: card_opacity,
        });
    }

    if let Some(drag) = state.drag_state {
        let insert_x = if let Some(target_card) = layouts.get(drag.target_insert_index) {
            target_card.rect.origin.x - 4.0
        } else if let Some(last_card) = layouts.last() {
            last_card.rect.origin.x + last_card.rect.size.x + 4.0
        } else {
            16.0
        };
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(insert_x, 26.0),
            end: Vec2::new(insert_x, h - 10.0),
            color: palette.accent.hover.to_draw2d(),
            width: 3.2,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(insert_x, 26.0),
            radius: 4.5,
            fill: palette.accent.hover.to_draw2d(),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new((insert_x - 36.0).clamp(8.0, w - 92.0), h - 22.0, 84.0, 14.0),
            COPY_LABEL_DRAG_TARGET,
            9.5,
            palette.accent.primary.to_draw2d(),
        ));
    }

    cmds
}

pub fn build_pedalboard_panel(
    state: &AmpPedalboardStudioState,
    metrics: AmpStudioViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let panel_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.pedalboard_canvas_size.x + 16.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(8.0, 6.0, 8.0, 6.0))
        .gap(6.0);

    view.container(KEY_AMP_PEDALBOARD_PANEL, panel_desc, |panel| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        panel.container(amp_studio_key("daw_amp_pedal_header"), header_desc, |row| {
            row.text(
                amp_studio_key("daw_amp_pedal_title"),
                COPY_SECTION_PEDALBOARD,
                TextStyle::sized(13.0),
            );
            row.badge(
                amp_studio_key("daw_amp_pedal_count"),
                BadgeDesc::label(format!(
                    "已载入 {} / {} 槽",
                    state.pedals.len(),
                    MAX_PEDAL_SLOTS
                )),
            );

            if let Some(sel_idx) = state.selected_pedal_index {
                let move_left_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_MOVE_LEFT)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_BTN_MOVE_LEFT);
                row.button_action(
                    KEY_AMP_PEDAL_MOVE_LEFT_BTN,
                    move_left_btn,
                    AmpStudioAction::ReorderPedal {
                        from: sel_idx,
                        to: sel_idx.saturating_sub(1),
                    },
                );

                let move_right_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_MOVE_RIGHT)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_BTN_MOVE_RIGHT);
                row.button_action(
                    KEY_AMP_PEDAL_MOVE_RIGHT_BTN,
                    move_right_btn,
                    AmpStudioAction::ReorderPedal {
                        from: sel_idx,
                        to: (sel_idx + 1).min(state.pedals.len().saturating_sub(1)),
                    },
                );

                let bypass_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_TOGGLE_PEDAL_BYPASS)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_BTN_TOGGLE_PEDAL_BYPASS);
                row.button_action(
                    KEY_AMP_PEDAL_BYPASS_BTN,
                    bypass_btn,
                    AmpStudioAction::TogglePedalBypass(sel_idx),
                );

                let zone_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_TOGGLE_PEDAL_ZONE)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_BTN_TOGGLE_PEDAL_ZONE);
                row.button_action(
                    KEY_AMP_PEDAL_ZONE_BTN,
                    zone_btn,
                    AmpStudioAction::TogglePedalZone(sel_idx),
                );
            }
        });

        let cmds = build_pedalboard_canvas_commands(
            state,
            metrics.pedalboard_canvas_size,
            metrics.compact,
        );
        panel.canvas_draw_list(
            KEY_AMP_PEDALBOARD_CANVAS,
            Some(metrics.pedalboard_canvas_size),
            cmds,
        );
        panel.declare_semantic(
            KEY_AMP_PEDALBOARD_CANVAS,
            Role::Group,
            COPY_ACC_PEDAL_CANVAS,
        );

        if let Some(selected) = state.selected_pedal() {
            let param_bar_desc = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .fill(Token::SURFACE_SUNKEN.raw())
                .padding(Edges::ltrb(8.0, 4.0, 8.0, 4.0))
                .gap(8.0);
            panel.container(
                amp_studio_key("daw_amp_selected_pedal_bar"),
                param_bar_desc,
                |bar| {
                    bar.badge(
                        amp_studio_key("daw_amp_selected_pedal_name"),
                        BadgeDesc::label(format!(
                            "当前单块：{}（{}）",
                            selected.kind.label(),
                            selected.zone.label()
                        )),
                    );
                    let labels = selected.kind.param_labels();
                    for (p_idx, p_label) in labels.iter().copied().enumerate() {
                        let pct = (selected.params[p_idx] * 100.0).round() as i32;
                        bar.text(
                            indexed_amp_key(amp_studio_key("daw_amp_pedal_param_lbl"), p_idx),
                            format!("{p_label} {pct}%"),
                            TextStyle::sized(11.0),
                        );
                        let minus_btn = ButtonDesc::new(Rect::ZERO, "减")
                            .with_variant(ButtonVariant::Subtle)
                            .compact()
                            .with_accessible_name(format!("降低{p_label}"));
                        bar.button_action(
                            indexed_amp_key(KEY_AMP_PEDAL_PARAM_MINUS_BASE, p_idx),
                            minus_btn,
                            AmpStudioAction::AdjustSelectedPedalParam {
                                param_index: p_idx,
                                delta: -0.05,
                            },
                        );
                        let plus_btn = ButtonDesc::new(Rect::ZERO, "加")
                            .with_variant(ButtonVariant::Subtle)
                            .compact()
                            .with_accessible_name(format!("提高{p_label}"));
                        bar.button_action(
                            indexed_amp_key(KEY_AMP_PEDAL_PARAM_PLUS_BASE, p_idx),
                            plus_btn,
                            AmpStudioAction::AdjustSelectedPedalParam {
                                param_index: p_idx,
                                delta: 0.05,
                            },
                        );
                    }
                },
            );
        }
    });
}
