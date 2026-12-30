use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::notation_toolbox_ui::copy::{
    COPY_EXPORT_PRIMARY_BTN, COPY_SECTION_EXPORT_PREVIEW, format_export_stats, format_page_badge,
};
use crate::views::notation_toolbox_ui::state::{
    ExportPageSize, ExportTemplateKind, NotationToolboxState,
};
use crate::views::notation_toolbox_ui::theme_map::NotationToolboxPalette;

pub const MAX_VISIBLE_PAGE_THUMBNAILS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExportTemplateHitTarget {
    pub template: ExportTemplateKind,
    pub rect: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExportPaperHitTarget {
    pub page_size: ExportPageSize,
    pub rect: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExportPageHitTarget {
    pub page_number: u16,
    pub rect: Rect,
}

#[derive(Debug, Clone, Default)]
pub struct ExportPreviewBarLayout {
    pub scope_rect: Rect,
    pub template_targets: Vec<ExportTemplateHitTarget>,
    pub paper_targets: Vec<ExportPaperHitTarget>,
    pub page_targets: Vec<ExportPageHitTarget>,
    pub export_button_rect: Rect,
}

#[must_use]
pub fn compute_export_preview_layout(
    state: &NotationToolboxState,
    bounds: Rect,
) -> ExportPreviewBarLayout {
    let mut layout = ExportPreviewBarLayout::default();
    let pad = 10.0;
    let inner_x = bounds.origin.x + pad;
    let inner_w = (bounds.size.x - pad * 2.0).max(200.0);

    let ctrl_y = bounds.origin.y + 28.0;
    let ctrl_h = 22.0;
    let scope_w = (inner_w * 0.24).clamp(84.0, 140.0);
    layout.scope_rect = Rect::new(inner_x, ctrl_y, scope_w, ctrl_h);

    let paper_btn_w = 50.0;
    let paper_gap = 4.0;
    let paper_total_w = paper_btn_w * 2.0 + paper_gap;
    let paper_start_x = inner_x + inner_w - paper_total_w;
    for (idx, ps) in ExportPageSize::ALL.into_iter().enumerate() {
        let px = paper_start_x + idx as f32 * (paper_btn_w + paper_gap);
        layout.paper_targets.push(ExportPaperHitTarget {
            page_size: ps,
            rect: Rect::new(px, ctrl_y, paper_btn_w, ctrl_h),
        });
    }

    let tpl_start_x = inner_x + scope_w + 8.0;
    let tpl_avail_w = (paper_start_x - tpl_start_x - 8.0).max(120.0);
    let tpl_gap = 4.0;
    let tpl_w = ((tpl_avail_w - tpl_gap * 3.0) / 4.0).max(28.0);
    for (idx, tpl) in ExportTemplateKind::ALL.into_iter().enumerate() {
        let tx = tpl_start_x + idx as f32 * (tpl_w + tpl_gap);
        layout.template_targets.push(ExportTemplateHitTarget {
            template: tpl,
            rect: Rect::new(tx, ctrl_y, tpl_w, ctrl_h),
        });
    }

    let strip_y = ctrl_y + ctrl_h + 10.0;
    let btn_w = 112.0;
    let btn_h = 30.0;
    layout.export_button_rect = Rect::new(
        inner_x + inner_w - btn_w,
        bounds.origin.y + bounds.size.y - btn_h - pad,
        btn_w,
        btn_h,
    );

    let thumb_area_w = (inner_w - btn_w - 12.0).max(120.0);
    let thumb_h = (bounds.size.y - (strip_y - bounds.origin.y) - 24.0).clamp(32.0, 56.0);
    let visible_count = state
        .export_preview
        .thumbnails
        .len()
        .clamp(1, MAX_VISIBLE_PAGE_THUMBNAILS);
    let thumb_gap = 6.0;
    let thumb_w = ((thumb_area_w - thumb_gap * (visible_count.saturating_sub(1)) as f32)
        / visible_count as f32)
        .clamp(24.0, 44.0);

    for (idx, thumb) in state
        .export_preview
        .thumbnails
        .iter()
        .take(MAX_VISIBLE_PAGE_THUMBNAILS)
        .enumerate()
    {
        let tx = inner_x + idx as f32 * (thumb_w + thumb_gap);
        layout.page_targets.push(ExportPageHitTarget {
            page_number: thumb.page_number,
            rect: Rect::new(tx, strip_y, thumb_w, thumb_h),
        });
    }

    layout
}

pub fn render_export_preview_bar(
    state: &NotationToolboxState,
    palette: &NotationToolboxPalette,
    bounds: Rect,
    cmds: &mut Vec<Draw2dCommand>,
) -> ExportPreviewBarLayout {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bounds,
        radii: [8.0; 4],
        fill: NotationToolboxPalette::draw2d(palette.card_bg),
        stroke: NotationToolboxPalette::draw2d(palette.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let header_stats = format_export_stats(
        state.export_preview.total_pages,
        state.export_preview.estimated_bytes,
        state.export_preview.consolidated_rest_measures,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(bounds.origin.x + 10.0, bounds.origin.y + 7.0, 130.0, 16.0),
        COPY_SECTION_EXPORT_PREVIEW,
        12.0,
        NotationToolboxPalette::draw2d(palette.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            bounds.origin.x + 144.0,
            bounds.origin.y + 8.0,
            (bounds.size.x - 154.0).max(80.0),
            14.0,
        ),
        header_stats,
        10.0,
        NotationToolboxPalette::draw2d(palette.text_secondary),
    ));

    let layout = compute_export_preview_layout(state, bounds);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.scope_rect,
        radii: [5.0; 4],
        fill: NotationToolboxPalette::draw2d(palette.overlay_bg),
        stroke: NotationToolboxPalette::draw2d(palette.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.scope_rect.origin.x + 6.0,
            layout.scope_rect.origin.y + 4.0,
            (layout.scope_rect.size.x - 12.0).max(20.0),
            14.0,
        ),
        state.export_config.scope.label_zh(),
        10.0,
        NotationToolboxPalette::draw2d(palette.text_primary),
    ));

    for target in &layout.template_targets {
        let active = target.template == state.export_config.template;
        let (fill, stroke, fg) = if active {
            (
                palette.selection_fill,
                palette.selection_border,
                palette.text_primary,
            )
        } else {
            (
                palette.overlay_bg,
                palette.control_border,
                palette.text_secondary,
            )
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: target.rect,
            radii: [4.0; 4],
            fill: NotationToolboxPalette::draw2d(fill),
            stroke: NotationToolboxPalette::draw2d(stroke),
            stroke_width: if active { 1.4 } else { 1.0 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                target.rect.origin.x + 4.0,
                target.rect.origin.y + 4.0,
                (target.rect.size.x - 8.0).max(16.0),
                14.0,
            ),
            target.template.label_zh(),
            9.5,
            NotationToolboxPalette::draw2d(fg),
        ));
    }

    for target in &layout.paper_targets {
        let active = target.page_size == state.export_config.page_size;
        let (fill, stroke, fg) = if active {
            (
                palette.accent_primary,
                palette.selection_border,
                palette.text_on_accent,
            )
        } else {
            (
                palette.overlay_bg,
                palette.control_border,
                palette.text_secondary,
            )
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: target.rect,
            radii: [4.0; 4],
            fill: NotationToolboxPalette::draw2d(fill),
            stroke: NotationToolboxPalette::draw2d(stroke),
            stroke_width: if active { 1.4 } else { 1.0 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                target.rect.origin.x + 6.0,
                target.rect.origin.y + 4.0,
                (target.rect.size.x - 12.0).max(16.0),
                14.0,
            ),
            target.page_size.short_code(),
            9.5,
            NotationToolboxPalette::draw2d(fg),
        ));
    }

    for target in &layout.page_targets {
        let active = target.page_number == state.export_preview.active_page;
        let (fill, stroke) = if active {
            (palette.preview_page_active_fill, palette.selection_border)
        } else {
            (palette.preview_page_fill, palette.preview_page_stroke)
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: target.rect,
            radii: [4.0; 4],
            fill: NotationToolboxPalette::draw2d(fill),
            stroke: NotationToolboxPalette::draw2d(stroke),
            stroke_width: if active { 1.5 } else { 1.0 },
            opacity: 1.0,
        });
        for line_idx in 0..3 {
            let ly = target.rect.origin.y + 8.0 + line_idx as f32 * 6.0;
            if ly < target.rect.origin.y + target.rect.size.y - 14.0 {
                cmds.push(Draw2dCommand::Line {
                    start: Vec2::new(target.rect.origin.x + 5.0, ly),
                    end: Vec2::new(target.rect.origin.x + target.rect.size.x - 5.0, ly),
                    color: NotationToolboxPalette::draw2d(palette.border_subtle),
                    width: 1.0,
                    opacity: 1.0,
                });
            }
        }
        cmds.push(Draw2dCommand::text(
            Rect::new(
                target.rect.origin.x + 4.0,
                target.rect.origin.y + target.rect.size.y - 14.0,
                (target.rect.size.x - 8.0).max(14.0),
                12.0,
            ),
            target.page_number.to_string(),
            9.0,
            NotationToolboxPalette::draw2d(palette.text_primary),
        ));
    }

    let badge_text = format_page_badge(
        state.export_preview.active_page,
        state.export_preview.total_pages,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            bounds.origin.x + 10.0,
            bounds.origin.y + bounds.size.y - 18.0,
            120.0,
            14.0,
        ),
        badge_text,
        9.5,
        NotationToolboxPalette::draw2d(palette.text_secondary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.export_button_rect,
        radii: [6.0; 4],
        fill: NotationToolboxPalette::draw2d(palette.accent_primary),
        stroke: NotationToolboxPalette::draw2d(palette.selection_border),
        stroke_width: 1.2,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.export_button_rect.origin.x + 12.0,
            layout.export_button_rect.origin.y + 8.0,
            (layout.export_button_rect.size.x - 24.0).max(40.0),
            16.0,
        ),
        COPY_EXPORT_PRIMARY_BTN,
        11.0,
        NotationToolboxPalette::draw2d(palette.text_on_accent),
    ));

    layout
}
