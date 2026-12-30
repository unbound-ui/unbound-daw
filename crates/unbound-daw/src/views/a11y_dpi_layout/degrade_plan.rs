use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use unbound_ui::math::Rect;

use crate::views::a11y_dpi_layout::copy::{
    COPY_STAGE_COMPACT_CHROME, COPY_STAGE_DRAWER_OVERFLOW, COPY_STAGE_FULL,
    COPY_STAGE_NARROW_EXCLUSIVE, COPY_TOGGLE_BOTTOM_DRAWER, COPY_TOGGLE_BOTTOM_DRAWER_A11Y,
    COPY_TOGGLE_LEFT_BROWSER, COPY_TOGGLE_LEFT_BROWSER_A11Y, COPY_TOGGLE_RIGHT_INSPECTOR,
    COPY_TOGGLE_RIGHT_INSPECTOR_A11Y, COPY_TOOLBAR_LOOP, COPY_TOOLBAR_LOOP_A11Y, COPY_TOOLBAR_PLAY,
    COPY_TOOLBAR_PLAY_A11Y, COPY_TOOLBAR_RECORD, COPY_TOOLBAR_RECORD_A11Y, COPY_TOOLBAR_STOP,
    COPY_TOOLBAR_STOP_A11Y, COPY_TRANSPORT_MODE_FULL, COPY_TRANSPORT_MODE_NARROW,
};
use crate::views::a11y_dpi_layout::dpi_profile::{
    DpiViewportProfile, MIN_SAFE_HIT_TARGET_PX, pixel_snap, snap_rect_inside,
};
use crate::views::a11y_dpi_layout::overflow_bar::{
    DrawerTabBarResult, DrawerTabSpec, OverflowBarResult, ToolbarItemSpec,
    default_bottom_drawer_tabs, default_top_toolbar_items, solve_bottom_drawer_tabs,
    solve_toolbar_overflow,
};
use crate::views::workspace_shell::BottomDrawerGroup;

pub const MIN_CENTER_CANVAS_WIDTH_PX: f32 = 420.0;
pub const MIN_CENTER_CANVAS_HEIGHT_PX: f32 = 180.0;
pub const SIDE_PANE_MIN_WIDTH_PX: f32 = 200.0;
pub const SIDE_PANE_MAX_WIDTH_PX: f32 = 340.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DegradeStage {
    Stage0Full,
    Stage1CompactChrome,
    Stage2DrawerOverflow,
    Stage3NarrowExclusive,
}

