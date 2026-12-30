use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, DividerDesc, RawNodeDesc, Role, ScrollViewConfig,
    TextStyle,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::{Rect, Vec2};

use crate::views::a11y_keymap_panel::cheatsheet::{
    build_cheatsheet_projection, build_keymap_workbench_draw_commands,
};
use crate::views::a11y_keymap_panel::copy::{
    COPY_ACC_BINDINGS_LIST, COPY_ACC_CAPTURE_DIALOG, COPY_ACC_PANEL_ROOT, COPY_ACC_PRESET_BAR,
    COPY_ACC_SCOPE_BAR, COPY_ACC_WORKBENCH_CANVAS, COPY_BADGE_CUSTOMIZED, COPY_BADGE_SHADOWED,
    COPY_BADGE_UNBOUND, COPY_BTN_CANCEL_RECORD, COPY_BTN_DISMISS_NOTICE, COPY_BTN_EXPORT,
    COPY_BTN_IMPORT, COPY_BTN_RECORD, COPY_BTN_REDO, COPY_BTN_RESET_ALL, COPY_BTN_RESET_SINGLE,
    COPY_BTN_RESOLVE_COEXIST, COPY_BTN_RESOLVE_REPLACE, COPY_BTN_RESOLVE_SWAP, COPY_BTN_UNDO,
    COPY_CAPTURE_PROMPT, COPY_EMPTY_RESULTS, COPY_FILTER_CLEAR_SEARCH, COPY_FILTER_CUSTOM_ONLY,
    COPY_FILTER_SHADOWED_ONLY, COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE, COPY_SCOPE_ALL,
    COPY_SECTION_BINDINGS, COPY_SECTION_FILTERS, COPY_SECTION_PRESETS, COPY_SECTION_SCOPES,
    format_conflict_headline, format_recording_target, format_reserved_blocked,
    format_search_badge, format_shadowing_hint,
};
use crate::views::a11y_keymap_panel::state::{
    A11yKeyChord, A11yKeyScope, A11yKeymapPanelAction, A11yKeymapPanelState, A11yPresetId,
    CaptureMode, ConflictResolutionStrategy, MIN_BUTTON_HIT_TARGET_PX, find_command_descriptor,
};
use crate::views::studio_theme::StudioThemeTokens;

pub const fn a11y_keymap_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const fn indexed_a11y_keymap_key(base: u64, index: usize) -> u64 {
    base ^ ((index as u64).wrapping_add(1).wrapping_mul(0x9e37_79b9))
}

pub const KEY_A11Y_KEYMAP_ROOT: u64 = a11y_keymap_key("daw_a11y_keymap_root");
pub const KEY_A11Y_KEYMAP_HEADER: u64 = a11y_keymap_key("daw_a11y_keymap_header");
pub const KEY_A11Y_KEYMAP_PRESET_BAR: u64 = a11y_keymap_key("daw_a11y_keymap_preset_bar");
pub const KEY_A11Y_KEYMAP_CAPTURE_BANNER: u64 = a11y_keymap_key("daw_a11y_keymap_capture_banner");
pub const KEY_A11Y_KEYMAP_SCOPE_BAR: u64 = a11y_keymap_key("daw_a11y_keymap_scope_bar");
pub const KEY_A11Y_KEYMAP_FILTER_BAR: u64 = a11y_keymap_key("daw_a11y_keymap_filter_bar");
pub const KEY_A11Y_KEYMAP_CANVAS: u64 = a11y_keymap_key("daw_a11y_keymap_workbench_canvas");
pub const KEY_A11Y_KEYMAP_BINDING_LIST: u64 = a11y_keymap_key("daw_a11y_keymap_binding_list");

pub const KEY_A11Y_KEYMAP_PRESET_BTN_BASE: u64 = a11y_keymap_key("daw_a11y_keymap_preset_btn");
pub const KEY_A11Y_KEYMAP_SCOPE_BTN_BASE: u64 = a11y_keymap_key("daw_a11y_keymap_scope_btn");
pub const KEY_A11Y_KEYMAP_RECORD_BTN_BASE: u64 = a11y_keymap_key("daw_a11y_keymap_record_btn");
pub const KEY_A11Y_KEYMAP_RESET_BTN_BASE: u64 = a11y_keymap_key("daw_a11y_keymap_reset_btn");

