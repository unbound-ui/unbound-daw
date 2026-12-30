use std::f32::consts::PI;

use unbound_app::Edges;
use unbound_app::prelude::{
    ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle, ViewBuilder,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::tape_machine_ui::copy::{
    COPY_ACC_VU_CANVAS, COPY_SECTION_VU_METER, COPY_VU_CHANNEL_LEFT, COPY_VU_CHANNEL_RIGHT,
    COPY_VU_PEAK_LABEL, COPY_VU_UNIT_LABEL,
};
use crate::views::tape_machine_ui::state::{
    KEY_TAPE_VU_CANVAS, KEY_TAPE_VU_PANEL, KEY_TAPE_VU_SOURCE_BTN_BASE, TapeMachineAction,
    TapeMachineUiState, TapeMachineViewportMetrics, VuMonitorSource, indexed_tape_key, tape_ui_key,
};
use crate::views::tape_machine_ui::theme_bridge::TapeThemeBridge;

pub const VU_MIN_DB: f32 = -20.0;
pub const VU_MAX_DB: f32 = 3.0;
pub const VU_ZERO_DB_NORM: f32 = 0.71;
pub const VU_NATURAL_FREQ_RAD: f32 = 13.75;
pub const VU_DAMPING_RATIO: f32 = 0.815;
pub const VU_SUBSTEPS: usize = 8;
pub const VU_CLIP_HOLD_SECONDS: f32 = 1.2;

pub const VU_SCALE_MARKS: [(f32, &str); 11] = [
    (-20.0, "-20"),
    (-10.0, "-10"),
    (-7.0, "-7"),
    (-5.0, "-5"),
    (-3.0, "-3"),
    (-2.0, "-2"),
    (-1.0, "-1"),
    (0.0, "0"),
    (1.0, "+1"),
    (2.0, "+2"),
    (3.0, "+3"),
];

#[must_use]
pub fn vu_db_to_normalized(vu_db: f32) -> f32 {
    if !vu_db.is_finite() || vu_db <= VU_MIN_DB {
        return 0.0;
    }
    let clamped = vu_db.clamp(VU_MIN_DB, VU_MAX_DB);
    let linear_rel = 10.0_f32.powf(clamped / 20.0);
    let min_rel = 10.0_f32.powf(VU_MIN_DB / 20.0);
    let max_rel = 10.0_f32.powf(VU_MAX_DB / 20.0);
    ((linear_rel - min_rel) / (max_rel - min_rel)).clamp(0.0, 1.0)
}

#[must_use]
pub fn normalized_to_vu_db(norm: f32) -> f32 {
    let clamped = norm.clamp(0.0, 1.0);
    let min_rel = 10.0_f32.powf(VU_MIN_DB / 20.0);
    let max_rel = 10.0_f32.powf(VU_MAX_DB / 20.0);
    let linear_rel = min_rel + (max_rel - min_rel) * clamped;
    (20.0 * linear_rel.max(1e-5).log10()).clamp(VU_MIN_DB, VU_MAX_DB)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VuNeedleBallistics {
    pub position_norm: f32,
    pub velocity_norm: f32,
    pub peak_vu_db: f32,
    pub clip_hold_remaining_sec: f32,
}

impl Default for VuNeedleBallistics {
    fn default() -> Self {
        Self {
            position_norm: 0.0,
            velocity_norm: 0.0,
            peak_vu_db: VU_MIN_DB,
            clip_hold_remaining_sec: 0.0,
        }
    }
}

impl VuNeedleBallistics {
    pub fn step_normalized(&mut self, target_norm: f32, clip_active: bool, dt_sec: f32) {
        if !dt_sec.is_finite() || dt_sec <= 0.0 {
            return;
        }
        let target = if target_norm.is_finite() {
            target_norm.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let sub_dt = dt_sec / VU_SUBSTEPS as f32;
        let omega = VU_NATURAL_FREQ_RAD;
        let two_zeta_omega = 2.0 * VU_DAMPING_RATIO * omega;
        let omega_sq = omega * omega;

        for _ in 0..VU_SUBSTEPS {
            let accel =
                omega_sq * (target - self.position_norm) - two_zeta_omega * self.velocity_norm;
            self.velocity_norm += accel * sub_dt;
            self.position_norm += self.velocity_norm * sub_dt;
            if self.position_norm < 0.0 {
                self.position_norm = 0.0;
                if self.velocity_norm < 0.0 {
                    self.velocity_norm = 0.0;
                }
            }
            if self.position_norm > 1.08 {
                self.position_norm = 1.08;
                if self.velocity_norm > 0.0 {
                    self.velocity_norm = 0.0;
                }
            }
        }

        let current_db = self.vu_db();
        if current_db > self.peak_vu_db {
            self.peak_vu_db = current_db;
        } else {
            self.peak_vu_db = (self.peak_vu_db - 4.5 * dt_sec).max(current_db);
        }

        if clip_active || current_db >= 2.8 {
            self.clip_hold_remaining_sec = VU_CLIP_HOLD_SECONDS;
        } else {
            self.clip_hold_remaining_sec = (self.clip_hold_remaining_sec - dt_sec).max(0.0);
        }
    }

    pub fn step_vu_db(&mut self, target_vu_db: f32, clip_active: bool, dt_sec: f32) {
        let target_norm = vu_db_to_normalized(target_vu_db);
        self.step_normalized(target_norm, clip_active, dt_sec);
    }

    #[must_use]
    pub fn vu_db(&self) -> f32 {
        normalized_to_vu_db(self.position_norm)
    }

    #[must_use]
    pub fn is_clip_lit(&self) -> bool {
        self.clip_hold_remaining_sec > 0.0
    }
}

fn push_single_vu_meter(
    cmds: &mut Vec<Draw2dCommand>,
    bridge: &TapeThemeBridge,
    rect: Rect,
    channel_label: &str,
    needle: &VuNeedleBallistics,
    bypassed: bool,
    compact: bool,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: TapeThemeBridge::draw(bridge.vu_face_bg),
        stroke: TapeThemeBridge::draw(bridge.vu_bezel_stroke),
        stroke_width: 1.6,
        opacity: 1.0,
    });

    let inner_glow_rect = Rect::new(
        rect.origin.x + 4.0,
        rect.origin.y + 4.0,
        (rect.size.x - 8.0).max(20.0),
        (rect.size.y - 34.0).max(40.0),
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: inner_glow_rect,
        radii: [5.0; 4],
        fill: TapeThemeBridge::draw(bridge.vu_face_glow),
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: if bypassed { 0.25 } else { 1.0 },
    });

    let pivot = Vec2::new(
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.78,
    );
    let arc_radius = (rect.size.x * 0.41).min(rect.size.y * 0.58).max(48.0);
    let start_angle = -PI * 0.76;
    let end_angle = -PI * 0.24;
    let sweep = end_angle - start_angle;
    let zero_norm = vu_db_to_normalized(0.0);

    let normal_steps = 12usize;
    let mut normal_arc = Vec::with_capacity(normal_steps + 1);
    for i in 0..=normal_steps {
        let t = zero_norm * (i as f32 / normal_steps as f32);
        let a = start_angle + sweep * t;
        normal_arc.push(Vec2::new(
            pivot.x + arc_radius * a.cos(),
            pivot.y + arc_radius * a.sin(),
        ));
    }
    cmds.push(Draw2dCommand::Polyline {
        points: normal_arc,
        color: TapeThemeBridge::draw(bridge.vu_scale_normal),
        width: 2.2,
        closed: false,
        opacity: 0.9,
    });

    let red_steps = 6usize;
    let mut red_arc = Vec::with_capacity(red_steps + 1);
    for i in 0..=red_steps {
        let t = zero_norm + (1.0 - zero_norm) * (i as f32 / red_steps as f32);
        let a = start_angle + sweep * t;
        red_arc.push(Vec2::new(
            pivot.x + arc_radius * a.cos(),
            pivot.y + arc_radius * a.sin(),
        ));
    }
    cmds.push(Draw2dCommand::Polyline {
        points: red_arc,
        color: TapeThemeBridge::draw(bridge.vu_scale_red_zone),
        width: 3.4,
        closed: false,
        opacity: 1.0,
    });

    for (db, text) in VU_SCALE_MARKS {
        let norm = vu_db_to_normalized(db);
        let a = start_angle + sweep * norm;
        let is_red = db > 0.0;
        let tick_inner = arc_radius - if db == 0.0 { 9.0 } else { 6.0 };
        let tick_outer = arc_radius + 3.0;
        let tick_color = if is_red {
            TapeThemeBridge::draw(bridge.vu_scale_red_zone)
        } else {
            TapeThemeBridge::draw(bridge.vu_scale_normal)
        };
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(
                pivot.x + tick_inner * a.cos(),
                pivot.y + tick_inner * a.sin(),
            ),
            end: Vec2::new(
                pivot.x + tick_outer * a.cos(),
                pivot.y + tick_outer * a.sin(),
            ),
            color: tick_color,
            width: if db == 0.0 { 2.0 } else { 1.3 },
            opacity: 1.0,
        });

        let show_label = !compact || matches!(text, "-20" | "-10" | "-5" | "-3" | "0" | "+3");
        if show_label {
            let label_r = arc_radius + 14.0;
            let lx = pivot.x + label_r * a.cos() - 12.0;
            let ly = pivot.y + label_r * a.sin() - 6.0;
            cmds.push(Draw2dCommand::text(
                Rect::new(lx, ly, 26.0, 12.0),
                text,
                if compact { 8.5 } else { 9.5 },
                tick_color,
            ));
        }
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(pivot.x - 16.0, pivot.y - arc_radius * 0.56, 32.0, 16.0),
        COPY_VU_UNIT_LABEL,
        if compact { 11.0 } else { 13.0 },
        TapeThemeBridge::draw(bridge.vu_scale_normal),
    ));

    let needle_norm = needle.position_norm.clamp(0.0, 1.04);
    let needle_angle = start_angle + sweep * needle_norm;
    let needle_len = arc_radius * 0.96;
    let needle_tip = Vec2::new(
        pivot.x + needle_len * needle_angle.cos(),
        pivot.y + needle_len * needle_angle.sin(),
    );

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(pivot.x + 2.0, pivot.y + 2.0),
        end: Vec2::new(needle_tip.x + 2.0, needle_tip.y + 2.0),
        color: TapeThemeBridge::draw(bridge.vu_needle_shadow),
        width: 2.6,
        opacity: 0.7,
    });

    cmds.push(Draw2dCommand::Line {
        start: pivot,
        end: needle_tip,
        color: TapeThemeBridge::draw(bridge.vu_needle),
        width: 2.1,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Circle {
        center: pivot,
        radius: 6.5,
        fill: TapeThemeBridge::draw(bridge.vu_pivot),
        stroke: TapeThemeBridge::draw(bridge.vu_bezel_stroke),
        stroke_width: 1.4,
        opacity: 1.0,
    });

    let led_center = Vec2::new(rect.origin.x + rect.size.x - 20.0, rect.origin.y + 18.0);
    let clip_lit = needle.is_clip_lit() && !bypassed;
    cmds.push(Draw2dCommand::Circle {
        center: led_center,
        radius: 5.0,
        fill: TapeThemeBridge::draw(if clip_lit {
            bridge.vu_clip_led_on
        } else {
            bridge.vu_clip_led_off
        }),
        stroke: TapeThemeBridge::draw(bridge.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x - 68.0,
            rect.origin.y + 11.0,
            44.0,
            14.0,
        ),
        COPY_VU_PEAK_LABEL,
        9.0,
        TapeThemeBridge::draw(if clip_lit {
            bridge.vu_scale_red_zone
        } else {
            bridge.text_secondary
        }),
    ));

    let footer_y = rect.origin.y + rect.size.y - 24.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(rect.origin.x + 6.0, footer_y, rect.size.x - 12.0, 19.0),
        radii: [4.0; 4],
        fill: TapeThemeBridge::draw(bridge.lcd_bg),
        stroke: TapeThemeBridge::draw(bridge.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            footer_y + 3.0,
            rect.size.x * 0.45,
            14.0,
        ),
        channel_label,
        10.0,
        TapeThemeBridge::draw(bridge.lcd_label),
    ));
    let db_readout = format!("{:+.1} VU", needle.vu_db());
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x * 0.52,
            footer_y + 3.0,
            rect.size.x * 0.44,
            14.0,
        ),
        db_readout,
        10.5,
        TapeThemeBridge::draw(bridge.lcd_digits),
    ));
}

