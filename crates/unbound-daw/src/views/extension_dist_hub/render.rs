use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_ACC_TAB_BAR, COPY_BTN_INSPECT_SIG, COPY_BTN_OPEN_ARCHIVE,
    COPY_BTN_RECOVER_SANDBOX, COPY_BTN_REFRESH_TRUST, COPY_BTN_RESTORE_KEY, COPY_BTN_REVOKE_KEY,
    COPY_BTN_SEAL_ARCHIVE, COPY_BTN_TOGGLE_BYPASS, COPY_EMPTY_ARCHIVES, COPY_EMPTY_EXTENSIONS,
    COPY_EMPTY_KEYS, COPY_LABEL_ARCHIVE_LIST, COPY_LABEL_CRL_SEQ, COPY_LABEL_DEP_BYPASS_PREVIEW,
    COPY_LABEL_DEP_CHECKLIST, COPY_LABEL_DEP_READY, COPY_LABEL_KEY_ACTIVE, COPY_LABEL_KEY_REVOKED,
    COPY_LABEL_MISSING_HINT, COPY_LABEL_PASSPHRASE_STRENGTH, COPY_LABEL_PUBLISHER,
    COPY_LABEL_SANDBOX_STATE, COPY_LABEL_SIGNATURE_STATE, COPY_LABEL_VERSION, COPY_PANEL_SUBTITLE,
    COPY_PANEL_TITLE, COPY_SECTION_ARCHIVE_WIZARD, COPY_SECTION_EXT_DETAIL, COPY_SECTION_EXT_LIST,
    COPY_SECTION_TRUST_KEYS, passphrase_strength_label, sandbox_status_label, tab_label,
    trust_status_label,
};
use super::state::{
    Draw2dContext, Draw2dRect, EXTENSION_HUB_MAX_PRIMITIVES, ExtensionDistHubState,
    ExtensionDistHubTab, ExtensionHubLayoutMetrics, ExtensionHubRenderStats, ExtensionTrustStatus,
    MAX_VISIBLE_ARCHIVE_ROWS, MAX_VISIBLE_EXTENSION_ROWS, MAX_VISIBLE_TRUST_KEY_ROWS,
    PassphraseStrength, SandboxHealthStatus,
};
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExtensionHubColors {
    pub theme_id: DawThemeId,
    pub root_fill_rgba: Rgba8,
    pub canvas_bg: Draw2dColor,
    pub panel_bg: Draw2dColor,
    pub card_bg: Draw2dColor,
    pub header_bg: Draw2dColor,
    pub border_subtle: Draw2dColor,
    pub border_strong: Draw2dColor,
    pub divider: Draw2dColor,
    pub none: Draw2dColor,
    pub text_primary: Draw2dColor,
    pub text_secondary: Draw2dColor,
    pub text_on_accent: Draw2dColor,
    pub accent: Draw2dColor,
    pub accent_soft: Draw2dColor,
    pub status_success: Draw2dColor,
    pub status_success_soft: Draw2dColor,
    pub status_warning: Draw2dColor,
    pub status_warning_soft: Draw2dColor,
    pub status_error: Draw2dColor,
    pub status_error_soft: Draw2dColor,
    pub meter_track: Draw2dColor,
}

impl ExtensionHubColors {
    #[must_use]
    pub const fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        Self {
            theme_id: tokens.id,
            root_fill_rgba: tokens.surface.canvas,
            canvas_bg: Draw2dColor::Token(Token::SURFACE_SUNKEN),
            panel_bg: Draw2dColor::Token(Token::SURFACE),
            card_bg: Draw2dColor::Token(Token::SURFACE_RAISED),
            header_bg: Draw2dColor::Token(Token::HEADER_BG),
            border_subtle: Draw2dColor::Token(Token::CARD_BORDER),
            border_strong: Draw2dColor::Token(Token::OUTLINE_STRONG),
            divider: Draw2dColor::Token(Token::DIVIDER),
            none: Draw2dColor::Token(Token::NONE),
            text_primary: Draw2dColor::Token(Token::TEXT_PRIMARY),
            text_secondary: Draw2dColor::Token(Token::TEXT_SECONDARY),
            text_on_accent: Draw2dColor::Token(Token::ON_PRIMARY),
            accent: Draw2dColor::Token(Token::ACCENT),
            accent_soft: Draw2dColor::Token(Token::ACCENT_SOFT),
            status_success: Draw2dColor::Token(Token::SUCCESS),
            status_success_soft: Draw2dColor::Token(Token::SUCCESS_SOFT),
            status_warning: Draw2dColor::Token(Token::WARNING),
            status_warning_soft: Draw2dColor::Token(Token::WARNING_SOFT),
            status_error: Draw2dColor::Token(Token::ERROR),
            status_error_soft: Draw2dColor::Token(Token::ERROR_SOFT),
            meter_track: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        }
    }

    #[must_use]
    pub const fn for_theme(theme_id: DawThemeId) -> Self {
        Self::from_tokens(StudioThemeTokens::for_theme(theme_id))
    }
}

