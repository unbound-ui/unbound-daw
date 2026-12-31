use unbound_ui::math::Rect;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::stem_preview_compare_ui::copy::{
    COPY_BADGE_CURRENT, COPY_BADGE_MUTED, COPY_BADGE_SOLO, COPY_BTN_REDO, COPY_BTN_ROLLBACK,
    COPY_BTN_UNDO, COPY_EMPTY_REGIONS, COPY_EMPTY_SNAPSHOTS, COPY_LANE_HARMONIC_MID,
    COPY_LANE_HARMONIC_SIDE, COPY_LANE_PERCUSSIVE_MID, COPY_LANE_PERCUSSIVE_SIDE,
    COPY_LANE_SECTION, COPY_SLOT_A, COPY_SLOT_B, COPY_SLOT_DRY, COPY_SLOT_STATUS_A,
    COPY_SLOT_STATUS_B, COPY_SLOT_STATUS_DRY, COPY_SNAPSHOT_SECTION, COPY_SUBTITLE, COPY_TITLE,
    format_gain_db, format_region_range, format_region_summary, format_snapshot_summary,
};
use crate::views::stem_preview_compare_ui::state::{
    CompareRenderStats, CompareSlotTab, MAX_PREVIEW_COMPARE_PRIMITIVES,
    MAX_VISIBLE_PREVIEW_REGIONS, MAX_VISIBLE_SNAPSHOT_ITEMS, PreviewRegionStrip,
    SnapshotIndicatorItem, StemPreviewCompareViewModel, normalize_gain_ratio,
    normalize_region_span,
};
use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

const MIN_VIEWPORT_W: f32 = 520.0;
const MIN_VIEWPORT_H: f32 = 380.0;
const OUTER_PAD: f32 = 12.0;
const INNER_GAP: f32 = 8.0;
const HEADER_H: f32 = 52.0;
const SLOT_BAR_H: f32 = 40.0;
const LANE_HEADER_H: f32 = 22.0;
const LANE_GUIDE_H: f32 = 32.0;
const REGION_ROW_H: f32 = 20.0;
const REGION_ROW_GAP: f32 = 3.0;
const SNAPSHOT_HEADER_H: f32 = 22.0;
const SNAPSHOT_ROW_H: f32 = 24.0;
const SNAPSHOT_ROW_GAP: f32 = 3.0;
const LANE_LABELS: [&str; 4] = [
    COPY_LANE_HARMONIC_MID,
    COPY_LANE_HARMONIC_SIDE,
    COPY_LANE_PERCUSSIVE_MID,
    COPY_LANE_PERCUSSIVE_SIDE,
];

fn transparent_color() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
}

fn sanitize_viewport(viewport_w: f32, viewport_h: f32) -> (f32, f32) {
    let w = if viewport_w.is_finite() {
        viewport_w.max(MIN_VIEWPORT_W)
    } else {
        MIN_VIEWPORT_W
    };
    let h = if viewport_h.is_finite() {
        viewport_h.max(MIN_VIEWPORT_H)
    } else {
        MIN_VIEWPORT_H
    };
    (w, h)
}

fn push_rect(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    radius: f32,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    stroke_width: f32,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [radius; 4],
        fill,
        stroke,
        stroke_width,
        opacity: 1.0,
    });
}

fn build_header(
    cmds: &mut Vec<Draw2dCommand>,
    tokens: &StudioThemeTokens,
    w: f32,
    slot: CompareSlotTab,
) {
    let inner_w = w - OUTER_PAD * 2.0;
    push_rect(
        cmds,
        Rect::new(OUTER_PAD, OUTER_PAD, inner_w, HEADER_H),
        8.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.strong.to_draw2d(),
        1.0,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(OUTER_PAD + 12.0, OUTER_PAD + 7.0, inner_w * 0.56, 20.0),
        COPY_TITLE,
        14.0,
        tokens.text.primary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(OUTER_PAD + 12.0, OUTER_PAD + 28.0, inner_w * 0.56, 16.0),
        COPY_SUBTITLE,
        10.5,
        tokens.text.secondary.to_draw2d(),
    ));
    let status_text = match slot {
        CompareSlotTab::BypassDry => COPY_SLOT_STATUS_DRY,
        CompareSlotTab::SlotA => COPY_SLOT_STATUS_A,
        CompareSlotTab::SlotB => COPY_SLOT_STATUS_B,
    };
    let badge_w = 186.0_f32.min(inner_w * 0.4);
    let badge_x = OUTER_PAD + inner_w - badge_w - 10.0;
    push_rect(
        cmds,
        Rect::new(badge_x, OUTER_PAD + 13.0, badge_w, 26.0),
        6.0,
        tokens.accent.soft.to_draw2d(),
        tokens.accent.primary.to_draw2d(),
        1.0,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(badge_x + 8.0, OUTER_PAD + 18.0, badge_w - 16.0, 16.0),
        status_text,
        10.0,
        tokens.text.primary.to_draw2d(),
    ));
}

