use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::cabin_seat_stage_ui::copy::{
    COPY_CHANNEL_MATRIX_TITLE, COPY_FRONT_DIRECTION, COPY_INSPECTOR_TITLE,
    COPY_ISOLATION_SECTION_TITLE, COPY_NO_CHANNEL_SELECTED, COPY_POLARITY_INVERTED,
    COPY_POLARITY_NORMAL, COPY_REAR_DIRECTION, COPY_STAGE_TITLE, COPY_STATE_DISABLED,
    COPY_STATE_ENABLED, COPY_STATUS_HINT, COPY_ZONE_MUTED, UI_COPY_CATALOG, format_budget_readout,
    format_counts_summary, format_delay_ms, format_isolation_db, format_speaker_index,
    format_theme_label, format_trim_db,
};
use crate::views::cabin_seat_stage_ui::state::{
    CABIN_SEAT_STAGE_DRAW2D_BUDGET, CabinSeatStageRenderStats, CabinSeatStageViewState,
    CabinStageSpeakerNodeVm, CabinStageZoneVm, MAX_VIEW_SPEAKERS, MAX_VIEW_ZONES, clamp_norm,
    isolation_db_to_ratio, trim_db_to_ratio,
};
use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

fn safe_extent(value: f32, fallback: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value.max(120.0)
    } else {
        fallback
    }
}

