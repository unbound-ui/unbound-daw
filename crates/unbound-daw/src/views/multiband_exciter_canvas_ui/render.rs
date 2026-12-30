use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    AppContext, AppEvent, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc, Role,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::multiband_exciter_canvas_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_FOOTER_HINT, COPY_VIEW_SUBTITLE, COPY_VIEW_TITLE,
    band_name_zh, format_freq_hz_zh, theme_name_zh,
};
use crate::views::multiband_exciter_canvas_ui::spectrum_canvas::{
    SpectrumPanelLayout, SpectrumPanelStats, hit_test_spectrum_panel, push_spectrum_panel,
};
use crate::views::multiband_exciter_canvas_ui::state::{
    ExciterCanvasAction, ExciterCanvasViewState, KEY_SATEXC_CANVAS_DRAW, KEY_SATEXC_CANVAS_ROOT,
    W4_MAX_PRIMITIVES,
};
use crate::views::multiband_exciter_canvas_ui::theme_bridge::ExciterCanvasColors;
use crate::views::multiband_exciter_canvas_ui::transfer_thd_canvas::{
    HarmonicPanelLayout, HarmonicPanelStats, TransferPanelLayout, TransferPanelStats,
    push_harmonic_panel, push_transfer_panel,
};
use crate::views::studio_theme::ssot::DawThemeId;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExciterCanvasLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub footer_rect: Rect,
    pub spectrum_layout: SpectrumPanelLayout,
    pub transfer_layout: TransferPanelLayout,
    pub harmonic_layout: HarmonicPanelLayout,
}

