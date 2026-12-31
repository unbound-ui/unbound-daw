use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{AlignX, AlignY, Draw2dColor, Draw2dCommand, ElideMode};

use crate::views::live_failover_monitor_ui::copy::{
    COPY_ACTION_ACK_ALERTS, COPY_ACTION_DRY_RUN, COPY_ACTION_LOCK_OFF, COPY_ACTION_LOCK_ON,
    COPY_ACTION_SWITCH_BACK, COPY_ACTION_SWITCHOVER, COPY_ALERT_CRITICAL, COPY_ALERT_HEALTHY,
    COPY_ALERT_WARNING, COPY_BRIDGE_TITLE, COPY_CUE_PREFIX, COPY_EVENTS_EMPTY, COPY_EVENTS_TITLE,
    COPY_FOOTER_READY, COPY_HEALTH_CRITICAL, COPY_HEALTH_HEALTHY, COPY_HEALTH_OFFLINE,
    COPY_HEALTH_WARNING, COPY_LINK_DEGRADED, COPY_LINK_DISCONNECTED, COPY_LINK_FAILED_OVER,
    COPY_LINK_SWITCHING, COPY_LINK_SYNCED, COPY_MACHINE_LIVE, COPY_MACHINE_MUTED,
    COPY_METRIC_BUFFER, COPY_METRIC_CPU, COPY_METRIC_DRIFT, COPY_METRIC_HEARTBEAT,
    COPY_METRIC_LAST_SWITCH, COPY_METRIC_PACKET_LOSS, COPY_METRIC_SWITCH_COUNT, COPY_MODE_AUTO,
    COPY_MODE_LOCKED, COPY_MODE_MANUAL, COPY_PANEL_TITLE, COPY_ROLE_ISOLATED, COPY_ROLE_PRIMARY,
    COPY_ROLE_STANDBY, COPY_SYNC_CHECKSUM_ERR, COPY_SYNC_CHECKSUM_OK, COPY_TIMELINE_EMPTY,
    COPY_TIMELINE_THRESHOLD, COPY_TIMELINE_TITLE, COPY_UNIT_COUNT, COPY_UNIT_MS, COPY_UNIT_PERCENT,
    COPY_UNIT_US,
};
use crate::views::live_failover_monitor_ui::state::{
    DEFAULT_HUD_HEIGHT_PX, DEFAULT_HUD_WIDTH_PX, Draw2dScene, FailoverEventSeverity,
    FailoverLinkState, FailoverMachineVm, LIVE_FAILOVER_HUD_MAX_PRIMITIVES,
    LIVE_FAILOVER_MAX_EVENTS, LIVE_FAILOVER_MAX_TIMELINE_POINTS, LiveFailoverMonitorVm,
    LiveFailoverRenderStats, MachineHealthStatus, MachineRole, TransitionMode, format_drift_us,
    format_ms, format_percent, sanitize_dimension,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

const OUTER_PAD: f32 = 16.0;
const SECTION_GAP: f32 = 12.0;
const BORDER_THIN: f32 = 1.0;
const BORDER_EMPH: f32 = 2.0;
const CARD_RADIUS: f32 = 8.0;
const PILL_RADIUS: f32 = 5.0;

#[derive(Clone, Copy)]
struct FailoverPalette {
    canvas_bg: Draw2dColor,
    panel_bg: Draw2dColor,
    card_bg: Draw2dColor,
    header_bg: Draw2dColor,
    border_subtle: Draw2dColor,
    border_strong: Draw2dColor,
    divider: Draw2dColor,
    focus_ring: Draw2dColor,
    text_primary: Draw2dColor,
    text_secondary: Draw2dColor,
    text_on_accent: Draw2dColor,
    accent_primary: Draw2dColor,
    accent_soft: Draw2dColor,
    status_ok: Draw2dColor,
    status_ok_soft: Draw2dColor,
    status_warn: Draw2dColor,
    status_warn_soft: Draw2dColor,
    status_err: Draw2dColor,
    status_err_soft: Draw2dColor,
    meter_track: Draw2dColor,
    meter_green: Draw2dColor,
    meter_yellow: Draw2dColor,
    meter_red: Draw2dColor,
}

impl FailoverPalette {
    fn from_tokens(theme_id: DawThemeId, tokens: &StudioThemeTokens) -> Self {
        let active = if tokens.id == theme_id {
            tokens
        } else {
            StudioThemeTokens::for_theme(theme_id)
        };
        Self {
            canvas_bg: active.surface.canvas.to_draw2d(),
            panel_bg: active.surface.panel.to_draw2d(),
            card_bg: active.surface.card.to_draw2d(),
            header_bg: active.timeline.ruler_bg.to_draw2d(),
            border_subtle: active.border.subtle.to_draw2d(),
            border_strong: active.border.strong.to_draw2d(),
            divider: active.border.divider.to_draw2d(),
            focus_ring: active.border.focus_ring.to_draw2d(),
            text_primary: active.text.primary.to_draw2d(),
            text_secondary: active.text.secondary.to_draw2d(),
            text_on_accent: active.text.on_accent.to_draw2d(),
            accent_primary: active.accent.primary.to_draw2d(),
            accent_soft: active.accent.soft.to_draw2d(),
            status_ok: active.status.success.to_draw2d(),
            status_ok_soft: active.status.success_soft.to_draw2d(),
            status_warn: active.status.warning.to_draw2d(),
            status_warn_soft: active.status.warning_soft.to_draw2d(),
            status_err: active.status.error.to_draw2d(),
            status_err_soft: active.status.error_soft.to_draw2d(),
            meter_track: active.acoustic_meter.track_bg.to_draw2d(),
            meter_green: active.acoustic_meter.green.to_draw2d(),
            meter_yellow: active.acoustic_meter.yellow.to_draw2d(),
            meter_red: active.acoustic_meter.red.to_draw2d(),
        }
    }
}

fn none_color() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
}

