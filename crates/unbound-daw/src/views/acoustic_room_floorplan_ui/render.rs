use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    AppContext, AppEvent, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc, Role,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::acoustic_room_floorplan_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_PANEL_TITLE, COPY_STATUS_DRAG_LISTENER,
    COPY_STATUS_DRAG_SOURCE, COPY_STATUS_DRAG_YAW, COPY_STATUS_HINT_IDLE, format_room_dimensions,
    format_wall_badge,
};
use crate::views::acoustic_room_floorplan_ui::decay_spectrum::{
    push_decay_spectrum_commands, push_telemetry_commands,
};
use crate::views::acoustic_room_floorplan_ui::floorplan::push_floorplan_commands;
use crate::views::acoustic_room_floorplan_ui::state::{
    AcousticRoomFloorplanIntent, AcousticRoomFloorplanRenderStats, AcousticRoomFloorplanState,
    FloorplanDragTarget, FloorplanLayoutMetrics, FloorplanViewMode, WallFace,
};
use crate::views::acoustic_room_floorplan_ui::theme_bridge::AcousticFloorplanColors;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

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

pub const KEY_ACOUSTIC_FLOORPLAN_ROOT: u64 = canvas_key("daw_acoustic_room_floorplan_root");
pub const KEY_ACOUSTIC_FLOORPLAN_CANVAS: u64 = canvas_key("daw_acoustic_room_floorplan_canvas");

const MARKER_HIT_RADIUS_PX: f32 = 18.0;
const WALL_HIT_THICKNESS_PX: f32 = 11.0;

pub struct AcousticRoomFloorplanView;

impl AcousticRoomFloorplanView {
    pub fn render_with_stats(
        cmds: &mut Vec<Draw2dCommand>,
        rect: Rect,
        theme: &StudioThemeTokens,
        state: &AcousticRoomFloorplanState,
    ) -> AcousticRoomFloorplanRenderStats {
        let start_len = cmds.len();
        let layout = FloorplanLayoutMetrics::compute(rect, state.view_mode);
        let colors = AcousticFloorplanColors::from_tokens(theme);

        let header_footer_primitives = push_header_and_footer(state, &layout, &colors, cmds);
        let floorplan_primitives = push_floorplan_commands(state, &layout, &colors, cmds);
        let decay_spectrum_primitives = push_decay_spectrum_commands(state, &layout, &colors, cmds);
        let telemetry_primitives = push_telemetry_commands(state, &layout, &colors, cmds);

        AcousticRoomFloorplanRenderStats {
            header_footer_primitives,
            floorplan_primitives,
            decay_spectrum_primitives,
            telemetry_primitives,
            total_primitives: cmds.len().saturating_sub(start_len),
        }
    }

    pub fn handle_pointer_down(
        rect: Rect,
        pos: [f32; 2],
        state: &mut AcousticRoomFloorplanState,
    ) -> Vec<AcousticRoomFloorplanIntent> {
        if !pos[0].is_finite() || !pos[1].is_finite() {
            return Vec::new();
        }
        let layout = FloorplanLayoutMetrics::compute(rect, state.view_mode);
        let mut intents = Vec::new();

        for (idx, &btn_rect) in layout.mode_button_rects.iter().enumerate() {
            if rect_contains(btn_rect, pos[0], pos[1]) {
                let mode = FloorplanViewMode::ALL[idx];
                let intent = AcousticRoomFloorplanIntent::SetViewMode { mode };
                state.apply_intent(&intent);
                intents.push(intent);
                return intents;
            }
        }

        for (idx, &badge_rect) in layout.material_badge_rects.iter().enumerate() {
            if rect_contains(badge_rect, pos[0], pos[1]) {
                let face = WallFace::ALL[idx];
                let intent = AcousticRoomFloorplanIntent::CycleWallMaterial { face };
                state.apply_intent(&intent);
                intents.push(intent);
                return intents;
            }
        }

        if layout.floorplan_plot_rect.size.x > 1.0 {
            let yaw_h = layout.listener_yaw_handle_pos(&state.room, &state.placement);
            if dist_sq(pos[0], pos[1], yaw_h[0], yaw_h[1]) <= 13.0 * 13.0 {
                state.drag_target = FloorplanDragTarget::ListenerYaw;
                state.status_message = COPY_STATUS_DRAG_YAW.to_string();
                return intents;
            }

            let src = layout.meters_to_screen(
                &state.room,
                state.placement.source_pos_m[0],
                state.placement.source_pos_m[1],
            );
            if dist_sq(pos[0], pos[1], src[0], src[1])
                <= MARKER_HIT_RADIUS_PX * MARKER_HIT_RADIUS_PX
            {
                state.drag_target = FloorplanDragTarget::Source;
                state.status_message = COPY_STATUS_DRAG_SOURCE.to_string();
                return intents;
            }

            let lst = layout.meters_to_screen(
                &state.room,
                state.placement.listener_pos_m[0],
                state.placement.listener_pos_m[1],
            );
            if dist_sq(pos[0], pos[1], lst[0], lst[1])
                <= MARKER_HIT_RADIUS_PX * MARKER_HIT_RADIUS_PX
            {
                state.drag_target = FloorplanDragTarget::Listener;
                state.status_message = COPY_STATUS_DRAG_LISTENER.to_string();
                return intents;
            }

            if let Some(face) = hit_test_planar_wall(&layout.room_plan_rect(&state.room), pos) {
                let intent = AcousticRoomFloorplanIntent::CycleWallMaterial { face };
                state.apply_intent(&intent);
                intents.push(intent);
                return intents;
            }
        }

        intents
    }

