use unbound_app::prelude::{BadgeDesc, Dim, RawNodeDesc, Role, TextStyle};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::Vec2;

use crate::views::film_conformer_cuesheet_ui::conformer_table::{
    build_conformer_table_draw_commands, hit_test_conformer_table,
};
use crate::views::film_conformer_cuesheet_ui::copy::{
    COPY_ACC_CONFORMER_TABLE, COPY_ACC_CUESHEET_PANEL, COPY_ACC_PANEL_ROOT, COPY_FOOTER_HINT,
    COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE, compliance_status_label_zh,
};
use crate::views::film_conformer_cuesheet_ui::cuesheet_panel::{
    build_cuesheet_panel_draw_commands, hit_test_cuesheet_panel,
};
use crate::views::film_conformer_cuesheet_ui::state::{
    FilmConformerCuesheetState, FilmConformerPanelAction, FilmConformerRenderStats,
};
use crate::views::film_conformer_cuesheet_ui::theme_bridge::FilmConformerCuesheetColors;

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

pub const KEY_FILM_CONFORMER_ROOT: u64 = panel_key("daw_film_conformer_root");
pub const KEY_FILM_CONFORMER_HEADER: u64 = panel_key("daw_film_conformer_header");
pub const KEY_FILM_CONFORMER_TABLE: u64 = panel_key("daw_film_conformer_table");
pub const KEY_FILM_CUESHEET_PANEL: u64 = panel_key("daw_film_cuesheet_panel");
pub const KEY_FILM_CONFORMER_FOOTER: u64 = panel_key("daw_film_conformer_footer");

#[derive(Debug, Clone, Copy, PartialEq)]
struct PanelSectionLayout {
    inner_w: f32,
    conformer_h: f32,
    cuesheet_h: f32,
}

impl PanelSectionLayout {
    fn from_viewport(width_px: f32, height_px: f32) -> Self {
        let w = width_px.max(640.0);
        let h = height_px.max(600.0);
        let inner_w = (w - 20.0).max(620.0);
        let reserved_chrome = 90.0;
        let body_h = (h - reserved_chrome).max(510.0);
        let conformer_h = (body_h * 0.42).clamp(240.0, 310.0);
        let cuesheet_h = (body_h - conformer_h).max(260.0);
        Self {
            inner_w,
            conformer_h,
            cuesheet_h,
        }
    }
}

#[must_use]
pub fn count_film_conformer_cuesheet_primitives(
    state: &FilmConformerCuesheetState,
    width_px: f32,
    height_px: f32,
) -> FilmConformerRenderStats {
    let layout = PanelSectionLayout::from_viewport(width_px, height_px);
    let conformer_table_primitives =
        build_conformer_table_draw_commands(state, layout.inner_w, layout.conformer_h).len();
    let cuesheet_panel_primitives =
        build_cuesheet_panel_draw_commands(state, layout.inner_w, layout.cuesheet_h).len();
    FilmConformerRenderStats {
        total_primitives: conformer_table_primitives + cuesheet_panel_primitives,
        conformer_table_primitives,
        cuesheet_panel_primitives,
    }
}

