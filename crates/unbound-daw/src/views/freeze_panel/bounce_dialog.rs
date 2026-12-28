use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, CardDesc, Dim, DividerDesc, RawNodeDesc, TextStyle,
    ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::Rect;
use unbound_ui::theme::Token;

use crate::views::freeze_panel::copy::{
    COPY_BOUNCE_DIALOG_TITLE, COPY_BOUNCE_MODE_LABEL, COPY_BOUNCE_MODE_NEW_TRACK,
    COPY_BOUNCE_MODE_REPLACE, COPY_BOUNCE_NORMALIZE_LABEL, COPY_BOUNCE_NORMALIZE_OFF,
    COPY_BOUNCE_NORMALIZE_ON, COPY_BOUNCE_RANGE_FULL, COPY_BOUNCE_RANGE_LABEL,
    COPY_BOUNCE_RANGE_LOOP, COPY_BOUNCE_TAIL_LABEL, COPY_BTN_BOUNCING, COPY_BTN_CANCEL,
    COPY_BTN_START_BOUNCE, format_tail_seconds_label,
};
use crate::views::freeze_panel::types::{
    BOUNCE_TAIL_STEP_SECS, BounceInPlaceDialogProps, FreezePanelAction, KEY_BOUNCE_CANCEL_BTN,
    KEY_BOUNCE_CONFIRM_BTN, KEY_BOUNCE_DIALOG_ROOT, KEY_BOUNCE_MODE_NEW_TRACK_BTN,
    KEY_BOUNCE_MODE_REPLACE_BTN, KEY_BOUNCE_NORMALIZE_BTN, KEY_BOUNCE_RANGE_FULL_BTN,
    KEY_BOUNCE_RANGE_LOOP_BTN, KEY_BOUNCE_TAIL_DEC_BTN, KEY_BOUNCE_TAIL_INC_BTN,
};
use crate::views::tracks::is_dark_theme;

