use unbound_ui::math::Rect;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AiAssistLayoutMetrics {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub card_list_rect: Rect,
    pub evidence_rect: Rect,
    pub footer_rect: Rect,
}

impl AiAssistLayoutMetrics {
    #[must_use]
    pub fn compute(bounds: Rect) -> Self {
        let pad = 12.0_f32;
        let gap = 10.0_f32;
        let width = bounds.size.x.max(640.0);
        let height = bounds.size.y.max(480.0);
        let root_rect = Rect::new(bounds.origin.x, bounds.origin.y, width, height);

        let inner_x = root_rect.origin.x + pad;
        let inner_w = (root_rect.size.x - pad * 2.0).max(600.0);

        let header_h = 68.0_f32;
        let footer_h = 48.0_f32;
        let body_y = root_rect.origin.y + pad + header_h + gap;
        let body_h = (root_rect.size.y - pad * 2.0 - header_h - footer_h - gap * 2.0).max(260.0);

        let left_w = (inner_w * 0.56).clamp(320.0, inner_w - 240.0);
        let right_x = inner_x + left_w + gap;
        let right_w = (inner_w - left_w - gap).max(220.0);

        let header_rect = Rect::new(inner_x, root_rect.origin.y + pad, inner_w, header_h);
        let card_list_rect = Rect::new(inner_x, body_y, left_w, body_h);
        let evidence_rect = Rect::new(right_x, body_y, right_w, body_h);
        let footer_rect = Rect::new(inner_x, body_y + body_h + gap, inner_w, footer_h);

        Self {
            root_rect,
            header_rect,
            card_list_rect,
            evidence_rect,
            footer_rect,
        }
    }
}
