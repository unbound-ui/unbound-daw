use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::restoration_rack_ui::copy;
use crate::views::restoration_rack_ui::fingerprint_bar::push_fingerprint_bar_commands;
use crate::views::restoration_rack_ui::history_chain_panel::push_history_and_chain_commands;
use crate::views::restoration_rack_ui::module_cards::push_module_cards_commands;
use crate::views::restoration_rack_ui::state::{
    RESTORATION_RACK_MAX_PRIMITIVES, RestorationRackLayout, RestorationRackRenderStats,
    RestorationRackUiState, clamp_rect, sanitize_dim,
};
use crate::views::restoration_rack_ui::theme_bridge::RestorationRackTheme;

const fn rack_key(name: &str) -> u64 {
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

pub const KEY_RESTORATION_RACK_ROOT: u64 = rack_key("restoration_rack_ui_root");
pub const KEY_RESTORATION_RACK_SURFACE: u64 = rack_key("restoration_rack_ui_surface");

pub fn build_restoration_rack_commands_with_stats(
    state: &RestorationRackUiState,
    width_px: f32,
    height_px: f32,
) -> (Vec<Draw2dCommand>, RestorationRackRenderStats) {
    let safe_w = sanitize_dim(width_px, 1280.0).max(480.0);
    let safe_h = sanitize_dim(height_px, 800.0).max(420.0);
    let theme = RestorationRackTheme::from_theme_id(state.theme_id);
    let layout = RestorationRackLayout::compute(safe_w, safe_h);

    let mut cmds = Vec::with_capacity(320);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamp_rect(Rect::new(0.0, 0.0, safe_w, safe_h), safe_w, safe_h),
        radii: [0.0; 4],
        fill: theme.canvas_bg.to_draw2d(),
        stroke: theme.border_subtle.with_alpha(0).to_draw2d(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let header = clamp_rect(layout.header, safe_w, safe_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: header,
        radii: [8.0; 4],
        fill: theme.panel_bg.to_draw2d(),
        stroke: theme.border_subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(
                header.origin.x + 12.0,
                header.origin.y + (header.size.y - 18.0) * 0.5,
                220.0,
                18.0,
            ),
            safe_w,
            safe_h,
        ),
        copy::TITLE_PANEL,
        14.0,
        theme.text_primary.to_draw2d(),
    ));

    let preset_pill_w = 240.0_f32.min((header.size.x * 0.42).max(120.0));
    let preset_pill = clamp_rect(
        Rect::new(
            header.origin.x + header.size.x - preset_pill_w - 10.0,
            header.origin.y + 8.0,
            preset_pill_w,
            24.0,
        ),
        safe_w,
        safe_h,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: preset_pill,
        radii: [6.0; 4],
        fill: theme.card_bg.to_draw2d(),
        stroke: theme.border_subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(
                preset_pill.origin.x + 8.0,
                preset_pill.origin.y + 5.0,
                (preset_pill.size.x - 16.0).max(24.0),
                14.0,
            ),
            safe_w,
            safe_h,
        ),
        format!(
            "{}: {}",
            copy::LABEL_ACTIVE_PRESET,
            state.active_preset_name_zh
        ),
        10.5,
        theme.text_secondary.to_draw2d(),
    ));

    let rack_primitives =
        push_module_cards_commands(state, &theme, &layout, safe_w, safe_h, &mut cmds);
    let fingerprint_primitives =
        push_fingerprint_bar_commands(state, &theme, &layout, safe_w, safe_h, &mut cmds);
    let history_primitives =
        push_history_and_chain_commands(state, &theme, &layout, safe_w, safe_h, &mut cmds);

    if cmds.len() > RESTORATION_RACK_MAX_PRIMITIVES {
        cmds.truncate(RESTORATION_RACK_MAX_PRIMITIVES);
    }

    let stats = RestorationRackRenderStats {
        total_primitives: cmds.len(),
        rack_primitives,
        fingerprint_primitives,
        history_primitives,
    };

    (cmds, stats)
}

pub fn build_restoration_rack_panel(
    state: &RestorationRackUiState,
    width_px: f32,
    height_px: f32,
    view: &mut ViewBuilder<'_>,
) -> RestorationRackRenderStats {
    let safe_w = sanitize_dim(width_px, 1280.0).max(480.0);
    let safe_h = sanitize_dim(height_px, 800.0).max(420.0);
    let (cmds, stats) = build_restoration_rack_commands_with_stats(state, safe_w, safe_h);

    let theme = RestorationRackTheme::from_theme_id(state.theme_id);
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(safe_w))
        .height(Dim::px(safe_h))
        .fill_rgba(theme.canvas_bg.to_rgba_array());

    view.container(KEY_RESTORATION_RACK_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_RESTORATION_RACK_SURFACE,
            Some(Vec2::new(safe_w, safe_h)),
            cmds,
        );
        root.declare_semantic(KEY_RESTORATION_RACK_ROOT, Role::Group, copy::TITLE_PANEL);
        root.declare_semantic(
            KEY_RESTORATION_RACK_SURFACE,
            Role::Group,
            copy::SEMANTIC_ROOT_DESC,
        );
    });

    stats
}
