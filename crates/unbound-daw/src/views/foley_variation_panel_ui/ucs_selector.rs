use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::foley_variation_panel_ui::copy::{
    COPY_CONSISTENCY_LABEL, COPY_EXPORT_BTN, COPY_LOUDNESS_SPREAD_LABEL, COPY_SECTION_UCS_SELECTOR,
    COPY_TRUE_PEAK_LABEL, COPY_UCS_BATCH_COUNT_LABEL, COPY_UCS_CAT_LABEL, COPY_UCS_FILENAME_LABEL,
    COPY_UCS_PRESETS, format_batch_count_label, format_spread_readout, format_true_peak_readout,
};
use crate::views::foley_variation_panel_ui::state::{
    BATCH_COUNT_OPTIONS, FoleyVariationPanelAction, FoleyVariationPanelState,
};
use crate::views::foley_variation_panel_ui::theme_bridge::FoleyVariationColors;

pub const MAX_UCS_SELECTOR_PRIMITIVES: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UcsSelectorLayoutMetrics {
    pub width: f32,
    pub height: f32,
    pub header_y: f32,
    pub pills_y: f32,
    pub pill_h: f32,
    pub preview_y: f32,
    pub preview_h: f32,
    pub footer_y: f32,
    pub footer_h: f32,
}

impl UcsSelectorLayoutMetrics {
    #[must_use]
    pub fn new(width: f32, height: f32) -> Self {
        let w = width.max(280.0);
        let h = height.max(132.0);
        let pad = 10.0;
        let header_y = pad;
        let pills_y = header_y + 20.0;
        let pill_h = 22.0;
        let preview_y = pills_y + pill_h + 8.0;
        let preview_h = 34.0;
        let footer_y = preview_y + preview_h + 8.0;
        let footer_h = (h - footer_y - pad).max(26.0);
        Self {
            width: w,
            height: h,
            header_y,
            pills_y,
            pill_h,
            preview_y,
            preview_h,
            footer_y,
            footer_h,
        }
    }

    #[must_use]
    pub fn category_pill_rect(&self, index: usize) -> Rect {
        let pad = 10.0;
        let gap = 6.0;
        let count = COPY_UCS_PRESETS.len() as f32;
        let pw = ((self.width - pad * 2.0 - gap * (count - 1.0)) / count).max(36.0);
        let x = pad + (index as f32) * (pw + gap);
        Rect::new(x, self.pills_y, pw, self.pill_h)
    }

    #[must_use]
    pub fn batch_count_rect(&self, index: usize) -> Rect {
        let pad = 10.0;
        let gap = 5.0;
        let bw = 54.0_f32
            .min((self.width * 0.36 - gap * 2.0) / 3.0)
            .max(40.0);
        let x = pad + 88.0 + (index.min(2) as f32) * (bw + gap);
        Rect::new(x, self.footer_y + 2.0, bw, (self.footer_h - 4.0).max(22.0))
    }

    #[must_use]
    pub fn export_button_rect(&self) -> Rect {
        let bw = 102.0_f32.min(self.width * 0.28).max(76.0);
        Rect::new(
            self.width - bw - 10.0,
            self.footer_y + 2.0,
            bw,
            (self.footer_h - 4.0).max(22.0),
        )
    }
}

fn contains_point(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}

