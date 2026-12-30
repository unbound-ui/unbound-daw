use std::f32::consts::{PI, TAU};

use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    AppContext, AppEvent, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc, Role,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::physical_resonator_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_AXIS_DAMPING_HIGH, COPY_AXIS_DAMPING_LOW,
    COPY_AXIS_STIFFNESS_HIGH, COPY_AXIS_STIFFNESS_LOW, COPY_HANDLE_EXCITER,
    COPY_HANDLE_PICKUP_LEFT, COPY_HANDLE_PICKUP_RIGHT, COPY_PANEL_GEOMETRY_TITLE,
    COPY_PANEL_MORPH_TITLE, COPY_PANEL_SPECTRUM_TITLE, COPY_SPECTRUM_AXIS_RATIO,
    COPY_SPECTRUM_DISPERSION_LEGEND, COPY_SPECTRUM_PEAK_LEGEND, COPY_THEME_DARK, COPY_THEME_HC,
    COPY_THEME_LIGHT, COPY_THEME_WARM, COPY_VIEW_SUBTITLE, COPY_VIEW_TITLE,
    format_damping_badge_zh, format_dispersion_summary_zh, format_handles_summary_zh,
    format_morph_coord_zh, format_ratio_tick_zh, format_scale_percent_zh,
    format_stiffness_badge_zh,
};
use crate::views::physical_resonator_ui::state::{
    MAX_PHYSICAL_RESONATOR_PRIMITIVES, MODAL_PARTIAL_COUNT, MaterialAnchorKind,
    PhysicalResonatorLayout, PhysicalResonatorRenderStats, PhysicalResonatorUiAction,
    PhysicalResonatorUiState, PointerPhase, ResonatorDragTarget, ResonatorGeometryKind,
};
use crate::views::physical_resonator_ui::theme::PhysicalResonatorColors;
use crate::views::studio_theme::ssot::DawThemeId;

const fn canvas_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const KEY_PHYSICAL_RESONATOR_ROOT: u64 = canvas_key("daw_physical_resonator_root");
pub const KEY_PHYSICAL_RESONATOR_CANVAS: u64 = canvas_key("daw_physical_resonator_canvas");

const EXCITER_ROW_RATIO: f32 = 0.30;
const PICKUP_LEFT_ROW_RATIO: f32 = 0.72;
const PICKUP_RIGHT_ROW_RATIO: f32 = 0.72;
const HANDLE_HIT_RADIUS: f32 = 20.0;
const ANCHOR_HIT_RADIUS: f32 = 16.0;

pub struct PhysicalResonatorHarnessApp {
    pub state: PhysicalResonatorUiState,
    pub width: f32,
    pub height: f32,
}

impl PhysicalResonatorHarnessApp {
    #[must_use]
    pub fn new(state: PhysicalResonatorUiState, width: f32, height: f32) -> Self {
        Self {
            state,
            width,
            height,
        }
    }
}

impl Application for PhysicalResonatorHarnessApp {
    type State = PhysicalResonatorUiState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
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
        let _ = build_physical_resonator_view(state, Vec2::new(self.width, self.height), builder);
    }
}

