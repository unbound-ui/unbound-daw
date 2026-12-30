use unbound_ui::math::Rect;

use crate::views::headphone_profile_hud_ui::state::{
    MAX_CURVE_DB, MAX_CURVE_FREQ_HZ, MIN_CURVE_DB, MIN_CURVE_FREQ_HZ,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeadphoneHudLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub curve_rect: Rect,
    pub plot_rect: Rect,
    pub meter_rect: Rect,
    pub band_table_rect: Rect,
    pub footer_rect: Rect,
}

impl HeadphoneHudLayout {
    #[must_use]
    pub fn compute(bounds: Rect) -> Self {
        let width = bounds.size.x.max(480.0);
        let height = bounds.size.y.max(420.0);
        let root_rect = Rect::new(bounds.origin.x, bounds.origin.y, width, height);

        let pad = 12.0;
        let gap = 8.0;
        let inner_x = root_rect.origin.x + pad;
        let inner_w = (root_rect.size.x - pad * 2.0).max(120.0);

        let header_h = 54.0;
        let footer_h = 44.0;
        let meter_h = 56.0;
        let available_mid =
            (height - pad * 2.0 - header_h - footer_h - meter_h - gap * 4.0).max(180.0);
        let curve_h = (available_mid * 0.44).clamp(110.0, 240.0);
        let table_h = (available_mid - curve_h).max(100.0);

        let header_rect = Rect::new(inner_x, root_rect.origin.y + pad, inner_w, header_h);
        let curve_rect = Rect::new(
            inner_x,
            header_rect.origin.y + header_h + gap,
            inner_w,
            curve_h,
        );
        let plot_pad_left = 44.0;
        let plot_pad_right = 14.0;
        let plot_pad_top = 28.0;
        let plot_pad_bottom = 22.0;
        let plot_rect = Rect::new(
            curve_rect.origin.x + plot_pad_left,
            curve_rect.origin.y + plot_pad_top,
            (curve_rect.size.x - plot_pad_left - plot_pad_right).max(120.0),
            (curve_rect.size.y - plot_pad_top - plot_pad_bottom).max(60.0),
        );

        let meter_rect = Rect::new(
            inner_x,
            curve_rect.origin.y + curve_h + gap,
            inner_w,
            meter_h,
        );
        let band_table_rect = Rect::new(
            inner_x,
            meter_rect.origin.y + meter_h + gap,
            inner_w,
            table_h,
        );
        let footer_rect = Rect::new(
            inner_x,
            band_table_rect.origin.y + table_h + gap,
            inner_w,
            footer_h,
        );

        Self {
            root_rect,
            header_rect,
            curve_rect,
            plot_rect,
            meter_rect,
            band_table_rect,
            footer_rect,
        }
    }

    #[must_use]
    pub fn freq_to_x(&self, freq_hz: f32) -> f32 {
        let clamped = if freq_hz.is_finite() {
            freq_hz.clamp(MIN_CURVE_FREQ_HZ, MAX_CURVE_FREQ_HZ)
        } else {
            1_000.0
        };
        let log_min = MIN_CURVE_FREQ_HZ.ln();
        let log_max = MAX_CURVE_FREQ_HZ.ln();
        let ratio = ((clamped.ln() - log_min) / (log_max - log_min)).clamp(0.0, 1.0);
        self.plot_rect.origin.x + self.plot_rect.size.x * ratio
    }

    #[must_use]
    pub fn db_to_y(&self, db: f32) -> f32 {
        let clamped = if db.is_finite() {
            db.clamp(MIN_CURVE_DB, MAX_CURVE_DB)
        } else {
            0.0
        };
        let ratio = ((MAX_CURVE_DB - clamped) / (MAX_CURVE_DB - MIN_CURVE_DB)).clamp(0.0, 1.0);
        self.plot_rect.origin.y + self.plot_rect.size.y * ratio
    }

    #[must_use]
    pub fn band_row_rect(&self, index: usize, total_rows: usize) -> Rect {
        let header_offset = 28.0;
        let usable_h = (self.band_table_rect.size.y - header_offset - 8.0).max(20.0);
        let count = total_rows.max(1) as f32;
        let row_h = (usable_h / count).clamp(16.0, 26.0);
        let y = self.band_table_rect.origin.y + header_offset + (index as f32) * row_h;
        Rect::new(
            self.band_table_rect.origin.x + 8.0,
            y,
            (self.band_table_rect.size.x - 16.0).max(80.0),
            (row_h - 2.0).max(12.0),
        )
    }
}
