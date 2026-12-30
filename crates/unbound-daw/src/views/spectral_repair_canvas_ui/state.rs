use unbound_ui::math::Rect;

use crate::views::spectral_repair_canvas_ui::copy;
use crate::views::studio_theme::ssot::DawThemeId;

pub const SPECTRAL_REPAIR_CANVAS_MAX_PRIMITIVES: usize = 2400;
pub const HEATMAP_MAX_COLS: usize = 44;
pub const HEATMAP_BANDS: usize = 24;
pub const MAX_VISIBLE_STACK_ROWS: usize = 10;
pub const MAX_HARMONIC_PARTIALS: usize = 10;
pub const MAX_LASSO_POINTS: usize = 48;

pub const DEFAULT_MIN_FREQ_HZ: f32 = 20.0;
pub const DEFAULT_MAX_FREQ_HZ: f32 = 20_000.0;
pub const SILENT_FLOOR_DB: f32 = -84.0;
pub const MIN_DIFF_DISPLAY_DB: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpectralToolKind {
    RectangleSelect,
    FreeLasso,
    HarmonicComb,
    CloneStamp,
    BandAudition,
}

impl SpectralToolKind {
    pub const ALL: [Self; 5] = [
        Self::RectangleSelect,
        Self::FreeLasso,
        Self::HarmonicComb,
        Self::CloneStamp,
        Self::BandAudition,
    ];

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::RectangleSelect => copy::TOOL_RECTANGLE_SELECT,
            Self::FreeLasso => copy::TOOL_FREE_LASSO,
            Self::HarmonicComb => copy::TOOL_HARMONIC_COMB,
            Self::CloneStamp => copy::TOOL_CLONE_STAMP,
            Self::BandAudition => copy::TOOL_BAND_AUDITION,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpectrogramPreviewMode {
    Repaired,
    Original,
    DifferenceHeatmap,
}

impl SpectrogramPreviewMode {
    pub const ALL: [Self; 3] = [Self::Repaired, Self::Original, Self::DifferenceHeatmap];

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Repaired => copy::PREVIEW_REPAIRED,
            Self::Original => copy::PREVIEW_ORIGINAL,
            Self::DifferenceHeatmap => copy::PREVIEW_DIFFERENCE,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RepairStackRowVm {
    pub id: u32,
    pub label_zh: &'static str,
    pub enabled: bool,
    pub attenuation_db: f32,
    pub freq_range_label: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpectralSelectionRect {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

impl SpectralSelectionRect {
    pub fn normalized(self) -> Self {
        let ax = clamp_unit(self.x0);
        let bx = clamp_unit(self.x1);
        let ay = clamp_unit(self.y0);
        let by = clamp_unit(self.y1);
        Self {
            x0: ax.min(bx),
            y0: ay.min(by),
            x1: ax.max(bx),
            y1: ay.max(by),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SpectralRepairCanvasState {
    pub theme_id: DawThemeId,
    pub active_tool: SpectralToolKind,
    pub preview_mode: SpectrogramPreviewMode,
    pub before_db: [[f32; HEATMAP_BANDS]; HEATMAP_MAX_COLS],
    pub after_db: [[f32; HEATMAP_BANDS]; HEATMAP_MAX_COLS],
    pub duration_secs: f32,
    pub min_freq_hz: f32,
    pub max_freq_hz: f32,
    pub selection_rect: Option<SpectralSelectionRect>,
    pub lasso_points: Vec<(f32, f32)>,
    pub harmonic_fundamental_hz: f32,
    pub harmonic_partials: usize,
    pub audition_band_hz: Option<(f32, f32)>,
    pub stack_rows: Vec<RepairStackRowVm>,
    pub can_undo: bool,
    pub can_redo: bool,
    pub snr_improvement_db: f32,
    pub applied_count: u32,
    pub pointer_dragging: bool,
    pub drag_anchor: Option<(f32, f32)>,
}

impl SpectralRepairCanvasState {
    pub fn studio_showcase(theme_id: DawThemeId) -> Self {
        let mut before_db = [[-96.0_f32; HEATMAP_BANDS]; HEATMAP_MAX_COLS];
        let mut after_db = [[-96.0_f32; HEATMAP_BANDS]; HEATMAP_MAX_COLS];

        for (col, before_col) in before_db.iter_mut().enumerate() {
            let t = col as f32 / (HEATMAP_MAX_COLS - 1) as f32;
            for (band, cell_before) in before_col.iter_mut().enumerate() {
                let f_norm = band as f32 / (HEATMAP_BANDS - 1) as f32;
                let base_bed =
                    -74.0 + 18.0 * (1.0 - f_norm) + 8.0 * (t * std::f32::consts::TAU).sin();
                let harmonic_ridge = if band == 3 || band == 6 || band == 9 || band == 12 {
                    19.0 + 7.0 * (t * 12.566_371 + band as f32 * 0.4).cos()
                } else {
                    0.0
                };
                let hum_artifact = if band == 1 || band == 2 { 16.0 } else { 0.0 };
                let click_spike = if col == 11 || col == 27 || col == 36 {
                    22.0 * (0.4 + 0.6 * f_norm)
                } else {
                    0.0
                };
                let raw_before =
                    (base_bed + harmonic_ridge + hum_artifact + click_spike).clamp(-96.0, -3.0);
                *cell_before = raw_before;

                let hum_reduction = if band == 1 || band == 2 { 14.5 } else { 0.0 };
                let click_reduction = if col == 11 || col == 27 || col == 36 {
                    18.0 * (0.4 + 0.6 * f_norm)
                } else {
                    0.0
                };
                let denoise = if band > 13 { 6.5 } else { 3.0 };
                let repaired =
                    (raw_before - hum_reduction - click_reduction - denoise).clamp(-96.0, -3.0);
                after_db[col][band] = repaired;
            }
        }

        let lasso_points = vec![
            (0.56, 0.22),
            (0.62, 0.16),
            (0.70, 0.18),
            (0.74, 0.28),
            (0.68, 0.36),
            (0.60, 0.34),
            (0.55, 0.28),
        ];

        let stack_rows = vec![
            RepairStackRowVm {
                id: 1,
                label_zh: copy::OP_DEHUM,
                enabled: true,
                attenuation_db: -14.5,
                freq_range_label: "50-150 Hz".to_string(),
            },
            RepairStackRowVm {
                id: 2,
                label_zh: copy::OP_DECLICK,
                enabled: true,
                attenuation_db: -18.0,
                freq_range_label: "1.2-16 kHz".to_string(),
            },
            RepairStackRowVm {
                id: 3,
                label_zh: copy::OP_SPECTRAL_DENOISE,
                enabled: true,
                attenuation_db: -6.5,
                freq_range_label: "2.4-20 kHz".to_string(),
            },
            RepairStackRowVm {
                id: 4,
                label_zh: copy::OP_DECLIP,
                enabled: false,
                attenuation_db: -3.2,
                freq_range_label: "800-8 kHz".to_string(),
            },
            RepairStackRowVm {
                id: 5,
                label_zh: copy::OP_ATTENUATION,
                enabled: true,
                attenuation_db: -9.0,
                freq_range_label: "320-640 Hz".to_string(),
            },
        ];

        Self {
            theme_id,
            active_tool: SpectralToolKind::RectangleSelect,
            preview_mode: SpectrogramPreviewMode::Repaired,
            before_db,
            after_db,
            duration_secs: 12.0,
            min_freq_hz: DEFAULT_MIN_FREQ_HZ,
            max_freq_hz: DEFAULT_MAX_FREQ_HZ,
            selection_rect: Some(SpectralSelectionRect {
                x0: 0.18,
                y0: 0.34,
                x1: 0.44,
                y1: 0.72,
            }),
            lasso_points,
            harmonic_fundamental_hz: 220.0,
            harmonic_partials: 8,
            audition_band_hz: Some((1_000.0, 4_200.0)),
            stack_rows,
            can_undo: true,
            can_redo: true,
            snr_improvement_db: 11.4,
            applied_count: 4,
            pointer_dragging: false,
            drag_anchor: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum SpectralRepairCanvasAction {
    SelectTool(SpectralToolKind),
    SetPreviewMode(SpectrogramPreviewMode),
    ApplyRepair,
    Undo,
    Redo,
    ToggleStackRow(usize),
    SetSelectionRect(Option<SpectralSelectionRect>),
    SetAuditionBand(Option<(f32, f32)>),
    SetTheme(DawThemeId),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SpectralCanvasRenderStats {
    pub total_primitives: usize,
    pub heatmap_primitives: usize,
    pub overlay_primitives: usize,
    pub panel_primitives: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerPhase {
    Down,
    Move,
    Up,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpectralCanvasHitTarget {
    ToolButton(SpectralToolKind),
    PreviewModeButton(SpectrogramPreviewMode),
    ApplyRepairButton,
    UndoBadge,
    RedoBadge,
    StackRowToggle(usize),
    SpectrogramPlot,
    None,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SpectralCanvasLayout {
    pub canvas: Rect,
    pub toolbar: Rect,
    pub plot: Rect,
    pub axis_left: Rect,
    pub axis_bottom: Rect,
    pub sidebar: Rect,
    pub tool_rects: [Rect; 5],
    pub preview_rects: [Rect; 3],
    pub apply_button: Rect,
    pub undo_rect: Rect,
    pub redo_rect: Rect,
    pub stack_row_rects: Vec<Rect>,
    pub snr_card_rect: Rect,
}

impl SpectralCanvasLayout {
    pub fn compute(width_px: f32, height_px: f32) -> Self {
        let w = sanitize_dim(width_px, 1280.0).max(320.0);
        let h = sanitize_dim(height_px, 800.0).max(240.0);
        let pad = 12.0_f32;
        let toolbar_h = 46.0_f32;
        let sidebar_w = (w * 0.25).clamp(220.0, 310.0);
        let axis_left_w = 58.0_f32;
        let axis_bottom_h = 28.0_f32;

        let canvas = Rect::new(0.0, 0.0, w, h);
        let toolbar = Rect::new(pad, pad, (w - pad * 2.0).max(60.0), toolbar_h);

        let content_top = toolbar.origin.y + toolbar.size.y + pad;
        let content_h = (h - content_top - pad).max(80.0);
        let sidebar_x = (w - pad - sidebar_w).max(pad + axis_left_w + 80.0);
        let actual_sidebar_w = (w - pad - sidebar_x).max(60.0);
        let sidebar = Rect::new(sidebar_x, content_top, actual_sidebar_w, content_h);

        let plot_area_w = (sidebar.origin.x - pad - pad).max(100.0);
        let axis_left = Rect::new(
            pad,
            content_top,
            axis_left_w.min(plot_area_w * 0.35),
            (content_h - axis_bottom_h).max(40.0),
        );
        let plot_x = axis_left.origin.x + axis_left.size.x;
        let plot_w = (plot_area_w - axis_left.size.x).max(40.0);
        let plot_h = (content_h - axis_bottom_h).max(40.0);
        let plot = Rect::new(plot_x, content_top, plot_w, plot_h);
        let axis_bottom = Rect::new(
            plot.origin.x,
            plot.origin.y + plot.size.y,
            plot.size.x,
            axis_bottom_h,
        );

        let btn_h = (toolbar.size.y - 12.0).max(20.0);
        let btn_y = toolbar.origin.y + (toolbar.size.y - btn_h) * 0.5;
        let title_reserve = 148.0_f32.min(toolbar.size.x * 0.22);
        let apply_w = 88.0_f32.min(toolbar.size.x * 0.14);
        let tool_gap = 6.0_f32;
        let usable_w = (toolbar.size.x - title_reserve - apply_w - 28.0).max(160.0);
        let tool_w = (usable_w * 0.112).clamp(48.0, 90.0);
        let preview_w = (usable_w * 0.105).clamp(48.0, 82.0);

        let mut cursor_x = toolbar.origin.x + title_reserve;
        let mut tool_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); 5];
        for slot in &mut tool_rects {
            *slot = Rect::new(cursor_x, btn_y, tool_w, btn_h);
            cursor_x += tool_w + tool_gap;
        }

        cursor_x += 10.0;
        let mut preview_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); 3];
        for slot in &mut preview_rects {
            *slot = Rect::new(cursor_x, btn_y, preview_w, btn_h);
            cursor_x += preview_w + tool_gap;
        }

        let apply_button = Rect::new(
            (toolbar.origin.x + toolbar.size.x - apply_w - 8.0).max(cursor_x + 4.0),
            btn_y,
            apply_w,
            btn_h,
        );

        let inner_x = sidebar.origin.x + 12.0;
        let inner_w = (sidebar.size.x - 24.0).max(40.0);
        let header_y = sidebar.origin.y + 42.0;
        let badge_w = ((inner_w - 8.0) * 0.5).max(20.0);
        let undo_rect = Rect::new(inner_x, header_y, badge_w, 26.0);
        let redo_rect = Rect::new(inner_x + badge_w + 8.0, header_y, badge_w, 26.0);

        let snr_h = 62.0_f32;
        let snr_card_rect = Rect::new(
            inner_x,
            (sidebar.origin.y + sidebar.size.y - snr_h - 12.0).max(header_y + 38.0),
            inner_w,
            snr_h,
        );

        let rows_top = header_y + 38.0;
        let rows_avail = (snr_card_rect.origin.y - rows_top - 10.0).max(0.0);
        let row_h = 40.0_f32;
        let row_gap = 6.0_f32;
        let mut stack_row_rects = Vec::with_capacity(MAX_VISIBLE_STACK_ROWS);
        for idx in 0..MAX_VISIBLE_STACK_ROWS {
            let ry = rows_top + idx as f32 * (row_h + row_gap);
            if ry + row_h <= rows_top + rows_avail + 0.5 {
                stack_row_rects.push(Rect::new(inner_x, ry, inner_w, row_h));
            }
        }

        Self {
            canvas,
            toolbar,
            plot,
            axis_left,
            axis_bottom,
            sidebar,
            tool_rects,
            preview_rects,
            apply_button,
            undo_rect,
            redo_rect,
            stack_row_rects,
            snr_card_rect,
        }
    }
}

pub fn sanitize_dim(value: f32, fallback: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        fallback
    }
}

pub fn clamp_unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

pub fn clamp_f32(value: f32, min_v: f32, max_v: f32) -> f32 {
    let safe_min = if min_v.is_finite() { min_v } else { 0.0 };
    let safe_max = if max_v.is_finite() {
        max_v.max(safe_min)
    } else {
        safe_min
    };
    if value.is_finite() {
        value.clamp(safe_min, safe_max)
    } else {
        safe_min
    }
}

pub fn freq_to_y(freq_hz: f32, min_freq_hz: f32, max_freq_hz: f32, plot: Rect) -> f32 {
    let lo = sanitize_dim(min_freq_hz, DEFAULT_MIN_FREQ_HZ);
    let hi = sanitize_dim(max_freq_hz, DEFAULT_MAX_FREQ_HZ).max(lo * 1.1);
    let safe_freq = clamp_f32(freq_hz, lo, hi);
    let log_lo = lo.ln();
    let log_hi = hi.ln();
    let denom = (log_hi - log_lo).max(1e-5);
    let norm = ((safe_freq.ln() - log_lo) / denom).clamp(0.0, 1.0);
    let y = plot.origin.y + plot.size.y * (1.0 - norm);
    clamp_f32(y, plot.origin.y, plot.origin.y + plot.size.y)
}

pub fn y_to_freq(y_px: f32, min_freq_hz: f32, max_freq_hz: f32, plot: Rect) -> f32 {
    let lo = sanitize_dim(min_freq_hz, DEFAULT_MIN_FREQ_HZ);
    let hi = sanitize_dim(max_freq_hz, DEFAULT_MAX_FREQ_HZ).max(lo * 1.1);
    let plot_h = plot.size.y.max(1.0);
    let safe_y = clamp_f32(y_px, plot.origin.y, plot.origin.y + plot_h);
    let norm = (1.0 - (safe_y - plot.origin.y) / plot_h).clamp(0.0, 1.0);
    let log_lo = lo.ln();
    let log_hi = hi.ln();
    (log_lo + norm * (log_hi - log_lo)).exp().clamp(lo, hi)
}

fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    if !x.is_finite() || !y.is_finite() {
        return false;
    }
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}

pub fn hit_test_spectral_repair_canvas(
    layout: &SpectralCanvasLayout,
    x_px: f32,
    y_px: f32,
) -> SpectralCanvasHitTarget {
    if !x_px.is_finite() || !y_px.is_finite() {
        return SpectralCanvasHitTarget::None;
    }
    for (idx, rect) in layout.tool_rects.iter().enumerate() {
        if rect_contains(*rect, x_px, y_px) {
            return SpectralCanvasHitTarget::ToolButton(SpectralToolKind::ALL[idx]);
        }
    }
    for (idx, rect) in layout.preview_rects.iter().enumerate() {
        if rect_contains(*rect, x_px, y_px) {
            return SpectralCanvasHitTarget::PreviewModeButton(SpectrogramPreviewMode::ALL[idx]);
        }
    }
    if rect_contains(layout.apply_button, x_px, y_px) {
        return SpectralCanvasHitTarget::ApplyRepairButton;
    }
    if rect_contains(layout.undo_rect, x_px, y_px) {
        return SpectralCanvasHitTarget::UndoBadge;
    }
    if rect_contains(layout.redo_rect, x_px, y_px) {
        return SpectralCanvasHitTarget::RedoBadge;
    }
    for (idx, rect) in layout.stack_row_rects.iter().enumerate() {
        if rect_contains(*rect, x_px, y_px) {
            return SpectralCanvasHitTarget::StackRowToggle(idx);
        }
    }
    if rect_contains(layout.plot, x_px, y_px) {
        return SpectralCanvasHitTarget::SpectrogramPlot;
    }
    SpectralCanvasHitTarget::None
}

pub fn handle_pointer_event(
    state: &mut SpectralRepairCanvasState,
    layout: &SpectralCanvasLayout,
    phase: PointerPhase,
    x_px: f32,
    y_px: f32,
) -> Option<SpectralRepairCanvasAction> {
    if !x_px.is_finite() || !y_px.is_finite() {
        state.pointer_dragging = false;
        state.drag_anchor = None;
        return None;
    }

    match phase {
        PointerPhase::Down => {
            let target = hit_test_spectral_repair_canvas(layout, x_px, y_px);
            match target {
                SpectralCanvasHitTarget::ToolButton(tool) => {
                    let action = SpectralRepairCanvasAction::SelectTool(tool);
                    apply_spectral_repair_canvas_action(state, action.clone());
                    Some(action)
                }
                SpectralCanvasHitTarget::PreviewModeButton(mode) => {
                    let action = SpectralRepairCanvasAction::SetPreviewMode(mode);
                    apply_spectral_repair_canvas_action(state, action.clone());
                    Some(action)
                }
                SpectralCanvasHitTarget::ApplyRepairButton => {
                    let action = SpectralRepairCanvasAction::ApplyRepair;
                    apply_spectral_repair_canvas_action(state, action.clone());
                    Some(action)
                }
                SpectralCanvasHitTarget::UndoBadge => {
                    let action = SpectralRepairCanvasAction::Undo;
                    apply_spectral_repair_canvas_action(state, action.clone());
                    Some(action)
                }
                SpectralCanvasHitTarget::RedoBadge => {
                    let action = SpectralRepairCanvasAction::Redo;
                    apply_spectral_repair_canvas_action(state, action.clone());
                    Some(action)
                }
                SpectralCanvasHitTarget::StackRowToggle(idx) => {
                    if idx < state.stack_rows.len() {
                        let action = SpectralRepairCanvasAction::ToggleStackRow(idx);
                        apply_spectral_repair_canvas_action(state, action.clone());
                        Some(action)
                    } else {
                        None
                    }
                }
                SpectralCanvasHitTarget::SpectrogramPlot => {
                    let nx =
                        clamp_unit((x_px - layout.plot.origin.x) / layout.plot.size.x.max(1.0));
                    let ny =
                        clamp_unit((y_px - layout.plot.origin.y) / layout.plot.size.y.max(1.0));
                    state.pointer_dragging = true;
                    state.drag_anchor = Some((nx, ny));
                    if state.active_tool == SpectralToolKind::BandAudition {
                        let f_center =
                            y_to_freq(y_px, state.min_freq_hz, state.max_freq_hz, layout.plot);
                        let lo = (f_center * 0.65).max(state.min_freq_hz);
                        let hi = (f_center * 1.55).min(state.max_freq_hz);
                        let action = SpectralRepairCanvasAction::SetAuditionBand(Some((lo, hi)));
                        apply_spectral_repair_canvas_action(state, action.clone());
                        Some(action)
                    } else {
                        None
                    }
                }
                SpectralCanvasHitTarget::None => None,
            }
        }
        PointerPhase::Move => {
            if !state.pointer_dragging {
                return None;
            }
            let (ax, ay) = state.drag_anchor?;
            let nx = clamp_unit((x_px - layout.plot.origin.x) / layout.plot.size.x.max(1.0));
            let ny = clamp_unit((y_px - layout.plot.origin.y) / layout.plot.size.y.max(1.0));
            match state.active_tool {
                SpectralToolKind::RectangleSelect | SpectralToolKind::CloneStamp => {
                    let rect = SpectralSelectionRect {
                        x0: ax,
                        y0: ay,
                        x1: nx,
                        y1: ny,
                    }
                    .normalized();
                    let action = SpectralRepairCanvasAction::SetSelectionRect(Some(rect));
                    apply_spectral_repair_canvas_action(state, action.clone());
                    Some(action)
                }
                SpectralToolKind::FreeLasso => {
                    if state.lasso_points.len() < MAX_LASSO_POINTS {
                        state.lasso_points.push((nx, ny));
                    }
                    None
                }
                SpectralToolKind::HarmonicComb => {
                    state.harmonic_fundamental_hz =
                        y_to_freq(y_px, state.min_freq_hz, state.max_freq_hz, layout.plot);
                    None
                }
                SpectralToolKind::BandAudition => {
                    let f0 = y_to_freq(
                        layout.plot.origin.y + ay * layout.plot.size.y,
                        state.min_freq_hz,
                        state.max_freq_hz,
                        layout.plot,
                    );
                    let f1 = y_to_freq(y_px, state.min_freq_hz, state.max_freq_hz, layout.plot);
                    let lo = f0.min(f1);
                    let hi = f0.max(f1).max(lo * 1.05).min(state.max_freq_hz);
                    let action = SpectralRepairCanvasAction::SetAuditionBand(Some((lo, hi)));
                    apply_spectral_repair_canvas_action(state, action.clone());
                    Some(action)
                }
            }
        }
        PointerPhase::Up => {
            state.pointer_dragging = false;
            state.drag_anchor = None;
            None
        }
    }
}

pub fn apply_spectral_repair_canvas_action(
    state: &mut SpectralRepairCanvasState,
    action: SpectralRepairCanvasAction,
) {
    match action {
        SpectralRepairCanvasAction::SelectTool(tool) => {
            state.active_tool = tool;
        }
        SpectralRepairCanvasAction::SetPreviewMode(mode) => {
            state.preview_mode = mode;
        }
        SpectralRepairCanvasAction::ApplyRepair => {
            state.applied_count = state.applied_count.saturating_add(1);
            state.can_undo = true;
            state.snr_improvement_db = (state.snr_improvement_db + 0.6).min(36.0);
        }
        SpectralRepairCanvasAction::Undo => {
            if state.can_undo {
                state.applied_count = state.applied_count.saturating_sub(1);
                state.can_redo = true;
                if state.applied_count == 0 {
                    state.can_undo = false;
                }
            }
        }
        SpectralRepairCanvasAction::Redo => {
            if state.can_redo {
                state.applied_count = state.applied_count.saturating_add(1);
                state.can_undo = true;
            }
        }
        SpectralRepairCanvasAction::ToggleStackRow(idx) => {
            if let Some(row) = state.stack_rows.get_mut(idx) {
                row.enabled = !row.enabled;
            }
        }
        SpectralRepairCanvasAction::SetSelectionRect(rect) => {
            state.selection_rect = rect.map(SpectralSelectionRect::normalized);
        }
        SpectralRepairCanvasAction::SetAuditionBand(band) => {
            state.audition_band_hz = band.map(|(a, b)| {
                let lo = clamp_f32(a.min(b), state.min_freq_hz, state.max_freq_hz);
                let hi = clamp_f32(a.max(b), lo, state.max_freq_hz);
                (lo, hi)
            });
        }
        SpectralRepairCanvasAction::SetTheme(theme_id) => {
            state.theme_id = theme_id;
        }
    }
}
