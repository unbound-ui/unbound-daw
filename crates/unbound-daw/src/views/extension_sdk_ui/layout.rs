use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::extension_sdk_ui::copy::{
    COPY_BADGE_SIG_INVALID, COPY_BTN_ENABLE_CONSENT, COPY_BTN_EXPORT_BUNDLE,
    COPY_BTN_EXPORT_DISABLED, COPY_BTN_EXT_DISABLE, COPY_BTN_EXT_ENABLE, COPY_BTN_EXT_QUARANTINE,
    COPY_BTN_EXT_REVERIFY, COPY_BTN_REVOKE_CONSENT, COPY_CONSENT_DENIED, COPY_CONSENT_ENABLED,
    COPY_CONSENT_HINT, COPY_EMPTY_EXTENSIONS_DESC, COPY_EMPTY_EXTENSIONS_TITLE,
    COPY_HEADER_BADGE_ALERT, COPY_HEADER_BADGE_SAFE, COPY_INTEGRITY_FAILED, COPY_INTEGRITY_OK,
    COPY_INTEGRITY_PENDING, COPY_LABEL_BUNDLE_ID, COPY_LABEL_CERT_SCORE, COPY_LABEL_INTEGRITY,
    COPY_LABEL_PARAM_COUNT, COPY_LABEL_SCRUBBED, COPY_METRIC_AVG_SCORE, COPY_METRIC_ENABLED,
    COPY_METRIC_QUARANTINED, COPY_METRIC_SCORE_NONE, COPY_METRIC_TOTAL, COPY_PANEL_SUBTITLE,
    COPY_PANEL_TITLE, COPY_REDACTION_SUMMARY, COPY_SECTION_BUNDLE, COPY_SECTION_CONSENT,
    COPY_SECTION_REDACTION, COPY_TAB_DIAGNOSTICS, COPY_TAB_EXTENSIONS, COPY_TRUNCATED_NOTICE,
    COPY_VALUE_BUNDLE_NONE, format_cert_score, format_extension_meta, format_param_count,
    format_scrubbed_count, format_tab_with_count, signature_badge_label, status_label,
};
use crate::views::extension_sdk_ui::view_model::{
    ExtensionCardStatus, ExtensionCardView, ExtensionPanelTab, ExtensionSdkPanelViewModel,
};
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub const EXTENSION_SDK_UI_MAX_PRIMITIVES: usize = 950;
const CARD_PRIMITIVE_RESERVE: usize = 16;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PanelColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub control_border: Rgba8,
    pub divider: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_disabled: Rgba8,
    pub text_on_accent: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_soft: Rgba8,
    pub selection_fill: Rgba8,
    pub selection_border: Rgba8,
    pub status_success: Rgba8,
    pub status_warning: Rgba8,
    pub status_error: Rgba8,
    pub meter_track: Rgba8,
}

impl PanelColors {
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
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_disabled: tokens.text.disabled,
            text_on_accent: tokens.text.on_accent,
            accent_primary: tokens.accent.primary,
            accent_soft: tokens.accent.soft,
            selection_fill: tokens.accent.selection_fill,
            selection_border: tokens.accent.selection_border,
            status_success: tokens.status.success,
            status_warning: tokens.status.warning,
            status_error: tokens.status.error,
            meter_track: tokens.acoustic_meter.track_bg,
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
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RenderStats {
    pub primitive_count: usize,
    pub within_budget: bool,
    pub tab_rendered: ExtensionPanelTab,
    pub extensions_rendered: usize,
    pub extensions_truncated: bool,
}

fn push_pill(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    fill: Rgba8,
    stroke: Rgba8,
    text_color: Rgba8,
    font_size: f32,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: PanelColors::draw2d(fill),
        stroke: PanelColors::draw2d(stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 8.0,
            rect.origin.y + (rect.size.y - 14.0).max(0.0) * 0.5,
            (rect.size.x - 16.0).max(16.0),
            14.0,
        ),
        label,
        font_size,
        PanelColors::draw2d(text_color),
    ));
}

