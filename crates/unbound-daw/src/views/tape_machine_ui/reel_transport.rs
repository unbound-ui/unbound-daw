use std::f32::consts::PI;

use unbound_app::Edges;
use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle, ViewBuilder,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::tape_machine_ui::copy::{
    COPY_ACC_REEL_CANVAS, COPY_REEL_HEAD_BRIDGE, COPY_REEL_SUPPLY_LABEL, COPY_REEL_TAKEUP_LABEL,
    COPY_SECTION_REEL_TRANSPORT, COPY_TRANSPORT_PLAY, COPY_TRANSPORT_REWIND, COPY_TRANSPORT_STOP,
};
use crate::views::tape_machine_ui::state::{
    KEY_TAPE_REEL_CANVAS, KEY_TAPE_REEL_PANEL, KEY_TAPE_TRANSPORT_BTN_BASE, TapeMachineAction,
    TapeMachineUiState, TapeMachineViewportMetrics, TapeSpeedIps, TapeTransportMode,
    indexed_tape_key, tape_ui_key,
};
use crate::views::tape_machine_ui::theme_bridge::TapeThemeBridge;

pub const BASE_REEL_OMEGA_15_IPS: f32 = 2.4;
pub const REWIND_OMEGA_MULTIPLIER: f32 = -4.5;
pub const REEL_INERTIA_TAU_SEC: f32 = 0.14;
pub const REEL_STOP_TAU_SEC: f32 = 0.18;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReelTransportPhysics {
    pub left_angle_rad: f32,
    pub right_angle_rad: f32,
    pub angular_velocity_left: f32,
    pub angular_velocity_right: f32,
    pub spool_progress: f32,
    pub transport_lamp_glow: f32,
}

impl Default for ReelTransportPhysics {
    fn default() -> Self {
        Self {
            left_angle_rad: 0.25,
            right_angle_rad: 1.15,
            angular_velocity_left: 0.0,
            angular_velocity_right: 0.0,
            spool_progress: 0.5,
            transport_lamp_glow: 0.0,
        }
    }
}

impl ReelTransportPhysics {
    #[must_use]
    pub fn radius_factors(&self) -> (f32, f32) {
        let p = self.spool_progress.clamp(0.0, 1.0);
        let left_r = 0.58 + 0.42 * (1.0 - p);
        let right_r = 0.58 + 0.42 * p;
        (left_r, right_r)
    }

    #[must_use]
    pub fn target_angular_velocities(
        &self,
        mode: TapeTransportMode,
        speed: TapeSpeedIps,
    ) -> (f32, f32) {
        let (left_r, right_r) = self.radius_factors();
        match mode {
            TapeTransportMode::Stopped => (0.0, 0.0),
            TapeTransportMode::Playing => {
                let linear = BASE_REEL_OMEGA_15_IPS * speed.relative_speed_factor();
                (linear / left_r, linear / right_r)
            }
            TapeTransportMode::Rewinding => {
                let linear = BASE_REEL_OMEGA_15_IPS * REWIND_OMEGA_MULTIPLIER;
                (linear / left_r, linear / right_r)
            }
        }
    }

    pub fn step(&mut self, mode: TapeTransportMode, speed: TapeSpeedIps, dt_sec: f32) {
        if !dt_sec.is_finite() || dt_sec <= 0.0 {
            return;
        }
        let (target_l, target_r) = self.target_angular_velocities(mode, speed);
        let tau = match mode {
            TapeTransportMode::Stopped => REEL_STOP_TAU_SEC,
            TapeTransportMode::Playing | TapeTransportMode::Rewinding => REEL_INERTIA_TAU_SEC,
        };
        let alpha = 1.0 - (-dt_sec / tau).exp();
        self.angular_velocity_left += (target_l - self.angular_velocity_left) * alpha;
        self.angular_velocity_right += (target_r - self.angular_velocity_right) * alpha;

        if matches!(mode, TapeTransportMode::Stopped) {
            if self.angular_velocity_left.abs() < 1e-4 {
                self.angular_velocity_left = 0.0;
            }
            if self.angular_velocity_right.abs() < 1e-4 {
                self.angular_velocity_right = 0.0;
            }
        }

        let two_pi = 2.0 * PI;
        self.left_angle_rad =
            (self.left_angle_rad + self.angular_velocity_left * dt_sec).rem_euclid(two_pi);
        self.right_angle_rad =
            (self.right_angle_rad + self.angular_velocity_right * dt_sec).rem_euclid(two_pi);

        let progress_delta = match mode {
            TapeTransportMode::Stopped => 0.0,
            TapeTransportMode::Playing => 0.0025 * speed.relative_speed_factor() * dt_sec,
            TapeTransportMode::Rewinding => -0.025 * dt_sec,
        };
        self.spool_progress = (self.spool_progress + progress_delta).clamp(0.05, 0.95);

        let target_glow = match mode {
            TapeTransportMode::Stopped => 0.12,
            TapeTransportMode::Playing => 1.0,
            TapeTransportMode::Rewinding => 0.72,
        };
        self.transport_lamp_glow += (target_glow - self.transport_lamp_glow) * alpha;
    }
}

