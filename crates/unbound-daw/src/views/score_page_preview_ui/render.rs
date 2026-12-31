use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::score_page_preview_ui::copy::{
    COPY_BINDING_GUTTER, COPY_EMPTY_HINT, COPY_EMPTY_PAGES, COPY_FOOTER_HINT, COPY_NEXT_PAGE,
    COPY_PREV_PAGE, COPY_TOGGLE_MARGINS, COPY_TOGGLE_MEASURES, COPY_VIEW_TITLE,
    format_active_measure_zh, format_budget_status_zh, format_measure_number_zh,
    format_page_indicator_zh,
};
use crate::views::score_page_preview_ui::state::{
    MAX_PREVIEW_DRAW2D_PRIMITIVES, MEASURES_PER_SYSTEM_DEFAULT, STAFF_LINES_PER_STAVE,
    STAVES_PER_SYSTEM_DEFAULT, SYSTEMS_PER_PAGE_DEFAULT, ScorePagePreviewAction,
    ScorePagePreviewLayout, ScorePagePreviewState, ScorePreviewDrawBudgetReport, ScorePreviewFrame,
    apply_preview_action,
};
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScorePagePreviewColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub toolbar_bg: Rgba8,
    pub page_bg: Rgba8,
    pub page_shadow: Rgba8,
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
    pub guide_margin: Rgba8,
    pub guide_gutter: Rgba8,
    pub staff_line: Rgba8,
    pub barline: Rgba8,
    pub note_ink: Rgba8,
    pub audition_highlight: Rgba8,
    pub audition_badge: Rgba8,
}

impl ScorePagePreviewColors {
    #[must_use]
    pub const fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        Self {
            theme_id: tokens.id,
            canvas_bg: tokens.surface.canvas,
            toolbar_bg: tokens.surface.panel,
            page_bg: tokens.surface.card,
            page_shadow: tokens.surface.overlay,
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
            guide_margin: tokens.timeline.grid_subdivision,
            guide_gutter: tokens.accent.soft,
            staff_line: tokens.timeline.grid_beat,
            barline: tokens.border.strong,
            note_ink: tokens.text.primary,
            audition_highlight: tokens.accent.selection_fill,
            audition_badge: tokens.status.success,
        }
    }

    #[must_use]
    pub const fn for_theme(theme_id: DawThemeId) -> Self {
        Self::from_tokens(StudioThemeTokens::for_theme(theme_id))
    }
}

#[must_use]
pub fn build_score_page_preview_frame(
    state: &ScorePagePreviewState,
    viewport: Rect,
    theme_id: DawThemeId,
) -> ScorePreviewFrame {
    let mut commands = Vec::with_capacity(256);
    let budget = render_score_page_preview(state, viewport, theme_id, &mut commands);
    let layout = ScorePagePreviewLayout::compute(viewport, state);
    ScorePreviewFrame {
        commands,
        budget,
        theme_id,
        layout,
    }
}

pub fn render_score_page_preview(
    state: &ScorePagePreviewState,
    viewport: Rect,
    theme_id: DawThemeId,
    cmds: &mut Vec<Draw2dCommand>,
) -> ScorePreviewDrawBudgetReport {
    let start_len = cmds.len();
    let tokens = StudioThemeTokens::for_theme(theme_id);
    let colors = ScorePagePreviewColors::from_tokens(tokens);
    let layout = ScorePagePreviewLayout::compute(viewport, state);

    push_background(cmds, &layout, &colors);
    push_toolbar(cmds, state, &layout, &colors);

    if state.has_pages() {
        push_page_sheet(cmds, state, &layout, &colors);
        if state.show_margin_guides {
            push_margin_guides(cmds, &layout, &colors);
        }
        push_score_systems(cmds, state, &layout, &colors);
    } else {
        push_empty_state(cmds, &layout, &colors);
    }

    let pre_footer_emitted = cmds.len().saturating_sub(start_len);
    let within_budget = pre_footer_emitted < MAX_PREVIEW_DRAW2D_PRIMITIVES;
    push_footer(
        cmds,
        &layout,
        &colors,
        pre_footer_emitted.saturating_add(3),
        within_budget,
    );

    let emitted = cmds.len().saturating_sub(start_len);
    if emitted > MAX_PREVIEW_DRAW2D_PRIMITIVES {
        cmds.truncate(start_len.saturating_add(MAX_PREVIEW_DRAW2D_PRIMITIVES));
        return ScorePreviewDrawBudgetReport {
            primitives_emitted: MAX_PREVIEW_DRAW2D_PRIMITIVES,
            within_budget: false,
        };
    }

    ScorePreviewDrawBudgetReport {
        primitives_emitted: emitted,
        within_budget: true,
    }
}