fn trust_colors(
    status: ExtensionTrustStatus,
    colors: &ExtensionHubColors,
) -> (Draw2dColor, Draw2dColor) {
    match status {
        ExtensionTrustStatus::Verified => (colors.status_success, colors.status_success_soft),
        ExtensionTrustStatus::Unsigned | ExtensionTrustStatus::Incompatible => {
            (colors.status_warning, colors.status_warning_soft)
        }
        ExtensionTrustStatus::Revoked => (colors.status_error, colors.status_error_soft),
    }
}

fn sandbox_colors(
    status: SandboxHealthStatus,
    colors: &ExtensionHubColors,
) -> (Draw2dColor, Draw2dColor) {
    match status {
        SandboxHealthStatus::Healthy => (colors.status_success, colors.status_success_soft),
        SandboxHealthStatus::SafeBypass => (colors.status_warning, colors.status_warning_soft),
        SandboxHealthStatus::FaultIsolated => (colors.status_error, colors.status_error_soft),
    }
}

fn strength_color(strength: PassphraseStrength, colors: &ExtensionHubColors) -> Draw2dColor {
    match strength {
        PassphraseStrength::Empty => colors.divider,
        PassphraseStrength::Weak => colors.status_error,
        PassphraseStrength::Medium => colors.status_warning,
        PassphraseStrength::Strong => colors.status_success,
    }
}

fn push_header(
    state: &ExtensionDistHubState,
    rect: Rect,
    colors: &ExtensionHubColors,
    cmds: &mut Draw2dContext,
) -> usize {
    let start = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: colors.header_bg,
        stroke: colors.border_subtle,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 8.0, 280.0, 22.0),
        COPY_PANEL_TITLE,
        15.0,
        colors.text_primary,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 14.0,
            rect.origin.y + 32.0,
            (rect.size.x - 280.0).max(160.0),
            16.0,
        ),
        COPY_PANEL_SUBTITLE,
        10.0,
        colors.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x - 260.0,
            rect.origin.y + 20.0,
            246.0,
            18.0,
        ),
        state.status_message,
        10.0,
        colors.accent,
    ));
    cmds.len() - start
}

fn push_tabs(
    state: &ExtensionDistHubState,
    rect: Rect,
    colors: &ExtensionHubColors,
    cmds: &mut Draw2dContext,
) -> usize {
    let start = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: colors.panel_bg,
        stroke: colors.border_subtle,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let pill_w = 112.0;
    let pill_h = 26.0;
    let gap = 8.0;
    let mut x = rect.origin.x + 10.0;
    let y = rect.origin.y + 7.0;

    for tab in ExtensionDistHubTab::ALL {
        let active = state.active_tab == tab;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x, y, pill_w, pill_h),
            radii: [6.0; 4],
            fill: if active {
                colors.accent_soft
            } else {
                colors.card_bg
            },
            stroke: if active {
                colors.accent
            } else {
                colors.border_subtle
            },
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(x + 12.0, y + 5.0, pill_w - 24.0, 16.0),
            tab_label(tab),
            11.0,
            if active {
                colors.accent
            } else {
                colors.text_primary
            },
        ));
        x += pill_w + gap;
    }

    cmds.len() - start
}

