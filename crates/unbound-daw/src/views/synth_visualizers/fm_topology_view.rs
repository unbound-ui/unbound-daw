use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle, ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_dsp::nodes::fm_synth::{
    FM_ALGORITHM_COUNT, FM4_OPERATOR_COUNT, FmAlgorithm, FmAlgorithmTopology, FmOperatorParams,
    MAX_OP_RATIO, MIN_OP_RATIO, SynthFm4Params, all_fm_algorithms, fm_algorithm_topology,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::{ThemeKind, Token};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::synth_visualizers::copy::{
    COPY_FM_ACC_CANVAS, COPY_FM_CLICK_HINT, COPY_FM_LABEL_ALGORITHM, COPY_FM_LABEL_DETUNE,
    COPY_FM_LABEL_ENVELOPE, COPY_FM_LABEL_FEEDBACK, COPY_FM_LABEL_FOCUSED_OP, COPY_FM_LABEL_LEVEL,
    COPY_FM_LABEL_MOD_DEPTH, COPY_FM_LABEL_RATIO, COPY_FM_OUTPUT_BUS, COPY_FM_RESET,
    COPY_FM_ROLE_CARRIER, COPY_FM_ROLE_MODULATOR, COPY_FM_SECTION_TITLE,
};

pub const FM_TOPOLOGY_MAX_PRIMITIVES: usize = 64;

const fn fm_key(name: &str) -> u64 {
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

pub const KEY_FM_TOPOLOGY_PANEL: u64 = fm_key("daw_synth_viz_fm_panel");
pub const KEY_FM_TOPOLOGY_CANVAS: u64 = fm_key("daw_synth_viz_fm_canvas");

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FmOperatorLayoutBox {
    pub op_number: u8,
    pub op_index: usize,
    pub layer: usize,
    pub is_carrier: bool,
    pub has_feedback: bool,
    pub rect: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FmTopologyAction {
    SelectAlgorithm(FmAlgorithm),
    SelectAlgorithmIndex(usize),
    FocusOperator(usize),
    ClickCanvas { pointer: Vec2, canvas_rect: Rect },
    SetFeedback(f64),
    SetMasterModDepth(f64),
    SetOperatorLevel { op_index: usize, level: f64 },
    SetOperatorRatio { op_index: usize, ratio: f64 },
    SetLiveOperatorActivity([f32; FM4_OPERATOR_COUNT]),
    ResetDefaults,
}

#[derive(Debug, Clone)]
pub struct FmTopologyVisualizerState {
    pub params: SynthFm4Params,
    pub focused_operator: usize,
    pub live_activity: [f32; FM4_OPERATOR_COUNT],
}

impl Default for FmTopologyVisualizerState {
    fn default() -> Self {
        Self {
            params: SynthFm4Params::default(),
            focused_operator: 0,
            live_activity: [0.85, 0.62, 0.72, 0.55],
        }
    }
}

impl FmTopologyVisualizerState {
    pub fn topology(&self) -> &'static FmAlgorithmTopology {
        fm_algorithm_topology(self.params.algorithm)
    }

    pub fn focused_operator_params(&self) -> FmOperatorParams {
        let idx = self.focused_operator.min(FM4_OPERATOR_COUNT - 1);
        self.params.operators[idx]
    }

    pub fn hit_test_operator(&self, local_point: Vec2, canvas_size: Vec2) -> Option<usize> {
        let boxes = compute_topology_layout(self.topology(), canvas_size);
        for item in &boxes {
            if point_in_rect(local_point, item.rect) {
                return Some(item.op_index);
            }
        }
        None
    }

    pub fn apply_action(&mut self, action: FmTopologyAction) -> bool {
        match action {
            FmTopologyAction::SelectAlgorithm(alg) => {
                if self.params.algorithm == alg {
                    return false;
                }
                self.params.algorithm = alg;
                true
            }
            FmTopologyAction::SelectAlgorithmIndex(idx) => {
                let Some(alg) = FmAlgorithm::from_index(idx) else {
                    return false;
                };
                if self.params.algorithm == alg {
                    return false;
                }
                self.params.algorithm = alg;
                true
            }
            FmTopologyAction::FocusOperator(idx) => {
                if idx >= FM4_OPERATOR_COUNT || self.focused_operator == idx {
                    return false;
                }
                self.focused_operator = idx;
                true
            }
            FmTopologyAction::ClickCanvas {
                pointer,
                canvas_rect,
            } => {
                let local = Vec2::new(
                    pointer.x - canvas_rect.origin.x,
                    pointer.y - canvas_rect.origin.y,
                );
                let Some(hit_idx) = self.hit_test_operator(local, canvas_rect.size) else {
                    return false;
                };
                if self.focused_operator == hit_idx {
                    return false;
                }
                self.focused_operator = hit_idx;
                true
            }
            FmTopologyAction::SetFeedback(value) => {
                let next = clamp_unit(value, self.params.feedback);
                if (next - self.params.feedback).abs() < 1e-6 {
                    return false;
                }
                self.params.feedback = next;
                true
            }
            FmTopologyAction::SetMasterModDepth(value) => {
                let next = clamp_unit(value, self.params.master_mod_depth);
                if (next - self.params.master_mod_depth).abs() < 1e-6 {
                    return false;
                }
                self.params.master_mod_depth = next;
                true
            }
            FmTopologyAction::SetOperatorLevel { op_index, level } => {
                if op_index >= FM4_OPERATOR_COUNT {
                    return false;
                }
                let next = clamp_unit(level, self.params.operators[op_index].level);
                if (next - self.params.operators[op_index].level).abs() < 1e-6 {
                    return false;
                }
                self.params.operators[op_index].level = next;
                true
            }
            FmTopologyAction::SetOperatorRatio { op_index, ratio } => {
                if op_index >= FM4_OPERATOR_COUNT {
                    return false;
                }
                let next = if ratio.is_finite() {
                    ratio.clamp(MIN_OP_RATIO, MAX_OP_RATIO)
                } else {
                    self.params.operators[op_index].ratio
                };
                if (next - self.params.operators[op_index].ratio).abs() < 1e-6 {
                    return false;
                }
                self.params.operators[op_index].ratio = next;
                true
            }
            FmTopologyAction::SetLiveOperatorActivity(levels) => {
                let mut sanitized = [0.0_f32; FM4_OPERATOR_COUNT];
                for i in 0..FM4_OPERATOR_COUNT {
                    sanitized[i] = if levels[i].is_finite() {
                        levels[i].clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                }
                if self.live_activity == sanitized {
                    return false;
                }
                self.live_activity = sanitized;
                true
            }
            FmTopologyAction::ResetDefaults => {
                self.params = SynthFm4Params::default();
                self.focused_operator = 0;
                self.live_activity = [0.85, 0.62, 0.72, 0.55];
                true
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FmTopologyViewProps {
    pub theme: ThemeKind,
    pub canvas_size: Vec2,
    pub scale_factor: f32,
}

fn clamp_unit(value: f64, fallback: f64) -> f64 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        fallback.clamp(0.0, 1.0)
    }
}

fn point_in_rect(point: Vec2, rect: Rect) -> bool {
    point.x >= rect.origin.x
        && point.x <= rect.origin.x + rect.size.x
        && point.y >= rect.origin.y
        && point.y <= rect.origin.y + rect.size.y
}

pub fn compute_topology_layout(
    topology: &FmAlgorithmTopology,
    canvas_size: Vec2,
) -> [FmOperatorLayoutBox; FM4_OPERATOR_COUNT] {
    let w = canvas_size.x.max(220.0);
    let h = canvas_size.y.max(140.0);

    let mut layers = [0_usize; FM4_OPERATOR_COUNT];
    for _pass in 0..FM4_OPERATOR_COUNT {
        let mut updated = false;
        for edge in topology.edges {
            let src = usize::from(edge.source_op.saturating_sub(1));
            let dst = usize::from(edge.target_op.saturating_sub(1));
            if src < FM4_OPERATOR_COUNT && dst < FM4_OPERATOR_COUNT {
                let candidate = layers[dst] + 1;
                if candidate > layers[src] {
                    layers[src] = candidate;
                    updated = true;
                }
            }
        }
        if !updated {
            break;
        }
    }

    let max_layer = layers.iter().copied().max().unwrap_or(0);
    let layer_count = max_layer + 1;

    let pad_x = 24.0;
    let pad_top = 28.0;
    let pad_bottom = 26.0;
    let usable_w = (w - pad_x * 2.0).max(160.0);
    let usable_h = (h - pad_top - pad_bottom).max(80.0);

    let max_cols = (0..layer_count)
        .map(|l| layers.iter().filter(|&&lv| lv == l).count())
        .max()
        .unwrap_or(1)
        .max(1);

    let col_gap = 12.0;
    let row_gap = 12.0;
    let node_w = ((usable_w - col_gap * (max_cols.saturating_sub(1) as f32)) / (max_cols as f32))
        .clamp(48.0, 92.0);
    let node_h = ((usable_h - row_gap * (layer_count.saturating_sub(1) as f32))
        / (layer_count as f32))
        .clamp(26.0, 44.0);

    let mut result = [FmOperatorLayoutBox {
        op_number: 1,
        op_index: 0,
        layer: 0,
        is_carrier: true,
        has_feedback: false,
        rect: Rect::ZERO,
    }; FM4_OPERATOR_COUNT];

    for layer in 0..layer_count {
        let mut members = [0_usize; FM4_OPERATOR_COUNT];
        let mut count = 0_usize;
        for (op_idx, &lv) in layers.iter().enumerate() {
            if lv == layer {
                members[count] = op_idx;
                count += 1;
            }
        }
        let row_total_w = node_w * (count as f32) + col_gap * (count.saturating_sub(1) as f32);
        let row_start_x = pad_x + ((usable_w - row_total_w) * 0.5).max(0.0);
        let inverted_row = max_layer - layer;
        let row_y = if layer_count == 1 {
            pad_top + (usable_h - node_h) * 0.5
        } else {
            let step_y = (usable_h - node_h) / (max_layer as f32);
            pad_top + (inverted_row as f32) * step_y
        };

        for (slot_idx, &op_idx) in members.iter().take(count).enumerate() {
            let x = row_start_x + (slot_idx as f32) * (node_w + col_gap);
            let op_number = (op_idx + 1) as u8;
            let is_carrier = (topology.carrier_mask & (1_u8 << op_idx)) != 0;
            let has_feedback = topology.feedback_op == op_number;
            result[op_idx] = FmOperatorLayoutBox {
                op_number,
                op_index: op_idx,
                layer,
                is_carrier,
                has_feedback,
                rect: Rect::new(x, row_y, node_w, node_h),
            };
        }
    }

    result
}

pub fn build_fm_topology_draw_commands(
    state: &FmTopologyVisualizerState,
    canvas_size: Vec2,
    theme: ThemeKind,
) -> Vec<Draw2dCommand> {
    let w = canvas_size.x.max(220.0);
    let h = canvas_size.y.max(140.0);
    let dark = matches!(theme, ThemeKind::Dark);
    let topology = state.topology();
    let boxes = compute_topology_layout(topology, Vec2::new(w, h));

    let bg = if dark {
        Draw2dColor::Rgba([17, 21, 29, 255])
    } else {
        Draw2dColor::Rgba([244, 247, 252, 255])
    };
    let border = if dark {
        Draw2dColor::Rgba([44, 54, 72, 255])
    } else {
        Draw2dColor::Rgba([198, 208, 224, 255])
    };
    let carrier_fill = if dark {
        Draw2dColor::Rgba([14, 74, 110, 235])
    } else {
        Draw2dColor::Rgba([219, 240, 254, 245])
    };
    let carrier_stroke = if dark {
        Draw2dColor::Rgba([56, 189, 248, 255])
    } else {
        Draw2dColor::Rgba([2, 132, 199, 255])
    };
    let mod_fill = if dark {
        Draw2dColor::Rgba([62, 42, 108, 235])
    } else {
        Draw2dColor::Rgba([237, 233, 254, 245])
    };
    let mod_stroke = if dark {
        Draw2dColor::Rgba([167, 139, 250, 255])
    } else {
        Draw2dColor::Rgba([124, 58, 237, 255])
    };
    let focus_ring = if dark {
        Draw2dColor::Rgba([251, 191, 36, 255])
    } else {
        Draw2dColor::Rgba([217, 119, 6, 255])
    };
    let feedback_color = if dark {
        Draw2dColor::Rgba([251, 146, 60, 255])
    } else {
        Draw2dColor::Rgba([234, 88, 12, 255])
    };
    let text_primary = if dark {
        Draw2dColor::Rgba([236, 242, 252, 255])
    } else {
        Draw2dColor::Rgba([18, 26, 40, 255])
    };
    let text_muted = if dark {
        Draw2dColor::Rgba([158, 174, 198, 255])
    } else {
        Draw2dColor::Rgba([82, 96, 118, 255])
    };

    let mut cmds = Vec::with_capacity(48);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [6.0; 4],
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(
        Draw2dCommand::text(
            Rect::new(12.0, 6.0, (w - 24.0).max(120.0), 14.0),
            topology.display_name.to_string(),
            10.5,
            text_muted,
        )
        .with_opacity(0.92),
    );

    let bus_y = h - 14.0;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(20.0, bus_y),
        end: Vec2::new(w - 20.0, bus_y),
        color: carrier_stroke,
        width: 1.4,
        opacity: 0.65,
    });

    let master_depth = state.params.master_mod_depth.clamp(0.0, 1.0) as f32;
    for edge in topology.edges {
        let src_idx = usize::from(edge.source_op.saturating_sub(1));
        let dst_idx = usize::from(edge.target_op.saturating_sub(1));
        if src_idx >= FM4_OPERATOR_COUNT || dst_idx >= FM4_OPERATOR_COUNT {
            continue;
        }
        let src_rect = boxes[src_idx].rect;
        let dst_rect = boxes[dst_idx].rect;
        let start = Vec2::new(
            src_rect.origin.x + src_rect.size.x * 0.5,
            src_rect.origin.y + src_rect.size.y,
        );
        let end = Vec2::new(dst_rect.origin.x + dst_rect.size.x * 0.5, dst_rect.origin.y);
        let energy = (state.params.operators[src_idx].level as f32
            * state.live_activity[src_idx]
            * (0.35 + 0.65 * master_depth))
            .clamp(0.0, 1.0);
        let stroke_w = 1.3 + energy * 2.2;
        let opacity = 0.45 + energy * 0.55;
        cmds.push(Draw2dCommand::Line {
            start,
            end,
            color: mod_stroke,
            width: stroke_w,
            opacity,
        });
        let arrow = arrowhead_polyline(start, end, 5.5);
        cmds.push(Draw2dCommand::Polyline {
            points: arrow,
            color: mod_stroke,
            width: stroke_w.min(2.2),
            closed: false,
            opacity,
        });
    }

    for item in &boxes {
        if item.is_carrier {
            let start = Vec2::new(
                item.rect.origin.x + item.rect.size.x * 0.5,
                item.rect.origin.y + item.rect.size.y,
            );
            let end = Vec2::new(start.x, bus_y);
            let level = (state.params.operators[item.op_index].level as f32
                * state.live_activity[item.op_index])
                .clamp(0.15, 1.0);
            cmds.push(Draw2dCommand::Line {
                start,
                end,
                color: carrier_stroke,
                width: 1.4 + level * 1.4,
                opacity: 0.55 + level * 0.45,
            });
        }
    }

    let fb_idx = usize::from(topology.feedback_op.saturating_sub(1));
    if fb_idx < FM4_OPERATOR_COUNT {
        let r = boxes[fb_idx].rect;
        let fb = state.params.feedback.clamp(0.0, 1.0) as f32;
        let loop_r = 12.0;
        let right_x = r.origin.x + r.size.x;
        let top_y = r.origin.y + 4.0;
        let mid_y = r.origin.y + r.size.y * 0.5;
        let fb_points = vec![
            Vec2::new(right_x, mid_y + 4.0),
            Vec2::new(right_x + loop_r, mid_y + 4.0),
            Vec2::new(right_x + loop_r, top_y - 6.0),
            Vec2::new(r.origin.x + r.size.x * 0.72, top_y - 6.0),
            Vec2::new(r.origin.x + r.size.x * 0.72, r.origin.y),
        ];
        cmds.push(Draw2dCommand::Polyline {
            points: fb_points,
            color: feedback_color,
            width: 1.2 + fb * 2.0,
            closed: false,
            opacity: 0.35 + fb * 0.65,
        });
    }

    for item in &boxes {
        let is_focused = item.op_index == state.focused_operator;
        let fill = if item.is_carrier {
            carrier_fill
        } else {
            mod_fill
        };
        let stroke = if is_focused {
            focus_ring
        } else if item.is_carrier {
            carrier_stroke
        } else {
            mod_stroke
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: item.rect,
            radii: [5.0; 4],
            fill,
            stroke,
            stroke_width: if is_focused { 2.2 } else { 1.3 },
            opacity: 1.0,
        });

        let op_params = state.params.operators[item.op_index];
        let role_tag = if item.is_carrier { "载" } else { "调" };
        let label = format!(
            "算子{}({}) ×{:.1}",
            item.op_number, role_tag, op_params.ratio
        );
        cmds.push(
            Draw2dCommand::text(
                Rect::new(
                    item.rect.origin.x + 4.0,
                    item.rect.origin.y + (item.rect.size.y * 0.5 - 6.5).max(2.0),
                    (item.rect.size.x - 8.0).max(32.0),
                    13.0,
                ),
                label,
                9.5,
                text_primary,
            )
            .with_opacity(0.96),
        );
    }

    cmds
}

fn arrowhead_polyline(start: Vec2, end: Vec2, size: f32) -> Vec<Vec2> {
    let dx = end.x - start.x;
    let dy = end.y - start.y;
    let len = (dx * dx + dy * dy).sqrt().max(1e-4);
    let ux = dx / len;
    let uy = dy / len;
    let px = -uy;
    let py = ux;
    let left = Vec2::new(
        end.x - ux * size + px * (size * 0.55),
        end.y - uy * size + py * (size * 0.55),
    );
    let right = Vec2::new(
        end.x - ux * size - px * (size * 0.55),
        end.y - uy * size - py * (size * 0.55),
    );
    vec![left, end, right]
}

pub fn build_fm_topology_panel(
    state: &FmTopologyVisualizerState,
    props: FmTopologyViewProps,
    view: &mut ViewBuilder<'_>,
) {
    let canvas_w = props.canvas_size.x.max(220.0);
    let canvas_h = props.canvas_size.y.max(140.0);
    let topology = state.topology();
    let focused_idx = state.focused_operator.min(FM4_OPERATOR_COUNT - 1);
    let focused_op = state.focused_operator_params();
    let focused_is_carrier = state.params.algorithm.is_carrier(focused_idx);

    let panel_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(canvas_w + 16.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(8.0, 6.0, 8.0, 6.0))
        .gap(6.0);

    view.container(KEY_FM_TOPOLOGY_PANEL, panel_desc, |panel| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        panel.container(ui_key!("daw_synth_viz_fm_header"), header_desc, |row| {
            row.text(
                ui_key!("daw_synth_viz_fm_title"),
                COPY_FM_SECTION_TITLE,
                TextStyle::sized(13.0),
            );
            row.badge(
                ui_key!("daw_synth_viz_fm_alg_badge"),
                BadgeDesc::label(format!(
                    "{COPY_FM_LABEL_ALGORITHM}：{}",
                    topology.algorithm.as_index() + 1
                )),
            );
            row.badge(
                ui_key!("daw_synth_viz_fm_fb_badge"),
                BadgeDesc::label(format!(
                    "{COPY_FM_LABEL_FEEDBACK} {:.0}%",
                    state.params.feedback * 100.0
                )),
            );
            let reset_btn = ButtonDesc::new(Rect::ZERO, COPY_FM_RESET)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name("恢复默认调频算法拓扑");
            row.button_action(
                ui_key!("daw_synth_viz_fm_reset_btn"),
                reset_btn,
                FmTopologyAction::ResetDefaults,
            );
        });

        let selector_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(4.0);
        panel.container(
            ui_key!("daw_synth_viz_fm_alg_selector"),
            selector_desc,
            |row| {
                for &alg in all_fm_algorithms().iter().take(FM_ALGORITHM_COUNT) {
                    let idx = alg.as_index();
                    let active = alg == state.params.algorithm;
                    let label = format!("算法{}", idx + 1);
                    let btn = ButtonDesc::new(Rect::ZERO, label)
                        .with_variant(if active {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        })
                        .compact()
                        .with_accessible_name(alg.topology().display_name.to_string());
                    row.button_action(
                        ui_key!("daw_synth_viz_fm_alg_btn") ^ (idx as u64 + 1),
                        btn,
                        FmTopologyAction::SelectAlgorithm(alg),
                    );
                }
            },
        );

        let cmds =
            build_fm_topology_draw_commands(state, Vec2::new(canvas_w, canvas_h), props.theme);
        panel.canvas_draw_list(
            KEY_FM_TOPOLOGY_CANVAS,
            Some(Vec2::new(canvas_w, canvas_h)),
            cmds,
        );
        panel.declare_semantic(KEY_FM_TOPOLOGY_CANVAS, Role::Canvas, COPY_FM_ACC_CANVAS);

        let op_row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(4.0);
        panel.container(ui_key!("daw_synth_viz_fm_op_bar"), op_row_desc, |row| {
            for op_idx in 0..FM4_OPERATOR_COUNT {
                let active = op_idx == focused_idx;
                let btn = ButtonDesc::new(Rect::ZERO, format!("算子 {}", op_idx + 1))
                    .with_variant(if active {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(format!("聚焦算子 {}", op_idx + 1));
                row.button_action(
                    ui_key!("daw_synth_viz_fm_op_focus_btn") ^ (op_idx as u64 + 1),
                    btn,
                    FmTopologyAction::FocusOperator(op_idx),
                );
            }

            let role_label = if focused_is_carrier {
                COPY_FM_ROLE_CARRIER
            } else {
                COPY_FM_ROLE_MODULATOR
            };
            row.badge(
                ui_key!("daw_synth_viz_fm_focus_role"),
                BadgeDesc::label(format!(
                    "{COPY_FM_LABEL_FOCUSED_OP} {} · {role_label}",
                    focused_idx + 1
                )),
            );
            row.badge(
                ui_key!("daw_synth_viz_fm_focus_ratio"),
                BadgeDesc::label(format!("{COPY_FM_LABEL_RATIO} {:.2}", focused_op.ratio)),
            );
            row.badge(
                ui_key!("daw_synth_viz_fm_focus_detune"),
                BadgeDesc::label(format!(
                    "{COPY_FM_LABEL_DETUNE} {:+.0}",
                    focused_op.detune_cents
                )),
            );
            row.badge(
                ui_key!("daw_synth_viz_fm_focus_level"),
                BadgeDesc::label(format!(
                    "{COPY_FM_LABEL_LEVEL} {:.0}%",
                    focused_op.level * 100.0
                )),
            );
            row.badge(
                ui_key!("daw_synth_viz_fm_focus_env"),
                BadgeDesc::label(format!(
                    "{COPY_FM_LABEL_ENVELOPE} {:.0}/{:.0}/{:.0}%/{:.0}",
                    focused_op.attack_ms,
                    focused_op.decay_ms,
                    focused_op.sustain * 100.0,
                    focused_op.release_ms
                )),
            );
            row.badge(
                ui_key!("daw_synth_viz_fm_mod_depth"),
                BadgeDesc::label(format!(
                    "{COPY_FM_LABEL_MOD_DEPTH} {:.0}%",
                    state.params.master_mod_depth * 100.0
                )),
            );
            row.badge(
                ui_key!("daw_synth_viz_fm_output_bus"),
                BadgeDesc::label(format!(
                    "{COPY_FM_OUTPUT_BUS} {}",
                    state.params.algorithm.carrier_count()
                )),
            );
        });

        panel.text(
            ui_key!("daw_synth_viz_fm_hint"),
            COPY_FM_CLICK_HINT,
            TextStyle::sized(10.5),
        );
        panel.declare_semantic(KEY_FM_TOPOLOGY_PANEL, Role::Group, COPY_FM_SECTION_TITLE);
    });
}
