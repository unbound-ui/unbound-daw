use std::f32::consts::{FRAC_PI_2, TAU};

use unbound_ui::math::{Rect, Vec2};

use crate::views::euclidean_polyrhythm_wheel_ui::{
    EuclideanWheelProps, MAX_WHEEL_LANES, MAX_WHEEL_STEPS,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LaneRingGeometry {
    pub lane_index: usize,
    pub center: Vec2,
    pub radius: f32,
    pub band_half_width: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WheelLayout {
    pub width: f32,
    pub height: f32,
    pub header_rect: Rect,
    pub wheel_card_rect: Rect,
    pub wheel_center: Vec2,
    pub inner_radius: f32,
    pub outer_radius: f32,
    pub label_radius: f32,
    pub strip_rect: Rect,
    pub lane_row_rects: [Rect; MAX_WHEEL_LANES],
    pub param_card_rect: Rect,
    pub steps_dec_rect: Rect,
    pub steps_inc_rect: Rect,
    pub pulses_dec_rect: Rect,
    pub pulses_inc_rect: Rect,
    pub rot_dec_rect: Rect,
    pub rot_inc_rect: Rect,
    pub ratio_num_inc_rect: Rect,
    pub ratio_den_inc_rect: Rect,
    pub ratchet_btn_rects: [Rect; 4],
    pub mute_btn_rect: Rect,
    pub solo_btn_rect: Rect,
    pub prob_bar_rect: Rect,
    pub variation_slot_rects: [Rect; 4],
    pub footer_rect: Rect,
}

impl WheelLayout {
    #[must_use]
    pub fn compute(width: f32, height: f32) -> Self {
        let w = width.max(760.0);
        let h = height.max(540.0);
        let pad = 16.0_f32;
        let gap = 12.0_f32;
        let header_h = 62.0_f32;
        let footer_h = 30.0_f32;

        let header_rect = Rect::new(pad, pad, w - pad * 2.0, header_h);
        let footer_rect = Rect::new(pad, h - pad - footer_h, w - pad * 2.0, footer_h);

        let body_y = header_rect.origin.y + header_rect.size.y + gap;
        let body_h = (footer_rect.origin.y - gap - body_y).max(320.0);

        let strip_w = (w * 0.31).clamp(300.0, 388.0);
        let wheel_card_w = (w - pad * 2.0 - gap - strip_w).max(360.0);

        let wheel_card_rect = Rect::new(pad, body_y, wheel_card_w, body_h);
        let strip_rect = Rect::new(
            wheel_card_rect.origin.x + wheel_card_rect.size.x + gap,
            body_y,
            strip_w,
            body_h,
        );

        let wheel_center = Vec2::new(
            wheel_card_rect.origin.x + wheel_card_rect.size.x * 0.5,
            wheel_card_rect.origin.y + wheel_card_rect.size.y * 0.5 + 4.0,
        );
        let avail_half = wheel_card_rect.size.x.min(wheel_card_rect.size.y - 26.0) * 0.5;
        let label_radius = (avail_half - 24.0).max(120.0);
        let outer_radius = (label_radius - 26.0).max(96.0);
        let inner_radius = (outer_radius * 0.25).max(30.0);

        let slot_w = 34.0_f32;
        let slot_gap = 6.0_f32;
        let total_slots_w = slot_w * 4.0 + slot_gap * 3.0;
        let slots_x = header_rect.origin.x + header_rect.size.x - 14.0 - total_slots_w;
        let slots_y = header_rect.origin.y + 15.0;
        let variation_slot_rects = [
            Rect::new(slots_x, slots_y, slot_w, 32.0),
            Rect::new(slots_x + slot_w + slot_gap, slots_y, slot_w, 32.0),
            Rect::new(slots_x + (slot_w + slot_gap) * 2.0, slots_y, slot_w, 32.0),
            Rect::new(slots_x + (slot_w + slot_gap) * 3.0, slots_y, slot_w, 32.0),
        ];

        let inner_x = strip_rect.origin.x + 12.0;
        let inner_w = (strip_rect.size.x - 24.0).max(200.0);
        let row_start_y = strip_rect.origin.y + 34.0;
        let row_h = ((body_h * 0.48 - 34.0) / MAX_WHEEL_LANES as f32).clamp(24.0, 34.0);
        let row_gap = 4.0_f32;

        let mut lane_row_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); MAX_WHEEL_LANES];
        for (idx, rect) in lane_row_rects.iter_mut().enumerate() {
            *rect = Rect::new(
                inner_x,
                row_start_y + idx as f32 * (row_h + row_gap),
                inner_w,
                row_h,
            );
        }

        let param_y = row_start_y + MAX_WHEEL_LANES as f32 * (row_h + row_gap) + 8.0;
        let param_h = (strip_rect.origin.y + strip_rect.size.y - 12.0 - param_y).max(150.0);
        let param_card_rect = Rect::new(inner_x, param_y, inner_w, param_h);

        let col_btn = 28.0_f32;
        let row_ctrl_h = 24.0_f32;
        let r0_y = param_y + 36.0;
        let r1_y = r0_y + 30.0;
        let r2_y = r1_y + 30.0;
        let r3_y = r2_y + 30.0;

        let right_edge = inner_x + inner_w - 10.0;
        let inc_x = right_edge - col_btn;
        let dec_x = inc_x - col_btn - 48.0;

        let steps_dec_rect = Rect::new(dec_x, r0_y, col_btn, row_ctrl_h);
        let steps_inc_rect = Rect::new(inc_x, r0_y, col_btn, row_ctrl_h);
        let pulses_dec_rect = Rect::new(dec_x, r1_y, col_btn, row_ctrl_h);
        let pulses_inc_rect = Rect::new(inc_x, r1_y, col_btn, row_ctrl_h);
        let rot_dec_rect = Rect::new(dec_x, r2_y, col_btn, row_ctrl_h);
        let rot_inc_rect = Rect::new(inc_x, r2_y, col_btn, row_ctrl_h);

        let ratio_btn_w = 48.0_f32;
        let ratio_den_inc_rect = Rect::new(right_edge - ratio_btn_w, r3_y, ratio_btn_w, row_ctrl_h);
        let ratio_num_inc_rect = Rect::new(
            right_edge - ratio_btn_w * 2.0 - 8.0,
            r3_y,
            ratio_btn_w,
            row_ctrl_h,
        );

        let r4_y = r3_y + 32.0;
        let ratch_w = 34.0_f32;
        let ratch_gap = 6.0_f32;
        let ratch_start = right_edge - (ratch_w * 4.0 + ratch_gap * 3.0);
        let ratchet_btn_rects = [
            Rect::new(ratch_start, r4_y, ratch_w, row_ctrl_h),
            Rect::new(ratch_start + ratch_w + ratch_gap, r4_y, ratch_w, row_ctrl_h),
            Rect::new(
                ratch_start + (ratch_w + ratch_gap) * 2.0,
                r4_y,
                ratch_w,
                row_ctrl_h,
            ),
            Rect::new(
                ratch_start + (ratch_w + ratch_gap) * 3.0,
                r4_y,
                ratch_w,
                row_ctrl_h,
            ),
        ];

        let btn_row_y = r4_y + 32.0;
        let half_w = (inner_w - 28.0) * 0.5;
        let mute_btn_rect = Rect::new(inner_x + 10.0, btn_row_y, half_w, 26.0);
        let solo_btn_rect = Rect::new(inner_x + 18.0 + half_w, btn_row_y, half_w, 26.0);

        let prob_y = (btn_row_y + 44.0).min(param_y + param_h - 40.0);
        let prob_h = (param_y + param_h - 10.0 - prob_y).clamp(24.0, 62.0);
        let prob_bar_rect = Rect::new(inner_x + 10.0, prob_y, inner_w - 20.0, prob_h);

        Self {
            width: w,
            height: h,
            header_rect,
            wheel_card_rect,
            wheel_center,
            inner_radius,
            outer_radius,
            label_radius,
            strip_rect,
            lane_row_rects,
            param_card_rect,
            steps_dec_rect,
            steps_inc_rect,
            pulses_dec_rect,
            pulses_inc_rect,
            rot_dec_rect,
            rot_inc_rect,
            ratio_num_inc_rect,
            ratio_den_inc_rect,
            ratchet_btn_rects,
            mute_btn_rect,
            solo_btn_rect,
            prob_bar_rect,
            variation_slot_rects,
            footer_rect,
        }
    }

    #[must_use]
    pub fn ring_geometry(&self, lane_index: usize, lane_count: usize) -> LaneRingGeometry {
        let count = lane_count.clamp(1, MAX_WHEEL_LANES);
        let idx = lane_index.min(count.saturating_sub(1));
        let span = (self.outer_radius - self.inner_radius).max(16.0);
        let band = span / count as f32;
        let radius = self.outer_radius - band * idx as f32;
        LaneRingGeometry {
            lane_index: idx,
            center: self.wheel_center,
            radius,
            band_half_width: (band * 0.48).max(6.0),
        }
    }

    #[must_use]
    pub fn step_point(
        &self,
        lane_index: usize,
        lane_count: usize,
        step: usize,
        steps: usize,
    ) -> Vec2 {
        let ring = self.ring_geometry(lane_index, lane_count);
        let angle = step_angle_rad(step, steps);
        polar_point(ring.center, ring.radius, angle)
    }

    #[must_use]
    pub fn rotation_handle_point(
        &self,
        lane_index: usize,
        lane_count: usize,
        rotation: usize,
        steps: usize,
    ) -> Vec2 {
        let ring = self.ring_geometry(lane_index, lane_count);
        let angle = step_angle_rad(rotation, steps);
        polar_point(ring.center, ring.radius, angle)
    }
}