fn rect_right(rect: Rect) -> f32 {
    rect.origin.x + rect.size.x
}

fn rect_bottom(rect: Rect) -> f32 {
    rect.origin.y + rect.size.y
}

fn push_if_budget(scene: &mut Draw2dScene, base_len: usize, command: Draw2dCommand) -> bool {
    if scene.len().saturating_sub(base_len) >= LIVE_FAILOVER_HUD_MAX_PRIMITIVES {
        return false;
    }
    scene.push(command);
    true
}

fn push_rect(
    scene: &mut Draw2dScene,
    base_len: usize,
    rect: Rect,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    stroke_width: f32,
) {
    let _ = push_if_budget(
        scene,
        base_len,
        Draw2dCommand::Rect {
            rect,
            fill,
            stroke,
            stroke_width,
            opacity: 1.0,
        },
    );
}

fn push_rounded_rect(
    scene: &mut Draw2dScene,
    base_len: usize,
    rect: Rect,
    radius: f32,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    stroke_width: f32,
) {
    let _ = push_if_budget(
        scene,
        base_len,
        Draw2dCommand::RoundedRect {
            rect,
            radii: [radius, radius, radius, radius],
            fill,
            stroke,
            stroke_width,
            opacity: 1.0,
        },
    );
}

fn push_line(
    scene: &mut Draw2dScene,
    base_len: usize,
    start: Vec2,
    end: Vec2,
    color: Draw2dColor,
    width: f32,
) {
    let _ = push_if_budget(
        scene,
        base_len,
        Draw2dCommand::Line {
            start,
            end,
            color,
            width,
            opacity: 1.0,
        },
    );
}

fn push_text(
    scene: &mut Draw2dScene,
    base_len: usize,
    bounds: Rect,
    text: String,
    font_size: f32,
    color: Draw2dColor,
    weight: u16,
    align_x: AlignX,
) {
    let _ = push_if_budget(
        scene,
        base_len,
        Draw2dCommand::Text {
            bounds,
            text,
            font_size,
            color,
            weight,
            align_x,
            align_y: AlignY::Middle,
            elide: Some(ElideMode::End),
            family: None,
            opacity: 1.0,
        },
    );
}

fn link_status_style(
    palette: &FailoverPalette,
    state: FailoverLinkState,
) -> (&'static str, Draw2dColor, Draw2dColor) {
    match state {
        FailoverLinkState::Synchronized => {
            (COPY_LINK_SYNCED, palette.status_ok, palette.status_ok_soft)
        }
        FailoverLinkState::Degraded => (
            COPY_LINK_DEGRADED,
            palette.status_warn,
            palette.status_warn_soft,
        ),
        FailoverLinkState::Switching => (
            COPY_LINK_SWITCHING,
            palette.accent_primary,
            palette.accent_soft,
        ),
        FailoverLinkState::FailedOver => (
            COPY_LINK_FAILED_OVER,
            palette.status_err,
            palette.status_err_soft,
        ),
        FailoverLinkState::Disconnected => (
            COPY_LINK_DISCONNECTED,
            palette.status_err,
            palette.status_err_soft,
        ),
    }
}

fn machine_health_style(
    palette: &FailoverPalette,
    status: MachineHealthStatus,
) -> (&'static str, Draw2dColor, Draw2dColor) {
    match status {
        MachineHealthStatus::Healthy => (
            COPY_HEALTH_HEALTHY,
            palette.status_ok,
            palette.status_ok_soft,
        ),
        MachineHealthStatus::Warning => (
            COPY_HEALTH_WARNING,
            palette.status_warn,
            palette.status_warn_soft,
        ),
        MachineHealthStatus::Critical => (
            COPY_HEALTH_CRITICAL,
            palette.status_err,
            palette.status_err_soft,
        ),
        MachineHealthStatus::Offline => (
            COPY_HEALTH_OFFLINE,
            palette.status_err,
            palette.status_err_soft,
        ),
    }
}

