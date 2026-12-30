use unbound_ui::math::{Rect, Vec2};

use crate::views::loudness_compliance_hud_ui::state::{
    ComplianceFilter, HudDensityMode, PLATFORM_COUNT, StreamingPlatformTarget,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HudLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub density_button_rect: Rect,
    pub reset_button_rect: Rect,
    pub filter_rects: [Rect; 4],
    pub metrics_rect: Rect,
    pub metric_card_rects: [Rect; 5],
    pub platform_table_rect: Rect,
    pub platform_row_rects: [Rect; PLATFORM_COUNT],
    pub diagnostics_rect: Rect,
    pub normalization_rect: Rect,
    pub density_mode: HudDensityMode,
}

impl HudLayout {
    #[must_use]
    pub fn compute(viewport_size: Vec2, density_mode: HudDensityMode) -> Self {
        let w = if viewport_size.x.is_finite() {
            viewport_size.x.max(960.0)
        } else {
            1280.0
        };
        let h = if viewport_size.y.is_finite() {
            viewport_size.y.max(600.0)
        } else {
            720.0
        };

        let pad = 16.0;
        let gap = 12.0;
        let root_rect = Rect::new(0.0, 0.0, w, h);

        let header_h = 56.0;
        let header_rect = Rect::new(pad, pad, w - pad * 2.0, header_h);

        let btn_w = 88.0;
        let btn_h = 28.0;
        let btn_y = header_rect.origin.y + (header_h - btn_h) * 0.5;
        let reset_button_rect = Rect::new(
            header_rect.origin.x + header_rect.size.x - btn_w - 12.0,
            btn_y,
            btn_w,
            btn_h,
        );
        let density_button_rect = Rect::new(
            reset_button_rect.origin.x - btn_w - 8.0,
            btn_y,
            btn_w,
            btn_h,
        );

        let filter_w = 78.0;
        let filter_h = 26.0;
        let filter_y = header_rect.origin.y + (header_h - filter_h) * 0.5;
        let filter_total_w = filter_w * 4.0 + 6.0 * 3.0;
        let filter_start_x = density_button_rect.origin.x - filter_total_w - 14.0;
        let filter_rects = [
            Rect::new(filter_start_x, filter_y, filter_w, filter_h),
            Rect::new(
                filter_start_x + (filter_w + 6.0),
                filter_y,
                filter_w,
                filter_h,
            ),
            Rect::new(
                filter_start_x + (filter_w + 6.0) * 2.0,
                filter_y,
                filter_w,
                filter_h,
            ),
            Rect::new(
                filter_start_x + (filter_w + 6.0) * 3.0,
                filter_y,
                filter_w,
                filter_h,
            ),
        ];

        let metrics_y = header_rect.origin.y + header_h + gap;
        let metrics_h = if density_mode == HudDensityMode::Compact {
            86.0
        } else {
            106.0
        };
        let metrics_rect = Rect::new(pad, metrics_y, w - pad * 2.0, metrics_h);

        let card_pad = 12.0;
        let card_gap = 10.0;
        let card_y = metrics_rect.origin.y + 32.0;
        let card_h = (metrics_h - 44.0).max(40.0);
        let card_w = (metrics_rect.size.x - card_pad * 2.0 - card_gap * 4.0) / 5.0;
        let metric_card_rects = [
            Rect::new(metrics_rect.origin.x + card_pad, card_y, card_w, card_h),
            Rect::new(
                metrics_rect.origin.x + card_pad + (card_w + card_gap),
                card_y,
                card_w,
                card_h,
            ),
            Rect::new(
                metrics_rect.origin.x + card_pad + (card_w + card_gap) * 2.0,
                card_y,
                card_w,
                card_h,
            ),
            Rect::new(
                metrics_rect.origin.x + card_pad + (card_w + card_gap) * 3.0,
                card_y,
                card_w,
                card_h,
            ),
            Rect::new(
                metrics_rect.origin.x + card_pad + (card_w + card_gap) * 4.0,
                card_y,
                card_w,
                card_h,
            ),
        ];

        let body_y = metrics_rect.origin.y + metrics_h + gap;
        let body_h = (h - body_y - pad).max(260.0);
        let left_w = ((w - pad * 2.0 - gap) * 0.58).max(460.0);
        let right_x = pad + left_w + gap;
        let right_w = (w - pad - right_x).max(280.0);

        let platform_table_rect = Rect::new(pad, body_y, left_w, body_h);
        let row_top = platform_table_rect.origin.y + 56.0;
        let row_avail_h = (platform_table_rect.size.y - 68.0).max(200.0);
        let row_h = (row_avail_h / PLATFORM_COUNT as f32).min(46.0);
        let mut platform_row_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); PLATFORM_COUNT];
        for (idx, row_rect) in platform_row_rects.iter_mut().enumerate() {
            *row_rect = Rect::new(
                platform_table_rect.origin.x + 12.0,
                row_top + idx as f32 * row_h,
                platform_table_rect.size.x - 24.0,
                (row_h - 4.0).max(20.0),
            );
        }

        let diag_h = (body_h * 0.44).max(120.0);
        let diagnostics_rect = Rect::new(right_x, body_y, right_w, diag_h);
        let norm_y = diagnostics_rect.origin.y + diag_h + gap;
        let norm_h = (body_h - diag_h - gap).max(120.0);
        let normalization_rect = Rect::new(right_x, norm_y, right_w, norm_h);

        Self {
            root_rect,
            header_rect,
            density_button_rect,
            reset_button_rect,
            filter_rects,
            metrics_rect,
            metric_card_rects,
            platform_table_rect,
            platform_row_rects,
            diagnostics_rect,
            normalization_rect,
            density_mode,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HudHitTarget {
    DensityToggle,
    ResetButton,
    Filter(ComplianceFilter),
    PlatformRow(StreamingPlatformTarget),
}

fn contains_point(rect: Rect, point: Vec2) -> bool {
    if !point.x.is_finite() || !point.y.is_finite() {
        return false;
    }
    point.x >= rect.origin.x
        && point.x <= rect.origin.x + rect.size.x
        && point.y >= rect.origin.y
        && point.y <= rect.origin.y + rect.size.y
}

#[must_use]
pub fn hit_test_hud(layout: &HudLayout, point: Vec2) -> Option<HudHitTarget> {
    if !point.x.is_finite() || !point.y.is_finite() {
        return None;
    }
    if contains_point(layout.density_button_rect, point) {
        return Some(HudHitTarget::DensityToggle);
    }
    if contains_point(layout.reset_button_rect, point) {
        return Some(HudHitTarget::ResetButton);
    }

    let filters = [
        ComplianceFilter::All,
        ComplianceFilter::Passed,
        ComplianceFilter::Warning,
        ComplianceFilter::Failed,
    ];
    for (idx, rect) in layout.filter_rects.iter().enumerate() {
        if contains_point(*rect, point) {
            return Some(HudHitTarget::Filter(filters[idx]));
        }
    }

    for (idx, rect) in layout.platform_row_rects.iter().enumerate() {
        if contains_point(*rect, point) {
            return Some(HudHitTarget::PlatformRow(StreamingPlatformTarget::ALL[idx]));
        }
    }

    None
}