impl DegradeStage {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Stage0Full => COPY_STAGE_FULL,
            Self::Stage1CompactChrome => COPY_STAGE_COMPACT_CHROME,
            Self::Stage2DrawerOverflow => COPY_STAGE_DRAWER_OVERFLOW,
            Self::Stage3NarrowExclusive => COPY_STAGE_NARROW_EXCLUSIVE,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransportBarMode {
    #[default]
    Full,
    Narrow,
}

impl TransportBarMode {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Full => COPY_TRANSPORT_MODE_FULL,
            Self::Narrow => COPY_TRANSPORT_MODE_NARROW,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SidePanePriority {
    #[default]
    LeftBrowser,
    RightInspector,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HitTargetRect {
    pub id: String,
    pub label: String,
    pub accessible_name: String,
    pub rect: Rect,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WorkspacePaneRequest {
    pub left_browser_requested: bool,
    pub right_inspector_requested: bool,
    pub bottom_drawer_open: bool,
    pub left_width_px: f32,
    pub right_width_px: f32,
    pub bottom_height_px: f32,
    pub preferred_side: SidePanePriority,
    pub active_drawer_group: BottomDrawerGroup,
    pub active_drawer_tab_id: String,
    pub toolbar_items: Vec<ToolbarItemSpec>,
    pub drawer_tabs: Vec<DrawerTabSpec>,
}

impl Default for WorkspacePaneRequest {
    fn default() -> Self {
        let active_tab_id = "tab_piano_roll".to_string();
        Self {
            left_browser_requested: true,
            right_inspector_requested: true,
            bottom_drawer_open: true,
            left_width_px: 248.0,
            right_width_px: 264.0,
            bottom_height_px: 220.0,
            preferred_side: SidePanePriority::LeftBrowser,
            active_drawer_group: BottomDrawerGroup::Arrangement,
            drawer_tabs: default_bottom_drawer_tabs(&active_tab_id),
            toolbar_items: default_top_toolbar_items(),
            active_drawer_tab_id: active_tab_id,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ComputedWorkspaceLayout {
    pub profile: DpiViewportProfile,
    pub active_stages: BTreeSet<DegradeStage>,
    pub transport_mode: TransportBarMode,
    pub top_bar: Rect,
    pub transport_rect: Rect,
    pub toolbar_rect: Rect,
    pub toolbar_overflow: OverflowBarResult,
    pub left_browser: Option<Rect>,
    pub right_inspector: Option<Rect>,
    pub center_main: Rect,
    pub bottom_drawer_header: Rect,
    pub bottom_drawer_tabs: DrawerTabBarResult,
    pub bottom_drawer_body: Option<Rect>,
    pub status_bar: Rect,
    pub interactive_targets: Vec<HitTargetRect>,
}

#[must_use]
pub fn compute_degraded_layout(
    profile: DpiViewportProfile,
    request: &WorkspacePaneRequest,
) -> ComputedWorkspaceLayout {
    let bp = profile.breakpoint;
    let scale = profile.scale_factor;
    let pad = pixel_snap(bp.outer_padding_px(), scale);
    let gap = pixel_snap(bp.spacing_px(), scale);
    let font_size = bp.font_size_px();
    let viewport_bounds = Rect::new(
        0.0,
        0.0,
        profile.logical_width_px,
        profile.logical_height_px,
    );

    let inner_x = pad;
    let inner_w = (profile.logical_width_px - pad * 2.0).max(MIN_CENTER_CANVAS_WIDTH_PX);
    let top_h = pixel_snap(bp.top_bar_height_px(), scale);
    let drawer_hdr_h = pixel_snap(bp.drawer_header_height_px(), scale);
    let status_h = pixel_snap(bp.status_bar_height_px(), scale);

    let top_bar = snap_rect_inside(
        Rect::new(inner_x, pad, inner_w, top_h),
        viewport_bounds,
        scale,
    );
    let status_y =
        (profile.logical_height_px - pad - status_h).max(top_bar.origin.y + top_bar.size.y);
    let status_bar = snap_rect_inside(
        Rect::new(inner_x, status_y, inner_w, status_h),
        viewport_bounds,
        scale,
    );

    let mut active_stages = BTreeSet::new();
    let stage1_active = profile.is_compact() || profile.is_high_dpi();
    let transport_mode = if stage1_active {
        active_stages.insert(DegradeStage::Stage1CompactChrome);
        TransportBarMode::Narrow
    } else {
        TransportBarMode::Full
    };

    let desired_transport_w: f32 = match transport_mode {
        TransportBarMode::Full => 332.0,
        TransportBarMode::Narrow => 208.0,
    };
    let transport_w = pixel_snap(
        desired_transport_w.min((top_bar.size.x - 160.0).max(160.0)),
        scale,
    );
    let transport_rect = snap_rect_inside(
        Rect::new(
            top_bar.origin.x,
            top_bar.origin.y,
            transport_w,
            top_bar.size.y,
        ),
        top_bar,
        scale,
    );
    let toolbar_x = transport_rect.origin.x + transport_rect.size.x + gap;
    let toolbar_w = (top_bar.origin.x + top_bar.size.x - toolbar_x).max(MIN_SAFE_HIT_TARGET_PX);
    let toolbar_rect = snap_rect_inside(
        Rect::new(toolbar_x, top_bar.origin.y, toolbar_w, top_bar.size.y),
        top_bar,
        scale,
    );

    let toolbar_overflow = solve_toolbar_overflow(
        &request.toolbar_items,
        toolbar_rect,
        font_size,
        gap,
        scale,
        stage1_active,
    );
    if !toolbar_overflow.overflow_items.is_empty() {
        active_stages.insert(DegradeStage::Stage1CompactChrome);
    }

    let workspace_top_y = top_bar.origin.y + top_bar.size.y + gap;
    let workspace_bottom_limit = (status_bar.origin.y - gap).max(workspace_top_y);
    let available_vertical_h = (workspace_bottom_limit - workspace_top_y).max(0.0);

    let min_center_plus_header = MIN_CENTER_CANVAS_HEIGHT_PX + gap + drawer_hdr_h;
    let max_drawer_body_h = (available_vertical_h - min_center_plus_header - gap).max(0.0);
    let desired_body_h = if request.bottom_drawer_open && request.bottom_height_px.is_finite() {
        request.bottom_height_px.clamp(96.0, 420.0)
    } else {
        0.0
    };
    let actual_body_h = if request.bottom_drawer_open && max_drawer_body_h >= 72.0 {
        pixel_snap(desired_body_h.min(max_drawer_body_h), scale)
    } else {
        0.0
    };

    let (bottom_drawer_header, bottom_drawer_body, main_row_h) = if actual_body_h > 0.0 {
        let body_y = (workspace_bottom_limit - actual_body_h).max(workspace_top_y);
        let body_rect = snap_rect_inside(
            Rect::new(inner_x, body_y, inner_w, actual_body_h),
            viewport_bounds,
            scale,
        );
        let hdr_y = (body_rect.origin.y - gap - drawer_hdr_h).max(workspace_top_y);
        let hdr_rect = snap_rect_inside(
            Rect::new(inner_x, hdr_y, inner_w, drawer_hdr_h),
            viewport_bounds,
            scale,
        );
        let row_h = (hdr_rect.origin.y - gap - workspace_top_y).max(MIN_CENTER_CANVAS_HEIGHT_PX);
        (hdr_rect, Some(body_rect), row_h)
    } else {
        let hdr_y = (workspace_bottom_limit - drawer_hdr_h).max(workspace_top_y);
        let hdr_rect = snap_rect_inside(
            Rect::new(inner_x, hdr_y, inner_w, drawer_hdr_h),
            viewport_bounds,
            scale,
        );
        let row_h = (hdr_rect.origin.y - gap - workspace_top_y).max(MIN_CENTER_CANVAS_HEIGHT_PX);
        (hdr_rect, None, row_h)
    };

    let bottom_drawer_tabs = solve_bottom_drawer_tabs(
        &request.drawer_tabs,
        request.active_drawer_group,
        bottom_drawer_header,
        font_size,
        gap,
        scale,
    );
    if bottom_drawer_tabs.overflow_menu.is_some() {
        active_stages.insert(DegradeStage::Stage2DrawerOverflow);
    }

    let mut want_left = request.left_browser_requested;
    let mut want_right = request.right_inspector_requested;
    let narrow_exclusive = profile.is_narrow_exclusive();

    if narrow_exclusive && want_left && want_right {
        active_stages.insert(DegradeStage::Stage3NarrowExclusive);
        match request.preferred_side {
            SidePanePriority::LeftBrowser => want_right = false,
            SidePanePriority::RightInspector => want_left = false,
        }
    }

    let mut left_w = if want_left && request.left_width_px.is_finite() {
        request
            .left_width_px
            .clamp(SIDE_PANE_MIN_WIDTH_PX, SIDE_PANE_MAX_WIDTH_PX)
    } else {
        0.0
    };
    let mut right_w = if want_right && request.right_width_px.is_finite() {
        request
            .right_width_px
            .clamp(SIDE_PANE_MIN_WIDTH_PX, SIDE_PANE_MAX_WIDTH_PX)
    } else {
        0.0
    };

    let total_gaps = |has_l: bool, has_r: bool| -> f32 {
        (if has_l { gap } else { 0.0 }) + (if has_r { gap } else { 0.0 })
    };

    let remaining_for_center = inner_w - left_w - right_w - total_gaps(want_left, want_right);
    if remaining_for_center < MIN_CENTER_CANVAS_WIDTH_PX {
        active_stages.insert(DegradeStage::Stage3NarrowExclusive);
        if want_left && want_right {
            match request.preferred_side {
                SidePanePriority::LeftBrowser => {
                    want_right = false;
                    right_w = 0.0;
                }
                SidePanePriority::RightInspector => {
                    want_left = false;
                    left_w = 0.0;
                }
            }
        }
    }

    let max_single_side = (inner_w - MIN_CENTER_CANVAS_WIDTH_PX - gap).max(0.0);
    if want_left && !want_right {
        if max_single_side >= SIDE_PANE_MIN_WIDTH_PX {
            left_w = pixel_snap(left_w.min(max_single_side), scale);
        } else {
            want_left = false;
            left_w = 0.0;
        }
    } else if want_right && !want_left {
        if max_single_side >= SIDE_PANE_MIN_WIDTH_PX {
            right_w = pixel_snap(right_w.min(max_single_side), scale);
        } else {
            want_right = false;
            right_w = 0.0;
        }
    } else if want_left && want_right {
        let side_budget = (inner_w - MIN_CENTER_CANVAS_WIDTH_PX - gap * 2.0).max(0.0);
        if left_w + right_w > side_budget {
            let ratio = side_budget / (left_w + right_w).max(1.0);
            left_w = pixel_snap((left_w * ratio).max(SIDE_PANE_MIN_WIDTH_PX), scale);
            right_w = pixel_snap((right_w * ratio).max(SIDE_PANE_MIN_WIDTH_PX), scale);
            if left_w + right_w > side_budget {
                match request.preferred_side {
                    SidePanePriority::LeftBrowser => {
                        want_right = false;
                        right_w = 0.0;
                    }
                    SidePanePriority::RightInspector => {
                        want_left = false;
                        left_w = 0.0;
                    }
                }
            }
        } else {
            left_w = pixel_snap(left_w, scale);
            right_w = pixel_snap(right_w, scale);
        }
    }

    let main_bounds = Rect::new(inner_x, workspace_top_y, inner_w, main_row_h);
    let left_browser = if want_left && left_w >= SIDE_PANE_MIN_WIDTH_PX {
        Some(snap_rect_inside(
            Rect::new(inner_x, workspace_top_y, left_w, main_row_h),
            main_bounds,
            scale,
        ))
    } else {
        None
    };

    let right_inspector = if want_right && right_w >= SIDE_PANE_MIN_WIDTH_PX {
        let rx = (inner_x + inner_w - right_w).max(inner_x);
        Some(snap_rect_inside(
            Rect::new(rx, workspace_top_y, right_w, main_row_h),
            main_bounds,
            scale,
        ))
    } else {
        None
    };

    let center_x = left_browser
        .map(|r| r.origin.x + r.size.x + gap)
        .unwrap_or(inner_x);
    let center_right = right_inspector
        .map(|r| r.origin.x - gap)
        .unwrap_or(inner_x + inner_w);
    let center_w = (center_right - center_x).max(0.0);
    let center_main = snap_rect_inside(
        Rect::new(center_x, workspace_top_y, center_w, main_row_h),
        main_bounds,
        scale,
    );

    if active_stages.is_empty() {
        active_stages.insert(DegradeStage::Stage0Full);
    }

    let mut interactive_targets = Vec::new();
    push_transport_targets(
        transport_rect,
        transport_mode,
        gap,
        scale,
        &mut interactive_targets,
    );
    for slot in &toolbar_overflow.visible_items {
        interactive_targets.push(HitTargetRect {
            id: slot.id.clone(),
            label: slot.label.display_text.clone(),
            accessible_name: slot.accessible_name.clone(),
            rect: slot.hit_rect,
        });
    }
    if let Some(more) = &toolbar_overflow.more_button {
        interactive_targets.push(HitTargetRect {
            id: more.id.clone(),
            label: more.label.display_text.clone(),
            accessible_name: more.accessible_name.clone(),
            rect: more.hit_rect,
        });
    }
    for slot in &bottom_drawer_tabs.visible_tabs {
        interactive_targets.push(HitTargetRect {
            id: slot.id.clone(),
            label: slot.label.display_text.clone(),
            accessible_name: slot.accessible_name.clone(),
            rect: slot.hit_rect,
        });
    }
    if let Some(menu) = &bottom_drawer_tabs.overflow_menu {
        interactive_targets.push(HitTargetRect {
            id: menu.trigger_slot.id.clone(),
            label: menu.trigger_slot.label.display_text.clone(),
            accessible_name: menu.trigger_slot.accessible_name.clone(),
            rect: menu.trigger_slot.hit_rect,
        });
    }
    push_status_bar_targets(status_bar, gap, scale, &mut interactive_targets);

    ComputedWorkspaceLayout {
        profile,
        active_stages,
        transport_mode,
        top_bar,
        transport_rect,
        toolbar_rect,
        toolbar_overflow,
        left_browser,
        right_inspector,
        center_main,
        bottom_drawer_header,
        bottom_drawer_tabs,
        bottom_drawer_body,
        status_bar,
        interactive_targets,
    }
}

fn push_transport_targets(
    transport_rect: Rect,
    mode: TransportBarMode,
    gap: f32,
    scale: f32,
    out: &mut Vec<HitTargetRect>,
) {
    let buttons = [
        ("transport_play", COPY_TOOLBAR_PLAY, COPY_TOOLBAR_PLAY_A11Y),
        ("transport_stop", COPY_TOOLBAR_STOP, COPY_TOOLBAR_STOP_A11Y),
        (
            "transport_record",
            COPY_TOOLBAR_RECORD,
            COPY_TOOLBAR_RECORD_A11Y,
        ),
        ("transport_loop", COPY_TOOLBAR_LOOP, COPY_TOOLBAR_LOOP_A11Y),
    ];
    let btn_w: f32 = match mode {
        TransportBarMode::Full => 48.0,
        TransportBarMode::Narrow => 36.0,
    };
    let btn_h = transport_rect
        .size
        .y
        .max(MIN_SAFE_HIT_TARGET_PX)
        .min(transport_rect.size.y);
    let mut cursor_x = transport_rect.origin.x;
    for (id, label, a11y) in buttons {
        let end_x = transport_rect.origin.x + transport_rect.size.x;
        let w = btn_w.min((end_x - cursor_x).max(0.0));
        if w < MIN_SAFE_HIT_TARGET_PX {
            break;
        }
        let rect = snap_rect_inside(
            Rect::new(cursor_x, transport_rect.origin.y, w, btn_h),
            transport_rect,
            scale,
        );
        out.push(HitTargetRect {
            id: id.to_string(),
            label: label.to_string(),
            accessible_name: a11y.to_string(),
            rect,
        });
        cursor_x = rect.origin.x + rect.size.x + gap;
    }
}

fn push_status_bar_targets(status_bar: Rect, gap: f32, scale: f32, out: &mut Vec<HitTargetRect>) {
    let toggles = [
        (
            "status_toggle_left",
            COPY_TOGGLE_LEFT_BROWSER,
            COPY_TOGGLE_LEFT_BROWSER_A11Y,
            62.0_f32,
        ),
        (
            "status_toggle_bottom",
            COPY_TOGGLE_BOTTOM_DRAWER,
            COPY_TOGGLE_BOTTOM_DRAWER_A11Y,
            52.0_f32,
        ),
        (
            "status_toggle_right",
            COPY_TOGGLE_RIGHT_INSPECTOR,
            COPY_TOGGLE_RIGHT_INSPECTOR_A11Y,
            62.0_f32,
        ),
    ];
    let btn_h = status_bar
        .size
        .y
        .max(MIN_SAFE_HIT_TARGET_PX)
        .min(status_bar.size.y);
    let mut cursor_x = status_bar.origin.x;
    for (id, label, a11y, w) in toggles {
        let end_x = status_bar.origin.x + status_bar.size.x;
        let actual_w = w.min((end_x - cursor_x).max(0.0));
        if actual_w < MIN_SAFE_HIT_TARGET_PX {
            break;
        }
        let rect = snap_rect_inside(
            Rect::new(cursor_x, status_bar.origin.y, actual_w, btn_h),
            status_bar,
            scale,
        );
        out.push(HitTargetRect {
            id: id.to_string(),
            label: label.to_string(),
            accessible_name: a11y.to_string(),
            rect,
        });
        cursor_x = rect.origin.x + rect.size.x + gap;
    }
}
