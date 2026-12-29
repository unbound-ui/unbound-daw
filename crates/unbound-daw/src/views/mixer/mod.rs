pub mod copy;
pub mod fader_math;
pub mod fx_drag;
pub mod fx_sends;
pub mod gr_meter;
pub mod send_matrix;
pub mod strip;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, CardDesc, Dim, RawNodeDesc, Role, ScrollViewConfig, TextStyle, ui_key,
};
use unbound_daw_core::diff::DiffOverlaySnapshot;
use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::Project;
use unbound_ui::math::Vec2;
use unbound_ui::theme::Token;

use crate::views::meters::{WorkspaceTelemetry, format_dbfs, linear_to_dbfs};

pub use fader_math::{
    fader_db_to_norm, fader_db_to_y, fader_norm_to_db, fader_y_to_db, find_track_gain_diff,
    format_gain_diff_badge, send_level_to_norm, send_norm_to_db, step_fader_db, step_pan,
    step_send_db, step_wet_dry_ratio, wet_dry_drag_delta_to_ratio, wet_dry_ratio_to_percent,
};
pub use fx_drag::{
    FX_KNOB_SIZE_PX, FX_SLOT_ROW_GAP_PX, FX_SLOT_ROW_HEIGHT_PX, FxDragState, FxReorderEvent,
    FxSlotAction, FxSlotDetail, apply_fx_reorder, begin_fx_drag,
    build_fx_drag_overlay_draw_commands, build_wet_dry_knob_draw_commands,
    collect_track_fx_details, compute_fx_drop_index, compute_fx_drop_line_y, extract_fx_wet_dry,
    finish_fx_drag, keyboard_move_fx_slot, resolve_fx_reorder_target, update_fx_drag,
};
pub use fx_sends::{
    FxSlotSummary, build_panorama_fx_slots_section, collect_track_fx_slots,
    format_compact_pan_label, format_compact_send_label, fx_node_short_label, is_fx_node_kind,
};
pub use gr_meter::{
    ChannelGrTelemetry, GR_METER_ACTIVE_EPSILON_DB, GR_METER_DEEP_THRESHOLD_DB, GR_METER_MAX_DB,
    GR_METER_MIN_DB, GR_METER_SCALE_TICKS_DB, build_gr_meter_draw_commands,
    build_standalone_gr_meter_draw_commands, clamp_gr_db, detect_track_compressor_state,
    format_gr_peak_readout, format_gr_readout, gr_db_to_norm, resolve_track_gr_telemetry,
};
pub use send_matrix::{
    MAX_MIXER_SEND_SLOTS, MixerSendSlotView, SEND_BAR_HEIGHT_PX, SEND_BAR_WIDTH_PX,
    SendMatrixAction, available_send_target_buses, build_send_level_bar_draw_commands,
    build_send_matrix_section, collect_track_send_slots, next_send_tap, send_tap_fill_color,
};
pub use strip::{
    MIXER_PANORAMA_FADER_SCALE_TICKS_DB, MIXER_PANORAMA_MAX_FADER_HEIGHT_PX,
    MIXER_PANORAMA_MIN_FADER_HEIGHT_PX, MIXER_PANORAMA_STRIP_WIDTH_PX,
    MIXER_STRIP_BOTTOM_PADDING_PX, MIXER_STRIP_WIDTH_PX, MixerLayoutMode, MixerSectionVisibility,
    MixerStripGeometry, build_mixer_strip_draw_commands,
    build_mixer_strip_with_fader_draw_commands, build_mixer_strip_with_fader_draw_commands_colored,
    build_panorama_strip_canvas_draw_commands, build_panorama_track_strip,
    compute_mixer_fader_canvas_height, compute_mixer_strip_geometry, resolve_track_route_label,
};

pub const KEY_MIXER_PANEL: u64 = 0xD2B0_0001;
pub const KEY_MIXER_MASTER_CANVAS: u64 = 0xD2B0_0002;
pub const KEY_MIXER_PANORAMA_ROOT: u64 = 0xD2B0_0003;
pub const KEY_MIXER_TRACKS_SCROLL: u64 = 0xD2B0_0004;
pub const KEY_MIXER_MASTER_GR_CANVAS: u64 = 0xD2B0_0005;

