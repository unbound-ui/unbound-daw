use unbound_ui::math::Rect;

use crate::views::collab_review_timeline_ui::state::{
    CollabTimelineUiSnapshot, MAX_VISIBLE_PEERS, STATUS_APPROVED, STATUS_CHANGES_REQUESTED,
    STATUS_OPEN, STATUS_RESOLVED, ThreadFilterTab,
};

#[derive(Debug, Clone)]
pub struct FilterTabRect {
    pub tab: ThreadFilterTab,
    pub rect: Rect,
}

#[derive(Debug, Clone)]
pub struct PeerChipRect {
    pub peer_id: String,
    pub rect: Rect,
}

#[derive(Debug, Clone)]
pub struct ThreadPinRect {
    pub thread_id: String,
    pub rect: Rect,
    pub anchor_x: f32,
}

#[derive(Debug, Clone)]
pub struct StatusActionRect {
    pub status_code: u8,
    pub rect: Rect,
}

#[derive(Debug, Clone)]
pub struct CollabTimelineLayout {
    pub width: f32,
    pub height: f32,
    pub filter_tabs: Vec<FilterTabRect>,
    pub follow_toggle_rect: Rect,
    pub peer_strip_rect: Rect,
    pub peer_chips: Vec<PeerChipRect>,
    pub timeline_rect: Rect,
    pub ruler_rect: Rect,
    pub pin_rects: Vec<ThreadPinRect>,
    pub detail_rect: Rect,
    pub jump_button_rect: Option<Rect>,
    pub status_buttons: Vec<StatusActionRect>,
}

#[must_use]
pub fn compute_layout(
    state: &CollabTimelineUiSnapshot,
    width_px: f32,
    height_px: f32,
) -> CollabTimelineLayout {
    let width = width_px.max(640.0);
    let height = height_px.max(420.0);
    let margin = 12.0;
    let inner_w = (width - margin * 2.0).max(600.0);

    let toolbar_y = 8.0;
    let toolbar_h = 28.0;
    let tab_w = 70.0;
    let tab_gap = 6.0;
    let mut filter_tabs = Vec::with_capacity(5);
    let mut tx = margin;
    for tab in ThreadFilterTab::all() {
        filter_tabs.push(FilterTabRect {
            tab,
            rect: Rect::new(tx, toolbar_y, tab_w, toolbar_h),
        });
        tx += tab_w + tab_gap;
    }

    let follow_w = 112.0;
    let follow_toggle_rect = Rect::new(
        (width - margin - follow_w).max(tx + 8.0),
        toolbar_y,
        follow_w,
        toolbar_h,
    );

    let peer_strip_y = toolbar_y + toolbar_h + 10.0;
    let peer_strip_h = 62.0;
    let peer_strip_rect = Rect::new(margin, peer_strip_y, inner_w, peer_strip_h);

    let visible_peers = state.peers.iter().take(MAX_VISIBLE_PEERS);
    let peer_count = state.peers.len().clamp(1, MAX_VISIBLE_PEERS);
    let chip_gap = 6.0;
    let chip_area_w = (inner_w - 20.0 - chip_gap * (peer_count.saturating_sub(1) as f32)).max(80.0);
    let chip_w = (chip_area_w / (peer_count as f32)).clamp(72.0, 180.0);
    let chip_h = 34.0;
    let mut peer_chips = Vec::with_capacity(peer_count);
    let mut cx = margin + 10.0;
    for peer in visible_peers {
        peer_chips.push(PeerChipRect {
            peer_id: peer.peer_id.clone(),
            rect: Rect::new(cx, peer_strip_y + 22.0, chip_w, chip_h),
        });
        cx += chip_w + chip_gap;
    }

    let timeline_y = peer_strip_y + peer_strip_h + 10.0;
    let detail_h = 104.0;
    let timeline_h = (height - timeline_y - detail_h - 18.0).max(160.0);
    let timeline_rect = Rect::new(margin, timeline_y, inner_w, timeline_h);
    let ruler_rect = Rect::new(margin + 12.0, timeline_y + 28.0, inner_w - 24.0, 26.0);

    let filtered: Vec<_> = state
        .pins
        .iter()
        .filter(|pin| state.active_filter.matches_status(pin.status_code))
        .take(24)
        .collect();
    let mut pin_rects = Vec::with_capacity(filtered.len());
    let track_x = ruler_rect.origin.x;
    let track_w = ruler_rect.size.width.max(120.0);
    let pin_w = 56.0;
    let pin_h = 26.0;
    let base_pin_y = ruler_rect.origin.y + ruler_rect.size.height + 12.0;
    let row_step = 30.0;
    for (idx, pin) in filtered.iter().enumerate() {
        let ratio = (pin.position_ratio.min(1000) as f32) / 1000.0;
        let anchor_x = track_x + ratio * track_w;
        let pin_x =
            (anchor_x - pin_w * 0.5).clamp(track_x, (track_x + track_w - pin_w).max(track_x));
        let lane = (idx % 3) as f32;
        let pin_y = base_pin_y + lane * row_step;
        pin_rects.push(ThreadPinRect {
            thread_id: pin.thread_id.clone(),
            rect: Rect::new(pin_x, pin_y, pin_w, pin_h),
            anchor_x,
        });
    }

    let detail_y = timeline_y + timeline_h + 10.0;
    let detail_rect = Rect::new(margin, detail_y, inner_w, detail_h);

    let has_selection = state
        .selected_thread_id
        .as_deref()
        .is_some_and(|id| state.pins.iter().any(|p| p.thread_id == id));

    let (jump_button_rect, status_buttons) = if has_selection {
        let btn_y = detail_y + detail_h - 36.0;
        let btn_h = 26.0;
        let jump_w = 96.0;
        let jump_rect = Rect::new(detail_rect.origin.x + 12.0, btn_y, jump_w, btn_h);
        let status_defs = [
            STATUS_OPEN,
            STATUS_CHANGES_REQUESTED,
            STATUS_APPROVED,
            STATUS_RESOLVED,
        ];
        let mut bx = jump_rect.origin.x + jump_w + 10.0;
        let sw = 92.0;
        let mut buttons = Vec::with_capacity(status_defs.len());
        for code in status_defs {
            if bx + sw <= detail_rect.origin.x + detail_rect.size.width - 10.0 {
                buttons.push(StatusActionRect {
                    status_code: code,
                    rect: Rect::new(bx, btn_y, sw, btn_h),
                });
            }
            bx += sw + 8.0;
        }
        (Some(jump_rect), buttons)
    } else {
        (None, Vec::new())
    };

    CollabTimelineLayout {
        width,
        height,
        filter_tabs,
        follow_toggle_rect,
        peer_strip_rect,
        peer_chips,
        timeline_rect,
        ruler_rect,
        pin_rects,
        detail_rect,
        jump_button_rect,
        status_buttons,
    }
}