    pub fn handle_pointer_move(
        rect: Rect,
        pos: [f32; 2],
        state: &mut AcousticRoomFloorplanState,
    ) -> Vec<AcousticRoomFloorplanIntent> {
        if !pos[0].is_finite() || !pos[1].is_finite() {
            return Vec::new();
        }
        let layout = FloorplanLayoutMetrics::compute(rect, state.view_mode);
        let mut intents = Vec::new();

        match state.drag_target {
            FloorplanDragTarget::None => {}
            FloorplanDragTarget::Source => {
                let [x_m, y_m] = layout.screen_to_meters(&state.room, pos[0], pos[1]);
                let intent = AcousticRoomFloorplanIntent::SetSourcePlanPos { x_m, y_m };
                state.apply_intent(&intent);
                intents.push(intent);
            }
            FloorplanDragTarget::Listener => {
                let [x_m, y_m] = layout.screen_to_meters(&state.room, pos[0], pos[1]);
                let intent = AcousticRoomFloorplanIntent::SetListenerPlanPos { x_m, y_m };
                state.apply_intent(&intent);
                intents.push(intent);
            }
            FloorplanDragTarget::ListenerYaw => {
                let lst = layout.meters_to_screen(
                    &state.room,
                    state.placement.listener_pos_m[0],
                    state.placement.listener_pos_m[1],
                );
                let dx = f64::from(pos[0] - lst[0]);
                let dy = f64::from(pos[1] - lst[1]);
                if dx * dx + dy * dy > 4.0 {
                    let yaw_deg = dy.atan2(dx).to_degrees();
                    let intent = AcousticRoomFloorplanIntent::SetListenerYawDeg { yaw_deg };
                    state.apply_intent(&intent);
                    intents.push(intent);
                }
            }
        }

        intents
    }

    pub fn handle_pointer_up(state: &mut AcousticRoomFloorplanState) {
        if state.drag_target != FloorplanDragTarget::None {
            state.drag_target = FloorplanDragTarget::None;
            state.status_message = COPY_STATUS_HINT_IDLE.to_string();
        }
    }
}

#[must_use]
pub fn build_acoustic_room_floorplan_commands(
    rect: Rect,
    theme: &StudioThemeTokens,
    state: &AcousticRoomFloorplanState,
) -> Vec<Draw2dCommand> {
    let mut cmds = Vec::with_capacity(256);
    let _ = AcousticRoomFloorplanView::render_with_stats(&mut cmds, rect, theme, state);
    cmds
}