pub const MIXER_FADER_MIN_DB: f64 = -60.0;
pub const MIXER_FADER_MAX_DB: f64 = 6.0;
pub const MIXER_FADER_DEFAULT_DB: f64 = 0.0;
pub const MAX_MIXER_FX_SLOTS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MixerSectionKind {
    FxInserts,
    SendMatrix,
    DynamicsRouting,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MixerPanoramaAction {
    SetLayoutMode(MixerLayoutMode),
    ToggleSection(MixerSectionKind),
    SetTrackGainDb { track_id: TrackId, gain_db: f64 },
    SetTrackPan { track_id: TrackId, pan: f64 },
    ToggleTrackMute { track_id: TrackId },
    ToggleTrackSolo { track_id: TrackId },
    ToggleTrackRecordArm { track_id: TrackId },
    SendMatrix(SendMatrixAction),
    FxSlot(FxSlotAction),
    ResetChannelGrPeak { track_id: TrackId },
    ResetMasterGrPeak,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MixerViewState {
    pub mode: MixerLayoutMode,
    pub sections: MixerSectionVisibility,
    pub channel_gr: BTreeMap<TrackId, ChannelGrTelemetry>,
    pub master_gr: ChannelGrTelemetry,
    pub active_fx_drag: Option<FxDragState>,
}

impl MixerViewState {
    pub fn panorama() -> Self {
        Self {
            mode: MixerLayoutMode::Panorama,
            sections: MixerSectionVisibility::default(),
            channel_gr: BTreeMap::new(),
            master_gr: ChannelGrTelemetry::inactive(),
            active_fx_drag: None,
        }
    }

    pub fn toggle_section(&mut self, section: MixerSectionKind) {
        match section {
            MixerSectionKind::FxInserts => {
                self.sections.show_fx_inserts = !self.sections.show_fx_inserts;
            }
            MixerSectionKind::SendMatrix => {
                self.sections.show_send_matrix = !self.sections.show_send_matrix;
            }
            MixerSectionKind::DynamicsRouting => {
                self.sections.show_dynamics_routing = !self.sections.show_dynamics_routing;
            }
        }
    }

    pub fn apply_view_action(&mut self, action: &MixerPanoramaAction) -> bool {
        match action {
            MixerPanoramaAction::SetLayoutMode(mode) => {
                self.mode = *mode;
                true
            }
            MixerPanoramaAction::ToggleSection(section) => {
                self.toggle_section(*section);
                true
            }
            MixerPanoramaAction::ResetChannelGrPeak { track_id } => {
                if let Some(gr) = self.channel_gr.get_mut(track_id) {
                    gr.reset_peak_hold();
                }
                true
            }
            MixerPanoramaAction::ResetMasterGrPeak => {
                self.master_gr.reset_peak_hold();
                true
            }
            _ => false,
        }
    }

    pub fn update_channel_gr(
        &mut self,
        track_id: TrackId,
        current_gr_db: f32,
        decay_db: f32,
        compressor_present: bool,
        compressor_bypassed: bool,
    ) {
        let entry = self.channel_gr.entry(track_id).or_insert_with(|| {
            ChannelGrTelemetry::from_sample(0.0, compressor_present, compressor_bypassed)
        });
        entry.compressor_present = compressor_present;
        entry.compressor_bypassed = compressor_bypassed;
        entry.update_peak_hold(current_gr_db, decay_db);
    }
}

pub struct MixerPanoramaProps<'a> {
    pub project: &'a Project,
    pub telemetry: &'a WorkspaceTelemetry,
    pub master_peak_l: f32,
    pub master_peak_r: f32,
    pub diff_overlay: Option<&'a DiffOverlaySnapshot>,
    pub state: &'a MixerViewState,
    pub viewport_height_px: f32,
    pub is_dark: bool,
}

pub fn build_mixer_panorama_panel(props: &MixerPanoramaProps<'_>, view: &mut ViewBuilder<'_>) {
    let root_desc = RawNodeDesc::container()
        .width(Dim::percent(100.0))
        .height(Dim::percent(100.0))
        .gap(6.0);
    view.container(KEY_MIXER_PANORAMA_ROOT, root_desc, |root| {
        let toolbar_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        let toolbar_key = ui_key!("daw_mixer_pano_toolbar");
        root.container(toolbar_key, toolbar_desc, |bar| {
            bar.text(
                ui_key!("daw_mixer_pano_title"),
                copy::COPY_MIXER_PANEL_TITLE,
                TextStyle::sized(13.0),
            );
            bar.badge(
                ui_key!("daw_mixer_pano_count"),
                BadgeDesc::label(copy::format_track_count_badge(
                    props.project.tracks.len(),
                    props.project.buses.len(),
                )),
            );

            let is_panorama = props.state.mode == MixerLayoutMode::Panorama;
            let next_mode = if is_panorama {
                MixerLayoutMode::Compact
            } else {
                MixerLayoutMode::Panorama
            };
            let mode_label = if is_panorama {
                copy::COPY_MIXER_MODE_PANORAMA
            } else {
                copy::COPY_MIXER_MODE_COMPACT
            };
            let mode_btn = ButtonDesc::toggle_button(mode_label, is_panorama)
                .compact()
                .with_accessible_name(copy::format_acc_switch_mode(is_panorama));
            bar.button_action(
                ui_key!("daw_mixer_pano_mode_btn"),
                mode_btn,
                MixerPanoramaAction::SetLayoutMode(next_mode),
            );

            let fx_btn = ButtonDesc::toggle_button(
                copy::COPY_MIXER_SECTION_FX,
                props.state.sections.show_fx_inserts,
            )
            .compact()
            .with_accessible_name(copy::format_acc_toggle_section(
                copy::COPY_MIXER_SECTION_FX,
                props.state.sections.show_fx_inserts,
            ));
            bar.button_action(
                ui_key!("daw_mixer_pano_sec_fx"),
                fx_btn,
                MixerPanoramaAction::ToggleSection(MixerSectionKind::FxInserts),
            );

            let send_btn = ButtonDesc::toggle_button(
                copy::COPY_MIXER_SECTION_SENDS,
                props.state.sections.show_send_matrix,
            )
            .compact()
            .with_accessible_name(copy::format_acc_toggle_section(
                copy::COPY_MIXER_SECTION_SENDS,
                props.state.sections.show_send_matrix,
            ));
            bar.button_action(
                ui_key!("daw_mixer_pano_sec_send"),
                send_btn,
                MixerPanoramaAction::ToggleSection(MixerSectionKind::SendMatrix),
            );

            let dyn_btn = ButtonDesc::toggle_button(
                copy::COPY_MIXER_SECTION_DYNAMICS,
                props.state.sections.show_dynamics_routing,
            )
            .compact()
            .with_accessible_name(copy::format_acc_toggle_section(
                copy::COPY_MIXER_SECTION_DYNAMICS,
                props.state.sections.show_dynamics_routing,
            ));
            bar.button_action(
                ui_key!("daw_mixer_pano_sec_dyn"),
                dyn_btn,
                MixerPanoramaAction::ToggleSection(MixerSectionKind::DynamicsRouting),
            );
        });
        root.declare_semantic(toolbar_key, Role::Group, copy::COPY_MIXER_TOOLBAR_ACC);

        let body_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .flex_grow(1.0)
            .gap(8.0);
        root.container(KEY_MIXER_PANEL, body_desc, |body| {
            let scroll_cfg = ScrollViewConfig {
                desc: Some(
                    RawNodeDesc::container()
                        .row()
                        .flex_grow(1.0)
                        .height(Dim::percent(100.0))
                        .gap(8.0),
                ),
                ..ScrollViewConfig::horizontal()
            };
            body.scroll_view(KEY_MIXER_TRACKS_SCROLL, scroll_cfg, |tracks_row| {
                for (idx, track) in props.project.tracks.values().enumerate() {
                    let meter = props.telemetry.track_meter(track.id.get());
                    let gain_diff = props
                        .diff_overlay
                        .and_then(|d| find_track_gain_diff(d, track.id));
                    let gr = resolve_track_gr_telemetry(
                        track,
                        props.state.channel_gr.get(&track.id).copied(),
                    );
                    strip::build_panorama_track_strip(
                        track,
                        &props.project.buses,
                        idx,
                        meter,
                        gr,
                        gain_diff,
                        props.state.mode,
                        props.state.sections,
                        props.state.active_fx_drag.as_ref(),
                        props.viewport_height_px,
                        props.is_dark,
                        tracks_row,
                    );
                }
            });
            body.declare_semantic(
                KEY_MIXER_TRACKS_SCROLL,
                Role::Group,
                copy::COPY_MIXER_TRACKS_SCROLL_ACC,
            );

            let master_w = if props.state.mode == MixerLayoutMode::Panorama {
                148.0
            } else {
                124.0
            };
            let master_meter_h = if props.state.mode == MixerLayoutMode::Panorama {
                172.0
            } else {
                108.0
            };
            let master_desc = RawNodeDesc::container()
                .width(Dim::px(master_w))
                .height(Dim::percent(100.0))
                .gap(4.0);
            body.container(ui_key!("daw_mixer_master_col"), master_desc, |col| {
                col.card(
                    ui_key!("daw_mixer_master_card"),
                    CardDesc::default(),
                    |card| {
                        card.text(
                            ui_key!("daw_mixer_master_label"),
                            copy::COPY_MIXER_MASTER_BUS,
                            TextStyle::sized(12.5),
                        );
                        let meter_w = (master_w - 28.0).max(84.0);
                        let cmds = build_mixer_strip_draw_commands(
                            props.master_peak_l,
                            props.master_peak_r,
                            Token::PRIMARY,
                            meter_w,
                            master_meter_h,
                        );
                        card.canvas_draw_list(
                            KEY_MIXER_MASTER_CANVAS,
                            Some(Vec2::new(meter_w, master_meter_h)),
                            cmds,
                        );
                        card.declare_semantic(
                            KEY_MIXER_MASTER_CANVAS,
                            Role::Meter,
                            copy::COPY_MIXER_MASTER_METER_ACC,
                        );
                        let peak_db = linear_to_dbfs(props.master_peak_l.max(props.master_peak_r));
                        card.badge(
                            ui_key!("daw_mixer_master_db"),
                            BadgeDesc::label(format_dbfs(peak_db)),
                        );

                        let master_gr_cmds = build_standalone_gr_meter_draw_commands(
                            props.state.master_gr,
                            meter_w,
                            44.0,
                            props.is_dark,
                        );
                        card.canvas_draw_list(
                            KEY_MIXER_MASTER_GR_CANVAS,
                            Some(Vec2::new(meter_w, 44.0)),
                            master_gr_cmds,
                        );
                        card.declare_semantic(
                            KEY_MIXER_MASTER_GR_CANVAS,
                            Role::Meter,
                            copy::COPY_MIXER_MASTER_GR_ACC,
                        );
                    },
                );
            });
        });
    });
}

pub fn build_mixer_panel(
    project: &Project,
    telemetry: &WorkspaceTelemetry,
    master_peak_l: f32,
    master_peak_r: f32,
    view: &mut ViewBuilder<'_>,
) {
    build_mixer_panel_with_theme(
        project,
        telemetry,
        master_peak_l,
        master_peak_r,
        None,
        true,
        view,
    );
}

pub fn build_mixer_panel_with_diff(
    project: &Project,
    telemetry: &WorkspaceTelemetry,
    master_peak_l: f32,
    master_peak_r: f32,
    diff_overlay: Option<&DiffOverlaySnapshot>,
    view: &mut ViewBuilder<'_>,
) {
    build_mixer_panel_with_theme(
        project,
        telemetry,
        master_peak_l,
        master_peak_r,
        diff_overlay,
        true,
        view,
    );
}

pub fn build_mixer_panel_with_theme(
    project: &Project,
    telemetry: &WorkspaceTelemetry,
    master_peak_l: f32,
    master_peak_r: f32,
    diff_overlay: Option<&DiffOverlaySnapshot>,
    is_dark: bool,
    view: &mut ViewBuilder<'_>,
) {
    let panel_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .height(Dim::percent(100.0))
        .gap(8.0);
    view.container(KEY_MIXER_PANEL, panel_desc, |row| {
        let scroll_cfg = ScrollViewConfig {
            desc: Some(
                RawNodeDesc::container()
                    .row()
                    .flex_grow(1.0)
                    .height(Dim::percent(100.0))
                    .gap(8.0),
            ),
            ..ScrollViewConfig::horizontal()
        };
        row.scroll_view(KEY_MIXER_TRACKS_SCROLL, scroll_cfg, |tracks_row| {
            for (idx, track) in project.tracks.values().enumerate() {
                let meter = telemetry.track_meter(track.id.get());
                let gain_diff = diff_overlay.and_then(|d| find_track_gain_diff(d, track.id));
                strip::build_track_mixer_strip(track, idx, meter, gain_diff, is_dark, tracks_row);
            }
        });

        let master_desc = RawNodeDesc::container()
            .width(Dim::px(124.0))
            .height(Dim::percent(100.0))
            .gap(4.0);
        row.container(ui_key!("daw_mixer_master_col"), master_desc, |col| {
            col.card(
                ui_key!("daw_mixer_master_card"),
                CardDesc::default(),
                |card| {
                    card.text(
                        ui_key!("daw_mixer_master_label"),
                        copy::COPY_MIXER_MASTER_BUS,
                        TextStyle::sized(12.0),
                    );
                    let cmds = build_mixer_strip_draw_commands(
                        master_peak_l,
                        master_peak_r,
                        Token::PRIMARY,
                        84.0,
                        108.0,
                    );
                    card.canvas_draw_list(
                        KEY_MIXER_MASTER_CANVAS,
                        Some(Vec2::new(84.0, 108.0)),
                        cmds,
                    );
                    card.declare_semantic(
                        KEY_MIXER_MASTER_CANVAS,
                        Role::Meter,
                        copy::COPY_MIXER_MASTER_METER_ACC,
                    );
                    let peak_db = linear_to_dbfs(master_peak_l.max(master_peak_r));
                    card.badge(
                        ui_key!("daw_mixer_master_db"),
                        BadgeDesc::label(format_dbfs(peak_db)),
                    );
                },
            );
        });
    });
}