fn push_extensions_body(
    state: &ExtensionDistHubState,
    primary_rect: Rect,
    side_rect: Rect,
    colors: &ExtensionHubColors,
    cmds: &mut Draw2dContext,
) -> (usize, usize) {
    let primary_start = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect: primary_rect,
        radii: [8.0; 4],
        fill: colors.panel_bg,
        stroke: colors.border_subtle,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            primary_rect.origin.x + 12.0,
            primary_rect.origin.y + 10.0,
            primary_rect.size.x - 24.0,
            18.0,
        ),
        COPY_SECTION_EXT_LIST,
        12.0,
        colors.text_primary,
    ));

    if state.extensions.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                primary_rect.origin.x + 14.0,
                primary_rect.origin.y + 42.0,
                primary_rect.size.x - 28.0,
                18.0,
            ),
            COPY_EMPTY_EXTENSIONS,
            11.0,
            colors.text_secondary,
        ));
    } else {
        let start_row = state
            .ext_scroll_offset
            .min(state.extensions.len().saturating_sub(1));
        let end_row = (start_row + MAX_VISIBLE_EXTENSION_ROWS).min(state.extensions.len());
        let row_h = 54.0;
        for (vis_idx, ext) in state.extensions[start_row..end_row].iter().enumerate() {
            let row_y = primary_rect.origin.y + 34.0 + (vis_idx as f32) * row_h;
            let selected = start_row + vis_idx == state.selected_ext_index;
            let row_rect = Rect::new(
                primary_rect.origin.x + 10.0,
                row_y,
                primary_rect.size.x - 20.0,
                row_h - 6.0,
            );
            cmds.push(Draw2dCommand::RoundedRect {
                rect: row_rect,
                radii: [6.0; 4],
                fill: if selected {
                    colors.accent_soft
                } else {
                    colors.card_bg
                },
                stroke: if selected {
                    colors.accent
                } else {
                    colors.border_subtle
                },
                stroke_width: 1.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    row_rect.origin.x + 10.0,
                    row_rect.origin.y + 6.0,
                    row_rect.size.x * 0.50,
                    18.0,
                ),
                ext.display_name_zh.clone(),
                12.0,
                colors.text_primary,
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    row_rect.origin.x + 10.0,
                    row_rect.origin.y + 26.0,
                    row_rect.size.x * 0.50,
                    14.0,
                ),
                format!("{} · {}", ext.publisher_zh, ext.version_label),
                10.0,
                colors.text_secondary,
            ));

            let (t_fg, t_bg) = trust_colors(ext.trust_status, colors);
            let badge_w = 78.0;
            let trust_rect = Rect::new(
                row_rect.origin.x + row_rect.size.x - badge_w * 2.0 - 16.0,
                row_rect.origin.y + 12.0,
                badge_w,
                22.0,
            );
            cmds.push(Draw2dCommand::RoundedRect {
                rect: trust_rect,
                radii: [5.0; 4],
                fill: t_bg,
                stroke: t_fg,
                stroke_width: 1.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    trust_rect.origin.x + 8.0,
                    trust_rect.origin.y + 4.0,
                    badge_w - 16.0,
                    14.0,
                ),
                trust_status_label(ext.trust_status),
                10.0,
                t_fg,
            ));

            let (s_fg, s_bg) = sandbox_colors(ext.sandbox_status, colors);
            let sandbox_rect = Rect::new(
                row_rect.origin.x + row_rect.size.x - badge_w - 8.0,
                row_rect.origin.y + 12.0,
                badge_w,
                22.0,
            );
            cmds.push(Draw2dCommand::RoundedRect {
                rect: sandbox_rect,
                radii: [5.0; 4],
                fill: s_bg,
                stroke: s_fg,
                stroke_width: 1.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    sandbox_rect.origin.x + 8.0,
                    sandbox_rect.origin.y + 4.0,
                    badge_w - 16.0,
                    14.0,
                ),
                sandbox_status_label(ext.sandbox_status),
                10.0,
                s_fg,
            ));
        }
    }
    let primary_count = cmds.len() - primary_start;

    let side_start = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect: side_rect,
        radii: [8.0; 4],
        fill: colors.panel_bg,
        stroke: colors.border_subtle,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            side_rect.origin.x + 12.0,
            side_rect.origin.y + 10.0,
            side_rect.size.x - 24.0,
            18.0,
        ),
        COPY_SECTION_EXT_DETAIL,
        12.0,
        colors.text_primary,
    ));

    if let Some(ext) = state.selected_extension() {
        let x = side_rect.origin.x + 14.0;
        let w = (side_rect.size.x - 28.0).max(120.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(x, side_rect.origin.y + 38.0, w, 20.0),
            ext.display_name_zh.clone(),
            13.0,
            colors.text_primary,
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(x, side_rect.origin.y + 62.0, w, 16.0),
            format!("{COPY_LABEL_PUBLISHER}：{}", ext.publisher_zh),
            11.0,
            colors.text_secondary,
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(x, side_rect.origin.y + 82.0, w, 16.0),
            format!("{COPY_LABEL_VERSION}：{}", ext.version_label),
            11.0,
            colors.text_secondary,
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(x, side_rect.origin.y + 102.0, w, 16.0),
            format!(
                "{COPY_LABEL_SIGNATURE_STATE}：{}",
                trust_status_label(ext.trust_status)
            ),
            11.0,
            trust_colors(ext.trust_status, colors).0,
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(x, side_rect.origin.y + 122.0, w, 16.0),
            format!(
                "{COPY_LABEL_SANDBOX_STATE}：{}",
                sandbox_status_label(ext.sandbox_status)
            ),
            11.0,
            sandbox_colors(ext.sandbox_status, colors).0,
        ));

        let mut next_y = side_rect.origin.y + 148.0;
        if ext.missing_for_project {
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(x, next_y, w, 30.0),
                radii: [6.0; 4],
                fill: colors.status_warning_soft,
                stroke: colors.status_warning,
                stroke_width: 1.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(x + 8.0, next_y + 7.0, w - 16.0, 16.0),
                COPY_LABEL_MISSING_HINT,
                10.0,
                colors.status_warning,
            ));
            next_y += 38.0;
        }

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x, next_y, w, 30.0),
            radii: [6.0; 4],
            fill: colors.accent,
            stroke: colors.none,
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(x + 12.0, next_y + 7.0, w - 24.0, 16.0),
            COPY_BTN_RECOVER_SANDBOX,
            11.0,
            colors.text_on_accent,
        ));

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x, next_y + 38.0, w, 28.0),
            radii: [6.0; 4],
            fill: colors.card_bg,
            stroke: colors.border_strong,
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(x + 12.0, next_y + 44.0, w - 24.0, 16.0),
            COPY_BTN_INSPECT_SIG,
            11.0,
            colors.text_primary,
        ));

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x, next_y + 74.0, w, 28.0),
            radii: [6.0; 4],
            fill: colors.card_bg,
            stroke: colors.border_subtle,
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(x + 12.0, next_y + 80.0, w - 24.0, 16.0),
            COPY_BTN_TOGGLE_BYPASS,
            11.0,
            colors.text_primary,
        ));
    }

    let side_count = cmds.len() - side_start;
    (primary_count, side_count)
}

