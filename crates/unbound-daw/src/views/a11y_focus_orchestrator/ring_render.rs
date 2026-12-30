use unbound_app::prelude::{
    AppContext, AppEvent, Application, BadgeDesc, Dim, DirtyFlags, EventOutcome, RawNodeDesc, Role,
    TextStyle, ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::a11y_focus_orchestrator::copy::{
    COPY_BADGE_ACTIVE_NODE, COPY_BADGE_ACTIVE_ZONE, COPY_BADGE_MODAL_LOCKED,
    COPY_BADGE_NORMAL_MODE, COPY_BADGE_TEXT_GUARD, COPY_BADGE_THEME_PREFIX, COPY_BANNER_IDLE,
    COPY_CANVAS_SEMANTIC_NAME, COPY_HINT_COLLAPSED, COPY_HINT_MODAL_ESC, COPY_PANEL_SEMANTIC_NAME,
    COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE,
};
use crate::views::a11y_focus_orchestrator::router::FocusOrchestrator;
use crate::views::a11y_focus_orchestrator::types::{
    FocusWorkspace, MIN_FOCUS_TARGET_PX, enforce_min_focus_target,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub const MAX_OVERLAY_RING_PRIMITIVES: usize = 48;
pub const MAX_DIAGNOSTIC_CANVAS_PRIMITIVES: usize = 420;
pub const HIGH_CONTRAST_MIN_RING_RATIO: f64 = 7.0;
pub const STANDARD_MIN_RING_RATIO: f64 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FocusRingStyle {
    pub theme_id: DawThemeId,
    pub outer_ring: Rgba8,
    pub inner_contrast_ring: Rgba8,
    pub focus_glow: Rgba8,
    pub surface_bg: Rgba8,
    pub zone_bg: Rgba8,
    pub zone_active_bg: Rgba8,
    pub zone_border: Rgba8,
    pub zone_active_border: Rgba8,
    pub node_bg: Rgba8,
    pub node_border: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub modal_bg: Rgba8,
    pub modal_scrim: Rgba8,
}

impl FocusRingStyle {
    #[must_use]
    pub const fn from_theme(theme_id: DawThemeId) -> Self {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        Self {
            theme_id,
            outer_ring: tokens.border.focus_ring,
            inner_contrast_ring: tokens.surface.canvas,
            focus_glow: tokens.accent.soft,
            surface_bg: tokens.surface.canvas,
            zone_bg: tokens.surface.panel,
            zone_active_bg: tokens.surface.card,
            zone_border: tokens.border.control_border,
            zone_active_border: tokens.border.focus_ring,
            node_bg: tokens.surface.overlay,
            node_border: tokens.border.strong,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            modal_bg: tokens.surface.overlay,
            modal_scrim: tokens.surface.canvas.with_alpha(180),
        }
    }

    #[must_use]
    pub fn min_required_contrast(self) -> f64 {
        if self.theme_id.is_high_contrast() {
            HIGH_CONTRAST_MIN_RING_RATIO
        } else {
            STANDARD_MIN_RING_RATIO
        }
    }

    #[must_use]
    pub fn outer_vs_inner_contrast(self) -> f64 {
        contrast_ratio(self.outer_ring, self.inner_contrast_ring)
    }

    #[must_use]
    pub fn outer_vs_zone_contrast(self) -> f64 {
        contrast_ratio(self.outer_ring, self.zone_active_bg)
    }

    #[must_use]
    pub fn outer_vs_node_contrast(self) -> f64 {
        contrast_ratio(self.outer_ring, self.node_bg)
    }

    #[must_use]
    pub fn meets_contrast_threshold(self) -> bool {
        let required = self.min_required_contrast();
        self.outer_vs_inner_contrast() >= required
            && self.outer_vs_zone_contrast() >= required
            && self.outer_vs_node_contrast() >= required
    }
}

#[must_use]
pub fn build_focus_ring_overlay_commands(
    target_rect: Rect,
    theme_id: DawThemeId,
    corner_radius: f32,
) -> Vec<Draw2dCommand> {
    let style = FocusRingStyle::from_theme(theme_id);
    let clamped = enforce_min_focus_target(target_rect);
    let radius = corner_radius.clamp(2.0, 12.0);
    let outer_stroke = if theme_id.is_high_contrast() {
        3.0
    } else {
        2.25
    };

    let glow_rect = Rect::new(
        (clamped.origin.x - 4.0).max(0.0),
        (clamped.origin.y - 4.0).max(0.0),
        clamped.size.x + 8.0,
        clamped.size.y + 8.0,
    );
    let outer_rect = Rect::new(
        (clamped.origin.x - 2.0).max(0.0),
        (clamped.origin.y - 2.0).max(0.0),
        clamped.size.x + 4.0,
        clamped.size.y + 4.0,
    );
    let inner_rect = Rect::new(
        clamped.origin.x + 1.0,
        clamped.origin.y + 1.0,
        (clamped.size.x - 2.0).max(MIN_FOCUS_TARGET_PX - 2.0),
        (clamped.size.y - 2.0).max(MIN_FOCUS_TARGET_PX - 2.0),
    );

    vec![
        Draw2dCommand::RoundedRect {
            rect: glow_rect,
            radii: [radius + 3.0; 4],
            fill: Draw2dColor::Token(Token::NONE),
            stroke: style.focus_glow.to_draw2d(),
            stroke_width: 3.0,
            opacity: 0.72,
        },
        Draw2dCommand::RoundedRect {
            rect: outer_rect,
            radii: [radius + 1.5; 4],
            fill: Draw2dColor::Token(Token::NONE),
            stroke: style.outer_ring.to_draw2d(),
            stroke_width: outer_stroke,
            opacity: 1.0,
        },
        Draw2dCommand::RoundedRect {
            rect: inner_rect,
            radii: [radius; 4],
            fill: Draw2dColor::Token(Token::NONE),
            stroke: style.inner_contrast_ring.to_draw2d(),
            stroke_width: 1.5,
            opacity: 1.0,
        },
    ]
}

#[must_use]
pub fn build_focus_topology_canvas_commands(
    orchestrator: &FocusOrchestrator,
    canvas_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    let style = FocusRingStyle::from_theme(theme_id);
    let w = canvas_size.x.max(480.0);
    let h = canvas_size.y.max(320.0);
    let pad = 12.0;
    let gap = 10.0;
    let banner_h = 30.0;
    let grid_h = (h - pad * 2.0 - banner_h - gap).max(220.0);
    let cols = 4usize;
    let rows = 2usize;
    let card_w = ((w - pad * 2.0 - gap * (cols as f32 - 1.0)) / cols as f32).max(104.0);
    let card_h = ((grid_h - gap * (rows as f32 - 1.0)) / rows as f32).max(104.0);

    let mut cmds = Vec::with_capacity(128);
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, w, h),
        fill: style.surface_bg.to_draw2d(),
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let active_ws = orchestrator.active_workspace;
    let focused_id = orchestrator.focused_id();

    for ws in FocusWorkspace::ALL {
        let idx = ws.index();
        let col = idx % cols;
        let row = idx / cols;
        let x = pad + col as f32 * (card_w + gap);
        let y = pad + row as f32 * (card_h + gap);
        let card_rect = Rect::new(x, y, card_w, card_h);
        let is_visible = orchestrator.graph.is_workspace_visible(ws);
        let is_active = ws == active_ws && !orchestrator.is_modal_trapped();

        cmds.push(Draw2dCommand::RoundedRect {
            rect: card_rect,
            radii: [6.0; 4],
            fill: if is_active {
                style.zone_active_bg.to_draw2d()
            } else {
                style.zone_bg.to_draw2d()
            },
            stroke: if is_active {
                style.zone_active_border.to_draw2d()
            } else {
                style.zone_border.to_draw2d()
            },
            stroke_width: if is_active { 1.75 } else { 1.0 },
            opacity: if is_visible { 1.0 } else { 0.45 },
        });

        let header_title = if is_visible {
            format!("{}. {}", idx + 1, ws.label())
        } else {
            format!("{}. {}（{}）", idx + 1, ws.label(), COPY_HINT_COLLAPSED)
        };
        cmds.push(Draw2dCommand::text(
            Rect::new(x + 10.0, y + 8.0, (card_w - 20.0).max(40.0), 18.0),
            header_title,
            12.0,
            if is_active {
                style.text_primary.to_draw2d()
            } else {
                style.text_secondary.to_draw2d()
            },
        ));

        let ws_nodes = orchestrator.graph.workspace_nodes(ws);
        let visible_slots = ws_nodes.len().min(4);
        let list_top = y + 32.0;
        let avail_h = (card_h - 40.0).max(MIN_FOCUS_TARGET_PX);
        let item_gap = 6.0;
        let item_h = if visible_slots > 0 {
            ((avail_h - item_gap * (visible_slots.saturating_sub(1) as f32)) / visible_slots as f32)
                .clamp(MIN_FOCUS_TARGET_PX, 32.0)
        } else {
            MIN_FOCUS_TARGET_PX
        };

        for (slot_idx, node) in ws_nodes.into_iter().take(visible_slots).enumerate() {
            let item_y = list_top + slot_idx as f32 * (item_h + item_gap);
            if item_y + MIN_FOCUS_TARGET_PX > y + card_h - 4.0 {
                break;
            }
            let item_rect = enforce_min_focus_target(Rect::new(
                x + 8.0,
                item_y,
                (card_w - 16.0).max(MIN_FOCUS_TARGET_PX),
                item_h,
            ));
            let is_focused =
                focused_id == Some(node.id.as_str()) && !orchestrator.is_modal_trapped();
            let is_roving = orchestrator.graph.roving_node(ws) == Some(node.id.as_str());

            cmds.push(Draw2dCommand::RoundedRect {
                rect: item_rect,
                radii: [4.0; 4],
                fill: style.node_bg.to_draw2d(),
                stroke: if is_roving {
                    style.zone_active_border.to_draw2d()
                } else {
                    style.node_border.to_draw2d()
                },
                stroke_width: if is_roving { 1.25 } else { 1.0 },
                opacity: if is_visible && node.is_focusable() {
                    1.0
                } else {
                    0.5
                },
            });

            let item_label = if let Some(spec) = &node.numeric_step {
                format!("{} · {}", node.label, spec.formatted_value())
            } else {
                node.label.clone()
            };
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    item_rect.origin.x + 8.0,
                    item_rect.origin.y + 4.0,
                    (item_rect.size.x - 16.0).max(24.0),
                    (item_rect.size.y - 8.0).max(16.0),
                ),
                item_label,
                11.0,
                style.text_primary.to_draw2d(),
            ));

            if is_focused {
                cmds.extend(build_focus_ring_overlay_commands(item_rect, theme_id, 4.0));
            }
        }
    }

    if let Some(trap) = orchestrator.active_trap() {
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(0.0, 0.0, w, h),
            fill: style.modal_scrim.to_draw2d(),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        let modal_w = (w * 0.44).clamp(300.0, 460.0);
        let modal_h = 200.0;
        let modal_rect = Rect::new((w - modal_w) * 0.5, (h - modal_h) * 0.5, modal_w, modal_h);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: modal_rect,
            radii: [8.0; 4],
            fill: style.modal_bg.to_draw2d(),
            stroke: style.outer_ring.to_draw2d(),
            stroke_width: 1.75,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                modal_rect.origin.x + 16.0,
                modal_rect.origin.y + 12.0,
                (modal_rect.size.x - 32.0).max(80.0),
                20.0,
            ),
            trap.title.clone(),
            13.5,
            style.text_primary.to_draw2d(),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                modal_rect.origin.x + 16.0,
                modal_rect.origin.y + modal_rect.size.y - 24.0,
                (modal_rect.size.x - 32.0).max(80.0),
                16.0,
            ),
            COPY_HINT_MODAL_ESC,
            10.5,
            style.text_secondary.to_draw2d(),
        ));

        for (idx, node_id) in trap.node_ids.iter().take(3).enumerate() {
            let Some(node) = orchestrator.graph.node_by_id(node_id) else {
                continue;
            };
            let btn_rect = enforce_min_focus_target(Rect::new(
                modal_rect.origin.x + 16.0,
                modal_rect.origin.y + 44.0 + idx as f32 * 40.0,
                modal_rect.size.x - 32.0,
                30.0,
            ));
            cmds.push(Draw2dCommand::RoundedRect {
                rect: btn_rect,
                radii: [5.0; 4],
                fill: style.zone_active_bg.to_draw2d(),
                stroke: style.node_border.to_draw2d(),
                stroke_width: 1.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    btn_rect.origin.x + 10.0,
                    btn_rect.origin.y + 6.0,
                    (btn_rect.size.x - 20.0).max(40.0),
                    18.0,
                ),
                node.label.clone(),
                11.5,
                style.text_primary.to_draw2d(),
            ));
            if focused_id == Some(node.id.as_str()) {
                cmds.extend(build_focus_ring_overlay_commands(btn_rect, theme_id, 5.0));
            }
        }
    }

    let banner_rect = Rect::new(pad, h - banner_h - 6.0, w - pad * 2.0, banner_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: banner_rect,
        radii: [5.0; 4],
        fill: style.zone_active_bg.to_draw2d(),
        stroke: style.outer_ring.to_draw2d(),
        stroke_width: 1.0,
        opacity: 0.96,
    });
    let banner_text = orchestrator
        .announcements
        .latest_message()
        .unwrap_or(COPY_BANNER_IDLE);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            banner_rect.origin.x + 10.0,
            banner_rect.origin.y + 6.0,
            (banner_rect.size.x - 20.0).max(80.0),
            18.0,
        ),
        banner_text,
        11.5,
        style.text_primary.to_draw2d(),
    ));

    cmds
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FocusDiagnosticViewportMetrics {
    pub viewport_width: f32,
    pub viewport_height: f32,
    pub scale_factor: f32,
    pub canvas_size: Vec2,
    pub compact: bool,
}

