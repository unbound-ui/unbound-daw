use unbound_app::prelude::{BadgeDesc, Dim, RawNodeDesc, Role, TextStyle};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::edl_foley_marker_ui::copy::{
    COPY_ACC_CONFORM_TABLE, COPY_ACC_MARKER_PANEL, COPY_ACC_PANEL_ROOT, COPY_ALIGNED_BADGE,
    COPY_BTN_CONFIRM, COPY_BTN_CONFIRMED, COPY_BTN_DRY_RUN_EXPORT, COPY_COL_CHANGE, COPY_COL_CLIP,
    COPY_COL_CONFIRM, COPY_COL_EVENT_NO, COPY_COL_LAYER, COPY_COL_REC_TC, COPY_COL_SRC_TC,
    COPY_COL_TC, COPY_COL_UCS, COPY_DRY_RUN_BLOCKED, COPY_DRY_RUN_READY, COPY_EMPTY_CONFORM,
    COPY_EMPTY_MARKERS, COPY_FOOTER_HINT, COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE,
    COPY_SECTION_CONFORM, COPY_SECTION_MARKERS, COPY_SECTION_STRIP, COPY_UNALIGNED_BADGE,
    format_alignment_summary_zh, format_marker_count_zh, format_overflow_zh,
    marker_filter_label_zh,
};
use crate::views::edl_foley_marker_ui::state::{
    EDL_FOLEY_MARKER_PRIMITIVE_BUDGET, EdlFoleyBudgetReport, EdlFoleyPanelAction,
    EdlFoleyPanelSnapshot, MarkerFilterKind, aligned_conform_count, filtered_markers,
    unaligned_conform_count,
};
use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

pub const MAX_VISIBLE_CONFORM_ROWS: usize = 16;
pub const MAX_VISIBLE_MARKER_ROWS: usize = 16;
pub const MAX_STRIP_MARKERS: usize = 36;

