use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle, ui_key,
};
use unbound_daw_core::id::PatchNodeId;
use unbound_daw_core::model::Track;
use unbound_daw_dsp::{
    NODE_KIND_FX_COMPRESSOR, NODE_KIND_FX_PARAMETRIC_EQ, NODE_KIND_FX_REVERB,
    NODE_KIND_FX_SOFT_LIMITER, NODE_KIND_FX_STEREO_CHORUS, NODE_KIND_FX_STEREO_DELAY,
    NODE_KIND_FX_STEREO_IMAGER, NODE_KIND_FX_SVF_FILTER,
};
use unbound_ui::math::{Rect, Vec2};

use crate::views::layout::BottomDrawerTab;
use crate::views::mixer::MAX_MIXER_FX_SLOTS;
use crate::views::mixer::copy::{
    COPY_FX_CHORUS, COPY_FX_COMPRESSOR, COPY_FX_DELAY, COPY_FX_EQ, COPY_FX_FILTER, COPY_FX_GENERIC,
    COPY_FX_IMAGER, COPY_FX_LIMITER, COPY_FX_REVERB, COPY_MIXER_BTN_BYPASS,
    COPY_MIXER_BTN_MOVE_DOWN, COPY_MIXER_BTN_MOVE_UP, COPY_MIXER_BTN_WET_DEC,
    COPY_MIXER_BTN_WET_INC, COPY_MIXER_FX_EMPTY, format_acc_fx_move, format_acc_fx_wet_dry,
    format_acc_fx_wet_step, format_acc_open_fx, format_acc_reset_pan, format_acc_toggle_fx_bypass,
    format_fx_slot_count, format_wet_dry_percent,
};
use crate::views::mixer::fader_math::{step_wet_dry_ratio, wet_dry_ratio_to_percent};
use crate::views::mixer::fx_drag::{
    FX_KNOB_SIZE_PX, FX_SLOT_ROW_GAP_PX, FX_SLOT_ROW_HEIGHT_PX, FxDragState, FxSlotAction,
    FxSlotDetail, build_fx_drag_overlay_draw_commands, build_wet_dry_knob_draw_commands,
    keyboard_move_fx_slot,
};
use crate::views::tracks::format_pan_label;
use crate::views::viewmodel::WorkspaceAction;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FxSlotSummary {
    pub node_id: PatchNodeId,
    pub short_label: &'static str,
    pub bypass: bool,
}

pub fn is_fx_node_kind(kind_id: &str) -> bool {
    matches!(
        kind_id,
        NODE_KIND_FX_PARAMETRIC_EQ
            | NODE_KIND_FX_COMPRESSOR
            | NODE_KIND_FX_STEREO_DELAY
            | NODE_KIND_FX_REVERB
            | NODE_KIND_FX_SVF_FILTER
            | NODE_KIND_FX_SOFT_LIMITER
            | NODE_KIND_FX_STEREO_CHORUS
            | NODE_KIND_FX_STEREO_IMAGER
    )
}

pub fn fx_node_short_label(kind_id: &str) -> &'static str {
    match kind_id {
        NODE_KIND_FX_PARAMETRIC_EQ => COPY_FX_EQ,
        NODE_KIND_FX_COMPRESSOR => COPY_FX_COMPRESSOR,
        NODE_KIND_FX_STEREO_DELAY => COPY_FX_DELAY,
        NODE_KIND_FX_REVERB => COPY_FX_REVERB,
        NODE_KIND_FX_SVF_FILTER => COPY_FX_FILTER,
        NODE_KIND_FX_SOFT_LIMITER => COPY_FX_LIMITER,
        NODE_KIND_FX_STEREO_CHORUS => COPY_FX_CHORUS,
        NODE_KIND_FX_STEREO_IMAGER => COPY_FX_IMAGER,
        _ => COPY_FX_GENERIC,
    }
}

pub fn collect_track_fx_slots(track: &Track) -> Vec<FxSlotSummary> {
    track
        .patch
        .nodes
        .values()
        .filter(|node| is_fx_node_kind(node.kind.as_str()))
        .take(MAX_MIXER_FX_SLOTS)
        .map(|node| FxSlotSummary {
            node_id: node.id,
            short_label: fx_node_short_label(node.kind.as_str()),
            bypass: node.bypass,
        })
        .collect()
}

