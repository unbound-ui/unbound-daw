pub mod copy;
pub mod prpd_heatmap;
pub mod state;
pub mod tdoa_radar;

#[cfg(test)]
mod tests;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    AppContext, AppEvent, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc, Role,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

use copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_ACTION_RECALIBRATE, COPY_BUDGET_VERIFIED,
    COPY_FOOTER_HINT, COPY_KPI_DEFECT, COPY_KPI_HALF_PEAKS, COPY_KPI_NOISE_FLOOR,
    COPY_KPI_PEAK_CHARGE, COPY_KPI_PULSE_RATE, COPY_UNIT_HZ, COPY_VIEW_TITLE, format_charge_zh,
    format_confidence_zh, format_rate_zh, overlay_mode_label_zh, theme_label_zh,
};
use prpd_heatmap::{PrpdHeatmapLayout, hit_test_prpd_heatmap, push_prpd_heatmap_panel};
use state::{KEY_PD_PRPD_CANVAS, KEY_PD_PRPD_ROOT};
use tdoa_radar::{TdoaRadarLayout, push_tdoa_radar_panel};

pub use copy::UI_COPY_CATALOG;
pub use state::{
    PdPrpdAction, PdPrpdOverlayMode, PdPrpdRenderStats, PdPrpdViewState, UI_PRPD_CHARGE_BINS,
    UI_PRPD_PHASE_BINS, W4_MAX_PRIMITIVES, apply_pd_prpd_action,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PdPrpdLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub kpi_rect: Rect,
    pub footer_rect: Rect,
    pub mode_pill_rects: [Rect; 3],
    pub recalibrate_rect: Rect,
    pub heatmap_layout: PrpdHeatmapLayout,
    pub radar_layout: TdoaRadarLayout,
}

impl PdPrpdLayout {
    #[must_use]
    pub fn compute(width: f32, height: f32) -> Self {
        let w = width.max(640.0);
        let h = height.max(480.0);
        let pad = 16.0_f32;
        let gap = 12.0_f32;
        let header_h = 52.0_f32;
        let kpi_h = 62.0_f32;
        let footer_h = 28.0_f32;

        let root_rect = Rect::new(0.0, 0.0, w, h);
        let header_rect = Rect::new(pad, pad, w - pad * 2.0, header_h);
        let kpi_rect = Rect::new(
            pad,
            header_rect.origin.y + header_h + gap,
            w - pad * 2.0,
            kpi_h,
        );
        let footer_rect = Rect::new(pad, h - pad - footer_h, w - pad * 2.0, footer_h);

        let body_y = kpi_rect.origin.y + kpi_h + gap;
        let body_h = (footer_rect.origin.y - gap - body_y).max(240.0);
        let body_w = (w - pad * 2.0).max(400.0);

        let heatmap_w = ((body_w - gap) * 0.64).round();
        let radar_w = (body_w - gap - heatmap_w).max(220.0);
        let heatmap_card = Rect::new(pad, body_y, heatmap_w, body_h);
        let radar_area = Rect::new(pad + heatmap_w + gap, body_y, radar_w, body_h);

        let pill_h = 26.0_f32;
        let pill_y = header_rect.origin.y + (header_h - pill_h) * 0.5;
        let theme_w = 72.0_f32;
        let recal_w = 82.0_f32;
        let recal_x = header_rect.origin.x + header_rect.size.x - theme_w - recal_w - 22.0;
        let recalibrate_rect = Rect::new(recal_x, pill_y, recal_w, pill_h);

        let mode_w = 86.0_f32;
        let mode_gap = 6.0_f32;
        let modes_start_x = recal_x - (mode_w * 3.0 + mode_gap * 2.0) - 12.0;
        let mode_pill_rects = [
            Rect::new(modes_start_x, pill_y, mode_w, pill_h),
            Rect::new(modes_start_x + mode_w + mode_gap, pill_y, mode_w, pill_h),
            Rect::new(
                modes_start_x + (mode_w + mode_gap) * 2.0,
                pill_y,
                mode_w,
                pill_h,
            ),
        ];

        Self {
            root_rect,
            header_rect,
            kpi_rect,
            footer_rect,
            mode_pill_rects,
            recalibrate_rect,
            heatmap_layout: PrpdHeatmapLayout::compute(heatmap_card),
            radar_layout: TdoaRadarLayout::compute(radar_area),
        }
    }
}

fn none_color() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
}