fn role_label(role: MachineRole) -> &'static str {
    match role {
        MachineRole::Primary => COPY_ROLE_PRIMARY,
        MachineRole::Standby => COPY_ROLE_STANDBY,
        MachineRole::Isolated => COPY_ROLE_ISOLATED,
    }
}

fn mode_label(mode: TransitionMode) -> &'static str {
    match mode {
        TransitionMode::AutoHotStandby => COPY_MODE_AUTO,
        TransitionMode::ManualArmed => COPY_MODE_MANUAL,
        TransitionMode::LockedOut => COPY_MODE_LOCKED,
    }
}

fn meter_color(palette: &FailoverPalette, ratio: f32) -> Draw2dColor {
    if ratio >= 0.85 {
        palette.meter_red
    } else if ratio >= 0.60 {
        palette.meter_yellow
    } else {
        palette.meter_green
    }
}

fn render_header(
    scene: &mut Draw2dScene,
    base_len: usize,
    palette: &FailoverPalette,
    header_rect: Rect,
    vm: &LiveFailoverMonitorVm,
) {
    push_rect(
        scene,
        base_len,
        header_rect,
        palette.header_bg,
        palette.border_subtle,
        BORDER_THIN,
    );

    let title_x = header_rect.origin.x + OUTER_PAD;
    let title_w = (header_rect.size.x * 0.34).max(160.0);
    push_text(
        scene,
        base_len,
        Rect::new(title_x, header_rect.origin.y + 6.0, title_w, 24.0),
        COPY_PANEL_TITLE.to_string(),
        16.0,
        palette.text_primary,
        700,
        AlignX::Left,
    );

    let cue_text = if vm.setlist_cue.is_empty() {
        format!("{COPY_CUE_PREFIX} --")
    } else {
        format!("{COPY_CUE_PREFIX}: {}", vm.setlist_cue)
    };
    push_text(
        scene,
        base_len,
        Rect::new(title_x, header_rect.origin.y + 30.0, title_w, 18.0),
        cue_text,
        12.0,
        palette.text_secondary,
        400,
        AlignX::Left,
    );

    let (link_text, link_fg, link_bg) = link_status_style(palette, vm.link_state);
    let badge_h = 28.0;
    let badge_y = header_rect.origin.y + (header_rect.size.y - badge_h) * 0.5;
    let status_w = 136.0;
    let status_x = title_x + title_w + 12.0;
    if status_x + status_w < rect_right(header_rect) - 180.0 {
        push_rounded_rect(
            scene,
            base_len,
            Rect::new(status_x, badge_y, status_w, badge_h),
            PILL_RADIUS,
            link_bg,
            link_fg,
            BORDER_THIN,
        );
        push_text(
            scene,
            base_len,
            Rect::new(status_x + 4.0, badge_y, status_w - 8.0, badge_h),
            link_text.to_string(),
            12.0,
            link_fg,
            600,
            AlignX::Center,
        );
    }

    let mode_w = 88.0;
    let btn_w = 88.0;
    let btn_gap = 8.0;
    let right_edge = rect_right(header_rect) - OUTER_PAD;

    let switch_x = right_edge - btn_w;
    let switch_label = if vm.link_state == FailoverLinkState::FailedOver {
        COPY_ACTION_SWITCH_BACK
    } else {
        COPY_ACTION_SWITCHOVER
    };
    let switch_bg = if vm.lock_guard_active {
        palette.panel_bg
    } else {
        palette.accent_primary
    };
    let switch_fg = if vm.lock_guard_active {
        palette.text_secondary
    } else {
        palette.text_on_accent
    };
    if switch_x > status_x + status_w + 8.0 {
        push_rounded_rect(
            scene,
            base_len,
            Rect::new(switch_x, badge_y, btn_w, badge_h),
            PILL_RADIUS,
            switch_bg,
            palette.border_strong,
            BORDER_THIN,
        );
        push_text(
            scene,
            base_len,
            Rect::new(switch_x + 4.0, badge_y, btn_w - 8.0, badge_h),
            switch_label.to_string(),
            12.0,
            switch_fg,
            600,
            AlignX::Center,
        );
    }

    let lock_x = switch_x - btn_gap - btn_w;
    let lock_text = if vm.lock_guard_active {
        COPY_ACTION_LOCK_OFF
    } else {
        COPY_ACTION_LOCK_ON
    };
    let lock_bg = if vm.lock_guard_active {
        palette.status_warn_soft
    } else {
        palette.card_bg
    };
    let lock_fg = if vm.lock_guard_active {
        palette.status_warn
    } else {
        palette.text_primary
    };
    if lock_x > status_x + status_w + 8.0 {
        push_rounded_rect(
            scene,
            base_len,
            Rect::new(lock_x, badge_y, btn_w, badge_h),
            PILL_RADIUS,
            lock_bg,
            lock_fg,
            BORDER_THIN,
        );
        push_text(
            scene,
            base_len,
            Rect::new(lock_x + 4.0, badge_y, btn_w - 8.0, badge_h),
            lock_text.to_string(),
            12.0,
            lock_fg,
            600,
            AlignX::Center,
        );
    }

    let dry_run_x = lock_x - btn_gap - btn_w;
    if dry_run_x > status_x + status_w + 8.0 {
        push_rounded_rect(
            scene,
            base_len,
            Rect::new(dry_run_x, badge_y, btn_w, badge_h),
            PILL_RADIUS,
            palette.card_bg,
            palette.border_strong,
            BORDER_THIN,
        );
        push_text(
            scene,
            base_len,
            Rect::new(dry_run_x + 4.0, badge_y, btn_w - 8.0, badge_h),
            COPY_ACTION_DRY_RUN.to_string(),
            12.0,
            palette.text_primary,
            600,
            AlignX::Center,
        );
    }

    let mode_x = dry_run_x - btn_gap - mode_w;
    if mode_x > status_x + status_w + 8.0 {
        push_rounded_rect(
            scene,
            base_len,
            Rect::new(mode_x, badge_y, mode_w, badge_h),
            PILL_RADIUS,
            palette.panel_bg,
            palette.border_subtle,
            BORDER_THIN,
        );
        push_text(
            scene,
            base_len,
            Rect::new(mode_x + 4.0, badge_y, mode_w - 8.0, badge_h),
            mode_label(vm.transition_mode).to_string(),
            11.0,
            palette.text_secondary,
            500,
            AlignX::Center,
        );
    }
}