pub fn format_compact_pan_label(pan: f64) -> String {
    format!("像 {}", format_pan_label(pan))
}

pub fn format_compact_send_label(gain_db: Option<f64>, enabled: bool) -> String {
    match gain_db {
        None => "送 -∞".to_string(),
        Some(_) if !enabled => "送 关".to_string(),
        Some(db) if !db.is_finite() || db <= -59.5 => "送 -∞".to_string(),
        Some(db) => format!("送 {:+.0}", db.round()),
    }
}

pub(crate) fn build_fx_slots_section(
    track: &Track,
    fx_slots: &[FxSlotSummary],
    seed: u64,
    card: &mut ViewBuilder<'_>,
) {
    if fx_slots.is_empty() {
        return;
    }
    let fx_col_desc = RawNodeDesc::container().width(Dim::percent(100.0)).gap(2.0);
    card.container(ui_key!("daw_mix_fx_box") ^ seed, fx_col_desc, |fx_col| {
        for (slot_idx, slot) in fx_slots.iter().enumerate() {
            let slot_seed = seed ^ ((slot_idx as u64 + 1) * 0x1021);
            let row_desc = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(3.0);
            fx_col.container(ui_key!("daw_mix_fx_row") ^ slot_seed, row_desc, |fx_row| {
                let open_btn = ButtonDesc::new(Rect::ZERO, slot.short_label)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(format_acc_open_fx(
                        track.name.as_str(),
                        slot.short_label,
                        slot_idx,
                    ));
                fx_row.button_action(
                    ui_key!("daw_mix_fx_open") ^ slot_seed,
                    open_btn,
                    WorkspaceAction::SetBottomDrawerTab(BottomDrawerTab::Whitebox),
                );

                let bypass_btn = ButtonDesc::toggle_button(COPY_MIXER_BTN_BYPASS, slot.bypass)
                    .compact()
                    .with_accessible_name(format_acc_toggle_fx_bypass(
                        track.name.as_str(),
                        slot.short_label,
                    ));
                fx_row.button_action(
                    ui_key!("daw_mix_fx_byp") ^ slot_seed,
                    bypass_btn,
                    WorkspaceAction::ToggleFxNodeBypass {
                        track_id: track.id,
                        node_id: slot.node_id,
                    },
                );
            });
        }
    });
}

