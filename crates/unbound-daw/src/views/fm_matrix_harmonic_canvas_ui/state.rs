use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    AppContext, AppEvent, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc, Role,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::fm_matrix_harmonic_canvas_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_VIEW_SUBTITLE, COPY_VIEW_TITLE, format_active_voices_zh,
    format_selected_op_badge_zh, theme_name_zh,
};
use crate::views::fm_matrix_harmonic_canvas_ui::harmonic_canvas::{
    FORMANT_SHIFT_MAX_SEMITONES, FORMANT_SHIFT_MIN_SEMITONES, HarmonicCanvasLayout,
    HarmonicCanvasStats, hit_test_harmonic_canvas, push_harmonic_canvas,
};
use crate::views::fm_matrix_harmonic_canvas_ui::lissajous_scope::{
    LissajousScopeLayout, LissajousScopeStats, push_lissajous_scope,
};
use crate::views::fm_matrix_harmonic_canvas_ui::matrix_grid::{
    MatrixGridLayout, MatrixGridStats, hit_test_matrix_grid, push_matrix_grid,
};
use crate::views::fm_matrix_harmonic_canvas_ui::theme_binding::FmCanvasColors;
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::DawThemeId;

pub const FM_CANVAS_MAX_PRIMITIVES: usize = 1300;
pub const FM_CANVAS_OPERATOR_COUNT: usize = 8;
pub const FM_CANVAS_HARMONIC_COUNT: usize = 128;
pub const FM_CANVAS_LISSAJOUS_POINTS: usize = 64;
pub const FM_CANVAS_MAX_VOICES: u8 = 32;
pub const FM_MATRIX_DEPTH_MIN: f32 = -4.0;
pub const FM_MATRIX_DEPTH_MAX: f32 = 4.0;

const fn fm_canvas_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const KEY_FM_CANVAS_ROOT: u64 = fm_canvas_key("daw_fm_matrix_harmonic_canvas_root");
pub const KEY_FM_CANVAS_DRAW: u64 = fm_canvas_key("daw_fm_matrix_harmonic_canvas_draw");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CanvasModMode {
    PhaseMod,
    ThruZeroLinearFm,
    RingMod,
}