pub fn build_acoustic_room_floorplan_view(
    theme: &StudioThemeTokens,
    state: &AcousticRoomFloorplanState,
    width_px: f32,
    height_px: f32,
    view: &mut ViewBuilder<'_>,
) -> AcousticRoomFloorplanRenderStats {
    let rect = Rect::new(0.0, 0.0, width_px.max(640.0), height_px.max(480.0));
    let colors = AcousticFloorplanColors::from_tokens(theme);
    let mut cmds = Vec::with_capacity(256);
    let stats = AcousticRoomFloorplanView::render_with_stats(&mut cmds, rect, theme, state);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(rect.size.x))
        .height(Dim::px(rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_ACOUSTIC_FLOORPLAN_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_ACOUSTIC_FLOORPLAN_CANVAS,
            Some(Vec2::new(rect.size.x, rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_ACOUSTIC_FLOORPLAN_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_ACOUSTIC_FLOORPLAN_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats
}

pub struct AcousticRoomFloorplanHarnessApp {
    theme_id: DawThemeId,
    initial_state: AcousticRoomFloorplanState,
    width: f32,
    height: f32,
}

impl AcousticRoomFloorplanHarnessApp {
    #[must_use]
    pub fn new(
        theme_id: DawThemeId,
        initial_state: AcousticRoomFloorplanState,
        width: f32,
        height: f32,
    ) -> Self {
        Self {
            theme_id,
            initial_state,
            width,
            height,
        }
    }
}

impl Application for AcousticRoomFloorplanHarnessApp {
    type State = AcousticRoomFloorplanState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.initial_state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(intent) = event.action::<AcousticRoomFloorplanIntent>(ctx) {
            state.apply_intent(&intent);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let tokens = StudioThemeTokens::for_theme(self.theme_id);
        let _ = build_acoustic_room_floorplan_view(tokens, state, self.width, self.height, builder);
    }
}

fn push_header_and_footer(
    state: &AcousticRoomFloorplanState,
    layout: &FloorplanLayoutMetrics,
    colors: &AcousticFloorplanColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.root_rect,
        radii: [0.0; 4],
        fill: AcousticFloorplanColors::draw2d(colors.canvas_bg),
        stroke: AcousticFloorplanColors::draw2d(colors.canvas_bg),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.header_rect,
        radii: [8.0; 4],
        fill: AcousticFloorplanColors::draw2d(colors.panel_bg),
        stroke: AcousticFloorplanColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.header_rect.origin.x + 14.0,
            layout.header_rect.origin.y + 8.0,
            240.0,
            18.0,
        ),
        COPY_PANEL_TITLE,
        14.0,
        AcousticFloorplanColors::draw2d(colors.text_primary),
    ));

    let dims = format_room_dimensions(state.room.length_m, state.room.width_m, state.room.height_m);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.header_rect.origin.x + 14.0,
            layout.header_rect.origin.y + 27.0,
            420.0,
            14.0,
        ),
        dims,
        10.0,
        AcousticFloorplanColors::draw2d(colors.text_secondary),
    ));

    for (idx, mode) in FloorplanViewMode::ALL.iter().enumerate() {
        let btn = layout.mode_button_rects[idx];
        let active = state.view_mode == *mode;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: btn,
            radii: [6.0; 4],
            fill: AcousticFloorplanColors::draw2d(if active {
                colors.accent_primary
            } else {
                colors.card_bg
            }),
            stroke: AcousticFloorplanColors::draw2d(if active {
                colors.focus_ring
            } else {
                colors.control_border
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                btn.origin.x + 8.0,
                btn.origin.y + 6.5,
                btn.size.x - 16.0,
                15.0,
            ),
            mode.label(),
            10.5,
            AcousticFloorplanColors::draw2d(if active {
                colors.text_on_accent
            } else {
                colors.text_primary
            }),
        ));
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.material_strip_rect,
        radii: [6.0; 4],
        fill: AcousticFloorplanColors::draw2d(colors.panel_bg),
        stroke: AcousticFloorplanColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for (idx, face) in WallFace::ALL.iter().enumerate() {
        let badge = layout.material_badge_rects[idx];
        let preset = state.room.wall_materials[face.index()];
        let selected = state.selected_wall == Some(*face);
        let swatch = colors.wall_color_for_absorption(preset.avg_absorption());

        cmds.push(Draw2dCommand::RoundedRect {
            rect: badge,
            radii: [5.0; 4],
            fill: AcousticFloorplanColors::draw2d(colors.card_bg),
            stroke: AcousticFloorplanColors::draw2d(if selected {
                colors.focus_ring
            } else {
                colors.control_border
            }),
            stroke_width: if selected { 1.5 } else { 1.0 },
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(badge.origin.x + 10.0, badge.origin.y + badge.size.y * 0.5),
            radius: 4.0,
            fill: AcousticFloorplanColors::draw2d(swatch),
            stroke: AcousticFloorplanColors::draw2d(colors.border_strong),
            stroke_width: 0.6,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(
                badge.origin.x + 18.0,
                badge.origin.y + 4.5,
                (badge.size.x - 22.0).max(20.0),
                14.0,
            ),
            format_wall_badge(face.label(), preset.label()),
            9.5,
            AcousticFloorplanColors::draw2d(colors.text_primary),
        ));
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.footer_rect,
        radii: [6.0; 4],
        fill: AcousticFloorplanColors::draw2d(colors.panel_bg),
        stroke: AcousticFloorplanColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.footer_rect.origin.x + 12.0,
            layout.footer_rect.origin.y + 7.0,
            (layout.footer_rect.size.x - 24.0).max(100.0),
            15.0,
        ),
        state.status_message.clone(),
        10.0,
        AcousticFloorplanColors::draw2d(colors.text_secondary),
    ));

    cmds.len().saturating_sub(start_len)
}

#[must_use]
fn hit_test_planar_wall(plan: &Rect, pos: [f32; 2]) -> Option<WallFace> {
    let x = pos[0];
    let y = pos[1];
    let x0 = plan.origin.x;
    let x1 = plan.origin.x + plan.size.x;
    let y0 = plan.origin.y;
    let y1 = plan.origin.y + plan.size.y;
    let t = WALL_HIT_THICKNESS_PX;

    if x >= x0 - t && x <= x1 + t && (y - y0).abs() <= t {
        return Some(WallFace::Front);
    }
    if x >= x0 - t && x <= x1 + t && (y - y1).abs() <= t {
        return Some(WallFace::Back);
    }
    if y >= y0 - t && y <= y1 + t && (x - x0).abs() <= t {
        return Some(WallFace::Left);
    }
    if y >= y0 - t && y <= y1 + t && (x - x1).abs() <= t {
        return Some(WallFace::Right);
    }
    None
}

#[must_use]
fn dist_sq(ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let dx = ax - bx;
    let dy = ay - by;
    dx * dx + dy * dy
}

#[must_use]
fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}