pub const KEY_A11Y_KEYMAP_UNDO_BTN: u64 = a11y_keymap_key("daw_a11y_keymap_undo_btn");
pub const KEY_A11Y_KEYMAP_REDO_BTN: u64 = a11y_keymap_key("daw_a11y_keymap_redo_btn");
pub const KEY_A11Y_KEYMAP_RESET_ALL_BTN: u64 = a11y_keymap_key("daw_a11y_keymap_reset_all_btn");
pub const KEY_A11Y_KEYMAP_EXPORT_BTN: u64 = a11y_keymap_key("daw_a11y_keymap_export_btn");
pub const KEY_A11Y_KEYMAP_IMPORT_BTN: u64 = a11y_keymap_key("daw_a11y_keymap_import_btn");
pub const KEY_A11Y_KEYMAP_CUSTOM_FILTER_BTN: u64 =
    a11y_keymap_key("daw_a11y_keymap_custom_filter_btn");
pub const KEY_A11Y_KEYMAP_SHADOW_FILTER_BTN: u64 =
    a11y_keymap_key("daw_a11y_keymap_shadow_filter_btn");
pub const KEY_A11Y_KEYMAP_CLEAR_SEARCH_BTN: u64 =
    a11y_keymap_key("daw_a11y_keymap_clear_search_btn");
pub const KEY_A11Y_KEYMAP_CONFLICT_SWAP_BTN: u64 =
    a11y_keymap_key("daw_a11y_keymap_conflict_swap_btn");
pub const KEY_A11Y_KEYMAP_CONFLICT_REPLACE_BTN: u64 =
    a11y_keymap_key("daw_a11y_keymap_conflict_replace_btn");
pub const KEY_A11Y_KEYMAP_CONFLICT_COEXIST_BTN: u64 =
    a11y_keymap_key("daw_a11y_keymap_conflict_coexist_btn");
pub const KEY_A11Y_KEYMAP_CAPTURE_CANCEL_BTN: u64 =
    a11y_keymap_key("daw_a11y_keymap_capture_cancel_btn");

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct A11yKeymapViewportMetrics {
    pub width_px: f32,
    pub height_px: f32,
    pub scale_factor: f32,
}

impl A11yKeymapViewportMetrics {
    #[must_use]
    pub const fn new(width_px: f32, height_px: f32, scale_factor: f32) -> Self {
        Self {
            width_px,
            height_px,
            scale_factor,
        }
    }

    #[must_use]
    pub fn is_compact(self) -> bool {
        self.width_px < 1120.0 || self.scale_factor >= 1.5
    }
}

fn accessible_button(label: impl Into<String>, variant: ButtonVariant, min_w: f32) -> ButtonDesc {
    let text = label.into();
    let safe_w = min_w.max(MIN_BUTTON_HIT_TARGET_PX);
    let safe_h = 28.0_f32.max(MIN_BUTTON_HIT_TARGET_PX);
    ButtonDesc::new(Rect::new(0.0, 0.0, safe_w, safe_h), text.clone())
        .with_variant(variant)
        .with_accessible_name(text)
}