fn build_slot_compare_bar(
    cmds: &mut Vec<Draw2dCommand>,
    tokens: &StudioThemeTokens,
    vm: &StemPreviewCompareViewModel,
    w: f32,
    y: f32,
) {
    let inner_w = w - OUTER_PAD * 2.0;
    push_rect(
        cmds,
        Rect::new(OUTER_PAD, y, inner_w, SLOT_BAR_H),
        8.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );

    let tabs = [
        (CompareSlotTab::BypassDry, COPY_SLOT_DRY),
        (CompareSlotTab::SlotA, COPY_SLOT_A),
        (CompareSlotTab::SlotB, COPY_SLOT_B),
    ];
    let mut tx = OUTER_PAD + 8.0;
    let tab_w = 92.0;
    for (tab, label) in tabs {
        let active = vm.active_slot == tab;
        let fill = if active {
            tokens.accent.primary.to_draw2d()
        } else {
            tokens.surface.card.to_draw2d()
        };
        let stroke = if active {
            tokens.accent.selection_border.to_draw2d()
        } else {
            tokens.border.control_border.to_draw2d()
        };
        let text_color = if active {
            tokens.text.on_accent.to_draw2d()
        } else {
            tokens.text.primary.to_draw2d()
        };
        push_rect(
            cmds,
            Rect::new(tx, y + 6.0, tab_w, 28.0),
            6.0,
            fill,
            stroke,
            1.0,
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(tx + 8.0, y + 12.0, tab_w - 16.0, 16.0),
            label,
            10.5,
            text_color,
        ));
        tx += tab_w + 6.0;
    }

    let rollback_enabled = !vm.snapshots.is_empty();
    let actions = [
        (COPY_BTN_UNDO, vm.can_undo, 56.0),
        (COPY_BTN_REDO, vm.can_redo, 56.0),
        (COPY_BTN_ROLLBACK, rollback_enabled, 74.0),
    ];
    let total_action_w = 56.0 + 56.0 + 74.0 + 12.0;
    let mut ax = OUTER_PAD + inner_w - total_action_w - 8.0;
    for (label, enabled, bw) in actions {
        let fill = if enabled {
            tokens.surface.card.to_draw2d()
        } else {
            tokens.surface.canvas.to_draw2d()
        };
        let stroke = if enabled {
            tokens.border.strong.to_draw2d()
        } else {
            tokens.border.subtle.to_draw2d()
        };
        let text_color = if enabled {
            tokens.text.primary.to_draw2d()
        } else {
            tokens.text.disabled.to_draw2d()
        };
        push_rect(
            cmds,
            Rect::new(ax, y + 6.0, bw, 28.0),
            6.0,
            fill,
            stroke,
            1.0,
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(ax + 6.0, y + 12.0, bw - 12.0, 16.0),
            label,
            10.0,
            text_color,
        ));
        ax += bw + 6.0;
    }
}