pub fn build_cabin_seat_stage_commands(
    state: &CabinSeatStageViewState,
    theme_id: DawThemeId,
    viewport_w: f32,
    viewport_h: f32,
) -> Vec<Draw2dCommand> {
    let tokens = StudioThemeTokens::for_theme(theme_id);
    let width = safe_extent(viewport_w, 960.0);
    let height = safe_extent(viewport_h, 640.0);
    let mut cmds = Vec::with_capacity(384);

    let transparent = Draw2dColor::Token(Token::NONE);
    let bg_canvas = Draw2dColor::Token(Token::SURFACE_SUNKEN);
    let bg_panel = Draw2dColor::Token(Token::SURFACE);
    let bg_card = Draw2dColor::Token(Token::SURFACE_RAISED);
    let bg_header = Draw2dColor::Token(Token::HEADER_BG);
    let fg_primary = Draw2dColor::Token(Token::ON_SURFACE);
    let fg_secondary = Draw2dColor::Token(Token::SECONDARY);
    let fg_disabled = Draw2dColor::Token(Token::DISABLED);
    let fg_on_primary = Draw2dColor::Token(Token::ON_PRIMARY);
    let accent = Draw2dColor::Token(Token::PRIMARY);
    let accent_soft = Draw2dColor::Token(Token::ACCENT_SOFT);
    let selection = Draw2dColor::Token(Token::SELECTION);
    let outline = Draw2dColor::Token(Token::OUTLINE);
    let outline_strong = Draw2dColor::Token(Token::OUTLINE_STRONG);
    let divider = Draw2dColor::Token(Token::DIVIDER);
    let grid = Draw2dColor::Token(Token::GRID);
    let success = Draw2dColor::Token(Token::SUCCESS);
    let success_soft = Draw2dColor::Token(Token::SUCCESS_SOFT);
    let warning = Draw2dColor::Token(Token::WARNING);
    let warning_soft = Draw2dColor::Token(Token::WARNING_SOFT);
    let error = Draw2dColor::Token(Token::ERROR);

    let pad = 12.0;
    let header_h = 54.0;
    let footer_h = 28.0;
    let body_y = pad + header_h + 8.0;
    let body_h = (height - body_y - footer_h - pad - 8.0).max(160.0);
    let inner_w = (width - pad * 2.0).max(200.0);
    let stage_w = (inner_w * 0.44).max(160.0);
    let right_x = pad + stage_w + 10.0;
    let right_w = (inner_w - stage_w - 10.0).max(160.0);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, width, height),
        radii: [0.0; 4],
        fill: bg_canvas,
        stroke: transparent,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let header_rect = Rect::new(pad, pad, inner_w, header_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: header_rect,
        radii: [8.0; 4],
        fill: bg_header,
        stroke: outline,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(pad + 12.0, pad + 8.0, (inner_w * 0.46).max(120.0), 18.0),
        UI_COPY_CATALOG.panel_title,
        14.0,
        fg_primary,
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(pad + 12.0, pad + 29.0, (inner_w * 0.48).max(140.0), 16.0),
        state.vehicle_profile_name.clone(),
        10.5,
        fg_secondary,
    ));

    let badge_w = 112.0;
    let align_btn_w = 136.0;
    let theme_badge_w = 96.0;
    let align_btn_rect = Rect::new(
        header_rect.origin.x + header_rect.size.x - align_btn_w - 12.0,
        header_rect.origin.y + 12.0,
        align_btn_w,
        30.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: align_btn_rect,
        radii: [6.0; 4],
        fill: accent,
        stroke: outline_strong,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            align_btn_rect.origin.x + 8.0,
            align_btn_rect.origin.y + 7.0,
            align_btn_rect.size.x - 16.0,
            16.0,
        ),
        UI_COPY_CATALOG.auto_align_action,
        10.5,
        fg_on_primary,
    ));

    let focus_badge_rect = Rect::new(
        align_btn_rect.origin.x - badge_w - 8.0,
        header_rect.origin.y + 13.0,
        badge_w,
        28.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: focus_badge_rect,
        radii: [6.0; 4],
        fill: selection,
        stroke: accent,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            focus_badge_rect.origin.x + 8.0,
            focus_badge_rect.origin.y + 7.0,
            focus_badge_rect.size.x - 16.0,
            14.0,
        ),
        state.focus_mode_label.clone(),
        10.0,
        fg_primary,
    ));

    let theme_label = format_theme_label(tokens.id.is_dark(), tokens.id.is_high_contrast());
    let theme_badge_rect = Rect::new(
        focus_badge_rect.origin.x - theme_badge_w - 8.0,
        header_rect.origin.y + 13.0,
        theme_badge_w,
        28.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: theme_badge_rect,
        radii: [6.0; 4],
        fill: bg_card,
        stroke: outline,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            theme_badge_rect.origin.x + 8.0,
            theme_badge_rect.origin.y + 7.0,
            theme_badge_rect.size.x - 16.0,
            14.0,
        ),
        theme_label,
        10.0,
        fg_secondary,
    ));

    let stage_rect = Rect::new(pad, body_y, stage_w, body_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: stage_rect,
        radii: [8.0; 4],
        fill: bg_panel,
        stroke: outline,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            stage_rect.origin.x + 12.0,
            stage_rect.origin.y + 8.0,
            200.0,
            16.0,
        ),
        COPY_STAGE_TITLE,
        11.5,
        fg_primary,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            stage_rect.origin.x + stage_rect.size.x - 74.0,
            stage_rect.origin.y + 8.0,
            64.0,
            16.0,
        ),
        COPY_FRONT_DIRECTION,
        9.5,
        fg_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            stage_rect.origin.x + stage_rect.size.x * 0.5 - 28.0,
            stage_rect.origin.y + stage_rect.size.y - 20.0,
            60.0,
            14.0,
        ),
        COPY_REAR_DIRECTION,
        9.5,
        fg_secondary,
    ));

    let chassis_margin_x = 26.0;
    let chassis_top = stage_rect.origin.y + 30.0;
    let chassis_h = (stage_rect.size.y - 54.0).max(120.0);
    let chassis_w = (stage_rect.size.x - chassis_margin_x * 2.0).max(100.0);
    let chassis_rect = Rect::new(
        stage_rect.origin.x + chassis_margin_x,
        chassis_top,
        chassis_w,
        chassis_h,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: chassis_rect,
        radii: [40.0, 40.0, 26.0, 26.0],
        fill: bg_card,
        stroke: outline_strong,
        stroke_width: 1.5,
        opacity: 1.0,
    });

    let inner_chassis = Rect::new(
        chassis_rect.origin.x + 12.0,
        chassis_rect.origin.y + 22.0,
        (chassis_rect.size.x - 24.0).max(60.0),
        (chassis_rect.size.y - 42.0).max(60.0),
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: inner_chassis,
        radii: [26.0, 26.0, 18.0, 18.0],
        fill: bg_canvas,
        stroke: outline,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(
            inner_chassis.origin.x + inner_chassis.size.x * 0.5,
            inner_chassis.origin.y + 6.0,
        ),
        end: Vec2::new(
            inner_chassis.origin.x + inner_chassis.size.x * 0.5,
            inner_chassis.origin.y + inner_chassis.size.y - 6.0,
        ),
        color: grid,
        width: 1.0,
        opacity: 0.7,
    });
    for row_frac in [0.30_f32, 0.58_f32, 0.84_f32] {
        let gy = inner_chassis.origin.y + inner_chassis.size.y * row_frac;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(inner_chassis.origin.x + 8.0, gy),
            end: Vec2::new(inner_chassis.origin.x + inner_chassis.size.x - 8.0, gy),
            color: grid,
            width: 1.0,
            opacity: 0.55,
        });
    }

    let zones_slice = &state.zones[..state.zones.len().min(MAX_VIEW_ZONES)];
    let speakers_slice = &state.speakers[..state.speakers.len().min(MAX_VIEW_SPEAKERS)];

    if let Some(selected) = state.selected_speaker() {
        let sx = inner_chassis.origin.x + clamp_norm(selected.norm_x) * inner_chassis.size.x;
        let sy = inner_chassis.origin.y + clamp_norm(selected.norm_y) * inner_chassis.size.y;
        for zone in zones_slice {
            let zx = inner_chassis.origin.x + clamp_norm(zone.norm_x) * inner_chassis.size.x;
            let zy = inner_chassis.origin.y + clamp_norm(zone.norm_y) * inner_chassis.size.y;
            let ray_color = if zone.is_selected { accent } else { divider };
            let ray_width = if zone.is_selected { 1.6 } else { 0.8 };
            let ray_opacity = if zone.is_selected { 0.9 } else { 0.5 };
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(sx, sy),
                end: Vec2::new(zx, zy),
                color: ray_color,
                width: ray_width,
                opacity: ray_opacity,
            });
        }
    }

    for zone in zones_slice {
        push_seat_zone(
            zone,
            inner_chassis,
            &mut cmds,
            accent,
            accent_soft,
            bg_panel,
            outline,
            fg_primary,
            fg_secondary,
            warning,
            warning_soft,
        );
    }

    for speaker in speakers_slice {
        let is_selected = state.selected_channel == Some(speaker.channel_index);
        push_speaker_node(
            speaker,
            is_selected,
            inner_chassis,
            &mut cmds,
            accent,
            success,
            warning,
            fg_disabled,
            outline_strong,
            fg_on_primary,
            fg_primary,
            transparent,
        );
    }

    let inspector_h = 104.0;
    let isolation_h = 122.0;
    let matrix_y = body_y + inspector_h + 8.0;
    let matrix_h = (body_h - inspector_h - isolation_h - 16.0).max(120.0);
    let isolation_y = matrix_y + matrix_h + 8.0;

    push_inspector_panel(
        Rect::new(right_x, body_y, right_w, inspector_h),
        state,
        &mut cmds,
        bg_panel,
        bg_card,
        outline,
        accent,
        success_soft,
        warning_soft,
        fg_primary,
        fg_secondary,
        fg_disabled,
        success,
        warning,
        error,
        transparent,
    );

    push_channel_matrix(
        Rect::new(right_x, matrix_y, right_w, matrix_h),
        speakers_slice,
        state.selected_channel,
        &mut cmds,
        bg_panel,
        bg_card,
        selection,
        outline,
        accent,
        success,
        warning,
        fg_primary,
        fg_secondary,
        fg_disabled,
        transparent,
    );

    push_isolation_panel(
        Rect::new(right_x, isolation_y, right_w, isolation_h),
        zones_slice,
        &mut cmds,
        bg_panel,
        bg_card,
        outline,
        accent,
        success,
        warning,
        fg_primary,
        fg_secondary,
        transparent,
    );

    let footer_rect = Rect::new(pad, height - pad - footer_h, inner_w, footer_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: footer_rect,
        radii: [6.0; 4],
        fill: bg_header,
        stroke: outline,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            footer_rect.origin.x + 10.0,
            footer_rect.origin.y + 7.0,
            (footer_rect.size.x * 0.56).max(140.0),
            14.0,
        ),
        COPY_STATUS_HINT,
        9.5,
        fg_secondary,
    ));
    let counts = format_counts_summary(zones_slice.len(), speakers_slice.len());
    cmds.push(Draw2dCommand::text(
        Rect::new(
            footer_rect.origin.x + footer_rect.size.x - 260.0,
            footer_rect.origin.y + 7.0,
            140.0,
            14.0,
        ),
        counts,
        9.5,
        fg_primary,
    ));
    let budget_text = format_budget_readout(cmds.len() + 1, CABIN_SEAT_STAGE_DRAW2D_BUDGET);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            footer_rect.origin.x + footer_rect.size.x - 114.0,
            footer_rect.origin.y + 7.0,
            106.0,
            14.0,
        ),
        budget_text,
        9.5,
        accent,
    ));

    cmds
}

