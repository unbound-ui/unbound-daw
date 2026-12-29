use unbound_app::ViewBuilder;
use unbound_app::prelude::{BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, ui_key};
use unbound_daw_core::id::PatchNodeId;
use unbound_daw_core::model::Track;
use unbound_daw_core::patch::{ParamValue, PatchNode};
use unbound_daw_dsp::{
    NODE_KIND_FX_COMPRESSOR, NODE_KIND_FX_PARAMETRIC_EQ, NODE_KIND_FX_REVERB,
    NODE_KIND_FX_SOFT_LIMITER, NODE_KIND_FX_STEREO_CHORUS, NODE_KIND_FX_STEREO_DELAY,
    NODE_KIND_FX_STEREO_IMAGER, NODE_KIND_FX_SVF_FILTER,
};
use unbound_ui::math::Rect;

use crate::views::layout::BottomDrawerTab;
use crate::views::mixer::MAX_MIXER_FX_SLOTS;
use crate::views::mixer::fader_math::clamp_wet_dry;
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
        NODE_KIND_FX_PARAMETRIC_EQ => "均衡",
        NODE_KIND_FX_COMPRESSOR => "压缩",
        NODE_KIND_FX_STEREO_DELAY => "延迟",
        NODE_KIND_FX_REVERB => "混响",
        NODE_KIND_FX_SVF_FILTER => "滤波",
        NODE_KIND_FX_SOFT_LIMITER => "限幅",
        NODE_KIND_FX_STEREO_CHORUS => "合唱",
        NODE_KIND_FX_STEREO_IMAGER => "声场",
        _ => "效果",
    }
}

pub fn extract_fx_node_wet_dry(node: &PatchNode) -> f32 {
    for (key, value) in &node.params {
        if matches!(key.as_str(), "mix" | "wet" | "wet_dry")
            && let ParamValue::Float(v) = value
        {
            return clamp_wet_dry(v.get() as f32);
        }
    }
    1.0
}

pub fn track_has_active_compressor(track: &Track) -> (bool, bool) {
    let mut found = false;
    let mut all_bypassed = true;
    for node in track.patch.nodes.values() {
        if node.kind.as_str() == NODE_KIND_FX_COMPRESSOR {
            found = true;
            if !node.bypass {
                all_bypassed = false;
            }
        }
    }
    (found, found && all_bypassed)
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
                    .with_accessible_name(format!(
                        "打开 {} {}",
                        track.name.as_str(),
                        slot.short_label
                    ));
                fx_row.button_action(
                    ui_key!("daw_mix_fx_open") ^ slot_seed,
                    open_btn,
                    WorkspaceAction::SetBottomDrawerTab(BottomDrawerTab::Whitebox),
                );

                let bypass_btn = ButtonDesc::toggle_button("旁路", slot.bypass)
                    .compact()
                    .with_accessible_name(format!(
                        "切换 {} {} 旁路",
                        track.name.as_str(),
                        slot.short_label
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
            .with_accessible_name(format!("复位 {} 声像", track.name.as_str()));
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
