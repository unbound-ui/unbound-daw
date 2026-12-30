use unbound_ui::math::Rect;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};
use crate::views::update_center_ui::UPDATE_CENTER_MAX_PRIMITIVES;
use crate::views::update_center_ui::copy::{
    COPY_BADGE_UNVERIFIED, COPY_BADGE_VERIFIED, COPY_BTN_APPLY_DISABLED, COPY_BTN_APPLY_UPDATE,
    COPY_BTN_CHECK_UPDATE, COPY_BTN_ROLLBACK_SLOT, COPY_CHANGELOG_EMPTY, COPY_CLOSE_BTN,
    COPY_CONFIRM_BTN_CANCEL, COPY_CONFIRM_BTN_EXECUTE, COPY_CONFIRM_TARGET_PREFIX,
    COPY_CONFIRM_TITLE, COPY_CONFIRM_WARNING, COPY_DRAWER_SUBTITLE, COPY_DRAWER_TITLE,
    COPY_LABEL_CHANNEL_SECTION, COPY_LABEL_CURRENT_VERSION, COPY_LABEL_DELTA_SAVING,
    COPY_LABEL_NO_UPDATE, COPY_LABEL_PROGRESS, COPY_LABEL_STATE, COPY_LABEL_TARGET_VERSION,
    COPY_LABEL_VERIFY_BLOCKED, COPY_ROLLBACK_EMPTY, COPY_ROLLBACK_LOCKED,
    COPY_ROLLBACK_SLOT_PREFIX, COPY_SECTION_CHANGELOG, COPY_SECTION_ROLLBACK,
};
use crate::views::update_center_ui::view_model::{
    MAX_VISIBLE_CHANGELOG_ITEMS, ReleaseChannelOption, UpdateCenterViewModel,
};

