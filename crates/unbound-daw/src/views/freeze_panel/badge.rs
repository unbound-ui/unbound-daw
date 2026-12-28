use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, TextStyle, ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::freeze_panel::copy::{
    COPY_BADGE_FROZEN, COPY_BADGE_FROZEN_READONLY, COPY_BADGE_RECOMMEND_FREEZE,
    COPY_BADGE_RECOMMEND_HINT, COPY_BTN_DISMISS, COPY_BTN_FREEZE, COPY_BTN_UNFREEZE,
    COPY_BTN_UNFREEZE_NOW, COPY_WRITE_GUARD_PRIMARY, COPY_WRITE_GUARD_SECONDARY,
    format_cpu_saving_badge, format_frozen_duration,
};
use crate::views::freeze_panel::types::{
    FreezeBadgeProps, FreezePanelAction, FrozenLockBannerProps, KEY_FREEZE_BADGE_ROOT,
    KEY_FREEZE_LOCK_BANNER, KEY_FREEZE_LOCK_DISMISS_BTN, KEY_FREEZE_LOCK_UNFREEZE_BTN,
    KEY_FREEZE_OVERLAY_CANVAS, track_scoped_key,
};
use crate::views::tracks::is_dark_theme;

pub fn frozen_overlay_fill_color(is_dark: bool) -> Draw2dColor {
    if is_dark {
        Draw2dColor::Rgba([56, 189, 248, 42])
    } else {
        Draw2dColor::Rgba([2, 132, 199, 28])
    }
}

pub fn frozen_overlay_stroke_color(is_dark: bool) -> Draw2dColor {
    if is_dark {
        Draw2dColor::Rgba([125, 211, 252, 210])
    } else {
        Draw2dColor::Rgba([3, 105, 161, 210])
    }
}

pub fn build_frozen_waveform_overlay_commands(
    width: f32,
    height: f32,
    is_dark: bool,
) -> Vec<Draw2dCommand> {
    let w = if width.is_finite() {
        width.max(32.0)
    } else {
        320.0
    };
    let h = if height.is_finite() {
        height.max(20.0)
    } else {
        64.0
    };
    let mut cmds = Vec::with_capacity(16);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [4.0; 4],
        fill: frozen_overlay_fill_color(is_dark),
        stroke: frozen_overlay_stroke_color(is_dark),
        stroke_width: 1.5,
        opacity: 1.0,
    });

    let hatch_color = if is_dark {
        Draw2dColor::Rgba([125, 211, 252, 64])
    } else {
        Draw2dColor::Rgba([3, 105, 161, 48])
    };
    let step = 24.0_f32;
    let mut x = -h;
    let mut hatch_count = 0usize;
    while x < w && hatch_count < 48 {
        let x0 = x.max(2.0);
        let y0 = (x0 - x).clamp(2.0, h - 2.0);
        let x1 = (x + h).min(w - 2.0);
        let y1 = (x1 - x).clamp(2.0, h - 2.0);
        if x1 > x0 + 1.0 && y1 > y0 + 1.0 {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(x0, y0),
                end: Vec2::new(x1, y1),
                color: hatch_color,
                width: 1.0,
                opacity: 0.75,
            });
            hatch_count += 1;
        }
        x += step;
    }

    let pill_w = 96.0_f32.min((w - 12.0).max(24.0));
    let pill_x = (w - pill_w - 6.0).max(4.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(pill_x, 4.0, pill_w, 16.0),
        radii: [8.0; 4],
        fill: if is_dark {
            Draw2dColor::Rgba([14, 116, 144, 224])
        } else {
            Draw2dColor::Rgba([224, 242, 254, 240])
        },
        stroke: frozen_overlay_stroke_color(is_dark),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds
}