pub fn handle_preview_pointer_down(
    state: &mut ScorePagePreviewState,
    viewport: Rect,
    x: f32,
    y: f32,
) -> Option<ScorePagePreviewAction> {
    let layout = ScorePagePreviewLayout::compute(viewport, state);
    let action = if ScorePagePreviewLayout::contains_point(layout.prev_button_rect, x, y) {
        Some(ScorePagePreviewAction::PrevPage)
    } else if ScorePagePreviewLayout::contains_point(layout.next_button_rect, x, y) {
        Some(ScorePagePreviewAction::NextPage)
    } else if ScorePagePreviewLayout::contains_point(layout.zoom_button_rect, x, y) {
        Some(ScorePagePreviewAction::CycleZoom)
    } else if ScorePagePreviewLayout::contains_point(layout.margins_button_rect, x, y) {
        Some(ScorePagePreviewAction::ToggleMarginGuides)
    } else if ScorePagePreviewLayout::contains_point(layout.measures_button_rect, x, y) {
        Some(ScorePagePreviewAction::ToggleMeasureNumbers)
    } else {
        None
    };

    if let Some(act) = action {
        let _ = apply_preview_action(state, act);
    }
    action
}

fn push_background(
    cmds: &mut Vec<Draw2dCommand>,
    layout: &ScorePagePreviewLayout,
    colors: &ScorePagePreviewColors,
) {
    cmds.push(Draw2dCommand::Rect {
        rect: layout.viewport,
        fill: colors.canvas_bg.to_draw2d(),
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });
}

fn push_toolbar(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ScorePagePreviewState,
    layout: &ScorePagePreviewLayout,
    colors: &ScorePagePreviewColors,
) {
    cmds.push(Draw2dCommand::Rect {
        rect: layout.toolbar_rect,
        fill: colors.toolbar_bg.to_draw2d(),
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(
            layout.toolbar_rect.origin.x,
            layout.toolbar_rect.origin.y + layout.toolbar_rect.size.y,
        ),
        end: Vec2::new(
            layout.toolbar_rect.origin.x + layout.toolbar_rect.size.x,
            layout.toolbar_rect.origin.y + layout.toolbar_rect.size.y,
        ),
        color: colors.divider.to_draw2d(),
        width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.toolbar_rect.origin.x + 14.0,
            layout.toolbar_rect.origin.y + 11.0,
            132.0,
            22.0,
        ),
        COPY_VIEW_TITLE.to_string(),
        13.0,
        colors.text_primary.to_draw2d(),
    ));

    let page_text = format_page_indicator_zh(state.current_page_one_based(), state.total_pages);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.toolbar_rect.origin.x + 146.0,
            layout.toolbar_rect.origin.y + 12.0,
            96.0,
            20.0,
        ),
        page_text,
        11.5,
        colors.text_secondary.to_draw2d(),
    ));

    if let Some(measure) = state.active_measure {
        let badge_rect = Rect::new(
            layout.toolbar_rect.origin.x + 246.0,
            layout.toolbar_rect.origin.y + 10.0,
            138.0,
            24.0,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: badge_rect,
            radii: [4.0; 4],
            fill: colors.accent_soft.to_draw2d(),
            stroke: colors.audition_badge.to_draw2d(),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(badge_rect.origin.x + 8.0, badge_rect.origin.y + 4.0, 122.0, 16.0),
            format_active_measure_zh(measure),
            10.5,
            colors.text_primary.to_draw2d(),
        ));
    }

    let can_prev = state.has_pages() && state.current_page > 0;
    let can_next = state.has_pages() && state.current_page + 1 < state.total_pages;

    push_toolbar_button(
        cmds,
        layout.prev_button_rect,
        COPY_PREV_PAGE,
        false,
        can_prev,
        colors,
    );
    push_toolbar_button(
        cmds,
        layout.next_button_rect,
        COPY_NEXT_PAGE,
        false,
        can_next,
        colors,
    );
    push_toolbar_button(
        cmds,
        layout.zoom_button_rect,
        state.zoom_mode.label(),
        false,
        true,
        colors,
    );
    push_toolbar_button(
        cmds,
        layout.margins_button_rect,
        COPY_TOGGLE_MARGINS,
        state.show_margin_guides,
        true,
        colors,
    );
    push_toolbar_button(
        cmds,
        layout.measures_button_rect,
        COPY_TOGGLE_MEASURES,
        state.show_measure_numbers,
        true,
        colors,
    );
}

