use std::f32::consts::{FRAC_PI_2, TAU};

use unbound_ui::math::{Rect, Vec2};

use crate::views::tuning_wheel_ui::model::{TuningWheelAction, TuningWheelViewState};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TuningWheelLayout {
    pub width: f32,
    pub height: f32,
    pub outer_rect: Rect,
    pub header_rect: Rect,
    pub toggle_ghost_rect: Rect,
    pub toggle_pull_rect: Rect,
    pub wheel_card_rect: Rect,
    pub wheel_center: Vec2,
    pub wheel_outer_radius: f32,
    pub wheel_degree_radius: f32,
    pub wheel_inner_radius: f32,
    pub node_hit_radius: f32,
    pub chart_card_rect: Rect,
    pub chart_plot_rect: Rect,
    pub chart_label_width: f32,
    pub chart_value_width: f32,
    pub chart_bar_area_x: f32,
    pub chart_bar_area_w: f32,
    pub zero_axis_x: f32,
    pub footer_rect: Rect,
}

impl TuningWheelLayout {
    pub fn compute(width: f32, height: f32) -> Self {
        let w = if width.is_finite() {
            width.max(640.0)
        } else {
            1024.0
        };
        let h = if height.is_finite() {
            height.max(420.0)
        } else {
            640.0
        };
        let pad = 12.0_f32;
        let gap = 12.0_f32;
        let header_h = 56.0_f32;
        let footer_h = 28.0_f32;
        let outer_rect = Rect::new(0.0, 0.0, w, h);
        let header_rect = Rect::new(pad, pad, w - pad * 2.0, header_h);

        let toggle_w = 88.0_f32;
        let toggle_h = 26.0_f32;
        let toggle_y = header_rect.origin.y + (header_h - toggle_h) * 0.5;
        let toggle_pull_rect = Rect::new(
            header_rect.origin.x + header_rect.width() - pad - toggle_w,
            toggle_y,
            toggle_w,
            toggle_h,
        );
        let toggle_ghost_rect = Rect::new(
            toggle_pull_rect.origin.x - 8.0 - toggle_w,
            toggle_y,
            toggle_w,
            toggle_h,
        );

        let body_y = header_rect.origin.y + header_h + gap;
        let body_h = (h - body_y - footer_h - gap - pad).max(240.0);
        let content_w = w - pad * 2.0 - gap;
        let wheel_w = (content_w * 0.46).clamp(280.0, 560.0);
        let chart_w = (content_w - wheel_w).max(260.0);

        let wheel_card_rect = Rect::new(pad, body_y, wheel_w, body_h);
        let wheel_title_reserve = 40.0_f32;
        let wheel_bottom_reserve = 30.0_f32;
        let wheel_avail_h = (body_h - wheel_title_reserve - wheel_bottom_reserve).max(160.0);
        let wheel_outer_radius =
            ((wheel_w - 64.0).min(wheel_avail_h - 32.0) * 0.5).clamp(72.0, 236.0);
        let wheel_degree_radius = wheel_outer_radius * 0.80;
        let wheel_inner_radius = wheel_outer_radius * 0.56;
        let wheel_center = Vec2::new(
            wheel_card_rect.origin.x + wheel_card_rect.width() * 0.5,
            wheel_card_rect.origin.y + wheel_title_reserve + wheel_avail_h * 0.5,
        );
        let node_hit_radius = (wheel_outer_radius * 0.085).clamp(11.0, 18.0);

        let chart_card_rect = Rect::new(
            wheel_card_rect.origin.x + wheel_w + gap,
            body_y,
            chart_w,
            body_h,
        );
        let chart_plot_top = chart_card_rect.origin.y + 52.0;
        let chart_plot_h = (chart_card_rect.height() - 64.0).max(160.0);
        let chart_plot_rect = Rect::new(
            chart_card_rect.origin.x + 12.0,
            chart_plot_top,
            chart_card_rect.width() - 24.0,
            chart_plot_h,
        );
        let chart_label_width = 58.0_f32.min(chart_plot_rect.width() * 0.22);
        let chart_value_width = 62.0_f32.min(chart_plot_rect.width() * 0.22);
        let chart_bar_area_x = chart_plot_rect.origin.x + chart_label_width + 6.0;
        let chart_bar_area_w =
            (chart_plot_rect.width() - chart_label_width - chart_value_width - 12.0).max(80.0);
        let zero_axis_x = chart_bar_area_x + chart_bar_area_w * 0.5;

        let footer_rect = Rect::new(pad, h - pad - footer_h, w - pad * 2.0, footer_h);

        Self {
            width: w,
            height: h,
            outer_rect,
            header_rect,
            toggle_ghost_rect,
            toggle_pull_rect,
            wheel_card_rect,
            wheel_center,
            wheel_outer_radius,
            wheel_degree_radius,
            wheel_inner_radius,
            node_hit_radius,
            chart_card_rect,
            chart_plot_rect,
            chart_label_width,
            chart_value_width,
            chart_bar_area_x,
            chart_bar_area_w,
            zero_axis_x,
            footer_rect,
        }
    }