fn render_metric_bar(
    scene: &mut Draw2dScene,
    base_len: usize,
    palette: &FailoverPalette,
    row_rect: Rect,
    label: &str,
    ratio: f32,
    value_text: String,
) {
    let label_w = (row_rect.size.x * 0.30).max(76.0);
    let value_w = 64.0;
    let bar_x = row_rect.origin.x + label_w + 8.0;
    let bar_w = (row_rect.size.x - label_w - value_w - 16.0).max(24.0);
    let bar_h = 8.0;
    let bar_y = row_rect.origin.y + (row_rect.size.y - bar_h) * 0.5;

    push_text(
        scene,
        base_len,
        Rect::new(
            row_rect.origin.x,
            row_rect.origin.y,
            label_w,
            row_rect.size.y,
        ),
        label.to_string(),
        12.0,
        palette.text_secondary,
        500,
        AlignX::Left,
    );

    push_rounded_rect(
        scene,
        base_len,
        Rect::new(bar_x, bar_y, bar_w, bar_h),
        4.0,
        palette.meter_track,
        none_color(),
        0.0,
    );

    let fill_w = (bar_w * ratio).max(0.0);
    if fill_w >= 2.0 {
        push_rounded_rect(
            scene,
            base_len,
            Rect::new(bar_x, bar_y, fill_w, bar_h),
            4.0,
            meter_color(palette, ratio),
            none_color(),
            0.0,
        );
    }

    push_text(
        scene,
        base_len,
        Rect::new(
            bar_x + bar_w + 8.0,
            row_rect.origin.y,
            value_w,
            row_rect.size.y,
        ),
        value_text,
        12.0,
        palette.text_primary,
        600,
        AlignX::Right,
    );
}