#[must_use]
pub fn polar_point(center: Vec2, radius: f32, angle_rad: f32) -> Vec2 {
    Vec2::new(
        center.x + radius * angle_rad.cos(),
        center.y + radius * angle_rad.sin(),
    )
}

#[must_use]
pub fn step_angle_rad(step: usize, steps: usize) -> f32 {
    let total = steps.max(1) as f32;
    let wrapped = (step % steps.max(1)) as f32;
    -FRAC_PI_2 + TAU * (wrapped / total)
}

#[must_use]
pub fn clamp_rotation(rotation: usize, steps: usize) -> usize {
    let s = steps.max(1);
    rotation % s
}

#[must_use]
pub fn angle_to_rotation_step(center: Vec2, point: Vec2, steps: usize) -> usize {
    let s = steps.clamp(1, MAX_WHEEL_STEPS);
    let dx = point.x - center.x;
    let dy = point.y - center.y;
    let mut norm = dy.atan2(dx) + FRAC_PI_2;
    while norm < 0.0 {
        norm += TAU;
    }
    while norm >= TAU {
        norm -= TAU;
    }
    let raw = ((norm / TAU) * s as f32).round() as usize;
    clamp_rotation(raw, s)
}

#[must_use]
pub fn bjorklund_pattern(pulses: usize, steps: usize) -> Vec<bool> {
    let s = steps.clamp(1, MAX_WHEEL_STEPS);
    let k = pulses.min(s);
    if k == 0 {
        return vec![false; s];
    }
    if k == s {
        return vec![true; s];
    }
    let mut pattern = Vec::with_capacity(s);
    let mut bucket = s.saturating_sub(k);
    for _ in 0..s {
        bucket += k;
        if bucket >= s {
            bucket -= s;
            pattern.push(true);
        } else {
            pattern.push(false);
        }
    }
    pattern
}