const fn panel_key(name: &str) -> u64 {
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

const KEY_PANEL_ROOT: u64 = panel_key("daw_edl_foley_marker_root");
const KEY_PANEL_HEADER: u64 = panel_key("daw_edl_foley_marker_header");
const KEY_PANEL_TITLE: u64 = panel_key("daw_edl_foley_marker_title");
const KEY_PANEL_SUBTITLE: u64 = panel_key("daw_edl_foley_marker_subtitle");
const KEY_PANEL_STATUS_BADGE: u64 = panel_key("daw_edl_foley_marker_status_badge");
const KEY_PANEL_CANVAS: u64 = panel_key("daw_edl_foley_marker_canvas");
const KEY_PANEL_FOOTER: u64 = panel_key("daw_edl_foley_marker_footer");
const KEY_PANEL_FOOTER_HINT: u64 = panel_key("daw_edl_foley_marker_footer_hint");
const KEY_PANEL_THEME_BADGE: u64 = panel_key("daw_edl_foley_marker_theme_badge");

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EdlFoleyColors {
    pub theme_id: DawThemeId,
    pub transparent: Draw2dColor,
    pub canvas_bg: Draw2dColor,
    pub panel_bg: Draw2dColor,
    pub card_bg: Draw2dColor,
    pub row_alt_bg: Draw2dColor,
    pub border_subtle: Draw2dColor,
    pub border_strong: Draw2dColor,
    pub text_primary: Draw2dColor,
    pub text_secondary: Draw2dColor,
    pub text_on_accent: Draw2dColor,
    pub accent_primary: Draw2dColor,
    pub accent_soft: Draw2dColor,
    pub status_ok: Draw2dColor,
    pub status_ok_soft: Draw2dColor,
    pub status_warn: Draw2dColor,
    pub status_warn_soft: Draw2dColor,
    pub lcd_bg: Draw2dColor,
    pub lcd_border: Draw2dColor,
    pub lcd_digits: Draw2dColor,
    pub track_bar_bg: Draw2dColor,
    pub layer_footsteps: Draw2dColor,
    pub layer_cloth: Draw2dColor,
    pub layer_props: Draw2dColor,
    pub layer_impacts: Draw2dColor,
    pub layer_custom: Draw2dColor,
}

impl EdlFoleyColors {
    #[must_use]
    pub const fn for_theme(theme_id: DawThemeId) -> Self {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        Self {
            theme_id,
            transparent: Draw2dColor::Token(Token::NONE),
            canvas_bg: tokens.surface.canvas.to_draw2d(),
            panel_bg: tokens.surface.panel.to_draw2d(),
            card_bg: tokens.surface.card.to_draw2d(),
            row_alt_bg: tokens.surface.overlay.to_draw2d(),
            border_subtle: tokens.border.subtle.to_draw2d(),
            border_strong: tokens.border.strong.to_draw2d(),
            text_primary: tokens.text.primary.to_draw2d(),
            text_secondary: tokens.text.secondary.to_draw2d(),
            text_on_accent: tokens.text.on_accent.to_draw2d(),
            accent_primary: tokens.accent.primary.to_draw2d(),
            accent_soft: tokens.accent.soft.to_draw2d(),
            status_ok: tokens.status.success.to_draw2d(),
            status_ok_soft: tokens.status.success_soft.to_draw2d(),
            status_warn: tokens.status.warning.to_draw2d(),
            status_warn_soft: tokens.status.warning_soft.to_draw2d(),
            lcd_bg: tokens.lcd.background.to_draw2d(),
            lcd_border: tokens.lcd.border.to_draw2d(),
            lcd_digits: tokens.lcd.primary_digits.to_draw2d(),
            track_bar_bg: tokens.acoustic_meter.track_bg.to_draw2d(),
            layer_footsteps: tokens.tracks[0].accent_bar.to_draw2d(),
            layer_cloth: tokens.tracks[1].accent_bar.to_draw2d(),
            layer_props: tokens.tracks[2].accent_bar.to_draw2d(),
            layer_impacts: tokens.tracks[4].accent_bar.to_draw2d(),
            layer_custom: tokens.tracks[6].accent_bar.to_draw2d(),
        }
    }

    #[must_use]
    pub fn layer_color(&self, layer_label_zh: &str) -> Draw2dColor {
        if layer_label_zh.contains("脚步") {
            self.layer_footsteps
        } else if layer_label_zh.contains("衣物") {
            self.layer_cloth
        } else if layer_label_zh.contains("道具") {
            self.layer_props
        } else if layer_label_zh.contains("撞击") {
            self.layer_impacts
        } else {
            self.layer_custom
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EdlFoleyLayoutMetrics {
    pub width: f32,
    pub height: f32,
    pub pad: f32,
    pub header_rect: Rect,
    pub filter_strip_rect: Rect,
    pub conform_panel_rect: Rect,
    pub marker_panel_rect: Rect,
    pub strip_rect: Rect,
    pub footer_rect: Rect,
    pub dry_run_button_rect: Rect,
    pub row_h: f32,
    pub row_gap: f32,
    pub visible_conform_rows: usize,
    pub visible_marker_rows: usize,
}

impl EdlFoleyLayoutMetrics {
    #[must_use]
    pub fn new(viewport_w: u32, viewport_h: u32) -> Self {
        let width = (viewport_w as f32).max(640.0);
        let height = (viewport_h as f32).max(480.0);
        let pad = 12.0;
        let inner_w = (width - pad * 2.0).max(616.0);

        let header_h = 44.0;
        let header_rect = Rect::new(pad, pad, inner_w, header_h);

        let filter_y = pad + header_h + 8.0;
        let filter_h = 30.0;
        let filter_strip_rect = Rect::new(pad, filter_y, inner_w, filter_h);

        let footer_h = 36.0;
        let footer_y = height - pad - footer_h;
        let footer_rect = Rect::new(pad, footer_y, inner_w, footer_h);

        let dry_run_w = 136.0_f32.min(inner_w * 0.28);
        let dry_run_button_rect = Rect::new(
            footer_rect.origin.x + footer_rect.size.x - dry_run_w - 8.0,
            footer_rect.origin.y + 6.0,
            dry_run_w,
            footer_h - 12.0,
        );

        let body_y = filter_y + filter_h + 8.0;
        let body_h = (footer_y - 8.0 - body_y).max(260.0);

        let strip_h = 32.0;
        let panel_gap = 10.0;
        let conform_w = (inner_w * 0.54).floor().max(320.0);
        let marker_w = (inner_w - conform_w - panel_gap).max(260.0);

        let conform_panel_rect = Rect::new(pad, body_y, conform_w, body_h);
        let marker_panel_rect = Rect::new(pad + conform_w + panel_gap, body_y, marker_w, body_h);
        let strip_rect = Rect::new(
            marker_panel_rect.origin.x + 10.0,
            marker_panel_rect.origin.y + 34.0,
            (marker_panel_rect.size.x - 20.0).max(160.0),
            strip_h,
        );

        let row_h = 26.0;
        let row_gap = 4.0;
        let conform_rows_avail_h = (conform_panel_rect.size.y - 86.0).max(row_h);
        let marker_rows_avail_h = (marker_panel_rect.size.y - 126.0).max(row_h);

        let visible_conform_rows = ((conform_rows_avail_h / (row_h + row_gap)).floor() as usize)
            .clamp(1, MAX_VISIBLE_CONFORM_ROWS);
        let visible_marker_rows = ((marker_rows_avail_h / (row_h + row_gap)).floor() as usize)
            .clamp(1, MAX_VISIBLE_MARKER_ROWS);

        Self {
            width,
            height,
            pad,
            header_rect,
            filter_strip_rect,
            conform_panel_rect,
            marker_panel_rect,
            strip_rect,
            footer_rect,
            dry_run_button_rect,
            row_h,
            row_gap,
            visible_conform_rows,
            visible_marker_rows,
        }
    }

    #[must_use]
    pub fn filter_button_rect(&self, index: usize) -> Rect {
        let count = MarkerFilterKind::ALL.len() as f32;
        let gap = 6.0;
        let btn_w = ((self.filter_strip_rect.size.x - gap * (count - 1.0)) / count).max(76.0);
        let clamped = index.min(MarkerFilterKind::ALL.len().saturating_sub(1)) as f32;
        Rect::new(
            self.filter_strip_rect.origin.x + clamped * (btn_w + gap),
            self.filter_strip_rect.origin.y + 2.0,
            btn_w,
            self.filter_strip_rect.size.y - 4.0,
        )
    }

    #[must_use]
    pub fn confirm_button_rect(&self, row_index: usize) -> Rect {
        let rows_top = self.marker_panel_rect.origin.y + 98.0;
        let y = rows_top + (row_index as f32) * (self.row_h + self.row_gap) + 3.0;
        let btn_w = 68.0;
        let x = self.marker_panel_rect.origin.x + self.marker_panel_rect.size.x - 10.0 - btn_w;
        Rect::new(x, y, btn_w, (self.row_h - 6.0).max(18.0))
    }
}

fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}

fn rounded_rect_cmd(
    rect: Rect,
    radius: f32,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    stroke_width: f32,
) -> Draw2dCommand {
    Draw2dCommand::RoundedRect {
        rect,
        radii: [radius; 4],
        fill,
        stroke,
        stroke_width,
        opacity: 1.0,
    }
}

#[must_use]
pub fn build_edl_foley_draw_commands(
    snapshot: &EdlFoleyPanelSnapshot,
    theme_id: DawThemeId,
    viewport_w: u32,
    viewport_h: u32,
) -> Vec<Draw2dCommand> {
    let metrics = EdlFoleyLayoutMetrics::new(viewport_w, viewport_h);
    let colors = EdlFoleyColors::for_theme(theme_id);
    let visible_markers = filtered_markers(snapshot);
    let aligned = aligned_conform_count(snapshot);
    let unaligned = unaligned_conform_count(snapshot);

    let mut cmds = Vec::with_capacity(320);

    cmds.push(rounded_rect_cmd(
        Rect::new(0.0, 0.0, metrics.width, metrics.height),
        8.0,
        colors.panel_bg,
        colors.border_subtle,
        1.0,
    ));

    cmds.push(rounded_rect_cmd(
        metrics.header_rect,
        6.0,
        colors.card_bg,
        colors.border_subtle,
        1.0,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.header_rect.origin.x + 12.0,
            metrics.header_rect.origin.y + 8.0,
            metrics.header_rect.size.x * 0.44,
            18.0,
        ),
        format!("{COPY_PANEL_TITLE} · {}", snapshot.doc_title),
        13.0,
        colors.text_primary,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.header_rect.origin.x + 12.0,
            metrics.header_rect.origin.y + 26.0,
            metrics.header_rect.size.x * 0.48,
            14.0,
        ),
        COPY_PANEL_SUBTITLE,
        10.0,
        colors.text_secondary,
    ));

    let fmt_badge_rect = Rect::new(
        metrics.header_rect.origin.x + metrics.header_rect.size.x - 360.0,
        metrics.header_rect.origin.y + 11.0,
        96.0,
        22.0,
    );
    cmds.push(rounded_rect_cmd(
        fmt_badge_rect,
        4.0,
        colors.accent_soft,
        colors.accent_primary,
        1.0,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            fmt_badge_rect.origin.x + 8.0,
            fmt_badge_rect.origin.y + 4.0,
            fmt_badge_rect.size.x - 16.0,
            14.0,
        ),
        snapshot.format_label_zh.clone(),
        10.5,
        colors.text_primary,
    ));

    let align_badge_rect = Rect::new(
        metrics.header_rect.origin.x + metrics.header_rect.size.x - 256.0,
        metrics.header_rect.origin.y + 11.0,
        142.0,
        22.0,
    );
    let align_fill = if unaligned == 0 {
        colors.status_ok_soft
    } else {
        colors.status_warn_soft
    };
    let align_stroke = if unaligned == 0 {
        colors.status_ok
    } else {
        colors.status_warn
    };
    cmds.push(rounded_rect_cmd(
        align_badge_rect,
        4.0,
        align_fill,
        align_stroke,
        1.0,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            align_badge_rect.origin.x + 8.0,
            align_badge_rect.origin.y + 4.0,
            align_badge_rect.size.x - 16.0,
            14.0,
        ),
        format_alignment_summary_zh(aligned, unaligned),
        10.5,
        colors.text_primary,
    ));

    let dry_badge_rect = Rect::new(
        metrics.header_rect.origin.x + metrics.header_rect.size.x - 106.0,
        metrics.header_rect.origin.y + 11.0,
        96.0,
        22.0,
    );
    cmds.push(rounded_rect_cmd(
        dry_badge_rect,
        4.0,
        if snapshot.dry_run_ready {
            colors.status_ok_soft
        } else {
            colors.lcd_bg
        },
        if snapshot.dry_run_ready {
            colors.status_ok
        } else {
            colors.lcd_border
        },
        1.0,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            dry_badge_rect.origin.x + 8.0,
            dry_badge_rect.origin.y + 4.0,
            dry_badge_rect.size.x - 16.0,
            14.0,
        ),
        if snapshot.dry_run_ready {
            COPY_DRY_RUN_READY
        } else {
            COPY_DRY_RUN_BLOCKED
        },
        10.5,
        colors.lcd_digits,
    ));

    for (idx, filter) in MarkerFilterKind::ALL.iter().enumerate() {
        let btn_rect = metrics.filter_button_rect(idx);
        let active = snapshot.filter == *filter;
        cmds.push(rounded_rect_cmd(
            btn_rect,
            5.0,
            if active {
                colors.accent_primary
            } else {
                colors.transparent
            },
            if active {
                colors.accent_primary
            } else {
                colors.border_strong
            },
            1.0,
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                btn_rect.origin.x + 6.0,
                btn_rect.origin.y + 6.0,
                btn_rect.size.x - 12.0,
                14.0,
            ),
            marker_filter_label_zh(*filter),
            10.5,
            if active {
                colors.text_on_accent
            } else {
                colors.text_secondary
            },
        ));
    }

    cmds.push(rounded_rect_cmd(
        metrics.conform_panel_rect,
        6.0,
        colors.card_bg,
        colors.border_subtle,
        1.0,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.conform_panel_rect.origin.x + 12.0,
            metrics.conform_panel_rect.origin.y + 10.0,
            metrics.conform_panel_rect.size.x - 24.0,
            16.0,
        ),
        COPY_SECTION_CONFORM,
        11.5,
        colors.text_primary,
    ));

    let c_hdr_rect = Rect::new(
        metrics.conform_panel_rect.origin.x + 10.0,
        metrics.conform_panel_rect.origin.y + 32.0,
        metrics.conform_panel_rect.size.x - 20.0,
        22.0,
    );
    cmds.push(rounded_rect_cmd(
        c_hdr_rect,
        4.0,
        colors.row_alt_bg,
        colors.transparent,
        0.0,
    ));

    let cx = c_hdr_rect.origin.x;
    let cw = c_hdr_rect.size.x;
    let c_cols = [
        (0.02, 0.10, COPY_COL_EVENT_NO),
        (0.12, 0.24, COPY_COL_CLIP),
        (0.36, 0.21, COPY_COL_SRC_TC),
        (0.57, 0.21, COPY_COL_REC_TC),
        (0.78, 0.20, COPY_COL_CHANGE),
    ];
    for (start_r, width_r, label) in c_cols {
        cmds.push(Draw2dCommand::text(
            Rect::new(cx + cw * start_r, c_hdr_rect.origin.y + 4.0, cw * width_r, 14.0),
            label,
            9.5,
            colors.text_secondary,
        ));
    }

    if snapshot.conform_rows.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                cx + 12.0,
                c_hdr_rect.origin.y + 42.0,
                cw - 24.0,
                16.0,
            ),
            COPY_EMPTY_CONFORM,
            10.5,
            colors.text_secondary,
        ));
    } else {
        let shown_conform = snapshot
            .conform_rows
            .len()
            .min(metrics.visible_conform_rows);
        let rows_top = metrics.conform_panel_rect.origin.y + 58.0;
        for (idx, row) in snapshot.conform_rows.iter().take(shown_conform).enumerate() {
            let y = rows_top + (idx as f32) * (metrics.row_h + metrics.row_gap);
            let row_rect = Rect::new(cx, y, cw, metrics.row_h);
            cmds.push(rounded_rect_cmd(
                row_rect,
                3.0,
                if idx % 2 == 0 {
                    colors.transparent
                } else {
                    colors.row_alt_bg
                },
                colors.border_subtle,
                0.5,
            ));

            let badge_rect = Rect::new(cx + 4.0, y + 6.0, 6.0, metrics.row_h - 12.0);
            cmds.push(rounded_rect_cmd(
                badge_rect,
                2.0,
                if row.aligned {
                    colors.status_ok
                } else {
                    colors.status_warn
                },
                colors.transparent,
                0.0,
            ));

            cmds.push(Draw2dCommand::text(
                Rect::new(cx + cw * 0.02 + 8.0, y + 6.0, cw * 0.09, 14.0),
                format!("{:03}", row.event_no),
                10.0,
                colors.lcd_digits,
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(cx + cw * 0.12, y + 6.0, cw * 0.23, 14.0),
                row.clip_name.clone(),
                10.0,
                colors.text_primary,
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(cx + cw * 0.36, y + 6.0, cw * 0.20, 14.0),
                row.src_tc.clone(),
                9.5,
                colors.text_secondary,
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(cx + cw * 0.57, y + 6.0, cw * 0.20, 14.0),
                row.rec_tc.clone(),
                9.5,
                colors.text_secondary,
            ));
            let badge_text = if row.aligned {
                COPY_ALIGNED_BADGE
            } else {
                COPY_UNALIGNED_BADGE
            };
            cmds.push(Draw2dCommand::text(
                Rect::new(cx + cw * 0.78, y + 6.0, cw * 0.20, 14.0),
                format!("{} · {badge_text}", row.change_label_zh),
                9.5,
                if row.aligned {
                    colors.status_ok
                } else {
                    colors.status_warn
                },
            ));
        }

        if snapshot.conform_rows.len() > shown_conform {
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    cx + 6.0,
                    metrics.conform_panel_rect.origin.y + metrics.conform_panel_rect.size.y - 22.0,
                    cw - 12.0,
                    14.0,
                ),
                format_overflow_zh(shown_conform, snapshot.conform_rows.len()),
                9.5,
                colors.text_secondary,
            ));
        }
    }

    cmds.push(rounded_rect_cmd(
        metrics.marker_panel_rect,
        6.0,
        colors.card_bg,
        colors.border_subtle,
        1.0,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.marker_panel_rect.origin.x + 12.0,
            metrics.marker_panel_rect.origin.y + 10.0,
            metrics.marker_panel_rect.size.x * 0.55,
            16.0,
        ),
        COPY_SECTION_MARKERS,
        11.5,
        colors.text_primary,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.marker_panel_rect.origin.x + metrics.marker_panel_rect.size.x - 148.0,
            metrics.marker_panel_rect.origin.y + 11.0,
            136.0,
            14.0,
        ),
        format_marker_count_zh(visible_markers.len(), snapshot.marker_rows.len()),
        9.5,
        colors.text_secondary,
    ));

    cmds.push(rounded_rect_cmd(
        metrics.strip_rect,
        4.0,
        colors.track_bar_bg,
        colors.border_subtle,
        1.0,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.strip_rect.origin.x + 8.0,
            metrics.strip_rect.origin.y + 2.0,
            metrics.strip_rect.size.x - 16.0,
            10.0,
        ),
        COPY_SECTION_STRIP,
        8.5,
        colors.text_secondary,
    ));

    let strip_count = visible_markers.len().min(MAX_STRIP_MARKERS);
    if strip_count > 0 {
        let usable_w = (metrics.strip_rect.size.x - 16.0).max(40.0);
        let denom = strip_count.max(1) as f32;
        for (idx, marker) in visible_markers.iter().take(strip_count).enumerate() {
            let x = metrics.strip_rect.origin.x + 8.0 + (idx as f32 / denom) * usable_w;
            let bar_w = ((usable_w / denom) - 2.0).clamp(3.0, 14.0);
            cmds.push(rounded_rect_cmd(
                Rect::new(x, metrics.strip_rect.origin.y + 16.0, bar_w, 10.0),
                2.0,
                colors.layer_color(&marker.layer_label_zh),
                colors.transparent,
                0.0,
            ));
        }
    }

    let m_hdr_rect = Rect::new(
        metrics.marker_panel_rect.origin.x + 10.0,
        metrics.marker_panel_rect.origin.y + 72.0,
        metrics.marker_panel_rect.size.x - 20.0,
        22.0,
    );
    cmds.push(rounded_rect_cmd(
        m_hdr_rect,
        4.0,
        colors.row_alt_bg,
        colors.transparent,
        0.0,
    ));
    let mx = m_hdr_rect.origin.x;
    let mw = m_hdr_rect.size.x;
    let m_cols = [
        (0.02, 0.24, COPY_COL_TC),
        (0.26, 0.20, COPY_COL_LAYER),
        (0.46, 0.28, COPY_COL_UCS),
        (0.76, 0.22, COPY_COL_CONFIRM),
    ];
    for (start_r, width_r, label) in m_cols {
        cmds.push(Draw2dCommand::text(
            Rect::new(mx + mw * start_r, m_hdr_rect.origin.y + 4.0, mw * width_r, 14.0),
            label,
            9.5,
            colors.text_secondary,
        ));
    }

    if visible_markers.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(mx + 12.0, m_hdr_rect.origin.y + 42.0, mw - 24.0, 16.0),
            COPY_EMPTY_MARKERS,
            10.5,
            colors.text_secondary,
        ));
    } else {
        let shown_markers = visible_markers.len().min(metrics.visible_marker_rows);
        let rows_top = metrics.marker_panel_rect.origin.y + 98.0;
        for (idx, marker) in visible_markers.iter().take(shown_markers).enumerate() {
            let y = rows_top + (idx as f32) * (metrics.row_h + metrics.row_gap);
            let row_rect = Rect::new(mx, y, mw, metrics.row_h);
            cmds.push(rounded_rect_cmd(
                row_rect,
                3.0,
                if idx % 2 == 0 {
                    colors.transparent
                } else {
                    colors.row_alt_bg
                },
                colors.border_subtle,
                0.5,
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(mx + mw * 0.02, y + 6.0, mw * 0.23, 14.0),
                marker.tc.clone(),
                9.5,
                colors.lcd_digits,
            ));

            let chip_rect = Rect::new(mx + mw * 0.26, y + 4.0, (mw * 0.17).max(40.0), metrics.row_h - 8.0);
            cmds.push(rounded_rect_cmd(
                chip_rect,
                3.0,
                colors.layer_color(&marker.layer_label_zh),
                colors.transparent,
                0.0,
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(chip_rect.origin.x + 5.0, chip_rect.origin.y + 2.0, chip_rect.size.x - 10.0, 14.0),
                marker.layer_label_zh.clone(),
                9.0,
                colors.text_on_accent,
            ));

            cmds.push(Draw2dCommand::text(
                Rect::new(mx + mw * 0.46, y + 6.0, mw * 0.26, 14.0),
                marker.ucs_category.clone(),
                9.5,
                colors.text_secondary,
            ));

            let btn_rect = metrics.confirm_button_rect(idx);
            cmds.push(rounded_rect_cmd(
                btn_rect,
                3.0,
                if marker.confirmed {
                    colors.status_ok_soft
                } else {
                    colors.transparent
                },
                if marker.confirmed {
                    colors.status_ok
                } else {
                    colors.accent_primary
                },
                1.0,
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(btn_rect.origin.x + 6.0, btn_rect.origin.y + 3.0, btn_rect.size.x - 12.0, 14.0),
                if marker.confirmed {
                    COPY_BTN_CONFIRMED
                } else {
                    COPY_BTN_CONFIRM
                },
                9.0,
                if marker.confirmed {
                    colors.status_ok
                } else {
                    colors.accent_primary
                },
            ));
        }

        if visible_markers.len() > shown_markers {
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    mx + 6.0,
                    metrics.marker_panel_rect.origin.y + metrics.marker_panel_rect.size.y - 22.0,
                    mw - 12.0,
                    14.0,
                ),
                format_overflow_zh(shown_markers, visible_markers.len()),
                9.5,
                colors.text_secondary,
            ));
        }
    }

    cmds.push(rounded_rect_cmd(
        metrics.footer_rect,
        6.0,
        colors.card_bg,
        colors.border_subtle,
        1.0,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.footer_rect.origin.x + 12.0,
            metrics.footer_rect.origin.y + 11.0,
            metrics.footer_rect.size.x - metrics.dry_run_button_rect.size.x - 36.0,
            14.0,
        ),
        COPY_FOOTER_HINT,
        9.5,
        colors.text_secondary,
    ));

    cmds.push(rounded_rect_cmd(
        metrics.dry_run_button_rect,
        4.0,
        if snapshot.dry_run_ready {
            colors.status_ok
        } else {
            colors.accent_primary
        },
        colors.transparent,
        0.0,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.dry_run_button_rect.origin.x + 8.0,
            metrics.dry_run_button_rect.origin.y + 5.0,
            metrics.dry_run_button_rect.size.x - 16.0,
            14.0,
        ),
        COPY_BTN_DRY_RUN_EXPORT,
        10.0,
        colors.text_on_accent,
    ));

    cmds
}