fn push_header(
    cmds: &mut Vec<Draw2dCommand>,
    vm: &ExtensionSdkPanelViewModel,
    colors: &PanelColors,
    x: f32,
    y: f32,
    w: f32,
) -> f32 {
    let header_h = 58.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(x, y, w, header_h),
        radii: [8.0; 4],
        fill: PanelColors::draw2d(colors.panel_bg),
        stroke: PanelColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let badge_w = 132.0_f32.min((w - 28.0).max(88.0));
    let title_w = (w - badge_w - 40.0).max(80.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(x + 14.0, y + 10.0, title_w, 20.0),
        COPY_PANEL_TITLE,
        15.0,
        PanelColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(x + 14.0, y + 32.0, title_w, 16.0),
        COPY_PANEL_SUBTITLE,
        10.0,
        PanelColors::draw2d(colors.text_secondary),
    ));

    let has_alert = vm.has_alerts();
    let badge_label = if has_alert {
        COPY_HEADER_BADGE_ALERT
    } else {
        COPY_HEADER_BADGE_SAFE
    };
    let badge_fill = if has_alert {
        colors.status_error
    } else {
        colors.status_success
    };
    if w >= 280.0 {
        push_pill(
            cmds,
            Rect::new(x + w - badge_w - 12.0, y + 16.0, badge_w, 26.0),
            badge_label,
            badge_fill,
            badge_fill,
            colors.text_on_accent,
            9.5,
        );
    }

    y + header_h + 10.0
}

fn push_tabs(
    cmds: &mut Vec<Draw2dCommand>,
    vm: &ExtensionSdkPanelViewModel,
    colors: &PanelColors,
    x: f32,
    y: f32,
    w: f32,
) -> f32 {
    let tab_h = 34.0;
    let gap = 8.0;
    let tab_w = ((w - gap) * 0.5).max(80.0);
    let active = vm.active_tab();

    let diag_active = active == ExtensionPanelTab::Diagnostics;
    let diag_rect = Rect::new(x, y, tab_w, tab_h);
    push_pill(
        cmds,
        diag_rect,
        COPY_TAB_DIAGNOSTICS,
        if diag_active {
            colors.selection_fill
        } else {
            colors.card_bg
        },
        if diag_active {
            colors.selection_border
        } else {
            colors.border_subtle
        },
        if diag_active {
            colors.text_primary
        } else {
            colors.text_secondary
        },
        11.0,
    );
    if diag_active {
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(diag_rect.origin.x + 10.0, diag_rect.origin.y + tab_h - 2.0),
            end: Vec2::new(
                diag_rect.origin.x + tab_w - 10.0,
                diag_rect.origin.y + tab_h - 2.0,
            ),
            color: PanelColors::draw2d(colors.accent_primary),
            width: 2.0,
            opacity: 1.0,
        });
    }

    let ext_active = active == ExtensionPanelTab::Extensions;
    let ext_label = format_tab_with_count(COPY_TAB_EXTENSIONS, vm.extensions.len());
    let ext_rect = Rect::new(x + tab_w + gap, y, tab_w, tab_h);
    push_pill(
        cmds,
        ext_rect,
        &ext_label,
        if ext_active {
            colors.selection_fill
        } else {
            colors.card_bg
        },
        if ext_active {
            colors.selection_border
        } else {
            colors.border_subtle
        },
        if ext_active {
            colors.text_primary
        } else {
            colors.text_secondary
        },
        11.0,
    );
    if ext_active {
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(ext_rect.origin.x + 10.0, ext_rect.origin.y + tab_h - 2.0),
            end: Vec2::new(
                ext_rect.origin.x + tab_w - 10.0,
                ext_rect.origin.y + tab_h - 2.0,
            ),
            color: PanelColors::draw2d(colors.accent_primary),
            width: 2.0,
            opacity: 1.0,
        });
    }

    y + tab_h + 12.0
}

