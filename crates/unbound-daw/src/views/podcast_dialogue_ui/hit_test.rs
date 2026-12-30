use unbound_ui::math::Rect;

use crate::views::podcast_dialogue_ui::state::{
    MAX_DUCKING_DEPTH_DB, MAX_RENDERED_SPEAKERS, MAX_RENDERED_TRIM_CANDIDATES,
    MIN_DUCKING_DEPTH_DB, PodcastDialogueAction, PodcastDialogueViewState, Point, clamp_f32,
    sanitize_f32,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PodcastDialogueLayout {
    pub root: Rect,
    pub toolbar: Rect,
    pub apply_trim_button: Rect,
    pub undo_trim_button: Rect,
    pub ducking_slider: Rect,
    pub ruler: Rect,
    pub speaker_header_column: Rect,
    pub timeline_lanes: Rect,
    pub ducking_panel: Rect,
    pub ducking_plot: Rect,
    pub lane_height: f32,
    pub visible_speakers: usize,
}

impl PodcastDialogueLayout {
    #[must_use]
    pub fn compute(state: &PodcastDialogueViewState, bounds: Rect) -> Self {
        let origin_x = sanitize_f32(bounds.origin.x, 0.0);
        let origin_y = sanitize_f32(bounds.origin.y, 0.0);
        let width = sanitize_f32(bounds.size.x, 960.0).max(360.0);
        let height = sanitize_f32(bounds.size.y, 540.0).max(260.0);
        let root = Rect::new(origin_x, origin_y, width, height);

        let pad = 8.0_f32;
        let toolbar_h = 40.0_f32;
        let ruler_h = 24.0_f32;
        let gap = 6.0_f32;

        let toolbar = Rect::new(origin_x + pad, origin_y + pad, width - pad * 2.0, toolbar_h);

        let slider_w = clamp_f32(toolbar.size.x * 0.17, 108.0, 168.0);
        let undo_w = 104.0_f32;
        let apply_w = 138.0_f32;
        let btn_h = 26.0_f32;
        let btn_y = toolbar.origin.y + (toolbar.size.y - btn_h) * 0.5;

        let slider_x = (toolbar.origin.x + toolbar.size.x - slider_w - 8.0).max(toolbar.origin.x);
        let undo_x = (slider_x - undo_w - 8.0).max(toolbar.origin.x);
        let apply_x = (undo_x - apply_w - 8.0).max(toolbar.origin.x);

        let apply_trim_button = Rect::new(apply_x, btn_y, apply_w, btn_h);
        let undo_trim_button = Rect::new(undo_x, btn_y, undo_w, btn_h);
        let ducking_slider = Rect::new(slider_x, btn_y, slider_w, btn_h);

        let body_y = toolbar.origin.y + toolbar.size.y + gap;
        let body_h = (height - (body_y - origin_y) - pad).max(120.0);

        let header_w = clamp_f32((width - pad * 2.0) * 0.22, 152.0, 224.0);
        let timeline_x = origin_x + pad + header_w + gap;
        let timeline_w = (width - pad * 2.0 - header_w - gap).max(120.0);

        let ducking_h = if state.show_ducking_overlay {
            clamp_f32(body_h * 0.26, 76.0, 148.0)
        } else {
            0.0
        };
        let ducking_gap = if state.show_ducking_overlay { gap } else { 0.0 };

        let lanes_total_h = (body_h - ruler_h - ducking_h - ducking_gap).max(72.0);
        let ruler = Rect::new(timeline_x, body_y, timeline_w, ruler_h);
        let lanes_y = body_y + ruler_h;
        let speaker_header_column = Rect::new(origin_x + pad, lanes_y, header_w, lanes_total_h);
        let timeline_lanes = Rect::new(timeline_x, lanes_y, timeline_w, lanes_total_h);

        let ducking_panel_y = lanes_y + lanes_total_h + ducking_gap;
        let ducking_panel = Rect::new(
            origin_x + pad,
            ducking_panel_y,
            width - pad * 2.0,
            ducking_h,
        );
        let ducking_plot = if state.show_ducking_overlay {
            Rect::new(
                timeline_x,
                ducking_panel_y + 22.0,
                timeline_w,
                (ducking_h - 28.0).max(24.0),
            )
        } else {
            Rect::ZERO
        };

        let visible_speakers = state.speakers.len().min(MAX_RENDERED_SPEAKERS);
        let lane_slots = visible_speakers.max(1) as f32;
        let lane_height = (lanes_total_h / lane_slots).max(20.0);

        Self {
            root,
            toolbar,
            apply_trim_button,
            undo_trim_button,
            ducking_slider,
            ruler,
            speaker_header_column,
            timeline_lanes,
            ducking_panel,
            ducking_plot,
            lane_height,
            visible_speakers,
        }
    }

    #[must_use]
    pub fn speaker_header_rect(&self, index: usize) -> Rect {
        Rect::new(
            self.speaker_header_column.origin.x,
            self.speaker_header_column.origin.y + (index as f32) * self.lane_height,
            self.speaker_header_column.size.x,
            (self.lane_height - 2.0).max(16.0),
        )
    }

    #[must_use]
    pub fn speaker_lane_rect(&self, index: usize) -> Rect {
        Rect::new(
            self.timeline_lanes.origin.x,
            self.timeline_lanes.origin.y + (index as f32) * self.lane_height,
            self.timeline_lanes.size.x,
            (self.lane_height - 2.0).max(16.0),
        )
    }

    #[must_use]
    pub fn time_ms_to_x(&self, time_ms: u64, viewport_duration_ms: u64) -> f32 {
        let dur = viewport_duration_ms.max(1_000) as f64;
        let norm = (time_ms as f64 / dur).clamp(0.0, 1.0) as f32;
        self.timeline_lanes.origin.x + norm * self.timeline_lanes.size.x
    }

    #[must_use]
    pub fn x_to_time_ms(&self, x: f32, viewport_duration_ms: u64) -> u64 {
        let safe_x = sanitize_f32(x, self.timeline_lanes.origin.x);
        let width = self.timeline_lanes.size.x.max(1.0);
        let norm = ((safe_x - self.timeline_lanes.origin.x) / width).clamp(0.0, 1.0) as f64;
        let dur = viewport_duration_ms.max(1_000) as f64;
        (norm * dur).round() as u64
    }

    #[must_use]
    pub fn trim_candidate_rect(
        &self,
        start_ms: u64,
        end_ms: u64,
        viewport_duration_ms: u64,
    ) -> Rect {
        let x0 = self.time_ms_to_x(start_ms, viewport_duration_ms);
        let x1 = self.time_ms_to_x(end_ms.max(start_ms), viewport_duration_ms);
        let width = (x1 - x0).max(6.0);
        let clamped_x = clamp_f32(
            x0,
            self.timeline_lanes.origin.x,
            (self.timeline_lanes.origin.x + self.timeline_lanes.size.x - width)
                .max(self.timeline_lanes.origin.x),
        );
        Rect::new(
            clamped_x,
            self.timeline_lanes.origin.y,
            width.min(self.timeline_lanes.size.x),
            self.timeline_lanes.size.y,
        )
    }

    #[must_use]
    pub fn ducking_slider_x_to_depth_db(&self, x: f32) -> f64 {
        let safe_x = sanitize_f32(x, self.ducking_slider.origin.x);
        let width = self.ducking_slider.size.x.max(1.0);
        let norm = ((safe_x - self.ducking_slider.origin.x) / width).clamp(0.0, 1.0) as f64;
        let depth = MIN_DUCKING_DEPTH_DB + norm * (MAX_DUCKING_DEPTH_DB - MIN_DUCKING_DEPTH_DB);
        (depth * 2.0).round() / 2.0
    }
}

#[must_use]
pub fn rect_contains_point(rect: Rect, point: Point) -> bool {
    if !point.x.is_finite() || !point.y.is_finite() {
        return false;
    }
    if rect.size.x <= 0.0 || rect.size.y <= 0.0 {
        return false;
    }
    point.x >= rect.origin.x
        && point.x <= rect.origin.x + rect.size.x
        && point.y >= rect.origin.y
        && point.y <= rect.origin.y + rect.size.y
}

#[must_use]
pub fn hit_test_podcast_dialogue(
    state: &PodcastDialogueViewState,
    bounds: Rect,
    point: Point,
) -> Option<PodcastDialogueAction> {
    if !point.x.is_finite() || !point.y.is_finite() {
        return None;
    }
    let layout = PodcastDialogueLayout::compute(state, bounds);
    if !rect_contains_point(layout.root, point) {
        return None;
    }

    if rect_contains_point(layout.apply_trim_button, point) {
        return Some(PodcastDialogueAction::ApplyOneClickSilenceTrim);
    }

    if rect_contains_point(layout.undo_trim_button, point) {
        return Some(PodcastDialogueAction::UndoSilenceTrimPreview);
    }

    if rect_contains_point(layout.ducking_slider, point) {
        let depth_db = layout.ducking_slider_x_to_depth_db(point.x);
        return Some(PodcastDialogueAction::UpdateDuckingDepthDb { depth_db });
    }

    let duration_ms = state.safe_viewport_duration_ms();
    if rect_contains_point(layout.ruler, point) {
        let position_ms = layout.x_to_time_ms(point.x, duration_ms);
        return Some(PodcastDialogueAction::SeekPlayheadMs { position_ms });
    }

    if rect_contains_point(layout.speaker_header_column, point) {
        for idx in 0..layout.visible_speakers {
            if rect_contains_point(layout.speaker_header_rect(idx), point)
                && let Some(speaker) = state.speakers.get(idx)
            {
                return Some(PodcastDialogueAction::SelectSpeakerTrack {
                    track_id: speaker.track_id.clone(),
                });
            }
        }
    }

    if state.show_trim_preview && rect_contains_point(layout.timeline_lanes, point) {
        for (idx, candidate) in state
            .trim_candidates
            .iter()
            .take(MAX_RENDERED_TRIM_CANDIDATES)
            .enumerate()
        {
            let rect =
                layout.trim_candidate_rect(candidate.start_ms, candidate.end_ms, duration_ms);
            if rect_contains_point(rect, point) {
                return Some(PodcastDialogueAction::ToggleTrimCandidateExempt { index: idx });
            }
        }
    }

    if rect_contains_point(layout.timeline_lanes, point) {
        let position_ms = layout.x_to_time_ms(point.x, duration_ms);
        return Some(PodcastDialogueAction::SeekPlayheadMs { position_ms });
    }

    None
}