#[must_use]
pub fn build_edl_foley_layout_budget(
    snapshot: &EdlFoleyPanelSnapshot,
    viewport_w: u32,
    viewport_h: u32,
) -> EdlFoleyBudgetReport {
    let total_primitives =
        build_edl_foley_draw_commands(snapshot, DawThemeId::Dark, viewport_w, viewport_h).len();
    EdlFoleyBudgetReport {
        total_primitives,
        budget_limit: EDL_FOLEY_MARKER_PRIMITIVE_BUDGET,
        within_budget: total_primitives <= EDL_FOLEY_MARKER_PRIMITIVE_BUDGET,
    }
}

#[must_use]
pub fn hit_test_edl_foley_panel(
    snapshot: &EdlFoleyPanelSnapshot,
    viewport_w: u32,
    viewport_h: u32,
    pointer_x: f32,
    pointer_y: f32,
) -> Option<EdlFoleyPanelAction> {
    let metrics = EdlFoleyLayoutMetrics::new(viewport_w, viewport_h);

    for (idx, filter) in MarkerFilterKind::ALL.iter().enumerate() {
        if rect_contains(metrics.filter_button_rect(idx), pointer_x, pointer_y) {
            return Some(EdlFoleyPanelAction::SetFilter(*filter));
        }
    }

    let visible_markers = filtered_markers(snapshot);
    let shown_markers = visible_markers.len().min(metrics.visible_marker_rows);
    for (idx, marker) in visible_markers.iter().take(shown_markers).enumerate() {
        if rect_contains(metrics.confirm_button_rect(idx), pointer_x, pointer_y) {
            return Some(EdlFoleyPanelAction::ConfirmMarker(marker.marker_id));
        }
    }

    if rect_contains(metrics.dry_run_button_rect, pointer_x, pointer_y) {
        return Some(EdlFoleyPanelAction::RunDryRunExport);
    }

    None
}