#[must_use]
pub fn rotate_pattern(pattern: &[bool], rotation: usize) -> Vec<bool> {
    if pattern.is_empty() {
        return Vec::new();
    }
    let len = pattern.len();
    let shift = rotation % len;
    let mut out = vec![false; len];
    for (idx, &val) in pattern.iter().enumerate() {
        out[(idx + shift) % len] = val;
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitTarget {
    StepNode {
        lane_index: usize,
        step_index: usize,
    },
    RotationHandle {
        lane_index: usize,
    },
    LaneRow {
        lane_index: usize,
    },
    VariationSlot(u8),
    StepsDec,
    StepsInc,
    PulsesDec,
    PulsesInc,
    RotationDec,
    RotationInc,
    RatioNumeratorInc,
    RatioDenominatorInc,
    RatchetMult(u8),
    MuteToggle,
    SoloToggle,
    ProbBarStep {
        step_index: usize,
    },
}

#[must_use]
pub fn point_in_rect(point: Vec2, rect: Rect) -> bool {
    point.x >= rect.origin.x
        && point.x <= rect.origin.x + rect.size.x
        && point.y >= rect.origin.y
        && point.y <= rect.origin.y + rect.size.y
}

#[must_use]
pub fn hit_test_wheel(
    layout: &WheelLayout,
    props: &EuclideanWheelProps,
    point: Vec2,
) -> Option<HitTarget> {
    for (slot_idx, rect) in layout.variation_slot_rects.iter().enumerate() {
        if point_in_rect(point, *rect) {
            return Some(HitTarget::VariationSlot(slot_idx as u8));
        }
    }

    for (idx, rect) in layout.lane_row_rects.iter().enumerate() {
        if idx < props.lanes.len() && point_in_rect(point, *rect) {
            return Some(HitTarget::LaneRow { lane_index: idx });
        }
    }

    if point_in_rect(point, layout.steps_dec_rect) {
        return Some(HitTarget::StepsDec);
    }
    if point_in_rect(point, layout.steps_inc_rect) {
        return Some(HitTarget::StepsInc);
    }
    if point_in_rect(point, layout.pulses_dec_rect) {
        return Some(HitTarget::PulsesDec);
    }
    if point_in_rect(point, layout.pulses_inc_rect) {
        return Some(HitTarget::PulsesInc);
    }
    if point_in_rect(point, layout.rot_dec_rect) {
        return Some(HitTarget::RotationDec);
    }
    if point_in_rect(point, layout.rot_inc_rect) {
        return Some(HitTarget::RotationInc);
    }
    if point_in_rect(point, layout.ratio_num_inc_rect) {
        return Some(HitTarget::RatioNumeratorInc);
    }
    if point_in_rect(point, layout.ratio_den_inc_rect) {
        return Some(HitTarget::RatioDenominatorInc);
    }
    for (idx, rect) in layout.ratchet_btn_rects.iter().enumerate() {
        if point_in_rect(point, *rect) {
            return Some(HitTarget::RatchetMult((idx as u8) + 1));
        }
    }
    if point_in_rect(point, layout.mute_btn_rect) {
        return Some(HitTarget::MuteToggle);
    }
    if point_in_rect(point, layout.solo_btn_rect) {
        return Some(HitTarget::SoloToggle);
    }

    if point_in_rect(point, layout.prob_bar_rect)
        && let Some(lane) = props.active_lane()
    {
        let rel_x = ((point.x - layout.prob_bar_rect.origin.x)
            / layout.prob_bar_rect.size.x.max(1.0))
        .clamp(0.0, 0.9999);
        let step_index = (rel_x * lane.steps.max(1) as f32).floor() as usize;
        return Some(HitTarget::ProbBarStep { step_index });
    }

    let lane_count = props.lanes.len().min(MAX_WHEEL_LANES);
    if lane_count == 0 {
        return None;
    }

    if let Some(selected) = props.lanes.get(props.selected_lane) {
        let handle = layout.rotation_handle_point(
            props.selected_lane,
            lane_count,
            selected.rotation,
            selected.steps,
        );
        let hdx = point.x - handle.x;
        let hdy = point.y - handle.y;
        if (hdx * hdx + hdy * hdy).sqrt() <= 11.0 {
            return Some(HitTarget::RotationHandle {
                lane_index: props.selected_lane,
            });
        }
    }

    let dx = point.x - layout.wheel_center.x;
    let dy = point.y - layout.wheel_center.y;
    let dist = (dx * dx + dy * dy).sqrt();
    if dist < layout.inner_radius - 14.0 || dist > layout.outer_radius + 14.0 {
        return None;
    }

    let mut best_lane = 0usize;
    let mut best_delta = f32::MAX;
    for idx in 0..lane_count {
        let ring = layout.ring_geometry(idx, lane_count);
        let delta = (dist - ring.radius).abs();
        if delta < best_delta {
            best_delta = delta;
            best_lane = idx;
        }
    }

    let lane = props.lanes.get(best_lane)?;
    let step_index = angle_to_rotation_step(layout.wheel_center, point, lane.steps);
    Some(HitTarget::StepNode {
        lane_index: best_lane,
        step_index,
    })
}