pub fn build_freeze_status_badge(props: &FreezeBadgeProps, view: &mut ViewBuilder<'_>) {
    let is_dark = is_dark_theme(props.theme);
    let root_key = track_scoped_key(KEY_FREEZE_BADGE_ROOT, props.track_id);
    let fill_token = if props.snapshot.is_frozen {
        if is_dark {
            Token::PRIMARY_SOFT
        } else {
            Token::SURFACE_RAISED
        }
    } else if props.snapshot.freeze_recommended {
        if is_dark {
            Token::WARNING_SOFT
        } else {
            Token::SURFACE_RAISED
        }
    } else {
        Token::SURFACE_SUNKEN
    };

    let row_desc = RawNodeDesc::container()
        .row()
        .padding(Edges::ltrb(6.0, 3.0, 6.0, 3.0))
        .fill(fill_token.raw())
        .gap(5.0);

    view.container(root_key, row_desc, |row| {
        let toggle_key = track_scoped_key(ui_key!("daw_freeze_toggle_btn"), props.track_id);
        if props.snapshot.is_frozen {
            let unfreeze_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_UNFREEZE)
                .with_variant(ButtonVariant::Primary)
                .compact()
                .with_accessible_name(format!("解冻音轨 {}", props.track_name));
            row.button_action(
                toggle_key,
                unfreeze_btn,
                FreezePanelAction::UnfreezeTrack {
                    track_id: props.track_id,
                },
            );
            row.badge(
                track_scoped_key(ui_key!("daw_freeze_locked_badge"), props.track_id),
                BadgeDesc::label(COPY_BADGE_FROZEN),
            );
            if !props.compact {
                let saving = format_cpu_saving_badge(props.snapshot.estimated_cpu_saving_pct);
                row.badge(
                    track_scoped_key(ui_key!("daw_freeze_saving_badge"), props.track_id),
                    BadgeDesc::label(saving),
                );
                if let Some(secs) = props.snapshot.frozen_duration_secs {
                    row.badge(
                        track_scoped_key(ui_key!("daw_freeze_dur_badge"), props.track_id),
                        BadgeDesc::label(format_frozen_duration(secs)),
                    );
                }
            }
        } else {
            let freeze_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_FREEZE)
                .with_variant(if props.snapshot.freeze_recommended {
                    ButtonVariant::Secondary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(format!("冻结音轨 {}", props.track_name));
            row.button_action(
                toggle_key,
                freeze_btn,
                FreezePanelAction::FreezeTrack {
                    track_id: props.track_id,
                },
            );
            if props.snapshot.freeze_recommended {
                let rec_label = if props.compact {
                    COPY_BADGE_RECOMMEND_FREEZE
                } else {
                    COPY_BADGE_RECOMMEND_HINT
                };
                row.badge(
                    track_scoped_key(ui_key!("daw_freeze_rec_badge"), props.track_id),
                    BadgeDesc::label(rec_label),
                );
            }
        }
    });
}

pub fn build_frozen_lock_banner(props: &FrozenLockBannerProps, view: &mut ViewBuilder<'_>) {
    let is_dark = is_dark_theme(props.theme);
    let fill_token = if props.write_guard_active {
        if is_dark {
            Token::WARNING_SOFT
        } else {
            Token::SURFACE_RAISED
        }
    } else if is_dark {
        Token::PRIMARY_SOFT
    } else {
        Token::SURFACE_RAISED
    };

    let banner_desc = RawNodeDesc::container()
        .width(Dim::percent(100.0))
        .padding(Edges::ltrb(10.0, 6.0, 10.0, 6.0))
        .fill(fill_token.raw())
        .gap(6.0);

    view.container(KEY_FREEZE_LOCK_BANNER, banner_desc, |col| {
        let top_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        col.container(ui_key!("daw_freeze_banner_top"), top_desc, |row| {
            row.badge(
                ui_key!("daw_freeze_banner_capsule"),
                BadgeDesc::label(COPY_BADGE_FROZEN_READONLY),
            );
            row.text(
                ui_key!("daw_freeze_banner_track"),
                props.track_name.clone(),
                TextStyle::sized(12.5),
            );
            row.badge(
                ui_key!("daw_freeze_banner_saving"),
                BadgeDesc::label(format_cpu_saving_badge(
                    props.snapshot.estimated_cpu_saving_pct,
                )),
            );
            if let Some(secs) = props.snapshot.frozen_duration_secs {
                row.badge(
                    ui_key!("daw_freeze_banner_dur"),
                    BadgeDesc::label(format_frozen_duration(secs)),
                );
            }
            let unfreeze_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_UNFREEZE_NOW)
                .with_variant(ButtonVariant::Primary)
                .compact()
                .with_accessible_name(format!("立即解冻音轨 {}", props.track_name));
            row.button_action(
                KEY_FREEZE_LOCK_UNFREEZE_BTN,
                unfreeze_btn,
                FreezePanelAction::UnfreezeTrack {
                    track_id: props.track_id,
                },
            );
            if props.write_guard_active {
                let dismiss_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_DISMISS)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name("关闭只读锁态提示");
                row.button_action(
                    KEY_FREEZE_LOCK_DISMISS_BTN,
                    dismiss_btn,
                    FreezePanelAction::DismissWriteGuard,
                );
            }
        });

        let msg_primary = if props.write_guard_active {
            COPY_WRITE_GUARD_PRIMARY
        } else {
            COPY_WRITE_GUARD_SECONDARY
        };
        col.text(
            ui_key!("daw_freeze_banner_msg"),
            msg_primary,
            TextStyle::sized(12.0),
        );
        if props.write_guard_active {
            col.text(
                ui_key!("daw_freeze_banner_sub"),
                COPY_WRITE_GUARD_SECONDARY,
                TextStyle::sized(11.0),
            );
        }

        let overlay_cmds = build_frozen_waveform_overlay_commands(320.0, 28.0, is_dark);
        col.canvas_draw_list(
            KEY_FREEZE_OVERLAY_CANVAS,
            Some(Vec2::new(320.0, 28.0)),
            overlay_cmds,
        );
    });
}
