use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::notation_toolbox_ui::copy::{
    COPY_HOVER_HINT_DEFAULT, COPY_SECTION_SYMBOL_PALETTE, COPY_SYM_A_TEMPO_DESC,
    COPY_SYM_A_TEMPO_NAME, COPY_SYM_ACCEL_DESC, COPY_SYM_ACCEL_NAME, COPY_SYM_ACCENT_DESC,
    COPY_SYM_ACCENT_NAME, COPY_SYM_CANTABILE_DESC, COPY_SYM_CANTABILE_NAME, COPY_SYM_CODA_DESC,
    COPY_SYM_CODA_NAME, COPY_SYM_CRESC_DESC, COPY_SYM_CRESC_NAME, COPY_SYM_DC_DESC,
    COPY_SYM_DC_NAME, COPY_SYM_DIM_DESC, COPY_SYM_DIM_NAME, COPY_SYM_DS_DESC, COPY_SYM_DS_NAME,
    COPY_SYM_F_DESC, COPY_SYM_F_NAME, COPY_SYM_FERMATA_DESC, COPY_SYM_FERMATA_NAME,
    COPY_SYM_FF_DESC, COPY_SYM_FF_NAME, COPY_SYM_MAESTOSO_DESC, COPY_SYM_MAESTOSO_NAME,
    COPY_SYM_MF_DESC, COPY_SYM_MF_NAME, COPY_SYM_MORENDO_DESC, COPY_SYM_MORENDO_NAME,
    COPY_SYM_MP_DESC, COPY_SYM_MP_NAME, COPY_SYM_P_DESC, COPY_SYM_P_NAME, COPY_SYM_PP_DESC,
    COPY_SYM_PP_NAME, COPY_SYM_REPEAT_END_DESC, COPY_SYM_REPEAT_END_NAME,
    COPY_SYM_REPEAT_START_DESC, COPY_SYM_REPEAT_START_NAME, COPY_SYM_RIT_DESC, COPY_SYM_RIT_NAME,
    COPY_SYM_STACCATO_DESC, COPY_SYM_STACCATO_NAME, COPY_SYM_TENUTO_DESC, COPY_SYM_TENUTO_NAME,
    COPY_SYM_VIVACE_DESC, COPY_SYM_VIVACE_NAME, COPY_SYM_VOLTA_1_DESC, COPY_SYM_VOLTA_1_NAME,
    COPY_SYM_VOLTA_2_DESC, COPY_SYM_VOLTA_2_NAME,
};
use crate::views::notation_toolbox_ui::state::{NotationToolboxState, SymbolCategory, SymbolId};
use crate::views::notation_toolbox_ui::theme_map::NotationToolboxPalette;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SymbolEntry {
    pub id: SymbolId,
    pub category: SymbolCategory,
    pub glyph_label: &'static str,
    pub display_name: &'static str,
    pub hover_explanation: &'static str,
}

