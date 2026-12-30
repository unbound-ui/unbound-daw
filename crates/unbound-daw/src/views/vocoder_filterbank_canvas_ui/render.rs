use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    AppContext, AppEvent, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc, Role,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::studio_theme::ssot::DawThemeId;
use crate::views::vocoder_filterbank_canvas_ui::band_matrix_canvas::{
    FormantMapPanelLayout, FormantMapPanelStats, SpectrumPanelLayout, SpectrumPanelStats,
    hit_test_formant_map_panel, hit_test_spectrum_panel, push_formant_map_panel,
    push_spectrum_panel,
};
use crate::views::vocoder_filterbank_canvas_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_FOOTER_HINT, COPY_VIEW_SUBTITLE, COPY_VIEW_TITLE,
    format_footer_summary_zh, theme_name_zh,
};
use crate::views::vocoder_filterbank_canvas_ui::formant_lpc_canvas::{
    FormantLpcPanelLayout, FormantLpcPanelStats, push_formant_lpc_panel,
};
use crate::views::vocoder_filterbank_canvas_ui::state::{
    KEY_VOCODER_CANVAS_DRAW, KEY_VOCODER_CANVAS_ROOT, VocoderCanvasAction, VocoderCanvasViewState,
    W4_MAX_PRIMITIVES,
};
use crate::views::vocoder_filterbank_canvas_ui::theme_bridge::VocoderCanvasColors;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VocoderCanvasLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub footer_rect: Rect,
    pub spectrum_layout: SpectrumPanelLayout,
    pub formant_map_layout: FormantMapPanelLayout,
    pub tract_layout: FormantLpcPanelLayout,
}

impl VocoderCanvasLayout {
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

        let top_h = ((body_h - gap) * 0.54).round();
        let bottom_h = (body_h - gap - top_h).max(140.0);

        let spectrum_rect = Rect::new(pad, body_y, body_w, top_h);
        let bottom_y = body_y + top_h + gap;
        let map_w = ((body_w - gap) * 0.42).round();
        let tract_w = (body_w - gap - map_w).max(240.0);

        let map_rect = Rect::new(pad, bottom_y, map_w, bottom_h);
        let tract_rect = Rect::new(pad + map_w + gap, bottom_y, tract_w, bottom_h);

