use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, DividerDesc, RawNodeDesc, Role, ScrollViewConfig,
    TextStyle,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::{ThemeKind, Token};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::collab_proposal_review::copy::{
    COPY_ACC_AUDITION_BAR, COPY_ACC_DIFF_LIST, COPY_ACC_FOOTER_ACTIONS, COPY_ACC_GHOST_STRIP,
    COPY_ACC_PARAM_COMPARE, COPY_ACC_PROPOSAL_CARDS, COPY_ACC_ROOT_PANEL, COPY_AUDITION_BAR_LABEL,
    COPY_BASELINE_REVIEW_HINT, COPY_BTN_ACCEPT_ALL, COPY_BTN_ACCEPT_SELECTED,
    COPY_BTN_CLEAR_SELECTION, COPY_BTN_ROLLBACK_ALL, COPY_BTN_SELECT_ALL, COPY_CARD_AUDITIONING,
    COPY_CARD_CLICK_TO_AUDITION, COPY_CARD_DIFF_SECTION_TITLE, COPY_CHANGE_ADDED,
    COPY_CHANGE_MODIFIED, COPY_CHANGE_REMOVED, COPY_EMPTY_HINT, COPY_EMPTY_TITLE,
    COPY_ITEM_SELECTED_MARK, COPY_ITEM_UNSELECTED_MARK, COPY_NOTE_CLIP_SUBSECTION,
    COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE, COPY_PARAM_SUBSECTION, COPY_SLOT_ACTIVE_BADGE,
    COPY_SLOT_UNAVAILABLE_BADGE, COPY_THEME_DARK, COPY_THEME_LIGHT, COPY_TRACK_COLLAPSE,
    COPY_TRACK_DESELECT_ALL, COPY_TRACK_EXPAND, COPY_TRACK_PARTIAL_SELECTED, COPY_TRACK_SELECT_ALL,
    format_param_before_after, format_playhead_position, format_proposal_track_and_clip_summary,
    format_selected_count_summary, format_track_change_counts,
};
use crate::views::collab_proposal_review::state::ProposalReviewState;
use crate::views::collab_proposal_review::types::{
    AuditionSlot, DiffEntry, DiffEntryCategory, GhostDiffChangeKind, KEY_ACCEPT_ALL_BTN,
    KEY_ACCEPT_SELECTED_BTN, KEY_AUDITION_BAR, KEY_AUDITION_SLOT_BTN_BASE,
    KEY_DIFF_GROUP_EXPAND_BTN_BASE, KEY_DIFF_GROUP_PANEL_BASE, KEY_DIFF_GROUP_SELECT_BTN_BASE,
    KEY_DIFF_ITEM_BAR_CANVAS_BASE, KEY_DIFF_ITEM_SELECT_BTN_BASE, KEY_DIFF_LIST_SCROLL,
    KEY_EMPTY_STATE_CARD, KEY_FOOTER_BAR, KEY_PROPOSAL_CARD_BASE,
    KEY_PROPOSAL_CARD_SELECT_BTN_BASE, KEY_PROPOSAL_CARDS_ROW, KEY_PROPOSAL_REVIEW_ROOT,
    KEY_ROLLBACK_ALL_BTN, KEY_SELECT_ALL_BTN, KEY_SELECT_NONE_BTN, KEY_STATUS_LINE,
    ParamCompareMetrics, ProposalOption, ProposalReviewAction, ProposalReviewViewportMetrics,
    TrackDiffGroup, indexed_review_key, proposal_review_key,
};
use crate::views::tracks::is_dark_theme;

fn ghost_change_label(kind: GhostDiffChangeKind) -> &'static str {
    match kind {
        GhostDiffChangeKind::Added => COPY_CHANGE_ADDED,
        GhostDiffChangeKind::Modified => COPY_CHANGE_MODIFIED,
        GhostDiffChangeKind::Removed => COPY_CHANGE_REMOVED,
    }
}