fn push_trust_body(
    state: &ExtensionDistHubState,
    primary_rect: Rect,
    side_rect: Rect,
    colors: &ExtensionHubColors,
    cmds: &mut Draw2dContext,
) -> (usize, usize) {
    let primary_start = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect: primary_rect,
        radii: [8.0; 4],
        fill: colors.panel_bg,
        stroke: colors.border_subtle,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            primary_rect.origin.x + 12.0,
            primary_rect.origin.y + 10.0,
            primary_rect.size.x - 24.0,
            18.0,
        ),
        COPY_SECTION_TRUST_KEYS,
        12.0,
        colors.text_primary,
    ));

    if state.trust_keys.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                primary_rect.origin.x + 14.0,
                primary_rect.origin.y + 42.0,
                primary_rect.size.x - 28.0,
                18.0,
            ),
            COPY_EMPTY_KEYS,
            11.0,
            colors.text_secondary,
        ));
    } else {
        let count = state.trust_keys.len().min(MAX_VISIBLE_TRUST_KEY_ROWS);
        for (idx, key) in state.trust_keys[..count].iter().enumerate() {
            let row_y = primary_rect.origin.y + 34.0 + (idx as f32) * 52.0;
            let selected = idx == state.selected_key_index;
            let row_rect = Rect::new(
                primary_rect.origin.x + 10.0,
                row_y,
                primary_rect.size.x - 20.0,
                46.0,
            );
            cmds.push(Draw2dCommand::RoundedRect {
                rect: row_rect,
                radii: [6.0; 4],
                fill: if selected {
                    colors.accent_soft
                } else {
                    colors.card_bg
                },
                stroke: if selected {
                    colors.accent
                } else {
                    colors.border_subtle
                },
                stroke_width: 1.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    row_rect.origin.x + 10.0,
                    row_rect.origin.y + 6.0,
                    row_rect.size.x * 0.60,
                    16.0,
                ),
                key.publisher_zh.clone(),
                12.0,
                colors.text_primary,
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    row_rect.origin.x + 10.0,
                    row_rect.origin.y + 24.0,
                    row_rect.size.x * 0.60,
                    14.0,
                ),
                key.valid_range_zh.clone(),
                10.0,
                colors.text_secondary,
            ));
            let (fg, bg, label) = if key.revoked {
                (
                    colors.status_error,
                    colors.status_error_soft,
                    COPY_LABEL_KEY_REVOKED,
                )
            } else {
                (
                    colors.status_success,
                    colors.status_success_soft,
                    COPY_LABEL_KEY_ACTIVE,
                )
            };
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(
                    row_rect.origin.x + row_rect.size.x - 86.0,
                    row_rect.origin.y + 12.0,
                    76.0,
                    22.0,
                ),
                radii: [5.0; 4],
                fill: bg,
                stroke: fg,
                stroke_width: 1.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    row_rect.origin.x + row_rect.size.x - 78.0,
                    row_rect.origin.y + 16.0,
                    60.0,
                    14.0,
                ),
                label,
                10.0,
                fg,
            ));
        }
    }
    let primary_count = cmds.len() - primary_start;

    let side_start = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect: side_rect,
        radii: [8.0; 4],
        fill: colors.panel_bg,
        stroke: colors.border_subtle,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let x = side_rect.origin.x + 14.0;
    let w = (side_rect.size.x - 28.0).max(120.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(x, side_rect.origin.y + 14.0, w, 18.0),
        format!("{COPY_LABEL_CRL_SEQ}：{}", state.crl_sequence),
        12.0,
        colors.text_primary,
    ));

    let toggle_label = if state.selected_key().is_some_and(|k| k.revoked) {
        COPY_BTN_RESTORE_KEY
    } else {
        COPY_BTN_REVOKE_KEY
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(x, side_rect.origin.y + 52.0, w, 30.0),
        radii: [6.0; 4],
        fill: colors.card_bg,
        stroke: colors.status_error,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(x + 12.0, side_rect.origin.y + 59.0, w - 24.0, 16.0),
        toggle_label,
        11.0,
        colors.status_error,
    ));
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(x, side_rect.origin.y + 92.0, w, 30.0),
        radii: [6.0; 4],
        fill: colors.accent,
        stroke: colors.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(x + 12.0, side_rect.origin.y + 99.0, w - 24.0, 16.0),
        COPY_BTN_REFRESH_TRUST,
        11.0,
        colors.text_on_accent,
    ));
    let side_count = cmds.len() - side_start;
    (primary_count, side_count)
}