pub type Draw2dPrimitive = Draw2dCommand;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RectBounds {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl RectBounds {
    #[must_use]
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    #[must_use]
    pub const fn right(self) -> f32 {
        self.x + self.w
    }

    #[must_use]
    pub const fn bottom(self) -> f32 {
        self.y + self.h
    }

    #[must_use]
    pub const fn to_rect(self) -> Rect {
        Rect::new(self.x, self.y, self.w, self.h)
    }

    #[must_use]
    pub fn intersects(self, other: Self) -> bool {
        self.x < other.right()
            && self.right() > other.x
            && self.y < other.bottom()
            && self.bottom() > other.y
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UpdateCenterLayoutMetrics {
    pub compact: bool,
    pub drawer: RectBounds,
    pub header: RectBounds,
    pub channel_bar: RectBounds,
    pub status_card: RectBounds,
    pub changelog_card: RectBounds,
    pub rollback_card: RectBounds,
    pub confirm_modal: RectBounds,
}

#[must_use]
pub fn build_update_center_metrics(viewport_w: f32, viewport_h: f32) -> UpdateCenterLayoutMetrics {
    let vw = viewport_w.max(320.0);
    let vh = viewport_h.max(480.0);
    let compact = vw < 640.0;
    let pad = if compact { 10.0 } else { 16.0 };
    let gap = if compact { 8.0 } else { 12.0 };
    let drawer_w = if compact {
        (vw - pad * 2.0).max(300.0)
    } else {
        (vw * 0.62).clamp(560.0, 760.0)
    };
    let drawer_x = (vw - drawer_w).max(0.0);
    let drawer_y = 0.0;
    let drawer_h = vh;
    let inner_x = drawer_x + pad;
    let inner_w = (drawer_w - pad * 2.0).max(260.0);

    let header_h = 56.0;
    let header = RectBounds::new(inner_x, drawer_y + pad, inner_w, header_h);

    let channel_h = 34.0;
    let channel_bar = RectBounds::new(inner_x, header.bottom() + gap, inner_w, channel_h);

    let status_h = if compact { 148.0 } else { 132.0 };
    let status_card = RectBounds::new(inner_x, channel_bar.bottom() + gap, inner_w, status_h);

    let remaining_h = (drawer_h - status_card.bottom() - pad - gap).max(200.0);
    let changelog_h = (remaining_h * 0.44).clamp(96.0, 220.0);
    let changelog_card = RectBounds::new(inner_x, status_card.bottom() + gap, inner_w, changelog_h);

    let rollback_y = changelog_card.bottom() + gap;
    let rollback_h = (drawer_h - rollback_y - pad).max(96.0);
    let rollback_card = RectBounds::new(inner_x, rollback_y, inner_w, rollback_h);

    let modal_w = (inner_w - 16.0).clamp(260.0, 420.0);
    let modal_h = if compact { 172.0 } else { 156.0 };
    let modal_x = drawer_x + (drawer_w - modal_w) * 0.5;
    let modal_y = drawer_y + (drawer_h - modal_h) * 0.5;
    let confirm_modal = RectBounds::new(modal_x, modal_y, modal_w, modal_h);

    UpdateCenterLayoutMetrics {
        compact,
        drawer: RectBounds::new(drawer_x, drawer_y, drawer_w, drawer_h),
        header,
        channel_bar,
        status_card,
        changelog_card,
        rollback_card,
        confirm_modal,
    }
}

fn push_rounded_box(
    cmds: &mut Vec<Draw2dPrimitive>,
    bounds: RectBounds,
    radius: f32,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    stroke_width: f32,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bounds.to_rect(),
        radii: [radius; 4],
        fill,
        stroke,
        stroke_width,
        opacity: 1.0,
    });
}

fn push_rect(cmds: &mut Vec<Draw2dPrimitive>, bounds: RectBounds, fill: Draw2dColor, opacity: f32) {
    cmds.push(Draw2dCommand::Rect {
        rect: bounds.to_rect(),
        fill,
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity,
    });
}

fn push_text(
    cmds: &mut Vec<Draw2dPrimitive>,
    bounds: RectBounds,
    text: impl Into<String>,
    size: f32,
    color: Draw2dColor,
) {
    cmds.push(Draw2dCommand::text(bounds.to_rect(), text, size, color));
}

#[must_use]
pub fn render_update_center_drawer(
    vm: &UpdateCenterViewModel,
    theme_id: DawThemeId,
    viewport_w: f32,
    viewport_h: f32,
) -> Vec<Draw2dPrimitive> {
    let tokens = StudioThemeTokens::for_theme(theme_id);
    let m = build_update_center_metrics(viewport_w, viewport_h);
    let mut cmds = Vec::with_capacity(96);
    let none = Draw2dColor::Token(Token::NONE);

    push_rounded_box(
        &mut cmds,
        m.drawer,
        0.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.strong.to_draw2d(),
        1.2,
    );
    push_rect(
        &mut cmds,
        RectBounds::new(m.drawer.x, m.drawer.y, m.drawer.w, 3.0),
        tokens.accent.primary.to_draw2d(),
        1.0,
    );

    render_header(&mut cmds, vm, tokens, &m);
    render_channel_bar(&mut cmds, vm, tokens, &m);
    render_status_card(&mut cmds, vm, tokens, &m, none);
    render_changelog_card(&mut cmds, vm, tokens, &m);
    render_rollback_card(&mut cmds, vm, tokens, &m);

    if let Some(pending) = vm.pending_rollback_item() {
        render_confirm_modal(&mut cmds, pending, tokens, &m);
    }

    if cmds.len() > UPDATE_CENTER_MAX_PRIMITIVES {
        cmds.truncate(UPDATE_CENTER_MAX_PRIMITIVES);
    }
    cmds
}

fn render_header(
    cmds: &mut Vec<Draw2dPrimitive>,
    vm: &UpdateCenterViewModel,
    tokens: &StudioThemeTokens,
    m: &UpdateCenterLayoutMetrics,
) {
    push_rounded_box(
        cmds,
        m.header,
        6.0,
        tokens.surface.card.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );

    let close_w = if m.compact { 52.0 } else { 64.0 };
    let text_w = (m.header.w - close_w - 28.0).max(120.0);
    push_text(
        cmds,
        RectBounds::new(m.header.x + 12.0, m.header.y + 8.0, text_w, 20.0),
        COPY_DRAWER_TITLE,
        if m.compact { 13.5 } else { 15.0 },
        tokens.text.primary.to_draw2d(),
    );
    push_text(
        cmds,
        RectBounds::new(m.header.x + 12.0, m.header.y + 30.0, text_w, 16.0),
        format!(
            "{} · {} v{}",
            COPY_DRAWER_SUBTITLE, COPY_LABEL_CURRENT_VERSION, vm.current_version
        ),
        if m.compact { 9.5 } else { 10.5 },
        tokens.text.secondary.to_draw2d(),
    );

    let close_btn = RectBounds::new(
        m.header.right() - close_w - 10.0,
        m.header.y + 14.0,
        close_w,
        28.0,
    );
    push_rounded_box(
        cmds,
        close_btn,
        5.0,
        tokens.surface.overlay.to_draw2d(),
        tokens.border.control_border.to_draw2d(),
        1.0,
    );
    push_text(
        cmds,
        RectBounds::new(
            close_btn.x + 6.0,
            close_btn.y + 6.0,
            close_btn.w - 12.0,
            16.0,
        ),
        COPY_CLOSE_BTN,
        10.5,
        tokens.text.primary.to_draw2d(),
    );
}

fn render_channel_bar(
    cmds: &mut Vec<Draw2dPrimitive>,
    vm: &UpdateCenterViewModel,
    tokens: &StudioThemeTokens,
    m: &UpdateCenterLayoutMetrics,
) {
    let label_w = if m.compact { 58.0 } else { 76.0 };
    push_text(
        cmds,
        RectBounds::new(m.channel_bar.x + 2.0, m.channel_bar.y + 9.0, label_w, 16.0),
        COPY_LABEL_CHANNEL_SECTION,
        10.5,
        tokens.text.secondary.to_draw2d(),
    );

    let gap = 6.0;
    let tabs_x = m.channel_bar.x + label_w + 6.0;
    let tabs_w = (m.channel_bar.w - label_w - 6.0).max(180.0);
    let tab_w = (tabs_w - gap * 2.0) / 3.0;

    for (idx, option) in ReleaseChannelOption::ALL.iter().copied().enumerate() {
        let active = vm.is_channel_active(option);
        let tab_rect = RectBounds::new(
            tabs_x + idx as f32 * (tab_w + gap),
            m.channel_bar.y + 3.0,
            tab_w,
            28.0,
        );
        push_rounded_box(
            cmds,
            tab_rect,
            5.0,
            if active {
                tokens.accent.selection_fill.to_draw2d()
            } else {
                tokens.surface.card.to_draw2d()
            },
            if active {
                tokens.accent.selection_border.to_draw2d()
            } else {
                tokens.border.subtle.to_draw2d()
            },
            if active { 1.4 } else { 1.0 },
        );
        push_text(
            cmds,
            RectBounds::new(
                tab_rect.x + 6.0,
                tab_rect.y + 6.0,
                (tab_rect.w - 12.0).max(16.0),
                16.0,
            ),
            option.label(),
            if m.compact { 9.5 } else { 10.5 },
            if active {
                tokens.text.primary.to_draw2d()
            } else {
                tokens.text.secondary.to_draw2d()
            },
        );
    }
}

fn render_status_card(
    cmds: &mut Vec<Draw2dPrimitive>,
    vm: &UpdateCenterViewModel,
    tokens: &StudioThemeTokens,
    m: &UpdateCenterLayoutMetrics,
    none: Draw2dColor,
) {
    let card = m.status_card;
    push_rounded_box(
        cmds,
        card,
        6.0,
        tokens.surface.card.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );

    let target_text = match &vm.target_version {
        Some(ver) => format!("{} v{}", COPY_LABEL_TARGET_VERSION, ver),
        None => COPY_LABEL_NO_UPDATE.to_string(),
    };
    let badge_w = if m.compact { 86.0 } else { 104.0 };
    let title_w = (card.w - badge_w - 32.0).max(120.0);

    push_text(
        cmds,
        RectBounds::new(card.x + 12.0, card.y + 10.0, title_w, 18.0),
        target_text,
        if m.compact { 12.0 } else { 13.0 },
        tokens.text.primary.to_draw2d(),
    );

    let sig_badge = RectBounds::new(card.right() - badge_w - 12.0, card.y + 9.0, badge_w, 22.0);
    let (sig_fill, sig_border, sig_text_color, sig_label) = if vm.signature_verified {
        (
            tokens.status.success_soft.to_draw2d(),
            tokens.status.success.to_draw2d(),
            tokens.status.success.to_draw2d(),
            COPY_BADGE_VERIFIED,
        )
    } else {
        (
            tokens.status.error_soft.to_draw2d(),
            tokens.status.error.to_draw2d(),
            tokens.status.error.to_draw2d(),
            COPY_BADGE_UNVERIFIED,
        )
    };
    push_rounded_box(cmds, sig_badge, 4.0, sig_fill, sig_border, 1.0);
    push_text(
        cmds,
        RectBounds::new(
            sig_badge.x + 6.0,
            sig_badge.y + 4.0,
            sig_badge.w - 12.0,
            14.0,
        ),
        sig_label,
        9.5,
        sig_text_color,
    );

    let permille = vm.clamped_progress_permille();
    let ratio = vm.clamped_progress_ratio();
    let percent_display = permille / 10;
    let saving = vm.clamped_delta_saving();
    push_text(
        cmds,
        RectBounds::new(card.x + 12.0, card.y + 34.0, card.w - 24.0, 16.0),
        format!(
            "{}：{} · {}：{}% · {}：{}%",
            COPY_LABEL_STATE,
            vm.state_label,
            COPY_LABEL_DELTA_SAVING,
            saving,
            COPY_LABEL_PROGRESS,
            percent_display
        ),
        if m.compact { 9.5 } else { 10.5 },
        tokens.text.secondary.to_draw2d(),
    );

    let bar_y = card.y + 58.0;
    let bar_w = (card.w - 24.0).max(120.0);
    let bar_h = 10.0;
    let bar_track = RectBounds::new(card.x + 12.0, bar_y, bar_w, bar_h);
    push_rounded_box(
        cmds,
        bar_track,
        5.0,
        tokens.acoustic_meter.track_bg.to_draw2d(),
        none,
        0.0,
    );
    if ratio > 0.0 {
        let fill_w = (bar_w * ratio).clamp(6.0, bar_w);
        let fill_color = if vm.signature_verified {
            tokens.accent.primary.to_draw2d()
        } else {
            tokens.status.warning.to_draw2d()
        };
        push_rounded_box(
            cmds,
            RectBounds::new(bar_track.x, bar_track.y, fill_w, bar_h),
            5.0,
            fill_color,
            none,
            0.0,
        );
    }

    let btn_y = bar_track.bottom() + 14.0;
    let btn_h = 28.0;
    let check_w = if m.compact { 84.0 } else { 96.0 };
    let apply_w = if m.compact { 92.0 } else { 112.0 };
    let check_btn = RectBounds::new(card.x + 12.0, btn_y, check_w, btn_h);
    push_rounded_box(
        cmds,
        check_btn,
        5.0,
        tokens.surface.overlay.to_draw2d(),
        tokens.border.control_border.to_draw2d(),
        1.0,
    );
    push_text(
        cmds,
        RectBounds::new(
            check_btn.x + 8.0,
            check_btn.y + 6.0,
            check_btn.w - 16.0,
            16.0,
        ),
        COPY_BTN_CHECK_UPDATE,
        10.5,
        tokens.text.primary.to_draw2d(),
    );

    let can_apply = vm.can_apply_update();
    let apply_btn = RectBounds::new(check_btn.right() + 8.0, btn_y, apply_w, btn_h);
    push_rounded_box(
        cmds,
        apply_btn,
        5.0,
        if can_apply {
            tokens.accent.primary.to_draw2d()
        } else {
            tokens.surface.overlay.to_draw2d()
        },
        if can_apply {
            tokens.accent.primary.to_draw2d()
        } else {
            tokens.border.subtle.to_draw2d()
        },
        1.0,
    );
    push_text(
        cmds,
        RectBounds::new(
            apply_btn.x + 8.0,
            apply_btn.y + 6.0,
            apply_btn.w - 16.0,
            16.0,
        ),
        if can_apply {
            COPY_BTN_APPLY_UPDATE
        } else {
            COPY_BTN_APPLY_DISABLED
        },
        10.5,
        if can_apply {
            tokens.text.on_accent.to_draw2d()
        } else {
            tokens.text.disabled.to_draw2d()
        },
    );

    if !vm.signature_verified && vm.target_version.is_some() {
        let hint_y = if m.compact {
            btn_y + btn_h + 6.0
        } else {
            btn_y + 6.0
        };
        let hint_x = if m.compact {
            card.x + 12.0
        } else {
            apply_btn.right() + 10.0
        };
        let hint_w = (card.right() - hint_x - 10.0).max(80.0);
        push_text(
            cmds,
            RectBounds::new(hint_x, hint_y, hint_w, 16.0),
            COPY_LABEL_VERIFY_BLOCKED,
            9.5,
            tokens.status.error.to_draw2d(),
        );
    }
}

fn render_changelog_card(
    cmds: &mut Vec<Draw2dPrimitive>,
    vm: &UpdateCenterViewModel,
    tokens: &StudioThemeTokens,
    m: &UpdateCenterLayoutMetrics,
) {
    let card = m.changelog_card;
    push_rounded_box(
        cmds,
        card,
        6.0,
        tokens.surface.card.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );
    push_text(
        cmds,
        RectBounds::new(card.x + 12.0, card.y + 10.0, card.w - 24.0, 18.0),
        COPY_SECTION_CHANGELOG,
        12.0,
        tokens.text.primary.to_draw2d(),
    );

    let line_y_start = card.y + 34.0;
    let line_h = 20.0;
    if vm.changelog_items.is_empty() {
        push_text(
            cmds,
            RectBounds::new(card.x + 12.0, line_y_start, card.w - 24.0, 18.0),
            COPY_CHANGELOG_EMPTY,
            10.5,
            tokens.text.secondary.to_draw2d(),
        );
        return;
    }

    let max_rows = ((card.h - 44.0) / line_h).floor().max(1.0) as usize;
    let limit = max_rows.min(MAX_VISIBLE_CHANGELOG_ITEMS);
    for (idx, item) in vm.changelog_items.iter().take(limit).enumerate() {
        let y = line_y_start + idx as f32 * line_h;
        push_text(
            cmds,
            RectBounds::new(card.x + 14.0, y, card.w - 28.0, 17.0),
            format!("· {}", item),
            10.0,
            tokens.text.secondary.to_draw2d(),
        );
    }
}

fn render_rollback_card(
    cmds: &mut Vec<Draw2dPrimitive>,
    vm: &UpdateCenterViewModel,
    tokens: &StudioThemeTokens,
    m: &UpdateCenterLayoutMetrics,
) {
    let card = m.rollback_card;
    push_rounded_box(
        cmds,
        card,
        6.0,
        tokens.surface.card.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );
    push_text(
        cmds,
        RectBounds::new(card.x + 12.0, card.y + 10.0, card.w - 24.0, 18.0),
        COPY_SECTION_ROLLBACK,
        12.0,
        tokens.text.primary.to_draw2d(),
    );

    let slots = vm.visible_rollback_slots();
    if slots.is_empty() {
        push_text(
            cmds,
            RectBounds::new(card.x + 12.0, card.y + 36.0, card.w - 24.0, 18.0),
            COPY_ROLLBACK_EMPTY,
            10.5,
            tokens.text.secondary.to_draw2d(),
        );
        return;
    }

    let row_gap = 8.0;
    let row_h = 44.0;
    let start_y = card.y + 34.0;
    let btn_w = if m.compact { 78.0 } else { 92.0 };

    for (idx, slot) in slots.iter().enumerate() {
        let y = start_y + idx as f32 * (row_h + row_gap);
        if y + row_h > card.bottom() - 6.0 {
            break;
        }
        let selected = vm.confirm_rollback_slot == Some(slot.slot_index);
        let row_rect = RectBounds::new(card.x + 10.0, y, card.w - 20.0, row_h);
        push_rounded_box(
            cmds,
            row_rect,
            5.0,
            tokens.surface.overlay.to_draw2d(),
            if selected {
                tokens.status.warning.to_draw2d()
            } else {
                tokens.border.subtle.to_draw2d()
            },
            if selected { 1.4 } else { 1.0 },
        );

        let info_w = (row_rect.w - btn_w - 24.0).max(100.0);
        push_text(
            cmds,
            RectBounds::new(row_rect.x + 10.0, row_rect.y + 6.0, info_w, 16.0),
            format!(
                "{} {} · v{}（{}）",
                COPY_ROLLBACK_SLOT_PREFIX, slot.slot_index, slot.version, slot.channel_label
            ),
            10.5,
            tokens.text.primary.to_draw2d(),
        );
        push_text(
            cmds,
            RectBounds::new(row_rect.x + 10.0, row_rect.y + 24.0, info_w, 14.0),
            format!(
                "{} · {}",
                slot.installed_date,
                if slot.verified {
                    COPY_BADGE_VERIFIED
                } else {
                    COPY_BADGE_UNVERIFIED
                }
            ),
            9.0,
            tokens.text.secondary.to_draw2d(),
        );

        let btn_rect = RectBounds::new(
            row_rect.right() - btn_w - 8.0,
            row_rect.y + 9.0,
            btn_w,
            26.0,
        );
        push_rounded_box(
            cmds,
            btn_rect,
            4.0,
            if slot.can_rollback {
                tokens.surface.card.to_draw2d()
            } else {
                tokens.surface.canvas.to_draw2d()
            },
            if slot.can_rollback {
                tokens.border.control_border.to_draw2d()
            } else {
                tokens.border.subtle.to_draw2d()
            },
            1.0,
        );
        push_text(
            cmds,
            RectBounds::new(btn_rect.x + 6.0, btn_rect.y + 5.0, btn_rect.w - 12.0, 16.0),
            if slot.can_rollback {
                COPY_BTN_ROLLBACK_SLOT
            } else {
                COPY_ROLLBACK_LOCKED
            },
            9.5,
            if slot.can_rollback {
                tokens.text.primary.to_draw2d()
            } else {
                tokens.text.disabled.to_draw2d()
            },
        );
    }
}

fn render_confirm_modal(
    cmds: &mut Vec<Draw2dPrimitive>,
    pending: &crate::views::update_center_ui::view_model::RollbackSlotItem,
    tokens: &StudioThemeTokens,
    m: &UpdateCenterLayoutMetrics,
) {
    cmds.push(Draw2dCommand::Rect {
        rect: m.drawer.to_rect(),
        fill: tokens.surface.canvas.to_draw2d(),
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 0.65,
    });

    let modal = m.confirm_modal;
    push_rounded_box(
        cmds,
        modal,
        8.0,
        tokens.surface.overlay.to_draw2d(),
        tokens.status.warning.to_draw2d(),
        1.6,
    );
    push_text(
        cmds,
        RectBounds::new(modal.x + 14.0, modal.y + 14.0, modal.w - 28.0, 20.0),
        COPY_CONFIRM_TITLE,
        13.0,
        tokens.status.warning.to_draw2d(),
    );
    push_text(
        cmds,
        RectBounds::new(modal.x + 14.0, modal.y + 42.0, modal.w - 28.0, 32.0),
        COPY_CONFIRM_WARNING,
        10.5,
        tokens.text.primary.to_draw2d(),
    );
    push_text(
        cmds,
        RectBounds::new(modal.x + 14.0, modal.y + 78.0, modal.w - 28.0, 18.0),
        format!(
            "{}：v{}（{}）",
            COPY_CONFIRM_TARGET_PREFIX, pending.version, pending.channel_label
        ),
        10.5,
        tokens.text.secondary.to_draw2d(),
    );

    let btn_y = modal.bottom() - 40.0;
    let btn_w = 88.0;
    let exec_rect = RectBounds::new(modal.right() - btn_w - 14.0, btn_y, btn_w, 28.0);
    let cancel_rect = RectBounds::new(exec_rect.x - btn_w - 10.0, btn_y, btn_w, 28.0);

    push_rounded_box(
        cmds,
        cancel_rect,
        5.0,
        tokens.surface.card.to_draw2d(),
        tokens.border.control_border.to_draw2d(),
        1.0,
    );
    push_text(
        cmds,
        RectBounds::new(
            cancel_rect.x + 8.0,
            cancel_rect.y + 6.0,
            cancel_rect.w - 16.0,
            16.0,
        ),
        COPY_CONFIRM_BTN_CANCEL,
        10.5,
        tokens.text.primary.to_draw2d(),
    );

    push_rounded_box(
        cmds,
        exec_rect,
        5.0,
        tokens.status.warning.to_draw2d(),
        tokens.status.warning.to_draw2d(),
        1.0,
    );
    push_text(
        cmds,
        RectBounds::new(
            exec_rect.x + 8.0,
            exec_rect.y + 6.0,
            exec_rect.w - 16.0,
            16.0,
        ),
        COPY_CONFIRM_BTN_EXECUTE,
        10.5,
        tokens.text.on_accent.to_draw2d(),
    );
}