fn render_machine_card(
    scene: &mut Draw2dScene,
    base_len: usize,
    palette: &FailoverPalette,
    card_rect: Rect,
    machine: &FailoverMachineVm,
) {
    let is_primary = machine.role == MachineRole::Primary;
    let (health_text, health_fg, health_bg) = machine_health_style(palette, machine.status);
    let border_color = if is_primary {
        palette.focus_ring
    } else if machine.has_alert() {
        health_fg
    } else {
        palette.border_subtle
    };
    let border_w = if is_primary { BORDER_EMPH } else { BORDER_THIN };

    push_rounded_rect(
        scene,
        base_len,
        card_rect,
        CARD_RADIUS,
        palette.card_bg,
        border_color,
        border_w,
    );

    let inner_x = card_rect.origin.x + 14.0;
    let inner_w = (card_rect.size.x - 28.0).max(40.0);
    let top_y = card_rect.origin.y + 12.0;

    push_text(
        scene,
        base_len,
        Rect::new(inner_x, top_y, (inner_w * 0.45).max(80.0), 22.0),
        machine.label.clone(),
        15.0,
        palette.text_primary,
        700,
        AlignX::Left,
    );

    let role_badge_w = 72.0;
    let role_badge_x = inner_x + inner_w - role_badge_w;
    let role_bg = if is_primary {
        palette.accent_soft
    } else {
        palette.panel_bg
    };
    let role_fg = if is_primary {
        palette.accent_primary
    } else {
        palette.text_secondary
    };
    push_rounded_rect(
        scene,
        base_len,
        Rect::new(role_badge_x, top_y, role_badge_w, 22.0),
        PILL_RADIUS,
        role_bg,
        role_fg,
        BORDER_THIN,
    );
    push_text(
        scene,
        base_len,
        Rect::new(role_badge_x + 4.0, top_y, role_badge_w - 8.0, 22.0),
        role_label(machine.role).to_string(),
        11.0,
        role_fg,
        600,
        AlignX::Center,
    );

    let pill_y = top_y + 28.0;
    push_rounded_rect(
        scene,
        base_len,
        Rect::new(inner_x, pill_y, 76.0, 20.0),
        4.0,
        health_bg,
        health_fg,
        BORDER_THIN,
    );
    push_text(
        scene,
        base_len,
        Rect::new(inner_x + 4.0, pill_y, 68.0, 20.0),
        health_text.to_string(),
        11.0,
        health_fg,
        600,
        AlignX::Center,
    );

    let checksum_text = if machine.sync_checksum_ok {
        COPY_SYNC_CHECKSUM_OK
    } else {
        COPY_SYNC_CHECKSUM_ERR
    };
    let checksum_fg = if machine.sync_checksum_ok {
        palette.status_ok
    } else {
        palette.status_err
    };
    push_text(
        scene,
        base_len,
        Rect::new(inner_x + 84.0, pill_y, (inner_w - 168.0).max(40.0), 20.0),
        checksum_text.to_string(),
        11.0,
        checksum_fg,
        500,
        AlignX::Left,
    );

    let mute_text = if machine.muted {
        COPY_MACHINE_MUTED
    } else {
        COPY_MACHINE_LIVE
    };
    let mute_fg = if machine.muted {
        palette.status_warn
    } else {
        palette.status_ok
    };
    push_text(
        scene,
        base_len,
        Rect::new(inner_x + inner_w - 78.0, pill_y, 78.0, 20.0),
        mute_text.to_string(),
        11.0,
        mute_fg,
        600,
        AlignX::Right,
    );

    let div_y = pill_y + 28.0;
    push_line(
        scene,
        base_len,
        Vec2::new(inner_x, div_y),
        Vec2::new(inner_x + inner_w, div_y),
        palette.divider,
        BORDER_THIN,
    );

    let stat_y = div_y + 8.0;
    let half_w = (inner_w - 12.0) * 0.5;
    let hb_val = format!(
        "{} {COPY_UNIT_MS}",
        format_ms(machine.sanitized_heartbeat_ms())
    );
    push_text(
        scene,
        base_len,
        Rect::new(inner_x, stat_y, half_w, 18.0),
        format!("{COPY_METRIC_HEARTBEAT}: {hb_val}"),
        12.0,
        palette.text_primary,
        600,
        AlignX::Left,
    );
    let drift_val = format!(
        "{} {COPY_UNIT_US}",
        format_drift_us(machine.sanitized_drift_us())
    );
    push_text(
        scene,
        base_len,
        Rect::new(inner_x + half_w + 12.0, stat_y, half_w, 18.0),
        format!("{COPY_METRIC_DRIFT}: {drift_val}"),
        12.0,
        palette.text_primary,
        600,
        AlignX::Right,
    );

    let bar_start_y = stat_y + 26.0;
    let row_h = 22.0;
    let cpu = machine.clamped_cpu();
    render_metric_bar(
        scene,
        base_len,
        palette,
        Rect::new(inner_x, bar_start_y, inner_w, row_h),
        COPY_METRIC_CPU,
        cpu,
        format!("{COPY_UNIT_PERCENT} {}", format_percent(cpu)),
    );
    let buf = machine.clamped_buffer();
    render_metric_bar(
        scene,
        base_len,
        palette,
        Rect::new(inner_x, bar_start_y + row_h + 4.0, inner_w, row_h),
        COPY_METRIC_BUFFER,
        buf,
        format!("{COPY_UNIT_PERCENT} {}", format_percent(buf)),
    );
    let loss = machine.clamped_packet_loss();
    render_metric_bar(
        scene,
        base_len,
        palette,
        Rect::new(inner_x, bar_start_y + (row_h + 4.0) * 2.0, inner_w, row_h),
        COPY_METRIC_PACKET_LOSS,
        loss,
        format!("{COPY_UNIT_PERCENT} {}", format_percent(loss)),
    );
}