impl CanvasModMode {
    pub const ALL: [Self; 3] = [Self::PhaseMod, Self::ThruZeroLinearFm, Self::RingMod];

    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::PhaseMod => Self::ThruZeroLinearFm,
            Self::ThruZeroLinearFm => Self::RingMod,
            Self::RingMod => Self::PhaseMod,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FmMatrixHarmonicCanvasState {
    pub theme_id: DawThemeId,
    pub selected_operator: u8,
    pub hovered_cell: Option<(u8, u8)>,
    pub operator_modes: [CanvasModMode; FM_CANVAS_OPERATOR_COUNT],
    pub operator_enabled: [bool; FM_CANVAS_OPERATOR_COUNT],
    pub operator_levels: [f32; FM_CANVAS_OPERATOR_COUNT],
    pub mod_depths: [[f32; FM_CANVAS_OPERATOR_COUNT]; FM_CANVAS_OPERATOR_COUNT],
    pub carrier_mix: [f32; FM_CANVAS_OPERATOR_COUNT],
    pub harmonic_amplitudes: [f32; FM_CANVAS_HARMONIC_COUNT],
    pub harmonic_live_amps: [f32; FM_CANVAS_HARMONIC_COUNT],
    pub prism_amount: f32,
    pub formant_shift_semitones: f32,
    pub formant_q: f32,
    pub active_voices: u8,
    pub peak_db_l: f32,
    pub peak_db_r: f32,
    pub lissajous_x: [f32; FM_CANVAS_LISSAJOUS_POINTS],
    pub lissajous_y: [f32; FM_CANVAS_LISSAJOUS_POINTS],
}

impl FmMatrixHarmonicCanvasState {
    #[must_use]
    pub fn full_load_showcase(theme_id: DawThemeId) -> Self {
        let operator_modes = [
            CanvasModMode::ThruZeroLinearFm,
            CanvasModMode::PhaseMod,
            CanvasModMode::ThruZeroLinearFm,
            CanvasModMode::RingMod,
            CanvasModMode::PhaseMod,
            CanvasModMode::ThruZeroLinearFm,
            CanvasModMode::RingMod,
            CanvasModMode::PhaseMod,
        ];
        let operator_enabled = [true; FM_CANVAS_OPERATOR_COUNT];
        let operator_levels = [0.92, 0.84, 0.78, 0.70, 0.64, 0.58, 0.52, 0.46];
        let mut mod_depths = [[0.0_f32; FM_CANVAS_OPERATOR_COUNT]; FM_CANVAS_OPERATOR_COUNT];
        for (row, row_vals) in mod_depths.iter_mut().enumerate() {
            for (col, slot) in row_vals.iter_mut().enumerate() {
                if row == col {
                    *slot = 1.25 + (row as f32) * 0.22;
                } else {
                    let sign = if (row + col) % 3 == 0 {
                        -1.0_f32
                    } else {
                        1.0_f32
                    };
                    let mag = 0.45 + (((row * 5 + col * 3) % 7) as f32) * 0.38;
                    *slot = (sign * mag).clamp(FM_MATRIX_DEPTH_MIN, FM_MATRIX_DEPTH_MAX);
                }
            }
        }
        let carrier_mix = [0.95, 0.72, 0.86, 0.44, 0.68, 0.36, 0.54, 0.28];

        let mut harmonic_amplitudes = [0.0_f32; FM_CANVAS_HARMONIC_COUNT];
        let mut harmonic_live_amps = [0.0_f32; FM_CANVAS_HARMONIC_COUNT];
        for idx in 0..FM_CANVAS_HARMONIC_COUNT {
            let k = (idx + 1) as f32;
            let rolloff = 1.0 / (k.powf(0.58));
            let ripple = 0.55 + 0.45 * (k * 0.37).sin().abs();
            let base = (rolloff * ripple * 1.15).clamp(0.08, 1.0);
            harmonic_amplitudes[idx] = base;
            let live_mod = 0.68 + 0.30 * (k * 0.23 + 0.8).cos().abs();
            harmonic_live_amps[idx] = (base * live_mod).clamp(0.05, 1.0);
        }

        let mut lissajous_x = [0.0_f32; FM_CANVAS_LISSAJOUS_POINTS];
        let mut lissajous_y = [0.0_f32; FM_CANVAS_LISSAJOUS_POINTS];
        let tau = core::f32::consts::TAU;
        for idx in 0..FM_CANVAS_LISSAJOUS_POINTS {
            let t = (idx as f32) / (FM_CANVAS_LISSAJOUS_POINTS as f32);
            let a = tau * t;
            lissajous_x[idx] = (3.0 * a + 0.45).sin() * 0.86;
            lissajous_y[idx] = (2.0 * a).sin() * 0.82;
        }

        Self {
            theme_id,
            selected_operator: 0,
            hovered_cell: Some((2, 4)),
            operator_modes,
            operator_enabled,
            operator_levels,
            mod_depths,
            carrier_mix,
            harmonic_amplitudes,
            harmonic_live_amps,
            prism_amount: 0.28,
            formant_shift_semitones: 4.5,
            formant_q: 3.4,
            active_voices: 14,
            peak_db_l: -3.2,
            peak_db_r: -2.8,
            lissajous_x,
            lissajous_y,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FmCanvasIntent {
    SelectOperator(u8),
    CycleOperatorModMode(u8),
    SetMatrixDepth { src: u8, dst: u8, depth: f32 },
    SetCarrierMix { op: u8, mix: f32 },
    PaintHarmonicBin { index: u8, amplitude: f32 },
    SetFormantShiftSemitones(f32),
    SetPrismAmount(f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FmCanvasLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub matrix_layout: MatrixGridLayout,
    pub harmonic_layout: HarmonicCanvasLayout,
    pub scope_layout: LissajousScopeLayout,
}

impl FmCanvasLayout {
    #[must_use]
    pub fn compute(width: f32, height: f32) -> Self {
        let w = width.max(640.0);
        let h = height.max(480.0);
        let pad = 12.0_f32;
        let gap = 10.0_f32;
        let header_h = 54.0_f32;

        let root_rect = Rect::new(0.0, 0.0, w, h);
        let header_rect = Rect::new(pad, pad, w - pad * 2.0, header_h);

        let body_y = pad + header_h + gap;
        let body_h = (h - body_y - pad).max(200.0);
        let body_w = (w - pad * 2.0).max(400.0);

        let left_w = ((body_w - gap) * 0.47).round();
        let right_w = (body_w - gap - left_w).max(200.0);
        let right_x = pad + left_w + gap;

        let matrix_rect = Rect::new(pad, body_y, left_w, body_h);
        let harmonic_h = ((body_h - gap) * 0.58).round();
        let scope_h = (body_h - gap - harmonic_h).max(120.0);

        let harmonic_rect = Rect::new(right_x, body_y, right_w, harmonic_h);
        let scope_rect = Rect::new(right_x, body_y + harmonic_h + gap, right_w, scope_h);

        Self {
            root_rect,
            header_rect,
            matrix_layout: MatrixGridLayout::compute(matrix_rect),
            harmonic_layout: HarmonicCanvasLayout::compute(harmonic_rect),
            scope_layout: LissajousScopeLayout::compute(scope_rect),
        }
    }

    #[must_use]
    pub fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
        x >= rect.origin.x
            && x <= rect.origin.x + rect.size.x
            && y >= rect.origin.y
            && y <= rect.origin.y + rect.size.y
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FmCanvasRenderStats {
    pub header_primitives: usize,
    pub matrix_stats: MatrixGridStats,
    pub harmonic_stats: HarmonicCanvasStats,
    pub scope_stats: LissajousScopeStats,
    pub total_primitives: usize,
}

pub fn apply_fm_canvas_intent(state: &mut FmMatrixHarmonicCanvasState, intent: FmCanvasIntent) {
    match intent {
        FmCanvasIntent::SelectOperator(op) => {
            let idx = (op as usize).min(FM_CANVAS_OPERATOR_COUNT - 1) as u8;
            state.selected_operator = idx;
        }
        FmCanvasIntent::CycleOperatorModMode(op) => {
            let idx = (op as usize).min(FM_CANVAS_OPERATOR_COUNT - 1);
            state.operator_modes[idx] = state.operator_modes[idx].next();
        }
        FmCanvasIntent::SetMatrixDepth { src, dst, depth } => {
            let r = (src as usize).min(FM_CANVAS_OPERATOR_COUNT - 1);
            let c = (dst as usize).min(FM_CANVAS_OPERATOR_COUNT - 1);
            let clean = if depth.is_finite() {
                depth.clamp(FM_MATRIX_DEPTH_MIN, FM_MATRIX_DEPTH_MAX)
            } else {
                0.0
            };
            state.mod_depths[r][c] = clean;
        }
        FmCanvasIntent::SetCarrierMix { op, mix } => {
            let idx = (op as usize).min(FM_CANVAS_OPERATOR_COUNT - 1);
            let clean = if mix.is_finite() {
                mix.clamp(0.0, 1.0)
            } else {
                0.0
            };
            state.carrier_mix[idx] = clean;
        }
        FmCanvasIntent::PaintHarmonicBin { index, amplitude } => {
            let idx = (index as usize).min(FM_CANVAS_HARMONIC_COUNT - 1);
            let clean = if amplitude.is_finite() {
                amplitude.clamp(0.0, 1.0)
            } else {
                0.0
            };
            state.harmonic_amplitudes[idx] = clean;
        }
        FmCanvasIntent::SetFormantShiftSemitones(st) => {
            let clean = if st.is_finite() {
                st.clamp(FORMANT_SHIFT_MIN_SEMITONES, FORMANT_SHIFT_MAX_SEMITONES)
            } else {
                0.0
            };
            state.formant_shift_semitones = clean;
        }
        FmCanvasIntent::SetPrismAmount(prism) => {
            let clean = if prism.is_finite() {
                prism.clamp(-1.0, 1.0)
            } else {
                0.0
            };
            state.prism_amount = clean;
        }
    }
}

#[must_use]
pub fn render_fm_matrix_harmonic_canvas_with_stats(
    state: &FmMatrixHarmonicCanvasState,
    width: f32,
    height: f32,
) -> (Vec<Draw2dCommand>, FmCanvasRenderStats) {
    let layout = FmCanvasLayout::compute(width, height);
    let colors = FmCanvasColors::for_theme(state.theme_id);
    let mut cmds = Vec::with_capacity(FM_CANVAS_MAX_PRIMITIVES);

    let header_start = cmds.len();
    push_header(&mut cmds, state, &layout, &colors);
    let header_primitives = cmds.len().saturating_sub(header_start);

    let matrix_stats = push_matrix_grid(&mut cmds, state, &layout.matrix_layout, &colors);
    let harmonic_stats = push_harmonic_canvas(&mut cmds, state, &layout.harmonic_layout, &colors);
    let scope_stats = push_lissajous_scope(&mut cmds, state, &layout.scope_layout, &colors);

    cmds.truncate(FM_CANVAS_MAX_PRIMITIVES);
    let total_primitives = cmds.len();

    (
        cmds,
        FmCanvasRenderStats {
            header_primitives,
            matrix_stats,
            harmonic_stats,
            scope_stats,
            total_primitives,
        },
    )
}

#[must_use]
pub fn render_fm_matrix_harmonic_canvas(
    state: &FmMatrixHarmonicCanvasState,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    render_fm_matrix_harmonic_canvas_with_stats(state, width, height).0
}

#[must_use]
pub fn hit_test_fm_canvas(
    state: &FmMatrixHarmonicCanvasState,
    width: f32,
    height: f32,
    x: f32,
    y: f32,
) -> Option<FmCanvasIntent> {
    let layout = FmCanvasLayout::compute(width, height);
    if let Some(intent) = hit_test_matrix_grid(state, &layout.matrix_layout, x, y) {
        return Some(intent);
    }
    if let Some(intent) = hit_test_harmonic_canvas(state, &layout.harmonic_layout, x, y) {
        return Some(intent);
    }
    None
}

pub fn build_fm_matrix_harmonic_canvas_view(
    state: &FmMatrixHarmonicCanvasState,
    width: f32,
    height: f32,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let layout = FmCanvasLayout::compute(width, height);
    let colors = FmCanvasColors::for_theme(state.theme_id);
    let (cmds, stats) = render_fm_matrix_harmonic_canvas_with_stats(state, width, height);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_rect.size.x))
        .height(Dim::px(layout.root_rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_FM_CANVAS_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_FM_CANVAS_DRAW,
            Some(Vec2::new(layout.root_rect.size.x, layout.root_rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_FM_CANVAS_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_FM_CANVAS_DRAW, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}

pub struct FmMatrixHarmonicCanvasHarnessApp {
    pub state: FmMatrixHarmonicCanvasState,
    pub width: f32,
    pub height: f32,
}

impl FmMatrixHarmonicCanvasHarnessApp {
    #[must_use]
    pub fn new(state: FmMatrixHarmonicCanvasState, width: f32, height: f32) -> Self {
        Self {
            state,
            width,
            height,
        }
    }
}

impl Application for FmMatrixHarmonicCanvasHarnessApp {
    type State = FmMatrixHarmonicCanvasState;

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
        let _ = build_fm_matrix_harmonic_canvas_view(state, self.width, self.height, builder);
    }
}

fn push_header(
    cmds: &mut Vec<Draw2dCommand>,
    state: &FmMatrixHarmonicCanvasState,
    layout: &FmCanvasLayout,
    colors: &FmCanvasColors,
) {
    cmds.push(Draw2dCommand::Rect {
        rect: layout.root_rect,
        fill: FmCanvasColors::draw2d(colors.canvas_bg),
        stroke: FmCanvasColors::draw2d(colors.canvas_bg),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.header_rect,
        radii: [8.0; 4],
        fill: FmCanvasColors::draw2d(colors.panel_bg),
        stroke: FmCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let hx = layout.header_rect.origin.x;
    let hy = layout.header_rect.origin.y;
    let hw = layout.header_rect.size.x;

    cmds.push(Draw2dCommand::text(
        Rect::new(hx + 14.0, hy + 8.0, 280.0, 18.0),
        COPY_VIEW_TITLE,
        14.0,
        FmCanvasColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(hx + 14.0, hy + 29.0, 420.0, 14.0),
        COPY_VIEW_SUBTITLE,
        10.5,
        FmCanvasColors::draw2d(colors.text_secondary),
    ));

    let badge_h = 26.0_f32;
    let badge_y = hy + 14.0;

    let theme_w = 104.0_f32;
    let theme_rect = Rect::new(hx + hw - theme_w - 12.0, badge_y, theme_w, badge_h);
    push_pill(
        cmds,
        theme_rect,
        colors.card_bg,
        colors.control_border,
        colors.text_primary,
        theme_name_zh(state.theme_id),
        11.0,
    );

    let voices_w = 116.0_f32;
    let voices_rect = Rect::new(
        theme_rect.origin.x - voices_w - 8.0,
        badge_y,
        voices_w,
        badge_h,
    );
    let voices_text = format_active_voices_zh(state.active_voices, FM_CANVAS_MAX_VOICES);
    push_pill(
        cmds,
        voices_rect,
        colors.card_bg,
        colors.border_strong,
        colors.text_primary,
        &voices_text,
        11.0,
    );

    let sel_op = (state.selected_operator as usize).min(FM_CANVAS_OPERATOR_COUNT - 1);
    let sel_mode = state.operator_modes[sel_op];
    let sel_text = format_selected_op_badge_zh(sel_op as u8, sel_mode);
    let sel_w = 152.0_f32;
    let sel_rect = Rect::new(voices_rect.origin.x - sel_w - 8.0, badge_y, sel_w, badge_h);
    let sel_fg = colors.best_readable_text_on(colors.accent_primary);
    push_pill(
        cmds,
        sel_rect,
        colors.accent_primary,
        colors.focus_ring,
        sel_fg,
        &sel_text,
        11.0,
    );
}

pub(crate) fn push_pill(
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
        fill: FmCanvasColors::draw2d(fill),
        stroke: FmCanvasColors::draw2d(stroke),
        stroke_width: 1.0,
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
        FmCanvasColors::draw2d(text_color),
    ));
}