fn ghost_change_rgba(kind: GhostDiffChangeKind, dark: bool) -> Draw2dColor {
    match (kind, dark) {
        (GhostDiffChangeKind::Added, true) => Draw2dColor::Rgba([62, 198, 134, 255]),
        (GhostDiffChangeKind::Added, false) => Draw2dColor::Rgba([28, 148, 92, 255]),
        (GhostDiffChangeKind::Modified, true) => Draw2dColor::Rgba([238, 180, 56, 255]),
        (GhostDiffChangeKind::Modified, false) => Draw2dColor::Rgba([198, 128, 18, 255]),
        (GhostDiffChangeKind::Removed, true) => Draw2dColor::Rgba([236, 86, 86, 255]),
        (GhostDiffChangeKind::Removed, false) => Draw2dColor::Rgba([198, 46, 46, 255]),
    }
}

pub fn build_ghost_change_strip_commands(
    added: usize,
    modified: usize,
    removed: usize,
    theme: ThemeKind,
    size: Vec2,
) -> Vec<Draw2dCommand> {
    let dark = is_dark_theme(theme);
    let bg = if dark {
        Draw2dColor::Rgba([24, 28, 38, 255])
    } else {
        Draw2dColor::Rgba([236, 240, 246, 255])
    };
    let border = if dark {
        Draw2dColor::Rgba([58, 66, 84, 255])
    } else {
        Draw2dColor::Rgba([194, 202, 216, 255])
    };
    let w = size.x.max(24.0);
    let h = size.y.max(8.0);
    let mut cmds = Vec::with_capacity(5);
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, w, h),
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let total = added + modified + removed;
    if total == 0 {
        return cmds;
    }
    let inner_w = (w - 4.0).max(0.0);
    let inner_h = (h - 4.0).max(2.0);
    let mut cursor_x = 2.0;
    for (count, kind) in [
        (added, GhostDiffChangeKind::Added),
        (modified, GhostDiffChangeKind::Modified),
        (removed, GhostDiffChangeKind::Removed),
    ] {
        if count == 0 {
            continue;
        }
        let seg_w = (inner_w * (count as f32 / total as f32)).max(2.0);
        let clamped_w = seg_w.min((w - 2.0 - cursor_x).max(0.0));
        if clamped_w > 0.5 {
            let color = ghost_change_rgba(kind, dark);
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(cursor_x, 2.0, clamped_w, inner_h),
                fill: color,
                stroke: color,
                stroke_width: 0.0,
                opacity: 0.92,
            });
            cursor_x += clamped_w;
        }
    }
    cmds
}

pub fn build_param_compare_bar_commands(
    compare: &ParamCompareMetrics,
    theme: ThemeKind,
    size: Vec2,
) -> Vec<Draw2dCommand> {
    let dark = is_dark_theme(theme);
    let bg = if dark {
        Draw2dColor::Rgba([22, 26, 36, 255])
    } else {
        Draw2dColor::Rgba([238, 241, 247, 255])
    };
    let border = if dark {
        Draw2dColor::Rgba([58, 66, 84, 255])
    } else {
        Draw2dColor::Rgba([196, 204, 218, 255])
    };
    let before_color = if dark {
        Draw2dColor::Rgba([126, 138, 162, 220])
    } else {
        Draw2dColor::Rgba([130, 142, 164, 220])
    };
    let after_color = if dark {
        Draw2dColor::Rgba([74, 174, 248, 255])
    } else {
        Draw2dColor::Rgba([26, 118, 210, 255])
    };
    let w = size.x.max(48.0);
    let h = size.y.max(12.0);
    let inner_w = (w - 4.0).max(0.0);
    let before_ratio = compare.before_norm.clamp(0.0, 1.0);
    let after_ratio = compare.after_norm.clamp(0.0, 1.0);
    let bar_h = ((h - 6.0) * 0.5).max(3.0);

    let mut cmds = Vec::with_capacity(5);
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, w, h),
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let before_w = inner_w * before_ratio;
    if before_w > 0.5 {
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(2.0, 2.0, before_w, bar_h),
            fill: before_color,
            stroke: before_color,
            stroke_width: 0.0,
            opacity: 0.85,
        });
    }
    let after_w = inner_w * after_ratio;
    if after_w > 0.5 {
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(2.0, 4.0 + bar_h, after_w, bar_h),
            fill: after_color,
            stroke: after_color,
            stroke_width: 0.0,
            opacity: 0.95,
        });
    }
    let marker_x = 2.0 + before_w;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(marker_x, 1.0),
        end: Vec2::new(marker_x, (h - 1.0).max(1.0)),
        color: before_color,
        width: 1.5,
        opacity: 0.9,
    });
    cmds
}