fn push_archive_body(
    state: &ExtensionDistHubState,
    primary_rect: Rect,
    side_rect: Rect,
    colors: &ExtensionHubColors,
    cmds: &mut Draw2dContext,
) -> (usize, usize) {
    let primary_start = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect: primary_rect,
        radii: [8.0; 4],
        fill: colors.panel_bg,
        stroke: colors.border_subtle,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            primary_rect.origin.x + 12.0,
            primary_rect.origin.y + 10.0,
            primary_rect.size.x - 24.0,
            18.0,
        ),
        COPY_LABEL_ARCHIVE_LIST,
        12.0,
        colors.text_primary,
    ));

    if state.archives.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                primary_rect.origin.x + 14.0,
                primary_rect.origin.y + 42.0,
                primary_rect.size.x - 28.0,
                18.0,
            ),
            COPY_EMPTY_ARCHIVES,
            11.0,
            colors.text_secondary,
        ));
    } else {
        let count = state.archives.len().min(MAX_VISIBLE_ARCHIVE_ROWS);
        for (idx, arc) in state.archives[..count].iter().enumerate() {
            let row_y = primary_rect.origin.y + 34.0 + (idx as f32) * 56.0;
            let selected = idx == state.selected_archive_index;
            let row_rect = Rect::new(
                primary_rect.origin.x + 10.0,
                row_y,
                primary_rect.size.x - 20.0,
                50.0,
            );
            cmds.push(Draw2dCommand::RoundedRect {
                rect: row_rect,
                radii: [6.0; 4],
                fill: if selected {
                    colors.accent_soft
                } else {
                    colors.card_bg
                },
                stroke: if selected {
                    colors.accent
                } else {
                    colors.border_subtle
                },
                stroke_width: 1.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    row_rect.origin.x + 10.0,
                    row_rect.origin.y + 6.0,
                    row_rect.size.x - 20.0,
                    18.0,
                ),
                arc.display_name_zh.clone(),
                12.0,
                colors.text_primary,
            ));
            let dep_note = if arc.missing_count > 0 {
                format!(
                    "{COPY_LABEL_DEP_CHECKLIST}：{} 项，{COPY_LABEL_DEP_BYPASS_PREVIEW}",
                    arc.dependency_count
                )
            } else {
                format!(
                    "{COPY_LABEL_DEP_CHECKLIST}：{} 项，{COPY_LABEL_DEP_READY}",
                    arc.dependency_count
                )
            };
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    row_rect.origin.x + 10.0,
                    row_rect.origin.y + 26.0,
                    row_rect.size.x - 20.0,
                    14.0,
                ),
                dep_note,
                10.0,
                if arc.missing_count > 0 {
                    colors.status_warning
                } else {
                    colors.status_success
                },
            ));
        }
    }
    let primary_count = cmds.len() - primary_start;

    let side_start = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect: side_rect,
        radii: [8.0; 4],
        fill: colors.panel_bg,
        stroke: colors.border_subtle,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let x = side_rect.origin.x + 14.0;
    let w = (side_rect.size.x - 28.0).max(120.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(x, side_rect.origin.y + 12.0, w, 18.0),
        COPY_SECTION_ARCHIVE_WIZARD,
        12.0,
        colors.text_primary,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(x, side_rect.origin.y + 40.0, w, 16.0),
        format!(
            "{COPY_LABEL_PASSPHRASE_STRENGTH}：{}",
            passphrase_strength_label(state.passphrase_strength)
        ),
        11.0,
        colors.text_secondary,
    ));
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(x, side_rect.origin.y + 62.0, w, 10.0),
        radii: [5.0; 4],
        fill: colors.meter_track,
        stroke: colors.border_subtle,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let fill_w = (w * state.passphrase_strength.ratio()).clamp(0.0, w);
    if fill_w > 0.0 {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x, side_rect.origin.y + 62.0, fill_w, 10.0),
            radii: [5.0; 4],
            fill: strength_color(state.passphrase_strength, colors),
            stroke: colors.none,
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(x, side_rect.origin.y + 92.0, w, 30.0),
        radii: [6.0; 4],
        fill: colors.accent,
        stroke: colors.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(x + 12.0, side_rect.origin.y + 99.0, w - 24.0, 16.0),
        COPY_BTN_SEAL_ARCHIVE,
        11.0,
        colors.text_on_accent,
    ));
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(x, side_rect.origin.y + 132.0, w, 28.0),
        radii: [6.0; 4],
        fill: colors.card_bg,
        stroke: colors.border_strong,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(x + 12.0, side_rect.origin.y + 138.0, w - 24.0, 16.0),
        COPY_BTN_OPEN_ARCHIVE,
        11.0,
        colors.text_primary,
    ));
    let side_count = cmds.len() - side_start;
    (primary_count, side_count)
}