pub fn build_a11y_keymap_panel_view(
    state: &A11yKeymapPanelState,
    metrics: A11yKeymapViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let tokens = StudioThemeTokens::for_theme(state.theme);
    let compact = metrics.is_compact();
    let pad = if compact { 10.0 } else { 14.0 };
    let root_w = metrics.width_px.max(680.0);
    let root_h = metrics.height_px.max(520.0);
    let projection = build_cheatsheet_projection(state);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(root_w))
        .height(Dim::px(root_h))
        .fill_rgba(tokens.surface.canvas.to_rgba_array())
        .padding(Edges::ltrb(pad, pad, pad, pad))
        .gap(8.0);

    view.container(KEY_A11Y_KEYMAP_ROOT, root_desc, |root| {
        build_header(state, &projection.summary_line, compact, tokens, root);
        root.divider(
            a11y_keymap_key("daw_a11y_keymap_div_1"),
            DividerDesc::rule(),
        );
        build_preset_bar(state, compact, tokens, root);
        build_capture_banner(state, tokens, root);
        build_scope_and_filter_bar(state, &projection.transfer_line, tokens, root);

        let canvas_w = (root_w - pad * 2.0).max(640.0);
        let canvas_h = if compact { 280.0 } else { 320.0 };
        let draw_frame = build_keymap_workbench_draw_commands(state, canvas_w, canvas_h);
        root.canvas_draw_list(
            KEY_A11Y_KEYMAP_CANVAS,
            Some(Vec2::new(canvas_w, canvas_h)),
            draw_frame.commands,
        );
        root.declare_semantic(
            KEY_A11Y_KEYMAP_CANVAS,
            Role::Group,
            COPY_ACC_WORKBENCH_CANVAS,
        );

        build_bindings_list(state, tokens, root);
        root.declare_semantic(KEY_A11Y_KEYMAP_ROOT, Role::Group, COPY_ACC_PANEL_ROOT);
    });
}

fn build_header(
    state: &A11yKeymapPanelState,
    summary_line: &str,
    compact: bool,
    tokens: &StudioThemeTokens,
    parent: &mut ViewBuilder<'_>,
) {
    let header_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill_rgba(tokens.surface.panel.to_rgba_array())
        .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
        .gap(6.0);

    parent.container(KEY_A11Y_KEYMAP_HEADER, header_desc, |header| {
        let top_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        header.container(
            a11y_keymap_key("daw_a11y_keymap_title_row"),
            top_row,
            |row| {
                row.text(
                    a11y_keymap_key("daw_a11y_keymap_title"),
                    COPY_PANEL_TITLE,
                    TextStyle::sized(if compact { 15.0 } else { 17.0 }),
                );
                row.badge(
                    a11y_keymap_key("daw_a11y_keymap_preset_badge"),
                    BadgeDesc::label(state.preset.label_zh()),
                );
                row.badge(
                    a11y_keymap_key("daw_a11y_keymap_summary_badge"),
                    BadgeDesc::label(summary_line.to_string()),
                );
                row.button_action(
                    KEY_A11Y_KEYMAP_UNDO_BTN,
                    accessible_button(
                        COPY_BTN_UNDO,
                        if state.can_undo() {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        },
                        56.0,
                    ),
                    A11yKeymapPanelAction::Undo,
                );
                row.button_action(
                    KEY_A11Y_KEYMAP_REDO_BTN,
                    accessible_button(
                        COPY_BTN_REDO,
                        if state.can_redo() {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        },
                        56.0,
                    ),
                    A11yKeymapPanelAction::Redo,
                );
                row.button_action(
                    KEY_A11Y_KEYMAP_EXPORT_BTN,
                    accessible_button(COPY_BTN_EXPORT, ButtonVariant::Subtle, 76.0),
                    A11yKeymapPanelAction::ExportConfig,
                );
                row.button_action(
                    KEY_A11Y_KEYMAP_IMPORT_BTN,
                    accessible_button(COPY_BTN_IMPORT, ButtonVariant::Subtle, 76.0),
                    A11yKeymapPanelAction::ImportConfig(state.export_config_json()),
                );
            },
        );

        if !compact {
            header.text(
                a11y_keymap_key("daw_a11y_keymap_subtitle"),
                COPY_PANEL_SUBTITLE,
                TextStyle::sized(12.0),
            );
        }

        header.badge(
            a11y_keymap_key("daw_a11y_keymap_status_notice"),
            BadgeDesc::label(state.status_notice.clone()),
        );
    });
}