#[must_use]
pub fn build_vu_meter_canvas_commands(
    state: &TapeMachineUiState,
    canvas_size: Vec2,
    compact: bool,
) -> Vec<Draw2dCommand> {
    let bridge = TapeThemeBridge::from_theme_id(state.theme_id);
    let w = canvas_size.x.max(240.0);
    let h = canvas_size.y.max(180.0);
    let mut cmds = Vec::with_capacity(140);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [10.0; 4],
        fill: TapeThemeBridge::draw(bridge.panel_bg),
        stroke: TapeThemeBridge::draw(bridge.border_strong),
        stroke_width: 1.4,
        opacity: 1.0,
    });

    let pad = 10.0;
    let gap = 10.0;
    let meter_w = ((w - pad * 2.0 - gap) * 0.5).max(100.0);
    let meter_h = (h - pad * 2.0).max(140.0);

    let left_rect = Rect::new(pad, pad, meter_w, meter_h);
    let right_rect = Rect::new(pad + meter_w + gap, pad, meter_w, meter_h);

    push_single_vu_meter(
        &mut cmds,
        &bridge,
        left_rect,
        COPY_VU_CHANNEL_LEFT,
        &state.vu_left,
        state.bypassed,
        compact,
    );
    push_single_vu_meter(
        &mut cmds,
        &bridge,
        right_rect,
        COPY_VU_CHANNEL_RIGHT,
        &state.vu_right,
        state.bypassed,
        compact,
    );

    cmds
}

