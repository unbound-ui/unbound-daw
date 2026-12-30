use std::f32::consts::PI;

use unbound_daw_core::id::{PatchNodeId, TrackId};
use unbound_daw_core::model::Track;
use unbound_daw_core::patch::{ParamValue, PatchNode};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::mixer::MAX_MIXER_FX_SLOTS;
use crate::views::mixer::fader_math::wet_dry_ratio_to_percent;
use crate::views::mixer::fx_sends::{fx_node_short_label, is_fx_node_kind};
use crate::views::studio_theme::ssot::{DawThemeId, tokens_for};

pub const FX_SLOT_ROW_HEIGHT_PX: f32 = 28.0;
pub const FX_SLOT_ROW_GAP_PX: f32 = 3.0;
pub const FX_KNOB_SIZE_PX: f32 = 22.0;

#[derive(Debug, Clone, PartialEq)]
pub struct FxSlotDetail {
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
    pub source_node_id: PatchNodeId,
    pub source_label: &'static str,
    pub pointer_y: f32,
    pub drop_index: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FxReorderEvent {
    pub track_id: TrackId,
    pub node_id: PatchNodeId,
    pub from_index: usize,
    pub to_index: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FxSlotAction {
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
    Reorder(FxReorderEvent),
}

pub fn extract_fx_wet_dry(node: &PatchNode) -> f32 {
    for (key, value) in &node.params {
        let key_str = key.as_str();
        if matches!(key_str, "dry_wet" | "mix" | "wet" | "wet_dry") {
            match value {
                ParamValue::Float(v) => {
                    let raw = v.get() as f32;
                    if raw.is_finite() {
                        if raw > 1.0 && raw <= 100.0 {
                            return (raw / 100.0).clamp(0.0, 1.0);
                        }
                        return raw.clamp(0.0, 1.0);
                    }
                }
                ParamValue::Int(v) => {
                    if *v >= 0 && *v <= 100 {
                        return (*v as f32 / 100.0).clamp(0.0, 1.0);
                    }
                }
                ParamValue::Bool(_) | ParamValue::Enum(_) => {}
            }
        }
    }
    1.0
}

pub fn collect_track_fx_details(track: &Track) -> Vec<FxSlotDetail> {
    track
        .patch
        .nodes
        .values()
        .filter(|node| is_fx_node_kind(node.kind.as_str()))
        .take(MAX_MIXER_FX_SLOTS)
        .enumerate()
        .map(|(slot_index, node)| FxSlotDetail {
            slot_index,
            node_id: node.id,
            kind_id: node.kind.as_str().to_string(),
            short_label: fx_node_short_label(node.kind.as_str()),
            bypass: node.bypass,
            wet_dry: extract_fx_wet_dry(node),
        })
        .collect()
}

pub fn compute_fx_drop_index(
    pointer_y: f32,
    list_top_y: f32,
    row_height: f32,
    row_gap: f32,
    slot_count: usize,
) -> usize {
    if slot_count == 0 || !pointer_y.is_finite() || !list_top_y.is_finite() {
        return 0;
    }
    let pitch = (row_height.max(8.0) + row_gap.max(0.0)).max(8.0);
    let rel_y = pointer_y - list_top_y;
    if rel_y <= 0.0 {
        return 0;
    }
    let raw = ((rel_y + pitch * 0.5) / pitch).floor() as usize;
    raw.min(slot_count)
}

pub fn compute_fx_drop_line_y(
    drop_index: usize,
    list_top_y: f32,
    row_height: f32,
    row_gap: f32,
) -> f32 {
    let pitch = (row_height.max(8.0) + row_gap.max(0.0)).max(8.0);
    if drop_index == 0 {
        list_top_y
    } else {
        list_top_y + (drop_index as f32) * pitch - row_gap.max(0.0) * 0.5
    }
}

pub fn resolve_fx_reorder_target(
    from_index: usize,
    drop_index: usize,
    slot_count: usize,
) -> Option<usize> {
    if slot_count < 2 || from_index >= slot_count {
        return None;
    }
    let clamped_drop = drop_index.min(slot_count);
    if clamped_drop == from_index || clamped_drop == from_index + 1 {
        return None;
    }
    let target = if clamped_drop > from_index {
        clamped_drop - 1
    } else {
        clamped_drop
    };
    if target < slot_count && target != from_index {
        Some(target)
    } else {
        None
    }
}

pub fn begin_fx_drag(
    track_id: TrackId,
    slots: &[FxSlotDetail],
    source_index: usize,
    pointer_y: f32,
) -> Option<FxDragState> {
    let slot = slots.get(source_index)?;
    Some(FxDragState {
        track_id,
        source_index,
        source_node_id: slot.node_id,
        source_label: slot.short_label,
        pointer_y,
        drop_index: source_index,
    })
}

pub fn update_fx_drag(
    drag: &mut FxDragState,
    pointer_y: f32,
    list_top_y: f32,
    row_height: f32,
    row_gap: f32,
    slot_count: usize,
) {
    drag.pointer_y = pointer_y;
    drag.drop_index = compute_fx_drop_index(pointer_y, list_top_y, row_height, row_gap, slot_count);
}

pub fn finish_fx_drag(drag: FxDragState, slot_count: usize) -> Option<FxReorderEvent> {
    let to_index = resolve_fx_reorder_target(drag.source_index, drag.drop_index, slot_count)?;
    Some(FxReorderEvent {
        track_id: drag.track_id,
        node_id: drag.source_node_id,
        from_index: drag.source_index,
        to_index,
    })
}

pub fn apply_fx_reorder<T>(items: &mut Vec<T>, from_index: usize, to_index: usize) -> bool {
    if from_index >= items.len() || to_index >= items.len() || from_index == to_index {
        return false;
    }
    let item = items.remove(from_index);
    items.insert(to_index, item);
    true
}

pub fn keyboard_move_fx_slot(
    track_id: TrackId,
    slots: &[FxSlotDetail],
    from_index: usize,
    delta: isize,
) -> Option<FxReorderEvent> {
    if delta == 0 || from_index >= slots.len() {
        return None;
    }
    let target = from_index.checked_add_signed(delta)?;
    if target >= slots.len() || target == from_index {
        return None;
    }
    Some(FxReorderEvent {
        track_id,
        node_id: slots[from_index].node_id,
        from_index,
        to_index: target,
    })
}

pub fn build_wet_dry_knob_draw_commands(
    wet_dry: f32,
    bypassed: bool,
    size_px: f32,
    is_dark: bool,
) -> Vec<Draw2dCommand> {
    let size = size_px.max(16.0);
    let radius = (size * 0.5 - 2.0).max(5.0);
    let center = Vec2::new(size * 0.5, size * 0.5);
    let ratio = if wet_dry.is_finite() {
        wet_dry.clamp(0.0, 1.0)
    } else {
        1.0
    };

    let mut cmds = Vec::with_capacity(8);
    cmds.push(Draw2dCommand::Circle {
        center,
        radius,
        fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 1.0,
        opacity: if bypassed { 0.48 } else { 1.0 },
    });

    let start_deg: f32 = 135.0;
    let sweep_deg: f32 = 270.0;
    let segments: usize = 16;
    let arc_r = (radius - 1.5).max(3.0);

    let bg_pts: Vec<Vec2> = (0..=segments)
        .map(|i| {
            let t = i as f32 / segments as f32;
            let rad = (start_deg + sweep_deg * t) * PI / 180.0;
            Vec2::new(center.x + arc_r * rad.cos(), center.y + arc_r * rad.sin())
        })
        .collect();
    cmds.push(Draw2dCommand::Polyline {
        points: bg_pts,
        color: Draw2dColor::Token(Token::OUTLINE),
        width: 1.8,
        closed: false,
        opacity: if bypassed { 0.25 } else { 0.55 },
    });

    let active_steps = ((ratio * segments as f32).round() as usize).max(1);
    if ratio > 0.005 {
        let active_pts: Vec<Vec2> = (0..=active_steps)
            .map(|i| {
                let t = (i as f32 / active_steps as f32) * ratio;
                let rad = (start_deg + sweep_deg * t) * PI / 180.0;
                Vec2::new(center.x + arc_r * rad.cos(), center.y + arc_r * rad.sin())
            })
            .collect();
        let tokens = tokens_for(if is_dark {
            DawThemeId::Dark
        } else {
            DawThemeId::Light
        });
        let active_color = if bypassed {
            Draw2dColor::Token(Token::OUTLINE_STRONG)
        } else {
            tokens.accent.primary.to_draw2d()
        };
        cmds.push(Draw2dCommand::Polyline {
            points: active_pts,
            color: active_color,
            width: 2.2,
            closed: false,
            opacity: if bypassed { 0.45 } else { 0.96 },
        });
    }

    let pointer_rad = (start_deg + sweep_deg * ratio) * PI / 180.0;
    let tip = Vec2::new(
        center.x + (arc_r - 0.5) * pointer_rad.cos(),
        center.y + (arc_r - 0.5) * pointer_rad.sin(),
    );
    cmds.push(Draw2dCommand::Line {
        start: center,
        end: tip,
        color: Draw2dColor::Token(Token::ON_SURFACE),
        width: 1.4,
        opacity: if bypassed { 0.45 } else { 0.95 },
    });

    if size >= 30.0 {
        let pct = wet_dry_ratio_to_percent(ratio);
        cmds.push(
            Draw2dCommand::text(
                Rect::new(0.0, size - 11.0, size, 11.0),
                format!("{pct}%"),
                8.5,
                Draw2dColor::Token(Token::ON_SURFACE),
            )
            .with_opacity(if bypassed { 0.45 } else { 0.85 }),
        );
    }

    cmds
}

pub fn build_fx_drag_overlay_draw_commands(
    drag: &FxDragState,
    list_rect: Rect,
    row_height: f32,
    row_gap: f32,
    is_dark: bool,
) -> Vec<Draw2dCommand> {
    let mut cmds = Vec::with_capacity(8);
    let line_y = compute_fx_drop_line_y(drag.drop_index, list_rect.origin.y, row_height, row_gap)
        .clamp(list_rect.origin.y, list_rect.origin.y + list_rect.size.y);
    let tokens = tokens_for(if is_dark {
        DawThemeId::Dark
    } else {
        DawThemeId::Light
    });
    let highlight = tokens.accent.hover.to_draw2d();

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(list_rect.origin.x + 2.0, line_y),
        end: Vec2::new(list_rect.origin.x + list_rect.size.x - 2.0, line_y),
        color: highlight,
        width: 2.5,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(list_rect.origin.x + 3.0, line_y),
        radius: 3.0,
        fill: highlight,
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(list_rect.origin.x + list_rect.size.x - 3.0, line_y),
        radius: 3.0,
        fill: highlight,
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let ghost_h = row_height.max(18.0);
    let ghost_y = (drag.pointer_y - ghost_h * 0.5).clamp(
        list_rect.origin.y - ghost_h * 0.25,
        list_rect.origin.y + list_rect.size.y - ghost_h * 0.5,
    );
    let ghost_rect = Rect::new(
        list_rect.origin.x + 4.0,
        ghost_y,
        (list_rect.size.x - 8.0).max(24.0),
        ghost_h,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: ghost_rect,
        radii: [4.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE),
        stroke: highlight,
        stroke_width: 1.5,
        opacity: 0.72,
    });
    cmds.push(
        Draw2dCommand::text(
            Rect::new(
                ghost_rect.origin.x + 6.0,
                ghost_rect.origin.y + (ghost_rect.size.y - 12.0) * 0.5,
                (ghost_rect.size.x - 12.0).max(16.0),
                12.0,
            ),
            drag.source_label.to_string(),
            10.5,
            Draw2dColor::Token(Token::ON_SURFACE),
        )
        .with_opacity(0.92),
    );

    cmds
}