fn push_diagnostics_tab(
    cmds: &mut Vec<Draw2dCommand>,
    vm: &ExtensionSdkPanelViewModel,
    colors: &PanelColors,
    x: f32,
    mut y: f32,
    w: f32,
) {
    let consent_h = 92.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(x, y, w, consent_h),
        radii: [8.0; 4],
        fill: PanelColors::draw2d(colors.panel_bg),
        stroke: PanelColors::draw2d(if vm.telemetry_consent_enabled {
            colors.status_success
        } else {
            colors.border_strong
        }),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(x + 20.0, y + 24.0),
        radius: 5.0,
        fill: PanelColors::draw2d(if vm.telemetry_consent_enabled {
            colors.status_success
        } else {
            colors.status_warning
        }),
        stroke: PanelColors::draw2d(colors.border_subtle),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(x + 32.0, y + 14.0, (w - 170.0).max(80.0), 18.0),
        COPY_SECTION_CONSENT,
        12.0,
        PanelColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(x + 16.0, y + 40.0, (w - 160.0).max(80.0), 18.0),
        if vm.telemetry_consent_enabled {
            COPY_CONSENT_ENABLED
        } else {
            COPY_CONSENT_DENIED
        },
        11.0,
        PanelColors::draw2d(if vm.telemetry_consent_enabled {
            colors.status_success
        } else {
            colors.status_warning
        }),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(x + 16.0, y + 64.0, (w - 32.0).max(80.0), 16.0),
        COPY_CONSENT_HINT,
        9.5,
        PanelColors::draw2d(colors.text_secondary),
    ));

    let toggle_w = 112.0_f32.min((w - 28.0).max(76.0));
    push_pill(
        cmds,
        Rect::new(x + w - toggle_w - 14.0, y + 14.0, toggle_w, 28.0),
        if vm.telemetry_consent_enabled {
            COPY_BTN_REVOKE_CONSENT
        } else {
            COPY_BTN_ENABLE_CONSENT
        },
        if vm.telemetry_consent_enabled {
            colors.card_bg
        } else {
            colors.accent_primary
        },
        if vm.telemetry_consent_enabled {
            colors.control_border
        } else {
            colors.accent_primary
        },
        if vm.telemetry_consent_enabled {
            colors.text_primary
        } else {
            colors.text_on_accent
        },
        10.0,
    );

    y += consent_h + 12.0;

    let summary_h = 118.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(x, y, w, summary_h),
        radii: [8.0; 4],
        fill: PanelColors::draw2d(colors.panel_bg),
        stroke: PanelColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(x + 16.0, y + 12.0, (w - 32.0).max(80.0), 18.0),
        COPY_SECTION_BUNDLE,
        12.0,
        PanelColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(x + 16.0, y + 36.0),
        end: Vec2::new(x + w - 16.0, y + 36.0),
        color: PanelColors::draw2d(colors.divider),
        width: 1.0,
        opacity: 1.0,
    });

    let label_w = 104.0_f32.min((w * 0.35).max(70.0));
    let val_x = x + 16.0 + label_w + 8.0;
    let val_w = (w - label_w - 40.0).max(60.0);

    let bundle_id_text = match vm.last_bundle_id.as_deref() {
        Some(id) => id,
        None => COPY_VALUE_BUNDLE_NONE,
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(x + 16.0, y + 46.0, label_w, 16.0),
        COPY_LABEL_BUNDLE_ID,
        10.5,
        PanelColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(val_x, y + 46.0, val_w, 16.0),
        bundle_id_text,
        10.5,
        PanelColors::draw2d(colors.text_primary),
    ));

    let scrubbed_text = format_scrubbed_count(vm.scrubbed_total_count);
    cmds.push(Draw2dCommand::text(
        Rect::new(x + 16.0, y + 68.0, label_w, 16.0),
        COPY_LABEL_SCRUBBED,
        10.5,
        PanelColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(val_x, y + 68.0, val_w, 16.0),
        &scrubbed_text,
        10.5,
        PanelColors::draw2d(colors.accent_primary),
    ));

    let (integrity_text, integrity_color) = match vm.last_bundle_id {
        None => (COPY_INTEGRITY_PENDING, colors.text_secondary),
        Some(_) if vm.integrity_ok => (COPY_INTEGRITY_OK, colors.status_success),
        Some(_) => (COPY_INTEGRITY_FAILED, colors.status_error),
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(x + 16.0, y + 90.0, label_w, 16.0),
        COPY_LABEL_INTEGRITY,
        10.5,
        PanelColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(val_x, y + 90.0, val_w, 16.0),
        integrity_text,
        10.5,
        PanelColors::draw2d(integrity_color),
    ));

    y += summary_h + 12.0;

    let action_h = 74.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(x, y, w, action_h),
        radii: [8.0; 4],
        fill: PanelColors::draw2d(colors.card_bg),
        stroke: PanelColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(x + 16.0, y + 12.0, (w - 200.0).max(80.0), 16.0),
        COPY_SECTION_REDACTION,
        11.0,
        PanelColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(x + 16.0, y + 34.0, (w - 200.0).max(80.0), 28.0),
        COPY_REDACTION_SUMMARY,
        9.5,
        PanelColors::draw2d(colors.text_secondary),
    ));

    let export_w = 160.0_f32.min((w - 28.0).max(96.0));
    let can_export = vm.can_export_diagnostics();
    push_pill(
        cmds,
        Rect::new(x + w - export_w - 14.0, y + 20.0, export_w, 34.0),
        if can_export {
            COPY_BTN_EXPORT_BUNDLE
        } else {
            COPY_BTN_EXPORT_DISABLED
        },
        if can_export {
            colors.accent_primary
        } else {
            colors.panel_bg
        },
        if can_export {
            colors.accent_primary
        } else {
            colors.control_border
        },
        if can_export {
            colors.text_on_accent
        } else {
            colors.text_disabled
        },
        10.5,
    );
}