impl FocusDiagnosticViewportMetrics {
    #[must_use]
    pub fn from_viewport(width: f32, height: f32, scale_factor: f32) -> Self {
        let vw = width.max(640.0);
        let vh = height.max(480.0);
        let compact = vw <= 1080.0;
        let canvas_w = (vw - 24.0).max(520.0);
        let canvas_h = (vh - 104.0).max(320.0);
        Self {
            viewport_width: vw,
            viewport_height: vh,
            scale_factor: scale_factor.max(1.0),
            canvas_size: Vec2::new(canvas_w, canvas_h),
            compact,
        }
    }
}

pub fn build_focus_orchestrator_diagnostic_view(
    orchestrator: &FocusOrchestrator,
    metrics: FocusDiagnosticViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.viewport_width))
        .height(Dim::px(metrics.viewport_height))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(12.0, 10.0, 12.0, 10.0))
        .gap(8.0);

    view.container(ui_key!("a11y_focus_orchestrator_root"), root_desc, |root| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill(Token::SURFACE_RAISED.raw())
            .padding(Edges::ltrb(10.0, 6.0, 10.0, 6.0))
            .gap(8.0);
        root.container(
            ui_key!("a11y_focus_orchestrator_header"),
            header_desc,
            |bar| {
                bar.text(
                    ui_key!("a11y_focus_orchestrator_title"),
                    COPY_PANEL_TITLE,
                    TextStyle::sized(if metrics.compact { 14.0 } else { 15.5 }),
                );
                bar.badge(
                    ui_key!("a11y_focus_orchestrator_subtitle"),
                    BadgeDesc::label(COPY_PANEL_SUBTITLE),
                );
                bar.badge(
                    ui_key!("a11y_focus_orchestrator_zone"),
                    BadgeDesc::label(format!(
                        "{}：{}",
                        COPY_BADGE_ACTIVE_ZONE,
                        orchestrator.active_workspace.label()
                    )),
                );
                if let Some(node) = orchestrator.focused_node() {
                    bar.badge(
                        ui_key!("a11y_focus_orchestrator_node"),
                        BadgeDesc::label(format!("{}：{}", COPY_BADGE_ACTIVE_NODE, node.label)),
                    );
                }
                let status_label = if orchestrator.is_modal_trapped() {
                    COPY_BADGE_MODAL_LOCKED
                } else if orchestrator.is_text_input_focused() {
                    COPY_BADGE_TEXT_GUARD
                } else {
                    COPY_BADGE_NORMAL_MODE
                };
                bar.badge(
                    ui_key!("a11y_focus_orchestrator_status"),
                    BadgeDesc::label(status_label),
                );
                bar.badge(
                    ui_key!("a11y_focus_orchestrator_theme"),
                    BadgeDesc::label(format!(
                        "{}：{}",
                        COPY_BADGE_THEME_PREFIX,
                        orchestrator.theme.short_name()
                    )),
                );
            },
        );

        let cmds = build_focus_topology_canvas_commands(
            orchestrator,
            metrics.canvas_size,
            orchestrator.theme,
        );
        root.canvas_draw_list(
            ui_key!("a11y_focus_orchestrator_canvas"),
            Some(metrics.canvas_size),
            cmds,
        );
        root.declare_semantic(
            ui_key!("a11y_focus_orchestrator_canvas"),
            Role::Group,
            COPY_CANVAS_SEMANTIC_NAME,
        );
        root.declare_semantic(
            ui_key!("a11y_focus_orchestrator_root"),
            Role::Group,
            COPY_PANEL_SEMANTIC_NAME,
        );
    });
}

pub struct FocusOrchestratorHarnessApp {
    pub initial_state: FocusOrchestrator,
    pub metrics: FocusDiagnosticViewportMetrics,
}

impl FocusOrchestratorHarnessApp {
    #[must_use]
    pub fn new(state: FocusOrchestrator, width: f32, height: f32, scale_factor: f32) -> Self {
        Self {
            initial_state: state,
            metrics: FocusDiagnosticViewportMetrics::from_viewport(width, height, scale_factor),
        }
    }
}

impl Application for FocusOrchestratorHarnessApp {
    type State = FocusOrchestrator;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.initial_state.clone()
    }

    fn reduce(
        &mut self,
        _state: &mut Self::State,
        _event: AppEvent,
        _ctx: &mut AppContext,
    ) -> EventOutcome {
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_focus_orchestrator_diagnostic_view(state, self.metrics, builder);
    }
}