fn push_footer(
    state: &ExtensionDistHubState,
    rect: Rect,
    colors: &ExtensionHubColors,
    cmds: &mut Draw2dContext,
) -> usize {
    let start = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: colors.header_bg,
        stroke: colors.border_subtle,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let summary = format!(
        "{COPY_TAB_SUMMARY_PREFIX}：{} · {COPY_LABEL_CRL_SEQ}：{}",
        tab_label(state.active_tab),
        state.crl_sequence
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 14.0,
            rect.origin.y + 11.0,
            rect.size.x - 28.0,
            16.0,
        ),
        summary,
        10.0,
        colors.text_secondary,
    ));
    cmds.len() - start
}

const COPY_TAB_SUMMARY_PREFIX: &str = "当前页签";

fn canvas_key(name: &str) -> u64 {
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

pub struct ExtensionDistHubView;

impl ExtensionDistHubView {
    pub fn render_with_stats(
        ctx: &mut Draw2dContext,
        rect: Draw2dRect,
        theme: &StudioThemeTokens,
        state: &ExtensionDistHubState,
    ) -> ExtensionHubRenderStats {
        let start_len = ctx.len();
        let layout = ExtensionHubLayoutMetrics::compute(rect);
        let colors = ExtensionHubColors::from_tokens(theme);

        ctx.push(Draw2dCommand::RoundedRect {
            rect: layout.root_rect,
            radii: [10.0; 4],
            fill: colors.canvas_bg,
            stroke: colors.border_subtle,
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let header_primitives = push_header(state, layout.header_rect, &colors, ctx);
        let tab_primitives = push_tabs(state, layout.tab_bar_rect, &colors, ctx);
        let (primary_primitives, side_primitives) = match state.active_tab {
            ExtensionDistHubTab::InstalledExtensions => {
                push_extensions_body(state, layout.primary_rect, layout.side_rect, &colors, ctx)
            }
            ExtensionDistHubTab::SecurityTrust => {
                push_trust_body(state, layout.primary_rect, layout.side_rect, &colors, ctx)
            }
            ExtensionDistHubTab::ProjectArchive => {
                push_archive_body(state, layout.primary_rect, layout.side_rect, &colors, ctx)
            }
        };
        let footer_primitives = push_footer(state, layout.footer_rect, &colors, ctx);

        let total_primitives = ctx.len() - start_len;
        debug_assert!(total_primitives <= EXTENSION_HUB_MAX_PRIMITIVES);

        ExtensionHubRenderStats {
            header_primitives,
            tab_primitives,
            primary_primitives,
            side_primitives,
            footer_primitives,
            total_primitives,
        }
    }
}

#[must_use]
pub fn build_extension_dist_hub_commands(
    state: &ExtensionDistHubState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    let rect = Rect::new(
        0.0,
        0.0,
        viewport_size.x.max(640.0),
        viewport_size.y.max(480.0),
    );
    let theme = StudioThemeTokens::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(192);
    let _ = ExtensionDistHubView::render_with_stats(&mut cmds, rect, theme, state);
    cmds
}

pub fn build_extension_dist_hub_view(
    state: &ExtensionDistHubState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let rect = Rect::new(
        0.0,
        0.0,
        viewport_size.x.max(640.0),
        viewport_size.y.max(480.0),
    );
    let theme = StudioThemeTokens::for_theme(state.theme_id);
    let colors = ExtensionHubColors::from_tokens(theme);
    let mut cmds = Vec::with_capacity(192);
    let stats = ExtensionDistHubView::render_with_stats(&mut cmds, rect, theme, state);

    let key_root = canvas_key("daw_extension_dist_hub_root");
    let key_canvas = canvas_key("daw_extension_dist_hub_canvas");
    let key_tabs = canvas_key("daw_extension_dist_hub_tabs");

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(rect.size.x))
        .height(Dim::px(rect.size.y))
        .fill_rgba(colors.root_fill_rgba.to_rgba_array());

    view.container(key_root, root_desc, |root| {
        root.canvas_draw_list(key_canvas, Some(Vec2::new(rect.size.x, rect.size.y)), cmds);
        root.declare_semantic(key_root, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(key_canvas, Role::Group, COPY_ACC_CANVAS);
        root.declare_semantic(key_tabs, Role::Group, COPY_ACC_TAB_BAR);
    });

    stats.total_primitives
}
