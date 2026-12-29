use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, ScrollViewConfig, TextStyle,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::project_archive::copy::{
    COPY_ACC_DEDUP_CANVAS, COPY_ACC_RELOC_DIALOG, COPY_ACC_ROOT_PANEL, COPY_CONFIRM_BTN_SAVE,
    COPY_CONFIRM_COMPAT_OFF, COPY_CONFIRM_COMPAT_ON, COPY_CONFIRM_DEDUP_BAR_LABEL,
    COPY_CONFIRM_DESC, COPY_CONFIRM_SAVING, COPY_CONFIRM_TITLE, COPY_META_BTN_SAVE,
    COPY_META_CLEAN_BADGE, COPY_META_DIRTY_BADGE, COPY_META_EMPTY_VALUE, COPY_META_FIELD_AUTHOR,
    COPY_META_FIELD_BPM, COPY_META_FIELD_COPYRIGHT, COPY_META_FIELD_ISRC, COPY_META_FIELD_KEY,
    COPY_META_FIELD_NOTES, COPY_META_FIELD_PRODUCER, COPY_META_FIELD_TAGS, COPY_META_FIELD_TITLE,
    COPY_META_TITLE, COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE, COPY_RELOC_BTN_BATCH_APPLY,
    COPY_RELOC_BTN_MANUAL_REPLACE, COPY_RELOC_BTN_PLACEHOLDER_ALL, COPY_RELOC_BTN_SCAN,
    COPY_RELOC_BTN_SILENT, COPY_RELOC_BTN_USE_CANDIDATE, COPY_RELOC_CONFLICT_BADGE,
    COPY_RELOC_DECISION_AUTO, COPY_RELOC_DECISION_MANUAL, COPY_RELOC_DECISION_SELECTED,
    COPY_RELOC_DECISION_SILENT, COPY_RELOC_EMPTY, COPY_RELOC_NO_CANDIDATE, COPY_RELOC_TITLE,
    COPY_TAB_CONFIRM, COPY_TAB_METADATA, COPY_TAB_RELOCATOR, COPY_THEME_DARK, COPY_THEME_LIGHT,
    format_bytes_human, format_dedup_summary, format_duration_ms, format_match_kind,
    format_missing_count, format_missing_reason, format_source_format,
};
use crate::views::project_archive::state::ProjectArchiveViewState;
use crate::views::project_archive::types::{
    ArchiveDialogTab, KEY_ARCHIVE_DEDUP_CANVAS, KEY_ARCHIVE_HEADER, KEY_ARCHIVE_ROOT,
    KEY_ARCHIVE_SCROLL, KEY_ARCHIVE_STATUS_TEXT, KEY_ARCHIVE_TAB_ROW, KEY_CONFIRM_COMPAT_BTN,
    KEY_CONFIRM_PANEL, KEY_CONFIRM_SAVE_BTN, KEY_METADATA_PANEL, KEY_METADATA_SAVE_BTN,
    KEY_RELOC_BATCH_APPLY_BTN, KEY_RELOC_MANUAL_BTN_BASE, KEY_RELOC_PLACEHOLDER_ALL_BTN,
    KEY_RELOC_ROW_BASE, KEY_RELOC_SCAN_BTN, KEY_RELOC_SILENT_BTN_BASE, KEY_RELOC_USE_CAND_BTN_BASE,
    KEY_RELOCATOR_DIALOG, KEY_TAB_CONFIRM_BTN, KEY_TAB_METADATA_BTN, KEY_TAB_RELOCATOR_BTN,
    ProjectArchiveAction, ProjectArchiveViewportMetrics, RelocationRowDecision, archive_view_key,
    indexed_archive_key,
};
use crate::views::tracks::is_dark_theme;