fn build_preset_bar(
    state: &A11yKeymapPanelState,
    compact: bool,
    tokens: &StudioThemeTokens,
    parent: &mut ViewBuilder<'_>,
) {
    let bar_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill_rgba(tokens.surface.card.to_rgba_array())
        .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
        .gap(6.0);

    parent.container(KEY_A11Y_KEYMAP_PRESET_BAR, bar_desc, |bar| {
        let head_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        bar.container(
            a11y_keymap_key("daw_a11y_keymap_preset_head"),
            head_row,
            |row| {
                row.text(
                    a11y_keymap_key("daw_a11y_keymap_preset_label"),
                    COPY_SECTION_PRESETS,
                    TextStyle::sized(13.0),
                );
                if !compact {
                    row.text(
                        a11y_keymap_key("daw_a11y_keymap_preset_desc"),
                        state.preset.description_zh(),
                        TextStyle::sized(11.5),
                    );
                }
            },
        );

        let btn_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        bar.container(
            a11y_keymap_key("daw_a11y_keymap_preset_btns"),
            btn_row,
            |row| {
                for (idx, preset) in A11yPresetId::ALL.into_iter().enumerate() {
                    let active = state.preset == preset;
                    row.button_action(
                        indexed_a11y_keymap_key(KEY_A11Y_KEYMAP_PRESET_BTN_BASE, idx),
                        accessible_button(
                            preset.label_zh(),
                            if active {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Subtle
                            },
                            104.0,
                        ),
                        A11yKeymapPanelAction::SwitchPreset(preset),
                    );
                }
                row.button_action(
                    KEY_A11Y_KEYMAP_RESET_ALL_BTN,
                    accessible_button(COPY_BTN_RESET_ALL, ButtonVariant::Subtle, 80.0),
                    A11yKeymapPanelAction::ResetAllBindings,
                );
            },
        );
        bar.declare_semantic(KEY_A11Y_KEYMAP_PRESET_BAR, Role::Group, COPY_ACC_PRESET_BAR);
    });
}