fn build_audition_switcher_bar(
    state: &ProposalReviewState,
    metrics: ProposalReviewViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let bar_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(
            if metrics.narrow { 8.0 } else { 12.0 },
            if metrics.narrow { 6.0 } else { 8.0 },
            if metrics.narrow { 8.0 } else { 12.0 },
            if metrics.narrow { 6.0 } else { 8.0 },
        ))
        .gap(if metrics.narrow { 5.0 } else { 6.0 });

    view.container(KEY_AUDITION_BAR, bar_desc, |bar| {
        let top_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        bar.container(
            proposal_review_key("daw_collab_review_header_row"),
            top_row,
            |row| {
                row.text(
                    proposal_review_key("daw_collab_review_title"),
                    COPY_PANEL_TITLE,
                    TextStyle::sized(if metrics.narrow { 13.0 } else { 15.0 }),
                );
                row.badge(
                    proposal_review_key("daw_collab_review_playhead_badge"),
                    BadgeDesc::label(format_playhead_position(state.playhead_tick)),
                );
                row.badge(
                    proposal_review_key("daw_collab_review_theme_badge"),
                    BadgeDesc::label(if is_dark_theme(state.theme) {
                        COPY_THEME_DARK
                    } else {
                        COPY_THEME_LIGHT
                    }),
                );
            },
        );

        bar.text(
            proposal_review_key("daw_collab_review_subtitle"),
            COPY_PANEL_SUBTITLE,
            TextStyle::sized(11.0),
        );

        let switcher_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill(Token::SURFACE_SUNKEN.raw())
            .padding(Edges::ltrb(6.0, 4.0, 6.0, 4.0))
            .gap(6.0);
        bar.container(
            proposal_review_key("daw_collab_review_slot_row"),
            switcher_row,
            |row| {
                row.text(
                    proposal_review_key("daw_collab_review_slot_label"),
                    COPY_AUDITION_BAR_LABEL,
                    TextStyle::sized(11.0),
                );
                for slot in AuditionSlot::ALL {
                    let active = state.active_slot == slot;
                    let available =
                        slot == AuditionSlot::Baseline || state.proposal_for_slot(slot).is_some();
                    let label = if available {
                        format!("{} ({})", slot.label(), slot.index() + 1)
                    } else {
                        format!("{} · {}", slot.label(), COPY_SLOT_UNAVAILABLE_BADGE)
                    };
                    let btn_key = indexed_review_key(KEY_AUDITION_SLOT_BTN_BASE, slot.index());
                    let btn = ButtonDesc::new(Rect::ZERO, label.clone())
                        .with_variant(if active {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        })
                        .compact()
                        .with_accessible_name(label.clone());
                    row.button_action(btn_key, btn, ProposalReviewAction::SwitchAuditionSlot(slot));
                    row.declare_semantic(btn_key, Role::Button, label);
                }
            },
        );
    });
    view.declare_semantic(KEY_AUDITION_BAR, Role::Group, COPY_ACC_AUDITION_BAR);
}