fn push_metrics_strip(
    cmds: &mut Vec<Draw2dCommand>,
    vm: &ExtensionSdkPanelViewModel,
    colors: &PanelColors,
    x: f32,
    y: f32,
    w: f32,
) -> f32 {
    let strip_h = 54.0;
    let gap = 8.0;
    let cols = if w >= 560.0 { 4 } else { 2 };
    let cell_w = ((w - gap * (cols as f32 - 1.0)) / cols as f32).max(70.0);

    let total_str = vm.extensions.len().to_string();
    let enabled_str = vm.verified_enabled_count().to_string();
    let alert_count = vm.quarantined_or_invalid_count();
    let alert_str = alert_count.to_string();
    let avg_str = match vm.average_cert_score() {
        Some(s) => format!("{s} 分"),
        None => COPY_METRIC_SCORE_NONE.to_string(),
    };

    let items: [(&str, &str, Rgba8); 4] = [
        (COPY_METRIC_TOTAL, &total_str, colors.text_primary),
        (COPY_METRIC_ENABLED, &enabled_str, colors.status_success),
        (
            COPY_METRIC_QUARANTINED,
            &alert_str,
            if alert_count > 0 {
                colors.status_error
            } else {
                colors.text_secondary
            },
        ),
        (COPY_METRIC_AVG_SCORE, &avg_str, colors.accent_primary),
    ];

    for (idx, (label, value, color)) in items.iter().enumerate() {
        let row = idx / cols;
        let col = idx % cols;
        let cx = x + col as f32 * (cell_w + gap);
        let cy = y + row as f32 * (strip_h + gap);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(cx, cy, cell_w, strip_h),
            radii: [6.0; 4],
            fill: PanelColors::draw2d(colors.panel_bg),
            stroke: PanelColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(cx + 10.0, cy + 8.0, (cell_w - 20.0).max(40.0), 14.0),
            *label,
            9.5,
            PanelColors::draw2d(colors.text_secondary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(cx + 10.0, cy + 26.0, (cell_w - 20.0).max(40.0), 20.0),
            *value,
            13.5,
            PanelColors::draw2d(*color),
        ));
    }

    let rows = 4_usize.div_ceil(cols);
    y + rows as f32 * strip_h + (rows.saturating_sub(1)) as f32 * gap + 12.0
}