#[must_use]
pub fn build_physical_resonator_canvas_commands_with_stats(
    state: &PhysicalResonatorUiState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> (Vec<Draw2dCommand>, PhysicalResonatorRenderStats) {
    let layout = PhysicalResonatorLayout::compute(viewport_size);
    let colors = PhysicalResonatorColors::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(640);

    let chrome_start = cmds.len();
    push_header_and_footer(&mut cmds, state, &layout, &colors);
    let chrome_primitives = cmds.len().saturating_sub(chrome_start);

    let morph_start = cmds.len();
    push_material_morph_pad(&mut cmds, state, &layout, &colors);
    let morph_pad_primitives = cmds.len().saturating_sub(morph_start);

    let geom_start = cmds.len();
    push_geometry_canvas(&mut cmds, state, &layout, &colors);
    let geometry_primitives = cmds.len().saturating_sub(geom_start);

    let spec_start = cmds.len();
    push_modal_spectrum_canvas(&mut cmds, state, &layout, &colors);
    let spectrum_primitives = cmds.len().saturating_sub(spec_start);

    cmds.truncate(MAX_PHYSICAL_RESONATOR_PRIMITIVES);
    let total_primitives = cmds.len();

    (
        cmds,
        PhysicalResonatorRenderStats {
            chrome_primitives,
            morph_pad_primitives,
            geometry_primitives,
            spectrum_primitives,
            total_primitives,
        },
    )
}

#[must_use]
pub fn build_physical_resonator_canvas_commands(
    state: &PhysicalResonatorUiState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    build_physical_resonator_canvas_commands_with_stats(state, viewport_size, theme_id).0
}

pub fn build_physical_resonator_view(
    state: &PhysicalResonatorUiState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let layout = PhysicalResonatorLayout::compute(viewport_size);
    let colors = PhysicalResonatorColors::for_theme(state.theme_id);
    let (cmds, stats) =
        build_physical_resonator_canvas_commands_with_stats(state, viewport_size, state.theme_id);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_rect.size.x))
        .height(Dim::px(layout.root_rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_PHYSICAL_RESONATOR_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_PHYSICAL_RESONATOR_CANVAS,
            Some(Vec2::new(layout.root_rect.size.x, layout.root_rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_PHYSICAL_RESONATOR_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_PHYSICAL_RESONATOR_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}

#[must_use]
pub fn handle_resonator_pointer(
    state: &PhysicalResonatorUiState,
    viewport_size: Vec2,
    pointer_pos: Vec2,
    phase: PointerPhase,
) -> Vec<PhysicalResonatorUiAction> {
    let layout = PhysicalResonatorLayout::compute(viewport_size);
    let mut actions = Vec::new();

    match phase {
        PointerPhase::Up => {
            if state.active_drag != ResonatorDragTarget::None {
                actions.push(PhysicalResonatorUiAction::EndDrag);
            }
        }
        PointerPhase::Move => match state.active_drag {
            ResonatorDragTarget::MaterialMorphPad => {
                let (stiffness, damping) = layout.normalize_morph_pointer(pointer_pos);
                actions.push(PhysicalResonatorUiAction::UpdateMaterialMorph { stiffness, damping });
            }
            ResonatorDragTarget::ExciterPosition => {
                let pos = layout.normalize_handle_pointer(pointer_pos);
                actions.push(PhysicalResonatorUiAction::SetExciterPosition(pos));
            }
            ResonatorDragTarget::PickupLeft => {
                let pos = layout.normalize_handle_pointer(pointer_pos);
                actions.push(PhysicalResonatorUiAction::SetPickupLeft(pos));
            }
            ResonatorDragTarget::PickupRight => {
                let pos = layout.normalize_handle_pointer(pointer_pos);
                actions.push(PhysicalResonatorUiAction::SetPickupRight(pos));
            }
            ResonatorDragTarget::None => {}
        },
        PointerPhase::Down => {
            for (idx, tab_rect) in layout.geometry_tab_rects.iter().enumerate() {
                if rect_contains(*tab_rect, pointer_pos)
                    && let Some(&kind) = ResonatorGeometryKind::ALL.get(idx)
                {
                    actions.push(PhysicalResonatorUiAction::SelectGeometry(kind));
                    return actions;
                }
            }

            if rect_contains(layout.morph_plot_rect, pointer_pos) {
                for anchor in MaterialAnchorKind::ALL {
                    let (ax, ay) = anchor.coordinates();
                    let center = layout.morph_point(ax, ay);
                    if distance_sq(pointer_pos, center) <= ANCHOR_HIT_RADIUS * ANCHOR_HIT_RADIUS {
                        actions.push(PhysicalResonatorUiAction::BeginDrag(
                            ResonatorDragTarget::MaterialMorphPad,
                        ));
                        actions.push(PhysicalResonatorUiAction::SelectMaterialAnchor(anchor));
                        return actions;
                    }
                }
                let (stiffness, damping) = layout.normalize_morph_pointer(pointer_pos);
                actions.push(PhysicalResonatorUiAction::BeginDrag(
                    ResonatorDragTarget::MaterialMorphPad,
                ));
                actions.push(PhysicalResonatorUiAction::UpdateMaterialMorph { stiffness, damping });
                return actions;
            }

            let exciter_center = layout.handle_center(state.exciter_position, EXCITER_ROW_RATIO);
            let pickup_l_center = layout.handle_center(state.pickup_left, PICKUP_LEFT_ROW_RATIO);
            let pickup_r_center = layout.handle_center(state.pickup_right, PICKUP_RIGHT_ROW_RATIO);

            let candidates = [
                (
                    ResonatorDragTarget::ExciterPosition,
                    distance_sq(pointer_pos, exciter_center),
                ),
                (
                    ResonatorDragTarget::PickupLeft,
                    distance_sq(pointer_pos, pickup_l_center),
                ),
                (
                    ResonatorDragTarget::PickupRight,
                    distance_sq(pointer_pos, pickup_r_center),
                ),
            ];
            let mut best_target = ResonatorDragTarget::None;
            let mut best_dist = HANDLE_HIT_RADIUS * HANDLE_HIT_RADIUS;
            for (target, dist) in candidates {
                if dist <= best_dist {
                    best_dist = dist;
                    best_target = target;
                }
            }
            if best_target != ResonatorDragTarget::None {
                let pos = layout.normalize_handle_pointer(pointer_pos);
                actions.push(PhysicalResonatorUiAction::BeginDrag(best_target));
                match best_target {
                    ResonatorDragTarget::ExciterPosition => {
                        actions.push(PhysicalResonatorUiAction::SetExciterPosition(pos));
                    }
                    ResonatorDragTarget::PickupLeft => {
                        actions.push(PhysicalResonatorUiAction::SetPickupLeft(pos));
                    }
                    ResonatorDragTarget::PickupRight => {
                        actions.push(PhysicalResonatorUiAction::SetPickupRight(pos));
                    }
                    ResonatorDragTarget::None | ResonatorDragTarget::MaterialMorphPad => {}
                }
                return actions;
            }

            if rect_contains(layout.geometry_stage_rect, pointer_pos) {
                actions.push(PhysicalResonatorUiAction::TriggerExcitation { velocity: 0.94 });
            }
        }
    }

    actions
}

#[must_use]
const fn theme_label_zh(theme_id: DawThemeId) -> &'static str {
    match theme_id {
        DawThemeId::Dark => COPY_THEME_DARK,
        DawThemeId::Light => COPY_THEME_LIGHT,
        DawThemeId::WarmAnalog => COPY_THEME_WARM,
        DawThemeId::HighContrast => COPY_THEME_HC,
    }
}

fn push_header_and_footer(
    cmds: &mut Vec<Draw2dCommand>,
    state: &PhysicalResonatorUiState,
    layout: &PhysicalResonatorLayout,
    colors: &PhysicalResonatorColors,
) {
    cmds.push(Draw2dCommand::Rect {
        rect: layout.root_rect,
        fill: PhysicalResonatorColors::draw2d(colors.canvas_bg),
        stroke: PhysicalResonatorColors::draw2d(colors.canvas_bg),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.header_rect,
        radii: [8.0; 4],
        fill: PhysicalResonatorColors::draw2d(colors.panel_bg),
        stroke: PhysicalResonatorColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let title_max_w =
        (layout.geometry_tab_rects[0].origin.x - layout.header_rect.origin.x - 24.0).max(180.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.header_rect.origin.x + 14.0,
            layout.header_rect.origin.y + 8.0,
            title_max_w,
            18.0,
        ),
        COPY_VIEW_TITLE,
        14.0,
        PhysicalResonatorColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.header_rect.origin.x + 14.0,
            layout.header_rect.origin.y + 29.0,
            title_max_w,
            14.0,
        ),
        COPY_VIEW_SUBTITLE,
        10.0,
        PhysicalResonatorColors::draw2d(colors.text_secondary),
    ));

    for (idx, &kind) in ResonatorGeometryKind::ALL.iter().enumerate() {
        let tab_rect = layout.geometry_tab_rects[idx];
        let active = state.geometry == kind;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: tab_rect,
            radii: [6.0; 4],
            fill: PhysicalResonatorColors::draw2d(if active {
                colors.accent_primary
            } else {
                colors.card_bg
            }),
            stroke: PhysicalResonatorColors::draw2d(if active {
                colors.focus_ring
            } else {
                colors.control_border
            }),
            stroke_width: if active { 1.5 } else { 1.0 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                tab_rect.origin.x + 10.0,
                tab_rect.origin.y + 7.0,
                tab_rect.size.x - 20.0,
                14.0,
            ),
            kind.label_zh(),
            10.5,
            PhysicalResonatorColors::draw2d(if active {
                colors.text_on_accent
            } else {
                colors.text_primary
            }),
        ));
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.theme_badge_rect,
        radii: [6.0; 4],
        fill: PhysicalResonatorColors::draw2d(colors.card_bg),
        stroke: PhysicalResonatorColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.theme_badge_rect.origin.x + 12.0,
            layout.theme_badge_rect.origin.y + 7.0,
            layout.theme_badge_rect.size.x - 24.0,
            14.0,
        ),
        theme_label_zh(colors.theme_id),
        10.0,
        PhysicalResonatorColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.footer_rect,
        radii: [6.0; 4],
        fill: PhysicalResonatorColors::draw2d(colors.panel_bg),
        stroke: PhysicalResonatorColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.footer_rect.origin.x + 14.0,
            layout.footer_rect.origin.y + 8.0,
            layout.footer_rect.size.x - 28.0,
            14.0,
        ),
        state.status_notice.message_zh(),
        10.0,
        PhysicalResonatorColors::draw2d(colors.text_secondary),
    ));
}