#[must_use]
pub fn build_pd_prpd_commands_with_stats(
    state: &PdPrpdViewState,
    theme_id: DawThemeId,
    viewport: (f32, f32),
) -> (Vec<Draw2dCommand>, PdPrpdRenderStats) {
    let (vw, vh) = viewport;
    if !vw.is_finite() || !vh.is_finite() || vw <= 0.0 || vh <= 0.0 {
        return (
            Vec::new(),
            PdPrpdRenderStats {
                chrome_primitives: 0,
                heatmap_primitives: 0,
                radar_primitives: 0,
                total_primitives: 0,
                within_budget: true,
            },
        );
    }

    let clean = state.sanitized();
    let tokens = StudioThemeTokens::for_theme(theme_id);
    let layout = PdPrpdLayout::compute(vw, vh);
    let mut cmds = Vec::with_capacity(W4_MAX_PRIMITIVES);

    let chrome_start = cmds.len();
    push_chrome(&mut cmds, &clean, &layout, tokens, theme_id);
    let chrome_primitives = cmds.len().saturating_sub(chrome_start);

    let heatmap_primitives =
        push_prpd_heatmap_panel(&mut cmds, &clean, &layout.heatmap_layout, tokens);
    let radar_primitives = push_tdoa_radar_panel(&mut cmds, &clean, &layout.radar_layout, tokens);

    let total_before = cmds.len();
    if total_before > W4_MAX_PRIMITIVES {
        cmds.truncate(W4_MAX_PRIMITIVES);
    }
    let total_primitives = cmds.len();

    (
        cmds,
        PdPrpdRenderStats {
            chrome_primitives,
            heatmap_primitives,
            radar_primitives,
            total_primitives,
            within_budget: total_before <= W4_MAX_PRIMITIVES,
        },
    )
}

#[must_use]
pub fn build_pd_prpd_commands(
    state: &PdPrpdViewState,
    theme_id: DawThemeId,
    viewport: (f32, f32),
) -> Vec<Draw2dCommand> {
    build_pd_prpd_commands_with_stats(state, theme_id, viewport).0
}

#[must_use]
pub fn hit_test_pd_prpd(
    state: &PdPrpdViewState,
    viewport: (f32, f32),
    x: f32,
    y: f32,
) -> Option<PdPrpdAction> {
    if !viewport.0.is_finite()
        || !viewport.1.is_finite()
        || viewport.0 <= 0.0
        || viewport.1 <= 0.0
        || !x.is_finite()
        || !y.is_finite()
    {
        return None;
    }
    let layout = PdPrpdLayout::compute(viewport.0, viewport.1);
    for (idx, rect) in layout.mode_pill_rects.iter().enumerate() {
        if rect_contains(*rect, x, y) {
            return Some(PdPrpdAction::SetOverlayMode(PdPrpdOverlayMode::ALL[idx]));
        }
    }
    if rect_contains(layout.recalibrate_rect, x, y) {
        return Some(PdPrpdAction::RequestRecalibration);
    }
    hit_test_prpd_heatmap(state, &layout.heatmap_layout, x, y)
}