    pub fn cents_to_angle(cents: f64, period_cents: f64) -> f32 {
        let period = if period_cents.is_finite() && period_cents > 1.0 {
            period_cents
        } else {
            1200.0
        };
        let norm = ((cents / period).rem_euclid(1.0)) as f32;
        -FRAC_PI_2 + norm * TAU
    }

    pub fn point_on_ring(&self, cents: f64, period_cents: f64, radius: f32) -> Vec2 {
        let angle = Self::cents_to_angle(cents, period_cents);
        Vec2::new(
            self.wheel_center.x + radius * angle.cos(),
            self.wheel_center.y + radius * angle.sin(),
        )
    }

    pub fn degree_node_position(&self, cents: f64, period_cents: f64) -> Vec2 {
        self.point_on_ring(cents, period_cents, self.wheel_degree_radius)
    }

    pub fn chord_anchor_position(&self, cents: f64, period_cents: f64) -> Vec2 {
        self.point_on_ring(cents, period_cents, self.wheel_inner_radius)
    }

    pub fn bar_row_rect(&self, index: usize, count: usize) -> Rect {
        let safe_count = count.max(1) as f32;
        let row_h = self.chart_plot_rect.height() / safe_count;
        Rect::new(
            self.chart_plot_rect.origin.x,
            self.chart_plot_rect.origin.y + row_h * index as f32,
            self.chart_plot_rect.width(),
            row_h,
        )
    }

    pub fn bar_value_x(&self, cents: f64, max_abs_cents: f64) -> f32 {
        let limit = if max_abs_cents.is_finite() && max_abs_cents > 1.0 {
            max_abs_cents
        } else {
            50.0
        };
        let clamped = cents.clamp(-limit, limit);
        let ratio = (clamped / limit) as f32;
        self.zero_axis_x + ratio * (self.chart_bar_area_w * 0.48)
    }
}

pub fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.width()
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.height()
}

pub fn hit_test_tuning_wheel(
    state: &TuningWheelViewState,
    width: f32,
    height: f32,
    x: f32,
    y: f32,
) -> Option<TuningWheelAction> {
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    let layout = TuningWheelLayout::compute(width, height);
    if rect_contains(layout.toggle_ghost_rect, x, y) {
        return Some(TuningWheelAction::Toggle12TetGhostTicks);
    }
    if rect_contains(layout.toggle_pull_rect, x, y) {
        return Some(TuningWheelAction::ToggleAdaptivePullOverlay);
    }

    let period = state.sanitized_period_cents();
    let hit_r_sq = layout.node_hit_radius * layout.node_hit_radius;
    let mut best_match: Option<(usize, f32)> = None;
    for node in &state.degrees {
        let pos = layout.degree_node_position(node.cents_in_period, period);
        let dx = x - pos.x;
        let dy = y - pos.y;
        let dist_sq = dx * dx + dy * dy;
        if dist_sq <= hit_r_sq {
            let replace = match best_match {
                None => true,
                Some((_, best_dist_sq)) => dist_sq < best_dist_sq,
            };
            if replace {
                best_match = Some((node.degree_index, dist_sq));
            }
        }
    }
    if let Some((degree_index, _)) = best_match {
        return Some(TuningWheelAction::AuditionDegree(degree_index));
    }

    if !state.degrees.is_empty() && rect_contains(layout.chart_plot_rect, x, y) {
        let count = state.degrees.len();
        let rel_y = (y - layout.chart_plot_rect.origin.y).max(0.0);
        let row_h = layout.chart_plot_rect.height() / count as f32;
        let row_idx = ((rel_y / row_h).floor() as usize).min(count.saturating_sub(1));
        if let Some(node) = state.degrees.get(row_idx) {
            return Some(TuningWheelAction::SelectDegree(node.degree_index));
        }
    }

    None
}