#[expect(clippy::too_many_arguments)]
pub fn build_panorama_fx_slots_section<A>(
    track: &Track,
    slots: &[FxSlotDetail],
    active_drag: Option<&FxDragState>,
    seed: u64,
    strip_inner_width: f32,
    is_dark: bool,
    map_action: impl Fn(FxSlotAction) -> A,
    card: &mut ViewBuilder<'_>,
) where
    A: Clone + Send + Sync + 'static,
{
    let box_desc = RawNodeDesc::container().width(Dim::percent(100.0)).gap(3.0);
    card.container(ui_key!("daw_mix_pano_fx_box") ^ seed, box_desc, |fx_col| {
        fx_col.badge(
            ui_key!("daw_mix_pano_fx_hdr") ^ seed,
            BadgeDesc::label(format_fx_slot_count(slots.len(), MAX_MIXER_FX_SLOTS)),
        );

        if slots.is_empty() {
            fx_col.text(
                ui_key!("daw_mix_pano_fx_empty") ^ seed,
                COPY_MIXER_FX_EMPTY,
                TextStyle::sized(10.0),
            );
            return;
        }

        for (slot_idx, slot) in slots.iter().enumerate() {
            let slot_seed = seed ^ ((slot_idx as u64 + 1) * 0x1A2B);
            let slot_wrap = RawNodeDesc::container().width(Dim::percent(100.0)).gap(2.0);
            fx_col.container(
                ui_key!("daw_mix_pano_fx_slot") ^ slot_seed,
                slot_wrap,
                |slot_box| {
                    let top_row_desc = RawNodeDesc::container()
                        .row()
                        .width(Dim::percent(100.0))
                        .gap(3.0);
                    slot_box.container(
                        ui_key!("daw_mix_pano_fx_top") ^ slot_seed,
                        top_row_desc,
                        |top_row| {
                            let open_btn = ButtonDesc::new(
                                Rect::ZERO,
                                format!("{}.{}", slot_idx + 1, slot.short_label),
                            )
                            .with_variant(ButtonVariant::Subtle)
                            .compact()
                            .with_accessible_name(format_acc_open_fx(
                                track.name.as_str(),
                                slot.short_label,
                                slot_idx,
                            ));
                            top_row.button_action(
                                ui_key!("daw_mix_pano_fx_open") ^ slot_seed,
                                open_btn,
                                map_action(FxSlotAction::OpenEditor {
                                    track_id: track.id,
                                    node_id: slot.node_id,
                                }),
                            );

                            let bypass_btn =
                                ButtonDesc::toggle_button(COPY_MIXER_BTN_BYPASS, !slot.bypass)
                                    .compact()
                                    .with_accessible_name(format_acc_toggle_fx_bypass(
                                        track.name.as_str(),
                                        slot.short_label,
                                    ));
                            top_row.button_action(
                                ui_key!("daw_mix_pano_fx_byp") ^ slot_seed,
                                bypass_btn,
                                map_action(FxSlotAction::ToggleBypass {
                                    track_id: track.id,
                                    node_id: slot.node_id,
                                }),
                            );

                            let pct = wet_dry_ratio_to_percent(slot.wet_dry);
                            let knob_cmds = build_wet_dry_knob_draw_commands(
                                slot.wet_dry,
                                slot.bypass,
                                FX_KNOB_SIZE_PX,
                                is_dark,
                            );
                            let knob_key = ui_key!("daw_mix_pano_fx_knob") ^ slot_seed;
                            top_row.canvas_draw_list(
                                knob_key,
                                Some(Vec2::new(FX_KNOB_SIZE_PX, FX_KNOB_SIZE_PX)),
                                knob_cmds,
                            );
                            top_row.declare_semantic(
                                knob_key,
                                Role::Slider,
                                format_acc_fx_wet_dry(track.name.as_str(), slot.short_label, pct),
                            );
                        },
                    );

                    let ctrl_row_desc = RawNodeDesc::container()
                        .row()
                        .width(Dim::percent(100.0))
                        .gap(2.0);
                    slot_box.container(
                        ui_key!("daw_mix_pano_fx_ctrl") ^ slot_seed,
                        ctrl_row_desc,
                        |ctrl| {
                            let pct = wet_dry_ratio_to_percent(slot.wet_dry);
                            ctrl.badge(
                                ui_key!("daw_mix_pano_fx_wet_lbl") ^ slot_seed,
                                BadgeDesc::label(format_wet_dry_percent(pct)),
                            );

                            let dec_btn = ButtonDesc::new(Rect::ZERO, COPY_MIXER_BTN_WET_DEC)
                                .with_variant(ButtonVariant::Subtle)
                                .compact()
                                .with_accessible_name(format_acc_fx_wet_step(
                                    track.name.as_str(),
                                    slot.short_label,
                                    false,
                                ));
                            ctrl.button_action(
                                ui_key!("daw_mix_pano_fx_wet_dec") ^ slot_seed,
                                dec_btn,
                                map_action(FxSlotAction::SetWetDry {
                                    track_id: track.id,
                                    node_id: slot.node_id,
                                    wet_dry: step_wet_dry_ratio(slot.wet_dry, -1.0, false),
                                }),
                            );

                            let inc_btn = ButtonDesc::new(Rect::ZERO, COPY_MIXER_BTN_WET_INC)
                                .with_variant(ButtonVariant::Subtle)
                                .compact()
                                .with_accessible_name(format_acc_fx_wet_step(
                                    track.name.as_str(),
                                    slot.short_label,
                                    true,
                                ));
                            ctrl.button_action(
                                ui_key!("daw_mix_pano_fx_wet_inc") ^ slot_seed,
                                inc_btn,
                                map_action(FxSlotAction::SetWetDry {
                                    track_id: track.id,
                                    node_id: slot.node_id,
                                    wet_dry: step_wet_dry_ratio(slot.wet_dry, 1.0, false),
                                }),
                            );

                            if let Some(up_evt) =
                                keyboard_move_fx_slot(track.id, slots, slot_idx, -1)
                            {
                                let up_btn = ButtonDesc::new(Rect::ZERO, COPY_MIXER_BTN_MOVE_UP)
                                    .with_variant(ButtonVariant::Subtle)
                                    .compact()
                                    .with_accessible_name(format_acc_fx_move(
                                        track.name.as_str(),
                                        slot.short_label,
                                        true,
                                    ));
                                ctrl.button_action(
                                    ui_key!("daw_mix_pano_fx_up") ^ slot_seed,
                                    up_btn,
                                    map_action(FxSlotAction::Reorder(up_evt)),
                                );
                            }

                            if let Some(down_evt) =
                                keyboard_move_fx_slot(track.id, slots, slot_idx, 1)
                            {
                                let down_btn =
                                    ButtonDesc::new(Rect::ZERO, COPY_MIXER_BTN_MOVE_DOWN)
                                        .with_variant(ButtonVariant::Subtle)
                                        .compact()
                                        .with_accessible_name(format_acc_fx_move(
                                            track.name.as_str(),
                                            slot.short_label,
                                            false,
                                        ));
                                ctrl.button_action(
                                    ui_key!("daw_mix_pano_fx_down") ^ slot_seed,
                                    down_btn,
                                    map_action(FxSlotAction::Reorder(down_evt)),
                                );
                            }
                        },
                    );
                },
            );
        }

        if let Some(drag) = active_drag.filter(|d| d.track_id == track.id) {
            let list_h = ((slots.len() as f32) * (FX_SLOT_ROW_HEIGHT_PX + FX_SLOT_ROW_GAP_PX))
                .max(FX_SLOT_ROW_HEIGHT_PX);
            let overlay_w = strip_inner_width.max(80.0);
            let overlay_cmds = build_fx_drag_overlay_draw_commands(
                drag,
                Rect::new(0.0, 0.0, overlay_w, list_h),
                FX_SLOT_ROW_HEIGHT_PX,
                FX_SLOT_ROW_GAP_PX,
                is_dark,
            );
            let overlay_key = ui_key!("daw_mix_pano_fx_drag_overlay") ^ seed;
            fx_col.canvas_draw_list(
                overlay_key,
                Some(Vec2::new(overlay_w, list_h)),
                overlay_cmds,
            );
            fx_col.declare_semantic(
                overlay_key,
                Role::Canvas,
                format!("{} 效果插槽拖拽落点指示", track.name.as_str()),
            );
        }
    });
}