pub const SYMBOL_CATALOG: &[SymbolEntry] = &[
    SymbolEntry {
        id: SymbolId::DynamicPp,
        category: SymbolCategory::DynamicsAndArticulation,
        glyph_label: "pp",
        display_name: COPY_SYM_PP_NAME,
        hover_explanation: COPY_SYM_PP_DESC,
    },
    SymbolEntry {
        id: SymbolId::DynamicP,
        category: SymbolCategory::DynamicsAndArticulation,
        glyph_label: "p",
        display_name: COPY_SYM_P_NAME,
        hover_explanation: COPY_SYM_P_DESC,
    },
    SymbolEntry {
        id: SymbolId::DynamicMp,
        category: SymbolCategory::DynamicsAndArticulation,
        glyph_label: "mp",
        display_name: COPY_SYM_MP_NAME,
        hover_explanation: COPY_SYM_MP_DESC,
    },
    SymbolEntry {
        id: SymbolId::DynamicMf,
        category: SymbolCategory::DynamicsAndArticulation,
        glyph_label: "mf",
        display_name: COPY_SYM_MF_NAME,
        hover_explanation: COPY_SYM_MF_DESC,
    },
    SymbolEntry {
        id: SymbolId::DynamicF,
        category: SymbolCategory::DynamicsAndArticulation,
        glyph_label: "f",
        display_name: COPY_SYM_F_NAME,
        hover_explanation: COPY_SYM_F_DESC,
    },
    SymbolEntry {
        id: SymbolId::DynamicFf,
        category: SymbolCategory::DynamicsAndArticulation,
        glyph_label: "ff",
        display_name: COPY_SYM_FF_NAME,
        hover_explanation: COPY_SYM_FF_DESC,
    },
    SymbolEntry {
        id: SymbolId::Crescendo,
        category: SymbolCategory::DynamicsAndArticulation,
        glyph_label: "<",
        display_name: COPY_SYM_CRESC_NAME,
        hover_explanation: COPY_SYM_CRESC_DESC,
    },
    SymbolEntry {
        id: SymbolId::Diminuendo,
        category: SymbolCategory::DynamicsAndArticulation,
        glyph_label: ">",
        display_name: COPY_SYM_DIM_NAME,
        hover_explanation: COPY_SYM_DIM_DESC,
    },
    SymbolEntry {
        id: SymbolId::Accent,
        category: SymbolCategory::DynamicsAndArticulation,
        glyph_label: ">",
        display_name: COPY_SYM_ACCENT_NAME,
        hover_explanation: COPY_SYM_ACCENT_DESC,
    },
    SymbolEntry {
        id: SymbolId::Staccato,
        category: SymbolCategory::DynamicsAndArticulation,
        glyph_label: "•",
        display_name: COPY_SYM_STACCATO_NAME,
        hover_explanation: COPY_SYM_STACCATO_DESC,
    },
    SymbolEntry {
        id: SymbolId::Tenuto,
        category: SymbolCategory::DynamicsAndArticulation,
        glyph_label: "—",
        display_name: COPY_SYM_TENUTO_NAME,
        hover_explanation: COPY_SYM_TENUTO_DESC,
    },
    SymbolEntry {
        id: SymbolId::Fermata,
        category: SymbolCategory::DynamicsAndArticulation,
        glyph_label: "𝄐",
        display_name: COPY_SYM_FERMATA_NAME,
        hover_explanation: COPY_SYM_FERMATA_DESC,
    },
    SymbolEntry {
        id: SymbolId::Cantabile,
        category: SymbolCategory::ExpressionTerms,
        glyph_label: "如歌",
        display_name: COPY_SYM_CANTABILE_NAME,
        hover_explanation: COPY_SYM_CANTABILE_DESC,
    },
    SymbolEntry {
        id: SymbolId::Ritardando,
        category: SymbolCategory::ExpressionTerms,
        glyph_label: "rit.",
        display_name: COPY_SYM_RIT_NAME,
        hover_explanation: COPY_SYM_RIT_DESC,
    },
    SymbolEntry {
        id: SymbolId::Accelerando,
        category: SymbolCategory::ExpressionTerms,
        glyph_label: "accel.",
        display_name: COPY_SYM_ACCEL_NAME,
        hover_explanation: COPY_SYM_ACCEL_DESC,
    },
    SymbolEntry {
        id: SymbolId::ATempo,
        category: SymbolCategory::ExpressionTerms,
        glyph_label: "原速",
        display_name: COPY_SYM_A_TEMPO_NAME,
        hover_explanation: COPY_SYM_A_TEMPO_DESC,
    },
    SymbolEntry {
        id: SymbolId::Morendo,
        category: SymbolCategory::ExpressionTerms,
        glyph_label: "渐隐",
        display_name: COPY_SYM_MORENDO_NAME,
        hover_explanation: COPY_SYM_MORENDO_DESC,
    },
    SymbolEntry {
        id: SymbolId::Maestoso,
        category: SymbolCategory::ExpressionTerms,
        glyph_label: "庄严",
        display_name: COPY_SYM_MAESTOSO_NAME,
        hover_explanation: COPY_SYM_MAESTOSO_DESC,
    },
    SymbolEntry {
        id: SymbolId::Vivace,
        category: SymbolCategory::ExpressionTerms,
        glyph_label: "活泼",
        display_name: COPY_SYM_VIVACE_NAME,
        hover_explanation: COPY_SYM_VIVACE_DESC,
    },
    SymbolEntry {
        id: SymbolId::RepeatStart,
        category: SymbolCategory::RepeatsAndStructure,
        glyph_label: "||:",
        display_name: COPY_SYM_REPEAT_START_NAME,
        hover_explanation: COPY_SYM_REPEAT_START_DESC,
    },
    SymbolEntry {
        id: SymbolId::RepeatEnd,
        category: SymbolCategory::RepeatsAndStructure,
        glyph_label: ":||",
        display_name: COPY_SYM_REPEAT_END_NAME,
        hover_explanation: COPY_SYM_REPEAT_END_DESC,
    },
    SymbolEntry {
        id: SymbolId::VoltaFirst,
        category: SymbolCategory::RepeatsAndStructure,
        glyph_label: "1.",
        display_name: COPY_SYM_VOLTA_1_NAME,
        hover_explanation: COPY_SYM_VOLTA_1_DESC,
    },
    SymbolEntry {
        id: SymbolId::VoltaSecond,
        category: SymbolCategory::RepeatsAndStructure,
        glyph_label: "2.",
        display_name: COPY_SYM_VOLTA_2_NAME,
        hover_explanation: COPY_SYM_VOLTA_2_DESC,
    },
    SymbolEntry {
        id: SymbolId::DaCapo,
        category: SymbolCategory::RepeatsAndStructure,
        glyph_label: "D.C.",
        display_name: COPY_SYM_DC_NAME,
        hover_explanation: COPY_SYM_DC_DESC,
    },
    SymbolEntry {
        id: SymbolId::DalSegno,
        category: SymbolCategory::RepeatsAndStructure,
        glyph_label: "D.S.",
        display_name: COPY_SYM_DS_NAME,
        hover_explanation: COPY_SYM_DS_DESC,
    },
    SymbolEntry {
        id: SymbolId::Coda,
        category: SymbolCategory::RepeatsAndStructure,
        glyph_label: "Coda",
        display_name: COPY_SYM_CODA_NAME,
        hover_explanation: COPY_SYM_CODA_DESC,
    },
];

