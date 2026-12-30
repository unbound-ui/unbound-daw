use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_core::arrangement_ergonomics::{CrossfadeCurveKind, RippleEditMode};
use unbound_daw_core::arranger_track::load_arranger_track;
use unbound_daw_core::model::Project;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::{ThemeKind, Token};

use crate::views::tracks::is_dark_theme;

use super::canvas::{
    build_arranger_chain_commands, build_crossfade_curve_commands, build_ripple_timeline_commands,
};
use super::copy::{
    COPY_ACC_CHAIN_CANVAS, COPY_ACC_CROSSFADE_CANVAS, COPY_ACC_RIPPLE_CANVAS, COPY_ACC_ROOT,
    COPY_BTN_APPLY_AUTO_FADE, COPY_BTN_BIAS_CENTER, COPY_BTN_BIAS_LEFT, COPY_BTN_BIAS_RIGHT,
    COPY_BTN_CHAIN_MUTE, COPY_BTN_CHAIN_UNMUTE, COPY_BTN_FLATTEN_CHAIN, COPY_BTN_MICRO_FADE,
    COPY_BTN_MOVE_DOWN, COPY_BTN_MOVE_UP, COPY_BTN_REDO, COPY_BTN_REPEAT_DEC, COPY_BTN_REPEAT_INC,
    COPY_BTN_RIPPLE_DELETE, COPY_BTN_RIPPLE_INSERT, COPY_BTN_THEME_DARK, COPY_BTN_THEME_LIGHT,
    COPY_BTN_TRACK_LOCK, COPY_BTN_TRACK_UNLOCK, COPY_BTN_UNDO, COPY_CHAIN_EMPTY,
    COPY_CHAIN_SUBTITLE, COPY_CHAIN_TITLE, COPY_CROSSFADE_CLICK_FREE, COPY_CROSSFADE_SUBTITLE,
    COPY_CROSSFADE_TITLE, COPY_CURVE_EQUAL_POWER, COPY_CURVE_LINEAR, COPY_CURVE_S_CURVE,
    COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE, COPY_RIPPLE_MODE_ALL, COPY_RIPPLE_MODE_OFF,
    COPY_RIPPLE_MODE_SINGLE, COPY_RIPPLE_SUBTITLE, COPY_RIPPLE_TITLE, COPY_TAB_CHAIN,
    COPY_TAB_CROSSFADE, COPY_TAB_RIPPLE, format_chain_summary, format_crossfade_summary,
    format_ripple_summary, ripple_mode_label, section_kind_label,
};
use super::state::{ArrangementErgonomicsViewState, DEMO_BAR_TICKS};
use super::types::{
    ArrangementErgonomicsAction, ArrangementErgonomicsTab, ArrangementErgonomicsViewportMetrics,
    KEY_AE_APPLY_FADE_BTN, KEY_AE_BIAS_CENTER_BTN, KEY_AE_BIAS_LEFT_BTN, KEY_AE_BIAS_RIGHT_BTN,
    KEY_AE_CHAIN_CANVAS, KEY_AE_CHAIN_DEC_BASE, KEY_AE_CHAIN_DOWN_BASE, KEY_AE_CHAIN_INC_BASE,
    KEY_AE_CHAIN_MUTE_BASE, KEY_AE_CHAIN_ROW_BASE, KEY_AE_CHAIN_UP_BASE, KEY_AE_CROSSFADE_CANVAS,
    KEY_AE_CURVE_EQ_BTN, KEY_AE_CURVE_LIN_BTN, KEY_AE_CURVE_S_BTN, KEY_AE_DELETE_RANGE_BTN,
    KEY_AE_FLATTEN_BTN, KEY_AE_HEADER, KEY_AE_INSERT_GAP_BTN, KEY_AE_MICRO_FADE_BTN,
    KEY_AE_MODE_ALL_BTN, KEY_AE_MODE_OFF_BTN, KEY_AE_MODE_SINGLE_BTN, KEY_AE_REDO_BTN,
    KEY_AE_RIPPLE_CANVAS, KEY_AE_ROOT, KEY_AE_TAB_CHAIN, KEY_AE_TAB_CROSSFADE, KEY_AE_TAB_RIPPLE,
    KEY_AE_THEME_BTN, KEY_AE_TRACK_LOCK_BASE, KEY_AE_UNDO_BTN, arrangement_ergonomics_key,
    indexed_arrangement_ergonomics_key,
};