pub fn build_vu_meter_panel(
    state: &TapeMachineUiState,
    metrics: TapeMachineViewportMetrics,
    parent: &mut ViewBuilder<'_>,
) {
    let panel_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.vu_canvas_size.x + 20.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
        .gap(6.0);

    parent.container(KEY_TAPE_VU_PANEL, panel_desc, |panel| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        panel.container(tape_ui_key("daw_tape_vu_header"), header_desc, |row| {
            row.text(
                tape_ui_key("daw_tape_vu_title"),
                COPY_SECTION_VU_METER,
                TextStyle::sized(if metrics.compact { 12.5 } else { 13.5 }),
            );
            for (idx, source) in VuMonitorSource::ALL.iter().copied().enumerate() {
                let selected = state.vu_source == source;
                let btn = ButtonDesc::new(Rect::ZERO, source.label())
                    .with_variant(if selected {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(source.label());
                row.button_action(
                    indexed_tape_key(KEY_TAPE_VU_SOURCE_BTN_BASE, idx),
                    btn,
                    TapeMachineAction::SelectVuSource(source),
                );
            }
        });

        let cmds = build_vu_meter_canvas_commands(state, metrics.vu_canvas_size, metrics.compact);
        panel.canvas_draw_list(KEY_TAPE_VU_CANVAS, Some(metrics.vu_canvas_size), cmds);
        panel.declare_semantic(KEY_TAPE_VU_CANVAS, Role::Group, COPY_ACC_VU_CANVAS);
    });
}
