use unbound_ui::math::Rect;

pub const INTERP_CONSOLE_MAX_DRAW_COMMANDS: usize = 1150;
pub const MAX_QUEUE_CARDS_RENDERED: usize = 16;
pub const MAX_BOOTH_ROWS_RENDERED: usize = 32;
pub const HANDOVER_ALERT_THRESHOLD_SECS: u32 = 300;
pub const MIN_VIEWPORT_WIDTH: f32 = 640.0;
pub const MIN_VIEWPORT_HEIGHT: f32 = 360.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConsoleViewport {
    pub width: f32,
    pub height: f32,
}

impl ConsoleViewport {
    #[must_use]
    pub const fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }

    #[must_use]
    pub fn sanitized(self) -> Self {
        let width = if self.width.is_finite() && self.width > 0.0 {
            self.width.max(MIN_VIEWPORT_WIDTH)
        } else {
            MIN_VIEWPORT_WIDTH
        };
        let height = if self.height.is_finite() && self.height > 0.0 {
            self.height.max(MIN_VIEWPORT_HEIGHT)
        } else {
            MIN_VIEWPORT_HEIGHT
        };
        Self { width, height }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeatQueueCardVm {
    pub seat_id: u16,
    pub seat_label: String,
    pub delegation: String,
    pub is_chairman: bool,
    pub is_live: bool,
    pub remaining_secs: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoothMatrixRowVm {
    pub booth_id: u8,
    pub booth_label: String,
    pub source_label: String,
    pub output_a_label: String,
    pub output_b_label: String,
    pub output_c_label: String,
    pub relay_hops: u8,
    pub cough_muted: bool,
    pub handover_remaining_secs: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InterpConsoleViewState {
    pub conference_title: String,
    pub chairman_override_active: bool,
    pub active_mic_count: usize,
    pub max_open_mics: usize,
    pub floor_language_label: String,
    pub seat_queue: Vec<SeatQueueCardVm>,
    pub booth_rows: Vec<BoothMatrixRowVm>,
    pub selected_booth_id: Option<u8>,
}

impl InterpConsoleViewState {
    #[must_use]
    pub fn empty(
        conference_title: impl Into<String>,
        floor_language_label: impl Into<String>,
    ) -> Self {
        Self {
            conference_title: conference_title.into(),
            chairman_override_active: false,
            active_mic_count: 0,
            max_open_mics: 4,
            floor_language_label: floor_language_label.into(),
            seat_queue: Vec::new(),
            booth_rows: Vec::new(),
            selected_booth_id: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderStats {
    pub total_commands: usize,
    pub queue_cards_rendered: usize,
    pub booth_rows_rendered: usize,
    pub within_budget: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConsoleLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub override_banner_rect: Rect,
    pub tab_floor_rect: Rect,
    pub tab_relay_rect: Rect,
    pub queue_panel_rect: Rect,
    pub matrix_panel_rect: Rect,
    pub footer_rect: Rect,
}

impl ConsoleLayout {
    #[must_use]
    pub fn compute(viewport: ConsoleViewport) -> Self {
        let vp = viewport.sanitized();
        let pad = 12.0;
        let gap = 10.0;
        let header_h = 56.0;
        let tab_h = 28.0;
        let footer_h = 28.0;

        let inner_w = (vp.width - pad * 2.0).max(200.0);
        let body_y = pad + header_h + gap + tab_h + gap;
        let body_h = (vp.height - body_y - footer_h - gap - pad).max(120.0);
        let queue_w = (inner_w * 0.30).clamp(210.0, 360.0);
        let matrix_x = pad + queue_w + gap;
        let matrix_w = (inner_w - queue_w - gap).max(240.0);

        Self {
            root_rect: Rect::new(0.0, 0.0, vp.width, vp.height),
            header_rect: Rect::new(pad, pad, inner_w, header_h),
            override_banner_rect: Rect::new(pad + inner_w - 178.0, pad + 12.0, 166.0, 32.0),
            tab_floor_rect: Rect::new(pad, pad + header_h + gap, 132.0, tab_h),
            tab_relay_rect: Rect::new(pad + 140.0, pad + header_h + gap, 148.0, tab_h),
            queue_panel_rect: Rect::new(pad, body_y, queue_w, body_h),
            matrix_panel_rect: Rect::new(matrix_x, body_y, matrix_w, body_h),
            footer_rect: Rect::new(pad, vp.height - pad - footer_h, inner_w, footer_h),
        }
    }
}