        Self {
            root_rect,
            header_rect,
            footer_rect,
            spectrum_layout: SpectrumPanelLayout::compute(spectrum_rect),
            formant_map_layout: FormantMapPanelLayout::compute(map_rect),
            tract_layout: FormantLpcPanelLayout::compute(tract_rect),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VocoderCanvasRenderStats {
    pub chrome_primitives: usize,
    pub spectrum_stats: SpectrumPanelStats,
    pub formant_map_stats: FormantMapPanelStats,
    pub tract_stats: FormantLpcPanelStats,
    pub total_primitives: usize,
}

#[must_use]
pub fn build_vocoder_canvas_commands_with_stats(
    state: &VocoderCanvasViewState,
    theme_id: DawThemeId,
    viewport: (f32, f32),
) -> (Vec<Draw2dCommand>, VocoderCanvasRenderStats) {
    let layout = VocoderCanvasLayout::compute(viewport.0, viewport.1);
    let colors = VocoderCanvasColors::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(W4_MAX_PRIMITIVES);

    let chrome_start = cmds.len();
    push_chrome(&mut cmds, state, theme_id, &layout, &colors);
    let chrome_primitives = cmds.len().saturating_sub(chrome_start);

    let spectrum_stats = push_spectrum_panel(&mut cmds, state, &layout.spectrum_layout, &colors);
    let formant_map_stats =
        push_formant_map_panel(&mut cmds, state, &layout.formant_map_layout, &colors);
    let tract_stats = push_formant_lpc_panel(&mut cmds, state, &layout.tract_layout, &colors);

    cmds.truncate(W4_MAX_PRIMITIVES);
    let total_primitives = cmds.len();

    (
        cmds,
        VocoderCanvasRenderStats {
            chrome_primitives,
            spectrum_stats,
            formant_map_stats,
            tract_stats,
            total_primitives,
        },
    )
}

#[must_use]
pub fn build_vocoder_canvas_commands(
    state: &VocoderCanvasViewState,
    theme_id: DawThemeId,
    viewport: (f32, f32),
) -> Vec<Draw2dCommand> {
    build_vocoder_canvas_commands_with_stats(state, theme_id, viewport).0
}

#[must_use]
pub fn hit_test_vocoder_canvas(
    state: &VocoderCanvasViewState,
    viewport: (f32, f32),
    x: f32,
    y: f32,
) -> Option<VocoderCanvasAction> {
    let layout = VocoderCanvasLayout::compute(viewport.0, viewport.1);
    if let Some(action) = hit_test_spectrum_panel(state, &layout.spectrum_layout, x, y) {
        return Some(action);
    }
    hit_test_formant_map_panel(&layout.formant_map_layout, x, y)
}

pub fn build_vocoder_filterbank_canvas_view(
    state: &VocoderCanvasViewState,
    theme_id: DawThemeId,
    viewport: (f32, f32),
    view: &mut ViewBuilder<'_>,
) -> usize {
    let layout = VocoderCanvasLayout::compute(viewport.0, viewport.1);
    let colors = VocoderCanvasColors::for_theme(theme_id);
    let (cmds, stats) = build_vocoder_canvas_commands_with_stats(state, theme_id, viewport);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_rect.size.x))
        .height(Dim::px(layout.root_rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_VOCODER_CANVAS_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_VOCODER_CANVAS_DRAW,
            Some(Vec2::new(layout.root_rect.size.x, layout.root_rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_VOCODER_CANVAS_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_VOCODER_CANVAS_DRAW, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}

pub struct VocoderCanvasHarnessApp {
    pub state: VocoderCanvasViewState,
    pub theme_id: DawThemeId,
    pub width: f32,
    pub height: f32,
}

impl VocoderCanvasHarnessApp {
    #[must_use]
    pub fn new(
        state: VocoderCanvasViewState,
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

impl Application for VocoderCanvasHarnessApp {
    type State = VocoderCanvasViewState;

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
        let _ = build_vocoder_filterbank_canvas_view(
            state,
            self.theme_id,
            (self.width, self.height),
            view,
        );
    }
}

fn push_chrome(
    cmds: &mut Vec<Draw2dCommand>,
    state: &VocoderCanvasViewState,
    theme_id: DawThemeId,
    layout: &VocoderCanvasLayout,
    colors: &VocoderCanvasColors,
) {
    cmds.push(Draw2dCommand::Rect {
        rect: layout.root_rect,
        fill: VocoderCanvasColors::draw2d(colors.canvas_bg),
        stroke: VocoderCanvasColors::draw2d_alpha(colors.canvas_bg, 0),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let hr = layout.header_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: hr,
        radii: [8.0; 4],
        fill: VocoderCanvasColors::draw2d(colors.panel_bg),
        stroke: VocoderCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(hr.origin.x + 14.0, hr.origin.y + 6.0, 260.0, 18.0),
        COPY_VIEW_TITLE,
        14.0,
        VocoderCanvasColors::draw2d(colors.text_primary),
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
        VocoderCanvasColors::draw2d(colors.text_secondary),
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
        fill: VocoderCanvasColors::draw2d(colors.accent_primary),
        stroke: VocoderCanvasColors::draw2d(colors.focus_ring),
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
        VocoderCanvasColors::draw2d(pill_fg),
    ));

    let fr = layout.footer_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: fr,
        radii: [6.0; 4],
        fill: VocoderCanvasColors::draw2d(colors.panel_bg),
        stroke: VocoderCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 0.9,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            fr.origin.x + 12.0,
            fr.origin.y + 7.0,
            (fr.size.x - 360.0).max(160.0),
            14.0,
        ),
        COPY_FOOTER_HINT,
        9.5,
        VocoderCanvasColors::draw2d(colors.text_secondary),
    ));

    let summary = format_footer_summary_zh(
        state.clamped_active_bands(),
        state.clamped_selected_band() as u8,
        state.freeze_enabled,
        state.formant_shift_semitones,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            fr.origin.x + fr.size.x - 344.0,
            fr.origin.y + 7.0,
            332.0,
            14.0,
        ),
        &summary,
        9.5,
        VocoderCanvasColors::draw2d(colors.text_primary),
    ));
}
