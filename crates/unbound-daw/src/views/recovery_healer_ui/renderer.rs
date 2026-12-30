use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::recovery_healer_ui::copy::{
    COPY_BTN_CLEAN_CACHE, COPY_BTN_REDETECT, COPY_BTN_RESTORE, COPY_CACHE_PROTECTED_HINT,
    COPY_CACHE_TITLE, COPY_WIZARD_SUBTITLE, COPY_WIZARD_TITLE, banner_copy, tab_copy,
};
use crate::views::recovery_healer_ui::diff_card::push_repair_diff_card_commands;
use crate::views::recovery_healer_ui::state::{
    DriverBannerLevel, RecoveryHealerWizardState, RecoveryWizardTab,
};
use crate::views::recovery_healer_ui::theme_bridge::RecoveryHealerColors;
use crate::views::studio_theme::palette::Rgba8;

fn driver_level_color(level: DriverBannerLevel, colors: &RecoveryHealerColors) -> Rgba8 {
    match level {
        DriverBannerLevel::Healthy => colors.status_success,
        DriverBannerLevel::FallbackSafeOutput => colors.status_warning,
        DriverBannerLevel::SilentClockMode => colors.status_error,
    }
}

pub fn push_banner_commands(
    state: &RecoveryHealerWizardState,
    rect: Rect,
    colors: &RecoveryHealerColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    if state.banner_dismissed || rect.size.y <= 1.0 {
        return 0;
    }
    let start = cmds.len();
    let accent = driver_level_color(state.driver_level, colors);

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: RecoveryHealerColors::draw2d(colors.panel_bg),
        stroke: RecoveryHealerColors::draw2d(accent),
        stroke_width: 1.5,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 14.0,
            rect.origin.y + 8.0,
            (rect.size.x - 200.0).max(160.0),
            18.0,
        ),
        banner_copy(state.driver_level),
        12.0,
        RecoveryHealerColors::draw2d(colors.text_primary),
    ));

    let dev_detail = format!(
        "{} · {} 赫兹 / {} 采样缓冲",
        state.active_device_label, state.sample_rate_hz, state.buffer_frames
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 14.0,
            rect.origin.y + 28.0,
            (rect.size.x - 200.0).max(160.0),
            16.0,
        ),
        dev_detail,
        10.0,
        RecoveryHealerColors::draw2d(colors.text_secondary),
    ));

    let btn_rect = Rect::new(
        rect.origin.x + rect.size.x - 168.0,
        rect.origin.y + 11.0,
        154.0,
        30.0,
    );
    let btn_stroke = if state.focus_index == 0 {
        colors.focus_ring
    } else {
        colors.accent_primary
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: btn_rect,
        radii: [6.0; 4],
        fill: RecoveryHealerColors::draw2d(colors.accent_primary),
        stroke: RecoveryHealerColors::draw2d(btn_stroke),
        stroke_width: if state.focus_index == 0 { 2.0 } else { 1.0 },
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            btn_rect.origin.x + 10.0,
            btn_rect.origin.y + 7.0,
            134.0,
            16.0,
        ),
        COPY_BTN_REDETECT,
        11.0,
        RecoveryHealerColors::draw2d(colors.text_on_accent),
    ));

    cmds.len() - start
}

pub fn push_tabs_commands(
    state: &RecoveryHealerWizardState,
    rect: Rect,
    colors: &RecoveryHealerColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: RecoveryHealerColors::draw2d(colors.panel_bg),
        stroke: RecoveryHealerColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let count = RecoveryWizardTab::ALL.len() as f32;
    let gap = 8.0;
    let tab_w = ((rect.size.x - 20.0 - gap * (count - 1.0)) / count).max(80.0);
    let tab_h = 26.0;
    let y = rect.origin.y + 6.0;

    for (idx, tab) in RecoveryWizardTab::ALL.iter().copied().enumerate() {
        let x = rect.origin.x + 10.0 + (idx as f32) * (tab_w + gap);
        let active = state.active_tab == tab;
        let focused = state.focus_index == idx + 1;
        let fill = if active {
            colors.selection_fill
        } else {
            colors.card_bg
        };
        let stroke = if focused {
            colors.focus_ring
        } else if active {
            colors.selection_border
        } else {
            colors.control_border
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x, y, tab_w, tab_h),
            radii: [6.0; 4],
            fill: RecoveryHealerColors::draw2d(fill),
            stroke: RecoveryHealerColors::draw2d(stroke),
            stroke_width: if focused { 2.0 } else { 1.0 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(x + 8.0, y + 5.0, tab_w - 16.0, 16.0),
            tab_copy(tab),
            11.0,
            RecoveryHealerColors::draw2d(colors.text_primary),
        ));
    }

    cmds.len() - start
}

