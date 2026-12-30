use unbound_app::prelude::{BadgeDesc, Dim, RawNodeDesc, Role, TextStyle, ui_key};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::a11y_dpi_layout::copy::{
    COPY_AUDIT_FAILED, COPY_AUDIT_PASSED, COPY_PANEL_ACCESSIBLE_NAME, COPY_PANEL_TITLE,
    COPY_PREVIEW_CANVAS_ACCESSIBLE_NAME, COPY_VIOLATION_CENTER_CANVAS,
    COPY_VIOLATION_CONTROL_OVERLAP, COPY_VIOLATION_HIT_TARGET, COPY_VIOLATION_OVERFLOW,
    COPY_VIOLATION_PANE_OVERLAP, COPY_VIOLATION_PRIMITIVE_BUDGET, format_audit_badge,
    format_center_canvas_badge,
};
use crate::views::a11y_dpi_layout::degrade_plan::{
    ComputedWorkspaceLayout, MIN_CENTER_CANVAS_HEIGHT_PX, MIN_CENTER_CANVAS_WIDTH_PX,
    WorkspacePaneRequest, compute_degraded_layout,
};
use crate::views::a11y_dpi_layout::dpi_profile::{DpiViewportProfile, MIN_SAFE_HIT_TARGET_PX};
use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

pub const MAX_FRAME_DRAW2D_PRIMITIVES: usize = 280;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LayoutViolationKind {
    ViewportOverflow,
    PaneOverlap,
    ControlOverlap,
    HitTargetTooSmall,
    CenterCanvasTooSmall,
    PrimitiveBudgetExceeded,
}