fn push_material_morph_pad(
    cmds: &mut Vec<Draw2dCommand>,
    state: &PhysicalResonatorUiState,
    layout: &PhysicalResonatorLayout,
    colors: &PhysicalResonatorColors,
) {
    let card = layout.morph_card_rect;
    let plot = layout.morph_plot_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [8.0; 4],
        fill: PhysicalResonatorColors::draw2d(colors.panel_bg),
        stroke: PhysicalResonatorColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(card.origin.x + 14.0, card.origin.y + 12.0, 150.0, 16.0),
        COPY_PANEL_MORPH_TITLE,
        12.0,
        PhysicalResonatorColors::draw2d(colors.text_primary),
    ));

    let badge_w = 82.0;
    let damp_badge = Rect::new(
        card.origin.x + card.size.x - 14.0 - badge_w,
        card.origin.y + 9.0,
        badge_w,
        22.0,
    );
    let stiff_badge = Rect::new(
        damp_badge.origin.x - 6.0 - badge_w,
        card.origin.y + 9.0,
        badge_w,
        22.0,
    );

    for (rect, label) in [
        (stiff_badge, format_stiffness_badge_zh(state.stiffness)),
        (damp_badge, format_damping_badge_zh(state.damping)),
    ] {
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [5.0; 4],
            fill: PhysicalResonatorColors::draw2d(colors.card_bg),
            stroke: PhysicalResonatorColors::draw2d(colors.control_border),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 8.0,
                rect.origin.y + 5.0,
                rect.size.x - 16.0,
                12.0,
            ),
            label,
            9.5,
            PhysicalResonatorColors::draw2d(colors.text_primary),
        ));
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [6.0; 4],
        fill: PhysicalResonatorColors::draw2d(colors.plot_bg),
        stroke: PhysicalResonatorColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let grid_steps = 5;
    for step in 1..grid_steps {
        let t = step as f32 / grid_steps as f32;
        let gx = plot.origin.x + plot.size.x * t;
        let gy = plot.origin.y + plot.size.y * t;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(gx, plot.origin.y + 2.0),
            end: Vec2::new(gx, plot.origin.y + plot.size.y - 2.0),
            color: PhysicalResonatorColors::draw2d(colors.border_subtle),
            width: 1.0,
            opacity: 0.65,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot.origin.x + 2.0, gy),
            end: Vec2::new(plot.origin.x + plot.size.x - 2.0, gy),
            color: PhysicalResonatorColors::draw2d(colors.border_subtle),
            width: 1.0,
            opacity: 0.65,
        });
    }

    let plot_center = Vec2::new(
        plot.origin.x + plot.size.x * 0.5,
        plot.origin.y + plot.size.y * 0.5,
    );
    let max_ring_r = plot.size.x.min(plot.size.y) * 0.42;
    for ring_idx in 1..=3 {
        let radius = max_ring_r * (ring_idx as f32 / 3.0);
        cmds.push(Draw2dCommand::Circle {
            center: plot_center,
            radius,
            fill: PhysicalResonatorColors::draw2d(colors.plot_bg),
            stroke: PhysicalResonatorColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 0.45,
        });
    }

    for anchor in MaterialAnchorKind::ALL {
        let (ax, ay) = anchor.coordinates();
        let center = layout.morph_point(ax, ay);
        let selected = state.selected_anchor == Some(anchor);
        let anchor_color = colors.anchor_colors[anchor.index()];

        cmds.push(Draw2dCommand::Circle {
            center,
            radius: if selected { 11.0 } else { 8.0 },
            fill: PhysicalResonatorColors::draw2d(colors.card_bg),
            stroke: PhysicalResonatorColors::draw2d(anchor_color),
            stroke_width: if selected { 2.2 } else { 1.4 },
            opacity: 0.95,
        });
        cmds.push(Draw2dCommand::Circle {
            center,
            radius: 3.5,
            fill: PhysicalResonatorColors::draw2d(anchor_color),
            stroke: PhysicalResonatorColors::draw2d(anchor_color),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let label_x =
            (center.x - 16.0).clamp(plot.origin.x + 6.0, plot.origin.x + plot.size.x - 42.0);
        let label_y = if center.y + 24.0 <= plot.origin.y + plot.size.y - 6.0 {
            center.y + 11.0
        } else {
            center.y - 23.0
        };
        cmds.push(Draw2dCommand::text(
            Rect::new(label_x, label_y, 38.0, 13.0),
            anchor.label_zh(),
            9.5,
            PhysicalResonatorColors::draw2d(colors.text_primary),
        ));
    }

    let cursor = layout.morph_point(state.stiffness, state.damping);
    let dragging_morph = state.active_drag == ResonatorDragTarget::MaterialMorphPad;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(cursor.x, plot.origin.y + 2.0),
        end: Vec2::new(cursor.x, plot.origin.y + plot.size.y - 2.0),
        color: PhysicalResonatorColors::draw2d(colors.accent_primary),
        width: 1.2,
        opacity: 0.78,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(plot.origin.x + 2.0, cursor.y),
        end: Vec2::new(plot.origin.x + plot.size.x - 2.0, cursor.y),
        color: PhysicalResonatorColors::draw2d(colors.accent_primary),
        width: 1.2,
        opacity: 0.78,
    });
    cmds.push(Draw2dCommand::Circle {
        center: cursor,
        radius: if dragging_morph { 13.0 } else { 10.0 },
        fill: PhysicalResonatorColors::draw2d(colors.selection_fill),
        stroke: PhysicalResonatorColors::draw2d(colors.accent_primary),
        stroke_width: 2.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: cursor,
        radius: 4.0,
        fill: PhysicalResonatorColors::draw2d(colors.text_on_accent),
        stroke: PhysicalResonatorColors::draw2d(colors.accent_primary),
        stroke_width: 1.2,
        opacity: 1.0,
    });

    let pill_w = 122.0;
    let pill_h = 20.0;
    let pill_x = if cursor.x + 16.0 + pill_w <= plot.origin.x + plot.size.x - 6.0 {
        cursor.x + 14.0
    } else {
        (cursor.x - 14.0 - pill_w).max(plot.origin.x + 6.0)
    };
    let pill_y = (cursor.y - 26.0).clamp(
        plot.origin.y + 6.0,
        plot.origin.y + plot.size.y - pill_h - 6.0,
    );
    let pill_rect = Rect::new(pill_x, pill_y, pill_w, pill_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: pill_rect,
        radii: [4.0; 4],
        fill: PhysicalResonatorColors::draw2d(colors.card_bg),
        stroke: PhysicalResonatorColors::draw2d(colors.accent_primary),
        stroke_width: 1.0,
        opacity: 0.96,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            pill_rect.origin.x + 7.0,
            pill_rect.origin.y + 4.0,
            pill_rect.size.x - 14.0,
            12.0,
        ),
        format_morph_coord_zh(state.stiffness, state.damping),
        9.0,
        PhysicalResonatorColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(card.origin.x + 10.0, plot.origin.y + 4.0, 28.0, 14.0),
        COPY_AXIS_DAMPING_HIGH,
        9.5,
        PhysicalResonatorColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            card.origin.x + 10.0,
            plot.origin.y + plot.size.y - 16.0,
            28.0,
            14.0,
        ),
        COPY_AXIS_DAMPING_LOW,
        9.5,
        PhysicalResonatorColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(plot.origin.x, plot.origin.y + plot.size.y + 8.0, 40.0, 14.0),
        COPY_AXIS_STIFFNESS_LOW,
        9.5,
        PhysicalResonatorColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            plot.origin.x + plot.size.x - 30.0,
            plot.origin.y + plot.size.y + 8.0,
            34.0,
            14.0,
        ),
        COPY_AXIS_STIFFNESS_HIGH,
        9.5,
        PhysicalResonatorColors::draw2d(colors.text_secondary),
    ));
}