pub fn build_dedup_savings_bar_commands(
    state: &ProjectArchiveViewState,
    canvas_w: f32,
    canvas_h: f32,
) -> Vec<Draw2dCommand> {
    let dark = is_dark_theme(state.theme);
    let bg = if dark {
        Draw2dColor::Rgba([24, 28, 38, 255])
    } else {
        Draw2dColor::Rgba([236, 240, 246, 255])
    };
    let border = if dark {
        Draw2dColor::Rgba([62, 70, 88, 255])
    } else {
        Draw2dColor::Rgba([194, 202, 216, 255])
    };
    let stored_color = if dark {
        Draw2dColor::Rgba([76, 152, 236, 255])
    } else {
        Draw2dColor::Rgba([42, 118, 206, 255])
    };
    let saved_color = if dark {
        Draw2dColor::Rgba([62, 198, 134, 255])
    } else {
        Draw2dColor::Rgba([28, 152, 96, 255])
    };

    let inner_w = (canvas_w - 4.0).max(0.0);
    let inner_h = (canvas_h - 4.0).max(0.0);
    let saved_ratio = state.confirm.saved_ratio();
    let stored_ratio = if state.confirm.total_logical_bytes == 0 {
        0.0
    } else {
        (1.0 - saved_ratio).clamp(0.0, 1.0)
    };
    let stored_w = inner_w * stored_ratio;
    let saved_w = inner_w * saved_ratio;

    let mut cmds = Vec::with_capacity(4);
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, canvas_w, canvas_h),
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    if stored_w > 0.5 {
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(2.0, 2.0, stored_w, inner_h),
            fill: stored_color,
            stroke: stored_color,
            stroke_width: 0.0,
            opacity: 0.92,
        });
    }
    if saved_w > 0.5 {
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(2.0 + stored_w, 2.0, saved_w, inner_h),
            fill: saved_color,
            stroke: saved_color,
            stroke_width: 0.0,
            opacity: 0.92,
        });
    }
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(2.0 + stored_w, 1.0),
        end: Vec2::new(2.0 + stored_w, (canvas_h - 1.0).max(1.0)),
        color: border,
        width: 1.0,
        opacity: 0.85,
    });
    cmds
}

pub fn build_archive_confirm_section(
    state: &ProjectArchiveViewState,
    metrics: ProjectArchiveViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let pad = if metrics.narrow { 8.0 } else { 12.0 };
    let panel_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(pad, pad, pad, pad))
        .gap(if metrics.narrow { 6.0 } else { 8.0 });

    view.container(KEY_CONFIRM_PANEL, panel_desc, |panel| {
        panel.text(
            archive_view_key("daw_m8_confirm_title"),
            COPY_CONFIRM_TITLE,
            TextStyle::sized(if metrics.narrow { 13.0 } else { 15.0 }),
        );
        panel.text(
            archive_view_key("daw_m8_confirm_desc"),
            COPY_CONFIRM_DESC,
            TextStyle::sized(11.0),
        );

        let badge_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        panel.container(
            archive_view_key("daw_m8_confirm_badges"),
            badge_row,
            |row| {
                row.badge(
                    archive_view_key("daw_m8_confirm_format_badge"),
                    BadgeDesc::label(format_source_format(state.confirm.source_format)),
                );
                row.badge(
                    archive_view_key("daw_m8_confirm_stored_badge"),
                    BadgeDesc::label(format!(
                        "实际占用 {}",
                        format_bytes_human(state.confirm.total_stored_bytes)
                    )),
                );
                row.badge(
                    archive_view_key("daw_m8_confirm_saved_badge"),
                    BadgeDesc::label(format!(
                        "去重节省 {}",
                        format_bytes_human(state.confirm.saved_bytes)
                    )),
                );
            },
        );

        panel.text(
            archive_view_key("daw_m8_confirm_summary"),
            format_dedup_summary(
                state.confirm.total_asset_refs,
                state.confirm.unique_content_blocks,
                state.confirm.saved_bytes,
            ),
            TextStyle::sized(11.0),
        );

        panel.text(
            archive_view_key("daw_m8_confirm_bar_label"),
            COPY_CONFIRM_DEDUP_BAR_LABEL,
            TextStyle::sized(10.0),
        );
        let cmds = build_dedup_savings_bar_commands(
            state,
            metrics.dedup_bar_size.x,
            metrics.dedup_bar_size.y,
        );
        panel.canvas_draw_list(KEY_ARCHIVE_DEDUP_CANVAS, Some(metrics.dedup_bar_size), cmds);
        panel.declare_semantic(
            KEY_ARCHIVE_DEDUP_CANVAS,
            Role::Canvas,
            COPY_ACC_DEDUP_CANVAS,
        );

        let action_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        panel.container(
            archive_view_key("daw_m8_confirm_actions"),
            action_row,
            |row| {
                let compat_label = if state.confirm.write_legacy_compat {
                    COPY_CONFIRM_COMPAT_ON
                } else {
                    COPY_CONFIRM_COMPAT_OFF
                };
                let compat_btn = ButtonDesc::new(Rect::ZERO, compat_label)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(compat_label);
                row.button_action(
                    KEY_CONFIRM_COMPAT_BTN,
                    compat_btn,
                    ProjectArchiveAction::ToggleLegacyCompat,
                );
                row.declare_semantic(KEY_CONFIRM_COMPAT_BTN, Role::Button, compat_label);

                let save_label = if state.confirm.is_saving {
                    COPY_CONFIRM_SAVING
                } else {
                    COPY_CONFIRM_BTN_SAVE
                };
                let save_btn = ButtonDesc::new(Rect::ZERO, save_label)
                    .with_variant(ButtonVariant::Primary)
                    .compact()
                    .with_accessible_name(save_label);
                row.button_action(
                    KEY_CONFIRM_SAVE_BTN,
                    save_btn,
                    ProjectArchiveAction::ConfirmArchiveSave,
                );
                row.declare_semantic(KEY_CONFIRM_SAVE_BTN, Role::Button, save_label);
            },
        );
    });
    view.declare_semantic(KEY_CONFIRM_PANEL, Role::Group, COPY_CONFIRM_TITLE);
}

