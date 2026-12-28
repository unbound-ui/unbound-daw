use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, ScrollViewConfig, TextStyle, ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::Rect;
use unbound_ui::theme::Token;

use crate::views::freeze_panel::copy::{
    COPY_BADGE_CLIPPING, COPY_BADGE_FROZEN, COPY_BADGE_IDLE, COPY_BADGE_RECOMMEND_FREEZE,
    COPY_BTN_BOUNCE_IN_PLACE, COPY_BTN_FREEZE, COPY_BTN_QUICK_FREEZE, COPY_BTN_REFRESH_TELEMETRY,
    COPY_BTN_UNFREEZE, COPY_STEM_DRAWER_TITLE, COPY_STEM_EFFECTS_LABEL, COPY_STEM_EMPTY_HINT,
    COPY_STEM_LOUDNESS_LABEL, COPY_STEM_RECOMMEND_SUBTITLE, COPY_STEM_RECOMMEND_TITLE,
    COPY_STEM_TRUE_PEAK_LABEL, format_active_effects_label, format_cpu_saving_badge,
    format_lufs_label, format_true_peak_label,
};
use crate::views::freeze_panel::types::{
    FreezePanelAction, KEY_STEM_DRAWER_ROOT, KEY_STEM_LIST_SCROLL, KEY_STEM_RECOMMEND_CARD,
    KEY_STEM_REFRESH_BTN, StemTelemetryDrawerProps, StemTelemetryItemProps, track_scoped_key,
};
use crate::views::layout::HiDpiLayoutMetrics;
use crate::views::tracks::is_dark_theme;

pub fn build_stem_telemetry_badge(
    item: &StemTelemetryItemProps,
    narrow: bool,
    is_dark: bool,
    view: &mut ViewBuilder<'_>,
) {
    let fill_token = if item.is_clipping() {
        if is_dark {
            Token::ERROR_SOFT
        } else {
            Token::SURFACE_RAISED
        }
    } else if is_dark {
        Token::SURFACE_SUNKEN
    } else {
        Token::SURFACE_RAISED
    };

    let row_desc = RawNodeDesc::container()
        .row()
        .padding(Edges::ltrb(6.0, 2.0, 6.0, 2.0))
        .fill(fill_token.raw())
        .gap(5.0);

    view.container(
        track_scoped_key(ui_key!("daw_stem_badge_row"), item.track_id),
        row_desc,
        |row| {
            let lufs_text = format_lufs_label(item.summary.lufs_integrated);
            row.badge(
                track_scoped_key(ui_key!("daw_stem_lufs"), item.track_id),
                BadgeDesc::label(lufs_text),
            );
            if !narrow {
                let peak_text = format_true_peak_label(item.summary.true_peak_dbtp);
                row.badge(
                    track_scoped_key(ui_key!("daw_stem_peak"), item.track_id),
                    BadgeDesc::label(peak_text),
                );
                let fx_text = if item.is_idle() {
                    COPY_BADGE_IDLE.to_string()
                } else {
                    format_active_effects_label(item.summary.active_dsp_nodes)
                };
                row.badge(
                    track_scoped_key(ui_key!("daw_stem_fx"), item.track_id),
                    BadgeDesc::label(fx_text),
                );
            }
            if item.is_clipping() {
                row.badge(
                    track_scoped_key(ui_key!("daw_stem_clip"), item.track_id),
                    BadgeDesc::label(COPY_BADGE_CLIPPING),
                );
            }
            if item.is_frozen() {
                row.badge(
                    track_scoped_key(ui_key!("daw_stem_frozen"), item.track_id),
                    BadgeDesc::label(COPY_BADGE_FROZEN),
                );
            } else if item.is_freeze_recommended() {
                row.badge(
                    track_scoped_key(ui_key!("daw_stem_rec"), item.track_id),
                    BadgeDesc::label(COPY_BADGE_RECOMMEND_FREEZE),
                );
            }
        },
    );
}

fn build_freeze_recommendation_card(
    recommended: &[&StemTelemetryItemProps],
    is_dark: bool,
    view: &mut ViewBuilder<'_>,
) {
    let card_fill = if is_dark {
        Token::WARNING_SOFT
    } else {
        Token::SURFACE_RAISED
    };
    let card_desc = RawNodeDesc::container()
        .width(Dim::percent(100.0))
        .padding(Edges::ltrb(8.0, 6.0, 8.0, 6.0))
        .fill(card_fill.raw())
        .gap(4.0);

    view.container(KEY_STEM_RECOMMEND_CARD, card_desc, |card| {
        let head_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        card.container(ui_key!("daw_stem_rec_head"), head_desc, |head| {
            head.text(
                ui_key!("daw_stem_rec_title"),
                format!("{}（{} 轨）", COPY_STEM_RECOMMEND_TITLE, recommended.len()),
                TextStyle::sized(12.5),
            );
            head.text(
                ui_key!("daw_stem_rec_sub"),
                COPY_STEM_RECOMMEND_SUBTITLE,
                TextStyle::sized(11.0),
            );
        });

        let row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        card.container(ui_key!("daw_stem_rec_items"), row_desc, |row| {
            for item in recommended.iter().take(4) {
                let saving = format_cpu_saving_badge(item.estimated_cpu_saving_pct());
                let btn = ButtonDesc::new(
                    Rect::ZERO,
                    format!(
                        "{} {}（{}）",
                        COPY_BTN_QUICK_FREEZE, item.track_name, saving
                    ),
                )
                .with_variant(ButtonVariant::Secondary)
                .compact()
                .with_accessible_name(format!("一键冻结音轨 {}", item.track_name));
                row.button_action(
                    track_scoped_key(ui_key!("daw_stem_rec_btn"), item.track_id),
                    btn,
                    FreezePanelAction::FreezeTrack {
                        track_id: item.track_id,
                    },
                );
            }
        });
    });
}