fn push_geometry_canvas(
    cmds: &mut Vec<Draw2dCommand>,
    state: &PhysicalResonatorUiState,
    layout: &PhysicalResonatorLayout,
    colors: &PhysicalResonatorColors,
) {
    let card = layout.geometry_card_rect;
    let stage = layout.geometry_stage_rect;
    let rail = layout.handle_rail_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [8.0; 4],
        fill: PhysicalResonatorColors::draw2d(colors.panel_bg),
        stroke: PhysicalResonatorColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(card.origin.x + 14.0, card.origin.y + 12.0, 210.0, 16.0),
        COPY_PANEL_GEOMETRY_TITLE,
        12.0,
        PhysicalResonatorColors::draw2d(colors.text_primary),
    ));

    let summary_w = 248.0;
    let summary_rect = Rect::new(
        card.origin.x + card.size.x - 14.0 - summary_w,
        card.origin.y + 9.0,
        summary_w,
        22.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: summary_rect,
        radii: [5.0; 4],
        fill: PhysicalResonatorColors::draw2d(colors.card_bg),
        stroke: PhysicalResonatorColors::draw2d(colors.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            summary_rect.origin.x + 10.0,
            summary_rect.origin.y + 5.0,
            summary_rect.size.x - 20.0,
            12.0,
        ),
        format_handles_summary_zh(
            state.exciter_position,
            state.pickup_left,
            state.pickup_right,
        ),
        9.5,
        PhysicalResonatorColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: stage,
        radii: [6.0; 4],
        fill: PhysicalResonatorColors::draw2d(colors.plot_bg),
        stroke: PhysicalResonatorColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let mid_y = stage.origin.y + stage.size.y * 0.5;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(stage.origin.x + 14.0, mid_y),
        end: Vec2::new(stage.origin.x + stage.size.x - 14.0, mid_y),
        color: PhysicalResonatorColors::draw2d(colors.border_subtle),
        width: 1.0,
        opacity: 0.6,
    });

    match state.geometry {
        ResonatorGeometryKind::WaveguideString => {
            push_waveguide_string_body(cmds, state, stage, colors);
        }
        ResonatorGeometryKind::ModalBar => {
            push_modal_bar_body(cmds, state, stage, colors);
        }
        ResonatorGeometryKind::CircularMembrane => {
            push_circular_membrane_body(cmds, state, stage, colors);
        }
        ResonatorGeometryKind::CylindricalTube => {
            push_cylindrical_tube_body(cmds, state, stage, colors);
        }
    }

    push_physical_handles(cmds, state, layout, colors);

    let rail_y = rail.origin.y + 10.0;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(rail.origin.x, rail_y),
        end: Vec2::new(rail.origin.x + rail.size.x, rail_y),
        color: PhysicalResonatorColors::draw2d(colors.border_strong),
        width: 1.5,
        opacity: 0.9,
    });

    for idx in 0..=10 {
        let t = idx as f32 / 10.0;
        let x = rail.origin.x + rail.size.x * t;
        let major = idx % 2 == 0;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, rail_y - if major { 5.0 } else { 3.0 }),
            end: Vec2::new(x, rail_y + if major { 5.0 } else { 3.0 }),
            color: PhysicalResonatorColors::draw2d(if major {
                colors.border_strong
            } else {
                colors.border_subtle
            }),
            width: 1.0,
            opacity: 0.9,
        });
        if major {
            let pct = (idx * 10) as u32;
            let lx = (x - 14.0).clamp(rail.origin.x - 4.0, rail.origin.x + rail.size.x - 28.0);
            cmds.push(Draw2dCommand::text(
                Rect::new(lx, rail_y + 8.0, 34.0, 12.0),
                format_scale_percent_zh(pct),
                9.0,
                PhysicalResonatorColors::draw2d(colors.text_secondary),
            ));
        }
    }
}

