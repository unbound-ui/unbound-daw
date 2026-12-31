use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::plugin_sandbox_host_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_BTN_RECOVER_FAULT, COPY_BTN_SAFE_BYPASS_OFF,
    COPY_BTN_SAFE_BYPASS_ON, COPY_EMPTY_FILTERED, COPY_EMPTY_HINT, COPY_FILTER_FAULTS_ALL,
    COPY_FILTER_FAULTS_ONLY, COPY_LABEL_NO_PERMISSIONS, COPY_TITLE, format_budget_line_zh,
    format_cpu_zh, format_slot_header_zh, format_summary_line_zh, format_telemetry_line_zh,
    format_vendor_zh, status_badge_label_zh,
};
use crate::views::plugin_sandbox_host_ui::state::{
    HostSlotStatusBadge, MAX_VISIBLE_PERMISSION_BADGES, PluginSandboxHostAction,
    PluginSandboxHostUiState, SANDBOX_HOST_PRIMITIVE_BUDGET, SandboxHostLayout, rect_contains,
    slot_summary_counts, visible_slots,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

const fn host_key(name: &str) -> u64 {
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

pub const KEY_SANDBOX_HOST_ROOT: u64 = host_key("daw_plugin_sandbox_host_root");
pub const KEY_SANDBOX_HOST_CANVAS: u64 = host_key("daw_plugin_sandbox_host_canvas");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SandboxHostThemeColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub control_border: Rgba8,
    pub divider: Rgba8,
    pub focus_ring: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_disabled: Rgba8,
    pub text_on_accent: Rgba8,
    pub accent_primary: Rgba8,
    pub selection_fill: Rgba8,
    pub selection_border: Rgba8,
    pub status_success: Rgba8,
    pub status_warning: Rgba8,
    pub status_danger: Rgba8,
    pub meter_track_bg: Rgba8,
    pub permission_accent: Rgba8,
}

impl SandboxHostThemeColors {
    #[must_use]
    pub const fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        Self {
            theme_id: tokens.id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            control_border: tokens.border.control_border,
            divider: tokens.border.divider,
            focus_ring: tokens.border.focus_ring,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_disabled: tokens.text.disabled,
            text_on_accent: tokens.text.on_accent,
            accent_primary: tokens.accent.primary,
            selection_fill: tokens.accent.selection_fill,
            selection_border: tokens.accent.selection_border,
            status_success: tokens.status.success,
            status_warning: tokens.status.warning,
            status_danger: tokens.status.error,
            meter_track_bg: tokens.acoustic_meter.track_bg,
            permission_accent: tokens.tracks[3].accent_bar,
        }
    }

    #[must_use]
    pub const fn for_theme(theme_id: DawThemeId) -> Self {
        Self::from_tokens(StudioThemeTokens::for_theme(theme_id))
    }

    #[must_use]
    pub const fn draw2d(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }

    #[must_use]
    pub const fn transparent_border() -> Draw2dColor {
        Draw2dColor::Token(Token::NONE)
    }

    #[must_use]
    pub fn best_readable_text_on(&self, bg: Rgba8) -> Rgba8 {
        let candidates = [self.text_on_accent, self.text_primary, self.canvas_bg];
        let mut best = self.text_primary;
        let mut best_ratio = contrast_ratio(best, bg);
        for candidate in candidates {
            let ratio = contrast_ratio(candidate, bg);
            if ratio > best_ratio {
                best = candidate;
                best_ratio = ratio;
            }
        }
        best
    }

    #[must_use]
    pub const fn badge_fill(&self, status: HostSlotStatusBadge) -> Rgba8 {
        match status {
            HostSlotStatusBadge::Active => self.status_success,
            HostSlotStatusBadge::SafeBypass => self.status_warning,
            HostSlotStatusBadge::FaultIsolated | HostSlotStatusBadge::IncompatibleAbi => {
                self.status_danger
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SandboxHostRenderStats {
    pub header_primitives: usize,
    pub card_primitives: usize,
    pub footer_primitives: usize,
    pub total_primitives: usize,
}

fn inset_rect(rect: Rect, pad_x: f32, pad_y: f32) -> Rect {
    Rect::new(
        rect.origin.x + pad_x,
        rect.origin.y + pad_y,
        (rect.size.x - pad_x * 2.0).max(8.0),
        (rect.size.y - pad_y * 2.0).max(8.0),
    )
}

#[must_use]
pub fn build_sandbox_host_commands_with_stats(
    state: &PluginSandboxHostUiState,
    theme_id: DawThemeId,
    viewport_width: f32,
    viewport_height: f32,
) -> (Vec<Draw2dCommand>, SandboxHostRenderStats) {
    let layout = SandboxHostLayout::compute(state, viewport_width, viewport_height);
    let colors = SandboxHostThemeColors::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(SANDBOX_HOST_PRIMITIVE_BUDGET);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.root_rect,
        radii: [0.0; 4],
        fill: SandboxHostThemeColors::draw2d(colors.canvas_bg),
        stroke: SandboxHostThemeColors::transparent_border(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.header_rect,
        radii: [8.0; 4],
        fill: SandboxHostThemeColors::draw2d(colors.panel_bg),
        stroke: SandboxHostThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        layout.title_rect,
        COPY_TITLE,
        13.0,
        SandboxHostThemeColors::draw2d(colors.text_primary),
    ));

    let (total_count, active_count, bypassed_count, faulted_count) = slot_summary_counts(state);
    let summary_text = format_summary_line_zh(
        total_count,
        active_count,
        bypassed_count,
        faulted_count,
        theme_id,
    );
    cmds.push(Draw2dCommand::text(
        layout.summary_rect,
        &summary_text,
        10.5,
        SandboxHostThemeColors::draw2d(colors.text_secondary),
    ));

    let filter_fill = if state.filter_faults_only {
        colors.status_danger
    } else {
        colors.card_bg
    };
    let filter_stroke = if state.filter_faults_only {
        colors.focus_ring
    } else {
        colors.control_border
    };
    let filter_text_color = if state.filter_faults_only {
        colors.best_readable_text_on(filter_fill)
    } else {
        colors.text_primary
    };
    let filter_label = if state.filter_faults_only {
        COPY_FILTER_FAULTS_ONLY
    } else {
        COPY_FILTER_FAULTS_ALL
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.filter_btn_rect,
        radii: [6.0; 4],
        fill: SandboxHostThemeColors::draw2d(filter_fill),
        stroke: SandboxHostThemeColors::draw2d(filter_stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        inset_rect(layout.filter_btn_rect, 8.0, 6.0),
        filter_label,
        10.5,
        SandboxHostThemeColors::draw2d(filter_text_color),
    ));

    let header_primitives = cmds.len();
    let visible = visible_slots(state);

    if visible.is_empty() {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: layout.grid_rect,
            radii: [8.0; 4],
            fill: SandboxHostThemeColors::draw2d(colors.panel_bg),
            stroke: SandboxHostThemeColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                layout.grid_rect.origin.x + 24.0,
                layout.grid_rect.origin.y + 42.0,
                (layout.grid_rect.size.x - 48.0).max(120.0),
                20.0,
            ),
            COPY_EMPTY_FILTERED,
            13.0,
            SandboxHostThemeColors::draw2d(colors.text_primary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                layout.grid_rect.origin.x + 24.0,
                layout.grid_rect.origin.y + 68.0,
                (layout.grid_rect.size.x - 48.0).max(120.0),
                18.0,
            ),
            COPY_EMPTY_HINT,
            11.0,
            SandboxHostThemeColors::draw2d(colors.text_secondary),
        ));
    } else {
        for (slot, rects) in visible.iter().zip(layout.cards.iter()) {
            let selected = state.selected_slot == Some(slot.slot_index);
            let card_fill = if selected {
                colors.selection_fill
            } else {
                colors.card_bg
            };
            let card_stroke = if selected {
                colors.selection_border
            } else if slot.status.is_fault_or_error() {
                colors.status_danger
            } else {
                colors.border_subtle
            };

            cmds.push(Draw2dCommand::RoundedRect {
                rect: rects.card_rect,
                radii: [8.0; 4],
                fill: SandboxHostThemeColors::draw2d(card_fill),
                stroke: SandboxHostThemeColors::draw2d(card_stroke),
                stroke_width: if selected { 1.8 } else { 1.0 },
                opacity: 1.0,
            });

            let header_text = format_slot_header_zh(slot.slot_index, &slot.plugin_name_zh);
            let title_w = (rects.badge_rect.origin.x - rects.card_rect.origin.x - 16.0).max(60.0);
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    rects.card_rect.origin.x + 10.0,
                    rects.card_rect.origin.y + 10.0,
                    title_w,
                    18.0,
                ),
                &header_text,
                11.0,
                SandboxHostThemeColors::draw2d(colors.text_primary),
            ));

            let badge_fill = colors.badge_fill(slot.status);
            let badge_fg = colors.best_readable_text_on(badge_fill);
            cmds.push(Draw2dCommand::RoundedRect {
                rect: rects.badge_rect,
                radii: [5.0; 4],
                fill: SandboxHostThemeColors::draw2d(badge_fill),
                stroke: SandboxHostThemeColors::transparent_border(),
                stroke_width: 0.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                inset_rect(rects.badge_rect, 5.0, 3.0),
                status_badge_label_zh(slot.status),
                9.5,
                SandboxHostThemeColors::draw2d(badge_fg),
            ));

            let vendor_text = format_vendor_zh(&slot.vendor);
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    rects.card_rect.origin.x + 10.0,
                    rects.card_rect.origin.y + 32.0,
                    (rects.card_rect.size.x - 20.0).max(60.0),
                    15.0,
                ),
                &vendor_text,
                9.5,
                SandboxHostThemeColors::draw2d(colors.text_secondary),
            ));

            let cpu_ratio = if slot.cpu_percent.is_finite() {
                (slot.cpu_percent / 100.0).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let cpu_label = format_cpu_zh(slot.cpu_percent);
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    rects.card_rect.origin.x + 10.0,
                    rects.card_rect.origin.y + 49.0,
                    (rects.card_rect.size.x - 20.0).max(60.0),
                    14.0,
                ),
                &cpu_label,
                9.5,
                SandboxHostThemeColors::draw2d(colors.text_secondary),
            ));

            cmds.push(Draw2dCommand::RoundedRect {
                rect: rects.cpu_track_rect,
                radii: [4.0; 4],
                fill: SandboxHostThemeColors::draw2d(colors.meter_track_bg),
                stroke: SandboxHostThemeColors::transparent_border(),
                stroke_width: 0.0,
                opacity: 1.0,
            });
            let cpu_fill_w = (rects.cpu_track_rect.size.x * cpu_ratio).max(2.0);
            let cpu_fill_color = if cpu_ratio >= 0.75 {
                colors.status_danger
            } else if cpu_ratio >= 0.45 {
                colors.status_warning
            } else {
                colors.accent_primary
            };
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(
                    rects.cpu_track_rect.origin.x,
                    rects.cpu_track_rect.origin.y,
                    cpu_fill_w,
                    rects.cpu_track_rect.size.y,
                ),
                radii: [4.0; 4],
                fill: SandboxHostThemeColors::draw2d(cpu_fill_color),
                stroke: SandboxHostThemeColors::transparent_border(),
                stroke_width: 0.0,
                opacity: 1.0,
            });

            let telemetry_text = format_telemetry_line_zh(slot.latency_samples, slot.fault_count);
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    rects.card_rect.origin.x + 10.0,
                    rects.card_rect.origin.y + 78.0,
                    (rects.card_rect.size.x - 20.0).max(60.0),
                    14.0,
                ),
                &telemetry_text,
                9.5,
                SandboxHostThemeColors::draw2d(if slot.fault_count > 0 {
                    colors.status_danger
                } else {
                    colors.text_secondary
                }),
            ));

            let perm_y = rects.card_rect.origin.y + 96.0;
            if slot.permission_labels_zh.is_empty() {
                cmds.push(Draw2dCommand::text(
                    Rect::new(
                        rects.card_rect.origin.x + 10.0,
                        perm_y,
                        (rects.card_rect.size.x - 20.0).max(60.0),
                        16.0,
                    ),
                    COPY_LABEL_NO_PERMISSIONS,
                    9.0,
                    SandboxHostThemeColors::draw2d(colors.text_disabled),
                ));
            } else {
                let perm_count = slot
                    .permission_labels_zh
                    .len()
                    .min(MAX_VISIBLE_PERMISSION_BADGES);
                let perm_gap = 4.0;
                let perm_w =
                    ((rects.card_rect.size.x - 20.0 - perm_gap * (perm_count as f32 - 1.0))
                        / perm_count as f32)
                        .max(42.0);
                for (p_idx, perm_label) in slot
                    .permission_labels_zh
                    .iter()
                    .take(perm_count)
                    .enumerate()
                {
                    let pr = Rect::new(
                        rects.card_rect.origin.x + 10.0 + p_idx as f32 * (perm_w + perm_gap),
                        perm_y,
                        perm_w,
                        17.0,
                    );
                    cmds.push(Draw2dCommand::RoundedRect {
                        rect: pr,
                        radii: [4.0; 4],
                        fill: SandboxHostThemeColors::draw2d(colors.panel_bg),
                        stroke: SandboxHostThemeColors::draw2d(colors.permission_accent),
                        stroke_width: 0.8,
                        opacity: 1.0,
                    });
                    cmds.push(Draw2dCommand::text(
                        inset_rect(pr, 4.0, 2.0),
                        perm_label,
                        8.5,
                        SandboxHostThemeColors::draw2d(colors.text_primary),
                    ));
                }
            }

            let div_y = rects.bypass_btn_rect.origin.y - 5.0;
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(rects.card_rect.origin.x + 10.0, div_y),
                end: Vec2::new(
                    rects.card_rect.origin.x + rects.card_rect.size.x - 10.0,
                    div_y,
                ),
                color: SandboxHostThemeColors::draw2d(colors.divider),
                width: 0.8,
                opacity: 0.7,
            });

            let bypass_enabled = matches!(slot.status, HostSlotStatusBadge::SafeBypass);
            let bypass_interactive = matches!(
                slot.status,
                HostSlotStatusBadge::Active | HostSlotStatusBadge::SafeBypass
            );
            let bypass_fill = if bypass_enabled {
                colors.status_warning
            } else {
                colors.panel_bg
            };
            let bypass_fg = if !bypass_interactive {
                colors.text_disabled
            } else if bypass_enabled {
                colors.best_readable_text_on(bypass_fill)
            } else {
                colors.text_primary
            };
            let bypass_label = if bypass_enabled {
                COPY_BTN_SAFE_BYPASS_OFF
            } else {
                COPY_BTN_SAFE_BYPASS_ON
            };
            cmds.push(Draw2dCommand::RoundedRect {
                rect: rects.bypass_btn_rect,
                radii: [5.0; 4],
                fill: SandboxHostThemeColors::draw2d(bypass_fill),
                stroke: SandboxHostThemeColors::draw2d(colors.control_border),
                stroke_width: 0.9,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                inset_rect(rects.bypass_btn_rect, 6.0, 4.0),
                bypass_label,
                9.5,
                SandboxHostThemeColors::draw2d(bypass_fg),
            ));

            let can_recover = matches!(slot.status, HostSlotStatusBadge::FaultIsolated);
            let recover_fill = if can_recover {
                colors.accent_primary
            } else {
                colors.panel_bg
            };
            let recover_fg = if can_recover {
                colors.best_readable_text_on(recover_fill)
            } else {
                colors.text_disabled
            };
            cmds.push(Draw2dCommand::RoundedRect {
                rect: rects.recover_btn_rect,
                radii: [5.0; 4],
                fill: SandboxHostThemeColors::draw2d(recover_fill),
                stroke: SandboxHostThemeColors::draw2d(if can_recover {
                    colors.focus_ring
                } else {
                    colors.border_subtle
                }),
                stroke_width: 0.9,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                inset_rect(rects.recover_btn_rect, 6.0, 4.0),
                COPY_BTN_RECOVER_FAULT,
                9.5,
                SandboxHostThemeColors::draw2d(recover_fg),
            ));
        }
    }

    let card_primitives = cmds.len().saturating_sub(header_primitives);

    let used_with_footer = cmds.len() + 2;
    let footer_text = format_budget_line_zh(used_with_footer, SANDBOX_HOST_PRIMITIVE_BUDGET);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.footer_rect,
        radii: [6.0; 4],
        fill: SandboxHostThemeColors::draw2d(colors.panel_bg),
        stroke: SandboxHostThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        layout.footer_text_rect,
        &footer_text,
        10.0,
        SandboxHostThemeColors::draw2d(colors.text_secondary),
    ));

    let footer_primitives = cmds
        .len()
        .saturating_sub(header_primitives + card_primitives);
    let total_primitives = cmds.len();
    (
        cmds,
        SandboxHostRenderStats {
            header_primitives,
            card_primitives,
            footer_primitives,
            total_primitives,
        },
    )
}

