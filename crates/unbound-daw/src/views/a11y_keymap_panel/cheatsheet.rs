use std::collections::BTreeMap;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::a11y_keymap_panel::copy::{
    COPY_BADGE_CONFLICT_FREE, COPY_BADGE_CUSTOMIZED, COPY_BADGE_SHADOWED, COPY_BADGE_UNBOUND,
    COPY_BTN_CANCEL_RECORD, COPY_BTN_DISMISS_NOTICE, COPY_BTN_EXPORT, COPY_BTN_IMPORT,
    COPY_BTN_RECORD, COPY_BTN_REDO, COPY_BTN_RESET_ALL, COPY_BTN_RESOLVE_COEXIST,
    COPY_BTN_RESOLVE_REPLACE, COPY_BTN_RESOLVE_SWAP, COPY_BTN_UNDO, COPY_CAPTURE_PROMPT,
    COPY_EMPTY_RESULTS, COPY_SCOPE_ALL, COPY_SECTION_WORKBENCH, COPY_TRANSFER_IDLE,
    format_cheatsheet_summary, format_conflict_headline, format_recording_target,
    format_reserved_blocked, format_search_badge,
};
use crate::views::a11y_keymap_panel::state::{
    A11yKeyChord, A11yKeyScope, A11yKeymapPanelAction, A11yKeymapPanelState, A11yPresetId,
    BindingRowView, COMMAND_CATALOG, CaptureMode, ConfigTransferState, ConflictResolutionStrategy,
    MIN_BUTTON_HIT_TARGET_PX, find_command_descriptor,
};
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

