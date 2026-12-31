use unbound_ui::math::{Rect, Vec2};

use crate::views::ai_assist_ab_preview_ui::model::{
    MAX_VISIBLE_DIFF_ROWS, MAX_VISIBLE_SNAPSHOT_NODES, MixAbHitTarget,
};

pub const MIN_VIEWPORT_WIDTH: f32 = 640.0;
pub const MIN_VIEWPORT_HEIGHT: f32 = 420.0;

#[derive(Debug, Clone)]
pub struct AiAssistAbLayout {
    pub root_rect: Rect,
    pub switch_bar_rect: Rect,
    pub slot_a_rect: Rect,
    pub slot_b_rect: Rect,
    pub loudness_toggle_rect: Rect,
    pub loudness_readout_rect: Rect,
    pub diff_table_rect: Rect,
    pub diff_row_rects: Vec<Rect>,
    pub timeline_rect: Rect,
    pub snapshot_node_rects: Vec<Rect>,
    pub action_bar_rect: Rect,
    pub commit_button_rect: Rect,
    pub restore_button_rect: Rect,
}

impl AiAssistAbLayout {
    #[must_use]
    pub fn compute(viewport: Rect, visible_diffs: usize, visible_snapshots: usize) -> Self {
        let clamped_w = if viewport.size.x.is_finite() {
            viewport.size.x.max(MIN_VIEWPORT_WIDTH)
        } else {
            MIN_VIEWPORT_WIDTH
        };
        let clamped_h = if viewport.size.y.is_finite() {
            viewport.size.y.max(MIN_VIEWPORT_HEIGHT)
        } else {
            MIN_VIEWPORT_HEIGHT
        };
        let origin_x = if viewport.origin.x.is_finite() {
            viewport.origin.x
        } else {
            0.0
        };
        let origin_y = if viewport.origin.y.is_finite() {
            viewport.origin.y
        } else {
            0.0
        };

        let root_rect = Rect::new(origin_x, origin_y, clamped_w, clamped_h);
        let pad = 12.0;
        let gap = 10.0;
        let inner_x = root_rect.origin.x + pad;
        let inner_w = (root_rect.size.x - pad * 2.0).max(320.0);

        let switch_h = 64.0;
        let action_h = 52.0;
        let switch_bar_rect = Rect::new(inner_x, root_rect.origin.y + pad, inner_w, switch_h);

        let toggle_w = 108.0;
        let toggle_h = 30.0;
        let slot_y = switch_bar_rect.origin.y + (switch_h - toggle_h) * 0.5;
        let readout_w = 112.0;
        let loudness_readout_rect = Rect::new(
            switch_bar_rect.origin.x + switch_bar_rect.size.x - pad - readout_w,
            slot_y,
            readout_w,
            toggle_h,
        );
        let loudness_toggle_w = 118.0;
        let loudness_toggle_rect = Rect::new(
            loudness_readout_rect.origin.x - 8.0 - loudness_toggle_w,
            slot_y,
            loudness_toggle_w,
            toggle_h,
        );
        let slot_b_rect = Rect::new(
            loudness_toggle_rect.origin.x - 16.0 - toggle_w,
            slot_y,
            toggle_w,
            toggle_h,
        );
        let slot_a_rect = Rect::new(
            slot_b_rect.origin.x - 6.0 - toggle_w,
            slot_y,
            toggle_w,
            toggle_h,
        );

        let action_bar_rect = Rect::new(
            inner_x,
            root_rect.origin.y + root_rect.size.y - pad - action_h,
            inner_w,
            action_h,
        );

        let btn_h = 32.0;
        let btn_y = action_bar_rect.origin.y + (action_h - btn_h) * 0.5;
        let restore_w = 160.0;
        let commit_w = 132.0;
        let restore_button_rect = Rect::new(
            action_bar_rect.origin.x + action_bar_rect.size.x - pad - restore_w,
            btn_y,
            restore_w,
            btn_h,
        );
        let commit_button_rect = Rect::new(
            restore_button_rect.origin.x - 10.0 - commit_w,
            btn_y,
            commit_w,
            btn_h,
        );

        let body_y = switch_bar_rect.origin.y + switch_bar_rect.size.y + gap;
        let body_h = (action_bar_rect.origin.y - gap - body_y).max(180.0);

        let split_side_by_side = inner_w >= 860.0;
        let (diff_table_rect, timeline_rect) = if split_side_by_side {
            let diff_w = ((inner_w - gap) * 0.60).floor();
            let timeline_w = (inner_w - gap - diff_w).max(200.0);
            (
                Rect::new(inner_x, body_y, diff_w, body_h),
                Rect::new(inner_x + diff_w + gap, body_y, timeline_w, body_h),
            )
        } else {
            let diff_h = ((body_h - gap) * 0.54).floor();
            let timeline_h = (body_h - gap - diff_h).max(84.0);
            (
                Rect::new(inner_x, body_y, inner_w, diff_h),
                Rect::new(inner_x, body_y + diff_h + gap, inner_w, timeline_h),
            )
        };

        let clamped_diffs = visible_diffs.min(MAX_VISIBLE_DIFF_ROWS);
        let diff_header_h = 56.0;
        let diff_avail_h = (diff_table_rect.size.y - diff_header_h - 24.0).max(22.0);
        let row_pitch = if clamped_diffs > 0 {
            (diff_avail_h / (MAX_VISIBLE_DIFF_ROWS as f32)).clamp(18.0, 34.0)
        } else {
            24.0
        };
        let row_gap = 2.0;
        let row_h = (row_pitch - row_gap).max(16.0);
        let mut diff_row_rects = Vec::with_capacity(clamped_diffs);
        for idx in 0..clamped_diffs {
            let y = diff_table_rect.origin.y + diff_header_h + (idx as f32) * row_pitch;
            if y + row_h <= diff_table_rect.origin.y + diff_table_rect.size.y - 6.0 {
                diff_row_rects.push(Rect::new(
                    diff_table_rect.origin.x + 10.0,
                    y,
                    (diff_table_rect.size.x - 20.0).max(120.0),
                    row_h,
                ));
            }
        }

        let clamped_snaps = visible_snapshots.min(MAX_VISIBLE_SNAPSHOT_NODES);
        let tl_header_h = 38.0;
        let tl_avail_h = (timeline_rect.size.y - tl_header_h - 12.0).max(32.0);
        let node_pitch = (tl_avail_h / (MAX_VISIBLE_SNAPSHOT_NODES as f32)).clamp(20.0, 44.0);
        let node_h = (node_pitch - 4.0).max(16.0);
        let mut snapshot_node_rects = Vec::with_capacity(clamped_snaps);
        for idx in 0..clamped_snaps {
            let y = timeline_rect.origin.y + tl_header_h + (idx as f32) * node_pitch;
            if y + node_h <= timeline_rect.origin.y + timeline_rect.size.y - 6.0 {
                snapshot_node_rects.push(Rect::new(
                    timeline_rect.origin.x + 10.0,
                    y,
                    (timeline_rect.size.x - 20.0).max(120.0),
                    node_h,
                ));
            }
        }

        Self {
            root_rect,
            switch_bar_rect,
            slot_a_rect,
            slot_b_rect,
            loudness_toggle_rect,
            loudness_readout_rect,
            diff_table_rect,
            diff_row_rects,
            timeline_rect,
            snapshot_node_rects,
            action_bar_rect,
            commit_button_rect,
            restore_button_rect,
        }
    }

