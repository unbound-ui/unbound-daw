mod compliance_summary;
mod copy;
mod ledger_table;
mod state;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use state::{
    LEDGER_VISIBLE_ROWS, LedgerRowSnapshot, LedgerSeverityFilter, PdLedgerAction,
    PdLedgerViewState, W4_W5_COMBINED_BUDGET, W5_MAX_PRIMITIVES, apply_ledger_action,
    filtered_rows, sample_ledger_state, visible_rows,
};

use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::Rect;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{AlignX, AlignY, Draw2dColor, Draw2dCommand, ElideMode};

pub(crate) struct LedgerThemeStyle {
    pub(crate) stroke_base: f32,
    pub(crate) stroke_strong: f32,
    pub(crate) theme_label: &'static str,
    pub(crate) is_hc: bool,
    pub(crate) canvas_bg: Draw2dColor,
    pub(crate) panel_bg: Draw2dColor,
    pub(crate) card_bg: Draw2dColor,
    pub(crate) header_bg: Draw2dColor,
    pub(crate) border_subtle: Draw2dColor,
    pub(crate) border_strong: Draw2dColor,
    pub(crate) divider: Draw2dColor,
    pub(crate) text_primary: Draw2dColor,
    pub(crate) text_secondary: Draw2dColor,
    pub(crate) text_on_primary: Draw2dColor,
    pub(crate) primary: Draw2dColor,
    pub(crate) primary_soft: Draw2dColor,
    pub(crate) selection: Draw2dColor,
    pub(crate) success: Draw2dColor,
    pub(crate) success_soft: Draw2dColor,
    pub(crate) warning: Draw2dColor,
    pub(crate) warning_soft: Draw2dColor,
    pub(crate) error: Draw2dColor,
    pub(crate) none: Draw2dColor,
}

pub(crate) fn resolve_theme_style(theme_id: DawThemeId) -> LedgerThemeStyle {
    let tokens = StudioThemeTokens::for_theme(theme_id);
    let is_hc = tokens.id.is_high_contrast();
    let (stroke_base, stroke_strong, theme_label) = match tokens.id {
        DawThemeId::Dark => (1.0, 1.75, copy::COPY_THEME_DARK),
        DawThemeId::Light => (1.0, 1.75, copy::COPY_THEME_LIGHT),
        DawThemeId::WarmAnalog => (1.1, 1.85, copy::COPY_THEME_WARM),
        DawThemeId::HighContrast => (1.75, 2.5, copy::COPY_THEME_HC),
    };
    let border_subtle = if is_hc {
        Draw2dColor::Token(Token::OUTLINE_STRONG)
    } else {
        Draw2dColor::Token(Token::OUTLINE)
    };
    LedgerThemeStyle {
        stroke_base,
        stroke_strong,
        theme_label,
        is_hc,
        canvas_bg: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        panel_bg: Draw2dColor::Token(Token::SURFACE),
        card_bg: Draw2dColor::Token(Token::SURFACE_RAISED),
        header_bg: Draw2dColor::Token(Token::HEADER_BG),
        border_subtle,
        border_strong: Draw2dColor::Token(Token::OUTLINE_STRONG),
        divider: Draw2dColor::Token(Token::DIVIDER),
        text_primary: Draw2dColor::Token(Token::ON_SURFACE),
        text_secondary: Draw2dColor::Token(Token::SECONDARY),
        text_on_primary: Draw2dColor::Token(Token::ON_PRIMARY),
        primary: Draw2dColor::Token(Token::PRIMARY),
        primary_soft: Draw2dColor::Token(Token::PRIMARY_SOFT),
        selection: Draw2dColor::Token(Token::SELECTION),
        success: Draw2dColor::Token(Token::SUCCESS),
        success_soft: Draw2dColor::Token(Token::SUCCESS_SOFT),
        warning: Draw2dColor::Token(Token::WARNING),
        warning_soft: Draw2dColor::Token(Token::WARNING_SOFT),
        error: Draw2dColor::Token(Token::ERROR),
        none: Draw2dColor::Token(Token::NONE),
    }
}

pub(crate) fn push_text(
    cmds: &mut Vec<Draw2dCommand>,
    bounds: Rect,
    text: String,
    font_size: f32,
    color: Draw2dColor,
    weight: u16,
    align_x: AlignX,
) {
    cmds.push(Draw2dCommand::Text {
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
    });
}