fn build_region_row(
    cmds: &mut Vec<Draw2dCommand>,
    tokens: &StudioThemeTokens,
    region: &PreviewRegionStrip,
    lane_x: f32,
    lane_w: f32,
    row_y: f32,
) {
    push_rect(
        cmds,
        Rect::new(lane_x, row_y, lane_w, REGION_ROW_H),
        4.0,
        tokens.surface.card.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );

    let timeline_x = lane_x + 8.0;
    let timeline_w = (lane_w - 220.0).max(120.0);
    push_rect(
        cmds,
        Rect::new(timeline_x, row_y + 5.0, timeline_w, 10.0),
        3.0,
        tokens.acoustic_meter.track_bg.to_draw2d(),
        transparent_color(),
        0.0,
    );

    let (start_r, end_r) = normalize_region_span(region.start_ratio, region.end_ratio);
    let span_x = timeline_x + start_r * timeline_w;
    let span_w = ((end_r - start_r) * timeline_w).max(6.0);
    let span_fill = if region.muted {
        tokens.border.subtle.to_draw2d()
    } else if region.solo {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.accent.primary.to_draw2d()
    };
    push_rect(
        cmds,
        Rect::new(
            span_x,
            row_y + 5.0,
            span_w.min(timeline_x + timeline_w - span_x),
            10.0,
        ),
        3.0,
        span_fill,
        transparent_color(),
        0.0,
    );

    let gain_x = timeline_x + timeline_w + 10.0;
    let gain_bar_w = 54.0;
    let gain_ratio = normalize_gain_ratio(region.gain_db);
    push_rect(
        cmds,
        Rect::new(gain_x, row_y + 6.0, gain_bar_w, 8.0),
        2.0,
        tokens.acoustic_meter.track_bg.to_draw2d(),
        transparent_color(),
        0.0,
    );
    push_rect(
        cmds,
        Rect::new(gain_x, row_y + 6.0, (gain_bar_w * gain_ratio).max(2.0), 8.0),
        2.0,
        tokens.acoustic_meter.green.to_draw2d(),
        transparent_color(),
        0.0,
    );

    cmds.push(Draw2dCommand::text(
        Rect::new(gain_x + gain_bar_w + 6.0, row_y + 3.0, 56.0, 14.0),
        &format_gain_db(region.gain_db),
        9.5,
        tokens.text.secondary.to_draw2d(),
    ));

    let badge_x = gain_x + gain_bar_w + 66.0;
    if region.muted {
        push_rect(
            cmds,
            Rect::new(badge_x, row_y + 2.0, 36.0, 16.0),
            4.0,
            tokens.status.error_soft.to_draw2d(),
            tokens.status.error.to_draw2d(),
            1.0,
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(badge_x + 4.0, row_y + 3.0, 28.0, 14.0),
            COPY_BADGE_MUTED,
            9.0,
            tokens.text.primary.to_draw2d(),
        ));
    } else if region.solo {
        push_rect(
            cmds,
            Rect::new(badge_x, row_y + 2.0, 36.0, 16.0),
            4.0,
            tokens.status.warning_soft.to_draw2d(),
            tokens.status.warning.to_draw2d(),
            1.0,
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(badge_x + 4.0, row_y + 3.0, 28.0, 14.0),
            COPY_BADGE_SOLO,
            9.0,
            tokens.text.primary.to_draw2d(),
        ));
    } else {
        cmds.push(Draw2dCommand::text(
            Rect::new(badge_x, row_y + 3.0, 62.0, 14.0),
            &format_region_range(start_r, end_r),
            9.0,
            tokens.text.secondary.to_draw2d(),
        ));
    }
}