    #[must_use]
    pub fn hit_test(&self, point: Vec2) -> Option<MixAbHitTarget> {
        if !point.x.is_finite() || !point.y.is_finite() {
            return None;
        }
        if !rect_contains(self.root_rect, point) {
            return None;
        }
        if rect_contains(self.slot_a_rect, point) {
            return Some(MixAbHitTarget::SlotBaselineA);
        }
        if rect_contains(self.slot_b_rect, point) {
            return Some(MixAbHitTarget::SlotTweakedB);
        }
        if rect_contains(self.loudness_toggle_rect, point) {
            return Some(MixAbHitTarget::LoudnessMatchToggle);
        }
        if rect_contains(self.commit_button_rect, point) {
            return Some(MixAbHitTarget::CommitDraftButton);
        }
        if rect_contains(self.restore_button_rect, point) {
            return Some(MixAbHitTarget::RestoreSelectedButton);
        }
        for (idx, row_rect) in self.diff_row_rects.iter().enumerate() {
            if rect_contains(*row_rect, point) {
                return Some(MixAbHitTarget::DiffRow(idx));
            }
        }
        for (idx, node_rect) in self.snapshot_node_rects.iter().enumerate() {
            if rect_contains(*node_rect, point) {
                return Some(MixAbHitTarget::SnapshotNode(idx));
            }
        }
        None
    }
}

#[must_use]
pub fn rect_contains(rect: Rect, point: Vec2) -> bool {
    point.x >= rect.origin.x
        && point.x <= rect.origin.x + rect.size.x
        && point.y >= rect.origin.y
        && point.y <= rect.origin.y + rect.size.y
}