fn build_capture_banner(
    state: &A11yKeymapPanelState,
    tokens: &StudioThemeTokens,
    parent: &mut ViewBuilder<'_>,
) {
    match &state.capture {
        CaptureMode::Idle => {}
        CaptureMode::Recording { command_id, scope } => {
            let banner = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .fill_rgba(tokens.accent.soft.to_rgba_array())
                .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
                .gap(8.0);
            parent.container(KEY_A11Y_KEYMAP_CAPTURE_BANNER, banner, |row| {
                let title = find_command_descriptor(command_id)
                    .map(|desc| desc.title)
                    .unwrap_or(command_id.as_str());
                row.badge(
                    a11y_keymap_key("daw_a11y_keymap_recording_target"),
                    BadgeDesc::label(format_recording_target(title, scope.label_zh())),
                );
                row.text(
                    a11y_keymap_key("daw_a11y_keymap_recording_hint"),
                    COPY_CAPTURE_PROMPT,
                    TextStyle::sized(12.0),
                );
                row.button_action(
                    KEY_A11Y_KEYMAP_CAPTURE_CANCEL_BTN,
                    accessible_button(COPY_BTN_CANCEL_RECORD, ButtonVariant::Subtle, 84.0),
                    A11yKeymapPanelAction::CancelRecording,
                );
                row.declare_semantic(
                    KEY_A11Y_KEYMAP_CAPTURE_BANNER,
                    Role::Group,
                    COPY_ACC_CAPTURE_DIALOG,
                );
            });
        }
        CaptureMode::ConflictDialog {
            chord,
            conflicts,
            can_coexist,
            ..
        } => {
            let banner = RawNodeDesc::container()
                .column()
                .width(Dim::percent(100.0))
                .fill_rgba(tokens.status.warning_soft.to_rgba_array())
                .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
                .gap(6.0);
            parent.container(KEY_A11Y_KEYMAP_CAPTURE_BANNER, banner, |col| {
                if let Some(first) = conflicts.first() {
                    col.text(
                        a11y_keymap_key("daw_a11y_keymap_conflict_headline"),
                        format_conflict_headline(
                            &chord.format_display(),
                            &first.command_title,
                            first.scope.label_zh(),
                        ),
                        TextStyle::sized(12.5),
                    );
                }
                let actions = RawNodeDesc::container()
                    .row()
                    .width(Dim::percent(100.0))
                    .gap(8.0);
                col.container(
                    a11y_keymap_key("daw_a11y_keymap_conflict_actions"),
                    actions,
                    |row| {
                        row.button_action(
                            KEY_A11Y_KEYMAP_CONFLICT_SWAP_BTN,
                            accessible_button(COPY_BTN_RESOLVE_SWAP, ButtonVariant::Primary, 88.0),
                            A11yKeymapPanelAction::ResolveConflict(
                                ConflictResolutionStrategy::Swap,
                            ),
                        );
                        row.button_action(
                            KEY_A11Y_KEYMAP_CONFLICT_REPLACE_BTN,
                            accessible_button(
                                COPY_BTN_RESOLVE_REPLACE,
                                ButtonVariant::Subtle,
                                92.0,
                            ),
                            A11yKeymapPanelAction::ResolveConflict(
                                ConflictResolutionStrategy::Replace,
                            ),
                        );
                        if *can_coexist {
                            row.button_action(
                                KEY_A11Y_KEYMAP_CONFLICT_COEXIST_BTN,
                                accessible_button(
                                    COPY_BTN_RESOLVE_COEXIST,
                                    ButtonVariant::Subtle,
                                    88.0,
                                ),
                                A11yKeymapPanelAction::ResolveConflict(
                                    ConflictResolutionStrategy::CoexistScoped,
                                ),
                            );
                        }
                        row.button_action(
                            KEY_A11Y_KEYMAP_CAPTURE_CANCEL_BTN,
                            accessible_button(COPY_BTN_CANCEL_RECORD, ButtonVariant::Subtle, 84.0),
                            A11yKeymapPanelAction::CancelRecording,
                        );
                    },
                );
                col.declare_semantic(
                    KEY_A11Y_KEYMAP_CAPTURE_BANNER,
                    Role::Group,
                    COPY_ACC_CAPTURE_DIALOG,
                );
            });
        }
        CaptureMode::ReservedBlocked { chord, reason, .. } => {
            let banner = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .fill_rgba(tokens.status.error_soft.to_rgba_array())
                .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
                .gap(8.0);
            parent.container(KEY_A11Y_KEYMAP_CAPTURE_BANNER, banner, |row| {
                row.text(
                    a11y_keymap_key("daw_a11y_keymap_reserved_text"),
                    format_reserved_blocked(&chord.format_display(), reason.guidance_zh()),
                    TextStyle::sized(12.0),
                );
                row.button_action(
                    KEY_A11Y_KEYMAP_CAPTURE_CANCEL_BTN,
                    accessible_button(COPY_BTN_DISMISS_NOTICE, ButtonVariant::Primary, 72.0),
                    A11yKeymapPanelAction::CancelRecording,
                );
                row.declare_semantic(
                    KEY_A11Y_KEYMAP_CAPTURE_BANNER,
                    Role::Group,
                    COPY_ACC_CAPTURE_DIALOG,
                );
            });
        }
    }
}

