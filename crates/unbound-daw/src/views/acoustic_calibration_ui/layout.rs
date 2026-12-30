use unbound_ui::math::Rect;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConsoleLayoutMetrics {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub tab_points_rect: Rect,
    pub tab_phase_rect: Rect,
    pub target_badge_rect: Rect,
    pub table_card_rect: Rect,
    pub table_body_rect: Rect,
    pub curve_card_rect: Rect,
    pub curve_plot_rect: Rect,
    pub footer_rect: Rect,
    pub bypass_button_rect: Rect,
    pub row_height: f32,
}

impl ConsoleLayoutMetrics {
    #[must_use]
    pub fn compute(width: f32, height: f32) -> Self {
        let safe_w = if width.is_finite() {
            width.max(320.0)
        } else {
            960.0
        };
        let safe_h = if height.is_finite() {
            height.max(240.0)
        } else {
            640.0
        };

        let pad = 12.0_f32;
        let gap = 10.0_f32;
        let inner_w = (safe_w - pad * 2.0).max(1.0);
        let header_h = 44.0_f32;
        let footer_h = 42.0_f32;

        let root_rect = Rect::new(0.0, 0.0, safe_w, safe_h);
        let header_rect = Rect::new(pad, pad, inner_w, header_h);

        let tab_w = 104.0_f32.min((inner_w * 0.24).max(76.0));
        let tab_h = 26.0_f32;
        let tab_y = header_rect.origin.y + (header_h - tab_h) * 0.5;
        let tab_phase_rect = Rect::new(
            header_rect.origin.x + inner_w - tab_w - 8.0,
            tab_y,
            tab_w,
            tab_h,
        );
        let tab_points_rect = Rect::new(tab_phase_rect.origin.x - tab_w - 6.0, tab_y, tab_w, tab_h);
        let badge_w =
            160.0_f32.min((tab_points_rect.origin.x - header_rect.origin.x - 190.0).max(0.0));
        let target_badge_rect = Rect::new(
            (tab_points_rect.origin.x - badge_w - 10.0).max(header_rect.origin.x + 12.0),
            tab_y + 2.0,
            badge_w,
            22.0,
        );

        let footer_y = (safe_h - pad - footer_h).max(header_rect.origin.y + header_h + gap);
        let footer_rect = Rect::new(pad, footer_y, inner_w, footer_h);
        let bypass_w = 112.0_f32.min((inner_w * 0.30).max(80.0));
        let bypass_button_rect = Rect::new(
            footer_rect.origin.x + inner_w - bypass_w - 8.0,
            footer_rect.origin.y + 8.0,
            bypass_w,
            footer_h - 16.0,
        );

        let body_y = header_rect.origin.y + header_h + gap;
        let body_h = (footer_y - gap - body_y).max(60.0);

        let (table_card_rect, curve_card_rect) = if safe_w >= 820.0 {
            let table_w = (inner_w * 0.48 - gap * 0.5).max(160.0);
            let curve_x = pad + table_w + gap;
            let curve_w = (inner_w - table_w - gap).max(120.0);
            (
                Rect::new(pad, body_y, table_w, body_h),
                Rect::new(curve_x, body_y, curve_w, body_h),
            )
        } else {
            let table_h = (body_h * 0.52 - gap * 0.5).max(40.0);
            let curve_y = body_y + table_h + gap;
            let curve_h = (body_h - table_h - gap).max(40.0);
            (
                Rect::new(pad, body_y, inner_w, table_h),
                Rect::new(pad, curve_y, inner_w, curve_h),
            )
        };

        let table_body_rect = Rect::new(
            table_card_rect.origin.x + 10.0,
            table_card_rect.origin.y + 50.0,
            (table_card_rect.size.x - 20.0).max(1.0),
            (table_card_rect.size.y - 60.0).max(1.0),
        );

        let curve_plot_rect = Rect::new(
            curve_card_rect.origin.x + 48.0,
            curve_card_rect.origin.y + 38.0,
            (curve_card_rect.size.x - 64.0).max(1.0),
            (curve_card_rect.size.y - 66.0).max(1.0),
        );

        let row_height = 24.0_f32.min((table_body_rect.size.y / 8.0).max(14.0));

        Self {
            root_rect,
            header_rect,
            tab_points_rect,
            tab_phase_rect,
            target_badge_rect,
            table_card_rect,
            table_body_rect,
            curve_card_rect,
            curve_plot_rect,
            footer_rect,
            bypass_button_rect,
            row_height,
        }
    }

    #[must_use]
    pub fn freq_to_x(&self, freq_hz: f32) -> f32 {
        let clamped = if freq_hz.is_finite() {
            freq_hz.clamp(20.0, 20_000.0)
        } else {
            20.0
        };
        let min_log = 20.0_f32.log10();
        let max_log = 20_000.0_f32.log10();
        let t = ((clamped.log10() - min_log) / (max_log - min_log)).clamp(0.0, 1.0);
        self.curve_plot_rect.origin.x + t * self.curve_plot_rect.size.x
    }

    #[must_use]
    pub fn db_to_y(&self, db: f32) -> f32 {
        let clamped = if db.is_finite() {
            db.clamp(-18.0, 9.0)
        } else {
            0.0
        };
        let t = ((9.0 - clamped) / 27.0).clamp(0.0, 1.0);
        self.curve_plot_rect.origin.y + t * self.curve_plot_rect.size.y
    }
}
