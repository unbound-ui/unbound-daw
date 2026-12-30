pub mod binaural_panel;
pub mod copy;
pub mod lfe_panel;
pub mod speaker_matrix;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

use unbound_app::prelude::{BadgeDesc, Dim, RawNodeDesc, Role, TextStyle};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::Vec2;

use crate::views::surround_matrix_ui::binaural_panel::{
    build_binaural_panel_draw_commands, hit_test_binaural_panel,
};
use crate::views::surround_matrix_ui::copy::{
    COPY_ACC_BINAURAL_PANEL, COPY_ACC_LFE_PANEL, COPY_ACC_PANEL_ROOT, COPY_ACC_SPEAKER_MATRIX,
    COPY_FOOTER_HINT, COPY_LAYOUT_ATMOS_714, COPY_LAYOUT_STEREO_20, COPY_LAYOUT_SURROUND_51,
    COPY_MODE_BINAURAL, COPY_MODE_DOWNMIX, COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE,
};
use crate::views::surround_matrix_ui::lfe_panel::{
    build_lfe_panel_draw_commands, hit_test_lfe_panel,
};
use crate::views::surround_matrix_ui::speaker_matrix::{
    build_speaker_matrix_draw_commands, hit_test_speaker_matrix,
};
pub use crate::views::surround_matrix_ui::state::{
    BedLayoutMode, BinauralTelemetryState, ChannelMeterState, DownmixTargetMode, LfeCrossoverHz,
    LfeManagementState, MAX_BINAURAL_PANEL_PRIMITIVES, MAX_LFE_PANEL_PRIMITIVES,
    MAX_SPEAKER_MATRIX_PRIMITIVES, MonitorOutputMode, SPATIAL_STUDIO_COMBINED_MAX_PRIMITIVES,
    SPATIAL_W4_BUDGET_RESERVE, SPEAKER_CHANNEL_COUNT, SURROUND_MATRIX_MAX_PRIMITIVES, SpeakerGroup,
    SpeakerSlotId, SurroundMatrixAction, SurroundMatrixRenderStats, SurroundMatrixState,
};
pub use crate::views::surround_matrix_ui::theme_bridge::SurroundMatrixColors;