#[allow(clippy::too_many_arguments)]
fn push_seat_zone(
    zone: &CabinStageZoneVm,
    inner_chassis: Rect,
    cmds: &mut Vec<Draw2dCommand>,
    accent: Draw2dColor,
    accent_soft: Draw2dColor,
    bg_panel: Draw2dColor,
    outline: Draw2dColor,
    fg_primary: Draw2dColor,
    fg_secondary: Draw2dColor,
    warning: Draw2dColor,
    warning_soft: Draw2dColor,
) {
    let cx = inner_chassis.origin.x + clamp_norm(zone.norm_x) * inner_chassis.size.x;
    let cy = inner_chassis.origin.y + clamp_norm(zone.norm_y) * inner_chassis.size.y;
    let seat_w = (inner_chassis.size.x * 0.24).clamp(44.0, 74.0);
    let seat_h = (inner_chassis.size.y * 0.14).clamp(40.0, 62.0);
    let seat_rect = Rect::new(cx - seat_w * 0.5, cy - seat_h * 0.5, seat_w, seat_h);

    let seat_fill = if zone.is_muted {
        warning_soft
    } else if zone.is_selected {
        accent_soft
    } else {
        bg_panel
    };
    let seat_stroke = if zone.is_muted {
        warning
    } else if zone.is_selected {
        accent
    } else {
        outline
    };

    cmds.push(Draw2dCommand::RoundedRect {
        rect: seat_rect,
        radii: [8.0; 4],
        fill: seat_fill,
        stroke: seat_stroke,
        stroke_width: if zone.is_selected { 1.8 } else { 1.0 },
        opacity: 1.0,
    });

    let headrest_w = (seat_w * 0.48).max(18.0);
    let headrest_rect = Rect::new(
        cx - headrest_w * 0.5,
        seat_rect.origin.y - 6.0,
        headrest_w,
        10.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: headrest_rect,
        radii: [4.0; 4],
        fill: seat_fill,
        stroke: seat_stroke,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            seat_rect.origin.x + 4.0,
            seat_rect.origin.y + 8.0,
            seat_w - 8.0,
            14.0,
        ),
        zone.zone_label.clone(),
        10.0,
        fg_primary,
    ));

    let sub_text = if zone.is_muted {
        COPY_ZONE_MUTED.to_string()
    } else {
        format_isolation_db(zone.isolation_db)
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(
            seat_rect.origin.x + 4.0,
            seat_rect.origin.y + 24.0,
            seat_w - 8.0,
            12.0,
        ),
        sub_text,
        8.5,
        if zone.is_muted { warning } else { fg_secondary },
    ));
}