fn push_nab_reel(
    cmds: &mut Vec<Draw2dCommand>,
    bridge: &TapeThemeBridge,
    center: Vec2,
    outer_radius: f32,
    pack_ratio: f32,
    angle_rad: f32,
    label: &str,
) {
    cmds.push(Draw2dCommand::Circle {
        center,
        radius: outer_radius,
        fill: TapeThemeBridge::draw(bridge.reel_flange_fill),
        stroke: TapeThemeBridge::draw(bridge.reel_flange_rim),
        stroke_width: 2.0,
        opacity: 1.0,
    });

    let hub_r = outer_radius * 0.31;
    let pack_r = hub_r + (outer_radius * 0.88 - hub_r) * pack_ratio.clamp(0.18, 0.95);
    cmds.push(Draw2dCommand::Circle {
        center,
        radius: pack_r,
        fill: TapeThemeBridge::draw(bridge.tape_pack_fill),
        stroke: TapeThemeBridge::draw(bridge.tape_pack_ring),
        stroke_width: 1.4,
        opacity: 1.0,
    });

    let cutout_ring_r = outer_radius * 0.62;
    let cutout_r = outer_radius * 0.17;
    for slot in 0..3 {
        let theta = angle_rad + (slot as f32) * (2.0 * PI / 3.0);
        let hole_center = Vec2::new(
            center.x + cutout_ring_r * theta.cos(),
            center.y + cutout_ring_r * theta.sin(),
        );
        cmds.push(Draw2dCommand::Circle {
            center: hole_center,
            radius: cutout_r,
            fill: TapeThemeBridge::draw(bridge.reel_cutout_fill),
            stroke: TapeThemeBridge::draw(bridge.reel_flange_rim),
            stroke_width: 1.2,
            opacity: 0.92,
        });

        let spoke_theta = theta + PI / 3.0;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(
                center.x + (hub_r * 1.05) * spoke_theta.cos(),
                center.y + (hub_r * 1.05) * spoke_theta.sin(),
            ),
            end: Vec2::new(
                center.x + (outer_radius * 0.93) * spoke_theta.cos(),
                center.y + (outer_radius * 0.93) * spoke_theta.sin(),
            ),
            color: TapeThemeBridge::draw(bridge.reel_flange_rim),
            width: 1.5,
            opacity: 0.85,
        });
    }

    cmds.push(Draw2dCommand::Circle {
        center,
        radius: hub_r,
        fill: TapeThemeBridge::draw(bridge.reel_hub_fill),
        stroke: TapeThemeBridge::draw(bridge.border_strong),
        stroke_width: 1.6,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Circle {
        center,
        radius: hub_r * 0.36,
        fill: TapeThemeBridge::draw(bridge.chassis_bg),
        stroke: TapeThemeBridge::draw(bridge.accent_primary),
        stroke_width: 1.4,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(center.x - 24.0, center.y + outer_radius + 4.0, 48.0, 14.0),
        label,
        10.0,
        TapeThemeBridge::draw(bridge.text_secondary),
    ));
}