fn render_sync_bridge(
    scene: &mut Draw2dScene,
    base_len: usize,
    palette: &FailoverPalette,
    bridge_rect: Rect,
    vm: &LiveFailoverMonitorVm,
) {
    let (_, accent_fg, accent_bg) = link_status_style(palette, vm.link_state);
    push_rounded_rect(
        scene,
        base_len,
        bridge_rect,
        CARD_RADIUS,
        palette.panel_bg,
        accent_fg,
        BORDER_THIN,
    );

    let inner_x = bridge_rect.origin.x + 10.0;
    let inner_w = (bridge_rect.size.x - 20.0).max(20.0);
    let top_y = bridge_rect.origin.y + 16.0;

    push_text(
        scene,
        base_len,
        Rect::new(inner_x, top_y, inner_w, 20.0),
        COPY_BRIDGE_TITLE.to_string(),
        13.0,
        palette.text_primary,
        700,
        AlignX::Center,
    );

    let track_y = top_y + 34.0;
    push_rounded_rect(
        scene,
        base_len,
        Rect::new(inner_x, track_y, inner_w, 12.0),
        6.0,
        palette.meter_track,
        none_color(),
        0.0,
    );
    let progress_w = (inner_w * vm.clamped_sync_progress()).max(0.0);
    if progress_w >= 2.0 {
        push_rounded_rect(
            scene,
            base_len,
            Rect::new(inner_x, track_y, progress_w, 12.0),
            6.0,
            accent_fg,
            none_color(),
            0.0,
        );
    }

    push_line(
        scene,
        base_len,
        Vec2::new(bridge_rect.origin.x, track_y + 30.0),
        Vec2::new(rect_right(bridge_rect), track_y + 30.0),
        accent_fg,
        BORDER_EMPH,
    );

    let stats_y = track_y + 42.0;
    push_rounded_rect(
        scene,
        base_len,
        Rect::new(inner_x, stats_y, inner_w, 34.0),
        PILL_RADIUS,
        accent_bg,
        none_color(),
        0.0,
    );
    push_text(
        scene,
        base_len,
        Rect::new(inner_x + 4.0, stats_y, inner_w - 8.0, 16.0),
        COPY_METRIC_LAST_SWITCH.to_string(),
        10.0,
        palette.text_secondary,
        500,
        AlignX::Center,
    );
    push_text(
        scene,
        base_len,
        Rect::new(inner_x + 4.0, stats_y + 16.0, inner_w - 8.0, 16.0),
        format!(
            "{} {COPY_UNIT_MS}",
            format_ms(vm.sanitized_last_switchover_ms())
        ),
        12.0,
        accent_fg,
        700,
        AlignX::Center,
    );

    push_text(
        scene,
        base_len,
        Rect::new(inner_x, stats_y + 42.0, inner_w, 20.0),
        format!(
            "{COPY_METRIC_SWITCH_COUNT}: {} {COPY_UNIT_COUNT}",
            vm.switchover_count
        ),
        11.0,
        palette.text_secondary,
        500,
        AlignX::Center,
    );
}

fn render_timeline_panel(
    scene: &mut Draw2dScene,
    base_len: usize,
    palette: &FailoverPalette,
    panel_rect: Rect,
    vm: &LiveFailoverMonitorVm,
) -> usize {
    push_rounded_rect(
        scene,
        base_len,
        panel_rect,
        CARD_RADIUS,
        palette.panel_bg,
        palette.border_subtle,
        BORDER_THIN,
    );

    let inner_x = panel_rect.origin.x + 14.0;
    let inner_w = (panel_rect.size.x - 28.0).max(40.0);
    let title_y = panel_rect.origin.y + 10.0;

    push_text(
        scene,
        base_len,
        Rect::new(inner_x, title_y, (inner_w * 0.5).max(120.0), 20.0),
        COPY_TIMELINE_TITLE.to_string(),
        13.0,
        palette.text_primary,
        700,
        AlignX::Left,
    );

    let threshold_ms = vm.sanitized_threshold_ms();
    push_text(
        scene,
        base_len,
        Rect::new(inner_x + inner_w - 160.0, title_y, 160.0, 20.0),
        format!(
            "{COPY_TIMELINE_THRESHOLD}: {} {COPY_UNIT_MS}",
            format_ms(threshold_ms)
        ),
        11.0,
        palette.status_warn,
        500,
        AlignX::Right,
    );

    let plot_y = title_y + 28.0;
    let plot_h = (panel_rect.size.y - 50.0).max(40.0);
    let plot_rect = Rect::new(inner_x, plot_y, inner_w, plot_h);
    push_rect(
        scene,
        base_len,
        plot_rect,
        palette.meter_track,
        palette.divider,
        BORDER_THIN,
    );

    let max_scale_ms = (threshold_ms * 2.0).max(10.0);
    let thresh_y = plot_y + plot_h * (1.0 - (threshold_ms / max_scale_ms).clamp(0.0, 1.0));
    push_line(
        scene,
        base_len,
        Vec2::new(inner_x, thresh_y),
        Vec2::new(inner_x + inner_w, thresh_y),
        palette.status_warn,
        BORDER_THIN,
    );

    if vm.timeline.is_empty() {
        push_text(
            scene,
            base_len,
            plot_rect,
            COPY_TIMELINE_EMPTY.to_string(),
            12.0,
            palette.text_secondary,
            500,
            AlignX::Center,
        );
        return 0;
    }

    let sample_count = vm.timeline.len().min(LIVE_FAILOVER_MAX_TIMELINE_POINTS);
    let start_idx = vm.timeline.len().saturating_sub(sample_count);
    let slice = &vm.timeline[start_idx..];
    let step_w = inner_w / sample_count as f32;
    let bar_w = (step_w - 2.0).max(2.0);

    for (idx, sample) in slice.iter().enumerate() {
        let ratio = sample.normalized_heartbeat(max_scale_ms);
        let h = (plot_h * ratio).max(2.0);
        let x = inner_x + idx as f32 * step_w + 1.0;
        let y = plot_y + plot_h - h;
        let color = if sample.failover_active {
            palette.status_err
        } else if sample.heartbeat_ms >= threshold_ms {
            palette.status_warn
        } else {
            palette.status_ok
        };
        push_rect(
            scene,
            base_len,
            Rect::new(x, y, bar_w, h),
            color,
            none_color(),
            0.0,
        );
    }

    sample_count
}