fn display_or_empty(value: &str) -> &str {
    if value.trim().is_empty() {
        COPY_META_EMPTY_VALUE
    } else {
        value
    }
}

pub fn build_metadata_editor_section(
    state: &ProjectArchiveViewState,
    metrics: ProjectArchiveViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let pad = if metrics.narrow { 8.0 } else { 12.0 };
    let panel_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(pad, pad, pad, pad))
        .gap(if metrics.narrow { 5.0 } else { 7.0 });

    view.container(KEY_METADATA_PANEL, panel_desc, |panel| {
        let header_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        panel.container(archive_view_key("daw_m8_meta_header"), header_row, |row| {
            row.text(
                archive_view_key("daw_m8_meta_title"),
                COPY_META_TITLE,
                TextStyle::sized(if metrics.narrow { 13.0 } else { 15.0 }),
            );
            row.badge(
                archive_view_key("daw_m8_meta_dirty_badge"),
                BadgeDesc::label(if state.metadata.dirty {
                    COPY_META_DIRTY_BADGE
                } else {
                    COPY_META_CLEAN_BADGE
                }),
            );
        });

        let tags_joined = if state.metadata.custom_tags.is_empty() {
            COPY_META_EMPTY_VALUE.to_owned()
        } else {
            state.metadata.custom_tags.join("、")
        };

        let rows = [
            (
                COPY_META_FIELD_TITLE,
                display_or_empty(&state.metadata.title),
            ),
            (
                COPY_META_FIELD_AUTHOR,
                display_or_empty(&state.metadata.author),
            ),
            (
                COPY_META_FIELD_PRODUCER,
                display_or_empty(&state.metadata.producer),
            ),
            (
                COPY_META_FIELD_KEY,
                display_or_empty(&state.metadata.key_signature),
            ),
            (
                COPY_META_FIELD_BPM,
                display_or_empty(&state.metadata.bpm_summary),
            ),
            (
                COPY_META_FIELD_COPYRIGHT,
                display_or_empty(&state.metadata.copyright),
            ),
            (COPY_META_FIELD_ISRC, display_or_empty(&state.metadata.isrc)),
            (COPY_META_FIELD_TAGS, tags_joined.as_str()),
            (
                COPY_META_FIELD_NOTES,
                display_or_empty(&state.metadata.production_notes),
            ),
        ];

        for (idx, (label, val)) in rows.iter().enumerate() {
            panel.text(
                indexed_archive_key(archive_view_key("daw_m8_meta_field_row"), idx),
                format!("{label}：{val}"),
                TextStyle::sized(11.0),
            );
        }

        let save_btn = ButtonDesc::new(Rect::ZERO, COPY_META_BTN_SAVE)
            .with_variant(ButtonVariant::Primary)
            .compact()
            .with_accessible_name(COPY_META_BTN_SAVE);
        panel.button_action(
            KEY_METADATA_SAVE_BTN,
            save_btn,
            ProjectArchiveAction::SaveMetadata,
        );
        panel.declare_semantic(KEY_METADATA_SAVE_BTN, Role::Button, COPY_META_BTN_SAVE);
    });
    view.declare_semantic(KEY_METADATA_PANEL, Role::Group, COPY_META_TITLE);
}

