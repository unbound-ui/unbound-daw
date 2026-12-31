use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::restoration_rack_ui::copy;
use crate::views::restoration_rack_ui::state::{
    ModuleCardLayout, RestorationModuleCardVm, RestorationRackLayout, RestorationRackUiState,
    clamp_rect, clamp_unit, clamp_vec,
};
use crate::views::restoration_rack_ui::theme_bridge::RestorationRackTheme;

pub fn push_module_cards_commands(
    state: &RestorationRackUiState,
    theme: &RestorationRackTheme,
    layout: &RestorationRackLayout,
    canvas_w: f32,
    canvas_h: f32,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let rack_rect = clamp_rect(layout.rack_area, canvas_w, canvas_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: rack_rect,
        radii: [8.0; 4],
        fill: theme.panel_bg.to_draw2d(),
        stroke: theme.border_subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(
                rack_rect.origin.x + 10.0,
                rack_rect.origin.y + 6.0,
                (rack_rect.size.x - 20.0).max(60.0),
                18.0,
            ),
            canvas_w,
            canvas_h,
        ),
        copy::SECTION_MODULES,
        12.5,
        theme.text_primary.to_draw2d(),
    ));

    for (idx, module) in state.modules.iter().enumerate() {
        let card_layout = layout.module_cards[idx];
        push_single_module_card(module, &card_layout, theme, canvas_w, canvas_h, cmds);
    }

    cmds.len().saturating_sub(start_len)
}

fn push_single_module_card(
    module: &RestorationModuleCardVm,
    card_layout: &ModuleCardLayout,
    theme: &RestorationRackTheme,
    canvas_w: f32,
    canvas_h: f32,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let card = clamp_rect(card_layout.card, canvas_w, canvas_h);
    let accent = theme.module_accent(module.module_index);
    let card_fill = if module.enabled {
        theme.card_bg.to_draw2d()
    } else {
        theme.canvas_bg.to_draw2d()
    };
    let card_stroke = if module.enabled {
        accent.with_alpha(190).to_draw2d()
    } else {
        theme.border_subtle.to_draw2d()
    };

    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [7.0; 4],
        fill: card_fill,
        stroke: card_stroke,
        stroke_width: if module.enabled { 1.4 } else { 1.0 },
        opacity: 1.0,
    });

    let stripe = clamp_rect(
        Rect::new(
            card.origin.x + 2.0,
            card.origin.y + 2.0,
            (card.size.x - 4.0).max(4.0),
            3.0,
        ),
        canvas_w,
        canvas_h,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: stripe,
        radii: [2.0; 4],
        fill: if module.enabled {
            accent.to_draw2d()
        } else {
            theme.border_subtle.to_draw2d()
        },
        stroke: theme.border_subtle.with_alpha(0).to_draw2d(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let title_w = (card_layout.toggle_btn.origin.x - card.origin.x - 16.0).max(40.0);
    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(card.origin.x + 10.0, card.origin.y + 10.0, title_w, 18.0),
            canvas_w,
            canvas_h,
        ),
        module.title_zh.clone(),
        12.0,
        if module.enabled {
            theme.text_primary.to_draw2d()
        } else {
            theme.text_muted.to_draw2d()
        },
    ));

    let toggle = clamp_rect(card_layout.toggle_btn, canvas_w, canvas_h);
    let toggle_fill = if module.enabled {
        theme.card_active_bg.to_draw2d()
    } else {
        theme.panel_bg.to_draw2d()
    };
    let toggle_stroke = if module.enabled {
        theme.status_enabled.to_draw2d()
    } else {
        theme.border_subtle.to_draw2d()
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: toggle,
        radii: [5.0; 4],
        fill: toggle_fill,
        stroke: toggle_stroke,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(
                toggle.origin.x + 8.0,
                toggle.origin.y + 4.0,
                (toggle.size.x - 12.0).max(12.0),
                14.0,
            ),
            canvas_w,
            canvas_h,
        ),
        if module.enabled {
            copy::STATUS_ENABLED
        } else {
            copy::STATUS_BYPASSED
        },
        10.5,
        if module.enabled {
            theme.text_primary.to_draw2d()
        } else {
            theme.text_secondary.to_draw2d()
        },
    ));

    let activity_rect = clamp_rect(
        Rect::new(
            card.origin.x + 10.0,
            card.origin.y + 30.0,
            (card.size.x - 20.0).max(40.0),
            14.0,
        ),
        canvas_w,
        canvas_h,
    );
    cmds.push(Draw2dCommand::text(
        activity_rect,
        copy::format_activity_count_zh(module.activity_count),
        10.0,
        theme.text_secondary.to_draw2d(),
    ));

    push_param_slider(
        &module.primary_param_label_zh,
        module.primary_param_norm,
        card_layout.primary_slider,
        module.enabled,
        accent,
        theme,
        canvas_w,
        canvas_h,
        cmds,
    );

    push_param_slider(
        &module.secondary_param_label_zh,
        module.secondary_param_norm,
        card_layout.secondary_slider,
        module.enabled,
        accent,
        theme,
        canvas_w,
        canvas_h,
        cmds,
    );

    push_reduction_meter(
        module.live_reduction_db,
        module.enabled,
        card_layout.meter_bar,
        theme,
        canvas_w,
        canvas_h,
        cmds,
    );
}

