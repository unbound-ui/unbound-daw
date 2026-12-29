use std::collections::BTreeMap;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle, ui_key,
};
use unbound_daw_core::id::{PatchNodeId, TrackId};
use unbound_daw_core::model::Track;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::mixer::MixerWorkspaceAction;
use crate::views::mixer::copy::{
    COPY_FX_BYPASS, COPY_FX_DRAG_HINT, COPY_FX_EMPTY, COPY_FX_MOVE_DOWN, COPY_FX_MOVE_UP,
    COPY_FX_WET_DRY_LABEL, COPY_SECTION_FX, format_fx_bypass_accessible_name,
    format_fx_move_accessible_name, format_fx_slot_accessible_name, format_wet_dry_percent,
};
use crate::views::mixer::fader_math::{clamp_wet_dry, step_wet_dry, wet_dry_to_percent};
use crate::views::mixer::fx_sends::{
    extract_fx_node_wet_dry, fx_node_short_label, is_fx_node_kind,
};

pub const MAX_EXPANDED_MIXER_FX_SLOTS: usize = 8;
pub const FX_SLOT_ROW_HEIGHT_PX: f32 = 28.0;

#[derive(Debug, Clone, PartialEq)]
pub struct FxInsertSlotModel {
    pub slot_index: usize,
    pub node_id: PatchNodeId,
    pub kind_id: String,
    pub short_label: &'static str,
    pub bypass: bool,
    pub wet_dry: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FxDragState {
    pub track_id: TrackId,
    pub source_index: usize,
    pub node_id: PatchNodeId,
    pub hover_index: usize,
    pub pointer_y: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FxInsertAction {
    OpenEditor {
        track_id: TrackId,
        node_id: PatchNodeId,
    },
    ToggleBypass {
        track_id: TrackId,
        node_id: PatchNodeId,
    },
    SetWetDry {
        track_id: TrackId,
        node_id: PatchNodeId,
        wet_dry: f32,
    },
    BeginDrag {
        track_id: TrackId,
        source_index: usize,
        node_id: PatchNodeId,
    },
    UpdateDragHover {
        track_id: TrackId,
        hover_index: usize,
        pointer_y: f32,
    },
    CommitDrag {
        track_id: TrackId,
        from_index: usize,
        to_index: usize,
    },
    CancelDrag,
    Reorder {
        track_id: TrackId,
        node_id: PatchNodeId,
        from_index: usize,
        to_index: usize,
    },
    MoveUp {
        track_id: TrackId,
        node_id: PatchNodeId,
        from_index: usize,
    },
    MoveDown {
        track_id: TrackId,
        node_id: PatchNodeId,
        from_index: usize,
    },
}

pub fn collect_expanded_track_fx_slots(
    track: &Track,
    custom_order: Option<&[PatchNodeId]>,
    wet_dry_overrides: &BTreeMap<PatchNodeId, f32>,
) -> Vec<FxInsertSlotModel> {
    let mut raw_nodes: Vec<_> = track
        .patch
        .nodes
        .values()
        .filter(|node| is_fx_node_kind(node.kind.as_str()))
        .collect();

    if let Some(order) = custom_order {
        let mut ordered = Vec::with_capacity(raw_nodes.len());
        for &node_id in order {
            if let Some(pos) = raw_nodes.iter().position(|n| n.id == node_id) {
                ordered.push(raw_nodes.remove(pos));
            }
        }
        ordered.extend(raw_nodes);
        raw_nodes = ordered;
    }

    raw_nodes
        .into_iter()
        .take(MAX_EXPANDED_MIXER_FX_SLOTS)
        .enumerate()
        .map(|(slot_index, node)| {
            let wet_dry = wet_dry_overrides
                .get(&node.id)
                .copied()
                .map(clamp_wet_dry)
                .unwrap_or_else(|| extract_fx_node_wet_dry(node));
            FxInsertSlotModel {
                slot_index,
                node_id: node.id,
                kind_id: node.kind.as_str().to_string(),
                short_label: fx_node_short_label(node.kind.as_str()),
                bypass: node.bypass,
                wet_dry,
            }
        })
        .collect()
}

pub fn compute_fx_drop_index(
    pointer_y: f32,
    list_top_y: f32,
    row_height_px: f32,
    slot_count: usize,
) -> usize {
    if slot_count <= 1 || !pointer_y.is_finite() || !list_top_y.is_finite() || row_height_px <= 1.0
    {
        return 0;
    }
    let rel = (pointer_y - list_top_y).max(0.0);
    let idx = (rel / row_height_px).floor() as usize;
    idx.min(slot_count - 1)
}

pub fn apply_fx_slot_reorder<T>(slots: &mut [T], from_index: usize, to_index: usize) -> bool {
    if from_index >= slots.len() || to_index >= slots.len() || from_index == to_index {
        return false;
    }
    if from_index < to_index {
        slots[from_index..=to_index].rotate_left(1);
    } else {
        slots[to_index..=from_index].rotate_right(1);
    }
    true
}

pub fn build_wet_dry_knob_commands(
    wet_dry: f32,
    bypassed: bool,
    size: f32,
    is_dark: bool,
) -> Vec<Draw2dCommand> {
    let s = size.max(16.0);
    let val = clamp_wet_dry(wet_dry);
    let mut cmds = Vec::with_capacity(5);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, s, s),
        radii: [s * 0.5; 4],
        fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 1.0,
        opacity: if bypassed { 0.45 } else { 1.0 },
    });

    let arc_w = (s - 6.0).max(4.0) * val;
    let accent = if bypassed {
        Draw2dColor::Token(Token::OUTLINE_STRONG)
    } else if is_dark {
        Draw2dColor::Rgba([56, 189, 248, 240])
    } else {
        Draw2dColor::Rgba([2, 132, 199, 240])
    };
    if arc_w > 0.5 {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(3.0, s - 5.0, arc_w, 2.5),
            radii: [1.25; 4],
            fill: accent,
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: if bypassed { 0.45 } else { 0.95 },
        });
    }

    let angle = (-2.356_f32) + val * 4.712_f32;
    let cx = s * 0.5;
    let cy = s * 0.5;
    let r = (s * 0.36).max(3.0);
    let tip = Vec2::new(cx + angle.sin() * r, cy - angle.cos() * r);
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(cx, cy),
        end: tip,
        color: accent,
        width: 1.5,
        opacity: if bypassed { 0.5 } else { 1.0 },
    });

    cmds
}