fn push_waveguide_string_body(
    cmds: &mut Vec<Draw2dCommand>,
    state: &PhysicalResonatorUiState,
    stage: Rect,
    colors: &PhysicalResonatorColors,
) {
    let x0 = stage.origin.x + 22.0;
    let x1 = stage.origin.x + stage.size.x - 22.0;
    let span = (x1 - x0).max(40.0);
    let mid_y = stage.origin.y + stage.size.y * 0.5;
    let amp = stage.size.y * (0.24 - state.damping * 0.08);
    let phase = state.excitation_phase * TAU;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(x0 - 8.0, mid_y - 26.0, 8.0, 52.0),
        radii: [3.0; 4],
        fill: PhysicalResonatorColors::draw2d(colors.card_bg),
        stroke: PhysicalResonatorColors::draw2d(colors.border_strong),
        stroke_width: 1.4,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(x1, mid_y - 26.0, 8.0, 52.0),
        radii: [3.0; 4],
        fill: PhysicalResonatorColors::draw2d(colors.card_bg),
        stroke: PhysicalResonatorColors::draw2d(colors.border_strong),
        stroke_width: 1.4,
        opacity: 1.0,
    });

    let segments = 28;
    let mut prev_main = Vec2::new(x0, mid_y);
    let mut prev_ghost = Vec2::new(x0, mid_y);
    for step in 1..=segments {
        let u = step as f32 / segments as f32;
        let x = x0 + span * u;
        let env = (PI * u).sin();
        let disp_main = amp
            * (env * (phase).cos()
                + 0.42 * (2.0 * PI * u).sin() * (phase * 1.5).sin()
                + 0.22 * state.stiffness * (3.0 * PI * u).sin());
        let disp_ghost = -disp_main * 0.68;
        let curr_main = Vec2::new(x, mid_y + disp_main);
        let curr_ghost = Vec2::new(x, mid_y + disp_ghost);
        cmds.push(Draw2dCommand::Line {
            start: prev_ghost,
            end: curr_ghost,
            color: PhysicalResonatorColors::draw2d(colors.wave_secondary),
            width: 1.4,
            opacity: 0.52,
        });
        cmds.push(Draw2dCommand::Line {
            start: prev_main,
            end: curr_main,
            color: PhysicalResonatorColors::draw2d(colors.wave_primary),
            width: 2.6,
            opacity: 1.0,
        });
        prev_main = curr_main;
        prev_ghost = curr_ghost;
    }
}

