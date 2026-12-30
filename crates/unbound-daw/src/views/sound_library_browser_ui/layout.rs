use unbound_ui::math::Rect;

pub const BROWSER_PADDING: f32 = 10.0;
pub const TOOLBAR_HEIGHT: f32 = 34.0;
pub const TAG_STRIP_HEIGHT: f32 = 26.0;
pub const FOOTER_HEIGHT: f32 = 24.0;
pub const LIST_HEADER_HEIGHT: f32 = 24.0;
pub const LIST_ROW_HEIGHT: f32 = 28.0;
pub const SIDEBAR_GAP: f32 = 8.0;
pub const SECTION_GAP: f32 = 6.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BrowserLayoutGeometry {
    pub root_rect: Rect,
    pub toolbar_rect: Rect,
    pub search_rect: Rect,
    pub bpm_rect: Rect,
    pub key_rect: Rect,
    pub loop_toggle_rect: Rect,
    pub sort_rect: Rect,
    pub clear_rect: Rect,
    pub tag_strip_rect: Rect,
    pub sidebar_rect: Rect,
    pub list_rect: Rect,
    pub list_header_rect: Rect,
    pub list_body_rect: Rect,
    pub footer_rect: Rect,
    pub max_visible_rows: usize,
    pub compact_mode: bool,
}

impl BrowserLayoutGeometry {
    pub fn compute(rect: Rect) -> Self {
        let w = rect.size.x.max(480.0);
        let h = rect.size.y.max(240.0);
        let ox = rect.origin.x;
        let oy = rect.origin.y;
        let root_rect = Rect::new(ox, oy, w, h);
        let compact_mode = w < 760.0;

        let inner_x = ox + BROWSER_PADDING;
        let inner_w = (w - BROWSER_PADDING * 2.0).max(460.0);

        let toolbar_y = oy + BROWSER_PADDING;
        let toolbar_rect = Rect::new(inner_x, toolbar_y, inner_w, TOOLBAR_HEIGHT);

        let clear_w = 66.0;
        let sort_w = 78.0;
        let loop_w = if compact_mode { 114.0 } else { 148.0 };
        let key_w = 74.0;
        let bpm_w = if compact_mode { 84.0 } else { 104.0 };
        let ctrl_gap = 6.0;
        let controls_total = clear_w + sort_w + loop_w + key_w + bpm_w + ctrl_gap * 5.0;
        let search_w = (inner_w - controls_total - 8.0).max(110.0);

        let search_rect = Rect::new(inner_x, toolbar_y + 4.0, search_w, TOOLBAR_HEIGHT - 8.0);
        let mut cursor_x = search_rect.origin.x + search_rect.size.x + 8.0;
        let bpm_rect = Rect::new(cursor_x, toolbar_y + 4.0, bpm_w, TOOLBAR_HEIGHT - 8.0);
        cursor_x += bpm_w + ctrl_gap;
        let key_rect = Rect::new(cursor_x, toolbar_y + 4.0, key_w, TOOLBAR_HEIGHT - 8.0);
        cursor_x += key_w + ctrl_gap;
        let loop_toggle_rect = Rect::new(cursor_x, toolbar_y + 4.0, loop_w, TOOLBAR_HEIGHT - 8.0);
        cursor_x += loop_w + ctrl_gap;
        let sort_rect = Rect::new(cursor_x, toolbar_y + 4.0, sort_w, TOOLBAR_HEIGHT - 8.0);
        cursor_x += sort_w + ctrl_gap;
        let clear_rect = Rect::new(cursor_x, toolbar_y + 4.0, clear_w, TOOLBAR_HEIGHT - 8.0);

        let tag_y = toolbar_y + TOOLBAR_HEIGHT + SECTION_GAP;
        let tag_strip_rect = Rect::new(inner_x, tag_y, inner_w, TAG_STRIP_HEIGHT);

        let body_y = tag_y + TAG_STRIP_HEIGHT + SECTION_GAP;
        let footer_y = oy + h - BROWSER_PADDING - FOOTER_HEIGHT;
        let footer_rect = Rect::new(inner_x, footer_y, inner_w, FOOTER_HEIGHT);
        let body_h = (footer_y - body_y - SECTION_GAP).max(80.0);

        let sidebar_w = if compact_mode {
            (inner_w * 0.28).clamp(150.0, 210.0)
        } else {
            (inner_w * 0.24).clamp(190.0, 270.0)
        };
        let sidebar_rect = Rect::new(inner_x, body_y, sidebar_w, body_h);
        let list_x = inner_x + sidebar_w + SIDEBAR_GAP;
        let list_w = (inner_w - sidebar_w - SIDEBAR_GAP).max(260.0);
        let list_rect = Rect::new(list_x, body_y, list_w, body_h);
        let list_header_rect = Rect::new(list_x, body_y, list_w, LIST_HEADER_HEIGHT);
        let list_body_y = body_y + LIST_HEADER_HEIGHT;
        let list_body_h = (body_h - LIST_HEADER_HEIGHT).max(LIST_ROW_HEIGHT);
        let list_body_rect = Rect::new(list_x, list_body_y, list_w, list_body_h);
        let max_visible_rows = ((list_body_h / LIST_ROW_HEIGHT).floor() as usize).clamp(1, 32);

        Self {
            root_rect,
            toolbar_rect,
            search_rect,
            bpm_rect,
            key_rect,
            loop_toggle_rect,
            sort_rect,
            clear_rect,
            tag_strip_rect,
            sidebar_rect,
            list_rect,
            list_header_rect,
            list_body_rect,
            footer_rect,
            max_visible_rows,
            compact_mode,
        }
    }
}
