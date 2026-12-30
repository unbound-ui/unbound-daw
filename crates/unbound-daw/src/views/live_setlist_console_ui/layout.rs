use unbound_ui::math::{Rect, Vec2};

use crate::views::live_setlist_console_ui::state::{
    LiveSetlistConsoleAction, LiveSetlistConsoleState, MAX_VISIBLE_CUE_CHIPS,
    MAX_VISIBLE_SONG_ROWS, SetlistFilter,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HitTargetRect {
    pub rect: Rect,
}

impl HitTargetRect {
    #[must_use]
    pub fn contains(&self, point: Vec2) -> bool {
        point.x >= self.rect.x
            && point.x <= self.rect.x + self.rect.width
            && point.y >= self.rect.y
            && point.y <= self.rect.y + self.rect.height
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SongRowGeometry {
    pub song_index: usize,
    pub rect: Rect,
    pub progress_track: Rect,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CueChipGeometry {
    pub cue_id: String,
    pub label: String,
    pub rect: Rect,
    pub is_active: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FilterTabGeometry {
    pub filter: SetlistFilter,
    pub rect: Rect,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LiveSetlistConsoleLayout {
    pub bounds: Rect,
    pub status_bar: Rect,
    pub lock_badge_button: Rect,
    pub queue_panel: Rect,
    pub queue_header: Rect,
    pub filter_tabs: Vec<FilterTabGeometry>,
    pub song_rows: Vec<SongRowGeometry>,
    pub teleprompter_panel: Rect,
    pub cue_current_card: Rect,
    pub cue_next_card: Rect,
    pub cue_progress_track: Rect,
    pub cue_chips: Vec<CueChipGeometry>,
    pub control_strip: Rect,
    pub arm_next_button: Rect,
    pub switch_now_button: Rect,
    pub crossfade_readout_rect: Rect,
    pub window_start: usize,
    pub window_end: usize,
    pub filtered_total: usize,
}

#[must_use]
pub fn compute_layout(state: &LiveSetlistConsoleState, bounds: Rect) -> LiveSetlistConsoleLayout {
    let pad = (bounds.width * 0.012).clamp(8.0, 18.0);
    let gap = (bounds.width * 0.01).clamp(6.0, 14.0);
    let status_h = (bounds.height * 0.09).clamp(44.0, 68.0);
    let strip_h = (bounds.height * 0.11).clamp(52.0, 80.0);

    let status_bar = Rect::new(bounds.x, bounds.y, bounds.width, status_h);
    let lock_w = (status_bar.width * 0.13).clamp(96.0, 152.0);
    let lock_h = (status_h - 14.0).clamp(28.0, 42.0);
    let lock_badge_button = Rect::new(
        status_bar.x + status_bar.width - pad - lock_w,
        status_bar.y + (status_h - lock_h) * 0.5,
        lock_w,
        lock_h,
    );

    let control_strip = Rect::new(
        bounds.x,
        bounds.y + bounds.height - strip_h,
        bounds.width,
        strip_h,
    );

    let body_y = status_bar.y + status_bar.height + gap;
    let body_h = (control_strip.y - gap - body_y).max(120.0);
    let inner_w = (bounds.width - pad * 2.0 - gap).max(200.0);
    let queue_w = (inner_w * 0.34).clamp(180.0, 460.0);
    let tele_w = (inner_w - queue_w).max(160.0);

    let queue_panel = Rect::new(bounds.x + pad, body_y, queue_w, body_h);
    let teleprompter_panel = Rect::new(queue_panel.x + queue_w + gap, body_y, tele_w, body_h);

    let queue_header_h = 30.0;
    let queue_header = Rect::new(
        queue_panel.x + 10.0,
        queue_panel.y + 8.0,
        (queue_panel.width - 20.0).max(80.0),
        queue_header_h,
    );

    let tab_bar_y = queue_header.y + queue_header.height + 4.0;
    let tab_h = 26.0;
    let tab_gap = 6.0;
    let tab_w = ((queue_header.width - tab_gap * 2.0) / 3.0).max(36.0);
    let mut filter_tabs = Vec::with_capacity(SetlistFilter::ALL.len());
    for (idx, &filter) in SetlistFilter::ALL.iter().enumerate() {
        filter_tabs.push(FilterTabGeometry {
            filter,
            rect: Rect::new(
                queue_header.x + idx as f32 * (tab_w + tab_gap),
                tab_bar_y,
                tab_w,
                tab_h,
            ),
        });
    }

    let (visible_indices, window_start, window_end, filtered_total) = state.visible_song_window();
    let list_y = tab_bar_y + tab_h + 8.0;
    let list_h = (queue_panel.y + queue_panel.height - 10.0 - list_y).max(32.0);
    let row_count = visible_indices.len().min(MAX_VISIBLE_SONG_ROWS);
    let row_gap = 4.0;
    let row_slot = if row_count == 0 {
        0.0
    } else {
        ((list_h - row_gap * row_count.saturating_sub(1) as f32) / MAX_VISIBLE_SONG_ROWS as f32)
            .clamp(22.0, 44.0)
    };
    let mut song_rows = Vec::with_capacity(row_count);
    for (vis_idx, &song_index) in visible_indices
        .iter()
        .take(MAX_VISIBLE_SONG_ROWS)
        .enumerate()
    {
        let ry = list_y + vis_idx as f32 * (row_slot + row_gap);
        if ry + row_slot > queue_panel.y + queue_panel.height - 4.0 {
            break;
        }
        let rect = Rect::new(queue_header.x, ry, queue_header.width, row_slot);
        let progress_track = Rect::new(
            rect.x + 8.0,
            rect.y + rect.height - 6.0,
            (rect.width - 16.0).max(24.0),
            3.5,
        );
        song_rows.push(SongRowGeometry {
            song_index,
            rect,
            progress_track,
        });
    }

    let tele_pad = 16.0;
    let tele_inner_w = (teleprompter_panel.width - tele_pad * 2.0).max(120.0);
    let chip_bar_h = 34.0;
    let progress_h = 10.0;
    let next_card_h = (teleprompter_panel.height * 0.23).clamp(58.0, 128.0);
    let current_card_h =
        (teleprompter_panel.height - tele_pad * 2.0 - next_card_h - progress_h - chip_bar_h - 34.0)
            .max(88.0);

    let cue_current_card = Rect::new(
        teleprompter_panel.x + tele_pad,
        teleprompter_panel.y + tele_pad,
        tele_inner_w,
        current_card_h,
    );
    let cue_progress_track = Rect::new(
        cue_current_card.x,
        cue_current_card.y + cue_current_card.height + 10.0,
        tele_inner_w,
        progress_h,
    );
    let cue_next_card = Rect::new(
        cue_current_card.x,
        cue_progress_track.y + progress_h + 10.0,
        tele_inner_w,
        next_card_h,
    );

    let chip_y = cue_next_card.y + cue_next_card.height + 12.0;
    let mut cue_chips = Vec::new();
    if let Some(song) = state.active_song() {
        let chip_count = song.cues.len().min(MAX_VISIBLE_CUE_CHIPS);
        if chip_count > 0 {
            let chip_gap = 8.0;
            let chip_w = ((tele_inner_w - chip_gap * chip_count.saturating_sub(1) as f32)
                / chip_count as f32)
                .max(48.0);
            for (c_idx, cue) in song.cues.iter().take(chip_count).enumerate() {
                cue_chips.push(CueChipGeometry {
                    cue_id: cue.cue_id.clone(),
                    label: cue.label.clone(),
                    rect: Rect::new(
                        cue_current_card.x + c_idx as f32 * (chip_w + chip_gap),
                        chip_y,
                        chip_w,
                        chip_bar_h,
                    ),
                    is_active: c_idx == state.active_cue_index,
                });
            }
        }
    }

    let btn_h = (strip_h - 18.0).clamp(32.0, 48.0);
    let btn_y = control_strip.y + (strip_h - btn_h) * 0.5;
    let arm_w = (control_strip.width * 0.16).clamp(112.0, 180.0);
    let switch_w = (control_strip.width * 0.16).clamp(112.0, 180.0);
    let arm_next_button = Rect::new(control_strip.x + pad, btn_y, arm_w, btn_h);
    let switch_now_button = Rect::new(
        arm_next_button.x + arm_next_button.width + 10.0,
        btn_y,
        switch_w,
        btn_h,
    );
    let crossfade_x = switch_now_button.x + switch_now_button.width + 14.0;
    let crossfade_w = (control_strip.x + control_strip.width - pad - crossfade_x).max(80.0);
    let crossfade_readout_rect = Rect::new(crossfade_x, btn_y, crossfade_w, btn_h);

    LiveSetlistConsoleLayout {
        bounds,
        status_bar,
        lock_badge_button,
        queue_panel,
        queue_header,
        filter_tabs,
        song_rows,
        teleprompter_panel,
        cue_current_card,
        cue_next_card,
        cue_progress_track,
        cue_chips,
        control_strip,
        arm_next_button,
        switch_now_button,
        crossfade_readout_rect,
        window_start,
        window_end,
        filtered_total,
    }
}

fn rect_contains(rect: Rect, point: Vec2) -> bool {
    point.x >= rect.x
        && point.x <= rect.x + rect.width
        && point.y >= rect.y
        && point.y <= rect.y + rect.height
}

#[must_use]
pub fn hit_test(
    layout: &LiveSetlistConsoleLayout,
    point: Vec2,
) -> Option<LiveSetlistConsoleAction> {
    if rect_contains(layout.lock_badge_button, point) {
        return Some(LiveSetlistConsoleAction::ToggleShowLock);
    }
    if rect_contains(layout.arm_next_button, point) {
        return Some(LiveSetlistConsoleAction::ArmNext);
    }
    if rect_contains(layout.switch_now_button, point) {
        return Some(LiveSetlistConsoleAction::TriggerSwitchNow);
    }
    for tab in &layout.filter_tabs {
        if rect_contains(tab.rect, point) {
            return Some(LiveSetlistConsoleAction::SelectFilter(tab.filter));
        }
    }
    for row in &layout.song_rows {
        if rect_contains(row.rect, point) {
            return Some(LiveSetlistConsoleAction::ArmSong(row.song_index));
        }
    }
    for chip in &layout.cue_chips {
        if rect_contains(chip.rect, point) {
            return Some(LiveSetlistConsoleAction::JumpCue(chip.cue_id.clone()));
        }
    }
    None
}