fn build_scope_and_filter_bar(
    state: &A11yKeymapPanelState,
    transfer_line: &str,
    tokens: &StudioThemeTokens,
    parent: &mut ViewBuilder<'_>,
) {
    let scope_bar = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill_rgba(tokens.surface.panel.to_rgba_array())
        .padding(Edges::ltrb(10.0, 6.0, 10.0, 6.0))
        .gap(6.0);

    parent.container(KEY_A11Y_KEYMAP_SCOPE_BAR, scope_bar, |bar| {
        bar.text(
            a11y_keymap_key("daw_a11y_keymap_scope_title"),
            COPY_SECTION_SCOPES,
            TextStyle::sized(12.5),
        );

        let first_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        bar.container(
            a11y_keymap_key("daw_a11y_keymap_scope_row_1"),
            first_row,
            |row| {
                row.button_action(
                    indexed_a11y_keymap_key(KEY_A11Y_KEYMAP_SCOPE_BTN_BASE, 0),
                    accessible_button(
                        COPY_SCOPE_ALL,
                        if state.scope_filter.is_none() {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        },
                        84.0,
                    ),
                    A11yKeymapPanelAction::SetScopeFilter(None),
                );
                for (idx, scope) in A11yKeyScope::ALL.iter().copied().take(4).enumerate() {
                    let active = state.scope_filter == Some(scope);
                    row.button_action(
                        indexed_a11y_keymap_key(KEY_A11Y_KEYMAP_SCOPE_BTN_BASE, idx + 1),
                        accessible_button(
                            scope.label_zh(),
                            if active {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Subtle
                            },
                            76.0,
                        ),
                        A11yKeymapPanelAction::SetScopeFilter(Some(scope)),
                    );
                }
            },
        );

        let second_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        bar.container(
            a11y_keymap_key("daw_a11y_keymap_scope_row_2"),
            second_row,
            |row| {
                for (idx, scope) in A11yKeyScope::ALL.iter().copied().skip(4).enumerate() {
                    let active = state.scope_filter == Some(scope);
                    row.button_action(
                        indexed_a11y_keymap_key(KEY_A11Y_KEYMAP_SCOPE_BTN_BASE, idx + 5),
                        accessible_button(
                            scope.label_zh(),
                            if active {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Subtle
                            },
                            76.0,
                        ),
                        A11yKeymapPanelAction::SetScopeFilter(Some(scope)),
                    );
                }
            },
        );
        bar.declare_semantic(KEY_A11Y_KEYMAP_SCOPE_BAR, Role::Group, COPY_ACC_SCOPE_BAR);
    });

    let filter_bar = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .fill_rgba(tokens.surface.card.to_rgba_array())
        .padding(Edges::ltrb(10.0, 6.0, 10.0, 6.0))
        .gap(8.0);
    parent.container(KEY_A11Y_KEYMAP_FILTER_BAR, filter_bar, |row| {
        row.text(
            a11y_keymap_key("daw_a11y_keymap_filter_title"),
            COPY_SECTION_FILTERS,
            TextStyle::sized(12.0),
        );
        row.badge(
            a11y_keymap_key("daw_a11y_keymap_search_badge"),
            BadgeDesc::label(format_search_badge(&state.search_query)),
        );
        row.button_action(
            KEY_A11Y_KEYMAP_CUSTOM_FILTER_BTN,
            accessible_button(
                COPY_FILTER_CUSTOM_ONLY,
                if state.custom_only {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                },
                116.0,
            ),
            A11yKeymapPanelAction::ToggleCustomOnly,
        );
        row.button_action(
            KEY_A11Y_KEYMAP_SHADOW_FILTER_BTN,
            accessible_button(
                COPY_FILTER_SHADOWED_ONLY,
                if state.shadowed_only {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                },
                116.0,
            ),
            A11yKeymapPanelAction::ToggleShadowedOnly,
        );
        if !state.search_query.is_empty() {
            row.button_action(
                KEY_A11Y_KEYMAP_CLEAR_SEARCH_BTN,
                accessible_button(COPY_FILTER_CLEAR_SEARCH, ButtonVariant::Subtle, 72.0),
                A11yKeymapPanelAction::SetSearchQuery(String::new()),
            );
        }
        row.badge(
            a11y_keymap_key("daw_a11y_keymap_transfer_badge"),
            BadgeDesc::label(transfer_line.to_string()),
        );
    });
}

