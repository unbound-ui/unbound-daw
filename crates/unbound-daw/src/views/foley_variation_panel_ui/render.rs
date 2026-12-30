use unbound_app::prelude::{BadgeDesc, Dim, RawNodeDesc, Role, TextStyle};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::Vec2;

use crate::views::foley_variation_panel_ui::batch_matrix::{
    build_batch_matrix_draw_commands, hit_test_batch_matrix,
};
use crate::views::foley_variation_panel_ui::copy::{
    COPY_ACC_BATCH_MATRIX, COPY_ACC_PANEL_ROOT, COPY_ACC_RANDOMIZER, COPY_ACC_UCS_SELECTOR,
    COPY_FOOTER_HINT, COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE,
};
use crate::views::foley_variation_panel_ui::randomizer_controls::{
    build_randomizer_draw_commands, hit_test_randomizer_controls,
};
use crate::views::foley_variation_panel_ui::state::{
    FoleyVariationPanelAction, FoleyVariationPanelState, FoleyVariationRenderStats,
};
use crate::views::foley_variation_panel_ui::theme_bridge::FoleyVariationColors;
use crate::views::foley_variation_panel_ui::ucs_selector::{
    build_ucs_selector_draw_commands, hit_test_ucs_selector,
};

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

pub const KEY_FOLEY_VARIATION_ROOT: u64 = panel_key("daw_foley_variation_root");
pub const KEY_FOLEY_VARIATION_HEADER: u64 = panel_key("daw_foley_variation_header");
pub const KEY_FOLEY_VARIATION_RANDOMIZER: u64 = panel_key("daw_foley_variation_randomizer");
pub const KEY_FOLEY_VARIATION_UCS: u64 = panel_key("daw_foley_variation_ucs");
pub const KEY_FOLEY_VARIATION_MATRIX: u64 = panel_key("daw_foley_variation_matrix");
pub const KEY_FOLEY_VARIATION_FOOTER: u64 = panel_key("daw_foley_variation_footer");

#[derive(Debug, Clone, Copy, PartialEq)]
struct PanelSectionHeights {
    inner_w: f32,
    randomizer_h: f32,
    ucs_h: f32,
    matrix_h: f32,
}

impl PanelSectionHeights {
    fn from_viewport(width_px: f32, height_px: f32) -> Self {
        let w = width_px.max(320.0);
        let h = height_px.max(540.0);
        let inner_w = (w - 20.0).max(300.0);
        let randomizer_h = 186.0;
        let ucs_h = 136.0;
        let reserved_chrome = 84.0;
        let matrix_h = (h - randomizer_h - ucs_h - reserved_chrome).max(180.0);
        Self {
            inner_w,
            randomizer_h,
            ucs_h,
            matrix_h,
        }
    }
}

#[must_use]
pub fn count_foley_variation_panel_primitives(
    state: &FoleyVariationPanelState,
    width_px: f32,
    height_px: f32,
) -> FoleyVariationRenderStats {
    let layout = PanelSectionHeights::from_viewport(width_px, height_px);
    let randomizer_primitives =
        build_randomizer_draw_commands(state, layout.inner_w, layout.randomizer_h).len();
    let ucs_selector_primitives =
        build_ucs_selector_draw_commands(state, layout.inner_w, layout.ucs_h).len();
    let matrix_primitives =
        build_batch_matrix_draw_commands(state, layout.inner_w, layout.matrix_h).len();
    FoleyVariationRenderStats {
        total_primitives: randomizer_primitives + ucs_selector_primitives + matrix_primitives,
        randomizer_primitives,
        ucs_selector_primitives,
        matrix_primitives,
    }
}