pub fn build_fx_drag_overlay_commands(
    slot_count: usize,
    drag: &FxDragState,
    dragged_label: &str,
    width: f32,
    row_height_px: f32,
    is_dark: bool,
) -> Vec<Draw2dCommand> {
    let w = width.max(96.0);
    let row_h = row_height_px.max(18.0);
    let total_h = (slot_count.max(1) as f32) * row_h;
    let mut cmds = Vec::with_capacity(6);

    let highlight = if is_dark {
        Draw2dColor::Rgba([56, 189, 248, 255])
    } else {
        Draw2dColor::Rgba([2, 132, 199, 255])
    };
    let ghost_fill = if is_dark {
        Draw2dColor::Rgba([30, 41, 59, 210])
    } else {
        Draw2dColor::Rgba([226, 232, 240, 215])
    };

    let target_idx = drag.hover_index.min(slot_count.saturating_sub(1));
    let drop_y = (target_idx as f32 * row_h).clamp(1.0, total_h - 1.0);
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(2.0, drop_y),
        end: Vec2::new(w - 2.0, drop_y),
        color: highlight,
        width: 2.5,
        opacity: 1.0,
    });

    let ghost_y = drag.pointer_y.clamp(0.0, (total_h - row_h).max(0.0));
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(4.0, ghost_y, (w - 8.0).max(24.0), (row_h - 2.0).max(14.0)),
        radii: [4.0; 4],
        fill: ghost_fill,
        stroke: highlight,
        stroke_width: 1.25,
        opacity: 0.78,
    });
    cmds.push(
        Draw2dCommand::text(
            Rect::new(10.0, ghost_y + 4.0, (w - 20.0).max(16.0), 14.0),
            format!("{COPY_FX_DRAG_HINT}：{dragged_label}"),
            10.0,
            Draw2dColor::Token(Token::ON_SURFACE),
        )
        .with_opacity(0.92),
    );

    cmds
}