#[must_use]
pub fn build_ucs_selector_draw_commands(
    state: &FoleyVariationPanelState,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let metrics = UcsSelectorLayoutMetrics::new(width, height);
    let colors = FoleyVariationColors::for_theme(state.theme_id);
    let mut cmds = Vec::with_capacity(32);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, metrics.width, metrics.height),
        radii: [8.0; 4],
        fill: FoleyVariationColors::draw2d(colors.card_bg),
        stroke: FoleyVariationColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(10.0, metrics.header_y, metrics.width - 20.0, 16.0),
        format!(
            "{COPY_SECTION_UCS_SELECTOR} · {COPY_UCS_CAT_LABEL}：{}（{}）",
            state.ucs_category_label_zh, state.ucs_cat_id
        ),
        11.0,
        FoleyVariationColors::draw2d(colors.text_primary),
    ));

    for (idx, (cat_id, label_zh)) in COPY_UCS_PRESETS.iter().enumerate() {
        let rect = metrics.category_pill_rect(idx);
        let active = state.ucs_cat_id == *cat_id;
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [5.0; 4],
            fill: FoleyVariationColors::draw2d(if active {
                colors.accent_primary
            } else {
                colors.panel_bg
            }),
            stroke: FoleyVariationColors::draw2d(if active {
                colors.focus_ring
            } else {
                colors.control_border
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 4.0,
                rect.origin.y + 4.0,
                rect.size.x - 8.0,
                14.0,
            ),
            *label_zh,
            9.5,
            FoleyVariationColors::draw2d(if active {
                colors.text_on_accent
            } else {
                colors.text_primary
            }),
        ));
    }

    let preview_rect = Rect::new(
        10.0,
        metrics.preview_y,
        metrics.width - 20.0,
        metrics.preview_h,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: preview_rect,
        radii: [6.0; 4],
        fill: FoleyVariationColors::draw2d(colors.lcd_bg),
        stroke: FoleyVariationColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            preview_rect.origin.x + 8.0,
            preview_rect.origin.y + 4.0,
            preview_rect.size.x - 16.0,
            12.0,
        ),
        COPY_UCS_FILENAME_LABEL,
        8.5,
        FoleyVariationColors::draw2d(colors.lcd_label),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            preview_rect.origin.x + 8.0,
            preview_rect.origin.y + 17.0,
            preview_rect.size.x - 16.0,
            14.0,
        ),
        state.full_filename_preview.as_str(),
        10.0,
        FoleyVariationColors::draw2d(colors.lcd_digits),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(10.0, metrics.footer_y + 6.0, 84.0, 14.0),
        COPY_UCS_BATCH_COUNT_LABEL,
        9.0,
        FoleyVariationColors::draw2d(colors.text_secondary),
    ));

    let active_count = state.normalized_batch_count();
    for (idx, count) in BATCH_COUNT_OPTIONS.into_iter().enumerate() {
        let rect = metrics.batch_count_rect(idx);
        let active = active_count == count;
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [4.0; 4],
            fill: FoleyVariationColors::draw2d(if active {
                colors.accent_selection_fill
            } else {
                colors.panel_bg
            }),
            stroke: FoleyVariationColors::draw2d(if active {
                colors.accent_selection_border
            } else {
                colors.control_border
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 4.0,
                rect.origin.y + 4.0,
                rect.size.x - 8.0,
                14.0,
            ),
            format_batch_count_label(count),
            9.0,
            FoleyVariationColors::draw2d(if active {
                colors.accent_primary
            } else {
                colors.text_primary
            }),
        ));
    }

    let stats_x = metrics.batch_count_rect(2).origin.x + metrics.batch_count_rect(2).size.x + 12.0;
    let export_rect = metrics.export_button_rect();
    if export_rect.origin.x > stats_x + 40.0 {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                stats_x,
                metrics.footer_y + 6.0,
                export_rect.origin.x - stats_x - 8.0,
                14.0,
            ),
            format!(
                "{COPY_CONSISTENCY_LABEL} · {COPY_LOUDNESS_SPREAD_LABEL} {} · {COPY_TRUE_PEAK_LABEL} {}",
                format_spread_readout(state.lufs_spread_lu),
                format_true_peak_readout(state.max_true_peak_dbtp)
            ),
            8.5,
            FoleyVariationColors::draw2d(colors.text_secondary),
        ));
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: export_rect,
        radii: [5.0; 4],
        fill: FoleyVariationColors::draw2d(colors.accent_primary),
        stroke: FoleyVariationColors::draw2d(colors.focus_ring),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            export_rect.origin.x + 6.0,
            export_rect.origin.y + 4.0,
            export_rect.size.x - 12.0,
            14.0,
        ),
        COPY_EXPORT_BTN,
        9.5,
        FoleyVariationColors::draw2d(colors.text_on_accent),
    ));

    cmds
}

#[must_use]
pub fn hit_test_ucs_selector(
    _state: &FoleyVariationPanelState,
    width: f32,
    height: f32,
    pointer_x: f32,
    pointer_y: f32,
) -> Option<FoleyVariationPanelAction> {
    let metrics = UcsSelectorLayoutMetrics::new(width, height);
    for (idx, (cat_id, _)) in COPY_UCS_PRESETS.iter().enumerate() {
        if contains_point(metrics.category_pill_rect(idx), pointer_x, pointer_y) {
            return Some(FoleyVariationPanelAction::SelectUcsCategory(
                (*cat_id).to_string(),
            ));
        }
    }
    for (idx, count) in BATCH_COUNT_OPTIONS.into_iter().enumerate() {
        if contains_point(metrics.batch_count_rect(idx), pointer_x, pointer_y) {
            return Some(FoleyVariationPanelAction::SelectBatchCount(count));
        }
    }
    if contains_point(metrics.export_button_rect(), pointer_x, pointer_y) {
        return Some(FoleyVariationPanelAction::TriggerBatchRenderExport);
    }
    None
}
