use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::score_page_preview_ui::copy::{
    COPY_ZOOM_100, COPY_ZOOM_150, COPY_ZOOM_FIT_PAGE, COPY_ZOOM_FIT_WIDTH,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const MAX_PREVIEW_DRAW2D_PRIMITIVES: usize = 1150;
pub const DEFAULT_PAGE_WIDTH_MM: f32 = 210.0;
pub const DEFAULT_PAGE_HEIGHT_MM: f32 = 297.0;
pub const DEFAULT_MARGIN_TOP_MM: f32 = 16.0;
pub const DEFAULT_MARGIN_BOTTOM_MM: f32 = 16.0;
pub const DEFAULT_MARGIN_LEFT_MM: f32 = 18.0;
pub const DEFAULT_MARGIN_RIGHT_MM: f32 = 14.0;
pub const DEFAULT_BINDING_GUTTER_MM: f32 = 4.0;
pub const SYSTEMS_PER_PAGE_DEFAULT: usize = 3;
pub const STAVES_PER_SYSTEM_DEFAULT: usize = 4;
pub const MEASURES_PER_SYSTEM_DEFAULT: usize = 4;
pub const STAFF_LINES_PER_STAVE: usize = 5;

const TOOLBAR_HEIGHT_PX: f32 = 44.0;
const FOOTER_HEIGHT_PX: f32 = 28.0;
const OUTER_PAD_PX: f32 = 16.0;
const BUTTON_HEIGHT_PX: f32 = 26.0;
const BUTTON_GAP_PX: f32 = 6.0;
const BASE_PIXELS_PER_MM: f32 = 2.6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewZoomMode {
    FitPage,
    FitWidth,
    Percent100,
    Percent150,
}

impl PreviewZoomMode {
    pub const ALL: [Self; 4] = [
        Self::FitPage,
        Self::FitWidth,
        Self::Percent100,
        Self::Percent150,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::FitPage => COPY_ZOOM_FIT_PAGE,
            Self::FitWidth => COPY_ZOOM_FIT_WIDTH,
            Self::Percent100 => COPY_ZOOM_100,
            Self::Percent150 => COPY_ZOOM_150,
        }
    }

    #[must_use]
    pub const fn cycle_next(self) -> Self {
        match self {
            Self::FitPage => Self::FitWidth,
            Self::FitWidth => Self::Percent100,
            Self::Percent100 => Self::Percent150,
            Self::Percent150 => Self::FitPage,
        }
    }

    #[must_use]
    pub const fn zoom_in(self) -> Self {
        match self {
            Self::FitPage => Self::FitWidth,
            Self::FitWidth => Self::Percent100,
            Self::Percent100 | Self::Percent150 => Self::Percent150,
        }
    }

    #[must_use]
    pub const fn zoom_out(self) -> Self {
        match self {
            Self::FitPage | Self::FitWidth => Self::FitPage,
            Self::Percent100 => Self::FitWidth,
            Self::Percent150 => Self::Percent100,
        }
    }

    #[must_use]
    pub const fn fixed_multiplier(self) -> Option<f32> {
        match self {
            Self::FitPage | Self::FitWidth => None,
            Self::Percent100 => Some(1.0),
            Self::Percent150 => Some(1.5),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScorePagePreviewState {
    pub current_page: usize,
    pub total_pages: usize,
    pub zoom_mode: PreviewZoomMode,
    pub show_margin_guides: bool,
    pub show_measure_numbers: bool,
    pub active_measure: Option<u32>,
}

impl Default for ScorePagePreviewState {
    fn default() -> Self {
        Self::default_demo()
    }
}

impl ScorePagePreviewState {
    #[must_use]
    pub const fn new(total_pages: usize) -> Self {
        Self {
            current_page: 0,
            total_pages,
            zoom_mode: PreviewZoomMode::FitPage,
            show_margin_guides: true,
            show_measure_numbers: true,
            active_measure: None,
        }
    }

    #[must_use]
    pub const fn default_demo() -> Self {
        Self {
            current_page: 0,
            total_pages: 4,
            zoom_mode: PreviewZoomMode::FitPage,
            show_margin_guides: true,
            show_measure_numbers: true,
            active_measure: Some(1),
        }
    }

    #[must_use]
    pub const fn empty() -> Self {
        Self {
            current_page: 0,
            total_pages: 0,
            zoom_mode: PreviewZoomMode::FitPage,
            show_margin_guides: true,
            show_measure_numbers: true,
            active_measure: None,
        }
    }

    #[must_use]
    pub const fn has_pages(&self) -> bool {
        self.total_pages > 0
    }

    #[must_use]
    pub const fn current_page_one_based(&self) -> usize {
        if self.total_pages == 0 {
            0
        } else {
            let max_idx = self.total_pages - 1;
            if self.current_page > max_idx {
                max_idx + 1
            } else {
                self.current_page + 1
            }
        }
    }

    pub fn clamp_page(&mut self) {
        if self.total_pages == 0 {
            self.current_page = 0;
        } else {
            self.current_page = self.current_page.min(self.total_pages - 1);
        }
    }

    pub fn set_total_pages(&mut self, total_pages: usize) {
        self.total_pages = total_pages;
        self.clamp_page();
    }

    pub fn next_page(&mut self) -> bool {
        if self.total_pages == 0 {
            self.current_page = 0;
            return false;
        }
        let max_idx = self.total_pages - 1;
        if self.current_page < max_idx {
            self.current_page += 1;
            true
        } else {
            self.current_page = max_idx;
            false
        }
    }

    pub fn prev_page(&mut self) -> bool {
        if self.total_pages == 0 {
            self.current_page = 0;
            return false;
        }
        if self.current_page > 0 {
            self.current_page -= 1;
            true
        } else {
            false
        }
    }

    pub fn go_to_page(&mut self, page_index: usize) -> bool {
        if self.total_pages == 0 {
            self.current_page = 0;
            return false;
        }
        let clamped = page_index.min(self.total_pages - 1);
        if clamped != self.current_page {
            self.current_page = clamped;
            true
        } else {
            false
        }
    }

    pub fn set_zoom_mode(&mut self, zoom_mode: PreviewZoomMode) -> bool {
        if self.zoom_mode != zoom_mode {
            self.zoom_mode = zoom_mode;
            true
        } else {
            false
        }
    }

    pub fn toggle_margin_guides(&mut self) {
        self.show_margin_guides = !self.show_margin_guides;
    }

    pub fn toggle_measure_numbers(&mut self) {
        self.show_measure_numbers = !self.show_measure_numbers;
    }

    pub fn set_active_measure(&mut self, measure: Option<u32>) {
        self.active_measure = measure.map(|m| m.max(1));
    }

    #[must_use]
    pub const fn measures_per_page(&self) -> u32 {
        (SYSTEMS_PER_PAGE_DEFAULT * MEASURES_PER_SYSTEM_DEFAULT) as u32
    }

    #[must_use]
    pub fn first_measure_on_current_page(&self) -> u32 {
        if self.total_pages == 0 {
            return 0;
        }
        let page_idx = self.current_page.min(self.total_pages - 1) as u32;
        page_idx.saturating_mul(self.measures_per_page()).saturating_add(1)
    }

    #[must_use]
    pub fn last_measure_on_current_page(&self) -> u32 {
        if self.total_pages == 0 {
            return 0;
        }
        self.first_measure_on_current_page()
            .saturating_add(self.measures_per_page().saturating_sub(1))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScorePreviewDrawBudgetReport {
    pub primitives_emitted: usize,
    pub within_budget: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScorePagePreviewAction {
    PrevPage,
    NextPage,
    GoToPage(usize),
    CycleZoom,
    SetZoom(PreviewZoomMode),
    ToggleMarginGuides,
    ToggleMeasureNumbers,
    SetActiveMeasure(Option<u32>),
}

pub fn apply_preview_action(
    state: &mut ScorePagePreviewState,
    action: ScorePagePreviewAction,
) -> bool {
    match action {
        ScorePagePreviewAction::PrevPage => state.prev_page(),
        ScorePagePreviewAction::NextPage => state.next_page(),
        ScorePagePreviewAction::GoToPage(idx) => state.go_to_page(idx),
        ScorePagePreviewAction::CycleZoom => {
            state.zoom_mode = state.zoom_mode.cycle_next();
            true
        }
        ScorePagePreviewAction::SetZoom(mode) => state.set_zoom_mode(mode),
        ScorePagePreviewAction::ToggleMarginGuides => {
            state.toggle_margin_guides();
            true
        }
        ScorePagePreviewAction::ToggleMeasureNumbers => {
            state.toggle_measure_numbers();
            true
        }
        ScorePagePreviewAction::SetActiveMeasure(measure) => {
            let next = measure.map(|m| m.max(1));
            if state.active_measure != next {
                state.active_measure = next;
                true
            } else {
                false
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScorePagePreviewLayout {
    pub viewport: Rect,
    pub toolbar_rect: Rect,
    pub canvas_rect: Rect,
    pub footer_rect: Rect,
    pub page_rect: Rect,
    pub printable_rect: Rect,
    pub gutter_rect: Rect,
    pub prev_button_rect: Rect,
    pub next_button_rect: Rect,
    pub zoom_button_rect: Rect,
    pub margins_button_rect: Rect,
    pub measures_button_rect: Rect,
    pub pixels_per_mm: f32,
}

impl ScorePagePreviewLayout {
    #[must_use]
    pub fn compute(viewport: Rect, state: &ScorePagePreviewState) -> Self {
        let origin_x = safe_finite(viewport.origin.x, 0.0);
        let origin_y = safe_finite(viewport.origin.y, 0.0);
        let width = safe_finite(viewport.size.x, 0.0).max(0.0);
        let height = safe_finite(viewport.size.y, 0.0).max(0.0);
        let safe_vp = Rect::new(origin_x, origin_y, width, height);

        let toolbar_h = TOOLBAR_HEIGHT_PX.min(height);
        let footer_h = FOOTER_HEIGHT_PX.min((height - toolbar_h).max(0.0));
        let canvas_h = (height - toolbar_h - footer_h).max(0.0);

        let toolbar_rect = Rect::new(origin_x, origin_y, width, toolbar_h);
        let canvas_rect = Rect::new(origin_x, origin_y + toolbar_h, width, canvas_h);
        let footer_rect = Rect::new(origin_x, origin_y + toolbar_h + canvas_h, width, footer_h);

        let btn_y = origin_y + ((toolbar_h - BUTTON_HEIGHT_PX) * 0.5).max(0.0);
        let mut cursor_x = origin_x + width - OUTER_PAD_PX;

        let measures_w = 88.0;
        cursor_x -= measures_w;
        let measures_button_rect = Rect::new(cursor_x, btn_y, measures_w, BUTTON_HEIGHT_PX);

        let margins_w = 88.0;
        cursor_x -= margins_w + BUTTON_GAP_PX;
        let margins_button_rect = Rect::new(cursor_x, btn_y, margins_w, BUTTON_HEIGHT_PX);

        let zoom_w = 78.0;
        cursor_x -= zoom_w + BUTTON_GAP_PX;
        let zoom_button_rect = Rect::new(cursor_x, btn_y, zoom_w, BUTTON_HEIGHT_PX);

        let next_w = 60.0;
        cursor_x -= next_w + BUTTON_GAP_PX;
        let next_button_rect = Rect::new(cursor_x, btn_y, next_w, BUTTON_HEIGHT_PX);

        let prev_w = 60.0;
        cursor_x -= prev_w + BUTTON_GAP_PX;
        let prev_button_rect = Rect::new(cursor_x, btn_y, prev_w, BUTTON_HEIGHT_PX);

        let avail_w = (canvas_rect.size.x - OUTER_PAD_PX * 2.0).max(0.0);
        let avail_h = (canvas_rect.size.y - OUTER_PAD_PX * 2.0).max(0.0);

        let ppm = match state.zoom_mode {
            PreviewZoomMode::FitPage => {
                if avail_w <= 0.0 || avail_h <= 0.0 {
                    0.0
                } else {
                    (avail_w / DEFAULT_PAGE_WIDTH_MM)
                        .min(avail_h / DEFAULT_PAGE_HEIGHT_MM)
                        .max(0.1)
                }
            }
            PreviewZoomMode::FitWidth => {
                if avail_w <= 0.0 {
                    0.0
                } else {
                    (avail_w / DEFAULT_PAGE_WIDTH_MM).max(0.1)
                }
            }
            PreviewZoomMode::Percent100 => BASE_PIXELS_PER_MM,
            PreviewZoomMode::Percent150 => BASE_PIXELS_PER_MM * 1.5,
        };

        let page_w = DEFAULT_PAGE_WIDTH_MM * ppm;
        let page_h = DEFAULT_PAGE_HEIGHT_MM * ppm;
        let page_x = canvas_rect.origin.x + (canvas_rect.size.x - page_w) * 0.5;
        let page_y = if page_h <= avail_h {
            canvas_rect.origin.y + (canvas_rect.size.y - page_h) * 0.5
        } else {
            canvas_rect.origin.y + OUTER_PAD_PX
        };
        let page_rect = Rect::new(page_x, page_y, page_w, page_h);

        let left_inset = (DEFAULT_MARGIN_LEFT_MM + DEFAULT_BINDING_GUTTER_MM) * ppm;
        let right_inset = DEFAULT_MARGIN_RIGHT_MM * ppm;
        let top_inset = DEFAULT_MARGIN_TOP_MM * ppm;
        let bottom_inset = DEFAULT_MARGIN_BOTTOM_MM * ppm;

        let printable_rect = Rect::new(
            page_rect.origin.x + left_inset,
            page_rect.origin.y + top_inset,
            (page_rect.size.x - left_inset - right_inset).max(0.0),
            (page_rect.size.y - top_inset - bottom_inset).max(0.0),
        );
        let gutter_rect = Rect::new(
            page_rect.origin.x,
            page_rect.origin.y,
            (DEFAULT_BINDING_GUTTER_MM * ppm).max(0.0),
            page_rect.size.y,
        );

        Self {
            viewport: safe_vp,
            toolbar_rect,
            canvas_rect,
            footer_rect,
            page_rect,
            printable_rect,
            gutter_rect,
            prev_button_rect,
            next_button_rect,
            zoom_button_rect,
            margins_button_rect,
            measures_button_rect,
            pixels_per_mm: ppm,
        }
    }

    #[must_use]
    pub fn contains_point(rect: Rect, x: f32, y: f32) -> bool {
        if !x.is_finite() || !y.is_finite() || rect.size.x <= 0.0 || rect.size.y <= 0.0 {
            return false;
        }
        x >= rect.origin.x
            && x <= rect.origin.x + rect.size.x
            && y >= rect.origin.y
            && y <= rect.origin.y + rect.size.y
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScorePreviewFrame {
    pub commands: Vec<Draw2dCommand>,
    pub budget: ScorePreviewDrawBudgetReport,
    pub theme_id: DawThemeId,
    pub layout: ScorePagePreviewLayout,
}

fn safe_finite(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}