#[allow(clippy::too_many_arguments)]
fn push_speaker_node(
    speaker: &CabinStageSpeakerNodeVm,
    is_selected: bool,
    inner_chassis: Rect,
    cmds: &mut Vec<Draw2dCommand>,
    accent: Draw2dColor,
    success: Draw2dColor,
    warning: Draw2dColor,
    fg_disabled: Draw2dColor,
    outline_strong: Draw2dColor,
    fg_on_primary: Draw2dColor,
    fg_primary: Draw2dColor,
    transparent: Draw2dColor,
) {
    let cx = inner_chassis.origin.x + clamp_norm(speaker.norm_x) * inner_chassis.size.x;
    let cy = inner_chassis.origin.y + clamp_norm(speaker.norm_y) * inner_chassis.size.y;
    let radius = if is_selected { 10.5 } else { 8.5 };

    if is_selected {
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cx, cy),
            radius: radius + 4.5,
            fill: transparent,
            stroke: accent,
            stroke_width: 1.6,
            opacity: 0.9,
        });
    }

    let fill = if !speaker.enabled {
        fg_disabled
    } else if is_selected {
        accent
    } else {
        success
    };
    let stroke = if speaker.polarity_inverted {
        warning
    } else {
        outline_strong
    };

    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(cx, cy),
        radius,
        fill,
        stroke,
        stroke_width: if speaker.polarity_inverted { 2.0 } else { 1.0 },
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(cx - 7.0, cy - 5.5, 16.0, 11.0),
        format_speaker_index(speaker.channel_index),
        8.0,
        if is_selected {
            fg_on_primary
        } else {
            fg_primary
        },
    ));
}