fn decision_badge_label(decision: &RelocationRowDecision) -> &'static str {
    match decision {
        RelocationRowDecision::AutoBest => COPY_RELOC_DECISION_AUTO,
        RelocationRowDecision::SelectedCandidate(_) => COPY_RELOC_DECISION_SELECTED,
        RelocationRowDecision::ManualReplace(_) => COPY_RELOC_DECISION_MANUAL,
        RelocationRowDecision::SilentPlaceholder => COPY_RELOC_DECISION_SILENT,
    }
}

pub fn build_missing_asset_relocator_dialog(
    state: &ProjectArchiveViewState,
    metrics: ProjectArchiveViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let pad = if metrics.narrow { 8.0 } else { 12.0 };
    let dialog_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(pad, pad, pad, pad))
        .gap(if metrics.narrow { 6.0 } else { 8.0 });

    view.container(KEY_RELOCATOR_DIALOG, dialog_desc, |dialog| {
        let header_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        dialog.container(archive_view_key("daw_m8_reloc_header"), header_row, |row| {
            row.text(
                archive_view_key("daw_m8_reloc_title"),
                COPY_RELOC_TITLE,
                TextStyle::sized(if metrics.narrow { 13.0 } else { 15.0 }),
            );
            row.badge(
                archive_view_key("daw_m8_reloc_count_badge"),
                BadgeDesc::label(format_missing_count(
                    state.missing_rows.len(),
                    state.scanned_file_count,
                )),
            );
        });

        let toolbar_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        dialog.container(
            archive_view_key("daw_m8_reloc_toolbar"),
            toolbar_row,
            |bar| {
                let scan_btn = ButtonDesc::new(Rect::ZERO, COPY_RELOC_BTN_SCAN)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_RELOC_BTN_SCAN);
                bar.button_action(
                    KEY_RELOC_SCAN_BTN,
                    scan_btn,
                    ProjectArchiveAction::TriggerScanSearchDirs,
                );
                bar.declare_semantic(KEY_RELOC_SCAN_BTN, Role::Button, COPY_RELOC_BTN_SCAN);

                let batch_btn = ButtonDesc::new(Rect::ZERO, COPY_RELOC_BTN_BATCH_APPLY)
                    .with_variant(ButtonVariant::Primary)
                    .compact()
                    .with_accessible_name(COPY_RELOC_BTN_BATCH_APPLY);
                bar.button_action(
                    KEY_RELOC_BATCH_APPLY_BTN,
                    batch_btn,
                    ProjectArchiveAction::ApplyBatchRelocation,
                );
                bar.declare_semantic(
                    KEY_RELOC_BATCH_APPLY_BTN,
                    Role::Button,
                    COPY_RELOC_BTN_BATCH_APPLY,
                );

                let silent_all_btn = ButtonDesc::new(Rect::ZERO, COPY_RELOC_BTN_PLACEHOLDER_ALL)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_RELOC_BTN_PLACEHOLDER_ALL);
                bar.button_action(
                    KEY_RELOC_PLACEHOLDER_ALL_BTN,
                    silent_all_btn,
                    ProjectArchiveAction::OpenAllWithSilentPlaceholders,
                );
                bar.declare_semantic(
                    KEY_RELOC_PLACEHOLDER_ALL_BTN,
                    Role::Button,
                    COPY_RELOC_BTN_PLACEHOLDER_ALL,
                );
            },
        );

        if state.missing_rows.is_empty() {
            dialog.text(
                archive_view_key("daw_m8_reloc_empty"),
                COPY_RELOC_EMPTY,
                TextStyle::sized(12.0),
            );
            return;
        }

        for (idx, row) in state.missing_rows.iter().enumerate() {
            let row_key = indexed_archive_key(KEY_RELOC_ROW_BASE, idx);
            let card_desc = RawNodeDesc::container()
                .column()
                .width(Dim::percent(100.0))
                .fill(Token::SURFACE_SUNKEN.raw())
                .padding(Edges::ltrb(8.0, 6.0, 8.0, 6.0))
                .gap(4.0);
            dialog.container(row_key, card_desc, |card| {
                let top_desc = RawNodeDesc::container()
                    .row()
                    .width(Dim::percent(100.0))
                    .gap(6.0);
                card.container(
                    indexed_archive_key(archive_view_key("daw_m8_reloc_row_top"), idx),
                    top_desc,
                    |top| {
                        top.text(
                            indexed_archive_key(archive_view_key("daw_m8_reloc_row_name"), idx),
                            row.original_name.clone(),
                            TextStyle::sized(12.0),
                        );
                        top.badge(
                            indexed_archive_key(archive_view_key("daw_m8_reloc_row_reason"), idx),
                            BadgeDesc::label(format_missing_reason(&row.reason)),
                        );
                        top.badge(
                            indexed_archive_key(archive_view_key("daw_m8_reloc_row_decision"), idx),
                            BadgeDesc::label(decision_badge_label(&row.decision)),
                        );
                        if row.has_conflict {
                            top.badge(
                                indexed_archive_key(
                                    archive_view_key("daw_m8_reloc_row_conflict"),
                                    idx,
                                ),
                                BadgeDesc::label(COPY_RELOC_CONFLICT_BADGE),
                            );
                        }
                    },
                );

                let tracks_text = if row.referencing_track_names.is_empty() {
                    "未绑定轨道".to_owned()
                } else {
                    row.referencing_track_names.join("、")
                };
                card.text(
                    indexed_archive_key(archive_view_key("daw_m8_reloc_row_meta"), idx),
                    format!(
                        "引用轨道：{} | 时长：{} | 采样率：{} 赫兹",
                        tracks_text,
                        format_duration_ms(row.expected_duration_ms),
                        row.expected_sample_rate_hz
                    ),
                    TextStyle::sized(10.0),
                );

                if row.candidates.is_empty() {
                    card.text(
                        indexed_archive_key(archive_view_key("daw_m8_reloc_row_nocand"), idx),
                        COPY_RELOC_NO_CANDIDATE,
                        TextStyle::sized(10.0),
                    );
                } else if let Some(best) = row.candidates.first() {
                    card.text(
                        indexed_archive_key(archive_view_key("daw_m8_reloc_row_best"), idx),
                        format!(
                            "推荐候选：{}（{}，匹配分 {}，大小 {}）",
                            best.file_name,
                            format_match_kind(best.match_kind),
                            best.score,
                            format_bytes_human(best.byte_len)
                        ),
                        TextStyle::sized(10.0),
                    );
                }

                let btn_row = RawNodeDesc::container()
                    .row()
                    .width(Dim::percent(100.0))
                    .gap(6.0);
                card.container(
                    indexed_archive_key(archive_view_key("daw_m8_reloc_row_btns"), idx),
                    btn_row,
                    |btns| {
                        if let Some(first_cand) = row.candidates.first() {
                            let use_key = indexed_archive_key(KEY_RELOC_USE_CAND_BTN_BASE, idx);
                            let use_btn = ButtonDesc::new(Rect::ZERO, COPY_RELOC_BTN_USE_CANDIDATE)
                                .with_variant(ButtonVariant::Primary)
                                .compact()
                                .with_accessible_name(COPY_RELOC_BTN_USE_CANDIDATE);
                            btns.button_action(
                                use_key,
                                use_btn,
                                ProjectArchiveAction::SelectCandidate {
                                    asset_id: row.asset_id,
                                    candidate_index: first_cand.candidate_index,
                                },
                            );
                            btns.declare_semantic(
                                use_key,
                                Role::Button,
                                COPY_RELOC_BTN_USE_CANDIDATE,
                            );
                        }

                        let manual_key = indexed_archive_key(KEY_RELOC_MANUAL_BTN_BASE, idx);
                        let manual_btn = ButtonDesc::new(Rect::ZERO, COPY_RELOC_BTN_MANUAL_REPLACE)
                            .with_variant(ButtonVariant::Subtle)
                            .compact()
                            .with_accessible_name(COPY_RELOC_BTN_MANUAL_REPLACE);
                        btns.button_action(
                            manual_key,
                            manual_btn,
                            ProjectArchiveAction::RequestManualReplace {
                                asset_id: row.asset_id,
                                replacement_path: None,
                            },
                        );
                        btns.declare_semantic(
                            manual_key,
                            Role::Button,
                            COPY_RELOC_BTN_MANUAL_REPLACE,
                        );

                        let silent_key = indexed_archive_key(KEY_RELOC_SILENT_BTN_BASE, idx);
                        let silent_btn = ButtonDesc::new(Rect::ZERO, COPY_RELOC_BTN_SILENT)
                            .with_variant(ButtonVariant::Subtle)
                            .compact()
                            .with_accessible_name(COPY_RELOC_BTN_SILENT);
                        btns.button_action(
                            silent_key,
                            silent_btn,
                            ProjectArchiveAction::MarkSilentPlaceholder {
                                asset_id: row.asset_id,
                            },
                        );
                        btns.declare_semantic(silent_key, Role::Button, COPY_RELOC_BTN_SILENT);
                    },
                );
            });
        }
    });
    view.declare_semantic(KEY_RELOCATOR_DIALOG, Role::Group, COPY_ACC_RELOC_DIALOG);
}