fn build_bindings_list(
    state: &A11yKeymapPanelState,
    tokens: &StudioThemeTokens,
    parent: &mut ViewBuilder<'_>,
) {
    let rows = state.filtered_rows();
    parent.text(
        a11y_keymap_key("daw_a11y_keymap_bindings_heading"),
        COPY_SECTION_BINDINGS,
        TextStyle::sized(13.0),
    );

    let scroll_cfg = ScrollViewConfig {
        desc: Some(
            RawNodeDesc::container()
                .column()
                .width(Dim::percent(100.0))
                .flex_grow(1.0)
                .gap(4.0),
        ),
        ..ScrollViewConfig::default()
    };
    parent.scroll_view(KEY_A11Y_KEYMAP_BINDING_LIST, scroll_cfg, |scroll| {
        if rows.is_empty() {
            scroll.text(
                a11y_keymap_key("daw_a11y_keymap_empty_rows"),
                COPY_EMPTY_RESULTS,
                TextStyle::sized(12.0),
            );
            return;
        }
        for (idx, row_item) in rows.iter().enumerate() {
            let focused = idx == state.focused_row;
            let row_desc = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .fill_rgba(if focused {
                    tokens.accent.selection_fill.to_rgba_array()
                } else {
                    tokens.surface.panel.to_rgba_array()
                })
                .padding(Edges::ltrb(8.0, 5.0, 8.0, 5.0))
                .gap(8.0);
            scroll.container(
                indexed_a11y_keymap_key(a11y_keymap_key("daw_a11y_keymap_row"), idx),
                row_desc,
                |row| {
                    row.text(
                        indexed_a11y_keymap_key(a11y_keymap_key("daw_a11y_keymap_row_title"), idx),
                        row_item.title.clone(),
                        TextStyle::sized(12.5),
                    );
                    row.badge(
                        indexed_a11y_keymap_key(a11y_keymap_key("daw_a11y_keymap_row_scope"), idx),
                        BadgeDesc::label(row_item.scope.label_zh()),
                    );
                    let chord_label = row_item
                        .active_chord
                        .map(A11yKeyChord::format_display)
                        .unwrap_or_else(|| COPY_BADGE_UNBOUND.to_string());
                    row.badge(
                        indexed_a11y_keymap_key(a11y_keymap_key("daw_a11y_keymap_row_chord"), idx),
                        BadgeDesc::label(chord_label),
                    );
                    if row_item.is_customized {
                        row.badge(
                            indexed_a11y_keymap_key(
                                a11y_keymap_key("daw_a11y_keymap_row_custom"),
                                idx,
                            ),
                            BadgeDesc::label(COPY_BADGE_CUSTOMIZED),
                        );
                    }
                    if let Some(shadow) = row_item.shadowing.first() {
                        row.badge(
                            indexed_a11y_keymap_key(
                                a11y_keymap_key("daw_a11y_keymap_row_shadow"),
                                idx,
                            ),
                            BadgeDesc::label(format_shadowing_hint(
                                &shadow.other_command_title,
                                shadow.other_scope.label_zh(),
                            )),
                        );
                    } else if !row_item.shadowing.is_empty() {
                        row.badge(
                            indexed_a11y_keymap_key(
                                a11y_keymap_key("daw_a11y_keymap_row_shadow_fallback"),
                                idx,
                            ),
                            BadgeDesc::label(COPY_BADGE_SHADOWED),
                        );
                    }
                    row.button_action(
                        indexed_a11y_keymap_key(KEY_A11Y_KEYMAP_RECORD_BTN_BASE, idx),
                        accessible_button(COPY_BTN_RECORD, ButtonVariant::Subtle, 56.0),
                        A11yKeymapPanelAction::BeginRecording(row_item.command_id.clone()),
                    );
                    if row_item.is_customized {
                        row.button_action(
                            indexed_a11y_keymap_key(KEY_A11Y_KEYMAP_RESET_BTN_BASE, idx),
                            accessible_button(COPY_BTN_RESET_SINGLE, ButtonVariant::Subtle, 76.0),
                            A11yKeymapPanelAction::ResetSingleBinding(row_item.command_id.clone()),
                        );
                    }
                },
            );
        }
        scroll.declare_semantic(
            KEY_A11Y_KEYMAP_BINDING_LIST,
            Role::Group,
            COPY_ACC_BINDINGS_LIST,
        );
    });
}
