use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    AppContext, AppEvent, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc, Role,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::multitap_delay_canvas_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_FOOTER_HINT, COPY_VIEW_SUBTITLE, COPY_VIEW_TITLE,
    rhythm_preset_label_zh, theme_name_zh, time_mode_label_zh,
};
use crate::views::multitap_delay_canvas_ui::filter_phase_panel::{
    FilterPanelLayout, FilterPanelStats, PhasePanelLayout, PhasePanelStats, hit_test_filter_panel,
    push_filter_panel, push_phase_panel,
};
use crate::views::multitap_delay_canvas_ui::state::{
    CanvasRhythmPreset, CanvasTimeDisplayMode, DelayCanvasIntent, KEY_MODFX_CANVAS_DRAW,
    KEY_MODFX_CANVAS_ROOT, MODFX_CANVAS_MAX_PRIMITIVES, MultiTapDelayCanvasState,
};
use crate::views::multitap_delay_canvas_ui::tap_timeline::{
    TapTimelineLayout, TapTimelineStats, hit_test_tap_timeline, push_tap_timeline,
};
use crate::views::multitap_delay_canvas_ui::theme_bridge::DelayCanvasColors;
use crate::views::studio_theme::palette::Rgba8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MultiTapDelayCanvasLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub footer_rect: Rect,
    pub time_mode_rects: [Rect; 2],
    pub rhythm_preset_rects: [Rect; 8],
    pub timeline_layout: TapTimelineLayout,
    pub filter_layout: FilterPanelLayout,
    pub phase_layout: PhasePanelLayout,
}