pub(crate) fn build_pan_send_row(track: &Track, seed: u64, card: &mut ViewBuilder<'_>) {
    let knobs_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(3.0);
    card.container(ui_key!("daw_mix_knobs") ^ seed, knobs_desc, |knobs| {
        let pan_text = format_compact_pan_label(track.pan.get());
        let pan_btn = ButtonDesc::new(Rect::ZERO, pan_text)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(format_acc_reset_pan(track.name.as_str()));
        knobs.button_action(
            ui_key!("daw_mix_pan_btn") ^ seed,
            pan_btn,
            WorkspaceAction::SetTrackPan {
                track_id: track.id,
                pan: 0.0,
            },
        );

        if let Some((&send_id, send)) = track.sends.iter().next() {
            let send_label = format_compact_send_label(Some(send.gain_db.get()), send.enabled);
            let send_btn = ButtonDesc::toggle_button(send_label, send.enabled)
                .compact()
                .with_accessible_name(format!("切换 {} 发送量", track.name.as_str()));
            knobs.button_action(
                ui_key!("daw_mix_send_btn") ^ seed,
                send_btn,
                WorkspaceAction::ToggleTrackSendEnabled {
                    track_id: track.id,
                    send_id,
                },
            );
        } else {
            knobs.badge(
                ui_key!("daw_mix_send_idle") ^ seed,
                BadgeDesc::label(format_compact_send_label(None, false)),
            );
        }
    });
}