#[allow(clippy::too_many_arguments)]
fn push_inspector_panel(
    rect: Rect,
    state: &CabinSeatStageViewState,
    cmds: &mut Vec<Draw2dCommand>,
    bg_panel: Draw2dColor,
    bg_card: Draw2dColor,
    outline: Draw2dColor,
    accent: Draw2dColor,
    success_soft: Draw2dColor,
    warning_soft: Draw2dColor,
    fg_primary: Draw2dColor,
    fg_secondary: Draw2dColor,
    fg_disabled: Draw2dColor,
    success: Draw2dColor,
    warning: Draw2dColor,
    error: Draw2dColor,
    transparent: Draw2dColor,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: bg_panel,
        stroke: outline,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 8.0, 200.0, 16.0),
        COPY_INSPECTOR_TITLE,
        11.5,
        fg_primary,
    ));

    if let Some(sp) = state.selected_speaker() {
        let title = format!(
            "通道 {} · {}",
            format_speaker_index(sp.channel_index),
            sp.label
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 12.0,
                rect.origin.y + 28.0,
                rect.size.x * 0.56,
                16.0,
            ),
            title,
            11.0,
            accent,
        ));

        let pill_rect = Rect::new(
            rect.origin.x + rect.size.x - 140.0,
            rect.origin.y + 25.0,
            58.0,
            20.0,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: pill_rect,
            radii: [4.0; 4],
            fill: if sp.polarity_inverted {
                warning_soft
            } else {
                success_soft
            },
            stroke: if sp.polarity_inverted {
                warning
            } else {
                success
            },
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                pill_rect.origin.x + 14.0,
                pill_rect.origin.y + 3.0,
                36.0,
                14.0,
            ),
            if sp.polarity_inverted {
                COPY_POLARITY_INVERTED
            } else {
                COPY_POLARITY_NORMAL
            },
            9.5,
            if sp.polarity_inverted {
                warning
            } else {
                success
            },
        ));

        let en_rect = Rect::new(
            rect.origin.x + rect.size.x - 74.0,
            rect.origin.y + 25.0,
            62.0,
            20.0,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: en_rect,
            radii: [4.0; 4],
            fill: bg_card,
            stroke: if sp.enabled { success } else { error },
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(en_rect.origin.x + 16.0, en_rect.origin.y + 3.0, 36.0, 14.0),
            if sp.enabled {
                COPY_STATE_ENABLED
            } else {
                COPY_STATE_DISABLED
            },
            9.5,
            if sp.enabled { success } else { error },
        ));

        let metric_w = (rect.size.x - 36.0) * 0.5;
        let delay_y = rect.origin.y + 52.0;
        cmds.push(Draw2dCommand::text(
            Rect::new(rect.origin.x + 12.0, delay_y, metric_w, 14.0),
            format!(
                "{}: {}",
                UI_COPY_CATALOG.speaker_delay_label,
                format_delay_ms(sp.auto_delay_ms)
            ),
            10.0,
            fg_secondary,
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(rect.origin.x + 24.0 + metric_w, delay_y, metric_w, 14.0),
            format!(
                "{}: {}",
                UI_COPY_CATALOG.speaker_trim_label,
                format_trim_db(sp.trim_db)
            ),
            10.0,
            fg_secondary,
        ));

        let bar_rect = Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y + 74.0,
            rect.size.x - 24.0,
            14.0,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: bar_rect,
            radii: [4.0; 4],
            fill: bg_card,
            stroke: outline,
            stroke_width: 1.0,
            opacity: 1.0,
        });
        let ratio = trim_db_to_ratio(sp.trim_db);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                bar_rect.origin.x + 1.0,
                bar_rect.origin.y + 1.0,
                ((bar_rect.size.x - 2.0) * ratio).max(2.0),
                bar_rect.size.y - 2.0,
            ),
            radii: [3.0; 4],
            fill: accent,
            stroke: transparent,
            stroke_width: 0.0,
            opacity: 1.0,
        });
    } else {
        cmds.push(Draw2dCommand::text(
            Rect::new(rect.origin.x + 12.0, rect.origin.y + 42.0, 200.0, 16.0),
            COPY_NO_CHANNEL_SELECTED,
            11.0,
            fg_disabled,
        ));
    }
}