#[must_use]
pub fn build_reel_transport_canvas_commands(
    state: &TapeMachineUiState,
    canvas_size: Vec2,
    compact: bool,
) -> Vec<Draw2dCommand> {
    let bridge = TapeThemeBridge::from_theme_id(state.theme_id);
    let w = canvas_size.x.max(300.0);
    let h = canvas_size.y.max(180.0);
    let mut cmds = Vec::with_capacity(96);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [10.0; 4],
        fill: TapeThemeBridge::draw(bridge.panel_bg),
        stroke: TapeThemeBridge::draw(bridge.border_strong),
        stroke_width: 1.4,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(8.0, 8.0, w - 16.0, h - 16.0),
        radii: [8.0; 4],
        fill: TapeThemeBridge::draw(bridge.recess_bg),
        stroke: TapeThemeBridge::draw(bridge.border_subtle),
        stroke_width: 1.1,
        opacity: 1.0,
    });

    let reel_r = ((w * 0.21).min(h * 0.33)).clamp(44.0, 84.0);
    let reel_cy = (16.0 + reel_r + 8.0).min(h * 0.45);
    let left_center = Vec2::new(w * 0.26, reel_cy);
    let right_center = Vec2::new(w * 0.74, reel_cy);
    let (left_pack, right_pack) = state.reel_physics.radius_factors();

    push_nab_reel(
        &mut cmds,
        &bridge,
        left_center,
        reel_r,
        left_pack,
        state.reel_physics.left_angle_rad,
        COPY_REEL_SUPPLY_LABEL,
    );
    push_nab_reel(
        &mut cmds,
        &bridge,
        right_center,
        reel_r,
        right_pack,
        state.reel_physics.right_angle_rad,
        COPY_REEL_TAKEUP_LABEL,
    );

    let deck_y = (h - 56.0).max(reel_cy + reel_r * 0.72);
    let roller_y = deck_y + 12.0;
    let r1 = Vec2::new(w * 0.14, roller_y);
    let r2 = Vec2::new(w * 0.32, roller_y + 14.0);
    let r3 = Vec2::new(w * 0.68, roller_y + 14.0);
    let r4 = Vec2::new(w * 0.86, roller_y);

    let tape_path = vec![
        Vec2::new(left_center.x - reel_r * 0.55, left_center.y + reel_r * 0.52),
        r1,
        r2,
        r3,
        r4,
        Vec2::new(
            right_center.x + reel_r * 0.55,
            right_center.y + reel_r * 0.52,
        ),
    ];
    cmds.push(Draw2dCommand::Polyline {
        points: tape_path,
        color: TapeThemeBridge::draw(bridge.tape_ribbon_stroke),
        width: 2.2,
        closed: false,
        opacity: 0.95,
    });

    for roller in [r1, r2, r3, r4] {
        cmds.push(Draw2dCommand::Circle {
            center: roller,
            radius: 7.5,
            fill: TapeThemeBridge::draw(bridge.roller_fill),
            stroke: TapeThemeBridge::draw(bridge.border_strong),
            stroke_width: 1.2,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Circle {
            center: roller,
            radius: 2.4,
            fill: TapeThemeBridge::draw(bridge.chassis_bg),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    let head_w = (w * 0.32).clamp(112.0, 180.0);
    let head_rect = Rect::new((w - head_w) * 0.5, deck_y - 6.0, head_w, 46.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: head_rect,
        radii: [6.0; 4],
        fill: TapeThemeBridge::draw(bridge.head_bridge_fill),
        stroke: TapeThemeBridge::draw(bridge.control_border),
        stroke_width: 1.4,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            head_rect.origin.x + 8.0,
            head_rect.origin.y + 6.0,
            head_w - 16.0,
            15.0,
        ),
        COPY_REEL_HEAD_BRIDGE,
        if compact { 9.5 } else { 10.5 },
        TapeThemeBridge::draw(bridge.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            head_rect.origin.x + 8.0,
            head_rect.origin.y + 24.0,
            head_w - 16.0,
            14.0,
        ),
        format!(
            "{} · {}",
            state.params.speed.label(),
            state.params.formula.short_label()
        ),
        10.0,
        TapeThemeBridge::draw(bridge.lcd_digits),
    ));

    let led_on = !state.bypassed && !matches!(state.transport_mode, TapeTransportMode::Stopped);
    let led_pos = Vec2::new(w * 0.5, 22.0);
    cmds.push(Draw2dCommand::Circle {
        center: led_pos,
        radius: 5.5,
        fill: TapeThemeBridge::draw(if led_on {
            bridge.transport_led_on
        } else {
            bridge.transport_led_off
        }),
        stroke: TapeThemeBridge::draw(bridge.border_strong),
        stroke_width: 1.1,
        opacity: if led_on {
            0.65 + 0.35 * state.reel_physics.transport_lamp_glow.clamp(0.0, 1.0)
        } else {
            1.0
        },
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(w * 0.5 - 32.0, 31.0, 64.0, 14.0),
        state.transport_mode.status_label(),
        10.0,
        TapeThemeBridge::draw(bridge.text_secondary),
    ));

    cmds
}

pub fn build_reel_transport_panel(
    state: &TapeMachineUiState,
    metrics: TapeMachineViewportMetrics,
    parent: &mut ViewBuilder<'_>,
) {
    let panel_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.reel_canvas_size.x + 20.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
        .gap(6.0);

    parent.container(KEY_TAPE_REEL_PANEL, panel_desc, |panel| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        panel.container(tape_ui_key("daw_tape_reel_header"), header_desc, |row| {
            row.text(
                tape_ui_key("daw_tape_reel_title"),
                COPY_SECTION_REEL_TRANSPORT,
                TextStyle::sized(if metrics.compact { 12.5 } else { 13.5 }),
            );
            row.badge(
                tape_ui_key("daw_tape_reel_speed_badge"),
                BadgeDesc::label(format!(
                    "{} · {}",
                    state.params.speed.label(),
                    state.params.speed.description()
                )),
            );
            let transport_labels = [
                (TapeTransportMode::Playing, COPY_TRANSPORT_PLAY),
                (TapeTransportMode::Stopped, COPY_TRANSPORT_STOP),
                (TapeTransportMode::Rewinding, COPY_TRANSPORT_REWIND),
            ];
            for (idx, (mode, label)) in transport_labels.into_iter().enumerate() {
                let selected = state.transport_mode == mode;
                let btn = ButtonDesc::new(Rect::ZERO, label)
                    .with_variant(if selected {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(label);
                row.button_action(
                    indexed_tape_key(KEY_TAPE_TRANSPORT_BTN_BASE, idx),
                    btn,
                    TapeMachineAction::SetTransportMode(mode),
                );
            }
        });

        let cmds =
            build_reel_transport_canvas_commands(state, metrics.reel_canvas_size, metrics.compact);
        panel.canvas_draw_list(KEY_TAPE_REEL_CANVAS, Some(metrics.reel_canvas_size), cmds);
        panel.declare_semantic(KEY_TAPE_REEL_CANVAS, Role::Group, COPY_ACC_REEL_CANVAS);
    });
}