fn build_proposal_card(
    proposal: &ProposalOption,
    card_idx: usize,
    active: bool,
    metrics: ProposalReviewViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let card_key = indexed_review_key(KEY_PROPOSAL_CARD_BASE, card_idx);
    let card_fill = if active {
        Token::ACCENT_SOFT.raw()
    } else {
        Token::SURFACE_RAISED.raw()
    };
    let mut card_desc = RawNodeDesc::container()
        .column()
        .fill(card_fill)
        .padding(Edges::ltrb(
            if metrics.narrow { 8.0 } else { 10.0 },
            if metrics.narrow { 6.0 } else { 8.0 },
            if metrics.narrow { 8.0 } else { 10.0 },
            if metrics.narrow { 6.0 } else { 8.0 },
        ))
        .gap(4.0);
    card_desc = if metrics.card_columns == 3 {
        card_desc.width(Dim::px(metrics.card_width_px))
    } else {
        card_desc.width(Dim::percent(100.0))
    };

    view.container(card_key, card_desc, |card| {
        let head = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        card.container(
            indexed_review_key(proposal_review_key("daw_collab_card_head"), card_idx),
            head,
            |row| {
                row.badge(
                    indexed_review_key(proposal_review_key("daw_collab_card_slot"), card_idx),
                    BadgeDesc::label(proposal.slot.label()),
                );
                row.text(
                    indexed_review_key(proposal_review_key("daw_collab_card_title"), card_idx),
                    proposal.title.clone(),
                    TextStyle::sized(if metrics.narrow { 12.0 } else { 13.0 }),
                );
                if active {
                    row.badge(
                        indexed_review_key(proposal_review_key("daw_collab_card_active"), card_idx),
                        BadgeDesc::label(COPY_SLOT_ACTIVE_BADGE),
                    );
                }
            },
        );

        card.text(
            indexed_review_key(proposal_review_key("daw_collab_card_music_sum"), card_idx),
            proposal.musical_summary.clone(),
            TextStyle::sized(11.0),
        );

        let summary_line = format_proposal_track_and_clip_summary(
            proposal.card_summary.affected_tracks,
            proposal.card_summary.added_clips,
            proposal.card_summary.edited_clips,
            proposal.card_summary.note_changes,
            proposal.card_summary.param_changes,
        );
        card.text(
            indexed_review_key(proposal_review_key("daw_collab_card_counts"), card_idx),
            summary_line,
            TextStyle::sized(10.0),
        );

        let badge_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        card.container(
            indexed_review_key(proposal_review_key("daw_collab_card_indicators"), card_idx),
            badge_row,
            |row| {
                for (ind_idx, ind) in proposal.acoustic_indicators.iter().enumerate() {
                    row.badge(
                        indexed_review_key(
                            proposal_review_key("daw_collab_card_ind"),
                            card_idx * 16 + ind_idx,
                        ),
                        BadgeDesc::label(ind.label.clone()),
                    );
                }
                let btn_label = if active {
                    COPY_CARD_AUDITIONING
                } else {
                    COPY_CARD_CLICK_TO_AUDITION
                };
                let btn_key = indexed_review_key(KEY_PROPOSAL_CARD_SELECT_BTN_BASE, card_idx);
                let btn = ButtonDesc::new(Rect::ZERO, btn_label)
                    .with_variant(if active {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(format!("{} {}", proposal.slot.label(), btn_label));
                row.button_action(
                    btn_key,
                    btn,
                    ProposalReviewAction::SwitchAuditionSlot(proposal.slot),
                );
                row.declare_semantic(btn_key, Role::Button, btn_label);
            },
        );
    });
}

fn build_diff_entry_row(
    entry: &DiffEntry,
    row_idx: usize,
    selected: bool,
    theme: ThemeKind,
    metrics: ProposalReviewViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let row_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(if selected {
            Token::SURFACE_RAISED.raw()
        } else {
            Token::SURFACE_SUNKEN.raw()
        })
        .padding(Edges::ltrb(8.0, 5.0, 8.0, 5.0))
        .gap(4.0);

    view.container(
        indexed_review_key(proposal_review_key("daw_collab_diff_item_row"), row_idx),
        row_desc,
        |item| {
            let head = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(6.0);
            item.container(
                indexed_review_key(proposal_review_key("daw_collab_diff_item_head"), row_idx),
                head,
                |row| {
                    let toggle_label = if selected {
                        COPY_ITEM_SELECTED_MARK
                    } else {
                        COPY_ITEM_UNSELECTED_MARK
                    };
                    let btn_key = indexed_review_key(KEY_DIFF_ITEM_SELECT_BTN_BASE, row_idx);
                    let btn = ButtonDesc::new(Rect::ZERO, toggle_label)
                        .with_variant(if selected {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        })
                        .compact()
                        .with_accessible_name(format!("{toggle_label} {}", entry.title));
                    row.button_action(
                        btn_key,
                        btn,
                        ProposalReviewAction::ToggleDiffItemSelected(entry.item_id.clone()),
                    );
                    row.declare_semantic(btn_key, Role::Button, toggle_label);

                    row.badge(
                        indexed_review_key(
                            proposal_review_key("daw_collab_diff_item_kind"),
                            row_idx,
                        ),
                        BadgeDesc::label(ghost_change_label(entry.change_kind)),
                    );
                    row.text(
                        indexed_review_key(
                            proposal_review_key("daw_collab_diff_item_title"),
                            row_idx,
                        ),
                        entry.title.clone(),
                        TextStyle::sized(12.0),
                    );
                    row.text(
                        indexed_review_key(
                            proposal_review_key("daw_collab_diff_item_detail"),
                            row_idx,
                        ),
                        entry.detail.clone(),
                        TextStyle::sized(11.0),
                    );
                },
            );

            if let Some(compare) = &entry.param_compare {
                let param_row = RawNodeDesc::container()
                    .row()
                    .width(Dim::percent(100.0))
                    .gap(8.0);
                item.container(
                    indexed_review_key(proposal_review_key("daw_collab_param_row"), row_idx),
                    param_row,
                    |prow| {
                        prow.text(
                            indexed_review_key(
                                proposal_review_key("daw_collab_param_text"),
                                row_idx,
                            ),
                            format_param_before_after(&compare.before_label, &compare.after_label),
                            TextStyle::sized(10.0),
                        );
                        let canvas_key = indexed_review_key(KEY_DIFF_ITEM_BAR_CANVAS_BASE, row_idx);
                        let cmds = build_param_compare_bar_commands(
                            compare,
                            theme,
                            metrics.param_bar_size,
                        );
                        prow.canvas_draw_list(canvas_key, Some(metrics.param_bar_size), cmds);
                        prow.declare_semantic(canvas_key, Role::Canvas, COPY_ACC_PARAM_COMPARE);
                    },
                );
            }
        },
    );
}

fn build_track_diff_group(
    state: &ProposalReviewState,
    proposal_id: &str,
    group: &TrackDiffGroup,
    group_idx: usize,
    metrics: ProposalReviewViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let expanded = state.is_track_expanded(proposal_id, group.track_id);
    let (sel_count, total_count) = state.track_selection_counts(proposal_id, group.track_id);
    let all_selected = total_count > 0 && sel_count == total_count;
    let partial_selected = sel_count > 0 && sel_count < total_count;

    let group_key = indexed_review_key(KEY_DIFF_GROUP_PANEL_BASE, group_idx);
    let group_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(8.0, 6.0, 8.0, 6.0))
        .gap(5.0);

    view.container(group_key, group_desc, |panel| {
        let header = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        panel.container(
            indexed_review_key(proposal_review_key("daw_collab_group_head"), group_idx),
            header,
            |row| {
                let select_label = if all_selected {
                    COPY_TRACK_DESELECT_ALL
                } else if partial_selected {
                    COPY_TRACK_PARTIAL_SELECTED
                } else {
                    COPY_TRACK_SELECT_ALL
                };
                let sel_btn_key = indexed_review_key(KEY_DIFF_GROUP_SELECT_BTN_BASE, group_idx);
                let sel_btn = ButtonDesc::new(Rect::ZERO, select_label)
                    .with_variant(if all_selected {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(format!("{} {select_label}", group.track_name));
                row.button_action(
                    sel_btn_key,
                    sel_btn,
                    ProposalReviewAction::ToggleTrackSelected(group.track_id),
                );
                row.declare_semantic(sel_btn_key, Role::Button, select_label);

                row.text(
                    indexed_review_key(proposal_review_key("daw_collab_group_name"), group_idx),
                    group.track_name.clone(),
                    TextStyle::sized(13.0),
                );
                row.badge(
                    indexed_review_key(proposal_review_key("daw_collab_group_counts"), group_idx),
                    BadgeDesc::label(format_track_change_counts(
                        group.added_count,
                        group.modified_count,
                        group.removed_count,
                    )),
                );

                let strip_key = indexed_review_key(
                    proposal_review_key("daw_collab_group_ghost_strip"),
                    group_idx,
                );
                let strip_cmds = build_ghost_change_strip_commands(
                    group.added_count,
                    group.modified_count,
                    group.removed_count,
                    state.theme,
                    metrics.ghost_strip_size,
                );
                row.canvas_draw_list(strip_key, Some(metrics.ghost_strip_size), strip_cmds);
                row.declare_semantic(strip_key, Role::Canvas, COPY_ACC_GHOST_STRIP);

                let expand_label = if expanded {
                    COPY_TRACK_COLLAPSE
                } else {
                    COPY_TRACK_EXPAND
                };
                let exp_btn_key = indexed_review_key(KEY_DIFF_GROUP_EXPAND_BTN_BASE, group_idx);
                let exp_btn = ButtonDesc::new(Rect::ZERO, expand_label)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(format!("{} {expand_label}", group.track_name));
                row.button_action(
                    exp_btn_key,
                    exp_btn,
                    ProposalReviewAction::ToggleTrackExpanded(group.track_id),
                );
                row.declare_semantic(exp_btn_key, Role::Button, expand_label);
            },
        );

        if expanded {
            let note_clip_entries: Vec<(usize, &DiffEntry)> = group
                .entries
                .iter()
                .enumerate()
                .filter(|(_, e)| e.category == DiffEntryCategory::NoteAndClip)
                .collect();
            let param_entries: Vec<(usize, &DiffEntry)> = group
                .entries
                .iter()
                .enumerate()
                .filter(|(_, e)| e.category == DiffEntryCategory::ToneAndMixParam)
                .collect();

            if !note_clip_entries.is_empty() {
                panel.text(
                    indexed_review_key(proposal_review_key("daw_collab_group_note_sub"), group_idx),
                    COPY_NOTE_CLIP_SUBSECTION,
                    TextStyle::sized(11.0),
                );
                for (entry_idx, entry) in note_clip_entries {
                    let selected = state.is_item_selected(proposal_id, &entry.item_id);
                    build_diff_entry_row(
                        entry,
                        group_idx * 64 + entry_idx,
                        selected,
                        state.theme,
                        metrics,
                        panel,
                    );
                }
            }

            if !param_entries.is_empty() {
                panel.text(
                    indexed_review_key(
                        proposal_review_key("daw_collab_group_param_sub"),
                        group_idx,
                    ),
                    COPY_PARAM_SUBSECTION,
                    TextStyle::sized(11.0),
                );
                for (entry_idx, entry) in param_entries {
                    let selected = state.is_item_selected(proposal_id, &entry.item_id);
                    build_diff_entry_row(
                        entry,
                        group_idx * 64 + entry_idx,
                        selected,
                        state.theme,
                        metrics,
                        panel,
                    );
                }
            }
        }
    });
}

fn build_footer_action_bar(
    state: &ProposalReviewState,
    metrics: ProposalReviewViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let (selected_count, total_count) = state.active_selection_counts();
    let footer_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(
            if metrics.narrow { 8.0 } else { 12.0 },
            6.0,
            if metrics.narrow { 8.0 } else { 12.0 },
            6.0,
        ))
        .gap(if metrics.narrow { 6.0 } else { 8.0 });

    view.container(KEY_FOOTER_BAR, footer_desc, |footer| {
        footer.badge(
            proposal_review_key("daw_collab_footer_selected_count"),
            BadgeDesc::label(format_selected_count_summary(selected_count, total_count)),
        );

        let sel_all_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_SELECT_ALL)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(COPY_BTN_SELECT_ALL);
        footer.button_action(
            KEY_SELECT_ALL_BTN,
            sel_all_btn,
            ProposalReviewAction::SelectAllItems,
        );
        footer.declare_semantic(KEY_SELECT_ALL_BTN, Role::Button, COPY_BTN_SELECT_ALL);

        let sel_none_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_CLEAR_SELECTION)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(COPY_BTN_CLEAR_SELECTION);
        footer.button_action(
            KEY_SELECT_NONE_BTN,
            sel_none_btn,
            ProposalReviewAction::ClearSelectedItems,
        );
        footer.declare_semantic(KEY_SELECT_NONE_BTN, Role::Button, COPY_BTN_CLEAR_SELECTION);

        let accept_all_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_ACCEPT_ALL)
            .with_variant(ButtonVariant::Primary)
            .compact()
            .with_accessible_name(COPY_BTN_ACCEPT_ALL);
        footer.button_action(
            KEY_ACCEPT_ALL_BTN,
            accept_all_btn,
            ProposalReviewAction::AcceptAllChanges,
        );
        footer.declare_semantic(KEY_ACCEPT_ALL_BTN, Role::Button, COPY_BTN_ACCEPT_ALL);

        let accept_sel_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_ACCEPT_SELECTED)
            .with_variant(if selected_count > 0 {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Subtle
            })
            .compact()
            .with_accessible_name(COPY_BTN_ACCEPT_SELECTED);
        footer.button_action(
            KEY_ACCEPT_SELECTED_BTN,
            accept_sel_btn,
            ProposalReviewAction::AcceptSelectedChanges,
        );
        footer.declare_semantic(
            KEY_ACCEPT_SELECTED_BTN,
            Role::Button,
            COPY_BTN_ACCEPT_SELECTED,
        );

        let rollback_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_ROLLBACK_ALL)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(COPY_BTN_ROLLBACK_ALL);
        footer.button_action(
            KEY_ROLLBACK_ALL_BTN,
            rollback_btn,
            ProposalReviewAction::RollbackAllProposals,
        );
        footer.declare_semantic(KEY_ROLLBACK_ALL_BTN, Role::Button, COPY_BTN_ROLLBACK_ALL);
    });
    view.declare_semantic(KEY_FOOTER_BAR, Role::Group, COPY_ACC_FOOTER_ACTIONS);
}