fn push_toolbar_button(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    active: bool,
    enabled: bool,
    colors: &ScorePagePreviewColors,
) {
    let (fill, stroke, text_col) = if !enabled {
        (
            Draw2dColor::Token(Token::NONE),
            colors.border_subtle.to_draw2d(),
            colors.text_disabled.to_draw2d(),
        )
    } else if active {
        (
            colors.selection_fill.to_draw2d(),
            colors.selection_border.to_draw2d(),
            colors.text_primary.to_draw2d(),
        )
    } else {
        (
            colors.page_bg.to_draw2d(),
            colors.control_border.to_draw2d(),
            colors.text_secondary.to_draw2d(),
        )
    };

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [4.0; 4],
        fill,
        stroke,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 6.0,
            rect.origin.y + 5.0,
            (rect.size.x - 12.0).max(16.0),
            16.0,
        ),
        label.to_string(),
        10.5,
        text_col,
    ));
}

fn push_empty_state(
    cmds: &mut Vec<Draw2dCommand>,
    layout: &ScorePagePreviewLayout,
    colors: &ScorePagePreviewColors,
) {
    let cx = layout.canvas_rect.origin.x + layout.canvas_rect.size.x * 0.5;
    let cy = layout.canvas_rect.origin.y + layout.canvas_rect.size.y * 0.5;
    let box_rect = Rect::new(cx - 150.0, cy - 42.0, 300.0, 84.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: box_rect,
        radii: [8.0; 4],
        fill: colors.toolbar_bg.to_draw2d(),
        stroke: colors.border_subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(box_rect.origin.x + 24.0, box_rect.origin.y + 18.0, 252.0, 22.0),
        COPY_EMPTY_PAGES.to_string(),
        14.0,
        colors.text_primary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(box_rect.origin.x + 24.0, box_rect.origin.y + 46.0, 252.0, 20.0),
        COPY_EMPTY_HINT.to_string(),
        11.0,
        colors.text_secondary.to_draw2d(),
    ));
}

fn push_page_sheet(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ScorePagePreviewState,
    layout: &ScorePagePreviewLayout,
    colors: &ScorePagePreviewColors,
) {
    let shadow_rect = Rect::new(
        layout.page_rect.origin.x + 4.0,
        layout.page_rect.origin.y + 6.0,
        layout.page_rect.size.x,
        layout.page_rect.size.y,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: shadow_rect,
        radii: [2.0; 4],
        fill: colors.page_shadow.to_draw2d(),
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 0.45,
    });
    cmds.push(Draw2dCommand::Rect {
        rect: layout.page_rect,
        fill: colors.page_bg.to_draw2d(),
        stroke: colors.border_strong.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let header_text = format_page_indicator_zh(state.current_page_one_based(), state.total_pages);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.printable_rect.origin.x,
            layout.page_rect.origin.y + 6.0,
            (layout.printable_rect.size.x).max(40.0),
            16.0,
        ),
        header_text,
        10.0,
        colors.text_secondary.to_draw2d(),
    ));
}