pub fn build_pd_prpd_phase_map_view(
    state: &PdPrpdViewState,
    theme_id: DawThemeId,
    viewport: (f32, f32),
    builder: &mut ViewBuilder<'_>,
) -> PdPrpdRenderStats {
    let tokens = StudioThemeTokens::for_theme(theme_id);
    let (cmds, stats) = build_pd_prpd_commands_with_stats(state, theme_id, viewport);
    let w = if viewport.0.is_finite() && viewport.0 > 0.0 {
        viewport.0
    } else {
        1280.0
    };
    let h = if viewport.1.is_finite() && viewport.1 > 0.0 {
        viewport.1
    } else {
        760.0
    };

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(w))
        .height(Dim::px(h))
        .fill_rgba(tokens.surface.canvas.to_rgba_array());

    builder.container(KEY_PD_PRPD_ROOT, root_desc, |root| {
        root.canvas_draw_list(KEY_PD_PRPD_CANVAS, Some(Vec2::new(w, h)), cmds);
        root.declare_semantic(KEY_PD_PRPD_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_PD_PRPD_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats
}

pub struct PdPrpdHarnessApp {
    pub state: PdPrpdViewState,
    pub theme_id: DawThemeId,
    pub viewport: (f32, f32),
}

impl PdPrpdHarnessApp {
    #[must_use]
    pub fn new(state: PdPrpdViewState, theme_id: DawThemeId, viewport: (f32, f32)) -> Self {
        Self {
            state,
            theme_id,
            viewport,
        }
    }
}

impl Application for PdPrpdHarnessApp {
    type State = PdPrpdViewState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        _state: &mut Self::State,
        _event: AppEvent,
        _ctx: &mut AppContext,
    ) -> EventOutcome {
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, view: &mut ViewBuilder<'_>) {
        let _ = build_pd_prpd_phase_map_view(state, self.theme_id, self.viewport, view);
    }
}

fn push_chrome(
    cmds: &mut Vec<Draw2dCommand>,
    state: &PdPrpdViewState,
    layout: &PdPrpdLayout,
    tokens: &StudioThemeTokens,
    theme_id: DawThemeId,
) {
    cmds.push(Draw2dCommand::Rect {
        rect: layout.root_rect,
        fill: tokens.surface.canvas.to_draw2d(),
        stroke: none_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let hr = layout.header_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: hr,
        radii: [10.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let dot_color = if state.peak_charge_pc >= 300.0 {
        tokens.status.error.to_draw2d()
    } else if state.peak_charge_pc >= 150.0 {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.status.success.to_draw2d()
    };
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(hr.origin.x + 20.0, hr.origin.y + hr.size.y * 0.5),
        radius: 5.5,
        fill: dot_color,
        stroke: none_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(hr.origin.x + 34.0, hr.origin.y + 8.0, 320.0, 20.0),
        COPY_VIEW_TITLE,
        15.0,
        tokens.text.primary.to_draw2d(),
    ));
    let subtitle = format!(
        "{} · {} · {} {COPY_UNIT_HZ}",
        state.substation_zh, state.equipment_title_zh, state.grid_freq_hz
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(hr.origin.x + 34.0, hr.origin.y + 29.0, 420.0, 15.0),
        &subtitle,
        10.0,
        tokens.text.secondary.to_draw2d(),
    ));

    for (idx, mode) in PdPrpdOverlayMode::ALL.iter().enumerate() {
        let rect = layout.mode_pill_rects[idx];
        let active = state.overlay_mode == *mode;
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill: if active {
                tokens.accent.primary.to_draw2d()
            } else {
                tokens.surface.overlay.to_draw2d()
            },
            stroke: if active {
                tokens.border.focus_ring.to_draw2d()
            } else {
                tokens.border.control_border.to_draw2d()
            },
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 8.0,
                rect.origin.y + 6.0,
                rect.size.x - 16.0,
                14.0,
            ),
            overlay_mode_label_zh(*mode),
            10.0,
            if active {
                tokens.text.on_accent.to_draw2d()
            } else {
                tokens.text.primary.to_draw2d()
            },
        ));
    }

    let rr = layout.recalibrate_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: rr,
        radii: [6.0; 4],
        fill: tokens.accent.soft.to_draw2d(),
        stroke: tokens.accent.selection_border.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rr.origin.x + 12.0,
            rr.origin.y + 6.0,
            rr.size.x - 24.0,
            14.0,
        ),
        COPY_ACTION_RECALIBRATE,
        10.0,
        tokens.text.primary.to_draw2d(),
    ));

    let theme_rect = Rect::new(hr.origin.x + hr.size.x - 84.0, rr.origin.y, 72.0, rr.size.y);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: theme_rect,
        radii: [6.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            theme_rect.origin.x + 8.0,
            theme_rect.origin.y + 6.0,
            56.0,
            14.0,
        ),
        theme_label_zh(theme_id),
        10.0,
        tokens.text.secondary.to_draw2d(),
    ));

    let kr = layout.kpi_rect;
    let card_gap = 10.0_f32;
    let card_w = (kr.size.x - card_gap * 4.0) / 5.0;
    let peak_val = format_charge_zh(state.peak_charge_pc);
    let rate_val = format_rate_zh(state.pulse_rate_pps);
    let half_val = format!(
        "{:.1} / {:.1}",
        state.positive_peak_pc, state.negative_peak_pc
    );
    let noise_val = format_charge_zh(state.noise_floor_pc);
    let defect_val = format!(
        "{} · {}",
        state.predicted_defect_zh,
        format_confidence_zh(state.confidence_pct)
    );

    let kpis = [
        (
            COPY_KPI_PEAK_CHARGE,
            peak_val.as_str(),
            tokens.status.error.to_draw2d(),
        ),
        (
            COPY_KPI_PULSE_RATE,
            rate_val.as_str(),
            tokens.accent.primary.to_draw2d(),
        ),
        (
            COPY_KPI_HALF_PEAKS,
            half_val.as_str(),
            tokens.status.warning.to_draw2d(),
        ),
        (
            COPY_KPI_NOISE_FLOOR,
            noise_val.as_str(),
            tokens.status.success.to_draw2d(),
        ),
        (
            COPY_KPI_DEFECT,
            defect_val.as_str(),
            tokens.text.primary.to_draw2d(),
        ),
    ];

    for (idx, (label, value, accent)) in kpis.iter().enumerate() {
        let cx = kr.origin.x + idx as f32 * (card_w + card_gap);
        let crect = Rect::new(cx, kr.origin.y, card_w, kr.size.y);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: crect,
            radii: [8.0; 4],
            fill: tokens.surface.card.to_draw2d(),
            stroke: tokens.border.subtle.to_draw2d(),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(cx + 12.0, kr.origin.y + 10.0, 4.0, kr.size.y - 20.0),
            radii: [2.0; 4],
            fill: *accent,
            stroke: none_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(cx + 24.0, kr.origin.y + 10.0, card_w - 32.0, 14.0),
            *label,
            10.0,
            tokens.text.secondary.to_draw2d(),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(cx + 24.0, kr.origin.y + 30.0, card_w - 32.0, 22.0),
            *value,
            14.5,
            tokens.text.primary.to_draw2d(),
        ));
    }

    let fr = layout.footer_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: fr,
        radii: [6.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 0.9,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            fr.origin.x + 12.0,
            fr.origin.y + 7.0,
            fr.size.x - 160.0,
            14.0,
        ),
        COPY_FOOTER_HINT,
        9.5,
        tokens.text.secondary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            fr.origin.x + fr.size.x - 120.0,
            fr.origin.y + 7.0,
            108.0,
            14.0,
        ),
        COPY_BUDGET_VERIFIED,
        9.5,
        tokens.status.success.to_draw2d(),
    ));
}

fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}