fn render_events_panel(
    scene: &mut Draw2dScene,
    base_len: usize,
    palette: &FailoverPalette,
    panel_rect: Rect,
    vm: &LiveFailoverMonitorVm,
) -> usize {
    push_rounded_rect(
        scene,
        base_len,
        panel_rect,
        CARD_RADIUS,
        palette.panel_bg,
        palette.border_subtle,
        BORDER_THIN,
    );

    let inner_x = panel_rect.origin.x + 14.0;
    let inner_w = (panel_rect.size.x - 28.0).max(40.0);
    let title_y = panel_rect.origin.y + 10.0;

    push_text(
        scene,
        base_len,
        Rect::new(inner_x, title_y, (inner_w - 92.0).max(80.0), 20.0),
        COPY_EVENTS_TITLE.to_string(),
        13.0,
        palette.text_primary,
        700,
        AlignX::Left,
    );

    let ack_w = 80.0;
    let ack_x = inner_x + inner_w - ack_w;
    let ack_bg = if vm.unacknowledged_alerts > 0 {
        palette.status_warn_soft
    } else {
        palette.card_bg
    };
    let ack_fg = if vm.unacknowledged_alerts > 0 {
        palette.status_warn
    } else {
        palette.text_secondary
    };
    push_rounded_rect(
        scene,
        base_len,
        Rect::new(ack_x, title_y - 1.0, ack_w, 22.0),
        4.0,
        ack_bg,
        ack_fg,
        BORDER_THIN,
    );
    push_text(
        scene,
        base_len,
        Rect::new(ack_x + 4.0, title_y - 1.0, ack_w - 8.0, 22.0),
        COPY_ACTION_ACK_ALERTS.to_string(),
        11.0,
        ack_fg,
        600,
        AlignX::Center,
    );

    let list_y = title_y + 28.0;
    let list_h = (panel_rect.size.y - 46.0).max(24.0);

    if vm.events.is_empty() {
        push_text(
            scene,
            base_len,
            Rect::new(inner_x, list_y, inner_w, list_h),
            COPY_EVENTS_EMPTY.to_string(),
            12.0,
            palette.text_secondary,
            500,
            AlignX::Center,
        );
        return 0;
    }

    let row_h = 24.0;
    let max_fit = (list_h / row_h).floor().max(1.0) as usize;
    let count = vm.events.len().min(LIVE_FAILOVER_MAX_EVENTS).min(max_fit);
    let start_idx = vm.events.len().saturating_sub(count);
    let slice = &vm.events[start_idx..];

    for (idx, event) in slice.iter().rev().enumerate() {
        let y = list_y + idx as f32 * row_h;
        let dot_color = match event.severity {
            FailoverEventSeverity::Info => palette.status_ok,
            FailoverEventSeverity::Warning => palette.status_warn,
            FailoverEventSeverity::Critical => palette.status_err,
        };
        push_rounded_rect(
            scene,
            base_len,
            Rect::new(inner_x, y + 7.0, 8.0, 8.0),
            4.0,
            dot_color,
            none_color(),
            0.0,
        );
        push_text(
            scene,
            base_len,
            Rect::new(inner_x + 14.0, y, 86.0, row_h),
            event.timecode.clone(),
            11.0,
            palette.text_secondary,
            500,
            AlignX::Left,
        );
        push_text(
            scene,
            base_len,
            Rect::new(inner_x + 104.0, y, (inner_w - 104.0).max(24.0), row_h),
            event.summary.clone(),
            12.0,
            palette.text_primary,
            500,
            AlignX::Left,
        );
    }

    count
}