pub fn build_project_archive_panel(
    state: &ProjectArchiveViewState,
    metrics: ProjectArchiveViewportMetrics,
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

    view.container(KEY_ARCHIVE_ROOT, root_desc, |root| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        root.container(KEY_ARCHIVE_HEADER, header_desc, |header| {
            header.text(
                archive_view_key("daw_m8_root_title"),
                COPY_PANEL_TITLE,
                TextStyle::sized(if metrics.narrow { 14.0 } else { 16.0 }),
            );
            header.badge(
                archive_view_key("daw_m8_theme_badge"),
                BadgeDesc::label(if is_dark_theme(state.theme) {
                    COPY_THEME_DARK
                } else {
                    COPY_THEME_LIGHT
                }),
            );
        });

        root.text(
            archive_view_key("daw_m8_root_subtitle"),
            COPY_PANEL_SUBTITLE,
            TextStyle::sized(11.0),
        );

        let tab_row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        root.container(KEY_ARCHIVE_TAB_ROW, tab_row_desc, |tabs| {
            let tab_specs = [
                (
                    KEY_TAB_CONFIRM_BTN,
                    COPY_TAB_CONFIRM,
                    ArchiveDialogTab::ArchiveConfirm,
                ),
                (
                    KEY_TAB_METADATA_BTN,
                    COPY_TAB_METADATA,
                    ArchiveDialogTab::MetadataEditor,
                ),
                (
                    KEY_TAB_RELOCATOR_BTN,
                    COPY_TAB_RELOCATOR,
                    ArchiveDialogTab::MissingAssetRelocator,
                ),
            ];
            for (key, label, tab) in tab_specs {
                let variant = if state.active_tab == tab {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                };
                let btn = ButtonDesc::new(Rect::ZERO, label)
                    .with_variant(variant)
                    .compact()
                    .with_accessible_name(label);
                tabs.button_action(key, btn, ProjectArchiveAction::SelectTab(tab));
                tabs.declare_semantic(key, Role::Button, label);
            }
        });

        let scroll_cfg = ScrollViewConfig {
            desc: Some(
                RawNodeDesc::container()
                    .column()
                    .width(Dim::percent(100.0))
                    .flex_grow(1.0)
                    .gap(if metrics.narrow { 6.0 } else { 10.0 }),
            ),
            ..ScrollViewConfig::vertical()
        };
        root.scroll_view(KEY_ARCHIVE_SCROLL, scroll_cfg, |sv| {
            match state.active_tab {
                ArchiveDialogTab::ArchiveConfirm => {
                    build_archive_confirm_section(state, metrics, sv)
                }
                ArchiveDialogTab::MetadataEditor => {
                    build_metadata_editor_section(state, metrics, sv)
                }
                ArchiveDialogTab::MissingAssetRelocator => {
                    build_missing_asset_relocator_dialog(state, metrics, sv)
                }
            }
        });

        root.text(
            KEY_ARCHIVE_STATUS_TEXT,
            state.status_message.clone(),
            TextStyle::sized(11.0),
        );
    });
    view.declare_semantic(KEY_ARCHIVE_ROOT, Role::Group, COPY_ACC_ROOT_PANEL);
}