pub fn build_edl_foley_marker_view(
    snapshot: &EdlFoleyPanelSnapshot,
    theme_id: DawThemeId,
    viewport_w: u32,
    viewport_h: u32,
    view: &mut ViewBuilder<'_>,
) -> EdlFoleyBudgetReport {
    let colors = EdlFoleyColors::for_theme(theme_id);
    let tokens = StudioThemeTokens::for_theme(theme_id);
    let cmds = build_edl_foley_draw_commands(snapshot, theme_id, viewport_w, viewport_h);
    let report = EdlFoleyBudgetReport {
        total_primitives: cmds.len(),
        budget_limit: EDL_FOLEY_MARKER_PRIMITIVE_BUDGET,
        within_budget: cmds.len() <= EDL_FOLEY_MARKER_PRIMITIVE_BUDGET,
    };

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px((viewport_w as f32).max(640.0)))
        .height(Dim::px((viewport_h as f32).max(480.0)))
        .fill_rgba(tokens.surface.panel.to_rgba_array())
        .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
        .gap(8.0);

    view.container(KEY_PANEL_ROOT, root_desc, |root| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill_rgba(tokens.surface.card.to_rgba_array())
            .padding(Edges::ltrb(10.0, 6.0, 10.0, 6.0))
            .gap(10.0);

        root.container(KEY_PANEL_HEADER, header_desc, |header| {
            header.text(KEY_PANEL_TITLE, COPY_PANEL_TITLE, TextStyle::sized(14.0));
            header.text(
                KEY_PANEL_SUBTITLE,
                COPY_PANEL_SUBTITLE,
                TextStyle::sized(10.5),
            );
            header.badge(
                KEY_PANEL_STATUS_BADGE,
                BadgeDesc::label(if snapshot.dry_run_ready {
                    COPY_DRY_RUN_READY
                } else {
                    COPY_DRY_RUN_BLOCKED
                }),
            );
        });

        root.canvas_draw_list(
            KEY_PANEL_CANVAS,
            Some(Vec2::new(
                (viewport_w as f32).max(640.0),
                (viewport_h as f32).max(480.0),
            )),
            cmds,
        );
        root.declare_semantic(KEY_PANEL_CANVAS, Role::Group, COPY_ACC_CONFORM_TABLE);
        root.declare_semantic(KEY_PANEL_CANVAS, Role::Group, COPY_ACC_MARKER_PANEL);

        let footer_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill_rgba(tokens.surface.card.to_rgba_array())
            .padding(Edges::ltrb(10.0, 5.0, 10.0, 5.0))
            .gap(10.0);

        root.container(KEY_PANEL_FOOTER, footer_desc, |footer| {
            footer.text(KEY_PANEL_FOOTER_HINT, COPY_FOOTER_HINT, TextStyle::sized(10.0));
            footer.badge(
                KEY_PANEL_THEME_BADGE,
                BadgeDesc::label(colors.theme_id.display_name()),
            );
        });

        root.declare_semantic(KEY_PANEL_ROOT, Role::Group, COPY_ACC_PANEL_ROOT);
    });

    report
}