pub fn push_body_commands(
    state: &RecoveryHealerWizardState,
    rect: Rect,
    colors: &RecoveryHealerColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    let focused_action = state.focus_index == 5;

    match state.active_tab {
        RecoveryWizardTab::ProjectRepair => {
            let _ = push_repair_diff_card_commands(
                state.repair_diff.as_ref(),
                rect,
                colors,
                focused_action,
                cmds,
            );
        }
        RecoveryWizardTab::DriverHeal => {
            cmds.push(Draw2dCommand::RoundedRect {
                rect,
                radii: [8.0; 4],
                fill: RecoveryHealerColors::draw2d(colors.card_bg),
                stroke: RecoveryHealerColors::draw2d(colors.border_subtle),
                stroke_width: 1.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    rect.origin.x + 16.0,
                    rect.origin.y + 14.0,
                    rect.size.x - 32.0,
                    20.0,
                ),
                COPY_WIZARD_TITLE,
                14.0,
                RecoveryHealerColors::draw2d(colors.text_primary),
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    rect.origin.x + 16.0,
                    rect.origin.y + 40.0,
                    rect.size.x - 32.0,
                    18.0,
                ),
                COPY_WIZARD_SUBTITLE,
                11.0,
                RecoveryHealerColors::draw2d(colors.text_secondary),
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    rect.origin.x + 16.0,
                    rect.origin.y + 72.0,
                    rect.size.x - 32.0,
                    18.0,
                ),
                format!(
                    "当前输出：{}（{} 赫兹 / {} 采样）",
                    state.active_device_label, state.sample_rate_hz, state.buffer_frames
                ),
                12.0,
                RecoveryHealerColors::draw2d(colors.text_primary),
            ));
        }
        RecoveryWizardTab::CrashRestore => {
            cmds.push(Draw2dCommand::RoundedRect {
                rect,
                radii: [8.0; 4],
                fill: RecoveryHealerColors::draw2d(colors.card_bg),
                stroke: RecoveryHealerColors::draw2d(colors.border_subtle),
                stroke_width: 1.0,
                opacity: 1.0,
            });
            for (idx, pt) in state.recovery_points.iter().take(6).enumerate() {
                let row_y = rect.origin.y + 14.0 + (idx as f32) * 38.0;
                let selected = idx == state.selected_point;
                cmds.push(Draw2dCommand::RoundedRect {
                    rect: Rect::new(rect.origin.x + 14.0, row_y, rect.size.x - 28.0, 32.0),
                    radii: [6.0; 4],
                    fill: RecoveryHealerColors::draw2d(if selected {
                        colors.selection_fill
                    } else {
                        colors.panel_bg
                    }),
                    stroke: RecoveryHealerColors::draw2d(if selected {
                        colors.selection_border
                    } else {
                        colors.border_subtle
                    }),
                    stroke_width: 1.0,
                    opacity: 1.0,
                });
                cmds.push(Draw2dCommand::text(
                    Rect::new(rect.origin.x + 24.0, row_y + 8.0, rect.size.x - 48.0, 16.0),
                    format!("{} · {}", pt.label_zh, pt.timestamp_zh),
                    11.0,
                    RecoveryHealerColors::draw2d(colors.text_primary),
                ));
            }
            let btn_y = (rect.origin.y + rect.size.y - 42.0).max(rect.origin.y + 140.0);
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(rect.origin.x + 14.0, btn_y, 170.0, 30.0),
                radii: [6.0; 4],
                fill: RecoveryHealerColors::draw2d(colors.accent_primary),
                stroke: RecoveryHealerColors::draw2d(if focused_action {
                    colors.focus_ring
                } else {
                    colors.accent_primary
                }),
                stroke_width: if focused_action { 2.0 } else { 1.0 },
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(rect.origin.x + 26.0, btn_y + 7.0, 146.0, 16.0),
                COPY_BTN_RESTORE,
                12.0,
                RecoveryHealerColors::draw2d(colors.text_on_accent),
            ));
        }
        RecoveryWizardTab::CacheCleanup => {
            cmds.push(Draw2dCommand::RoundedRect {
                rect,
                radii: [8.0; 4],
                fill: RecoveryHealerColors::draw2d(colors.card_bg),
                stroke: RecoveryHealerColors::draw2d(colors.border_subtle),
                stroke_width: 1.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    rect.origin.x + 16.0,
                    rect.origin.y + 14.0,
                    rect.size.x - 32.0,
                    20.0,
                ),
                COPY_CACHE_TITLE,
                14.0,
                RecoveryHealerColors::draw2d(colors.text_primary),
            ));
            let mb = (state.reclaimable_bytes as f64) / (1024.0 * 1024.0);
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    rect.origin.x + 16.0,
                    rect.origin.y + 44.0,
                    rect.size.x - 32.0,
                    18.0,
                ),
                format!(
                    "可清理陈旧文件 {} 项（约 {mb:.1} 兆字节），受保护活跃文件 {} 项",
                    state.reclaimable_files, state.protected_files
                ),
                12.0,
                RecoveryHealerColors::draw2d(colors.text_primary),
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    rect.origin.x + 16.0,
                    rect.origin.y + 70.0,
                    rect.size.x - 32.0,
                    16.0,
                ),
                COPY_CACHE_PROTECTED_HINT,
                11.0,
                RecoveryHealerColors::draw2d(colors.status_success),
            ));
            let btn_y = (rect.origin.y + rect.size.y - 42.0).max(rect.origin.y + 120.0);
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(rect.origin.x + 16.0, btn_y, 184.0, 30.0),
                radii: [6.0; 4],
                fill: RecoveryHealerColors::draw2d(colors.accent_primary),
                stroke: RecoveryHealerColors::draw2d(if focused_action {
                    colors.focus_ring
                } else {
                    colors.accent_primary
                }),
                stroke_width: if focused_action { 2.0 } else { 1.0 },
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(rect.origin.x + 28.0, btn_y + 7.0, 160.0, 16.0),
                COPY_BTN_CLEAN_CACHE,
                12.0,
                RecoveryHealerColors::draw2d(colors.text_on_accent),
            ));
        }
    }

    cmds.len() - start
}

pub fn push_footer_commands(
    state: &RecoveryHealerWizardState,
    rect: Rect,
    colors: &RecoveryHealerColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: RecoveryHealerColors::draw2d(colors.panel_bg),
        stroke: RecoveryHealerColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y + 9.0,
            rect.size.x - 24.0,
            16.0,
        ),
        state.status_message,
        11.0,
        RecoveryHealerColors::draw2d(colors.text_secondary),
    ));
    cmds.len() - start
}