pub fn build_foley_variation_panel_view(
    state: &FoleyVariationPanelState,
    width_px: f32,
    height_px: f32,
    view: &mut ViewBuilder<'_>,
) -> FoleyVariationRenderStats {
    let layout = PanelSectionHeights::from_viewport(width_px, height_px);
    let colors = FoleyVariationColors::for_theme(state.theme_id);
    let randomizer_cmds =
        build_randomizer_draw_commands(state, layout.inner_w, layout.randomizer_h);
    let ucs_cmds = build_ucs_selector_draw_commands(state, layout.inner_w, layout.ucs_h);
    let matrix_cmds = build_batch_matrix_draw_commands(state, layout.inner_w, layout.matrix_h);
    let stats = FoleyVariationRenderStats {
        total_primitives: randomizer_cmds.len() + ucs_cmds.len() + matrix_cmds.len(),
        randomizer_primitives: randomizer_cmds.len(),
        ucs_selector_primitives: ucs_cmds.len(),
        matrix_primitives: matrix_cmds.len(),
    };

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(width_px.max(320.0)))
        .height(Dim::px(height_px.max(540.0)))
        .fill_rgba(colors.panel_bg.to_rgba_array())
        .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
        .gap(8.0);

    view.container(KEY_FOLEY_VARIATION_ROOT, root_desc, |root| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill_rgba(colors.card_bg.to_rgba_array())
            .padding(Edges::ltrb(10.0, 6.0, 10.0, 6.0))
            .gap(10.0);

        root.container(KEY_FOLEY_VARIATION_HEADER, header_desc, |header| {
            header.text(
                panel_key("daw_foley_variation_title"),
                COPY_PANEL_TITLE,
                TextStyle::sized(14.5),
            );
            header.text(
                panel_key("daw_foley_variation_subtitle"),
                COPY_PANEL_SUBTITLE,
                TextStyle::sized(10.5),
            );
            header.badge(
                panel_key("daw_foley_variation_cat_badge"),
                BadgeDesc::label(state.ucs_category_label_zh.as_str()),
            );
        });

        root.canvas_draw_list(
            KEY_FOLEY_VARIATION_RANDOMIZER,
            Some(Vec2::new(layout.inner_w, layout.randomizer_h)),
            randomizer_cmds,
        );
        root.declare_semantic(
            KEY_FOLEY_VARIATION_RANDOMIZER,
            Role::Group,
            COPY_ACC_RANDOMIZER,
        );

        root.canvas_draw_list(
            KEY_FOLEY_VARIATION_UCS,
            Some(Vec2::new(layout.inner_w, layout.ucs_h)),
            ucs_cmds,
        );
        root.declare_semantic(KEY_FOLEY_VARIATION_UCS, Role::Group, COPY_ACC_UCS_SELECTOR);

        root.canvas_draw_list(
            KEY_FOLEY_VARIATION_MATRIX,
            Some(Vec2::new(layout.inner_w, layout.matrix_h)),
            matrix_cmds,
        );
        root.declare_semantic(
            KEY_FOLEY_VARIATION_MATRIX,
            Role::Group,
            COPY_ACC_BATCH_MATRIX,
        );

        let footer_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill_rgba(colors.card_bg.to_rgba_array())
            .padding(Edges::ltrb(10.0, 5.0, 10.0, 5.0))
            .gap(10.0);

        root.container(KEY_FOLEY_VARIATION_FOOTER, footer_desc, |footer| {
            footer.text(
                panel_key("daw_foley_variation_footer_hint"),
                COPY_FOOTER_HINT,
                TextStyle::sized(10.0),
            );
            footer.badge(
                panel_key("daw_foley_variation_theme_badge"),
                BadgeDesc::label(state.theme_id.display_name()),
            );
        });

        root.declare_semantic(KEY_FOLEY_VARIATION_ROOT, Role::Group, COPY_ACC_PANEL_ROOT);
    });

    stats
}

#[must_use]
pub fn hit_test_foley_variation_panel(
    state: &FoleyVariationPanelState,
    width_px: f32,
    height_px: f32,
    pointer_x: f32,
    pointer_y: f32,
) -> Option<FoleyVariationPanelAction> {
    let layout = PanelSectionHeights::from_viewport(width_px, height_px);
    let local_x = pointer_x - 10.0;
    if local_x < 0.0 || local_x > layout.inner_w {
        return None;
    }

    let rand_top = 42.0;
    let rand_bottom = rand_top + layout.randomizer_h;
    if pointer_y >= rand_top && pointer_y <= rand_bottom {
        return hit_test_randomizer_controls(
            state,
            layout.inner_w,
            layout.randomizer_h,
            local_x,
            pointer_y - rand_top,
        );
    }

    let ucs_top = rand_bottom + 8.0;
    let ucs_bottom = ucs_top + layout.ucs_h;
    if pointer_y >= ucs_top && pointer_y <= ucs_bottom {
        return hit_test_ucs_selector(
            state,
            layout.inner_w,
            layout.ucs_h,
            local_x,
            pointer_y - ucs_top,
        );
    }

    let matrix_top = ucs_bottom + 8.0;
    let matrix_bottom = matrix_top + layout.matrix_h;
    if pointer_y >= matrix_top && pointer_y <= matrix_bottom {
        return hit_test_batch_matrix(
            state,
            layout.inner_w,
            layout.matrix_h,
            local_x,
            pointer_y - matrix_top,
        );
    }

    None
}