impl MultiTapDelayCanvasLayout {
    #[must_use]
    pub fn compute(width: f32, height: f32) -> Self {
        let w = width.max(640.0);
        let h = height.max(480.0);
        let pad = 12.0_f32;
        let gap = 10.0_f32;
        let header_h = 84.0_f32;
        let footer_h = 30.0_f32;

        let root_rect = Rect::new(0.0, 0.0, w, h);
        let header_rect = Rect::new(pad, pad, w - pad * 2.0, header_h);
        let footer_rect = Rect::new(pad, h - pad - footer_h, w - pad * 2.0, footer_h);

        let mode_w = 88.0_f32;
        let mode_h = 24.0_f32;
        let mode_y = header_rect.origin.y + 10.0;
        let theme_pill_w = 108.0_f32;
        let right_edge = header_rect.origin.x + header_rect.size.x - 12.0;
        let ms_x = right_edge - theme_pill_w - 8.0 - mode_w;
        let sync_x = ms_x - mode_w - 6.0;
        let time_mode_rects = [
            Rect::new(sync_x, mode_y, mode_w, mode_h),
            Rect::new(ms_x, mode_y, mode_w, mode_h),
        ];

        let pill_y = header_rect.origin.y + 50.0;
        let pill_h = 24.0_f32;
        let pill_gap = 6.0_f32;
        let pill_row_w = header_rect.size.x - 24.0;
        let pill_w = ((pill_row_w - pill_gap * 7.0) / 8.0).max(52.0);
        let mut rhythm_preset_rects = [Rect::ZERO; 8];
        for (idx, slot) in rhythm_preset_rects.iter_mut().enumerate() {
            let rx = header_rect.origin.x + 12.0 + (idx as f32) * (pill_w + pill_gap);
            *slot = Rect::new(rx, pill_y, pill_w, pill_h);
        }

        let body_y = pad + header_h + gap;
        let body_h = (footer_rect.origin.y - gap - body_y).max(220.0);
        let body_w = (w - pad * 2.0).max(400.0);

        let top_h = ((body_h - gap) * 0.56).round();
        let bottom_h = (body_h - gap - top_h).max(120.0);

        let timeline_rect = Rect::new(pad, body_y, body_w, top_h);
        let bottom_y = body_y + top_h + gap;
        let filter_w = ((body_w - gap) * 0.58).round();
        let phase_w = (body_w - gap - filter_w).max(180.0);

        let filter_rect = Rect::new(pad, bottom_y, filter_w, bottom_h);
        let phase_rect = Rect::new(pad + filter_w + gap, bottom_y, phase_w, bottom_h);

        Self {
            root_rect,
            header_rect,
            footer_rect,
            time_mode_rects,
            rhythm_preset_rects,
            timeline_layout: TapTimelineLayout::compute(timeline_rect),
            filter_layout: FilterPanelLayout::compute(filter_rect),
            phase_layout: PhasePanelLayout::compute(phase_rect),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MultiTapDelayCanvasRenderStats {
    pub chrome_primitives: usize,
    pub timeline_stats: TapTimelineStats,
    pub filter_stats: FilterPanelStats,
    pub phase_stats: PhasePanelStats,
    pub total_primitives: usize,
}

#[must_use]
pub fn render_multitap_delay_canvas_with_stats(
    state: &MultiTapDelayCanvasState,
    width: f32,
    height: f32,
) -> (Vec<Draw2dCommand>, MultiTapDelayCanvasRenderStats) {
    let layout = MultiTapDelayCanvasLayout::compute(width, height);
    let colors = DelayCanvasColors::for_theme(state.theme_id);
    let mut cmds = Vec::with_capacity(MODFX_CANVAS_MAX_PRIMITIVES);

    let chrome_start = cmds.len();
    push_header(&mut cmds, state, &layout, &colors);
    push_footer(&mut cmds, state, &layout, &colors);
    let chrome_primitives = cmds.len().saturating_sub(chrome_start);

    let timeline_stats = push_tap_timeline(&mut cmds, state, &layout.timeline_layout, &colors);
    let filter_stats = push_filter_panel(&mut cmds, state, &layout.filter_layout, &colors);
    let phase_stats = push_phase_panel(&mut cmds, state, &layout.phase_layout, &colors);

    cmds.truncate(MODFX_CANVAS_MAX_PRIMITIVES);
    let total_primitives = cmds.len();

    (
        cmds,
        MultiTapDelayCanvasRenderStats {
            chrome_primitives,
            timeline_stats,
            filter_stats,
            phase_stats,
            total_primitives,
        },
    )
}

#[must_use]
pub fn render_multitap_delay_canvas(
    state: &MultiTapDelayCanvasState,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    render_multitap_delay_canvas_with_stats(state, width, height).0
}

#[must_use]
pub fn hit_test_multitap_delay_canvas(
    state: &MultiTapDelayCanvasState,
    width: f32,
    height: f32,
    x: f32,
    y: f32,
) -> Option<DelayCanvasIntent> {
    let layout = MultiTapDelayCanvasLayout::compute(width, height);

    for (idx, mode) in CanvasTimeDisplayMode::ALL.iter().enumerate() {
        if rect_contains(layout.time_mode_rects[idx], x, y) {
            return Some(DelayCanvasIntent::SetTimeDisplayMode(*mode));
        }
    }

    for (idx, preset) in CanvasRhythmPreset::ALL.iter().enumerate() {
        if rect_contains(layout.rhythm_preset_rects[idx], x, y) {
            return Some(DelayCanvasIntent::ApplyRhythmPreset(*preset));
        }
    }

    if let Some(intent) = hit_test_tap_timeline(state, &layout.timeline_layout, x, y) {
        return Some(intent);
    }

    if let Some(intent) = hit_test_filter_panel(state, &layout.filter_layout, x, y) {
        return Some(intent);
    }

    None
}

pub fn build_multitap_delay_canvas_view(
    state: &MultiTapDelayCanvasState,
    width: f32,
    height: f32,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let layout = MultiTapDelayCanvasLayout::compute(width, height);
    let colors = DelayCanvasColors::for_theme(state.theme_id);
    let (cmds, stats) = render_multitap_delay_canvas_with_stats(state, width, height);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_rect.size.x))
        .height(Dim::px(layout.root_rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_MODFX_CANVAS_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_MODFX_CANVAS_DRAW,
            Some(Vec2::new(layout.root_rect.size.x, layout.root_rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_MODFX_CANVAS_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_MODFX_CANVAS_DRAW, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}

pub struct MultiTapDelayCanvasHarnessApp {
    pub state: MultiTapDelayCanvasState,
    pub width: f32,
    pub height: f32,
}

impl MultiTapDelayCanvasHarnessApp {
    #[must_use]
    pub fn new(state: MultiTapDelayCanvasState, width: f32, height: f32) -> Self {
        Self {
            state,
            width,
            height,
        }
    }
}

impl Application for MultiTapDelayCanvasHarnessApp {
    type State = MultiTapDelayCanvasState;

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

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let _ = build_multitap_delay_canvas_view(state, self.width, self.height, builder);
    }
}

fn push_header(
    cmds: &mut Vec<Draw2dCommand>,
    state: &MultiTapDelayCanvasState,
    layout: &MultiTapDelayCanvasLayout,
    colors: &DelayCanvasColors,
) {
    cmds.push(Draw2dCommand::Rect {
        rect: layout.root_rect,
        fill: DelayCanvasColors::draw2d(colors.canvas_bg),
        stroke: DelayCanvasColors::draw2d(colors.canvas_bg),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.header_rect,
        radii: [8.0; 4],
        fill: DelayCanvasColors::draw2d(colors.panel_bg),
        stroke: DelayCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let hx = layout.header_rect.origin.x;
    let hy = layout.header_rect.origin.y;
    let hw = layout.header_rect.size.x;

    cmds.push(Draw2dCommand::text(
        Rect::new(hx + 14.0, hy + 8.0, 320.0, 18.0),
        COPY_VIEW_TITLE,
        14.0,
        DelayCanvasColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(hx + 14.0, hy + 28.0, 440.0, 14.0),
        COPY_VIEW_SUBTITLE,
        10.0,
        DelayCanvasColors::draw2d(colors.text_secondary),
    ));

    let theme_w = 108.0_f32;
    let theme_rect = Rect::new(hx + hw - theme_w - 12.0, hy + 10.0, theme_w, 24.0);
    push_capsule(
        cmds,
        theme_rect,
        colors.card_bg,
        colors.control_border,
        colors.text_primary,
        theme_name_zh(state.theme_id),
        10.0,
    );

    for (idx, mode) in CanvasTimeDisplayMode::ALL.iter().enumerate() {
        let active = state.time_mode == *mode;
        let fill = if active {
            colors.accent_primary
        } else {
            colors.card_bg
        };
        let stroke = if active {
            colors.focus_ring
        } else {
            colors.control_border
        };
        let fg = if active {
            colors.best_readable_text_on(fill)
        } else {
            colors.text_primary
        };
        push_capsule(
            cmds,
            layout.time_mode_rects[idx],
            fill,
            stroke,
            fg,
            time_mode_label_zh(*mode),
            10.0,
        );
    }

    for (idx, preset) in CanvasRhythmPreset::ALL.iter().enumerate() {
        let active = state.active_rhythm == *preset;
        let fill = if active {
            colors.accent_primary
        } else {
            colors.card_bg
        };
        let stroke = if active {
            colors.focus_ring
        } else {
            colors.border_subtle
        };
        let fg = if active {
            colors.best_readable_text_on(fill)
        } else {
            colors.text_primary
        };
        push_capsule(
            cmds,
            layout.rhythm_preset_rects[idx],
            fill,
            stroke,
            fg,
            rhythm_preset_label_zh(*preset),
            10.0,
        );
    }
}

fn push_footer(
    cmds: &mut Vec<Draw2dCommand>,
    state: &MultiTapDelayCanvasState,
    layout: &MultiTapDelayCanvasLayout,
    colors: &DelayCanvasColors,
) {
    let fr = layout.footer_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: fr,
        radii: [6.0; 4],
        fill: DelayCanvasColors::draw2d(colors.panel_bg),
        stroke: DelayCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 0.9,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            fr.origin.x + 12.0,
            fr.origin.y + 8.0,
            (fr.size.x - 210.0).max(120.0),
            14.0,
        ),
        COPY_FOOTER_HINT,
        9.5,
        DelayCanvasColors::draw2d(colors.text_secondary),
    ));
    let right_summary = format!(
        "{} · {}",
        rhythm_preset_label_zh(state.active_rhythm),
        time_mode_label_zh(state.time_mode)
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            fr.origin.x + fr.size.x - 196.0,
            fr.origin.y + 8.0,
            184.0,
            14.0,
        ),
        &right_summary,
        9.5,
        DelayCanvasColors::draw2d(colors.text_primary),
    ));
}

fn push_capsule(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    fill: Rgba8,
    stroke: Rgba8,
    text_color: Rgba8,
    label: &str,
    font_size: f32,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: DelayCanvasColors::draw2d(fill),
        stroke: DelayCanvasColors::draw2d(stroke),
        stroke_width: 0.9,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 8.0,
            rect.origin.y + (rect.size.y - font_size) * 0.5 - 1.0,
            (rect.size.x - 16.0).max(8.0),
            font_size + 4.0,
        ),
        label,
        font_size,
        DelayCanvasColors::draw2d(text_color),
    ));
}

#[must_use]
fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}