fn render_footer(
    scene: &mut Draw2dScene,
    base_len: usize,
    palette: &FailoverPalette,
    footer_rect: Rect,
    vm: &LiveFailoverMonitorVm,
) {
    let (banner_text, banner_fg, banner_bg) = if vm.has_critical_alert() {
        (
            COPY_ALERT_CRITICAL,
            palette.status_err,
            palette.status_err_soft,
        )
    } else if vm.has_warning_alert() {
        (
            COPY_ALERT_WARNING,
            palette.status_warn,
            palette.status_warn_soft,
        )
    } else {
        (
            COPY_ALERT_HEALTHY,
            palette.status_ok,
            palette.status_ok_soft,
        )
    };

    push_rect(
        scene,
        base_len,
        footer_rect,
        banner_bg,
        banner_fg,
        BORDER_THIN,
    );

    let pad_x = footer_rect.origin.x + OUTER_PAD;
    let right_w = 150.0;
    let msg_w = (footer_rect.size.x - OUTER_PAD * 2.0 - right_w).max(60.0);

    push_text(
        scene,
        base_len,
        Rect::new(pad_x, footer_rect.origin.y, msg_w, footer_rect.size.y),
        banner_text.to_string(),
        12.0,
        banner_fg,
        600,
        AlignX::Left,
    );
    push_text(
        scene,
        base_len,
        Rect::new(
            pad_x + msg_w,
            footer_rect.origin.y,
            right_w,
            footer_rect.size.y,
        ),
        COPY_FOOTER_READY.to_string(),
        11.0,
        palette.text_secondary,
        500,
        AlignX::Right,
    );
}

#[must_use]
pub fn render_live_failover_monitor_scene(
    scene: &mut Draw2dScene,
    vm: &LiveFailoverMonitorVm,
    bounds: Rect,
    theme_id: DawThemeId,
) -> LiveFailoverRenderStats {
    let tokens = StudioThemeTokens::for_theme(theme_id);
    render_live_failover_monitor_with_tokens(scene, vm, bounds, theme_id, tokens)
}

#[must_use]
pub fn render_live_failover_monitor_with_tokens(
    scene: &mut Draw2dScene,
    vm: &LiveFailoverMonitorVm,
    bounds: Rect,
    theme_id: DawThemeId,
    tokens: &StudioThemeTokens,
) -> LiveFailoverRenderStats {
    let base_len = scene.len();
    let palette = FailoverPalette::from_tokens(theme_id, tokens);
    let width = sanitize_dimension(bounds.size.x, DEFAULT_HUD_WIDTH_PX);
    let height = sanitize_dimension(bounds.size.y, DEFAULT_HUD_HEIGHT_PX);
    let origin_x = if bounds.origin.x.is_finite() {
        bounds.origin.x
    } else {
        0.0
    };
    let origin_y = if bounds.origin.y.is_finite() {
        bounds.origin.y
    } else {
        0.0
    };
    let root = Rect::new(origin_x, origin_y, width, height);

    push_rect(scene, base_len, root, palette.canvas_bg, none_color(), 0.0);

    let header_h = 56.0;
    let footer_h = 36.0;
    let header_rect = Rect::new(root.origin.x, root.origin.y, root.size.x, header_h);
    let footer_rect = Rect::new(
        root.origin.x,
        rect_bottom(root) - footer_h,
        root.size.x,
        footer_h,
    );
    render_header(scene, base_len, &palette, header_rect, vm);

    let body_y = rect_bottom(header_rect) + SECTION_GAP;
    let body_h = (footer_rect.origin.y - body_y - SECTION_GAP).max(160.0);
    let content_x = root.origin.x + OUTER_PAD;
    let content_w = (root.size.x - OUTER_PAD * 2.0).max(200.0);

    let deck_h = (body_h * 0.48).clamp(180.0, 250.0);
    let bridge_w = (content_w * 0.16).clamp(140.0, 210.0);
    let card_w = ((content_w - bridge_w - SECTION_GAP * 2.0) * 0.5).max(120.0);

    let primary_rect = Rect::new(content_x, body_y, card_w, deck_h);
    let bridge_rect = Rect::new(content_x + card_w + SECTION_GAP, body_y, bridge_w, deck_h);
    let standby_rect = Rect::new(
        content_x + card_w + bridge_w + SECTION_GAP * 2.0,
        body_y,
        card_w,
        deck_h,
    );

    render_machine_card(scene, base_len, &palette, primary_rect, &vm.primary);
    render_sync_bridge(scene, base_len, &palette, bridge_rect, vm);
    render_machine_card(scene, base_len, &palette, standby_rect, &vm.standby);

    let lower_y = body_y + deck_h + SECTION_GAP;
    let lower_h = (footer_rect.origin.y - lower_y - SECTION_GAP).max(96.0);
    let timeline_w = (content_w * 0.58).max(160.0);
    let events_w = (content_w - timeline_w - SECTION_GAP).max(120.0);

    let timeline_rect = Rect::new(content_x, lower_y, timeline_w, lower_h);
    let events_rect = Rect::new(
        content_x + timeline_w + SECTION_GAP,
        lower_y,
        events_w,
        lower_h,
    );

    let rendered_timeline_points =
        render_timeline_panel(scene, base_len, &palette, timeline_rect, vm);
    let rendered_events = render_events_panel(scene, base_len, &palette, events_rect, vm);

    render_footer(scene, base_len, &palette, footer_rect, vm);

    let primitive_count = scene.len().saturating_sub(base_len);
    LiveFailoverRenderStats {
        primitive_count,
        within_budget: primitive_count <= LIVE_FAILOVER_HUD_MAX_PRIMITIVES,
        rendered_events,
        rendered_timeline_points,
    }
}