pub fn build_collab_proposal_review_panel(
    state: &ProposalReviewState,
    metrics: ProposalReviewViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let pad = if metrics.narrow { 8.0 } else { 12.0 };
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.width_logical))
        .height(Dim::px(metrics.height_logical))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(pad, pad, pad, pad))
        .gap(if metrics.narrow { 6.0 } else { 8.0 });

    view.container(KEY_PROPOSAL_REVIEW_ROOT, root_desc, |root| {
        build_audition_switcher_bar(state, metrics, root);

        if !state.has_proposals() {
            let empty_desc = RawNodeDesc::container()
                .column()
                .width(Dim::percent(100.0))
                .flex_grow(1.0)
                .fill(Token::SURFACE_RAISED.raw())
                .padding(Edges::ltrb(16.0, 16.0, 16.0, 16.0))
                .gap(6.0);
            root.container(KEY_EMPTY_STATE_CARD, empty_desc, |card| {
                card.text(
                    proposal_review_key("daw_collab_empty_title"),
                    COPY_EMPTY_TITLE,
                    TextStyle::sized(14.0),
                );
                card.text(
                    proposal_review_key("daw_collab_empty_hint"),
                    COPY_EMPTY_HINT,
                    TextStyle::sized(12.0),
                );
            });
        } else {
            let cards_desc = if metrics.card_columns == 3 {
                RawNodeDesc::container()
                    .row()
                    .width(Dim::percent(100.0))
                    .gap(8.0)
            } else {
                RawNodeDesc::container()
                    .column()
                    .width(Dim::percent(100.0))
                    .gap(6.0)
            };
            root.container(KEY_PROPOSAL_CARDS_ROW, cards_desc, |cards| {
                for (idx, proposal) in state.proposals.iter().take(3).enumerate() {
                    let active = state.active_slot == proposal.slot;
                    build_proposal_card(proposal, idx, active, metrics, cards);
                }
            });
            root.declare_semantic(KEY_PROPOSAL_CARDS_ROW, Role::Group, COPY_ACC_PROPOSAL_CARDS);

            root.divider(
                proposal_review_key("daw_collab_review_divider"),
                DividerDesc::rule(),
            );

            let scroll_cfg = ScrollViewConfig {
                desc: Some(
                    RawNodeDesc::container()
                        .column()
                        .width(Dim::percent(100.0))
                        .flex_grow(1.0)
                        .gap(6.0),
                ),
                ..ScrollViewConfig::vertical()
            };
            root.scroll_view(KEY_DIFF_LIST_SCROLL, scroll_cfg, |sv| {
                sv.text(
                    proposal_review_key("daw_collab_diff_section_title"),
                    COPY_CARD_DIFF_SECTION_TITLE,
                    TextStyle::sized(13.0),
                );
                if let Some(active) = state.active_proposal() {
                    for (group_idx, group) in active.track_groups.iter().enumerate() {
                        build_track_diff_group(
                            state,
                            &active.proposal_id,
                            group,
                            group_idx,
                            metrics,
                            sv,
                        );
                    }
                } else {
                    sv.text(
                        proposal_review_key("daw_collab_baseline_hint"),
                        COPY_BASELINE_REVIEW_HINT,
                        TextStyle::sized(12.0),
                    );
                }
            });
            root.declare_semantic(KEY_DIFF_LIST_SCROLL, Role::Group, COPY_ACC_DIFF_LIST);
        }

        build_footer_action_bar(state, metrics, root);

        root.text(
            KEY_STATUS_LINE,
            state.status_message.clone(),
            TextStyle::sized(11.0),
        );
    });
    view.declare_semantic(KEY_PROPOSAL_REVIEW_ROOT, Role::Group, COPY_ACC_ROOT_PANEL);
}