impl LayoutViolationKind {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::ViewportOverflow => COPY_VIOLATION_OVERFLOW,
            Self::PaneOverlap => COPY_VIOLATION_PANE_OVERLAP,
            Self::ControlOverlap => COPY_VIOLATION_CONTROL_OVERLAP,
            Self::HitTargetTooSmall => COPY_VIOLATION_HIT_TARGET,
            Self::CenterCanvasTooSmall => COPY_VIOLATION_CENTER_CANVAS,
            Self::PrimitiveBudgetExceeded => COPY_VIOLATION_PRIMITIVE_BUDGET,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutViolation {
    pub kind: LayoutViolationKind,
    pub subject: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LayoutAuditReport {
    pub profile: DpiViewportProfile,
    pub zero_overflow: bool,
    pub zero_overlap: bool,
    pub min_hit_target_px: f32,
    pub min_hit_target_passed: bool,
    pub center_canvas_passed: bool,
    pub primitive_count: usize,
    pub primitive_budget_passed: bool,
    pub violations: Vec<LayoutViolation>,
}

impl LayoutAuditReport {
    #[must_use]
    pub fn is_all_passed(&self) -> bool {
        self.zero_overflow
            && self.zero_overlap
            && self.min_hit_target_passed
            && self.center_canvas_passed
            && self.primitive_budget_passed
            && self.violations.is_empty()
    }

    #[must_use]
    pub fn status_label(&self) -> &'static str {
        if self.is_all_passed() {
            COPY_AUDIT_PASSED
        } else {
            COPY_AUDIT_FAILED
        }
    }
}

#[must_use]
pub fn audit_layout(layout: &ComputedWorkspaceLayout, primitive_count: usize) -> LayoutAuditReport {
    let mut violations = Vec::new();
    let max_x = layout.profile.logical_width_px + 0.5;
    let max_y = layout.profile.logical_height_px + 0.5;

    let mut panes: Vec<(&str, Rect)> = vec![
        ("top_bar", layout.top_bar),
        ("center_main", layout.center_main),
        ("bottom_drawer_header", layout.bottom_drawer_header),
        ("status_bar", layout.status_bar),
    ];
    if let Some(left) = layout.left_browser {
        panes.push(("left_browser", left));
    }
    if let Some(right) = layout.right_inspector {
        panes.push(("right_inspector", right));
    }
    if let Some(body) = layout.bottom_drawer_body {
        panes.push(("bottom_drawer_body", body));
    }

    let mut zero_overflow = true;
    for (name, rect) in &panes {
        if !rect_fits_bounds(*rect, max_x, max_y) {
            zero_overflow = false;
            violations.push(LayoutViolation {
                kind: LayoutViolationKind::ViewportOverflow,
                subject: (*name).to_string(),
                detail: COPY_VIOLATION_OVERFLOW.to_string(),
            });
        }
    }

    for target in &layout.interactive_targets {
        if !rect_fits_bounds(target.rect, max_x, max_y) {
            zero_overflow = false;
            violations.push(LayoutViolation {
                kind: LayoutViolationKind::ViewportOverflow,
                subject: target.id.clone(),
                detail: COPY_VIOLATION_OVERFLOW.to_string(),
            });
        }
    }

    let mut zero_overlap = true;
    for i in 0..panes.len() {
        for j in (i + 1)..panes.len() {
            if rects_strictly_overlap(panes[i].1, panes[j].1) {
                zero_overlap = false;
                violations.push(LayoutViolation {
                    kind: LayoutViolationKind::PaneOverlap,
                    subject: format!("{} / {}", panes[i].0, panes[j].0),
                    detail: COPY_VIOLATION_PANE_OVERLAP.to_string(),
                });
            }
        }
    }

    for i in 0..layout.interactive_targets.len() {
        for j in (i + 1)..layout.interactive_targets.len() {
            if rects_strictly_overlap(
                layout.interactive_targets[i].rect,
                layout.interactive_targets[j].rect,
            ) {
                zero_overlap = false;
                violations.push(LayoutViolation {
                    kind: LayoutViolationKind::ControlOverlap,
                    subject: format!(
                        "{} / {}",
                        layout.interactive_targets[i].id, layout.interactive_targets[j].id
                    ),
                    detail: COPY_VIOLATION_CONTROL_OVERLAP.to_string(),
                });
            }
        }
    }

    let mut min_hit_target_px = f32::INFINITY;
    let mut min_hit_target_passed = true;
    for target in &layout.interactive_targets {
        let min_dim = target.rect.size.x.min(target.rect.size.y);
        if min_dim < min_hit_target_px {
            min_hit_target_px = min_dim;
        }
        if min_dim + 0.01 < MIN_SAFE_HIT_TARGET_PX {
            min_hit_target_passed = false;
            violations.push(LayoutViolation {
                kind: LayoutViolationKind::HitTargetTooSmall,
                subject: target.id.clone(),
                detail: COPY_VIOLATION_HIT_TARGET.to_string(),
            });
        }
    }
    if !min_hit_target_px.is_finite() {
        min_hit_target_px = 0.0;
    }

    let center_canvas_passed = layout.center_main.size.x + 0.01 >= MIN_CENTER_CANVAS_WIDTH_PX
        && layout.center_main.size.y + 0.01 >= MIN_CENTER_CANVAS_HEIGHT_PX;
    if !center_canvas_passed {
        violations.push(LayoutViolation {
            kind: LayoutViolationKind::CenterCanvasTooSmall,
            subject: "center_main".to_string(),
            detail: COPY_VIOLATION_CENTER_CANVAS.to_string(),
        });
    }

    let primitive_budget_passed = primitive_count <= MAX_FRAME_DRAW2D_PRIMITIVES;
    if !primitive_budget_passed {
        violations.push(LayoutViolation {
            kind: LayoutViolationKind::PrimitiveBudgetExceeded,
            subject: "frame_draw2d".to_string(),
            detail: COPY_VIOLATION_PRIMITIVE_BUDGET.to_string(),
        });
    }

    LayoutAuditReport {
        profile: layout.profile,
        zero_overflow,
        zero_overlap,
        min_hit_target_px,
        min_hit_target_passed,
        center_canvas_passed,
        primitive_count,
        primitive_budget_passed,
        violations,
    }
}

#[must_use]
pub fn audit_full_matrix(
    request: &WorkspacePaneRequest,
    theme_id: DawThemeId,
) -> Vec<LayoutAuditReport> {
    DpiViewportProfile::standard_matrix()
        .into_iter()
        .map(|(_, _, profile)| {
            let layout = compute_degraded_layout(profile, request);
            let commands = build_layout_preview_draw_commands(&layout, theme_id);
            audit_layout(&layout, commands.len())
        })
        .collect()
}

#[must_use]
pub fn build_layout_preview_draw_commands(
    layout: &ComputedWorkspaceLayout,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    let tokens = StudioThemeTokens::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(96);

    let bg_fill = tokens.surface.canvas.to_draw2d();
    let panel_fill = tokens.surface.panel.to_draw2d();
    let card_fill = tokens.surface.card.to_draw2d();
    let overlay_fill = tokens.surface.overlay.to_draw2d();
    let border_subtle = tokens.border.subtle.to_draw2d();
    let border_strong = tokens.border.strong.to_draw2d();
    let accent_primary = tokens.accent.primary.to_draw2d();
    let accent_soft = tokens.accent.soft.to_draw2d();
    let grid_line = tokens.timeline.grid_bar.to_draw2d();
    let playhead_color = tokens.timeline.playhead.to_draw2d();
    let status_ok = tokens.status.success.to_draw2d();

    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(
            0.0,
            0.0,
            layout.profile.logical_width_px,
            layout.profile.logical_height_px,
        ),
        fill: bg_fill,
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.top_bar,
        radii: [4.0; 4],
        fill: panel_fill,
        stroke: border_subtle,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.transport_rect,
        radii: [3.0; 4],
        fill: card_fill,
        stroke: border_strong,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    if let Some(left) = layout.left_browser {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: left,
            radii: [4.0; 4],
            fill: panel_fill,
            stroke: border_subtle,
            stroke_width: 1.0,
            opacity: 1.0,
        });
    }

    if let Some(right) = layout.right_inspector {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: right,
            radii: [4.0; 4],
            fill: panel_fill,
            stroke: border_subtle,
            stroke_width: 1.0,
            opacity: 1.0,
        });
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.center_main,
        radii: [4.0; 4],
        fill: card_fill,
        stroke: border_strong,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let grid_columns = 6usize;
    let col_step = layout.center_main.size.x / grid_columns as f32;
    for idx in 1..grid_columns {
        let x = layout.center_main.origin.x + col_step * idx as f32;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, layout.center_main.origin.y + 2.0),
            end: Vec2::new(
                x,
                layout.center_main.origin.y + layout.center_main.size.y - 2.0,
            ),
            color: grid_line,
            width: 1.0,
            opacity: 0.45,
        });
    }

    let playhead_x = layout.center_main.origin.x + layout.center_main.size.x * 0.32;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(playhead_x, layout.center_main.origin.y + 1.0),
        end: Vec2::new(
            playhead_x,
            layout.center_main.origin.y + layout.center_main.size.y - 1.0,
        ),
        color: playhead_color,
        width: 1.5,
        opacity: 0.95,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.bottom_drawer_header,
        radii: [4.0; 4],
        fill: panel_fill,
        stroke: border_subtle,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    if let Some(body) = layout.bottom_drawer_body {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: body,
            radii: [4.0; 4],
            fill: overlay_fill,
            stroke: border_subtle,
            stroke_width: 1.0,
            opacity: 1.0,
        });
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.status_bar,
        radii: [3.0; 4],
        fill: panel_fill,
        stroke: border_subtle,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let max_target_draws = 64usize;
    for (idx, target) in layout
        .interactive_targets
        .iter()
        .take(max_target_draws)
        .enumerate()
    {
        let is_overflow_trigger = target.id.contains("overflow_more");
        let fill = if is_overflow_trigger {
            accent_soft
        } else if idx == 0 {
            status_ok
        } else {
            card_fill
        };
        let stroke = if is_overflow_trigger {
            accent_primary
        } else {
            border_subtle
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: target.rect,
            radii: [3.0; 4],
            fill,
            stroke,
            stroke_width: 1.0,
            opacity: 1.0,
        });
    }

    cmds
}