#[expect(clippy::too_many_arguments)]
fn push_param_slider(
    label_zh: &str,
    value_norm: f32,
    slider_rect: Rect,
    enabled: bool,
    accent: crate::views::studio_theme::palette::Rgba8,
    theme: &RestorationRackTheme,
    canvas_w: f32,
    canvas_h: f32,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let norm = clamp_unit(value_norm);
    let track = clamp_rect(
        Rect::new(
            slider_rect.origin.x,
            slider_rect.origin.y + 4.0,
            slider_rect.size.x,
            5.0,
        ),
        canvas_w,
        canvas_h,
    );
    let label_y = (slider_rect.origin.y - 13.0).max(0.0);
    let half_w = (slider_rect.size.x * 0.55).max(28.0);
    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(slider_rect.origin.x, label_y, half_w, 13.0),
            canvas_w,
            canvas_h,
        ),
        label_zh,
        10.0,
        theme.text_secondary.to_draw2d(),
    ));
    let val_w = (slider_rect.size.x - half_w).max(24.0);
    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(slider_rect.origin.x + half_w, label_y, val_w, 13.0),
            canvas_w,
            canvas_h,
        ),
        copy::format_norm_percent_zh(norm),
        10.0,
        theme.text_primary.to_draw2d(),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: track,
        radii: [2.5; 4],
        fill: theme.track_bg.to_draw2d(),
        stroke: theme.border_subtle.to_draw2d(),
        stroke_width: 0.8,
        opacity: 1.0,
    });

    let fill_w = (track.size.x * norm).max(2.0).min(track.size.x);
    let fill_rect = clamp_rect(
        Rect::new(track.origin.x, track.origin.y, fill_w, track.size.y),
        canvas_w,
        canvas_h,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: fill_rect,
        radii: [2.5; 4],
        fill: if enabled {
            accent.to_draw2d()
        } else {
            theme.status_bypassed.to_draw2d()
        },
        stroke: theme.border_subtle.with_alpha(0).to_draw2d(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let thumb_center = clamp_vec(
        Vec2::new(
            track.origin.x + track.size.x * norm,
            track.origin.y + track.size.y * 0.5,
        ),
        canvas_w,
        canvas_h,
    );
    cmds.push(Draw2dCommand::Circle {
        center: thumb_center,
        radius: 4.5,
        fill: if enabled {
            theme.text_primary.to_draw2d()
        } else {
            theme.text_muted.to_draw2d()
        },
        stroke: if enabled {
            accent.to_draw2d()
        } else {
            theme.border_subtle.to_draw2d()
        },
        stroke_width: 1.2,
        opacity: 1.0,
    });
}

fn push_reduction_meter(
    reduction_db: f32,
    enabled: bool,
    meter_rect: Rect,
    theme: &RestorationRackTheme,
    canvas_w: f32,
    canvas_h: f32,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let safe_db = if enabled && reduction_db.is_finite() {
        reduction_db.abs().clamp(0.0, 24.0)
    } else {
        0.0
    };
    let ratio = (safe_db / 24.0).clamp(0.0, 1.0);
    let label_y = (meter_rect.origin.y - 13.0).max(0.0);
    let left_w = (meter_rect.size.x * 0.5).max(32.0);
    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(meter_rect.origin.x, label_y, left_w, 13.0),
            canvas_w,
            canvas_h,
        ),
        copy::LABEL_GAIN_REDUCTION,
        10.0,
        theme.text_secondary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(
                meter_rect.origin.x + left_w,
                label_y,
                (meter_rect.size.x - left_w).max(32.0),
                13.0,
            ),
            canvas_w,
            canvas_h,
        ),
        copy::format_reduction_db(safe_db),
        10.0,
        if enabled {
            theme.text_primary.to_draw2d()
        } else {
            theme.text_muted.to_draw2d()
        },
    ));

    let bar = clamp_rect(meter_rect, canvas_w, canvas_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bar,
        radii: [3.0; 4],
        fill: theme.track_bg.to_draw2d(),
        stroke: theme.border_subtle.to_draw2d(),
        stroke_width: 0.8,
        opacity: 1.0,
    });

    if ratio > 0.01 {
        let fill_w = (bar.size.x * ratio).max(2.0).min(bar.size.x);
        let fill_rect = clamp_rect(
            Rect::new(bar.origin.x, bar.origin.y, fill_w, bar.size.y),
            canvas_w,
            canvas_h,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: fill_rect,
            radii: [3.0; 4],
            fill: theme.reduction_meter_color(safe_db).to_draw2d(),
            stroke: theme.border_subtle.with_alpha(0).to_draw2d(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    for tick_idx in 1..=3 {
        let frac = tick_idx as f32 * 0.25;
        let tx = bar.origin.x + bar.size.x * frac;
        cmds.push(Draw2dCommand::Line {
            start: clamp_vec(Vec2::new(tx, bar.origin.y), canvas_w, canvas_h),
            end: clamp_vec(Vec2::new(tx, bar.origin.y + bar.size.y), canvas_w, canvas_h),
            color: theme.border_subtle.with_alpha(130).to_draw2d(),
            width: 1.0,
            opacity: 1.0,
        });
    }
}
