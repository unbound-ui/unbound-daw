pub mod copy;
pub mod macro_strip;
pub mod mod_drawer;
pub mod mod_knob;
pub mod state;
pub mod types;

#[cfg(test)]
mod tests;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{BadgeDesc, Dim, DividerDesc, RawNodeDesc, Role, ScrollViewConfig};
use unbound_ui::theme::Token;

use crate::views::design_system::{SpacingScale, TypographyRole, text_style};

pub use crate::views::macro_mod_ui::copy::UI_COPY_CATALOG;
pub use crate::views::macro_mod_ui::macro_strip::{
    KEY_MACRO_BINDING_PANEL, KEY_MACRO_STRIP_ROOT, KEY_TARGET_KNOBS_PANEL, build_track_macro_strip,
};
pub use crate::views::macro_mod_ui::mod_drawer::{
    KEY_MOD_DRAWER_ROOT, KEY_MOD_SOURCE_WAVEFORM_CANVAS, build_depth_slider_draw_commands,
    build_mod_matrix_drawer, build_mod_source_waveform_draw_commands,
};
pub use crate::views::macro_mod_ui::mod_knob::{
    MOD_RING_RADIAL_OFFSET_PX, MOD_RING_STROKE_WIDTH_PX, build_modulated_knob_draw_commands,
    build_modulated_knob_widget,
};
pub use crate::views::macro_mod_ui::state::{MacroModWorkspaceState, apply_macro_mod_action};
pub use crate::views::macro_mod_ui::types::{
    KnobModulationOverlay, LfoWaveShape, MAX_BINDINGS_PER_MACRO, MAX_MACRO_NAME_CHARS,
    MacroBindingItem, MacroModAction, MacroModError, MacroModEvent, MacroModPalette,
    MacroModViewportMetrics, MacroSlotState, ModCurveKind, ModPolarity, ModRouteItem,
    ModSourceKind, ModSourcePreviewItem, TRACK_MACRO_SLOT_COUNT, TargetParamSlot, macro_mod_key,
    studio_theme_from_theme_kind,
};

use crate::views::macro_mod_ui::copy::{
    COPY_ACC_WORKSPACE_ROOT, COPY_WORKSPACE_SUBTITLE, COPY_WORKSPACE_TITLE,
};

pub const KEY_MACRO_MOD_WORKSPACE_ROOT: u64 = macro_mod_key("daw_macro_mod_workspace_root");

pub fn build_macro_mod_workspace(
    state: &MacroModWorkspaceState,
    metrics: MacroModViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let spacing = if metrics.compact {
        SpacingScale::Standard
    } else {
        SpacingScale::Modal
    };
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.width_logical))
        .height(Dim::px(metrics.height_logical))
        .fill(Token::SURFACE.raw())
        .padding(spacing.edges())
        .gap(spacing.gap_px());

    view.container(KEY_MACRO_MOD_WORKSPACE_ROOT, root_desc, |root| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(SpacingScale::Card.gap_px());
        root.container(macro_mod_key("daw_macro_mod_header"), header_desc, |hdr| {
            hdr.text(
                macro_mod_key("daw_macro_mod_title"),
                COPY_WORKSPACE_TITLE,
                text_style(if metrics.compact {
                    TypographyRole::PanelTitle
                } else {
                    TypographyRole::DisplayStage
                }),
            );
            hdr.badge(
                macro_mod_key("daw_macro_mod_theme_badge"),
                BadgeDesc::label(state.theme_id.display_name()),
            );
        });
        root.text(
            macro_mod_key("daw_macro_mod_subtitle"),
            COPY_WORKSPACE_SUBTITLE,
            text_style(TypographyRole::CaptionLabel),
        );
        root.divider(macro_mod_key("daw_macro_mod_div"), DividerDesc::rule());

        let scroll_cfg = ScrollViewConfig {
            desc: Some(
                RawNodeDesc::container()
                    .column()
                    .width(Dim::percent(100.0))
                    .flex_grow(1.0)
                    .gap(if metrics.compact { 8.0 } else { 10.0 }),
            ),
            ..ScrollViewConfig::vertical()
        };
        root.scroll_view(macro_mod_key("daw_macro_mod_scroll"), scroll_cfg, |sv| {
            build_track_macro_strip(state, metrics, sv);
            build_mod_matrix_drawer(state, metrics, sv);
        });

        root.declare_semantic(
            KEY_MACRO_MOD_WORKSPACE_ROOT,
            Role::Group,
            COPY_ACC_WORKSPACE_ROOT,
        );
    });
}