fn push_extension_card(
    cmds: &mut Vec<Draw2dCommand>,
    ext: &ExtensionCardView,
    colors: &PanelColors,
    rect: Rect,
) {
    let accent_color = match ext.status {
        ExtensionCardStatus::VerifiedEnabled => colors.status_success,
        ExtensionCardStatus::VerifiedDisabled => colors.border_strong,
        ExtensionCardStatus::Quarantined => colors.status_warning,
        ExtensionCardStatus::SignatureInvalid => colors.status_error,
    };
    let border_color = match ext.status {
        ExtensionCardStatus::SignatureInvalid => colors.status_error,
        ExtensionCardStatus::Quarantined => colors.status_warning,
        ExtensionCardStatus::VerifiedEnabled => colors.border_subtle,
        ExtensionCardStatus::VerifiedDisabled => colors.border_subtle,
    };

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: PanelColors::draw2d(colors.panel_bg),
        stroke: PanelColors::draw2d(border_color),
        stroke_width: if ext.status.is_alert() { 1.5 } else { 1.0 },
        opacity: 1.0,
    });

    let sig_badge_w = 84.0_f32.min((rect.size.x * 0.32).max(58.0));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y + 10.0,
            (rect.size.x - sig_badge_w - 30.0).max(60.0),
            18.0,
        ),
        &ext.display_name,
        12.0,
        PanelColors::draw2d(colors.text_primary),
    ));
    let meta = format_extension_meta(&ext.extension_id, &ext.version);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y + 29.0,
            (rect.size.x - sig_badge_w - 30.0).max(60.0),
            14.0,
        ),
        &meta,
        9.5,
        PanelColors::draw2d(colors.text_secondary),
    ));

    let sig_fill = if ext.status.is_signature_valid() {
        colors.accent_soft
    } else {
        colors.status_error
    };
    let sig_text = if ext.status.is_signature_valid() {
        colors.text_primary
    } else {
        colors.text_on_accent
    };
    push_pill(
        cmds,
        Rect::new(
            rect.origin.x + rect.size.x - sig_badge_w - 10.0,
            rect.origin.y + 10.0,
            sig_badge_w,
            22.0,
        ),
        signature_badge_label(ext.status),
        sig_fill,
        border_color,
        sig_text,
        9.0,
    );

    let bar_x = rect.origin.x + 12.0;
    let bar_y = rect.origin.y + 52.0;
    let bar_w = (rect.size.x - 106.0).max(52.0);
    let score_clamped = ext.cert_score.min(100);
    let fill_w = (bar_w * (score_clamped as f32 / 100.0)).max(2.0);
    let score_text = format_cert_score(score_clamped);
    let param_text = format_param_count(ext.param_count);

    cmds.push(Draw2dCommand::text(
        Rect::new(bar_x, bar_y, bar_w, 14.0),
        format!("{COPY_LABEL_CERT_SCORE}：{score_text}"),
        9.5,
        PanelColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(bar_x + bar_w + 6.0, bar_y, 82.0, 14.0),
        format!("{COPY_LABEL_PARAM_COUNT}：{param_text}"),
        9.5,
        PanelColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(bar_x, bar_y + 17.0, bar_w, 6.0),
        radii: [3.0; 4],
        fill: PanelColors::draw2d(colors.meter_track),
        stroke: PanelColors::draw2d(colors.border_subtle),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(bar_x, bar_y + 17.0, fill_w, 6.0),
        radii: [3.0; 4],
        fill: PanelColors::draw2d(accent_color),
        stroke: PanelColors::draw2d(accent_color),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let footer_y = rect.origin.y + 84.0;
    let status_w = 120.0_f32.min((rect.size.x * 0.44).max(80.0));
    push_pill(
        cmds,
        Rect::new(rect.origin.x + 12.0, footer_y, status_w, 24.0),
        status_label(ext.status),
        colors.card_bg,
        border_color,
        if ext.status.is_alert() {
            accent_color
        } else {
            colors.text_primary
        },
        9.0,
    );

    let (primary_btn, secondary_btn) = match ext.status {
        ExtensionCardStatus::VerifiedEnabled => {
            (COPY_BTN_EXT_DISABLE, Some(COPY_BTN_EXT_QUARANTINE))
        }
        ExtensionCardStatus::VerifiedDisabled => {
            (COPY_BTN_EXT_ENABLE, Some(COPY_BTN_EXT_QUARANTINE))
        }
        ExtensionCardStatus::Quarantined => (COPY_BTN_EXT_REVERIFY, None),
        ExtensionCardStatus::SignatureInvalid => (COPY_BADGE_SIG_INVALID, None),
    };
    let btn_w = 64.0_f32.min((rect.size.x * 0.22).max(48.0));
    let btn_x = rect.origin.x + rect.size.x - btn_w - 10.0;
    let primary_enabled = ext.status != ExtensionCardStatus::SignatureInvalid;
    push_pill(
        cmds,
        Rect::new(btn_x, footer_y, btn_w, 24.0),
        primary_btn,
        if primary_enabled {
            colors.card_bg
        } else {
            colors.panel_bg
        },
        if primary_enabled {
            colors.control_border
        } else {
            colors.status_error
        },
        if primary_enabled {
            colors.text_primary
        } else {
            colors.status_error
        },
        9.0,
    );
    if let Some(sec_label) = secondary_btn
        && btn_x - btn_w - 6.0 > rect.origin.x + 12.0 + status_w + 4.0
    {
        push_pill(
            cmds,
            Rect::new(btn_x - btn_w - 6.0, footer_y, btn_w, 24.0),
            sec_label,
            colors.card_bg,
            colors.control_border,
            colors.text_secondary,
            9.0,
        );
    }
}

fn push_extensions_tab(
    cmds: &mut Vec<Draw2dCommand>,
    vm: &ExtensionSdkPanelViewModel,
    colors: &PanelColors,
    x: f32,
    y: f32,
    w: f32,
) -> (usize, bool) {
    let list_y = push_metrics_strip(cmds, vm, colors, x, y, w);

    if vm.extensions.is_empty() {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x, list_y, w, 92.0),
            radii: [8.0; 4],
            fill: PanelColors::draw2d(colors.panel_bg),
            stroke: PanelColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(x + 18.0, list_y + 24.0, (w - 36.0).max(80.0), 20.0),
            COPY_EMPTY_EXTENSIONS_TITLE,
            12.5,
            PanelColors::draw2d(colors.text_primary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(x + 18.0, list_y + 50.0, (w - 36.0).max(80.0), 24.0),
            COPY_EMPTY_EXTENSIONS_DESC,
            10.0,
            PanelColors::draw2d(colors.text_secondary),
        ));
        return (0, false);
    }

    let gap = 10.0;
    let cols = if w >= 680.0 { 2 } else { 1 };
    let card_w = ((w - gap * (cols as f32 - 1.0)) / cols as f32).max(180.0);
    let card_h = 118.0;

    let mut rendered = 0_usize;
    let mut truncated = false;

    for (idx, ext) in vm.extensions.iter().enumerate() {
        if cmds.len().saturating_add(CARD_PRIMITIVE_RESERVE + 2) > EXTENSION_SDK_UI_MAX_PRIMITIVES {
            truncated = true;
            break;
        }
        let row = idx / cols;
        let col = idx % cols;
        let cx = x + col as f32 * (card_w + gap);
        let cy = list_y + row as f32 * (card_h + gap);
        push_extension_card(cmds, ext, colors, Rect::new(cx, cy, card_w, card_h));
        rendered += 1;
    }

    if truncated && cmds.len() < EXTENSION_SDK_UI_MAX_PRIMITIVES {
        let rows = rendered.div_ceil(cols);
        let notice_y = list_y + rows as f32 * (card_h + gap);
        cmds.push(Draw2dCommand::text(
            Rect::new(x + 8.0, notice_y + 2.0, (w - 16.0).max(80.0), 16.0),
            COPY_TRUNCATED_NOTICE,
            9.5,
            PanelColors::draw2d(colors.status_warning),
        ));
    }

    (rendered, truncated)
}