fn build_regions_panel(
    cmds: &mut Vec<Draw2dCommand>,
    tokens: &StudioThemeTokens,
    vm: &StemPreviewCompareViewModel,
    w: f32,
    y: f32,
) -> (f32, usize) {
    let inner_w = w - OUTER_PAD * 2.0;
    let visible_regions = vm.region_strips.len().min(MAX_VISIBLE_PREVIEW_REGIONS);
    let body_rows = visible_regions.max(1);
    let panel_h = LANE_HEADER_H
        + LANE_GUIDE_H
        + 8.0
        + body_rows as f32 * (REGION_ROW_H + REGION_ROW_GAP)
        + 10.0;

    push_rect(
        cmds,
        Rect::new(OUTER_PAD, y, inner_w, panel_h),
        8.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );

    cmds.push(Draw2dCommand::text(
        Rect::new(OUTER_PAD + 12.0, y + 5.0, 180.0, 16.0),
        COPY_LANE_SECTION,
        11.0,
        tokens.text.primary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(OUTER_PAD + inner_w - 170.0, y + 5.0, 158.0, 16.0),
        &format_region_summary(visible_regions, vm.region_strips.len()),
        9.5,
        tokens.text.secondary.to_draw2d(),
    ));

    let guide_y = y + LANE_HEADER_H + 4.0;
    let lane_chip_gap = 6.0;
    let lane_chip_w = (inner_w - 24.0 - lane_chip_gap * 3.0) / 4.0;
    for (idx, lane_label) in LANE_LABELS.iter().enumerate() {
        let swatch = tokens.track_swatch(idx);
        let cx = OUTER_PAD + 12.0 + idx as f32 * (lane_chip_w + lane_chip_gap);
        push_rect(
            cmds,
            Rect::new(cx, guide_y, lane_chip_w, 24.0),
            5.0,
            swatch.fill_draw2d(),
            transparent_color(),
            0.0,
        );
        push_rect(
            cmds,
            Rect::new(cx, guide_y, 4.0, 24.0),
            2.0,
            swatch.accent_bar_draw2d(),
            transparent_color(),
            0.0,
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(cx + 10.0, guide_y + 5.0, lane_chip_w - 14.0, 14.0),
            lane_label,
            9.5,
            swatch.label_draw2d(),
        ));
    }

    let rows_start_y = guide_y + LANE_GUIDE_H;
    let row_x = OUTER_PAD + 10.0;
    let row_w = inner_w - 20.0;
    if visible_regions == 0 {
        push_rect(
            cmds,
            Rect::new(row_x, rows_start_y, row_w, REGION_ROW_H),
            4.0,
            tokens.surface.card.to_draw2d(),
            tokens.border.subtle.to_draw2d(),
            1.0,
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(row_x + 12.0, rows_start_y + 3.0, row_w - 24.0, 14.0),
            COPY_EMPTY_REGIONS,
            10.0,
            tokens.text.secondary.to_draw2d(),
        ));
    } else {
        for (idx, region) in vm
            .region_strips
            .iter()
            .take(MAX_VISIBLE_PREVIEW_REGIONS)
            .enumerate()
        {
            let row_y = rows_start_y + idx as f32 * (REGION_ROW_H + REGION_ROW_GAP);
            build_region_row(cmds, tokens, region, row_x, row_w, row_y);
        }
    }

    (panel_h, visible_regions)
}

fn build_snapshot_row(
    cmds: &mut Vec<Draw2dCommand>,
    tokens: &StudioThemeTokens,
    item: &SnapshotIndicatorItem,
    row_x: f32,
    row_w: f32,
    row_y: f32,
) {
    let fill = if item.is_current {
        tokens.accent.selection_fill.to_draw2d()
    } else {
        tokens.surface.card.to_draw2d()
    };
    let stroke = if item.is_current {
        tokens.accent.selection_border.to_draw2d()
    } else {
        tokens.border.subtle.to_draw2d()
    };
    push_rect(
        cmds,
        Rect::new(row_x, row_y, row_w, SNAPSHOT_ROW_H),
        4.0,
        fill,
        stroke,
        1.0,
    );

    let indicator_fill = if item.is_current {
        tokens.status.success.to_draw2d()
    } else {
        tokens.border.strong.to_draw2d()
    };
    push_rect(
        cmds,
        Rect::new(row_x + 10.0, row_y + 8.0, 8.0, 8.0),
        4.0,
        indicator_fill,
        transparent_color(),
        0.0,
    );

    cmds.push(Draw2dCommand::text(
        Rect::new(row_x + 26.0, row_y + 5.0, row_w - 110.0, 14.0),
        &item.label,
        10.0,
        tokens.text.primary.to_draw2d(),
    ));

    if item.is_current {
        let bx = row_x + row_w - 52.0;
        push_rect(
            cmds,
            Rect::new(bx, row_y + 4.0, 42.0, 16.0),
            4.0,
            tokens.status.success_soft.to_draw2d(),
            tokens.status.success.to_draw2d(),
            1.0,
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(bx + 8.0, row_y + 5.0, 26.0, 14.0),
            COPY_BADGE_CURRENT,
            9.0,
            tokens.text.primary.to_draw2d(),
        ));
    }
}