pub const MAX_WORKBENCH_DRAW2D_PRIMITIVES: usize = 360;
pub const MAX_VISIBLE_CANVAS_ROWS: usize = 10;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheatsheetScopeGroup {
    pub scope: A11yKeyScope,
    pub rows: Vec<BindingRowView>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheatsheetProjection {
    pub total_commands: usize,
    pub matched_commands: usize,
    pub customized_count: usize,
    pub shadowed_count: usize,
    pub same_scope_conflicts: usize,
    pub summary_line: String,
    pub transfer_line: String,
    pub groups: Vec<CheatsheetScopeGroup>,
    pub per_scope_counts: BTreeMap<A11yKeyScope, usize>,
}

#[must_use]
pub fn build_cheatsheet_projection(state: &A11yKeymapPanelState) -> CheatsheetProjection {
    let filtered = state.filtered_rows();
    let mut grouped: BTreeMap<A11yKeyScope, Vec<BindingRowView>> = BTreeMap::new();
    let mut per_scope_counts: BTreeMap<A11yKeyScope, usize> = BTreeMap::new();

    for scope in A11yKeyScope::ALL {
        per_scope_counts.insert(scope, 0);
    }

    for row in &filtered {
        *per_scope_counts.entry(row.scope).or_insert(0) += 1;
        grouped.entry(row.scope).or_default().push(row.clone());
    }

    let groups = A11yKeyScope::ALL
        .into_iter()
        .filter_map(|scope| {
            grouped
                .remove(&scope)
                .map(|rows| CheatsheetScopeGroup { scope, rows })
        })
        .collect();

    let total_commands = COMMAND_CATALOG.len();
    let matched_commands = filtered.len();
    let customized_count = state.customized_count();
    let shadowed_count = state.shadowed_count();
    let same_scope_conflicts = state.same_scope_conflict_count();
    let summary_line = format_cheatsheet_summary(
        matched_commands,
        total_commands,
        customized_count,
        shadowed_count,
    );
    let transfer_line = match &state.transfer_state {
        ConfigTransferState::Idle => COPY_TRANSFER_IDLE.to_string(),
        ConfigTransferState::Exported { summary, .. }
        | ConfigTransferState::Imported { summary, .. } => summary.clone(),
    };

    CheatsheetProjection {
        total_commands,
        matched_commands,
        customized_count,
        shadowed_count,
        same_scope_conflicts,
        summary_line,
        transfer_line,
        groups,
        per_scope_counts,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WorkbenchHitTarget {
    pub label: String,
    pub rect: Rect,
    pub action: A11yKeymapPanelAction,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeymapWorkbenchDrawFrame {
    pub theme: DawThemeId,
    pub width: f32,
    pub height: f32,
    pub commands: Vec<Draw2dCommand>,
    pub hit_targets: Vec<WorkbenchHitTarget>,
}

impl KeymapWorkbenchDrawFrame {
    #[must_use]
    pub fn hit_test(&self, point: Vec2) -> Option<A11yKeymapPanelAction> {
        self.hit_targets
            .iter()
            .rev()
            .find(|target| {
                point.x >= target.rect.origin.x
                    && point.x <= target.rect.origin.x + target.rect.size.x
                    && point.y >= target.rect.origin.y
                    && point.y <= target.rect.origin.y + target.rect.size.y
            })
            .map(|target| target.action.clone())
    }
}

#[derive(Debug, Clone, Copy)]
struct WorkbenchPalette {
    canvas_bg: Rgba8,
    panel_bg: Rgba8,
    card_bg: Rgba8,
    overlay_bg: Rgba8,
    border_subtle: Rgba8,
    border_strong: Rgba8,
    focus_ring: Rgba8,
    text_primary: Rgba8,
    text_secondary: Rgba8,
    text_on_accent: Rgba8,
    accent_primary: Rgba8,
    accent_soft: Rgba8,
    selection_fill: Rgba8,
    status_success: Rgba8,
    status_warning: Rgba8,
    status_warning_soft: Rgba8,
    status_error: Rgba8,
    status_error_soft: Rgba8,
    status_diff: Rgba8,
    status_diff_soft: Rgba8,
}

impl WorkbenchPalette {
    const fn from_theme(theme: DawThemeId) -> Self {
        let tokens = StudioThemeTokens::for_theme(theme);
        Self {
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            overlay_bg: tokens.surface.overlay,
            border_subtle: tokens.border.control_border,
            border_strong: tokens.border.strong,
            focus_ring: tokens.border.focus_ring,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_on_accent: tokens.text.on_accent,
            accent_primary: tokens.accent.primary,
            accent_soft: tokens.accent.soft,
            selection_fill: tokens.accent.selection_fill,
            status_success: tokens.status.success,
            status_warning: tokens.status.warning,
            status_warning_soft: tokens.status.warning_soft,
            status_error: tokens.status.error,
            status_error_soft: tokens.status.error_soft,
            status_diff: tokens.status.collab_diff,
            status_diff_soft: tokens.status.collab_diff_soft,
        }
    }

    const fn color(rgba: Rgba8) -> Draw2dColor {
        rgba.to_draw2d()
    }
}

#[must_use]
pub fn build_keymap_workbench_draw_commands(
    state: &A11yKeymapPanelState,
    width: f32,
    height: f32,
) -> KeymapWorkbenchDrawFrame {
    let w = width.max(640.0);
    let h = height.max(360.0);
    let pal = WorkbenchPalette::from_theme(state.theme);
    let projection = build_cheatsheet_projection(state);
    let filtered = state.filtered_rows();

    let mut commands = Vec::with_capacity(200);
    let mut hit_targets = Vec::with_capacity(32);

    commands.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [10.0; 4],
        fill: WorkbenchPalette::color(pal.canvas_bg),
        stroke: WorkbenchPalette::color(pal.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let pad = 12.0;
    let inner_w = (w - pad * 2.0).max(320.0);
    let mut cursor_y = pad;

    commands.push(Draw2dCommand::text(
        Rect::new(pad, cursor_y, inner_w * 0.52, 18.0),
        COPY_SECTION_WORKBENCH,
        13.0,
        WorkbenchPalette::color(pal.text_primary),
    ));

    let health_label = if projection.same_scope_conflicts == 0 {
        format!("{} · {}", COPY_BADGE_CONFLICT_FREE, projection.summary_line)
    } else {
        projection.summary_line.clone()
    };
    commands.push(Draw2dCommand::text(
        Rect::new(pad + inner_w * 0.50, cursor_y + 1.0, inner_w * 0.50, 16.0),
        health_label,
        11.0,
        WorkbenchPalette::color(if projection.same_scope_conflicts == 0 {
            pal.status_success
        } else {
            pal.status_warning
        }),
    ));
    cursor_y += 24.0;

    let preset_gap = 8.0;
    let preset_btn_h = 28.0_f32.max(MIN_BUTTON_HIT_TARGET_PX);
    let preset_btn_w = ((inner_w - preset_gap * 3.0) / 4.0).max(MIN_BUTTON_HIT_TARGET_PX);
    for (idx, preset) in A11yPresetId::ALL.into_iter().enumerate() {
        let x = pad + (preset_btn_w + preset_gap) * idx as f32;
        let rect = Rect::new(x, cursor_y, preset_btn_w, preset_btn_h);
        let active = state.preset == preset;
        commands.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill: WorkbenchPalette::color(if active {
                pal.accent_primary
            } else {
                pal.card_bg
            }),
            stroke: WorkbenchPalette::color(if active {
                pal.focus_ring
            } else {
                pal.border_subtle
            }),
            stroke_width: if active { 1.5 } else { 1.0 },
            opacity: 1.0,
        });
        commands.push(Draw2dCommand::text(
            Rect::new(
                x + 8.0,
                cursor_y + 6.0,
                (preset_btn_w - 16.0).max(16.0),
                16.0,
            ),
            preset.label_zh(),
            11.5,
            WorkbenchPalette::color(if active {
                pal.text_on_accent
            } else {
                pal.text_primary
            }),
        ));
        hit_targets.push(WorkbenchHitTarget {
            label: preset.label_zh().to_string(),
            rect,
            action: A11yKeymapPanelAction::SwitchPreset(preset),
        });
    }
    cursor_y += preset_btn_h + 8.0;

    let scope_chip_h = 26.0_f32.max(MIN_BUTTON_HIT_TARGET_PX);
    let scope_gap = 6.0;
    let chips_per_row = 5usize;
    let chip_w = ((inner_w - scope_gap * (chips_per_row - 1) as f32) / chips_per_row as f32)
        .max(MIN_BUTTON_HIT_TARGET_PX);

    let mut scope_items: Vec<(Option<A11yKeyScope>, &str)> = Vec::with_capacity(10);
    scope_items.push((None, COPY_SCOPE_ALL));
    for scope in A11yKeyScope::ALL {
        scope_items.push((Some(scope), scope.label_zh()));
    }

    for (idx, (scope_opt, label)) in scope_items.into_iter().enumerate() {
        let row_idx = idx / chips_per_row;
        let col_idx = idx % chips_per_row;
        let x = pad + (chip_w + scope_gap) * col_idx as f32;
        let y = cursor_y + (scope_chip_h + 6.0) * row_idx as f32;
        let rect = Rect::new(x, y, chip_w, scope_chip_h);
        let active = state.scope_filter == scope_opt;
        commands.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [5.0; 4],
            fill: WorkbenchPalette::color(if active {
                pal.selection_fill
            } else {
                pal.panel_bg
            }),
            stroke: WorkbenchPalette::color(if active {
                pal.accent_primary
            } else {
                pal.border_subtle
            }),
            stroke_width: if active { 1.4 } else { 1.0 },
            opacity: 1.0,
        });
        commands.push(Draw2dCommand::text(
            Rect::new(x + 6.0, y + 5.0, (chip_w - 12.0).max(16.0), 15.0),
            label,
            11.0,
            WorkbenchPalette::color(pal.text_primary),
        ));
        hit_targets.push(WorkbenchHitTarget {
            label: label.to_string(),
            rect,
            action: A11yKeymapPanelAction::SetScopeFilter(scope_opt),
        });
    }
    cursor_y += (scope_chip_h + 6.0) * 2.0 + 4.0;

    match &state.capture {
        CaptureMode::Idle => {}
        CaptureMode::Recording { command_id, scope } => {
            let banner_h = 54.0;
            let banner_rect = Rect::new(pad, cursor_y, inner_w, banner_h);
            commands.push(Draw2dCommand::RoundedRect {
                rect: banner_rect,
                radii: [7.0; 4],
                fill: WorkbenchPalette::color(pal.accent_soft),
                stroke: WorkbenchPalette::color(pal.focus_ring),
                stroke_width: 1.6,
                opacity: 1.0,
            });
            let title = find_command_descriptor(command_id)
                .map(|desc| desc.title)
                .unwrap_or(command_id.as_str());
            commands.push(Draw2dCommand::text(
                Rect::new(pad + 10.0, cursor_y + 7.0, inner_w - 116.0, 16.0),
                format_recording_target(title, scope.label_zh()),
                12.0,
                WorkbenchPalette::color(pal.text_primary),
            ));
            commands.push(Draw2dCommand::text(
                Rect::new(pad + 10.0, cursor_y + 28.0, inner_w - 116.0, 15.0),
                COPY_CAPTURE_PROMPT,
                11.0,
                WorkbenchPalette::color(pal.text_secondary),
            ));
            let cancel_rect = Rect::new(pad + inner_w - 96.0, cursor_y + 13.0, 86.0, 28.0);
            push_action_button(
                &mut commands,
                &mut hit_targets,
                cancel_rect,
                COPY_BTN_CANCEL_RECORD,
                ButtonPaintStyle {
                    fill: pal.card_bg,
                    stroke: pal.border_strong,
                    text_color: pal.text_primary,
                },
                A11yKeymapPanelAction::CancelRecording,
            );
            cursor_y += banner_h + 8.0;
        }
        CaptureMode::ConflictDialog {
            chord,
            conflicts,
            can_coexist,
            ..
        } => {
            let banner_h = 66.0;
            let banner_rect = Rect::new(pad, cursor_y, inner_w, banner_h);
            commands.push(Draw2dCommand::RoundedRect {
                rect: banner_rect,
                radii: [7.0; 4],
                fill: WorkbenchPalette::color(pal.status_warning_soft),
                stroke: WorkbenchPalette::color(pal.status_warning),
                stroke_width: 1.6,
                opacity: 1.0,
            });
            let headline = conflicts
                .first()
                .map(|first| {
                    format_conflict_headline(
                        &chord.format_display(),
                        &first.command_title,
                        first.scope.label_zh(),
                    )
                })
                .unwrap_or_default();
            commands.push(Draw2dCommand::text(
                Rect::new(pad + 10.0, cursor_y + 7.0, inner_w - 20.0, 16.0),
                headline,
                11.5,
                WorkbenchPalette::color(pal.text_primary),
            ));

            let btn_y = cursor_y + 30.0;
            let btn_h = 28.0_f32.max(MIN_BUTTON_HIT_TARGET_PX);
            let btn_w = 92.0;
            let mut bx = pad + 10.0;

            push_action_button(
                &mut commands,
                &mut hit_targets,
                Rect::new(bx, btn_y, btn_w, btn_h),
                COPY_BTN_RESOLVE_SWAP,
                ButtonPaintStyle {
                    fill: pal.accent_primary,
                    stroke: pal.focus_ring,
                    text_color: pal.text_on_accent,
                },
                A11yKeymapPanelAction::ResolveConflict(ConflictResolutionStrategy::Swap),
            );
            bx += btn_w + 8.0;

            push_action_button(
                &mut commands,
                &mut hit_targets,
                Rect::new(bx, btn_y, btn_w, btn_h),
                COPY_BTN_RESOLVE_REPLACE,
                ButtonPaintStyle {
                    fill: pal.card_bg,
                    stroke: pal.status_warning,
                    text_color: pal.text_primary,
                },
                A11yKeymapPanelAction::ResolveConflict(ConflictResolutionStrategy::Replace),
            );
            bx += btn_w + 8.0;

            if *can_coexist {
                push_action_button(
                    &mut commands,
                    &mut hit_targets,
                    Rect::new(bx, btn_y, btn_w, btn_h),
                    COPY_BTN_RESOLVE_COEXIST,
                    ButtonPaintStyle {
                        fill: pal.status_diff_soft,
                        stroke: pal.status_diff,
                        text_color: pal.text_primary,
                    },
                    A11yKeymapPanelAction::ResolveConflict(
                        ConflictResolutionStrategy::CoexistScoped,
                    ),
                );
                bx += btn_w + 8.0;
            }

            push_action_button(
                &mut commands,
                &mut hit_targets,
                Rect::new(bx, btn_y, btn_w, btn_h),
                COPY_BTN_CANCEL_RECORD,
                ButtonPaintStyle {
                    fill: pal.card_bg,
                    stroke: pal.border_subtle,
                    text_color: pal.text_primary,
                },
                A11yKeymapPanelAction::CancelRecording,
            );
            cursor_y += banner_h + 8.0;
        }
        CaptureMode::ReservedBlocked { chord, reason, .. } => {
            let banner_h = 54.0;
            let banner_rect = Rect::new(pad, cursor_y, inner_w, banner_h);
            commands.push(Draw2dCommand::RoundedRect {
                rect: banner_rect,
                radii: [7.0; 4],
                fill: WorkbenchPalette::color(pal.status_error_soft),
                stroke: WorkbenchPalette::color(pal.status_error),
                stroke_width: 1.6,
                opacity: 1.0,
            });
            commands.push(Draw2dCommand::text(
                Rect::new(pad + 10.0, cursor_y + 10.0, inner_w - 110.0, 32.0),
                format_reserved_blocked(&chord.format_display(), reason.guidance_zh()),
                11.5,
                WorkbenchPalette::color(pal.text_primary),
            ));
            let dismiss_rect = Rect::new(pad + inner_w - 88.0, cursor_y + 13.0, 78.0, 28.0);
            push_action_button(
                &mut commands,
                &mut hit_targets,
                dismiss_rect,
                COPY_BTN_DISMISS_NOTICE,
                ButtonPaintStyle {
                    fill: pal.card_bg,
                    stroke: pal.status_error,
                    text_color: pal.text_primary,
                },
                A11yKeymapPanelAction::CancelRecording,
            );
            cursor_y += banner_h + 8.0;
        }
    }

    let footer_h = 36.0;
    let list_bottom = (h - pad - footer_h - 8.0).max(cursor_y + 40.0);
    let row_h = 30.0_f32.max(MIN_BUTTON_HIT_TARGET_PX);
    let row_gap = 4.0;

    if filtered.is_empty() {
        commands.push(Draw2dCommand::text(
            Rect::new(pad + 8.0, cursor_y + 10.0, inner_w - 16.0, 18.0),
            COPY_EMPTY_RESULTS,
            12.0,
            WorkbenchPalette::color(pal.text_secondary),
        ));
    } else {
        for (idx, row) in filtered.iter().take(MAX_VISIBLE_CANVAS_ROWS).enumerate() {
            let y = cursor_y + (row_h + row_gap) * idx as f32;
            if y + row_h > list_bottom {
                break;
            }
            let focused = idx == state.focused_row;
            let row_rect = Rect::new(pad, y, inner_w, row_h);
            commands.push(Draw2dCommand::RoundedRect {
                rect: row_rect,
                radii: [5.0; 4],
                fill: WorkbenchPalette::color(if focused {
                    pal.selection_fill
                } else {
                    pal.panel_bg
                }),
                stroke: WorkbenchPalette::color(if focused {
                    pal.focus_ring
                } else {
                    pal.border_subtle
                }),
                stroke_width: if focused { 1.5 } else { 1.0 },
                opacity: 1.0,
            });

            commands.push(Draw2dCommand::text(
                Rect::new(pad + 8.0, y + 7.0, inner_w * 0.34, 16.0),
                row.title.clone(),
                11.5,
                WorkbenchPalette::color(pal.text_primary),
            ));

            commands.push(Draw2dCommand::text(
                Rect::new(pad + inner_w * 0.36, y + 7.0, 74.0, 16.0),
                row.scope.label_zh(),
                10.5,
                WorkbenchPalette::color(pal.text_secondary),
            ));

            let chord_label = row
                .active_chord
                .map(A11yKeyChord::format_display)
                .unwrap_or_else(|| COPY_BADGE_UNBOUND.to_string());
            let chord_rect = Rect::new(pad + inner_w * 0.50, y + 3.0, 108.0, 24.0);
            commands.push(Draw2dCommand::RoundedRect {
                rect: chord_rect,
                radii: [4.0; 4],
                fill: WorkbenchPalette::color(pal.overlay_bg),
                stroke: WorkbenchPalette::color(if row.is_customized {
                    pal.status_diff
                } else {
                    pal.border_subtle
                }),
                stroke_width: 1.0,
                opacity: 1.0,
            });
            commands.push(Draw2dCommand::text(
                Rect::new(chord_rect.origin.x + 6.0, y + 7.0, 96.0, 15.0),
                chord_label,
                11.0,
                WorkbenchPalette::color(pal.text_primary),
            ));

            if !row.shadowing.is_empty() {
                commands.push(Draw2dCommand::text(
                    Rect::new(pad + inner_w * 0.70, y + 7.0, 90.0, 15.0),
                    COPY_BADGE_SHADOWED,
                    10.5,
                    WorkbenchPalette::color(pal.status_warning),
                ));
            } else if row.is_customized {
                commands.push(Draw2dCommand::text(
                    Rect::new(pad + inner_w * 0.70, y + 7.0, 90.0, 15.0),
                    COPY_BADGE_CUSTOMIZED,
                    10.5,
                    WorkbenchPalette::color(pal.status_diff),
                ));
            }

            let rec_btn_w = 56.0_f32.max(MIN_BUTTON_HIT_TARGET_PX);
            let rec_btn_h = 24.0_f32.max(MIN_BUTTON_HIT_TARGET_PX);
            let rec_rect = Rect::new(
                pad + inner_w - rec_btn_w - 6.0,
                y + 3.0,
                rec_btn_w,
                rec_btn_h,
            );
            push_action_button(
                &mut commands,
                &mut hit_targets,
                rec_rect,
                COPY_BTN_RECORD,
                ButtonPaintStyle {
                    fill: pal.card_bg,
                    stroke: pal.accent_primary,
                    text_color: pal.text_primary,
                },
                A11yKeymapPanelAction::BeginRecording(row.command_id.clone()),
            );
        }
    }

    let footer_y = h - pad - footer_h;
    commands.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(pad, footer_y, inner_w, footer_h),
        radii: [6.0; 4],
        fill: WorkbenchPalette::color(pal.panel_bg),
        stroke: WorkbenchPalette::color(pal.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    commands.push(Draw2dCommand::text(
        Rect::new(
            pad + 10.0,
            footer_y + 10.0,
            (inner_w - 340.0).max(120.0),
            16.0,
        ),
        format!(
            "{} · {}",
            format_search_badge(&state.search_query),
            projection.transfer_line
        ),
        10.5,
        WorkbenchPalette::color(pal.text_secondary),
    ));

    let footer_btn_h = 26.0_f32.max(MIN_BUTTON_HIT_TARGET_PX);
    let footer_btn_y = footer_y + 5.0;
    let footer_actions: [(&str, f32, A11yKeymapPanelAction); 5] = [
        (COPY_BTN_UNDO, 52.0, A11yKeymapPanelAction::Undo),
        (COPY_BTN_REDO, 52.0, A11yKeymapPanelAction::Redo),
        (
            COPY_BTN_RESET_ALL,
            68.0,
            A11yKeymapPanelAction::ResetAllBindings,
        ),
        (COPY_BTN_EXPORT, 68.0, A11yKeymapPanelAction::ExportConfig),
        (
            COPY_BTN_IMPORT,
            68.0,
            A11yKeymapPanelAction::ImportConfig(state.export_config_json()),
        ),
    ];
    let mut fx = pad + inner_w - 6.0;
    for (label, bw, action) in footer_actions.into_iter().rev() {
        let clamped_w = bw.max(MIN_BUTTON_HIT_TARGET_PX);
        fx -= clamped_w;
        push_action_button(
            &mut commands,
            &mut hit_targets,
            Rect::new(fx, footer_btn_y, clamped_w, footer_btn_h),
            label,
            ButtonPaintStyle {
                fill: pal.card_bg,
                stroke: pal.border_subtle,
                text_color: pal.text_primary,
            },
            action,
        );
        fx -= 6.0;
    }

    if commands.len() > MAX_WORKBENCH_DRAW2D_PRIMITIVES {
        commands.truncate(MAX_WORKBENCH_DRAW2D_PRIMITIVES);
    }

    KeymapWorkbenchDrawFrame {
        theme: state.theme,
        width: w,
        height: h,
        commands,
        hit_targets,
    }
}

#[derive(Debug, Clone, Copy)]
struct ButtonPaintStyle {
    fill: Rgba8,
    stroke: Rgba8,
    text_color: Rgba8,
}

fn push_action_button(
    commands: &mut Vec<Draw2dCommand>,
    hit_targets: &mut Vec<WorkbenchHitTarget>,
    rect: Rect,
    label: &str,
    style: ButtonPaintStyle,
    action: A11yKeymapPanelAction,
) {
    let safe_rect = Rect::new(
        rect.origin.x,
        rect.origin.y,
        rect.size.x.max(MIN_BUTTON_HIT_TARGET_PX),
        rect.size.y.max(MIN_BUTTON_HIT_TARGET_PX),
    );
    commands.push(Draw2dCommand::RoundedRect {
        rect: safe_rect,
        radii: [5.0; 4],
        fill: WorkbenchPalette::color(style.fill),
        stroke: WorkbenchPalette::color(style.stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    commands.push(Draw2dCommand::text(
        Rect::new(
            safe_rect.origin.x + 6.0,
            safe_rect.origin.y + (safe_rect.size.y - 14.0).max(2.0) * 0.5,
            (safe_rect.size.x - 12.0).max(12.0),
            15.0,
        ),
        label,
        11.0,
        WorkbenchPalette::color(style.text_color),
    ));
    hit_targets.push(WorkbenchHitTarget {
        label: label.to_string(),
        rect: safe_rect,
        action,
    });
}
