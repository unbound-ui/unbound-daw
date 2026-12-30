use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::hot_backup_recovery_ui::copy::{
    COPY_BANNER_CRASH_TITLE, COPY_BANNER_HEALTHY_TITLE, COPY_BANNER_TAIL_INTACT,
    COPY_BANNER_TAIL_TRUNCATED, COPY_WIZARD_SUBTITLE, COPY_WIZARD_TITLE, format_payload_size_zh,
    phase_badge_copy,
};
use crate::views::hot_backup_recovery_ui::diff_preview::{
    push_confirm_modal_commands, push_diff_preview_commands,
};
use crate::views::hot_backup_recovery_ui::state::{
    Draw2dContext, Draw2dRect, HOT_BACKUP_RECOVERY_MAX_PRIMITIVES, HotBackupRecoveryLayoutMetrics,
    HotBackupRecoveryRenderStats, HotBackupRecoveryWizardState,
};
use crate::views::hot_backup_recovery_ui::theme_bridge::HotBackupRecoveryColors;
use crate::views::hot_backup_recovery_ui::timeline_list::push_timeline_list_commands;
use crate::views::studio_theme::ssot::StudioThemeTokens;

pub fn push_crash_banner_commands(
    state: &HotBackupRecoveryWizardState,
    rect: Rect,
    colors: &HotBackupRecoveryColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    let accent = if state.unclean_shutdown_detected {
        colors.status_warning
    } else {
        colors.status_success
    };

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: HotBackupRecoveryColors::draw2d(colors.panel_bg),
        stroke: HotBackupRecoveryColors::draw2d(accent),
        stroke_width: 1.5,
        opacity: 1.0,
    });

    let title = if state.unclean_shutdown_detected {
        COPY_BANNER_CRASH_TITLE
    } else {
        COPY_BANNER_HEALTHY_TITLE
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 14.0,
            rect.origin.y + 8.0,
            (rect.size.x - 160.0).max(200.0),
            18.0,
        ),
        format!("{COPY_WIZARD_TITLE} · {title}"),
        12.5,
        HotBackupRecoveryColors::draw2d(colors.text_primary),
    ));

    let tail_notice = if state.discarded_corrupt_tail_bytes > 0 {
        format!(
            "{}（已隔离 {}）",
            COPY_BANNER_TAIL_TRUNCATED,
            format_payload_size_zh(state.discarded_corrupt_tail_bytes)
        )
    } else {
        COPY_BANNER_TAIL_INTACT.to_string()
    };
    let detail_line = format!(
        "上次异常退出：{} · 自动抢救 {} 步操作 · {}",
        state.last_unclean_exit_zh, state.recovered_tx_count, tail_notice
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 14.0,
            rect.origin.y + 30.0,
            (rect.size.x - 160.0).max(200.0),
            16.0,
        ),
        detail_line,
        10.5,
        HotBackupRecoveryColors::draw2d(colors.text_secondary),
    ));

    let phase_w = 128.0;
    let phase_rect = Rect::new(
        rect.origin.x + rect.size.x - phase_w - 12.0,
        rect.origin.y + 18.0,
        phase_w,
        26.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: phase_rect,
        radii: [5.0; 4],
        fill: HotBackupRecoveryColors::draw2d(colors.overlay_bg),
        stroke: HotBackupRecoveryColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            phase_rect.origin.x + 8.0,
            phase_rect.origin.y + 5.0,
            phase_w - 16.0,
            16.0,
        ),
        phase_badge_copy(state.phase),
        10.5,
        HotBackupRecoveryColors::draw2d(colors.text_primary),
    ));

    cmds.len() - start
}

pub fn push_footer_commands(
    state: &HotBackupRecoveryWizardState,
    rect: Rect,
    colors: &HotBackupRecoveryColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: HotBackupRecoveryColors::draw2d(colors.panel_bg),
        stroke: HotBackupRecoveryColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y + 9.0,
            (rect.size.x - 280.0).max(200.0),
            16.0,
        ),
        state.status_message,
        11.0,
        HotBackupRecoveryColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x - 260.0,
            rect.origin.y + 9.0,
            248.0,
            16.0,
        ),
        COPY_WIZARD_SUBTITLE,
        10.0,
        HotBackupRecoveryColors::draw2d(colors.text_secondary),
    ));
    cmds.len() - start
}

pub fn render_hot_backup_recovery_with_stats(
    ctx: &mut Draw2dContext,
    rect: Draw2dRect,
    theme: &StudioThemeTokens,
    state: &HotBackupRecoveryWizardState,
) -> HotBackupRecoveryRenderStats {
    let start_len = ctx.len();
    let layout = HotBackupRecoveryLayoutMetrics::compute(rect);
    let colors = HotBackupRecoveryColors::from_tokens(theme);

    ctx.push(Draw2dCommand::RoundedRect {
        rect: layout.root_rect,
        radii: [10.0; 4],
        fill: HotBackupRecoveryColors::draw2d(colors.canvas_bg),
        stroke: HotBackupRecoveryColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let banner_primitives = push_crash_banner_commands(state, layout.banner_rect, &colors, ctx);
    let timeline_primitives =
        push_timeline_list_commands(state, layout.timeline_rect, &colors, ctx);
    let detail_primitives = push_diff_preview_commands(state, layout.detail_rect, &colors, ctx);
    let footer_primitives = push_footer_commands(state, layout.footer_rect, &colors, ctx);
    let modal_primitives =
        push_confirm_modal_commands(state, layout.confirm_modal_rect, &colors, ctx);

    let total_primitives = ctx.len() - start_len;
    debug_assert!(total_primitives <= HOT_BACKUP_RECOVERY_MAX_PRIMITIVES);

    HotBackupRecoveryRenderStats {
        banner_primitives,
        timeline_primitives,
        detail_primitives,
        modal_primitives,
        footer_primitives,
        total_primitives,
    }
}
