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

use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, CardDesc, Dim, RawNodeDesc, Role, TextStyle, ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_core::diff::DiffOverlaySnapshot;
use unbound_daw_core::id::{PatchNodeId, TrackId};
use unbound_daw_core::model::Project;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::{ThemeKind, Token};

use crate::views::meters::{WorkspaceTelemetry, format_dbfs, linear_to_dbfs};
use crate::views::tracks::is_dark_theme;

pub use copy::UI_COPY_CATALOG;
pub use fader_math::{
    clamp_wet_dry, fader_db_to_norm, fader_norm_to_db, find_track_gain_diff,
    format_gain_diff_badge, send_drag_delta_to_db, step_fader_db, step_pan, step_send_db,
    step_wet_dry, wet_dry_to_percent,
};
pub use fx_drag::{
    FX_SLOT_ROW_HEIGHT_PX, FxDragState, FxInsertAction, FxInsertSlotModel,
    MAX_EXPANDED_MIXER_FX_SLOTS, apply_fx_slot_reorder, build_fx_drag_overlay_commands,
    build_wet_dry_knob_commands, collect_expanded_track_fx_slots, compute_fx_drop_index,
    fx_slot_key,
};
pub use fx_sends::{
    FxSlotSummary, collect_track_fx_slots, extract_fx_node_wet_dry, format_compact_pan_label,
    format_compact_send_label, fx_node_short_label, is_fx_node_kind, track_has_active_compressor,
};
pub use gr_meter::{
    ChannelGrTelemetry, GR_METER_MAX_DB, GR_METER_MIN_DB, GR_PEAK_HOLD_DECAY_DB_PER_SEC,
    GR_PEAK_HOLD_TIME_SECS, GrPeakHoldState, MixerGrTelemetryMap, build_gr_meter_draw_commands,
    gr_amber_fill_color, gr_db_to_norm, gr_idle_track_color, push_gr_meter_bar_commands,
    sanitize_gr_db,
};
pub use send_matrix::{
    MAX_MIXER_SEND_SLOTS, SendMatrixAction, SendMatrixSlotModel, build_send_level_bar_commands,
    collect_track_send_slots, next_available_send_bus, resolve_bus_name, send_slot_key,
    send_tap_accent_color, toggle_send_tap,
};
pub use strip::{
    MIXER_EXPANDED_FADER_HEIGHT_PX, MIXER_EXPANDED_STRIP_WIDTH_PX, MIXER_STRIP_BOTTOM_PADDING_PX,
    MIXER_STRIP_WIDTH_PX, MixerSectionVisibility, MixerViewMode,
    build_expanded_fader_meter_gr_commands, build_mixer_strip_draw_commands,
    build_mixer_strip_with_fader_draw_commands, build_mixer_strip_with_fader_draw_commands_colored,
    compute_mixer_fader_canvas_height, resolve_output_target_label, track_strip_key,
};

pub const KEY_MIXER_PANEL: u64 = 0xD2B0_0001;
pub const KEY_MIXER_MASTER_CANVAS: u64 = 0xD2B0_0002;
pub const KEY_MIXER_WORKSPACE_ROOT: u64 = 0xD2B0_0100;
pub const KEY_MIXER_TOOLBAR: u64 = 0xD2B0_0101;
pub const KEY_MIXER_MODE_COMPACT_BTN: u64 = 0xD2B0_0102;
pub const KEY_MIXER_MODE_EXPANDED_BTN: u64 = 0xD2B0_0103;
pub const KEY_MIXER_TOGGLE_FX_BTN: u64 = 0xD2B0_0104;
pub const KEY_MIXER_TOGGLE_SENDS_BTN: u64 = 0xD2B0_0105;
pub const KEY_MIXER_TOGGLE_DYNAMICS_BTN: u64 = 0xD2B0_0106;
pub const KEY_MIXER_SCROLL_LEFT_BTN: u64 = 0xD2B0_0107;
pub const KEY_MIXER_SCROLL_RIGHT_BTN: u64 = 0xD2B0_0108;
pub const KEY_MIXER_TRACKS_VIEWPORT: u64 = 0xD2B0_0109;
pub const KEY_MIXER_MASTER_PINNED_COL: u64 = 0xD2B0_010A;