const fn panel_key(name: &str) -> u64 {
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

pub const KEY_SURROUND_MATRIX_ROOT: u64 = panel_key("daw_surround_matrix_root");
pub const KEY_SURROUND_MATRIX_HEADER: u64 = panel_key("daw_surround_matrix_header");
pub const KEY_SURROUND_MATRIX_MAIN_ROW: u64 = panel_key("daw_surround_matrix_main_row");
pub const KEY_SURROUND_SPEAKER_CANVAS: u64 = panel_key("daw_surround_speaker_canvas");
pub const KEY_SURROUND_BINAURAL_CANVAS: u64 = panel_key("daw_surround_binaural_canvas");
pub const KEY_SURROUND_LFE_CANVAS: u64 = panel_key("daw_surround_lfe_canvas");
pub const KEY_SURROUND_MATRIX_FOOTER: u64 = panel_key("daw_surround_matrix_footer");

#[derive(Debug, Clone, Copy, PartialEq)]
struct SurroundPanelLayout {
    inner_w: f32,
    speaker_w: f32,
    binaural_w: f32,
    main_h: f32,
    lfe_h: f32,
}

impl SurroundPanelLayout {
    fn from_viewport(width_px: f32, height_px: f32) -> Self {
        let w = width_px.max(960.0);
        let h = height_px.max(660.0);
        let inner_w = (w - 20.0).max(940.0);
        let gap = 8.0;
        let speaker_w = ((inner_w - gap) * 0.54).floor();
        let binaural_w = (inner_w - gap - speaker_w).max(400.0);
        let lfe_h = 88.0;
        let reserved_chrome = 96.0 + lfe_h + 16.0;
        let main_h = (h - reserved_chrome).max(380.0);
        Self {
            inner_w,
            speaker_w,
            binaural_w,
            main_h,
            lfe_h,
        }
    }
}

#[must_use]
pub fn count_surround_matrix_primitives(
    state: &SurroundMatrixState,
    width_px: f32,
    height_px: f32,
) -> SurroundMatrixRenderStats {
    let layout = SurroundPanelLayout::from_viewport(width_px, height_px);
    let speaker_matrix_primitives =
        build_speaker_matrix_draw_commands(state, layout.speaker_w, layout.main_h).len();
    let binaural_panel_primitives =
        build_binaural_panel_draw_commands(state, layout.binaural_w, layout.main_h).len();
    let lfe_panel_primitives =
        build_lfe_panel_draw_commands(state, layout.inner_w, layout.lfe_h).len();
    SurroundMatrixRenderStats {
        speaker_matrix_primitives,
        binaural_panel_primitives,
        lfe_panel_primitives,
        total_primitives: speaker_matrix_primitives
            + binaural_panel_primitives
            + lfe_panel_primitives,
    }
}

pub fn build_surround_matrix_view(
    state: &SurroundMatrixState,
    width_px: f32,
    height_px: f32,
    view: &mut ViewBuilder<'_>,
) -> SurroundMatrixRenderStats {
    let layout = SurroundPanelLayout::from_viewport(width_px, height_px);
    let colors = SurroundMatrixColors::for_theme(state.theme_id);

    let speaker_cmds = build_speaker_matrix_draw_commands(state, layout.speaker_w, layout.main_h);
    let binaural_cmds = build_binaural_panel_draw_commands(state, layout.binaural_w, layout.main_h);
    let lfe_cmds = build_lfe_panel_draw_commands(state, layout.inner_w, layout.lfe_h);

    let stats = SurroundMatrixRenderStats {
        speaker_matrix_primitives: speaker_cmds.len(),
        binaural_panel_primitives: binaural_cmds.len(),
        lfe_panel_primitives: lfe_cmds.len(),
        total_primitives: speaker_cmds.len() + binaural_cmds.len() + lfe_cmds.len(),
    };

    let layout_badge = match state.bed_layout {
        BedLayoutMode::Stereo20 => COPY_LAYOUT_STEREO_20,
        BedLayoutMode::Surround51 => COPY_LAYOUT_SURROUND_51,
        BedLayoutMode::Atmos714 => COPY_LAYOUT_ATMOS_714,
    };
    let monitor_badge = match state.binaural.monitor_mode {
        MonitorOutputMode::BinauralHrtf => COPY_MODE_BINAURAL,
        MonitorOutputMode::DownmixReference => COPY_MODE_DOWNMIX,
    };

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(width_px.max(960.0)))
        .height(Dim::px(height_px.max(660.0)))
        .fill_rgba(colors.panel_bg.to_rgba_array())
        .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
        .gap(8.0);

    view.container(KEY_SURROUND_MATRIX_ROOT, root_desc, |root| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill_rgba(colors.card_bg.to_rgba_array())
            .padding(Edges::ltrb(10.0, 6.0, 10.0, 6.0))
            .gap(10.0);

        root.container(KEY_SURROUND_MATRIX_HEADER, header_desc, |header| {
            header.text(
                panel_key("daw_surround_matrix_title"),
                COPY_PANEL_TITLE,
                TextStyle::sized(14.5),
            );
            header.text(
                panel_key("daw_surround_matrix_subtitle"),
                COPY_PANEL_SUBTITLE,
                TextStyle::sized(10.5),
            );
            header.badge(
                panel_key("daw_surround_layout_badge"),
                BadgeDesc::label(layout_badge),
            );
            header.badge(
                panel_key("daw_surround_monitor_badge"),
                BadgeDesc::label(monitor_badge),
            );
        });

        let main_row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);

        root.container(KEY_SURROUND_MATRIX_MAIN_ROW, main_row_desc, |row| {
            row.canvas_draw_list(
                KEY_SURROUND_SPEAKER_CANVAS,
                Some(Vec2::new(layout.speaker_w, layout.main_h)),
                speaker_cmds,
            );
            row.declare_semantic(
                KEY_SURROUND_SPEAKER_CANVAS,
                Role::Group,
                COPY_ACC_SPEAKER_MATRIX,
            );

            row.canvas_draw_list(
                KEY_SURROUND_BINAURAL_CANVAS,
                Some(Vec2::new(layout.binaural_w, layout.main_h)),
                binaural_cmds,
            );
            row.declare_semantic(
                KEY_SURROUND_BINAURAL_CANVAS,
                Role::Group,
                COPY_ACC_BINAURAL_PANEL,
            );
        });

        root.canvas_draw_list(
            KEY_SURROUND_LFE_CANVAS,
            Some(Vec2::new(layout.inner_w, layout.lfe_h)),
            lfe_cmds,
        );
        root.declare_semantic(KEY_SURROUND_LFE_CANVAS, Role::Group, COPY_ACC_LFE_PANEL);

        let footer_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill_rgba(colors.card_bg.to_rgba_array())
            .padding(Edges::ltrb(10.0, 5.0, 10.0, 5.0))
            .gap(10.0);

        root.container(KEY_SURROUND_MATRIX_FOOTER, footer_desc, |footer| {
            footer.text(
                panel_key("daw_surround_footer_hint"),
                COPY_FOOTER_HINT,
                TextStyle::sized(10.0),
            );
            footer.badge(
                panel_key("daw_surround_theme_badge"),
                BadgeDesc::label(state.theme_id.display_name()),
            );
        });

        root.declare_semantic(KEY_SURROUND_MATRIX_ROOT, Role::Group, COPY_ACC_PANEL_ROOT);
    });

    stats
}

#[must_use]
pub fn hit_test_surround_matrix_panel(
    width_px: f32,
    height_px: f32,
    pointer_x: f32,
    pointer_y: f32,
) -> Option<SurroundMatrixAction> {
    let layout = SurroundPanelLayout::from_viewport(width_px, height_px);
    let local_x = pointer_x - 10.0;
    if local_x < 0.0 || local_x > layout.inner_w {
        return None;
    }

    let main_top = 44.0;
    let main_bottom = main_top + layout.main_h;
    if pointer_y >= main_top && pointer_y <= main_bottom {
        if local_x <= layout.speaker_w {
            return hit_test_speaker_matrix(
                layout.speaker_w,
                layout.main_h,
                local_x,
                pointer_y - main_top,
            );
        }
        let bin_x = local_x - (layout.speaker_w + 8.0);
        if bin_x >= 0.0 && bin_x <= layout.binaural_w {
            return hit_test_binaural_panel(
                layout.binaural_w,
                layout.main_h,
                bin_x,
                pointer_y - main_top,
            );
        }
        return None;
    }

    let lfe_top = main_bottom + 8.0;
    let lfe_bottom = lfe_top + layout.lfe_h;
    if pointer_y >= lfe_top && pointer_y <= lfe_bottom {
        return hit_test_lfe_panel(layout.inner_w, layout.lfe_h, local_x, pointer_y - lfe_top);
    }

    None
}