pub fn build_bounce_in_place_dialog(props: &BounceInPlaceDialogProps, view: &mut ViewBuilder<'_>) {
    let is_dark = is_dark_theme(props.theme);
    let surface_token = if is_dark {
        Token::SURFACE_RAISED
    } else {
        Token::SURFACE
    };
    let outer_desc = RawNodeDesc::container()
        .width(Dim::px(420.0))
        .padding(Edges::ltrb(12.0, 10.0, 12.0, 10.0))
        .fill(surface_token.raw())
        .gap(8.0);

    view.container(KEY_BOUNCE_DIALOG_ROOT, outer_desc, |root| {
        root.card(ui_key!("daw_bounce_card"), CardDesc::default(), |card| {
            let head_desc = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(8.0);
            card.container(ui_key!("daw_bounce_head"), head_desc, |head| {
                head.text(
                    ui_key!("daw_bounce_title"),
                    COPY_BOUNCE_DIALOG_TITLE,
                    TextStyle::sized(14.0),
                );
                head.badge(
                    ui_key!("daw_bounce_track_badge"),
                    BadgeDesc::label(props.track_name.clone()),
                );
            });
            card.divider(ui_key!("daw_bounce_div_top"), DividerDesc::rule());

            let mode_section = RawNodeDesc::container().width(Dim::percent(100.0)).gap(4.0);
            card.container(ui_key!("daw_bounce_mode_sec"), mode_section, |sec| {
                sec.text(
                    ui_key!("daw_bounce_mode_lbl"),
                    COPY_BOUNCE_MODE_LABEL,
                    TextStyle::sized(12.0),
                );
                let row_desc = RawNodeDesc::container()
                    .row()
                    .width(Dim::percent(100.0))
                    .gap(6.0);
                sec.container(ui_key!("daw_bounce_mode_row"), row_desc, |row| {
                    let replace_btn =
                        ButtonDesc::toggle_button(COPY_BOUNCE_MODE_REPLACE, props.replace_in_place)
                            .compact()
                            .with_accessible_name(COPY_BOUNCE_MODE_REPLACE);
                    row.button_action(
                        KEY_BOUNCE_MODE_REPLACE_BTN,
                        replace_btn,
                        FreezePanelAction::SetBounceReplaceInPlace(true),
                    );

                    let new_track_btn = ButtonDesc::toggle_button(
                        COPY_BOUNCE_MODE_NEW_TRACK,
                        !props.replace_in_place,
                    )
                    .compact()
                    .with_accessible_name(COPY_BOUNCE_MODE_NEW_TRACK);
                    row.button_action(
                        KEY_BOUNCE_MODE_NEW_TRACK_BTN,
                        new_track_btn,
                        FreezePanelAction::SetBounceReplaceInPlace(false),
                    );
                });
            });

            let tail_row_desc = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(6.0);
            card.container(ui_key!("daw_bounce_tail_row"), tail_row_desc, |row| {
                row.text(
                    ui_key!("daw_bounce_tail_lbl"),
                    COPY_BOUNCE_TAIL_LABEL,
                    TextStyle::sized(12.0),
                );
                let dec_btn = ButtonDesc::new(Rect::ZERO, "-0.5s")
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name("减少尾音时长 0.5 秒");
                row.button_action(
                    KEY_BOUNCE_TAIL_DEC_BTN,
                    dec_btn,
                    FreezePanelAction::AdjustBounceTailSeconds(-BOUNCE_TAIL_STEP_SECS),
                );
                row.badge(
                    ui_key!("daw_bounce_tail_val"),
                    BadgeDesc::label(format_tail_seconds_label(props.tail_seconds)),
                );
                let inc_btn = ButtonDesc::new(Rect::ZERO, "+0.5s")
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name("增加尾音时长 0.5 秒");
                row.button_action(
                    KEY_BOUNCE_TAIL_INC_BTN,
                    inc_btn,
                    FreezePanelAction::AdjustBounceTailSeconds(BOUNCE_TAIL_STEP_SECS),
                );
            });

            let range_row_desc = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(6.0);
            card.container(ui_key!("daw_bounce_range_row"), range_row_desc, |row| {
                row.text(
                    ui_key!("daw_bounce_range_lbl"),
                    COPY_BOUNCE_RANGE_LABEL,
                    TextStyle::sized(12.0),
                );
                let full_btn =
                    ButtonDesc::toggle_button(COPY_BOUNCE_RANGE_FULL, !props.use_loop_range)
                        .compact()
                        .with_accessible_name(COPY_BOUNCE_RANGE_FULL);
                row.button_action(
                    KEY_BOUNCE_RANGE_FULL_BTN,
                    full_btn,
                    FreezePanelAction::SetBounceUseLoopRange(false),
                );
                let loop_btn = ButtonDesc::toggle_button(
                    COPY_BOUNCE_RANGE_LOOP,
                    props.use_loop_range && props.has_valid_loop_range(),
                )
                .compact()
                .with_accessible_name(COPY_BOUNCE_RANGE_LOOP);
                row.button_action(
                    KEY_BOUNCE_RANGE_LOOP_BTN,
                    loop_btn,
                    FreezePanelAction::SetBounceUseLoopRange(true),
                );
            });

            let norm_row_desc = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(6.0);
            card.container(ui_key!("daw_bounce_norm_row"), norm_row_desc, |row| {
                row.text(
                    ui_key!("daw_bounce_norm_lbl"),
                    COPY_BOUNCE_NORMALIZE_LABEL,
                    TextStyle::sized(12.0),
                );
                let norm_label = if props.normalize_enabled {
                    COPY_BOUNCE_NORMALIZE_ON
                } else {
                    COPY_BOUNCE_NORMALIZE_OFF
                };
                let norm_btn = ButtonDesc::toggle_button(norm_label, props.normalize_enabled)
                    .compact()
                    .with_accessible_name("切换原地并轨响度归一化");
                row.button_action(
                    KEY_BOUNCE_NORMALIZE_BTN,
                    norm_btn,
                    FreezePanelAction::SetBounceNormalize(!props.normalize_enabled),
                );
            });

            card.divider(ui_key!("daw_bounce_div_bot"), DividerDesc::rule());

            let footer_desc = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(8.0);
            card.container(ui_key!("daw_bounce_footer"), footer_desc, |row| {
                let cancel_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_CANCEL)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name("取消原地并轨");
                row.button_action(
                    KEY_BOUNCE_CANCEL_BTN,
                    cancel_btn,
                    FreezePanelAction::CancelBounceInPlace,
                );

                let confirm_label = if props.is_rendering {
                    COPY_BTN_BOUNCING
                } else {
                    COPY_BTN_START_BOUNCE
                };
                let confirm_btn = ButtonDesc::new(Rect::ZERO, confirm_label)
                    .with_variant(if props.is_rendering {
                        ButtonVariant::Secondary
                    } else {
                        ButtonVariant::Primary
                    })
                    .compact()
                    .with_accessible_name(confirm_label);
                if props.is_rendering {
                    row.button(KEY_BOUNCE_CONFIRM_BTN, confirm_btn);
                } else {
                    row.button_action(
                        KEY_BOUNCE_CONFIRM_BTN,
                        confirm_btn,
                        FreezePanelAction::ConfirmBounceInPlace,
                    );
                }
            });
        });
    });
}