pub fn build_pd_ledger_commands(
    state: &PdLedgerViewState,
    theme_id: DawThemeId,
    viewport: (f32, f32),
) -> Vec<Draw2dCommand> {
    let (width, height) = viewport;
    if !width.is_finite() || !height.is_finite() || width < 320.0 || height < 240.0 {
        return Vec::new();
    }

    let style = resolve_theme_style(theme_id);
    let mut cmds = Vec::with_capacity(280);

    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, width, height),
        fill: style.canvas_bg,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let pad = 16.0;
    let content_w = (width - pad * 2.0).max(200.0);

    let header_rect = Rect::new(pad, 14.0, content_w, 58.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: header_rect,
        radii: [8.0; 4],
        fill: style.panel_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });

    let title_text = if state.standard_title_zh.trim().is_empty() {
        String::from(copy::COPY_VIEW_TITLE)
    } else {
        state.standard_title_zh.clone()
    };
    push_text(
        &mut cmds,
        Rect::new(pad + 16.0, 20.0, (content_w - 300.0).max(120.0), 26.0),
        title_text,
        18.0,
        style.text_primary,
        600,
        AlignX::Left,
    );
    push_text(
        &mut cmds,
        Rect::new(pad + 16.0, 45.0, (content_w - 300.0).max(120.0), 20.0),
        String::from(copy::COPY_VIEW_SUBTITLE),
        12.0,
        style.text_secondary,
        400,
        AlignX::Left,
    );

    let theme_pill_w = 88.0;
    let export_btn_w = 128.0;
    let export_rect = Rect::new(
        pad + content_w - export_btn_w - 14.0,
        27.0,
        export_btn_w,
        32.0,
    );
    let theme_rect = Rect::new(
        export_rect.origin.x - theme_pill_w - 10.0,
        27.0,
        theme_pill_w,
        32.0,
    );

    cmds.push(Draw2dCommand::RoundedRect {
        rect: theme_rect,
        radii: [6.0; 4],
        fill: style.card_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
    push_text(
        &mut cmds,
        theme_rect,
        String::from(style.theme_label),
        12.0,
        style.text_secondary,
        500,
        AlignX::Center,
    );

    cmds.push(Draw2dCommand::RoundedRect {
        rect: export_rect,
        radii: [6.0; 4],
        fill: style.primary,
        stroke: if style.is_hc {
            style.border_strong
        } else {
            style.none
        },
        stroke_width: if style.is_hc {
            style.stroke_strong
        } else {
            0.0
        },
        opacity: 1.0,
    });
    push_text(
        &mut cmds,
        export_rect,
        String::from(copy::COPY_BTN_EXPORT),
        12.0,
        style.text_on_primary,
        600,
        AlignX::Center,
    );

    let summary_rects = compliance_summary::ComplianceSummaryRects {
        kpi_area: Rect::new(pad, 84.0, content_w, 92.0),
        toolbar_area: Rect::new(pad, 188.0, content_w, 52.0),
    };
    compliance_summary::draw_compliance_summary(&mut cmds, state, &style, &summary_rects);

    let footer_h = 38.0;
    let table_y = 252.0;
    let table_h = (height - table_y - footer_h - 24.0).max(160.0);
    let table_rects = ledger_table::LedgerTableRects {
        area: Rect::new(pad, table_y, content_w, table_h),
    };
    ledger_table::draw_ledger_table(&mut cmds, state, &style, &table_rects);

    let footer_rect = Rect::new(pad, height - footer_h - 12.0, content_w, footer_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: footer_rect,
        radii: [6.0; 4],
        fill: style.panel_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });

    let selected_summary = match state.selected_entry_id {
        Some(id) => match state.rows.iter().find(|r| r.entry_id == id) {
            Some(row) => format!(
                "{}{}（{} · {}）",
                copy::COPY_FOOTER_SELECTED,
                row.equipment_label_zh,
                row.bay_code_zh,
                row.severity_label_zh
            ),
            None => format!("{}{}", copy::COPY_FOOTER_SELECTED, copy::COPY_FOOTER_NONE),
        },
        None => format!("{}{}", copy::COPY_FOOTER_SELECTED, copy::COPY_FOOTER_NONE),
    };
    push_text(
        &mut cmds,
        Rect::new(
            footer_rect.origin.x + 14.0,
            footer_rect.origin.y,
            (content_w * 0.48).max(160.0),
            footer_h,
        ),
        selected_summary,
        12.0,
        style.text_primary,
        500,
        AlignX::Left,
    );

    push_text(
        &mut cmds,
        Rect::new(
            footer_rect.origin.x + content_w * 0.48,
            footer_rect.origin.y,
            (content_w * 0.30).max(100.0),
            footer_h,
        ),
        String::from(copy::COPY_FOOTER_STANDARD),
        11.0,
        style.text_secondary,
        400,
        AlignX::Center,
    );

    let predicted_count = cmds.len() + 1;
    push_text(
        &mut cmds,
        Rect::new(
            footer_rect.origin.x + content_w - 170.0,
            footer_rect.origin.y,
            156.0,
            footer_h,
        ),
        format!(
            "{}{} / {}",
            copy::COPY_FOOTER_BUDGET,
            predicted_count,
            W5_MAX_PRIMITIVES
        ),
        11.0,
        style.text_secondary,
        500,
        AlignX::Right,
    );

    if cmds.len() > W5_MAX_PRIMITIVES {
        cmds.truncate(W5_MAX_PRIMITIVES);
    }

    cmds
}