fn push_margin_guides(
    cmds: &mut Vec<Draw2dCommand>,
    layout: &ScorePagePreviewLayout,
    colors: &ScorePagePreviewColors,
) {
    cmds.push(Draw2dCommand::Rect {
        rect: layout.gutter_rect,
        fill: colors.guide_gutter.to_draw2d(),
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 0.35,
    });
    cmds.push(Draw2dCommand::Rect {
        rect: layout.printable_rect,
        fill: Draw2dColor::Token(Token::NONE),
        stroke: colors.guide_margin.to_draw2d(),
        stroke_width: 1.0,
        opacity: 0.85,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.gutter_rect.origin.x + 2.0,
            layout.printable_rect.origin.y + 4.0,
            44.0,
            14.0,
        ),
        COPY_BINDING_GUTTER.to_string(),
        8.5,
        colors.text_disabled.to_draw2d(),
    ));
}

fn push_score_systems(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ScorePagePreviewState,
    layout: &ScorePagePreviewLayout,
    colors: &ScorePagePreviewColors,
) {
    let area = layout.printable_rect;
    if area.size.x <= 12.0 || area.size.y <= 24.0 {
        return;
    }

    let system_gap = (area.size.y * 0.05).max(10.0);
    let total_gaps = system_gap * (SYSTEMS_PER_PAGE_DEFAULT.saturating_sub(1) as f32);
    let system_h = ((area.size.y - total_gaps) / SYSTEMS_PER_PAGE_DEFAULT as f32).max(20.0);
    let first_measure = state.first_measure_on_current_page();

    for sys_idx in 0..SYSTEMS_PER_PAGE_DEFAULT {
        let sys_y = area.origin.y + sys_idx as f32 * (system_h + system_gap);
        let sys_measure_start = first_measure
            .saturating_add((sys_idx * MEASURES_PER_SYSTEM_DEFAULT) as u32);
        push_single_system(
            cmds,
            state,
            Rect::new(area.origin.x, sys_y, area.size.x, system_h),
            sys_measure_start,
            colors,
        );
    }
}