#[must_use]
pub fn build_sandbox_host_commands(
    state: &PluginSandboxHostUiState,
    theme_id: DawThemeId,
    viewport_width: f32,
    viewport_height: f32,
) -> Vec<Draw2dCommand> {
    build_sandbox_host_commands_with_stats(state, theme_id, viewport_width, viewport_height).0
}

#[must_use]
pub fn build_sandbox_host_layout_metrics(
    state: &PluginSandboxHostUiState,
    viewport_width: f32,
    viewport_height: f32,
) -> usize {
    build_sandbox_host_commands_with_stats(state, DawThemeId::Dark, viewport_width, viewport_height)
        .1
        .total_primitives
}

pub fn build_sandbox_host_view(
    state: &PluginSandboxHostUiState,
    theme_id: DawThemeId,
    viewport_width: f32,
    viewport_height: f32,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let layout = SandboxHostLayout::compute(state, viewport_width, viewport_height);
    let colors = SandboxHostThemeColors::for_theme(theme_id);
    let (cmds, stats) =
        build_sandbox_host_commands_with_stats(state, theme_id, viewport_width, viewport_height);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_rect.size.x))
        .height(Dim::px(layout.root_rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_SANDBOX_HOST_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_SANDBOX_HOST_CANVAS,
            Some(Vec2::new(layout.root_rect.size.x, layout.root_rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_SANDBOX_HOST_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_SANDBOX_HOST_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}

#[must_use]
pub fn hit_test_sandbox_host(
    state: &PluginSandboxHostUiState,
    viewport_width: f32,
    viewport_height: f32,
    x: f32,
    y: f32,
) -> Option<PluginSandboxHostAction> {
    let layout = SandboxHostLayout::compute(state, viewport_width, viewport_height);
    if rect_contains(layout.filter_btn_rect, x, y) {
        return Some(PluginSandboxHostAction::ToggleFaultFilter);
    }
    for card in &layout.cards {
        if rect_contains(card.bypass_btn_rect, x, y) {
            return Some(PluginSandboxHostAction::ToggleSafeBypass {
                slot_index: card.slot_index,
            });
        }
        if rect_contains(card.recover_btn_rect, x, y) {
            return Some(PluginSandboxHostAction::RecoverFault {
                slot_index: card.slot_index,
            });
        }
        if rect_contains(card.card_rect, x, y) {
            return Some(PluginSandboxHostAction::SelectSlot {
                slot_index: card.slot_index,
            });
        }
    }
    None
}