#[allow(clippy::too_many_arguments)]
fn push_channel_matrix(
    rect: Rect,
    speakers: &[CabinStageSpeakerNodeVm],
    selected_channel: Option<u8>,
    cmds: &mut Vec<Draw2dCommand>,
    bg_panel: Draw2dColor,
    bg_card: Draw2dColor,
    selection: Draw2dColor,
    outline: Draw2dColor,
    accent: Draw2dColor,
    success: Draw2dColor,
    warning: Draw2dColor,
    fg_primary: Draw2dColor,
    fg_secondary: Draw2dColor,
    fg_disabled: Draw2dColor,
    transparent: Draw2dColor,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: bg_panel,
        stroke: outline,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 8.0, 220.0, 16.0),
        COPY_CHANNEL_MATRIX_TITLE,
        11.5,
        fg_primary,
    ));

    let cols = 2_usize;
    let rows = (speakers.len().max(1)).div_ceil(cols);
    let inner_x = rect.origin.x + 10.0;
    let inner_y = rect.origin.y + 30.0;
    let cell_gap_x = 10.0;
    let cell_w = ((rect.size.x - 20.0 - cell_gap_x) / cols as f32).max(60.0);
    let avail_h = (rect.size.y - 38.0).max(40.0);
    let row_h = (avail_h / rows.max(1) as f32).clamp(16.0, 28.0);

    for (idx, speaker) in speakers.iter().enumerate() {
        let col = idx / rows;
        let row = idx % rows;
        let cx = inner_x + col as f32 * (cell_w + cell_gap_x);
        let cy = inner_y + row as f32 * row_h;
        let is_selected = selected_channel == Some(speaker.channel_index);

        let row_rect = Rect::new(cx, cy + 1.0, cell_w, row_h - 3.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: row_rect,
            radii: [4.0; 4],
            fill: if is_selected { selection } else { bg_card },
            stroke: if is_selected { accent } else { transparent },
            stroke_width: if is_selected { 1.0 } else { 0.0 },
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(row_rect.origin.x + 5.0, row_rect.origin.y + 3.0, 20.0, 12.0),
            format_speaker_index(speaker.channel_index),
            9.0,
            if speaker.enabled {
                fg_primary
            } else {
                fg_disabled
            },
        ));

        let dot_color = if speaker.polarity_inverted {
            warning
        } else if speaker.enabled {
            success
        } else {
            fg_disabled
        };
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(
                row_rect.origin.x + 28.0,
                row_rect.origin.y + row_rect.size.y * 0.5,
            ),
            radius: 3.0,
            fill: dot_color,
            stroke: transparent,
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let bar_x = row_rect.origin.x + 36.0;
        let bar_w = (row_rect.size.x - 86.0).max(20.0);
        let bar_rect = Rect::new(
            bar_x,
            row_rect.origin.y + (row_rect.size.y - 6.0) * 0.5,
            bar_w,
            6.0,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: bar_rect,
            radii: [3.0; 4],
            fill: bg_panel,
            stroke: transparent,
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let fill_ratio = trim_db_to_ratio(speaker.trim_db);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                bar_rect.origin.x,
                bar_rect.origin.y,
                (bar_rect.size.x * fill_ratio).max(2.0),
                6.0,
            ),
            radii: [3.0; 4],
            fill: if is_selected { accent } else { success },
            stroke: transparent,
            stroke_width: 0.0,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(
                row_rect.origin.x + row_rect.size.x - 46.0,
                row_rect.origin.y + 3.0,
                42.0,
                12.0,
            ),
            format!("{:.1}ms", speaker.auto_delay_ms),
            8.5,
            fg_secondary,
        ));
    }
}