fn push_modal_bar_body(
    cmds: &mut Vec<Draw2dCommand>,
    state: &PhysicalResonatorUiState,
    stage: Rect,
    colors: &PhysicalResonatorColors,
) {
    let x0 = stage.origin.x + 26.0;
    let x1 = stage.origin.x + stage.size.x - 26.0;
    let span = (x1 - x0).max(40.0);
    let mid_y = stage.origin.y + stage.size.y * 0.5;
    let bar_h = 34.0;
    let bar_rect = Rect::new(x0, mid_y - bar_h * 0.5, span, bar_h);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: bar_rect,
        radii: [6.0; 4],
        fill: PhysicalResonatorColors::draw2d(colors.card_bg),
        stroke: PhysicalResonatorColors::draw2d(colors.wave_primary),
        stroke_width: 2.0,
        opacity: 0.95,
    });

    for node_u in [0.224_f32, 0.776_f32] {
        let nx = x0 + span * node_u;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(nx, mid_y - bar_h * 0.5 - 12.0),
            end: Vec2::new(nx, mid_y + bar_h * 0.5 + 12.0),
            color: PhysicalResonatorColors::draw2d(colors.wave_secondary),
            width: 1.5,
            opacity: 0.85,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(nx, mid_y),
            radius: 4.5,
            fill: PhysicalResonatorColors::draw2d(colors.wave_secondary),
            stroke: PhysicalResonatorColors::draw2d(colors.border_strong),
            stroke_width: 1.0,
            opacity: 1.0,
        });
    }

    let segments = 24;
    let amp = stage.size.y * 0.22;
    let phase = (state.excitation_phase * TAU).cos();
    let mut prev = Vec2::new(x0, mid_y + amp * 0.7 * phase);
    for step in 1..=segments {
        let u = step as f32 / segments as f32;
        let x = x0 + span * u;
        let bend = ((u - 0.5) * PI * 1.45).cos() - 0.36;
        let curr = Vec2::new(x, mid_y - bend * amp * phase);
        cmds.push(Draw2dCommand::Line {
            start: prev,
            end: curr,
            color: PhysicalResonatorColors::draw2d(colors.wave_primary),
            width: 2.2,
            opacity: 0.95,
        });
        prev = curr;
    }
}

fn push_circular_membrane_body(
    cmds: &mut Vec<Draw2dCommand>,
    state: &PhysicalResonatorUiState,
    stage: Rect,
    colors: &PhysicalResonatorColors,
) {
    let center = Vec2::new(
        stage.origin.x + stage.size.x * 0.5,
        stage.origin.y + stage.size.y * 0.5,
    );
    let radius = (stage.size.y * 0.42).min(stage.size.x * 0.24).max(36.0);

    cmds.push(Draw2dCommand::Circle {
        center,
        radius: radius + 7.0,
        fill: PhysicalResonatorColors::draw2d(colors.card_bg),
        stroke: PhysicalResonatorColors::draw2d(colors.border_strong),
        stroke_width: 2.2,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center,
        radius,
        fill: PhysicalResonatorColors::draw2d(colors.plot_bg),
        stroke: PhysicalResonatorColors::draw2d(colors.wave_primary),
        stroke_width: 2.0,
        opacity: 1.0,
    });

    for ring in 1..=4 {
        let r = radius * (ring as f32 / 5.0);
        cmds.push(Draw2dCommand::Circle {
            center,
            radius: r,
            fill: PhysicalResonatorColors::draw2d(colors.plot_bg),
            stroke: PhysicalResonatorColors::draw2d(if ring % 2 == 0 {
                colors.wave_secondary
            } else {
                colors.border_subtle
            }),
            stroke_width: 1.2,
            opacity: 0.72,
        });
    }

    let radial_count = 6;
    for idx in 0..radial_count {
        let angle = (idx as f32 / radial_count as f32) * PI + state.stiffness * 0.4;
        let dx = angle.cos() * radius;
        let dy = angle.sin() * radius;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(center.x - dx, center.y - dy),
            end: Vec2::new(center.x + dx, center.y + dy),
            color: PhysicalResonatorColors::draw2d(colors.wave_primary),
            width: 1.1,
            opacity: 0.55,
        });
    }

    let lug_count = 8;
    for idx in 0..lug_count {
        let angle = (idx as f32 / lug_count as f32) * TAU;
        let lx = center.x + angle.cos() * (radius + 7.0);
        let ly = center.y + angle.sin() * (radius + 7.0);
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(lx, ly),
            radius: 3.0,
            fill: PhysicalResonatorColors::draw2d(colors.accent_primary),
            stroke: PhysicalResonatorColors::draw2d(colors.border_strong),
            stroke_width: 1.0,
            opacity: 0.95,
        });
    }
}

fn push_cylindrical_tube_body(
    cmds: &mut Vec<Draw2dCommand>,
    state: &PhysicalResonatorUiState,
    stage: Rect,
    colors: &PhysicalResonatorColors,
) {
    let x0 = stage.origin.x + 26.0;
    let x1 = stage.origin.x + stage.size.x - 26.0;
    let span = (x1 - x0).max(40.0);
    let mid_y = stage.origin.y + stage.size.y * 0.5;
    let bore_h = 56.0;
    let bore_rect = Rect::new(x0, mid_y - bore_h * 0.5, span, bore_h);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: bore_rect,
        radii: [10.0; 4],
        fill: PhysicalResonatorColors::draw2d(colors.card_bg),
        stroke: PhysicalResonatorColors::draw2d(colors.border_strong),
        stroke_width: 2.0,
        opacity: 0.92,
    });

    let segments = 28;
    let amp = bore_h * 0.34;
    let phase = state.excitation_phase * TAU;
    let mut prev_top = Vec2::new(x0 + 8.0, mid_y);
    let mut prev_bot = Vec2::new(x0 + 8.0, mid_y);
    for step in 1..=segments {
        let u = step as f32 / segments as f32;
        let x = x0 + 8.0 + (span - 16.0) * u;
        let wave = amp * (3.0 * PI * u).sin() * (phase).cos();
        let curr_top = Vec2::new(x, mid_y - wave.abs());
        let curr_bot = Vec2::new(x, mid_y + wave.abs());
        cmds.push(Draw2dCommand::Line {
            start: prev_top,
            end: curr_top,
            color: PhysicalResonatorColors::draw2d(colors.wave_primary),
            width: 2.0,
            opacity: 0.95,
        });
        cmds.push(Draw2dCommand::Line {
            start: prev_bot,
            end: curr_bot,
            color: PhysicalResonatorColors::draw2d(colors.wave_secondary),
            width: 1.8,
            opacity: 0.8,
        });
        prev_top = curr_top;
        prev_bot = curr_bot;
    }
}