fn build_snapshots_panel(
    cmds: &mut Vec<Draw2dCommand>,
    tokens: &StudioThemeTokens,
    vm: &StemPreviewCompareViewModel,
    w: f32,
    y: f32,
) -> usize {
    let inner_w = w - OUTER_PAD * 2.0;
    let visible_snapshots = vm.snapshots.len().min(MAX_VISIBLE_SNAPSHOT_ITEMS);
    let body_rows = visible_snapshots.max(1);
    let panel_h =
        SNAPSHOT_HEADER_H + 8.0 + body_rows as f32 * (SNAPSHOT_ROW_H + SNAPSHOT_ROW_GAP) + 8.0;

    push_rect(
        cmds,
        Rect::new(OUTER_PAD, y, inner_w, panel_h),
        8.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );

    cmds.push(Draw2dCommand::text(
        Rect::new(OUTER_PAD + 12.0, y + 5.0, 180.0, 16.0),
        COPY_SNAPSHOT_SECTION,
        11.0,
        tokens.text.primary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(OUTER_PAD + inner_w - 170.0, y + 5.0, 158.0, 16.0),
        &format_snapshot_summary(visible_snapshots, vm.snapshots.len()),
        9.5,
        tokens.text.secondary.to_draw2d(),
    ));

    let rows_start_y = y + SNAPSHOT_HEADER_H + 4.0;
    let row_x = OUTER_PAD + 10.0;
    let row_w = inner_w - 20.0;
    if visible_snapshots == 0 {
        push_rect(
            cmds,
            Rect::new(row_x, rows_start_y, row_w, SNAPSHOT_ROW_H),
            4.0,
            tokens.surface.card.to_draw2d(),
            tokens.border.subtle.to_draw2d(),
            1.0,
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(row_x + 12.0, rows_start_y + 5.0, row_w - 24.0, 14.0),
            COPY_EMPTY_SNAPSHOTS,
            10.0,
            tokens.text.secondary.to_draw2d(),
        ));
    } else {
        for (idx, item) in vm
            .snapshots
            .iter()
            .take(MAX_VISIBLE_SNAPSHOT_ITEMS)
            .enumerate()
        {
            let row_y = rows_start_y + idx as f32 * (SNAPSHOT_ROW_H + SNAPSHOT_ROW_GAP);
            build_snapshot_row(cmds, tokens, item, row_x, row_w, row_y);
        }
    }

    visible_snapshots
}

#[must_use]
pub fn build_compare_commands(
    vm: &StemPreviewCompareViewModel,
    theme_id: DawThemeId,
    viewport_w: f32,
    viewport_h: f32,
) -> (Vec<Draw2dCommand>, usize, usize) {
    let (w, h) = sanitize_viewport(viewport_w, viewport_h);
    let tokens = StudioThemeTokens::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(256);

    push_rect(
        &mut cmds,
        Rect::new(0.0, 0.0, w, h),
        10.0,
        tokens.surface.canvas.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );

    build_header(&mut cmds, tokens, w, vm.active_slot);
    let slot_bar_y = OUTER_PAD + HEADER_H + INNER_GAP;
    build_slot_compare_bar(&mut cmds, tokens, vm, w, slot_bar_y);

    let regions_y = slot_bar_y + SLOT_BAR_H + INNER_GAP;
    let (regions_h, rendered_regions) = build_regions_panel(&mut cmds, tokens, vm, w, regions_y);

    let snapshots_y = regions_y + regions_h + INNER_GAP;
    let rendered_snapshots = build_snapshots_panel(&mut cmds, tokens, vm, w, snapshots_y);

    if cmds.len() > MAX_PREVIEW_COMPARE_PRIMITIVES {
        cmds.truncate(MAX_PREVIEW_COMPARE_PRIMITIVES);
    }

    (cmds, rendered_regions, rendered_snapshots)
}

#[must_use]
pub fn count_compare_primitives(vm: &StemPreviewCompareViewModel) -> usize {
    let (cmds, _, _) = build_compare_commands(vm, DawThemeId::Dark, 960.0, 720.0);
    cmds.len()
}

#[must_use]
pub fn render_stem_preview_compare(
    vm: &StemPreviewCompareViewModel,
    theme_id: DawThemeId,
    viewport_w: f32,
    viewport_h: f32,
) -> CompareRenderStats {
    let (cmds, rendered_regions, rendered_snapshots) =
        build_compare_commands(vm, theme_id, viewport_w, viewport_h);
    CompareRenderStats {
        primitive_count: cmds.len(),
        rendered_regions,
        rendered_snapshots,
        theme_id,
    }
}