fn push_single_system(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ScorePagePreviewState,
    sys_rect: Rect,
    start_measure: u32,
    colors: &ScorePagePreviewColors,
) {
    let staff_gap = (sys_rect.size.y * 0.11).max(6.0);
    let stave_h = ((sys_rect.size.y - staff_gap * (STAVES_PER_SYSTEM_DEFAULT - 1) as f32)
        / STAVES_PER_SYSTEM_DEFAULT as f32)
        .max(8.0);
    let line_step = (stave_h / (STAFF_LINES_PER_STAVE - 1) as f32).max(1.5);
    let measure_w = sys_rect.size.x / MEASURES_PER_SYSTEM_DEFAULT as f32;

    if let Some(active) = state.active_measure {
        for m_idx in 0..MEASURES_PER_SYSTEM_DEFAULT {
            let measure_no = start_measure.saturating_add(m_idx as u32);
            if measure_no == active {
                cmds.push(Draw2dCommand::Rect {
                    rect: Rect::new(
                        sys_rect.origin.x + m_idx as f32 * measure_w,
                        sys_rect.origin.y,
                        measure_w,
                        sys_rect.size.y,
                    ),
                    fill: colors.audition_highlight.to_draw2d(),
                    stroke: colors.selection_border.to_draw2d(),
                    stroke_width: 1.0,
                    opacity: 0.45,
                });
            }
        }
    }

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(sys_rect.origin.x, sys_rect.origin.y),
        end: Vec2::new(sys_rect.origin.x, sys_rect.origin.y + sys_rect.size.y),
        color: colors.barline.to_draw2d(),
        width: 2.0,
        opacity: 1.0,
    });

    for stave_idx in 0..STAVES_PER_SYSTEM_DEFAULT {
        let stave_top = sys_rect.origin.y + stave_idx as f32 * (stave_h + staff_gap);
        for line_idx in 0..STAFF_LINES_PER_STAVE {
            let ly = stave_top + line_idx as f32 * line_step;
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(sys_rect.origin.x, ly),
                end: Vec2::new(sys_rect.origin.x + sys_rect.size.x, ly),
                color: colors.staff_line.to_draw2d(),
                width: 0.8,
                opacity: 1.0,
            });
        }
    }

    for m_idx in 0..=MEASURES_PER_SYSTEM_DEFAULT {
        let bx = sys_rect.origin.x + m_idx as f32 * measure_w;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(bx, sys_rect.origin.y),
            end: Vec2::new(bx, sys_rect.origin.y + sys_rect.size.y),
            color: colors.barline.to_draw2d(),
            width: if m_idx == MEASURES_PER_SYSTEM_DEFAULT {
                1.5
            } else {
                0.9
            },
            opacity: 1.0,
        });
    }

    if state.show_measure_numbers {
        for m_idx in 0..MEASURES_PER_SYSTEM_DEFAULT {
            let measure_no = start_measure.saturating_add(m_idx as u32);
            let mx = sys_rect.origin.x + m_idx as f32 * measure_w + 3.0;
            cmds.push(Draw2dCommand::text(
                Rect::new(mx, sys_rect.origin.y - 12.0, 28.0, 12.0),
                format_measure_number_zh(measure_no),
                8.5,
                colors.text_secondary.to_draw2d(),
            ));
        }
    }

    let note_radius = (line_step * 0.72).clamp(1.6, 3.6);
    for m_idx in 0..MEASURES_PER_SYSTEM_DEFAULT {
        let measure_no = start_measure.saturating_add(m_idx as u32);
        let note_x = sys_rect.origin.x + m_idx as f32 * measure_w + measure_w * 0.35;
        let stave_idx = (measure_no as usize) % STAVES_PER_SYSTEM_DEFAULT;
        let stave_top = sys_rect.origin.y + stave_idx as f32 * (stave_h + staff_gap);
        let line_slot = ((measure_no as usize + stave_idx) % STAFF_LINES_PER_STAVE) as f32;
        let note_y = stave_top + line_slot * line_step;
        let stem_top = (note_y - line_step * 2.8).max(sys_rect.origin.y);

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                note_x - note_radius,
                note_y - note_radius * 0.75,
                note_radius * 2.0,
                note_radius * 1.5,
            ),
            radii: [note_radius * 0.75; 4],
            fill: colors.note_ink.to_draw2d(),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 0.92,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(note_x + note_radius * 0.9, note_y),
            end: Vec2::new(note_x + note_radius * 0.9, stem_top),
            color: colors.note_ink.to_draw2d(),
            width: 0.9,
            opacity: 0.92,
        });
    }
}

fn push_footer(
    cmds: &mut Vec<Draw2dCommand>,
    layout: &ScorePagePreviewLayout,
    colors: &ScorePagePreviewColors,
    primitives_count: usize,
    within_budget: bool,
) {
    cmds.push(Draw2dCommand::Rect {
        rect: layout.footer_rect,
        fill: colors.toolbar_bg.to_draw2d(),
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(layout.footer_rect.origin.x, layout.footer_rect.origin.y),
        end: Vec2::new(
            layout.footer_rect.origin.x + layout.footer_rect.size.x,
            layout.footer_rect.origin.y,
        ),
        color: colors.divider.to_draw2d(),
        width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.footer_rect.origin.x + 14.0,
            layout.footer_rect.origin.y + 6.0,
            (layout.footer_rect.size.x - 190.0).max(80.0),
            16.0,
        ),
        COPY_FOOTER_HINT.to_string(),
        10.0,
        colors.text_secondary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.footer_rect.origin.x + layout.footer_rect.size.x - 170.0,
            layout.footer_rect.origin.y + 6.0,
            156.0,
            16.0,
        ),
        format_budget_status_zh(
            primitives_count,
            MAX_PREVIEW_DRAW2D_PRIMITIVES,
            within_budget,
        ),
        10.0,
        if within_budget {
            colors.text_secondary.to_draw2d()
        } else {
            colors.selection_border.to_draw2d()
        },
    ));
}