fn push_physical_handles(
    cmds: &mut Vec<Draw2dCommand>,
    state: &PhysicalResonatorUiState,
    layout: &PhysicalResonatorLayout,
    colors: &PhysicalResonatorColors,
) {
    let stage = layout.geometry_stage_rect;
    let handles = [
        (
            ResonatorDragTarget::ExciterPosition,
            state.exciter_position,
            EXCITER_ROW_RATIO,
            COPY_HANDLE_EXCITER,
            colors.exciter_handle,
            true,
        ),
        (
            ResonatorDragTarget::PickupLeft,
            state.pickup_left,
            PICKUP_LEFT_ROW_RATIO,
            COPY_HANDLE_PICKUP_LEFT,
            colors.pickup_left_handle,
            false,
        ),
        (
            ResonatorDragTarget::PickupRight,
            state.pickup_right,
            PICKUP_RIGHT_ROW_RATIO,
            COPY_HANDLE_PICKUP_RIGHT,
            colors.pickup_right_handle,
            false,
        ),
    ];

    for (target, norm_pos, row_ratio, label, color, label_above) in handles {
        let center = layout.handle_center(norm_pos, row_ratio);
        let active = state.active_drag == target;

        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(center.x, stage.origin.y + 6.0),
            end: Vec2::new(center.x, stage.origin.y + stage.size.y - 6.0),
            color: PhysicalResonatorColors::draw2d(color),
            width: if active { 2.0 } else { 1.2 },
            opacity: if active { 0.92 } else { 0.52 },
        });

        if active {
            cmds.push(Draw2dCommand::Circle {
                center,
                radius: 14.0,
                fill: PhysicalResonatorColors::draw2d(colors.selection_fill),
                stroke: PhysicalResonatorColors::draw2d(colors.focus_ring),
                stroke_width: 2.0,
                opacity: 1.0,
            });
        }

        cmds.push(Draw2dCommand::Circle {
            center,
            radius: 9.0,
            fill: PhysicalResonatorColors::draw2d(colors.card_bg),
            stroke: PhysicalResonatorColors::draw2d(color),
            stroke_width: 2.2,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Circle {
            center,
            radius: 3.5,
            fill: PhysicalResonatorColors::draw2d(color),
            stroke: PhysicalResonatorColors::draw2d(color),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let pill_w = 50.0;
        let pill_h = 18.0;
        let pill_x = (center.x - pill_w * 0.5).clamp(
            stage.origin.x + 6.0,
            stage.origin.x + stage.size.x - pill_w - 6.0,
        );
        let pill_y = if label_above {
            (center.y - 31.0).max(stage.origin.y + 6.0)
        } else {
            (center.y + 13.0).min(stage.origin.y + stage.size.y - pill_h - 6.0)
        };
        let pill_rect = Rect::new(pill_x, pill_y, pill_w, pill_h);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: pill_rect,
            radii: [4.0; 4],
            fill: PhysicalResonatorColors::draw2d(colors.card_bg),
            stroke: PhysicalResonatorColors::draw2d(color),
            stroke_width: 1.1,
            opacity: 0.96,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                pill_rect.origin.x + 7.0,
                pill_rect.origin.y + 3.0,
                pill_rect.size.x - 14.0,
                12.0,
            ),
            label,
            9.0,
            PhysicalResonatorColors::draw2d(colors.text_primary),
        ));
    }
}