#[allow(clippy::too_many_arguments)]
fn push_isolation_panel(
    rect: Rect,
    zones: &[CabinStageZoneVm],
    cmds: &mut Vec<Draw2dCommand>,
    bg_panel: Draw2dColor,
    bg_card: Draw2dColor,
    outline: Draw2dColor,
    accent: Draw2dColor,
    success: Draw2dColor,
    warning: Draw2dColor,
    fg_primary: Draw2dColor,
    fg_secondary: Draw2dColor,
    transparent: Draw2dColor,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: bg_panel,
        stroke: outline,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 8.0, 220.0, 16.0),
        COPY_ISOLATION_SECTION_TITLE,
        11.5,
        fg_primary,
    ));

    let count = zones.len().max(1);
    let inner_y = rect.origin.y + 30.0;
    let avail_h = (rect.size.y - 38.0).max(24.0);
    let row_h = (avail_h / count as f32).clamp(11.0, 18.0);
    let bar_x = rect.origin.x + 56.0;
    let bar_w = (rect.size.x - 134.0).max(40.0);

    for (idx, zone) in zones.iter().enumerate() {
        let ry = inner_y + idx as f32 * row_h;
        cmds.push(Draw2dCommand::text(
            Rect::new(rect.origin.x + 12.0, ry, 42.0, 12.0),
            zone.zone_label.clone(),
            9.0,
            if zone.is_selected { accent } else { fg_primary },
        ));
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bar_x, ry + 2.0, bar_w, (row_h - 5.0).max(5.0)),
            radii: [3.0; 4],
            fill: bg_card,
            stroke: transparent,
            stroke_width: 0.0,
            opacity: 1.0,
        });
        let ratio = isolation_db_to_ratio(zone.isolation_db);
        let fill_color = if zone.is_muted {
            warning
        } else if zone.is_selected {
            accent
        } else {
            success
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                bar_x,
                ry + 2.0,
                (bar_w * ratio).max(2.0),
                (row_h - 5.0).max(5.0),
            ),
            radii: [3.0; 4],
            fill: fill_color,
            stroke: transparent,
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(rect.origin.x + rect.size.x - 72.0, ry, 60.0, 12.0),
            if zone.is_muted {
                COPY_ZONE_MUTED.to_string()
            } else {
                format_isolation_db(zone.isolation_db)
            },
            9.0,
            fg_secondary,
        ));
    }
}

pub fn render_cabin_seat_stage_primitives(
    state: &CabinSeatStageViewState,
    theme_id: DawThemeId,
    viewport_w: f32,
    viewport_h: f32,
) -> CabinSeatStageRenderStats {
    let cmds = build_cabin_seat_stage_commands(state, theme_id, viewport_w, viewport_h);
    let primitive_count = cmds.len();
    CabinSeatStageRenderStats {
        primitive_count,
        within_budget: primitive_count <= CABIN_SEAT_STAGE_DRAW2D_BUDGET,
    }
}