pub fn build_dpi_layout_inspector_view(
    layout: &ComputedWorkspaceLayout,
    report: &LayoutAuditReport,
    theme_id: DawThemeId,
    view: &mut ViewBuilder<'_>,
) {
    let preview_w = layout.profile.logical_width_px.clamp(360.0, 960.0);
    let preview_h = layout.profile.logical_height_px.clamp(240.0, 560.0);
    let commands = build_layout_preview_draw_commands(layout, theme_id);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(preview_w))
        .height(Dim::px(preview_h))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(12.0, 10.0, 12.0, 10.0))
        .gap(8.0);

    view.container(
        ui_key!("a11y_dpi_layout_inspector_root"),
        root_desc,
        |root| {
            let header_desc = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .fill(Token::SURFACE_RAISED.raw())
                .padding(Edges::ltrb(10.0, 6.0, 10.0, 6.0))
                .gap(8.0);
            root.container(
                ui_key!("a11y_dpi_layout_inspector_header"),
                header_desc,
                |hdr| {
                    hdr.text(
                        ui_key!("a11y_dpi_layout_inspector_title"),
                        COPY_PANEL_TITLE,
                        TextStyle::sized(14.0),
                    );
                    hdr.badge(
                        ui_key!("a11y_dpi_layout_scale_badge"),
                        BadgeDesc::label(layout.profile.scale_preset.label()),
                    );
                    hdr.badge(
                        ui_key!("a11y_dpi_layout_bp_badge"),
                        BadgeDesc::label(layout.profile.breakpoint.label()),
                    );
                    hdr.badge(
                        ui_key!("a11y_dpi_layout_center_badge"),
                        BadgeDesc::label(format_center_canvas_badge(
                            layout.center_main.size.x,
                            layout.center_main.size.y,
                        )),
                    );
                    hdr.badge(
                        ui_key!("a11y_dpi_layout_audit_badge"),
                        BadgeDesc::label(format_audit_badge(
                            report.is_all_passed(),
                            layout.toolbar_overflow.overflow_items.len(),
                            layout
                                .bottom_drawer_tabs
                                .overflow_menu
                                .as_ref()
                                .map_or(0, |m| m.total_overflow_count),
                        )),
                    );
                },
            );

            let canvas_w = (preview_w - 24.0).max(320.0);
            let canvas_h = (preview_h - 68.0).max(160.0);
            root.canvas_draw_list(
                ui_key!("a11y_dpi_layout_preview_canvas"),
                Some(Vec2::new(canvas_w, canvas_h)),
                commands,
            );
            root.declare_semantic(
                ui_key!("a11y_dpi_layout_preview_canvas"),
                Role::Group,
                COPY_PREVIEW_CANVAS_ACCESSIBLE_NAME,
            );
            root.declare_semantic(
                ui_key!("a11y_dpi_layout_inspector_root"),
                Role::Group,
                COPY_PANEL_ACCESSIBLE_NAME,
            );
        },
    );
}

fn rect_fits_bounds(rect: Rect, max_x: f32, max_y: f32) -> bool {
    rect.origin.x >= -0.5
        && rect.origin.y >= -0.5
        && rect.size.x >= 0.0
        && rect.size.y >= 0.0
        && (rect.origin.x + rect.size.x) <= max_x
        && (rect.origin.y + rect.size.y) <= max_y
}

fn rects_strictly_overlap(a: Rect, b: Rect) -> bool {
    let eps = 0.25;
    let x_overlap =
        a.origin.x + a.size.x > b.origin.x + eps && b.origin.x + b.size.x > a.origin.x + eps;
    let y_overlap =
        a.origin.y + a.size.y > b.origin.y + eps && b.origin.y + b.size.y > a.origin.y + eps;
    x_overlap && y_overlap
}