fn push_modal_spectrum_canvas(
    cmds: &mut Vec<Draw2dCommand>,
    state: &PhysicalResonatorUiState,
    layout: &PhysicalResonatorLayout,
    colors: &PhysicalResonatorColors,
) {
    let card = layout.spectrum_card_rect;
    let plot = layout.spectrum_plot_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [8.0; 4],
        fill: PhysicalResonatorColors::draw2d(colors.panel_bg),
        stroke: PhysicalResonatorColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(card.origin.x + 14.0, card.origin.y + 11.0, 200.0, 16.0),
        COPY_PANEL_SPECTRUM_TITLE,
        12.0,
        PhysicalResonatorColors::draw2d(colors.text_primary),
    ));

    let disp_w = 210.0;
    let disp_rect = Rect::new(
        card.origin.x + card.size.x - 14.0 - disp_w,
        card.origin.y + 8.0,
        disp_w,
        22.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: disp_rect,
        radii: [5.0; 4],
        fill: PhysicalResonatorColors::draw2d(colors.card_bg),
        stroke: PhysicalResonatorColors::draw2d(colors.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            disp_rect.origin.x + 10.0,
            disp_rect.origin.y + 5.0,
            disp_rect.size.x - 20.0,
            12.0,
        ),
        format_dispersion_summary_zh(state.inharmonicity, state.active_mode_count()),
        9.5,
        PhysicalResonatorColors::draw2d(colors.text_primary),
    ));

    let legend_x = disp_rect.origin.x - 210.0;
    if legend_x > card.origin.x + 220.0 {
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(legend_x, card.origin.y + 19.0),
            end: Vec2::new(legend_x + 14.0, card.origin.y + 19.0),
            color: PhysicalResonatorColors::draw2d(colors.peak_hold_line),
            width: 2.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(legend_x + 18.0, card.origin.y + 12.0, 82.0, 14.0),
            COPY_SPECTRUM_PEAK_LEGEND,
            9.5,
            PhysicalResonatorColors::draw2d(colors.text_secondary),
        ));
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(legend_x + 106.0, card.origin.y + 19.0),
            end: Vec2::new(legend_x + 120.0, card.origin.y + 19.0),
            color: PhysicalResonatorColors::draw2d(colors.dispersion_tick),
            width: 1.6,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(legend_x + 124.0, card.origin.y + 12.0, 82.0, 14.0),
            COPY_SPECTRUM_DISPERSION_LEGEND,
            9.5,
            PhysicalResonatorColors::draw2d(colors.text_secondary),
        ));
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [6.0; 4],
        fill: PhysicalResonatorColors::draw2d(colors.plot_bg),
        stroke: PhysicalResonatorColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for (idx, pct) in [100_u32, 75, 50, 25].iter().enumerate() {
        let t = idx as f32 / 4.0;
        let gy = plot.origin.y + 10.0 + (plot.size.y - 20.0) * t;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot.origin.x + 2.0, gy),
            end: Vec2::new(plot.origin.x + plot.size.x - 2.0, gy),
            color: PhysicalResonatorColors::draw2d(colors.border_subtle),
            width: 1.0,
            opacity: 0.55,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(card.origin.x + 8.0, gy - 6.0, 32.0, 12.0),
            format_scale_percent_zh(*pct),
            8.5,
            PhysicalResonatorColors::draw2d(colors.text_secondary),
        ));
    }

    let max_ratio = state
        .modal_ratios
        .iter()
        .copied()
        .fold(32.0_f32, f32::max)
        .max(32.0);
    let inner_left = plot.origin.x + 14.0;
    let inner_w = (plot.size.x - 28.0).max(120.0);
    let base_y = plot.origin.y + plot.size.y - 8.0;
    let usable_h = (plot.size.y - 20.0).max(40.0);

    for harmonic in [1_u32, 2, 4, 8, 16, 32] {
        let norm_x = ((harmonic as f32).ln() / max_ratio.ln().max(0.01)).clamp(0.0, 1.0);
        let hx = inner_left + inner_w * norm_x;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(hx, plot.origin.y + 4.0),
            end: Vec2::new(hx, base_y),
            color: PhysicalResonatorColors::draw2d(colors.dispersion_tick),
            width: 1.0,
            opacity: 0.48,
        });
        let lx = (hx - 16.0).clamp(plot.origin.x, plot.origin.x + plot.size.x - 42.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(lx, plot.origin.y + plot.size.y + 6.0, 44.0, 12.0),
            format_ratio_tick_zh(harmonic),
            9.0,
            PhysicalResonatorColors::draw2d(colors.text_secondary),
        ));
    }

    let slot_w = inner_w / MODAL_PARTIAL_COUNT as f32;
    let bar_w = (slot_w * 0.56).clamp(6.0, 18.0);
    let mut prev_peak_pt: Option<Vec2> = None;

    for idx in 0..MODAL_PARTIAL_COUNT {
        let ratio = state.modal_ratios[idx];
        let harmonic_n = (idx + 1) as f32;
        let energy = state.modal_energies[idx].clamp(0.0, 1.0);
        let peak = state.modal_peaks[idx].clamp(energy, 1.0);

        let even_t = (idx as f32 + 0.5) / MODAL_PARTIAL_COUNT as f32;
        let log_t = (ratio.ln() / max_ratio.ln().max(0.01)).clamp(0.0, 1.0);
        let blended_t = (even_t * 0.72 + log_t * 0.28).clamp(0.01, 0.99);
        let cx = inner_left + inner_w * blended_t;

        let bar_h = (energy * usable_h).max(3.0);
        let bar_y = base_y - bar_h;
        let bar_color = if energy >= 0.72 {
            colors.spectrum_high
        } else if energy >= 0.42 {
            colors.spectrum_mid
        } else {
            colors.spectrum_low
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(cx - bar_w * 0.5, bar_y, bar_w, bar_h),
            radii: [3.0, 3.0, 1.0, 1.0],
            fill: PhysicalResonatorColors::draw2d(bar_color),
            stroke: PhysicalResonatorColors::draw2d(colors.border_subtle),
            stroke_width: 0.8,
            opacity: 0.94,
        });

        let peak_y = (base_y - peak * usable_h).clamp(plot.origin.y + 6.0, base_y - 2.0);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(cx - bar_w * 0.55, peak_y),
            end: Vec2::new(cx + bar_w * 0.55, peak_y),
            color: PhysicalResonatorColors::draw2d(colors.peak_hold_line),
            width: 2.0,
            opacity: 1.0,
        });

        let peak_pt = Vec2::new(cx, peak_y);
        if let Some(prev) = prev_peak_pt {
            cmds.push(Draw2dCommand::Line {
                start: prev,
                end: peak_pt,
                color: PhysicalResonatorColors::draw2d(colors.peak_hold_line),
                width: 1.2,
                opacity: 0.72,
            });
        }
        prev_peak_pt = Some(peak_pt);

        let shift_delta = ((ratio - harmonic_n) / harmonic_n).clamp(-0.5, 1.0);
        if shift_delta.abs() > 0.02 {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(cx, base_y + 1.0),
                end: Vec2::new(cx, base_y + 5.0),
                color: PhysicalResonatorColors::draw2d(colors.accent_primary),
                width: 1.4,
                opacity: 0.85,
            });
        }
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(
            plot.origin.x + plot.size.x * 0.5 - 92.0,
            card.origin.y + card.size.y - 17.0,
            184.0,
            13.0,
        ),
        COPY_SPECTRUM_AXIS_RATIO,
        9.0,
        PhysicalResonatorColors::draw2d(colors.text_secondary),
    ));
}

#[must_use]
fn rect_contains(rect: Rect, pos: Vec2) -> bool {
    pos.x >= rect.origin.x
        && pos.x <= rect.origin.x + rect.size.x
        && pos.y >= rect.origin.y
        && pos.y <= rect.origin.y + rect.size.y
}

#[must_use]
fn distance_sq(a: Vec2, b: Vec2) -> f32 {
    let dx = a.x - b.x;
    let dy = a.y - b.y;
    dx * dx + dy * dy
}