pub fn build_arrangement_ergonomics_panel(
    project: &Project,
    state: &ArrangementErgonomicsViewState,
    metrics: ArrangementErgonomicsViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let dark = is_dark_theme(state.theme);
    let pad = if metrics.compact { 10.0 } else { 14.0 };
    let gap = if metrics.compact { 8.0 } else { 12.0 };
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.width_px))
        .height(Dim::px(metrics.height_px))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(pad, pad, pad, pad))
        .gap(gap);

    view.container(KEY_AE_ROOT, root_desc, |root| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill(Token::SURFACE_RAISED.raw())
            .padding(Edges::ltrb(12.0, 8.0, 12.0, 8.0))
            .gap(10.0);
        root.container(KEY_AE_HEADER, header_desc, |header| {
            let title_col = RawNodeDesc::container().column().flex_grow(1.0).gap(2.0);
            header.container(arrangement_ergonomics_key("ae_title_col"), title_col, |col| {
                col.text(
                    arrangement_ergonomics_key("ae_title_text"),
                    COPY_PANEL_TITLE,
                    TextStyle::sized(if metrics.compact { 16.0 } else { 18.0 }),
                );
                col.text(
                    arrangement_ergonomics_key("ae_subtitle_text"),
                    COPY_PANEL_SUBTITLE,
                    TextStyle::sized(12.0),
                );
            });

            header.badge(
                arrangement_ergonomics_key("ae_status_badge"),
                BadgeDesc::label(state.status_message.clone()),
            );

            let undo_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_UNDO)
                .with_variant(if state.history.can_undo() {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(COPY_BTN_UNDO);
            header.button_action(KEY_AE_UNDO_BTN, undo_btn, ArrangementErgonomicsAction::Undo);

            let redo_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_REDO)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_BTN_REDO);
            header.button_action(KEY_AE_REDO_BTN, redo_btn, ArrangementErgonomicsAction::Redo);

            let next_theme = if dark {
                ThemeKind::Light
            } else {
                ThemeKind::Dark
            };
            let theme_label = if dark {
                COPY_BTN_THEME_LIGHT
            } else {
                COPY_BTN_THEME_DARK
            };
            let theme_btn = ButtonDesc::new(Rect::ZERO, theme_label)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(theme_label);
            header.button_action(
                KEY_AE_THEME_BTN,
                theme_btn,
                ArrangementErgonomicsAction::SetTheme(next_theme),
            );
        });

        let tab_row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        root.container(arrangement_ergonomics_key("ae_tab_row"), tab_row_desc, |tabs| {
            for (key, tab, label) in [
                (
                    KEY_AE_TAB_RIPPLE,
                    ArrangementErgonomicsTab::RippleEdit,
                    COPY_TAB_RIPPLE,
                ),
                (
                    KEY_AE_TAB_CROSSFADE,
                    ArrangementErgonomicsTab::AutoCrossfade,
                    COPY_TAB_CROSSFADE,
                ),
                (
                    KEY_AE_TAB_CHAIN,
                    ArrangementErgonomicsTab::ArrangerChain,
                    COPY_TAB_CHAIN,
                ),
            ] {
                let btn = ButtonDesc::new(Rect::ZERO, label)
                    .with_variant(if state.active_tab == tab {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(label);
                tabs.button_action(key, btn, ArrangementErgonomicsAction::SelectTab(tab));
            }
        });

        let ripple_card_desc = RawNodeDesc::container()
            .column()
            .width(Dim::percent(100.0))
            .fill(Token::SURFACE_RAISED.raw())
            .padding(Edges::ltrb(12.0, 10.0, 12.0, 10.0))
            .gap(8.0);
        root.container(
            arrangement_ergonomics_key("ae_ripple_card"),
            ripple_card_desc,
            |card| {
                let top_row = RawNodeDesc::container()
                    .row()
                    .width(Dim::percent(100.0))
                    .gap(8.0);
                card.container(arrangement_ergonomics_key("ae_ripple_top"), top_row, |row| {
                    row.text(
                        arrangement_ergonomics_key("ae_ripple_title"),
                        COPY_RIPPLE_TITLE,
                        TextStyle::sized(14.0),
                    );
                    row.badge(
                        arrangement_ergonomics_key("ae_ripple_mode_badge"),
                        BadgeDesc::label(ripple_mode_label(state.ripple_config.mode)),
                    );
                    if let Some(preview) = &state.last_preview {
                        row.badge(
                            arrangement_ergonomics_key("ae_ripple_summary_badge"),
                            BadgeDesc::label(format_ripple_summary(preview)),
                        );
                    }
                });

                card.text(
                    arrangement_ergonomics_key("ae_ripple_sub"),
                    COPY_RIPPLE_SUBTITLE,
                    TextStyle::sized(11.5),
                );

                let ctrl_row = RawNodeDesc::container()
                    .row()
                    .width(Dim::percent(100.0))
                    .gap(6.0);
                card.container(arrangement_ergonomics_key("ae_ripple_ctrl"), ctrl_row, |row| {
                    for (key, mode, label) in [
                        (KEY_AE_MODE_OFF_BTN, RippleEditMode::Off, COPY_RIPPLE_MODE_OFF),
                        (
                            KEY_AE_MODE_SINGLE_BTN,
                            RippleEditMode::SingleTrack,
                            COPY_RIPPLE_MODE_SINGLE,
                        ),
                        (
                            KEY_AE_MODE_ALL_BTN,
                            RippleEditMode::AllTracks,
                            COPY_RIPPLE_MODE_ALL,
                        ),
                    ] {
                        let btn = ButtonDesc::new(Rect::ZERO, label)
                            .with_variant(if state.ripple_config.mode == mode {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Subtle
                            })
                            .compact()
                            .with_accessible_name(label);
                        row.button_action(key, btn, ArrangementErgonomicsAction::SetRippleMode(mode));
                    }

                    let ins_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_RIPPLE_INSERT)
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name(COPY_BTN_RIPPLE_INSERT);
                    row.button_action(
                        KEY_AE_INSERT_GAP_BTN,
                        ins_btn,
                        ArrangementErgonomicsAction::ApplyRippleInsertTwoBars,
                    );

                    let del_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_RIPPLE_DELETE)
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name(COPY_BTN_RIPPLE_DELETE);
                    row.button_action(
                        KEY_AE_DELETE_RANGE_BTN,
                        del_btn,
                        ArrangementErgonomicsAction::ApplyRippleDeleteTwoBars,
                    );

                    for (idx, (&tid, track)) in project.tracks.iter().take(4).enumerate() {
                        let locked = state.ripple_config.locked_tracks.contains(&tid);
                        let label = if locked {
                            format!("{}·{}", track.name.as_str(), COPY_BTN_TRACK_UNLOCK)
                        } else {
                            format!("{}·{}", track.name.as_str(), COPY_BTN_TRACK_LOCK)
                        };
                        let lock_btn = ButtonDesc::new(Rect::ZERO, label.clone())
                            .with_variant(if locked {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Subtle
                            })
                            .compact()
                            .with_accessible_name(label);
                        row.button_action(
                            indexed_arrangement_ergonomics_key(KEY_AE_TRACK_LOCK_BASE, idx),
                            lock_btn,
                            ArrangementErgonomicsAction::ToggleTrackLock(tid),
                        );
                    }
                });

                let canvas_w = (metrics.width_px - pad * 2.0 - 24.0).max(320.0);
                let canvas_h = if metrics.compact { 124.0 } else { 156.0 };
                let ripple_cmds = build_ripple_timeline_commands(project, state, canvas_w, canvas_h);
                card.canvas_draw_list(
                    KEY_AE_RIPPLE_CANVAS,
                    Some(Vec2::new(canvas_w, canvas_h)),
                    ripple_cmds,
                );
                card.declare_semantic(KEY_AE_RIPPLE_CANVAS, Role::Canvas, COPY_ACC_RIPPLE_CANVAS);
            },
        );

        let split_row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .flex_grow(1.0)
            .gap(gap);
        root.container(
            arrangement_ergonomics_key("ae_bottom_split"),
            split_row_desc,
            |split| {
                let half_w = ((metrics.width_px - pad * 2.0 - gap) * 0.5).max(280.0);

                let fade_card_desc = RawNodeDesc::container()
                    .column()
                    .width(Dim::px(half_w))
                    .fill(Token::SURFACE_RAISED.raw())
                    .padding(Edges::ltrb(12.0, 10.0, 12.0, 10.0))
                    .gap(8.0);
                split.container(
                    arrangement_ergonomics_key("ae_fade_card"),
                    fade_card_desc,
                    |card| {
                        let head = RawNodeDesc::container()
                            .row()
                            .width(Dim::percent(100.0))
                            .gap(8.0);
                        card.container(arrangement_ergonomics_key("ae_fade_head"), head, |row| {
                            row.text(
                                arrangement_ergonomics_key("ae_fade_title"),
                                COPY_CROSSFADE_TITLE,
                                TextStyle::sized(14.0),
                            );
                            if state
                                .last_click_report
                                .as_ref()
                                .is_some_and(|r| r.click_free)
                            {
                                row.badge(
                                    arrangement_ergonomics_key("ae_click_free_badge"),
                                    BadgeDesc::label(COPY_CROSSFADE_CLICK_FREE),
                                );
                            }
                        });

                        card.text(
                            arrangement_ergonomics_key("ae_fade_sub"),
                            COPY_CROSSFADE_SUBTITLE,
                            TextStyle::sized(11.5),
                        );

                        card.badge(
                            arrangement_ergonomics_key("ae_fade_summary"),
                            BadgeDesc::label(format_crossfade_summary(
                                state.detected_crossfades.len(),
                                state.crossfade_config.default_curve,
                                state.crossfade_center_bias,
                            )),
                        );

                        let curve_row = RawNodeDesc::container()
                            .row()
                            .width(Dim::percent(100.0))
                            .gap(6.0);
                        card.container(
                            arrangement_ergonomics_key("ae_curve_row"),
                            curve_row,
                            |row| {
                                for (key, curve, label) in [
                                    (
                                        KEY_AE_CURVE_EQ_BTN,
                                        CrossfadeCurveKind::EqualPower,
                                        COPY_CURVE_EQUAL_POWER,
                                    ),
                                    (
                                        KEY_AE_CURVE_LIN_BTN,
                                        CrossfadeCurveKind::Linear,
                                        COPY_CURVE_LINEAR,
                                    ),
                                    (
                                        KEY_AE_CURVE_S_BTN,
                                        CrossfadeCurveKind::SCurve,
                                        COPY_CURVE_S_CURVE,
                                    ),
                                ] {
                                    let btn = ButtonDesc::new(Rect::ZERO, label)
                                        .with_variant(
                                            if state.crossfade_config.default_curve == curve {
                                                ButtonVariant::Primary
                                            } else {
                                                ButtonVariant::Subtle
                                            },
                                        )
                                        .compact()
                                        .with_accessible_name(label);
                                    row.button_action(
                                        key,
                                        btn,
                                        ArrangementErgonomicsAction::SetCrossfadeCurve(curve),
                                    );
                                }
                            },
                        );

                        let bias_row = RawNodeDesc::container()
                            .row()
                            .width(Dim::percent(100.0))
                            .gap(6.0);
                        card.container(
                            arrangement_ergonomics_key("ae_bias_row"),
                            bias_row,
                            |row| {
                                for (key, bias, label) in [
                                    (KEY_AE_BIAS_LEFT_BTN, -0.35, COPY_BTN_BIAS_LEFT),
                                    (KEY_AE_BIAS_CENTER_BTN, 0.0, COPY_BTN_BIAS_CENTER),
                                    (KEY_AE_BIAS_RIGHT_BTN, 0.35, COPY_BTN_BIAS_RIGHT),
                                ] {
                                    let active = (state.crossfade_center_bias - bias).abs() < 0.05;
                                    let btn = ButtonDesc::new(Rect::ZERO, label)
                                        .with_variant(if active {
                                            ButtonVariant::Primary
                                        } else {
                                            ButtonVariant::Subtle
                                        })
                                        .compact()
                                        .with_accessible_name(label);
                                    row.button_action(
                                        key,
                                        btn,
                                        ArrangementErgonomicsAction::SetCrossfadeCenterBias(bias),
                                    );
                                }
                                let auto_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_APPLY_AUTO_FADE)
                                    .with_variant(ButtonVariant::Subtle)
                                    .compact()
                                    .with_accessible_name(COPY_BTN_APPLY_AUTO_FADE);
                                row.button_action(
                                    KEY_AE_APPLY_FADE_BTN,
                                    auto_btn,
                                    ArrangementErgonomicsAction::ApplyAutoCrossfades,
                                );
                                let micro_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_MICRO_FADE)
                                    .with_variant(ButtonVariant::Primary)
                                    .compact()
                                    .with_accessible_name(COPY_BTN_MICRO_FADE);
                                row.button_action(
                                    KEY_AE_MICRO_FADE_BTN,
                                    micro_btn,
                                    ArrangementErgonomicsAction::ApplyMicroCrossfades,
                                );
                            },
                        );

                        let fade_canvas_w = (half_w - 24.0).max(240.0);
                        let fade_canvas_h = if metrics.compact { 150.0 } else { 196.0 };
                        let fade_cmds =
                            build_crossfade_curve_commands(state, fade_canvas_w, fade_canvas_h);
                        card.canvas_draw_list(
                            KEY_AE_CROSSFADE_CANVAS,
                            Some(Vec2::new(fade_canvas_w, fade_canvas_h)),
                            fade_cmds,
                        );
                        card.declare_semantic(
                            KEY_AE_CROSSFADE_CANVAS,
                            Role::Canvas,
                            COPY_ACC_CROSSFADE_CANVAS,
                        );
                    },
                );

                let chain_card_desc = RawNodeDesc::container()
                    .column()
                    .width(Dim::px(half_w))
                    .fill(Token::SURFACE_RAISED.raw())
                    .padding(Edges::ltrb(12.0, 10.0, 12.0, 10.0))
                    .gap(8.0);
                split.container(
                    arrangement_ergonomics_key("ae_chain_card"),
                    chain_card_desc,
                    |card| {
                        let head = RawNodeDesc::container()
                            .row()
                            .width(Dim::percent(100.0))
                            .gap(8.0);
                        card.container(arrangement_ergonomics_key("ae_chain_head"), head, |row| {
                            row.text(
                                arrangement_ergonomics_key("ae_chain_title"),
                                COPY_CHAIN_TITLE,
                                TextStyle::sized(14.0),
                            );
                            let flatten_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_FLATTEN_CHAIN)
                                .with_variant(ButtonVariant::Primary)
                                .compact()
                                .with_accessible_name(COPY_BTN_FLATTEN_CHAIN);
                            row.button_action(
                                KEY_AE_FLATTEN_BTN,
                                flatten_btn,
                                ArrangementErgonomicsAction::FlattenArrangerChain,
                            );
                        });

                        card.text(
                            arrangement_ergonomics_key("ae_chain_sub"),
                            COPY_CHAIN_SUBTITLE,
                            TextStyle::sized(11.5),
                        );

                        let doc_opt = load_arranger_track(project).ok();
                        let steps = doc_opt
                            .as_ref()
                            .and_then(|d| state.chain_plan.build_playback_sequence(d).ok())
                            .unwrap_or_default();
                        let total_bars: u64 = steps
                            .iter()
                            .map(|s| s.flattened_duration_ticks.get() / DEMO_BAR_TICKS.max(1))
                            .sum();
                        card.badge(
                            arrangement_ergonomics_key("ae_chain_summary"),
                            BadgeDesc::label(format_chain_summary(
                                steps.len(),
                                total_bars,
                                state.last_flatten_report.as_ref(),
                            )),
                        );

                        let chain_canvas_w = (half_w - 24.0).max(240.0);
                        let chain_canvas_h = if metrics.compact { 62.0 } else { 76.0 };
                        let chain_cmds = build_arranger_chain_commands(
                            project,
                            state,
                            chain_canvas_w,
                            chain_canvas_h,
                        );
                        card.canvas_draw_list(
                            KEY_AE_CHAIN_CANVAS,
                            Some(Vec2::new(chain_canvas_w, chain_canvas_h)),
                            chain_cmds,
                        );
                        card.declare_semantic(
                            KEY_AE_CHAIN_CANVAS,
                            Role::Canvas,
                            COPY_ACC_CHAIN_CANVAS,
                        );

                        if state.chain_plan.entries.is_empty() {
                            card.text(
                                arrangement_ergonomics_key("ae_chain_empty"),
                                COPY_CHAIN_EMPTY,
                                TextStyle::sized(12.0),
                            );
                        } else {
                            let max_rows = if metrics.compact { 4 } else { 6 };
                            let list_desc = RawNodeDesc::container()
                                .column()
                                .width(Dim::percent(100.0))
                                .gap(4.0);
                            card.container(
                                arrangement_ergonomics_key("ae_chain_list"),
                                list_desc,
                                |list| {
                                    for (idx, entry) in
                                        state.chain_plan.entries.iter().take(max_rows).enumerate()
                                    {
                                        let sec_label = doc_opt
                                            .as_ref()
                                            .and_then(|d| d.section(entry.section_id))
                                            .map(|s| {
                                                format!(
                                                    "{}（{}）×{}",
                                                    s.name.as_str(),
                                                    section_kind_label(s.kind),
                                                    entry.repeat_count
                                                )
                                            })
                                            .unwrap_or_else(|| format!("段落 ×{}", entry.repeat_count));
                                        let row_desc = RawNodeDesc::container()
                                            .row()
                                            .width(Dim::percent(100.0))
                                            .fill(Token::SURFACE_SUNKEN.raw())
                                            .padding(Edges::ltrb(8.0, 3.0, 8.0, 3.0))
                                            .gap(6.0);
                                        list.container(
                                            indexed_arrangement_ergonomics_key(
                                                KEY_AE_CHAIN_ROW_BASE,
                                                idx,
                                            ),
                                            row_desc,
                                            |row| {
                                                row.text(
                                                    indexed_arrangement_ergonomics_key(
                                                        arrangement_ergonomics_key("ae_chain_lbl"),
                                                        idx,
                                                    ),
                                                    sec_label,
                                                    TextStyle::sized(12.0),
                                                );
                                                let up_btn =
                                                    ButtonDesc::new(Rect::ZERO, COPY_BTN_MOVE_UP)
                                                        .with_variant(ButtonVariant::Subtle)
                                                        .compact()
                                                        .with_accessible_name(COPY_BTN_MOVE_UP);
                                                row.button_action(
                                                    indexed_arrangement_ergonomics_key(
                                                        KEY_AE_CHAIN_UP_BASE,
                                                        idx,
                                                    ),
                                                    up_btn,
                                                    ArrangementErgonomicsAction::MoveChainEntryUp(
                                                        entry.id,
                                                    ),
                                                );
                                                let dn_btn =
                                                    ButtonDesc::new(Rect::ZERO, COPY_BTN_MOVE_DOWN)
                                                        .with_variant(ButtonVariant::Subtle)
                                                        .compact()
                                                        .with_accessible_name(COPY_BTN_MOVE_DOWN);
                                                row.button_action(
                                                    indexed_arrangement_ergonomics_key(
                                                        KEY_AE_CHAIN_DOWN_BASE,
                                                        idx,
                                                    ),
                                                    dn_btn,
                                                    ArrangementErgonomicsAction::MoveChainEntryDown(
                                                        entry.id,
                                                    ),
                                                );
                                                let inc_btn = ButtonDesc::new(
                                                    Rect::ZERO,
                                                    COPY_BTN_REPEAT_INC,
                                                )
                                                .with_variant(ButtonVariant::Subtle)
                                                .compact()
                                                .with_accessible_name(COPY_BTN_REPEAT_INC);
                                                row.button_action(
                                                    indexed_arrangement_ergonomics_key(
                                                        KEY_AE_CHAIN_INC_BASE,
                                                        idx,
                                                    ),
                                                    inc_btn,
                                                    ArrangementErgonomicsAction::IncrementChainRepeat(
                                                        entry.id,
                                                    ),
                                                );
                                                let dec_btn = ButtonDesc::new(
                                                    Rect::ZERO,
                                                    COPY_BTN_REPEAT_DEC,
                                                )
                                                .with_variant(ButtonVariant::Subtle)
                                                .compact()
                                                .with_accessible_name(COPY_BTN_REPEAT_DEC);
                                                row.button_action(
                                                    indexed_arrangement_ergonomics_key(
                                                        KEY_AE_CHAIN_DEC_BASE,
                                                        idx,
                                                    ),
                                                    dec_btn,
                                                    ArrangementErgonomicsAction::DecrementChainRepeat(
                                                        entry.id,
                                                    ),
                                                );
                                                let mute_lbl = if entry.muted {
                                                    COPY_BTN_CHAIN_UNMUTE
                                                } else {
                                                    COPY_BTN_CHAIN_MUTE
                                                };
                                                let mute_btn = ButtonDesc::new(Rect::ZERO, mute_lbl)
                                                    .with_variant(if entry.muted {
                                                        ButtonVariant::Primary
                                                    } else {
                                                        ButtonVariant::Subtle
                                                    })
                                                    .compact()
                                                    .with_accessible_name(mute_lbl);
                                                row.button_action(
                                                    indexed_arrangement_ergonomics_key(
                                                        KEY_AE_CHAIN_MUTE_BASE,
                                                        idx,
                                                    ),
                                                    mute_btn,
                                                    ArrangementErgonomicsAction::ToggleChainMute(
                                                        entry.id,
                                                    ),
                                                );
                                            },
                                        );
                                    }
                                },
                            );
                        }
                    },
                );
            },
        );

        root.declare_semantic(KEY_AE_ROOT, Role::Group, COPY_ACC_ROOT);
    });
}