pub fn fx_slot_key(tag: &str, track_id: TrackId, node_id: PatchNodeId) -> u64 {
    let mut h = 0xCBF2_9CE4_8422_2325_u64;
    for byte in tag.as_bytes() {
        h ^= u64::from(*byte);
        h = h.wrapping_mul(0x0100_0000_01B3);
    }
    h ^ track_id.get().wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ node_id.get().wrapping_mul(0xBF58_476D_1CE4_E5B9)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn build_expanded_fx_slots_section(
    track: &Track,
    slots: &[FxInsertSlotModel],
    active_drag: Option<&FxDragState>,
    seed: u64,
    is_dark: bool,
    card: &mut ViewBuilder<'_>,
) {
    let sec_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .gap(3.0);
    card.container(ui_key!("daw_mix_exp_fx") ^ seed, sec_desc, |sec| {
        let head_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(4.0);
        sec.container(ui_key!("daw_mix_exp_fx_hdr") ^ seed, head_desc, |hdr| {
            hdr.text(
                ui_key!("daw_mix_exp_fx_title") ^ seed,
                COPY_SECTION_FX,
                TextStyle::sized(10.5),
            );
            hdr.badge(
                ui_key!("daw_mix_exp_fx_cnt") ^ seed,
                BadgeDesc::label(format!("{}/{MAX_EXPANDED_MIXER_FX_SLOTS}", slots.len())),
            );
        });

        if slots.is_empty() {
            sec.text(
                ui_key!("daw_mix_exp_fx_empty") ^ seed,
                COPY_FX_EMPTY,
                TextStyle::sized(10.0),
            );
            return;
        }

        let track_drag = active_drag.filter(|d| d.track_id == track.id);
        let slot_count = slots.len();

        for slot in slots {
            let is_drop_target = track_drag.is_some_and(|d| d.hover_index == slot.slot_index);
            let row_desc = RawNodeDesc::container()
                .column()
                .width(Dim::percent(100.0))
                .gap(2.0);
            sec.container(
                fx_slot_key("daw_mix_exp_fx_slot", track.id, slot.node_id),
                row_desc,
                |slot_box| {
                    let top_desc = RawNodeDesc::container()
                        .row()
                        .width(Dim::percent(100.0))
                        .gap(2.0);
                    slot_box.container(
                        fx_slot_key("daw_mix_exp_fx_top", track.id, slot.node_id),
                        top_desc,
                        |top| {
                            let title = if is_drop_target {
                                format!("▶ {}. {}", slot.slot_index + 1, slot.short_label)
                            } else {
                                format!("{}. {}", slot.slot_index + 1, slot.short_label)
                            };
                            top.button_action(
                                fx_slot_key("daw_mix_exp_fx_open", track.id, slot.node_id),
                                ButtonDesc::new(Rect::ZERO, title)
                                    .with_variant(if is_drop_target {
                                        ButtonVariant::Primary
                                    } else {
                                        ButtonVariant::Subtle
                                    })
                                    .compact()
                                    .with_accessible_name(format_fx_slot_accessible_name(
                                        track.name.as_str(),
                                        slot.slot_index,
                                        slot.short_label,
                                    )),
                                MixerWorkspaceAction::Fx(FxInsertAction::OpenEditor {
                                    track_id: track.id,
                                    node_id: slot.node_id,
                                }),
                            );

                            top.button_action(
                                fx_slot_key("daw_mix_exp_fx_byp", track.id, slot.node_id),
                                ButtonDesc::toggle_button(COPY_FX_BYPASS, slot.bypass)
                                    .compact()
                                    .with_accessible_name(format_fx_bypass_accessible_name(
                                        track.name.as_str(),
                                        slot.short_label,
                                    )),
                                MixerWorkspaceAction::Fx(FxInsertAction::ToggleBypass {
                                    track_id: track.id,
                                    node_id: slot.node_id,
                                }),
                            );
                        },
                    );

                    let sub_desc = RawNodeDesc::container()
                        .row()
                        .width(Dim::percent(100.0))
                        .gap(2.0);
                    slot_box.container(
                        fx_slot_key("daw_mix_exp_fx_sub", track.id, slot.node_id),
                        sub_desc,
                        |sub| {
                            let knob_key =
                                fx_slot_key("daw_mix_exp_fx_knob", track.id, slot.node_id);
                            let knob_cmds = build_wet_dry_knob_commands(
                                slot.wet_dry,
                                slot.bypass,
                                18.0,
                                is_dark,
                            );
                            sub.canvas_draw_list(knob_key, Some(Vec2::new(18.0, 18.0)), knob_cmds);
                            sub.declare_semantic(
                                knob_key,
                                Role::Slider,
                                format!(
                                    "{} {} {COPY_FX_WET_DRY_LABEL}",
                                    track.name.as_str(),
                                    slot.short_label
                                ),
                            );

                            sub.button_action(
                                fx_slot_key("daw_mix_exp_fx_wet_dec", track.id, slot.node_id),
                                ButtonDesc::new(Rect::ZERO, "−")
                                    .with_variant(ButtonVariant::Subtle)
                                    .compact(),
                                MixerWorkspaceAction::Fx(FxInsertAction::SetWetDry {
                                    track_id: track.id,
                                    node_id: slot.node_id,
                                    wet_dry: step_wet_dry(slot.wet_dry, -1.0, false),
                                }),
                            );
                            sub.badge(
                                fx_slot_key("daw_mix_exp_fx_wet_val", track.id, slot.node_id),
                                BadgeDesc::label(format_wet_dry_percent(wet_dry_to_percent(
                                    slot.wet_dry,
                                ))),
                            );
                            sub.button_action(
                                fx_slot_key("daw_mix_exp_fx_wet_inc", track.id, slot.node_id),
                                ButtonDesc::new(Rect::ZERO, "+")
                                    .with_variant(ButtonVariant::Subtle)
                                    .compact(),
                                MixerWorkspaceAction::Fx(FxInsertAction::SetWetDry {
                                    track_id: track.id,
                                    node_id: slot.node_id,
                                    wet_dry: step_wet_dry(slot.wet_dry, 1.0, false),
                                }),
                            );

                            if slot.slot_index > 0 {
                                sub.button_action(
                                    fx_slot_key("daw_mix_exp_fx_up", track.id, slot.node_id),
                                    ButtonDesc::new(Rect::ZERO, COPY_FX_MOVE_UP)
                                        .with_variant(ButtonVariant::Subtle)
                                        .compact()
                                        .with_accessible_name(format_fx_move_accessible_name(
                                            track.name.as_str(),
                                            slot.short_label,
                                            true,
                                        )),
                                    MixerWorkspaceAction::Fx(FxInsertAction::MoveUp {
                                        track_id: track.id,
                                        node_id: slot.node_id,
                                        from_index: slot.slot_index,
                                    }),
                                );
                            }
                            if slot.slot_index + 1 < slot_count {
                                sub.button_action(
                                    fx_slot_key("daw_mix_exp_fx_dn", track.id, slot.node_id),
                                    ButtonDesc::new(Rect::ZERO, COPY_FX_MOVE_DOWN)
                                        .with_variant(ButtonVariant::Subtle)
                                        .compact()
                                        .with_accessible_name(format_fx_move_accessible_name(
                                            track.name.as_str(),
                                            slot.short_label,
                                            false,
                                        )),
                                    MixerWorkspaceAction::Fx(FxInsertAction::MoveDown {
                                        track_id: track.id,
                                        node_id: slot.node_id,
                                        from_index: slot.slot_index,
                                    }),
                                );
                            }
                        },
                    );
                },
            );
        }

        if let Some(drag) = track_drag {
            let dragged_label = slots
                .iter()
                .find(|s| s.node_id == drag.node_id)
                .map(|s| s.short_label)
                .unwrap_or(COPY_SECTION_FX);
            let overlay_h = (slot_count.max(1) as f32) * FX_SLOT_ROW_HEIGHT_PX;
            let overlay_cmds = build_fx_drag_overlay_commands(
                slot_count,
                drag,
                dragged_label,
                148.0,
                FX_SLOT_ROW_HEIGHT_PX,
                is_dark,
            );
            sec.canvas_draw_list(
                ui_key!("daw_mix_exp_fx_drag_ov") ^ seed,
                Some(Vec2::new(148.0, overlay_h.min(96.0))),
                overlay_cmds,
            );
        }
    });
}