pub fn build_film_conformer_cuesheet_view(
    state: &FilmConformerCuesheetState,
    width_px: f32,
    height_px: f32,
    view: &mut ViewBuilder<'_>,
) -> FilmConformerRenderStats {
    let layout = PanelSectionLayout::from_viewport(width_px, height_px);
    let colors = FilmConformerCuesheetColors::for_theme(state.theme_id);
    let conformer_cmds =
        build_conformer_table_draw_commands(state, layout.inner_w, layout.conformer_h);
    let cuesheet_cmds =
        build_cuesheet_panel_draw_commands(state, layout.inner_w, layout.cuesheet_h);
    let stats = FilmConformerRenderStats {
        total_primitives: conformer_cmds.len() + cuesheet_cmds.len(),
        conformer_table_primitives: conformer_cmds.len(),
        cuesheet_panel_primitives: cuesheet_cmds.len(),
    };

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(width_px.max(640.0)))
        .height(Dim::px(height_px.max(600.0)))
        .fill_rgba(colors.panel_bg.to_rgba_array())
        .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
        .gap(8.0);

    view.container(KEY_FILM_CONFORMER_ROOT, root_desc, |root| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill_rgba(colors.card_bg.to_rgba_array())
            .padding(Edges::ltrb(10.0, 6.0, 10.0, 6.0))
            .gap(10.0);

        root.container(KEY_FILM_CONFORMER_HEADER, header_desc, |header| {
            header.text(
                panel_key("daw_film_conformer_title"),
                COPY_PANEL_TITLE,
                TextStyle::sized(14.5),
            );
            header.text(
                panel_key("daw_film_conformer_subtitle"),
                COPY_PANEL_SUBTITLE,
                TextStyle::sized(10.5),
            );
            header.badge(
                panel_key("daw_film_conformer_compliance_badge"),
                BadgeDesc::label(compliance_status_label_zh(state.overall_severity.code())),
            );
        });

        root.canvas_draw_list(
            KEY_FILM_CONFORMER_TABLE,
            Some(Vec2::new(layout.inner_w, layout.conformer_h)),
            conformer_cmds,
        );
        root.declare_semantic(
            KEY_FILM_CONFORMER_TABLE,
            Role::Group,
            COPY_ACC_CONFORMER_TABLE,
        );

        root.canvas_draw_list(
            KEY_FILM_CUESHEET_PANEL,
            Some(Vec2::new(layout.inner_w, layout.cuesheet_h)),
            cuesheet_cmds,
        );
        root.declare_semantic(
            KEY_FILM_CUESHEET_PANEL,
            Role::Group,
            COPY_ACC_CUESHEET_PANEL,
        );

        let footer_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill_rgba(colors.card_bg.to_rgba_array())
            .padding(Edges::ltrb(10.0, 5.0, 10.0, 5.0))
            .gap(10.0);

        root.container(KEY_FILM_CONFORMER_FOOTER, footer_desc, |footer| {
            footer.text(
                panel_key("daw_film_conformer_footer_hint"),
                COPY_FOOTER_HINT,
                TextStyle::sized(10.0),
            );
            footer.badge(
                panel_key("daw_film_conformer_theme_badge"),
                BadgeDesc::label(state.theme_id.display_name()),
            );
        });

        root.declare_semantic(KEY_FILM_CONFORMER_ROOT, Role::Group, COPY_ACC_PANEL_ROOT);
    });

    stats
}

#[must_use]
pub fn hit_test_film_conformer_cuesheet_panel(
    state: &FilmConformerCuesheetState,
    width_px: f32,
    height_px: f32,
    pointer_x: f32,
    pointer_y: f32,
) -> Option<FilmConformerPanelAction> {
    let layout = PanelSectionLayout::from_viewport(width_px, height_px);
    let local_x = pointer_x - 10.0;
    if local_x < 0.0 || local_x > layout.inner_w {
        return None;
    }

    let conformer_top = 44.0;
    let conformer_bottom = conformer_top + layout.conformer_h;
    if pointer_y >= conformer_top && pointer_y <= conformer_bottom {
        return hit_test_conformer_table(
            state,
            layout.inner_w,
            layout.conformer_h,
            local_x,
            pointer_y - conformer_top,
        );
    }

    let cuesheet_top = conformer_bottom + 8.0;
    let cuesheet_bottom = cuesheet_top + layout.cuesheet_h;
    if pointer_y >= cuesheet_top && pointer_y <= cuesheet_bottom {
        return hit_test_cuesheet_panel(
            state,
            layout.inner_w,
            layout.cuesheet_h,
            local_x,
            pointer_y - cuesheet_top,
        );
    }

    None
}