pub fn build_stem_telemetry_drawer(props: &StemTelemetryDrawerProps, view: &mut ViewBuilder<'_>) {
    let is_dark = is_dark_theme(props.theme);
    let narrow = props.is_narrow_viewport();
    let metrics = HiDpiLayoutMetrics::for_scale(props.scale_factor);
    let root_fill = if is_dark {
        Token::SURFACE
    } else {
        Token::SURFACE_SUNKEN
    };
    let root_desc = RawNodeDesc::container()
        .width(Dim::percent(100.0))
        .height(Dim::percent(100.0))
        .padding(Edges::ltrb(
            metrics.compact_padding_x_px,
            metrics.compact_padding_y_px,
            metrics.compact_padding_x_px,
            metrics.compact_padding_y_px,
        ))
        .fill(root_fill.raw())
        .gap(6.0);

    view.container(KEY_STEM_DRAWER_ROOT, root_desc, |root| {
        let head_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        root.container(ui_key!("daw_stem_drawer_head"), head_desc, |head| {
            head.text(
                ui_key!("daw_stem_drawer_title"),
                format!("{}（{} 轨）", COPY_STEM_DRAWER_TITLE, props.items.len()),
                TextStyle::sized(13.0),
            );
            if !narrow {
                head.badge(
                    ui_key!("daw_stem_col_hint"),
                    BadgeDesc::label(format!(
                        "{} · {} · {}",
                        COPY_STEM_LOUDNESS_LABEL,
                        COPY_STEM_TRUE_PEAK_LABEL,
                        COPY_STEM_EFFECTS_LABEL
                    )),
                );
            }
            let refresh_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_REFRESH_TELEMETRY)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name("刷新全部分轨遥测数据");
            head.button_action(
                KEY_STEM_REFRESH_BTN,
                refresh_btn,
                FreezePanelAction::RefreshStemTelemetry,
            );
        });

        let recommended = props.recommended_tracks();
        if !recommended.is_empty() {
            build_freeze_recommendation_card(&recommended, is_dark, root);
        }

        let scroll_cfg = ScrollViewConfig {
            desc: Some(
                RawNodeDesc::container()
                    .width(Dim::percent(100.0))
                    .flex_grow(1.0)
                    .gap(4.0),
            ),
            ..ScrollViewConfig::vertical()
        };

        root.scroll_view(KEY_STEM_LIST_SCROLL, scroll_cfg, |list| {
            if props.items.is_empty() {
                list.text(
                    ui_key!("daw_stem_empty"),
                    COPY_STEM_EMPTY_HINT,
                    TextStyle::sized(11.5),
                );
                return;
            }
            for item in &props.items {
                let is_selected = props.selected_track_id == Some(item.track_id);
                let row_fill = if is_selected {
                    if is_dark {
                        Token::PRIMARY_SOFT
                    } else {
                        Token::SURFACE_RAISED
                    }
                } else {
                    Token::SURFACE_RAISED
                };
                let item_desc = RawNodeDesc::container()
                    .row()
                    .width(Dim::percent(100.0))
                    .padding(Edges::ltrb(8.0, 4.0, 8.0, 4.0))
                    .fill(row_fill.raw())
                    .gap(6.0);

                list.container(
                    track_scoped_key(ui_key!("daw_stem_row"), item.track_id),
                    item_desc,
                    |row| {
                        let select_btn =
                            ButtonDesc::list_item(item.track_name.clone(), is_selected)
                                .compact()
                                .with_accessible_name(format!("选择分轨 {}", item.track_name));
                        row.button_action(
                            track_scoped_key(ui_key!("daw_stem_sel"), item.track_id),
                            select_btn,
                            FreezePanelAction::SelectStemTrack {
                                track_id: item.track_id,
                            },
                        );

                        build_stem_telemetry_badge(item, narrow, is_dark, row);

                        let (freeze_lbl, freeze_act) = if item.is_frozen() {
                            (
                                COPY_BTN_UNFREEZE,
                                FreezePanelAction::UnfreezeTrack {
                                    track_id: item.track_id,
                                },
                            )
                        } else {
                            (
                                COPY_BTN_FREEZE,
                                FreezePanelAction::FreezeTrack {
                                    track_id: item.track_id,
                                },
                            )
                        };
                        let freeze_btn = ButtonDesc::new(Rect::ZERO, freeze_lbl)
                            .with_variant(if item.is_frozen() {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Subtle
                            })
                            .compact()
                            .with_accessible_name(format!("{freeze_lbl} {}", item.track_name));
                        row.button_action(
                            track_scoped_key(ui_key!("daw_stem_freeze_btn"), item.track_id),
                            freeze_btn,
                            freeze_act,
                        );

                        if !narrow {
                            let bounce_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_BOUNCE_IN_PLACE)
                                .with_variant(ButtonVariant::Subtle)
                                .compact()
                                .with_accessible_name(format!(
                                    "打开 {} 原地并轨设置",
                                    item.track_name
                                ));
                            row.button_action(
                                track_scoped_key(ui_key!("daw_stem_bounce_btn"), item.track_id),
                                bounce_btn,
                                FreezePanelAction::OpenBounceDialog {
                                    track_id: item.track_id,
                                },
                            );
                        }
                    },
                );
            }
        });
    });
}