impl ExciterCanvasLayout {
    #[must_use]
    pub fn compute(width: f32, height: f32) -> Self {
        let w = width.max(640.0);
        let h = height.max(480.0);
        let pad = 12.0_f32;
        let gap = 10.0_f32;
        let header_h = 46.0_f32;
        let footer_h = 28.0_f32;

        let root_rect = Rect::new(0.0, 0.0, w, h);
        let header_rect = Rect::new(pad, pad, w - pad * 2.0, header_h);
        let footer_rect = Rect::new(pad, h - pad - footer_h, w - pad * 2.0, footer_h);

        let body_y = pad + header_h + gap;
        let body_h = (footer_rect.origin.y - gap - body_y).max(240.0);
        let body_w = (w - pad * 2.0).max(400.0);

        let top_h = ((body_h - gap) * 0.50).round();
        let bottom_h = (body_h - gap - top_h).max(140.0);

        let spectrum_rect = Rect::new(pad, body_y, body_w, top_h);
        let bottom_y = body_y + top_h + gap;
        let transfer_w = ((body_w - gap) * 0.42).round();
        let harmonic_w = (body_w - gap - transfer_w).max(200.0);

        let transfer_rect = Rect::new(pad, bottom_y, transfer_w, bottom_h);
        let harmonic_rect = Rect::new(pad + transfer_w + gap, bottom_y, harmonic_w, bottom_h);

        Self {
            root_rect,
            header_rect,
            footer_rect,
            spectrum_layout: SpectrumPanelLayout::compute(spectrum_rect),
            transfer_layout: TransferPanelLayout::compute(transfer_rect),
            harmonic_layout: HarmonicPanelLayout::compute(harmonic_rect),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExciterCanvasRenderStats {
    pub chrome_primitives: usize,
    pub spectrum_stats: SpectrumPanelStats,
    pub transfer_stats: TransferPanelStats,
    pub harmonic_stats: HarmonicPanelStats,
    pub total_primitives: usize,
}

#[must_use]
pub fn build_exciter_canvas_commands_with_stats(
    state: &ExciterCanvasViewState,
    theme_id: DawThemeId,
    viewport: (f32, f32),
) -> (Vec<Draw2dCommand>, ExciterCanvasRenderStats) {
    let layout = ExciterCanvasLayout::compute(viewport.0, viewport.1);
    let colors = ExciterCanvasColors::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(W4_MAX_PRIMITIVES);

    let chrome_start = cmds.len();
    push_chrome(&mut cmds, state, theme_id, &layout, &colors);
    let chrome_primitives = cmds.len().saturating_sub(chrome_start);

    let spectrum_stats = push_spectrum_panel(&mut cmds, state, &layout.spectrum_layout, &colors);
    let transfer_stats = push_transfer_panel(&mut cmds, state, &layout.transfer_layout, &colors);
    let harmonic_stats = push_harmonic_panel(&mut cmds, state, &layout.harmonic_layout, &colors);

    cmds.truncate(W4_MAX_PRIMITIVES);
    let total_primitives = cmds.len();

    (
        cmds,
        ExciterCanvasRenderStats {
            chrome_primitives,
            spectrum_stats,
            transfer_stats,
            harmonic_stats,
            total_primitives,
        },
    )
}

#[must_use]
pub fn build_exciter_canvas_commands(
    state: &ExciterCanvasViewState,
    theme_id: DawThemeId,
    viewport: (f32, f32),
) -> Vec<Draw2dCommand> {
    build_exciter_canvas_commands_with_stats(state, theme_id, viewport).0
}

#[must_use]
pub fn hit_test_exciter_canvas(
    state: &ExciterCanvasViewState,
    viewport: (f32, f32),
    x: f32,
    y: f32,
) -> Option<ExciterCanvasAction> {
    let layout = ExciterCanvasLayout::compute(viewport.0, viewport.1);
    hit_test_spectrum_panel(state, &layout.spectrum_layout, x, y)
}

pub fn build_multiband_exciter_canvas_view(
    state: &ExciterCanvasViewState,
    theme_id: DawThemeId,
    viewport: (f32, f32),
    view: &mut ViewBuilder<'_>,
) -> usize {
    let layout = ExciterCanvasLayout::compute(viewport.0, viewport.1);
    let colors = ExciterCanvasColors::for_theme(theme_id);
    let (cmds, stats) = build_exciter_canvas_commands_with_stats(state, theme_id, viewport);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_rect.size.x))
        .height(Dim::px(layout.root_rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_SATEXC_CANVAS_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_SATEXC_CANVAS_DRAW,
            Some(Vec2::new(layout.root_rect.size.x, layout.root_rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_SATEXC_CANVAS_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_SATEXC_CANVAS_DRAW, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}

pub struct ExciterCanvasHarnessApp {
    pub state: ExciterCanvasViewState,
    pub theme_id: DawThemeId,
    pub width: f32,
    pub height: f32,
}

impl ExciterCanvasHarnessApp {
    #[must_use]
    pub fn new(
        state: ExciterCanvasViewState,
        theme_id: DawThemeId,
        width: f32,
        height: f32,
    ) -> Self {
        Self {
            state,
            theme_id,
            width,
            height,
        }
    }
}

impl Application for ExciterCanvasHarnessApp {
    type State = ExciterCanvasViewState;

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
        let _ = build_multiband_exciter_canvas_view(
            state,
            self.theme_id,
            (self.width, self.height),
            view,
        );
    }
}

fn push_chrome(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ExciterCanvasViewState,
    theme_id: DawThemeId,
    layout: &ExciterCanvasLayout,
    colors: &ExciterCanvasColors,
) {
    cmds.push(Draw2dCommand::Rect {
        rect: layout.root_rect,
        fill: ExciterCanvasColors::draw2d(colors.canvas_bg),
        stroke: ExciterCanvasColors::draw2d_alpha(colors.canvas_bg, 0),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let hr = layout.header_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: hr,
        radii: [8.0; 4],
        fill: ExciterCanvasColors::draw2d(colors.panel_bg),
        stroke: ExciterCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(hr.origin.x + 14.0, hr.origin.y + 6.0, 260.0, 18.0),
        COPY_VIEW_TITLE,
        14.0,
        ExciterCanvasColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            hr.origin.x + 14.0,
            hr.origin.y + 25.0,
            (hr.size.x - 160.0).max(200.0),
            15.0,
        ),
        COPY_VIEW_SUBTITLE,
        9.5,
        ExciterCanvasColors::draw2d(colors.text_secondary),
    ));

    let pill_w = 112.0_f32;
    let pill_h = 24.0_f32;
    let pill_rect = Rect::new(
        hr.origin.x + hr.size.x - pill_w - 12.0,
        hr.origin.y + (hr.size.y - pill_h) * 0.5,
        pill_w,
        pill_h,
    );
    let pill_fg = colors.best_readable_text_on(colors.accent_primary);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: pill_rect,
        radii: [6.0; 4],
        fill: ExciterCanvasColors::draw2d(colors.accent_primary),
        stroke: ExciterCanvasColors::draw2d(colors.focus_ring),
        stroke_width: 0.9,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            pill_rect.origin.x + 10.0,
            pill_rect.origin.y + 5.0,
            pill_w - 20.0,
            14.0,
        ),
        theme_name_zh(theme_id),
        10.0,
        ExciterCanvasColors::draw2d(pill_fg),
    ));

    let fr = layout.footer_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: fr,
        radii: [6.0; 4],
        fill: ExciterCanvasColors::draw2d(colors.panel_bg),
        stroke: ExciterCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 0.9,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            fr.origin.x + 12.0,
            fr.origin.y + 7.0,
            (fr.size.x - 310.0).max(160.0),
            14.0,
        ),
        COPY_FOOTER_HINT,
        9.5,
        ExciterCanvasColors::draw2d(colors.text_secondary),
    ));

    let splits = state.sanitized_splits();
    let summary = format!(
        "当前频段：{} · 分频点：{} / {} / {}",
        band_name_zh(usize::from(state.selected_band)),
        format_freq_hz_zh(splits[0]),
        format_freq_hz_zh(splits[1]),
        format_freq_hz_zh(splits[2]),
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            fr.origin.x + fr.size.x - 296.0,
            fr.origin.y + 7.0,
            284.0,
            14.0,
        ),
        &summary,
        9.5,
        ExciterCanvasColors::draw2d(colors.text_primary),
    ));
}
