pub mod fader_math;
pub mod fx_sends;
pub mod strip;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{BadgeDesc, CardDesc, Dim, RawNodeDesc, Role, TextStyle, ui_key};
use unbound_daw_core::diff::DiffOverlaySnapshot;
use unbound_daw_core::model::Project;
use unbound_ui::math::Vec2;
use unbound_ui::theme::Token;

use crate::views::meters::{WorkspaceTelemetry, format_dbfs, linear_to_dbfs};

pub use fader_math::{
    fader_db_to_norm, fader_norm_to_db, find_track_gain_diff, format_gain_diff_badge,
    step_fader_db, step_pan, step_send_db,
};
pub use fx_sends::{
    FxSlotSummary, collect_track_fx_slots, format_compact_pan_label, format_compact_send_label,
    fx_node_short_label, is_fx_node_kind,
};
pub use strip::{
    MIXER_STRIP_BOTTOM_PADDING_PX, MIXER_STRIP_WIDTH_PX, build_mixer_strip_draw_commands,
    build_mixer_strip_with_fader_draw_commands, build_mixer_strip_with_fader_draw_commands_colored,
    compute_mixer_fader_canvas_height,
};

pub const KEY_MIXER_PANEL: u64 = 0xD2B0_0001;
pub const KEY_MIXER_MASTER_CANVAS: u64 = 0xD2B0_0002;

pub const MIXER_FADER_MIN_DB: f64 = -60.0;
pub const MIXER_FADER_MAX_DB: f64 = 6.0;
pub const MIXER_FADER_DEFAULT_DB: f64 = 0.0;
pub const MAX_MIXER_FX_SLOTS: usize = 4;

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
                        "主总线",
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
                    card.declare_semantic(KEY_MIXER_MASTER_CANVAS, Role::Meter, "混音台主总线电平");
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
