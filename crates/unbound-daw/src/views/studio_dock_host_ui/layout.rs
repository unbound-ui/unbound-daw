use unbound_daw_core::window_layout_model::{
    DockNode, DockRect, FloatingWindowMode, MonitorId, PaneId, WindowLayoutState,
    resolve_dock_rects,
};
use unbound_ui::math::{Rect, Vec2};

pub const DOCK_HOST_HEADER_HEIGHT_PX: f32 = 44.0;
pub const DOCK_HOST_STATUS_HEIGHT_PX: f32 = 28.0;
pub const DOCK_HOST_PADDING_PX: f32 = 10.0;
pub const DOCK_HOST_GAP_PX: f32 = 8.0;
pub const DOCK_HOST_MIN_VIEWPORT_W: f32 = 320.0;
pub const DOCK_HOST_MIN_VIEWPORT_H: f32 = 240.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockHostBreakpoint {
    Compact,
    Standard,
    UltraWide,
}

impl DockHostBreakpoint {
    #[must_use]
    pub fn from_width(width_px: f32) -> Self {
        if width_px < 1500.0 {
            Self::Compact
        } else if width_px < 2400.0 {
            Self::Standard
        } else {
            Self::UltraWide
        }
    }

    #[must_use]
    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::Compact => "紧凑视口",
            Self::Standard => "标准视口",
            Self::UltraWide => "超宽视口",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DockPaneGeometry {
    pub pane_id: PaneId,
    pub rect: Rect,
    pub active_studio_id: Option<String>,
    pub tab_count: usize,
    pub wrapped_toolbar_rows: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FloatingPreviewGeometry {
    pub window_id: u32,
    pub studio_id: String,
    pub rect: Rect,
    pub minimized: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DockHostGeometry {
    pub viewport_size: Vec2,
    pub breakpoint: DockHostBreakpoint,
    pub header_rect: Rect,
    pub body_rect: Rect,
    pub status_rect: Rect,
    pub panes: Vec<DockPaneGeometry>,
    pub floating_previews: Vec<FloatingPreviewGeometry>,
}

fn clamp_rect_inside(rect: Rect, bounds: Rect) -> Rect {
    let x = rect
        .origin
        .x
        .clamp(bounds.origin.x, bounds.origin.x + bounds.size.x);
    let y = rect
        .origin
        .y
        .clamp(bounds.origin.y, bounds.origin.y + bounds.size.y);
    let max_w = (bounds.origin.x + bounds.size.x - x).max(0.0);
    let max_h = (bounds.origin.y + bounds.size.y - y).max(0.0);
    let w = rect.size.x.clamp(0.0, max_w);
    let h = rect.size.y.clamp(0.0, max_h);
    Rect::new(x, y, w, h)
}

fn collect_pane_metadata(node: &DockNode, out: &mut Vec<(PaneId, Option<String>, usize)>) {
    match node {
        DockNode::Split { first, second, .. } => {
            collect_pane_metadata(first, out);
            collect_pane_metadata(second, out);
        }
        DockNode::TabGroup {
            pane_id,
            studio_ids,
            active_index,
            ..
        } => {
            let active = studio_ids.get(*active_index).cloned();
            out.push((*pane_id, active, studio_ids.len()));
        }
    }
}

#[must_use]
pub fn compute_dock_host_geometry(
    layout: &WindowLayoutState,
    monitor_id: MonitorId,
    viewport_size: Vec2,
) -> DockHostGeometry {
    let w = if viewport_size.x.is_finite() {
        viewport_size.x.clamp(DOCK_HOST_MIN_VIEWPORT_W, 3840.0)
    } else {
        1280.0
    };
    let h = if viewport_size.y.is_finite() {
        viewport_size.y.clamp(DOCK_HOST_MIN_VIEWPORT_H, 2160.0)
    } else {
        720.0
    };
    let safe_viewport = Vec2::new(w, h);
    let root_bounds = Rect::new(0.0, 0.0, w, h);
    let breakpoint = DockHostBreakpoint::from_width(w);

    let pad = DOCK_HOST_PADDING_PX.min(w * 0.05).min(h * 0.05);
    let inner_w = (w - pad * 2.0).max(0.0);
    let header_h = DOCK_HOST_HEADER_HEIGHT_PX
        .min((h - pad * 2.0) * 0.25)
        .max(24.0);
    let status_h = DOCK_HOST_STATUS_HEIGHT_PX
        .min((h - pad * 2.0) * 0.2)
        .max(20.0);
    let gap = DOCK_HOST_GAP_PX;

    let header_rect = clamp_rect_inside(Rect::new(pad, pad, inner_w, header_h), root_bounds);
    let status_y = (h - pad - status_h).max(header_rect.origin.y + header_rect.size.y);
    let status_rect = clamp_rect_inside(Rect::new(pad, status_y, inner_w, status_h), root_bounds);

    let body_y = (header_rect.origin.y + header_rect.size.y + gap).min(status_rect.origin.y);
    let body_h = (status_rect.origin.y - body_y - gap).max(0.0);
    let body_rect = clamp_rect_inside(Rect::new(pad, body_y, inner_w, body_h), root_bounds);

    let mut panes = Vec::new();
    let dock_root = layout
        .screen_docks
        .get(&monitor_id)
        .or_else(|| layout.screen_docks.values().next());

    if let Some(root_node) = dock_root {
        let resolved = resolve_dock_rects(
            root_node,
            DockRect::new(
                body_rect.origin.x,
                body_rect.origin.y,
                body_rect.size.x,
                body_rect.size.y,
            ),
            gap,
        );
        let mut meta_list = Vec::new();
        collect_pane_metadata(root_node, &mut meta_list);
        for (pane_id, active_studio_id, tab_count) in meta_list {
            if let Some(drect) = resolved.get(&pane_id) {
                let rect = clamp_rect_inside(
                    Rect::new(drect.x, drect.y, drect.width, drect.height),
                    body_rect,
                );
                let wrapped_toolbar_rows = if rect.size.x < 720.0 { 2 } else { 1 };
                panes.push(DockPaneGeometry {
                    pane_id,
                    rect,
                    active_studio_id,
                    tab_count,
                    wrapped_toolbar_rows,
                });
            }
        }
    }

    let mut floating_previews = Vec::new();
    let mut float_offset = 0.0_f32;
    for win in layout.floating_windows.values() {
        if win.mode == FloatingWindowMode::Docked {
            continue;
        }
        let preview_w = (body_rect.size.x * 0.42)
            .clamp(220.0, 560.0)
            .min(body_rect.size.x);
        let preview_h = if win.mode == FloatingWindowMode::Minimized {
            34.0_f32.min(body_rect.size.y)
        } else {
            (body_rect.size.y * 0.56)
                .clamp(160.0, 420.0)
                .min(body_rect.size.y)
        };
        let px = (body_rect.origin.x + body_rect.size.x - preview_w - 12.0 - float_offset)
            .max(body_rect.origin.x);
        let py = (body_rect.origin.y + 12.0 + float_offset)
            .min((body_rect.origin.y + body_rect.size.y - preview_h).max(body_rect.origin.y));
        let rect = clamp_rect_inside(Rect::new(px, py, preview_w, preview_h), body_rect);
        floating_previews.push(FloatingPreviewGeometry {
            window_id: win.window_id,
            studio_id: win.studio_id.clone(),
            rect,
            minimized: win.mode == FloatingWindowMode::Minimized,
        });
        float_offset += 18.0;
    }

    DockHostGeometry {
        viewport_size: safe_viewport,
        breakpoint,
        header_rect,
        body_rect,
        status_rect,
        panes,
        floating_previews,
    }
}