pub const MIXER_FADER_MIN_DB: f64 = -60.0;
pub const MIXER_FADER_MAX_DB: f64 = 6.0;
pub const MIXER_FADER_DEFAULT_DB: f64 = 0.0;
pub const MAX_MIXER_FX_SLOTS: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MixerViewportMetrics {
    pub width_logical: f32,
    pub height_logical: f32,
    pub scale_factor: f32,
    pub compact_viewport: bool,
    pub visible_strip_capacity: usize,
    pub expanded_fader_height_px: f32,
}

impl MixerViewportMetrics {
    pub fn from_viewport(
        width_logical: f32,
        height_logical: f32,
        scale_factor: f32,
        mode: MixerViewMode,
    ) -> Self {
        let w = width_logical.max(640.0);
        let h = height_logical.max(320.0);
        let compact_viewport = w < 1080.0 || h < 640.0;
        let master_reserved = 144.0;
        let strip_step = match mode {
            MixerViewMode::Compact => MIXER_STRIP_WIDTH_PX + 8.0,
            MixerViewMode::Expanded => MIXER_EXPANDED_STRIP_WIDTH_PX + 8.0,
        };
        let avail_w = (w - master_reserved - 24.0).max(strip_step);
        let visible_strip_capacity = ((avail_w / strip_step).floor() as usize).max(1);
        let expanded_fader_height_px = if compact_viewport {
            118.0
        } else {
            MIXER_EXPANDED_FADER_HEIGHT_PX
        };
        Self {
            width_logical: w,
            height_logical: h,
            scale_factor: scale_factor.max(1.0),
            compact_viewport,
            visible_strip_capacity,
            expanded_fader_height_px,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum MixerWorkspaceAction {
    SetViewMode(MixerViewMode),
    ToggleFxSection,
    ToggleSendMatrixSection,
    ToggleDynamicsSection,
    ScrollTracksHorizontal(f32),
    ResetTrackGainDb { track_id: TrackId },
    SetTrackGainDb { track_id: TrackId, gain_db: f64 },
    SetTrackPan { track_id: TrackId, pan: f64 },
    ToggleTrackMute { track_id: TrackId },
    ToggleTrackSolo { track_id: TrackId },
    ToggleTrackRecordArm { track_id: TrackId },
    Send(SendMatrixAction),
    Fx(FxInsertAction),
}

#[derive(Debug, Clone, PartialEq)]
pub struct MixerViewState {
    pub mode: MixerViewMode,
    pub sections: MixerSectionVisibility,
    pub theme: ThemeKind,
    pub horizontal_scroll_px: f32,
    pub gr_telemetry: MixerGrTelemetryMap,
    pub fx_drag: Option<FxDragState>,
    pub fx_slot_orders: BTreeMap<TrackId, Vec<PatchNodeId>>,
    pub fx_wet_dry_overrides: BTreeMap<PatchNodeId, f32>,
    pub status_message: String,
}

impl Default for MixerViewState {
    fn default() -> Self {
        Self {
            mode: MixerViewMode::Expanded,
            sections: MixerSectionVisibility::default(),
            theme: ThemeKind::Dark,
            horizontal_scroll_px: 0.0,
            gr_telemetry: MixerGrTelemetryMap::default(),
            fx_drag: None,
            fx_slot_orders: BTreeMap::new(),
            fx_wet_dry_overrides: BTreeMap::new(),
            status_message: copy::COPY_STATUS_READY.to_string(),
        }
    }
}

impl MixerViewState {
    pub fn strip_step_px(&self) -> f32 {
        match self.mode {
            MixerViewMode::Compact => MIXER_STRIP_WIDTH_PX + 8.0,
            MixerViewMode::Expanded => MIXER_EXPANDED_STRIP_WIDTH_PX + 8.0,
        }
    }

    pub fn max_scroll_px(&self, track_count: usize, metrics: MixerViewportMetrics) -> f32 {
        let overflow = track_count.saturating_sub(metrics.visible_strip_capacity);
        overflow as f32 * self.strip_step_px()
    }

    pub fn first_visible_track_index(&self, track_count: usize) -> usize {
        if track_count == 0 {
            return 0;
        }
        let step = self.strip_step_px().max(1.0);
        let idx = (self.horizontal_scroll_px.max(0.0) / step).floor() as usize;
        idx.min(track_count.saturating_sub(1))
    }

    pub fn apply_action(
        &mut self,
        action: &MixerWorkspaceAction,
        project: &Project,
        metrics: MixerViewportMetrics,
    ) -> bool {
        match action {
            MixerWorkspaceAction::SetViewMode(mode) => {
                if self.mode == *mode {
                    return false;
                }
                self.mode = *mode;
                self.horizontal_scroll_px = 0.0;
                true
            }
            MixerWorkspaceAction::ToggleFxSection => {
                self.sections.fx_inserts = !self.sections.fx_inserts;
                true
            }
            MixerWorkspaceAction::ToggleSendMatrixSection => {
                self.sections.send_matrix = !self.sections.send_matrix;
                true
            }
            MixerWorkspaceAction::ToggleDynamicsSection => {
                self.sections.dynamics_routing = !self.sections.dynamics_routing;
                true
            }
            MixerWorkspaceAction::ScrollTracksHorizontal(delta_px) => {
                if !delta_px.is_finite() {
                    return false;
                }
                let max_scroll = self.max_scroll_px(project.tracks.len(), metrics);
                let next = (self.horizontal_scroll_px + *delta_px).clamp(0.0, max_scroll);
                if (next - self.horizontal_scroll_px).abs() < 0.01 {
                    return false;
                }
                self.horizontal_scroll_px = next;
                true
            }
            MixerWorkspaceAction::Fx(fx_action) => self.apply_fx_action(fx_action, project),
            MixerWorkspaceAction::ResetTrackGainDb { .. }
            | MixerWorkspaceAction::SetTrackGainDb { .. }
            | MixerWorkspaceAction::SetTrackPan { .. }
            | MixerWorkspaceAction::ToggleTrackMute { .. }
            | MixerWorkspaceAction::ToggleTrackSolo { .. }
            | MixerWorkspaceAction::ToggleTrackRecordArm { .. }
            | MixerWorkspaceAction::Send(_) => false,
        }
    }

    fn apply_fx_action(&mut self, action: &FxInsertAction, project: &Project) -> bool {
        match action {
            FxInsertAction::SetWetDry {
                node_id, wet_dry, ..
            } => {
                self.fx_wet_dry_overrides
                    .insert(*node_id, clamp_wet_dry(*wet_dry));
                true
            }
            FxInsertAction::BeginDrag {
                track_id,
                source_index,
                node_id,
            } => {
                self.fx_drag = Some(FxDragState {
                    track_id: *track_id,
                    source_index: *source_index,
                    node_id: *node_id,
                    hover_index: *source_index,
                    pointer_y: (*source_index as f32) * FX_SLOT_ROW_HEIGHT_PX,
                });
                true
            }
            FxInsertAction::UpdateDragHover {
                track_id,
                hover_index,
                pointer_y,
            } => {
                if let Some(drag) = self.fx_drag.as_mut()
                    && drag.track_id == *track_id
                {
                    drag.hover_index = *hover_index;
                    drag.pointer_y = *pointer_y;
                    return true;
                }
                false
            }
            FxInsertAction::CommitDrag {
                track_id,
                from_index,
                to_index,
            } => {
                self.fx_drag = None;
                self.reorder_track_fx_slots(project, *track_id, *from_index, *to_index)
            }
            FxInsertAction::CancelDrag => self.fx_drag.take().is_some(),
            FxInsertAction::Reorder {
                track_id,
                from_index,
                to_index,
                ..
            } => self.reorder_track_fx_slots(project, *track_id, *from_index, *to_index),
            FxInsertAction::MoveUp {
                track_id,
                from_index,
                ..
            } => {
                if *from_index == 0 {
                    return false;
                }
                self.reorder_track_fx_slots(project, *track_id, *from_index, from_index - 1)
            }
            FxInsertAction::MoveDown {
                track_id,
                from_index,
                ..
            } => self.reorder_track_fx_slots(project, *track_id, *from_index, from_index + 1),
            FxInsertAction::OpenEditor { .. } | FxInsertAction::ToggleBypass { .. } => false,
        }
    }

    fn reorder_track_fx_slots(
        &mut self,
        project: &Project,
        track_id: TrackId,
        from_index: usize,
        to_index: usize,
    ) -> bool {
        let Some(track) = project.tracks.get(&track_id) else {
            return false;
        };
        let current_order = self.fx_slot_orders.get(&track_id).map(Vec::as_slice);
        let mut ids: Vec<PatchNodeId> =
            collect_expanded_track_fx_slots(track, current_order, &self.fx_wet_dry_overrides)
                .into_iter()
                .map(|slot| slot.node_id)
                .collect();
        if !apply_fx_slot_reorder(&mut ids, from_index, to_index) {
            return false;
        }
        self.fx_slot_orders.insert(track_id, ids);
        true
    }
}

#[allow(clippy::too_many_arguments)]
pub fn build_mixer_workspace_view(
    project: &Project,
    telemetry: &WorkspaceTelemetry,
    master_peak_l: f32,
    master_peak_r: f32,
    diff_overlay: Option<&DiffOverlaySnapshot>,
    state: &MixerViewState,
    metrics: MixerViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let is_dark = is_dark_theme(state.theme);
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.width_logical))
        .height(Dim::px(metrics.height_logical))
        .padding(Edges::all(if metrics.compact_viewport {
            6.0
        } else {
            10.0
        }))
        .gap(8.0)
        .fill(Token::SURFACE_SUNKEN.raw());

    view.container(KEY_MIXER_WORKSPACE_ROOT, root_desc, |root| {
        build_mixer_toolbar(project, state, metrics, root);

        let body_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .flex_grow(1.0)
            .gap(8.0);
        root.container(KEY_MIXER_PANEL, body_desc, |body| {
            let tracks_desc = RawNodeDesc::container()
                .row()
                .flex_grow(1.0)
                .height(Dim::percent(100.0))
                .gap(8.0);
            body.container(KEY_MIXER_TRACKS_VIEWPORT, tracks_desc, |tracks_row| {
                let all_tracks: Vec<_> = project.tracks.values().collect();
                let start_idx = state.first_visible_track_index(all_tracks.len());
                let visible_count = metrics.visible_strip_capacity.max(1);
                for (offset, track) in all_tracks
                    .iter()
                    .skip(start_idx)
                    .take(visible_count)
                    .enumerate()
                {
                    let idx = start_idx + offset;
                    let meter = telemetry.track_meter(track.id.get());
                    let gain_diff = diff_overlay.and_then(|d| find_track_gain_diff(d, track.id));
                    match state.mode {
                        MixerViewMode::Compact => {
                            strip::build_track_mixer_strip(
                                track, idx, meter, gain_diff, is_dark, tracks_row,
                            );
                        }
                        MixerViewMode::Expanded => {
                            strip::build_expanded_track_mixer_strip(
                                project,
                                track,
                                idx,
                                meter,
                                gain_diff,
                                state,
                                metrics.expanded_fader_height_px,
                                is_dark,
                                tracks_row,
                            );
                        }
                    }
                }
            });

            build_pinned_master_strip(master_peak_l, master_peak_r, state.mode, body);
        });
    });
    view.declare_semantic(
        KEY_MIXER_WORKSPACE_ROOT,
        Role::Group,
        copy::COPY_ACC_WORKSPACE_ROOT,
    );
}

fn build_mixer_toolbar(
    project: &Project,
    state: &MixerViewState,
    metrics: MixerViewportMetrics,
    root: &mut ViewBuilder<'_>,
) {
    let toolbar_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .padding(Edges::xy(8.0, 6.0))
        .gap(6.0)
        .fill(Token::SURFACE.raw());

    root.container(KEY_MIXER_TOOLBAR, toolbar_desc, |bar| {
        bar.text(
            ui_key!("daw_mix_ws_title"),
            copy::COPY_MIXER_TITLE,
            TextStyle::sized(if metrics.compact_viewport { 13.0 } else { 14.5 }),
        );

        bar.button_action(
            KEY_MIXER_MODE_COMPACT_BTN,
            ButtonDesc::new(Rect::ZERO, copy::COPY_MODE_COMPACT)
                .with_variant(if state.mode == MixerViewMode::Compact {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact(),
            MixerWorkspaceAction::SetViewMode(MixerViewMode::Compact),
        );

        bar.button_action(
            KEY_MIXER_MODE_EXPANDED_BTN,
            ButtonDesc::new(Rect::ZERO, copy::COPY_MODE_EXPANDED)
                .with_variant(if state.mode == MixerViewMode::Expanded {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact(),
            MixerWorkspaceAction::SetViewMode(MixerViewMode::Expanded),
        );

        bar.button_action(
            KEY_MIXER_TOGGLE_FX_BTN,
            ButtonDesc::toggle_button(copy::COPY_SECTION_FX, state.sections.fx_inserts).compact(),
            MixerWorkspaceAction::ToggleFxSection,
        );
        bar.button_action(
            KEY_MIXER_TOGGLE_SENDS_BTN,
            ButtonDesc::toggle_button(copy::COPY_SECTION_SENDS, state.sections.send_matrix)
                .compact(),
            MixerWorkspaceAction::ToggleSendMatrixSection,
        );
        bar.button_action(
            KEY_MIXER_TOGGLE_DYNAMICS_BTN,
            ButtonDesc::toggle_button(copy::COPY_SECTION_DYNAMICS, state.sections.dynamics_routing)
                .compact(),
            MixerWorkspaceAction::ToggleDynamicsSection,
        );

        let step = state.strip_step_px();
        bar.button_action(
            KEY_MIXER_SCROLL_LEFT_BTN,
            ButtonDesc::new(Rect::ZERO, copy::COPY_SCROLL_LEFT)
                .with_variant(ButtonVariant::Subtle)
                .compact(),
            MixerWorkspaceAction::ScrollTracksHorizontal(-step),
        );
        bar.button_action(
            KEY_MIXER_SCROLL_RIGHT_BTN,
            ButtonDesc::new(Rect::ZERO, copy::COPY_SCROLL_RIGHT)
                .with_variant(ButtonVariant::Subtle)
                .compact(),
            MixerWorkspaceAction::ScrollTracksHorizontal(step),
        );

        bar.badge(
            ui_key!("daw_mix_ws_track_cnt"),
            BadgeDesc::label(format!("{} 轨", project.tracks.len())),
        );
    });
}

fn build_pinned_master_strip(
    master_peak_l: f32,
    master_peak_r: f32,
    mode: MixerViewMode,
    row: &mut ViewBuilder<'_>,
) {
    let meter_h = match mode {
        MixerViewMode::Compact => 108.0,
        MixerViewMode::Expanded => MIXER_EXPANDED_FADER_HEIGHT_PX,
    };
    let master_desc = RawNodeDesc::container()
        .width(Dim::px(132.0))
        .height(Dim::percent(100.0))
        .gap(4.0);
    row.container(KEY_MIXER_MASTER_PINNED_COL, master_desc, |col| {
        col.card(
            ui_key!("daw_mixer_master_card"),
            CardDesc::default(),
            |card| {
                card.text(
                    ui_key!("daw_mixer_master_label"),
                    copy::COPY_MASTER_BUS,
                    TextStyle::sized(12.5),
                );
                let cmds = build_mixer_strip_draw_commands(
                    master_peak_l,
                    master_peak_r,
                    Token::PRIMARY,
                    92.0,
                    meter_h,
                );
                card.canvas_draw_list(
                    KEY_MIXER_MASTER_CANVAS,
                    Some(Vec2::new(92.0, meter_h)),
                    cmds,
                );
                card.declare_semantic(
                    KEY_MIXER_MASTER_CANVAS,
                    Role::Meter,
                    copy::COPY_ACC_MASTER_METER,
                );
                let peak_db = linear_to_dbfs(master_peak_l.max(master_peak_r));
                card.badge(
                    ui_key!("daw_mixer_master_db"),
                    BadgeDesc::label(format_dbfs(peak_db)),
                );
            },
        );
    });
    row.declare_semantic(
        KEY_MIXER_MASTER_PINNED_COL,
        Role::Group,
        copy::COPY_ACC_MASTER_STRIP,
    );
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
        for (idx, track) in project.tracks.values().enumerate() {
            let meter = telemetry.track_meter(track.id.get());
            let gain_diff = diff_overlay.and_then(|d| find_track_gain_diff(d, track.id));
            strip::build_track_mixer_strip(track, idx, meter, gain_diff, is_dark, row);
        }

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
                        copy::COPY_MASTER_BUS,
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
                        copy::COPY_ACC_MASTER_METER,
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