#[must_use]
pub fn symbols_in_category(category: SymbolCategory) -> Vec<&'static SymbolEntry> {
    SYMBOL_CATALOG
        .iter()
        .filter(|entry| entry.category == category)
        .collect()
}

#[must_use]
pub fn lookup_symbol(id: SymbolId) -> Option<&'static SymbolEntry> {
    SYMBOL_CATALOG.iter().find(|entry| entry.id == id)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SymbolHitTarget {
    pub symbol_id: SymbolId,
    pub rect: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SymbolTabHitTarget {
    pub category: SymbolCategory,
    pub rect: Rect,
}

#[derive(Debug, Clone, Default)]
pub struct SymbolPaletteLayout {
    pub tabs: Vec<SymbolTabHitTarget>,
    pub cells: Vec<SymbolHitTarget>,
}

#[must_use]
pub fn compute_symbol_palette_layout(
    category: SymbolCategory,
    bounds: Rect,
) -> SymbolPaletteLayout {
    let mut layout = SymbolPaletteLayout::default();
    let pad = 10.0;
    let inner_x = bounds.origin.x + pad;
    let inner_w = (bounds.size.x - pad * 2.0).max(120.0);

    let tab_y = bounds.origin.y + 28.0;
    let tab_h = 24.0;
    let tab_gap = 6.0;
    let tab_w = ((inner_w - tab_gap * 2.0) / 3.0).max(36.0);
    for (idx, tab_cat) in SymbolCategory::ALL.into_iter().enumerate() {
        let tx = inner_x + idx as f32 * (tab_w + tab_gap);
        layout.tabs.push(SymbolTabHitTarget {
            category: tab_cat,
            rect: Rect::new(tx, tab_y, tab_w, tab_h),
        });
    }

    let entries = symbols_in_category(category);
    let cols: usize = if inner_w >= 320.0 { 4 } else { 3 };
    let grid_y = tab_y + tab_h + 10.0;
    let tooltip_h = 28.0;
    let grid_h = (bounds.size.y - (grid_y - bounds.origin.y) - tooltip_h - pad).max(60.0);
    let rows = entries.len().div_ceil(cols).max(1);
    let gap = 6.0;
    let cell_w = ((inner_w - gap * (cols.saturating_sub(1)) as f32) / cols as f32).max(40.0);
    let cell_h = ((grid_h - gap * (rows.saturating_sub(1)) as f32) / rows as f32).clamp(28.0, 46.0);

    for (idx, entry) in entries.iter().enumerate() {
        let row = idx / cols;
        let col = idx % cols;
        let cx = inner_x + col as f32 * (cell_w + gap);
        let cy = grid_y + row as f32 * (cell_h + gap);
        layout.cells.push(SymbolHitTarget {
            symbol_id: entry.id,
            rect: Rect::new(cx, cy, cell_w, cell_h),
        });
    }

    layout
}

pub fn render_symbol_palette(
    state: &NotationToolboxState,
    palette: &NotationToolboxPalette,
    bounds: Rect,
    cmds: &mut Vec<Draw2dCommand>,
) -> SymbolPaletteLayout {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bounds,
        radii: [8.0; 4],
        fill: NotationToolboxPalette::draw2d(palette.card_bg),
        stroke: NotationToolboxPalette::draw2d(palette.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            bounds.origin.x + 10.0,
            bounds.origin.y + 7.0,
            (bounds.size.x - 20.0).max(60.0),
            16.0,
        ),
        COPY_SECTION_SYMBOL_PALETTE,
        12.0,
        NotationToolboxPalette::draw2d(palette.text_primary),
    ));

    let layout = compute_symbol_palette_layout(state.active_symbol_category, bounds);

    for tab in &layout.tabs {
        let is_active = tab.category == state.active_symbol_category;
        let (fill, stroke, text_color) = if is_active {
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
            rect: tab.rect,
            radii: [5.0; 4],
            fill: NotationToolboxPalette::draw2d(fill),
            stroke: NotationToolboxPalette::draw2d(stroke),
            stroke_width: if is_active { 1.5 } else { 1.0 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                tab.rect.origin.x + 6.0,
                tab.rect.origin.y + 4.0,
                (tab.rect.size.x - 12.0).max(20.0),
                16.0,
            ),
            tab.category.label_zh(),
            10.5,
            NotationToolboxPalette::draw2d(text_color),
        ));
    }

    for cell in &layout.cells {
        let Some(entry) = lookup_symbol(cell.symbol_id) else {
            continue;
        };
        let is_selected = state.selected_symbol_id == Some(cell.symbol_id);
        let is_hovered = state.hovered_symbol_id == Some(cell.symbol_id);
        let (fill, stroke, title_color, sub_color) = if is_selected {
            (
                palette.selection_fill,
                palette.selection_border,
                palette.text_primary,
                palette.text_secondary,
            )
        } else if is_hovered {
            (
                palette.accent_soft,
                palette.focus_ring,
                palette.text_primary,
                palette.text_secondary,
            )
        } else {
            (
                palette.overlay_bg,
                palette.control_border,
                palette.text_primary,
                palette.text_secondary,
            )
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: cell.rect,
            radii: [6.0; 4],
            fill: NotationToolboxPalette::draw2d(fill),
            stroke: NotationToolboxPalette::draw2d(stroke),
            stroke_width: if is_selected || is_hovered { 1.5 } else { 1.0 },
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(
                cell.rect.origin.x + 6.0,
                cell.rect.origin.y + 4.0,
                (cell.rect.size.x - 12.0).max(24.0),
                15.0,
            ),
            entry.glyph_label,
            11.5,
            NotationToolboxPalette::draw2d(title_color),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                cell.rect.origin.x + 6.0,
                cell.rect.origin.y + (cell.rect.size.y * 0.5).max(16.0),
                (cell.rect.size.x - 12.0).max(24.0),
                14.0,
            ),
            entry.display_name,
            9.5,
            NotationToolboxPalette::draw2d(sub_color),
        ));
    }

    let tooltip_rect = Rect::new(
        bounds.origin.x + 10.0,
        bounds.origin.y + bounds.size.y - 30.0,
        (bounds.size.x - 20.0).max(80.0),
        22.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: tooltip_rect,
        radii: [4.0; 4],
        fill: NotationToolboxPalette::draw2d(palette.panel_bg),
        stroke: NotationToolboxPalette::draw2d(palette.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let explanation = state
        .hovered_symbol_entry()
        .map_or(COPY_HOVER_HINT_DEFAULT, |e| e.hover_explanation);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            tooltip_rect.origin.x + 8.0,
            tooltip_rect.origin.y + 4.0,
            (tooltip_rect.size.x - 16.0).max(40.0),
            14.0,
        ),
        explanation,
        10.0,
        NotationToolboxPalette::draw2d(palette.text_secondary),
    ));

    layout
}