#[must_use]
pub fn render_extension_sdk_panel_with_stats(
    vm: &ExtensionSdkPanelViewModel,
    theme_id: DawThemeId,
    viewport_w: f32,
    viewport_h: f32,
) -> (Vec<Draw2dCommand>, RenderStats) {
    let safe_w = if viewport_w.is_finite() {
        viewport_w.max(240.0)
    } else {
        960.0
    };
    let safe_h = if viewport_h.is_finite() {
        viewport_h.max(240.0)
    } else {
        640.0
    };

    let colors = PanelColors::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(96);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, safe_w, safe_h),
        radii: [0.0; 4],
        fill: PanelColors::draw2d(colors.canvas_bg),
        stroke: PanelColors::draw2d(colors.canvas_bg),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let pad = if safe_w < 480.0 { 10.0 } else { 16.0 };
    let content_w = (safe_w - pad * 2.0).max(200.0);
    let mut y = push_header(&mut cmds, vm, &colors, pad, pad, content_w);
    y = push_tabs(&mut cmds, vm, &colors, pad, y, content_w);

    let tab_rendered = vm.active_tab();
    let (extensions_rendered, extensions_truncated) = match tab_rendered {
        ExtensionPanelTab::Diagnostics => {
            push_diagnostics_tab(&mut cmds, vm, &colors, pad, y, content_w);
            (0, false)
        }
        ExtensionPanelTab::Extensions => {
            push_extensions_tab(&mut cmds, vm, &colors, pad, y, content_w)
        }
    };

    if cmds.len() > EXTENSION_SDK_UI_MAX_PRIMITIVES {
        cmds.truncate(EXTENSION_SDK_UI_MAX_PRIMITIVES);
    }

    let stats = RenderStats {
        primitive_count: cmds.len(),
        within_budget: cmds.len() <= EXTENSION_SDK_UI_MAX_PRIMITIVES,
        tab_rendered,
        extensions_rendered,
        extensions_truncated,
    };

    (cmds, stats)
}

#[must_use]
pub fn render_extension_sdk_panel(
    vm: &ExtensionSdkPanelViewModel,
    theme_id: DawThemeId,
    viewport_w: f32,
    viewport_h: f32,
) -> Vec<Draw2dCommand> {
    let (cmds, _stats) =
        render_extension_sdk_panel_with_stats(vm, theme_id, viewport_w, viewport_h);
    cmds
}
